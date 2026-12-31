//! Import an OBS Studio scene collection into Rivulet's scene model
//! ([#367](https://github.com/thoser666/Rivulet/issues/367)).
//!
//! The mapping is the one `docs/scene-management.md` describes: an OBS scene
//! becomes a [`crate::Scene`], an OBS group becomes a scene other scenes point
//! at through `parent`, and a group inside a group points at the enclosing
//! group. What this module adds is the part a user actually needs: reading the
//! collection file, binding the OBS scene items as sources with their
//! transform, crop, visibility and lock state, and *reporting* everything that
//! has no counterpart instead of dropping it silently.
//!
//! # What is carried, and what is not
//!
//! | OBS | Rivulet |
//! | --- | --- |
//! | Scene | [`crate::Scene`] (`kind = Primary`) |
//! | Group | [`crate::Scene`] that its members point at via `parent` |
//! | Scene / group item | [`crate::SourceManager`] binding in that scene |
//! | `pos`, `rot`, `bounds`, `crop_*`, `visible`, `locked` | [`crate::Transform`], [`crate::Crop`], binding flags |
//! | Source type | [`crate::SourceKind`] for the types in [`source_kind`]; unknown plugin types become [`crate::SourceKind::Placeholder`] with their OBS type |
//! | `device_id` / `window` / `monitor` | [`crate::Source::device_id`] |
//! | OBS `chroma_key_filter` / `chroma_key_filter_v2` | [`crate::Source::chroma_key`] (enabled, colour, similarity, smoothness, spill reduction) |
//! | `volume` / `muted` on audio sources | [`crate::AudioSource`] payload in [`crate::Source::audio`] |
//! | `volume` / `muted` on media sources | [`crate::MediaSource`] payload in [`crate::Source::media`] |
//! | Any other OBS filter | Not carried; reported per filter as [`ObsImportNote::FilterNotCarried`] with its OBS id |
//! | `volume` / `muted` on other source kinds | Not carried when non-default; reported as [`ObsImportNote::PayloadNotCarried`] |
//!
//! OBS stores the base canvas a collection was authored on: OBS 31+ writes it as
//! the top-level `resolution`, the canvas every saved `pos` and `bounds` is in
//! (checked against real 31+ collections: an item at `pos: 0,0` carries
//! `pos_rel: -1.7778,-1.0`, the normalized position on 1920x1080). A collection
//! migrated to relative coordinates also records the canvas it was migrated
//! from as `migration_resolution`; older files leave both out. Rivulet composes
//! on the fixed [`crate::LIVE_CANVAS_WIDTH`] x [`crate::LIVE_CANVAS_HEIGHT`]
//! program canvas, so a collection from a different base is rescaled: every
//! position and size is multiplied by the canvas ratio instead of landing at
//! the wrong place, and the report says so
//! ([`ObsImportNote::CanvasRescaled`]). `migration_resolution` is the fallback
//! when `resolution` is missing. The `canvases` array is deliberately not read:
//! OBS stores only `{"info": {"name", "uuid", "private", "flags"}}` per
//! canvas, so it names extra canvases without carrying a resolution. A
//! collection that names no canvas is taken to be 1920x1080 - the OBS default -
//! and nothing is scaled. Crop and rotation keep their values: a crop counts
//! source pixels and an angle is canvas-independent.
//!
//! Deliberately **not** carried, each reported as an [`ObsImportNote`]:
//!
//! - the payload of a source (`url`, `file`, `text`, ...): [`crate::Source`]
//!   has no field for it, the payload lives in the per-kind source modules;
//! - an OBS source type without a Rivulet counterpart: it is imported as a
//!   [`crate::SourceKind::Placeholder`] that keeps its binding, transform,
//!   crop and visibility, plus the original OBS type. The report names it in
//!   [`ObsImportNote::PlaceholderSource`]; only a source with no OBS type at
//!   all cannot be represented and is skipped;
//! - the collection's global transition: Rivulet's transition overrides are
//!   per folder ([#368](https://github.com/thoser666/Rivulet/issues/368)), not
//!   a collection-wide default;
//! - OBS's `scale`: it is relative to the source's native size, which the
//!   collection file does not contain. Items without `bounds` keep Rivulet's
//!   default frame size and the report names them.
//!
//! Nothing here touches GStreamer, hardware or the filesystem beyond reading
//! the collection file, so the mapper is testable in milliseconds.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::audio_source::{AudioSource, AudioSourceKind};
use crate::media_source::MediaSource;
use crate::scene::{Scene, SceneManager};
use crate::source::{ChromaKey, Crop, Source, SourceKind, SourceManager, Transform};

/// The OBS source id of a scene container.
const OBS_SCENE: &str = "scene";

/// The OBS source id of a group container.
const OBS_GROUP: &str = "group";

/// One thing the import could not carry one-to-one.
///
/// Every variant names the OBS object it is about, so a user can find it in
/// OBS and decide what to do, instead of discovering a gap months later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ObsImportNote {
    /// An OBS source type Rivulet has no counterpart for, imported as a
    /// [`crate::SourceKind::Placeholder`] with the original OBS type retained.
    PlaceholderSource {
        /// The OBS source name.
        name: String,
        /// The OBS source type (`obs_nvidia_denoiser`, ...).
        obs_id: String,
    },
    /// An OBS source that cannot be represented at all (for example a missing
    /// source type). The source is skipped; its name and OBS type are reported.
    UnsupportedSource {
        /// The OBS source name.
        name: String,
        /// The OBS source type, empty when the collection omitted it.
        obs_id: String,
    },
    /// A mapped source whose payload has no field in [`crate::Source`].
    PayloadNotCarried {
        /// The OBS source name.
        source: String,
        /// The settings key that held the payload (`url`, `file`, `text`, ...).
        field: String,
    },
    /// An OBS filter Rivulet has no counterpart for, or an additional filter
    /// beyond the single chroma-key slot. The filter is not applied; the
    /// report names it by its OBS name and type id.
    FilterNotCarried {
        /// The OBS source the filter belongs to.
        source: String,
        /// The filter name shown in OBS.
        filter: String,
        /// The OBS filter type id (`color_filter_v2`, ...).
        obs_id: String,
    },
    /// The collection was authored on a different base canvas than Rivulet's
    /// 1920x1080 program canvas, so every position and size was scaled.
    CanvasRescaled {
        /// Base canvas width the collection was authored on, in pixels.
        from_width: u32,
        /// Base canvas height the collection was authored on, in pixels.
        from_height: u32,
    },
    /// An item whose OBS `scale` could not be converted because the collection
    /// does not contain the source's native size and the item has no `bounds`.
    ScaleNotConverted {
        /// The scene or group that holds the item.
        scene: String,
        /// The item (source) name.
        source: String,
    },
    /// The collection had no usable `scene_order`, so the order was derived
    /// from the source list (which OBS writes in creation order).
    SceneOrderDerived,
    /// `current_scene` named a scene the collection does not contain.
    ActiveSceneUnknown {
        /// The name `current_scene` held.
        name: String,
    },
    /// A scene item referenced a source the collection does not define.
    DanglingItem {
        /// The scene or group that holds the dangling item.
        scene: String,
        /// The item name that did not resolve.
        source: String,
    },
    /// A `groups[]` entry had no matching group source, so its members were
    /// imported at the top level instead of disappearing.
    DanglingGroup {
        /// The group name from the `groups` list.
        name: String,
    },
    /// A group appeared inside itself; the nesting was cut at that point.
    GroupCycle {
        /// The group whose membership closed the cycle.
        name: String,
    },
    /// An OBS source carries audio properties (`sync`, `monitoring_type`,
    /// `balance`) that the scene import has no audio-source record for.
    AudioPropertiesNotCarried {
        /// The OBS source name.
        source: String,
        /// The settings keys that were present (`sync`, `monitoring_type`, `balance`).
        fields: Vec<String>,
    },
    /// The collection's global transition has no Rivulet counterpart.
    TransitionNotCarried {
        /// The OBS transition name (`Fade`, `Cut`, ...).
        name: String,
        /// The OBS transition duration in milliseconds.
        duration_ms: Option<u64>,
    },
}

impl ObsImportNote {
    /// i18n key of the action that fixes this note, for the GUI checklist.
    ///
    /// The key names the fix, not the problem: [`Self::describe`] already says
    /// what was skipped or approximated, and the checklist tells the user what
    /// to do about it. Several variants share one action, so the checklist
    /// stays short and readable.
    pub fn checklist_hint(&self) -> &'static str {
        match self {
            Self::UnsupportedSource { .. } | Self::DanglingItem { .. } => {
                "obs_check_hint_add_source"
            }
            Self::PlaceholderSource { .. } => "obs_check_hint_replace_placeholder",
            Self::PayloadNotCarried { .. } | Self::FilterNotCarried { .. } => {
                "obs_check_hint_recreate_effect"
            }
            Self::CanvasRescaled { .. } | Self::ScaleNotConverted { .. } => {
                "obs_check_hint_check_layout"
            }
            Self::SceneOrderDerived => "obs_check_hint_check_order",
            Self::ActiveSceneUnknown { .. } => "obs_check_hint_pick_scene",
            Self::DanglingGroup { .. } | Self::GroupCycle { .. } => "obs_check_hint_check_groups",
            Self::AudioPropertiesNotCarried { .. } => "obs_check_hint_check_audio",
            Self::TransitionNotCarried { .. } => "obs_check_hint_set_transition",
        }
    }

    /// One human-readable line for the CLI report and the GUI list.
    pub fn describe(&self) -> String {
        match self {
            Self::PlaceholderSource { name, obs_id } => format!(
                "imported source {name:?} as a placeholder: no Rivulet counterpart for OBS type {obs_id:?}"
            ),
            Self::UnsupportedSource { name, obs_id } => {
                if obs_id.is_empty() {
                    format!("skipped source {name:?}: the OBS source type is missing")
                } else {
                    format!("skipped source {name:?}: no Rivulet counterpart for OBS type {obs_id:?}")
                }
            }
            Self::PayloadNotCarried { source, field } => format!(
                "{source:?}: OBS setting {field:?} has no counterpart in a Rivulet source (not carried)"
            ),
            Self::FilterNotCarried {
                source,
                filter,
                obs_id,
            } => format!(
                "{source:?}: OBS filter {filter:?} ({obs_id:?}) has no Rivulet counterpart (not carried)"
            ),
            Self::CanvasRescaled {
                from_width,
                from_height,
            } => format!(
                "the collection was authored on a {from_width}x{from_height} canvas; positions and sizes \
                 were scaled to the 1920x1080 program canvas (crop and rotation keep their values)"
            ),
            Self::ScaleNotConverted { scene, source } => format!(
                "{scene:?}/{source:?}: OBS scale is relative to the source size, which the collection \
                 does not contain; the item keeps the default frame size"
            ),
            Self::SceneOrderDerived => {
                "no usable `scene_order`: the order follows the source list".to_string()
            }
            Self::ActiveSceneUnknown { name } => {
                format!("`current_scene` {name:?} does not exist; the first scene stays active")
            }
            Self::DanglingItem { scene, source } => format!(
                "{scene:?}: item {source:?} references a source the collection does not define"
            ),
            Self::DanglingGroup { name } => format!(
                "the `groups` entry {name:?} has no group source; its members were imported at the \
                 top level"
            ),
            Self::GroupCycle { name } => {
                format!("group {name:?} contains itself; the nesting stops there")
            }
            Self::AudioPropertiesNotCarried { source, fields } => format!(
                "{source:?}: OBS audio settings {} are not carried; set sync offset, monitoring and pan in the Mixer's Advanced audio dialog",
                fields.join(", ")
            ),
            Self::TransitionNotCarried {
                name,
                duration_ms,
            } => match duration_ms {
                Some(ms) => format!(
                    "transition {name:?} ({ms} ms) is not carried: Rivulet overrides transitions per folder"
                ),
                None => format!(
                    "transition {name:?} is not carried: Rivulet overrides transitions per folder"
                ),
            },
        }
    }
}

/// What an import produced, beyond the two managers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObsImportReport {
    /// The OBS collection name (`"Untitled"` in a fresh OBS install).
    pub collection: String,
    /// Primary scenes created (OBS scenes, excluding groups).
    pub scenes: usize,
    /// Folder scenes created (one per OBS group).
    pub folders: usize,
    /// Sources mapped into the [`SourceManager`], including placeholders.
    pub sources: usize,
    /// Scene-item bindings created.
    pub bindings: usize,
    /// Sources imported as [`crate::SourceKind::Placeholder`] because their
    /// OBS type has no Rivulet counterpart. Part of [`Self::sources`].
    #[serde(default)]
    pub placeholders: usize,
    /// OBS sources skipped because they cannot be represented at all.
    pub skipped: usize,
    /// Everything that did not map one-to-one, in generation order.
    pub notes: Vec<ObsImportNote>,
}

impl ObsImportReport {
    /// Whether the import lost or approximated anything.
    pub fn has_notes(&self) -> bool {
        !self.notes.is_empty()
    }

    /// The differences as checklist rows: the fix hint plus the detail line,
    /// in report order. Empty when the import mapped everything.
    pub fn checklist(&self) -> Vec<(&'static str, String)> {
        self.notes
            .iter()
            .map(|note| (note.checklist_hint(), note.describe()))
            .collect()
    }

    /// The human-readable report the CLI prints and the GUI shows before
    /// applying an import.
    pub fn describe(&self) -> String {
        let mut out = format!(
            "OBS import: {}\n  scenes: {} primary, {} folder(s)\n  sources: {} mapped ({} as placeholder), {} skipped\n  items: {} bound\n",
            self.collection,
            self.scenes,
            self.folders,
            self.sources,
            self.placeholders,
            self.skipped,
            self.bindings
        );
        if self.notes.is_empty() {
            out.push_str("  every source and item mapped without a difference\n");
        } else {
            out.push_str(&format!("  differences ({}):\n", self.notes.len()));
            for note in &self.notes {
                out.push_str(&format!("  - {}\n", note.describe()));
            }
        }
        out
    }
}

/// What a merge would add to the live collection, and which names had to
/// change to stay unique.
///
/// Replace hands the imported managers over as they are. Merge keeps the live
/// ones, so two decisions need a rule: a scene name that already exists gets a
/// number (`Game` -> `Game (2)`), and the imported ids stay as they are because
/// [`ObsImport`] mints fresh ones, so an imported source never shares a payload
/// with a live source. The preview is exactly the plan [`ObsImport::merge_into`]
/// applies, so the modal can show what will be added before anything changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObsMergePreview {
    /// Scenes and folders added. A merge never removes anything.
    pub scenes_added: usize,
    /// Sources added next to the live ones.
    pub sources_added: usize,
    /// Scene items bound inside the added scenes.
    pub bindings_added: usize,
    /// `(incoming name, name it got)` for every scene renamed to stay unique.
    pub renames: Vec<(String, String)>,
}

impl ObsMergePreview {
    /// Whether the merge would change anything at all.
    pub fn is_empty(&self) -> bool {
        self.scenes_added == 0 && self.sources_added == 0 && self.bindings_added == 0
    }
}

/// What a collection file held when it was imported.
///
/// An OBS collection keeps changing in OBS after the import: a scene is added,
/// a source is renamed, an effect is removed. Rivulet cannot read OBS's live
/// state, so it keeps this small summary of the file it read and compares a
/// fresh read with it ([`ObsImportRecord::diff`]). Only names and the report
/// are kept, not the mapped managers: a name is what the user sees in both
/// apps, and a rename is the change a silent re-import gets wrong.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObsImportRecord {
    /// The file the import read.
    pub path: PathBuf,
    /// Collection name the file carried.
    pub collection: String,
    /// Scene and folder names the import created, in file order.
    pub scenes: Vec<String>,
    /// Source names the import mapped, in file order.
    pub sources: Vec<String>,
    /// The report the import produced.
    pub report: ObsImportReport,
}

/// What changed in a collection file since it was imported.
///
/// A rename shows up as one removed and one added name: the file carries no
/// identity that survives an OBS edit, so guessing a rename from a similar
/// name would report a change that did not happen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObsImportDiff {
    /// `(then, now)` when the collection name changed.
    pub collection: Option<(String, String)>,
    /// Scenes and folders the file now has and the import did not.
    pub scenes_added: Vec<String>,
    /// Scenes and folders the import had and the file no longer has.
    pub scenes_removed: Vec<String>,
    /// Sources the file now has and the import did not.
    pub sources_added: Vec<String>,
    /// Sources the import had and the file no longer has.
    pub sources_removed: Vec<String>,
    /// Differences the current file reports and the import did not.
    pub notes_added: usize,
    /// Differences the import reported and the current file does not.
    pub notes_resolved: usize,
}

impl ObsImportDiff {
    /// Whether the file still matches what was imported.
    pub fn is_empty(&self) -> bool {
        self.collection.is_none()
            && self.scenes_added.is_empty()
            && self.scenes_removed.is_empty()
            && self.sources_added.is_empty()
            && self.sources_removed.is_empty()
            && self.notes_added == 0
            && self.notes_resolved == 0
    }

    /// The change as plain lines, one per item, for the CLI and for tests.
    ///
    /// The GUI builds its own localized lines from the same fields.
    pub fn describe(&self) -> String {
        if self.is_empty() {
            return "the collection file is unchanged since the import".to_string();
        }
        let mut out = String::new();
        if let Some((then, now)) = &self.collection {
            out.push_str(&format!("collection renamed: {then:?} -> {now:?}\n"));
        }
        for (label, names) in [
            ("scenes added", &self.scenes_added),
            ("scenes removed", &self.scenes_removed),
            ("sources added", &self.sources_added),
            ("sources removed", &self.sources_removed),
        ] {
            if !names.is_empty() {
                out.push_str(&format!("  {label}: {}\n", names.join(", ")));
            }
        }
        if self.notes_added > 0 {
            out.push_str(&format!("  new differences: {}\n", self.notes_added));
        }
        if self.notes_resolved > 0 {
            out.push_str(&format!(
                "  resolved differences: {}\n",
                self.notes_resolved
            ));
        }
        out
    }
}

impl ObsImportRecord {
    /// Compare a fresh read of the same file with this record.
    pub fn diff(&self, current: &ObsImport) -> ObsImportDiff {
        let now = current.record(&self.path);
        let before_scenes: HashSet<&str> = self.scenes.iter().map(String::as_str).collect();
        let now_scenes: HashSet<&str> = now.scenes.iter().map(String::as_str).collect();
        let before_sources: HashSet<&str> = self.sources.iter().map(String::as_str).collect();
        let now_sources: HashSet<&str> = now.sources.iter().map(String::as_str).collect();
        ObsImportDiff {
            collection: (self.collection != now.collection)
                .then(|| (self.collection.clone(), now.collection.clone())),
            scenes_added: now
                .scenes
                .iter()
                .filter(|name| !before_scenes.contains(name.as_str()))
                .cloned()
                .collect(),
            scenes_removed: self
                .scenes
                .iter()
                .filter(|name| !now_scenes.contains(name.as_str()))
                .cloned()
                .collect(),
            sources_added: now
                .sources
                .iter()
                .filter(|name| !before_sources.contains(name.as_str()))
                .cloned()
                .collect(),
            sources_removed: self
                .sources
                .iter()
                .filter(|name| !now_sources.contains(name.as_str()))
                .cloned()
                .collect(),
            notes_added: now
                .report
                .notes
                .iter()
                .filter(|note| !self.report.notes.contains(note))
                .count(),
            notes_resolved: self
                .report
                .notes
                .iter()
                .filter(|note| !now.report.notes.contains(note))
                .count(),
        }
    }
}

impl ObsImport {
    /// The summary this import leaves behind for [`ObsImportRecord::diff`].
    pub fn record(&self, path: &Path) -> ObsImportRecord {
        let (sources, _) = self.sources.current_collection();
        ObsImportRecord {
            path: path.to_owned(),
            collection: self.collection.clone(),
            scenes: self
                .scenes
                .scenes()
                .iter()
                .map(|s| s.name.clone())
                .collect(),
            sources: sources.iter().map(|s| s.name.clone()).collect(),
            report: self.report.clone(),
        }
    }

    /// The plan a merge into `live` would apply, without touching anything.
    ///
    /// Names are compared exactly, the same way the rename rule and the model
    /// compare them: `Game` and `game` stay distinct scenes, so a merge never
    /// renames a scene whose name merely looks similar.
    pub fn merge_preview(
        &self,
        live: &SceneManager,
        live_sources: &SourceManager,
    ) -> ObsMergePreview {
        let mut taken: HashSet<String> = live
            .scenes()
            .iter()
            .map(|scene| scene.name.clone())
            .collect();
        let mut preview = ObsMergePreview::default();
        for scene in self.scenes.scenes() {
            let name = unique_scene_name(&scene.name, &taken);
            if name != scene.name {
                preview.renames.push((scene.name.clone(), name.clone()));
            }
            taken.insert(name);
            preview.scenes_added += 1;
        }
        let (sources, bindings) = self.sources.current_collection();
        let live_source_ids: HashSet<Uuid> = live_sources
            .sources()
            .iter()
            .map(|source| source.id)
            .collect();
        preview.sources_added = sources
            .iter()
            .filter(|source| !live_source_ids.contains(&source.id))
            .count();
        // A pair counts once: OBS files can list the same group item twice
        // (`groups[].items` and the group's own item list), and a merge must
        // not turn that into two bindings.
        let mut pairs: HashSet<(Uuid, Uuid)> = live_sources
            .current_collection()
            .1
            .iter()
            .map(|binding| (binding.source_id, binding.scene_id))
            .collect();
        let added = bindings
            .iter()
            .filter(|binding| pairs.insert((binding.source_id, binding.scene_id)))
            .count();
        preview.bindings_added = added;
        preview
    }

    /// Add this collection to the live one instead of replacing it.
    ///
    /// The live scenes, sources and their bindings stay untouched; the imported
    /// ones are appended, scene names that already exist get a number, and the
    /// imported ids are kept, so every imported binding still names its own
    /// source. A collection with no scene does not exist ([`import_collection`]
    /// refuses it), so a merge always adds at least one scene. The caller owns
    /// the undo step: the GUI suspends both managers' histories and records one
    /// compound step, so `Ctrl+Z` removes the whole merge.
    pub fn merge_into(
        &self,
        live: &mut SceneManager,
        live_sources: &mut SourceManager,
    ) -> ObsMergePreview {
        let preview = self.merge_preview(live, live_sources);
        if preview.is_empty() {
            return preview;
        }
        let mut taken: HashSet<String> = live
            .scenes()
            .iter()
            .map(|scene| scene.name.clone())
            .collect();
        for scene in self.scenes.scenes() {
            let mut scene = scene.clone();
            scene.name = unique_scene_name(&scene.name, &taken);
            taken.insert(scene.name.clone());
            live.add(scene);
        }
        let (sources, bindings) = self.sources.current_collection();
        let mut pairs: HashSet<(Uuid, Uuid)> = live_sources
            .current_collection()
            .1
            .iter()
            .map(|binding| (binding.source_id, binding.scene_id))
            .collect();
        let bindings = bindings
            .into_iter()
            .filter(|binding| pairs.insert((binding.source_id, binding.scene_id)))
            .collect();
        live_sources.merge_collection(sources, bindings);
        preview
    }
}

/// `Name`, or `Name (2)`, `Name (3)`, ... — the first form not in `taken`.
///
/// An empty name (a collection entry OBS itself would not write) becomes
/// `Scene (2)` rather than a bare `(2)`.
fn unique_scene_name(base: &str, taken: &HashSet<String>) -> String {
    let base = if base.trim().is_empty() {
        "Scene"
    } else {
        base
    };
    if !taken.contains(base) {
        return base.to_owned();
    }
    let mut index = 2;
    loop {
        let candidate = format!("{base} ({index})");
        if !taken.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

/// Why a collection could not be imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObsImportError {
    /// The file could not be read.
    Io(String),
    /// The file is not valid OBS collection JSON.
    InvalidJson(String),
    /// The file parses but contains no scene and no group.
    NoScenes,
}

impl std::fmt::Display for ObsImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "could not read the OBS collection: {error}"),
            Self::InvalidJson(error) => {
                write!(f, "not a valid OBS scene collection: {error}")
            }
            Self::NoScenes => write!(
                f,
                "the OBS collection contains no scenes or groups (nothing to import)"
            ),
        }
    }
}

impl std::error::Error for ObsImportError {}

/// A successful import: the collection's two managers plus the report.
#[derive(Debug, Clone)]
pub struct ObsImport {
    /// The imported collection name (also set on [`Self::scenes`]).
    pub collection: String,
    /// Scenes and folders, active scene included.
    pub scenes: SceneManager,
    /// Sources and their scene bindings.
    pub sources: SourceManager,
    /// Counts and every difference the import had to make.
    pub report: ObsImportReport,
}

/// Read and map an OBS collection file.
pub fn import_file(path: &Path) -> Result<ObsImport, ObsImportError> {
    let raw = std::fs::read_to_string(path)
        .map_err(|error| ObsImportError::Io(format!("{}: {error}", path.display())))?;
    import_collection(&raw)
}

/// The folders OBS writes scene collections to, in search order.
///
/// OBS uses `%APPDATA%\obs-studio\basic\scenes` on Windows,
/// `$XDG_CONFIG_HOME/obs-studio/basic/scenes` (usually `~/.config/...`) and
/// `~/Library/Application Support/obs-studio/basic/scenes` on macOS. A portable
/// install keeps its collection next to the OBS binary, which only the user
/// knows; the welcome step lists what these standard folders hold.
pub fn default_collection_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(
            PathBuf::from(appdata)
                .join("obs-studio")
                .join("basic")
                .join("scenes"),
        );
    }
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME") {
        roots.push(
            PathBuf::from(config)
                .join("obs-studio")
                .join("basic")
                .join("scenes"),
        );
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        roots.push(
            home.join(".config")
                .join("obs-studio")
                .join("basic")
                .join("scenes"),
        );
        roots.push(
            home.join("Library")
                .join("Application Support")
                .join("obs-studio")
                .join("basic")
                .join("scenes"),
        );
    }
    roots
}

/// The scene collections (`.json` files) in one OBS scenes folder, by name.
///
/// A missing folder is not an error: a computer without OBS simply has none.
pub fn find_collections(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        })
        .collect();
    found.sort();
    found
}

/// Every collection in the standard OBS folders, most recently written first,
/// so the collection the user last worked on is the one the welcome step
/// preselects. Copies in two roots are reported once.
pub fn find_default_collections() -> Vec<PathBuf> {
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for root in default_collection_roots() {
        for path in find_collections(&root) {
            if found.iter().any(|(_, seen)| *seen == path) {
                continue;
            }
            let modified = std::fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            found.push((modified, path));
        }
    }
    found.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    found.into_iter().map(|(_, path)| path).collect()
}

/// Map an OBS collection document.
///
/// The document is the JSON OBS writes to
/// `basic/scenes/<collection>.json`. Unknown top-level keys are ignored on
/// purpose: OBS adds fields between releases and a newer collection must stay
/// importable. Only the shapes this mapper reads are deserialized.
pub fn import_collection(json: &str) -> Result<ObsImport, ObsImportError> {
    let raw: RawCollection = serde_json::from_str(json)
        .map_err(|error| ObsImportError::InvalidJson(error.to_string()))?;
    let has_container = raw
        .sources
        .iter()
        .any(|source| source.id == OBS_SCENE || source.id == OBS_GROUP);
    if !has_container {
        return Err(ObsImportError::NoScenes);
    }
    Ok(build(raw))
}

// ---------------------------------------------------------------------------
// OBS document shape (only the fields this mapper reads)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct RawCollection {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    current_scene: Option<String>,
    #[serde(default)]
    scene_order: Vec<RawName>,
    #[serde(default)]
    sources: Vec<RawSource>,
    #[serde(default)]
    groups: Vec<RawGroup>,
    /// Base canvas the collection was authored on. OBS 31+ writes it with the
    /// collection so relative coordinates stay interpretable after a canvas
    /// change; older collections omit it.
    #[serde(default)]
    resolution: Option<RawResolution>,
    /// Canvas a version-2 collection was migrated from when it switched to
    /// relative coordinates. The fallback for a file the frontend saved without
    /// `resolution`.
    #[serde(default)]
    migration_resolution: Option<RawResolution>,
    #[serde(default)]
    transition: Option<String>,
    #[serde(default)]
    transition_duration: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct RawName {
    name: String,
}

#[derive(Debug, Deserialize)]
struct RawSource {
    name: String,
    /// OBS source type (`scene`, `group`, `monitor_capture`, ...).
    #[serde(default)]
    id: String,
    #[serde(default)]
    settings: RawSettings,
    /// Per-source video/audio filters, in OBS order.
    #[serde(default)]
    filters: Vec<RawFilter>,
    /// OBS keeps the linear source volume next to `settings`, not inside it.
    #[serde(default)]
    volume: Option<f32>,
    /// OBS source mute flag, next to `settings`.
    #[serde(default)]
    muted: Option<bool>,
}

/// One entry of an OBS source's `filters` array.
#[derive(Debug, Default, Deserialize)]
struct RawFilter {
    /// Display name shown in OBS.
    #[serde(default)]
    name: String,
    /// OBS filter type id (`chroma_key_filter_v2`, `color_filter_v2`, ...).
    #[serde(default)]
    id: String,
    /// Whether OBS applies the filter.
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    settings: RawFilterSettings,
}

/// Filter settings this mapper reads (chroma key only).
#[derive(Debug, Default, Deserialize)]
struct RawFilterSettings {
    /// `green`, `blue`, `magenta` or `custom`; OBS defaults to `green`.
    #[serde(default)]
    key_color_type: Option<String>,
    /// Packed OBS colour (`0xAABBGGRR`), used for `custom`.
    #[serde(default)]
    key_color: Option<i64>,
    /// OBS similarity slider, 1..=1000.
    #[serde(default)]
    similarity: Option<f32>,
    /// OBS smoothness slider, 1..=1000.
    #[serde(default)]
    smoothness: Option<f32>,
    /// OBS spill-reduction slider, 1..=1000.
    #[serde(default)]
    spill: Option<f32>,
}

#[derive(Debug, Default, Deserialize)]
struct RawSettings {
    #[serde(default)]
    items: Vec<RawItem>,
    #[serde(default)]
    device_id: Option<String>,
    #[serde(default)]
    video_device_id: Option<String>,
    #[serde(default)]
    device: Option<String>,
    #[serde(default)]
    window: Option<String>,
    /// OBS writes a monitor index in older collections and a device path in
    /// newer ones, so both shapes are accepted.
    #[serde(default)]
    monitor: Option<RawMonitor>,
    // Payload keys that have no counterpart in `Source`; only their presence
    // is reported.
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    local_file: Option<String>,
    #[serde(default)]
    input_file: Option<String>,
    #[serde(default)]
    text: Option<String>,
    /// OBS per-source audio properties (issue #486); reported as not carried.
    #[serde(default)]
    sync: Option<f32>,
    #[serde(default)]
    monitoring_type: Option<i64>,
    #[serde(default)]
    balance: Option<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawMonitor {
    Index(i64),
    Id(String),
}

#[derive(Debug, Deserialize)]
struct RawGroup {
    name: String,
    #[serde(default)]
    items: Vec<RawName>,
}

#[derive(Debug, Default, Deserialize)]
struct RawItem {
    #[serde(default)]
    name: String,
    #[serde(default = "default_true")]
    visible: bool,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    rot: f32,
    #[serde(default)]
    pos: RawPos,
    #[serde(default)]
    bounds_type: u32,
    #[serde(default)]
    bounds: RawPos,
    #[serde(default)]
    crop_left: i64,
    #[serde(default)]
    crop_top: i64,
    #[serde(default)]
    crop_right: i64,
    #[serde(default)]
    crop_bottom: i64,
}

#[derive(Debug, Default, Deserialize)]
struct RawPos {
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
    /// OBS alignment: row-major from 0 (top-left) to 8 (bottom-right), 4 is
    /// the centre.
    #[serde(default)]
    alignment: u32,
}

/// The collection's base canvas, as OBS writes it (`"resolution": {"x": .., "y": ..}`).
#[derive(Debug, Default, Deserialize)]
struct RawResolution {
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
}

impl RawCollection {
    /// The canvas the collection's absolute `pos` and `bounds` are in.
    ///
    /// `resolution` is what OBS writes on every save; `migration_resolution`
    /// is the second canvas a version-2 file names, used when the frontend had
    /// no last-used resolution to store. A zero or negative edge is not a
    /// canvas, so it is skipped instead of dividing by zero.
    fn base_resolution(&self) -> Option<&RawResolution> {
        [self.resolution.as_ref(), self.migration_resolution.as_ref()]
            .into_iter()
            .flatten()
            .find(|resolution| resolution.x > 0.0 && resolution.y > 0.0)
    }
}

/// How a collection's canvas pixels map onto Rivulet's program canvas.
///
/// Each axis scales on its own, the way OBS rescales a collection when its
/// canvas changes: a layer keeps its relative place and size. A collection with
/// a different aspect ratio is therefore stretched onto the 16:9 program canvas
/// instead of leaving part of it unused, which is what the report's note says.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CanvasScale {
    x: f32,
    y: f32,
}

impl CanvasScale {
    /// No scaling: the collection already is on the program canvas.
    const IDENTITY: Self = Self { x: 1.0, y: 1.0 };

    /// Scale from a collection authored on `width` x `height` pixels.
    fn new(width: f32, height: f32) -> Self {
        Self {
            x: crate::live_compositor::LIVE_CANVAS_WIDTH as f32 / width,
            y: crate::live_compositor::LIVE_CANVAS_HEIGHT as f32 / height,
        }
    }

    fn is_identity(self) -> bool {
        (self.x - 1.0).abs() < f32::EPSILON && (self.y - 1.0).abs() < f32::EPSILON
    }

    /// Scale a position or offset.
    fn point(self, x: f32, y: f32) -> (f32, f32) {
        (x * self.x, y * self.y)
    }

    /// Scale a size.
    fn size(self, width: f32, height: f32) -> (f32, f32) {
        (width * self.x, height * self.y)
    }
}

fn default_true() -> bool {
    true
}

// ---------------------------------------------------------------------------
// Mapping
// ---------------------------------------------------------------------------

/// The Rivulet kind a known OBS source type maps to, or `None` when there is
/// no typed counterpart.
///
/// The ids are the ones OBS writes into `sources[].id`; a type is listed only
/// when the Rivulet renderer can draw it. An unknown OBS plugin type returns
/// `None`; the importer then creates a [`SourceKind::Placeholder`] that keeps
/// the original OBS type instead of importing it as the wrong typed kind.
pub fn source_kind(obs_id: &str) -> Option<SourceKind> {
    match obs_id {
        // Compositor capture: monitors, windows and desktop streams.
        "monitor_capture"
        | "display_capture"
        | "screen_capture"
        | "xshm_input"
        | "window_capture"
        | "window_capture_v2"
        | "pipewire_desktop_capture"
        | "pipewire_window_capture" => Some(SourceKind::ScreenCapture),
        "game_capture" | "game_capture_v2" => Some(SourceKind::GameCapture),
        // Cameras and capture devices.
        "v4l2_input" | "av_capture_input" | "dshow_input" | "decklink_input" => {
            Some(SourceKind::Webcam)
        }
        // Audio devices, application audio and outputs.
        "audio_input_capture"
        | "wasapi_input_capture"
        | "wasapi_process_output_capture"
        | "pulse_input_capture"
        | "coreaudio_input_capture"
        | "alsa_input_capture"
        | "jack_input_capture"
        | "sndio_input_capture"
        | "pipewire_input_capture"
        | "audio_output_capture"
        | "wasapi_output_capture"
        | "pulse_output_capture"
        | "coreaudio_output_capture"
        | "alsa_output_capture"
        | "jack_output_capture"
        | "sndio_output_capture"
        | "pipewire_output_capture" => Some(SourceKind::Audio),
        // File-backed media.
        "ffmpeg_source" | "vlc_source" | "slideshow" => Some(SourceKind::Media),
        "image_source" => Some(SourceKind::Image),
        "browser_source" | "browser_source_v2" => Some(SourceKind::Browser),
        // Text overlays (Windows GDI+, FreeType on Linux/macOS).
        "text_gdiplus" | "text_gdiplus_v2" | "text_gdiplus_v3" | "text_ft2_source"
        | "text_ft2_source_v2" | "text-freetype2" => Some(SourceKind::Text),
        // Solid colours.
        "color_source" | "color_source_v2" | "color_source_v3" => Some(SourceKind::Color),
        _ => None,
    }
}

/// Everything the mapper needs while it walks the collection.
struct Mapper<'a> {
    scene_names: &'a [String],
    folder_names: &'a [String],
    members: &'a HashMap<String, Vec<String>>,
    ids: HashMap<String, Uuid>,
    created: HashSet<String>,
    report: &'a mut ObsImportReport,
}

impl Mapper<'_> {
    fn is_container(&self, name: &str) -> bool {
        self.scene_names.iter().any(|scene| scene == name)
            || self.folder_names.iter().any(|folder| folder == name)
    }

    /// Create `name` and, depth-first, its nested containers.
    ///
    /// A folder is created before its members, so every `parent` is a real id
    /// and the collection's own order reads like the dock's tree. A group that
    /// appears inside itself is cut off and reported instead of recursing.
    fn create_subtree(&mut self, name: &str, parent: Option<Uuid>, scenes: &mut SceneManager) {
        if !self.created.insert(name.to_string()) {
            self.report.notes.push(ObsImportNote::GroupCycle {
                name: name.to_string(),
            });
            return;
        }
        let scene = match parent {
            Some(parent) => Scene::with_parent(name.to_string(), parent),
            None => Scene::new(name.to_string()),
        };
        let id = scenes.add(scene);
        self.ids.insert(name.to_string(), id);
        if self.folder_names.iter().any(|folder| folder == name) {
            self.report.folders += 1;
        } else {
            self.report.scenes += 1;
        }
        let children = self.members.get(name).cloned().unwrap_or_default();
        for child in children {
            if self.is_container(&child) {
                self.create_subtree(&child, Some(id), scenes);
            }
        }
    }
}

fn build(raw: RawCollection) -> ObsImport {
    let collection = raw
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Default".to_string());
    let mut report = ObsImportReport {
        collection: collection.clone(),
        scenes: 0,
        folders: 0,
        sources: 0,
        bindings: 0,
        placeholders: 0,
        skipped: 0,
        notes: Vec::new(),
    };

    // The canvas the collection was authored on. A different base means every
    // `pos`/`bounds` in the file refers to that canvas, not to Rivulet's
    // 1920x1080 program canvas.
    let base_canvas = raw.base_resolution();
    let scale = base_canvas
        .map(|base| CanvasScale::new(base.x, base.y))
        .unwrap_or(CanvasScale::IDENTITY);
    if let Some(base) = base_canvas.filter(|_| !scale.is_identity()) {
        report.notes.push(ObsImportNote::CanvasRescaled {
            from_width: base.x.round() as u32,
            from_height: base.y.round() as u32,
        });
    }

    // Containers (scenes + groups) and their membership, as OBS names them.
    let scene_names: Vec<String> = raw
        .sources
        .iter()
        .filter(|source| source.id == OBS_SCENE)
        .map(|source| source.name.clone())
        .collect();
    let folder_names: Vec<String> = raw
        .sources
        .iter()
        .filter(|source| source.id == OBS_GROUP)
        .map(|source| source.name.clone())
        .collect();

    let mut members: HashMap<String, Vec<String>> = HashMap::new();
    for group in &raw.groups {
        if !folder_names.iter().any(|folder| folder == &group.name) {
            // A `groups` entry without a group source cannot become a folder.
            // Its members must not vanish, so they fall back to the top level
            // and the report says why.
            report.notes.push(ObsImportNote::DanglingGroup {
                name: group.name.clone(),
            });
        }
        members.insert(
            group.name.clone(),
            group.items.iter().map(|item| item.name.clone()).collect(),
        );
    }

    let is_container = |name: &str| {
        scene_names.iter().any(|scene| scene == name)
            || folder_names.iter().any(|folder| folder == name)
    };

    // Display order: `scene_order` is what the Scene list shows, groups
    // included. Without it OBS's source list order (creation order) is all we
    // have, and the report says so.
    let mut top_level: Vec<String> = raw
        .scene_order
        .iter()
        .map(|entry| entry.name.clone())
        .filter(|name| is_container(name))
        .collect();
    if top_level.is_empty() {
        top_level.extend(scene_names.iter().cloned());
        top_level.extend(folder_names.iter().cloned());
        report.notes.push(ObsImportNote::SceneOrderDerived);
    }
    // A container that is a member of a group is not top level, even when the
    // order list also mentions it (nested scenes in newer OBS releases).
    let nested: HashSet<&String> = members
        .values()
        .flatten()
        .filter(|name| is_container(name))
        .collect();
    top_level.retain(|name| !nested.contains(name));

    let mut scenes = SceneManager::new();
    scenes.set_collection(collection.clone());
    let mut mapper = Mapper {
        scene_names: &scene_names,
        folder_names: &folder_names,
        members: &members,
        ids: HashMap::new(),
        created: HashSet::new(),
        report: &mut report,
    };
    for name in &top_level {
        mapper.create_subtree(name, None, &mut scenes);
    }
    // Containers the order did not mention (or that were cut off by the cycle
    // guard) still get a home rather than vanishing.
    for name in scene_names.iter().chain(folder_names.iter()) {
        if !mapper.created.contains(name) {
            mapper.create_subtree(name, None, &mut scenes);
        }
    }
    let ids = mapper.ids;

    // Sources: everything that is not a container.
    let mut sources = SourceManager::new();
    let mut source_ids: HashMap<String, Vec<Uuid>> = HashMap::new();
    let mut skipped: HashSet<String> = HashSet::new();
    for raw_source in raw
        .sources
        .iter()
        .filter(|source| source.id != OBS_SCENE && source.id != OBS_GROUP)
    {
        if raw_source.id.trim().is_empty() {
            // Without an OBS type there is nothing a placeholder could retain.
            report.skipped += 1;
            skipped.insert(raw_source.name.clone());
            report.notes.push(ObsImportNote::UnsupportedSource {
                name: raw_source.name.clone(),
                obs_id: raw_source.id.clone(),
            });
            continue;
        }
        let kind = match source_kind(&raw_source.id) {
            Some(kind) => kind,
            None => {
                report.placeholders += 1;
                report.notes.push(ObsImportNote::PlaceholderSource {
                    name: raw_source.name.clone(),
                    obs_id: raw_source.id.clone(),
                });
                SourceKind::placeholder(raw_source.id.clone())
            }
        };
        if let Some(field) = payload_field(&raw_source.settings) {
            // A media source's file path lands in its `MediaSource` payload.
            let media_path_carried = kind == SourceKind::Media
                && matches!(field, "file" | "local_file" | "input_file")
                && media_path(&raw_source.settings).is_some();
            if !media_path_carried {
                report.notes.push(ObsImportNote::PayloadNotCarried {
                    source: raw_source.name.clone(),
                    field: field.to_string(),
                });
            }
        }
        let audio_fields = audio_property_fields(&raw_source.settings);
        if !audio_fields.is_empty() {
            report.notes.push(ObsImportNote::AudioPropertiesNotCarried {
                source: raw_source.name.clone(),
                fields: audio_fields,
            });
        }
        let mut source = Source::new(raw_source.name.clone(), kind);
        if let Some(device) = device_id(&raw_source.settings) {
            source.device_id = device;
        }
        let mut chroma_mapped = false;
        for filter in &raw_source.filters {
            if is_chroma_key_filter(&filter.id) && !chroma_mapped {
                source.chroma_key = chroma_key_from_filter(filter);
                chroma_mapped = true;
            } else {
                let filter_name = if filter.name.trim().is_empty() {
                    filter.id.clone()
                } else {
                    filter.name.clone()
                };
                report.notes.push(ObsImportNote::FilterNotCarried {
                    source: raw_source.name.clone(),
                    filter: filter_name,
                    obs_id: filter.id.clone(),
                });
            }
        }
        match &source.kind {
            SourceKind::Audio => {
                source.audio = Some(audio_payload(raw_source, source.id, &source.device_id));
            }
            SourceKind::Media => {
                source.media = Some(media_payload(raw_source));
            }
            _ => {
                if raw_source
                    .volume
                    .is_some_and(|volume| (volume - 1.0).abs() > 0.001)
                {
                    report.notes.push(ObsImportNote::PayloadNotCarried {
                        source: raw_source.name.clone(),
                        field: "volume".to_string(),
                    });
                }
                if raw_source.muted.unwrap_or(false) {
                    report.notes.push(ObsImportNote::PayloadNotCarried {
                        source: raw_source.name.clone(),
                        field: "muted".to_string(),
                    });
                }
            }
        }
        let id = sources.add_source(source);
        source_ids
            .entry(raw_source.name.clone())
            .or_default()
            .push(id);
        report.sources += 1;
    }

    // Bindings: a scene's `settings.items`, plus a group's members (which OBS
    // stores in the collection's `groups` list, without per-item transforms).
    for raw_source in raw
        .sources
        .iter()
        .filter(|source| source.id == OBS_SCENE || source.id == OBS_GROUP)
    {
        let Some(&scene_id) = ids.get(&raw_source.name) else {
            continue;
        };
        // OBS lists items top-of-the-list first and the top of the list is
        // drawn last; Rivulet's z-order runs the other way, so the reversed
        // iteration makes the first JSON item the front-most one.
        for item in raw_source.settings.items.iter().rev() {
            let Some(matching) = source_ids.get(&item.name) else {
                if ids.contains_key(&item.name) {
                    // A nested scene/group is expressed through `parent`, not
                    // as a binding.
                    continue;
                }
                if skipped.contains(&item.name) {
                    // Already reported as unsupported; a second note would
                    // suggest the collection were broken rather than unsupported.
                    continue;
                }
                report.notes.push(ObsImportNote::DanglingItem {
                    scene: raw_source.name.clone(),
                    source: item.name.clone(),
                });
                continue;
            };
            let (transform, scale_known) = transform_for(item, scale);
            if !scale_known {
                report.notes.push(ObsImportNote::ScaleNotConverted {
                    scene: raw_source.name.clone(),
                    source: item.name.clone(),
                });
            }
            // OBS names sources uniquely in normal files; when a broken file
            // repeats a name, every source with that name keeps a binding.
            for &source_id in matching {
                sources.bind_source(source_id, scene_id, Some(transform.clone()));
                sources.set_crop(source_id, scene_id, crop_for(item));
                sources.set_visibility(source_id, scene_id, item.visible);
                sources.set_locked(source_id, scene_id, item.locked);
                report.bindings += 1;
            }
        }
        if raw_source.id == OBS_GROUP {
            if let Some(children) = members.get(&raw_source.name) {
                for child in children.iter().rev() {
                    let Some(matching) = source_ids.get(child) else {
                        continue;
                    };
                    for &source_id in matching {
                        sources.bind_source(source_id, scene_id, None);
                        report.bindings += 1;
                    }
                }
            }
        }
    }

    // Active scene. `add` already activated the first scene; an unknown name
    // is reported rather than silently ignored.
    if let Some(name) = raw.current_scene.as_deref() {
        match ids.get(name) {
            Some(&id) => {
                scenes.switch_to(id);
            }
            None => report.notes.push(ObsImportNote::ActiveSceneUnknown {
                name: name.to_string(),
            }),
        }
    }

    if let Some(name) = raw.transition.clone() {
        report.notes.push(ObsImportNote::TransitionNotCarried {
            name,
            duration_ms: raw.transition_duration,
        });
    }

    ObsImport {
        collection,
        scenes,
        sources,
        report,
    }
}

/// Whether an OBS filter id is the chroma key filter (v1 or v2).
fn is_chroma_key_filter(obs_id: &str) -> bool {
    matches!(obs_id, "chroma_key_filter" | "chroma_key_filter_v2")
}

/// Map an OBS chroma-key filter onto [`ChromaKey`].
///
/// OBS stores similarity, smoothness and spill as sliders from 1 to 1000 and
/// writes the key colour as a preset (`key_color_type`) or a packed
/// `0xAABBGGRR` integer (`key_color`). The enabled flag is carried as-is, so a
/// disabled OBS filter still lands with its configured values.
fn chroma_key_from_filter(filter: &RawFilter) -> ChromaKey {
    let settings = &filter.settings;
    ChromaKey {
        enabled: filter.enabled,
        color: obs_key_color(settings),
        similarity: obs_fraction(settings.similarity, 0.4),
        smoothness: obs_fraction(settings.smoothness, 0.08),
        spill_reduction: obs_fraction(settings.spill, 0.1),
    }
}

/// The RGB key colour an OBS chroma-key filter targets.
///
/// The preset colours are the ones OBS substitutes in its filter update: green
/// `[0, 255, 0]`, blue `[0, 153, 255]` (packed `0x0099FF`) and magenta
/// `[255, 0, 255]`. Custom keys unpack `0xAABBGGRR`, red in the low byte.
fn obs_key_color(settings: &RawFilterSettings) -> [u8; 3] {
    match settings.key_color_type.as_deref().unwrap_or("green") {
        "green" => [0, 255, 0],
        "blue" => [0, 153, 255],
        "magenta" => [255, 0, 255],
        _ => {
            let packed = settings.key_color.unwrap_or(0x00FF00) as u32;
            [
                (packed & 0xFF) as u8,
                ((packed >> 8) & 0xFF) as u8,
                ((packed >> 16) & 0xFF) as u8,
            ]
        }
    }
}

/// Convert an OBS 1..=1000 slider value into Rivulet's `0.0..=1.0` range.
fn obs_fraction(value: Option<f32>, default: f32) -> f32 {
    match value {
        Some(value) if value.is_finite() => (value / 1000.0).clamp(0.0, 1.0),
        _ => default,
    }
}

/// The file path of an OBS media source, if it names one.
fn media_path(settings: &RawSettings) -> Option<&str> {
    [
        settings.local_file.as_deref(),
        settings.file.as_deref(),
        settings.input_file.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|value| !value.is_empty())
}

/// The Rivulet audio-source kind for an OBS audio capture type.
fn audio_source_kind(obs_id: &str) -> AudioSourceKind {
    if obs_id == "wasapi_process_output_capture" {
        AudioSourceKind::Application
    } else if obs_id.contains("output_capture") {
        AudioSourceKind::OutputDevice
    } else {
        AudioSourceKind::InputDevice
    }
}

/// The linear OBS source volume, sanitized. OBS omits it when audio is off.
fn source_volume(raw_source: &RawSource) -> f32 {
    raw_source
        .volume
        .filter(|volume| volume.is_finite())
        .unwrap_or(1.0)
        .max(0.0)
}

/// Build the [`AudioSource`] payload for an OBS audio source.
fn audio_payload(raw_source: &RawSource, source_id: Uuid, device_id: &str) -> AudioSource {
    let mut audio = AudioSource::new(
        raw_source.name.clone(),
        device_id.to_string(),
        audio_source_kind(&raw_source.id),
    );
    audio.id = source_id;
    audio.volume = source_volume(raw_source).clamp(0.0, 2.0);
    audio.muted = raw_source.muted.unwrap_or(false);
    audio
}

/// Build the [`MediaSource`] payload for an OBS media source.
///
/// OBS stores volume on the source record, not inside the media settings; the
/// file path is carried when the collection names one, and the payload still
/// exists without a path so volume and mute are never lost.
fn media_payload(raw_source: &RawSource) -> MediaSource {
    let path = media_path(&raw_source.settings);
    let mut media = path.and_then(MediaSource::new).unwrap_or_default();
    if let Some(path) = path {
        if media.path.as_os_str().is_empty() {
            media.path = PathBuf::from(path);
        }
    }
    media.volume = source_volume(raw_source).clamp(0.0, 1.0);
    media.muted = raw_source.muted.unwrap_or(false);
    media
}

/// OBS audio properties present on a source's settings, in stable order.
fn audio_property_fields(settings: &RawSettings) -> Vec<String> {
    let mut fields = Vec::new();
    if settings.sync.is_some() {
        fields.push("sync".to_string());
    }
    if settings.monitoring_type.is_some() {
        fields.push("monitoring_type".to_string());
    }
    if settings.balance.is_some() {
        fields.push("balance".to_string());
    }
    fields
}

/// The first payload setting a mapped source carries, if any.
fn payload_field(settings: &RawSettings) -> Option<&'static str> {
    if settings
        .url
        .as_deref()
        .is_some_and(|value| !value.is_empty())
    {
        return Some("url");
    }
    for (field, value) in [
        ("file", &settings.file),
        ("local_file", &settings.local_file),
        ("input_file", &settings.input_file),
        ("text", &settings.text),
    ] {
        if value.as_deref().is_some_and(|value| !value.is_empty()) {
            return Some(field);
        }
    }
    None
}

/// The capture device an OBS source names, in OBS's own vocabulary.
///
/// `monitor` is a monitor index; `window` is a window handle on Windows; the
/// rest are device ids. Empty means "let the user pick later", which is what
/// [`crate::Source::device_id`] documents.
fn device_id(settings: &RawSettings) -> Option<String> {
    for candidate in [
        &settings.device_id,
        &settings.video_device_id,
        &settings.device,
        &settings.window,
    ] {
        if let Some(value) = candidate.as_deref() {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    settings.monitor.as_ref().map(|monitor| match monitor {
        RawMonitor::Index(index) => index.to_string(),
        RawMonitor::Id(id) => id.clone(),
    })
}

/// The per-item transform, and whether its size is known rather than assumed.
///
/// OBS stores `scale` relative to the source's native size, which the
/// collection does not contain. `bounds` (when `bounds_type` is set) is absolute
/// pixels, so it is the one size we can carry; otherwise the item keeps
/// Rivulet's default frame size and `false` tells the caller to report it.
///
/// Position and size are converted through `scale` into program-canvas pixels;
/// the rotation angle and the crop (source pixels) are canvas-independent and
/// stay as they are.
fn transform_for(item: &RawItem, scale: CanvasScale) -> (Transform, bool) {
    let mut transform = Transform::default();
    let bounds_usable = item.bounds_type != 0 && item.bounds.x > 0.0 && item.bounds.y > 0.0;
    if bounds_usable {
        let (width, height) = scale.size(item.bounds.x, item.bounds.y);
        transform.width = width;
        transform.height = height;
    }
    transform.rotation = item.rot;
    // OBS positions an item by its alignment anchor; Rivulet's transform is
    // the top-left corner, so the anchor offset is subtracted. An anchor of 0
    // (top-left) leaves the position untouched.
    let (fx, fy) = alignment_factors(item.pos.alignment);
    let (x, y) = scale.point(item.pos.x, item.pos.y);
    transform.x = x - fx * transform.width;
    transform.y = y - fy * transform.height;
    (transform, bounds_usable)
}

/// Fraction of an item's width/height to subtract for an OBS alignment value.
///
/// OBS alignments run row-major from 0 (top-left) to 8 (bottom-right), so the
/// column is `alignment % 3` and the row `alignment / 3`, each worth half the
/// item's size. Values above 8 are treated as top-left, which is also what a
/// missing `alignment` means.
fn alignment_factors(alignment: u32) -> (f32, f32) {
    let alignment = alignment.min(8);
    let column = (alignment % 3) as f32 * 0.5;
    let row = (alignment / 3) as f32 * 0.5;
    (column, row)
}

fn crop_for(item: &RawItem) -> Crop {
    Crop::new(
        item.crop_left.max(0) as u32,
        item.crop_top.max(0) as u32,
        item.crop_right.max(0) as u32,
        item.crop_bottom.max(0) as u32,
    )
}

#[cfg(test)]
mod welcome_tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rivulet-obs-welcome-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    #[test]
    fn find_collections_lists_json_files_by_name_only() {
        let dir = scratch("find");
        std::fs::write(dir.join("b.json"), "{}").expect("b");
        std::fs::write(dir.join("a.JSON"), "{}").expect("a");
        std::fs::write(dir.join("notes.txt"), "x").expect("txt");
        std::fs::create_dir_all(dir.join("folder.json")).expect("dir");
        let found = find_collections(&dir);
        let names: Vec<String> = found
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.JSON".to_string(), "b.json".to_string()]);
        assert!(find_collections(&dir.join("missing")).is_empty());
    }

    #[test]
    fn merge_collection_keeps_ids_and_skips_a_second_import() {
        let mut manager = SourceManager::new();
        let scene = Uuid::new_v4();
        let source = Source::new("Facecam".to_string(), SourceKind::Webcam);
        let source_id = source.id;
        let binding = crate::SceneSource::new(source_id, scene);
        assert_eq!(
            manager.merge_collection(vec![source.clone()], vec![binding.clone()]),
            1
        );
        assert_eq!(manager.scene_sources(scene).len(), 1);
        assert_eq!(
            manager.get_source(source_id).map(|s| s.name.as_str()),
            Some("Facecam")
        );
        // The same collection again adds nothing, and the binding count says so.
        assert_eq!(manager.merge_collection(vec![source], vec![binding]), 0);
        assert_eq!(manager.scene_sources(scene).len(), 1);
    }
}

#[cfg(test)]
mod obs_checklist_tests {
    use super::*;

    fn every_note() -> Vec<ObsImportNote> {
        vec![
            ObsImportNote::PlaceholderSource {
                name: "Denoise".to_string(),
                obs_id: "obs_nvidia_denoiser".to_string(),
            },
            ObsImportNote::UnsupportedSource {
                name: "Mystery".to_string(),
                obs_id: String::new(),
            },
            ObsImportNote::PayloadNotCarried {
                source: "Overlay".to_string(),
                field: "url".to_string(),
            },
            ObsImportNote::FilterNotCarried {
                source: "Cam".to_string(),
                filter: "Colour".to_string(),
                obs_id: "color_filter_v2".to_string(),
            },
            ObsImportNote::AudioPropertiesNotCarried {
                source: "Mic".to_string(),
                fields: vec![
                    "sync".to_string(),
                    "monitoring_type".to_string(),
                    "balance".to_string(),
                ],
            },
            ObsImportNote::CanvasRescaled {
                from_width: 2560,
                from_height: 1440,
            },
            ObsImportNote::ScaleNotConverted {
                scene: "Game".to_string(),
                source: "Facecam".to_string(),
            },
            ObsImportNote::SceneOrderDerived,
            ObsImportNote::ActiveSceneUnknown {
                name: "Intro".to_string(),
            },
            ObsImportNote::DanglingItem {
                scene: "Game".to_string(),
                source: "Gone".to_string(),
            },
            ObsImportNote::DanglingGroup {
                name: "Overlays".to_string(),
            },
            ObsImportNote::GroupCycle {
                name: "Nested".to_string(),
            },
            ObsImportNote::TransitionNotCarried {
                name: "Stinger".to_string(),
                duration_ms: Some(500),
            },
        ]
    }

    #[test]
    fn every_note_names_a_fix_that_exists_in_both_languages() {
        for note in every_note() {
            let key = note.checklist_hint();
            assert!(key.starts_with("obs_check_hint_"), "{key}");
            let english = crate::Locale::En.tr(key);
            let german = crate::Locale::De.tr(key);
            assert_ne!(english, key, "{key} needs an English hint");
            assert_ne!(german, key, "{key} needs a German hint");
            assert_ne!(english, german, "{key} must be translated, not copied");
        }
    }

    #[test]
    fn the_checklist_keeps_report_order_and_pairs_each_note_with_its_hint() {
        let report = ObsImportReport {
            collection: "Legacy".to_string(),
            scenes: 1,
            folders: 0,
            sources: 1,
            bindings: 1,
            placeholders: 0,
            skipped: 1,
            notes: every_note(),
        };
        let rows = report.checklist();
        assert_eq!(rows.len(), report.notes.len());
        for (index, note) in report.notes.iter().enumerate() {
            assert_eq!(rows[index].0, note.checklist_hint());
            assert_eq!(rows[index].1, note.describe());
        }
    }

    #[test]
    fn obs_audio_properties_are_reported_as_not_carried() {
        let json = r#"{
            "name": "Audio",
            "scene_order": [{"name": "Scene"}],
            "sources": [
                {"id": "scene", "name": "Scene", "settings": {"items": [{"name": "Mic"}, {"name": "Game"}]}},
                {
                    "id": "wasapi_input_capture",
                    "name": "Mic",
                    "settings": {"device_id": "default", "sync": -0.05, "monitoring_type": 1, "balance": 0.25}
                },
                {"id": "wasapi_process_output_capture", "name": "Game", "settings": {"device_id": "pid:42"}}
            ]
        }"#;
        let import = import_collection(json).expect("collection imports");
        let audio_notes: Vec<&ObsImportNote> = import
            .report
            .notes
            .iter()
            .filter(|note| matches!(note, ObsImportNote::AudioPropertiesNotCarried { .. }))
            .collect();
        assert_eq!(
            audio_notes.len(),
            1,
            "only the source carrying audio fields"
        );
        match audio_notes[0] {
            ObsImportNote::AudioPropertiesNotCarried { source, fields } => {
                assert_eq!(source, "Mic");
                assert_eq!(fields, &["sync", "monitoring_type", "balance"]);
            }
            other => panic!("unexpected note: {other:?}"),
        }
        assert!(audio_notes[0]
            .describe()
            .contains("sync, monitoring_type, balance"));
        assert_eq!(
            audio_notes[0].checklist_hint(),
            "obs_check_hint_check_audio"
        );
    }

    #[test]
    fn a_clean_import_has_an_empty_checklist() {
        let report = ObsImportReport {
            collection: "Legacy".to_string(),
            scenes: 1,
            folders: 0,
            sources: 1,
            bindings: 1,
            placeholders: 0,
            skipped: 0,
            notes: Vec::new(),
        };
        assert!(report.checklist().is_empty());
    }
}

#[cfg(test)]
mod obs_merge_tests {
    use super::*;

    /// One scene and one group, each holding the same image: enough to exercise
    /// names, ids and bindings without depending on the full mapping. The group
    /// lists the member twice (`groups[].items` and its own item list), the way
    /// some OBS files do, so the merge has to bind it once.
    const MERGE_COLLECTION: &str = r#"{
        "name": "OBS",
        "current_scene": "Game",
        "scene_order": [{"name": "Game"}, {"name": "Overlays"}],
        "groups": [{"name": "Overlays", "items": [{"name": "Logo"}]}],
        "sources": [
            {"id": "scene", "name": "Game", "settings": {"items": [{"name": "Logo"}]}},
            {"id": "group", "name": "Overlays", "settings": {"items": [{"name": "Logo"}]}},
            {"id": "image_source", "name": "Logo", "settings": {"file": "logo.png"}}
        ]
    }"#;

    fn imported() -> ObsImport {
        import_collection(MERGE_COLLECTION).expect("the fixture imports")
    }

    fn names(scenes: &SceneManager) -> Vec<&str> {
        scenes
            .scenes()
            .iter()
            .map(|scene| scene.name.as_str())
            .collect()
    }

    #[test]
    fn merging_into_an_empty_collection_adds_everything() {
        let import = imported();
        let mut scenes = SceneManager::new();
        let mut sources = SourceManager::new();

        let preview = import.merge_into(&mut scenes, &mut sources);

        assert_eq!(preview.scenes_added, import.scenes.scenes().len());
        assert_eq!(preview.scenes_added, 2, "the scene and the folder");
        assert_eq!(preview.sources_added, 1);
        assert_eq!(
            preview.bindings_added, 2,
            "the scene and the group each hold the image"
        );
        assert!(preview.renames.is_empty(), "nothing to rename yet");
        assert_eq!(scenes.scenes().len(), preview.scenes_added);
        assert_eq!(sources.sources().len(), preview.sources_added);
        assert_eq!(
            sources.current_collection().1.len(),
            preview.bindings_added,
            "every added binding lands in its own scene"
        );
        assert!(scenes.active().is_some(), "the first scene becomes active");
    }

    #[test]
    fn a_same_named_scene_gets_a_number_instead_of_duplicating() {
        let live = Scene::new("Game".to_string());
        let live_id = live.id;
        let mut scenes = SceneManager::new();
        scenes.add(live);
        let mut sources = SourceManager::new();
        let import = imported();

        let preview = import.merge_preview(&scenes, &sources);
        assert_eq!(
            preview.renames,
            vec![("Game".to_string(), "Game (2)".to_string())],
            "the preview names the rename before anything changes"
        );

        let done = import.merge_into(&mut scenes, &mut sources);

        assert_eq!(done, preview, "the merge applies exactly the plan");
        assert!(scenes.get(live_id).is_some(), "the live scene stays");
        assert_eq!(
            names(&scenes),
            vec!["Game", "Game (2)", "Overlays"],
            "order and names are deterministic"
        );
        let renamed = scenes
            .scenes()
            .iter()
            .find(|scene| scene.name == "Game (2)")
            .expect("the imported scene");
        assert_eq!(
            sources.source_count_in_scene(renamed.id),
            1,
            "the renamed scene keeps its own item"
        );
        assert_eq!(
            sources.source_count_in_scene(live_id),
            0,
            "the live scene does not gain the imported item"
        );
    }

    #[test]
    fn a_same_named_folder_gets_a_number_too() {
        let mut scenes = SceneManager::new();
        scenes.add(Scene::new("Overlays".to_string()));
        let mut sources = SourceManager::new();
        let import = imported();

        let preview = import.merge_into(&mut scenes, &mut sources);

        assert_eq!(
            preview.renames,
            vec![("Overlays".to_string(), "Overlays (2)".to_string())],
            "a folder name collision renames the incoming folder"
        );
        assert_eq!(names(&scenes), vec!["Overlays", "Game", "Overlays (2)"]);
        let folder = scenes
            .scenes()
            .iter()
            .find(|scene| scene.name == "Overlays (2)")
            .expect("the imported folder");
        assert_eq!(
            sources.source_count_in_scene(folder.id),
            1,
            "the renamed group keeps its own member"
        );
        assert!(
            folder.parent.is_none(),
            "the imported group is still a root of the merged tree"
        );
    }

    #[test]
    fn a_same_named_source_stays_a_separate_instance() {
        let mut scenes = SceneManager::new();
        let live_scene = scenes.add(Scene::new("Main".to_string()));
        let mut sources = SourceManager::new();
        let live_source = sources.add_source(Source::new("Logo".to_string(), SourceKind::Image));
        sources.bind_source(live_source, live_scene, None);
        let import = imported();

        let imported_source_id = import
            .sources
            .sources()
            .iter()
            .find(|source| source.name == "Logo")
            .map(|source| source.id)
            .expect("the imported Logo");
        let preview = import.merge_into(&mut scenes, &mut sources);

        assert!(
            preview.renames.is_empty(),
            "the live collection has a Main scene, so no imported name collides"
        );
        assert!(
            sources.get_source(live_source).is_some(),
            "the live source stays"
        );
        assert_ne!(imported_source_id, live_source, "no shared payload");
        assert!(
            sources.get_source(imported_source_id).is_some(),
            "the imported source joins as its own instance"
        );
        assert_eq!(
            sources
                .sources()
                .iter()
                .filter(|source| source.name == "Logo")
                .count(),
            2,
            "both Logos exist side by side"
        );
        assert_eq!(
            sources.source_count_in_scene(live_scene),
            1,
            "the live binding is untouched"
        );
    }

    #[test]
    fn a_merge_reports_only_what_it_adds() {
        let import = imported();
        let mut scenes = SceneManager::new();
        let mut sources = SourceManager::new();

        let preview = import.merge_preview(&scenes, &sources);
        assert_eq!(preview.bindings_added, 2);
        assert_eq!(preview.sources_added, 1);
        assert_eq!(preview.scenes_added, 2);

        import.merge_into(&mut scenes, &mut sources);
        let second = import.merge_preview(&scenes, &sources);
        assert_eq!(
            second.scenes_added, 2,
            "a second merge adds the scenes again, under numbered names"
        );
        assert_eq!(
            second.renames,
            vec![
                ("Game".to_string(), "Game (2)".to_string()),
                ("Overlays".to_string(), "Overlays (2)".to_string()),
            ]
        );
        assert_eq!(
            second.sources_added, 0,
            "the same staged import carries the same source ids, so the source is already there"
        );
    }
}

#[cfg(test)]
mod obs_recheck_tests {
    use super::*;

    /// The collection at import time: one scene, one group, one image.
    const IMPORTED: &str = r#"{
        "name": "OBS",
        "current_scene": "Game",
        "scene_order": [{"name": "Game"}, {"name": "Overlays"}],
        "groups": [{"name": "Overlays", "items": [{"name": "Logo"}]}],
        "sources": [
            {"id": "scene", "name": "Game", "settings": {"items": [{"name": "Logo"}]}},
            {"id": "group", "name": "Overlays", "settings": {"items": [{"name": "Logo"}]}},
            {"id": "image_source", "name": "Logo", "settings": {}}
        ]
    }"#;

    /// The same file after a session in OBS: renamed collection, a new scene,
    /// the image renamed, and a denoiser Rivulet cannot map.
    const LATER: &str = r#"{
        "name": "OBS main",
        "current_scene": "Game",
        "scene_order": [{"name": "Game"}, {"name": "Intro"}, {"name": "Overlays"}],
        "groups": [{"name": "Overlays", "items": [{"name": "Logo Big"}]}],
        "sources": [
            {"id": "scene", "name": "Game", "settings": {"items": [{"name": "Logo Big"}]}},
            {"id": "scene", "name": "Intro", "settings": {"items": [{"name": "Logo Big"}]}},
            {"id": "group", "name": "Overlays", "settings": {"items": [{"name": "Logo Big"}]}},
            {"id": "image_source", "name": "Logo Big", "settings": {}},
            {"id": "obs_nvidia_denoiser", "name": "Denoise", "settings": {}}
        ]
    }"#;

    fn imported(json: &str) -> ObsImport {
        import_collection(json).expect("the fixture imports")
    }

    fn record(json: &str) -> ObsImportRecord {
        imported(json).record(Path::new("C:/obs/basic/scenes/OBS.json"))
    }

    #[test]
    fn a_record_keeps_the_names_and_the_report_of_the_import() {
        let record = record(IMPORTED);

        assert_eq!(record.path, PathBuf::from("C:/obs/basic/scenes/OBS.json"));
        assert_eq!(record.collection, "OBS");
        assert_eq!(record.scenes, vec!["Game", "Overlays"]);
        assert_eq!(record.sources, vec!["Logo"]);
        assert_eq!(record.report.scenes, 1);
        assert_eq!(record.report.folders, 1);
        assert_eq!(record.report.sources, 1);
        assert_eq!(
            record.report.bindings, 3,
            "the scene binds the image, the group binds it, and the folder sits in the scene"
        );
    }

    #[test]
    fn reading_the_same_file_again_reports_no_change() {
        let record = record(IMPORTED);

        let diff = record.diff(&imported(IMPORTED));

        assert!(diff.is_empty(), "got {:?}", diff.describe());
        assert!(diff.describe().contains("unchanged"));
    }

    #[test]
    fn a_changed_file_reports_what_was_added_renamed_and_dropped() {
        let record = record(IMPORTED);

        let diff = record.diff(&imported(LATER));

        assert_eq!(
            diff.collection,
            Some(("OBS".to_string(), "OBS main".to_string()))
        );
        assert_eq!(diff.scenes_added, vec!["Intro"]);
        assert!(diff.scenes_removed.is_empty(), "no scene left the file");
        assert_eq!(
            diff.sources_added,
            vec!["Logo Big", "Denoise"],
            "the renamed image and the plugin source imported as a placeholder"
        );
        assert_eq!(
            diff.sources_removed,
            vec!["Logo"],
            "a rename is one removed and one added name, never a guess"
        );
        // The denoiser arrives as a placeholder and is a difference the import
        // reports, and the renamed image no longer produces its old note.
        let denoise = ObsImportNote::PlaceholderSource {
            name: "Denoise".to_string(),
            obs_id: "obs_nvidia_denoiser".to_string(),
        };
        assert!(imported(LATER).report.notes.contains(&denoise));
        assert!(
            diff.notes_added >= 1,
            "the denoiser is a difference the import did not report: {diff:?}"
        );
        assert!(
            diff.notes_resolved >= 1,
            "the notes that named the old image do not apply any more: {diff:?}"
        );
        assert!(!diff.is_empty());
        let text = diff.describe();
        assert!(text.contains("Intro"), "{text}");
        assert!(text.contains("Logo Big"), "{text}");
    }

    #[test]
    fn a_record_survives_a_round_trip_through_json() {
        let record = record(LATER);

        let json = serde_json::to_string(&record).expect("the record serializes");
        let back: ObsImportRecord =
            serde_json::from_str(&json).expect("a stored record reads back");

        assert_eq!(back, record, "the GUI persists this across restarts");
    }
}
