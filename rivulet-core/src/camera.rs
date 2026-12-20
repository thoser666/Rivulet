//! Camera enumeration and capture across platforms (issue #318).
//!
//! `list_cameras()` used to query only the two Linux device providers
//! (`video4linux2deviceprovider`, `pipewiredeviceprovider`), so on Windows and
//! macOS — where neither factory exists — it returned an empty list no matter
//! how many cameras the system saw. Each platform now has its own provider
//! chain, probed in order; the first provider that actually returns devices
//! wins (a fallback chain, never a merge — v4l2 and PipeWire describe the same
//! physical cameras in different path formats and would double them up).
//!
//! Capture builds one `parse_launch` pipeline per device and pulls frames as
//! RGBA through an `appsink` on a dedicated thread; see
//! [`crate::camera::start_camera_capture`].
//!
//! A device reports its supported integer frame rates through
//! [`CameraDevice::supported_frame_rates`]. New devices and unsupported
//! requested rates use [`crate::camera::fallback_frame_rate`] instead of
//! failing negotiation (issue #260).

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use std::collections::HashSet;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

/// A camera found by a GStreamer device provider.
///
/// The fields describe the same device in different vocabularies:
/// [`start_camera_capture`] builds its pipeline from the element factory plus
/// the device path, the property name comes from [`device_property_for`], and
/// the frame-rate list lets capture choose a supported fallback instead of
/// asking for a rate the device cannot deliver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraDevice {
    /// Human-readable name reported by the provider; what a camera picker
    /// should show.
    pub name: String,
    /// GStreamer source element that opens the device, e.g. `v4l2src` or
    /// `mfvideosrc`.
    pub element_factory: String,
    /// Platform path or identifier the element expects (`/dev/video0`, a
    /// PipeWire node path, a Media Foundation symbolic link, an AVFoundation
    /// unique id). Which property carries it depends on the element; see
    /// [`device_property_for`].
    pub device_path: String,
    /// Integer frame rates the device reports in its GStreamer caps, sorted
    /// ascending and deduplicated. Empty when the provider exposes no usable
    /// frame-rate caps; [`CameraConfig::effective_fps`] then passes the
    /// requested value through unchanged.
    pub supported_frame_rates: Vec<u32>,
}

/// Frame rate used when [`CameraConfig::output_fps`] is `0`.
pub const DEFAULT_CAMERA_OUTPUT_FPS: u32 = 30;

/// Upper bound for integer rates expanded from a reported frame-rate range.
/// Real camera modes stay well below this; the bound keeps a malformed or
/// unbounded range from producing an enormous list.
const MAX_REPORTED_FRAME_RATE: u32 = 1000;

/// Pick a supported fallback frame rate for `output_fps`.
///
/// Mirrors OBS's fallback rule (issue #260): prefer the highest rate the device
/// supports that does not exceed the output rate, so a 30 fps output is not
/// forced onto a 60 fps-only mode. When every supported rate is above the
/// output rate, choose the lowest one. A zero `output_fps` uses
/// [`DEFAULT_CAMERA_OUTPUT_FPS`]; an empty supported list returns `None`.
pub fn fallback_frame_rate(supported_frame_rates: &[u32], output_fps: u32) -> Option<u32> {
    let target = if output_fps == 0 {
        DEFAULT_CAMERA_OUTPUT_FPS
    } else {
        output_fps
    };
    let mut highest_at_or_below: Option<u32> = None;
    let mut lowest_above: Option<u32> = None;
    for &rate in supported_frame_rates {
        if rate == 0 {
            continue;
        }
        if rate <= target {
            highest_at_or_below = Some(highest_at_or_below.map_or(rate, |best| best.max(rate)));
        } else {
            lowest_above = Some(lowest_above.map_or(rate, |best| best.min(rate)));
        }
    }
    highest_at_or_below.or(lowest_above)
}

/// Requested capture geometry and frame-rate fallback for
/// [`start_camera_capture`].
///
/// Width and height `0` are left out of the caps string, so the device
/// negotiates that dimension itself. `fps == 0` asks for a supported fallback
/// when the device reports frame rates, and `output_fps` is the target that
/// fallback aims for (`0` means [`DEFAULT_CAMERA_OUTPUT_FPS`]). The `Default`
/// is therefore "no size constraints and automatic frame rate", not a
/// zero-sized frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CameraConfig {
    /// Requested frame width in pixels; `0` leaves it to the device.
    pub width: u32,
    /// Requested frame height in pixels; `0` leaves it to the device.
    pub height: u32,
    /// Requested frame rate. `0` selects a supported fallback when the device
    /// reports rates; otherwise the device chooses its own.
    pub fps: u32,
    /// Output frame rate the capture aims for when choosing a fallback;
    /// `0` means [`DEFAULT_CAMERA_OUTPUT_FPS`] (30 fps).
    pub output_fps: u32,
}

impl CameraConfig {
    /// Resolve the frame rate that should go into the capture caps.
    ///
    /// A requested `fps` stays in place when the device lists it. A zero or
    /// unsupported `fps` uses [`fallback_frame_rate`] with `output_fps` so a
    /// new device picks a working rate immediately and an unsupported request
    /// does not fail pipeline negotiation. When the provider exposed no rates,
    /// `fps` is returned unchanged (`0` still leaves the rate to the device).
    pub fn effective_fps(&self, supported_frame_rates: &[u32]) -> u32 {
        if self.fps > 0 && supported_frame_rates.contains(&self.fps) {
            return self.fps;
        }
        if supported_frame_rates.is_empty() {
            return self.fps;
        }
        fallback_frame_rate(supported_frame_rates, self.output_fps).unwrap_or(self.fps)
    }
}

/// One frame pulled off the capture pipeline.
///
/// Frames arrive as RGBA because the pipeline converts with `videoconvert` and
/// fixes the format in a capsfilter. The dimensions are read back from each
/// sample's caps, so they describe what the camera actually delivered rather
/// than what [`CameraConfig`] asked for.
#[derive(Debug, Clone)]
pub struct CameraFrame {
    /// The sample's pixels as mapped from the GStreamer buffer, row-major:
    /// `width * height * 4` bytes of packed RGBA.
    pub data: Vec<u8>,
    /// Width from the sample's caps, in pixels.
    pub width: u32,
    /// Height from the sample's caps, in pixels.
    pub height: u32,
}

/// GStreamer device providers on Linux, in probe order: Video4Linux2 first
/// (it carries the `/dev/videoN` path `v4l2src` wants), PipeWire only when
/// v4l2 found nothing.
pub const LINUX_CAMERA_PROVIDERS: &[&str] =
    &["video4linux2deviceprovider", "pipewiredeviceprovider"];

/// GStreamer device providers on Windows, in probe order: Media Foundation
/// (the modern API — it lists physical *and* virtual cameras, verified against
/// a live system on 2026-10-24), then Kernel Streaming (`ksvideosrc`), then
/// DirectShow (`dshowvideosrc`, rank `none`, last resort for cameras only it
/// can see).
pub const WINDOWS_CAMERA_PROVIDERS: &[&str] = &[
    "mfdeviceprovider",
    "ksdeviceprovider",
    "dshowdeviceprovider",
];

/// GStreamer device providers on macOS: AVFoundation, shipped by
/// gst-plugins-bad's `applemedia` plugin since GStreamer 1.20.
pub const MACOS_CAMERA_PROVIDERS: &[&str] = &["avfdeviceprovider"];

/// The provider chain for the platform this binary was built for. Any OS that
/// is neither Windows nor macOS falls back to the Linux chain (v4l2/PipeWire
/// are the only camera providers there).
pub fn platform_camera_providers() -> &'static [&'static str] {
    if cfg!(target_os = "windows") {
        WINDOWS_CAMERA_PROVIDERS
    } else if cfg!(target_os = "macos") {
        MACOS_CAMERA_PROVIDERS
    } else {
        LINUX_CAMERA_PROVIDERS
    }
}

/// Which element property of `element_factory` carries the device path from
/// [`CameraDevice::device_path`]. The providers hand out platform paths
/// (`/dev/video0`, a PipeWire node path, a KS/MF symbolic link, an AVFoundation
/// unique id) that only the matching property of the consuming element
/// understands — `start_camera_capture` builds the `parse_launch` string from
/// this table, so it is pinned by `tests/camera.rs`.
pub fn device_property_for(element_factory: &str) -> &'static str {
    match element_factory {
        // `device` is v4l2's path property (the historical default), and it
        // is also what dshowvideosrc calls its "@device:..." moniker path.
        "v4l2src" => "device",
        "dshowvideosrc" => "device",
        // pipewiresrc has no `device` property at all; it is called `path`.
        "pipewiresrc" => "path",
        // Kernel Streaming wants the symbolic link, not an index or name.
        "ksvideosrc" => "device-path",
        // Media Foundation hands out `@device:sw:{...}` paths and its source
        // takes them under the same name (gst-launch's suggestion line prints
        // `mfvideosrc device-path='...'`).
        "mfvideosrc" => "device-path",
        // AVFoundation devices are addressed by AVCaptureDevice unique id
        // (`device-index` is deprecated and non-functional since 1.30).
        "avfvideosrc" => "unique-id",
        // Unknown elements keep the historical behaviour: `device`.
        _ => "device",
    }
}

/// Enumerate cameras on this platform (issue #318).
///
/// Probes [`platform_camera_providers`] in order and returns the devices of
/// the first provider that finds any. Never mixes two providers in one list.
pub fn list_cameras() -> Vec<CameraDevice> {
    let _ = gst::init();
    list_cameras_with(platform_camera_providers(), gst_devices_for_provider)
}

/// Injection seam for [`list_cameras`]: probe an explicit provider chain with
/// an arbitrary lookup instead of GStreamer. This is what lets the regression
/// tests feed a stub provider on a machine without cameras (or without a
/// GStreamer registry), while the fallback-chain contract stays under test.
pub fn list_cameras_with<F>(providers: &[&str], mut lookup: F) -> Vec<CameraDevice>
where
    F: FnMut(&str) -> Vec<CameraDevice>,
{
    for provider in providers {
        let devices = lookup(provider);
        if !devices.is_empty() {
            // Fallback chain: the first provider that sees cameras owns the
            // list. Deduplicate by device path across the whole result, not
            // just adjacent entries (the old `dedup_by` missed a repeat that
            // was separated by another device).
            let mut seen: HashSet<String> = HashSet::new();
            let mut unique = Vec::new();
            for device in devices {
                if seen.insert(device.device_path.clone()) {
                    unique.push(device);
                }
            }
            return unique;
        }
    }
    Vec::new()
}

/// GStreamer lookup for one device provider: `None` (unknown factory) yields
/// an empty list so the chain moves on to the next provider.
fn gst_devices_for_provider(provider: &str) -> Vec<CameraDevice> {
    let Some(factory) = gst::DeviceProviderFactory::by_name(provider) else {
        return Vec::new();
    };
    let mut devices = Vec::new();
    for device in factory.devices() {
        let class = device.device_class().to_string();
        if !(class.contains("Video") || class.contains("Source")) {
            continue;
        }
        devices.push(CameraDevice {
            name: device.display_name().to_string(),
            element_factory: element_factory_for(&device, provider),
            device_path: device.property::<String>("device-path"),
            supported_frame_rates: frame_rates_from_caps(device.caps()),
        });
    }
    devices
}

fn fraction_floor(fraction: &gst::Fraction) -> Option<u32> {
    let numer = fraction.numer();
    let denom = fraction.denom();
    if numer <= 0 || denom <= 0 {
        return None;
    }
    let fps = u32::try_from(numer / denom).ok()?;
    (fps > 0).then_some(fps)
}

fn fraction_ceil(fraction: &gst::Fraction) -> Option<u32> {
    let numer = i64::from(fraction.numer());
    let denom = i64::from(fraction.denom());
    if numer <= 0 || denom <= 0 {
        return None;
    }
    let fps = u32::try_from((numer + denom - 1) / denom).ok()?;
    (fps > 0).then_some(fps)
}

fn integer_frame_rate(fraction: &gst::Fraction) -> Option<u32> {
    let numer = fraction.numer();
    let denom = fraction.denom();
    if numer <= 0 || denom <= 0 || numer % denom != 0 {
        return None;
    }
    let fps = u32::try_from(numer / denom).ok()?;
    (fps > 0 && fps <= MAX_REPORTED_FRAME_RATE).then_some(fps)
}

/// Integer frame rates advertised by a device's GStreamer caps.
///
/// Caps report fixed fractions (`30/1`, `60/1`), lists of fractions or ranges
/// (`[15/1, 60/1]`). Fixed rates must be exact integers because
/// [`CameraConfig::fps`] is integral; ranges expand to the integers they cover.
fn frame_rates_from_caps(caps: Option<gst::Caps>) -> Vec<u32> {
    let Some(caps) = caps else {
        return Vec::new();
    };
    let mut rates = Vec::new();
    for structure in caps.iter() {
        if let Ok(fraction) = structure.get::<gst::Fraction>("framerate") {
            push_integer_rate(&fraction, &mut rates);
        }
        if let Ok(range) = structure.get::<gst::FractionRange>("framerate") {
            push_rate_range(&range, &mut rates);
        }
        if let Ok(list) = structure.get::<gst::List>("framerate") {
            for value in list.iter() {
                if let Ok(fraction) = value.get::<gst::Fraction>() {
                    push_integer_rate(&fraction, &mut rates);
                }
                if let Ok(range) = value.get::<gst::FractionRange>() {
                    push_rate_range(&range, &mut rates);
                }
            }
        }
    }
    rates.sort_unstable();
    rates.dedup();
    rates
}

fn push_integer_rate(fraction: &gst::Fraction, rates: &mut Vec<u32>) {
    if let Some(fps) = integer_frame_rate(fraction) {
        rates.push(fps);
    }
}

fn push_rate_range(range: &gst::FractionRange, rates: &mut Vec<u32>) {
    let min = fraction_ceil(&range.min()).unwrap_or(0);
    let max = fraction_floor(&range.max())
        .unwrap_or(0)
        .min(MAX_REPORTED_FRAME_RATE);
    if min > 0 && min <= max {
        rates.extend(min..=max);
    }
}

/// The element that consumes a device: whatever the provider itself would
/// instantiate (`GstDevice` knows its own factory), falling back to the
/// provider's documented element when that factory cannot be created here
/// (plugin missing from a minimal install).
fn element_factory_for(device: &gst::Device, provider: &str) -> String {
    if let Ok(element) = device.create_element(None::<&str>) {
        if let Some(factory) = element.factory() {
            return factory.name().to_string();
        }
    }
    default_factory_for_provider(provider).to_string()
}

fn default_factory_for_provider(provider: &str) -> &'static str {
    match provider {
        "video4linux2deviceprovider" => "v4l2src",
        "pipewiredeviceprovider" => "pipewiresrc",
        "mfdeviceprovider" => "mfvideosrc",
        "ksdeviceprovider" => "ksvideosrc",
        "dshowdeviceprovider" => "dshowvideosrc",
        "avfdeviceprovider" => "avfvideosrc",
        _ => "v4l2src",
    }
}

/// Start capturing from `device` and return the frame receiver plus the handle
/// that stops the capture when dropped.
///
/// The pipeline is `<source> <device-property>="<path>" ! videoconvert !
/// capsfilter caps="video/x-raw,format=RGBA,..." ! appsink`, run on its own
/// thread. Width and height above zero are appended to the caps. The frame
/// rate comes from [`CameraConfig::effective_fps`]: a supported request is
/// kept, while a zero or unsupported rate uses a supported fallback and logs a
/// warning when a requested rate was replaced. If the provider exposed no
/// frame rates, `fps == 0` still leaves the rate to the device. The appsink
/// keeps at most one buffer and drops what the consumer has not collected yet,
/// so a slow consumer receives the newest frame instead of a growing backlog.
///
/// Failures are logged and end the thread: a pipeline that cannot be built (a
/// wrong device property is a parse error) or cannot reach `Playing` leaves the
/// returned receiver yielding `None`, and the handle stays harmless to drop.
/// Samples whose caps carry no usable width or height, or whose buffer is
/// empty, are skipped, so every [`CameraFrame`] has non-zero dimensions.
pub fn start_camera_capture(
    device: &CameraDevice,
    config: &CameraConfig,
) -> (mpsc::Receiver<CameraFrame>, CameraCaptureHandle) {
    let _ = gst::init();
    let (tx, rx) = mpsc::channel::<CameraFrame>();
    let stop = Arc::new(Mutex::new(false));
    let stop_clone = stop.clone();

    let device_path = device.device_path.clone();
    let factory_name = device.element_factory.clone();
    let width = config.width;
    let height = config.height;
    let requested_fps = config.fps;
    let fps = config.effective_fps(&device.supported_frame_rates);
    if requested_fps > 0 && fps != requested_fps {
        tracing::warn!(
            requested_fps,
            fallback_fps = fps,
            device = %device.name,
            "Requested camera frame rate is not supported by the device; using fallback"
        );
    } else if requested_fps == 0 && fps > 0 {
        tracing::debug!(
            fallback_fps = fps,
            device = %device.name,
            "Using fallback camera frame rate for the new capture"
        );
    }

    let handle = CameraCaptureHandle { stop };

    thread::spawn(move || {
        let mut caps_str = "video/x-raw,format=RGBA".to_string();
        if width > 0 {
            caps_str.push_str(&format!(",width={}", width));
        }
        if height > 0 {
            caps_str.push_str(&format!(",height={}", height));
        }
        if fps > 0 {
            caps_str.push_str(&format!(",framerate={}/1", fps));
        }

        // Each element names its device property differently (v4l2src `device`,
        // pipewiresrc `path`, ksvideosrc `device-path`, avfvideosrc `unique-id`);
        // a wrong name is a parse error, so the property comes from the table
        // instead of being hard-coded (issue #318).
        let device_property = device_property_for(&factory_name);
        let pipeline_str = format!(
            "{} {}=\"{}\" ! videoconvert ! capsfilter caps=\"{}\" ! appsink name=camera_sink",
            factory_name, device_property, device_path, caps_str
        );

        let pipeline = match gst::parse::launch(&pipeline_str) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!(error = ?e, "Camera pipeline creation failed");
                return;
            }
        };

        let pipeline = pipeline.dynamic_cast::<gst::Pipeline>().unwrap();
        let appsink = pipeline
            .by_name("camera_sink")
            .unwrap()
            .dynamic_cast::<gst_app::AppSink>()
            .unwrap();

        appsink.set_property("drop", true);
        appsink.set_property("max-buffers", 1u32);

        if pipeline.set_state(gst::State::Playing).is_err() {
            tracing::error!("Camera pipeline failed to enter Playing state");
            return;
        }

        loop {
            if *stop_clone.lock().unwrap() {
                break;
            }

            match appsink.try_pull_sample(gst::ClockTime::from_mseconds(33)) {
                Some(sample) => {
                    if let Some(buffer) = sample.buffer() {
                        if let Ok(map) = buffer.map_readable() {
                            let data = map.as_slice().to_vec();
                            if let Some(caps) = sample.caps() {
                                if let Some(structure) = caps.structure(0) {
                                    let w = structure.get::<i32>("width").unwrap_or(0) as u32;
                                    let h = structure.get::<i32>("height").unwrap_or(0) as u32;
                                    if w > 0 && h > 0 && !data.is_empty() {
                                        let _ = tx.send(CameraFrame {
                                            data,
                                            width: w,
                                            height: h,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                None => {
                    thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }

        let _ = pipeline.set_state(gst::State::Null);
    });

    (rx, handle)
}

/// Handle that keeps a [`start_camera_capture`] thread running.
///
/// Dropping it is the only way to stop the capture — there is no `stop()`
/// method — and it is enough: the thread notices within one sample timeout
/// (~33 ms) and returns its pipeline to `Null`. The receiver can be dropped
/// independently; frames it no longer collects are simply discarded.
pub struct CameraCaptureHandle {
    stop: Arc<Mutex<bool>>,
}

impl Drop for CameraCaptureHandle {
    fn drop(&mut self) {
        *self.stop.lock().unwrap() = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rates_from_caps_handles_fixed_fractions_and_ranges() {
        let _ = gst::init();
        let caps: gst::Caps = "video/x-raw, framerate=(fraction)30/1; \
             video/x-raw, framerate=(fraction)[15/1, 20/1]"
            .parse()
            .expect("valid caps");
        assert_eq!(
            frame_rates_from_caps(Some(caps)),
            vec![15, 16, 17, 18, 19, 20, 30]
        );

        let listed: gst::Caps = "video/x-raw, framerate=(fraction){ 30/1, 60/1 }"
            .parse()
            .expect("valid list caps");
        assert_eq!(frame_rates_from_caps(Some(listed)), vec![30, 60]);

        let fractional: gst::Caps = "video/x-raw, framerate=(fraction)30000/1001"
            .parse()
            .expect("valid caps");
        assert!(frame_rates_from_caps(Some(fractional)).is_empty());
        assert!(frame_rates_from_caps(None).is_empty());
    }
}
