//! Live scene composition for the recording and streaming output path.
//!
//! [`SceneSnapshot`] already turns a scene layout into
//! RGBA pixels; this module decides **which live picture fills which layer** and
//! keeps the result on one output canvas, so the encoder receives a stable
//! resolution while the scene dock decides what is on air.
//!
//! The GUI calls [`compose_scene`] once per captured frame, before the frame
//! reaches the recording/stream engine (both outputs share that pipeline).

use crate::scene_snapshot::scale_frame_into;
use crate::{Crop, Scene, SceneSnapshot, SnapshotFrame, SourceKind, SourceManager, Transform};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Output canvas of a composed live frame.
///
/// This is the scene editor's coordinate space, so a layer transform means the
/// same thing on screen and in the encoded picture. Recording and streaming
/// therefore run at 1920x1080 while composition is enabled, whatever the
/// capture source's native size is; turning composition off restores the raw
/// capture resolution.
pub const LIVE_CANVAS_WIDTH: u32 = 1920;
/// Height of the composed live canvas, the counterpart of
/// [`LIVE_CANVAS_WIDTH`].
pub const LIVE_CANVAS_HEIGHT: u32 = 1080;

/// One composed RGBA8 frame, ready for `process_raw_frame`.
#[derive(Debug, Clone, PartialEq)]
pub struct ComposedFrame {
    /// Canvas width in pixels (the composed picture, not the capture source).
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Row-major RGBA8 pixels, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// Whether `kind` is filled from the live capture picture.
///
/// Screen, game and webcam layers all show the picture the capture pipeline
/// just produced: they are the only live surface the engine has, so whichever
/// capture is running feeds them instead of leaving them as a layout tile.
pub fn accepts_live_capture(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::ScreenCapture | SourceKind::GameCapture | SourceKind::Webcam
    )
}

/// Whether `kind` can carry a real pixel frame in the live path at all.
///
/// The capture kinds take the live picture, a browser layer takes the newest
/// browser frame and a chat layer takes the frame the caller rendered from the
/// chat dock ([`crate::chat_overlay`]). Image, text, media, colour and audio
/// layers keep their stable layout tile until their platform renderers exist
/// ([#217](https://github.com/thoser666/Rivulet/issues/217)); returning `false`
/// here is what keeps them from being silently blanked.
pub fn accepts_live_frame(kind: &SourceKind) -> bool {
    accepts_live_capture(kind) || matches!(kind, SourceKind::Browser | SourceKind::Chat)
}

/// Compose `scene` into one encoded-frame candidate.
///
/// `capture` is the picture the capture pipeline just produced, `browsers` the
/// newest frame of every browser source keyed by its source id, so each
/// browser layer gets the picture of its own source and never another layer's.
/// Frames are attached to the visible layers whose kind accepts them; layers
/// without a frame keep their layout tile.
///
/// Returns `None` when the scene has no visible layer at all. The caller then
/// keeps the raw capture frame, so a misconfigured scene can never black out a
/// recording or a live stream.
pub fn compose_scene(
    scene: &Scene,
    sources: &SourceManager,
    collection: &str,
    profile: &str,
    capture: Option<&SnapshotFrame>,
    browsers: &HashMap<Uuid, SnapshotFrame>,
) -> Option<ComposedFrame> {
    compose_scene_with_chat(scene, sources, collection, profile, capture, browsers, None)
}

/// Compose a scene with a rendered chat frame for [`SourceKind::Chat`] layers.
///
/// [`compose_scene`] is this function without a chat frame: a chat layer then
/// keeps its layout tile, exactly like a capture layer without a capture.
/// `browsers` holds the newest frame of every browser source keyed by its
/// source id, so each browser layer gets its own source's picture. `chat` is
/// the frame [`crate::chat_overlay::render`] builds from the dock's bounded
/// message list, so the encoder composites the same pixels the Live picture
/// shows.
pub fn compose_scene_with_chat(
    scene: &Scene,
    sources: &SourceManager,
    collection: &str,
    profile: &str,
    capture: Option<&SnapshotFrame>,
    browsers: &HashMap<Uuid, SnapshotFrame>,
    chat: Option<&SnapshotFrame>,
) -> Option<ComposedFrame> {
    // The common recording is one game filling the canvas. That scene has no
    // layout to compose, so it takes the direct scale instead of the layer
    // walk, which costs ~230 ms for a 2560x1440 capture on a 1920x1080 canvas.
    if let Some(capture) = capture {
        if is_full_frame_capture_scene(scene, sources) {
            return Some(scale_onto_canvas(capture));
        }
    }
    let mut snapshot = SceneSnapshot::from_scene(scene, sources, collection, profile)
        .with_size(LIVE_CANVAS_WIDTH, LIVE_CANVAS_HEIGHT);
    // Audio layers belong to the scene but carry no picture: an audio-only
    // scene must keep the raw capture frame instead of replacing the show with
    // the canvas background.
    if !snapshot
        .layers
        .iter()
        .any(|layer| !matches!(layer.kind, SourceKind::Audio))
    {
        return None;
    }
    // The same live capture fills every capture layer, so the layers share one
    // frame instead of each copying it on every composed frame.
    let shared = |frame: &SnapshotFrame| Arc::new(frame.clone());
    let capture = capture.map(shared);
    let browsers: HashMap<Uuid, Arc<SnapshotFrame>> = browsers
        .iter()
        .map(|(source_id, frame)| (*source_id, shared(frame)))
        .collect();
    snapshot.attach_shared_frames(&|source_id: Uuid| {
        let source = sources.get_source(source_id)?;
        match &source.kind {
            SourceKind::Browser => browsers.get(&source_id).cloned(),
            SourceKind::Chat => chat.map(shared),
            kind if accepts_live_capture(kind) => capture.clone(),
            _ => None,
        }
    });
    Some(ComposedFrame {
        width: snapshot.width,
        height: snapshot.height,
        rgba: snapshot.render_rgba(),
    })
}

/// Whether `scene` shows one live capture layer across the whole canvas.
///
/// That scene has nothing to compose: the picture is the capture itself, scaled
/// onto the live canvas, and no other layer can be seen behind or above it.
/// Every deviation - a second layer, a placed, cropped, faded or rotated capture
/// layer, a layer that is not a capture - keeps the general rasterizer, because
/// then the canvas background or a layout tile is part of the picture.
pub fn is_full_frame_capture_scene(scene: &Scene, sources: &SourceManager) -> bool {
    let canvas = Transform::new(
        0.0,
        0.0,
        LIVE_CANVAS_WIDTH as f32,
        LIVE_CANVAS_HEIGHT as f32,
    );
    let mut layers = 0;
    for binding in sources.scene_sources(scene.id) {
        let Some(source) = sources.get_source(binding.source_id) else {
            continue;
        };
        if !binding.visible || !source.visible || matches!(source.kind, SourceKind::Audio) {
            continue;
        }
        if !accepts_live_capture(&source.kind) {
            return false;
        }
        if binding.crop != Crop::default() {
            return false;
        }
        if binding.effective_transform(&source.transform) != &canvas {
            return false;
        }
        layers += 1;
    }
    layers == 1
}

/// Scale one capture frame onto the live canvas.
///
/// The separable scale lives in [`scale_frame_into`], which also paints the
/// bottom-most full-canvas capture of a general composition, so the shortcut
/// and the rasterizer cannot drift apart.
fn scale_onto_canvas(capture: &SnapshotFrame) -> ComposedFrame {
    let mut rgba = vec![0u8; (LIVE_CANVAS_WIDTH * LIVE_CANVAS_HEIGHT * 4) as usize];
    scale_frame_into(capture, LIVE_CANVAS_WIDTH, LIVE_CANVAS_HEIGHT, &mut rgba);
    ComposedFrame {
        width: LIVE_CANVAS_WIDTH,
        height: LIVE_CANVAS_HEIGHT,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Crop, Source, Transform};
    use std::collections::HashMap;

    fn scene_with(kind: SourceKind) -> (Scene, SourceManager, Uuid) {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Source".to_string(), kind));
        sources.bind_source(id, scene.id, None);
        (scene, sources, id)
    }

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> SnapshotFrame {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            pixels.extend_from_slice(&rgba);
        }
        SnapshotFrame::new(width, height, pixels).expect("valid frame")
    }

    /// A capture with a distinct colour in each quadrant, so a scaled picture
    /// shows which corner of the source landed where.
    fn quadrants(width: u32, height: u32) -> SnapshotFrame {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let colour = match (x < width / 2, y < height / 2) {
                    (true, true) => [255, 0, 0, 255],
                    (false, true) => [0, 255, 0, 255],
                    (true, false) => [0, 0, 255, 255],
                    (false, false) => [255, 255, 255, 255],
                };
                pixels.extend_from_slice(&colour);
            }
        }
        SnapshotFrame::new(width, height, pixels).expect("valid frame")
    }

    fn pixel_at(frame: &ComposedFrame, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * frame.width + x) * 4) as usize;
        frame.rgba[offset..offset + 4]
            .try_into()
            .expect("four channels")
    }

    #[test]
    fn composes_the_capture_picture_into_the_output_canvas() {
        let (scene, sources, _) = scene_with(SourceKind::ScreenCapture);
        let capture = solid(2, 2, [200, 10, 10, 255]);
        let composed = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
        )
        .expect("scene has a layer");
        assert_eq!(composed.width, LIVE_CANVAS_WIDTH);
        assert_eq!(composed.height, LIVE_CANVAS_HEIGHT);
        assert_eq!(
            composed.rgba.len(),
            (LIVE_CANVAS_WIDTH * LIVE_CANVAS_HEIGHT * 4) as usize
        );
        assert_eq!(&composed.rgba[..4], &[200, 10, 10, 255]);
        // The default transform covers the whole canvas, so the last pixel is
        // the capture colour too.
        let last = composed.rgba.len() - 4;
        assert_eq!(&composed.rgba[last..], &[200, 10, 10, 255]);
    }

    #[test]
    fn every_capture_kind_is_filled_by_the_live_picture() {
        for kind in [
            SourceKind::ScreenCapture,
            SourceKind::GameCapture,
            SourceKind::Webcam,
        ] {
            assert!(accepts_live_capture(&kind), "{kind:?} must accept capture");
        }
        for kind in [
            SourceKind::Image,
            SourceKind::Text,
            SourceKind::Media,
            SourceKind::Color,
            SourceKind::Audio,
        ] {
            assert!(!accepts_live_capture(&kind), "{kind:?} has no live picture");
            assert!(!accepts_live_frame(&kind));
        }
        assert!(accepts_live_frame(&SourceKind::Browser));
        assert!(accepts_live_frame(&SourceKind::Chat));
    }

    #[test]
    fn a_lone_full_canvas_capture_is_scaled_straight_onto_the_canvas() {
        let (scene, sources, _) = scene_with(SourceKind::GameCapture);
        assert!(is_full_frame_capture_scene(&scene, &sources));
        // A 2560x1440 game on the 1920x1080 canvas: the capture fills the whole
        // picture, so each canvas corner carries its own source quadrant.
        let capture = quadrants(2560, 1440);
        let composed = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
        )
        .expect("scene has a layer");
        assert_eq!(composed.width, LIVE_CANVAS_WIDTH);
        assert_eq!(composed.height, LIVE_CANVAS_HEIGHT);
        assert_eq!(
            composed.rgba.len(),
            (LIVE_CANVAS_WIDTH * LIVE_CANVAS_HEIGHT * 4) as usize
        );
        let right = LIVE_CANVAS_WIDTH - 1;
        let bottom = LIVE_CANVAS_HEIGHT - 1;
        assert_eq!(pixel_at(&composed, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel_at(&composed, right, 0), [0, 255, 0, 255]);
        assert_eq!(pixel_at(&composed, 0, bottom), [0, 0, 255, 255]);
        assert_eq!(pixel_at(&composed, right, bottom), [255, 255, 255, 255]);
    }

    #[test]
    fn a_canvas_sized_capture_is_copied_unchanged() {
        // A 1920x1080 game needs no scaling at all: the direct path must hand
        // the encoder exactly the pixels the capture produced.
        let (scene, sources, _) = scene_with(SourceKind::GameCapture);
        let capture = quadrants(LIVE_CANVAS_WIDTH, LIVE_CANVAS_HEIGHT);
        let composed = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
        )
        .expect("scene has a layer");
        assert_eq!(composed.rgba, capture.rgba);
    }

    #[test]
    fn the_direct_scale_samples_like_the_general_rasterizer() {
        // The shortcut runs two filtered rows per output row instead of a
        // four-texel sample per pixel. The sampling positions are shared, so the
        // picture may differ by a rounding level, never by placement or filter.
        let (scene, sources, _) = scene_with(SourceKind::GameCapture);
        let capture = quadrants(6, 4);
        let direct = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
        )
        .expect("scene has a layer");
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default")
            .with_size(LIVE_CANVAS_WIDTH, LIVE_CANVAS_HEIGHT);
        snapshot.attach_frames(&|_| Some(capture.clone()));
        let general = snapshot.render_rgba();
        assert_eq!(direct.rgba.len(), general.len());
        let mut worst = 0u8;
        for (shortcut, rasterized) in direct
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(general.as_chunks::<4>().0)
        {
            for channel in 0..4 {
                worst = worst.max(shortcut[channel].abs_diff(rasterized[channel]));
            }
        }
        assert!(
            worst <= 2,
            "the direct scale differs by {worst} levels from the rasterizer"
        );
    }

    #[test]
    fn only_a_lone_full_canvas_capture_takes_the_direct_scale() {
        let (scene, mut sources, id) = scene_with(SourceKind::GameCapture);
        sources.set_transform(id, scene.id, Transform::new(100.0, 100.0, 800.0, 600.0));
        assert!(
            !is_full_frame_capture_scene(&scene, &sources),
            "a placed capture leaves the canvas background visible"
        );
        sources.set_transform(
            id,
            scene.id,
            Transform::new(
                0.0,
                0.0,
                LIVE_CANVAS_WIDTH as f32,
                LIVE_CANVAS_HEIGHT as f32,
            ),
        );
        assert!(is_full_frame_capture_scene(&scene, &sources));

        sources.set_crop(id, scene.id, Crop::new(1, 0, 0, 0));
        assert!(
            !is_full_frame_capture_scene(&scene, &sources),
            "a crop changes which source pixels fill the canvas"
        );
        sources.set_crop(id, scene.id, Crop::default());

        // A second visible layer sits on top of the capture.
        let overlay = sources.add_source(Source::new("Text".to_string(), SourceKind::Text));
        sources.bind_source(overlay, scene.id, None);
        assert!(
            !is_full_frame_capture_scene(&scene, &sources),
            "a layer above the capture is part of the picture"
        );

        // A lone layer that is not a capture keeps its layout tile.
        let (browser_scene, browser_sources, _) = scene_with(SourceKind::Browser);
        assert!(!is_full_frame_capture_scene(
            &browser_scene,
            &browser_sources
        ));
        let (audio_scene, audio_sources, _) = scene_with(SourceKind::Audio);
        assert!(!is_full_frame_capture_scene(&audio_scene, &audio_sources));
    }

    #[test]
    fn chat_layer_uses_the_rendered_chat_frame_not_the_capture() {
        let (scene, sources, _) = scene_with(SourceKind::Chat);
        let capture = solid(1, 1, [200, 10, 10, 255]);
        let chat = solid(2, 2, [12, 240, 12, 255]);
        let composed = compose_scene_with_chat(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
            Some(&chat),
        )
        .expect("scene has a layer");
        assert_eq!(&composed.rgba[..4], &[12, 240, 12, 255]);
        // Without a rendered frame the layer keeps its tile, never the capture.
        let tile = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
        )
        .expect("scene has a layer");
        assert_eq!(&tile.rgba[..4], &[255, 111, 97, 255]);
    }

    #[test]
    fn scene_without_visible_layers_returns_none() {
        let scene = Scene::new("Empty".to_string());
        let sources = SourceManager::new();
        let capture = solid(1, 1, [1, 2, 3, 255]);
        assert!(compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new()
        )
        .is_none());
    }

    #[test]
    fn audio_only_scene_keeps_the_raw_capture_frame() {
        let (scene, sources, _) = scene_with(SourceKind::Audio);
        let capture = solid(1, 1, [11, 22, 33, 255]);
        assert!(compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new()
        )
        .is_none());
    }

    #[test]
    fn hidden_layer_is_not_composed() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Hidden".to_string(), SourceKind::ScreenCapture));
        sources.bind_source(id, scene.id, None);
        sources.set_visibility(id, scene.id, false);
        let capture = solid(1, 1, [9, 9, 9, 255]);
        assert!(compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new()
        )
        .is_none());
    }

    #[test]
    fn unsupported_kind_keeps_its_layout_tile() {
        let (scene, sources, _) = scene_with(SourceKind::Text);
        let capture = solid(1, 1, [200, 10, 10, 255]);
        let composed = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
        )
        .expect("scene has a layer");
        // Text keeps its stable tile colour instead of borrowing the capture.
        assert_eq!(&composed.rgba[..4], &[46, 204, 113, 255]);
    }

    #[test]
    fn browser_layer_uses_the_browser_frame_not_the_capture() {
        let (scene, sources, browser_id) = scene_with(SourceKind::Browser);
        let capture = solid(1, 1, [200, 10, 10, 255]);
        let browser = solid(1, 1, [7, 8, 9, 255]);
        let browsers = HashMap::from([(browser_id, browser)]);
        let composed = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &browsers,
        )
        .expect("scene has a layer");
        assert_eq!(&composed.rgba[..4], &[7, 8, 9, 255]);
    }

    #[test]
    fn each_browser_layer_takes_the_frame_of_its_own_source() {
        // Two overlays side by side: the left half is filled by the first
        // browser source, the right half by the second. Neither may show the
        // other's picture, and a layer whose own source has no frame keeps its
        // tile instead of borrowing the neighbour's frame.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let left = sources.add_source(Source::new("Alerts".to_string(), SourceKind::Browser));
        let right = sources.add_source(Source::new("Chat".to_string(), SourceKind::Browser));
        sources.bind_source(left, scene.id, None);
        sources.bind_source(right, scene.id, None);
        sources.set_transform(
            left,
            scene.id,
            Transform::new(
                0.0,
                0.0,
                LIVE_CANVAS_WIDTH as f32 / 2.0,
                LIVE_CANVAS_HEIGHT as f32,
            ),
        );
        sources.set_transform(
            right,
            scene.id,
            Transform::new(
                LIVE_CANVAS_WIDTH as f32 / 2.0,
                0.0,
                LIVE_CANVAS_WIDTH as f32 / 2.0,
                LIVE_CANVAS_HEIGHT as f32,
            ),
        );
        let browsers = HashMap::from([
            (left, solid(2, 2, [220, 30, 40, 255])),
            (right, solid(2, 2, [20, 180, 60, 255])),
        ]);
        let composed = compose_scene(&scene, &sources, "Default", "Default", None, &browsers)
            .expect("scene has layers");
        assert_eq!(pixel_at(&composed, 100, 100), [220, 30, 40, 255]);
        assert_eq!(pixel_at(&composed, 1100, 100), [20, 180, 60, 255]);
        assert_eq!(pixel_at(&composed, 100, 100), pixel_at(&composed, 900, 500));
        assert_eq!(
            pixel_at(&composed, 1100, 100),
            pixel_at(&composed, 1500, 500)
        );

        // Without a frame for the right source its half falls back to the
        // browser tile, while the left half keeps its own frame.
        let browsers = HashMap::from([(left, solid(2, 2, [220, 30, 40, 255]))]);
        let partial = compose_scene(&scene, &sources, "Default", "Default", None, &browsers)
            .expect("scene has layers");
        assert_eq!(pixel_at(&partial, 100, 100), [220, 30, 40, 255]);
        let [red, green, blue] = crate::layer_tile_color(&SourceKind::Browser);
        assert_eq!(pixel_at(&partial, 1100, 100), [red, green, blue, 255]);
    }

    #[test]
    fn capture_layer_transform_places_the_picture() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Game".to_string(), SourceKind::GameCapture));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 2.0, 2.0)));
        let capture = solid(1, 1, [50, 60, 70, 255]);
        let composed = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            Some(&capture),
            &HashMap::new(),
        )
        .expect("scene has a layer");
        assert_eq!(&composed.rgba[..4], &[50, 60, 70, 255]);
        // Pixel (2, 2) is outside the 2x2 rect, so it keeps the canvas
        // background instead of the capture colour.
        let index = ((2 * LIVE_CANVAS_WIDTH + 2) * 4) as usize;
        assert_eq!(&composed.rgba[index..index + 4], &[18, 22, 29, 255]);
    }

    #[test]
    fn missing_capture_keeps_capture_layers_as_tiles() {
        let (scene, sources, _) = scene_with(SourceKind::ScreenCapture);
        let composed = compose_scene(
            &scene,
            &sources,
            "Default",
            "Default",
            None,
            &HashMap::new(),
        )
        .expect("scene has a layer");
        assert_eq!(&composed.rgba[..4], &[149, 165, 166, 255]);
    }
}
