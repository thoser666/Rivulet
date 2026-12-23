//! Scenes view — drawing code split out of `src/app.rs`.
//!
//! Pure move: every method body is unchanged, the state still lives on
//! `RivuletApp` and the view is entered through `draw_scenes_view`.

use super::super::*;

impl RivuletApp {
    pub(crate) fn draw_scenes_view(&mut self, ui: &mut egui::Ui, colors: &theme::StatusColors) {
        // Ctrl/Cmd+F focuses the dock's search box (issue #351); shared with the
        // Live workspace, so the key works wherever the dock is drawn.
        self.focus_scene_search_on_shortcut(ui);
        if self.scene_transition.is_active() {
            let progress = self.scene_transition.progress_at(Instant::now());
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
            if progress < 1.0 {
                ui.add(egui::ProgressBar::new(progress).text(self.tr("transition_in_progress")));
            } else {
                self.scene_transition.clear();
            }
        }
        let active = if self.studio_mode.enabled() {
            self.studio_mode.preview()
        } else {
            self.scenes.active()
        };
        let active_name = active
            .and_then(|id| self.scenes.get(id))
            .map(|s| s.name.clone())
            .unwrap_or_else(|| self.tr("scenes_no_scenes").to_string());
        ui.label(
            egui::RichText::new(self.tr_fmt(
                if self.studio_mode.enabled() {
                    "studio_preview_label"
                } else {
                    "scenes_active_label"
                },
                &[active_name],
            ))
            .strong()
            .color(colors.success),
        );

        let mut studio_enabled = self.studio_mode.enabled();
        if ui
            .checkbox(&mut studio_enabled, self.tr("studio_mode"))
            .changed()
        {
            self.studio_mode
                .set_enabled(studio_enabled, self.scenes.active());
            self.scene_status = Some(
                self.tr(if studio_enabled {
                    "studio_mode_enabled"
                } else {
                    "studio_mode_disabled"
                })
                .to_string(),
            );
        }
        if self.studio_mode.enabled() {
            let program_name = self
                .studio_mode
                .program()
                .and_then(|id| self.scenes.get(id))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "—".to_string());
            let preview_name = self
                .studio_mode
                .preview()
                .and_then(|id| self.scenes.get(id))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "—".to_string());
            ui.horizontal(|ui| {
                ui.label(self.tr_fmt("studio_program_label", std::slice::from_ref(&program_name)));
                ui.label(self.tr_fmt("studio_preview_label", std::slice::from_ref(&preview_name)));
                let take = theme::accent_button(ui, self.tr("studio_take"))
                    .on_hover_text(self.tr("studio_take_hint"));
                if take.clicked() {
                    self.take_studio_preview();
                }
            });
        }

        let name_hint = self.tr("scenes_name_placeholder");
        let add_label = self.tr("scenes_add").to_owned();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.scene_name_input).hint_text(name_hint));
            if theme::accent_button(ui, add_label).clicked() {
                let name = self.scene_name_input.trim().to_string();
                if !name.is_empty() {
                    self.scenes.add(rivulet_core::Scene::new(name.clone()));
                    self.scene_status = Some(self.tr_fmt("scenes_added", &[name]));
                    self.scene_name_input.clear();
                }
            }
            let switch_back_response = ui
                .add_enabled(
                    active.is_some() && !self.studio_mode.enabled(),
                    egui::Button::new(self.tr("scenes_switch_back")),
                )
                .on_hover_text(self.tr("scenes_switch_back"));
            theme::paint_interaction_stroke(ui, &switch_back_response);
            let switched_back = switch_back_response.clicked();
            if switched_back && self.switch_scene_back() {
                self.scene_status = None;
            }
        });

        ui.horizontal(|ui| {
            ui.label(self.tr("transition"));
            egui::ComboBox::from_id_salt("scene_transition_kind")
                .selected_text(self.transition_kind.label())
                .show_ui(ui, |ui| {
                    for kind in rivulet_core::TransitionKind::ALL {
                        if ui
                            .selectable_label(self.transition_kind == kind, kind.label())
                            .clicked()
                        {
                            self.transition_kind = kind;
                        }
                    }
                });
            if self.transition_kind == rivulet_core::TransitionKind::Fade {
                let duration_label = self.tr("transition_duration").to_owned();
                ui.add(
                    egui::Slider::new(&mut self.transition_duration_ms, 50..=5000)
                        .text(duration_label),
                );
            }
        });

        ui.horizontal(|ui| {
            let undo_response = ui
                .add_enabled(
                    self.scenes.can_undo(),
                    egui::Button::new(self.tr("scenes_undo")),
                )
                .on_hover_text(self.tr("scenes_undo_hint"));
            theme::paint_interaction_stroke(ui, &undo_response);
            if undo_response.clicked() {
                self.scenes.undo();
            }
            let redo_response = ui
                .add_enabled(
                    self.scenes.can_redo(),
                    egui::Button::new(self.tr("scenes_redo")),
                )
                .on_hover_text(self.tr("scenes_redo_hint"));
            theme::paint_interaction_stroke(ui, &redo_response);
            if redo_response.clicked() {
                self.scenes.redo();
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.tr("scenes_collection"));
            ui.text_edit_singleline(&mut self.scene_collection_input);
            if theme::accent_button(ui, self.tr("scenes_collection")).clicked()
                && !self.scene_collection_input.trim().is_empty()
            {
                self.scenes
                    .set_collection(self.scene_collection_input.trim());
            }
            ui.label(self.tr("scenes_profile"));
            ui.text_edit_singleline(&mut self.scene_profile_input);
            if theme::accent_button(ui, self.tr("scenes_profile")).clicked()
                && !self.scene_profile_input.trim().is_empty()
            {
                self.scenes.set_profile(self.scene_profile_input.trim());
            }
            if theme::accent_button(ui, self.tr("scenes_export")).clicked() {
                self.export_scene_collection();
            }
            if theme::accent_button(ui, self.tr("scenes_import")).clicked() {
                self.import_scene_collection();
            }
            let obs_import = theme::accent_button(ui, self.tr("scenes_import_obs"))
                .on_hover_text(self.tr("scenes_import_obs_hint"));
            if obs_import.clicked() {
                self.import_obs_collection();
            }
            // Only meaningful once a collection was imported: it reads the
            // same file again and reports what changed in OBS since then.
            let obs_recheck = ui
                .add_enabled(
                    self.last_obs_import.is_some(),
                    egui::Button::new(self.tr("scenes_obs_recheck")),
                )
                .on_hover_text(self.tr("scenes_obs_recheck_hint"));
            theme::paint_interaction_stroke(ui, &obs_recheck);
            if obs_recheck.clicked() {
                self.check_obs_import_file();
            }
        });
        ui.label(format!(
            "{} / {}",
            self.scenes.collection(),
            self.scenes.profile()
        ));

        if let Some(active_id) = self.scenes.active() {
            let current = self
                .hotkeys
                .scene_hotkeys
                .get(&active_id)
                .copied()
                .unwrap_or_else(|| HotkeyBinding::plain(self.scene_hotkey_key));
            ui.horizontal(|ui| {
                ui.label(self.tr("scenes_hotkey"));
                egui::ComboBox::from_id_salt("scene_hotkey_key")
                    .selected_text(key_name(current.key))
                    .show_ui(ui, |ui| {
                        for key in [
                            egui::Key::F1,
                            egui::Key::F2,
                            egui::Key::F3,
                            egui::Key::F4,
                            egui::Key::F5,
                            egui::Key::F6,
                            egui::Key::F7,
                            egui::Key::F8,
                        ] {
                            ui.selectable_value(&mut self.scene_hotkey_key, key, key_name(key));
                        }
                    });
                if theme::accent_button(ui, self.tr("scenes_assign_hotkey")).clicked() {
                    self.hotkeys
                        .scene_hotkeys
                        .insert(active_id, HotkeyBinding::plain(self.scene_hotkey_key));
                    self.scene_status = Some(self.tr("scenes_hotkey_assigned").to_owned());
                }
            });
        }
        let auto_switch_label = self.tr("scenes_auto_switch").to_owned();
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.auto_switch_enabled, auto_switch_label);
            ui.text_edit_singleline(&mut self.auto_switch_window_input);
            if theme::accent_button(ui, self.tr("scenes_add_auto_switch")).clicked() {
                if let Some(active_id) = self.scenes.active() {
                    let title = self.auto_switch_window_input.trim().to_string();
                    if !title.is_empty() {
                        self.auto_switch_rules.push((title, active_id));
                        self.auto_switch_window_input.clear();
                    }
                }
            }
        });

        ui.horizontal(|ui| {
            let setup_response = theme::accent_button(ui, self.tr("gaming_setup_open"));
            if setup_response.clicked() {
                self.open_gaming_setup();
            }
            let snapshot_response = theme::accent_button(ui, self.tr("scenes_save_snapshot"))
                .on_hover_text(self.tr("scenes_save_snapshot_hint"));
            if snapshot_response.clicked() {
                self.save_scene_snapshot();
            }
        });
        let composition_label = self.tr("scene_composition_toggle").to_owned();
        let composition_hint = self.tr("scene_composition_hint").to_owned();
        ui.checkbox(&mut self.compose_scene, composition_label)
            .on_hover_text(composition_hint);

        self.draw_scene_dock(ui, colors, active);

        if let Some(status) = &self.scene_status {
            ui.colored_label(colors.info, status);
        }
    }

    pub(crate) fn export_scene_collection(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("rivulet-scenes.json")
            .save_file()
        else {
            return;
        };
        match self
            .scenes
            .export_json()
            .and_then(|json| std::fs::write(&path, json).map_err(serde_json::Error::io))
        {
            Ok(()) => {
                self.scene_status =
                    Some(self.tr_fmt("scenes_exported", &[path.display().to_string()]))
            }
            Err(error) => {
                self.scene_status = Some(self.tr_fmt("scenes_export_failed", &[error.to_string()]))
            }
        }
    }

    pub(crate) fn import_scene_collection(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|json| {
                rivulet_core::SceneManager::import_json(&json).map_err(|error| error.to_string())
            }) {
            Ok(manager) => {
                self.scenes = manager;
                // The selection names IDs of the previous collection, and a
                // staged compound step would restore a collection that is no
                // longer loaded.
                self.scene_selection.clear();
                self.scene_visible_ids.clear();
                self.compound_undo.clear();
                self.compound_redo.clear();
                self.scene_status =
                    Some(self.tr_fmt("scenes_imported", &[path.display().to_string()]));
            }
            Err(error) => self.scene_status = Some(self.tr_fmt("scenes_import_failed", &[error])),
        }
    }

    /// Open the file dialog for an OBS Studio scene collection and stage the
    /// import behind its report modal (#367).
    pub(crate) fn import_obs_collection(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        self.stage_obs_import(&path);
    }

    /// Read and map an OBS collection file without touching the live state.
    ///
    /// Split from `import_obs_collection` so tests can drive the staging path
    /// without a file dialog. A broken file reports through `scene_status`
    /// and stages nothing, mirroring the CLI's honesty rule.
    pub(crate) fn stage_obs_import(&mut self, path: &std::path::Path) {
        match rivulet_core::import_file(path) {
            Ok(import) => {
                self.pending_obs_import = Some(ObsImportPending {
                    path: path.to_owned(),
                    import,
                });
                // Every staged file starts in replace mode, the safe default.
                self.obs_import_merge = false;
            }
            Err(error) => {
                self.scene_status = Some(self.tr_fmt("obs_import_failed", &[error.to_string()]));
            }
        }
    }

    /// Export the active scene (or Studio Mode Preview) as a deterministic PNG.
    ///
    /// The exported image represents the current scene layout. Native browser
    /// pixels (if a frame is available) are composited into Browser layers;
    /// the remaining source kinds fall back to their stable tile color until
    /// their platform renderers are wired into the snapshot pipeline.
    pub(crate) fn save_scene_snapshot(&mut self) {
        let scene_id = if self.studio_mode.enabled() {
            self.studio_mode.preview()
        } else {
            self.scenes.active()
        };
        let Some(scene_id) = scene_id else {
            self.scene_status = Some(self.tr("scenes_snapshot_no_scene").to_owned());
            return;
        };
        let Some(scene) = self.scenes.get(scene_id) else {
            self.scene_status = Some(self.tr("scenes_snapshot_no_scene").to_owned());
            return;
        };
        let scene_name = scene.name.clone();
        let mut snapshot = rivulet_core::SceneSnapshot::from_scene(
            scene,
            &self.source_manager,
            self.scenes.collection(),
            self.scenes.profile(),
        );
        // Attach native browser pixels per source, so exported snapshots render
        // each browser layer from its own source's newest frame.
        snapshot.attach_frames(&|source_id| {
            let frame = self
                .source_manager
                .get_source(source_id)?
                .browser
                .as_ref()?
                .latest_frame()?;
            rivulet_core::SnapshotFrame::new(frame.width, frame.height, frame.rgba.clone())
        });
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG image", &["png"])
            .set_file_name(format!(
                "rivulet-scene-{}.png",
                sanitize_file_name(&scene_name)
            ))
            .save_file()
        else {
            return;
        };
        let image =
            image::RgbaImage::from_raw(snapshot.width, snapshot.height, snapshot.render_rgba())
                .expect("SceneSnapshot::render_rgba must match its dimensions");
        match image.save_with_format(&path, image::ImageFormat::Png) {
            Ok(()) => {
                self.scene_status =
                    Some(self.tr_fmt("scenes_snapshot_saved", &[path.display().to_string()]));
            }
            Err(error) => {
                self.scene_status =
                    Some(self.tr_fmt("scenes_snapshot_failed", &[error.to_string()]));
            }
        }
    }

    /// Move back to the previous scene, reporting `SceneSwitch` like every
    /// other scene change.
    pub(crate) fn switch_scene_back(&mut self) -> bool {
        if self.scenes.switch_back() {
            self.telemetry
                .record(rivulet_core::TelemetryEvent::SceneSwitch);
            true
        } else {
            false
        }
    }
}
