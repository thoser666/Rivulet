//! Per-region parity gate: a composed scene through the real encode path.
//!
//! The Live picture paints exactly the pixels [`SceneSnapshot::render_rgba`]
//! produces (the GUI suite pins that pixel for pixel in
//! `rivulet-gui/src/app/program_picture.rs`), so that frame is the preview's
//! reference here. This suite composes a scene with one region per failure
//! mode, runs it through the engine's own RGBA-to-H.264/MP4 branch, decodes
//! the file and compares each region against the reference:
//!
//! - **flat**: a solid tile. Catches a range or matrix error (a lifted or
//!   crushed picture) that a textured region would hide in its own noise.
//! - **edge**: a sharp near-black/near-white boundary. Catches chroma siting,
//!   ringing from a wrong scaler, and a nearest-sampled conversion.
//! - **colour**: saturated primary patches. Catches a matrix mismatch, which
//!   moves saturated colours far more than greys (measured as ΔE, so a hue
//!   shift is not averaged away by a bright channel).
//! - **text**: thin, high-contrast glyph strokes, the frame content that loses
//!   the most to 4:2:0 subsampling and DCT quantisation. Catches a bitrate or
//!   subsampling regression that flat areas survive.
//!
//! Each region has its own PSNR floor and mean ΔE ceiling: a single global
//! threshold either lets a range error through on flat areas or fails on text
//! that no encoder can reproduce exactly.
//!
//! The suite skips itself when this GStreamer installation cannot encode or
//! decode H.264 (no `x264enc`/`mp4mux`, or no `avdec_h264`/`qtdemux`), like the
//! colourimetry suite next to it.

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use rivulet_core::{
    RateControl, Scene, SceneSnapshot, SnapshotFrame, Source, SourceKind, SourceManager, Transform,
    VideoCodec, VideoEncoder,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FPS: u32 = 30;
const FRAMES: u64 = 6;

/// Bitrate for the gate. A 720p still frame at this rate leaves the codec
/// enough headroom that the thresholds below measure the pipeline, not a
/// starved encoder.
const BITRATE_KBPS: u32 = 8_000;

/// One measured region of the composed canvas.
struct Region {
    name: &'static str,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    /// Lowest acceptable PSNR in dB against the preview frame.
    psnr_min: f64,
    /// Highest acceptable mean CIE76 ΔE against the preview frame.
    delta_e_max: f64,
}

/// The regions the gate checks. Coordinates are canvas pixels and sit inside
/// the layer that paints them, away from the region borders (a border belongs
/// to the layer edge, which is not what each row is measuring).
///
/// The thresholds are the measured round trip (GStreamer 1.28, `x264enc` at
/// 8 Mbit/s, BT.709 limited) minus headroom: flat 35.3 dB / dE 1.5, edge
/// 37.6 dB / dE 1.2, colour 29.1 dB / dE 2.6, text 35.9 dB / dE 1.1. They are
/// floors against a range or matrix error, not a quality target: a full-range
/// or BT.601 mismatch lands 8 dB and several dE below them.
const REGIONS: [Region; 4] = [
    // The solid colour tile: any range or matrix error shows up here first.
    Region {
        name: "flat",
        x: 40,
        y: 40,
        width: 240,
        height: 640,
        psnr_min: 32.0,
        delta_e_max: 2.5,
    },
    // Around the vertical near-black/near-white boundary, including the
    // ringing either side of it.
    Region {
        name: "edge",
        x: 520,
        y: 60,
        width: 80,
        height: 240,
        psnr_min: 30.0,
        delta_e_max: 4.0,
    },
    // The saturated patch chart: the region a matrix error moves most.
    Region {
        name: "colour",
        x: 800,
        y: 20,
        width: 480,
        height: 320,
        psnr_min: 25.0,
        delta_e_max: 4.0,
    },
    // The glyph strokes, the thinnest detail in the frame.
    Region {
        name: "text",
        x: 640,
        y: 510,
        width: 320,
        height: 60,
        psnr_min: 28.0,
        delta_e_max: 6.0,
    },
];

/// Layer rectangles on the 1280x720 canvas. Every frame is 1:1 with its layer,
/// so the gate measures the encode path and not the compositor's scaler.
const FLAT_RECT: (f32, f32, f32, f32) = (0.0, 0.0, 320.0, 720.0);
const EDGE_RECT: (f32, f32, f32, f32) = (320.0, 0.0, 480.0, 360.0);
const COLOUR_RECT: (f32, f32, f32, f32) = (800.0, 0.0, 480.0, 360.0);
const TEXT_RECT: (f32, f32, f32, f32) = (320.0, 360.0, 960.0, 360.0);

/// The saturated patches of the colour region, left to right.
const PATCHES: [[u8; 4]; 6] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
    [0, 255, 255, 255],
    [128, 128, 128, 255],
];

/// A 5x7 pixel font for the glyph frame: `#` is a lit pixel. The real text
/// renderer uploads a bitmap of the same shape to the Text layer, so the frame
/// path and the layer kind are the production ones.
const GLYPHS: [[&str; 7]; 7] = [
    // R
    [
        "####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#",
    ],
    // I
    [
        "#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####",
    ],
    // V
    [
        "#...#", "#...#", "#...#", "#...#", ".#.#.", ".#.#.", "..#..",
    ],
    // U
    [
        "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###.",
    ],
    // L
    [
        "#....", "#....", "#....", "#....", "#....", "#....", "#####",
    ],
    // E
    [
        "#####", "#....", "#....", "####.", "#....", "#....", "#####",
    ],
    // T
    [
        "#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#..",
    ],
];

/// Glyph scale and gap, in pixels: 6 px strokes are thin enough to exercise
/// 4:2:0 and DCT without disappearing.
const GLYPH_SCALE: u32 = 6;
const GLYPH_GAP: u32 = 12;

fn fill(frame: &mut [u8], width: u32, x: u32, y: u32, w: u32, h: u32, colour: [u8; 4]) {
    for row in y..y + h {
        for column in x..x + w {
            let offset = ((row * width + column) * 4) as usize;
            frame[offset..offset + 4].copy_from_slice(&colour);
        }
    }
}

/// The sharp edge frame: near-black left half, near-white right half.
fn edge_frame(width: u32, height: u32) -> Vec<u8> {
    let mut frame = vec![0u8; (width * height * 4) as usize];
    fill(
        &mut frame,
        width,
        0,
        0,
        width / 2,
        height,
        [16, 16, 16, 255],
    );
    fill(
        &mut frame,
        width,
        width / 2,
        0,
        width - width / 2,
        height,
        [235, 235, 235, 255],
    );
    frame
}

/// The colour chart frame: one saturated column per patch.
fn colour_frame(width: u32, height: u32) -> Vec<u8> {
    let mut frame = vec![0u8; (width * height * 4) as usize];
    let stripe = width / PATCHES.len() as u32;
    for (index, patch) in PATCHES.iter().enumerate() {
        let x = index as u32 * stripe;
        let w = if index + 1 == PATCHES.len() {
            width - x
        } else {
            stripe
        };
        fill(&mut frame, width, x, 0, w, height, *patch);
    }
    frame
}

/// The glyph frame: the word "RIVULET" in light strokes on a dark plate.
fn text_frame(width: u32, height: u32) -> Vec<u8> {
    let mut frame = vec![0u8; (width * height * 4) as usize];
    fill(&mut frame, width, 0, 0, width, height, [12, 12, 12, 255]);
    let glyph_width = 5 * GLYPH_SCALE;
    let glyph_height = 7 * GLYPH_SCALE;
    let line_width = GLYPHS.len() as u32 * glyph_width + (GLYPHS.len() as u32 - 1) * GLYPH_GAP;
    let left = (width - line_width) / 2;
    let top = (height - glyph_height) / 2;
    for (index, glyph) in GLYPHS.iter().enumerate() {
        let x = left + index as u32 * (glyph_width + GLYPH_GAP);
        for (row, line) in glyph.iter().enumerate() {
            for (column, pixel) in line.chars().enumerate() {
                if pixel != '#' {
                    continue;
                }
                fill(
                    &mut frame,
                    width,
                    x + column as u32 * GLYPH_SCALE,
                    top + row as u32 * GLYPH_SCALE,
                    GLYPH_SCALE,
                    GLYPH_SCALE,
                    [235, 235, 235, 255],
                );
            }
        }
    }
    frame
}

/// Compose the gate scene and return the frame the preview paints.
///
/// Four layers, one per region: a colour tile (flat), a capture with a hard
/// boundary (edge), a capture with a patch chart (colour) and a Text layer
/// carrying a glyph frame (text).
fn composed_scene() -> Vec<u8> {
    let scene = Scene::new("Parity".to_string());
    let mut sources = SourceManager::new();

    let flat = sources.add_source(Source::new("Tile".to_string(), SourceKind::Color));
    sources.bind_source(
        flat,
        scene.id,
        Some(Transform::new(
            FLAT_RECT.0,
            FLAT_RECT.1,
            FLAT_RECT.2,
            FLAT_RECT.3,
        )),
    );

    let edge = sources.add_source(Source::new("Edge".to_string(), SourceKind::ScreenCapture));
    sources.bind_source(
        edge,
        scene.id,
        Some(Transform::new(
            EDGE_RECT.0,
            EDGE_RECT.1,
            EDGE_RECT.2,
            EDGE_RECT.3,
        )),
    );

    let colour = sources.add_source(Source::new("Chart".to_string(), SourceKind::ScreenCapture));
    sources.bind_source(
        colour,
        scene.id,
        Some(Transform::new(
            COLOUR_RECT.0,
            COLOUR_RECT.1,
            COLOUR_RECT.2,
            COLOUR_RECT.3,
        )),
    );

    let text = sources.add_source(Source::new("Text".to_string(), SourceKind::Text));
    sources.bind_source(
        text,
        scene.id,
        Some(Transform::new(
            TEXT_RECT.0,
            TEXT_RECT.1,
            TEXT_RECT.2,
            TEXT_RECT.3,
        )),
    );

    let frames: HashMap<Uuid, SnapshotFrame> = [
        (
            edge,
            SnapshotFrame::new(
                EDGE_RECT.2 as u32,
                EDGE_RECT.3 as u32,
                edge_frame(EDGE_RECT.2 as u32, EDGE_RECT.3 as u32),
            ),
        ),
        (
            colour,
            SnapshotFrame::new(
                COLOUR_RECT.2 as u32,
                COLOUR_RECT.3 as u32,
                colour_frame(COLOUR_RECT.2 as u32, COLOUR_RECT.3 as u32),
            ),
        ),
        (
            text,
            SnapshotFrame::new(
                TEXT_RECT.2 as u32,
                TEXT_RECT.3 as u32,
                text_frame(TEXT_RECT.2 as u32, TEXT_RECT.3 as u32),
            ),
        ),
    ]
    .into_iter()
    .map(|(id, frame)| (id, frame.expect("the frames have RGBA layout")))
    .collect();

    let mut snapshot =
        SceneSnapshot::from_scene(&scene, &sources, "Default", "Default").with_size(WIDTH, HEIGHT);
    snapshot.attach_frames(&|id| frames.get(&id).cloned());
    snapshot.render_rgba()
}

/// A `parse_launch`-safe form of a filesystem path.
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
        BITRATE_KBPS,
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
        format!("video/x-raw,format=RGBA,width={WIDTH},height={HEIGHT},framerate={FPS}/1")
            .parse::<gst::Caps>()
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
                gst::ClockTime::from_seconds(30),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            )
        })
        .is_some_and(|message| matches!(message.view(), gst::MessageView::Eos(..)));
    let _ = pipeline.set_state(gst::State::Null);
    eos
}

/// Decode the file and return its first frame as RGBA plus the caps the H.264
/// parser read out of the bitstream. `None` when the file cannot be decoded.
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
            gst::ClockTime::from_seconds(30),
            &[gst::MessageType::Eos, gst::MessageType::Error],
        );
    }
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

/// Peak signal-to-noise ratio over the RGB channels of one region.
fn region_psnr(reference: &[u8], decoded: &[u8], region: &Region) -> f64 {
    let mut squared = 0.0;
    let mut samples = 0u64;
    for y in region.y..region.y + region.height {
        for x in region.x..region.x + region.width {
            let offset = ((y * WIDTH + x) * 4) as usize;
            for channel in 0..3 {
                let delta =
                    f64::from(reference[offset + channel]) - f64::from(decoded[offset + channel]);
                squared += delta * delta;
                samples += 1;
            }
        }
    }
    let mse = squared / samples as f64;
    if mse <= f64::EPSILON {
        99.0
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    }
}

/// sRGB (8-bit) to CIELAB under D65.
fn srgb_to_lab(pixel: &[u8]) -> [f64; 3] {
    let linear = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(pixel[0]), linear(pixel[1]), linear(pixel[2]));
    let x = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
    let z = 0.019_333_9 * r + 0.119_192_0 * g + 0.950_304_1 * b;
    let f = |value: f64| {
        if value > 216.0 / 24_389.0 {
            value.cbrt()
        } else {
            (24_389.0 / 27.0 * value + 16.0) / 116.0
        }
    };
    let fx = f(x / 0.950_47);
    let fy = f(y);
    let fz = f(z / 1.088_83);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Mean CIE76 ΔE over one region.
fn region_delta_e(reference: &[u8], decoded: &[u8], region: &Region) -> f64 {
    let mut total = 0.0;
    let mut samples = 0u64;
    for y in region.y..region.y + region.height {
        for x in region.x..region.x + region.width {
            let offset = ((y * WIDTH + x) * 4) as usize;
            let a = srgb_to_lab(&reference[offset..offset + 4]);
            let b = srgb_to_lab(&decoded[offset..offset + 4]);
            total += ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            samples += 1;
        }
    }
    total / samples as f64
}

/// The luma range of one region of the reference frame: a scene that failed to
/// compose would otherwise satisfy any threshold on two identical flat frames.
fn region_range(frame: &[u8], region: &Region) -> (u8, u8) {
    let mut low = 255u8;
    let mut high = 0u8;
    for y in region.y..region.y + region.height {
        for x in region.x..region.x + region.width {
            let offset = ((y * WIDTH + x) * 4) as usize;
            let luma = ((u32::from(frame[offset]) * 299
                + u32::from(frame[offset + 1]) * 587
                + u32::from(frame[offset + 2]) * 114)
                / 1000) as u8;
            low = low.min(luma);
            high = high.max(luma);
        }
    }
    (low, high)
}

/// True when every element the round trip needs can actually be created.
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
fn a_decoded_frame_keeps_every_region_of_the_preview() {
    if !elements_present() {
        eprintln!("skipping: this GStreamer cannot encode or decode H.264");
        return;
    }
    let path =
        std::env::temp_dir().join(format!("rivulet_encoder_parity_{}.mp4", std::process::id()));
    let preview = composed_scene();

    // The regions must actually carry the content they measure: a flat area is
    // uniform, the other three have to span a real luma range. Two identical
    // blank frames would otherwise satisfy every threshold below.
    let expectations: [(&str, u8, u8); 4] = [
        ("flat", 0, 2),
        ("edge", 150, 255),
        ("colour", 150, 255),
        ("text", 150, 255),
    ];
    for (region, (_, minimum_range, maximum_range)) in REGIONS.iter().zip(expectations) {
        let (low, high) = region_range(&preview, region);
        let range = high - low;
        assert!(
            range >= minimum_range && range <= maximum_range,
            "region {} must carry its pattern in the preview, got luma {low}..{high}",
            region.name
        );
    }

    assert!(
        encode(&preview, &path),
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
        preview.len(),
        "the decoded frame must have the composed geometry"
    );

    let mut report = String::new();
    let mut failures = Vec::new();
    for region in &REGIONS {
        let psnr = region_psnr(&preview, &decoded, region);
        let delta_e = region_delta_e(&preview, &decoded, region);
        report.push_str(&format!(
            "  {:<7} PSNR {psnr:6.2} dB (min {:5.1})   mean dE {delta_e:5.2} (max {:5.1})\n",
            region.name, region.psnr_min, region.delta_e_max
        ));
        if psnr < region.psnr_min {
            failures.push(format!(
                "{}: PSNR {psnr:.2} dB is below the {:.1} dB floor",
                region.name, region.psnr_min
            ));
        }
        if delta_e > region.delta_e_max {
            failures.push(format!(
                "{}: mean dE {delta_e:.2} is above the {:.1} ceiling",
                region.name, region.delta_e_max
            ));
        }
    }
    eprintln!("preview-versus-file parity:\n{report}");

    assert!(
        failures.is_empty(),
        "the decoded file no longer matches the preview:\n{}\n{report}",
        failures.join("\n")
    );
}
