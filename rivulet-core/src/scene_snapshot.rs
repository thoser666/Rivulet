use crate::{Crop, Scene, SourceKind, SourceManager, Transform};
use std::sync::Arc;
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
/// rectangle is the layer's transform rect clipped to the canvas; a rotated
/// layer is painted about the center of its rect, so its rectangle is the
/// axis-aligned bounding box of the rotated rect instead - the corners of a
/// rotation reach outside the unrotated rect, and clipping to it would cut the
/// picture off.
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
    if transform.width <= 0.0 || transform.height <= 0.0 {
        return LayerBounds {
            x0: 0,
            y0: 0,
            x1: 0,
            y1: 0,
        };
    }
    let (min_x, min_y, max_x, max_y) = unclipped_bounds(transform);
    LayerBounds {
        x0: snap_edge(min_x).clamp(0.0, canvas_width as f32).floor() as u32,
        y0: snap_edge(min_y).clamp(0.0, canvas_height as f32).floor() as u32,
        x1: snap_edge(max_x).clamp(0.0, canvas_width as f32).ceil() as u32,
        y1: snap_edge(max_y).clamp(0.0, canvas_height as f32).ceil() as u32,
    }
}

/// Snap an edge within a thousandth of a pixel onto that pixel.
///
/// `sin`/`cos` of a right angle are off by an ulp in `f32`, which would turn a
/// 90-degree layer's exact edge into `119.99999` and claim an extra row or
/// column the rasterizer never paints.
fn snap_edge(value: f32) -> f32 {
    let rounded = value.round();
    if (value - rounded).abs() < 1e-3 {
        rounded
    } else {
        value
    }
}

/// The rectangle a layer paints, in canvas pixels, before clipping.
///
/// An unrotated layer paints its transform rect. A rotated layer is painted
/// about the center of that rect, so its rectangle is the rect's axis-aligned
/// bounding box: a 90-degree turn of an 80x40 layer at (100,100) reaches from
/// y=80 to y=160, not just the 100..140 band of the unrotated rect.
fn unclipped_bounds(transform: &Transform) -> (f32, f32, f32, f32) {
    let half_width = transform.width / 2.0;
    let half_height = transform.height / 2.0;
    let center_x = transform.x + half_width;
    let center_y = transform.y + half_height;
    if transform.rotation == 0.0 {
        return (
            transform.x,
            transform.y,
            transform.x + transform.width,
            transform.y + transform.height,
        );
    }
    let (sin, cos) = transform.rotation.to_radians().sin_cos();
    let extent_x = (half_width * cos).abs() + (half_height * sin).abs();
    let extent_y = (half_width * sin).abs() + (half_height * cos).abs();
    (
        center_x - extent_x,
        center_y - extent_y,
        center_x + extent_x,
        center_y + extent_y,
    )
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
    ///
    /// Shared rather than owned: one live capture feeds several layers of a
    /// scene, and a copy per layer would mean a full-frame memory copy for
    /// every one of them on every composed frame.
    pub frame: Option<Arc<SnapshotFrame>>,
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
    ///
    /// Every layer gets its own frame, so a caller that hands the same live
    /// capture to several layers copies it per layer. Callers in the live path
    /// use [`SceneSnapshot::attach_shared_frames`] instead.
    pub fn attach_frames(&mut self, frame_of: &dyn Fn(Uuid) -> Option<SnapshotFrame>) {
        self.attach_shared_frames(&|source_id| frame_of(source_id).map(Arc::new));
    }

    /// Attach native frames that several layers can share.
    ///
    /// A live capture fills every capture layer of a scene with the same
    /// pixels, so the caller builds the frame once and hands out clones of the
    /// [`Arc`] instead of a full copy per layer. A layer with a crop still gets
    /// its own cropped copy, because the crop changes the sampled region.
    pub fn attach_shared_frames(&mut self, frame_of: &dyn Fn(Uuid) -> Option<Arc<SnapshotFrame>>) {
        for layer in &mut self.layers {
            let Some(mut frame) = frame_of(layer.source_id) else {
                continue;
            };
            // Only a crop needs its own pixels; without one the layer keeps
            // the shared frame, so `make_mut` must not run first.
            if layer.crop != Crop::default() {
                clamp_frame_to_crop(Arc::make_mut(&mut frame), layer.crop);
            }
            if frame.width == 0 || frame.height == 0 {
                continue;
            }
            layer.frame = Some(frame);
        }
    }

    /// Render the composition into an RGBA8 image buffer.
    ///
    /// Layers with an attached [`SnapshotFrame`] are rasterized as real source
    /// content (scaled, cropped, and rotated inside the bounding box of their
    /// rotated rect, then alpha-blended); layers without a frame fall back to a
    /// stable source-kind color so the layout stays legible.
    ///
    /// The bottom-most picture layer is painted by the separable scale of
    /// [`scale_frame_into`] when it is one full-canvas capture: that layer is
    /// the whole picture there, and one filtered row per output row is much
    /// cheaper than a four-texel sample per canvas pixel.
    pub fn render_rgba(&self) -> Vec<u8> {
        let pixel_count = self.width as usize * self.height as usize;
        let mut pixels = vec![0u8; pixel_count * 4];
        let base = self.base_full_frame_capture();
        let first = match base {
            Some((index, frame)) => {
                scale_frame_into(frame, self.width, self.height, &mut pixels);
                index + 1
            }
            None => {
                fill_canvas_background(&mut pixels);
                0
            }
        };
        self.paint_layers(&mut pixels, first);
        pixels
    }

    /// The bottom-most picture layer, when it is one opaque capture across the
    /// whole canvas.
    ///
    /// Layers before it (audio layers) paint nothing, so [`Self::render_rgba`]
    /// can start the canvas with that capture and walk the layers above it.
    /// Every deviation keeps the per-pixel rasterizer: a placed, cropped,
    /// rotated or faded layer, a layer that is not a capture, a capture that
    /// does not sit on exactly `0, 0 .. width, height` (the scale samples the
    /// frame across that rect, so a larger or shifted rect would land the
    /// picture elsewhere), and a capture with a single transparent pixel (the
    /// walk blends it over the canvas background; the scale would replace it).
    fn base_full_frame_capture(&self) -> Option<(usize, &SnapshotFrame)> {
        let (index, layer) = self
            .layers
            .iter()
            .enumerate()
            .find(|(_, layer)| !matches!(layer.kind, SourceKind::Audio))?;
        let frame = layer.frame.as_deref()?;
        if !matches!(
            layer.kind,
            SourceKind::ScreenCapture | SourceKind::GameCapture | SourceKind::Webcam
        ) {
            return None;
        }
        let transform = &layer.transform;
        if layer.crop != Crop::default() || transform.rotation != 0.0 || transform.opacity < 1.0 {
            return None;
        }
        if transform.x != 0.0
            || transform.y != 0.0
            || transform.width != self.width as f32
            || transform.height != self.height as f32
        {
            return None;
        }
        if !is_opaque(frame) {
            return None;
        }
        Some((index, frame))
    }

    /// Paint the layers from `first` upwards onto `pixels`.
    fn paint_layers(&self, pixels: &mut [u8], first: usize) {
        for layer in &self.layers[first..] {
            // An audio layer has no picture: painting its tile would cover the
            // program with a placed box where the sound actually is.
            if matches!(layer.kind, SourceKind::Audio) {
                continue;
            }
            match &layer.frame {
                Some(frame) => {
                    rasterize_frame(self.width, self.height, pixels, layer, frame);
                }
                None => {
                    let bounds = layer_bounds(&layer.transform, self.width, self.height);
                    if bounds.is_empty() {
                        continue;
                    }
                    let color = layer_tile_color(&layer.kind);
                    let alpha = layer.transform.opacity.clamp(0.0, 1.0);
                    if layer.transform.rotation == 0.0 && alpha >= 1.0 {
                        // A full-opacity tile replaces the pixels under it, so
                        // the rectangle is filled row by row instead of a
                        // float blend per pixel.
                        let rgba = [color[0], color[1], color[2], 255];
                        for y in bounds.y0..bounds.y1 {
                            let start = ((y * self.width + bounds.x0) * 4) as usize;
                            let end = ((y * self.width + bounds.x1) * 4) as usize;
                            for pixel in pixels[start..end].as_chunks_mut::<4>().0 {
                                pixel.copy_from_slice(&rgba);
                            }
                        }
                    } else if layer.transform.rotation == 0.0 {
                        for y in bounds.y0..bounds.y1 {
                            for x in bounds.x0..bounds.x1 {
                                let offset = ((y * self.width + x) * 4) as usize;
                                blend_pixel(&mut pixels[offset..offset + 4], color, alpha);
                            }
                        }
                    } else {
                        paint_rotated_tile(self.width, pixels, layer, bounds, color, alpha);
                    }
                }
            }
        }
    }
}

/// Whether every pixel of `frame` is fully opaque.
///
/// The direct scale writes the capture's own alpha, while the per-pixel walk
/// blends it over the canvas background. A transparent pixel would therefore
/// look different on air than in the preview, so only an opaque capture takes
/// the shortcut.
fn is_opaque(frame: &SnapshotFrame) -> bool {
    frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel| pixel[3] == 255)
}

/// Fill a canvas with the background every composition starts from.
fn fill_canvas_background(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.copy_from_slice(&[18, 22, 29, 255]);
    }
}

/// Scale one capture frame onto a canvas of `canvas_width` x `canvas_height`.
///
/// Bilinear interpolation separates into a horizontal and a vertical pass, so
/// the canvas costs two filtered rows per output row instead of a four-texel
/// sample per pixel. The sampling positions come from [`texel_sample`], the same
/// rule the general rasterizer uses; the horizontal pass rounds its filtered row
/// to 8 bits, so a scaled picture may differ from the per-pixel path by a
/// rounding level. A capture that already matches the canvas is copied row for
/// row.
///
/// Shared with the live compositor's direct scale of a lone full-frame capture,
/// so the shortcut and the bottom-layer fast path cannot disagree.
pub(crate) fn scale_frame_into(
    capture: &SnapshotFrame,
    canvas_width: u32,
    canvas_height: u32,
    out: &mut [u8],
) {
    let row_bytes = canvas_width as usize * 4;
    if capture.width == canvas_width && capture.height == canvas_height {
        out.copy_from_slice(&capture.rgba);
        return;
    }
    let scale_x = canvas_width as f32 / capture.width as f32;
    let scale_y = canvas_height as f32 / capture.height as f32;
    // Fixed-point weights (8 fractional bits): a byte-scaled multiply, an add
    // and a shift per channel, which the compiler vectorizes. `texel_sample`
    // decides which two texels and how much of the second one.
    let columns: Vec<Column> = (0..canvas_width)
        .map(|x| {
            let sample = texel_sample(capture.width, (x as f32 + 0.5) / scale_x - 0.5);
            Column {
                left: sample.first * 4,
                right: sample.second * 4,
                right_weight: fixed_weight(sample.weight),
            }
        })
        .collect();
    // The two horizontally filtered capture rows the current output row lies
    // between. Neighbouring output rows share one, so each capture row is
    // filtered once or twice, never once per output pixel row.
    let mut upper = vec![0u8; row_bytes];
    let mut lower = vec![0u8; row_bytes];
    let mut upper_index = usize::MAX;
    let mut lower_index = usize::MAX;
    for y in 0..canvas_height {
        let row = texel_sample(capture.height, (y as f32 + 0.5) / scale_y - 0.5);
        if upper_index != row.first && lower_index == row.first {
            std::mem::swap(&mut upper, &mut lower);
            std::mem::swap(&mut upper_index, &mut lower_index);
        }
        if upper_index != row.first {
            filter_capture_row(capture, &columns, row.first, &mut upper);
            upper_index = row.first;
        }
        if lower_index != row.second {
            filter_capture_row(capture, &columns, row.second, &mut lower);
            lower_index = row.second;
        }
        let start = y as usize * row_bytes;
        let destination = &mut out[start..start + row_bytes];
        let weight = fixed_weight(row.weight);
        for ((pixel, above), below) in destination
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(upper.as_chunks::<4>().0)
            .zip(lower.as_chunks::<4>().0)
        {
            for channel in 0..4 {
                pixel[channel] = mix(above[channel], below[channel], weight);
            }
        }
    }
}

/// One canvas column of the direct scale: the two capture bytes on that axis
/// and the fixed-point weight of the second one.
struct Column {
    left: usize,
    right: usize,
    right_weight: u32,
}

/// An interpolation weight with 8 fractional bits, rounded to the nearest step.
fn fixed_weight(weight: f32) -> u32 {
    ((weight.clamp(0.0, 1.0) * 256.0).round() as u32).min(256)
}

/// Blend two channel values at a fixed-point weight of `second`.
fn mix(first: u8, second: u8, second_weight: u32) -> u8 {
    let sum = first as u32 * (256 - second_weight) + second as u32 * second_weight + 128;
    (sum >> 8) as u8
}

/// Filter one capture row horizontally onto the canvas width.
fn filter_capture_row(
    capture: &SnapshotFrame,
    columns: &[Column],
    source_row: usize,
    out: &mut [u8],
) {
    let row_bytes = capture.width as usize * 4;
    let row_start = source_row * row_bytes;
    let row = &capture.rgba[row_start..row_start + row_bytes];
    for (pixel, column) in out.as_chunks_mut::<4>().0.iter_mut().zip(columns) {
        let left = &row[column.left..column.left + 4];
        let right = &row[column.right..column.right + 4];
        if column.right_weight == 0 {
            pixel.copy_from_slice(left);
            continue;
        }
        for channel in 0..4 {
            pixel[channel] = mix(left[channel], right[channel], column.right_weight);
        }
    }
}

/// Clamp a source frame to the layer crop so the compositor only samples the
/// visible region. `crop` dimensions reference source pixels.
fn clamp_frame_to_crop(frame: &mut SnapshotFrame, crop: Crop) {
    // No crop is the live case (a capture layer filling its rect): copying the
    // whole frame to the same pixels would only cost a full-frame copy per
    // layer per composed frame.
    if crop == Crop::default() {
        return;
    }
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

/// Rasterize a cropped source frame into the bounding box of the layer's
/// rotated rect, honoring scale, rotation, and opacity.
///
/// Sampling is bilinear with the mapping a `LINEAR` texture uses - the filter of
/// the Live picture's textures - so a scaled layer is filtered the same way on
/// air and in the file.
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
    // row-wise path: the source sampling is computed once per column instead of
    // trigonometry per pixel. It filters like the general path, just without
    // the rotation terms.
    if t.rotation == 0.0 {
        if is_one_to_one(t, frame) {
            rasterize_one_to_one(canvas_width, pixels, layer, frame, (x0, y0, x1, y1));
        } else {
            rasterize_axis_aligned(canvas_width, pixels, layer, frame, (x0, y0, x1, y1));
        }
        return;
    }
    let center_x = t.x + t.width / 2.0;
    let center_y = t.y + t.height / 2.0;
    let rotation_rad = t.rotation.to_radians();
    let (sin, cos) = rotation_rad.sin_cos();
    let scale_x = t.width.max(0.0001) / frame.width as f32;
    let scale_y = t.height.max(0.0001) / frame.height as f32;
    // Texel-space centre of the frame, where texel `i` covers `[i, i + 1)`.
    let frame_center_x = (frame.width as f32 - 1.0) / 2.0;
    let frame_center_y = (frame.height as f32 - 1.0) / 2.0;

    for y in y0..y1 {
        for x in x0..x1 {
            let d_x = x as f32 + 0.5 - center_x;
            let d_y = y as f32 + 0.5 - center_y;
            // Inverse rotation into the source's (unrotated) space.
            let s_x = d_x * cos + d_y * sin;
            let s_y = -d_x * sin + d_y * cos;
            let index_x = s_x / scale_x + frame_center_x;
            let index_y = s_y / scale_y + frame_center_y;
            // The bounding box of a rotated layer reaches past the source at its
            // corners; those stay background instead of smearing the edge texels
            // into the program.
            if !texel_inside(frame.width, index_x) || !texel_inside(frame.height, index_y) {
                continue;
            }
            let column = texel_sample(frame.width, index_x);
            let row = texel_sample(frame.height, index_y);
            let (premultiplied, sampled_alpha) = sample_bilinear(frame, &column, &row);
            blend_premultiplied(
                &mut pixels[(y as usize * canvas_width as usize + x as usize) * 4..][..4],
                premultiplied.map(|value| value * alpha),
                sampled_alpha * alpha,
            );
        }
    }
}

/// Paint a layer's fallback tile inside its rotated rectangle.
///
/// [`layer_bounds`] is the bounding box of the rotated rect, so filling the box
/// would colour the corners the rotation leaves empty; the inverse rotation
/// keeps the tile inside the same quad the preview draws for a rotated layer.
fn paint_rotated_tile(
    canvas_width: u32,
    pixels: &mut [u8],
    layer: &SnapshotLayer,
    bounds: LayerBounds,
    color: [u8; 3],
    alpha: f32,
) {
    let t = &layer.transform;
    let center_x = t.x + t.width / 2.0;
    let center_y = t.y + t.height / 2.0;
    let (sin, cos) = t.rotation.to_radians().sin_cos();
    let half_width = t.width / 2.0;
    let half_height = t.height / 2.0;
    for y in bounds.y0..bounds.y1 {
        for x in bounds.x0..bounds.x1 {
            let d_x = x as f32 - center_x;
            let d_y = y as f32 - center_y;
            // Inverse rotation into the tile's own (unrotated) space.
            let local_x = d_x * cos + d_y * sin;
            let local_y = -d_x * sin + d_y * cos;
            if local_x.abs() > half_width || local_y.abs() > half_height {
                continue;
            }
            let offset = ((y * canvas_width + x) * 4) as usize;
            blend_pixel(&mut pixels[offset..offset + 4], color, alpha);
        }
    }
}

/// Rasterize an unrotated layer, row by row.
///
/// Kept separate from [`rasterize_frame`] because this is the live path: a
/// 1080p composition calls it once per frame, so the source sampling is computed
/// once per column and a pixel that maps onto a single texel is copied instead
/// of blended.
///
/// Sampling is bilinear, like the `LINEAR` texture the Live picture uploads, so
/// a scaled layer looks the same in the picture and in the file.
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
    // Only pixels whose centre the rect covers are painted, which is how the
    // preview rasterizes the same rect: a layer on a fractional coordinate must
    // not gain a clamped edge column in the file that the picture leaves empty.
    let columns: Vec<(u32, AxisSample)> = (x0..x1)
        .filter(|&x| centre_covered(x, t.x, t.width))
        .map(|x| {
            (
                x,
                texel_sample(frame.width, (x as f32 + 0.5 - t.x) / scale_x - 0.5),
            )
        })
        .collect();
    for y in y0..y1 {
        if !centre_covered(y, t.y, t.height) {
            continue;
        }
        let row = texel_sample(frame.height, (y as f32 + 0.5 - t.y) / scale_y - 0.5);
        let dst_row = y as usize * canvas_width as usize;
        for (x, column) in &columns {
            let dst = (dst_row + *x as usize) * 4;
            // A pixel whose sample lands exactly on a texel - an exact 1:1
            // layer, or a frame edge - is copied rather than blended, which
            // keeps the full-canvas capture path a row copy. The weights, not
            // the texel indices, decide that: on an integer sample point the
            // blend would read `first` and `first + 1` with weight zero.
            if column.weight == 0.0 && row.weight == 0.0 {
                let source_pixel = sample_texel(frame, column.first, row.first);
                if alpha >= 1.0 && source_pixel[3] == 255 {
                    pixels[dst..dst + 4].copy_from_slice(&source_pixel);
                } else {
                    let source_alpha = source_pixel[3] as f32 / 255.0 * alpha;
                    blend_rgba(&mut pixels[dst..dst + 4], &source_pixel, source_alpha);
                }
                continue;
            }
            let (premultiplied, sampled_alpha) = sample_bilinear(frame, column, &row);
            // Four fully transparent texels are a no-op over any destination,
            // and most of a browser overlay is transparent. Skipping here
            // avoids the per-pixel blend, not just its result.
            if sampled_alpha <= 0.0 {
                continue;
            }
            blend_premultiplied(
                &mut pixels[dst..dst + 4],
                premultiplied.map(|value| value * alpha),
                sampled_alpha * alpha,
            );
        }
    }
}

/// Whether an unrotated layer covers exactly one texel per canvas pixel at a
/// whole-pixel position.
///
/// For such a layer the sampler would return the texel under every pixel, so
/// the blend can read it directly. A source that is drawn at its own size - a
/// webcam, or an overlay rendered at canvas size - sits like this.
fn is_one_to_one(t: &Transform, frame: &SnapshotFrame) -> bool {
    t.rotation == 0.0
        && t.x.fract() == 0.0
        && t.y.fract() == 0.0
        && t.width == frame.width as f32
        && t.height == frame.height as f32
}

/// Paint an unrotated layer that sits 1:1 and on whole pixels of the canvas.
///
/// One texel per canvas pixel, so the source is read directly and the column
/// samples of the general walk (a `Vec` per layer) are not built at all. The
/// blend itself stays [`blend_rgba`], so the result is byte-identical to the
/// sampler. A fully transparent texel skips the blend: most of a browser
/// overlay is transparent, and that skip is where the time goes.
fn rasterize_one_to_one(
    canvas_width: u32,
    pixels: &mut [u8],
    layer: &SnapshotLayer,
    frame: &SnapshotFrame,
    bounds: (u32, u32, u32, u32),
) {
    let (x0, y0, x1, y1) = bounds;
    let t = &layer.transform;
    let alpha = t.opacity.clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return;
    }
    let left = t.x as u32;
    let top = t.y as u32;
    let row_bytes = frame.width as usize * 4;
    for y in y0..y1 {
        if !centre_covered(y, t.y, t.height) {
            continue;
        }
        let row_start = (y - top) as usize * row_bytes;
        let Some(source_row) = frame.rgba.get(row_start..row_start + row_bytes) else {
            continue;
        };
        let canvas_row = y as usize * canvas_width as usize;
        for x in x0..x1 {
            if !centre_covered(x, t.x, t.width) {
                continue;
            }
            let column = (x - left) as usize * 4;
            let Ok(source) = <&[u8; 4]>::try_from(&source_row[column..column + 4]) else {
                continue;
            };
            let source_alpha = source[3] as f32 / 255.0 * alpha;
            // A transparent texel leaves the destination untouched, so the
            // blend is not even entered.
            if source_alpha <= 0.0 {
                continue;
            }
            let offset = (canvas_row + x as usize) * 4;
            let destination = &mut pixels[offset..offset + 4];
            if source_alpha >= 1.0 {
                destination.copy_from_slice(source);
                continue;
            }
            blend_rgba(destination, source, source_alpha);
        }
    }
}

/// Whether a canvas pixel's centre lies on a layer spanning `start ..
/// start + extent` along one axis.
///
/// The preview rasterizes the layer rect with the same rule (a fragment is
/// covered when its centre is inside), so the file paints the same pixels.
fn centre_covered(pixel: u32, start: f32, extent: f32) -> bool {
    let centre = pixel as f32 + 0.5;
    centre >= start && centre < start + extent
}

/// The two texels a canvas axis position sits between and the weight of the
/// second.
///
/// Indices are clamped to the frame, which is the clamp-to-edge behaviour a
/// `LINEAR` texture shows at its border.
pub(crate) struct AxisSample {
    pub(crate) first: usize,
    pub(crate) second: usize,
    pub(crate) weight: f32,
}

/// Map a texel-space coordinate onto the two texels it is blended from.
///
/// Shared with the live compositor's direct scale of a full-frame capture, so a
/// shortcut cannot sample at a different position than the rasterizer.
pub(crate) fn texel_sample(frame_size: u32, index: f32) -> AxisSample {
    let last = frame_size.saturating_sub(1) as f32;
    let first = index.floor();
    AxisSample {
        first: first.clamp(0.0, last) as usize,
        second: (first + 1.0).clamp(0.0, last) as usize,
        weight: index - first,
    }
}

/// Whether a texel-space coordinate is covered by the frame, counting the half
/// texel on each side.
fn texel_inside(frame_size: u32, index: f32) -> bool {
    index >= -0.5 && index <= frame_size as f32 - 0.5
}

fn sample_texel(frame: &SnapshotFrame, x: usize, y: usize) -> [u8; 4] {
    let offset = (y * frame.width as usize + x) * 4;
    frame.rgba[offset..offset + 4]
        .try_into()
        .unwrap_or([0, 0, 0, 0])
}

/// Bilinear source colour of one canvas pixel, premultiplied by its alpha.
///
/// Premultiplied interpolation is what a GPU filter does over egui's
/// premultiplied textures, so a transparent texel cannot bleed a dark halo into
/// its neighbour.
fn sample_bilinear(
    frame: &SnapshotFrame,
    column: &AxisSample,
    row: &AxisSample,
) -> ([f32; 3], f32) {
    let weights = [
        (1.0 - column.weight) * (1.0 - row.weight),
        column.weight * (1.0 - row.weight),
        (1.0 - column.weight) * row.weight,
        column.weight * row.weight,
    ];
    let texels = [
        sample_texel(frame, column.first, row.first),
        sample_texel(frame, column.second, row.first),
        sample_texel(frame, column.first, row.second),
        sample_texel(frame, column.second, row.second),
    ];
    let mut premultiplied = [0.0f32; 3];
    let mut alpha = 0.0f32;
    for (texel, weight) in texels.iter().zip(weights) {
        let texel_alpha = texel[3] as f32 / 255.0;
        alpha += texel_alpha * weight;
        for (channel, value) in premultiplied.iter_mut().enumerate() {
            *value += texel[channel] as f32 * texel_alpha * weight;
        }
    }
    (premultiplied, alpha)
}

/// Composite a premultiplied source pixel over the destination.
fn blend_premultiplied(pixel: &mut [u8], premultiplied: [f32; 3], alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    let dest_alpha = pixel[3] as f32 / 255.0;
    let out_alpha = alpha + dest_alpha * (1.0 - alpha);
    if out_alpha <= 0.0 {
        return;
    }
    for (channel, source) in pixel[..3].iter_mut().zip(premultiplied) {
        let value = source + *channel as f32 * dest_alpha * (1.0 - alpha);
        *channel = (value / out_alpha).round().clamp(0.0, 255.0) as u8;
    }
    pixel[3] = (out_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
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
        // Coral: distinct from every capture and text tile, so an empty chat
        // layer reads as its own source in the editor and in a composed frame.
        SourceKind::Chat => [255, 111, 97],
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
///
/// A straight-alpha blend is the premultiplied one with the source colour
/// scaled by its alpha, so both go through the same compositing code.
fn blend_rgba(pixel: &mut [u8], source: &[u8; 4], source_alpha: f32) {
    let alpha = source_alpha.clamp(0.0, 1.0);
    blend_premultiplied(
        pixel,
        [
            source[0] as f32 * alpha,
            source[1] as f32 * alpha,
            source[2] as f32 * alpha,
        ],
        alpha,
    );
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
    fn a_scaled_layer_samples_bilinearly_between_texels() {
        // 2x1 source into a 4x1 layer: the two middle pixels sit on the seam
        // between the texels, where a `LINEAR` texture blends them. The Live
        // picture filters the same way, so the preview and the encoded frame
        // agree for scaled layers.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 4.0, 1.0)));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
        snapshot.attach_frames(&|_| Some(frame.clone()));
        let pixels = snapshot.render_rgba();
        let at = |x: usize| [pixels[x * 4], pixels[x * 4 + 1], pixels[x * 4 + 2]];
        assert_eq!(at(0), [255, 0, 0]);
        assert_eq!(at(1), [191, 0, 64]);
        assert_eq!(at(2), [64, 0, 191]);
        assert_eq!(at(3), [0, 0, 255]);
    }

    #[test]
    fn a_rotated_scaled_layer_filters_bilinearly_and_skips_the_box_corners() {
        // A 2x1 frame scaled into an 8x2 layer turned 90 degrees: the sampled
        // coordinate runs along the layer's short axis, so the centre straddles
        // the seam between the two texels and blends them. The bounding box of
        // the rotated rect reaches past the source, and its corner stays
        // background instead of smearing an edge texel into the program.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        let mut transform = Transform::new(0.0, 0.0, 8.0, 2.0);
        transform.rotation = 90.0;
        sources.bind_source(id, scene.id, Some(transform));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = SnapshotFrame::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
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
        assert_eq!(
            at(4, 1),
            [96, 0, 159, 255],
            "the rotated path must blend the seam like the unrotated one"
        );
        assert_eq!(
            at(4, 5),
            [18, 22, 29, 255],
            "a bounding-box corner outside the source stays background"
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
        // The two visible source pixels each cover half the 4-pixel rect; the
        // pixels on their seam carry the bilinear blend both filters produce.
        assert_eq!(at(0), [0, 255, 0]);
        assert_eq!(at(1), [0, 191, 64]);
        assert_eq!(at(2), [0, 64, 191]);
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
    fn layer_bounds_of_a_rotated_layer_is_the_rotated_bounding_box() {
        // A 10x10 square at (0,0) turned 45 degrees reaches 5*sqrt(2) - 5 = 2.07
        // pixels outside every side, so its rectangle is that bounding box.
        let mut transform = Transform::new(0.0, 0.0, 10.0, 10.0);
        transform.rotation = 45.0;
        assert_eq!(
            layer_bounds(&transform, 1920, 1080),
            LayerBounds {
                x0: 0,
                y0: 0,
                x1: 13,
                y1: 13,
            }
        );
    }

    #[test]
    fn a_rotated_layer_paints_its_rotated_bounding_box() {
        // 90 degrees turns an 80x40 layer at (100,100) into a 40x80 band from
        // y=80 to y=160. Clipping to the unrotated 100..140 band - what the
        // compositor used to do - cut half of the picture off.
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
        assert_eq!(
            bounds,
            LayerBounds {
                x0: 120,
                y0: 80,
                x1: 160,
                y1: 160,
            },
            "a rotated layer's bounds are its rotated rect"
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
            "the rotated picture must cover its whole rotated rect"
        );
    }

    #[test]
    fn a_rotated_tile_paints_the_rotated_rect_not_its_box() {
        // A layer without live pixels is a tile. At 45 degrees the bounding
        // box's corner is background while the centre carries the tile, which
        // is the quad the preview draws.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Colour".to_string(), SourceKind::Color));
        let mut transform = Transform::new(100.0, 100.0, 80.0, 40.0);
        transform.rotation = 45.0;
        sources.bind_source(id, scene.id, Some(transform));
        let snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let pixels = snapshot.render_rgba();
        let at = |x: u32, y: u32| {
            let offset = ((y * snapshot.width + x) * 4) as usize;
            [pixels[offset], pixels[offset + 1], pixels[offset + 2]]
        };
        let bounds = layer_bounds(
            &snapshot.layers[0].transform,
            snapshot.width,
            snapshot.height,
        );
        assert_eq!(
            at(bounds.x0, bounds.y0),
            [18, 22, 29],
            "the bounding box corner stays empty"
        );
        assert_eq!(at(140, 120), [230, 126, 34], "the centre carries the tile");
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

    /// A capture with a distinct colour in each quadrant, so a scaled picture
    /// shows which corner of the source landed where.
    fn quadrant_frame(width: u32, height: u32) -> SnapshotFrame {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let colour = match (x < width / 2, y < height / 2) {
                    (true, true) => [255, 0, 0, 255],
                    (false, true) => [0, 255, 0, 255],
                    (true, false) => [0, 0, 255, 255],
                    (false, false) => [255, 255, 255, 255],
                };
                rgba.extend_from_slice(&colour);
            }
        }
        SnapshotFrame::new(width, height, rgba).expect("valid frame")
    }

    #[test]
    fn a_full_canvas_capture_at_the_bottom_matches_the_pixel_walk() {
        // The live path puts the game capture at the bottom of the scene. That
        // layer is the whole picture, so the separable scale paints it and only
        // the layers above it go through the per-pixel rasterizer. The result
        // must still be the picture the pixel walk produces.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let game = sources.add_source(Source::new("Game".to_string(), SourceKind::GameCapture));
        sources.bind_source(game, scene.id, None);
        let cam = sources.add_source(Source::new("Cam".to_string(), SourceKind::Webcam));
        sources.bind_source(cam, scene.id, Some(Transform::new(40.0, 30.0, 160.0, 90.0)));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let capture = quadrant_frame(8, 4);
        let overlay = SnapshotFrame::new(2, 2, [9, 8, 7, 255].repeat(4)).expect("valid frame");
        snapshot.attach_shared_frames(&|id| {
            Some(Arc::new(if id == game {
                capture.clone()
            } else {
                overlay.clone()
            }))
        });
        assert!(
            snapshot.base_full_frame_capture().is_some(),
            "a full-canvas capture at the bottom takes the shortcut"
        );

        let fast = snapshot.render_rgba();
        let mut general = vec![0u8; fast.len()];
        fill_canvas_background(&mut general);
        snapshot.paint_layers(&mut general, 0);

        let mut worst = 0u8;
        for (shortcut, rasterized) in fast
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
            "the bottom-layer shortcut differs by {worst} levels from the pixel walk"
        );
    }

    #[test]
    fn a_capture_that_is_not_the_bottom_layer_keeps_the_pixel_walk() {
        // A colour layer under the capture is part of the picture only through
        // the per-pixel walk, so the shortcut must stay off there.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let free = sources.add_source(Source::new("Free".to_string(), SourceKind::GameCapture));
        sources.bind_source(
            free,
            scene.id,
            Some(Transform::new(10.0, 10.0, 100.0, 100.0)),
        );
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        snapshot.attach_frames(&|_| Some(quadrant_frame(4, 4)));
        assert!(
            snapshot.base_full_frame_capture().is_none(),
            "a placed capture is not the whole canvas"
        );
        let pixels = snapshot.render_rgba();
        assert_eq!(&pixels[..4], &[18, 22, 29, 255], "the background stays");
        let offset = ((20 * snapshot.width + 20) * 4) as usize;
        assert_eq!(&pixels[offset..offset + 4], &[255, 0, 0, 255]);
    }

    #[test]
    fn a_composed_transparent_overlay_survives_the_encoding_round_trip() {
        // The file must show what the preview showed. A transparent overlay
        // pixel has to blend over the canvas background; an earlier fast path
        // wrote its alpha instead, and the file showed a hole the preview never
        // had. Regions are compared as means, because the encoder is lossy.
        use gstreamer as gst;
        use gstreamer_app as gst_app;
        use gstreamer_app::prelude::*;
        if gst::init().is_err()
            || gst::ElementFactory::find("x264enc").is_none()
            || gst::ElementFactory::find("decodebin").is_none()
        {
            return;
        }
        let (width, height) = (320u32, 180u32);
        // A teal block in the middle of an otherwise transparent overlay: the
        // corners must show the background tile through it.
        let mut overlay = vec![0u8; (width * height * 4) as usize];
        for y in 60..120u32 {
            for x in 100..220u32 {
                let offset = ((y * width + x) * 4) as usize;
                overlay[offset..offset + 4].copy_from_slice(&[20, 160, 160, 255]);
            }
        }
        let snapshot = SceneSnapshot {
            scene_name: "Live".to_string(),
            collection: "Gaming".to_string(),
            profile: "Default".to_string(),
            width,
            height,
            layers: vec![
                SnapshotLayer {
                    source_id: Uuid::nil(),
                    name: "Backdrop".to_string(),
                    kind: SourceKind::Color,
                    transform: Transform::new(0.0, 0.0, width as f32, height as f32),
                    crop: Crop::default(),
                    z_order: 0,
                    frame: None,
                },
                SnapshotLayer {
                    source_id: Uuid::from_u128(1),
                    name: "Overlay".to_string(),
                    kind: SourceKind::Browser,
                    transform: Transform::new(0.0, 0.0, width as f32, height as f32),
                    crop: Crop::default(),
                    z_order: 1,
                    frame: SnapshotFrame::new(width, height, overlay).map(Arc::new),
                },
            ],
        };
        let composed = snapshot.render_rgba();

        let path =
            std::env::temp_dir().join(format!("rivulet-round-trip-{}.mp4", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut engine = crate::RivuletEngine::default();
        engine.set_video_encoder(crate::VideoEncoder::Software);
        engine.set_auto_remux(false);
        engine.start_local_recording(path.clone());
        for _ in 0..10 {
            engine.process_raw_frame(&composed, width, height);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        engine.stop_recording();

        let pipeline = gst::parse::launch(&format!(
            "filesrc location=\"{}\" ! decodebin ! videoconvert ! \
             video/x-raw,format=RGBA ! appsink name=sink sync=false",
            path.to_string_lossy().replace('\\', "/")
        ))
        .expect("decode pipeline builds");
        pipeline.set_state(gst::State::Playing).expect("plays");
        let bin = pipeline
            .clone()
            .downcast::<gst::Bin>()
            .expect("a parsed pipeline is a bin");
        let sink = bin
            .by_name("sink")
            .expect("the pipeline has the appsink")
            .downcast::<gst_app::AppSink>()
            .expect("appsink");
        let sample = sink
            .try_pull_sample(gst::ClockTime::from_seconds(10))
            .expect("the file holds a decodable frame");
        let info = gstreamer_video::VideoInfo::from_caps(
            sample.caps().expect("the sample names its format"),
        )
        .expect("the decoded frame has video info");
        let buffer = sample.buffer().expect("buffer");
        let readable = buffer.map_readable().expect("readable frame");
        let file_pixels = readable.as_slice();
        let stride = info.stride()[0] as usize;
        assert_eq!(info.width(), width, "the file keeps the canvas width");
        assert_eq!(info.height(), height, "the file keeps the canvas height");

        let mean = |pixels: &[u8], stride: usize, x0: usize, x1: usize, y0: usize, y1: usize| {
            let mut sum = [0u64; 3];
            let mut count = 0u64;
            for y in y0..y1 {
                for x in x0..x1 {
                    let offset = y * stride + x * 4;
                    for channel in 0..3 {
                        sum[channel] += u64::from(pixels[offset + channel]);
                    }
                    count += 1;
                }
            }
            sum.map(|value| value as f64 / count as f64)
        };
        let composed_stride = width as usize * 4;
        let regions = [
            ("the transparent corner", 10usize, 60usize, 10usize, 40usize),
            ("the opaque block", 140usize, 180usize, 80usize, 100usize),
        ];
        for (label, x0, x1, y0, y1) in regions {
            let shown = mean(&composed, composed_stride, x0, x1, y0, y1);
            let taken = mean(file_pixels, stride, x0, x1, y0, y1);
            for channel in 0..3 {
                assert!(
                    (shown[channel] - taken[channel]).abs() <= 16.0,
                    "{label} differs in channel {channel}: preview {shown:?}, file {taken:?}"
                );
            }
        }
        let _ = pipeline.set_state(gst::State::Null);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_one_to_one_overlay_blends_like_the_pixel_walk() {
        // A source drawn at its own size takes the fixed-point path. It must
        // not differ from the sampler the general case uses.
        let (width, height) = (8u32, 6u32);
        let mut rgba = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let alpha = ((x * 37 + y * 11) % 256) as u8;
                rgba.extend_from_slice(&[(x * 31) as u8, (y * 41) as u8, 200, alpha]);
            }
        }
        let frame = SnapshotFrame::new(width, height, rgba).expect("frame");
        let layer = SnapshotLayer {
            source_id: Uuid::nil(),
            name: "Overlay".to_string(),
            kind: SourceKind::Browser,
            transform: Transform::new(0.0, 0.0, width as f32, height as f32),
            crop: Crop::default(),
            z_order: 1,
            frame: None,
        };
        assert!(is_one_to_one(&layer.transform, &frame));
        let bounds = layer_bounds(&layer.transform, width, height);
        let area = (bounds.x0, bounds.y0, bounds.x1, bounds.y1);

        let mut walked = vec![0u8; (width * height * 4) as usize];
        fill_canvas_background(&mut walked);
        rasterize_axis_aligned(width, &mut walked, &layer, &frame, area);

        let mut fast = vec![0u8; (width * height * 4) as usize];
        fill_canvas_background(&mut fast);
        rasterize_one_to_one(width, &mut fast, &layer, &frame, area);

        for (index, (walked, fast)) in walked.iter().zip(&fast).enumerate() {
            assert_eq!(
                walked, fast,
                "channel {index} of the 1:1 path must match the walk exactly"
            );
        }
    }

    #[test]
    fn a_capture_with_a_transparent_pixel_keeps_the_pixel_walk() {
        // A capture that is not fully opaque must blend over the canvas
        // background like any other layer. The direct scale writes the
        // capture's own alpha instead, so it may not take this capture.
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let id = sources.add_source(Source::new("Game".to_string(), SourceKind::GameCapture));
        sources.bind_source(id, scene.id, Some(Transform::new(0.0, 0.0, 4.0, 4.0)));
        let mut snapshot =
            SceneSnapshot::from_scene(&scene, &sources, "Default", "Default").with_size(4, 4);
        let mut rgba = quadrant_frame(4, 4).rgba;
        rgba[3] = 0;
        let capture = SnapshotFrame::new(4, 4, rgba).expect("valid frame");
        snapshot.attach_frames(&|_| Some(capture.clone()));

        assert!(
            snapshot.base_full_frame_capture().is_none(),
            "a transparent capture keeps the per-pixel walk"
        );
        let walked = snapshot.render_rgba();
        assert_eq!(
            &walked[..4],
            &[18, 22, 29, 255],
            "the canvas background shows through the transparent pixel"
        );

        // What the shortcut would have written instead: the transparent pixel
        // replaces the background.
        let mut scaled = vec![0u8; 4 * 4 * 4];
        scale_frame_into(&capture, 4, 4, &mut scaled);
        assert_eq!(&scaled[..4], &[255, 0, 0, 0]);
    }

    #[test]
    fn one_shared_frame_reaches_every_capture_layer_without_a_copy() {
        let scene = Scene::new("Live".to_string());
        let mut sources = SourceManager::new();
        let first = sources.add_source(Source::new("A".to_string(), SourceKind::GameCapture));
        let second = sources.add_source(Source::new("B".to_string(), SourceKind::Webcam));
        sources.bind_source(first, scene.id, None);
        sources.bind_source(second, scene.id, Some(Transform::new(0.0, 0.0, 10.0, 10.0)));
        let mut snapshot = SceneSnapshot::from_scene(&scene, &sources, "Default", "Default");
        let frame = Arc::new(quadrant_frame(2, 2));
        let shared = Arc::clone(&frame);
        snapshot.attach_shared_frames(&|_| Some(Arc::clone(&shared)));
        let attached: Vec<_> = snapshot
            .layers
            .iter()
            .filter_map(|layer| layer.frame.clone())
            .collect();
        assert_eq!(attached.len(), 2, "both layers carry pixels");
        assert!(
            attached.iter().all(|layer| Arc::ptr_eq(layer, &frame)),
            "the layers must share one frame, not a copy each"
        );
    }
}
