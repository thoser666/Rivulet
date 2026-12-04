//! Colour contract of the RGBA-to-YUV encode path.
//!
//! The Live picture paints the composed frame as full-range RGBA (sRGB). The
//! encoder receives exactly those pixels through `appsrc`; its input caps pin
//! BT.709 with limited range, so the conversion is explicit and the bitstream
//! states the matrix it was written with. This suite runs one composed frame
//! through the real encode pipeline, decodes the file again, compares the
//! patches and asserts the file itself declares BT.709.
//!
//! The colour comparison alone would not catch a missing pin at every
//! geometry: at SD the decoder's fallback assumptions happen to match the
//! encoder's default, so an unpinned file can still decode correctly here. The
//! declaration assertion is what catches that case - it is the signal a player
//! reads before it chooses a matrix.
//!
//! The suite skips itself when this GStreamer installation cannot encode or
//! decode H.264 (no `x264enc`/`mp4mux`, or no `avdec_h264`/`qtdemux`), the same
//! way the golden-frame suite skips a host without the elements it needs.

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use rivulet_core::{RateControl, VideoCodec, VideoEncoder};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const FPS: u32 = 30;
const FRAMES: u64 = 6;

/// A flat patch per column: near-black, mid grey and near-white catch a range
/// mismatch (values written limited and read full are lifted, values written
/// full and read limited are crushed), the three primaries catch a matrix
/// mismatch (BT.601 and BT.709 disagree most on saturated colours).
const PATCHES: [(&str, [u8; 4]); 6] = [
    ("near-black", [16, 16, 16, 255]),
    ("mid grey", [128, 128, 128, 255]),
    ("near-white", [235, 235, 235, 255]),
    ("red", [255, 0, 0, 255]),
    ("green", [0, 255, 0, 255]),
    ("blue", [0, 0, 255, 255]),
];

/// Per-channel tolerance for the round trip: 4:2:0 subsampling and the YUV
/// quantization. Measured on GStreamer 1.28 with `x264enc` at 4 Mbit/s, the
/// widest delta is five levels (a primary at 255 decodes to 250).
const TOLERANCE: i32 = 8;

/// Width of one patch column.
fn stripe_width() -> usize {
    WIDTH as usize / PATCHES.len()
}

/// The frame the compositor would hand the encoder: vertical colour patches,
/// opaque, full-range RGBA.
fn composed_frame() -> Vec<u8> {
    let width = WIDTH as usize;
    let mut frame = vec![0u8; width * HEIGHT as usize * 4];
    for y in 0..HEIGHT as usize {
        for x in 0..width {
            let patch = PATCHES[(x / stripe_width()).min(PATCHES.len() - 1)].1;
            let offset = (y * width + x) * 4;
            frame[offset..offset + 4].copy_from_slice(&patch);
        }
    }
    frame
}

/// A `parse_launch`-safe form of a filesystem path: `parse_launch` treats `\`
/// as an escape, and the temp directory is a Windows path on CI.
fn pipeline_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// One frame on the engine's 30 fps cadence, ready for `appsrc`.
fn stamped_buffer(frame: &[u8], index: u64) -> Option<gst::Buffer> {
    let mut buffer = gst::Buffer::with_size(frame.len()).ok()?;
    {
        let buffer_ref = buffer.get_mut()?;
        buffer_ref.set_pts(gst::ClockTime::from_nseconds(
            index * 1_000_000_000 / FPS as u64,
        ));
        buffer_ref.set_duration(gst::ClockTime::from_nseconds(1_000_000_000 / FPS as u64));
        let mut map = buffer_ref.map_writable().ok()?;
        map.as_mut_slice().copy_from_slice(frame);
    }
    Some(buffer)
}

/// Encode the frame through the same fragments the engine builds its video
/// branch from. Returns `false` when the pipeline cannot finish the file.
fn encode(frame: &[u8], path: &Path) -> bool {
    let caps = VideoEncoder::Software.input_caps_fragment_for_codec(VideoCodec::H264);
    let encoder = VideoEncoder::Software.branch_fragment_for_codec_rc(
        VideoCodec::H264,
        4_000,
        RateControl::default(),
    );
    let description = format!(
        "appsrc name=video_src format=time is-live=true do-timestamp=true \
         caps=\"video/x-raw,format=RGBA,width={WIDTH},height={HEIGHT},framerate={FPS}/1\" \
         ! videoconvert ! {caps} ! {encoder} ! queue ! mp4mux \
         ! filesink location=\"{}\"",
        pipeline_path(path)
    );
    let Ok(pipeline) = gst::parse::launch(&description) else {
        return false;
    };
    let Ok(pipeline) = pipeline.downcast::<gst::Pipeline>() else {
        return false;
    };
    let Some(appsrc) = pipeline
        .by_name("video_src")
        .and_then(|element| element.downcast::<gst_app::AppSrc>().ok())
    else {
        return false;
    };
    let Ok(caps) =
        "video/x-raw,format=RGBA,width=320,height=240,framerate=30/1".parse::<gst::Caps>()
    else {
        return false;
    };
    appsrc.set_caps(Some(&caps));

    if pipeline.set_state(gst::State::Playing).is_err() {
        return false;
    }
    for index in 0..FRAMES {
        let Some(buffer) = stamped_buffer(frame, index) else {
            return false;
        };
        // The first push can race the transition to PLAYING under load; the
        // engine retries the same way, with a fresh stamped buffer.
        let mut result = appsrc.push_buffer(buffer);
        for _ in 0..3 {
            if result.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
            let Some(retry) = stamped_buffer(frame, index) else {
                return false;
            };
            result = appsrc.push_buffer(retry);
        }
        if result.is_err() {
            let _ = pipeline.set_state(gst::State::Null);
            return false;
        }
    }
    let _ = appsrc.end_of_stream();

    let eos = pipeline
        .bus()
        .and_then(|bus| {
            bus.timed_pop_filtered(
                gst::ClockTime::from_seconds(20),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            )
        })
        .is_some_and(|message| matches!(message.view(), gst::MessageView::Eos(..)));
    let _ = pipeline.set_state(gst::State::Null);
    eos
}

/// Decode the file and return its first frame as RGBA plus the caps the H.264
/// parser read out of the bitstream (where a player looks for the matrix and
/// range). `None` when the file cannot be decoded.
fn decode(path: &Path) -> Option<(Vec<u8>, String)> {
    let description = format!(
        "filesrc location=\"{}\" ! qtdemux ! h264parse name=video_parser ! avdec_h264 \
         ! videoconvert ! video/x-raw,format=RGBA ! appsink name=decoded max-buffers=1",
        pipeline_path(path)
    );
    let pipeline = gst::parse::launch(&description)
        .ok()?
        .downcast::<gst::Pipeline>()
        .ok()?;
    let sink = pipeline
        .by_name("decoded")?
        .downcast::<gst_app::AppSink>()
        .ok()?;

    let decoded: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let sink_decoded = decoded.clone();
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let Ok(sample) = sink.pull_sample() else {
                    return Ok(gst::FlowSuccess::Ok);
                };
                let Some(buffer) = sample.buffer() else {
                    return Ok(gst::FlowSuccess::Ok);
                };
                let Ok(map) = buffer.map_readable() else {
                    return Ok(gst::FlowSuccess::Ok);
                };
                let mut slot = sink_decoded.lock().unwrap();
                if slot.is_none() {
                    *slot = Some(map.as_slice().to_vec());
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );

    if pipeline.set_state(gst::State::Playing).is_err() {
        return None;
    }
    if let Some(bus) = pipeline.bus() {
        let _ = bus.timed_pop_filtered(
            gst::ClockTime::from_seconds(20),
            &[gst::MessageType::Eos, gst::MessageType::Error],
        );
    }
    // Read the parsed caps while the pipeline still holds them: they carry the
    // colourimetry the encoder wrote into the stream.
    let colorimetry = pipeline
        .by_name("video_parser")
        .and_then(|element| element.static_pad("src"))
        .and_then(|pad| pad.current_caps())
        .map(|caps| caps.to_string())
        .unwrap_or_default();
    let _ = pipeline.set_state(gst::State::Null);
    drop(sink);

    let frame = decoded.lock().unwrap().clone()?;
    Some((frame, colorimetry))
}

/// True when every element the round trip needs can actually be created.
/// `make`, not `find`: a stale registry entry survives `find` but cannot build
/// a pipeline.
fn elements_present() -> bool {
    let _ = gst::init();
    [
        "appsrc",
        "videoconvert",
        "x264enc",
        "mp4mux",
        "filesink",
        "filesrc",
        "qtdemux",
        "h264parse",
        "avdec_h264",
        "appsink",
    ]
    .into_iter()
    .all(|name| gst::ElementFactory::make(name).build().is_ok())
}

#[test]
fn a_decoded_frame_keeps_the_composed_colours() {
    if !elements_present() {
        return;
    }
    let path = std::env::temp_dir().join(format!(
        "rivulet_encoder_colorimetry_{}.mp4",
        std::process::id()
    ));
    let frame = composed_frame();

    assert!(
        encode(&frame, &path),
        "the encode pipeline must finish the file"
    );
    let decoded = decode(&path);
    let _ = std::fs::remove_file(&path);
    let (decoded, colorimetry) = decoded.expect("the file must decode");

    assert!(
        colorimetry.contains("colorimetry=(string)bt709"),
        "the bitstream must state BT.709 so a player does not guess: {colorimetry}"
    );

    assert_eq!(
        decoded.len(),
        frame.len(),
        "the decoded frame must have the composed geometry"
    );
    let y = HEIGHT as usize / 2;
    for (index, (name, patch)) in PATCHES.iter().enumerate() {
        // Sample the middle of the patch: 4:2:0 interpolates chroma at the
        // column edges, which is a subsampling artifact rather than a colour
        // contract.
        let x = index * stripe_width() + stripe_width() / 2;
        let offset = (y * WIDTH as usize + x) * 4;
        let got = &decoded[offset..offset + 4];
        for channel in 0..3 {
            let delta = (i32::from(got[channel]) - i32::from(patch[channel])).abs();
            assert!(
                delta <= TOLERANCE,
                "patch {name}: composed {:?} decoded {:?} (channel {channel} off by {delta} > {TOLERANCE})",
                patch,
                got
            );
        }
    }
}
