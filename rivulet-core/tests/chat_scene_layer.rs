//! A `SourceKind::Chat` layer in the composed output.
//!
//! The chat dock keeps a bounded message list; [`rivulet_core::chat_overlay`]
//! renders it into one RGBA frame and the compositor attaches that frame to the
//! layer, exactly like a capture or browser frame. This suite proves the layer
//! reaches the composed frame with the rendered messages in it — not with its
//! layout tile — and that the tile is what a chat layer without rendered pixels
//! falls back to.

use rivulet_core::chat::ChatPlatform;
use rivulet_core::chat_overlay::{render, ChatOverlayStyle};
use rivulet_core::live_compositor::{compose_scene, compose_scene_with_chat};
use rivulet_core::{
    layer_tile_color, ChatMessage, Scene, SnapshotFrame, Source, SourceKind, SourceManager,
    Transform, LIVE_CANVAS_HEIGHT, LIVE_CANVAS_WIDTH,
};

/// Layer rectangle on the canvas: 640x200 at (40, 40), so the overlay frame is
/// 1:1 with its layer and the comparison is a plain copy.
const LAYER: (f32, f32, u32, u32) = (40.0, 40.0, 640, 200);

fn message(user: &str, text: &str) -> ChatMessage {
    ChatMessage {
        user: user.to_string(),
        text: text.to_string(),
        action: false,
        color: None,
        badges: Vec::new(),
        broadcaster: false,
        id: None,
        timestamp: 0,
        platform: Some(ChatPlatform::Twitch),
        source_room_id: None,
    }
}

fn scene_with_chat_layer() -> (Scene, SourceManager) {
    let scene = Scene::new("Chat scene".to_string());
    let mut sources = SourceManager::new();
    let id = sources.add_source(Source::new("Chat".to_string(), SourceKind::Chat));
    sources.bind_source(
        id,
        scene.id,
        Some(Transform::new(
            LAYER.0,
            LAYER.1,
            LAYER.2 as f32,
            LAYER.3 as f32,
        )),
    );
    (scene, sources)
}

fn pixel(frame: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * width + x) * 4) as usize;
    frame[offset..offset + 4]
        .try_into()
        .expect("four bytes per pixel")
}

fn count_colour(frame: &[u8], width: u32, rect: (u32, u32, u32, u32), colour: [u8; 4]) -> usize {
    let (left, top, width_rect, height_rect) = rect;
    let mut count = 0;
    for y in top..top + height_rect {
        for x in left..left + width_rect {
            if pixel(frame, width, x, y) == colour {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn a_chat_layer_lands_in_the_composed_frame() {
    let (scene, sources) = scene_with_chat_layer();
    let style = ChatOverlayStyle::default();
    let overlay = render(
        &[
            message("viewer", "hello chat"),
            message("moderator", "welcome in"),
        ],
        LAYER.2,
        LAYER.3,
        style,
    )
    .expect("the overlay has a size");

    let composed = compose_scene_with_chat(
        &scene,
        &sources,
        "Default",
        "Default",
        None,
        &std::collections::HashMap::new(),
        Some(&overlay),
    )
    .expect("the scene has a picture layer");
    assert_eq!(
        (composed.width, composed.height),
        (LIVE_CANVAS_WIDTH, LIVE_CANVAS_HEIGHT)
    );

    // The layer is the overlay, pixel for pixel: the compositor scales and
    // places it like any other frame, and here the mapping is 1:1.
    for (x, y) in [(40, 40), (200, 80), (LAYER.2 + 30, LAYER.3 + 30)] {
        assert_eq!(
            pixel(&composed.rgba, composed.width, x, y),
            pixel(
                &overlay.rgba,
                overlay.width,
                x - LAYER.0 as u32,
                y - LAYER.1 as u32
            ),
            "the composed frame must carry the overlay at ({x}, {y})"
        );
    }

    // The messages themselves are in the frame: glyph pixels in the text and
    // name colours, not just a flat panel.
    let rect = (LAYER.0 as u32, LAYER.1 as u32, LAYER.2, LAYER.3);
    let text_pixels = count_colour(&composed.rgba, composed.width, rect, style.text);
    let name_pixels = count_colour(&composed.rgba, composed.width, rect, style.name);
    assert!(
        text_pixels > 100,
        "the composed frame must show the message text, got {text_pixels} text pixels"
    );
    assert!(
        name_pixels > 100,
        "the composed frame must show the sender names, got {name_pixels} name pixels"
    );

    // Outside the layer the canvas background stays untouched.
    for (x, y) in [(0, 0), (10, 10), (LAYER.2 + 100, LAYER.3 + 100)] {
        assert_eq!(
            pixel(&composed.rgba, composed.width, x, y),
            [18, 22, 29, 255],
            "the canvas background must stay around the chat layer at ({x}, {y})"
        );
    }
}

#[test]
fn a_chat_layer_without_a_rendered_frame_keeps_its_tile() {
    // Composition must never blank a layer whose renderer has not produced a
    // frame yet (an empty dock, a closed worker): the layer falls back to the
    // same stable tile the editor paints.
    let (scene, sources) = scene_with_chat_layer();
    let composed = compose_scene(
        &scene,
        &sources,
        "Default",
        "Default",
        None,
        &std::collections::HashMap::new(),
    )
    .expect("the scene has a picture layer");
    assert_eq!(
        pixel(
            &composed.rgba,
            composed.width,
            LAYER.0 as u32,
            LAYER.1 as u32
        ),
        [
            layer_tile_color(&SourceKind::Chat)[0],
            layer_tile_color(&SourceKind::Chat)[1],
            layer_tile_color(&SourceKind::Chat)[2],
            255
        ]
    );
    // The tile is the chat's own colour, distinct from the other kinds.
    assert_ne!(
        layer_tile_color(&SourceKind::Chat),
        layer_tile_color(&SourceKind::Text)
    );
}

#[test]
fn an_empty_chat_still_composes_a_visible_panel() {
    // The dock can be connected with no messages yet. The layer must render its
    // panel (the overlay frame), not disappear and not show the tile.
    let (scene, sources) = scene_with_chat_layer();
    let style = ChatOverlayStyle::default();
    let overlay = render(&[], LAYER.2, LAYER.3, style).expect("the overlay has a size");
    let composed = compose_scene_with_chat(
        &scene,
        &sources,
        "Default",
        "Default",
        None,
        &std::collections::HashMap::new(),
        Some(&overlay),
    )
    .expect("the scene has a picture layer");
    let panel = pixel(
        &composed.rgba,
        composed.width,
        LAYER.0 as u32 + 2,
        LAYER.1 as u32 + 2,
    );
    assert_eq!(panel, style.background);
    assert_ne!(
        [panel[0], panel[1], panel[2]],
        layer_tile_color(&SourceKind::Chat),
        "an empty chat panel is not the layout tile"
    );
}

#[test]
fn a_snapshot_frame_carries_the_overlay_geometry() {
    // The renderer's frame is a normal SnapshotFrame: the compositor can attach
    // it without a special case, and a caller can size a layer from it.
    let style = ChatOverlayStyle::default();
    let overlay = render(&[message("a", "b")], 320, 90, style).expect("frame");
    let frame = SnapshotFrame::new(320, 90, overlay.rgba.clone()).expect("valid frame");
    assert_eq!((frame.width, frame.height), (320, 90));
    assert_eq!(frame.rgba, overlay.rgba);
}
