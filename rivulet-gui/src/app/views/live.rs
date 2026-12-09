//! Live workspace — drawing code split out of `src/app.rs`.
//!
//! Pure move: every method body is unchanged, the state still lives on
//! `RivuletApp` and the view is entered through `draw_live_view`.

use super::super::*;

impl RivuletApp {
    /// The live workspace (approved follow-up to #366): the picture that is on
    /// air, the scene switcher, the mixer and the record/stream bar on one page.
    /// OBS's main window is the reference; the detail tabs keep the per-area
    /// configuration, and this view only composes the widgets they already own
    /// rather than growing a second code path for any of them.
    pub(crate) fn draw_live_view(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        self.focus_scene_search_on_shortcut(ui);

        // Two different questions: where a switch in the dock points (the studio
        // preview while composing) and what the engine actually sends (the
        // program scene). Keeping them apart is what keeps Studio Mode honest.
        let studio = self.studio_mode.enabled();
        let switch_target = if studio {
            self.studio_mode.preview()
        } else {
            self.scenes.active()
        };
        let switch_name = switch_target
            .and_then(|id| self.scenes.get(id))
            .map(|scene| scene.name.clone())
            .unwrap_or_else(|| self.tr("scenes_no_scenes").to_string());
        let mut header = self.tr_fmt(
            if studio {
                "studio_preview_label"
            } else {
                "scenes_active_label"
            },
            std::slice::from_ref(&switch_name),
        );
        if studio {
            let program_name = self
                .studio_mode
                .program()
                .and_then(|id| self.scenes.get(id))
                .map(|scene| scene.name.clone())
                .unwrap_or_else(|| "—".to_string());
            header.push_str(" · ");
            header.push_str(
                &self.tr_fmt("studio_program_label", std::slice::from_ref(&program_name)),
            );
        }
        ui.label(egui::RichText::new(header).strong().color(colors.success));

        // ── Broadcast bar ─────────────────────────────────────────────────
        // Both session toggles stay reachable without scrolling, which is the
        // point of a workspace during a running show.
        let recording = self.any_recording_active();
        let recording_label = if recording {
            format!("⏹ {}", self.tr("stop_recording"))
        } else {
            format!(
                "⏺ {} [{}]",
                self.tr("start_recording"),
                self.hotkeys.label_for("record")
            )
        };
        let configured = self.stream_configured();
        let mut toggle_recording = false;
        let mut take = false;
        ui.horizontal_wrapped(|ui| {
            let response = ui.add(
                egui::Button::new(egui::RichText::new(recording_label).strong())
                    .min_size(egui::vec2(170.0, 42.0)),
            );
            theme::paint_interaction_stroke(ui, &response);
            if response.clicked() {
                toggle_recording = true;
            }
            self.draw_stream_start_stop_button(ui, configured);
            if studio {
                let response = theme::accent_button(ui, self.tr("studio_take"))
                    .on_hover_text(self.tr("studio_take_hint"));
                if response.clicked() {
                    take = true;
                }
            }
        });
        if toggle_recording {
            if recording {
                self.stop_active_recording();
            } else {
                self.start_active_recording();
            }
        }
        if take {
            self.take_studio_preview();
        }
        if let Some(status) = &self.record_status {
            ui.colored_label(colors.info, status);
        }
        if let Some(status) = &self.stream_status_message {
            ui.colored_label(colors.info, status);
        }
        if let Some(error) = &self.last_error {
            ui.colored_label(colors.error, error);
        }

        // ── Workspace ─────────────────────────────────────────────────────
        // The Live workspace has to work in an 800x600 window without
        // scrolling, so the remaining box is split instead of stacked: picture
        // and scene dock side by side on top, the mixer as a strip below. Only
        // the dock and the mixer scroll inside themselves, the page does not.
        // The broadcast bar drawn above stays on screen.
        ui.separator();
        let spacing = ui.spacing().item_spacing.y;
        let available = ui.available_size();
        let workspace = egui::vec2(available.x.max(1.0), available.y.max(1.0));
        if live_workspace_needs_scroll(available.y, spacing) {
            // A small window or a stack of status/error lines leaves too little
            // height for the layout, so the page's scrolling comes back instead
            // of cutting the mixer off. The content keeps its minimum height, so
            // the strips stay readable while the page scrolls.
            let fallback = egui::vec2(
                workspace.x,
                live_workspace_min_height(spacing).max(workspace.y),
            );
            egui::ScrollArea::vertical()
                .id_salt("live_workspace_fallback")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.draw_live_workspace(ui, colors, switch_target, fallback);
                });
        } else {
            self.draw_live_workspace(ui, colors, switch_target, workspace);
        }
    }

    /// Lay out the Live workspace (picture, scene dock, mixer) inside `size`.
    ///
    /// Split out of [`Self::draw_live_view`] so the small-window fallback can
    /// draw the same layout at its minimum height inside a scroll area, instead
    /// of growing a second code path for the same regions.
    pub(crate) fn draw_live_workspace(
        &mut self,
        ui: &mut egui::Ui,
        colors: &theme::StatusColors,
        switch_target: Option<uuid::Uuid>,
        size: egui::Vec2,
    ) {
        let spacing = ui.spacing().item_spacing.y;
        let mixer_height = (size.y * 0.3).clamp(LIVE_MIXER_MIN_HEIGHT, 170.0);
        let dock_width = (size.x * 0.32).clamp(170.0, 280.0);
        let top_height = (size.y - mixer_height - spacing).max(80.0);
        let picture_width = (size.x - dock_width - spacing).max(80.0);
        // 56 px stay free for the preview's title and status line plus the
        // composition toggle; the dock loses only its own header.
        let picture_height = (top_height - 56.0).max(60.0);
        let dock_height = (top_height - 30.0).max(60.0);

        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(picture_width, top_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.draw_recording_preview_sized(ui, picture_width, Some(picture_height));
                    let composition_label = self.tr("scene_composition_toggle").to_owned();
                    let composition_hint = self.tr("scene_composition_hint").to_owned();
                    ui.checkbox(&mut self.compose_scene, composition_label)
                        .on_hover_text(composition_hint);
                },
            );
            // The same dock as the Scenes view, including multi-select, so
            // switching and selection rules cannot drift between the places.
            ui.allocate_ui_with_layout(
                egui::vec2(dock_width, top_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.separator();
                    ui.label(egui::RichText::new(self.tr("nav_scenes")).strong());
                    egui::ScrollArea::vertical()
                        .id_salt("live_scene_dock")
                        .max_height(dock_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            self.draw_scene_dock(ui, colors, switch_target);
                        });
                },
            );
        });
        ui.allocate_ui_with_layout(
            egui::vec2(size.x, mixer_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("live_mixer_scroll")
                    .max_height((mixer_height - 4.0).max(40.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.draw_inline_audio_mixer(ui);
                    });
            },
        );
    }

    pub(crate) fn any_recording_active(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.is_recording || self.is_aux_recording
        }
        #[cfg(target_os = "windows")]
        {
            self.is_windows_recording || self.is_aux_recording
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            self.is_aux_recording
        }
    }

    pub(crate) fn start_active_recording(&mut self) {
        #[cfg(target_os = "windows")]
        self.start_windows_recording();
        #[cfg(target_os = "linux")]
        self.start_linux_recording();
    }

    pub(crate) fn stop_active_recording(&mut self) {
        #[cfg(target_os = "windows")]
        self.stop_windows_recording();
        #[cfg(target_os = "linux")]
        self.stop_linux_recording();
        self.is_paused = false;
        self.is_muted = false;
    }
}
