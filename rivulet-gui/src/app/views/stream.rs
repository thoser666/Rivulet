//! Stream view — drawing code split out of `src/app.rs`.
//!
//! Pure move: every method body is unchanged, the state still lives on
//! `RivuletApp` and the view is entered through `draw_stream_view`.

use super::super::*;

impl RivuletApp {
    /// Draw transport health and delay telemetry without relying on color
    /// alone. Queue counters are cumulative for the active stream and are
    /// Draw the restream targets section: a collapsible list of additional
    /// platforms to stream to simultaneously, with add/remove controls.
    pub(crate) fn draw_restream_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(self.tr("restream_section"))
            .id_salt("restream_targets")
            .default_open(false)
            .show(ui, |ui| {
                ui.label(self.tr("restream_hint"));

                let target_count = self.restream_targets.len();
                // Show existing targets using index-based access to avoid
                // borrow conflicts between iter_mut() and self.tr().
                if target_count == 0 {
                    ui.label(self.tr("restream_no_targets"));
                } else {
                    let mut remove_idx: Option<usize> = None;
                    for idx in 0..target_count {
                        let platform = self.restream_targets[idx].platform;
                        ui.group(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.checkbox(&mut self.restream_targets[idx].enabled, "");
                                ui.label(self.tr("restream_target_name"));
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.restream_targets[idx].name,
                                    )
                                    .desired_width(100.0),
                                );
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(self.tr("restream_target_platform"));
                                egui::ComboBox::from_id_salt(format!("restream_platform_{idx}"))
                                    .selected_text(platform.label())
                                    .show_ui(ui, |ui| {
                                        for p in [
                                            StreamPlatform::Twitch,
                                            StreamPlatform::YouTube,
                                            StreamPlatform::Kick,
                                            StreamPlatform::Custom,
                                        ] {
                                            if ui
                                                .selectable_label(platform == p, p.label())
                                                .clicked()
                                            {
                                                self.restream_targets[idx].platform = p;
                                                if let Some(url) = p.default_ingest_url() {
                                                    self.restream_targets[idx].ingest_url =
                                                        url.to_owned();
                                                }
                                            }
                                        }
                                    });
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(self.tr("restream_target_url"));
                                ui.add_enabled(
                                    platform.requires_manual_ingest_url(),
                                    egui::TextEdit::singleline(
                                        &mut self.restream_targets[idx].ingest_url,
                                    )
                                    .desired_width(200.0),
                                );
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(self.tr("restream_target_key"));
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.restream_targets[idx].stream_key,
                                    )
                                    .password(true),
                                );
                                if theme::accent_button(ui, self.tr("restream_remove_target"))
                                    .clicked()
                                {
                                    remove_idx = Some(idx);
                                }
                            });
                        });
                    }
                    if let Some(idx) = remove_idx {
                        let removed = self.restream_targets.remove(idx);
                        self.restream_status =
                            Some(self.tr_fmt("restream_target_removed", &[removed.name]));
                    }
                }

                // Add target button
                if target_count < rivulet_core::MultistreamSettings::MAX_TARGETS {
                    if theme::accent_button(ui, self.tr("restream_add_target")).clicked() {
                        let n = target_count + 1;
                        self.restream_targets.push(RestreamTargetConfig {
                            name: format!("Target {n}"),
                            ..Default::default()
                        });
                        self.restream_status =
                            Some(self.tr_fmt("restream_target_added", &[format!("Target {n}")]));
                    }
                } else {
                    ui.label(self.tr_fmt(
                        "restream_max_targets",
                        &[rivulet_core::MultistreamSettings::MAX_TARGETS.to_string()],
                    ));
                }

                if let Some(status) = &self.restream_status {
                    ui.label(status.as_str());
                }
            });
    }

    /// Draw the auto-clip section: toggle, threshold, command name, and
    /// status display for chat-driven replay saves.
    pub(crate) fn draw_auto_clip_section(&mut self, ui: &mut egui::Ui) {
        // Pre-compute translated strings to avoid borrow conflicts with
        // mutable access to auto_clip_config.
        let section_title = self.tr("autoclip_section").to_owned();
        let hint = self.tr("autoclip_hint").to_owned();
        let label_enabled = self.tr("autoclip_enabled").to_owned();
        let label_threshold = self.tr("autoclip_spike_threshold").to_owned();
        let label_window = self.tr("autoclip_spike_window").to_owned();
        let label_cooldown = self.tr("autoclip_cooldown").to_owned();
        let label_command = self.tr("autoclip_command").to_owned();
        let status = self.auto_clip_status.clone();

        egui::CollapsingHeader::new(&section_title)
            .id_salt("auto_clip")
            .default_open(false)
            .show(ui, |ui| {
                ui.label(&hint);
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.auto_clip_config.enabled, &label_enabled);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(&label_threshold);
                    ui.add(
                        egui::DragValue::new(&mut self.auto_clip_config.spike_threshold)
                            .range(1..=100),
                    );
                    ui.label(&label_window);
                    let mut window_secs = self.auto_clip_config.window.as_secs();
                    ui.add(
                        egui::DragValue::new(&mut window_secs)
                            .range(1..=300)
                            .suffix("s"),
                    );
                    self.auto_clip_config.window = std::time::Duration::from_secs(window_secs);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(&label_cooldown);
                    let mut cooldown_secs = self.auto_clip_config.cooldown.as_secs();
                    ui.add(
                        egui::DragValue::new(&mut cooldown_secs)
                            .range(1..=300)
                            .suffix("s"),
                    );
                    self.auto_clip_config.cooldown = std::time::Duration::from_secs(cooldown_secs);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(&label_command);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auto_clip_config.clip_command)
                            .desired_width(80.0),
                    );
                });
                // Sync detector config when user changes settings
                self.auto_clip_detector
                    .set_config(self.auto_clip_config.clone());
                if let Some(s) = &status {
                    ui.label(s.as_str());
                }
            });
    }

    /// intentionally shown next to their labels for screen-reader-friendly
    /// diagnostics.
    pub(crate) fn draw_stream_health_panel(
        &mut self,
        ui: &mut egui::Ui,
        colors: theme::StatusColors,
    ) {
        let stats: StreamStats = self.engine.stream_stats();
        if matches!(stats.status, StreamHealthStatus::Offline) {
            return;
        }
        let status = match stats.status {
            StreamHealthStatus::Connecting => self.tr("stream_status_connecting"),
            StreamHealthStatus::Good => self.tr("stream_status_good"),
            StreamHealthStatus::Warning => self.tr("stream_status_warning"),
            StreamHealthStatus::Poor => self.tr("stream_status_poor"),
            StreamHealthStatus::Offline => self.tr("stream_status_offline"),
        };
        let status_color = match stats.status {
            StreamHealthStatus::Good => colors.success,
            StreamHealthStatus::Warning => colors.warning,
            StreamHealthStatus::Poor => colors.error,
            _ => colors.hint,
        };
        ui.group(|ui| {
            ui.label(egui::RichText::new(self.tr("stream_health")).strong());
            ui.horizontal(|ui| {
                ui.label(self.tr("stream_status"));
                ui.colored_label(status_color, status);
                ui.label(format!(
                    "{} ({:.0} kbps, {:.1} FPS)",
                    self.tr("stream_rate"),
                    stats.kbps,
                    stats.fps
                ));
            });
            let queue = stats
                .queue_fill_ratio
                .map(|value| format!("{:.0}%", value * 100.0))
                .unwrap_or_else(|| self.tr("not_available").to_string());
            ui.label(format!("{}: {}", self.tr("stream_queue_fill"), queue));
            ui.label(format!(
                "{}: {}",
                self.tr("stream_queue_underflows"),
                stats.queue_underflows
            ));
            ui.label(format!(
                "{}: {}",
                self.tr("stream_queue_overflows"),
                stats.queue_overflows
            ));
            if let Some(latency) = stats.sink_latency_ms {
                ui.label(format!(
                    "{}: {:.0} ms",
                    self.tr("stream_sink_latency"),
                    latency
                ));
            }
        });

        let targets = self.engine.stream_target_telemetry();
        if targets.is_empty() {
            return;
        }
        ui.separator();
        ui.label(egui::RichText::new(self.tr("stream_targets")).strong());
        for (name, state, fill, underflows, overflows) in targets {
            let state_label = match state {
                rivulet_core::StreamTargetState::Offline => self.tr("stream_status_offline"),
                rivulet_core::StreamTargetState::Connecting => self.tr("stream_status_connecting"),
                rivulet_core::StreamTargetState::Live => self.tr("stream_status_good"),
                rivulet_core::StreamTargetState::Degraded => self.tr("stream_status_warning"),
                rivulet_core::StreamTargetState::Failed => self.tr("stream_status_poor"),
            };
            ui.group(|ui| {
                ui.label(egui::RichText::new(name).strong());
                ui.label(format!("{}: {}", self.tr("stream_status"), state_label));
                ui.label(format!(
                    "{}: {:.0}%",
                    self.tr("stream_queue_fill"),
                    fill * 100.0
                ));
                ui.label(format!(
                    "{}: {}",
                    self.tr("stream_queue_underflows"),
                    underflows
                ));
                ui.label(format!(
                    "{}: {}",
                    self.tr("stream_queue_overflows"),
                    overflows
                ));
            });
        }
    }

    pub(crate) fn draw_stream_setup_wizard(&mut self, ui: &mut egui::Ui) {
        if !self.setup_wizard_open {
            return;
        }
        ui.group(|ui| {
            ui.label(egui::RichText::new(self.tr("stream_setup_assistant_title")).strong());
            ui.label(self.tr_fmt(
                "stream_setup_step",
                &[format!("{}", self.setup_wizard_step + 1)],
            ));
            match self.setup_wizard_step {
                0 => {
                    ui.label(self.tr("stream_setup_choose_platform"));
                    for platform in [
                        StreamPlatform::Twitch,
                        StreamPlatform::YouTube,
                        StreamPlatform::Kick,
                        StreamPlatform::Custom,
                    ] {
                        if ui
                            .selectable_label(self.stream_platform == platform, platform.label())
                            .clicked()
                        {
                            self.stream_platform = platform;
                            if let Some(url) = platform.default_ingest_url() {
                                self.stream_ingest_url = url.to_owned();
                            }
                        }
                    }
                }
                1 => {
                    ui.label(self.tr("stream_setup_credentials"));
                    ui.add(egui::TextEdit::singleline(&mut self.stream_key).password(true));
                    ui.label(self.tr("stream_setup_key_never_logged"));
                }
                2 => {
                    ui.label(self.tr("stream_setup_test_stream"));
                    if theme::accent_button(ui, self.tr("stream_setup_run_test")).clicked() {
                        self.setup_test_requested = true;
                        self.private_test_stream.start();
                        self.stream_status_message =
                            Some(self.tr("stream_setup_test_prepared").to_owned());
                    }
                    if self.setup_test_requested {
                        ui.label(self.tr("stream_setup_test_private_only"));
                        ui.label(format!(
                            "Test status: {:?}",
                            self.private_test_stream.state()
                        ));
                        if theme::accent_button(ui, self.tr("stream_stop")).clicked() {
                            self.private_test_stream.stop();
                        }
                    }
                }
                _ => {
                    ui.label(self.tr("stream_setup_summary"));
                    ui.label(format!(
                        "{} · {}",
                        self.stream_platform.label(),
                        self.stream_ingest_url
                    ));
                }
            }
            ui.horizontal(|ui| {
                if self.setup_wizard_step > 0 && theme::accent_button(ui, self.tr("back")).clicked()
                {
                    self.setup_wizard_step -= 1;
                }
                if self.setup_wizard_step < 3 && theme::accent_button(ui, self.tr("next")).clicked()
                {
                    self.setup_wizard_step += 1;
                }
                if self.setup_wizard_step == 3
                    && theme::accent_button(ui, self.tr("done")).clicked()
                {
                    self.setup_wizard_open = false;
                }
                if theme::accent_button(ui, self.tr("cancel")).clicked() {
                    self.setup_wizard_open = false;
                }
            });
        });
    }

    /// Reconcile the Discord adapter with the opt-out setting and push a status
    /// update only on activity transitions. The adapter is non-blocking: this
    /// never performs IPC on the UI thread.
    pub(crate) fn sync_discord_presence(&mut self) {
        if !self.discord_presence_enabled {
            if let Some(mut presence) = self.discord_presence.take() {
                presence.disconnect();
            }
            self.discord_presence_active_client_id = None;
            self.discord_presence_last = None;
            return;
        }

        // Rebuild the adapter exactly once when the user applied a new client
        // id or clicked "Reconnect": both force a fresh worker + handshake.
        if self.discord_client_id_dirty || self.discord_reconnect_requested {
            self.discord_client_id_dirty = false;
            self.discord_reconnect_requested = false;
            self.discord_presence_active_client_id = None;
        }

        let client_id = self.discord_presence_client_id.trim().to_owned();
        let large_image = self.discord_presence_large_image.trim().to_owned();
        // Fallback chain (see rivulet_core::discord::effective_client_id):
        // configured id → official default → adapter off. The official
        // default is the retirement path for a deprecated application id: a
        // release bumps DEFAULT_CLIENT_ID and ships the change through the
        // updater (the release payload is the updater manifest).
        let client_id =
            rivulet_core::discord::effective_client_id(Some(&client_id)).unwrap_or_default();
        let large_image = rivulet_core::discord::effective_large_image_key(Some(&large_image))
            .unwrap_or_default();
        let needs_create = self.discord_presence.is_none()
            || self.discord_presence_active_client_id.as_deref() != Some(client_id.as_str());
        if needs_create {
            if let Some(mut presence) = self.discord_presence.take() {
                presence.disconnect();
            }
            self.discord_presence_active_client_id = None;
            if client_id.is_empty() {
                // No real application id yet: keep the adapter off and skip the
                // status cache so it activates cleanly once configured.
                self.discord_presence_last = None;
                return;
            }
            let cfg = DiscordPresenceConfig {
                enabled: true,
                client_id: client_id.clone(),
                large_image_key: (!large_image.is_empty()).then(|| large_image.clone()),
                large_image_text: Some("Rivulet".to_owned()),
                ..Default::default()
            };
            self.discord_presence = Some(DiscordPresence::new(&cfg));
            self.discord_presence_active_client_id = Some(client_id);
        }

        // Push only on activity transitions, never every frame.
        let status = self.current_presence_status();
        if self.discord_presence_last.as_ref() == Some(&status) {
            return;
        }
        self.discord_presence_last = Some(status.clone());
        if let Some(presence) = &self.discord_presence {
            presence.set_activity(&status);
        }
    }

    /// Consume the pending chat input on Send/Enter: clear the text field
    /// and arm either a threaded reply (`ChatAction::SendReply`, when a
    /// reply target is armed) or a plain send (`ChatAction::Send`). Returns
    /// `false` when the input was empty — in that case nothing is armed and
    /// an armed reply target is kept (the streamer may still type). The
    /// action is executed exactly once per frame by `reconcile_chat`.
    pub(crate) fn submit_chat_input(&mut self) -> bool {
        let text = std::mem::take(&mut self.chat_input);
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        match self.chat_reply_target.take() {
            Some((_, platform, parent)) => {
                self.chat_action_pending =
                    Some(ChatAction::SendReply(text.to_owned(), parent, platform));
            }
            None => self.chat_action_pending = Some(ChatAction::Send(text.to_owned())),
        }
        true
    }

    /// Cancel the armed threaded reply (banner ✕ button): clears the target
    /// so the next Send is a plain chat message again. Never enqueues
    /// anything and never touches the input text.
    pub(crate) fn cancel_chat_reply(&mut self) {
        self.chat_reply_target = None;
    }

    /// Live rate-limit detail `(remaining, capacity, window_secs, platform
    /// label)` of the running worker's shared limiter, for the budget line
    /// and its tooltip (“20 messages per 30 s on Twitch”). `None` while no
    /// worker is running. `remaining` is fractional (tokens refill
    /// continuously over the window); the UI floors it.
    pub(crate) fn chat_rate_limit_detail(&self) -> Option<(f64, u32, u64, &'static str)> {
        let multi = self.chat_worker_multi.as_ref()?;
        // The combined dock shows the tightest budget across accounts so a
        // near-empty bucket on one platform still warns before sends drop.
        let mut best: Option<(f64, u32, u64, &'static str)> = None;
        let mut seen: Vec<rivulet_core::ChatPlatform> = Vec::new();
        for (platform, _state) in multi.connection_states() {
            if seen.contains(&platform) {
                continue;
            }
            seen.push(platform);
            let Some((remaining, capacity, window)) = multi.rate_limit_detail(platform) else {
                continue;
            };
            let better = match best {
                None => true,
                Some((r, _, _, _)) => remaining < r,
            };
            if better {
                best = Some((remaining, capacity, window, platform.label()));
            }
        }
        best
    }

    /// Remaining outbound chat budget `(available, capacity)` of the running
    /// worker's shared rate limiter. Thin wrapper over
    /// [`Self::chat_rate_limit_detail`]; kept for tests and status lines.
    /// Platforms that can accept an outbound message right now. Asked of the
    /// workers rather than derived from the roster, so the send input appears
    /// exactly when a configured account really can send — including a
    /// YouTube account that has the official credentials and quota.
    pub(crate) fn chat_sendable_platforms(&self) -> Vec<rivulet_core::ChatPlatform> {
        self.chat_worker_multi
            .as_ref()
            .map(|workers| workers.sendable_platforms())
            .unwrap_or_default()
    }

    /// Stage a chat account removal behind the confirmation dialog.
    pub(crate) fn remove_chat_account(&mut self, index: usize) {
        let Some(account) = self.chat_accounts.get(index) else {
            return;
        };
        self.pending_confirmation = Some(PendingConfirmation::RemoveChatAccount {
            index,
            platform: account.platform,
            channel: account.channel.clone(),
        });
    }

    pub(crate) fn draw_presence_status(&mut self, ui: &mut egui::Ui) {
        self.sync_discord_presence();
        let status = self.current_presence_status();
        let active_activity = self.current_presence_activity();
        ui.group(|ui| {
            ui.label(egui::RichText::new("Rivulet-Status").strong());
            ui.label(status.details);
            ui.label(status.state);
            // Legend: one row per state with a hover tooltip that explains
            // when the state appears and what it means. The active state is
            // highlighted so the mapping from Discord text to meaning is
            // always visible.
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(self.tr("presence_legend"))
                    .small()
                    .strong(),
            );
            for activity in PresenceActivity::all() {
                let label = self.tr(activity.i18n_key());
                let tip = self.tr(activity.tooltip_i18n_key());
                let is_active = activity == active_activity;
                let response = ui.selectable_label(is_active, label);
                if is_active {
                    theme::paint_interaction_stroke(ui, &response);
                }
                response.on_hover_text(tip);
            }
            let enable_label = self.tr("discord_presence_enable");
            let hint = self.tr("discord_presence_hint");
            ui.checkbox(&mut self.discord_presence_enabled, enable_label)
                .on_hover_text(hint);

            // Surface the actual IPC state, not just the desired status: when
            // Discord is not running, no client id is configured, or the
            // handshake failed, the user otherwise only sees the plain game
            // card ("Playing Rivulet") without the rich-presence details.
            let conn_text = if !self.discord_presence_enabled
                || (self.discord_presence.is_none()
                    && self.discord_presence_client_id.trim().is_empty())
            {
                self.tr("discord_conn_off").to_owned()
            } else {
                match self
                    .discord_presence
                    .as_ref()
                    .map(|p| p.connection_state())
                    .unwrap_or(rivulet_core::discord::DiscordConnState::Connecting)
                {
                    rivulet_core::discord::DiscordConnState::Connected => {
                        self.tr("discord_conn_connected").to_owned()
                    }
                    rivulet_core::discord::DiscordConnState::Connecting => {
                        self.tr("discord_conn_connecting").to_owned()
                    }
                    rivulet_core::discord::DiscordConnState::Off => {
                        self.tr("discord_conn_off").to_owned()
                    }
                }
            };
            let is_connected = matches!(
                self.discord_presence.as_ref().map(|p| p.connection_state()),
                Some(rivulet_core::discord::DiscordConnState::Connected)
            );
            ui.horizontal(|ui| {
                let current_color = if is_connected {
                    theme::StatusColors::for_ui(ui).success
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.colored_label(current_color, conn_text);
                // Offer a one-click reconnect when the handshake did not
                // succeed (Discord was started after Rivulet, the socket
                // died, ...): rebuilds the adapter without restarting the app.
                if !is_connected
                    && self.discord_presence_enabled
                    && !self.discord_presence_client_id.trim().is_empty()
                {
                    let reconnect_label = self.tr("discord_reconnect");
                    if theme::accent_button(ui, reconnect_label).clicked() {
                        self.discord_reconnect_requested = true;
                    }
                }
            });
            ui.small(self.tr("discord_presence_privacy"));
        });
    }

    /// Render the Twitch chat dock: channel + token inputs, connect/
    /// disconnect, and the (bounded) message list with user colors.
    /// Draw the Twitch chat dock. Used by the Stream view workspace (the
    /// chat no longer has its own sidebar entry): the message list is bounded
    /// by `max_list_height` so it behaves like a docked panel on the
    /// broadcast page instead of growing the outer scroll area without end.
    /// Apply the "add account" draft row: validate (non-empty channel, no
    /// duplicate platform), append to the account list and reset the draft.
    /// Extracted from the dock so the validation rules stay unit-testable.
    pub(crate) fn apply_chat_add_account(&mut self) {
        let channel = self.chat_add_channel.trim().to_owned();
        let duplicate = self
            .chat_accounts
            .iter()
            .any(|a| a.platform == self.chat_add_platform);
        if channel.is_empty() || duplicate {
            self.chat_add_error = Some(if duplicate {
                self.tr("chat_account_duplicate").to_owned()
            } else {
                self.tr("chat_account_channel_required").to_owned()
            });
            return;
        }
        // The token stays in the add-row draft; `store_chat_account_token`
        // moves it into the OS credential vault right after this call. The
        // roster itself never holds a secret (CodeQL
        // rust/cleartext-logging root fix).
        self.chat_accounts.push(rivulet_core::ChatAccount::new(
            self.chat_add_platform,
            channel,
        ));
        self.chat_add_channel.clear();
        self.chat_add_error = None;
        // Changing the roster stops the running workers; the next Connect
        // spawns one worker per account again.
        self.chat_action_pending = Some(ChatAction::Disconnect);
    }

    /// Persist the credentials entered in the add-account row into the OS
    /// credential vault and clear the drafts. Empty secrets skip the vault.
    /// Failure keeps a status hint but the account stays configured — the
    /// secret can be re-entered later.
    pub(crate) fn store_chat_account_token(&mut self) {
        let token = std::mem::take(&mut self.chat_add_token);
        let api_key = std::mem::take(&mut self.chat_add_api_key);
        if token.trim().is_empty() && api_key.trim().is_empty() {
            return;
        }
        let Some(account) = self.chat_accounts.last() else {
            return;
        };
        let platform = account.platform;
        let channel = account.channel.clone();
        let store = rivulet_core::ChatTokenStore::default();
        let token_result = if token.trim().is_empty() {
            Ok(())
        } else {
            store.save(platform, &channel, &token)
        };
        let api_key_result = if api_key.trim().is_empty() {
            Ok(())
        } else {
            store.save_api_key(platform, &channel, &api_key)
        };
        if let Err(error) = token_result.and(api_key_result) {
            self.chat_add_error = Some(self.tr_fmt("chat_token_store_failed", &[error]).to_owned());
        }
    }

    /// The masked auth/scope matrix for one configured account: every
    /// credential the platform needs before the bot may send, with presence
    /// flags only. Presence is read from the OS vault at draw time, so no
    /// secret ever enters the app state, a screenshot or the config file.
    pub(crate) fn chat_auth_matrix(
        &self,
        platform: rivulet_core::ChatPlatform,
        channel: &str,
    ) -> Vec<rivulet_core::ChatCredentialSlot> {
        let store = rivulet_core::ChatTokenStore::default();
        let token = store
            .load(platform, channel)
            .unwrap_or(None)
            .is_some_and(|value| !value.trim().is_empty());
        let api_key = store
            .load_api_key(platform, channel)
            .unwrap_or(None)
            .is_some_and(|value| !value.trim().is_empty());
        rivulet_core::chat_auth_matrix(platform, api_key, token)
    }

    /// Per-platform credentials for the stream-info editor. Tokens are
    /// read from the OS credential vault only at apply time (the roster
    /// stays token-free); failures surface as honest per-platform
    /// outcomes instead of leaking secrets into state or logs.
    pub(crate) fn chat_info_credentials_for(
        &self,
        platform: rivulet_core::InfoPlatform,
    ) -> rivulet_core::InfoCredentials {
        let mut credentials = rivulet_core::InfoCredentials::default();
        match platform {
            rivulet_core::InfoPlatform::Twitch => {
                credentials.client_id = self.alerts_eventsub_client_id.trim().to_owned();
                credentials.broadcaster_id = self.alerts_eventsub_broadcaster_id.trim().to_owned();
            }
            rivulet_core::InfoPlatform::Kick => {}
            rivulet_core::InfoPlatform::YouTube => {
                // The YouTube chat account's channel field carries the live
                // video id (documented in the chat setup notes).
                if let Some(account) = self
                    .chat_accounts
                    .iter()
                    .find(|a| a.platform == rivulet_core::ChatPlatform::YouTube)
                {
                    credentials.video_id = account.channel.trim().to_owned();
                }
            }
        }
        if let Some(account) = self
            .chat_accounts
            .iter()
            .find(|a| a.platform == rivulet_core::chat_info_platform(platform))
        {
            if let Ok(Some(token)) =
                rivulet_core::ChatTokenStore::default().load(account.platform, &account.channel)
            {
                credentials.token = token;
            }
        }
        credentials
    }

    /// Apply the current title/game drafts. With `only` set, one platform
    /// is updated; otherwise every configured platform gets the same
    /// update (per-platform outcomes, one failure never aborts the rest).
    /// The HTTP work runs on a background thread; the UI polls the result.
    pub(crate) fn apply_chat_stream_info(&mut self, only: Option<rivulet_core::InfoPlatform>) {
        if self.chat_info_busy {
            return;
        }
        // Per-platform updates (#214): every platform carries its own
        // title/game drafts; "apply to all" pushes each platform's own
        // values at once. Platforms with empty drafts have nothing to
        // apply and are skipped instead of failing with an empty update.
        let updates: Vec<(rivulet_core::InfoPlatform, rivulet_core::StreamInfoUpdate)> =
            rivulet_core::InfoPlatform::ALL
                .into_iter()
                .filter(|p| match only {
                    Some(only) => only == *p,
                    None => true,
                })
                .map(|p| {
                    let idx = p.index();
                    (
                        p,
                        rivulet_core::StreamInfoUpdate {
                            title: Some(self.chat_info_title[idx].clone()),
                            game: Some(self.chat_info_game[idx].clone()),
                        },
                    )
                })
                .filter(|(_, update)| update.has_changes())
                .collect();
        if updates.is_empty() {
            self.chat_info_error = Some(self.tr("chat_info_nothing").to_owned());
            return;
        }
        self.chat_info_error = None;

        let accounts = self.chat_accounts.clone();
        let mut platforms: Vec<rivulet_core::InfoPlatform> = accounts
            .iter()
            .filter_map(|a| rivulet_core::chat_info_platform_of_chat(a.platform))
            .collect();
        if let Some(only) = only {
            platforms.retain(|p| *p == only);
        }
        // A configured platform without any draft content is not part of
        // this batch (nothing would change on it).
        platforms.retain(|p| updates.iter().any(|(target, _)| target == p));
        if platforms.is_empty() {
            self.chat_info_error = Some(self.tr("chat_info_nothing").to_owned());
            return;
        }
        // Credentials are resolved *here*, on the UI thread, before any
        // background thread exists — the vault is only touched from the
        // main thread.
        let targets: Vec<(
            rivulet_core::InfoPlatform,
            rivulet_core::InfoCredentials,
            rivulet_core::StreamInfoUpdate,
        )> = platforms
            .iter()
            .map(|p| {
                let update = updates
                    .iter()
                    .find(|(target, _)| target == p)
                    .map(|(_, update)| update.clone())
                    .unwrap_or_default();
                (*p, self.chat_info_credentials_for(*p), update)
            })
            .collect();

        let (tx, rx) = std::sync::mpsc::channel();
        self.chat_info_rx = Some(rx);
        self.chat_info_busy = true;
        std::thread::spawn(move || {
            // One call per platform with its own update (the shared
            // `update_all_stream_info` helper applies one update to many
            // platforms; #214 needs per-platform values).
            let outcomes = targets
                .iter()
                .map(|(platform, credentials, update)| {
                    (
                        *platform,
                        rivulet_core::update_platform_stream_info(
                            *platform,
                            update,
                            credentials,
                            &rivulet_core::InfoEndpoints::default(),
                            &rivulet_core::UreqHttp,
                        ),
                    )
                })
                .collect::<Vec<_>>();
            let _ = tx.send(outcomes);
        });
    }

    /// Shared Chat badge label for `raw_id`: the cached channel login when
    /// known, otherwise the raw id. Unknown ids start one batched background
    /// Helix lookup (collapsed while in flight, released when dispatch is
    /// impossible) — resolution never blocks rendering and runs only while a
    /// shared-chat message is on screen.
    pub(crate) fn shared_room_badge(&mut self, raw_id: &str) -> Option<String> {
        match self.chat_room_names.step(raw_id) {
            rivulet_core::RoomNameStep::Known(login) => Some(login),
            // Until the lookup lands the raw id renders — same badge shape,
            // honest fallback.
            rivulet_core::RoomNameStep::Pending => Some(raw_id.to_owned()),
            rivulet_core::RoomNameStep::Started(batch) => {
                // Dispatch the lookup on a background thread only when a
                // Twitch credential pair is actually configured; otherwise
                // release the markers so a later frame can retry.
                let client_id = self.alerts_eventsub_client_id.trim().to_owned();
                let token = self
                    .chat_accounts
                    .iter()
                    .find(|a| a.platform == rivulet_core::ChatPlatform::Twitch)
                    .and_then(|account| {
                        rivulet_core::ChatTokenStore::default()
                            .load(rivulet_core::ChatPlatform::Twitch, &account.channel)
                            .unwrap_or(None)
                    });
                match (client_id.is_empty(), token.as_deref()) {
                    (false, Some(token)) if !token.trim().is_empty() => {
                        use rivulet_core::RoomNameResolver as _;
                        let (tx, rx) = std::sync::mpsc::channel();
                        let resolver = rivulet_core::HelixRoomResolver::default();
                        let token = token.to_owned();
                        let batch = batch.clone();
                        std::thread::spawn(move || {
                            let resolved = match resolver.resolve(&batch, &client_id, &token) {
                                Ok(body) => rivulet_core::helix_users_by_id(&body),
                                Err(_) => Vec::new(),
                            };
                            let _ = tx.send(resolved);
                        });
                        self.chat_room_name_rx = Some(rx);
                    }
                    _ => {
                        self.chat_room_names.release_in_flight();
                    }
                }
                Some(raw_id.to_owned())
            }
        }
    }

    pub(crate) fn draw_chat_dock(&mut self, ui: &mut egui::Ui, max_list_height: f32) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(self.tr("chat_title")).strong());
        ui.separator();

        // Accounts: one row per configured platform. The combined dock
        // connects one worker per account (see `rivulet_core::MultiChat`),
        // so every platform appears in the same message list with its own
        // connection state instead of a single selectable platform.
        for (index, account) in self.chat_accounts.clone().iter().enumerate() {
            let state = self
                .chat_worker_multi
                .as_ref()
                .and_then(|multi| {
                    multi
                        .connection_states()
                        .into_iter()
                        .find(|(p, _)| *p == account.platform)
                        .map(|(_, s)| s)
                })
                .unwrap_or(rivulet_core::ChatConnState::Off);
            let colors = theme::StatusColors::for_ui(ui);
            let (state_text, state_color) = match state {
                rivulet_core::ChatConnState::Connected => {
                    (self.tr("chat_state_connected"), colors.success)
                }
                rivulet_core::ChatConnState::Disconnected => {
                    (self.tr("chat_state_disconnected"), colors.warning)
                }
                rivulet_core::ChatConnState::Off => {
                    (self.tr("chat_state_off"), ui.visuals().weak_text_color())
                }
            };
            ui.horizontal_wrapped(|ui| {
                let platform_text = egui::RichText::new(account.platform.label()).strong();
                let channel_text = if account.channel.trim().is_empty() {
                    self.tr("chat_channel_empty").to_owned()
                } else {
                    account.channel.clone()
                };
                ui.label(platform_text);
                ui.label(&channel_text);
                ui.colored_label(state_color, state_text);
                // Masked auth/scope matrix: presence per credential only, so
                // a missing scope is visible without anything being exposed.
                let colors = theme::StatusColors::for_ui(ui);
                for slot in self.chat_auth_matrix(account.platform, &account.channel) {
                    let mark = if slot.present { "✓ " } else { "✗ " };
                    ui.small(egui::RichText::new(format!("{mark}{}", slot.label)).color(
                        if slot.present {
                            colors.success
                        } else {
                            colors.warning
                        },
                    ))
                    .on_hover_text(slot.purpose);
                }
                // Removal is staged behind the confirmation dialog (a
                // reconnect re-reads the list); a disconnected worker means
                // the change takes effect on the next Connect.
                if ui.small_button(self.tr("chat_account_remove")).clicked() {
                    self.remove_chat_account(index);
                }
            });
        }

        // Add-account row: platform + channel + optional token, applied on
        // "Add". Duplicates per platform are refused (MultiChat would ignore
        // them anyway, but an explicit message beats a silent drop).
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("chat_add_platform")
                .selected_text(self.chat_add_platform.label())
                .show_ui(ui, |ui| {
                    for candidate in rivulet_core::ChatPlatform::all() {
                        ui.selectable_value(
                            &mut self.chat_add_platform,
                            candidate,
                            candidate.label(),
                        );
                    }
                });
            let channel_hint = match self.chat_add_platform {
                rivulet_core::ChatPlatform::Twitch => self.tr("chat_channel_hint"),
                rivulet_core::ChatPlatform::Kick => self.tr("chat_channel_hint_kick"),
                rivulet_core::ChatPlatform::YouTube => self.tr("chat_channel_hint_youtube"),
            };
            ui.add(
                egui::TextEdit::singleline(&mut self.chat_add_channel)
                    .hint_text(channel_hint)
                    .desired_width(140.0),
            );
            let oauth_hint = match self.chat_add_platform {
                rivulet_core::ChatPlatform::Twitch => self.tr("chat_oauth_hint"),
                rivulet_core::ChatPlatform::YouTube => self.tr("chat_oauth_hint_youtube"),
                rivulet_core::ChatPlatform::Kick => self.tr("chat_token_hint_kick"),
            };
            ui.add(
                egui::TextEdit::singleline(&mut self.chat_add_token)
                    .password(true)
                    .hint_text(oauth_hint)
                    .desired_width(150.0),
            );
            // YouTube sends through the official Live Streaming API, which
            // bills a Data API key separately from the OAuth token. Both are
            // password fields and both go straight into the OS vault.
            if self.chat_add_platform == rivulet_core::ChatPlatform::YouTube {
                // Hints are read before the mutable borrow of the drafts, so
                // the translation lookup does not alias the field it fills.
                let api_key_hint = self.tr("chat_api_key_hint_youtube").to_owned();
                let live_chat_id_hint = self.tr("chat_live_chat_id_hint").to_owned();
                let quota_hint = self.tr("chat_youtube_quota_hint").to_owned();
                ui.add(
                    egui::TextEdit::singleline(&mut self.chat_add_api_key)
                        .password(true)
                        .hint_text(api_key_hint)
                        .desired_width(150.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.chat_youtube_live_chat_id)
                        .hint_text(live_chat_id_hint)
                        .desired_width(150.0),
                );
                ui.small(quota_hint);
            }
            if theme::accent_button(ui, self.tr("chat_account_add")).clicked() {
                self.apply_chat_add_account();
                if self.chat_add_error.is_none() {
                    self.store_chat_account_token();
                }
            }
        });
        if let Some(error) = &self.chat_add_error {
            let colors = theme::StatusColors::for_ui(ui);
            ui.colored_label(colors.warning, error);
        }

        // Stream-info editor: every platform keeps its own title/game draft
        // (#214), edited through the scope tabs; "apply to all" pushes each
        // platform's own values at once. Outcomes are per-platform (one
        // failure never hides the others).
        ui.add_space(4.0);
        ui.separator();
        ui.label(egui::RichText::new(self.tr("chat_info_title")).strong());
        let scope = self.chat_info_scope;
        let field_width = if scope.is_none() { 150.0 } else { 220.0 };
        let scopes: Vec<(Option<rivulet_core::InfoPlatform>, String)> =
            std::iter::once((None, self.tr("chat_info_scope_all").to_owned()))
                .chain(
                    rivulet_core::InfoPlatform::ALL
                        .into_iter()
                        .map(|p| (Some(p), p.label().to_owned())),
                )
                .collect();
        ui.horizontal_wrapped(|ui| {
            for (tab_scope, label) in &scopes {
                let configured = match tab_scope {
                    None => !self.chat_accounts.is_empty(),
                    Some(platform) => self.chat_accounts.iter().any(|a| {
                        rivulet_core::chat_info_platform_of_chat(a.platform) == Some(*platform)
                    }),
                };
                let selected = self.chat_info_scope == *tab_scope;
                let button = if selected {
                    egui::Button::new(egui::RichText::new(label.clone()).strong())
                } else {
                    egui::Button::new(label.clone())
                };
                if ui.add_enabled(configured, button).clicked() {
                    self.chat_info_scope = *tab_scope;
                }
            }
        });
        match scope {
            None => {
                // All-platforms view: one row per configured platform, each
                // editing that platform's own drafts.
                for platform in rivulet_core::InfoPlatform::ALL {
                    let configured = self.chat_accounts.iter().any(|a| {
                        rivulet_core::chat_info_platform_of_chat(a.platform) == Some(platform)
                    });
                    if !configured {
                        continue;
                    }
                    let idx = platform.index();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(format!("{}:", platform.label())).strong());
                        ui.label(self.tr("chat_info_field_title"));
                        let title_hint = self.tr("chat_info_hint_title").to_owned();
                        ui.add(
                            egui::TextEdit::singleline(&mut self.chat_info_title[idx])
                                .hint_text(title_hint)
                                .desired_width(field_width),
                        );
                        ui.label(self.tr("chat_info_field_game"));
                        let game_hint = self.tr("chat_info_hint_game").to_owned();
                        ui.add(
                            egui::TextEdit::singleline(&mut self.chat_info_game[idx])
                                .hint_text(game_hint)
                                .desired_width(field_width),
                        );
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !self.chat_info_busy && !self.chat_accounts.is_empty(),
                            egui::Button::new(self.tr("chat_info_apply_all")),
                        )
                        .clicked()
                    {
                        self.apply_chat_stream_info(None);
                    }
                    if self.chat_info_busy {
                        ui.spinner();
                        ui.label(self.tr("chat_info_busy"));
                    }
                });
            }
            Some(platform) => {
                let idx = platform.index();
                ui.horizontal_wrapped(|ui| {
                    ui.label(self.tr("chat_info_field_title"));
                    let title_hint = self.tr("chat_info_hint_title").to_owned();
                    ui.add(
                        egui::TextEdit::singleline(&mut self.chat_info_title[idx])
                            .hint_text(title_hint)
                            .desired_width(field_width),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(self.tr("chat_info_field_game"));
                    let game_hint = self.tr("chat_info_hint_game").to_owned();
                    ui.add(
                        egui::TextEdit::singleline(&mut self.chat_info_game[idx])
                            .hint_text(game_hint)
                            .desired_width(field_width),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    let label =
                        self.tr_fmt("chat_info_apply_platform", &[platform.label().to_owned()]);
                    if ui
                        .add_enabled(!self.chat_info_busy, egui::Button::new(label))
                        .clicked()
                    {
                        self.apply_chat_stream_info(Some(platform));
                    }
                    if self.chat_info_busy {
                        ui.spinner();
                        ui.label(self.tr("chat_info_busy"));
                    }
                });
            }
        }
        if let Some(error) = &self.chat_info_error {
            let colors = theme::StatusColors::for_ui(ui);
            ui.colored_label(colors.warning, error.clone());
        }
        if !self.chat_info_outcomes.is_empty() {
            let colors = theme::StatusColors::for_ui(ui);
            ui.horizontal_wrapped(|ui| {
                for (platform, outcome) in &self.chat_info_outcomes {
                    let (text, color) = if outcome.is_ok() {
                        (self.tr("chat_info_updated").to_owned(), colors.success)
                    } else {
                        (
                            match outcome {
                                rivulet_core::InfoUpdateOutcome::Failed(message) => {
                                    format!("{}: {}", platform.label(), message)
                                }
                                _ => platform.label().to_owned(),
                            },
                            colors.warning,
                        )
                    };
                    ui.colored_label(color, text);
                }
            });
        }

        // Connect/disconnect applies to every configured account at once;
        // the aggregate status line summarizes the multi-worker state.
        ui.horizontal_wrapped(|ui| {
            let state = self.chat_state;
            let is_connected = state == rivulet_core::ChatConnState::Connected;
            if is_connected {
                if theme::accent_button(ui, self.tr("chat_disconnect")).clicked() {
                    self.chat_action_pending = Some(ChatAction::Disconnect);
                }
            } else if theme::accent_button(ui, self.tr("chat_connect")).clicked() {
                self.chat_action_pending = Some(ChatAction::Connect);
            }
            let conn_text = match state {
                rivulet_core::ChatConnState::Connected => self.tr("chat_state_connected"),
                rivulet_core::ChatConnState::Disconnected => self.tr("chat_state_disconnected"),
                rivulet_core::ChatConnState::Off => self.tr("chat_state_off"),
            };
            ui.colored_label(
                if is_connected {
                    theme::StatusColors::for_ui(ui).success
                } else {
                    ui.visuals().weak_text_color()
                },
                conn_text,
            );
            ui.small(self.tr("chat_multi_hint"));
        });
        ui.add_space(4.0);

        // Alerts: the local ingestion queue is surfaced as chat entries. The
        // optional loopback webhook receiver (Settings) feeds the same queue;
        // the preview button adds one deterministic sample per alert kind so
        // the streamer can check the dock layout offline and GUI tests verify
        // the wiring.
        ui.horizontal_wrapped(|ui| {
            if theme::accent_button(ui, self.tr("alert_preview_button")).clicked() {
                self.alert_preview_dirty = true;
            }
            ui.small(self.tr("alert_dock_hint"));
        });

        // Twitch-only server requirement surfaced as soon as a worker sees
        // the notice: the bot account must be phone-verified before it can
        // send. Shown until reconnect so the streamer fixes the account.
        if self
            .chat_worker_multi
            .as_ref()
            .is_some_and(|w| w.phone_verification_required())
        {
            let colors = theme::StatusColors::for_ui(ui);
            ui.colored_label(colors.warning, self.tr("chat_phone_verification"));
        }

        // A spent YouTube API budget is a budget state, not a broken setup:
        // the reader keeps working and the notice says so.
        if self
            .chat_worker_multi
            .as_ref()
            .is_some_and(rivulet_core::MultiChat::any_quota_exhausted)
        {
            let colors = theme::StatusColors::for_ui(ui);
            ui.colored_label(colors.warning, self.tr("chat_youtube_read_only"));
        }

        // Message list (newest at the bottom, autoscroll to the last
        // message). Each line carries a platform badge from the tag the
        // parsers set, so combined traffic stays attributable; alerts keep
        // their platform when the ingestion source provides one.
        let reply_arrow = "\u{21a9}";
        let reply_tooltip = self.tr("chat_reply_tooltip").to_owned();
        let messages = std::mem::take(&mut self.chat_messages);
        let total = messages.len();
        let mut scroll_to_bottom = false;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .max_height(max_list_height)
            .show(ui, |ui| {
                for message in &messages {
                    let mut text = egui::RichText::new(message.user.as_str()).strong();
                    if let Some(rgb) = message.color.as_deref().and_then(color_to_egui) {
                        text = text.color(rgb);
                    }
                    if message.broadcaster {
                        text = text.underline();
                    }
                    ui.horizontal_wrapped(|ui| {
                        if let Some(platform) = message.platform {
                            ui.small(egui::RichText::new(format!("[{}]", platform.label())));
                        }
                        // Twitch Shared Chat: messages duplicated from another
                        // participating channel carry `source-room-id`; badge
                        // them so viewers can be attributed to their origin.
                        if let Some(source_room) = message.source_room_id.as_deref() {
                            // Resolve the numeric room id to a channel login
                            // in the background (cached); until the result
                            // lands the raw id renders — same shape, honest
                            // fallback.
                            if let Some(label) = self.shared_room_badge(source_room) {
                                ui.small(egui::RichText::new(format!("[\u{21aa} {label}]")))
                                    .on_hover_text(
                                        self.tr_fmt("chat_shared_chat_source_tooltip", &[label]),
                                    );
                            }
                        }
                        ui.label(text);
                        if message.action {
                            ui.label(egui::RichText::new(format!("*{}", message.text)).italics());
                        } else {
                            ui.label(&message.text);
                        }
                        // Twitch messages carry an `id=...` tag; offer a
                        // threaded reply so the bot answers that exact line.
                        if let Some(msg_id) = &message.id {
                            if theme::icon_button(ui, reply_arrow)
                                .on_hover_text(&reply_tooltip)
                                .clicked()
                            {
                                self.chat_reply_target = Some((
                                    message.user.clone(),
                                    message
                                        .platform
                                        .unwrap_or(rivulet_core::ChatPlatform::Twitch),
                                    msg_id.clone(),
                                ));
                            }
                        }
                    });
                }
                if total > 0 {
                    scroll_to_bottom = true;
                }
            });
        if scroll_to_bottom {
            // Keep the newest message visible; the stick_to_bottom option
            // already handles autoscroll while the user is at the bottom.
        }
        self.chat_messages = messages;
        if self.chat_messages.is_empty() && self.chat_state != rivulet_core::ChatConnState::Off {
            ui.small(self.tr("chat_empty"));
        }

        // Send input: a broadcast goes to every capable account at once.
        // Enabled while any worker is connected *and* able to send right now
        // (per-account readiness, credentials and rate limits are enforced
        // per platform; partial failures are reported below). Capability is
        // asked of the workers rather than guessed from the platform list, so
        // a read-only YouTube account keeps the input hidden while a fully
        // configured one gets it.
        let any_capable = !self.chat_sendable_platforms().is_empty();
        let can_send = self.chat_state == rivulet_core::ChatConnState::Connected && any_capable;
        if can_send {
            // When a reply target is armed, a banner names the message being
            // answered and the Send button enqueues a threaded reply instead
            // of a plain chat message.
            let reply_user = self
                .chat_reply_target
                .as_ref()
                .map(|(user, _, _)| user.clone());
            if let Some(user) = reply_user {
                let reply_label = self.tr_fmt("chat_reply_to", &[user]);
                let reply_cancel = self.tr("chat_reply_cancel").to_owned();
                ui.horizontal_wrapped(|ui| {
                    ui.small(egui::RichText::new(format!("\u{21a9} {reply_label}")).italics());
                    if theme::icon_button(ui, "\u{2715}")
                        .on_hover_text(reply_cancel)
                        .clicked()
                    {
                        self.cancel_chat_reply();
                    }
                });
            }
            // Send-budget line directly above the input: shows the tightest
            // budget across accounts, so throttling is visible *before* a
            // send is silently dropped on any platform. Rendered as an
            // explicitly wrapping label so a long German notice can never be
            // clipped at the right edge of a narrow dock column.
            if let Some((remaining, capacity, window_secs, platform)) =
                self.chat_rate_limit_detail()
            {
                let colors = theme::StatusColors::for_ui(ui);
                let budget = remaining.floor().max(0.0) as u64;
                let cap = capacity as u64;
                let tooltip = self.tr_fmt(
                    "chat_rate_window",
                    &[
                        capacity.to_string(),
                        window_secs.to_string(),
                        platform.to_owned(),
                    ],
                );
                if remaining < 1.0 {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(self.tr("chat_rate_limited"))
                                .small()
                                .color(colors.warning),
                        )
                        .wrap(),
                    )
                    .on_hover_text(tooltip);
                } else {
                    let low = budget <= cap.saturating_div(4);
                    let color = if low {
                        colors.warning
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    let label =
                        self.tr_fmt("chat_rate_budget", &[budget.to_string(), cap.to_string()]);
                    ui.add(
                        egui::Label::new(egui::RichText::new(label).small().color(color)).wrap(),
                    )
                    .on_hover_text(tooltip);
                }
            }
            // Per-platform outcome of the last broadcast (visible until the
            // next send): rejected legs are named so a read-only or
            // rate-limited account never fails silently.
            if !self.chat_last_send_outcomes.is_empty() {
                let failed: Vec<&str> = self
                    .chat_last_send_outcomes
                    .iter()
                    .filter(|(_, ok)| !ok)
                    .map(|(p, _)| p.label())
                    .collect();
                if !failed.is_empty() {
                    let colors = theme::StatusColors::for_ui(ui);
                    let detail = self.tr_fmt("chat_send_partial", &[failed.join(", ")]);
                    ui.add(
                        egui::Label::new(egui::RichText::new(detail).small().color(colors.warning))
                            .wrap(),
                    );
                }
            }
            let send_hint = self.tr("chat_send_hint");
            let send_button = self.tr("chat_send");
            ui.horizontal_wrapped(|ui| {
                let input = ui.add(
                    egui::TextEdit::singleline(&mut self.chat_input)
                        .hint_text(send_hint)
                        .desired_width((ui.available_width() - 70.0).max(120.0)),
                );
                let enter_pressed =
                    input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter_pressed || theme::accent_button(ui, send_button).clicked() {
                    self.submit_chat_input();
                }
            });
        } else if !any_capable && !self.chat_accounts.is_empty() {
            ui.small(self.tr("chat_read_only"));
        } else {
            ui.small(self.tr("chat_send_locked"));
        }

        // Overlay look: this is the scene layer's panel, not the dock list.
        // Folded by default so the dock stays compact until someone tunes it.
        // The labels are copied out first: `self.tr` borrows `self` while the
        // sliders borrow `self.chat_overlay` mutably.
        let overlay_title = self.tr("chat_overlay_title").to_owned();
        let scale_label = self.tr("chat_overlay_scale").to_owned();
        let lines_label = self.tr("chat_overlay_lines").to_owned();
        let opacity_label = self.tr("chat_overlay_opacity").to_owned();
        let limits_note = self.tr("chat_overlay_note").to_owned();
        ui.add_space(6.0);
        egui::CollapsingHeader::new(overlay_title)
            .id_salt("chat_overlay_look")
            .default_open(false)
            .show(ui, |ui| {
                ui.add(
                    egui::Slider::new(
                        &mut self.chat_overlay.font_scale,
                        rivulet_core::chat_overlay::MIN_FONT_SCALE
                            ..=rivulet_core::chat_overlay::MAX_FONT_SCALE,
                    )
                    .text(scale_label),
                );
                ui.add(
                    egui::Slider::new(
                        &mut self.chat_overlay.max_lines,
                        rivulet_core::chat_overlay::MIN_LINES
                            ..=rivulet_core::chat_overlay::MAX_LINES,
                    )
                    .text(lines_label),
                );
                ui.add(
                    egui::Slider::new(&mut self.chat_overlay.panel_opacity, 0..=100)
                        .suffix("%")
                        .text(opacity_label),
                );
                ui.small(limits_note);
            });
    }

    /// Empty the alerts dock list and the pending ingestion queue (the
    /// dock's Clear button; a standalone helper so tests can exercise it).
    pub(crate) fn clear_alert_events(&mut self) {
        self.alert_events.clear();
        self.alert_ingest.drain();
    }

    /// Render the dedicated alerts dock: every drained alert event from all
    /// ingestion sources (loopback webhook receiver, outbound EventSub,
    /// preview) in one live, bottom-anchored list. Each line carries the
    /// localized, provider-neutral alert text and the platform badge from
    /// the event's origin tag, so multi-platform traffic stays attributable.
    pub(crate) fn draw_alerts_dock(&mut self, ui: &mut egui::Ui, max_list_height: f32) {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(self.tr("alerts_dock_title")).strong());
            if ui.small_button(self.tr("alerts_dock_clear")).clicked() {
                self.clear_alert_events();
            }
        });
        ui.small(self.tr("alerts_dock_hint"));
        ui.separator();

        let events = std::mem::take(&mut self.alert_events);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .max_height(max_list_height)
            .show(ui, |ui| {
                for message in &events {
                    let mut text = egui::RichText::new(message.user.as_str()).strong();
                    if let Some(rgb) = message.color.as_deref().and_then(color_to_egui) {
                        text = text.color(rgb);
                    }
                    ui.horizontal_wrapped(|ui| {
                        if let Some(platform) = message.platform {
                            ui.small(egui::RichText::new(format!("[{}]", platform.label())));
                        }
                        ui.label(text);
                        ui.label(egui::RichText::new(&message.text).italics());
                    });
                }
            });
        self.alert_events = events;
        if self.alert_events.is_empty() {
            ui.small(self.tr("alerts_dock_empty"));
        }
    }

    pub(crate) fn handle_stream_key_actions(&mut self) {
        let account = self.stream_platform.label();
        let store = rivulet_core::StreamKeyStore::default();
        if self.stream_key_save_requested {
            self.stream_key_save_requested = false;
            self.stream_key_store_status = Some(match store.save(account, &self.stream_key) {
                Ok(()) => self.tr("stream_key_saved").to_owned(),
                Err(_) => self.tr("stream_key_store_unavailable").to_owned(),
            });
        }
        if self.stream_key_delete_requested {
            self.stream_key_delete_requested = false;
            self.stream_key_store_status = Some(match store.delete(account) {
                Ok(()) => self.tr("stream_key_deleted").to_owned(),
                Err(_) => self.tr("stream_key_store_unavailable").to_owned(),
            });
        }
    }

    /// Platform + preset combo boxes of the Stream workspace action bar.
    /// Extracted so the wide (right-aligned button) and the narrow (wrapped)
    /// action-bar layouts share the same selectors.
    pub(crate) fn draw_stream_platform_preset_selectors(&mut self, ui: &mut egui::Ui) {
        let mut platform = self.stream_platform;
        egui::ComboBox::from_id_salt("stream_platform")
            .selected_text(platform.label())
            .show_ui(ui, |ui| {
                for candidate in [
                    StreamPlatform::Twitch,
                    StreamPlatform::YouTube,
                    StreamPlatform::Kick,
                    StreamPlatform::Custom,
                ] {
                    if ui
                        .selectable_value(&mut platform, candidate, candidate.label())
                        .clicked()
                    {
                        self.stream_platform = candidate;
                        if let Some(url) = candidate.default_ingest_url() {
                            self.stream_ingest_url = url.to_owned();
                        }
                    }
                }
            });
        egui::ComboBox::from_id_salt("stream_preset")
            .selected_text(self.stream_preset.label())
            .show_ui(ui, |ui| {
                for preset in StreamPreset::all() {
                    ui.selectable_value(&mut self.stream_preset, *preset, preset.label());
                }
            });
    }

    pub(crate) fn draw_stream_view(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        self.handle_stream_key_actions();

        // Capture the usable viewport height before any widgets shrink the
        // available space: the chat list is docked (bounded) on this page.
        let chat_list_height = (ui.available_height() * 0.45).clamp(160.0, 460.0);

        let configured = self.stream_configured();

        // ── Action bar (Meld-style broadcast header): platform + preset on
        //    the left, the prominent start/stop button on the right. On
        //    narrow windows the bar wraps so the button stays reachable. ──
        let action_bar_wraps = ui.available_width() < STREAM_WORKSPACE_NARROW_WIDTH;
        if action_bar_wraps {
            ui.horizontal_wrapped(|ui| {
                self.draw_stream_platform_preset_selectors(ui);
                self.draw_stream_start_stop_button(ui, configured);
            });
        } else {
            ui.horizontal(|ui| {
                self.draw_stream_platform_preset_selectors(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.draw_stream_start_stop_button(ui, configured);
                });
            });
        }
        if !configured && !self.engine.is_streaming() {
            ui.colored_label(colors.warning, self.tr("stream_configure_first"));
        }
        if let Some(message) = &self.stream_status_message {
            ui.colored_label(colors.info, message);
        }
        if let Some(result) = &self.stream_probe_result {
            ui.label(match result {
                StreamProbeResult::Reachable => self.tr("stream_probe_reachable"),
                StreamProbeResult::Rejected(_) => self.tr("stream_probe_rejected"),
                StreamProbeResult::Unavailable(_) => self.tr("stream_probe_unavailable"),
            });
        }

        // ── Details: ingest URL, stream key, connection test, assistant.
        //    Hidden behind a collapsed header so the start/stop action stays
        //    one click away (automatically open while nothing is configured).
        egui::CollapsingHeader::new(self.tr("stream_config"))
            .id_salt("stream_config_details")
            .default_open(!configured)
            .show(ui, |ui| {
                // Wrapped rows: on narrow windows the label/input/button
                // rows flow onto a second line instead of clipping at the
                // right edge (controls must stay reachable).
                ui.horizontal_wrapped(|ui| {
                    ui.label(self.tr("stream_ingest"));
                    ui.add_enabled(
                        self.stream_platform == StreamPlatform::Custom,
                        egui::TextEdit::singleline(&mut self.stream_ingest_url),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(self.tr("stream_key"));
                    ui.add(egui::TextEdit::singleline(&mut self.stream_key).password(true));
                    if !self.stream_key.is_empty() {
                        ui.label(format!("••••{}", self.stream_key.chars().count().min(4)));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if theme::accent_button(ui, self.tr("stream_key_save")).clicked() {
                        self.stream_key_save_requested = true;
                    }
                    if theme::accent_button(ui, self.tr("stream_key_delete")).clicked() {
                        self.stream_key_delete_requested = true;
                    }
                    if let Some(status) = &self.stream_key_store_status {
                        ui.small(status);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let probe_enabled =
                        configured && !self.stream_probe_running && !self.engine.is_streaming();
                    if ui
                        .add_enabled(
                            probe_enabled,
                            egui::Button::new(self.tr("stream_test_connection")),
                        )
                        .clicked()
                    {
                        let url = self.stream_ingest_url.clone();
                        self.stream_probe_running = true;
                        self.stream_probe_result = None;
                        self.stream_status_message =
                            Some(self.tr("stream_probe_running").to_owned());
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let result = rivulet_core::stream::probe_ingest_reachability(
                                &url,
                                std::time::Duration::from_secs(5),
                            );
                            let _ = tx.send(result);
                        });
                        self.stream_probe_result =
                            rx.recv_timeout(std::time::Duration::from_millis(1)).ok();
                        if self.stream_probe_result.is_some() {
                            self.stream_probe_running = false;
                        }
                    }
                    if theme::accent_button(ui, self.tr("stream_setup_assistant")).clicked() {
                        self.setup_wizard_open = true;
                        self.setup_wizard_step = 0;
                    }
                    if self.setup_wizard_open {
                        ui.label(self.tr("stream_setup_assistant_active"));
                    }
                });
            });
        ui.small(self.tr("stream_m3_note"));

        // ── VOD track (issue #78): the copyright-safe third audio branch of
        //    the dual-output recording. Two explicit checkboxes keep the
        //    leakage-safety contract visible: `enabled` without `recorded`
        //    never reaches the live ingest, and the active() gate means the
        //    recording branch only appears when both are set. ──
        egui::CollapsingHeader::new(self.tr("stream_vod_section"))
            .id_salt("stream_vod_track")
            .default_open(false)
            .show(ui, |ui| {
                let mut vod_enabled = self.stream_vod_enabled;
                let mut vod_recorded = self.stream_vod_recorded;
                ui.checkbox(&mut vod_enabled, self.tr("stream_vod_enabled"));
                ui.add_enabled_ui(vod_enabled, |ui| {
                    ui.checkbox(&mut vod_recorded, self.tr("stream_vod_recorded"));
                });
                self.stream_vod_enabled = vod_enabled;
                self.stream_vod_recorded = vod_recorded;
                ui.small(self.tr("stream_vod_hint"));
                if !self.stream_vod_track().active() {
                    ui.small(self.tr("stream_vod_inactive"));
                }
            });

        // ── Restream targets (M6): additional platforms streamed
        //    simultaneously via the multi-target fan-out. ──
        self.draw_restream_section(ui);

        // ── Auto-clip (M6): chat-driven replay saves on spike / !clip. ──
        self.draw_auto_clip_section(ui);

        // ── Workspace: chat dock (left) | alerts dock (middle) | stream
        //    information (right). Both lists are bounded in height so they
        //    behave like docked panels on this page rather than growing the
        //    scroll area without end. On narrow windows the columns stack
        //    vertically so the chat connect/send controls never clip
        //    off-screen. ──
        ui.separator();
        let show_chat = self.chat_dock_visible;
        let show_alerts = self.alerts_dock_visible;
        if ui.available_width() >= STREAM_WORKSPACE_ALERTS_WIDTH {
            match (show_chat, show_alerts) {
                (true, true) => ui.columns(3, |cols| {
                    self.draw_chat_dock(&mut cols[0], chat_list_height);
                    self.draw_alerts_dock(&mut cols[1], chat_list_height);
                    self.draw_stream_information_panel(&mut cols[2], colors);
                }),
                (true, false) => ui.columns(2, |cols| {
                    self.draw_chat_dock(&mut cols[0], chat_list_height);
                    self.draw_stream_information_panel(&mut cols[1], colors);
                }),
                (false, true) => ui.columns(2, |cols| {
                    self.draw_alerts_dock(&mut cols[0], chat_list_height);
                    self.draw_stream_information_panel(&mut cols[1], colors);
                }),
                (false, false) => self.draw_stream_information_panel(ui, colors),
            }
        } else {
            if show_chat {
                self.draw_chat_dock(ui, chat_list_height);
                ui.separator();
            }
            if show_alerts {
                self.draw_alerts_dock(ui, chat_list_height);
                ui.separator();
            }
            self.draw_stream_information_panel(ui, colors);
        }

        // ── Compact audio: master fader + VU and monitoring; the detailed
        //    mixer (filters, EQ, per-track capture) stays in its own view. ──
        #[cfg(target_os = "linux")]
        self.draw_stream_audio_compact(ui, colors);
        #[cfg(not(target_os = "linux"))]
        {
            ui.separator();
            ui.small(self.tr("mixer_unavailable"));
        }
        // Inline per-source mixer strip (issue #154 Phase 2): the same shared
        // strip as the Record view, consistent per the design doc.
        self.draw_inline_audio_mixer(ui);

        self.draw_stream_setup_wizard(ui);
    }

    /// Right-hand column of the Stream workspace: stream health, target
    /// telemetry and the Discord presence card.
    pub(crate) fn draw_stream_information_panel(
        &mut self,
        ui: &mut egui::Ui,
        colors: &theme::StatusColors,
    ) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(self.tr("stream_information")).strong());
        ui.separator();
        self.draw_stream_health_panel(ui, *colors);
        ui.small(self.tr("stream_health_help"));
        self.draw_presence_status(ui);
    }

    /// Compact output/monitoring section at the bottom of the Stream
    /// workspace: monitoring toggles, monitor volume, master fader with the
    /// output VU meter, plus a shortcut into the full audio mixer view.
    /// (The audio mixer — and its fields — are Linux-only; other platforms
    /// render an "unavailable" hint instead.)
    #[cfg(target_os = "linux")]
    pub(crate) fn draw_stream_audio_compact(
        &mut self,
        ui: &mut egui::Ui,
        colors: &theme::StatusColors,
    ) {
        ui.separator();
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(self.tr("stream_output_monitoring")).strong());
            if theme::accent_button(ui, self.tr("stream_open_mixer")).clicked() {
                self.view = AppView::Mixer;
            }
        });

        let mut sys_mon = self.system_monitor;
        let mut mic_mon = self.mic_monitor;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut sys_mon, self.tr("monitoring_system"));
            ui.checkbox(&mut mic_mon, self.tr("monitoring_microphone"));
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
        });
        if sys_mon != self.system_monitor || mic_mon != self.mic_monitor {
            self.system_monitor = sys_mon;
            self.mic_monitor = mic_mon;
            if self.audio_preview {
                self.start_audio_capture();
            }
        }

        ui.horizontal_wrapped(|ui| {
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
            // Master output VU meter (level of the whole mix after the master
            // volume is applied).
            let peak = f32::from_bits(self.audio_peak.load(Ordering::SeqCst)).clamp(0.0, 1.0);
            let db = if peak > 0.0 {
                20.0 * peak.log10()
            } else {
                -96.0
            };
            ui.add(
                egui::ProgressBar::new(peak)
                    .desired_width(180.0)
                    .text(self.tr_fmt("output_vu", &[format!("{db:.1}")])),
            );
            if let Some(status) = &self.audio_status {
                ui.colored_label(colors.error, status);
            }
            if let Some(warning) = &self.audio_warning {
                ui.colored_label(colors.warning, warning);
            }
        });
    }
}
