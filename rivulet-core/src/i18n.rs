//! Lightweight internationalization (i18n) support.
//!
//! All user-visible strings live in translation tables keyed by stable,
//! semantic keys instead of being hard-coded in the UI. The default locale is
//! English; every other locale adds its own table. Missing translations fall
//! back to the key itself, so the UI never breaks.
//!
//! Keys may contain `{0}`, `{1}`, ... positional placeholders, rendered via
//! [`Locale::tr_fmt`]:
//!
//! ```
//! use rivulet_core::Locale;
//!
//! let msg = Locale::En.tr_fmt("recording_in_progress", &[42.to_string()]);
//! ```

use serde::{Deserialize, Serialize};

/// Supported user interface languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locale {
    /// English (default).
    #[default]
    En,
    /// German.
    De,
}

impl Locale {
    /// All supported locales in display order (for language pickers).
    pub fn all() -> &'static [Locale] {
        &[Locale::En, Locale::De]
    }

    /// Parse a locale from a BCP-47-style language tag such as `"en"`,
    /// `"de"` or `"de-DE"`. Unknown tags fall back to English.
    pub fn from_code(code: &str) -> Locale {
        let lower = code.to_ascii_lowercase();
        let primary = lower.split('-').next().unwrap_or("");
        match primary {
            "de" => Locale::De,
            _ => Locale::En,
        }
    }

    /// BCP-47 language code identifying this locale (`"en"`, `"de"`).
    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::De => "de",
        }
    }

    /// Native name of the language, for language pickers.
    pub fn name(self) -> &'static str {
        match self {
            Locale::En => "English",
            Locale::De => "Deutsch",
        }
    }

    /// Translate a key into this locale.
    ///
    /// Returns the key itself when no translation exists, so missing entries
    /// degrade gracefully instead of panicking. The result borrows either the
    /// static translation table or the input key.
    pub fn tr(self, key: &str) -> &str {
        self.strings()
            .iter()
            .find(|(k, _)| **k == *key)
            .map_or(key, |(_, v)| v)
    }

    /// Translate a key and substitute `{0}`, `{1}`, ... positional
    /// placeholders with the given, already-formatted arguments.
    ///
    /// Falls back to the key itself when no translation exists.
    pub fn tr_fmt(self, key: &str, args: &[String]) -> String {
        let template = self.tr(key);
        let mut out = String::with_capacity(template.len() + 16);
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let tail = &rest[open + 1..];
            match tail.find('}') {
                Some(close) => {
                    let spec = &tail[..close];
                    if let Ok(idx) = spec.parse::<usize>() {
                        if let Some(arg) = args.get(idx) {
                            out.push_str(arg);
                            rest = &tail[close + 1..];
                            continue;
                        }
                    }
                    out.push('{');
                    rest = tail;
                }
                None => {
                    out.push_str(rest);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// Translation table for this locale.
    ///
    /// Every locale must define exactly the same keys in the same order; a
    /// test enforces this invariant.
    fn strings(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Locale::En => &[
                // Recording
                ("source", "Source:"),
                ("screen_recording", "Screen recording"),
                ("windows_screen_recording", "Windows Screen Recording"),
                ("select_monitor", "Select monitor"),
                ("select_window", "Select window"),
                ("unknown_monitor", "Unknown monitor"),
                ("refresh_sources", "Refresh sources"),
                ("camera_source", "Camera:"),
                ("select_camera", "Select camera"),
                ("game_capture", "Game Capture"),
                ("select_game_window", "Select game window"),
                ("refresh_game_windows", "Refresh window list"),
                ("game_preview_title", "Window preview (live)"),
                ("game_preview_loading", "Loading window preview…"),
                (
                    "game_preview_unavailable",
                    "Window preview unavailable (window closed or minimized)."
                ),
                ("start_recording", "Start recording"),
                ("stop_recording", "Stop recording"),
                ("pause_recording", "Pause"),
                ("resume_recording", "Resume"),
                ("mute_recording", "Mute"),
                ("unmute_recording", "Unmute"),
                ("recording_in_progress", "Recording in progress ({0}s)"),
                ("recording_metrics", "FPS {0} · Encoder load {1} · File {2}"),
                ("recording_preview_title", "Recording preview"),
                ("recording_preview_ready", "Preview ready"),
                ("recording_preview_active", "Recording preview active"),
                ("recording_preview_waiting", "Waiting for the first frame…"),
                ("recording_preview_select_source", "Select a source to preview it."),
                ("recording_saved", "Recording saved."),
                ("recording_finalizing", "Finalizing recording…"),
                (
                    "recording_check_ok",
                    "Recording saved: {0}s, video and audio."
                ),
                (
                    "recording_check_video_only",
                    "Recording saved: {0}s, video only (no audio track)."
                ),
                (
                    "recording_check_ok_no_duration",
                    "Recording saved: video and audio, duration not reported."
                ),
                (
                    "recording_check_video_only_no_duration",
                    "Recording saved: video only (no audio track), duration not reported."
                ),
                (
                    "recording_check_no_video",
                    "Recording saved, but the file has no video track."
                ),
                (
                    "recording_check_failed",
                    "Recording saved, but the file could not be read: {0}"
                ),
                (
                    "record_no_audio_source",
                    "This take records no audio: no audio source is active or reachable."
                ),
                (
                    "record_dropped_note",
                    "The capture dropped {0} frames: the game ran faster than the file could take."
                ),
                ("audio_source_level", "Level"),
                ("mac_permission_hint", "Enable Screen Recording for Rivulet in System Settings → Privacy & Security → Screen Recording, then reopen Rivulet to list monitors and windows."),
                ("mac_video_only_hint", "Video-only recording (no system/mic audio capture yet)."),
                ("mac_audio_hint", "Audio: system via loopback driver (BlackHole/Soundflower/VB-Cable) + microphone, recorded on separate tracks."),
                ("mac_source_monitor", "Monitor"),
                ("mac_source_window", "Window"),
                ("mac_none", "None selected"),
                ("ndi_section", "NDI output (LAN)"),
                ("ndi_enable", "Publish an NDI monitor feed while recording or streaming"),
                ("ndi_name", "NDI source name"),
                ("ndi_group", "NDI group (optional)"),
                ("ndi_hint", "Publishes the encoded H.264 video as an NDI source on the local network (requires the NewTek GStreamer 'ndi' plugin with ndisink). Applies from the next recording/stream start."),
                ("ndi_plugin_missing", "The NDI sink plugin (ndisink) is not available in this GStreamer installation — install the NewTek NDI plugin to publish."),
                ("ndi_name_required", "NDI source name must not be empty."),
                ("no_source_selected", "No capture source selected."),
                ("invalid_source", "Invalid selected source."),
                ("invalid_monitor", "Invalid selected monitor."),
                ("invalid_window", "Invalid selected window."),
                (
                    "recording_no_frames",
                    "No frames received for {0} seconds — recording stopped.",
                ),
                // Capture backend (G2)
                (
                    "backend_desktop_duplication",
                    "Capture backend: DXGI Desktop Duplication (zero-copy GPU)",
                ),
                (
                    "backend_wgc",
                    "Capture backend: Windows Graphics Capture (fallback)",
                ),
                (
                    "backend_wgc_fallback",
                    "Capture backend: Windows Graphics Capture (fallback — {0})",
                ),
                (
                    "backend_vulkan_layer",
                    "Capture backend: Vulkan layer (zero-copy fullscreen)",
                ),
                (
                    "backend_opengl_hook",
                    "Capture backend: OpenGL hook (wglSwapBuffers)",
                ),
                (
                    "backend_opengl_hook_fallback",
                    "Capture backend: OpenGL hook (wglSwapBuffers — {0})",
                ),
                (
                    "backend_pipewire_portal",
                    "Capture backend: PipeWayland portal (fullscreen)",
                ),
                (
                    "backend_pipewire_portal_fallback",
                    "Capture backend: PipeWire portal ({0})",
                ),
                ("backend_none", "Capture backend: not active"),
                // Source kinds (S1)
                ("source_image", "Image"),
                ("source_image_single", "Single image"),
                ("source_image_folder", "Image folder (slideshow)"),
                ("source_image_interval", "Slideshow interval"),
                ("source_image_no_images", "No images found"),
                // Text source (S3)
                ("source_text_font_size", "Font size"),
                ("source_text_font_name", "Font"),
                ("source_text_color", "Text color"),
                ("source_text_background", "Background"),
                ("source_text_outline", "Outline"),
                ("source_text_alignment", "Alignment"),
                ("source_text_scroll", "Scroll"),
                ("source_text_scroll_speed", "Scroll speed"),
                // Webcam source (S4)
                ("source_webcam_device", "Device"),
                ("source_webcam_resolution", "Resolution"),
                ("source_webcam_fps", "Frame rate"),
                ("source_webcam_format", "Pixel format"),
                ("source_webcam_mirror", "Mirror"),
                ("source_webcam_active", "Camera active"),
                ("source_webcam_inactive", "Camera inactive"),
                // Color source (S7)
                ("source_color_name", "Color source"),
                ("source_color_fill", "Fill scene"),
                ("source_color_custom_size", "Custom size"),
                // Media source (S6)
                ("source_media_file", "File"),
                ("source_media_playback", "Playback"),
                ("source_media_speed", "Speed"),
                ("source_media_volume", "Volume"),
                ("source_media_loop", "Loop"),
                ("source_media_once", "Once"),
                ("source_media_freeze", "Freeze on last frame"),
                ("source_media_restart", "Restart on scene entry"),
                ("source_media_muted", "Muted"),
                // Audio source (S8)
                ("source_audio_application", "Application"),
                ("source_audio_input", "Input Device"),
                ("source_audio_output", "Output Device"),
                ("source_audio_mixed", "Mixed"),
                ("source_audio_active", "Audio active"),
                ("source_audio_inactive", "Audio inactive"),
                ("source_text", "Text"),
                ("source_webcam", "Webcam"),
                ("source_browser", "Browser"),
                ("browser_source", "Browser source"),
                ("browser_url", "URL"),
                ("browser_apply_url", "Apply URL"),
                ("browser_url_applied", "Browser URL updated."),
                ("browser_viewport", "Viewport"),
                ("browser_apply_viewport", "Apply size"),
                ("browser_interaction", "Allow interaction"),
                ("browser_transparent", "Transparent background"),
                ("browser_zoom", "Zoom"),
                ("browser_css", "Custom CSS"),
                ("browser_frame_ready", "Browser frame ready: {0}×{1} (#{2})"),
                ("browser_preview_pending", "Waiting for the webview renderer…"),
                ("browser_no_source", "Add or select a browser source to configure it."),
                ("alert_overlay_title", "Alert overlay import"),
                ("alert_provider_streamlabs", "Streamlabs"),
                ("alert_provider_streamelements", "StreamElements"),
                ("alert_provider_custom", "Custom URL"),
                ("alert_token", "Widget token"),
                ("alert_token_hint", "paste the widget token from your dashboard"),
                ("alert_import", "Import overlay"),
                ("alert_imported", "Alert overlay imported into the browser source."),
                ("alert_overlay_note", "The browser source renders the widget page; disable interaction so the overlay never steals focus."),
                ("source_media", "Media"),
                ("source_color", "Color"),
                ("source_game_capture", "Game Capture"),
                ("source_screen_capture", "Screen Capture"),
                ("source_audio", "Audio"),
                // Replay buffer
                ("replay_buffer", "Replay buffer"),
                ("replay_off", "Off"),
                ("replay_seconds", "{0} seconds"),
                (
                    "replay_hint",
                    "Keeps the last {0} seconds of video in memory while recording. Press {1} (or the button below) to save them as an MP4 clip.",
                ),
                ("save_replay", "Save Replay"),
                ("replay_saved", "Replay saved: {0}"),
                ("replay_save_failed", "Could not save replay: {0}"),
                // Hotkeys
                ("hotkey_record", "Start/Stop recording"),
                ("hotkey_pause", "Pause/Resume recording"),
                ("hotkey_mute", "Mute/Unmute audio"),
                ("hotkey_save_replay", "Save replay"),
                ("hotkey_delete_source", "Delete selected source"),
                ("hotkeys_section", "Hotkeys"),
                ("hotkeys_hint", "Rebind in-app hotkeys. On Windows the action hotkeys also work while the app is unfocused; destructive actions (delete) stay in-app."),
                ("modifier_ctrl", "Ctrl"),
                ("modifier_alt", "Alt"),
                ("modifier_shift", "Shift"),
                ("paused", "Paused"),
                ("muted", "Muted"),
                // Codec selection
                ("video_codec", "Video codec"),
                ("recording_container", "Container"),
                ("auto_remux", "Remux to MP4 after stop"),
                ("rate_control", "Rate control"),
                ("rate_mode", "Mode"),
                ("video_effects", "Video effects"),
                ("vf_brightness", "Brightness"),
                ("vf_contrast", "Contrast"),
                ("vf_saturation", "Saturation"),
                ("vf_hue", "Hue"),
                ("vf_blur", "Blur"),
                ("vf_sharpen", "Sharpen"),
                ("rate_quality", "Quality (0-51, lower is better)"),
                ("rate_max_bitrate", "Max bitrate (kbit/s)"),
                ("rate_custom_options", "Extra encoder options"),
                ("split_after", "Split after (s):"),
                ("seconds", "s"),
                ("auto_record_with_stream", "Record automatically with stream"),
                ("recording_preset", "Preset"),
                // Overlay
                ("overlay_toggle", "Overlay (timer + FPS)"),
                // Region capture
                ("capture_region", "Capture region"),
                ("region_select", "Select region…"),
                ("region_status", "{0}×{1} @ ({2},{3})"),
                ("region_editor_title", "Select capture region"),
                (
                    "region_hint",
                    "Drag on the preview to choose the recording area, or enter values below.",
                ),
                ("region_x", "X"),
                ("region_y", "Y"),
                ("region_width", "W"),
                ("region_height", "H"),
                ("region_full_monitor", "Full monitor"),
                ("region_apply", "Apply"),
                ("region_cancel", "Cancel"),
                ("region_preview_failed", "Preview unavailable: {0}"),
                ("region_preview_unavailable", "the monitor could not be captured"),
                // Audio
                ("audio_mixer", "Audio Mixer"),
                ("start_audio", "Start audio"),
                ("stop_audio", "Stop audio"),
                ("running", "running"),
                ("system_audio", "System audio"),
                ("microphone", "Microphone"),
                ("separate_tracks", "Separate tracks"),
                ("export_track_system", "Export system audio on its own track"),
                ("export_track_microphone", "Export microphone on its own track"),
                ("multi_track_mapping", "Each source is stored on its own track in the output file (decoupled from the live mix); a track is exported only while the source is captured."),
                (
                    "audio_capture_unavailable",
                    "Audio capture unavailable: {0}",
                ),
                ("audio_start_failed", "Audio start failed: {0}"),
                (
                    "audio_filters_skipped",
                    "Audio filters skipped (missing GStreamer elements): {0}",
                ),
                ("peak", "Peak: {0} dB"),
                // Updates
                ("updates", "Updates"),
                ("updates_current_version", "Current version: {0}"),
                ("check_for_updates", "Check for updates"),
                ("update_checking", "Checking for updates..."),
                ("update_up_to_date", "You are up to date."),
                ("update_available", "Update {0} is available."),
                ("update_hint_top_bar", "Update {0}"),
                ("updates_new_version", "New version: {0}"),
                ("update_asset_size", "Size: {0}"),
                ("update_download_install", "Download & Install"),
                ("update_release_notes", "Release notes"),
                ("update_skip_version", "Skip this version"),
                (
                    "update_version_skipped",
                    "Version {0} is skipped. Hints return for a newer release.",
                ),
                ("update_show_skipped_version", "Show it again"),
                ("update_downloading", "Downloading {0}..."),
                ("update_downloaded", "Update downloaded."),
                ("update_install", "Install & Restart"),
                (
                    "update_install_blocked",
                    "Stop the recording or the stream before you install.",
                ),
                (
                    "recording_blocked_installing",
                    "An update is installing. Recording starts again after the restart.",
                ),
                ("update_installing", "Installing update..."),
                (
                    "update_installed_restart",
                    "Update installed. Please restart Rivulet.",
                ),
                ("update_error", "Update failed: {0}"),
                (
                    "update_error_rate_limited",
                    "GitHub's request limit is used up. Try again later.",
                ),
                (
                    "update_error_rate_limited_at",
                    "GitHub's request limit is used up. Try again after {0}.",
                ),
                (
                    "update_error_offline",
                    "GitHub cannot be reached. Check your internet connection.",
                ),
                (
                    "update_error_server",
                    "GitHub answered with an error (HTTP {0}). Try again later.",
                ),
                (
                    "update_error_server_unreadable",
                    "GitHub sent an answer Rivulet could not read. Try again later.",
                ),
                // Language picker
                ("language", "Language"),
                ("file_menu", "File"),
                ("quit", "Quit"),
                ("audio_filters", "Filters"),
                ("filter_noise_gate", "Gate (System)"),
                ("filter_expander", "Exp (System)"),
                ("filter_gain", "Gain (dB)"),
                ("filter_track_system", "Sys"),
                ("filter_track_microphone", "Mic"),
                ("filter_eq", "10-band EQ"),
                ("eq_system", "System"),
                ("eq_microphone", "Mic"),
                // Multi-track audio routing (M6, issue #154 Phase 2)
                ("filter_compressor", "Compressor"),
                ("filter_limiter", "Limiter"),
                ("audio_source_add", "Add Source"),
                ("audio_source_remove", "Remove"),
                ("audio_source_removed", "Audio source \"{0}\" removed."),
                ("audio_source_name", "Source name"),
                ("audio_source_default_name", "New source"),
                ("audio_source_mute", "Mute"),
                ("audio_source_kind_app", "Application"),
                ("audio_source_kind_input", "Input device"),
                ("audio_source_kind_output", "Output device"),
                ("audio_source_kind_mixed", "Mixed"),
                ("audio_routing_sources", "Audio sources"),
                ("audio_routing_record", "Record"),
                ("audio_routing_stream", "Stream"),
                ("audio_routing_hint", "Choose which outputs receive this source"),
                ("audio_routing_inline", "Sources"),
                ("audio_routing_legacy_active", "No routed sources — the legacy System/Microphone capture is active."),
                // Per-track audio model (issue #242)
                ("audio_tracks_panel_title", "Tracks"),
                ("audio_tracks_hint", "Sources feed every track they are members of; the recording gets one track per track. The stream encodes the send track."),
                ("audio_tracks_track", "Track"),
                ("audio_tracks_enabled", "Enabled"),
                ("audio_tracks_gain", "Master gain"),
                ("audio_tracks_send", "Send"),
                ("audio_tracks_send_hint", "Encode this track into the stream"),
                ("audio_tracks_members", "Member of"),
                ("audio_tracks_membership_hint", "Feed this source into the track"),
                ("audio_source_pick_process", "Process"),
                ("audio_source_refresh_processes", "Refresh the process list"),
                ("audio_source_no_process_selected", "Select a process…"),
                ("audio_source_pid_required", "Select a process above — without it the source has no capture target."),
                ("audio_app_capture_failed", "Per-app audio capture for pid {0} failed: {1}"),
                ("audio_app_fallback_hint", "macOS: application sources share the system loopback mix — macOS has no per-app capture API."),
                ("audio_source_pick_device", "Device"),
                ("audio_source_refresh_devices", "Refresh the device list"),
                ("audio_source_no_device_selected", "Select a device…"),
                ("audio_source_default_device", "(default)"),
                ("audio_source_device_required", "Select a device above — without it the source falls back to the system default."),
                ("audio_device_capture_failed", "Device audio capture for {0} failed: {1}"),
                ("audio_source_output_device_loopback_hint", "macOS: an Output device needs a virtual loopback driver (BlackHole, Soundflower, Loopback, VB-Cable) — macOS cannot loop back a render endpoint."),
                ("audio_filter_per_source", "Filters for {0}"),
                ("audio_advanced_title", "Advanced audio — {0}"),
                ("audio_sync_offset", "Sync offset (ms)"),
                ("audio_monitoring_mode", "Audio monitoring"),
                ("audio_monitoring_off", "Monitor off"),
                ("audio_monitoring_only", "Monitor only (mute output)"),
                ("audio_monitoring_and_output", "Monitor and output"),
                ("audio_monitoring_device", "Monitoring device"),
                ("audio_monitoring_default_device", "Default output"),
                ("audio_monitoring_running", "Monitoring active"),
                ("audio_monitoring_stopped", "Monitoring stopped"),
                ("audio_monitoring_error", "Monitoring unavailable: {0}"),
                ("audio_monitoring_start", "Start monitoring"),
                ("audio_monitoring_stop", "Stop monitoring"),
                ("audio_pan", "Pan / Balance"),
                ("audio_filter_chain", "Filter chain"),
                ("audio_filter_add", "Add filter"),
                ("audio_filter_move_up", "Move up"),
                ("audio_filter_move_down", "Move down"),
                ("audio_filter_noise_gate", "Noise gate"),
                ("audio_filter_expander", "Expander"),
                ("audio_filter_compressor", "Compressor"),
                ("audio_filter_limiter", "Limiter"),
                ("audio_filter_gain", "Gain"),
                ("audio_filter_equalizer", "10-band equalizer"),
                ("audio_advanced_undo", "Undo"),
                ("audio_advanced_redo", "Redo"),
                ("obs_check_hint_check_audio", "Set the audio properties in the Mixer's Advanced audio dialog"),
                ("audio_monitoring", "Monitoring"),
                ("monitoring_system", "Monitor system audio"),
                ("monitoring_microphone", "Monitor microphone"),
                ("monitoring_volume", "Monitoring volume"),
                ("master_volume", "Master volume"),
                ("master_output", "Master output"),
                ("output_vu", "Output VU: {0} dB"),
                ("powered_by", "Powered by"),
                ("screen_recording_unavailable", "Screen recording is currently only available on Linux and Windows."),
                // Activity presence
                ("presence_ready", "Ready"),
                ("presence_recording", "Recording"),
                ("presence_streaming", "Streaming"),
                ("presence_recording_streaming", "Recording + streaming"),
                ("presence_paused", "Paused"),
                ("presence_error", "Error"),
                ("presence_legend", "What the status means"),
                ("presence_tooltip_ready", "Nothing is being recorded or streamed. This is the default state on startup and after recording/streaming stops."),
                ("presence_tooltip_recording", "A recording is active. Shown while capture is running and frames are being written."),
                ("presence_tooltip_streaming", "A stream to your ingest server is active. Shown while streaming is running."),
                ("presence_tooltip_recording_streaming", "Recording and streaming are both active at the same time."),
                ("presence_tooltip_paused", "A recording is active but paused: frames are captured but not written, and the elapsed timer is suspended."),
                ("presence_tooltip_error", "The engine or capture reported an error (e.g. a pipeline failure or no frames). Shown until the next recording/streaming start."),
                ("discord_presence_enable", "Show activity on Discord (Rich Presence)"),
                ("discord_presence_hint", "Share your recording/streaming status as
Discord Rich Presence. Never includes stream keys, URLs, paths or window titles."),
                ("discord_presence_privacy", "Only Rivulet and a localized status are shown; no stream keys, URLs, paths or window titles are ever transmitted."),
                ("discord_conn_off", "Not connected to the Discord desktop app (or activity disabled / no client ID)."),
                ("discord_conn_connecting", "Connecting to the Discord desktop app…"),
                ("discord_conn_connected", "Connected — Discord shows the Rivulet status."),
                ("discord_reconnect", "Reconnect"),
                ("discord_section", "Discord Rich Presence"),
                ("telemetry_section", "Telemetry"),
                ("telemetry_enable", "Collect anonymous usage data (opt-in)"),
                ("telemetry_note", "Nothing leaves this device in the current build: events are classified client-side and handed to a sender that is not wired up yet. No window titles, paths, URLs, stream keys or other identifiers are ever collected."),
                ("crash_report_section", "Crash report"),
                ("crash_report_button", "Copy crash report and open a prefilled issue"),
                ("feature_request_section", "Feature request"),
                ("feature_request_title_label", "Title"),
                ("feature_request_title_hint", "Short summary of the idea"),
                ("feature_request_body_label", "Description"),
                ("feature_request_body_hint", "What should Rivulet do differently?"),
                ("feature_request_button", "Open prefilled issue"),
                ("feature_request_note", "Opens a GitHub issue labeled `enhancement`, prefilled with your text. Stream URLs and your home directory are replaced. Rivulet transmits nothing \u{2014} you review and submit the issue yourself."),
                ("feature_request_open_failed", "The browser could not be opened. The issue URL was copied to the clipboard instead."),
                ("crash_report_note", "Builds a redacted report from today's log, copies it to the clipboard, and opens a prefilled GitHub issue. Nothing is transmitted by Rivulet \u{2014} what leaves this device is only what you paste. Stream URLs and your home directory are replaced; the counts are shown in the report."),
                ("crash_report_ready", "Report copied to the clipboard. Redacted {0} stream URL(s) and {1} home path(s)."),
                ("crash_report_no_crash", "Report copied to the clipboard, but today's log contains no crash block. Describe what went wrong in the issue."),
                ("help_menu", "Help"),
                ("crash_report_menu", "Crash reports"),
                ("crash_upload_previous", "Upload previous crash report"),
                ("crash_upload_none", "No crash from the last session was found"),
                ("crash_upload_ready", "Crash report uploaded. The link is in your clipboard: {0}"),
                ("crash_upload_failed", "The upload failed. The redacted report was copied to the clipboard instead and a prefilled issue was opened."),
                ("crash_upload_local", "No upload destination is wired up in this build, so the redacted crash report was copied to the clipboard and a prefilled issue was opened. Nothing was transmitted."),
                ("crash_upload_consent_title", "Crash report from the previous session"),
                ("crash_upload_consent_body", "This is the exact redacted report that would be uploaded ({0} KiB):"),
                ("crash_upload_consent_not_sent", "Not sent: your home directory (shown as <user>), stream URLs, chat tokens, and file names outside the report."),
                ("crash_upload_consent_counts", "Redacted {0} stream URL(s) and {1} home path(s)."),
                ("crash_upload_consent_keep_local", "Keep local"),
                ("crash_upload_consent_upload", "Upload"),
                ("crash_upload_consent_never", "Don't ask again"),
                ("crash_upload_consent_never_note", "The queued report text is deleted now; the reports are never uploaded."),
                ("crash_upload_consent_ask_switch", "Ask me about crash reports"),
                ("crash_upload_consent_ask_switch_note", "Off asks nothing and deletes the queued report text; the manual clipboard path is unchanged."),
                ("crash_upload_delivered", "Crash report uploaded: {0}"),
                ("crash_upload_delivered_list", "Uploaded reports"),
                ("crash_upload_retry", "The upload failed. Rivulet tries again later in this or the next session and keeps no thread open for it."),
                ("crash_upload_rejected", "The service refused the report ({0}). It stays local; the manual path is still available."),
                ("crash_upload_expired_unsent", "Expired unsent: {0} waiting report(s) were dropped without a decision. The crash record stays local for the manual path."),
                ("crash_upload_copy_link", "Copy link"),
                ("crash_upload_open_report", "Open report"),
                ("crash_upload_link_not_https", "The stored link is not an https address, so it is neither copied nor opened."),
                ("crash_upload_waiting_list", "Waiting reports"),
                ("crash_upload_waiting_awaiting", "waiting for your decision"),
                ("crash_upload_waiting_attempt", "attempt running"),
                ("crash_upload_waiting_next_launch", "spent all attempts for this start"),
                ("crash_upload_waiting_due", "starts in a moment"),
                ("crash_upload_waiting_next", "next attempt {0} · attempt {1}"),
                ("crash_upload_waiting_try_now", "Try now"),

                ("discord_client_id", "Application client ID"),
                ("discord_client_id_hint", "e.g. 1234567890123456789"),
                ("discord_client_id_apply", "Apply"),
                ("discord_client_id_error_not_numeric", "Invalid client ID: it must be a number. Paste only the numeric ID (not the application URL) without spaces."),
                ("discord_client_id_error_length", "Invalid client ID: Discord IDs are 17-20 digits. Check that the whole ID was copied."),
                ("discord_client_id_note", "Rivulet ships with its official Discord application, so the status works out of the box. Enter your own application client ID here only for custom branding; empty restores the official default."),
                ("discord_large_image", "Art asset key (optional)"),
                ("discord_large_image_hint", "e.g. rivulet_logo"),
                ("discord_large_image_note", "The Rivulet logo is used by default via the official application. Enter a custom asset key here only for your own branding (an image uploaded under Rich Presence → Art Assets in your Discord application)."),
                ("discord_payload_error_field_too_long", "Discord rejects status text longer than 128 characters: the {0} field would be {1} characters and is truncated (or dropped). Shorten the game name or status before applying."),
                ("discord_payload_error_asset_key", "The art asset key looks invalid (letters, digits and underscores only, up to 64 characters). Discord would silently drop the artwork — check the name in the Developer Portal."),
                // OBS WebSocket remote control (Stream Deck / TouchPortal)
                ("obs_ws_section", "OBS WebSocket (Stream Deck)"),
                ("obs_ws_enable", "Enable remote control"),
                ("obs_ws_port", "Port"),
                ("obs_ws_password", "Password (optional)"),
                ("obs_ws_password_hint", "Empty disables authentication."),
                ("obs_ws_running", "Server running on ws://127.0.0.1:{0}"),
                ("obs_ws_stopped", "Server stopped"),
                ("obs_ws_error", "Could not start server: {0}"),
                ("obs_ws_hint", "OBS WebSocket v5 compatible endpoint for Stream Deck / TouchPortal. Scenes, sources, recording and streaming control, with optional password authentication."),
                // Mobile & HTTP remote companion (phone / browser)
                ("remote_companion_section", "Remote companion (phone / browser)"),
                ("remote_companion_enable", "Enable phone / browser remote"),
                ("remote_companion_port", "Page port"),
                ("remote_companion_bind_lan", "Allow access from the network (LAN)"),
                ("remote_companion_bind_lan_hint", "Binds the page AND the OBS WebSocket server to 0.0.0.0 so a phone or browser on the same network can reach them. Requires an OBS WebSocket password."),
                ("remote_companion_allow_stream_control", "Allow remote stream start / stop"),
                ("remote_companion_allow_stream_control_hint", "Stream start/stop from the phone or browser needs this explicit permission; scenes and recording control work without it."),
                ("remote_companion_running", "Page on {0}"),
                ("remote_companion_running_lan", "Page on http://<PC-LAN-IP>:{0} — same network as this machine"),
                ("remote_companion_starting", "Starting…"),
                ("remote_companion_stopped", "Page stopped"),
                ("remote_companion_error", "Could not start page: {0}"),
                ("remote_companion_requires_obs_ws", "The page needs the OBS WebSocket server above to be enabled."),
                ("remote_companion_lan_requires_password", "Network access requires an OBS WebSocket password. Set one above."),
                ("remote_companion_open_page", "Open page"),
                ("remote_companion_hint", "Open the loopback address locally, or http://<PC-LAN-IP>:PORT on your phone's browser. Scenes and recording work without permission; stream start/stop is gated behind the checkbox while on the LAN."),
                // MIDI controller mapping
                ("midi_section", "MIDI controller"),
                ("midi_enable", "Enable MIDI input"),
                ("midi_device", "Device"),
                ("midi_no_devices", "No MIDI input devices found"),
                ("midi_channel", "Channel"),
                ("midi_kind", "Message"),
                ("midi_number", "Number"),
                ("midi_action", "Action"),
                ("midi_remove", "Remove"),
                ("midi_add", "Add binding"),
                ("midi_scene", "Scene"),
                ("midi_scene_none", "(no scene)"),
                ("midi_action_record", "Toggle recording"),
                ("midi_action_stream", "Toggle streaming"),
                ("midi_action_mute", "Toggle mute"),
                ("midi_action_volume", "Master volume"),
                ("midi_action_chroma", "Toggle chroma key"),
                ("midi_action_scene", "Switch scene"),
                ("midi_hint", "Map MIDI messages (Note/CC on a channel) to actions: scene switches, master volume fader (CC value 0-127), mute and chroma-key toggles. Great for controllers like the Korg NanoKontrol."),
                ("midi_learn", "Learn"),
                ("midi_learn_waiting", "Move a control on the controller…"),
                ("midi_learn_captured", "Captured"),
                ("midi_learn_clear", "Clear"),
                ("midi_presets", "Device presets"),
                ("midi_preset_name_hint", "Preset name"),
                ("midi_preset_save", "Save as preset"),
                ("midi_preset_load", "Apply"),
                ("midi_preset_apply", "Apply"),
                ("midi_preset_apply_hint", "Replace the current bindings with this preset"),
                ("midi_preset_delete", "Delete"),
                ("midi_preset_delete_hint", "Delete this preset from the selected device"),
                // Navigation
                ("nav_live", "Live"),
                ("nav_record", "Record"),
                ("nav_mixer", "Mixer"),
                ("nav_scenes", "Scenes"),
                ("nav_stream", "Stream"),
                ("nav_assistant", "Assistant"),
                ("nav_settings", "Settings"),
                ("nav_help", "Help"),
                ("chat_title", "Chat dock"),
                ("chat_platform", "Platform"),
                ("global_issue_error", "Error"),
                ("global_issue_warning", "Warning"),
                ("global_issue_info", "Info"),
                (
                    "global_issue_jump_hint",
                    "Click to open the view this message belongs to.",
                ),
                ("chat_channel_label", "Channel"),
                ("chat_channel_hint", "e.g. yourtwitchname"),
                ("chat_channel_hint_kick", "e.g. forsen"),
                ("chat_channel_hint_youtube", "YouTube live video ID (v=…)"),
                ("chat_connect", "Connect"),
                ("chat_disconnect", "Disconnect"),
                ("chat_multi_hint", "Connects every configured platform account; messages from all of them appear combined below."),
                ("chat_account_add", "Add"),
                ("chat_account_remove", "Remove"),
                ("chat_account_duplicate", "This platform already has an account."),
                ("chat_account_channel_required", "Enter a channel first."),
                (
                    "chat_token_store_failed",
                    "Token could not be stored in the OS credential vault: {0}",
                ),
                ("chat_channel_empty", "(no channel)"),
                ("chat_send_partial", "Not delivered on: {0}."),
                ("chat_state_connected", "Connected"),
                ("chat_state_disconnected", "Disconnected — retrying"),
                ("chat_state_off", "Off"),
                ("chat_info_title", "Stream info (title / category)"),
                ("chat_info_field_title", "Title:"),
                ("chat_info_hint_title", "New stream title"),
                ("chat_info_field_game", "Game / category:"),
                ("chat_info_hint_game", "Game or category name"),
                ("chat_info_apply_all", "Apply to all"),
                ("chat_info_scope_all", "All platforms"),
                ("chat_info_apply_platform", "Apply to {0}"),
                ("chat_info_busy", "Applying…"),
                ("chat_info_updated", "updated"),
                ("chat_info_nothing", "Enter a title or a game to apply."),
                ("chat_info_thread_failed", "Update failed (worker thread died)"),
                ("chat_oauth_label", "Token (optional)"),
                ("chat_oauth_hint", "oauth:..."),
                ("chat_token_hint_kick", "Kick session token (x-sess-token)"),
                ("chat_oauth_hint_youtube", "OAuth token (youtube.force-ssl)"),
                ("chat_api_key_hint_youtube", "YouTube Data API key"),
                ("chat_live_chat_id_hint", "liveChatId"),
                (
                    "chat_youtube_quota_hint",
                    "YouTube sends go through the official Live Streaming API: one message costs ~200 quota units of the 10 000-unit daily project budget (~50 messages/day), and replies thread via the chat line's parent id. Without both credentials the account stays read-only.",
                ),
                (
                    "chat_youtube_read_only",
                    "YouTube is read-only for today: the API quota budget is spent. The reader keeps working.",
                ),
                ("chat_token_hint_youtube", "not required"),
                ("chat_note", "Anonymous read-only works without a token. With an OAuth token (chat:read) you get colors and badges. Tokens are never logged."),
                ("chat_note_kick", "Anonymous read-only works without a token. With a session token you can send. Tokens are never logged."),
                ("chat_note_youtube", "YouTube live chat is polled anonymously; no token is needed. Sending is read-only."),
                ("chat_read_only", "YouTube chat is read-only (sending needs an authenticated browser session)."),
                ("chat_empty", "No messages yet. Chat will appear here while connected."),
                ("chat_send", "Send"),
                ("chat_send_hint", "Message…"),
                ("chat_send_locked", "Sending requires a token and a connected chat."),
                ("chat_reply_tooltip", "Reply to this message (threaded)"),
                ("chat_reply_to", "Replying to {0}"),
                ("chat_reply_cancel", "Cancel reply"),
                ("chat_overlay_title", "Chat overlay (scene layer)"),
                ("chat_overlay_scale", "Font size"),
                ("chat_overlay_lines", "Lines"),
                ("chat_overlay_opacity", "Panel opacity"),
                (
                    "chat_overlay_note",
                    "Uppercase bitmap font: no emotes or badges, and non-ASCII characters show as '?'.",
                ),
                (
                    "chat_shared_chat_source_tooltip",
                    "Shared Chat: sent in another participating channel (source room {0})",
                ),
                ("chat_phone_verification", "Twitch requires a phone-verified bot account to send chat — verify the account at twitch.tv/settings/security and use its token."),
                ("chat_rate_budget", "Send budget: {0}/{1} messages"),
                ("chat_rate_limited", "Rate limit reached — sending pauses until the budget refills."),
                ("chat_rate_window", "Rate limit for {2}: {0} messages per {1} s"),
                // Native alert ingestion (follows/subs/donations/raids)
                ("alert_section", "Alerts"),
                ("alert_enable", "Show native alerts in the chat dock"),
                ("alert_note", "Follows, subs, gifted subs, donations and raids are parsed locally and shown in the chat dock. Purely local: nothing is transmitted, and alert events never carry tokens or secrets (any EventSub secret stays in Settings and is only ever used to verify signatures)."),
                ("alert_preview_button", "Preview alerts"),
                ("alert_dock_hint", "Local ingestion — the preview appears as chat entries."),
                ("alerts_dock_title", "Alerts"),
                (
                    "alerts_dock_hint",
                    "Live list — follows, subs, donations and raids from all connected platforms in one place.",
                ),
                ("alerts_dock_clear", "Clear"),
                ("alerts_dock_empty", "No alerts yet — connect a platform or press Preview alerts."),
                (
                    "alerts_rate_limited",
                    "{0}: {1} further alerts suppressed (rate limit)",
                ),
                ("alert_receiver_section", "Webhook receiver"),
                ("alert_receiver_enable", "Enable local webhook receiver"),
                ("alert_receiver_port", "Port"),
                ("alert_receiver_secret", "Twitch EventSub secret"),
                ("alert_receiver_secret_note", "Required for the /eventsub/twitch route: HMAC-SHA-256 signatures are verified against this secret. Empty disables Twitch deliveries."),
                ("alert_receiver_note", "Listens on 127.0.0.1 only. Real Twitch/Streamlabs deliveries arrive over public HTTPS — put a local HTTPS terminator or tunnel in front and forward to this port (see docs/alerts-ingest.md)."),
                ("alert_receiver_running", "Listening on {0} (loopback only)"),
                ("alert_receiver_error", "Receiver could not start: {0}"),
                ("alert_eventsub_section", "Twitch EventSub (WebSocket)"),
                ("alert_eventsub_enable", "Deliver alerts via the Twitch EventSub WebSocket"),
                ("alert_eventsub_client_id", "API client ID"),
                ("alert_eventsub_token", "Access token"),
                ("alert_eventsub_broadcaster", "Broadcaster user ID"),
                (
                    "alert_eventsub_raid_direction",
                    "Raid alerts",
                ),
                ("alert_raid_direction_out", "Raid out (I raid others)"),
                ("alert_raid_direction_in", "Raided (others raid me)"),
                ("alert_raid_direction_both", "Both directions"),
                ("alert_eventsub_note", "Connects straight to wss://eventsub.wss.twitch.tv/ws — no ports, forwarder or public URL needed. Follows, subs, gifted subs and raids are pushed straight into the dock."),
                ("alert_eventsub_connected", "Connected to EventSub ({0} subscriptions)"),
                ("alert_kind_follow", "{0} followed the channel"),
                ("alert_kind_subscribe", "{0} subscribed ({1})"),
                ("alert_kind_giftsub", "{0} gifted {1} subs"),
                ("alert_kind_donation", "{0} donated {1}"),
                ("alert_kind_raid", "{0} raided with {1} viewers"),
                ("help_user_guide", "User guide"),
                ("help_stream_setup", "Stream setup"),
                ("help_first_stream", "First-stream checklist"),
                ("help_troubleshooting", "Troubleshooting"),
                ("help_intro", "Help and documentation"),
                ("help_open_from_repository", "Open these Markdown pages from the repository or packaged documentation.") ,
                ("stream_health", "Stream health"),
                ("stream_status", "Status"),
                ("stream_m3_note", "Streaming controls and diagnostics are available."),
                ("stream_config", "Stream settings"),
                ("stream_vod_section", "VOD track (copyright-safe recording audio)"),
                (
                    "stream_vod_enabled",
                    "Enable VOD track (third audio branch in the local recording)",
                ),
                (
                    "stream_vod_recorded",
                    "Record VOD track into the recording file",
                ),
                (
                    "stream_vod_hint",
                    "The VOD track is kept out of the live stream: your recording carries a separate, license-safe audio track while the live feed stays clean.",
                ),
                (
                    "stream_vod_inactive",
                    "Inactive: the recording branch only exists when both options are enabled.",
                ),
                ("stream_information", "Stream information"),
                ("stream_open_mixer", "Open audio mixer"),
                ("stream_output_monitoring", "Output & monitoring"),
                ("stopped", "Stopped"),
                ("stream_status_connecting", "Connecting"),
                ("stream_status_good", "Good"),
                ("stream_status_warning", "Warning"),
                ("stream_status_poor", "Poor"),
                ("stream_status_offline", "Offline"),
                ("stream_rate", "Rate"),
                ("stream_queue_fill", "Queue fill"),
                ("stream_queue_underflows", "Queue underflows"),
                ("stream_queue_overflows", "Queue overflows"),
                ("stream_sink_latency", "Sink latency"),
                ("stream_health_help", "Queue and delay counters are cumulative for the active stream."),
                ("stream_ingest", "Ingest endpoint"),
                ("stream_key", "Stream key"),
                ("stream_key_save", "Save key securely"),
                ("stream_key_delete", "Delete saved key"),
                ("stream_key_saved", "Stream key saved in the operating system keyring."),
                ("stream_key_deleted", "Saved stream key deleted."),
                ("stream_key_store_unavailable", "Operating system keyring is unavailable."),
                ("stream_setup_assistant", "Setup assistant"),
                ("stream_test_connection", "Test connection"),
                ("stream_probe_running", "Testing ingest reachability…"),
                ("stream_probe_reachable", "Ingest endpoint is reachable (authentication not tested)."),
                ("stream_probe_rejected", "Stream configuration is invalid."),
                ("stream_probe_unavailable", "Ingest endpoint is unavailable."),
                ("stream_setup_assistant_title", "Rivulet stream setup"),
                ("stream_setup_assistant_active", "Setup assistant open"),
                ("stream_setup_step", "Step {0}"),
                ("stream_setup_choose_platform", "Choose a streaming platform."),
                ("stream_setup_credentials", "Enter the stream key."),
                ("stream_setup_key_never_logged", "The key is masked and never logged."),
                ("stream_setup_test_stream", "Run a short private test stream."),
                ("stream_setup_run_test", "Prepare test stream"),
                ("stream_setup_test_prepared", "Test stream prepared; start it with the Stream button."),
                ("stream_setup_test_private_only", "Use a private or unlisted stream only."),
                ("stream_setup_summary", "Review the setup and finish."),
                ("back", "Back"),
                ("next", "Next"),
                ("done", "Done"),
                ("cancel", "Cancel"),
                ("stream_start", "Start stream"),
                ("stream_stop", "Stop stream"),
                ("stream_configure_first", "Configure a valid secure endpoint and stream key first."),
                // Restream (M6)
                ("restream_section", "Restream"),
                ("restream_hint", "Stream to multiple platforms simultaneously."),
                ("restream_add_target", "Add target"),
                ("restream_remove_target", "Remove"),
                ("restream_target_name", "Name"),
                ("restream_target_platform", "Platform"),
                ("restream_target_url", "Ingest URL"),
                ("restream_target_key", "Stream key"),
                ("restream_target_enabled", "Enabled"),
                ("restream_no_targets", "No additional targets. Click 'Add target' to restream to another platform."),
                ("restream_max_targets", "Maximum of {0} targets reached."),
                ("restream_duplicate_name", "A target with this name already exists."),
                ("restream_target_added", "Target \"{0}\" added."),
                ("restream_target_removed", "Target \"{0}\" removed."),
                // Auto-clip (M6)
                ("autoclip_section", "Auto-clip"),
                ("autoclip_hint", "Save replay clips automatically when chat activity spikes or a !clip command is received."),
                ("autoclip_enabled", "Enable auto-clip"),
                ("autoclip_spike_threshold", "Messages to trigger"),
                ("autoclip_spike_window", "in"),
                ("autoclip_cooldown", "Cooldown"),
                ("autoclip_command", "Command"),
                ("autoclip_triggered_spike", "Auto-clip saved (chat spike)."),
                ("autoclip_triggered_command", "Auto-clip saved (!clip)."),
                ("not_available", "n/a"),
                ("scenes_add", "Add scene"),
                ("scenes_name_placeholder", "Scene name…"),
                ("scenes_active", "Active"),
                ("scenes_no_scenes", "No scenes yet. Add one to start composing."),
                ("scenes_switch_back", "Switch back"),
                ("scenes_undo", "Undo"),
                ("scenes_redo", "Redo"),
                ("scenes_undo_hint", "Undo the last scene change (Ctrl+Z)"),
                ("scenes_redo_hint", "Redo the last scene change (Ctrl+Y)"),
                ("scenes_rename", "Rename"),
                ("scenes_remove", "Remove"),
                ("scenes_renamed", "Renamed to \"{0}\"."),
                ("scenes_added", "Scene \"{0}\" added."),
                ("scenes_removed", "Scene \"{0}\" removed."),
                ("scenes_switched", "Switched to \"{0}\"."),
                ("scenes_active_label", "Active scene: {0}"),
                ("scenes_save_snapshot", "Save scene snapshot"),
                ("scenes_save_snapshot_hint", "Export the active scene layout as a PNG image."),
                ("scenes_snapshot_no_scene", "Select or create a scene before exporting a snapshot."),
                ("scenes_snapshot_saved", "Scene snapshot saved to {0}."),
                ("scenes_snapshot_failed", "Could not save scene snapshot: {0}"),
                ("scenes_collection", "Collection"),
                ("scenes_profile", "Profile"),
                ("scenes_export", "Export"),
                ("scenes_import", "Import"),
                ("scenes_import_obs", "Import OBS collection..."),
                ("scenes_import_obs_hint", "Import an OBS Studio scene collection from its JSON file"),
                ("scenes_exported", "Scene collection exported to {0}."),
                ("scenes_export_failed", "Could not export scene collection: {0}"),
                ("scenes_imported", "Scene collection imported from {0}."),
                ("scenes_import_failed", "Could not import scene collection: {0}"),
                // Scene collections, profiles and menu bar (#525, #526).
                ("edit_menu", "Edit"),
                ("view_menu", "View"),
                ("docks_menu", "Docks"),
                ("profile_menu", "Profile"),
                ("collection_menu", "Scene collection"),
                ("tools_menu", "Tools"),
                ("file_new_collection", "New scene collection"),
                ("file_import_collection", "Import collection…"),
                ("file_export_collection", "Export collection…"),
                ("file_import_obs_collection", "Import OBS collection…"),
                ("file_settings", "Settings"),
                ("edit_undo", "Undo"),
                ("edit_redo", "Redo"),
                ("edit_copy_source", "Copy source"),
                ("edit_paste_source", "Paste source"),
                ("edit_delete_source", "Delete selected source"),
                ("view_switch_workspace", "Workspace"),
                ("view_enter_studio_mode", "Enter Studio Mode"),
                ("view_leave_studio_mode", "Leave Studio Mode"),
                ("view_reset_layout", "Reset layout"),
                (
                    "view_reset_layout_unavailable",
                    "Reset layout arrives with dockable panels (#484).",
                ),
                ("dock_chat", "Chat dock"),
                ("dock_alerts", "Alerts dock"),
                ("dock_stats", "Statistics dock"),
                ("dock_user_docks", "Custom docks"),
                (
                    "dock_user_docks_unavailable",
                    "Custom docks arrive with dockable panels (#484).",
                ),
                ("manage_profiles", "Manage profiles…"),
                ("new_profile", "New profile"),
                ("rename_profile", "Rename active profile…"),
                ("duplicate_profile", "Duplicate active profile"),
                ("delete_profile", "Delete active profile…"),
                ("manage_collections", "Manage scene collections…"),
                ("new_collection", "New scene collection"),
                ("rename_collection", "Rename active collection…"),
                ("duplicate_collection", "Duplicate active collection"),
                ("delete_collection", "Delete active collection…"),
                ("tools_obs_websocket", "OBS WebSocket server settings"),
                ("tools_hotkeys", "Hotkeys"),
                ("tools_replay_buffer", "Replay buffer"),
                ("tools_logs", "Logs and diagnostics"),
                ("tools_check_updates", "Check for updates"),
                ("logs_opened", "Opened log folder: {0}"),
                ("logs_open_failed", "Could not open log folder: {0}"),
                ("help_open_help", "Help view"),
                ("help_documentation", "Documentation"),
                ("help_report_issue", "Report an issue"),
                ("help_about_version", "About Rivulet {0}"),
                ("help_repository_link", "Rivulet on GitHub"),
                ("help_open_failed", "Could not open link: {0}"),
                ("workspace_manager_open", "Manage collections & profiles…"),
                ("workspace_manager_title", "Scene collections and profiles"),
                (
                    "workspace_manager_hint",
                    "Collections hold scenes, sources and transitions. Profiles carry the named app context. Stream keys and tokens stay in the credential store and are never exported.",
                ),
                ("workspace_active_pair", "Active: {0} / {1}"),
                ("workspace_active_entry", "{0} (active)"),
                ("workspace_collections_section", "Scene collections"),
                ("workspace_profiles_section", "Profiles"),
                ("workspace_name", "Name"),
                ("workspace_new", "New"),
                ("workspace_rename", "Rename"),
                ("workspace_duplicate", "Duplicate"),
                ("workspace_delete", "Delete"),
                ("workspace_switch", "Switch"),
                ("workspace_export", "Export"),
                ("workspace_export_profiles", "Export profiles"),
                ("workspace_import", "Import JSON"),
                ("workspace_import_obs", "Import OBS collection"),
                ("workspace_close", "Close"),
                ("workspace_default_collection", "Collection"),
                ("workspace_default_profile", "Profile"),
                ("workspace_collection_created", "Scene collection \"{0}\" created."),
                ("workspace_collection_renamed", "Scene collection renamed to \"{0}\"."),
                (
                    "workspace_collection_duplicated",
                    "Scene collection duplicated as \"{0}\".",
                ),
                ("workspace_collection_deleted", "Scene collection \"{0}\" deleted."),
                ("workspace_collection_switched", "Switched to scene collection \"{0}\"."),
                ("workspace_profile_created", "Profile \"{0}\" created."),
                ("workspace_profile_renamed", "Profile renamed to \"{0}\"."),
                ("workspace_profile_duplicated", "Profile duplicated as \"{0}\"."),
                ("workspace_profile_deleted", "Profile \"{0}\" deleted."),
                ("workspace_profile_switched", "Switched to profile \"{0}\"."),
                ("workspace_profiles_exported", "Profiles exported to {0}."),
                (
                    "workspace_switch_blocked_output",
                    "Cannot switch scenes or profiles while recording or streaming.",
                ),
                (
                    "workspace_last_collection",
                    "The last scene collection cannot be deleted.",
                ),
                ("workspace_last_profile", "The last profile cannot be deleted."),
                ("workspace_name_required", "Enter a name first."),
                ("workspace_unknown_entry", "That entry no longer exists."),
                ("workspace_operation_failed", "Workspace action failed: {0}"),
                (
                    "workspace_repaired_warning",
                    "The saved workspace needed repair: {0} repaired entry/entries.",
                ),
                (
                    "confirm_dialog_delete_collection_title",
                    "Delete scene collection?",
                ),
                (
                    "confirm_dialog_delete_collection_message",
                    "Delete \"{0}\"? Its scenes, sources and transitions are removed. The last collection cannot be deleted.",
                ),
                (
                    "confirm_dialog_delete_collection_confirm",
                    "Delete collection",
                ),
                ("confirm_dialog_delete_profile_title", "Delete profile?"),
                (
                    "confirm_dialog_delete_profile_message",
                    "Delete \"{0}\"? The last profile cannot be deleted.",
                ),
                (
                    "confirm_dialog_delete_profile_confirm",
                    "Delete profile",
                ),
                ("obs_import_title", "Import OBS collection"),
                ("obs_import_report", "Import report"),
                (
                    "obs_import_replace_hint",
                    "Applying replaces the current scene collection and its sources.",
                ),
                ("obs_import_apply", "Apply"),
                ("obs_import_mode", "Apply as"),
                ("obs_import_mode_replace", "Replace"),
                ("obs_import_mode_merge", "Merge"),
                ("obs_import_merge_hint", "Merge keeps the current scenes and sources and adds the imported ones. A scene whose name already exists gets a number."),
                ("obs_import_merge_adds", "Adds {0} scene(s), {1} new source(s) and {2} scene item(s)."),
                ("obs_import_merge_renames", "Renamed to stay unique:"),
                ("obs_import_merged", "Merged {0}: {1} scene(s) added, {2} renamed."),
                ("obs_import_merged_plain", "Merged {0}: {1} scene(s) added."),
                ("obs_import_failed", "Could not import OBS collection: {0}"),
                ("obs_import_applied", "OBS collection imported from {0}."),
                (
                    "obs_import_applied_notes",
                    "OBS collection imported from {0} ({1} difference(s) noted).",
                ),
                ("scenes_obs_recheck", "Check the OBS file"),
                (
                    "scenes_obs_recheck_hint",
                    "Read the collection file this import came from again and show what changed in OBS since then",
                ),
                ("obs_recheck_title", "OBS file changed"),
                ("obs_recheck_path", "File: {0}"),
                (
                    "obs_recheck_unchanged",
                    "Nothing changed in this file since the import.",
                ),
                (
                    "obs_recheck_collection",
                    "The collection is now called {1} (it was {0}).",
                ),
                ("obs_recheck_scenes_added", "Scenes added in OBS:"),
                ("obs_recheck_scenes_removed", "Scenes no longer in the file:"),
                ("obs_recheck_sources_added", "Sources added in OBS:"),
                ("obs_recheck_sources_removed", "Sources no longer in the file:"),
                (
                    "obs_recheck_notes_added",
                    "{0} difference(s) the import did not report.",
                ),
                (
                    "obs_recheck_notes_resolved",
                    "{0} difference(s) the import reported are gone.",
                ),
                ("obs_recheck_import", "Import again"),
                (
                    "obs_recheck_failed",
                    "Could not read the OBS collection again: {0}",
                ),
                (
                    "obs_recheck_none",
                    "There is no imported OBS collection to check.",
                ),
                ("scenes_hotkey", "Scene hotkey"),
                ("scene_overlay", "Scene overlay"),
                ("scene_overlay_enabled", "Enable overlay"),
                ("scene_overlay_text", "Overlay text"),
                ("scene_overlay_hint", "Text overlays are shown above the scene preview."),
                ("scene_composition_toggle", "Send the active scene to recording and stream"),
                ("scene_composition_hint", "Composes the active scene at 1920x1080. Screen, game, webcam and browser layers carry real pixels; the remaining kinds keep their layout tile until their renderers exist. Turn this off to record the raw capture resolution."),
                ("chroma_key", "Chroma key"),
                ("chroma_key_enabled", "Enable green-screen removal"),
                ("chroma_key_similarity", "Similarity"),
                ("chroma_key_smoothness", "Smoothness"),
                ("multi_view_enabled", "Show multi-view scene grid"),
                ("multiview_title", "Multi-view"),
                ("multiview_preview_badge", "Preview"),
                ("multiview_not_ready", "Not ready"),
                ("scene_health_no_sources", "The scene has no source."),
                ("scene_health_all_hidden", "Every source in the scene is hidden."),
                (
                    "scene_health_no_device",
                    "{0} has no capture device chosen."
                ),
                ("scene_warning_title", "This scene is not ready"),
                ("scene_warning_body", "Switch to {0} anyway?"),
                ("scene_warning_switch", "Switch anyway"),
                ("projector_open", "Open projector preview"),
                ("projector_close", "Close projector preview"),
                ("projector_fallback", "Projector preview is available in this window; a separate-display backend is pending."),
                ("scenes_assign_hotkey", "Assign"),
                ("scenes_hotkey_assigned", "Scene hotkey assigned."),
                ("scenes_auto_switch", "Auto-switch by window title"),
                ("scenes_add_auto_switch", "Add rule"),
                ("scenes_duplicate", "Duplicate"),
                ("scenes_duplicate_name", "Copy of {0}"),
                ("scenes_folder", "Folder"),
                ("scenes_collapse", "Collapse"),
                ("scenes_expand", "Expand"),
                ("scenes_search_placeholder", "Search scenes…"),
                ("scenes_search_mode_anywhere", "Match anywhere"),
                ("scenes_search_mode_starts_with", "Starts with"),
                ("scenes_search_clear", "Clear search"),
                ("scenes_search_no_matches", "No scene matches “{0}”."),
                ("scenes_filter_components", "Show components"),
                ("scenes_filter_color", "Colour"),
                ("scenes_filter_color_any", "Any colour"),
                ("scenes_color_label", "Colour label"),
                ("scenes_color_neutral", "No colour"),
                ("scenes_color_blue", "Blue"),
                ("scenes_color_green", "Green"),
                ("scenes_color_purple", "Purple"),
                ("scenes_color_amber", "Amber"),
                ("scenes_color_red", "Red"),
                ("scenes_color_teal", "Teal"),
                ("scenes_color_custom", "Custom colour"),
                ("scenes_move_to_folder", "Move to folder"),
                ("scenes_move_to_top", "Move to the top level"),
                ("scenes_moved", "Moved \"{0}\" to \"{1}\"."),
                ("scenes_moved_to_top", "Moved \"{0}\" to the top level."),
                ("scenes_component", "Component"),
                ("scenes_components_group", "Components"),
                ("scenes_primary", "Live scene"),
                ("scenes_drag_hint", "Drag a scene onto a folder to nest it, or onto the top-level row to un-nest it."),
                ("scenes_row_actions", "Scene actions"),
                ("scenes_selected_count", "{0} selected"),
                ("scenes_selected_hidden", "({0} hidden by the filter)"),
                ("scenes_selection_hint", "Ctrl/Cmd-click adds a scene, Shift-click extends the range, Ctrl/Cmd+A selects the visible rows, Esc clears the selection."),
                ("scenes_selection_actions", "Selection actions"),
                ("scenes_selection_select_all", "Select visible"),
                ("scenes_selection_clear", "Clear selection"),
                ("scenes_bulk_moved", "Moved {0} scenes to \"{1}\"."),
                ("scenes_bulk_moved_to_top", "Moved {0} scenes to the top level."),
                ("scenes_bulk_color_set", "Colour label applied to {0} scenes."),
                ("scenes_bulk_kind_set", "Scene kind applied to {0} scenes."),
                ("scenes_bulk_removed", "{0} scenes removed."),
                ("confirm_dialog_bulk_delete_title", "Delete the selected scenes?"),
                ("confirm_dialog_bulk_delete_message", "Delete {0} scenes? Their contents move one level up, and the whole deletion is a single undo step."),
                ("confirm_dialog_bulk_delete_confirm", "Delete scenes"),
                ("folder_transition", "Default transition"),
                ("folder_transition_inherits", "Inherits"),
                ("folder_transition_clear", "Inherit collection default"),
                ("folder_transition_set", "Transition for \"{0}\": {1}"),
                ("folder_transition_cleared", "\"{0}\" inherits the collection default again."),
                ("scenes_live_badge", "Live"),
                ("scene_hierarchy_cycle", "\"{0}\" cannot be moved into its own subfolder."),
                ("scene_hierarchy_self", "A scene cannot be moved into itself."),
                ("scene_hierarchy_unknown", "The target scene no longer exists."),
                ("transition", "Transition"),
                ("transition_duration", "Duration"),
                ("transition_in_progress", "Transitioning…"),
                ("studio_mode", "Studio Mode"),
                ("studio_mode_enabled", "Studio Mode enabled."),
                ("studio_mode_disabled", "Studio Mode disabled."),
                ("studio_program_label", "Program: {0}"),
                ("studio_preview_label", "Preview: {0}"),
                ("studio_take", "Take"),
                ("studio_take_hint", "Take the selected Preview scene live with the configured transition."),
                ("studio_preview_selected", "Preview selected: \"{0}\"."),
                ("studio_taken", "Preview taken live: \"{0}\"."),
                ("composition", "Source composition"),
                ("composition_no_scene", "Select or create a scene first."),
                ("composition_add_source", "Add source"),
                ("composition_add", "Add"),
                ("composition_device_picker", "Device"),
                ("composition_device_default", "Default (automatic)"),
                ("composition_device_none", "No devices detected."),
                ("camera_none", "No camera found."),
                ("game_detection_running_marker", "running now"),
                ("game_detection_group_steam", "Steam"),
                ("game_detection_group_epic", "Epic Games Store"),
                ("game_detection_group_gog", "GOG"),
                ("game_detection_group_origin", "Origin"),
                ("game_detection_group_eaapp", "EA app"),
                ("game_detection_group_battlenet", "Battle.net"),
                ("game_detection_group_other_windows", "Other windows"),
                ("composition_device_attached", "Source added with device \"{0}\"."),
                ("composition_empty", "No sources in this scene yet."),
                ("composition_layers", "Layers"),
                ("composition_layers_hint", "Top row is the front layer."),
                ("composition_properties", "Source properties"),
                ("composition_visible", "Visible"),
                ("composition_locked", "Locked"),
                ("composition_position", "Position"),
                ("composition_size", "Size"),
                ("composition_opacity", "Opacity"),
                ("composition_crop", "Crop"),
                ("composition_lower", "Send backward"),
                ("composition_raise", "Bring forward"),
                ("composition_duplicate_source", "Duplicate source"),
                ("composition_copy", "Copy item"),
                ("composition_filters_window", "Filters"),
                ("composition_menu_filters", "Filters…"),
                ("composition_menu_properties", "Properties"),
                ("composition_menu_transform", "Transform"),
                ("composition_menu_reset_transform", "Reset position and size"),
                ("composition_menu_reset_crop", "Reset crop"),
                ("composition_menu_order", "Order"),
                ("composition_menu_front", "Bring to front"),
                ("composition_menu_back", "Send to back"),
                ("composition_drag_hint", "Drag a layer onto another. The upper half puts it in front, the lower half behind."),
                ("composition_order_changed", "Layer order changed."),
                ("gaming_setup_open", "Set up Gaming scene"),
                ("gaming_setup_title", "Gaming setup assistant"),
                ("gaming_setup_intro", "Three short setup steps build a ready Gaming scene. You can skip any step and review everything before creating it."),
                ("gaming_setup_step_capture", "Game or screen"),
                ("gaming_setup_step_webcam", "Webcam"),
                ("gaming_setup_step_audio", "Audio"),
                ("gaming_setup_step_review", "Review"),
                ("gaming_setup_step_counter", "Step {0} of {1}"),
                ("gaming_setup_game_capture", "Game Capture"),
                ("gaming_setup_screen_capture", "Screen Capture"),
                ("gaming_setup_capture_hint", "Pick what the scene should capture. Running games and installed games by launcher come from local detection."),
                ("gaming_setup_no_capture_devices", "No game window or screen found. You can still choose a capture type or skip this step."),
                ("gaming_setup_webcam_hint", "The webcam starts as a small picture in the bottom-right corner. You can move and resize it later."),
                ("gaming_setup_webcam_no_camera", "No camera found. Skip this step and add a camera later."),
                ("gaming_setup_camera_preview", "Camera preview"),
                ("gaming_setup_camera_preview_waiting", "Waiting for the camera picture…"),
                ("gaming_setup_camera_preview_select", "Select a camera to see the preview."),
                ("gaming_setup_audio_hint", "Choose a microphone and/or desktop audio. Nothing is recorded and capture does not start here."),
                ("gaming_setup_microphone", "Microphone"),
                ("gaming_setup_desktop_audio", "Desktop audio"),
                ("gaming_setup_no_audio_devices", "No audio device found. Skip this step and set up audio later."),
                ("gaming_setup_no_selection", "None selected"),
                ("gaming_setup_skip", "Skip"),
                ("gaming_setup_back", "Back"),
                ("gaming_setup_next", "Next"),
                ("gaming_setup_finish", "Create scene"),
                ("gaming_setup_cancel", "Cancel"),
                ("gaming_setup_summary_scene", "Scene to create: {0}"),
                ("gaming_setup_summary_capture", "Game or screen: {0}"),
                ("gaming_setup_summary_webcam", "Webcam: {0}"),
                ("gaming_setup_summary_microphone", "Microphone: {0}"),
                ("gaming_setup_summary_desktop_audio", "Desktop audio: {0}"),
                ("gaming_setup_summary_skipped", "Skipped"),
                ("gaming_setup_summary_none", "Not selected"),
                ("gaming_setup_name_in_use", "\"Gaming\" already exists. The new scene will be called \"{0}\"."),
                ("gaming_setup_created", "Scene \"{0}\" created."),
                ("gaming_setup_failed", "Could not create the scene: {0}"),
                ("gaming_setup_safe_note", "The assistant never starts recording, streaming or a network request."),
                ("gaming_setup_device_missing", "The selected device is no longer available and is not used."),
                ("gaming_setup_level", "Audio level"),
                ("gaming_setup_missing_game", "No game detected"),
                ("gaming_setup_device_auto", "Default (automatic)"),
                ("obs_welcome_title", "Welcome to Rivulet"),
                ("obs_welcome_intro", "You can take over your OBS scene collection. Rivulet reads the file OBS saves and keeps your scene order, sources and item positions."),
                ("obs_welcome_found", "OBS collections found on this computer:"),
                ("obs_welcome_none", "No OBS collection found. Rivulet looked in:"),
                ("obs_welcome_differences", "What changes"),
                ("obs_welcome_diff_folder", "OBS groups become folders. A folder can hold scenes, as an OBS group holds sources."),
                ("obs_welcome_diff_canvas", "Rivulet works on a 1920x1080 canvas. Other OBS canvases are scaled to fit."),
                ("obs_welcome_diff_transition", "Transitions belong to folders, not to the whole collection."),
                ("obs_welcome_diff_filters", "OBS filters do not come along. Source types Rivulet does not know are skipped and listed."),
                ("obs_welcome_import", "Import collection"),
                ("obs_welcome_skip", "Not now"),
                ("obs_welcome_close", "Close"),
                ("obs_welcome_imported", "{0} scene(s) and {1} source(s) imported. These differences remain:"),
                ("obs_welcome_no_differences", "Every source and item mapped without a difference."),
                ("obs_welcome_import_failed", "The import failed: {0}"),
                ("close_guard_title", "Close Rivulet?"),
                ("close_guard_body_streaming", "A stream is running. If you close now, the stream stops."),
                ("close_guard_body_recording", "A recording is running. If you close now, the recording stops and may be incomplete."),
                ("close_guard_body_both", "A stream and a recording are running. If you close now, both stop."),
                ("close_guard_close", "Close anyway"),
                ("close_guard_cancel", "Keep running"),
                ("obs_check_title", "Check after the import"),
                ("obs_check_hint_add_source", "Add the source again, or pick a device."),
                ("obs_check_hint_replace_placeholder", "Replace the placeholder with the matching Rivulet source."),
                ("obs_check_hint_recreate_effect", "Set up the effect again."),
                ("obs_check_hint_check_layout", "Check the position and size of the layers."),
                ("obs_check_hint_check_order", "Check the scene order."),
                ("obs_check_hint_pick_scene", "Pick the scene that should start."),
                ("obs_check_hint_check_groups", "Check the group order and nesting."),
                ("obs_check_hint_set_transition", "Set the transition for this collection or folder."),
                ("autosave_title", "Restore your last session?"),
                ("autosave_body", "Rivulet did not shut down cleanly. The last autosave has {0} scenes and {1} sources."),
                ("autosave_restore", "Restore"),
                ("autosave_discard", "Discard"),
                ("autosave_restored", "Session restored from the autosave."),
                ("stats_title", "Statistics"),
                ("stats_toggle", "Statistics"),
                ("stats_close", "Hide"),
                ("stats_idle", "Nothing is recording or streaming."),
                ("stats_row_fps", "Frame rate (FPS)"),
                ("stats_row_encode_load", "Encoder load"),
                ("stats_row_frames", "Frames"),
                ("stats_row_size", "File size"),
                ("stats_row_uptime", "Uptime"),
                ("stats_row_bitrate", "Bitrate"),
                ("stats_row_dropped", "Dropped frames"),
                ("stats_row_queue", "Queue fill"),
                ("composition_paste", "Paste item"),
                ("composition_copy_ok", "Scene item copied"),
                ("composition_paste_ok", "Scene item pasted"),
                ("composition_paste_empty", "Clipboard is empty — copy a scene item first"),
                ("composition_delete_source", "Delete source"),
                ("composition_delete_hint", "Delete the selected source (locked sources are kept)."),
                ("composition_source_locked", "Source is locked."),
                ("composition_source_deleted", "Source \"{0}\" deleted."),
                // Confirmation dialogs for destructive actions
                ("confirm_dialog_cancel", "Cancel"),
                ("confirm_dialog_delete", "Delete"),
                ("confirm_dialog_delete_source_title", "Delete source?"),
                (
                    "confirm_dialog_delete_source_message",
                    "Delete \"{0}\" and all of its scene bindings? This cannot be undone.",
                ),
                (
                    "confirm_dialog_delete_source_confirm",
                    "Delete source",
                ),
                ("confirm_dialog_remove_audio_title", "Remove audio source?"),
                (
                    "confirm_dialog_remove_audio_message",
                    "Remove \"{0}\" from the audio mixer? This cannot be undone.",
                ),
                (
                    "confirm_dialog_remove_audio_confirm",
                    "Remove audio source",
                ),
                ("confirm_dialog_remove_chat_title", "Remove chat account?"),
                (
                    "confirm_dialog_remove_chat_message",
                    "Remove the chat account \"{0}\"? Its saved token will be deleted from the OS credential vault.",
                ),
                (
                    "confirm_dialog_remove_chat_confirm",
                    "Remove account",
                ),
                ("composition_hidden", "hidden"),
                ("composition_locked_state", "locked"),
                ("section_planned", "This section is planned for milestone {0}."),
                ("mixer_unavailable", "The audio mixer is currently only available on Linux."),
                // Theme
                ("theme", "Theme"),
                ("settings_group_recording", "Recording"),
                ("settings_group_streaming", "Streaming"),
                ("settings_group_signals", "Signals"),
                ("settings_group_advanced", "Advanced"),
                ("settings_search_hint", "Filter settings…"),
                ("settings_search_clear", "Clear filter"),
                ("settings_search_matches", "Matches: {0}"),
                ("settings_search_no_results", "No setting matches “{0}”."),
                ("theme_system", "System"),
                ("theme_dark", "Dark"),
                ("theme_light", "Light"),
                // Motion (ui-005, WCAG 2.3.3 Animation from Interactions)
                ("motion", "Motion"),
                ("motion_system", "System"),
                ("motion_full", "Full"),
                ("motion_reduced", "Reduced"),
                ("motion_hint", "\"Reduced\" disables non-essential animations (preview fades, scene-transition fades) per WCAG 2.3.3; \"System\" follows the OS reduce-motion setting."),
                // Plugins (Phase 3 install/permission flow)
                ("plugins_section", "Plugins"),
                ("plugins_scan", "Rescan"),
                ("plugins_none", "No plugins found in the plugin folder."),
                ("plugins_install_root_hint", "Plugins live in a 'plugins' folder inside the Rivulet data directory; each subfolder contains a rivulet-plugin.toml manifest and a plugin.wasm binary."),
                ("plugins_broken", "Broken plugin bundles (shown by folder):"),
                ("plugins_type", "Type"),
                ("plugins_version", "Version"),
                ("plugins_api", "Host API"),
                ("plugins_publisher", "Publisher"),
                ("plugins_sandbox", "Sandbox"),
                ("plugins_sandbox_wasm", "WASM sandbox (cannot crash the app)"),
                ("plugins_status_pending", "Not reviewed"),
                ("plugins_status_enabled", "Enabled"),
                ("plugins_status_disabled", "Disabled"),
                ("plugins_review", "Review…"),
                ("plugins_enable", "Enable"),
                ("plugins_disable", "Disable"),
                ("plugins_forget", "Forget decision"),
                ("plugins_enable_blocked_hint", "Review every requested capability first (approve or deny) before enabling."),
                ("plugins_dialog_title", "Review plugin permissions"),
                ("plugins_dialog_requests", "This plugin requests:"),
                ("plugins_dialog_approve", "Approve"),
                ("plugins_dialog_deny", "Deny"),
                ("plugins_dialog_sensitive", "always denied for WASM plugins"),
                ("plugins_dialog_approve_selected", "Approve selected"),
                ("plugins_dialog_approve_all", "Approve all (except always-denied)"),
                ("plugins_dialog_deny_all", "Deny all"),
                ("plugins_dialog_done", "Done"),
                ("plugins_dialog_denied_note", "A plugin is never started while any requested capability is denied or unreviewed."),
                ("plugins_load_error", "Plugin could not be loaded"),
            ],
            Locale::De => &[
                // Recording
                ("source", "Quelle:"),
                ("screen_recording", "Bildschirmaufnahme"),
                ("windows_screen_recording", "Windows-Bildschirmaufnahme"),
                ("select_monitor", "Monitor auswählen"),
                ("select_window", "Fenster auswählen"),
                ("unknown_monitor", "Unbekannter Monitor"),
                ("refresh_sources", "Quellen aktualisieren"),
                ("camera_source", "Kamera:"),
                ("select_camera", "Kamera auswählen"),
                ("game_capture", "Game-Capture"),
                ("select_game_window", "Spiel-Fenster auswählen"),
                ("refresh_game_windows", "Fensterliste aktualisieren"),
                ("game_preview_title", "Fenster-Vorschau (live)"),
                ("game_preview_loading", "Fenster-Vorschau wird geladen…"),
                (
                    "game_preview_unavailable",
                    "Fenster-Vorschau nicht verfügbar (Fenster geschlossen oder minimiert)."
                ),
                ("start_recording", "Aufnahme starten"),
                ("stop_recording", "Aufnahme stoppen"),
                ("pause_recording", "Pausieren"),
                ("resume_recording", "Fortsetzen"),
                ("mute_recording", "Stummschalten"),
                ("unmute_recording", "Ton einschalten"),
                ("recording_in_progress", "Aufnahme läuft ({0}s)"),
                (
                    "recording_metrics",
                    "FPS {0} · Encoder-Last {1} · Datei {2}",
                ),
                ("recording_preview_title", "Aufnahmevorschau"),
                ("recording_preview_ready", "Vorschau bereit"),
                ("recording_preview_active", "Aufnahmevorschau aktiv"),
                ("recording_preview_waiting", "Warte auf den ersten Frame…"),
                ("recording_preview_select_source", "Wähle eine Quelle für die Vorschau aus."),
                ("recording_saved", "Aufnahme gespeichert."),
                ("recording_finalizing", "Aufnahme wird finalisiert…"),
                (
                    "recording_check_ok",
                    "Aufnahme gespeichert: {0}s, Bild und Ton."
                ),
                (
                    "recording_check_video_only",
                    "Aufnahme gespeichert: {0}s, nur Bild (keine Tonspur)."
                ),
                (
                    "recording_check_ok_no_duration",
                    "Aufnahme gespeichert: Bild und Ton, Dauer unbekannt."
                ),
                (
                    "recording_check_video_only_no_duration",
                    "Aufnahme gespeichert: nur Bild (keine Tonspur), Dauer unbekannt."
                ),
                (
                    "recording_check_no_video",
                    "Aufnahme gespeichert, aber die Datei hat keine Bildspur."
                ),
                (
                    "recording_check_failed",
                    "Aufnahme gespeichert, aber die Datei ist nicht lesbar: {0}"
                ),
                (
                    "record_no_audio_source",
                    "Diese Aufnahme hat keinen Ton: keine Tonquelle ist aktiv oder erreichbar."
                ),
                (
                    "record_dropped_note",
                    "Die Aufnahme hat {0} Bilder verworfen: das Spiel lief schneller, als die Datei aufnehmen konnte."
                ),
                ("audio_source_level", "Pegel"),
                ("mac_permission_hint", "Aktiviere Bildschirmaufnahme für Rivulet in Systemeinstellungen → Datenschutz & Sicherheit → Bildschirmaufnahme und starte Rivulet danach neu, um Monitore und Fenster aufzulisten."),
                ("mac_video_only_hint", "Nur-Video-Aufnahme (noch keine System-/Mikrofon-Audioaufnahme)."),
                ("mac_audio_hint", "Audio: System über Loopback-Treiber (BlackHole/Soundflower/VB-Cable) + Mikrofon, als getrennte Spuren aufgenommen."),
                ("mac_source_monitor", "Monitor"),
                ("mac_source_window", "Fenster"),
                ("mac_none", "Keine Auswahl"),
                ("ndi_section", "NDI-Ausgang (LAN)"),
                ("ndi_enable", "NDI-Monitor-Feed beim Aufnehmen oder Streamen veröffentlichen"),
                ("ndi_name", "NDI-Quellenname"),
                ("ndi_group", "NDI-Gruppe (optional)"),
                ("ndi_hint", "Veröffentlicht das codierte H.264-Video als NDI-Quelle im lokalen Netzwerk (erfordert das NewTek-GStreamer-Plugin „ndi“ mit ndisink). Gilt ab dem nächsten Aufnahme-/Stream-Start."),
                ("ndi_plugin_missing", "Das NDI-Sink-Plugin (ndisink) ist in dieser GStreamer-Installation nicht verfügbar — installiere das NewTek-NDI-Plugin zum Veröffentlichen."),
                ("ndi_name_required", "Der NDI-Quellenname darf nicht leer sein."),
                ("no_source_selected", "Keine Aufnahmequelle ausgewählt."),
                ("invalid_source", "Ausgewählte Quelle ist ungültig."),
                ("invalid_monitor", "Ausgewählter Monitor ist ungültig."),
                ("invalid_window", "Ausgewähltes Fenster ist ungültig."),
                (
                    "recording_no_frames",
                    "{0} Sekunden lang keine Frames empfangen — Aufnahme gestoppt.",
                ),
                // Capture backend (G2)
                (
                    "backend_desktop_duplication",
                    "Capture-Backend: DXGI Desktop Duplication (Zero-Copy-GPU)",
                ),
                ("backend_wgc", "Capture-Backend: Windows Graphics Capture (Fallback)"),
                (
                    "backend_wgc_fallback",
                    "Capture-Backend: Windows Graphics Capture (Fallback — {0})",
                ),
                (
                    "backend_vulkan_layer",
                    "Capture-Backend: Vulkan-Layer (Zero-Copy-Fullscreen)",
                ),
                (
                    "backend_opengl_hook",
                    "Capture-Backend: OpenGL-Hook (wglSwapBuffers)",
                ),
                (
                    "backend_opengl_hook_fallback",
                    "Capture-Backend: OpenGL-Hook (wglSwapBuffers — {0})",
                ),
                (
                    "backend_pipewire_portal",
                    "Capture-Backend: PipeWire-Portal (Fullscreen)",
                ),
                (
                    "backend_pipewire_portal_fallback",
                    "Capture-Backend: PipeWire-Portal ({0})",
                ),
                ("backend_none", "Capture-Backend: nicht aktiv"),
                // Source kinds (S1)
                ("source_image", "Bild"),
                ("source_image_single", "Einzelbild"),
                ("source_image_folder", "Bilderordner (Slideshow)"),
                ("source_image_interval", "Slideshow-Intervall"),
                ("source_image_no_images", "Keine Bilder gefunden"),
                // Text source (S3)
                ("source_text_font_size", "Schriftgröße"),
                ("source_text_font_name", "Schriftart"),
                ("source_text_color", "Textfarbe"),
                ("source_text_background", "Hintergrund"),
                ("source_text_outline", "Umriss"),
                ("source_text_alignment", "Ausrichtung"),
                ("source_text_scroll", "Scrollen"),
                ("source_text_scroll_speed", "Scrollgeschwindigkeit"),
                // Webcam source (S4)
                ("source_webcam_device", "Gerät"),
                ("source_webcam_resolution", "Auflösung"),
                ("source_webcam_fps", "Bildrate"),
                ("source_webcam_format", "Pixelformat"),
                ("source_webcam_mirror", "Spiegeln"),
                ("source_webcam_active", "Kamera aktiv"),
                ("source_webcam_inactive", "Kamera inaktiv"),
                // Color source (S7)
                ("source_color_name", "Farbquelle"),
                ("source_color_fill", "Szene füllen"),
                ("source_color_custom_size", "Benutzergröße"),
                // Media source (S6)
                ("source_media_file", "Datei"),
                ("source_media_playback", "Wiedergabe"),
                ("source_media_speed", "Geschwindigkeit"),
                ("source_media_volume", "Lautstärke"),
                ("source_media_loop", "Schleife"),
                ("source_media_once", "Einmal"),
                ("source_media_freeze", "Auf letztem Frame frieren"),
                ("source_media_restart", "Bei Szenenstart neu starten"),
                ("source_media_muted", "Stumm"),
                // Audio source (S8)
                ("source_audio_application", "Anwendung"),
                ("source_audio_input", "Eingabegerät"),
                ("source_audio_output", "Ausgabegerät"),
                ("source_audio_mixed", "Gemischt"),
                ("source_audio_active", "Audio aktiv"),
                ("source_audio_inactive", "Audio inaktiv"),
                ("source_text", "Text"),
                ("source_webcam", "Webcam"),
                ("source_browser", "Browser"),
                ("browser_source", "Browserquelle"),
                ("browser_url", "URL"),
                ("browser_apply_url", "URL übernehmen"),
                ("browser_url_applied", "Browser-URL aktualisiert."),
                ("browser_viewport", "Ansichtsgröße"),
                ("browser_apply_viewport", "Größe übernehmen"),
                ("browser_interaction", "Interaktion erlauben"),
                ("browser_transparent", "Transparenter Hintergrund"),
                ("browser_zoom", "Zoom"),
                ("browser_css", "Benutzerdefiniertes CSS"),
                ("browser_frame_ready", "Browser-Frame bereit: {0}×{1} (#{2})"),
                ("browser_preview_pending", "Warte auf den Webview-Renderer…"),
                ("browser_no_source", "Füge eine Browserquelle hinzu oder wähle eine aus, um sie einzurichten."),
                ("alert_overlay_title", "Alert-Overlay importieren"),
                ("alert_provider_streamlabs", "Streamlabs"),
                ("alert_provider_streamelements", "StreamElements"),
                ("alert_provider_custom", "Eigene URL"),
                ("alert_token", "Widget-Token"),
                ("alert_token_hint", "Token aus dem Dashboard einfügen"),
                ("alert_import", "Overlay importieren"),
                ("alert_imported", "Alert-Overlay in die Browserquelle importiert."),
                ("alert_overlay_note", "Die Browserquelle rendert die Widget-Seite; deaktiviere Interaktion, damit das Overlay nie den Fokus stiehlt."),
                ("source_media", "Medien"),
                ("source_color", "Farbe"),
                ("source_game_capture", "Game-Capture"),
                ("source_screen_capture", "Bildschirm-Capture"),
                ("source_audio", "Audio"),
                // Replay buffer
                ("replay_buffer", "Replay-Puffer"),
                ("replay_off", "Aus"),
                ("replay_seconds", "{0} Sekunden"),
                (
                    "replay_hint",
                    "Hält die letzten {0} Sekunden des Videos im Speicher, während du aufnimmst. Drücke {1} (oder den Button), um sie als MP4-Clip zu speichern.",
                ),
                ("save_replay", "Replay speichern"),
                ("replay_saved", "Replay gespeichert: {0}"),
                ("replay_save_failed", "Replay konnte nicht gespeichert werden: {0}"),
                // Hotkeys
                ("hotkey_record", "Aufnahme starten/stoppen"),
                ("hotkey_pause", "Aufnahme pausieren/fortsetzen"),
                ("hotkey_mute", "Audio stummschalten"),
                ("hotkey_save_replay", "Replay speichern"),
                ("hotkey_delete_source", "Ausgewählte Quelle löschen"),
                ("hotkeys_section", "Tastenkürzel"),
                ("hotkeys_hint", "In-App-Tastenkürzel umbelegen. Unter Windows funktionieren die Aktions-Kürzel auch, wenn die App nicht fokussiert ist; zerstörende Aktionen (löschen) bleiben in-app."),
                ("modifier_ctrl", "Strg"),
                ("modifier_alt", "Alt"),
                ("modifier_shift", "Umschalt"),
                ("paused", "Pausiert"),
                ("muted", "Stumm"),
                // Codec selection
                ("video_codec", "Video-Codec"),
                ("recording_container", "Container"),
                ("auto_remux", "Nach Stopp zu MP4 remuxen"),
                ("rate_control", "Rate-Control"),
                ("rate_mode", "Modus"),
                ("video_effects", "Video-Effekte"),
                ("vf_brightness", "Helligkeit"),
                ("vf_contrast", "Kontrast"),
                ("vf_saturation", "Sättigung"),
                ("vf_hue", "Farbton"),
                ("vf_blur", "Weichzeichnen"),
                ("vf_sharpen", "Schärfen"),
                ("rate_quality", "Qualität (0-51, niedriger ist besser)"),
                ("rate_max_bitrate", "Max. Bitrate (kbit/s)"),
                ("rate_custom_options", "Zusätzliche Encoder-Optionen"),
                ("split_after", "Aufteilen nach (s):"),
                ("seconds", "s"),
                ("auto_record_with_stream", "Automatisch mit Stream aufnehmen"),
                ("recording_preset", "Preset"),
                // Overlay
                ("overlay_toggle", "Overlay (Timer + FPS)"),
                // Region capture
                ("capture_region", "Bereich aufnehmen"),
                ("region_select", "Bereich auswählen…"),
                ("region_status", "{0}×{1} @ ({2},{3})"),
                ("region_editor_title", "Aufnahmebereich auswählen"),
                (
                    "region_hint",
                    "Ziehen Sie auf der Vorschau, um den Aufnahmebereich zu wählen, oder geben Sie unten Werte ein.",
                ),
                ("region_x", "X"),
                ("region_y", "Y"),
                ("region_width", "B"),
                ("region_height", "H"),
                ("region_full_monitor", "Gesamter Monitor"),
                ("region_apply", "Übernehmen"),
                ("region_cancel", "Abbrechen"),
                ("region_preview_failed", "Vorschau nicht verfügbar: {0}"),
                ("region_preview_unavailable", "der Monitor konnte nicht erfasst werden"),
                // Audio
                ("audio_mixer", "Audio-Mixer"),
                ("start_audio", "Audio starten"),
                ("stop_audio", "Audio stoppen"),
                ("running", "läuft"),
                ("system_audio", "Systemaudio"),
                ("microphone", "Mikrofon"),
                ("separate_tracks", "Getrennte Tracks"),
                ("export_track_system", "Systemaudio auf eigenem Track exportieren"),
                ("export_track_microphone", "Mikrofon auf eigenem Track exportieren"),
                ("multi_track_mapping", "Jede Quelle wird auf einem eigenen Track in der Ausgabedatei gespeichert (getrennt vom Live-Mix); ein Track wird nur exportiert, solange die Quelle erfasst wird."),
                (
                    "audio_capture_unavailable",
                    "Audio-Capture nicht verfügbar: {0}",
                ),
                ("audio_start_failed", "Audio-Start fehlgeschlagen: {0}"),
                (
                    "audio_filters_skipped",
                    "Audiofilter übersprungen (fehlende GStreamer-Elemente): {0}",
                ),
                ("peak", "Peak: {0} dB"),
                // Updates
                ("updates", "Updates"),
                ("updates_current_version", "Aktuelle Version: {0}"),
                ("check_for_updates", "Auf Updates prüfen"),
                ("update_checking", "Suche nach Updates..."),
                ("update_up_to_date", "Du bist auf dem neuesten Stand."),
                ("update_available", "Update {0} ist verfügbar."),
                ("update_hint_top_bar", "Update {0}"),
                ("updates_new_version", "Neue Version: {0}"),
                ("update_asset_size", "Größe: {0}"),
                ("update_download_install", "Herunterladen & Installieren"),
                ("update_release_notes", "Versionshinweise"),
                ("update_skip_version", "Diese Version überspringen"),
                (
                    "update_version_skipped",
                    "Version {0} wird übersprungen. Hinweise erscheinen wieder für ein neueres Release.",
                ),
                ("update_show_skipped_version", "Wieder anzeigen"),
                ("update_downloading", "Lade {0} herunter..."),
                ("update_downloaded", "Update heruntergeladen."),
                ("update_install", "Installieren & Neu starten"),
                (
                    "update_install_blocked",
                    "Beende zuerst die Aufnahme oder den Stream, bevor du installierst.",
                ),
                (
                    "recording_blocked_installing",
                    "Ein Update wird installiert. Nach dem Neustart kannst du wieder aufnehmen.",
                ),
                ("update_installing", "Installiere Update..."),
                (
                    "update_installed_restart",
                    "Update installiert. Bitte starte Rivulet neu.",
                ),
                ("update_error", "Update fehlgeschlagen: {0}"),
                (
                    "update_error_rate_limited",
                    "Das Anfrage-Limit von GitHub ist aufgebraucht. Versuche es später erneut.",
                ),
                (
                    "update_error_rate_limited_at",
                    "Das Anfrage-Limit von GitHub ist aufgebraucht. Versuche es nach {0} erneut.",
                ),
                (
                    "update_error_offline",
                    "GitHub ist nicht erreichbar. Prüfe deine Internetverbindung.",
                ),
                (
                    "update_error_server",
                    "GitHub hat mit einem Fehler geantwortet (HTTP {0}). Versuche es später erneut.",
                ),
                (
                    "update_error_server_unreadable",
                    "GitHub hat eine Antwort gesendet, die Rivulet nicht lesen konnte. Versuche es später erneut.",
                ),
                // Language picker
                ("language", "Sprache"),
                ("file_menu", "Datei"),
                ("quit", "Beenden"),
                ("audio_filters", "Filter"),
                ("filter_noise_gate", "Gate (System)"),
                ("filter_expander", "Exp (System)"),
                ("filter_gain", "Verstärkung (dB)"),
                ("filter_track_system", "System"),
                ("filter_track_microphone", "Mikro"),
                ("filter_eq", "10-Band-EQ"),
                ("eq_system", "System"),
                ("eq_microphone", "Mikro"),
                // Multi-Track-Audio-Routing (M6, Issue #154 Phase 2)
                ("filter_compressor", "Kompressor"),
                ("filter_limiter", "Limiter"),
                ("audio_source_add", "Quelle hinzufügen"),
                ("audio_source_remove", "Entfernen"),
                ("audio_source_removed", "Audioquelle \"{0}\" entfernt."),
                ("audio_source_name", "Quellenname"),
                ("audio_source_default_name", "Neue Quelle"),
                ("audio_source_mute", "Stumm"),
                ("audio_source_kind_app", "Anwendung"),
                ("audio_source_kind_input", "Eingabegerät"),
                ("audio_source_kind_output", "Ausgabegerät"),
                ("audio_source_kind_mixed", "Gemischt"),
                ("audio_routing_sources", "Audio-Quellen"),
                ("audio_routing_record", "Aufnahme"),
                ("audio_routing_stream", "Stream"),
                ("audio_routing_hint", "Wähle, welche Ausgaben diese Quelle erhalten"),
                ("audio_routing_inline", "Quellen"),
                ("audio_routing_legacy_active", "Keine gerouteten Quellen — die klassische System/Mikrofon-Aufnahme ist aktiv."),
                // Per-track audio model (issue #242)
                ("audio_tracks_panel_title", "Tracks"),
                ("audio_tracks_hint", "Quellen speisen jeden Track, in dem sie Mitglied sind; die Aufnahme erhält einen Track pro Track. Der Stream kodiert den Send-Track."),
                ("audio_tracks_track", "Track"),
                ("audio_tracks_enabled", "Aktiv"),
                ("audio_tracks_gain", "Master-Pegel"),
                ("audio_tracks_send", "Send"),
                ("audio_tracks_send_hint", "Diesen Track in den Stream kodieren"),
                ("audio_tracks_members", "Mitglied von"),
                ("audio_tracks_membership_hint", "Diese Quelle in den Track einspeisen"),
                ("audio_source_pick_process", "Prozess"),
                ("audio_source_refresh_processes", "Prozessliste aktualisieren"),
                ("audio_source_no_process_selected", "Prozess auswählen…"),
                ("audio_source_pid_required", "Wähle oben einen Prozess — ohne ihn hat die Quelle kein Aufnahmeziel."),
                ("audio_app_capture_failed", "Prozess-Audio-Aufnahme für pid {0} fehlgeschlagen: {1}"),
                ("audio_app_fallback_hint", "macOS: Anwendungsquellen teilen sich die System-Loopback-Spur — macOS hat keine API für App-Audio-Aufnahme."),
                ("audio_source_pick_device", "Gerät"),
                ("audio_source_refresh_devices", "Geräteliste aktualisieren"),
                ("audio_source_no_device_selected", "Gerät auswählen…"),
                ("audio_source_default_device", "(Standard)"),
                ("audio_source_device_required", "Wähle oben ein Gerät — ohne es fällt die Quelle auf den System-Standard zurück."),
                ("audio_device_capture_failed", "Geräte-Audio-Aufnahme für {0} fehlgeschlagen: {1}"),
                ("audio_source_output_device_loopback_hint", "macOS: ein Ausgabegerät braucht einen virtuellen Loopback-Treiber (BlackHole, Soundflower, Loopback, VB-Cable) — macOS kann Render-Endpoints nicht zurückleiten."),
                ("audio_filter_per_source", "Filter für {0}"),
                ("audio_advanced_title", "Erweitertes Audio — {0}"),
                ("audio_sync_offset", "Sync-Versatz (ms)"),
                ("audio_monitoring_mode", "Audio-Monitoring"),
                ("audio_monitoring_off", "Monitoring aus"),
                ("audio_monitoring_only", "Nur abhören (Ausgabe stumm)"),
                ("audio_monitoring_and_output", "Abhören und ausgeben"),
                ("audio_monitoring_device", "Wiedergabegerät"),
                ("audio_monitoring_default_device", "Standardausgabe"),
                ("audio_monitoring_running", "Monitoring aktiv"),
                ("audio_monitoring_stopped", "Monitoring gestoppt"),
                ("audio_monitoring_error", "Monitoring nicht verfügbar: {0}"),
                ("audio_monitoring_start", "Monitoring starten"),
                ("audio_monitoring_stop", "Monitoring stoppen"),
                ("audio_pan", "Panorama / Balance"),
                ("audio_filter_chain", "Filterkette"),
                ("audio_filter_add", "Filter hinzufügen"),
                ("audio_filter_move_up", "Nach oben"),
                ("audio_filter_move_down", "Nach unten"),
                ("audio_filter_noise_gate", "Noise Gate"),
                ("audio_filter_expander", "Expander"),
                ("audio_filter_compressor", "Kompressor"),
                ("audio_filter_limiter", "Limiter"),
                ("audio_filter_gain", "Verstärkung"),
                ("audio_filter_equalizer", "10-Band-Equalizer"),
                ("audio_advanced_undo", "Rückgängig"),
                ("audio_advanced_redo", "Wiederholen"),
                ("obs_check_hint_check_audio", "Die Audioeigenschaften im Dialog „Erweitertes Audio“ des Mixers setzen"),
                ("audio_monitoring", "Monitoring"),
                ("monitoring_system", "Systemaudio abhören"),
                ("monitoring_microphone", "Mikrofon abhören"),
                ("monitoring_volume", "Monitoring-Lautstärke"),
                ("master_volume", "Master-Lautstärke"),
                ("master_output", "Master-Ausgabe"),
                ("output_vu", "Ausgangs-VU: {0} dB"),
                ("powered_by", "Unterstützt von"),
                ("screen_recording_unavailable", "Bildschirmaufnahme ist derzeit nur unter Linux und Windows verfügbar."),
                // Activity presence
                ("presence_ready", "Bereit"),
                ("presence_recording", "Aufnahme"),
                ("presence_streaming", "Streamt"),
                ("presence_recording_streaming", "Aufnahme + Stream"),
                ("presence_paused", "Pausiert"),
                ("presence_error", "Fehler"),
                ("presence_legend", "Was der Status bedeutet"),
                ("presence_tooltip_ready", "Es wird weder aufgenommen noch gestreamt. Standardzustand beim Start und nach dem Stoppen von Aufnahme/Stream."),
                ("presence_tooltip_recording", "Eine Aufnahme ist aktiv. Wird angezeigt, solange Capture läuft und Frames geschrieben werden."),
                ("presence_tooltip_streaming", "Ein Stream zu deinem Ingest-Server ist aktiv. Wird angezeigt, solange gestreamt wird."),
                ("presence_tooltip_recording_streaming", "Aufnahme und Stream laufen gleichzeitig."),
                ("presence_tooltip_paused", "Eine Aufnahme ist aktiv, aber pausiert: Frames werden erfasst, aber nicht geschrieben; der Zeitmesser läuft nicht weiter."),
                ("presence_tooltip_error", "Die Engine oder der Capture meldet einen Fehler (z. B. Pipeline-Fehler oder keine Frames). Wird angezeigt, bis der nächste Aufnahme-/Stream-Start beginnt."),
                ("discord_presence_enable", "Aktivität auf Discord anzeigen (Rich Presence)"),
                ("discord_presence_hint", "Teile deinen Aufnahme-/Stream-Status als
Discord Rich Presence. Enthält nie Stream-Keys, URLs, Pfade oder Fenstertitel."),
                ("discord_presence_privacy", "Es werden nur Rivulet und ein lokalisierter Status angezeigt; Stream-Keys, URLs, Pfade oder Fenstertitel werden nie übertragen."),
                ("discord_conn_off", "Nicht mit der Discord-Desktop-App verbunden (oder Aktivität deaktiviert / keine Client-ID)."),
                ("discord_conn_connecting", "Verbinde mit der Discord-Desktop-App…"),
                ("discord_conn_connected", "Verbunden — Discord zeigt den Rivulet-Status."),
                ("discord_reconnect", "Erneut verbinden"),
                ("discord_section", "Discord Rich Presence"),
                ("telemetry_section", "Telemetrie"),
                ("telemetry_enable", "Anonyme Nutzungsdaten erfassen (Opt-in)"),
                ("telemetry_note", "In diesem Build verlässt nichts das Gerät: Ereignisse werden nur lokal klassifiziert und an einen noch nicht angebundenen Sender übergeben. Es werden niemals Fenstertitel, Pfade, URLs, Stream-Keys oder andere Kennungen erfasst."),
                ("crash_report_section", "Crashreport"),
                ("crash_report_button", "Crashreport kopieren und Issue vorbereiten"),
                ("feature_request_section", "Feature-Request"),
                ("feature_request_title_label", "Titel"),
                ("feature_request_title_hint", "Kurze Zusammenfassung der Idee"),
                ("feature_request_body_label", "Beschreibung"),
                ("feature_request_body_hint", "Was soll Rivulet anders machen?"),
                ("feature_request_button", "Vorbereitetes Issue \u{f6}ffnen"),
                ("feature_request_note", "\u{d6}ffnet ein GitHub-Issue mit dem Label `enhancement`, vorausgef\u{fc}llt mit deinem Text. Stream-URLs und dein Benutzerverzeichnis werden ersetzt. Rivulet \u{fc}bertr\u{e4}gt nichts \u{2014} du pr\u{fc}fst und sendest das Issue selbst ab."),
                ("feature_request_open_failed", "Der Browser konnte nicht ge\u{f6}ffnet werden. Die Issue-URL wurde stattdessen in die Zwischenablage kopiert."),
                ("crash_report_note", "Erstellt einen redigierten Report aus dem heutigen Log, kopiert ihn in die Zwischenablage und \u{f6}ffnet ein vorbereitetes GitHub-Issue. Rivulet sendet nichts \u{2014} das Ger\u{e4}t verl\u{e4}sst nur, was du einf\u{fc}gst. Stream-URLs und dein Benutzerverzeichnis werden ersetzt; die Anzahlen stehen im Report."),
                ("crash_report_ready", "Report in die Zwischenablage kopiert. {0} Stream-URL(s) und {1} Benutzerpfad/-pfade redigiert."),
                ("crash_report_no_crash", "Report in die Zwischenablage kopiert, aber das heutige Log enth\u{e4}lt keinen Crash-Block. Bitte im Issue beschreiben, was schiefging."),
                ("help_menu", "Hilfe"),
                ("crash_report_menu", "Crashreports"),
                ("crash_upload_previous", "Vorherigen Crashreport hochladen"),
                ("crash_upload_none", "Aus der letzten Sitzung wurde kein Absturz gefunden"),
                ("crash_upload_ready", "Crashreport hochgeladen. Der Link liegt in der Zwischenablage: {0}"),
                ("crash_upload_failed", "Das Hochladen ist fehlgeschlagen. Der redigierte Report wurde stattdessen in die Zwischenablage kopiert und ein vorbereitetes Issue ge\u{f6}ffnet."),
                ("crash_upload_local", "In diesem Build ist kein Upload-Ziel angebunden, daher wurde der redigierte Crashreport in die Zwischenablage kopiert und ein vorbereitetes Issue ge\u{f6}ffnet. Es wurde nichts \u{fc}bertragen."),
                ("crash_upload_consent_title", "Crashreport aus der letzten Sitzung"),
                ("crash_upload_consent_body", "Das ist der exakt redigierte Report, der hochgeladen würde ({0} KiB):"),
                ("crash_upload_consent_not_sent", "Nicht enthalten: dein Benutzerverzeichnis (als <user>), Stream-URLs, Chat-Tokens und Dateinamen außerhalb des Reports."),
                ("crash_upload_consent_counts", "{0} Stream-URL(s) und {1} Benutzerpfad(e) redigiert."),
                ("crash_upload_consent_keep_local", "Lokal behalten"),
                ("crash_upload_consent_upload", "Hochladen"),
                ("crash_upload_consent_never", "Nicht mehr fragen"),
                ("crash_upload_consent_never_note", "Der Text anstehender Reports wird jetzt gelöscht; die Reports werden nie hochgeladen."),
                ("crash_upload_consent_ask_switch", "Bei Crashreports fragen"),
                ("crash_upload_consent_ask_switch_note", "Aus fragt nichts und löscht den Text anstehender Reports; der manuelle Weg über die Zwischenablage bleibt unverändert."),
                ("crash_upload_delivered", "Crashreport hochgeladen: {0}"),
                ("crash_upload_delivered_list", "Hochgeladene Reports"),
                ("crash_upload_retry", "Das Hochladen ist fehlgeschlagen. Rivulet versucht es später in dieser oder der nächsten Sitzung erneut und hält dafür keinen Thread offen."),
                ("crash_upload_rejected", "Der Dienst hat den Report abgelehnt ({0}). Er bleibt lokal; der manuelle Weg ist weiterhin verfügbar."),
                ("crash_upload_expired_unsent", "Ungesendet verfallen: {0} wartende Report(s) wurden ohne Entscheidung verworfen. Der Crash-Record bleibt für den manuellen Weg lokal."),
                ("crash_upload_copy_link", "Link kopieren"),
                ("crash_upload_open_report", "Report öffnen"),
                ("crash_upload_link_not_https", "Der gespeicherte Link ist keine https-Adresse und wird deshalb weder kopiert noch geöffnet."),
                ("crash_upload_waiting_list", "Wartende Reports"),
                ("crash_upload_waiting_awaiting", "wartet auf deine Entscheidung"),
                ("crash_upload_waiting_attempt", "Versuch läuft"),
                ("crash_upload_waiting_next_launch", "alle Versuche für diesen Start verbraucht"),
                ("crash_upload_waiting_due", "startet gleich"),
                ("crash_upload_waiting_next", "nächster Versuch {0} · Versuch {1}"),
                ("crash_upload_waiting_try_now", "Jetzt versuchen"),

                ("discord_client_id", "Anwendungs-Client-ID"),
                ("discord_client_id_hint", "z. B. 1234567890123456789"),
                ("discord_client_id_apply", "Übernehmen"),
                ("discord_client_id_error_not_numeric", "Ungültige Client-ID: Sie muss eine Zahl sein. Füge nur die numerische ID ein (nicht die App-URL) und ohne Leerzeichen."),
                ("discord_client_id_error_length", "Ungültige Client-ID: Discord-IDs haben 17-20 Ziffern. Prüfe, ob die gesamte ID kopiert wurde."),
                ("discord_client_id_note", "Rivulet liefert seine offizielle Discord-Anwendung mit — der Status funktioniert ohne Einrichtung. Trage hier nur für eigenes Branding eine eigene Client-ID ein; leer stellt den offiziellen Default wieder her."),
                ("discord_large_image", "Art-Asset-Schlüssel (optional)"),
                ("discord_large_image_hint", "z. B. rivulet_logo"),
                ("discord_large_image_note", "Standardmäßig wird das Rivulet-Logo über die offizielle Anwendung verwendet. Trage hier nur für eigenes Branding einen eigenen Asset-Key ein (Bild unter Rich Presence → Art Assets deiner Discord-Anwendung)."),
                ("discord_payload_error_field_too_long", "Discord lehnt Statustexte länger als 128 Zeichen ab: Das Feld {0} hätte {1} Zeichen und wird gekürzt (oder verworfen). Kürze den Spielnamen oder Status, bevor du übernimmst."),
                ("discord_payload_error_asset_key", "Der Art-Asset-Schlüssel sieht ungültig aus (nur Buchstaben, Ziffern und Unterstriche, maximal 64 Zeichen). Discord würde das Artwork stillschweigend verwerfen — prüfe den Namen im Developer-Portal."),
                // OBS WebSocket Fernbedienung (Stream Deck / TouchPortal)
                ("obs_ws_section", "OBS WebSocket (Stream Deck)"),
                ("obs_ws_enable", "Fernbedienung aktivieren"),
                ("obs_ws_port", "Port"),
                ("obs_ws_password", "Passwort (optional)"),
                ("obs_ws_password_hint", "Leer deaktiviert die Authentifizierung."),
                ("obs_ws_running", "Server läuft unter ws://127.0.0.1:{0}"),
                ("obs_ws_stopped", "Server gestoppt"),
                ("obs_ws_error", "Server konnte nicht gestartet werden: {0}"),
                ("obs_ws_hint", "OBS-WebSocket-v5-kompatibler Endpunkt für Stream Deck / TouchPortal. Szenen, Quellen, Aufnahme- und Streaming-Steuerung, optional mit Passwort-Authentifizierung."),
                // Mobile & HTTP Remote-Begleiter (Handy / Browser)
                ("remote_companion_section", "Remote-Begleiter (Handy / Browser)"),
                ("remote_companion_enable", "Fernbedienung per Handy / Browser aktivieren"),
                ("remote_companion_port", "Seiten-Port"),
                ("remote_companion_bind_lan", "Zugriff aus dem Netzwerk erlauben (LAN)"),
                ("remote_companion_bind_lan_hint", "Bindet die Seite UND den OBS-WebSocket-Server an 0.0.0.0, damit Handy oder Browser im selben Netz sie erreichen. Erfordert ein OBS-WebSocket-Passwort."),
                ("remote_companion_allow_stream_control", "Stream-Start / -Stopp remote erlauben"),
                ("remote_companion_allow_stream_control_hint", "Stream-Start/Stopp per Handy oder Browser benötigt diese ausdrückliche Freigabe; Szenen- und Aufnahmesteuerung funktionieren auch ohne."),
                ("remote_companion_running", "Seite auf {0}"),
                ("remote_companion_running_lan", "Seite auf http://<PC-LAN-IP>:{0} — gleiches Netz wie dieser PC"),
                ("remote_companion_starting", "Starte …"),
                ("remote_companion_stopped", "Seite gestoppt"),
                ("remote_companion_error", "Seite konnte nicht gestartet werden: {0}"),
                ("remote_companion_requires_obs_ws", "Die Seite benötigt den OBS-WebSocket-Server oben."),
                ("remote_companion_lan_requires_password", "Netzwerkzugriff erfordert ein OBS-WebSocket-Passwort. Bitte oben festlegen."),
                ("remote_companion_open_page", "Seite öffnen"),
                ("remote_companion_hint", "Lokal die Loopback-Adresse öffnen, auf dem Handy http://<PC-LAN-IP>:PORT im Browser. Szenen und Aufnahme brauchen keine Freigabe; Stream-Start/Stopp ist im LAN durch die Checkbox geschützt."),
                // MIDI-Controller-Mapping
                ("midi_section", "MIDI-Controller"),
                ("midi_enable", "MIDI-Eingang aktivieren"),
                ("midi_device", "Gerät"),
                ("midi_no_devices", "Keine MIDI-Eingabegeräte gefunden"),
                ("midi_channel", "Kanal"),
                ("midi_kind", "Nachricht"),
                ("midi_number", "Nummer"),
                ("midi_action", "Aktion"),
                ("midi_remove", "Entfernen"),
                ("midi_add", "Binding hinzufügen"),
                ("midi_scene", "Szene"),
                ("midi_scene_none", "(keine Szene)"),
                ("midi_action_record", "Aufnahme umschalten"),
                ("midi_action_stream", "Streaming umschalten"),
                ("midi_action_mute", "Stummschaltung umschalten"),
                ("midi_action_volume", "Master-Lautstärke"),
                ("midi_action_chroma", "Chroma-Key umschalten"),
                ("midi_action_scene", "Szene wechseln"),
                ("midi_hint", "MIDI-Nachrichten (Note/CC auf einem Kanal) auf Aktionen mappen: Szenenwechsel, Master-Lautstärke-Fader (CC-Wert 0-127), Stummschaltung und Chroma-Key-Toggles. Ideal für Controller wie den Korg NanoKontrol."),
                ("midi_learn", "Lernen"),
                ("midi_learn_waiting", "Bewege ein Bedienelement am Controller…"),
                ("midi_learn_captured", "Erfasst"),
                ("midi_learn_clear", "Zurücksetzen"),
                ("midi_presets", "Geräte-Presets"),
                ("midi_preset_name_hint", "Preset-Name"),
                ("midi_preset_save", "Als Preset speichern"),
                ("midi_preset_load", "Übernehmen"),
                ("midi_preset_apply", "Übernehmen"),
                ("midi_preset_apply_hint", "Ersetzt die aktuellen Bindings durch dieses Preset"),
                ("midi_preset_delete", "Löschen"),
                ("midi_preset_delete_hint", "Preset für das ausgewählte Gerät löschen"),
                // Navigation
                ("nav_live", "Live"),
                ("nav_record", "Aufnehmen"),
                ("nav_mixer", "Mixer"),
                ("nav_scenes", "Szenen"),
                ("nav_stream", "Stream"),
                ("nav_assistant", "Assistant"),
                ("nav_settings", "Einstellungen"),
                ("nav_help", "Hilfe"),
                ("chat_title", "Chat-Dock"),
                ("chat_platform", "Plattform"),
                ("global_issue_error", "Fehler"),
                ("global_issue_warning", "Warnung"),
                ("global_issue_info", "Info"),
                (
                    "global_issue_jump_hint",
                    "Klicken, um die Ansicht dieser Meldung zu öffnen.",
                ),
                ("chat_channel_label", "Kanal"),
                ("chat_channel_hint", "z. B. deintwitchname"),
                ("chat_channel_hint_kick", "z. B. forsen"),
                ("chat_channel_hint_youtube", "YouTube-Live-Video-ID (v=…)"),
                ("chat_connect", "Verbinden"),
                ("chat_disconnect", "Trennen"),
                ("chat_multi_hint", "Verbindet alle konfigurierten Plattform-Konten; Nachrichten von allen erscheinen unten kombiniert."),
                ("chat_account_add", "Hinzufügen"),
                ("chat_account_remove", "Entfernen"),
                ("chat_account_duplicate", "Für diese Plattform existiert bereits ein Konto."),
                ("chat_account_channel_required", "Zuerst einen Kanal eingeben."),
                (
                    "chat_token_store_failed",
                    "Token konnte nicht im Betriebssystem-Tresor gespeichert werden: {0}",
                ),
                ("chat_channel_empty", "(kein Kanal)"),
                ("chat_send_partial", "Nicht zugestellt auf: {0}."),
                ("chat_state_connected", "Verbunden"),
                ("chat_state_disconnected", "Getrennt — erneuter Versuch"),
                ("chat_state_off", "Aus"),
                ("chat_info_title", "Stream-Info (Titel / Kategorie)"),
                ("chat_info_field_title", "Titel:"),
                ("chat_info_hint_title", "Neuer Stream-Titel"),
                ("chat_info_field_game", "Spiel / Kategorie:"),
                ("chat_info_hint_game", "Spiel- oder Kategoriename"),
                ("chat_info_apply_all", "Auf alle anwenden"),
                ("chat_info_scope_all", "Alle Plattformen"),
                ("chat_info_apply_platform", "Auf {0} anwenden"),
                ("chat_info_busy", "Wird angewendet…"),
                ("chat_info_updated", "aktualisiert"),
                ("chat_info_nothing", "Titel oder Spiel eingeben, um anzuwenden."),
                ("chat_info_thread_failed", "Aktualisierung fehlgeschlagen (Worker-Thread beendet)"),
                ("chat_oauth_label", "Token (optional)"),
                ("chat_oauth_hint", "oauth:..."),
                ("chat_token_hint_kick", "Kick-Session-Token (x-sess-token)"),
                ("chat_oauth_hint_youtube", "OAuth-Token (youtube.force-ssl)"),
                ("chat_api_key_hint_youtube", "YouTube Data API-Schlüssel"),
                ("chat_live_chat_id_hint", "liveChatId"),
                (
                    "chat_youtube_quota_hint",
                    "YouTube sendet über die offizielle Live-Streaming-API: eine Nachricht kostet ~200 Quota-Einheiten aus dem Tagesbudget von 10 000 (~50 Nachrichten/Tag), Antworten hängen an der parent id der Chatzeile. Ohne beide Zugangsdaten bleibt das Konto Nur-Leser.",
                ),
                (
                    "chat_youtube_read_only",
                    "YouTube ist heute Nur-Leser: Das API-Quotabudget ist aufgebraucht. Der Empfang läuft weiter.",
                ),
                ("chat_token_hint_youtube", "nicht erforderlich"),
                ("chat_note", "Anonymes Lesen funktioniert ohne Token. Mit OAuth-Token (chat:read) erhältst du Farben und Badges. Tokens werden nie geloggt."),
                ("chat_note_kick", "Anonymes Lesen funktioniert ohne Token. Mit Session-Token kannst du senden. Tokens werden nie geloggt."),
                ("chat_note_youtube", "YouTube-Livechat wird anonym gepollt; kein Token nötig. Senden ist schreibgeschützt."),
                ("chat_read_only", "YouTube-Chat ist schreibgeschützt (Senden erfordert eine authentifizierte Browser-Session)."),
                ("chat_empty", "Noch keine Nachrichten. Chat erscheint hier, solange verbunden."),
                ("chat_send", "Senden"),
                ("chat_send_hint", "Nachricht…"),
                ("chat_send_locked", "Zum Senden werden ein Token und ein verbundener Chat benötigt."),
                ("chat_reply_tooltip", "Auf diese Nachricht antworten (als Antwort)"),
                ("chat_reply_to", "Antworte auf {0}"),
                ("chat_reply_cancel", "Antwort abbrechen"),
                ("chat_overlay_title", "Chat-Overlay (Szenen-Ebene)"),
                ("chat_overlay_scale", "Schriftgröße"),
                ("chat_overlay_lines", "Zeilen"),
                ("chat_overlay_opacity", "Panel-Deckkraft"),
                (
                    "chat_overlay_note",
                    "Bitmap-Schrift in Großbuchstaben: keine Emotes oder Badges, Nicht-ASCII-Zeichen erscheinen als '?'.",
                ),
                (
                    "chat_shared_chat_source_tooltip",
                    "Shared Chat: in einem anderen teilnehmenden Kanal geschrieben (Quellraum {0})",
                ),
                ("chat_phone_verification", "Twitch verlangt einen telefonisch verifizierten Bot-Account zum Senden — verifiziere den Account unter twitch.tv/settings/security und nutze dessen Token."),
                ("chat_rate_budget", "Sende-Budget: {0}/{1} Nachrichten"),
                ("chat_rate_limited", "Ratenlimit erreicht — das Senden pausiert, bis sich das Budget wieder füllt."),
                ("chat_rate_window", "Ratenlimit für {2}: {0} Nachrichten pro {1} s"),
                // Native Alert-Erfassung (Follows/Abos/Spenden/Raids)
                ("alert_section", "Alerts"),
                ("alert_enable", "Native Alerts im Chat-Dock anzeigen"),
                ("alert_note", "Follows, Abos, Geschenk-Abos, Spenden und Raids werden lokal geparst und im Chat-Dock angezeigt. Rein lokal: es wird nichts übertragen, und Alert-Ereignisse enthalten nie Tokens oder Secrets (ein EventSub-Geheimnis bleibt in den Einstellungen und dient nur der Signaturprüfung)."),
                ("alert_preview_button", "Alerts-Vorschau"),
                ("alert_dock_hint", "Lokale Erfassung — die Vorschau erscheint als Chat-Einträge."),
                ("alerts_dock_title", "Alerts"),
                (
                    "alerts_dock_hint",
                    "Live-Liste — Follows, Abos, Spenden und Raids aller verbundenen Plattformen an einem Ort.",
                ),
                ("alerts_dock_clear", "Leeren"),
                (
                    "alerts_dock_empty",
                    "Noch keine Alerts — verbinde eine Plattform oder drücke Alerts-Vorschau.",
                ),
                (
                    "alerts_rate_limited",
                    "{0}: {1} weitere Alerts unterdrückt (Rate-Limit)",
                ),
                ("alert_receiver_section", "Webhook-Empfänger"),
                ("alert_receiver_enable", "Lokalen Webhook-Empfänger aktivieren"),
                ("alert_receiver_port", "Port"),
                ("alert_receiver_secret", "Twitch-EventSub-Geheimnis"),
                ("alert_receiver_secret_note", "Erforderlich für die /eventsub/twitch-Route: HMAC-SHA-256-Signaturen werden gegen dieses Geheimnis geprüft. Leer deaktiviert Twitch-Zustellungen."),
                ("alert_receiver_note", "Lauscht nur auf 127.0.0.1. Echte Twitch-/Streamlabs-Zustellungen kommen per öffentlichem HTTPS — setze einen lokalen HTTPS-Terminator oder Tunnel davor und leite an diesen Port weiter (siehe docs/alerts-ingest.md)."),
                ("alert_receiver_running", "Lauscht auf {0} (nur Loopback)"),
                ("alert_receiver_error", "Empfänger konnte nicht gestartet werden: {0}"),
                ("alert_eventsub_section", "Twitch EventSub (WebSocket)"),
                ("alert_eventsub_enable", "Alerts über das Twitch-EventSub-WebSocket empfangen"),
                ("alert_eventsub_client_id", "API-Client-ID"),
                ("alert_eventsub_token", "Access-Token"),
                ("alert_eventsub_broadcaster", "Broadcaster-Benutzer-ID"),
                ("alert_eventsub_raid_direction", "Raid-Alerts"),
                ("alert_raid_direction_out", "Raid raus (ich raidet andere)"),
                ("alert_raid_direction_in", "Geraidet (andere raiden mich)"),
                ("alert_raid_direction_both", "Beide Richtungen"),
                ("alert_eventsub_note", "Verbindet direkt mit wss://eventsub.wss.twitch.tv/ws — kein Port, kein Forwarder, keine öffentliche URL nötig. Follows, Abos, Geschenk-Abos und Raids werden direkt ins Dock gepusht."),
                ("alert_eventsub_connected", "Mit EventSub verbunden ({0} Abonnements)"),
                ("alert_kind_follow", "{0} folgt jetzt dem Kanal"),
                ("alert_kind_subscribe", "{0} hat abonniert ({1})"),
                ("alert_kind_giftsub", "{0} hat {1} Abos verschenkt"),
                ("alert_kind_donation", "{0} hat {1} gespendet"),
                ("alert_kind_raid", "{0} ist mit {1} Zuschauern geraidet"),
                ("help_user_guide", "Bedienungsanleitung"),
                ("help_stream_setup", "Stream-Einrichtung"),
                ("help_first_stream", "Checkliste für den ersten Stream"),
                ("help_troubleshooting", "Fehlerbehebung"),
                ("help_intro", "Hilfe und Dokumentation"),
                ("help_open_from_repository", "Diese Markdown-Seiten im Repository oder in der mitgelieferten Dokumentation öffnen."),
                ("stream_health", "Stream-Zustand"),
                ("stream_status", "Status"),
                ("stream_m3_note", "Streaming-Steuerung und Diagnose sind verfügbar."),
                ("stream_config", "Stream-Einstellungen"),
                ("stream_vod_section", "VOD-Track (urheberrechts-sichere Aufnahme-Spur)"),
                (
                    "stream_vod_enabled",
                    "VOD-Track aktivieren (dritte Audiospur in der lokalen Aufnahme)",
                ),
                (
                    "stream_vod_recorded",
                    "VOD-Track in die Aufzeichnungsdatei aufnehmen",
                ),
                (
                    "stream_vod_hint",
                    "Der VOD-Track bleibt bewusst aus dem Live-Stream heraus: Die Aufnahme enthält eine separate, lizenz-sichere Audiospur, während der Live-Stream sauber bleibt.",
                ),
                (
                    "stream_vod_inactive",
                    "Inaktiv: Der Aufnahme-Zweig existiert nur, wenn beide Optionen aktiviert sind.",
                ),
                ("stream_information", "Stream-Informationen"),
                ("stream_open_mixer", "Audio-Mixer öffnen"),
                ("stream_output_monitoring", "Ausgabe & Monitoring"),
                ("stopped", "Gestoppt"),
                ("stream_status_connecting", "Verbindung wird hergestellt"),
                ("stream_status_good", "Gut"),
                ("stream_status_warning", "Warnung"),
                ("stream_status_poor", "Kritisch"),
                ("stream_status_offline", "Offline"),
                ("stream_rate", "Rate"),
                ("stream_queue_fill", "Warteschlangenfüllstand"),
                ("stream_queue_underflows", "Queue-Underflows"),
                ("stream_queue_overflows", "Queue-Overflows"),
                ("stream_sink_latency", "Sink-Latenz"),
                ("stream_health_help", "Queue- und Delay-Zähler gelten kumulativ für den aktiven Stream."),
                ("stream_ingest", "Ingest-Endpunkt"),
                ("stream_key", "Stream-Key"),
                ("stream_key_save", "Key sicher speichern"),
                ("stream_key_delete", "Gespeicherten Key löschen"),
                ("stream_key_saved", "Stream-Key im Betriebssystem-Schlüsselbund gespeichert."),
                ("stream_key_deleted", "Gespeicherter Stream-Key gelöscht."),
                ("stream_key_store_unavailable", "Betriebssystem-Schlüsselbund ist nicht verfügbar."),
                ("stream_setup_assistant", "Einrichtungsassistent"),
                ("stream_test_connection", "Verbindung testen"),
                ("stream_probe_running", "Ingest-Erreichbarkeit wird geprüft …"),
                ("stream_probe_reachable", "Ingest-Endpunkt ist erreichbar (Authentifizierung nicht geprüft)."),
                ("stream_probe_rejected", "Die Stream-Konfiguration ist ungültig."),
                ("stream_probe_unavailable", "Der Ingest-Endpunkt ist nicht erreichbar."),
                ("stream_setup_assistant_title", "Rivulet-Stream-Einrichtung"),
                ("stream_setup_assistant_active", "Assistent geöffnet"),
                ("stream_setup_step", "Schritt {0}"),
                ("stream_setup_choose_platform", "Streaming-Plattform ausw�hlen."),
                ("stream_setup_credentials", "Stream-Key eingeben."),
                ("stream_setup_key_never_logged", "Der Key wird maskiert und nie geloggt."),
                ("stream_setup_test_stream", "Kurzen privaten Teststream vorbereiten."),
                ("stream_setup_run_test", "Teststream vorbereiten"),
                ("stream_setup_test_prepared", "Teststream vorbereitet; mit dem Stream-Button starten."),
                ("stream_setup_test_private_only", "Nur privaten oder nicht gelisteten Stream verwenden."),
                ("stream_setup_summary", "Einrichtung pr�fen und abschlie�en."),
                ("back", "Zur�ck"),
                ("next", "Weiter"),
                ("done", "Fertig"),
                ("cancel", "Abbrechen"),
                ("stream_start", "Stream starten"),
                ("stream_stop", "Stream stoppen"),
                ("stream_configure_first", "Zuerst einen gültigen sicheren Endpunkt und Stream-Key konfigurieren."),
                // Restream (M6)
                ("restream_section", "Restream"),
                ("restream_hint", "Auf mehrere Plattformen gleichzeitig streamen."),
                ("restream_add_target", "Ziel hinzufügen"),
                ("restream_remove_target", "Entfernen"),
                ("restream_target_name", "Name"),
                ("restream_target_platform", "Plattform"),
                ("restream_target_url", "Ingest-URL"),
                ("restream_target_key", "Stream-Key"),
                ("restream_target_enabled", "Aktiviert"),
                ("restream_no_targets", "Keine zusätzlichen Ziele. Klicke auf \"Ziel hinzufügen\", um auf eine weitere Plattform zu streamen."),
                ("restream_max_targets", "Maximale Anzahl von {0} Zielen erreicht."),
                ("restream_duplicate_name", "Ein Ziel mit diesem Namen existiert bereits."),
                ("restream_target_added", "Ziel \"{0}\" hinzugefügt."),
                ("restream_target_removed", "Ziel \"{0}\" entfernt."),
                // Auto-clip (M6)
                ("autoclip_section", "Auto-Clip"),
                ("autoclip_hint", "Replay-Clips automatisch speichern, wenn die Chat-Aktivität ansteigt oder ein !clip-Befehl empfangen wird."),
                ("autoclip_enabled", "Auto-Clip aktivieren"),
                ("autoclip_spike_threshold", "Nachrichten zum Auslösen"),
                ("autoclip_spike_window", "in"),
                ("autoclip_cooldown", "Abklingzeit"),
                ("autoclip_command", "Befehl"),
                ("autoclip_triggered_spike", "Auto-Clip gespeichert (Chat-Spike)."),
                ("autoclip_triggered_command", "Auto-Clip gespeichert (!clip)."),
                ("not_available", "n. a."),
                ("scenes_add", "Szene hinzufügen"),
                ("scenes_name_placeholder", "Szenenname…"),
                ("scenes_active", "Aktiv"),
                ("scenes_no_scenes", "Noch keine Szenen. Füge eine hinzu, um mit dem Komponieren zu beginnen."),
                ("scenes_switch_back", "Zurückwechseln"),
                ("scenes_undo", "Rückgängig"),
                ("scenes_redo", "Wiederholen"),
                ("scenes_undo_hint", "Letzte Szenenänderung rückgängig machen (Strg+Z)"),
                ("scenes_redo_hint", "Letzte Szenenänderung wiederholen (Strg+Y)"),
                ("scenes_rename", "Umbenennen"),
                ("scenes_remove", "Entfernen"),
                ("scenes_renamed", "Umbenannt in \"{0}\"."),
                ("scenes_added", "Szene \"{0}\" hinzugefügt."),
                ("scenes_removed", "Szene \"{0}\" entfernt."),
                ("scenes_switched", "Gewechselt zu \"{0}\"."),
                ("scenes_active_label", "Aktive Szene: {0}"),
                ("scenes_save_snapshot", "Szenen-Snapshot speichern"),
                ("scenes_save_snapshot_hint", "Das Layout der aktiven Szene als PNG-Bild exportieren."),
                ("scenes_snapshot_no_scene", "Vor dem Export zuerst eine Szene auswählen oder erstellen."),
                ("scenes_snapshot_saved", "Szenen-Snapshot gespeichert unter {0}."),
                ("scenes_snapshot_failed", "Szenen-Snapshot konnte nicht gespeichert werden: {0}"),
                ("scenes_collection", "Sammlung"),
                ("scenes_profile", "Profil"),
                ("scenes_export", "Exportieren"),
                ("scenes_import", "Importieren"),
                ("scenes_import_obs", "OBS-Sammlung importieren..."),
                (
                    "scenes_import_obs_hint",
                    "Eine OBS-Studio-Szenensammlung aus ihrer JSON-Datei importieren",
                ),
                ("scenes_exported", "Szenensammlung exportiert nach {0}."),
                ("scenes_export_failed", "Szenensammlung konnte nicht exportiert werden: {0}"),
                ("scenes_imported", "Szenensammlung importiert aus {0}."),
                ("scenes_import_failed", "Szenensammlung konnte nicht importiert werden: {0}"),
                // Szenensammlungen, Profile und Menüleiste (#525, #526).
                ("edit_menu", "Bearbeiten"),
                ("view_menu", "Ansicht"),
                ("docks_menu", "Docks"),
                ("profile_menu", "Profil"),
                ("collection_menu", "Szenensammlung"),
                ("tools_menu", "Werkzeuge"),
                ("file_new_collection", "Neue Szenensammlung"),
                ("file_import_collection", "Sammlung importieren…"),
                ("file_export_collection", "Sammlung exportieren…"),
                ("file_import_obs_collection", "OBS-Sammlung importieren…"),
                ("file_settings", "Einstellungen"),
                ("edit_undo", "Rückgängig"),
                ("edit_redo", "Wiederholen"),
                ("edit_copy_source", "Quelle kopieren"),
                ("edit_paste_source", "Quelle einfügen"),
                ("edit_delete_source", "Ausgewählte Quelle löschen"),
                ("view_switch_workspace", "Arbeitsbereich"),
                ("view_enter_studio_mode", "Studio-Modus aktivieren"),
                ("view_leave_studio_mode", "Studio-Modus verlassen"),
                ("view_reset_layout", "Layout zurücksetzen"),
                (
                    "view_reset_layout_unavailable",
                    "Layout zurücksetzen folgt mit andockbaren Panels (#484).",
                ),
                ("dock_chat", "Chat-Dock"),
                ("dock_alerts", "Alerts-Dock"),
                ("dock_stats", "Statistik-Dock"),
                ("dock_user_docks", "Eigene Docks"),
                (
                    "dock_user_docks_unavailable",
                    "Eigene Docks folgen mit andockbaren Panels (#484).",
                ),
                ("manage_profiles", "Profile verwalten…"),
                ("new_profile", "Neues Profil"),
                ("rename_profile", "Aktives Profil umbenennen…"),
                ("duplicate_profile", "Aktives Profil duplizieren"),
                ("delete_profile", "Aktives Profil löschen…"),
                ("manage_collections", "Szenensammlungen verwalten…"),
                ("new_collection", "Neue Szenensammlung"),
                ("rename_collection", "Aktive Sammlung umbenennen…"),
                ("duplicate_collection", "Aktive Sammlung duplizieren"),
                ("delete_collection", "Aktive Sammlung löschen…"),
                ("tools_obs_websocket", "OBS-WebSocket-Server-Einstellungen"),
                ("tools_hotkeys", "Tastenkürzel"),
                ("tools_replay_buffer", "Replay-Puffer"),
                ("tools_logs", "Logs und Diagnose"),
                ("tools_check_updates", "Nach Updates suchen"),
                ("logs_opened", "Log-Ordner geöffnet: {0}"),
                ("logs_open_failed", "Log-Ordner konnte nicht geöffnet werden: {0}"),
                ("help_open_help", "Hilfe-Ansicht"),
                ("help_documentation", "Dokumentation"),
                ("help_report_issue", "Problem melden"),
                ("help_about_version", "Über Rivulet {0}"),
                ("help_repository_link", "Rivulet auf GitHub"),
                ("help_open_failed", "Link konnte nicht geöffnet werden: {0}"),
                ("workspace_manager_open", "Sammlungen & Profile verwalten…"),
                ("workspace_manager_title", "Szenensammlungen und Profile"),
                (
                    "workspace_manager_hint",
                    "Sammlungen enthalten Szenen, Quellen und Übergänge. Profile tragen den benannten App-Kontext. Stream-Schlüssel und Tokens bleiben im Credential-Store und werden nie exportiert.",
                ),
                ("workspace_active_pair", "Aktiv: {0} / {1}"),
                ("workspace_active_entry", "{0} (aktiv)"),
                ("workspace_collections_section", "Szenensammlungen"),
                ("workspace_profiles_section", "Profile"),
                ("workspace_name", "Name"),
                ("workspace_new", "Neu"),
                ("workspace_rename", "Umbenennen"),
                ("workspace_duplicate", "Duplizieren"),
                ("workspace_delete", "Löschen"),
                ("workspace_switch", "Wechseln"),
                ("workspace_export", "Exportieren"),
                ("workspace_export_profiles", "Profile exportieren"),
                ("workspace_import", "JSON importieren"),
                ("workspace_import_obs", "OBS-Sammlung importieren"),
                ("workspace_close", "Schließen"),
                ("workspace_default_collection", "Sammlung"),
                ("workspace_default_profile", "Profil"),
                ("workspace_collection_created", "Szenensammlung \"{0}\" erstellt."),
                ("workspace_collection_renamed", "Szenensammlung in \"{0}\" umbenannt."),
                (
                    "workspace_collection_duplicated",
                    "Szenensammlung als \"{0}\" dupliziert.",
                ),
                ("workspace_collection_deleted", "Szenensammlung \"{0}\" gelöscht."),
                ("workspace_collection_switched", "Zu Szenensammlung \"{0}\" gewechselt."),
                ("workspace_profile_created", "Profil \"{0}\" erstellt."),
                ("workspace_profile_renamed", "Profil in \"{0}\" umbenannt."),
                ("workspace_profile_duplicated", "Profil als \"{0}\" dupliziert."),
                ("workspace_profile_deleted", "Profil \"{0}\" gelöscht."),
                ("workspace_profile_switched", "Zu Profil \"{0}\" gewechselt."),
                ("workspace_profiles_exported", "Profile exportiert nach {0}."),
                (
                    "workspace_switch_blocked_output",
                    "Szenen oder Profile können nicht gewechselt werden, während Aufnahme oder Stream laufen.",
                ),
                (
                    "workspace_last_collection",
                    "Die letzte Szenensammlung kann nicht gelöscht werden.",
                ),
                ("workspace_last_profile", "Das letzte Profil kann nicht gelöscht werden."),
                ("workspace_name_required", "Gib zuerst einen Namen ein."),
                ("workspace_unknown_entry", "Dieser Eintrag existiert nicht mehr."),
                ("workspace_operation_failed", "Arbeitsbereich-Aktion fehlgeschlagen: {0}"),
                (
                    "workspace_repaired_warning",
                    "Der gespeicherte Arbeitsbereich musste repariert werden: {0} reparierte Einträge.",
                ),
                (
                    "confirm_dialog_delete_collection_title",
                    "Szenensammlung löschen?",
                ),
                (
                    "confirm_dialog_delete_collection_message",
                    "Szenensammlung \"{0}\" löschen? Szenen, Quellen und Übergänge werden entfernt. Die letzte Sammlung kann nicht gelöscht werden.",
                ),
                (
                    "confirm_dialog_delete_collection_confirm",
                    "Sammlung löschen",
                ),
                ("confirm_dialog_delete_profile_title", "Profil löschen?"),
                (
                    "confirm_dialog_delete_profile_message",
                    "Profil \"{0}\" löschen? Das letzte Profil kann nicht gelöscht werden.",
                ),
                (
                    "confirm_dialog_delete_profile_confirm",
                    "Profil löschen",
                ),
                ("obs_import_title", "OBS-Sammlung importieren"),
                ("obs_import_report", "Importbericht"),
                (
                    "obs_import_replace_hint",
                    "Anwenden ersetzt die aktuelle Szenensammlung und ihre Quellen.",
                ),
                ("obs_import_apply", "Anwenden"),
                ("obs_import_mode", "Anwenden als"),
                ("obs_import_mode_replace", "Ersetzen"),
                ("obs_import_mode_merge", "Zusammenführen"),
                ("obs_import_merge_hint", "Zusammenführen behält die aktuellen Szenen und Quellen und fügt die importierten hinzu. Eine Szene mit gleichem Namen bekommt eine Nummer."),
                ("obs_import_merge_adds", "Fügt {0} Szene(n), {1} neue Quelle(n) und {2} Szenenelement(e) hinzu."),
                ("obs_import_merge_renames", "Umbenannt, um eindeutig zu bleiben:"),
                ("obs_import_merged", "Zusammengeführt {0}: {1} Szene(n) hinzugefügt, {2} umbenannt."),
                ("obs_import_merged_plain", "Zusammengeführt {0}: {1} Szene(n) hinzugefügt."),
                ("obs_import_failed", "OBS-Sammlung konnte nicht importiert werden: {0}"),
                ("obs_import_applied", "OBS-Sammlung importiert aus {0}."),
                (
                    "obs_import_applied_notes",
                    "OBS-Sammlung importiert aus {0} ({1} Abweichung(en) vermerkt).",
                ),
                ("scenes_obs_recheck", "OBS-Datei prüfen"),
                (
                    "scenes_obs_recheck_hint",
                    "Die Szenensammlungsdatei, aus der importiert wurde, erneut lesen und zeigen, was sich in OBS geändert hat",
                ),
                ("obs_recheck_title", "OBS-Datei hat sich geändert"),
                ("obs_recheck_path", "Datei: {0}"),
                (
                    "obs_recheck_unchanged",
                    "In dieser Datei hat sich seit dem Import nichts geändert.",
                ),
                (
                    "obs_recheck_collection",
                    "Die Sammlung heißt jetzt {1} (vorher {0}).",
                ),
                ("obs_recheck_scenes_added", "In OBS hinzugefügte Szenen:"),
                (
                    "obs_recheck_scenes_removed",
                    "Szenen nicht mehr in der Datei:",
                ),
                ("obs_recheck_sources_added", "In OBS hinzugefügte Quellen:"),
                (
                    "obs_recheck_sources_removed",
                    "Quellen nicht mehr in der Datei:",
                ),
                (
                    "obs_recheck_notes_added",
                    "{0} Abweichung(en), die der Import nicht gemeldet hat.",
                ),
                (
                    "obs_recheck_notes_resolved",
                    "{0} gemeldete Abweichung(en) sind behoben.",
                ),
                ("obs_recheck_import", "Erneut importieren"),
                (
                    "obs_recheck_failed",
                    "OBS-Sammlung konnte nicht erneut gelesen werden: {0}",
                ),
                (
                    "obs_recheck_none",
                    "Es wurde noch keine OBS-Sammlung importiert.",
                ),
                ("scenes_hotkey", "Szenen-Hotkey"),
                ("scene_overlay", "Szenen-Overlay"),
                ("scene_overlay_enabled", "Overlay aktivieren"),
                ("scene_overlay_text", "Overlay-Text"),
                ("scene_overlay_hint", "Text-Overlays werden über der Szenenvorschau angezeigt."),
                ("scene_composition_toggle", "Aktive Szene in Aufnahme und Stream senden"),
                ("scene_composition_hint", "Komponiert die aktive Szene in 1920x1080. Bildschirm-, Spiel-, Webcam- und Browser-Ebenen liefern echte Pixel; die übrigen Typen behalten ihre Layout-Kachel, bis ihre Renderer existieren. Ausschalten, um die native Capture-Auflösung aufzunehmen."),
                ("chroma_key", "Chroma-Key"),
                ("chroma_key_enabled", "Greenscreen-Entfernung aktivieren"),
                ("chroma_key_similarity", "Ähnlichkeit"),
                ("chroma_key_smoothness", "Weichheit"),
                ("multi_view_enabled", "Szenen-Multiview anzeigen"),
                ("multiview_title", "Multiview"),
                ("multiview_preview_badge", "Vorschau"),
                ("multiview_not_ready", "Nicht bereit"),
                ("scene_health_no_sources", "Die Szene hat keine Quelle."),
                (
                    "scene_health_all_hidden",
                    "Alle Quellen der Szene sind ausgeblendet."
                ),
                (
                    "scene_health_no_device",
                    "Für {0} ist kein Aufnahmegerät gewählt."
                ),
                ("scene_warning_title", "Diese Szene ist nicht bereit"),
                ("scene_warning_body", "Trotzdem zu {0} wechseln?"),
                ("scene_warning_switch", "Trotzdem wechseln"),
                ("projector_open", "Projektorvorschau öffnen"),
                ("projector_close", "Projektorvorschau schließen"),
                ("projector_fallback", "Die Projektorvorschau ist in diesem Fenster verfügbar; ein Backend für separate Displays folgt."),
                ("scenes_assign_hotkey", "Zuweisen"),
                ("scenes_hotkey_assigned", "Szenen-Hotkey zugewiesen."),
                ("scenes_auto_switch", "Automatischer Wechsel nach Fenstertitel"),
                ("scenes_add_auto_switch", "Regel hinzufügen"),
                ("scenes_duplicate", "Duplizieren"),
                ("scenes_duplicate_name", "Kopie von {0}"),
                ("scenes_folder", "Ordner"),
                ("scenes_collapse", "Einklappen"),
                ("scenes_expand", "Ausklappen"),
                ("scenes_search_placeholder", "Szenen durchsuchen…"),
                ("scenes_search_mode_anywhere", "Überall treffen"),
                ("scenes_search_mode_starts_with", "Beginnt mit"),
                ("scenes_search_clear", "Suche löschen"),
                ("scenes_search_no_matches", "Keine Szene passt zu „{0}“."),
                ("scenes_filter_components", "Komponenten anzeigen"),
                ("scenes_filter_color", "Farbe"),
                ("scenes_filter_color_any", "Jede Farbe"),
                ("scenes_color_label", "Farblabel"),
                ("scenes_color_neutral", "Keine Farbe"),
                ("scenes_color_blue", "Blau"),
                ("scenes_color_green", "Grün"),
                ("scenes_color_purple", "Violett"),
                ("scenes_color_amber", "Bernstein"),
                ("scenes_color_red", "Rot"),
                ("scenes_color_teal", "Petrol"),
                ("scenes_color_custom", "Eigene Farbe"),
                ("scenes_move_to_folder", "In Ordner verschieben"),
                ("scenes_move_to_top", "Auf die oberste Ebene verschieben"),
                ("scenes_moved", "\"{0}\" nach \"{1}\" verschoben."),
                ("scenes_moved_to_top", "\"{0}\" auf die oberste Ebene verschoben."),
                ("scenes_component", "Komponente"),
                ("scenes_components_group", "Komponenten"),
                ("scenes_primary", "Live-Szene"),
                ("scenes_drag_hint", "Eine Szene auf einen Ordner ziehen, um sie einzufügen, oder auf die oberste Ebene, um sie herauszulösen."),
                ("scenes_row_actions", "Szenenaktionen"),
                ("scenes_selected_count", "{0} ausgewählt"),
                ("scenes_selected_hidden", "({0} durch den Filter ausgeblendet)"),
                ("scenes_selection_hint", "Strg/Cmd-Klick fügt eine Szene hinzu, Umschalt-Klick erweitert den Bereich, Strg/Cmd+A wählt die sichtbaren Zeilen, Esc hebt die Auswahl auf."),
                ("scenes_selection_actions", "Auswahlaktionen"),
                ("scenes_selection_select_all", "Sichtbare auswählen"),
                ("scenes_selection_clear", "Auswahl aufheben"),
                ("scenes_bulk_moved", "{0} Szenen nach \"{1}\" verschoben."),
                ("scenes_bulk_moved_to_top", "{0} Szenen auf die oberste Ebene verschoben."),
                ("scenes_bulk_color_set", "Farblabel auf {0} Szenen angewendet."),
                ("scenes_bulk_kind_set", "Szenentyp auf {0} Szenen angewendet."),
                ("scenes_bulk_removed", "{0} Szenen entfernt."),
                ("confirm_dialog_bulk_delete_title", "Ausgewählte Szenen löschen?"),
                ("confirm_dialog_bulk_delete_message", "{0} Szenen löschen? Deren Inhalte rutschen eine Ebene nach oben, und das Löschen ist ein einzelner Undo-Schritt."),
                ("confirm_dialog_bulk_delete_confirm", "Szenen löschen"),
                ("folder_transition", "Standardtransition"),
                ("folder_transition_inherits", "Erbt"),
                ("folder_transition_clear", "Sammlungsstandard erben"),
                ("folder_transition_set", "Übergang für \"{0}\": {1}"),
                ("folder_transition_cleared", "\"{0}\" erbt wieder den Sammlungsstandard."),
                ("scenes_live_badge", "Live"),
                ("scene_hierarchy_cycle", "\"{0}\" kann nicht in den eigenen Unterordner verschoben werden."),
                ("scene_hierarchy_self", "Eine Szene kann nicht in sich selbst verschoben werden."),
                ("scene_hierarchy_unknown", "Die Zielszene existiert nicht mehr."),
                ("transition", "Übergang"),
                ("transition_duration", "Dauer"),
                ("transition_in_progress", "Übergang läuft…"),
                ("studio_mode", "Studio-Modus"),
                ("studio_mode_enabled", "Studio-Modus aktiviert."),
                ("studio_mode_disabled", "Studio-Modus deaktiviert."),
                ("studio_program_label", "Programm: {0}"),
                ("studio_preview_label", "Vorschau: {0}"),
                ("studio_take", "Übernehmen"),
                ("studio_take_hint", "Die ausgewählte Vorschau mit dem konfigurierten Übergang live schalten."),
                ("studio_preview_selected", "Vorschau ausgewählt: \"{0}\"."),
                ("studio_taken", "Vorschau live geschaltet: \"{0}\"."),
                ("composition", "Quellenkomposition"),
                ("composition_no_scene", "Bitte zuerst eine Szene auswählen oder erstellen."),
                ("composition_add_source", "Quelle hinzufügen"),
                ("composition_add", "Hinzufügen"),
                ("composition_device_picker", "Gerät"),
                ("composition_device_default", "Standard (automatisch)"),
                ("composition_device_none", "Keine Geräte gefunden."),
                ("camera_none", "Keine Kamera gefunden."),
                ("game_detection_running_marker", "läuft gerade"),
                ("game_detection_group_steam", "Steam"),
                ("game_detection_group_epic", "Epic Games Store"),
                ("game_detection_group_gog", "GOG"),
                ("game_detection_group_origin", "Origin"),
                ("game_detection_group_eaapp", "EA app"),
                ("game_detection_group_battlenet", "Battle.net"),
                ("game_detection_group_other_windows", "Sonstige Fenster"),
                ("composition_device_attached", "Quelle mit Gerät \"{0}\" hinzugefügt."),
                ("composition_empty", "Diese Szene enthält noch keine Quellen."),
                ("composition_layers", "Ebenen"),
                ("composition_layers_hint", "Die oberste Zeile ist die vordere Ebene."),
                ("composition_properties", "Quelleneigenschaften"),
                ("composition_visible", "Sichtbar"),
                ("composition_locked", "Gesperrt"),
                ("composition_position", "Position"),
                ("composition_size", "Größe"),
                ("composition_opacity", "Deckkraft"),
                ("composition_crop", "Beschnitt"),
                ("composition_lower", "Nach hinten"),
                ("composition_raise", "Nach vorne"),
                ("composition_duplicate_source", "Quelle duplizieren"),
                ("composition_copy", "Element kopieren"),
                ("composition_filters_window", "Filter"),
                ("composition_menu_filters", "Filter…"),
                ("composition_menu_properties", "Eigenschaften"),
                ("composition_menu_transform", "Transformieren"),
                ("composition_menu_reset_transform", "Position und Größe zurücksetzen"),
                ("composition_menu_reset_crop", "Zuschnitt zurücksetzen"),
                ("composition_menu_order", "Reihenfolge"),
                ("composition_menu_front", "Ganz nach vorn"),
                ("composition_menu_back", "Ganz nach hinten"),
                ("composition_drag_hint", "Ziehe eine Ebene auf eine andere. Die obere Hälfte setzt sie nach vorn, die untere nach hinten."),
                ("composition_order_changed", "Ebenen-Reihenfolge geändert."),
                ("gaming_setup_open", "Gaming-Szene einrichten"),
                ("gaming_setup_title", "Gaming-Setup-Assistent"),
                ("gaming_setup_intro", "Drei kurze Einrichtungsschritte bauen eine fertige Gaming-Szene. Du kannst jeden Schritt überspringen und alles vor dem Erstellen prüfen."),
                ("gaming_setup_step_capture", "Spiel oder Bildschirm"),
                ("gaming_setup_step_webcam", "Webcam"),
                ("gaming_setup_step_audio", "Audio"),
                ("gaming_setup_step_review", "Übersicht"),
                ("gaming_setup_step_counter", "Schritt {0} von {1}"),
                ("gaming_setup_game_capture", "Spielaufnahme"),
                ("gaming_setup_screen_capture", "Bildschirmaufnahme"),
                ("gaming_setup_capture_hint", "Wähle, was die Szene aufnehmen soll. Laufende Spiele und installierte Spiele nach Launcher kommen aus der lokalen Erkennung."),
                ("gaming_setup_no_capture_devices", "Kein Spielfenster und kein Bildschirm gefunden. Du kannst trotzdem einen Aufnahmetyp wählen oder diesen Schritt überspringen."),
                ("gaming_setup_webcam_hint", "Die Webcam startet als kleines Bild unten rechts. Du kannst sie später verschieben und skalieren."),
                ("gaming_setup_webcam_no_camera", "Keine Kamera gefunden. Überspringe diesen Schritt und füge später eine Kamera hinzu."),
                ("gaming_setup_camera_preview", "Kameravorschau"),
                ("gaming_setup_camera_preview_waiting", "Warte auf das Kamerabild…"),
                ("gaming_setup_camera_preview_select", "Wähle eine Kamera, um die Vorschau zu sehen."),
                ("gaming_setup_audio_hint", "Wähle Mikrofon und/oder Desktop-Audio. Hier wird nichts aufgenommen und keine Erfassung gestartet."),
                ("gaming_setup_microphone", "Mikrofon"),
                ("gaming_setup_desktop_audio", "Desktop-Audio"),
                ("gaming_setup_no_audio_devices", "Kein Audiogerät gefunden. Überspringe diesen Schritt und richte Audio später ein."),
                ("gaming_setup_no_selection", "Nichts ausgewählt"),
                ("gaming_setup_skip", "Überspringen"),
                ("gaming_setup_back", "Zurück"),
                ("gaming_setup_next", "Weiter"),
                ("gaming_setup_finish", "Szene erstellen"),
                ("gaming_setup_cancel", "Abbrechen"),
                ("gaming_setup_summary_scene", "Zu erstellende Szene: {0}"),
                ("gaming_setup_summary_capture", "Spiel oder Bildschirm: {0}"),
                ("gaming_setup_summary_webcam", "Webcam: {0}"),
                ("gaming_setup_summary_microphone", "Mikrofon: {0}"),
                ("gaming_setup_summary_desktop_audio", "Desktop-Audio: {0}"),
                ("gaming_setup_summary_skipped", "Übersprungen"),
                ("gaming_setup_summary_none", "Nicht ausgewählt"),
                ("gaming_setup_name_in_use", "„Gaming“ existiert bereits. Die neue Szene heißt „{0}“."),
                ("gaming_setup_created", "Szene „{0}“ erstellt."),
                ("gaming_setup_failed", "Szene konnte nicht erstellt werden: {0}"),
                ("gaming_setup_safe_note", "Der Assistent startet weder Aufnahme noch Stream noch eine Netzwerkanfrage."),
                ("gaming_setup_device_missing", "Das gewählte Gerät ist nicht mehr verfügbar und wird nicht verwendet."),
                ("gaming_setup_level", "Audio-Pegel"),
                ("gaming_setup_missing_game", "Kein Spiel erkannt"),
                ("gaming_setup_device_auto", "Standard (automatisch)"),
                ("obs_welcome_title", "Willkommen bei Rivulet"),
                ("obs_welcome_intro", "Du kannst deine OBS-Szenensammlung übernehmen. Rivulet liest die Datei, die OBS speichert, und behält Szenen-Reihenfolge, Quellen und Positionen bei."),
                ("obs_welcome_found", "Gefundene OBS-Sammlungen auf diesem Computer:"),
                ("obs_welcome_none", "Keine OBS-Sammlung gefunden. Rivulet hat hier gesucht:"),
                ("obs_welcome_differences", "Was sich ändert"),
                ("obs_welcome_diff_folder", "OBS-Gruppen werden Ordner. Ein Ordner kann Szenen enthalten, so wie eine OBS-Gruppe Quellen enthält."),
                ("obs_welcome_diff_canvas", "Rivulet arbeitet auf einer 1920x1080-Fläche. Andere OBS-Flächen werden darauf skaliert."),
                ("obs_welcome_diff_transition", "Übergänge gehören zu Ordnern, nicht zur ganzen Sammlung."),
                ("obs_welcome_diff_filters", "OBS-Filter werden nicht übernommen. Quellentypen, die Rivulet nicht kennt, werden übersprungen und aufgelistet."),
                ("obs_welcome_import", "Sammlung importieren"),
                ("obs_welcome_skip", "Später"),
                ("obs_welcome_close", "Schließen"),
                ("obs_welcome_imported", "{0} Szene(n) und {1} Quelle(n) importiert. Diese Unterschiede bleiben:"),
                ("obs_welcome_no_differences", "Jede Quelle und jedes Element wurde ohne Unterschied übernommen."),
                ("obs_welcome_import_failed", "Der Import ist fehlgeschlagen: {0}"),
                ("close_guard_title", "Rivulet schließen?"),
                ("close_guard_body_streaming", "Ein Stream läuft. Wenn du jetzt schließt, endet der Stream."),
                ("close_guard_body_recording", "Eine Aufnahme läuft. Wenn du jetzt schließt, endet die Aufnahme und ist eventuell unvollständig."),
                ("close_guard_body_both", "Ein Stream und eine Aufnahme laufen. Wenn du jetzt schließt, enden beide."),
                ("close_guard_close", "Trotzdem schließen"),
                ("close_guard_cancel", "Weiterlaufen lassen"),
                ("obs_check_title", "Nach dem Import prüfen"),
                ("obs_check_hint_add_source", "Füge die Quelle neu hinzu oder wähle ein Gerät."),
                ("obs_check_hint_replace_placeholder", "Ersetze den Platzhalter durch die passende Rivulet-Quelle."),
                ("obs_check_hint_recreate_effect", "Richte den Effekt neu ein."),
                ("obs_check_hint_check_layout", "Prüfe Position und Größe der Ebenen."),
                ("obs_check_hint_check_order", "Prüfe die Szenen-Reihenfolge."),
                ("obs_check_hint_pick_scene", "Wähle die Szene, die starten soll."),
                ("obs_check_hint_check_groups", "Prüfe Reihenfolge und Verschachtelung der Gruppen."),
                ("obs_check_hint_set_transition", "Setze den Übergang für diese Sammlung oder diesen Ordner."),
                ("autosave_title", "Letzte Sitzung wiederherstellen?"),
                ("autosave_body", "Rivulet wurde nicht sauber beendet. Das letzte Autosave hat {0} Szenen und {1} Quellen."),
                ("autosave_restore", "Wiederherstellen"),
                ("autosave_discard", "Verwerfen"),
                ("autosave_restored", "Sitzung aus dem Autosave wiederhergestellt."),
                ("stats_title", "Statistik"),
                ("stats_toggle", "Statistik"),
                ("stats_close", "Ausblenden"),
                ("stats_idle", "Weder Aufnahme noch Stream läuft."),
                ("stats_row_fps", "Bildrate (FPS)"),
                ("stats_row_encode_load", "Encoder-Last"),
                ("stats_row_frames", "Bilder"),
                ("stats_row_size", "Dateigröße"),
                ("stats_row_uptime", "Laufzeit"),
                ("stats_row_bitrate", "Datenrate"),
                ("stats_row_dropped", "Verworfene Frames"),
                ("stats_row_queue", "Puffer-Füllung"),
                ("composition_paste", "Element einfügen"),
                ("composition_copy_ok", "Szenenelement kopiert"),
                ("composition_paste_ok", "Szenenelement eingefügt"),
                ("composition_paste_empty", "Zwischenablage ist leer — zuerst ein Szenenelement kopieren"),
                ("composition_delete_source", "Quelle löschen"),
                ("composition_delete_hint", "Die ausgewählte Quelle löschen (gesperrte Quellen bleiben erhalten)."),
                ("composition_source_locked", "Quelle ist gesperrt."),
                ("composition_source_deleted", "Quelle \"{0}\" gelöscht."),
                // Confirmation dialogs for destructive actions
                ("confirm_dialog_cancel", "Abbrechen"),
                ("confirm_dialog_delete", "Löschen"),
                ("confirm_dialog_delete_source_title", "Quelle löschen?"),
                (
                    "confirm_dialog_delete_source_message",
                    "\"{0}\" und alle zugehörigen Szenen-Bindungen löschen? Dies kann nicht rückgängig gemacht werden.",
                ),
                (
                    "confirm_dialog_delete_source_confirm",
                    "Quelle löschen",
                ),
                ("confirm_dialog_remove_audio_title", "Audioquelle entfernen?"),
                (
                    "confirm_dialog_remove_audio_message",
                    "\"{0}\" aus dem Audio-Mixer entfernen? Dies kann nicht rückgängig gemacht werden.",
                ),
                (
                    "confirm_dialog_remove_audio_confirm",
                    "Audioquelle entfernen",
                ),
                ("confirm_dialog_remove_chat_title", "Chat-Konto entfernen?"),
                (
                    "confirm_dialog_remove_chat_message",
                    "Chat-Konto \"{0}\" entfernen? Das gespeicherte Token wird aus dem OS-Anmeldedatenspeicher gelöscht.",
                ),
                (
                    "confirm_dialog_remove_chat_confirm",
                    "Konto entfernen",
                ),
                ("composition_hidden", "ausgeblendet"),
                ("composition_locked_state", "gesperrt"),
                ("section_planned", "Dieser Bereich ist für Meilenstein {0} geplant."),
                ("mixer_unavailable", "Der Audio-Mixer ist derzeit nur unter Linux verfügbar."),
                // Theme
                ("theme", "Farbschema"),
                ("settings_group_recording", "Aufnahme"),
                ("settings_group_streaming", "Streaming"),
                ("settings_group_signals", "Signale"),
                ("settings_group_advanced", "Erweitert"),
                ("settings_search_hint", "Einstellungen filtern …"),
                ("settings_search_clear", "Filter leeren"),
                ("settings_search_matches", "Treffer: {0}"),
                ("settings_search_no_results", "Keine Einstellung passt zu „{0}“."),
                ("theme_system", "System"),
                ("theme_dark", "Dunkel"),
                ("theme_light", "Hell"),
                // Bewegung (ui-005, WCAG 2.3.3 Animation from Interactions)
                ("motion", "Animationen"),
                ("motion_system", "System"),
                ("motion_full", "Voll"),
                ("motion_reduced", "Reduziert"),
                ("motion_hint", "\"Reduziert\" deaktiviert nicht notwendige Animationen (Vorschau-Blenden, Szenen-Übergangs-Blenden) gemäß WCAG 2.3.3; \"System\" folgt der Systemeinstellung für reduzierte Bewegung."),
                // Plugins (Phase-3-Installations-/Freigabe-Ablauf)
                ("plugins_section", "Plugins"),
                ("plugins_scan", "Neu einlesen"),
                ("plugins_none", "Keine Plugins im Plugin-Ordner gefunden."),
                ("plugins_install_root_hint", "Plugins liegen im Ordner 'plugins' im Rivulet-Datenverzeichnis; jeder Unterordner enthält eine rivulet-plugin.toml und eine plugin.wasm-Binärdatei."),
                ("plugins_broken", "Ungültige Plugin-Pakete (nach Ordner):"),
                ("plugins_type", "Typ"),
                ("plugins_version", "Version"),
                ("plugins_api", "Host-API"),
                ("plugins_publisher", "Herausgeber"),
                ("plugins_sandbox", "Sandbox"),
                ("plugins_sandbox_wasm", "WASM-Sandbox (kann die App nicht zum Absturz bringen)"),
                ("plugins_status_pending", "Nicht geprüft"),
                ("plugins_status_enabled", "Aktiviert"),
                ("plugins_status_disabled", "Deaktiviert"),
                ("plugins_review", "Prüfen…"),
                ("plugins_enable", "Aktivieren"),
                ("plugins_disable", "Deaktivieren"),
                ("plugins_forget", "Entscheidung verwerfen"),
                ("plugins_enable_blocked_hint", "Vor dem Aktivieren müssen alle angeforderten Berechtigungen geprüft sein (genehmigt oder abgelehnt)."),
                ("plugins_dialog_title", "Plugin-Berechtigungen prüfen"),
                ("plugins_dialog_requests", "Dieses Plugin fordert an:"),
                ("plugins_dialog_approve", "Genehmigen"),
                ("plugins_dialog_deny", "Ablehnen"),
                ("plugins_dialog_sensitive", "für WASM-Plugins immer abgelehnt"),
                ("plugins_dialog_approve_selected", "Auswahl genehmigen"),
                ("plugins_dialog_approve_all", "Alle genehmigen (außer immer-abgelehnte)"),
                ("plugins_dialog_deny_all", "Alle ablehnen"),
                ("plugins_dialog_done", "Fertig"),
                ("plugins_dialog_denied_note", "Ein Plugin wird nie gestartet, solange eine angeforderte Berechtigung abgelehnt oder ungeprüft ist."),
                ("plugins_load_error", "Plugin konnte nicht geladen werden"),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_locale_is_english() {
        assert_eq!(Locale::default(), Locale::En);
    }

    #[test]
    fn translates_english() {
        assert_eq!(Locale::En.tr("start_recording"), "Start recording");
    }

    #[test]
    fn translates_german() {
        assert_eq!(Locale::De.tr("start_recording"), "Aufnahme starten");
    }

    #[test]
    fn unknown_key_falls_back_to_key() {
        assert_eq!(Locale::En.tr("does_not_exist"), "does_not_exist");
        assert_eq!(Locale::De.tr("does_not_exist"), "does_not_exist");
    }

    #[test]
    fn parses_bcp47_codes() {
        assert_eq!(Locale::from_code("en"), Locale::En);
        assert_eq!(Locale::from_code("en-US"), Locale::En);
        assert_eq!(Locale::from_code("de"), Locale::De);
        assert_eq!(Locale::from_code("de-DE"), Locale::De);
        assert_eq!(Locale::from_code("fr"), Locale::En);
        assert_eq!(Locale::from_code(""), Locale::En);
    }

    #[test]
    fn lists_all_locales() {
        assert_eq!(Locale::all(), &[Locale::En, Locale::De]);
    }

    #[test]
    fn exposes_codes_and_native_names() {
        assert_eq!(Locale::En.code(), "en");
        assert_eq!(Locale::De.code(), "de");
        assert_eq!(Locale::En.name(), "English");
        assert_eq!(Locale::De.name(), "Deutsch");
    }

    #[test]
    fn formatted_translations_contain_placeholders() {
        let en = Locale::En.tr_fmt("recording_in_progress", &[7.to_string()]);
        assert_eq!(en, "Recording in progress (7s)");
        let de = Locale::De.tr_fmt("recording_in_progress", &[7.to_string()]);
        assert_eq!(de, "Aufnahme läuft (7s)");
        let missing = Locale::En.tr_fmt("does_not_exist", &["x".to_string()]);
        assert_eq!(missing, "does_not_exist");
    }

    #[test]
    fn camera_none_is_translated_in_both_locales() {
        // Issue #318: the camera picker must distinguish "empty" from
        // "not supported" in both languages, not show a silent empty combo.
        assert_eq!(Locale::En.tr("camera_none"), "No camera found.");
        assert_eq!(Locale::De.tr("camera_none"), "Keine Kamera gefunden.");
    }

    #[test]
    fn recording_preview_keys_translate_in_both_locales() {
        assert_eq!(
            Locale::En.tr("recording_preview_title"),
            "Recording preview"
        );
        assert_eq!(Locale::De.tr("recording_preview_title"), "Aufnahmevorschau");
        assert_eq!(
            Locale::En.tr("recording_preview_select_source"),
            "Select a source to preview it."
        );
        assert_eq!(
            Locale::De.tr("recording_preview_select_source"),
            "Wähle eine Quelle für die Vorschau aus."
        );
    }

    #[test]
    fn formatted_metrics_translate_in_both_locales() {
        let args = ["29.8".to_string(), "41%".to_string(), "12.4 MB".to_string()];
        let en = Locale::En.tr_fmt("recording_metrics", &args);
        assert_eq!(en, "FPS 29.8 · Encoder load 41% · File 12.4 MB");
        let de = Locale::De.tr_fmt("recording_metrics", &args);
        assert_eq!(de, "FPS 29.8 · Encoder-Last 41% · Datei 12.4 MB");
    }

    #[test]
    fn all_locales_share_the_same_keys() {
        let en_keys: Vec<&str> = Locale::En.strings().iter().map(|(k, _)| *k).collect();
        let de_keys: Vec<&str> = Locale::De.strings().iter().map(|(k, _)| *k).collect();
        assert_eq!(
            en_keys, de_keys,
            "every locale must define exactly the same keys in the same order"
        );
    }

    #[test]
    fn scene_snapshot_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("scenes_save_snapshot"), "Save scene snapshot");
        assert_eq!(
            Locale::De.tr("scenes_save_snapshot"),
            "Szenen-Snapshot speichern"
        );
        assert_eq!(
            Locale::En.tr_fmt("scenes_snapshot_saved", &["scene.png".to_string()]),
            "Scene snapshot saved to scene.png."
        );
        assert_eq!(
            Locale::De.tr_fmt("scenes_snapshot_saved", &["scene.png".to_string()]),
            "Szenen-Snapshot gespeichert unter scene.png."
        );
    }

    #[test]
    fn navigation_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("nav_record"), "Record");
        assert_eq!(Locale::De.tr("nav_record"), "Aufnehmen");
        assert_eq!(Locale::En.tr("nav_mixer"), "Mixer");
        assert_eq!(Locale::De.tr("nav_mixer"), "Mixer");
        assert_eq!(Locale::En.tr("nav_scenes"), "Scenes");
        assert_eq!(Locale::De.tr("nav_scenes"), "Szenen");
        assert_eq!(Locale::En.tr("nav_stream"), "Stream");
        assert_eq!(Locale::De.tr("nav_stream"), "Stream");
        assert_eq!(Locale::En.tr("nav_assistant"), "Assistant");
        assert_eq!(Locale::De.tr("nav_assistant"), "Assistant");
        assert_eq!(Locale::En.tr("nav_settings"), "Settings");
        assert_eq!(Locale::De.tr("nav_settings"), "Einstellungen");
    }

    #[test]
    fn source_composition_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("composition"), "Source composition");
        assert_eq!(Locale::De.tr("composition"), "Quellenkomposition");
        assert_eq!(Locale::En.tr("composition_visible"), "Visible");
        assert_eq!(Locale::De.tr("composition_visible"), "Sichtbar");
        assert_eq!(Locale::En.tr("composition_crop"), "Crop");
        assert_eq!(Locale::De.tr("composition_crop"), "Beschnitt");
    }

    #[test]
    fn theme_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("theme"), "Theme");
        assert_eq!(Locale::De.tr("theme"), "Farbschema");
        assert_eq!(Locale::En.tr("theme_system"), "System");
        assert_eq!(Locale::De.tr("theme_system"), "System");
        assert_eq!(Locale::En.tr("theme_dark"), "Dark");
        assert_eq!(Locale::De.tr("theme_dark"), "Dunkel");
        assert_eq!(Locale::En.tr("theme_light"), "Light");
        assert_eq!(Locale::De.tr("theme_light"), "Hell");
    }

    #[test]
    fn capture_backend_keys_translate_in_both_locales() {
        assert_eq!(
            Locale::En.tr("backend_desktop_duplication"),
            "Capture backend: DXGI Desktop Duplication (zero-copy GPU)"
        );
        assert_eq!(
            Locale::De.tr("backend_desktop_duplication"),
            "Capture-Backend: DXGI Desktop Duplication (Zero-Copy-GPU)"
        );
        assert_eq!(
            Locale::En.tr("backend_wgc"),
            "Capture backend: Windows Graphics Capture (fallback)"
        );
        assert_eq!(
            Locale::De.tr("backend_wgc"),
            "Capture-Backend: Windows Graphics Capture (Fallback)"
        );
        assert_eq!(
            Locale::En.tr_fmt("backend_wgc_fallback", &["access denied".to_string()]),
            "Capture backend: Windows Graphics Capture (fallback — access denied)"
        );
        assert_eq!(
            Locale::De.tr_fmt("backend_wgc_fallback", &["Zugriff verweigert".to_string()]),
            "Capture-Backend: Windows Graphics Capture (Fallback — Zugriff verweigert)"
        );
        assert_eq!(
            Locale::En.tr("backend_vulkan_layer"),
            "Capture backend: Vulkan layer (zero-copy fullscreen)"
        );
        assert_eq!(
            Locale::De.tr("backend_vulkan_layer"),
            "Capture-Backend: Vulkan-Layer (Zero-Copy-Fullscreen)"
        );
        assert_eq!(
            Locale::En.tr("backend_opengl_hook"),
            "Capture backend: OpenGL hook (wglSwapBuffers)"
        );
        assert_eq!(
            Locale::De.tr("backend_opengl_hook"),
            "Capture-Backend: OpenGL-Hook (wglSwapBuffers)"
        );
        assert_eq!(
            Locale::En.tr_fmt("backend_opengl_hook_fallback", &["injected".to_string()]),
            "Capture backend: OpenGL hook (wglSwapBuffers — injected)"
        );
        assert_eq!(
            Locale::De.tr_fmt("backend_opengl_hook_fallback", &["injiziert".to_string()]),
            "Capture-Backend: OpenGL-Hook (wglSwapBuffers — injiziert)"
        );
        assert_eq!(
            Locale::En.tr("backend_pipewire_portal"),
            "Capture backend: PipeWayland portal (fullscreen)"
        );
        assert_eq!(
            Locale::De.tr("backend_pipewire_portal"),
            "Capture-Backend: PipeWire-Portal (Fullscreen)"
        );
        assert_eq!(
            Locale::En.tr_fmt("backend_pipewire_portal_fallback", &["denied".to_string()]),
            "Capture backend: PipeWire portal (denied)"
        );
        assert_eq!(
            Locale::De.tr_fmt(
                "backend_pipewire_portal_fallback",
                &["verweigert".to_string()]
            ),
            "Capture-Backend: PipeWire-Portal (verweigert)"
        );
        assert_eq!(Locale::En.tr("backend_none"), "Capture backend: not active");
        assert_eq!(
            Locale::De.tr("backend_none"),
            "Capture-Backend: nicht aktiv"
        );
        // Source kinds (S1)
        assert_eq!(Locale::En.tr("source_image"), "Image");
        assert_eq!(Locale::De.tr("source_image"), "Bild");
        assert_eq!(Locale::En.tr("source_text"), "Text");
        assert_eq!(Locale::De.tr("source_text"), "Text");
        assert_eq!(Locale::En.tr("source_webcam"), "Webcam");
        assert_eq!(Locale::De.tr("source_webcam"), "Webcam");
        assert_eq!(Locale::En.tr("source_browser"), "Browser");
        assert_eq!(Locale::De.tr("source_browser"), "Browser");
        assert_eq!(Locale::En.tr("browser_source"), "Browser source");
        assert_eq!(Locale::De.tr("browser_source"), "Browserquelle");
        assert_eq!(Locale::En.tr("source_media"), "Media");
        assert_eq!(Locale::De.tr("source_media"), "Medien");
        assert_eq!(Locale::En.tr("source_color"), "Color");
        assert_eq!(Locale::De.tr("source_color"), "Farbe");
        assert_eq!(Locale::En.tr("source_game_capture"), "Game Capture");
        assert_eq!(Locale::De.tr("source_game_capture"), "Game-Capture");
        // Game capture live preview keys
        assert_eq!(Locale::En.tr("game_preview_title"), "Window preview (live)");
        assert_eq!(
            Locale::De.tr("game_preview_title"),
            "Fenster-Vorschau (live)"
        );
        assert_eq!(
            Locale::En.tr("game_preview_unavailable"),
            "Window preview unavailable (window closed or minimized)."
        );
        assert_eq!(
            Locale::De.tr("game_preview_unavailable"),
            "Fenster-Vorschau nicht verfügbar (Fenster geschlossen oder minimiert)."
        );
        assert_eq!(Locale::En.tr("source_screen_capture"), "Screen Capture");
        assert_eq!(Locale::De.tr("source_screen_capture"), "Bildschirm-Capture");
        assert_eq!(Locale::En.tr("source_audio"), "Audio");
        assert_eq!(Locale::De.tr("source_audio"), "Audio");
        // S2 image source keys
        assert_eq!(Locale::En.tr("source_image_single"), "Single image");
        assert_eq!(Locale::De.tr("source_image_single"), "Einzelbild");
        assert_eq!(
            Locale::En.tr("source_image_folder"),
            "Image folder (slideshow)"
        );
        assert_eq!(
            Locale::De.tr("source_image_folder"),
            "Bilderordner (Slideshow)"
        );
        assert_eq!(Locale::En.tr("source_image_interval"), "Slideshow interval");
        assert_eq!(
            Locale::De.tr("source_image_interval"),
            "Slideshow-Intervall"
        );
        assert_eq!(Locale::En.tr("source_image_no_images"), "No images found");
        assert_eq!(
            Locale::De.tr("source_image_no_images"),
            "Keine Bilder gefunden"
        );
        // S3 text source keys
        assert_eq!(Locale::En.tr("source_text_font_size"), "Font size");
        assert_eq!(Locale::De.tr("source_text_font_size"), "Schriftgröße");
        assert_eq!(Locale::En.tr("source_text_font_name"), "Font");
        assert_eq!(Locale::De.tr("source_text_font_name"), "Schriftart");
        assert_eq!(Locale::En.tr("source_text_color"), "Text color");
        assert_eq!(Locale::De.tr("source_text_color"), "Textfarbe");
        assert_eq!(Locale::En.tr("source_text_background"), "Background");
        assert_eq!(Locale::De.tr("source_text_background"), "Hintergrund");
        assert_eq!(Locale::En.tr("source_text_outline"), "Outline");
        assert_eq!(Locale::De.tr("source_text_outline"), "Umriss");
        assert_eq!(Locale::En.tr("source_text_alignment"), "Alignment");
        assert_eq!(Locale::De.tr("source_text_alignment"), "Ausrichtung");
        assert_eq!(Locale::En.tr("source_text_scroll"), "Scroll");
        assert_eq!(Locale::De.tr("source_text_scroll"), "Scrollen");
        assert_eq!(Locale::En.tr("source_text_scroll_speed"), "Scroll speed");
        assert_eq!(
            Locale::De.tr("source_text_scroll_speed"),
            "Scrollgeschwindigkeit"
        );
        // S4 webcam source keys
        assert_eq!(Locale::En.tr("source_webcam_device"), "Device");
        assert_eq!(Locale::De.tr("source_webcam_device"), "Gerät");
        assert_eq!(Locale::En.tr("source_webcam_resolution"), "Resolution");
        assert_eq!(Locale::De.tr("source_webcam_resolution"), "Auflösung");
        assert_eq!(Locale::En.tr("source_webcam_fps"), "Frame rate");
        assert_eq!(Locale::De.tr("source_webcam_fps"), "Bildrate");
        assert_eq!(Locale::En.tr("source_webcam_format"), "Pixel format");
        assert_eq!(Locale::De.tr("source_webcam_format"), "Pixelformat");
        assert_eq!(Locale::En.tr("source_webcam_mirror"), "Mirror");
        assert_eq!(Locale::De.tr("source_webcam_mirror"), "Spiegeln");
        assert_eq!(Locale::En.tr("source_webcam_active"), "Camera active");
        assert_eq!(Locale::De.tr("source_webcam_active"), "Kamera aktiv");
        assert_eq!(Locale::En.tr("source_webcam_inactive"), "Camera inactive");
        assert_eq!(Locale::De.tr("source_webcam_inactive"), "Kamera inaktiv");
        // S7 color source keys
        assert_eq!(Locale::En.tr("source_color_name"), "Color source");
        assert_eq!(Locale::De.tr("source_color_name"), "Farbquelle");
        assert_eq!(Locale::En.tr("source_color_fill"), "Fill scene");
        assert_eq!(Locale::De.tr("source_color_fill"), "Szene füllen");
        assert_eq!(Locale::En.tr("source_color_custom_size"), "Custom size");
        assert_eq!(Locale::De.tr("source_color_custom_size"), "Benutzergröße");
        // S6 media source keys
        assert_eq!(Locale::En.tr("source_media_file"), "File");
        assert_eq!(Locale::De.tr("source_media_file"), "Datei");
        assert_eq!(Locale::En.tr("source_media_playback"), "Playback");
        assert_eq!(Locale::De.tr("source_media_playback"), "Wiedergabe");
        assert_eq!(Locale::En.tr("source_media_speed"), "Speed");
        assert_eq!(Locale::De.tr("source_media_speed"), "Geschwindigkeit");
        assert_eq!(Locale::En.tr("source_media_volume"), "Volume");
        assert_eq!(Locale::De.tr("source_media_volume"), "Lautstärke");
        assert_eq!(Locale::En.tr("source_media_loop"), "Loop");
        assert_eq!(Locale::De.tr("source_media_loop"), "Schleife");
        assert_eq!(Locale::En.tr("source_media_once"), "Once");
        assert_eq!(Locale::De.tr("source_media_once"), "Einmal");
        assert_eq!(Locale::En.tr("source_media_freeze"), "Freeze on last frame");
        assert_eq!(
            Locale::De.tr("source_media_freeze"),
            "Auf letztem Frame frieren"
        );
        assert_eq!(
            Locale::En.tr("source_media_restart"),
            "Restart on scene entry"
        );
        assert_eq!(
            Locale::De.tr("source_media_restart"),
            "Bei Szenenstart neu starten"
        );
        assert_eq!(Locale::En.tr("source_media_muted"), "Muted");
        assert_eq!(Locale::De.tr("source_media_muted"), "Stumm");
        // S8 audio source keys
        assert_eq!(Locale::En.tr("source_audio_application"), "Application");
        assert_eq!(Locale::De.tr("source_audio_application"), "Anwendung");
        assert_eq!(Locale::En.tr("source_audio_input"), "Input Device");
        assert_eq!(Locale::De.tr("source_audio_input"), "Eingabegerät");
        assert_eq!(Locale::En.tr("source_audio_output"), "Output Device");
        assert_eq!(Locale::De.tr("source_audio_output"), "Ausgabegerät");
        assert_eq!(Locale::En.tr("source_audio_mixed"), "Mixed");
        assert_eq!(Locale::De.tr("source_audio_mixed"), "Gemischt");
        assert_eq!(Locale::En.tr("source_audio_active"), "Audio active");
        assert_eq!(Locale::De.tr("source_audio_active"), "Audio aktiv");
        assert_eq!(Locale::En.tr("source_audio_inactive"), "Audio inactive");
        assert_eq!(Locale::De.tr("source_audio_inactive"), "Audio inaktiv");
    }

    #[test]
    fn replay_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("replay_buffer"), "Replay buffer");
        assert_eq!(Locale::De.tr("replay_buffer"), "Replay-Puffer");
        assert_eq!(Locale::En.tr("replay_off"), "Off");
        assert_eq!(Locale::De.tr("replay_off"), "Aus");
        assert_eq!(
            Locale::En.tr_fmt("replay_seconds", &["30".to_string()]),
            "30 seconds"
        );
        assert_eq!(
            Locale::De.tr_fmt("replay_seconds", &["30".to_string()]),
            "30 Sekunden"
        );
        assert_eq!(Locale::En.tr("save_replay"), "Save Replay");
        assert_eq!(Locale::De.tr("save_replay"), "Replay speichern");
        assert_eq!(Locale::En.tr("hotkey_save_replay"), "Save replay");
        assert_eq!(Locale::De.tr("hotkey_save_replay"), "Replay speichern");
        let en = Locale::En.tr_fmt("replay_saved", &["/tmp/clip.mp4".to_string()]);
        assert_eq!(en, "Replay saved: /tmp/clip.mp4");
        let de = Locale::De.tr_fmt("replay_saved", &["/tmp/clip.mp4".to_string()]);
        assert_eq!(de, "Replay gespeichert: /tmp/clip.mp4");
        let en_fail = Locale::En.tr_fmt("replay_save_failed", &["boom".to_string()]);
        assert_eq!(en_fail, "Could not save replay: boom");
        let de_fail = Locale::De.tr_fmt("replay_save_failed", &["boom".to_string()]);
        assert_eq!(de_fail, "Replay konnte nicht gespeichert werden: boom");
    }

    #[test]
    fn scenes_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("scenes_add"), "Add scene");
        assert_eq!(Locale::De.tr("scenes_add"), "Szene hinzufügen");
        assert_eq!(Locale::En.tr("scenes_active"), "Active");
        assert_eq!(Locale::De.tr("scenes_active"), "Aktiv");
        assert_eq!(Locale::En.tr("scenes_switch_back"), "Switch back");
        assert_eq!(Locale::De.tr("scenes_switch_back"), "Zurückwechseln");
        assert_eq!(Locale::En.tr("studio_mode"), "Studio Mode");
        assert_eq!(Locale::De.tr("studio_mode"), "Studio-Modus");
        assert_eq!(
            Locale::En.tr_fmt("studio_taken", &["Live".to_string()]),
            "Preview taken live: \"Live\"."
        );
        assert_eq!(
            Locale::De.tr_fmt("studio_taken", &["Live".to_string()]),
            "Vorschau live geschaltet: \"Live\"."
        );
        let en = Locale::En.tr_fmt("scenes_switched", &["Game".to_string()]);
        assert_eq!(en, "Switched to \"Game\".");
        let de = Locale::De.tr_fmt("scenes_switched", &["Game".to_string()]);
        assert_eq!(de, "Gewechselt zu \"Game\".");
        let en_removed = Locale::En.tr_fmt("scenes_removed", &["Old".to_string()]);
        assert_eq!(en_removed, "Scene \"Old\" removed.");
        let de_removed = Locale::De.tr_fmt("scenes_removed", &["Old".to_string()]);
        assert_eq!(de_removed, "Szene \"Old\" entfernt.");
    }

    #[test]
    fn obs_import_keys_translate_in_both_locales() {
        // The OBS import surface (#367): the collection-menu button, the
        // report modal and the status line after applying.
        assert_eq!(
            Locale::En.tr("scenes_import_obs"),
            "Import OBS collection..."
        );
        assert_eq!(
            Locale::De.tr("scenes_import_obs"),
            "OBS-Sammlung importieren..."
        );
        assert_eq!(Locale::En.tr("obs_import_title"), "Import OBS collection");
        assert_eq!(
            Locale::De.tr("obs_import_title"),
            "OBS-Sammlung importieren"
        );
        assert_eq!(Locale::En.tr("obs_import_report"), "Import report");
        assert_eq!(Locale::De.tr("obs_import_report"), "Importbericht");
        assert_eq!(Locale::En.tr("obs_import_apply"), "Apply");
        assert_eq!(Locale::De.tr("obs_import_apply"), "Anwenden");
        assert_eq!(
            Locale::En.tr("obs_import_replace_hint"),
            "Applying replaces the current scene collection and its sources."
        );
        assert_eq!(
            Locale::De.tr("obs_import_replace_hint"),
            "Anwenden ersetzt die aktuelle Szenensammlung und ihre Quellen."
        );
        assert_eq!(
            Locale::En.tr("obs_import_failed"),
            "Could not import OBS collection: {0}"
        );
        assert_eq!(
            Locale::De.tr("obs_import_failed"),
            "OBS-Sammlung konnte nicht importiert werden: {0}"
        );
        let en = Locale::En.tr_fmt("obs_import_applied", &["Game.json".to_string()]);
        assert_eq!(en, "OBS collection imported from Game.json.");
        let de = Locale::De.tr_fmt("obs_import_applied", &["Game.json".to_string()]);
        assert_eq!(de, "OBS-Sammlung importiert aus Game.json.");
        let en = Locale::En.tr_fmt(
            "obs_import_applied_notes",
            &["Game.json".to_string(), "3".to_string()],
        );
        assert_eq!(
            en,
            "OBS collection imported from Game.json (3 difference(s) noted)."
        );
        let de = Locale::De.tr_fmt(
            "obs_import_applied_notes",
            &["Game.json".to_string(), "3".to_string()],
        );
        assert_eq!(
            de,
            "OBS-Sammlung importiert aus Game.json (3 Abweichung(en) vermerkt)."
        );
    }

    #[test]
    fn planned_section_and_mixer_unavailable_translate() {
        let en = Locale::En.tr_fmt("section_planned", &["M9".to_string()]);
        assert_eq!(en, "This section is planned for milestone M9.");
        let de = Locale::De.tr_fmt("section_planned", &["M2".to_string()]);
        assert_eq!(de, "Dieser Bereich ist für Meilenstein M2 geplant.");
        assert_eq!(
            Locale::En.tr("mixer_unavailable"),
            "The audio mixer is currently only available on Linux."
        );
        assert_eq!(
            Locale::De.tr("mixer_unavailable"),
            "Der Audio-Mixer ist derzeit nur unter Linux verfügbar."
        );
    }

    #[test]
    fn master_mix_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("master_volume"), "Master volume");
        assert_eq!(Locale::En.tr("master_output"), "Master output");
        assert_eq!(
            Locale::En.tr_fmt("output_vu", &["-6.0".to_string()]),
            "Output VU: -6.0 dB"
        );
        assert_eq!(Locale::De.tr("master_volume"), "Master-Lautstärke");
        assert_eq!(Locale::De.tr("master_output"), "Master-Ausgabe");
        assert_eq!(
            Locale::De.tr_fmt("output_vu", &["-6.0".to_string()]),
            "Ausgangs-VU: -6.0 dB"
        );
    }

    #[test]
    fn rate_control_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("rate_control"), "Rate control");
        assert_eq!(Locale::En.tr("rate_mode"), "Mode");
        assert_eq!(
            Locale::En.tr("rate_quality"),
            "Quality (0-51, lower is better)"
        );
        assert_eq!(Locale::En.tr("rate_max_bitrate"), "Max bitrate (kbit/s)");
        assert_eq!(
            Locale::En.tr("rate_custom_options"),
            "Extra encoder options"
        );
        assert_eq!(Locale::De.tr("rate_control"), "Rate-Control");
        assert_eq!(Locale::De.tr("rate_mode"), "Modus");
        assert_eq!(
            Locale::De.tr("rate_quality"),
            "Qualität (0-51, niedriger ist besser)"
        );
        assert_eq!(Locale::De.tr("rate_max_bitrate"), "Max. Bitrate (kbit/s)");
        assert_eq!(
            Locale::De.tr("rate_custom_options"),
            "Zusätzliche Encoder-Optionen"
        );
    }

    #[test]
    fn filter_keys_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("video_effects"), "Video effects");
        assert_eq!(Locale::En.tr("vf_brightness"), "Brightness");
        assert_eq!(Locale::En.tr("vf_contrast"), "Contrast");
        assert_eq!(Locale::En.tr("vf_saturation"), "Saturation");
        assert_eq!(Locale::En.tr("vf_hue"), "Hue");
        assert_eq!(Locale::En.tr("vf_blur"), "Blur");
        assert_eq!(Locale::En.tr("vf_sharpen"), "Sharpen");
        assert_eq!(Locale::De.tr("video_effects"), "Video-Effekte");
        assert_eq!(Locale::De.tr("vf_brightness"), "Helligkeit");
        assert_eq!(Locale::De.tr("vf_saturation"), "Sättigung");
        assert_eq!(Locale::De.tr("filter_gain"), "Verstärkung (dB)");
        assert_eq!(Locale::De.tr("filter_eq"), "10-Band-EQ");
        assert_eq!(Locale::En.tr("filter_gain"), "Gain (dB)");
    }

    #[test]
    fn all_keys_present_in_all_locales() {
        // Every key in EN must also exist in DE and vice-versa.
        // Missing keys would cause the UI to show the raw key instead of a
        // translated string, so this is a parity gate.
        let en_keys: Vec<&str> = Locale::En.strings().iter().map(|(k, _)| *k).collect();
        let de_keys: Vec<&str> = Locale::De.strings().iter().map(|(k, _)| *k).collect();

        for key in &en_keys {
            assert!(
                de_keys.contains(key),
                "Key '{}' is in EN but missing in DE",
                key
            );
        }
        for key in &de_keys {
            assert!(
                en_keys.contains(key),
                "Key '{}' is in DE but missing in EN",
                key
            );
        }
        assert_eq!(en_keys.len(), de_keys.len());
    }

    #[test]
    fn eq_labels_translate_in_both_locales() {
        assert_eq!(Locale::En.tr("eq_system"), "System");
        assert_eq!(Locale::En.tr("eq_microphone"), "Mic");
        assert_eq!(Locale::De.tr("eq_system"), "System");
        assert_eq!(Locale::De.tr("eq_microphone"), "Mikro");
    }
}
