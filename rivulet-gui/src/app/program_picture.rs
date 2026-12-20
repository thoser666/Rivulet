//! Headless rendering of the Live picture, for comparing the preview with the
//! encoded program frame.
//!
//! The Live tab paints the program with egui (`draw_program_scene`), so the
//! only way to prove that the preview and the composed frame agree is to render
//! the preview's own drawing code instead of re-deriving its geometry. This
//! module runs that code on an offscreen [`egui::Context`], tessellates the
//! result and rasterizes the triangles into an RGBA buffer with a small
//! software rasterizer: no window, GPU or display is involved, so the same
//! picture can be produced on a CI runner and written out as a PNG.
//!
//! The editor chrome (layer outline and name label) is part of the interactive
//! workspace, not of the program, so the headless picture leaves it out and a
//! caller can compare every pixel with
//! [`rivulet_core::SceneSnapshot::render_rgba`].

use super::{scene_browser_frames, RivuletApp};
use eframe::egui;
use egui::epaint::{ClippedPrimitive, ImageData, Primitive};
use std::collections::HashMap;

/// One rendered program picture, RGBA8 and row-major.
pub(crate) struct ProgramPicture {
    /// Picture width in pixels.
    pub(crate) width: u32,
    /// Picture height in pixels.
    pub(crate) height: u32,
    /// Packed RGBA pixels, four bytes per pixel.
    pub(crate) rgba: Vec<u8>,
}

impl ProgramPicture {
    /// Encode the picture as PNG - the reference-frame format a comparison
    /// writes to disk.
    pub(crate) fn to_png_bytes(&self) -> Option<Vec<u8>> {
        let image = image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())?;
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .ok()?;
        Some(bytes)
    }
}

/// Render the Live picture of `app` at `width` x `height`, without chrome.
///
/// `ctx` must be the context the app's preview textures were uploaded into
/// (`TextureId`s are context-local), so a headless caller creates one context,
/// hands the capture and browser frames to the app with it, and renders with
/// the same one.
///
/// Returns `None` when the picture has nothing to compose - composition off, no
/// active scene, or no picture layer - which is the same condition
/// [`RivuletApp::draw_program_scene`] reports, so a caller can tell "no
/// program" apart from a black frame.
pub(crate) fn render(
    app: &RivuletApp,
    ctx: &egui::Context,
    width: u32,
    height: u32,
) -> Option<ProgramPicture> {
    if width == 0 || height == 0 {
        return None;
    }
    let screen =
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32, height as f32));
    let mut composed = false;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    composed = app.draw_program_scene(ui, ui.max_rect(), false);
                });
        },
    );
    let textures = collect_textures(&output.textures_delta);
    // Dropping a `TexturesDelta` with unapplied uploads panics by design; the
    // software rasterizer owns the pixels now, so the deltas are done.
    output.textures_delta.clear();
    if !composed {
        return None;
    }
    let primitives = ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
    let rgba = rasterize(&primitives, &textures, width as usize, height as usize);
    Some(ProgramPicture {
        width,
        height,
        rgba,
    })
}

/// One uploaded egui texture, in the form the software rasterizer samples.
struct Texture {
    size: [usize; 2],
    pixels: Vec<egui::Color32>,
    linear: bool,
}

fn collect_textures(delta: &egui::TexturesDelta) -> HashMap<egui::TextureId, Texture> {
    let mut textures = HashMap::new();
    for (id, deltas) in &delta.set {
        // The picture uploads its textures whole; a patch-only update would
        // need the previous image to merge into and cannot be drawn.
        let Some(image) = deltas.iter().rev().find(|image| image.pos.is_none()) else {
            continue;
        };
        // A font atlas is only uploaded when text is drawn, and the picture
        // has no text once its chrome is off.
        let ImageData::Color(color) = &image.image;
        textures.insert(
            *id,
            Texture {
                size: color.size,
                pixels: color.pixels.clone(),
                linear: matches!(image.options.magnification, egui::TextureFilter::Linear),
            },
        );
    }
    textures
}

fn rasterize(
    primitives: &[ClippedPrimitive],
    textures: &HashMap<egui::TextureId, Texture>,
    width: usize,
    height: usize,
) -> Vec<u8> {
    let mut pixels = vec![0u8; width * height * 4];
    let canvas =
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32, height as f32));
    for primitive in primitives {
        let Primitive::Mesh(mesh) = &primitive.primitive else {
            continue;
        };
        let Some(texture) = textures.get(&mesh.texture_id) else {
            continue;
        };
        let clip = primitive.clip_rect.intersect(canvas);
        if !clip.is_positive() {
            continue;
        }
        for triangle in mesh.indices.chunks_exact(3) {
            let vertices = [
                mesh.vertices[triangle[0] as usize],
                mesh.vertices[triangle[1] as usize],
                mesh.vertices[triangle[2] as usize],
            ];
            rasterize_triangle(&mut pixels, width, height, clip, texture, vertices);
        }
    }
    pixels
}

fn edge(from: egui::Pos2, to: egui::Pos2, point: egui::Pos2) -> f32 {
    (point.x - from.x) * (to.y - from.y) - (point.y - from.y) * (to.x - from.x)
}

fn rasterize_triangle(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    clip: egui::Rect,
    texture: &Texture,
    vertices: [egui::epaint::Vertex; 3],
) {
    let [a, mut b, mut c] = vertices;
    let mut area = edge(a.pos, b.pos, c.pos);
    if area.abs() < f32::EPSILON {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
        area = -area;
    }
    let min_x = a
        .pos
        .x
        .min(b.pos.x)
        .min(c.pos.x)
        .floor()
        .max(clip.min.x)
        .max(0.0) as usize;
    let max_x = a
        .pos
        .x
        .max(b.pos.x)
        .max(c.pos.x)
        .ceil()
        .min(clip.max.x)
        .min(width as f32) as usize;
    let min_y = a
        .pos
        .y
        .min(b.pos.y)
        .min(c.pos.y)
        .floor()
        .max(clip.min.y)
        .max(0.0) as usize;
    let max_y = a
        .pos
        .y
        .max(b.pos.y)
        .max(c.pos.y)
        .ceil()
        .min(clip.max.y)
        .min(height as f32) as usize;
    for y in min_y..max_y.min(height) {
        for x in min_x..max_x.min(width) {
            let point = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            let w0 = edge(b.pos, c.pos, point) / area;
            let w1 = edge(c.pos, a.pos, point) / area;
            let w2 = edge(a.pos, b.pos, point) / area;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let uv = egui::pos2(
                w0 * a.uv.x + w1 * b.uv.x + w2 * c.uv.x,
                w0 * a.uv.y + w1 * b.uv.y + w2 * c.uv.y,
            );
            let tint = [
                w0 * a.color.r() as f32 + w1 * b.color.r() as f32 + w2 * c.color.r() as f32,
                w0 * a.color.g() as f32 + w1 * b.color.g() as f32 + w2 * c.color.g() as f32,
                w0 * a.color.b() as f32 + w1 * b.color.b() as f32 + w2 * c.color.b() as f32,
                w0 * a.color.a() as f32 + w1 * b.color.a() as f32 + w2 * c.color.a() as f32,
            ];
            let texel = sample(texture, uv);
            let source = [
                texel[0] as f32 * tint[0] / 255.0,
                texel[1] as f32 * tint[1] / 255.0,
                texel[2] as f32 * tint[2] / 255.0,
                texel[3] as f32 * tint[3] / 255.0,
            ];
            let offset = (y * width + x) * 4;
            blend(&mut pixels[offset..offset + 4], source);
        }
    }
}

/// Sample a texture the way egui asked for it (nearest or bilinear).
///
/// `Color32` holds premultiplied colour, so interpolating it directly is also
/// what a GPU filter does.
fn sample(texture: &Texture, uv: egui::Pos2) -> [u8; 4] {
    let (width, height) = (texture.size[0], texture.size[1]);
    if width == 0 || height == 0 {
        return [0, 0, 0, 0];
    }
    let texel = |x: f32, y: f32| {
        let x = x.clamp(0.0, width as f32 - 1.0) as usize;
        let y = y.clamp(0.0, height as f32 - 1.0) as usize;
        texture.pixels[y * width + x].to_array()
    };
    if !texture.linear {
        return texel(
            (uv.x * width as f32).floor(),
            (uv.y * height as f32).floor(),
        );
    }
    let x = uv.x * width as f32 - 0.5;
    let y = uv.y * height as f32 - 0.5;
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let corners = [
        texel(x0, y0),
        texel(x0 + 1.0, y0),
        texel(x0, y0 + 1.0),
        texel(x0 + 1.0, y0 + 1.0),
    ];
    let mut out = [0u8; 4];
    for channel in 0..4 {
        let top = corners[0][channel] as f32 * (1.0 - fx) + corners[1][channel] as f32 * fx;
        let bottom = corners[2][channel] as f32 * (1.0 - fx) + corners[3][channel] as f32 * fx;
        out[channel] = (top * (1.0 - fy) + bottom * fy).round() as u8;
    }
    out
}

/// Blend one premultiplied source pixel over the destination, like egui's own
/// `src + dst * (1 - src.a)` pipeline.
fn blend(destination: &mut [u8], source: [f32; 4]) {
    let alpha = source[3].clamp(0.0, 255.0);
    let inverse = 255.0 - alpha;
    for channel in 0..4 {
        let value = source[channel] + destination[channel] as f32 * inverse / 255.0;
        destination[channel] = value.round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{compose_output_frame, RawFrame, RivuletApp};

    /// Largest per-channel difference allowed between a scaled layer in the
    /// Live picture and in the encoded frame.
    ///
    /// Both sides filter linearly, so the residue is rounding, not a filter
    /// choice; a nearest-filtered encoder differs by a texel and fails here.
    const SAMPLING_TOLERANCE: u8 = 2;

    /// A 1920x1080 frame with four solid quadrants, so a shifted crop or a
    /// swapped layer shows up as a different colour rather than as a rounding
    /// difference.
    fn capture_frame() -> (Vec<u8>, u32, u32) {
        let width = rivulet_core::LIVE_CANVAS_WIDTH;
        let height = rivulet_core::LIVE_CANVAS_HEIGHT;
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let color = match (x < width / 2, y < height / 2) {
                    (true, true) => [220, 40, 40, 255],
                    (false, true) => [40, 220, 40, 255],
                    (true, false) => [40, 40, 220, 255],
                    (false, false) => [240, 240, 240, 255],
                };
                data.extend_from_slice(&color);
            }
        }
        (data, width, height)
    }

    /// A scene whose three layers exercise every preview path the encoded frame
    /// has: a 1:1 capture covering the canvas, a cropped 1:1 capture, and a
    /// layout tile for a kind without pixels.
    fn app_with_program(
        ctx: &egui::Context,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> (RivuletApp, uuid::Uuid) {
        let mut app = RivuletApp::default();
        let scene = rivulet_core::Scene::new("Headless".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);

        let screen = app.source_manager.add_source(rivulet_core::Source::new(
            "Screen".to_string(),
            rivulet_core::SourceKind::ScreenCapture,
        ));
        let cropped = app.source_manager.add_source(rivulet_core::Source::new(
            "Cropped".to_string(),
            rivulet_core::SourceKind::ScreenCapture,
        ));
        let tile = app.source_manager.add_source(rivulet_core::Source::new(
            "Tile".to_string(),
            rivulet_core::SourceKind::Color,
        ));
        for source in [screen, cropped, tile] {
            app.source_manager.bind_source(source, scene_id, None);
        }
        if let Some(source) = app.source_manager.get_source_mut(screen) {
            source.transform = rivulet_core::Transform::new(0.0, 0.0, width as f32, height as f32);
        }
        if let Some(source) = app.source_manager.get_source_mut(cropped) {
            source.transform = rivulet_core::Transform::new(400.0, 300.0, 400.0, 300.0);
        }
        if let Some(source) = app.source_manager.get_source_mut(tile) {
            source.transform = rivulet_core::Transform::new(1200.0, 700.0, 300.0, 200.0);
        }
        // 400x300 source pixels map 1:1 onto the 400x300 rect, so a correct
        // preview and a correct rasterizer agree exactly instead of differing on
        // interpolation.
        app.source_manager.set_crop(
            cropped,
            scene_id,
            rivulet_core::Crop::new(200, 200, width - 600, height - 500),
        );
        // The picture paints its capture layers from the raw capture preview,
        // the same texture a running recording or the source preflight fills
        // before composition runs.
        app.show_preflight_frame(ctx, data, width, height);
        (app, scene_id)
    }

    /// A 400x300 capture with four solid quadrants, small enough to sit 1:1 in a
    /// box on the 1920x1080 canvas.
    fn small_capture_frame() -> (Vec<u8>, u32, u32) {
        let width = 400u32;
        let height = 300u32;
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let color = match (x < width / 2, y < height / 2) {
                    (true, true) => [220, 40, 40, 255],
                    (false, true) => [40, 220, 40, 255],
                    (true, false) => [40, 40, 220, 255],
                    (false, false) => [240, 240, 240, 255],
                };
                data.extend_from_slice(&color);
            }
        }
        (data, width, height)
    }

    /// A scene that shows a 400x300 capture 1:1 in a box at (100, 100) and a
    /// colour tile elsewhere, so the composed frame differs from the raw capture
    /// outside that box.
    fn placed_capture_app() -> RivuletApp {
        let mut app = RivuletApp::default();
        let scene = rivulet_core::Scene::new("Placed".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);

        let capture = app.source_manager.add_source(rivulet_core::Source::new(
            "Screen".to_string(),
            rivulet_core::SourceKind::ScreenCapture,
        ));
        let tile = app.source_manager.add_source(rivulet_core::Source::new(
            "Tile".to_string(),
            rivulet_core::SourceKind::Color,
        ));
        for source in [capture, tile] {
            app.source_manager.bind_source(source, scene_id, None);
        }
        if let Some(source) = app.source_manager.get_source_mut(capture) {
            source.transform = rivulet_core::Transform::new(100.0, 100.0, 400.0, 300.0);
        }
        if let Some(source) = app.source_manager.get_source_mut(tile) {
            source.transform = rivulet_core::Transform::new(1200.0, 700.0, 300.0, 200.0);
        }
        app
    }

    /// The capture source of [`placed_capture_app`]'s scene.
    fn placed_capture_source(app: &RivuletApp) -> uuid::Uuid {
        let scene_id = app.scenes.active().expect("the app has an active scene");
        app.source_manager
            .scene_sources(scene_id)
            .into_iter()
            .map(|binding| binding.source_id)
            .find(|id| {
                app.source_manager
                    .get_source(*id)
                    .is_some_and(|source| source.kind == rivulet_core::SourceKind::ScreenCapture)
            })
            .expect("the scene has a capture layer")
    }

    /// Pixel indices whose four bytes differ from the encoded frame.
    fn differing_pixels(picture: &[u8], encoded: &[u8]) -> Vec<usize> {
        picture
            .chunks_exact(4)
            .zip(encoded.chunks_exact(4))
            .enumerate()
            .filter(|(_, (picture, encoded))| picture != encoded)
            .map(|(index, _)| index)
            .collect()
    }

    /// The rect the program paints its canvas background into.
    fn program_background_rect(output: &egui::FullOutput) -> Option<egui::Rect> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) if rect.fill == egui::Color32::from_rgb(18, 22, 29) => {
                    Some(rect.rect)
                }
                _ => None,
            })
            .max_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
    }

    /// One pixel of a packed RGBA buffer.
    fn pixel_at(frame: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * width + x) * 4) as usize;
        frame[offset..offset + 4]
            .try_into()
            .expect("four bytes per pixel")
    }

    /// The scaling the encoder applies to the composed canvas.
    ///
    /// `videoscale` fits the frame into the preset's output caps, fills the
    /// remainder with black borders when the aspect differs (`add-borders`, on
    /// by default) and filters bilinearly (its default `method`). The tests push
    /// both the preview and the composed frame through this one function, so a
    /// difference between the two is the picture's, never the scaler's.
    fn scale_to_output(
        source: &[u8],
        width: u32,
        height: u32,
        out_width: u32,
        out_height: u32,
    ) -> Vec<u8> {
        assert_eq!(
            source.len(),
            (width * height * 4) as usize,
            "the source buffer matches its dimensions"
        );
        let mut output = vec![0u8; (out_width * out_height * 4) as usize];
        // The borders `videoscale` adds are opaque black, not the canvas
        // background.
        for pixel in output.chunks_exact_mut(4) {
            pixel[3] = 255;
        }
        let aspect = width as f32 / height as f32;
        let scale = (out_width as f32 / aspect).min(out_height as f32);
        let draw_width = (aspect * scale).round() as u32;
        let draw_height = scale.round() as u32;
        let offset_x = (out_width - draw_width) / 2;
        let offset_y = (out_height - draw_height) / 2;
        for y in 0..draw_height {
            for x in 0..draw_width {
                // The pixel centre maps onto the frame the same way the picture
                // samples its textures, so both sides share one mapping.
                let u = (x as f32 + 0.5) * width as f32 / draw_width as f32 - 0.5;
                let v = (y as f32 + 0.5) * height as f32 / draw_height as f32 - 0.5;
                let texel = bilinear(source, width, height, u, v);
                let offset = (((y + offset_y) * out_width + x + offset_x) * 4) as usize;
                output[offset..offset + 4].copy_from_slice(&texel);
            }
        }
        output
    }

    /// One bilinearly filtered texel of an RGBA frame, clamp-to-edge.
    fn bilinear(source: &[u8], width: u32, height: u32, u: f32, v: f32) -> [u8; 4] {
        let x0 = u.floor();
        let y0 = v.floor();
        let fx = u - x0;
        let fy = v - y0;
        let texel = |x: f32, y: f32| {
            let x = x.clamp(0.0, width as f32 - 1.0) as usize;
            let y = y.clamp(0.0, height as f32 - 1.0) as usize;
            let offset = (y * width as usize + x) * 4;
            [
                source[offset] as f32,
                source[offset + 1] as f32,
                source[offset + 2] as f32,
                source[offset + 3] as f32,
            ]
        };
        let corners = [
            texel(x0, y0),
            texel(x0 + 1.0, y0),
            texel(x0, y0 + 1.0),
            texel(x0 + 1.0, y0 + 1.0),
        ];
        let mut out = [0u8; 4];
        for channel in 0..4 {
            let top = corners[0][channel] * (1.0 - fx) + corners[1][channel] * fx;
            let bottom = corners[2][channel] * (1.0 - fx) + corners[3][channel] * fx;
            out[channel] = (top * (1.0 - fy) + bottom * fy).round() as u8;
        }
        out
    }

    /// A scene with one 1:1 capture layer covering the whole canvas.
    ///
    /// No second layer and no crop, so the frame has no layer edges inside it:
    /// whatever differs from the encoder's scaled frame is then a sampling
    /// difference, never an edge blend.
    fn full_canvas_app(ctx: &egui::Context, data: &[u8], width: u32, height: u32) -> RivuletApp {
        let mut app = RivuletApp::default();
        let scene = rivulet_core::Scene::new("Full".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);
        let screen = app.source_manager.add_source(rivulet_core::Source::new(
            "Screen".to_string(),
            rivulet_core::SourceKind::ScreenCapture,
        ));
        app.source_manager.bind_source(screen, scene_id, None);
        if let Some(source) = app.source_manager.get_source_mut(screen) {
            source.transform = rivulet_core::Transform::new(0.0, 0.0, width as f32, height as f32);
        }
        app.show_preflight_frame(ctx, data, width, height);
        app
    }

    /// Largest per-channel difference between two pictures of the same size.
    fn worst_channel_delta(picture: &[u8], reference: &[u8], width: u32) -> (u8, (u32, u32)) {
        let mut worst = 0u8;
        let mut at = (0u32, 0u32);
        for (index, (picture, reference)) in picture
            .chunks_exact(4)
            .zip(reference.chunks_exact(4))
            .enumerate()
        {
            for channel in 0..4 {
                let delta = picture[channel].abs_diff(reference[channel]);
                if delta > worst {
                    worst = delta;
                    at = (index as u32 % width, index as u32 / width);
                }
            }
        }
        (worst, at)
    }

    /// The frame `live_compositor::compose_scene` builds from one raw capture.
    ///
    /// The preflight state has no `compose_output_frame` tick yet, so this is
    /// the encoder path's compositor entry itself.
    fn compose_scene_frame(
        app: &RivuletApp,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> rivulet_core::live_compositor::ComposedFrame {
        let scene = app
            .scenes
            .active()
            .and_then(|id| app.scenes.get(id))
            .expect("the app has an active scene");
        let capture = rivulet_core::SnapshotFrame::new(width, height, data.to_vec())
            .expect("the capture frame has RGBA layout");
        rivulet_core::live_compositor::compose_scene(
            scene,
            &app.source_manager,
            app.scenes.collection(),
            app.scenes.profile(),
            Some(&capture),
            &scene_browser_frames(scene, &app.source_manager),
        )
        .expect("the scene has a picture layer")
    }

    /// Assert the headless picture is the encoder's frame, pixel for pixel.
    fn assert_picture_is_the_encoder_frame(picture: &[u8], encoded: &[u8], width: u32) {
        let differing = differing_pixels(picture, encoded);
        let first = differing.first().map(|index| {
            let offset = index * 4;
            (
                index % width as usize,
                index / width as usize,
                &picture[offset..offset + 4],
                &encoded[offset..offset + 4],
            )
        });
        assert!(
            differing.is_empty(),
            "{} of {} pixels differ between the preview and the encoded frame; first at {:?}",
            differing.len(),
            picture.len() / 4,
            first
        );
    }

    fn encoded_frame(app: &RivuletApp, scene_id: uuid::Uuid, data: &[u8]) -> Vec<u8> {
        let width = rivulet_core::LIVE_CANVAS_WIDTH;
        let height = rivulet_core::LIVE_CANVAS_HEIGHT;
        let mut snapshot = rivulet_core::SceneSnapshot::from_scene(
            app.scenes.get(scene_id).expect("the scene exists"),
            &app.source_manager,
            app.scenes.collection(),
            app.scenes.profile(),
        )
        .with_size(width, height);
        let frame = rivulet_core::SnapshotFrame::new(width, height, data.to_vec())
            .expect("the capture frame has RGBA layout");
        // The live capture only feeds the capture kinds, exactly like
        // `live_compositor::compose_scene`; a colour layer keeps its tile.
        let capture_layers: Vec<uuid::Uuid> = snapshot
            .layers
            .iter()
            .filter(|layer| rivulet_core::live_compositor::accepts_live_capture(&layer.kind))
            .map(|layer| layer.source_id)
            .collect();
        snapshot.attach_frames(&|id| capture_layers.contains(&id).then(|| frame.clone()));
        snapshot.render_rgba()
    }

    #[test]
    fn the_headless_program_picture_matches_the_encoded_frame() {
        // The guarantee behind the headless renderer: what the Live picture
        // paints is the composed program, pixel for pixel, so a difference
        // between the preview PNG and the encoded frame is a real drift.
        let (data, width, height) = capture_frame();
        let ctx = egui::Context::default();
        let (app, scene_id) = app_with_program(&ctx, &data, width, height);
        let picture = render(&app, &ctx, width, height).expect("the scene has a picture");
        assert_eq!(picture.width, width);
        assert_eq!(picture.height, height);
        let encoded = encoded_frame(&app, scene_id, &data);
        assert_picture_is_the_encoder_frame(&picture.rgba, &encoded, width);
    }

    #[test]
    fn the_preflight_preview_paints_the_raw_capture() {
        // Preflight has no encoder frame yet: the source preview hands raw
        // captures to the previews, and the compositor would turn one into the
        // frame a recording writes. The picture must show the capture pixels
        // inside the layer and the canvas background around it, never the
        // composed canvas squeezed into the layer.
        let ctx = egui::Context::default();
        let (data, width, height) = small_capture_frame();
        let mut app = placed_capture_app();
        app.show_preflight_frame(&ctx, &data, width, height);
        let expected = compose_scene_frame(&app, &data, width, height);
        assert_eq!(
            (expected.width, expected.height),
            (
                rivulet_core::LIVE_CANVAS_WIDTH,
                rivulet_core::LIVE_CANVAS_HEIGHT
            ),
            "the compositor writes the scene canvas"
        );
        assert_ne!(
            expected.rgba, data,
            "the composed canvas is more than the capture it was fed"
        );

        let picture =
            render(&app, &ctx, expected.width, expected.height).expect("the scene has a picture");
        assert_picture_is_the_encoder_frame(&picture.rgba, &expected.rgba, expected.width);
        // Inside the capture box: the raw quadrants. A picture that painted the
        // composed canvas into the layer would show the canvas background here.
        assert_eq!(
            pixel_at(&picture.rgba, expected.width, 100, 100),
            [220, 40, 40, 255],
            "the capture layer shows the raw capture, not the composed canvas"
        );
        assert_eq!(
            pixel_at(&picture.rgba, expected.width, 400, 350),
            [240, 240, 240, 255]
        );
        assert_eq!(
            pixel_at(&picture.rgba, expected.width, 50, 50),
            [18, 22, 29, 255],
            "the canvas background stays around the layer"
        );
    }

    /// A scene whose only picture layer is a game capture bound to a window,
    /// placed 1:1 at (100, 100) on the program canvas.
    fn bound_game_capture_app() -> RivuletApp {
        let mut app = RivuletApp::default();
        let scene = rivulet_core::Scene::new("Game".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);
        let capture = app.source_manager.add_source(
            rivulet_core::Source::new("RDR2".to_string(), rivulet_core::SourceKind::GameCapture)
                .with_device_id("game:4242"),
        );
        app.source_manager.bind_source(capture, scene_id, None);
        if let Some(source) = app.source_manager.get_source_mut(capture) {
            source.transform = rivulet_core::Transform::new(100.0, 100.0, 400.0, 300.0);
        }
        app
    }

    #[test]
    fn a_game_capture_layer_paints_the_frame_instead_of_its_layout_tile() {
        // What a user with a game on screen asks: does the bound game capture
        // reach the Live picture, or does the layer keep the colour tile? The
        // frame goes through the same path the preview thread feeds.
        let ctx = egui::Context::default();
        let mut app = bound_game_capture_app();

        // One render per context: the headless rasterizer reads the textures a
        // run uploads, and egui uploads the font atlas (which carries every
        // solid fill) only on the first frame of a context.
        let without_frame = render(&app, &ctx, 1920, 1080).expect("the scene has a picture");
        assert_eq!(
            pixel_at(&without_frame.rgba, 1920, 100, 100),
            [231, 76, 60, 255],
            "before a frame arrives the layer keeps the game capture tile"
        );
        // The canvas colour comes from the picture itself, so this test does
        // not repeat the editor's background value.
        let background = pixel_at(&without_frame.rgba, 1920, 50, 50);

        let (data, width, height) = small_capture_frame();
        let live_ctx = egui::Context::default();
        app.show_preflight_frame(&live_ctx, &data, width, height);
        let live = render(&app, &live_ctx, 1920, 1080).expect("the scene has a picture");
        assert_eq!(
            pixel_at(&live.rgba, 1920, 100, 100),
            [220, 40, 40, 255],
            "the top-left quadrant is the frame, not the tile"
        );
        assert_eq!(
            pixel_at(&live.rgba, 1920, 400, 350),
            [240, 240, 240, 255],
            "the bottom-right quadrant is the frame too"
        );
        assert_ne!(
            pixel_at(&live.rgba, 1920, 100, 100),
            [231, 76, 60, 255],
            "the game capture tile is gone once the capture has pixels"
        );
        assert_eq!(
            pixel_at(&live.rgba, 1920, 50, 50),
            background,
            "the canvas around the layer stays"
        );

        // A hidden layer takes the frame away with it: the picture follows the
        // scene, not the last frame the preview produced.
        let scene_id = app.scenes.active().expect("the app has an active scene");
        let capture = app
            .source_manager
            .scene_sources(scene_id)
            .first()
            .map(|binding| binding.source_id)
            .expect("the scene has a capture layer");
        app.source_manager.set_visibility(capture, scene_id, false);
        assert!(
            render(&app, &egui::Context::default(), 1920, 1080).is_none(),
            "a hidden capture layer paints nothing, so the scene has no picture"
        );
    }

    #[test]
    fn the_program_picture_paints_the_capture_not_the_composed_frame() {
        // While a recording runs, the composed frame is what the encoder gets
        // and what the thumbnail shows. The Live picture must still paint its
        // capture layers from the raw capture; otherwise the program appears
        // inside itself, squeezed into the layer box.
        let ctx = egui::Context::default();
        let (data, width, height) = small_capture_frame();
        let mut app = placed_capture_app();
        let composed = compose_output_frame(
            app.compose_scene,
            &app.scenes,
            &app.source_manager,
            None,
            RawFrame {
                data: data.clone(),
                width,
                height,
            },
        );
        let capture = composed.capture.expect("composition ran");
        assert_eq!(
            (capture.width, capture.height),
            (width, height),
            "the capture frame is the raw capture"
        );
        assert_eq!(
            capture.data, data,
            "the raw capture is passed through unchanged"
        );
        let output = composed.output;
        assert_eq!(
            (output.width, output.height),
            (
                rivulet_core::LIVE_CANVAS_WIDTH,
                rivulet_core::LIVE_CANVAS_HEIGHT
            ),
            "the encoder receives the scene canvas"
        );
        // One recording tick: the composed frame and the raw capture both reach
        // the previews before the next repaint.
        app.pending_capture_frame = Some(capture);
        app.pending_preview_frame = Some(output.clone());
        app.update_recording_preview(&ctx);
        assert_eq!(
            (app.capture_preview.width, app.capture_preview.height),
            (width, height),
            "the picture paints the raw capture"
        );
        assert_eq!(
            (app.recording_preview.width, app.recording_preview.height),
            (output.width, output.height),
            "the thumbnail follows the composed frame"
        );

        let picture =
            render(&app, &ctx, output.width, output.height).expect("the scene has a picture");
        assert_picture_is_the_encoder_frame(&picture.rgba, &output.data, output.width);
        // Inside the capture box: the raw quadrants. A picture that painted the
        // composed canvas into the layer shows the canvas background at these
        // corners instead, because it would squeeze the whole 1920x1080 canvas
        // into the 400x300 box.
        assert_eq!(
            pixel_at(&picture.rgba, output.width, 100, 100),
            [220, 40, 40, 255],
            "the capture layer shows the raw capture, not the composed canvas"
        );
        assert_eq!(
            pixel_at(&picture.rgba, output.width, 400, 350),
            [240, 240, 240, 255]
        );
        // The composed frame carries the same capture pixels inside the box, so
        // the frame comparison alone cannot say which texture the layer used;
        // the corner checks above are the ones that do.
        assert_eq!(
            pixel_at(&output.data, output.width, 100, 100),
            pixel_at(&data, width, 0, 0),
            "the composed canvas agrees with the capture inside the box"
        );
    }

    #[test]
    fn a_scaled_layer_looks_the_same_in_the_preview_and_the_encoded_frame() {
        // The sampling contract: the picture's textures filter LINEAR and the
        // compositor interpolates with the same mapping, so a layer scaled away
        // from 1:1 may differ by rounding at most - never by filter.
        let ctx = egui::Context::default();
        let (data, width, height) = small_capture_frame();
        let mut app = placed_capture_app();
        let capture = placed_capture_source(&app);
        if let Some(source) = app.source_manager.get_source_mut(capture) {
            // 400x300 source pixels over 800x600: most pixels land between two
            // texels on both axes.
            source.transform = rivulet_core::Transform::new(100.0, 100.0, 800.0, 600.0);
        }
        let composed = compose_output_frame(
            app.compose_scene,
            &app.scenes,
            &app.source_manager,
            None,
            RawFrame {
                data: data.clone(),
                width,
                height,
            },
        );
        let output = composed.output;
        app.pending_capture_frame = composed.capture;
        app.pending_preview_frame = Some(output.clone());
        app.update_recording_preview(&ctx);

        let picture =
            render(&app, &ctx, output.width, output.height).expect("the scene has a picture");
        let mut worst = 0u8;
        let mut worst_at = (0u32, 0u32);
        for (index, (preview, encoded)) in picture
            .rgba
            .chunks_exact(4)
            .zip(output.data.chunks_exact(4))
            .enumerate()
        {
            for channel in 0..4 {
                let delta = preview[channel].abs_diff(encoded[channel]);
                if delta > worst {
                    worst = delta;
                    worst_at = (index as u32 % output.width, index as u32 / output.width);
                }
            }
        }
        assert!(
            worst <= SAMPLING_TOLERANCE,
            "a scaled layer differs by {worst} levels at {worst_at:?}, more than the \
             {SAMPLING_TOLERANCE} rounding levels the LINEAR preview and the compositor may \
             differ by"
        );
        // The seam between the source quadrants carries a blend, so this compares
        // one filter on both sides instead of a solid texel colour.
        let seam = pixel_at(&output.data, output.width, 500, 110);
        let quadrants = [
            [220, 40, 40, 255],
            [40, 220, 40, 255],
            [40, 40, 220, 255],
            [240, 240, 240, 255],
        ];
        assert!(
            !quadrants.contains(&seam),
            "the scaled frame must carry interpolated pixels at the seam, got {seam:?}"
        );
    }

    #[test]
    fn the_live_picture_box_is_the_scene_canvas_not_the_last_frame() {
        // A 4:3 capture preview must not letterbox the 16:9 program: the box is
        // reserved from the canvas the encoder writes, not from the last capture
        // frame (which jumped from 4:3 to 16:9 once the first composed frame
        // arrived).
        let ctx = egui::Context::default();
        let (data, width, height) = small_capture_frame();
        let mut app = placed_capture_app();
        // The preflight source preview: a raw capture frame, no composed frame
        // yet.
        app.show_preflight_frame(&ctx, &data, width, height);
        assert_eq!(
            (app.recording_preview.width, app.recording_preview.height),
            (width, height),
            "the last frame is the 4:3 capture"
        );
        assert_eq!(
            app.live_picture_size(),
            (
                rivulet_core::LIVE_CANVAS_WIDTH,
                rivulet_core::LIVE_CANVAS_HEIGHT
            )
        );

        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        app.draw_recording_preview_sized(ui, 1920.0, Some(1080.0));
                    });
            },
        );
        output.textures_delta.clear();
        let picture = program_background_rect(&output).expect("the program paints its canvas");
        let aspect = picture.width() / picture.height();
        assert!(
            (aspect - 16.0 / 9.0).abs() < 0.01,
            "the picture box is {aspect:.3}:1, not the 16:9 canvas"
        );
    }

    #[test]
    fn the_live_picture_box_is_the_preset_output_size() {
        // The encoder writes the preset's size, not the canvas: a 720p30
        // recording is 1280x720 even though the scene canvas is 1920x1080, so
        // the picture box reserves the output size.
        let ctx = egui::Context::default();
        let (data, width, height) = capture_frame();
        let (mut app, _) = app_with_program(&ctx, &data, width, height);
        assert_eq!(
            app.live_picture_size(),
            (width, height),
            "the Original preset keeps the canvas"
        );
        app.selected_preset = rivulet_core::RecordingPreset::P720P30;
        assert_eq!(app.live_picture_size(), (1280, 720));
        app.selected_preset = rivulet_core::RecordingPreset::P480P30;
        assert_eq!(app.live_picture_size(), (640, 480));
    }

    #[test]
    fn the_preview_at_the_output_size_is_the_encoder_frame_scaled() {
        // The preset makes `videoscale` scale the composed canvas. The picture
        // paints at that same output size, and because the layer covers the
        // canvas exactly, its sample grid is the encoder's: the frame scaled by
        // `videoscale` must be what the preview shows.
        let ctx = egui::Context::default();
        let (data, width, height) = capture_frame();
        // A one-texel white column at x = 100: at this scale it lands between
        // two output pixel centres, so only a filtered downscale blends it.
        let mut striped = data.clone();
        for y in 0..height {
            let offset = ((y * width + 100) * 4) as usize;
            striped[offset..offset + 4].copy_from_slice(&[240, 240, 240, 255]);
        }
        let mut app = full_canvas_app(&ctx, &striped, width, height);
        app.selected_preset = rivulet_core::RecordingPreset::P720P30;
        let (out_width, out_height) = app.live_picture_size();
        assert_eq!((out_width, out_height), (1280, 720));

        let picture = render(&app, &ctx, out_width, out_height).expect("the scene has a picture");
        assert_eq!((picture.width, picture.height), (out_width, out_height));

        let scene_id = app.scenes.active().expect("the app has an active scene");
        let encoded = encoded_frame(&app, scene_id, &striped);
        let scaled_encoder = scale_to_output(&encoded, width, height, out_width, out_height);
        let (worst, at) = worst_channel_delta(&picture.rgba, &scaled_encoder, out_width);
        assert!(
            worst <= SAMPLING_TOLERANCE,
            "the 720p preview differs from the encoder's scaled frame by {worst} levels at {at:?}"
        );

        // The picture is the canvas scaled, not cropped or stretched: the
        // 960-texel quadrant seam lands on the 640 px output column.
        assert_eq!(
            pixel_at(&picture.rgba, out_width, 639, 100),
            [220, 40, 40, 255]
        );
        assert_eq!(
            pixel_at(&picture.rgba, out_width, 640, 100),
            [40, 220, 40, 255]
        );
        // The downscale really interpolates: the white column is blended into
        // its neighbour, exactly like the encoder's scaler blends it.
        let stripe = pixel_at(&picture.rgba, out_width, 66, 100);
        assert_ne!(
            stripe,
            [220, 40, 40, 255],
            "a nearest-filtered picture would show the column's neighbour unblended"
        );
        assert_eq!(
            stripe,
            pixel_at(&scaled_encoder, out_width, 66, 100),
            "the preview blends the stripe the way the encoder's scaler does"
        );
    }

    #[test]
    fn the_preview_pushed_through_the_encoder_scaling_is_the_encoded_frame() {
        // The contract behind the preview: push the picture and the composed
        // frame through the same scaling the encoder applies and the two are
        // the same picture. A preview that cropped, squashed or sharpened would
        // survive the scaling and fail here.
        let (data, width, height) = capture_frame();
        let ctx = egui::Context::default();
        let (app, scene_id) = app_with_program(&ctx, &data, width, height);
        let picture = render(&app, &ctx, width, height).expect("the scene has a picture");
        let encoded = encoded_frame(&app, scene_id, &data);

        let (out_width, out_height) = (1280, 720);
        let scaled_preview = scale_to_output(&picture.rgba, width, height, out_width, out_height);
        let scaled_encoder = scale_to_output(&encoded, width, height, out_width, out_height);
        assert_eq!(scaled_preview.len(), (out_width * out_height * 4) as usize);
        assert_picture_is_the_encoder_frame(&scaled_preview, &scaled_encoder, out_width);
    }

    #[test]
    fn a_four_by_three_preset_shows_the_program_letterboxed() {
        // `videoscale` fits the 16:9 canvas into 640x480 and adds 60 px black
        // borders instead of stretching the program. The preview is the output
        // size, so it must show the same bars rather than a stretched 4:3 scene.
        let ctx = egui::Context::default();
        let (data, width, height) = capture_frame();
        let mut app = full_canvas_app(&ctx, &data, width, height);
        app.selected_preset = rivulet_core::RecordingPreset::P480P30;
        assert_eq!(app.live_picture_size(), (640, 480));

        let picture = render(&app, &ctx, 640, 480).expect("the scene has a picture");
        assert_eq!((picture.width, picture.height), (640, 480));
        for y in [0, 30, 59, 420, 450, 479] {
            assert_eq!(
                pixel_at(&picture.rgba, 640, 320, y),
                [0, 0, 0, 255],
                "row {y} is part of the letterbox"
            );
        }
        // The program keeps its full width and 16:9 shape inside the bars.
        assert_eq!(
            pixel_at(&picture.rgba, 640, 100, 60),
            [220, 40, 40, 255],
            "the first program row is the capture's top-left quadrant"
        );
        assert_eq!(
            pixel_at(&picture.rgba, 640, 0, 240),
            [40, 40, 220, 255],
            "the program reaches the box edges, not a cropped middle"
        );
    }

    #[test]
    fn the_headless_program_picture_is_written_as_a_png() {
        let (data, width, height) = capture_frame();
        let ctx = egui::Context::default();
        let (app, _) = app_with_program(&ctx, &data, width, height);
        let picture = render(&app, &ctx, width, height).expect("the scene has a picture");
        let png = picture.to_png_bytes().expect("the picture encodes as PNG");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory(&png).expect("the PNG decodes");
        assert_eq!((decoded.width(), decoded.height()), (width, height));
    }

    #[test]
    #[ignore = "writes a PNG artifact for manual inspection"]
    fn writes_the_program_picture_for_manual_inspection() {
        // `cargo test -p rivulet-gui writes_the_program_picture -- --ignored`
        // leaves the headless picture next to the build output, so it can be
        // opened beside a recording without a display.
        let (data, width, height) = capture_frame();
        let ctx = egui::Context::default();
        let (app, _) = app_with_program(&ctx, &data, width, height);
        let picture = render(&app, &ctx, width, height).expect("the scene has a picture");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/headless-program-picture.png");
        std::fs::write(&path, picture.to_png_bytes().expect("PNG"))
            .expect("writing the picture must succeed");
        assert!(path.exists(), "{} was not written", path.display());
    }

    #[test]
    fn a_scene_without_a_picture_renders_nothing() {
        // The renderer must not invent a black program for a scene the Live tab
        // would fall back out of.
        let ctx = egui::Context::default();
        let app = RivuletApp {
            compose_scene: false,
            ..RivuletApp::default()
        };
        assert!(render(&app, &ctx, 64, 48).is_none());
    }
}
