//! Scene collection and profile manager ([#525](https://github.com/thoser666/Rivulet/issues/525)).
//!
//! The manager is a modal dialog on top of the active view, reachable from the
//! Scenes view and from the Profile / Scene collection menus (#526). All
//! operations go through the core [`rivulet_core::WorkspaceStore`]; switching
//! is refused while recording or streaming and applies the target collection
//! atomically with empty undo/redo history.

use super::super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceDialogAction {
    CreateCollection,
    RenameCollection,
    DuplicateCollection,
    DeleteCollection,
    SwitchCollection,
    ExportCollection,
    ImportCollection,
    ImportObsCollection,
    CreateProfile,
    RenameProfile,
    DuplicateProfile,
    DeleteProfile,
    SwitchProfile,
    ExportProfiles,
}

impl RivuletApp {
    /// Name of the active scene collection, falling back to the live scene
    /// manager before the first workspace migration has run.
    pub(crate) fn active_collection_name(&self) -> String {
        self.workspace
            .active_collection()
            .map(|entry| entry.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| self.scenes.collection().to_owned())
    }

    /// Name of the active profile, falling back to the live scene manager.
    pub(crate) fn active_profile_name(&self) -> String {
        self.workspace
            .active_profile()
            .map(|entry| entry.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| self.scenes.profile().to_owned())
    }

    /// Migrate a legacy app blob (no workspace store) into one collection and
    /// one profile that carry the existing live scene state.
    pub(crate) fn migrate_workspace_from_legacy(&mut self) {
        if !self.workspace.collections().is_empty() || !self.workspace.profiles().is_empty() {
            return;
        }
        let live_collection = self.scenes.collection().trim().to_owned();
        let collection_name = if live_collection.is_empty() {
            self.tr("workspace_default_collection").to_owned()
        } else {
            live_collection
        };
        let live_profile = self.scenes.profile().trim().to_owned();
        let profile_name = if live_profile.is_empty() {
            self.tr("workspace_default_profile").to_owned()
        } else {
            live_profile
        };
        let mut entry = rivulet_core::SceneCollection::new(collection_name);
        entry.scenes = self.scenes.clone();
        entry.scenes.clear_history();
        entry.sources = self.source_manager.clone();
        entry.sources.clear_history();
        entry.transition_kind = self.transition_kind;
        entry.transition_duration_ms = self.transition_duration_ms;
        entry.auto_switch_rules = self.auto_switch_rules.clone();
        entry.auto_switch_enabled = self.auto_switch_enabled;
        let collection_id = self.workspace.push_collection(entry);
        let profile_id = self
            .workspace
            .push_profile(rivulet_core::Profile::new(profile_name));
        self.workspace_selected_collection = Some(collection_id);
        self.workspace_selected_profile = Some(profile_id);
    }

    /// Write the live collection state into the active workspace entry so a
    /// switch, save or export sees the latest edits.
    pub(crate) fn sync_workspace_from_live(&mut self) {
        self.migrate_workspace_from_legacy();
        let Some(id) = self.workspace.active_collection_id() else {
            return;
        };
        let profile_name = self.active_profile_name();
        let Some(entry) = self.workspace.collection_mut(id) else {
            return;
        };
        let collection_name = entry.name.clone();
        entry.scenes = self.scenes.clone();
        entry.scenes.clear_history();
        entry
            .scenes
            .set_context_names(collection_name.clone(), profile_name.clone());
        entry.sources = self.source_manager.clone();
        entry.sources.clear_history();
        entry.transition_kind = self.transition_kind;
        entry.transition_duration_ms = self.transition_duration_ms;
        entry.auto_switch_rules = self.auto_switch_rules.clone();
        entry.auto_switch_enabled = self.auto_switch_enabled;
        self.scenes.set_context_names(collection_name, profile_name);
    }

    /// Replace the live collection, its sources and scene state with the
    /// stored target and start with empty undo/redo history and selections.
    pub(crate) fn load_collection_into_live(&mut self, id: uuid::Uuid) -> bool {
        let Some(entry) = self.workspace.collection(id).cloned() else {
            return false;
        };
        let profile_name = self.active_profile_name();
        self.scenes = entry.scenes;
        self.scenes.set_context_names(entry.name, profile_name);
        self.scenes.clear_history();
        self.source_manager = entry.sources;
        self.source_manager.clear_history();
        self.transition_kind = entry.transition_kind;
        self.transition_duration_ms = entry.transition_duration_ms;
        self.auto_switch_rules = entry.auto_switch_rules;
        self.auto_switch_enabled = entry.auto_switch_enabled;
        self.scene_selection.clear();
        self.scene_visible_ids.clear();
        self.compound_undo.clear();
        self.compound_redo.clear();
        self.scene_drag = None;
        self.scene_item_clipboard = None;
        self.selected_composition_source = None;
        self.pending_scene_warning = None;
        self.pending_obs_import = None;
        self.obs_import_merge = false;
        self.scene_transition.clear();
        let studio_enabled = self.studio_mode.enabled();
        self.studio_mode.set_enabled(false, None);
        self.studio_mode
            .set_enabled(studio_enabled, self.scenes.active());
        true
    }

    /// Load the active collection entry into the live state (restore path).
    pub(crate) fn load_active_collection_into_live(&mut self) {
        let Some(id) = self.workspace.active_collection_id() else {
            return;
        };
        if self.load_collection_into_live(id) {
            self.workspace_selected_collection = Some(id);
            self.workspace_selected_profile = self.workspace.active_profile_id();
        }
    }

    /// Report repaired workspace entries on startup without blocking it.
    pub(crate) fn handle_workspace_repairs(&mut self, issues: &[rivulet_core::WorkspaceIssue]) {
        if issues.is_empty() {
            return;
        }
        tracing::warn!(
            count = issues.len(),
            issues = ?issues,
            "Workspace store was repaired on load"
        );
        self.workspace_warning =
            Some(self.tr_fmt("workspace_repaired_warning", &[issues.len().to_string()]));
    }

    /// Switch the active scene collection. Refused with a visible message
    /// while recording or streaming; applies the target atomically and starts
    /// with empty undo/redo history.
    pub(crate) fn switch_collection(&mut self, id: uuid::Uuid) -> bool {
        self.migrate_workspace_from_legacy();
        if self.workspace.collection(id).is_none() {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return false;
        }
        if self.workspace.active_collection_id() == Some(id) {
            self.sync_workspace_from_live();
            return true;
        }
        if self.update_install_blocked() {
            self.scene_status = Some(self.tr("workspace_switch_blocked_output").to_owned());
            return false;
        }
        self.sync_workspace_from_live();
        if let Err(error) = self.workspace.switch_collection(id) {
            self.scene_status =
                Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
            return false;
        }
        if !self.load_collection_into_live(id) {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return false;
        }
        self.last_obs_import = None;
        self.workspace_selected_collection = Some(id);
        self.workspace_collection_name = self.active_collection_name();
        let name = self.active_collection_name();
        self.scene_status = Some(self.tr_fmt("workspace_collection_switched", &[name]));
        true
    }

    /// Switch the active profile. Refused while recording or streaming; the
    /// active collection keeps its scenes and starts with empty history.
    pub(crate) fn switch_profile(&mut self, id: uuid::Uuid) -> bool {
        self.migrate_workspace_from_legacy();
        if self.workspace.profile(id).is_none() {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return false;
        }
        if self.workspace.active_profile_id() == Some(id) {
            self.sync_workspace_from_live();
            return true;
        }
        if self.update_install_blocked() {
            self.scene_status = Some(self.tr("workspace_switch_blocked_output").to_owned());
            return false;
        }
        self.sync_workspace_from_live();
        if let Err(error) = self.workspace.switch_profile(id) {
            self.scene_status =
                Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
            return false;
        }
        let profile_name = self.active_profile_name();
        let collection_name = self.active_collection_name();
        if let Some(active_id) = self.workspace.active_collection_id() {
            if let Some(entry) = self.workspace.collection_mut(active_id) {
                entry
                    .scenes
                    .set_context_names(collection_name.clone(), profile_name.clone());
            }
        }
        self.scenes
            .set_context_names(collection_name, profile_name.clone());
        self.scenes.clear_history();
        self.source_manager.clear_history();
        self.compound_undo.clear();
        self.compound_redo.clear();
        self.workspace_selected_profile = Some(id);
        self.workspace_profile_name = profile_name.clone();
        self.scene_status = Some(self.tr_fmt("workspace_profile_switched", &[profile_name]));
        true
    }

    /// Create a collection and switch to it when no output blocks the switch.
    pub(crate) fn create_workspace_collection(&mut self, name: &str) -> uuid::Uuid {
        self.migrate_workspace_from_legacy();
        let trimmed = name.trim();
        let final_name = if trimmed.is_empty() {
            format!(
                "{} {}",
                self.tr("workspace_default_collection"),
                self.workspace.collections().len() + 1
            )
        } else {
            trimmed.to_owned()
        };
        self.sync_workspace_from_live();
        let id = self.workspace.create_collection(final_name);
        self.workspace_selected_collection = Some(id);
        if self.switch_collection(id) {
            let name = self.active_collection_name();
            self.scene_status = Some(self.tr_fmt("workspace_collection_created", &[name]));
        }
        id
    }

    /// Create a profile and switch to it when no output blocks the switch.
    pub(crate) fn create_workspace_profile(&mut self, name: &str) -> uuid::Uuid {
        self.migrate_workspace_from_legacy();
        let trimmed = name.trim();
        let final_name = if trimmed.is_empty() {
            format!(
                "{} {}",
                self.tr("workspace_default_profile"),
                self.workspace.profiles().len() + 1
            )
        } else {
            trimmed.to_owned()
        };
        self.sync_workspace_from_live();
        let id = self.workspace.create_profile(final_name);
        self.workspace_selected_profile = Some(id);
        if self.switch_profile(id) {
            let name = self.active_profile_name();
            self.scene_status = Some(self.tr_fmt("workspace_profile_created", &[name]));
        }
        id
    }

    /// Duplicate a collection (fresh id, independent copy) without switching.
    pub(crate) fn duplicate_workspace_collection(
        &mut self,
        id: Option<uuid::Uuid>,
    ) -> Option<uuid::Uuid> {
        self.migrate_workspace_from_legacy();
        let target = id
            .or(self.workspace_selected_collection)
            .or(self.workspace.active_collection_id())?;
        self.sync_workspace_from_live();
        match self.workspace.duplicate_collection(target) {
            Ok(new_id) => {
                let name = self
                    .workspace
                    .collection(new_id)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
                self.workspace_selected_collection = Some(new_id);
                self.workspace_collection_name = name.clone();
                self.scene_status = Some(self.tr_fmt("workspace_collection_duplicated", &[name]));
                Some(new_id)
            }
            Err(error) => {
                self.scene_status =
                    Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
                None
            }
        }
    }

    /// Duplicate a profile without switching.
    pub(crate) fn duplicate_workspace_profile(
        &mut self,
        id: Option<uuid::Uuid>,
    ) -> Option<uuid::Uuid> {
        self.migrate_workspace_from_legacy();
        let target = id
            .or(self.workspace_selected_profile)
            .or(self.workspace.active_profile_id())?;
        self.sync_workspace_from_live();
        match self.workspace.duplicate_profile(target) {
            Ok(new_id) => {
                let name = self
                    .workspace
                    .profile(new_id)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
                self.workspace_selected_profile = Some(new_id);
                self.workspace_profile_name = name.clone();
                self.scene_status = Some(self.tr_fmt("workspace_profile_duplicated", &[name]));
                Some(new_id)
            }
            Err(error) => {
                self.scene_status =
                    Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
                None
            }
        }
    }

    /// Rename a collection by id (selected or active by default).
    pub(crate) fn rename_workspace_collection(
        &mut self,
        id: Option<uuid::Uuid>,
        name: &str,
    ) -> bool {
        self.migrate_workspace_from_legacy();
        let Some(target) = id
            .or(self.workspace_selected_collection)
            .or(self.workspace.active_collection_id())
        else {
            return false;
        };
        if name.trim().is_empty() {
            self.scene_status = Some(self.tr("workspace_name_required").to_owned());
            return false;
        }
        match self.workspace.rename_collection(target, name) {
            Ok(()) => {
                let new_name = self
                    .workspace
                    .collection(target)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
                if self.workspace.active_collection_id() == Some(target) {
                    let profile = self.active_profile_name();
                    self.scenes.set_context_names(new_name.clone(), profile);
                }
                self.workspace_collection_name = new_name.clone();
                self.scene_status = Some(self.tr_fmt("workspace_collection_renamed", &[new_name]));
                true
            }
            Err(error) => {
                self.scene_status =
                    Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
                false
            }
        }
    }

    /// Rename a profile by id (selected or active by default).
    pub(crate) fn rename_workspace_profile(&mut self, id: Option<uuid::Uuid>, name: &str) -> bool {
        self.migrate_workspace_from_legacy();
        let Some(target) = id
            .or(self.workspace_selected_profile)
            .or(self.workspace.active_profile_id())
        else {
            return false;
        };
        if name.trim().is_empty() {
            self.scene_status = Some(self.tr("workspace_name_required").to_owned());
            return false;
        }
        match self.workspace.rename_profile(target, name) {
            Ok(()) => {
                let new_name = self
                    .workspace
                    .profile(target)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
                if self.workspace.active_profile_id() == Some(target) {
                    let collection = self.active_collection_name();
                    self.scenes.set_context_names(collection, new_name.clone());
                }
                self.workspace_profile_name = new_name.clone();
                self.scene_status = Some(self.tr_fmt("workspace_profile_renamed", &[new_name]));
                true
            }
            Err(error) => {
                self.scene_status =
                    Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
                false
            }
        }
    }

    /// Stage deletion of a collection behind the confirmation modal. The last
    /// remaining collection is refused with the status hint.
    pub(crate) fn request_delete_workspace_collection(&mut self, id: Option<uuid::Uuid>) {
        self.migrate_workspace_from_legacy();
        let Some(target) = id
            .or(self.workspace_selected_collection)
            .or(self.workspace.active_collection_id())
        else {
            return;
        };
        let Some(name) = self
            .workspace
            .collection(target)
            .map(|entry| entry.name.clone())
        else {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return;
        };
        if self.workspace.collections().len() <= 1 {
            self.scene_status = Some(self.tr("workspace_last_collection").to_owned());
            return;
        }
        if self.workspace.active_collection_id() == Some(target) && self.update_install_blocked() {
            self.scene_status = Some(self.tr("workspace_switch_blocked_output").to_owned());
            return;
        }
        self.pending_confirmation =
            Some(PendingConfirmation::DeleteCollection { id: target, name });
    }

    /// Stage deletion of a profile behind the confirmation modal.
    pub(crate) fn request_delete_workspace_profile(&mut self, id: Option<uuid::Uuid>) {
        self.migrate_workspace_from_legacy();
        let Some(target) = id
            .or(self.workspace_selected_profile)
            .or(self.workspace.active_profile_id())
        else {
            return;
        };
        let Some(name) = self
            .workspace
            .profile(target)
            .map(|entry| entry.name.clone())
        else {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return;
        };
        if self.workspace.profiles().len() <= 1 {
            self.scene_status = Some(self.tr("workspace_last_profile").to_owned());
            return;
        }
        if self.workspace.active_profile_id() == Some(target) && self.update_install_blocked() {
            self.scene_status = Some(self.tr("workspace_switch_blocked_output").to_owned());
            return;
        }
        self.pending_confirmation = Some(PendingConfirmation::DeleteProfile { id: target, name });
    }

    /// Execute a confirmed collection deletion.
    pub(crate) fn delete_workspace_collection(&mut self, id: uuid::Uuid) {
        let name = self
            .workspace
            .collection(id)
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        let was_active = self.workspace.active_collection_id() == Some(id);
        if was_active && self.update_install_blocked() {
            self.scene_status = Some(self.tr("workspace_switch_blocked_output").to_owned());
            return;
        }
        match self.workspace.delete_collection(id) {
            Ok(()) => {
                if was_active {
                    self.last_obs_import = None;
                    self.load_active_collection_into_live();
                }
                if self.workspace_selected_collection == Some(id) {
                    self.workspace_selected_collection = self.workspace.active_collection_id();
                    self.workspace_collection_name = self.active_collection_name();
                }
                self.scene_status = Some(self.tr_fmt("workspace_collection_deleted", &[name]));
            }
            Err(rivulet_core::WorkspaceError::LastCollection) => {
                self.scene_status = Some(self.tr("workspace_last_collection").to_owned());
            }
            Err(error) => {
                self.scene_status =
                    Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
            }
        }
    }

    /// Execute a confirmed profile deletion.
    pub(crate) fn delete_workspace_profile(&mut self, id: uuid::Uuid) {
        let name = self
            .workspace
            .profile(id)
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        let was_active = self.workspace.active_profile_id() == Some(id);
        if was_active && self.update_install_blocked() {
            self.scene_status = Some(self.tr("workspace_switch_blocked_output").to_owned());
            return;
        }
        match self.workspace.delete_profile(id) {
            Ok(()) => {
                if was_active {
                    let profile_name = self.active_profile_name();
                    let collection = self.active_collection_name();
                    if let Some(active_id) = self.workspace.active_collection_id() {
                        if let Some(entry) = self.workspace.collection_mut(active_id) {
                            entry
                                .scenes
                                .set_context_names(collection.clone(), profile_name.clone());
                        }
                    }
                    self.scenes
                        .set_context_names(collection, profile_name.clone());
                    self.workspace_profile_name = profile_name;
                }
                if self.workspace_selected_profile == Some(id) {
                    self.workspace_selected_profile = self.workspace.active_profile_id();
                    self.workspace_profile_name = self.active_profile_name();
                }
                self.scene_status = Some(self.tr_fmt("workspace_profile_deleted", &[name]));
            }
            Err(rivulet_core::WorkspaceError::LastProfile) => {
                self.scene_status = Some(self.tr("workspace_last_profile").to_owned());
            }
            Err(error) => {
                self.scene_status =
                    Some(self.tr_fmt("workspace_operation_failed", &[error.to_string()]));
            }
        }
    }

    /// Export one collection through the secret-free core export.
    pub(crate) fn export_workspace_collection_file(&mut self, id: uuid::Uuid) {
        if self.workspace.collection(id).is_none() {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("rivulet-scenes.json")
            .save_file()
        else {
            return;
        };
        if self.workspace.active_collection_id() == Some(id) {
            self.sync_workspace_from_live();
        }
        let result = self
            .workspace
            .export_collection_json(id)
            .map_err(|error| error.to_string())
            .and_then(|json| std::fs::write(&path, json).map_err(|error| error.to_string()));
        match result {
            Ok(()) => {
                self.scene_status =
                    Some(self.tr_fmt("scenes_exported", &[path.display().to_string()]))
            }
            Err(error) => self.scene_status = Some(self.tr_fmt("scenes_export_failed", &[error])),
        }
    }

    /// Export the profiles as version + id/name JSON (never secrets).
    pub(crate) fn export_profiles_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("rivulet-profiles.json")
            .save_file()
        else {
            return;
        };
        let result = self
            .workspace
            .export_profiles_json()
            .map_err(|error| error.to_string())
            .and_then(|json| std::fs::write(&path, json).map_err(|error| error.to_string()));
        match result {
            Ok(()) => {
                self.scene_status =
                    Some(self.tr_fmt("workspace_profiles_exported", &[path.display().to_string()]))
            }
            Err(error) => {
                self.scene_status = Some(self.tr_fmt("workspace_operation_failed", &[error]))
            }
        }
    }

    /// Import a scene collection JSON file into the selected collection.
    pub(crate) fn import_workspace_collection_file(&mut self, id: uuid::Uuid) {
        if self.workspace.collection(id).is_none() {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return;
        }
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
                if self.workspace.active_collection_id() == Some(id) {
                    self.scenes = manager;
                    self.scene_selection.clear();
                    self.scene_visible_ids.clear();
                    self.compound_undo.clear();
                    self.compound_redo.clear();
                    self.prune_stale_studio_roles();
                    self.sync_workspace_from_live();
                } else if self.workspace.collection(id).is_some() {
                    let profile_name = self.active_profile_name();
                    let Some(entry) = self.workspace.collection_mut(id) else {
                        return;
                    };
                    entry.scenes = manager;
                    entry.scenes.clear_history();
                    entry
                        .scenes
                        .set_context_names(entry.name.clone(), profile_name);
                }
                self.scene_status =
                    Some(self.tr_fmt("scenes_imported", &[path.display().to_string()]));
            }
            Err(error) => {
                self.scene_status = Some(self.tr_fmt("scenes_import_failed", &[error]));
            }
        }
    }

    /// Run the OBS collection import against the chosen collection: switch to
    /// it first (refused while an output runs), then stage the file dialog.
    pub(crate) fn import_obs_collection_into(&mut self, id: uuid::Uuid) {
        if self.workspace.collection(id).is_none() {
            self.scene_status = Some(self.tr("workspace_unknown_entry").to_owned());
            return;
        }
        if self.workspace.active_collection_id() != Some(id) && !self.switch_collection(id) {
            return;
        }
        self.import_obs_collection();
    }

    /// Open the manager dialog with the active pair selected and prefilled.
    pub(crate) fn open_workspace_manager(&mut self) {
        self.migrate_workspace_from_legacy();
        self.workspace_manager_open = true;
        self.workspace_selected_collection = self.workspace.active_collection_id();
        self.workspace_collection_name = self.active_collection_name();
        self.workspace_selected_profile = self.workspace.active_profile_id();
        self.workspace_profile_name = self.active_profile_name();
    }

    /// Menu entry point for renaming the active collection.
    pub(crate) fn open_workspace_manager_for_collection_rename(&mut self) {
        self.open_workspace_manager();
    }

    /// Menu entry point for renaming the active profile.
    pub(crate) fn open_workspace_manager_for_profile_rename(&mut self) {
        self.open_workspace_manager();
    }

    /// Draw the collections/profiles manager dialog on top of the active view.
    pub(crate) fn draw_workspace_manager_window(&mut self, ctx: &egui::Context) {
        if !self.workspace_manager_open {
            return;
        }
        let collections: Vec<(uuid::Uuid, String)> = self
            .workspace
            .collections()
            .iter()
            .map(|entry| (entry.id, entry.name.clone()))
            .collect();
        let profiles: Vec<(uuid::Uuid, String)> = self
            .workspace
            .profiles()
            .iter()
            .map(|entry| (entry.id, entry.name.clone()))
            .collect();
        let active_collection = self.workspace.active_collection_id();
        let active_profile = self.workspace.active_profile_id();
        let active_collection_name = self.active_collection_name();
        let active_profile_name = self.active_profile_name();
        let output_running = self.update_install_blocked();
        let mut action: Option<WorkspaceDialogAction> = None;
        let mut close_requested = false;
        let mut open = self.workspace_manager_open;
        let _ = egui::Window::new(self.tr("workspace_manager_title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let colors = theme::StatusColors::for_ui(ui);
                ui.label(
                    egui::RichText::new(self.tr_fmt(
                        "workspace_active_pair",
                        &[active_collection_name.clone(), active_profile_name.clone()],
                    ))
                    .strong(),
                );
                if let Some(warning) = &self.workspace_warning {
                    ui.colored_label(colors.warning, warning);
                }
                if let Some(status) = &self.scene_status {
                    ui.colored_label(colors.info, status);
                }
                ui.small(self.tr("workspace_manager_hint"));
                ui.separator();

                ui.label(egui::RichText::new(self.tr("workspace_collections_section")).strong());
                ui.horizontal(|ui| {
                    ui.label(self.tr("workspace_name"));
                    ui.text_edit_singleline(&mut self.workspace_collection_name);
                });
                for (id, name) in &collections {
                    let active = active_collection == Some(*id);
                    let display = if active {
                        self.tr_fmt("workspace_active_entry", std::slice::from_ref(name))
                    } else {
                        name.clone()
                    };
                    let selected = self.workspace_selected_collection == Some(*id);
                    let row = ui.selectable_label(selected, display);
                    if row.clicked() {
                        self.workspace_selected_collection = Some(*id);
                        self.workspace_collection_name = name.clone();
                    }
                }
                let selected = self.workspace_selected_collection;
                let selected_is_active = selected.is_some() && selected == active_collection;
                let has_selected = selected.is_some();
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, self.tr("workspace_new")).clicked() {
                        action = Some(WorkspaceDialogAction::CreateCollection);
                    }
                    let rename_ready =
                        has_selected && !self.workspace_collection_name.trim().is_empty();
                    if ui
                        .add_enabled(rename_ready, egui::Button::new(self.tr("workspace_rename")))
                        .clicked()
                    {
                        action = Some(WorkspaceDialogAction::RenameCollection);
                    }
                    if ui
                        .add_enabled(
                            has_selected,
                            egui::Button::new(self.tr("workspace_duplicate")),
                        )
                        .clicked()
                    {
                        action = Some(WorkspaceDialogAction::DuplicateCollection);
                    }
                    let can_delete = has_selected && collections.len() > 1;
                    let delete =
                        ui.add_enabled(can_delete, egui::Button::new(self.tr("workspace_delete")));
                    let delete = if collections.len() <= 1 {
                        delete.on_disabled_hover_text(self.tr("workspace_last_collection"))
                    } else {
                        delete
                    };
                    if delete.clicked() {
                        action = Some(WorkspaceDialogAction::DeleteCollection);
                    }
                });
                ui.horizontal(|ui| {
                    let switch_enabled = has_selected && !selected_is_active && !output_running;
                    let switch = ui.add_enabled(
                        switch_enabled,
                        egui::Button::new(self.tr("workspace_switch")),
                    );
                    let switch = if output_running {
                        switch.on_disabled_hover_text(self.tr("workspace_switch_blocked_output"))
                    } else {
                        switch
                    };
                    if switch.clicked() {
                        action = Some(WorkspaceDialogAction::SwitchCollection);
                    }
                    if ui
                        .add_enabled(has_selected, egui::Button::new(self.tr("workspace_export")))
                        .clicked()
                    {
                        action = Some(WorkspaceDialogAction::ExportCollection);
                    }
                    if ui
                        .add_enabled(has_selected, egui::Button::new(self.tr("workspace_import")))
                        .clicked()
                    {
                        action = Some(WorkspaceDialogAction::ImportCollection);
                    }
                    let obs_import_enabled =
                        has_selected && (!output_running || selected_is_active);
                    let obs_import = ui.add_enabled(
                        obs_import_enabled,
                        egui::Button::new(self.tr("workspace_import_obs")),
                    );
                    let obs_import = if output_running && !selected_is_active {
                        obs_import
                            .on_disabled_hover_text(self.tr("workspace_switch_blocked_output"))
                    } else {
                        obs_import
                    };
                    if obs_import.clicked() {
                        action = Some(WorkspaceDialogAction::ImportObsCollection);
                    }
                });

                ui.separator();
                ui.label(egui::RichText::new(self.tr("workspace_profiles_section")).strong());
                ui.horizontal(|ui| {
                    ui.label(self.tr("workspace_name"));
                    ui.text_edit_singleline(&mut self.workspace_profile_name);
                });
                for (id, name) in &profiles {
                    let active = active_profile == Some(*id);
                    let display = if active {
                        self.tr_fmt("workspace_active_entry", std::slice::from_ref(name))
                    } else {
                        name.clone()
                    };
                    let selected = self.workspace_selected_profile == Some(*id);
                    let row = ui.selectable_label(selected, display);
                    if row.clicked() {
                        self.workspace_selected_profile = Some(*id);
                        self.workspace_profile_name = name.clone();
                    }
                }
                let selected_profile = self.workspace_selected_profile;
                let profile_is_active =
                    selected_profile.is_some() && selected_profile == active_profile;
                let has_selected_profile = selected_profile.is_some();
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, self.tr("workspace_new")).clicked() {
                        action = Some(WorkspaceDialogAction::CreateProfile);
                    }
                    let rename_ready =
                        has_selected_profile && !self.workspace_profile_name.trim().is_empty();
                    if ui
                        .add_enabled(rename_ready, egui::Button::new(self.tr("workspace_rename")))
                        .clicked()
                    {
                        action = Some(WorkspaceDialogAction::RenameProfile);
                    }
                    if ui
                        .add_enabled(
                            has_selected_profile,
                            egui::Button::new(self.tr("workspace_duplicate")),
                        )
                        .clicked()
                    {
                        action = Some(WorkspaceDialogAction::DuplicateProfile);
                    }
                    let can_delete = has_selected_profile && profiles.len() > 1;
                    let delete =
                        ui.add_enabled(can_delete, egui::Button::new(self.tr("workspace_delete")));
                    let delete = if profiles.len() <= 1 {
                        delete.on_disabled_hover_text(self.tr("workspace_last_profile"))
                    } else {
                        delete
                    };
                    if delete.clicked() {
                        action = Some(WorkspaceDialogAction::DeleteProfile);
                    }
                });
                ui.horizontal(|ui| {
                    let switch_enabled =
                        has_selected_profile && !profile_is_active && !output_running;
                    let switch = ui.add_enabled(
                        switch_enabled,
                        egui::Button::new(self.tr("workspace_switch")),
                    );
                    let switch = if output_running {
                        switch.on_disabled_hover_text(self.tr("workspace_switch_blocked_output"))
                    } else {
                        switch
                    };
                    if switch.clicked() {
                        action = Some(WorkspaceDialogAction::SwitchProfile);
                    }
                    if ui.button(self.tr("workspace_export_profiles")).clicked() {
                        action = Some(WorkspaceDialogAction::ExportProfiles);
                    }
                });
                ui.separator();
                if ui.button(self.tr("workspace_close")).clicked() {
                    close_requested = true;
                }
            });
        if close_requested {
            open = false;
        }
        self.workspace_manager_open = open;
        let Some(action) = action else {
            return;
        };
        match action {
            WorkspaceDialogAction::CreateCollection => {
                let name = self.workspace_collection_name.clone();
                let id = self.create_workspace_collection(&name);
                self.workspace_selected_collection = Some(id);
                self.workspace_collection_name = self
                    .workspace
                    .collection(id)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
            }
            WorkspaceDialogAction::RenameCollection => {
                let name = self.workspace_collection_name.clone();
                self.rename_workspace_collection(self.workspace_selected_collection, &name);
            }
            WorkspaceDialogAction::DuplicateCollection => {
                self.duplicate_workspace_collection(self.workspace_selected_collection);
            }
            WorkspaceDialogAction::DeleteCollection => {
                self.request_delete_workspace_collection(self.workspace_selected_collection);
            }
            WorkspaceDialogAction::SwitchCollection => {
                if let Some(id) = self.workspace_selected_collection {
                    self.switch_collection(id);
                }
            }
            WorkspaceDialogAction::ExportCollection => {
                if let Some(id) = self.workspace_selected_collection {
                    self.export_workspace_collection_file(id);
                }
            }
            WorkspaceDialogAction::ImportCollection => {
                if let Some(id) = self.workspace_selected_collection {
                    self.import_workspace_collection_file(id);
                }
            }
            WorkspaceDialogAction::ImportObsCollection => {
                if let Some(id) = self.workspace_selected_collection {
                    self.import_obs_collection_into(id);
                }
            }
            WorkspaceDialogAction::CreateProfile => {
                let name = self.workspace_profile_name.clone();
                let id = self.create_workspace_profile(&name);
                self.workspace_selected_profile = Some(id);
                self.workspace_profile_name = self
                    .workspace
                    .profile(id)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
            }
            WorkspaceDialogAction::RenameProfile => {
                let name = self.workspace_profile_name.clone();
                self.rename_workspace_profile(self.workspace_selected_profile, &name);
            }
            WorkspaceDialogAction::DuplicateProfile => {
                self.duplicate_workspace_profile(self.workspace_selected_profile);
            }
            WorkspaceDialogAction::DeleteProfile => {
                self.request_delete_workspace_profile(self.workspace_selected_profile);
            }
            WorkspaceDialogAction::SwitchProfile => {
                if let Some(id) = self.workspace_selected_profile {
                    self.switch_profile(id);
                }
            }
            WorkspaceDialogAction::ExportProfiles => self.export_profiles_file(),
        }
    }
}
