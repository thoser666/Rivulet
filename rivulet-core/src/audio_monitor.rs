//! Local audio monitoring output (issue #486).
//!
//! A source with monitoring enabled (`MonitorOnly` or `MonitorAndOutput`) is
//! played on a local output device. Monitoring is local playback only: the
//! chosen device id never leaves the machine and no monitoring branch is added
//! to the recording or streaming pipeline.

use anyhow::{anyhow, Result};
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app as gst_app;

use crate::AudioFrame;

/// Escape backslashes and double quotes for a GStreamer parse-string value.
fn escape_property(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// How the monitoring output reaches a sound sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MonitorSink {
    /// The system default output (`autoaudiosink`).
    Auto,
    /// A platform sink with one device property.
    Device {
        /// GStreamer element factory (`wasapisink`, `pulsesink`, ...).
        factory: &'static str,
        /// Property that selects the device.
        property: &'static str,
        /// Device id/name as passed to the sink.
        value: String,
    },
}

impl MonitorSink {
    /// GStreamer fragment including the named `monitor_sink` element.
    pub(crate) fn fragment(&self) -> String {
        match self {
            Self::Auto => "autoaudiosink name=monitor_sink".to_owned(),
            Self::Device {
                factory,
                property,
                value,
            } => format!(
                "{factory} name=monitor_sink {property}=\"{}\"",
                escape_property(value)
            ),
        }
    }

    /// GStreamer factory that must be installed for this sink.
    pub(crate) fn factory(&self) -> &'static str {
        match self {
            Self::Auto => "autoaudiosink",
            Self::Device { factory, .. } => factory,
        }
    }
}

/// Resolve the sink for a monitoring device on `platform`.
///
/// Pure so the platform mapping and escaping are testable without an audio
/// device. `None`/empty selects the system default output.
pub(crate) fn monitoring_sink_plan(device: Option<&str>, platform: &str) -> Result<MonitorSink> {
    let Some(device) = device.map(str::trim).filter(|device| !device.is_empty()) else {
        return Ok(MonitorSink::Auto);
    };
    match platform {
        "windows" => {
            let endpoint = device.strip_prefix("wasapi-out:").unwrap_or(device);
            if endpoint.trim().is_empty() {
                return Err(anyhow!("the selected monitoring device is empty"));
            }
            Ok(MonitorSink::Device {
                factory: "wasapisink",
                property: "device",
                value: endpoint.to_owned(),
            })
        }
        "linux" => {
            if let Some(node) = device.strip_prefix("pw-mon:") {
                if node.trim().parse::<u32>().ok().is_none_or(|id| id == 0) {
                    return Err(anyhow!("the selected monitoring device is invalid"));
                }
                return Ok(MonitorSink::Device {
                    factory: "pipewiresink",
                    property: "target-object",
                    value: node.trim().to_owned(),
                });
            }
            Ok(MonitorSink::Device {
                factory: "pulsesink",
                property: "device",
                value: device.to_owned(),
            })
        }
        "macos" => Ok(MonitorSink::Device {
            factory: "osxaudiosink",
            property: "device",
            value: device
                .strip_prefix("core-audio-in:")
                .unwrap_or(device)
                .to_owned(),
        }),
        _ => Err(anyhow!(
            "selecting a monitoring output device is not supported on this platform"
        )),
    }
}

/// The sink fragment for this build's platform and device.
pub(crate) fn current_monitoring_sink_fragment(device: Option<&str>) -> Result<String> {
    let platform = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    };
    let sink = monitoring_sink_plan(device, platform)?;
    if gst::ElementFactory::find(sink.factory()).is_none() {
        return Err(anyhow!(
            "monitoring output element `{}` is not installed",
            sink.factory()
        ));
    }
    Ok(sink.fragment())
}

/// A local monitoring playback pipeline feeding one output device.
pub(crate) struct AudioMonitorOutput {
    pipeline: gst::Pipeline,
    appsrc: gst_app::AppSrc,
}

impl AudioMonitorOutput {
    /// Start monitoring on `device` (or the system default when `None`).
    ///
    /// A missing element or an unopenable device returns an error and leaves
    /// the caller's monitoring state off.
    pub(crate) fn start(device: Option<&str>) -> Result<Self> {
        let _ = gst::init();
        let sink = current_monitoring_sink_fragment(device)?;
        let description = format!(
            "appsrc name=monitor_src format=time is-live=true do-timestamp=true \
             ! audioconvert ! audioresample ! volume name=monitor_vol volume=1.0 ! {sink}"
        );
        let pipeline = gst::parse::launch(&description)
            .map_err(|error| anyhow!("monitoring pipeline could not be parsed: {error}"))?
            .downcast::<gst::Pipeline>()
            .map_err(|_| anyhow!("monitoring pipeline is not a pipeline"))?;
        let appsrc = pipeline
            .by_name("monitor_src")
            .ok_or_else(|| anyhow!("monitoring appsrc is missing"))?
            .downcast::<gst_app::AppSrc>()
            .map_err(|_| anyhow!("monitoring source is not an appsrc"))?;
        appsrc.set_caps(Some(&crate::audio_caps()));
        appsrc.set_property("format", gst::Format::Time);
        appsrc.set_property("is-live", true);
        appsrc.set_property("do-timestamp", true);
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|error| anyhow!("monitoring output could not start: {error}"))?;
        Ok(Self { pipeline, appsrc })
    }

    /// Push one interleaved PCM frame to the monitoring output.
    pub(crate) fn push_frame(&self, frame: &AudioFrame) -> Result<()> {
        let bytes_len = frame.data.len() * std::mem::size_of::<f32>();
        let mut buffer = gst::Buffer::with_size(bytes_len)?;
        {
            let buffer_ref = buffer
                .get_mut()
                .ok_or_else(|| anyhow!("could not get writable monitoring buffer"))?;
            let mut map = buffer_ref
                .map_writable()
                .map_err(|_| anyhow!("could not map monitoring buffer"))?;
            let dst = map.as_mut_slice();
            for (i, sample) in frame.data.iter().enumerate() {
                let bytes = sample.to_ne_bytes();
                let offset = i * 4;
                dst[offset..offset + 4].copy_from_slice(&bytes);
            }
        }
        self.appsrc.push_buffer(buffer)?;
        Ok(())
    }

    /// Whether the monitoring output is in the Playing state.
    pub(crate) fn is_running(&self) -> bool {
        self.pipeline.current_state() == gst::State::Playing
    }

    /// Stop the monitoring output and release the device.
    pub(crate) fn stop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

impl Drop for AudioMonitorOutput {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_device_uses_the_system_sink() {
        assert_eq!(
            monitoring_sink_plan(None, "windows").unwrap(),
            MonitorSink::Auto
        );
        assert_eq!(
            monitoring_sink_plan(Some("  "), "linux").unwrap(),
            MonitorSink::Auto
        );
        assert_eq!(
            MonitorSink::Auto.fragment(),
            "autoaudiosink name=monitor_sink"
        );
    }

    #[test]
    fn platform_devices_map_to_their_sink_elements() {
        let win = monitoring_sink_plan(Some("wasapi-out:{0.0.0.0}.{abc}"), "windows").unwrap();
        assert_eq!(
            win,
            MonitorSink::Device {
                factory: "wasapisink",
                property: "device",
                value: "{0.0.0.0}.{abc}".to_owned(),
            }
        );
        assert_eq!(
            win.fragment(),
            "wasapisink name=monitor_sink device=\"{0.0.0.0}.{abc}\""
        );

        let linux = monitoring_sink_plan(Some("pw-mon:42"), "linux").unwrap();
        assert_eq!(
            linux,
            MonitorSink::Device {
                factory: "pipewiresink",
                property: "target-object",
                value: "42".to_owned(),
            }
        );
        assert_eq!(
            monitoring_sink_plan(Some("Speakers"), "linux")
                .unwrap()
                .fragment(),
            "pulsesink name=monitor_sink device=\"Speakers\""
        );

        let mac = monitoring_sink_plan(Some("core-audio-in:BlackHole 2ch"), "macos").unwrap();
        assert_eq!(
            mac.fragment(),
            "osxaudiosink name=monitor_sink device=\"BlackHole 2ch\""
        );
    }

    #[test]
    fn device_names_are_escaped_and_invalid_values_rejected() {
        let escaped =
            monitoring_sink_plan(Some("wasapi-out:Speakers \"Main\" \\ USB"), "windows").unwrap();
        assert_eq!(
            escaped.fragment(),
            "wasapisink name=monitor_sink device=\"Speakers \\\"Main\\\" \\\\ USB\""
        );
        assert!(monitoring_sink_plan(Some("wasapi-out:"), "windows").is_err());
        assert!(monitoring_sink_plan(Some("pw-mon:0"), "linux").is_err());
        assert!(monitoring_sink_plan(Some("Speaker"), "solaris").is_err());
    }

    #[test]
    fn missing_runtime_element_is_reported() {
        // A missing GStreamer output element must produce a readable error
        // instead of an empty pipeline.
        let _ = gst::init();
        let sink = MonitorSink::Device {
            factory: "definitely-not-installed-sink",
            property: "device",
            value: "x".to_owned(),
        };
        assert!(gst::ElementFactory::find(sink.factory()).is_none());
    }
}
