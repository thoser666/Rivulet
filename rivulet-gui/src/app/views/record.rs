//! Record view — drawing code split out of `src/app.rs`.
//!
//! Pure move: every method body is unchanged, the state still lives on
//! `RivuletApp` and the view is entered through `draw_record_view`.

use super::super::*;

impl RivuletApp {
    /// Refresh the list of available camera devices.
    ///
    /// Platform-independent: `camera::list_cameras()` and the backing fields
    /// carry no `cfg`, and the startup path calls this unconditionally — the
    /// method must therefore live in the unconditional impl, not in the
    /// `cfg(target_os = "windows")` one (that placement broke the Linux build
    /// with E0599 while compiling clean on Windows).
    pub(crate) fn refresh_camera_devices(&mut self) {
        self.camera_devices = rivulet_core::camera::list_cameras();
        self.selected_camera_idx = None;
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    /// Refresh the list of game-like windows for game capture mode.
    ///
    /// On Linux the list comes from `rivulet-core` (xdotool + xcap). The
    /// core list is empty on Windows, so xcap's own window enumeration is
    /// used there with the same heuristic (visible title, larger than
    /// 640x480). This also makes the live game-window preview targetable
    /// on both platforms.
    pub(crate) fn refresh_game_windows(&mut self) {
        self.game_windows = crate::app::enumerate_game_windows();
        self.game_windows_last_refresh = Some(std::time::Instant::now());
        self.selected_game_window_idx = None;
        self.game_preview = None;
        self.game_preview_error = None;
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    /// Live-refresh the game-window list while the picker is open, re-using the
    /// current selection (by window id) whenever the window still exists and
    /// re-targeting the preview to it. Unlike [`Self::refresh_game_windows`] it does
    /// not clear the selection, so an auto-refresh never silently deselects the
    /// window the user is about to record.
    pub(crate) fn refresh_game_windows_live(&mut self) {
        let keep_id = self
            .selected_game_window_idx
            .and_then(|idx| self.game_windows.get(idx))
            .map(|w| w.id);
        self.game_windows = crate::app::enumerate_game_windows();
        self.game_windows_last_refresh = Some(std::time::Instant::now());
        self.selected_game_window_idx =
            keep_id.and_then(|id| self.game_windows.iter().position(|w| w.id == id));
        self.game_preview = None;
        self.game_preview_error = None;
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    /// Grab a single frame from the given window (via xcap) for the live
    /// game-window preview.
    pub(crate) fn grab_game_window_preview(&mut self, ctx: &egui::Context, window_id: u64) {
        match game_window_preview_image(window_id) {
            Some(image) => {
                self.game_preview = Some(GamePreview::new(ctx, image, window_id));
                self.game_preview_error = None;
            }
            None => {
                // Keep any previous preview (a transient grab failure should
                // not blank the thumbnail); only surface the error once.
                if self.game_preview.is_none() {
                    self.game_preview_error = Some(self.tr("game_preview_unavailable").to_string());
                }
            }
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    /// Keep the game-window preview fresh while the game-capture picker is
    /// open: grab a new frame when the selection changed or when at least
    /// [`GAME_PREVIEW_REFRESH_INTERVAL`] elapsed since the last grab. Also
    /// re-enumerates the window list live (bounded by
    /// [`GAME_WINDOWS_REFRESH_INTERVAL`]) so new/closed windows appear without
    /// the user manually refreshing.
    pub(crate) fn update_game_preview(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        // Live window-list refresh: only when at least the refresh interval has
        // elapsed since the last enumeration, and only while a game window is
        // actually selected (the picker is in use).
        let list_stale = self
            .game_windows_last_refresh
            .map(|last| now.duration_since(last) >= GAME_WINDOWS_REFRESH_INTERVAL)
            .unwrap_or(true);
        if self.selected_game_window_idx.is_some() && list_stale {
            self.refresh_game_windows_live();
        }

        let Some(idx) = self.selected_game_window_idx else {
            self.game_preview = None;
            self.game_preview_error = None;
            return;
        };
        let Some(game_window) = self.game_windows.get(idx) else {
            return;
        };

        let should_refresh = should_refresh_game_preview(
            self.game_preview.as_ref().map(|p| p.window_id),
            game_window.id,
            self.game_preview.as_ref().map(|p| p.last_refresh),
            now,
        );
        if should_refresh {
            self.grab_game_window_preview(ctx, game_window.id);
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn refresh_capture_sources(&mut self) {
        self.monitors = Monitor::enumerate().unwrap_or_default();

        self.windows = Window::enumerate()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| {
                // FIX: filter by title (is_capturable removed)
                !w.title().unwrap_or_default().is_empty()
            })
            .collect();

        self.selected_monitor_idx = None;
        self.selected_window_idx = None;
    }

    #[cfg(target_os = "windows")]
    /// Refresh the installed-game table (launcher-based identification,
    /// issue #239). Windows-only in this slice; the local read degrades to
    /// an empty list when no launcher is installed.
    #[cfg(target_os = "windows")]
    pub(crate) fn refresh_installed_games(&mut self) {
        self.installed_games = rivulet_core::game_detection::list_installed_games();
        self.running_games = rivulet_core::game_detection::detect_running_game();
    }

    #[cfg(target_os = "windows")]
    /// Open the region editor for the currently selected monitor, capturing
    /// a preview via xcap (the capture itself uses windows-capture).
    pub(crate) fn open_region_editor(&mut self, ctx: &egui::Context) {
        let Some(idx) = self.selected_monitor_idx else {
            return;
        };
        let Some(monitor) = self.monitors.get(idx) else {
            return;
        };
        let name = monitor.name().unwrap_or_default();
        self.region_editor_dims =
            Some((monitor.width().unwrap_or(0), monitor.height().unwrap_or(0)));
        self.region_preview_error = None;
        let xcap_monitors = xcap::Monitor::all().unwrap_or_default();
        match monitor_preview_image(&xcap_monitors, &name) {
            Some(image) => self.region_preview = Some(RegionPreview::new(ctx, image)),
            None => {
                self.region_preview_error = Some(self.tr_fmt(
                    "region_preview_failed",
                    &[self.tr("region_preview_unavailable").to_string()],
                ));
            }
        }
        self.region_editor_open = true;
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn refresh_linux_sources(&mut self) {
        self.monitors = xcap::Monitor::all().unwrap_or_default();
        if self
            .selected_monitor_idx
            .map_or(true, |idx| idx >= self.monitors.len())
        {
            self.selected_monitor_idx = None;
        }

        // Ignore windows with an empty title (portal backgrounds etc.).
        self.windows = xcap::Window::all()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !w.title().unwrap_or_default().trim().is_empty())
            .collect();
        if self
            .selected_window_idx
            .map_or(true, |idx| idx >= self.windows.len())
        {
            self.selected_window_idx = None;
        }
    }

    #[cfg(target_os = "linux")]
    /// Open the region editor for the currently selected monitor, capturing
    /// a live preview of it for the drag selection.
    pub(crate) fn open_region_editor(&mut self, ctx: &egui::Context) {
        let Some(idx) = self.selected_monitor_idx else {
            return;
        };
        let Some(monitor) = self.monitors.get(idx) else {
            return;
        };
        let name = monitor.name().unwrap_or_default();
        self.region_editor_dims =
            Some((monitor.width().unwrap_or(0), monitor.height().unwrap_or(0)));
        self.region_preview_error = None;
        match monitor_preview_image(&self.monitors, &name) {
            Some(image) => self.region_preview = Some(RegionPreview::new(ctx, image)),
            None => {
                self.region_preview_error = Some(self.tr_fmt(
                    "region_preview_failed",
                    &[self.tr("region_preview_unavailable").to_string()],
                ));
            }
        }
        self.region_editor_open = true;
    }

    #[cfg(target_os = "macos")]
    /// Refresh the xcap monitor/window lists used for macOS recording. Without
    /// the Screen Recording permission both lists stay empty and the Record
    /// view shows the permission hint instead.
    pub(crate) fn refresh_macos_sources(&mut self) {
        self.monitors = xcap::Monitor::all().unwrap_or_default();
        if self
            .selected_monitor_idx
            .map_or(true, |idx| idx >= self.monitors.len())
        {
            self.selected_monitor_idx = None;
        }
        self.windows = xcap::Window::all()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !w.title().unwrap_or_default().trim().is_empty())
            .collect();
        if self
            .selected_window_idx
            .map_or(true, |idx| idx >= self.windows.len())
        {
            self.selected_window_idx = None;
        }
    }

    #[cfg(target_os = "macos")]
    /// Start the macOS audio capture (cpal): the microphone via the default
    /// input device and system audio via an installed loopback driver
    /// (BlackHole/Soundflower/VB-Cable). Frames are delivered on separate
    /// system/mic channels exactly like the Linux backend. Without a loopback
    /// driver system audio is skipped with a warning instead of failing the
    /// recording.
    pub(crate) fn start_macos_audio(&mut self) {
        self.stop_macos_audio();
        let config = AudioConfig {
            capture_system: true,
            capture_mic: true,
            system_volume: 0.8,
            mic_volume: 1.0,
            master_volume: 1.0,
            separate_tracks: true,
            ..Default::default()
        };
        let mut audio = match AudioCapture::new(config) {
            Ok(audio) => audio,
            Err(e) => {
                self.audio_warning = Some(format!("{}", e));
                return;
            }
        };
        let (sys_tx, sys_rx) = std_mpsc::channel::<AudioFrame>();
        let (mic_tx, mic_rx) = std_mpsc::channel::<AudioFrame>();
        match audio.start_separated(
            Box::new(move |frame: AudioFrame| {
                let _ = sys_tx.send(frame);
            }),
            Box::new(move |frame: AudioFrame| {
                let _ = mic_tx.send(frame);
            }),
        ) {
            Ok(()) => {
                // The backend note reports the resolved system source: either
                // the found loopback device or the "install BlackHole…" hint.
                // Empty when system capture is not requested.
                let note = audio.system_source_note().to_string();
                self.audio_warning = (!note.is_empty()).then_some(note);
                self.audio = Some(audio);
                self.audio_system_rx = Some(sys_rx);
                self.audio_mic_rx = Some(mic_rx);
                self.audio_preview = true;
            }
            Err(e) => {
                self.audio_warning = Some(format!("{}", e));
            }
        }
    }

    #[cfg(target_os = "macos")]
    /// Stop the macOS audio capture and drop the frame channels.
    pub(crate) fn stop_macos_audio(&mut self) {
        if let Some(mut audio) = self.audio.take() {
            let _ = audio.stop();
        }
        self.audio_system_rx = None;
        self.audio_mic_rx = None;
        self.audio_preview = false;
        self.audio_warning = None;
    }

    #[cfg(target_os = "macos")]
    /// Start a macOS recording of the selected monitor or window. Video is
    /// captured via xcap; audio (system via loopback driver, microphone via
    /// cpal) is started alongside and pushed into the same engine recording
    /// pipeline as on Linux/Windows.
    pub(crate) fn start_macos_recording(&mut self) {
        if self.recording_start_refused() {
            return;
        }
        if self.is_recording {
            return;
        }
        enum Source {
            Monitor(xcap::Monitor),
            Window(xcap::Window),
        }
        let source = if let Some(idx) = self.selected_window_idx {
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
        self.engine.set_audio_enabled(true);
        self.engine.set_separate_audio_tracks(true);
        self.engine.start_local_recording(path);
        self.start_macos_audio();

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
        // A new session starts with clean feedback.
        self.stop_finalizing = None;
        self.record_status = None;
        tracing::info!(source = %source_desc, "macOS recording started");
    }

    #[cfg(target_os = "macos")]
    /// Stop a macOS recording: signal the capture thread and tear the engine
    /// pipeline down on a background thread so the UI never freezes.
    pub(crate) fn stop_macos_recording(&mut self) {
        if !self.is_recording {
            return;
        }
        if let Some(signal) = &self.stop_signal {
            signal.store(true, Ordering::SeqCst);
        }
        self.begin_background_stop();
        self.stop_macos_audio();
        self.raw_rx = None;
        self.stop_signal = None;
        self.is_recording = false;
        self.complete_recording_session_telemetry();
    }

    #[cfg(target_os = "macos")]
    /// Draw the macOS Record view: source selection (monitor or window),
    /// video-only + Screen Recording permission hints, and start/stop with the
    /// finalizing status.
    pub(crate) fn draw_macos_record_view(
        &mut self,
        ui: &mut egui::Ui,
        colors: &theme::StatusColors,
    ) {
        ui.add_space(10.0);
        ui.label(egui::RichText::new(self.tr("screen_recording")).strong());
        if self.monitors.is_empty() && self.windows.is_empty() {
            ui.small(self.tr("mac_permission_hint"));
        }
        ui.small(self.tr("mac_audio_hint"));
        if let Some(warning) = &self.audio_warning {
            ui.colored_label(colors.warning, warning);
        }

        let monitors: Vec<(usize, String)> = self
            .monitors
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                (
                    idx,
                    format!(
                        "{} ({}x{})",
                        m.name().unwrap_or_default(),
                        m.width().unwrap_or(0),
                        m.height().unwrap_or(0)
                    ),
                )
            })
            .collect();
        let monitor_selection = self.selected_monitor_idx;
        ui.horizontal(|ui| {
            ui.label(self.tr("mac_source_monitor"));
            egui::ComboBox::from_id_salt("macos_monitor_select")
                .selected_text(
                    monitor_selection
                        .and_then(|idx| monitors.iter().find(|(i, _)| *i == idx))
                        .map(|(_, label)| label.clone())
                        .unwrap_or_else(|| self.tr("mac_none").to_string()),
                )
                .show_ui(ui, |ui| {
                    for (idx, label) in &monitors {
                        if ui
                            .selectable_label(monitor_selection == Some(*idx), label.clone())
                            .clicked()
                        {
                            self.selected_monitor_idx = Some(*idx);
                            self.selected_window_idx = None;
                        }
                    }
                });
        });

        let windows: Vec<(usize, String)> =
            windows_on_selected_monitor(&self.windows, &self.monitors, self.selected_monitor_idx)
                .into_iter()
                .map(|(idx, w)| (idx, w.title().unwrap_or_default()))
                .collect();
        let window_selection = self.selected_window_idx;
        ui.horizontal(|ui| {
            ui.label(self.tr("mac_source_window"));
            egui::ComboBox::from_id_salt("macos_window_select")
                .selected_text(
                    window_selection
                        .and_then(|idx| windows.iter().find(|(i, _)| *i == idx))
                        .map(|(_, title)| title.clone())
                        .unwrap_or_else(|| self.tr("mac_none").to_string()),
                )
                .show_ui(ui, |ui| {
                    for (idx, title) in &windows {
                        if ui
                            .selectable_label(window_selection == Some(*idx), title.clone())
                            .clicked()
                        {
                            self.selected_window_idx = Some(*idx);
                        }
                    }
                });
        });

        let preset_selection = self.selected_preset;
        ui.horizontal(|ui| {
            ui.label(self.tr("recording_preset"));
            egui::ComboBox::from_id_salt("macos_preset_select")
                .selected_text(preset_selection.label)
                .show_ui(ui, |ui| {
                    for preset in rivulet_core::RecordingPreset::all() {
                        if ui
                            .selectable_label(preset_selection == *preset, preset.label)
                            .clicked()
                        {
                            self.selected_preset = *preset;
                        }
                    }
                });
        });
        let overlay_label = self.tr("overlay_toggle").to_string();
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_overlay, overlay_label);
        });

        let source_selected =
            self.selected_monitor_idx.is_some() || self.selected_window_idx.is_some();
        let stop_label = format!("⏹ {}", self.tr("stop_recording"));
        let start_label = format!("⏺ {}", self.tr("start_recording"));
        if self.is_recording {
            let elapsed = self.record_started.elapsed().as_secs();
            let in_progress = self.tr_fmt("recording_in_progress", &[elapsed.to_string()]);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(in_progress).color(colors.active));
                if ui.button(&stop_label).clicked() {
                    self.stop_macos_recording();
                    self.is_paused = false;
                }
            });
        } else if ui
            .add_enabled(source_selected, egui::Button::new(&start_label))
            .clicked()
        {
            self.start_macos_recording();
        }
        if let Some(err) = &self.last_error {
            ui.colored_label(colors.error, err);
        }
        if let Some(status) = &self.record_status {
            ui.colored_label(colors.info, status);
        }
    }

    /// Stop camera or game-capture recording (platform-agnostic).
    pub(crate) fn stop_aux_recording(&mut self) {
        if let Some(signal) = &self.stop_signal {
            signal.store(true, Ordering::SeqCst);
        }
        #[cfg(target_os = "windows")]
        {
            // Read the counter before the feed is dropped: the note under the
            // status outlives the session it describes.
            self.last_dropped = Some(self.feed_dropped());
            // Stop the capture worker before the teardown pushes EOS: it holds
            // its own pipeline handle and must not push into a finalizing
            // session.
            self.game_feed = None;
        }
        // Teardown runs on a background thread so the UI never freezes for the
        // EOS wait / auto-remux / cloud upload (see stop_recording_background).
        self.begin_background_stop();
        self.camera_rx = None;
        self.camera_handle = None;
        self.game_capture_rx = None;
        self.game_capture_handle = None;
        self.stop_signal = None;
        self.is_aux_recording = false;
        #[cfg(target_os = "windows")]
        {
            self.capture_backend = None;
        }
        self.complete_recording_session_telemetry();
    }

    /// Resolve the label for the recording view's Source (monitor) dropdown.
    ///
    /// Returns the monitor name when a monitor is selected, otherwise `None`
    /// (the caller falls back to "Select Monitor"). The selected window is
    /// deliberately **not** considered: the Window dropdown shows the window,
    /// and a window pick must never leak its title into the Source dropdown.
    #[cfg(target_os = "windows")]
    pub(crate) fn monitor_label(&self) -> Option<String> {
        resolve_monitor_label(
            self.selected_monitor_idx,
            self.selected_monitor_idx
                .and_then(|idx| self.monitors.get(idx))
                .and_then(|m| m.name().ok())
                .as_deref(),
        )
    }

    pub(crate) fn draw_recording_preview(&mut self, ui: &mut egui::Ui) {
        self.draw_recording_preview_sized(ui, 480.0, None);
    }

    /// Draw a source thumbnail above the recording controls.
    pub(crate) fn draw_recording_preview_panel(&mut self, ui: &mut egui::Ui) {
        self.draw_recording_preview(ui);
        // Inline per-source mixer strip (issue #154 Phase 2): recording
        // start/stop never requires a view switch. The routing matrix stays
        // in the Mixer view; here the sources show volume/mute + badges.
        self.draw_inline_audio_mixer(ui);
    }

    /// Frames the capture slot dropped this session.
    ///
    /// Live while a feed runs, zero without a feed. The value the stop keeps in
    /// `last_dropped` is what the note under the status shows afterwards.
    fn feed_dropped(&self) -> u64 {
        #[cfg(target_os = "windows")]
        {
            self.game_feed
                .as_ref()
                .map_or(0, |feed| feed.dropped_frames())
        }
        #[cfg(not(target_os = "windows"))]
        {
            0
        }
    }

    /// Draw the session notes under the record status: a warning when the take
    /// runs without sound, and the frames the capture slot dropped.
    pub(crate) fn draw_record_notes(&self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        if let Some(warning) = &self.audio_warning {
            ui.colored_label(colors.warning, warning);
        }
        let dropped = self.last_dropped.unwrap_or_else(|| self.feed_dropped());
        if dropped > 0 {
            ui.colored_label(colors.warning, dropped_note(self.locale, dropped));
        }
    }

    /// Live performance metrics line for the recording UI
    /// (FPS, encoder load, output file size).
    pub(crate) fn metrics_line(&mut self) -> String {
        let m = self.engine.recording_stats();
        let fps = format!("{:.1}", m.fps);
        let load = format!("{:.0}%", m.encode_load_percent);
        let size = format_bytes(m.file_size_bytes);
        self.tr_fmt("recording_metrics", &[fps, load, size])
    }

    /// Draws the record view. Moved verbatim out of `update()`
    /// so the view owns its body; the state stays on `RivuletApp`.
    pub(crate) fn draw_record_view(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        self.draw_recording_preview_panel(ui);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Hotkeys: {} [{}] · {} [{}] · {} [{}] · {} [{}]",
                    self.tr("hotkey_record"),
                    self.hotkeys.label_for("record"),
                    self.tr("hotkey_pause"),
                    self.hotkeys.label_for("pause"),
                    self.tr("hotkey_mute"),
                    self.hotkeys.label_for("mute"),
                    self.tr("hotkey_save_replay"),
                    self.hotkeys.label_for("save_replay"),
                ))
                .small()
                .color(colors.hint),
            );
        });
        ui.add_space(4.0);

        #[cfg(target_os = "windows")]
        {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(self.tr("windows_screen_recording")).strong());
            if self.is_windows_recording || self.is_aux_recording {
                ui.horizontal(|ui| {
                    let stop_label = format!("⏹ {}", self.tr("stop_recording"));
                    let stop_response = theme::accent_button(ui, stop_label);
                    if stop_response.clicked() {
                        if self.is_aux_recording {
                            self.stop_aux_recording();
                        } else {
                            self.stop_windows_recording();
                        }
                        self.is_paused = false;
                        self.is_muted = false;
                    }
                    let pause_label = if self.is_paused {
                        format!("▶ {}", self.tr("resume_recording"))
                    } else {
                        format!("⏸ {}", self.tr("pause_recording"))
                    };
                    let pause_response = theme::accent_button(ui, pause_label);
                    if pause_response.clicked() {
                        self.is_paused = !self.is_paused;
                    }
                    let mute_label = if self.is_muted {
                        format!("🔊 {}", self.tr("unmute_recording"))
                    } else {
                        format!("🔇 {}", self.tr("mute_recording"))
                    };
                    let mute_response = theme::accent_button(ui, mute_label);
                    if mute_response.clicked() {
                        self.is_muted = !self.is_muted;
                    }
                });
                if self.is_paused {
                    ui.label(
                        egui::RichText::new(self.tr("paused"))
                            .color(colors.warning)
                            .strong(),
                    );
                }
                if self.is_muted {
                    ui.label(
                        egui::RichText::new(self.tr("muted"))
                            .color(colors.info)
                            .strong(),
                    );
                }
                ui.label(self.metrics_line());
                // Capture backend indicator (G2): show which backend is
                // active and whether the recording fell back from DXGI
                // Desktop Duplication to Windows Graphics Capture.
                if let Some(status) = &self.capture_backend {
                    let (key, reason) = status.ui_key();
                    let label = match reason {
                        Some(r) if !r.is_empty() => self.tr_fmt(key, &[r.to_string()]),
                        _ => self.tr(key).to_string(),
                    };
                    let color = match status.active {
                        BackendKind::DesktopDuplication => colors.success,
                        BackendKind::VulkanLayer => colors.success,
                        BackendKind::OpenGLHook => colors.success,
                        BackendKind::PipeWirePortal => colors.success,
                        BackendKind::WindowsGraphicsCapture => colors.warning,
                        BackendKind::None => colors.hint,
                    };
                    ui.label(egui::RichText::new(label).color(color).strong());
                }
            } else {
                ui.horizontal(|ui| {
                    ui.label(self.tr("source"));
                    egui::ComboBox::from_id_salt("monitor_select")
                        .selected_text(
                            self.monitor_label()
                                .unwrap_or_else(|| self.tr("select_monitor").to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, monitor) in self.monitors.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        self.selected_monitor_idx == Some(i),
                                        monitor.name().unwrap_or_else(|_| {
                                            self.tr("unknown_monitor").to_string()
                                        }),
                                    )
                                    .clicked()
                                {
                                    if self.selected_monitor_idx != Some(i) {
                                        self.region = CaptureRegion::full(
                                            monitor.width().unwrap_or(0),
                                            monitor.height().unwrap_or(0),
                                        );
                                    }
                                    self.selected_monitor_idx = Some(i);
                                    self.selected_window_idx = None;
                                }
                            }
                        });
                    let window_entries = windows_on_selected_monitor(
                        &self.windows,
                        &self.monitors,
                        self.selected_monitor_idx,
                    );
                    egui::ComboBox::from_id_salt("window_select")
                        .selected_text(
                            self.selected_window_idx
                                .and_then(|idx| self.windows.get(idx))
                                .map(|w| w.title().unwrap_or_default())
                                .unwrap_or_else(|| self.tr("select_window").to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, window) in &window_entries {
                                if ui
                                    .selectable_label(
                                        self.selected_window_idx == Some(*i),
                                        window.title().unwrap_or_default(),
                                    )
                                    .clicked()
                                {
                                    self.selected_window_idx = Some(*i);
                                    // Region capture only applies to
                                    // monitor capture; window capture is
                                    // always full-window.
                                    self.region_enabled = false;
                                }
                            }
                        });
                    if ui
                        .button("🔄")
                        .on_hover_text(self.tr("refresh_sources"))
                        .clicked()
                    {
                        self.refresh_capture_sources();
                        self.refresh_camera_devices();
                        self.refresh_game_windows();
                        #[cfg(target_os = "windows")]
                        self.refresh_installed_games();
                    }
                });
                // Camera source selection
                ui.horizontal(|ui| {
                    ui.label(self.tr("camera_source"));
                    egui::ComboBox::from_id_salt("camera_select")
                        .selected_text(
                            self.selected_camera_idx
                                .and_then(|idx| self.camera_devices.get(idx))
                                .map(|c| c.name.clone())
                                .unwrap_or_else(|| self.tr("select_camera").to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, device) in self.camera_devices.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        self.selected_camera_idx == Some(i),
                                        &device.name,
                                    )
                                    .clicked()
                                {
                                    self.selected_camera_idx = Some(i);
                                    self.selected_monitor_idx = None;
                                    self.selected_window_idx = None;
                                    self.selected_game_window_idx = None;
                                }
                            }
                        });
                });
                // Game capture toggle + window selection + live preview
                self.update_game_preview(ui.ctx());
                ui.horizontal(|ui| {
                    let gc_label = self.tr("game_capture");
                    ui.checkbox(&mut self.use_game_capture, gc_label);
                    if self.use_game_capture {
                        egui::ComboBox::from_id_salt("game_window_select")
                            .selected_text(
                                self.selected_game_window_idx
                                    .and_then(|idx| self.game_windows.get(idx))
                                    .map(|w| w.title.clone())
                                    .unwrap_or_else(|| self.tr("select_game_window").to_string()),
                            )
                            .show_ui(ui, |ui| {
                                for (i, window) in self.game_windows.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            self.selected_game_window_idx == Some(i),
                                            &window.title,
                                        )
                                        .clicked()
                                    {
                                        self.selected_game_window_idx = Some(i);
                                        self.selected_monitor_idx = None;
                                        self.selected_window_idx = None;
                                        self.selected_camera_idx = None;
                                    }
                                }
                            });
                        ui.separator();
                        // Manual refresh of the window list (also refreshed
                        // live while the picker is open).
                        if ui
                            .button("🔄")
                            .on_hover_text(self.tr("refresh_game_windows"))
                            .clicked()
                        {
                            self.refresh_game_windows();
                        }
                    }
                });
                // Live thumbnail of the selected game window, so the
                // user can verify the correct window is targeted before
                // recording starts (refreshes every ~500ms).
                if self.use_game_capture {
                    if let Some(preview) = &self.game_preview {
                        let scale = (ui.available_width().min(360.0) / preview.width.max(1) as f32)
                            .min(0.5);
                        let size =
                            egui::vec2(preview.width as f32 * scale, preview.height as f32 * scale);
                        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        let alpha = theme::preview_fade_alpha(
                            ui.ctx(),
                            egui::Id::new("game_preview_fade"),
                            true,
                        );
                        let tint = egui::Color32::from_white_alpha((alpha * 255.0) as u8);
                        let uv =
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        ui.painter().image(preview.texture.id(), rect, uv, tint);
                        ui.label(
                            egui::RichText::new(self.tr("game_preview_title"))
                                .small()
                                .color(colors.hint),
                        );
                    } else if let Some(err) = &self.game_preview_error {
                        ui.colored_label(colors.warning, err);
                    } else if self.selected_game_window_idx.is_some() {
                        ui.colored_label(colors.hint, self.tr("game_preview_loading"));
                    }
                }
                // Region capture controls (monitor capture only)
                ui.horizontal(|ui| {
                    let monitor_selected = self.selected_monitor_idx.is_some();
                    let capture_region_label = self.tr("capture_region");
                    ui.add_enabled(
                        monitor_selected,
                        egui::Checkbox::new(&mut self.region_enabled, capture_region_label),
                    );
                    if ui
                        .add_enabled(
                            monitor_selected && self.region_enabled,
                            egui::Button::new(self.tr("region_select")),
                        )
                        .clicked()
                    {
                        self.open_region_editor(ui.ctx());
                    }
                    if monitor_selected && self.region_enabled {
                        let r = self.region;
                        ui.label(self.tr_fmt(
                            "region_status",
                            &[
                                r.width.to_string(),
                                r.height.to_string(),
                                r.x.to_string(),
                                r.y.to_string(),
                            ],
                        ));
                    }
                });
                let source_selected = self.selected_monitor_idx.is_some()
                    || self.selected_window_idx.is_some()
                    || self.selected_camera_idx.is_some()
                    || (self.use_game_capture && self.selected_game_window_idx.is_some());
                ui.horizontal(|ui| {
                    ui.label(self.tr("video_codec"));
                    egui::ComboBox::from_id_salt("windows_codec_select")
                        .selected_text(self.selected_codec.label())
                        .show_ui(ui, |ui| {
                            for codec in [
                                rivulet_core::VideoCodec::H264,
                                rivulet_core::VideoCodec::H265,
                                rivulet_core::VideoCodec::VP9,
                            ] {
                                if ui
                                    .selectable_label(self.selected_codec == codec, codec.label())
                                    .clicked()
                                {
                                    self.selected_codec = codec;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("recording_container"));
                    egui::ComboBox::from_id_salt("windows_container_select")
                        .selected_text(self.selected_container.label())
                        .show_ui(ui, |ui| {
                            for container in [
                                rivulet_core::RecordingContainer::Mp4,
                                rivulet_core::RecordingContainer::Mkv,
                                rivulet_core::RecordingContainer::Mov,
                                rivulet_core::RecordingContainer::MpegTs,
                            ] {
                                if ui
                                    .selectable_label(
                                        self.selected_container == container,
                                        container.label(),
                                    )
                                    .clicked()
                                {
                                    self.selected_container = container;
                                }
                            }
                        });
                });
                let auto_remux_label = self.tr("auto_remux");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.auto_remux, auto_remux_label);
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("split_after"));
                    ui.add(egui::DragValue::new(&mut self.split_seconds).range(0..=3600));
                    ui.label(self.tr("seconds"));
                });
                ui.separator();
                let rate_mode_label = self.tr("rate_mode");
                ui.horizontal(|ui| {
                    ui.label(rate_mode_label);
                    egui::ComboBox::from_id_salt("windows_rate_mode_select")
                        .selected_text(self.rate_mode.label())
                        .show_ui(ui, |ui| {
                            for mode in [
                                rivulet_core::RateControlMode::Cbr,
                                rivulet_core::RateControlMode::Vbr,
                                rivulet_core::RateControlMode::Cq,
                                rivulet_core::RateControlMode::CqVbr,
                            ] {
                                ui.selectable_value(&mut self.rate_mode, mode, mode.label())
                                    .on_hover_text(mode.hint());
                            }
                        });
                });
                if matches!(
                    self.rate_mode,
                    rivulet_core::RateControlMode::Cq | rivulet_core::RateControlMode::CqVbr
                ) {
                    ui.horizontal(|ui| {
                        ui.label(self.tr("rate_quality"));
                        ui.add(egui::Slider::new(&mut self.rate_quality, 0..=51));
                    });
                }
                if matches!(
                    self.rate_mode,
                    rivulet_core::RateControlMode::Vbr | rivulet_core::RateControlMode::CqVbr
                ) {
                    ui.horizontal(|ui| {
                        ui.label(self.tr("rate_max_bitrate"));
                        ui.add(egui::DragValue::new(&mut self.rate_max_kbps).range(0..=100_000));
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(self.tr("rate_custom_options"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.encoder_extra_options)
                            .hint_text("key-int-max=250"),
                    );
                });
                ui.separator();
                let ve_title = self.tr("video_effects");
                let (vb, vc, vs, vh, vf_blur, vf_sharpen) = (
                    self.tr("vf_brightness"),
                    self.tr("vf_contrast"),
                    self.tr("vf_saturation"),
                    self.tr("vf_hue"),
                    self.tr("vf_blur"),
                    self.tr("vf_sharpen"),
                );
                ui.label(egui::RichText::new(ve_title).strong());
                let mut eff = self.video_effects;
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Slider::new(&mut eff.brightness, -1.0..=1.0).text(vb));
                    ui.add(egui::Slider::new(&mut eff.contrast, -1.0..=1.0).text(vc));
                    ui.add(egui::Slider::new(&mut eff.saturation, -1.0..=1.0).text(vs));
                    ui.add(egui::Slider::new(&mut eff.hue, -1.0..=1.0).text(vh));
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut eff.blur, vf_blur);
                    ui.checkbox(&mut eff.sharpen, vf_sharpen);
                });
                self.video_effects = eff;
                let auto_record_label = self.tr("auto_record_with_stream");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.auto_record_with_stream, auto_record_label);
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("recording_preset"));
                    egui::ComboBox::from_id_salt("windows_preset_select")
                        .selected_text(self.selected_preset.label)
                        .show_ui(ui, |ui| {
                            for preset in rivulet_core::RecordingPreset::all() {
                                if ui
                                    .selectable_label(self.selected_preset == *preset, preset.label)
                                    .clicked()
                                {
                                    self.selected_preset = *preset;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    let label = self.tr("overlay_toggle").to_string();
                    ui.checkbox(&mut self.show_overlay, label);
                });
                if ui
                    .add_enabled(
                        source_selected,
                        egui::Button::new(format!(
                            "⏺ {} [{}]",
                            self.tr("start_recording"),
                            self.hotkeys.label_for("record")
                        )),
                    )
                    .clicked()
                {
                    self.start_windows_recording();
                };
            }
            if let Some(err) = &self.last_error {
                ui.colored_label(colors.error, err);
            }
            // Stop feedback ("Finalizing recording…" → "Recording
            // saved.") below the controls, visible in both the
            // recording and the idle state.
            if let Some(status) = &self.record_status {
                ui.colored_label(colors.info, status);
            }
            self.draw_record_notes(ui, colors);
        }

        #[cfg(target_os = "linux")]
        {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(self.tr("screen_recording")).strong());

            if self.is_recording || self.is_aux_recording {
                ui.horizontal(|ui| {
                    let elapsed = self.record_started.elapsed().as_secs();
                    ui.label(
                        egui::RichText::new(
                            self.tr_fmt("recording_in_progress", &[elapsed.to_string()]),
                        )
                        .color(colors.active),
                    );
                    if ui
                        .button(format!("⏹ {}", self.tr("stop_recording")))
                        .clicked()
                    {
                        if self.is_aux_recording {
                            self.stop_aux_recording();
                        } else {
                            self.stop_linux_recording();
                        }
                        self.is_paused = false;
                        self.is_muted = false;
                    }
                    let pause_label = if self.is_paused {
                        format!("▶ {}", self.tr("resume_recording"))
                    } else {
                        format!("⏸ {}", self.tr("pause_recording"))
                    };
                    if ui.button(pause_label).clicked() {
                        self.is_paused = !self.is_paused;
                    }
                    let mute_label = if self.is_muted {
                        format!("🔊 {}", self.tr("unmute_recording"))
                    } else {
                        format!("🔇 {}", self.tr("mute_recording"))
                    };
                    if ui.button(mute_label).clicked() {
                        self.is_muted = !self.is_muted;
                    }
                });
                if self.is_paused {
                    ui.label(
                        egui::RichText::new(self.tr("paused"))
                            .color(colors.warning)
                            .strong(),
                    );
                }
                if self.is_muted {
                    ui.label(
                        egui::RichText::new(self.tr("muted"))
                            .color(colors.info)
                            .strong(),
                    );
                }
                ui.label(self.metrics_line());
            } else {
                ui.horizontal(|ui| {
                    ui.label(self.tr("source"));
                    egui::ComboBox::from_id_salt("linux_monitor_select")
                        .selected_text(
                            self.selected_monitor_idx
                                .and_then(|idx| self.monitors.get(idx))
                                .map(|m| {
                                    format!(
                                        "{} ({}x{})",
                                        m.name().unwrap_or_default(),
                                        m.width().unwrap_or(0),
                                        m.height().unwrap_or(0)
                                    )
                                })
                                .unwrap_or_else(|| self.tr("select_monitor").to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, m) in self.monitors.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        self.selected_monitor_idx == Some(i),
                                        format!(
                                            "{} ({}x{})",
                                            m.name().unwrap_or_default(),
                                            m.width().unwrap_or(0),
                                            m.height().unwrap_or(0)
                                        ),
                                    )
                                    .clicked()
                                {
                                    if self.selected_monitor_idx != Some(i) {
                                        self.region = CaptureRegion::full(
                                            m.width().unwrap_or(0),
                                            m.height().unwrap_or(0),
                                        );
                                    }
                                    self.selected_monitor_idx = Some(i);
                                    self.selected_window_idx = None;
                                }
                            }
                        });
                    let window_entries = windows_on_selected_monitor(
                        &self.windows,
                        &self.monitors,
                        self.selected_monitor_idx,
                    );
                    egui::ComboBox::from_id_salt("linux_window_select")
                        .selected_text(
                            self.selected_window_idx
                                .and_then(|idx| self.windows.get(idx))
                                .map(|w| {
                                    format!(
                                        "\"{}\" ({}x{})",
                                        w.title().unwrap_or_default(),
                                        w.width().unwrap_or(0),
                                        w.height().unwrap_or(0)
                                    )
                                })
                                .unwrap_or_else(|| self.tr("select_window").to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, w) in &window_entries {
                                if ui
                                    .selectable_label(
                                        self.selected_window_idx == Some(*i),
                                        format!(
                                            "\"{}\" ({}x{})",
                                            w.title().unwrap_or_default(),
                                            w.width().unwrap_or(0),
                                            w.height().unwrap_or(0)
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.selected_window_idx = Some(*i);
                                    // Region capture only applies to
                                    // monitor capture; window capture is
                                    // always full-window.
                                    self.region_enabled = false;
                                }
                            }
                        });
                    if ui
                        .button("🔄")
                        .on_hover_text(self.tr("refresh_sources"))
                        .clicked()
                    {
                        self.refresh_linux_sources();
                        self.refresh_game_windows();
                    }
                });
                // Game capture toggle + window selection + live preview
                self.update_game_preview(ui.ctx());
                ui.horizontal(|ui| {
                    let gc_label = self.tr("game_capture");
                    ui.checkbox(&mut self.use_game_capture, gc_label);
                    if self.use_game_capture {
                        egui::ComboBox::from_id_salt("linux_game_window_select")
                            .selected_text(
                                self.selected_game_window_idx
                                    .and_then(|idx| self.game_windows.get(idx))
                                    .map(|w| w.title.clone())
                                    .unwrap_or_else(|| self.tr("select_game_window").to_string()),
                            )
                            .show_ui(ui, |ui| {
                                for (i, window) in self.game_windows.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            self.selected_game_window_idx == Some(i),
                                            &window.title,
                                        )
                                        .clicked()
                                    {
                                        self.selected_game_window_idx = Some(i);
                                        self.selected_monitor_idx = None;
                                        self.selected_window_idx = None;
                                        self.selected_camera_idx = None;
                                    }
                                }
                            });
                        ui.separator();
                        // Manual refresh of the window list (also
                        // refreshed live while the picker is open).
                        if ui
                            .button("🔄")
                            .on_hover_text(self.tr("refresh_game_windows"))
                            .clicked()
                        {
                            self.refresh_game_windows();
                        }
                    }
                });
                // Live thumbnail of the selected game window, so the
                // user can verify the correct window is targeted
                // before recording starts (refreshes every ~500ms).
                if self.use_game_capture {
                    if let Some(preview) = &self.game_preview {
                        let scale = (ui.available_width().min(360.0) / preview.width.max(1) as f32)
                            .min(0.5);
                        let size =
                            egui::vec2(preview.width as f32 * scale, preview.height as f32 * scale);
                        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        let alpha = theme::preview_fade_alpha(
                            ui.ctx(),
                            egui::Id::new("game_preview_fade_linux"),
                            true,
                        );
                        let tint = egui::Color32::from_white_alpha((alpha * 255.0) as u8);
                        let uv =
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        ui.painter().image(preview.texture.id(), rect, uv, tint);
                        ui.label(
                            egui::RichText::new(self.tr("game_preview_title"))
                                .small()
                                .color(colors.hint),
                        );
                    } else if let Some(err) = &self.game_preview_error {
                        ui.colored_label(colors.warning, err);
                    } else if self.selected_game_window_idx.is_some() {
                        ui.colored_label(colors.hint, self.tr("game_preview_loading"));
                    }
                }
                // Region capture controls (monitor capture only)
                ui.horizontal(|ui| {
                    let monitor_selected = self.selected_monitor_idx.is_some();
                    let capture_region_label = self.tr("capture_region");
                    ui.add_enabled(
                        monitor_selected,
                        egui::Checkbox::new(&mut self.region_enabled, capture_region_label),
                    );
                    if ui
                        .add_enabled(
                            monitor_selected && self.region_enabled,
                            egui::Button::new(self.tr("region_select")),
                        )
                        .clicked()
                    {
                        self.open_region_editor(ui.ctx());
                    }
                    if monitor_selected && self.region_enabled {
                        let r = self.region;
                        ui.label(self.tr_fmt(
                            "region_status",
                            &[
                                r.width.to_string(),
                                r.height.to_string(),
                                r.x.to_string(),
                                r.y.to_string(),
                            ],
                        ));
                    }
                });
                let source_selected = self.selected_monitor_idx.is_some()
                    || self.selected_window_idx.is_some()
                    || self.selected_camera_idx.is_some()
                    || (self.use_game_capture && self.selected_game_window_idx.is_some());
                ui.horizontal(|ui| {
                    ui.label(self.tr("video_codec"));
                    egui::ComboBox::from_id_salt("linux_codec_select")
                        .selected_text(self.selected_codec.label())
                        .show_ui(ui, |ui| {
                            for codec in [
                                rivulet_core::VideoCodec::H264,
                                rivulet_core::VideoCodec::H265,
                                rivulet_core::VideoCodec::VP9,
                            ] {
                                if ui
                                    .selectable_label(self.selected_codec == codec, codec.label())
                                    .clicked()
                                {
                                    self.selected_codec = codec;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("recording_container"));
                    egui::ComboBox::from_id_salt("linux_container_select")
                        .selected_text(self.selected_container.label())
                        .show_ui(ui, |ui| {
                            for container in [
                                rivulet_core::RecordingContainer::Mp4,
                                rivulet_core::RecordingContainer::Mkv,
                                rivulet_core::RecordingContainer::Mov,
                                rivulet_core::RecordingContainer::MpegTs,
                            ] {
                                if ui
                                    .selectable_label(
                                        self.selected_container == container,
                                        container.label(),
                                    )
                                    .clicked()
                                {
                                    self.selected_container = container;
                                }
                            }
                        });
                });
                let auto_remux_label = self.tr("auto_remux");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.auto_remux, auto_remux_label);
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("split_after"));
                    ui.add(egui::DragValue::new(&mut self.split_seconds).range(0..=3600));
                    ui.label(self.tr("seconds"));
                });
                let auto_record_label = self.tr("auto_record_with_stream");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.auto_record_with_stream, auto_record_label);
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("recording_preset"));
                    egui::ComboBox::from_id_salt("linux_preset_select")
                        .selected_text(self.selected_preset.label)
                        .show_ui(ui, |ui| {
                            for preset in rivulet_core::RecordingPreset::all() {
                                if ui
                                    .selectable_label(self.selected_preset == *preset, preset.label)
                                    .clicked()
                                {
                                    self.selected_preset = *preset;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    let label = self.tr("overlay_toggle").to_string();
                    ui.checkbox(&mut self.show_overlay, label);
                });
                if ui
                    .add_enabled(
                        source_selected,
                        egui::Button::new(format!(
                            "⏺ {} [{}]",
                            self.tr("start_recording"),
                            self.hotkeys.label_for("record")
                        )),
                    )
                    .clicked()
                {
                    self.start_linux_recording();
                }
            }
            if let Some(status) = &self.record_status {
                ui.colored_label(colors.info, status);
            }
            self.draw_record_notes(ui, colors);
        }

        #[cfg(target_os = "macos")]
        {
            self.refresh_macos_sources();
            self.draw_macos_record_view(ui, &colors);
        }
    }
}
