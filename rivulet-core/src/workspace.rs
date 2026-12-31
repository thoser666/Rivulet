//! Scene collections and profiles ([#525](https://github.com/thoser666/Rivulet/issues/525)).
//!
//! OBS separates a production into two layers: a **scene collection** (scenes,
//! sources, bindings, transitions and scene-related state) and a **profile**
//! (named app context). Both are stored here as versioned entries with stable
//! ids and names; names need not be unique and every operation addresses an
//! entry by id. One collection and one profile are active at a time.
//!
//! The store is plain `serde` data with `#[serde(default)]` fields, so a saved
//! app blob without the store loads as empty and is migrated by the GUI into
//! one collection plus one profile from the existing live state. Hand-edited
//! or broken entries are repaired by [`WorkspaceStore::repair`] and reported;
//! unknown or missing active ids fall back to the first entry.
//!
//! Exports are deliberately secret-free: a collection export is the existing
//! scene-tree/transition JSON (`SceneManager::export_json`) and a profiles
//! export contains only `id` and `name`. Stream keys, tokens and other secrets
//! live in app settings or the OS credential store and are never part of this
//! model.
//!
//! Applying per-profile settings beyond the context stored today is a follow-up
//! documented in `docs/ui-design.md`.

use crate::scene::SceneManager;
use crate::source::SourceManager;
use crate::transition::TransitionKind;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

/// Current serialization version of the workspace store.
pub const WORKSPACE_VERSION: u32 = 1;

fn default_workspace_version() -> u32 {
    WORKSPACE_VERSION
}

fn default_transition_duration_ms() -> u64 {
    300
}

/// A named scene collection with its scenes, sources and scene state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneCollection {
    /// Stable identity; operations address the entry by this id.
    pub id: Uuid,
    /// Display name; not unique.
    pub name: String,
    /// Scenes, folder hierarchy, active scene and per-folder transitions.
    #[serde(default)]
    pub scenes: SceneManager,
    /// Sources and their scene-local bindings.
    #[serde(default)]
    pub sources: SourceManager,
    /// Default transition kind for scene switches in this collection.
    #[serde(default)]
    pub transition_kind: TransitionKind,
    /// Default transition duration in milliseconds (bounded by the UI).
    #[serde(default = "default_transition_duration_ms")]
    pub transition_duration_ms: u64,
    /// Window-title auto-switch rules (exact title, target scene id).
    #[serde(default)]
    pub auto_switch_rules: Vec<(String, Uuid)>,
    /// Whether the auto-switch rules are enabled.
    #[serde(default)]
    pub auto_switch_enabled: bool,
}

impl SceneCollection {
    /// Creates an empty collection with a fresh id.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let trimmed = name.trim();
        Self {
            id: Uuid::new_v4(),
            name: if trimmed.is_empty() {
                "Collection".to_owned()
            } else {
                trimmed.to_owned()
            },
            scenes: SceneManager::new(),
            sources: SourceManager::new(),
            transition_kind: TransitionKind::Cut,
            transition_duration_ms: default_transition_duration_ms(),
            auto_switch_rules: Vec::new(),
            auto_switch_enabled: false,
        }
    }

    /// Exports the collection as the existing scene-tree JSON format.
    ///
    /// The export carries scenes, folder hierarchy and transitions only; it
    /// never contains sources, stream keys, tokens or other secrets.
    pub fn export_json(&self) -> Result<String, serde_json::Error> {
        self.scenes.export_json()
    }

    /// Drops the session navigation and undo/redo history of the collection.
    pub fn clear_history(&mut self) {
        self.scenes.clear_history();
        self.sources.clear_history();
    }
}

/// A named profile entry.
///
/// Per-profile app settings beyond the stored context are a documented
/// follow-up (`docs/ui-design.md`); the model therefore carries identity and
/// name only and can never copy a secret into an export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Stable identity; operations address the entry by this id.
    pub id: Uuid,
    /// Display name; not unique.
    pub name: String,
}

impl Profile {
    /// Creates a profile with a fresh id.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let trimmed = name.trim();
        Self {
            id: Uuid::new_v4(),
            name: if trimmed.is_empty() {
                "Profile".to_owned()
            } else {
                trimmed.to_owned()
            },
        }
    }
}

/// Export format for profiles: version plus id/name entries only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilesExport {
    /// Format version.
    pub version: u32,
    /// Exported profiles (id and name only).
    pub profiles: Vec<Profile>,
}

/// Refusals and failures of workspace operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceError {
    /// No collection has this id.
    UnknownCollection(Uuid),
    /// No profile has this id.
    UnknownProfile(Uuid),
    /// The last remaining collection cannot be deleted.
    LastCollection,
    /// The last remaining profile cannot be deleted.
    LastProfile,
    /// A rename was given an empty or whitespace-only name.
    EmptyName,
    /// Serialization of an export failed.
    Serialization(String),
}

impl std::fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownCollection(id) => write!(f, "unknown scene collection {id}"),
            Self::UnknownProfile(id) => write!(f, "unknown profile {id}"),
            Self::LastCollection => {
                write!(f, "the last remaining scene collection cannot be deleted")
            }
            Self::LastProfile => write!(f, "the last remaining profile cannot be deleted"),
            Self::EmptyName => write!(f, "a collection or profile name cannot be empty"),
            Self::Serialization(error) => write!(f, "workspace export failed: {error}"),
        }
    }
}

impl std::error::Error for WorkspaceError {}

/// A problem found and repaired while loading a workspace store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceIssue {
    /// The store names a version this build does not know.
    UnsupportedVersion(u32),
    /// The store had no collections and a default one was created.
    MissingCollection,
    /// The store had no profiles and a default one was created.
    MissingProfile,
    /// A collection entry had no usable id and received a fresh one.
    InvalidCollectionId,
    /// A profile entry had no usable id and received a fresh one.
    InvalidProfileId,
    /// A collection entry had an empty name and received a fallback name.
    EmptyCollectionName,
    /// A profile entry had an empty name and received a fallback name.
    EmptyProfileName,
    /// A second collection reused an id and was dropped.
    DuplicateCollectionId(Uuid),
    /// A second profile reused an id and was dropped.
    DuplicateProfileId(Uuid),
    /// No active collection was set; the first entry became active.
    MissingActiveCollection,
    /// The active collection id did not resolve; the first entry became active.
    UnknownActiveCollection(Uuid),
    /// No active profile was set; the first entry became active.
    MissingActiveProfile,
    /// The active profile id did not resolve; the first entry became active.
    UnknownActiveProfile(Uuid),
}

/// Versioned store of named scene collections and profiles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceStore {
    #[serde(default = "default_workspace_version")]
    version: u32,
    #[serde(default)]
    collections: Vec<SceneCollection>,
    #[serde(default)]
    profiles: Vec<Profile>,
    #[serde(default)]
    active_collection: Option<Uuid>,
    #[serde(default)]
    active_profile: Option<Uuid>,
}

impl Default for WorkspaceStore {
    fn default() -> Self {
        Self {
            version: WORKSPACE_VERSION,
            collections: Vec::new(),
            profiles: Vec::new(),
            active_collection: None,
            active_profile: None,
        }
    }
}

impl WorkspaceStore {
    /// An empty store; callers migrate the legacy live state into it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Serialization version of this store.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// All collections in storage order.
    pub fn collections(&self) -> &[SceneCollection] {
        &self.collections
    }

    /// All profiles in storage order.
    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    /// Looks a collection up by id.
    pub fn collection(&self, id: Uuid) -> Option<&SceneCollection> {
        self.collections.iter().find(|entry| entry.id == id)
    }

    /// Looks a collection up by id for editing its stored state.
    pub fn collection_mut(&mut self, id: Uuid) -> Option<&mut SceneCollection> {
        self.collections.iter_mut().find(|entry| entry.id == id)
    }

    /// Looks a profile up by id.
    pub fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.profiles.iter().find(|entry| entry.id == id)
    }

    /// Id of the active collection, if any.
    pub fn active_collection_id(&self) -> Option<Uuid> {
        self.active_collection
    }

    /// Id of the active profile, if any.
    pub fn active_profile_id(&self) -> Option<Uuid> {
        self.active_profile
    }

    /// The active collection entry.
    pub fn active_collection(&self) -> Option<&SceneCollection> {
        self.active_collection
            .and_then(|id| self.collections.iter().find(|entry| entry.id == id))
    }

    /// The active profile entry.
    pub fn active_profile(&self) -> Option<&Profile> {
        self.active_profile
            .and_then(|id| self.profiles.iter().find(|entry| entry.id == id))
    }

    /// Adds an existing collection entry. A first entry becomes active.
    pub fn push_collection(&mut self, mut collection: SceneCollection) -> Uuid {
        if collection.id.is_nil()
            || self
                .collections
                .iter()
                .any(|entry| entry.id == collection.id)
        {
            collection.id = Uuid::new_v4();
        }
        if collection.name.trim().is_empty() {
            collection.name = format!("Collection {}", self.collections.len() + 1);
        }
        let id = collection.id;
        self.collections.push(collection);
        if self.active_collection.is_none() {
            self.active_collection = Some(id);
        }
        self.refresh_context_names();
        id
    }

    /// Creates an empty collection and returns its id.
    pub fn create_collection(&mut self, name: impl Into<String>) -> Uuid {
        let fallback = format!("Collection {}", self.collections.len() + 1);
        let raw = name.into();
        let name = if raw.trim().is_empty() { fallback } else { raw };
        self.push_collection(SceneCollection::new(name))
    }

    /// Adds an existing profile entry. A first entry becomes active.
    pub fn push_profile(&mut self, mut profile: Profile) -> Uuid {
        if profile.id.is_nil() || self.profiles.iter().any(|entry| entry.id == profile.id) {
            profile.id = Uuid::new_v4();
        }
        if profile.name.trim().is_empty() {
            profile.name = format!("Profile {}", self.profiles.len() + 1);
        }
        let id = profile.id;
        self.profiles.push(profile);
        if self.active_profile.is_none() {
            self.active_profile = Some(id);
        }
        self.refresh_context_names();
        id
    }

    /// Creates an empty profile and returns its id.
    pub fn create_profile(&mut self, name: impl Into<String>) -> Uuid {
        let fallback = format!("Profile {}", self.profiles.len() + 1);
        let raw = name.into();
        let name = if raw.trim().is_empty() { fallback } else { raw };
        self.push_profile(Profile::new(name))
    }

    /// Renames a collection. Names need not be unique; empty names are refused.
    pub fn rename_collection(
        &mut self,
        id: Uuid,
        name: impl Into<String>,
    ) -> Result<(), WorkspaceError> {
        let name = name.into();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(WorkspaceError::EmptyName);
        }
        let Some(entry) = self.collections.iter_mut().find(|entry| entry.id == id) else {
            return Err(WorkspaceError::UnknownCollection(id));
        };
        entry.name = trimmed.to_owned();
        self.refresh_context_names();
        Ok(())
    }

    /// Renames a profile. Names need not be unique; empty names are refused.
    pub fn rename_profile(
        &mut self,
        id: Uuid,
        name: impl Into<String>,
    ) -> Result<(), WorkspaceError> {
        let name = name.into();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(WorkspaceError::EmptyName);
        }
        let Some(entry) = self.profiles.iter_mut().find(|entry| entry.id == id) else {
            return Err(WorkspaceError::UnknownProfile(id));
        };
        entry.name = trimmed.to_owned();
        self.refresh_context_names();
        Ok(())
    }

    /// Duplicates a collection as an independent copy with a fresh id.
    ///
    /// The copy keeps the source's scenes, sources and transitions but is not
    /// bound to the original afterwards, and editing the copy never changes
    /// the source. The duplicate becomes neither active nor selected here.
    pub fn duplicate_collection(&mut self, id: Uuid) -> Result<Uuid, WorkspaceError> {
        let source = self
            .collection(id)
            .ok_or(WorkspaceError::UnknownCollection(id))?
            .clone();
        let mut copy = source;
        copy.id = Uuid::new_v4();
        copy.name = format!("{} copy", copy.name);
        copy.clear_history();
        let new_id = copy.id;
        self.collections.push(copy);
        self.refresh_context_names();
        Ok(new_id)
    }

    /// Duplicates a profile with a fresh id. The copy is independent.
    pub fn duplicate_profile(&mut self, id: Uuid) -> Result<Uuid, WorkspaceError> {
        let source = self
            .profile(id)
            .ok_or(WorkspaceError::UnknownProfile(id))?
            .clone();
        let copy = Profile {
            id: Uuid::new_v4(),
            name: format!("{} copy", source.name),
        };
        let new_id = copy.id;
        self.profiles.push(copy);
        Ok(new_id)
    }

    /// Deletes a collection. The last remaining collection is refused.
    pub fn delete_collection(&mut self, id: Uuid) -> Result<(), WorkspaceError> {
        let Some(position) = self.collections.iter().position(|entry| entry.id == id) else {
            return Err(WorkspaceError::UnknownCollection(id));
        };
        if self.collections.len() <= 1 {
            return Err(WorkspaceError::LastCollection);
        }
        self.collections.remove(position);
        if self.active_collection == Some(id) {
            self.active_collection = self.collections.first().map(|entry| entry.id);
        }
        self.refresh_context_names();
        Ok(())
    }

    /// Deletes a profile. The last remaining profile is refused.
    pub fn delete_profile(&mut self, id: Uuid) -> Result<(), WorkspaceError> {
        let Some(position) = self.profiles.iter().position(|entry| entry.id == id) else {
            return Err(WorkspaceError::UnknownProfile(id));
        };
        if self.profiles.len() <= 1 {
            return Err(WorkspaceError::LastProfile);
        }
        self.profiles.remove(position);
        if self.active_profile == Some(id) {
            self.active_profile = self.profiles.first().map(|entry| entry.id);
        }
        self.refresh_context_names();
        Ok(())
    }

    /// Switches the active collection id.
    pub fn switch_collection(&mut self, id: Uuid) -> Result<(), WorkspaceError> {
        if self.collection(id).is_none() {
            return Err(WorkspaceError::UnknownCollection(id));
        }
        self.active_collection = Some(id);
        self.refresh_context_names();
        Ok(())
    }

    /// Switches the active profile id.
    pub fn switch_profile(&mut self, id: Uuid) -> Result<(), WorkspaceError> {
        if self.profile(id).is_none() {
            return Err(WorkspaceError::UnknownProfile(id));
        }
        self.active_profile = Some(id);
        self.refresh_context_names();
        Ok(())
    }

    /// Exports one collection's secret-free JSON (the existing scene format).
    pub fn export_collection_json(&self, id: Uuid) -> Result<String, WorkspaceError> {
        let collection = self
            .collection(id)
            .ok_or(WorkspaceError::UnknownCollection(id))?;
        let profile_name = self
            .active_profile()
            .map(|profile| profile.name.clone())
            .unwrap_or_else(|| "Default".to_owned());
        let mut scenes = collection.scenes.clone();
        scenes.set_context_names(collection.name.clone(), profile_name);
        scenes
            .export_json()
            .map_err(|error| WorkspaceError::Serialization(error.to_string()))
    }

    /// Exports all profiles as version + id/name entries only.
    pub fn export_profiles_json(&self) -> Result<String, WorkspaceError> {
        serde_json::to_string_pretty(&ProfilesExport {
            version: WORKSPACE_VERSION,
            profiles: self.profiles.clone(),
        })
        .map_err(|error| WorkspaceError::Serialization(error.to_string()))
    }

    /// Repairs broken entries and reports every repair.
    ///
    /// Empty lists receive one default entry; entries with an empty name get a
    /// fallback name; entries with a missing or duplicate id are fixed or
    /// dropped; missing or unknown active ids fall back to the first entry.
    pub fn repair(&mut self) -> Vec<WorkspaceIssue> {
        let mut issues = Vec::new();
        if self.version != WORKSPACE_VERSION {
            issues.push(WorkspaceIssue::UnsupportedVersion(self.version));
            self.version = WORKSPACE_VERSION;
        }

        let mut seen = HashSet::new();
        let mut kept = Vec::with_capacity(self.collections.len());
        for mut entry in std::mem::take(&mut self.collections) {
            if entry.id.is_nil() {
                issues.push(WorkspaceIssue::InvalidCollectionId);
                entry.id = Uuid::new_v4();
            }
            if !seen.insert(entry.id) {
                issues.push(WorkspaceIssue::DuplicateCollectionId(entry.id));
                continue;
            }
            if entry.name.trim().is_empty() {
                issues.push(WorkspaceIssue::EmptyCollectionName);
                entry.name = format!("Collection {}", kept.len() + 1);
            }
            kept.push(entry);
        }
        self.collections = kept;
        if self.collections.is_empty() {
            issues.push(WorkspaceIssue::MissingCollection);
            self.collections.push(SceneCollection::new("Collection"));
        }

        let mut seen = HashSet::new();
        let mut kept = Vec::with_capacity(self.profiles.len());
        for mut entry in std::mem::take(&mut self.profiles) {
            if entry.id.is_nil() {
                issues.push(WorkspaceIssue::InvalidProfileId);
                entry.id = Uuid::new_v4();
            }
            if !seen.insert(entry.id) {
                issues.push(WorkspaceIssue::DuplicateProfileId(entry.id));
                continue;
            }
            if entry.name.trim().is_empty() {
                issues.push(WorkspaceIssue::EmptyProfileName);
                entry.name = format!("Profile {}", kept.len() + 1);
            }
            kept.push(entry);
        }
        self.profiles = kept;
        if self.profiles.is_empty() {
            issues.push(WorkspaceIssue::MissingProfile);
            self.profiles.push(Profile::new("Profile"));
        }

        let fallback_collection = self.collections.first().map(|entry| entry.id);
        match self.active_collection {
            Some(id) if self.collections.iter().any(|entry| entry.id == id) => {}
            Some(id) => {
                issues.push(WorkspaceIssue::UnknownActiveCollection(id));
                self.active_collection = fallback_collection;
            }
            None => {
                issues.push(WorkspaceIssue::MissingActiveCollection);
                self.active_collection = fallback_collection;
            }
        }

        let fallback_profile = self.profiles.first().map(|entry| entry.id);
        match self.active_profile {
            Some(id) if self.profiles.iter().any(|entry| entry.id == id) => {}
            Some(id) => {
                issues.push(WorkspaceIssue::UnknownActiveProfile(id));
                self.active_profile = fallback_profile;
            }
            None => {
                issues.push(WorkspaceIssue::MissingActiveProfile);
                self.active_profile = fallback_profile;
            }
        }

        self.refresh_context_names();
        issues
    }

    /// Mirrors the collection and active profile names into every collection's
    /// scene-manager context so exports carry the current names.
    fn refresh_context_names(&mut self) {
        let profile_name = self
            .active_profile()
            .map(|profile| profile.name.clone())
            .unwrap_or_else(|| "Default".to_owned());
        for entry in &mut self.collections {
            let collection_name = entry.name.clone();
            entry
                .scenes
                .set_context_names(collection_name, profile_name.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;

    #[test]
    fn collections_support_create_rename_duplicate_delete_and_switch() {
        let mut store = WorkspaceStore::new();
        let first = store.create_collection("Gaming");
        let second = store.create_collection("Gaming");
        assert_ne!(first, second, "names are not unique, ids are");
        assert_eq!(store.collections().len(), 2);
        assert_eq!(store.active_collection_id(), Some(first));

        store
            .rename_collection(second, "Podcast")
            .expect("rename by id");
        assert_eq!(
            store.collection(second).expect("collection").name,
            "Podcast"
        );
        assert_eq!(store.collection(first).expect("collection").name, "Gaming");
        assert_eq!(
            store.rename_collection(second, "   "),
            Err(WorkspaceError::EmptyName)
        );

        store
            .collection_mut(first)
            .expect("collection")
            .scenes
            .add(Scene::new("Intro".to_owned()));
        let copy = store.duplicate_collection(first).expect("duplicate");
        assert_ne!(copy, first);
        assert_eq!(store.collection(copy).expect("copy").name, "Gaming copy");
        assert_eq!(
            store.collection(copy).expect("copy").scenes.scenes().len(),
            1
        );
        store
            .rename_collection(first, "Original")
            .expect("rename original");
        assert_eq!(store.collection(copy).expect("copy").name, "Gaming copy");

        store.switch_collection(copy).expect("switch");
        assert_eq!(store.active_collection_id(), Some(copy));
        let missing = Uuid::new_v4();
        assert_eq!(
            store.switch_collection(missing),
            Err(WorkspaceError::UnknownCollection(missing))
        );
        store.delete_collection(first).expect("delete non-last");
        assert_eq!(store.collections().len(), 2);
        store.delete_collection(second).expect("delete non-last");
        assert_eq!(store.collections().len(), 1);
        assert_eq!(
            store.delete_collection(copy),
            Err(WorkspaceError::LastCollection)
        );
    }

    #[test]
    fn profiles_support_create_rename_duplicate_delete_and_switch() {
        let mut store = WorkspaceStore::new();
        store.create_collection("Show");
        let first = store.create_profile("Streaming");
        let second = store.create_profile("Streaming");
        assert_ne!(first, second);
        store
            .rename_profile(second, "Recording")
            .expect("rename profile");
        let copy = store.duplicate_profile(second).expect("duplicate profile");
        assert_eq!(store.profile(copy).expect("copy").name, "Recording copy");
        store.switch_profile(copy).expect("switch profile");
        assert_eq!(store.active_profile_id(), Some(copy));
        store
            .delete_profile(first)
            .expect("delete non-last profile");
        store
            .delete_profile(second)
            .expect("delete non-last profile");
        assert_eq!(store.delete_profile(copy), Err(WorkspaceError::LastProfile));
        let active_name = store.active_profile().expect("active").name.clone();
        assert_eq!(
            store
                .active_collection()
                .expect("active collection")
                .scenes
                .profile(),
            active_name
        );
    }

    #[test]
    fn workspace_round_trips_and_defaults_missing_fields() {
        let mut store = WorkspaceStore::new();
        let collection = store.create_collection("Podcast");
        let entry = store.collection_mut(collection).expect("collection");
        entry.transition_kind = TransitionKind::Fade;
        entry.transition_duration_ms = 750;
        store.create_profile("Work");
        let json = serde_json::to_string(&store).expect("serialize workspace");
        let restored: WorkspaceStore = serde_json::from_str(&json).expect("deserialize workspace");
        assert_eq!(restored, store);

        let minimal: WorkspaceStore = serde_json::from_str("{}").expect("empty workspace");
        assert_eq!(minimal.version(), WORKSPACE_VERSION);
        assert!(minimal.collections().is_empty());
        assert!(minimal.profiles().is_empty());

        let legacy_collection: SceneCollection =
            serde_json::from_str(r#"{"id":"11111111-1111-4111-8111-111111111111","name":"Old"}"#)
                .expect("collection with defaults");
        assert_eq!(legacy_collection.transition_kind, TransitionKind::Cut);
        assert_eq!(legacy_collection.transition_duration_ms, 300);
        assert!(legacy_collection.scenes.scenes().is_empty());
        assert!(legacy_collection.sources.sources().is_empty());
    }

    #[test]
    fn repair_reports_and_fixes_broken_entries_and_unknown_active_ids() {
        let first = Profile::new("First");
        let duplicate = Profile {
            id: first.id,
            name: "Duplicate".to_owned(),
        };
        let empty_named = Profile {
            id: Uuid::new_v4(),
            name: "  ".to_owned(),
        };
        let collection = SceneCollection::new("Main");
        let unknown_active = Uuid::new_v4();
        let mut store = WorkspaceStore {
            version: 9,
            collections: vec![collection],
            profiles: vec![first.clone(), duplicate, empty_named],
            active_collection: Some(unknown_active),
            active_profile: Some(Uuid::new_v4()),
        };
        let issues = store.repair();
        assert!(issues.contains(&WorkspaceIssue::UnsupportedVersion(9)));
        assert!(issues.contains(&WorkspaceIssue::DuplicateProfileId(first.id)));
        assert!(issues.contains(&WorkspaceIssue::EmptyProfileName));
        assert!(issues.contains(&WorkspaceIssue::UnknownActiveCollection(unknown_active)));
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, WorkspaceIssue::UnknownActiveProfile(_))),
            "an unknown active profile must be reported"
        );
        assert_eq!(store.version(), WORKSPACE_VERSION);
        assert_eq!(store.profiles().len(), 2);
        assert_eq!(
            store.active_collection_id(),
            Some(store.collections()[0].id)
        );
        assert_eq!(store.active_profile_id(), Some(first.id));

        let mut empty = WorkspaceStore::new();
        let issues = empty.repair();
        assert!(issues.contains(&WorkspaceIssue::MissingCollection));
        assert!(issues.contains(&WorkspaceIssue::MissingProfile));
        assert_eq!(empty.collections().len(), 1);
        assert_eq!(empty.profiles().len(), 1);
    }

    #[test]
    fn delete_falls_back_to_first_remaining_entry() {
        let mut store = WorkspaceStore::new();
        let first = store.create_collection("One");
        let second = store.create_collection("Two");
        store.switch_collection(second).expect("switch");
        store.delete_collection(second).expect("delete active");
        assert_eq!(store.active_collection_id(), Some(first));

        let p1 = store.create_profile("One");
        let p2 = store.create_profile("Two");
        store.switch_profile(p2).expect("switch profile");
        store.delete_profile(p2).expect("delete active profile");
        assert_eq!(store.active_profile_id(), Some(p1));
    }

    #[test]
    fn exports_are_secret_free_and_profiles_export_only_id_and_name() {
        let mut store = WorkspaceStore::new();
        let collection = store.create_collection("Gaming");
        store
            .collection_mut(collection)
            .expect("collection")
            .scenes
            .add(Scene::new("Main".to_owned()));
        store.create_profile("Streaming");

        let collection_json = store
            .export_collection_json(collection)
            .expect("export collection");
        let value: serde_json::Value =
            serde_json::from_str(&collection_json).expect("collection export is JSON");
        assert_eq!(value["collection"], "Gaming");
        assert!(value.get("scenes").is_some());
        assert!(value.get("sources").is_none());
        assert!(value.get("stream_key").is_none());
        assert!(value.get("tokens").is_none());

        let profiles_json = store.export_profiles_json().expect("export profiles");
        let value: serde_json::Value =
            serde_json::from_str(&profiles_json).expect("profiles export is JSON");
        let object = value.as_object().expect("profiles export object");
        assert_eq!(object.len(), 2, "only version and profiles are exported");
        let profiles = value["profiles"].as_array().expect("profiles array");
        assert_eq!(profiles.len(), 1);
        let profile = profiles[0].as_object().expect("profile object");
        assert_eq!(profile.len(), 2, "a profile exports only id and name");
        assert!(profile.contains_key("id"));
        assert!(profile.contains_key("name"));
        assert!(!collection_json.contains("stream_key"));
        assert!(!profiles_json.contains("token"));
    }

    #[test]
    fn duplicate_collection_is_independent_of_the_original() {
        let mut store = WorkspaceStore::new();
        let original = store.create_collection("Show");
        store
            .collection_mut(original)
            .expect("original")
            .scenes
            .add(Scene::new("One".to_owned()));
        let copy = store.duplicate_collection(original).expect("duplicate");
        store
            .collection_mut(copy)
            .expect("copy")
            .scenes
            .add(Scene::new("Two".to_owned()));
        assert_eq!(
            store
                .collection(original)
                .expect("original")
                .scenes
                .scenes()
                .len(),
            1
        );
        assert_eq!(
            store.collection(copy).expect("copy").scenes.scenes().len(),
            2
        );
        assert_eq!(store.collection(original).expect("original").name, "Show");
    }

    #[test]
    fn collection_history_clears_on_duplicate_and_direct_call() {
        let mut store = WorkspaceStore::new();
        let id = store.create_collection("Show");
        let entry = store.collection_mut(id).expect("collection");
        entry.scenes.add(Scene::new("One".to_owned()));
        assert!(entry.scenes.can_undo());
        entry.clear_history();
        assert!(!entry.scenes.can_undo());
        assert!(!entry.sources.can_undo_paste());
    }
}
