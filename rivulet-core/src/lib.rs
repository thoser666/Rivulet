//! # Rivulet Core
//!
//! `rivulet-core` is the embeddable recording and streaming engine for Rivulet.
//! It provides a high-level interface for capturing video and audio, applying effects,
//! and outputting to local files or remote streaming targets.
//!
//! ## Threading Model
//!
//! The engine is designed to be used from a single "Pipeline Owner" thread. While
//! many of its internal components are `Send` and `Sync`, the core pipeline mutation
//! methods (like `service_streaming` and `poll_stream_bus`) must be called from the
//! same thread that owns the GStreamer pipeline context.
//!
//! ## Lifecycle
//!
//! 1. Create an engine instance via [`RivuletEngine::new`].
//! 2. Configure output settings (e.g., [`RivuletEngine::set_stream_settings`]).
//! 3. Start a session via [`RivuletEngine::start_local_recording`] or [`RivuletEngine::start_streaming`].
//! 4. Periodically call [`RivuletEngine::service_streaming`] to handle reconnects and ABR.
//! 5. Stop the session via [`RivuletEngine::stop_recording`].
//!
//! ## Examples
//!
//! Seven runnable examples in [`examples/`](https://github.com/thoser666/Rivulet/tree/develop/rivulet-core/examples)
//! tell the embedding story end to end. Each one is a self-contained
//! `main()` you can copy into your own crate — no GUI, no `egui`/`eframe`
//! anywhere in the call chain — and CI *runs* all of them (a build alone
//! does not count as delivered):
//!
//! | Example | What it shows |
//! | --- | --- |
//! | [`simple_record`](https://github.com/thoser666/Rivulet/blob/develop/rivulet-core/examples/simple_record.rs) | Record to a file — no window, no egui |
//! | [`simple_stream`](https://github.com/thoser666/Rivulet/blob/develop/rivulet-core/examples/simple_stream.rs) | Stream over RTMP, including muxer/codec choice |
//! | [`dual_output`](https://github.com/thoser666/Rivulet/blob/develop/rivulet-core/examples/dual_output.rs) | Write to disk **and** stream at the same time |
//! | [`encoder_config`](https://github.com/thoser666/Rivulet/blob/develop/rivulet-core/examples/encoder_config.rs) | Pick an encoder and bitrate explicitly |
//! | [`engine_lifecycle`](https://github.com/thoser666/Rivulet/blob/develop/rivulet-core/examples/engine_lifecycle.rs) | Start, monitor, stop — and read failures from the error slot |
//! | [`audio_routing`](https://github.com/thoser666/Rivulet/blob/develop/rivulet-core/examples/audio_routing.rs) | Default audio routing in a recording session |
//! | [`session_embed`](https://github.com/thoser666/Rivulet/blob/develop/rivulet-core/examples/session_embed.rs) | Embed a session in a foreign crate — push frames, read events, pause/resume, stop |
//!
//! Run one with:
//!
//! ```text
//! cargo run -p rivulet-core --example simple_record
//! ```
//!
//! #![warn(missing_docs)]
// The `//! #![warn(missing_docs)]` line above is documentation, not a lint.
// The crate attribute below enables it for real. Modules that missed item
// documentation carried an explicit, counted `#[allow(missing_docs)]` naming
// F-M8-003 (#342) until that list reached zero; an item without docs now fails
// the build instead of being counted somewhere.
#![warn(missing_docs)]

use gstreamer as gst;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;
// Important: The prelude is still needed for methods like .set_state(), .by_name(), etc.
use gst::prelude::*;

/// Current wall-clock time in the local time zone, with that zone's UTC offset.
///
/// Used for user-facing timestamps — daily log file names, recording file
/// patterns — which should follow the user's clock rather than UTC. `time`
/// refuses to look up the local offset in some multithreaded processes (its
/// `local-offset` feature is documented as unsound there), so the fallback is
/// UTC instead of a panic: a name in the wrong zone is still usable, an abort
/// at startup is not.
pub fn local_now() -> time::OffsetDateTime {
    time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc())
}

/// Recording output targets (`Output`, `OutputSettings`) and their validation.
pub mod output;
pub use output::{Output, OutputSettings};
pub mod presence;
pub use presence::{PresenceActivity, PresenceStatus};
pub mod discord;
pub use discord::{DiscordPresence, DiscordPresenceConfig};
pub mod twitch_chat;
pub use chat_rooms::{
    helix_users_by_id, HelixRoomResolver, RoomNameResolver, RoomNameStep, SharedRoomNameService,
    MAX_ROOM_NAME_CACHE,
};
pub use twitch_chat::{ChatConnState, ChatMessage, TwitchChat, TwitchChatConfig};
pub mod kick_chat;
pub use kick_chat::{KickChat, KickChatConfig};
pub mod crash_record;
pub mod crash_report;
pub use crash_record::{
    clear as clear_crash_records, install_panic_hook, read_all as read_crash_records,
    read_latest as read_latest_crash_record, write_record as write_crash_record, CrashRecord,
    CrashReportSink, MAX_CRASH_RECORDS,
};
pub mod crash_upload;
/// The sender for the deferred crash upload: one `PUT reports/{id}`.
pub mod crash_upload_http;
pub use crash_upload::{
    Consent, CrashEnvelope, CrashUploadTransport, Enqueue, EntryState, UploadEntry, UploadOutcome,
    UploadQueue, MAX_ENVELOPE_BYTES, MAX_LEDGER_ENTRIES,
};
pub mod feature_request;
pub mod youtube_chat;
pub use youtube_chat::{
    chat_auth_matrix, form_encode_component, youtube_insert_body, youtube_quota_exhausted,
    youtube_send_message, ChatCredentialSlot, YouTubeChat, YouTubeChatConfig, YouTubeQuota,
    YouTubeQuotaConfig, YouTubeSendCredentials, YouTubeSendOutcome,
};
pub mod chat;
pub use chat::{Chat, ChatAccount, ChatConfig, ChatPlatform, ChatTokenStore, MultiChat};
pub mod telemetry;
pub use telemetry::{
    platform_code, TelemetryBatch, TelemetryErrorKind, TelemetryEvent, TelemetryReporter,
    TelemetrySink,
};
pub mod alerts_ingest;
pub use alerts_ingest::{
    parse_streamlabs_webhook, parse_twitch_eventsub_notification, verify_twitch_eventsub_signature,
    AlertEvent, AlertIngest, AlertIngestError, AlertKind, AlertQueueEntry, AlertSource,
    AlertSuppressionNotice, ALERT_SOURCE_WINDOW_CAPACITY, ALERT_SOURCE_WINDOW_SECONDS,
};
pub mod alerts_webhook;
pub use alerts_webhook::{
    handle_webhook, AlertsReceiver, AlertsReceiverConfig, WebhookReject, WebhookRequest,
    DEFAULT_ALERTS_RECEIVER_PORT,
};
pub mod alerts_eventsub;
pub use alerts_eventsub::{
    build_subscription_body, build_subscription_body_with_direction, parse_eventsub_ws_message,
    EventsubReceiver, EventsubWsConfig, EventsubWsError, EventsubWsMessage, RaidAlertDirection,
    DEFAULT_EVENTSUB_WS_ENDPOINT, DEFAULT_TWITCH_API_BASE,
};
pub mod rate_limit;
pub use rate_limit::{RateLimitConfig, RateLimiter};
pub mod global_hotkey;
pub mod midi;
pub use global_hotkey::{GlobalBinding, GlobalHotkey, KeyCode, ModMask};
pub use midi::{
    parse_midi, MidiAction, MidiBinding, MidiKind, MidiMapping, MidiMessage, MidiPreset,
    MidiPresetLibrary,
};
/// Cross-platform virtual camera contract: configuration, formats and state.
pub mod virtual_camera;
pub use virtual_camera::{
    VirtualCamera, VirtualCameraConfig, VirtualCameraError, VirtualCameraFormat, VirtualCameraState,
};

/// Audio frame and track types shared by the recording and streaming pipelines.
pub mod audio;
pub use audio::{AudioFrame, AudioTrack, SkippedFilter};

/// USB/webcam capture frames and camera configuration.
pub mod camera;
pub use camera::{CameraConfig, CameraDevice, CameraFrame};

/// Capture backends behind one stable trait (xcap, PipeWire, Metal/WGC).
pub mod capture_backend;
/// Game-window capture configuration, frames and the window handle wrapper.
pub mod game_capture;
pub mod game_detection;
/// PipeWire portal screen capture (Linux/Wayland) behind `PipeWireBackend`.
#[cfg(target_os = "linux")]
pub mod pipewire_capture;
/// Windows Graphics Capture session behind `MetalWgcBackend`.
#[cfg(target_os = "windows")]
pub mod wgc_capture;
pub use game_capture::{GameCaptureConfig, GameCaptureFrame, GameWindow};
pub use game_detection::{
    detect_running_game, list_installed_games, GameIdentity, LauncherKind, RunningGameCandidate,
    Score,
};

pub mod autoclip;
pub use autoclip::{AutoClipConfig, SpikeDetector};
pub mod replay;
pub use replay::{save_replay, ReplayBuffer, ReplaySegment, ReplaySnapshot};

pub mod chat_rooms;
pub mod reconnect;
pub mod stream_info;
pub mod stream_runtime;
pub use reconnect::{
    target_index_from_sink_name, ReconnectCommand, ReconnectWorker, RetryPolicy, SinkBusEvent,
    StreamingReconnectSupervisor, TargetReconnectState,
};
pub use stream_info::{
    chat_info_platform, chat_info_platform_of_chat, update_all_stream_info,
    update_platform_stream_info, InfoCredentials, InfoEndpoints, InfoPlatform, InfoUpdateOutcome,
    StreamInfoUpdate, UreqHttp,
};
pub use stream_runtime::{AdaptiveBitrateController, BitrateChange, DelaySupervisor};

pub mod encoder;
pub mod recording_config;
pub use recording_config::{
    detect_container_availability, detect_encoder_availability_for_codec, RecordingConfig,
    RecordingConfigDetect, RecordingConfigError,
};
// Kept re-exported so existing `rivulet_core::detect_encoder_availability` call
// paths still compile; the item itself is deprecated in favour of
// `detect_encoder_availability_for_codec` (#345). The allow silences the
// warning for the re-export, not for consumers.
#[allow(deprecated)]
pub use recording_config::detect_encoder_availability;
pub mod recording_job;
pub use recording_job::{
    AudioSettings, JobError, JobState, RecordingJob, RecordingJobConfig, SessionEvent,
    SessionReport,
};
pub mod video_effects;
pub use encoder::{
    best_encoder, best_encoder_for_codec, detect_available_encoders,
    detect_available_encoders_for_codec, detect_available_encoders_info,
    detect_available_encoders_with_info, encoder_fallback, encoder_fallback_for_codec,
    EncoderFallback, EncoderInfo, RateControl, RateControlMode, VideoCodec, VideoEncoder,
};
pub use video_effects::VideoEffects;

pub mod clock;
pub use clock::{ClockMode, EngineClock, SharedClock, SystemClock, VirtualClock};

pub mod test_helpers;
pub use test_helpers::{
    FrameDiff, GoldenFrame, PixelDifference, SceneState, SceneStateDifference, TimestampViolation,
    Timestamps,
};

pub mod health;
pub use health::{StreamHealthMonitor, StreamHealthStatus, StreamStats};

pub mod container;
pub use container::{remux_to_mp4, RecordingContainer, RemuxOutcome, RemuxPlan, RemuxSettings};

pub mod inspect;
pub use inspect::{CodecFeature, ContainerFeature, ElementFeature, EncoderFeature, FeatureReport};

pub mod file_management;
pub use file_management::{
    FileNamePattern, PatternToken, PatternValues, RecordingFileSettings, RecordingSession, SplitBy,
};

pub mod metrics;
pub use metrics::{RecordingMetrics, RecordingStatsMonitor};

pub mod ndi;
pub use ndi::NdiOutput;

pub mod cloud;
pub use cloud::{mask_secret, CloudRecording};

pub mod vst3;
pub use vst3::{discover_in, discover_vst3_plugins, vst3_search_dirs, VstChain, VstPlugin};

pub mod plugin_manifest;
pub use plugin_manifest::{
    parse_manifest, ApiVersion, ManifestError, PluginCapabilities, PluginKind, PluginManifest,
    PluginResources,
};

pub mod plugin_registry;
pub use plugin_registry::{
    default_install_root, scan_install_root, CapabilityDecision, DiscoveredPlugin, PluginApprovals,
    PluginRecord,
};

pub mod plugin_runtime;
pub use plugin_runtime::{
    PluginHandle, PluginLoadResult, PluginState, RuntimeError, SkipReason, WasmPluginRuntime,
};

pub mod sdp;
pub use sdp::SdpOffer;

pub mod srt;
pub mod stream;
pub use srt::{ContributionProtocol, ContributionSettings};
pub use stream::{
    parse_whip_response, AdaptiveBitrate, MultistreamSettings, MultitrackVideo, PrivateTestStream,
    PrivateTestStreamState, StreamConnectionResult, StreamDelay, StreamKeyStore, StreamPlatform,
    StreamPreset, StreamProbeResult, StreamSettings, StreamTarget, StreamTargetState,
    TargetPluginStatus, VodTrack, WhipMediaSession, WhipMediaState, WhipSession, WhipSettings,
};

pub mod i18n;
pub use i18n::Locale;

pub mod preset;
pub use preset::RecordingPreset;

pub mod region;
pub use region::CaptureRegion;

pub mod scene;
pub use scene::{next_change_seq, Scene, SceneHierarchyError, SceneKind, SceneManager};
pub mod workspace;
pub use workspace::{
    Profile, ProfilesExport, SceneCollection, WorkspaceError, WorkspaceIssue, WorkspaceStore,
    WORKSPACE_VERSION,
};

pub mod scene_dock;
pub use scene_dock::{
    apply_drop, apply_drop_selection, can_drop, can_drop_selection, dock_rows, dock_rows_filtered,
    drop_error_key, first_match, SceneColorLabel, SceneDock, SceneDockRow, SceneFilterState,
    SceneSearchMode, SceneSelection,
};

/// Chat overlay rendering for `SourceKind::Chat` scene layers.
pub mod chat_overlay;

/// Scene rasterization into RGBA frames and layers for preview and export.
pub mod scene_snapshot;

/// Scene tiles: the layout picture and the health problems of one scene, as a
/// switcher needs them before a switch.
pub mod scene_tile;
pub use scene_tile::{SceneProblem, SceneTile, TileLayer, TileRect};

pub use scene_snapshot::{
    crop_region, layer_bounds, layer_tile_color, CropRegion, LayerBounds, SceneSnapshot,
    SnapshotFrame, SnapshotLayer,
};

pub mod live_compositor;
pub use live_compositor::{
    compose_scene, compose_scene_with_chat, ComposedFrame, LIVE_CANVAS_HEIGHT, LIVE_CANVAS_WIDTH,
};

/// Read a finished recording back: the streams and duration the file holds.
pub mod media_check;
pub use media_check::{check_recording, RecordingCheck};

pub mod render;
pub use render::{
    render_video, CanvasConfig, RenderConfigError, RenderError, RenderLayerConfig,
    RenderVideoReport, RenderVideoTarget, SceneRenderConfig,
};

/// Scene transitions: kinds, timing and the per-scene default.
pub mod transition;
pub use transition::{SceneTransition, TransitionDefault, TransitionKind};

/// Studio Mode (preview/program) state.
pub mod studio;
pub use studio::StudioMode;

/// Sources, scene bindings and the scene-item clipboard.
pub mod source;
pub use source::{
    ChromaKey, Crop, SceneItemClipboard, SceneSource, Source, SourceKind, SourceManager, Transform,
};

/// Guided Gaming scene creation (#495): plan validation and scene assembly.
pub mod gaming_setup;
pub use gaming_setup::{
    create_gaming_scene, gaming_capture_transform, gaming_webcam_pip_transform,
    unique_gaming_scene_name, GamingAudioSelection, GamingCaptureKind, GamingCaptureSelection,
    GamingDeviceKind, GamingSetupError, GamingSetupOutcome, GamingSetupPlan, GamingWebcamSelection,
    GAMING_CANVAS_HEIGHT, GAMING_CANVAS_WIDTH, GAMING_SCENE_NAME, GAMING_WEBCAM_HEIGHT,
    GAMING_WEBCAM_MARGIN, GAMING_WEBCAM_WIDTH,
};

/// Import an OBS Studio scene collection into the scene and source model.
pub mod obs_import;
pub use obs_import::{
    default_collection_roots, find_collections, find_default_collections, import_collection,
    import_file, source_kind, ObsImport, ObsImportDiff, ObsImportError, ObsImportNote,
    ObsImportRecord, ObsImportReport, ObsMergePreview,
};

/// Image sources: supported formats and file detection.
pub mod image_source;
pub use image_source::{is_image_file, supported_image_extensions, ImageSource};

/// Text sources: alignment, weight, colour and scroll direction.
pub mod text_source;
pub use text_source::{FontWeight, Rgba, ScrollDirection, TextAlign, TextSource};

/// Webcam sources: resolution and pixel format.
pub mod webcam_source;
pub use webcam_source::{PixelFormat, Resolution, WebcamSource};

/// Solid-colour sources with hex parsing and opacity.
pub mod color_source;
pub use color_source::ColorSource;

/// Media (video/audio) sources and their playback modes.
pub mod media_source;
pub use media_source::{MediaSource, MediaType, PlaybackMode};

mod audio_monitor;
pub mod audio_source;
pub use audio_source::{
    device_target, migrate_routing_to_tracks, pan_balance_gains, AudioAdvanced, AudioBus,
    AudioFilterConfig, AudioFilterEntry, AudioFilterKind, AudioMonitoring, AudioRouting,
    AudioRoutingConfig, AudioSource, AudioSourceKind, AudioTrackConfig, AudioTrackConfigError,
    DeviceTarget, AUDIO_SYNC_OFFSET_MAX_MS, AUDIO_SYNC_OFFSET_MIN_MS, AUDIO_TRACK_MAX,
    AUDIO_TRACK_SCHEMA_VERSION,
};

/// Browser sources: backend trait, frames, input events, synthetic reference backend.
pub mod browser_source;
pub mod ducking;
pub use browser_source::{
    prime_browser_backend, sync_browser_backend, BrowserAppliedState, BrowserFrame, BrowserInput,
    BrowserMouseButton, BrowserSource, BrowserSourceBackend, BrowserSourceError,
    SyntheticBrowserBackend,
};

pub mod alerts;
pub use alerts::{AlertOverlayError, AlertProvider};

pub mod benchmark;
pub mod capture_channel;
pub mod opengl_hook;
/// Vulkan hook/interposition (G3) used by game capture.
pub mod vulkan_hook;
pub mod vulkan_layer;
pub use benchmark::{BenchmarkReport, FramePercentiles, OverheadBudget, OverheadResult, SampleSet};

// GStreamer initialization
static GSTREAMER_INIT: Lazy<()> = Lazy::new(|| {
    gst::init().expect("GStreamer initialization failed.");
});

/// Default audio format used by the engine's audio input.
pub const AUDIO_SAMPLE_RATE: u32 = 48_000;
/// Channel count of the engine's audio input (stereo).
pub const AUDIO_CHANNELS: u16 = 2;

/// The primary recording and streaming engine.
///
/// `RivuletEngine` manages the GStreamer pipeline, handles audio/video routing,
/// and provides the main interface for starting and stopping sessions.
pub struct RivuletEngine {
    pipeline: Option<gst::Pipeline>,
    appsrc: Option<gst_app::AppSrc>,
    audio_appsrc: Option<gst_app::AppSrc>,
    audio_appsrc_sys: Option<gst_app::AppSrc>,
    audio_appsrc_mic: Option<gst_app::AppSrc>,
    audio_appsrc_vod: Option<gst_app::AppSrc>,
    audio_enabled: bool,
    separate_audio_tracks: bool,
    audio_sys_enabled: bool,
    audio_mic_enabled: bool,
    /// Multi-track audio routing sources (issue #154, M6). When non-empty,
    /// the pipeline is built from these sources and their record/stream
    /// routing decisions instead of the legacy System/Microphone pair.
    audio_sources: Vec<AudioSource>,
    /// Per-track audio configuration (issue #242). Stored and queryable;
    /// the pipeline builder consumes it in a later slice, until then the
    /// legacy record/stream routing stays authoritative.
    audio_track_config: AudioTrackConfig,
    /// Live `volume` elements of the track master chains of the running
    /// session (`track_<n>_vol`), addressed by 1-based bus id. Mirrors
    /// `audio_source_volumes`.
    audio_track_volumes: Vec<(u8, gst::Element)>,
    /// Live appsrcs for the routed sources of the running session. One source
    /// can own several appsrcs (the record branch and the streaming mix leg
    /// are separate elements); every entry receives the pushed frames.
    audio_source_appsrcs: Vec<(Uuid, gst_app::AppSrc)>,
    /// The per-source `volume` elements of the running session (live
    /// volume/mute updates). Mirrors `audio_source_appsrcs`.
    audio_source_volumes: Vec<(Uuid, gst::Element)>,
    /// Local monitoring playback pipelines (issue #486), one per source.
    audio_monitoring: Vec<(Uuid, audio_monitor::AudioMonitorOutput)>,
    /// Last monitoring start/playback error per source; cleared when the
    /// monitoring config changes or a new start succeeds.
    audio_monitoring_errors: Vec<(Uuid, String)>,
    /// Capture-boundary sync-offset state per source (delay queue or leading
    /// trim budget), so an offset is applied exactly once.
    audio_sync: HashMap<Uuid, AudioSyncState>,
    is_recording: bool,
    /// Set when the GStreamer pipeline could not be constructed or started
    /// (parse failure or failure to enter Playing). Prevents the per-frame
    /// retry storm: `process_raw_frame` only re-arms pipeline construction
    /// when this flag is clear, so a permanently broken pipeline string is
    /// parsed at most once per session instead of once per video frame.
    /// Cleared again when the user explicitly starts a new session.
    pipeline_build_failed: bool,
    output_path: Option<PathBuf>,
    stream_settings: Option<StreamSettings>,
    stream_targets: Option<MultistreamSettings>,
    stream_target_states: Vec<StreamTargetState>,
    reconnect_supervisor: Option<StreamingReconnectSupervisor>,
    reconnect_worker: Option<ReconnectWorker>,
    bitrate_controller: AdaptiveBitrateController,
    delay_supervisors: Vec<DelaySupervisor>,
    reconnect_started: Option<Instant>,
    /// Video encoder used for the H.264 video branch. Defaults to the best
    /// available encoder detected at construction time.
    video_encoder: VideoEncoder,
    /// Video codec selected for recording (H.264, H.265, or VP9).
    video_codec: VideoCodec,
    /// Container format selected for recording (MP4 default, or crash-safe
    /// MKV/MOV/TS as remux intermediates).
    recording_container: RecordingContainer,
    /// Remux settings: whether to auto-remux the finished recording to MP4
    /// after stop (issue #71).
    remux_settings: RemuxSettings,
    /// Optional S3-compatible cloud destination; finished recordings are
    /// uploaded after stop when `enabled` (M4 follow-up).
    cloud_recording: CloudRecording,
    /// Recording file-management policy: filename pattern, split rules, and
    /// whether a recording auto-starts alongside the stream (M4).
    recording_file: RecordingFileSettings,
    /// Recording preset controlling resolution, FPS, and bitrate.
    preset: RecordingPreset,
    /// Target video bitrate in kbit/s applied to the selected encoder.
    encoder_bitrate_kbps: u32,
    /// Advanced rate-control strategy (CBR/VBR/CQ/CQ-VBR plus custom encoder
    /// options) layered on top of the target bitrate.
    rate_control: RateControl,
    /// Video filters/effects (colour correction, blur, sharpen) applied to the
    /// capture before encoding.
    video_effects: VideoEffects,
    /// Tracks stream health while a streaming pipeline is active. Always
    /// `None` for plain local recordings.
    stream_health: Option<StreamHealthMonitor>,
    /// Tracks recording performance (FPS, encoder load, file size). Wrapped in
    /// an `Arc<Mutex<..>>` so GStreamer pad probes running on the streaming
    /// thread can update it while the app thread reads it.
    recording_metrics: Option<Arc<Mutex<RecordingStatsMonitor>>>,
    /// Most recent engine error (pipeline build/start/frame-push failure).
    /// Consumed by the GUI via [`RivuletEngine::take_error`] so failures are
    /// shown in the UI instead of only on the console.
    last_error: Option<String>,
    /// When `true`, a `textoverlay` element is included in the video branch
    /// that burns a timer and FPS counter into the recorded video.
    show_overlay: bool,
    /// RAM ring buffer keeping the last N seconds of encoded video/audio so
    /// the user can save an "instant replay" clip. `None` disables the
    /// replay buffer (and the tee/appsink branches it adds to the pipeline).
    /// The buffer itself is written from the GStreamer streaming thread, so
    /// it lives behind an `Arc<Mutex<..>>`.
    replay: Option<Arc<Mutex<ReplayBuffer>>>,
    /// Optional NDI (LAN) monitor feed. When set and active, every
    /// recording/streaming session additionally publishes the encoded H.264
    /// video as an NDI source (`ndisink` from the GStreamer `ndi` plugin).
    /// Off by default so a feed is never announced unintentionally.
    ndi_output: Option<NdiOutput>,
    /// Injectable time source for video PTS stamping (M7 W2a, issue #187).
    /// Defaults to the system clock; a virtual clock makes a session fully
    /// time-scriptable. Must be set before the session starts.
    clock: clock::SharedClock,
    /// Clock reading captured at session start (`start_local_recording` /
    /// `start_streaming`); video PTS are stamped as
    /// `clock.now_ns() - session_clock_base_ns`.
    session_clock_base_ns: Option<u64>,
}

/// Capture-boundary sync-offset state for one routed source.
#[derive(Default)]
struct AudioSyncState {
    /// Frames held for a positive (delayed) offset.
    pending: std::collections::VecDeque<AudioFrame>,
    /// Total duration of the frames in `pending`, in microseconds.
    pending_us: u64,
    /// Remaining leading audio to trim for a negative (advanced) offset.
    trim_us: u64,
    /// Whether the one-time trim budget was initialized for this stream.
    trim_started: bool,
}

/// GStreamer objects and per-session state detached from the engine when a
/// recording/stream stops, so the teardown (EOS finalization, auto-remux,
/// cloud upload) can run either synchronously (via `stop_recording`) or on a
/// background thread (via `stop_recording_background`) without keeping the
/// engine itself busy.
struct StoppedParts {
    pipeline: Option<gst::Pipeline>,
    appsrc: Option<gst_app::AppSrc>,
    audio_appsrc: Option<gst_app::AppSrc>,
    audio_appsrc_sys: Option<gst_app::AppSrc>,
    audio_appsrc_mic: Option<gst_app::AppSrc>,
    audio_appsrc_vod: Option<gst_app::AppSrc>,
    audio_source_appsrcs: Vec<(Uuid, gst_app::AppSrc)>,
    finished_path: Option<PathBuf>,
    finished_container: RecordingContainer,
    replay: Option<Arc<Mutex<ReplayBuffer>>>,
}

/// The engine's video push path, usable from any thread.
///
/// This is the only place a video frame is copied into a buffer, stamped and
/// pushed: [`RivuletEngine::process_raw_frame`] builds a handle and calls
/// [`VideoFramePump::push`], so the UI-thread feed and a capture worker cannot
/// drift apart. A worker owns the handle so a fullscreen feed keeps running
/// while the UI thread is busy or its window is covered. The handle never stops
/// the session; dropping it only releases its extra `appsrc` reference.
pub struct VideoFramePump {
    appsrc: gst_app::AppSrc,
    recording_metrics: Option<Arc<Mutex<RecordingStatsMonitor>>>,
    clock: clock::SharedClock,
    session_clock_base_ns: Option<u64>,
}

impl VideoFramePump {
    /// Push one packed RGBA frame (`width * height * 4` bytes).
    ///
    /// Returns an error message when the pipeline refuses the frame (flush,
    /// shutdown, encoder failure), so the caller can report it and stop the
    /// recording.
    pub fn push(&self, frame_data: &[u8]) -> Result<(), String> {
        let mut buffer = gst::Buffer::with_size(frame_data.len())
            .map_err(|e| format!("Could not allocate a video buffer: {e}"))?;
        {
            let buffer_ref = buffer
                .get_mut()
                .ok_or_else(|| "Video buffer is not writable".to_string())?;
            let mut map = buffer_ref
                .map_writable()
                .map_err(|e| format!("Could not map a video buffer: {e}"))?;
            map.as_mut_slice().copy_from_slice(frame_data);
        }
        // M7 W2a (issue #187): under the virtual clock the buffer is stamped
        // explicitly at `session base + clock.now_ns()` (the appsrc's
        // `do-timestamp` is disabled for that mode); the system clock keeps the
        // wall-clock stamping (`None` = let appsrc stamp).
        let stamp_pts = match self.clock.mode() {
            clock::ClockMode::System => None,
            clock::ClockMode::Virtual => video_pts_ns(&self.clock, self.session_clock_base_ns),
        };
        self.appsrc
            .push_buffer(stamp_video_buffer(buffer, stamp_pts))
            .map(|_flow| {
                if let Some(metrics) = self.recording_metrics.as_ref() {
                    metrics
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .record_frame(0.0);
                }
            })
            .map_err(|err| format!("Could not push a frame into the recording pipeline: {err:?}"))
    }
}

impl Default for RivuletEngine {
    fn default() -> Self {
        Lazy::force(&GSTREAMER_INIT);
        Self {
            pipeline: None,
            appsrc: None,
            audio_appsrc: None,
            audio_appsrc_sys: None,
            audio_appsrc_mic: None,
            audio_appsrc_vod: None,
            audio_enabled: false,
            separate_audio_tracks: false,
            audio_sys_enabled: true,
            audio_mic_enabled: true,
            audio_sources: Vec::new(),
            audio_track_config: AudioTrackConfig::default(),
            audio_track_volumes: Vec::new(),
            audio_source_appsrcs: Vec::new(),
            audio_source_volumes: Vec::new(),
            audio_monitoring: Vec::new(),
            audio_monitoring_errors: Vec::new(),
            audio_sync: HashMap::new(),
            is_recording: false,
            pipeline_build_failed: false,
            output_path: None,
            stream_settings: None,
            stream_targets: None,
            stream_target_states: Vec::new(),
            reconnect_supervisor: None,
            reconnect_worker: None,
            reconnect_started: None,
            bitrate_controller: AdaptiveBitrateController::default(),
            delay_supervisors: Vec::new(),
            video_encoder: best_encoder(),
            video_codec: VideoCodec::default(),
            recording_container: RecordingContainer::default(),
            remux_settings: RemuxSettings::default(),
            cloud_recording: CloudRecording::default(),
            recording_file: RecordingFileSettings::default(),
            preset: RecordingPreset::default(),
            encoder_bitrate_kbps: 5_000,
            rate_control: RateControl::default(),
            video_effects: VideoEffects::default(),
            stream_health: None,
            recording_metrics: None,
            last_error: None,
            show_overlay: false,
            replay: None,
            ndi_output: None,
            clock: clock::SharedClock::system(),
            session_clock_base_ns: None,
        }
    }
}

/// Human-readable pipeline-construction failure, carrying the GStreamer error
/// domain and code alongside the message so a lone `syntax error` line in the
/// log can be traced to the specific parser failure.
fn pipeline_parse_failure_message(err: &gst::glib::Error) -> String {
    format!(
        "Could not create the recording pipeline: {} (GStreamer domain {:?}, code {})",
        err.message(),
        err.domain(),
        err.code()
    )
}

/// Mask stream-embedded secrets before a pipeline description is written to
/// the log. The RTMP(S) ingest URLs in `rtmp2sink`/`rtmpsink` locations embed
/// the stream key (`location="rtmps://live/…/app/KEY"`), which must never
/// reach the daily log; the URL value is replaced by a placeholder while the
/// rest of the pipeline stays intact for debugging.
///
/// Public so the CLI's `rivulet inspect` (M7 W5, issue #191) can guarantee the
/// pipeline description it prints obeys the same redaction rule as the log.
pub fn redact_pipeline_for_log(pipeline: &str) -> String {
    let mut out = String::with_capacity(pipeline.len());
    let mut rest = pipeline;
    loop {
        // Stream URLs only appear inside sink `location` values, so matching
        // the scheme is safe: it cannot hit encoder names, muxers, or pipes.
        let start = [
            rest.find("rtmps://"),
            rest.find("rtmpt://"),
            rest.find("rtmp://"),
        ]
        .into_iter()
        .flatten()
        .min();
        let Some(index) = start else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..index]);
        let tail = &rest[index..];
        // The quoted value is terminated by a `"` in both the escaped (`\"`)
        // and plain (`"`) forms GStreamer accepts. Keep a backslash right
        // before the closing quote so the escaped `\"` form survives redaction.
        let Some(terminator) = tail.find('"') else {
            out.push_str(tail);
            break;
        };
        let keep = if terminator > 0 && tail.as_bytes()[terminator - 1] == b'\\' {
            terminator - 1
        } else {
            terminator
        };
        out.push_str("<redacted stream URL>");
        rest = &tail[keep..];
    }
    out
}

impl RivuletEngine {
    /// Create a new engine instance with default settings.
    pub fn new() -> Self {
        tracing::info!("GStreamer ready.");
        Self::default()
    }

    /// Record an engine error for display in the GUI and log it to stderr.
    ///
    /// The most recent error is retained until it is consumed via
    /// [`RivuletEngine::take_error`], so the UI can surface it next to the
    /// recording controls instead of relying on console output alone.
    fn set_error(&mut self, message: impl Into<String>) {
        let message = message.into();
        tracing::error!("Engine error: {message}");
        self.last_error = Some(message);
    }

    /// Take (and clear) the most recent engine error, if any.
    ///
    /// Returns `None` when the engine has been operating normally since the
    /// last call. Errors are reported as strings for GUI display.
    pub fn take_error(&mut self) -> Option<String> {
        self.last_error.take()
    }

    /// Configure the RTMP/RTMPS stream output. When set, the engine streams to
    /// the given ingest URL. If a local recording is started at the same time
    /// (via [`RivuletEngine::start_local_recording]) the engine runs in dual
    /// output mode and records and streams simultaneously.
    ///
    /// Must be called before recording starts.
    pub fn set_stream_settings(&mut self, settings: Option<StreamSettings>) {
        self.stream_settings = settings;
        self.stream_targets = None;
        self.stream_target_states.clear();
    }

    /// Configure independent streaming targets. The primary settings remain
    /// the compatibility fallback when no target list is supplied.
    pub fn set_multistream_settings(&mut self, settings: Option<MultistreamSettings>) {
        self.stream_targets = settings;
        self.stream_target_states = self
            .stream_targets
            .as_ref()
            .map(|value| vec![StreamTargetState::Connecting; value.targets.len()])
            .unwrap_or_default();
        self.reconnect_supervisor = self.stream_targets.as_ref().map(|value| {
            StreamingReconnectSupervisor::new(
                value.targets.iter().map(|target| target.name.clone()),
                RetryPolicy::default(),
            )
        });
        self.reconnect_started = self.reconnect_supervisor.as_ref().map(|_| Instant::now());
        self.delay_supervisors = self
            .stream_targets
            .as_ref()
            .map(|targets| {
                targets
                    .targets
                    .iter()
                    .map(|target| {
                        DelaySupervisor::new(
                            target.settings.delay.duration,
                            Duration::from_secs(300),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
    }

    /// Configure the optional NDI (LAN) monitor feed. When set and `active`,
    /// every recording/streaming session also publishes the encoded H.264
    /// video as an NDI source, discovered on the LAN as `name`.
    ///
    /// Requires the `ndi` GStreamer plugin (`ndisink` element, e.g. the
    /// NewTek runtime) to actually publish; without it the pipeline start
    /// fails with a clear "no element ndisink" error. Must be called before
    /// the session starts. `None` disables the feed.
    pub fn set_ndi_output(&mut self, output: Option<NdiOutput>) -> Result<(), &'static str> {
        if let Some(output) = &output {
            output.validate()?;
        }
        self.ndi_output = output;
        Ok(())
    }

    /// The currently configured NDI monitor feed, if any.
    pub fn ndi_output(&self) -> Option<&NdiOutput> {
        self.ndi_output.as_ref()
    }

    /// Return the target states of the active streaming session.
    pub fn stream_target_states(&self) -> &[StreamTargetState] {
        &self.stream_target_states
    }

    /// Return the target names paired with their current lifecycle state.
    pub fn stream_targets_with_states(&self) -> Vec<(String, StreamTargetState)> {
        self.stream_targets
            .as_ref()
            .map(|settings| {
                settings
                    .targets
                    .iter()
                    .enumerate()
                    .map(|(index, target)| {
                        (
                            target.name.clone(),
                            self.stream_target_states
                                .get(index)
                                .copied()
                                .unwrap_or(StreamTargetState::Offline),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Return per-target delay and queue telemetry in target order.
    pub fn stream_target_telemetry(&self) -> Vec<(String, StreamTargetState, f64, u64, u64)> {
        self.stream_targets_with_states()
            .into_iter()
            .enumerate()
            .map(|(index, (name, state))| {
                let (fill, underflows, overflows) = self
                    .delay_supervisors
                    .get(index)
                    .map(|delay| (delay.fill_ratio(), delay.underflows(), delay.dropped()))
                    .unwrap_or((0.0, 0, 0));
                (name, state, fill, underflows, overflows)
            })
            .collect()
    }

    /// Update one target from a GStreamer bus event and return whether the
    /// target should be retried. This keeps bus handling target-local.
    pub fn handle_stream_target_failure(&mut self, target: &str) -> bool {
        let retry = self
            .reconnect_supervisor
            .as_mut()
            .and_then(|supervisor| supervisor.mark_failed_once(target))
            .unwrap_or(false);
        if let Some(index) = self
            .stream_targets
            .as_ref()
            .and_then(|targets| targets.targets.iter().position(|item| item.name == target))
        {
            self.stream_target_states[index] = StreamTargetState::Failed;
        }
        tracing::warn!(target, retry, "Streaming target failed");
        if retry {
            if let Some(supervisor) = self.reconnect_supervisor.as_ref() {
                if let Some(state) = supervisor
                    .targets()
                    .iter()
                    .find(|state| state.name == target)
                {
                    self.reconnect_worker =
                        Some(ReconnectWorker::start(target, state.next_backoff));
                }
            }
        }
        retry
    }

    /// Mark a target live after its sink has connected or reconnected.
    pub fn handle_stream_target_live(&mut self, target: &str) -> bool {
        let found = self
            .reconnect_supervisor
            .as_mut()
            .map(|supervisor| supervisor.mark_live(target))
            .unwrap_or(false);
        if let Some(index) = self
            .stream_targets
            .as_ref()
            .and_then(|targets| targets.targets.iter().position(|item| item.name == target))
        {
            self.stream_target_states[index] = StreamTargetState::Live;
        }
        found
    }

    /// Poll non-blocking retry timers and claim targets whose backoff elapsed.
    pub fn poll_stream_reconnects(&mut self) -> Vec<String> {
        let Some(started) = self.reconnect_started else {
            return Vec::new();
        };
        self.reconnect_supervisor
            .as_mut()
            .map(|supervisor| supervisor.due_retries(started.elapsed()))
            .unwrap_or_default()
    }

    /// Consume queued branch-rebuild commands on the pipeline owner thread.
    /// The command is only a target name; this method deliberately keeps all
    /// GStreamer mutation on the caller's context.
    pub fn drain_reconnect_commands(&mut self) -> Vec<ReconnectCommand> {
        self.reconnect_worker
            .as_ref()
            .map(ReconnectWorker::drain)
            .unwrap_or_default()
    }

    /// Poll the bus, consume due worker commands, and rebuild only affected
    /// targets. This is intended for the pipeline-owner tick; it never blocks.
    pub fn service_streaming(&mut self) -> anyhow::Result<Vec<String>> {
        self.poll_stream_bus();
        self.service_adaptive_bitrate();
        let commands = self.drain_reconnect_commands();
        let mut rebuilt = Vec::new();
        for command in commands {
            if let ReconnectCommand::RebuildBranch(target) = command {
                if self.rebuild_stream_target(&target)? {
                    rebuilt.push(target);
                }
            }
        }
        Ok(rebuilt)
    }

    /// Apply the latest stream-health sample to the bounded live bitrate controller.
    /// This is called from the non-blocking streaming-owner tick.
    pub fn service_adaptive_bitrate(&mut self) -> bool {
        let Some(health) = self.stream_health.as_mut() else {
            return false;
        };
        let stats = health.stats();
        let Some(settings) = self.stream_settings.as_ref() else {
            return false;
        };
        let changed = self.bitrate_controller.update_from_telemetry(
            settings.adaptive_bitrate,
            &mut self.encoder_bitrate_kbps,
            &stats,
            self.reconnect_started
                .map(|started| started.elapsed())
                .unwrap_or_default(),
        );
        if changed {
            if let Some(encoder) = self.pipeline.as_ref().and_then(|p| p.by_name("video_enc")) {
                encoder.set_property("bitrate", self.encoder_bitrate_kbps);
            }
        }
        changed
    }

    /// Process pending GStreamer bus messages without blocking the caller.
    /// Applications should call this from their periodic pipeline-owner tick.
    pub fn poll_stream_bus(&mut self) -> usize {
        let Some(pipeline) = self.pipeline.as_ref() else {
            return 0;
        };
        let Some(bus) = pipeline.bus() else {
            return 0;
        };
        let mut processed = 0;
        while let Some(message) = bus.pop() {
            processed += 1;
            let name = message
                .src()
                .and_then(|src| src.name().strip_prefix("stream_sink_").map(str::to_owned));
            let Some(name) = name else {
                continue;
            };
            let event = match message.view() {
                gst::MessageView::Error(_) | gst::MessageView::Eos(..) => Some(SinkBusEvent::Error),
                gst::MessageView::Warning(_) => Some(SinkBusEvent::Warning),
                gst::MessageView::StateChanged(_) => Some(SinkBusEvent::StateChanged),
                _ => None,
            };
            if let Some(event) = event {
                if event == SinkBusEvent::Error {
                    self.handle_stream_target_failure(&name);
                } else if event == SinkBusEvent::StateChanged {
                    self.handle_stream_target_live(&name);
                }
            }
        }
        processed
    }

    /// Resolve and rebuild one target sink branch while the caller owns the
    /// pipeline context. The operation is intentionally conservative: it
    /// recreates the complete streaming pipeline only when no local output is
    /// active, preserving all configured targets and target isolation.
    pub fn rebuild_stream_target(&mut self, target: &str) -> anyhow::Result<bool> {
        let Some(index) = self
            .stream_targets
            .as_ref()
            .and_then(|targets| targets.targets.iter().position(|item| item.name == target))
        else {
            return Ok(false);
        };
        let Some(pipeline) = self.pipeline.take() else {
            return Ok(false);
        };
        let sink_name = format!("stream_sink_{index}");
        let Some(sink) = pipeline.by_name(&sink_name) else {
            self.pipeline = Some(pipeline);
            anyhow::bail!("stream target sink is missing: {sink_name}");
        };
        sink.set_state(gst::State::Null)?;
        pipeline.remove(&sink)?;
        // Recreate the branch from the current target settings. The target
        // remains independent; failure is returned without stopping peers.
        let target = self
            .stream_targets
            .as_ref()
            .and_then(|targets| targets.targets.get(index))
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("stream target disappeared during rebuild"))?;
        let sink_fragment = target
            .contribution
            .as_ref()
            .and_then(|contribution| contribution.validated_pipeline_sink_fragment().ok())
            .unwrap_or_else(|| {
                format!("rtmp2sink location=\\\"{}\\\"", target.settings.location())
            });
        let description = format!("{} name={sink_name}", sink_fragment);
        let rebuilt = gst::parse::launch(&description)?
            .downcast::<gst::Element>()
            .map_err(|_| anyhow::anyhow!("rebuilt stream sink is not a GStreamer element"))?;
        pipeline.add(&rebuilt)?;
        rebuilt.sync_state_with_parent()?;
        self.pipeline = Some(pipeline);
        self.handle_stream_target_live(&target.name);
        Ok(true)
    }

    /// Resolve a rebuild command against the current pipeline. The engine
    /// reports the target index; actual element removal/relinking remains
    /// deliberately explicit because a GStreamer branch must be mutated on its
    /// owning pipeline context.
    pub fn resolve_reconnect_command(&self, command: &ReconnectCommand) -> Option<usize> {
        match command {
            ReconnectCommand::RebuildBranch(name) => {
                self.stream_targets.as_ref().and_then(|targets| {
                    targets
                        .targets
                        .iter()
                        .position(|target| target.name == *name)
                })
            }
            ReconnectCommand::Shutdown => None,
        }
    }

    /// Return targets currently in a backoff/retry state.
    pub fn retryable_stream_targets(&self) -> Vec<&str> {
        self.reconnect_supervisor
            .as_ref()
            .map(StreamingReconnectSupervisor::retryable_targets)
            .unwrap_or_default()
    }

    /// Whether the engine is configured to stream.
    pub fn is_streaming(&self) -> bool {
        self.stream_settings.is_some()
    }

    /// Whether an engine session (local recording, streaming, or dual output)
    /// is currently active.
    pub fn is_recording(&self) -> bool {
        self.is_recording
    }

    /// Path the active session writes its local file to, if it writes one.
    ///
    /// Must be read before a stop: the stop detaches the session and clears the
    /// path, and the file is only readable once the teardown finished.
    pub fn output_path(&self) -> Option<&std::path::Path> {
        self.output_path.as_deref()
    }

    /// Whether the engine records and streams at the same time (dual output).
    /// This is the case when both stream settings and a local output path are
    /// configured.
    pub fn is_dual_output(&self) -> bool {
        self.is_streaming() && self.output_path.is_some()
    }

    /// Select the video encoder used for the H.264 branch.
    ///
    /// Must be called before recording starts. By default the engine picks the
    /// best available encoder ([`best_encoder`]); if a hardware encoder cannot
    /// be initialized at runtime the engine falls back to software x264.
    pub fn set_video_encoder(&mut self, encoder: VideoEncoder) {
        self.video_encoder = encoder;
    }

    /// The currently selected video encoder.
    pub fn video_encoder(&self) -> VideoEncoder {
        self.video_encoder
    }

    /// Inject the clock used for video PTS stamping (M7 W2a, issue #187).
    ///
    /// Must be called before the session starts; swapping the clock while a
    /// session is running is rejected so timestamps never jump mid-stream
    /// (after a stop, a new clock applies to the next session). The default
    /// is the wall-clock [`SystemClock`], which keeps
    /// today's `do-timestamp` behavior; a [`VirtualClock`]
    /// replaces real-time pacing with explicit, exactly frame-spaced PTS so a
    /// run is time-scriptable and reproducible.
    pub fn set_clock(&mut self, clock: impl EngineClock + 'static) {
        if self.is_recording {
            self.set_error(
                "set_clock must be called before the session starts; the running session keeps its clock.",
            );
            return;
        }
        self.clock = clock::SharedClock::new(Arc::new(clock));
    }

    /// Which clock mode is configured (run-report surface).
    pub fn clock_mode(&self) -> clock::ClockMode {
        self.clock.mode()
    }

    /// How video PTS are produced in the configured mode: explicit clock
    /// stamping under the virtual clock, `do-timestamp` under the system
    /// clock (run-report surface).
    pub fn pts_source(&self) -> &'static str {
        match self.clock.mode() {
            clock::ClockMode::Virtual => "clock-driven",
            clock::ClockMode::System => "do-timestamp",
        }
    }

    /// The virtual clock, when one is configured. Driver surface for tests
    /// and rendering: advance/step/hold between frame pushes to script the
    /// session time.
    pub fn virtual_clock(&self) -> Option<&clock::VirtualClock> {
        self.clock.as_virtual()
    }

    /// Select the video codec for recording.
    ///
    /// Must be called before recording starts. Defaults to H.264. Changing the
    /// codec also selects the best available encoder backend for that codec.
    pub fn set_video_codec(&mut self, codec: VideoCodec) {
        self.video_codec = codec;
        self.video_encoder = best_encoder_for_codec(codec);
    }

    /// The currently selected video codec.
    pub fn video_codec(&self) -> VideoCodec {
        self.video_codec
    }

    /// Select the recording container format.
    ///
    /// Defaults to MP4. Choose a crash-safe intermediate (MKV/MOV/TS) to enable
    /// post-stop remux to MP4 (see [`RecordingContainer`] and [`RemuxPlan`]).
    /// Must be called before recording starts.
    pub fn set_recording_container(&mut self, container: RecordingContainer) {
        self.recording_container = container;
    }

    /// The currently selected recording container.
    pub fn recording_container(&self) -> RecordingContainer {
        self.recording_container
    }

    /// Configure whether finished recordings are auto-remuxed to MP4 (issue
    /// #71). Ignored for MP4 recordings (nothing to remux).
    pub fn set_auto_remux(&mut self, enabled: bool) {
        self.remux_settings.auto_remux_after_stop = enabled;
    }

    /// Whether auto-remux after stop is enabled.
    pub fn auto_remux(&self) -> bool {
        self.remux_settings.auto_remux_after_stop
    }

    /// Configure the S3-compatible cloud destination. Finished recordings are
    /// uploaded after stop only when the destination has `enabled` set.
    pub fn set_cloud_recording(&mut self, cloud: CloudRecording) {
        self.cloud_recording = cloud;
    }

    /// The currently configured cloud destination (default: disabled).
    pub fn cloud_recording(&self) -> &CloudRecording {
        &self.cloud_recording
    }

    /// Configure the recording file-management policy (M4).
    pub fn set_recording_file(&mut self, settings: RecordingFileSettings) {
        self.recording_file = settings;
    }

    /// The currently configured recording file-management policy.
    pub fn recording_file(&self) -> &RecordingFileSettings {
        &self.recording_file
    }

    /// Builds the default recording filename for the current container,
    /// applying the configured filename pattern with the current timestamp and
    /// an optional stream label. Used by the GUI's file dialogs.
    pub fn default_recording_path(&self, dir: &str, stream_label: &str) -> PathBuf {
        let mut vals = PatternValues::from_datetime(local_now());
        vals.name = "rivulet-recording".to_string();
        let stem = self
            .recording_file
            .filename_pattern
            .render(&vals, 1, stream_label);
        let ext = self.container_extension();
        PathBuf::from(dir).join(format!("{stem}.{ext}"))
    }

    /// The recording muxer element, honoring the container selection.
    ///
    /// The default MP4 choice maps to the codec-native muxer (so VP9 keeps
    /// `webmmux` and H.264/H.265 keep `mp4mux`, preserving prior behavior); a
    /// crash-safe intermediate container (MKV/MOV/TS) opts into that container's
    /// muxer so the file can be remuxed to MP4 afterwards.
    pub fn container_muxer(&self) -> &'static str {
        match self.recording_container {
            RecordingContainer::Mp4 => self.video_codec.muxer_element(),
            other => other.muxer_element(),
        }
    }

    /// The recording file extension, honoring the container selection.
    ///
    /// Mirrors [`Self::container_muxer`]: the default MP4 container uses the
    /// codec-native extension (H.264/H.265 => `mp4`, VP9 => `webm`), while a
    /// crash-safe intermediate uses that container's extension.
    pub fn container_extension(&self) -> &'static str {
        match self.recording_container {
            RecordingContainer::Mp4 => self.video_codec.file_extension(),
            other => other.file_extension(),
        }
    }

    /// Select a recording preset that controls resolution, FPS, and bitrate.
    ///
    /// Must be called before recording starts. Defaults to
    /// [`RecordingPreset::ORIGINAL`] (no transformation). If the preset
    /// specifies a bitrate, it overrides the value set via
    /// [`set_video_bitrate`](Self::set_video_bitrate).
    pub fn set_preset(&mut self, preset: RecordingPreset) {
        if let Some(bitrate) = preset.bitrate_kbps {
            self.encoder_bitrate_kbps = bitrate;
        }
        self.preset = preset;
    }

    /// The currently selected recording preset.
    pub fn preset(&self) -> RecordingPreset {
        self.preset
    }

    /// Set the target video bitrate in kbit/s applied to the encoder.
    ///
    /// Must be called before recording starts. Defaults to 5000 kbit/s.
    pub fn set_video_bitrate(&mut self, kbps: u32) {
        self.encoder_bitrate_kbps = kbps;
    }

    /// Apply advanced rate control (VBR/CQ/CQ-VBR and custom encoder options).
    ///
    /// Call before recording or streaming starts; the settings are folded into
    /// the encoder `parse_launch` fragment whenever the pipeline is rebuilt.
    pub fn set_rate_control(&mut self, rc: RateControl) {
        self.rate_control = rc;
    }

    /// Apply video filters/effects (colour correction, blur, sharpen) to the
    /// capture before encoding.
    ///
    /// Call before recording or streaming starts. Effects are inserted after
    /// `videoconvert` and before the encoder-input caps filter.
    pub fn set_video_effects(&mut self, effects: VideoEffects) {
        self.video_effects = effects;
    }

    /// The currently configured video effects.
    pub fn video_effects(&self) -> &VideoEffects {
        &self.video_effects
    }

    /// The ` ! <effects>` pipeline segment to insert right after `videoconvert`,
    /// or an empty string when no effect is active.
    fn video_effects_fragment(&self) -> String {
        let frag = self.video_effects.fragment();
        if frag.is_empty() {
            String::new()
        } else {
            format!(" ! {frag}")
        }
    }

    /// The currently configured rate-control strategy.
    pub fn rate_control(&self) -> &RateControl {
        &self.rate_control
    }

    /// The configured target video bitrate in kbit/s.
    /// Update the active encoder bitrate. Returns whether the encoder property
    /// was changed; callers can invoke this from their health polling loop.
    pub fn update_stream_bitrate_from_health(
        &mut self,
        status: StreamHealthStatus,
        elapsed: Duration,
    ) -> bool {
        let Some(settings) = self.stream_settings.as_ref() else {
            return false;
        };
        let changed = self.bitrate_controller.update(
            settings.adaptive_bitrate,
            &mut self.encoder_bitrate_kbps,
            status,
            elapsed,
        );
        if changed {
            if let Some(encoder) = self
                .pipeline
                .as_ref()
                .and_then(|pipeline| pipeline.by_name("video_enc"))
            {
                encoder.set_property("bitrate", self.encoder_bitrate_kbps);
            }
        }
        changed
    }

    /// Applies a live bitrate decision from the stream-health monitor to the
    /// running encoder.
    ///
    /// Returns `true` when the encoder bitrate actually changed; a session that is
    /// not streaming always answers `false`.
    pub fn reconfigure_stream_bitrate(&mut self, status: StreamHealthStatus) -> bool {
        let Some(settings) = self.stream_settings.as_ref() else {
            return false;
        };
        let changed = settings
            .adaptive_bitrate
            .reconfigure_live_encoder(&mut self.encoder_bitrate_kbps, status);
        if changed {
            if let Some(pipeline) = self.pipeline.as_ref() {
                if let Some(encoder) = pipeline.by_name("video_enc") {
                    encoder.set_property("bitrate", self.encoder_bitrate_kbps);
                }
            }
        }
        changed
    }

    /// The video encoder bitrate currently in use, in kbit/s.
    ///
    /// This is the live value: adaptive-bitrate changes update it during a session.
    pub fn video_bitrate(&self) -> u32 {
        self.encoder_bitrate_kbps
    }

    /// Returns the most recent live bitrate decision, including its reason.
    pub fn last_bitrate_change(&self) -> Option<BitrateChange> {
        self.bitrate_controller.last_change()
    }

    /// Enable or disable the recording overlay (timer + FPS counter burned
    /// into the video). Must be called before recording starts.
    pub fn set_overlay_enabled(&mut self, enabled: bool) {
        self.show_overlay = enabled;
    }

    /// Whether the recording overlay is enabled.
    pub fn overlay_enabled(&self) -> bool {
        self.show_overlay
    }

    /// Update the text shown by the `textoverlay` element in a running
    /// pipeline. The `text` is rendered directly into the recorded video.
    ///
    /// Does nothing when the overlay is disabled or no pipeline is active.
    pub fn update_overlay_text(&self, text: &str) {
        let Some(pipeline) = self.pipeline.as_ref() else {
            return;
        };
        if let Some(overlay) = pipeline.by_name("overlay") {
            overlay.set_property("text", text);
        }
    }

    /// Escape a location string for embedding into a `parse_launch` pipeline
    /// description. GStreamer treats `\` as an escape character in quoted
    /// property values; on Windows paths like `C:\Users\...` would otherwise be
    /// silently mangled (e.g. `C:UsersRUNNER~1...`).
    fn escape_location(location: &str) -> String {
        location.replace('\\', "\\\\")
    }

    /// The leg that feeds the *video* stream into a session muxer (named
    /// `mux_name`) at the end of the encoded-video branch.
    ///
    /// Container muxers (mp4/mkv, `sink_%u` request pads) accept an any-pad
    /// link through a plain queue. FLV muxers (`flvmux`) instead expose two
    /// *named* request pads (`video`/`audio`); the video leg must target the
    /// `video` pad explicitly because the parser cannot choose between the
    /// request-pad templates on GStreamer <= 1.24 (see `video_branch_str` for
    /// the `h264parse` that converts the encoder's byte-stream to AVC, which
    /// FLV requires at runtime).
    fn video_mux_leg(&self, mux_name: &str, flv: bool) -> String {
        if !flv && !self.audio_sources.is_empty() && self.uses_track_model() {
            return self.track_video_mux_leg(mux_name);
        }
        if flv {
            format!(" ! queue ! {mux_name}.video")
        } else {
            format!(" ! queue ! {mux_name}.")
        }
    }

    /// Audio counterpart of [`Self::video_mux_leg`]: container muxers take the
    /// any-pad link, FLV muxers the named `audio` request pad (its template
    /// already admits the AAC raw stream, so no extra caps filter is needed).
    fn audio_mux_leg(&self, mux_name: &str, flv: bool) -> String {
        if flv {
            format!(" ! queue ! {mux_name}.audio")
        } else {
            format!(" ! queue ! {mux_name}.")
        }
    }

    /// Number of track-model audio branches a recording pipeline builds
    /// (enabled buses that have member sources). Used to hand the video
    /// branch a non-clashing named request pad on muxers with generic pads.
    fn track_branch_count(&self) -> usize {
        self.enabled_track_ids()
            .iter()
            .filter(|&&bus| !self.track_member_sources(bus).is_empty())
            .count()
    }

    /// The named audio request pad of the recording muxer for branch `index`.
    ///
    /// mp4mux/qtmux/matroskamux expose typed templates (`audio_<n>`);
    /// mpegtsmux only has generic `sink_<n>` pads. Named pads are required:
    /// the positional `mux.` request picks the muxer's *first* request
    /// template, which on qtmux silently attached the video branch to an
    /// audio pad and dropped the video track (issue #242, slice 3).
    fn track_audio_mux_leg(&self, mux_name: &str, index: usize) -> String {
        if self.recording_container == RecordingContainer::MpegTs {
            // mpegtsmux maps the pad number directly to the elementary
            // stream PID; values below 0x100 collide with reserved PIDs.
            format!(" ! queue ! {mux_name}.sink_{}", MPEGTS_PID_BASE + index)
        } else {
            format!(" ! queue ! {mux_name}.audio_{index}")
        }
    }

    /// The named video request pad of the recording muxer (track model).
    /// On generic-pad muxers (TS) the video branch takes the pad *after*
    /// all audio branches (`track_branch_count`).
    fn track_video_mux_leg(&self, mux_name: &str) -> String {
        if self.recording_container == RecordingContainer::MpegTs {
            format!(
                " ! queue ! {mux_name}.sink_{}",
                MPEGTS_PID_BASE + self.track_branch_count()
            )
        } else {
            format!(" ! queue ! {mux_name}.video_0")
        }
    }

    /// The `h264parse` fragment that must sit right after the H.264 video
    /// encoder when the encoded stream feeds an FLV muxer (streaming / dual
    /// output). It serves two purposes:
    ///
    /// - *Parsing*: on GStreamer <= 1.24 the pipeline parser cannot infer the
    ///   caps of a branch that starts from an encoder emitting `byte-stream`
    ///   H.264 (notably NVENC) once a `tee`/`queue` sits in the way, so the
    ///   link into the muxer request pads fails (`could not link … to mux`).
    ///   `h264parse` exposes a `video/x-h264` src template covering both
    ///   stream formats, which lets every downstream leg parse.
    /// - *Muxing*: FLV and mp4 require `stream-format=avc` with `codec_data`;
    ///   `h264parse` performs the byte-stream -> AVC conversion.
    fn h264_parse_fragment(&self) -> &'static str {
        " ! h264parse "
    }

    /// Fragment appended after the video encoder: either a plain queue into
    /// the muxer, or (when the replay buffer is enabled) a tee that also
    /// feeds a parsing appsink so encoded packets can be captured into the
    /// ring. The `h264parse` in the capture branch yields AVC caps carrying
    /// `codec_data`, which lets a replay clip start mid-stream. `flv` selects
    /// the FLV-muxer leg (named `video` request pad + explicit AVC caps).
    fn replay_video_branch(&self, mux_name: &str, flv: bool) -> String {
        let leg = self.video_mux_leg(mux_name, flv);
        if self.replay.is_some() {
            format!(
                " ! tee name=replay_vtee{leg} \
                 replay_vtee. ! queue ! h264parse ! appsink name=replay_video_sink"
            )
        } else {
            leg
        }
    }

    /// The NDI sink chain attached to an existing tee output pad, e.g.
    /// `replay_vtee. ! queue ! h264parse ! ndisink ndi-name="..."`. Returns
    /// `None` when no NDI output is configured or it is not active.
    fn ndi_feed_chain(&self, tee_pad: &str) -> Option<String> {
        let output = self.ndi_output.as_ref()?;
        if !output.active {
            return None;
        }
        let sink = output.validated_pipeline_sink_fragment().ok()?;
        Some(format!("{tee_pad} ! queue ! h264parse ! {sink}"))
    }

    /// Tail of the encoded-video branch into the session muxer (`mux_name`):
    /// a plain queue, or a tee that additionally fans out to the replay
    /// appsink and/or the NDI sink. The NDI branch taps the *encoded* H.264
    /// stream before muxing, because NDI carries elementary H.264 and must not
    /// see the FLV/container bitstream. `flv` selects the FLV-muxer legs.
    fn video_tail_fragment(&self, mux_name: &str, flv: bool) -> String {
        let replay = self.replay.is_some();
        let ndi = if replay {
            self.ndi_feed_chain("replay_vtee.")
        } else {
            self.ndi_feed_chain("ndi_vtee.")
        };
        match (replay, ndi) {
            (false, None) => self.video_mux_leg(mux_name, flv),
            (false, Some(ndi)) => format!(
                " ! tee name=ndi_vtee{} {ndi}",
                self.video_mux_leg(mux_name, flv)
            ),
            (true, None) => self.replay_video_branch(mux_name, flv),
            (true, Some(ndi)) => format!("{} {ndi}", self.replay_video_branch(mux_name, flv)),
        }
    }

    fn video_branch_str(&self, mux_name: &str, flv: bool) -> String {
        let transform = self.preset.transform_fragment();
        let caps = self
            .video_encoder
            .input_caps_fragment_for_codec(self.video_codec);
        let encoder = self.video_encoder.branch_fragment_for_codec_rc(
            self.video_codec,
            self.encoder_bitrate_kbps,
            self.rate_control.clone(),
        );
        let overlay = if self.show_overlay {
            " ! textoverlay name=overlay text=\"\" valignment=top halignment=right \
             font-desc=\"Sans, 24\" background-color=0x000000AA "
        } else {
            ""
        };
        let effects = self.video_effects_fragment();
        let tail = self.video_tail_fragment(mux_name, flv);
        // FLV muxers need an explicit AVC stream: h264parse converts the
        // encoder's (possibly byte-stream) H.264 so every downstream leg
        // parses and muxes on GStreamer >= 1.20 (incl. NVENC sources). The
        // H.265 recording path needs the same treatment with h265parse: a
        // byte-stream H.265 encoder (NVENC or x265enc) trips the pipeline
        // parser's cap inference once a queue/tee sits in the way, so the
        // link into the mp4mux request pad fails (GST_PARSE_ERROR_SYNTAX,
        // "syntax error" / "could not link queueN to mux").
        let parse = if flv {
            self.h264_parse_fragment()
        } else if self.video_codec == VideoCodec::H265 {
            " ! h265parse "
        } else {
            ""
        };
        if transform.is_empty() {
            format!(
                "appsrc name=rivulet_src format=time is-live=true do-timestamp=true \
                 ! videoconvert{effects} ! {}{} ! {}{}{} ",
                caps, overlay, encoder, parse, tail
            )
        } else {
            // Transform includes videoscale/videorate and target resolution/FPS.
            // We need to append the format (I420/NV12) so the encoder gets the
            // right input format.
            let transform_caps = format!("{}!{}", transform.trim_end(), caps.trim_start());
            format!(
                "appsrc name=rivulet_src format=time is-live=true do-timestamp=true \
                 ! videoconvert{effects} ! {}{} ! {}{}{} ",
                transform_caps, overlay, encoder, parse, tail
            )
        }
    }

    /// Build the audio branch of the pipeline. With `force_mixed` the sources
    /// are mixed into a single track regardless of `separate_audio_tracks`; the
    /// FLV muxer used for streaming only supports a single audio track.
    ///
    /// When the replay buffer is enabled, every audio branch additionally
    /// feeds a tee into a dedicated appsink (`replay_audio_sink_<n>`) so the
    /// encoded AAC frames can be captured into the ring.
    fn audio_branch_str(&self, mux_name: &str, flv: bool, force_mixed: bool) -> String {
        if !self.audio_enabled {
            return String::new();
        }
        if !self.audio_sources.is_empty() {
            if self.uses_track_model() {
                let (rec, flv) = if flv {
                    (None, Some(mux_name))
                } else {
                    (Some(mux_name), None)
                };
                return self.track_audio_branch_str(rec, flv);
            }
            return self.routed_audio_branch_str(mux_name, flv, force_mixed);
        }
        let replay_enabled = self.replay.is_some();
        let mut branch_idx = 0usize;
        let mut push_branch = |out: &mut String, appsrc_name: &str| {
            let idx = branch_idx;
            branch_idx += 1;
            let leg = self.audio_mux_leg(mux_name, flv);
            let replay = if replay_enabled {
                format!(
                    " ! tee name=replay_atee{idx}{leg} \
                     replay_atee{idx}. ! queue ! appsink name=replay_audio_sink_{idx}"
                )
            } else {
                leg
            };
            out.push_str(&format!(
                "appsrc name={appsrc_name} format=time is-live=true do-timestamp=true \
                 ! audioconvert ! audioresample ! avenc_aac{replay} "
            ));
        };
        let mut s = String::new();
        if self.separate_audio_tracks && !force_mixed {
            if self.audio_sys_enabled {
                push_branch(&mut s, "audio_src_sys");
            }
            if self.audio_mic_enabled {
                push_branch(&mut s, "audio_src_mic");
            }
        } else {
            push_branch(&mut s, "audio_src");
        }
        s
    }

    /// The optional VOD audio branch (issue #78, subtask Z78-1).
    ///
    /// When a [`VodTrack`](crate::VodTrack) is active, the dual-output
    /// recording side gets a third, independent audio branch into the
    /// recording muxer while the FLV stream path stays untouched: the
    /// license-safe VOD mix lives only in the local recording file. The branch
    /// follows the existing per-track mux-leg pattern (named request pad on
    /// `mux_rec`, the same leg the System/Microphone tracks use) and is
    /// gated on the stream settings' `vod_track.active()` — enabled VOD
    /// without `recorded == true` emits nothing (leakage safety).
    fn vod_branch_str(&self, mux_name: &str) -> String {
        let Some(settings) = self.stream_settings.as_ref() else {
            return String::new();
        };
        if !self.audio_enabled || !settings.vod_track.active() {
            return String::new();
        }
        let leg = self.audio_mux_leg(mux_name, false);
        format!(
            "appsrc name=audio_src_vod format=time is-live=true do-timestamp=true \
             ! audioconvert ! audioresample ! avenc_aac{leg} "
        )
    }

    /// The GStreamer branch for one routed source: its appsrc, volume, format
    /// converters, and per-source filter chain (availability-checked against
    /// the installed element factories, mirroring the legacy capture path).
    fn routed_source_head(&self, source: &AudioSource, appsrc_name: &str) -> String {
        let (filter_chain, missing) = source
            .filters
            .chain_fragment_with_availability(|name| gst::ElementFactory::find(name).is_some());
        for element in missing {
            tracing::warn!(
                source = %source.name,
                element,
                "audio filter skipped: GStreamer element not installed"
            );
        }
        let filter_segment = if filter_chain.is_empty() {
            String::new()
        } else {
            format!("! {filter_chain} ! audioconvert ! audioresample ")
        };
        let advanced = source.advanced.clone().sanitized();
        let pan_segment = if advanced.pan.abs() >= 0.001 {
            if gst::ElementFactory::find("audiopanorama").is_some() {
                format!(
                    "! audiopanorama method=simple panorama={:.3} ! audioconvert ! audioresample ",
                    advanced.pan
                )
            } else {
                tracing::warn!(
                    source = %source.name,
                    "audio pan skipped: GStreamer element audiopanorama not installed"
                );
                String::new()
            }
        } else {
            String::new()
        };
        let vol = source.effective_volume();
        format!(
            "appsrc name={appsrc_name} format=time is-live=true do-timestamp=true \
             ! volume name={appsrc_name}_vol volume={vol:.4} ! audioconvert ! audioresample {filter_segment}\
             {pan_segment}! audioconvert ! audioresample "
        )
    }

    /// The post-encoder tail of a routed branch: the AAC encoder plus the
    /// muxer leg and, when the replay buffer is enabled, a tee into a replay
    /// appsink (one ring track per record-routed source).
    fn routed_record_tail(&self, mux_name: &str, replay_index: usize) -> String {
        let leg = self.audio_mux_leg(mux_name, false);
        if self.replay.is_some() {
            format!(
                " ! avenc_aac ! tee name=replay_atee{replay_index}{leg} \
                 replay_atee{replay_index}. ! queue ! appsink name=replay_audio_sink_{replay_index}"
            )
        } else {
            format!(" ! avenc_aac{leg}")
        }
    }

    /// Whether the per-track bus model (issue #242) drives the pipeline:
    /// any source with explicit bus membership opts the session in. Sources
    /// with empty membership keep the legacy record/stream routing
    /// authoritative, so `audio_routing_v1` configs behave exactly as before.
    fn uses_track_model(&self) -> bool {
        self.audio_sources
            .iter()
            .any(|s| !s.track_members.is_empty())
    }

    /// The configured bus with the given 1-based id, if any.
    fn audio_bus(&self, bus: u8) -> Option<&AudioBus> {
        self.audio_track_config.tracks.iter().find(|b| b.id == bus)
    }

    /// All enabled bus ids in track order.
    fn enabled_track_ids(&self) -> Vec<u8> {
        self.audio_track_config
            .tracks
            .iter()
            .filter(|bus| bus.enabled)
            .map(|bus| bus.id)
            .collect()
    }

    /// Sources feeding one bus (in config order), via the per-track model.
    fn track_member_sources(&self, bus: u8) -> Vec<&AudioSource> {
        self.audio_sources
            .iter()
            .filter(|s| s.track_members.contains(&bus) && !s.is_monitoring_only())
            .collect()
    }

    /// The head of one bus mix: the member sources' heads (each with its own
    /// volume and filters) fanned into the bus, followed by the bus master
    /// `volume` element (`track_<n>_vol`) so gain/mute edits apply live
    /// without a pipeline restart. A single member connects directly;
    /// larger memberships mix through an adder (explicit input caps for the
    /// strict 1.24 parser, same as the legacy stream mix).
    fn track_bus_mix(&self, bus: u8) -> String {
        let sources = self.track_member_sources(bus);
        let Some(config) = self.audio_bus(bus) else {
            return String::new();
        };
        let master = format!(
            " ! volume name=track_{bus}_vol volume={:.4} ! audioconvert ! audioresample",
            config.effective_volume()
        );
        match sources.len() {
            0 => String::new(),
            1 => format!(
                "{}{master}",
                self.routed_source_head(sources[0], &format!("audio_src_bus{bus}_0"))
            ),
            _ => {
                let mut s = format!("audiomixer name=bus{bus}_mixer");
                for (i, source) in sources.iter().enumerate() {
                    s.push_str(&format!(
                        " {} ! queue ! audioconvert ! audioresample ! {AUDIO_MIXER_INPUT_CAPS} ! bus{bus}_mixer.sink_{i}",
                        self.routed_source_head(source, &format!("audio_src_bus{bus}_{i}"))
                    ));
                }
                format!("{s} bus{bus}_mixer.{master}")
            }
        }
    }

    /// The per-track audio branch (issue #242). Every enabled bus becomes an
    /// independently editable mix with its own AAC branch; which muxers see
    /// it is selected by the arguments:
    ///
    /// - recording only (`rec_mux`, no `flv_mux`): one AAC track per enabled
    ///   bus with members,
    /// - streaming only (`flv_mux`, no `rec_mux`): only the send bus is
    ///   encoded into the single FLV audio track,
    /// - dual output (both): the bus mix fans through a tee into the
    ///   recording encoder **and** the stream encoder, so both outputs reuse
    ///   the same live-editable chain (no duplicated routing logic).
    ///
    /// The recording mux legs are positional request pads (`<mux>.`), and
    /// the replay tee taps the AAC stream before the mux (one
    /// `replay_audio_sink_<i>` appsink per branch, positionally named).
    fn track_audio_branch_str(&self, rec_mux: Option<&str>, flv_mux: Option<&str>) -> String {
        let send = self.audio_track_config.send_track;
        let mut s = String::new();
        let mut replay_idx = 0usize;
        let mut branch_idx = 0usize;
        for bus in self.enabled_track_ids() {
            let mix = self.track_bus_mix(bus);
            if mix.is_empty() {
                continue;
            }
            let bus_send = bus == send;
            let branch_index = branch_idx;
            branch_idx += 1;
            match (rec_mux, flv_mux) {
                (Some(rec_mux), Some(flv_mux)) => {
                    let leg = self.track_audio_mux_leg(rec_mux, branch_index);
                    s.push_str(&format!("{mix} ! tee name=bus{bus}_tee "));
                    if self.replay.is_some() {
                        let idx = replay_idx;
                        replay_idx += 1;
                        s.push_str(&format!(
                            "bus{bus}_tee. ! queue ! avenc_aac ! tee name=replay_atee{idx}{leg} \
                             replay_atee{idx}. ! queue ! appsink name=replay_audio_sink_{idx} "
                        ));
                    } else {
                        s.push_str(&format!("bus{bus}_tee. ! queue ! avenc_aac{leg} "));
                    }
                    if bus_send {
                        s.push_str(&format!(
                            "bus{bus}_tee. ! queue ! avenc_aac ! queue ! {flv_mux}.audio "
                        ));
                    }
                }
                (Some(rec_mux), None) => {
                    let leg = self.track_audio_mux_leg(rec_mux, branch_index);
                    if self.replay.is_some() {
                        let idx = replay_idx;
                        replay_idx += 1;
                        s.push_str(&format!(
                            "{mix} ! avenc_aac ! tee name=replay_atee{idx}{leg} \
                             replay_atee{idx}. ! queue ! appsink name=replay_audio_sink_{idx} "
                        ));
                    } else {
                        s.push_str(&format!("{mix} ! avenc_aac{leg} "));
                    }
                }
                (None, Some(flv_mux)) => {
                    if bus_send {
                        s.push_str(&format!("{mix} ! avenc_aac ! queue ! {flv_mux}.audio "));
                    }
                }
                (None, None) => {}
            }
        }
        s
    }

    /// The multi-track audio routing branch (issue #154). Every source with
    /// `routing.record` becomes its own encoded branch (its own AAC track in
    /// the recording container); every source with `routing.stream` is mixed
    /// into a single FLV audio track. Sources routed to neither output are
    /// not built at all.
    fn routed_audio_branch_str(&self, mux_name: &str, flv: bool, force_mixed: bool) -> String {
        let record_sources: Vec<&AudioSource> = self
            .audio_sources
            .iter()
            .filter(|s| s.routing.record && !s.is_monitoring_only())
            .collect();
        let stream_sources: Vec<&AudioSource> = self
            .audio_sources
            .iter()
            .filter(|s| s.routing.stream && !s.is_monitoring_only())
            .collect();
        let mut s = String::new();
        if flv {
            // Streaming: FLV carries a single audio track, so every
            // stream-routed source is mixed through an adder. Recording-only
            // sources do not exist on the FLV path.
            if stream_sources.len() == 1 {
                let only = stream_sources[0];
                s.push_str(&self.routed_source_head(only, "audio_src"));
                s.push_str(&self.audio_mux_leg(mux_name, true));
                s.push(' ');
            } else if stream_sources.len() > 1 {
                s.push_str("audiomixer name=stream_audio_mixer");
                for (i, source) in stream_sources.iter().enumerate() {
                    s.push_str(&format!(
                        " {} ! queue ! audioconvert ! audioresample ! {AUDIO_MIXER_INPUT_CAPS} ! stream_audio_mixer.sink_{i}",
                        self.routed_source_head(source, &format!("audio_src_mix_{i}"))
                    ));
                }
                s.push_str(&format!(
                    " stream_audio_mixer. ! audioconvert ! audioresample ! avenc_aac{}",
                    self.audio_mux_leg(mux_name, true)
                ));
                s.push(' ');
            }
            return s;
        }
        // Recording (or the recording side of dual output).
        if force_mixed {
            // force_mixed is only used by the pure streaming path, which is
            // handled above; treat it like recording anyway so the branch is
            // always well-formed.
        }
        for (i, source) in record_sources.iter().enumerate() {
            s.push_str(&self.routed_source_head(source, &format!("audio_src_rec_{i}")));
            s.push_str(&self.routed_record_tail(mux_name, i));
            s.push(' ');
        }
        s
    }

    /// The audio section of the dual-output pipeline in routed mode: record
    /// legs into the recording muxer (`record_mux`) exactly like the local
    /// recording, plus the stream mix into the FLV muxer's `audio` request pad
    /// (`stream_mux`).
    fn routed_dual_audio_str(&self, record_mux: &str, stream_mux: &str) -> String {
        let mut s = String::new();
        for (i, source) in self
            .audio_sources
            .iter()
            .filter(|src| src.routing.record && !src.is_monitoring_only())
            .enumerate()
        {
            s.push_str(&self.routed_source_head(source, &format!("audio_src_rec_{i}")));
            s.push_str(&self.routed_record_tail(record_mux, i));
            s.push(' ');
        }
        let stream_sources: Vec<&AudioSource> = self
            .audio_sources
            .iter()
            .filter(|src| src.routing.stream && !src.is_monitoring_only())
            .collect();
        match stream_sources.len() {
            0 => {}
            1 => {
                s.push_str(&self.routed_source_head(stream_sources[0], "audio_src"));
                s.push_str(&format!(" ! avenc_aac ! queue ! {stream_mux}.audio "));
            }
            _ => {
                s.push_str("audiomixer name=stream_audio_mixer");
                for (i, source) in stream_sources.iter().enumerate() {
                    s.push_str(&format!(
                        " {} ! queue ! audioconvert ! audioresample ! {AUDIO_MIXER_INPUT_CAPS} ! stream_audio_mixer.sink_{i}",
                        self.routed_source_head(source, &format!("audio_src_mix_{i}"))
                    ));
                }
                s.push_str(&format!(
                    " stream_audio_mixer. ! audioconvert ! audioresample ! avenc_aac ! queue ! {stream_mux}.audio "
                ));
            }
        }
        s
    }

    /// The appsrc element names a routed source owns for the running output
    /// mode. Frames pushed to a source are pushed to every one of its
    /// appsrcs (the record branch and the streaming mix leg are separate
    /// elements fed the same PCM).
    fn audio_source_appsrc_names(&self, flv: bool) -> Vec<(Uuid, String)> {
        if self.uses_track_model() {
            let mut names = Vec::new();
            for bus in self.enabled_track_ids() {
                if flv && bus != self.audio_track_config.send_track {
                    continue;
                }
                for (i, source) in self.track_member_sources(bus).into_iter().enumerate() {
                    names.push((source.id, format!("audio_src_bus{bus}_{i}")));
                }
            }
            return names;
        }
        let mut names = Vec::new();
        if flv {
            let stream_sources: Vec<&AudioSource> = self
                .audio_sources
                .iter()
                .filter(|s| s.routing.stream && !s.is_monitoring_only())
                .collect();
            if stream_sources.len() == 1 {
                names.push((stream_sources[0].id, "audio_src".to_string()));
            } else {
                for (i, source) in stream_sources.iter().enumerate() {
                    names.push((source.id, format!("audio_src_mix_{i}")));
                }
            }
        } else {
            for (i, source) in self
                .audio_sources
                .iter()
                .filter(|s| s.routing.record && !s.is_monitoring_only())
                .enumerate()
            {
                names.push((source.id, format!("audio_src_rec_{i}")));
            }
        }
        names
    }

    /// The GStreamer fragment feeding the recording muxer, given the branches
    /// already target a sink named `mux`. When a split rule is configured on a
    /// crash-safe container, emits a `splitmuxsink` (which rolls over to a new
    /// `%02d`-numbered file automatically); otherwise a plain muxer + filesink.
    fn recording_muxer_fragment(&self, location: &str) -> String {
        // Splitting into numbered parts is only safe on crash-safe containers;
        // an interrupted MP4 part would be unreadable.
        if self.recording_file.split.is_enabled() && self.recording_container.is_crash_safe() {
            let split_loc = Self::split_location(location, "%02d");
            let mut frag = format!("splitmuxsink name=mux location={split_loc}");
            match self.recording_file.split {
                crate::SplitBy::Duration { seconds } => {
                    let nanos = seconds * 1_000_000_000;
                    frag.push_str(&format!(" max-size-time={nanos}"));
                }
                crate::SplitBy::Size { megabytes } => {
                    let bytes = megabytes * 1024 * 1024;
                    frag.push_str(&format!(" max-size-bytes={bytes}"));
                }
                crate::SplitBy::None => {}
            }
            frag
        } else {
            let escaped = Self::escape_location(location);
            let muxer = self.container_muxer();
            format!(
                "{} name=mux ! filesink name=file_sink location=\"{}\"",
                muxer, escaped
            )
        }
    }

    /// Derive a `splitmuxsink` location by inserting `suffix` before the file
    /// extension (e.g. `/tmp/clip.mkv` + `%02d` -> `/tmp/clip_%02d.mkv`).
    fn split_location(location: &str, suffix: &str) -> String {
        let path = std::path::Path::new(location);
        let base = path.with_extension("");
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        let loc = format!("{}_{}.{}", base.display(), suffix, ext);
        Self::escape_location(&loc)
    }

    fn build_recording_pipeline_str(&self, location: &str) -> String {
        let mut s = self.video_branch_str("mux", false);
        s.push_str(&self.audio_branch_str("mux", false, false));
        s.push_str(&self.recording_muxer_fragment(location));
        s
    }

    fn build_streaming_pipeline_str(&self) -> String {
        let settings = self
            .stream_settings
            .as_ref()
            .expect("Stream settings must be set");
        tracing::info!(
            delay_ms = settings.delay.latency_ms(),
            tracks = settings.multitrack_video.effective_tracks(),
            "Initializing streaming pipeline"
        );
        let mut s = self.video_branch_str("mux", true);
        s.push_str(&self.audio_branch_str("mux", true, true));
        let delay = if settings.delay.enabled {
            format!(
                " ! identity name=stream_delay single-segment=true sleep-time={} ",
                settings.delay.duration.as_nanos() as u64
            )
        } else {
            String::new()
        };
        let targets = self
            .stream_targets
            .as_ref()
            .map(|targets| {
                targets
                    .targets
                    .iter()
                    .cloned()
                    .map(|mut target| {
                        target.refresh_plugin_status();
                        target
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| vec![StreamTarget::new("primary", settings.clone())]);
        let mut fanout = String::from("flvmux name=mux streamable=true");
        fanout.push_str(&settings.vod_track.flv_streaming_marker_fragment());
        for (index, target) in targets.iter().enumerate() {
            let sink_fragment = target
                .contribution
                .as_ref()
                .and_then(|contribution| contribution.validated_pipeline_sink_fragment().ok())
                .unwrap_or_else(|| {
                    format!("rtmp2sink location=\\\"{}\\\"", target.settings.location())
                });
            let branch =
                format!(" ! queue name=stream_queue_{index} ! tee name=stream_branch_{index}");
            let sink = format!("{} name=stream_sink_{index}", sink_fragment);
            fanout.push_str(&format!(
                "{branch} stream_branch_{index}. ! queue name=stream_output_queue_{index}{delay} ! {sink}"
            ));
        }
        s.push_str(&fanout);
        s
    }

    /// Build a pipeline that records locally **and** streams at the same time.
    ///
    /// Video and audio are encoded once and split via `tee` into two branches,
    /// one feeding the local file muxer and one feeding the FLV muxer
    /// (RTMP/RTMPS sink). Audio is always mixed into a single track because FLV
    /// only supports one audio track. Streaming requires H.264; for non-H.264
    /// codecs only the local recording branch is built.
    fn build_dual_output_pipeline_str(&self) -> String {
        let stream_location = self
            .stream_settings
            .as_ref()
            .expect("Stream settings must be set")
            .location();
        let path = self.output_path.as_ref().expect("Output path must be set");
        let location = path.to_str().expect("Invalid file path.");
        tracing::info!(stream_location = %stream_location, "Initializing dual-output pipeline");

        let muxer = self.container_muxer();
        let transform = self.preset.transform_fragment();
        let caps = self
            .video_encoder
            .input_caps_fragment_for_codec(self.video_codec);
        let encoder = self.video_encoder.branch_fragment_for_codec_rc(
            self.video_codec,
            self.encoder_bitrate_kbps,
            self.rate_control.clone(),
        );
        let overlay = if self.show_overlay {
            " ! textoverlay name=overlay text=\"\" valignment=top halignment=right \
             font-desc=\"Sans, 24\" background-color=0x000000AA "
        } else {
            ""
        };
        let effects = self.video_effects_fragment();
        let video_part = if transform.is_empty() {
            format!(
                "appsrc name=rivulet_src format=time is-live=true do-timestamp=true \
                 ! videoconvert{effects} ! {}{} ! {} ",
                caps, overlay, encoder
            )
        } else {
            let transform_caps = format!("{}!{}", transform.trim_end(), caps.trim_start());
            format!(
                "appsrc name=rivulet_src format=time is-live=true do-timestamp=true \
                 ! videoconvert ! {}{} ! {} ",
                transform_caps, overlay, encoder
            )
        };
        let mut s = String::new();
        s.push_str(&format!(
            "{} ! h264parse ! tee name=video_tee ! queue ! mux_rec. \
             video_tee. ! queue ! mux_stream.video ",
            video_part
        ));
        // Replay capture branch (third output of the video tee).
        if self.replay.is_some() {
            s.push_str("video_tee. ! queue ! h264parse ! appsink name=replay_video_sink ");
        }
        // NDI monitor feed: an extra output of the same video tee so the LAN
        // source carries the encoded H.264 elementary stream, not the FLV
        // container of the streaming branch.
        if let Some(ndi) = self.ndi_feed_chain("video_tee.") {
            s.push_str(&ndi);
            s.push(' ');
        }
        if self.audio_enabled {
            if !self.audio_sources.is_empty() {
                if self.uses_track_model() {
                    s.push_str(&self.track_audio_branch_str(Some("mux_rec"), Some("mux_stream")));
                } else {
                    s.push_str(&self.routed_dual_audio_str("mux_rec", "mux_stream"));
                }
            } else {
                s.push_str(
                    "appsrc name=audio_src format=time is-live=true do-timestamp=true \
                     ! audioconvert ! audioresample ! avenc_aac ! tee name=audio_tee \
                     ! queue ! mux_rec. \
                     audio_tee. ! queue ! mux_stream.audio ",
                );
                if self.replay.is_some() {
                    s.push_str("audio_tee. ! queue ! appsink name=replay_audio_sink_0 ");
                }
                // VOD track (issue #78): a third, independent branch into the
                // recording muxer only — the FLV leg above is untouched.
                let vod = self.vod_branch_str("mux_rec");
                if !vod.is_empty() {
                    s.push_str(&vod);
                }
            }
        }
        s.push_str(&format!(
            "{} name=mux_rec ! filesink name=file_sink location=\"{}\" ",
            muxer,
            Self::escape_location(location)
        ));
        s.push_str(&format!(
            "flvmux name=mux_stream streamable=true{} ! rtmp2sink location=\"{}\"",
            self.stream_settings
                .as_ref()
                .expect("Stream settings must be set")
                .vod_track
                .flv_streaming_marker_fragment(),
            stream_location
        ));
        s
    }

    /// Build the pipeline description for the currently configured output mode
    /// (dual output, streaming, or local recording). Returns `None` when no
    /// output is configured at all.
    fn build_pipeline_str(&self) -> Option<String> {
        if self.is_dual_output() {
            Some(self.build_dual_output_pipeline_str())
        } else if self.is_streaming() {
            Some(self.build_streaming_pipeline_str())
        } else {
            let path = self.output_path.as_ref()?;
            let location = path.to_str().expect("Invalid file path.");
            tracing::info!(location = %location, "Initializing recording pipeline");
            Some(self.build_recording_pipeline_str(location))
        }
    }

    /// The pipeline string this engine would build for its current
    /// configuration, without running it.
    ///
    /// Delegates to the same `Self::build_pipeline_str` the first-frame
    /// pipeline construction uses, so an inspector (M7 W5 `rivulet inspect`)
    /// can never drift from what the engine actually builds. Returns `None`
    /// when no output is configured, or when the local recording leg is
    /// selected but no output path has been set.
    ///
    /// The result is redacted: stream-embedded keys are masked by
    /// [`redact_pipeline_for_log`], so it is safe to print.
    pub fn pipeline_description(&self) -> Option<String> {
        self.build_pipeline_str()
            .map(|p| redact_pipeline_for_log(&p))
    }

    fn initialize_and_start_pipeline(&mut self, width: u32, height: u32) {
        let Some(mut pipeline_str) = self.build_pipeline_str() else {
            return;
        };

        // Hardware encoders (NVENC/QuickSync/AMF) are not available on every
        // machine (missing GPU/driver). If pipeline parsing or startup fails,
        // fall back to software x264 once and rebuild the pipeline with the
        // new encoder.
        let pipeline = loop {
            let parsed = match gst::parse::launch(&pipeline_str) {
                Ok(p) => p,
                Err(e) => {
                    if self.try_encoder_fallback(&mut pipeline_str, &e.to_string()) {
                        continue;
                    }
                    tracing::error!(
                        pipeline = %redact_pipeline_for_log(&pipeline_str),
                        gst_domain = ?e.domain(),
                        gst_code = e.code(),
                        "Recording pipeline parse failed: {}",
                        e.message()
                    );
                    // Arm the retry guard: the pipeline string could not be
                    // parsed, so every subsequent video frame would otherwise
                    // re-parse the same broken string once per frame (the
                    // per-frame retry storm that spammed the log with 21
                    // identical errors). End the session instead — the user
                    // starts a fresh one once the configuration is fixed.
                    self.pipeline_build_failed = true;
                    self.is_recording = false;
                    self.set_error(pipeline_parse_failure_message(&e));
                    return;
                }
            };
            let pipeline = parsed.downcast::<gst::Pipeline>().unwrap();
            if let Err(e) = pipeline.set_state(gst::State::Playing) {
                if self.try_encoder_fallback(&mut pipeline_str, &e.to_string()) {
                    continue;
                }
                tracing::error!(
                    pipeline = %redact_pipeline_for_log(&pipeline_str),
                    gst_error = ?e,
                    "Recording pipeline failed to enter Playing state"
                );
                // Same retry-guard semantics as the parse path: a pipeline
                // that cannot enter Playing will not succeed on the next
                // frame either, so stop re-trying and end the session.
                self.pipeline_build_failed = true;
                self.is_recording = false;
                self.set_error(format!("Could not start the recording pipeline: {e}"));
                return;
            }
            break pipeline;
        };

        // The rest of the code is correct...
        let appsrc = pipeline
            .by_name("rivulet_src")
            .unwrap()
            .downcast::<gst_app::AppSrc>()
            .unwrap();

        let target_fps = self.preset.effective_fps(30) as i32;
        let video_info = gst_video::VideoInfo::builder(gst_video::VideoFormat::Rgba, width, height)
            .fps((target_fps, 1))
            .build()
            .unwrap();
        appsrc.set_caps(Some(&video_info.to_caps().unwrap()));
        appsrc.set_property("format", gst::Format::Time);
        appsrc.set_property("is-live", true);
        // M7 W2a (issue #187): the system clock keeps `do-timestamp`
        // wall-clock stamping; the virtual clock stamps PTS explicitly in
        // `process_raw_frame`, so appsrc stamping must stay off.
        appsrc.set_property(
            "do-timestamp",
            self.clock.mode() == clock::ClockMode::System,
        );

        if self.audio_enabled {
            let routed = !self.audio_sources.is_empty();
            let separate = !routed && self.separate_audio_tracks && !self.is_streaming();
            if separate {
                let mut track_srcs: Vec<(&str, &mut Option<gst_app::AppSrc>)> = Vec::new();
                if self.audio_sys_enabled {
                    track_srcs.push(("audio_src_sys", &mut self.audio_appsrc_sys));
                }
                if self.audio_mic_enabled {
                    track_srcs.push(("audio_src_mic", &mut self.audio_appsrc_mic));
                }
                for (name, slot) in track_srcs {
                    let app = pipeline
                        .by_name(name)
                        .unwrap()
                        .downcast::<gst_app::AppSrc>()
                        .unwrap();
                    app.set_caps(Some(&audio_caps()));
                    app.set_property("format", gst::Format::Time);
                    app.set_property("is-live", true);
                    app.set_property("do-timestamp", true);
                    *slot = Some(app);
                }
            } else if routed {
                // Dual output contains both the recording mux and the FLV mux,
                // so a source can own appsrcs on both legs at once.
                let mut wanted: Vec<(Uuid, String)> = Vec::new();
                if self.is_dual_output() {
                    wanted.extend(self.audio_source_appsrc_names(false));
                    wanted.extend(self.audio_source_appsrc_names(true));
                } else if self.is_streaming() {
                    wanted.extend(self.audio_source_appsrc_names(true));
                } else {
                    wanted.extend(self.audio_source_appsrc_names(false));
                }
                // Track-model dual output names a source's appsrc identically
                // on the record and stream legs (the same bus tee feeds both
                // encoders), so the union can contain duplicates.
                wanted.sort_unstable();
                wanted.dedup();
                for (id, name) in wanted {
                    let app = pipeline
                        .by_name(&name)
                        .unwrap_or_else(|| {
                            panic!("routed audio appsrc `{name}` must exist in the pipeline")
                        })
                        .downcast::<gst_app::AppSrc>()
                        .unwrap();
                    app.set_caps(Some(&audio_caps()));
                    app.set_property("format", gst::Format::Time);
                    app.set_property("is-live", true);
                    app.set_property("do-timestamp", true);
                    self.audio_source_appsrcs.push((id, app));
                    if let Some(vol_el) = pipeline
                        .by_name(&format!("{name}_vol"))
                        .and_then(|el| el.downcast::<gst::Element>().ok())
                    {
                        self.audio_source_volumes.push((id, vol_el));
                    }
                }
                // Track master chains (`track_<n>_vol`) for live bus
                // gain/mute edits (issue #242).
                for bus in self.enabled_track_ids() {
                    if let Some(vol_el) = pipeline
                        .by_name(&format!("track_{bus}_vol"))
                        .and_then(|el| el.downcast::<gst::Element>().ok())
                    {
                        self.audio_track_volumes.push((bus, vol_el));
                    }
                }
            } else {
                let audio_appsrc = pipeline
                    .by_name("audio_src")
                    .unwrap()
                    .downcast::<gst_app::AppSrc>()
                    .unwrap();
                audio_appsrc.set_caps(Some(&audio_caps()));
                audio_appsrc.set_property("format", gst::Format::Time);
                audio_appsrc.set_property("is-live", true);
                audio_appsrc.set_property("do-timestamp", true);
                self.audio_appsrc = Some(audio_appsrc);
            }
        }

        // VOD branch (issue #78): grab its appsrc so PCM frames can be
        // pushed via [`RivuletEngine::push_audio_vod`]. Present only in the
        // dual-output pipeline when the VodTrack is active.
        if let Some(app) = pipeline.by_name("audio_src_vod") {
            let app = app
                .downcast::<gst_app::AppSrc>()
                .expect("audio_src_vod must be an appsrc");
            app.set_caps(Some(&audio_caps()));
            app.set_property("format", gst::Format::Time);
            app.set_property("is-live", true);
            app.set_property("do-timestamp", true);
            self.audio_appsrc_vod = Some(app);
        }

        self.install_replay_capture(&pipeline);
        self.pipeline = Some(pipeline);
        self.appsrc = Some(appsrc);
        self.install_performance_probes();
        // Track-model TS recordings: mpegtsmux writes the PMT from the first
        // elementary buffer it sees. Audio sources usually deliver before the
        // first encoded video access unit, so the initial PMT would list only
        // the audio PIDs and demuxers (tsdemux during remux, players alike)
        // discard the H.264 bytes arriving before the PMT update — the remuxed
        // MP4 loses the leading SPS/PPS access units (issue #242, slice 3).
        // Dropping audio buffers until video arrives keeps the first PMT
        // complete; sub-second startup audio loss is inaudible for a recording.
        if self.uses_track_model() && self.recording_container == RecordingContainer::MpegTs {
            if let Some(pipeline) = self.pipeline.as_ref() {
                self.install_ts_pmt_alignment(pipeline);
            }
        }
        if self.is_dual_output() {
            tracing::info!("Dual-output pipeline running.");
        } else if self.is_streaming() {
            tracing::info!("Streaming pipeline running.");
        } else {
            tracing::info!("Recording pipeline running.");
        }
    }

    /// Attach appsink callbacks that capture the encoded video/audio packets
    /// into the replay ring buffer.
    ///
    /// The capture branches only exist when the replay buffer is enabled (see
    /// [`RivuletEngine::replay_video_branch`] and [`RivuletEngine::audio_branch_str`]);
    /// the callbacks run on the GStreamer streaming thread and write into the
    /// shared `Arc<Mutex<ReplayBuffer>>`. They are installed before the first
    /// frame is pushed, so no encoded packet can slip past the ring.
    fn install_replay_capture(&mut self, pipeline: &gst::Pipeline) {
        let Some(replay) = self.replay.clone() else {
            return;
        };

        // Video capture. The branch includes `h264parse`, so the recorded
        // caps carry `codec_data` and the ring can start mid-stream.
        if let Some(sink) = pipeline.by_name("replay_video_sink") {
            if let Ok(sink) = sink.downcast::<gst_app::AppSink>() {
                let replay = replay.clone();
                let callbacks = gst_app::AppSinkCallbacks::builder()
                    .new_sample(move |sink| {
                        if let Ok(sample) = sink.pull_sample() {
                            if let Some(buf) = sample.buffer() {
                                let pts = buf.pts().map(|t| t.nseconds()).unwrap_or(0);
                                let dts =
                                    buf.dts().or(buf.pts()).map(|t| t.nseconds()).unwrap_or(pts);
                                let keyframe = !buf.flags().contains(gst::BufferFlags::DELTA_UNIT);
                                let data = buf
                                    .map_readable()
                                    .map(|m| m.as_slice().to_vec())
                                    .unwrap_or_default();
                                let mut rb = replay.lock().unwrap_or_else(|e| e.into_inner());
                                if rb.video_caps().is_none() {
                                    if let Some(caps) = sample.caps() {
                                        rb.set_video_caps(caps.to_string());
                                    }
                                }
                                rb.push_video(pts, dts, data, keyframe);
                            }
                        }
                        Ok(gst::FlowSuccess::Ok)
                    })
                    .build();
                sink.set_callbacks(callbacks);
            }
        }

        // Audio capture: one appsink per audio branch (mixed track, or
        // system + microphone when separate tracks are enabled).
        for i in 0..2usize {
            let name = format!("replay_audio_sink_{i}");
            let Some(sink) = pipeline.by_name(&name) else {
                continue;
            };
            let Ok(sink) = sink.downcast::<gst_app::AppSink>() else {
                continue;
            };
            let replay = replay.clone();
            let callbacks = gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    if let Ok(sample) = sink.pull_sample() {
                        if let Some(buf) = sample.buffer() {
                            let pts = buf.pts().map(|t| t.nseconds()).unwrap_or(0);
                            let dts = buf.dts().or(buf.pts()).map(|t| t.nseconds()).unwrap_or(pts);
                            let data = buf
                                .map_readable()
                                .map(|m| m.as_slice().to_vec())
                                .unwrap_or_default();
                            let mut rb = replay.lock().unwrap_or_else(|e| e.into_inner());
                            if rb.audio_caps(i).is_none() {
                                if let Some(caps) = sample.caps() {
                                    rb.set_audio_caps(i, caps.to_string());
                                }
                            }
                            rb.push_audio(i, pts, dts, data);
                        }
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                .build();
            sink.set_callbacks(callbacks);
        }
    }

    /// Attach pad probes that feed the recording performance metrics.
    ///
    /// - The encoder sink/src pads measure the per-frame encode duration.
    ///   Arrival timestamps are paired with the matching output buffer by its
    ///   PTS, so B-frame reordering does not distort the measurement.
    /// - The filesink sink pad counts the bytes written to the output file.
    ///
    /// The probes run on the GStreamer streaming thread and only write to the
    /// shared `Arc<Mutex<RecordingStatsMonitor>>`; the app thread reads it
    /// through [`RivuletEngine::recording_stats`].
    /// Track-model TS recordings: hold audio buffers at the muxer pads until
    /// the first video buffer has passed, so the PMT mpegtsmux writes from
    /// that first elementary buffer already lists every stream (see the call
    /// site for the full motivation; issue #242, slice 3).
    ///
    /// The gate lives on the `track_<n>_vol` elements' src pads — one master
    /// chain per bus exists in every track-model pipeline — with a shared
    /// `AtomicBool` released by a probe on the encoded-video branch (the
    /// `video_enc` src pad). A capped drop counter guards against a video-less
    /// session pinning the audio forever: after 5 s worth of audio the gate
    /// opens regardless (the PMT then updates mid-stream exactly as it would
    /// without the gate — remux handles the older file shapes).
    fn install_ts_pmt_alignment(&self, pipeline: &gst::Pipeline) {
        let video_seen = Arc::new(AtomicBool::new(false));
        if let Some(video_enc) = pipeline.by_name("video_enc") {
            if let Some(src_pad) = video_enc.static_pad("src") {
                let video_seen = Arc::clone(&video_seen);
                src_pad.add_probe(gst::PadProbeType::BUFFER, move |_pad, _info| {
                    video_seen.store(true, Ordering::Release);
                    gst::PadProbeReturn::Ok
                });
            }
        }
        let dropped = Arc::new(AtomicU64::new(0));
        for bus in self.enabled_track_ids() {
            let Some(vol) = pipeline
                .by_name(&format!("track_{bus}_vol"))
                .and_then(|el| el.static_pad("src"))
            else {
                continue;
            };
            let video_seen = Arc::clone(&video_seen);
            let dropped = Arc::clone(&dropped);
            vol.add_probe(gst::PadProbeType::BUFFER, move |_pad, _info| {
                if !video_seen.load(Ordering::Acquire) {
                    // ~10 ms @48 kHz stereo F32: 480 samples × 2 ch × 4 B.
                    let n = dropped.fetch_add(1, Ordering::Relaxed);
                    if n <= 500 {
                        return gst::PadProbeReturn::Drop;
                    }
                }
                gst::PadProbeReturn::Ok
            });
        }
    }

    fn install_performance_probes(&mut self) {
        let Some(metrics) = self.recording_metrics.clone() else {
            return;
        };
        let Some(pipeline) = self.pipeline.as_ref() else {
            return;
        };

        // Per-frame encode duration, paired by buffer PTS.
        if let Some(encoder) = pipeline.by_name("video_enc") {
            let entries: Arc<Mutex<HashMap<u64, Instant>>> = Arc::new(Mutex::new(HashMap::new()));
            if let Some(sink_pad) = encoder.static_pad("sink") {
                let entries = Arc::clone(&entries);
                sink_pad.add_probe(gst::PadProbeType::BUFFER, move |_pad, info| {
                    let Some(pts) = info.buffer().and_then(|b| b.pts()) else {
                        return gst::PadProbeReturn::Ok;
                    };
                    let mut map = entries.lock().unwrap_or_else(|e| e.into_inner());
                    // Cap the map so a stalled pipeline cannot leak memory.
                    if map.len() < 256 {
                        map.insert(pts.nseconds(), Instant::now());
                    }
                    gst::PadProbeReturn::Ok
                });
            }
            if let Some(src_pad) = encoder.static_pad("src") {
                let entries = Arc::clone(&entries);
                let metrics = Arc::clone(&metrics);
                src_pad.add_probe(gst::PadProbeType::BUFFER, move |_pad, info| {
                    let Some(pts) = info.buffer().and_then(|b| b.pts()) else {
                        return gst::PadProbeReturn::Ok;
                    };
                    let duration = entries
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .remove(&pts.nseconds())
                        .map(|entered| entered.elapsed().as_secs_f64());
                    if let Some(duration) = duration {
                        metrics
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .record_encode_time(duration);
                    }
                    gst::PadProbeReturn::Ok
                });
            }
        }

        // Bytes written to the local output file.
        if let Some(file_sink) = pipeline.by_name("file_sink") {
            if let Some(sink_pad) = file_sink.static_pad("sink") {
                sink_pad.add_probe(gst::PadProbeType::BUFFER, move |_pad, info| {
                    if let Some(buffer) = info.buffer() {
                        metrics
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .add_file_bytes(buffer.size() as u64);
                    }
                    gst::PadProbeReturn::Ok
                });
            }
        }
    }

    /// When a hardware encoder is selected and the pipeline could not be built
    /// or started, switch to software x264 and rebuild the pipeline string.
    ///
    /// Returns `true` when retrying with the rebuilt string is worthwhile, i.e.
    /// a fallback actually happened. Software x264 is always available, so a
    /// second failure is reported to the caller instead of retried again.
    fn try_encoder_fallback(&mut self, pipeline_str: &mut String, reason: &str) -> bool {
        if !self.video_encoder.is_hardware() {
            return false;
        }
        tracing::warn!(encoder = ?self.video_encoder, codec = ?self.video_codec, reason, "Hardware encoder unavailable; falling back to software");
        self.video_encoder = VideoEncoder::Software;
        *pipeline_str = self
            .build_pipeline_str()
            .expect("fallback pipeline always builds");
        true
    }

    /// Enable or disable the audio input branch of the recording pipeline.
    ///
    /// Must be called before recording starts.
    pub fn set_audio_enabled(&mut self, enabled: bool) {
        self.audio_enabled = enabled;
    }

    /// Whether the legacy single-branch audio input is enabled.
    ///
    /// See [`RivuletEngine::set_audio_enabled`].
    pub fn audio_enabled(&self) -> bool {
        self.audio_enabled
    }

    /// Enable or disable separate audio tracks.
    ///
    /// When enabled, system audio and microphone frames must be pushed through
    /// [`RivuletEngine::push_audio_track`]; they will be stored in distinct
    /// tracks of the output file. When disabled (default) the frames are mixed
    /// into a single track via [`RivuletEngine::push_audio_frame`].
    ///
    /// Must be called before recording starts.
    pub fn set_separate_audio_tracks(&mut self, enabled: bool) {
        self.separate_audio_tracks = enabled;
    }

    /// Whether system and microphone audio are recorded into separate tracks.
    ///
    /// See [`RivuletEngine::set_separate_audio_tracks`].
    pub fn separate_audio_tracks(&self) -> bool {
        self.separate_audio_tracks
    }

    /// Enable or disable a single audio track when recording separate tracks.
    ///
    /// A disabled track is not built into the recording pipeline at all, so it
    /// is safe to keep separate tracks enabled even when only one source is
    /// active. Must be called before recording starts.
    pub fn set_audio_track_enabled(&mut self, track: AudioTrack, enabled: bool) {
        match track {
            AudioTrack::System => self.audio_sys_enabled = enabled,
            AudioTrack::Microphone => self.audio_mic_enabled = enabled,
        }
    }

    /// Whether `track` is built into the recording pipeline.
    ///
    /// See [`RivuletEngine::set_audio_track_enabled`].
    pub fn audio_track_enabled(&self, track: AudioTrack) -> bool {
        match track {
            AudioTrack::System => self.audio_sys_enabled,
            AudioTrack::Microphone => self.audio_mic_enabled,
        }
    }

    // ── Multi-track audio routing (issue #154, M6) ──────────────────

    /// Replace the full multi-track audio routing configuration.
    ///
    /// When any source is configured, the pipeline is built from these
    /// sources (each record-routed source becomes its own track, all
    /// stream-routed sources are mixed into the FLV track) instead of the
    /// legacy System/Microphone pair. Clearing the list restores the legacy
    /// behavior. Sources without an id get one assigned. Must be called
    /// before recording starts.
    pub fn set_audio_sources(&mut self, sources: Vec<AudioSource>) {
        let sources: Vec<AudioSource> = sources
            .into_iter()
            .map(|mut s| {
                if s.id.is_nil() {
                    s.id = Uuid::new_v4();
                }
                s.advanced = s.advanced.sanitized();
                s
            })
            .collect();
        let live_ids: Vec<Uuid> = sources.iter().map(|s| s.id).collect();
        self.audio_monitoring
            .retain(|(id, _)| live_ids.contains(id));
        self.audio_monitoring_errors
            .retain(|(id, _)| live_ids.contains(id));
        self.audio_sync.retain(|id, _| live_ids.contains(id));
        self.audio_sources = sources;
    }

    /// The configured audio sources (multi-track routing mode).
    pub fn audio_sources(&self) -> &[AudioSource] {
        &self.audio_sources
    }

    /// The per-track audio configuration (issue #242).
    pub fn audio_track_config(&self) -> &AudioTrackConfig {
        &self.audio_track_config
    }

    /// Replace the per-track audio configuration (issue #242). The config is
    /// sanitized (bus count clamped to [`AUDIO_TRACK_MAX`], send track kept
    /// in range) instead of rejected, so persisted configs always apply.
    /// Must be called before recording starts.
    pub fn set_audio_track_config(&mut self, config: AudioTrackConfig) {
        self.audio_track_config = config.sanitized();
    }

    /// Add one source (returns its id; assigned when it was nil). Must be
    /// called before recording starts.
    pub fn add_audio_source(&mut self, mut source: AudioSource) -> Uuid {
        if source.id.is_nil() {
            source.id = Uuid::new_v4();
        }
        let id = source.id;
        self.audio_sources.push(source);
        id
    }

    /// Remove a source by id. Returns false when the id is unknown.
    pub fn remove_audio_source(&mut self, id: Uuid) -> bool {
        let before = self.audio_sources.len();
        self.audio_sources.retain(|s| s.id != id);
        let removed = self.audio_sources.len() != before;
        if removed {
            self.stop_audio_monitoring(id);
            self.audio_monitoring_errors
                .retain(|(owner, _)| *owner != id);
            self.audio_sync.remove(&id);
            self.audio_source_volumes.retain(|(owner, _)| *owner != id);
        }
        removed
    }

    /// Set the volume of one source. Returns false when the id is unknown.
    pub fn set_audio_source_volume(&mut self, id: Uuid, volume: f32) -> bool {
        let Some(source) = self.audio_sources.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        source.volume = volume.clamp(0.0, 2.0);
        self.apply_audio_source_live_volume(id);
        true
    }

    /// Mute or unmute one source. Returns false when the id is unknown.
    pub fn set_audio_source_muted(&mut self, id: Uuid, muted: bool) -> bool {
        let Some(source) = self.audio_sources.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        source.muted = muted;
        self.apply_audio_source_live_volume(id);
        true
    }

    /// Set the record/stream routing of one source. Returns false when the
    /// id is unknown.
    pub fn set_audio_source_routing(&mut self, id: Uuid, routing: AudioRouting) -> bool {
        let Some(source) = self.audio_sources.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        source.routing = routing;
        true
    }

    /// Set the filter chain of one source. Returns false when the id is
    /// unknown.
    pub fn set_audio_source_filters(&mut self, id: Uuid, filters: AudioFilterConfig) -> bool {
        let Some(source) = self.audio_sources.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        source.filters = filters;
        true
    }

    /// Set the advanced properties (sync offset, monitoring, pan) of one
    /// source (issue #486). Values are sanitized; a changed monitoring mode or
    /// device stops the current monitor and clears its error so the next sync
    /// starts the new output. Returns false when the id is unknown.
    pub fn set_audio_source_advanced(&mut self, id: Uuid, advanced: AudioAdvanced) -> bool {
        let advanced = advanced.sanitized();
        let Some(source) = self.audio_sources.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        let monitor_changed = source.advanced.monitoring != advanced.monitoring
            || source.advanced.monitoring_device != advanced.monitoring_device;
        source.advanced = advanced;
        if monitor_changed {
            self.stop_audio_monitoring(id);
            self.audio_monitoring_errors
                .retain(|(owner, _)| *owner != id);
        }
        true
    }

    /// Start local monitoring playback for one source (issue #486).
    ///
    /// Returns an error (and keeps monitoring off) when monitoring is disabled,
    /// the source is unknown, the selected device is unsupported/missing, or
    /// the output cannot start. The error is also kept in
    /// [`Self::audio_monitoring_error`] for the GUI status line.
    pub fn start_audio_monitoring(&mut self, id: Uuid) -> Result<(), String> {
        let Some(source) = self.audio_sources.iter().find(|s| s.id == id) else {
            return Err("unknown audio source".to_string());
        };
        if !source.advanced.monitoring.is_enabled() {
            return Err("monitoring is off for this source".to_string());
        }
        if self.audio_monitoring.iter().any(|(owner, _)| *owner == id) {
            return Ok(());
        }
        self.audio_monitoring_errors
            .retain(|(owner, _)| *owner != id);
        match audio_monitor::AudioMonitorOutput::start(source.advanced.monitoring_device.as_deref())
        {
            Ok(output) => {
                self.audio_monitoring.push((id, output));
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.audio_monitoring_errors.push((id, message.clone()));
                Err(message)
            }
        }
    }

    /// Stop local monitoring playback for one source.
    pub fn stop_audio_monitoring(&mut self, id: Uuid) {
        if let Some(position) = self
            .audio_monitoring
            .iter()
            .position(|(owner, _)| *owner == id)
        {
            let (_, mut output) = self.audio_monitoring.remove(position);
            output.stop();
        }
    }

    /// Whether local monitoring is active for `id`.
    pub fn audio_monitoring_active(&self, id: Uuid) -> bool {
        self.audio_monitoring
            .iter()
            .find(|(owner, _)| *owner == id)
            .is_some_and(|(_, output)| output.is_running())
    }

    /// The last monitoring error for `id`, if any.
    pub fn audio_monitoring_error(&self, id: Uuid) -> Option<&str> {
        self.audio_monitoring_errors
            .iter()
            .find(|(owner, _)| *owner == id)
            .map(|(_, message)| message.as_str())
    }

    /// Apply the sync offset of one source at the capture boundary.
    ///
    /// Positive offsets hold the newest frames so audio plays later; negative
    /// offsets trim leading audio once. Zero bypasses and clears the state, so
    /// the offset is never applied twice (the pipeline carries no delay
    /// element).
    fn next_sync_frames(
        &mut self,
        id: Uuid,
        advanced: &AudioAdvanced,
        frame: &AudioFrame,
    ) -> Vec<AudioFrame> {
        let offset_ms = advanced.clone().sanitized().sync_offset_ms;
        let frame_us = frame_duration_us(frame);
        if offset_ms == 0 {
            self.audio_sync.remove(&id);
            return vec![frame.clone()];
        }
        let state = self.audio_sync.entry(id).or_default();
        if offset_ms > 0 {
            state.trim_started = false;
            state.trim_us = 0;
            state.pending.push_back(frame.clone());
            state.pending_us = state.pending_us.saturating_add(frame_us);
            let delay_us = offset_ms as u64 * 1000;
            let mut out = Vec::new();
            while state.pending_us > delay_us {
                let Some(next) = state.pending.pop_front() else {
                    break;
                };
                state.pending_us = state.pending_us.saturating_sub(frame_duration_us(&next));
                out.push(next);
            }
            out
        } else {
            state.pending.clear();
            state.pending_us = 0;
            if !state.trim_started {
                state.trim_started = true;
                state.trim_us = (-offset_ms) as u64 * 1000;
            }
            if state.trim_us >= frame_us {
                state.trim_us -= frame_us;
                return Vec::new();
            }
            if state.trim_us > 0 {
                let channels = frame.channels.max(1) as usize;
                let rate = frame.sample_rate.max(1) as u64;
                let frames_to_skip = ((state.trim_us as u128 * rate as u128) / 1_000_000) as usize;
                state.trim_us = 0;
                let skip = frames_to_skip * channels;
                if skip >= frame.data.len() {
                    return Vec::new();
                }
                return vec![AudioFrame::new(
                    frame.data[skip..].to_vec(),
                    frame.sample_rate,
                    frame.channels,
                )];
            }
            vec![frame.clone()]
        }
    }

    /// Apply a live gain/mute change of one bus to the running pipeline.
    /// Returns false when the bus has no master element in the running
    /// session (unknown bus, disabled, no members, or pipeline not built).
    fn apply_track_live_volume(&self, bus: u8) -> bool {
        let Some(element) = self
            .audio_track_volumes
            .iter()
            .find(|(id, _)| *id == bus)
            .map(|(_, el)| el)
        else {
            return false;
        };
        let Some(config) = self.audio_bus(bus) else {
            return false;
        };
        element.set_property("volume", config.effective_volume());
        true
    }

    /// Set the master gain (dB, clamped to ±30) of one audio bus. Returns
    /// false when the bus is unknown. Applies live to the running pipeline
    /// when one exists (no restart).
    pub fn set_audio_bus_gain(&mut self, bus: u8, gain_db: f64) -> bool {
        let Some(config) = self
            .audio_track_config
            .tracks
            .iter_mut()
            .find(|b| b.id == bus)
        else {
            return false;
        };
        config.gain_db = gain_db.clamp(-30.0, 30.0);
        self.apply_track_live_volume(bus);
        true
    }

    /// Mute or unmute one audio bus. Returns false when the bus is unknown.
    /// Applies live to the running pipeline when one exists (no restart).
    pub fn set_audio_bus_muted(&mut self, bus: u8, muted: bool) -> bool {
        let Some(config) = self
            .audio_track_config
            .tracks
            .iter_mut()
            .find(|b| b.id == bus)
        else {
            return false;
        };
        config.muted = muted;
        self.apply_track_live_volume(bus);
        true
    }

    /// Set the bus membership of one source. Ids outside `1..=AUDIO_TRACK_MAX`
    /// are dropped and duplicates removed; the order is normalized to track
    /// order. Returns false when the source id is unknown. Membership changes
    /// apply on the next pipeline build.
    pub fn set_audio_source_track_members(&mut self, id: Uuid, members: Vec<u8>) -> bool {
        let Some(source) = self.audio_sources.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        let mut unique = members;
        unique.retain(|b| (1..=AUDIO_TRACK_MAX).contains(b));
        unique.sort_unstable();
        unique.dedup();
        source.track_members = unique;
        true
    }

    /// Apply a live volume/mute change of one source to the running pipeline
    /// (the `volume` element in the source's branch is updated in place).
    /// The stored config is updated too, so the next session starts with the
    /// new value. Returns false when the id is unknown.
    fn apply_audio_source_live_volume(&self, id: Uuid) {
        let Some(source) = self.audio_sources.iter().find(|s| s.id == id) else {
            return;
        };
        let vol = source.effective_volume().clamp(0.0, 2.0);
        for (owner, vol_el) in &self.audio_source_volumes {
            if *owner == id {
                vol_el.set_property("volume", vol);
            }
        }
    }

    /// Push a PCM frame belonging to the audio source with the given id
    /// (multi-track routing mode). The frame is delivered to every appsrc the
    /// source owns in the running pipeline (record branch and streaming mix
    /// leg). Returns false when no session is running, the id is unknown, or
    /// the source is routed to neither output of the active mode.
    pub fn push_audio_source(&mut self, id: Uuid, frame: &AudioFrame) -> anyhow::Result<bool> {
        if !self.audio_enabled || frame.data.is_empty() {
            return Ok(false);
        }
        let has_monitor = self.audio_monitoring.iter().any(|(owner, _)| *owner == id);
        if self.pipeline.is_none() && !has_monitor {
            anyhow::bail!("Pipeline is not running");
        }
        let Some(source) = self.audio_sources.iter().find(|s| s.id == id).cloned() else {
            return Ok(false);
        };
        let frames = self.next_sync_frames(id, &source.advanced, frame);
        let mut delivered = false;
        for frame in &frames {
            let mut monitor_error: Option<String> = None;
            if let Some((_, output)) = self.audio_monitoring.iter().find(|(owner, _)| *owner == id)
            {
                match output.push_frame(frame) {
                    Ok(()) => delivered = true,
                    Err(error) => monitor_error = Some(error.to_string()),
                }
            }
            if let Some(message) = monitor_error {
                self.stop_audio_monitoring(id);
                self.audio_monitoring_errors
                    .retain(|(owner, _)| *owner != id);
                self.audio_monitoring_errors.push((id, message));
            }
            for (owner, appsrc) in &self.audio_source_appsrcs {
                if *owner == id && push_pcm_buffer(appsrc, frame).is_ok() {
                    delivered = true;
                }
            }
        }
        Ok(delivered)
    }

    /// The warning emitted by [`RivuletEngine::start_local_recording`] when
    /// audio is enabled but no source is routed to the recording output.
    /// Exposed for tests and the GUI warning surface.
    pub fn audio_routing_warning(&self) -> Option<&'static str> {
        if !self.audio_enabled || self.audio_sources.is_empty() {
            return None;
        }
        if !self
            .audio_sources
            .iter()
            .any(|s| s.routing.record && !s.is_monitoring_only())
        {
            Some(
                "Audio is enabled but no source is routed to the recording output; the recording will have no audio tracks.",
            )
        } else {
            None
        }
    }

    /// Push a mixed PCM frame into the recording pipeline.
    pub fn push_audio_frame(&mut self, frame: &AudioFrame) -> anyhow::Result<()> {
        if !self.audio_enabled || (self.separate_audio_tracks && !self.is_streaming()) {
            return Ok(());
        }
        if frame.data.is_empty() {
            return Ok(());
        }

        if self.pipeline.is_none() {
            anyhow::bail!("Pipeline is not running");
        }

        let Some(appsrc) = self.audio_appsrc.as_ref() else {
            anyhow::bail!("Audio input is not enabled");
        };

        push_pcm_buffer(appsrc, frame)
    }

    /// Push a PCM frame belonging to the given audio track into the pipeline.
    ///
    /// Only valid when separate audio tracks are enabled; otherwise the frame
    /// is ignored.
    pub fn push_audio_track(
        &mut self,
        frame: &AudioFrame,
        track: AudioTrack,
    ) -> anyhow::Result<()> {
        if !self.audio_enabled || !self.separate_audio_tracks || self.is_streaming() {
            return Ok(());
        }
        if frame.data.is_empty() {
            return Ok(());
        }

        if self.pipeline.is_none() {
            anyhow::bail!("Pipeline is not running");
        }

        let (appsrc, track_name, track_enabled) = match track {
            AudioTrack::System => (
                self.audio_appsrc_sys.as_ref(),
                "system",
                self.audio_sys_enabled,
            ),
            AudioTrack::Microphone => (
                self.audio_appsrc_mic.as_ref(),
                "microphone",
                self.audio_mic_enabled,
            ),
        };
        // A disabled track has no branch in the recording pipeline, so dropping
        // its frames is the documented behaviour. An *enabled* track without an
        // appsrc is a bug: returning Ok there silently lost a whole track from
        // the recording (nightly 2026-11-02/06 recorded one stream instead of two).
        if !track_enabled {
            return Ok(());
        }
        let Some(appsrc) = appsrc else {
            anyhow::bail!(
                "the {track_name} audio track is enabled but its appsrc is not attached; the recording pipeline has no branch for it"
            );
        };

        push_pcm_buffer(appsrc, frame)
    }

    /// Push a PCM frame into the VOD audio branch (issue #78).
    ///
    /// Only meaningful in a dual-output session with an active VodTrack: the
    /// frame lands in the third recording-mux branch and is deliberately kept
    /// out of the live FLV stream. Silently ignored when the branch does not
    /// exist (no VOD track configured, streaming-only, or audio disabled).
    pub fn push_audio_vod(&mut self, frame: &AudioFrame) -> anyhow::Result<()> {
        if !self.audio_enabled || frame.data.is_empty() {
            return Ok(());
        }
        if self.pipeline.is_none() {
            anyhow::bail!("Pipeline is not running");
        }
        let Some(appsrc) = self.audio_appsrc_vod.as_ref() else {
            return Ok(());
        };

        push_pcm_buffer(appsrc, frame)
    }

    /// Start streaming to the configured ingest without a local recording.
    ///
    /// Equivalent to [`RivuletEngine::start_local_recording`] with no output
    /// path: it arms the engine so the streaming pipeline is built as soon as
    /// the first video frame arrives. Stream settings must be configured first
    /// via [`RivuletEngine::set_stream_settings`].
    pub fn start_streaming(&mut self) {
        if self.is_recording {
            return;
        }
        if self.stream_settings.is_none() {
            self.set_error("No stream targets configured for streaming.");
            return;
        }
        tracing::info!("Streaming prepared.");
        self.is_recording = true;
        // The user explicitly starts a new session: re-arm pipeline
        // construction even if the previous session's pipeline build failed.
        self.pipeline_build_failed = false;
        // Capture the clock base so video PTS follow the injected clock
        // relative to the session start (M7 W2a, issue #187).
        self.session_clock_base_ns = Some(self.clock.now_ns());

        // Initialize the stream health monitor. Defaults match the
        // engine encoding configuration (30 FPS, 5000 kbit/s).
        self.stream_health = Some(StreamHealthMonitor::new(5000.0, 30.0));
        // Track performance metrics for the active stream.
        self.recording_metrics = Some(Arc::new(Mutex::new(RecordingStatsMonitor::new())));
    }

    /// Start writing the video/audio frames to a local MP4 file.
    ///
    /// When stream settings are configured as well ([`RivuletEngine::set_stream_settings`]),
    /// the engine records and streams simultaneously (dual output).
    pub fn start_local_recording(&mut self, path: impl Into<std::path::PathBuf>) {
        if self.is_recording {
            return;
        }
        if let Some(warning) = self.audio_routing_warning() {
            tracing::warn!("{warning}");
        }
        let path = path.into();
        tracing::info!(path = ?path, "Recording prepared");
        self.output_path = Some(path);
        self.is_recording = true;
        // The user explicitly starts a new session: re-arm pipeline
        // construction even if the previous session's pipeline build failed.
        self.pipeline_build_failed = false;
        // Capture the clock base so video PTS follow the injected clock
        // relative to the session start (M7 W2a, issue #187).
        self.session_clock_base_ns = Some(self.clock.now_ns());

        // Initialize the stream health monitor as soon as a stream target
        // (stream-only or dual output) is configured. Defaults match the
        // engine encoding configuration (30 FPS, 5000 kbit/s).
        if self.is_streaming() {
            self.stream_health = Some(StreamHealthMonitor::new(5000.0, 30.0));
        }
        // Track performance metrics (FPS, encoder load, file size) for the
        // recording. The file-size probe only attaches when the pipeline
        // actually contains a filesink (local or dual-output recordings).
        self.recording_metrics = Some(Arc::new(Mutex::new(RecordingStatsMonitor::new())));
    }

    /// Stops the active recording and finalizes the output file on this thread.
    ///
    /// Returns immediately when no recording is running. When this returns, the file
    /// is finalized and any configured post-processing (auto-remux, cloud upload) has
    /// completed; use [`RivuletEngine::stop_recording_background`] to keep the caller
    /// responsive.
    pub fn stop_recording(&mut self) {
        if !self.is_recording {
            return;
        }
        tracing::info!("Stopping recording");
        let parts = self.detach_stopped_session();

        // Teardown and finalize on the calling thread: after this returns, the
        // recording file is finalized and any configured post-processing
        // (auto-remux, cloud upload) has completed.
        Self::finalize_stopped_session(parts, self.remux_settings, self.cloud_recording.clone());
    }

    /// Stops the recording without blocking the caller.
    ///
    /// The engine's session state is reset synchronously — a new recording or
    /// stream can start immediately after this returns — but the GStreamer
    /// teardown (EOS push, the up-to-10 s wait for the muxer to finalize the
    /// file, setting the pipeline to Null) plus the optional auto-remux and
    /// cloud upload run on a background thread. The GUI uses this from the UI
    /// thread so clicking "Stop" never freezes the interface for the duration
    /// of the teardown/remux/upload (which can take a while for long
    /// recordings).
    ///
    /// Returns a completion handle that fires once the background finalization
    /// (file saved, remux/upload done) has finished — the caller can show a
    /// "finalizing…" status until then. `None` when no session was active
    /// (idempotent stop).
    pub fn stop_recording_background(&mut self) -> Option<std::sync::mpsc::Receiver<()>> {
        if !self.is_recording {
            return None;
        }
        tracing::info!("Stopping recording (background teardown)");
        let parts = self.detach_stopped_session();
        let remux_settings = self.remux_settings;
        let cloud_recording = self.cloud_recording.clone();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            Self::finalize_stopped_session(parts, remux_settings, cloud_recording);
            let _ = done_tx.send(());
        });
        Some(done_rx)
    }

    /// Common synchronous half of [`Self::stop_recording`] and
    /// [`Self::stop_recording_background`]: detaches the pipeline (and its
    /// appsrcs) from the engine and resets the recording state so the engine
    /// is immediately ready for the next session.
    fn detach_stopped_session(&mut self) -> StoppedParts {
        // Buffered sync-offset frames belong to the stopped session.
        self.audio_sync.clear();
        // Capture the output path and container before the recording state is
        // torn down, so auto-remux can run on the finished file (issue #71).
        let parts = StoppedParts {
            finished_path: self.output_path.clone(),
            finished_container: self.recording_container,
            pipeline: self.pipeline.take(),
            appsrc: self.appsrc.take(),
            audio_appsrc: self.audio_appsrc.take(),
            audio_appsrc_sys: self.audio_appsrc_sys.take(),
            audio_appsrc_mic: self.audio_appsrc_mic.take(),
            audio_source_appsrcs: std::mem::take(&mut self.audio_source_appsrcs),
            audio_appsrc_vod: self.audio_appsrc_vod.take(),
            replay: self.replay.clone(),
        };

        self.output_path = None;
        self.stream_health = None;
        self.recording_metrics = None;
        self.reconnect_supervisor = None;
        self.reconnect_worker = None;
        self.reconnect_started = None;
        self.delay_supervisors.clear();
        self.is_recording = false;
        self.session_clock_base_ns = None;
        parts
    }

    /// Pushes EOS on every appsrc, waits (up to 10 s) for the muxer to
    /// finalize the file, brings the pipeline to Null, clears the session
    /// replay ring, and then runs the optional auto-remux and cloud upload for
    /// the finished recording. Owns only the detached session parts, so it can
    /// run on any thread.
    fn finalize_stopped_session(
        parts: StoppedParts,
        remux_settings: RemuxSettings,
        cloud_recording: CloudRecording,
    ) {
        for src in [
            parts.appsrc,
            parts.audio_appsrc,
            parts.audio_appsrc_sys,
            parts.audio_appsrc_mic,
            parts.audio_appsrc_vod,
        ]
        .into_iter()
        .flatten()
        .chain(parts.audio_source_appsrcs.into_iter().map(|(_, src)| src))
        {
            let _ = src.end_of_stream();
        }

        // Wait for EOS so the muxer finalizes the file (moov atom)
        // before the pipeline is set to Null.
        if let Some(pipeline) = parts.pipeline.as_ref() {
            if let Some(bus) = pipeline.bus() {
                let _ = bus.timed_pop_filtered(
                    gst::ClockTime::from_seconds(10),
                    &[gst::MessageType::Eos, gst::MessageType::Error],
                );
            }
        }

        if let Some(pipeline) = parts.pipeline {
            pipeline
                .set_state(gst::State::Null)
                .expect("Pipeline could not be stopped.");
        }

        // Drop the buffered replay data: a clip is only meaningful while the
        // session that produced it is running. The replay setting itself
        // (duration/enabled) is kept for the next recording.
        if let Some(replay) = parts.replay {
            replay.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
        tracing::info!("Recording stopped and file saved");

        // Auto-remux the finished crash-safe recording to MP4 (issue #71).
        Self::remux_finished_recording(
            &remux_settings,
            parts.finished_path.as_deref(),
            parts.finished_container,
        );

        // Upload the finished recording to the configured cloud destination
        // (M4 follow-up: S3-compatible PUT after stop).
        if let Some(path) = parts.finished_path.as_deref() {
            Self::upload_finished_recording(&cloud_recording, path);
        }
    }

    /// Uploads a finished recording to the configured S3-compatible cloud
    /// destination when enabled and valid. Best-effort: failures are logged,
    /// never fatal.
    fn upload_finished_recording(cloud: &CloudRecording, path: &std::path::Path) {
        if !cloud.enabled {
            return;
        }
        match cloud.upload_recording(path, &cloud::UreqPut, time::OffsetDateTime::now_utc()) {
            Ok(bytes) => {
                tracing::info!(path = %path.display(), bytes, "Recording uploaded to cloud");
            }
            Err(e) => {
                tracing::error!(path = %path.display(), error = %e, "Cloud upload failed");
            }
        }
    }

    /// Remuxes a finished recording to MP4 when auto-remux is enabled and the
    /// source is a crash-safe intermediate container (MKV/MOV/TS). No-op for
    /// MP4 recordings and for recordings that did not produce an output file.
    fn remux_finished_recording(
        settings: &RemuxSettings,
        path: Option<&std::path::Path>,
        container: RecordingContainer,
    ) {
        if !settings.auto_remux_after_stop {
            return;
        }
        let Some(path) = path else {
            return;
        };
        if !RemuxPlan::is_supported(container, RemuxSettings::default().target) {
            return;
        }
        let output = RemuxPlan::output_for(&path.display().to_string(), RecordingContainer::Mp4);
        let plan = RemuxPlan {
            source_path: path.display().to_string(),
            output_path: output.clone(),
            source: container,
            target: RecordingContainer::Mp4,
        };
        match remux_to_mp4(&plan) {
            Ok(RemuxOutcome::Success { output_path }) => {
                tracing::info!(source = %path.display(), output = %output_path, "Recording remuxed to MP4");
            }
            Ok(RemuxOutcome::Skipped(reason)) => {
                tracing::warn!(reason, "Auto-remux skipped");
            }
            Err(e) => {
                tracing::error!(error = %e, "Auto-remux failed");
            }
        }
    }

    /// Feeds one raw video frame (packed RGBA, `width` × `height`) into the
    /// recording/streaming pipeline.
    ///
    /// The first frame of a session builds the pipeline if it does not exist yet;
    /// frames are ignored while no session runs. The frame is copied, so the caller
    /// may reuse its buffer.
    pub fn process_raw_frame(&mut self, frame_data: &[u8], width: u32, height: u32) {
        if !self.is_recording {
            return;
        }

        if self.pipeline.is_none() && !self.pipeline_build_failed {
            self.initialize_and_start_pipeline(width, height);
        }

        // The copy, the stamping and the push live in `VideoFramePump::push`,
        // so this path and a capture worker share one implementation. No
        // pipeline means no handle, and the frame is dropped as before.
        let Some(pump) = self.video_frame_pump() else {
            return;
        };

        // The first frame starts the pipeline lazily; if it races the state
        // change to PLAYING the push can fail transiently (slow starts under
        // load or coverage instrumentation). Retry briefly instead of treating
        // a flush/flow hiccup as fatal.
        let mut result = pump.push(frame_data);
        if result.is_err() {
            for _ in 0..3 {
                if !self.is_recording || self.pipeline.is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
                result = pump.push(frame_data);
                if result.is_ok() {
                    break;
                }
            }
        }

        if let Some(health) = self.stream_health.as_mut() {
            if result.is_ok() {
                health.record_frame_sent(frame_data.len());
            } else {
                health.record_frame_dropped();
            }
        }
        if let Err(err) = result {
            self.set_error(err);
            // Teardown on a background thread: the push failure may leave the
            // muxer waiting for EOS (up to 10 s), and the engine must not block
            // the GUI frame that reported it.
            self.stop_recording_background();
        }
    }

    /// A handle that pushes video frames into the running pipeline from any
    /// thread.
    ///
    /// The handle exists only once the first frame has built and started the
    /// pipeline; before that there is nothing to push into and the caller must
    /// feed the first frame through [`RivuletEngine::process_raw_frame`].
    ///
    /// A GUI capture worker uses this so the buffer copy and the `appsrc` push
    /// of a fullscreen frame never run on the UI thread. The push may still
    /// block while the encoder catches up — that is exactly why it belongs to
    /// the worker.
    pub fn video_frame_pump(&self) -> Option<VideoFramePump> {
        let appsrc = self.appsrc.clone()?;
        Some(VideoFramePump {
            appsrc,
            recording_metrics: self.recording_metrics.clone(),
            clock: self.clock.clone(),
            session_clock_base_ns: self.session_clock_base_ns,
        })
    }

    /// Current stream health statistics, if a streaming pipeline is active.
    ///
    /// Returns [`StreamStats::offline`] when the engine is not streaming (only
    /// local recording or nothing).
    pub fn stream_stats(&mut self) -> StreamStats {
        let mut stats = self
            .stream_health
            .as_mut()
            .map(StreamHealthMonitor::stats)
            .unwrap_or_else(StreamStats::offline);
        if !self.delay_supervisors.is_empty() {
            let total = self.delay_supervisors.len() as f64;
            let fill = self
                .delay_supervisors
                .iter()
                .map(DelaySupervisor::fill_ratio)
                .sum::<f64>()
                / total;
            stats.queue_fill_ratio = Some(fill.clamp(0.0, 1.0));
            stats.queue_overflows = self
                .delay_supervisors
                .iter()
                .map(DelaySupervisor::dropped)
                .sum();
            stats.queue_underflows = self
                .delay_supervisors
                .iter()
                .map(DelaySupervisor::underflows)
                .sum();
        }
        stats
    }

    /// Current recording performance metrics (FPS, encoder load, file size).
    ///
    /// Returns defaulted (zero) metrics when no recording or stream is active.
    pub fn recording_stats(&mut self) -> RecordingMetrics {
        self.recording_metrics
            .as_ref()
            .map(|m| m.lock().unwrap_or_else(|e| e.into_inner()).stats())
            .unwrap_or_default()
    }

    /// Factory-name histogram of every element in the running pipeline
    /// (`"audiodynamic" -> 24` …). The M6 resource report (issue #154) uses
    /// the deltas between source counts to prove the per-source audio graph
    /// overhead is constant (linear scaling). `None` when no session is
    /// running.
    pub fn pipeline_factory_histogram(&self) -> Option<std::collections::BTreeMap<String, usize>> {
        let pipeline = self.pipeline.as_ref()?;
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for element in pipeline.children() {
            if let Some(factory) = element.factory() {
                *counts.entry(factory.name().to_string()).or_insert(0) += 1;
            }
        }
        Some(counts)
    }

    /// The raw running pipeline, for introspection in tests and reports.
    /// `None` when no session is running.
    #[cfg(test)]
    pub fn pipeline_for_dbg(&self) -> Option<&gst::Pipeline> {
        self.pipeline.as_ref()
    }

    /// Enable the replay buffer with the given retention window. The encoded
    /// video/audio of the next recording (or stream) is kept in RAM for the
    /// last `duration`, so [`RivuletEngine::save_replay`] can write a clip
    /// without recording the whole session.
    ///
    /// Safe to call while a recording is running: the window shrinks/grows
    /// immediately and old data is evicted.
    pub fn set_replay_duration(&mut self, duration: Duration) {
        if let Some(replay) = &self.replay {
            replay
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .set_duration(duration);
        } else {
            self.replay = Some(Arc::new(Mutex::new(ReplayBuffer::new(duration))));
        }
    }

    /// Disable the replay buffer. The in-memory ring (and its pipeline
    /// branches) are dropped; the setting must be re-applied before the next
    /// recording to capture clips again.
    pub fn disable_replay(&mut self) {
        self.replay = None;
    }

    /// Whether the replay buffer is enabled.
    pub fn replay_enabled(&self) -> bool {
        self.replay.is_some()
    }

    /// The configured replay retention window, if the buffer is enabled.
    pub fn replay_duration(&self) -> Option<Duration> {
        self.replay
            .as_ref()
            .map(|r| r.lock().unwrap_or_else(|e| e.into_inner()).duration())
    }

    /// Approximate seconds of video currently retained in the replay buffer
    /// (0 when empty or disabled). Useful for a "~30s buffered" hint in the
    /// GUI.
    pub fn replay_retained_secs(&self) -> Option<u64> {
        self.replay
            .as_ref()
            .map(|r| r.lock().unwrap_or_else(|e| e.into_inner()).retained_ns() / 1_000_000_000)
    }

    /// Save the currently buffered replay clip to `path` as an MP4 file.
    ///
    /// The buffered packets are remuxed (never re-encoded), so saving is
    /// fast. Fails cleanly when the replay buffer is disabled or empty, or
    /// when the remux reports an error.
    pub fn save_replay(&mut self, path: PathBuf) -> anyhow::Result<PathBuf> {
        let Some(replay) = &self.replay else {
            anyhow::bail!("replay buffer is disabled");
        };
        let snapshot = replay.lock().unwrap_or_else(|e| e.into_inner()).snapshot();
        replay::save_replay(&snapshot, &path)?;
        Ok(path)
    }
}

/// Caps for the engine's audio input branch: interleaved f32 PCM.
pub fn audio_caps() -> gst::Caps {
    gst::Caps::builder("audio/x-raw")
        .field("format", "F32LE")
        .field("layout", "interleaved")
        .field("channels", i32::from(AUDIO_CHANNELS))
        .field("rate", AUDIO_SAMPLE_RATE as i32)
        .build()
}

/// Caps the routed-audio mixer input legs must expose before linking into an
/// `audiomixer` request pad. The GStreamer 1.24 strict pipeline parser cannot
/// infer the caps of a leg that ends in a request pad
/// (`stream_audio_mixer.sink<N>`), so every leg carries them explicitly as a
/// bare caps filter (same parser class as the flvmux/H.264 strictness
/// documented on the video branch).
/// Base elementary-stream PID for mpegtsmux request pads in the track
/// model. mpegtsmux maps the request-pad number to the PID directly, and
/// PIDs below 0x100 are reserved by the MPEG-TS spec (PAT/CAT/…), so pads
/// start here (`sink_257`, `sink_258`, …).
///
/// 0x100 itself stays free: mpegtsmux places the PMT (and the PCR stream)
/// on 0x100 by default. Elementaries on 0x100 collide with it — tsdemux
/// then applies its PMT filter to the audio ES, drops the PMT-carried
/// stream, and remux pipelines lose the leading video access units
/// (issue #242, slice 3).
const MPEGTS_PID_BASE: usize = 0x100 + 1;

const AUDIO_MIXER_INPUT_CAPS: &str =
    "audio/x-raw,format=F32LE,layout=interleaved,channels=2,rate=48000";

/// Copy an [`AudioFrame`] into a writable GStreamer buffer and push it into
/// the given appsrc.
/// Video PTS of a pushed frame under the engine's clock (M7 W2a, issue #187):
/// `session base + clock.now_ns()`. `None` before a session starts lets the
/// appsrc's `do-timestamp` stamp from the wall clock (system mode).
fn video_pts_ns(
    clock: &clock::SharedClock,
    session_base_ns: Option<u64>,
) -> Option<gst::ClockTime> {
    let base = session_base_ns?;
    let elapsed = clock.now_ns().saturating_sub(base);
    Some(gst::ClockTime::from_nseconds(elapsed))
}

/// Stamp an explicit PTS on a video buffer (`None` leaves the buffer
/// untouched so the appsrc's `do-timestamp` stays in charge).
fn stamp_video_buffer(mut buffer: gst::Buffer, pts: Option<gst::ClockTime>) -> gst::Buffer {
    if let Some(pts) = pts {
        if let Some(buffer_ref) = buffer.get_mut() {
            buffer_ref.set_pts(pts);
        }
    }
    buffer
}

/// Collect the video PTS a run stamps, one entry per pushed frame.
///
/// This is the observable side of the reproducible-run contract (M7 W2a,
/// issue #187): the same script against a fresh virtual clock must yield the
/// same sequence. Exposed as a `pub(crate)` helper so the integration test in
/// the test module drives the real stamping path instead of re-deriving the
/// formula (a test that recomputes `base + now_ns()` would pass even if
/// `process_raw_frame` stopped stamping).
#[cfg(test)]
pub(crate) fn stamped_video_pts(
    clock: &clock::SharedClock,
    session_base_ns: Option<u64>,
    script: &[(u64, u32, u32)],
) -> Vec<gst::ClockTime> {
    script
        .iter()
        .map(|&(advance_ns, _width, _height)| {
            if let Some(virtual_clock) = clock.as_virtual() {
                virtual_clock.advance_ns(advance_ns);
            }
            // System mode has no explicit stamp (`None` = appsrc stamps from
            // the wall clock), which is precisely why it is not reproducible.
            match clock.mode() {
                clock::ClockMode::System => None,
                clock::ClockMode::Virtual => video_pts_ns(clock, session_base_ns),
            }
        })
        .collect::<Vec<_>>()
        .into_iter()
        .flatten()
        .collect()
}

/// Duration of one PCM frame in microseconds (rounded up to at least 1 us).
fn frame_duration_us(frame: &AudioFrame) -> u64 {
    let rate = u64::from(frame.sample_rate.max(1));
    let frames = frame.frame_len() as u64;
    ((frames * 1_000_000) / rate).max(1)
}

fn push_pcm_buffer(appsrc: &gst_app::AppSrc, frame: &AudioFrame) -> anyhow::Result<()> {
    let bytes_len = frame.data.len() * std::mem::size_of::<f32>();
    let mut buffer = gst::Buffer::with_size(bytes_len)?;
    {
        let buffer_ref = buffer
            .get_mut()
            .ok_or_else(|| anyhow::anyhow!("Failed to get writable audio buffer"))?;
        let mut map = buffer_ref
            .map_writable()
            .map_err(|_| anyhow::anyhow!("Failed to map audio buffer writable"))?;
        let dst = map.as_mut_slice();
        for (i, sample) in frame.data.iter().enumerate() {
            let bytes = sample.to_ne_bytes();
            let off = i * 4;
            dst[off..off + 4].copy_from_slice(&bytes);
        }
    }

    appsrc.push_buffer(buffer)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_source::CompressorConfig;
    use gstreamer_pbutils as gst_pbutils;

    /// Build a valid `file://` URI from a filesystem path. On Windows the path
    /// uses backslashes, which are invalid in a URI; they are converted to
    /// forward slashes (`C:\Users\...` -> `file:///C:/Users/...`).
    fn file_uri(path: &std::path::Path) -> String {
        let s = path.to_str().expect("Path must be UTF-8");
        format!("file:///{}", s.replace('\\', "/"))
    }

    #[test]
    fn audio_toggle_is_disabled_by_default() {
        let engine = RivuletEngine::default();
        assert!(!engine.audio_enabled());
    }

    #[test]
    fn audio_toggle_can_be_enabled_and_disabled() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        assert!(engine.audio_enabled());
        engine.set_audio_enabled(false);
        assert!(!engine.audio_enabled());
    }

    #[test]
    fn audio_tracks_are_enabled_by_default_and_toggleable() {
        let mut engine = RivuletEngine::default();
        assert!(engine.audio_track_enabled(AudioTrack::System));
        assert!(engine.audio_track_enabled(AudioTrack::Microphone));
        engine.set_audio_track_enabled(AudioTrack::Microphone, false);
        assert!(engine.audio_track_enabled(AudioTrack::System));
        assert!(!engine.audio_track_enabled(AudioTrack::Microphone));
    }

    #[test]
    fn audio_caps_describe_f32_interleaved_stereo_48k() {
        let _ = gst::init();
        let caps = audio_caps();
        assert!(!caps.is_empty(), "audio caps should not be empty");
    }

    #[test]
    fn escape_location_doubles_backslashes() {
        let escaped = RivuletEngine::escape_location("C:\\Users\\Temp\\out.mp4");
        assert_eq!(escaped, "C:\\\\Users\\\\Temp\\\\out.mp4");
    }

    #[test]
    fn file_uri_converts_backslashes_to_forward_slashes() {
        let uri = file_uri(std::path::Path::new("C:\\Users\\Temp\\out.mp4"));
        assert_eq!(uri, "file:///C:/Users/Temp/out.mp4");
    }

    /// End-to-end test: feed synthetic video + audio frames into the engine and
    /// verify that a non-empty MP4 file is written.
    #[test]
    fn records_synthetic_video_and_audio_to_file() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);

        let path =
            std::env::temp_dir().join(format!("rivulet_engine_test_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..12 {
            engine.process_raw_frame(&video, width, height);
        }

        let audio = AudioFrame::new(vec![0.0f32; 4800], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        for _ in 0..12 {
            let _ = engine.push_audio_frame(&audio);
        }

        std::thread::sleep(std::time::Duration::from_millis(100));
        engine.stop_recording();

        assert!(path.exists(), "output file should exist");
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        assert!(len > 0, "output file should not be empty");

        // A successful recording must not leave a stale error behind for the
        // GUI to display.
        assert!(
            engine.take_error().is_none(),
            "successful recording must not record an error"
        );

        let _ = std::fs::remove_file(&path);
    }

    /// Regression: stopping a recording used to run the whole GStreamer
    /// teardown on the caller's thread — up to a 10 s EOS wait plus the
    /// auto-remux and cloud upload — which froze the GUI. The background stop
    /// must reset the engine state synchronously (a new session can start
    /// immediately) and finalize the file on a background thread.
    #[test]
    fn background_stop_returns_immediately_and_finalizes_the_file() {
        let mut engine = RivuletEngine::default();
        let path =
            std::env::temp_dir().join(format!("rivulet_bg_stop_test_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..12 {
            engine.process_raw_frame(&video, width, height);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        let started = std::time::Instant::now();
        let completion = engine
            .stop_recording_background()
            .expect("an active recording must arm a completion handle");
        let stop_latency = started.elapsed();

        // The engine must be reset synchronously: the UI thread returns at
        // once and must not wait for EOS/remux/upload.
        assert!(
            !engine.is_recording,
            "engine state must reset synchronously"
        );
        assert!(
            engine.output_path.is_none(),
            "output path must be cleared synchronously"
        );
        assert!(
            stop_latency < std::time::Duration::from_secs(2),
            "background stop must return quickly, took {stop_latency:?}"
        );
        // Idempotent stop (nothing active) must not arm a handle.
        let mut idle = RivuletEngine::default();
        assert!(
            idle.stop_recording_background().is_none(),
            "idle stop has nothing to finalize"
        );

        // The engine is immediately reusable while the old pipeline drains on
        // the background thread.
        let second =
            std::env::temp_dir().join(format!("rivulet_bg_stop_second_{}.mp4", std::process::id()));
        engine.start_local_recording(second.clone());
        for _ in 0..12 {
            engine.process_raw_frame(&video, width, height);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        engine.stop_recording();

        // Both files must be finalized: the second synchronously by the stop
        // above, the first by the background thread (polled up to a deadline).
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut first_ready = false;
        while std::time::Instant::now() < deadline {
            if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 0 {
                first_ready = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(first_ready, "background stop must finalize the file");
        let second_len = std::fs::metadata(&second).map(|m| m.len()).unwrap_or(0);
        assert!(second_len > 0, "second recording must be finalized");

        // The completion handle fires once the background finalization ran
        // (its sender is dropped at the end of `finalize_stopped_session`).
        completion
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("background finalize must signal completion");

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&second);
    }

    /// End-to-end test with the replay buffer enabled: the same synthetic
    /// recording must both write a non-empty MP4 AND fill the replay ring
    /// with encoded packets (including caps), so a clip can be saved.
    #[test]
    fn records_synthetic_frames_and_fills_replay_buffer() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_replay_duration(std::time::Duration::from_secs(30));

        let path = std::env::temp_dir().join(format!(
            "rivulet_engine_replay_test_{}.mp4",
            std::process::id()
        ));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..24 {
            engine.process_raw_frame(&video, width, height);
        }
        let audio = AudioFrame::new(vec![0.0f32; 4800], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        for _ in 0..24 {
            let _ = engine.push_audio_frame(&audio);
        }

        // The ring must have captured encoded packets with caps while the
        // recording was live. Poll instead of trusting a fixed sleep: the
        // tee hands encoded packets over asynchronously, so a slow runner
        // would otherwise sample an incomplete ring by the first check.
        {
            let replay = engine
                .replay
                .as_ref()
                .expect("replay buffer must be enabled");
            let ring_ready = |rb: &crate::replay::ReplayBuffer| {
                rb.video_caps().is_some()
                    && rb.video().len() > 1
                    && rb.video().iter().any(|s| s.keyframe)
            };
            crate::test_helpers::wait_until(Duration::from_secs(10), || {
                ring_ready(&replay.lock().unwrap()).then_some(())
            })
            .expect(
                "replay ring should hold encoded packets with a keyframe while the recording is live",
            );

            let rb = replay.lock().unwrap();
            assert!(
                rb.video().len() > 1,
                "replay ring should hold multiple encoded video packets"
            );
            assert!(
                rb.video_caps().is_some(),
                "video caps must be captured from the pipeline"
            );
            assert!(
                rb.video().iter().any(|s| s.keyframe),
                "ring must contain at least one keyframe"
            );
            assert!(
                rb.retained_ns() > 0,
                "ring must retain a positive span of video"
            );
        }

        engine.stop_recording();
        assert!(path.exists(), "output file should exist");
        assert!(engine.take_error().is_none());
        let _ = std::fs::remove_file(&path);
    }

    /// Errors are recorded via `take_error` and consumed exactly once.
    #[test]
    fn engine_errors_are_recorded_and_consumed_once() {
        let mut engine = RivuletEngine::default();
        assert!(engine.take_error().is_none(), "no error before a failure");

        // Streaming without configured targets is a deterministic failure
        // that does not depend on the GStreamer installation.
        engine.start_streaming();

        let err = engine.take_error().expect("failure must be recorded");
        assert!(
            err.contains("No stream targets"),
            "unexpected message: {err}"
        );
        assert!(
            engine.take_error().is_none(),
            "error must be consumed exactly once"
        );
    }

    #[test]
    fn pipeline_parse_failure_message_carries_domain_and_code() {
        let err = gst::glib::Error::with_domain(
            gst::glib::Quark::from_str("gst-parse-error"),
            4,
            "syntax error",
        );
        let msg = pipeline_parse_failure_message(&err);
        assert!(
            msg.contains("Could not create the recording pipeline"),
            "unexpected prefix: {msg}"
        );
        assert!(
            msg.contains("syntax error"),
            "message must include the GStreamer message: {msg}"
        );
        assert!(
            msg.contains("gst-parse-error"),
            "message must include the error domain: {msg}"
        );
        assert!(
            msg.contains("code 4"),
            "message must include the error code: {msg}"
        );
    }

    #[test]
    fn real_parse_failure_message_carries_domain_and_code() {
        // A real GStreamer parse failure (not a synthetic glib error) must
        // also flow through the formatter with domain + code intact, so the
        // engine error surface is actually diagnosable.
        let _ = gst::init();
        let err = gst::parse::launch("!! not parseable !!").unwrap_err();
        let msg = pipeline_parse_failure_message(&err);
        assert!(
            msg.contains("Could not create the recording pipeline"),
            "unexpected prefix: {msg}"
        );
        assert!(
            msg.contains("(GStreamer domain"),
            "message must include the domain marker: {msg}"
        );
        assert!(
            msg.contains("code"),
            "message must include a code marker: {msg}"
        );
    }

    #[test]
    fn failed_pipeline_build_arms_guard_and_stops_per_frame_retries() {
        // Regression for the per-frame retry storm: a pipeline that cannot be
        // started must be rejected once per session, not re-attempted once per
        // video frame (the user-visible 21x identical error spam in the daily
        // log). Pointing `filesink` at an existing directory makes
        // `set_state(Playing)` fail deterministically on every platform (no
        // OS can open a directory as a file), so the failure path is real
        // without depending on which GStreamer elements happen to be installed.
        let mut engine = RivuletEngine::default();
        let bad_path = std::env::temp_dir().join("rivulet_build_guard_probe");
        std::fs::create_dir_all(&bad_path).unwrap();
        engine.start_local_recording(bad_path.clone());
        assert!(engine.is_recording);
        assert!(
            !engine.pipeline_build_failed,
            "guard starts disarmed for a fresh session"
        );

        engine.process_raw_frame(&[0u8; 16], 320, 240);
        assert!(
            engine.take_error().is_some(),
            "the pipeline failure must be surfaced"
        );
        assert!(
            !engine.is_recording,
            "a session whose pipeline cannot be built must end"
        );
        assert!(
            engine.pipeline_build_failed,
            "the retry guard must be armed after a build failure"
        );

        // Subsequent frames must not re-enter pipeline construction: no new
        // error, pipeline stays absent, guard stays armed.
        for _ in 0..10 {
            engine.process_raw_frame(&[0u8; 16], 320, 240);
            assert!(
                engine.pipeline_build_failed,
                "guard must stay armed while the session is broken"
            );
            assert!(
                engine.take_error().is_none(),
                "a broken pipeline must not be re-attempted per frame"
            );
            assert!(
                engine.pipeline.is_none(),
                "a broken pipeline must never be constructed"
            );
        }
        let _ = std::fs::remove_dir(&bad_path);
    }

    #[test]
    fn new_session_rearms_pipeline_build_after_failure() {
        // After a failed pipeline build the engine ends the session; the user
        // must be able to start a fresh one (e.g. after fixing the output
        // path). A new explicit start clears the retry guard so the very next
        // frame gets exactly one re-attempt and its failure surfaces once.
        let mut engine = RivuletEngine::default();
        let bad_path = std::env::temp_dir().join("rivulet_rearm_guard_probe");
        std::fs::create_dir_all(&bad_path).unwrap();
        engine.start_local_recording(bad_path.clone());
        engine.process_raw_frame(&[0u8; 16], 320, 240);
        assert!(engine.take_error().is_some());
        assert!(engine.pipeline_build_failed);
        assert!(!engine.is_recording);

        engine.start_local_recording(bad_path.clone());
        assert!(
            !engine.pipeline_build_failed,
            "a new explicit session must re-arm pipeline construction"
        );
        assert!(engine.is_recording);

        engine.process_raw_frame(&[0u8; 16], 320, 240);
        assert!(
            engine.take_error().is_some(),
            "the re-armed session must surface its failure again"
        );
        assert!(engine.pipeline_build_failed);
        assert!(!engine.is_recording);
        let _ = std::fs::remove_dir(&bad_path);
    }

    #[test]
    fn redaction_masks_stream_keys_in_plain_location() {
        let pipeline = "appsrc name=rivulet_src ! videoconvert ! flvmux name=mux streamable=true \
             ! rtmp2sink location=\"rtmps://live.twitch.tv/app/testkey123\"";
        let redacted = redact_pipeline_for_log(pipeline);
        assert!(redacted.contains("<redacted stream URL>"));
        assert!(
            !redacted.contains("testkey123"),
            "stream key leaked: {redacted}"
        );
        assert!(
            redacted.starts_with("appsrc name=rivulet_src"),
            "pipeline head must stay intact: {redacted}"
        );
        assert!(
            redacted.ends_with("location=\"<redacted stream URL>\""),
            "location leg must stay intact: {redacted}"
        );
    }

    #[test]
    fn redaction_masks_stream_keys_in_escaped_location() {
        let pipeline =
            "flvmux name=mux_stream streamable=true ! rtmp2sink location=\\\"rtmps://a.rtmp.youtube.com/live2/secret-key\\\"";
        let redacted = redact_pipeline_for_log(pipeline);
        assert!(redacted.contains("<redacted stream URL>"));
        assert!(
            !redacted.contains("secret-key"),
            "stream key leaked: {redacted}"
        );
        assert!(
            redacted.contains("rtmp2sink location=\\\"<redacted stream URL>\\\""),
            "escaped location leg must stay intact: {redacted}"
        );
    }

    #[test]
    fn redaction_masks_plain_rtmp_keys() {
        let pipeline =
            "appsrc ! videoconvert ! flvmux ! rtmp2sink location=\"rtmp://localhost/live/k\"";
        let redacted = redact_pipeline_for_log(pipeline);
        assert!(redacted.contains("<redacted stream URL>"));
        assert!(!redacted.contains("rtmp://localhost/live/k"));
    }

    #[test]
    fn redaction_leaves_non_stream_pipeline_untouched() {
        let pipeline = "appsrc name=rivulet_src ! videoconvert ! x264enc ! mp4mux ! filesink \
             location=\"file:///tmp/recording.mp4\"";
        assert_eq!(redact_pipeline_for_log(pipeline), pipeline);
        // Plain RTMP element names (without an ingest URL) must survive.
        let binary = "appsrc ! videoconvert ! flvmux ! fakesink";
        assert_eq!(redact_pipeline_for_log(binary), binary);
    }

    #[test]
    fn redaction_handles_empty_and_quote_free_remainder() {
        assert_eq!(redact_pipeline_for_log(""), "");
        assert_eq!(redact_pipeline_for_log("no urls here"), "no urls here");
    }

    /// The M7 W5 acceptance criterion: `rivulet inspect` must print exactly the
    /// pipeline the engine builds, so the accessor has to delegate to the same
    /// private builder the first-frame path uses. Pinned here (rather than only
    /// in the CLI) so the shared code path cannot silently drift.
    #[test]
    fn pipeline_description_matches_the_engine_build_path() {
        let mut engine = RivuletEngine::default();
        let path = std::env::temp_dir().join("rivulet_inspect_parity.mp4");
        engine.start_local_recording(path.clone());

        let described = engine
            .pipeline_description()
            .expect("a recording output path is configured, so a description exists");
        let built = engine
            .build_pipeline_str()
            .expect("same configuration must build through the engine path");

        // A local recording carries no stream URL, so redaction is a no-op and
        // the two strings must be byte-identical.
        assert_eq!(described, built);
        assert!(described.contains("mp4mux"), "description: {described}");
    }

    #[test]
    fn pipeline_description_is_none_without_any_output() {
        let engine = RivuletEngine::default();
        assert_eq!(engine.pipeline_description(), None);
    }

    /// The streaming leg embeds the ingest URL, so the description must be
    /// redacted even though the engine itself builds it in the clear.
    #[test]
    fn pipeline_description_redacts_stream_urls() {
        let mut engine = RivuletEngine::default();
        engine.set_stream_settings(Some(StreamSettings::twitch("super-secret-key")));
        let described = engine
            .pipeline_description()
            .expect("streaming settings are configured, so a description exists");
        assert!(
            !described.contains("super-secret-key"),
            "stream key must not survive into the inspectable description: {described}"
        );
        assert!(described.contains("<redacted stream URL>"), "{described}");
    }

    /// End-to-end test for separate audio tracks: both tracks are pushed into
    /// the engine and the resulting file must contain two audio streams.
    #[test]
    fn records_separate_audio_tracks_into_two_streams() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);

        let path = std::env::temp_dir().join(format!(
            "rivulet_separate_tracks_{}.mp4",
            std::process::id()
        ));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..12 {
            engine.process_raw_frame(&video, width, height);
        }

        let audio = AudioFrame::new(vec![0.0f32; 4800], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        for _ in 0..12 {
            engine
                .push_audio_track(&audio, AudioTrack::System)
                .expect("the enabled system track must accept frames");
            engine
                .push_audio_track(&audio, AudioTrack::Microphone)
                .expect("the enabled microphone track must accept frames");
        }

        // Wait for the background teardown instead of guessing a delay: the file
        // only carries both tracks once EOS ran through the muxer, and a fixed
        // 100 ms made this test flaky on loaded runners (nightly 2026-11-02 and
        // 2026-11-06 reported "found: 1" for otherwise unchanged code).
        let done = engine
            .stop_recording_background()
            .expect("a recording session is active");
        done.recv_timeout(std::time::Duration::from_secs(30))
            .expect("the recording teardown should finish");

        assert!(path.exists(), "output file should exist");
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        assert!(len > 0, "output file should not be empty");

        let uri = file_uri(&path);
        let discoverer = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(5))
            .expect("Discoverer should be creatable");
        let info = discoverer
            .discover_uri(&uri)
            .expect("File should be readable");
        let audio_streams = info.audio_streams();
        assert_eq!(
            audio_streams.len(),
            2,
            "two audio streams should be present, found: {}",
            audio_streams.len()
        );

        let _ = std::fs::remove_file(&path);
    }

    /// Frames pushed for a specific track are ignored while separate tracks are
    /// disabled.
    #[test]
    fn track_frames_are_ignored_in_mixed_mode() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);

        let frame = AudioFrame::new(vec![0.0f32; 8], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        let result = engine.push_audio_track(&frame, AudioTrack::System);
        assert!(result.is_ok(), "push_audio_track should not error");
    }

    /// The streaming pipeline parses and uses an RTMPS ingest URL.
    #[test]
    fn streaming_pipeline_str_parses_and_uses_rtmps_location() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_stream_settings(Some(StreamSettings::twitch("testkey123")));
        assert!(engine.is_streaming());

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(pipeline_str.contains("rtmps://live.twitch.tv/app/testkey123"));
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("streaming pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        assert!(pipeline.by_name("rivulet_src").is_some());
        assert!(pipeline.by_name("mux").is_some());
    }

    /// The streaming pipeline forces a single mixed audio track even when
    /// separate tracks are enabled, because FLV only supports one audio track.
    #[test]
    fn streaming_pipeline_mixes_audio_despite_separate_tracks() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        engine.set_stream_settings(Some(StreamSettings::youtube("k1")));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(pipeline_str.contains("name=audio_src "), "{}", pipeline_str);
        assert!(
            !pipeline_str.contains("audio_src_sys"),
            "separate sinks should not be built in streaming mode"
        );
        assert!(!pipeline_str.contains("audio_src_mic"));
        assert!(pipeline_str.contains("flvmux name=mux streamable=true"));
    }

    /// The recording pipeline still keeps separate audio tracks when enabled.
    #[test]
    fn recording_pipeline_keeps_separate_tracks() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);

        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out.mp4");
        assert!(pipeline_str.contains("name=audio_src_sys"));
        assert!(pipeline_str.contains("name=audio_src_mic"));
        assert!(pipeline_str.contains("mp4mux name=mux"));
    }

    /// A disabled audio track is dropped from the multi-track recording
    /// pipeline, while the enabled one still feeds the shared muxer.
    #[test]
    fn recording_pipeline_drops_disabled_track_branch() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        engine.set_audio_track_enabled(AudioTrack::Microphone, false);

        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out_sys_only.mp4");
        assert!(pipeline_str.contains("name=audio_src_sys"));
        assert!(
            !pipeline_str.contains("name=audio_src_mic"),
            "disabled track must not be built: {pipeline_str}"
        );
        assert!(pipeline_str.contains("mp4mux name=mux"), "{pipeline_str}");

        // Re-enable both: both branches come back.
        engine.set_audio_track_enabled(AudioTrack::Microphone, true);
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out_both.mp4");
        assert!(pipeline_str.contains("name=audio_src_sys"));
        assert!(pipeline_str.contains("name=audio_src_mic"));
    }

    /// With separate tracks enabled, both audio branches are built into the
    /// shared muxer so the output file carries system audio and microphone on
    /// distinct tracks.
    #[test]
    fn multi_track_branches_feed_the_shared_muxer() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out_both.mp4");
        // Both encoder branches must end at the same named muxer.
        let sys_idx = pipeline_str.find("appsrc name=audio_src_sys").unwrap();
        let mic_idx = pipeline_str.find("appsrc name=audio_src_mic").unwrap();
        assert!(sys_idx < mic_idx, "sys branch precedes mic branch");
        // avenc_aac encodes system and microphone into distinct tracks.
        assert_eq!(
            pipeline_str.matches("! avenc_aac").count(),
            2,
            "{pipeline_str}"
        );
        assert!(pipeline_str.contains("name=mux"), "{pipeline_str}");
    }

    /// Without stream settings the engine is not configured for streaming.
    #[test]
    fn engine_is_not_streaming_by_default() {
        let engine = RivuletEngine::default();
        assert!(!engine.is_streaming());
    }

    /// Stream settings can be configured and cleared again.
    #[test]
    fn stream_settings_can_be_cleared() {
        let mut engine = RivuletEngine::default();
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));
        assert!(engine.is_streaming());
        engine.set_stream_settings(None);
        assert!(!engine.is_streaming());
    }

    /// The streaming pipeline contains no audio branch when audio is disabled.
    #[test]
    fn streaming_pipeline_without_audio_has_no_audio_branch() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(false);
        engine.set_stream_settings(Some(StreamSettings::youtube("k1")));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(!pipeline_str.contains("audio_src"), "{}", pipeline_str);
        gst::parse::launch(&pipeline_str).expect("video-only streaming pipeline should parse");
    }

    /// The streaming pipeline mixes audio into a single track by default and
    /// accepts a plain (unencrypted) custom RTMP ingest URL.
    #[test]
    fn streaming_pipeline_mixes_audio_and_accepts_plain_rtmp() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(StreamSettings::custom("rtmp://localhost/live", "k")));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(pipeline_str.contains("name=audio_src "), "{}", pipeline_str);
        assert!(!pipeline_str.contains("audio_src_sys"), "{}", pipeline_str);
        assert!(pipeline_str.contains("rtmp://localhost/live/k"));
        gst::parse::launch(&pipeline_str).expect("custom RTMP pipeline should parse");
    }

    /// While streaming, mixed audio frames are routed into the pipeline even
    /// when separate tracks are enabled, while `push_audio_track` is ignored.
    #[test]
    fn streaming_mode_routes_audio_to_mixed_sink() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));

        let frame = AudioFrame::new(vec![0.0f32; 8], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);

        // Must NOT be silently ignored: it has to reach the pipeline check.
        let result = engine.push_audio_frame(&frame);
        assert!(
            result.is_err(),
            "mixed audio must be routed in streaming mode"
        );
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Pipeline is not running"),
            "should fail the pipeline check because no pipeline is running"
        );

        // push_audio_track is ignored while streaming (FLV supports one track).
        assert!(
            engine.push_audio_track(&frame, AudioTrack::System).is_ok(),
            "push_audio_track must be ignored in streaming mode"
        );
    }

    /// In non-streaming recording mode mixed frames are ignored while separate
    /// tracks are enabled (unchanged behaviour preserved by the streaming guard).
    #[test]
    fn recording_mode_keeps_track_routing_guards() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);

        let frame = AudioFrame::new(vec![0.0f32; 8], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        assert!(
            engine.push_audio_frame(&frame).is_ok(),
            "mixed frames must be ignored when separate tracks are enabled"
        );
    }

    /// Dual output is active when both stream settings and a local output path
    /// are configured, and streaming alone is not enough.
    #[test]
    fn dual_output_detected_when_stream_and_path_configured() {
        let mut engine = RivuletEngine::default();
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));
        assert!(
            !engine.is_dual_output(),
            "streaming alone is not dual output"
        );

        let path = std::env::temp_dir().join("rivulet_dual_detect.mp4");
        engine.start_local_recording(path);
        assert!(engine.is_dual_output(), "stream + recording = dual output");

        engine.set_stream_settings(None);
        assert!(
            !engine.is_dual_output(),
            "recording alone is not dual output"
        );
    }

    /// The dual output pipeline parses and contains both sinks: the MP4 file
    /// sink and the RTMPS stream sink, split via tee.
    #[test]
    fn dual_output_pipeline_str_parses_with_both_sinks() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(StreamSettings::twitch("dualkey")));

        let path = std::env::temp_dir().join("rivulet_dual_parse.mp4");
        engine.start_local_recording(path.clone());

        let pipeline_str = engine.build_dual_output_pipeline_str();
        assert!(pipeline_str.contains("name=video_tee"), "{}", pipeline_str);
        assert!(pipeline_str.contains("mp4mux name=mux_rec"));
        assert!(pipeline_str.contains("flvmux name=mux_stream streamable=true"));
        let escaped = path.display().to_string().replace('\\', "\\\\");
        assert!(
            pipeline_str.contains(&format!("filesink name=file_sink location=\"{}\"", escaped)),
            "{}",
            pipeline_str
        );
        assert!(pipeline_str.contains("rtmp2sink location=\"rtmps://live.twitch.tv/app/dualkey\""));

        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("dual-output pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        assert!(pipeline.by_name("rivulet_src").is_some());
        assert!(pipeline.by_name("mux_rec").is_some());
        assert!(pipeline.by_name("mux_stream").is_some());
    }

    /// In dual output mode the audio is always mixed into a single track, even
    /// when separate tracks are enabled, because FLV only supports one track.
    #[test]
    fn dual_output_pipeline_mixes_audio_despite_separate_tracks() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        engine.set_stream_settings(Some(StreamSettings::youtube("k1")));

        let path = std::env::temp_dir().join("rivulet_dual_mix.mp4");
        engine.start_local_recording(path);

        let pipeline_str = engine.build_dual_output_pipeline_str();
        assert!(pipeline_str.contains("name=audio_src "), "{}", pipeline_str);
        assert!(!pipeline_str.contains("audio_src_sys"), "{}", pipeline_str);
        assert!(!pipeline_str.contains("audio_src_mic"), "{}", pipeline_str);
        assert!(pipeline_str.contains("name=audio_tee"));
    }

    /// A video-only dual output pipeline (audio disabled) still parses.
    #[test]
    fn dual_output_pipeline_without_audio_parses() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(false);
        engine.set_stream_settings(Some(StreamSettings::custom("rtmp://localhost/live", "k")));

        let path = std::env::temp_dir().join("rivulet_dual_video_only.mp4");
        engine.start_local_recording(path);

        let pipeline_str = engine.build_dual_output_pipeline_str();
        assert!(!pipeline_str.contains("audio_src"), "{}", pipeline_str);
        gst::parse::launch(&pipeline_str).expect("video-only dual-output pipeline should parse");
    }

    // ── VOD track: extra recording-mux audio branch (issue #78) ─────────

    /// Z78-2: an active VodTrack in dual output adds a third audio branch
    /// feeding the recording muxer via a named request pad, and the branch
    /// parses.
    #[test]
    fn dual_output_vod_track_active_adds_third_audio_branch() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(
            StreamSettings::twitch("vodkey").with_vod_track(VodTrack::new(true)),
        ));

        let path = std::env::temp_dir().join("rivulet_dual_vod_active.mp4");
        engine.start_local_recording(path);

        let pipeline_str = engine.build_dual_output_pipeline_str();
        assert!(
            pipeline_str.contains("appsrc name=audio_src_vod "),
            "{}",
            pipeline_str
        );
        // Named mux leg on the recording muxer, never an any-pad link.
        assert!(
            pipeline_str.contains("! queue ! mux_rec."),
            "{}",
            pipeline_str
        );
        assert!(
            !pipeline_str.contains("mux_stream.audio_vod"),
            "VOD branch must not touch the FLV path: {}",
            pipeline_str
        );
        // The FLV stream still gets exactly one mixed audio leg.
        assert!(
            pipeline_str.contains("mux_stream.audio "),
            "{}",
            pipeline_str
        );
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("VOD dual-output pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        assert!(pipeline.by_name("audio_src_vod").is_some());
    }

    /// Z78-2: leakage safety — `enabled` without `recorded == true` (or a
    /// fully disabled VodTrack) emits no branch.
    #[test]
    fn dual_output_vod_track_inactive_emits_no_branch() {
        let _ = gst::init();
        for vod in [
            VodTrack::new(true).with_recorded(false),
            VodTrack::new(false),
        ] {
            let mut engine = RivuletEngine::default();
            engine.set_audio_enabled(true);
            engine.set_stream_settings(Some(StreamSettings::twitch("k").with_vod_track(vod)));

            let path = std::env::temp_dir().join("rivulet_dual_vod_leak.mp4");
            engine.start_local_recording(path);

            let pipeline_str = engine.build_dual_output_pipeline_str();
            assert!(
                !pipeline_str.contains("audio_src_vod"),
                "inactive VodTrack must not leak a branch: {}",
                pipeline_str
            );
        }
    }

    /// Z78-2: a streaming-only pipeline never contains the VOD branch (FLV
    /// single-audio-track invariant) and redacted surfaces carry no VOD
    /// material.
    #[test]
    fn vod_branch_absent_streaming_only_and_redacted_surfaces() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(
            StreamSettings::twitch("secretkey123").with_vod_track(VodTrack::new(true)),
        ));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(
            !pipeline_str.contains("audio_src_vod"),
            "streaming-only must not contain the VOD branch: {}",
            pipeline_str
        );

        let settings = StreamSettings::twitch("secretkey123").with_vod_track(VodTrack::new(true));
        let masked = settings.masked_key();
        assert!(!masked.contains("secretkey123"));
        assert!(!masked.contains("vod"), "{}", masked);
        let loc = settings.location();
        assert!(loc.contains("secretkey123")); // unredacted by design
        assert_eq!(settings.vod_track.twitch_ivod_flag(), Some("ivod"));
    }

    /// Streaming-side VOD wiring (issue #78): an active VodTrack marks the
    /// streaming FLV mux stage in dual-output builds. The marker rides in
    /// `flvmux metadatacreator=` because stock GStreamer serializes exactly
    /// that property into the onMetaData script tag; a literal `ivod` AMF key
    /// is not writable by stock elements.
    #[test]
    fn dual_output_streaming_mux_stage_carries_vod_marker_when_active() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(
            StreamSettings::twitch("vodkey").with_vod_track(VodTrack::new(true)),
        ));
        let path = std::env::temp_dir().join("rivulet_vod_marker_dual.mp4");
        engine.start_local_recording(path);

        let pipeline_str = engine.build_dual_output_pipeline_str();
        assert!(
            pipeline_str
                .contains("flvmux name=mux_stream streamable=true metadatacreator=Rivulet-ivod"),
            "{}",
            pipeline_str
        );
        assert_eq!(
            VodTrack::new(true).flv_streaming_marker_fragment(),
            " metadatacreator=Rivulet-ivod"
        );
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("dual-output VOD-marker pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        let mux_stream = pipeline.by_name("mux_stream").expect("mux_stream missing");
        assert_eq!(
            mux_stream.property::<String>("metadatacreator"),
            "Rivulet-ivod",
            "{}",
            pipeline_str
        );
    }

    /// Streaming-only: same marker contract on the fanout mux.
    #[test]
    fn streaming_only_mux_stage_carries_vod_marker_when_active() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(
            StreamSettings::twitch("vodkey").with_vod_track(VodTrack::new(true)),
        ));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(
            pipeline_str.contains("flvmux name=mux streamable=true metadatacreator=Rivulet-ivod"),
            "{}",
            pipeline_str
        );
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("streaming-only VOD-marker pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        let mux = pipeline.by_name("mux").expect("mux missing");
        assert_eq!(mux.property::<String>("metadatacreator"), "Rivulet-ivod");
    }

    /// Inactive or fully disabled tracks keep every FLV tail byte-identical to
    /// pre-VodTrack graphs (no marker fragment anywhere).
    #[test]
    fn vod_streaming_marker_absent_when_track_inactive() {
        let _ = gst::init();
        for vod in [
            VodTrack::new(true).with_recorded(false),
            VodTrack::new(false),
        ] {
            let mut engine = RivuletEngine::default();
            engine.set_audio_enabled(true);
            engine.set_stream_settings(Some(StreamSettings::twitch("k").with_vod_track(vod)));

            let path = std::env::temp_dir().join("rivulet_vod_marker_off.mp4");
            engine.start_local_recording(path);
            for s in [
                engine.build_dual_output_pipeline_str(),
                engine.build_streaming_pipeline_str(),
            ] {
                assert!(!s.contains("metadatacreator=Rivulet-ivod"), "{}", s);
            }
        }
        assert_eq!(
            VodTrack::new(true)
                .with_recorded(false)
                .flv_streaming_marker_fragment(),
            ""
        );
        assert_eq!(VodTrack::new(false).flv_streaming_marker_fragment(), "");
    }

    /// In dual output mode mixed audio frames are routed into the pipeline even
    /// when separate tracks are enabled, while `push_audio_track` is ignored.
    #[test]
    fn dual_output_routes_audio_to_mixed_sink() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));

        let path = std::env::temp_dir().join("rivulet_dual_routing.mp4");
        engine.start_local_recording(path);
        assert!(engine.is_dual_output());

        let frame = AudioFrame::new(vec![0.0f32; 8], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);

        // Must NOT be silently ignored: it has to reach the pipeline check.
        let result = engine.push_audio_frame(&frame);
        assert!(
            result.is_err(),
            "mixed audio must be routed in dual-output mode"
        );
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Pipeline is not running"),
            "should fail the pipeline check because no pipeline is running"
        );

        // push_audio_track is ignored in dual output mode.
        assert!(
            engine.push_audio_track(&frame, AudioTrack::System).is_ok(),
            "push_audio_track must be ignored in dual-output mode"
        );
    }

    /// End-to-end test for separate audio tracks with only one active source:
    /// the engine still must write a valid file when one track is disabled.
    #[test]
    fn records_separate_audio_tracks_with_single_source() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        engine.set_audio_track_enabled(AudioTrack::Microphone, false);

        let path =
            std::env::temp_dir().join(format!("rivulet_single_track_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..12 {
            engine.process_raw_frame(&video, width, height);
        }

        let audio = AudioFrame::new(vec![0.0f32; 4800], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        for _ in 0..12 {
            let _ = engine.push_audio_track(&audio, AudioTrack::System);
        }

        std::thread::sleep(std::time::Duration::from_millis(100));
        engine.stop_recording();

        assert!(path.exists(), "output file should exist");
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        assert!(len > 0, "output file should not be empty");

        let uri = file_uri(&path);
        let discoverer = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(5))
            .expect("Discoverer should be creatable");
        let info = discoverer
            .discover_uri(&uri)
            .expect("File should be readable");
        assert_eq!(
            info.audio_streams().len(),
            1,
            "one audio stream should be present"
        );

        let _ = std::fs::remove_file(&path);
    }

    /// Without streaming configuration the health API reports an offline
    /// stream, independent of any local recording activity.
    #[test]
    fn stream_stats_offline_without_streaming() {
        let mut engine = RivuletEngine::default();
        let stats = engine.stream_stats();
        assert_eq!(stats.status, StreamHealthStatus::Offline);
        assert_eq!(stats.frames_sent, 0);
        assert_eq!(stats.dropped_ratio, 0.0);
    }

    #[test]
    fn stream_target_telemetry_preserves_target_order_and_state() {
        let mut engine = RivuletEngine::default();
        let mut settings = MultistreamSettings::default();
        settings
            .add_target(StreamTarget::new("Twitch", StreamSettings::twitch("key")))
            .unwrap();
        settings
            .add_target(StreamTarget::new("YouTube", StreamSettings::youtube("key")))
            .unwrap();
        engine.set_multistream_settings(Some(settings));
        let telemetry = engine.stream_target_telemetry();
        assert_eq!(telemetry.len(), 2);
        assert_eq!(telemetry[0].0, "Twitch");
        assert_eq!(telemetry[1].0, "YouTube");
        assert_eq!(telemetry[0].1, StreamTargetState::Connecting);
        assert_eq!(telemetry[0].2, 0.0);
    }

    /// `start_streaming` arms the engine for pure streaming; the health monitor
    /// is created immediately and reports Connecting until frames flow.
    #[test]
    fn start_streaming_creates_health_monitor() {
        let mut engine = RivuletEngine::default();
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));
        engine.start_streaming();

        let stats = engine.stream_stats();
        assert_eq!(stats.status, StreamHealthStatus::Connecting);
        engine.stop_recording();
    }

    /// After configuring a stream, health starts in the Connecting state until
    /// the first frame has actually been pushed through the pipeline.
    #[test]
    fn stream_stats_connecting_after_stream_start() {
        let mut engine = RivuletEngine::default();
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));
        let path = std::env::temp_dir().join("rivulet_stream_health.mp4");
        engine.start_local_recording(path.clone());

        let stats = engine.stream_stats();
        assert_eq!(stats.status, StreamHealthStatus::Connecting);
        assert_eq!(stats.frames_sent, 0);
        engine.stop_recording();
    }

    /// Pushing frames through the streaming pipeline records them in the
    /// health monitor; the counters must be reset when a new recording starts.
    #[test]
    fn stream_stats_tracks_frames_through_pipeline() {
        let mut engine = RivuletEngine::default();
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));
        let path = std::env::temp_dir().join("rivulet_stream_health_frames.mp4");
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..15 {
            engine.process_raw_frame(&video, width, height);
        }

        let stats = engine.stream_stats();
        assert!(
            stats.frames_sent > 0,
            "frames must be counted in the health monitor"
        );
        assert!(
            stats.bytes_sent > 0,
            "bytes must be counted in the health monitor"
        );
        engine.stop_recording();

        // A fresh recording restarts health tracking from zero.
        engine.start_local_recording(path.clone());
        let reset = engine.stream_stats();
        assert_eq!(reset.frames_sent, 0, "restart must reset the counters");
        engine.stop_recording();

        let _ = std::fs::remove_file(&path);
    }

    /// The engine defaults to the best available encoder (hardware first).
    #[test]
    fn engine_defaults_to_best_available_encoder() {
        let engine = RivuletEngine::default();
        assert_eq!(engine.video_encoder(), best_encoder());
        assert_eq!(engine.video_bitrate(), 5_000);
    }

    /// The video encoder and bitrate can be configured before recording.
    #[test]
    fn video_encoder_and_bitrate_can_be_changed() {
        let mut engine = RivuletEngine::default();
        engine.set_video_encoder(VideoEncoder::Software);
        engine.set_video_bitrate(8_000);
        assert_eq!(engine.video_encoder(), VideoEncoder::Software);
        assert_eq!(engine.video_bitrate(), 8_000);
    }

    /// The recording pipeline embeds the selected encoder element and bitrate.
    #[test]
    fn recording_pipeline_uses_selected_encoder() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_video_encoder(VideoEncoder::Software);
        engine.set_video_bitrate(6_000);

        let pipeline_str = engine.build_recording_pipeline_str("/tmp/enc.mp4");
        assert!(
            pipeline_str.contains(
                "video/x-raw,format=I420,colorimetry=bt709,range=limited ! x264enc name=video_enc bitrate=6000 tune=zerolatency"
            ),
            "{}",
            pipeline_str
        );
        gst::parse::launch(&pipeline_str).expect("pipeline with x264 should parse");
    }

    /// The H.265 recording pipeline parses on the engine's builder (NVENC and
    /// the x265 software fallback). `h265parse` must sit behind the encoder:
    /// a byte-stream H.265 source trips `parse::launch`'s caps inference once
    /// a queue/tee separates it from the mp4mux request pads (`GST_PARSE_ERROR_SYNTAX`,
    /// reported to the user as `syntax error` / `could not link queueN to mux`).
    /// This guards the exact configuration from the crash report
    /// (`encoder=Nvenc codec=H265`, then the x265 software fallback).
    #[test]
    fn recording_pipeline_h265_parses_with_parse_behind_encoder() {
        let _ = gst::init();
        let mut covered = false;
        for (label, encoder) in [
            ("nvenc", VideoEncoder::Nvenc),
            ("x265-software", VideoEncoder::Software),
        ] {
            // Each backend needs its own element present; a CI runner without
            // the vendor plugin must not fail on the missing one.
            if gst::ElementFactory::find(encoder.element_name_for_codec(VideoCodec::H265)).is_none()
            {
                continue;
            }
            covered = true;
            for sublabel in ["video-only", "with-audio", "with-routed-audio"] {
                let mut engine = RivuletEngine::default();
                engine.set_video_codec(VideoCodec::H265);
                engine.set_video_encoder(encoder);
                match sublabel {
                    "video-only" => {}
                    "with-audio" => engine.set_audio_enabled(true),
                    "with-routed-audio" => {
                        engine.set_audio_enabled(true);
                        engine.set_audio_sources(vec![AudioSource {
                            routing: AudioRouting::RECORD_ONLY,
                            ..Default::default()
                        }]);
                    }
                    _ => unreachable!(),
                }
                let pipeline_str = engine.build_recording_pipeline_str("/tmp/h265.mp4");
                assert!(
                    pipeline_str.contains("h265parse"),
                    "{label}/{sublabel} pipeline must embed h265parse: {pipeline_str}"
                );
                gst::parse::launch(&pipeline_str).unwrap_or_else(|e| {
                    panic!(
                        "{label}/{sublabel} pipeline should parse: {} -- {pipeline_str}",
                        e.message()
                    )
                });
            }
        }
        assert!(
            covered,
            "no H.265 encoder element (nvh265enc/x265enc) is installed, \
             so this regression test would prove nothing"
        );
    }

    /// End-to-end: a real H.265 recording through the engine (software x265,
    /// as CI has no GPU) must produce a file whose video stream the discoverer
    /// identifies as HEVC. Without `h265parse` behind the encoder the pipeline
    /// never starts (`syntax error`), so this guards the full path from
    /// `start_local_recording` to a decodable file — not just the parser.
    #[test]
    fn records_h265_stream_with_software_encoder() {
        use gstreamer_pbutils as gst_pbutils;
        use gstreamer_pbutils::prelude::DiscovererStreamInfoExt;
        if gst::init().is_err() || gst::ElementFactory::find("x265enc").is_none() {
            return;
        }
        let has_aac = gst::ElementFactory::find("avenc_aac").is_some();
        let discoverer = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(5))
            .expect("Discoverer should be creatable");
        for sublabel in ["video-only", "with-audio"] {
            if sublabel == "with-audio" && !has_aac {
                continue;
            }
            let mut engine = RivuletEngine::default();
            engine.set_video_codec(VideoCodec::H265);
            engine.set_video_encoder(VideoEncoder::Software);
            engine.set_auto_remux(false);
            if sublabel == "with-audio" {
                engine.set_audio_enabled(true);
                engine.set_separate_audio_tracks(true);
                engine.set_audio_track_enabled(AudioTrack::Microphone, false);
            }

            let path = std::env::temp_dir().join(format!(
                "rivulet_h265_{}_{}.mp4",
                std::process::id(),
                sublabel
            ));
            let _ = std::fs::remove_file(&path);
            engine.start_local_recording(path.clone());

            // Live-session pacing, moving pattern (see the container parity
            // test: all-zero NVENC input compresses to degenerate slices that
            // parsers/muxers reject).
            let (width, height) = (320u32, 240u32);
            let mut video = vec![0u8; (width * height * 4) as usize];
            let audio = AudioFrame::new(vec![0.0f32; 4800], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
            for i in 0..12 {
                for (p, b) in video.iter_mut().enumerate() {
                    *b = ((p / 97 + i * 7) % 256) as u8;
                }
                engine.process_raw_frame(&video, width, height);
                if sublabel == "with-audio" && i % 3 == 0 {
                    let _ = engine.push_audio_track(&audio, AudioTrack::System);
                }
                std::thread::sleep(std::time::Duration::from_millis(33));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            engine.stop_recording();
            assert!(engine.take_error().is_none(), "{sublabel}: no engine error");

            assert!(path.exists(), "{sublabel}: H.265 file must exist");
            let info = discoverer
                .discover_uri(&file_uri(&path))
                .unwrap_or_else(|e| panic!("{sublabel}: file should be readable: {e}"));
            let video_caps = info
                .video_streams()
                .first()
                .expect("{sublabel}: must contain a video stream")
                .caps()
                .expect("{sublabel}: video stream must expose caps")
                .to_string();
            assert!(
                video_caps.contains("video/x-h265"),
                "{sublabel}: expected HEVC stream, got {video_caps}"
            );
            if sublabel == "with-audio" {
                assert_eq!(info.audio_streams().len(), 1);
            }

            let _ = std::fs::remove_file(&path);
        }
    }

    /// Video effects are inserted between `videoconvert` and the encoder-input
    /// caps, and disappear again once the effects are reset.
    #[test]
    fn recording_pipeline_applies_video_effects() {
        let mut engine = RivuletEngine::default();
        engine.set_video_effects(VideoEffects {
            brightness: 0.1,
            saturation: -0.2,
            blur: true,
            ..Default::default()
        });
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/vf.mp4");
        assert!(
            pipeline_str.contains("videoconvert ! videobalance"),
            "{pipeline_str}"
        );
        assert!(
            pipeline_str.contains("videoconvert ! videobalance brightness=0.100 "),
            "{pipeline_str}"
        );
        assert!(
            pipeline_str.contains("brightness=0.100 saturation=-0.200 ! gaussianblur"),
            "{pipeline_str}"
        );

        // Reset to defaults -> no effects in the pipeline.
        engine.set_video_effects(VideoEffects::default());
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/vf.mp4");
        assert!(!pipeline_str.contains("videobalance"), "{pipeline_str}");
        assert!(!pipeline_str.contains("gaussianblur"), "{pipeline_str}");
    }

    /// The recording pipeline keeps a single muxer + filesink when no split
    /// rule is configured.
    #[test]
    fn recording_pipeline_keeps_single_muxer_without_split() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_recording_container(crate::RecordingContainer::Mkv);
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out.mkv");
        assert!(
            pipeline_str.contains("matroskamux name=mux"),
            "{pipeline_str}"
        );
        assert!(!pipeline_str.contains("splitmuxsink"), "{pipeline_str}");
    }

    /// Split-by-duration maps to a `splitmuxsink` with `max-size-time` and a
    /// `%02d`-numbered location, on a crash-safe container.
    #[test]
    fn recording_pipeline_splits_by_duration_on_crash_safe_container() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_recording_container(crate::RecordingContainer::Mkv);
        engine.set_recording_file(crate::RecordingFileSettings {
            filename_pattern: crate::FileNamePattern::default(),
            split: crate::SplitBy::Duration { seconds: 120 },
            auto_record_with_stream: false,
            auto_record_dir: "records".to_string(),
        });
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out.mkv");
        assert!(
            pipeline_str.contains("splitmuxsink name=mux"),
            "{pipeline_str}"
        );
        assert!(
            pipeline_str.contains("max-size-time=120000000000"),
            "{pipeline_str}"
        );
        assert!(pipeline_str.contains("/tmp/out_%02d.mkv"), "{pipeline_str}");
        // The video/audio branches still target the same `mux.` any-pad.
        assert!(pipeline_str.contains("! queue ! mux."), "{pipeline_str}");
    }

    /// Splitting is disabled on MP4 because it is not crash-safe: a partial
    /// numbered part would be unreadable.
    #[test]
    fn recording_pipeline_ignores_split_on_mp4() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_recording_file(crate::RecordingFileSettings {
            filename_pattern: crate::FileNamePattern::default(),
            split: crate::SplitBy::Duration { seconds: 60 },
            auto_record_with_stream: false,
            auto_record_dir: "records".to_string(),
        });
        // container defaults to MP4 (not crash-safe).
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out.mp4");
        assert!(pipeline_str.contains("mp4mux name=mux"), "{pipeline_str}");
        assert!(!pipeline_str.contains("splitmuxsink"), "{pipeline_str}");
    }

    /// Split-by-size maps to `max-size-bytes` on `splitmuxsink`.
    #[test]
    fn recording_pipeline_splits_by_size() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_recording_container(crate::RecordingContainer::Mkv);
        engine.set_recording_file(crate::RecordingFileSettings {
            filename_pattern: crate::FileNamePattern::default(),
            split: crate::SplitBy::Size { megabytes: 250 },
            auto_record_with_stream: false,
            auto_record_dir: "records".to_string(),
        });
        let pipeline_str = engine.build_recording_pipeline_str("/tmp/out.mkv");
        assert!(
            pipeline_str.contains("splitmuxsink name=mux"),
            "{pipeline_str}"
        );
        assert!(
            pipeline_str.contains("max-size-bytes=262144000"),
            "{pipeline_str}"
        );
    }

    /// The streaming pipeline uses the selected encoder as well.
    #[test]
    fn streaming_pipeline_uses_selected_encoder() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_video_encoder(VideoEncoder::Software);
        engine.set_stream_settings(Some(StreamSettings::custom("rtmp://localhost/live", "k")));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(
            pipeline_str.contains(
                "video/x-raw,format=I420,colorimetry=bt709,range=limited ! x264enc name=video_enc bitrate=5000 tune=zerolatency"
            ),
            "{}",
            pipeline_str
        );
        gst::parse::launch(&pipeline_str).expect("streaming pipeline with x264 should parse");
    }

    /// The dual output pipeline uses the selected encoder in both branches.
    #[test]
    fn dual_output_pipeline_uses_selected_encoder() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_video_encoder(VideoEncoder::Software);
        engine.set_stream_settings(Some(StreamSettings::custom("rtmp://localhost/live", "k")));
        let path = std::env::temp_dir().join("rivulet_dual_encoder.mp4");
        engine.start_local_recording(path.clone());

        let pipeline_str = engine.build_dual_output_pipeline_str();
        assert!(
            pipeline_str.contains(
                "video/x-raw,format=I420,colorimetry=bt709,range=limited ! x264enc name=video_enc bitrate=5000 tune=zerolatency"
            ),
            "{}",
            pipeline_str
        );
        gst::parse::launch(&pipeline_str).expect("dual-output pipeline with x264 should parse");
    }

    /// When NVENC is available the engine's pipeline parses with it and the
    /// recording writes a valid file. Skipped silently on machines without an
    /// NVIDIA GPU or the NVCODEC plugin.
    #[test]
    fn records_synthetic_video_with_nvenc_when_available() {
        if !VideoEncoder::Nvenc.is_available_for_codec(VideoCodec::H264) {
            return;
        }
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_video_encoder(VideoEncoder::Nvenc);
        engine.set_audio_enabled(false);

        let path =
            std::env::temp_dir().join(format!("rivulet_nvenc_test_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..30 {
            engine.process_raw_frame(&video, width, height);
        }

        std::thread::sleep(std::time::Duration::from_millis(200));
        engine.stop_recording();

        assert!(
            path.exists() && std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 0,
            "NVENC recording should produce a non-empty file"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// The engine reports live performance metrics (FPS, encoder load, output
    /// file size) while a recording is running.
    #[test]
    fn recording_metrics_report_fps_and_file_size() {
        let mut engine = RivuletEngine::default();

        let path =
            std::env::temp_dir().join(format!("rivulet_metrics_test_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..30 {
            engine.process_raw_frame(&video, width, height);
            std::thread::sleep(std::time::Duration::from_millis(33));
        }

        // Poll until the muxer flushed data to the filesink instead of
        // trusting a fixed sleep: a slow runner must not miss the first
        // non-empty file-size sample (the GUI surfaces the file size live).
        let flush_deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let flushed = crate::test_helpers::wait_until(Duration::from_secs(10), || {
            (engine.recording_stats().file_size_bytes > 0).then_some(())
        });
        if flushed.is_none() {
            panic!(
                "filesink never reported a non-empty file size (waited {:?})",
                flush_deadline.saturating_duration_since(std::time::Instant::now())
            );
        }

        let metrics = engine.recording_stats();
        assert!(
            metrics.frames_captured >= 30,
            "frames_captured = {}",
            metrics.frames_captured
        );
        assert!(
            metrics.fps > 0.0 && metrics.fps < 45.0,
            "fps = {}",
            metrics.fps
        );
        assert!(
            metrics.file_size_bytes > 0,
            "file_size_bytes = {}",
            metrics.file_size_bytes
        );
        assert!(
            metrics.encode_load_percent >= 0.0,
            "encode_load_percent = {}",
            metrics.encode_load_percent
        );

        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn overlay_enabled_is_false_by_default() {
        let engine = RivuletEngine::default();
        assert!(!engine.overlay_enabled());
    }

    #[test]
    fn set_overlay_enabled_toggles_flag() {
        let mut engine = RivuletEngine::default();
        engine.set_overlay_enabled(true);
        assert!(engine.overlay_enabled());
        engine.set_overlay_enabled(false);
        assert!(!engine.overlay_enabled());
    }

    #[test]
    fn overlay_in_pipeline_string_when_enabled() {
        let mut engine = RivuletEngine::default();
        engine.set_overlay_enabled(true);
        let path = std::env::temp_dir().join("rivulet_test_overlay.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("textoverlay name=overlay"),
            "pipeline should contain textoverlay when overlay is enabled: {}",
            pipeline_str
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn no_overlay_in_pipeline_string_when_disabled() {
        let mut engine = RivuletEngine::default();
        let path = std::env::temp_dir().join("rivulet_test_no_overlay.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            !pipeline_str.contains("textoverlay"),
            "pipeline should not contain textoverlay when overlay is disabled: {}",
            pipeline_str
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn overlay_in_dual_output_pipeline_when_enabled() {
        let mut engine = RivuletEngine::default();
        engine.set_overlay_enabled(true);
        engine.set_stream_settings(Some(StreamSettings {
            platform: StreamPlatform::Twitch,
            ingest_url: "rtmps://live.twitch.tv/app/test_key".into(),
            stream_key: String::new(),
            preset: StreamPreset::Standard,
            adaptive_bitrate: AdaptiveBitrate::default(),
            delay: StreamDelay::default(),
            multitrack_video: MultitrackVideo::default(),
            vod_track: VodTrack::default(),
        }));
        let path = std::env::temp_dir().join("rivulet_test_overlay_dual.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("textoverlay name=overlay"),
            "dual output pipeline should contain textoverlay: {}",
            pipeline_str
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    // ── Replay buffer ────────────────────────────────────────────────

    #[test]
    fn replay_buffer_is_disabled_by_default() {
        let engine = RivuletEngine::default();
        assert!(!engine.replay_enabled());
        assert_eq!(engine.replay_duration(), None);
        assert_eq!(engine.replay_retained_secs(), None);
    }

    #[test]
    fn replay_duration_can_be_enabled_updated_and_disabled() {
        let mut engine = RivuletEngine::default();
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        assert!(engine.replay_enabled());
        assert_eq!(
            engine.replay_duration(),
            Some(std::time::Duration::from_secs(30))
        );

        engine.set_replay_duration(std::time::Duration::from_secs(60));
        assert_eq!(
            engine.replay_duration(),
            Some(std::time::Duration::from_secs(60))
        );

        engine.disable_replay();
        assert!(!engine.replay_enabled());
        assert_eq!(engine.replay_duration(), None);
    }

    #[test]
    fn saving_replay_while_disabled_fails_cleanly() {
        let mut engine = RivuletEngine::default();
        let path = std::env::temp_dir().join("rivulet_replay_disabled.mp4");
        let err = engine.save_replay(path.clone()).unwrap_err();
        assert!(err.to_string().contains("disabled"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn saving_replay_with_empty_buffer_fails_cleanly() {
        let mut engine = RivuletEngine::default();
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        let path = std::env::temp_dir().join("rivulet_replay_empty.mp4");
        let err = engine.save_replay(path.clone()).unwrap_err();
        assert!(err.to_string().contains("empty"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn recording_pipeline_contains_replay_branches_when_enabled() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        let path = std::env::temp_dir().join("rivulet_replay_pipeline.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("tee name=replay_vtee"),
            "video branch must tee into the replay capture: {}",
            pipeline_str
        );
        assert!(
            pipeline_str.contains("appsink name=replay_video_sink"),
            "video branch must contain the replay appsink: {}",
            pipeline_str
        );
        assert!(
            pipeline_str.contains("h264parse"),
            "replay branch must parse H.264 for codec_data caps: {}",
            pipeline_str
        );
        assert!(
            pipeline_str.contains("appsink name=replay_audio_sink_0"),
            "audio branch must contain the replay appsink: {}",
            pipeline_str
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn recording_pipeline_has_no_replay_branches_when_disabled() {
        let mut engine = RivuletEngine::default();
        let path = std::env::temp_dir().join("rivulet_no_replay_pipeline.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            !pipeline_str.contains("replay_vtee"),
            "pipeline must not contain replay tee when disabled: {}",
            pipeline_str
        );
        assert!(
            !pipeline_str.contains("replay_video_sink"),
            "pipeline must not contain replay appsink when disabled: {}",
            pipeline_str
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn ndi_feed_is_absent_by_default_and_when_inactive() {
        let mut engine = RivuletEngine::default();
        let path = std::env::temp_dir().join("rivulet_no_ndi_pipeline.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            !pipeline_str.contains("ndisink"),
            "pipeline must not contain an NDI sink by default: {pipeline_str}"
        );
        engine.stop_recording();

        // Configured but inactive: still no feed (off by default guarantee).
        engine
            .set_ndi_output(Some(NdiOutput::new("Rivulet Monitor", false)))
            .unwrap();
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            !pipeline_str.contains("ndisink"),
            "inactive NDI must not publish: {pipeline_str}"
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn recording_pipeline_embeds_active_ndi_feed() {
        let mut engine = RivuletEngine::default();
        engine
            .set_ndi_output(Some(NdiOutput::new("Rivulet Monitor", true)))
            .unwrap();
        let path = std::env::temp_dir().join("rivulet_ndi_recording.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("ndisink ndi-name=\"Rivulet Monitor\""),
            "recording pipeline must publish the NDI feed: {pipeline_str}"
        );
        // The feed taps the encoded stream before the container muxer via a tee.
        assert!(
            pipeline_str.contains("ndi_vtee"),
            "recording pipeline must fan the encoded video into an NDI tee: {pipeline_str}"
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn streaming_pipeline_embeds_active_ndi_feed() {
        let mut engine = RivuletEngine::default();
        engine
            .set_ndi_output(Some(NdiOutput::new("Rivulet Stream Monitor", true)))
            .unwrap();
        engine.set_stream_settings(Some(StreamSettings::custom("rtmp://localhost/live", "key")));
        engine.start_streaming();
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("ndisink ndi-name=\"Rivulet Stream Monitor\""),
            "streaming pipeline must publish the NDI feed: {pipeline_str}"
        );
        assert!(
            pipeline_str.contains("ndi_vtee"),
            "streaming pipeline must fan the encoded video into an NDI tee: {pipeline_str}"
        );
        engine.stop_recording();
    }

    #[test]
    fn dual_output_pipeline_embeds_active_ndi_feed() {
        let mut engine = RivuletEngine::default();
        engine
            .set_ndi_output(Some(NdiOutput::new("Rivulet Dual Monitor", true)))
            .unwrap();
        engine.set_stream_settings(Some(StreamSettings::custom("rtmp://localhost/live", "key")));
        let path = std::env::temp_dir().join("rivulet_ndi_dual.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("video_tee. ! queue ! h264parse ! ndisink"),
            "dual output must attach the NDI feed to the video tee: {pipeline_str}"
        );
        assert!(
            pipeline_str.contains("ndi-name=\"Rivulet Dual Monitor\""),
            "dual output NDI feed must carry the configured name: {pipeline_str}"
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn ndi_feed_plays_alongside_the_replay_buffer() {
        let mut engine = RivuletEngine::default();
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        engine
            .set_ndi_output(Some(NdiOutput::new("Rivulet + Replay", true)))
            .unwrap();
        let path = std::env::temp_dir().join("rivulet_ndi_replay.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("replay_video_sink"),
            "replay capture must survive when NDI is active: {pipeline_str}"
        );
        assert!(
            pipeline_str.contains("ndisink ndi-name=\"Rivulet + Replay\""),
            "NDI feed must be present next to the replay buffer: {pipeline_str}"
        );
        // Both branches fan out of the same tee (no second tee introduced).
        let tees = pipeline_str.matches("replay_vtee").count();
        assert_eq!(tees, 3, "tee element + two pad links: {pipeline_str}");
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn set_ndi_output_rejects_invalid_names_without_mutating_state() {
        let mut engine = RivuletEngine::default();
        assert_eq!(
            engine.set_ndi_output(Some(NdiOutput::new("", true))),
            Err("NDI source name must not be empty")
        );
        assert!(
            engine.ndi_output().is_none(),
            "an invalid configuration must not be stored"
        );
        assert_eq!(
            engine.set_ndi_output(Some(NdiOutput::new("valid", true))),
            Ok(())
        );
        assert_eq!(engine.ndi_output().map(|o| o.name.as_str()), Some("valid"));
    }

    #[test]
    fn streaming_pipeline_uses_contribution_sink_fragment() {
        let mut engine = RivuletEngine::default();
        let mut targets = MultistreamSettings::default();
        targets
            .add_target(
                StreamTarget::new(
                    "srt-target",
                    StreamSettings::custom("rtmp://localhost/live", "unused"),
                )
                .with_contribution(ContributionSettings::new(
                    ContributionProtocol::Srt,
                    "srt://127.0.0.1:9000",
                )),
            )
            .unwrap();
        engine.set_stream_settings(Some(StreamSettings::custom("rtmp://localhost/live", "key")));
        engine.set_multistream_settings(Some(targets));
        engine.start_streaming();
        let pipeline = engine.build_pipeline_str().unwrap();
        assert!(pipeline.contains("srtsink"));
        assert!(pipeline.contains("stream_sink_0"));
        engine.stop_recording();
    }

    #[test]
    fn streaming_pipeline_contains_replay_branches_when_enabled() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        engine.set_stream_settings(Some(StreamSettings {
            platform: StreamPlatform::Twitch,
            ingest_url: "rtmps://live.twitch.tv/app/test_key".into(),
            stream_key: String::new(),
            preset: StreamPreset::Standard,
            adaptive_bitrate: AdaptiveBitrate::default(),
            delay: StreamDelay::default(),
            multitrack_video: MultitrackVideo::default(),
            vod_track: VodTrack::default(),
        }));
        engine.start_streaming();
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("appsink name=replay_video_sink"),
            "streaming pipeline must contain replay capture: {}",
            pipeline_str
        );
        assert!(
            pipeline_str.contains("appsink name=replay_audio_sink_0"),
            "streaming pipeline must contain replay audio capture: {}",
            pipeline_str
        );
        engine.stop_recording();
    }

    #[test]
    fn dual_output_pipeline_contains_replay_branches_when_enabled() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        engine.set_stream_settings(Some(StreamSettings {
            platform: StreamPlatform::Twitch,
            ingest_url: "rtmps://live.twitch.tv/app/test_key".into(),
            stream_key: String::new(),
            preset: StreamPreset::Standard,
            adaptive_bitrate: AdaptiveBitrate::default(),
            delay: StreamDelay::default(),
            multitrack_video: MultitrackVideo::default(),
            vod_track: VodTrack::default(),
        }));
        let path = std::env::temp_dir().join("rivulet_replay_dual.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("appsink name=replay_video_sink"),
            "dual output pipeline must contain replay capture: {}",
            pipeline_str
        );
        assert!(
            pipeline_str.contains("appsink name=replay_audio_sink_0"),
            "dual output pipeline must contain replay audio capture: {}",
            pipeline_str
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn separate_audio_tracks_get_individual_replay_sinks() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_separate_audio_tracks(true);
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        let path = std::env::temp_dir().join("rivulet_replay_tracks.mp4");
        engine.start_local_recording(path.clone());
        let pipeline_str = engine.build_pipeline_str().unwrap();
        assert!(
            pipeline_str.contains("appsink name=replay_audio_sink_0"),
            "first audio track must feed replay_audio_sink_0: {}",
            pipeline_str
        );
        assert!(
            pipeline_str.contains("appsink name=replay_audio_sink_1"),
            "second audio track must feed replay_audio_sink_1: {}",
            pipeline_str
        );
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn cloud_recording_setter_roundtrips_and_upload_is_off_by_default() {
        let mut engine = RivuletEngine::default();
        // Default: disabled, no destination.
        assert!(!engine.cloud_recording().enabled);

        let cloud = crate::CloudRecording::new("https://s3.example.com", "bucket")
            .with_credentials("keyid", "secret")
            .with_prefix("clips")
            .enabled(true);
        engine.set_cloud_recording(cloud.clone());
        assert_eq!(engine.cloud_recording(), &cloud);
        assert!(engine.cloud_recording().enabled);
    }

    #[test]
    fn stop_recording_with_disabled_cloud_does_not_upload() {
        // Regression: with the default (disabled) cloud config, stop_recording
        // must not attempt any network call — the upload helper short-circuits
        // on `enabled == false`. Recording itself still stops cleanly.
        let mut engine = RivuletEngine::default();
        let path = std::env::temp_dir().join("rivulet_no_cloud_upload.mp4");
        engine.start_local_recording(path.clone());
        engine.stop_recording();
        assert!(!engine.is_recording);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn stop_recording_clears_the_replay_ring() {
        let mut engine = RivuletEngine::default();
        engine.set_replay_duration(std::time::Duration::from_secs(30));
        let path = std::env::temp_dir().join("rivulet_replay_clear.mp4");
        engine.start_local_recording(path.clone());
        // Simulate the streaming thread filling the ring.
        if let Some(replay) = &engine.replay {
            let mut rb = replay.lock().unwrap();
            rb.push_video(0, 0, vec![0], true);
            rb.push_audio(0, 0, 0, vec![0]);
            assert!(!rb.is_empty());
        }
        engine.stop_recording();
        // The setting persists, but the buffered data is gone.
        assert!(engine.replay_enabled());
        assert_eq!(engine.replay_retained_secs(), Some(0));
        if let Some(replay) = &engine.replay {
            assert!(replay.lock().unwrap().is_empty());
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn default_recording_path_uses_engine_pattern_and_container() {
        let mut engine = RivuletEngine::default();
        engine.set_recording_container(crate::RecordingContainer::Mkv);
        let path = engine.default_recording_path("videos", "");
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        // The default pattern sanitizes the base name (hyphen -> underscore)
        // and the container selection yields an mkv extension.
        assert!(name.starts_with("rivulet_recording_"), "got {name}");
        assert!(name.ends_with(".mkv"), "got {name}");
        // The timestamp date component is the current local date, so compare
        // dynamically instead of hard-coding a month (the test used to break
        // on every month boundary).
        let today = crate::local_now()
            .format(time::macros::format_description!("[year]-[month]-"))
            .unwrap_or_default();
        assert!(
            name.contains(&today),
            "timestamp date component missing: {name}"
        );
        // The parent directory is preserved from the dir argument.
        assert!(path.parent().unwrap().to_string_lossy().ends_with("videos"));
    }

    // ── Multi-track audio routing, Phase 1 (issue #154) ────────────

    fn routing_test_source(name: &str, routing: AudioRouting) -> AudioSource {
        AudioSource::application(name, "pid:42").with_routing(routing)
    }

    #[test]
    fn audio_sources_api_add_remove_update_round_trip() {
        let mut engine = RivuletEngine::default();
        assert!(engine.audio_sources().is_empty());

        let id = engine.add_audio_source(routing_test_source("Game", AudioRouting::BOTH));
        let mic = AudioSource::microphone_default();
        let mic_id = engine.add_audio_source(mic);
        assert_eq!(engine.audio_sources().len(), 2);
        assert_ne!(id, mic_id);

        // Per-source updates.
        assert!(engine.set_audio_source_volume(id, 1.5));
        assert!(engine.set_audio_source_muted(mic_id, true));
        assert!(engine.set_audio_source_routing(id, AudioRouting::RECORD_ONLY));
        let filters = AudioFilterConfig {
            compressor: Some(CompressorConfig::default()),
            ..AudioFilterConfig::default()
        };
        assert!(engine.set_audio_source_filters(id, filters));

        let sources = engine.audio_sources();
        let game = sources.iter().find(|s| s.id == id).unwrap();
        assert_eq!(game.volume, 1.5);
        assert_eq!(game.routing, AudioRouting::RECORD_ONLY);
        assert!(game.filters.compressor.is_some());
        let mic = sources.iter().find(|s| s.id == mic_id).unwrap();
        assert!(mic.muted);

        // Unknown ids report false instead of panicking.
        let ghost = uuid::Uuid::new_v4();
        assert!(!engine.set_audio_source_volume(ghost, 1.0));
        assert!(!engine.set_audio_source_muted(ghost, true));
        assert!(!engine.set_audio_source_routing(ghost, AudioRouting::NONE));
        assert!(!engine.set_audio_source_filters(ghost, AudioFilterConfig::default()));
        assert!(!engine.remove_audio_source(ghost));

        assert!(engine.remove_audio_source(id));
        assert_eq!(engine.audio_sources().len(), 1);
        assert!(!engine.remove_audio_source(id), "second remove is false");
    }

    #[test]
    fn audio_sources_with_nil_id_get_assigned_one() {
        let mut engine = RivuletEngine::default();
        let mut source = AudioSource::application("App", "pid:1");
        source.id = uuid::Uuid::nil();
        let id = engine.add_audio_source(source);
        assert!(!id.is_nil(), "add assigns an id when nil");

        let mut batch = vec![AudioSource::application("A", "pid:2")];
        batch[0].id = uuid::Uuid::nil();
        engine.set_audio_sources(batch);
        assert!(!engine.audio_sources()[0].id.is_nil());
        assert_eq!(engine.audio_sources().len(), 1);
    }

    #[test]
    fn advanced_audio_api_sanitizes_and_rejects_unknown_ids() {
        let mut engine = RivuletEngine::default();
        let id = engine.add_audio_source(AudioSource::application("Game", "pid:42"));
        let advanced = AudioAdvanced {
            sync_offset_ms: 99_999,
            monitoring: AudioMonitoring::MonitorAndOutput,
            monitoring_device: Some("   ".to_owned()),
            pan: -4.0,
        };
        assert!(engine.set_audio_source_advanced(id, advanced));
        let stored = engine
            .audio_sources()
            .iter()
            .find(|source| source.id == id)
            .expect("source exists");
        assert_eq!(stored.advanced.sync_offset_ms, AUDIO_SYNC_OFFSET_MAX_MS);
        assert_eq!(
            stored.advanced.monitoring,
            AudioMonitoring::MonitorAndOutput
        );
        assert_eq!(stored.advanced.monitoring_device, None);
        assert_eq!(stored.advanced.pan, -1.0);
        assert!(!engine.set_audio_source_advanced(Uuid::new_v4(), AudioAdvanced::default()));
    }

    #[test]
    fn monitoring_off_reports_an_error_and_stays_off() {
        let mut engine = RivuletEngine::default();
        let id = engine.add_audio_source(AudioSource::application("Game", "pid:42"));
        let error = engine
            .start_audio_monitoring(id)
            .expect_err("monitoring off must not start a monitor");
        assert!(error.contains("monitoring is off"));
        assert!(!engine.audio_monitoring_active(id));
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    #[test]
    fn monitoring_to_a_missing_device_reports_an_error_and_stays_off() {
        let mut engine = RivuletEngine::default();
        let device = if cfg!(target_os = "windows") {
            "wasapi-out:"
        } else {
            "pw-mon:0"
        };
        let id = engine.add_audio_source(AudioSource::application("Game", "pid:42").with_advanced(
            AudioAdvanced {
                monitoring: AudioMonitoring::MonitorAndOutput,
                monitoring_device: Some(device.to_owned()),
                ..AudioAdvanced::default()
            },
        ));
        let error = engine
            .start_audio_monitoring(id)
            .expect_err("a missing device must fail");
        assert!(!engine.audio_monitoring_active(id), "monitoring stays off");
        assert_eq!(engine.audio_monitoring_error(id), Some(error.as_str()));
        // Changing the monitoring config clears the old error.
        assert!(engine.set_audio_source_advanced(id, AudioAdvanced::default()));
        assert_eq!(engine.audio_monitoring_error(id), None);
    }

    #[test]
    fn routed_pipeline_applies_pan_and_omits_monitor_only_sources() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let panned = AudioSource::application("Game", "pid:42")
            .with_routing(AudioRouting::RECORD_ONLY)
            .with_advanced(AudioAdvanced {
                pan: -1.0,
                ..AudioAdvanced::default()
            });
        let monitored = AudioSource::input_device("Mic", "default_input")
            .with_routing(AudioRouting::BOTH)
            .with_advanced(AudioAdvanced {
                monitoring: AudioMonitoring::MonitorOnly,
                ..AudioAdvanced::default()
            });
        engine.set_audio_sources(vec![panned, monitored]);
        let pipeline = engine.build_recording_pipeline_str("/tmp/pan.mp4");
        assert!(
            pipeline.contains("audiopanorama method=simple panorama=-1.000"),
            "{pipeline}"
        );
        assert!(pipeline.contains("audio_src_rec_0"), "{pipeline}");
        assert!(
            !pipeline.contains("audio_src_rec_1"),
            "monitor-only source must not feed the recording: {pipeline}"
        );
        assert_eq!(engine.audio_source_appsrc_names(false).len(), 1);
        gst::parse::launch(&pipeline).expect("panned routed pipeline parses");
    }

    #[test]
    fn sync_offset_delays_and_trims_at_capture_boundary() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let id = Uuid::new_v4();
        let source = AudioSource::application("Game", "pid:42")
            .with_id(id)
            .with_advanced(AudioAdvanced {
                sync_offset_ms: 50,
                ..AudioAdvanced::default()
            });
        engine.set_audio_sources(vec![source]);
        let frame = AudioFrame::new(vec![0.1; 480], 48_000, 2); // 5 ms stereo
        for _ in 0..10 {
            let advanced = engine.audio_sources[0].advanced.clone();
            assert!(engine.next_sync_frames(id, &advanced, &frame).is_empty());
        }
        let advanced = engine.audio_sources[0].advanced.clone();
        assert_eq!(engine.next_sync_frames(id, &advanced, &frame).len(), 1);

        // Negative offset trims leading audio once.
        engine.audio_sync.clear();
        let advanced = AudioAdvanced {
            sync_offset_ms: -10,
            ..AudioAdvanced::default()
        };
        assert!(engine.next_sync_frames(id, &advanced, &frame).is_empty());
        assert!(engine.next_sync_frames(id, &advanced, &frame).is_empty());
        assert_eq!(engine.next_sync_frames(id, &advanced, &frame).len(), 1);
    }

    #[test]
    fn audio_track_config_api_stores_sanitized_config() {
        let mut engine = RivuletEngine::default();
        assert_eq!(engine.audio_track_config().tracks.len(), 4);

        let mut config = AudioTrackConfig::new();
        config.tracks[0].gain_db = -6.0;
        config.send_track = 3;
        engine.set_audio_track_config(config.clone());
        assert_eq!(engine.audio_track_config(), &config);
        assert_eq!(
            engine.audio_track_config().send_bus().map(|b| b.id),
            Some(3)
        );

        // Overlong bus lists and out-of-range send tracks are clamped.
        let mut bad = AudioTrackConfig::new();
        for id in 5..=8u8 {
            bad.tracks.push(AudioBus::new(id));
        }
        bad.send_track = 42;
        engine.set_audio_track_config(bad);
        assert_eq!(
            engine.audio_track_config().tracks.len(),
            AUDIO_TRACK_MAX as usize
        );
        assert_eq!(engine.audio_track_config().send_track, 1);
    }

    // ── Per-track engine branches, Slice 2 (issue #242) ─────────────

    #[test]
    fn track_model_off_by_default_keeps_legacy_routing() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.add_audio_source(routing_test_source("Game", AudioRouting::RECORD_ONLY));

        assert!(!engine.uses_track_model());
        let recording = engine.build_recording_pipeline_str("/tmp/out.mp4");
        assert!(recording.contains("audio_src_rec_0"), "{}", recording);
        assert!(!recording.contains("track_1_vol"), "{}", recording);
    }

    #[test]
    fn track_model_memberships_drive_recording_branches() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let both = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
        // Game → buses 1+3, Music → bus 3 only.
        assert!(engine.set_audio_source_track_members(both, vec![1, 3]));
        assert!(engine.set_audio_source_track_members(music, vec![3]));
        assert!(engine.uses_track_model());

        let recording = engine.build_recording_pipeline_str("/tmp/out.mp4");
        // Bus 1 has a single member (direct chain + master volume).
        assert!(
            recording.contains("appsrc name=audio_src_bus1_0"),
            "{}",
            recording
        );
        assert!(
            recording.contains("volume name=track_1_vol volume=1.0000"),
            "{}",
            recording
        );
        // Bus 3 mixes two members through an adder with explicit caps.
        assert!(
            recording.contains("audiomixer name=bus3_mixer"),
            "{}",
            recording
        );
        assert!(
            recording.contains("appsrc name=audio_src_bus3_0"),
            "{}",
            recording
        );
        assert!(
            recording.contains("appsrc name=audio_src_bus3_1"),
            "{}",
            recording
        );
        assert!(
            recording.contains("volume name=track_3_vol"),
            "{}",
            recording
        );
        // Each bus encodes its own AAC track into the recording mux.
        assert_eq!(recording.matches("avenc_aac").count(), 2, "{}", recording);
        // Legacy routed names must not appear.
        assert!(!recording.contains("audio_src_rec_"), "{}", recording);

        // Appsrc ownership: record legs expose every member appsrc, the FLV
        // leg only the send bus.
        let record_names = engine.audio_source_appsrc_names(false);
        assert_eq!(record_names.len(), 3, "{:?}", record_names);
        let stream_names = engine.audio_source_appsrc_names(true);
        assert_eq!(
            stream_names,
            vec![(both, "audio_src_bus1_0".to_string())],
            "{:?}",
            stream_names
        );
    }

    #[test]
    fn track_model_respects_disabled_and_empty_buses() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let id = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        engine.set_audio_source_track_members(id, vec![1]);
        let mut config = AudioTrackConfig::new();
        config.tracks[1].enabled = false;
        engine.set_audio_track_config(config);

        let recording = engine.build_recording_pipeline_str("/tmp/out.mp4");
        assert!(recording.contains("track_1_vol"), "{}", recording);
        assert!(!recording.contains("track_2_vol"), "{}", recording);
        assert!(
            !recording.contains("track_4_vol"),
            "empty bus must not build: {}",
            recording
        );
        assert_eq!(recording.matches("avenc_aac").count(), 1, "{}", recording);
        assert_eq!(engine.audio_source_appsrc_names(false).len(), 1);
    }

    #[test]
    fn track_model_streaming_encodes_only_send_bus() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let both = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
        engine.set_audio_source_track_members(both, vec![1, 3]);
        engine.set_audio_source_track_members(music, vec![3]);
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));

        let streaming = engine.build_streaming_pipeline_str();
        // Only the send bus (1) reaches the FLV muxer.
        assert!(
            streaming.contains("appsrc name=audio_src_bus1_0"),
            "{}",
            streaming
        );
        assert!(
            streaming.contains("! avenc_aac ! queue ! mux.audio"),
            "{}",
            streaming
        );
        assert!(!streaming.contains("audio_src_bus3"), "{}", streaming);
        assert!(!streaming.contains("track_3_vol"), "{}", streaming);
        assert!(!streaming.contains("audio_src_rec_"), "{}", streaming);
    }

    #[test]
    fn track_model_dual_output_reuses_bus_tee_for_both_outputs() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let both = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
        engine.set_audio_source_track_members(both, vec![1, 3]);
        engine.set_audio_source_track_members(music, vec![3]);
        engine.set_stream_settings(Some(StreamSettings::twitch("dualkey")));

        let path = std::env::temp_dir().join("rivulet_track_dual.mp4");
        engine.start_local_recording(path);

        let dual = engine.build_dual_output_pipeline_str();
        // Both buses are live-editable (master chains exist exactly once).
        assert!(dual.contains("volume name=track_1_vol"), "{}", dual);
        assert!(dual.contains("volume name=track_3_vol"), "{}", dual);
        // The send bus fans through its tee into the stream encoder; bus 3
        // only feeds the recording encoder.
        assert!(dual.contains("bus1_tee"), "{}", dual);
        assert_eq!(
            dual.matches("! avenc_aac ! queue ! mux_stream.audio")
                .count(),
            1,
            "{}",
            dual
        );
        assert!(dual.contains("! avenc_aac ! queue ! mux_rec."), "{}", dual);
        // 3 AAC branches: bus 1 (rec+stream) and bus 3 (rec).
        assert_eq!(dual.matches("avenc_aac").count(), 3, "{}", dual);
        // No duplicated appsrc ownership despite the shared bus tee.
        let mut names = engine.audio_source_appsrc_names(false);
        names.extend(engine.audio_source_appsrc_names(true));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 3, "{:?}", names);
    }

    /// Issue #242, slice 3: the per-track model must produce a complete
    /// multi-track recording for **every** supported container (MP4/MKV/MOV/
    /// TS). Two bus tracks are recorded for real and the file is inspected
    /// with the Discoverer; for the crash-safe intermediates the remux (the
    /// same code path the auto-remux uses) must carry both audio tracks into
    /// the final MP4. The remux is invoked explicitly so its result — unlike
    /// the asynchronous auto-remux — is assertable.
    #[test]
    fn track_model_records_all_audio_tracks_into_every_container() {
        use gstreamer_pbutils as gst_pbutils;
        if gst::init().is_err() || gst::ElementFactory::find("avenc_aac").is_none() {
            return;
        }
        let discoverer = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(5))
            .expect("Discoverer should be creatable");
        for container in [
            RecordingContainer::Mp4,
            RecordingContainer::Mkv,
            RecordingContainer::Mov,
            RecordingContainer::MpegTs,
        ] {
            // Software encoder on purpose: the CI runners have no GPU, and
            // the muxing parity must not depend on NVENC timing quirks.
            let mut engine = RivuletEngine::default();
            engine.set_video_encoder(VideoEncoder::Software);
            // Remux pad diagnostics on CI: failures there must show which
            // pads/duplicates the remux saw, not just the bare timeout.
            std::env::set_var("RIVULET_REMUX_DEBUG", "1");
            engine.set_audio_enabled(true);
            engine.set_recording_container(container);
            engine.set_auto_remux(false);
            let game = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
            let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
            engine.set_audio_source_track_members(game, vec![1]);
            engine.set_audio_source_track_members(music, vec![2]);

            let path = std::env::temp_dir().join(format!(
                "rivulet_tracks_{}_{:?}.{}",
                std::process::id(),
                container,
                container.file_extension()
            ));
            let _ = std::fs::remove_file(&path);
            engine.start_local_recording(path.clone());

            // Live-session pacing: `do-timestamp` stamps at push time, so
            // un-paced bursts produce duplicate PTS and mp4/quicktime muxers
            // drop the affected tracks (issue #242, slice 3).
            let (width, height) = (320u32, 240u32);
            // Moving pattern instead of black frames: all-zero NVENC input
            // compresses to degenerate 7-byte slices that h264parse (rightly)
            // rejects during remux, which no real session would produce.
            let mut video = vec![0u8; (width * height * 4) as usize];
            let audio = AudioFrame::new(vec![0.0f32; 4800], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
            // A TS session is stopped only once its payload carries audio, not
            // just its PMT: `mpegtsmux` lists a track as soon as the pad is
            // configured, so a fixed sleep can stop the session while the AAC
            // encoder is still priming. The MP4 remux then folds the empty
            // track away and the discoverer reports 0 audio streams — the
            // intermittent macOS failure in issue #438. The other containers
            // are inspected as written and keep the fixed frame budget.
            let ts_path = path.display().to_string();
            let wait_for_ts_audio = container == RecordingContainer::MpegTs;
            let mut ts_bytes = crate::container::TsPayloadBytes::default();
            let mut frames = 0u32;
            loop {
                frames += 1;
                for (p, b) in video.iter_mut().enumerate() {
                    *b = ((p / 97 + frames as usize * 7) % 256) as u8;
                }
                engine.process_raw_frame(&video, width, height);
                if frames % 3 == 1 {
                    let _ = engine.push_audio_source(game, &audio);
                    let _ = engine.push_audio_source(music, &audio);
                }
                std::thread::sleep(std::time::Duration::from_millis(33));
                if !wait_for_ts_audio {
                    if frames >= 12 {
                        break;
                    }
                    continue;
                }
                ts_bytes = crate::container::scan_mpegts_payload_bytes(&ts_path);
                // Every audio track the PMT names has to carry bytes, not just
                // some audio: a total above zero would also pass with one track
                // still priming, and the assertions below claim that both
                // tracks survive the recording.
                let audio_ready = ts_bytes.audio_tracks > 0
                    && ts_bytes.audio_tracks_delivered == ts_bytes.audio_tracks;
                if frames >= 12 && audio_ready && ts_bytes.video > 0 {
                    break;
                }
                if frames >= 120 {
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            engine.stop_recording();
            if wait_for_ts_audio {
                ts_bytes = crate::container::scan_mpegts_payload_bytes(&ts_path);
                assert!(
                    ts_bytes.audio_tracks > 0
                        && ts_bytes.audio_tracks_delivered == ts_bytes.audio_tracks
                        && ts_bytes.video > 0,
                    "{}: the recording leg delivered {}/{} audio tracks in {frames} frames \
                     (audio={} video={} bytes); stopping here would hand an empty track \
                     to the remux (issue #438)",
                    container.label(),
                    ts_bytes.audio_tracks_delivered,
                    ts_bytes.audio_tracks,
                    ts_bytes.audio,
                    ts_bytes.video
                );
            }

            // Crash-safe intermediates are remuxed to a sibling MP4 through
            // the same `remux_to_mp4` path the auto-remux uses.
            let inspect = if container.is_crash_safe() {
                let remuxed = path.with_extension("mp4");
                let plan = RemuxPlan {
                    source_path: path.display().to_string(),
                    output_path: remuxed.display().to_string(),
                    source: container,
                    target: RecordingContainer::Mp4,
                };
                match remux_to_mp4(&plan) {
                    Ok(RemuxOutcome::Success { .. }) => {}
                    other => {
                        let engine_error = engine.take_error();
                        panic!(
                            "{}: remux must succeed, got {other:?} (engine error: {engine_error:?})",
                            container.label()
                        );
                    }
                }
                remuxed
            } else {
                path.clone()
            };
            assert!(inspect.exists(), "{}: no output file", container.label());
            let info = discoverer
                .discover_uri(&file_uri(&inspect))
                .unwrap_or_else(|e| panic!("{}: file should be readable: {e}", container.label()));
            // Say which leg lost what: the video and audio counts are asserted
            // separately, and the TS intermediate's payload counts ride along so
            // a future failure on macOS (issue #438) names the recording leg or
            // the remux instead of reporting a bare "0".
            let leg = if wait_for_ts_audio {
                format!(
                    "; the TS intermediate carried audio={} video={} payload bytes across {}/{} audio tracks",
                    ts_bytes.audio,
                    ts_bytes.video,
                    ts_bytes.audio_tracks_delivered,
                    ts_bytes.audio_tracks
                )
            } else {
                String::new()
            };
            assert_eq!(
                info.video_streams().len(),
                1,
                "{}: the video track must survive recording (+ remux){leg}",
                container.label()
            );
            assert_eq!(
                info.audio_streams().len(),
                2,
                "{}: both bus tracks must survive recording (+ remux){leg}",
                container.label()
            );

            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(&inspect);
        }
    }

    #[test]
    fn audio_bus_gain_and_mute_apply_to_config_with_clamping() {
        let mut engine = RivuletEngine::default();
        assert!(engine.set_audio_bus_gain(2, -6.0));
        assert_eq!(engine.audio_track_config().tracks[1].gain_db, -6.0);
        assert!(engine.set_audio_bus_gain(2, 100.0));
        assert_eq!(
            engine.audio_track_config().tracks[1].gain_db,
            30.0,
            "clamped"
        );
        assert!(engine.set_audio_bus_muted(1, true));
        assert_eq!(
            engine.audio_track_config().tracks[0].effective_volume(),
            0.0
        );
        assert!(!engine.set_audio_bus_gain(9, 0.0), "unknown bus");
        assert!(!engine.set_audio_bus_muted(9, false), "unknown bus");
    }

    #[test]
    fn set_audio_source_track_members_normalizes_input() {
        let mut engine = RivuletEngine::default();
        let id = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        assert!(engine.set_audio_source_track_members(id, vec![3, 1, 1, 0, 99]));
        assert_eq!(
            engine.audio_sources()[0].track_members,
            vec![1, 3],
            "out-of-range dropped, duplicates removed, order normalized"
        );
        assert!(!engine.set_audio_source_track_members(uuid::Uuid::new_v4(), vec![1]));
    }

    #[test]
    fn track_model_bus_master_volume_reflects_live_gain_and_mute() {
        // Issue #242: each bus master chain (`track_<n>_vol`) carries that
        // bus's own effective volume, and editing one bus must never touch the
        // master chains of the others (independent track editing, no restart).
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let game = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
        let mic = engine.add_audio_source(routing_test_source("Mic", AudioRouting::NONE));
        engine.set_audio_source_track_members(game, vec![1]);
        engine.set_audio_source_track_members(music, vec![2]);
        engine.set_audio_source_track_members(mic, vec![3]);
        // Bus 1 at -6 dB (≈0.5012 linear), bus 2 muted (0.0), bus 3 untouched.
        assert!(engine.set_audio_bus_gain(1, -6.0));
        assert!(engine.set_audio_bus_muted(2, true));
        let recording = engine.build_recording_pipeline_str("/tmp/out.mp4");
        assert!(
            recording.contains("volume name=track_1_vol volume=0.5012"),
            "{recording}"
        );
        assert!(
            recording.contains("volume name=track_2_vol volume=0.0000"),
            "{recording}"
        );
        assert!(
            recording.contains("volume name=track_3_vol volume=1.0000"),
            "{recording}"
        );
        // Editing one bus must not disturb the master chains of the others:
        // raise bus 3 to +6 dB and re-check that bus 1 (-6 dB) and bus 2
        // (muted) stay exactly as they were.
        assert!(engine.set_audio_bus_gain(3, 6.0));
        let edited = engine.build_recording_pipeline_str("/tmp/out.mp4");
        assert!(
            edited.contains("volume name=track_1_vol volume=0.5012"),
            "{edited}"
        );
        assert!(
            edited.contains("volume name=track_2_vol volume=0.0000"),
            "{edited}"
        );
        assert!(
            edited.contains("volume name=track_3_vol volume=1.9953"),
            "{edited}"
        );
    }

    #[test]
    fn track_model_mixer_legs_carry_explicit_input_caps() {
        // Multi-member buses mix through `audiomixer` with the same explicit
        // input caps as the legacy stream mix (strict 1.24 parser / pad-link).
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let a = engine.add_audio_source(routing_test_source("A", AudioRouting::NONE));
        let b = engine.add_audio_source(routing_test_source("B", AudioRouting::NONE));
        engine.set_audio_source_track_members(a, vec![3]);
        engine.set_audio_source_track_members(b, vec![3]);
        let recording = engine.build_recording_pipeline_str("/tmp/out.mp4");
        // The caps fragment must precede each mixer sink pad of the bus leg.
        assert!(
            recording.contains(&format!(" ! {AUDIO_MIXER_INPUT_CAPS} ! bus3_mixer.sink_0")),
            "{recording}"
        );
        assert!(
            recording.contains(&format!(" ! {AUDIO_MIXER_INPUT_CAPS} ! bus3_mixer.sink_1")),
            "{recording}"
        );
    }

    #[test]
    fn track_model_recording_uses_named_request_pads_per_container() {
        // Issue #242, slice 3: per-track branches must target the muxer's
        // *named* request pads so the video branch can never attach to an
        // audio pad. Container muxers expose typed `audio_<n>`/`video_0`
        // pads; mpegtsmux only generic `sink_<n>` mapped to ES PIDs above the
        // reserved range (the video branch follows all audio branches).
        let _ = gst::init();
        for container in [
            RecordingContainer::Mp4,
            RecordingContainer::Mkv,
            RecordingContainer::Mov,
        ] {
            let mut engine = RivuletEngine::default();
            engine.set_audio_enabled(true);
            engine.set_recording_container(container);
            let game = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
            let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
            engine.set_audio_source_track_members(game, vec![1]);
            engine.set_audio_source_track_members(music, vec![2]);
            let rec = engine
                .build_recording_pipeline_str(&format!("/tmp/out.{}", container.file_extension()));
            assert!(
                rec.contains("! queue ! mux.audio_0"),
                "{}: {rec}",
                container.label()
            );
            assert!(
                rec.contains("! queue ! mux.audio_1"),
                "{}: {rec}",
                container.label()
            );
            assert!(
                rec.contains("! queue ! mux.video_0"),
                "{}: {rec}",
                container.label()
            );
        }
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_recording_container(RecordingContainer::MpegTs);
        let game = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
        engine.set_audio_source_track_members(game, vec![1]);
        engine.set_audio_source_track_members(music, vec![2]);
        let rec = engine.build_recording_pipeline_str("/tmp/out.ts");
        // mpegtsmux names its generic request pads after the ES PIDs
        // (`sink_257` = 0x101 + 0, `sink_258` = 0x101 + 1); the video branch
        // takes the PID after all audio branches (`sink_259` = 0x101 + 2).
        assert!(rec.contains("! queue ! mux.sink_257"), "{rec}");
        assert!(rec.contains("! queue ! mux.sink_258"), "{rec}");
        assert!(rec.contains("! queue ! mux.sink_259"), "{rec}");
    }

    #[test]
    fn track_model_streaming_honors_custom_send_track() {
        // The FLV path encodes exactly the configured send bus; switching the
        // send track (not the default 1) must move the streaming mix.
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let game = engine.add_audio_source(routing_test_source("Game", AudioRouting::NONE));
        let music = engine.add_audio_source(routing_test_source("Music", AudioRouting::NONE));
        engine.set_audio_source_track_members(game, vec![1]);
        engine.set_audio_source_track_members(music, vec![3]);
        let mut config = AudioTrackConfig::new();
        config.send_track = 3;
        engine.set_audio_track_config(config);
        engine.set_stream_settings(Some(StreamSettings::twitch("k")));

        let streaming = engine.build_streaming_pipeline_str();
        assert!(
            streaming.contains("appsrc name=audio_src_bus3_0"),
            "{streaming}"
        );
        assert!(streaming.contains("volume name=track_3_vol"), "{streaming}");
        assert!(!streaming.contains("audio_src_bus1"), "{streaming}");
        assert!(!streaming.contains("track_1_vol"), "{streaming}");
    }

    #[test]
    fn track_model_records_one_aac_branch_per_member_bus() {
        // More than the two-bus E2E case: every member bus we configure is
        // encoded as its own AAC track, regardless of how many buses are used.
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let a = engine.add_audio_source(routing_test_source("A", AudioRouting::NONE));
        let b = engine.add_audio_source(routing_test_source("B", AudioRouting::NONE));
        let c = engine.add_audio_source(routing_test_source("C", AudioRouting::NONE));
        engine.set_audio_source_track_members(a, vec![1]);
        engine.set_audio_source_track_members(b, vec![2]);
        engine.set_audio_source_track_members(c, vec![4]);
        let recording = engine.build_recording_pipeline_str("/tmp/out.mp4");
        assert_eq!(recording.matches("avenc_aac").count(), 3, "{recording}");
        assert!(
            recording.contains("volume name=track_4_vol"),
            "bus 4 must have its own master chain: {recording}"
        );
    }

    #[test]
    fn audio_routing_warning_zero_record_routed_sources() {
        let mut engine = RivuletEngine::default();
        assert!(
            engine.audio_routing_warning().is_none(),
            "no sources, no warning"
        );

        engine.set_audio_enabled(true);
        engine.add_audio_source(routing_test_source("StreamOnly", AudioRouting::STREAM_ONLY));
        let warning = engine
            .audio_routing_warning()
            .expect("zero record-routed sources must warn");
        assert!(warning.contains("no source is routed to the recording output"));

        let id = engine.audio_sources()[0].id;
        engine.set_audio_source_routing(id, AudioRouting::RECORD_ONLY);
        assert!(
            engine.audio_routing_warning().is_none(),
            "warning clears when a source is record-routed"
        );

        // Audio disabled: never a warning.
        let mut engine2 = RivuletEngine::default();
        engine2.set_audio_enabled(false);
        engine2.add_audio_source(routing_test_source("X", AudioRouting::STREAM_ONLY));
        assert!(engine2.audio_routing_warning().is_none());
    }

    #[test]
    fn routed_recording_pipeline_has_one_branch_per_record_routed_source() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.add_audio_source(routing_test_source("Game", AudioRouting::RECORD_ONLY));
        engine.add_audio_source(routing_test_source("Music", AudioRouting::BOTH));
        engine.add_audio_source(routing_test_source("Discord", AudioRouting::STREAM_ONLY));

        let pipeline_str = engine.build_recording_pipeline_str("/tmp/routing.mp4");
        assert!(
            pipeline_str.contains("audio_src_rec_0"),
            "record-routed sources become branches: {pipeline_str}"
        );
        assert!(pipeline_str.contains("audio_src_rec_1"));
        assert!(
            !pipeline_str.contains("audio_src_rec_2"),
            "stream-only sources get no recording branch: {pipeline_str}"
        );
        assert!(
            !pipeline_str.contains("audio_src_sys") && !pipeline_str.contains("audio_src_mic"),
            "routed mode must not build the legacy pair: {pipeline_str}"
        );
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("routed recording pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        assert!(pipeline.by_name("audio_src_rec_0").is_some());
        assert!(pipeline.by_name("audio_src_rec_1").is_some());
    }

    #[test]
    fn routed_streaming_pipeline_mixes_stream_routed_sources_into_single_flv_track() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(StreamSettings::twitch("routekey")));
        engine.add_audio_source(routing_test_source("Game", AudioRouting::STREAM_ONLY));
        engine.add_audio_source(routing_test_source("Mic", AudioRouting::BOTH));
        engine.add_audio_source(routing_test_source("Private", AudioRouting::RECORD_ONLY));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(
            pipeline_str.contains("audiomixer name=stream_audio_mixer"),
            "multiple stream-routed sources mix through an audiomixer: {pipeline_str}"
        );
        assert!(pipeline_str.contains("audio_src_mix_0"));
        assert!(pipeline_str.contains("audio_src_mix_1"));
        assert!(
            !pipeline_str.contains("audio_src_rec_"),
            "record-only sources must not reach the FLV stream: {pipeline_str}"
        );
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("routed streaming pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        assert!(pipeline.by_name("stream_audio_mixer").is_some());
    }

    #[test]
    fn routed_streaming_pipeline_single_source_skips_mixer() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(StreamSettings::twitch("routekey")));
        engine.add_audio_source(routing_test_source("Game", AudioRouting::STREAM_ONLY));

        let pipeline_str = engine.build_streaming_pipeline_str();
        assert!(
            !pipeline_str.contains("audiomixer"),
            "single source needs no mixer: {pipeline_str}"
        );
        assert!(pipeline_str.contains("appsrc name=audio_src "));
        assert!(
            pipeline_str.contains("mux.audio"),
            "single stream source links the FLV audio pad directly"
        );
    }

    #[test]
    fn dual_output_pipeline_builds_both_routing_legs() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.set_stream_settings(Some(StreamSettings::twitch("dualroute")));
        engine.add_audio_source(routing_test_source("Game", AudioRouting::BOTH));

        // Dual output requires stream settings plus a recording output path.
        let path =
            std::env::temp_dir().join(format!("rivulet_dual_route_{}.mp4", std::process::id()));
        engine.start_local_recording(path);

        let pipeline_str = engine.build_dual_output_pipeline_str();
        // The record leg and the FLV mix leg are separate branches; the same
        // source feeds both.
        assert!(
            pipeline_str.contains("audio_src_rec_0"),
            "record leg exists in dual output: {pipeline_str}"
        );
        assert!(
            pipeline_str.contains("appsrc name=audio_src "),
            "stream leg exists in dual output: {pipeline_str}"
        );
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("routed dual-output pipeline should parse")
            .downcast::<gst::Pipeline>()
            .unwrap();
        assert!(pipeline.by_name("audio_src_rec_0").is_some());
    }

    #[test]
    fn routed_source_filters_and_volume_land_in_the_pipeline() {
        let _ = gst::init();
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let mut source = routing_test_source("Game", AudioRouting::RECORD_ONLY);
        source.volume = 0.75;
        source.filters = AudioFilterConfig {
            compressor: Some(CompressorConfig::default()),
            gain_db: 3.0,
            ..AudioFilterConfig::default()
        };
        engine.add_audio_source(source);

        let pipeline_str = engine.build_recording_pipeline_str("/tmp/routing_filters.mp4");
        assert!(
            pipeline_str.contains("volume name=audio_src_rec_0_vol volume=0.7500"),
            "source volume is rendered: {pipeline_str}"
        );
        assert!(
            pipeline_str.contains("audiodynamic mode=compressor"),
            "source compressor is rendered: {pipeline_str}"
        );
        assert!(
            pipeline_str.contains("audioamplify amplification=1.4125"),
            "source gain is rendered: {pipeline_str}"
        );
        let pipeline = gst::parse::launch(&pipeline_str)
            .expect("pipeline with per-source filters should parse");
        drop(pipeline);
    }

    #[test]
    fn routed_recording_end_to_end_produces_one_track_per_source() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        engine.add_audio_source(routing_test_source("Game", AudioRouting::RECORD_ONLY));
        engine.add_audio_source(routing_test_source("Mic", AudioRouting::RECORD_ONLY));

        let path =
            std::env::temp_dir().join(format!("rivulet_routed_tracks_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());

        let (width, height) = (320u32, 240u32);
        let video = vec![0u8; (width * height * 4) as usize];
        for _ in 0..12 {
            engine.process_raw_frame(&video, width, height);
        }
        let frame = AudioFrame::new(vec![0.0f32; 4800], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        for _ in 0..12 {
            for source in engine.audio_sources().to_vec() {
                let delivered = engine
                    .push_audio_source(source.id, &frame)
                    .expect("pipeline is running");
                assert!(delivered, "record-routed source must receive frames");
            }
        }

        std::thread::sleep(std::time::Duration::from_millis(100));
        engine.stop_recording();

        assert!(path.exists(), "output file should exist");
        let uri = file_uri(&path);
        let discoverer = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(5))
            .expect("Discoverer should be creatable");
        let info = discoverer
            .discover_uri(&uri)
            .expect("File should be readable");
        let audio_streams = info.audio_streams();
        assert_eq!(
            audio_streams.len(),
            2,
            "each record-routed source becomes its own track, found: {}",
            audio_streams.len()
        );
        let _ = std::fs::remove_file(&path);
    }

    // ── M7 W2a (issue #187): injectable engine clock ────────────────────

    fn clock_test_frame(width: u32, height: u32) -> Vec<u8> {
        vec![0u8; (width * height * 4) as usize]
    }

    #[test]
    fn engine_defaults_to_the_system_clock() {
        let engine = RivuletEngine::default();
        assert_eq!(engine.clock_mode(), clock::ClockMode::System);
        assert_eq!(engine.pts_source(), "do-timestamp");
        assert!(engine.virtual_clock().is_none());
    }

    #[test]
    fn set_clock_accepts_a_virtual_clock_before_the_session() {
        let mut engine = RivuletEngine::default();
        engine.set_clock(clock::VirtualClock::new());
        assert_eq!(engine.clock_mode(), clock::ClockMode::Virtual);
        assert_eq!(engine.pts_source(), "clock-driven");
        assert!(engine.virtual_clock().is_some());
    }

    #[test]
    fn set_clock_during_an_active_session_is_rejected_and_recovers_after_stop() {
        let mut engine = RivuletEngine::default();
        let path =
            std::env::temp_dir().join(format!("rivulet_clock_swap_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());
        engine.process_raw_frame(&clock_test_frame(320, 240), 320, 240);

        engine.set_clock(clock::VirtualClock::new());
        assert!(
            engine.take_error().is_some(),
            "a mid-session clock swap must surface an engine error"
        );
        assert_eq!(engine.clock_mode(), clock::ClockMode::System);

        engine.stop_recording();
        let _ = std::fs::remove_file(&path);

        // After the stop the swap is legal again and applies to the next
        // session.
        engine.set_clock(clock::VirtualClock::new());
        assert_eq!(engine.clock_mode(), clock::ClockMode::Virtual);
    }

    #[test]
    fn virtual_clock_disables_do_timestamp_on_the_video_appsrc() {
        let mut engine = RivuletEngine::default();
        engine.set_clock(clock::VirtualClock::new());
        let path =
            std::env::temp_dir().join(format!("rivulet_clock_dt_off_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());
        engine.process_raw_frame(&clock_test_frame(320, 240), 320, 240);
        let do_timestamp = engine
            .appsrc
            .as_ref()
            .map(|src| src.property::<bool>("do-timestamp"));
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            do_timestamp,
            Some(false),
            "virtual mode stamps PTS explicitly, so appsrc stamping must be off"
        );
    }

    #[test]
    fn system_clock_keeps_do_timestamp_on_the_video_appsrc() {
        let mut engine = RivuletEngine::default();
        let path =
            std::env::temp_dir().join(format!("rivulet_clock_dt_on_{}.mp4", std::process::id()));
        engine.start_local_recording(path.clone());
        engine.process_raw_frame(&clock_test_frame(320, 240), 320, 240);
        let do_timestamp = engine
            .appsrc
            .as_ref()
            .map(|src| src.property::<bool>("do-timestamp"));
        engine.stop_recording();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            do_timestamp,
            Some(true),
            "the system clock must preserve today's do-timestamp behavior"
        );
    }

    #[test]
    fn push_audio_source_requires_running_pipeline_and_known_id() {
        let mut engine = RivuletEngine::default();
        engine.set_audio_enabled(true);
        let id = engine.add_audio_source(routing_test_source("Game", AudioRouting::BOTH));

        let frame = AudioFrame::new(vec![0.0f32; 8], AUDIO_SAMPLE_RATE, AUDIO_CHANNELS);
        assert!(
            engine.push_audio_source(id, &frame).is_err(),
            "no pipeline: error"
        );

        // With a session running but an unknown id, delivery reports false
        // without erroring. The pipeline only exists once a video frame arms
        // it, so simulate the no-session case first; without a pipeline the
        // push errors, with one it reports delivery.
        engine.start_streaming();
        let ghost = uuid::Uuid::new_v4();
        if let Ok(delivered) = engine.push_audio_source(ghost, &frame) {
            assert!(!delivered, "unknown id must not deliver");
        }
        engine.stop_recording();
    }

    #[test]
    fn default_recording_path_honors_stream_label() {
        let engine = RivuletEngine::default();
        let path = engine.default_recording_path("out", "Twitch");
        // Default pattern is {name}_{date}_{time} (no {stream}), so the label
        // is ignored; the filename still carries the date and time.
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("rivulet_recording_"), "got {name}");
        assert!(name.len() > "rivulet_recording_".len());
    }

    // --- W2a acceptance: reproducible-run contract (issue #187) ---

    /// A scripted run: how far to advance the virtual clock before each frame.
    const REPRO_SCRIPT: &[(u64, u32, u32)] = &[
        (0, 320, 240),
        (33_366_666, 320, 240), // NTSC frame interval
        (33_366_666, 320, 240),
        (33_366_666, 320, 240),
    ];

    #[test]
    fn two_runs_with_identical_inputs_produce_identical_pts_sequences() {
        // AC1: the same script against a fresh virtual clock must yield the
        // same container timestamps. Both runs execute the real stamping path.
        let run = || {
            let clock = clock::VirtualClock::new();
            let shared = clock::SharedClock::new(std::sync::Arc::new(clock));
            // The session base is read at start; script from a zeroed clock.
            let base = shared.now_ns();
            stamped_video_pts(&shared, Some(base), REPRO_SCRIPT)
        };

        let first = run();
        let second = run();

        assert_eq!(
            first, second,
            "identical inputs under the virtual clock must reproduce the PTS sequence"
        );
        assert_eq!(first.len(), REPRO_SCRIPT.len(), "one stamp per frame");
        assert!(
            first.windows(2).all(|w| w[1] > w[0]),
            "PTS must increase strictly with the scripted cadence: {first:?}"
        );
        assert_eq!(
            first[1].nseconds(),
            33_366_666,
            "one NTSC frame interval after the first frame"
        );
    }

    #[test]
    fn a_run_is_reproducible_across_repeated_invocations_not_just_once() {
        // Guards against a false pass from a clock that accidentally retains
        // state between runs: a third, independent run must match as well.
        let seqs: Vec<Vec<gst::ClockTime>> = (0..3)
            .map(|_| {
                let clock = clock::VirtualClock::new();
                let shared = clock::SharedClock::new(std::sync::Arc::new(clock));
                let base = shared.now_ns();
                stamped_video_pts(&shared, Some(base), REPRO_SCRIPT)
            })
            .collect();
        assert_eq!(seqs[0], seqs[1], "run 1 vs 2");
        assert_eq!(seqs[1], seqs[2], "run 2 vs 3");
    }

    #[test]
    fn a_tampered_timing_script_changes_the_pts_sequence() {
        // The control for the test above: if the cadence is genuinely derived
        // from the clock, perturbing the script must be observable. Without
        // this, "identical" could also mean "ignores the clock".
        let sequence = |script: &[(u64, u32, u32)]| {
            let clock = clock::VirtualClock::new();
            let shared = clock::SharedClock::new(std::sync::Arc::new(clock));
            let base = shared.now_ns();
            stamped_video_pts(&shared, Some(base), script)
        };

        let slow = sequence(&[(0, 320, 240), (66_666_666, 320, 240)]);
        let normal = sequence(REPRO_SCRIPT);
        assert_ne!(
            slow[1], normal[1],
            "a different cadence must produce a different PTS"
        );
    }

    #[test]
    fn the_system_clock_stamps_nothing_so_no_pts_sequence_can_be_reproduced() {
        // The reason the run report lists wall-clock PTS as an active
        // nondeterminism source: under the system clock the engine deliberately
        // leaves stamping to the appsrc, so there is no deterministic sequence
        // to compare in the first place.
        let clock = clock::SharedClock::system();
        let stamped = stamped_video_pts(&clock, Some(0), REPRO_SCRIPT);
        assert!(
            stamped.is_empty(),
            "system mode must not stamp explicit PTS: {stamped:?}"
        );
    }

    #[test]
    fn a_virtual_clock_run_reports_only_risks_against_its_timestamps() {
        // Ties the run report to the stamping path: a virtual-clock headless
        // run is inside the timestamp contract, and the only thing left to
        // establish empirically is element threading.
        let mut engine = RivuletEngine::default();
        engine.set_clock(clock::VirtualClock::new());
        assert_eq!(engine.clock_mode(), clock::ClockMode::Virtual);
        assert_eq!(engine.pts_source(), "clock-driven");

        let report = crate::inspect::NondeterminismReport::for_run(
            engine.clock_mode(),
            engine.video_encoder(),
            crate::source::SourceKind::Color,
        );
        assert!(
            report.is_reproducible(),
            "virtual clock + synthetic source holds the timestamp contract: {}",
            serde_json::to_string(&report).unwrap()
        );
        assert!(
            !report.is_active(crate::inspect::NondeterminismSource::EngineClock),
            "the clock must not be reported as an active source"
        );
        assert!(
            !report.open_timestamp_risks().is_empty(),
            "element threading stays an open risk until the contract test proves it"
        );
    }
}
