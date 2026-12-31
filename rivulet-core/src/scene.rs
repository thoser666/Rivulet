//! Scenes, scene collections, and the folder hierarchy between them.
//!
//! A [`Scene`] holds the sources and settings that are live at once; a
//! [`SceneManager`] owns the collection, the active scene, its switch history
//! and the undo/redo stacks, and reads/writes the JSON collection format.
//!
//! Scenes form a tree through [`Scene::parent`]: a scene with children doubles
//! as a folder for the scene dock. Moves go through
//! [`SceneManager::set_parent`], which refuses cycles with a typed
//! [`SceneHierarchyError`], and [`Scene::kind`] separates the scenes a streamer
//! switches through from reusable component scenes. The full contract,
//! including how legacy and hand-edited collections load, is documented in
//! `docs/scene-management.md`.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use uuid::Uuid;

use crate::transition::TransitionDefault;

/// Monotonic stamp for undo entries.
///
/// The managers keep separate histories (scenes here, scene items in
/// [`SourceManager`](crate::SourceManager)), and an application records some
/// edits as one compound step of its own — duplicating a scene copies its
/// items into the other manager. Without a shared stamp the newest edit could
/// sit in any of them, and "undo" would replay the wrong history; the stamp is
/// what lets the caller order them.
pub fn next_change_seq() -> u64 {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    SEQ.fetch_add(1, Ordering::Relaxed)
}

/// What a scene is for in a collection ([#319](https://github.com/thoser666/Rivulet/issues/319)).
///
/// A `Primary` scene is part of the live-switching list a streamer works
/// through during a show. A `Component` scene is a reusable building block
/// (an intro layout, a BRB composition, a "just the chat" panel) that should
/// not inflate that list: it is still switchable and still exportable, it is
/// just filtered out of the default picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneKind {
    /// A normal scene, shown in the live-switching list.
    #[default]
    Primary,
    /// A reusable sub-scene, hidden from the default switching list.
    Component,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// A scene: the sources and settings that are live together, plus its place in the folder tree.
pub struct Scene {
    /// Stable identity; the manager and the source bindings refer to scenes by this id.
    pub id: Uuid,
    /// Display name in the scene dock; the manager does not enforce uniqueness.
    pub name: String,
    /// Optional parent scene ID for hierarchical folder organization
    pub parent: Option<Uuid>,
    /// Color for UI color-coding (ARGB format as u32, e.g. 0xFF1A73E8 for blue)
    pub color: u32,
    /// Whether this scene is part of the live-switching list or a reusable
    /// component. `serde(default)` keeps collections exported before #319
    /// loadable: they carry no `kind` field and every scene in them is primary.
    #[serde(default)]
    pub kind: SceneKind,
}

impl Scene {
    /// A primary scene with a fresh random id, no parent and the default white colour.
    pub fn new(name: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            parent: None,
            color: 0xFFFFFFFF, // default white
            kind: SceneKind::Primary,
        }
    }

    /// A primary scene that starts inside the folder `parent`.
    pub fn with_parent(name: String, parent: Uuid) -> Self {
        Self {
            parent: Some(parent),
            ..Self::new(name)
        }
    }

    /// A primary scene carrying a UI colour (ARGB as `u32`, e.g. `0xFF1A73E8` for blue).
    pub fn with_color(name: String, color: u32) -> Self {
        Self {
            color,
            ..Self::new(name)
        }
    }

    /// A primary scene that starts inside `parent` and carries a UI colour.
    pub fn with_parent_and_color(name: String, parent: Uuid, color: u32) -> Self {
        Self {
            parent: Some(parent),
            color,
            ..Self::new(name)
        }
    }

    /// A reusable component scene, kept out of the live-switching list.
    pub fn component(name: String) -> Self {
        Self {
            kind: SceneKind::Component,
            ..Self::new(name)
        }
    }

    /// Whether this scene is a reusable component rather than a live scene.
    pub fn is_component(&self) -> bool {
        self.kind == SceneKind::Component
    }
}

/// Why a parent assignment was refused.
///
/// Every variant names the offending scene so an embedding application can
/// surface the refusal next to the scene it was dropped on, instead of
/// silently building a collection that renders as an empty tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneHierarchyError {
    /// The scene that should move does not exist.
    UnknownScene(Uuid),
    /// The proposed parent does not exist.
    UnknownParent(Uuid),
    /// A scene cannot be its own parent.
    SelfParent(Uuid),
    /// The proposed parent is inside the moved scene's own subtree, which
    /// would make the hierarchy a cycle.
    Cycle {
        /// The scene that should move.
        scene: Uuid,
        /// The proposed parent, a descendant of `scene`.
        parent: Uuid,
    },
}

impl std::fmt::Display for SceneHierarchyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownScene(id) => {
                write!(f, "scene {id} does not exist")
            }
            Self::UnknownParent(id) => {
                write!(f, "parent scene {id} does not exist")
            }
            Self::SelfParent(id) => {
                write!(f, "scene {id} cannot be its own parent")
            }
            Self::Cycle { scene, parent } => write!(
                f,
                "scene {parent} is a descendant of scene {scene}; move it to a scene outside its own subtree"
            ),
        }
    }
}

impl std::error::Error for SceneHierarchyError {}

/// Manages the scene collection: adding/removing/renaming scenes and
/// switching the active scene (the one whose sources are shown on output).
/// Scene switches are tracked in a history stack so `switch_back` behaves
/// like an undo (A → B → C, back → B, back → A).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneManager {
    scenes: Vec<Scene>,
    active: Option<Uuid>,
    /// Switch-back stack: session navigation, the sibling of undo/redo.
    /// Deliberately not part of the collection format — a restored collection
    /// starts with an empty history, so the first `switch_back` after a
    /// restart never jumps to a scene from a previous session.
    #[serde(default, skip)]
    history: Vec<Uuid>,
    #[serde(skip)]
    undo_stack: Vec<SceneSnapshot>,
    #[serde(skip)]
    redo_stack: Vec<SceneSnapshot>,
    /// Set while a caller records its own compound step around an edit that
    /// spans more than one manager, so this edit adds no second undo entry
    /// (see [`Self::without_undo`]).
    #[serde(skip)]
    suspend_undo: bool,
    /// Per-folder default transitions, keyed by the folder scene's ID (#368).
    ///
    /// Deliberately not a field on [`Scene`]: `Scene` is public and constructible
    /// literally, so a new field would be a breaking change under
    /// `docs/api-migration.md`. The map travels with the collection instead, and
    /// `#[serde(default)]` lets a collection written before the feature load with
    /// no overrides at all.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    folder_transitions: HashMap<Uuid, TransitionDefault>,
    collection: String,
    profile: String,
}

#[derive(Debug, Clone, PartialEq)]
struct SceneSnapshot {
    scenes: Vec<Scene>,
    active: Option<Uuid>,
    history: Vec<Uuid>,
    folder_transitions: HashMap<Uuid, TransitionDefault>,
    collection: String,
    profile: String,
    /// Change stamp: 0 while the snapshot is being built, set when the entry is
    /// recorded, so the caller can order it against other histories
    /// ([`next_change_seq`]).
    seq: u64,
}

impl Default for SceneManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneManager {
    /// An empty manager: no scenes, no active scene, no history and no undo/redo.
    pub fn new() -> Self {
        Self {
            scenes: Vec::new(),
            active: None,
            history: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            suspend_undo: false,
            folder_transitions: HashMap::new(),
            collection: "Default".to_string(),
            profile: "Default".to_string(),
        }
    }

    fn snapshot(&self) -> SceneSnapshot {
        SceneSnapshot {
            scenes: self.scenes.clone(),
            active: self.active,
            history: self.history.clone(),
            folder_transitions: self.folder_transitions.clone(),
            collection: self.collection.clone(),
            profile: self.profile.clone(),
            seq: 0,
        }
    }

    fn record_change(&mut self, mut before: SceneSnapshot) {
        if self.suspend_undo {
            return;
        }
        if before != self.snapshot() {
            before.seq = next_change_seq();
            self.undo_stack.push(before);
            self.redo_stack.clear();
        }
    }

    /// Whether an undo operation is available.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Whether a redo operation is available.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Change stamp of the newest undo entry, or `None` when there is nothing
    /// to undo. Together with
    /// [`SourceManager::paste_undo_seq`](crate::SourceManager::paste_undo_seq)
    /// this lets a caller that owns several histories undo the newest edit
    /// first.
    pub fn undo_seq(&self) -> Option<u64> {
        self.undo_stack.last().map(|snapshot| snapshot.seq)
    }

    /// Change stamp of the newest redo entry, or `None` when there is nothing
    /// to redo.
    pub fn redo_seq(&self) -> Option<u64> {
        self.redo_stack.last().map(|snapshot| snapshot.seq)
    }

    /// Runs `edit` without recording an undo step.
    ///
    /// For a caller that records one compound step around edits in more than
    /// one manager: the GUI duplicates a scene here and copies its items into
    /// [`SourceManager`](crate::SourceManager), and a single undo has to revert
    /// both — so neither manager may add a history entry of its own. The
    /// suspension nests and is restored even when `edit` returns early.
    pub fn without_undo<T>(&mut self, edit: impl FnOnce(&mut Self) -> T) -> T {
        let suspended = self.suspend_undo;
        self.suspend_undo = true;
        let result = edit(self);
        self.suspend_undo = suspended;
        result
    }

    /// Undo the most recent scene mutation or selection change.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let mut current = self.snapshot();
        current.seq = next_change_seq();
        self.redo_stack.push(current);
        self.scenes = previous.scenes;
        self.active = previous.active;
        self.history = previous.history;
        self.folder_transitions = previous.folder_transitions;
        self.collection = previous.collection;
        self.profile = previous.profile;
        true
    }

    /// Redo the most recently undone scene operation.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let mut current = self.snapshot();
        current.seq = next_change_seq();
        self.undo_stack.push(current);
        self.scenes = next.scenes;
        self.active = next.active;
        self.history = next.history;
        self.folder_transitions = next.folder_transitions;
        self.collection = next.collection;
        self.profile = next.profile;
        true
    }

    /// Adds a scene and activates it when it is the first scene.
    pub fn add(&mut self, scene: Scene) -> Uuid {
        let before = self.snapshot();
        let id = scene.id;
        self.scenes.push(scene);
        if self.active.is_none() {
            self.active = Some(id);
        }
        self.record_change(before);
        id
    }

    /// Removes a scene as **one** undo step.
    /// An unselected child of a removed folder moves up one level instead of disappearing with its parent, so removing a folder never takes unrelated scenes with it. Returns whether the scene existed.
    pub fn remove(&mut self, id: Uuid) -> bool {
        let before = self.snapshot();
        let removed = self.remove_inner(id);
        if removed {
            self.record_change(before);
        }
        removed
    }

    /// Removes several scenes as **one** undo step (#366).
    ///
    /// Each removal keeps the child-lifting rule of [`SceneManager::remove`]: an
    /// unselected child of a selected folder moves up one level instead of
    /// disappearing with its parent. Returns how many scenes were actually
    /// removed; unknown IDs are skipped rather than failing the batch, because a
    /// stale selection may name a scene another action already removed.
    pub fn remove_many(&mut self, ids: &[Uuid]) -> usize {
        let before = self.snapshot();
        let mut removed = 0;
        for id in ids {
            if self.remove_inner(*id) {
                removed += 1;
            }
        }
        if removed > 0 {
            self.record_change(before);
        }
        removed
    }

    /// The body of [`SceneManager::remove`] without the undo bookkeeping, so a
    /// batch records one snapshot for all of its removals.
    fn remove_inner(&mut self, id: Uuid) -> bool {
        let Some(index) = self.scenes.iter().position(|s| s.id == id) else {
            return false;
        };
        let former_parent = self.scenes[index].parent;
        self.scenes.remove(index);
        // A child of the removed scene would keep a parent that no longer
        // exists and drop out of `ordered_scenes` (and therefore out of the
        // UI) entirely. Lifting it one level keeps it visible and switchable.
        for scene in self.scenes.iter_mut() {
            if scene.parent == Some(id) {
                scene.parent = former_parent;
            }
        }
        // A removed folder takes its default with it; undo restores both.
        self.folder_transitions.remove(&id);
        self.history.retain(|h| *h != id);
        if self.active == Some(id) {
            // Restore the most recent still-existing scene from history,
            // otherwise fall back to the last remaining scene (or none).
            self.active = self
                .history
                .pop()
                .filter(|h| self.scenes.iter().any(|s| s.id == *h))
                .or_else(|| self.scenes.last().map(|s| s.id));
        }
        true
    }

    /// Moves several scenes under `parent` as **one** undo step (#366).
    ///
    /// The whole batch is validated before anything changes, so a drag of a
    /// selection is all-or-nothing: if one member would produce an unusable tree
    /// the caller gets the same typed refusal a single move reports and the
    /// collection is untouched. A partially applied move that looks like it
    /// worked is exactly the bug this prevents.
    ///
    /// Dropping a selection onto one of its own members is refused as
    /// [`SceneHierarchyError::SelfParent`] for that member: the folder would
    /// become its own ancestor.
    pub fn set_parent_many(
        &mut self,
        ids: &[Uuid],
        parent: Option<Uuid>,
    ) -> Result<usize, SceneHierarchyError> {
        if let Some(parent_id) = parent {
            if ids.contains(&parent_id) {
                return Err(SceneHierarchyError::SelfParent(parent_id));
            }
            if self.get(parent_id).is_none() {
                return Err(SceneHierarchyError::UnknownParent(parent_id));
            }
        }
        for id in ids {
            if self.get(*id).is_none() {
                return Err(SceneHierarchyError::UnknownScene(*id));
            }
            if let Some(parent_id) = parent {
                if self.is_descendant_of(parent_id, *id) {
                    return Err(SceneHierarchyError::Cycle {
                        scene: *id,
                        parent: parent_id,
                    });
                }
            }
        }
        let before = self.snapshot();
        let mut moved = 0;
        for id in ids {
            if let Some(scene) = self.scenes.iter_mut().find(|s| s.id == *id) {
                scene.parent = parent;
                moved += 1;
            }
        }
        if moved > 0 {
            self.record_change(before);
        }
        Ok(moved)
    }

    /// Sets the colour label of several scenes as one undo step (#366). Returns
    /// how many scenes exist; unknown IDs are skipped.
    pub fn set_color_many(&mut self, ids: &[Uuid], color: u32) -> usize {
        let before = self.snapshot();
        let mut changed = 0;
        for id in ids {
            if let Some(scene) = self.scenes.iter_mut().find(|s| s.id == *id) {
                scene.color = color;
                changed += 1;
            }
        }
        if changed > 0 {
            self.record_change(before);
        }
        changed
    }

    /// Marks several scenes as live scenes or components as one undo step (#366).
    /// Returns how many scenes exist; unknown IDs are skipped.
    pub fn set_kind_many(&mut self, ids: &[Uuid], kind: SceneKind) -> usize {
        let before = self.snapshot();
        let mut changed = 0;
        for id in ids {
            if let Some(scene) = self.scenes.iter_mut().find(|s| s.id == *id) {
                scene.kind = kind;
                changed += 1;
            }
        }
        if changed > 0 {
            self.record_change(before);
        }
        changed
    }

    /// Moves a scene under `parent` (`None` moves it back to the top level).
    ///
    /// Refuses assignments that would produce an unusable tree: an unknown
    /// scene or parent, a scene as its own parent, and a parent that is inside
    /// the moved scene's own subtree (which would make the hierarchy a cycle
    /// and hang a naive renderer). The rule is the same one a file manager
    /// applies when you drop a folder into itself.
    pub fn set_parent(
        &mut self,
        id: Uuid,
        parent: Option<Uuid>,
    ) -> Result<(), SceneHierarchyError> {
        if self.get(id).is_none() {
            return Err(SceneHierarchyError::UnknownScene(id));
        }
        if let Some(parent_id) = parent {
            if parent_id == id {
                return Err(SceneHierarchyError::SelfParent(id));
            }
            if self.get(parent_id).is_none() {
                return Err(SceneHierarchyError::UnknownParent(parent_id));
            }
            if self.is_descendant_of(parent_id, id) {
                return Err(SceneHierarchyError::Cycle {
                    scene: id,
                    parent: parent_id,
                });
            }
        }
        let before = self.snapshot();
        if let Some(scene) = self.scenes.iter_mut().find(|s| s.id == id) {
            scene.parent = parent;
        }
        self.record_change(before);
        Ok(())
    }

    /// Sets the color label of a scene; returns `false` for an unknown ID.
    pub fn set_color(&mut self, id: Uuid, color: u32) -> bool {
        let before = self.snapshot();
        let Some(scene) = self.scenes.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        scene.color = color;
        self.record_change(before);
        true
    }

    /// Marks a scene as a live scene or a reusable component; returns `false`
    /// for an unknown ID.
    pub fn set_kind(&mut self, id: Uuid, kind: SceneKind) -> bool {
        let before = self.snapshot();
        let Some(scene) = self.scenes.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        scene.kind = kind;
        self.record_change(before);
        true
    }

    /// The default transition configured on a folder itself, if any (#368).
    ///
    /// `None` means the folder inherits — from its own nearest ancestor folder,
    /// or from the collection default.
    pub fn folder_transition(&self, folder: Uuid) -> Option<TransitionDefault> {
        self.folder_transitions.get(&folder).copied()
    }

    /// Sets a folder's default transition; returns `false` for an unknown ID.
    ///
    /// Undoable like `set_color`: the default is part of the collection file, so
    /// setting one must never silently rewrite how a show plays without a way
    /// back.
    pub fn set_folder_transition(&mut self, folder: Uuid, transition: TransitionDefault) -> bool {
        if self.get(folder).is_none() {
            return false;
        }
        let before = self.snapshot();
        self.folder_transitions.insert(folder, transition);
        self.record_change(before);
        true
    }

    /// Clears a folder's default so it inherits again. `false` when the folder is
    /// unknown or had no default — clearing nothing is not an undo step.
    pub fn clear_folder_transition(&mut self, folder: Uuid) -> bool {
        if !self.folder_transitions.contains_key(&folder) {
            return false;
        }
        let before = self.snapshot();
        self.folder_transitions.remove(&folder);
        self.record_change(before);
        true
    }

    /// The transition a switch to `scene` plays (#368).
    ///
    /// Resolution order: the nearest ancestor folder that has a default —
    /// walking outwards from `scene.parent` — then `fallback`, which is the
    /// collection default the application supplies from its own settings (the
    /// app default is that value's own fallback).
    ///
    /// An entry applies to everything *inside* the folder, so a folder switched
    /// to directly counts as a scene like any other and inherits from its own
    /// ancestors. That is the grain the issue defines and it keeps "the folder
    /// says how its contents switch" true without a second rule.
    ///
    /// The walk is step-bounded: an imported, hand-edited collection can contain
    /// a cycle, and resolving a transition must not hang the switch.
    pub fn resolve_transition(
        &self,
        scene: Uuid,
        fallback: TransitionDefault,
    ) -> TransitionDefault {
        let mut current = self.get(scene).and_then(|scene| scene.parent);
        let mut steps = 0;
        while let Some(folder) = current {
            if let Some(transition) = self.folder_transitions.get(&folder) {
                return *transition;
            }
            steps += 1;
            if steps > self.scenes.len() {
                break;
            }
            current = self.get(folder).and_then(|scene| scene.parent);
        }
        fallback
    }

    /// Whether `candidate` sits anywhere below `ancestor` in the tree.
    ///
    /// Iterative and step-bounded: imported collections can be hand-edited,
    /// and a corrupt file must not turn a validation call into an endless walk.
    fn is_descendant_of(&self, candidate: Uuid, ancestor: Uuid) -> bool {
        let mut current = self.get(candidate).and_then(|scene| scene.parent);
        let mut steps = 0;
        while let Some(parent) = current {
            if parent == ancestor {
                return true;
            }
            steps += 1;
            if steps > self.scenes.len() {
                break;
            }
            current = self.get(parent).and_then(|scene| scene.parent);
        }
        false
    }

    /// Renames a scene; returns the old name or `None` if the scene is unknown.
    pub fn rename(&mut self, id: Uuid, name: String) -> Option<String> {
        let before = self.snapshot();
        let scene = self.scenes.iter_mut().find(|s| s.id == id)?;
        let old = std::mem::replace(&mut scene.name, name);
        self.record_change(before);
        Some(old)
    }

    /// Switches the active scene. Unknown IDs are ignored (returns false).
    /// The previously active scene is pushed onto the history stack.
    pub fn switch_to(&mut self, id: Uuid) -> bool {
        if !self.scenes.iter().any(|s| s.id == id) {
            return false;
        }
        let before = self.snapshot();
        if self.active != Some(id) {
            if let Some(previous) = self.active {
                self.history.push(previous);
            }
        }
        self.active = Some(id);
        self.record_change(before);
        true
    }

    /// Undo: reverts to the most recently active scene that still exists.
    pub fn switch_back(&mut self) -> bool {
        let before = self.snapshot();
        while let Some(previous) = self.history.pop() {
            if self.scenes.iter().any(|s| s.id == previous) {
                self.active = Some(previous);
                self.record_change(before);
                return true;
            }
        }
        false
    }

    /// Name of the scene collection this manager reads and writes.
    pub fn collection(&self) -> &str {
        &self.collection
    }

    /// Name of the profile the collection belongs to.
    pub fn profile(&self) -> &str {
        &self.profile
    }

    /// Renames the current collection as an undoable change.
    pub fn set_collection(&mut self, name: impl Into<String>) {
        let before = self.snapshot();
        self.collection = name.into();
        self.record_change(before);
    }

    /// Switches the profile name as an undoable change.
    pub fn set_profile(&mut self, name: impl Into<String>) {
        let before = self.snapshot();
        self.profile = name.into();
        self.record_change(before);
    }

    /// Sets the collection/profile context names without an undo step.
    ///
    /// The workspace manager (issue #525) owns the active pair; keeping the
    /// context in sync with a manager operation must not dirty the scene
    /// history or create a step.
    pub fn set_context_names(&mut self, collection: impl Into<String>, profile: impl Into<String>) {
        self.collection = collection.into();
        self.profile = profile.into();
    }

    /// Drops the session navigation stack and the undo/redo history.
    ///
    /// Used when a collection/profile switch or import replaces the live
    /// state: the target starts with empty history.
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Serialize the current scene collection and profile context.
    pub fn export_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Restore a scene collection from JSON. Undo/redo history and the
    /// switch-back stack start empty: both are session state, not the document.
    pub fn import_json(json: &str) -> Result<Self, serde_json::Error> {
        let mut manager: Self = serde_json::from_str(json)?;
        manager.undo_stack.clear();
        manager.redo_stack.clear();
        Ok(manager)
    }

    /// Create a copy with fresh scene IDs so it can be edited independently.
    ///
    /// The copy stays in the source scene's folder and keeps its kind, so
    /// duplicating inside a folder does not eject the copy to the top level.
    pub fn duplicate_scene(&mut self, id: Uuid, name: impl Into<String>) -> Option<Uuid> {
        let source = self.get(id)?.clone();
        let before = self.snapshot();
        let mut copy = source;
        copy.id = Uuid::new_v4();
        copy.name = name.into();
        let new_id = copy.id;
        self.scenes.push(copy);
        self.record_change(before);
        Some(new_id)
    }

    /// Every scene in collection order.
    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    /// Looks a scene up by id.
    pub fn get(&self, id: Uuid) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }

    /// Id of the active scene, or `None` before the first `add`.
    pub fn active(&self) -> Option<Uuid> {
        self.active
    }

    /// The active scene itself, or `None` when nothing is active or its id no longer resolves.
    pub fn active_scene(&self) -> Option<&Scene> {
        self.active.and_then(|id| self.get(id))
    }

    /// The scene active before the current one (top of the history stack).
    pub fn last_active(&self) -> Option<Uuid> {
        self.history.last().copied()
    }

    /// All scene IDs ordered so that children directly follow their parent
    /// (depth-first, folders first) — a stable presentation order for the UI.
    ///
    /// Every scene appears exactly once, even in a collection that was
    /// imported with a dangling or cyclic `parent`: orphaned scenes count as
    /// roots, and a cycle cannot make the walk repeat or hang. A scene hidden
    /// by a broken hierarchy would otherwise be unreachable from the UI.
    pub fn ordered_scenes(&self) -> Vec<Uuid> {
        let mut ordered: Vec<Uuid> = Vec::with_capacity(self.scenes.len());
        let mut visited: HashSet<Uuid> = HashSet::with_capacity(self.scenes.len());
        for scene in &self.scenes {
            let is_root = match scene.parent {
                None => true,
                Some(parent) => self.get(parent).is_none(),
            };
            if is_root {
                self.push_subtree(scene.id, &mut ordered, &mut visited);
            }
        }
        // Anything still unvisited only exists inside a corrupt cycle.
        for scene in &self.scenes {
            self.push_subtree(scene.id, &mut ordered, &mut visited);
        }
        ordered
    }

    fn push_subtree(&self, id: Uuid, out: &mut Vec<Uuid>, visited: &mut HashSet<Uuid>) {
        if !visited.insert(id) {
            return;
        }
        out.push(id);
        for scene in &self.scenes {
            if scene.parent == Some(id) {
                self.push_subtree(scene.id, out, visited);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_new_creates_unique_id_and_name() {
        let scene = Scene::new("Hauptszene".to_string());
        assert_eq!(scene.name, "Hauptszene");
        assert_ne!(scene.id, Uuid::nil());
        assert_eq!(scene.parent, None);
        assert_eq!(scene.color, 0xFFFFFFFF);
    }

    #[test]
    fn scene_with_parent_sets_parent_and_inherits_default_color() {
        let parent = Scene::new("Parent".to_string()).id;
        let child = Scene::with_parent("Child".to_string(), parent);
        assert_eq!(child.parent, Some(parent));
        assert_eq!(child.color, 0xFFFFFFFF);
    }

    #[test]
    fn scene_with_color_sets_custom_color() {
        let scene = Scene::with_color("Colored".to_string(), 0xFF1A73E8);
        assert_eq!(scene.color, 0xFF1A73E8);
        assert_eq!(scene.parent, None);
    }

    #[test]
    fn scene_with_parent_and_color_sets_both() {
        let parent = Scene::new("Parent".to_string()).id;
        let child = Scene::with_parent_and_color("Child".to_string(), parent, 0xFF36A2EB);
        assert_eq!(child.parent, Some(parent));
        assert_eq!(child.color, 0xFF36A2EB);
    }

    #[test]
    fn manager_first_scene_becomes_active() {
        let mut mgr = SceneManager::new();
        assert_eq!(mgr.active(), None);
        let id = mgr.add(Scene::new("Game".to_string()));
        assert_eq!(mgr.active(), Some(id));
        assert_eq!(mgr.active_scene().map(|s| s.name.as_str()), Some("Game"));
    }

    #[test]
    fn manager_switch_changes_active_and_tracks_last_active() {
        let mut mgr = SceneManager::new();
        let a = mgr.add(Scene::new("A".to_string()));
        let b = mgr.add(Scene::new("B".to_string()));
        assert_eq!(mgr.active(), Some(a));

        assert!(mgr.switch_to(b));
        assert_eq!(mgr.active(), Some(b));
        assert_eq!(mgr.last_active(), Some(a));

        // Switching to the same scene is a no-op for last_active.
        assert!(mgr.switch_to(b));
        assert_eq!(mgr.last_active(), Some(a));

        // Unknown IDs are rejected.
        assert!(!mgr.switch_to(Uuid::new_v4()));
        assert_eq!(mgr.active(), Some(b));
    }

    #[test]
    fn manager_undo_redo_restores_scene_add_and_name_changes() {
        let mut mgr = SceneManager::new();
        let id = mgr.add(Scene::new("Game".to_string()));
        assert!(mgr.can_undo());
        assert!(mgr.undo());
        assert!(mgr.scenes().is_empty());
        assert_eq!(mgr.active(), None);
        assert!(mgr.can_redo());
        assert!(mgr.redo());
        assert_eq!(mgr.get(id).map(|s| s.name.as_str()), Some("Game"));

        mgr.rename(id, "Live".to_string());
        assert!(mgr.undo());
        assert_eq!(mgr.get(id).map(|s| s.name.as_str()), Some("Game"));
        assert!(mgr.redo());
        assert_eq!(mgr.get(id).map(|s| s.name.as_str()), Some("Live"));
    }

    #[test]
    fn manager_new_change_clears_redo_stack() {
        let mut mgr = SceneManager::new();
        let a = mgr.add(Scene::new("A".to_string()));
        mgr.add(Scene::new("B".to_string()));
        assert!(mgr.undo());
        assert!(mgr.can_redo());
        mgr.rename(a, "Renamed".to_string());
        assert!(!mgr.can_redo());
    }

    #[test]
    fn manager_switch_back_is_undoable() {
        let mut mgr = SceneManager::new();
        let a = mgr.add(Scene::new("A".to_string()));
        let b = mgr.add(Scene::new("B".to_string()));
        mgr.switch_to(b);
        assert!(mgr.switch_back());
        assert_eq!(mgr.active(), Some(a));
        assert!(mgr.undo());
        assert_eq!(mgr.active(), Some(b));
        assert!(mgr.redo());
        assert_eq!(mgr.active(), Some(a));
    }

    #[test]
    fn manager_switch_back_returns_to_previous_scene() {
        let mut mgr = SceneManager::new();
        let a = mgr.add(Scene::new("A".to_string()));
        let b = mgr.add(Scene::new("B".to_string()));
        let c = mgr.add(Scene::new("C".to_string()));
        mgr.switch_to(b);
        mgr.switch_to(c);
        assert_eq!(mgr.active(), Some(c));

        assert!(mgr.switch_back());
        assert_eq!(mgr.active(), Some(b));
        assert_eq!(mgr.last_active(), Some(a));

        assert!(mgr.switch_back());
        assert_eq!(mgr.active(), Some(a));
        assert_eq!(mgr.last_active(), None);

        // History exhausted → false, active unchanged.
        assert!(!mgr.switch_back());
        assert_eq!(mgr.active(), Some(a));

        // A fresh manager without switching history returns false.
        let mut fresh = SceneManager::new();
        fresh.add(Scene::new("Only".to_string()));
        assert!(!fresh.switch_back());
        assert!(fresh.active().is_some());
    }

    #[test]
    fn manager_remove_unknown_returns_false() {
        let mut mgr = SceneManager::new();
        mgr.add(Scene::new("A".to_string()));
        assert!(!mgr.remove(Uuid::new_v4()));
        assert_eq!(mgr.scenes().len(), 1);
    }

    #[test]
    fn manager_remove_active_falls_back_to_last_scene() {
        let mut mgr = SceneManager::new();
        let a = mgr.add(Scene::new("A".to_string()));
        let b = mgr.add(Scene::new("B".to_string()));
        mgr.switch_to(b);
        assert!(mgr.remove(b));
        assert_eq!(mgr.scenes().len(), 1);
        assert_eq!(mgr.active(), Some(a));
    }

    #[test]
    fn manager_remove_last_scene_clears_active() {
        let mut mgr = SceneManager::new();
        let a = mgr.add(Scene::new("A".to_string()));
        assert!(mgr.remove(a));
        assert_eq!(mgr.scenes().len(), 0);
        assert_eq!(mgr.active(), None);
    }

    #[test]
    fn manager_rename_updates_name_and_reports_old() {
        let mut mgr = SceneManager::new();
        let a = mgr.add(Scene::new("Old".to_string()));
        assert_eq!(mgr.rename(a, "New".to_string()), Some("Old".to_string()));
        assert_eq!(mgr.get(a).map(|s| s.name.as_str()), Some("New"));

        assert_eq!(mgr.rename(Uuid::new_v4(), "X".to_string()), None);
    }

    #[test]
    fn manager_duplicate_scene_has_fresh_id_and_preserves_content() {
        let mut mgr = SceneManager::new();
        let original = mgr.add(Scene::with_color("Original".to_string(), 0xFF123456));
        let duplicate = mgr.duplicate_scene(original, "Copy").unwrap();
        assert_ne!(original, duplicate);
        assert_eq!(mgr.get(duplicate).unwrap().name, "Copy");
        assert_eq!(mgr.get(duplicate).unwrap().color, 0xFF123456);
        assert_eq!(mgr.scenes().len(), 2);
    }

    #[test]
    fn without_undo_keeps_an_edit_out_of_the_scene_history() {
        let mut mgr = SceneManager::new();
        // The setup runs unrecorded too, so the manager owns a scene but starts
        // with an empty history.
        let original = mgr.without_undo(|scenes| scenes.add(Scene::new("Main".to_string())));
        assert!(!mgr.can_undo());
        assert_eq!(mgr.undo_seq(), None);

        let duplicate = mgr
            .without_undo(|scenes| scenes.duplicate_scene(original, "Copy"))
            .expect("duplicate");
        assert_ne!(duplicate, original);
        assert_eq!(mgr.scenes().len(), 2);
        assert!(!mgr.can_undo(), "the compound owner records the step");
        assert_eq!(mgr.undo_seq(), None);

        // Recording resumes after the scope, with a stamp the caller can order
        // against the other histories.
        mgr.rename(original, "Renamed".to_string());
        assert!(mgr.can_undo());
        assert!(mgr.undo_seq().is_some());
    }

    #[test]
    fn undo_and_redo_entries_carry_increasing_change_stamps() {
        let mut mgr = SceneManager::new();
        mgr.add(Scene::new("A".to_string()));
        let first = mgr.undo_seq().expect("a stamped step");
        mgr.add(Scene::new("B".to_string()));
        let second = mgr.undo_seq().expect("a stamped step");
        assert!(second > first, "{second} must be newer than {first}");

        assert!(mgr.undo());
        let redo = mgr.redo_seq().expect("a stamped redo step");
        assert!(redo > second, "the undone step is the newest change");
    }

    #[test]
    fn manager_collection_and_profile_are_switchable() {
        let mut mgr = SceneManager::new();
        assert_eq!(mgr.collection(), "Default");
        assert_eq!(mgr.profile(), "Default");
        mgr.set_collection("Gaming");
        mgr.set_profile("Streaming");
        assert_eq!(mgr.collection(), "Gaming");
        assert_eq!(mgr.profile(), "Streaming");
        assert!(mgr.undo());
        assert_eq!(mgr.profile(), "Default");
        assert!(mgr.undo());
        assert_eq!(mgr.collection(), "Default");
        assert!(mgr.redo());
        assert_eq!(mgr.collection(), "Gaming");
    }

    #[test]
    fn set_context_names_and_clear_history_leave_no_undo_step() {
        let mut mgr = SceneManager::new();
        mgr.add(Scene::new("Main".to_string()));
        let undo_before = mgr.undo_seq();
        mgr.set_context_names("Gaming", "Streaming");
        assert_eq!(mgr.collection(), "Gaming");
        assert_eq!(mgr.profile(), "Streaming");
        assert_eq!(mgr.undo_seq(), undo_before, "context names are not an edit");
        mgr.clear_history();
        assert!(!mgr.can_undo());
        assert!(!mgr.can_redo());
        assert_eq!(mgr.last_active(), None);
    }

    #[test]
    fn manager_collection_profile_round_trip_preserves_context_and_resets_history() {
        let mut original = SceneManager::new();
        original.add(Scene::new("Gameplay".to_string()));
        original.set_collection("Gaming");
        original.set_profile("Streaming");
        let json = original.export_json().expect("export scene collection");
        let restored = SceneManager::import_json(&json).expect("import scene collection");
        assert_eq!(restored.collection(), "Gaming");
        assert_eq!(restored.profile(), "Streaming");
        assert_eq!(restored.scenes(), original.scenes());
        assert!(!restored.can_undo());
        assert!(!restored.can_redo());
    }

    #[test]
    fn manager_export_keeps_the_switch_history_out_of_the_collection_format() {
        // The switch-back stack is session navigation, the sibling of
        // undo/redo: exporting and restoring a collection must not resurrect
        // it, or the first "switch back" after a restart would jump to a scene
        // from the previous session.
        let mut manager = SceneManager::new();
        let first = manager.add(Scene::new("Gameplay".to_string()));
        let second = manager.add(Scene::new("Chatting".to_string()));
        manager.switch_to(first);
        manager.switch_to(second);
        assert_eq!(manager.last_active(), Some(first));

        let json = manager.export_json().expect("export scene collection");
        assert!(
            !json.contains("\"history\""),
            "the collection format must not carry the switch history: {json}"
        );
        let mut restored = SceneManager::import_json(&json).expect("import scene collection");
        assert_eq!(
            restored.active(),
            Some(second),
            "the active scene is document state"
        );
        assert_eq!(
            restored.last_active(),
            None,
            "a restored collection must not remember the previous session's switches"
        );
        assert!(
            !restored.switch_back(),
            "switch_back must be a no-op in a freshly restored collection"
        );
        assert_eq!(restored.active(), Some(second));
    }

    #[test]
    fn manager_import_rejects_invalid_json() {
        assert!(SceneManager::import_json("not json").is_err());
    }

    #[test]
    fn manager_ordered_scenes_groups_children_under_parents() {
        let mut mgr = SceneManager::new();
        let parent = mgr.add(Scene::new("Folder".to_string()));
        let child1 = mgr.add(Scene::with_parent("Child 1".to_string(), parent));
        let other = mgr.add(Scene::new("Top".to_string()));
        let child2 = mgr.add(Scene::with_parent("Child 2".to_string(), parent));

        let ids = mgr.ordered_scenes();
        let names: Vec<&str> = ids
            .iter()
            .map(|id| mgr.get(*id).map(|s| s.name.as_str()).unwrap_or(""))
            .collect();
        assert_eq!(names, vec!["Folder", "Child 1", "Child 2", "Top"]);
        // Every added scene is present exactly once, and child ids are grouped
        // under their parent regardless of insertion order.
        assert_eq!(ids.len(), 4);
        assert!(ids.contains(&parent));
        assert!(ids.contains(&child1));
        assert!(ids.contains(&child2));
        assert!(ids.contains(&other));
    }
}
