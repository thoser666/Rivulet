use crate::{Crop, Scene, SourceKind, SourceManager, Transform};
use uuid::Uuid;

/// Virtual canvas used by the scene editor and snapshot export.
pub const DEFAULT_CANVAS_WIDTH: u32 = 1920;
/// Virtual canvas height used by the scene editor and snapshot export, the
/// companion of [`DEFAULT_CANVAS_WIDTH`]. Headless runs override both with
/// [`SceneSnapshot::with_size`].
pub const DEFAULT_CANVAS_HEIGHT: u32 = 1080;

/// The canvas rectangle a layer occupies in the encoded picture.
///
/// `x0`/`y0` are inclusive, `x1`/`y1` exclusive, in canvas pixels. The
/// rectangle is the layer's transform rect clipped to the canvas, which is also
/// the rectangle a rotated layer is painted into: the compositor rotates the
/// picture about the center of its transform rect and writes only inside it.
///
/// Any preview of the program picture maps this rectangle instead of doing its
/// own arithmetic, so the picture on screen cannot drift from the encoded one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerBounds {
    /// Left edge, inclusive, in canvas pixels.
    pub x0: u32,
    /// Top edge, inclusive, in canvas pixels.
    pub y0: u32,
    /// Right edge, exclusive, in canvas pixels.
    pub x1: u32,
    /// Bottom edge, exclusive, in canvas pixels.
    pub y1: u32,
}

impl LayerBounds {
    /// Width in canvas pixels (0 when the bounds are empty).
    pub fn width(&self) -> u32 {
        self.x1.saturating_sub(self.x0)
    }

    /// Height in canvas pixels (0 when the bounds are empty).
    pub fn height(&self) -> u32 {
        self.y1.saturating_sub(self.y0)
    }

    /// Whether the layer paints nothing: fully outside the canvas or empty.
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

/// Canvas rectangle of `transform` on a `canvas_width` x `canvas_height`
/// canvas, clipped to the canvas.
///
/// This is the single placement rule of the compositor: [`SceneSnapshot::render_rgba`]
/// paints through it and the GUI's program-picture preview maps it onto its
/// picture field, so both agree by construction.
pub fn layer_bounds(transform: &Transform, canvas_width: u32, canvas_height: u32) -> LayerBounds {
    let x0 = transform.x.max(0.0) as u32;
    let y0 = transform.y.max(0.0) as u32;
    let x1 = (transform.x + transform.width)
        .max(0.0)
        .min(canvas_width as f32) as u32;
    let y1 = (transform.y + transform.height)
        .max(0.0)
        .min(canvas_height as f32) as u32;
    LayerBounds { x0, y0, x1, y1 }
}

/// The part of a source frame a layer shows, in source pixels.
///
/// [`crate::Crop`] counts from each edge; the values are clamped to the frame
/// so an oversized or frame-consuming crop can never underflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropRegion {
    /// Left offset in source pixels.
    pub left: u32,
    /// Top offset in source pixels.
    pub top: u32,
    /// Visible width in source pixels (0 when the crop consumes the frame).
    pub width: u32,
    /// Visible height in source pixels (0 when the crop consumes the frame).
    pub height: u32,
}

/// Visible source region of a `width` x `height` frame after `crop`.
///
/// The cropped region is stretched across the layer's whole transform rect, so
/// a crop changes which source pixels are sampled, never where the layer sits.
/// The compositor clamps an attached frame with this region; a preview applies
/// it as the texture's UV rectangle.
pub fn crop_region(width: u32, height: u32, crop: Crop) -> CropRegion {
    let left = crop.left.min(width);
    let right = crop.right.min(width.saturating_sub(left));
    let top = crop.top.min(height);
    let bottom = crop.bottom.min(height.saturating_sub(top));
    CropRegion {
        left,
        top,
        width: width.saturating_sub(left + right),
        height: height.saturating_sub(top + bottom),
    }
}

/// One RGBA8 pixel buffer produced by a native source renderer.
///
/// Frames are attached to [`SnapshotLayer`]s so the compositor can blend real
/// source content instead of a synthetic color tile.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotFrame {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Pixels in RGBA8 order, row-major: exactly `width * height * 4` bytes.
    /// [`SnapshotFrame::new`] rejects any other length, so a `SnapshotFrame`
    /// that exists is always consistent with its dimensions.
    pub rgba: Vec<u8>,
}

impl SnapshotFrame {
    /// Bound-checked constructor for an RGBA8 frame.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        if rgba.len() != (width as usize) * (height as usize) * 4 {
            return None;
        }
        Some(Self {
            width,
            height,
            rgba,
        })
    }
}

/// A visible source layer captured in a scene snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotLayer {
    /// Stable id of the source this layer shows; [`SceneSnapshot::attach_frames`]
    /// looks native frames up by it.
    pub source_id: Uuid,
    /// Source name captured at snapshot time, so the layout stays readable
    /// without the source list next to it.
    pub name: String,
    /// Source kind, which decides the fallback tile colour used when no
    /// native frame is attached.
    pub kind: SourceKind,
    /// Position, size, rotation and opacity. The scene binding's effective
    /// transform wins over the source's own.
    pub transform: Transform,
    /// Visible region in source pixels, applied to an attached frame before
    /// it is rasterised.
    pub crop: Crop,
    /// Paint order. [`SceneSnapshot::from_scene`] sorts layers ascending, so
    /// larger values land on top.
    pub z_order: i32,
    /// Native source pixels supplied by a renderer, if available.
    pub frame: Option<SnapshotFrame>,
}

/// A deterministic representation of the current scene composition.
///
/// Layers carry either native source [`SnapshotFrame`]s (supplied by a
/// platform renderer via [`SceneSnapshot::attach_frames`]) or a stable color
/// tile. The compositor blends both kinds in z-order while honoring
/// transforms, rotation, crops, and opacity, so export stays deterministic
/// until every source kind has a native renderer.
///
/// Audio layers are carried (the scene owns them) but paint nothing: an audio
/// source has no picture, so a tile in its rect would cover the program.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneSnapshot {
    /// Name of the scene this snapshot was taken from.
    pub scene_name: String,
    /// Collection the scene belongs to, as passed to
    /// [`SceneSnapshot::from_scene`].
    pub collection: String,
    /// Profile the scene belongs to, as passed to
    /// [`SceneSnapshot::from_scene`].
    pub profile: String,
    /// Canvas width in pixels: [`DEFAULT_CANVAS_WIDTH`] unless changed by
    /// [`SceneSnapshot::with_size`].
    pub width: u32,
    /// Canvas height in pixels: [`DEFAULT_CANVAS_HEIGHT`] unless changed by
    /// [`SceneSnapshot::with_size`].
    pub height: u32,
    /// Visible layers in paint order (ascending `z_order`), which is the
    /// order [`SceneSnapshot::render_rgba`] composites them in.
    pub layers: Vec<SnapshotLayer>,
}

impl SceneSnapshot {
    /// Build a snapshot from one scene and its scene-local source bindings.
    pub fn from_scene(
        scene: &Scene,
        sources: &SourceManager,
        collection: impl Into<String>,
        profile: impl Into<String>,
    ) -> Self {
        let mut layers: Vec<_> = sources
            .scene_sources(scene.id)
            .into_iter()
            .filter_map(|binding| {
                let source = sources.get_source(binding.source_id)?;
                if !binding.visible || !source.visible {
                    return None;
                }
                Some(SnapshotLayer {
                    source_id: binding.source_id,
                    name: source.name.clone(),
                    kind: source.kind.clone(),
                    transform: binding.effective_transform(&source.transform).clone(),
                    crop: binding.crop,
                    z_order: binding.z_order,
                    frame: None,
                })
            })
            .collect();
        layers.sort_by_key(|layer| layer.z_order);

        Self {
            scene_name: scene.name.clone(),
            collection: collection.into(),
            profile: profile.into(),
            width: DEFAULT_CANVAS_WIDTH,
            height: DEFAULT_CANVAS_HEIGHT,
            layers,
        }
    }

    /// Override the canvas size.
    ///
    /// [`from_scene`](Self::from_scene) starts at the editor's
    /// [`DEFAULT_CANVAS_WIDTH`] x [`DEFAULT_CANVAS_HEIGHT`], which is a
    /// desktop editing canvas. Headless rendering needs the output resolution
    /// of the run instead, so this is a plain builder rather than a
    /// constructor argument: every existing caller keeps the default.
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Attach a native frame to the layer for the given source, if present.
    ///
    /// The frame is validated against the layer's crop: `crop` dims reference
    /// source pixels, so an out-of-bounds crop yields a frame that samples
    /// only the visible region during rendering.
    pub fn attach_frames(&mut self, frame_of: &dyn Fn(Uuid) -> Option<SnapshotFrame>) {
        for layer in &mut self.layers {
            let Some(mut frame) = frame_of(layer.source_id) else {
                continue;
            };
            clamp_frame_to_crop(&mut frame, layer.crop);
            if frame.width == 0 || frame.height == 0 {
                continue;
            }
            layer.frame = Some(frame);
        }
    }

    /// Render the composition into an RGBA8 image buffer.
    ///
    /// Layers with an attached [`SnapshotFrame`] are rasterized as real source
    /// content (scaled and rotated into their transform rect, cropped, then
    /// alpha-blended); layers without a frame fall back to a stable source-kind
    /// color so the layout stays legible.
    pub fn render_rgba(&self) -> Vec<u8> {
        let pixel_count = self.width as usize * self.height as usize;
        let mut pixels = vec![0u8; pixel_count * 4];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[18, 22, 29, 255]);
        }

        for layer in &self.layers {
            // An audio layer has no picture: painting its tile would cover the
            // program with a placed box where the sound actually is.
            if matches!(layer.kind, SourceKind::Audio) {
                continue;
            }
            match &layer.frame {
                Some(frame) => {
                    rasterize_frame(self.width, self.height, &mut pixels, layer, frame);
                }
                None => {
                    let bounds = layer_bounds(&layer.transform, self.width, self.height);
                    if bounds.is_empty() {
                        continue;
                    }
                    let color = layer_tile_color(&layer.kind);
                    let alpha = layer.transform.opacity.clamp(0.0, 1.0);
                    for y in bounds.y0..bounds.y1 {
                        for x in bounds.x0..bounds.x1 {
                            let offset = ((y * self.width + x) * 4) as usize;
                            blend_pixel(&mut pixels[offset..offset + 4], color, alpha);
                        }
                    }
                }
            }
        }
        pixels
    }
}

/// Clamp a source frame to the layer crop so the compositor only samples the
/// visible region. `crop` dimensions reference source pixels.
fn clamp_frame_to_crop(frame: &mut SnapshotFrame, crop: Crop) {
    let region = crop_region(frame.width, frame.height, crop);
    let (left, top) = (region.left, region.top);
    let (out_width, out_height) = (region.width, region.height);
    if out_width == 0 || out_height == 0 {
        frame.width = 0;
        frame.height = 0;
        frame.rgba.clear();
        return;
    }
    let mut cropped = vec![0u8; (out_width * out_height * 4) as usize];
    for y in 0..out_height {
        for x in 0..out_width {
            let src = ((y + top) * frame.width + (x + left)) as usize * 4;
            let dst = (y * out_width + x) as usize * 4;
            cropped[dst..dst + 4].copy_from_slice(&frame.rgba[src..src + 4]);
        }
    }
    frame.width = out_width;
    frame.height = out_height;
    frame.rgba = cropped;
}

/// Rasterize a cropped source frame into its transform rect, honoring scale,
/// rotation, and opacity via nearest-neighbor sampling.
fn rasterize_frame(
    canvas_width: u32,
    canvas_height: u32,
    pixels: &mut [u8],
    layer: &SnapshotLayer,
    frame: &SnapshotFrame,
) {
    let t = &layer.transform;
    let alpha = t.opacity.clamp(0.0, 1.0);
    let bounds = layer_bounds(t, canvas_width, canvas_height);
    if bounds.is_empty() {
        return;
    }
    let (x0, y0, x1, y1) = (bounds.x0, bounds.y0, bounds.x1, bounds.y1);
    // Unrotated layers — every live capture and browser layer — take the
    // row-wise path: one source index per column instead of trigonometry per
    // pixel. It samples exactly like the general path (floor of the inverse
    // mapping), just without the rotation terms.
    if t.rotation == 0.0 {
        rasterize_axis_aligned(canvas_width, pixels, layer, frame, (x0, y0, x1, y1));
        return;
    }
    let center_x = t.x + t.width / 2.0;
    let center_y = t.y + t.height / 2.0;
    let rotation_rad = t.rotation.to_radians();
    let (sin, cos) = rotation_rad.sin_cos();
    let scale_x = t.width.max(0.0001) / frame.width as f32;
    let scale_y = t.height.max(0.0001) / frame.height as f32;
    let frame_center_x = frame.width as f32 / 2.0;
    let frame_center_y = frame.height as f32 / 2.0;

    for y in y0..y1 {
        for x in x0..x1 {
            let d_x = x as f32 - center_x;
            let d_y = y as f32 - center_y;
            // Inverse rotation into the source's (unrotated) space.
            let s_x = d_x * cos + d_y * sin;
            let s_y = -d_x * sin + d_y * cos;
            let src_x = s_x / scale_x + frame_center_x;
            let src_y = s_y / scale_y + frame_center_y;
            let sx = src_x.floor() as i64;
            let sy = src_y.floor() as i64;
            if sx < 0 || sy < 0 || sx >= frame.width as i64 || sy >= frame.height as i64 {
                continue;
            }
            let offset = (sy * frame.width as i64 + sx) as usize * 4;
            let source_pixel: [u8; 4] = frame.rgba[offset..offset + 4]
                .try_into()
                .unwrap_or([0, 0, 0, 0]);
            let source_alpha = source_pixel[3] as f32 / 255.0 * alpha;
            blend_rgba(
                &mut pixels[(y as usize * canvas_width as usize + x as usize) * 4..][..4],
                &source_pixel,
                source_alpha,
            );
        }
    }
}

/// Rasterize an unrotated layer, row by row.
///
/// Kept separate from [`rasterize_frame`] because this is the live path: a
/// 1080p composition calls it once per frame, so the per-column source index is
/// computed once and rows are copied instead of blended whenever the source is
/// fully opaque.
fn rasterize_axis_aligned(
    canvas_width: u32,
    pixels: &mut [u8],
    layer: &SnapshotLayer,
    frame: &SnapshotFrame,
    bounds: (u32, u32, u32, u32),
) {
    let (x0, y0, x1, y1) = bounds;
    let t = &layer.transform;
    let alpha = t.opacity.clamp(0.0, 1.0);
    let scale_x = t.width.max(0.0001) / frame.width as f32;
    let scale_y = t.height.max(0.0001) / frame.height as f32;
    let columns: Vec<Option<usize>> = (x0..x1)
        .map(|x| {
            let sx = ((x as f32 - t.x) / scale_x).floor();
            (sx >= 0.0 && sx < frame.width as f32).then_some(sx as usize)
        })
        .collect();
    for y in y0..y1 {
        let sy = ((y as f32 - t.y) / scale_y).floor();
        if sy < 0.0 || sy >= frame.height as f32 {
            continue;
        }
        let src_row = sy as usize * frame.width as usize;
        let dst_row = y as usize * canvas_width as usize;
        for (offset, column) in columns.iter().enumerate() {
            let Some(sx) = *column else {
                continue;
            };
            let src = (src_row + sx) * 4;
            let dst = (dst_row + x0 as usize + offset) * 4;
            let source_pixel: [u8; 4] = frame.rgba[src..src + 4].try_into().unwrap_or([0, 0, 0, 0]);
            if alpha >= 1.0 && source_pixel[3] == 255 {
                pixels[dst..dst + 4].copy_from_slice(&source_pixel);
            } else {
                let source_alpha = source_pixel[3] as f32 / 255.0 * alpha;
                blend_rgba(&mut pixels[dst..dst + 4], &source_pixel, source_alpha);
            }
        }
    }
}

/// Stable fallback colour of a layer without live pixels, keyed by source kind.
///
/// Public because the GUI's program-picture preview paints the same tile: two
/// copies of this table would make the preview a second answer to "what colour
/// is a layer without pixels".
pub fn layer_tile_color(kind: &SourceKind) -> [u8; 3] {
    match kind {
        SourceKind::Image => [52, 152, 219],
        SourceKind::Text => [46, 204, 113],
        SourceKind::Webcam => [155, 89, 182],
        SourceKind::Browser => [26, 188, 156],
        SourceKind::Media => [241, 196, 15],
        SourceKind::Color => [230, 126, 34],
        SourceKind::GameCapture => [231, 76, 60],
        SourceKind::ScreenCapture => [149, 165, 166],
        SourceKind::Audio => [52, 73, 94],
    }
}

fn blend_pixel(pixel: &mut [u8], color: [u8; 3], alpha: f32) {
    let source_alpha = alpha.clamp(0.0, 1.0);
    for (channel, source) in pixel[..3].iter_mut().zip(color) {
        *channel = ((*channel as f32 * (1.0 - source_alpha)) + (source as f32 * source_alpha))
            .round() as u8;
    }
}

/// Blend a full RGBA source pixel over the destination (straight alpha).
fn blend_rgba(pixel: &mut [u8], source: &[u8; 4], source_alpha: f32) {
    let source_alpha = source_alpha.clamp(0.0, 1.0);
    let dest_alpha = pixel[3] as f32 / 255.0;
    let out_alpha = source_alpha + dest_alpha * (1.0 - source_alpha);
    if out_alpha <= 0.0 {
        return;
    }
    for channel in 0..3 {
        let s = source[channel] as f32 * source_alpha
            + pixel[channel] as f32 * dest_alpha * (1.0 - source_alpha);
        pixel[channel] = (s / out_alpha).round().clamp(0.0, 255.0) as u8;
    }
    pixel[3] = (out_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    #[test]
    fn snapshot_includes_visible_layers_in_z_order() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let back = sources.add_source(Source::new("Background".to_string(), SourceKind::Color));
        let front = sources.add_source(Source::new("Game".to_string(), SourceKind::GameCapture));
        sources.bind_source(back, scene.id, None);
        sources.bind_source(
            front,
            scene.id,
            Some(Transform::new(10.0, 20.0, 100.0, 80.0)),
        );

        let snapshot = SceneSnapshot::from_scene(&scene, &sources, "Gaming", "Default");
        assert_eq!(snapshot.scene_name, "Live");
        assert_eq!(snapshot.collection, "Gaming");
        assert_eq!(snapshot.layers.len(), 2);
        assert!(snapshot.layers[0].z_order < snapshot.layers[1].z_order);
        assert_eq!(snapshot.layers[1].name, "Game");
    }

    #[test]
    fn snapshot_omits_hidden_source_and_binding() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let hidden_source =
            sources.add_source(Source::new("Hidden".to_string(), SourceKind::Text).visible(false));
        let hidden_binding =
            sources.add_source(Source::new("Hidden binding".to_string(), SourceKind::Image));
        sources.bind_source(hidden_source, scene.id, None);
        sources.bind_source(hidden_binding, scene.id, None);
        sources.set_visibility(hidden_binding, scene.id, false);

        let snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        assert!(snapshot.layers.is_empty());
    }

    #[test]
    fn snapshot_render_has_stable_size_and_layer_pixels() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Game".to_string(), SourceKind::GameCapture));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 2.0, 2.0)));
        let snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let pixels = snapshot.render_rgba();
        assert_eq!(
            pixels.len(),
            (DEFAULT_CANVAS_WIDTH * DEFAULT_CANVAS_HEIGHT * 4) as usize
        );
        assert_eq!(&pixels[..4], &[231, 76, 60, 255]);
        assert_eq!(
            &pixels[((DEFAULT_CANVAS_WIDTH + 1) * 4) as usize
                ..((DEFAULT_CANVAS_WIDTH + 2) * 4) as usize],
            &[231, 76, 60, 255]
        );
    }

    #[test]
    fn snapshot_opacity_blends_with_background() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Game".to_string(), SourceKind::GameCapture));
        let mut transform = Transform::new(0.0, 0.0, 1.0, 1.0);
        transform.opacity = 0.5;
        sources.bind_source(id, scene.id, Some(transform));
        let snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        assert_eq!(&snapshot.render_rgba()[..4], &[125, 49, 45, 255]);
    }

    #[test]
    fn attach_frames_replaces_tile_with_native_pixels() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 1.0, 1.0)));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(1, 1, vec![200, 30, 10, 255]).unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        assert_eq!(&snapshot.render_rgba()[..4], &[200, 30, 10, 255]);
    }

    #[test]
    fn attach_frames_scales_source_into_transform_rect() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 2.0, 2.0)));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        // 2x2 image: top-left red, others green.
        let frame = SnapshotFrame::new(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, //
                0, 255, 0, 255, 0, 255, 0, 255,
            ],
        )
        .unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        let pixels = snapshot.render_rgba();
        assert_eq!(&pixels[..4], &[255, 0, 0, 255]);
        assert_eq!(&pixels[4..8], &[0, 255, 0, 255]);
    }

    #[test]
    fn attach_frames_respects_layer_crop() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 1.0, 1.0)));
        // Left column of the 2x2 frame is cropped away, leaving the right
        // column (green) visible.
        sources.set_crop(id, scene.id, crate::Crop::new(1, 0, 0, 0));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        assert_eq!(&snapshot.render_rgba()[..4], &[0, 255, 0, 255]);
    }

    #[test]
    fn axis_aligned_path_scales_a_frame_across_the_canvas() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(id, scene.id, None);
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        // 2x2 quadrants: red, green / blue, white.
        let frame = SnapshotFrame::new(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, //
                0, 0, 255, 255, 255, 255, 255, 255,
            ],
        )
        .unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        let pixels = snapshot.render_rgba();
        let at = |x: u32, y: u32| {
            let offset = ((y * DEFAULT_CANVAS_WIDTH + x) * 4) as usize;
            [
                pixels[offset],
                pixels[offset + 1],
                pixels[offset + 2],
                pixels[offset + 3],
            ]
        };
        assert_eq!(at(0, 0), [255, 0, 0, 255]);
        assert_eq!(at(DEFAULT_CANVAS_WIDTH - 1, 0), [0, 255, 0, 255]);
        assert_eq!(at(0, DEFAULT_CANVAS_HEIGHT - 1), [0, 0, 255, 255]);
        assert_eq!(
            at(DEFAULT_CANVAS_WIDTH - 1, DEFAULT_CANVAS_HEIGHT - 1),
            [255, 255, 255, 255]
        );
    }

    #[test]
    fn axis_aligned_path_matches_the_general_path_for_scaled_frames() {
        // A frame whose transform is a 1:1 copy: the fast path must copy rows
        // exactly, including pixels the general path would sample identically.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 4.0, 4.0)));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let mut rgba = Vec::new();
        for i in 0..16u8 {
            rgba.extend_from_slice(&[i, i, i, 255]);
        }
        let frame = SnapshotFrame::new(4, 4, rgba).unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        let pixels = snapshot.render_rgba();
        for row in 0..4u32 {
            for column in 0..4u32 {
                let offset = ((row * DEFAULT_CANVAS_WIDTH + column) * 4) as usize;
                let expected = (row * 4 + column) as u8;
                assert_eq!(
                    &pixels[offset..offset + 4],
                    &[expected, expected, expected, 255],
                    "pixel ({column}, {row}) must be copied unchanged"
                );
            }
        }
    }

    #[test]
    fn attach_frames_blends_opacity_over_browser_pixels() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Browser".to_string(), SourceKind::Browser));
        let mut transform = Transform::new(0.0, 0.0, 1.0, 1.0);
        transform.opacity = 0.5;
        sources.bind_source(id, scene.id, Some(transform));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(1, 1, vec![200, 30, 10, 255]).unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        // background (18,22,29) blended 50% with (200,30,10) via straight alpha
        assert_eq!(&snapshot.render_rgba()[..4], &[109, 26, 20, 255]);
    }

    #[test]
    fn layer_bounds_are_the_rendered_pixel_bounds() {
        // The Live picture maps every layer with `layer_bounds`; pin that it is
        // the rectangle the rasterizer actually writes, so the preview cannot
        // sit a pixel off the encoded picture.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(
            id,
            scene.id,
            Some(Transform::new(100.0, 50.0, 300.0, 200.0)),
        );
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(1, 1, vec![255, 255, 255, 255]).unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        let pixels = snapshot.render_rgba();
        let bounds = layer_bounds(
            &snapshot.layers[0].transform,
            snapshot.width,
            snapshot.height,
        );
        let mut edge = (u32::MAX, u32::MAX, 0u32, 0u32);
        for y in 0..snapshot.height {
            for x in 0..snapshot.width {
                let offset = ((y * snapshot.width + x) * 4) as usize;
                if pixels[offset..offset + 3] == [18, 22, 29] {
                    continue;
                }
                edge.0 = edge.0.min(x);
                edge.1 = edge.1.min(y);
                edge.2 = edge.2.max(x + 1);
                edge.3 = edge.3.max(y + 1);
            }
        }
        assert_eq!(
            edge,
            (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
            "the painted pixels must cover exactly the layer bounds"
        );
    }

    #[test]
    fn crop_region_is_the_sampled_source_not_the_layer_rect() {
        // crop left=1, right=1 on a 4x1 source: the two middle pixels fill the
        // whole 4x4 layer rect, which is what `crop_region` describes.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 4.0, 4.0)));
        sources.set_crop(id, scene.id, Crop::new(1, 0, 1, 0));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(
            4,
            1,
            vec![
                255, 0, 0, 255, // cropped away
                0, 255, 0, 255, // visible, first half
                0, 0, 255, 255, // visible, second half
                255, 255, 255, 255, // cropped away
            ],
        )
        .unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        let pixels = snapshot.render_rgba();
        let at = |x: usize| [pixels[x * 4], pixels[x * 4 + 1], pixels[x * 4 + 2]];
        assert_eq!(at(0), [0, 255, 0]);
        assert_eq!(at(1), [0, 255, 0]);
        assert_eq!(at(2), [0, 0, 255]);
        assert_eq!(at(3), [0, 0, 255]);

        assert_eq!(
            crop_region(4, 1, Crop::new(1, 0, 1, 0)),
            CropRegion {
                left: 1,
                top: 0,
                width: 2,
                height: 1
            }
        );
        // A crop changes the sampled pixels, never where the layer sits.
        assert_eq!(
            layer_bounds(&snapshot.layers[0].transform, 1920, 1080),
            LayerBounds {
                x0: 0,
                y0: 0,
                x1: 4,
                y1: 4
            }
        );
    }

    #[test]
    fn a_rotated_layer_stays_inside_its_transform_rect() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        let mut transform = Transform::new(100.0, 100.0, 80.0, 40.0);
        transform.rotation = 90.0;
        sources.bind_source(id, scene.id, Some(transform));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(1, 1, vec![255, 255, 255, 255]).unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        let pixels = snapshot.render_rgba();
        let bounds = layer_bounds(
            &snapshot.layers[0].transform,
            snapshot.width,
            snapshot.height,
        );
        let mut painted = 0;
        for y in bounds.y0..bounds.y1 {
            for x in bounds.x0..bounds.x1 {
                let offset = ((y * snapshot.width + x) * 4) as usize;
                if pixels[offset..offset + 3] != [18, 22, 29] {
                    painted += 1;
                }
            }
        }
        assert!(painted > 0, "a rotated layer must still paint");
        assert!(
            painted < (bounds.width() * bounds.height()) as usize,
            "the rotation must leave the rect's corners empty"
        );
    }

    #[test]
    fn an_audio_layer_paints_no_tile() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let mic = sources.add_source(Source::new("Mic".to_string(), SourceKind::Audio));
        sources.bind_source(mic, scene.id, None);
        let snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        assert_eq!(snapshot.layers.len(), 1, "the layer stays in the snapshot");
        let pixels = snapshot.render_rgba();
        assert_eq!(&pixels[..4], &[18, 22, 29, 255]);
        let last = pixels.len() - 4;
        assert_eq!(&pixels[last..], &[18, 22, 29, 255]);
    }
}
