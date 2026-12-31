//! Settings view — drawing code split out of `src/app.rs`.
//!
//! Pure move: every method body is unchanged, the state still lives on
//! `RivuletApp` and the view is entered through `draw_settings_view`.

use super::super::*;

impl RivuletApp {
    /// Snapshot of the current auto-update state.
    pub(crate) fn update_ui_snapshot(&self) -> UpdateUi {
        self.update_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Check for a newer release in the background.
    ///
    /// The request carries the stored ETag: an unchanged release list answers
    /// `304`, which does not count against GitHub's rate limit. The worker
    /// cannot write the persisted fields, so it leaves its answer in
    /// `update_handoff` for the next frame.
    pub(crate) fn spawn_update_check(&self, ctx: egui::Context) {
        let shared = std::sync::Arc::clone(&self.update_ui);
        let handoff = std::sync::Arc::clone(&self.update_handoff);
        let etag = self.update_etag.clone();
        let cached = self.update_available.clone();
        *shared.lock().unwrap_or_else(|e| e.into_inner()) = UpdateUi::Checking;
        std::thread::spawn(move || {
            let version = env!("CARGO_PKG_VERSION");
            let result = rivulet_updater::check_for_update(version, etag.as_deref());
            let state = match result {
                Ok(outcome) => {
                    let (state, available, next_etag) =
                        resolve_update_check(outcome, cached, etag.as_deref(), version);
                    *handoff.lock().unwrap_or_else(|e| e.into_inner()) = Some(UpdateHandoff {
                        etag: next_etag,
                        available,
                    });
                    state
                }
                // A failed check keeps the cache: one bad request must not
                // throw away the release the user was already offered.
                Err(error) => UpdateUi::CheckFailed(error),
            };
            *shared.lock().unwrap_or_else(|e| e.into_inner()) = state;
            ctx.request_repaint();
        });
    }

    /// Download the update asset in the background and verify its SHA-256
    /// digest against the release's `SHA256SUMS` manifest before the file is
    /// ever offered for installation. A failed verification surfaces as an
    /// error and the installer is never started.
    pub(crate) fn spawn_update_download(
        &mut self,
        ctx: egui::Context,
        asset: rivulet_updater::Asset,
        tag: String,
        version: String,
    ) {
        let shared = std::sync::Arc::clone(&self.update_ui);
        *shared.lock().unwrap_or_else(|e| e.into_inner()) = UpdateUi::Downloading {
            name: asset.name.clone(),
            version: version.clone(),
        };
        self.download_progress.store(0, Ordering::Relaxed);
        self.download_total = asset.size;
        let progress = Arc::clone(&self.download_progress);
        std::thread::spawn(move || {
            let dest = std::env::temp_dir().join(&asset.name);
            let result = rivulet_updater::download_asset_with_progress(&asset, &dest, progress)
                .and_then(|()| rivulet_updater::verify_downloaded_asset(&dest, &tag, &asset.name));
            let state = match result {
                Ok(()) => UpdateUi::Downloaded {
                    path: dest,
                    version,
                },
                Err(e) => UpdateUi::Error(e.to_string()),
            };
            *shared.lock().unwrap_or_else(|e| e.into_inner()) = state;
            ctx.request_repaint();
        });
    }

    /// Launch the platform installer and (on Windows/Linux) quit the app so
    /// the running files can be replaced.
    pub(crate) fn spawn_update_install(
        &self,
        ctx: egui::Context,
        path: std::path::PathBuf,
        version: String,
    ) {
        let shared = std::sync::Arc::clone(&self.update_ui);
        *shared.lock().unwrap_or_else(|e| e.into_inner()) = UpdateUi::Installing(version.clone());
        // Pass our own process id to the watchdog so it waits for this process
        // (and its launcher) to fully terminate before running msiexec. The
        // executing files are locked by Windows while the process lives, so
        // starting the installer earlier would leave the old files in place.
        let our_pid = std::process::id();
        std::thread::spawn(move || {
            let result = rivulet_updater::install_asset_with_watch(&path, None, &[our_pid]);
            let quit_after = result.as_ref().map(|quit| *quit).unwrap_or(false);
            let state = match result {
                Ok(_) => {
                    // Clean up the downloaded installer if the application is not quitting
                    // (e.g. macOS where DMG is opened). On Windows/Linux where the app quits,
                    // msiexec owns the file during launch so cleanup is deferred.
                    if !quit_after {
                        if let Err(e) = std::fs::remove_file(&path) {
                            tracing::warn!(path = %path.display(), error = %e, "Failed to remove downloaded installer");
                        }
                    }
                    UpdateUi::Installed(version)
                }
                Err(e) => UpdateUi::Error(e.to_string()),
            };
            *shared.lock().unwrap_or_else(|e| e.into_inner()) = state;
            ctx.request_repaint();

            let _ = quit_after;
        });
    }

    /// A quiet hint in the top bar when a newer release is known.
    ///
    /// A check that failed, is still running, or found nothing shows nothing:
    /// the startup check must not nag. A click opens Settings and asks it to
    /// scroll to the Updates section — no modal, no download, no install.
    /// Drawn last in the menu bar, so the right-to-left layout puts it at the
    /// bar's right edge, clear of the menus for any window width.
    pub(crate) fn draw_update_hint(&mut self, ui: &mut egui::Ui) {
        let UpdateUi::Available(info) = self.update_ui_snapshot() else {
            return;
        };
        // A skipped version stays quiet until a newer release appears. The
        // Settings section still offers it, so the skip is not a dead end.
        if self.update_skipped_version.as_deref() == Some(info.version.as_str()) {
            return;
        }
        let colors = theme::StatusColors::for_ui(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = self.tr_fmt("update_hint_top_bar", std::slice::from_ref(&info.version));
            let hover = self.tr_fmt("update_available", std::slice::from_ref(&info.version));
            let response = ui
                .add(
                    egui::Button::new(egui::RichText::new(label).color(colors.warning))
                        .frame(false)
                        // A prerelease tag is long: in a narrow window it must be
                        // cut at the menus, not drawn over them.
                        .truncate(),
                )
                .on_hover_text(hover);
            if response.clicked() {
                self.view = AppView::Settings;
                self.settings_scroll_updates = true;
                // Updates lives in the Advanced group, which starts folded:
                // without this the click lands on a page that has no Updates
                // section to scroll to.
                self.settings_groups.set_open(SettingsGroup::Advanced, true);
            }
        });
    }

    /// Render the auto-update section below the recording controls.
    pub(crate) fn draw_update_status(&mut self, ui: &mut egui::Ui) {
        let colors = theme::StatusColors::for_ui(ui);
        match self.update_ui_snapshot() {
            UpdateUi::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.tr("update_checking"));
                });
            }
            UpdateUi::UpToDate => {
                ui.colored_label(colors.success, self.tr("update_up_to_date"));
            }
            UpdateUi::Available(info) => {
                ui.colored_label(
                    colors.warning,
                    self.tr_fmt("update_available", std::slice::from_ref(&info.version)),
                );
                if let Some(asset) = &info.asset {
                    ui.label(self.tr_fmt("update_asset_size", &[format_bytes(asset.size)]));
                }
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, self.tr("update_download_install")).clicked() {
                        self.update_download_clicked = true;
                    }
                    ui.hyperlink_to(self.tr("update_release_notes"), &info.html_url);
                });
                // Skipping silences the top bar; the download button stays so
                // the user can still take the release. The undo lives here as
                // well, because a skipped version has no other way back.
                if self.update_skipped_version.as_deref() == Some(info.version.as_str()) {
                    ui.label(self.tr_fmt(
                        "update_version_skipped",
                        std::slice::from_ref(&info.version),
                    ));
                    if theme::accent_button(ui, self.tr("update_show_skipped_version")).clicked() {
                        self.update_skipped_version = None;
                    }
                } else if theme::accent_button(ui, self.tr("update_skip_version")).clicked() {
                    self.update_skipped_version = Some(info.version.clone());
                }
            }
            UpdateUi::Downloading { name, version } => {
                ui.label(self.tr_fmt("update_downloading", &[name]));
                ui.label(self.tr_fmt("updates_new_version", &[version]));
                let downloaded = self.download_progress.load(Ordering::Relaxed);
                let fraction = if self.download_total > 0 {
                    (downloaded as f32 / self.download_total as f32).min(1.0)
                } else {
                    0.0
                };
                let downloaded_mb = downloaded as f64 / (1024.0 * 1024.0);
                let total_mb = self.download_total as f64 / (1024.0 * 1024.0);
                ui.add(
                    egui::ProgressBar::new(fraction)
                        .text(format!("{downloaded_mb:.1} / {total_mb:.1} MB")),
                );
                ui.ctx().request_repaint();
            }
            UpdateUi::Downloaded { version, .. } => {
                ui.colored_label(colors.success, self.tr("update_downloaded").to_string());
                ui.label(self.tr_fmt("updates_new_version", &[version]));
                // The installer replaces the running files and the app quits,
                // so a live take would be cut off: the button waits and says
                // why, and a click that arrives anyway is dropped by
                // `take_update_install_request`.
                if self.update_install_blocked() {
                    ui.add_enabled(false, egui::Button::new(self.tr("update_install")));
                    ui.small(self.tr("update_install_blocked"));
                } else if theme::accent_button(ui, self.tr("update_install")).clicked() {
                    self.update_install_clicked = true;
                }
            }
            UpdateUi::Installing(version) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.tr("update_installing"));
                });
                ui.label(self.tr_fmt("updates_new_version", &[version]));
            }
            UpdateUi::Installed(version) => {
                ui.colored_label(
                    colors.success,
                    self.tr("update_installed_restart").to_string(),
                );
                ui.label(self.tr_fmt("updates_new_version", &[version]));
                // Closing is handled on the UI thread; egui Context is not
                // thread-safe and must never be used by the installer worker.
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            UpdateUi::CheckFailed(error) => {
                ui.colored_label(colors.error, self.update_check_error_text(&error));
            }
            UpdateUi::Error(err) => {
                ui.colored_label(colors.error, self.tr_fmt("update_error", &[err]));
            }
            UpdateUi::Idle => {}
        }
    }

    /// The sentence a failed check deserves, in the user's language.
    ///
    /// The updater separates the three cases it can tell apart; the HTTP
    /// status only appears when GitHub actually answered with one, and the
    /// rate limit names when the quota frees again instead of the code.
    fn update_check_error_text(&self, error: &rivulet_updater::CheckError) -> String {
        use rivulet_updater::CheckError;
        match error {
            CheckError::RateLimited {
                reset_unix: Some(reset),
            } => self.tr_fmt(
                "update_error_rate_limited_at",
                &[Self::crash_upload_time(*reset)],
            ),
            CheckError::RateLimited { reset_unix: None } => {
                self.tr("update_error_rate_limited").to_owned()
            }
            CheckError::Offline => self.tr("update_error_offline").to_owned(),
            CheckError::Server {
                status: Some(status),
            } => self.tr_fmt("update_error_server", &[status.to_string()]),
            CheckError::Server { status: None } => {
                self.tr("update_error_server_unreadable").to_owned()
            }
        }
    }

    /// Render one remappable hotkey row: a key ComboBox + three modifier
    /// toggles. Any change is written straight back into `self.hotkeys` and
    /// flagged for global re-registration.
    pub(crate) fn draw_hotkey_rebind_row(&mut self, ui: &mut egui::Ui, action: &str) {
        let keys = [
            egui::Key::F1,
            egui::Key::F2,
            egui::Key::F3,
            egui::Key::F4,
            egui::Key::F5,
            egui::Key::F6,
            egui::Key::F7,
            egui::Key::F8,
            egui::Key::F9,
            egui::Key::F10,
            egui::Key::F11,
            egui::Key::F12,
            egui::Key::Num0,
            egui::Key::Num1,
            egui::Key::Space,
        ];
        let bound = self.hotkeys.binding_for_action(action);
        let mut binding = bound.unwrap_or_default();
        let mut changed = false;
        let action_label = self.tr(&format!("hotkey_{action}")).to_owned();
        let action_hint = match action {
            "monitor_toggle" => Some(self.tr("hotkey_monitor_toggle_hint").to_owned()),
            "monitor_cycle" => Some(self.tr("hotkey_monitor_cycle_hint").to_owned()),
            _ => None,
        };
        let unbound_label = self.tr("hotkey_unbound").to_owned();
        ui.horizontal(|ui| {
            let label = ui.label(action_label);
            if let Some(hint) = action_hint {
                label.on_hover_text(hint);
            }
            egui::ComboBox::from_id_salt(format!("hotkey_key_{action}"))
                .selected_text(if bound.is_some() {
                    key_name(binding.key).to_owned()
                } else {
                    unbound_label.clone()
                })
                .show_ui(ui, |ui| {
                    for key in keys {
                        if ui
                            .selectable_label(bound.is_some() && binding.key == key, key_name(key))
                            .clicked()
                        {
                            binding.key = key;
                            changed = true;
                        }
                    }
                });
            if ui.selectable_label(binding.ctrl, "Ctrl").clicked() {
                binding.ctrl = !binding.ctrl;
                changed = true;
            }
            if ui.selectable_label(binding.alt, "Alt").clicked() {
                binding.alt = !binding.alt;
                changed = true;
            }
            if ui.selectable_label(binding.shift, "Shift").clicked() {
                binding.shift = !binding.shift;
                changed = true;
            }
            let shown = if bound.is_some() || changed {
                binding.label()
            } else {
                unbound_label
            };
            ui.label(egui::RichText::new(shown).weak());
        });
        if changed {
            self.hotkeys.set_binding_for_action(action, binding);
            self.global_hotkeys_dirty = true;
        }
    }

    /// Draw the header of a Settings group and report whether its body should
    /// be drawn this frame. The folding state lives in the persisted
    /// [`SettingsGroupState`], so it survives view switches and restarts;
    /// egui's own collapsing state only mirrors it. While the Settings filter is
    /// active (`force_open`) every visible group stays open, and clicks do not
    /// overwrite the folded state the user chose.
    pub(crate) fn settings_group_open(
        &mut self,
        ui: &mut egui::Ui,
        group: SettingsGroup,
        force_open: bool,
    ) -> bool {
        let mut open = force_open || self.settings_groups.is_open(group);
        let title = self.tr(group.label_key()).to_string();
        let response = egui::CollapsingHeader::new(egui::RichText::new(title).strong())
            .id_salt(group.label_key())
            .open(Some(open))
            .show(ui, |_ui| {});
        if !force_open {
            if response.header_response.clicked() {
                open = !open;
            }
            self.settings_groups.set_open(group, open);
        }
        open
    }

    /// Draw the filter field above the Settings groups, report how many groups
    /// it keeps visible, and return the normalized query (`None` while the field
    /// is blank).
    pub(crate) fn draw_settings_filter(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let hint = self.tr("settings_search_hint");
        let clear = self.tr("settings_search_clear");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.settings_filter)
                    .hint_text(hint)
                    .desired_width(220.0),
            );
            if !self.settings_filter.is_empty() && theme::accent_button(ui, clear).clicked() {
                self.settings_filter.clear();
            }
        });

        let query = settings_filter_query(&self.settings_filter)?;
        let groups = SETTINGS_GROUPS
            .iter()
            .filter(|group| settings_group_hits(&query, **group))
            .count();
        if groups == 0 {
            let shown = self.settings_filter.trim().to_owned();
            ui.label(self.tr_fmt("settings_search_no_results", &[shown]));
        } else {
            ui.small(self.tr_fmt("settings_search_matches", &[groups.to_string()]));
        }
        Some(query)
    }

    /// Draw a Settings section header. While the filter is active and this
    /// section's title matches it, the header is framed in the accent color so
    /// the hit stands out inside a group that stayed visible.
    pub(crate) fn settings_section_header(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        label: &str,
    ) -> egui::Response {
        ui.separator();
        let matched = settings_filter_query(&self.settings_filter)
            .is_some_and(|query| settings_section_hits(&query, key));
        let text = egui::RichText::new(label).strong();
        if matched {
            let accent = theme::ThemePalette::for_ui(ui).accent;
            egui::Frame::default()
                .fill(accent.gamma_multiply(0.15))
                .stroke(egui::Stroke::new(1.0, accent))
                .inner_margin(egui::Margin::symmetric(6, 2))
                .corner_radius(egui::CornerRadius::same(4))
                .show(ui, |ui| ui.label(text))
                .inner
        } else {
            ui.label(text)
        }
    }

    /// Ask for a crash report on the next frame.
    ///
    /// Both entry points — the Settings button and the *Crash reports* menu —
    /// go through this, so neither can forget to reset the previous run's
    /// output: a press that produced nothing must not keep showing the last
    /// report as if it were new.
    pub(crate) fn request_crash_report(&mut self) {
        self.crash_report_pending = true;
        self.crash_report_status = None;
        self.crash_report_text = None;
        self.crash_report_url = None;
        self.crash_report_open_browser = true;
    }

    /// Handle the Settings "Apply" action for the Discord client id: validate
    /// the format immediately and only mark the adapter for rebuild when the
    /// value is a plausible snowflake (or empty, which keeps the adapter off).
    /// An invalid id shows a warning instead of silently misconfiguring.
    pub(crate) fn apply_discord_client_id(&mut self) {
        match rivulet_core::discord::validate_client_id(self.discord_presence_client_id.trim()) {
            Ok(()) => {
                self.discord_client_id_warning = None;
                self.discord_client_id_dirty = true;
            }
            Err(error) => {
                self.discord_client_id_warning = Some(error);
            }
        }
    }

    /// Validate the current SET_ACTIVITY payload (status + configured art
    /// asset key) against Discord's rules and remember the first violation so
    /// Settings can warn immediately on Apply — instead of Discord silently
    /// dropping an overlong status or an implausible artwork key. Called on
    /// every presence Apply; the client id check stays separate.
    pub(crate) fn apply_discord_payload_validation(&mut self) {
        let status = self.current_presence_status();
        let issues = rivulet_core::discord::validate_set_activity_payload(
            &status,
            Some(self.discord_presence_large_image.trim()),
        );
        self.discord_payload_warning = issues.into_iter().next();
    }

    /// Human-readable, localized label for a mapped MIDI action (shown in the
    /// Settings binding list).
    pub(crate) fn midi_action_label(&self, action: &rivulet_core::MidiAction) -> String {
        match action {
            rivulet_core::MidiAction::SwitchScene(id) => {
                let name = self
                    .scenes
                    .get(*id)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| self.tr("midi_scene_none").to_owned());
                format!("{} · {}", self.tr("midi_action_scene"), name)
            }
            rivulet_core::MidiAction::ToggleRecord => self.tr("midi_action_record").to_owned(),
            rivulet_core::MidiAction::ToggleStream => self.tr("midi_action_stream").to_owned(),
            rivulet_core::MidiAction::ToggleMute => self.tr("midi_action_mute").to_owned(),
            rivulet_core::MidiAction::SetMasterVolume => self.tr("midi_action_volume").to_owned(),
            rivulet_core::MidiAction::ToggleChromaKey => self.tr("midi_action_chroma").to_owned(),
        }
    }

    /// Open the companion page in the default browser (loopback always works
    /// on the machine itself).
    pub(crate) fn open_remote_companion_page(&self) {
        if let Some(url) = &self.remote_companion_url {
            let _ = open::that(url);
        }
    }

    /// Mirror the persisted telemetry opt-in into the runtime collector and
    /// report the once-per-session Startup event when opted in. Called after
    /// restore in `new()` and whenever the Settings toggle changes.
    pub(crate) fn apply_telemetry_policy(&mut self) {
        self.telemetry.set_enabled(self.telemetry_enabled);
        if self.telemetry_enabled && !self.telemetry_startup_reported {
            self.telemetry_startup_reported = true;
            self.telemetry.record(rivulet_core::TelemetryEvent::Startup);
        }
    }

    /// Rescan the install root and update the discovered/broken lists.
    /// Missing root is not an error: it simply yields no plugins.
    pub(crate) fn rescan_plugins(&mut self) {
        let root = Self::plugin_install_root();
        let (found, broken) = rivulet_core::scan_install_root(&root);
        self.plugins_discovered = found;
        self.plugins_broken = broken;
    }

    /// The review state of one discovered plugin for the UI list.
    pub(crate) fn plugin_review_state(
        &self,
        plugin: &rivulet_core::DiscoveredPlugin,
    ) -> PluginReviewState {
        let record = self.plugin_approvals.record(plugin.id());
        if record.is_none() || record.is_some_and(|r| !r.enabled) {
            if self
                .plugin_approvals
                .fully_decided(plugin.id(), plugin.capabilities())
            {
                PluginReviewState::Disabled
            } else {
                PluginReviewState::Pending
            }
        } else {
            PluginReviewState::Enabled
        }
    }

    /// Open the permission-review dialog for a plugin (seeding the working
    /// copy from the persisted decisions).
    pub(crate) fn open_plugin_review(&mut self, plugin_id: &str) {
        self.plugin_load_error = None;
        self.plugin_review_draft.clear();
        if let Some(plugin) = self.plugins_discovered.iter().find(|p| p.id() == plugin_id) {
            for cap in plugin.capabilities().requested() {
                let approved = self
                    .plugin_approvals
                    .record(plugin_id)
                    .and_then(|r| r.capabilities.get(cap))
                    .is_some_and(|d| *d == rivulet_core::CapabilityDecision::Approved);
                self.plugin_review_draft.insert((*cap).to_owned(), approved);
            }
        }
        self.plugin_review_open = Some(plugin_id.to_owned());
    }

    /// Apply the dialog's working copy to the persisted approval store.
    pub(crate) fn apply_plugin_review(&mut self) {
        let Some(plugin_id) = self.plugin_review_open.clone() else {
            return;
        };
        // Deny everything not explicitly approved (default denial, RFC §6.1).
        let approved: Vec<String> = self
            .plugin_review_draft
            .iter()
            .filter(|(_, &ok)| ok)
            .map(|(cap, _)| cap.clone())
            .collect();
        for cap in self.plugin_review_draft.keys() {
            self.plugin_approvals.deny(&plugin_id, cap);
        }
        for cap in &approved {
            self.plugin_approvals.approve(&plugin_id, cap);
        }
        // Enabling a plugin is only valid when every requested capability
        // has a decision; otherwise the enable flag is reset conservatively.
        if let Some(plugin) = self.plugins_discovered.iter().find(|p| p.id() == plugin_id) {
            if self
                .plugin_approvals
                .fully_decided(plugin.id(), plugin.capabilities())
            {
                // Keep the previous enabled choice if it was already valid.
            } else {
                self.plugin_approvals.set_enabled(&plugin_id, false);
            }
        }
        self.plugin_review_open = None;
        self.plugin_review_draft.clear();
    }

    /// Toggle the enabled flag of a fully-decided plugin.
    pub(crate) fn set_plugin_enabled(&mut self, plugin_id: &str, enabled: bool) {
        if let Some(plugin) = self.plugins_discovered.iter().find(|p| p.id() == plugin_id) {
            if self
                .plugin_approvals
                .fully_decided(plugin.id(), plugin.capabilities())
            {
                self.plugin_approvals.set_enabled(plugin_id, enabled);
            }
        }
    }

    /// Draw the Settings → Plugins section (list + review dialog). Returns
    /// after drawing; the dialog is rendered on top of the settings view.
    pub(crate) fn draw_plugins_section(&mut self, ui: &mut egui::Ui) {
        let colors = theme::StatusColors::for_ui(ui);
        self.settings_section_header(ui, "plugins_section", self.tr("plugins_section"));
        if theme::accent_button(ui, self.tr("plugins_scan")).clicked() {
            self.rescan_plugins();
        }
        ui.small(self.tr("plugins_install_root_hint"));

        if self.plugins_discovered.is_empty() {
            ui.label(self.tr("plugins_none"));
        }
        for plugin in self.plugins_discovered.clone() {
            let state = self.plugin_review_state(&plugin);
            let caps = plugin.capabilities();
            ui.horizontal(|ui| {
                let state_text = match state {
                    PluginReviewState::Enabled => self.tr("plugins_status_enabled"),
                    PluginReviewState::Disabled => self.tr("plugins_status_disabled"),
                    PluginReviewState::Pending => self.tr("plugins_status_pending"),
                };
                let state_color = match state {
                    PluginReviewState::Enabled => colors.success,
                    PluginReviewState::Disabled => colors.warning,
                    PluginReviewState::Pending => colors.info,
                };
                ui.label(
                    egui::RichText::new(format!("{} v{}", plugin.name(), plugin.version()))
                        .strong(),
                );
                ui.label(format!("— {}", state_text));
                ui.colored_label(state_color, "●");
            });
            ui.indent(plugin.id(), |ui| {
                egui::Grid::new(format!("plugin_details_{}", plugin.id()))
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label(self.tr("plugins_type"));
                        ui.label(plugin.manifest.plugin.type_info.kind.as_str());
                        ui.end_row();
                        ui.label(self.tr("plugins_publisher"));
                        if plugin.manifest.plugin.author.is_empty() {
                            ui.label("—");
                        } else {
                            ui.label(&plugin.manifest.plugin.author);
                        }
                        ui.end_row();
                        ui.label(self.tr("plugins_api"));
                        ui.label(format!(">= {}", plugin.manifest.plugin.api_version.min));
                        ui.end_row();
                        ui.label(self.tr("plugins_sandbox"));
                        ui.label(self.tr("plugins_sandbox_wasm"));
                        ui.end_row();
                    });
                let caps_label = if caps.requested().is_empty() {
                    self.tr("plugins_dialog_denied_note").to_owned()
                } else {
                    caps.requested().join(", ")
                };
                ui.label(caps_label);
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, self.tr("plugins_review")).clicked() {
                        self.open_plugin_review(plugin.id());
                    }
                    let review_done = self
                        .plugin_approvals
                        .fully_decided(plugin.id(), plugin.capabilities());
                    let enabled_now = self
                        .plugin_approvals
                        .record(plugin.id())
                        .is_some_and(|r| r.enabled);
                    if !review_done {
                        ui.small(self.tr("plugins_enable_blocked_hint"));
                    } else if enabled_now
                        && theme::accent_button(ui, self.tr("plugins_disable")).clicked()
                    {
                        self.set_plugin_enabled(plugin.id(), false);
                    } else if !enabled_now
                        && theme::accent_button(ui, self.tr("plugins_enable")).clicked()
                    {
                        self.set_plugin_enabled(plugin.id(), true);
                    }
                    if theme::accent_button(ui, self.tr("plugins_forget")).clicked() {
                        self.plugin_approvals.forget(plugin.id());
                    }
                });
                if let Some(err) = &self.plugin_load_error {
                    ui.colored_label(colors.error, format!("{}: {err}", plugin.id()));
                }
            });
        }
        if !self.plugins_broken.is_empty() {
            ui.label(egui::RichText::new(self.tr("plugins_broken")).weak());
            for entry in &self.plugins_broken {
                ui.small(format!("⚠ {entry}"));
            }
        }
    }

    /// Draw the permission-review dialog (RFC §6.2) for the plugin currently
    /// open. Every requested capability shows its sensitive note (RFC §6.3)
    /// and an Approve/Deny choice; the working copy lands in the store on
    /// Done. While the dialog is open the store is untouched.
    pub(crate) fn draw_plugin_review_dialog(&mut self, ctx: &egui::Context) {
        let Some(plugin_id) = self.plugin_review_open.clone() else {
            return;
        };
        let Some(plugin) = self
            .plugins_discovered
            .iter()
            .find(|p| p.id() == plugin_id)
            .cloned()
        else {
            self.plugin_review_open = None;
            return;
        };
        let title = format!("{} — {}", self.tr("plugins_dialog_title"), plugin.name());
        let mut done = false;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "{} v{}",
                    plugin.name(),
                    plugin.manifest.plugin.version
                ));
                ui.label(self.tr("plugins_dialog_requests"));
                let caps = plugin.capabilities();
                if caps.requested().is_empty() {
                    ui.label(self.tr("plugins_none"));
                }
                for cap in caps.requested() {
                    let sensitive = matches!(cap, "secrets" | "capture" | "chat");
                    ui.horizontal(|ui| {
                        let approved = self.plugin_review_draft.get(cap).copied().unwrap_or(false);
                        ui.label(cap);
                        if ui
                            .selectable_label(approved, self.tr("plugins_dialog_approve"))
                            .clicked()
                        {
                            self.plugin_review_draft.insert((*cap).to_owned(), true);
                        }
                        if ui
                            .selectable_label(!approved, self.tr("plugins_dialog_deny"))
                            .clicked()
                        {
                            self.plugin_review_draft.insert((*cap).to_owned(), false);
                        }
                        if sensitive {
                            ui.small(format!("({})", self.tr("plugins_dialog_sensitive")));
                        }
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, self.tr("plugins_dialog_approve_all")).clicked() {
                        for cap in caps.requested() {
                            let sensitive = matches!(cap, "secrets" | "capture" | "chat");
                            self.plugin_review_draft
                                .insert((*cap).to_owned(), !sensitive);
                        }
                    }
                    if theme::accent_button(ui, self.tr("plugins_dialog_deny_all")).clicked() {
                        for cap in caps.requested() {
                            self.plugin_review_draft.insert((*cap).to_owned(), false);
                        }
                    }
                    if theme::accent_button(ui, self.tr("plugins_dialog_done")).clicked() {
                        done = true;
                    }
                });
                ui.small(self.tr("plugins_dialog_denied_note"));
            });
        if done {
            self.apply_plugin_review();
        }
    }

    /// Mirror the persisted alert-ingestion toggle into the runtime queue.
    /// Turning it off discards any pending entries (like telemetry: disabling
    /// clears what was queued). The queue is purely local — nothing is ever
    /// transmitted, so the default is on.
    pub(crate) fn apply_alerts_policy(&mut self) {
        if !self.alert_ingest_enabled {
            self.alert_ingest.drain();
        }
        self.alert_ingest.set_enabled(self.alert_ingest_enabled);
    }

    /// Mirror the persisted EventSub settings into the running worker: start
    /// when enabled and all credentials are filled, restart when the client
    /// ID, token or broadcaster changed, stop otherwise. Missing credentials
    /// never dial out (the worker stays off), matching the webhook receiver's
    /// "empty disables" semantics. Called once per frame, cheap when nothing
    /// changed. Connection failures are asynchronous (counters + `connected()`),
    /// so no error is raised here.
    /// Localized label for one raid alert direction (settings ComboBox and
    /// selected text).
    pub(crate) fn raid_direction_label(
        &self,
        direction: rivulet_core::RaidAlertDirection,
    ) -> String {
        match direction {
            rivulet_core::RaidAlertDirection::Out => self.tr("alert_raid_direction_out").to_owned(),
            rivulet_core::RaidAlertDirection::In => self.tr("alert_raid_direction_in").to_owned(),
            rivulet_core::RaidAlertDirection::Both => {
                self.tr("alert_raid_direction_both").to_owned()
            }
        }
    }

    /// Minimum time between automatic update checks.
    ///
    /// The check needs no token, so it shares GitHub's unauthenticated rate
    /// limit, which is counted per IP. A user who restarts the app often would
    /// spend one request per launch; six hours keeps the hint fresh without
    /// that. The Settings button ignores this window.
    const UPDATE_CHECK_MIN_INTERVAL_SECS: u64 = 6 * 60 * 60;

    /// Whether the startup check is due, given the stored time of the last one.
    ///
    /// A missing time (first launch, or a blob written before this field) and a
    /// time in the future both check: a clock that moved back must not pin the
    /// app to an old check forever.
    pub(crate) fn startup_update_check_due(&self, now_unix: u64) -> bool {
        self.update_last_checked_unix == 0
            || self.update_last_checked_unix > now_unix
            || now_unix - self.update_last_checked_unix >= Self::UPDATE_CHECK_MIN_INTERVAL_SECS
    }

    /// Handle the queued update actions (check / download / install).
    pub(crate) fn handle_update_actions(&mut self, ctx: egui::Context) {
        // The worker hands its answer over: only this thread may write the
        // persisted fields.
        let handoff = self
            .update_handoff
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(handoff) = handoff {
            self.update_etag = handoff.etag;
            self.update_available = handoff.available;
        }
        let busy = matches!(
            self.update_ui_snapshot(),
            UpdateUi::Checking | UpdateUi::Downloading { .. } | UpdateUi::Installing(_)
        );

        if !self.update_auto_checked && !busy {
            self.update_auto_checked = true;
            let now = now_unix();
            if self.startup_update_check_due(now) {
                self.update_last_checked_unix = now;
                self.spawn_update_check(ctx.clone());
            }
        }
        if self.update_check_clicked && !busy {
            self.update_check_clicked = false;
            // An explicit check ignores the window and restarts it, so the next
            // launch right after it does not spend another request.
            self.update_last_checked_unix = now_unix();
            self.spawn_update_check(ctx.clone());
        }
        if self.update_download_clicked && !busy {
            self.update_download_clicked = false;
            if let UpdateUi::Available(info) = self.update_ui_snapshot() {
                if let Some(asset) = info.asset {
                    self.spawn_update_download(ctx.clone(), asset, info.tag, info.version);
                }
            }
        }
        let install = if busy {
            None
        } else {
            self.take_update_install_request()
        };
        if let Some((path, version)) = install {
            self.spawn_update_install(ctx, path, version);
        }
    }

    /// The downloaded update the `Install & Restart` button asked to start.
    ///
    /// `None` while a recording or a stream runs: the installer replaces the
    /// running files and the app quits, so the click is dropped instead of
    /// queued. It is consumed either way, so an install does not start by
    /// itself when the session ends; the user clicks again. Free of side
    /// effects, so a test can prove both answers without starting a thread.
    pub(crate) fn take_update_install_request(&mut self) -> Option<(std::path::PathBuf, String)> {
        if !std::mem::take(&mut self.update_install_clicked) {
            return None;
        }
        if self.update_install_blocked() {
            return None;
        }
        match self.update_ui_snapshot() {
            UpdateUi::Downloaded { path, version } => Some((path, version)),
            _ => None,
        }
    }

    /// Draws the settings view. Moved verbatim out of `update()`
    /// so the view owns its body; the state stays on `RivuletApp`.
    pub(crate) fn draw_settings_view(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        // Spend the hint's scroll request here, not at the Updates header: a
        // folded group or an active filter may never reach that header, and a
        // request that survives the frame would fire on a later visit.
        let scroll_to_updates = std::mem::take(&mut self.settings_scroll_updates);
        // Filter over the four groups: matching groups open
        // and highlight their sections, non-matching groups
        // vanish from the page.
        let settings_query = self.draw_settings_filter(ui);

        // Plugin permission-review dialog (drawn on top of
        // the settings view while a review is open).
        self.draw_plugin_review_dialog(ui.ctx());
        let recording_visible = match &settings_query {
            Some(query) => settings_group_hits(query, SettingsGroup::Recording),
            None => true,
        };
        if recording_visible
            && self.settings_group_open(ui, SettingsGroup::Recording, settings_query.is_some())
        {
            // Settings: NDI output — LAN monitor feed published
            // next to a recording/streaming session (M5 #77).
            let ndi_section = self.tr("ndi_section");
            let ndi_enable = self.tr("ndi_enable");
            let ndi_name = self.tr("ndi_name");
            let ndi_group = self.tr("ndi_group");
            let ndi_hint = self.tr("ndi_hint");
            let ndi_plugin_missing = self.tr("ndi_plugin_missing");
            self.settings_section_header(ui, "ndi_section", ndi_section);
            let ndi_colors = theme::StatusColors::for_ui(ui);
            if ui
                .checkbox(&mut self.ndi_output_enabled, ndi_enable)
                .changed()
            {
                self.apply_ndi_output();
            }
            ui.horizontal(|ui| {
                ui.label(ndi_name);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.ndi_output_name)
                            .hint_text("Rivulet")
                            .desired_width(180.0),
                    )
                    .changed()
                {
                    self.apply_ndi_output();
                }
            });
            ui.horizontal(|ui| {
                ui.label(ndi_group);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.ndi_output_group).desired_width(180.0),
                    )
                    .changed()
                {
                    self.apply_ndi_output();
                }
            });
            ui.small(ndi_hint);
            if let Some(warning) = &self.ndi_warning {
                ui.colored_label(ndi_colors.error, warning);
            }
            if self.ndi_output_enabled
                && !rivulet_core::NdiOutput::new(self.ndi_output_name.trim(), true)
                    .plugin_available()
            {
                ui.colored_label(ndi_colors.warning, ndi_plugin_missing);
            }

            // Settings: hotkeys (per-action rebinding). In-app bindings
            // apply while the app is focused on every platform; on Windows
            // the bindings are additionally registered at the OS level so
            // they keep working while the app is unfocused (see
            // `reconcile_global_hotkeys`). See docs/hotkeys.md for the
            // exact platform matrix.
            let hotkeys_section = self.tr("hotkeys_section");
            let hotkeys_hint = self.tr("hotkeys_hint");
            let modifier_ctrl = self.tr("modifier_ctrl");
            let modifier_alt = self.tr("modifier_alt");
            let modifier_shift = self.tr("modifier_shift");
            self.settings_section_header(ui, "hotkeys_section", hotkeys_section);
            for action in [
                "record",
                "pause",
                "mute",
                "save_replay",
                "delete_source",
                "monitor_toggle",
                "monitor_cycle",
            ] {
                self.draw_hotkey_rebind_row(ui, action);
            }
            ui.small(hotkeys_hint);
        }
        let streaming_visible = match &settings_query {
            Some(query) => settings_group_hits(query, SettingsGroup::Streaming),
            None => true,
        };
        if streaming_visible
            && self.settings_group_open(ui, SettingsGroup::Streaming, settings_query.is_some())
        {
            // Settings: OBS WebSocket remote control (Stream Deck /
            // TouchPortal). Serves the obs-websocket v5 (JSON) protocol on
            // 127.0.0.1 so ecosystem tools can switch scenes and control
            // recording/streaming (see docs/obs-websocket.md).
            let obs_ws_section = self.tr("obs_ws_section");
            let obs_ws_enable = self.tr("obs_ws_enable");
            let obs_ws_port = self.tr("obs_ws_port");
            let obs_ws_password = self.tr("obs_ws_password");
            let obs_ws_password_hint = self.tr("obs_ws_password_hint");
            let obs_ws_hint = self.tr("obs_ws_hint");
            self.settings_section_header(ui, "obs_ws_section", obs_ws_section);
            let was_enabled = self.obs_ws_enabled;
            ui.checkbox(&mut self.obs_ws_enabled, obs_ws_enable);
            let mut port_dirty = false;
            let old_port = self.obs_ws_port;
            ui.horizontal(|ui| {
                ui.label(obs_ws_port);
                port_dirty = ui
                    .add(
                        egui::DragValue::new(&mut self.obs_ws_port)
                            .range(1..=65535)
                            .speed(1),
                    )
                    .changed();
            });
            let mut password_dirty = false;
            let old_password = self.obs_ws_password.clone();
            ui.horizontal(|ui| {
                ui.label(obs_ws_password);
                password_dirty = ui
                    .add(egui::TextEdit::singleline(&mut self.obs_ws_password).password(true))
                    .changed();
            });
            ui.small(obs_ws_password_hint);
            if (port_dirty && old_port != self.obs_ws_port)
                || (password_dirty && old_password != self.obs_ws_password)
            {
                self.obs_ws_restart = true;
            }
            if let Some(status) = &self.obs_ws_status {
                ui.colored_label(
                    if self.obs_ws_enabled {
                        colors.success
                    } else {
                        colors.warning
                    },
                    status,
                );
            }
            if !self.obs_ws_enabled && was_enabled {
                self.obs_ws_status = Some(self.tr("obs_ws_stopped").to_owned());
            }
            ui.small(obs_ws_hint);

            // Settings: Mobile & HTTP remote companion (M6). Serves a
            // phone/browser page on the LAN that switches scenes and
            // controls recording/streaming through the authenticated
            // obs-websocket server above (see docs/remote-companion.md).
            let companion_section = self.tr("remote_companion_section");
            let companion_enable = self.tr("remote_companion_enable");
            let companion_port = self.tr("remote_companion_port");
            let companion_bind_lan = self.tr("remote_companion_bind_lan");
            let companion_bind_lan_hint = self.tr("remote_companion_bind_lan_hint");
            let companion_allow_stream_control = self.tr("remote_companion_allow_stream_control");
            let companion_allow_stream_control_hint =
                self.tr("remote_companion_allow_stream_control_hint");
            let companion_open_page = self.tr("remote_companion_open_page");
            self.settings_section_header(ui, "remote_companion_section", companion_section);
            let was_companion_enabled = self.remote_companion_enabled;
            let was_bind_lan = self.remote_companion_bind_lan;
            ui.checkbox(&mut self.remote_companion_enabled, companion_enable);
            let mut companion_port_dirty = false;
            let old_companion_port = self.remote_companion_port;
            ui.horizontal(|ui| {
                ui.label(companion_port);
                companion_port_dirty = ui
                    .add(
                        egui::DragValue::new(&mut self.remote_companion_port)
                            .range(1..=65535)
                            .speed(1),
                    )
                    .changed();
            });
            ui.checkbox(&mut self.remote_companion_bind_lan, companion_bind_lan);
            ui.small(companion_bind_lan_hint);
            // Widening the obs bind or serving the page from a new
            // port requires the obs server (and page) to restart.
            if companion_port_dirty && old_companion_port != self.remote_companion_port {
                self.obs_ws_restart = true;
            }
            if was_companion_enabled != self.remote_companion_enabled
                || was_bind_lan != self.remote_companion_bind_lan
            {
                self.obs_ws_restart = true;
            }
            if self.remote_companion_bind_lan {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.remote_allow_stream_control,
                        companion_allow_stream_control,
                    );
                    ui.small(companion_allow_stream_control_hint);
                });
            }
            if let Some(status) = &self.remote_companion_status {
                ui.colored_label(
                    if self.remote_companion_enabled && self.obs_ws_enabled {
                        colors.success
                    } else {
                        colors.warning
                    },
                    status,
                );
            }
            if (self.remote_companion_enabled && !was_companion_enabled)
                || (!self.remote_companion_enabled && was_companion_enabled)
            {
                // Flip the status line immediately on the toggle so
                // the section does not show a stale message.
                self.remote_companion_status = if self.remote_companion_enabled {
                    Some(self.tr("remote_companion_starting").to_owned())
                } else {
                    Some(self.tr("remote_companion_stopped").to_owned())
                };
            }
            if self.remote_companion_url.is_some()
                && theme::accent_button(ui, companion_open_page).clicked()
            {
                self.open_remote_companion_page();
            }
            ui.small(self.tr("remote_companion_hint"));
        }
        let signals_visible = match &settings_query {
            Some(query) => settings_group_hits(query, SettingsGroup::Signals),
            None => true,
        };
        if signals_visible
            && self.settings_group_open(ui, SettingsGroup::Signals, settings_query.is_some())
        {
            // Settings: native alert ingestion (follows/subs/
            // donations/raids) surfaced in the chat dock. Purely
            // local, never transmitted; the optional loopback
            // webhook receiver feeds the same queue (see
            // docs/alerts-ingest.md for the honest scope).
            let alert_section = self.tr("alert_section");
            let alert_enable = self.tr("alert_enable");
            let alert_note = self.tr("alert_note");
            self.settings_section_header(ui, "alert_section", alert_section);
            if ui
                .checkbox(&mut self.alert_ingest_enabled, alert_enable)
                .changed()
            {
                self.apply_alerts_policy();
            }
            ui.small(alert_note);

            // Settings: loopback webhook receiver feeding the
            // ingestion queue (Streamlabs donation + Twitch
            // EventSub with HMAC verification; 127.0.0.1 only).
            let receiver_section = self.tr("alert_receiver_section");
            let receiver_enable = self.tr("alert_receiver_enable");
            let receiver_port = self.tr("alert_receiver_port");
            let receiver_secret = self.tr("alert_receiver_secret");
            let receiver_secret_note = self.tr("alert_receiver_secret_note");
            let receiver_note = self.tr("alert_receiver_note");
            self.settings_section_header(ui, "alert_receiver_section", receiver_section);
            if ui
                .checkbox(&mut self.alerts_receiver_enabled, receiver_enable)
                .changed()
            {
                self.alerts_receiver_error = None;
            }
            ui.horizontal(|ui| {
                ui.label(receiver_port);
                ui.add(egui::DragValue::new(&mut self.alerts_receiver_port).range(1..=65535));
            });
            egui::Grid::new("alerts_receiver_secret_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(receiver_secret);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.alerts_twitch_secret)
                            .password(true)
                            .desired_width(220.0),
                    );
                    ui.end_row();
                });
            ui.small(receiver_secret_note);
            ui.small(receiver_note);
            if let Some(err) = &self.alerts_receiver_error {
                let colors = theme::StatusColors::for_ui(ui);
                let msg = err.clone();
                ui.colored_label(
                    colors.warning,
                    self.tr_fmt("alert_receiver_error", std::slice::from_ref(&msg)),
                );
            } else if let Some(rx) = &self.alerts_receiver {
                let addr = rx.addr().to_string();
                ui.small(self.tr_fmt("alert_receiver_running", std::slice::from_ref(&addr)));
            }

            // Settings: outbound Twitch EventSub WebSocket — a
            // native, forwarder-free delivery path that pushes
            // follows/subs/gifts/raids straight into the same
            // ingestion queue (see docs/alerts-ingest.md).
            let eventsub_section = self.tr("alert_eventsub_section");
            let eventsub_enable = self.tr("alert_eventsub_enable");
            let eventsub_client_id = self.tr("alert_eventsub_client_id");
            let eventsub_token = self.tr("alert_eventsub_token");
            let eventsub_broadcaster = self.tr("alert_eventsub_broadcaster");
            let eventsub_raid_direction = self.tr("alert_eventsub_raid_direction");
            let eventsub_note = self.tr("alert_eventsub_note");
            self.settings_section_header(ui, "alert_eventsub_section", eventsub_section);
            if ui
                .checkbox(&mut self.alerts_eventsub_enabled, eventsub_enable)
                .changed()
            {
                self.alerts_eventsub_error = None;
            }
            ui.horizontal(|ui| {
                let colors = theme::StatusColors::for_ui(ui);
                if let Some(eventsub) = &self.alerts_eventsub {
                    if eventsub.connected() {
                        let subs = eventsub.stats().2.to_string();
                        ui.colored_label(
                            colors.success,
                            self.tr_fmt("alert_eventsub_connected", std::slice::from_ref(&subs)),
                        );
                    }
                }
            });
            egui::Grid::new("alerts_eventsub_credentials_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(eventsub_client_id);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.alerts_eventsub_client_id)
                            .password(true)
                            .desired_width(220.0),
                    );
                    ui.end_row();
                    ui.label(eventsub_token);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.alerts_eventsub_token)
                            .password(true)
                            .desired_width(220.0),
                    );
                    ui.end_row();
                    ui.label(eventsub_broadcaster);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.alerts_eventsub_broadcaster_id)
                            .desired_width(220.0),
                    );
                    ui.end_row();
                    // Raid direction: selects which channel.raid
                    // condition the worker subscribes with
                    // (from_/to_, or two subscriptions for both).
                    // Changing it feeds the config comparison in
                    // `apply_alerts_eventsub`, which restarts the
                    // worker so the new subscriptions are created.
                    ui.label(eventsub_raid_direction);
                    // Labels are pre-resolved outside the closure
                    // so the mutable field borrow and the `self.tr`
                    // immutable borrow never overlap.
                    let raid_labels: Vec<(rivulet_core::RaidAlertDirection, String)> =
                        rivulet_core::RaidAlertDirection::all()
                            .iter()
                            .map(|d| (*d, self.raid_direction_label(*d)))
                            .collect();
                    let selected_raid = self.raid_direction_label(self.alerts_raid_direction);
                    egui::ComboBox::from_id_salt("alerts_raid_direction")
                        .selected_text(selected_raid)
                        .show_ui(ui, |ui| {
                            for (direction, label) in &raid_labels {
                                ui.selectable_value(
                                    &mut self.alerts_raid_direction,
                                    *direction,
                                    label.clone(),
                                );
                            }
                        });
                    ui.end_row();
                });
            if let Some(err) = &self.alerts_eventsub_error {
                let colors = theme::StatusColors::for_ui(ui);
                let msg = err.clone();
                ui.colored_label(
                    colors.warning,
                    self.tr_fmt("alert_eventsub_error", std::slice::from_ref(&msg)),
                );
            }
            ui.small(eventsub_note);
        }
        let advanced_visible = match &settings_query {
            Some(query) => settings_group_hits(query, SettingsGroup::Advanced),
            None => true,
        };
        if advanced_visible
            && self.settings_group_open(ui, SettingsGroup::Advanced, settings_query.is_some())
        {
            // Settings: Plugins — discovered bundles, permission
            // review and enable/disable (plugin-system RFC Phase 3).
            self.draw_plugins_section(ui);

            // Settings: MIDI controller mapping (Korg NanoKontrol etc.).
            // Maps MIDI messages (note/CC on a channel) to actions such as
            // scene switches, master volume, and chroma-key toggles.
            let midi_section = self.tr("midi_section");
            let midi_enable = self.tr("midi_enable");
            let midi_device = self.tr("midi_device");
            let midi_no_devices = self.tr("midi_no_devices");
            let midi_hint = self.tr("midi_hint");
            let midi_channel = self.tr("midi_channel");
            let midi_kind = self.tr("midi_kind");
            let midi_number = self.tr("midi_number");
            let midi_action = self.tr("midi_action");
            let midi_remove = self.tr("midi_remove");
            let midi_add = self.tr("midi_add");
            let midi_scene = self.tr("midi_scene");
            self.settings_section_header(ui, "midi_section", midi_section);
            if ui.checkbox(&mut self.midi_enabled, midi_enable).changed() {
                self.midi_dirty = true;
            }
            // Device picker: refresh the list whenever the user opens the
            // dropdown so hot-plugged devices appear.
            ui.horizontal(|ui| {
                ui.label(midi_device);
                if self.midi_devices.is_empty() {
                    self.midi_devices = list_devices();
                }
                if self.midi_devices.is_empty() {
                    ui.weak(midi_no_devices);
                } else {
                    let selected = self
                        .midi_devices
                        .get(self.midi_device_index)
                        .cloned()
                        .unwrap_or_default();
                    let before = self.midi_device_index;
                    egui::ComboBox::from_id_salt("midi_device")
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            for (idx, name) in self.midi_devices.iter().enumerate() {
                                ui.selectable_value(&mut self.midi_device_index, idx, name);
                            }
                        });
                    if self.midi_device_index != before {
                        // Drop the cached list so it is re-enumerated (and
                        // the index re-validated) on the next open.
                        self.midi_devices = Vec::new();
                        self.midi_dirty = true;
                    }
                }
            });
            if let Some(status) = &self.midi_status {
                ui.colored_label(colors.warning, status);
            }
            // Binding list with a remove button per row.
            let mut remove: Option<usize> = None;
            for (idx, binding) in self.midi_mapping.bindings.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} {} · ch {}",
                        binding.kind.label(),
                        binding.number,
                        binding.channel + 1
                    ));
                    ui.label(self.midi_action_label(&binding.action));
                    if ui.small_button(midi_remove).clicked() {
                        remove = Some(idx);
                    }
                });
            }
            if let Some(idx) = remove {
                self.midi_mapping.bindings.remove(idx);
                self.midi_dirty = true;
            }
            // "Add binding" row.
            ui.horizontal(|ui| {
                ui.label(midi_kind);
                for kind in [
                    rivulet_core::MidiKind::NoteOn,
                    rivulet_core::MidiKind::NoteOff,
                    rivulet_core::MidiKind::ControlChange,
                ] {
                    ui.selectable_value(&mut self.midi_new_kind, kind, kind.label());
                }
            });
            ui.horizontal(|ui| {
                ui.label(midi_channel);
                let mut channel_ui = self.midi_new_channel + 1;
                if ui
                    .add(egui::DragValue::new(&mut channel_ui).range(1..=16))
                    .changed()
                {
                    self.midi_new_channel = channel_ui - 1;
                }
                ui.label(midi_number);
                ui.add(egui::DragValue::new(&mut self.midi_new_number).range(0..=127));
            });
            ui.horizontal(|ui| {
                ui.label(midi_action);
                let actions = [
                    ("ToggleRecord", self.tr("midi_action_record")),
                    ("ToggleStream", self.tr("midi_action_stream")),
                    ("ToggleMute", self.tr("midi_action_mute")),
                    ("SetMasterVolume", self.tr("midi_action_volume")),
                    ("ToggleChromaKey", self.tr("midi_action_chroma")),
                    ("SwitchScene", self.tr("midi_action_scene")),
                ];
                let selected = actions
                    .iter()
                    .find(|(name, _)| *name == self.midi_new_action)
                    .map(|(_, label)| *label)
                    .unwrap_or_else(|| self.midi_new_action.as_str());
                egui::ComboBox::from_id_salt("midi_action")
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (name, label) in actions {
                            ui.selectable_value(&mut self.midi_new_action, name.to_owned(), label);
                        }
                    });
                if self.midi_new_action == "SwitchScene" {
                    ui.label(midi_scene);
                    let names: Vec<(uuid::Uuid, String)> = self
                        .scenes
                        .scenes()
                        .iter()
                        .map(|s| (s.id, s.name.clone()))
                        .collect();
                    let selected_name = self
                        .midi_new_scene
                        .and_then(|id| names.iter().find(|(sid, _)| *sid == id))
                        .map(|(_, name)| name.clone())
                        .unwrap_or_else(|| self.tr("midi_scene_none").to_owned());
                    egui::ComboBox::from_id_salt("midi_scene_pick")
                        .selected_text(selected_name)
                        .show_ui(ui, |ui| {
                            for (id, name) in &names {
                                if ui
                                    .selectable_label(self.midi_new_scene == Some(*id), name)
                                    .clicked()
                                {
                                    self.midi_new_scene = Some(*id);
                                }
                            }
                        });
                }
                if theme::accent_button(ui, midi_add).clicked() {
                    let action = match self.midi_new_action.as_str() {
                        "ToggleStream" => rivulet_core::MidiAction::ToggleStream,
                        "ToggleMute" => rivulet_core::MidiAction::ToggleMute,
                        "SetMasterVolume" => rivulet_core::MidiAction::SetMasterVolume,
                        "ToggleChromaKey" => rivulet_core::MidiAction::ToggleChromaKey,
                        "SwitchScene" => {
                            if let Some(id) = self.midi_new_scene {
                                rivulet_core::MidiAction::SwitchScene(id)
                            } else {
                                rivulet_core::MidiAction::ToggleRecord
                            }
                        }
                        _ => rivulet_core::MidiAction::ToggleRecord,
                    };
                    self.midi_mapping
                        .bindings
                        .push(rivulet_core::MidiBinding::new(
                            self.midi_new_channel,
                            self.midi_new_kind,
                            self.midi_new_number,
                            action,
                        ));
                    self.midi_dirty = true;
                }
            });
            // Learn mode: capture the next moved control into the row.
            ui.horizontal(|ui| {
                let learn_label = if self.midi_learn {
                    self.tr("midi_learn_waiting")
                } else {
                    self.tr("midi_learn")
                };
                let mut learn = self.midi_learn;
                if ui.selectable_label(self.midi_learn, learn_label).clicked() {
                    learn = !self.midi_learn;
                    if learn {
                        // Start fresh: clear any earlier capture.
                        self.midi_learn_captured = None;
                    }
                }
                self.midi_learn = learn;
                if let Some(captured) = &self.midi_learn_captured {
                    ui.label(format!(
                        "{}: {} {} · ch {}",
                        self.tr("midi_learn_captured"),
                        captured.kind.label(),
                        captured.number,
                        captured.channel + 1
                    ));
                    if ui.small_button(self.tr("midi_learn_clear")).clicked() {
                        self.midi_learn_captured = None;
                    }
                }
            });
            // Per-device presets: save the whole mapping under a name for
            // the currently selected device, load it back, or delete it.
            let midi_presets_label = self.tr("midi_presets");
            let midi_preset_name_hint = self.tr("midi_preset_name_hint");
            let midi_preset_save = self.tr("midi_preset_save");
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(midi_presets_label).strong());
                if ui
                    .add_enabled(
                        self.midi_devices.get(self.midi_device_index).is_some(),
                        egui::TextEdit::singleline(&mut self.midi_preset_name)
                            .hint_text(midi_preset_name_hint),
                    )
                    .changed()
                {
                    // Keep the dropdown in sync with the typed name.
                    self.midi_selected_preset = Some(self.midi_preset_name.clone());
                }
                if ui
                    .add_enabled(
                        !self.midi_preset_name.trim().is_empty()
                            && self.midi_devices.get(self.midi_device_index).is_some(),
                        egui::Button::new(midi_preset_save),
                    )
                    .clicked()
                {
                    if let Some(device) = self.midi_devices.get(self.midi_device_index).cloned() {
                        self.midi_presets.save(
                            &device,
                            self.midi_preset_name.trim(),
                            self.midi_mapping.clone(),
                        );
                        self.midi_selected_preset = Some(self.midi_preset_name.clone());
                    }
                }
            });
            let midi_preset_load = self.tr("midi_preset_load");
            let midi_preset_apply = self.tr("midi_preset_apply");
            let midi_preset_apply_hint = self.tr("midi_preset_apply_hint");
            let midi_preset_delete = self.tr("midi_preset_delete");
            let midi_preset_delete_hint = self.tr("midi_preset_delete_hint");
            if let Some(device) = self.midi_devices.get(self.midi_device_index).cloned() {
                // Clone the names: they are only used to drive the dropdown
                // and the borrow would otherwise fight the mutable `self`
                // captures below.
                let names: Vec<String> = self
                    .midi_presets
                    .names_for(&device)
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                if !names.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(midi_preset_load);
                        egui::ComboBox::from_id_salt("midi_preset_pick")
                            .selected_text(
                                self.midi_selected_preset
                                    .as_deref()
                                    .filter(|n| names.iter().any(|c| c == n))
                                    .unwrap_or_default(),
                            )
                            .show_ui(ui, |ui| {
                                for name in &names {
                                    ui.selectable_value(
                                        &mut self.midi_selected_preset,
                                        Some(name.clone()),
                                        name,
                                    );
                                }
                            });
                        if ui
                            .add_enabled(
                                self.midi_selected_preset.is_some(),
                                egui::Button::new(midi_preset_apply),
                            )
                            .on_hover_text(midi_preset_apply_hint)
                            .clicked()
                        {
                            if let Some(name) = self.midi_selected_preset.clone() {
                                if let Some(mapping) = self.midi_presets.load(&device, &name) {
                                    self.midi_mapping = mapping.clone();
                                    self.midi_dirty = true;
                                }
                            }
                        }
                        if ui
                            .add_enabled(
                                self.midi_selected_preset.is_some(),
                                egui::Button::new(midi_preset_delete),
                            )
                            .on_hover_text(midi_preset_delete_hint)
                            .clicked()
                        {
                            if let Some(name) = self.midi_selected_preset.clone() {
                                self.midi_presets.delete(&device, &name);
                                self.midi_selected_preset = None;
                            }
                        }
                    });
                }
            }
            ui.small(midi_hint);
            let updates_header = self.settings_section_header(ui, "updates", self.tr("updates"));
            if scroll_to_updates {
                ui.scroll_to_rect(updates_header.rect, Some(egui::Align::Center));
            }
            ui.horizontal(|ui| {
                ui.label(self.tr_fmt(
                    "updates_current_version",
                    &[env!("CARGO_PKG_VERSION").to_string()],
                ));
                if theme::accent_button(ui, self.tr("check_for_updates")).clicked() {
                    self.update_check_clicked = true;
                }
            });
            self.draw_update_status(ui);

            // Settings: appearance (color scheme)
            self.settings_section_header(ui, "theme", self.tr("theme"));
            ui.horizontal(|ui| {
                for preference in theme::ThemePreference::all() {
                    if ui
                        .selectable_label(self.theme == *preference, self.tr(preference.key()))
                        .clicked()
                    {
                        self.theme = *preference;
                    }
                }
            });

            // Settings: motion (ui-005, WCAG 2.3.3)
            self.settings_section_header(ui, "motion", self.tr("motion"));
            ui.horizontal(|ui| {
                for preference in theme::MotionPreference::all() {
                    if ui
                        .selectable_label(
                            self.motion_preference == *preference,
                            self.tr(preference.key()),
                        )
                        .clicked()
                    {
                        self.motion_preference = *preference;
                    }
                }
            });
            ui.label(egui::RichText::new(self.tr("motion_hint")).small().weak());

            // Settings: Discord Rich Presence (client id + opt-out)
            let discord_section = self.tr("discord_section");
            let discord_enable = self.tr("discord_presence_enable");
            let discord_client_id_label = self.tr("discord_client_id");
            let discord_client_id_hint = self.tr("discord_client_id_hint");
            let discord_client_id_apply = self.tr("discord_client_id_apply");
            let discord_client_id_note = self.tr("discord_client_id_note");
            let discord_large_image_label = self.tr("discord_large_image");
            let discord_large_image_hint = self.tr("discord_large_image_hint");
            self.settings_section_header(ui, "discord_section", discord_section);
            ui.checkbox(&mut self.discord_presence_enabled, discord_enable);
            let mut apply_client_id = false;
            ui.horizontal(|ui| {
                ui.label(discord_client_id_label);
                apply_client_id = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.discord_presence_client_id)
                            .hint_text(discord_client_id_hint)
                            .desired_width(220.0),
                    )
                    .lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
            if theme::accent_button(ui, discord_client_id_apply).clicked() {
                apply_client_id = true;
            }
            // Optional artwork asset: the key of an image uploaded
            // in the Discord Developer Portal (Rich Presence → Art
            // Assets). Rendered as the card artwork like OBS shows
            // its logo instead of the generic placeholder icon.
            ui.horizontal(|ui| {
                ui.label(discord_large_image_label);
                ui.add(
                    egui::TextEdit::singleline(&mut self.discord_presence_large_image)
                        .hint_text(discord_large_image_hint)
                        .desired_width(180.0),
                );
                if theme::accent_button(ui, self.tr("discord_client_id_apply")).clicked() {
                    // Force a rebuild so the new artwork applies
                    // without restarting the app, and validate the
                    // resulting payload immediately (overlong
                    // status text / implausible asset key).
                    apply_client_id = true;
                }
            });
            ui.small(self.tr("discord_large_image_note"));
            if apply_client_id {
                self.apply_discord_client_id();
                self.apply_discord_payload_validation();
            }
            if let Some(warning) = self.discord_client_id_warning {
                let text = match warning {
                    rivulet_core::discord::ClientIdError::NotNumeric => {
                        self.tr("discord_client_id_error_not_numeric")
                    }
                    rivulet_core::discord::ClientIdError::Length => {
                        self.tr("discord_client_id_error_length")
                    }
                };
                ui.colored_label(theme::StatusColors::for_ui(ui).error, text);
            }
            if let Some(issue) = self.discord_payload_warning {
                let text = match issue {
                    rivulet_core::discord::PayloadIssue::FieldTooLong { field, len } => self
                        .tr_fmt(
                            "discord_payload_error_field_too_long",
                            &[field.to_owned(), len.to_string()],
                        ),
                    rivulet_core::discord::PayloadIssue::InvalidAssetKey => {
                        self.tr("discord_payload_error_asset_key").to_string()
                    }
                };
                ui.colored_label(theme::StatusColors::for_ui(ui).error, text);
            }
            ui.small(discord_client_id_note);

            // Settings: opt-in usage telemetry (off by default,
            // privacy-first; see docs/telemetry.md).
            let telemetry_section = self.tr("telemetry_section");
            let telemetry_enable = self.tr("telemetry_enable");
            let telemetry_note = self.tr("telemetry_note");
            self.settings_section_header(ui, "telemetry_section", telemetry_section);
            if ui
                .checkbox(&mut self.telemetry_enabled, telemetry_enable)
                .changed()
            {
                self.apply_telemetry_policy();
            }
            ui.small(telemetry_note);

            // Settings: build a redacted crash report for the
            // clipboard and open a prefilled GitHub issue. Local
            // only — nothing is transmitted (see docs/logging.md).
            let crash_section = self.tr("crash_report_section");
            let crash_button = self.tr("crash_report_button");
            let crash_note = self.tr("crash_report_note");
            self.settings_section_header(ui, "crash_report_section", crash_section);
            if theme::accent_button(ui, crash_button).clicked() {
                self.request_crash_report();
            }
            ui.small(crash_note);
            // Deferred upload: one switch instead of a "don't ask again" box.
            // Only offered when a transport is installed — a switch that
            // cannot act is a promise the build does not keep.
            if self.crash_upload.has_transport() {
                let mut ask = self.crash_upload.consent() == rivulet_core::Consent::Ask;
                let ask_label = self.tr("crash_upload_consent_ask_switch");
                if ui.checkbox(&mut ask, ask_label).changed() {
                    self.crash_upload.set_consent(if ask {
                        rivulet_core::Consent::Ask
                    } else {
                        rivulet_core::Consent::Never
                    });
                }
                ui.small(self.tr("crash_upload_consent_ask_switch_note"));
            }
            if let Some(status) = self.crash_report_status.clone() {
                ui.small(status);
            }
            // Deferred upload: what is waiting, what was delivered, and
            // the last refusal of the service.
            self.draw_crash_upload_reports(ui);

            // Settings: feature requests. The same local contract as the
            // crash report: the text is redacted, then opened as a prefilled
            // GitHub issue — nothing is transmitted by Rivulet.
            let feature_section = self.tr("feature_request_section");
            self.settings_section_header(ui, "feature_request_section", feature_section);
            self.draw_feature_request(ui);
        }
    }

    /// Draw the reports of the deferred upload: the ones still waiting on a
    /// decision or a retry, then the ones that expired unsent, then the
    /// delivered links, then the last refusal.
    ///
    /// Without the waiting reports a crash that keeps failing is invisible:
    /// only the delivered links would be listed, so the first real failure
    /// would look like nothing happened. The refusal is here because the
    /// status line above the lists is one-shot. Each pending row carries
    /// `Try now`, which buys one attempt past the launch's budget.
    pub(crate) fn draw_crash_upload_reports(&mut self, ui: &mut egui::Ui) {
        let in_flight = self.crash_upload.in_flight().is_some();
        let has_transport = self.crash_upload.has_transport();
        // Owned rows: the button below needs `&mut self`, so the queue must
        // not stay borrowed while a row is drawn.
        let waiting: Vec<_> = self
            .crash_upload
            .queue()
            .entries()
            .iter()
            .filter(|entry| entry.state != rivulet_core::EntryState::Abandoned)
            .map(|entry| {
                (
                    entry.id.clone(),
                    entry.title.clone(),
                    self.crash_upload_waiting_text(entry),
                    entry.state == rivulet_core::EntryState::Pending,
                )
            })
            .collect();
        if !waiting.is_empty() {
            ui.label(self.tr("crash_upload_waiting_list"));
            for (id, title, text, pending) in &waiting {
                ui.add(egui::Label::new(title.as_str()).truncate());
                ui.horizontal(|ui| {
                    ui.small(text);
                    // Only a pending report can be sent, only one attempt may
                    // run, and a build without a transport must not offer the
                    // button at all: the row text above names the first two.
                    if *pending && has_transport {
                        let response = ui.add_enabled(
                            !in_flight,
                            egui::Button::new(self.tr("crash_upload_waiting_try_now")),
                        );
                        if response.clicked() {
                            self.crash_upload.retry_now(id, now_unix());
                        }
                    }
                });
            }
        }
        // A report past its month leaves the queue without a decision: its
        // row would vanish without a word. The queue file keeps those ids
        // apart from declined ones, so this names an expiry, not a "no".
        let expired_unsent = self.crash_upload.queue().expired().len();
        if expired_unsent > 0 {
            ui.colored_label(
                theme::StatusColors::for_ui(ui).warning,
                self.tr_fmt("crash_upload_expired_unsent", &[expired_unsent.to_string()]),
            );
        }
        self.draw_crash_upload_delivered_list(ui);
        if let Some(reason) = self.crash_upload.last_rejection() {
            ui.colored_label(
                theme::StatusColors::for_ui(ui).error,
                self.tr_fmt("crash_upload_rejected", &[reason.to_owned()]),
            );
        }
    }

    /// Draw the feature-request draft and its button.
    ///
    /// Split out of the Settings page for the same reason as the delivered
    /// list: a kittest renders this block without the page's device
    /// enumeration. The button is disabled until both fields hold text, so an
    /// empty composer never opens; the note names the label and the
    /// redaction, because that is what the user is agreeing to by clicking.
    pub(crate) fn draw_feature_request(&mut self, ui: &mut egui::Ui) {
        let title_label = self.tr("feature_request_title_label");
        let title_hint = self.tr("feature_request_title_hint");
        let body_label = self.tr("feature_request_body_label");
        let body_hint = self.tr("feature_request_body_hint");
        let button = self.tr("feature_request_button");
        let note = self.tr("feature_request_note");
        ui.horizontal(|ui| {
            ui.label(title_label);
            ui.add(
                egui::TextEdit::singleline(&mut self.feature_request_title)
                    .hint_text(title_hint)
                    .desired_width(360.0),
            );
        });
        ui.label(body_label);
        ui.add(
            egui::TextEdit::multiline(&mut self.feature_request_body)
                .hint_text(body_hint)
                .desired_width(super::fill_width(ui, 360.0))
                .desired_rows(5),
        );
        let ready = !self.feature_request_title.trim().is_empty()
            && !self.feature_request_body.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new(button)).clicked() {
            self.open_feature_request(ui.ctx());
        }
        ui.small(note);
        if let Some(status) = self.feature_request_status.clone() {
            ui.small(status);
        }
    }

    /// Draw the delivered reports of the deferred upload, newest first.
    ///
    /// Split out of the crash-report section so a kittest test can render the
    /// rows alone: the surrounding Settings page enumerates MIDI devices and
    /// starts an update check on its first frame.
    ///
    /// The links come from the ledger, which lives in the queue file, so they
    /// outlive a restart — the last delivery's in-memory copy did not, and
    /// after a restart the report had no link anywhere. A row carries the
    /// delivery time and the report title, and the URL stays its tooltip: two
    /// reports of one day share the date, and two crashes of one build even
    /// share the title.
    pub(crate) fn draw_crash_upload_delivered_list(&self, ui: &mut egui::Ui) {
        let delivered = self.crash_upload.queue().ledger();
        if delivered.is_empty() {
            return;
        }
        ui.label(self.tr("crash_upload_delivered_list"));
        for entry in delivered.iter().rev() {
            ui.horizontal(|ui| {
                ui.label(Self::crash_upload_time(entry.delivered_unix));
                // Truncated instead of wrapped, so a long title does not push
                // the two buttons out of the column; an entry written before
                // the ledger kept a title falls back to the host.
                let title = if entry.title.is_empty() {
                    entry.host()
                } else {
                    entry.title.as_str()
                };
                ui.add(egui::Label::new(title).truncate())
                    .on_hover_text(entry.url.as_str());
                // Both buttons act only on a stored `https://` link: the
                // ledger is a file another process can write, and opening a
                // tampered path would start a program instead of a report. A
                // disabled button says why.
                let link_ok = entry.is_https();
                let copy = ui.add_enabled(
                    link_ok,
                    egui::Button::new(self.tr("crash_upload_copy_link")),
                );
                if copy.clicked() {
                    ui.ctx().copy_text(entry.url.clone());
                }
                let open = ui.add_enabled(
                    link_ok,
                    egui::Button::new(self.tr("crash_upload_open_report")),
                );
                if open.clicked() {
                    let _ = open::that(&entry.url);
                }
                if !link_ok {
                    let why = self.tr("crash_upload_link_not_https");
                    copy.on_disabled_hover_text(why);
                    open.on_disabled_hover_text(why);
                }
            });
        }
    }
}
