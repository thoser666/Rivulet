//! Mixer view — drawing code split out of `src/app.rs`.
//!
//! Pure move: every method body is unchanged, the state still lives on
//! `RivuletApp` and the view is entered through `draw_mixer_view`.

use super::super::*;

impl RivuletApp {
    /// Push the current [`AudioSource`] list into the engine (idempotent --
    /// called on every mixer edit and before every session start).
    pub(crate) fn sync_audio_routing(&mut self) {
        // Meter state belongs to a source that is still in the mixer: a source
        // the user removed must not leave its slot behind, so the meter cannot
        // grow with every added and removed source.
        self.source_levels
            .retain(|id, _| self.audio_sources.iter().any(|source| source.id == *id));
        if self.audio_mixer_needs_sync {
            // Only the sources that started go into the engine: a device source
            // whose endpoint is gone must not claim an audio branch, or the
            // muxer writes a track without a sample description.
            self.engine.set_audio_sources(self.engine_audio_sources());
            self.audio_mixer_needs_sync = false;
        }
        // Per-track bus model (issue #242): push bus/send-track edits into
        // the engine and mirror its sanitized config back so the UI always
        // renders what a session will actually use.
        if self.audio_track_needs_sync {
            self.engine
                .set_audio_track_config(self.audio_track_config.clone());
            self.audio_track_config = self.engine.audio_track_config().clone();
            self.audio_track_needs_sync = false;
        }
    }

    /// Start or stop local monitoring playback to match the sources' advanced
    /// monitoring settings (issue #486). Monitoring follows an active session,
    /// can be started manually before a session, stays off after a failure
    /// until the monitoring config changes, and stops when the user stops it.
    pub(crate) fn sync_audio_monitoring(&mut self) {
        let session_active = self.engine.is_recording() || self.engine.is_streaming();
        let wanted_sources: Vec<AudioSource> = self.audio_sources.clone();
        for source in &wanted_sources {
            let id = source.id;
            let enabled = source.advanced.monitoring.is_enabled();
            let auto = session_active || self.audio_monitoring_manual.contains(&id);
            let wanted = enabled
                && auto
                && !self.audio_monitor_failed.contains(&id)
                && !self.audio_monitor_stopped.contains(&id);
            if wanted {
                if !self.engine.audio_monitoring_active(id)
                    && self.engine.audio_monitoring_error(id).is_none()
                {
                    if let Err(error) = self.engine.start_audio_monitoring(id) {
                        tracing::warn!(%id, %error, "audio monitoring failed to start");
                        self.audio_monitor_failed.push(id);
                        self.audio_warning = Some(self.tr_fmt("audio_monitoring_error", &[error]));
                    }
                }
            } else if self.engine.audio_monitoring_active(id) {
                self.engine.stop_audio_monitoring(id);
            }
        }
    }

    /// Flags the per-track bus config as dirty and pushes it into the engine
    /// on the next frame (`sync_audio_routing`).
    pub(crate) fn mark_audio_tracks_dirty(&mut self) {
        self.audio_track_needs_sync = true;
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
    /// Re-enumerate the per-app process list in place (#154 follow-up): a
    /// newly started process appears without a manual refresh; one that has
    /// exited drops out. The current pid selection survives when the process
    /// still exists; when it exited, the selection is cleared so the
    /// pending-process hint shows and the add button cannot silently target
    /// a dead pid. macOS lists devices under the shared fallback pid, so
    /// the existence check is the pid identity itself.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub(crate) fn refresh_app_audio_processes_live(&mut self) {
        self.app_audio_processes = Some(rivulet_audio::list_audio_processes());
        self.app_audio_processes_last_refresh = Some(std::time::Instant::now());
        if let Some(selected) = &self.audio_mixer_new_source_pid {
            let still_alive = self
                .app_audio_processes
                .as_ref()
                .is_some_and(|ps| ps.iter().any(|p| &p.pid == selected));
            if !still_alive {
                tracing::debug!(
                    pid = selected,
                    "selected process exited; clearing picker selection"
                );
                self.audio_mixer_new_source_pid = None;
            }
        }
    }

    /// Whether the process list is due for a live refresh: never enumerated,
    /// or the bounded interval has elapsed. Pure so the contract is testable
    /// on every platform.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub(crate) fn app_audio_processes_refresh_due(&self, now: std::time::Instant) -> bool {
        self.app_audio_processes_last_refresh
            .map(|last| now.duration_since(last) >= APP_AUDIO_PROCESSES_REFRESH_INTERVAL)
            .unwrap_or(true)
    }

    /// Re-enumerate the device list in place (issue #229 follow-up, issue
    /// #231 Linux + macOS): a newly plugged or unplugged device appears or
    /// disappears without a restart. The current device-id selection
    /// survives when the device still exists; when it vanished, the
    /// selection is cleared so the pending-device hint shows and the add
    /// button cannot silently target a dead device.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub(crate) fn refresh_audio_devices_live(&mut self) {
        self.audio_device_list = Some(list_audio_devices());
        self.audio_device_list_last_refresh = Some(std::time::Instant::now());
        if let Some(selected) = &self.audio_mixer_new_source_device_id {
            if !self
                .audio_device_list
                .as_ref()
                .is_some_and(|list| list.iter().any(|d| &d.device_id() == selected))
            {
                tracing::debug!(device_id = %selected, "selected device vanished; clearing picker selection");
                self.audio_mixer_new_source_device_id = None;
            }
        }
    }

    /// Whether the device list is due for a live refresh: never enumerated,
    /// or the bounded interval has elapsed. Pure so the contract is testable
    /// on every platform (the enumeration itself is platform-backed).
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub(crate) fn audio_devices_refresh_due(&self, now: std::time::Instant) -> bool {
        self.audio_device_list_last_refresh
            .map(|last| now.duration_since(last) >= AUDIO_DEVICES_REFRESH_INTERVAL)
            .unwrap_or(true)
    }

    /// The Mixer view: source list with the full routing matrix, add/remove,
    /// and the filter panel entry points.
    pub(crate) fn draw_mixer_sources(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(self.tr("audio_routing_sources")).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.tr("audio_source_add")).clicked() {
                    let kind = match self.audio_mixer_new_source_kind {
                        0 => rivulet_core::AudioSourceKind::Application,
                        1 => rivulet_core::AudioSourceKind::InputDevice,
                        2 => rivulet_core::AudioSourceKind::OutputDevice,
                        _ => rivulet_core::AudioSourceKind::Mixed,
                    };
                    let name = if self.audio_mixer_new_source_name.trim().is_empty() {
                        self.tr("audio_source_default_name").to_owned()
                    } else {
                        self.audio_mixer_new_source_name.trim().to_owned()
                    };
                    let device_id = match kind {
                        #[cfg(any(
                            target_os = "windows",
                            target_os = "linux",
                            target_os = "macos"
                        ))]
                        rivulet_core::AudioSourceKind::Application => self
                            .audio_mixer_new_source_pid
                            .map(|pid| format!("pid:{pid}"))
                            .unwrap_or_else(|| "pending_app".to_owned()),
                        #[cfg(not(any(
                            target_os = "windows",
                            target_os = "linux",
                            target_os = "macos"
                        )))]
                        #[allow(unused_variables)]
                        rivulet_core::AudioSourceKind::Application => "pending_app".to_owned(),
                        // Issue #229 / #231: on Windows, Linux and macOS
                        // the Input/Output pickers select a concrete device
                        // ("wasapi-out:<id>" / "wasapi-in:<id>" endpoints,
                        // "pw-src:<node>" / "pw-mon:<node>" nodes,
                        // "core-audio-in:<name>" devices); without a
                        // selection the legacy placeholders keep the old
                        // behavior. Other platforms stay on the placeholders.
                        #[cfg(not(any(
                            target_os = "windows",
                            target_os = "linux",
                            target_os = "macos"
                        )))]
                        rivulet_core::AudioSourceKind::InputDevice => "default_input".to_owned(),
                        #[cfg(not(any(
                            target_os = "windows",
                            target_os = "linux",
                            target_os = "macos"
                        )))]
                        rivulet_core::AudioSourceKind::OutputDevice => "system_loopback".to_owned(),
                        #[cfg(any(
                            target_os = "windows",
                            target_os = "linux",
                            target_os = "macos"
                        ))]
                        rivulet_core::AudioSourceKind::InputDevice => self
                            .audio_mixer_new_source_device_id
                            .clone()
                            .unwrap_or_else(|| "default_input".to_owned()),
                        #[cfg(any(
                            target_os = "windows",
                            target_os = "linux",
                            target_os = "macos"
                        ))]
                        rivulet_core::AudioSourceKind::OutputDevice => self
                            .audio_mixer_new_source_device_id
                            .clone()
                            .unwrap_or_else(|| "system_loopback".to_owned()),
                        rivulet_core::AudioSourceKind::Mixed => "mixed".to_owned(),
                    };
                    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
                    {
                        if self.audio_mixer_new_source_kind == 0 {
                            self.audio_mixer_new_source_pid = None;
                        }
                        if self.audio_mixer_new_source_kind == 1
                            || self.audio_mixer_new_source_kind == 2
                        {
                            self.audio_mixer_new_source_device_id = None;
                        }
                    }
                    let source = AudioSource::new(name, device_id, kind);
                    let _ = self.engine.add_audio_source(source.clone());
                    self.audio_sources.push(source);
                    self.audio_mixer_needs_sync = true;
                    self.audio_mixer_new_source_name.clear();
                }
                let hint = self.tr("audio_source_name");
                ui.add(
                    egui::TextEdit::singleline(&mut self.audio_mixer_new_source_name)
                        .hint_text(hint)
                        .desired_width(140.0),
                );
                egui::ComboBox::from_id_salt("audio_mixer_new_source_kind")
                    .selected_text(self.tr(self.audio_mixer_new_source_kind_key()).to_owned())
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        for i in 0..4 {
                            let key = self.audio_mixer_new_source_kind_key_at(i);
                            let label = self.tr(key).to_owned();
                            ui.selectable_value(&mut self.audio_mixer_new_source_kind, i, label);
                        }
                    });
            });
        });
        ui.label(egui::RichText::new(self.tr("audio_routing_hint")).weak());
        // Phase 3 (Windows) / Phase 4 (Linux): process picker for
        // Application-kind sources.
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
        if self.audio_mixer_new_source_kind == 0 {
            ui.horizontal(|ui| {
                ui.label(self.tr("audio_source_pick_process"));
                let refresh_clicked = ui
                    .button("⟳")
                    .on_hover_text(self.tr("audio_source_refresh_processes"))
                    .clicked();
                // Bounded live refresh: re-enumerate while the picker is
                // visible so a newly started process appears without a
                // manual refresh. A selection whose process exited is
                // cleared so the pending-process hint shows instead of
                // silently adding a dead pid (first open counts as due).
                if refresh_clicked
                    || self.app_audio_processes_refresh_due(std::time::Instant::now())
                {
                    self.refresh_app_audio_processes_live();
                }
                let picker_label = self
                    .audio_mixer_new_source_pid
                    .and_then(|pid| {
                        self.app_audio_processes
                            .as_ref()
                            .and_then(|ps| ps.iter().find(|p| p.pid == pid))
                            .map(|p| format!("{} ({pid})", p.name))
                    })
                    .unwrap_or_else(|| self.tr("audio_source_no_process_selected").to_owned());
                egui::ComboBox::from_id_salt("audio_mixer_new_source_pid")
                    .selected_text(picker_label)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        if let Some(processes) = &self.app_audio_processes {
                            for proc in processes {
                                let label = format!("{} ({})", proc.name, proc.pid);
                                ui.selectable_value(
                                    &mut self.audio_mixer_new_source_pid,
                                    Some(proc.pid),
                                    label,
                                );
                            }
                        }
                    });
            });
            if self.audio_mixer_new_source_pid.is_none() {
                ui.label(egui::RichText::new(self.tr("audio_source_pid_required")).weak());
            }
            // macOS fallback semantics: Application sources all share the
            // system loopback mix (macOS has no per-app capture API).
            #[cfg(target_os = "macos")]
            ui.label(egui::RichText::new(self.tr("audio_app_fallback_hint")).weak());
        }
        // Issue #229 / #231: device picker for Input/Output-kind sources
        // (Windows WASAPI endpoints, Linux PipeWire nodes, macOS Core Audio
        // devices). Lists active devices with friendly names; the defaults
        // are marked. Mirrors the process picker above: cached list, manual
        // refresh, pending-selection hint — plus a bounded live refresh so
        // plugged/unplugged devices appear or drop out without a restart
        // (same pattern as the game-window list).
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
        if self.audio_mixer_new_source_kind == 1 || self.audio_mixer_new_source_kind == 2 {
            ui.horizontal(|ui| {
                ui.label(self.tr("audio_source_pick_device"));
                let refresh_clicked = ui
                    .button("⟳")
                    .on_hover_text(self.tr("audio_source_refresh_devices"))
                    .clicked();
                // Bounded live refresh: re-enumerate while the picker is
                // visible so a newly plugged endpoint appears without a
                // restart. A vanished endpoint clears the selection so the
                // pending-device hint shows instead of silently adding a
                // dead device id (first open counts as due).
                if refresh_clicked || self.audio_devices_refresh_due(std::time::Instant::now()) {
                    self.refresh_audio_devices_live();
                }
                let default_marker = self.tr("audio_source_default_device").to_owned();
                let picker_label = self
                    .audio_mixer_new_source_device_id
                    .as_deref()
                    .and_then(|id| {
                        self.audio_device_list
                            .as_ref()
                            .and_then(|ds| ds.iter().find(|d| d.device_id() == id))
                            .map(|d| audio_device_picker_label(d, &default_marker))
                    })
                    .unwrap_or_else(|| self.tr("audio_source_no_device_selected").to_owned());
                egui::ComboBox::from_id_salt("audio_mixer_new_source_device")
                    .selected_text(picker_label)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        if let Some(devices) = &self.audio_device_list {
                            for device in devices {
                                let label = audio_device_picker_label(device, &default_marker);
                                ui.selectable_value(
                                    &mut self.audio_mixer_new_source_device_id,
                                    Some(device.device_id()),
                                    label,
                                );
                            }
                        }
                    });
            });
            if self.audio_mixer_new_source_device_id.is_none() {
                ui.label(egui::RichText::new(self.tr("audio_source_device_required")).weak());
            }
            // Issue #231 (macOS): honest OutputDevice semantics — macOS has
            // no render-loopback API, so an OutputDevice source needs a
            // virtual loopback driver (BlackHole & co). Show the install
            // hint instead of silently recording silence.
            #[cfg(target_os = "macos")]
            if self.audio_mixer_new_source_kind == 2 {
                ui.label(
                    egui::RichText::new(self.tr("audio_source_output_device_loopback_hint")).weak(),
                );
            }
        }
        if self.audio_sources.is_empty() {
            ui.label(egui::RichText::new(self.tr("audio_routing_legacy_active")).weak());
        }
        self.draw_audio_tracks_panel(ui);
        let mut remove_id: Option<uuid::Uuid> = None;
        egui::Grid::new("audio_routing_matrix")
            .num_columns(4)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.strong(self.tr("audio_source_name"));
                ui.strong(self.tr("audio_routing_record"));
                ui.strong(self.tr("audio_routing_stream"));
                ui.strong("");
                ui.end_row();
                for source in self.audio_sources.clone() {
                    let selected = self.selected_audio_source == Some(source.id);
                    if ui
                        .selectable_label(
                            selected,
                            format!("{} {}", source.kind.icon(), source.name),
                        )
                        .on_hover_text(self.tr("audio_monitoring_select_hint"))
                        .clicked()
                    {
                        self.selected_audio_source = Some(source.id);
                    }
                    self.draw_audio_source_strip(ui, &source, true);
                    let remove_label = self.tr("audio_source_remove");
                    if theme::icon_button(ui, "🗑")
                        .on_hover_text(remove_label)
                        .clicked()
                    {
                        remove_id = Some(source.id);
                    }
                    ui.end_row();
                }
            });
        if let Some(id) = remove_id {
            self.remove_audio_source(id);
        }
        // The monitoring status/error line from `sync_audio_monitoring` and
        // the monitoring hotkeys (issue #512); Linux already shows it in the
        // legacy panel above.
        #[cfg(not(target_os = "linux"))]
        if let Some(warning) = &self.audio_warning {
            ui.colored_label(ui.visuals().warn_fg_color, warning);
        }
        self.draw_audio_source_filter_panel(ui);
    }

    /// The per-track bus panel (issue #242): one row per bus with enable,
    /// master gain (dB) and mute, plus the streaming send-track selector.
    /// Edits update the GUI copy and flag `audio_track_needs_sync`; the
    /// engine mirror happens in `sync_audio_routing`.
    pub(crate) fn draw_audio_tracks_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(egui::RichText::new(self.tr("audio_tracks_panel_title")).strong());
        ui.label(egui::RichText::new(self.tr("audio_tracks_hint")).weak());
        let send_track = self.audio_track_config.send_track;
        let mut config = self.audio_track_config.clone();
        let mut changed = false;
        egui::Grid::new("audio_tracks_grid")
            .num_columns(5)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.strong(self.tr("audio_tracks_track"));
                ui.strong(self.tr("audio_tracks_enabled"));
                ui.strong(self.tr("audio_tracks_gain"));
                ui.strong(self.tr("audio_source_mute"));
                ui.strong(self.tr("audio_tracks_send"));
                ui.end_row();
                for bus in &mut config.tracks {
                    ui.label(format!("{} {}", bus.id, self.tr("audio_tracks_track")));
                    if ui.checkbox(&mut bus.enabled, "").changed() {
                        changed = true;
                    }
                    if ui
                        .add(
                            egui::Slider::new(&mut bus.gain_db, -30.0..=30.0)
                                .suffix(" dB")
                                .show_value(true),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui.toggle_value(&mut bus.muted, "🔇").changed() {
                        changed = true;
                    }
                    if ui
                        .radio(send_track == bus.id, "")
                        .on_hover_text(self.tr("audio_tracks_send_hint"))
                        .clicked()
                    {
                        config.send_track = bus.id;
                        changed = true;
                    }
                    ui.end_row();
                }
            });
        if changed {
            self.audio_track_config = config;
            self.mark_audio_tracks_dirty();
        }
    }

    /// The i18n key of the currently selected "new source" kind.
    pub(crate) fn audio_mixer_new_source_kind_key(&self) -> &'static str {
        self.audio_mixer_new_source_kind_key_at(self.audio_mixer_new_source_kind)
    }

    pub(crate) fn audio_mixer_new_source_kind_key_at(&self, index: usize) -> &'static str {
        match index {
            0 => "audio_source_kind_app",
            1 => "audio_source_kind_input",
            2 => "audio_source_kind_output",
            _ => "audio_source_kind_mixed",
        }
    }

    /// Stage an audio source removal behind the confirmation dialog.
    pub(crate) fn remove_audio_source(&mut self, id: uuid::Uuid) {
        let name = self
            .audio_sources
            .iter()
            .find(|source| source.id == id)
            .map(|source| source.name.clone())
            .unwrap_or_default();
        self.pending_confirmation = Some(PendingConfirmation::RemoveAudioSource { id, name });
    }

    /// Draws the mixer view. Moved verbatim out of `update()`
    /// so the view owns its body; the state stays on `RivuletApp`.
    pub(crate) fn draw_mixer_view(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        #[cfg(target_os = "linux")]
        {
            ui.separator();
            ui.label(egui::RichText::new(self.tr("audio_mixer")).strong());

            ui.horizontal(|ui| {
                if self.audio_preview {
                    if theme::accent_button(ui, format!("⏹ {}", self.tr("stop_audio"))).clicked()
                    {
                        self.stop_audio_capture();
                    }
                    ui.label(
                        egui::RichText::new(format!("● {}", self.tr("running")))
                            .color(colors.success),
                    );
                } else if theme::accent_button(ui, format!("▶ {}", self.tr("start_audio")))
                    .clicked()
                {
                    self.start_audio_capture();
                }
            });

            let mut sys = self.capture_system;
            let mut mic = self.capture_mic;
            let mut separate = self.separate_tracks;
            ui.horizontal(|ui| {
                ui.checkbox(&mut sys, self.tr("system_audio"));
                ui.checkbox(&mut mic, self.tr("microphone"));
                ui.separator();
                ui.checkbox(&mut separate, self.tr("separate_tracks"));
            });
            if sys != self.capture_system || mic != self.capture_mic {
                self.capture_system = sys;
                self.capture_mic = mic;
                if self.audio_preview {
                    self.start_audio_capture();
                }
            }
            if separate != self.separate_tracks {
                self.separate_tracks = separate;
                if self.audio_preview {
                    self.start_audio_capture();
                }
            }

            if self.separate_tracks {
                let et_system = self.tr("export_track_system");
                let et_mic = self.tr("export_track_microphone");
                let mt_mapping = self.tr("multi_track_mapping");
                let mt_label = format!(
                    "{} · {}",
                    self.tr("separate_tracks"),
                    rivulet_core::AudioTrack::System.label()
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(mt_label).weak());
                    ui.checkbox(&mut self.export_system_track, et_system);
                });
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(rivulet_core::AudioTrack::Microphone.label()).weak(),
                    );
                    ui.checkbox(&mut self.export_mic_track, et_mic);
                });
                ui.label(egui::RichText::new(mt_mapping).small().weak());
            }

            let mut sys_vol = self.system_volume;
            let mut mic_vol = self.mic_volume;
            if ui
                .add(egui::Slider::new(&mut sys_vol, 0.0..=1.0).text(self.tr("system_audio")))
                .changed()
            {
                self.system_volume = sys_vol;
                if let Some(audio) = &self.audio {
                    audio.set_system_volume(sys_vol);
                }
            }
            if ui
                .add(egui::Slider::new(&mut mic_vol, 0.0..=1.0).text(self.tr("microphone")))
                .changed()
            {
                self.mic_volume = mic_vol;
                if let Some(audio) = &self.audio {
                    audio.set_mic_volume(mic_vol);
                }
            }

            ui.separator();
            ui.label(egui::RichText::new(self.tr("audio_filters")).strong());
            let before = self.system_filters.clone();
            let before_mic = self.mic_filters.clone();
            let gate_label = self.tr("filter_noise_gate");
            let expander_label = self.tr("filter_expander");
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.system_filters.noise_suppression, "NS·Sys");
                ui.checkbox(&mut self.system_filters.noise_gate, gate_label);
                ui.checkbox(&mut self.system_filters.compressor, "Cmp·Sys");
                ui.checkbox(&mut self.system_filters.limiter, "Lim·Sys");
                ui.checkbox(&mut self.system_filters.expander, expander_label);
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.mic_filters.noise_suppression, "NS·Mic");
                ui.checkbox(&mut self.mic_filters.noise_gate, "Gate·Mic");
                ui.checkbox(&mut self.mic_filters.compressor, "Cmp·Mic");
                ui.checkbox(&mut self.mic_filters.limiter, "Lim·Mic");
                ui.checkbox(&mut self.mic_filters.expander, "Exp·Mic");
            });
            ui.horizontal(|ui| {
                ui.label(self.tr("filter_gain"));
                let system_gain_label = self.tr("filter_track_system");
                let mic_gain_label = self.tr("filter_track_microphone");
                ui.add(
                    egui::Slider::new(&mut self.system_filters.gain_db, -30.0..=30.0)
                        .text(system_gain_label),
                );
                ui.add(
                    egui::Slider::new(&mut self.mic_filters.gain_db, -30.0..=30.0)
                        .text(mic_gain_label),
                );
            });
            egui::CollapsingHeader::new(self.tr("filter_eq"))
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(self.tr("eq_system"));
                    ui.horizontal_wrapped(|ui| {
                        for band in self.system_filters.eq_bands.iter_mut() {
                            ui.add(egui::Slider::new(band, -12.0..=12.0));
                        }
                    });
                    ui.label(self.tr("eq_microphone"));
                    ui.horizontal_wrapped(|ui| {
                        for band in self.mic_filters.eq_bands.iter_mut() {
                            ui.add(egui::Slider::new(band, -12.0..=12.0));
                        }
                    });
                });
            if (self.system_filters != before || self.mic_filters != before_mic)
                && self.audio_preview
            {
                self.start_audio_capture();
            }

            ui.separator();
            ui.label(egui::RichText::new(self.tr("audio_monitoring")).strong());
            let mut sys_mon = self.system_monitor;
            let mut mic_mon = self.mic_monitor;
            ui.horizontal(|ui| {
                ui.checkbox(&mut sys_mon, self.tr("monitoring_system"));
                ui.checkbox(&mut mic_mon, self.tr("monitoring_microphone"));
            });
            if sys_mon != self.system_monitor || mic_mon != self.mic_monitor {
                self.system_monitor = sys_mon;
                self.mic_monitor = mic_mon;
                if self.audio_preview {
                    self.start_audio_capture();
                }
            }
            let mut mon_vol = self.monitor_volume;
            if ui
                .add(egui::Slider::new(&mut mon_vol, 0.0..=1.0).text(self.tr("monitoring_volume")))
                .changed()
            {
                self.monitor_volume = mon_vol;
                if let Some(audio) = &self.audio {
                    audio.set_monitor_volume(mon_vol);
                }
            }

            ui.separator();
            ui.label(egui::RichText::new(self.tr("master_output")).strong());
            let mut master_vol = self.master_volume;
            if ui
                .add(egui::Slider::new(&mut master_vol, 0.0..=1.0).text(self.tr("master_volume")))
                .changed()
            {
                self.master_volume = master_vol;
                if let Some(audio) = &self.audio {
                    audio.set_master_volume(master_vol);
                }
            }

            // Master output VU meter (level of the whole mix after the
            // master volume is applied).
            let peak = f32::from_bits(self.audio_peak.load(Ordering::SeqCst)).clamp(0.0, 1.0);
            let db = if peak > 0.0 {
                20.0 * peak.log10()
            } else {
                -96.0
            };
            ui.add(
                egui::ProgressBar::new(peak)
                    .desired_width(super::fill_width(ui, 240.0))
                    .text(self.tr_fmt("output_vu", &[format!("{db:.1}")])),
            );

            if let Some(status) = &self.audio_status {
                ui.colored_label(colors.error, status);
            }
            if let Some(warning) = &self.audio_warning {
                ui.colored_label(colors.warning, warning);
            }
        }

        #[cfg(not(target_os = "linux"))]
        {
            ui.add_space(20.0);
            ui.label(self.tr("mixer_unavailable"));
        }

        self.sync_audio_routing();
        self.draw_mixer_sources(ui);
    }
}
