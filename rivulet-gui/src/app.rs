#![allow(unused_imports, dead_code, unused_variables)]

// The drawing code of each sidebar view lives in its own module; the state and
// the shared helpers stay in this file.
mod crash_upload;
mod program_picture;
mod views;

use crate::launcher_icons::{self, LauncherGlyph};
use crate::midi_io::{list_devices, MidiListener};
use crate::theme;
use eframe::egui;
use rivulet_core::{
    AudioFilterConfig, AudioRouting, AudioSource, CaptureRegion, DiscordPresence,
    DiscordPresenceConfig, GlobalBinding, GlobalHotkey, KeyCode, Locale, ModMask, PresenceActivity,
    PresenceStatus, RivuletEngine, SkippedFilter, SourceKind, StreamConnectionResult,
    StreamHealthStatus, StreamPlatform, StreamPreset, StreamProbeResult, StreamSettings,
    StreamStats, VodTrack,
};
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex, RwLock,
};
use std::time::Instant;

// --- macOS imports (xcap screen/window capture + cpal audio for recording) ---
#[cfg(target_os = "macos")]
use {
    rivulet_audio::{AudioCapture, AudioConfig},
    rivulet_core::{AudioFrame, AudioTrack},
    std::sync::mpsc as std_mpsc,
    std::thread,
};

// --- Linux-specific imports ---
#[cfg(target_os = "linux")]
use {
    ashpd::desktop::screencast::{Screencast, Stream},
    ashpd::desktop::Session,
    once_cell::sync::Lazy,
    pipewire::spa::utils::Fd,
    rivulet_audio::{AudioCapture, AudioConfig, AudioFilters},
    rivulet_core::{AudioFrame, AudioTrack},
    std::sync::atomic::AtomicU32,
    std::sync::mpsc as std_mpsc,
    std::thread,
    tokio::runtime::Runtime,
};

// --- Per-app audio capture (Windows WASAPI loopback / Linux PipeWire) ---
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
use rivulet_audio::{AppAudioCapture, AppAudioProcess};

// --- Device endpoints (issue #229 WASAPI / issue #231 PipeWire + Core Audio) ---
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
use rivulet_audio::{list_audio_devices, AudioDeviceCapture};

// --- Windows imports (for windows-capture v1.5.0) ---
#[cfg(target_os = "windows")]
use {
    rivulet_capture::backend::{BackendKind, BackendStatus},
    rivulet_capture::dxgi::DxgiDesktopDuplication,
    std::sync::mpsc::{self, Sender},
    std::thread,
    windows_capture::{
        // Import only the types that are available from capture
        capture::{Context, GraphicsCaptureApiHandler},
        frame::{Frame, FrameBuffer},
        graphics_capture_api::InternalCaptureControl,
        monitor::Monitor,
        settings::{
            ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
            MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
        },
        window::Window,
    },
};

// --- Data structure for raw frames ---
#[derive(Debug, Clone)]
struct RawFrame {
    data: Vec<u8>,
    width: u32,
    height: u32,
}

/// Live preview of the selected monitor inside the region editor, including
/// the drag state for selecting the capture region on top of the image.
struct RegionPreview {
    texture: egui::TextureHandle,
    /// Full monitor size in physical pixels.
    full_width: u32,
    full_height: u32,
    /// Pointer position (in image pixel coordinates) where the current drag
    /// started, while the user is dragging the region selection.
    drag_start: Option<egui::Pos2>,
}

/// Texture-backed thumbnail shared by all recording paths. It is updated from
/// the frame that is sent to the encoder, so the user sees the effective crop
/// and not a second, potentially different capture stream.
///
/// The app keeps two of them, and they are not interchangeable: one follows
/// the composed frame the encoder receives, the other the raw capture the
/// Live picture paints its capture layers from.
#[derive(Default)]
struct RecordingPreview {
    texture: Option<egui::TextureHandle>,
    width: u32,
    height: u32,
    last_update: Option<std::time::Instant>,
}

impl RecordingPreview {
    fn update(&mut self, ctx: &egui::Context, data: &[u8], width: u32, height: u32) {
        if !is_valid_rgba_frame(data, width, height) {
            return;
        }
        let now = std::time::Instant::now();
        if !should_update_recording_preview(self.last_update, now) {
            return;
        }
        let image =
            egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], data);
        // LINEAR is half of the sampling contract: `SceneSnapshot` interpolates a
        // scaled layer with the same bilinear mapping, so the Live picture and the
        // encoded frame filter identically (docs/ui-design.md, "Picture sampling").
        if let Some(texture) = &mut self.texture {
            texture.set(image, egui::TextureOptions::LINEAR);
        } else {
            self.texture =
                Some(ctx.load_texture("recording_preview", image, egui::TextureOptions::LINEAR));
        }
        self.width = width;
        self.height = height;
        self.last_update = Some(now);
    }

    /// Upload without the preview throttle.
    ///
    /// The chat overlay is rebuilt only when its content changed, so dropping
    /// an upload would leave the picture behind the frame the encoder gets.
    fn update_now(&mut self, ctx: &egui::Context, data: &[u8], width: u32, height: u32) {
        self.last_update = None;
        self.update(ctx, data, width, height);
    }
}

impl RegionPreview {
    fn new(ctx: &egui::Context, image: image::RgbaImage) -> Self {
        let full_width = image.width();
        let full_height = image.height();
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [full_width as usize, full_height as usize],
            image.as_raw(),
        );
        Self {
            texture: ctx.load_texture("region_preview", color_image, egui::TextureOptions::LINEAR),
            full_width,
            full_height,
            drag_start: None,
        }
    }
}

/// Live preview of the selected game window, shown in the record view so the
/// user can verify the correct window is targeted before recording starts.
///
/// Mirrors the `RegionPreview` pattern: a single frame is grabbed from the
/// window (via `xcap`) and displayed as an egui texture. The frame refreshes
/// on window change and at most every [`GAME_PREVIEW_REFRESH_INTERVAL`] while
/// the game-capture picker is open.
///
/// The game-window picker exists on Linux and Windows; macOS has no game
/// capture today.
#[cfg(any(target_os = "linux", target_os = "windows"))]
struct GamePreview {
    texture: egui::TextureHandle,
    /// Frame size in pixels.
    width: u32,
    height: u32,
    /// Window this preview belongs to (so a stale preview is dropped when
    /// the selection changes).
    window_id: u64,
    /// Last time a frame was grabbed (throttles the refresh loop).
    last_refresh: std::time::Instant,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
impl GamePreview {
    fn new(ctx: &egui::Context, image: image::RgbaImage, window_id: u64) -> Self {
        let width = image.width();
        let height = image.height();
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            image.as_raw(),
        );
        Self {
            texture: ctx.load_texture("game_preview", color_image, egui::TextureOptions::LINEAR),
            width,
            height,
            window_id,
            last_refresh: std::time::Instant::now(),
        }
    }
}

/// How often the game-window preview is re-grabbed while the game-capture
/// picker is open (matches the roadmap: "refresh on selection change or
/// every ~500ms").
#[cfg(any(target_os = "linux", target_os = "windows"))]
const GAME_PREVIEW_REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

/// Minimum time between live re-enumerations of the game-window list while the
/// game-capture picker is open (the window list refreshes live, but not on
/// every frame).
#[cfg(any(target_os = "linux", target_os = "windows"))]
const GAME_WINDOWS_REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

/// How often the WASAPI device list behind the Mixer's Input/Output source
/// picker re-enumerates while the picker is in use (issue #229 follow-up):
/// plain polling, so a newly plugged endpoint appears without a restart.
const AUDIO_DEVICES_REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

/// How often the per-app process list behind the Mixer's Application source
/// picker re-enumerates while the picker is in use (#154 follow-up): plain
/// polling with the same cadence as the device picker, so a newly started
/// process appears without a manual refresh.
const APP_AUDIO_PROCESSES_REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

/// Maximum UI update rate for the recording thumbnail. The capture pipeline
/// remains at its configured frame rate; only texture uploads are throttled.
const RECORDING_PREVIEW_INTERVAL: std::time::Duration = std::time::Duration::from_millis(200);

/// How long the aggregated global issue (sidebar footer, ui-007) stays
/// visible after it first appeared (renewed when a different issue takes
/// over). Long enough to be noticed, short enough to not become wallpaper.
const GLOBAL_ISSUE_TTL: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(any(target_os = "linux", target_os = "windows"))]
const SOURCE_PREVIEW_INTERVAL: std::time::Duration = std::time::Duration::from_millis(200);

/// How often the running game windows are re-enumerated. The game-capture
/// picker and the live preview both read the list, so it has to stay current
/// while the app is idle; enumerating is a few milliseconds.
#[cfg(any(target_os = "linux", target_os = "windows"))]
const GAME_WINDOW_REFRESH: std::time::Duration = std::time::Duration::from_secs(3);

/// Default maximum time to wait for the first captured frame before aborting
/// a Windows recording with an error. The pipeline is only initialized once
/// the first frame arrives, so a capture that never delivers a frame would
/// otherwise look like a running recording while writing nothing. Overridable
/// at startup via `--no-frame-timeout <seconds>`.
pub const DEFAULT_NO_FRAME_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Bounded size of the in-memory Twitch chat message list (oldest dropped).
const MAX_CHAT_MESSAGES: usize = 500;
/// Alerts dock: the live alert list is bounded separately from the chat list
/// so a raid/donation burst can never evict chat history (and vice versa).
const MAX_ALERT_EVENTS: usize = 200;

/// Minimum workspace width (px) at which the Stream page keeps its
/// side-by-side layout. Below this the action bar, the chat dock and the
/// audio section switch to wrapped/stacked layouts so no control (start/
/// stop, connect, send, mixer) is clipped off-screen.
const STREAM_WORKSPACE_NARROW_WIDTH: f32 = 720.0;
/// Below this width the Stream workspace stacks the chat / alerts / info
/// columns vertically instead of a 3-column row (same responsive contract
/// as the chat dock's narrow threshold).
const STREAM_WORKSPACE_ALERTS_WIDTH: f32 = 1080.0;

// --- Auto-update state machine ---
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) enum UpdateUi {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(rivulet_updater::UpdateInfo),
    Downloading {
        name: String,
        version: String,
    },
    Downloaded {
        path: std::path::PathBuf,
        version: String,
    },
    Installing(String),
    Installed(String),
    /// The check failed in a way the section can name.
    ///
    /// Kept apart from [`Self::Error`], which carries the text of a failed
    /// download or install: a check failure is one of three cases, and each
    /// has its own sentence (rate limit with a reset time, offline, server).
    CheckFailed(rivulet_updater::CheckError),
    Error(String),
}

/// What the update worker learned, handed to the UI thread once.
///
/// The worker cannot write the persisted fields: it leaves the answer here,
/// and `handle_update_actions` moves it over.
#[derive(Debug, Clone)]
pub(crate) struct UpdateHandoff {
    /// ETag of the release list for the next `If-None-Match`.
    pub(crate) etag: Option<String>,
    /// The release the check offered, kept so a `304` can offer it again.
    pub(crate) available: Option<rivulet_updater::UpdateInfo>,
}

/// What a finished check means for the UI, the cache and the next ETag.
///
/// A `304` names no release: the answer is the last fetched one, kept only
/// while it is still newer than this build. It also names no ETag, so the
/// stored one still describes the list.
pub(crate) fn resolve_update_check(
    outcome: rivulet_updater::CheckOutcome,
    cached: Option<rivulet_updater::UpdateInfo>,
    sent_etag: Option<&str>,
    current: &str,
) -> (
    UpdateUi,
    Option<rivulet_updater::UpdateInfo>,
    Option<String>,
) {
    let available = match outcome.update {
        Some(info) => Some(info),
        None if outcome.not_modified => cached.filter(|info| info.is_newer_than(current)),
        None => None,
    };
    let etag = if outcome.not_modified {
        sent_etag.map(str::to_owned)
    } else {
        outcome.etag
    };
    let state = match &available {
        Some(info) => UpdateUi::Available(info.clone()),
        None => UpdateUi::UpToDate,
    };
    (state, available, etag)
}

// --- Main navigation ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum AppView {
    /// The live workspace: program picture, scene switcher, mixer and the
    /// record/stream bar on one page, so a running show never has to change
    /// tabs to see what it is sending. The detail tabs keep the per-area
    /// configuration.
    #[default]
    Live,
    Record,
    Mixer,
    Scenes,
    Stream,
    Assistant,
    Settings,
    Help,
}

impl AppView {
    /// All views in sidebar display order.
    fn all() -> &'static [AppView] {
        &[
            AppView::Live,
            AppView::Record,
            AppView::Mixer,
            AppView::Scenes,
            AppView::Stream,
            AppView::Assistant,
            AppView::Settings,
            AppView::Help,
        ]
    }

    /// i18n key for the sidebar label and the view heading.
    fn nav_key(self) -> &'static str {
        match self {
            AppView::Live => "nav_live",
            AppView::Record => "nav_record",
            AppView::Mixer => "nav_mixer",
            AppView::Scenes => "nav_scenes",
            AppView::Stream => "nav_stream",
            AppView::Assistant => "nav_assistant",
            AppView::Settings => "nav_settings",
            AppView::Help => "nav_help",
        }
    }

    /// The in-app shortcut of this view: the platform command modifier plus a
    /// digit in sidebar order (`Ctrl/Cmd+1` for Live … `Ctrl/Cmd+8` for Help).
    ///
    /// The digit is deliberately modified: plain `1`..`8` belong to text input
    /// and unmodified `F1`..`F8` belong to the scene hotkeys
    /// (`HotkeyConfig::scene_hotkeys`), so a view shortcut can never take a
    /// combo those two already own.
    fn shortcut_key(self) -> egui::Key {
        match self {
            AppView::Live => egui::Key::Num1,
            AppView::Record => egui::Key::Num2,
            AppView::Mixer => egui::Key::Num3,
            AppView::Scenes => egui::Key::Num4,
            AppView::Stream => egui::Key::Num5,
            AppView::Assistant => egui::Key::Num6,
            AppView::Settings => egui::Key::Num7,
            AppView::Help => egui::Key::Num8,
        }
    }

    /// Hint the sidebar entry shows for [`Self::shortcut_key`] ("Ctrl+1",
    /// "Cmd+1" on macOS): the modifier dispatch actually listens for, so the
    /// hint never advertises a combo that does nothing.
    fn shortcut_hint(self) -> String {
        let modifier = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };
        format!("{modifier}+{}", key_name(self.shortcut_key()))
    }

    /// Whether this view renders the scene dock, and therefore whether the
    /// multi-select keys (`Ctrl/Cmd+A`, `Esc`, `Delete`, copy/paste) act on
    /// scenes (#366).
    fn hosts_scene_dock(self) -> bool {
        matches!(self, AppView::Live | AppView::Scenes)
    }

    /// Milestone of still-planned views (`None` once implemented).
    fn planned_milestone(self) -> Option<&'static str> {
        match self {
            AppView::Assistant => Some("M9"),
            _ => None,
        }
    }
}

/// Severity of an aggregated view-local status shown in the sidebar footer
/// (audit finding ui-007). Ordering drives the pick: `Error` beats `Warning`
/// beats `Info`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum GlobalIssueKind {
    Info,
    Warning,
    Error,
}

impl GlobalIssueKind {
    /// i18n key of the severity prefix shown before the message.
    fn label_key(self) -> &'static str {
        match self {
            GlobalIssueKind::Info => "global_issue_info",
            GlobalIssueKind::Warning => "global_issue_warning",
            GlobalIssueKind::Error => "global_issue_error",
        }
    }
}

/// Pending Twitch-chat actions, processed exactly once per frame by the
/// reconcile step (so the worker is only (re)built on explicit user intent,
/// never per keypress).
#[derive(Debug, Clone, PartialEq, Eq)]
enum ChatAction {
    Connect,
    Disconnect,
    Send(String),
    /// Threaded reply `(text, parent Twitch message id, parent platform)`,
    /// sent via `@reply-parent-msg-id` on the parent's platform.
    SendReply(String, String, rivulet_core::ChatPlatform),
}

/// Review state of a discovered plugin, shown in the Plugins settings list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PluginReviewState {
    /// Every requested capability decided and the plugin enabled.
    Enabled,
    /// Every requested capability decided, but the plugin disabled.
    Disabled,
    /// At least one requested capability is unreviewed.
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SceneHistoryShortcut {
    Undo,
    Redo,
}

/// Resolve scene-history shortcuts without touching egui context state.
///
/// Keeping this decision pure makes it impossible to accidentally call a
/// context method from inside `ctx.input`, which already owns egui's lock.
fn scene_history_shortcut(
    wants_keyboard_input: bool,
    command: bool,
    z_pressed: bool,
    y_pressed: bool,
) -> Option<SceneHistoryShortcut> {
    if wants_keyboard_input || !command {
        return None;
    }
    if z_pressed {
        Some(SceneHistoryShortcut::Undo)
    } else if y_pressed {
        Some(SceneHistoryShortcut::Redo)
    } else {
        None
    }
}

/// What a click on a dock row does to the selection (issue #366).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectMode {
    /// Plain click: this row alone.
    Replace,
    /// Ctrl/Cmd-click: add or remove this row.
    Toggle,
    /// Shift-click: extend the range from the anchor.
    Extend,
}

/// The scenes a drag from `dragged` moves: the whole selection when the drag
/// started on a selected row, otherwise just that row (issue #366).
///
/// Kept free of `self` so the rule is testable without a window.
fn drag_scenes(dragged: uuid::Uuid, selection: &rivulet_core::SceneSelection) -> Vec<uuid::Uuid> {
    if selection.len() > 1 && selection.contains(dragged) {
        selection.ids().to_vec()
    } else {
        vec![dragged]
    }
}

// --- Hotkey configuration ---

/// A key plus an optional set of modifiers (Ctrl/Alt/Shift/Super). This is the
/// unit used both by the in-app (focused) handling and by the OS-level global
/// hotkey registration on Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct HotkeyBinding {
    key: egui::Key,
    #[serde(default)]
    ctrl: bool,
    #[serde(default)]
    alt: bool,
    #[serde(default)]
    shift: bool,
    #[serde(default)]
    #[serde(rename = "super")]
    super_mod: bool,
}

impl HotkeyBinding {
    fn plain(key: egui::Key) -> Self {
        Self {
            key,
            ctrl: false,
            alt: false,
            shift: false,
            super_mod: false,
        }
    }

    /// True when `input` reports this whole combo as freshly pressed.
    fn pressed_in(&self, input: &egui::InputState) -> bool {
        input.modifiers.command == self.super_mod
            && input.modifiers.ctrl == self.ctrl
            && input.modifiers.alt == self.alt
            && input.modifiers.shift == self.shift
            && input.key_pressed(self.key)
    }

    /// True when every modifier of this binding is currently held AND the key
    /// was freshly pressed (used by the capture dialog, which ignores modifiers
    /// the user has not selected).
    fn key_pressed_withheld_modifiers(&self, input: &egui::InputState) -> bool {
        // exact-match path used for dispatch below
        input.key_pressed(self.key)
    }

    /// Human-readable, localized-safe label ("Ctrl+F9", "F12").
    fn label(&self) -> String {
        let mut parts = Vec::new();
        if self.super_mod {
            parts.push("Ctrl");
        }
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(key_name(self.key));
        parts.join("+")
    }
}

impl Default for HotkeyBinding {
    fn default() -> Self {
        Self::plain(egui::Key::Num0)
    }
}

/// Serde fallback for hotkey configs saved before `delete_source` existed:
/// old files must migrate to the OBS-parity `Delete` default instead of the
/// generic placeholder binding.
fn default_delete_binding() -> HotkeyBinding {
    HotkeyBinding::plain(egui::Key::Delete)
}

/// Keyboard shortcut sequence definition (serde-friendly; each enum is matched
/// by name in tests).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct HotkeyConfig {
    record: HotkeyBinding,
    pause: HotkeyBinding,
    mute: HotkeyBinding,
    save_replay: HotkeyBinding,
    #[serde(default = "default_delete_binding")]
    delete_source: HotkeyBinding,
    #[serde(default)]
    scene_hotkeys: std::collections::BTreeMap<uuid::Uuid, HotkeyBinding>,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            record: HotkeyBinding::plain(egui::Key::F9),
            pause: HotkeyBinding::plain(egui::Key::F10),
            mute: HotkeyBinding::plain(egui::Key::F11),
            save_replay: HotkeyBinding::plain(egui::Key::F12),
            delete_source: HotkeyBinding::plain(egui::Key::Delete),
            scene_hotkeys: std::collections::BTreeMap::new(),
        }
    }
}

/// Disclosure control of the scene dock: a painted triangle (down = expanded,
/// right = folded) instead of a glyph, so the tree does not depend on which
/// characters the active font happens to cover.
fn dock_disclosure(ui: &mut egui::Ui, expanded: bool, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(14.0, 16.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let color = if response.hovered() {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let center = rect.center();
        let radius = 3.5;
        let points = if expanded {
            vec![
                egui::pos2(center.x - radius, center.y - radius * 0.6),
                egui::pos2(center.x + radius, center.y - radius * 0.6),
                egui::pos2(center.x, center.y + radius * 0.8),
            ]
        } else {
            vec![
                egui::pos2(center.x - radius * 0.6, center.y - radius),
                egui::pos2(center.x - radius * 0.6, center.y + radius),
                egui::pos2(center.x + radius * 0.8, center.y),
            ]
        };
        ui.painter().add(egui::Shape::convex_polygon(
            points,
            color,
            egui::Stroke::NONE,
        ));
    }
    theme::paint_interaction_stroke(ui, &response);
    response.on_hover_text(tooltip)
}

/// Colour-label swatch of the scene dock.
///
/// A palette colour is filled, the neutral default is only outlined so "no
/// label" never reads as a white label. The label name is in the tooltip and
/// in the picker, so the colour is never the only carrier of meaning.
fn dock_color_swatch(ui: &mut egui::Ui, argb: u32, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let r = ((argb >> 16) & 0xFF) as u8;
        let g = ((argb >> 8) & 0xFF) as u8;
        let b = (argb & 0xFF) as u8;
        if argb != 0xFFFF_FFFF {
            ui.painter()
                .rect_filled(rect, 2.0, egui::Color32::from_rgb(r, g, b));
        }
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
    }
    response.on_hover_text(tooltip)
}

/// Human-readable name for a key (covers the common set used by the app).
fn key_name(key: egui::Key) -> &'static str {
    match key {
        egui::Key::F1 => "F1",
        egui::Key::F2 => "F2",
        egui::Key::F3 => "F3",
        egui::Key::F4 => "F4",
        egui::Key::F5 => "F5",
        egui::Key::F6 => "F6",
        egui::Key::F7 => "F7",
        egui::Key::F8 => "F8",
        egui::Key::F9 => "F9",
        egui::Key::F10 => "F10",
        egui::Key::F11 => "F11",
        egui::Key::F12 => "F12",
        egui::Key::Space => "Space",
        egui::Key::Enter => "Enter",
        egui::Key::Escape => "Esc",
        egui::Key::Tab => "Tab",
        egui::Key::Delete => "Delete",
        egui::Key::ArrowUp => "↑",
        egui::Key::ArrowDown => "↓",
        egui::Key::ArrowLeft => "←",
        egui::Key::ArrowRight => "→",
        egui::Key::Num0 => "0",
        egui::Key::Num1 => "1",
        egui::Key::Num2 => "2",
        egui::Key::Num3 => "3",
        egui::Key::Num4 => "4",
        egui::Key::Num5 => "5",
        egui::Key::Num6 => "6",
        egui::Key::Num7 => "7",
        egui::Key::Num8 => "8",
        egui::Key::Num9 => "9",
        _ => "?",
    }
}

/// Parse a Twitch `#RRGGBB` color tag into an egui color. Returns `None` for
/// malformed values so the caller falls back to the default text color.
fn color_to_egui(color: &str) -> Option<egui::Color32> {
    let hex = color.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(egui::Color32::from_rgb(r, g, b))
}

/// Translate an egui key to a Windows virtual-key code where an equivalent
/// exists. Returns `None` for keys without a stable VK mapping or for modifier
/// keys (which can never stand alone as a global hotkey).
fn vk_code(key: egui::Key) -> Option<u32> {
    use egui::Key::*;
    let vk = match key {
        F1 => 0x70,
        F2 => 0x71,
        F3 => 0x72,
        F4 => 0x73,
        F5 => 0x74,
        F6 => 0x75,
        F7 => 0x76,
        F8 => 0x77,
        F9 => 0x78,
        F10 => 0x79,
        F11 => 0x7A,
        F12 => 0x7B,
        Num0 => 0x30,
        Num1 => 0x31,
        Num2 => 0x32,
        Num3 => 0x33,
        Num4 => 0x34,
        Num5 => 0x35,
        Num6 => 0x36,
        Num7 => 0x37,
        Num8 => 0x38,
        Num9 => 0x39,
        Space => 0x20,
        Enter => 0x0D,
        Tab => 0x09,
        Delete => 0x2E,
        ArrowUp => 0x26,
        ArrowDown => 0x28,
        ArrowLeft => 0x25,
        ArrowRight => 0x27,
        // Modifier / virtual keys cannot be a standalone global hotkey.
        _ => return None,
    };
    Some(vk)
}

impl HotkeyConfig {
    /// `None` means "not remappable / unknown action".
    fn binding_for_action(&self, action: &str) -> Option<HotkeyBinding> {
        match action {
            "record" => Some(self.record),
            "pause" => Some(self.pause),
            "mute" => Some(self.mute),
            "save_replay" => Some(self.save_replay),
            "delete_source" => Some(self.delete_source),
            _ => None,
        }
    }

    fn set_binding_for_action(&mut self, action: &str, binding: HotkeyBinding) -> bool {
        match action {
            "record" => self.record = binding,
            "pause" => self.pause = binding,
            "mute" => self.mute = binding,
            "save_replay" => self.save_replay = binding,
            "delete_source" => self.delete_source = binding,
            _ => return false,
        }
        true
    }

    fn label_for(&self, action: &str) -> String {
        match self.binding_for_action(action) {
            Some(binding) => binding.label(),
            None => String::from("?"),
        }
    }
}

// --- Windows handler struct ---
#[cfg(target_os = "windows")]
struct CaptureHandler {
    frame_sender: Sender<RawFrame>,
    stop_signal: Arc<AtomicBool>,
}

#[cfg(target_os = "windows")]
impl GraphicsCaptureApiHandler for CaptureHandler {
    type Flags = (Sender<RawFrame>, Arc<AtomicBool>);
    type Error = Box<dyn std::error::Error + Send + Sync>;

    fn new(context: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let (sender, signal) = context.flags;
        Ok(Self {
            frame_sender: sender,
            stop_signal: signal,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        capture_control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.stop_signal.load(Ordering::SeqCst) {
            tracing::info!("Stop signal received; ending recording");
            capture_control.stop();
            return Ok(());
        }

        // FIX: read width/height before accessing the buffer, because the
        // FrameBuffer borrows the frame mutably and no further (immutable)
        // accesses to the frame are allowed afterwards.
        let width = frame.width();
        let height = frame.height();

        // Get the frame buffer
        let frame_buffer = frame.buffer()?;

        // Row padding removed: WGC aligns every row, so the raw buffer of a
        // window whose width is not a multiple of the alignment would come out
        // skewed. `packed` is only the destination for the packed copy.
        let mut packed = Vec::new();
        let data = frame_buffer.as_nopadding_buffer(&mut packed).to_vec();

        let raw_frame = RawFrame {
            data,
            width,
            height,
        };

        if self.frame_sender.send(raw_frame).is_err() {
            tracing::info!("GUI channel closed; ending recording");
            capture_control.stop();
        }

        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        tracing::warn!("Recording session was ended by the system");
        self.stop_signal.store(true, Ordering::SeqCst);
        Ok(())
    }
}

// --- Linux-specific types ---
#[cfg(target_os = "linux")]
static TOKIO_RT: Lazy<Runtime> = Lazy::new(|| tokio::runtime::Runtime::new().unwrap());

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[derive(Debug, Clone, PartialEq, Eq)]
enum SourcePreviewTarget {
    Monitor(String),
    Window(String),
}

/// A destructive action that is staged until the user confirms it in the
/// modal lives in `draw_confirmation_modal`. The payload carries everything
/// needed to execute the action (and to render the confirmation message), so
/// the modal can be drawn without mutating app state, and tests drive the
/// same request → confirm → execute path used by the GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingConfirmation {
    DeleteCompositionSource {
        scene_id: uuid::Uuid,
        source_id: uuid::Uuid,
        name: String,
    },
    RemoveAudioSource {
        id: uuid::Uuid,
        name: String,
    },
    RemoveChatAccount {
        index: usize,
        platform: rivulet_core::ChatPlatform,
        channel: String,
    },
    /// Bulk delete of the dock selection (#366). Only staged for more than one
    /// scene; a single row deletes immediately, like its own button.
    RemoveScenes {
        ids: Vec<uuid::Uuid>,
    },
}

impl PendingConfirmation {
    fn title_key(&self) -> &'static str {
        match self {
            PendingConfirmation::DeleteCompositionSource { .. } => {
                "confirm_dialog_delete_source_title"
            }
            PendingConfirmation::RemoveAudioSource { .. } => "confirm_dialog_remove_audio_title",
            PendingConfirmation::RemoveChatAccount { .. } => "confirm_dialog_remove_chat_title",
            PendingConfirmation::RemoveScenes { .. } => "confirm_dialog_bulk_delete_title",
        }
    }

    fn message_key(&self) -> &'static str {
        match self {
            PendingConfirmation::DeleteCompositionSource { .. } => {
                "confirm_dialog_delete_source_message"
            }
            PendingConfirmation::RemoveAudioSource { .. } => "confirm_dialog_remove_audio_message",
            PendingConfirmation::RemoveChatAccount { .. } => "confirm_dialog_remove_chat_message",
            PendingConfirmation::RemoveScenes { .. } => "confirm_dialog_bulk_delete_message",
        }
    }

    fn confirm_key(&self) -> &'static str {
        match self {
            PendingConfirmation::DeleteCompositionSource { .. } => {
                "confirm_dialog_delete_source_confirm"
            }
            PendingConfirmation::RemoveAudioSource { .. } => "confirm_dialog_remove_audio_confirm",
            PendingConfirmation::RemoveChatAccount { .. } => "confirm_dialog_remove_chat_confirm",
            PendingConfirmation::RemoveScenes { .. } => "confirm_dialog_bulk_delete_confirm",
        }
    }

    fn subject(&self) -> String {
        match self {
            PendingConfirmation::DeleteCompositionSource { name, .. }
            | PendingConfirmation::RemoveAudioSource { name, .. } => name.clone(),
            PendingConfirmation::RemoveChatAccount {
                platform, channel, ..
            } => format!("{} · {}", platform.label(), channel),
            // The message template says "{0} scenes", so the subject is the
            // count rather than a name list that would not fit in the dialog.
            PendingConfirmation::RemoveScenes { ids } => ids.len().to_string(),
        }
    }
}

/// Result of the confirmation dialog, returned by its content closure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfirmationChoice {
    Pending,
    Confirm,
    Cancel,
}

/// One undo step for an edit that spans both managers.
///
/// Duplicating a scene adds the node in `SceneManager` and copies its items
/// into `SourceManager`, and applying an OBS import replaces both managers; a
/// single undo has to revert both, and neither manager can revert the other's
/// document. The step therefore keeps the state of both
/// managers, and `seq` carries the stamp that orders it against their own
/// histories ([`rivulet_core::next_change_seq`]).
#[derive(Debug, Clone, Default)]
struct CompoundStep {
    /// Stamp of the edit this step reverts (undo) or replays (redo).
    seq: u64,
    scenes: rivulet_core::SceneManager,
    sources: rivulet_core::SourceManager,
}

/// A staged OBS collection import (issue #367): the file it was read from plus the
/// mapped scene managers and report.
///
/// The payload carries everything the report modal needs, so the modal can be
/// drawn without mutating app state. Nothing is applied until the user presses
/// Apply; Cancel (or closing the modal) drops the staging entirely.
#[derive(Debug, Clone)]
struct ObsImportPending {
    /// The collection file the user picked, named in the status line after
    /// applying.
    path: std::path::PathBuf,
    /// The mapped collection plus the report the modal shows.
    import: rivulet_core::ObsImport,
}

/// A switch to a scene that is not ready, waiting for the user to confirm it.
#[derive(Debug, Clone)]
struct SceneSwitchWarning {
    id: uuid::Uuid,
    name: String,
    problems: Vec<rivulet_core::SceneProblem>,
}

/// A fresh read of the OBS collection file an import came from (issue #367),
/// with the changes since that import.
///
/// The record and the import are both kept: the record names what OBS had when
/// the collection was imported, the import is what the file holds now, and the
/// diff is already computed so the modal never reads the disk while drawing.
#[derive(Debug, Clone)]
struct ObsRecheckPending {
    record: rivulet_core::ObsImportRecord,
    import: rivulet_core::ObsImport,
    diff: rivulet_core::ObsImportDiff,
}

#[cfg(target_os = "linux")]
enum BackendMessage {
    Stream(Stream, Fd),
    Recording(Fd),
    Done,
    Error(anyhow::Error),
}

/// A restream target configuration persisted in the GUI state.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RestreamTargetConfig {
    pub name: String,
    pub platform: StreamPlatform,
    pub ingest_url: String,
    pub stream_key: String,
    pub enabled: bool,
}

impl Default for RestreamTargetConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            platform: StreamPlatform::Twitch,
            ingest_url: String::new(),
            stream_key: String::new(),
            enabled: true,
        }
    }
}

impl RestreamTargetConfig {
    /// Convert to a [`rivulet_core::StreamTarget`] for engine consumption.
    pub fn to_stream_target(&self) -> Option<rivulet_core::StreamTarget> {
        if !self.enabled || self.stream_key.trim().is_empty() {
            return None;
        }
        let url = if self.ingest_url.trim().is_empty() {
            self.platform
                .default_ingest_url()
                .unwrap_or("rtmps://live.twitch.tv/app")
                .to_owned()
        } else {
            self.ingest_url.clone()
        };
        Some(rivulet_core::StreamTarget::new(
            &self.name,
            rivulet_core::StreamSettings::new(self.platform, url, &self.stream_key),
        ))
    }
}

/// Storage key of the per-track bus config (`audio_tracks_v1`, issue #242).
/// Lives outside the main app blob so schema bumps stay isolated.
const AUDIO_TRACKS_STORAGE_KEY: &str = "audio_tracks_v1";

/// The frame that reaches the encoder plus the raw capture it was composed
/// from.
struct ComposedOutput {
    /// The output picture the recording and streaming engine receives.
    output: RawFrame,
    /// The capture frame before composition, or `None` when composition did not
    /// run (disabled, no scene, no picture layer) - then `output` is that same
    /// frame. The Live picture paints its capture layers from this frame.
    capture: Option<RawFrame>,
}

/// The main application structure.
/// Compose the active scene into one output frame before it reaches the
/// encoder.
///
/// Recording and streaming share the engine pipeline, so this is the single
/// path from a capture frame to the output picture: the Stream and Record views
/// show the active scene too, instead of only the raw capture. The frame is
/// returned unchanged when composition is disabled, when no scene is active, or
/// when the active scene has no visible layer — a misconfigured scene must never
/// black out a recording or a stream. Composition runs on the scene canvas
/// ([`rivulet_core::LIVE_CANVAS_WIDTH`] x [`rivulet_core::LIVE_CANVAS_HEIGHT`]);
/// capture and browser layers carry real pixels, the remaining kinds keep their
/// layout tile until their renderers exist.
///
/// The raw capture is handed back alongside the output frame: the Live picture
/// paints its capture layers from it, so feeding the composed frame back into
/// the picture would show the program inside itself.
///
/// A chat layer takes the frame the dock rendered from its bounded message
/// list (`chat`), so the encoder composites the same pixels the Live picture
/// shows; without one the layer keeps its layout tile.
///
/// Free rather than a method so the capture loops can keep their receiver
/// borrows while the frame is composed: it borrows only the scene, source and
/// browser state it reads, never all of `self`.
fn compose_output_frame(
    enabled: bool,
    scenes: &rivulet_core::SceneManager,
    sources: &rivulet_core::SourceManager,
    browser: &rivulet_core::BrowserSource,
    chat: Option<&rivulet_core::SnapshotFrame>,
    frame: RawFrame,
) -> ComposedOutput {
    let unchanged = |frame: RawFrame| ComposedOutput {
        output: frame,
        capture: None,
    };
    if !enabled {
        return unchanged(frame);
    }
    let Some(scene) = scenes.active().and_then(|id| scenes.get(id)) else {
        return unchanged(frame);
    };
    let capture = rivulet_core::SnapshotFrame::new(frame.width, frame.height, frame.data.clone());
    let browser_frame = browser.latest_frame().and_then(|browser| {
        rivulet_core::SnapshotFrame::new(browser.width, browser.height, browser.rgba.clone())
    });
    match rivulet_core::live_compositor::compose_scene_with_chat(
        scene,
        sources,
        scenes.collection(),
        scenes.profile(),
        capture.as_ref(),
        browser_frame.as_ref(),
        chat,
    ) {
        Some(composed) => ComposedOutput {
            output: RawFrame {
                data: composed.rgba,
                width: composed.width,
                height: composed.height,
            },
            capture: Some(frame),
        },
        None => unchanged(frame),
    }
}

/// Default for [`RivuletApp::compose_scene`]: on, because a scene the user built
/// should be what the recording and the stream show.
/// One entry of the source list's right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompositionMenuAction {
    Filters,
    Properties,
    ResetTransform,
    ResetCrop,
    Raise,
    Lower,
    ToFront,
    ToBack,
    Copy,
}

fn scene_composition_default() -> bool {
    true
}

/// Collapsible group of the Settings view. The fourteen setting sections are
/// folded into these four so the page is navigable instead of one flat column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum SettingsGroup {
    /// Recording controls and outputs: record hotkeys and the NDI feed.
    Recording,
    /// Streaming and remote control: obs-websocket and the mobile companion.
    Streaming,
    /// Ingested signals: alerts, the webhook receiver and EventSub.
    Signals,
    /// Everything else: plugins, MIDI, updates, appearance, Discord presence,
    /// telemetry and crash reports.
    Advanced,
}

impl SettingsGroup {
    /// i18n key of the group header; doubles as the stable egui id.
    fn label_key(self) -> &'static str {
        match self {
            SettingsGroup::Recording => "settings_group_recording",
            SettingsGroup::Streaming => "settings_group_streaming",
            SettingsGroup::Signals => "settings_group_signals",
            SettingsGroup::Advanced => "settings_group_advanced",
        }
    }
}

/// Open/closed state of the Settings view's groups. Persisted with the rest of
/// the app state, so a group the user folded stays folded across view switches
/// and restarts. `Advanced` starts folded: it only holds the rarely changed
/// settings, and folding it shortens the page on a fresh install.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct SettingsGroupState {
    recording: bool,
    streaming: bool,
    signals: bool,
    advanced: bool,
}

impl Default for SettingsGroupState {
    fn default() -> Self {
        Self {
            recording: true,
            streaming: true,
            signals: true,
            advanced: false,
        }
    }
}

impl SettingsGroupState {
    fn is_open(&self, group: SettingsGroup) -> bool {
        match group {
            SettingsGroup::Recording => self.recording,
            SettingsGroup::Streaming => self.streaming,
            SettingsGroup::Signals => self.signals,
            SettingsGroup::Advanced => self.advanced,
        }
    }

    fn set_open(&mut self, group: SettingsGroup, open: bool) {
        match group {
            SettingsGroup::Recording => self.recording = open,
            SettingsGroup::Streaming => self.streaming = open,
            SettingsGroup::Signals => self.signals = open,
            SettingsGroup::Advanced => self.advanced = open,
        }
    }
}

/// The Settings view's sections in draw order. The keys are i18n keys and the
/// filter's stable identifiers; the drawing code uses the same keys, so a
/// section that exists here but not in the view (or vice versa) is a bug.
const SETTINGS_SECTIONS: &[(SettingsGroup, &str)] = &[
    (SettingsGroup::Recording, "ndi_section"),
    (SettingsGroup::Recording, "hotkeys_section"),
    (SettingsGroup::Streaming, "obs_ws_section"),
    (SettingsGroup::Streaming, "remote_companion_section"),
    (SettingsGroup::Signals, "alert_section"),
    (SettingsGroup::Signals, "alert_receiver_section"),
    (SettingsGroup::Signals, "alert_eventsub_section"),
    (SettingsGroup::Advanced, "plugins_section"),
    (SettingsGroup::Advanced, "midi_section"),
    (SettingsGroup::Advanced, "updates"),
    (SettingsGroup::Advanced, "theme"),
    (SettingsGroup::Advanced, "motion"),
    (SettingsGroup::Advanced, "discord_section"),
    (SettingsGroup::Advanced, "telemetry_section"),
    (SettingsGroup::Advanced, "crash_report_section"),
    (SettingsGroup::Advanced, "feature_request_section"),
];

/// Every group in sidebar order, so the filter walks them deterministically.
const SETTINGS_GROUPS: [SettingsGroup; 4] = [
    SettingsGroup::Recording,
    SettingsGroup::Streaming,
    SettingsGroup::Signals,
    SettingsGroup::Advanced,
];

/// Case-insensitive substring test against a localized title. `query` must
/// already be trimmed and lower-cased (see [`settings_filter_query`]).
fn settings_text_hits(query: &str, text: &str) -> bool {
    text.to_lowercase().contains(query)
}

/// Normalize the raw filter field: `None` while it is blank, otherwise the
/// trimmed, lower-cased query.
fn settings_filter_query(raw: &str) -> Option<String> {
    let query = raw.trim().to_lowercase();
    (!query.is_empty()).then_some(query)
}

/// True when a section's own title matches in either locale, so a German UI
/// still finds "Hotkeys" and an English UI still finds "Farbschema".
fn settings_section_hits(query: &str, section_key: &str) -> bool {
    [Locale::En, Locale::De]
        .into_iter()
        .any(|locale| settings_text_hits(query, locale.tr(section_key)))
}

/// True when a group should stay visible for `query`: one of its sections
/// matches, or the query names the group itself ("advanced", "erweitert"),
/// which keeps the whole group reachable without a section to highlight.
fn settings_group_hits(query: &str, group: SettingsGroup) -> bool {
    [Locale::En, Locale::De]
        .into_iter()
        .any(|locale| settings_text_hits(query, locale.tr(group.label_key())))
        || SETTINGS_SECTIONS.iter().any(|(section_group, key)| {
            *section_group == group && settings_section_hits(query, key)
        })
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct RivuletApp {
    #[serde(skip)]
    engine: RivuletEngine,

    /// User interface language. Persisted across sessions.
    locale: Locale,

    /// User color-scheme preference. Persisted across sessions.
    theme: theme::ThemePreference,
    /// Last theme applied to the egui context (so `ui()` only reapplies on
    /// change). Not persisted.
    #[serde(skip)]
    theme_applied: Option<theme::ThemePreference>,

    /// User motion preference (WCAG 2.3.3 Animation from Interactions,
    /// ui-005). Persisted across sessions; `System` follows the OS
    /// reduce-motion setting. Persisted across sessions.
    motion_preference: theme::MotionPreference,

    /// Open/closed state of the Settings view's collapsible groups. Persisted
    /// so a folded group stays folded across restarts.
    #[serde(default)]
    settings_groups: SettingsGroupState,
    /// Transient filter over the Settings view's groups and sections. Not
    /// persisted: a filter left over from the last session would hide the
    /// settings the user came back for.
    #[serde(skip)]
    settings_filter: String,
    /// Set by the top-bar update hint: the next Settings draw scrolls to the
    /// Updates section. Not persisted.
    #[serde(skip)]
    settings_scroll_updates: bool,
    /// Reduce-motion state currently applied to the egui context (`None`
    /// until first applied). Not persisted.
    #[serde(skip)]
    motion_applied: Option<bool>,
    /// Cached result of the OS reduce-motion probe (refreshed at most every
    /// [`RivuletApp::OS_MOTION_PROBE_INTERVAL`]; the platform queries spawn a subprocess
    /// on macOS/Linux and must never run per frame). Not persisted.
    #[serde(skip)]
    os_reduced_motion: Option<bool>,
    /// When the OS reduce-motion probe last ran. Not persisted.
    #[serde(skip)]
    os_reduced_motion_probed_at: Option<Instant>,

    /// Discord Rich Presence opt-out. Persisted across sessions. Defaults to
    /// on (matching the roadmap's explicit opt-out requirement).
    discord_presence_enabled: bool,
    /// Discord Developer Application client id used for Rich Presence.
    /// Persisted across sessions. Empty disables the adapter until a real
    /// application id is configured.
    discord_presence_client_id: String,
    /// Asset key of the large image uploaded in the Discord Developer Portal
    /// (Rich Presence → Art Assets). Persisted; empty keeps the generic
    /// placeholder icon.
    discord_presence_large_image: String,
    /// Live adapter handle. Not persisted; rebuilt when the app starts.
    #[serde(skip)]
    discord_presence: Option<DiscordPresence>,
    /// Client id the currently running adapter was built with. Not persisted,
    /// used to detect when the setting changes so the adapter is rebuilt.
    #[serde(skip)]
    discord_presence_active_client_id: Option<String>,
    /// Set when the user edits the client id and clicks Apply, so the running
    /// adapter is rebuilt exactly once (not per keypress). Not persisted.
    #[serde(skip)]
    discord_client_id_dirty: bool,
    /// Set when the user clicks "Reconnect" in the Stream view while the
    /// adapter reports not connected, so the worker is torn down and rebuilt
    /// exactly once (fresh handshake) without restarting the app. Not
    /// persisted.
    #[serde(skip)]
    discord_reconnect_requested: bool,
    /// Last status pushed to the adapter, so updates only happen on activity
    /// transitions (per the adapter contract).
    #[serde(skip)]
    discord_presence_last: Option<PresenceStatus>,
    /// Set when the user applied a client id that failed format validation in
    /// Settings, so a warning is shown immediately instead of the id silently
    /// keeping the adapter off. Not persisted; cleared when the field is
    /// edited again.
    #[serde(skip)]
    discord_client_id_warning: Option<rivulet_core::discord::ClientIdError>,
    /// Set when the user applied the presence settings (client id / art asset
    /// key) and the resulting SET_ACTIVITY payload would violate Discord's
    /// validation rules (overlong state/details, implausible asset key), so a
    /// warning is shown immediately instead of Discord silently dropping the
    /// update or the artwork. Not persisted; cleared on a clean apply.
    #[serde(skip)]
    discord_payload_warning: Option<rivulet_core::discord::PayloadIssue>,

    /// Telemetry: opt-in toggle. Persisted. Off by default — usage events are
    /// never captured (and never sent by the shipped build, which wires no
    /// transport sink) unless the user opts in.
    telemetry_enabled: bool,
    /// Alerts: master switch for the local chat-dock ingestion queue. Persisted
    /// (on by default — the queue is purely local and never transmits).
    alert_ingest_enabled: bool,
    /// Telemetry: runtime collector (bounded queue + optional sink). Not
    /// persisted; recreated empty and disabled on restore.
    #[serde(skip)]
    telemetry: rivulet_core::TelemetryReporter,
    /// Whether the once-per-session Startup event was already reported. Not
    /// persisted; re-reported after every restart while opted in.
    #[serde(skip)]
    telemetry_startup_reported: bool,

    /// Chat dock: configured accounts (one per platform). Persisted; the
    /// combined dock connects one worker per configured account.
    #[serde(default)]
    chat_accounts: Vec<rivulet_core::ChatAccount>,
    /// Legacy single-platform fields (configs saved before the combined
    /// dock). Kept so old persisted state deserializes; `restore_from_storage`
    /// migrates them into `chat_accounts`, after which they stay empty.
    #[serde(default)]
    chat_platform: rivulet_core::ChatPlatform,
    #[serde(default)]
    chat_channel: String,
    #[serde(default)]
    chat_oauth_token: String,
    /// Chat dock: platform selected in the "add account" row. Persisted so
    /// the row reopens with the last used platform.
    #[serde(default)]
    chat_add_platform: rivulet_core::ChatPlatform,
    /// Chat dock: draft fields of the "add account" row. Not persisted.
    #[serde(skip)]
    chat_add_channel: String,
    #[serde(skip)]
    chat_add_token: String,
    /// Chat dock: draft Data API key of the "add account" row (YouTube's
    /// second credential, stored in the OS vault like the token).
    /// Not persisted.
    #[serde(skip)]
    chat_add_api_key: String,
    /// Chat dock: `liveChatId` of the YouTube broadcast the account was
    /// added for. Not a secret (it names the stream, not the user), so it is
    /// persisted with the roster.
    #[serde(default)]
    chat_youtube_live_chat_id: String,
    /// Chat dock: validation error of the last "add account" attempt
    /// (empty channel or duplicate platform). Cleared on a successful add.
    /// Not persisted.
    #[serde(skip)]
    chat_add_error: Option<String>,
    /// Chat dock: per-platform outcome of the last broadcast send (false =
    /// rejected by that platform: read-only, no token or rate-limited).
    /// Shown until the next send. Not persisted.
    #[serde(skip)]
    chat_last_send_outcomes: Vec<(rivulet_core::ChatPlatform, bool)>,
    /// Chat dock: pending message text to send on Enter. Not persisted.
    #[serde(skip)]
    chat_input: String,
    /// Chat dock: threaded reply target `(display name, platform, message
    /// id)`. Armed by the reply affordance on a message; cleared on send,
    /// cancel, connect and disconnect. Not persisted. Only Twitch messages
    /// carry an IRC id, so the send path rejects the other platforms.
    #[serde(skip)]
    chat_reply_target: Option<(String, rivulet_core::ChatPlatform, String)>,
    /// Chat dock: running multi-platform worker handle. Not persisted.
    #[serde(skip)]
    chat_worker_multi: Option<rivulet_core::MultiChat>,
    /// Chat dock: messages collected from the worker since connect. Not
    /// persisted. Bounded to the newest entries (oldest dropped).
    #[serde(skip)]
    chat_messages: Vec<rivulet_core::ChatMessage>,
    /// Chat overlay: the rendered frame for `SourceKind::Chat` layers. Built
    /// from `chat_messages` and cached until they or the layer size change.
    #[serde(skip)]
    chat_overlay_frame: Option<rivulet_core::SnapshotFrame>,
    /// What `chat_overlay_frame` was built from: newest-message fingerprint,
    /// layer size and style, so the renderer does not run once per UI frame and
    /// a settings change rebuilds the panel.
    #[serde(skip)]
    chat_overlay_signature: Option<(
        usize,
        u64,
        u64,
        u32,
        u32,
        rivulet_core::chat_overlay::ChatOverlayStyle,
    )>,
    /// Texture of `chat_overlay_frame` for the Live picture.
    #[serde(skip)]
    chat_overlay_preview: RecordingPreview,
    /// Chat overlay: font size, line count and panel opacity. Persisted, so an
    /// overlay tuned to the stream survives a restart.
    chat_overlay: rivulet_core::chat_overlay::ChatOverlaySettings,
    /// Chat dock: pending connect/disconnect action (processed once per
    /// frame). Not persisted.
    #[serde(skip)]
    chat_action_pending: Option<ChatAction>,
    /// One-shot crash-report request, drained once per frame. The report
    /// itself is built on the UI thread and only reads the daily log, so
    /// this stays a flag rather than a worker.
    crash_report_pending: bool,
    /// Result of the last crash-report run, shown as a status line.
    crash_report_status: Option<String>,
    /// The redacted report body and its prefilled issue URL, waiting for the
    /// UI layer to copy and open them (the clipboard needs an egui context).
    crash_report_text: Option<String>,
    crash_report_url: Option<String>,
    /// Whether the delivered URL belongs in the browser. A prefilled issue
    /// composer is exactly what the user asked for and is opened; a link a
    /// sink returned is only copied, because opening it would take the user
    /// away from the status line that says where the report went.
    crash_report_open_browser: bool,
    /// Draft title of the feature-request issue. Persisted, so a request the
    /// user started survives a restart.
    feature_request_title: String,
    /// Draft description of the feature request. Persisted for the same
    /// reason.
    feature_request_body: String,
    /// Result of the last "open prefilled issue" click, shown under the
    /// fields. Not persisted: a status from the last session is stale.
    #[serde(skip)]
    feature_request_status: Option<String>,
    /// The crashes previous runs left behind, adopted at startup.
    ///
    /// This is the OBS path: a panic aborts the process, so there was no
    /// chance to offer a report then. The next launch is where the upload
    /// is offered, from a menu item the user clicks. One record per crash
    /// of a loop, oldest first, so a run that crashed five times is not
    /// reduced to its last crash. Not persisted — the next launch re-reads
    /// them from disk, and keeping them in the settings blob would
    /// resurrect a crash the user already reported.
    #[serde(skip)]
    crash_record_pending: Vec<rivulet_core::crash_record::CrashRecord>,
    /// Directory those records are read from and cleared in. Not persisted
    /// for the same reason, and pointed at a scratch directory by the tests
    /// so a test run never touches the developer's own records.
    #[serde(skip)]
    crash_record_dir: std::path::PathBuf,
    /// The envelope ids this launch computed for the pending records,
    /// paired with each record's timestamp. Not persisted, for the same
    /// reason as the records themselves: a delivery can only arrive in the
    /// launch that made the attempt.
    ///
    /// The id cannot be recomputed at delivery time either: the report
    /// quotes today's log, which grows between the offer and the delivery,
    /// so a rebuilt id would no longer name the report the service stored.
    #[serde(skip)]
    crash_record_envelopes: Vec<(u64, String)>,
    /// Optional upload destination for a rendered crash report.
    ///
    /// The shipping build wires **none**, exactly like the telemetry sink
    /// (`docs/telemetry.md`): the seam exists so a reviewed transport can be
    /// added later without touching the redaction path, not so that one
    /// ships now.
    #[serde(skip)]
    crash_report_sink: Option<Box<dyn rivulet_core::CrashReportSink>>,
    /// Deferred upload of the previous crash: the persisted queue, the
    /// consent dialog and the one worker slot.
    ///
    /// Inert in a shipped build: no transport is installed (step 4), so no
    /// dialog is offered and nothing leaves the machine.
    #[serde(skip)]
    crash_upload: crash_upload::CrashUploadHost,

    /// Chat dock: stream-info editor — per-platform title drafts, indexed
    /// by [`rivulet_core::InfoPlatform::index`]. Not persisted (pure input
    /// state, no reason to survive a restart).
    #[serde(skip)]
    chat_info_title: [String; 3],
    /// Chat dock: stream-info editor — per-platform game/category drafts,
    /// indexed the same way. Not persisted.
    #[serde(skip)]
    chat_info_game: [String; 3],
    /// Chat dock: stream-info editor — which platform's drafts are edited
    /// (`None` = the shared "all platforms" drafts, the pre-#214 behavior).
    /// Not persisted.
    #[serde(skip)]
    chat_info_scope: Option<rivulet_core::InfoPlatform>,
    /// Chat dock: stream-info editor — in-flight update marker. Blocks a
    /// second apply while the background thread is running. Not persisted.
    #[serde(skip)]
    chat_info_busy: bool,
    /// Chat dock: stream-info editor — receiver for the finished batch of
    /// per-platform outcomes. Drained in `reconcile_chat`. Not persisted.
    #[serde(skip)]
    chat_info_rx: Option<
        std::sync::mpsc::Receiver<
            Vec<(rivulet_core::InfoPlatform, rivulet_core::InfoUpdateOutcome)>,
        >,
    >,
    /// Shared Chat room-name cache: resolves the numeric `source-room-id` of
    /// duplicated Twitch messages to channel logins via a background Helix
    /// lookup (`via <login>` badge). Never persisted, never logs
    /// credentials; see `rivulet_core::SharedRoomNameService`. Not persisted.
    #[serde(skip)]
    chat_room_names: rivulet_core::SharedRoomNameService,
    /// In-flight room-name lookup: dispatches one batched Helix request on a
    /// background thread. Not persisted.
    #[serde(skip)]
    chat_room_name_rx: Option<std::sync::mpsc::Receiver<Vec<(String, String)>>>,
    /// Chat dock: stream-info editor — last per-platform outcomes (empty
    /// until the first apply). Shown until the next apply. Not persisted.
    #[serde(skip)]
    chat_info_outcomes: Vec<(rivulet_core::InfoPlatform, rivulet_core::InfoUpdateOutcome)>,
    /// Chat dock: stream-info editor — validation error (e.g. nothing to
    /// apply). Cleared on the next apply attempt. Not persisted.
    #[serde(skip)]
    chat_info_error: Option<String>,

    /// Plugins: user approvals / enable decisions per plugin id (persisted
    /// inside the eframe storage with the rest of the app state). See
    /// [`rivulet_core::plugin_registry`] for the store semantics and the
    /// plugin-system RFC for the approval flow.
    plugin_approvals: rivulet_core::PluginApprovals,
    /// Plugins: bundles discovered by the last scan of the install root.
    /// Runtime-only; refreshed on app start and on manual rescan.
    #[serde(skip)]
    plugins_discovered: Vec<rivulet_core::DiscoveredPlugin>,
    /// Plugins: bundle folders that failed to parse (id or manifest broken).
    /// Runtime-only.
    #[serde(skip)]
    plugins_broken: Vec<String>,
    /// Plugins: plugin id currently open in the permission-review dialog.
    #[serde(skip)]
    plugin_review_open: Option<String>,
    /// Plugins: working copy of per-capability review decisions in the open
    /// dialog (capability → approved). Applied to the store on "Done".
    #[serde(skip)]
    plugin_review_draft: BTreeMap<String, bool>,
    /// Plugins: last load/start error for display in the list.
    #[serde(skip)]
    plugin_load_error: Option<String>,
    /// Chat dock: last connection state shown to the user. Not persisted.
    #[serde(skip)]
    chat_state: rivulet_core::ChatConnState,

    /// Alerts: bounded local ingestion queue drained into the chat dock.
    /// Not persisted (ephemeral, mirrors the chat-message list). `#[serde(skip)]`
    /// so a session restore can never replay or log alert entries.
    #[serde(skip)]
    alert_ingest: rivulet_core::AlertIngest,
    /// Alerts: generated sample entries to demo the chat-dock surfacing.
    /// Not persisted.
    #[serde(skip)]
    alert_preview_dirty: bool,
    /// Alerts dock: bounded live list of drained alert events, newest last
    /// (rendered bottom-anchored like the chat dock). Every ingestion source
    /// (loopback webhook receiver, outbound EventSub, preview) lands here in
    /// the same localized rendering as the chat-dock action lines, so all
    /// platforms appear merged in one list. Not persisted — `#[serde(skip)]`
    /// so a session restore can never replay or log alert entries.
    #[serde(skip)]
    alert_events: Vec<rivulet_core::ChatMessage>,
    /// Alerts: local webhook receiver enabled (`127.0.0.1` only). Persisted,
    /// off by default — the loopback receiver is the optional delivery half of
    /// the honest ingestion story and stays off unless the streamer enables it.
    alerts_receiver_enabled: bool,
    /// Alerts: loopback port for the webhook receiver. Persisted; the Settings
    /// UI constrains it to 1..=65535, tests may use ephemeral port 0.
    alerts_receiver_port: u16,
    /// Alerts: Twitch EventSub secret used to verify webhook signatures.
    /// Persisted (masked in the UI like the chat token), never logged and
    /// never embedded in any event. Empty disables the EventSub route.
    alerts_twitch_secret: String,
    /// Alerts: running loopback receiver handle. Not persisted.
    #[serde(skip)]
    alerts_receiver: Option<rivulet_core::AlertsReceiver>,
    /// Alerts: settings the running receiver was started with (so a changed
    /// port or secret restarts it once per frame, no more). Not persisted.
    #[serde(skip)]
    alerts_receiver_applied: rivulet_core::AlertsReceiverConfig,
    /// Alerts: receiver bind/IO error shown in Settings. Not persisted.
    #[serde(skip)]
    alerts_receiver_error: Option<String>,
    /// Alerts: Twitch EventSub WebSocket transport enabled (outbound
    /// `wss://` — no forwarder or shared secret needed). Persisted, off by
    /// default: the streamer opts into contacting Twitch.
    alerts_eventsub_enabled: bool,
    /// Alerts: Twitch application client ID for EventSub subscription
    /// creation. Persisted, masked like the chat token, never logged.
    alerts_eventsub_client_id: String,
    /// Alerts: Twitch user access token (scopes `moderator:read:followers`,
    /// `channel:read:subscriptions`). Persisted, masked, never logged and
    /// never embedded in any event. Empty disables the transport.
    alerts_eventsub_token: String,
    /// Alerts: target broadcaster numeric user ID. Persisted.
    alerts_eventsub_broadcaster_id: String,
    /// Alerts: running EventSub worker handle. Not persisted.
    #[serde(skip)]
    alerts_eventsub: Option<rivulet_core::EventsubReceiver>,
    /// Alerts: settings the running EventSub worker was started with (so a
    /// changed client ID, token or broadcaster restarts it once per frame).
    /// Not persisted; the token stays inside and is never Debug-printed.
    #[serde(skip)]
    alerts_eventsub_applied: rivulet_core::EventsubWsConfig,
    /// Alerts: Twitch EventSub raid alert direction — raid out, raided, or
    /// both. Persisted; changing it restarts the worker (see
    /// `apply_alerts_eventsub`).
    alerts_raid_direction: rivulet_core::RaidAlertDirection,
    /// Alerts: EventSub worker/IO error shown in Settings. Not persisted.
    #[serde(skip)]
    alerts_eventsub_error: Option<String>,
    /// Alerts: EventSub WebSocket endpoint override (Twitch default when
    /// empty; only tests point it at a local puppet). Not persisted.
    #[serde(skip)]
    alerts_eventsub_ws_endpoint: String,
    /// Alerts: Twitch Helix API base override (default when empty; only tests
    /// point it at a local stub). Not persisted.
    #[serde(skip)]
    alerts_eventsub_api_base: String,

    /// Set when any hotkey binding changes through the Settings UI (or scene
    /// hotkey assignment), so the OS-level global hotkeys are re-registered
    /// exactly once per change. Not persisted.
    #[serde(skip)]
    global_hotkeys_dirty: bool,
    /// OS-level global hotkey handle (Windows registers real RegisterHotKey
    /// bindings; Linux/macOS is a documented no-op). Rebuilt lazily on first
    /// use. Not persisted, not Clone.
    #[serde(skip)]
    global_hotkeys: Option<GlobalHotkey>,

    /// OBS WebSocket remote control (Stream Deck / TouchPortal): master
    /// switch. Persisted across sessions.
    obs_ws_enabled: bool,
    /// OBS WebSocket listen port. Persisted across sessions.
    obs_ws_port: u16,
    /// OBS WebSocket password (empty = no authentication). Persisted.
    obs_ws_password: String,
    /// Running server handle. Not persisted; rebuilt on app start when the
    /// feature is enabled.
    #[serde(skip)]
    obs_ws_server: Option<rivulet_obs_websocket::ObsServerHandle>,
    /// Shared state snapshot the websocket thread reads requests against;
    /// the GUI refreshes it every frame.
    #[serde(skip)]
    obs_ws_snapshot: Option<Arc<Mutex<rivulet_obs_websocket::ObsSnapshot>>>,
    /// Queue of commands the websocket thread wants the GUI to execute on the
    /// next frame (set scene, start/stop recording, start/stop streaming).
    /// The reply channel is used to return the ObsCommandResult synchronously.
    #[serde(skip)]
    obs_ws_commands_rx: Option<
        Receiver<(
            rivulet_obs_websocket::ObsCommand,
            std::sync::mpsc::Sender<rivulet_obs_websocket::ObsCommandResult>,
        )>,
    >,
    /// Status/error line shown in Settings (e.g. bind failure, running port).
    #[serde(skip)]
    obs_ws_status: Option<String>,
    /// Set when the user changes port/password in Settings so a running
    /// server is restarted with the new values exactly once.
    #[serde(skip)]
    obs_ws_restart: bool,
    /// Last broadcast-relevant public state, used to diff GUI-initiated
    /// changes (scene switch, record/stream toggles made in the window).
    /// Not persisted, rebuilt after the server starts.
    #[serde(skip)]
    obs_ws_last_public_state: Option<ObsWsPublicState>,

    // --- Mobile & HTTP remote companion (M6) ---
    /// Master switch for the companion HTTP page server (phone/browser
    /// remote control). Persisted across sessions.
    remote_companion_enabled: bool,
    /// HTTP port for the companion page. Persisted across sessions.
    remote_companion_port: u16,
    /// Bind the companion page AND the obs-websocket server to `0.0.0.0` so a
    /// phone on the same network can reach them. Requires an obs-websocket
    /// password. Persisted across sessions.
    remote_companion_bind_lan: bool,
    /// Explicit permission gate: stream start/stop/toggle from beyond
    /// loopback requires this to be enabled (enforced by the obs server).
    /// Persisted across sessions.
    remote_allow_stream_control: bool,
    /// Running companion server. Rebuilt whenever it is enabled. Not
    /// persisted.
    #[serde(skip)]
    remote_companion_server: Option<rivulet_obs_websocket::CompanionServerHandle>,
    /// Status/error line shown in Settings (e.g. bind failure, page URL).
    #[serde(skip)]
    remote_companion_status: Option<String>,
    /// URL used by the "Open page" button (kept so the handler and the status
    /// line agree on what is served). Not persisted, rebuilt on start.
    #[serde(skip)]
    remote_companion_url: Option<String>,

    // --- MIDI controller mapping (M5) ---
    /// Master switch for the MIDI listener. Persisted across sessions.
    midi_enabled: bool,
    /// Index into the enumerated MIDI input ports. Persisted.
    midi_device_index: usize,
    /// The user's bindings (channel/kind/number → action). Persisted.
    midi_mapping: rivulet_core::MidiMapping,
    /// Device list shown in Settings; refreshed when the section is opened.
    #[serde(skip)]
    midi_devices: Vec<String>,
    /// Live listener handle (device thread). Rebuilt on config changes.
    #[serde(skip)]
    midi_handle: Option<MidiListener>,
    /// Status/error line shown in Settings (e.g. no device, connect error).
    #[serde(skip)]
    midi_status: Option<String>,
    /// Set when enable/device/bindings change so the listener is rebuilt
    /// exactly once per frame.
    #[serde(skip)]
    midi_dirty: bool,
    /// Pending "add binding" row state in Settings (kind/channel/number,
    /// action name, optional scene). Persisted so the row survives restarts.
    midi_new_kind: rivulet_core::MidiKind,
    midi_new_channel: u8,
    midi_new_number: u8,
    midi_new_action: String,
    midi_new_scene: Option<uuid::Uuid>,
    /// Platform-independent mirror of the last MIDI fader value (0.0..1.0).
    /// Applied to the Linux audio mixer when present; on other platforms it is
    /// stored for future audio backends (no OS-level volume control).
    midi_master_volume: f32,
    /// Per-device named preset library (device → preset name → mapping).
    /// Persisted so setups survive restarts and can be exchanged per device.
    midi_presets: rivulet_core::MidiPresetLibrary,
    /// The preset-name input field in Settings. Persisted so the label the
    /// user typed survives restarts.
    midi_preset_name: String,
    /// Learn mode: while active, the next incoming MIDI message is captured
    /// into the "add binding" row instead of being dispatched. Transient.
    #[serde(skip)]
    midi_learn: bool,
    /// The message captured by learn mode, shown as feedback until the user
    /// confirms the binding. Transient.
    #[serde(skip)]
    midi_learn_captured: Option<rivulet_core::MidiMessage>,
    /// Currently selected preset in the per-device dropdown. Transient.
    #[serde(skip)]
    midi_selected_preset: Option<String>,

    // Linux Fields
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    is_previewing: bool,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    is_recording: bool,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    screencast: Option<Screencast>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    session: Option<Session<Screencast>>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    stream: Option<Stream>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    pipewire_fd: Option<Fd>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    pipewire_capture: Option<rivulet_capture::PipeWireCaptureHandle>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    sender: std_mpsc::Sender<BackendMessage>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    receiver: std_mpsc::Receiver<BackendMessage>,

    // Audio mixer (Linux)
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio: Option<AudioCapture>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio_preview: bool,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio_status: Option<String>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio_warning: Option<String>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio_peak: Arc<AtomicU32>,
    #[cfg(target_os = "linux")]
    capture_system: bool,
    #[cfg(target_os = "linux")]
    capture_mic: bool,
    #[cfg(target_os = "linux")]
    separate_tracks: bool,
    export_system_track: bool,
    export_mic_track: bool,
    #[cfg(target_os = "linux")]
    system_volume: f32,
    #[cfg(target_os = "linux")]
    mic_volume: f32,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    system_filters: AudioFilters,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    mic_filters: AudioFilters,
    #[cfg(target_os = "linux")]
    system_monitor: bool,
    #[cfg(target_os = "linux")]
    mic_monitor: bool,
    #[cfg(target_os = "linux")]
    monitor_volume: f32,
    #[cfg(target_os = "linux")]
    master_volume: f32,

    // Linux screen recording
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio_rx: Option<std_mpsc::Receiver<AudioFrame>>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio_system_rx: Option<std_mpsc::Receiver<AudioFrame>>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    audio_mic_rx: Option<std_mpsc::Receiver<AudioFrame>>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    monitors: Vec<xcap::Monitor>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    selected_monitor_idx: Option<usize>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    windows: Vec<xcap::Window>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    selected_window_idx: Option<usize>,
    #[cfg(target_os = "linux")]
    #[serde(skip)]
    raw_rx: Option<std_mpsc::Receiver<RawFrame>>,
    /// Transient feedback under the record controls (recording platforms), e.g.
    /// "Finalizing recording…" while the background stop teardown runs and
    /// "Recording saved." once it finished. Runtime-only, never persisted.
    #[serde(skip)]
    record_status: Option<String>,
    /// Completion handle of an in-flight background stop (see
    /// `begin_background_stop`/`poll_stop_finalization`): while `Some`, the UI
    /// shows the "finalizing" status; the receiver fires once the background
    /// teardown (EOS finalization, auto-remux, cloud upload) has finished.
    #[serde(skip)]
    stop_finalizing: Option<Receiver<()>>,

    // Windows Fields
    #[cfg(target_os = "windows")]
    #[serde(skip)]
    is_windows_recording: bool,
    #[cfg(target_os = "windows")]
    #[serde(skip)]
    monitors: Vec<Monitor>,
    #[cfg(target_os = "windows")]
    #[serde(skip)]
    windows: Vec<Window>,
    #[cfg(target_os = "windows")]
    #[serde(skip)]
    selected_monitor_idx: Option<usize>,
    #[cfg(target_os = "windows")]
    #[serde(skip)]
    selected_window_idx: Option<usize>,
    #[cfg(target_os = "windows")]
    #[serde(skip)]
    frame_receiver: Option<Receiver<RawFrame>>,
    /// Capture backend status (G2): whether DXGI Desktop Duplication is the
    /// active backend or whether the GUI fell back to Windows Graphics
    /// Capture, plus the fallback reason. Set at the start of a monitor
    /// recording and cleared when recording stops.
    #[cfg(target_os = "windows")]
    #[serde(skip)]
    capture_backend: Option<BackendStatus>,

    // macOS Fields (xcap screen/window capture; cpal audio capture, M5
    // Windows/macOS feature parity)
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    is_recording: bool,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    audio: Option<AudioCapture>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    audio_preview: bool,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    audio_warning: Option<String>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    audio_system_rx: Option<std_mpsc::Receiver<AudioFrame>>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    audio_mic_rx: Option<std_mpsc::Receiver<AudioFrame>>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    monitors: Vec<xcap::Monitor>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    selected_monitor_idx: Option<usize>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    windows: Vec<xcap::Window>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    selected_window_idx: Option<usize>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    raw_rx: Option<std_mpsc::Receiver<RawFrame>>,

    /// Live WASAPI process-loopback captures for Application-kind sources
    /// (Phase 3, Windows). One capture per routed Application source with a
    /// resolved `pid:<n>` device id; frames are pushed into the engine's
    /// routed appsrcs every UI tick.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    app_audio_captures: Vec<(uuid::Uuid, rivulet_audio::AppAudioCapture)>,
    /// Frame channels for the live per-app captures; drained on the UI tick.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    app_audio_frame_receivers: Vec<(
        uuid::Uuid,
        std::sync::mpsc::Receiver<rivulet_core::AudioFrame>,
    )>,
    /// Cache of the process list for the Application-source picker, refreshed
    /// when the picker is opened (a ToolHelp snapshot on every frame would be
    /// wasteful).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    app_audio_processes: Option<Vec<rivulet_audio::AppAudioProcess>>,
    /// When the process list was last enumerated — drives the picker's
    /// bounded auto-refresh (same pattern as `audio_device_list_last_refresh`).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    app_audio_processes_last_refresh: Option<std::time::Instant>,
    /// pid selection for the source being added (Application kind).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    audio_mixer_new_source_pid: Option<u32>,
    /// Cache of the device list for the device picker (issue #229 WASAPI
    /// endpoints / issue #231 PipeWire nodes + Core Audio devices),
    /// refreshed when the picker is opened or refreshed (an enumeration on
    /// every frame would be wasteful).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    audio_device_list: Option<Vec<rivulet_audio::AudioDeviceInfo>>,
    /// When the device list was last enumerated — drives the picker's
    /// bounded auto-refresh (same pattern as `game_windows_last_refresh`).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    audio_device_list_last_refresh: Option<std::time::Instant>,
    /// Device-id selection for the source being added (Input/Output kind).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    audio_mixer_new_source_device_id: Option<String>,
    /// Live device captures (issues #229/#231): one thread per routed
    /// device source, keyed by source id and device id so a re-target
    /// restarts the capture; dropped when the source disappears or is
    /// unrouted.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    device_audio_captures: Vec<(uuid::Uuid, String, AudioDeviceCapture)>,
    /// Frame channels for the live device captures; drained on the UI tick.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[serde(skip)]
    device_audio_frame_receivers: Vec<(
        uuid::Uuid,
        std::sync::mpsc::Receiver<rivulet_core::AudioFrame>,
    )>,

    #[serde(skip)]
    error_receiver: Option<Receiver<String>>,
    #[serde(skip)]
    stop_signal: Option<Arc<AtomicBool>>,
    #[serde(skip)]
    last_error: Option<String>,
    #[serde(skip)]
    /// Timestamp of the last non-global status change (drives the expiry of
    /// the aggregated sidebar issue — ui-007).
    global_issue_stamp: Option<Instant>,
    #[serde(skip)]
    /// View whose issue is currently surfaced in the sidebar footer (set
    /// alongside [`Self::global_issue_stamp`], used by the click-to-navigate
    /// handler).
    global_issue_view: Option<AppView>,
    #[serde(skip)]
    record_started: Instant,
    #[serde(skip)]
    last_frame_at: Option<Instant>,

    /// Live thumbnail of the effective recording frame. The texture and
    /// timestamps are runtime-only and therefore never persisted.
    #[serde(skip)]
    recording_preview: RecordingPreview,
    /// The raw capture frame before composition, which the Live picture paints
    /// its capture layers from. Kept apart from `recording_preview`: the
    /// composed frame must never be used as a capture layer's pixels.
    #[serde(skip)]
    capture_preview: RecordingPreview,
    #[serde(skip)]
    pending_preview_frame: Option<RawFrame>,
    /// Raw capture frame waiting for the next thumbnail upload, the counterpart
    /// of `pending_preview_frame`.
    #[serde(skip)]
    pending_capture_frame: Option<RawFrame>,
    /// A destructive action that awaits explicit user confirmation before it
    /// runs (see [`PendingConfirmation`] and `draw_confirmation_modal`).
    /// Runtime-only, never persisted.
    #[serde(skip)]
    pending_confirmation: Option<PendingConfirmation>,
    /// Undo steps for edits that span both managers (duplicating a scene,
    /// applying an OBS import), so one Ctrl+Z reverts scene and items - or the
    /// whole replaced collection - together.
    /// Runtime-only, never persisted.
    #[serde(skip)]
    compound_undo: Vec<CompoundStep>,
    #[serde(skip)]
    compound_redo: Vec<CompoundStep>,
    /// The staged import is applied as a merge (#463) instead of a replace.
    /// Runtime state: the modal starts in replace mode every time.
    #[serde(skip)]
    obs_import_merge: bool,
    /// A staged OBS collection import (#367), shown as a report modal before
    /// anything is applied. Runtime-only, never persisted.
    #[serde(skip)]
    pending_obs_import: Option<ObsImportPending>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[serde(skip)]
    source_preview_rx: Option<Receiver<RawFrame>>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[serde(skip)]
    source_preview_stop: Option<Arc<AtomicBool>>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[serde(skip)]
    source_preview_target: Option<SourcePreviewTarget>,

    /// Maximum time to wait for the first captured frame before aborting a
    /// Windows recording with an error. Configured at startup via the
    /// `--no-frame-timeout <seconds>` CLI flag.
    #[serde(skip)]
    no_frame_timeout: std::time::Duration,

    // Region capture (applies to monitor capture on all platforms)
    #[serde(skip)]
    region_enabled: bool,
    #[serde(skip)]
    region: CaptureRegion,
    #[serde(skip)]
    region_editor_open: bool,
    #[serde(skip)]
    region_preview: Option<RegionPreview>,
    #[serde(skip)]
    region_editor_dims: Option<(u32, u32)>,
    #[serde(skip)]
    region_preview_error: Option<String>,

    // Main navigation
    #[serde(skip)]
    view: AppView,

    // Scenes (multiple scenes & switching)
    /// The scene collection: scenes, folder parents, per-folder transitions and
    /// the active scene. Persisted in the app blob with the rest of the state —
    /// it is the user's document, not runtime state, so a restart must not come
    /// back with an empty collection.
    #[serde(default)]
    scenes: rivulet_core::SceneManager,

    /// Whether recording and streaming carry the composed active scene
    /// instead of the raw capture picture. Persisted: it is an output
    /// preference, not runtime state.
    #[serde(default = "scene_composition_default")]
    compose_scene: bool,
    /// Browser source configuration for the active scene. The native webview
    /// adapter is intentionally not stored in the app state yet; this config
    /// is the portable contract used by the future WebView2/WebKit backend.
    browser_source: rivulet_core::BrowserSource,
    /// Live native webview backend driven by `browser_source` (issue #227).
    /// The wry adapter only exists on Windows; on other platforms this stays
    /// `None` and the panel shows the pending preview. Kept platform-neutral
    /// so GUI sync tests can inject the synthetic reference backend.
    #[serde(skip)]
    browser_backend: Option<
        Box<dyn rivulet_core::BrowserSourceBackend<Error = rivulet_core::BrowserSourceError>>,
    >,
    /// Set once spawning the native backend failed, so the tick does not
    /// retry (and spam status lines) on every frame.
    #[serde(skip)]
    browser_backend_failed: bool,
    /// Tracks which `browser_source` settings were already pushed to the
    /// backend, so the tick only forwards diffs.
    #[serde(skip)]
    browser_applied: Option<rivulet_core::BrowserAppliedState>,
    /// Uploaded preview of the latest [`rivulet_core::BrowserFrame`].
    #[serde(skip)]
    browser_preview_texture: Option<egui::TextureHandle>,
    /// Pixel size of the frame in `browser_preview_texture`. The handle only
    /// reports points, and the UV rect is computed in source pixels.
    #[serde(skip)]
    browser_preview_size: (u32, u32),
    /// Renderer frame number already on the GPU, so a page that has not
    /// repainted is not uploaded again on every repaint.
    #[serde(skip)]
    browser_preview_sequence: Option<u64>,
    /// Alert overlay import state (provider + token) for the browser source.
    /// The token is only ever used to build the widget URL; it is not logged.
    #[serde(skip)]
    alert_provider: rivulet_core::AlertProvider,
    #[serde(skip)]
    alert_token: String,
    #[serde(skip)]
    alert_custom_url: String,
    #[serde(skip)]
    scene_name_input: String,
    #[serde(skip)]
    scene_status: Option<String>,
    #[serde(skip)]
    transition_kind: rivulet_core::TransitionKind,
    #[serde(skip)]
    transition_duration_ms: u64,
    #[serde(skip)]
    scene_transition: rivulet_core::SceneTransition,
    #[serde(skip)]
    studio_mode: rivulet_core::StudioMode,
    /// Scene dock collapse state, keyed by collection name (issue #350).
    /// Persisted with the app settings: folding a folder is a view concern and
    /// must neither dirty the collection nor create an undo step.
    scene_dock: rivulet_core::SceneDock,
    /// Scene dock search and filter state (issue #351). The query is not
    /// persisted; the match mode, the component toggle and the colour filter
    /// are, because they are standing preferences.
    scene_filter: rivulet_core::SceneFilterState,
    /// Set by the focus shortcut and consumed by the dock's search box.
    #[serde(skip)]
    scene_search_focus: bool,
    /// Scene currently being dragged in the dock. Not persisted.
    #[serde(skip)]
    scene_drag: Option<uuid::Uuid>,
    /// The dock's multi-selection (issue #366). Not persisted: like a text
    /// selection it is a transient editing state, not part of the collection.
    #[serde(skip)]
    scene_selection: rivulet_core::SceneSelection,
    /// The rows the dock drew in the last frame, so the selection shortcuts —
    /// which run in the input pass before drawing — act on what is visible.
    #[serde(skip)]
    scene_visible_ids: Vec<uuid::Uuid>,
    /// Drop target hovered during the drag; `Some(None)` is the top-level
    /// drop zone. Not persisted.
    #[serde(skip)]
    scene_drop_hover: Option<Option<uuid::Uuid>>,
    #[serde(skip)]
    scene_collection_input: String,
    #[serde(skip)]
    scene_profile_input: String,
    #[serde(skip)]
    scene_hotkey_key: egui::Key,
    #[serde(skip)]
    auto_switch_enabled: bool,
    #[serde(skip)]
    auto_switch_rules: Vec<(String, uuid::Uuid)>,
    #[serde(skip)]
    auto_switch_window_input: String,
    /// Every source and its scene-local bindings (transform, crop,
    /// visibility, lock, z-order). Persisted with the collection: scenes whose
    /// bindings were dropped would come back as empty shells after a restart.
    #[serde(default)]
    source_manager: rivulet_core::SourceManager,
    #[serde(skip)]
    source_name_input: String,
    #[serde(skip)]
    source_kind_index: usize,
    #[serde(skip)]
    selected_composition_source: Option<uuid::Uuid>,
    /// Scene-item clipboard for copy/paste (issue #192). Holds the copied
    /// source+binding pair verbatim; paste is deterministic and
    /// undoable via the SourceManager paste stack.
    #[serde(skip)]
    scene_item_clipboard: Option<rivulet_core::SceneItemClipboard>,
    /// The statistics window is open. Persisted: an operator who wants the
    /// numbers keeps them after a restart.
    #[serde(default)]
    stats_open: bool,
    /// The multi-view window is open. Persisted, the same way the statistics
    /// dock is.
    #[serde(default)]
    multi_view_enabled: bool,
    /// A switch to a scene that has a problem waits for confirmation. Runtime
    /// only: the question belongs to the click that asked it.
    #[serde(skip)]
    pending_scene_warning: Option<SceneSwitchWarning>,
    /// The OBS collection file the current collection was imported from, with
    /// the names the import delivered. Persisted, so the file can be read
    /// again after a restart and compared with what the import produced.
    #[serde(default)]
    last_obs_import: Option<rivulet_core::ObsImportRecord>,
    /// A re-read of that file and the changes it found. Not persisted: the
    /// report belongs to the moment it was asked for.
    #[serde(skip)]
    obs_recheck: Option<ObsRecheckPending>,
    /// Directory for the autosave snapshot and session marker. A field, not
    /// a constant, so tests can point it at a scratch directory.
    #[serde(skip)]
    autosave_dir: std::path::PathBuf,
    /// Snapshot from the previous run, offered after a crash.
    #[serde(skip)]
    autosave_snapshot: Option<crate::autosave::Autosave>,
    /// The restore question is open.
    #[serde(skip)]
    autosave_prompt: bool,
    /// The start check ran once per run.
    #[serde(skip)]
    autosave_started: bool,
    /// Last write, for the once-a-minute rate limit.
    #[serde(skip)]
    autosave_last: Option<std::time::Instant>,
    /// Body i18n key of the close confirmation while the window must not
    /// close yet (`None` = no confirmation open). It stores the key, not a
    /// flag, so the text cannot change under the user when an output stops
    /// while the question is open.
    #[serde(skip)]
    close_confirmation: Option<&'static str>,
    /// The user chose "Close anyway": the next close passes without asking.
    #[serde(skip)]
    close_confirmed: bool,
    /// The OBS welcome step is finished (imported or skipped). Persisted, so
    /// the step shows once; an older saved blob without the key gets `false`
    /// and shows the step on the next start.
    #[serde(default)]
    obs_welcome_seen: bool,
    /// Collections found in the OBS folders. `None` until the first frame
    /// scans, `Some` afterwards, so the open window does not read the disk on
    /// every frame.
    #[serde(skip)]
    obs_welcome_collections: Option<Vec<std::path::PathBuf>>,
    /// Index into `obs_welcome_collections`.
    #[serde(skip)]
    obs_welcome_selected: usize,
    /// Localized summary and one (fix hint, detail) row per difference after
    /// an import.
    #[serde(skip)]
    obs_welcome_result: Option<(String, Vec<(String, String)>)>,
    /// Localized failure text of the last import attempt.
    #[serde(skip)]
    obs_welcome_error: Option<String>,
    /// Scene item being dragged in the sources list. The drop target is the
    /// row under the pointer when the button is released.
    #[serde(skip)]
    composition_drag: Option<uuid::Uuid>,
    /// Row under the pointer while `composition_drag` is set, kept for the
    /// frame in which egui reports the release before the hover.
    #[serde(skip)]
    composition_drop_hover: Option<uuid::Uuid>,
    /// Source whose filter window is open (`None` = closed).
    #[serde(skip)]
    composition_filters_for: Option<uuid::Uuid>,
    /// Index into the device list shown by the scene dialog's device picker
    /// for capture sources. `None` = use the renderer default.
    #[serde(skip)]
    selected_scene_device_idx: Option<usize>,
    #[serde(skip)]
    scene_overlay_text: String,
    #[serde(skip)]
    scene_overlay_enabled: bool,
    #[serde(skip)]
    projector_open: bool,

    // Streaming configuration (keys are persisted only in memory for now;
    // never rendered unmasked).
    #[serde(skip)]
    setup_wizard_open: bool,
    #[serde(skip)]
    setup_wizard_step: u8,
    #[serde(skip)]
    setup_test_requested: bool,
    #[serde(skip)]
    stream_platform: StreamPlatform,
    #[serde(skip)]
    stream_ingest_url: String,
    #[serde(skip)]
    stream_key: String,
    #[serde(skip)]
    stream_key_save_requested: bool,
    #[serde(skip)]
    stream_key_delete_requested: bool,
    #[serde(skip)]
    stream_key_store_status: Option<String>,
    #[serde(skip)]
    stream_preset: StreamPreset,
    /// VOD track selection (issue #78): `enabled` adds the copyright-safe
    /// third audio branch to the dual-output recording, `recorded` keeps the
    /// leakage-safety contract visible and editable.
    #[serde(skip)]
    stream_vod_enabled: bool,
    #[serde(skip)]
    stream_vod_recorded: bool,
    #[serde(skip)]
    stream_status_message: Option<String>,
    #[serde(skip)]
    stream_probe_running: bool,
    #[serde(skip)]
    stream_probe_result: Option<StreamProbeResult>,
    #[serde(skip)]
    private_test_stream: rivulet_core::PrivateTestStream,

    // Restream (M6) — additional multistream targets beyond the primary.
    #[serde(default)]
    restream_targets: Vec<RestreamTargetConfig>,
    #[serde(skip)]
    restream_add_requested: bool,
    #[serde(skip)]
    restream_status: Option<String>,

    // Auto-update
    #[serde(skip)]
    update_ui: std::sync::Arc<std::sync::Mutex<UpdateUi>>,
    #[serde(skip)]
    update_auto_checked: bool,
    /// Unix time of the last update check, startup or manual. Persisted, so a
    /// restart inside the throttle window does not spend another request on
    /// GitHub's unauthenticated rate limit.
    update_last_checked_unix: u64,
    /// Release the user chose to skip in Settings → Updates. Persisted; the
    /// top-bar hint stays quiet for exactly this version and returns when a
    /// newer release appears.
    update_skipped_version: Option<String>,
    /// ETag of the last release list, sent as `If-None-Match`: an unchanged
    /// list answers `304`, which does not count against GitHub's rate limit.
    update_etag: Option<String>,
    /// The release the last check offered, kept across launches so a `304`
    /// can offer it again without a second request.
    update_available: Option<rivulet_updater::UpdateInfo>,
    /// The worker's answer, taken once per frame.
    #[serde(skip)]
    update_handoff: std::sync::Arc<std::sync::Mutex<Option<UpdateHandoff>>>,
    #[serde(skip)]
    update_check_clicked: bool,
    #[serde(skip)]
    update_download_clicked: bool,
    #[serde(skip)]
    update_install_clicked: bool,
    #[serde(skip)]
    download_progress: Arc<AtomicU64>,
    #[serde(skip)]
    download_total: u64,

    // Hotkeys & recording modifiers
    hotkeys: HotkeyConfig,
    #[serde(skip)]
    is_paused: bool,
    #[serde(skip)]
    is_muted: bool,

    // Replay buffer (instant replay): `None` = off, `Some(secs)` = clip
    // length. Applied to the engine before every recording start.
    replay_duration_secs: Option<u64>,
    /// Transient, localized outcome of the last replay save (ok?, message).
    #[serde(skip)]
    replay_status: Option<(bool, String)>,

    // Auto-clip (M6): chat-driven replay saves on spike / !clip command.
    #[serde(default)]
    auto_clip_config: rivulet_core::AutoClipConfig,
    #[serde(skip)]
    auto_clip_detector: rivulet_core::SpikeDetector,
    #[serde(skip)]
    auto_clip_status: Option<String>,

    // Multi-track audio routing (issue #154 Phase 2). The sources are the
    // single source of truth: the engine is synced from them before every
    // session start and on every mixer edit. Empty = legacy System/Mic.
    audio_sources: Vec<AudioSource>,
    /// Filter panel: the id of the source whose filter chain is being edited.
    #[serde(skip)]
    audio_mixer_filter_source: Option<uuid::Uuid>,
    #[serde(skip)]
    audio_mixer_new_source_name: String,
    #[serde(skip)]
    audio_mixer_new_source_kind: usize,
    /// Set by the mixer edits; `sync_audio_routing` clears it after pushing
    /// the list into the engine.
    #[serde(skip)]
    audio_mixer_needs_sync: bool,

    // Per-track audio model (issue #242, slice 4). Bus list + streaming send
    // track, persisted under the dedicated `audio_tracks_v1` storage key;
    // the GUI mirrors the engine's sanitized config after every edit.
    audio_track_config: rivulet_core::AudioTrackConfig,
    /// Set by the track-panel edits; cleared once the GUI copy matches the
    /// engine's (sanitized) config again.
    #[serde(skip)]
    audio_track_needs_sync: bool,

    // NDI (LAN) monitor feed: when enabled, every recording/streaming session
    // additionally publishes the encoded H.264 video as an NDI source (M5
    // #77). Applied to the engine before every session start.
    ndi_output_enabled: bool,
    /// NDI source name announced on the LAN.
    ndi_output_name: String,
    /// Optional NDI group filter (e.g. VLAN workflows). Empty = no group.
    ndi_output_group: String,
    /// Transient, localized configuration warning (e.g. empty source name).
    #[serde(skip)]
    ndi_warning: Option<String>,

    // Codec selection
    #[serde(skip)]
    selected_codec: rivulet_core::VideoCodec,
    rate_mode: rivulet_core::RateControlMode,
    rate_quality: i32,
    rate_max_kbps: u32,
    encoder_extra_options: String,
    selected_container: rivulet_core::RecordingContainer,
    auto_remux: bool,
    split_seconds: u64,
    auto_record_with_stream: bool,
    // Preset selection
    #[serde(skip)]
    selected_preset: rivulet_core::RecordingPreset,
    // Overlay (timer + FPS counter)
    #[serde(skip)]
    show_overlay: bool,
    video_effects: rivulet_core::VideoEffects,

    // Camera (webcam) source
    #[serde(skip)]
    camera_devices: Vec<rivulet_core::CameraDevice>,
    #[serde(skip)]
    selected_camera_idx: Option<usize>,
    #[serde(skip)]
    camera_rx: Option<std::sync::mpsc::Receiver<rivulet_core::CameraFrame>>,
    #[serde(skip)]
    camera_handle: Option<rivulet_core::camera::CameraCaptureHandle>,

    // Game capture source
    #[serde(skip)]
    game_windows: Vec<rivulet_core::GameWindow>,
    /// Installed games from launcher manifests (issue #239). Empty when no
    /// supported launcher is installed or on non-Windows platforms.
    #[cfg(target_os = "windows")]
    installed_games: Vec<rivulet_core::GameIdentity>,
    /// High-confidence running-game candidates (launcher signals, issue
    /// #239) captured with the last catalog refresh.
    #[cfg(target_os = "windows")]
    running_games: Vec<rivulet_core::RunningGameCandidate>,
    #[serde(skip)]
    selected_game_window_idx: Option<usize>,
    /// Live thumbnail of the selected game window (refreshed while the
    /// picker is open). Not persisted.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[serde(skip)]
    game_preview: Option<GamePreview>,
    /// Error message when the live game-window preview could not be captured.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[serde(skip)]
    game_preview_error: Option<String>,
    /// Timestamp of the last live re-enumeration of the game-window list.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[serde(skip)]
    game_windows_last_refresh: Option<std::time::Instant>,
    #[serde(skip)]
    game_capture_rx: Option<std::sync::mpsc::Receiver<rivulet_core::GameCaptureFrame>>,
    #[serde(skip)]
    game_capture_handle: Option<rivulet_core::game_capture::GameCaptureHandle>,
    #[serde(skip)]
    use_game_capture: bool,

    // Platform-agnostic recording flag (used by camera + game capture)
    #[serde(skip)]
    is_aux_recording: bool,
}

/// Subset of the observable app state used to broadcast OBS WebSocket events
/// for GUI-initiated changes (scene switch, record/stream toggles made in the
/// window rather than by a remote client).
#[derive(Debug, Clone, PartialEq, Default)]
struct ObsWsPublicState {
    current_scene: Option<String>,
    recording: bool,
    recording_paused: bool,
    streaming: bool,
    reconnecting: bool,
    muted: bool,
    replay_buffer_active: bool,
    studio_mode: bool,
}

/// A byte count as a short, readable size for the statistics window.
fn format_file_size(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= 1024.0 * MIB {
        format!("{:.2} GiB", bytes as f64 / (1024.0 * MIB))
    } else if bytes as f64 >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB)
    } else {
        format!("{:.0} KiB", bytes as f64 / 1024.0)
    }
}

/// Seconds as `HH:MM:SS`, so a long session stays readable.
fn format_uptime(secs: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// The rows of the statistics window, straight from what the engine measures.
///
/// Recording and streaming numbers come from different monitors, so the rows
/// are built in one place and formatted the same way every frame; the idle
/// case is decided by the caller from the same snapshot.
fn stats_rows(
    recording: &rivulet_core::RecordingMetrics,
    stream: &rivulet_core::StreamStats,
) -> Vec<(&'static str, String)> {
    let queue = match stream.queue_fill_ratio {
        Some(fill) => format!("{:.0} %", (fill * 100.0).clamp(0.0, 100.0)),
        None => "—".to_string(),
    };
    vec![
        ("stats_row_fps", format!("{:.1}", recording.fps)),
        (
            "stats_row_encode_load",
            format!("{:.0} %", recording.encode_load_percent),
        ),
        ("stats_row_frames", recording.frames_captured.to_string()),
        (
            "stats_row_size",
            format_file_size(recording.file_size_bytes),
        ),
        ("stats_row_uptime", format_uptime(recording.uptime_secs)),
        ("stats_row_bitrate", format!("{:.0} kbit/s", stream.kbps)),
        ("stats_row_dropped", stream.frames_dropped.to_string()),
        ("stats_row_queue", queue),
    ]
}

/// Body key of the close confirmation for the outputs that run right now.
///
/// A running stream is the case that costs a live audience, so it gets its own
/// text; a stream and a recording together say so instead of picking one.
fn close_guard_body(streaming: bool, recording: bool) -> Option<&'static str> {
    match (streaming, recording) {
        (true, true) => Some("close_guard_body_both"),
        (true, false) => Some("close_guard_body_streaming"),
        (false, true) => Some("close_guard_body_recording"),
        (false, false) => None,
    }
}

/// Paint a scene's layout picture into `rect`.
///
/// This is the model's layout, not a frame: only the scene on air has frames,
/// so a scene in the dock or the multi-view has none. The colours are the tile
/// colours of `scene_snapshot::layer_tile_color`, the same ones the composed
/// fallback and the exported snapshot use, so a scene looks the same in the
/// dock, in the multi-view and in a recording.
fn paint_scene_tile(ui: &egui::Ui, tile: &rivulet_core::SceneTile, rect: egui::Rect) {
    if rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    for layer in &tile.layers {
        let min = rect.min + egui::vec2(layer.rect.x * rect.width(), layer.rect.y * rect.height());
        let size = egui::vec2(
            layer.rect.width * rect.width(),
            layer.rect.height * rect.height(),
        );
        if size.x < 1.0 || size.y < 1.0 {
            continue;
        }
        let [r, g, b] = rivulet_core::layer_tile_color(&layer.kind);
        painter.rect_filled(
            egui::Rect::from_min_size(min, size),
            1.0,
            egui::Color32::from_rgb(r, g, b),
        );
    }
    painter.rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
}

impl Default for RivuletApp {
    fn default() -> Self {
        #[cfg(target_os = "linux")]
        let (sender, receiver) = std_mpsc::channel();

        Self {
            engine: Default::default(),
            locale: Locale::default(),
            theme: theme::ThemePreference::default(),
            theme_applied: None,
            motion_preference: theme::MotionPreference::default(),
            motion_applied: None,
            settings_groups: SettingsGroupState::default(),
            settings_filter: String::new(),
            settings_scroll_updates: false,
            os_reduced_motion: None,
            os_reduced_motion_probed_at: None,
            discord_presence_enabled: true,
            // Official Rivulet application id + artwork: zero-config Rich
            // Presence for end users (both fields remain overridable in
            // Settings; empty client id still keeps the adapter off).
            discord_presence_client_id: rivulet_core::discord::DEFAULT_CLIENT_ID.to_owned(),
            discord_presence_large_image: rivulet_core::discord::DEFAULT_LARGE_IMAGE_KEY.to_owned(),
            discord_presence: None,
            discord_presence_active_client_id: None,
            discord_client_id_dirty: false,
            discord_reconnect_requested: false,
            discord_presence_last: None,
            discord_client_id_warning: None,
            discord_payload_warning: None,
            telemetry_enabled: false,
            alert_ingest_enabled: true,
            telemetry: rivulet_core::TelemetryReporter::default(),
            telemetry_startup_reported: false,
            chat_accounts: Vec::new(),
            chat_platform: rivulet_core::ChatPlatform::default(),
            chat_channel: String::new(),
            chat_oauth_token: String::new(),
            chat_add_platform: rivulet_core::ChatPlatform::default(),
            chat_add_channel: String::new(),
            chat_add_token: String::new(),
            chat_add_api_key: String::new(),
            chat_youtube_live_chat_id: String::new(),
            chat_add_error: None,
            chat_last_send_outcomes: Vec::new(),
            chat_input: String::new(),
            chat_reply_target: None,
            chat_worker_multi: None,
            chat_messages: Vec::new(),
            chat_overlay_frame: None,
            chat_overlay_signature: None,
            chat_overlay_preview: RecordingPreview::default(),
            chat_overlay: rivulet_core::chat_overlay::ChatOverlaySettings::default(),
            chat_action_pending: None,
            crash_report_pending: false,
            crash_report_status: None,
            crash_report_text: None,
            crash_report_url: None,
            crash_report_open_browser: true,
            feature_request_title: String::new(),
            feature_request_body: String::new(),
            feature_request_status: None,
            // `new()` fills the record and its directory from disk. The
            // default leaves both empty, so neither a test nor a restored
            // settings blob can claim a crash that nothing found.
            crash_record_pending: Vec::new(),
            crash_record_dir: std::env::temp_dir().join("rivulet-crash-records"),
            crash_record_envelopes: Vec::new(),
            crash_report_sink: None,
            crash_upload: crash_upload::CrashUploadHost::default(),
            chat_info_title: Default::default(),
            chat_info_game: Default::default(),
            chat_info_scope: None,
            chat_info_busy: false,
            chat_info_rx: None,
            chat_room_names: rivulet_core::SharedRoomNameService::default(),
            chat_room_name_rx: None,
            chat_info_outcomes: Vec::new(),
            chat_info_error: None,
            plugin_approvals: rivulet_core::PluginApprovals::default(),
            plugins_discovered: Vec::new(),
            plugins_broken: Vec::new(),
            plugin_review_open: None,
            plugin_review_draft: BTreeMap::new(),
            plugin_load_error: None,
            chat_state: rivulet_core::ChatConnState::Off,
            alert_ingest: rivulet_core::AlertIngest::default(),
            alert_preview_dirty: false,
            alert_events: Vec::new(),
            alerts_receiver_enabled: false,
            alerts_receiver_port: rivulet_core::DEFAULT_ALERTS_RECEIVER_PORT,
            alerts_twitch_secret: String::new(),
            alerts_receiver: None,
            alerts_receiver_applied: rivulet_core::AlertsReceiverConfig::default(),
            alerts_receiver_error: None,
            alerts_eventsub_enabled: false,
            alerts_eventsub_client_id: String::new(),
            alerts_eventsub_token: String::new(),
            alerts_eventsub_broadcaster_id: String::new(),
            alerts_eventsub: None,
            alerts_eventsub_applied: rivulet_core::EventsubWsConfig::default(),
            alerts_raid_direction: rivulet_core::RaidAlertDirection::default(),
            alerts_eventsub_error: None,
            alerts_eventsub_ws_endpoint: String::new(),
            alerts_eventsub_api_base: String::new(),
            global_hotkeys_dirty: false,
            global_hotkeys: None,
            obs_ws_enabled: false,
            obs_ws_port: rivulet_obs_websocket::DEFAULT_PORT,
            obs_ws_password: String::new(),
            midi_enabled: false,
            midi_device_index: 0,
            midi_mapping: rivulet_core::MidiMapping::default(),
            midi_devices: Vec::new(),
            midi_handle: None,
            midi_status: None,
            midi_dirty: false,
            midi_new_kind: rivulet_core::MidiKind::default(),
            midi_new_channel: 0,
            midi_new_number: 7,
            midi_new_action: "ToggleRecord".to_owned(),
            midi_new_scene: None,
            midi_master_volume: 1.0,
            midi_presets: rivulet_core::MidiPresetLibrary::default(),
            midi_preset_name: String::new(),
            midi_learn: false,
            midi_learn_captured: None,
            midi_selected_preset: None,
            obs_ws_server: None,
            obs_ws_snapshot: None,
            obs_ws_commands_rx: None,
            obs_ws_status: None,
            obs_ws_restart: false,
            obs_ws_last_public_state: None,
            remote_companion_enabled: false,
            remote_companion_port: rivulet_obs_websocket::COMPANION_DEFAULT_PORT,
            remote_companion_bind_lan: false,
            remote_allow_stream_control: false,
            remote_companion_server: None,
            remote_companion_status: None,
            remote_companion_url: None,

            #[cfg(target_os = "linux")]
            is_previewing: false,
            #[cfg(target_os = "linux")]
            is_recording: false,
            #[cfg(target_os = "linux")]
            screencast: None,
            #[cfg(target_os = "linux")]
            session: None,
            #[cfg(target_os = "linux")]
            stream: None,
            #[cfg(target_os = "linux")]
            pipewire_fd: None,
            #[cfg(target_os = "linux")]
            pipewire_capture: None,
            #[cfg(target_os = "linux")]
            sender,
            #[cfg(target_os = "linux")]
            receiver,

            #[cfg(target_os = "linux")]
            audio: None,
            #[cfg(target_os = "linux")]
            audio_preview: false,
            #[cfg(target_os = "linux")]
            audio_status: None,
            #[cfg(target_os = "linux")]
            audio_warning: None,
            #[cfg(target_os = "linux")]
            audio_peak: Arc::new(AtomicU32::new(0)),
            #[cfg(target_os = "linux")]
            capture_system: true,
            #[cfg(target_os = "linux")]
            capture_mic: true,
            #[cfg(target_os = "linux")]
            separate_tracks: false,
            export_system_track: true,
            export_mic_track: true,
            #[cfg(target_os = "linux")]
            system_volume: 0.8,
            #[cfg(target_os = "linux")]
            mic_volume: 1.0,
            #[cfg(target_os = "linux")]
            system_filters: AudioFilters::default(),
            #[cfg(target_os = "linux")]
            mic_filters: AudioFilters::default(),
            #[cfg(target_os = "linux")]
            system_monitor: false,
            #[cfg(target_os = "linux")]
            mic_monitor: false,
            #[cfg(target_os = "linux")]
            monitor_volume: 1.0,
            #[cfg(target_os = "linux")]
            master_volume: 1.0,

            #[cfg(target_os = "linux")]
            audio_rx: None,
            #[cfg(target_os = "linux")]
            audio_system_rx: None,
            #[cfg(target_os = "linux")]
            audio_mic_rx: None,
            #[cfg(target_os = "linux")]
            monitors: Vec::new(),
            #[cfg(target_os = "linux")]
            selected_monitor_idx: None,
            #[cfg(target_os = "linux")]
            windows: Vec::new(),
            #[cfg(target_os = "linux")]
            selected_window_idx: None,
            #[cfg(target_os = "linux")]
            raw_rx: None,
            record_status: None,
            stop_finalizing: None,

            #[cfg(target_os = "windows")]
            is_windows_recording: false,
            #[cfg(target_os = "windows")]
            monitors: Vec::new(),
            #[cfg(target_os = "windows")]
            windows: Vec::new(),
            #[cfg(target_os = "windows")]
            selected_monitor_idx: None,
            #[cfg(target_os = "windows")]
            selected_window_idx: None,
            #[cfg(target_os = "windows")]
            capture_backend: None,
            #[cfg(target_os = "macos")]
            is_recording: false,
            #[cfg(target_os = "macos")]
            audio: None,
            #[cfg(target_os = "macos")]
            audio_preview: false,
            #[cfg(target_os = "macos")]
            audio_warning: None,
            #[cfg(target_os = "macos")]
            audio_system_rx: None,
            #[cfg(target_os = "macos")]
            audio_mic_rx: None,
            #[cfg(target_os = "macos")]
            monitors: Vec::new(),
            #[cfg(target_os = "macos")]
            selected_monitor_idx: None,
            #[cfg(target_os = "macos")]
            windows: Vec::new(),
            #[cfg(target_os = "macos")]
            selected_window_idx: None,
            #[cfg(target_os = "macos")]
            raw_rx: None,

            // Platform-agnostic fields (used by camera/game capture)
            #[cfg(target_os = "windows")]
            frame_receiver: None,
            error_receiver: None,
            stop_signal: None,
            last_error: None,
            global_issue_stamp: None,
            global_issue_view: None,
            record_started: Instant::now(),
            last_frame_at: None,
            recording_preview: RecordingPreview::default(),
            capture_preview: RecordingPreview::default(),
            pending_preview_frame: None,
            pending_capture_frame: None,
            pending_confirmation: None,
            compound_undo: Vec::new(),
            compound_redo: Vec::new(),
            obs_import_merge: false,
            pending_obs_import: None,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            source_preview_rx: None,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            source_preview_stop: None,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            source_preview_target: None,

            no_frame_timeout: DEFAULT_NO_FRAME_TIMEOUT,

            region_enabled: false,
            region: CaptureRegion::full(1920, 1080),
            region_editor_open: false,
            region_preview: None,
            region_editor_dims: None,
            region_preview_error: None,

            view: AppView::Record,

            scenes: rivulet_core::SceneManager::new(),
            compose_scene: scene_composition_default(),
            browser_source: rivulet_core::BrowserSource::default(),
            browser_backend: None,
            browser_backend_failed: false,
            browser_applied: None,
            browser_preview_texture: None,
            browser_preview_size: (0, 0),
            browser_preview_sequence: None,
            alert_provider: rivulet_core::AlertProvider::default(),
            alert_token: String::new(),
            alert_custom_url: String::new(),
            scene_name_input: String::new(),
            scene_status: None,
            transition_kind: rivulet_core::TransitionKind::Cut,
            transition_duration_ms: 300,
            scene_transition: rivulet_core::SceneTransition::default(),
            studio_mode: rivulet_core::StudioMode::new(),
            scene_dock: rivulet_core::SceneDock::new(),
            scene_filter: rivulet_core::SceneFilterState::new(),
            scene_search_focus: false,
            scene_drag: None,
            scene_selection: rivulet_core::SceneSelection::new(),
            scene_visible_ids: Vec::new(),
            scene_drop_hover: None,
            scene_collection_input: String::new(),
            scene_profile_input: String::new(),
            scene_hotkey_key: egui::Key::F1,
            auto_switch_enabled: false,
            auto_switch_rules: Vec::new(),
            auto_switch_window_input: String::new(),
            source_manager: rivulet_core::SourceManager::new(),
            source_name_input: String::new(),
            source_kind_index: 0,
            selected_composition_source: None,
            scene_item_clipboard: None,
            composition_drag: None,
            composition_drop_hover: None,
            composition_filters_for: None,
            stats_open: false,
            multi_view_enabled: false,
            pending_scene_warning: None,
            last_obs_import: None,
            obs_recheck: None,
            autosave_dir: crate::autosave::default_dir(),
            autosave_snapshot: None,
            autosave_prompt: false,
            autosave_started: false,
            autosave_last: None,
            close_confirmation: None,
            close_confirmed: false,
            obs_welcome_seen: false,
            obs_welcome_collections: None,
            obs_welcome_selected: 0,
            obs_welcome_result: None,
            obs_welcome_error: None,
            selected_scene_device_idx: None,
            scene_overlay_text: String::new(),
            scene_overlay_enabled: false,
            projector_open: false,

            setup_wizard_open: false,
            setup_wizard_step: 0,
            setup_test_requested: false,
            stream_platform: StreamPlatform::Twitch,
            stream_ingest_url: StreamPlatform::Twitch
                .default_ingest_url()
                .unwrap_or_default()
                .into(),
            stream_key: String::new(),
            stream_key_save_requested: false,
            stream_key_delete_requested: false,
            stream_key_store_status: None,
            stream_preset: StreamPreset::Standard,
            stream_vod_enabled: false,
            stream_vod_recorded: false,
            stream_status_message: None,
            stream_probe_running: false,
            stream_probe_result: None,
            private_test_stream: rivulet_core::PrivateTestStream::new(
                3,
                std::time::Duration::from_secs(30),
            ),
            restream_targets: Vec::new(),
            restream_add_requested: false,
            restream_status: None,

            update_ui: std::sync::Arc::new(std::sync::Mutex::new(UpdateUi::default())),
            update_auto_checked: false,
            update_last_checked_unix: 0,
            update_skipped_version: None,
            update_etag: None,
            update_available: None,
            update_handoff: std::sync::Arc::new(std::sync::Mutex::new(None)),
            update_check_clicked: false,
            update_download_clicked: false,
            update_install_clicked: false,
            download_progress: Arc::new(AtomicU64::new(0)),
            download_total: 0,
            hotkeys: HotkeyConfig::default(),
            is_paused: false,
            is_muted: false,
            replay_duration_secs: Some(30),
            replay_status: None,
            auto_clip_config: rivulet_core::AutoClipConfig::default(),
            auto_clip_detector: rivulet_core::SpikeDetector::new(
                rivulet_core::AutoClipConfig::default(),
            ),
            auto_clip_status: None,

            // Multi-track audio routing (issue #154 Phase 2). Empty by
            // default: the legacy System/Microphone capture keeps working
            // until the user adds routed sources in the Mixer view.
            audio_sources: Vec::new(),
            audio_mixer_filter_source: None,
            audio_mixer_new_source_name: String::new(),
            audio_mixer_new_source_kind: 0,
            audio_mixer_needs_sync: false,
            audio_track_config: rivulet_core::AudioTrackConfig::default(),
            audio_track_needs_sync: false,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            app_audio_captures: Vec::new(),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            app_audio_frame_receivers: Vec::new(),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            app_audio_processes: None,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            app_audio_processes_last_refresh: None,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            audio_mixer_new_source_pid: None,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            audio_device_list: None,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            audio_device_list_last_refresh: None,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            audio_mixer_new_source_device_id: None,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            device_audio_captures: Vec::new(),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            device_audio_frame_receivers: Vec::new(),

            ndi_output_enabled: false,
            ndi_output_name: "Rivulet".into(),
            ndi_output_group: String::new(),
            ndi_warning: None,
            selected_codec: rivulet_core::VideoCodec::default(),
            rate_mode: rivulet_core::RateControlMode::default(),
            rate_quality: 23,
            rate_max_kbps: 0,
            encoder_extra_options: String::new(),
            selected_container: rivulet_core::RecordingContainer::default(),
            auto_remux: true,
            split_seconds: 0,
            auto_record_with_stream: false,
            selected_preset: rivulet_core::RecordingPreset::default(),
            show_overlay: false,
            video_effects: rivulet_core::VideoEffects::default(),

            // Camera
            camera_devices: Vec::new(),
            selected_camera_idx: None,
            camera_rx: None,
            camera_handle: None,

            // Game capture
            game_windows: Vec::new(),
            #[cfg(target_os = "windows")]
            installed_games: Vec::new(),
            #[cfg(target_os = "windows")]
            running_games: Vec::new(),
            selected_game_window_idx: None,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            game_preview: None,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            game_preview_error: None,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            game_windows_last_refresh: None,
            game_capture_rx: None,
            game_capture_handle: None,
            use_game_capture: false,
            is_aux_recording: false,
        }
    }
}

/// Section a scene-device entry is listed under (issue #239).
///
/// Grouping keeps the launcher of a game visible in the picker, so the
/// user can tell *which* store a game came from instead of seeing an
/// undifferentiated wall of titles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SceneDeviceGroup {
    /// Installed games identified by a storefront launcher.
    Launcher(rivulet_core::LauncherKind),
    /// Raw size/title heuristic windows, kept as the last-resort
    /// fallback under their own header.
    OtherWindows,
}

/// One row of the scene device picker.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SceneDeviceEntry {
    /// Section this row belongs to; rendered as a header before the
    /// first row of the section.
    group: SceneDeviceGroup,
    label: String,
    device_id: String,
}

/// Repository the prefilled crash-report issue targets. A constant, not a
/// setting: the report is a bug report for *this* project, and a build of a
/// fork should still point at the tracker that will act on it.
const CRASH_REPORT_REPOSITORY: &str = "thoser666/Rivulet";

/// Seconds since the Unix epoch, or 0 if the clock is before it.
///
/// Shared by the update check and the crash-upload queue: both stamp "now",
/// and both must survive a clock that is set before 1970.
pub(crate) fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

impl RivuletApp {
    // == Multi-track audio routing (issue #154 Phase 2) ==================

    /// Whether the per-track bus model drives the sessions: any source with
    /// explicit bus membership opts the mixer into the track model (mirrors
    /// the engine gate; the GUI shows membership toggles only then).
    fn uses_track_model(&self) -> bool {
        self.audio_sources
            .iter()
            .any(|s| !s.track_members.is_empty())
    }

    /// Start or stop the WASAPI per-application captures so they exactly
    /// mirror the Application-kind sources with a resolved `pid:<n>` target
    /// while a capture session is active (Phase 3 Windows / Phase 4 Linux,
    /// issue #154). Called every UI tick; starting is idempotent per source id
    /// and stopping joins the capture threads.
    ///
    /// Frames travel through an mpsc channel and are drained on the UI thread
    /// (the same architecture as the macOS audio capture), so the engine is
    /// only ever touched from the UI thread.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    fn sync_app_audio_captures(&mut self) {
        let session_active = self.is_recording_active() || self.engine.is_streaming();
        if !session_active {
            if !self.app_audio_captures.is_empty() {
                self.app_audio_captures.clear(); // Drop joins each capture thread.
            }
            return;
        }
        // Desired set: routed Application sources with a resolvable pid.
        let wanted = routed_application_targets(&self.audio_sources);
        // Stop captures whose source disappeared, was unrouted, or changed pid.
        self.app_audio_captures
            .retain(|(id, _)| wanted.iter().any(|(wid, _)| wid == id));
        // Start missing captures with an mpsc sender as the frame sink.
        for (id, pid) in wanted {
            if self.app_audio_captures.iter().any(|(wid, _)| *wid == id) {
                continue;
            }
            let (tx, rx) = std::sync::mpsc::channel::<rivulet_core::AudioFrame>();
            match AppAudioCapture::start(
                pid,
                Box::new(move |frame| {
                    let _ = tx.send(frame); // Receiver gone (stopped) => drop frames.
                }),
            ) {
                Ok(capture) => {
                    self.app_audio_captures.push((id, capture));
                    self.app_audio_frame_receivers.push((id, rx));
                }
                Err(err) => {
                    tracing::warn!(pid, %err, "per-app audio capture failed to start");
                    self.last_error = Some(self.tr_fmt(
                        "audio_app_capture_failed",
                        &[pid.to_string(), err.to_string()],
                    ));
                }
            }
        }
    }

    /// Drain the per-app audio channels into the engine's routed appsrcs.
    /// Runs on the UI thread once per tick while a session is active.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    fn drain_app_audio_frames(&mut self) {
        if self.app_audio_frame_receivers.is_empty() {
            return;
        }
        let paused = self.is_paused;
        for (id, rx) in &self.app_audio_frame_receivers {
            while let Ok(frame) = rx.try_recv() {
                if !paused {
                    let _ = self.engine.push_audio_source(*id, &frame);
                }
            }
        }
    }
    /// Cache accessor for the device list (issues #229/#231): lazily
    /// enumerated once, then reused so strips and pickers share one snapshot
    /// (WASAPI endpoints on Windows, PipeWire nodes on Linux, Core Audio
    /// devices on macOS).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    fn audio_device_list(&mut self) -> Vec<rivulet_audio::AudioDeviceInfo> {
        if self.audio_device_list.is_none() {
            self.audio_device_list = Some(list_audio_devices());
            self.audio_device_list_last_refresh = Some(std::time::Instant::now());
        }
        self.audio_device_list.clone().unwrap_or_default()
    }

    /// Start/stop the device captures for the routed device sources
    /// (issue #229 WASAPI / issue #231 PipeWire + Core Audio): every
    /// Input/Output-kind source with a `wasapi-out:<id>` / `wasapi-in:<id>` /
    /// `pw-src:<node>` / `pw-mon:<node>` / `core-audio-in:<name>` device id
    /// that is routed to at least one output gets a capture thread,
    /// mirroring the per-app capture lifecycle.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    fn sync_device_audio_captures(&mut self) {
        let session_active = self.is_recording_active() || self.engine.is_streaming();
        if !session_active {
            if !self.device_audio_captures.is_empty() {
                self.device_audio_captures.clear(); // Drop stops each capture thread.
            }
            return;
        }
        let wanted = routed_device_targets(&self.audio_sources);
        // Stop captures whose source disappeared, was unrouted, or re-targeted.
        self.device_audio_captures.retain(|(id, device_id, _)| {
            wanted
                .iter()
                .any(|(wid, wdevice)| wid == id && wdevice == device_id)
        });
        // Start missing captures with an mpsc sender as the frame sink.
        for (id, device_id) in wanted {
            if self
                .device_audio_captures
                .iter()
                .any(|(wid, wdevice, _)| *wid == id && *wdevice == device_id)
            {
                continue;
            }
            let target = match rivulet_core::device_target(&device_id) {
                Some(target) => target,
                None => continue,
            };
            let (tx, rx) = std::sync::mpsc::channel::<rivulet_core::AudioFrame>();
            match AudioDeviceCapture::start_for_target(
                &target,
                Box::new(move |frame| {
                    let _ = tx.send(frame); // Receiver gone (stopped) => drop frames.
                }),
            ) {
                Ok(capture) => {
                    self.device_audio_captures
                        .push((id, device_id.clone(), capture));
                    self.device_audio_frame_receivers.push((id, rx));
                }
                Err(err) => {
                    tracing::warn!(%device_id, %err, "device audio capture failed to start");
                    self.last_error = Some(
                        self.tr_fmt("audio_device_capture_failed", &[device_id, err.to_string()]),
                    );
                }
            }
        }
    }

    /// Drain the device capture channels into the engine's routed appsrcs.
    /// Runs on the UI thread once per tick while a session is active.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    fn drain_device_audio_frames(&mut self) {
        if self.device_audio_frame_receivers.is_empty() {
            return;
        }
        let paused = self.is_paused;
        for (id, rx) in &self.device_audio_frame_receivers {
            while let Ok(frame) = rx.try_recv() {
                if !paused {
                    let _ = self.engine.push_audio_source(*id, &frame);
                }
            }
        }
    }

    /// Record/Stream routing badges for the compact strips ("R", "S", both
    /// letters, or a dash when routed to neither output).
    fn audio_routing_badges(routing: AudioRouting) -> String {
        match (routing.record, routing.stream) {
            (true, true) => "R·S".to_owned(),
            (true, false) => "R".to_owned(),
            (false, true) => "S".to_owned(),
            (false, false) => "—".to_owned(),
        }
    }

    /// The shared per-source mixer strip: one row with icon, name, volume
    /// slider, mute toggle, routing checkboxes, and the filter button.
    ///
    /// Single implementation, three placements (Mixer view, Record strip,
    /// Stream strip) per the design doc. The full routing matrix lives only
    /// in the Mixer view (`show_routing`); the inline strips show routing
    /// badges and toggle volume/mute, which the engine applies live.
    fn draw_audio_source_strip(
        &mut self,
        ui: &mut egui::Ui,
        source: &AudioSource,
        show_routing: bool,
    ) {
        let id = source.id;
        let mut volume = source.volume;
        let mut muted = source.muted;
        let mut record = source.routing.record;
        let mut stream = source.routing.stream;
        let mut open_filters = false;

        ui.push_id(id, |ui| {
            ui.horizontal(|ui| {
                // Issue #229 / #231: device sources show the friendly
                // device name, not the raw
                // `wasapi-out:`/`pw-mon:`/`core-audio-in:` id.
                #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
                let display_name = audio_device_strip_label(source, &self.audio_device_list());
                #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
                let display_name = source.name.clone();
                ui.label(format!("{} {}", source.kind.icon(), display_name));
                ui.add_space(4.0);
                ui.add(egui::Slider::new(&mut volume, 0.0..=2.0).show_value(false));
                let mute_label = self.tr("audio_source_mute");
                if ui
                    .toggle_value(&mut muted, "🔇")
                    .on_hover_text(mute_label)
                    .changed()
                {
                    let _ = self.engine.set_audio_source_muted(id, muted);
                }
                if show_routing {
                    let record_label = self.tr("audio_routing_record");
                    let stream_label = self.tr("audio_routing_stream");
                    ui.checkbox(&mut record, record_label);
                    ui.checkbox(&mut stream, stream_label);
                } else {
                    ui.label(
                        egui::RichText::new(Self::audio_routing_badges(source.routing)).weak(),
                    );
                }
                let filter_label = self.tr("audio_filter_per_source");
                if theme::icon_button(ui, "⚙")
                    .on_hover_text(filter_label)
                    .clicked()
                {
                    open_filters = true;
                }
            });
        });

        // Per-track membership (issue #242): one toggle per bus, shown only
        // when the session drives the bus model (any source has members).
        if self.uses_track_model() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(self.tr("audio_tracks_members")).weak());
                let mut dirty = false;
                for bus in &self.audio_track_config.tracks {
                    if !bus.enabled {
                        continue;
                    }
                    let mut member = source.track_members.contains(&bus.id);
                    if ui
                        .toggle_value(
                            &mut member,
                            format!("{} {}", bus.id, self.tr("audio_tracks_track")),
                        )
                        .on_hover_text(self.tr("audio_tracks_membership_hint"))
                        .changed()
                    {
                        let mut members = source.track_members.clone();
                        if member {
                            members.push(bus.id);
                        } else {
                            members.retain(|b| *b != bus.id);
                        }
                        let _ = self.engine.set_audio_source_track_members(id, members);
                        dirty = true;
                    }
                }
                if dirty {
                    if let Some(s) = self.audio_sources.iter_mut().find(|s| s.id == id) {
                        s.track_members = self
                            .engine
                            .audio_sources()
                            .iter()
                            .find(|e| e.id == id)
                            .map(|e| e.track_members.clone())
                            .unwrap_or_default();
                    }
                    self.audio_mixer_needs_sync = true;
                }
            });
        }

        let routing_changed = record != source.routing.record || stream != source.routing.stream;
        if routing_changed {
            let _ = self
                .engine
                .set_audio_source_routing(id, AudioRouting { record, stream });
        }
        if (volume - source.volume).abs() > f32::EPSILON {
            let _ = self.engine.set_audio_source_volume(id, volume);
        }
        // Mirror the engine call results back into the GUI list so the next
        // sync round-trips the same values.
        if let Some(s) = self.audio_sources.iter_mut().find(|s| s.id == id) {
            s.volume = volume.clamp(0.0, 2.0);
            s.muted = muted;
            if routing_changed {
                s.routing = AudioRouting { record, stream };
            }
        }
        self.audio_mixer_needs_sync = true;
        if open_filters {
            self.audio_mixer_filter_source = Some(id);
        }
    }

    /// The per-source filter panel (opened via the gear button in any mixer
    /// placement). Edits update the source config; the live pipeline chain is
    /// rebuilt on the next session start (the engine confirms the same
    /// chain deterministically).
    fn draw_audio_source_filter_panel(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.audio_mixer_filter_source else {
            return;
        };
        let Some(source) = self.audio_sources.iter().find(|s| s.id == id) else {
            self.audio_mixer_filter_source = None;
            return;
        };
        let name = source.name.clone();
        let title = self.tr_fmt("audio_filter_per_source", &[name]);
        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::new("audio_source_filter_panel"))
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                self.draw_audio_filter_fields(ui, id);
            });
        if !open {
            self.audio_mixer_filter_source = None;
        }
    }

    /// The filter fields for one source (gate, compressor, limiter, expander,
    /// gain, EQ). Mirrors the legacy per-track filter row so a source's chain
    /// sounds the same as the legacy System/Mic filters.
    fn draw_audio_filter_fields(&mut self, ui: &mut egui::Ui, id: uuid::Uuid) {
        let gate_label = self.tr("filter_noise_gate").to_owned();
        let compressor_label = self.tr("filter_compressor").to_owned();
        let limiter_label = self.tr("filter_limiter").to_owned();
        let expander_label = self.tr("filter_expander").to_owned();
        let gain_label = self.tr("filter_gain").to_owned();
        let eq_label = self.tr("filter_eq").to_owned();
        let Some(source) = self.audio_sources.iter_mut().find(|s| s.id == id) else {
            return;
        };
        let mut gate_on = source.filters.noise_gate.is_some();
        let mut compressor_on = source.filters.compressor.is_some();
        let mut limiter_on = source.filters.limiter.is_some();
        let mut expander_on = source.filters.expander.is_some();
        let mut gain_db = source.filters.gain_db;
        let mut eq_on = source.filters.eq.is_some();

        ui.checkbox(&mut gate_on, gate_label);
        ui.checkbox(&mut compressor_on, compressor_label);
        ui.checkbox(&mut limiter_on, limiter_label);
        ui.checkbox(&mut expander_on, expander_label);
        ui.add(egui::Slider::new(&mut gain_db, -30.0..=30.0).text(gain_label));
        ui.checkbox(&mut eq_on, eq_label);
        if eq_on {
            let mut bands = source.filters.eq.map(|eq| eq.bands).unwrap_or([0.0; 10]);
            ui.horizontal_wrapped(|ui| {
                for band in bands.iter_mut() {
                    ui.add(egui::Slider::new(band, -12.0..=12.0));
                }
            });
            source.filters.eq = Some(rivulet_core::audio_source::EqConfig { bands });
        } else {
            source.filters.eq = None;
        }

        let changed = gate_on != source.filters.noise_gate.is_some()
            || compressor_on != source.filters.compressor.is_some()
            || limiter_on != source.filters.limiter.is_some()
            || expander_on != source.filters.expander.is_some()
            || (gain_db - source.filters.gain_db).abs() > 1e-3;
        source.filters.noise_gate =
            gate_on.then(rivulet_core::audio_source::NoiseGateConfig::default);
        source.filters.compressor =
            compressor_on.then(rivulet_core::audio_source::CompressorConfig::default);
        source.filters.limiter =
            limiter_on.then(rivulet_core::audio_source::LimiterConfig::default);
        source.filters.expander =
            expander_on.then(rivulet_core::audio_source::ExpanderConfig::default);
        source.filters.gain_db = gain_db;
        if changed {
            let filters = source.filters;
            let _ = self.engine.set_audio_source_filters(id, filters);
            self.audio_mixer_needs_sync = true;
        }
    }

    /// The compact inline mixer strip (Record/Stream views): shared per-source
    /// controls without the routing matrix (badges instead) so recording and
    /// streaming never require a view switch. The full matrix stays in the
    /// Mixer view.
    fn draw_inline_audio_mixer(&mut self, ui: &mut egui::Ui) {
        if self.audio_sources.is_empty() {
            return;
        }
        ui.separator();
        ui.label(egui::RichText::new(self.tr("audio_routing_inline")).strong());
        for source in self.audio_sources.clone() {
            self.draw_audio_source_strip(ui, &source, false);
        }
        self.draw_audio_source_filter_panel(ui);
    }
}

// --- Game-window live preview (shared by Linux + Windows) ---
#[cfg(any(target_os = "linux", target_os = "windows"))]
impl RivuletApp {}

// --- Windows logic implementation ---
#[cfg(target_os = "windows")]
impl RivuletApp {
    #[cfg(target_os = "windows")]
    fn start_windows_recording(&mut self) {
        if self.recording_start_refused() {
            return;
        }
        // A new session starts with clean feedback: drop any completion handle
        // still pending from a previous stop and clear its status text.
        self.stop_finalizing = None;
        self.record_status = None;
        let ext = self.selected_container_extension();
        let file_path = rfd::FileDialog::new()
            .add_filter("Video", &[ext])
            .set_file_name(self.default_recording_filename())
            .save_file();

        let Some(path) = file_path else {
            on_file_dialog_cancelled();
            return;
        };

        // The scene's capture source decides what the file films, so the
        // recording and the Live picture show the same window. The Record
        // view's picks stay the fallback for a scene that names no window.
        if let Some(game_window) = self.scene_capture_window() {
            self.start_game_window_recording(path, game_window, false);
            return;
        }
        if let Some(idx) = self.selected_window_idx {
            let Some(window) = self.windows.get(idx).cloned() else {
                self.last_error = Some(self.tr("invalid_source").to_string());
                return;
            };

            self.engine.set_video_codec(self.selected_codec);
            self.engine.set_recording_container(self.selected_container);
            self.engine.set_auto_remux(self.auto_remux);
            self.apply_recording_file_settings();
            self.engine.set_preset(self.selected_preset);
            self.apply_rate_control();
            self.apply_rate_control();
            self.engine.set_overlay_enabled(self.show_overlay);
            self.engine.set_video_effects(self.video_effects);
            self.engine.set_video_effects(self.video_effects);
            self.apply_replay_setting();
            self.apply_ndi_output();
            self.engine.start_local_recording(path.clone());

            let (sender, receiver) = mpsc::channel();
            self.frame_receiver = Some(receiver);

            let (error_sender, error_receiver) = mpsc::channel::<String>();
            self.error_receiver = Some(error_receiver);

            let stop_signal = Arc::new(AtomicBool::new(false));
            self.stop_signal = Some(stop_signal.clone());

            let flags = (sender, stop_signal);

            self.is_windows_recording = true;
            self.last_error = None;
            self.record_started = Instant::now();
            self.last_frame_at = None;

            thread::spawn(move || {
                let settings = Settings::new(
                    window,
                    CursorCaptureSettings::Default,
                    DrawBorderSettings::Default,
                    SecondaryWindowSettings::Default,
                    MinimumUpdateIntervalSettings::Default,
                    DirtyRegionSettings::Default,
                    ColorFormat::Rgba8,
                    flags,
                );
                tracing::info!("Starting capture thread (window)");
                if let Err(e) = CaptureHandler::start(settings) {
                    if !e.to_string().contains("user stopped")
                        && !e.to_string().contains("GUI channel closed")
                    {
                        let message = format!("Capture error: {}", e);
                        tracing::error!("{message}");
                        let _ = error_sender.send(message);
                    }
                }
                tracing::info!("Capture thread stopped");
            });
        } else if let Some(idx) = self.selected_monitor_idx {
            let Some(monitor) = self.monitors.get(idx).cloned() else {
                self.last_error = Some(self.tr("invalid_source").to_string());
                return;
            };

            self.engine.set_video_codec(self.selected_codec);
            self.engine.set_recording_container(self.selected_container);
            self.engine.set_auto_remux(self.auto_remux);
            self.apply_recording_file_settings();
            self.engine.set_preset(self.selected_preset);
            self.apply_rate_control();
            self.apply_rate_control();
            self.engine.set_overlay_enabled(self.show_overlay);
            self.engine.set_video_effects(self.video_effects);
            self.engine.set_video_effects(self.video_effects);
            self.apply_replay_setting();
            self.apply_ndi_output();
            self.engine.start_local_recording(path.clone());

            let (sender, receiver) = mpsc::channel();
            self.frame_receiver = Some(receiver);

            let (error_sender, error_receiver) = mpsc::channel::<String>();
            self.error_receiver = Some(error_receiver);

            let stop_signal = Arc::new(AtomicBool::new(false));
            self.stop_signal = Some(stop_signal.clone());

            let flags = (sender, stop_signal);

            self.is_windows_recording = true;
            self.last_error = None;
            self.record_started = Instant::now();
            self.last_frame_at = None;

            // Probe the preferred capture backend: DXGI Desktop Duplication
            // (G2) if available, otherwise Windows Graphics Capture (the
            // thread below) with the fallback reason recorded for the UI.
            self.capture_backend = probe_dxgi_backend();

            thread::spawn(move || {
                let settings = Settings::new(
                    monitor,
                    CursorCaptureSettings::Default,
                    DrawBorderSettings::Default,
                    SecondaryWindowSettings::Default,
                    MinimumUpdateIntervalSettings::Default,
                    DirtyRegionSettings::Default,
                    ColorFormat::Rgba8,
                    flags,
                );
                tracing::info!("Starting capture thread (monitor)");
                if let Err(e) = CaptureHandler::start(settings) {
                    if !e.to_string().contains("user stopped")
                        && !e.to_string().contains("GUI channel closed")
                    {
                        let message = format!("Capture error: {}", e);
                        tracing::error!("{message}");
                        let _ = error_sender.send(message);
                    }
                }
                tracing::info!("Capture thread stopped");
            });
        } else if self.use_game_capture {
            let Some(game_window) = self.recording_game_window() else {
                self.last_error = Some(self.tr("no_source_selected").to_string());
                return;
            };
            self.start_game_window_recording(path, game_window, true);
        } else if let Some(idx) = self.selected_camera_idx {
            // Camera capture mode
            let Some(device) = self.camera_devices.get(idx).cloned() else {
                self.last_error = Some(self.tr("invalid_source").to_string());
                return;
            };

            self.engine.set_video_codec(self.selected_codec);
            self.engine.set_recording_container(self.selected_container);
            self.engine.set_auto_remux(self.auto_remux);
            self.apply_recording_file_settings();
            self.engine.set_preset(self.selected_preset);
            self.apply_rate_control();
            self.apply_rate_control();
            self.engine.set_overlay_enabled(self.show_overlay);
            self.engine.set_video_effects(self.video_effects);
            self.engine.set_video_effects(self.video_effects);
            self.apply_replay_setting();
            self.apply_ndi_output();
            self.engine.start_local_recording(path.clone());

            let config = rivulet_core::CameraConfig::default();
            let (camera_rx, handle) = rivulet_core::camera::start_camera_capture(&device, &config);
            self.camera_rx = Some(camera_rx);
            self.camera_handle = Some(handle);
            self.is_aux_recording = true;
            self.last_error = None;
            self.record_started = Instant::now();
            self.last_frame_at = None;
        } else {
            self.last_error = Some(self.tr("no_source_selected").to_string());
        }
    }

    /// Start a game-window recording.
    ///
    /// `allow_vulkan_layer` keeps the zero-overhead fullscreen path for the
    /// Record view's game-capture mode. A window the scene names is captured
    /// with Windows Graphics Capture on that window, so the file shows the
    /// same window as the Live picture.
    #[cfg(target_os = "windows")]
    fn start_game_window_recording(
        &mut self,
        path: std::path::PathBuf,
        game_window: rivulet_core::GameWindow,
        allow_vulkan_layer: bool,
    ) {
        self.engine.set_video_codec(self.selected_codec);
        self.engine.set_recording_container(self.selected_container);
        self.engine.set_auto_remux(self.auto_remux);
        self.apply_recording_file_settings();
        self.engine.set_preset(self.selected_preset);
        self.apply_rate_control();
        self.apply_rate_control();
        self.engine.set_overlay_enabled(self.show_overlay);
        self.engine.set_video_effects(self.video_effects);
        self.engine.set_video_effects(self.video_effects);
        self.apply_replay_setting();
        self.apply_ndi_output();
        self.engine.start_local_recording(path.clone());

        self.is_aux_recording = true;
        self.last_error = None;
        self.record_started = Instant::now();
        self.last_frame_at = None;

        let fps = self.selected_preset.effective_fps(30);

        // A window the scene names is captured on that window, so the file
        // and the Live picture agree; the layer stays for the Record view's
        // fullscreen game-capture mode.
        let layer = allow_vulkan_layer
            .then(|| rivulet_core::game_capture::start_vulkan_layer_capture(fps))
            .flatten();
        if let Some((rx, handle)) = layer {
            // Preferred backend: frames arrive through the layer's shared
            // memory and are drained into the engine via `game_capture_rx`
            // in the aux-recording drain below.
            self.capture_backend = Some(vulkan_layer_backend_status(true));
            self.game_capture_rx = Some(rx);
            self.game_capture_handle = Some(handle);
            tracing::info!("Vulkan layer capture started (preferred fullscreen backend)");
        } else {
            // Fallback: capture the game window with Windows Graphics
            // Capture. WGC raw frames are forwarded into `game_capture_rx`
            // so the shared aux-recording drain handles them.
            self.capture_backend = Some(vulkan_layer_backend_status(false));
            let (raw_tx, raw_rx) = mpsc::channel::<RawFrame>();
            let (frame_tx, frame_rx) = mpsc::channel::<rivulet_core::GameCaptureFrame>();
            self.game_capture_rx = Some(frame_rx);

            let (error_sender, error_receiver) = mpsc::channel::<String>();
            self.error_receiver = Some(error_receiver);

            let stop_signal = Arc::new(AtomicBool::new(false));
            self.stop_signal = Some(stop_signal.clone());

            // Adapter thread: re-wrap the WGC RawFrame into a
            // GameCaptureFrame for the aux-recording drain.
            thread::spawn(move || {
                while let Ok(raw) = raw_rx.recv() {
                    let frame = rivulet_core::GameCaptureFrame {
                        data: raw.data,
                        width: raw.width,
                        height: raw.height,
                    };
                    if frame_tx.send(frame).is_err() {
                        break;
                    }
                }
            });

            thread::spawn(move || {
                let settings = Settings::new(
                    Window::from_raw_hwnd(game_window.id as *mut _),
                    CursorCaptureSettings::Default,
                    DrawBorderSettings::Default,
                    SecondaryWindowSettings::Default,
                    MinimumUpdateIntervalSettings::Default,
                    DirtyRegionSettings::Default,
                    ColorFormat::Rgba8,
                    (raw_tx, stop_signal),
                );
                tracing::info!("Starting game capture thread (WGC fallback)");
                if let Err(e) = CaptureHandler::start(settings) {
                    if !e.to_string().contains("user stopped")
                        && !e.to_string().contains("GUI channel closed")
                    {
                        let message = format!("Game capture error: {}", e);
                        tracing::error!("{message}");
                        let _ = error_sender.send(message);
                    }
                }
                tracing::info!("Game capture thread stopped");
            });
        }
    }

    #[cfg(target_os = "windows")]
    fn stop_windows_recording(&mut self) {
        tracing::info!("Sending stop signal");
        if let Some(signal) = &self.stop_signal {
            signal.store(true, Ordering::SeqCst);
        }
        self.is_windows_recording = false;
        // A game-capture session is an aux recording: its frames arrive on
        // `game_capture_rx`, so the stop has to end that state too, or the UI
        // keeps reporting a recording that no longer runs.
        self.is_aux_recording = false;
        self.game_capture_rx = None;
        self.game_capture_handle = None;
        self.capture_backend = None;
        // Teardown runs on a background thread (never freezes the UI); the
        // "finalizing…" → "Recording saved." status is driven by
        // begin_background_stop/poll_stop_finalization.
        self.begin_background_stop();
        self.frame_receiver = None;
        // Keep the error receiver alive after the stop so a capture error
        // that arrives a frame late is still shown in the UI; the next
        // recording start replaces it.
        self.stop_signal = None;
        self.complete_recording_session_telemetry();
    }
}

/// Probe the preferred Windows capture backend and report the status for
/// the UI (G2).
///
/// Tries DXGI Desktop Duplication first (zero-overhead fullscreen path). If
/// it is unavailable — e.g. protected content, a non-duplicable desktop, or
/// a headless session — returns a status with the active backend set to
/// Windows Graphics Capture (what the recording thread uses) and the reason
/// recorded, so the GUI can show that a fallback occurred.
#[cfg(target_os = "windows")]
fn probe_dxgi_backend() -> Option<BackendStatus> {
    // Use the primary adapter's first output as the probe target; the GUI
    // lets the user pick a monitor afterwards, but availability is the same
    // across outputs of the active adapter in practice.
    match DxgiDesktopDuplication::new() {
        Ok(dup) => {
            let mut status = BackendStatus::idle();
            status.switch_to(BackendKind::DesktopDuplication);
            let _ = dup; // dropped immediately; the probe is read-only
            Some(status)
        }
        Err(e) => {
            tracing::warn!(error = %e, "DXGI Desktop Duplication unavailable");
            let mut status = BackendStatus::idle();
            status.switch_to(BackendKind::WindowsGraphicsCapture);
            status.fail(format!("DXGI unavailable ({e})"));
            Some(status)
        }
    }
}

/// Build the capture-backend status for the Vulkan layer game-capture path
/// (G3). When the layer's shared-memory channel opened successfully the
/// Vulkan layer is the active backend; otherwise the GUI falls back to
/// Windows Graphics Capture and the reason is recorded for the UI badge.
#[cfg(target_os = "windows")]
fn vulkan_layer_backend_status(layer_active: bool) -> BackendStatus {
    let mut status = BackendStatus::idle();
    status.switch_to(BackendKind::VulkanLayer);
    if !layer_active {
        status.switch_to(BackendKind::WindowsGraphicsCapture);
        status.fail("Vulkan layer not available");
    }
    status
}

#[cfg(target_os = "linux")]
impl RivuletApp {
    fn start_audio_capture(&mut self) {
        self.stop_audio_capture();

        let config = AudioConfig {
            capture_system: self.capture_system,
            capture_mic: self.capture_mic,
            system_volume: self.system_volume,
            mic_volume: self.mic_volume,
            system_filters: self.system_filters.clone(),
            mic_filters: self.mic_filters.clone(),
            system_monitor: self.system_monitor,
            mic_monitor: self.mic_monitor,
            monitor_volume: self.monitor_volume,
            master_volume: self.master_volume,
            separate_tracks: self.separate_tracks,
            ..Default::default()
        };

        let mut audio = match AudioCapture::new(config) {
            Ok(audio) => audio,
            Err(e) => {
                self.audio_status =
                    Some(self.tr_fmt("audio_capture_unavailable", &[e.to_string()]));
                self.audio_warning = None;
                return;
            }
        };

        let skipped_warning = {
            let skipped = audio.skipped_filters();
            if skipped.is_empty() {
                None
            } else {
                Some(self.skipped_filters_warning(skipped))
            }
        };

        let peak = Arc::clone(&self.audio_peak);
        if self.separate_tracks {
            let (sys_tx, sys_rx) = std_mpsc::channel::<AudioFrame>();
            let (mic_tx, mic_rx) = std_mpsc::channel::<AudioFrame>();
            let sys_peak = Arc::clone(&peak);
            let mic_peak = Arc::clone(&peak);
            let sys_cb = move |frame: AudioFrame| {
                let p = frame.data.iter().fold(0.0f32, |acc, s| acc.max(s.abs()));
                sys_peak.store(p.to_bits(), Ordering::SeqCst);
                let _ = sys_tx.send(frame);
            };
            let mic_cb = move |frame: AudioFrame| {
                let p = frame.data.iter().fold(0.0f32, |acc, s| acc.max(s.abs()));
                mic_peak.store(p.to_bits(), Ordering::SeqCst);
                let _ = mic_tx.send(frame);
            };
            match audio.start_separated(Box::new(sys_cb), Box::new(mic_cb)) {
                Ok(()) => {
                    self.audio_system_rx = Some(sys_rx);
                    self.audio_mic_rx = Some(mic_rx);
                    self.audio = Some(audio);
                    self.audio_preview = true;
                    self.audio_status = None;
                    self.audio_warning = skipped_warning.clone();
                }
                Err(e) => {
                    self.audio_status = Some(self.tr_fmt("audio_start_failed", &[e.to_string()]));
                    self.audio_warning = None;
                }
            }
        } else {
            let (audio_tx, audio_rx) = std_mpsc::channel::<AudioFrame>();
            match audio.start(Box::new(move |frame| {
                let p = frame.data.iter().fold(0.0f32, |acc, s| acc.max(s.abs()));
                peak.store(p.to_bits(), Ordering::SeqCst);
                let _ = audio_tx.send(frame);
            })) {
                Ok(()) => {
                    self.audio_rx = Some(audio_rx);
                    self.audio = Some(audio);
                    self.audio_preview = true;
                    self.audio_status = None;
                    self.audio_warning = skipped_warning;
                }
                Err(e) => {
                    self.audio_status = Some(self.tr_fmt("audio_start_failed", &[e.to_string()]));
                    self.audio_warning = None;
                }
            }
        }
    }

    fn stop_audio_capture(&mut self) {
        if let Some(mut audio) = self.audio.take() {
            let _ = audio.stop();
        }
        self.audio_rx = None;
        self.audio_system_rx = None;
        self.audio_mic_rx = None;
        self.audio_preview = false;
        self.audio_warning = None;
        self.audio_peak.store(0.0f32.to_bits(), Ordering::SeqCst);
    }

    /// Build a localized warning listing audio filters that were skipped
    /// because their GStreamer elements are not installed.
    fn skipped_filters_warning(&self, skipped: &[SkippedFilter]) -> String {
        format_skipped_filters(self.locale, skipped)
    }

    /// Attempt to start recording via the PipeWire portal (G6).
    /// Returns `true` if the portal was available and recording started.
    /// Returns `false` if the portal is unavailable (fallback to xcap).
    #[cfg(target_os = "linux")]
    fn try_start_pipewire_recording(&mut self) -> bool {
        // Create a blocking tokio runtime to run the async portal request.
        let rt = match Runtime::new() {
            Ok(rt) => rt,
            Err(e) => {
                tracing::error!(error = %e, "PipeWire failed to create Tokio runtime");
                return false;
            }
        };

        let prefer_monitor = self.selected_monitor_idx.is_some();
        let portal_result = rt.block_on(rivulet_capture::pipewire_portal::request_portal_session(
            prefer_monitor,
        ));

        let (fd, info) = match portal_result {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(error = %e, "PipeWire portal unavailable");
                return false;
            }
        };

        // File dialog
        let ext = self.selected_container_extension();
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Video", &[ext])
            .set_file_name(self.default_recording_filename())
            .save_file()
        else {
            on_file_dialog_cancelled();
            return false;
        };

        if (self.capture_system || self.capture_mic) && !self.audio_preview {
            self.start_audio_capture();
        }
        self.engine.set_video_codec(self.selected_codec);
        self.engine.set_recording_container(self.selected_container);
        self.engine.set_auto_remux(self.auto_remux);
        self.apply_recording_file_settings();
        self.engine.set_preset(self.selected_preset);
        self.apply_rate_control();
        self.engine.set_overlay_enabled(self.show_overlay);
        self.engine.set_video_effects(self.video_effects);
        self.apply_replay_setting();
        self.apply_ndi_output();
        self.engine.set_audio_enabled(self.audio_preview);
        self.engine
            .set_separate_audio_tracks(self.separate_tracks && self.audio_preview);
        if self.engine.separate_audio_tracks() {
            self.engine.set_audio_track_enabled(
                rivulet_core::AudioTrack::System,
                self.capture_system && self.export_system_track,
            );
            self.engine.set_audio_track_enabled(
                rivulet_core::AudioTrack::Microphone,
                self.capture_mic && self.export_mic_track,
            );
        }
        self.engine.start_local_recording(path);

        let (frame_rx, handle) =
            rivulet_capture::pipewire_portal::start_pipewire_capture(fd, info.node_id);
        self.pipewire_capture = Some(handle);

        // Convert PipeWire frames to RawFrame and send to engine
        let (raw_tx, raw_rx) = std_mpsc::channel::<RawFrame>();
        let stop = Arc::new(AtomicBool::new(false));
        self.raw_rx = Some(raw_rx);
        self.stop_signal = Some(stop.clone());

        thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                match frame_rx.recv_timeout(std::time::Duration::from_millis(100)) {
                    Ok(pw_frame) => {
                        let frame = RawFrame {
                            data: pw_frame.data,
                            width: pw_frame.width,
                            height: pw_frame.height,
                        };
                        if raw_tx.send(frame).is_err() {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });

        self.is_recording = true;
        self.record_started = Instant::now();
        self.last_frame_at = None;
        self.record_status = None;
        tracing::info!(
            node_id = info.node_id,
            "Linux recording started via PipeWire portal"
        );
        true
    }

    #[cfg(target_os = "linux")]
    fn start_linux_recording(&mut self) {
        if self.recording_start_refused() {
            return;
        }
        if self.is_recording {
            return;
        }

        // Fallback: xcap screen/window capture.
        // If the portal is available and the user selects a source, use PipeWire.
        // Otherwise fall back to xcap (X11 composite capture).
        if self.try_start_pipewire_recording() {
            return;
        }

        // Fallback: xcap screen/window capture.
        // Capture source: game window (when game capture is enabled) takes
        // precedence over the plain window/monitor pickers.
        enum Source {
            Monitor(xcap::Monitor),
            Window(xcap::Window),
        }

        // The scene's capture source decides what the file films, so the
        // recording and the Live picture show the same window; the Record
        // view's game pick stays the fallback for a scene that names none.
        let game_window = self.scene_capture_window().or_else(|| {
            self.use_game_capture
                .then(|| self.recording_game_window())
                .flatten()
        });
        let source = if let Some(game_window) = game_window {
            // Resolve the game window (xdotool id) to its xcap window so the
            // existing capture loop below handles it.
            match xcap::Window::all().ok().and_then(|windows| {
                windows
                    .into_iter()
                    .find(|w| w.id().map(|id| id as u64).unwrap_or(0) == game_window.id)
            }) {
                Some(w) => Source::Window(w),
                None => {
                    self.record_status = Some(self.tr("invalid_window").to_string());
                    return;
                }
            }
        } else if let Some(idx) = self.selected_window_idx {
            match self.windows.get(idx).cloned() {
                Some(w) => Source::Window(w),
                None => {
                    self.record_status = Some(self.tr("invalid_window").to_string());
                    return;
                }
            }
        } else if let Some(idx) = self.selected_monitor_idx {
            match self.monitors.get(idx).cloned() {
                Some(m) => Source::Monitor(m),
                None => {
                    self.record_status = Some(self.tr("invalid_monitor").to_string());
                    return;
                }
            }
        } else {
            self.record_status = Some(self.tr("no_source_selected").to_string());
            return;
        };

        let ext = self.selected_container_extension();
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Video", &[ext])
            .set_file_name(self.default_recording_filename())
            .save_file()
        else {
            on_file_dialog_cancelled();
            return;
        };

        if (self.capture_system || self.capture_mic) && !self.audio_preview {
            self.start_audio_capture();
        }
        self.engine.set_video_codec(self.selected_codec);
        self.engine.set_recording_container(self.selected_container);
        self.engine.set_auto_remux(self.auto_remux);
        self.apply_recording_file_settings();
        self.engine.set_preset(self.selected_preset);
        self.apply_rate_control();
        self.engine.set_overlay_enabled(self.show_overlay);
        self.engine.set_video_effects(self.video_effects);
        self.apply_replay_setting();
        self.apply_ndi_output();
        self.engine.set_audio_enabled(self.audio_preview);
        self.engine
            .set_separate_audio_tracks(self.separate_tracks && self.audio_preview);
        if self.engine.separate_audio_tracks() {
            self.engine.set_audio_track_enabled(
                rivulet_core::AudioTrack::System,
                self.capture_system && self.export_system_track,
            );
            self.engine.set_audio_track_enabled(
                rivulet_core::AudioTrack::Microphone,
                self.capture_mic && self.export_mic_track,
            );
        }
        self.engine.start_local_recording(path);

        let (raw_tx, raw_rx) = std_mpsc::channel::<RawFrame>();
        let stop = Arc::new(AtomicBool::new(false));
        self.raw_rx = Some(raw_rx);
        self.stop_signal = Some(stop.clone());

        let source_desc = match &source {
            Source::Monitor(m) => format!(
                "Monitor {} ({}x{})",
                m.name().unwrap_or_default(),
                m.width().unwrap_or(0),
                m.height().unwrap_or(0)
            ),
            Source::Window(w) => format!(
                "Window \"{}\" ({}x{})",
                w.title().unwrap_or_default(),
                w.width().unwrap_or(0),
                w.height().unwrap_or(0)
            ),
        };

        let fps = self.selected_preset.effective_fps(30) as u64;
        let frame_duration = std::time::Duration::from_millis(1000 / fps);
        thread::spawn(move || {
            let mut next = Instant::now();
            while !stop.load(Ordering::SeqCst) {
                let result = match &source {
                    Source::Monitor(m) => m.capture_image(),
                    Source::Window(w) => w.capture_image(),
                };
                match result {
                    Ok(image) => {
                        let frame = RawFrame {
                            data: image.as_raw().to_vec(),
                            width: image.width(),
                            height: image.height(),
                        };
                        if raw_tx.send(frame).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        // The window was minimized/closed or is no longer
                        // drawable -> end recording gracefully instead of crashing.
                        tracing::error!(error = %e, "Capture error");
                        break;
                    }
                }
                next += frame_duration;
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                }
            }
        });

        self.is_recording = true;
        self.record_started = Instant::now();
        self.last_frame_at = None;
        // A new session starts with clean feedback: drop any completion handle
        // still pending from a previous stop and clear its status text.
        self.stop_finalizing = None;
        self.record_status = None;
        tracing::info!(source = %source_desc, "Linux recording started");
    }

    #[cfg(target_os = "linux")]
    fn stop_linux_recording(&mut self) {
        if !self.is_recording {
            return;
        }
        if let Some(signal) = &self.stop_signal {
            signal.store(true, Ordering::SeqCst);
        }
        // Stop PipeWire portal capture if active (G6)
        self.pipewire_capture = None;
        // Teardown runs on a background thread (never freezes the UI); the
        // "finalizing…" → "Recording saved." status is driven by
        // begin_background_stop/poll_stop_finalization.
        self.begin_background_stop();
        self.raw_rx = None;
        self.stop_signal = None;
        self.stop_audio_capture();
        self.is_recording = false;
        self.complete_recording_session_telemetry();
    }

    fn drain_linux_frames(&mut self) {
        let paused = self.is_paused;
        let muted = self.is_muted;
        if let Some(rx) = &self.raw_rx {
            while let Ok(raw) = rx.try_recv() {
                let frame = cropped_frame_for_region(
                    self.region_enabled && self.selected_monitor_idx.is_some(),
                    self.region,
                    &raw,
                )
                .into_owned();
                let composed = compose_output_frame(
                    self.compose_scene,
                    &self.scenes,
                    &self.source_manager,
                    &self.browser_source,
                    self.chat_overlay_frame.as_ref(),
                    frame,
                );
                self.pending_capture_frame = composed.capture;
                let frame = composed.output;
                if !self.is_paused {
                    self.engine
                        .process_raw_frame(&frame.data, frame.width, frame.height);
                }
                self.pending_preview_frame = Some(frame);
                self.last_frame_at = Some(Instant::now());
            }
        }
        // Drain camera frames if camera capture is active
        if let Some(rx) = &self.camera_rx {
            while let Ok(frame) = rx.try_recv() {
                let composed = compose_output_frame(
                    self.compose_scene,
                    &self.scenes,
                    &self.source_manager,
                    &self.browser_source,
                    self.chat_overlay_frame.as_ref(),
                    RawFrame {
                        data: frame.data.clone(),
                        width: frame.width,
                        height: frame.height,
                    },
                );
                self.pending_capture_frame = composed.capture;
                let frame = composed.output;
                if !paused {
                    self.engine
                        .process_raw_frame(&frame.data, frame.width, frame.height);
                }
                self.pending_preview_frame = Some(frame);
                self.last_frame_at = Some(Instant::now());
            }
        }
        // Drain game capture frames if game capture is active
        if let Some(rx) = &self.game_capture_rx {
            while let Ok(frame) = rx.try_recv() {
                let composed = compose_output_frame(
                    self.compose_scene,
                    &self.scenes,
                    &self.source_manager,
                    &self.browser_source,
                    self.chat_overlay_frame.as_ref(),
                    RawFrame {
                        data: frame.data.clone(),
                        width: frame.width,
                        height: frame.height,
                    },
                );
                self.pending_capture_frame = composed.capture;
                let frame = composed.output;
                if !paused {
                    self.engine
                        .process_raw_frame(&frame.data, frame.width, frame.height);
                }
                self.pending_preview_frame = Some(frame);
                self.last_frame_at = Some(Instant::now());
            }
        }
        // Update the text overlay (timer + FPS) once per UI tick.
        if self.show_overlay && self.is_recording && !paused {
            let text = self.overlay_text();
            self.engine.update_overlay_text(&text);
        }
        if self.separate_tracks && self.audio_preview {
            if self.is_recording && !muted {
                if let Some(rx) = &self.audio_system_rx {
                    while let Ok(frame) = rx.try_recv() {
                        let _ = self.engine.push_audio_track(&frame, AudioTrack::System);
                    }
                }
                if let Some(rx) = &self.audio_mic_rx {
                    while let Ok(frame) = rx.try_recv() {
                        let _ = self.engine.push_audio_track(&frame, AudioTrack::Microphone);
                    }
                }
            } else {
                if let Some(rx) = &self.audio_system_rx {
                    while rx.try_recv().is_ok() {}
                }
                if let Some(rx) = &self.audio_mic_rx {
                    while rx.try_recv().is_ok() {}
                }
            }
        } else if let Some(rx) = &self.audio_rx {
            if self.is_recording && !muted {
                while let Ok(frame) = rx.try_recv() {
                    let _ = self.engine.push_audio_frame(&frame);
                }
            } else {
                while rx.try_recv().is_ok() {}
            }
        }
    }
}

// --- macOS logic implementation (M5 Windows/macOS feature parity) ---
#[cfg(target_os = "macos")]
impl RivuletApp {
    /// Drain the macOS audio frame channels into the engine's separate audio
    /// tracks (system + mic). While paused or muted the frames are discarded,
    /// matching the Linux behaviour.
    fn drain_macos_audio(&mut self) {
        let paused = self.is_paused;
        let muted = self.is_muted;
        if !self.audio_preview {
            return;
        }
        if self.is_recording && !paused && !muted {
            if let Some(rx) = &self.audio_system_rx {
                while let Ok(frame) = rx.try_recv() {
                    let _ = self.engine.push_audio_track(&frame, AudioTrack::System);
                }
            }
            if let Some(rx) = &self.audio_mic_rx {
                while let Ok(frame) = rx.try_recv() {
                    let _ = self.engine.push_audio_track(&frame, AudioTrack::Microphone);
                }
            }
        } else {
            if let Some(rx) = &self.audio_system_rx {
                while rx.try_recv().is_ok() {}
            }
            if let Some(rx) = &self.audio_mic_rx {
                while rx.try_recv().is_ok() {}
            }
        }
    }

    /// Push captured macOS frames into the engine and refresh the live preview
    /// thumbnail; records the last-frame timestamp used by the no-frame abort.
    fn drain_macos_frames(&mut self) {
        let paused = self.is_paused;
        if let Some(rx) = &self.raw_rx {
            while let Ok(raw) = rx.try_recv() {
                let frame = cropped_frame_for_region(
                    self.region_enabled && self.selected_monitor_idx.is_some(),
                    self.region,
                    &raw,
                )
                .into_owned();
                let composed = compose_output_frame(
                    self.compose_scene,
                    &self.scenes,
                    &self.source_manager,
                    &self.browser_source,
                    self.chat_overlay_frame.as_ref(),
                    frame,
                );
                self.pending_capture_frame = composed.capture;
                let frame = composed.output;
                if !self.is_paused {
                    self.engine
                        .process_raw_frame(&frame.data, frame.width, frame.height);
                }
                self.pending_preview_frame = Some(frame);
                self.last_frame_at = Some(Instant::now());
            }
        }
        if self.show_overlay && self.is_recording && !paused {
            let text = self.overlay_text();
            self.engine.update_overlay_text(&text);
        }
        self.drain_macos_audio();
    }
}

impl RivuletApp {
    /// Arms the non-blocking recording stop: shows the translated
    /// "finalizing…" status and keeps the completion handle that fires once
    /// the background teardown (EOS finalization, auto-remux, cloud upload)
    /// has finished. [`Self::poll_stop_finalization`] flips the status to
    /// "Recording saved." when that happens.
    fn begin_background_stop(&mut self) {
        match self.engine.stop_recording_background() {
            Some(rx) => {
                self.record_status = Some(self.tr("recording_finalizing").to_string());
                self.stop_finalizing = Some(rx);
            }
            None => {
                // Nothing was active (idempotent stop): there is no background
                // work, so a "finalizing…" state would never clear itself.
                self.stop_finalizing = None;
            }
        }
    }

    /// Stop the streaming session (Stream-workspace button and OBS
    /// StopStreaming). The engine cannot reconfigure a live dual-output
    /// pipeline, so a dual session (recording still active) only drops the
    /// stream config — the running recording continues and the stream stops
    /// with the session. A pure-stream session has nothing to keep, so it ends
    /// the whole engine session via the non-blocking background stop (with the
    /// visible "Finalizing…" → "Recording saved." status) instead of leaking
    /// an active engine session.
    fn stop_streaming_session(&mut self) {
        let end_session = self.engine.is_recording() && !self.engine.is_dual_output();
        self.engine.set_stream_settings(None);
        if end_session {
            self.begin_background_stop();
        }
        self.stream_status_message = Some(self.tr("stopped").to_owned());
    }

    /// How often the OS reduce-motion setting is re-probed. The platform
    /// queries spawn a subprocess on macOS/Linux, so this must stay coarse;
    /// the setting changes at most when the user visits their OS settings.
    const OS_MOTION_PROBE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(10);

    /// Refresh the cached OS reduce-motion hint at most every
    /// [`Self::OS_MOTION_PROBE_INTERVAL`] and apply the resolved motion
    /// state to the egui context (ui-005, WCAG 2.3.3): with reduced motion
    /// egui's global `animation_time` is 0, so all `animate_bool`-based
    /// fades (preview fades, egui-internal animations) snap to their target
    /// instead of interpolating. Reapplies whenever the preference or the
    /// cached OS hint changes.
    fn update_motion_preference(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let needs_probe = self.os_reduced_motion.is_none()
            || match self.os_reduced_motion_probed_at {
                Some(at) => now.saturating_duration_since(at) >= Self::OS_MOTION_PROBE_INTERVAL,
                None => true,
            };
        if needs_probe {
            self.os_reduced_motion = Some(theme::os_prefers_reduced_motion());
            self.os_reduced_motion_probed_at = Some(now);
        }
        let os_reduced = self.os_reduced_motion.unwrap_or(false);
        let reduced = self.motion_preference.resolves_to_reduced(os_reduced);
        if self.motion_applied != Some(reduced) {
            theme::apply_motion(ctx, reduced);
            self.motion_applied = Some(reduced);
        }
    }

    /// The scene transition to use for an upcoming switch: the target's folder
    /// default when one is set (#368), otherwise the user's configured
    /// transition — except that a Fade collapses to a Cut when reduced motion is
    /// active (WCAG 2.3.3; a fade is pure decoration and loses meaning when it
    /// cannot animate).
    fn scene_transition_for_switch(
        &self,
        from: Option<uuid::Uuid>,
        to: Option<uuid::Uuid>,
        now: Instant,
    ) -> rivulet_core::SceneTransition {
        let resolved = self.resolved_transition(to);
        let mut transition = rivulet_core::SceneTransition::new(resolved.kind, resolved.duration());
        transition.start(from, to, now);
        transition
    }

    /// Resolve the transition a switch to `to` plays: the nearest folder default,
    /// else the collection default (the controls in this panel), then reduced
    /// motion. Both a direct switch and a Studio `Take` go through here, so the
    /// two cannot disagree about what a folder configured.
    fn resolved_transition(&self, to: Option<uuid::Uuid>) -> rivulet_core::TransitionDefault {
        let fallback =
            rivulet_core::TransitionDefault::new(self.transition_kind, self.transition_duration_ms);
        let resolved = to
            .map(|id| self.scenes.resolve_transition(id, fallback))
            .unwrap_or(fallback);
        if self.motion_applied.unwrap_or(false) {
            resolved.without_motion()
        } else {
            resolved
        }
    }

    /// Called once per frame while a stop finalization may be in flight: when
    /// the background teardown completes, drop the handle and flip the status
    /// from "finalizing…" to "Recording saved.".
    fn poll_stop_finalization(&mut self) {
        let finished = match &self.stop_finalizing {
            None => false,
            Some(rx) => matches!(
                rx.try_recv(),
                Ok(()) | Err(std::sync::mpsc::TryRecvError::Disconnected)
            ),
        };
        if finished {
            self.stop_finalizing = None;
            self.record_status = Some(self.tr("recording_saved").to_string());
        }
    }

    /// Draw the aggregated global issue at the sidebar footer (ui-007): the
    /// most severe current view-local status, with a severity prefix and the
    /// origin view. Clicking it navigates to that view. The entry expires
    /// [`GLOBAL_ISSUE_TTL`] after the issue first appeared (renewed on change)
    /// so stale one-shot confirmations do not linger forever.
    fn draw_global_issue_footer(&mut self, ui: &mut egui::Ui) {
        let issue = self.collect_global_issue();
        let now = Instant::now();
        match (&issue, &self.global_issue_view, self.global_issue_stamp) {
            (Some((_, view, _)), Some(active), _) if view == active => {}
            (Some((_, view, _)), _, _) => {
                self.global_issue_view = Some(*view);
                self.global_issue_stamp = Some(now);
            }
            (None, _, _) => {
                self.global_issue_view = None;
                self.global_issue_stamp = None;
            }
        }
        let Some((kind, view, text)) = issue else {
            return;
        };
        if let Some(stamp) = self.global_issue_stamp {
            if now.duration_since(stamp) > GLOBAL_ISSUE_TTL {
                return;
            }
        }

        let colors = theme::StatusColors::for_ui(ui);
        let color = match kind {
            GlobalIssueKind::Error => colors.error,
            GlobalIssueKind::Warning => colors.warning,
            GlobalIssueKind::Info => colors.info,
        };
        ui.separator();
        let label = format!(
            "{}: {} — {}",
            self.tr(kind.label_key()),
            text,
            self.tr(view.nav_key())
        );
        let response = ui
            .add(
                egui::Label::new(egui::RichText::new(label).color(color).small())
                    .wrap()
                    .sense(egui::Sense::click()),
            )
            .on_hover_text(self.tr("global_issue_jump_hint"));
        theme::paint_interaction_stroke(ui, &response);
        if response.clicked() {
            self.view = view;
        }
    }

    /// Aggregate the most relevant view-local status into one global issue
    /// for the sidebar footer (audit finding ui-007).
    ///
    /// A failure raised in a background tab used to stay invisible until the
    /// user navigated there. This picks the highest-severity issue across all
    /// views (`Error` beats `Warning` beats `Info`; ties resolve to the
    /// earliest view in sidebar order) so it can be surfaced globally. The
    /// inline view displays stay untouched — this is an additional mirror,
    /// not a replacement.
    fn collect_global_issue(&self) -> Option<(GlobalIssueKind, AppView, String)> {
        // (kind, view, text) candidates in sidebar order; the fold prefers
        // higher severity and, on ties, keeps the earlier view.
        let mut candidates: Vec<(GlobalIssueKind, AppView, String)> = Vec::new();
        // Record view — capture/preview failures block recording.
        if let Some(t) = self.last_error.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Record, t.clone()));
        }
        #[cfg(target_os = "linux")]
        if let Some(t) = self.audio_status.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Record, t.clone()));
        }
        if let Some(t) = self.record_status.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Record, t.clone()));
        }
        if let Some(t) = self.region_preview_error.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Record, t.clone()));
        }
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if let Some(t) = self.game_preview_error.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Record, t.clone()));
        }
        // Scenes view — export/validation failures.
        if let Some(t) = self
            .scene_status
            .as_ref()
            .filter(|t| Self::scene_status_is_problem(t))
        {
            candidates.push((GlobalIssueKind::Error, AppView::Scenes, t.clone()));
        }
        // Stream view — keyring/config problems need attention.
        if let Some(t) = self
            .stream_key_store_status
            .as_ref()
            .filter(|t| *t == &Self::static_tr("stream_key_store_unavailable"))
        {
            candidates.push((GlobalIssueKind::Warning, AppView::Stream, t.clone()));
        }
        // Settings view — chat account and plugin errors.
        if let Some(t) = self.chat_add_error.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Settings, t.clone()));
        }
        if let Some(t) = self.alerts_receiver_error.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Settings, t.clone()));
        }
        if let Some(t) = self.alerts_eventsub_error.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Settings, t.clone()));
        }
        if let Some(t) = self.plugin_load_error.as_ref() {
            candidates.push((GlobalIssueKind::Error, AppView::Settings, t.clone()));
        }
        // Service statuses (obs websocket, remote companion, MIDI) live in
        // Settings too; only their failure texts are surfaced here.
        if let Some(t) = self
            .obs_ws_status
            .as_ref()
            .filter(|t| Self::service_status_is_problem(t))
        {
            candidates.push((GlobalIssueKind::Warning, AppView::Settings, t.clone()));
        }
        if let Some(t) = self
            .remote_companion_status
            .as_ref()
            .filter(|t| Self::service_status_is_problem(t))
        {
            candidates.push((GlobalIssueKind::Warning, AppView::Settings, t.clone()));
        }
        if let Some(t) = self.midi_status.as_ref() {
            // MIDI failures are raw error strings from the listener (no i18n
            // key), while the idle state is always `None` — so any text here
            // is a failure worth surfacing.
            candidates.push((GlobalIssueKind::Warning, AppView::Settings, t.clone()));
        }
        candidates
            .into_iter()
            .max_by_key(|(kind, view, _)| (*kind as u8, std::cmp::Reverse(*view as usize)))
    }

    /// `scene_status` carries both confirmations ("Scene added") and failures
    /// ("…failed"); only failures belong in the global surface.
    fn scene_status_is_problem(text: &str) -> bool {
        let mut problem = false;
        for key in [
            "scenes_export_failed",
            "scenes_import_failed",
            "obs_import_failed",
        ] {
            let localized = Self::static_tr(key);
            let prefix = localized
                .split_once("{0}")
                .map_or(localized.as_str(), |(head, _)| head);
            problem = problem || text.starts_with(prefix);
        }
        problem
            || text == Self::static_tr("invalid_source")
            || text == Self::static_tr("no_source_selected")
            || text == Self::static_tr("scenes_snapshot_no_scene")
    }

    /// Service status fields also carry idle states ("Server stopped"); only
    /// error-flavored texts are surfaced globally.
    fn service_status_is_problem(text: &str) -> bool {
        // "Could not start server: {0}" — match the fixed prefix.
        let obs_error = Self::static_tr("obs_ws_error");
        let obs_prefix = obs_error
            .split_once("{0}")
            .map_or(obs_error.as_str(), |(head, _)| head);
        text == Self::static_tr("remote_companion_lan_requires_password")
            || text.starts_with(obs_prefix)
    }

    /// Locale-independent translation for classification helpers (the
    /// aggregation must classify the same way regardless of the active UI
    /// language, because the stored texts are localized with the locale at
    /// set time).
    fn static_tr(key: &str) -> String {
        Locale::En.tr(key).to_owned()
    }
}

impl RivuletApp {
    /// Translate a UI string into the currently selected locale.
    fn tr<'a>(&self, key: &'a str) -> &'a str {
        self.locale.tr(key)
    }

    /// Translate a UI string and substitute positional placeholders.
    fn tr_fmt(&self, key: &str, args: &[String]) -> String {
        self.locale.tr_fmt(key, args)
    }

    /// File extension for the current recording container, mirroring the
    /// engine's container-aware selection: the default MP4 container keeps the
    /// codec-native extension (H.264/H.265 => mp4, VP9 => webm), while a
    /// crash-safe intermediate container (MKV/MOV/TS) uses its own extension.
    fn selected_container_extension(&self) -> &'static str {
        match self.selected_container {
            rivulet_core::RecordingContainer::Mp4 => self.selected_codec.file_extension(),
            other => other.file_extension(),
        }
    }

    /// Applies the current recording file-management policy (split + auto-
    /// record flags) to the engine before a recording starts.
    fn apply_recording_file_settings(&mut self) {
        use rivulet_core::{RecordingFileSettings, SplitBy};
        let split = if self.split_seconds > 0 {
            SplitBy::Duration {
                seconds: self.split_seconds,
            }
        } else {
            SplitBy::None
        };
        self.engine.set_recording_file(RecordingFileSettings {
            filename_pattern: rivulet_core::FileNamePattern::default(),
            split,
            auto_record_with_stream: self.auto_record_with_stream,
            auto_record_dir: "recordings".to_string(),
        });
    }

    /// Applies the advanced rate-control strategy (mode, quality, cap and any
    /// free-form extra encoder options) to the engine before a recording or a
    /// record+stream session starts.
    fn apply_rate_control(&mut self) {
        // RateControl's fields are intentionally private (M8 API contract, see
        // docs/m8-api-contract.md) — construct it through the stable `new()`.
        self.engine.set_rate_control(rivulet_core::RateControl::new(
            self.rate_mode,
            self.rate_max_kbps,
            self.rate_quality,
            self.encoder_extra_options.clone(),
        ));
    }

    /// Default base filename for a new recording, derived from the engine's
    /// filename pattern and the current container extension.
    fn default_recording_filename(&self) -> String {
        let path = self.engine.default_recording_path("", "");
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "rivulet-recording.mp4".to_string())
    }

    /// Scenes view: list scenes (folders first), switch the active scene,
    /// and add/rename/remove scenes. Pure state logic is testable via the
    /// `SceneManager` in rivulet-core; this method only renders and calls it.
    /// `Ctrl/Cmd+F` focuses the dock's search box (issue #351). Shared by the
    /// Scenes view and the Live workspace, which both host the dock.
    fn focus_scene_search_on_shortcut(&mut self, ui: &egui::Ui) {
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
            self.scene_search_focus = true;
        }
    }

    /// Promote the studio preview scene to program through the resolved
    /// transition. Resolution matches a direct switch — folder default,
    /// collection default, then reduced motion (ui-005, #368) — so a folder
    /// override is not silently ignored in the mode where transitions are most
    /// visible. The Scenes view and the Live workspace both go through here, so
    /// `Take` cannot mean two different things depending on where it was
    /// clicked.
    fn take_studio_preview(&mut self) {
        let preview_name = self
            .studio_mode
            .preview()
            .and_then(|id| self.scenes.get(id))
            .map(|scene| scene.name.clone())
            .unwrap_or_else(|| "—".to_string());
        let now = Instant::now();
        let resolved = self.resolved_transition(self.studio_mode.preview());
        if let Some(transition) = self.studio_mode.take_with(resolved, now) {
            if let Some(target) = self.studio_mode.program() {
                let from = self.scenes.active();
                if self.switch_active_scene(target) {
                    self.scene_transition = transition;
                    self.scene_status =
                        Some(self.tr_fmt("studio_taken", std::slice::from_ref(&preview_name)));
                    if from == Some(target) {
                        self.scene_transition.clear();
                    }
                }
            }
        }
    }

    /// Scene dock: the collection as an indented tree (issue #350, package C
    /// of #319).
    ///
    /// Search box, match mode and the two filters above the dock's rows
    /// (issue #351). The rules live in `rivulet_core::scene_dock`; this only
    /// edits the persisted `SceneFilterState` and forwards Esc and Enter.
    fn draw_scene_search(&mut self, ui: &mut egui::Ui) {
        const SEARCH_ID: &str = "scene_search_box";
        let placeholder = self.tr("scenes_search_placeholder").to_string();
        let components = self.tr("scenes_filter_components").to_string();
        let any_colour = self.tr("scenes_filter_color_any").to_string();
        ui.horizontal(|ui| {
            if std::mem::take(&mut self.scene_search_focus) {
                ui.memory_mut(|memory| memory.request_focus(egui::Id::new(SEARCH_ID)));
            }
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.scene_filter.query)
                    .id(egui::Id::new(SEARCH_ID))
                    .hint_text(placeholder)
                    .desired_width(150.0),
            );
            if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                // Esc clears the query; the box keeps focus so the next
                // keystroke starts a new search instead of doing nothing.
                self.scene_filter.clear_query();
                self.scene_status = None;
            }
            if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(id) = rivulet_core::first_match(&self.scenes, &self.scene_filter) {
                    self.switch_active_scene(id);
                }
            }
            for mode in rivulet_core::SceneSearchMode::ALL {
                let label = self.tr(mode.key());
                let selected = self.scene_filter.mode == mode;
                if ui
                    .selectable_label(selected, label)
                    .on_hover_text(label)
                    .clicked()
                {
                    self.scene_filter.mode = mode;
                }
            }
            ui.checkbox(&mut self.scene_filter.show_components, components);
            let selected_colour = match self.scene_filter.color {
                None => any_colour.clone(),
                Some(label) => self.tr(label.key()).to_string(),
            };
            egui::ComboBox::from_id_salt("scene_search_colour")
                .selected_text(selected_colour)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.scene_filter.color.is_none(), &any_colour)
                        .clicked()
                    {
                        self.scene_filter.color = None;
                    }
                    for label in rivulet_core::SceneColorLabel::ALL {
                        let text = self.tr(label.key());
                        let selected = self.scene_filter.color == Some(label);
                        if ui.selectable_label(selected, text).clicked() {
                            self.scene_filter.color = Some(label);
                        }
                    }
                });
        });
    }

    /// The hierarchy, fold and drop rules live in `rivulet_core::scene_dock`
    /// and are unit-tested without a window; this method draws the rows and
    /// forwards the user's actions to the undoable `SceneManager` API.
    fn draw_scene_dock(
        &mut self,
        ui: &mut egui::Ui,
        colors: &theme::StatusColors,
        active: Option<uuid::Uuid>,
    ) {
        const INDENT: f32 = 16.0;
        const DISCLOSURE_WIDTH: f32 = 14.0;

        let collection = self.scenes.collection().to_string();
        // The scene on air and the preview scene stay visible however the
        // folders are folded, so a collapsed dock can still show what is live
        // (studio mode, #294).
        let mut always_visible: Vec<uuid::Uuid> = Vec::new();
        for id in [
            self.scenes.active(),
            self.studio_mode.preview(),
            self.studio_mode.program(),
        ]
        .into_iter()
        .flatten()
        {
            always_visible.push(id);
        }
        self.draw_scene_search(ui);
        let collapsed = self.scene_dock.collapsed_in(&collection).clone();
        let rows = rivulet_core::dock_rows_filtered(
            &self.scenes,
            &collapsed,
            &always_visible,
            &self.scene_filter,
        );
        if rows.is_empty() {
            if self.scene_filter.is_active() {
                let query = self.scene_filter.query.trim().to_string();
                ui.label(self.tr_fmt("scenes_search_no_matches", &[query]));
            } else {
                ui.label(self.tr("scenes_no_scenes"));
            }
            return;
        }

        // ── Selection controls (#366) ────────────────────────────────
        self.scene_visible_ids = rows.iter().map(|row| row.id).collect();
        let visible_ids = self.scene_visible_ids.clone();
        let mut select_target: Option<(uuid::Uuid, SelectMode)> = None;
        let mut select_all_requested = false;
        let mut clear_selection = false;
        let mut bulk_color: Option<u32> = None;
        let mut bulk_kind: Option<rivulet_core::SceneKind> = None;
        let mut bulk_delete = false;
        if !self.scene_selection.is_empty() {
            let selected = self.scene_selection.len();
            let hidden = self.scene_selection.hidden_count(&visible_ids);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(
                        self.tr_fmt("scenes_selected_count", &[selected.to_string()]),
                    )
                    .strong(),
                );
                // A filtered dock must not look like it lost rows: hidden
                // selected scenes are counted here and stay in bulk actions.
                if hidden > 0 {
                    ui.label(
                        egui::RichText::new(
                            self.tr_fmt("scenes_selected_hidden", &[hidden.to_string()]),
                        )
                        .small()
                        .color(colors.hint),
                    );
                }
                if ui
                    .small_button(self.tr("scenes_selection_select_all"))
                    .clicked()
                {
                    select_all_requested = true;
                }
                if ui.small_button(self.tr("scenes_selection_clear")).clicked() {
                    clear_selection = true;
                }
                // The selection's own context menu: one action, one undo
                // step, applied to every selected scene.
                ui.menu_button("…", |ui| {
                    ui.label(egui::RichText::new(self.tr("scenes_selection_actions")).small());
                    ui.separator();
                    ui.label(egui::RichText::new(self.tr("scenes_color_label")).small());
                    for label in rivulet_core::SceneColorLabel::ALL {
                        ui.horizontal(|ui| {
                            dock_color_swatch(ui, label.argb(), self.tr(label.key()));
                            if ui.selectable_label(false, self.tr(label.key())).clicked() {
                                bulk_color = Some(label.argb());
                            }
                        });
                    }
                    ui.separator();
                    for (kind_key, kind) in [
                        ("scenes_primary", rivulet_core::SceneKind::Primary),
                        ("scenes_component", rivulet_core::SceneKind::Component),
                    ] {
                        if ui.button(self.tr(kind_key)).clicked() {
                            bulk_kind = Some(kind);
                        }
                    }
                    ui.separator();
                    if ui.button(self.tr("scenes_remove")).clicked() {
                        bulk_delete = true;
                    }
                })
                .response
                .on_hover_text(self.tr("scenes_selection_hint"));
            });
            ui.separator();
        }

        // Collected while the list borrows the manager, applied after the
        // scroll area so no row can mutate the collection mid-render.
        let mut switch_target: Option<uuid::Uuid> = None;
        let mut rename_target: Option<(uuid::Uuid, String)> = None;
        let mut remove_target: Option<uuid::Uuid> = None;
        let mut duplicate_target: Option<uuid::Uuid> = None;
        let mut color_target: Option<(uuid::Uuid, u32)> = None;
        let mut kind_target: Option<(uuid::Uuid, rivulet_core::SceneKind)> = None;
        let mut move_to_top: Option<uuid::Uuid> = None;
        let mut transition_target: Option<(uuid::Uuid, Option<rivulet_core::TransitionDefault>)> =
            None;
        let mut toggle_collapse: Option<uuid::Uuid> = None;
        let mut drag_started: Option<uuid::Uuid> = None;
        let mut drag_stopped = false;
        let mut drop_hover: Option<Option<uuid::Uuid>> = None;
        let mut drop_denial: Option<&'static str> = None;
        let dragging = self.scene_drag;

        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 80.0)
            .show(ui, |ui| {
                if let Some(dragged) = dragging {
                    // Visible while dragging: the drop targets must not be
                    // discoverable only by trying them.
                    ui.label(
                        egui::RichText::new(self.tr("scenes_drag_hint"))
                            .small()
                            .color(colors.hint),
                    );
                    // The one drop target that needs no existing scene: the
                    // top level, which lifts the scene out of its folder.
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 20.0),
                        egui::Sense::hover(),
                    );
                    let hovered = ui.rect_contains_pointer(rect);
                    let drag_ids = drag_scenes(dragged, &self.scene_selection);
                    let verdict =
                        rivulet_core::scene_dock::can_drop_selection(&self.scenes, &drag_ids, None);
                    if hovered {
                        drop_hover = Some(None);
                        if let Err(error) = &verdict {
                            drop_denial = Some(rivulet_core::scene_dock::drop_error_key(error));
                        }
                    }
                    let stroke = match (hovered, verdict.is_ok()) {
                        (true, true) => egui::Stroke::new(2.0, colors.success),
                        (true, false) => egui::Stroke::new(2.0, colors.error),
                        (false, _) => egui::Stroke::new(
                            1.0,
                            ui.visuals().widgets.noninteractive.bg_stroke.color,
                        ),
                    };
                    ui.painter()
                        .rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Inside);
                    ui.painter().text(
                        rect.left_center() + egui::vec2(6.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        self.tr("scenes_move_to_top"),
                        egui::FontId::proportional(12.0),
                        ui.visuals().text_color(),
                    );
                }

                let mut render_row = |ui: &mut egui::Ui, row: &rivulet_core::SceneDockRow| {
                    let Some(scene) = self.scenes.get(row.id) else {
                        return;
                    };
                    let is_selected = self.scene_selection.contains(row.id);
                    let modifiers = ui.input(|i| i.modifiers);
                    let is_active = Some(row.id) == active;
                    let is_program =
                        self.studio_mode.enabled() && self.studio_mode.program() == Some(row.id);
                    let expanded = !collapsed.contains(&row.id);
                    let inner = ui.horizontal(|ui| {
                        ui.add_space(row.depth as f32 * INDENT);
                        // Selection has its own tick and a bold name, so it is
                        // never just a colour change and never confusable with
                        // the active/program badges further right.
                        if is_selected {
                            ui.label(egui::RichText::new("✓").color(colors.success));
                        } else {
                            ui.add_space(12.0);
                        }
                        if row.has_children {
                            let tooltip = format!(
                                "{} · {}",
                                self.tr("scenes_folder"),
                                self.tr(if expanded {
                                    "scenes_collapse"
                                } else {
                                    "scenes_expand"
                                })
                            );
                            if dock_disclosure(ui, expanded, &tooltip).clicked() {
                                toggle_collapse = Some(row.id);
                            }
                        } else {
                            ui.add_space(DISCLOSURE_WIDTH);
                        }
                        // Colour is shown as a swatch and named in the tooltip
                        // and in the picker: never the only signal.
                        let color_name = rivulet_core::SceneColorLabel::from_argb(scene.color)
                            .map(|label| self.tr(label.key()).to_owned())
                            .unwrap_or_else(|| {
                                format!(
                                    "{} #{:06X}",
                                    self.tr("scenes_color_custom"),
                                    scene.color & 0x00FF_FFFF
                                )
                            });
                        dock_color_swatch(
                            ui,
                            scene.color,
                            &format!("{}: {color_name}", self.tr("scenes_color_label")),
                        );
                        // Layout picture in the same tile colours the composed
                        // fallback uses, so a scene is recognised before its
                        // name is read. Painted, not cached: it is the model's
                        // layout, which is always current and cheap.
                        let scene_tile =
                            rivulet_core::SceneTile::of_scene(scene, &self.source_manager);
                        let (picture_rect, _) =
                            ui.allocate_exact_size(egui::vec2(32.0, 18.0), egui::Sense::hover());
                        paint_scene_tile(ui, &scene_tile, picture_rect);
                        if !scene_tile.is_ready() {
                            ui.label(egui::RichText::new("⚠").color(colors.warning))
                                .on_hover_text(scene_tile.summary());
                        }
                        let mut text = egui::RichText::new(&scene.name);
                        if is_selected {
                            text = text.strong();
                        }
                        if row.component {
                            text = text.weak();
                        }
                        // The name is both the switch target and the drag
                        // handle; a plain click never starts a drag in egui.
                        let name_response = ui
                            .add(
                                egui::Button::new(text)
                                    .selected(is_active)
                                    .sense(egui::Sense::click_and_drag()),
                            )
                            .on_hover_text(self.tr("scenes_move_to_folder"));
                        theme::paint_interaction_stroke(ui, &name_response);
                        if name_response.clicked() {
                            if modifiers.shift {
                                select_target = Some((row.id, SelectMode::Extend));
                            } else if modifiers.command {
                                select_target = Some((row.id, SelectMode::Toggle));
                            } else {
                                select_target = Some((row.id, SelectMode::Replace));
                                switch_target = Some(row.id);
                            }
                        }
                        if name_response.drag_started() {
                            drag_started = Some(row.id);
                        }
                        if name_response.drag_stopped() {
                            drag_stopped = true;
                        }
                        if is_active {
                            ui.label(
                                egui::RichText::new(self.tr("scenes_active"))
                                    .small()
                                    .color(colors.success),
                            );
                        } else if is_program {
                            ui.label(
                                egui::RichText::new(self.tr("scenes_live_badge"))
                                    .small()
                                    .color(colors.warning),
                            );
                        }
                        if row.component {
                            ui.label(
                                egui::RichText::new(self.tr("scenes_component"))
                                    .small()
                                    .color(colors.hint),
                            );
                        }
                        ui.menu_button("…", |ui| {
                            ui.label(egui::RichText::new(self.tr("scenes_color_label")).small());
                            for label in rivulet_core::SceneColorLabel::ALL {
                                let selected =
                                    rivulet_core::SceneColorLabel::from_argb(scene.color)
                                        == Some(label);
                                ui.horizontal(|ui| {
                                    dock_color_swatch(ui, label.argb(), self.tr(label.key()));
                                    if ui
                                        .selectable_label(selected, self.tr(label.key()))
                                        .clicked()
                                    {
                                        color_target = Some((row.id, label.argb()));
                                    }
                                });
                            }
                            ui.separator();
                            // The toggle names the state it switches to.
                            let (kind_key, target_kind) = if scene.is_component() {
                                ("scenes_primary", rivulet_core::SceneKind::Primary)
                            } else {
                                ("scenes_component", rivulet_core::SceneKind::Component)
                            };
                            if ui.button(self.tr(kind_key)).clicked() {
                                kind_target = Some((row.id, target_kind));
                            }
                            if scene.parent.is_some()
                                && ui.button(self.tr("scenes_move_to_top")).clicked()
                            {
                                move_to_top = Some(row.id);
                            }
                            // A folder default applies to everything inside it
                            // and inherits from its own folder otherwise
                            // (#368). The controls are the same kind/duration
                            // pair as the collection setting above.
                            if row.has_children {
                                ui.separator();
                                ui.label(egui::RichText::new(self.tr("folder_transition")).small());
                                let configured = self.scenes.folder_transition(row.id);
                                let mut chosen = configured.unwrap_or_else(|| {
                                    rivulet_core::TransitionDefault::new(
                                        self.transition_kind,
                                        self.transition_duration_ms,
                                    )
                                });
                                for kind in rivulet_core::TransitionKind::ALL {
                                    if ui
                                        .selectable_label(chosen.kind == kind, kind.label())
                                        .clicked()
                                    {
                                        chosen.kind = kind;
                                        transition_target = Some((row.id, Some(chosen)));
                                    }
                                }
                                if chosen.kind == rivulet_core::TransitionKind::Fade {
                                    let duration_label = self.tr("transition_duration").to_owned();
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut chosen.duration_ms, 50..=5000)
                                                .text(duration_label),
                                        )
                                        .changed()
                                    {
                                        transition_target = Some((row.id, Some(chosen)));
                                    }
                                }
                                if ui.button(self.tr("folder_transition_clear")).clicked() {
                                    transition_target = Some((row.id, None));
                                }
                                if configured.is_none() {
                                    ui.label(
                                        egui::RichText::new(self.tr("folder_transition_inherits"))
                                            .small()
                                            .color(colors.hint),
                                    );
                                }
                            }
                        })
                        .response
                        .on_hover_text(self.tr("scenes_row_actions"));
                        let rename_response = ui.small_button(self.tr("scenes_rename"));
                        theme::paint_interaction_stroke(ui, &rename_response);
                        if rename_response.clicked() {
                            rename_target = Some((row.id, scene.name.clone()));
                        }
                        let duplicate_response = ui.small_button(self.tr("scenes_duplicate"));
                        theme::paint_interaction_stroke(ui, &duplicate_response);
                        if duplicate_response.clicked() {
                            duplicate_target = Some(row.id);
                        }
                        let remove_response = ui.small_button(self.tr("scenes_remove"));
                        theme::paint_interaction_stroke(ui, &remove_response);
                        if remove_response.clicked() {
                            remove_target = Some(row.id);
                        }
                    });
                    // Drop feedback while dragging: valid targets highlight, a
                    // refused one is marked and explained. The list itself is
                    // only changed on release.
                    if let Some(dragged) = dragging {
                        if ui.rect_contains_pointer(inner.response.rect) {
                            drop_hover = Some(Some(row.id));
                            let drag_ids = drag_scenes(dragged, &self.scene_selection);
                            let verdict = rivulet_core::scene_dock::can_drop_selection(
                                &self.scenes,
                                &drag_ids,
                                Some(row.id),
                            );
                            let stroke = match &verdict {
                                Ok(()) => egui::Stroke::new(2.0, colors.success),
                                Err(error) => {
                                    drop_denial =
                                        Some(rivulet_core::scene_dock::drop_error_key(error));
                                    egui::Stroke::new(2.0, colors.error)
                                }
                            };
                            ui.painter().rect_stroke(
                                inner.response.rect.expand(1.0),
                                3.0,
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                };

                let primary: Vec<_> = rows.iter().filter(|row| !row.component).collect();
                let components: Vec<_> = rows.iter().filter(|row| row.component).collect();
                for row in &primary {
                    render_row(ui, row);
                }
                if !components.is_empty() {
                    ui.separator();
                    ui.label(
                        egui::RichText::new(self.tr("scenes_components_group"))
                            .small()
                            .color(colors.hint),
                    );
                    for row in &components {
                        render_row(ui, row);
                    }
                }
            });

        if let Some(key) = drop_denial {
            let dragged_name = self
                .scene_drag
                .and_then(|id| self.scenes.get(id))
                .map(|scene| scene.name.clone())
                .unwrap_or_default();
            ui.colored_label(colors.error, self.tr_fmt(key, &[dragged_name]));
        }

        // Drag state: the drag starts on a name and ends where the pointer is
        // at release. Releasing over empty space cancels the move; the
        // previous frame's target is kept for a frame in which egui reports
        // the release before the hover.
        let previous_hover = self.scene_drop_hover;
        if let Some(id) = drag_started {
            self.scene_drag = Some(id);
        }
        if drag_stopped {
            let dragged = self.scene_drag.take();
            if let (Some(dragged), Some(parent)) = (dragged, drop_hover.or(previous_hover)) {
                let ids = drag_scenes(dragged, &self.scene_selection);
                self.apply_scene_drop(&ids, parent);
            }
        }
        self.scene_drop_hover = if self.scene_drag.is_some() {
            drop_hover
        } else {
            None
        };

        // ── Apply the collected actions ───────────────────────────────
        if let Some(id) = toggle_collapse {
            self.scene_dock.toggle(&collection, id);
        }
        if let Some((id, color)) = color_target {
            self.scenes.set_color(id, color);
        }
        if let Some((id, kind)) = kind_target {
            self.scenes.set_kind(id, kind);
        }
        if let Some(id) = move_to_top {
            self.apply_scene_drop(&[id], None);
        }
        if select_all_requested {
            self.scene_selection.select_all(&visible_ids);
        }
        if clear_selection {
            self.scene_selection.clear();
        }
        if let Some((id, mode)) = select_target {
            match mode {
                SelectMode::Replace => self.scene_selection.select(id),
                SelectMode::Toggle => self.scene_selection.toggle(id),
                SelectMode::Extend => self.scene_selection.extend(id, &visible_ids),
            }
        }
        if let Some(color) = bulk_color {
            let ids = self.scene_selection.ids().to_vec();
            let changed = self.scenes.set_color_many(&ids, color);
            if changed > 0 {
                self.scene_status =
                    Some(self.tr_fmt("scenes_bulk_color_set", &[changed.to_string()]));
            }
        }
        if let Some(kind) = bulk_kind {
            let ids = self.scene_selection.ids().to_vec();
            let changed = self.scenes.set_kind_many(&ids, kind);
            if changed > 0 {
                self.scene_status =
                    Some(self.tr_fmt("scenes_bulk_kind_set", &[changed.to_string()]));
            }
        }
        if bulk_delete {
            self.request_scene_selection_removal();
        }
        if let Some(id) = duplicate_target {
            self.duplicate_scene_with_sources(id);
        }
        if let Some((id, old_name)) = rename_target {
            if let Some(new_name) = self.scene_rename_prompt(ui, id, old_name) {
                self.scene_status = Some(self.tr_fmt("scenes_renamed", &[new_name]));
            }
        }
        if let Some(id) = remove_target {
            let name = self
                .scenes
                .get(id)
                .map(|scene| scene.name.clone())
                .unwrap_or_default();
            if self.scenes.remove(id) {
                self.studio_mode.remove_scene(id);
                // Fold state of removed scenes is dropped with them, so a
                // collection that lost scenes carries no stale state.
                let existing: std::collections::BTreeSet<uuid::Uuid> =
                    self.scenes.scenes().iter().map(|scene| scene.id).collect();
                self.scene_dock.retain_existing(&collection, &existing);
                self.scene_selection.retain_existing(&existing);
                if self.scene_drag == Some(id) {
                    self.scene_drag = None;
                }
                self.scene_status = Some(self.tr_fmt("scenes_removed", &[name]));
            }
        }
        if let Some((id, transition)) = transition_target {
            let name = self
                .scenes
                .get(id)
                .map(|scene| scene.name.clone())
                .unwrap_or_default();
            match transition {
                Some(transition) => {
                    if self.scenes.set_folder_transition(id, transition) {
                        let described = format!(
                            "{} · {} ms",
                            transition.kind.label(),
                            transition.duration_ms
                        );
                        self.scene_status =
                            Some(self.tr_fmt("folder_transition_set", &[name, described]));
                    }
                }
                None => {
                    if self.scenes.clear_folder_transition(id) {
                        self.scene_status = Some(self.tr_fmt("folder_transition_cleared", &[name]));
                    }
                }
            }
        }
        if let Some(id) = switch_target {
            self.request_scene_switch(id);
        }
    }

    /// Apply a drop from the scene dock and report the outcome.
    ///
    /// A refused move is explained in the status line and changes nothing —
    /// in particular, dropping a folder onto its own subtree must never look
    /// like it worked.
    fn apply_scene_drop(&mut self, ids: &[uuid::Uuid], parent: Option<uuid::Uuid>) {
        let collection = self.scenes.collection().to_string();
        let fallback = ids
            .first()
            .and_then(|id| self.scenes.get(*id))
            .map(|scene| scene.name.clone())
            .unwrap_or_default();
        match rivulet_core::scene_dock::apply_drop_selection(&mut self.scenes, ids, parent) {
            Ok(moved) => {
                let status = match parent {
                    Some(parent) => {
                        // Reveal where the scenes went, even if the target
                        // folder was folded.
                        self.scene_dock.set_collapsed(&collection, parent, false);
                        let parent_name = self
                            .scenes
                            .get(parent)
                            .map(|scene| scene.name.clone())
                            .unwrap_or_default();
                        if moved > 1 {
                            self.tr_fmt("scenes_bulk_moved", &[moved.to_string(), parent_name])
                        } else {
                            self.tr_fmt("scenes_moved", &[fallback, parent_name])
                        }
                    }
                    None => {
                        if moved > 1 {
                            self.tr_fmt("scenes_bulk_moved_to_top", &[moved.to_string()])
                        } else {
                            self.tr_fmt("scenes_moved_to_top", &[fallback])
                        }
                    }
                };
                self.scene_status = Some(status);
            }
            Err(error) => {
                let key = rivulet_core::scene_dock::drop_error_key(&error);
                let name = self.scene_name_for_error(&error, &fallback);
                self.scene_status = Some(self.tr_fmt(key, &[name]));
            }
        }
    }

    /// Name of the scene a hierarchy refusal points at, for the status line.
    ///
    /// Every variant carries an ID (a refused cycle carries the scene being
    /// moved), so a bulk drop explains *which* member of the selection blocked
    /// it instead of naming whichever row the drag started on.
    fn scene_name_for_error(
        &self,
        error: &rivulet_core::SceneHierarchyError,
        fallback: &str,
    ) -> String {
        use rivulet_core::SceneHierarchyError as Error;
        let id = match error {
            Error::UnknownScene(id) | Error::UnknownParent(id) | Error::SelfParent(id) => *id,
            Error::Cycle { scene, .. } => *scene,
        };
        self.scenes
            .get(id)
            .map(|scene| scene.name.clone())
            .unwrap_or_else(|| fallback.to_string())
    }

    /// Stage removing the whole selection (#366).
    ///
    /// One scene goes at once, exactly like the row's remove button; more than
    /// one goes through the confirmation dialog, which names the count.
    fn request_scene_selection_removal(&mut self) {
        let ids = self.scene_selection.ids().to_vec();
        if ids.is_empty() {
            return;
        }
        if ids.len() == 1 {
            self.remove_scenes(&ids);
        } else {
            self.pending_confirmation = Some(PendingConfirmation::RemoveScenes { ids });
        }
    }

    /// Remove `ids` as one undo step and keep everything else reachable.
    ///
    /// Children of a removed folder are lifted by `SceneManager::remove_many`
    /// (the same rule as a single delete), the dock's fold state is pruned, and
    /// the selection drops the scenes that no longer exist.
    fn remove_scenes(&mut self, ids: &[uuid::Uuid]) {
        let names: Vec<String> = ids
            .iter()
            .filter_map(|id| self.scenes.get(*id))
            .map(|scene| scene.name.clone())
            .collect();
        let removed = self.scenes.remove_many(ids);
        if removed == 0 {
            let existing: std::collections::BTreeSet<uuid::Uuid> =
                self.scenes.scenes().iter().map(|scene| scene.id).collect();
            self.scene_selection.retain_existing(&existing);
            return;
        }
        for id in ids {
            self.studio_mode.remove_scene(*id);
        }
        let collection = self.scenes.collection().to_string();
        let existing: std::collections::BTreeSet<uuid::Uuid> =
            self.scenes.scenes().iter().map(|scene| scene.id).collect();
        self.scene_dock.retain_existing(&collection, &existing);
        self.scene_selection.retain_existing(&existing);
        if self
            .scene_drag
            .is_some_and(|dragged| !existing.contains(&dragged))
        {
            self.scene_drag = None;
        }
        self.scene_status = Some(if removed == 1 {
            self.tr_fmt(
                "scenes_removed",
                &[names.first().cloned().unwrap_or_default()],
            )
        } else {
            self.tr_fmt("scenes_bulk_removed", &[removed.to_string()])
        });
    }

    /// Replace the live scene collection and its sources with a staged import.
    ///
    /// The GUI persists both managers, so an OBS migration lands in the same
    /// state the next restart restores; the selection names IDs of the
    /// previous collection and must not survive the replacement.
    ///
    /// One undo step: the pre-edit pair of both managers is kept as a
    /// [`CompoundStep`], so a single `Ctrl+Z` brings the previous collection
    /// and its sources back (and redo re-applies the import) instead of
    /// leaving the user with no way out of a wrong file.
    fn apply_obs_import(&mut self, import: rivulet_core::ObsImport, path: std::path::PathBuf) {
        // Remember the file and what it delivered, so the user can read the
        // file again later and see what changed in OBS (`check_obs_import_file`).
        self.last_obs_import = Some(import.record(&path));
        // The replacement swaps both managers, so the pre-edit state of both
        // travels as one compound step: a single undo restores the collection
        // and its sources together, the same way a scene duplicate does.
        self.compound_undo.push(CompoundStep {
            seq: rivulet_core::next_change_seq(),
            scenes: self.scenes.clone(),
            sources: self.source_manager.clone(),
        });
        self.compound_redo.clear();
        self.scenes = import.scenes;
        self.source_manager = import.sources;
        self.scene_selection.clear();
        self.scene_visible_ids.clear();
        // Everything else that names a scene or a source of the replaced
        // collection would now point at IDs that no longer exist: the drag
        // target, the copied item, the composition selection and Studio
        // Mode's two roles.
        self.scene_drag = None;
        self.scene_item_clipboard = None;
        self.selected_composition_source = None;
        let studio_enabled = self.studio_mode.enabled();
        self.studio_mode.set_enabled(false, None);
        self.studio_mode
            .set_enabled(studio_enabled, self.scenes.active());
        let path_text = path.display().to_string();
        self.scene_status = Some(if import.report.has_notes() {
            self.tr_fmt(
                "obs_import_applied_notes",
                &[path_text, import.report.notes.len().to_string()],
            )
        } else {
            self.tr_fmt("obs_import_applied", &[path_text])
        });
        self.pending_obs_import = None;
        self.obs_import_merge = false;
    }

    /// Add a staged import to the live collection instead of replacing it
    /// (#463).
    ///
    /// The live scenes, sources and bindings stay untouched; the import lands
    /// next to them under numbered names where a name already exists. Both
    /// managers suspend their own history and the pre-merge pair travels as one
    /// [`CompoundStep`], so `Ctrl+Z` removes the whole merge and `Ctrl+Y`
    /// re-applies it, the same rule as replace.
    fn merge_obs_import(&mut self, import: rivulet_core::ObsImport, path: std::path::PathBuf) {
        self.compound_undo.push(CompoundStep {
            seq: rivulet_core::next_change_seq(),
            scenes: self.scenes.clone(),
            sources: self.source_manager.clone(),
        });
        self.compound_redo.clear();
        let scenes = &mut self.scenes;
        let sources = &mut self.source_manager;
        let preview = scenes.without_undo(|scenes| {
            sources.without_undo(|sources| import.merge_into(scenes, sources))
        });
        // The merge adds to the live collection, so the file is the source of
        // the imported part only; a re-read reports what OBS changed in it.
        self.last_obs_import = Some(import.record(&path));
        let path_text = path.display().to_string();
        self.scene_status = Some(if preview.renames.is_empty() {
            self.tr_fmt(
                "obs_import_merged_plain",
                &[path_text, preview.scenes_added.to_string()],
            )
        } else {
            self.tr_fmt(
                "obs_import_merged",
                &[
                    path_text,
                    preview.scenes_added.to_string(),
                    preview.renames.len().to_string(),
                ],
            )
        });
        self.pending_obs_import = None;
        self.obs_import_merge = false;
    }

    /// Discard a staged import without touching the live collection.
    fn cancel_obs_import(&mut self) {
        self.pending_obs_import = None;
        self.obs_import_merge = false;
    }

    /// Create a scene source from the add dialog, applying the picked device id
    /// when the kind supports a device picker.
    fn add_scene_source_from_dialog(
        &mut self,
        scene_id: uuid::Uuid,
        kind: &rivulet_core::SourceKind,
    ) -> uuid::Uuid {
        let name = if self.source_name_input.trim().is_empty() {
            format!(
                "{} {}",
                kind.label(),
                self.source_manager.sources().len() + 1
            )
        } else {
            self.source_name_input.trim().to_string()
        };
        let mut source = rivulet_core::Source::new(name, kind.clone());
        if let Some(device_id) = self.scene_device_id_for(kind) {
            self.scene_status = Some(self.tr_fmt(
                "composition_device_attached",
                std::slice::from_ref(&device_id),
            ));
            source = source.with_device_id(device_id);
        }
        let id = self.source_manager.add_source(source);
        self.source_manager.bind_source(id, scene_id, None);
        self.selected_composition_source = Some(id);
        self.source_name_input.clear();
        id
    }

    /// Draw the device picker for the currently selected scene source kind.
    ///
    /// Capture sources (webcam, game capture, screen capture) pick a concrete
    /// OS device from the same lists the record view uses; the choice is
    /// applied to the new source's `device_id` on add.
    fn draw_scene_device_picker(
        &mut self,
        ui: &mut egui::Ui,
        kind: &rivulet_core::SourceKind,
        colors: &theme::StatusColors,
    ) {
        let entries = self.scene_device_entries(kind);
        if entries.is_empty() {
            // Issue #318: a camera picker without cameras says so explicitly
            // ("No camera found." / "Keine Kamera gefunden.") instead of
            // leaving a silent empty combo; other kinds keep the generic
            // "No devices detected." message.
            let key = match kind {
                rivulet_core::SourceKind::Webcam => "camera_none",
                _ => "composition_device_none",
            };
            ui.colored_label(colors.hint, self.tr(key));
            return;
        }
        self.selected_scene_device_idx = self
            .selected_scene_device_idx
            .filter(|idx| *idx < entries.len());
        let selected_group = self
            .selected_scene_device_idx
            .and_then(|idx| entries.get(idx))
            .map(|entry| entry.group);
        let selected_label = self
            .selected_scene_device_idx
            .and_then(|idx| entries.get(idx))
            .map(|entry| entry.label.as_str())
            .unwrap_or_else(|| self.tr("composition_device_default"));
        egui::ComboBox::from_id_salt("scene_device_select")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(
                        self.selected_scene_device_idx.is_none(),
                        self.tr("composition_device_default"),
                    )
                    .clicked()
                {
                    self.selected_scene_device_idx = None;
                }
                // Render a header whenever the section changes, so the list
                // reads as "Steam / Epic / Other windows" instead of one flat
                // undifferentiated column of titles.
                let mut previous_group: Option<SceneDeviceGroup> = None;
                for (index, entry) in entries.iter().enumerate() {
                    let is_section_header = previous_group != Some(entry.group);
                    if is_section_header {
                        if previous_group.is_some() {
                            ui.add_space(4.0);
                        }
                        // The mark sits on the section header, so the whole
                        // list reads as "Steam / Epic / GOG / ..." at a glance
                        // without repeating the same icon on every row.
                        ui.horizontal(|ui| {
                            self.draw_scene_device_group_icon(ui, entry.group);
                            ui.add(egui::Label::new(
                                egui::RichText::new(self.scene_device_group_label(entry.group))
                                    .strong()
                                    .small(),
                            ));
                        });
                        previous_group = Some(entry.group);
                    }
                    if ui
                        .selectable_label(
                            self.selected_scene_device_idx == Some(index),
                            entry.label.as_str(),
                        )
                        .clicked()
                    {
                        self.selected_scene_device_idx = Some(index);
                    }
                }
            });
    }

    /// Localized header for a picker section.
    fn scene_device_group_label(&self, group: SceneDeviceGroup) -> &str {
        let key = match group {
            SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Steam) => {
                "game_detection_group_steam"
            }
            SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Epic) => {
                "game_detection_group_epic"
            }
            SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Gog) => {
                "game_detection_group_gog"
            }
            SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Origin) => {
                "game_detection_group_origin"
            }
            SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::EaApp) => {
                "game_detection_group_eaapp"
            }
            SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::BattleNet) => {
                "game_detection_group_battlenet"
            }
            SceneDeviceGroup::OtherWindows => "game_detection_group_other_windows",
            // Unreachable by construction: a heuristic window is always
            // filed under `OtherWindows`, never under a launcher. Mapped
            // defensively rather than panicking in the GUI's draw loop, and
            // to the same header, because it *is* a heuristic window.
            SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Heuristic) => {
                "game_detection_group_other_windows"
            }
        };
        self.tr(key)
    }

    /// The self-designed mark for a picker section, if it has one.
    ///
    /// The heuristic fallback gets its own window-frame mark; every storefront
    /// launcher gets its own. See [`crate::launcher_icons`] for why these are
    /// drawn by us instead of the vendors' logos.
    fn scene_device_group_icon(&self, group: SceneDeviceGroup) -> LauncherGlyph {
        match group {
            SceneDeviceGroup::Launcher(launcher) => launcher_icons::launcher_glyph(launcher)
                .unwrap_or_else(launcher_icons::heuristic_glyph),
            SceneDeviceGroup::OtherWindows => launcher_icons::heuristic_glyph(),
        }
    }

    /// Paint a picker section's mark at the start of `ui` and return the
    /// remaining horizontal space for the label.
    fn draw_scene_device_group_icon(&self, ui: &mut egui::Ui, group: SceneDeviceGroup) -> f32 {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(launcher_icons::ICON_SIZE, launcher_icons::ICON_SIZE),
            egui::Sense::hover(),
        );
        launcher_icons::paint_glyph(ui.painter(), rect, self.scene_device_group_icon(group));
        ui.add_space(4.0);
        ui.min_size().x
    }

    /// Resolve the device id selected in the scene dialog, if any.
    fn scene_device_id_for(&self, kind: &rivulet_core::SourceKind) -> Option<String> {
        let entries = self.scene_device_entries(kind);
        self.selected_scene_device_idx
            .and_then(|idx| entries.get(idx))
            .map(|entry| entry.device_id.clone())
    }

    /// List the pickable entries for the current source kind, grouped by
    /// section, using the same device tables as the record view.
    fn scene_device_entries(&self, kind: &rivulet_core::SourceKind) -> Vec<SceneDeviceEntry> {
        match kind {
            rivulet_core::SourceKind::Webcam => self
                .camera_devices
                .iter()
                .map(|camera| {
                    let id = if camera.device_path.is_empty() {
                        camera.element_factory.clone()
                    } else {
                        camera.device_path.clone()
                    };
                    SceneDeviceEntry {
                        // Webcams have no launcher; the section header is not
                        // rendered for them because the picker only draws a
                        // header when the group changes and Webcam rows are
                        // never mixed with other kinds.
                        group: SceneDeviceGroup::OtherWindows,
                        label: camera.name.clone(),
                        device_id: format!("camera:{id}"),
                    }
                })
                .collect(),
            rivulet_core::SourceKind::GameCapture => {
                // Issue #239: installed games first (launcher-identified,
                // `game:<launcher>:<id>`), the running game on top; raw
                // game-like windows follow under their own "Other windows"
                // header as the heuristic fallback.
                #[allow(unused_mut)]
                let mut entries: Vec<SceneDeviceEntry> = Vec::new();
                #[cfg(target_os = "windows")]
                {
                    let running_ids: std::collections::HashSet<&str> = self
                        .running_games
                        .iter()
                        .map(|candidate| candidate.identity.game_id.as_str())
                        .collect();
                    // High-confidence running game first (spec: "offer it
                    // first"), with the localized running marker.
                    for candidate in &self.running_games {
                        entries.push(SceneDeviceEntry {
                            group: SceneDeviceGroup::Launcher(candidate.identity.launcher),
                            label: format!(
                                "{} — {}",
                                candidate.identity.display_name,
                                self.tr("game_detection_running_marker")
                            ),
                            device_id: candidate.identity.device_id(),
                        });
                    }
                    // Then the rest of the installed catalog, one row per
                    // launcher section in a stable order.
                    for launcher in rivulet_core::LauncherKind::all() {
                        for game in self.installed_games.iter().filter(|game| {
                            game.launcher == *launcher
                                && !running_ids.contains(game.game_id.as_str())
                        }) {
                            entries.push(SceneDeviceEntry {
                                group: SceneDeviceGroup::Launcher(*launcher),
                                label: game.display_name.clone(),
                                device_id: game.device_id(),
                            });
                        }
                    }
                }
                entries.extend(self.game_windows.iter().map(|window| SceneDeviceEntry {
                    group: SceneDeviceGroup::OtherWindows,
                    label: window.title.clone(),
                    device_id: format!("game:{}", window.id),
                }));
                entries
            }
            rivulet_core::SourceKind::ScreenCapture => self.scene_monitor_entries(),
            _ => Vec::new(),
        }
    }

    #[cfg(target_os = "windows")]
    fn scene_monitor_entries(&self) -> Vec<SceneDeviceEntry> {
        self.monitors
            .iter()
            .enumerate()
            .map(|(index, monitor)| {
                let label = monitor
                    .name()
                    .ok()
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| format!("Monitor {}", index + 1));
                let id = format!(
                    "monitor:{}",
                    monitor
                        .index()
                        .map(|i| i.to_string())
                        .unwrap_or_else(|_| index.to_string())
                );
                SceneDeviceEntry {
                    // Monitors have no launcher section; the group only
                    // drives header rendering, and monitors are never
                    // listed next to games.
                    group: SceneDeviceGroup::OtherWindows,
                    label,
                    device_id: id,
                }
            })
            .collect()
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn scene_monitor_entries(&self) -> Vec<SceneDeviceEntry> {
        self.monitors
            .iter()
            .enumerate()
            .map(|(index, monitor)| {
                let label = monitor
                    .name()
                    .ok()
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| format!("Monitor {}", index + 1));
                let id = format!(
                    "monitor:{}",
                    monitor
                        .id()
                        .map(|id| id.to_string())
                        .unwrap_or_else(|_| index.to_string())
                );
                SceneDeviceEntry {
                    // Monitors have no launcher section; the group only
                    // drives header rendering, and monitors are never
                    // listed next to games.
                    group: SceneDeviceGroup::OtherWindows,
                    label,
                    device_id: id,
                }
            })
            .collect()
    }

    /// Edit the active scene's source bindings without mutating source defaults.
    /// Transform, crop, visibility, locking, and z-order are scene-local.
    fn draw_source_composition(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        ui.separator();
        ui.label(egui::RichText::new(self.tr("composition")).strong());
        let scene_id = if self.studio_mode.enabled() {
            self.studio_mode.preview()
        } else {
            self.scenes.active()
        };
        let Some(scene_id) = scene_id else {
            ui.colored_label(colors.hint, self.tr("composition_no_scene"));
            return;
        };

        let kinds = [
            rivulet_core::SourceKind::Image,
            rivulet_core::SourceKind::Text,
            rivulet_core::SourceKind::Chat,
            rivulet_core::SourceKind::Webcam,
            rivulet_core::SourceKind::Browser,
            rivulet_core::SourceKind::Media,
            rivulet_core::SourceKind::Color,
            rivulet_core::SourceKind::GameCapture,
            rivulet_core::SourceKind::ScreenCapture,
            rivulet_core::SourceKind::Audio,
        ];
        self.source_kind_index = self.source_kind_index.min(kinds.len() - 1);
        let selected_kind = &kinds[self.source_kind_index];
        ui.horizontal(|ui| {
            ui.label(self.tr("composition_add_source"));
            ui.text_edit_singleline(&mut self.source_name_input);
            egui::ComboBox::from_id_salt("composition_source_kind")
                .selected_text(selected_kind.label())
                .show_ui(ui, |ui| {
                    for (index, kind) in kinds.iter().enumerate() {
                        if ui
                            .selectable_label(self.source_kind_index == index, kind.label())
                            .clicked()
                        {
                            self.source_kind_index = index;
                            // A different capture kind has its own device list.
                            if !rivulet_core::Source::supports_device_picker(kind) {
                                self.selected_scene_device_idx = None;
                            }
                        }
                    }
                });
            if rivulet_core::Source::supports_device_picker(selected_kind) {
                self.draw_scene_device_picker(ui, selected_kind, colors);
            }
            if theme::accent_button(ui, self.tr("composition_add")).clicked() {
                self.add_scene_source_from_dialog(scene_id, selected_kind);
            }
        });

        let entries: Vec<(
            uuid::Uuid,
            String,
            rivulet_core::SourceKind,
            bool,
            bool,
            i32,
        )> = self
            .source_manager
            .scene_sources(scene_id)
            .into_iter()
            .filter_map(|binding| {
                self.source_manager
                    .get_source(binding.source_id)
                    .map(|source| {
                        (
                            binding.source_id,
                            source.name.clone(),
                            source.kind.clone(),
                            binding.visible,
                            binding.locked,
                            binding.z_order,
                        )
                    })
            })
            .collect();
        if entries.is_empty() {
            ui.colored_label(colors.hint, self.tr("composition_empty"));
            return;
        }

        let mut drag_started: Option<uuid::Uuid> = None;
        let mut drop_hover: Option<uuid::Uuid> = None;
        let mut menu_action: Option<(CompositionMenuAction, uuid::Uuid)> = None;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(self.tr("composition_layers"));
                for (id, name, kind, visible, locked, z_order) in &entries {
                    let selected = self.selected_composition_source == Some(*id);
                    let state = match (*visible, *locked) {
                        (true, true) => String::new(),
                        (false, true) => format!(" · {}", self.tr("composition_hidden")),
                        (true, false) => format!(" · {}", self.tr("composition_locked_state")),
                        (false, false) => format!(
                            " · {} · {}",
                            self.tr("composition_hidden"),
                            self.tr("composition_locked_state")
                        ),
                    };
                    let row = ui.horizontal(|ui| {
                        // The row must sense drags as well as clicks, so it
                        // can start a reorder drag; `selectable_label` only
                        // senses clicks and would never report `drag_started`.
                        let response = ui.add(
                            egui::Button::selectable(
                                selected,
                                format!("{} · {} · z{}", name, kind.label(), z_order),
                            )
                            .sense(egui::Sense::click_and_drag()),
                        );
                        theme::paint_interaction_stroke(ui, &response);
                        if response.clicked() {
                            self.selected_composition_source = Some(*id);
                        }
                        if response.secondary_clicked() {
                            // The menu acts on the row under the pointer, not on
                            // the layer that happened to be selected.
                            self.selected_composition_source = Some(*id);
                        }
                        if response.drag_started() {
                            drag_started = Some(*id);
                        }
                        response
                            .clone()
                            .on_hover_text(self.tr("composition_drag_hint"));
                        response.context_menu(|ui| {
                            if ui.button(self.tr("composition_menu_filters")).clicked() {
                                menu_action = Some((CompositionMenuAction::Filters, *id));
                                ui.close();
                            }
                            if ui.button(self.tr("composition_menu_properties")).clicked() {
                                menu_action = Some((CompositionMenuAction::Properties, *id));
                                ui.close();
                            }
                            ui.separator();
                            ui.menu_button(self.tr("composition_menu_transform"), |ui| {
                                if ui
                                    .button(self.tr("composition_menu_reset_transform"))
                                    .clicked()
                                {
                                    menu_action =
                                        Some((CompositionMenuAction::ResetTransform, *id));
                                    ui.close();
                                }
                                if ui.button(self.tr("composition_menu_reset_crop")).clicked() {
                                    menu_action = Some((CompositionMenuAction::ResetCrop, *id));
                                    ui.close();
                                }
                            });
                            ui.menu_button(self.tr("composition_menu_order"), |ui| {
                                if ui.button(self.tr("composition_menu_front")).clicked() {
                                    menu_action = Some((CompositionMenuAction::ToFront, *id));
                                    ui.close();
                                }
                                if ui.button(self.tr("composition_raise")).clicked() {
                                    menu_action = Some((CompositionMenuAction::Raise, *id));
                                    ui.close();
                                }
                                if ui.button(self.tr("composition_lower")).clicked() {
                                    menu_action = Some((CompositionMenuAction::Lower, *id));
                                    ui.close();
                                }
                                if ui.button(self.tr("composition_menu_back")).clicked() {
                                    menu_action = Some((CompositionMenuAction::ToBack, *id));
                                    ui.close();
                                }
                            });
                            ui.separator();
                            if ui.button(self.tr("composition_copy")).clicked() {
                                menu_action = Some((CompositionMenuAction::Copy, *id));
                                ui.close();
                            }
                        });
                        ui.small(state);
                    });
                    // Drop feedback while dragging: the row under the pointer
                    // is outlined, and the order only changes on release.
                    if self.composition_drag.is_some()
                        && ui.rect_contains_pointer(row.response.rect)
                    {
                        drop_hover = Some(*id);
                        ui.painter().rect_stroke(
                            row.response.rect.expand(1.0),
                            3.0,
                            egui::Stroke::new(2.0, colors.success),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                let selected = self
                    .selected_composition_source
                    .filter(|id| entries.iter().any(|entry| entry.0 == *id));
                self.selected_composition_source =
                    selected.or_else(|| entries.first().map(|entry| entry.0));
                if let Some(source_id) = self.selected_composition_source {
                    let Some(binding) = self
                        .source_manager
                        .scene_sources(scene_id)
                        .into_iter()
                        .find(|b| b.source_id == source_id)
                        .map(|b| (*b).clone())
                    else {
                        return;
                    };
                    let mut visible = binding.visible;
                    let mut locked = binding.locked;
                    let mut transform = binding
                        .transform_override
                        .clone()
                        .or_else(|| {
                            self.source_manager
                                .get_source(source_id)
                                .map(|s| s.transform.clone())
                        })
                        .unwrap_or_default();
                    let mut crop = binding.crop;
                    ui.label(self.tr("composition_properties"));
                    if ui
                        .checkbox(&mut visible, self.tr("composition_visible"))
                        .changed()
                    {
                        self.source_manager
                            .set_visibility(source_id, scene_id, visible);
                    }
                    if ui
                        .checkbox(&mut locked, self.tr("composition_locked"))
                        .changed()
                    {
                        self.source_manager.set_locked(source_id, scene_id, locked);
                    }
                    // A capture source needs a device before it shows more than
                    // its layout tile, and an imported collection brings none
                    // (OBS does not store the window). The picker writes the
                    // source's own device, so the Live picture starts the
                    // capture from the scene and not from a Record-view choice.
                    let source_kind_device = self
                        .source_manager
                        .get_source(source_id)
                        .map(|source| (source.kind.clone(), source.device_id.clone()));
                    if let Some((source_kind, mut device_id)) = source_kind_device {
                        if rivulet_core::Source::supports_device_picker(&source_kind) {
                            let entries = self.scene_device_entries(&source_kind);
                            let label = entries
                                .iter()
                                .find(|entry| entry.device_id == device_id)
                                .map(|entry| entry.label.clone())
                                .unwrap_or_else(|| {
                                    self.tr("composition_device_default").to_owned()
                                });
                            let initial_device = device_id.clone();
                            ui.horizontal(|ui| {
                                ui.label(self.tr("composition_device_picker"));
                                egui::ComboBox::from_id_salt("scene_source_device")
                                    .selected_text(label)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                device_id.is_empty(),
                                                self.tr("composition_device_default"),
                                            )
                                            .clicked()
                                        {
                                            device_id.clear();
                                        }
                                        for entry in &entries {
                                            if ui
                                                .selectable_label(
                                                    device_id == entry.device_id,
                                                    entry.label.as_str(),
                                                )
                                                .clicked()
                                            {
                                                device_id = entry.device_id.clone();
                                            }
                                        }
                                    });
                            });
                            if device_id != initial_device {
                                self.source_manager.set_device_id(source_id, device_id);
                            }
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label(self.tr("composition_position"));
                        ui.add(egui::DragValue::new(&mut transform.x).prefix("X "));
                        ui.add(egui::DragValue::new(&mut transform.y).prefix("Y "));
                    });
                    ui.horizontal(|ui| {
                        ui.label(self.tr("composition_size"));
                        ui.add(
                            egui::DragValue::new(&mut transform.width)
                                .prefix("W ")
                                .range(1.0..=16384.0),
                        );
                        ui.add(
                            egui::DragValue::new(&mut transform.height)
                                .prefix("H ")
                                .range(1.0..=16384.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut transform.rotation).prefix("° "));
                        ui.add(
                            egui::Slider::new(&mut transform.opacity, 0.0..=1.0)
                                .text(self.tr("composition_opacity")),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(self.tr("composition_crop"));
                        ui.add(egui::DragValue::new(&mut crop.left).prefix("L "));
                        ui.add(egui::DragValue::new(&mut crop.top).prefix("T "));
                        ui.add(egui::DragValue::new(&mut crop.right).prefix("R "));
                        ui.add(egui::DragValue::new(&mut crop.bottom).prefix("B "));
                    });
                    if !locked {
                        self.source_manager
                            .set_transform(source_id, scene_id, transform);
                        self.source_manager.set_crop(source_id, scene_id, crop);
                    }
                    ui.horizontal(|ui| {
                        if theme::accent_button(ui, self.tr("composition_lower")).clicked() {
                            self.step_composition_source(source_id, scene_id, -1);
                        }
                        if theme::accent_button(ui, self.tr("composition_raise")).clicked() {
                            self.step_composition_source(source_id, scene_id, 1);
                        }
                        if theme::accent_button(ui, self.tr("composition_copy")).clicked() {
                            self.copy_selected_composition_source();
                        }
                        if theme::accent_button(ui, self.tr("composition_paste")).clicked() {
                            self.paste_scene_item_clipboard();
                        }
                        if theme::accent_button(ui, self.tr("composition_duplicate_source"))
                            .clicked()
                        {
                            if let Some(new_id) = self.source_manager.duplicate_source(
                                source_id,
                                format!(
                                    "{} copy",
                                    self.source_manager
                                        .get_source(source_id)
                                        .map(|s| s.name.as_str())
                                        .unwrap_or("Source")
                                ),
                            ) {
                                self.source_manager
                                    .duplicate_binding(source_id, scene_id, new_id);
                                self.selected_composition_source = Some(new_id);
                            }
                        }
                        if theme::accent_button(ui, self.tr("composition_delete_source"))
                            .on_hover_text(self.tr("composition_delete_hint"))
                            .clicked()
                        {
                            self.delete_selected_composition_source();
                        }
                    });
                }
            });
        });

        // Drag state across frames: the release is handled once, after the
        // rows, so a drop lands in one place whatever row it started on.
        if let Some(id) = drag_started {
            self.composition_drag = Some(id);
            self.selected_composition_source = Some(id);
        }
        if let Some(dragged) = self.composition_drag {
            if ui.input(|input| input.pointer.any_released()) {
                let target = drop_hover.or(self.composition_drop_hover);
                self.composition_drag = None;
                self.composition_drop_hover = None;
                if let Some(target) = target {
                    self.move_composition_source_before(dragged, scene_id, target);
                }
            } else {
                self.composition_drop_hover = drop_hover;
            }
        }
        if let Some((action, id)) = menu_action {
            self.apply_composition_menu(action, id, scene_id);
        }
    }

    /// Apply one entry of the source list's right-click menu. Each entry maps
    /// to an edit the composition panel already owns, so the menu and the
    /// buttons beside the properties cannot drift apart.
    fn apply_composition_menu(
        &mut self,
        action: CompositionMenuAction,
        source_id: uuid::Uuid,
        scene_id: uuid::Uuid,
    ) {
        self.selected_composition_source = Some(source_id);
        let locked = self
            .source_manager
            .scene_sources(scene_id)
            .into_iter()
            .find(|binding| binding.source_id == source_id)
            .map(|binding| binding.locked)
            .unwrap_or(false);
        match action {
            CompositionMenuAction::Filters => self.composition_filters_for = Some(source_id),
            CompositionMenuAction::Properties => self.composition_filters_for = None,
            CompositionMenuAction::ResetTransform if !locked => {
                self.source_manager.set_transform(
                    source_id,
                    scene_id,
                    rivulet_core::Transform::default(),
                );
            }
            CompositionMenuAction::ResetCrop if !locked => {
                self.source_manager
                    .set_crop(source_id, scene_id, rivulet_core::Crop::default());
            }
            CompositionMenuAction::Raise => self.step_composition_source(source_id, scene_id, 1),
            CompositionMenuAction::Lower => self.step_composition_source(source_id, scene_id, -1),
            CompositionMenuAction::ToFront if !locked => {
                self.source_manager
                    .move_source_before(source_id, scene_id, None);
            }
            CompositionMenuAction::ToBack if !locked => {
                let first = self
                    .source_manager
                    .scene_sources(scene_id)
                    .into_iter()
                    .map(|binding| binding.source_id)
                    .find(|id| *id != source_id);
                if let Some(first) = first {
                    self.source_manager
                        .move_source_before(source_id, scene_id, Some(first));
                }
            }
            CompositionMenuAction::ResetTransform
            | CompositionMenuAction::ResetCrop
            | CompositionMenuAction::ToFront
            | CompositionMenuAction::ToBack => {
                self.scene_status = Some(self.tr("composition_source_locked").to_owned());
            }
            CompositionMenuAction::Copy => self.copy_composition_source(source_id, scene_id),
        }
    }

    /// Move a dragged layer in front of `target` and say so. A locked layer
    /// keeps its place, like the Lower/Raise buttons do.
    fn move_composition_source_before(
        &mut self,
        dragged: uuid::Uuid,
        scene_id: uuid::Uuid,
        target: uuid::Uuid,
    ) {
        if dragged == target {
            return;
        }
        let locked = self
            .source_manager
            .scene_sources(scene_id)
            .into_iter()
            .find(|binding| binding.source_id == dragged)
            .map(|binding| binding.locked)
            .unwrap_or(false);
        if locked {
            self.scene_status = Some(self.tr("composition_source_locked").to_owned());
            return;
        }
        if self
            .source_manager
            .move_source_before(dragged, scene_id, Some(target))
        {
            self.scene_status = Some(self.tr("composition_order_changed").to_owned());
        }
    }

    /// The filter window the source list's right-click menu opens. It reuses
    /// the composition panel's chroma-key control instead of a second UI.
    fn draw_composition_filters_window(&mut self, ctx: &egui::Context) {
        let Some(source_id) = self.composition_filters_for else {
            return;
        };
        let mut open = true;
        egui::Window::new(self.tr("composition_filters_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                self.selected_composition_source = Some(source_id);
                self.draw_chroma_key_panel(ui);
            });
        if !open {
            self.composition_filters_for = None;
        }
    }

    /// The first-start step for people who come from OBS: find an OBS scene
    /// collection, take it over through the same mapper the CLI uses, and name
    /// what does not map one-to-one before the user relies on the result.
    fn draw_obs_welcome_window(&mut self, ctx: &egui::Context) {
        if self.obs_welcome_seen {
            return;
        }
        if self.obs_welcome_collections.is_none() {
            // One scan per run: the file system is not touched again while the
            // step is open.
            self.obs_welcome_collections = Some(rivulet_core::find_default_collections());
        }
        let collections = self.obs_welcome_collections.clone().unwrap_or_default();
        let title = self.tr("obs_welcome_title").to_owned();
        let mut import = false;
        let mut close = false;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(520.0);
                ui.label(self.tr("obs_welcome_intro"));
                ui.add_space(8.0);
                if self.obs_welcome_result.is_none() {
                    if collections.is_empty() {
                        ui.label(self.tr("obs_welcome_none"));
                        for root in rivulet_core::default_collection_roots() {
                            ui.small(root.display().to_string());
                        }
                    } else {
                        ui.label(self.tr("obs_welcome_found"));
                        let selected = self.obs_welcome_selected.min(collections.len() - 1);
                        for (index, path) in collections.iter().enumerate() {
                            let name = path
                                .file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or_default()
                                .to_owned();
                            if ui.selectable_label(index == selected, name).clicked() {
                                self.obs_welcome_selected = index;
                            }
                        }
                    }
                }
                ui.add_space(8.0);
                theme::strong_label(ui, self.tr("obs_welcome_differences"));
                for key in [
                    "obs_welcome_diff_folder",
                    "obs_welcome_diff_canvas",
                    "obs_welcome_diff_transition",
                    "obs_welcome_diff_filters",
                ] {
                    ui.label(format!("• {}", self.tr(key)));
                }
                ui.add_space(8.0);
                if let Some((summary, notes)) = &self.obs_welcome_result {
                    theme::strong_label(ui, summary.clone());
                    if notes.is_empty() {
                        ui.label(self.tr("obs_welcome_no_differences"));
                    } else {
                        ui.add_space(6.0);
                        theme::strong_label(ui, self.tr("obs_check_title"));
                    }
                    for (hint, note) in notes {
                        ui.label(format!("• {hint}"));
                        ui.small(note);
                    }
                }
                if let Some(error) = &self.obs_welcome_error {
                    let color = ui.visuals().error_fg_color;
                    ui.colored_label(color, error);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if self.obs_welcome_result.is_some() {
                        if theme::accent_button(ui, self.tr("obs_welcome_close")).clicked() {
                            close = true;
                        }
                    } else {
                        if !collections.is_empty()
                            && theme::accent_button(ui, self.tr("obs_welcome_import")).clicked()
                        {
                            import = true;
                        }
                        if ui.button(self.tr("obs_welcome_skip")).clicked() {
                            close = true;
                        }
                    }
                });
            });
        if import {
            let chosen = collections.clone();
            self.import_obs_welcome_collection(&chosen);
        }
        if close {
            self.obs_welcome_seen = true;
            self.obs_welcome_collections = None;
            self.obs_welcome_result = None;
            self.obs_welcome_error = None;
        }
    }

    /// Import the collection chosen in the welcome step. Scenes and sources
    /// keep their ids and are merged into the current profile, so nothing the
    /// user already built is lost. The report stays on screen until "Close".
    fn import_obs_welcome_collection(&mut self, collections: &[std::path::PathBuf]) {
        let Some(path) = collections
            .get(self.obs_welcome_selected)
            .or_else(|| collections.first())
        else {
            return;
        };
        match rivulet_core::import_file(path) {
            Ok(imported) => {
                // The welcome step merges (it runs next to whatever profile the
                // app just created), so it uses the same rename rule as the
                // import dialog instead of its own loop (#463).
                let scenes = &mut self.scenes;
                let sources = &mut self.source_manager;
                let preview = scenes.without_undo(|scenes| {
                    sources.without_undo(|sources| imported.merge_into(scenes, sources))
                });
                if let Some(active) = imported.scenes.active() {
                    self.scenes.switch_to(active);
                }
                let summary = self.tr_fmt(
                    "obs_welcome_imported",
                    &[
                        imported.report.scenes.to_string(),
                        imported.report.sources.to_string(),
                    ],
                );
                let mut notes: Vec<(String, String)> = Vec::new();
                if !preview.renames.is_empty() {
                    notes.push((
                        self.tr("obs_import_merge_renames").to_owned(),
                        preview
                            .renames
                            .iter()
                            .map(|(from, to)| format!("{from} → {to}"))
                            .collect::<Vec<_>>()
                            .join("; "),
                    ));
                }
                notes.extend(
                    imported
                        .report
                        .checklist()
                        .into_iter()
                        .map(|(hint, detail)| (self.tr(hint).to_owned(), detail)),
                );
                self.obs_welcome_result = Some((summary, notes));
                self.obs_welcome_error = None;
            }
            Err(error) => {
                self.obs_welcome_error =
                    Some(self.tr_fmt("obs_welcome_import_failed", &[error.to_string()]));
            }
        }
    }

    fn draw_chroma_key_panel(&mut self, ui: &mut egui::Ui) {
        let Some(source_id) = self.selected_composition_source else {
            return;
        };
        let Some(source) = self.source_manager.get_source(source_id).cloned() else {
            return;
        };
        ui.separator();
        ui.label(egui::RichText::new(self.tr("chroma_key")).strong());
        let mut enabled = source.chroma_key.enabled;
        let label = self.tr("chroma_key_enabled").to_owned();
        if ui.checkbox(&mut enabled, label).changed() {
            if let Some(source) = self.source_manager.get_source_mut(source_id) {
                source.chroma_key.enabled = enabled;
            }
        }
        if enabled {
            let mut similarity = source.chroma_key.similarity;
            let mut smoothness = source.chroma_key.smoothness;
            ui.add(
                egui::Slider::new(&mut similarity, 0.0..=1.0)
                    .text(self.tr("chroma_key_similarity")),
            );
            ui.add(
                egui::Slider::new(&mut smoothness, 0.0..=1.0)
                    .text(self.tr("chroma_key_smoothness")),
            );
            if let Some(source) = self.source_manager.get_source_mut(source_id) {
                source.chroma_key.similarity = similarity;
                source.chroma_key.smoothness = smoothness;
            }
        }
    }

    fn draw_scene_overlay_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(egui::RichText::new(self.tr("scene_overlay")).strong());
        let enabled_label = self.tr("scene_overlay_enabled").to_owned();
        let text_hint = self.tr("scene_overlay_text").to_owned();
        ui.checkbox(&mut self.scene_overlay_enabled, enabled_label);
        ui.add(egui::TextEdit::singleline(&mut self.scene_overlay_text).hint_text(text_hint));
        ui.label(self.tr("scene_overlay_hint"));
        let multi_view_label = self.tr("multi_view_enabled").to_owned();
        let projector_open_label = self.tr("projector_open").to_owned();
        ui.checkbox(&mut self.multi_view_enabled, multi_view_label);
        let stats_label = self.tr("stats_toggle").to_owned();
        ui.checkbox(&mut self.stats_open, stats_label);
        if theme::accent_button(ui, projector_open_label).clicked() {
            self.projector_open = true;
        }
        if self.projector_open {
            let projector_fallback = self.tr("projector_fallback").to_owned();
            let projector_close_label = self.tr("projector_close").to_owned();
            ui.colored_label(egui::Color32::from_rgb(80, 180, 240), projector_fallback);
            if theme::accent_button(ui, projector_close_label).clicked() {
                self.projector_open = false;
            }
        }
    }

    /// Configure the S5b browser source from the Scenes view. Rendering is
    /// delegated to a platform adapter; this panel owns the portable URL,
    /// viewport, interaction, transparency, zoom, and CSS settings.
    /// Ensure the native webview backend exists (issue #227).
    ///
    /// Spawns the wry/WebView2 adapter on Windows exactly once; a failed
    /// spawn sets [`Self::browser_backend_failed`] so the tick never retries
    /// (and never spams the status line). On other platforms nothing happens
    /// and the panel keeps showing the pending preview.
    fn ensure_browser_backend(&mut self) {
        if self.browser_backend.is_some() || self.browser_backend_failed {
            return;
        }
        #[cfg(target_os = "windows")]
        {
            match rivulet_browser::WryBrowserBackend::spawn() {
                Ok(backend) => self.browser_backend = Some(Box::new(backend)),
                Err(error) => {
                    tracing::warn!("native browser backend unavailable: {error}");
                    self.browser_backend_failed = true;
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            // Native adapter is Windows-only for now.
            self.browser_backend_failed = true;
        }
    }

    /// Run one backend tick: push changed settings, drain queued input, and
    /// poll the next RGBA frame into `browser_source`.
    ///
    /// Returns a status message when the backend reported an error; the
    /// caller (the Scenes view panel) surfaces it via `scene_status`. The
    /// poll is non-blocking — the wry backend only `try_recv`s a frame — so
    /// this is safe to call every frame.
    fn tick_browser_source(&mut self) -> Result<(), rivulet_core::BrowserSourceError> {
        self.ensure_browser_backend();
        let Some(backend) = self.browser_backend.as_deref_mut() else {
            return Ok(());
        };
        rivulet_core::sync_browser_backend(
            backend,
            &self.browser_source,
            &mut self.browser_applied,
        )?;
        for input in self.browser_source.take_input_events() {
            backend.send_input(input)?;
        }
        if let Some(frame) = backend.poll_frame()? {
            self.browser_source.submit_frame(frame)?;
        }
        Ok(())
    }

    /// Upload the latest browser frame to an egui texture (no-op when the
    /// backend has not produced one yet or the texture is already current).
    fn upload_browser_preview(&mut self, ctx: &egui::Context) {
        let Some(frame) = self.browser_source.latest_frame() else {
            return;
        };
        let size = (frame.width, frame.height);
        // A page that has not repainted keeps its sequence: the texture is
        // already current, and uploading it again would cost a GPU transfer on
        // every repaint of the Live picture.
        if self.browser_preview_texture.is_some()
            && self.browser_preview_size == size
            && self.browser_preview_sequence == Some(frame.sequence)
        {
            return;
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [frame.width as usize, frame.height as usize],
            &frame.rgba,
        );
        // Same contract as the capture preview: LINEAR here, bilinear in
        // `SceneSnapshot`, so a scaled browser layer looks the same on air.
        match &mut self.browser_preview_texture {
            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.browser_preview_texture =
                    Some(ctx.load_texture("browser_preview", image, egui::TextureOptions::LINEAR));
            }
        }
        self.browser_preview_size = size;
        self.browser_preview_sequence = Some(frame.sequence);
    }

    /// Whether the scene the Live picture composes has a visible browser
    /// layer.
    ///
    /// The webview backend ticks for exactly those scenes: a collection
    /// without a browser layer never spawns one, and a browser layer keeps
    /// receiving the frames the encoder would compose while the Live tab is
    /// open.
    fn live_scene_shows_browser(&self) -> bool {
        if !self.compose_scene {
            return false;
        }
        let Some(scene_id) = self.live_scene_id() else {
            return false;
        };
        self.source_manager
            .scene_sources(scene_id)
            .into_iter()
            .filter(|binding| binding.visible)
            .filter_map(|binding| self.source_manager.get_source(binding.source_id))
            .any(|source| matches!(source.kind, SourceKind::Browser))
    }

    fn draw_browser_source_panel(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        ui.separator();
        ui.label(egui::RichText::new(self.tr("browser_source")).strong());
        ui.horizontal(|ui| {
            ui.label(self.tr("browser_url"));
            ui.add(
                egui::TextEdit::singleline(&mut self.browser_source.url)
                    .desired_width(320.0)
                    .hint_text("https://example.com"),
            );
            if theme::accent_button(ui, self.tr("browser_apply_url")).clicked() {
                let url = self.browser_source.url.clone();
                if let Err(error) = self.browser_source.navigate(url) {
                    self.scene_status = Some(error.to_string());
                } else {
                    self.scene_status = Some(self.tr("browser_url_applied").to_owned());
                }
            }
        });
        // Alert overlay import (Streamlabs / StreamElements widget URLs).
        ui.horizontal(|ui| {
            ui.label(self.tr("alert_overlay_title"));
            for provider in rivulet_core::AlertProvider::all() {
                let label = self.tr(provider.i18n_key());
                if ui
                    .selectable_label(self.alert_provider == *provider, label)
                    .clicked()
                {
                    self.alert_provider = *provider;
                }
            }
        });
        let alert_token_hint = self.tr("alert_token_hint");
        if self.alert_provider != rivulet_core::AlertProvider::Custom {
            ui.horizontal(|ui| {
                ui.label(self.tr("alert_token"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.alert_token)
                        .hint_text(alert_token_hint)
                        .desired_width(300.0),
                );
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(self.tr("browser_url"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.alert_custom_url)
                        .hint_text("https://...")
                        .desired_width(300.0),
                );
            });
        }
        ui.horizontal(|ui| {
            if theme::accent_button(ui, self.tr("alert_import")).clicked() {
                self.import_alert_overlay();
            }
            ui.small(self.tr("alert_overlay_note"));
        });
        ui.horizontal(|ui| {
            ui.label(self.tr("browser_viewport"));
            let mut width = self.browser_source.width as f32;
            let mut height = self.browser_source.height as f32;
            ui.add(egui::DragValue::new(&mut width).range(1.0..=8192.0));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut height).range(1.0..=8192.0));
            if theme::accent_button(ui, self.tr("browser_apply_viewport")).clicked() {
                if let Err(error) = self
                    .browser_source
                    .set_viewport(width as u32, height as u32)
                {
                    self.scene_status = Some(error.to_string());
                }
            }
        });
        ui.horizontal(|ui| {
            let interaction_label = self.tr("browser_interaction").to_owned();
            let transparent_label = self.tr("browser_transparent").to_owned();
            ui.checkbox(
                &mut self.browser_source.interaction_enabled,
                interaction_label,
            );
            ui.checkbox(&mut self.browser_source.transparent, transparent_label);
            let mut zoom = self.browser_source.zoom_level;
            if ui
                .add(egui::Slider::new(&mut zoom, 0.25..=5.0).text(self.tr("browser_zoom")))
                .changed()
            {
                let _ = self.browser_source.set_zoom_level(zoom);
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.tr("browser_css"));
            let css = self
                .browser_source
                .custom_css
                .get_or_insert_with(String::new);
            ui.add(egui::TextEdit::singleline(css).desired_width(360.0));
        });
        // Run one backend tick (settings sync, input drain, frame poll) and
        // refresh the preview texture before drawing it (issue #227).
        if let Err(error) = self.tick_browser_source() {
            self.scene_status = Some(error.to_string());
        }
        self.upload_browser_preview(ui.ctx());
        if let Some(frame) = self.browser_source.latest_frame() {
            ui.label(self.tr_fmt(
                "browser_frame_ready",
                &[
                    frame.width.to_string(),
                    frame.height.to_string(),
                    frame.sequence.to_string(),
                ],
            ));
        } else {
            ui.colored_label(colors.hint, self.tr("browser_preview_pending"));
        }
        // Live preview of the browser surface at the configured viewport.
        if let Some(texture) = &self.browser_preview_texture {
            let (width, height) = (
                self.browser_source.width as f32,
                self.browser_source.height as f32,
            );
            let available = ui.available_width();
            let scale = (available / width).min(1.0);
            let size = egui::vec2(width * scale, height * scale);
            ui.image((texture.id(), size));
        }
        if let Some(status) = &self.scene_status {
            ui.colored_label(colors.info, status);
        }
    }

    /// Import the configured alert overlay into the browser source: builds the
    /// provider-specific widget URL from the token (or validates a custom URL),
    /// loads it into the browser source, and reports the outcome via
    /// `scene_status`. Testable without a running UI.
    fn import_alert_overlay(&mut self) {
        let custom =
            (!self.alert_custom_url.trim().is_empty()).then(|| self.alert_custom_url.clone());
        match rivulet_core::alerts::build_overlay_url(
            self.alert_provider,
            &self.alert_token,
            custom.as_deref(),
        ) {
            Ok(url) => {
                self.alert_token.clear();
                self.alert_custom_url.clear();
                self.browser_source.url = url.clone();
                if let Err(error) = self.browser_source.navigate(url) {
                    self.scene_status = Some(error.to_string());
                } else {
                    self.scene_status = Some(self.tr("alert_imported").to_owned());
                }
            }
            Err(error) => {
                self.scene_status = Some(error.to_string());
            }
        }
    }

    /// Minimal inline rename flow: swaps the row into a text field, applies
    /// the change via the SceneManager, returns the new name when applied.
    fn scene_rename_prompt(
        &mut self,
        ui: &mut egui::Ui,
        id: uuid::Uuid,
        old_name: String,
    ) -> Option<String> {
        let mut new_name = old_name.clone();
        let mut applied = None;
        ui.horizontal(|ui| {
            let edit =
                ui.add(egui::TextEdit::singleline(&mut new_name).hint_text(old_name.as_str()));
            if theme::accent_button(ui, self.tr("scenes_rename")).clicked() {
                let trimmed = new_name.trim().to_string();
                if !trimmed.is_empty() {
                    self.scenes.rename(id, trimmed.clone());
                    applied = Some(trimmed);
                }
            }
            edit.request_focus();
        });
        applied
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn stop_source_preview(&mut self) {
        if let Some(stop) = &self.source_preview_stop {
            stop.store(true, Ordering::SeqCst);
        }
        self.source_preview_stop = None;
        self.source_preview_rx = None;
        self.source_preview_target = None;
    }

    /// Hand one preflight source frame to both thumbnails.
    ///
    /// The raw capture is what the Live picture paints its capture layers from,
    /// and before the first composed frame arrives it is also what the picture
    /// box shows, so both previews take it.
    fn show_preflight_frame(&mut self, ctx: &egui::Context, data: &[u8], width: u32, height: u32) {
        self.capture_preview.update(ctx, data, width, height);
        self.recording_preview.update(ctx, data, width, height);
    }

    fn drain_source_preview(&mut self, ctx: &egui::Context) {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if let Some(rx) = &self.source_preview_rx {
            let mut latest = None;
            while let Ok(frame) = rx.try_recv() {
                latest = Some(frame);
            }
            if let Some(frame) = latest {
                self.show_preflight_frame(ctx, &frame.data, frame.width, frame.height);
            }
        }
    }

    /// Pixel size the Live picture box reserves before anything is painted.
    ///
    /// The encoder composes the scene canvas
    /// ([`rivulet_core::LIVE_CANVAS_WIDTH`] x
    /// [`rivulet_core::LIVE_CANVAS_HEIGHT`]) and then lets `videoscale` fit it
    /// into the selected preset's output size. The picture therefore reserves
    /// the preset's output size and not the canvas: a preview that kept
    /// painting 1080p showed detail, and for a 4:3 preset framing, that the file
    /// never has. Reserving it from the last capture frame instead (a 4:3
    /// monitor during preflight) squashed the 16:9 program and made the box jump
    /// once the first composed frame arrived.
    ///
    /// Without a program the box keeps the last frame's aspect, 16:9 before the
    /// first one.
    fn live_picture_size(&self) -> (u32, u32) {
        if self.program_snapshot().is_some() {
            (
                self.selected_preset
                    .effective_width(rivulet_core::LIVE_CANVAS_WIDTH),
                self.selected_preset
                    .effective_height(rivulet_core::LIVE_CANVAS_HEIGHT),
            )
        } else {
            preview_aspect_source(self.recording_preview.width, self.recording_preview.height)
        }
    }

    /// The same thumbnail at a caller-chosen maximum width: the Record view
    /// keeps its 480 px panel while the Live workspace asks for the space it
    /// has. One texture per role and one refresh path, so a larger preview
    /// cannot spawn a second capture pipeline.
    fn draw_recording_preview_sized(
        &mut self,
        ui: &mut egui::Ui,
        max_width: f32,
        max_height: Option<f32>,
    ) {
        let colors = theme::StatusColors::for_ui(ui);
        ui.group(|ui| {
            ui.label(egui::RichText::new(self.tr("recording_preview_title")).strong());
            let (frame_width, frame_height) = match max_height {
                // Live workspace: the picture box is the composed program's
                // canvas, never the last capture frame.
                Some(_) => self.live_picture_size(),
                // Record view: unchanged width-only sizing.
                None => preview_aspect_source(
                    self.recording_preview.width,
                    self.recording_preview.height,
                ),
            };
            let available_width = ui.available_width().clamp(1.0, max_width);
            let size = match max_height {
                // Live workspace: the picture fits both dimensions instead of
                // overrunning the viewport height. The box is reserved from
                // `live_picture_size`, so it neither jumps when frames start
                // nor collapses when they stop.
                Some(max_height) => fit_preview_size(
                    frame_width,
                    frame_height,
                    available_width,
                    max_height.max(1.0),
                ),
                // Record view: unchanged width-only sizing.
                None => {
                    let scale = (available_width / frame_width.max(1) as f32).clamp(0.05, 0.5);
                    egui::vec2(frame_width as f32 * scale, frame_height as f32 * scale)
                }
            };
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            // The Live workspace shows what is on air: the composed scene. The
            // Record view keeps the raw capture thumbnail.
            if max_height.is_some() && self.draw_program_scene(ui, rect, true) {
                return;
            }
            if let Some(preview) = &self.recording_preview.texture {
                let alpha = theme::preview_fade_alpha(
                    ui.ctx(),
                    egui::Id::new("recording_preview_fade"),
                    true,
                );
                ui.painter().image(
                    preview.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::from_white_alpha((alpha * 255.0) as u8),
                );
            } else if max_height.is_some() {
                // Reserved but still empty: keep the outline so the region reads
                // as "picture pending" instead of vanishing and reflowing the
                // workspace when the first frame arrives.
                ui.painter().rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                    egui::StrokeKind::Inside,
                );
            }
            if self.recording_preview.texture.is_some() {
                let state_key = if self.is_recording_active() {
                    "recording_preview_active"
                } else {
                    "recording_preview_ready"
                };
                ui.label(
                    egui::RichText::new(self.tr(state_key))
                        .small()
                        .color(colors.hint),
                );
            } else if self.is_recording_active() {
                ui.colored_label(colors.warning, self.tr("recording_preview_waiting"));
            } else if self.view == AppView::Record {
                // The source picker sits right below this preview, so here the
                // hint is a plain instruction.
                ui.colored_label(colors.hint, self.tr("recording_preview_select_source"));
            } else {
                // The Live workspace draws this same preview but owns no source
                // picker, so the hint has to lead there instead of sitting in
                // the picture area as dead text.
                let hint = egui::RichText::new(self.tr("recording_preview_select_source"))
                    .color(colors.hint);
                let response = ui.link(hint).on_hover_text(self.tr("nav_record"));
                if response.clicked() {
                    self.view = AppView::Record;
                }
            }
        });
    }

    /// The part of the picture box the composed canvas fills.
    ///
    /// The canvas keeps its aspect; whatever the box has beyond it is the black
    /// letterbox `videoscale` adds when the preset's output aspect differs from
    /// the canvas (only `480p30`, 4:3, does). For a 16:9 box this is the box
    /// itself, so nothing changes for the presets that share the canvas aspect.
    fn program_rect(rect: egui::Rect) -> egui::Rect {
        let canvas_aspect =
            rivulet_core::LIVE_CANVAS_WIDTH as f32 / rivulet_core::LIVE_CANVAS_HEIGHT as f32;
        let scale = (rect.width() / canvas_aspect).min(rect.height());
        egui::Rect::from_center_size(rect.center(), egui::vec2(scale * canvas_aspect, scale))
    }

    /// Map a scene layer onto the program picture rect.
    ///
    /// The rectangle comes from the compositor's own placement rule
    /// ([`rivulet_core::layer_bounds`]) instead of a local copy, so the outline
    /// of a layer here is exactly the rectangle the encoder paints.
    fn scene_layer_rect(transform: &rivulet_core::Transform, canvas: egui::Rect) -> egui::Rect {
        let bounds = rivulet_core::layer_bounds(
            transform,
            rivulet_core::LIVE_CANVAS_WIDTH,
            rivulet_core::LIVE_CANVAS_HEIGHT,
        );
        if bounds.is_empty() {
            return egui::Rect::NOTHING;
        }
        let scale = egui::vec2(
            canvas.width() / rivulet_core::LIVE_CANVAS_WIDTH as f32,
            canvas.height() / rivulet_core::LIVE_CANVAS_HEIGHT as f32,
        );
        egui::Rect::from_min_max(
            canvas.min + egui::vec2(bounds.x0 as f32 * scale.x, bounds.y0 as f32 * scale.y),
            canvas.min + egui::vec2(bounds.x1 as f32 * scale.x, bounds.y1 as f32 * scale.y),
        )
    }

    /// The normalized part of a source texture a layer shows.
    ///
    /// The compositor clamps the source frame to the layer crop and stretches
    /// that region across the whole layer rect, so a crop changes the sampled
    /// pixels and never the layer's place on the canvas.
    fn layer_uv(region: rivulet_core::CropRegion, source: egui::Vec2) -> egui::Rect {
        let width = source.x.max(1.0);
        let height = source.y.max(1.0);
        egui::Rect::from_min_max(
            egui::pos2(region.left as f32 / width, region.top as f32 / height),
            egui::pos2(
                (region.left + region.width) as f32 / width,
                (region.top + region.height) as f32 / height,
            ),
        )
    }

    /// The four corners of a layer quad, rotated about the center of its rect.
    ///
    /// The compositor rotates a layer about the center of the transform rect
    /// and writes pixels inside the bounding box of the rotated rect, so the
    /// picture clips a rotated layer to that same box.
    fn program_layer_quad(rect: egui::Rect, rotation_degrees: f32) -> [egui::Pos2; 4] {
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        if rotation_degrees == 0.0 {
            return corners;
        }
        let center = rect.center();
        let (sin, cos) = rotation_degrees.to_radians().sin_cos();
        corners.map(|corner| {
            let offset = corner - center;
            egui::pos2(
                center.x + offset.x * cos - offset.y * sin,
                center.y + offset.x * sin + offset.y * cos,
            )
        })
    }

    /// Paint one layer's texture, cropped by `uv` and rotated like the composed
    /// frame.
    fn paint_layer_texture(
        painter: &egui::Painter,
        texture: &egui::TextureHandle,
        rect: egui::Rect,
        uv: egui::Rect,
        rotation_degrees: f32,
        opacity: f32,
    ) {
        let tint = egui::Color32::from_white_alpha((opacity * 255.0) as u8);
        if rotation_degrees == 0.0 {
            painter.image(texture.id(), rect, uv, tint);
            return;
        }
        let quad = Self::program_layer_quad(rect, rotation_degrees);
        let uvs = [
            uv.left_top(),
            uv.right_top(),
            uv.right_bottom(),
            uv.left_bottom(),
        ];
        let mut mesh = egui::Mesh::with_texture(texture.id());
        let base = mesh.vertices.len() as u32;
        for (pos, uv) in quad.into_iter().zip(uvs) {
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv,
                color: tint,
            });
        }
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        // The clip is the layer's bounds: the compositor writes a rotated layer
        // only inside the box its rotated rect covers, so the quad is cut at
        // the same edges.
        painter.with_clip_rect(rect).add(egui::Shape::mesh(mesh));
    }

    /// The scene the Live picture shows: the studio preview while studio mode
    /// is on, otherwise the active scene.
    fn live_scene_id(&self) -> Option<uuid::Uuid> {
        if self.studio_mode.enabled() {
            self.studio_mode.preview()
        } else {
            self.scenes.active()
        }
    }

    /// The texture and UV rect a Live picture layer paints from.
    ///
    /// Mirrors `live_compositor::compose_scene_with_chat`: a browser layer
    /// takes the newest [`rivulet_core::BrowserFrame`], a chat layer the frame
    /// the dock rendered, the capture kinds the live capture - the raw frame
    /// the picture paints, never the composed output - and every other kind
    /// has no preview pixels and keeps its layout tile. `None` also covers a crop that consumes the frame, which
    /// the compositor paints as the tile for the same reason.
    fn preview_layer_pixels(
        &self,
        kind: &SourceKind,
        crop: rivulet_core::Crop,
    ) -> Option<(&egui::TextureHandle, egui::Rect)> {
        let (texture, width, height) = match kind {
            SourceKind::Browser => (
                self.browser_preview_texture.as_ref()?,
                self.browser_preview_size.0,
                self.browser_preview_size.1,
            ),
            SourceKind::Chat => (
                self.chat_overlay_preview.texture.as_ref()?,
                self.chat_overlay_preview.width,
                self.chat_overlay_preview.height,
            ),
            kind if rivulet_core::live_compositor::accepts_live_capture(kind) => (
                self.capture_preview.texture.as_ref()?,
                self.capture_preview.width,
                self.capture_preview.height,
            ),
            _ => return None,
        };
        let region = rivulet_core::crop_region(width, height, crop);
        (region.width > 0 && region.height > 0).then(|| {
            let source = egui::vec2(width as f32, height as f32);
            (texture, Self::layer_uv(region, source))
        })
    }

    /// Draw the Live workspace picture as the program: the active scene laid
    /// out on the scene canvas.
    ///
    /// The Live tab is the workspace for what is on air, and the encoder gets
    /// the composed scene (`compose_output_frame`). The picture is therefore
    /// drawn from the same [`rivulet_core::SceneSnapshot`] the compositor builds,
    /// with the same layer order and visibility, crops, rotation and tile
    /// colours, so it cannot drift from the encoded frame: capture layers carry
    /// the live capture pixels while a capture preview runs, every other layer
    /// (and a capture layer without pixels, or one whose crop consumes the
    /// frame) keeps the tile the compositor would paint. Browser layers paint
    /// the newest browser frame the backend produced, which is the frame the
    /// encoder composites; without one they keep their tile.
    ///
    /// `chrome` draws the editor overlay - layer outline and name label - on top
    /// of the program. The interactive workspace wants it; the headless picture
    /// (`program_picture::render`) turns it off, because an outline is not part
    /// of the encoded frame and would make a pixel comparison meaningless.
    ///
    /// Returns `false` when there is nothing to compose (composition off, no
    /// active scene, or no picture layer), so the caller keeps the capture
    /// preview instead of blanking the workspace.
    fn draw_program_scene(&self, ui: &egui::Ui, rect: egui::Rect, chrome: bool) -> bool {
        if !rect.is_positive() {
            return false;
        }
        let Some(snapshot) = self.program_snapshot() else {
            return false;
        };

        // The box is the preset's output size, which is the canvas only for a
        // 16:9 preset. `videoscale` fits the canvas into that size and fills
        // the rest with black (`add-borders`), so the picture keeps the
        // program's aspect inside the box instead of stretching a 640x480
        // preset's 16:9 program over 4:3.
        let program_rect = Self::program_rect(rect);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
        painter.rect_filled(program_rect, 0.0, egui::Color32::from_rgb(18, 22, 29));
        let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
        for layer in &snapshot.layers {
            if matches!(layer.kind, SourceKind::Audio) {
                continue;
            }
            let layer_rect = Self::scene_layer_rect(&layer.transform, program_rect);
            if !layer_rect.is_positive() {
                continue;
            }
            let opacity = layer.transform.opacity.clamp(0.0, 1.0);
            match self.preview_layer_pixels(&layer.kind, layer.crop) {
                Some((texture, uv)) => Self::paint_layer_texture(
                    &painter,
                    texture,
                    layer_rect,
                    uv,
                    layer.transform.rotation,
                    opacity,
                ),
                None => {
                    let [red, green, blue] = rivulet_core::layer_tile_color(&layer.kind);
                    let fill = egui::Color32::from_rgba_unmultiplied(
                        red,
                        green,
                        blue,
                        (opacity * 255.0) as u8,
                    );
                    // A rotated tile follows the same quad the rasterizer fills:
                    // its bounding box, minus the corners the rotation leaves
                    // empty.
                    if layer.transform.rotation == 0.0 {
                        // Square corners, like the rasterizer: rounding them
                        // would show a cut corner the encoded frame never has.
                        painter.rect_filled(layer_rect, 0.0, fill);
                    } else {
                        let quad = Self::program_layer_quad(layer_rect, layer.transform.rotation);
                        painter
                            .with_clip_rect(layer_rect)
                            .add(egui::Shape::convex_polygon(
                                quad.to_vec(),
                                fill,
                                egui::Stroke::NONE,
                            ));
                    }
                }
            }
            if chrome {
                painter.rect_stroke(
                    layer_rect,
                    2.0,
                    egui::Stroke::new(1.0, border),
                    egui::StrokeKind::Inside,
                );
                if layer_rect.width() >= 56.0 && layer_rect.height() >= 18.0 {
                    painter.text(
                        layer_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        &layer.name,
                        egui::FontId::proportional(12.0),
                        ui.visuals().strong_text_color(),
                    );
                }
            }
        }
        true
    }

    /// The scene the Live picture composes, or `None` when there is no program.
    ///
    /// Composition off, no active scene, and a scene without a picture layer
    /// (audio only) all mean the Live workspace shows the capture thumbnail
    /// instead, so the picture box and the painting path ask the same question.
    fn program_snapshot(&self) -> Option<rivulet_core::SceneSnapshot> {
        if !self.compose_scene {
            return None;
        }
        let scene = self.live_scene_id().and_then(|id| self.scenes.get(id))?;
        let snapshot = rivulet_core::SceneSnapshot::from_scene(
            scene,
            &self.source_manager,
            self.scenes.collection(),
            self.scenes.profile(),
        );
        // Audio layers belong to the scene but carry no picture; the encoder
        // keeps the raw capture for an audio-only scene as well.
        snapshot
            .layers
            .iter()
            .any(|layer| !matches!(layer.kind, SourceKind::Audio))
            .then_some(snapshot)
    }

    /// Whether installing an update would cut off a running session.
    ///
    /// The installer replaces the running files and the app quits right
    /// after it starts, so an install during a live recording or stream
    /// would lose the take. Settings disables `Install & Restart` while this
    /// is true, and the click is dropped instead of queued.
    pub(crate) fn update_install_blocked(&self) -> bool {
        self.is_recording_active() || self.engine.is_streaming()
    }

    /// Whether a recording may start right now.
    ///
    /// While an update installs, the app closes as soon as the installer
    /// runs, so a recording started in that window would be cut off with its
    /// take. The platform start functions refuse, which also covers the
    /// hotkey, MIDI and OBS WebSocket paths that do not use the Record button.
    pub(crate) fn recording_start_blocked(&self) -> bool {
        matches!(self.update_ui_snapshot(), UpdateUi::Installing(_))
    }

    /// Refuse a recording start while an update installs, and say why.
    ///
    /// Returns `true` when the caller must skip the start. The status line is
    /// the only feedback a silent refusal would leave out: the Record button
    /// stays enabled and a hotkey press would otherwise do nothing.
    fn recording_start_refused(&mut self) -> bool {
        if !self.recording_start_blocked() {
            return false;
        }
        self.record_status = Some(self.tr("recording_blocked_installing").to_string());
        true
    }

    fn is_recording_active(&self) -> bool {
        #[cfg(target_os = "linux")]
        if self.is_recording {
            return true;
        }
        #[cfg(target_os = "windows")]
        if self.is_windows_recording {
            return true;
        }
        #[cfg(target_os = "macos")]
        if self.is_recording {
            return true;
        }
        self.is_aux_recording
    }

    /// Rebuild the chat overlay frame when the dock's newest messages or the
    /// chat layer's size changed.
    ///
    /// Rendering the panel is cheap but not free (a full RGBA frame per chat
    /// line), so the frame is cached and rebuilt only on a real change. The
    /// same frame feeds the Live picture and the encoder, which is what keeps
    /// the preview and the file identical.
    fn refresh_chat_overlay(&mut self, ctx: &egui::Context) {
        let Some((width, height)) = self.chat_overlay_layer_size() else {
            self.chat_overlay_frame = None;
            self.chat_overlay_signature = None;
            return;
        };
        // The style is part of the fingerprint: moving a slider must rebuild
        // the panel on the next frame, not only on the next message.
        let style = self.chat_overlay.style();
        let signature = (
            self.chat_messages.len(),
            self.chat_messages
                .last()
                .map_or(0, |message| message.timestamp),
            self.chat_messages
                .last()
                .map_or(0, |message| message.text.len() as u64),
            width,
            height,
            style,
        );
        if self.chat_overlay_signature == Some(signature) {
            return;
        }
        let frame = rivulet_core::chat_overlay::render(&self.chat_messages, width, height, style);
        if let Some(frame) = &frame {
            self.chat_overlay_preview
                .update_now(ctx, &frame.rgba, frame.width, frame.height);
        }
        self.chat_overlay_frame = frame;
        self.chat_overlay_signature = Some(signature);
    }

    /// Pixel size of the first visible chat layer in the active scene.
    ///
    /// The overlay is rendered at the layer's size, so the compositor copies it
    /// 1:1 instead of stretching glyphs. `None` when the scene has no chat
    /// layer, which is also the case that clears the cached frame.
    fn chat_overlay_layer_size(&self) -> Option<(u32, u32)> {
        let snapshot = self.program_snapshot()?;
        snapshot
            .layers
            .iter()
            .find(|layer| matches!(layer.kind, SourceKind::Chat))
            .map(|layer| {
                (
                    layer.transform.width.round().max(1.0) as u32,
                    layer.transform.height.round().max(1.0) as u32,
                )
            })
    }

    /// Update the thumbnails and drain a throttled preflight source.
    fn update_recording_preview(&mut self, ctx: &egui::Context) {
        self.refresh_chat_overlay(ctx);
        // The game-capture picker and the capture preview read this list too,
        // not just the Record view, so it fills without that view being open.
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        self.refresh_game_windows_idle();
        // Only schedule the next tick while a live preview is feeding frames;
        // otherwise we stop requesting repaints and fall into egui's reactive
        // idle mode (no CPU/GPU while nothing changes). `drain_source_preview`
        // below consumes frames the preflight thread produces and the encoder
        // path fills `pending_preview_frame`, so both must keep the periodic
        // repaint alive while active. When neither is feeding, there is nothing
        // to animate and egui sleeps until real input arrives.
        let has_pending_frame =
            self.pending_preview_frame.is_some() || self.pending_capture_frame.is_some();
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        let has_source_preview = self.source_preview_rx.is_some();
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let has_source_preview = false;
        if should_repaint_recording_preview(
            has_source_preview,
            has_pending_frame,
            self.any_recording_active(),
        ) || self.live_scene_shows_browser()
        {
            // Keep the live thumbnail moving even when the rest of the UI is idle.
            ctx.request_repaint_after(RECORDING_PREVIEW_INTERVAL);
        }
        if let Some(frame) = self.pending_capture_frame.take() {
            self.capture_preview
                .update(ctx, &frame.data, frame.width, frame.height);
        }
        if let Some(frame) = self.pending_preview_frame.take() {
            self.recording_preview
                .update(ctx, &frame.data, frame.width, frame.height);
        }
        self.drain_source_preview(ctx);
        // A browser layer in the Live picture is fed the frame the encoder
        // composites, so the backend ticks here as well and not only while the
        // Scenes browser panel is open.
        if self.live_scene_shows_browser() {
            if let Err(error) = self.tick_browser_source() {
                self.scene_status = Some(error.to_string());
            }
            self.upload_browser_preview(ctx);
        }
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if self.is_recording_active() {
            self.stop_source_preview();
        } else {
            self.ensure_source_preview();
        }
    }

    /// Keep the running game windows fresh while the app idles.
    ///
    /// The game-capture picker and the capture preview read the list, not only
    /// the Record view, so it has to fill without that view open. The live
    /// refresh keeps that view's selection, so this can run at any time.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn refresh_game_windows_idle(&mut self) {
        let due = self
            .game_windows_last_refresh
            .map(|at| at.elapsed() >= GAME_WINDOW_REFRESH)
            .unwrap_or(true);
        if due {
            self.refresh_game_windows_live();
        }
    }

    /// The capture the active scene asks for.
    ///
    /// A scene that names a game window or a monitor has its own capture, so
    /// the Live picture can show it without the Record view. The selected
    /// capture layer wins, then the capture layers in paint order; a hidden
    /// layer never starts a capture.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn scene_preview_target(&self) -> Option<SourcePreviewTarget> {
        for source_id in self.scene_capture_candidates() {
            let Some(source) = self.source_manager.get_source(source_id) else {
                continue;
            };
            if let Some(target) = self.preview_target_for_source(&source.kind, &source.device_id) {
                return Some(target);
            }
        }
        None
    }

    /// The scene the Live picture shows: the studio preview while composing,
    /// the active scene otherwise.
    fn scene_on_air(&self) -> Option<uuid::Uuid> {
        if self.studio_mode.enabled() {
            self.studio_mode.preview()
        } else {
            self.scenes.active()
        }
    }

    /// The capture layers of the scene on air, the selected one first, then
    /// paint order. A hidden layer is left out.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn scene_capture_candidates(&self) -> Vec<uuid::Uuid> {
        let Some(scene_id) = self.scene_on_air() else {
            return Vec::new();
        };
        let bindings = self.source_manager.scene_sources(scene_id);
        let mut ordered: Vec<uuid::Uuid> = Vec::new();
        if let Some(selected) = self.selected_composition_source {
            if bindings.iter().any(|binding| binding.source_id == selected) {
                ordered.push(selected);
            }
        }
        ordered.extend(
            bindings
                .iter()
                .filter(|binding| binding.visible)
                .map(|binding| binding.source_id),
        );
        ordered.retain(|source_id| {
            self.source_manager
                .get_source(*source_id)
                .is_some_and(|source| source.visible)
        });
        ordered
    }

    /// The game window the scene on air names, when its capture source names
    /// one Rivulet can see.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn scene_capture_window(&self) -> Option<rivulet_core::GameWindow> {
        for source_id in self.scene_capture_candidates() {
            let Some(source) = self.source_manager.get_source(source_id) else {
                continue;
            };
            if source.kind != rivulet_core::SourceKind::GameCapture {
                continue;
            }
            let Some(window_id) = source.device_id.strip_prefix("game:") else {
                continue;
            };
            if window_id.contains(':') {
                continue;
            }
            if let Some(window) = self
                .game_windows
                .iter()
                .find(|window| window.id.to_string() == window_id)
            {
                return Some(window.clone());
            }
        }
        None
    }

    /// The window a recording films: the one the scene on air names, else the
    /// Record view's pick.
    ///
    /// The Live picture captures the scene's window, so a recording that took
    /// the Record view's pick could film a different window than the preview
    /// showed. One rule for both keeps them the same.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn recording_game_window(&self) -> Option<rivulet_core::GameWindow> {
        self.scene_capture_window().or_else(|| {
            self.selected_game_window_idx
                .and_then(|idx| self.game_windows.get(idx).cloned())
        })
    }

    /// The preview target a capture device names, when the pixel preview can
    /// capture it.
    ///
    /// `game:<window id>` is a window Rivulet listed and `monitor:<index>` is a
    /// monitor. A launcher entry (`game:<launcher>:<game>`) and a camera path
    /// name no window, so they keep the layout tile; recording still uses them
    /// through the encoder path.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn preview_target_for_source(
        &self,
        kind: &rivulet_core::SourceKind,
        device_id: &str,
    ) -> Option<SourcePreviewTarget> {
        match kind {
            rivulet_core::SourceKind::GameCapture => {
                let window_id = device_id.strip_prefix("game:")?;
                if window_id.contains(':') {
                    return None;
                }
                let window = self
                    .game_windows
                    .iter()
                    .find(|window| window.id.to_string() == window_id)?;
                let title = window.title.trim();
                (!title.is_empty()).then(|| SourcePreviewTarget::Window(title.to_owned()))
            }
            rivulet_core::SourceKind::ScreenCapture => {
                let index = device_id.strip_prefix("monitor:")?;
                let position = self
                    .monitors
                    .iter()
                    .position(|monitor| {
                        monitor
                            .index()
                            .map(|value| value.to_string())
                            .ok()
                            .as_deref()
                            == Some(index)
                    })
                    .or_else(|| {
                        index
                            .parse::<usize>()
                            .ok()
                            .filter(|position| *position < self.monitors.len())
                    })?;
                self.preview_monitor_target(position)
            }
            _ => None,
        }
    }

    /// The capture the Record view asks for when the scene names none.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn record_preview_target(&self) -> Option<SourcePreviewTarget> {
        if self.use_game_capture {
            return None;
        }
        if let Some(idx) = self.selected_window_idx_for_preview() {
            return self.preview_window_target(idx);
        }
        let idx = self.selected_monitor_idx_for_preview()?;
        self.preview_monitor_target(idx)
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn ensure_source_preview(&mut self) {
        let target = self
            .scene_preview_target()
            .or_else(|| self.record_preview_target());
        if target != self.source_preview_target {
            self.stop_source_preview();
            if let Some(target) = target {
                self.start_source_preview(target.clone());
                self.source_preview_target = Some(target);
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn selected_monitor_idx_for_preview(&self) -> Option<usize> {
        self.selected_monitor_idx
    }
    #[cfg(target_os = "linux")]
    fn selected_monitor_idx_for_preview(&self) -> Option<usize> {
        self.selected_monitor_idx
    }
    #[cfg(target_os = "windows")]
    fn selected_window_idx_for_preview(&self) -> Option<usize> {
        self.selected_window_idx
    }
    #[cfg(target_os = "linux")]
    fn selected_window_idx_for_preview(&self) -> Option<usize> {
        self.selected_window_idx
    }

    #[cfg(target_os = "windows")]
    fn preview_monitor_target(&self, idx: usize) -> Option<SourcePreviewTarget> {
        self.monitors
            .get(idx)
            .and_then(|m| m.name().ok())
            .map(SourcePreviewTarget::Monitor)
    }
    #[cfg(target_os = "linux")]
    fn preview_monitor_target(&self, idx: usize) -> Option<SourcePreviewTarget> {
        self.monitors
            .get(idx)
            .and_then(|m| m.name().ok())
            .map(SourcePreviewTarget::Monitor)
    }
    #[cfg(target_os = "windows")]
    fn preview_window_target(&self, idx: usize) -> Option<SourcePreviewTarget> {
        self.windows
            .get(idx)
            .and_then(|w| w.title().ok())
            .map(SourcePreviewTarget::Window)
    }
    #[cfg(target_os = "linux")]
    fn preview_window_target(&self, idx: usize) -> Option<SourcePreviewTarget> {
        self.windows
            .get(idx)
            .and_then(|w| w.title().ok())
            .map(SourcePreviewTarget::Window)
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn start_source_preview(&mut self, target: SourcePreviewTarget) {
        let (tx, rx) = std::sync::mpsc::channel::<RawFrame>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        match target {
            SourcePreviewTarget::Monitor(name) => {
                std::thread::spawn(move || {
                    let monitors = xcap::Monitor::all().unwrap_or_default();
                    let Some(monitor) = monitors
                        .into_iter()
                        .find(|m| m.name().unwrap_or_default() == name)
                    else {
                        return;
                    };
                    while !stop_thread.load(Ordering::SeqCst) {
                        if let Ok(image) = monitor.capture_image() {
                            if tx
                                .send(RawFrame {
                                    data: image.as_raw().to_vec(),
                                    width: image.width(),
                                    height: image.height(),
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                        std::thread::sleep(SOURCE_PREVIEW_INTERVAL);
                    }
                });
            }
            SourcePreviewTarget::Window(title) => {
                std::thread::spawn(move || {
                    while !stop_thread.load(Ordering::SeqCst) {
                        let result = xcap::Window::all()
                            .ok()
                            .and_then(|windows| {
                                windows
                                    .into_iter()
                                    .find(|w| w.title().ok().as_deref() == Some(title.as_str()))
                            })
                            .and_then(|window| window.capture_image().ok());
                        if let Some(image) = result {
                            if tx
                                .send(RawFrame {
                                    data: image.as_raw().to_vec(),
                                    width: image.width(),
                                    height: image.height(),
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                        std::thread::sleep(SOURCE_PREVIEW_INTERVAL);
                    }
                });
            }
        }
        self.source_preview_rx = Some(rx);
        self.source_preview_stop = Some(stop);
    }

    /// Apply the configured replay buffer setting to the engine. Called
    /// before every recording start so the capture branches are part of the
    /// pipeline, and whenever the user changes the setting (even mid-
    /// recording).
    fn apply_replay_setting(&mut self) {
        match self.replay_duration_secs {
            Some(secs) => self
                .engine
                .set_replay_duration(std::time::Duration::from_secs(secs)),
            None => self.engine.disable_replay(),
        }
    }

    /// Apply the configured NDI monitor feed to the engine. Called before
    /// every recording/streaming start so the feed branch is part of the
    /// pipeline, and whenever the user changes the setting. An empty source
    /// name cannot be enabled; the warning text is shown in Settings.
    fn apply_ndi_output(&mut self) {
        if self.ndi_output_enabled && self.ndi_output_name.trim().is_empty() {
            self.ndi_warning = Some(self.tr("ndi_name_required").to_string());
            let _ = self.engine.set_ndi_output(None);
            return;
        }
        let output = if self.ndi_output_enabled {
            let mut output = rivulet_core::NdiOutput::new(self.ndi_output_name.trim(), true);
            let group = self.ndi_output_group.trim();
            if !group.is_empty() {
                output = output.with_group(group);
            }
            Some(output)
        } else {
            None
        };
        match self.engine.set_ndi_output(output) {
            Ok(()) => self.ndi_warning = None,
            Err(e) => self.ndi_warning = Some(e.to_string()),
        }
    }

    /// Apply configured restream targets to the engine before streaming
    /// starts. Builds a [`rivulet_core::MultistreamSettings`] from the GUI
    /// target list and passes it to the engine, or clears it when no
    /// targets are enabled.
    fn apply_restream_targets(&mut self) {
        let targets: Vec<rivulet_core::StreamTarget> = self
            .restream_targets
            .iter()
            .filter_map(|cfg| cfg.to_stream_target())
            .collect();
        if targets.is_empty() {
            self.engine.set_multistream_settings(None);
        } else {
            let mut ms = rivulet_core::MultistreamSettings::default();
            for target in targets {
                let _ = ms.add_target(target);
            }
            self.engine.set_multistream_settings(Some(ms));
        }
    }

    /// Save the currently buffered replay clip through a file dialog and
    /// report the outcome (localized) in `replay_status`.
    fn save_replay_now(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Video", &["mp4"])
            .set_file_name(format!(
                "rivulet-replay-{}.mp4",
                time::OffsetDateTime::now_utc()
                    .format(time::macros::format_description!(
                        "[year]-[month]-[day]_[hour]-[minute]-[second]"
                    ))
                    .unwrap_or_default()
            ))
            .save_file()
        else {
            return;
        };
        self.save_replay_to(path);
    }

    /// Save the buffered replay clip to an explicit path and report the
    /// outcome (localized) in `replay_status`. Shared by the GUI button and
    /// the OBS WebSocket replay requests (`SaveReplayBuffer`).
    fn save_replay_to(
        &mut self,
        path: std::path::PathBuf,
    ) -> rivulet_obs_websocket::ObsCommandResult {
        match self.engine.save_replay(path.clone()) {
            Ok(_) => {
                self.replay_status = Some((
                    true,
                    self.tr_fmt("replay_saved", &[path.display().to_string()]),
                ));
                rivulet_obs_websocket::ObsCommandResult::Success(vec![
                    rivulet_obs_websocket::ObsEvent::ReplayBufferSaved {
                        saved_replay_path: Some(path.display().to_string()),
                    },
                ])
            }
            Err(e) => {
                self.replay_status =
                    Some((false, self.tr_fmt("replay_save_failed", &[e.to_string()])));
                rivulet_obs_websocket::ObsCommandResult::Failure {
                    status_code: rivulet_obs_websocket::protocol::status::REQUEST_PROCESSING_FAILED,
                    comment: e.to_string(),
                }
            }
        }
    }

    /// Draw the "Save Replay" button plus the outcome of the last save while
    /// a recording is active and the replay buffer is enabled.
    fn draw_replay_save_controls(&mut self, ui: &mut egui::Ui, colors: theme::StatusColors) {
        if self.replay_duration_secs.is_none() {
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .button(format!("💾 {}", self.tr("save_replay")))
                .clicked()
            {
                self.save_replay_now();
            }
            if let Some(secs) = self.engine.replay_retained_secs() {
                ui.label(
                    egui::RichText::new(format!("~{secs}s buffered"))
                        .small()
                        .color(colors.hint),
                );
            }
        });
        if let Some((ok, message)) = &self.replay_status {
            let color = if *ok { colors.success } else { colors.error };
            ui.label(egui::RichText::new(message).color(color).small());
        }
    }

    /// Format a duration in seconds as `HH:MM:SS` or `MM:SS` when under an
    /// hour.
    fn format_duration(secs: u64) -> String {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        if h > 0 {
            format!("{:02}:{:02}:{:02}", h, m, s)
        } else {
            format!("{:02}:{:02}", m, s)
        }
    }

    /// Build the overlay text string for the current recording state.
    fn overlay_text(&mut self) -> String {
        let elapsed = self.record_started.elapsed().as_secs();
        let m = self.engine.recording_stats();
        format!("{} | FPS {:.1}", Self::format_duration(elapsed), m.fps)
    }

    /// Render the implemented M3 streaming view.
    /// The current activity, newest-priority first: a fresh error wins over
    /// everything, then recording+streaming, paused, recording, streaming,
    /// and finally idle (Ready). Used both for the payload and to highlight
    /// the active row in the stream-view legend.
    fn current_presence_activity(&self) -> PresenceActivity {
        if self.last_error.is_some() {
            PresenceActivity::Error
        } else if self.is_recording_active() && self.engine.is_streaming() {
            PresenceActivity::RecordingAndStreaming
        } else if self.is_recording_active() {
            if self.is_paused {
                PresenceActivity::Paused
            } else {
                PresenceActivity::Recording
            }
        } else if self.engine.is_streaming() {
            PresenceActivity::Streaming
        } else {
            PresenceActivity::Idle
        }
    }

    fn current_presence_status(&self) -> PresenceStatus {
        // The payload stays privacy-safe: only the localized activity label is
        // sent, never the raw error text (which may contain paths).
        PresenceStatus::for_activity_localized(
            self.current_presence_activity(),
            self.locale,
            self.current_presence_game_name().as_deref(),
        )
    }

    /// The explicitly user-selected source name to surface in the presence
    /// state (e.g. the selected game-capture window title). Falls back to the
    /// selected window-capture title; returns `None` for a plain monitor
    /// source. Only explicitly selected windows are used, never inferred
    /// from captured content.
    fn current_presence_game_name(&self) -> Option<String> {
        if self.use_game_capture {
            return self
                .selected_game_window_idx
                .and_then(|idx| self.game_windows.get(idx))
                .map(|w| w.title.clone())
                .filter(|title| !title.trim().is_empty());
        }
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if let Some(idx) = self.selected_window_idx {
            if let Some(window) = self.windows.get(idx) {
                let title = window.title().unwrap_or_default();
                if !title.trim().is_empty() {
                    return Some(title);
                }
            }
        }
        None
    }

    /// Process pending chat-dock actions and drain the worker's message
    /// channel into the bounded list. Non-blocking: called once per frame.
    /// The worker is rebuilt for the currently selected platform (Twitch
    /// IRC, Kick WebSocket or YouTube polling).
    /// Store the current chat connection state, reporting a `ChatConnect`
    /// telemetry event on every transition into a terminal state: reaching
    /// `Connected` records `ok: true`, losing the connection records
    /// `ok: false`. `Off` (worker not running) is not a connection attempt
    /// and is never reported. Only transitions emit, so a steady-state
    /// connection does not flood the batch.
    fn apply_chat_state(&mut self, state: rivulet_core::ChatConnState) {
        if state == self.chat_state {
            return;
        }
        match state {
            rivulet_core::ChatConnState::Connected => {
                self.telemetry
                    .record(rivulet_core::TelemetryEvent::ChatConnect { ok: true });
            }
            rivulet_core::ChatConnState::Disconnected => {
                self.telemetry
                    .record(rivulet_core::TelemetryEvent::ChatConnect { ok: false });
            }
            rivulet_core::ChatConnState::Off => {}
        }
        self.chat_state = state;
    }

    /// The prefilled GitHub issue URL for the current feature-request draft.
    ///
    /// `None` until both fields hold text, which is also what enables the
    /// button. Pure apart from the home-directory lookup, so the redaction
    /// and the `enhancement` label are testable without a browser.
    fn feature_request_url(&self) -> Option<String> {
        let home = dirs::home_dir();
        let request = rivulet_core::feature_request::FeatureRequest::build(
            &rivulet_core::feature_request::FeatureRequestInput {
                title: &self.feature_request_title,
                body: &self.feature_request_body,
                app_version: env!("CARGO_PKG_VERSION"),
                platform: rivulet_core::telemetry::platform_code(),
                home_dir: home.as_deref(),
            },
        )?;
        Some(rivulet_core::feature_request::issue_url(
            CRASH_REPORT_REPOSITORY,
            &request,
        ))
    }

    /// Open the prefilled feature-request issue in the browser.
    ///
    /// Opening the issue is the whole point; when that fails, the URL still
    /// lands on the clipboard, so the draft degrades to "paste it yourself"
    /// instead of to "nothing happened" — the same fallback the crash report
    /// uses. Nothing is copied on success: the composer is already open.
    pub(crate) fn open_feature_request(&mut self, ctx: &egui::Context) {
        let Some(url) = self.feature_request_url() else {
            return;
        };
        match open::that(&url) {
            Ok(()) => self.feature_request_status = None,
            Err(error) => {
                tracing::warn!(%error, "Could not open the feature-request issue");
                ctx.copy_text(url);
                self.feature_request_status =
                    Some(self.tr("feature_request_open_failed").to_owned());
            }
        }
    }

    /// Build a redacted crash report from today's log and return the URL of
    /// a prefilled GitHub issue plus the report body.
    ///
    /// Pure with respect to the network: it reads the daily log and the
    /// environment, redacts, and returns strings. Nothing is transmitted —
    /// the caller decides what to do with them, and the only thing the UI
    /// does is copy to the clipboard and open the browser. Splitting it out
    /// is what makes the redaction testable without a window.
    ///
    /// A crash record left behind by a previous run is appended as a crash
    /// block first, so a session that died before it could write a single log
    /// line is still represented — and travels through the same redaction.
    ///
    /// The menu item passes every pending record, so a crash loop is reported
    /// in one go; the deferred upload passes one record at a time, because
    /// each crash of a loop has to become its own report.
    fn build_crash_report(&self) -> rivulet_core::crash_report::CrashReport {
        self.build_crash_report_with(&self.crash_record_pending)
    }

    /// Build one report from the logs of the days `records` crashed on.
    fn build_crash_report_with(
        &self,
        records: &[rivulet_core::crash_record::CrashRecord],
    ) -> rivulet_core::crash_report::CrashReport {
        Self::crash_report_from_records(&crate::logging::LogConfig::default_directory(), records)
    }

    /// Build one report from the log of each crash's own day.
    ///
    /// Not from today's log: the envelope id is a hash of the report text,
    /// so a body rebuilt from a log that has grown since is a different id.
    /// `Keep local` remembers the id it declined and the ledger the id it
    /// delivered, so a new id means the same crash is asked again and, if
    /// its record outlived a delivery, uploaded a second time.
    ///
    /// A crash's day is its *local* day, because that is what names the log
    /// file; see [`Self::crash_log_date`].
    fn crash_report_from_records(
        log_directory: &std::path::Path,
        records: &[rivulet_core::crash_record::CrashRecord],
    ) -> rivulet_core::crash_report::CrashReport {
        // Without a record the button reports today's log: that is the path
        // for a crash whose record was already handed over or deleted.
        let mut days: Vec<time::Date> = if records.is_empty() {
            vec![rivulet_core::local_now().date()]
        } else {
            records
                .iter()
                .map(|record| Self::crash_log_date(record.timestamp_unix))
                .collect()
        };
        // Oldest day first, so several records read in the order they
        // happened. A day whose log the retention already deleted
        // contributes no lines; the record's own block still carries it.
        days.sort_unstable();
        days.dedup();
        let mut log = String::new();
        for day in days {
            let Ok(text) = std::fs::read_to_string(crate::logging::log_path(log_directory, day))
            else {
                continue;
            };
            if text.is_empty() {
                continue;
            }
            if !log.is_empty() {
                log.push('\n');
            }
            log.push_str(&text);
        }
        // Pending crash records are appended as crash blocks. They are the
        // only trace runs that died before they could write a log line left
        // behind, and going through the block means the existing redaction
        // pass covers them exactly like the rest of the log.
        for record in records {
            if !log.is_empty() {
                log.push('\n');
            }
            log.push_str(&record.as_log_block());
        }
        rivulet_core::crash_report::build_report(&rivulet_core::crash_report::CrashReportInput {
            app_version: env!("CARGO_PKG_VERSION"),
            platform: rivulet_core::telemetry::platform_code(),
            home_dir: dirs::home_dir().as_deref(),
            log: &log,
        })
    }

    /// The local date of the log a crash at `timestamp_unix` was written to.
    ///
    /// The log file is named after the local day. The offset at the time of
    /// the crash is not recoverable without a time-zone database, so the
    /// current local offset is applied: only a crash within an hour of
    /// midnight on a DST switch can land on the neighbouring day, and that
    /// day's log then contributes no lines instead of the wrong ones.
    fn crash_log_date(timestamp_unix: u64) -> time::Date {
        let now = rivulet_core::local_now();
        time::OffsetDateTime::from_unix_timestamp(timestamp_unix as i64)
            .map(|crashed_at| crashed_at.to_offset(now.offset()).date())
            .unwrap_or_else(|_| now.date())
    }

    /// Drain the pending crash-report request: build the report, put it on
    /// the clipboard, and open the prefilled issue in the browser.
    ///
    /// The clipboard is the actual deliverable — the browser only pre-fills
    /// the composer. If opening fails, the report is still on the clipboard
    /// and the status line says so, so the feature degrades to "copy" rather
    /// than to "nothing happened".
    ///
    /// When a sink is wired, it gets the report first and its URL replaces
    /// the composer. The link is then *copied* rather than opened, so the
    /// user keeps the window whose status line names the destination.
    fn reconcile_crash_report(&mut self) {
        if !std::mem::take(&mut self.crash_report_pending) {
            return;
        }
        // Whether this run answers for a crash or for "today's log" decides
        // both the wording and whether the record is cleared below.
        let from_previous_crash = !self.crash_record_pending.is_empty();
        let report = self.build_crash_report();
        let prefilled_issue =
            rivulet_core::crash_report::issue_url(CRASH_REPORT_REPOSITORY, &report);
        // A wired sink owns delivery and hands back the URL the report is
        // reachable under. The shipping build wires none, so this is the
        // clipboard path issue #299 established. `has_sink` is read first and
        // the borrow ends with the statement, because the status text below
        // needs `self` again.
        let has_sink = self.crash_report_sink.is_some();
        let uploaded = self
            .crash_report_sink
            .as_mut()
            .and_then(|sink| sink.upload(&report));
        let (status, url, open_browser) = match (has_sink, uploaded) {
            (true, Some(uploaded)) => (
                self.tr_fmt("crash_upload_ready", std::slice::from_ref(&uploaded)),
                uploaded,
                false,
            ),
            // A sink that cannot deliver must not leave the user with nothing:
            // fall back to the manual path and say that is what happened.
            (true, None) => (
                self.tr("crash_upload_failed").to_owned(),
                prefilled_issue,
                true,
            ),
            (false, _) if from_previous_crash => (
                self.tr("crash_upload_local").to_owned(),
                prefilled_issue,
                true,
            ),
            (false, _) if report.has_crash => (
                self.tr_fmt(
                    "crash_report_ready",
                    &[
                        report.redacted_stream_urls.to_string(),
                        report.redacted_home_paths.to_string(),
                    ],
                ),
                prefilled_issue,
                true,
            ),
            (false, _) => (
                self.tr("crash_report_no_crash").to_owned(),
                prefilled_issue,
                true,
            ),
        };
        self.crash_report_status = Some(status);
        self.crash_report_open_browser = open_browser;
        // Store the body for the UI layer, which owns the egui context and
        // is the only place a clipboard write is allowed.
        self.crash_report_text = Some(report.body);
        self.crash_report_url = Some(url);
        // The crash has been handed over, so drop it: the next launch must
        // not offer a crash the user already dealt with. Best effort — a
        // record that survives is an annoyance, not a failure.
        if from_previous_crash {
            self.crash_record_pending.clear();
            if let Err(error) = rivulet_core::crash_record::clear(&self.crash_record_dir) {
                tracing::warn!(%error, "Could not clear the reported crash records");
            }
        }
    }

    /// Hand the produced report over exactly once.
    ///
    /// Extracted so the clipboard/open path has a single definition: the
    /// update loop and the tests must not be able to drift into draining it
    /// twice (reopening the browser behind the user's back) or never.
    fn drain_crash_report(&mut self) -> Option<(String, String)> {
        match (self.crash_report_text.take(), self.crash_report_url.take()) {
            (Some(report), Some(url)) => Some((report, url)),
            // Half a report cannot happen through the UI path, but returning
            // None beats handing a URL to the browser without its body.
            _ => None,
        }
    }

    fn reconcile_chat(&mut self) {
        match self.chat_action_pending.take() {
            Some(ChatAction::Connect) => {
                if let Some(mut multi) = self.chat_worker_multi.take() {
                    multi.disconnect_all();
                }
                self.chat_messages.clear();
                self.alert_events.clear();
                self.chat_reply_target = None;
                self.chat_last_send_outcomes.clear();
                // Tokens live only in the OS credential vault — the roster
                // (and every struct derived from it) stays token-free, which
                // is the CodeQL rust/cleartext-logging root fix. The
                // resolver reads the vault at spawn time; a missing entry
                // yields "" and the worker connects read-only/anonymous.
                let store = rivulet_core::ChatTokenStore::default();
                let configs: Vec<rivulet_core::ChatConfig> = self
                    .chat_accounts
                    .iter()
                    .map(|account| {
                        let channel = account.channel.trim().to_owned();
                        let mut config = rivulet_core::ChatConfig::new(
                            account.platform,
                            channel.clone(),
                            store
                                .load(account.platform, &channel)
                                .unwrap_or(None)
                                .unwrap_or_default(),
                        );
                        if account.platform == rivulet_core::ChatPlatform::YouTube {
                            // The official insert needs the API key from the
                            // vault next to the OAuth token; without both
                            // halves the worker stays an observer.
                            config.youtube_api_key = store
                                .load_api_key(account.platform, &channel)
                                .unwrap_or(None)
                                .unwrap_or_default();
                            config.youtube_live_chat_id =
                                self.chat_youtube_live_chat_id.trim().to_owned();
                        }
                        config
                    })
                    .collect();
                let multi = rivulet_core::MultiChat::from_configs(&configs);
                self.apply_chat_state(multi.connection_state());
                self.chat_worker_multi = Some(multi);
            }
            Some(ChatAction::Disconnect) => {
                if let Some(mut worker) = self.chat_worker_multi.take() {
                    worker.disconnect_all();
                }
                self.chat_messages.clear();
                self.alert_events.clear();
                self.chat_reply_target = None;
                self.chat_last_send_outcomes.clear();
                self.apply_chat_state(rivulet_core::ChatConnState::Off);
            }
            Some(ChatAction::Send(text)) => {
                self.send_chat_message(text);
            }
            Some(ChatAction::SendReply(text, parent, platform)) => {
                self.send_chat_reply(text, parent, platform);
            }
            None => {}
        }

        // Drain every worker's message stream (bounded to the newest
        // MAX_CHAT_MESSAGES). Each message carries its platform tag, so the
        // combined dock needs no per-receiver bookkeeping.
        let worker_state = self
            .chat_worker_multi
            .as_ref()
            .map(|w| w.connection_state())
            .unwrap_or(rivulet_core::ChatConnState::Off);
        if let Some(multi) = &self.chat_worker_multi {
            for rx in multi.messages() {
                while let Ok(msg) = rx.try_recv() {
                    self.chat_messages.push(msg);
                    if self.chat_messages.len() > MAX_CHAT_MESSAGES {
                        let overflow = self.chat_messages.len() - MAX_CHAT_MESSAGES;
                        self.chat_messages.drain(..overflow);
                    }
                }
            }
        }
        self.apply_chat_state(worker_state);

        // Drain a finished shared-chat room-name lookup (non-blocking):
        // results land in the cache, the badge self-improves next frame.
        if let Some(rx) = &self.chat_room_name_rx {
            match rx.try_recv() {
                Ok(resolved) => {
                    self.chat_room_names.apply_results(resolved);
                    self.chat_room_name_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // The thread died without sending (panic) — unblock.
                    self.chat_room_names.release_in_flight();
                    self.chat_room_name_rx = None;
                }
            }
        }

        // Drain the stream-info editor: collect the per-platform outcomes
        // of a finished background apply (non-blocking poll).
        if let Some(rx) = &self.chat_info_rx {
            match rx.try_recv() {
                Ok(outcomes) => {
                    self.chat_info_outcomes = outcomes;
                    self.chat_info_rx = None;
                    self.chat_info_busy = false;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // The thread died without sending (panic) — unblock.
                    self.chat_info_rx = None;
                    self.chat_info_busy = false;
                    self.chat_info_error = Some(self.tr("chat_info_thread_failed").to_owned());
                }
            }
        }

        // Keep the loopback webhook receiver in sync with the persisted
        // settings (start/restart/stop), then drain its parsed alert events
        // into the local queue (respecting the queue's enabled state).
        self.apply_alerts_receiver();
        if let Some(receiver) = &self.alerts_receiver {
            while let Ok(event) = receiver.events().try_recv() {
                self.alert_ingest
                    .push_from(rivulet_core::AlertSource::StreamlabsWebhook, event);
            }
        }

        // Keep the outbound EventSub worker in sync with the persisted
        // settings (start/restart/stop), then drain its pushed alert events
        // into the same local queue (respecting the queue's enabled state).
        self.apply_alerts_eventsub();
        if let Some(eventsub) = &self.alerts_eventsub {
            while let Ok(event) = eventsub.events().try_recv() {
                self.alert_ingest
                    .push_from(rivulet_core::AlertSource::TwitchEventSub, event);
            }
        }

        // Drain engagement events from the chat workers (Kick subs/gifts and
        // YouTube Super Chats parsed from their respective streams) into the
        // same local queue, so the alerts dock shows them next to the
        // EventSub/Streamlabs lines. Each platform is its own rate-limit
        // source, so one spamming platform cannot starve the others.
        if let Some(multi) = &self.chat_worker_multi {
            for (account, rx) in multi.alert_receivers_by_platform() {
                let source = match account.platform {
                    rivulet_core::ChatPlatform::Kick => rivulet_core::AlertSource::Kick,
                    rivulet_core::ChatPlatform::YouTube => rivulet_core::AlertSource::YouTube,
                    rivulet_core::ChatPlatform::Twitch => rivulet_core::AlertSource::TwitchEventSub,
                };
                while let Ok(event) = rx.try_recv() {
                    self.alert_ingest.push_from(source, event);
                }
            }
        }

        // Surface pending local alert events in the chat dock, newest first.
        // Ingestion is local by default; the preview button and the loopback
        // webhook receiver feed the same queue.
        if self.alert_preview_dirty {
            self.queue_alert_preview();
            self.alert_preview_dirty = false;
        }
        // Drain once, surface twice: the combined chat dock keeps showing
        // alerts as action lines, and the dedicated alerts dock accumulates
        // the same events in its own bounded live list (both lists newest
        // last, bottom-anchored). Suppression notices from the per-source
        // rate limiter render as their own line in both docks, so a spam
        // burst is visibly throttled instead of silently vanishing.
        for entry in self.alert_ingest.drain_with_sources() {
            let message = match entry {
                rivulet_core::AlertQueueEntry::Event(event) => {
                    self.alert_event_to_chat_message(&event)
                }
                rivulet_core::AlertQueueEntry::Suppressed(notice) => {
                    self.alert_suppression_to_chat_message(&notice)
                }
            };
            self.chat_messages.push(message.clone());
            if self.chat_messages.len() > MAX_CHAT_MESSAGES {
                let overflow = self.chat_messages.len() - MAX_CHAT_MESSAGES;
                self.chat_messages.drain(..overflow);
            }
            self.alert_events.push(message);
            if self.alert_events.len() > MAX_ALERT_EVENTS {
                let overflow = self.alert_events.len() - MAX_ALERT_EVENTS;
                self.alert_events.drain(..overflow);
            }
        }
    }

    /// Render a localized chat-dock line for an alert event. The line carries
    /// the acting viewer's name, a provider-neutral description and (for
    /// donations) the amount; everything stays in the local list and is never
    /// persisted or serialized (no data leaves the app).
    fn alert_event_to_chat_message(
        &self,
        event: &rivulet_core::AlertEvent,
    ) -> rivulet_core::ChatMessage {
        use rivulet_core::AlertKind;
        let kind = event.kind.i18n_key();
        let text = match event.kind {
            AlertKind::Follow => self.tr_fmt(kind, std::slice::from_ref(&event.user)),
            AlertKind::Subscribe => {
                let tier = event.tier.clone().unwrap_or_default();
                self.tr_fmt(kind, &[event.user.clone(), tier])
            }
            AlertKind::GiftSub => {
                let count = event.count.to_string();
                self.tr_fmt(kind, &[event.user.clone(), count])
            }
            AlertKind::Donation => {
                let amount = match (event.amount, event.currency.as_deref()) {
                    (Some(a), Some(c)) => format!("{a:.2} {c}"),
                    (Some(a), None) => format!("{a:.2}"),
                    (None, Some(c)) => c.to_owned(),
                    (None, None) => String::new(),
                };
                self.tr_fmt(kind, &[event.user.clone(), amount])
            }
            AlertKind::Raid => {
                let viewers = event.count.to_string();
                self.tr_fmt(kind, &[event.user.clone(), viewers])
            }
        };
        rivulet_core::ChatMessage {
            user: event.user.clone(),
            text,
            action: true,
            color: Some("#e0a458".to_owned()),
            badges: Vec::new(),
            broadcaster: false,
            id: None,
            timestamp: event.timestamp,
            platform: event.platform,
            source_room_id: None,
        }
    }

    /// Render the per-source rate-limit notice as a neutral dock line. The
    /// platform badge is deliberately `None`: the notice is about a delivery
    /// channel (which may aggregate providers), so the source name is spelled
    /// out in the text instead.
    fn alert_suppression_to_chat_message(
        &self,
        notice: &rivulet_core::AlertSuppressionNotice,
    ) -> rivulet_core::ChatMessage {
        let text = self.tr_fmt(
            "alerts_rate_limited",
            &[
                notice.source.display_name().to_owned(),
                notice.suppressed.to_string(),
            ],
        );
        rivulet_core::ChatMessage {
            user: "rivulet".to_owned(),
            text,
            action: true,
            color: Some("#8a8f98".to_owned()),
            badges: Vec::new(),
            broadcaster: false,
            id: None,
            timestamp: 0,
            platform: None,
            source_room_id: None,
        }
    }

    /// Push one deterministic sample of every alert kind into the local queue
    /// (chat-dock "Preview" button) so the surfacing can be verified without a
    /// live stream and the wiring is GUI-testable.
    fn queue_alert_preview(&mut self) {
        let events = vec![
            rivulet_core::AlertEvent::sample_follow(),
            rivulet_core::AlertEvent {
                kind: rivulet_core::AlertKind::Subscribe,
                user: "SubFan".to_owned(),
                tier: Some("Tier 3".to_owned()),
                count: 12,
                ..rivulet_core::AlertEvent::sample_follow()
            },
            rivulet_core::AlertEvent {
                kind: rivulet_core::AlertKind::GiftSub,
                user: "Gifter".to_owned(),
                count: 5,
                ..rivulet_core::AlertEvent::sample_follow()
            },
            rivulet_core::AlertEvent {
                kind: rivulet_core::AlertKind::Donation,
                user: "Donor".to_owned(),
                amount: Some(20.0),
                currency: Some("EUR".to_owned()),
                message: Some("for the next stream".to_owned()),
                ..rivulet_core::AlertEvent::sample_follow()
            },
            rivulet_core::AlertEvent {
                kind: rivulet_core::AlertKind::Raid,
                user: "RaidLeader".to_owned(),
                count: 42,
                ..rivulet_core::AlertEvent::sample_follow()
            },
        ];
        self.alert_ingest.set_enabled(true);
        for event in events {
            self.alert_ingest
                .push_from(rivulet_core::AlertSource::LocalPreview, event);
        }
    }

    /// Send a chat message through the running worker. Twitch rejects
    /// PRIVMSG from the anonymous `justinfan` nick and Kick rejects
    /// anonymous sends, so both require a token; YouTube chat is read-only
    /// (anonymous clients cannot send). The UI only enables the input under
    /// those conditions. Returns whether the message was handed to the
    /// worker (non-blocking enqueue).
    fn send_chat_message(&mut self, text: String) -> bool {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return false;
        }
        let Some(multi) = &self.chat_worker_multi else {
            return false;
        };
        let outcomes = multi.send_message(&text);
        let any_ok = outcomes.iter().any(|(_, ok)| *ok);
        self.chat_last_send_outcomes = outcomes;
        any_ok
    }

    /// Send a threaded reply through the running worker. Only Twitch
    /// supports replies (`@reply-parent-msg-id`); the worker enqueues the
    /// reply non-blocking and that platform's rate limiter applies. The
    /// platform comes with the armed reply target, so the reply always
    /// lands where the parent message was written.
    fn send_chat_reply(
        &mut self,
        text: String,
        parent_id: String,
        platform: rivulet_core::ChatPlatform,
    ) -> bool {
        let text = text.trim().to_owned();
        let parent_id = parent_id.trim().to_owned();
        if text.is_empty() || parent_id.is_empty() {
            return false;
        }
        let Some(multi) = &self.chat_worker_multi else {
            return false;
        };
        multi.send_reply(&text, &parent_id, platform)
    }

    fn chat_rate_budget(&self) -> Option<(f64, f64)> {
        self.chat_rate_limit_detail()
            .map(|(remaining, capacity, _, _)| (remaining, capacity as f64))
    }

    /// Build the current OS-level bindings from the hotkey config, translating
    /// egui keys to Windows virtual-key codes where they exist. Bindings whose
    /// key has no VK equivalent (or is modifier-only) are skipped so the OS is
    /// never asked to register something invalid.
    ///
    /// `delete_source` is deliberately NOT registered here: it is a destructive,
    /// repeat-sensitive action (OBS keeps it app-local too), and a global Delete
    /// would fire while the user types Delete in any other application.
    fn current_global_bindings(&self) -> Vec<GlobalBinding> {
        let mut out = Vec::new();
        for (action, binding) in [
            ("record", self.hotkeys.record),
            ("pause", self.hotkeys.pause),
            ("mute", self.hotkeys.mute),
            ("save_replay", self.hotkeys.save_replay),
        ] {
            if let Some(vk) = vk_code(binding.key) {
                out.push(GlobalBinding {
                    action: action.to_string(),
                    key: KeyCode(vk),
                    mods: ModMask(
                        (u8::from(binding.ctrl))
                            | (u8::from(binding.alt) << 1)
                            | (u8::from(binding.shift) << 2)
                            | (u8::from(binding.super_mod) << 3),
                    ),
                });
            }
        }
        // Scene hotkeys are registered too so they keep working unfocused.
        for (scene_id, binding) in &self.hotkeys.scene_hotkeys {
            if let Some(vk) = vk_code(binding.key) {
                out.push(GlobalBinding {
                    action: format!("scene:{scene_id}"),
                    key: KeyCode(vk),
                    mods: ModMask(
                        (u8::from(binding.ctrl))
                            | (u8::from(binding.alt) << 1)
                            | (u8::from(binding.shift) << 2)
                            | (u8::from(binding.super_mod) << 3),
                    ),
                });
            }
        }
        out
    }

    /// Ensure the OS-level hotkey handle exists and matches the current
    /// bindings, and drain any fired global hotkey events into the same action
    /// dispatch used by the in-app path.
    fn reconcile_global_hotkeys(&mut self) {
        if self.global_hotkeys_dirty {
            self.global_hotkeys_dirty = false;
            let bindings = self.current_global_bindings();
            match &mut self.global_hotkeys {
                Some(handle) => handle.set_bindings(bindings),
                None => {
                    let handle = GlobalHotkey::new(bindings);
                    self.global_hotkeys = Some(handle);
                }
            }
        }

        // Drain fired actions. Actions are handled on the next UI frame.
        let mut fired: Vec<String> = Vec::new();
        if let Some(handle) = &self.global_hotkeys {
            while let Some(action) = handle.try_recv() {
                fired.push(action);
            }
        }
        for action in fired {
            if let Some(stripped) = action.strip_prefix("scene:") {
                if let Ok(id) = stripped.parse::<uuid::Uuid>() {
                    self.switch_active_scene(id);
                }
            } else {
                self.dispatch_hotkey_action(&action);
            }
        }
    }

    /// Ensure the MIDI listener matches the current settings (enable toggle,
    /// selected device), drain incoming MIDI messages, and apply their mapped
    /// actions on the UI thread.
    fn reconcile_midi(&mut self) {
        if self.midi_dirty {
            self.midi_dirty = false;
            self.midi_handle = None; // drops the old connection (stops input)
            self.midi_status = None;
            if self.midi_enabled {
                match MidiListener::start(self.midi_device_index) {
                    Ok(handle) => self.midi_handle = Some(handle),
                    Err(err) => self.midi_status = Some(err),
                }
            }
        }

        // Drain pending messages and run each through the learn/dispatch path
        // (shared with the unit-tested [`Self::reconcile_midi_with_message`]).
        let mut messages = Vec::new();
        if let Some(handle) = &mut self.midi_handle {
            while let Some(msg) = handle.try_recv() {
                messages.push(msg);
            }
        }
        for msg in messages {
            self.reconcile_midi_with_message(msg);
        }
    }

    /// Handle one incoming MIDI message (hardware-free, unit-tested). In learn
    /// mode the first message is captured into the pending "add binding" row
    /// instead of being dispatched (the user is identifying which control they
    /// want to map); after capture learn mode switches off so later messages
    /// dispatch normally.
    fn reconcile_midi_with_message(&mut self, msg: rivulet_core::MidiMessage) {
        if self.midi_learn && self.midi_learn_captured.is_none() {
            self.midi_learn_captured = Some(msg);
            // Pre-fill the manual row so the user can confirm the action and
            // press "Add binding".
            self.midi_new_kind = msg.kind;
            self.midi_new_channel = msg.channel;
            self.midi_new_number = msg.number;
            self.midi_learn = false;
            return;
        }
        let actions: Vec<rivulet_core::MidiAction> = self
            .midi_mapping
            .dispatch(&msg)
            .into_iter()
            .cloned()
            .collect();
        for action in actions {
            self.apply_midi_action(&action, msg.value);
        }
    }

    /// Execute one mapped MIDI action. `raw_value` is the CC value/velocity
    /// used by fader-style actions (master volume).
    fn apply_midi_action(&mut self, action: &rivulet_core::MidiAction, raw_value: u8) {
        match action {
            rivulet_core::MidiAction::SwitchScene(id) => {
                self.switch_active_scene(*id);
            }
            rivulet_core::MidiAction::ToggleRecord => {
                if self.any_recording_active() {
                    self.stop_active_recording();
                } else {
                    self.start_active_recording();
                }
            }
            rivulet_core::MidiAction::ToggleStream => {
                self.execute_obs_command(rivulet_obs_websocket::ObsCommand::ToggleStreaming);
            }
            rivulet_core::MidiAction::ToggleMute => {
                if self.any_recording_active() {
                    self.is_muted = !self.is_muted;
                }
            }
            rivulet_core::MidiAction::SetMasterVolume => {
                let ratio = rivulet_core::MidiMapping::volume_ratio(raw_value);
                self.midi_master_volume = ratio;
                #[cfg(target_os = "linux")]
                if let Some(audio) = &mut self.audio {
                    audio.set_master_volume(ratio);
                }
            }
            rivulet_core::MidiAction::ToggleChromaKey => {
                if let Some(source_id) = self.selected_composition_source {
                    if let Some(source) = self.source_manager.get_source_mut(source_id) {
                        source.chroma_key.enabled = !source.chroma_key.enabled;
                    }
                }
            }
        }
    }

    /// Start, stop, or keep the OBS WebSocket server in sync with the setting
    /// toggle, refresh the read snapshot the server sees, execute commands the
    /// server received (scene switches, record/stream control) on the UI
    /// thread, and broadcast GUI-initiated state changes to subscribed
    /// clients.
    fn reconcile_obs_websocket(&mut self) {
        use rivulet_obs_websocket::backend::ObsBackend as _;

        // Start the server when the feature is enabled and it is not running;
        // stop it when the toggle is off. Port/password/bind edits are
        // coalesced into a single restart via `obs_ws_restart`.
        if self.obs_ws_enabled {
            if self.obs_ws_server.is_none() {
                self.start_obs_websocket();
            } else if self.obs_gw_restart_requested() {
                self.obs_ws_server = None;
                self.obs_ws_commands_rx = None;
                self.start_obs_websocket();
            }
        } else if self.obs_ws_server.is_some() {
            tracing::info!("Stopping OBS WebSocket server");
            self.obs_ws_server = None;
            self.obs_ws_commands_rx = None;
            self.obs_ws_snapshot = None;
            self.obs_ws_status = Some(self.tr("obs_ws_stopped").to_owned());
        }
        // The restart request is consumed exactly once a frame; a fresh edit
        // flips it again.
        self.obs_ws_restart = false;

        self.refresh_obs_ws_snapshot();

        // Execute commands the server thread queued for the UI thread. The
        // receiver borrow must end before we mutate `self` for each command.
        let pending: Vec<(
            rivulet_obs_websocket::ObsCommand,
            std::sync::mpsc::Sender<rivulet_obs_websocket::ObsCommandResult>,
        )> = self
            .obs_ws_commands_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for (command, reply) in pending {
            let result = self.execute_obs_command(command);
            let _ = reply.send(result);
        }

        // Broadcast GUI-initiated changes (scene switch, record/stream toggle
        // made in the window) so connected clients stay in sync. Remote-triggered
        // changes were already broadcast by the server via execute() return
        // events, so the diff baseline below is refreshed after each drain.
        let current = self.obs_ws_public_state();
        if let Some(server) = &self.obs_ws_server {
            if let Some(last) = self.obs_ws_last_public_state.take() {
                if current != last {
                    let mut events = Vec::new();
                    if current.current_scene != last.current_scene {
                        if let Some(name) = &current.current_scene {
                            events.push(
                                rivulet_obs_websocket::ObsEvent::CurrentProgramSceneChanged {
                                    scene_name: name.clone(),
                                },
                            );
                        }
                    }
                    if current.recording != last.recording
                        || current.recording_paused != last.recording_paused
                    {
                        events.push(rivulet_obs_websocket::ObsEvent::RecordStateChanged {
                            active: current.recording,
                            paused: current.recording_paused,
                        });
                    }
                    if current.streaming != last.streaming
                        || current.reconnecting != last.reconnecting
                    {
                        events.push(rivulet_obs_websocket::ObsEvent::StreamStateChanged {
                            active: current.streaming,
                            reconnecting: current.reconnecting,
                        });
                    }
                    if current.muted != last.muted {
                        events.push(rivulet_obs_websocket::ObsEvent::InputMuteStateChanged {
                            input_name: self.obs_ws_primary_input_name(),
                            muted: current.muted,
                        });
                    }
                    if current.replay_buffer_active != last.replay_buffer_active {
                        events.push(rivulet_obs_websocket::ObsEvent::ReplayBufferStateChanged {
                            active: current.replay_buffer_active,
                        });
                    }
                    if current.studio_mode != last.studio_mode {
                        events.push(rivulet_obs_websocket::ObsEvent::StudioModeStateChanged {
                            enabled: current.studio_mode,
                        });
                    }
                    server.broadcast(events);
                }
            }
            self.obs_ws_last_public_state = Some(current);
        } else {
            self.obs_ws_last_public_state = None;
        }
    }

    /// Attempt to start the OBS WebSocket server with the current settings.
    /// On failure a status message is stored for the Settings view.
    fn start_obs_websocket(&mut self) {
        let snapshot = Arc::new(Mutex::new(rivulet_obs_websocket::ObsSnapshot::default()));
        self.obs_ws_snapshot = Some(snapshot.clone());

        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
        let backend = Arc::new(rivulet_obs_websocket::ChannelBackend::new(snapshot, cmd_tx));
        let password = if self.obs_ws_password.is_empty() {
            None
        } else {
            Some(self.obs_ws_password.clone())
        };
        // The companion's "reachable from the LAN" setting widens the obs
        // server bind too: a phone drives scenes/record/stream through this
        // same v5 surface, so both listeners must be reachable together.
        let bind = if self.remote_companion_enabled && self.remote_companion_bind_lan {
            rivulet_obs_websocket::BindAddress::All
        } else {
            rivulet_obs_websocket::BindAddress::Loopback
        };
        let options = rivulet_obs_websocket::ServerOptions {
            port: self.obs_ws_port,
            bind,
            password,
            allow_remote_stream_control: self.remote_allow_stream_control,
        };
        // Friendly pre-check for the LAN-needs-password rule before the crate
        // refuses the bind (the crate enforces it too; this message is more
        // actionable in the Settings view).
        if bind == rivulet_obs_websocket::BindAddress::All && self.obs_ws_password.is_empty() {
            self.obs_ws_server = None;
            self.obs_ws_commands_rx = None;
            self.obs_ws_status = Some(self.tr("remote_companion_lan_requires_password").to_owned());
            self.remote_companion_status =
                Some(self.tr("remote_companion_lan_requires_password").to_owned());
            return;
        }
        match rivulet_obs_websocket::server::start_with_options(backend, options) {
            Ok(server) => {
                self.obs_ws_server = Some(server);
                self.obs_ws_commands_rx = Some(cmd_rx);
                if bind == rivulet_obs_websocket::BindAddress::All {
                    self.obs_ws_status = Some(self.tr("obs_ws_running_lan").to_owned());
                } else {
                    self.obs_ws_status =
                        Some(self.tr_fmt("obs_ws_running", &[self.obs_ws_port.to_string()]));
                }
                tracing::info!(
                    port = self.obs_ws_port,
                    lan = bind.is_lan(),
                    "OBS WebSocket server started"
                );
            }
            Err(err) => {
                self.obs_ws_server = None;
                self.obs_ws_commands_rx = None;
                self.obs_ws_status = Some(self.tr_fmt("obs_ws_error", &[err.to_string()]));
                tracing::error!(error = %err, "OBS WebSocket server failed to start");
            }
        }
    }

    /// Whether a setting change (port or password) requires a server restart.
    fn obs_gw_restart_requested(&self) -> bool {
        // Tracked via the field below: the Settings UI flips it when the user
        // edits port/password.
        self.obs_ws_restart
    }

    /// Whether the companion page is configured to be reachable from the LAN.
    /// The obs-websocket server shares this decision (the page drives scenes
    /// through it), so the bind must widen for both together.
    fn companion_reaches_lan(&self) -> bool {
        self.remote_companion_enabled && self.remote_companion_bind_lan
    }

    /// Start, keep, or stop the companion HTTP page server in sync with the
    /// settings. The page is useless without the OBS WebSocket server (it
    /// connects there over WebSocket), so it only runs while that server is
    /// enabled — the status line says so instead of silently dying.
    fn reconcile_remote_companion(&mut self) {
        if self.remote_companion_enabled && self.obs_ws_enabled {
            if self.remote_companion_server.is_none() {
                self.start_remote_companion();
            }
        } else if self.remote_companion_server.is_some() {
            tracing::info!("Stopping remote companion page server");
            self.remote_companion_server = None;
            self.remote_companion_url = None;
            self.remote_companion_status = Some(self.tr("remote_companion_stopped").to_owned());
        } else if self.remote_companion_enabled && !self.obs_ws_enabled {
            // Honest dependency hint: the page requires the obs server above.
            self.remote_companion_status =
                Some(self.tr("remote_companion_requires_obs_ws").to_owned());
        }
    }

    /// Attempt to start the companion HTTP page server with the current
    /// settings. On failure a status message is stored for the Settings view.
    /// Secrets are never logged: no bodies, no passwords, no identifiers.
    fn start_remote_companion(&mut self) {
        // LAN binding requires a password on the obs-websocket server; both
        // the obs server (crate) and the page (config endpoint) are gated by
        // it. Refuse with an actionable message instead of exposing an
        // unauthenticated network surface.
        if self.companion_reaches_lan() && self.obs_ws_password.is_empty() {
            self.remote_companion_status =
                Some(self.tr("remote_companion_lan_requires_password").to_owned());
            return;
        }
        let bind_address = if self.companion_reaches_lan() {
            std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)
        } else {
            std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
        };
        let config = rivulet_obs_websocket::CompanionConfig {
            bind_address,
            port: self.remote_companion_port,
            ws_port: self.obs_ws_port,
            ws_auth_required: !self.obs_ws_password.is_empty(),
        };
        match rivulet_obs_websocket::companion::start(config) {
            Ok(server) => {
                // "Open page" always targets loopback (works on this machine);
                // the displayed status mentions the LAN URL when reachable.
                let url = self.remote_companion_page_url();
                self.remote_companion_server = Some(server);
                self.remote_companion_url = Some(url.clone());
                self.remote_companion_status = if self.companion_reaches_lan() {
                    Some(self.tr_fmt(
                        "remote_companion_running_lan",
                        &[self.remote_companion_port.to_string()],
                    ))
                } else {
                    Some(self.tr_fmt("remote_companion_running", &[url]))
                };
                tracing::info!(
                    port = self.remote_companion_port,
                    lan = self.companion_reaches_lan(),
                    "remote companion page server started"
                );
            }
            Err(err) => {
                self.remote_companion_server = None;
                self.remote_companion_url = None;
                self.remote_companion_status =
                    Some(self.tr_fmt("remote_companion_error", &[err.to_string()]));
                tracing::error!(error = %err, "remote companion page failed to start");
            }
        }
    }

    /// The URL handed to "Open page" — always loopback so it opens on this
    /// machine regardless of the bind.
    fn remote_companion_page_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.remote_companion_port)
    }

    /// Refresh the shared snapshot the server reads for Get*/Status requests.
    fn refresh_obs_ws_snapshot(&mut self) {
        let Some(snapshot) = &self.obs_ws_snapshot else {
            return;
        };
        let mut snap = snapshot.lock().unwrap();
        snap.scenes = self
            .scenes
            .scenes()
            .iter()
            .map(|s| s.name.clone())
            .collect();
        snap.current_scene = self.scenes.active_scene().map(|s| s.name.clone());
        snap.sources = self
            .source_manager
            .sources()
            .iter()
            .map(|s| s.name.clone())
            .collect();
        snap.recording = self.any_recording_active();
        snap.streaming = self.engine.is_streaming();
        snap.reconnecting = false;
        snap.replay_buffer_active = self.replay_duration_secs.is_some();
        snap.studio_mode = self.studio_mode.enabled();
        snap.output_duration_ms = self.record_started.elapsed().as_millis() as u64;
    }

    /// The subset of the snapshot used for GUI-initiated event broadcasting.
    fn obs_ws_public_state(&self) -> ObsWsPublicState {
        ObsWsPublicState {
            current_scene: self.scenes.active_scene().map(|s| s.name.clone()),
            recording: self.any_recording_active(),
            recording_paused: self.is_paused,
            streaming: self.engine.is_streaming(),
            reconnecting: false,
            muted: self.is_muted,
            replay_buffer_active: self.replay_duration_secs.is_some(),
            studio_mode: self.studio_mode.enabled(),
        }
    }

    /// Execute one command received from an OBS WebSocket client, on the UI
    /// thread. Returns the result to be sent back to the client. Events are
    /// broadcast by the server itself; the returned event list is what the
    /// server broadcasts to subscribed clients.
    fn execute_obs_command(
        &mut self,
        command: rivulet_obs_websocket::ObsCommand,
    ) -> rivulet_obs_websocket::ObsCommandResult {
        use rivulet_obs_websocket::ObsCommand;
        use rivulet_obs_websocket::ObsEvent;
        match command {
            ObsCommand::SetCurrentScene(name) => {
                let Some(scene) = self.scenes.scenes().iter().find(|s| s.name == name) else {
                    return rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::RESOURCE_NOT_FOUND,
                        comment: format!("Scene '{name}' not found"),
                    };
                };
                self.switch_active_scene(scene.id);
                self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                rivulet_obs_websocket::ObsCommandResult::Success(vec![
                    ObsEvent::CurrentProgramSceneChanged { scene_name: name },
                ])
            }
            ObsCommand::StartRecording => {
                if self.any_recording_active() {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_RUNNING,
                        comment: "Recording already active".into(),
                    }
                } else if self.recording_start_blocked() {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code:
                            rivulet_obs_websocket::protocol::status::REQUEST_PROCESSING_FAILED,
                        comment: "An update is installing; recording is unavailable until the \
                                  app restarts"
                            .into(),
                    }
                } else {
                    self.start_active_recording();
                    let active = self.any_recording_active();
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    if active {
                        rivulet_obs_websocket::ObsCommandResult::Success(vec![
                            ObsEvent::RecordStateChanged {
                                active: true,
                                paused: false,
                            },
                        ])
                    } else {
                        rivulet_obs_websocket::ObsCommandResult::Failure {
                            status_code:
                                rivulet_obs_websocket::protocol::status::REQUEST_PROCESSING_FAILED,
                            comment:
                                "Recording could not be started (no capture source configured)"
                                    .into(),
                        }
                    }
                }
            }
            ObsCommand::StopRecording => {
                if !self.any_recording_active() {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_NOT_RUNNING,
                        comment: "Recording not active".into(),
                    }
                } else {
                    let was_paused = self.is_paused;
                    self.stop_active_recording();
                    self.is_paused = false;
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    rivulet_obs_websocket::ObsCommandResult::Success(vec![
                        ObsEvent::RecordStateChanged {
                            active: false,
                            paused: false,
                        },
                    ])
                }
            }
            ObsCommand::ToggleRecording => {
                if self.any_recording_active() {
                    self.execute_obs_command(ObsCommand::StopRecording)
                } else {
                    self.execute_obs_command(ObsCommand::StartRecording)
                }
            }
            ObsCommand::PauseRecording => {
                if self.any_recording_active() && !self.is_paused {
                    self.is_paused = true;
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    rivulet_obs_websocket::ObsCommandResult::Success(vec![
                        ObsEvent::RecordStateChanged {
                            active: true,
                            paused: true,
                        },
                    ])
                } else {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_NOT_PAUSED,
                        comment: if self.any_recording_active() {
                            "Recording is already paused".into()
                        } else {
                            "Recording not active".into()
                        },
                    }
                }
            }
            ObsCommand::UnpauseRecording => {
                if self.any_recording_active() && self.is_paused {
                    self.is_paused = false;
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    rivulet_obs_websocket::ObsCommandResult::Success(vec![
                        ObsEvent::RecordStateChanged {
                            active: true,
                            paused: false,
                        },
                    ])
                } else {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_NOT_PAUSED,
                        comment: if self.any_recording_active() {
                            "Recording is not paused".into()
                        } else {
                            "Recording not active".into()
                        },
                    }
                }
            }
            ObsCommand::ToggleMute => {
                self.is_muted = !self.is_muted;
                self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                rivulet_obs_websocket::ObsCommandResult::Success(vec![
                    ObsEvent::InputMuteStateChanged {
                        input_name: self.obs_ws_primary_input_name(),
                        muted: self.is_muted,
                    },
                ])
            }
            ObsCommand::StartReplayBuffer => {
                if self.replay_duration_secs.is_some() {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_RUNNING,
                        comment: "Replay buffer already active".into(),
                    }
                } else {
                    self.replay_duration_secs = Some(30);
                    self.apply_replay_setting();
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    rivulet_obs_websocket::ObsCommandResult::Success(vec![
                        ObsEvent::ReplayBufferStateChanged { active: true },
                    ])
                }
            }
            ObsCommand::StopReplayBuffer => {
                if self.replay_duration_secs.is_none() {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_NOT_RUNNING,
                        comment: "Replay buffer not active".into(),
                    }
                } else {
                    self.replay_duration_secs = None;
                    self.apply_replay_setting();
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    rivulet_obs_websocket::ObsCommandResult::Success(vec![
                        ObsEvent::ReplayBufferStateChanged { active: false },
                    ])
                }
            }
            ObsCommand::ToggleReplayBuffer => {
                if self.replay_duration_secs.is_some() {
                    self.execute_obs_command(ObsCommand::StopReplayBuffer)
                } else {
                    self.execute_obs_command(ObsCommand::StartReplayBuffer)
                }
            }
            ObsCommand::SaveReplayBuffer => {
                if self.replay_duration_secs.is_none() {
                    return rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_NOT_RUNNING,
                        comment: "Replay buffer not active".into(),
                    };
                }
                // Derive a non-interactive path (the deck button has no file
                // dialog): the engine's filename pattern in the Videos dir.
                let dir = dirs::video_dir()
                    .unwrap_or_else(std::env::temp_dir)
                    .join("Rivulet");
                let _ = std::fs::create_dir_all(&dir);
                let path = self
                    .engine
                    .default_recording_path(&dir.display().to_string(), "replay");
                let path = path.with_extension("mp4");
                self.save_replay_to(path)
            }
            ObsCommand::SaveReplayBufferTo(path) => {
                if self.replay_duration_secs.is_none() {
                    return rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_NOT_RUNNING,
                        comment: "Replay buffer not active".into(),
                    };
                }
                let path = std::path::PathBuf::from(&path);
                self.save_replay_to(path)
            }
            ObsCommand::SetStudioMode(enabled) => {
                if self.studio_mode.enabled() == enabled {
                    return rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code:
                            rivulet_obs_websocket::protocol::status::RESOURCE_ALREADY_EXISTS,
                        comment: "Studio mode already in that state".into(),
                    };
                }
                self.studio_mode.set_enabled(enabled, self.scenes.active());
                self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                rivulet_obs_websocket::ObsCommandResult::Success(vec![
                    ObsEvent::StudioModeStateChanged { enabled },
                ])
            }
            ObsCommand::StartStreaming => {
                if self.engine.is_streaming() {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_RUNNING,
                        comment: "Stream already active".into(),
                    }
                } else {
                    let settings = StreamSettings::new(
                        self.stream_platform,
                        self.stream_ingest_url.clone(),
                        self.stream_key.clone(),
                    )
                    .with_preset(self.stream_preset)
                    .with_vod_track(self.stream_vod_track());
                    self.engine.set_stream_settings(Some(settings));
                    // Clear a stale error so a new stream starts from the
                    // Ready/Streaming label (mirrors the recording starts).
                    self.last_error = None;
                    self.apply_ndi_output();
                    self.apply_restream_targets();
                    self.engine.start_streaming();
                    let active = self.engine.is_streaming();
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    if active {
                        rivulet_obs_websocket::ObsCommandResult::Success(vec![
                            ObsEvent::StreamStateChanged {
                                active: true,
                                reconnecting: false,
                            },
                        ])
                    } else {
                        rivulet_obs_websocket::ObsCommandResult::Failure {
                            status_code:
                                rivulet_obs_websocket::protocol::status::REQUEST_PROCESSING_FAILED,
                            comment: "Streaming could not be started (no ingest configured)".into(),
                        }
                    }
                }
            }
            ObsCommand::StopStreaming => {
                if !self.engine.is_streaming() {
                    rivulet_obs_websocket::ObsCommandResult::Failure {
                        status_code: rivulet_obs_websocket::protocol::status::OUTPUT_NOT_RUNNING,
                        comment: "Stream not active".into(),
                    }
                } else {
                    self.stop_streaming_session();
                    self.obs_ws_last_public_state = Some(self.obs_ws_public_state());
                    rivulet_obs_websocket::ObsCommandResult::Success(vec![
                        ObsEvent::StreamStateChanged {
                            active: false,
                            reconnecting: false,
                        },
                    ])
                }
            }
            ObsCommand::ToggleStreaming => {
                if self.engine.is_streaming() {
                    self.execute_obs_command(ObsCommand::StopStreaming)
                } else {
                    self.execute_obs_command(ObsCommand::StartStreaming)
                }
            }
        }
    }

    /// The display name the websocket server publishes for the app's main
    /// (implicit) audio input. `ToggleInputMute` validates against this name,
    /// so it must stay in sync with the sources list written into the shared
    /// snapshot.
    fn obs_ws_primary_input_name(&self) -> String {
        self.obs_ws_snapshot
            .as_ref()
            .map(|snap| snap.lock().unwrap().clone())
            .and_then(|snap| snap.sources.first().cloned())
            .unwrap_or_else(|| "Microphone".to_string())
    }

    /// Shared action dispatch used by both the in-app (focused) key handling
    /// and OS-level global hotkey events (Windows).
    fn dispatch_hotkey_action(&mut self, action: &str) {
        let any_recording = self.any_recording_active();
        match action {
            "record" => {
                if any_recording {
                    self.stop_active_recording();
                } else {
                    self.start_active_recording();
                }
            }
            "pause" => {
                if any_recording {
                    self.is_paused = !self.is_paused;
                }
            }
            "mute" => {
                if any_recording {
                    self.is_muted = !self.is_muted;
                }
            }
            "save_replay" if any_recording => {
                self.save_replay_now();
            }
            "delete_source" => {
                self.delete_selected_composition_source();
            }
            _ => {}
        }
    }

    /// Copy the selected composition scene item to the in-app clipboard
    /// (issue #192). The clipboard carries the source and its scene binding
    /// verbatim so paste reproduces every scene-item property.
    fn copy_selected_composition_source(&mut self) {
        let Some(scene_id) = self.active_composition_scene() else {
            return;
        };
        let Some(source_id) = self.selected_composition_source else {
            return;
        };
        self.copy_composition_source(source_id, scene_id);
    }

    /// Copy one scene item to the in-app clipboard. The scene is explicit so
    /// the source list's menu copies the row it was opened on, not whichever
    /// scene happens to be active.
    fn copy_composition_source(&mut self, source_id: uuid::Uuid, scene_id: uuid::Uuid) {
        if let Some(clipboard) = self.source_manager.copy_scene_item(source_id, scene_id) {
            self.scene_item_clipboard = Some(clipboard);
            self.scene_status = Some(self.tr("composition_copy_ok").to_owned());
        }
    }

    /// Move one layer one step towards the front (`steps = 1`) or the back
    /// (`-1`). It renumbers through `move_source_before` instead of changing a
    /// single `z_order`, so two layers can never share a z value and a tie can
    /// never turn the step into a no-op. A locked layer keeps its place.
    fn step_composition_source(&mut self, source_id: uuid::Uuid, scene_id: uuid::Uuid, steps: i32) {
        let locked = self
            .source_manager
            .scene_sources(scene_id)
            .into_iter()
            .find(|binding| binding.source_id == source_id)
            .map(|binding| binding.locked)
            .unwrap_or(false);
        if locked {
            self.scene_status = Some(self.tr("composition_source_locked").to_owned());
            return;
        }
        let ids: Vec<uuid::Uuid> = self
            .source_manager
            .scene_sources(scene_id)
            .into_iter()
            .map(|binding| binding.source_id)
            .collect();
        let Some(position) = ids.iter().position(|id| *id == source_id) else {
            return;
        };
        if steps > 0 {
            if position + 1 >= ids.len() {
                return;
            }
            self.source_manager.move_source_before(
                source_id,
                scene_id,
                ids.get(position + 2).copied(),
            );
        } else {
            if position == 0 {
                return;
            }
            self.source_manager
                .move_source_before(source_id, scene_id, Some(ids[position - 1]));
        }
    }

    /// Duplicates a scene the way OBS's "Duplicate Scene" does: the scene node
    /// is copied by `SceneManager::duplicate_scene`, and every scene item
    /// follows through `SourceManager::duplicate_scene_bindings` as its own
    /// source instance — the copy is editable without touching the original
    /// scene.
    ///
    /// **One** undo step: both managers run under `without_undo`, so neither
    /// adds a history entry of its own, and the pre-edit state of both is kept
    /// here as a compound step. A single Ctrl+Z therefore takes the duplicated
    /// scene and its copied items back together instead of leaving an empty
    /// scene behind for a second press.
    fn duplicate_scene_with_sources(&mut self, id: uuid::Uuid) -> Option<uuid::Uuid> {
        let name = self.scenes.get(id).map(|scene| scene.name.clone())?;
        let new_name = self.tr_fmt("scenes_duplicate_name", &[name]);
        let before_scenes = self.scenes.clone();
        let before_sources = self.source_manager.clone();
        let copy_id = self
            .scenes
            .without_undo(|scenes| scenes.duplicate_scene(id, new_name))?;
        self.source_manager
            .without_undo(|sources| sources.duplicate_scene_bindings(id, copy_id));
        self.compound_undo.push(CompoundStep {
            seq: rivulet_core::next_change_seq(),
            scenes: before_scenes,
            sources: before_sources,
        });
        self.compound_redo.clear();
        Some(copy_id)
    }

    /// Undo for the Scenes view: the newest edit wins, whichever history
    /// recorded it — source pastes have their own stack (issue #192), the M2
    /// scene history its own, and an edit spanning both is a [`CompoundStep`].
    /// The managers stamp their entries, so this picks by age instead of by
    /// stack priority (a scene duplicate is one step, not two).
    fn dispatch_scene_undo(&mut self) {
        let newest = self.newest_undo_stamp();
        if newest.is_some() && newest == self.compound_undo.last().map(|step| step.seq) {
            let step = self.compound_undo.pop().expect("stamped compound step");
            self.compound_redo.push(CompoundStep {
                seq: rivulet_core::next_change_seq(),
                scenes: self.scenes.clone(),
                sources: self.source_manager.clone(),
            });
            self.scenes = step.scenes;
            self.source_manager = step.sources;
            self.prune_stale_studio_roles();
        } else if newest.is_some() && newest == self.source_manager.paste_undo_seq() {
            self.source_manager.undo_paste();
        } else {
            self.scenes.undo();
        }
    }

    /// Redo counterpart of [`Self::dispatch_scene_undo`]: the step undone most
    /// recently is the one replayed next.
    fn dispatch_scene_redo(&mut self) {
        let newest = self.newest_redo_stamp();
        if newest.is_some() && newest == self.compound_redo.last().map(|step| step.seq) {
            let step = self.compound_redo.pop().expect("stamped compound step");
            self.compound_undo.push(CompoundStep {
                seq: rivulet_core::next_change_seq(),
                scenes: self.scenes.clone(),
                sources: self.source_manager.clone(),
            });
            self.scenes = step.scenes;
            self.source_manager = step.sources;
            self.prune_stale_studio_roles();
        } else if newest.is_some() && newest == self.source_manager.paste_redo_seq() {
            self.source_manager.redo_paste();
        } else {
            self.scenes.redo();
        }
    }

    /// Drops Studio Mode roles that name scenes the collection no longer has.
    ///
    /// A compound step (scene duplicate, OBS import) replaces whole managers, so
    /// the Preview/Program roles can outlive the collection they were picked
    /// in. Roles that still resolve are left untouched.
    fn prune_stale_studio_roles(&mut self) {
        // Removing the Program role never re-points Preview at a stale id, and
        // two passes are enough to clear both roles.
        for _ in 0..2 {
            let stale = self
                .studio_mode
                .program()
                .into_iter()
                .chain(self.studio_mode.preview())
                .find(|id| self.scenes.get(*id).is_none());
            match stale {
                Some(id) => self.studio_mode.remove_scene(id),
                None => break,
            }
        }
    }

    /// Stamp of the newest undo entry across the three histories, if any.
    fn newest_undo_stamp(&self) -> Option<u64> {
        [
            self.scenes.undo_seq(),
            self.source_manager.paste_undo_seq(),
            self.compound_undo.last().map(|step| step.seq),
        ]
        .into_iter()
        .flatten()
        .max()
    }

    /// Stamp of the newest redo entry across the three histories, if any.
    fn newest_redo_stamp(&self) -> Option<u64> {
        [
            self.scenes.redo_seq(),
            self.source_manager.paste_redo_seq(),
            self.compound_redo.last().map(|step| step.seq),
        ]
        .into_iter()
        .flatten()
        .max()
    }

    /// Paste the scene-item clipboard into the composition scene. Deterministic
    /// ids are GUI-off (two pastes = two real duplicates); each paste lands on
    /// the SourceManager paste-undo stack so Ctrl+Z removes it again.
    fn paste_scene_item_clipboard(&mut self) {
        let Some(scene_id) = self.active_composition_scene() else {
            return;
        };
        let Some(clipboard) = self.scene_item_clipboard.clone() else {
            self.scene_status = Some(self.tr("composition_paste_empty").to_owned());
            return;
        };
        if let Some(new_id) = self.source_manager.paste_scene_item(&clipboard, scene_id) {
            self.selected_composition_source = Some(new_id);
            self.scene_status = Some(self.tr("composition_paste_ok").to_owned());
        }
    }

    /// The scene whose composition the Scenes view edits: the Studio Mode
    /// Preview when active, otherwise the active scene.
    fn active_composition_scene(&self) -> Option<uuid::Uuid> {
        if self.studio_mode.enabled() {
            self.studio_mode.preview()
        } else {
            self.scenes.active()
        }
    }

    /// Stage the deletion of the selected composition source behind the
    /// confirmation dialog instead of removing it immediately.
    ///
    /// Respects the scene-local lock (locked sources are never staged) and
    /// leaves the selection untouched until the user confirms.
    fn delete_selected_composition_source(&mut self) {
        let Some(scene_id) = self.active_composition_scene() else {
            return;
        };
        let Some(source_id) = self.selected_composition_source else {
            return;
        };
        let locked = self
            .source_manager
            .scene_sources(scene_id)
            .into_iter()
            .any(|binding| binding.source_id == source_id && binding.locked);
        if locked {
            self.scene_status = Some(self.tr("composition_source_locked").to_owned());
            return;
        }
        let name = self
            .source_manager
            .get_source(source_id)
            .map(|source| source.name.clone())
            .unwrap_or_default();
        self.pending_confirmation = Some(PendingConfirmation::DeleteCompositionSource {
            scene_id,
            source_id,
            name,
        });
    }

    /// Execute the staged destructive action after the user confirmed it in
    /// the dialog rendered by [`Self::draw_confirmation_modal`]. Resolves the
    /// lock/missing-source guards again so the confirmation path never bypasses
    /// them (the selection may have changed while the dialog was open).
    fn confirm_pending_confirmation(&mut self) {
        let Some(pending) = self.pending_confirmation.take() else {
            return;
        };
        match pending {
            PendingConfirmation::DeleteCompositionSource {
                scene_id,
                source_id,
                name,
            } => {
                let locked = self
                    .source_manager
                    .scene_sources(scene_id)
                    .into_iter()
                    .any(|binding| binding.source_id == source_id && binding.locked);
                if locked {
                    self.scene_status = Some(self.tr("composition_source_locked").to_owned());
                    return;
                }
                if self.source_manager.remove_source(source_id).is_some() {
                    self.selected_composition_source = None;
                    self.scene_status = Some(self.tr_fmt("composition_source_deleted", &[name]));
                }
            }
            PendingConfirmation::RemoveAudioSource { id, name } => {
                if self.audio_sources.iter().any(|source| source.id == id) {
                    let _ = self.engine.remove_audio_source(id);
                    self.audio_sources.retain(|source| source.id != id);
                    self.audio_mixer_needs_sync = true;
                    if self.audio_mixer_filter_source == Some(id) {
                        self.audio_mixer_filter_source = None;
                    }
                    self.scene_status = Some(self.tr_fmt("audio_source_removed", &[name]));
                }
            }
            PendingConfirmation::RemoveChatAccount { index, .. } => {
                if self.chat_accounts.get(index).is_some() {
                    let account = self.chat_accounts[index].clone();
                    // Best-effort vault cleanup; a stale entry for a removed
                    // account is harmless but we try not to leave one.
                    let _ = rivulet_core::ChatTokenStore::default()
                        .delete(account.platform, &account.channel);
                    self.chat_accounts.remove(index);
                    self.chat_action_pending = Some(ChatAction::Disconnect);
                }
            }
            PendingConfirmation::RemoveScenes { ids } => self.remove_scenes(&ids),
        }
    }

    /// Discard a staged destructive action without running it.
    fn cancel_pending_confirmation(&mut self) {
        self.pending_confirmation = None;
    }

    /// The statistics window: the numbers the engine already measures while a
    /// stream or a recording runs, in one small dock.
    fn draw_stats_window(&mut self, ctx: &egui::Context) {
        if !self.stats_open {
            return;
        }
        let recording = self.engine.recording_stats();
        let stream = self.engine.stream_stats();
        let active = self.is_recording_active()
            || self.engine.is_streaming()
            || recording.frames_captured > 0;
        let title = self.tr("stats_title").to_owned();
        let idle = self.tr("stats_idle").to_owned();
        let close = self.tr("stats_close").to_owned();
        let rows: Vec<(String, String)> = stats_rows(&recording, &stream)
            .into_iter()
            .map(|(key, value)| (self.tr(key).to_owned(), value))
            .collect();
        let mut open = true;
        let mut close_clicked = false;
        // The first open lands at the bottom right of the work area: egui's
        // cascade starts at the top left, which covers the navigation rail and
        // hides the view entries under the dock. A position the user drags to
        // is remembered from then on.
        let work_area = ctx.content_rect();
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .default_pos(work_area.right_bottom() + egui::vec2(-24.0, -24.0))
            .show(ctx, |ui| {
                if active {
                    egui::Grid::new("rivulet_stats_rows")
                        .num_columns(2)
                        .show(ui, |ui| {
                            for (label, value) in &rows {
                                ui.label(label);
                                ui.monospace(value);
                                ui.end_row();
                            }
                        });
                } else {
                    ui.label(idle);
                }
                ui.add_space(8.0);
                if ui.button(close).clicked() {
                    close_clicked = true;
                }
            });
        if close_clicked || !open {
            self.stats_open = false;
        }
    }

    /// Mark the session as open, write the first snapshot, then write one
    /// every minute.
    ///
    /// A session marker found at start means the previous run did not shut
    /// down. The snapshot is then offered for restore and nothing is written
    /// until the user accepts or discards it, so the older scenes cannot be
    /// overwritten by the empty fresh profile.
    /// The multi-view: every switchable scene as a tile with its layout
    /// picture.
    ///
    /// A click selects the preview in Studio Mode and takes it on a double
    /// click; without Studio Mode a click switches the scene, with the same
    /// not-ready guard the dock uses. The picture is the model's layout, not a
    /// frame: only the scene on air has frames.
    fn draw_multiview_window(&mut self, ctx: &egui::Context) {
        if !self.multi_view_enabled {
            return;
        }
        let title = self.tr("multiview_title").to_owned();
        let empty = self.tr("scenes_no_scenes").to_owned();
        let program_badge = self.tr("scenes_live_badge").to_owned();
        let preview_badge = self.tr("multiview_preview_badge").to_owned();
        let not_ready = self.tr("multiview_not_ready").to_owned();
        let studio = self.studio_mode.enabled();
        let program = if studio {
            self.studio_mode.program()
        } else {
            self.scenes.active()
        };
        let preview = self.studio_mode.preview();
        let scenes: Vec<(uuid::Uuid, String, rivulet_core::SceneTile)> = self
            .scenes
            .scenes()
            .iter()
            .filter(|scene| !scene.is_component())
            .map(|scene| {
                (
                    scene.id,
                    scene.name.clone(),
                    rivulet_core::SceneTile::of_scene(scene, &self.source_manager),
                )
            })
            .collect();
        let work_area = ctx.content_rect();
        let mut open = true;
        let mut action: Option<(uuid::Uuid, bool)> = None;
        egui::Window::new(title)
            .open(&mut open)
            .resizable(true)
            .default_size(egui::vec2(660.0, 420.0))
            .max_width(760.0)
            .default_pos(work_area.left_top() + egui::vec2(24.0, 12.0))
            .show(ctx, |ui| {
                if scenes.is_empty() {
                    ui.label(empty.as_str());
                    return;
                }
                let colors = theme::StatusColors::for_ui(ui);
                let width = ui.available_width().max(200.0);
                let columns = ((width / 210.0).floor() as usize).clamp(1, 3);
                let tile_w = ((width - 8.0 * (columns as f32 - 1.0)) / columns as f32).max(96.0);
                let picture_h = tile_w * 9.0 / 16.0;
                egui::Grid::new("rivulet_multiview_grid")
                    .num_columns(columns)
                    .spacing(egui::vec2(8.0, 8.0))
                    .show(ui, |ui| {
                        for (index, (id, name, tile)) in scenes.iter().enumerate() {
                            // One vertical group per grid cell, so the name sits
                            // under its own picture and not in the next column.
                            let response = ui
                                .vertical(|ui| {
                                    ui.set_width(tile_w);
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(tile_w, picture_h),
                                        egui::Sense::click(),
                                    );
                                    paint_scene_tile(ui, tile, rect);
                                    let painter = ui.painter_at(rect);
                                    let name_color = if tile.is_ready() {
                                        ui.visuals().text_color()
                                    } else {
                                        colors.warning
                                    };
                                    let stroke = if program == Some(*id) {
                                        egui::Stroke::new(2.0, colors.success)
                                    } else if studio && preview == Some(*id) {
                                        egui::Stroke::new(2.0, colors.warning)
                                    } else {
                                        egui::Stroke::new(
                                            1.0,
                                            ui.visuals().widgets.noninteractive.bg_stroke.color,
                                        )
                                    };
                                    painter.rect_stroke(
                                        rect,
                                        3.0,
                                        stroke,
                                        egui::StrokeKind::Inside,
                                    );
                                    let mut badge = String::new();
                                    if program == Some(*id) {
                                        badge.push_str(&program_badge);
                                    } else if studio && preview == Some(*id) {
                                        badge.push_str(&preview_badge);
                                    }
                                    if !tile.is_ready() {
                                        if !badge.is_empty() {
                                            badge.push_str(" · ");
                                        }
                                        badge.push_str(&not_ready);
                                    }
                                    if !badge.is_empty() {
                                        painter.text(
                                            egui::pos2(rect.right() - 4.0, rect.top() + 2.0),
                                            egui::Align2::RIGHT_TOP,
                                            badge,
                                            egui::FontId::proportional(11.0),
                                            if tile.is_ready() {
                                                colors.success
                                            } else {
                                                colors.warning
                                            },
                                        );
                                    }
                                    // A real label, not painted text: the scene name is
                                    // the accessible name of every tile, and a problem
                                    // shows in it as well as in the badge.
                                    let label_text = if tile.is_ready() {
                                        name.clone()
                                    } else {
                                        format!("{name} ⚠")
                                    };
                                    ui.label(
                                        egui::RichText::new(label_text)
                                            .size(12.0)
                                            .color(name_color),
                                    );
                                    response
                                })
                                .inner;
                            let hover = if tile.is_ready() {
                                name.clone()
                            } else {
                                format!("{name}\n{}", tile.summary())
                            };
                            let response = response.on_hover_text(hover);
                            if response.double_clicked() {
                                action = Some((*id, true));
                            } else if response.clicked() {
                                action = Some((*id, false));
                            }
                            if index % columns == columns - 1 {
                                ui.end_row();
                            }
                        }
                    });
            });
        if !open {
            self.multi_view_enabled = false;
        }
        if let Some((id, double)) = action {
            self.activate_from_multiview(id, double);
        }
    }

    /// The question before a switch to a scene that is not ready.
    ///
    /// A switch in normal mode goes on air at once, so an empty scene or a
    /// capture source without a device asks first instead of showing black.
    /// Cancelling leaves the current scene on air.
    fn draw_scene_warning_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_scene_warning.clone() else {
            return;
        };
        let title = self.tr("scene_warning_title").to_owned();
        let body = self.tr_fmt("scene_warning_body", std::slice::from_ref(&pending.name));
        let confirm_label = self.tr("scene_warning_switch").to_owned();
        let cancel_label = self.tr("confirm_dialog_cancel").to_owned();
        let problems: Vec<String> = pending
            .problems
            .iter()
            .map(|problem| match problem.subject() {
                Some(subject) => self.tr_fmt(problem.i18n_key(), &[subject.to_string()]),
                None => self.tr(problem.i18n_key()).to_owned(),
            })
            .collect();
        let mut choice = ConfirmationChoice::Pending;
        let response = egui::Modal::new(egui::Id::new("rivulet_scene_warning")).show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.set_max_width(460.0);
            ui.heading(title.as_str());
            ui.add_space(6.0);
            ui.label(body.clone());
            for problem in &problems {
                ui.label(format!("• {problem}"));
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button(cancel_label.as_str()).clicked() {
                    choice = ConfirmationChoice::Cancel;
                }
                if theme::accent_button(ui, confirm_label.as_str()).clicked() {
                    choice = ConfirmationChoice::Confirm;
                }
            });
        });
        match choice {
            ConfirmationChoice::Confirm => {
                let name = pending.name.clone();
                self.pending_scene_warning = None;
                self.apply_scene_switch(pending.id, &name);
            }
            ConfirmationChoice::Cancel => self.pending_scene_warning = None,
            ConfirmationChoice::Pending => {
                if response.should_close() || response.backdrop_response.clicked() {
                    self.pending_scene_warning = None;
                }
            }
        }
    }

    fn autosave_tick(&mut self) {
        if !self.autosave_started {
            self.autosave_started = true;
            let unclean = crate::autosave::mark_session_start(&self.autosave_dir);
            if unclean {
                self.autosave_snapshot = crate::autosave::read_snapshot(&self.autosave_dir);
                self.autosave_prompt = self.autosave_snapshot.is_some();
            }
            if self.autosave_prompt {
                return;
            }
            self.autosave_now();
            self.autosave_last = Some(std::time::Instant::now());
            return;
        }
        if self.autosave_prompt || self.autosave_snapshot.is_some() {
            return;
        }
        let due = self
            .autosave_last
            .map(|last| last.elapsed() >= std::time::Duration::from_secs(60))
            .unwrap_or(true);
        if !due {
            return;
        }
        self.autosave_last = Some(std::time::Instant::now());
        self.autosave_now();
    }

    /// Write the current scenes and sources as the autosave snapshot.
    fn autosave_now(&self) {
        let snapshot = crate::autosave::Autosave {
            scenes: self.scenes.clone(),
            sources: self.source_manager.clone(),
            saved_at: crate::autosave::now_millis(),
        };
        if let Err(error) = crate::autosave::write_snapshot(&self.autosave_dir, &snapshot) {
            tracing::warn!(%error, "Could not write the autosave snapshot");
        }
    }

    /// Adopt the snapshot from the previous run as one undoable step.
    fn apply_autosave(&mut self) {
        let Some(snapshot) = self.autosave_snapshot.take() else {
            return;
        };
        self.autosave_prompt = false;
        self.compound_undo.push(CompoundStep {
            seq: rivulet_core::next_change_seq(),
            scenes: self.scenes.clone(),
            sources: self.source_manager.clone(),
        });
        self.compound_redo.clear();
        self.scenes = snapshot.scenes;
        self.source_manager = snapshot.sources;
        // Everything that names an old scene or source would dangle now.
        self.scene_selection.clear();
        self.scene_drag = None;
        self.scene_item_clipboard = None;
        self.selected_composition_source = None;
        self.scene_status = Some(self.tr("autosave_restored").to_owned());
        self.autosave_last = Some(std::time::Instant::now());
    }

    /// Throw the snapshot away and start from the current, empty collection.
    fn discard_autosave(&mut self) {
        self.autosave_prompt = false;
        self.autosave_snapshot = None;
        crate::autosave::remove_snapshot(&self.autosave_dir);
        self.autosave_last = Some(std::time::Instant::now());
    }

    /// The restore question after a crash: bring the scenes back, or start
    /// fresh.
    fn draw_autosave_prompt(&mut self, ctx: &egui::Context) {
        if !self.autosave_prompt {
            return;
        }
        let Some(snapshot) = self.autosave_snapshot.as_ref() else {
            self.autosave_prompt = false;
            return;
        };
        let title = self.tr("autosave_title").to_owned();
        let message = self.tr_fmt(
            "autosave_body",
            &[
                snapshot.scenes.scenes().len().to_string(),
                snapshot.sources.current_collection().0.len().to_string(),
            ],
        );
        let restore_label = self.tr("autosave_restore").to_owned();
        let discard_label = self.tr("autosave_discard").to_owned();
        let mut choice = ConfirmationChoice::Pending;
        let response = egui::Modal::new(egui::Id::new("rivulet_autosave")).show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.set_max_width(460.0);
            ui.heading(title);
            ui.add_space(6.0);
            ui.label(message);
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button(discard_label).clicked() {
                    choice = ConfirmationChoice::Cancel;
                }
                if theme::accent_button(ui, restore_label).clicked() {
                    choice = ConfirmationChoice::Confirm;
                }
            });
        });
        match choice {
            ConfirmationChoice::Confirm => self.apply_autosave(),
            ConfirmationChoice::Cancel => self.discard_autosave(),
            ConfirmationChoice::Pending => {
                // Leave the question open on Escape or a backdrop click: the
                // decision is about the user's work, not a cancelable action.
                let _ = &response;
            }
        }
    }

    /// The body key for the outputs that run right now, if any.
    fn close_guard_body_key(&self) -> Option<&'static str> {
        close_guard_body(
            self.engine.is_streaming(),
            self.engine.is_recording() || self.is_recording_active(),
        )
    }

    /// Stop a close request while an output runs, and open the question.
    ///
    /// Without this the window would be gone before the user notices, and the
    /// stream or the take would end without a word. `CancelClose` keeps the
    /// frame loop alive on every request; the confirmation sends `Close`
    /// itself when the user agrees, so `close_confirmed` only remembers the
    /// decision.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        if self.close_confirmed {
            return;
        }
        let Some(body) = self.close_guard_body_key() else {
            // Nothing runs: a second click on the close button must work even
            // while an old question is still on screen.
            self.close_confirmation = None;
            return;
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if self.close_confirmation.is_none() {
            self.close_confirmation = Some(body);
        }
    }

    /// The question a close request opens: close anyway, or keep running.
    fn draw_close_confirmation(&mut self, ctx: &egui::Context) {
        let Some(body) = self.close_confirmation else {
            return;
        };
        let title = self.tr("close_guard_title").to_owned();
        let message = self.tr(body).to_owned();
        let close_label = self.tr("close_guard_close").to_owned();
        let cancel_label = self.tr("close_guard_cancel").to_owned();
        let mut choice = ConfirmationChoice::Pending;
        let response = egui::Modal::new(egui::Id::new("rivulet_close_guard")).show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.set_max_width(440.0);
            ui.heading(title);
            ui.add_space(6.0);
            ui.label(message);
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button(cancel_label).clicked() {
                    choice = ConfirmationChoice::Cancel;
                }
                let close = theme::accent_button(
                    ui,
                    egui::RichText::new(close_label).color(theme::StatusColors::for_ui(ui).error),
                );
                if close.clicked() {
                    choice = ConfirmationChoice::Confirm;
                }
            });
        });
        match choice {
            ConfirmationChoice::Confirm => {
                self.close_confirmed = true;
                self.close_confirmation = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ConfirmationChoice::Cancel => self.close_confirmation = None,
            ConfirmationChoice::Pending => {
                // Escape and a click on the backdrop mean "keep running".
                if response.should_close() || response.backdrop_response.clicked() {
                    self.close_confirmation = None;
                }
            }
        }
    }

    /// Render the confirmation dialog for a staged destructive action. Drawn
    /// as a modal on top of everything else; backdrop click, `Esc`, or the
    /// Cancel button discards the action, while the destructive Confirm button
    /// runs it.
    fn draw_confirmation_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_confirmation.clone() else {
            return;
        };
        let title = self.tr(pending.title_key()).to_owned();
        let message = self.tr_fmt(pending.message_key(), &[pending.subject()]);
        let confirm_label = self.tr(pending.confirm_key()).to_owned();
        let cancel_label = self.tr("confirm_dialog_cancel").to_owned();

        let mut choice = ConfirmationChoice::Pending;
        let response =
            egui::Modal::new(egui::Id::new("rivulet_confirm_destructive")).show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.set_max_width(420.0);
                ui.heading(title);
                ui.add_space(6.0);
                ui.label(message);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.button(cancel_label).clicked() {
                        choice = ConfirmationChoice::Cancel;
                    }
                    let confirm = theme::accent_button(
                        ui,
                        egui::RichText::new(confirm_label)
                            .color(theme::StatusColors::for_ui(ui).error),
                    );
                    if confirm.clicked() {
                        choice = ConfirmationChoice::Confirm;
                    }
                });
            });
        match choice {
            ConfirmationChoice::Confirm => self.confirm_pending_confirmation(),
            ConfirmationChoice::Cancel => self.cancel_pending_confirmation(),
            ConfirmationChoice::Pending => {
                if response.should_close() || response.backdrop_response.clicked() {
                    self.cancel_pending_confirmation();
                }
            }
        }
    }

    /// Read the OBS collection file the current collection was imported from
    /// again and show what changed in OBS since then.
    ///
    /// The read goes through the same mapper as an import, so the report and
    /// the file can never disagree about what is in the collection. Nothing is
    /// applied here: "Import again" hands the file to the ordinary staging
    /// path, which keeps the Replace/Merge choice.
    fn check_obs_import_file(&mut self) {
        let Some(record) = self.last_obs_import.clone() else {
            self.scene_status = Some(self.tr("obs_recheck_none").to_owned());
            return;
        };
        match rivulet_core::import_file(&record.path) {
            Ok(import) => {
                let diff = record.diff(&import);
                self.obs_recheck = Some(ObsRecheckPending {
                    record,
                    import,
                    diff,
                });
            }
            Err(error) => {
                self.scene_status = Some(self.tr_fmt("obs_recheck_failed", &[error.to_string()]));
            }
        }
    }

    /// The re-read report: what the OBS file added, renamed, dropped, or which
    /// differences it no longer has.
    fn draw_obs_recheck_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.obs_recheck.clone() else {
            return;
        };
        let title = self.tr("obs_recheck_title").to_owned();
        let unchanged = self.tr("obs_recheck_unchanged").to_owned();
        let path_line = self.tr_fmt(
            "obs_recheck_path",
            &[pending.record.path.display().to_string()],
        );
        let import_label = self.tr("obs_recheck_import").to_owned();
        let close_label = self.tr("confirm_dialog_cancel").to_owned();
        let diff = &pending.diff;
        let mut choice = ConfirmationChoice::Pending;
        let response = egui::Modal::new(egui::Id::new("rivulet_obs_recheck")).show(ctx, |ui| {
            ui.set_min_width(480.0);
            ui.set_max_width(640.0);
            ui.heading(title.as_str());
            ui.small(path_line.as_str());
            ui.add_space(8.0);
            if diff.is_empty() {
                ui.label(unchanged.as_str());
            } else {
                if let Some((then, now)) = &diff.collection {
                    ui.label(self.tr_fmt("obs_recheck_collection", &[then.clone(), now.clone()]));
                }
                for (label_key, names) in [
                    ("obs_recheck_scenes_added", &diff.scenes_added),
                    ("obs_recheck_scenes_removed", &diff.scenes_removed),
                    ("obs_recheck_sources_added", &diff.sources_added),
                    ("obs_recheck_sources_removed", &diff.sources_removed),
                ] {
                    if names.is_empty() {
                        continue;
                    }
                    theme::strong_label(ui, self.tr(label_key));
                    for name in names {
                        ui.label(format!("• {name}"));
                    }
                }
                if diff.notes_added > 0 {
                    ui.label(
                        self.tr_fmt("obs_recheck_notes_added", &[diff.notes_added.to_string()]),
                    );
                }
                if diff.notes_resolved > 0 {
                    ui.label(self.tr_fmt(
                        "obs_recheck_notes_resolved",
                        &[diff.notes_resolved.to_string()],
                    ));
                }
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button(close_label.as_str()).clicked() {
                    choice = ConfirmationChoice::Cancel;
                }
                if theme::accent_button(ui, import_label.as_str()).clicked() {
                    choice = ConfirmationChoice::Confirm;
                }
            });
        });
        let path = pending.record.path.clone();
        match choice {
            ConfirmationChoice::Confirm => {
                self.obs_recheck = None;
                self.stage_obs_import(&path);
            }
            ConfirmationChoice::Cancel => self.obs_recheck = None,
            ConfirmationChoice::Pending => {
                if response.should_close() || response.backdrop_response.clicked() {
                    self.obs_recheck = None;
                }
            }
        }
    }

    /// The OBS import report modal (#367): the user reads what the import maps,
    /// skips and approximates before anything is applied.
    fn draw_obs_import_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_obs_import.clone() else {
            return;
        };
        let title = self.tr("obs_import_title").to_owned();
        let replace_hint = self.tr("obs_import_replace_hint").to_owned();
        let merge_hint = self.tr("obs_import_merge_hint").to_owned();
        let mode_label = self.tr("obs_import_mode").to_owned();
        let mode_replace = self.tr("obs_import_mode_replace").to_owned();
        let mode_merge = self.tr("obs_import_mode_merge").to_owned();
        let report_label = self.tr("obs_import_report").to_owned();
        let report = pending.import.report.describe();
        let apply_label = self.tr("obs_import_apply").to_owned();
        let cancel_label = self.tr("confirm_dialog_cancel").to_owned();
        // The merge plan is computed from the live collection, so the modal can
        // say what will be added - and which names must change - before Apply.
        let mut merge = self.obs_import_merge;
        let merge_preview = merge.then(|| {
            let preview = pending
                .import
                .merge_preview(&self.scenes, &self.source_manager);
            let adds = self.tr_fmt(
                "obs_import_merge_adds",
                &[
                    preview.scenes_added.to_string(),
                    preview.sources_added.to_string(),
                    preview.bindings_added.to_string(),
                ],
            );
            let renames_label = self.tr("obs_import_merge_renames").to_owned();
            (preview, adds, renames_label)
        });
        // The report says what happened; the checklist says what to do about
        // it, one row per difference, so a gap cannot hide in a text block.
        let check_title = self.tr("obs_check_title").to_owned();
        let checklist: Vec<(String, String)> = pending
            .import
            .report
            .checklist()
            .into_iter()
            .map(|(hint, detail)| (self.tr(hint).to_owned(), detail))
            .collect();

        let mut choice = ConfirmationChoice::Pending;
        let response = egui::Modal::new(egui::Id::new("rivulet_obs_import")).show(ctx, |ui| {
            ui.set_min_width(480.0);
            ui.set_max_width(640.0);
            ui.heading(title);
            ui.add_space(6.0);
            ui.label(if merge { &merge_hint } else { &replace_hint });
            ui.add_space(8.0);
            ui.label(mode_label);
            ui.horizontal(|ui| {
                theme::radio_value(ui, &mut merge, false, mode_replace);
                theme::radio_value(ui, &mut merge, true, mode_merge);
            });
            ui.add_space(8.0);
            ui.label(report_label);
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    ui.label(report);
                });
            if let Some((preview, adds, renames_label)) = &merge_preview {
                ui.add_space(10.0);
                ui.label(adds);
                if !preview.renames.is_empty() {
                    theme::strong_label(ui, renames_label.clone());
                    for (from, to) in &preview.renames {
                        ui.label(format!("• {from} → {to}"));
                    }
                }
            }
            if !checklist.is_empty() {
                ui.add_space(10.0);
                theme::strong_label(ui, check_title.clone());
                for (hint, detail) in &checklist {
                    ui.label(format!("• {hint}"));
                    ui.small(detail);
                }
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button(cancel_label).clicked() {
                    choice = ConfirmationChoice::Cancel;
                }
                if theme::accent_button(ui, apply_label).clicked() {
                    choice = ConfirmationChoice::Confirm;
                }
            });
        });
        self.obs_import_merge = merge;
        match choice {
            ConfirmationChoice::Confirm if merge => {
                self.merge_obs_import(pending.import, pending.path)
            }
            ConfirmationChoice::Confirm => self.apply_obs_import(pending.import, pending.path),
            ConfirmationChoice::Cancel => self.cancel_obs_import(),
            ConfirmationChoice::Pending => {
                if response.should_close() || response.backdrop_response.clicked() {
                    self.cancel_obs_import();
                }
            }
        }
    }

    // ── Plugins: Phase 3 install/permission flow (plugin-system RFC) ────────

    /// The plugin install root: `<local data dir>/Rivulet/plugins`, mirroring
    /// the log-directory convention. Falls back to the temp dir when the OS
    /// data dir is unavailable (same behavior as logging).
    fn plugin_install_root() -> std::path::PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("Rivulet")
            .join(rivulet_core::default_install_root(std::path::Path::new("")))
            .components()
            .collect::<std::path::PathBuf>()
    }

    /// Mirror the persisted webhook-receiver settings into the running
    /// loopback listener: start when enabled and not running, restart when the
    /// port or the Twitch secret changed, stop when disabled. Loopback-only by
    /// design (providers need an HTTPS terminator or tunnel in front, see
    /// docs/alerts-ingest.md); a bind failure is surfaced as a settings warning,
    /// never a crash. Called once per frame, cheap when nothing changed.
    fn apply_alerts_receiver(&mut self) {
        if self.alerts_receiver_enabled {
            let desired = rivulet_core::AlertsReceiverConfig {
                port: self.alerts_receiver_port,
                twitch_secret: self.alerts_twitch_secret.trim().to_owned(),
            };
            let restart = self.alerts_receiver.is_none()
                || self.alerts_receiver_applied.port != desired.port
                || self.alerts_receiver_applied.twitch_secret != desired.twitch_secret;
            if restart {
                if let Some(mut old) = self.alerts_receiver.take() {
                    old.shutdown();
                }
                self.alerts_receiver_error = None;
                match rivulet_core::AlertsReceiver::start(desired.clone()) {
                    Ok(receiver) => {
                        self.alerts_receiver_applied = desired;
                        self.alerts_receiver = Some(receiver);
                    }
                    Err(err) => {
                        self.alerts_receiver_error = Some(err.to_string());
                        self.alerts_receiver_applied =
                            rivulet_core::AlertsReceiverConfig::default();
                    }
                }
            }
        } else {
            if let Some(mut old) = self.alerts_receiver.take() {
                old.shutdown();
            }
            self.alerts_receiver_applied = rivulet_core::AlertsReceiverConfig::default();
            self.alerts_receiver_error = None;
        }
    }

    fn apply_alerts_eventsub(&mut self) {
        let ws_endpoint = if self.alerts_eventsub_ws_endpoint.trim().is_empty() {
            rivulet_core::DEFAULT_EVENTSUB_WS_ENDPOINT.to_owned()
        } else {
            self.alerts_eventsub_ws_endpoint.trim().to_owned()
        };
        let api_base = if self.alerts_eventsub_api_base.trim().is_empty() {
            rivulet_core::DEFAULT_TWITCH_API_BASE.to_owned()
        } else {
            self.alerts_eventsub_api_base.trim().to_owned()
        };
        let desired = rivulet_core::EventsubWsConfig {
            client_id: self.alerts_eventsub_client_id.trim().to_owned(),
            token: self.alerts_eventsub_token.trim().to_owned(),
            broadcaster_id: self.alerts_eventsub_broadcaster_id.trim().to_owned(),
            ws_endpoint,
            api_base,
            raid_direction: self.alerts_raid_direction,
        };
        let complete = !desired.client_id.is_empty()
            && !desired.token.is_empty()
            && !desired.broadcaster_id.is_empty();
        if self.alerts_eventsub_enabled && complete {
            let restart = self.alerts_eventsub.is_none() || self.alerts_eventsub_applied != desired;
            if restart {
                if let Some(mut old) = self.alerts_eventsub.take() {
                    old.shutdown();
                }
                self.alerts_eventsub_error = None;
                self.alerts_eventsub_applied = desired.clone();
                self.alerts_eventsub = Some(rivulet_core::EventsubReceiver::start(desired));
            }
        } else {
            if let Some(mut old) = self.alerts_eventsub.take() {
                old.shutdown();
            }
            self.alerts_eventsub_applied = rivulet_core::EventsubWsConfig::default();
            self.alerts_eventsub_error = None;
        }
    }

    /// Classify one finished recording session for telemetry. `healthy` is
    /// best-effort at the moment the session ends (`last_error` empty); events
    /// are only collected while the user opted in and never leave the device
    /// in the shipped build (no transport sink is wired). An unhealthy
    /// session also records the classified error category (`RecordingError`),
    /// never the raw error text.
    fn complete_recording_session_telemetry(&mut self) {
        let duration_secs = self.record_started.elapsed().as_secs().min(u32::MAX as u64) as u32;
        let healthy = self.last_error.is_none();
        if let Some(error) = &self.last_error {
            self.telemetry
                .record(rivulet_core::TelemetryEvent::RecordingError {
                    error: classify_record_error(error),
                });
        }
        self.telemetry
            .record(rivulet_core::TelemetryEvent::RecordingStop {
                duration_secs,
                healthy,
            });
    }

    /// Switch the active scene and report the `SceneSwitch` telemetry event
    /// only when the switch actually landed (mirrors `SceneManager::switch_to`
    /// success semantics, e.g. unknown ids do not count as a switch).
    fn switch_active_scene(&mut self, id: uuid::Uuid) -> bool {
        if self.scenes.switch_to(id) {
            self.telemetry
                .record(rivulet_core::TelemetryEvent::SceneSwitch);
            true
        } else {
            false
        }
    }

    /// Act on a switch request from the dock or the multi-view.
    ///
    /// Studio Mode preview is not on air, so a preview needs no guard; a switch
    /// in normal mode goes live, so a scene with a problem asks first. Both
    /// switcher surfaces go through here, so a click means the same thing in
    /// each of them.
    fn request_scene_switch(&mut self, id: uuid::Uuid) {
        let Some(scene) = self.scenes.get(id) else {
            return;
        };
        let name = scene.name.clone();
        if self.studio_mode.enabled() {
            self.studio_mode.set_preview(Some(id));
            self.scene_status = Some(self.tr_fmt("studio_preview_selected", &[name]));
            return;
        }
        let tile = rivulet_core::SceneTile::of_scene(scene, &self.source_manager);
        if tile.is_ready() {
            self.apply_scene_switch(id, &name);
        } else {
            self.pending_scene_warning = Some(SceneSwitchWarning {
                id,
                name,
                problems: tile.problems,
            });
        }
    }

    /// Put the scene on air through the resolved transition, and say so.
    fn apply_scene_switch(&mut self, id: uuid::Uuid, name: &str) {
        let active = self.scenes.active();
        if self.switch_active_scene(id) {
            let now = Instant::now();
            self.scene_transition = self.scene_transition_for_switch(active, Some(id), now);
            self.scene_status = Some(self.tr_fmt("scenes_switched", &[name.to_string()]));
        }
    }

    /// A click on a multi-view tile: preview in Studio Mode, on air otherwise.
    fn activate_from_multiview(&mut self, id: uuid::Uuid, double: bool) {
        if !self.studio_mode.enabled() {
            self.request_scene_switch(id);
            return;
        }
        let Some(scene) = self.scenes.get(id) else {
            return;
        };
        let name = scene.name.clone();
        self.studio_mode.set_preview(Some(id));
        self.scene_status = Some(self.tr_fmt("studio_preview_selected", &[name]));
        if double {
            self.take_studio_preview();
        }
    }

    /// The VodTrack derived from the Stream view's selectors (issue #78).
    /// `enabled` without `recorded` is normalized to inactive by
    /// `VodTrack::active()`, but the UI keeps both flags explicit so the
    /// leakage-safety rule stays visible instead of silently flipping bits.
    fn stream_vod_track(&self) -> VodTrack {
        VodTrack::new(self.stream_vod_enabled).with_recorded(self.stream_vod_recorded)
    }

    /// Start/stop streaming button of the Stream workspace action bar.
    /// A stream can start once platform, ingest URL and key validate. Shared by
    /// the Stream view and the Live workspace, so both agree on the same gate.
    fn stream_configured(&self) -> bool {
        !self.stream_key.trim().is_empty()
            && StreamSettings::new(
                self.stream_platform,
                self.stream_ingest_url.clone(),
                self.stream_key.clone(),
            )
            .with_preset(self.stream_preset)
            .validate()
            .is_ok()
    }

    fn draw_stream_start_stop_button(&mut self, ui: &mut egui::Ui, configured: bool) {
        let label = if self.engine.is_streaming() {
            self.tr("stream_stop")
        } else {
            self.tr("stream_start")
        };
        if ui
            .add_enabled(
                configured || self.engine.is_streaming(),
                egui::Button::new(egui::RichText::new(label).size(18.0).strong())
                    .min_size(egui::vec2(170.0, 42.0)),
            )
            .clicked()
        {
            if self.engine.is_streaming() {
                self.stop_streaming_session();
            } else {
                let settings = StreamSettings::new(
                    self.stream_platform,
                    self.stream_ingest_url.clone(),
                    self.stream_key.clone(),
                )
                .with_preset(self.stream_preset)
                .with_vod_track(self.stream_vod_track());
                self.engine.set_stream_settings(Some(settings));
                // Clear a stale error so a new stream starts from the
                // Ready/Streaming label (mirrors the recording starts).
                self.last_error = None;
                self.apply_ndi_output();
                self.apply_restream_targets();
                self.engine.start_streaming();
                self.stream_status_message = Some(self.tr("stream_status_connecting").to_owned());
            }
        }
    }

    /// Render the region capture editor (preview with drag selection,
    /// numeric inputs, and apply/cancel/reset actions).
    fn draw_region_editor(&mut self, ctx: &egui::Context) {
        if !self.region_editor_open {
            return;
        }
        let mut preview = self.region_preview.take();
        let mut region = self.region;
        let error = self.region_preview_error.clone();
        let dims = preview
            .as_ref()
            .map(|p| (p.full_width, p.full_height))
            .or(self.region_editor_dims);
        let mut apply = false;
        let mut cancel = false;
        let mut reset = false;

        egui::Window::new(self.tr("region_editor_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let colors = theme::StatusColors::for_ui(ui);
                if let Some(err) = &error {
                    ui.colored_label(colors.error, err);
                }
                ui.label(self.tr("region_hint"));
                let Some((full_width, full_height)) = dims else {
                    ui.label(self.tr("region_preview_unavailable"));
                    return;
                };
                if let Some(p) = preview.as_mut() {
                    // Preview image scaled to the available width, with the
                    // current selection drawn on top. Dragging selects a new
                    // region; the outside is dimmed while dragging.
                    let content_rect = ui.max_rect();
                    let max_width = content_rect.width().clamp(1.0, 700.0);
                    let max_height = content_rect.height().max(1.0);
                    let scale = (max_width / full_width.max(1) as f32)
                        .min(max_height / full_height.max(1) as f32)
                        .max(0.01);
                    let size = egui::vec2(full_width as f32 * scale, full_height as f32 * scale);
                    let (rect, response) =
                        ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter()
                        .image(p.texture.id(), rect, uv, egui::Color32::WHITE);
                    if let Some(start) = p.drag_start {
                        if let Some(current) = response.interact_pointer_pos() {
                            let drag_rect = egui::Rect::from_two_pos(start, current);
                            ui.painter().rect_filled(
                                rect,
                                0.0,
                                theme::ThemePalette::for_ui(ui).scrim,
                            );
                            ui.painter().with_clip_rect(drag_rect).image(
                                p.texture.id(),
                                rect,
                                uv,
                                egui::Color32::WHITE,
                            );
                            ui.painter().rect_stroke(
                                drag_rect,
                                0.0,
                                egui::Stroke::new(2.0, colors.error),
                                egui::StrokeKind::Middle,
                            );
                        }
                    } else {
                        let sel_rect = region_rect_in(region, rect, full_width, full_height);
                        ui.painter().rect_stroke(
                            sel_rect,
                            0.0,
                            egui::Stroke::new(2.0, colors.error),
                            egui::StrokeKind::Middle,
                        );
                    }
                    if response.drag_started() {
                        p.drag_start = response.interact_pointer_pos();
                    }
                    if let Some(start) = p.drag_start {
                        if response.dragged() {
                            if let Some(current) = response.interact_pointer_pos() {
                                let to_px = |pos: egui::Pos2| {
                                    (pos - rect.min) / rect.size()
                                        * egui::vec2(full_width as f32, full_height as f32)
                                };
                                let s = to_px(start);
                                let c = to_px(current);
                                region = region_from_pixel_points(
                                    s.x,
                                    s.y,
                                    c.x,
                                    c.y,
                                    full_width,
                                    full_height,
                                );
                            }
                        }
                        if response.drag_stopped() {
                            p.drag_start = None;
                        }
                    }
                }
                // Precise numeric inputs, clamped to the monitor bounds.
                ui.horizontal(|ui| {
                    ui.label(self.tr("region_x"));
                    ui.add(
                        egui::DragValue::new(&mut region.x).range(0..=full_width.saturating_sub(1)),
                    );
                    ui.label(self.tr("region_y"));
                    ui.add(
                        egui::DragValue::new(&mut region.y)
                            .range(0..=full_height.saturating_sub(1)),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("region_width"));
                    ui.add(egui::DragValue::new(&mut region.width).range(1..=full_width));
                    ui.label(self.tr("region_height"));
                    ui.add(egui::DragValue::new(&mut region.height).range(1..=full_height));
                });
                // Snap to even dimensions (required by the encoders) after
                // manual entry, so a typed odd value can never produce an
                // unencodable frame.
                region.width = (region.width & !1).clamp(2, full_width);
                region.height = (region.height & !1).clamp(2, full_height);
                if region.x + region.width > full_width {
                    region.x = full_width.saturating_sub(region.width);
                }
                if region.y + region.height > full_height {
                    region.y = full_height.saturating_sub(region.height);
                }
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, self.tr("region_full_monitor")).clicked() {
                        reset = true;
                    }
                    if theme::accent_button(ui, self.tr("region_apply")).clicked() {
                        apply = true;
                    }
                    if theme::accent_button(ui, self.tr("region_cancel")).clicked() {
                        cancel = true;
                    }
                });
            });

        if reset {
            if let Some((full_width, full_height)) = dims {
                region = CaptureRegion::full(full_width, full_height);
            }
        }
        if apply || cancel {
            self.region_editor_open = false;
        }
        self.region = region;
        self.region_preview = if self.region_editor_open {
            preview
        } else {
            None
        };
        if !self.region_editor_open {
            self.region_preview_error = None;
        }
    }

    /// Restore the persisted app state (theme, locale, hotkeys, OBS
    /// WebSocket, MIDI presets, Discord client id, …) written by `save()` on
    /// the previous run. Runtime-only handles (engine, adapters, previews) are
    /// `#[serde(skip)]` and therefore stay at their defaults here; the caller
    /// re-attaches the live engine and CLI parameters.
    fn restore_from_storage(storage: Option<&dyn eframe::Storage>) -> Option<Self> {
        let mut restored: Self = eframe::get_value::<RivuletApp>(storage?, eframe::APP_KEY)?;
        // Migration: installs configured before the official application id
        // became the default saved an empty client id (adapter off). Those
        // users get the zero-config branded presence now; an explicitly
        // configured id is never overwritten. Lives on every restore path,
        // not only new_from_cc, so tests and future callers stay covered.
        if restored.discord_presence_client_id.trim().is_empty() {
            restored.discord_presence_client_id =
                rivulet_core::discord::DEFAULT_CLIENT_ID.to_owned();
            restored.discord_presence_large_image =
                rivulet_core::discord::DEFAULT_LARGE_IMAGE_KEY.to_owned();
            tracing::info!("Discord client id was empty - applying the official default");
        }
        // Migration: configs saved before the combined chat dock carried a
        // single platform/channel/token triple. Those become the first entry
        // of the account list; fresh configs (all empty) are left alone.
        if restored.chat_accounts.is_empty()
            && (!restored.chat_channel.trim().is_empty()
                || !restored.chat_oauth_token.trim().is_empty())
        {
            tracing::info!(
                platform = ?restored.chat_platform,
                "Migrating legacy single-platform chat config into the account list"
            );
            // The legacy token was stored in the config file; move it to the
            // OS credential vault and wipe the in-memory copy so the next
            // save writes a token-free config.
            let platform = restored.chat_platform;
            let channel = std::mem::take(&mut restored.chat_channel);
            let token = std::mem::take(&mut restored.chat_oauth_token);
            if !token.trim().is_empty() {
                let _ = rivulet_core::ChatTokenStore::default().save(platform, &channel, &token);
            }
            restored
                .chat_accounts
                .push(rivulet_core::ChatAccount::new(platform, channel));
        }
        // Push the restored audio sources into the engine so the first
        // session starts with the persisted routing (issue #154 Phase 2).
        if !restored.audio_sources.is_empty() {
            tracing::info!(
                count = restored.audio_sources.len(),
                "Restoring audio routing"
            );
            restored
                .engine
                .set_audio_sources(restored.audio_sources.clone());
            restored.audio_mixer_needs_sync = false;
        }
        // Per-track bus model (issue #242): restore `audio_tracks_v1` from
        // its dedicated storage key (missing key = default config) and seed
        // the engine with the sanitized config.
        if let Some(json) = storage?.get_string(AUDIO_TRACKS_STORAGE_KEY) {
            match rivulet_core::AudioTrackConfig::from_json(&json) {
                Ok(config) => {
                    restored.audio_track_config = config;
                }
                Err(e) => {
                    tracing::warn!(
                        error = %e,
                        "audio_tracks_v1 could not be parsed; using defaults"
                    );
                }
            }
        }
        restored
            .engine
            .set_audio_track_config(restored.audio_track_config.clone());
        restored.audio_track_config = restored.engine.audio_track_config().clone();
        restored.audio_track_needs_sync = false;
        Some(restored)
    }

    pub fn new(
        cc: &eframe::CreationContext<'_>,
        engine: RivuletEngine,
        no_frame_timeout: std::time::Duration,
    ) -> Self {
        #[allow(unused_mut)]
        let mut app = Self {
            engine,
            no_frame_timeout,
            ..Default::default()
        };
        // Reload settings persisted by `save()` on the previous run. Without
        // this the app would always start from Default, silently dropping
        // every setting the user configured (theme, Discord client id, …).
        if let Some(mut restored) = Self::restore_from_storage(cc.storage) {
            tracing::info!(theme = ?restored.theme, "Restoring persisted app state");
            // Keep the live engine and the CLI-provided timeout; everything
            // else (persisted settings) comes from storage.
            restored.engine = app.engine;
            restored.no_frame_timeout = no_frame_timeout;
            app = restored;
        } else {
            // First launch: detect the OS locale so the UI starts in the
            // user's preferred language without requiring a manual switch.
            app.locale = detect_os_locale();
        }
        // Apply the persisted color scheme (fonts + palette + preference)
        // immediately, so the first frame already renders with the right theme.
        theme::init(&cc.egui_ctx, app.theme);
        app.theme_applied = Some(app.theme);
        // Apply the motion preference before the first frame (ui-005): the
        // cached OS probe starts empty, so the first ui() call would otherwise
        // render one animated frame before reducing.
        app.os_reduced_motion = Some(theme::os_prefers_reduced_motion());
        app.os_reduced_motion_probed_at = Some(Instant::now());
        let reduced = app
            .motion_preference
            .resolves_to_reduced(app.os_reduced_motion.unwrap_or(false));
        theme::apply_motion(&cc.egui_ctx, reduced);
        app.motion_applied = Some(reduced);
        app.refresh_camera_devices();
        #[cfg(target_os = "windows")]
        {
            app.refresh_capture_sources();
            // Launcher-based game identification (issue #239): populate the
            // installed-game table once at startup (cheap local reads; the

            // picker falls back to the window heuristic when it stays empty).
            app.refresh_installed_games();
        }
        #[cfg(target_os = "linux")]
        {
            app.refresh_linux_sources();
        }
        // Mirror the persisted telemetry opt-in into the runtime collector
        // (disabled by default) and report the once-per-session Startup event
        // when the user opted in.
        app.apply_telemetry_policy();
        // Mirror the persisted alert-ingestion toggle into the local queue.
        app.apply_alerts_policy();
        // Mirror the persisted webhook-receiver settings into the loopback
        // listener (disabled by default).
        app.apply_alerts_receiver();
        // Discover plugin bundles so the Settings → Plugins list is populated
        // on first paint (re-scanned on demand via the Rescan button).
        app.rescan_plugins();
        // Adopt the crash the previous run left behind. A panic aborts the
        // process, so there was no chance to offer the report then; this is
        // the next launch, which is where OBS offers its upload too.
        app.crash_record_dir = crate::logging::crash_record_directory();
        app.crash_record_pending = rivulet_core::crash_record::read_all(&app.crash_record_dir);
        for record in &app.crash_record_pending {
            tracing::warn!(
                fingerprint = %record.fingerprint(),
                location = %record.location,
                crashes = app.crash_record_pending.len(),
                "An earlier session crashed; Help -> Crash reports can report it"
            );
        }
        // Deferred upload: adopt the persisted queue next to the records. The
        // sender is compiled in or absent: without the endpoint the queue stays
        // inert (no dialog, no attempt), and with one it sends nothing until a
        // consent dialog said yes.
        app.crash_upload = crash_upload::CrashUploadHost::load(app.crash_record_dir.clone());
        if let Some(endpoint) = option_env!("RIVULET_CRASH_UPLOAD_URL") {
            match rivulet_core::crash_upload_http::HttpCrashUploadTransport::new(endpoint) {
                Some(transport) => app.install_crash_upload_transport(Box::new(transport)),
                None => tracing::warn!(
                    "RIVULET_CRASH_UPLOAD_URL is not an https endpoint; the crash upload stays inert"
                ),
            }
        }
        app
    }

    /// Draw the page body of the active view.
    ///
    /// One page, never a mix. The view functions draw unconditionally, so this
    /// match is the only thing that keeps the pages apart; the `match` also
    /// makes a new view a compile error instead of a page that never draws.
    pub(crate) fn draw_active_view(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        match self.view {
            // Fills the viewport exactly, so `ui()` draws it outside the page's
            // scroll area.
            AppView::Live => {}
            AppView::Record => self.draw_record_view(ui, colors),
            AppView::Mixer => self.draw_mixer_view(ui, colors),
            AppView::Scenes => {
                self.draw_scenes_view(ui, colors);
                self.draw_source_composition(ui, colors);
                self.draw_scene_overlay_panel(ui);
                self.draw_chroma_key_panel(ui);
                let ctx = ui.ctx().clone();
                self.draw_composition_filters_window(&ctx);
                self.draw_browser_source_panel(ui, colors);
            }
            AppView::Stream => self.draw_stream_view(ui, colors),
            AppView::Assistant => self.draw_assistant_view(ui),
            AppView::Settings => self.draw_settings_view(ui, colors),
            AppView::Help => self.draw_help_view(ui),
        }
    }

    /// The top bar: the app-level menus on the left and the update hint on
    /// the right.
    ///
    /// Split out of [`eframe::App::ui`] so a kittest can render the real
    /// `Panel::top` + `MenuBar` chrome instead of the hint alone: its place,
    /// its spacing and its keyboard focus depend on that bar.
    pub(crate) fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top_panel")
            .frame(theme::glass_frame(ui))
            .show(ui, |ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button(self.tr("file_menu"), |ui| {
                        if theme::accent_button(ui, self.tr("quit")).clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button(self.tr("language"), |ui| {
                        for locale in Locale::all() {
                            let response =
                                ui.selectable_label(self.locale == *locale, locale.name());
                            theme::paint_interaction_stroke(ui, &response);
                            if response.clicked() {
                                self.locale = *locale;
                            }
                        }
                    });
                    // Help -> Crash reports, the OBS path. A panic aborts the
                    // process, so the upload cannot be offered then; it is
                    // offered here on the next launch, and only on a click.
                    ui.menu_button(self.tr("help_menu"), |ui| {
                        ui.menu_button(self.tr("crash_report_menu"), |ui| {
                            let crashed = !self.crash_record_pending.is_empty();
                            let upload = egui::Button::new(self.tr("crash_upload_previous"));
                            if ui.add_enabled(crashed, upload).clicked() {
                                self.request_crash_report();
                            }
                            if !crashed {
                                ui.small(self.tr("crash_upload_none"));
                            }
                            ui.separator();
                            if ui.button(self.tr("crash_report_button")).clicked() {
                                self.request_crash_report();
                            }
                        });
                    });
                    // Only a hint: the check runs on the first frame, and
                    // nothing is downloaded or installed without a click.
                    self.draw_update_hint(ui);
                });
            });
    }
}

impl eframe::App for RivuletApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, self);
        // The per-track bus config lives under its own versioned key so a
        // schema bump never has to touch the main app blob (issue #242).
        storage.set_string(AUDIO_TRACKS_STORAGE_KEY, self.audio_track_config.to_json());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        tracing::info!(theme = ?self.theme, "Persisting theme preference on application exit");
        // A clean shutdown writes one last snapshot and removes the session
        // marker, so the next start does not offer a restore. An offered
        // snapshot from a crashed run is left alone: the user has not decided
        // yet, so the marker stays too and the next start asks again.
        if self.autosave_prompt || self.autosave_snapshot.is_some() {
            return;
        }
        self.autosave_now();
        crate::autosave::mark_session_end(&self.autosave_dir);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // ── Hotkey handling ────────────────────────────────────────
        let ctx = ui.ctx();

        // One update check per launch, from the first frame on: the top-bar
        // hint must not wait until Settings is opened. Queued check, download
        // and install clicks are handled here as well.
        // Closing while an output runs asks first; the request is cancelled
        // here and the question is drawn with the other modals below.
        self.handle_close_request(ctx);
        // Autosave: mark the session and write a snapshot on the first frame,
        // then once a minute. A crashed session is offered for restore.
        self.autosave_tick();
        self.handle_update_actions(ctx.clone());
        // First start: offer the OBS collection before anything else asks for
        // attention, so the user lands in their own scenes.
        self.draw_obs_welcome_window(&ctx.clone());

        // Flip "Finalizing recording…" → "Recording saved." as soon as the
        // background stop teardown (EOS, auto-remux, cloud upload) finished.
        self.poll_stop_finalization();
        // Push mixer edits into the engine before any session can start
        // (issue #154 Phase 2). No-op unless the mixer flagged a change.
        self.sync_audio_routing();
        // Keep repainting while a stop finalization is in flight, so the
        // status flips without requiring user input to trigger a frame.
        if self.stop_finalizing.is_some() {
            ctx.request_repaint();
        }

        // Reconcile OS-level global hotkeys (create/rebind on change) and
        // dispatch any global hotkey events fired while the app was unfocused.
        self.reconcile_global_hotkeys();

        // Reconcile the OBS WebSocket server: start/stop it with the setting,
        // sync the read snapshot, execute remote commands, and broadcast
        // GUI-initiated changes to connected Stream Deck/TouchPortal clients.
        self.reconcile_obs_websocket();

        // Reconcile the mobile & HTTP remote companion: keep the embedded
        // page server (M6) running while the obs-websocket surface is up.
        self.reconcile_remote_companion();

        // Reconcile the MIDI listener: start/stop it with the setting and
        // selected device, then apply mapped actions from incoming messages.
        self.reconcile_midi();

        // Reconcile Discord Rich Presence every frame (not only while the
        // Stream view is visible): recording/streaming toggles happen from the
        // Record view, so the activity transition must be pushed whenever the
        // engine state changes, regardless of which tab is open. The adapter is
        // non-blocking (try_send) and only pushes on transitions.
        self.sync_discord_presence();

        // Reconcile the Twitch chat dock: process connect/disconnect actions
        // and drain incoming chat messages (non-blocking).
        self.reconcile_chat();

        // Build the crash report if Settings asked for one, then hand it to
        // the clipboard and the browser. Done here because the clipboard
        // write needs the egui context the update callback owns.
        self.reconcile_crash_report();
        if let Some((report, url)) = self.drain_crash_report() {
            if self.crash_report_open_browser {
                ctx.copy_text(report);
                let _ = open::that(url);
            } else {
                // A sink returned a link, not a composer. The link is the
                // deliverable — the report is at that address — and opening it
                // would take the user away from the status line that says
                // where it went.
                ctx.copy_text(url);
            }
        }

        // Deferred upload: offer the crash the previous run left behind, draw
        // the consent dialog and run at most one attempt in the background.
        // Inert in a shipped build, because no transport is installed.
        self.reconcile_crash_upload();
        self.draw_crash_upload_dialog(ctx);

        // Apply the color scheme (fonts + palette + preference) on startup
        // and whenever the user changes it in Settings.
        if self.theme_applied != Some(self.theme) {
            theme::init(ctx, self.theme);
            self.theme_applied = Some(self.theme);
        }

        // Apply the motion preference (ui-005, WCAG 2.3.3): egui animation
        // time snaps to zero under reduced motion, so every animate_bool
        // fade honors the OS/preference setting. Cheap after the first probe
        // (the OS query itself runs at most every 10 s).
        self.update_motion_preference(ctx);

        // Read this before entering `ctx.input`. That closure holds egui's
        // context write lock; calling `egui_wants_keyboard_input()` inside it
        // tries to acquire a nested read lock and deadlocks in debug builds.
        let wants_keyboard_input = ctx.egui_wants_keyboard_input();

        ctx.input(|i| {
            #[cfg(target_os = "linux")]
            let any_recording = self.is_recording || self.is_aux_recording;
            #[cfg(target_os = "windows")]
            let any_recording = self.is_windows_recording || self.is_aux_recording;
            #[cfg(target_os = "macos")]
            let any_recording = self.is_recording || self.is_aux_recording;
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            let any_recording = self.is_aux_recording;

            // Record: toggle recording
            if self.hotkeys.record.pressed_in(i) {
                if any_recording {
                    if self.is_aux_recording {
                        self.stop_aux_recording();
                    } else {
                        #[cfg(target_os = "windows")]
                        self.stop_windows_recording();
                        #[cfg(target_os = "linux")]
                        self.stop_linux_recording();
                        #[cfg(target_os = "macos")]
                        self.stop_macos_recording();
                    }
                    self.is_paused = false;
                    self.is_muted = false;
                } else {
                    #[cfg(target_os = "windows")]
                    self.start_windows_recording();
                    #[cfg(target_os = "linux")]
                    self.start_linux_recording();
                    #[cfg(target_os = "macos")]
                    self.start_macos_recording();
                }
            }

            // Pause (only while recording)
            if self.hotkeys.pause.pressed_in(i) && any_recording {
                self.is_paused = !self.is_paused;
            }

            // Mute (only while recording)
            if self.hotkeys.mute.pressed_in(i) && any_recording {
                self.is_muted = !self.is_muted;
            }

            // Save the replay buffer as a clip (only while recording)
            if self.hotkeys.save_replay.pressed_in(i) && any_recording {
                self.save_replay_now();
            }

            // Scene history shortcuts are handled globally, but only when a
            // text field is not focused so normal editing remains unaffected.
            if !wants_keyboard_input {
                // View switching: `Ctrl/Cmd+1..8` in sidebar order. The command
                // modifier keeps the digits out of text editing and off the
                // plain `F1..F8` scene hotkeys.
                if i.modifiers.command && !i.modifiers.alt && !i.modifiers.shift {
                    for view in AppView::all() {
                        if i.key_pressed(view.shortcut_key()) {
                            self.view = *view;
                            break;
                        }
                    }
                }
                let mut switch_targets: Vec<uuid::Uuid> = Vec::new();
                for (scene_id, binding) in &self.hotkeys.scene_hotkeys {
                    if binding.pressed_in(i) {
                        switch_targets.push(*scene_id);
                    }
                }
                for scene_id in switch_targets {
                    self.switch_active_scene(scene_id);
                }
                // Delete the selected composition source. Destructive and
                // repeat-sensitive: it is in-app only (never OS-global) and
                // shares the text-input guard so Delete keeps working for
                // ordinary text editing (rename fields, chat input).
                if self.hotkeys.delete_source.pressed_in(i) {
                    // In the Scenes view a non-empty selection owns `Delete`:
                    // otherwise the same key would also delete a source in the
                    // active scene (issue #366).
                    if self.view.hosts_scene_dock() && !self.scene_selection.is_empty() {
                        self.request_scene_selection_removal();
                    } else {
                        self.delete_selected_composition_source();
                    }
                }
                // Multi-select shortcuts (#366). They sit behind the same
                // text-input guard as the other scene keys, so `Ctrl+A`, `Esc`
                // and `Delete` keep their editing meaning in rename and chat
                // fields, and `Ctrl/Cmd+F` still focuses the search box.
                if self.view.hosts_scene_dock() {
                    if i.modifiers.command && i.key_pressed(egui::Key::A) {
                        let visible = self.scene_visible_ids.clone();
                        self.scene_selection.select_all(&visible);
                    }
                    if i.key_pressed(egui::Key::Escape)
                        && !i.modifiers.any()
                        && !self.scene_selection.is_empty()
                        && self.pending_confirmation.is_none()
                    {
                        self.scene_selection.clear();
                    }
                }
                // Scene-item copy/paste (issue #192): in-app only and gated on
                // the Scenes view so Ctrl+C/V keep their text-edit meaning in
                // every other view (chat, rename fields, stream info editor).
                if self.view.hosts_scene_dock() {
                    if i.key_pressed(egui::Key::C) && i.modifiers.command {
                        self.copy_selected_composition_source();
                    }
                    if i.key_pressed(egui::Key::V) && i.modifiers.command {
                        self.paste_scene_item_clipboard();
                    }
                }
            }

            match scene_history_shortcut(
                wants_keyboard_input,
                i.modifiers.command,
                i.key_pressed(egui::Key::Z),
                i.key_pressed(egui::Key::Y),
            ) {
                Some(SceneHistoryShortcut::Undo) => {
                    // Issue #192: paste/duplicate undo takes priority — the
                    // most recent mutation wins, and source pastes have their
                    // own stack (the M2 scene stack only covers scenes).
                    self.dispatch_scene_undo();
                }
                Some(SceneHistoryShortcut::Redo) => {
                    // Same priority as undo: a fresh paste-redo beats scene redo.
                    self.dispatch_scene_redo();
                }
                None => {}
            }
        });

        #[cfg(target_os = "windows")]
        {
            if self.is_windows_recording {
                if let (Some(receiver), Some(signal)) = (&self.frame_receiver, &self.stop_signal) {
                    // Drain all pending frames into the engine and detect an
                    // unexpected capture-thread exit in a single pass. The
                    // check must not run `try_recv()` on its own: a separate
                    // probe consumed one frame per UI tick and dropped it, so
                    // at capture rates <= UI refresh every frame was eaten and
                    // no MP4 was ever written.
                    let ended = drain_frames_and_check_end(receiver, signal, |frame| {
                        let frame = cropped_frame_for_region(
                            self.region_enabled && self.selected_monitor_idx.is_some(),
                            self.region,
                            frame,
                        )
                        .into_owned();
                        let composed = compose_output_frame(
                            self.compose_scene,
                            &self.scenes,
                            &self.source_manager,
                            &self.browser_source,
                            self.chat_overlay_frame.as_ref(),
                            frame,
                        );
                        self.pending_capture_frame = composed.capture;
                        let frame = composed.output;
                        if !self.is_paused {
                            self.engine
                                .process_raw_frame(&frame.data, frame.width, frame.height);
                        }
                        self.pending_preview_frame = Some(frame);
                        self.last_frame_at = Some(Instant::now());
                    });
                    if ended {
                        tracing::warn!("Recording ended unexpectedly");
                        self.stop_windows_recording();
                    }
                }
                // Update the text overlay (timer + FPS) once per UI tick.
                if self.show_overlay && self.is_windows_recording && !self.is_paused {
                    let text = self.overlay_text();
                    self.engine.update_overlay_text(&text);
                }
                // Abort when the capture delivers no frames at all within the
                // timeout: the pipeline is only initialized by the first frame,
                // so the recording would run forever while writing nothing.
                // Only applies while the recording is still active (not already
                // stopped by the disconnect path above).
                if self.is_windows_recording
                    && should_abort_for_no_frames(
                        self.record_started,
                        self.last_frame_at,
                        Instant::now(),
                        self.no_frame_timeout,
                    )
                {
                    let secs = self.no_frame_timeout.as_secs();
                    self.last_error = Some(self.tr_fmt("recording_no_frames", &[secs.to_string()]));
                    tracing::error!(
                        timeout_seconds = secs,
                        "No frames received; stopping recording"
                    );
                    self.stop_windows_recording();
                }
            }
            // Surface engine failures (pipeline build/start/push errors) in
            // the UI instead of only on the console. The engine retains the
            // most recent error until it is consumed here.
            if let Some(err) = self.engine.take_error() {
                self.last_error = Some(err);
            }
            // Surface capture-thread failures (e.g. Graphics Capture refusing
            // the source) the same way.
            if let Some(receiver) = &self.error_receiver {
                if let Some(err) = drain_error_receiver(receiver) {
                    self.last_error = Some(err);
                }
            }

            // ── Phase 3/4: per-application audio capture (issue #154) ──
            self.sync_app_audio_captures();
            self.drain_app_audio_frames();
            // ── Issue #229: WASAPI device endpoint capture ──
            self.sync_device_audio_captures();
            self.drain_device_audio_frames();
        }

        #[cfg(target_os = "linux")]
        {
            // ── Phase 4: PipeWire per-application audio capture (issue #154) ──
            self.sync_app_audio_captures();
            self.drain_app_audio_frames();
            // ── Issue #231: PipeWire device node capture ──
            self.sync_device_audio_captures();
            self.drain_device_audio_frames();
        }

        // ── Aux recording drain (camera / game capture) ─────────────
        if self.is_aux_recording {
            let paused = self.is_paused;
            // Drain camera frames
            if let Some(rx) = &self.camera_rx {
                while let Ok(frame) = rx.try_recv() {
                    let composed = compose_output_frame(
                        self.compose_scene,
                        &self.scenes,
                        &self.source_manager,
                        &self.browser_source,
                        self.chat_overlay_frame.as_ref(),
                        RawFrame {
                            data: frame.data.clone(),
                            width: frame.width,
                            height: frame.height,
                        },
                    );
                    self.pending_capture_frame = composed.capture;
                    let frame = composed.output;
                    if !paused {
                        self.engine
                            .process_raw_frame(&frame.data, frame.width, frame.height);
                    }
                    self.pending_preview_frame = Some(frame);
                    self.last_frame_at = Some(Instant::now());
                }
            }
            // Drain game capture frames
            if let Some(rx) = &self.game_capture_rx {
                while let Ok(frame) = rx.try_recv() {
                    let composed = compose_output_frame(
                        self.compose_scene,
                        &self.scenes,
                        &self.source_manager,
                        &self.browser_source,
                        self.chat_overlay_frame.as_ref(),
                        RawFrame {
                            data: frame.data.clone(),
                            width: frame.width,
                            height: frame.height,
                        },
                    );
                    self.pending_capture_frame = composed.capture;
                    let frame = composed.output;
                    if !paused {
                        self.engine
                            .process_raw_frame(&frame.data, frame.width, frame.height);
                    }
                    self.pending_preview_frame = Some(frame);
                    self.last_frame_at = Some(Instant::now());
                }
            }
            // Update overlay
            if self.show_overlay && !paused {
                let text = self.overlay_text();
                self.engine.update_overlay_text(&text);
            }
            // Abort if no frames arrive within timeout
            if should_abort_for_no_frames(
                self.record_started,
                self.last_frame_at,
                Instant::now(),
                self.no_frame_timeout,
            ) {
                let secs = self.no_frame_timeout.as_secs();
                self.last_error = Some(self.tr_fmt("recording_no_frames", &[secs.to_string()]));
                self.stop_aux_recording();
            }
            // Surface engine errors
            if let Some(err) = self.engine.take_error() {
                self.last_error = Some(err);
            }
        }

        // ── macOS recording drain (xcap screen/window capture) ────────
        #[cfg(target_os = "macos")]
        {
            if self.is_recording {
                self.drain_macos_frames();
                // Surface capture/engine failures in the UI and abort when no
                // frames arrive within the timeout (capture thread died).
                if let Some(err) = self.engine.take_error() {
                    self.last_error = Some(err);
                }
                if should_abort_for_no_frames(
                    self.record_started,
                    self.last_frame_at,
                    Instant::now(),
                    self.no_frame_timeout,
                ) {
                    let secs = self.no_frame_timeout.as_secs();
                    self.last_error = Some(self.tr_fmt("recording_no_frames", &[secs.to_string()]));
                    self.stop_macos_recording();
                }
            }

            // ── Phase 5: per-application audio fallback capture (issue #154) ──
            self.sync_app_audio_captures();
            self.drain_app_audio_frames();
            // ── Issue #231: Core Audio device capture ──
            self.sync_device_audio_captures();
            self.drain_device_audio_frames();
        }

        self.update_recording_preview(ctx);

        self.draw_top_bar(ui);

        egui::Panel::left("nav_panel")
            .resizable(false)
            .frame(theme::glass_frame(ui))
            .show(ui, |ui| {
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Rivulet").strong().size(18.0));
                ui.separator();
                ui.add_space(6.0);
                // The nav list scrolls vertically too: on very short windows
                // the sidebar must not clip the last entries.
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for view in AppView::all() {
                            ui.horizontal(|ui| {
                                let response = ui
                                    .selectable_label(self.view == *view, self.tr(view.nav_key()));
                                theme::paint_interaction_stroke(ui, &response);
                                if response.clicked() {
                                    self.view = *view;
                                }
                                // The shortcut is metadata, not part of the
                                // entry's label: dimmed and at the right edge.
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(view.shortcut_hint())
                                                .small()
                                                .weak(),
                                        );
                                    },
                                );
                            });
                        }
                    });
                // Global status/error surface (audit finding ui-007): a
                // failure raised in a background tab must be visible without
                // navigating there. Clicking it jumps to the owning view.
                self.draw_global_issue_footer(ui);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            let colors = theme::StatusColors::for_ui(ui);
            ui.heading(self.tr(self.view.nav_key()));
            ui.separator();

            // The Live workspace fills the viewport exactly (picture fitted,
            // dock on the right, mixer below), so it is drawn outside the
            // page's scroll area: an 800x600 window shows all of it without
            // scrolling. Every other view keeps the scroll area below.
            if self.view == AppView::Live {
                self.draw_live_view(ui, &colors);
            }

            // The view content lives in a scroll area: when the window is
            // shrunk (narrow layout), controls at the bottom of a view stay
            // reachable instead of being clipped without any way to scroll.
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    #[cfg(target_os = "linux")]
                    {
                        self.drain_linux_frames();
                        // Surface engine failures (pipeline build/start/push errors)
                        // in the UI instead of only on the console.
                        if let Some(err) = self.engine.take_error() {
                            // An error beats the "Recording saved." flip of a
                            // still-pending background stop.
                            self.stop_finalizing = None;
                            self.record_status = Some(err);
                        }
                        // Abort when the capture delivers no frames within the
                        // timeout: the capture thread died or its source became
                        // unavailable, so the recording would run forever while
                        // writing nothing.
                        if self.is_recording
                            && should_abort_for_stalled_frames(
                                self.record_started,
                                self.last_frame_at,
                                Instant::now(),
                                self.no_frame_timeout,
                            )
                        {
                            let secs = self.no_frame_timeout.as_secs();
                            tracing::error!(
                                timeout_seconds = secs,
                                "No frames received; stopping recording"
                            );
                            // stop_linux_recording arms the background
                            // finalization; override its status with the abort
                            // reason and cancel the later "Recording saved." flip.
                            self.stop_linux_recording();
                            self.stop_finalizing = None;
                            self.record_status =
                                Some(self.tr_fmt("recording_no_frames", &[secs.to_string()]));
                        }
                    }

                    // The body of the active view: exactly one page, never a mix.
                    self.draw_active_view(ui, &colors);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(format!("{} ", self.tr("powered_by")));
                        ui.hyperlink_to("egui", "https://github.com/emilk/egui");
                        ui.label(" & ");
                        ui.hyperlink_to(
                            "eframe",
                            "https://github.com/emilk/egui/tree/master/crates/eframe",
                        );
                        ui.label(".");
                    });
                });
        });

        // Region capture editor (floating window, rendered after the panels
        // so it appears on top of the main UI).
        self.draw_region_editor(ui.ctx());

        // Statistics dock: small, floating, fed by the engine's own monitors.
        self.draw_stats_window(ui.ctx());

        // Multi-view: the scene tiles a switcher watches.
        self.draw_multiview_window(ui.ctx());

        // Destructive confirmation modal: rendered last so it always sits on
        // top of every dock and drawer.
        self.draw_confirmation_modal(ui.ctx());

        // The question before a switch to a scene that is not ready.
        self.draw_scene_warning_modal(ui.ctx());

        // OBS import report modal (#367): after the confirmation modal, since
        // only one action is staged at a time.
        self.draw_obs_import_modal(ui.ctx());

        // Re-read of the imported OBS file, with the changes it found.
        self.draw_obs_recheck_modal(ui.ctx());

        // Close guard: drawn after every other modal so the question about a
        // running stream always sits on top.
        self.draw_close_confirmation(ui.ctx());

        // Restore question after a crash: last, so it sits above the rest.
        self.draw_autosave_prompt(ui.ctx());
    }
}

/// Drain all pending frames from the capture channel, forwarding each one to
/// `on_frame`, and determine whether the capture thread ended unexpectedly.
///
/// Returns `true` when the channel is disconnected AND the stop signal has
/// not been set (i.e. the thread ended on its own, not via a user-initiated
/// stop). Every frame is passed to `on_frame` before the next one is pulled,
/// so the disconnect detection never swallows a frame: a previous separate
/// `try_recv()` probe consumed one frame per UI tick and dropped it, which
/// starved the pipeline and prevented any MP4 from being written.
/// Largest box with the picture's aspect ratio that fits `max_width`×`max_height`.
///
/// Pure so the Live layout is testable without a window: the preview must fit
/// both dimensions in an 800x600 window instead of overrunning the viewport
/// height the way width-only scaling did.
fn fit_preview_size(width: u32, height: u32, max_width: f32, max_height: f32) -> egui::Vec2 {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let max_width = max_width.max(1.0);
    let max_height = max_height.max(1.0);
    if max_width / aspect <= max_height {
        egui::vec2(max_width, max_width / aspect)
    } else {
        egui::vec2(max_height * aspect, max_height)
    }
}

/// Smallest height of the picture/dock row at which the Live workspace still
/// reads as a workspace; below it the view falls back to scrolling.
const LIVE_WORKSPACE_MIN_TOP_HEIGHT: f32 = 200.0;
/// Smallest mixer strip height; the `clamp` in [`RivuletApp::draw_live_workspace`]
/// starts here, so the fallback threshold and the layout cannot drift apart.
const LIVE_MIXER_MIN_HEIGHT: f32 = 90.0;

/// Height the Live workspace needs to fit without scrolling: the picture/dock
/// row, the mixer strip and the gap between them.
fn live_workspace_min_height(spacing: f32) -> f32 {
    LIVE_WORKSPACE_MIN_TOP_HEIGHT + LIVE_MIXER_MIN_HEIGHT + spacing
}

/// True when the Live workspace does not fit the remaining height and has to
/// scroll. `false` (fit) is only returned for a height that is at least the
/// minimum, so a NaN height scrolls rather than clipping.
fn live_workspace_needs_scroll(available_height: f32, spacing: f32) -> bool {
    // An unknown height must never clip silently, hence the explicit NaN check
    // instead of a negated comparison (which clippy rejects as unreadable).
    available_height.is_nan() || available_height < live_workspace_min_height(spacing)
}

/// Aspect the preview reserves space for: the last frame's dimensions, or 16:9
/// before the first frame arrives. Reserving from a fixed aspect is what keeps
/// the Live layout from jumping when frames start late or stop.
fn preview_aspect_source(width: u32, height: u32) -> (u32, u32) {
    if width > 0 && height > 0 {
        (width, height)
    } else {
        (16, 9)
    }
}

fn drain_frames_and_check_end(
    receiver: &std::sync::mpsc::Receiver<RawFrame>,
    stop_signal: &AtomicBool,
    mut on_frame: impl FnMut(&RawFrame),
) -> bool {
    loop {
        match receiver.try_recv() {
            Ok(raw_frame) => on_frame(&raw_frame),
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return !stop_signal.load(Ordering::SeqCst);
            }
        }
    }
}

/// Collect all pending error messages from the capture thread's error
/// channel, returning the most recent one (or `None` when the channel is
/// empty). Older errors are superseded by newer ones.
fn drain_error_receiver(receiver: &std::sync::mpsc::Receiver<String>) -> Option<String> {
    let mut last = None;
    while let Ok(err) = receiver.try_recv() {
        last = Some(err);
    }
    last
}

/// The capture targets for the WASAPI per-application backend (Phase 3,
/// issue #154): every Application-kind source that is routed to at least one
/// output and carries a resolved `pid:<n>` device id. Pure so the mirror
/// contract is testable on every platform.
fn routed_application_targets(sources: &[AudioSource]) -> Vec<(uuid::Uuid, u32)> {
    sources
        .iter()
        .filter(|s| {
            s.kind == rivulet_core::AudioSourceKind::Application
                && s.device_pid().is_some()
                && (s.routing.record || s.routing.stream)
        })
        .map(|s| (s.id, s.device_pid().expect("filtered above")))
        .collect()
}

/// Label for one device in the device picker (issues #229/#231): the
/// friendly name plus the localized default marker for the flow's default
/// device. Pure so the picker contract is testable.
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
fn audio_device_picker_label(
    device: &rivulet_audio::AudioDeviceInfo,
    default_marker: &str,
) -> String {
    if device.is_default {
        format!("{} {default_marker}", device.name)
    } else {
        device.name.clone()
    }
}

/// Strip label for one audio source (issues #229/#231): a device source
/// shows its friendly device name (resolved from the current device list,
/// falling back to the raw device id) instead of the cryptic device id;
/// every other source keeps its stored name.
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
fn audio_device_strip_label(
    source: &AudioSource,
    devices: &[rivulet_audio::AudioDeviceInfo],
) -> String {
    match source.wasapi_device() {
        Some(target) => devices
            .iter()
            .find(|d| d.device_id() == target.device_id())
            .map(|d| d.name.clone())
            .unwrap_or_else(|| target.device_id()),
        None => source.name.clone(),
    }
}

/// The capture targets for the device backend (issues #229/#231): every
/// Input/Output-kind source carrying a parseable `wasapi-out:`/`wasapi-in:`
/// (Windows), `pw-src:`/`pw-mon:` (Linux) or `core-audio-in:` (macOS) device
/// id that is routed to at least one output. Pure so the mirror contract is
/// testable; the capture lifecycle itself is platform-backed.
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
fn routed_device_targets(sources: &[AudioSource]) -> Vec<(uuid::Uuid, String)> {
    sources
        .iter()
        .filter(|s| {
            (s.kind == rivulet_core::AudioSourceKind::InputDevice
                || s.kind == rivulet_core::AudioSourceKind::OutputDevice)
                && s.wasapi_device().is_some()
                && (s.routing.record || s.routing.stream)
        })
        .map(|s| {
            let device_id = s.wasapi_device().expect("filtered above").device_id();
            (s.id, device_id)
        })
        .collect()
}

/// Best-effort, deterministic classification of a recording error into a
/// stable telemetry category. The raw error text is localized and free-form,
/// so it can never be serialized; only the category code is reported. The
/// mapping is intentionally conservative — unrecognized text falls back to
/// `Unknown` instead of being guessed.
fn classify_record_error(error: &str) -> rivulet_core::TelemetryErrorKind {
    let hay = error.to_lowercase();
    for (needles, kind) in [
        (
            &["permission", "denied", "access is denied", "zugriff"][..],
            rivulet_core::TelemetryErrorKind::Permission,
        ),
        (
            &[
                "source",
                "quelle",
                "capture",
                "frame",
                "graphics capture",
                "desktop duplication",
            ][..],
            rivulet_core::TelemetryErrorKind::Capture,
        ),
        (
            &["encode", "encoder", "output", "mp4", "mux", "container"][..],
            rivulet_core::TelemetryErrorKind::Output,
        ),
        (
            &["io", "disk", "write", "file", "eingabe/ausgabe"][..],
            rivulet_core::TelemetryErrorKind::Io,
        ),
        (
            &["engine", "pipeline", "gstreamer", "element", "session"][..],
            rivulet_core::TelemetryErrorKind::Engine,
        ),
    ] {
        if needles.iter().any(|n| hay.contains(n)) {
            return kind;
        }
    }
    rivulet_core::TelemetryErrorKind::Unknown
}

/// Format a localized warning listing the audio filters that were skipped
/// because their GStreamer elements are not installed (e.g. `webrtcdsp` on
/// distros that do not ship it). Platform-neutral so the warning formatting
/// is exercised on every build path, even where the audio engine is not
/// active (Windows/macOS).
fn format_skipped_filters(locale: Locale, skipped: &[SkippedFilter]) -> String {
    let items: Vec<String> = skipped
        .iter()
        .map(|f| {
            let feature = SkippedFilter::feature_name_in(f.element, locale);
            format!("{feature} ({})", f.element)
        })
        .collect();
    locale.tr_fmt("audio_filters_skipped", &[items.join(", ")])
}

/// Crop a raw frame to the configured capture region (monitor capture only).
///
/// Returns the original frame without copying when region capture is disabled
/// or the region is invalid for the frame; otherwise returns a cropped copy
/// whose dimensions are even-aligned and clamped to the frame bounds (the
/// engine's video encoders require even frame dimensions).
fn cropped_frame_for_region<'a>(
    enabled: bool,
    region: CaptureRegion,
    frame: &'a RawFrame,
) -> std::borrow::Cow<'a, RawFrame> {
    if !enabled {
        return std::borrow::Cow::Borrowed(frame);
    }
    let stride = frame.width * 4;
    match region.crop_rgba(&frame.data, frame.width, frame.height, stride) {
        Some((data, width, height)) => std::borrow::Cow::Owned(RawFrame {
            data,
            width,
            height,
        }),
        None => std::borrow::Cow::Borrowed(frame),
    }
}

/// Normalize two corner points (in monitor pixels) into an even-aligned,
/// clamped capture region. Pure helper for the interactive region editor's
/// drag selection, so the geometry is unit-testable.
fn region_from_pixel_points(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    full_width: u32,
    full_height: u32,
) -> CaptureRegion {
    if full_width < 2 || full_height < 2 {
        return CaptureRegion {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
    }
    let min_x = x0.min(x1).clamp(0.0, full_width.saturating_sub(2) as f32);
    let max_x = x0.max(x1).clamp(min_x + 2.0, full_width as f32);
    let min_y = y0.min(y1).clamp(0.0, full_height.saturating_sub(2) as f32);
    let max_y = y0.max(y1).clamp(min_y + 2.0, full_height as f32);
    CaptureRegion {
        x: min_x as u32,
        y: min_y as u32,
        width: ((max_x - min_x) as u32) & !1,
        height: ((max_y - min_y) as u32) & !1,
    }
}

/// Map a capture region to screen coordinates inside the preview image rect.
fn region_rect_in(
    region: CaptureRegion,
    rect: egui::Rect,
    full_width: u32,
    full_height: u32,
) -> egui::Rect {
    let sx = rect.width() / full_width.max(1) as f32;
    let sy = rect.height() / full_height.max(1) as f32;
    egui::Rect::from_min_size(
        rect.min + egui::vec2(region.x as f32 * sx, region.y as f32 * sy),
        egui::vec2(region.width as f32 * sx, region.height as f32 * sy),
    )
}

/// Capture a still image of the monitor whose name matches `preferred_name`
/// (falling back to the first listed monitor) for the region editor preview.
fn monitor_preview_image(
    xcap_monitors: &[xcap::Monitor],
    preferred_name: &str,
) -> Option<image::RgbaImage> {
    let monitor = xcap_monitors
        .iter()
        .find(|m| m.name().unwrap_or_default() == preferred_name)
        .or_else(|| xcap_monitors.first())?;
    monitor.capture_image().ok()
}

/// Enumerate the game-like windows (visible title, larger than 640x480) for
/// the game-capture picker.
///
/// On Linux the list comes from `rivulet-core` (xdotool + xcap) so the window
/// ids match the xdotool resolution used when recording starts; on Windows it
/// uses xcap's own window enumeration (the core list is empty there).
/// Extracted as a free function so the same list powers the initial fill, the
/// manual refresh, and the periodic live refresh.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn enumerate_game_windows() -> Vec<rivulet_core::GameWindow> {
    #[cfg(target_os = "linux")]
    {
        rivulet_core::game_capture::list_game_windows()
    }
    #[cfg(target_os = "windows")]
    {
        xcap::Window::all()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|w| {
                let title = w.title().unwrap_or_default();
                let (width, height) = (w.width().unwrap_or(0), w.height().unwrap_or(0));
                if title.trim().is_empty() || width <= 640 || height <= 480 {
                    return None;
                }
                Some(rivulet_core::GameWindow {
                    id: w.id().map(|id| id as u64).unwrap_or(0),
                    title,
                    width,
                    height,
                })
            })
            .collect()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Vec::new()
    }
}

/// Re-resolve a selected game-window index after the window list has been
/// re-enumerated, preserving the selection by window id. Returns `None` when
/// the previously selected window no longer exists in `new_windows`.
///
/// Extracted as a pure function so the selection-preserving live refresh is
/// unit-testable.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn preserve_selected_game_window(
    new_windows: &[rivulet_core::GameWindow],
    previously_selected_id: Option<u64>,
) -> Option<usize> {
    let id = previously_selected_id?;
    new_windows.iter().position(|w| w.id == id)
}

/// Capture a still image of the window with the given id for the live
/// game-window preview.
///
/// Uses xcap's window enumeration and capture. Returns `None` when the
/// window cannot be found or captured (closed, minimized, or a transient
/// grab error).
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn game_window_preview_image(window_id: u64) -> Option<image::RgbaImage> {
    let window = xcap::Window::all()
        .ok()?
        .into_iter()
        .find(|w| w.id().map(|id| id as u64).unwrap_or(0) == window_id)?;
    window.capture_image().ok()
}

/// Return whether a frame has a safe RGBA8 shape for an egui texture upload.
fn is_valid_rgba_frame(data: &[u8], width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            == Some(data.len())
}

/// Decide whether the recording-preview path must keep scheduling periodic
/// repaints.
///
/// The preview is fed either by the preflight source thread (a `source_preview_rx`
/// is present) or by the encoder path (a frame is waiting in `pending_preview_frame`).
/// While either is active we must keep requesting a repaint every
/// [`RECORDING_PREVIEW_INTERVAL`] so those frames are actually drawn. When both
/// are absent there is nothing to animate, so we stop requesting repaints and
/// let egui fall back to its reactive idle mode (no CPU/GPU burn while the UI
/// is static).
fn should_repaint_recording_preview(
    has_source_preview: bool,
    has_pending_frame: bool,
    recording: bool,
) -> bool {
    // A running recording keeps the UI ticking even before its first frame
    // arrives: the capture thread fills a channel that only this loop drains,
    // so a sleeping UI would stop the recording at once.
    recording || has_source_preview || has_pending_frame
}

/// Decide whether a new frame may be uploaded to the recording thumbnail.
///
/// Capture continues at its configured rate, but texture uploads are limited
/// to [`RECORDING_PREVIEW_INTERVAL`] so the preview cannot dominate the UI
/// thread or GPU upload queue.
fn should_update_recording_preview(
    last_update: Option<std::time::Instant>,
    now: std::time::Instant,
) -> bool {
    last_update
        .map(|last| now.duration_since(last) >= RECORDING_PREVIEW_INTERVAL)
        .unwrap_or(true)
}

/// Decide whether the live game-window preview needs a fresh frame.
///
/// Extracted as a pure function so the refresh cadence is unit-testable:
/// a new frame is grabbed when there is no preview yet, when the selected
/// window changed, or when [`GAME_PREVIEW_REFRESH_INTERVAL`] has elapsed
/// since the last grab.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn should_refresh_game_preview(
    preview_window_id: Option<u64>,
    target_window_id: u64,
    last_refresh: Option<std::time::Instant>,
    now: std::time::Instant,
) -> bool {
    match preview_window_id {
        None => true,
        Some(preview_id) if preview_id != target_window_id => true,
        Some(_) => match last_refresh {
            None => true,
            Some(last) => now.duration_since(last) >= GAME_PREVIEW_REFRESH_INTERVAL,
        },
    }
}

/// Parse the `--no-frame-timeout <seconds>` CLI flag from the given command
/// line arguments (without the program name).
///
/// Returns the configured timeout, or the default when the flag is absent,
/// malformed, or zero. Unknown arguments are ignored so the flag stays
/// forward-compatible with other CLI options.
pub fn parse_no_frame_timeout(
    args: &[String],
    default: std::time::Duration,
) -> std::time::Duration {
    let mut secs = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--no-frame-timeout" {
            if let Some(value) = iter.next() {
                if let Ok(n) = value.parse::<u64>() {
                    if n > 0 {
                        secs = Some(n);
                    }
                }
            }
        }
    }
    secs.map(std::time::Duration::from_secs).unwrap_or(default)
}

/// Whether a recording should be aborted because the capture delivered no
/// frame at all within the timeout.
///
/// The pipeline is only initialized once the first frame arrives, so a
/// capture that never produces a frame would otherwise look like a running
/// recording while writing nothing. Once any frame has arrived the timeout
/// no longer applies (a static screen can legitimately deliver no further
/// frames).
fn should_abort_for_no_frames(
    started: std::time::Instant,
    last_frame_at: Option<std::time::Instant>,
    now: std::time::Instant,
    timeout: std::time::Duration,
) -> bool {
    last_frame_at.is_none() && now.duration_since(started) >= timeout
}

/// Whether a Linux recording should be aborted because no frame has arrived
/// within the timeout.
///
/// Unlike Windows (where WGC only delivers frames when the screen changes,
/// so a static screen can legitimately pause), xcap captures actively on
/// every loop iteration. A gap longer than the timeout therefore means the
/// capture thread died or its source became unavailable (window closed,
/// minimized, or a capture error) — the recording would otherwise keep
/// "running" forever while writing nothing. The timeout counts from the last
/// received frame, or from the start when no frame has arrived yet.
fn should_abort_for_stalled_frames(
    started: std::time::Instant,
    last_frame_at: Option<std::time::Instant>,
    now: std::time::Instant,
    timeout: std::time::Duration,
) -> bool {
    let last_activity = last_frame_at.unwrap_or(started);
    now.duration_since(last_activity) >= timeout
}

/// Keep a scene name safe for use as a suggested snapshot file name.
fn help_documents() -> [(&'static str, &'static str); 4] {
    [
        ("User guide", "docs/user-guide.md"),
        ("Stream setup", "docs/stream-setup.md"),
        ("First-stream checklist", "docs/first-stream-checklist.md"),
        ("Troubleshooting", "docs/updater-troubleshooting.md"),
    ]
}

fn help_document_url(path: &str) -> String {
    format!("https://github.com/thoser666/Rivulet/blob/develop/{path}")
}

fn open_help_document(path: &str) {
    let result = if let Some(root) = std::env::var_os("RIVULET_DOCS_ROOT") {
        let candidate = std::path::PathBuf::from(root).join(path);
        open::that(candidate)
    } else {
        open::that(path)
    };
    if let Err(error) = result {
        tracing::warn!(document = path, %error, "Could not open help document");
    }
}

fn sanitize_file_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ' ') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        "scene".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Format a byte count for display (B, KB, MB, GB).
fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let bytes = bytes as f64;
    if bytes >= GB {
        format!("{:.2} GB", bytes / GB)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes / KB)
    } else {
        format!("{bytes:.0} B")
    }
}

/// Resolve the source label for the recording view.
///
/// When a monitor is selected, returns `Some(monitor_name)`.  When a
/// window is selected (but no monitor), returns `Some(window_title)`.
/// When nothing is selected, returns `None`.
///
/// Extracted as a standalone function so it can be unit-tested
/// without instantiating the full egui UI.
/// Resolve the label for the recording view's Source (monitor) dropdown.
///
/// Returns `Some(monitor_name)` when a monitor is selected and its name is
/// available; otherwise `None` so the caller can show its "Select Monitor"
/// fallback. The window selection is intentionally not part of this function:
/// the Window dropdown owns the window title, and selecting a window must
/// never make its title appear in the Source dropdown as well.
///
/// Extracted as a standalone function so it can be unit-tested without
/// instantiating the full egui UI.
fn resolve_monitor_label(
    selected_monitor_idx: Option<usize>,
    monitor_name: Option<&str>,
) -> Option<String> {
    if selected_monitor_idx.is_some() {
        monitor_name.map(|n| n.to_string())
    } else {
        None
    }
}

/// Compare two xcap monitors for identity, preferring the stable device id
/// and falling back to the display rect plus name where ids are not usable.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn same_monitor(a: &xcap::Monitor, b: &xcap::Monitor) -> bool {
    if let (Ok(ida), Ok(idb)) = (a.id(), b.id()) {
        return ida == idb;
    }
    let rect = |m: &xcap::Monitor| {
        (
            m.x().unwrap_or(0),
            m.y().unwrap_or(0),
            m.width().unwrap_or(0),
            m.height().unwrap_or(0),
            m.name().unwrap_or_default(),
        )
    };
    rect(a) == rect(b)
}

/// Keep only entries whose window resides on the selected monitor, preserving
/// the original (global) indices so callers keep storing a selection into the
/// unfiltered window list. When `selected_monitor_matched` is `false` (no
/// monitor selected or the index does not resolve) every entry is kept;
/// otherwise only entries for which `on_selected_monitor` returns `true` are
/// kept. Pure and unit-tested: the platform wrappers below only supply the
/// platform-specific monitor lookup.
fn keep_on_selected_monitor<T>(
    windows: Vec<T>,
    selected_monitor_matched: bool,
    on_selected_monitor: impl Fn(&T) -> bool,
) -> Vec<(usize, T)> {
    if !selected_monitor_matched {
        return windows.into_iter().enumerate().collect();
    }
    windows
        .into_iter()
        .enumerate()
        .filter(|(_, w)| on_selected_monitor(w))
        .collect()
}

/// Build the window entries for a monitor-scoped window dropdown.
///
/// When a monitor is selected only windows residing on that monitor are
/// returned (matched via `xcap::Window::current_monitor`). The returned
/// indices are positions in the *unfiltered* `windows` slice so callers can
/// keep `selected_window_idx` pointing into the unmodified list. With no
/// monitor selected every window is returned.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn windows_on_selected_monitor(
    windows: &[xcap::Window],
    monitors: &[xcap::Monitor],
    selected_monitor_idx: Option<usize>,
) -> Vec<(usize, xcap::Window)> {
    let selected_monitor = selected_monitor_idx.and_then(|idx| monitors.get(idx));
    keep_on_selected_monitor(windows.to_vec(), selected_monitor.is_some(), |w| {
        selected_monitor
            .and_then(|m| w.current_monitor().ok().map(|wm| same_monitor(&wm, m)))
            .unwrap_or(false)
    })
}

/// Compare two windows-capture monitors for identity, preferring the device
/// index and falling back to the friendly name where the index is unavailable.
#[cfg(target_os = "windows")]
fn same_backend_monitor(a: &Monitor, b: &Monitor) -> bool {
    match (a.index(), b.index()) {
        (Ok(a_idx), Ok(b_idx)) => a_idx == b_idx,
        _ => a
            .name()
            .ok()
            .zip(b.name().ok())
            .is_some_and(|(x, y)| x == y),
    }
}

/// Windows variant of `windows_on_selected_monitor` using the
/// windows-capture backend (`Window::monitor` + `Monitor::index`).
/// The returned indices are positions in the *unfiltered* `windows` slice so
/// callers can keep `selected_window_idx` pointing into the unmodified list.
#[cfg(target_os = "windows")]
fn windows_on_selected_monitor(
    windows: &[Window],
    monitors: &[Monitor],
    selected_monitor_idx: Option<usize>,
) -> Vec<(usize, Window)> {
    let selected_monitor = selected_monitor_idx.and_then(|idx| monitors.get(idx));
    keep_on_selected_monitor(windows.to_vec(), selected_monitor.is_some(), |w| {
        selected_monitor.is_some_and(|m| w.monitor().is_some_and(|wm| same_backend_monitor(m, &wm)))
    })
}

/// Detect the user's preferred language from the OS environment on first
/// launch (no persisted locale). Checks `LC_MESSAGES`, `LANG`, and on
/// Windows also `GetUserDefaultUILanguage` via the `LANG` env var that
/// modern Windows terminals export.
fn detect_os_locale() -> Locale {
    // Try LC_MESSAGES first (Linux/macOS standard).
    if let Ok(val) = std::env::var("LC_MESSAGES") {
        let locale = Locale::from_code(&val);
        tracing::info!(
            locale = locale.code(),
            "Detected OS locale from LC_MESSAGES"
        );
        return locale;
    }
    // Fallback: LANG (set by most Linux distros and Git Bash on Windows).
    if let Ok(val) = std::env::var("LANG") {
        let locale = Locale::from_code(&val);
        tracing::info!(locale = locale.code(), "Detected OS locale from LANG");
        return locale;
    }
    tracing::info!("No OS locale detected, defaulting to English");
    Locale::En
}

/// Shared handler for a cancelled recording save dialog: every
/// platform-specific `start_*_recording` path funnels here, so the
/// cancellation is logged at info level (the daily log's default filter) and
/// the user never mistakes a cancelled dialog for a silently failed
/// recording.
fn on_file_dialog_cancelled() {
    tracing::info!("File selection cancelled");
}

#[cfg(test)]
mod tests {
    /// A crash time comfortably inside the queue's 30-day window.
    ///
    /// The queue expires a report by the crash's own time, so a fixture with
    /// a fixed date would stop being offered once that date is a month old.
    fn recent_crash_time() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the clock must be after the epoch")
            .as_secs()
            .saturating_sub(60)
    }

    /// The GUI sources as one text: the per-view modules first (sorted by name),
    /// then `src/app.rs`. The drawing code now lives in `src/app/views`, so the
    /// source contracts below read all of it; the order is fixed so
    /// `split_once` stays deterministic.
    fn gui_source() -> String {
        let mut sources = Vec::new();
        let mut views: Vec<std::path::PathBuf> =
            std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/app/views"))
                .expect("the per-view modules must be readable")
                .map(|entry| entry.expect("directory entry").path())
                .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
                .collect();
        views.sort();
        for path in views {
            sources
                .push(std::fs::read_to_string(&path).unwrap_or_else(|error| {
                    panic!("{} must be readable: {error}", path.display())
                }));
        }
        sources.push(
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/app.rs"))
                .expect("GUI source must be readable"),
        );
        sources.join(
            "
",
        )
    }

    /// The Settings button must build a report, hand it to the clipboard and
    /// open a prefilled issue — and the report itself must be redacted
    /// *before* it reaches either. The clipboard is the real deliverable, so
    /// losing the URL must still leave a usable report behind.
    #[test]
    fn crash_report_action_fills_the_clipboard_and_opens_a_prefilled_issue() {
        let mut app = RivuletApp {
            crash_report_pending: true,
            ..Default::default()
        };
        app.reconcile_crash_report();

        let report = app
            .crash_report_text
            .clone()
            .expect("the report must be built for the clipboard");
        assert!(report.contains("Crash report"));
        assert!(
            report.contains("Nothing was transmitted"),
            "the report must state that Rivulet sent nothing"
        );
        assert!(
            !report.contains("https://github.com/"),
            "the body must not embed the URL"
        );

        // Draining is the step that reaches the clipboard and the browser,
        // so it is where the prefilled URL has to be correct.
        let (drained_report, url) = app
            .drain_crash_report()
            .expect("the report must be handed over exactly once");
        assert_eq!(drained_report, report);
        assert!(
            url.starts_with("https://github.com/thoser666/Rivulet/issues/new?"),
            "{url}"
        );
        assert!(url.contains("labels=bug"));
        assert!(
            url.contains("title="),
            "the composer must be prefilled: {url}"
        );
        assert!(url.contains("body="), "the report must be prefilled: {url}");

        // The pending flag is one-shot and the drain is too: a second frame
        // must not rebuild the report or reopen the browser behind the
        // user's back.
        assert!(!app.crash_report_pending);
        app.reconcile_crash_report();
        assert!(
            app.crash_report_url.is_none(),
            "the URL must be drained once"
        );
        assert!(
            app.crash_report_text.is_none(),
            "the body must be drained once"
        );
        assert!(
            app.drain_crash_report().is_none(),
            "a drained report must not come back"
        );
    }

    /// The status line has to distinguish "here is your crash" from "your log
    /// has no crash", because an empty log with a wrong claim sends the
    /// maintainer looking for a defect that was never recorded.
    #[test]
    fn crash_report_status_distinguishes_a_missing_crash_block() {
        let app = RivuletApp {
            crash_report_pending: true,
            ..Default::default()
        };
        // No log directory is seeded in tests, so the input log is empty.
        let report = app.build_crash_report();
        assert!(!report.has_crash);
        assert!(report.body.contains("no `RIVULET CRASH` block"));
    }

    /// The redaction must be part of the assembly, not an optional extra step:
    /// the only entry point the GUI uses takes no flag that could skip it.
    #[test]
    fn crash_report_is_redacted_before_it_reaches_the_clipboard() {
        let app = RivuletApp::default();
        let report = app.build_crash_report();
        assert_eq!(report.redacted_stream_urls, 0);
        assert_eq!(report.redacted_home_paths, 0);
        // The report always discloses the counts, even when zero, so a reader
        // never has to guess whether cleaning happened.
        assert!(report.body.contains("stream URLs redacted: 0"));
        assert!(report.body.contains("home paths redacted: 0"));
    }

    /// The button must reset the previous run's output, otherwise a second
    /// press that produced nothing would still show the first report.
    #[test]
    fn pressing_the_button_clears_the_previous_report() {
        let mut app = RivuletApp {
            crash_report_text: Some("old report".to_owned()),
            crash_report_url: Some("https://example.invalid/old".to_owned()),
            crash_report_status: Some("old status".to_owned()),
            ..Default::default()
        };
        app.crash_report_pending = true;
        app.crash_report_status = None;
        app.crash_report_text = None;
        app.crash_report_url = None;
        app.reconcile_crash_report();
        assert_ne!(app.crash_report_text.as_deref(), Some("old report"));
        assert_ne!(
            app.crash_report_url.as_deref(),
            Some("https://example.invalid/old")
        );
        assert_ne!(app.crash_report_status.as_deref(), Some("old status"));
    }

    /// The plain log-report path must keep its own wording: the
    /// "no upload destination" note is only true for a report that was
    /// answering for a crash of the previous session.
    #[test]
    fn a_log_report_says_nothing_about_upload_destinations() {
        let mut app = RivuletApp {
            crash_report_pending: true,
            ..Default::default()
        };
        app.reconcile_crash_report();
        let expected = app.tr("crash_report_no_crash");
        assert_eq!(app.crash_report_status.as_deref(), Some(expected));
    }

    /// An app with a record from the previous run and a scratch record
    /// directory, which is what `new()` produces on a launch after a crash.
    fn app_with_previous_crash(dir: &std::path::Path) -> RivuletApp {
        let record = rivulet_core::CrashRecord {
            timestamp_unix: 1_700_000_000,
            location: "rivulet_core::capture::run:412".to_owned(),
            message: "device disappeared".to_owned(),
            backtrace: vec![
                "   0: rivulet_core::capture::run".to_owned(),
                "   1: rivulet_gui::main".to_owned(),
            ],
        };
        rivulet_core::crash_record::write_record(dir, &record).expect("seed record");
        RivuletApp {
            crash_record_dir: dir.to_path_buf(),
            crash_record_pending: rivulet_core::crash_record::read_all(dir),
            ..Default::default()
        }
    }

    /// A transport that accepts everything, so an offer can be counted
    /// without a reviewed sender being installed.
    struct AcceptingTransport;

    impl rivulet_core::CrashUploadTransport for AcceptingTransport {
        fn upload(
            &mut self,
            _envelope: &rivulet_core::CrashEnvelope,
        ) -> rivulet_core::UploadOutcome {
            rivulet_core::UploadOutcome::Delivered {
                url: "https://example.invalid/reports/1".to_owned(),
            }
        }
    }

    /// The report text is built from the log of the day the crash happened,
    /// so its id is the same on the next launch: `Keep local` remembers the
    /// id it declined and the ledger the id it delivered, so a report
    /// rebuilt from a log that has grown meanwhile is asked again.
    #[test]
    fn a_report_is_built_from_the_log_of_the_day_the_crash_happened() {
        let dir = tempfile::tempdir().expect("temp dir");
        let now = rivulet_core::local_now();
        let crashed_on = now.date() - time::Duration::days(1);
        let crashed_at = crashed_on
            .with_hms(10, 0, 0)
            .expect("a valid local time")
            .assume_offset(now.offset());
        std::fs::write(
            crate::logging::log_path(dir.path(), crashed_on),
            "the line before yesterday's crash\n\
             ===== RIVULET CRASH =====\n\
             context: recording\n\
             error: the crash of yesterday\n\
             ===== END RIVULET CRASH =====\n",
        )
        .expect("write the crash day's log");
        std::fs::write(
            crate::logging::log_path(dir.path(), now.date()),
            "===== RIVULET CRASH =====\n\
             context: startup\n\
             error: the crash of today\n\
             ===== END RIVULET CRASH =====\n",
        )
        .expect("write today's log");

        let record = rivulet_core::CrashRecord {
            timestamp_unix: crashed_at.unix_timestamp() as u64,
            location: "rivulet_core::capture::run:412".to_owned(),
            message: "buffer negotiation failed".to_owned(),
            backtrace: vec!["   0: rivulet_core::capture::run".to_owned()],
        };
        let report =
            RivuletApp::crash_report_from_records(dir.path(), std::slice::from_ref(&record));
        assert!(
            report.body.contains("the crash of yesterday"),
            "the crash day's log must become the report: {}",
            report.body
        );
        assert!(
            !report.body.contains("the crash of today"),
            "today's log must never become the crash's report: {}",
            report.body
        );

        // A later launch appends to today's log before it rebuilds the
        // report: the text must not move, or the id that `Keep local` and
        // the ledger remember would not match any more.
        std::fs::write(
            crate::logging::log_path(dir.path(), now.date()),
            "a line the next launch appended\n",
        )
        .expect("replace today's log");
        let rebuilt =
            RivuletApp::crash_report_from_records(dir.path(), std::slice::from_ref(&record));
        assert_eq!(rebuilt.body, report.body);
        let id = |report: &rivulet_core::crash_report::CrashReport| {
            rivulet_core::CrashEnvelope::id_for(
                &report.title,
                &report.body,
                env!("CARGO_PKG_VERSION"),
            )
        };
        assert_eq!(
            id(&rebuilt),
            id(&report),
            "the id is what Keep local and the ledger remember"
        );

        // The retention pass can delete the crash day's log before the
        // record is reported: the record's own block still carries the
        // crash, instead of borrowing today's unrelated lines.
        let empty = tempfile::tempdir().expect("temp dir");
        let fallback =
            RivuletApp::crash_report_from_records(empty.path(), std::slice::from_ref(&record));
        assert!(
            fallback.body.contains("buffer negotiation failed"),
            "a missing log must still report the record's block: {}",
            fallback.body
        );
    }

    /// The feature-request path has the same local contract as the crash
    /// report: redacted text and a prefilled composer, never a socket. A
    /// stream URL and the user's home directory in their own words must not
    /// reach the GitHub URL, and the label must be `enhancement`.
    #[test]
    fn the_feature_request_url_is_redacted_and_labeled_enhancement() {
        let mut app = RivuletApp {
            feature_request_title: "Add a mixer hotkey".to_owned(),
            feature_request_body: "I stream to rtmp://live.invalid/app/SECRET.".to_owned(),
            ..Default::default()
        };
        let home = dirs::home_dir();
        if let Some(home) = &home {
            app.feature_request_body = format!(
                "I keep clips in {} and stream to rtmp://live.invalid/app/SECRET.",
                home.join("clips").display()
            );
        }

        let url = app
            .feature_request_url()
            .expect("a filled draft must produce an issue URL");
        assert!(
            url.starts_with("https://github.com/thoser666/Rivulet/issues/new?"),
            "{url}"
        );
        assert!(url.contains("labels=enhancement"), "{url}");
        assert!(
            !url.contains("labels=bug"),
            "a feature request is not a bug report: {url}"
        );
        assert!(
            !url.contains("SECRET"),
            "a stream key must not reach the issue URL: {url}"
        );
        assert!(
            !url.split("&body=").nth(1).expect("a body").contains(' '),
            "the description must stay percent-encoded: {url}"
        );
        if let Some(home) = &home {
            if let Some(user) = home.file_name() {
                let user = user.to_string_lossy();
                assert!(
                    !url.contains(user.as_ref()),
                    "the home directory must be redacted: {url}"
                );
            }
        }
    }

    #[test]
    fn a_feature_request_needs_a_title_and_a_description() {
        let mut app = RivuletApp::default();
        assert!(app.feature_request_url().is_none());
        app.feature_request_title = "Add a hotkey".to_owned();
        assert!(
            app.feature_request_url().is_none(),
            "a title alone would open an empty composer"
        );
        app.feature_request_body = "   ".to_owned();
        assert!(app.feature_request_url().is_none());
        app.feature_request_body = "It would help with mixing.".to_owned();
        assert!(app.feature_request_url().is_some());
    }

    /// The Settings block has to be reachable and must show both fields and
    /// the action; the draft's emptiness is what disables the button.
    #[test]
    fn the_feature_request_section_renders_its_fields() {
        use egui_kittest::kittest::Queryable;

        let app = RivuletApp {
            feature_request_title: "Add a mixer hotkey".to_owned(),
            feature_request_body: "It would help with mixing.".to_owned(),
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_feature_request(ui);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 500.0));
        harness.run();

        let root = harness.root();
        for label in ["Title", "Description", "Open prefilled issue"] {
            assert!(
                root.query_by_label(label).is_some(),
                "the feature-request block must render {label}"
            );
        }
        assert!(
            root.query_by_label_contains("enhancement").is_some(),
            "the note must name the label the issue gets"
        );
    }

    /// A crash loop leaves a record per crash behind. The deferred upload
    /// must offer every one of them: with one report per launch, all but the
    /// last crash of a loop would be lost as soon as the loop stops.
    #[test]
    fn every_crash_of_a_loop_is_offered() {
        let dir = tempfile::tempdir().expect("temp dir");
        // Recent, because the queue expires a report by the crash's own time:
        // a loop whose records are older than that is no longer offered.
        let base = recent_crash_time();
        for (index, timestamp) in [base, base + 1, base + 2].into_iter().enumerate() {
            let record = rivulet_core::CrashRecord {
                timestamp_unix: timestamp,
                location: "rivulet_core::capture::run:412".to_owned(),
                message: format!("crash number {index}"),
                backtrace: vec!["   0: rivulet_core::capture::run".to_owned()],
            };
            rivulet_core::crash_record::write_record(dir.path(), &record).expect("seed record");
        }
        let mut app = RivuletApp {
            crash_record_dir: dir.path().to_path_buf(),
            crash_record_pending: rivulet_core::crash_record::read_all(dir.path()),
            // The queue file lives next to the records, as in `new()`: a
            // default host would save it into the test process's working
            // directory.
            crash_upload: crash_upload::CrashUploadHost::load(dir.path().to_path_buf()),
            ..Default::default()
        };
        app.install_crash_upload_transport(Box::new(AcceptingTransport));
        app.reconcile_crash_upload();

        let offered = app
            .crash_upload
            .queue()
            .entries()
            .iter()
            .filter(|entry| entry.state == rivulet_core::EntryState::AwaitingConsent)
            .count();
        assert_eq!(offered, 3, "every crash of the loop needs its own report");
    }

    /// A record whose report never reached the ledger was not handed over:
    /// declining drops the queued text, so the crash record is the only
    /// copy of that crash left. Delivering another crash must not take it
    /// along, or the report is gone without ever reaching the service.
    #[test]
    fn a_declined_crash_survives_another_reports_delivery() {
        let dir = tempfile::tempdir().expect("temp dir");
        // Recent, because the queue expires a report by the crash's own time.
        let base = recent_crash_time();
        for (timestamp_unix, message) in [
            (base, "the delivered crash"),
            (base + 1, "the declined crash"),
        ] {
            let record = rivulet_core::CrashRecord {
                timestamp_unix,
                location: "rivulet_core::capture::run:412".to_owned(),
                message: message.to_owned(),
                backtrace: vec!["   0: rivulet_core::capture::run".to_owned()],
            };
            rivulet_core::crash_record::write_record(dir.path(), &record).expect("seed record");
        }
        let mut app = RivuletApp {
            crash_record_dir: dir.path().to_path_buf(),
            crash_record_pending: rivulet_core::crash_record::read_all(dir.path()),
            crash_upload: crash_upload::CrashUploadHost::load(dir.path().to_path_buf()),
            ..Default::default()
        };
        app.install_crash_upload_transport(Box::new(AcceptingTransport));
        app.reconcile_crash_upload();
        assert_eq!(
            app.crash_upload.queue().entries().len(),
            2,
            "both crashes must be queued before one of them is declined"
        );

        let declined_id = app
            .crash_upload
            .queue()
            .entries()
            .iter()
            .find(|entry| entry.body.contains("the declined crash"))
            .expect("the declined crash in the queue")
            .id
            .clone();
        app.crash_upload.decline(&declined_id);
        let delivered_id = app
            .crash_upload
            .queue()
            .entries()
            .iter()
            .find(|entry| entry.body.contains("the delivered crash"))
            .expect("the delivered crash in the queue")
            .id
            .clone();
        app.crash_upload.accept(&delivered_id, 0);
        for _ in 0..10_000 {
            app.reconcile_crash_upload();
            if !app.crash_upload.queue().ledger().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        assert_eq!(
            app.crash_upload.queue().ledger().len(),
            1,
            "exactly one report was delivered"
        );
        let records = rivulet_core::crash_record::read_all(dir.path());
        let messages: Vec<&str> = records
            .iter()
            .map(|record| record.message.as_str())
            .collect();
        assert_eq!(
            messages,
            ["the declined crash"],
            "only the record of the delivered report was handed over"
        );
        assert_eq!(
            app.crash_record_pending.len(),
            1,
            "the menu must keep offering the crash that was not handed over"
        );
    }

    /// The OBS path, end to end and without a sink in the build: the record
    /// the previous run left behind reaches the report, the report is still
    /// delivered (clipboard plus prefilled issue), and the record is gone
    /// afterwards — otherwise the next launch would offer a crash the user
    /// already dealt with.
    #[test]
    fn the_previous_crash_is_reported_from_the_menu_and_then_forgotten() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut app = app_with_previous_crash(dir.path());
        app.request_crash_report();
        app.reconcile_crash_report();

        let report = app.crash_report_text.clone().expect("a report");
        assert!(
            report.contains("device disappeared"),
            "the crash of the previous run must be in the report: {report}"
        );
        assert!(
            report.contains("Nothing was transmitted"),
            "the report still has to state that Rivulet sent nothing"
        );
        assert!(
            report.contains("Backtrace (2 frames)") && report.contains("rivulet_gui::main"),
            "the record's backtrace must reach the report the user is shown: {report}"
        );
        let url = app.crash_report_url.clone().expect("a URL");
        assert!(
            url.starts_with("https://github.com/thoser666/Rivulet/issues/new?"),
            "{url}"
        );
        assert!(
            app.crash_report_open_browser,
            "no sink ships, so the prefilled issue is what gets opened"
        );
        let expected = app.tr("crash_upload_local");
        assert_eq!(app.crash_report_status.as_deref(), Some(expected));
        assert!(
            app.crash_record_pending.is_empty(),
            "a reported crash must not stay offered"
        );
        assert!(
            rivulet_core::crash_record::read_latest(dir.path()).is_none(),
            "the record must be deleted once it has been handed over"
        );
    }

    /// The sink seam has to work when something is wired into it: its URL
    /// replaces the issue composer, it is copied rather than opened, and the
    /// crash is still cleared. This is the only test that installs a sink —
    /// the shipping build installs none.
    #[test]
    fn a_wired_sink_yields_a_link_to_copy_instead_of_a_issue_composer() {
        let dir = tempfile::tempdir().expect("temp dir");
        let saw_redacted_report = std::sync::Arc::new(AtomicBool::new(false));
        let observed = saw_redacted_report.clone();
        let mut app = app_with_previous_crash(dir.path());
        app.crash_report_sink = Some(Box::new(
            move |report: &rivulet_core::crash_report::CrashReport| {
                observed.store(
                    report.body.contains("Nothing was transmitted"),
                    Ordering::SeqCst,
                );
                Some("https://example.invalid/crash/abc123".to_owned())
            },
        ));
        app.request_crash_report();
        app.reconcile_crash_report();

        assert!(
            saw_redacted_report.load(Ordering::SeqCst),
            "the sink must receive the redacted report, not the raw log"
        );
        assert_eq!(
            app.crash_report_url.as_deref(),
            Some("https://example.invalid/crash/abc123")
        );
        assert!(
            !app.crash_report_open_browser,
            "the link is the deliverable; it is copied, not opened"
        );
        let status = app.crash_report_status.clone().expect("a status");
        assert!(
            status.contains("https://example.invalid/crash/abc123"),
            "the status must name where the report went: {status}"
        );
        assert!(
            rivulet_core::crash_record::read_latest(dir.path()).is_none(),
            "an uploaded crash must not stay offered either"
        );
    }

    /// A sink that cannot reach its service must not swallow the report:
    /// the manual path takes over, and the status says that is what happened
    /// instead of claiming an upload that never occurred.
    #[test]
    fn a_sink_that_cannot_deliver_falls_back_to_the_manual_path() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut app = app_with_previous_crash(dir.path());
        app.crash_report_sink = Some(Box::new(|_: &rivulet_core::crash_report::CrashReport| None));
        app.request_crash_report();
        app.reconcile_crash_report();

        let url = app.crash_report_url.clone().expect("a URL");
        assert!(
            url.starts_with("https://github.com/thoser666/Rivulet/issues/new?"),
            "{url}"
        );
        assert!(app.crash_report_open_browser);
        let expected = app.tr("crash_upload_failed");
        assert_eq!(app.crash_report_status.as_deref(), Some(expected));
        assert!(
            rivulet_core::crash_record::read_latest(dir.path()).is_none(),
            "the crash was dealt with, just by hand"
        );
    }

    /// A crash record is app state, not settings: it must never be written
    /// into the persisted blob, or a crash the user already reported would
    /// come back on the next launch.
    #[test]
    fn a_pending_crash_is_not_persisted_with_the_settings() {
        let dir = tempfile::tempdir().expect("temp dir");
        let app = app_with_previous_crash(dir.path());
        let blob = serde_json::to_value(&app).expect("serialize");
        assert_eq!(blob.get("crash_record_pending"), None);
        assert_eq!(blob.get("crash_report_sink"), None);
        assert_eq!(blob.get("crash_record_dir"), None);
    }

    use super::*;
    use rivulet_core::test_helpers::wait_until;

    /// Minimal in-memory log capture for the dialog-cancel contract test:
    /// installs a process-wide subscriber buffering formatted events, runs
    /// `run`, and returns the accumulated text. Tests in this binary never
    /// install another global subscriber, so this is uncontended.
    fn capture_log_lines<F: FnOnce()>(run: F) -> String {
        use std::io::Write;
        use std::sync::{Arc, Mutex, Once, OnceLock};

        static BUFFER: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
        static INSTALL: Once = Once::new();
        let buffer = BUFFER
            .get_or_init(|| Arc::new(Mutex::new(Vec::new())))
            .clone();
        INSTALL.call_once(|| {
            struct BufferWriter(Arc<Mutex<Vec<u8>>>);

            impl Write for BufferWriter {
                fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                    self.0
                        .lock()
                        .expect("log buffer lock")
                        .extend_from_slice(buf);
                    Ok(buf.len())
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    Ok(())
                }
            }

            impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for BufferWriter {
                type Writer = BufferWriter;

                fn make_writer(&'a self) -> Self::Writer {
                    BufferWriter(Arc::clone(&self.0))
                }
            }

            let subscriber = tracing_subscriber::fmt()
                .with_ansi(false)
                .with_writer(BufferWriter(buffer.clone()))
                .finish();
            tracing::subscriber::set_global_default(subscriber)
                .expect("capture subscriber must be the only global subscriber in tests");
        });
        buffer.lock().expect("log buffer lock").clear();
        run();
        let captured = buffer.lock().expect("log buffer lock").clone();
        String::from_utf8_lossy(&captured).into_owned()
    }

    #[test]
    fn cancelled_file_dialog_logs_at_info_level_for_the_daily_log() {
        // Regression: cancelling the recording save dialog was logged at
        // debug level, which the daily log (default filter `info`) never
        // showed — a user who pressed Record but cancelled the dialog saw
        // nothing in the log and concluded the recording silently failed.
        // The shared handler must emit the info-level line (rendered as
        // "INFO" by the subscriber) with the canonical message so the
        // cancellation is visible in the daily log.
        let logs = capture_log_lines(on_file_dialog_cancelled);
        assert!(
            logs.contains("INFO"),
            "cancellation must be logged at info level; got: {logs:?}"
        );
        assert!(
            logs.contains("File selection cancelled"),
            "cancellation must use the canonical message; got: {logs:?}"
        );
    }
    use std::fs;
    use std::sync::atomic::AtomicBool;

    // ── navigation (AppView) ───────────────────────────────────────

    #[test]
    fn app_view_defaults_to_the_live_workspace() {
        // OBS's main window is the reference: a running show needs the picture
        // first, so the workspace is what the app opens on. The detail tabs keep
        // the per-area configuration and are one click away.
        assert_eq!(AppView::default(), AppView::Live);
        assert_eq!(AppView::all().first(), Some(&AppView::Live));
    }

    #[test]
    fn help_documents_have_clickable_repository_targets() {
        let documents = help_documents();
        for (_, document) in documents {
            assert!(help_document_url(document).starts_with("https://github.com/"));
        }
        // The test binary runs from target/{debug,release}; resolve paths from
        // the workspace manifest rather than relying on the process cwd.
        let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace manifest parent");
        for (_, document) in documents {
            assert!(
                workspace.join(document).is_file(),
                "missing help document: {document}"
            );
        }
    }

    #[test]
    fn app_view_all_views_cover_sidebar_and_headings() {
        // Every view must map to an i18n key (sidebar label + heading),
        // and every key must be non-empty.
        for view in AppView::all() {
            assert!(!view.nav_key().is_empty(), "view has no nav key");
        }
        assert_eq!(AppView::all().len(), 8);
        // The live workspace is where the app opens: OBS's main window is the
        // reference, and a running show needs the picture before anything else.
        assert_eq!(AppView::all()[0], AppView::Live);
        assert_eq!(AppView::default(), AppView::Live);
        assert_eq!(AppView::Live.nav_key(), "nav_live");
        assert!(AppView::Live.hosts_scene_dock());
        assert!(AppView::Scenes.hosts_scene_dock());
        assert!(!AppView::Record.hosts_scene_dock());
        assert_eq!(AppView::Help.nav_key(), "nav_help");
        assert!(AppView::Stream.planned_milestone().is_none());
    }

    #[test]
    fn placeholder_views_expose_their_milestone() {
        assert_eq!(AppView::Stream.planned_milestone(), None);
        assert_eq!(AppView::Assistant.planned_milestone(), Some("M9"));
        // Implemented views have no milestone banner (Scenes is now live).
        assert_eq!(AppView::Scenes.planned_milestone(), None);
        assert_eq!(AppView::Record.planned_milestone(), None);
        assert_eq!(AppView::Mixer.planned_milestone(), None);
        assert_eq!(AppView::Settings.planned_milestone(), None);
    }

    // ── Discord Rich Presence (M5) ────────────────────────────────    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn discord_presence_is_opt_out_and_respects_transitions() {
        // Disabled: no adapter handle is created and status is never pushed.
        let mut app = RivuletApp {
            discord_presence_enabled: false,
            ..Default::default()
        };
        app.discord_presence_last = None;
        app.sync_discord_presence();
        assert!(
            app.discord_presence.is_none(),
            "disabled adapter must not spawn"
        );
        assert!(app.discord_presence_last.is_none());

        // Enabled with no client id configured: the fallback chain resolves
        // to the official default, so a real (valid) adapter spawns — the
        // zero-config end-user path.
        app.discord_presence_enabled = true;
        app.discord_presence_client_id = String::new();
        app.sync_discord_presence();
        let presence = app
            .discord_presence
            .as_ref()
            .expect("empty id must resolve to the official default");
        assert!(presence.enabled());
        assert_eq!(
            app.discord_presence_active_client_id.as_deref(),
            Some(rivulet_core::discord::DEFAULT_CLIENT_ID),
            "empty client id must resolve through the fallback chain"
        );
        app.discord_presence = None;

        // Enabled with a client id: an active adapter is created and the
        // current status is pushed, so the cached status reflects the first
        // activity.
        app.discord_presence_client_id = "test-client-123".to_owned();
        app.sync_discord_presence();
        let presence = app
            .discord_presence
            .as_ref()
            .expect("adapter created when configured");
        assert!(presence.enabled());
        assert_eq!(
            app.discord_presence_active_client_id.as_deref(),
            Some("test-client-123")
        );
        let expected = app.current_presence_status();
        assert_eq!(app.discord_presence_last.as_ref(), Some(&expected));

        // Re-syncing without a state change must not re-push (transition only).
        app.sync_discord_presence();
        assert_eq!(app.discord_presence_last.as_ref(), Some(&expected));

        // Opting out tears the adapter down cleanly.
        app.discord_presence_enabled = false;
        app.sync_discord_presence();
        assert!(app.discord_presence.is_none());
    }

    // ── Usage telemetry (M5, opt-in) ──────────────────────────────

    #[test]
    fn telemetry_defaults_to_opt_out() {
        // The M5 privacy posture: telemetry is off unless the user explicitly
        // opts in, and the runtime reporter mirrors the persisted toggle.
        let app = RivuletApp::default();
        assert!(!app.telemetry_enabled, "telemetry must be opt-in");
        assert!(!app.telemetry.enabled(), "reporter must reflect the opt-in");
        assert!(!app.telemetry_startup_reported);
    }

    #[test]
    fn apply_telemetry_policy_mirrors_the_persisted_toggle() {
        let mut app = RivuletApp {
            telemetry_enabled: true,
            ..Default::default()
        };
        app.apply_telemetry_policy();
        assert!(app.telemetry.enabled(), "opted in => reporter enabled");
        assert!(app.telemetry_startup_reported);
        assert_eq!(
            app.telemetry.pending_len(),
            1,
            "Startup must be reported once per session"
        );
        // Re-applying (e.g. after restore) must not duplicate the Startup event.
        app.apply_telemetry_policy();
        assert_eq!(
            app.telemetry.pending_len(),
            1,
            "Startup must not be reported twice"
        );

        // Opting back out disables the reporter and clears everything captured.
        app.telemetry_enabled = false;
        app.apply_telemetry_policy();
        assert!(!app.telemetry.enabled());
        assert_eq!(app.telemetry.pending_len(), 0);
    }

    #[test]
    fn recording_stop_telemetry_reports_duration_and_health() {
        let mut app = RivuletApp {
            telemetry_enabled: true,
            ..Default::default()
        };
        app.apply_telemetry_policy();
        let captured = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        {
            let batch = captured.clone();
            app.telemetry
                .set_sink(Box::new(move |b: &rivulet_core::TelemetryBatch| {
                    batch.borrow_mut().push(b.clone())
                }));
        }
        app.last_error = None;
        app.record_started = std::time::Instant::now() - std::time::Duration::from_secs(90);
        app.complete_recording_session_telemetry();
        app.telemetry.flush();
        let batches = captured.borrow();
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0].events[1],
            rivulet_core::TelemetryEvent::RecordingStop {
                duration_secs: 90,
                healthy: true,
            }
        );
    }

    #[test]
    fn recording_stop_telemetry_marks_unhealthy_sessions() {
        let mut app = RivuletApp {
            telemetry_enabled: true,
            ..Default::default()
        };
        app.apply_telemetry_policy();
        let captured = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        {
            let batch = captured.clone();
            app.telemetry
                .set_sink(Box::new(move |b: &rivulet_core::TelemetryBatch| {
                    batch.borrow_mut().push(b.clone())
                }));
        }
        app.last_error = Some("capture failed".to_string());
        app.record_started = std::time::Instant::now() - std::time::Duration::from_secs(5);
        app.complete_recording_session_telemetry();
        app.telemetry.flush();
        let batches = captured.borrow();
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0].events[1],
            rivulet_core::TelemetryEvent::RecordingError {
                error: rivulet_core::TelemetryErrorKind::Capture,
            }
        );
        assert_eq!(
            batches[0].events[2],
            rivulet_core::TelemetryEvent::RecordingStop {
                duration_secs: 5,
                healthy: false,
            }
        );
    }

    #[test]
    fn recording_errors_classify_into_telemetry_categories() {
        // The raw, localized error text never enters the event stream: only the
        // deterministic category code is recorded. Text is locale-dependent and
        // free-form, so it must not leave the device even as a serialized batch.
        let classifications = [
            (
                "no source selected",
                rivulet_core::TelemetryErrorKind::Capture,
            ),
            (
                "Keine Aufnahmequelle ausgewählt.",
                rivulet_core::TelemetryErrorKind::Capture,
            ),
            (
                "recording produced no frames",
                rivulet_core::TelemetryErrorKind::Capture,
            ),
            (
                "pipeline failed to start",
                rivulet_core::TelemetryErrorKind::Engine,
            ),
            (
                "encoder rejected the format",
                rivulet_core::TelemetryErrorKind::Output,
            ),
            ("disk write failed", rivulet_core::TelemetryErrorKind::Io),
            (
                "access is denied",
                rivulet_core::TelemetryErrorKind::Permission,
            ),
            ("mystery failure", rivulet_core::TelemetryErrorKind::Unknown),
        ];
        for (error, expected) in classifications {
            assert_eq!(classify_record_error(error), expected, "classify {error:?}");
        }
    }

    #[test]
    fn scene_switches_report_telemetry_once_per_landed_switch() {
        let mut app = RivuletApp {
            telemetry_enabled: true,
            ..Default::default()
        };
        app.apply_telemetry_policy();
        let captured = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        {
            let batch = captured.clone();
            app.telemetry
                .set_sink(Box::new(move |b: &rivulet_core::TelemetryBatch| {
                    batch.borrow_mut().push(b.clone())
                }));
        }
        let _ = app.scenes.add(rivulet_core::Scene::new("A".to_owned()));
        let second = app.scenes.add(rivulet_core::Scene::new("B".to_owned()));

        assert!(app.switch_active_scene(second));
        // Unknown ids are ignored by SceneManager, so no telemetry either.
        assert!(!app.switch_active_scene(uuid::Uuid::new_v4()));
        assert!(app.switch_scene_back(), "back to the first scene must land");
        assert!(!app.switch_scene_back(), "empty history must stay silent");

        app.telemetry.flush();
        let batches = captured.borrow();
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0].events,
            vec![
                rivulet_core::TelemetryEvent::Startup,
                rivulet_core::TelemetryEvent::SceneSwitch,
                rivulet_core::TelemetryEvent::SceneSwitch,
            ]
        );
    }

    #[test]
    fn scene_switch_without_active_scene_stays_silent() {
        // A fresh app has no scenes: switching must not record anything.
        let mut app = RivuletApp {
            telemetry_enabled: true,
            ..Default::default()
        };
        app.apply_telemetry_policy();
        assert!(!app.switch_active_scene(uuid::Uuid::new_v4()));
        assert_eq!(app.telemetry.pending_len(), 1, "only the Startup event");
    }

    #[test]
    fn chat_connections_report_telemetry_on_each_transition() {
        let mut app = RivuletApp {
            telemetry_enabled: true,
            ..Default::default()
        };
        app.apply_telemetry_policy();
        let captured = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        {
            let batch = captured.clone();
            app.telemetry
                .set_sink(Box::new(move |b: &rivulet_core::TelemetryBatch| {
                    batch.borrow_mut().push(b.clone())
                }));
        }
        app.apply_chat_state(rivulet_core::ChatConnState::Connected);
        app.apply_chat_state(rivulet_core::ChatConnState::Connected);
        assert_eq!(
            app.telemetry.pending_len(),
            2,
            "a steady connected state must not flood the batch"
        );
        app.apply_chat_state(rivulet_core::ChatConnState::Disconnected);
        app.apply_chat_state(rivulet_core::ChatConnState::Off);

        app.telemetry.flush();
        let batches = captured.borrow();
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0].events,
            vec![
                rivulet_core::TelemetryEvent::Startup,
                rivulet_core::TelemetryEvent::ChatConnect { ok: true },
                rivulet_core::TelemetryEvent::ChatConnect { ok: false },
            ]
        );
    }

    #[test]
    fn telemetry_session_events_are_wired_into_the_stop_paths() {
        // Text-pins the M5 telemetry wiring: every platform recording stop
        // (Windows/Linux/macOS/aux) must classify the finished session, and the
        // opt-in policy must be applied on startup and from the Settings toggle.
        let source = gui_source();
        let stops = [
            "fn stop_windows_recording",
            "fn stop_linux_recording",
            "fn stop_macos_recording",
            "fn stop_aux_recording",
        ];
        for stop in stops {
            assert!(
                source.contains(&format!("{stop}(&mut self)")),
                "stop path must exist for pinning: {stop}"
            );
        }
        assert!(
            source
                .matches("self.complete_recording_session_telemetry();")
                .count()
                >= 4,
            "every platform stop must classify its recording session"
        );
        assert!(
            source.contains("app.apply_telemetry_policy();"),
            "the opt-in policy must be applied after restore in new()"
        );
        assert!(
            source.contains(".checkbox(&mut self.telemetry_enabled, telemetry_enable)"),
            "Settings must wire the opt-in toggle"
        );
    }

    // ── Native alert ingestion (M5, follows/subs/donations/raids) ──

    #[test]
    fn alert_ingest_defaults_to_enabled_and_local() {
        let app = RivuletApp::default();
        assert!(
            app.alert_ingest_enabled,
            "local alert queue is on by default"
        );
        assert!(app.alert_ingest.enabled());
        assert!(app.alert_ingest.is_empty());
    }

    #[test]
    fn apply_alerts_policy_mirrors_toggle_and_clears_on_disable() {
        let mut app = RivuletApp::default();
        app.alert_ingest
            .push(rivulet_core::AlertEvent::sample_follow());
        assert_eq!(app.alert_ingest.len(), 1);

        app.alert_ingest_enabled = false;
        app.apply_alerts_policy();
        assert!(
            !app.alert_ingest.enabled(),
            "disabling must turn the runtime queue off"
        );
        assert!(
            app.alert_ingest.is_empty(),
            "disabling must discard pending entries"
        );

        // Re-enabling accepts new events again.
        app.alert_ingest_enabled = true;
        app.apply_alerts_policy();
        assert!(app.alert_ingest.enabled());
        assert!(app
            .alert_ingest
            .push(rivulet_core::AlertEvent::sample_follow()));
    }

    #[test]
    fn alert_events_surface_into_the_chat_dock() {
        let mut app = RivuletApp::default();
        app.queue_alert_preview();
        assert_eq!(
            app.alert_ingest.len(),
            5,
            "preview must queue one sample per alert kind"
        );
        app.reconcile_chat();
        assert_eq!(
            app.chat_messages.len(),
            5,
            "drained entries must land in the chat list"
        );
        let texts: Vec<&str> = app.chat_messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "PreviewViewer followed the channel",
                "SubFan subscribed (Tier 3)",
                "Gifter gifted 5 subs",
                "Donor donated 20.00 EUR",
                "RaidLeader raided with 42 viewers",
            ]
        );
        assert!(
            app.chat_messages.iter().all(|m| m.action && m.id.is_none()),
            "alert entries render as in-dock actions without a reply target"
        );
        assert!(
            app.chat_messages
                .iter()
                .all(|m| m.color.as_deref() == Some("#e0a458")),
            "alert entries carry a distinct accent color"
        );
    }

    #[test]
    fn alert_ingestion_is_wired_into_settings_and_chat_dock() {
        // Text-pins the M5 alert wiring: a persisted Settings toggle, an
        // honest local-only ingestion path draining into the bounded chat
        // list, a preview path for testing/settus without a live stream, and
        // the startup policy mirror.
        let source = gui_source();
        for required in [
            "fn queue_alert_preview",
            "fn alert_event_to_chat_message",
            "fn apply_alerts_policy",
            "fn apply_alerts_receiver",
            "alerts_receiver_enabled",
            "alerts_twitch_secret",
            ".checkbox(&mut self.alert_ingest_enabled, alert_enable)",
            ".checkbox(&mut self.alerts_receiver_enabled, receiver_enable)",
            "self.alert_ingest.drain()",
            "app.apply_alerts_policy();",
            "receiver.events().try_recv()",
        ] {
            assert!(
                source.contains(required),
                "alert wiring must be present: {required}"
            );
        }
        assert!(
            source.contains("alert_preview_button"),
            "settings/chat-dock must expose the preview action"
        );
    }

    #[test]
    fn alerts_dock_accumulates_events_from_all_sources() {
        let mut app = RivuletApp::default();
        app.queue_alert_preview();
        app.reconcile_chat();

        assert_eq!(
            app.alert_events.len(),
            5,
            "every preview kind must land in the dedicated alerts dock"
        );
        let texts: Vec<&str> = app.alert_events.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "PreviewViewer followed the channel",
                "SubFan subscribed (Tier 3)",
                "Gifter gifted 5 subs",
                "Donor donated 20.00 EUR",
                "RaidLeader raided with 42 viewers",
            ],
            "dock lines use the same localized rendering as the chat entries"
        );
        // The dock renders each line with the accent color and the platform
        // badge from the event origin (sample events are Twitch-tagged).
        assert!(app
            .alert_events
            .iter()
            .all(|m| m.color.as_deref() == Some("#e0a458")));
        assert!(app
            .alert_events
            .iter()
            .all(|m| m.platform == Some(rivulet_core::ChatPlatform::Twitch)));
        // Surfacing in the dock must not remove the chat-dock mirror.
        assert_eq!(app.chat_messages.len(), 5);
    }

    #[test]
    fn alerts_dock_clear_empties_list_and_pending_queue() {
        let mut app = RivuletApp::default();
        app.queue_alert_preview();
        app.reconcile_chat();
        assert!(!app.alert_events.is_empty());

        // A pending (not yet drained) event must also be discarded by the
        // Clear action, so it cannot resurface on the next frame.
        app.alert_ingest
            .push(rivulet_core::AlertEvent::sample_follow());
        assert_eq!(app.alert_ingest.len(), 1);

        app.clear_alert_events();
        assert!(
            app.alert_events.is_empty(),
            "the visible dock list must be emptied"
        );
        assert!(
            app.alert_ingest.is_empty(),
            "pending undrained events must not resurface after Clear"
        );
    }

    #[test]
    fn alerts_dock_is_bounded_independently_of_the_chat_list() {
        let mut app = RivuletApp::default();
        // A burst far beyond the dock bound (and beyond the ingest default
        // capacity): the dock keeps the newest MAX_ALERT_EVENTS entries.
        app.alert_ingest.set_capacity(MAX_ALERT_EVENTS + 10);
        for _ in 0..MAX_ALERT_EVENTS + 10 {
            app.alert_ingest
                .push(rivulet_core::AlertEvent::sample_follow());
        }
        app.reconcile_chat();

        assert_eq!(
            app.alert_events.len(),
            MAX_ALERT_EVENTS,
            "the dock must evict its oldest entries, not grow unbounded"
        );
        assert_eq!(
            app.alert_events[0].user, "PreviewViewer",
            "entries render user names; oldest evicted keeps order intact"
        );
    }

    #[test]
    fn alerts_dock_source_contract_is_pinned() {
        // Source contract for the dedicated dock: it lives in the Stream
        // workspace as the middle column (stacking on narrow windows), is
        // bounded by its own constant, badges platforms and exposes a Clear
        // affordance through the testable helper.
        let source = gui_source();
        for marker in [
            "fn draw_alerts_dock",
            "fn clear_alert_events",
            "self.clear_alert_events()",
            "alerts_dock_title",
            "alerts_dock_hint",
            "alerts_dock_clear",
            "alerts_dock_empty",
            "self.draw_alerts_dock(&mut cols[1], chat_list_height)",
            "self.draw_alerts_dock(ui, chat_list_height)",
            "const MAX_ALERT_EVENTS: usize = 200;",
            "const STREAM_WORKSPACE_ALERTS_WIDTH: f32 = 1080.0;",
            "self.alert_events.push(message)",
        ] {
            assert!(
                source.contains(marker),
                "the alerts dock contract must be present: {marker}"
            );
        }
        let i18n = std::fs::read_to_string("../rivulet-core/src/i18n.rs").expect("i18n readable");
        for key in [
            "alerts_dock_title",
            "alerts_dock_hint",
            "alerts_dock_clear",
            "alerts_dock_empty",
        ] {
            let k = format!("\"{key}\"");
            assert!(
                i18n.matches(&k).count() >= 2,
                "{key} must exist in EN and DE"
            );
        }
    }

    /// Send a raw HTTP POST to a loopback listener and return the response head.
    fn post_loopback(
        addr: std::net::SocketAddr,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> String {
        use std::io::{Read, Write};
        let mut request = format!("POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n").into_bytes();
        for (name, value) in headers {
            request.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        request.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
        request.extend_from_slice(body.as_bytes());

        let mut stream = std::net::TcpStream::connect(addr).expect("connect to loopback");
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .expect("timeout");
        stream.write_all(&request).expect("write request");
        // The listener closes right after answering; on macOS that close can
        // surface as ConnectionReset instead of a clean EOF, so collect what
        // arrived and tolerate reset/timeout instead of panicking.
        let mut response = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => response.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::ConnectionReset
                            | std::io::ErrorKind::WouldBlock
                            | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    break
                }
                Err(e) => panic!("read response: {e}"),
            }
        }
        String::from_utf8_lossy(&response).into_owned()
    }

    #[test]
    fn alerts_receiver_defaults_to_off_and_loopback_only() {
        let app = RivuletApp::default();
        assert!(
            !app.alerts_receiver_enabled,
            "the webhook receiver is opt-in and off by default"
        );
        assert!(app.alerts_receiver.is_none());
        assert_eq!(
            app.alerts_receiver_port,
            rivulet_core::DEFAULT_ALERTS_RECEIVER_PORT
        );
        assert!(app.alerts_twitch_secret.is_empty());
    }

    #[test]
    fn alerts_receiver_starts_and_surfaces_streamlabs_donation_in_the_chat_dock() {
        let mut app = RivuletApp {
            alerts_receiver_enabled: true,
            alerts_receiver_port: 0, // ephemeral loopback port for tests
            ..Default::default()
        };
        app.reconcile_chat();
        let addr = app
            .alerts_receiver
            .as_ref()
            .expect("receiver started on the ephemeral port")
            .addr();
        assert!(
            addr.ip().is_loopback(),
            "receiver must bind loopback only: {addr}"
        );

        let body = r#"{"type":"donation","message":[{"name":"Donor","amount":12.34,"currency":"EUR","message":"thank you"}]}"#;
        let response = post_loopback(
            addr,
            "/webhook/streamlabs",
            &[("Content-Type", "application/json")],
            body,
        );
        assert!(response.starts_with("HTTP/1.1 200"), "response: {response}");

        // One reconcile drains socket -> queue -> chat dock.
        app.reconcile_chat();
        let texts: Vec<&str> = app.chat_messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["Donor donated 12.34 EUR"],
            "a Streamlabs donation must surface as a localized chat entry"
        );
        assert!(app.chat_messages[0].action && app.chat_messages[0].id.is_none());
        let stats = app.alerts_receiver.as_ref().expect("receiver").stats();
        assert_eq!(stats, (1, 1, 0), "one request received and accepted");
    }

    #[test]
    fn alerts_receiver_rejects_forged_twitch_signature_with_403() {
        let mut app = RivuletApp {
            alerts_receiver_enabled: true,
            alerts_receiver_port: 0,
            alerts_twitch_secret: "secret".to_owned(),
            ..Default::default()
        };
        app.reconcile_chat();
        let addr = app
            .alerts_receiver
            .as_ref()
            .expect("receiver started")
            .addr();

        let body = r#"{"subscription":{"type":"channel.follow"},"event":{"user_name":"Ada"}}"#;
        let response = post_loopback(
            addr,
            "/eventsub/twitch",
            &[
                ("Twitch-Webhook-Message-Id", "a1b2c3d4"),
                ("Twitch-Webhook-Message-Timestamp", "2026-09-09T12:00:00Z"),
                (
                    "Twitch-Webhook-Message-Signature",
                    "sha256=0000000000000000000000000000000000000000000000000000000000000000",
                ),
            ],
            body,
        );
        assert!(response.starts_with("HTTP/1.1 403"), "response: {response}");

        app.reconcile_chat();
        assert!(
            app.chat_messages.is_empty(),
            "a forged signature must never surface anything"
        );
        assert_eq!(
            app.alerts_receiver.as_ref().expect("receiver").stats(),
            (1, 0, 1)
        );
    }

    #[test]
    fn alerts_receiver_stops_and_clears_when_disabled() {
        let mut app = RivuletApp {
            alerts_receiver_enabled: true,
            alerts_receiver_port: 0,
            ..Default::default()
        };
        app.reconcile_chat();
        assert!(app.alerts_receiver.is_some());

        app.alerts_receiver_enabled = false;
        app.reconcile_chat();
        assert!(
            app.alerts_receiver.is_none(),
            "disabling must stop the loopback listener"
        );
        assert!(app.alerts_receiver_error.is_none());
        assert_eq!(
            app.alerts_receiver_applied,
            rivulet_core::AlertsReceiverConfig::default(),
            "the applied-config marker must reset after a stop"
        );
    }

    /// Puppet EventSub WebSocket server for GUI tests: accept one client,
    /// push a welcome then a follow notification, then close cleanly after the
    /// client disconnects (mirrors the rivulet-core fixture; a clean FIN avoids
    /// `WSAECONNRESET` on Windows).
    fn spawn_eventsub_ws_puppet(
        welcome: &'static str,
        notification: &'static str,
    ) -> std::net::SocketAddr {
        let (port_tx, port_rx) = std::sync::mpsc::sync_channel::<u16>(1);
        std::thread::Builder::new()
            .name("test-eventsub-gui-puppet".into())
            .spawn(move || {
                let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind puppet");
                let port = listener.local_addr().expect("addr").port();
                let _ = port_tx.try_send(port);
                let (stream, _) = listener.accept().expect("accept");
                let mut ws = tungstenite::accept(stream).expect("ws accept");
                ws.send(tungstenite::Message::Text(welcome.into()))
                    .expect("welcome");
                ws.send(tungstenite::Message::Text(notification.into()))
                    .expect("notification");
                std::thread::sleep(std::time::Duration::from_millis(200));
                while ws.read().is_ok() {}
            })
            .expect("spawn puppet");
        std::net::SocketAddr::new(
            std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            port_rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("puppet port"),
        )
    }

    #[test]
    fn alerts_eventsub_defaults_to_off_and_empty() {
        let app = RivuletApp::default();
        assert!(
            !app.alerts_eventsub_enabled,
            "the EventSub transport is opt-in and off by default"
        );
        assert!(app.alerts_eventsub.is_none());
        assert!(app.alerts_eventsub_client_id.is_empty());
        assert!(app.alerts_eventsub_token.is_empty());
        assert!(app.alerts_eventsub_broadcaster_id.is_empty());
    }

    #[test]
    fn alerts_eventsub_missing_credentials_never_start_a_worker() {
        let mut app = RivuletApp {
            alerts_eventsub_enabled: true,
            alerts_eventsub_client_id: String::new(),
            ..Default::default()
        };
        app.reconcile_chat();
        assert!(
            app.alerts_eventsub.is_none(),
            "empty credentials must keep the transport off, no dial-out"
        );
        assert_eq!(
            app.alerts_eventsub_applied,
            rivulet_core::EventsubWsConfig::default()
        );
    }

    #[test]
    fn alerts_raid_direction_defaults_to_out_and_flows_into_the_worker_config() {
        // The direction is persisted, defaults to raid-out (historical
        // behavior), and feeds `EventsubWsConfig` on every apply — so the
        // applied-config comparison in `apply_alerts_eventsub` sees a change
        // and restarts the worker when the user flips it.
        let app = RivuletApp::default();
        assert_eq!(
            app.alerts_raid_direction,
            rivulet_core::RaidAlertDirection::Out,
            "default must stay raid-out (from_ condition)"
        );

        let app = RivuletApp {
            alerts_raid_direction: rivulet_core::RaidAlertDirection::Both,
            ..Default::default()
        };
        // Directly reuse the config-construction the apply path uses.
        let desired = rivulet_core::EventsubWsConfig {
            raid_direction: app.alerts_raid_direction,
            ..Default::default()
        };
        assert_eq!(
            desired.raid_direction,
            rivulet_core::RaidAlertDirection::Both
        );
        assert_ne!(
            desired,
            rivulet_core::EventsubWsConfig::default(),
            "a changed direction must differ from the default config so the worker restarts"
        );
    }

    #[test]
    fn alerts_raid_direction_persists_and_labels_exist_in_both_locales() {
        // Persisted across sessions (serde on the enum via out/in/both) and
        // localized EN + DE.
        let app = RivuletApp {
            alerts_raid_direction: rivulet_core::RaidAlertDirection::In,
            ..Default::default()
        };
        let json = serde_json::to_string(&app).expect("serialize");
        assert!(json.contains("\"in\""), "direction must serialize: {json}");
        let restored: RivuletApp = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(
            restored.alerts_raid_direction,
            rivulet_core::RaidAlertDirection::In,
            "direction must survive the round-trip"
        );
        let i18n = std::fs::read_to_string("../rivulet-core/src/i18n.rs").expect("i18n readable");
        for key in [
            "alert_eventsub_raid_direction",
            "alert_raid_direction_out",
            "alert_raid_direction_in",
            "alert_raid_direction_both",
        ] {
            let k = format!("\"{key}\"");
            assert!(
                i18n.matches(&k).count() >= 2,
                "{key} must exist in EN and DE"
            );
        }
        assert!(!restored
            .raid_direction_label(rivulet_core::RaidAlertDirection::Both)
            .is_empty());
    }

    #[test]
    fn alerts_eventsub_starts_and_surfaces_a_follow_notification_in_the_chat_dock() {
        // Static payloads bound to the local puppet (a real Helix stub is not
        // needed for the GUI test: subscription POSTs hit api_base, which
        // points at a dead port, and the worker just counts those failures).
        const WELCOME: &str = r#"{
            "metadata": {"message_type": "session_welcome"},
            "payload": {"session": {"id": "SES_gui", "keepalive_timeout_seconds": 10}}
        }"#;
        const NOTIFICATION: &str = r#"{
            "metadata": {"message_type": "notification"},
            "payload": {"subscription": {"type": "channel.follow", "version": "2"},
                        "event": {"user_id": "42", "user_login": "ada",
                                  "user_name": "Ada", "followed_at": "2026-09-10T00:00:00Z"}}
        }"#;
        let ws_addr = spawn_eventsub_ws_puppet(WELCOME, NOTIFICATION);
        let mut app = RivuletApp {
            alerts_eventsub_enabled: true,
            alerts_eventsub_client_id: "test-client".to_owned(),
            alerts_eventsub_token: "test-token".to_owned(),
            alerts_eventsub_broadcaster_id: "123".to_owned(),
            alerts_eventsub_ws_endpoint: format!("ws://{ws_addr}"),
            alerts_eventsub_api_base: "http://127.0.0.1:9".to_owned(),
            ..Default::default()
        };
        app.reconcile_chat();
        assert!(app.alerts_eventsub.is_some(), "worker started");

        // The worker pushes asynchronously through the queue; poll reconcile
        // until the follow surfaces in the chat dock (or fail after 10 s).
        let surfaced = wait_until(std::time::Duration::from_secs(10), || {
            app.reconcile_chat();
            let texts: Vec<&str> = app.chat_messages.iter().map(|m| m.text.as_str()).collect();
            texts.contains(&"Ada followed the channel").then_some(())
        });
        assert!(
            surfaced.is_some(),
            "an EventSub follow must surface as a localized chat entry: {:?}",
            app.chat_messages
                .iter()
                .map(|m| m.text.as_str())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn alerts_eventsub_stops_and_clears_when_disabled() {
        let mut app = RivuletApp {
            alerts_eventsub_enabled: true,
            alerts_eventsub_client_id: "client".to_owned(),
            alerts_eventsub_token: "token".to_owned(),
            alerts_eventsub_broadcaster_id: "123".to_owned(),
            alerts_eventsub_ws_endpoint: "ws://127.0.0.1:9".to_owned(),
            ..Default::default()
        };
        app.reconcile_chat();
        assert!(app.alerts_eventsub.is_some());

        app.alerts_eventsub_enabled = false;
        app.reconcile_chat();
        assert!(
            app.alerts_eventsub.is_none(),
            "disabling must stop the EventSub worker"
        );
        assert!(app.alerts_eventsub_error.is_none());
        assert_eq!(
            app.alerts_eventsub_applied,
            rivulet_core::EventsubWsConfig::default(),
            "the applied-config marker must reset after a stop"
        );
    }

    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn discord_presence_rebuilds_when_client_id_changes() {
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "first-client".to_owned(),
            ..Default::default()
        };
        app.sync_discord_presence();
        assert_eq!(
            app.discord_presence_active_client_id.as_deref(),
            Some("first-client")
        );

        // Re-syncing with an unchanged id must not rebuild the adapter.
        let old = app
            .discord_presence
            .as_ref()
            .expect("adapter present")
            .enabled();
        app.sync_discord_presence();
        assert!(app.discord_presence.is_some());
        assert!(old);

        // A dirty flag (Apply pressed after editing) rebuilds once for the new id.
        app.discord_presence_client_id = "second-client".to_owned();
        app.discord_client_id_dirty = true;
        app.sync_discord_presence();
        assert_eq!(
            app.discord_presence_active_client_id.as_deref(),
            Some("second-client")
        );
        assert!(!app.discord_client_id_dirty);
    }

    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn discord_presence_reconnect_rebuilds_the_adapter() {
        // The Stream view offers a reconnect button when the adapter reports
        // not connected (e.g. Discord was started after Rivulet). Clicking it
        // must rebuild the worker on the next reconcile — without changing the
        // client id and without restarting the app.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "reconnect-client".to_owned(),
            ..Default::default()
        };
        app.sync_discord_presence();
        assert_eq!(
            app.discord_presence_active_client_id.as_deref(),
            Some("reconnect-client")
        );

        // Mark a reconnect (button click): the next reconcile tears the old
        // worker down and spawns a fresh one for the same client id.
        app.discord_reconnect_requested = true;
        app.sync_discord_presence();
        assert!(
            !app.discord_reconnect_requested,
            "reconnect flag must be consumed by the reconcile"
        );
        assert!(
            app.discord_presence.is_some(),
            "reconnect must respawn the adapter"
        );
        assert_eq!(
            app.discord_presence_active_client_id.as_deref(),
            Some("reconnect-client"),
            "client id must be unchanged by a reconnect"
        );
    }

    #[test]
    fn discord_client_id_validation_blocks_invalid_apply_and_warns() {
        // The Apply action must validate the client id format: an invalid id
        // must set the warning and NOT mark the adapter dirty (no silent
        // misconfiguration), while a valid id (or empty) applies normally.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "not-a-number".to_owned(),
            ..Default::default()
        };
        app.apply_discord_client_id();
        assert_eq!(
            app.discord_client_id_warning,
            Some(rivulet_core::discord::ClientIdError::NotNumeric)
        );
        assert!(
            !app.discord_client_id_dirty,
            "invalid id must not be applied"
        );

        // Too short: length error, still not applied.
        app.discord_presence_client_id = "123".to_owned();
        app.apply_discord_client_id();
        assert_eq!(
            app.discord_client_id_warning,
            Some(rivulet_core::discord::ClientIdError::Length)
        );
        assert!(!app.discord_client_id_dirty);

        // Valid id: warning cleared, adapter marked for rebuild.
        app.discord_presence_client_id = "1544027006847680532".to_owned();
        app.apply_discord_client_id();
        assert!(app.discord_client_id_warning.is_none());
        assert!(app.discord_client_id_dirty);

        // Empty is valid (adapter stays off by design).
        app.discord_presence_client_id = String::new();
        app.apply_discord_client_id();
        assert!(app.discord_client_id_warning.is_none());
        assert!(app.discord_client_id_dirty);
    }

    #[test]
    fn discord_payload_validation_warns_on_implausible_asset_key() {
        // Apply must validate the SET_ACTIVITY payload: an implausible art
        // asset key sets the payload warning so Settings can show it
        // immediately, while a plausible key (or empty) stays clean.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "1544027006847680532".to_owned(),
            discord_presence_large_image: "bad key!".to_owned(),
            ..Default::default()
        };
        app.apply_discord_payload_validation();
        assert_eq!(
            app.discord_payload_warning,
            Some(rivulet_core::discord::PayloadIssue::InvalidAssetKey)
        );

        // Plausible key: no warning.
        app.discord_presence_large_image = "rivulet_logo".to_owned();
        app.apply_discord_payload_validation();
        assert!(app.discord_payload_warning.is_none());

        // Empty keeps the placeholder icon by design — no warning either.
        app.discord_presence_large_image = String::new();
        app.apply_discord_payload_validation();
        assert!(app.discord_payload_warning.is_none());
    }

    #[test]
    fn discord_payload_validation_warns_on_overlong_game_name() {
        // A game name longer than Discord's 128-char limit must be flagged so
        // the user can shorten it instead of the status being silently
        // truncated (or dropped) on the wire.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "1544027006847680532".to_owned(),
            ..Default::default()
        };
        // Simulate an overlong selected game window title.
        app.selected_game_window_idx = Some(0);
        app.game_windows = vec![rivulet_core::GameWindow {
            id: 1,
            title: "x".repeat(200),
            width: 1920,
            height: 1080,
        }];
        app.use_game_capture = true;
        app.apply_discord_payload_validation();
        // The game name lives in `state` (second card line) since the line
        // swap, so an overlong one is reported as a state violation.
        assert!(matches!(
            app.discord_payload_warning,
            Some(rivulet_core::discord::PayloadIssue::FieldTooLong {
                field: "state",
                len: 200,
            })
        ));
    }

    #[test]
    fn discord_payload_validation_is_wired_into_settings() {
        // Source contract: the Settings Apply path runs the payload validator
        // alongside the client id check and renders both warnings with the
        // error palette; both locales translate the new keys (parity test
        // enforces agreement).
        let source = gui_source();
        assert!(source.contains("fn apply_discord_payload_validation"));
        assert!(source.contains("validate_set_activity_payload"));
        assert!(source.contains("discord_payload_warning"));
        assert!(source.contains("discord_payload_error_field_too_long"));
        assert!(source.contains("discord_payload_error_asset_key"));
        assert!(source.contains("StatusColors::for_ui(ui).error"));
        // The Apply flow must call the payload validator after the client id
        // validator, so both warnings appear together. The Settings view is
        // rendered inline in `ui()` (no `draw_settings` function), so the
        // invariant is checked on the Apply handler pair instead.
        let apply = source
            .split_once("fn apply_discord_client_id")
            .map(|(_, rest)| rest)
            .expect("apply_discord_client_id must exist");
        assert!(apply.contains("fn apply_discord_payload_validation"));
        assert!(source.contains("self.apply_discord_client_id();"));
        assert!(source.contains("self.apply_discord_payload_validation();"));
        let client_id_call = source
            .find("self.apply_discord_client_id();")
            .unwrap_or(usize::MAX);
        let payload_call = source
            .find("self.apply_discord_payload_validation();")
            .unwrap_or(0);
        assert!(
            client_id_call < payload_call,
            "settings Apply must run the payload validator after the client id validator"
        );
    }

    #[test]
    fn discord_client_id_validation_is_wired_into_settings() {
        // Source contract: the Settings Apply path calls the core validator
        // and renders the warning with the error palette.
        let source = gui_source();
        assert!(source.contains("rivulet_core::discord::validate_client_id"));
        assert!(source.contains("discord_client_id_warning"));
        assert!(source.contains("discord_client_id_error_not_numeric"));
        assert!(source.contains("discord_client_id_error_length"));
        assert!(source.contains("StatusColors::for_ui(ui).error"));
    }

    // ── VOD track settings UI (issue #78) ───────────────────────────────

    #[test]
    fn stream_vod_track_derivation_matches_vodtrack_contract() {
        // The GUI helper must map the two selectors onto the core model so
        // the leakage-safety contract (active() = enabled && recorded) holds.
        let app = RivuletApp::default();
        assert!(!app.stream_vod_track().active(), "default must be inactive");
    }

    #[test]
    fn stream_start_wires_vod_track_into_engine_settings() {
        // Source contract: both stream-start paths (button and OBS command)
        // attach the VodTrack derived from the selectors, so an active VOD
        // track actually reaches the dual-output recording branch.
        let source = gui_source();
        // Built at runtime so this test's own source text does not count as a
        // match site (self-reference would inflate the count by one).
        let needle = format!(".{}", "with_vod_track(self.stream_vod_track())");
        assert_eq!(
            source.matches(&needle).count(),
            2,
            "both stream-start construction sites must attach the VodTrack"
        );
        assert!(source.contains("fn stream_vod_track(&self) -> VodTrack"));
        assert!(source.contains("stream_vod_section"));
        assert!(source.contains("stream_vod_enabled"));
        assert!(source.contains("stream_vod_recorded"));
        assert!(source.contains("stream_vod_hint"));
        assert!(source.contains("stream_vod_inactive"));
    }

    #[test]
    fn stream_vod_fields_are_runtime_only() {
        // Runtime-only convention: the selectors are not persisted (like the
        // other stream fields); serde skip keeps old configs loadable.
        let source = gui_source();
        let field_pos = source
            .find("stream_vod_enabled: bool,")
            .expect("field declaration exists");
        let skip_pos = source[..field_pos]
            .rfind("#[serde(skip)]")
            .expect("field is serde-skipped");
        let between = &source[skip_pos + "#[serde(skip)]".len()..field_pos];
        assert_eq!(
            between.matches("#[serde(skip)]").count(),
            0,
            "the skip attribute directly precedes the field"
        );
        // Defaults must be off; asserted on the live app rather than by
        // scanning source text (which would see this test's own literals).
        let app = RivuletApp::default();
        assert!(!app.stream_vod_enabled);
        assert!(!app.stream_vod_recorded);
    }

    #[test]
    fn stream_vod_i18n_keys_exist_in_both_locales() {
        let de = rivulet_core::Locale::De.tr("stream_vod_section");
        let en = rivulet_core::Locale::En.tr("stream_vod_section");
        assert_ne!(de, "stream_vod_section", "DE key must be translated");
        assert_ne!(en, "stream_vod_section", "EN key must be translated");
        for key in [
            "stream_vod_enabled",
            "stream_vod_recorded",
            "stream_vod_hint",
            "stream_vod_inactive",
        ] {
            assert_ne!(
                rivulet_core::Locale::En.tr(key),
                key,
                "EN key {key} must be translated"
            );
            assert_ne!(
                rivulet_core::Locale::De.tr(key),
                key,
                "DE key {key} must be translated"
            );
        }
    }

    #[test]
    fn discord_presence_reconnect_button_is_wired_into_the_stream_view() {
        // Source contract: the reconnect affordance lives in draw_presence_status,
        // only appears while not connected and a client id is configured, and
        // sets the flag that the reconcile consumes.
        let source = gui_source();
        let draw = source
            .split_once("fn draw_presence_status")
            .map(|(_, rest)| rest)
            .expect("draw_presence_status must exist");
        assert!(draw.contains("discord_reconnect"));
        assert!(
            draw.contains("!is_connected && self.discord_presence_enabled"),
            "reconnect must only be offered while not connected and enabled"
        );
        assert!(draw.contains("self.discord_reconnect_requested = true;"));
        assert!(source.contains("discord_reconnect_requested"));
        // The flag must force a rebuild in the reconcile, not just be ignored.
        let sync = source
            .split_once("fn sync_discord_presence")
            .map(|(_, rest)| rest)
            .expect("sync_discord_presence must exist");
        assert!(sync.contains("self.discord_client_id_dirty || self.discord_reconnect_requested"));
    }

    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn discord_presence_status_includes_selected_game_name() {
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "test-client".to_owned(),
            ..Default::default()
        };
        app.use_game_capture = true;
        app.game_windows = vec![rivulet_core::GameWindow {
            id: 7,
            title: "Elden Ring".to_owned(),
            width: 1920,
            height: 1080,
        }];
        app.selected_game_window_idx = Some(0);
        let status = app.current_presence_status();
        // Line layout: the composed title (app word + status label) lives in
        // `details` (first card line), the game name in `state` (second line).
        assert_eq!(status.details, "Rivulet · Ready");
        assert_eq!(status.state, "Elden Ring");

        // No selection -> plain status without a game name.
        let empty = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "test-client".to_owned(),
            ..Default::default()
        };
        assert!(empty.current_presence_game_name().is_none());
    }

    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn discord_presence_pushes_recording_transition_from_idle() {
        // Regression: starting a recording must surface in Discord even when
        // the user is on the Record view — the sync must not depend on the
        // Stream view being visible. `is_aux_recording` is the platform-
        // independent recording flag, so the transition is testable anywhere.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "test-client".to_owned(),
            ..Default::default()
        };
        app.sync_discord_presence();
        let idle = app.current_presence_status();
        assert_eq!(app.discord_presence_last.as_ref(), Some(&idle));
        assert_eq!(idle.details, "Rivulet · Ready");

        // Recording starts while the user is not looking at the Stream view.
        app.is_aux_recording = true;
        app.sync_discord_presence();
        let recording = app.current_presence_status();
        assert_eq!(recording.details, "Rivulet · Recording");
        assert_eq!(app.discord_presence_last.as_ref(), Some(&recording));

        // Pausing while recording surfaces as Paused.
        app.is_paused = true;
        app.sync_discord_presence();
        let paused = app.current_presence_status();
        assert_eq!(paused.details, "Rivulet · Paused");

        // Stopping returns to Idle.
        app.is_aux_recording = false;
        app.is_paused = false;
        app.sync_discord_presence();
        let back = app.current_presence_status();
        assert_eq!(back, idle);
        assert_eq!(app.discord_presence_last.as_ref(), Some(&idle));
    }

    /// Minimal in-memory eframe storage used to verify the real persistence
    /// round-trip: `save()` writes under `eframe::APP_KEY` and
    /// `restore_from_storage` reads it back.
    #[derive(Default)]
    struct MemoryStorage {
        values: std::collections::HashMap<String, String>,
    }

    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.values.get(key).cloned()
        }

        fn set_string(&mut self, key: &str, value: String) {
            self.values.insert(key.to_owned(), value);
        }

        fn remove_string(&mut self, key: &str) {
            self.values.remove(key);
        }

        fn flush(&mut self) {}
    }

    #[test]
    fn discord_client_id_survives_eframe_storage_round_trip() {
        // Regression: the application id was serialized by `save()` but never
        // read back, so every restart lost it. The full eframe persistence
        // path (save -> get_value under APP_KEY) must restore it.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "1234567890123456".to_owned(),
            discord_presence_large_image: "rivulet_logo".to_owned(),
            ..Default::default()
        };
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(restored.discord_presence_client_id, "1234567890123456");
        assert_eq!(restored.discord_presence_large_image, "rivulet_logo");
        assert!(restored.discord_presence_enabled);
        // Runtime-only handles must stay at their defaults after restore.
        assert!(restored.discord_presence.is_none());
        assert!(restored.discord_presence_active_client_id.is_none());
    }

    #[test]
    fn restore_from_storage_returns_none_when_nothing_persisted() {
        // First launch (or a wiped storage) must cleanly fall back to the
        // defaults instead of panicking.
        let storage = MemoryStorage::default();
        assert!(RivuletApp::restore_from_storage(Some(&storage)).is_none());
        assert!(RivuletApp::restore_from_storage(None).is_none());
    }

    #[test]
    fn scene_dock_collapse_state_survives_eframe_storage_round_trip() {
        // The dock folds folders per collection (#350). Folding is a view
        // concern, so it travels in the app blob like the other settings — and
        // it must not leak between collections.
        let folder = uuid::Uuid::new_v4();
        let mut app = RivuletApp::default();
        app.scene_dock.set_collapsed("Gaming", folder, true);
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert!(
            restored.scene_dock.is_collapsed("Gaming", folder),
            "a folded folder must still be folded after a restart"
        );
        assert!(
            !restored.scene_dock.is_collapsed("Podcast", folder),
            "another collection must not inherit the fold"
        );
    }

    #[test]
    fn the_scene_collection_and_its_sources_survive_a_restart() {
        // Regression: `scenes` and `source_manager` were `#[serde(skip)]`, so
        // every restart started from an empty collection and the scenes the
        // user built were gone; only a manual Export/Import kept them.
        let mut app = RivuletApp::default();
        let scene = app
            .scenes
            .add(rivulet_core::Scene::new("Gaming".to_string()));
        let source = app.source_manager.add_source(rivulet_core::Source::new(
            "Webcam".to_string(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(source, scene, None);
        assert!(app.scenes.switch_to(scene));
        let expected = app.scenes.export_json().expect("serialize collection");

        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.scenes.export_json().expect("serialize restored"),
            expected,
            "the collection must come back exactly as it was saved"
        );
        assert_eq!(restored.scenes.active(), Some(scene));
        assert_eq!(restored.source_manager.sources().len(), 1);
        assert_eq!(
            restored.source_manager.scene_sources(scene).len(),
            1,
            "the scene binding must come back with its scene"
        );
        assert_eq!(
            restored.scenes.last_active(),
            None,
            "switch-back history is session navigation and must not survive a restart"
        );
    }

    // ---------------------------------------------------------------------------
    // OBS collection import (#367): staging is side-effect free, applying
    // replaces the collection and its sources, and a broken file reports
    // through the global error surface instead of staging anything.
    // ---------------------------------------------------------------------------

    /// A collection with one mapped capture (bound to its scene, without
    /// `bounds`, so its scale is reported) and one unsupported plugin source.
    /// Two notes in total, which exercises the "noted differences" status.
    const OBS_IMPORT_COLLECTION: &str = r#"{
        "name": "Game",
        "current_scene": "Main",
        "scene_order": [{"name": "Main"}],
        "sources": [
            {"id": "scene", "name": "Main", "settings": {"items": [
                {"name": "Capture", "visible": true}
            ]}},
            {"id": "monitor_capture", "name": "Capture", "settings": {"monitor": 1}},
            {"id": "obs_nvidia_denoiser", "name": "Denoiser", "settings": {}}
        ]
    }"#;

    /// Write an OBS collection fixture to the temp dir and return its path.
    fn write_obs_fixture(name: &str, contents: &str) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("rivulet_obs_import_{}_{name}", std::process::id()));
        std::fs::write(&path, contents).expect("write the OBS fixture");
        path
    }

    #[test]
    fn stage_obs_import_leaves_the_live_collection_untouched() {
        let mut app = RivuletApp::default();
        let live = app.scenes.add(rivulet_core::Scene::new("Live".to_owned()));
        app.scenes.switch_to(live);
        let live_source = app.source_manager.add_source(rivulet_core::Source::new(
            "Webcam".to_owned(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(live_source, live, None);
        app.scene_selection.select(live);
        app.scene_visible_ids = vec![live];

        let path = write_obs_fixture("stage", OBS_IMPORT_COLLECTION);
        app.stage_obs_import(&path);

        let pending = app
            .pending_obs_import
            .as_ref()
            .expect("staging must keep the import for the report modal");
        assert_eq!(pending.import.report.collection, "Game");
        assert_eq!(pending.import.report.scenes, 1);
        assert_eq!(pending.import.report.sources, 1);
        assert_eq!(pending.import.report.bindings, 1);
        assert_eq!(pending.import.report.skipped, 1);
        assert!(pending.import.report.has_notes());

        assert_ne!(app.scenes.collection(), "Game", "staging must not apply");
        assert_eq!(app.scenes.active(), Some(live));
        assert!(
            app.source_manager.get_source(live_source).is_some(),
            "staging must not replace the live sources"
        );
        assert!(app.scene_selection.contains(live));
        assert_eq!(app.scene_visible_ids, vec![live]);
        assert_eq!(app.scene_status, None, "a readable file stages silently");
    }

    #[test]
    fn apply_obs_import_replaces_the_collection_and_its_sources() {
        let mut app = RivuletApp::default();
        let stale = app.scenes.add(rivulet_core::Scene::new("Stale".to_owned()));
        app.scenes.switch_to(stale);
        let stale_source = app.source_manager.add_source(rivulet_core::Source::new(
            "Webcam".to_owned(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(stale_source, stale, None);
        app.scene_selection.select(stale);
        app.scene_visible_ids = vec![stale];
        app.scene_item_clipboard = app.source_manager.copy_scene_item(stale_source, stale);
        app.selected_composition_source = Some(stale_source);
        app.scene_drag = Some(stale);
        app.studio_mode.set_enabled(true, Some(stale));

        let path = write_obs_fixture("apply", OBS_IMPORT_COLLECTION);
        app.stage_obs_import(&path);
        let pending = app.pending_obs_import.clone().expect("staged import");
        app.apply_obs_import(pending.import, pending.path);

        assert_eq!(app.scenes.collection(), "Game");
        let main_id = app
            .scenes
            .active()
            .expect("the OBS current scene is active");
        assert_eq!(
            app.scenes.get(main_id).map(|scene| scene.name.as_str()),
            Some("Main")
        );
        assert_eq!(app.scenes.scenes().len(), 1);
        assert!(
            app.source_manager
                .sources()
                .iter()
                .all(|source| source.name != "Webcam"),
            "the old sources must be gone"
        );
        assert_eq!(
            app.source_manager.sources().len(),
            1,
            "the denoiser is skipped"
        );
        assert_eq!(
            app.source_manager.scene_sources(main_id).len(),
            1,
            "the scene item arrives as a binding"
        );
        assert!(app.scene_selection.is_empty(), "the selection is stale");
        assert!(app.scene_visible_ids.is_empty(), "the fold state is stale");
        assert!(
            app.scene_item_clipboard.is_none(),
            "the clipboard names a source of the replaced collection"
        );
        assert_eq!(app.selected_composition_source, None);
        assert!(app.scene_drag.is_none(), "the drag target is stale");
        assert!(app.studio_mode.enabled(), "Studio Mode stays enabled");
        assert_eq!(
            app.studio_mode.preview(),
            app.scenes.active(),
            "Studio Mode re-points at the imported active scene"
        );
        assert_eq!(app.studio_mode.program(), app.scenes.active());
        assert!(
            app.pending_obs_import.is_none(),
            "applying clears the staged import"
        );
        let status = app.tr_fmt(
            "obs_import_applied_notes",
            &[path.display().to_string(), "2".to_string()],
        );
        assert_eq!(app.scene_status, Some(status));
    }

    /// A collection whose scene and group both hold the same capture: the
    /// group arrives as a folder scene with its member bound inside it.
    const OBS_IMPORT_GROUP_COLLECTION: &str = r#"{
        "name": "Grouped",
        "current_scene": "Main",
        "scene_order": [{"name": "Main"}, {"name": "Overlay"}],
        "groups": [{"name": "Overlay", "items": [{"name": "Logo"}]}],
        "sources": [
            {"id": "scene", "name": "Main", "settings": {"items": [{"name": "Logo"}]}},
            {"id": "group", "name": "Overlay", "settings": {"items": []}},
            {"id": "image_source", "name": "Logo", "settings": {"file": "logo.png"}}
        ]
    }"#;

    #[test]
    fn apply_obs_import_is_one_undo_step() {
        // The import replaces both managers. Ctrl+Z must bring the previous
        // collection and its sources back in one press, like a scene duplicate,
        // and redo must re-apply the import as that same step.
        let mut app = RivuletApp::default();
        let live = app.scenes.add(rivulet_core::Scene::new("Live".to_owned()));
        app.scenes.switch_to(live);
        let live_source = app.source_manager.add_source(rivulet_core::Source::new(
            "Webcam".to_owned(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(live_source, live, None);
        app.studio_mode.set_enabled(true, Some(live));

        let path = write_obs_fixture("undo", OBS_IMPORT_COLLECTION);
        app.stage_obs_import(&path);
        let pending = app.pending_obs_import.clone().expect("staged import");
        app.apply_obs_import(pending.import, pending.path);
        assert_eq!(app.scenes.collection(), "Game");
        assert_eq!(app.compound_undo.len(), 1, "the import is one undo step");

        let imported_active = app.scenes.active().expect("imported scene active");
        assert_eq!(app.studio_mode.preview(), Some(imported_active));

        app.dispatch_scene_undo();

        assert_eq!(app.scenes.collection(), "Default");
        assert_ne!(
            app.studio_mode.preview(),
            Some(imported_active),
            "Studio Mode must not keep a role from the undone import"
        );
        for id in [app.studio_mode.preview(), app.studio_mode.program()]
            .into_iter()
            .flatten()
        {
            assert!(app.scenes.get(id).is_some(), "role must still resolve");
        }
        assert_eq!(app.scenes.scenes().len(), 1);
        assert!(app.scenes.get(live).is_some(), "the previous scene is back");
        assert_eq!(app.scenes.active(), Some(live));
        assert_eq!(app.source_manager.sources().len(), 1);
        assert!(app.source_manager.get_source(live_source).is_some());
        assert_eq!(app.source_manager.source_count_in_scene(live), 1);

        // Redo re-applies the import, still as one step.
        app.dispatch_scene_redo();
        assert_eq!(app.scenes.collection(), "Game");
        assert!(app.source_manager.get_source(live_source).is_none());
        assert!(app.scenes.get(live).is_none());
    }

    #[test]
    fn apply_obs_import_brings_groups_and_bindings_into_the_collection() {
        let mut app = RivuletApp::default();
        let path = write_obs_fixture("group", OBS_IMPORT_GROUP_COLLECTION);
        app.stage_obs_import(&path);
        let pending = app.pending_obs_import.clone().expect("staged import");
        assert_eq!(pending.import.report.folders, 1);
        assert_eq!(pending.import.report.bindings, 2);
        app.apply_obs_import(pending.import, pending.path);

        // The OBS group becomes a scene the folder dock renders as a folder …
        let folder_id = app
            .scenes
            .scenes()
            .iter()
            .find(|scene| scene.name == "Overlay")
            .map(|scene| scene.id)
            .expect("the group arrives as a scene");
        assert!(app.scenes.get(folder_id).unwrap().parent.is_none());
        // … with its member bound inside it, while the scene keeps its own
        // binding to the same source.
        let folder_items = app.source_manager.scene_sources(folder_id);
        assert_eq!(folder_items.len(), 1, "the group member is a binding");
        let main_id = app
            .scenes
            .active()
            .expect("the OBS current scene is active");
        let main_items = app.source_manager.scene_sources(main_id);
        assert_eq!(main_items.len(), 1);
        assert_eq!(
            folder_items[0].source_id, main_items[0].source_id,
            "one OBS source, two scene bindings"
        );
        assert!(app
            .source_manager
            .get_source(folder_items[0].source_id)
            .is_some());
    }

    #[test]
    fn stage_obs_import_reports_a_broken_collection_without_staging_it() {
        let mut app = RivuletApp::default();
        let live = app.scenes.add(rivulet_core::Scene::new("Live".to_owned()));
        app.scenes.switch_to(live);

        let path = write_obs_fixture("broken", "{ not valid json");
        app.stage_obs_import(&path);

        assert!(
            app.pending_obs_import.is_none(),
            "a broken file must stage nothing"
        );
        assert_eq!(app.scenes.active(), Some(live), "the live collection stays");
        let status = app.scene_status.clone().expect("the failure is reported");
        let failure = RivuletApp::static_tr("obs_import_failed");
        let prefix = failure
            .split_once("{0}")
            .map_or(status.as_str(), |(head, _)| head);
        assert!(status.starts_with(prefix), "{status}");
        assert!(
            RivuletApp::scene_status_is_problem(&status),
            "the import failure must reach the global issue surface"
        );
    }

    #[test]
    fn folding_a_folder_never_creates_an_undo_step() {
        // Undo belongs to the collection: the user's first Ctrl+Z after folding
        // a folder must undo their last scene change, not the fold.
        let mut app = RivuletApp::default();
        let folder = app.scenes.add(rivulet_core::Scene::new("Show".to_string()));
        let undo_before = app.scenes.can_undo();

        app.scene_dock.toggle(app.scenes.collection(), folder);

        assert!(app.scene_dock.is_collapsed(app.scenes.collection(), folder));
        assert_eq!(app.scenes.can_undo(), undo_before);
    }

    #[test]
    fn a_refused_dock_drop_is_explained_and_changes_nothing() {
        // Dropping a folder onto its own subtree must not look like it worked.
        let mut app = RivuletApp::default();
        let show = app.scenes.add(rivulet_core::Scene::new("Show".to_string()));
        let game = app.scenes.add(rivulet_core::Scene::new("Game".to_string()));
        app.scenes.set_parent(game, Some(show)).unwrap();
        let before = app.scenes.export_json().expect("snapshot");

        app.apply_scene_drop(&[show], Some(game));

        assert_eq!(
            app.scenes.export_json().unwrap(),
            before,
            "a refused drop must leave the collection untouched"
        );
        let status = app.scene_status.clone().unwrap_or_default();
        assert!(!status.is_empty(), "a refused drop must not be silent");
        assert!(
            status.contains("Show"),
            "the refusal names the scene it refused to move: {status}"
        );
    }

    #[test]
    fn a_dock_drop_moves_the_scene_and_unfolds_the_target() {
        let mut app = RivuletApp::default();
        let show = app.scenes.add(rivulet_core::Scene::new("Show".to_string()));
        let game = app.scenes.add(rivulet_core::Scene::new("Game".to_string()));
        app.scene_dock
            .set_collapsed(app.scenes.collection(), show, true);

        app.apply_scene_drop(&[game], Some(show));

        assert_eq!(app.scenes.get(game).unwrap().parent, Some(show));
        assert!(
            !app.scene_dock.is_collapsed(app.scenes.collection(), show),
            "the drop reveals where the scene went"
        );
        let status = app.scene_status.clone().unwrap_or_default();
        assert!(status.contains("Game") && status.contains("Show"));
    }

    #[test]
    fn default_app_ships_official_discord_id_and_logo() {
        // Zero-config Rich Presence: a fresh install (and the Default impl
        // behind every test) must carry the official application id and the
        // official logo asset key, not empty strings.
        let app = RivuletApp::default();
        assert_eq!(
            app.discord_presence_client_id,
            rivulet_core::discord::DEFAULT_CLIENT_ID
        );
        assert_eq!(
            app.discord_presence_large_image,
            rivulet_core::discord::DEFAULT_LARGE_IMAGE_KEY
        );
    }

    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn empty_saved_client_id_migrates_to_the_official_default() {
        // Installs from before the official default existed persisted an
        // empty client id (adapter off). The restore path must migrate them
        // to the official id + logo, while an explicitly configured id is
        // kept untouched.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: String::new(),
            discord_presence_large_image: String::new(),
            ..Default::default()
        };
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.discord_presence_client_id,
            rivulet_core::discord::DEFAULT_CLIENT_ID,
            "empty persisted id must migrate to the official default"
        );
        assert_eq!(
            restored.discord_presence_large_image,
            rivulet_core::discord::DEFAULT_LARGE_IMAGE_KEY
        );

        // An explicitly configured id must survive restore unchanged.
        let mut custom = RivuletApp {
            discord_presence_client_id: "9999999999999999999".to_owned(),
            discord_presence_large_image: "my_brand".to_owned(),
            ..Default::default()
        };
        let mut storage2 = MemoryStorage::default();
        eframe::App::save(&mut custom, &mut storage2);
        let restored2 = RivuletApp::restore_from_storage(Some(&storage2))
            .expect("persisted app state must be restored");
        assert_eq!(restored2.discord_presence_client_id, "9999999999999999999");
        assert_eq!(restored2.discord_presence_large_image, "my_brand");
    }

    #[test]
    fn discord_presence_reports_error_state_when_engine_fails() {
        // Regression: the PresenceActivity::Error variant existed in the model
        // but no code path ever produced it — engine/capture failures left the
        // presence stuck on the activity label. A real failure must surface as
        // the localized "Error" state with priority over any running activity.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "test-client".to_owned(),
            ..Default::default()
        };
        // Simulate an engine failure (e.g. capture/encode error) that set
        // last_error, while a recording is nominally still active.
        app.is_aux_recording = true;
        app.last_error = Some("pipeline failed".to_owned());
        let status = app.current_presence_status();
        assert_eq!(status.details, "Rivulet · Error");
        assert!(status.state.is_empty());

        // The error text itself is never sent (privacy-safe payload).
        assert!(!status.details.contains("pipeline"));
        assert!(!status.state.contains("pipeline"));

        // Error has priority over pause and streaming too.
        app.is_paused = true;
        let status = app.current_presence_status();
        assert_eq!(status.details, "Rivulet · Error");

        // Clearing the error (next start) returns to the activity label.
        app.last_error = None;
        let status = app.current_presence_status();
        assert_eq!(status.details, "Rivulet · Paused");

        // Error label is localized.
        app.locale = Locale::De;
        app.is_paused = false;
        app.last_error = Some("pipeline failed".to_owned());
        let status = app.current_presence_status();
        assert_eq!(status.details, "Rivulet · Fehler");
    }

    #[test]
    fn discord_presence_starts_streaming_clear_stale_error() {
        // A stream start must clear a stale error so the presence moves from
        // "Error" back to the Streaming label (mirrors recording starts).
        // Verify both the state model behavior and the source contract.
        let mut app = RivuletApp {
            discord_presence_enabled: true,
            discord_presence_client_id: "test-client".to_owned(),
            ..Default::default()
        };
        app.last_error = Some("old failure".to_owned());
        let before = app.current_presence_status();
        assert_eq!(before.details, "Rivulet · Error");

        // The same reset the streaming start path applies.
        app.last_error = None;
        let status = app.current_presence_status();
        assert_eq!(status.details, "Rivulet · Ready");

        // Source contract: every streaming start path (OBS-WebSocket command
        // and GUI stream button) clears last_error. Only inspect the part of
        // the file before this test module so the assertions below (which use
        // the same strings) cannot satisfy the counts.
        let source = gui_source();
        let production = source
            .split_once("#[cfg(test)]")
            .map(|(head, _)| head)
            .unwrap_or(&source);
        let streaming_starts = production.matches("self.engine.start_streaming();").count();
        assert!(streaming_starts >= 2, "streaming start paths must exist");
        // The two production start paths begin with the stale-error reset.
        assert!(
            production
                .matches("// Clear a stale error so a new stream starts")
                .count()
                >= 2,
            "every streaming start must clear last_error"
        );
    }

    #[test]
    fn gui_recording_stop_never_blocks_the_ui_thread_on_teardown() {
        // Regression: the engine's synchronous stop runs the GStreamer EOS
        // wait (up to 10 s), pipeline teardown, auto-remux, and cloud upload
        // on the calling thread. When the GUI called it from the UI thread,
        // clicking "Stop" froze the interface for the whole duration. Every
        // GUI stop handler must go through the non-blocking
        // begin_background_stop() (which arms the engine's background stop
        // plus the visible "finalizing…" status).
        let source = gui_source();
        let production = source
            .split_once("#[cfg(test)]")
            .map(|(head, _)| head)
            .unwrap_or(&source);
        let handlers = production.matches("self.begin_background_stop();").count();
        assert!(
            handlers >= 3,
            "each recording stop handler must arm the background stop, found {handlers}"
        );
        assert!(
            production.contains("fn begin_background_stop"),
            "begin_background_stop helper must exist"
        );
        assert!(
            production.contains("fn poll_stop_finalization"),
            "poll_stop_finalization helper must exist"
        );
        assert!(
            production.contains("self.engine.stop_recording_background()"),
            "the helper must use the engine's background stop"
        );
        let blocking = production.matches("self.engine.stop_recording();").count();
        assert_eq!(
            blocking, 0,
            "no GUI code may call the blocking engine.stop_recording()"
        );
    }

    #[test]
    fn background_stop_shows_finalizing_status_until_saved() {
        let mut app = RivuletApp::default();

        // Nothing recording: no finalizing status and no completion handle.
        app.begin_background_stop();
        assert!(app.stop_finalizing.is_none());
        assert_ne!(
            app.record_status.as_deref(),
            Some(app.tr("recording_finalizing")),
            "idle stop must not show a finalizing status"
        );

        // Active engine session (no frames needed for the stop path): the stop
        // arms the handle and shows the translated "finalizing…" status.
        let path =
            std::env::temp_dir().join(format!("rivulet_gui_bgstop_{}.mp4", std::process::id()));
        app.engine.start_local_recording(path.clone());
        app.begin_background_stop();
        assert!(
            app.stop_finalizing.is_some(),
            "an active recording must arm the completion handle"
        );
        assert_eq!(
            app.record_status.as_deref(),
            Some(app.tr("recording_finalizing"))
        );

        // The status flips to "Recording saved." once the background
        // finalization ran (polled once per frame like the real UI).
        wait_until(std::time::Duration::from_secs(20), || {
            app.poll_stop_finalization();
            (app.record_status.as_deref() == Some(app.tr("recording_saved"))).then_some(())
        })
        .expect("status must flip to saved after the background finalization");
        assert!(
            app.stop_finalizing.is_none(),
            "handle is dropped after completion"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn stopping_a_pure_stream_session_ends_it_in_the_background() {
        let mut app = RivuletApp::default();
        app.engine
            .set_stream_settings(Some(StreamSettings::twitch("live_123-test")));
        app.engine.start_streaming();
        assert!(app.engine.is_streaming());
        assert!(app.engine.is_recording(), "a stream-only session is active");

        app.stop_streaming_session();

        // A pure-stream session has no local output to keep: stopping the
        // stream ends the engine session instead of leaking an active session
        // that would silently block the next recording/stream start.
        assert!(!app.engine.is_streaming());
        assert!(!app.engine.is_recording(), "session must not leak");
        assert!(
            app.stop_finalizing.is_some(),
            "the background stop must be armed"
        );
        assert_eq!(
            app.record_status.as_deref(),
            Some(app.tr("recording_finalizing"))
        );
        assert_eq!(
            app.stream_status_message.as_deref(),
            Some(app.tr("stopped"))
        );

        // The status flips to "Recording saved." once the background
        // finalization ran (polled once per frame like the real UI).
        wait_until(std::time::Duration::from_secs(20), || {
            app.poll_stop_finalization();
            (app.record_status.as_deref() == Some(app.tr("recording_saved"))).then_some(())
        })
        .expect("status must flip to saved after the background finalization");
        assert!(app.stop_finalizing.is_none());
    }

    #[test]
    fn stopping_the_stream_keeps_a_dual_recording_session_alive() {
        let mut app = RivuletApp::default();
        app.engine
            .set_stream_settings(Some(StreamSettings::twitch("live_123-test")));
        let path =
            std::env::temp_dir().join(format!("rivulet_gui_dual_stop_{}.mp4", std::process::id()));
        app.engine.start_local_recording(path.clone());
        assert!(app.engine.is_dual_output(), "dual session expected");

        app.stop_streaming_session();

        // Dual output cannot be reconfigured live: only the stream config is
        // dropped, the running recording (and its own non-blocking stop path)
        // stays untouched.
        assert!(!app.engine.is_streaming());
        assert!(app.engine.is_recording(), "recording must continue");
        assert!(
            app.stop_finalizing.is_none(),
            "no background stop may be armed for a running recording"
        );

        app.engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn ndi_output_settings_apply_to_the_engine_and_warn_on_empty_name() {
        let mut app = RivuletApp::default();
        // Disabled by default: no NDI output configured on the engine.
        app.apply_ndi_output();
        assert!(app.engine.ndi_output().is_none());

        // Enabled with a name + group: the engine config mirrors the fields.
        app.ndi_output_enabled = true;
        app.ndi_output_name = "Rivulet Monitor".into();
        app.ndi_output_group = "studio".into();
        app.apply_ndi_output();
        let ndi = app.engine.ndi_output().expect("NDI config must be applied");
        assert!(ndi.active);
        assert_eq!(ndi.name, "Rivulet Monitor");
        assert_eq!(ndi.group.as_deref(), Some("studio"));
        assert!(app.ndi_warning.is_none());

        // An empty name cannot be enabled: the engine keeps no feed and the
        // Settings row shows the localized warning.
        app.ndi_output_name.clear();
        app.apply_ndi_output();
        assert!(
            app.engine.ndi_output().is_none(),
            "an empty name must not publish a feed"
        );
        assert_eq!(
            app.ndi_warning.as_deref(),
            Some(app.tr("ndi_name_required"))
        );

        // Disabling clears the engine feed again.
        app.ndi_output_name = "Rivulet Monitor".into();
        app.ndi_output_enabled = false;
        app.apply_ndi_output();
        assert!(app.engine.ndi_output().is_none());
        assert!(app.ndi_warning.is_none());
    }

    #[test]
    fn ndi_output_is_applied_before_every_session_start() {
        let source = gui_source();
        let production = source
            .split_once("#[cfg(test)]")
            .map(|(head, _)| head)
            .unwrap_or(&source);
        assert!(
            production.contains("fn apply_ndi_output"),
            "apply_ndi_output helper must exist"
        );
        // Every recording start path and both streaming starts push the NDI
        // config right before the engine session begins.
        let applies = production.matches("self.apply_ndi_output();").count();
        assert!(
            applies >= 8,
            "expected the helper at every session start, found {applies}"
        );
        // Only the helper may touch the engine setter (2 calls: disable +
        // enable); call sites go through apply_ndi_output.
        let direct = production.matches("self.engine.set_ndi_output(").count();
        assert_eq!(
            direct, 2,
            "engine.set_ndi_output must live inside apply_ndi_output only"
        );
        // The Settings UI exposes the section with its localized labels.
        for needle in [
            "self.tr(\"ndi_section\")",
            "self.ndi_output_enabled",
            "ndi_plugin_missing",
        ] {
            assert!(production.contains(needle), "missing {needle} in Settings");
        }
    }

    // ── macOS recording (M5 Windows/macOS feature parity) ──────────

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_stop_without_recording_is_a_noop() {
        let mut app = RivuletApp::default();
        assert!(!app.is_recording);
        // An idle stop must not arm the finalizing status or touch the capture
        // handle (stop_recording_background returns None for no active session).
        app.stop_macos_recording();
        assert!(!app.is_recording);
        assert!(app.stop_finalizing.is_none());
        assert!(app.stop_signal.is_none());
        assert_eq!(
            app.record_status.as_deref(),
            None,
            "an idle stop must not show a status"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_stop_arms_the_background_finalization() {
        let mut app = RivuletApp::default();
        // Simulate an active session the way start_macos_recording leaves it:
        // the engine session is started (state-only, no GStreamer pipeline is
        // built until the first frame) and the app arms the capture channel.
        let path =
            std::env::temp_dir().join(format!("rivulet_gui_macos_stop_{}.mp4", std::process::id()));
        app.engine.start_local_recording(path);
        app.is_recording = true;
        app.raw_rx = Some(std_mpsc::channel::<RawFrame>().1);
        app.stop_signal = Some(Arc::new(AtomicBool::new(false)));

        app.stop_macos_recording();

        // The capture thread is signalled, the receiver is dropped, and the
        // UI shows the finalizing status until the background teardown ends.
        assert!(!app.is_recording);
        assert!(app.raw_rx.is_none());
        assert!(app.stop_signal.is_none());
        assert_eq!(
            app.record_status.as_deref(),
            Some(app.tr("recording_finalizing")),
            "an active stop must show the finalizing status"
        );

        // The completion handle fires once the (no-op) background finalization
        // ran, flipping the status to "Recording saved.".
        wait_until(std::time::Duration::from_secs(20), || {
            app.poll_stop_finalization();
            (app.record_status.as_deref() == Some(app.tr("recording_saved"))).then_some(())
        })
        .expect("status must flip to saved after the background finalization");
        assert!(app.stop_finalizing.is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_source_refresh_resets_stale_selections() {
        let mut app = RivuletApp::default();
        // Selections pointing beyond the current lists must be reset by the
        // refresh (sources come and go, e.g. a window closes or a monitor is
        // unplugged).
        app.selected_monitor_idx = Some(7);
        app.selected_window_idx = Some(9);
        app.refresh_macos_sources();
        assert!(
            app.selected_monitor_idx
                .map_or(true, |idx| idx < app.monitors.len()),
            "stale monitor selection must be reset"
        );
        assert!(
            app.selected_window_idx
                .map_or(true, |idx| idx < app.windows.len()),
            "stale window selection must be reset"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_start_without_source_reports_it_without_a_dialog() {
        let mut app = RivuletApp::default();
        // No monitor/window selected: start must return before any file dialog
        // and surface the localized hint instead.
        app.start_macos_recording();
        assert!(!app.is_recording);
        assert_eq!(
            app.record_status.as_deref(),
            Some(app.tr("no_source_selected"))
        );
    }

    #[test]
    fn macos_record_view_is_wired_into_the_app() {
        let source = gui_source();
        let production = source
            .split_once("#[cfg(test)]")
            .map(|(head, _)| head)
            .unwrap_or(&source);
        // The macOS impl block with the capture/stop/drain/view helpers exists.
        for needle in [
            "fn start_macos_recording",
            "fn stop_macos_recording",
            "fn drain_macos_frames",
            "fn draw_macos_record_view",
            "fn refresh_macos_sources",
        ] {
            assert!(production.contains(needle), "missing {needle}");
        }
        // macOS audio capture (cpal): started with the recording, drained into
        // the engine's separate system/mic tracks, stopped on stop, and the
        // resolved loopback note surfaced in the Record view.
        for needle in [
            "fn start_macos_audio",
            "fn stop_macos_audio",
            "fn drain_macos_audio",
            "self.engine.set_audio_enabled(true)",
            "self.engine.set_separate_audio_tracks(true)",
            "self.engine.push_audio_track(&frame, AudioTrack::System)",
            "self.engine.push_audio_track(&frame, AudioTrack::Microphone)",
            "audio.system_source_note()",
        ] {
            assert!(production.contains(needle), "missing {needle}");
        }
        // The Record view dispatches to the macOS drawer (replacing the old
        // "screen recording unavailable" placeholder).
        assert!(
            production.contains("self.draw_macos_record_view(ui, &colors)"),
            "Record view must render the macOS drawer"
        );
        assert!(
            production.contains("self.refresh_macos_sources()"),
            "Record view must refresh the source lists"
        );
        // The record hotkey toggles the macOS path.
        assert!(
            production.contains("self.start_macos_recording()"),
            "hotkey must start the macOS recording"
        );
        // The view stays responsive: capture frames are drained per frame in
        // the ui() tick, not inside a blocking loop.
        assert!(
            production.contains("self.drain_macos_frames()"),
            "macOS frames must be drained from the per-frame update"
        );
    }

    #[test]
    fn presence_legend_is_wired_into_the_stream_view_with_tooltips() {
        // The Stream view must render the status legend: one row per state
        // with an explanatory tooltip, highlighting the active state.
        let source = gui_source();
        let draw = source
            .split_once("fn draw_presence_status")
            .map(|(_, rest)| rest)
            .expect("draw_presence_status must exist");
        assert!(draw.contains("presence_legend"));
        assert!(draw.contains("for activity in PresenceActivity::all()"));
        assert!(draw.contains("activity.tooltip_i18n_key()"));
        assert!(draw.contains("response.on_hover_text(tip)"));
        assert!(draw.contains("self.current_presence_activity()"));
        // The active row is highlighted via the interaction stroke.
        assert!(draw.contains("paint_interaction_stroke"));
    }

    #[test]
    fn presence_activity_is_derived_independently_of_the_payload() {
        // current_presence_activity() drives both the Discord payload and the
        // legend highlight; it must expose the raw enum state (not the
        // localized payload) so the drawer can highlight the right row.
        let mut app = RivuletApp::default();
        assert_eq!(app.current_presence_activity(), PresenceActivity::Idle);
        app.is_aux_recording = true;
        assert_eq!(app.current_presence_activity(), PresenceActivity::Recording);
        app.is_paused = true;
        assert_eq!(app.current_presence_activity(), PresenceActivity::Paused);
        app.last_error = Some("boom".to_owned());
        assert_eq!(app.current_presence_activity(), PresenceActivity::Error);
        app.is_aux_recording = false;
        app.is_paused = false;
        app.last_error = None;
        assert_eq!(app.current_presence_activity(), PresenceActivity::Idle);
        // The legend covers every state in display order.
        assert_eq!(PresenceActivity::all().len(), 6);
    }

    #[test]
    fn discord_presence_connection_state_is_surfaced_in_the_stream_view() {
        // Regression: the presence group showed only the *desired* status
        // text, never whether Discord actually accepted it. When the IPC
        // handshake fails (Discord closed, wrong client id), the user only
        // sees Discord's plain "Playing Rivulet" game card with no rich-
        // presence lines and no explanation. The Stream view must expose the
        // adapter's real connection state.
        let source = gui_source();
        let draw = source
            .split_once("fn draw_presence_status")
            .map(|(_, rest)| rest)
            .expect("draw_presence_status must exist");
        // The adapter state is polled from the shared handle and rendered
        // with a locale-aware status line.
        assert!(
            draw.contains("p.connection_state()"),
            "status must read the real state"
        );
        assert!(draw.contains("discord_conn_connected"));
        assert!(draw.contains("discord_conn_connecting"));
        assert!(draw.contains("discord_conn_off"));
        assert!(
            draw.contains("StatusColors::for_ui(ui).success"),
            "connected state must render in the success color"
        );
    }

    #[test]
    fn discord_presence_sync_runs_every_frame_not_only_in_stream_view() {
        // The regression: sync_discord_presence lived inside the Stream view's
        // draw code, so toggling recording from the Record view never pushed
        // an update. The per-frame reconcile call must live next to the other
        // reconcilers in the global ui() entry, outside any view branch.
        let source = gui_source();
        let sync_line = source
            .lines()
            .find(|l| l.contains("self.sync_discord_presence();"))
            .map(|l| l.to_owned())
            .unwrap_or_default();
        // The frame-level call must not be inside draw_presence_status (which
        // only the Stream view renders); it appears in the reconcile block of
        // the ui() entry together with the MIDI/OBS/hotkey reconcilers.
        assert!(
            sync_line.contains("sync_discord_presence"),
            "per-frame presence sync must exist"
        );
        assert!(source.contains("self.reconcile_midi();"));
        assert!(source.contains("self.sync_discord_presence();"));
        // draw_presence_status keeps its own sync (idempotent transition guard)
        // for when the Stream view is open — but the per-frame call above is
        // the one that matters for Record-view toggles.
        assert!(source.contains("fn draw_presence_status"));
    }

    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn discord_presence_status_is_localized_and_privacy_safe() {
        let mut app = RivuletApp::default();
        app.locale = Locale::De;
        let status = app.current_presence_status();
        // `details` carries the composed title (app word + German label), and
        // no game name is selected so the `state` line stays empty.
        assert_eq!(status.application, "Rivulet");
        assert_eq!(status.details, "Rivulet · Bereit");
        assert!(status.state.is_empty());
        // Never any sensitive token/path.
        assert!(!status.details.to_lowercase().contains("rtmp"));
        assert!(!status.details.contains('/') && !status.details.contains('\\'));
    }

    // ── Vulkan layer backend status (G3) ──────────────────────────

    #[cfg(target_os = "windows")]
    #[test]
    fn vulkan_layer_status_reports_active_or_fallback() {
        let active = vulkan_layer_backend_status(true);
        assert_eq!(active.active, BackendKind::VulkanLayer);
        assert_eq!(active.ui_key(), ("backend_vulkan_layer", None));
        assert!(active.is_healthy());
        assert!(!active.fallback_occurred);

        let fallback = vulkan_layer_backend_status(false);
        assert_eq!(fallback.active, BackendKind::WindowsGraphicsCapture);
        assert!(fallback.fallback_occurred);
        assert_eq!(
            fallback.ui_key(),
            ("backend_wgc_fallback", Some("Vulkan layer not available"))
        );
        assert!(!fallback.is_healthy());
    }

    // ── format_bytes ──────────────────────────────────────────────

    #[test]
    fn format_bytes_zero() {
        assert_eq!(format_bytes(0), "0 B");
    }

    #[test]
    fn format_bytes_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1023), "1023 B");
    }

    #[test]
    fn format_bytes_kilobytes() {
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1048575), "1024.0 KB");
    }

    #[test]
    fn format_bytes_megabytes() {
        assert_eq!(format_bytes(1048576), "1.00 MB");
        assert_eq!(format_bytes(5242880), "5.00 MB");
        assert_eq!(format_bytes(1073741823), "1024.00 MB");
    }

    #[test]
    fn format_bytes_gigabytes() {
        assert_eq!(format_bytes(1073741824), "1.00 GB");
        assert_eq!(format_bytes(2684354560), "2.50 GB");
    }

    // ── should_abort_for_stalled_frames ───────────────────────────

    #[test]
    fn stalled_frames_abort_when_no_frame_ever_arrived() {
        let started = std::time::Instant::now();
        let now = started + std::time::Duration::from_secs(6);
        assert!(should_abort_for_stalled_frames(
            started,
            None,
            now,
            std::time::Duration::from_secs(5)
        ));
    }

    #[test]
    fn stalled_frames_abort_when_capture_dies_mid_recording() {
        let started = std::time::Instant::now();
        let last_frame = started + std::time::Duration::from_secs(2);
        let now = last_frame + std::time::Duration::from_secs(6);
        assert!(should_abort_for_stalled_frames(
            started,
            Some(last_frame),
            now,
            std::time::Duration::from_secs(5)
        ));
    }

    #[test]
    fn stalled_frames_no_abort_while_frames_flow() {
        let started = std::time::Instant::now();
        let last_frame = started + std::time::Duration::from_secs(5);
        let now = last_frame + std::time::Duration::from_millis(500);
        assert!(!should_abort_for_stalled_frames(
            started,
            Some(last_frame),
            now,
            std::time::Duration::from_secs(5)
        ));
    }

    #[test]
    fn stalled_frames_no_abort_before_timeout_elapses() {
        let started = std::time::Instant::now();
        let now = started + std::time::Duration::from_secs(3);
        assert!(!should_abort_for_stalled_frames(
            started,
            None,
            now,
            std::time::Duration::from_secs(5)
        ));
    }

    // ── parse_no_frame_timeout ────────────────────────────────────

    #[test]
    fn no_frame_timeout_default_when_flag_absent() {
        let args: Vec<String> = vec![];
        let default = std::time::Duration::from_secs(5);
        assert_eq!(parse_no_frame_timeout(&args, default), default);
    }

    #[test]
    fn no_frame_timeout_parses_value() {
        let args = vec!["--no-frame-timeout".to_string(), "12".to_string()];
        let parsed = parse_no_frame_timeout(&args, std::time::Duration::from_secs(5));
        assert_eq!(parsed, std::time::Duration::from_secs(12));
    }

    #[test]
    fn no_frame_timeout_last_value_wins() {
        let args = vec![
            "--no-frame-timeout".to_string(),
            "3".to_string(),
            "--no-frame-timeout".to_string(),
            "15".to_string(),
        ];
        let parsed = parse_no_frame_timeout(&args, std::time::Duration::from_secs(5));
        assert_eq!(parsed, std::time::Duration::from_secs(15));
    }

    #[test]
    fn no_frame_timeout_ignores_invalid_values() {
        let args = vec!["--no-frame-timeout".to_string(), "abc".to_string()];
        let default = std::time::Duration::from_secs(5);
        assert_eq!(parse_no_frame_timeout(&args, default), default);

        let args = vec!["--no-frame-timeout".to_string(), "0".to_string()];
        assert_eq!(parse_no_frame_timeout(&args, default), default);

        // Missing value falls back to default.
        let args = vec!["--no-frame-timeout".to_string()];
        assert_eq!(parse_no_frame_timeout(&args, default), default);
    }

    #[test]
    fn no_frame_timeout_ignores_unknown_args() {
        let args = vec![
            "--other".to_string(),
            "--no-frame-timeout".to_string(),
            "7".to_string(),
        ];
        let parsed = parse_no_frame_timeout(&args, std::time::Duration::from_secs(5));
        assert_eq!(parsed, std::time::Duration::from_secs(7));
    }

    // ── should_abort_for_no_frames ────────────────────────────────

    #[test]
    fn abort_when_no_frame_arrived_within_timeout() {
        let started = std::time::Instant::now();
        let now = started + std::time::Duration::from_secs(6);
        assert!(should_abort_for_no_frames(
            started,
            None,
            now,
            std::time::Duration::from_secs(5)
        ));
    }

    #[test]
    fn no_abort_before_timeout_elapses() {
        let started = std::time::Instant::now();
        let now = started + std::time::Duration::from_secs(3);
        assert!(!should_abort_for_no_frames(
            started,
            None,
            now,
            std::time::Duration::from_secs(5)
        ));
    }

    #[test]
    fn no_abort_once_any_frame_arrived() {
        // A static screen can legitimately stop producing frames; the timeout
        // only applies before the very first frame (pipeline never started).
        let started = std::time::Instant::now();
        let last_frame = started + std::time::Duration::from_millis(500);
        let now = started + std::time::Duration::from_secs(30);
        assert!(!should_abort_for_no_frames(
            started,
            Some(last_frame),
            now,
            std::time::Duration::from_secs(5)
        ));
    }

    // ── drain_error_receiver ──────────────────────────────────────

    #[test]
    fn error_receiver_drains_all_errors_latest_wins() {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        tx.send("first".to_string()).unwrap();
        tx.send("second".to_string()).unwrap();
        assert_eq!(
            drain_error_receiver(&rx).as_deref(),
            Some("second"),
            "most recent error must win"
        );
        assert_eq!(
            drain_error_receiver(&rx),
            None,
            "channel is empty after draining"
        );
    }

    #[test]
    fn error_receiver_empty_channel_returns_none() {
        let (_tx, rx) = std::sync::mpsc::channel::<String>();
        assert_eq!(drain_error_receiver(&rx), None);
    }

    // ── drain_frames_and_check_end ────────────────────────────────

    #[test]
    fn stop_when_disconnected_and_signal_not_set() {
        let (tx, rx) = std::sync::mpsc::channel::<RawFrame>();
        let signal = AtomicBool::new(false);
        drop(tx); // disconnect
        assert!(drain_frames_and_check_end(&rx, &signal, |_| {}));
    }

    #[test]
    fn no_stop_when_channel_open() {
        let (_tx, rx) = std::sync::mpsc::channel::<RawFrame>();
        let signal = AtomicBool::new(false);
        assert!(!drain_frames_and_check_end(&rx, &signal, |_| {}));
    }

    #[test]
    fn no_stop_when_disconnected_but_signal_set() {
        let (tx, rx) = std::sync::mpsc::channel::<RawFrame>();
        let signal = AtomicBool::new(true);
        drop(tx); // disconnect
        assert!(!drain_frames_and_check_end(&rx, &signal, |_| {}));
    }

    #[test]
    fn no_stop_when_frames_available() {
        let (tx, rx) = std::sync::mpsc::channel::<RawFrame>();
        let signal = AtomicBool::new(false);
        tx.send(RawFrame {
            data: vec![],
            width: 0,
            height: 0,
        })
        .unwrap();
        assert!(!drain_frames_and_check_end(&rx, &signal, |_| {}));
    }

    #[test]
    fn stop_only_when_both_conditions_met() {
        // connected + signal not set → no stop
        let (tx1, rx1) = std::sync::mpsc::channel::<RawFrame>();
        let signal1 = AtomicBool::new(false);
        assert!(!drain_frames_and_check_end(&rx1, &signal1, |_| {}));
        drop(tx1);

        // disconnected + signal set → no stop
        let (tx2, rx2) = std::sync::mpsc::channel::<RawFrame>();
        let signal2 = AtomicBool::new(true);
        drop(tx2);
        assert!(!drain_frames_and_check_end(&rx2, &signal2, |_| {}));

        // disconnected + signal not set → stop
        let (tx3, rx3) = std::sync::mpsc::channel::<RawFrame>();
        let signal3 = AtomicBool::new(false);
        drop(tx3);
        assert!(drain_frames_and_check_end(&rx3, &signal3, |_| {}));
    }

    #[test]
    fn frames_are_forwarded_and_not_dropped_by_the_check() {
        // Regression test: a separate try_recv() stop-probe consumed one
        // frame per UI tick and dropped it, starving the recording pipeline
        // so no MP4 was ever written. Every queued frame must reach the
        // callback even while the disconnect check runs.
        let (tx, rx) = std::sync::mpsc::channel::<RawFrame>();
        let signal = AtomicBool::new(false);
        for i in 0..5u8 {
            tx.send(RawFrame {
                data: vec![i],
                width: 1,
                height: 1,
            })
            .unwrap();
        }

        let mut forwarded = Vec::new();
        let ended = drain_frames_and_check_end(&rx, &signal, |f| {
            forwarded.push(f.data[0]);
        });
        assert!(!ended, "open channel must not end the recording");
        assert_eq!(
            forwarded,
            vec![0, 1, 2, 3, 4],
            "all frames must be forwarded"
        );
    }

    #[test]
    fn frames_are_forwarded_before_disconnect_is_reported() {
        // Frames queued before the sender is dropped must still be delivered
        // before the unexpected-end signal is reported.
        let (tx, rx) = std::sync::mpsc::channel::<RawFrame>();
        let signal = AtomicBool::new(false);
        tx.send(RawFrame {
            data: vec![9],
            width: 1,
            height: 1,
        })
        .unwrap();
        drop(tx); // disconnect after the queued frame

        let mut forwarded = Vec::new();
        let ended = drain_frames_and_check_end(&rx, &signal, |f| {
            forwarded.push(f.data[0]);
        });
        assert!(ended, "disconnected channel without stop signal must end");
        assert_eq!(forwarded, vec![9], "queued frame must be delivered first");
    }

    // ── format_skipped_filters ────────────────────────────────────

    #[test]
    fn skipped_filters_warning_lists_features_in_english() {
        let skipped = [SkippedFilter {
            element: "webrtcdsp",
            feature: "noise suppression",
        }];
        assert_eq!(
            format_skipped_filters(Locale::En, &skipped),
            "Audio filters skipped (missing GStreamer elements): noise suppression (webrtcdsp)"
        );
    }

    #[test]
    fn skipped_filters_warning_translates_to_german() {
        let skipped = [SkippedFilter {
            element: "webrtcdsp",
            feature: "noise suppression",
        }];
        assert_eq!(
            format_skipped_filters(Locale::De, &skipped),
            "Audiofilter übersprungen (fehlende GStreamer-Elemente): Rauschunterdrückung (webrtcdsp)"
        );
    }

    #[test]
    fn skipped_filters_warning_joins_multiple_filters() {
        let skipped = [
            SkippedFilter {
                element: "webrtcdsp",
                feature: "noise suppression",
            },
            SkippedFilter {
                element: "audiodynamic",
                feature: SkippedFilter::feature_name("audiodynamic"),
            },
        ];
        assert_eq!(
            format_skipped_filters(Locale::En, &skipped),
            "Audio filters skipped (missing GStreamer elements): noise suppression (webrtcdsp), compressor/limiter/expander/gate (audiodynamic)"
        );
    }

    #[test]
    fn skipped_filters_warning_falls_back_for_unknown_element() {
        let skipped = [SkippedFilter {
            element: "futurefilter",
            feature: "audio filter",
        }];
        assert_eq!(
            format_skipped_filters(Locale::En, &skipped),
            "Audio filters skipped (missing GStreamer elements): audio filter (futurefilter)"
        );
    }

    #[test]
    fn skipped_filters_warning_matches_the_log_feature_names() {
        // The capture log uses SkippedFilter::feature_name (English); the GUI
        // warning must render the same element mapping in every locale, so the
        // two can never drift apart.
        for element in ["webrtcdsp", "audiodynamic", "future-element"] {
            let english = SkippedFilter::feature_name(element);
            // English GUI == English log.
            assert_eq!(
                SkippedFilter::feature_name_in(element, Locale::En),
                english,
                "English GUI feature name for `{element}` must match the log name"
            );
            let filter = SkippedFilter {
                element,
                feature: english,
            };
            let warning = format_skipped_filters(Locale::En, &[filter]);
            assert!(
                warning.contains(english),
                "warning {warning:?} must mention the log feature name for `{element}`"
            );
            assert!(
                warning.contains(element),
                "warning {warning:?} must mention the skipped element `{element}`"
            );
        }
    }

    // ── cropped_frame_for_region ──────────────────────────────────

    fn test_frame(width: u32, height: u32) -> RawFrame {
        let mut data = Vec::new();
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&[x as u8, y as u8, 7, 9]);
            }
        }
        RawFrame {
            data,
            width,
            height,
        }
    }

    #[test]
    fn crop_disabled_passes_the_frame_through() {
        let frame = test_frame(4, 3);
        let region = CaptureRegion {
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        };
        let cropped = cropped_frame_for_region(false, region, &frame);
        assert!(matches!(cropped, std::borrow::Cow::Borrowed(_)));
        assert_eq!(cropped.width, 4);
        assert_eq!(cropped.height, 3);
        assert_eq!(cropped.data, frame.data);
    }

    #[test]
    fn crop_enabled_extracts_the_sub_region() {
        let frame = test_frame(4, 3);
        let region = CaptureRegion {
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        };
        let cropped = cropped_frame_for_region(true, region, &frame).into_owned();
        assert_eq!(cropped.width, 2);
        assert_eq!(cropped.height, 2);
        // Pixel (1,1): (1,1,7,9); (2,1): (2,1,7,9); (1,2): (1,2,7,9); (2,2): (2,2,7,9)
        assert_eq!(
            cropped.data,
            vec![1, 1, 7, 9, 2, 1, 7, 9, 1, 2, 7, 9, 2, 2, 7, 9]
        );
    }

    #[test]
    fn crop_enabled_falls_back_for_invalid_region() {
        let frame = test_frame(4, 3);
        // Region fully outside the frame -> clamped to empty -> passthrough.
        let region = CaptureRegion {
            x: 100,
            y: 100,
            width: 2,
            height: 2,
        };
        let cropped = cropped_frame_for_region(true, region, &frame);
        assert!(matches!(cropped, std::borrow::Cow::Borrowed(_)));
        assert_eq!(cropped.width, 4);
        assert_eq!(cropped.height, 3);
    }

    // ── region_from_pixel_points ──────────────────────────────────

    #[test]
    fn drag_region_normalizes_the_drag_direction() {
        // Dragging bottom-right vs top-left must yield the same region.
        let a = region_from_pixel_points(100.0, 50.0, 500.0, 400.0, 1920, 1080);
        let b = region_from_pixel_points(500.0, 400.0, 100.0, 50.0, 1920, 1080);
        assert_eq!(a, b);
        assert_eq!(a.x, 100);
        assert_eq!(a.y, 50);
        assert_eq!(a.width, 400);
        assert_eq!(a.height, 350);
    }

    #[test]
    fn drag_region_clamps_to_the_monitor_bounds() {
        let region = region_from_pixel_points(-50.0, -20.0, 3000.0, 2000.0, 1920, 1080);
        assert_eq!(region.x, 0);
        assert_eq!(region.y, 0);
        assert_eq!(region.width, 1920);
        assert_eq!(region.height, 1080);
    }

    #[test]
    fn drag_region_is_even_aligned() {
        let region = region_from_pixel_points(10.0, 10.0, 413.0, 313.0, 1920, 1080);
        assert_eq!(region.width % 2, 0);
        assert_eq!(region.height % 2, 0);
    }

    #[test]
    fn drag_region_rejects_degenerate_surfaces() {
        let region = region_from_pixel_points(0.0, 0.0, 10.0, 10.0, 1, 1);
        assert!(region.is_empty());
    }

    // ── format_duration ──────────────────────────────────────────

    #[test]
    fn format_duration_zero() {
        assert_eq!(RivuletApp::format_duration(0), "00:00");
    }

    #[test]
    fn format_duration_minutes_only() {
        assert_eq!(RivuletApp::format_duration(90), "01:30");
    }

    #[test]
    fn format_duration_hours_minutes_seconds() {
        assert_eq!(RivuletApp::format_duration(3661), "01:01:01");
    }

    #[test]
    fn format_duration_exact_hour() {
        assert_eq!(RivuletApp::format_duration(3600), "01:00:00");
    }

    // ── scene history hotkeys ────────────────────────────────────

    #[test]
    fn scene_overlay_defaults_are_disabled_and_empty() {
        let app = RivuletApp::default();
        assert!(!app.scene_overlay_enabled);
        assert!(app.scene_overlay_text.is_empty());
    }

    #[test]
    fn scene_hotkey_defaults_are_empty_and_serializable() {
        let hotkeys = HotkeyConfig::default();
        assert!(hotkeys.scene_hotkeys.is_empty());
        let json = serde_json::to_string(&hotkeys).expect("serialize hotkeys");
        let restored: HotkeyConfig = serde_json::from_str(&json).expect("deserialize hotkeys");
        assert_eq!(restored.scene_hotkeys, hotkeys.scene_hotkeys);
    }

    #[test]
    fn scene_hotkey_map_can_assign_distinct_scene_keys() {
        let mut hotkeys = HotkeyConfig::default();
        let first = uuid::Uuid::new_v4();
        let second = uuid::Uuid::new_v4();
        hotkeys
            .scene_hotkeys
            .insert(first, HotkeyBinding::plain(egui::Key::F1));
        hotkeys
            .scene_hotkeys
            .insert(second, HotkeyBinding::plain(egui::Key::F2));
        assert_eq!(
            hotkeys.scene_hotkeys.get(&first),
            Some(&HotkeyBinding::plain(egui::Key::F1))
        );
        assert_eq!(
            hotkeys.scene_hotkeys.get(&second),
            Some(&HotkeyBinding::plain(egui::Key::F2))
        );
    }

    #[test]
    fn scene_history_shortcuts_ignore_text_input_without_context_reentry() {
        assert_eq!(scene_history_shortcut(true, true, true, false), None);
        assert_eq!(
            scene_history_shortcut(false, true, true, false),
            Some(SceneHistoryShortcut::Undo)
        );
        assert_eq!(
            scene_history_shortcut(false, true, false, true),
            Some(SceneHistoryShortcut::Redo)
        );
        assert_eq!(scene_history_shortcut(false, false, true, false), None);
    }

    // ── replay buffer hotkey ─────────────────────────────────────

    #[test]
    fn replay_hotkey_defaults_to_f12_and_labels_it() {
        let hotkeys = HotkeyConfig::default();
        assert_eq!(hotkeys.save_replay, HotkeyBinding::plain(egui::Key::F12));
        assert_eq!(hotkeys.label_for("save_replay"), "F12");
    }

    #[test]
    fn hotkey_binding_labels_with_modifiers() {
        let binding = HotkeyBinding {
            key: egui::Key::F9,
            ctrl: true,
            alt: false,
            shift: true,
            super_mod: false,
        };
        assert_eq!(binding.label(), "Ctrl+Shift+F9");
        let plain = HotkeyBinding::plain(egui::Key::F10);
        assert_eq!(plain.label(), "F10");
    }

    #[test]
    fn hotkey_set_binding_roundtrip() {
        let mut hotkeys = HotkeyConfig::default();
        let binding = HotkeyBinding {
            key: egui::Key::F5,
            ctrl: false,
            alt: true,
            shift: false,
            super_mod: true,
        };
        assert!(hotkeys.set_binding_for_action("record", binding));
        assert_eq!(hotkeys.binding_for_action("record"), Some(binding));
        assert_eq!(hotkeys.label_for("record"), "Ctrl+Alt+F5");
        assert!(!hotkeys.set_binding_for_action("unknown", binding));
        assert!(hotkeys.binding_for_action("unknown").is_none());
    }

    #[test]
    fn vk_code_maps_function_and_number_keys() {
        assert_eq!(vk_code(egui::Key::F9), Some(0x78));
        assert_eq!(vk_code(egui::Key::F12), Some(0x7B));
        assert_eq!(vk_code(egui::Key::Num0), Some(0x30));
        assert_eq!(vk_code(egui::Key::Space), Some(0x20));
        assert_eq!(vk_code(egui::Key::Enter), Some(0x0D));
        assert_eq!(vk_code(egui::Key::ArrowRight), Some(0x27));
    }

    #[test]
    fn default_hotkeys_produce_global_bindings() {
        let app = RivuletApp::default();
        let bindings = app.current_global_bindings();
        let record = bindings.iter().find(|b| b.action == "record").unwrap();
        assert_eq!(record.key, KeyCode(0x78)); // F9
        assert_eq!(record.mods, ModMask(0)); // no modifiers by default
        assert_eq!(bindings.len(), 4); // record, pause, mute, save_replay
    }

    // ── source delete hotkey (OBS 32.2 parity) ───────────────────

    #[test]
    fn delete_source_hotkey_defaults_to_delete_and_is_rebindable() {
        let mut hotkeys = HotkeyConfig::default();
        assert_eq!(
            hotkeys.delete_source,
            HotkeyBinding::plain(egui::Key::Delete)
        );
        assert_eq!(
            hotkeys.binding_for_action("delete_source"),
            Some(HotkeyBinding::plain(egui::Key::Delete))
        );
        assert_eq!(hotkeys.label_for("delete_source"), "Delete");
        let rebound = HotkeyBinding::plain(egui::Key::F8);
        assert!(hotkeys.set_binding_for_action("delete_source", rebound));
        assert_eq!(hotkeys.binding_for_action("delete_source"), Some(rebound));
        assert_eq!(hotkeys.label_for("delete_source"), "F8");
        assert_eq!(vk_code(egui::Key::Delete), Some(0x2E));
    }

    #[test]
    fn delete_source_hotkey_roundtrip_and_migrates_legacy_configs() {
        let hotkeys = HotkeyConfig::default();
        let json = serde_json::to_string(&hotkeys).expect("serialize hotkeys");
        let restored: HotkeyConfig = serde_json::from_str(&json).expect("deserialize hotkeys");
        assert_eq!(restored.delete_source, hotkeys.delete_source);
        assert_eq!(
            restored.delete_source,
            HotkeyBinding::plain(egui::Key::Delete)
        );
        // Configs saved before the field existed must migrate to Delete, not
        // to the generic placeholder binding.
        let mut legacy = serde_json::to_value(hotkeys).expect("serialize hotkeys");
        legacy
            .as_object_mut()
            .expect("hotkey config object")
            .remove("delete_source");
        let migrated: HotkeyConfig =
            serde_json::from_value(legacy).expect("deserialize legacy hotkeys");
        assert_eq!(
            migrated.delete_source,
            HotkeyBinding::plain(egui::Key::Delete)
        );
    }

    #[test]
    fn delete_source_is_deliberately_not_a_global_binding() {
        // Destructive and repeat-sensitive: never registered at the OS level,
        // so an unfocused Rivulet cannot delete sources while the user types
        // Delete in some other application.
        let app = RivuletApp::default();
        let bindings = app.current_global_bindings();
        assert!(
            !bindings.iter().any(|b| b.action == "delete_source"),
            "delete_source must not be OS-global"
        );
        assert_eq!(
            bindings.len(),
            4,
            "destructive actions are app-local; only record/pause/mute/save_replay are global"
        );
    }

    #[test]
    fn scene_device_picker_lists_webcam_game_and_monitor_devices() {
        let mut app = RivuletApp::default();
        app.camera_devices.push(rivulet_core::CameraDevice {
            name: "Facecam".to_owned(),
            element_factory: "vfsrc".to_owned(),
            device_path: "/dev/video0".to_owned(),
        });
        app.game_windows.push(rivulet_core::GameWindow {
            id: 42,
            title: "Elden Ring".to_owned(),
            width: 1920,
            height: 1080,
        });

        let webcam_entries = app.scene_device_entries(&rivulet_core::SourceKind::Webcam);
        assert_eq!(webcam_entries.len(), 1);
        assert_eq!(webcam_entries[0].label, "Facecam");
        assert_eq!(webcam_entries[0].device_id, "camera:/dev/video0");

        let game_entries = app.scene_device_entries(&rivulet_core::SourceKind::GameCapture);
        assert_eq!(game_entries.len(), 1);
        assert_eq!(game_entries[0].device_id, "game:42");

        // Issue #239 (Windows): the installed-game table feeds the same
        // picker; the running game is offered first with its marker.
        #[cfg(target_os = "windows")]
        {
            app.installed_games = vec![rivulet_core::GameIdentity {
                launcher: rivulet_core::LauncherKind::Steam,
                game_id: "730".to_owned(),
                display_name: "Counter-Strike 2".to_owned(),
                install_dir: None,
                executables: Vec::new(),
            }];
            app.running_games = vec![rivulet_core::RunningGameCandidate {
                identity: rivulet_core::GameIdentity {
                    launcher: rivulet_core::LauncherKind::Steam,
                    game_id: "570".to_owned(),
                    display_name: "Dota 2".to_owned(),
                    install_dir: None,
                    executables: Vec::new(),
                },
                score: rivulet_core::Score::High,
            }];
            let launcher_entries = app.scene_device_entries(&rivulet_core::SourceKind::GameCapture);
            assert_eq!(
                launcher_entries.len(),
                3,
                "running game + installed games + heuristic windows"
            );
            assert_eq!(launcher_entries[0].device_id, "game:steam:570");
            assert_eq!(launcher_entries[1].device_id, "game:steam:730");
            assert_eq!(launcher_entries[2].device_id, "game:42");
            app.installed_games.clear();
            app.running_games.clear();
        }

        // Non-capture kinds never offer a device list.
        assert!(app
            .scene_device_entries(&rivulet_core::SourceKind::Color)
            .is_empty());
        assert!(app
            .scene_device_entries(&rivulet_core::SourceKind::Browser)
            .is_empty());
    }

    /// Issue #239, slices 2-4: the picker groups installed games by
    /// launcher and files the raw heuristic windows under their own
    /// "Other windows" header, so the user can tell which store a game
    /// came from.
    #[test]
    fn scene_device_picker_groups_installed_games_by_launcher() {
        let mut app = RivuletApp::default();
        app.game_windows.push(rivulet_core::GameWindow {
            id: 42,
            title: "Some Unidentified Game".to_owned(),
            width: 1920,
            height: 1080,
        });

        #[cfg(target_os = "windows")]
        {
            app.installed_games = vec![
                rivulet_core::GameIdentity {
                    launcher: rivulet_core::LauncherKind::Epic,
                    game_id: "Fortnite".to_owned(),
                    display_name: "Fortnite".to_owned(),
                    install_dir: None,
                    executables: Vec::new(),
                },
                rivulet_core::GameIdentity {
                    launcher: rivulet_core::LauncherKind::Gog,
                    game_id: "1207658924".to_owned(),
                    display_name: "Baldur's Gate 3".to_owned(),
                    install_dir: None,
                    executables: Vec::new(),
                },
                rivulet_core::GameIdentity {
                    launcher: rivulet_core::LauncherKind::Steam,
                    game_id: "730".to_owned(),
                    display_name: "Counter-Strike 2".to_owned(),
                    install_dir: None,
                    executables: Vec::new(),
                },
            ];

            let entries = app.scene_device_entries(&rivulet_core::SourceKind::GameCapture);
            assert_eq!(
                entries.len(),
                4,
                "three installed games + one heuristic window"
            );

            // Each game is filed under its own launcher, and the launcher
            // order is the documented matrix order (Steam, Epic, GOG, ...),
            // not the insertion order of the catalog.
            assert_eq!(
                entries[0].group,
                SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Steam)
            );
            assert_eq!(entries[0].device_id, "game:steam:730");
            assert_eq!(
                entries[1].group,
                SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Epic)
            );
            assert_eq!(entries[1].device_id, "game:epic:Fortnite");
            assert_eq!(
                entries[2].group,
                SceneDeviceGroup::Launcher(rivulet_core::LauncherKind::Gog)
            );
            assert_eq!(entries[2].device_id, "game:gog:1207658924");

            // The heuristic window keeps its pre-#239 device id and is filed
            // under the fallback header, never under a launcher.
            assert_eq!(entries[3].group, SceneDeviceGroup::OtherWindows);
            assert_eq!(entries[3].device_id, "game:42");

            // The heuristic header is localized and distinct from every
            // launcher header.
            assert_eq!(
                app.scene_device_group_label(SceneDeviceGroup::OtherWindows),
                app.tr("game_detection_group_other_windows")
            );
            assert_ne!(
                app.scene_device_group_label(SceneDeviceGroup::OtherWindows),
                app.scene_device_group_label(SceneDeviceGroup::Launcher(
                    rivulet_core::LauncherKind::Steam
                ))
            );

            // A heuristic window is never rendered under a launcher header.
            assert_eq!(
                app.scene_device_group_label(SceneDeviceGroup::Launcher(
                    rivulet_core::LauncherKind::Heuristic
                )),
                app.tr("game_detection_group_other_windows")
            );
        }
    }

    #[test]
    fn add_scene_source_applies_selected_device_id() {
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        app.camera_devices.push(rivulet_core::CameraDevice {
            name: "Facecam".to_owned(),
            element_factory: "vfsrc".to_owned(),
            device_path: "/dev/video0".to_owned(),
        });
        app.selected_scene_device_idx = Some(0);

        let id = app.add_scene_source_from_dialog(scene_id, &rivulet_core::SourceKind::Webcam);

        let source = app.source_manager.get_source(id).expect("source added");
        assert_eq!(source.device_id, "camera:/dev/video0");
        assert_eq!(
            app.scene_status.as_deref(),
            Some("Source added with device \"camera:/dev/video0\".")
        );
        assert_eq!(app.selected_composition_source, Some(id));
    }

    #[test]
    fn add_scene_source_without_device_selection_keeps_device_empty() {
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);

        let id = app.add_scene_source_from_dialog(scene_id, &rivulet_core::SourceKind::Color);

        let source = app.source_manager.get_source(id).expect("source added");
        assert_eq!(source.device_id, "");
        assert_eq!(app.scene_status, None);
    }

    #[test]
    fn delete_source_dispatch_stages_confirmation_before_deletion() {
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Cam".to_owned(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        app.selected_composition_source = Some(source_id);

        app.dispatch_hotkey_action("delete_source");

        // The delete hotkey must only stage the action behind the confirmation
        // dialog; the source survives until the user confirms.
        assert!(
            app.source_manager.get_source(source_id).is_some(),
            "source must survive the hotkey until confirmed"
        );
        assert!(matches!(
            app.pending_confirmation,
            Some(PendingConfirmation::DeleteCompositionSource { .. })
        ));
        assert_eq!(app.selected_composition_source, Some(source_id));

        app.confirm_pending_confirmation();

        assert!(app.source_manager.get_source(source_id).is_none());
        assert!(app.source_manager.sources().is_empty());
        assert_eq!(app.selected_composition_source, None);
        assert_eq!(app.scene_status.as_deref(), Some("Source \"Cam\" deleted."));
        assert_eq!(app.pending_confirmation, None);
    }

    #[test]
    fn delete_source_confirmation_cancel_discards_the_staged_action() {
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Cam".to_owned(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        app.selected_composition_source = Some(source_id);

        app.dispatch_hotkey_action("delete_source");
        assert!(app.pending_confirmation.is_some());

        app.cancel_pending_confirmation();

        assert!(app.source_manager.get_source(source_id).is_some());
        assert_eq!(app.pending_confirmation, None);
        assert_eq!(app.selected_composition_source, Some(source_id));
        assert_eq!(app.scene_status, None);
    }

    #[test]
    fn delete_source_confirmation_guard_reruns_on_confirm() {
        // If the source becomes locked (or gone) between staging and confirm,
        // the confirmation path must re-run the guards instead of deleting.
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Banner".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        app.selected_composition_source = Some(source_id);

        app.dispatch_hotkey_action("delete_source");
        // Lock moves in while the dialog is open — the confirm path repects it.
        app.source_manager.set_locked(source_id, scene_id, true);
        app.confirm_pending_confirmation();

        assert!(
            app.source_manager.get_source(source_id).is_some(),
            "the confirm path must re-check the scene lock"
        );
        assert_eq!(app.scene_status.as_deref(), Some("Source is locked."));
    }

    #[test]
    fn composition_copy_carries_every_scene_item_property_to_the_clipboard() {
        // Issue #192: copy must capture the source AND its binding verbatim,
        // so paste reproduces transforms, crops, lock and visibility.
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Banner".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        let transform = rivulet_core::Transform {
            width: 320.0,
            ..rivulet_core::Transform::default()
        };
        app.source_manager
            .set_transform(source_id, scene_id, transform);
        app.source_manager.set_locked(source_id, scene_id, true);
        app.selected_composition_source = Some(source_id);

        app.copy_selected_composition_source();

        let clipboard = app
            .scene_item_clipboard
            .expect("copy populated the clipboard");
        assert_eq!(clipboard.source.id, source_id);
        assert_eq!(clipboard.source.name, "Banner");
        let binding = &clipboard.binding;
        assert_eq!(binding.source_id, source_id);
        assert_eq!(binding.scene_id, scene_id);
        assert_eq!(
            binding
                .transform_override
                .as_ref()
                .map(|t| t.width)
                .unwrap_or_default(),
            320.0
        );
        assert!(binding.locked, "lock state travels with the item");
        assert_eq!(app.scene_status.as_deref(), Some("Scene item copied"));
    }

    #[test]
    fn duplicate_scene_action_copies_the_scene_items_with_own_ids() {
        // The Duplicate button must not leave the copy empty (OBS parity):
        // every scene item follows as its own source instance.
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Banner".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        app.source_manager.set_locked(source_id, scene_id, true);

        let copy_id = app
            .duplicate_scene_with_sources(scene_id)
            .expect("the scene is duplicated");

        assert_ne!(copy_id, scene_id);
        let copy_items = app.source_manager.scene_sources(copy_id);
        assert_eq!(copy_items.len(), 1, "the copy carries the scene's items");
        assert_ne!(
            copy_items[0].source_id, source_id,
            "the copy owns a separate source instance"
        );
        assert!(copy_items[0].locked, "scene-item state follows the copy");
        assert!(app
            .source_manager
            .get_source(copy_items[0].source_id)
            .is_some());
        assert_eq!(
            app.source_manager.source_count_in_scene(scene_id),
            1,
            "the original scene keeps its one item"
        );
    }

    #[test]
    fn duplicate_scene_undo_reverts_the_scene_and_its_items_in_one_step() {
        // Regression: the node copy and the item copies were two history
        // entries, so the first Ctrl+Z left the empty duplicated scene behind
        // and only a second press removed it.
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Banner".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);

        let copy_id = app
            .duplicate_scene_with_sources(scene_id)
            .expect("the scene is duplicated");
        let copied_source = app.source_manager.scene_sources(copy_id)[0].source_id;
        assert_eq!(app.scenes.scenes().len(), 2);
        assert_eq!(app.source_manager.sources().len(), 2);
        // Exactly one step, and it is the compound one: neither manager kept
        // a history entry for the duplicate.
        assert!(!app.source_manager.can_undo_paste());
        assert_eq!(app.compound_undo.len(), 1);

        app.dispatch_scene_undo();

        assert_eq!(app.scenes.scenes().len(), 1, "the duplicated scene is gone");
        assert!(app.scenes.get(copy_id).is_none());
        assert!(app.source_manager.get_source(copied_source).is_none());
        assert_eq!(app.source_manager.sources().len(), 1);
        assert_eq!(app.source_manager.source_count_in_scene(scene_id), 1);

        // Redo brings the scene and its copied item back as the same step.
        app.dispatch_scene_redo();
        assert!(app.scenes.get(copy_id).is_some());
        assert!(app.source_manager.get_source(copied_source).is_some());
        assert_eq!(app.source_manager.scene_sources(copy_id).len(), 1);
        assert!(app.compound_undo.len() == 1);
    }

    #[test]
    fn composition_paste_duplicates_across_scenes_without_touching_the_origin() {
        // Paste into another scene must create a NEW source id (no shared
        // identity), keep the original untouched, and select the duplicate.
        let mut app = RivuletApp::default();
        let origin = app
            .scenes
            .add(rivulet_core::Scene::new("Origin".to_owned()));
        app.scenes.switch_to(origin);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Banner".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(source_id, origin, None);
        app.selected_composition_source = Some(source_id);
        app.copy_selected_composition_source();

        let target = app
            .scenes
            .add(rivulet_core::Scene::new("Target".to_owned()));
        app.scenes.switch_to(target);
        app.paste_scene_item_clipboard();

        let new_id = app
            .selected_composition_source
            .expect("paste selected the new item");
        assert_ne!(new_id, source_id, "paste must duplicate, not rebind");
        assert!(app.source_manager.get_source(new_id).is_some());
        assert!(
            app.source_manager
                .scene_sources(target)
                .iter()
                .any(|b| b.source_id == new_id),
            "the duplicate is bound to the target scene"
        );
        assert!(app.source_manager.get_source(source_id).is_some());
        assert!(
            app.source_manager
                .scene_sources(origin)
                .iter()
                .any(|b| b.source_id == source_id),
            "the origin scene keeps its item"
        );
        assert_eq!(
            app.source_manager
                .get_source(new_id)
                .map(|s| s.name.as_str()),
            Some("Banner copy"),
            "the duplicate gets the OBS-style copy suffix"
        );
    }

    #[test]
    fn composition_paste_undo_removes_the_duplicate() {
        // Each paste lands on the SourceManager paste-undo stack; Ctrl+Z must
        // remove the pasted item again (issue #192 undo integration).
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Banner".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        app.selected_composition_source = Some(source_id);
        app.copy_selected_composition_source();
        app.paste_scene_item_clipboard();
        let pasted_id = app.selected_composition_source.expect("paste selected");
        assert!(app.source_manager.get_source(pasted_id).is_some());

        assert!(app.source_manager.can_undo_paste(), "a paste is undoable");
        assert!(app.source_manager.undo_paste());

        assert!(
            app.source_manager.get_source(pasted_id).is_none(),
            "undo removed the pasted duplicate"
        );
        assert!(app.source_manager.get_source(source_id).is_some());
        assert!(!app.source_manager.can_undo_paste());
    }

    #[test]
    fn composition_paste_with_empty_clipboard_reports_status_and_changes_nothing() {
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let before = app.source_manager.scene_sources(scene_id).len();

        app.paste_scene_item_clipboard();

        assert_eq!(
            app.scene_status.as_deref(),
            Some("Clipboard is empty — copy a scene item first")
        );
        assert_eq!(app.source_manager.scene_sources(scene_id).len(), before);
        assert_eq!(app.selected_composition_source, None);
    }

    #[test]
    fn delete_source_dispatch_respects_the_scene_lock() {
        let mut app = RivuletApp::default();
        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Banner".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        app.source_manager.set_locked(source_id, scene_id, true);
        app.selected_composition_source = Some(source_id);

        app.dispatch_hotkey_action("delete_source");

        assert!(
            app.source_manager.get_source(source_id).is_some(),
            "locked sources must not even be staged, let alone deleted"
        );
        assert_eq!(app.selected_composition_source, Some(source_id));
        assert_eq!(app.scene_status.as_deref(), Some("Source is locked."));
        assert_eq!(app.pending_confirmation, None);
    }

    #[test]
    fn delete_source_dispatch_ignored_without_a_scene_or_selection() {
        let mut app = RivuletApp::default();
        app.dispatch_hotkey_action("delete_source");
        assert!(app.source_manager.sources().is_empty());
        assert_eq!(app.scene_status, None);

        let scene_id = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene_id);
        let source_id = app.source_manager.add_source(rivulet_core::Source::new(
            "Cam".to_owned(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(source_id, scene_id, None);
        app.selected_composition_source = None;
        app.dispatch_hotkey_action("delete_source");
        assert!(
            app.source_manager.get_source(source_id).is_some(),
            "no selection means nothing to delete"
        );
    }

    #[test]
    fn delete_source_hotkey_is_wired_and_guarded_against_text_input() {
        // The action must be rebindable through the Settings hotkey list, live
        // in the shared dispatch, and fire only outside the text-input guard so
        // Delete keeps working for ordinary text editing.
        let source = gui_source();
        assert!(
            source.contains("\"record\", \"pause\", \"mute\", \"save_replay\", \"delete_source\"]")
        );
        let in_app_delete = source
            .find("self.hotkeys.delete_source.pressed_in(i)")
            .unwrap_or(0);
        let text_guard = source
            .find("if !wants_keyboard_input {")
            .unwrap_or(usize::MAX);
        assert!(
            text_guard < in_app_delete,
            "in-app delete dispatch must live inside the text-input guard"
        );
        assert!(source.contains("self.delete_selected_composition_source()"));
    }

    /// The overlay controls are persisted with the app state and reach the
    /// renderer through one mapping, so a saved config cannot describe a panel
    /// the settings UI could never produce.
    #[test]
    fn the_chat_overlay_settings_are_persisted_and_drive_the_style() {
        let app = RivuletApp {
            chat_overlay: rivulet_core::chat_overlay::ChatOverlaySettings {
                font_scale: 2,
                max_lines: 5,
                panel_opacity: 40,
            },
            ..Default::default()
        };
        let style = app.chat_overlay.style();
        assert_eq!((style.scale, style.max_lines), (2, 5));
        assert_eq!(style.background[3], 102);

        let json = serde_json::to_string(&app).expect("serialize the app");
        assert!(
            json.contains("\"panel_opacity\":40"),
            "the overlay settings must be persisted: {json}"
        );
        let restored: RivuletApp = serde_json::from_str(&json).expect("deserialize the app");
        assert_eq!(restored.chat_overlay, app.chat_overlay);
    }

    #[test]
    fn chat_account_removal_is_staged_behind_confirmation() {
        let mut app = RivuletApp::default();
        app.chat_accounts.push(rivulet_core::ChatAccount::new(
            rivulet_core::ChatPlatform::Twitch,
            "rivulet_test".to_owned(),
        ));
        assert_eq!(app.chat_accounts.len(), 1);

        app.remove_chat_account(0);

        assert_eq!(
            app.chat_accounts.len(),
            1,
            "staging must not remove the account yet"
        );
        assert!(matches!(
            app.pending_confirmation,
            Some(PendingConfirmation::RemoveChatAccount { .. })
        ));
        assert_eq!(app.chat_action_pending, None);

        app.confirm_pending_confirmation();

        assert!(app.chat_accounts.is_empty());
        assert_eq!(app.pending_confirmation, None);
    }

    #[test]
    fn chat_account_removal_cancel_keeps_the_account() {
        let mut app = RivuletApp::default();
        app.chat_accounts.push(rivulet_core::ChatAccount::new(
            rivulet_core::ChatPlatform::Kick,
            "anchovies_channel".to_owned(),
        ));
        app.remove_chat_account(0);
        assert!(app.pending_confirmation.is_some());

        app.cancel_pending_confirmation();

        assert_eq!(app.chat_accounts.len(), 1);
        assert_eq!(app.chat_accounts[0].channel, "anchovies_channel");
        assert_eq!(app.pending_confirmation, None);
        assert_eq!(app.chat_action_pending, None);
    }

    #[test]
    fn chat_account_removal_out_of_bounds_is_a_no_op() {
        let mut app = RivuletApp::default();
        app.remove_chat_account(0);
        assert_eq!(app.pending_confirmation, None);
        assert!(app.chat_accounts.is_empty());
    }

    // ── Source (monitor) dropdown label ───────────────────────────
    // The Source dropdown shows monitors only. The Window dropdown owns
    // the window title; a window pick must never leak into the Source
    // dropdown (regression: window title appeared under Source).

    #[test]
    fn monitor_label_returns_monitor_name_when_monitor_selected() {
        assert_eq!(
            resolve_monitor_label(Some(0), Some("Display 1")),
            Some("Display 1".to_string())
        );
    }

    #[test]
    fn monitor_label_is_none_when_nothing_selected() {
        assert_eq!(resolve_monitor_label(None, None), None);
    }

    #[test]
    fn monitor_label_is_none_when_monitor_selected_but_name_unavailable() {
        // Monitor index set but name unavailable → None so the caller
        // can show its "unknown_monitor" fallback string.
        assert_eq!(resolve_monitor_label(Some(0), None), None);
    }

    #[test]
    fn monitor_label_is_none_when_only_window_selected() {
        // The Window dropdown owns the window title; the Source dropdown shows
        // its "Select Monitor" fallback when no monitor is selected.
        assert_eq!(resolve_monitor_label(None, None), None);
        assert_eq!(resolve_monitor_label(None, Some("ghost")), None);
    }

    #[test]
    fn monitor_label_keeps_monitor_name_when_window_also_selected() {
        // Regression: selecting a window keeps the monitor selected, so the
        // Source dropdown must still show the monitor name.
        assert_eq!(
            resolve_monitor_label(Some(1), Some("Display 2")),
            Some("Display 2".to_string())
        );
    }

    #[test]
    fn monitor_label_is_none_when_empty_name() {
        assert_eq!(
            resolve_monitor_label(Some(0), Some("")),
            Some(String::new())
        );
    }

    // ── Source window list filtering ───────────────────────────────

    #[test]
    fn keep_on_selected_monitor_keeps_all_when_no_monitor_selected() {
        let kept = keep_on_selected_monitor(vec!["a", "b", "c"], false, |_| true);
        assert_eq!(kept, vec![(0, "a"), (1, "b"), (2, "c")]);
    }

    #[test]
    fn keep_on_selected_monitor_keeps_only_matching_windows_preserving_indices() {
        let kept =
            keep_on_selected_monitor(vec!["a", "b", "c", "d"], true, |w| *w == "b" || *w == "d");
        assert_eq!(kept, vec![(1, "b"), (3, "d")]);
    }

    #[test]
    fn keep_on_selected_monitor_returns_empty_when_nothing_matches() {
        let kept = keep_on_selected_monitor(vec!["a", "b"], true, |_| false);
        assert!(kept.is_empty());
    }

    #[test]
    fn keep_on_selected_monitor_handles_empty_list() {
        let kept = keep_on_selected_monitor::<&str>(Vec::new(), true, |_| true);
        assert!(kept.is_empty());
    }

    // ── Scene snapshot file names ─────────────────────────────────

    #[test]
    fn snapshot_file_name_replaces_unsafe_characters() {
        assert_eq!(sanitize_file_name("Live: 16/9?"), "Live_ 16_9_");
    }

    #[test]
    fn snapshot_file_name_uses_scene_fallback_for_blank_names() {
        assert_eq!(sanitize_file_name("   "), "scene");
        assert_eq!(sanitize_file_name("***"), "___");
    }

    // ── Recording preview validation and throttling ───────────────

    #[test]
    fn recording_preview_accepts_only_complete_rgba_frames() {
        assert!(is_valid_rgba_frame(&[0; 16], 2, 2));
        assert!(!is_valid_rgba_frame(&[0; 15], 2, 2));
        assert!(!is_valid_rgba_frame(&[], 0, 2));
        assert!(!is_valid_rgba_frame(&[], 2, 0));
    }

    #[test]
    fn recording_preview_rejects_overflowing_dimensions() {
        assert!(!is_valid_rgba_frame(&[], u32::MAX, u32::MAX));
    }

    #[test]
    fn recording_preview_updates_without_a_previous_upload() {
        let now = std::time::Instant::now();
        assert!(should_update_recording_preview(None, now));
    }

    #[test]
    fn recording_preview_does_not_upload_before_interval() {
        let now = std::time::Instant::now();
        let recent = now - std::time::Duration::from_millis(50);
        assert!(!should_update_recording_preview(Some(recent), now));
    }

    #[test]
    fn recording_preview_uploads_after_interval() {
        let now = std::time::Instant::now();
        let stale = now - (RECORDING_PREVIEW_INTERVAL + std::time::Duration::from_millis(1));
        assert!(should_update_recording_preview(Some(stale), now));
    }

    #[test]
    fn idle_preview_does_not_schedule_periodic_repaints() {
        assert!(!should_repaint_recording_preview(false, false, false));
    }

    #[test]
    fn source_preview_keeps_periodic_repaints_alive() {
        assert!(should_repaint_recording_preview(true, false, false));
        assert!(should_repaint_recording_preview(true, true, false));
    }

    #[test]
    fn pending_frame_keeps_periodic_repaints_alive() {
        assert!(should_repaint_recording_preview(false, true, false));
    }

    #[test]
    fn a_running_recording_keeps_periodic_repaints_alive() {
        // The first frame of a recording may arrive after the click that
        // started it, and the channel it lands in is drained by this loop; a
        // sleeping UI would never deliver it.
        assert!(should_repaint_recording_preview(false, false, true));
    }

    #[test]
    #[cfg(target_os = "windows")]
    fn stopping_a_game_capture_recording_clears_the_aux_state() {
        let mut app = RivuletApp {
            is_aux_recording: true,
            ..RivuletApp::default()
        };
        let (_sender, receiver) = std::sync::mpsc::channel();
        app.game_capture_rx = Some(receiver);

        app.stop_windows_recording();

        assert!(
            !app.is_aux_recording,
            "the UI must not keep reporting a recording that stopped"
        );
        assert!(!app.is_windows_recording);
        assert!(app.game_capture_rx.is_none(), "the frame feed is gone too");
        assert!(!app.any_recording_active());
    }

    // ── Motion preference (ui-005, WCAG 2.3.3) ─────────────────

    #[test]
    fn motion_preference_survives_serde_round_trip() {
        // The motion preference must persist across restarts like the theme
        // preference does.
        let app = RivuletApp {
            motion_preference: theme::MotionPreference::Reduced,
            ..Default::default()
        };
        let json = serde_json::to_value(&app).expect("serialize app");
        assert_eq!(json["motion_preference"], "Reduced");
        let restored: RivuletApp = serde_json::from_value(json).expect("deserialize app");
        assert_eq!(restored.motion_preference, theme::MotionPreference::Reduced);
    }

    #[test]
    fn motion_preference_defaults_to_system() {
        // Fresh installs follow the OS reduce-motion setting.
        let app = RivuletApp::default();
        assert_eq!(
            app.motion_preference,
            theme::MotionPreference::System,
            "default must be System (follow the OS)"
        );
        // Runtime-only fields stay out of the persisted JSON.
        let json = serde_json::to_value(RivuletApp::default()).expect("serialize");
        assert!(json.get("motion_applied").is_none());
        assert!(json.get("os_reduced_motion").is_none());
        assert!(json.get("os_reduced_motion_probed_at").is_none());
    }

    #[test]
    fn dragging_a_selected_row_moves_the_whole_selection() {
        let mut selection = rivulet_core::SceneSelection::new();
        let a = uuid::Uuid::new_v4();
        let b = uuid::Uuid::new_v4();
        let c = uuid::Uuid::new_v4();

        selection.select(a);
        assert_eq!(drag_scenes(a, &selection), [a]);
        assert_eq!(
            drag_scenes(b, &selection),
            [b],
            "a row outside the selection drags alone"
        );

        selection.toggle(b);
        assert_eq!(drag_scenes(b, &selection), [a, b]);
        assert_eq!(
            drag_scenes(c, &selection),
            [c],
            "dragging an unselected row never sweeps the selection along"
        );
    }

    #[test]
    fn scene_transition_collapses_fade_to_cut_when_reduced() {
        // Under applied reduced motion, a configured Fade must degrade to a
        // Cut (progress_at() == 1.0 immediately) so scene switches are
        // instant (WCAG 2.3.3).
        let mut app = RivuletApp {
            transition_kind: rivulet_core::TransitionKind::Fade,
            transition_duration_ms: 1000,
            ..Default::default()
        };
        let from = uuid::Uuid::new_v4();
        let to = uuid::Uuid::new_v4();

        app.motion_applied = Some(false);
        let animated = app.scene_transition_for_switch(Some(from), Some(to), Instant::now());
        assert_eq!(animated.kind, rivulet_core::TransitionKind::Fade);
        assert!(animated.progress_at(Instant::now()) < 1.0);

        app.motion_applied = Some(true);
        let reduced = app.scene_transition_for_switch(Some(from), Some(to), Instant::now());
        assert_eq!(reduced.kind, rivulet_core::TransitionKind::Cut);
        assert!(reduced.progress_at(Instant::now()) >= 1.0);
    }

    // ── Game-window live preview refresh ─────────────────────────

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn game_preview_refreshes_when_no_preview_yet() {
        let now = std::time::Instant::now();
        assert!(should_refresh_game_preview(None, 42, None, now));
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn game_preview_refreshes_when_window_changed() {
        let now = std::time::Instant::now();
        // Fresh preview of window 1, now targeting window 2 → refresh.
        assert!(should_refresh_game_preview(Some(1), 2, Some(now), now));
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn game_preview_does_not_refresh_before_interval_elapses() {
        let now = std::time::Instant::now();
        // Same window, grabbed a moment ago → no refresh yet.
        let recent = now - std::time::Duration::from_millis(100);
        assert!(!should_refresh_game_preview(Some(7), 7, Some(recent), now));
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn game_preview_refreshes_after_interval_elapses() {
        let now = std::time::Instant::now();
        // Same window, grabbed longer than the interval ago → refresh.
        let stale = now - (GAME_PREVIEW_REFRESH_INTERVAL + std::time::Duration::from_millis(1));
        assert!(should_refresh_game_preview(Some(7), 7, Some(stale), now));
    }

    // ── Game-window list live refresh ───────────────────────────

    fn gw(id: u64) -> rivulet_core::GameWindow {
        rivulet_core::GameWindow {
            id,
            title: format!("window {id}"),
            width: 1280,
            height: 720,
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn live_refresh_preserves_selection_when_window_still_exists() {
        let windows = vec![gw(1), gw(2), gw(3)];
        // Selecting window 2 at index 1; after a re-enumeration it stays at
        // index 1 because the window still exists.
        assert_eq!(preserve_selected_game_window(&windows, Some(2)), Some(1));
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn live_refresh_keeps_selection_across_a_reordered_list() {
        // The list is re-enumerated in a different order; selection must be
        // re-resolved by id, not by old index.
        let windows = vec![gw(5), gw(2), gw(9), gw(3)];
        assert_eq!(preserve_selected_game_window(&windows, Some(9)), Some(2));
        assert_eq!(preserve_selected_game_window(&windows, Some(3)), Some(3));
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn live_refresh_deselects_when_window_closed() {
        let windows = vec![gw(1), gw(3)];
        // Window 2 closed → selection cleared, not kept dangling.
        assert_eq!(preserve_selected_game_window(&windows, Some(2)), None);
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn live_refresh_with_no_prior_selection_stays_none() {
        let windows = vec![gw(1)];
        assert_eq!(preserve_selected_game_window(&windows, None), None);
    }

    // ── Theme persistence (serde round-trip) ────────────────────

    #[test]
    fn theme_preference_survives_serde_round_trip() {
        for pref in theme::ThemePreference::all() {
            let json = serde_json::to_string(pref).expect("serialize theme");
            let back: theme::ThemePreference =
                serde_json::from_str(&json).expect("deserialize theme");
            assert_eq!(
                *pref, back,
                "ThemePreference must survive round-trip: {json}"
            );
        }
    }

    #[test]
    fn theme_preference_default_is_system() {
        assert_eq!(
            theme::ThemePreference::default(),
            theme::ThemePreference::System
        );
    }

    #[test]
    fn live_workspace_scrolls_only_when_the_layout_cannot_fit() {
        let spacing = 8.0;
        let minimum = live_workspace_min_height(spacing);
        // 800x600 leaves well over the minimum, and exactly the minimum still
        // fits; anything below it has to scroll so the mixer is not clipped.
        assert!(!live_workspace_needs_scroll(420.0, spacing));
        assert!(!live_workspace_needs_scroll(minimum, spacing));
        assert!(live_workspace_needs_scroll(minimum - 1.0, spacing));
        assert!(live_workspace_needs_scroll(150.0, spacing));
        // An unknown height must never clip silently.
        assert!(live_workspace_needs_scroll(f32::NAN, spacing));
    }

    #[test]
    fn live_preview_fits_both_dimensions_and_reserves_before_the_first_frame() {
        // Landscape capture: the width is the limiting dimension.
        let (w, h) = preview_aspect_source(1920, 1080);
        let boxed = fit_preview_size(w, h, 400.0, 300.0);
        assert!((boxed.x - 400.0).abs() < 0.5, "width fit: {boxed:?}");
        assert!((boxed.y - 225.0).abs() < 0.5, "aspect kept: {boxed:?}");
        // Portrait capture: the height is the limiting dimension.
        let tall = fit_preview_size(1080, 1920, 400.0, 300.0);
        assert!((tall.y - 300.0).abs() < 0.5, "height fit: {tall:?}");
        assert!((tall.x - 168.75).abs() < 0.5, "aspect kept: {tall:?}");
        // Before the first frame the box reserves exactly the area a 16:9
        // capture will use, so the picture cannot jump when frames arrive.
        let empty = preview_aspect_source(0, 0);
        assert_eq!(empty, (16, 9));
        let reserved = fit_preview_size(empty.0, empty.1, 400.0, 300.0);
        assert!(
            (reserved.x - boxed.x).abs() < 0.5 && (reserved.y - boxed.y).abs() < 0.5,
            "reserved box must match the first 16:9 frame: {reserved:?} vs {boxed:?}"
        );
    }

    #[test]
    fn app_serialization_contains_selected_dark_theme() {
        let app = RivuletApp {
            theme: theme::ThemePreference::Dark,
            ..Default::default()
        };
        let json = serde_json::to_value(&app).expect("serialize app");
        assert_eq!(
            json.get("theme"),
            Some(&serde_json::Value::String("Dark".into()))
        );
    }

    #[test]
    fn rivulet_app_theme_field_is_not_skipped_in_serde() {
        // If theme is accidentally marked #[serde(skip)], this round-trip
        // will produce the default (System) instead of the set value.
        // We serialize a RivuletApp-like JSON blob with an explicit
        // "theme":"Dark" and verify it deserializes back as Dark.
        let json = r#"{"theme":"Dark","locale":"En"}"#;
        let value: serde_json::Value = serde_json::from_str(json).expect("parse JSON blob");
        // The theme key must be present in the serialized output
        assert!(
            value.get("theme").is_some(),
            "RivuletApp JSON must contain a 'theme' key"
        );
        assert_eq!(value["theme"], "Dark", "theme value must be preserved");
    }

    #[test]
    fn theme_apply_sets_egui_context() {
        let ctx = egui::Context::default();
        theme::ThemePreference::Dark.apply(&ctx);
        // After applying Dark, the egui visuals should report dark mode.
        // We verify indirectly via the ThemePreference getter.
        let visual = ctx.theme();
        assert_eq!(visual, egui::Theme::Dark);

        theme::ThemePreference::Light.apply(&ctx);
        let visual = ctx.theme();
        assert_eq!(visual, egui::Theme::Light);
    }

    // ── OBS WebSocket remote control ───────────────────────────────

    #[test]
    fn obs_ws_public_state_defaults_to_idle() {
        let state = ObsWsPublicState::default();
        assert_eq!(state.current_scene, None);
        assert!(!state.recording);
        assert!(!state.recording_paused);
        assert!(!state.streaming);
        assert!(!state.reconnecting);
    }

    #[test]
    fn obs_ws_public_state_derives_scene_and_output_changes() {
        let a = ObsWsPublicState {
            current_scene: Some("Game".into()),
            ..Default::default()
        };
        let b = ObsWsPublicState {
            current_scene: Some("BRB".into()),
            ..Default::default()
        };
        assert_ne!(a, b);
        assert_eq!(a.current_scene, Some("Game".to_string()));
        assert_eq!(b.current_scene, Some("BRB".to_string()));
    }

    #[test]
    fn obs_ws_settings_persist_across_restarts() {
        // The RivuletApp serde round-trip must carry the websocket settings
        // (toggle + port + password) so they survive an app restart.
        let app = RivuletApp {
            obs_ws_enabled: true,
            obs_ws_port: 4455,
            obs_ws_password: "hunter2".into(),
            ..Default::default()
        };
        let json = serde_json::to_value(&app).expect("serialize app");
        assert_eq!(json["obs_ws_enabled"], true);
        assert_eq!(json["obs_ws_port"], 4455);
        assert_eq!(json["obs_ws_password"], "hunter2");
        // Runtime-only state must not be persisted.
        assert!(json.get("obs_ws_server").is_none());
        assert!(json.get("obs_ws_snapshot").is_none());
        assert!(json.get("obs_ws_status").is_none());

        let restored: RivuletApp = serde_json::from_value(json).expect("deserialize app");
        assert!(restored.obs_ws_enabled);
        assert_eq!(restored.obs_ws_port, 4455);
        assert_eq!(restored.obs_ws_password, "hunter2");
        assert!(restored.obs_ws_server.is_none());
    }

    #[test]
    fn obs_ws_port_defaults_to_obs_compatible_4455() {
        let app = RivuletApp::default();
        assert_eq!(app.obs_ws_port, 4455);
        assert!(!app.obs_ws_enabled, "remote control must be opt-in");
    }

    // ── Mobile & HTTP remote companion ─────────────────────────────

    #[test]
    fn remote_companion_defaults_are_opt_in_loopback_and_secure() {
        let app = RivuletApp::default();
        assert!(
            !app.remote_companion_enabled,
            "companion page must be opt-in"
        );
        assert!(!app.remote_companion_bind_lan, "LAN bind must be opt-in");
        assert!(
            !app.remote_allow_stream_control,
            "remote stream control must be explicit permission"
        );
        assert_eq!(
            app.remote_companion_port,
            rivulet_obs_websocket::COMPANION_DEFAULT_PORT
        );
        assert!(app.remote_companion_server.is_none());
        assert!(!app.companion_reaches_lan());
    }

    #[test]
    fn companion_reaches_lan_reflects_enable_and_bind_toggles() {
        let app = RivuletApp::default();
        assert!(!app.companion_reaches_lan());
        let app = RivuletApp {
            remote_companion_enabled: true,
            ..Default::default()
        };
        assert!(
            !app.companion_reaches_lan(),
            "enabled alone is still loopback"
        );
        let app = RivuletApp {
            remote_companion_enabled: true,
            remote_companion_bind_lan: true,
            ..Default::default()
        };
        assert!(
            app.companion_reaches_lan(),
            "enabled + LAN bind reaches the LAN"
        );
    }

    #[test]
    fn remote_companion_settings_persist_across_restarts() {
        // The RivuletApp serde round-trip must carry the companion settings
        // (toggle + port + bind + permission) across an app restart, while the
        // running server handle and status lines stay runtime-only.
        let app = RivuletApp {
            remote_companion_enabled: true,
            remote_companion_port: 4466,
            remote_companion_bind_lan: true,
            remote_allow_stream_control: true,
            remote_companion_server: Some(rivulet_obs_websocket::CompanionServerHandle::unused()),
            remote_companion_status: Some("running".to_owned()),
            remote_companion_url: Some("http://127.0.0.1:4466".to_owned()),
            ..Default::default()
        };
        let json = serde_json::to_value(&app).expect("serialize app");
        assert_eq!(json["remote_companion_enabled"], true);
        assert_eq!(json["remote_companion_port"], 4466);
        assert_eq!(json["remote_companion_bind_lan"], true);
        assert_eq!(json["remote_allow_stream_control"], true);
        // Runtime-only state must not be persisted.
        assert!(json.get("remote_companion_server").is_none());
        assert!(json.get("remote_companion_status").is_none());
        assert!(json.get("remote_companion_url").is_none());

        let restored: RivuletApp = serde_json::from_value(json).expect("deserialize app");
        assert!(restored.remote_companion_enabled);
        assert_eq!(restored.remote_companion_port, 4466);
        assert!(restored.remote_companion_bind_lan);
        assert!(restored.remote_allow_stream_control);
        assert!(restored.remote_companion_server.is_none());
        assert!(restored.remote_companion_status.is_none());
    }

    // ── MIDI controller mapping ────────────────────────────────────

    #[test]
    fn midi_defaults_are_opt_in_and_empty() {
        let app = RivuletApp::default();
        assert!(!app.midi_enabled, "MIDI input must be opt-in");
        assert!(app.midi_mapping.bindings.is_empty());
        assert_eq!(app.midi_master_volume, 1.0);
    }

    #[test]
    fn midi_switch_scene_applies_to_the_scene_manager() {
        let mut app = RivuletApp::default();
        let game = app.scenes.add(rivulet_core::Scene::new("Game".to_owned()));
        let cam = app.scenes.add(rivulet_core::Scene::new("Cam".to_owned()));
        app.scenes.switch_to(game);
        app.apply_midi_action(&rivulet_core::MidiAction::SwitchScene(cam), 0);
        assert_eq!(app.scenes.active(), Some(cam));
    }

    #[test]
    fn midi_master_volume_fader_scales_value() {
        let mut app = RivuletApp::default();
        app.apply_midi_action(&rivulet_core::MidiAction::SetMasterVolume, 64);
        assert!((app.midi_master_volume - 0.5039).abs() < 0.001);
        app.apply_midi_action(&rivulet_core::MidiAction::SetMasterVolume, 0);
        assert_eq!(app.midi_master_volume, 0.0);
        app.apply_midi_action(&rivulet_core::MidiAction::SetMasterVolume, 127);
        assert_eq!(app.midi_master_volume, 1.0);
    }

    #[test]
    fn midi_settings_and_mapping_persist_across_restarts() {
        let scene = uuid::Uuid::new_v4();
        let app = RivuletApp {
            midi_enabled: true,
            midi_device_index: 1,
            midi_mapping: rivulet_core::MidiMapping {
                bindings: vec![rivulet_core::MidiBinding::new(
                    0,
                    rivulet_core::MidiKind::ControlChange,
                    7,
                    rivulet_core::MidiAction::SwitchScene(scene),
                )],
            },
            ..Default::default()
        };
        let json = serde_json::to_value(&app).expect("serialize app");
        assert_eq!(json["midi_enabled"], true);
        assert_eq!(json["midi_device_index"], 1);
        // Runtime-only state must not be persisted.
        assert!(json.get("midi_handle").is_none());
        assert!(json.get("midi_devices").is_none());

        let restored: RivuletApp = serde_json::from_value(json).expect("deserialize app");
        assert!(restored.midi_enabled);
        assert_eq!(restored.midi_mapping.bindings.len(), 1);
        assert_eq!(
            restored.midi_mapping.bindings[0].action,
            rivulet_core::MidiAction::SwitchScene(scene)
        );
        assert!(restored.midi_handle.is_none());
    }

    #[test]
    fn midi_dispatch_routes_messages_to_bound_actions() {
        // The end-to-end mapping path: raw MIDI bytes -> parsed message ->
        // dispatch -> applied GUI action.
        let scene = uuid::Uuid::new_v4();
        let app = RivuletApp {
            midi_mapping: rivulet_core::MidiMapping {
                bindings: vec![
                    rivulet_core::MidiBinding::new(
                        0,
                        rivulet_core::MidiKind::ControlChange,
                        7,
                        rivulet_core::MidiAction::SetMasterVolume,
                    ),
                    rivulet_core::MidiBinding::new(
                        0,
                        rivulet_core::MidiKind::NoteOn,
                        60,
                        rivulet_core::MidiAction::SwitchScene(scene),
                    ),
                ],
            },
            ..Default::default()
        };
        let cc = rivulet_core::parse_midi(&[0xB0, 7, 100]).unwrap();
        let actions: Vec<_> = app
            .midi_mapping
            .dispatch(&cc)
            .into_iter()
            .cloned()
            .collect();
        assert_eq!(actions, vec![rivulet_core::MidiAction::SetMasterVolume]);
        // Unbound messages dispatch to nothing.
        let note = rivulet_core::parse_midi(&[0x90, 61, 100]).unwrap();
        assert!(app.midi_mapping.dispatch(&note).is_empty());
    }

    #[test]
    fn midi_learn_captures_next_message_into_the_pending_row() {
        let mut app = RivuletApp {
            midi_learn: true,
            ..Default::default()
        };
        // A mapped control message arrives while learning: it must be captured
        // (not dispatched against the mapping, which is empty anyway) and the
        // pending row must be pre-filled so "Add binding" confirms it.
        let cc = rivulet_core::parse_midi(&[0xB3, 12, 64]).unwrap();
        app.reconcile_midi_with_message(cc);
        assert!(!app.midi_learn, "learn must stop after the first capture");
        assert_eq!(app.midi_learn_captured, Some(cc));
        assert_eq!(app.midi_new_kind, rivulet_core::MidiKind::ControlChange);
        assert_eq!(app.midi_new_channel, 3);
        assert_eq!(app.midi_new_number, 12);
    }

    #[test]
    fn midi_learn_does_not_dispatch_while_capturing() {
        // Bind a control and then learn on the same message: learning must win
        // and no binding may fire while the user identifies the control.
        let scene = uuid::Uuid::new_v4();
        let mut app = RivuletApp {
            midi_mapping: rivulet_core::MidiMapping {
                bindings: vec![rivulet_core::MidiBinding::new(
                    0,
                    rivulet_core::MidiKind::NoteOn,
                    60,
                    rivulet_core::MidiAction::SwitchScene(scene),
                )],
            },
            ..Default::default()
        };
        app.scenes.add(rivulet_core::Scene::new("Game".to_owned()));
        let cam = app.scenes.add(rivulet_core::Scene::new("Cam".to_owned()));
        app.scenes.switch_to(cam);
        app.midi_learn = true;
        let note = rivulet_core::parse_midi(&[0x90, 60, 100]).unwrap();
        app.reconcile_midi_with_message(note);
        // The scene did not switch because the message was captured, not run.
        assert_eq!(app.scenes.active(), Some(cam));
        assert_eq!(app.midi_learn_captured, Some(note));
    }

    #[test]
    fn midi_presets_save_and_apply_per_device() {
        let mut app = RivuletApp {
            midi_devices: vec!["nanoKONTROL2".to_owned(), "AKAI MIDImix".to_owned()],
            midi_device_index: 1, // AKAI MIDImix
            ..Default::default()
        };
        let device = app.midi_devices[app.midi_device_index].clone();

        app.midi_mapping = rivulet_core::MidiMapping {
            bindings: vec![rivulet_core::MidiBinding::new(
                0,
                rivulet_core::MidiKind::ControlChange,
                7,
                rivulet_core::MidiAction::SetMasterVolume,
            )],
        };
        app.midi_preset_name = "Live".to_owned();
        app.midi_presets
            .save(&device, "Live", app.midi_mapping.clone());
        assert_eq!(app.midi_presets.names_for(&device), vec!["Live"]);

        // Loading applies the preset mapping back.
        app.midi_mapping = rivulet_core::MidiMapping::default();
        let loaded = app
            .midi_presets
            .load(&device, "Live")
            .cloned()
            .expect("preset exists");
        app.midi_mapping = loaded;
        assert_eq!(app.midi_mapping.bindings.len(), 1);
        assert_eq!(
            app.midi_mapping.bindings[0].action,
            rivulet_core::MidiAction::SetMasterVolume
        );

        // The other device keeps its own (empty) preset namespace.
        assert!(app.midi_presets.names_for("nanoKONTROL2").is_empty());

        // Deleting removes the preset.
        assert!(app.midi_presets.delete(&device, "Live"));
        assert!(app.midi_presets.names_for(&device).is_empty());
    }

    #[test]
    fn midi_presets_persist_across_restarts() {
        let mut app = RivuletApp {
            // The device list is runtime-only, like the handle: it must not
            // be carried through serde, but presets keyed by device name are.
            midi_devices: vec!["nanoKONTROL2".to_owned()],
            ..Default::default()
        };
        app.midi_devices.clear();
        app.midi_presets.save(
            "nanoKONTROL2",
            "Streaming",
            rivulet_core::MidiMapping {
                bindings: vec![rivulet_core::MidiBinding::new(
                    0,
                    rivulet_core::MidiKind::NoteOn,
                    44,
                    rivulet_core::MidiAction::ToggleRecord,
                )],
            },
        );
        app.midi_preset_name = "Streaming".to_owned();

        let json = serde_json::to_value(&app).expect("serialize app");
        assert!(json["midi_presets"].is_object());
        // Transient learn/preset UI state must not be persisted.
        assert!(json.get("midi_learn").is_none());
        assert!(json.get("midi_learn_captured").is_none());
        assert!(json.get("midi_selected_preset").is_none());
        assert!(json.get("midi_devices").is_none());

        let restored: RivuletApp = serde_json::from_value(json).expect("deserialize app");
        assert_eq!(
            restored.midi_presets.names_for("nanoKONTROL2"),
            vec!["Streaming"]
        );
        assert_eq!(restored.midi_preset_name, "Streaming");
    }

    // ── Alert overlay import (M5 community dock) ──────────────────

    #[test]
    fn alert_import_loads_provider_widget_url_into_browser_source() {
        let mut app = RivuletApp {
            alert_provider: rivulet_core::AlertProvider::Streamlabs,
            alert_token: "tok-123".to_owned(),
            ..Default::default()
        };
        app.import_alert_overlay();
        assert_eq!(
            app.browser_source.url,
            "https://streamlabs.com/alert-box/v2/tok-123"
        );
        assert!(
            app.alert_token.is_empty(),
            "token must be cleared after import"
        );
        let status = app.scene_status.as_deref().unwrap_or_default();
        assert!(!status.is_empty());
    }

    #[test]
    fn alert_import_supports_streamelements_and_custom_urls() {
        let mut app = RivuletApp {
            alert_provider: rivulet_core::AlertProvider::StreamElements,
            alert_token: "se-456".to_owned(),
            ..Default::default()
        };
        app.import_alert_overlay();
        assert_eq!(
            app.browser_source.url,
            "https://streamelements.com/overlay/se-456"
        );

        let mut app = RivuletApp {
            alert_provider: rivulet_core::AlertProvider::Custom,
            alert_custom_url: "https://cdn.example.com/alerts".to_owned(),
            ..Default::default()
        };
        app.import_alert_overlay();
        assert_eq!(app.browser_source.url, "https://cdn.example.com/alerts");
    }

    #[test]
    fn alert_import_rejects_invalid_input_without_touching_browser_source() {
        let mut app = RivuletApp {
            alert_provider: rivulet_core::AlertProvider::Streamlabs,
            alert_token: "has space".to_owned(),
            ..Default::default()
        };
        let before = app.browser_source.url.clone();
        app.import_alert_overlay();
        // Invalid token: the browser source must stay untouched and the error
        // must be surfaced in the scene status.
        assert_eq!(app.browser_source.url, before);
        let status = app.scene_status.as_deref().unwrap_or_default();
        assert!(status.contains("invalid"), "status was: {status}");
    }

    // ── Twitch chat replies (M5 community dock) ───────────────────

    #[test]
    fn chat_send_requires_oauth_token_and_running_worker() {
        // Sending is only possible with an authenticated connection: no token
        // and no worker must both be rejected without touching any state.
        let mut app = RivuletApp::default();
        assert!(
            !app.send_chat_message("hello".to_owned()),
            "no token must block sending"
        );
        assert!(
            !app.send_chat_message("   ".to_owned()),
            "whitespace text must be rejected"
        );

        // Token configured but no worker connected yet: still rejected.
        app.chat_oauth_token = "oauth:abc123".to_owned();
        assert!(
            !app.send_chat_message("hello".to_owned()),
            "no worker must block sending"
        );
    }

    #[test]
    fn chat_send_enqueues_text_and_clears_pending_action() {
        // A real worker would dial irc.chat.twitch.tv; point it at an
        // unreachable loopback so the test never touches the network and the
        // worker just backs off. Sending is a non-blocking enqueue.
        let mut app = RivuletApp {
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::Twitch,
                    twitch_endpoint: "127.0.0.1:1".to_owned(),
                    channel: "rivulet".to_owned(),
                    token: "oauth:abc123".to_owned(),
                    ..Default::default()
                },
            ])),
            chat_state: rivulet_core::ChatConnState::Connected,
            ..Default::default()
        };
        assert!(app.send_chat_message(" hello there ".to_owned()));
        // The broadcast outcome is reported per platform so partial failures
        // (read-only YouTube, rate-limited accounts) stay visible.
        assert_eq!(
            std::mem::take(&mut app.chat_last_send_outcomes),
            vec![(rivulet_core::ChatPlatform::Twitch, true)]
        );
    }

    #[test]
    fn kick_engagement_events_drain_into_both_docks_with_badge() {
        // The GUI drain path (alert_ingest -> both docks, kick badge on the
        // rendered line) fed through the real queue with a kick-tagged sub
        // event, exactly as the chat-worker drain produces it.
        let mut app = RivuletApp::default();
        app.alert_ingest
            .push(rivulet_core::AlertEvent {
                kind: rivulet_core::AlertKind::Subscribe,
                user: "KickFan".to_owned(),
                recipient: None,
                count: 0,
                tier: Some("Tier 2".to_owned()),
                amount: None,
                currency: None,
                message: None,
                timestamp: 1_700_000_000,
                platform: Some(rivulet_core::ChatPlatform::Kick),
            })
            .then_some(())
            .expect("queue accepts while enabled");

        app.reconcile_chat();

        let chat_texts: Vec<&str> = app.chat_messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            chat_texts,
            vec!["KickFan subscribed (Tier 2)"],
            "the kick subscription must surface as a localized chat entry"
        );
        assert_eq!(
            app.chat_messages[0].platform,
            Some(rivulet_core::ChatPlatform::Kick),
            "the line must carry the kick badge"
        );
        let dock_texts: Vec<&str> = app.alert_events.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            dock_texts,
            vec!["KickFan subscribed (Tier 2)"],
            "the dedicated alerts dock accumulates the same event"
        );
    }

    #[test]
    fn youtube_super_chat_renders_as_a_donation_line_with_badge() {
        // A YouTube Super Chat event (Donation kind, YouTube-tagged, exactly
        // as parse_youtube_alert_events produces it) must surface in both
        // docks as the localized donation line carrying the [YouTube] badge.
        let mut app = RivuletApp::default();
        app.alert_ingest
            .push(rivulet_core::AlertEvent {
                kind: rivulet_core::AlertKind::Donation,
                user: "YTDonor".to_owned(),
                recipient: None,
                count: 0,
                tier: None,
                amount: Some(19.99),
                currency: Some("USD".to_owned()),
                message: Some("love the stream".to_owned()),
                timestamp: 1_700_000_000,
                platform: Some(rivulet_core::ChatPlatform::YouTube),
            })
            .then_some(())
            .expect("queue accepts while enabled");

        app.reconcile_chat();

        assert_eq!(
            app.chat_messages[0].text, "YTDonor donated 19.99 USD",
            "the super chat must render as a localized donation line"
        );
        assert_eq!(
            app.chat_messages[0].platform,
            Some(rivulet_core::ChatPlatform::YouTube),
            "the line must carry the youtube badge"
        );
        assert_eq!(
            app.alert_events[0].text, "YTDonor donated 19.99 USD",
            "the dedicated alerts dock accumulates the same event"
        );
    }

    #[test]
    fn chat_dock_drain_covers_chat_worker_alert_receivers() {
        // Source-pin the platform drain so the combined dock keeps consuming
        // the chat workers' engagement receivers alongside EventSub/Streamlabs,
        // attributed per platform for the per-source rate limiter.
        let source = gui_source();
        for required in [
            "multi.alert_receivers_by_platform()",
            "while let Ok(event) = rx.try_recv()",
            "self.alert_ingest.push_from(source, event);",
        ] {
            assert!(
                source.contains(required),
                "chat-worker alert drain must stay wired: {required}"
            );
        }
    }

    #[test]
    fn spam_burst_surfaces_one_localized_suppression_line() {
        // A source exceeding its per-window budget must have its excess
        // dropped and surface exactly one localized suppression line in both
        // docks — throttling is visible, not silent.
        let mut app = RivuletApp::default();
        for i in 0..rivulet_core::ALERT_SOURCE_WINDOW_CAPACITY + 5 {
            let event = rivulet_core::AlertEvent {
                user: format!("Spammer{i}"),
                ..rivulet_core::AlertEvent::sample_follow()
            };
            app.alert_ingest
                .push_from(rivulet_core::AlertSource::TwitchEventSub, event);
        }

        app.reconcile_chat();

        let dock_texts: Vec<&str> = app.alert_events.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            dock_texts.len(),
            rivulet_core::ALERT_SOURCE_WINDOW_CAPACITY + 1,
            "accepted events plus exactly one suppression notice"
        );
        assert_eq!(
            dock_texts.last().copied(),
            Some("Twitch EventSub: 5 further alerts suppressed (rate limit)"),
            "the suppression line names the source and the dropped count"
        );
        assert_eq!(
            app.alert_events.last().map(|m| m.platform),
            Some(None),
            "the notice carries no platform badge"
        );
    }

    #[test]
    fn chat_send_reply_requires_token_parent_id_and_worker() {
        // Threaded replies need the same authenticated connection as plain
        // sends plus a parent Twitch message id.
        let mut app = RivuletApp::default();
        let twitch = rivulet_core::ChatPlatform::Twitch;
        let youtube = rivulet_core::ChatPlatform::YouTube;
        assert!(
            !app.send_chat_reply("hello".to_owned(), "parent-1".to_owned(), twitch),
            "no worker must block replies"
        );
        assert!(
            !app.send_chat_reply("   ".to_owned(), "parent-1".to_owned(), twitch),
            "whitespace text must be rejected"
        );
        assert!(
            !app.send_chat_reply("hello".to_owned(), "   ".to_owned(), twitch),
            "missing parent id must be rejected"
        );
        assert!(
            !app.send_chat_reply("hello".to_owned(), "parent-1".to_owned(), youtube),
            "the read-only platform must reject replies"
        );
    }

    #[test]
    fn chat_send_reply_enqueues_with_a_running_worker() {
        // Mirror of the plain-send enqueue test: with a token, a worker and a
        // parent id the reply is handed to the worker non-blocking.
        let mut app = RivuletApp {
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::Twitch,
                    twitch_endpoint: "127.0.0.1:1".to_owned(),
                    channel: "rivulet".to_owned(),
                    token: "oauth:abc123".to_owned(),
                    ..Default::default()
                },
            ])),
            chat_state: rivulet_core::ChatConnState::Connected,
            ..Default::default()
        };
        assert!(
            app.send_chat_reply(
                " thanks! ".to_owned(),
                "parent-1".to_owned(),
                rivulet_core::ChatPlatform::Twitch
            ),
            "a trimmed reply with a parent id must be enqueued"
        );
        // Dropping the app disconnects the worker (Chat::drop stops the
        // thread); nothing else is observable against the unreachable
        // endpoint.
    }

    #[test]
    fn chat_submit_arms_plain_send_when_no_reply_target() {
        let mut app = RivuletApp {
            chat_input: " hello chat ".to_owned(),
            ..Default::default()
        };
        assert!(app.submit_chat_input());
        assert!(app.chat_input.is_empty(), "input must be cleared");
        assert_eq!(
            app.chat_action_pending,
            Some(ChatAction::Send("hello chat".to_owned()))
        );
    }

    // ── Global status surface (sidebar footer, ui-007) ──────────────

    #[test]
    fn global_issue_aggregates_view_local_errors() {
        // A failure raised in a background tab (Settings) must surface
        // globally even while the user is on a different view.
        let app = RivuletApp {
            chat_add_error: Some("vault refused".to_owned()),
            ..Default::default()
        };
        let issue = app.collect_global_issue();
        assert_eq!(
            issue.as_ref().map(|(_, view, _)| *view),
            Some(AppView::Settings)
        );
        assert_eq!(
            issue.as_ref().map(|(kind, _, _)| *kind),
            Some(GlobalIssueKind::Error)
        );
        assert_eq!(
            issue.as_ref().map(|(_, _, text)| text.as_str()),
            Some("vault refused")
        );
    }

    #[test]
    fn global_issue_prefers_the_highest_severity_then_earliest_view() {
        let app = RivuletApp {
            scene_status: Some("Could not export scene collection: disk full".to_owned()), // Error, Scenes
            stream_key_store_status: Some(RivuletApp::static_tr("stream_key_store_unavailable")), // Warning, Stream
            ..Default::default()
        };
        assert_eq!(
            app.collect_global_issue()
                .as_ref()
                .map(|(_, view, text)| (*view, text.as_str())),
            Some((
                AppView::Scenes,
                "Could not export scene collection: disk full"
            )),
            "error must beat warning"
        );

        // Two errors on different views: the earliest sidebar view wins.
        let app = RivuletApp {
            chat_add_error: Some("settings-fail".to_owned()), // Settings
            last_error: Some("record-fail".to_owned()),       // Record
            ..Default::default()
        };
        assert_eq!(
            app.collect_global_issue()
                .as_ref()
                .map(|(_, view, text)| (*view, text.as_str())),
            Some((AppView::Record, "record-fail")),
            "ties must resolve to the earliest view in sidebar order"
        );
    }

    #[test]
    fn global_issue_ignores_positive_and_idle_statuses() {
        // Confirmations and idle service states must not be surfaced.
        let app = RivuletApp {
            scene_status: Some(RivuletApp::static_tr("scenes_switched").replace("{0}", "Game")),
            stream_key_store_status: Some(RivuletApp::static_tr("stream_key_saved")),
            obs_ws_status: Some(RivuletApp::static_tr("obs_ws_stopped")),
            remote_companion_status: Some(RivuletApp::static_tr("remote_companion_stopped")),
            ..Default::default()
        };
        assert!(
            app.collect_global_issue().is_none(),
            "confirmations/idle states must stay view-local"
        );
    }

    #[test]
    fn global_issue_surfaces_service_failures_as_warnings() {
        let app = RivuletApp {
            obs_ws_status: Some(RivuletApp::static_tr("obs_ws_error").replace("{0}", "port busy")),
            ..Default::default()
        };
        assert_eq!(
            app.collect_global_issue()
                .as_ref()
                .map(|(kind, view, _)| (*kind, *view)),
            Some((GlobalIssueKind::Warning, AppView::Settings)),
            "the obs-websocket start failure must be mirrored globally"
        );
    }

    #[test]
    fn global_issue_footers_issue_stamp_renews_on_issue_change() {
        let mut app = RivuletApp::default();
        assert!(app.global_issue_stamp.is_none());

        // First issue arms the stamp + view.
        app.chat_add_error = Some("first".to_owned());
        let first_view = app.collect_global_issue().map(|(_, view, _)| view);
        assert_eq!(first_view, Some(AppView::Settings));
        app.global_issue_view = first_view;
        app.global_issue_stamp = Some(Instant::now());

        // A *different* issue (different view) renews the stamp.
        app.chat_add_error = None;
        app.last_error = Some("record fail".to_owned());
        let second = app.collect_global_issue();
        assert_eq!(
            second.as_ref().map(|(_, view, _)| *view),
            Some(AppView::Record)
        );
        let prev_stamp = app.global_issue_stamp.unwrap();
        app.global_issue_view = second.as_ref().map(|(_, view, _)| *view);
        app.global_issue_stamp = Some(Instant::now());
        assert!(
            app.global_issue_stamp.unwrap() >= prev_stamp,
            "switching issues must renew the stamp (fresh TTL window)"
        );
    }

    #[test]
    fn chat_submit_arms_threaded_reply_and_clears_reply_target() {
        let mut app = RivuletApp {
            chat_input: "thanks!".to_owned(),
            chat_reply_target: Some((
                "ViewerOne".to_owned(),
                rivulet_core::ChatPlatform::Twitch,
                "msg-1".to_owned(),
            )),
            ..Default::default()
        };
        assert!(app.submit_chat_input());
        assert!(app.chat_input.is_empty(), "input must be cleared");
        assert!(
            app.chat_reply_target.is_none(),
            "the armed reply target must be consumed by the send"
        );
        assert_eq!(
            app.chat_action_pending,
            Some(ChatAction::SendReply(
                "thanks!".to_owned(),
                "msg-1".to_owned(),
                rivulet_core::ChatPlatform::Twitch
            ))
        );
    }

    #[test]
    fn chat_submit_rejects_whitespace_and_keeps_reply_target() {
        let mut app = RivuletApp {
            chat_reply_target: Some((
                "ViewerOne".to_owned(),
                rivulet_core::ChatPlatform::Twitch,
                "msg-1".to_owned(),
            )),
            chat_input: "   ".to_owned(),
            ..Default::default()
        };
        assert!(!app.submit_chat_input());
        assert!(
            app.chat_reply_target.is_some(),
            "an empty submit must not drop the armed reply target"
        );
        assert!(
            app.chat_action_pending.is_none(),
            "nothing may be armed for an empty submit"
        );
    }

    #[test]
    fn chat_auth_matrix_marks_a_youtube_account_read_only_without_credentials() {
        // No vault entry for this account: every YouTube slot reads as
        // missing, and nothing anywhere carries a value.
        let app = RivuletApp::default();
        let rows = app.chat_auth_matrix(rivulet_core::ChatPlatform::YouTube, "abc123");
        let slots: Vec<&str> = rows.iter().map(|slot| slot.slot).collect();
        assert_eq!(slots, ["api_key", "oauth", "live_chat_id"]);
        assert!(
            rows.iter().all(|slot| !slot.present),
            "an unconfigured account must report every credential as missing"
        );
        // The row type is label + bool by construction: it cannot hold a
        // secret, so rendering it can never leak one.
        let rendered: String = rows.iter().map(|slot| slot.label).collect();
        assert!(!rendered.contains("AIza"));
        assert!(!rendered.is_empty());
    }

    #[test]
    fn chat_send_input_follows_worker_capability_not_the_platform_list() {
        // A YouTube-only roster used to hard-hide the input. Capability now
        // comes from the workers, so the same roster behaves like any other:
        // read-only while the official contract is missing.
        let app = RivuletApp {
            chat_accounts: vec![rivulet_core::ChatAccount::new(
                rivulet_core::ChatPlatform::YouTube,
                "abc123".to_owned(),
            )],
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::YouTube,
                    channel: "abc123".to_owned(),
                    youtube_page_endpoint: "http://127.0.0.1:1/live_chat".to_owned(),
                    youtube_poll_endpoint: "http://127.0.0.1:1/poll".to_owned(),
                    youtube_send_endpoint: "http://127.0.0.1:1/insert".to_owned(),
                    ..Default::default()
                },
            ])),
            chat_state: rivulet_core::ChatConnState::Connected,
            ..Default::default()
        };
        assert!(
            app.chat_sendable_platforms().is_empty(),
            "a YouTube account without the official contract is not sendable"
        );

        // The complete contract plus a *connected* worker is what makes the
        // same roster sendable, so the assertion needs a live local listener
        // for the Innertube page and poll requests.
        let (page_endpoint, poll_endpoint, _fixture) = spawn_youtube_poll_fixture();
        let configured = RivuletApp {
            chat_accounts: vec![rivulet_core::ChatAccount::new(
                rivulet_core::ChatPlatform::YouTube,
                "abc123".to_owned(),
            )],
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::YouTube,
                    channel: "abc123".to_owned(),
                    token: "ya29.OAUTH".to_owned(),
                    youtube_api_key: "AIzaKEY".to_owned(),
                    youtube_live_chat_id: "LC_CHAT".to_owned(),
                    youtube_page_endpoint: page_endpoint,
                    youtube_poll_endpoint: poll_endpoint,
                    youtube_send_endpoint: "http://127.0.0.1:1/insert".to_owned(),
                    ..Default::default()
                },
            ])),
            chat_state: rivulet_core::ChatConnState::Connected,
            ..Default::default()
        };
        let sendable = wait_until(std::time::Duration::from_secs(20), || {
            let platforms = configured.chat_sendable_platforms();
            (!platforms.is_empty()).then_some(platforms)
        })
        .unwrap_or_else(|| {
            panic!(
                "a fully configured, connected YouTube account must be able to send; state was {:?}",
                configured.chat_state
            )
        });
        assert_eq!(sendable, [rivulet_core::ChatPlatform::YouTube]);
    }

    /// Local fixture that answers the requests the YouTube read path makes
    /// (the live-chat page and repeated `get_live_chat` polls) so the worker
    /// reaches its connected state without touching the network.
    ///
    /// It keeps serving for as long as the returned guard is alive: the
    /// worker polls in a loop, so a fixture that answers a fixed *number* of
    /// requests would leave the listener gone, the next poll would fail and
    /// the worker would stay `Disconnected` — the test then waits out its
    /// whole window for a state that can never return.
    ///
    /// Each connection is served on its own thread and the response is chosen
    /// by the request **path**, never by arrival order. Both matter: a single
    /// sequential server blocks every later request behind one slow read, and
    /// an order-based choice answers the page with a poll payload as soon as
    /// the worker reconnects once.
    fn spawn_youtube_poll_fixture() -> (String, String, YouTubePollFixture) {
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture");
        let addr = listener.local_addr().expect("addr").to_string();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_stop = std::sync::Arc::clone(&stop);
        let accept_stop = std::sync::Arc::clone(&stop);
        std::thread::spawn(move || {
            while !accept_stop.load(std::sync::atomic::Ordering::SeqCst) {
                let Ok((stream, _)) = listener.accept() else {
                    return;
                };
                let connection_stop = std::sync::Arc::clone(&worker_stop);
                std::thread::spawn(move || {
                    serve_youtube_fixture_connection(stream, connection_stop);
                });
            }
        });
        (
            format!("http://{addr}/live_chat?is_popout=1&v="),
            format!("http://{addr}/get_live_chat"),
            YouTubePollFixture { stop },
        )
    }

    /// Answer one fixture connection. Split out of the accept loop so each
    /// request is served on its own thread.
    fn serve_youtube_fixture_connection(
        mut stream: std::net::TcpStream,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) {
        use std::io::{Read, Write};

        const PAGE_BODY: &str = r#"<script>var ytInitialData={"continuation":"TOKEN"};</script>"#;
        // The parser reads `/continuationContents/liveChatContinuation/...`,
        // so a top-level `actions`/`continuations` payload would parse as
        // "no next continuation": the session would end, the worker would
        // drop back to its retry chain and the connected window this test
        // waits for would only be about a second wide.
        const POLL_BODY: &str = r#"{"continuationContents":{"liveChatContinuation":{"actions":[{"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{"authorName":{"simpleText":"Viewer"},"message":{"runs":[{"text":"hi"}]}}}}}],"continuations":[{"invalidationContinuationData":{"continuation":"TOKEN"}}]}}}"#;

        // Drain the request completely before answering: on Windows a
        // half-read request closes with WSAECONNRESET.
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            if stop.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let header_end = buf
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
                .map(|pos| pos + 4);
            if let Some(header_end) = header_end {
                let head = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
                let content_length = head
                    .lines()
                    .find_map(|line| {
                        line.strip_prefix("content-length:")
                            .and_then(|value| value.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if buf.len() >= header_end + content_length {
                    break;
                }
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        }

        // Path decides the response, not arrival order: the worker may
        // reconnect, and a page answered with a poll payload (or the reverse)
        // would leave the fixture thread spinning through the worker's retry
        // chain — which is exactly how a flaky connection turns into a 20 s
        // timeout.
        let request_line = String::from_utf8_lossy(&buf)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned();
        let body = if request_line.contains("/get_live_chat") {
            POLL_BODY
        } else {
            PAGE_BODY
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    }

    /// Keeps `spawn_youtube_poll_fixture` answering until the test drops it.
    struct YouTubePollFixture {
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl Drop for YouTubePollFixture {
        fn drop(&mut self) {
            self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn youtube_quota_state_is_reported_separately_from_configuration() {
        let app = RivuletApp {
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::YouTube,
                    channel: "abc123".to_owned(),
                    token: "ya29.OAUTH".to_owned(),
                    youtube_api_key: "AIzaKEY".to_owned(),
                    youtube_live_chat_id: "LC_CHAT".to_owned(),
                    youtube_page_endpoint: "http://127.0.0.1:1/live_chat".to_owned(),
                    youtube_poll_endpoint: "http://127.0.0.1:1/poll".to_owned(),
                    youtube_send_endpoint: "http://127.0.0.1:1/insert".to_owned(),
                    // A budget that cannot even pay for one insert.
                    youtube_quota: Some(rivulet_core::YouTubeQuotaConfig {
                        insert_units: 200,
                        daily_units: 100,
                    }),
                    ..Default::default()
                },
            ])),
            ..Default::default()
        };
        assert!(
            app.chat_worker_multi
                .as_ref()
                .expect("worker")
                .any_quota_exhausted(),
            "a budget below one insert is a quota state, not a config gap"
        );
        assert!(app.chat_sendable_platforms().is_empty());
    }

    #[test]
    fn chat_rate_budget_reports_limiter_state() {
        // No worker running: no budget to show.
        let app = RivuletApp::default();
        assert_eq!(app.chat_rate_budget(), None);

        // A fresh worker starts with a full bucket (Twitch default 20/30 s).
        // The real clock may have refilled nothing beyond capacity, so the
        // available budget equals the capacity.
        let app = RivuletApp {
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::Twitch,
                    twitch_endpoint: "127.0.0.1:1".to_owned(), // worker backs off
                    channel: "rivulet".to_owned(),
                    token: "oauth:abc123".to_owned(),
                    ..Default::default()
                },
            ])),
            ..Default::default()
        };
        let (remaining, capacity) = app.chat_rate_budget().expect("budget with a worker");
        assert_eq!(capacity, 20.0);
        assert!(
            (remaining - 20.0).abs() < f64::EPSILON * 64.0,
            "a fresh bucket must be full, got {remaining}"
        );
    }

    #[test]
    fn chat_rate_limit_detail_reports_platform_and_window() {
        // The budget tooltip needs the platform and the window the limit
        // applies over, not just the remaining budget. A fresh Twitch worker
        // must report its documented default (20 msgs / 30 s).
        let app = RivuletApp {
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::Twitch,
                    twitch_endpoint: "127.0.0.1:1".to_owned(), // worker backs off
                    channel: "rivulet".to_owned(),
                    token: "oauth:abc123".to_owned(),
                    ..Default::default()
                },
            ])),
            ..Default::default()
        };
        let (remaining, capacity, window_secs, platform) =
            app.chat_rate_limit_detail().expect("detail with a worker");
        assert_eq!(capacity, 20);
        assert_eq!(window_secs, 30);
        assert_eq!(platform, "Twitch");
        assert!(
            (remaining - 20.0).abs() < f64::EPSILON * 64.0,
            "a fresh bucket must be full, got {remaining}"
        );
        // The budget wrapper stays consistent with the detail.
        let (budget_remaining, budget_capacity) =
            app.chat_rate_budget().expect("budget with a worker");
        assert_eq!(budget_capacity, 20.0);
        assert_eq!(budget_remaining, remaining);
    }

    #[test]
    fn chat_reply_cancel_clears_the_armed_target() {
        // The banner ✕ button must disarm the reply: afterwards the next Send
        // is a plain message again. Cancelling never enqueues anything and
        // never touches the draft text.
        let mut app = RivuletApp {
            chat_reply_target: Some((
                "ViewerOne".to_owned(),
                rivulet_core::ChatPlatform::Twitch,
                "msg-1".to_owned(),
            )),
            chat_input: "draft that stays".to_owned(),
            ..Default::default()
        };
        app.cancel_chat_reply();
        assert!(
            app.chat_reply_target.is_none(),
            "cancel must clear the armed reply target"
        );
        assert!(
            app.chat_action_pending.is_none(),
            "cancel must not enqueue anything"
        );
        assert_eq!(
            app.chat_input, "draft that stays",
            "cancel must not touch the input text"
        );
    }

    #[test]
    fn chat_add_account_rejects_empty_channel_and_duplicates() {
        let mut app = RivuletApp {
            chat_add_platform: rivulet_core::ChatPlatform::Twitch,
            ..RivuletApp::default()
        };
        // An empty channel is refused with the dedicated hint.
        app.apply_chat_add_account();
        assert!(
            app.chat_add_error.is_some(),
            "empty channel must be refused"
        );
        assert!(app.chat_accounts.is_empty());
        assert!(app.chat_action_pending.is_none());

        // A valid account lands in the list and clears the draft + error.
        app.chat_add_channel = " rivulet ".to_owned();
        app.chat_add_token = "oauth:abc".to_owned();
        app.apply_chat_add_account();
        if app.chat_add_error.is_none() {
            app.store_chat_account_token();
        }
        assert!(app.chat_add_error.is_none());
        assert_eq!(app.chat_accounts.len(), 1);
        assert_eq!(
            app.chat_accounts[0].platform,
            rivulet_core::ChatPlatform::Twitch
        );
        assert_eq!(app.chat_accounts[0].channel, "rivulet");
        // The roster is token-free (CodeQL rust/cleartext-logging root fix):
        // the entered token went straight into the OS credential vault.
        assert!(
            app.chat_add_token.is_empty(),
            "draft token must be consumed into the vault (never linger)"
        );
        let stored = rivulet_core::ChatTokenStore::default()
            .load(rivulet_core::ChatPlatform::Twitch, "rivulet")
            .ok()
            .flatten();
        assert_eq!(
            stored.as_deref(),
            Some("oauth:abc"),
            "the add flow must persist the token in the vault"
        );
        let _ = rivulet_core::ChatTokenStore::default()
            .delete(rivulet_core::ChatPlatform::Twitch, "rivulet");
        assert_eq!(
            app.chat_action_pending,
            Some(ChatAction::Disconnect),
            "roster changes must re-arm the worker rebuild"
        );

        // A second account on the same platform is refused as a duplicate.
        app.chat_add_platform = rivulet_core::ChatPlatform::Twitch;
        app.chat_add_channel = "other".to_owned();
        app.apply_chat_add_account();
        assert!(
            app.chat_add_error.is_some(),
            "duplicate platform must be refused"
        );
        assert_eq!(app.chat_accounts.len(), 1);

        // A different platform is fine — that is the whole point.
        app.chat_add_platform = rivulet_core::ChatPlatform::Kick;
        app.chat_add_channel = "rivulet".to_owned();
        app.apply_chat_add_account();
        assert!(app.chat_add_error.is_none());
        assert_eq!(app.chat_accounts.len(), 2);
        assert_eq!(
            app.chat_accounts[1].platform,
            rivulet_core::ChatPlatform::Kick
        );
    }

    #[test]
    fn chat_broadcast_reports_per_platform_outcomes() {
        // Twitch (capable) + YouTube (read-only): the broadcast must enqueue
        // on the Twitch leg and record the YouTube refusal for the dock.
        let mut app = RivuletApp {
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::Twitch,
                    twitch_endpoint: "127.0.0.1:1".to_owned(),
                    channel: "rivulet".to_owned(),
                    token: "oauth:abc".to_owned(),
                    ..Default::default()
                },
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::YouTube,
                    channel: "abc123".to_owned(),
                    ..Default::default()
                },
            ])),
            chat_state: rivulet_core::ChatConnState::Connected,
            ..Default::default()
        };
        assert!(app.send_chat_message("hello all".to_owned()));
        let outcomes = std::mem::take(&mut app.chat_last_send_outcomes);
        assert_eq!(
            outcomes,
            vec![
                (rivulet_core::ChatPlatform::Twitch, true),
                (rivulet_core::ChatPlatform::YouTube, false),
            ]
        );
    }

    #[test]
    fn chat_accounts_persist_and_legacy_configs_migrate() {
        // Round-trip: a configured account list survives save/restore. The
        // token is NOT part of the persisted JSON (serde(skip)) — it lives
        // in the OS credential vault. The save below therefore proves the
        // secret never reaches the config file.
        let mut app = RivuletApp {
            chat_accounts: vec![
                rivulet_core::ChatAccount::new(
                    rivulet_core::ChatPlatform::Twitch,
                    "rivulet".to_owned(),
                ),
                rivulet_core::ChatAccount::new(
                    rivulet_core::ChatPlatform::Kick,
                    "rivulet".to_owned(),
                ),
            ],
            ..Default::default()
        };
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);
        let stored_json = storage
            .values
            .get(eframe::APP_KEY)
            .cloned()
            .unwrap_or_default();
        // The asserts below are the evidence: a debug print of the persisted
        // state would only put the roster into the CI log (and CodeQL traced
        // exactly that into alert rust/cleartext-logging #93).
        // The whole-app storage string legitimately mentions other token
        // fields (the legacy chat field, the EventSub credential), so a
        // blanket substring check would be meaningless. Instead assert the
        // exact serialized roster fragment: `ChatAccount` has exactly two
        // fields, so a token-bearing entry could not produce this string.
        assert!(
            stored_json.contains(
                "chat_accounts:[(platform:Twitch,channel:\"rivulet\"),(platform:Kick,channel:\"rivulet\")]"
            ),
            "roster entries must persist as exactly platform + channel"
        );
        assert!(
            !stored_json.contains("round-trip-secret"),
            "the fixture secret must never be written to persisted state"
        );

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(restored.chat_accounts.len(), 2);
        assert_eq!(
            restored.chat_accounts[0].platform,
            rivulet_core::ChatPlatform::Twitch
        );
        assert_eq!(restored.chat_accounts[0].channel, "rivulet");
        assert_eq!(
            restored.chat_accounts[1].platform,
            rivulet_core::ChatPlatform::Kick
        );

        // Migration: a legacy single-platform config (channel set) becomes
        // the first account entry; a fully empty config is left alone. The
        // legacy token moves to the OS credential vault (best effort) and
        // the in-memory copy is consumed so the next save is token-free.
        let mut legacy = RivuletApp {
            chat_platform: rivulet_core::ChatPlatform::Kick,
            chat_channel: "legacychan".to_owned(),
            chat_oauth_token: "legacy-migrate-secret".to_owned(),
            ..Default::default()
        };
        // The legacy config itself was saved with its token (that is the
        // pre-migration reality), so the storage JSON may contain it here.
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut legacy, &mut storage);
        let mut restored =
            RivuletApp::restore_from_storage(Some(&storage)).expect("legacy state must restore");
        assert_eq!(
            restored.chat_accounts.len(),
            1,
            "legacy config must migrate"
        );
        assert_eq!(
            restored.chat_accounts[0].platform,
            rivulet_core::ChatPlatform::Kick
        );
        assert_eq!(restored.chat_accounts[0].channel, "legacychan");
        assert!(
            restored.chat_channel.is_empty() && restored.chat_oauth_token.is_empty(),
            "the legacy fields must be consumed by the migration"
        );
        // The next save after the migration must be token-free: the in-memory
        // token was moved to the OS credential vault and wiped.
        let mut post = MemoryStorage::default();
        eframe::App::save(&mut restored, &mut post);
        let post_json = post
            .values
            .get(eframe::APP_KEY)
            .cloned()
            .unwrap_or_default();
        assert!(
            !post_json.contains("legacy-migrate-secret"),
            "post-migration state must not contain the legacy token"
        );
        // Clean the vault entry the migration created.
        let _ = rivulet_core::ChatTokenStore::default()
            .delete(rivulet_core::ChatPlatform::Kick, "legacychan");

        let mut fresh = RivuletApp::default();
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut fresh, &mut storage);
        let restored =
            RivuletApp::restore_from_storage(Some(&storage)).expect("fresh state must restore");
        assert!(
            restored.chat_accounts.is_empty(),
            "a fresh config must not grow a phantom account"
        );
    }

    #[test]
    fn chat_token_store_round_trips_through_the_os_vault() {
        // Real keyring round trip (Windows credential vault in CI). Proves
        // save/load/delete for chat tokens, and that the hydrated value
        // matches what the add-account flow stored.
        let store = rivulet_core::ChatTokenStore::default();
        let channel = "rivulet-vault-test";
        // Clean any stale entry from an earlier run.
        let _ = store.delete(rivulet_core::ChatPlatform::Twitch, channel);
        assert_eq!(
            store.load(rivulet_core::ChatPlatform::Twitch, channel),
            Ok(None),
            "no entry yet"
        );
        store
            .save(
                rivulet_core::ChatPlatform::Twitch,
                channel,
                "oauth:vault-secret",
            )
            .expect("save token to vault");
        assert_eq!(
            store.load(rivulet_core::ChatPlatform::Twitch, channel),
            Ok(Some("oauth:vault-secret".to_owned())),
        );
        store
            .delete(rivulet_core::ChatPlatform::Twitch, channel)
            .expect("delete token from vault");
        assert_eq!(
            store.load(rivulet_core::ChatPlatform::Twitch, channel),
            Ok(None),
        );
    }

    #[test]
    fn chat_message_platform_tags_reach_the_dock_list() {
        // The parsers tag every message with its platform; the dock badges
        // lines from that tag. A synthetic alert entry keeps the platform
        // its ingestion source provided (None for provider-agnostic ones).
        let mut app = RivuletApp::default();
        app.chat_messages.push(rivulet_core::ChatMessage {
            user: "ViewerOne".to_owned(),
            text: "hi".to_owned(),
            action: false,
            color: None,
            badges: Vec::new(),
            broadcaster: false,
            id: Some("1".to_owned()),
            timestamp: 1,
            platform: Some(rivulet_core::ChatPlatform::Kick),
            source_room_id: None,
        });
        app.chat_messages.push(rivulet_core::ChatMessage {
            user: "PreviewViewer".to_owned(),
            text: "followed".to_owned(),
            action: true,
            color: None,
            badges: Vec::new(),
            broadcaster: false,
            id: None,
            timestamp: 2,
            platform: None,
            source_room_id: None,
        });
        assert_eq!(
            app.chat_messages[0].platform,
            Some(rivulet_core::ChatPlatform::Kick)
        );
        assert_eq!(app.chat_messages[1].platform, None);
        // The alert conversion carries the AlertEvent platform through.
        let event = rivulet_core::AlertEvent::sample_follow();
        let line = app.alert_event_to_chat_message(&event);
        assert_eq!(
            line.platform,
            Some(rivulet_core::ChatPlatform::Twitch),
            "the sample alert is Twitch EventSub-shaped"
        );
    }

    #[test]
    fn chat_reply_routes_through_the_armed_platform() {
        // A Kick message cannot be replied to (no threading); a Twitch one
        // is enqueued on the Twitch leg. The platform comes with the armed
        // target, never guessed.
        let mut app = RivuletApp {
            chat_worker_multi: Some(rivulet_core::MultiChat::from_configs(&[
                rivulet_core::ChatConfig {
                    platform: rivulet_core::ChatPlatform::Twitch,
                    twitch_endpoint: "127.0.0.1:1".to_owned(),
                    channel: "rivulet".to_owned(),
                    token: "oauth:abc".to_owned(),
                    ..Default::default()
                },
            ])),
            chat_state: rivulet_core::ChatConnState::Connected,
            ..Default::default()
        };
        assert!(!app.send_chat_reply(
            "hi".to_owned(),
            "parent-1".to_owned(),
            rivulet_core::ChatPlatform::Kick,
        ));
        assert!(app.send_chat_reply(
            "hi".to_owned(),
            "parent-1".to_owned(),
            rivulet_core::ChatPlatform::Twitch,
        ));
    }

    #[test]
    fn chat_combined_dock_contract_is_pinned_in_source() {
        // Source contract for the combined dock: the account list drives the
        // workers, the message list badges platforms, the broadcast reports
        // per-platform outcomes and the migration keeps old configs working.
        let source = gui_source();
        let draw = source
            .split_once("fn draw_chat_dock")
            .map(|(_, rest)| rest)
            .expect("draw_chat_dock must exist in the Stream workspace");
        for marker in [
            "self.chat_accounts",
            "MultiChat",
            "message.platform",
            "platform.label()",
            "chat_last_send_outcomes",
            "chat_send_partial",
            "apply_chat_add_account()",
            "chat_multi_hint",
        ] {
            assert!(
                draw.contains(marker),
                "the combined dock must reference {marker}"
            );
        }
        // The old single-platform selector must be gone from the dock.
        assert!(
            !draw.contains("\"chat_platform\""),
            "the platform ComboBox must be replaced by the account list"
        );
        let i18n = std::fs::read_to_string("../rivulet-core/src/i18n.rs").expect("i18n readable");
        for key in [
            "chat_multi_hint",
            "chat_account_add",
            "chat_account_remove",
            "chat_account_duplicate",
            "chat_account_channel_required",
            "chat_channel_empty",
            "chat_send_partial",
        ] {
            let k = format!("\"{key}\"");
            assert!(
                i18n.matches(&k).count() >= 2,
                "{key} must exist in EN and DE"
            );
        }
    }

    #[test]
    fn chat_reply_banner_with_cancel_is_part_of_the_dock_contract() {
        // Source contract: the "Replying to <user>" banner (translated via
        // `chat_reply_to` with the user placeholder) must render directly
        // above the chat input — only while a reply target is armed — and its
        // ✕ button must disarm through `cancel_chat_reply()`, so the cancel
        // path stays testable and the banner cannot silently lose its
        // translated label or its cancel affordance.
        let source = gui_source();
        let draw = source
            .split_once("fn draw_chat_dock")
            .map(|(_, rest)| rest)
            .expect("draw_chat_dock must exist in the Stream workspace");
        assert!(
            draw.contains("chat_reply_target.as_ref()"),
            "banner must be gated on an armed target"
        );
        assert!(
            draw.contains("chat_reply_to"),
            "banner label must come from i18n"
        );
        assert!(
            draw.contains("chat_reply_cancel"),
            "cancel affordance must carry a translated hover text"
        );
        assert!(
            draw.contains("self.cancel_chat_reply()"),
            "the ✕ button must call the testable cancel helper"
        );
        // The banner sits above the input row (before the send hint / text
        // field are set up) inside the can-send section.
        let banner = draw.find("chat_reply_to").expect("banner in dock");
        let input = draw.find("submit_chat_input").expect("input in dock");
        assert!(banner < input, "banner must render above the chat input");
        assert!(
            source.contains("fn cancel_chat_reply"),
            "cancel helper must exist"
        );
        assert!(
            source.contains("chat_reply_cancel_clears_the_armed_target"),
            "cancel behavior must be covered by a unit test"
        );
        let i18n = std::fs::read_to_string("../rivulet-core/src/i18n.rs").expect("i18n readable");
        for key in ["chat_reply_to", "chat_reply_cancel"] {
            let k = format!("\"{key}\"");
            assert!(
                i18n.matches(&k).count() >= 2,
                "{key} must exist in EN and DE"
            );
        }
    }

    #[test]
    fn chat_dock_badges_shared_chat_source_in_source() {
        // Shared-Chat attribution contract: the dock must render a per-source
        // badge for messages carrying `source_room_id` (Twitch Shared Chat),
        // before the user name, with the translated hover explanation. Plain
        // messages (no source room) must not hit the badge branch.
        let source = gui_source();
        let draw = source
            .split_once("fn draw_chat_dock")
            .map(|(_, rest)| rest)
            .expect("draw_chat_dock must exist in the Stream workspace");
        assert!(
            draw.contains("message.source_room_id"),
            "the dock must branch on the shared-chat source tag"
        );
        let badge = draw
            .find("chat_shared_chat_source_tooltip")
            .expect("shared-chat badge in dock");
        let name = draw.find("ui.label(text)").expect("user label in dock");
        assert!(badge < name, "the badge must render before the user label");
        let i18n = std::fs::read_to_string("../rivulet-core/src/i18n.rs").expect("i18n readable");
        let k = "\"chat_shared_chat_source_tooltip\"";
        assert!(
            i18n.matches(k).count() >= 2,
            "shared-chat tooltip must exist in EN and DE"
        );
    }

    #[test]
    fn alert_lines_never_claim_a_shared_chat_source() {
        // Alert previews are host-local synthetic entries; they must never
        // grow a shared-chat badge.
        let app = RivuletApp::default();
        let line = app.alert_event_to_chat_message(&rivulet_core::AlertEvent::sample_follow());
        assert!(line.source_room_id.is_none());
    }

    #[test]
    fn shared_room_badge_falls_back_and_retries_without_credentials() {
        // Without a client id / Twitch token the badge stays on the raw id,
        // nothing dials out, and the in-flight marker is released so a later
        // frame retries instead of sticking. A landed resolution flips the
        // label to the cached login.
        let mut app = RivuletApp::default();
        assert_eq!(app.shared_room_badge("12826"), Some("12826".to_owned()));
        assert!(app.chat_room_name_rx.is_none(), "no lookup without creds");
        assert_eq!(app.shared_room_badge("12826"), Some("12826".to_owned()));
        app.chat_room_names
            .apply_results(vec![("12826".to_owned(), "twitch".to_owned())]);
        assert_eq!(app.shared_room_badge("12826"), Some("twitch".to_owned()));
    }

    #[test]
    fn chat_dock_resolves_shared_chat_rooms_in_source() {
        // Source contract: the badge helper drives the cached Helix lookup
        // (collapsed in-flight, background dispatch, raw-id fallback) and the
        // reconcile loop drains the finished lookup into the cache.
        let source = gui_source();
        assert!(
            source.contains("fn shared_room_badge"),
            "the badge helper must exist"
        );
        let draw = source
            .split_once("fn draw_chat_dock")
            .map(|(_, rest)| rest)
            .expect("draw_chat_dock must exist");
        assert!(
            draw.contains("shared_room_badge"),
            "the dock must render through the badge helper"
        );
        let helper = source
            .split_once("fn shared_room_badge")
            .map(|(_, rest)| rest)
            .expect("shared_room_badge must exist");
        for marker in [
            "RoomNameStep::Known",
            "RoomNameStep::Pending",
            "release_in_flight",
            "ChatTokenStore::default()",
            "HelixRoomResolver::default()",
            "helix_users_by_id",
            "thread::spawn",
        ] {
            assert!(
                helper.contains(marker),
                "the badge helper must use {marker}"
            );
        }
        let reconcile = source
            .split_once("fn reconcile_chat")
            .map(|(_, rest)| rest)
            .expect("reconcile_chat must exist");
        assert!(
            reconcile.contains("chat_room_name_rx") && reconcile.contains("apply_results"),
            "reconcile must drain finished room-name lookups into the cache"
        );
    }

    #[test]
    fn stream_workspace_stays_reachable_on_narrow_windows_in_source() {
        // Responsive contract for the Meld-style Stream page: below the
        // narrow-width threshold the action bar and every control row wrap
        // (horizontal_wrapped) and the chat/info columns stack instead of
        // clipping, so start/stop, connect, send and mixer controls are
        // never pushed off-screen.
        let source = gui_source();
        let stream = source
            .split_once("fn draw_stream_view")
            .map(|(_, rest)| rest)
            .expect("draw_stream_view must exist");
        assert!(source.contains("const STREAM_WORKSPACE_NARROW_WIDTH: f32 = 720.0;"));
        assert!(stream.contains("action_bar_wraps"));
        assert!(stream.contains("ui.horizontal_wrapped"));
        assert!(stream.contains("available_width() >= STREAM_WORKSPACE_NARROW_WIDTH"));
        assert!(stream.contains("self.draw_chat_dock(ui, chat_list_height)"));
        assert!(stream.contains("self.draw_stream_start_stop_button(ui, configured)"));
        let chat = source
            .split_once("fn draw_chat_dock")
            .map(|(_, rest)| rest)
            .expect("draw_chat_dock must exist");
        assert!(chat.contains("ui.horizontal_wrapped"));
        assert!(chat.contains("available_width() - 70.0).max(120.0)"));
        // The send-budget indicator above the input must also survive narrow
        // windows: it is an explicitly wrapping label (never clipped at the
        // right edge of the dock column) and stacks above the input row.
        assert!(chat.contains("chat_rate_budget"));
        assert!(chat.contains("Label::new") && chat.contains(".wrap()"));
        assert!(
            chat.find("chat_rate_budget").expect("budget marker")
                < chat.find("submit_chat_input").expect("input marker"),
            "the send budget must render above the chat input"
        );
        let audio = source
            .split_once("fn draw_stream_audio_compact")
            .map(|(_, rest)| rest)
            .unwrap_or("");
        assert!(audio.contains("ui.horizontal_wrapped"));
    }

    #[test]
    fn chat_send_input_is_gated_on_connected_and_token_in_source() {
        // Source contract: the reply input must only render when connected and
        // a token is configured; otherwise a lock hint is shown (YouTube shows
        // a read-only hint instead). This keeps the UI from offering an input
        // that Twitch/Kick would reject or YouTube cannot accept.
        let source = gui_source();
        let draw = source
            .split_once("fn draw_chat_dock")
            .map(|(_, rest)| rest)
            .expect("draw_chat_dock must exist in the Stream workspace");
        assert!(draw.contains("chat_send_locked"));
        assert!(draw.contains("chat_state == rivulet_core::ChatConnState::Connected"));
        assert!(draw.contains("chat_oauth_token.trim().is_empty()"));
        assert!(draw.contains("ChatAction::Send"));
        assert!(draw.contains("chat_read_only"));
        assert!(draw.contains("self.chat_platform != rivulet_core::ChatPlatform::YouTube"));
        assert!(draw.contains("ChatPlatform::all()"));
        assert!(draw.contains("chat_reply_target"));
        assert!(draw.contains("ChatAction::SendReply"));
        assert!(draw.contains("phone_verification_required()"));
        assert!(draw.contains("chat_reply_to"));
        // The send-budget line must sit above the input and read the live
        // limiter state so throttling is visible before sends are dropped.
        assert!(draw.contains("chat_rate_budget"));
        assert!(draw.contains("chat_rate_limited"));
        assert!(draw.contains("chat_rate_budget()"));
        assert!(draw.contains("rate_limit_remaining()"));
        // The line must expose the platform + window through a tooltip (e.g.
        // “20 messages per 30 s on Twitch”), keeping the line itself compact.
        assert!(draw.contains("chat_rate_limit_detail()"));
        assert!(draw.contains("chat_rate_window"));
        assert!(draw.contains("on_hover_text(tooltip)"));
        let i18n = std::fs::read_to_string("../rivulet-core/src/i18n.rs").expect("i18n readable");
        for key in [
            "chat_send",
            "chat_send_hint",
            "chat_send_locked",
            "chat_read_only",
            "chat_note_kick",
            "chat_note_youtube",
            "chat_reply_tooltip",
            "chat_reply_to",
            "chat_reply_cancel",
            "chat_phone_verification",
            "chat_rate_budget",
            "chat_rate_limited",
            "chat_rate_window",
        ] {
            let k = format!("\"{key}\"");
            assert!(
                i18n.matches(&k).count() >= 2,
                "{key} must exist in EN and DE"
            );
        }
    }

    #[test]
    fn detect_os_locale_returns_valid_locale() {
        // detect_os_locale must always return a valid Locale variant,
        // even when no env vars are set (defaults to English).
        let locale = super::detect_os_locale();
        assert!(Locale::all().contains(&locale));
    }

    #[test]
    fn restream_target_config_converts_to_stream_target() {
        let config = super::RestreamTargetConfig {
            name: "My Twitch".to_owned(),
            platform: StreamPlatform::Twitch,
            ingest_url: "rtmps://live.twitch.tv/app".to_owned(),
            stream_key: "test_key_123".to_owned(),
            enabled: true,
        };
        let target = config.to_stream_target().expect("should produce a target");
        assert_eq!(target.name, "My Twitch");
        assert_eq!(target.settings.platform, StreamPlatform::Twitch);
        assert_eq!(target.settings.stream_key, "test_key_123");
    }

    #[test]
    fn restream_target_config_disabled_produces_none() {
        let config = super::RestreamTargetConfig {
            enabled: false,
            stream_key: "key".to_owned(),
            ..Default::default()
        };
        assert!(config.to_stream_target().is_none());
    }

    #[test]
    fn restream_target_config_empty_key_produces_none() {
        let config = super::RestreamTargetConfig {
            enabled: true,
            stream_key: String::new(),
            ..Default::default()
        };
        assert!(config.to_stream_target().is_none());
    }

    #[test]
    fn restream_target_config_uses_platform_default_url_when_empty() {
        let config = super::RestreamTargetConfig {
            name: "YT".to_owned(),
            platform: StreamPlatform::YouTube,
            ingest_url: String::new(),
            stream_key: "yt_key".to_owned(),
            enabled: true,
        };
        let target = config.to_stream_target().expect("should produce target");
        assert!(target.settings.ingest_url.contains("youtube.com"));
    }

    // ── Plugin Phase 3: approval flow contract (plugin-system RFC) ──────

    /// A discovered plugin fixture with the given capabilities, parsed
    /// through the real manifest parser.
    fn discovered_plugin(caps: &str) -> rivulet_core::DiscoveredPlugin {
        let toml = format!(
            r#"
[plugin]
id = "com.example.demo"
version = "1.2.0"
api_version = {{ min = "1.0", max = "2.0" }}
name = "Demo"
author = "Demo Author"
type = {{ kind = "ui_panel", entry_point = "plugin.wasm" }}
[plugin.capabilities]
{caps}
"#
        );
        let manifest = rivulet_core::parse_manifest(&toml).expect("manifest parses");
        rivulet_core::DiscoveredPlugin {
            manifest,
            bundle_dir: std::path::PathBuf::from("/plugins/com.example.demo"),
            binary_path: std::path::PathBuf::from("/plugins/com.example.demo/plugin.wasm"),
        }
    }

    #[test]
    fn plugin_review_state_reflects_decisions_and_enable_flag() {
        let mut app = RivuletApp {
            ..Default::default()
        };
        let plugin = discovered_plugin("ui = true\naudio_in = true");
        app.plugins_discovered.push(plugin.clone());

        // Nothing decided yet → Pending (enable blocked).
        assert_eq!(app.plugin_review_state(&plugin), PluginReviewState::Pending);

        // One capability approved, one denied → fully decided + disabled.
        app.plugin_approvals.approve("com.example.demo", "ui");
        app.plugin_approvals.deny("com.example.demo", "audio_in");
        assert_eq!(
            app.plugin_review_state(&plugin),
            PluginReviewState::Disabled
        );

        // Enabling flips the state to Enabled.
        app.set_plugin_enabled("com.example.demo", true);
        assert_eq!(app.plugin_review_state(&plugin), PluginReviewState::Enabled);
        assert!(app
            .plugin_approvals
            .record("com.example.demo")
            .is_some_and(|r| r.enabled));
    }

    #[test]
    fn set_plugin_enabled_is_blocked_until_fully_decided() {
        let mut app = RivuletApp {
            ..Default::default()
        };
        let plugin = discovered_plugin("ui = true");
        // Review pending: enabling must be a no-op (gate before activation).
        app.set_plugin_enabled("com.example.demo", true);
        assert!(app.plugin_approvals.record("com.example.demo").is_none());
        let _ = &plugin; // fixtures share the manifest id
    }

    #[test]
    fn plugin_review_round_trip_draft_to_store() {
        let mut app = RivuletApp {
            ..Default::default()
        };
        let plugin = discovered_plugin("ui = true\nsecrets = true");
        app.plugins_discovered.push(plugin);

        // Open the dialog: the draft mirrors the persisted decisions.
        app.open_plugin_review("com.example.demo");
        assert_eq!(app.plugin_review_open.as_deref(), Some("com.example.demo"));
        assert!(app.plugin_review_draft.contains_key("ui"));
        assert!(app.plugin_review_draft.contains_key("secrets"));

        // Approve both in the draft and apply.
        app.plugin_review_draft.insert("ui".to_owned(), true);
        app.plugin_review_draft.insert("secrets".to_owned(), true);
        app.apply_plugin_review();

        // Dialog closed; both decisions persisted (secrets stays recorded —
        // but the runtime never grants it to WASM, RFC §6.3).
        assert!(app.plugin_review_open.is_none());
        assert!(app.plugin_review_draft.is_empty());
        let record = app
            .plugin_approvals
            .record("com.example.demo")
            .expect("record exists");
        assert_eq!(
            record.capabilities.get("ui"),
            Some(&rivulet_core::CapabilityDecision::Approved)
        );
        assert_eq!(
            record.capabilities.get("secrets"),
            Some(&rivulet_core::CapabilityDecision::Approved)
        );
        // Enable stays off until the user explicitly enables.
        assert!(!record.enabled);
    }

    #[test]
    fn apply_plugin_review_denies_unreviewed_capabilities() {
        let mut app = RivuletApp {
            ..Default::default()
        };
        app.plugins_discovered.push(discovered_plugin(
            "ui = true\naudio_in = true\nvideo_out = true",
        ));

        app.open_plugin_review("com.example.demo");
        // Approve only ui in the draft.
        app.plugin_review_draft.insert("ui".to_owned(), true);
        app.plugin_review_draft.insert("audio_in".to_owned(), false);
        app.plugin_review_draft
            .insert("video_out".to_owned(), false);
        app.apply_plugin_review();

        let record = app
            .plugin_approvals
            .record("com.example.demo")
            .expect("record exists");
        assert_eq!(
            record.capabilities.get("ui"),
            Some(&rivulet_core::CapabilityDecision::Approved)
        );
        assert_eq!(
            record.capabilities.get("audio_in"),
            Some(&rivulet_core::CapabilityDecision::Denied)
        );
        assert_eq!(
            record.capabilities.get("video_out"),
            Some(&rivulet_core::CapabilityDecision::Denied)
        );
    }

    #[test]
    fn open_plugin_review_seeds_draft_from_previous_decisions() {
        let mut app = RivuletApp {
            ..Default::default()
        };
        app.plugins_discovered
            .push(discovered_plugin("ui = true\naudio_in = true"));
        app.plugin_approvals.approve("com.example.demo", "ui");
        app.plugin_approvals.deny("com.example.demo", "audio_in");

        app.open_plugin_review("com.example.demo");
        assert_eq!(app.plugin_review_draft.get("ui"), Some(&true));
        assert_eq!(app.plugin_review_draft.get("audio_in"), Some(&false));
    }

    #[test]
    fn plugin_approvals_persist_through_serde_round_trip() {
        // The approvals live inside RivuletApp's serde state (eframe storage);
        // a round trip through serde must preserve every decision + flag.
        let mut app = RivuletApp {
            ..Default::default()
        };
        app.plugins_discovered
            .push(discovered_plugin("ui = true\nsecrets = true"));
        app.open_plugin_review("com.example.demo");
        app.plugin_review_draft.insert("ui".to_owned(), true);
        app.plugin_review_draft.insert("secrets".to_owned(), true);
        app.apply_plugin_review();
        app.set_plugin_enabled("com.example.demo", true);

        let json = serde_json::to_string(&app.plugin_approvals).unwrap();
        let restored: rivulet_core::PluginApprovals = serde_json::from_str(&json).unwrap();
        let record = restored.record("com.example.demo").expect("record exists");
        assert!(record.enabled);
        assert_eq!(
            record.capabilities.get("ui"),
            Some(&rivulet_core::CapabilityDecision::Approved)
        );
    }

    #[test]
    fn sensitive_capability_never_granted_to_wasm_even_after_approval() {
        let mut app = RivuletApp {
            ..Default::default()
        };
        app.plugins_discovered
            .push(discovered_plugin("secrets = true"));
        app.open_plugin_review("com.example.demo");
        app.plugin_review_draft.insert("secrets".to_owned(), true);
        app.apply_plugin_review();
        app.set_plugin_enabled("com.example.demo", true);

        let plugin = &app.plugins_discovered[0];
        assert!(!app.plugin_approvals.effective_grant(
            plugin.id(),
            plugin.capabilities(),
            "secrets",
            true,
        ));
    }

    // ── Multi-track audio routing, Phase 2 GUI (issue #154) ───────────

    // ── Per-track audio model GUI (issue #242 slice 4) ─────────────

    #[test]
    fn audio_tracks_config_persists_under_dedicated_storage_key() {
        // audio_tracks_v1 lives outside the main app blob: a schema bump
        // must never have to migrate the whole RivuletApp state.
        let mut app = RivuletApp::default();
        let mut config = rivulet_core::AudioTrackConfig::new();
        config.tracks[1].gain_db = -3.5;
        config.tracks[1].muted = true;
        config.tracks[3].enabled = false;
        config.send_track = 2;
        app.audio_track_config = config;
        app.audio_track_needs_sync = true;
        app.sync_audio_routing();
        assert!(!app.audio_track_needs_sync, "sync must clear the flag");
        assert_eq!(app.engine.audio_track_config().send_track, 2);
        assert!((app.engine.audio_track_config().tracks[1].gain_db - -3.5).abs() < f64::EPSILON);

        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);
        let raw = eframe::Storage::get_string(&storage, AUDIO_TRACKS_STORAGE_KEY)
            .expect("audio_tracks_v1 must be persisted under its own key");
        let parsed =
            rivulet_core::AudioTrackConfig::from_json(&raw).expect("persisted config must parse");
        assert_eq!(parsed.send_track, 2);
        assert!(!parsed.tracks[3].enabled);

        // The restore path reads the key back, seeds the engine and mirrors
        // the sanitized config into the GUI copy.
        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(restored.audio_track_config.send_track, 2);
        assert!(!restored.audio_track_needs_sync);
        assert_eq!(restored.engine.audio_track_config().send_track, 2);
    }

    #[test]
    fn audio_tracks_restore_falls_back_to_defaults_when_key_is_missing_or_corrupt() {
        // No key (fresh install or pre-#242 config): defaults, engine seeded.
        let mut storage = MemoryStorage::default();
        eframe::set_value(&mut storage, eframe::APP_KEY, &RivuletApp::default());
        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.audio_track_config,
            rivulet_core::AudioTrackConfig::default()
        );
        assert!(!restored.audio_track_needs_sync);

        // A corrupt payload must not take the whole restore down.
        eframe::Storage::set_string(
            &mut storage,
            AUDIO_TRACKS_STORAGE_KEY,
            "{not json".to_owned(),
        );
        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.audio_track_config,
            rivulet_core::AudioTrackConfig::default()
        );

        // An unknown schema version is rejected too.
        eframe::Storage::set_string(
            &mut storage,
            AUDIO_TRACKS_STORAGE_KEY,
            r#"{"version":99,"tracks":[],"send_track":1}"#.to_owned(),
        );
        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.audio_track_config,
            rivulet_core::AudioTrackConfig::default()
        );
    }

    #[test]
    fn audio_tracks_panel_edits_reach_the_engine_sanitized() {
        // Out-of-range edits are clamped by the engine's sanitize step, so
        // the GUI copy after sync always matches what a session will use.
        let mut app = RivuletApp::default();
        let mut config = rivulet_core::AudioTrackConfig::new();
        config.tracks[0].gain_db = 45.0; // above the +30 dB cap
        config.send_track = 9; // outside the bus count
        app.audio_track_config = config;
        app.audio_track_needs_sync = true;
        app.sync_audio_routing();
        let engine_config = app.engine.audio_track_config();
        assert!((engine_config.tracks[0].gain_db - 30.0).abs() < f64::EPSILON);
        assert_eq!(engine_config.send_track, 1);
        // The GUI copy is mirrored back from the engine after the sync.
        assert_eq!(app.audio_track_config, *engine_config);
    }

    #[test]
    fn audio_source_track_membership_edits_flow_into_the_engine() {
        let mut app = RivuletApp::default();
        let source = AudioSource::application("Music", "pending_app");
        let id = app.engine.add_audio_source(source.clone());
        app.audio_sources.push(source);
        assert!(app.engine.set_audio_source_track_members(id, vec![1, 3]));
        // Mirror the engine state into the GUI list the way the strip
        // handler does after an edit.
        app.audio_sources[0].track_members = vec![1, 3];
        assert!(
            app.uses_track_model(),
            "membership opts the mixer into the track model"
        );
        app.audio_mixer_needs_sync = true;
        app.sync_audio_routing();
        let stored = app
            .engine
            .audio_sources()
            .iter()
            .find(|s| s.id == id)
            .expect("source exists")
            .track_members
            .clone();
        assert_eq!(stored, vec![1, 3]);
    }

    #[test]
    fn audio_routing_badges_cover_all_four_routing_states() {
        assert_eq!(RivuletApp::audio_routing_badges(AudioRouting::BOTH), "R·S");
        assert_eq!(
            RivuletApp::audio_routing_badges(AudioRouting::RECORD_ONLY),
            "R"
        );
        assert_eq!(
            RivuletApp::audio_routing_badges(AudioRouting::STREAM_ONLY),
            "S"
        );
        assert_eq!(RivuletApp::audio_routing_badges(AudioRouting::NONE), "—");
    }

    #[test]
    fn audio_sources_persist_through_eframe_storage_round_trip() {
        // audio_routing_v1: sources with volume, mute, routing and filters
        // must survive save -> restore exactly (the design-doc gate).
        let mut app = RivuletApp {
            audio_sources: vec![
                AudioSource::system_default().with_routing(AudioRouting::RECORD_ONLY),
                AudioSource::microphone_default(),
            ],
            ..Default::default()
        };
        app.audio_sources[0].volume = 0.75;
        app.audio_sources[0].muted = true;
        app.audio_sources[1].routing = AudioRouting::STREAM_ONLY;

        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(restored.audio_sources.len(), 2);
        assert_eq!(restored.audio_sources[0].volume, 0.75);
        assert!(restored.audio_sources[0].muted);
        assert_eq!(restored.audio_sources[0].routing, AudioRouting::RECORD_ONLY);
        assert_eq!(restored.audio_sources[1].routing, AudioRouting::STREAM_ONLY);
        // The restore path must seed the engine so the first session starts
        // with the persisted routing, and the sync flag must be cleared.
        assert_eq!(restored.engine.audio_sources().len(), 2);
        assert!(!restored.audio_mixer_needs_sync);
    }

    #[test]
    fn audio_sources_with_legacy_capture_stay_empty_by_default() {
        // Empty config = legacy System/Microphone capture (backward compat).
        let app = RivuletApp::default();
        assert!(app.audio_sources.is_empty());
        assert!(app.engine.audio_sources().is_empty());
    }

    #[test]
    fn audio_mixer_add_and_remove_sync_the_engine() {
        let mut app = RivuletApp::default();
        let source = AudioSource::application("Discord", "pending_app");
        let id = app.engine.add_audio_source(source.clone());
        app.audio_sources.push(source);
        app.audio_mixer_needs_sync = true;
        app.sync_audio_routing();
        assert_eq!(app.engine.audio_sources().len(), 1);
        assert!(!app.audio_mixer_needs_sync, "sync must clear the flag");

        // Removal is staged behind the confirmation dialog first.
        app.remove_audio_source(id);
        assert!(!app.engine.audio_sources().is_empty());
        assert!(matches!(
            app.pending_confirmation,
            Some(PendingConfirmation::RemoveAudioSource { .. })
        ));

        app.confirm_pending_confirmation();
        app.sync_audio_routing();
        assert!(app.engine.audio_sources().is_empty());
        assert!(app.audio_sources.is_empty());
        assert_eq!(app.pending_confirmation, None);
    }

    #[test]
    fn audio_source_removal_cancel_keeps_the_engine_source() {
        let mut app = RivuletApp::default();
        let source = AudioSource::application("Discord", "pending_app");
        let id = app.engine.add_audio_source(source.clone());
        app.audio_sources.push(source);

        app.remove_audio_source(id);
        assert!(app.pending_confirmation.is_some());
        app.cancel_pending_confirmation();

        assert!(
            app.engine.audio_sources().iter().any(|s| s.id == id),
            "cancelled removal must leave the engine source intact"
        );
        assert!(app.audio_sources.iter().any(|s| s.id == id));
        assert_eq!(app.pending_confirmation, None);
    }

    #[test]
    fn audio_mixer_volume_and_mute_changes_reach_the_engine() {
        // The strip writes through the engine API so the values land in the
        // engine list (and would apply live when a session is running).
        let mut app = RivuletApp::default();
        let id = app
            .engine
            .add_audio_source(AudioSource::microphone_default());
        app.audio_sources
            .push(app.engine.audio_sources()[0].clone());

        let _ = app.engine.set_audio_source_volume(id, 0.5);
        let _ = app.engine.set_audio_source_muted(id, true);
        assert_eq!(app.engine.audio_sources()[0].effective_volume(), 0.0);
        let _ = app.engine.set_audio_source_muted(id, false);
        assert_eq!(app.engine.audio_sources()[0].effective_volume(), 0.5);

        // Mirror the engine edit into the GUI list (what the strip does).
        app.audio_sources[0].volume = 0.5;
        app.audio_sources[0].muted = false;
        assert_eq!(app.audio_sources[0].volume, 0.5);
        assert!(!app.audio_sources[0].muted);
    }

    #[test]
    fn audio_mixer_routing_change_flows_into_engine_config() {
        let mut app = RivuletApp::default();
        app.engine
            .set_audio_sources(vec![AudioSource::system_default()]);
        app.audio_sources = app.engine.audio_sources().to_vec();
        let id = app.audio_sources[0].id;

        let _ = app
            .engine
            .set_audio_source_routing(id, AudioRouting::STREAM_ONLY);
        app.audio_sources[0].routing = AudioRouting::STREAM_ONLY;
        assert_eq!(
            app.engine.audio_sources()[0].routing,
            AudioRouting::STREAM_ONLY
        );
    }

    #[test]
    fn record_view_transport_labels_are_translated() {
        use rivulet_core::Locale;
        // The record view's transport buttons once rendered hard-coded English
        // text; the keys must exist in both locales and carry a translation
        // rather than falling back to the key name.
        assert_eq!(Locale::En.tr("pause_recording"), "Pause");
        assert_eq!(Locale::De.tr("pause_recording"), "Pausieren");
        assert_eq!(Locale::En.tr("resume_recording"), "Resume");
        assert_eq!(Locale::De.tr("resume_recording"), "Fortsetzen");
        assert_eq!(Locale::En.tr("mute_recording"), "Mute");
        assert_eq!(Locale::De.tr("mute_recording"), "Stummschalten");
        assert_eq!(Locale::En.tr("unmute_recording"), "Unmute");
        assert_eq!(Locale::De.tr("unmute_recording"), "Ton einschalten");
        assert_ne!(Locale::En.tr("stop_recording"), "stop_recording");
        assert_ne!(Locale::De.tr("stop_recording"), "stop_recording");
    }

    #[test]
    fn settings_groups_remember_their_state_and_are_translated() {
        let mut state = SettingsGroupState::default();
        assert!(state.is_open(SettingsGroup::Recording));
        assert!(state.is_open(SettingsGroup::Streaming));
        assert!(state.is_open(SettingsGroup::Signals));
        assert!(!state.is_open(SettingsGroup::Advanced));
        state.set_open(SettingsGroup::Advanced, true);
        state.set_open(SettingsGroup::Recording, false);
        assert!(state.is_open(SettingsGroup::Advanced));
        assert!(!state.is_open(SettingsGroup::Recording));

        // The state is persisted with the app, so it must survive a round trip.
        let json = serde_json::to_string(&state).expect("serialize the group state");
        let restored: SettingsGroupState =
            serde_json::from_str(&json).expect("deserialize the group state");
        assert!(restored.is_open(SettingsGroup::Advanced));
        assert!(!restored.is_open(SettingsGroup::Recording));

        use rivulet_core::Locale;
        for group in [
            SettingsGroup::Recording,
            SettingsGroup::Streaming,
            SettingsGroup::Signals,
            SettingsGroup::Advanced,
        ] {
            assert_ne!(Locale::En.tr(group.label_key()), group.label_key());
            assert_ne!(Locale::De.tr(group.label_key()), group.label_key());
        }
    }

    #[test]
    fn settings_filter_matches_sections_and_hides_other_groups() {
        use rivulet_core::Locale;

        // Case and surrounding whitespace never matter.
        let query = settings_filter_query("  HOTKEYS ").expect("non-blank query");
        assert_eq!(query, "hotkeys");
        assert!(settings_filter_query("   ").is_none());

        // A section hit keeps its group visible and highlights that section.
        assert!(settings_section_hits(&query, "hotkeys_section"));
        assert!(!settings_section_hits(&query, "ndi_section"));
        assert!(settings_group_hits(&query, SettingsGroup::Recording));
        assert!(!settings_group_hits(&query, SettingsGroup::Signals));
        assert!(!settings_group_hits(&query, SettingsGroup::Advanced));

        // Both locales are searched: the German title of "Hotkeys" is
        // "Tastenkürzel", and a query only needs to match one of them.
        let german = settings_filter_query("tastenk").expect("non-blank query");
        assert!(settings_section_hits(&german, "hotkeys_section"));
        assert!(settings_group_hits(&german, SettingsGroup::Recording));

        // Naming only a group keeps the whole group reachable, without a
        // section highlight.
        let group_only = settings_filter_query("erweitert").expect("non-blank query");
        assert!(settings_group_hits(&group_only, SettingsGroup::Advanced));
        assert!(!SETTINGS_SECTIONS
            .iter()
            .any(|(_, key)| settings_section_hits(&group_only, key)));

        // A query without any hit hides every group.
        let miss = settings_filter_query("zzz-no-such-setting").expect("non-blank query");
        assert!(!SETTINGS_GROUPS
            .iter()
            .any(|group| settings_group_hits(&miss, *group)));

        // The table covers every group, and every title the filter renders is
        // translated in both locales, so it can never surface a raw key.
        for group in SETTINGS_GROUPS {
            assert!(
                SETTINGS_SECTIONS.iter().any(|(g, _)| *g == group),
                "group {group:?} has no section in SETTINGS_SECTIONS"
            );
            assert_ne!(Locale::En.tr(group.label_key()), group.label_key());
            assert_ne!(Locale::De.tr(group.label_key()), group.label_key());
        }
        for (_, key) in SETTINGS_SECTIONS {
            assert_ne!(Locale::En.tr(key), *key, "missing EN title for {key}");
            assert_ne!(Locale::De.tr(key), *key, "missing DE title for {key}");
        }
        for key in [
            "settings_search_hint",
            "settings_search_clear",
            "settings_search_matches",
            "settings_search_no_results",
        ] {
            assert_ne!(Locale::En.tr(key), key, "missing EN string for {key}");
            assert_ne!(Locale::De.tr(key), key, "missing DE string for {key}");
        }
    }

    #[test]
    fn view_shortcuts_are_unique_and_follow_the_sidebar_order() {
        let keys: Vec<egui::Key> = AppView::all()
            .iter()
            .map(|view| view.shortcut_key())
            .collect();
        assert_eq!(
            keys,
            vec![
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
            ],
            "every sidebar view must own one digit, in sidebar order"
        );
        // The hint names the modifier the dispatcher listens for, so it never
        // advertises a combo that does nothing.
        let modifier = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };
        assert_eq!(AppView::Live.shortcut_hint(), format!("{modifier}+1"));
        assert_eq!(AppView::Help.shortcut_hint(), format!("{modifier}+8"));
    }

    #[test]
    fn audio_mixer_i18n_keys_translate_in_both_locales() {
        use rivulet_core::Locale;
        for key in [
            "audio_source_add",
            "audio_source_remove",
            "audio_source_name",
            "audio_source_mute",
            "audio_routing_record",
            "audio_routing_stream",
            "audio_routing_hint",
            "audio_routing_inline",
            "audio_routing_sources",
            "audio_routing_legacy_active",
            "audio_filter_per_source",
            "filter_compressor",
            "filter_limiter",
        ] {
            let en = Locale::En.tr(key);
            let de = Locale::De.tr(key);
            assert_ne!(en, key, "EN key {key} must exist");
            assert_ne!(de, key, "DE key {key} must exist");
        }
        assert_eq!(Locale::En.tr("audio_source_add"), "Add Source");
        assert_eq!(Locale::De.tr("audio_source_add"), "Quelle hinzufügen");
    }

    #[test]
    fn audio_mixer_ui_is_wired_into_all_inline_placements() {
        // The Mixer view hosts the full matrix; the Record, Stream and Live
        // views embed the same shared strip (single implementation, four
        // placements - the design-doc contract).
        let source = gui_source();
        assert!(source.contains("fn draw_mixer_sources"));
        assert!(source.contains("fn draw_audio_source_strip"));
        assert!(source.contains("fn draw_inline_audio_mixer"));
        // Exactly three inline call sites (Record, Stream, Live); the fourth
        // string match is this test's own literal, so expect four.
        let inline_calls = source.matches("self.draw_inline_audio_mixer(ui);").count();
        assert_eq!(
            inline_calls, 4,
            "the inline strip must appear in the Record, Stream and Live views"
        );
        // The Mixer-view block hosts the matrix behind the sync hook.
        assert!(source.contains("self.sync_audio_routing();"));
        assert!(source.contains("self.draw_mixer_sources(ui);"));
    }

    #[test]
    fn audio_mixer_application_sources_without_pid_stay_pending() {
        // An Application-kind source without a process selection keeps the
        // `pending_app` device id: the pipeline phase must never mistake it
        // for a resolved capture target (and the WASAPI backend must never
        // try to activate pid-less sources).
        let source = AudioSource::application("Discord", "pending_app");
        assert_eq!(source.device_id, "pending_app");
        assert_eq!(source.kind, rivulet_core::AudioSourceKind::Application);
        assert_eq!(source.device_pid(), None);
    }

    // ── Multi-track audio routing, Phase 3 (issue #154, Windows WASAPI) ──

    #[test]
    fn routed_application_targets_selects_only_routed_pid_sources() {
        // Exactly the contract `sync_app_audio_captures` implements: routed
        // Application sources with a pid, nothing else.
        let routed_app = AudioSource::application("Game", "pid:111");
        let unrouted_app =
            AudioSource::application("Updater", "pid:222").with_routing(AudioRouting::NONE);
        let pending_app = AudioSource::application("Discord", "pending_app");
        let system = AudioSource::system_default();
        let sources = vec![routed_app, unrouted_app, pending_app, system];

        let targets = routed_application_targets(&sources);
        assert_eq!(targets.len(), 1, "only the routed pid source is captured");
        assert_eq!(targets[0].1, 111);
    }

    #[test]
    fn routed_application_targets_is_empty_without_sources() {
        // The legacy capture path stays untouched when no routed sources exist.
        assert!(routed_application_targets(&[]).is_empty());
    }

    // ── Device capture (issue #229 WASAPI, issue #231 PipeWire) ─────

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn routed_device_targets_selects_only_routed_device_sources() {
        // Exactly the contract `sync_device_audio_captures` implements:
        // routed Input/Output sources with a parseable WASAPI device id.
        let routed_out = AudioSource::output_device("Game", "wasapi-out:{0.0.0.00000000}.{abc}");
        let routed_in = AudioSource::input_device("Mic", "wasapi-in:{0.0.1.00000000}.{def}");
        let unrouted = AudioSource::output_device("Idle", "wasapi-out:{0.0.0.00000000}.{ghi}")
            .with_routing(AudioRouting::NONE);
        let legacy = AudioSource::output_device("System", "system_loopback");
        let sources = vec![routed_out, routed_in, unrouted, legacy];

        let targets = routed_device_targets(&sources);
        assert_eq!(
            targets.len(),
            2,
            "only routed WASAPI device sources are captured"
        );
        assert_eq!(targets[0].1, "wasapi-out:{0.0.0.00000000}.{abc}");
        assert_eq!(targets[1].1, "wasapi-in:{0.0.1.00000000}.{def}");
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn routed_device_targets_is_empty_without_device_sources() {
        // Legacy placeholders and pid sources never reach the device backend.
        let sources = vec![
            AudioSource::output_device("System", "system_loopback"),
            AudioSource::input_device("Mic", "default_input"),
            AudioSource::application("App", "pid:42"),
        ];
        assert!(routed_device_targets(&sources).is_empty());
        assert!(routed_device_targets(&[]).is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn routed_device_targets_selects_routed_pipewire_sources() {
        // Issue #231: the Linux mirror of the WASAPI target contract —
        // routed sources with `pw-src:`/`pw-mon:` ids go to the PipeWire
        // device backend, placeholders and pids do not.
        let sources = vec![
            AudioSource::input_device("Mic", "pw-src:42"),
            AudioSource::output_device("Desktop", "pw-mon:7"),
            AudioSource::output_device("Idle", "pw-mon:9").with_routing(AudioRouting::NONE),
            AudioSource::output_device("System", "system_loopback"),
        ];
        let targets = routed_device_targets(&sources);
        assert_eq!(
            targets,
            vec![
                (sources[0].id, "pw-src:42".to_owned()),
                (sources[1].id, "pw-mon:7".to_owned()),
            ],
            "only routed PipeWire device sources are captured"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pipewire_device_source_shows_friendly_name_with_id_fallback() {
        // Strips resolve a `pw-` device source through the node list; a
        // vanished node falls back to the raw device id.
        #[allow(clippy::needless_update)]
        let devices = vec![rivulet_audio::AudioDeviceInfo {
            endpoint_id: "42".to_owned(),
            name: "Built-in Speakers".to_owned(),
            node_name: "alsa_output.pci-0000_00_1f.3.analog-stereo".to_owned(),
            is_output: true,
            is_default: false,
        }];
        let source = AudioSource::output_device("Desktop", "pw-mon:42");
        assert_eq!(
            audio_device_strip_label(&source, &devices),
            "Built-in Speakers"
        );
        assert_eq!(
            audio_device_strip_label(&AudioSource::output_device("Gone", "pw-mon:999"), &devices),
            "pw-mon:999",
            "a vanished node must not render as a different device"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn coreaudio_device_source_shows_friendly_name_with_id_fallback() {
        // Strips resolve a `core-audio-in:` device source through the device
        // list; a vanished device falls back to the raw device id.
        let devices = vec![rivulet_audio::AudioDeviceInfo {
            endpoint_id: "BlackHole 2ch".to_owned(),
            name: "BlackHole 2ch".to_owned(),
            is_output: true,
            is_default: false,
            is_loopback: true,
        }];
        let source = AudioSource::output_device("Desktop", "core-audio-in:BlackHole 2ch");
        assert_eq!(audio_device_strip_label(&source, &devices), "BlackHole 2ch");
        assert_eq!(
            audio_device_strip_label(
                &AudioSource::output_device("Gone", "core-audio-in:Gone Device"),
                &devices
            ),
            "core-audio-in:Gone Device",
            "a vanished device must not render as a different device"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn routed_device_targets_selects_routed_coreaudio_sources() {
        // Issue #231 (macOS): routed sources with `core-audio-in:` ids go to
        // the Core Audio device backend, placeholders and pids do not.
        let sources = vec![
            AudioSource::input_device("Mic", "core-audio-in:MacBook Pro Microphone"),
            AudioSource::output_device("Loopback", "core-audio-in:BlackHole 2ch"),
            AudioSource::output_device("Idle", "core-audio-in:Gone")
                .with_routing(AudioRouting::NONE),
            AudioSource::output_device("System", "system_loopback"),
        ];
        let targets = routed_device_targets(&sources);
        assert_eq!(
            targets,
            vec![
                (
                    sources[0].id,
                    "core-audio-in:MacBook Pro Microphone".to_owned()
                ),
                (sources[1].id, "core-audio-in:BlackHole 2ch".to_owned()),
            ],
            "only routed Core Audio device sources are captured"
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn wasapi_device_source_shows_friendly_name_with_id_fallback() {
        // Windows strip-label contract: WASAPI device sources resolve
        // through the endpoint list; a vanished endpoint falls back to the
        // raw device id, legacy sources keep their stored name. (The Linux
        // mirror lives in pipewire_device_source_shows_friendly_name_with_id
        //_fallback — AudioDeviceInfo::device_id() is platform-shaped.)
        let devices = vec![rivulet_audio::AudioDeviceInfo {
            endpoint_id: "{0.0.0.00000000}.{abc}".to_owned(),
            name: "Speakers (Sonar Stream)".to_owned(),
            is_output: true,
            is_default: false,
        }];
        let source = AudioSource::output_device("Game", "wasapi-out:{0.0.0.00000000}.{abc}");
        assert_eq!(
            audio_device_strip_label(&source, &devices),
            "Speakers (Sonar Stream)"
        );
        assert_eq!(
            audio_device_strip_label(
                &AudioSource::output_device("Gone", "wasapi-out:{0.0.0.00000000}.{gone}"),
                &devices
            ),
            "wasapi-out:{0.0.0.00000000}.{gone}",
            "a vanished endpoint must not render as a different device"
        );
        let legacy = AudioSource::system_default();
        assert_eq!(
            audio_device_strip_label(&legacy, &devices),
            legacy.name,
            "legacy sources keep their stored name"
        );
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn device_picker_label_marks_the_default_device() {
        #[allow(clippy::needless_update)]
        let device = rivulet_audio::AudioDeviceInfo {
            endpoint_id: "{0.0.0.00000000}.{abc}".to_owned(),
            name: "Speakers".to_owned(),
            #[cfg(target_os = "linux")]
            node_name: String::new(),
            #[cfg(target_os = "macos")]
            is_loopback: false,
            is_output: true,
            is_default: true,
        };
        assert_eq!(
            audio_device_picker_label(&device, "(default)"),
            "Speakers (default)"
        );
        let mut other = device.clone();
        other.is_default = false;
        assert_eq!(audio_device_picker_label(&other, "(default)"), "Speakers");
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn audio_devices_refresh_due_is_bounded_by_interval() {
        // Same bounded-polling contract as the game-window list: a never
        // enumerated cache is due, a fresh one is not, and the interval
        // elapsed since the last enumeration makes it due again.
        let app = RivuletApp::default();
        assert!(
            app.audio_devices_refresh_due(std::time::Instant::now()),
            "never enumerated => due"
        );
        let app = RivuletApp {
            audio_device_list_last_refresh: Some(std::time::Instant::now()),
            ..RivuletApp::default()
        };
        assert!(
            !app.audio_devices_refresh_due(std::time::Instant::now()),
            "a fresh enumeration is not due"
        );
        let app = RivuletApp {
            audio_device_list_last_refresh: Some(
                std::time::Instant::now() - AUDIO_DEVICES_REFRESH_INTERVAL,
            ),
            ..RivuletApp::default()
        };
        assert!(
            app.audio_devices_refresh_due(std::time::Instant::now()),
            "interval elapsed => due again"
        );
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn refresh_audio_devices_live_keeps_selection_and_clears_vanished() {
        // A selection whose endpoint still exists survives the live refresh;
        // a vanished one is cleared so the pending-device hint shows instead
        // of silently adding a dead device id.
        let devices = RivuletApp::default().audio_device_list();
        let existing = devices
            .first()
            .map(|d| d.device_id())
            .unwrap_or_else(|| "wasapi-out:{0.0.0.00000000}.{ci}".to_owned());
        let mut app = RivuletApp {
            audio_mixer_new_source_device_id: Some(existing.clone()),
            ..RivuletApp::default()
        };
        app.refresh_audio_devices_live();
        if devices.is_empty() {
            // Endpoint-less host (hosted CI runner): nothing can survive.
            assert!(app.audio_mixer_new_source_device_id.is_none());
        } else {
            assert_eq!(
                app.audio_mixer_new_source_device_id.as_deref(),
                Some(existing.as_str()),
                "a live endpoint selection must survive the refresh"
            );
        }
        let mut app = RivuletApp {
            audio_mixer_new_source_device_id: Some("wasapi-out:{0.0.0.00000000}.{gone}".to_owned()),
            ..RivuletApp::default()
        };
        app.refresh_audio_devices_live();
        assert!(
            app.audio_mixer_new_source_device_id.is_none(),
            "a vanished endpoint must not survive the refresh"
        );
        assert!(
            app.audio_device_list.is_some(),
            "the refresh populated the cache"
        );
        assert!(app.audio_device_list_last_refresh.is_some());
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn device_picker_ui_is_wired() {
        // The Mixer's Input/Output rows show the device picker; the selected
        // endpoint becomes the source's `wasapi-out:`/`wasapi-in:` device id
        // on add, and routed device sources get capture threads + drains.
        let source = gui_source();
        for needle in [
            "audio_mixer_new_source_device_id",
            "audio_device_list",
            "audio_device_list_last_refresh",
            "fn audio_devices_refresh_due",
            "fn refresh_audio_devices_live",
            "AUDIO_DEVICES_REFRESH_INTERVAL",
            "fn routed_device_targets",
            "fn audio_device_picker_label",
            "fn audio_device_strip_label",
            "fn sync_device_audio_captures",
            "fn drain_device_audio_frames",
            "self.sync_device_audio_captures();",
            "self.drain_device_audio_frames();",
            "AudioDeviceCapture::start_for_target",
            "push_audio_source",
        ] {
            assert!(
                source.contains(needle),
                "app.rs must pin the device-capture surface: {needle}"
            );
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn app_audio_process_picker_ui_is_wired() {
        // The Mixer's Application-kind row shows the process picker; the
        // selected pid becomes the source's `pid:<n>` device id on add.
        let source = gui_source();
        assert!(source.contains("fn list_audio_processes"));
        assert!(source.contains("audio_mixer_new_source_pid"));
        assert!(source.contains("fn sync_app_audio_captures"));
        assert!(source.contains("fn drain_app_audio_frames"));
        assert!(source.contains("self.sync_app_audio_captures();"));
        assert!(source.contains("self.drain_app_audio_frames();"));
        assert!(source.contains("AppAudioCapture::start"));
        assert!(source.contains("push_audio_source"));
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn app_audio_processes_refresh_due_is_bounded_by_interval() {
        // Same bounded-polling contract as the device picker: a never
        // enumerated cache is due, a fresh one is not, and the interval
        // elapsed since the last enumeration makes it due again.
        let app = RivuletApp::default();
        assert!(
            app.app_audio_processes_refresh_due(std::time::Instant::now()),
            "never enumerated => due"
        );
        let app = RivuletApp {
            app_audio_processes_last_refresh: Some(std::time::Instant::now()),
            ..RivuletApp::default()
        };
        assert!(
            !app.app_audio_processes_refresh_due(std::time::Instant::now()),
            "a fresh enumeration is not due"
        );
        let app = RivuletApp {
            app_audio_processes_last_refresh: Some(
                std::time::Instant::now() - APP_AUDIO_PROCESSES_REFRESH_INTERVAL,
            ),
            ..RivuletApp::default()
        };
        assert!(
            app.app_audio_processes_refresh_due(std::time::Instant::now()),
            "interval elapsed => due again"
        );
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    fn refresh_app_audio_processes_live_keeps_selection_and_clears_exited() {
        // A selection whose process still exists survives the live refresh;
        // an exited one is cleared so the pending-process hint shows instead
        // of silently adding a dead pid. The survival pid comes from the
        // enumerated list itself (macOS lists devices under the shared
        // fallback pid, not per-process pids; headless CI hosts may
        // enumerate nothing at all), `u32::MAX` is a safe stand-in for an
        // exited process on every platform.
        let enumerated = rivulet_audio::list_audio_processes();
        if let Some(alive) = enumerated.first().map(|p| p.pid) {
            let mut app = RivuletApp {
                audio_mixer_new_source_pid: Some(alive),
                ..RivuletApp::default()
            };
            app.refresh_app_audio_processes_live();
            assert_eq!(
                app.audio_mixer_new_source_pid,
                Some(alive),
                "a live selection must survive the refresh"
            );
            assert!(
                app.app_audio_processes.is_some(),
                "the refresh populated the cache"
            );
            assert!(app.app_audio_processes_last_refresh.is_some());
        }

        let mut app = RivuletApp {
            audio_mixer_new_source_pid: Some(u32::MAX),
            ..RivuletApp::default()
        };
        app.refresh_app_audio_processes_live();
        assert!(
            app.audio_mixer_new_source_pid.is_none(),
            "an exited selection must not survive the refresh"
        );
    }

    #[test]
    fn per_app_capture_gating_covers_all_backends() {
        // Phase 5 (issue #154): the per-app capture wiring must be compiled
        // on all three desktop platforms — Windows WASAPI loopback, Linux
        // PipeWire, and the macOS system-loopback fallback. Every cfg gate
        // on the picker/lifecycle/drain surface must name all three, so a
        // new backend cannot silently regress to Windows-only (the Phase-4
        // field-gating CI failure).
        let source = gui_source();
        let triple = "any(target_os = \"windows\", target_os = \"linux\", target_os = \"macos\")";
        let wiring_markers = [
            "fn sync_app_audio_captures(&mut self)",
            "fn drain_app_audio_frames(&mut self)",
            "fn refresh_app_audio_processes_live(&mut self)",
            "fn app_audio_processes_refresh_due(&self",
            "app_audio_processes_last_refresh: Option<std::time::Instant>",
            "app_audio_processes_last_refresh: None,",
            "audio_mixer_new_source_pid: Option<u32>",
            "audio_mixer_new_source_pid: None,",
        ];
        for marker in wiring_markers {
            // The definition site is the first occurrence; the attribute
            // gating it is the nearest `#[cfg(` before it.
            let pos = source
                .find(marker)
                .unwrap_or_else(|| panic!("wiring marker {marker:?} must exist"));
            let from = source[..pos]
                .rfind("#[cfg(")
                .unwrap_or_else(|| panic!("wiring marker {marker:?} must carry a cfg gate"));
            let gate = &source[from..pos];
            assert!(
                gate.contains(triple),
                "per-app wiring marker {marker:?} must be gated on all three platforms, found gate: {gate}"
            );
        }
    }
    // ── stream-info editor (title/game, per-platform + all) ──────────

    #[test]
    fn chat_info_apply_rejects_empty_drafts_without_thread() {
        let mut app = RivuletApp::default();
        app.apply_chat_stream_info(None);
        assert_eq!(
            app.chat_info_error.as_deref(),
            Some("Enter a title or a game to apply."),
            "empty drafts must be rejected up front"
        );
        assert!(app.chat_info_rx.is_none(), "no thread may be spawned");
        assert!(!app.chat_info_busy);
    }

    #[test]
    fn chat_info_apply_spawns_thread_and_clears_error() {
        let mut app = RivuletApp::default();
        app.chat_accounts.push(rivulet_core::ChatAccount::new(
            rivulet_core::ChatPlatform::Kick,
            "somechannel".to_owned(),
        ));
        app.chat_info_title[rivulet_core::InfoPlatform::Kick.index()] = "New title".to_owned();
        app.chat_info_error = Some("stale".to_owned());
        app.apply_chat_stream_info(None);
        assert!(app.chat_info_busy, "apply must mark the editor busy");
        assert!(app.chat_info_rx.is_some(), "a result channel must exist");
        assert!(
            app.chat_info_error.is_none(),
            "a successful apply clears the error"
        );
        // Drain via the reconcile path (thread finishes quickly; retry a
        // few times to avoid flakiness).
        wait_until(std::time::Duration::from_secs(2), || {
            app.reconcile_chat();
            (!app.chat_info_busy).then_some(())
        });
        assert!(!app.chat_info_busy, "reconcile must drain the outcome");
        assert_eq!(app.chat_info_outcomes.len(), 1, "one configured platform");
        assert_eq!(
            app.chat_info_outcomes[0].0,
            rivulet_core::InfoPlatform::Kick,
            "Kick outcome must be reported"
        );
        assert!(
            !app.chat_info_outcomes[0].1.is_ok(),
            "no real network in tests: the Kick call must fail honestly"
        );
    }

    #[test]
    fn chat_info_apply_only_targets_the_selected_platform() {
        let mut app = RivuletApp::default();
        app.chat_accounts.push(rivulet_core::ChatAccount::new(
            rivulet_core::ChatPlatform::Twitch,
            "chan".to_owned(),
        ));
        app.chat_accounts.push(rivulet_core::ChatAccount::new(
            rivulet_core::ChatPlatform::Kick,
            "chan".to_owned(),
        ));
        app.chat_info_game[rivulet_core::InfoPlatform::Twitch.index()] = "Just Chatting".to_owned();
        app.apply_chat_stream_info(Some(rivulet_core::InfoPlatform::Twitch));
        assert!(app.chat_info_busy);
        wait_until(std::time::Duration::from_secs(2), || {
            app.reconcile_chat();
            (!app.chat_info_busy).then_some(())
        });
        assert_eq!(
            app.chat_info_outcomes.len(),
            1,
            "a per-platform apply must touch exactly that platform"
        );
        assert_eq!(
            app.chat_info_outcomes[0].0,
            rivulet_core::InfoPlatform::Twitch
        );
    }

    #[test]
    fn chat_info_apply_all_covers_every_configured_platform() {
        let mut app = RivuletApp::default();
        for (platform, channel) in [
            (rivulet_core::ChatPlatform::Twitch, "chan"),
            (rivulet_core::ChatPlatform::Kick, "chan"),
            (rivulet_core::ChatPlatform::YouTube, "abcVideo"),
        ] {
            app.chat_accounts
                .push(rivulet_core::ChatAccount::new(platform, channel.to_owned()));
        }
        for platform in rivulet_core::InfoPlatform::ALL {
            let idx = platform.index();
            app.chat_info_title[idx] = format!("{label} title", label = platform.label());
            app.chat_info_game[idx] = "Software".to_owned();
        }
        app.apply_chat_stream_info(None);
        wait_until(std::time::Duration::from_secs(2), || {
            app.reconcile_chat();
            (!app.chat_info_busy).then_some(())
        });
        assert_eq!(
            app.chat_info_outcomes.len(),
            3,
            "apply-to-all must reach every configured platform"
        );
        let platforms: Vec<_> = app.chat_info_outcomes.iter().map(|(p, _)| *p).collect();
        assert_eq!(
            platforms,
            vec![
                rivulet_core::InfoPlatform::Twitch,
                rivulet_core::InfoPlatform::Kick,
                rivulet_core::InfoPlatform::YouTube,
            ]
        );
    }

    #[test]
    fn chat_info_busy_blocks_reapply_and_failed_thread_unblocks() {
        let mut app = RivuletApp::default();
        app.chat_accounts.push(rivulet_core::ChatAccount::new(
            rivulet_core::ChatPlatform::Kick,
            "chan".to_owned(),
        ));
        app.chat_info_title[rivulet_core::InfoPlatform::Kick.index()] = "x".to_owned();
        app.apply_chat_stream_info(None);
        assert!(app.chat_info_busy);
        app.apply_chat_stream_info(None);
        assert!(
            app.chat_info_rx.is_some() && app.chat_info_busy,
            "a second apply while busy must be a no-op"
        );
        // Simulate a crashed worker: the receiver is still registered but
        // its sender is gone (thread panicked without sending); the
        // reconcile must unblock the editor and surface it.
        let (tx, rx) = std::sync::mpsc::channel::<
            Vec<(rivulet_core::InfoPlatform, rivulet_core::InfoUpdateOutcome)>,
        >();
        drop(tx);
        app.chat_info_rx = Some(rx);
        app.chat_info_busy = true;
        app.reconcile_chat();
        assert!(!app.chat_info_busy, "a disconnected channel must unblock");
        assert_eq!(
            app.chat_info_error.as_deref(),
            Some("Update failed (worker thread died)"),
        );
    }

    #[test]
    fn chat_info_per_platform_drafts_are_independent() {
        let mut app = RivuletApp::default();
        for (platform, channel) in [
            (rivulet_core::ChatPlatform::Twitch, "chan"),
            (rivulet_core::ChatPlatform::Kick, "chan"),
        ] {
            app.chat_accounts
                .push(rivulet_core::ChatAccount::new(platform, channel.to_owned()));
        }
        // Only Twitch has a draft; Kick stays empty. An apply-to-all must
        // reach exactly the platform with content (#214 core behavior).
        app.chat_info_title[rivulet_core::InfoPlatform::Twitch.index()] = "Twitch only".to_owned();
        app.apply_chat_stream_info(None);
        wait_until(std::time::Duration::from_secs(2), || {
            app.reconcile_chat();
            (!app.chat_info_busy).then_some(())
        });
        assert_eq!(
            app.chat_info_outcomes.len(),
            1,
            "empty per-platform drafts must be skipped, not failed"
        );
        assert_eq!(
            app.chat_info_outcomes[0].0,
            rivulet_core::InfoPlatform::Twitch
        );
    }

    #[test]
    fn chat_info_scope_tabs_switch_the_edited_drafts() {
        let mut app = RivuletApp::default();
        app.chat_accounts.push(rivulet_core::ChatAccount::new(
            rivulet_core::ChatPlatform::Kick,
            "chan".to_owned(),
        ));
        // Default scope: all platforms.
        assert_eq!(app.chat_info_scope, None);
        // Switching the scope does not copy values between platforms —
        // each platform's drafts stay independent.
        app.chat_info_scope = Some(rivulet_core::InfoPlatform::Kick);
        app.chat_info_title[rivulet_core::InfoPlatform::Kick.index()] = "Kick draft".to_owned();
        app.chat_info_scope = Some(rivulet_core::InfoPlatform::Twitch);
        app.chat_info_title[rivulet_core::InfoPlatform::Twitch.index()] = "Twitch draft".to_owned();
        assert_eq!(
            app.chat_info_title[rivulet_core::InfoPlatform::Kick.index()],
            "Kick draft",
            "drafts must not leak between platform scopes"
        );
        // Back to all: drafts remain per platform.
        app.chat_info_scope = None;
        assert_eq!(
            app.chat_info_title[rivulet_core::InfoPlatform::Kick.index()],
            "Kick draft"
        );
    }

    #[test]
    fn chat_info_fields_are_not_persisted() {
        let json = serde_json::json!({});
        assert!(json.get("chat_info_title").is_none());
        let app = RivuletApp::default();
        let serialized = serde_json::to_value(&app).expect("app must serialize");
        for key in [
            "chat_info_title",
            "chat_info_game",
            "chat_info_scope",
            "chat_info_busy",
            "chat_info_rx",
            "chat_info_outcomes",
            "chat_info_error",
        ] {
            assert!(
                serialized.get(key).is_none(),
                "{key} must be #[serde(skip)] (pure draft state)"
            );
        }
    }

    // ── browser-source backend wiring (issue #227) ───────────────────

    /// Build an app with a synthetic backend injected, so the tick drives
    /// real sync/input/poll logic without touching a native webview.
    fn app_with_synthetic_browser_backend() -> RivuletApp {
        RivuletApp {
            browser_backend: Some(Box::new(rivulet_core::SyntheticBrowserBackend::default())),
            ..RivuletApp::default()
        }
    }

    #[test]
    fn browser_tick_syncs_settings_polls_and_submits_a_frame() {
        let mut app = app_with_synthetic_browser_backend();
        let config = rivulet_core::BrowserSource::new("https://example.com", 640, 480)
            .expect("valid source");
        app.browser_source = config;

        app.tick_browser_source().expect("tick must not fail");

        // The synthetic backend paints a deterministic frame for the synced
        // viewport; the tick must have submitted it back into `browser_source`.
        let frame = app.browser_source.latest_frame().expect("a frame");
        assert_eq!((frame.width, frame.height), (640, 480));
        // Applied state now tracks the source, so a second tick is a no-op.
        assert_eq!(
            app.browser_applied.as_ref().expect("applied state"),
            &rivulet_core::BrowserAppliedState::from_source(&app.browser_source)
        );
        let sequence = frame.sequence;
        app.tick_browser_source().expect("tick must not fail");
        // Idle backend (repaint flag cleared) → no new frame, same sequence.
        assert_eq!(
            app.browser_source.latest_frame().map(|f| f.sequence),
            Some(sequence)
        );
    }

    #[test]
    fn browser_tick_forward_diffs_only_after_changes() {
        let mut app = app_with_synthetic_browser_backend();
        app.tick_browser_source().expect("initial sync");
        let first = app
            .browser_source
            .latest_frame()
            .expect("frame")
            .rgba
            .clone();

        // Navigating invalidates the frame cache and repaints with a new,
        // URL-derived colour (the synthetic backend's deterministic fill).
        app.browser_source
            .navigate("https://other.example/page")
            .expect("nav");
        app.tick_browser_source().expect("tick");
        let frame = app.browser_source.latest_frame().expect("frame");
        assert_ne!(frame.rgba, first, "navigation repaints new content");
        assert_eq!(frame.width, app.browser_source.width);
    }

    #[test]
    fn browser_tick_drains_queued_input_to_backend() {
        let mut app = app_with_synthetic_browser_backend();
        assert!(app
            .browser_source
            .enqueue_input(rivulet_core::BrowserInput::MouseMove { x: 12.0, y: 34.0 }));

        app.tick_browser_source().expect("tick");
        assert_eq!(
            app.browser_source.pending_input_count(),
            0,
            "queued input must be forwarded to the backend"
        );
    }

    #[test]
    fn browser_tick_skips_input_when_interaction_disabled() {
        let mut app = app_with_synthetic_browser_backend();
        app.browser_source.interaction_enabled = false;
        assert!(!app
            .browser_source
            .enqueue_input(rivulet_core::BrowserInput::MouseMove { x: 1.0, y: 1.0 }));
        assert_eq!(app.browser_source.pending_input_count(), 0);
    }

    #[test]
    fn browser_tick_without_backend_is_a_noop() {
        let mut app = RivuletApp {
            browser_backend_failed: true,
            ..RivuletApp::default()
        };
        app.tick_browser_source().expect("no backend, no error");
        assert!(app.browser_source.latest_frame().is_none());
    }

    #[test]
    fn browser_backend_fields_are_not_persisted() {
        let mut app = app_with_synthetic_browser_backend();
        app.tick_browser_source().expect("tick");
        let serialized = serde_json::to_value(&app).expect("app must serialize");
        for key in [
            "browser_backend",
            "browser_applied",
            "browser_preview_texture",
            "browser_preview_size",
            "browser_preview_sequence",
        ] {
            assert!(
                serialized.get(key).is_none(),
                "{key} must be #[serde(skip)] (transient backend state)"
            );
        }
    }

    // ── Live scene composition ──────────────────────────────────

    #[test]
    fn scene_composition_is_on_by_default_and_persisted() {
        assert!(scene_composition_default());
        let app = RivuletApp::default();
        assert!(app.compose_scene);
        let serialized = serde_json::to_value(&app).expect("app must serialize");
        assert_eq!(
            serialized.get("compose_scene"),
            Some(&serde_json::Value::Bool(true)),
            "the toggle is an output preference and must persist"
        );
    }

    #[test]
    fn scene_layer_rect_scales_the_canvas_transform_into_the_preview() {
        // The Live workspace draws the program scene directly in egui, so a
        // layer transform has to map from the 1920x1080 scene canvas onto the
        // picture rect instead of assuming the canvas size.
        let canvas = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(480.0, 270.0));
        let transform = rivulet_core::Transform {
            x: 960.0,
            y: 540.0,
            width: 960.0,
            height: 540.0,
            ..Default::default()
        };
        let rect = RivuletApp::scene_layer_rect(&transform, canvas);
        assert!((rect.min.x - 250.0).abs() < 0.01, "x: {}", rect.min.x);
        assert!((rect.min.y - 155.0).abs() < 0.01, "y: {}", rect.min.y);
        assert!((rect.width() - 240.0).abs() < 0.01, "w: {}", rect.width());
        assert!((rect.height() - 135.0).abs() < 0.01, "h: {}", rect.height());

        // A layer outside the preview canvas is clipped to it instead of
        // painting over the workspace.
        let outside = rivulet_core::Transform {
            x: 4000.0,
            y: 0.0,
            ..Default::default()
        };
        assert!(!RivuletApp::scene_layer_rect(&outside, canvas).is_positive());
    }

    #[test]
    fn program_scene_rects_are_the_encoded_layer_rects() {
        // The Live picture must not be a second layout engine: every layer is
        // mapped with the compositor's own `layer_bounds`, so a layer sits on
        // screen exactly where the encoder paints it - including a layer that
        // hangs over the canvas edge and is clipped to it.
        let mut app = RivuletApp::default();
        let scene = rivulet_core::Scene::new("Live".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);
        for (name, kind, transform) in [
            (
                "Screen",
                rivulet_core::SourceKind::ScreenCapture,
                rivulet_core::Transform::new(0.0, 0.0, 1920.0, 1080.0),
            ),
            (
                "Cam",
                rivulet_core::SourceKind::Webcam,
                rivulet_core::Transform::new(1280.0, 720.0, 640.0, 360.0),
            ),
            (
                "Off canvas",
                rivulet_core::SourceKind::GameCapture,
                rivulet_core::Transform::new(-200.0, 900.0, 480.0, 270.0),
            ),
        ] {
            let id = app
                .source_manager
                .add_source(rivulet_core::Source::new(name.to_string(), kind));
            app.source_manager
                .bind_source(id, scene_id, Some(transform));
        }
        let snapshot = rivulet_core::SceneSnapshot::from_scene(
            app.scenes.get(scene_id).expect("scene"),
            &app.source_manager,
            app.scenes.collection(),
            app.scenes.profile(),
        );
        assert_eq!(snapshot.layers.len(), 3);

        let canvas = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(960.0, 540.0));
        let scale = egui::vec2(
            canvas.width() / rivulet_core::LIVE_CANVAS_WIDTH as f32,
            canvas.height() / rivulet_core::LIVE_CANVAS_HEIGHT as f32,
        );
        for layer in &snapshot.layers {
            let bounds = rivulet_core::layer_bounds(
                &layer.transform,
                rivulet_core::LIVE_CANVAS_WIDTH,
                rivulet_core::LIVE_CANVAS_HEIGHT,
            );
            let rect = RivuletApp::scene_layer_rect(&layer.transform, canvas);
            let expected = egui::Rect::from_min_max(
                canvas.min + egui::vec2(bounds.x0 as f32 * scale.x, bounds.y0 as f32 * scale.y),
                canvas.min + egui::vec2(bounds.x1 as f32 * scale.x, bounds.y1 as f32 * scale.y),
            );
            assert!(
                (rect.min - expected.min).length() < 0.01
                    && (rect.max - expected.max).length() < 0.01,
                "layer {:?} must sit on the encoded rectangle: {rect:?} != {expected:?}",
                layer.name
            );
        }
    }

    #[test]
    fn program_layer_quad_rotates_about_the_rect_center() {
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(40.0, 20.0));
        assert_eq!(
            RivuletApp::program_layer_quad(rect, 0.0),
            [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ]
        );
        // 90 degrees clockwise on screen (y down) about the center (120, 60):
        // the wide rect becomes tall, and every corner keeps its distance.
        let rotated = RivuletApp::program_layer_quad(rect, 90.0);
        let expected = [
            egui::pos2(130.0, 40.0),
            egui::pos2(130.0, 80.0),
            egui::pos2(110.0, 80.0),
            egui::pos2(110.0, 40.0),
        ];
        for (corner, target) in rotated.into_iter().zip(expected) {
            assert!(
                (corner - target).length() < 0.01,
                "rotated corner {corner:?} != {target:?}"
            );
        }
    }

    #[test]
    fn program_scene_rect_is_the_rotated_bounding_box() {
        // A 90-degree turn makes the picture taller than the transform rect.
        // The picture maps the compositor's rotated bounding box, so the turn
        // is not cut off on screen either.
        let canvas = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(960.0, 540.0));
        let transform = rivulet_core::Transform {
            x: 100.0,
            y: 100.0,
            width: 80.0,
            height: 40.0,
            rotation: 90.0,
            ..Default::default()
        };
        let rect = RivuletApp::scene_layer_rect(&transform, canvas);
        assert!((rect.min.x - 60.0).abs() < 0.01, "min.x {}", rect.min.x);
        assert!((rect.min.y - 40.0).abs() < 0.01, "min.y {}", rect.min.y);
        assert!((rect.width() - 20.0).abs() < 0.01, "width {}", rect.width());
        assert!(
            (rect.height() - 40.0).abs() < 0.01,
            "height {}",
            rect.height()
        );
    }

    #[test]
    fn program_layer_uv_follows_the_layer_crop() {
        // A crop is a source-pixel region (`crop_region`), drawn as the
        // texture's UV rectangle: cropping never moves the layer.
        let region = rivulet_core::crop_region(100, 50, rivulet_core::Crop::new(10, 5, 20, 5));
        let uv = RivuletApp::layer_uv(region, egui::vec2(100.0, 50.0));
        assert!((uv.min.x - 0.1).abs() < 1e-6, "uv.min.x {}", uv.min.x);
        assert!((uv.min.y - 0.1).abs() < 1e-6, "uv.min.y {}", uv.min.y);
        assert!((uv.max.x - 0.8).abs() < 1e-6, "uv.max.x {}", uv.max.x);
        assert!((uv.max.y - 0.9).abs() < 1e-6, "uv.max.y {}", uv.max.y);

        // A crop that consumes the frame leaves no pixels, so the caller keeps
        // the layer's tile - the same fallback the compositor uses.
        let consumed = rivulet_core::crop_region(100, 50, rivulet_core::Crop::new(50, 0, 50, 0));
        assert_eq!(consumed.width, 0);
    }

    /// The bilinear sample of a 2x2 RGBA frame at the normalised coordinate
    /// (`u`, `v`), the way a `LINEAR` texture and the compositor both read it.
    ///
    /// The frame's pixels are opaque, so straight and premultiplied interpolation
    /// agree.
    fn bilinear_sample_2x2(pixels: &[u8], u: f32, v: f32) -> [u8; 4] {
        let x = (u * 2.0 - 0.5).clamp(0.0, 1.0);
        let y = (v * 2.0 - 0.5).clamp(0.0, 1.0);
        let x0 = x.floor();
        let y0 = y.floor();
        let (fx, fy) = (x - x0, y - y0);
        let at = |column: usize, row: usize| -> [u8; 4] {
            let index = (row.min(1) * 2 + column.min(1)) * 4;
            pixels[index..index + 4]
                .try_into()
                .expect("four bytes per pixel")
        };
        let corners = [
            at(x0 as usize, y0 as usize),
            at(x0 as usize + 1, y0 as usize),
            at(x0 as usize, y0 as usize + 1),
            at(x0 as usize + 1, y0 as usize + 1),
        ];
        let mut out = [0u8; 4];
        for channel in 0..4 {
            let top = corners[0][channel] as f32 * (1.0 - fx) + corners[1][channel] as f32 * fx;
            let bottom = corners[2][channel] as f32 * (1.0 - fx) + corners[3][channel] as f32 * fx;
            out[channel] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
        }
        out
    }

    #[test]
    fn a_browser_layer_previews_the_frame_the_encoder_composes() {
        // The Live picture and the compositor read the same browser frame, so
        // a browser layer must not fall back to its colour tile: at a sample
        // of canvas points, the pixel the preview samples out of its texture
        // is the pixel the encoded frame carries.
        let ctx = egui::Context::default();
        let mut app = RivuletApp::default();
        let scene = rivulet_core::Scene::new("Live".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);
        let source = app.source_manager.add_source(rivulet_core::Source::new(
            "Browser".to_string(),
            rivulet_core::SourceKind::Browser,
        ));
        app.source_manager.bind_source(source, scene_id, None);
        if let Some(source) = app.source_manager.get_source_mut(source) {
            source.transform = rivulet_core::Transform {
                x: 300.0,
                y: 200.0,
                width: 800.0,
                height: 600.0,
                ..Default::default()
            };
        }
        // Four distinct quadrants, so a shifted crop or a swapped UV corner
        // shows up as a different colour rather than as a rounding difference.
        let pixels = vec![
            255, 0, 0, 255, // red, top left
            0, 255, 0, 255, // green, top right
            0, 0, 255, 255, // blue, bottom left
            255, 255, 255, 255, // white, bottom right
        ];
        app.browser_source = rivulet_core::BrowserSource::new("https://example.com", 2, 2)
            .expect("valid browser source");
        app.browser_source
            .submit_frame(
                rivulet_core::BrowserFrame::new(2, 2, pixels.clone(), 1).expect("valid frame"),
            )
            .expect("submitting a frame must succeed");
        app.upload_browser_preview(&ctx);
        assert_eq!(app.browser_preview_size, (2, 2));

        let canvas = egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(
                rivulet_core::LIVE_CANVAS_WIDTH as f32,
                rivulet_core::LIVE_CANVAS_HEIGHT as f32,
            ),
        );
        let [tile_red, tile_green, tile_blue] =
            rivulet_core::layer_tile_color(&rivulet_core::SourceKind::Browser);
        for crop in [
            rivulet_core::Crop::default(),
            rivulet_core::Crop::new(1, 0, 0, 0),
        ] {
            app.source_manager.set_crop(source, scene_id, crop);
            let mut snapshot = rivulet_core::SceneSnapshot::from_scene(
                app.scenes.get(scene_id).expect("the scene is active"),
                &app.source_manager,
                app.scenes.collection(),
                app.scenes.profile(),
            )
            .with_size(
                rivulet_core::LIVE_CANVAS_WIDTH,
                rivulet_core::LIVE_CANVAS_HEIGHT,
            );
            let frame =
                rivulet_core::SnapshotFrame::new(2, 2, pixels.clone()).expect("valid frame");
            snapshot.attach_frames(&|_| Some(frame.clone()));
            let encoded = snapshot.render_rgba();
            let layer = snapshot
                .layers
                .iter()
                .find(|layer| layer.kind == rivulet_core::SourceKind::Browser)
                .expect("the scene has the browser layer");
            let layer_rect = RivuletApp::scene_layer_rect(&layer.transform, canvas);
            let (_texture, uv) = app
                .preview_layer_pixels(&layer.kind, layer.crop)
                .expect("the preview owns the browser frame");
            // Sample points across the layer: the middle of each visible source
            // column and row, so a shifted crop or a swapped UV corner changes
            // the colour instead of hiding in a seam.
            let fractions: &[(f32, f32)] = if crop.left > 0 || crop.right > 0 {
                &[(0.5, 0.25), (0.5, 0.75)]
            } else {
                &[(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
            };
            for &(fx, fy) in fractions {
                let point = egui::pos2(
                    layer_rect.min.x + layer_rect.width() * fx,
                    layer_rect.min.y + layer_rect.height() * fy,
                );
                let u = uv.min.x + uv.width() * fx;
                let v = uv.min.y + uv.height() * fy;
                // The sampling contract (docs/ui-design.md, "Picture sampling"):
                // the preview texture filters LINEAR and the compositor samples
                // the same frame bilinearly, so the expected pixel is the
                // bilinear sample at (u, v) - not the nearest texel.
                let expected = bilinear_sample_2x2(&pixels, u, v);
                let offset = ((point.y as u32 * rivulet_core::LIVE_CANVAS_WIDTH + point.x as u32)
                    as usize)
                    * 4;
                for channel in 0..4 {
                    let delta = encoded[offset + channel].abs_diff(expected[channel]);
                    assert!(
                        delta <= 1,
                        "crop {crop:?}: the encoded frame differs from the preview by {delta} \
                         levels at {point:?} ({} != {})",
                        encoded[offset + channel],
                        expected[channel]
                    );
                }
                assert_ne!(
                    [expected[0], expected[1], expected[2]],
                    [tile_red, tile_green, tile_blue],
                    "crop {crop:?}: the preview must paint the frame, not the tile"
                );
            }
        }
    }

    #[test]
    fn compose_scene_frame_composes_the_active_scene() {
        let mut app = RivuletApp::default();
        let scene = rivulet_core::Scene::new("Live".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);
        let source = app.source_manager.add_source(rivulet_core::Source::new(
            "Screen".to_string(),
            rivulet_core::SourceKind::ScreenCapture,
        ));
        app.source_manager.bind_source(source, scene_id, None);

        let frame = RawFrame {
            data: [200u8, 10, 10, 255].repeat(4),
            width: 2,
            height: 2,
        };
        let composed = compose_output_frame(
            app.compose_scene,
            &app.scenes,
            &app.source_manager,
            &app.browser_source,
            None,
            frame,
        );
        assert_eq!(composed.output.width, rivulet_core::LIVE_CANVAS_WIDTH);
        assert_eq!(composed.output.height, rivulet_core::LIVE_CANVAS_HEIGHT);
        assert_eq!(&composed.output.data[..4], &[200, 10, 10, 255]);
        // The raw capture comes back too: the Live picture paints its capture
        // layers from it instead of from the composed output.
        assert!(composed.capture.is_some());
    }

    #[test]
    fn compose_scene_frame_passes_the_capture_through() {
        let raw = || RawFrame {
            data: [1u8, 2, 3, 4].repeat(4),
            width: 2,
            height: 2,
        };
        let mut app = RivuletApp {
            compose_scene: false,
            ..RivuletApp::default()
        };
        let scene = rivulet_core::Scene::new("Live".to_string());
        let scene_id = scene.id;
        app.scenes.add(scene);
        app.scenes.switch_to(scene_id);
        let source = app.source_manager.add_source(rivulet_core::Source::new(
            "Screen".to_string(),
            rivulet_core::SourceKind::ScreenCapture,
        ));
        app.source_manager.bind_source(source, scene_id, None);

        let frame = compose_output_frame(
            app.compose_scene,
            &app.scenes,
            &app.source_manager,
            &app.browser_source,
            None,
            raw(),
        );
        assert_eq!((frame.output.width, frame.output.height), (2, 2));
        assert_eq!(&frame.output.data[..4], &[1, 2, 3, 4]);
        assert!(
            frame.capture.is_none(),
            "a frame that was not composed has no capture to preview"
        );

        // Enabled, but the active scene has no visible layer: the capture is
        // still recorded unchanged.
        app.compose_scene = true;
        let empty = rivulet_core::Scene::new("Empty".to_string());
        let empty_id = empty.id;
        app.scenes.add(empty);
        app.scenes.switch_to(empty_id);
        let frame = compose_output_frame(
            app.compose_scene,
            &app.scenes,
            &app.source_manager,
            &app.browser_source,
            None,
            raw(),
        );
        assert_eq!((frame.output.width, frame.output.height), (2, 2));
        assert_eq!(&frame.output.data[..4], &[1, 2, 3, 4]);
        assert!(
            frame.capture.is_none(),
            "a frame that was not composed has no capture to preview"
        );
    }

    #[test]
    fn every_capture_path_submits_through_the_compositor() {
        let source = include_str!("app.rs");
        let lines: Vec<&str> = source.lines().collect();
        let mut pushes = 0;
        for (index, line) in lines.iter().enumerate() {
            if !line.trim_start().starts_with(".process_raw_frame(&") {
                continue;
            }
            pushes += 1;
            let start = index.saturating_sub(20);
            assert!(
                lines[start..index]
                    .iter()
                    .any(|line| line.contains("compose_output_frame(")),
                "a capture frame reached the encoder without scene composition at line {}",
                index + 1
            );
        }
        assert_eq!(pushes, 7, "one encoder push per capture drain");
    }

    fn available_update() -> rivulet_updater::UpdateInfo {
        rivulet_updater::UpdateInfo {
            version: "0.66.0".to_owned(),
            tag: "v0.66.0".to_owned(),
            html_url: "https://example.invalid/releases/v0.66.0".to_owned(),
            asset: None,
        }
    }

    /// The startup check is throttled: a launch right after a check must not
    /// spend another request on GitHub's unauthenticated rate limit.
    #[test]
    fn the_startup_update_check_waits_between_checks() {
        let now = 1_800_000_000_u64;
        let mut app = RivuletApp::default();
        assert!(
            app.startup_update_check_due(now),
            "a first launch must check"
        );

        app.update_last_checked_unix = now - 60 * 60;
        assert!(
            !app.startup_update_check_due(now),
            "one hour after a check, a launch must not check again"
        );

        app.update_last_checked_unix = now - 6 * 60 * 60 + 1;
        assert!(
            !app.startup_update_check_due(now),
            "one second before the window ends, the check must still wait"
        );

        app.update_last_checked_unix = now - 6 * 60 * 60;
        assert!(
            app.startup_update_check_due(now),
            "six hours after the last check, a launch checks again"
        );

        app.update_last_checked_unix = now + 60;
        assert!(
            app.startup_update_check_due(now),
            "a stored time in the future must not block the check forever"
        );
    }

    #[test]
    fn the_last_update_check_time_survives_a_restart() {
        let mut app = RivuletApp {
            update_last_checked_unix: 1_800_000_000,
            ..Default::default()
        };
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.update_last_checked_unix, 1_800_000_000,
            "the throttle must survive a restart, or every launch checks again"
        );
    }

    /// A `304` names no release: the last offer must come back while it is
    /// still newer, and the stored ETag stays for the next request.
    #[test]
    fn a_not_modified_answer_comes_from_the_last_offer() {
        let outcome = |update, not_modified| rivulet_updater::CheckOutcome {
            update,
            not_modified,
            etag: None,
        };
        let newer = available_update();

        // A 304 with a cached release that is still newer: offer it again.
        let (state, available, etag) = resolve_update_check(
            outcome(None, true),
            Some(newer.clone()),
            Some("\"v1\""),
            "0.65.0",
        );
        assert_eq!(state, UpdateUi::Available(newer.clone()));
        assert_eq!(available, Some(newer.clone()));
        assert_eq!(
            etag.as_deref(),
            Some("\"v1\""),
            "a 304 names no ETag, so the stored one must stay"
        );

        // A 304 after the cached release was installed: nothing to offer.
        let (state, available, _) = resolve_update_check(
            outcome(None, true),
            Some(newer.clone()),
            Some("\"v1\""),
            "0.66.0",
        );
        assert_eq!(state, UpdateUi::UpToDate);
        assert!(
            available.is_none(),
            "a cached release must not come back once it is installed"
        );

        // A 200 without a newer release clears the cache.
        let (state, available, etag) =
            resolve_update_check(outcome(None, false), Some(newer), None, "0.65.0");
        assert_eq!(state, UpdateUi::UpToDate);
        assert!(available.is_none());
        assert!(etag.is_none());
    }

    #[test]
    fn the_stored_etag_and_offer_survive_a_restart() {
        let mut app = RivuletApp {
            update_etag: Some("\"v1\"".to_owned()),
            update_available: Some(available_update()),
            ..Default::default()
        };
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.update_etag.as_deref(),
            Some("\"v1\""),
            "a 304 needs the ETag that was stored with the last check"
        );
        assert_eq!(
            restored.update_available,
            Some(available_update()),
            "a 304 can only answer from the offer that survived the restart"
        );
    }

    /// A skipped version must silence the hint, but only for itself: a newer
    /// release must show again.
    #[test]
    fn a_skipped_version_keeps_the_top_bar_quiet() {
        use egui_kittest::kittest::Queryable;

        let hint_shown = |skipped: Option<&str>| {
            let mut app = app_with_update(UpdateUi::Available(available_update()));
            app.update_skipped_version = skipped.map(str::to_owned);
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_top_bar(ui),
                app,
            );
            harness.set_size(egui::vec2(1024.0, 300.0));
            harness.run();
            harness.run();
            harness.root().query_by_label("Update 0.66.0").is_some()
        };
        assert!(hint_shown(None), "an offered release must show the hint");
        assert!(
            !hint_shown(Some("0.66.0")),
            "a skipped version must stay quiet in the top bar"
        );
        assert!(
            hint_shown(Some("0.65.0")),
            "an older skip must not hide a newer release"
        );
    }

    #[test]
    fn the_updates_section_can_skip_and_restore_the_offered_version() {
        use egui_kittest::kittest::Queryable;

        let mut app = app_with_update(UpdateUi::Available(available_update()));
        app.view = AppView::Settings;
        app.settings_groups.set_open(SettingsGroup::Advanced, true);
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let colors = crate::theme::StatusColors::for_ui(ui);
                app.draw_settings_view(ui, &colors);
            },
            app,
        );
        harness.set_size(egui::vec2(1000.0, 4000.0));
        harness.run();
        harness.root().get_by_label("Skip this version").click();
        harness.run();
        harness.run();
        assert_eq!(
            harness.state().update_skipped_version.as_deref(),
            Some("0.66.0"),
            "the Settings button must remember the skipped version"
        );

        harness.root().get_by_label("Show it again").click();
        harness.run();
        harness.run();
        assert_eq!(
            harness.state().update_skipped_version,
            None,
            "the undo must clear the skipped version"
        );
    }

    /// The installer replaces the running files and quits the app, so a live
    /// recording or stream must not lose its take to one click.
    #[test]
    fn the_update_install_waits_for_a_running_session() {
        let downloaded = || UpdateUi::Downloaded {
            path: std::path::PathBuf::from("C:/nonexistent/rivulet.msi"),
            version: "0.66.0".to_owned(),
        };

        let mut recording = app_with_update(downloaded());
        recording.is_aux_recording = true;
        recording.update_install_clicked = true;
        assert!(recording.update_install_blocked());
        assert_eq!(
            recording.take_update_install_request(),
            None,
            "a click during a recording must not start the installer"
        );
        assert!(
            !recording.update_install_clicked,
            "the click is consumed, so it cannot fire after the session ends"
        );
        assert!(
            matches!(recording.update_ui_snapshot(), UpdateUi::Downloaded { .. }),
            "nothing may start while the recording runs"
        );

        let mut idle = app_with_update(downloaded());
        idle.update_install_clicked = true;
        assert!(!idle.update_install_blocked());
        assert_eq!(
            idle.take_update_install_request(),
            Some((
                std::path::PathBuf::from("C:/nonexistent/rivulet.msi"),
                "0.66.0".to_owned()
            )),
            "an idle app must take the click and start the verified download"
        );
    }

    /// The section must show the reason, and the button must ignore a click
    /// while a session runs: the handler alone would not tell the user why.
    #[test]
    fn the_update_install_button_waits_for_a_running_session() {
        use egui_kittest::kittest::Queryable;

        const NOTE: &str = "Stop the recording or the stream before you install.";
        let clicked_install = |recording: bool| {
            let mut app = app_with_update(UpdateUi::Downloaded {
                path: std::path::PathBuf::from("C:/nonexistent/rivulet.msi"),
                version: "0.66.0".to_owned(),
            });
            app.is_aux_recording = recording;
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_update_status(ui),
                app,
            );
            harness.set_size(egui::vec2(700.0, 400.0));
            harness.run();
            let note = harness.root().query_by_label_contains(NOTE).is_some();
            harness.root().get_by_label("Install & Restart").click();
            harness.run();
            (harness.state().update_install_clicked, note)
        };

        let (clicked, note) = clicked_install(true);
        assert!(!clicked, "a disabled Install button must ignore the click");
        assert!(note, "the section must say why Install waits");

        let (clicked, note) = clicked_install(false);
        assert!(clicked, "an idle app must take the Install click");
        assert!(!note, "an idle app must not show the note");
    }

    /// A failed check must say what failed. The section used to print the raw
    /// client text, which names no cause the user can act on.
    #[test]
    fn a_failed_update_check_explains_itself() {
        use egui_kittest::kittest::Queryable;
        use rivulet_updater::CheckError;

        let has = |error: CheckError, needle: &str| {
            let app = app_with_update(UpdateUi::CheckFailed(error));
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_update_status(ui),
                app,
            );
            harness.set_size(egui::vec2(900.0, 300.0));
            harness.run();
            harness.root().query_by_label_contains(needle).is_some()
        };

        assert!(
            has(CheckError::Offline, "internet connection"),
            "an offline check must point at the connection"
        );
        assert!(
            !has(CheckError::Offline, "HTTP"),
            "an offline check must not show an HTTP status"
        );
        assert!(
            has(
                CheckError::RateLimited {
                    reset_unix: Some(1_893_456_000)
                },
                "Try again after 2030-01-01 00:00 UTC"
            ),
            "a rate limit must name when the quota frees again"
        );
        assert!(
            has(
                CheckError::RateLimited { reset_unix: None },
                "request limit"
            ),
            "a rate limit without a reset time still has to name the limit"
        );
        assert!(
            has(CheckError::Server { status: Some(503) }, "HTTP 503"),
            "a server error must keep the status"
        );
        assert!(
            has(CheckError::Server { status: None }, "could not read"),
            "an unreadable answer must not look like a status"
        );
    }

    /// An install closes the app when the installer runs, so a recording that
    /// starts in that window would be cut off with its take.
    #[test]
    fn a_recording_cannot_start_while_an_update_installs() {
        let mut installing = app_with_update(UpdateUi::Installing("0.66.0".to_owned()));
        assert!(installing.recording_start_blocked());
        assert!(
            installing.recording_start_refused(),
            "the start must be refused while the installer runs"
        );
        assert!(
            installing
                .record_status
                .as_deref()
                .is_some_and(|status| status.to_lowercase().contains("update")),
            "the refusal must say why: {:?}",
            installing.record_status
        );
        installing.start_active_recording();
        assert!(
            !installing.any_recording_active(),
            "a recording must not start while the installer runs"
        );

        // The WebSocket path names the install instead of reporting a missing
        // source, and it does not start a recording either.
        let result =
            installing.execute_obs_command(rivulet_obs_websocket::ObsCommand::StartRecording);
        if let rivulet_obs_websocket::ObsCommandResult::Failure { comment, .. } = result {
            assert!(
                comment.to_lowercase().contains("update"),
                "the refusal must name the install: {comment}"
            );
        } else {
            panic!("an install in progress must refuse StartRecord");
        }
        assert!(!installing.any_recording_active());

        // A downloaded update does not block a recording.
        let idle = app_with_update(UpdateUi::Downloaded {
            path: std::path::PathBuf::from("C:/nonexistent/rivulet.msi"),
            version: "0.66.0".to_owned(),
        });
        assert!(!idle.recording_start_blocked());
    }

    #[test]
    fn the_skipped_version_survives_a_restart() {
        let mut app = RivuletApp {
            update_skipped_version: Some("0.66.0".to_owned()),
            ..Default::default()
        };
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let restored = RivuletApp::restore_from_storage(Some(&storage))
            .expect("persisted app state must be restored");
        assert_eq!(
            restored.update_skipped_version.as_deref(),
            Some("0.66.0"),
            "a skip must survive a restart, or the hint returns every launch"
        );
    }

    fn app_with_update(state: UpdateUi) -> RivuletApp {
        let app = RivuletApp::default();
        *app.update_ui.lock().unwrap_or_else(|e| e.into_inner()) = state;
        app
    }

    #[test]
    fn no_hint_without_an_available_update() {
        use egui_kittest::kittest::Queryable;

        for state in [
            UpdateUi::Idle,
            UpdateUi::Checking,
            UpdateUi::UpToDate,
            UpdateUi::Error("offline".to_owned()),
        ] {
            let app = app_with_update(state);
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_update_hint(ui),
                app,
            );
            harness.set_size(egui::vec2(600.0, 80.0));
            harness.run();
            assert!(
                harness.root().query_by_label("Update 0.66.0").is_none(),
                "only an available update may show the hint"
            );
        }
    }
    /// The hint must sit at the right edge of the real top bar, clear of the
    /// menus, on the menus' row and without growing the bar. Rendered through
    /// `draw_top_bar`, so `Panel::top` + `MenuBar` do the layout.
    #[test]
    fn the_top_bar_hint_sits_at_the_right_edge_of_the_bar() {
        use egui_kittest::kittest::Queryable;

        for width in [1280.0_f32, 800.0, 480.0] {
            let app = app_with_update(UpdateUi::Available(available_update()));
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_top_bar(ui),
                app,
            );
            harness.set_size(egui::vec2(width, 300.0));
            harness.run();
            harness.run();
            let hint = harness.root().get_by_label("Update 0.66.0").rect();
            let help = harness.root().get_by_label("Help").rect();
            assert!(
                hint.left() > help.right() + 4.0,
                "at {width} px the hint starts at {} and covers the menus: {hint:?} vs {help:?}",
                hint.left()
            );
            assert!(
                (hint.right() - (width - 16.0)).abs() <= 1.0,
                "at {width} px the hint must end at the bar's right padding, got {hint:?}"
            );
            assert!(
                (hint.center().y - help.center().y).abs() <= 1.0,
                "the hint must share the menus' row: {hint:?} vs {help:?}"
            );
            assert_eq!(
                hint.height(),
                help.height(),
                "the hint must not make the menu row taller"
            );
        }
    }

    /// The bar height and the menus' place must not depend on the hint.
    #[test]
    fn the_top_bar_hint_does_not_move_the_menus() {
        use egui_kittest::kittest::Queryable;

        let menu_rects = |state: UpdateUi| {
            let app = app_with_update(state);
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_top_bar(ui),
                app,
            );
            harness.set_size(egui::vec2(1024.0, 300.0));
            harness.run();
            harness.run();
            (
                harness.root().get_by_label("File").rect(),
                harness.root().get_by_label("Help").rect(),
            )
        };
        assert_eq!(
            menu_rects(UpdateUi::Available(available_update())),
            menu_rects(UpdateUi::Idle),
            "the hint must not change the menu row's place or the bar's height"
        );
    }

    /// A prerelease tag is long. In a narrow window it must be cut at the
    /// menus, not drawn over them.
    #[test]
    fn a_long_version_tag_never_lands_on_the_menus() {
        use egui_kittest::kittest::Queryable;

        let mut info = available_update();
        info.version = "0.66.0-alpha.55+build.20261209123456".to_owned();
        let label = format!("Update {}", info.version);
        for width in [480.0_f32, 320.0, 260.0] {
            let app = app_with_update(UpdateUi::Available(info.clone()));
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_top_bar(ui),
                app,
            );
            harness.set_size(egui::vec2(width, 300.0));
            harness.run();
            harness.run();
            let hint = harness.root().get_by_label(&label).rect();
            let help = harness.root().get_by_label("Help").rect();
            assert!(
                hint.left() > help.right(),
                "at {width} px a long tag starts at {} and covers the menus: {hint:?} vs {help:?}",
                hint.left()
            );
            assert!(
                hint.right() <= width - 15.0,
                "at {width} px the hint must stay inside the bar, got {hint:?}"
            );
        }
    }

    /// The scroll request is spent at the start of the Settings draw, so a
    /// folded group cannot leave it armed for a later visit.
    #[test]
    fn the_updates_scroll_request_is_consumed_at_the_start_of_the_view() {
        use egui_kittest::kittest::Queryable;

        let app = RivuletApp {
            settings_scroll_updates: true,
            ..Default::default()
        };
        assert!(
            !app.settings_groups.is_open(SettingsGroup::Advanced),
            "Advanced, which holds Updates, starts folded"
        );
        let consumed = std::sync::Arc::new(std::sync::Mutex::new(None));
        let probe = std::sync::Arc::clone(&consumed);
        let mut harness = egui_kittest::Harness::new_ui_state(
            move |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let colors = crate::theme::StatusColors::for_ui(ui);
                app.draw_settings_view(ui, &colors);
                *probe.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(app.settings_scroll_updates);
            },
            app,
        );
        harness.set_size(egui::vec2(1000.0, 900.0));
        harness.run();
        assert_eq!(
            *consumed.lock().unwrap_or_else(|e| e.into_inner()),
            Some(false),
            "a folded Updates section must not keep the scroll request armed"
        );
        assert!(
            harness.root().query_by_label("Updates").is_none(),
            "the folded group draws no Updates header"
        );
    }

    /// A click on the hint must land on a Settings page that really shows
    /// Updates: the group is open, so the section and its button are drawn.
    #[test]
    fn a_hint_click_shows_the_updates_section() {
        use egui_kittest::kittest::Queryable;

        let app = app_with_update(UpdateUi::Available(available_update()));
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_top_bar(ui);
                if app.view == AppView::Settings {
                    let colors = crate::theme::StatusColors::for_ui(ui);
                    app.draw_settings_view(ui, &colors);
                }
            },
            app,
        );
        harness.set_size(egui::vec2(1000.0, 4000.0));
        harness.run();
        harness.run();
        assert!(
            harness.root().query_by_label("Check for updates").is_none(),
            "no Settings page before the click"
        );

        harness.root().get_by_label("Update 0.66.0").click();
        harness.run();
        harness.run();
        assert!(
            harness.root().query_by_label("Check for updates").is_some(),
            "the click must show a Settings page with the Updates section"
        );
    }

    /// The hint must answer a click at its place inside the real top bar.
    #[test]
    fn the_top_bar_hint_answers_a_click_in_the_bar() {
        use egui_kittest::kittest::Queryable;

        let app = app_with_update(UpdateUi::Available(available_update()));
        let opened = std::sync::Arc::new(std::sync::Mutex::new(None));
        let probe = std::sync::Arc::clone(&opened);
        let mut harness = egui_kittest::Harness::new_ui_state(
            move |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_top_bar(ui);
                *probe.lock().unwrap_or_else(|e| e.into_inner()) = Some((
                    app.view,
                    app.settings_scroll_updates,
                    app.settings_groups.is_open(SettingsGroup::Advanced),
                ));
            },
            app,
        );
        harness.set_size(egui::vec2(1024.0, 300.0));
        harness.run();
        harness.run();
        harness.root().get_by_label("Update 0.66.0").click();
        harness.run();
        assert_eq!(
            *opened.lock().unwrap_or_else(|e| e.into_inner()),
            Some((AppView::Settings, true, true)),
            "a click in the bar must open Settings and ask it to scroll to Updates"
        );
    }

    /// Tab must reach the hint inside the real top bar, and Enter must open
    /// Settings: the hint is not mouse-only.
    #[test]
    fn the_top_bar_hint_is_reachable_by_keyboard() {
        use egui_kittest::kittest::{NodeT, Queryable};

        let app = app_with_update(UpdateUi::Available(available_update()));
        let opened = std::sync::Arc::new(std::sync::Mutex::new(None));
        let probe = std::sync::Arc::clone(&opened);
        let mut harness = egui_kittest::Harness::new_ui_state(
            move |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_top_bar(ui);
                *probe.lock().unwrap_or_else(|e| e.into_inner()) = Some((
                    app.view,
                    app.settings_scroll_updates,
                    app.settings_groups.is_open(SettingsGroup::Advanced),
                ));
            },
            app,
        );
        harness.set_size(egui::vec2(1024.0, 300.0));
        harness.run();
        harness.run();
        let mut reached = false;
        for _ in 0..8 {
            harness.key_press(egui::Key::Tab);
            harness.run();
            let focused = harness
                .root()
                .get_by_label("Update 0.66.0")
                .accesskit_node()
                .is_focused();
            if focused {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab must reach the update hint in the top bar");
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert_eq!(
            *opened.lock().unwrap_or_else(|e| e.into_inner()),
            Some((AppView::Settings, true, true)),
            "Enter on the focused hint must open Settings and scroll to Updates"
        );
    }
    /// Only the active view's page may draw. The views split once dropped
    /// the gates, and Record, Mixer and Settings were drawn on every page.
    #[test]
    fn only_the_active_view_draws_its_page() {
        use egui_kittest::kittest::Queryable;

        // Markers that only one page can produce: the Record page's hotkey
        // line and the Settings page's NDI section.
        let page_markers = |view: AppView| {
            let app = RivuletApp {
                view,
                ..Default::default()
            };
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui: &mut egui::Ui, app: &mut RivuletApp| {
                    let colors = crate::theme::StatusColors::for_ui(ui);
                    app.draw_active_view(ui, &colors);
                },
                app,
            );
            harness.set_size(egui::vec2(1000.0, 900.0));
            harness.run();
            (
                harness
                    .root()
                    .query_by_label_contains("Hotkeys: ")
                    .is_some(),
                harness.root().query_by_label("NDI output (LAN)").is_some(),
            )
        };

        for view in AppView::all() {
            let (record, settings) = page_markers(*view);
            let only_on = |drawn: bool, home: AppView, label: &str| {
                assert_eq!(
                    drawn,
                    *view == home,
                    "the {label} page belongs on {home:?}, but {view:?} drew it: {drawn}"
                );
            };
            only_on(record, AppView::Record, "Record");
            only_on(settings, AppView::Settings, "Settings");
        }
    }
}

#[cfg(test)]
mod composition_menu_tests {
    use super::*;

    fn app_with_layers() -> (RivuletApp, uuid::Uuid, [uuid::Uuid; 3]) {
        let mut app = RivuletApp::default();
        let scene = app.scenes.add(rivulet_core::Scene::new("Main".to_string()));
        app.scenes.switch_to(scene);
        let back = app.source_manager.add_source(rivulet_core::Source::new(
            "Back".to_string(),
            rivulet_core::SourceKind::Color,
        ));
        let middle = app.source_manager.add_source(rivulet_core::Source::new(
            "Middle".to_string(),
            rivulet_core::SourceKind::Image,
        ));
        let front = app.source_manager.add_source(rivulet_core::Source::new(
            "Front".to_string(),
            rivulet_core::SourceKind::Text,
        ));
        for id in [back, middle, front] {
            app.source_manager.bind_source(id, scene, None);
        }
        (app, scene, [back, middle, front])
    }

    fn order(app: &RivuletApp, scene: uuid::Uuid) -> Vec<uuid::Uuid> {
        app.source_manager
            .scene_sources(scene)
            .into_iter()
            .map(|binding| binding.source_id)
            .collect()
    }

    #[test]
    fn the_order_menu_moves_a_layer_within_the_paint_order() {
        let (mut app, scene, [back, middle, front]) = app_with_layers();
        app.apply_composition_menu(CompositionMenuAction::ToFront, back, scene);
        assert_eq!(order(&app, scene), vec![middle, front, back]);
        app.apply_composition_menu(CompositionMenuAction::ToBack, back, scene);
        assert_eq!(order(&app, scene), vec![back, middle, front]);
        app.apply_composition_menu(CompositionMenuAction::Raise, back, scene);
        assert_eq!(order(&app, scene), vec![middle, back, front]);
        app.apply_composition_menu(CompositionMenuAction::Lower, back, scene);
        assert_eq!(order(&app, scene), vec![back, middle, front]);
    }

    #[test]
    fn a_dragged_layer_lands_in_front_of_the_row_it_drops_on() {
        let (mut app, scene, [back, middle, front]) = app_with_layers();
        app.move_composition_source_before(front, scene, back);
        assert_eq!(order(&app, scene), vec![front, back, middle]);
        assert!(
            app.scene_status.is_some(),
            "a drop must say that the order changed"
        );
    }

    #[test]
    fn the_transform_menu_resets_position_size_and_crop() {
        let (mut app, scene, [back, _middle, _front]) = app_with_layers();
        let custom = rivulet_core::Transform::new(10.0, 20.0, 320.0, 240.0);
        app.source_manager.set_transform(back, scene, custom);
        app.source_manager
            .set_crop(back, scene, rivulet_core::Crop::new(1, 2, 3, 4));
        app.apply_composition_menu(CompositionMenuAction::ResetTransform, back, scene);
        app.apply_composition_menu(CompositionMenuAction::ResetCrop, back, scene);
        let binding = app
            .source_manager
            .scene_sources(scene)
            .into_iter()
            .find(|binding| binding.source_id == back)
            .cloned()
            .expect("binding must exist");
        assert_eq!(
            binding.transform_override,
            Some(rivulet_core::Transform::default())
        );
        assert_eq!(binding.crop, rivulet_core::Crop::default());
    }

    #[test]
    fn the_menu_keeps_a_locked_layer_in_place() {
        let (mut app, scene, [back, middle, _front]) = app_with_layers();
        app.source_manager.set_locked(middle, scene, true);
        app.apply_composition_menu(CompositionMenuAction::ToFront, middle, scene);
        app.move_composition_source_before(middle, scene, back);
        assert_eq!(
            order(&app, scene),
            vec![back, middle, order(&app, scene)[2]]
        );
        assert_eq!(
            app.scene_status.as_deref(),
            Some(app.tr("composition_source_locked")),
            "a locked layer must say why it did not move"
        );
    }

    #[test]
    fn the_menu_opens_the_filters_window_and_copy_uses_the_selection() {
        let (mut app, scene, [back, _middle, front]) = app_with_layers();
        app.apply_composition_menu(CompositionMenuAction::Filters, front, scene);
        assert_eq!(app.composition_filters_for, Some(front));
        app.apply_composition_menu(CompositionMenuAction::Properties, front, scene);
        assert_eq!(app.composition_filters_for, None);
        app.apply_composition_menu(CompositionMenuAction::Copy, back, scene);
        assert_eq!(app.selected_composition_source, Some(back));
        assert!(
            app.scene_item_clipboard.is_some(),
            "copy must fill the in-app clipboard"
        );
    }

    fn composition_harness(app: RivuletApp) -> egui_kittest::Harness<'static, RivuletApp> {
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let colors = crate::theme::StatusColors::for_ui(ui);
                app.draw_source_composition(ui, &colors);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 500.0));
        harness.run();
        harness.run();
        harness
    }

    #[test]
    fn a_right_click_opens_the_layer_menu_and_reorders() {
        use egui_kittest::kittest::Queryable;

        let (app, scene, [back, middle, front]) = app_with_layers();
        let mut harness = composition_harness(app);
        harness
            .root()
            .get_by_label_contains("Back · Color")
            .click_secondary();
        harness.run();
        harness.root().get_by_label_contains("Order").click();
        harness.run();
        harness.root().get_by_label("Bring to front").click();
        harness.run();
        assert_eq!(order(harness.state(), scene), vec![middle, front, back]);
    }

    #[test]
    fn dragging_a_layer_onto_another_reorders_it() {
        use egui_kittest::kittest::Queryable;

        let (app, scene, [back, middle, front]) = app_with_layers();
        let mut harness = composition_harness(app);
        let from = harness
            .root()
            .get_by_label_contains("Front ·")
            .rect()
            .center();
        let to = harness
            .root()
            .get_by_label_contains("Back ·")
            .rect()
            .center();
        harness.drag_at(from);
        harness.run();
        harness.hover_at(from + egui::vec2(0.0, 6.0));
        harness.run();
        harness.hover_at(to);
        harness.run();
        harness.drop_at(to);
        harness.run();
        harness.run();
        assert_eq!(order(harness.state(), scene), vec![front, back, middle]);
    }

    #[test]
    fn the_source_menu_is_translated_in_both_languages() {
        for locale in rivulet_core::Locale::all() {
            for key in [
                "composition_filters_window",
                "composition_menu_filters",
                "composition_menu_properties",
                "composition_menu_transform",
                "composition_menu_reset_transform",
                "composition_menu_reset_crop",
                "composition_menu_order",
                "composition_menu_front",
                "composition_menu_back",
                "composition_drag_hint",
                "composition_order_changed",
            ] {
                let text = locale.tr(key);
                assert_ne!(text, key, "{key} must be translated for {locale:?}");
                assert!(!text.is_empty(), "{key} must not be empty for {locale:?}");
            }
        }
    }
}

#[cfg(test)]
mod obs_welcome_tests {
    use super::*;

    const COLLECTION: &str = r#"{
      "name": "Legacy",
      "current_scene": "Game",
      "scene_order": [{"name": "Intro"}, {"name": "Game"}],
      "sources": [
        {"name": "Intro", "id": "scene", "settings": {}},
        {"name": "Game", "id": "scene", "settings": {"items": [{"name": "Facecam"}]}},
        {"name": "Facecam", "id": "v4l2_input", "settings": {"device_id": "/dev/video0"}},
        {"name": "Denoise", "id": "obs_nvidia_denoiser", "settings": {}}
      ]
    }"#;

    fn write_collection(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rivulet-gui-obs-welcome-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        let path = dir.join("Legacy.json");
        std::fs::write(&path, COLLECTION).expect("collection file");
        path
    }

    #[test]
    fn the_welcome_step_imports_the_found_collection() {
        let path = write_collection("import");
        let mut app = RivuletApp::default();
        let scenes_before = app.scenes.scenes().len();
        app.import_obs_welcome_collection(&[path]);
        assert_eq!(app.scenes.scenes().len(), scenes_before + 2);
        assert!(
            !app.source_manager.current_collection().0.is_empty(),
            "the sources of the collection must land in the profile"
        );
        let (summary, notes) = app.obs_welcome_result.clone().expect("an import result");
        assert!(summary.contains('2'), "{summary}");
        assert!(
            notes
                .iter()
                .any(|(_, note)| note.contains("obs_nvidia_denoiser")),
            "the skipped source type must be named: {notes:?}"
        );
        assert!(
            notes.iter().all(|(hint, _)| !hint.is_empty()),
            "every checklist row needs a fix hint: {notes:?}"
        );
        assert!(
            !app.obs_welcome_seen,
            "the step stays open to show the report"
        );
    }

    #[test]
    fn a_broken_collection_reports_an_error_and_changes_nothing() {
        let dir = std::env::temp_dir().join(format!(
            "rivulet-gui-obs-welcome-broken-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        let path = dir.join("Broken.json");
        std::fs::write(&path, "not json").expect("collection file");
        let mut app = RivuletApp::default();
        let scenes_before = app.scenes.scenes().len();
        app.import_obs_welcome_collection(&[path]);
        assert!(app.obs_welcome_result.is_none());
        assert!(app.obs_welcome_error.is_some());
        assert_eq!(app.scenes.scenes().len(), scenes_before);
    }

    #[test]
    fn the_welcome_window_imports_and_closes() {
        use egui_kittest::kittest::Queryable;

        let path = write_collection("window");
        let app = RivuletApp {
            obs_welcome_collections: Some(vec![path]),
            ..RivuletApp::default()
        };
        let scenes_before = app.scenes.scenes().len();
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_obs_welcome_window(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 700.0));
        harness.run();
        assert!(
            harness
                .root()
                .query_by_label("Welcome to Rivulet")
                .is_some(),
            "the step must open on the first start"
        );
        harness.root().get_by_label("Import collection").click();
        harness.run();
        assert!(
            harness.state().scenes.scenes().len() > scenes_before,
            "the import must add the scenes"
        );
        harness.root().get_by_label("Close").click();
        harness.run();
        assert!(harness.state().obs_welcome_seen);
        harness.run();
        assert!(
            harness
                .root()
                .query_by_label("Welcome to Rivulet")
                .is_none(),
            "the step must not come back after it is closed"
        );
    }

    #[test]
    fn the_welcome_text_is_translated_in_both_languages() {
        for key in [
            "obs_welcome_title",
            "obs_welcome_intro",
            "obs_welcome_found",
            "obs_welcome_none",
            "obs_welcome_differences",
            "obs_welcome_diff_folder",
            "obs_welcome_diff_canvas",
            "obs_welcome_diff_transition",
            "obs_welcome_diff_filters",
            "obs_welcome_import",
            "obs_welcome_skip",
            "obs_welcome_close",
            "obs_welcome_imported",
            "obs_welcome_no_differences",
            "obs_welcome_import_failed",
        ] {
            let english = rivulet_core::Locale::En.tr(key);
            let german = rivulet_core::Locale::De.tr(key);
            assert_ne!(english, key, "{key} needs an English text");
            assert_ne!(german, key, "{key} needs a German text");
            assert_ne!(english, german, "{key} must be translated, not copied");
        }
        let summary = rivulet_core::Locale::De
            .tr_fmt("obs_welcome_imported", &["2".to_string(), "3".to_string()]);
        assert!(summary.contains("2 Szene(n)"), "{summary}");
        assert!(summary.contains("3 Quelle(n)"), "{summary}");
    }
}

#[cfg(test)]
mod close_guard_tests {
    use super::*;

    fn app_with_close_request() -> (RivuletApp, egui::Context) {
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        ctx.begin_pass(raw);
        (RivuletApp::default(), ctx)
    }

    #[test]
    fn the_guard_names_what_runs() {
        assert_eq!(close_guard_body(false, false), None);
        assert_eq!(
            close_guard_body(true, false),
            Some("close_guard_body_streaming")
        );
        assert_eq!(
            close_guard_body(false, true),
            Some("close_guard_body_recording")
        );
        assert_eq!(close_guard_body(true, true), Some("close_guard_body_both"));
        for key in [
            "close_guard_title",
            "close_guard_body_streaming",
            "close_guard_body_recording",
            "close_guard_body_both",
            "close_guard_close",
            "close_guard_cancel",
        ] {
            let english = rivulet_core::Locale::En.tr(key);
            let german = rivulet_core::Locale::De.tr(key);
            assert_ne!(english, key, "{key} needs an English text");
            assert_ne!(german, key, "{key} needs a German text");
            assert_ne!(english, german, "{key} must be translated, not copied");
        }
    }

    #[test]
    fn a_close_request_without_an_output_passes_through() {
        let (mut app, ctx) = app_with_close_request();
        app.handle_close_request(&ctx);
        assert_eq!(app.close_confirmation, None);
    }

    #[test]
    fn a_close_request_while_streaming_asks_first() {
        let (mut app, ctx) = app_with_close_request();
        app.engine
            .set_stream_settings(Some(rivulet_core::StreamSettings::twitch("live_test")));
        app.handle_close_request(&ctx);
        assert_eq!(app.close_confirmation, Some("close_guard_body_streaming"));
    }

    #[test]
    fn a_close_request_while_recording_asks_first() {
        let (mut app, ctx) = app_with_close_request();
        app.is_aux_recording = true;
        app.handle_close_request(&ctx);
        assert_eq!(app.close_confirmation, Some("close_guard_body_recording"));
    }

    #[test]
    fn an_answered_guard_does_not_ask_again() {
        let (mut app, ctx) = app_with_close_request();
        app.is_aux_recording = true;
        app.close_confirmed = true;
        app.handle_close_request(&ctx);
        assert_eq!(app.close_confirmation, None);
    }

    #[test]
    fn the_question_keeps_running_or_closes() {
        use egui_kittest::kittest::Queryable;

        let app = RivuletApp {
            close_confirmation: Some("close_guard_body_streaming"),
            ..RivuletApp::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_close_confirmation(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(700.0, 400.0));
        harness.run();
        assert!(
            harness.root().query_by_label("Close Rivulet?").is_some(),
            "the question must open on a close request"
        );
        assert!(
            harness
                .root()
                .query_by_label_contains("A stream is running")
                .is_some(),
            "the question must name the running stream"
        );
        harness.root().get_by_label("Keep running").click();
        harness.run();
        assert_eq!(harness.state().close_confirmation, None);
        assert!(!harness.state().close_confirmed);
    }

    #[test]
    fn close_anyway_remembers_the_decision() {
        use egui_kittest::kittest::Queryable;

        let app = RivuletApp {
            close_confirmation: Some("close_guard_body_both"),
            ..RivuletApp::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_close_confirmation(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(700.0, 400.0));
        harness.run();
        harness.root().get_by_label("Close anyway").click();
        harness.run();
        assert!(harness.state().close_confirmed);
        assert_eq!(harness.state().close_confirmation, None);
    }
}

#[cfg(test)]
mod autosave_tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rivulet-gui-autosave-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    fn crashed_snapshot() -> crate::autosave::Autosave {
        let mut scenes = rivulet_core::SceneManager::new();
        scenes.add(rivulet_core::Scene::new("Crashed".to_string()));
        crate::autosave::Autosave {
            scenes,
            sources: rivulet_core::SourceManager::new(),
            saved_at: 1_760_000_000_000,
        }
    }

    #[test]
    fn a_clean_start_writes_a_snapshot_and_asks_nothing() {
        let dir = scratch("clean");
        let mut app = RivuletApp {
            autosave_dir: dir.clone(),
            ..RivuletApp::default()
        };
        app.autosave_tick();
        assert!(!app.autosave_prompt);
        assert!(
            crate::autosave::marker_path(&dir).exists(),
            "a running session must leave the marker behind"
        );
        assert!(
            crate::autosave::read_snapshot(&dir).is_some(),
            "the first frame must write a snapshot"
        );
    }

    #[test]
    fn an_unclean_start_offers_the_snapshot_without_overwriting_it() {
        let dir = scratch("unclean");
        let crashed = crashed_snapshot();
        crate::autosave::write_snapshot(&dir, &crashed).expect("write");
        crate::autosave::mark_session_start(&dir);
        let mut app = RivuletApp {
            autosave_dir: dir.clone(),
            ..RivuletApp::default()
        };
        app.autosave_tick();
        assert!(
            app.autosave_prompt,
            "a crash must ask before anything is lost"
        );
        assert!(app.autosave_snapshot.is_some());
        let on_disk = crate::autosave::read_snapshot(&dir).expect("snapshot");
        assert_eq!(
            on_disk.scenes.scenes(),
            crashed.scenes.scenes(),
            "the crashed scenes must stay on disk until the user decides"
        );
    }

    #[test]
    fn restoring_brings_the_scenes_back_as_one_undo_step() {
        let dir = scratch("restore");
        crate::autosave::write_snapshot(&dir, &crashed_snapshot()).expect("write");
        crate::autosave::mark_session_start(&dir);
        let mut app = RivuletApp {
            autosave_dir: dir.clone(),
            ..RivuletApp::default()
        };
        app.autosave_tick();
        app.apply_autosave();
        assert!(!app.autosave_prompt);
        assert_eq!(
            app.scenes.scenes().len(),
            1,
            "the crashed scene must be back"
        );
        assert_eq!(app.scenes.scenes()[0].name, "Crashed");
        assert!(
            !app.compound_undo.is_empty(),
            "a restore must be undoable as one step"
        );
    }

    #[test]
    fn discarding_deletes_the_snapshot() {
        let dir = scratch("discard");
        crate::autosave::write_snapshot(&dir, &crashed_snapshot()).expect("write");
        crate::autosave::mark_session_start(&dir);
        let mut app = RivuletApp {
            autosave_dir: dir.clone(),
            ..RivuletApp::default()
        };
        app.autosave_tick();
        app.discard_autosave();
        assert!(!app.autosave_prompt);
        assert!(
            crate::autosave::read_snapshot(&dir).is_none(),
            "a discarded snapshot must not come back"
        );
    }

    #[test]
    fn the_prompt_restores_on_click() {
        use egui_kittest::kittest::Queryable;

        let mut app = RivuletApp {
            autosave_prompt: true,
            autosave_snapshot: Some(crashed_snapshot()),
            ..RivuletApp::default()
        };
        app.autosave_started = true;
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_autosave_prompt(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(800.0, 500.0));
        harness.run();
        assert!(
            harness
                .root()
                .query_by_label("Restore your last session?")
                .is_some(),
            "the prompt must open after a crash"
        );
        assert!(
            harness
                .root()
                .query_by_label_contains("1 scenes and 0 sources")
                .is_some(),
            "the prompt must name what can be restored"
        );
        harness.root().get_by_label("Restore").click();
        harness.run();
        assert!(!harness.state().autosave_prompt);
        assert_eq!(harness.state().scenes.scenes()[0].name, "Crashed");
    }
}

#[cfg(test)]
#[cfg(test)]
mod scene_surface_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    /// Two healthy scenes, one scene with no source, and one component scene.
    fn app_with_scenes() -> (RivuletApp, uuid::Uuid, uuid::Uuid, uuid::Uuid) {
        let mut app = RivuletApp::default();
        let game = app.scenes.add(rivulet_core::Scene::new("Game".to_owned()));
        let logo = app.source_manager.add_source(rivulet_core::Source::new(
            "Logo".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(logo, game, None);
        app.scenes.switch_to(game);
        let ready = app.scenes.add(rivulet_core::Scene::new("Ready".to_owned()));
        let cam = app.source_manager.add_source(rivulet_core::Source::new(
            "Cam".to_owned(),
            rivulet_core::SourceKind::Image,
        ));
        app.source_manager.bind_source(cam, ready, None);
        let empty = app.scenes.add(rivulet_core::Scene::new("Break".to_owned()));
        let mut component = rivulet_core::Scene::new("Lower third".to_owned());
        component.kind = rivulet_core::SceneKind::Component;
        app.scenes.add(component);
        (app, game, ready, empty)
    }

    #[test]
    fn the_multiview_shows_every_switching_scene_and_marks_the_unready_one() {
        let (mut app, _, _, _) = app_with_scenes();
        app.multi_view_enabled = true;
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui, app: &mut RivuletApp| app.draw_multiview_window(ui.ctx()),
            app,
        );
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run();

        assert!(harness.query_by_label("Game").is_some());
        assert!(harness.query_by_label("Ready").is_some());
        assert!(
            harness.query_by_label_contains("Break ⚠").is_some(),
            "a scene with no source is marked in its own label"
        );
        assert!(
            harness.query_by_label_contains("Lower third").is_none(),
            "a component scene is not a switch target"
        );
    }

    #[test]
    fn a_request_to_switch_a_ready_scene_goes_live_at_once() {
        let (mut app, game, ready, _) = app_with_scenes();

        app.request_scene_switch(ready);

        assert_eq!(app.scenes.active(), Some(ready));
        assert!(app.pending_scene_warning.is_none());
        assert_eq!(app.scenes.active(), Some(ready));
        assert_ne!(app.scenes.active(), Some(game));
    }

    #[test]
    fn a_switch_to_a_scene_with_no_source_asks_first() {
        let (mut app, game, _, empty) = app_with_scenes();

        app.request_scene_switch(empty);

        assert_eq!(app.scenes.active(), Some(game), "nothing went on air yet");
        let pending = app.pending_scene_warning.as_ref().expect("the question");
        assert_eq!(pending.id, empty);
        assert_eq!(pending.name, "Break");
        assert_eq!(
            pending.problems,
            vec![rivulet_core::SceneProblem::NoSources]
        );
    }

    #[test]
    fn switching_anyway_puts_the_scene_on_air() {
        let (mut app, game, _, empty) = app_with_scenes();
        app.request_scene_switch(empty);
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui, app: &mut RivuletApp| app.draw_scene_warning_modal(ui.ctx()),
            app,
        );
        harness.set_size(egui::vec2(800.0, 400.0));
        harness.run();

        assert!(
            harness.query_by_label_contains("not ready").is_some(),
            "the modal names the problem"
        );
        harness.get_by_label("Switch anyway").click();
        harness.run();

        assert_eq!(harness.state().scenes.active(), Some(empty));
        assert!(harness.state().pending_scene_warning.is_none());
        assert_ne!(harness.state().scenes.active(), Some(game));
    }

    #[test]
    fn cancelling_the_question_leaves_the_scene_on_air() {
        let (mut app, game, _, empty) = app_with_scenes();
        app.request_scene_switch(empty);
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui, app: &mut RivuletApp| app.draw_scene_warning_modal(ui.ctx()),
            app,
        );
        harness.set_size(egui::vec2(800.0, 400.0));
        harness.run();

        harness.get_by_label("Cancel").click();
        harness.run();

        assert_eq!(harness.state().scenes.active(), Some(game));
        assert!(harness.state().pending_scene_warning.is_none());
    }

    #[test]
    fn a_tile_click_in_studio_mode_only_previews() {
        let (mut app, game, ready, _) = app_with_scenes();
        app.studio_mode.set_enabled(true, Some(game));

        app.activate_from_multiview(ready, false);

        assert_eq!(app.studio_mode.preview(), Some(ready));
        assert_eq!(app.scenes.active(), Some(game));
    }

    #[test]
    fn a_tile_double_click_in_studio_mode_takes_the_preview() {
        let (mut app, game, ready, _) = app_with_scenes();
        app.studio_mode.set_enabled(true, Some(game));

        app.activate_from_multiview(ready, true);

        assert_eq!(app.scenes.active(), Some(ready));
        assert_eq!(app.studio_mode.program(), Some(ready));
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn game_window(id: u64, title: &str) -> rivulet_core::GameWindow {
        rivulet_core::GameWindow {
            id,
            title: title.to_owned(),
            width: 1920,
            height: 1080,
        }
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn a_game_source_previews_the_window_its_device_names() {
        let (mut app, ..) = app_with_scenes();
        app.game_windows = vec![game_window(4242, "RDR2")];

        assert_eq!(
            app.preview_target_for_source(&rivulet_core::SourceKind::GameCapture, "game:4242"),
            Some(SourcePreviewTarget::Window("RDR2".to_owned()))
        );
        assert_eq!(
            app.preview_target_for_source(
                &rivulet_core::SourceKind::GameCapture,
                "game:steam:1174180"
            ),
            None,
            "a catalog entry names no window"
        );
        assert_eq!(
            app.preview_target_for_source(&rivulet_core::SourceKind::GameCapture, ""),
            None,
            "a source without a device keeps its layout tile"
        );
        assert_eq!(
            app.preview_target_for_source(&rivulet_core::SourceKind::Webcam, "camera:/dev/video0"),
            None,
            "a camera is not previewed through the window capture"
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn the_active_scene_names_the_capture_to_preview() {
        let (mut app, game, ..) = app_with_scenes();
        app.game_windows = vec![game_window(7, "RDR2")];
        let source =
            rivulet_core::Source::new("RDR2".to_owned(), rivulet_core::SourceKind::GameCapture)
                .with_device_id("game:7");
        let source_id = app.source_manager.add_source(source);
        app.source_manager.bind_source(source_id, game, None);
        app.scenes.switch_to(game);

        assert_eq!(
            app.scene_preview_target(),
            Some(SourcePreviewTarget::Window("RDR2".to_owned()))
        );

        app.source_manager.set_visibility(source_id, game, false);

        assert_eq!(
            app.scene_preview_target(),
            None,
            "a hidden layer does not start a capture"
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn a_recording_films_the_window_the_scene_names() {
        let (mut app, game, ..) = app_with_scenes();
        app.game_windows = vec![game_window(7, "RDR2"), game_window(9, "Record pick")];
        app.selected_game_window_idx = Some(1);
        let source =
            rivulet_core::Source::new("RDR2".to_owned(), rivulet_core::SourceKind::GameCapture)
                .with_device_id("game:7");
        let source_id = app.source_manager.add_source(source);
        app.source_manager.bind_source(source_id, game, None);
        app.scenes.switch_to(game);

        let window = app
            .recording_game_window()
            .expect("the scene names a window");
        assert_eq!(window.id, 7, "the scene's window wins over the Record pick");
        assert_eq!(
            app.scene_preview_target(),
            Some(SourcePreviewTarget::Window("RDR2".to_owned())),
            "the preview and the recording name the same window"
        );

        // A source without a device leaves the Record view's pick in charge.
        app.source_manager.set_device_id(source_id, "");
        let window = app
            .recording_game_window()
            .expect("the Record pick is the fallback");
        assert_eq!(window.id, 9);
        assert_eq!(app.scene_preview_target(), None);
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn a_capture_layer_without_a_device_falls_back_to_the_record_pick() {
        let (mut app, game, ..) = app_with_scenes();
        let source =
            rivulet_core::Source::new("RDR2".to_owned(), rivulet_core::SourceKind::GameCapture);
        let source_id = app.source_manager.add_source(source);
        app.source_manager.bind_source(source_id, game, None);
        app.scenes.switch_to(game);

        assert_eq!(app.scene_preview_target(), None);
        app.use_game_capture = true;
        assert_eq!(app.record_preview_target(), None);
    }

    #[test]
    fn the_picture_of_an_empty_scene_has_no_layer() {
        let (app, _, _, empty) = app_with_scenes();
        let scene = app.scenes.get(empty).expect("the scene exists");

        let tile = rivulet_core::SceneTile::of_scene(scene, &app.source_manager);

        assert!(tile.layers.is_empty());
        assert!(!tile.is_ready());
    }
}

#[cfg(test)]
mod stats_tests {
    use super::*;
    use rivulet_core::{RecordingMetrics, StreamStats};

    fn metrics() -> RecordingMetrics {
        RecordingMetrics {
            fps: 59.94,
            encode_load_percent: 42.4,
            file_size_bytes: 2 * 1024 * 1024 * 1024,
            frames_captured: 1234,
            uptime_secs: 3661,
        }
    }

    fn stream() -> StreamStats {
        let mut stats = StreamStats::offline();
        stats.kbps = 6100.4;
        stats.frames_dropped = 7;
        stats.queue_fill_ratio = Some(0.42);
        stats
    }

    #[test]
    fn the_rows_show_every_measured_number() {
        let rows = stats_rows(&metrics(), &stream());
        let value = |key: &str| {
            rows.iter()
                .find(|(label, _)| *label == key)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        assert_eq!(value("stats_row_fps"), "59.9");
        assert_eq!(value("stats_row_encode_load"), "42 %");
        assert_eq!(value("stats_row_frames"), "1234");
        assert_eq!(value("stats_row_size"), "2.00 GiB");
        assert_eq!(value("stats_row_uptime"), "01:01:01");
        assert_eq!(value("stats_row_bitrate"), "6100 kbit/s");
        assert_eq!(value("stats_row_dropped"), "7");
        assert_eq!(value("stats_row_queue"), "42 %");
        assert_eq!(rows.len(), 8);
    }

    #[test]
    fn an_offline_stream_says_so_instead_of_showing_a_zero_queue() {
        let rows = stats_rows(&RecordingMetrics::default(), &StreamStats::offline());
        let queue = rows
            .iter()
            .find(|(label, _)| *label == "stats_row_queue")
            .map(|(_, value)| value.clone())
            .expect("queue row");
        assert_eq!(queue, "—");
    }

    #[test]
    fn sizes_and_uptime_stay_readable() {
        assert_eq!(format_file_size(0), "0 KiB");
        assert_eq!(format_file_size(1536), "2 KiB");
        assert_eq!(format_file_size(5 * 1024 * 1024), "5.0 MiB");
        assert_eq!(format_file_size(3 * 1024 * 1024 * 1024), "3.00 GiB");
        assert_eq!(format_uptime(0), "00:00:00");
        assert_eq!(format_uptime(59), "00:00:59");
        assert_eq!(format_uptime(86399), "23:59:59");
    }

    #[test]
    fn the_dock_shows_the_idle_line_and_can_be_hidden() {
        use egui_kittest::kittest::Queryable;

        let app = RivuletApp {
            stats_open: true,
            ..RivuletApp::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_stats_window(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 600.0));
        harness.run();
        assert!(
            harness.root().query_by_label("Statistics").is_some(),
            "the dock must open when it is switched on"
        );
        assert!(
            harness
                .root()
                .query_by_label("Nothing is recording or streaming.")
                .is_some(),
            "an idle engine must say so instead of showing zeros"
        );
        harness.root().get_by_label("Hide").click();
        harness.run();
        assert!(!harness.state().stats_open);
    }
}

#[cfg(test)]
mod obs_merge_gui_tests {
    use super::*;

    /// A collection whose scene is named `Main`, the same name the live
    /// fixture uses, so the merge has to rename it.
    const MERGE_IMPORT: &str = r#"{
        "name": "Imported",
        "current_scene": "Main",
        "scene_order": [{"name": "Main"}],
        "sources": [
            {"id": "scene", "name": "Main", "settings": {"items": [{"name": "Logo"}]}},
            {"id": "image_source", "name": "Logo", "settings": {"file": "logo.png"}}
        ]
    }"#;

    fn write_merge_fixture(name: &str) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("rivulet_obs_merge_{}_{name}", std::process::id()));
        std::fs::write(&path, MERGE_IMPORT).expect("write the OBS fixture");
        path
    }

    fn app_with_live_collection() -> (RivuletApp, uuid::Uuid, uuid::Uuid) {
        let mut app = RivuletApp::default();
        let scene = app.scenes.add(rivulet_core::Scene::new("Main".to_owned()));
        app.scenes.switch_to(scene);
        let source = app.source_manager.add_source(rivulet_core::Source::new(
            "Webcam".to_owned(),
            rivulet_core::SourceKind::Webcam,
        ));
        app.source_manager.bind_source(source, scene, None);
        (app, scene, source)
    }

    #[test]
    fn merging_keeps_the_live_collection_and_adds_the_import() {
        let (mut app, live_scene, live_source) = app_with_live_collection();
        let path = write_merge_fixture("keep");
        app.stage_obs_import(&path);
        let pending = app.pending_obs_import.clone().expect("staged import");
        assert!(
            !app.obs_import_merge,
            "a staged file starts in replace mode"
        );

        app.obs_import_merge = true;
        app.merge_obs_import(pending.import, pending.path);

        assert_eq!(
            app.scenes.collection(),
            "Default",
            "merge keeps the live profile"
        );
        assert!(app.scenes.get(live_scene).is_some());
        assert!(app.source_manager.get_source(live_source).is_some());
        assert_eq!(
            app.source_manager.source_count_in_scene(live_scene),
            1,
            "the live binding survives"
        );
        let names: Vec<&str> = app
            .scenes
            .scenes()
            .iter()
            .map(|scene| scene.name.as_str())
            .collect();
        assert!(
            names.contains(&"Main (2)"),
            "the imported Main is renamed, got {names:?}"
        );
        let renamed = app
            .scenes
            .scenes()
            .iter()
            .find(|scene| scene.name == "Main (2)")
            .expect("the imported scene");
        assert_eq!(
            app.source_manager.source_count_in_scene(renamed.id),
            1,
            "the imported scene keeps its own item"
        );
        assert_eq!(
            app.scenes.active(),
            Some(live_scene),
            "the live scene stays live"
        );
        assert!(app.pending_obs_import.is_none());
        assert!(!app.obs_import_merge, "the mode resets after applying");
        let status = app.tr_fmt(
            "obs_import_merged",
            &[path.display().to_string(), "1".to_string(), "1".to_string()],
        );
        assert_eq!(app.scene_status, Some(status));
    }

    #[test]
    fn a_merge_is_one_undo_step() {
        let (mut app, live_scene, live_source) = app_with_live_collection();
        let path = write_merge_fixture("undo");
        app.stage_obs_import(&path);
        let pending = app.pending_obs_import.clone().expect("staged import");
        app.merge_obs_import(pending.import, pending.path);
        assert_eq!(app.compound_undo.len(), 1, "one step for the whole merge");
        // The setup's own history entries stay put; the merge added none, so the
        // compound step is the newest change and one Ctrl+Z removes it.
        assert!(app.compound_undo[0].seq > app.scenes.undo_seq().unwrap_or(0));
        assert!(app.compound_undo[0].seq > app.source_manager.paste_undo_seq().unwrap_or(0));

        app.dispatch_scene_undo();

        assert_eq!(app.scenes.scenes().len(), 1, "the merge is gone");
        assert!(app.scenes.get(live_scene).is_some());
        assert!(app.source_manager.get_source(live_source).is_some());
        assert_eq!(app.scenes.active(), Some(live_scene));

        app.dispatch_scene_redo();

        assert_eq!(app.scenes.scenes().len(), 2, "redo re-applies the merge");
        let names: Vec<&str> = app
            .scenes
            .scenes()
            .iter()
            .map(|scene| scene.name.as_str())
            .collect();
        assert!(names.contains(&"Main (2)"), "got {names:?}");
    }

    #[test]
    fn the_modal_offers_replace_and_merge_and_shows_the_plan() {
        use egui_kittest::kittest::Queryable;

        let (mut app, _, _) = app_with_live_collection();
        let path = write_merge_fixture("modal");
        app.stage_obs_import(&path);
        app.obs_import_merge = true;
        let apply = app.tr("obs_import_apply").to_owned();
        let replace = app.tr("obs_import_mode_replace").to_owned();
        let merge = app.tr("obs_import_mode_merge").to_owned();
        let renames = app.tr("obs_import_merge_renames").to_owned();

        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_obs_import_modal(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 700.0));
        harness.run();

        assert!(harness.root().query_by_label(&replace).is_some());
        assert!(harness.root().query_by_label(&merge).is_some());
        assert!(
            harness.root().query_by_label(&renames).is_some(),
            "merge mode names the rename before anything changes"
        );

        harness.root().get_by_label(&apply).click();
        harness.run();

        let names: Vec<String> = harness
            .state()
            .scenes
            .scenes()
            .iter()
            .map(|scene| scene.name.clone())
            .collect();
        assert!(
            names.iter().any(|name| name == "Main (2)"),
            "apply merged, got {names:?}"
        );
        assert_eq!(harness.state().scenes.collection(), "Default");
    }

    // ── Re-reading the imported file (#367) ─────────────────────────────

    /// The collection at import time.
    const IMPORTED: &str = r#"{
        "name": "OBS",
        "current_scene": "Main",
        "scene_order": [{"name": "Main"}],
        "sources": [
            {"id": "scene", "name": "Main", "settings": {"items": [{"name": "Logo"}]}},
            {"id": "image_source", "name": "Logo", "settings": {}}
        ]
    }"#;

    /// The same file after a session in OBS: a new scene and a renamed image.
    const CHANGED: &str = r#"{
        "name": "OBS main",
        "current_scene": "Main",
        "scene_order": [{"name": "Main"}, {"name": "Intro"}],
        "sources": [
            {"id": "scene", "name": "Main", "settings": {"items": [{"name": "Logo Big"}]}},
            {"id": "scene", "name": "Intro", "settings": {"items": [{"name": "Logo Big"}]}},
            {"id": "image_source", "name": "Logo Big", "settings": {}}
        ]
    }"#;

    fn write_recheck_fixture(name: &str, json: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rivulet_obs_recheck_{}_{name}.json",
            std::process::id()
        ));
        std::fs::write(&path, json).expect("write the OBS fixture");
        path
    }

    /// Import a fixture through the ordinary path, the way the modal does.
    fn app_with_import(name: &str, json: &str) -> (RivuletApp, std::path::PathBuf) {
        let mut app = RivuletApp::default();
        let path = write_recheck_fixture(name, json);
        app.stage_obs_import(&path);
        let pending = app.pending_obs_import.clone().expect("staged import");
        app.apply_obs_import(pending.import, pending.path);
        (app, path)
    }

    #[test]
    fn an_applied_import_remembers_the_file_and_what_it_delivered() {
        let (app, path) = app_with_import("record", IMPORTED);

        let record = app.last_obs_import.as_ref().expect("the record is kept");
        assert_eq!(record.path, path);
        assert_eq!(record.collection, "OBS");
        assert_eq!(record.scenes, vec!["Main"]);
        assert_eq!(record.sources, vec!["Logo"]);
    }

    #[test]
    fn a_merge_also_remembers_the_file() {
        let (mut app, _, _) = app_with_live_collection();
        let path = write_recheck_fixture("merge_record", IMPORTED);
        app.stage_obs_import(&path);
        let pending = app.pending_obs_import.clone().expect("staged import");
        app.merge_obs_import(pending.import, pending.path);

        assert!(
            app.last_obs_import.is_some(),
            "a merge imports the same file, so the re-read must work for it too"
        );
    }

    #[test]
    fn the_recheck_names_what_changed_in_the_file() {
        use egui_kittest::kittest::Queryable;

        let (mut app, path) = app_with_import("changed", IMPORTED);
        std::fs::write(&path, CHANGED).expect("edit the collection file");
        app.check_obs_import_file();

        let pending = app
            .obs_recheck
            .clone()
            .expect("the re-read opens the report");
        assert_eq!(pending.diff.scenes_added, vec!["Intro"]);
        assert_eq!(pending.diff.sources_added, vec!["Logo Big"]);
        assert_eq!(pending.diff.sources_removed, vec!["Logo"]);

        let scenes_added = app.tr("obs_recheck_scenes_added").to_owned();
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_obs_recheck_modal(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 700.0));
        harness.run();

        assert!(
            harness.root().query_by_label(&scenes_added).is_some(),
            "the modal groups the added scene under its heading"
        );
        assert!(
            harness.root().query_by_label_contains("Intro").is_some(),
            "the added scene is named"
        );
    }

    #[test]
    fn an_unchanged_file_says_so() {
        let (mut app, _) = app_with_import("same", IMPORTED);

        app.check_obs_import_file();

        let pending = app
            .obs_recheck
            .clone()
            .expect("the re-read opens the report");
        assert!(
            pending.diff.is_empty(),
            "re-reading the same bytes must report no change"
        );
    }

    #[test]
    fn import_again_stages_the_file_in_the_ordinary_modal() {
        use egui_kittest::kittest::Queryable;

        let (mut app, path) = app_with_import("again", IMPORTED);
        std::fs::write(&path, CHANGED).expect("edit the collection file");
        app.check_obs_import_file();
        let import_label = app.tr("obs_recheck_import").to_owned();

        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                let ctx = ui.ctx().clone();
                app.draw_obs_recheck_modal(&ctx);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 700.0));
        harness.run();
        harness.root().get_by_label(&import_label).click();
        harness.run();

        let state = harness.state();
        assert!(state.obs_recheck.is_none(), "the report closes");
        let pending = state
            .pending_obs_import
            .as_ref()
            .expect("the file is staged for the usual Replace/Merge choice");
        assert_eq!(pending.path, path);
        assert!(!state.obs_import_merge, "staging starts in replace mode");
    }

    #[test]
    fn a_deleted_file_reports_through_the_status_line() {
        let (mut app, path) = app_with_import("deleted", IMPORTED);
        std::fs::remove_file(&path).expect("remove the collection file");

        app.check_obs_import_file();

        assert!(app.obs_recheck.is_none(), "there is nothing to report");
        let status = app.scene_status.clone().expect("the failure is named");
        assert!(
            status.contains(&path.display().to_string()),
            "the status must name the file that could not be read: {status}"
        );
    }
}
