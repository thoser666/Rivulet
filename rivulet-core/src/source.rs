//! Sources, scene bindings, and the scene-item clipboard (copy/paste/duplicate).
//!
//! The clipboard powers the M7 scene-item copy/paste API (OBS 32.2 frontend
//! parity, spec § W6): a copied *scene item* is the source definition plus its
//! per-scene binding (transform, crop, visibility, lock, z-order), so pasting
//! reproduces the full item — not just the source. Paste duplicates the source
//! (new identity, `<name> copy`) and re-binds it with every property
//! preserved, in the same scene or a different one. Ids are regenerated
//! **deterministically** when the manager runs in deterministic-id mode, so
//! pasting the same clipboard content twice yields identical scene state
//! (scriptable, test-pinned).

use crate::audio_source::AudioSource;
use crate::browser_source::BrowserSource;
use crate::media_source::MediaSource;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Generates deterministic RGBA video frames at a fixed cadence.
///
/// The engine's appsrc consumes raw RGBA (`gst_video::VideoFormat::Rgba`, see
/// `initialize_and_start_pipeline`), so a synthetic source needs exactly this
/// layout. Frame *content* is a simple time-varying gradient so encoded frames
/// actually differ between frames — an all-zero picture makes some encoders
/// emit degenerate slices.
///
/// This lives in core rather than in the CLI so the deterministic tests
/// (M7 W2b, issue #188) can generate frames from the same code the recording
/// path uses; `rivulet-cli` re-exports it, keeping its public surface intact.
pub struct TestVideoSource {
    width: u32,
    height: u32,
    fps: u32,
    frame_index: u64,
}

impl TestVideoSource {
    /// A source producing `width * height` RGBA frames at `fps`.
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        Self {
            width,
            height,
            fps,
            frame_index: 0,
        }
    }

    /// The frame cadence this source was configured with.
    pub fn fps(&self) -> u32 {
        self.fps
    }

    /// Produce the next RGBA frame (width * height * 4 bytes).
    pub fn next_frame(&mut self) -> Vec<u8> {
        let w = self.width as usize;
        let h = self.height as usize;
        let mut data = vec![0u8; w * h * 4];
        // Cheap deterministic animation: a slowly moving vertical band plus
        // a static horizontal gradient. Distinct per-frame content proves
        // the encoder received real picture data.
        let band = (self.frame_index % self.width.max(1) as u64) as usize;
        for y in 0..h {
            let row = &mut data[y * w * 4..(y + 1) * w * 4];
            for x in 0..w {
                let px = &mut row[x * 4..x * 4 + 4];
                px[0] = (x * 255 / w.max(1)) as u8; // R: horizontal ramp
                px[1] = if x >= band.saturating_sub(8) && x <= band + 8 {
                    255
                } else {
                    40
                }; // G: moving band
                px[2] = (y * 255 / h.max(1)) as u8; // B: vertical ramp
                px[3] = 255; // A
            }
        }
        self.frame_index += 1;
        data
    }

    /// Frame `index` as a [`crate::test_helpers::GoldenFrame`], without
    /// disturbing this source's position in the sequence.
    ///
    /// Golden-frame tests need an addressed frame ("frame 12 must look like
    /// this"); rendering from a scratch source keeps the reference independent
    /// of how many frames the test has already consumed.
    pub fn frame_at(
        index: u64,
        width: u32,
        height: u32,
        fps: u32,
    ) -> crate::test_helpers::GoldenFrame {
        let mut scratch = TestVideoSource::new(width, height, fps);
        for _ in 0..index {
            scratch.next_frame();
        }
        let rgba = scratch.next_frame();
        crate::test_helpers::GoldenFrame::new(width, height, rgba)
    }
}

/// Chroma-key settings for removing a target color from a video source.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChromaKey {
    /// Whether the key is applied at all; a disabled key contributes no pipeline fragment.
    pub enabled: bool,
    /// RGB key colour that is removed from the picture.
    pub color: [u8; 3],
    /// How close a pixel must be to `color` to be keyed out, `0.0..=1.0`.
    pub similarity: f32,
    /// Width of the transition between keyed and kept pixels, `0.0..=1.0`.
    pub smoothness: f32,
    /// How strongly colour spill on kept pixels is desaturated, `0.0..=1.0`.
    pub spill_reduction: f32,
}

impl Default for ChromaKey {
    fn default() -> Self {
        Self {
            enabled: false,
            color: [0, 255, 0],
            similarity: 0.4,
            smoothness: 0.1,
            spill_reduction: 0.0,
        }
    }
}

impl ChromaKey {
    /// How the key is inserted into a pipeline, or an empty string while the key is disabled.
    /// The three thresholds are clamped to `0.0..=1.0`, so an out-of-range value from a config file cannot produce a property GStreamer rejects.
    pub fn pipeline_fragment(self) -> String {
        if !self.enabled {
            return String::new();
        }
        format!(
            " ! chroma-key color=0x{:02X}{:02X}{:02X} similarity={:.3} smoothness={:.3} spill-reduction={:.3} ",
            self.color[0], self.color[1], self.color[2], self.similarity.clamp(0.0, 1.0), self.smoothness.clamp(0.0, 1.0), self.spill_reduction.clamp(0.0, 1.0)
        )
    }
}

/// The kind of source (determines what data it carries and how it renders).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceKind {
    /// A still image loaded from disk ([`crate::image_source::ImageSource`]).
    Image,
    /// A text overlay with its own font and scroll settings ([`crate::text_source::TextSource`]).
    Text,
    /// The chat dock's newest messages, rendered into a frame
    /// ([`crate::chat_overlay`]).
    Chat,
    /// A camera captured through the webcam backend ([`crate::webcam_source::WebcamSource`]).
    Webcam,
    /// A browser surface rendered into frames ([`crate::browser_source::BrowserSource`]).
    Browser,
    /// A video or audio file played by the media source ([`crate::media_source::MediaSource`]).
    Media,
    /// A flat solid colour ([`crate::color_source::ColorSource`]).
    Color,
    /// A game window captured in-process through the graphics hook.
    GameCapture,
    /// A monitor or window captured by the operating system's compositor.
    ScreenCapture,
    /// An audio input or bus; it carries no picture.
    Audio,
    /// A source imported from OBS whose type has no Rivulet counterpart
    /// (issue [#461](https://github.com/thoser666/Rivulet/issues/461)).
    ///
    /// The variant carries the original OBS source type id so the scene keeps
    /// the source's place, transform, crop and visibility, and the user can see
    /// what was there. It has no capture backend: the renderer paints the same
    /// layout tile as any other kind without live pixels.
    Placeholder {
        /// Original OBS source type (`obs_nvidia_denoiser`, ...).
        obs_id: String,
    },
}

impl SourceKind {
    /// Human-readable label for UI display.
    pub fn label(&self) -> &'static str {
        match self {
            SourceKind::Image => "Image",
            SourceKind::Text => "Text",
            SourceKind::Chat => "Chat",
            SourceKind::Webcam => "Webcam",
            SourceKind::Browser => "Browser",
            SourceKind::Media => "Media",
            SourceKind::Color => "Color",
            SourceKind::GameCapture => "Game Capture",
            SourceKind::ScreenCapture => "Screen Capture",
            SourceKind::Audio => "Audio",
            SourceKind::Placeholder { .. } => "Placeholder",
        }
    }

    /// A placeholder kind that keeps the original OBS source type.
    pub fn placeholder(obs_id: impl Into<String>) -> Self {
        Self::Placeholder {
            obs_id: obs_id.into(),
        }
    }

    /// The original OBS source type of a [`SourceKind::Placeholder`], or
    /// `None` for every other kind.
    pub fn obs_id(&self) -> Option<&str> {
        match self {
            Self::Placeholder { obs_id } => Some(obs_id),
            _ => None,
        }
    }

    /// UI label for the kind: the plain label, plus the OBS type for a
    /// placeholder so the user can see which plugin source it stands for.
    pub fn display_label(&self) -> String {
        match self {
            Self::Placeholder { obs_id } => format!("{} ({obs_id})", self.label()),
            _ => self.label().to_string(),
        }
    }

    /// Whether this source delivers live input that cannot repeat run to run.
    ///
    /// Live sources are outside the reproducible-run contract (M7 W2a, issue
    /// #187; spec § Nondeterminism inventory): a window capture, camera or
    /// microphone samples whatever the machine does at that moment, so two
    /// runs with identical settings still differ. The file-backed and
    /// synthetic kinds are reproducible given the same input.
    pub fn is_live(&self) -> bool {
        matches!(
            self,
            SourceKind::Webcam
                | SourceKind::GameCapture
                | SourceKind::ScreenCapture
                | SourceKind::Chat
                | SourceKind::Audio
        )
    }
}

/// 2-D transform applied to a source within a scene.
///
/// Coordinates are in scene-local pixels.  The origin is the top-left
/// corner of the scene canvas.  `opacity` ranges from 0.0 (fully
/// transparent) to 1.0 (fully opaque).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Horizontal offset of the item's top-left corner, in scene pixels.
    pub x: f32,
    /// Vertical offset of the item's top-left corner, in scene pixels.
    pub y: f32,
    /// Rendered width in scene pixels, before rotation.
    pub width: f32,
    /// Rendered height in scene pixels, before rotation.
    pub height: f32,
    /// Clockwise rotation in degrees; [`Transform::normalize_rotation`] reduces it to `0.0..360.0`.
    pub rotation: f32, // degrees, clockwise
    /// Blend factor, `0.0` fully transparent to `1.0` fully opaque; clamped by [`Transform::clamp_opacity`].
    pub opacity: f32, // 0.0 – 1.0
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
            rotation: 0.0,
            opacity: 1.0,
        }
    }
}

impl Transform {
    /// A transform at `(x, y)` sized `width` x `height`, unrotated and fully opaque.
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            rotation: 0.0,
            opacity: 1.0,
        }
    }

    /// Returns true if the transform is the default (full-frame, no rotation).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Clamps opacity to the valid range [0.0, 1.0].
    pub fn clamp_opacity(&mut self) {
        self.opacity = self.opacity.clamp(0.0, 1.0);
    }

    /// Normalizes rotation to [0.0, 360.0).
    pub fn normalize_rotation(&mut self) {
        self.rotation = self.rotation.rem_euclid(360.0);
    }
}

/// A source in the application — identified by a UUID, carrying a kind,
/// a default name, and per-source metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// Stable identity: scene bindings and the clipboard refer to sources by this id.
    pub id: Uuid,
    /// Display name; the manager does not enforce uniqueness.
    pub name: String,
    /// Which renderer draws the source and which payload it carries.
    pub kind: SourceKind,
    /// Default transform (used when the source is added to a scene
    /// without an explicit override).
    pub transform: Transform,
    /// Default visibility, used where a scene binding has no override.
    pub visible: bool,
    /// Default lock flag; the UI must not move or transform a locked source.
    pub locked: bool,
    /// Z-order for rendering within a scene (higher = on top).
    pub z_order: i32,
    /// Optional chroma-key filter applied by the renderer.
    #[serde(default)]
    pub chroma_key: ChromaKey,
    /// Preferred capture device id (monitor/window/camera) the scene renderer
    /// should source this from. Empty means "use the default / let the user
    /// choose later". Set via the scene device picker.
    #[serde(default)]
    pub device_id: String,
    /// Settings of a [`SourceKind::Browser`] source: its own URL, viewport,
    /// zoom and CSS. `None` on every other kind and on browser sources created
    /// before settings were per source; those inherit the app's browser
    /// template until their first tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<BrowserSource>,
    /// Audio payload of a [`SourceKind::Audio`] source: device, volume, mute
    /// and filter chain. `None` on every other kind and on audio sources
    /// created before per-source payloads existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioSource>,
    /// Media payload of a [`SourceKind::Media`] source: file, playback mode,
    /// volume and mute. `None` on every other kind and on media sources
    /// created before per-source payloads existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<MediaSource>,
}

impl Source {
    /// A visible, unlocked source with a fresh random id, the default transform and no chroma key or device.
    pub fn new(name: String, kind: SourceKind) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            kind,
            transform: Transform::default(),
            visible: true,
            locked: false,
            z_order: 0,
            chroma_key: ChromaKey::default(),
            device_id: String::new(),
            browser: None,
            audio: None,
            media: None,
        }
    }

    /// Sets the default transform, used where a scene has no explicit override.
    pub fn with_transform(mut self, transform: Transform) -> Self {
        self.transform = transform;
        self
    }

    /// Sets the source's default z-order (higher renders on top).
    pub fn with_z_order(mut self, z_order: i32) -> Self {
        self.z_order = z_order;
        self
    }

    /// Sets the default visibility applied when the source is bound to a scene.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Sets the default lock flag; locked sources are excluded from interactive edits.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// Sets the device id the renderer should capture from (monitor, window or camera).
    pub fn with_device_id(mut self, device_id: impl Into<String>) -> Self {
        self.device_id = device_id.into();
        self
    }

    /// True for source kinds that capture a concrete OS device (monitor,
    /// window, or camera) and therefore support a device picker.
    pub fn supports_device_picker(kind: &SourceKind) -> bool {
        matches!(
            kind,
            SourceKind::Webcam | SourceKind::GameCapture | SourceKind::ScreenCapture
        )
    }
}

/// Binds a source to a scene with a per-scene transform override.
///
/// Different scenes can position the same source differently.  When
/// `transform_override` is `None`, the source's default transform is
/// used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSource {
    /// The bound source.
    pub source_id: Uuid,
    /// The scene this binding belongs to; a source has at most one binding per scene.
    pub scene_id: Uuid,
    /// Per-scene transform that replaces the source's default (see [`SceneSource::effective_transform`]).
    pub transform_override: Option<Transform>,
    /// Crop applied to the source in this scene only.
    pub crop: Crop,
    /// Whether the item is rendered in this scene.
    pub visible: bool,
    /// Whether the item is locked against interactive edits in this scene.
    pub locked: bool,
    /// Draw order within the scene; lower values render first, back to front.
    pub z_order: i32,
}

/// Per-scene crop rectangle in source pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Crop {
    /// Pixels trimmed from the left edge.
    pub left: u32,
    /// Pixels trimmed from the top edge.
    pub top: u32,
    /// Pixels trimmed from the right edge.
    pub right: u32,
    /// Pixels trimmed from the bottom edge.
    pub bottom: u32,
}

impl Crop {
    /// A crop rectangle trimming `left`, `top`, `right` and `bottom` source pixels.
    pub fn new(left: u32, top: u32, right: u32, bottom: u32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

impl SceneSource {
    /// An unbound-by-default binding: no override, no crop, visible, unlocked, z-order `0`.
    /// [`SourceManager::bind_source`] instead assigns the scene's next free z-order.
    pub fn new(source_id: Uuid, scene_id: Uuid) -> Self {
        Self {
            source_id,
            scene_id,
            transform_override: None,
            crop: Crop::default(),
            visible: true,
            locked: false,
            z_order: 0,
        }
    }

    /// Returns the effective transform: the override if set, otherwise
    /// the fallback (typically the source's default transform).
    pub fn effective_transform<'a>(&'a self, fallback: &'a Transform) -> &'a Transform {
        match &self.transform_override {
            Some(t) => t,
            None => fallback,
        }
    }
}

/// A copied scene item on the clipboard: the source definition plus the
/// binding it was copied from. Paste creates a *new* source from the stored
/// definition and re-binds it with the stored properties — duplicate
/// semantics, never a move.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneItemClipboard {
    /// The source as it was at copy time; paste clones it under a new identity.
    pub source: Source,
    /// The scene binding as it was at copy time (transform override, crop, visibility, lock, z-order).
    pub binding: SceneSource,
}

impl SceneItemClipboard {
    /// Deterministic id in Rivulet's clipboard namespace, derived from the
    /// copied source's identity **and** the target scene. `uuid`'s `v5`
    /// feature is not enabled in the workspace, so this computes SHA-256
    /// directly over a fixed namespace marker and the seeds — a UUIDv5-style
    /// recipe (SHA-256 variant), truncated to 128 bits.
    ///
    /// Deriving from the target scene means pasting the same content into
    /// different scenes yields different identities, and pasting into the
    /// same scene is idempotent (the paste upserts, see
    /// [`SourceManager::paste_scene_item`]).
    fn deterministic_source_id(&self, target_scene: Uuid) -> Uuid {
        let mut hasher = Sha256::new();
        hasher.update([0x9a; 16]); // fixed clipboard-namespace marker
        hasher.update(self.source.id.as_bytes());
        hasher.update(target_scene.as_bytes());
        let digest = hasher.finalize();
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&digest[..16]);
        Uuid::from_bytes(bytes)
    }
}

/// Manages the collection of sources and their scene bindings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceManager {
    sources: Vec<Source>,
    /// Scene → ordered list of scene-sources.
    bindings: Vec<SceneSource>,
    /// When true (deterministic-id mode), paste regenerates ids from the
    /// clipboard content instead of `Uuid::new_v4()` — same clipboard in,
    /// same resulting scene state out. Scripting/tests only; the GUI keeps
    /// randomness so two pastes are two real duplicates.
    #[serde(default, skip)]
    deterministic_ids: bool,
    /// Undo/redo history for copy/paste mutations, following the M2
    /// SceneManager pattern (snapshot before, restore on undo). Scoped to
    /// paste/duplicate so unrelated source edits keep their own undo paths.
    #[serde(default, skip)]
    paste_undo_stack: Vec<SourceCollectionSnapshot>,
    #[serde(default, skip)]
    paste_redo_stack: Vec<SourceCollectionSnapshot>,
    /// Set while a caller records its own compound step around an edit that
    /// spans more than one manager, so this edit adds no second undo entry
    /// (see [`Self::without_undo`]).
    #[serde(default, skip)]
    suspend_undo: bool,
}

/// Full-state snapshot of the source collection (M2 undo pattern).
#[derive(Debug, Clone, PartialEq)]
struct SourceCollectionSnapshot {
    sources: Vec<Source>,
    bindings: Vec<SceneSource>,
    /// Change stamp: 0 while the snapshot is being built, set when the entry is
    /// recorded, so the caller can order it against the other histories
    /// ([`crate::next_change_seq`]).
    seq: u64,
}

impl SourceManager {
    /// An empty manager: no sources, no bindings and no paste history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables deterministic-id mode for paste: ids are derived from the
    /// clipboard content (SHA-256 over the copied item's identity) instead
    /// of `Uuid::new_v4()`, so pasting the same clipboard content twice
    /// produces identical scene state. Headless/scripting/test surface.
    pub fn with_deterministic_ids(mut self) -> Self {
        self.deterministic_ids = true;
        self
    }

    /// Copies a scene item (source + binding) onto a fresh clipboard.
    /// The clipboard is returned by value so callers own exactly what was
    /// copied — the same value pasted twice must yield identical state.
    pub fn copy_scene_item(&self, source_id: Uuid, scene_id: Uuid) -> Option<SceneItemClipboard> {
        let binding = self
            .bindings
            .iter()
            .find(|b| b.source_id == source_id && b.scene_id == scene_id)?;
        let source = self.get_source(source_id)?;
        Some(SceneItemClipboard {
            source: source.clone(),
            binding: binding.clone(),
        })
    }

    /// Pastes a clipboard item into `scene_id`: creates a new source from
    /// the stored definition (name suffixed with " copy", fresh or
    /// deterministic id) and re-binds it with every scene-item property
    /// preserved (transform override, crop, visibility, lock, z-order).
    ///
    /// Duplicate semantics: the clipboard is unchanged and the original
    /// source/binding stay where they are — pasting into another scene never
    /// moves the item out of its source scene.
    ///
    /// Returns the new source id on success.
    pub fn paste_scene_item(
        &mut self,
        clipboard: &SceneItemClipboard,
        scene_id: Uuid,
    ) -> Option<Uuid> {
        // The scene list lives in SceneManager, not here, so target-scene
        // validation is the caller's job (GUI/engine own both managers).
        let new_source_id = if self.deterministic_ids {
            clipboard.deterministic_source_id(scene_id)
        } else {
            Uuid::new_v4()
        };
        if self.deterministic_ids && self.sources.iter().any(|s| s.id == new_source_id) {
            // Deterministic paste is an idempotent upsert: the same content
            // into the same scene always lands on the same identity, so a
            // second paste must not push a duplicate-id source.
            //
            // Edge case: if the pasted binding was deleted afterwards, the
            // source identity still exists but the scene item is gone —
            // re-bind so a repeated paste restores the item instead of
            // silently reporting success with nothing visible.
            if !self
                .bindings
                .iter()
                .any(|b| b.source_id == new_source_id && b.scene_id == scene_id)
            {
                self.record_paste_change();
                let mut rebind = clipboard.binding.clone();
                rebind.source_id = new_source_id;
                rebind.scene_id = scene_id;
                self.bindings.push(rebind);
            }
            return Some(new_source_id);
        }

        let mut new_source = clipboard.source.clone();
        new_source.id = new_source_id;
        new_source.name = format!("{} copy", clipboard.source.name);

        let mut new_binding = clipboard.binding.clone();
        new_binding.source_id = new_source_id;
        new_binding.scene_id = scene_id;

        self.record_paste_change();
        self.sources.push(new_source);
        self.bindings.push(new_binding);
        Some(new_source_id)
    }

    /// Snapshots the collection before a paste/duplicate mutation (M2
    /// undo pattern: full-state snapshot, redo cleared on new change).
    fn record_paste_change(&mut self) {
        if self.suspend_undo {
            return;
        }
        self.paste_undo_stack.push(SourceCollectionSnapshot {
            sources: self.sources.clone(),
            bindings: self.bindings.clone(),
            seq: crate::scene::next_change_seq(),
        });
        self.paste_redo_stack.clear();
    }

    /// Whether a paste/duplicate undo is available.
    pub fn can_undo_paste(&self) -> bool {
        !self.paste_undo_stack.is_empty()
    }

    /// Whether a paste/duplicate redo is available.
    pub fn can_redo_paste(&self) -> bool {
        !self.paste_redo_stack.is_empty()
    }

    /// Change stamp of the newest paste undo entry, or `None` when there is
    /// nothing to undo. Together with [`SceneManager::undo_seq`] this lets a
    /// caller that owns several histories undo the newest edit first.
    ///
    /// [`SceneManager::undo_seq`]: crate::SceneManager::undo_seq
    pub fn paste_undo_seq(&self) -> Option<u64> {
        self.paste_undo_stack.last().map(|snapshot| snapshot.seq)
    }

    /// Change stamp of the newest paste redo entry, or `None` when there is
    /// nothing to redo.
    pub fn paste_redo_seq(&self) -> Option<u64> {
        self.paste_redo_stack.last().map(|snapshot| snapshot.seq)
    }

    /// Runs `edit` without recording a paste undo step.
    ///
    /// For a caller that records one compound step around edits in more than
    /// one manager: the GUI duplicates a scene in [`SceneManager`] and copies
    /// its items here, and a single undo has to revert both — so neither
    /// manager may add a history entry of its own. The suspension nests and is
    /// restored even when `edit` returns early.
    ///
    /// [`SceneManager`]: crate::SceneManager
    pub fn without_undo<T>(&mut self, edit: impl FnOnce(&mut Self) -> T) -> T {
        let suspended = self.suspend_undo;
        self.suspend_undo = true;
        let result = edit(self);
        self.suspend_undo = suspended;
        result
    }

    /// Undo the most recent paste/duplicate: restores the exact pre-paste
    /// source collection (both sources and scene bindings). Returns whether
    /// an undo was applied.
    pub fn undo_paste(&mut self) -> bool {
        let Some(previous) = self.paste_undo_stack.pop() else {
            return false;
        };
        let mut current = self.current_snapshot();
        current.seq = crate::scene::next_change_seq();
        self.paste_redo_stack.push(current);
        self.sources = previous.sources;
        self.bindings = previous.bindings;
        true
    }

    /// Redo the most recently undone paste/duplicate.
    pub fn redo_paste(&mut self) -> bool {
        let Some(next) = self.paste_redo_stack.pop() else {
            return false;
        };
        let mut current = self.current_snapshot();
        current.seq = crate::scene::next_change_seq();
        self.paste_undo_stack.push(current);
        self.sources = next.sources;
        self.bindings = next.bindings;
        true
    }

    fn current_snapshot(&self) -> SourceCollectionSnapshot {
        SourceCollectionSnapshot {
            sources: self.sources.clone(),
            bindings: self.bindings.clone(),
            seq: 0,
        }
    }

    /// Test/inspection accessor: the full current collection state.
    pub fn current_collection(&self) -> (Vec<Source>, Vec<SceneSource>) {
        (self.sources.clone(), self.bindings.clone())
    }

    /// Add another collection's sources and bindings without touching the
    /// current ones.
    ///
    /// Ids stay as they are, so bindings keep pointing at the scenes the
    /// caller added from the same import. A source whose id already exists and
    /// a binding that already exists are skipped, so importing the same
    /// collection twice adds nothing. Returns the number of bindings added.
    pub fn merge_collection(&mut self, sources: Vec<Source>, bindings: Vec<SceneSource>) -> usize {
        let new_sources: Vec<Source> = sources
            .into_iter()
            .filter(|source| !self.sources.iter().any(|existing| existing.id == source.id))
            .collect();
        let new_bindings: Vec<SceneSource> = bindings
            .into_iter()
            .filter(|binding| {
                !self.bindings.iter().any(|existing| {
                    existing.source_id == binding.source_id && existing.scene_id == binding.scene_id
                })
            })
            .collect();
        if new_sources.is_empty() && new_bindings.is_empty() {
            return 0;
        }
        self.record_paste_change();
        let added = new_bindings.len();
        self.sources.extend(new_sources);
        self.bindings.extend(new_bindings);
        added
    }

    /// Convenience wrapper: duplicate a scene item within its own scene.
    pub fn duplicate_scene_item(&mut self, source_id: Uuid, scene_id: Uuid) -> Option<Uuid> {
        let clipboard = self.copy_scene_item(source_id, scene_id)?;
        self.paste_scene_item(&clipboard, scene_id)
    }

    /// Copies every scene item of `from_scene` into `to_scene`, each as its own
    /// source instance.
    ///
    /// [`SceneManager::duplicate_scene`](crate::SceneManager::duplicate_scene)
    /// only copies the scene node; the items live here, so the caller that owns
    /// both managers (GUI or engine) pairs the two calls. Each copied binding
    /// keeps its scene-local properties — transform override, crop, visibility,
    /// lock and z-order — while the source keeps its definition under a fresh
    /// id and the same ` copy` name paste uses, so editing the duplicate never
    /// changes the original scene's item. A binding whose source is missing is
    /// skipped instead of being copied as a dangling item. The duplication
    /// lands on the paste-undo stack like every other copy mutation, and the
    /// return value is the number of items copied (0 when nothing changed).
    pub fn duplicate_scene_bindings(&mut self, from_scene: Uuid, to_scene: Uuid) -> usize {
        let originals: Vec<SceneSource> = self
            .scene_sources(from_scene)
            .into_iter()
            .cloned()
            .collect();
        let mut copies: Vec<(Source, SceneSource)> = Vec::with_capacity(originals.len());
        for binding in originals {
            let Some(source) = self.get_source(binding.source_id) else {
                // A binding without its source is already invisible in the
                // UI; copying it would duplicate the corruption.
                continue;
            };
            let mut new_source = source.clone();
            new_source.id = Uuid::new_v4();
            new_source.name = format!("{} copy", source.name);
            let mut new_binding = binding;
            new_binding.source_id = new_source.id;
            new_binding.scene_id = to_scene;
            copies.push((new_source, new_binding));
        }
        if copies.is_empty() {
            return 0;
        }
        self.record_paste_change();
        let copied = copies.len();
        for (source, binding) in copies {
            self.sources.push(source);
            self.bindings.push(binding);
        }
        copied
    }

    // ── source CRUD ──────────────────────────────────────────────

    /// Adds a source and returns its ID.
    pub fn add_source(&mut self, source: Source) -> Uuid {
        let id = source.id;
        self.sources.push(source);
        id
    }

    /// Duplicate a source with a fresh identity and no scene bindings.
    pub fn duplicate_source(&mut self, id: Uuid, name: impl Into<String>) -> Option<Uuid> {
        let mut copy = self.get_source(id)?.clone();
        copy.id = Uuid::new_v4();
        copy.name = name.into();
        let new_id = copy.id;
        self.sources.push(copy);
        Some(new_id)
    }

    /// Removes a source and all its scene bindings.  Returns the
    /// removed source, or `None` if the ID was unknown.
    pub fn remove_source(&mut self, id: Uuid) -> Option<Source> {
        let idx = self.sources.iter().position(|s| s.id == id)?;
        let source = self.sources.remove(idx);
        self.bindings.retain(|b| b.source_id != id);
        Some(source)
    }

    /// Looks a source up by id.
    pub fn get_source(&self, id: Uuid) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }

    /// Mutable lookup for editing a source's own properties, not its scene bindings.
    pub fn get_source_mut(&mut self, id: Uuid) -> Option<&mut Source> {
        self.sources.iter_mut().find(|s| s.id == id)
    }

    /// Every source in insertion order.
    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    /// Copy a scene-local binding to a new source identity while preserving
    /// its transform, crop, visibility, lock and z-order properties.
    pub fn duplicate_binding(
        &mut self,
        source_id: Uuid,
        scene_id: Uuid,
        new_source_id: Uuid,
    ) -> bool {
        let Some(binding) = self
            .bindings
            .iter()
            .find(|b| b.source_id == source_id && b.scene_id == scene_id)
            .cloned()
        else {
            return false;
        };
        let mut copy = binding;
        copy.source_id = new_source_id;
        self.bindings.push(copy);
        true
    }

    /// Every source of `kind`, in insertion order.
    pub fn sources_by_kind(&self, kind: &SourceKind) -> Vec<&Source> {
        self.sources.iter().filter(|s| s.kind == *kind).collect()
    }

    // ── scene binding ────────────────────────────────────────────

    /// Adds a source to a scene.  Uses the source's default transform
    /// unless `transform_override` is provided.
    pub fn bind_source(
        &mut self,
        source_id: Uuid,
        scene_id: Uuid,
        transform_override: Option<Transform>,
    ) -> Option<Uuid> {
        if self.sources.iter().any(|s| s.id == source_id) {
            let mut binding = SceneSource::new(source_id, scene_id);
            binding.transform_override = transform_override;
            // Assign z_order as one above the current max for this scene
            let max_z = self
                .bindings
                .iter()
                .filter(|b| b.scene_id == scene_id)
                .map(|b| b.z_order)
                .max()
                .unwrap_or(0);
            binding.z_order = max_z + 1;
            let id = source_id;
            self.bindings.push(binding);
            Some(id)
        } else {
            None
        }
    }

    /// Removes a source from a scene.  Returns true if a binding was
    /// removed.
    pub fn unbind_source(&mut self, source_id: Uuid, scene_id: Uuid) -> bool {
        let before = self.bindings.len();
        self.bindings
            .retain(|b| !(b.source_id == source_id && b.scene_id == scene_id));
        self.bindings.len() < before
    }

    /// Returns all scene-sources for a given scene, ordered by
    /// z_order (lowest first = back-to-front).
    pub fn scene_sources(&self, scene_id: Uuid) -> Vec<&SceneSource> {
        let mut list: Vec<_> = self
            .bindings
            .iter()
            .filter(|b| b.scene_id == scene_id)
            .collect();
        list.sort_by_key(|b| b.z_order);
        list
    }

    /// Returns the number of sources bound to a scene.
    pub fn source_count_in_scene(&self, scene_id: Uuid) -> usize {
        self.bindings
            .iter()
            .filter(|b| b.scene_id == scene_id)
            .count()
    }

    /// Updates the transform override for a specific scene-source
    /// binding.  Returns false if the binding doesn't exist.
    pub fn set_crop(&mut self, source_id: Uuid, scene_id: Uuid, crop: Crop) -> bool {
        if let Some(binding) = self
            .bindings
            .iter_mut()
            .find(|b| b.source_id == source_id && b.scene_id == scene_id)
        {
            binding.crop = crop;
            true
        } else {
            false
        }
    }

    /// Shows or hides the item in one scene; `false` when the binding does not exist.
    pub fn set_visibility(&mut self, source_id: Uuid, scene_id: Uuid, visible: bool) -> bool {
        if let Some(binding) = self
            .bindings
            .iter_mut()
            .find(|b| b.source_id == source_id && b.scene_id == scene_id)
        {
            binding.visible = visible;
            true
        } else {
            false
        }
    }

    /// Locks or unlocks the item in one scene; `false` when the binding does not exist.
    pub fn set_locked(&mut self, source_id: Uuid, scene_id: Uuid, locked: bool) -> bool {
        if let Some(binding) = self
            .bindings
            .iter_mut()
            .find(|b| b.source_id == source_id && b.scene_id == scene_id)
        {
            binding.locked = locked;
            true
        } else {
            false
        }
    }

    /// Binds a source to the capture device the picker offers.
    ///
    /// The id is the picker's own (`monitor:<index>`, `game:<window id>` or
    /// `camera:<path>`); an empty id means the renderer default. Returns false
    /// when the source does not exist. Unlike the transform, the device belongs
    /// to the source, so every scene that shows the source captures the same
    /// device.
    pub fn set_device_id(&mut self, source_id: Uuid, device_id: impl Into<String>) -> bool {
        let device_id = device_id.into();
        match self
            .sources
            .iter_mut()
            .find(|source| source.id == source_id)
        {
            Some(source) => {
                source.device_id = device_id;
                true
            }
            None => false,
        }
    }

    /// Replaces the item's per-scene transform override; `false` when the binding does not exist.
    pub fn set_transform(&mut self, source_id: Uuid, scene_id: Uuid, transform: Transform) -> bool {
        if let Some(binding) = self
            .bindings
            .iter_mut()
            .find(|b| b.source_id == source_id && b.scene_id == scene_id)
        {
            binding.transform_override = Some(transform);
            true
        } else {
            false
        }
    }

    /// Moves a source up/down in the z-order within a scene.
    /// Returns the new z_order, or None if the binding doesn't exist.
    pub fn reorder_source(&mut self, source_id: Uuid, scene_id: Uuid, delta: i32) -> Option<i32> {
        let binding = self
            .bindings
            .iter_mut()
            .find(|b| b.source_id == source_id && b.scene_id == scene_id)?;
        binding.z_order += delta;
        Some(binding.z_order)
    }

    /// Moves a scene item directly in front of another one in the paint
    /// order (ascending `z_order`, back to front). `before = None` puts the
    /// item last, which is the front of the picture.
    ///
    /// Every binding in the scene is renumbered to `0..n` afterwards, so a
    /// later move starts from a stable order and two items never share a
    /// `z_order`. Returns `false` when the item or the target is not bound to
    /// the scene, or when both ids are the same.
    pub fn move_source_before(
        &mut self,
        source_id: Uuid,
        scene_id: Uuid,
        before: Option<Uuid>,
    ) -> bool {
        if before == Some(source_id) {
            return false;
        }
        let mut order: Vec<Uuid> = self
            .scene_sources(scene_id)
            .into_iter()
            .map(|binding| binding.source_id)
            .collect();
        let Some(removed) = order.iter().position(|id| *id == source_id) else {
            return false;
        };
        order.remove(removed);
        let insert_at = match before {
            None => order.len(),
            Some(target) => match order.iter().position(|id| *id == target) {
                Some(index) => index,
                None => return false,
            },
        };
        order.insert(insert_at, source_id);
        for (index, id) in order.iter().enumerate() {
            if let Some(binding) = self
                .bindings
                .iter_mut()
                .find(|binding| binding.source_id == *id && binding.scene_id == scene_id)
            {
                binding.z_order = index as i32;
            }
        }
        true
    }

    /// Removes all bindings for a given scene (e.g. when deleting a
    /// scene).
    pub fn clear_scene(&mut self, scene_id: Uuid) {
        self.bindings.retain(|b| b.scene_id != scene_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // W2b deterministic-test helper (issue #188): scene-state comparison.
    use crate::test_helpers::SceneState;

    // ── SourceKind ───────────────────────────────────────────────

    #[test]
    fn source_kind_label_returns_correct_string() {
        assert_eq!(SourceKind::Image.label(), "Image");
        assert_eq!(SourceKind::Text.label(), "Text");
        assert_eq!(SourceKind::Webcam.label(), "Webcam");
        assert_eq!(SourceKind::Browser.label(), "Browser");
        assert_eq!(SourceKind::Media.label(), "Media");
        assert_eq!(SourceKind::Color.label(), "Color");
        assert_eq!(SourceKind::GameCapture.label(), "Game Capture");
        assert_eq!(SourceKind::ScreenCapture.label(), "Screen Capture");
        assert_eq!(SourceKind::Audio.label(), "Audio");
    }

    #[test]
    fn source_kind_all_variants_are_unique() {
        let kinds = [
            SourceKind::Image,
            SourceKind::Text,
            SourceKind::Webcam,
            SourceKind::Browser,
            SourceKind::Media,
            SourceKind::Color,
            SourceKind::GameCapture,
            SourceKind::ScreenCapture,
            SourceKind::Audio,
            SourceKind::placeholder("obs_nvidia_denoiser"),
        ];
        let distinct_labels: Vec<&str> = kinds.iter().map(|k| k.label()).collect();
        assert_eq!(distinct_labels.len(), 10);
    }

    #[test]
    fn placeholder_kind_keeps_the_obs_type_and_round_trips_through_manager_json() {
        let kind = SourceKind::placeholder("obs_nvidia_denoiser");
        assert_eq!(kind.label(), "Placeholder");
        assert_eq!(kind.obs_id(), Some("obs_nvidia_denoiser"));
        assert_eq!(kind.display_label(), "Placeholder (obs_nvidia_denoiser)");
        assert_eq!(SourceKind::Image.obs_id(), None);
        assert_eq!(SourceKind::Image.display_label(), "Image");
        assert!(!kind.is_live(), "a placeholder has no live capture");
        assert!(!Source::supports_device_picker(&kind));

        let mut manager = SourceManager::new();
        let scene = Uuid::new_v4();
        let id = manager.add_source(Source::new("Denoiser".to_string(), kind.clone()));
        let transform = Transform::new(10.0, 20.0, 300.0, 200.0);
        manager.bind_source(id, scene, Some(transform.clone()));
        let json = serde_json::to_string(&manager).expect("SourceManager JSON");
        let restored: SourceManager = serde_json::from_str(&json).expect("restore SourceManager");
        let restored_source = restored.get_source(id).expect("placeholder source");
        assert_eq!(restored_source.kind, kind);
        assert_eq!(restored_source.kind.obs_id(), Some("obs_nvidia_denoiser"));
        let restored_binding = restored
            .scene_sources(scene)
            .into_iter()
            .next()
            .expect("binding survives JSON");
        assert_eq!(restored_binding.transform_override, Some(transform));
    }

    // ── Device binding ───────────────────────────────────────────

    #[test]
    fn a_source_keeps_the_device_the_picker_wrote() {
        let mut manager = SourceManager::new();
        let id = manager.add_source(Source::new("RDR2".to_owned(), SourceKind::GameCapture));

        assert!(manager.set_device_id(id, "game:4242"));
        assert_eq!(manager.get_source(id).unwrap().device_id, "game:4242");

        assert!(manager.set_device_id(id, ""));
        assert_eq!(manager.get_source(id).unwrap().device_id, "");
    }

    #[test]
    fn binding_a_device_to_an_unknown_source_reports_false() {
        let mut manager = SourceManager::new();

        assert!(!manager.set_device_id(Uuid::new_v4(), "game:1"));
    }

    // ── Transform ────────────────────────────────────────────────

    #[test]
    fn transform_default_is_full_frame_no_rotation() {
        let t = Transform::default();
        assert_eq!(t.x, 0.0);
        assert_eq!(t.y, 0.0);
        assert_eq!(t.width, 1920.0);
        assert_eq!(t.height, 1080.0);
        assert_eq!(t.rotation, 0.0);
        assert_eq!(t.opacity, 1.0);
    }

    #[test]
    fn transform_new_sets_position_and_size() {
        let t = Transform::new(100.0, 200.0, 640.0, 480.0);
        assert_eq!(t.x, 100.0);
        assert_eq!(t.y, 200.0);
        assert_eq!(t.width, 640.0);
        assert_eq!(t.height, 480.0);
        assert_eq!(t.rotation, 0.0);
        assert_eq!(t.opacity, 1.0);
    }

    #[test]
    fn transform_is_default_true_for_default() {
        assert!(Transform::default().is_default());
    }

    #[test]
    fn transform_is_default_false_for_custom() {
        assert!(!Transform::new(10.0, 20.0, 100.0, 100.0).is_default());
    }

    #[test]
    fn transform_clamp_opacity() {
        let mut t = Transform {
            opacity: -0.5,
            ..Default::default()
        };
        t.clamp_opacity();
        assert_eq!(t.opacity, 0.0);

        t.opacity = 1.5;
        t.clamp_opacity();
        assert_eq!(t.opacity, 1.0);

        t.opacity = 0.7;
        t.clamp_opacity();
        assert_eq!(t.opacity, 0.7);
    }

    #[test]
    fn transform_normalize_rotation() {
        let mut t = Transform {
            rotation: 370.0,
            ..Default::default()
        };
        t.normalize_rotation();
        assert!((t.rotation - 10.0).abs() < f32::EPSILON);

        t.rotation = -10.0;
        t.normalize_rotation();
        assert!((t.rotation - 350.0).abs() < f32::EPSILON);

        t.rotation = 720.0;
        t.normalize_rotation();
        assert!((t.rotation - 0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn transform_clone_and_eq() {
        let a = Transform::new(10.0, 20.0, 640.0, 480.0);
        let b = a.clone();
        assert_eq!(a, b);
    }

    // ── Source ───────────────────────────────────────────────────

    #[test]
    fn chroma_key_defaults_are_safe_and_disabled() {
        let key = ChromaKey::default();
        assert!(!key.enabled);
        assert_eq!(key.color, [0, 255, 0]);
        assert!(key.pipeline_fragment().is_empty());
    }

    #[test]
    fn enabled_chroma_key_generates_bounded_pipeline_fragment() {
        let key = ChromaKey {
            enabled: true,
            color: [10, 20, 30],
            similarity: 2.0,
            smoothness: -1.0,
            spill_reduction: 0.5,
        };
        let fragment = key.pipeline_fragment();
        assert!(fragment.contains("chroma-key"));
        assert!(fragment.contains("color=0x0A141E"));
        assert!(fragment.contains("similarity=1.000"));
        assert!(fragment.contains("smoothness=0.000"));
    }

    #[test]
    fn source_chroma_key_survives_serde_round_trip() {
        let mut source = Source::new("Camera".to_string(), SourceKind::Webcam);
        source.chroma_key.enabled = true;
        source.chroma_key.similarity = 0.7;
        let json = serde_json::to_string(&source).expect("serialize source");
        let restored: Source = serde_json::from_str(&json).expect("deserialize source");
        assert_eq!(restored.chroma_key, source.chroma_key);
    }

    #[test]
    fn source_new_creates_unique_id_and_name() {
        let s = Source::new("My Image".to_string(), SourceKind::Image);
        assert_eq!(s.name, "My Image");
        assert_eq!(s.kind, SourceKind::Image);
        assert_ne!(s.id, Uuid::nil());
        assert!(s.visible);
        assert!(!s.locked);
        assert_eq!(s.z_order, 0);
        assert_eq!(s.transform, Transform::default());
    }

    #[test]
    fn source_builder_methods() {
        let custom_transform = Transform::new(50.0, 50.0, 320.0, 240.0);
        let s = Source::new("Cam".to_string(), SourceKind::Webcam)
            .with_transform(custom_transform.clone())
            .with_z_order(5)
            .visible(false)
            .locked(true);
        assert_eq!(s.transform, custom_transform);
        assert_eq!(s.z_order, 5);
        assert!(!s.visible);
        assert!(s.locked);
    }

    #[test]
    fn source_two_instances_have_different_ids() {
        let a = Source::new("A".to_string(), SourceKind::Color);
        let b = Source::new("B".to_string(), SourceKind::Color);
        assert_ne!(a.id, b.id);
    }

    #[test]
    fn source_device_id_defaults_to_empty_and_survives_serde_round_trip() {
        let source = Source::new("Cam".to_string(), SourceKind::Webcam);
        assert_eq!(source.device_id, "");
        let with_device = source.clone().with_device_id("builtin-camera-0");
        assert_eq!(with_device.device_id, "builtin-camera-0");
        let json = serde_json::to_string(&with_device).expect("serialize source");
        let restored: Source = serde_json::from_str(&json).expect("deserialize source");
        assert_eq!(restored.device_id, "builtin-camera-0");
    }

    #[test]
    fn browser_settings_are_per_source_and_serialized() {
        let browser = BrowserSource::new("https://stream.example/chat", 640, 360).unwrap();
        let mut source = Source::new("Chat".to_string(), SourceKind::Browser);
        assert!(
            source.browser.is_none(),
            "a new source starts without settings"
        );
        source.browser = Some(browser);
        let json = serde_json::to_string(&source).unwrap();
        assert!(json.contains("https://stream.example/chat"));
        let restored: Source = serde_json::from_str(&json).unwrap();
        let restored_browser = restored.browser.as_ref().expect("browser settings survive");
        assert_eq!(restored_browser.url, "https://stream.example/chat");
        assert_eq!(
            (restored_browser.width, restored_browser.height),
            (640, 360)
        );

        // A source saved before settings were per source loads without them.
        let mut legacy = serde_json::to_value(&source).unwrap();
        legacy.as_object_mut().unwrap().remove("browser");
        let legacy: Source = serde_json::from_value(legacy).unwrap();
        assert!(legacy.browser.is_none());
    }

    #[test]
    fn duplicate_source_copies_its_browser_settings() {
        let mut manager = SourceManager::new();
        let mut original = Source::new("Overlay".to_string(), SourceKind::Browser);
        original.browser =
            Some(BrowserSource::new("https://stream.example/alerts", 800, 600).unwrap());
        let id = manager.add_source(original);
        let copy = manager.duplicate_source(id, "Overlay copy").unwrap();
        let settings = manager.get_source(copy).unwrap().browser.as_ref().unwrap();
        assert_eq!(settings.url, "https://stream.example/alerts");
        assert_eq!((settings.width, settings.height), (800, 600));
    }

    #[test]
    fn supports_device_picker_matches_capture_kinds() {
        assert!(Source::supports_device_picker(&SourceKind::Webcam));
        assert!(Source::supports_device_picker(&SourceKind::GameCapture));
        assert!(Source::supports_device_picker(&SourceKind::ScreenCapture));
        assert!(!Source::supports_device_picker(&SourceKind::Image));
        assert!(!Source::supports_device_picker(&SourceKind::Color));
        assert!(!Source::supports_device_picker(&SourceKind::Browser));
    }

    // ── SceneSource ──────────────────────────────────────────────

    #[test]
    fn scene_source_new_uses_defaults() {
        let src = Uuid::new_v4();
        let scene = Uuid::new_v4();
        let ss = SceneSource::new(src, scene);
        assert_eq!(ss.source_id, src);
        assert_eq!(ss.scene_id, scene);
        assert!(ss.transform_override.is_none());
        assert_eq!(ss.crop, Crop::default());
        assert!(ss.visible);
        assert!(!ss.locked);
        assert_eq!(ss.z_order, 0);
    }

    #[test]
    fn scene_source_effective_transform_uses_fallback_when_no_override() {
        let ss = SceneSource::new(Uuid::new_v4(), Uuid::new_v4());
        let fallback = Transform::new(0.0, 0.0, 800.0, 600.0);
        assert_eq!(ss.effective_transform(&fallback), &fallback);
    }

    #[test]
    fn scene_source_effective_transform_uses_override_when_set() {
        let mut ss = SceneSource::new(Uuid::new_v4(), Uuid::new_v4());
        let override_t = Transform::new(10.0, 20.0, 320.0, 240.0);
        ss.transform_override = Some(override_t.clone());
        let fallback = Transform::default();
        assert_eq!(ss.effective_transform(&fallback), &override_t);
    }

    // ── SourceManager: source CRUD ──────────────────────────────

    #[test]
    fn manager_add_and_get_source() {
        let mut mgr = SourceManager::new();
        let s = Source::new("Test".to_string(), SourceKind::Text);
        let id = s.id;
        mgr.add_source(s);
        assert!(mgr.get_source(id).is_some());
        assert_eq!(mgr.sources().len(), 1);
    }

    #[test]
    fn manager_duplicate_source_has_fresh_id_and_no_bindings() {
        let mut mgr = SourceManager::new();
        let original = mgr.add_source(Source::new("Camera".to_string(), SourceKind::Webcam));
        let scene = Uuid::new_v4();
        mgr.bind_source(original, scene, None);
        let duplicate = mgr.duplicate_source(original, "Camera copy").unwrap();
        assert_ne!(original, duplicate);
        assert_eq!(mgr.get_source(duplicate).unwrap().name, "Camera copy");
        assert_eq!(mgr.source_count_in_scene(scene), 1);
    }

    #[test]
    fn manager_duplicate_binding_preserves_scene_local_properties() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let original = mgr.add_source(Source::new("Original".to_string(), SourceKind::Image));
        let copy = mgr.add_source(Source::new("Copy".to_string(), SourceKind::Image));
        mgr.bind_source(
            original,
            scene,
            Some(Transform::new(10.0, 20.0, 320.0, 240.0)),
        );
        mgr.set_crop(original, scene, Crop::new(1, 2, 3, 4));
        mgr.set_visibility(original, scene, false);
        mgr.set_locked(original, scene, true);
        assert!(mgr.duplicate_binding(original, scene, copy));
        let duplicate = mgr
            .scene_sources(scene)
            .into_iter()
            .find(|binding| binding.source_id == copy)
            .unwrap();
        assert_eq!(
            duplicate.transform_override,
            Some(Transform::new(10.0, 20.0, 320.0, 240.0))
        );
        assert_eq!(duplicate.crop, Crop::new(1, 2, 3, 4));
        assert!(!duplicate.visible);
        assert!(duplicate.locked);
    }

    #[test]
    fn manager_remove_source_removes_bindings_too() {
        let mut mgr = SourceManager::new();
        let sid = mgr.add_source(Source::new("S".to_string(), SourceKind::Color));
        let scene = Uuid::new_v4();
        mgr.bind_source(sid, scene, None);
        assert_eq!(mgr.source_count_in_scene(scene), 1);

        let removed = mgr.remove_source(sid);
        assert!(removed.is_some());
        assert_eq!(mgr.sources().len(), 0);
        assert_eq!(mgr.source_count_in_scene(scene), 0);
    }

    #[test]
    fn manager_remove_unknown_source_returns_none() {
        let mut mgr = SourceManager::new();
        assert!(mgr.remove_source(Uuid::new_v4()).is_none());
    }

    #[test]
    fn manager_sources_by_kind() {
        let mut mgr = SourceManager::new();
        mgr.add_source(Source::new("Img".to_string(), SourceKind::Image));
        mgr.add_source(Source::new("Txt".to_string(), SourceKind::Text));
        mgr.add_source(Source::new("Img2".to_string(), SourceKind::Image));

        let imgs = mgr.sources_by_kind(&SourceKind::Image);
        assert_eq!(imgs.len(), 2);
        let txts = mgr.sources_by_kind(&SourceKind::Text);
        assert_eq!(txts.len(), 1);
    }

    #[test]
    fn manager_get_source_mut() {
        let mut mgr = SourceManager::new();
        let id = mgr.add_source(Source::new("Old".to_string(), SourceKind::Text));
        if let Some(s) = mgr.get_source_mut(id) {
            s.name = "New".to_string();
        }
        assert_eq!(mgr.get_source(id).unwrap().name, "New");
    }

    // ── SourceManager: scene binding ─────────────────────────────

    #[test]
    fn manager_bind_and_scene_sources() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let s1 = mgr.add_source(Source::new("A".to_string(), SourceKind::Image));
        let s2 = mgr.add_source(Source::new("B".to_string(), SourceKind::Text));

        mgr.bind_source(s1, scene, None);
        mgr.bind_source(s2, scene, None);

        let list = mgr.scene_sources(scene);
        assert_eq!(list.len(), 2);
        // z_order should be 1, 2 (incremented)
        assert_eq!(list[0].z_order, 1);
        assert_eq!(list[1].z_order, 2);
    }

    #[test]
    fn manager_bind_unknown_source_returns_none() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        assert!(mgr.bind_source(Uuid::new_v4(), scene, None).is_none());
    }

    #[test]
    fn manager_unbind_source() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let sid = mgr.add_source(Source::new("X".to_string(), SourceKind::Media));
        mgr.bind_source(sid, scene, None);
        assert!(mgr.unbind_source(sid, scene));
        assert_eq!(mgr.source_count_in_scene(scene), 0);
        // Unbinding again returns false.
        assert!(!mgr.unbind_source(sid, scene));
    }

    #[test]
    fn manager_bind_same_source_to_multiple_scenes() {
        let mut mgr = SourceManager::new();
        let scene_a = Uuid::new_v4();
        let scene_b = Uuid::new_v4();
        let sid = mgr.add_source(Source::new("Shared".to_string(), SourceKind::Color));

        mgr.bind_source(sid, scene_a, None);
        mgr.bind_source(sid, scene_b, None);

        assert_eq!(mgr.source_count_in_scene(scene_a), 1);
        assert_eq!(mgr.source_count_in_scene(scene_b), 1);
    }

    #[test]
    fn manager_set_transform() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let sid = mgr.add_source(Source::new("S".to_string(), SourceKind::Image));
        mgr.bind_source(sid, scene, None);

        let new_t = Transform::new(100.0, 200.0, 320.0, 240.0);
        assert!(mgr.set_transform(sid, scene, new_t.clone()));

        let list = mgr.scene_sources(scene);
        assert_eq!(list[0].transform_override, Some(new_t));
    }

    #[test]
    fn manager_composition_updates_crop_visibility_and_lock() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let source = mgr.add_source(Source::new("Game".to_string(), SourceKind::GameCapture));
        mgr.bind_source(source, scene, None);
        assert!(mgr.set_crop(source, scene, Crop::new(2, 4, 8, 16)));
        assert!(mgr.set_visibility(source, scene, false));
        assert!(mgr.set_locked(source, scene, true));
        let binding = mgr.scene_sources(scene)[0];
        assert_eq!(binding.crop, Crop::new(2, 4, 8, 16));
        assert!(!binding.visible);
        assert!(binding.locked);
    }

    #[test]
    fn manager_set_transform_unknown_binding() {
        let mut mgr = SourceManager::new();
        assert!(!mgr.set_transform(Uuid::new_v4(), Uuid::new_v4(), Transform::default()));
    }

    #[test]
    fn manager_reorder_source() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let sid = mgr.add_source(Source::new("S".to_string(), SourceKind::Text));
        mgr.bind_source(sid, scene, None);

        let z = mgr.scene_sources(scene)[0].z_order;
        let new_z = mgr.reorder_source(sid, scene, 10).unwrap();
        assert_eq!(new_z, z + 10);
    }

    #[test]
    fn manager_reorder_unknown_binding() {
        let mut mgr = SourceManager::new();
        assert!(mgr
            .reorder_source(Uuid::new_v4(), Uuid::new_v4(), 1)
            .is_none());
    }

    #[test]
    fn manager_clear_scene_removes_all_bindings() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let s1 = mgr.add_source(Source::new("A".to_string(), SourceKind::Image));
        let s2 = mgr.add_source(Source::new("B".to_string(), SourceKind::Text));
        mgr.bind_source(s1, scene, None);
        mgr.bind_source(s2, scene, None);

        mgr.clear_scene(scene);
        assert_eq!(mgr.source_count_in_scene(scene), 0);
        // Sources themselves should still exist.
        assert_eq!(mgr.sources().len(), 2);
    }

    #[test]
    fn manager_scene_sources_sorted_by_z_order() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let s1 = mgr.add_source(Source::new("Back".to_string(), SourceKind::Image));
        let s2 = mgr.add_source(Source::new("Mid".to_string(), SourceKind::Text));
        let s3 = mgr.add_source(Source::new("Front".to_string(), SourceKind::Color));

        mgr.bind_source(s1, scene, None);
        mgr.bind_source(s2, scene, None);
        mgr.bind_source(s3, scene, None);

        let list = mgr.scene_sources(scene);
        assert_eq!(list.len(), 3);
        assert!(list[0].z_order <= list[1].z_order);
        assert!(list[1].z_order <= list[2].z_order);
    }

    #[test]
    fn manager_source_id_stable_after_bind() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let sid = mgr.add_source(Source::new("S".to_string(), SourceKind::Webcam));
        mgr.bind_source(sid, scene, Some(Transform::new(10.0, 20.0, 640.0, 480.0)));

        let list = mgr.scene_sources(scene);
        assert_eq!(list[0].source_id, sid);

        let src = mgr.get_source(sid).unwrap();
        assert_eq!(src.name, "S");
        assert_eq!(src.kind, SourceKind::Webcam);
    }

    #[test]
    fn manager_bind_with_transform_override() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let sid = mgr.add_source(Source::new("S".to_string(), SourceKind::Image));
        let t = Transform::new(50.0, 60.0, 320.0, 240.0);
        mgr.bind_source(sid, scene, Some(t.clone()));

        let list = mgr.scene_sources(scene);
        let ss = list[0];
        let src = mgr.get_source(sid).unwrap();
        // effective_transform should return the override, not the source default
        assert_eq!(ss.effective_transform(&src.transform), &t);
    }

    // ── SourceManager: default value ─────────────────────────────

    #[test]
    fn manager_default_is_empty() {
        let mgr = SourceManager::new();
        assert_eq!(mgr.sources().len(), 0);
        assert_eq!(mgr.scene_sources(Uuid::new_v4()).len(), 0);
    }

    #[test]
    fn manager_clone_preserves_data() {
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let sid = mgr.add_source(Source::new("X".to_string(), SourceKind::Media));
        mgr.bind_source(sid, scene, None);

        let mgr2 = mgr.clone();
        assert_eq!(mgr2.sources().len(), 1);
        assert_eq!(mgr2.source_count_in_scene(scene), 1);
    }

    // ── Scene-item copy/paste (M7 W6, issue #192) ───────────────

    fn clipboard_fixture() -> (SourceManager, Uuid, Uuid) {
        // A manager with one source bound to one scene, carrying every
        // scene-item property set to non-default values.
        let mut mgr = SourceManager::new();
        let scene = Uuid::new_v4();
        let mut source = Source::new("Cam".to_string(), SourceKind::Webcam);
        source.transform = Transform::new(12.0, 34.0, 640.0, 480.0);
        source.z_order = 3;
        let sid = mgr.add_source(source);
        mgr.bind_source(sid, scene, Some(Transform::new(56.0, 78.0, 320.0, 240.0)));
        mgr.set_crop(sid, scene, Crop::new(1, 2, 3, 4));
        mgr.set_visibility(sid, scene, false);
        mgr.set_locked(sid, scene, true);
        mgr.reorder_source(sid, scene, 7);
        (mgr, scene, sid)
    }

    #[test]
    fn paste_of_same_clipboard_twice_is_identical_scene_state() {
        // Acceptance criterion: deterministic id generation, test-pinned.
        // Two fresh managers pasting the same clipboard content must land
        // on identical scene state — same id, same name, same properties.
        // The W2b `SceneState` helper (issue #188) makes the equality
        // checkable as a named difference rather than one opaque dump.
        let (mgr_a, scene_a, sid_a) = clipboard_fixture();
        let clipboard = mgr_a.copy_scene_item(sid_a, scene_a).unwrap();

        let run = || {
            let mut mgr = SourceManager::new().with_deterministic_ids();
            mgr.paste_scene_item(&clipboard, scene_a).unwrap();
            mgr
        };
        let state_a = run();
        let state_b = run();
        SceneState::new(state_a.current_collection())
            .assert_matches(&SceneState::new(state_b.current_collection()));

        let pasted = state_a.sources().iter().next().unwrap();
        assert_eq!(pasted.name, "Cam copy");
        assert_ne!(pasted.id, sid_a);
        // Deterministic: rerunning yields the same new id.
        assert_eq!(pasted.id, run().sources()[0].id);
        // Deterministic but scene-scoped: pasting into another scene must
        // not collide with the first paste's identity.
        let mut other = SourceManager::new().with_deterministic_ids();
        let other_scene = Uuid::new_v4();
        let other_id = other.paste_scene_item(&clipboard, other_scene).unwrap();
        assert_ne!(other_id, pasted.id);
    }

    #[test]
    fn paste_without_deterministic_mode_generates_unique_ids() {
        let (mgr, scene, sid) = clipboard_fixture();
        let clipboard = mgr.copy_scene_item(sid, scene).unwrap();
        let mut target = SourceManager::new();
        let first = target.paste_scene_item(&clipboard, scene).unwrap();
        let second = target.paste_scene_item(&clipboard, scene).unwrap();
        assert_ne!(first, second);
        assert_eq!(target.sources().len(), 2);
        assert_eq!(target.source_count_in_scene(scene), 2);
    }

    #[test]
    fn paste_preserves_all_scene_item_properties() {
        let (mgr, scene, sid) = clipboard_fixture();
        let clipboard = mgr.copy_scene_item(sid, scene).unwrap();
        // Clipboard stores the binding and source verbatim.
        assert_eq!(clipboard.binding.source_id, sid);
        assert_eq!(clipboard.binding.scene_id, scene);

        let mut target = SourceManager::new();
        let new_id = target.paste_scene_item(&clipboard, scene).unwrap();
        let binding = target
            .scene_sources(scene)
            .into_iter()
            .find(|b| b.source_id == new_id)
            .unwrap()
            .clone();
        assert_eq!(
            binding.transform_override,
            clipboard.binding.transform_override
        );
        assert_eq!(binding.crop, clipboard.binding.crop);
        assert_eq!(binding.visible, clipboard.binding.visible);
        assert_eq!(binding.locked, clipboard.binding.locked);
        assert_eq!(binding.z_order, clipboard.binding.z_order);
        let source = target.get_source(new_id).unwrap();
        assert_eq!(source.kind, SourceKind::Webcam);
        assert_eq!(source.transform, clipboard.source.transform);
        assert_eq!(source.z_order, clipboard.source.z_order);
        // chroma key and device id ride along (source-level properties).
        assert_eq!(source.chroma_key, clipboard.source.chroma_key);
        assert_eq!(source.device_id, clipboard.source.device_id);
    }

    #[test]
    fn cross_scene_paste_keeps_source_scene_intact() {
        // Acceptance criterion: duplicate semantics, not move.
        let (mut mgr, scene_a, sid) = clipboard_fixture();
        let scene_b = Uuid::new_v4();
        let clipboard = mgr.copy_scene_item(sid, scene_a).unwrap();
        let new_id = mgr.paste_scene_item(&clipboard, scene_b).unwrap();

        // Source scene still owns the original item…
        assert_eq!(mgr.source_count_in_scene(scene_a), 1);
        assert!(mgr
            .scene_sources(scene_a)
            .into_iter()
            .any(|b| b.source_id == sid));
        // …the target scene owns only the new item…
        assert_eq!(mgr.source_count_in_scene(scene_b), 1);
        assert!(mgr
            .scene_sources(scene_b)
            .into_iter()
            .all(|b| b.source_id != sid));
        // …and the original binding points at the original scene.
        assert_eq!(clipboard.binding.scene_id, scene_a);
        let _ = new_id;
    }

    #[test]
    fn deterministic_paste_is_idempotent_upsert() {
        let (mgr, scene, sid) = clipboard_fixture();
        let clipboard = mgr.copy_scene_item(sid, scene).unwrap();
        let mut target = SourceManager::new().with_deterministic_ids();
        let first = target.paste_scene_item(&clipboard, scene).unwrap();
        let second = target.paste_scene_item(&clipboard, scene).unwrap();
        assert_eq!(first, second);
        // No duplicate-id source, exactly one pasted item.
        assert_eq!(target.sources().len(), 1);
        assert_eq!(target.source_count_in_scene(scene), 1);
        // Deleting the pasted item and pasting again must restore the
        // scene item (upsert covers the binding, not just the source).
        target.unbind_source(first, scene);
        assert_eq!(target.source_count_in_scene(scene), 0);
        let restored = target.paste_scene_item(&clipboard, scene).unwrap();
        assert_eq!(restored, first);
        assert_eq!(target.source_count_in_scene(scene), 1);
        assert_eq!(target.sources().len(), 1);
    }

    #[test]
    fn undo_paste_restores_pre_paste_state_exactly() {
        // Acceptance criterion: undo restores the pre-paste scene state
        // exactly (sources AND scene bindings). The W2b `SceneState` helper
        // expresses the comparison so a regression names the item and property
        // that drifted instead of dumping the whole collection.
        let (mut mgr, scene, sid) = clipboard_fixture();
        let before = SceneState::new(mgr.current_collection());
        let new_id = mgr.duplicate_scene_item(sid, scene).unwrap();
        assert!(mgr.can_undo_paste());
        assert!(mgr.undo_paste());
        SceneState::new(mgr.current_collection()).assert_matches(&before);
        assert_eq!(mgr.current_collection().0.len(), before.source_count());
        assert_eq!(mgr.source_count_in_scene(scene), 1);
        assert!(mgr.get_source(new_id).is_none());

        // Redo brings the duplicate back with the SAME id (deterministic
        // mode) and the same restored state.
        assert!(mgr.can_redo_paste());
        assert!(mgr.redo_paste());
        assert_eq!(mgr.source_count_in_scene(scene), 2);
        assert!(mgr.get_source(new_id).is_some());

        // A new paste clears the redo stack (M2 pattern).
        let count = mgr.source_count_in_scene(scene);
        let clipboard = mgr.copy_scene_item(sid, scene).unwrap();
        mgr.paste_scene_item(&clipboard, scene).unwrap();
        assert!(!mgr.can_redo_paste(), "new change must clear redo");
        assert!(mgr.can_undo_paste());
        let _ = count;
    }

    #[test]
    fn undo_paste_with_empty_stack_is_a_no_op() {
        let (mut mgr, _scene, _sid) = clipboard_fixture();
        assert!(!mgr.can_undo_paste());
        assert!(!mgr.undo_paste(), "empty stack must be a no-op");
        assert!(!mgr.redo_paste());
    }

    #[test]
    fn duplicate_scene_item_copies_within_own_scene() {
        let (mut mgr, scene, sid) = clipboard_fixture();
        let new_id = mgr.duplicate_scene_item(sid, scene).unwrap();
        assert_ne!(new_id, sid);
        assert_eq!(mgr.source_count_in_scene(scene), 2);
        let original = mgr
            .scene_sources(scene)
            .into_iter()
            .find(|b| b.source_id == sid)
            .unwrap()
            .clone();
        let copy = mgr
            .scene_sources(scene)
            .into_iter()
            .find(|b| b.source_id == new_id)
            .unwrap()
            .clone();
        assert_eq!(copy.transform_override, original.transform_override);
        assert_eq!(copy.crop, original.crop);
        assert_eq!(copy.z_order, original.z_order);
        assert_eq!(mgr.get_source(new_id).unwrap().name, "Cam copy");
    }

    #[test]
    fn duplicate_scene_bindings_copies_items_with_own_source_ids() {
        // OBS "Duplicate Scene" parity: the copy arrives with its own item
        // instances and the same scene-item properties, so editing it never
        // reaches back into the source scene.
        let (mut mgr, scene, sid) = clipboard_fixture();
        let copy_scene = Uuid::new_v4();
        assert_eq!(mgr.duplicate_scene_bindings(scene, copy_scene), 1);

        assert_eq!(
            mgr.source_count_in_scene(scene),
            1,
            "the source scene keeps its single item"
        );
        let original = mgr.scene_sources(scene)[0].clone();
        let copy = mgr.scene_sources(copy_scene)[0].clone();
        assert_ne!(copy.source_id, sid, "the copy is its own source instance");
        assert_eq!(copy.scene_id, copy_scene);
        assert_eq!(copy.transform_override, original.transform_override);
        assert_eq!(copy.crop, original.crop);
        assert_eq!(copy.visible, original.visible);
        assert_eq!(copy.locked, original.locked);
        assert_eq!(copy.z_order, original.z_order);
        let source = mgr.get_source(copy.source_id).unwrap();
        assert_eq!(source.kind, SourceKind::Webcam);
        assert_eq!(source.name, "Cam copy");
        assert_eq!(source.transform, mgr.get_source(sid).unwrap().transform);

        // Editing the copy leaves the original scene's item alone.
        mgr.set_crop(copy.source_id, copy_scene, Crop::new(9, 9, 9, 9));
        assert_eq!(mgr.scene_sources(scene)[0].crop, original.crop);
    }

    #[test]
    fn duplicate_scene_bindings_is_undoable() {
        let (mut mgr, scene, _sid) = clipboard_fixture();
        let before = SceneState::new(mgr.current_collection());
        let copy_scene = Uuid::new_v4();
        mgr.duplicate_scene_bindings(scene, copy_scene);
        assert!(mgr.can_undo_paste());

        assert!(mgr.undo_paste());
        SceneState::new(mgr.current_collection()).assert_matches(&before);
        assert_eq!(mgr.source_count_in_scene(copy_scene), 0);
    }

    #[test]
    fn duplicate_scene_bindings_of_empty_scene_changes_nothing() {
        let mut mgr = SourceManager::new();
        assert_eq!(
            mgr.duplicate_scene_bindings(Uuid::new_v4(), Uuid::new_v4()),
            0
        );
        assert!(
            !mgr.can_undo_paste(),
            "copying an empty scene is not a change"
        );
    }

    #[test]
    fn without_undo_keeps_a_scene_copy_out_of_the_paste_history() {
        let (mut mgr, scene, sid) = clipboard_fixture();
        let copy_scene = Uuid::new_v4();
        mgr.without_undo(|sources| sources.duplicate_scene_bindings(scene, copy_scene));
        assert_eq!(mgr.source_count_in_scene(copy_scene), 1);
        assert!(!mgr.can_undo_paste(), "the compound owner records the step");
        assert_eq!(mgr.paste_undo_seq(), None);

        // Recording resumes after the scope, with a stamp the caller can order
        // against the other histories.
        let clipboard = mgr.copy_scene_item(sid, scene).unwrap();
        mgr.paste_scene_item(&clipboard, scene).unwrap();
        assert!(mgr.can_undo_paste());
        assert!(mgr.paste_undo_seq().is_some());
    }

    #[test]
    fn copy_scene_item_fails_for_unknown_binding() {
        let (mgr, _scene, _sid) = clipboard_fixture();
        assert!(mgr.copy_scene_item(Uuid::new_v4(), _scene).is_none());
        assert!(mgr.copy_scene_item(_sid, Uuid::new_v4()).is_none());
    }
}

#[cfg(test)]
mod composition_order_tests {
    use super::*;

    fn scene_with_three() -> (SourceManager, Uuid, [Uuid; 3]) {
        let mut manager = SourceManager::new();
        let scene = Uuid::new_v4();
        let back = manager.add_source(Source::new("Back".to_string(), SourceKind::Color));
        let middle = manager.add_source(Source::new("Middle".to_string(), SourceKind::Image));
        let front = manager.add_source(Source::new("Front".to_string(), SourceKind::Text));
        for id in [back, middle, front] {
            manager.bind_source(id, scene, None);
        }
        (manager, scene, [back, middle, front])
    }

    fn order(manager: &SourceManager, scene: Uuid) -> Vec<Uuid> {
        manager
            .scene_sources(scene)
            .into_iter()
            .map(|binding| binding.source_id)
            .collect()
    }

    fn z_values(manager: &SourceManager, scene: Uuid) -> Vec<i32> {
        manager
            .scene_sources(scene)
            .into_iter()
            .map(|binding| binding.z_order)
            .collect()
    }

    #[test]
    fn move_source_before_puts_a_layer_in_front_of_another() {
        let (mut manager, scene, [back, middle, front]) = scene_with_three();
        assert!(manager.move_source_before(front, scene, Some(back)));
        assert_eq!(order(&manager, scene), vec![front, back, middle]);
        assert_eq!(z_values(&manager, scene), vec![0, 1, 2]);
    }

    #[test]
    fn move_source_before_none_sends_the_layer_to_the_front() {
        let (mut manager, scene, [back, middle, front]) = scene_with_three();
        assert!(manager.move_source_before(back, scene, None));
        assert_eq!(order(&manager, scene), vec![middle, front, back]);
        assert_eq!(z_values(&manager, scene), vec![0, 1, 2]);
    }

    #[test]
    fn move_source_before_rejects_unknown_ids_and_the_same_item() {
        let (mut manager, scene, [back, middle, _front]) = scene_with_three();
        assert!(!manager.move_source_before(back, scene, Some(back)));
        assert!(!manager.move_source_before(Uuid::new_v4(), scene, Some(middle)));
        assert!(!manager.move_source_before(back, scene, Some(Uuid::new_v4())));
        assert!(!manager.move_source_before(back, Uuid::new_v4(), None));
        assert_eq!(
            order(&manager, scene),
            vec![back, middle, order(&manager, scene)[2]]
        );
    }
}
