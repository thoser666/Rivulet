# Scene management

How Rivulet organizes scenes into folders, colours and reusable components, and
what the model guarantees. Tracked by issue
[#319](https://github.com/thoser666/Rivulet/issues/319).

All four delivery packages of #319 are implemented: the model, the scene dock
and its search. See [Delivery packages](#delivery-packages) for what shipped in
which package. For the user-facing walkthrough — building folders, colour
labels, components, drag & drop and search — see
[scene-management-tutorial.md](scene-management-tutorial.md).

## Why this exists

OBS users organize productions with scene folders, colour labels and reusable
sub-scenes. A scene list that only ever grows flat stops being usable at roughly
a dozen scenes: the streamer scrolls during a live show instead of switching.
Rivulet's model already carried `parent` and `color` per scene, but nothing
enforced the hierarchy, nothing distinguished a sub-scene from a scene the
streamer switches to, and the GUI rendered a flat list.

The work is therefore split: first make the model correct and testable, then
build the dock on top of it. This document is the contract between the two.

## Model

`rivulet_core::Scene` is the unit of the hierarchy:

| Field | Type | Meaning |
|---|---|---|
| `id` | `Uuid` | Stable identity, also the key of every binding that references the scene. |
| `name` | `String` | Display name; not unique. |
| `parent` | `Option<Uuid>` | The containing folder scene, or `None` for a top-level scene. |
| `color` | `u32` | UI colour label, ARGB (`0xFF1A73E8` = opaque blue). `0xFFFFFFFF` is the neutral default. |
| `kind` | `SceneKind` | `Primary` (live-switching list) or `Component` (reusable building block). |

A folder is not a separate type. It is an ordinary scene that happens to have
children, exactly like a directory that also holds files. This keeps export,
import, undo and the source bindings unchanged: a folder can still be switched
to, and it still has its own sources.

### Primary and component scenes

`SceneKind::Primary` is the default and matches every scene written before this
change. `SceneKind::Component` marks a reusable building block — an intro
layout, a BRB composition, a "just the chat" panel — that belongs to the
collection but should not inflate the live-switching list. A component is still
switchable, still exportable and still a legal folder parent; the distinction is
a presentation hint, not an access rule.

`Scene::component(name)` constructs one directly; `Scene::is_component()` reads
the flag back.

### Hierarchy rules

`SceneManager::set_parent(scene, parent)` is the only supported way to move a
scene, and it refuses anything that would produce a tree the UI cannot render:

| Situation | Result |
|---|---|
| Unknown scene | `SceneHierarchyError::UnknownScene` |
| Unknown parent | `SceneHierarchyError::UnknownParent` |
| A scene as its own parent | `SceneHierarchyError::SelfParent` |
| Parent is inside the moved scene's own subtree | `SceneHierarchyError::Cycle` |
| `parent = None` | Moves the scene back to the top level |

A refused move leaves the collection untouched — validation runs before the
snapshot is taken, so undo does not get an empty step either.

`SceneManager::remove(id)` does not orphan children: they are lifted to the
removed scene's own parent. Deleting `Show/Game` therefore leaves `Chat` under
`Show` rather than making it a scene with a parent that no longer exists.

`SceneManager::duplicate_scene` keeps the source's `parent` and `kind`, so
duplicating inside a folder does not eject the copy to the top level. The copy
is not empty: the scene items live in `SourceManager`, so duplicating a scene
also calls `SourceManager::duplicate_scene_bindings`, which copies every item
into the new scene as its own source instance (binding properties preserved,
source under a fresh id), the way OBS's "Duplicate Scene" brings the sources
along. That duplicate is one undo step: both managers skip their own history
entry through `without_undo`, so a single undo reverts the scene node and its
copied items together instead of stopping at an empty scene.

### Presentation order and broken input

`SceneManager::ordered_scenes()` returns every scene ID depth-first, with
children directly after their parent. Two properties matter because collections
are files users can edit:

- **Every scene appears exactly once.** A scene whose `parent` no longer exists
  is treated as a root instead of disappearing.
- **A cycle cannot hang or truncate the walk.** The traversal keeps a visited
  set, and a cycle that is unreachable from any root is emitted afterwards, so
  hand-edited or merged collections stay inspectable and repairable instead of
  making the dock loop.

`SceneManager::is_descendant_of` (used by the cycle check) is step-bounded for
the same reason.

## Persistence and compatibility

The GUI keeps the live collection in the app state, so the scene tree, its
sources and every scene-local binding are written with the eframe storage and
restored on the next start — a restart never comes back with an empty
collection. `restore_from_storage` re-reads them from the same `APP_KEY` blob
as the other settings; a state file written before this was persisted simply
loads with no scenes, exactly as that version left it.

What comes back is the document, not the session: the active scene is restored,
the switch-back stack is not. Like undo/redo it is navigation state, so
`SceneManager` keeps `history` out of the collection JSON as well and a restored
collection starts with an empty one.

`SceneManager::export_json` / `import_json` are the portable export/import and
clipboard format (the file carries the scene tree and its transitions, not the
sources). Two compatibility guarantees hold:

- **Collections written before the `kind` field load unchanged.** `kind` is
  `#[serde(default)]`, so a missing field means `Primary`. Existing users must
  never be stranded by an added field.
- **Dangling parents and cycles are tolerated on import.** Rejecting them would
  turn a slightly broken file into an unopenable project; the model repairs the
  presentation instead.

Changing `parent` and `color` goes through `set_parent`, `set_color` and
`set_kind`, all of which are covered by the undo/redo history like `add`,
`rename` and `remove`.

## Folder defaults and transitions

Transitions used to be one global setting: a cut between two game scenes and a
fade from the intro into the show shared a duration, and the workaround was to
change the global transition before every switch during a live show. A folder's
default ([#368](https://github.com/thoser666/Rivulet/issues/368)) applies to
everything inside it instead.

It deliberately does **not** become a field on `Scene`: `Scene` is a public
struct a consumer can construct literally, so a new field would break every such
caller under [`api-migration.md`](api-migration.md). The value lives in the
collection as `folder_transitions` on `SceneManager`, keyed by the folder
scene's ID. It is exported with the collection, `#[serde(default)]` so a
collection written before the feature loads unchanged, and omitted from the JSON
while nothing is configured — an untouched collection exports exactly as it did
before.

Resolution order for a switch to `to`, written once in
`SceneManager::resolve_transition`:

| Step | Source |
|---|---|
| 1 | An override on the target scene itself — reserved for a later extension; per-scene overrides do not exist yet |
| 2 | The nearest ancestor folder of `to` that has a default, walking outwards |
| 3 | The collection default (the transition controls next to the dock) |
| 4 | The application default, which the collection default is initialised from |

An entry belongs to the folder's **contents**: a folder switched to directly is
a scene like any other and inherits from its own ancestors. That keeps one rule
— "the folder says how what is inside it switches" — instead of two, and it is
the grain OBS users expect from a folder rather than from a per-scene override.

`set_folder_transition` and `clear_folder_transition` are undoable like
`set_color`. Deleting a folder prunes its entry (the delete itself is undoable,
so the default returns with the folder), while folding one does not touch it:
fold state lives in the dock and never in the collection. Studio mode resolves
the same way, so a `Take` plays the preview scene's folder default; a `Cut`
completes at the instant it starts instead of showing a half-faded frame, and a
`Fade` uses the folder's duration rather than the global one. Reduced motion
still degrades the *runtime* transition to a cut without changing what the
collection stores. The walk is step-bounded, so a hand-edited collection whose
parents form a cycle falls back instead of hanging the switch.

## Scene dock

The dock (package C) renders the hierarchy on top of that model — in the Scenes
view and again in the Live workspace, both through the same `draw_scene_dock`, so
switching, selection and search behave identically in the two places. Its rules are
implemented in `rivulet_core::scene_dock`, which keeps them free of a window so
they can be unit-tested; the GUI in `rivulet-gui/src/app.rs` only draws rows and
forwards actions to the model API.

| Concern | Rule |
|---|---|
| Indentation | A row is indented by the number of existing ancestors above it. A dangling parent counts as a root, so hand-edited collections still render, and the depth walk is step-bounded so a cycle cannot loop. |
| Collapse | Every scene with children gets a disclosure control. The fold state is **per collection** and persisted with the app settings — not on `Scene` — so folding never dirties the collection or creates an undo step. |
| Live and preview | The scene on air and the studio preview scene keep their ancestor chain open even when a folder is folded, so a collapsed dock still shows what is live. |
| Colour labels | A named palette (`SceneColorLabel`) written through `set_color`. The neutral default is drawn as an outline rather than a fill; every other entry reaches WCAG AA 3:1 against both theme backgrounds, and the label name is always available as text, so colour is never the only signal. |
| Drag & drop | `apply_drop` validates with `can_drop` before the manager snapshots, then calls `set_parent`. A refused move — self-parent, unknown target, or a parent inside the dropped scene's own subtree — is highlighted as invalid while dragging and explained in the status line on release, and changes nothing. |
| Components | `set_kind` toggles a scene between primary and component. Components and everything below them are rendered in a separate, dimmed group but stay switchable. |

### Scene tiles and the multi-view

Every dock row shows a small layout picture in front of the name, and the
multi-view window (*Show multi-view scene grid*, persisted) shows every
switchable scene as a 16:9 tile. Both come from
`rivulet_core::SceneTile::of_scene`, so the dock, the multi-view and the tests
agree.

The picture is the **model's layout, not a frame**. Only the scene on air has
frames, and most source kinds draw a kind tile until their own renderer
produces pixels, so a scene in the dock has no picture to capture. The tile
holds the visible, non-audio layers of the scene, normalized to the program
canvas (`0..1` on both axes, clamped to it), and paints them with
`scene_snapshot::layer_tile_color` — the same colours the composed fallback and
the exported snapshot use. Nothing is cached: the layout is always current and
cheap to rebuild.

A tile is **not ready** when the scene has no source, when every source is
hidden, or when a capture source (game, screen, webcam) has no device chosen
yet. The dock marks such a row with a warning badge and the multi-view writes
*Not ready* on the tile; the hover text names each problem. A switch in normal
mode then asks first: the modal lists the problems and offers *Switch anyway*
or *Cancel*, and cancelling leaves the current scene on air. Studio Mode
preview is not on air, so it needs no guard.

Clicks mean the same thing in the dock and the multi-view. In Studio Mode a
click sets the preview and a double click takes it; without Studio Mode a click
switches the scene through the same guard.

A capture layer shows live pixels only when its source names a device. OBS does
not store the game window, so an imported game capture starts with no device and
keeps its layout tile. Select the layer and pick the game window in the *Device*
list of the source properties: the source keeps that window, every scene that
shows the source captures the same one, and the Live picture starts the capture
from the scene itself — the selected capture layer first, then paint order, and
never a hidden one. A monitor is picked the same way. The running game windows
are refreshed while the app idles, so the list is there in the Scenes view too.

A recording films the same window. The scene's capture source decides, and the
Record view's pick is the fallback for a scene that names no window, so the file
and the Live picture cannot show two different windows. A window the scene names
is captured with Windows Graphics Capture on that window; the Vulkan layer stays
for the Record view's fullscreen game-capture mode.

### Multi-select and bulk actions

Issue [#366](https://github.com/thoser666/Rivulet/issues/366) adds a selection on
top of the tree. The rules live in `rivulet_core::scene_dock::SceneSelection` and
the bulk mutations in `SceneManager`, so click/toggle/extend and the
all-or-nothing move are testable without a window.

| Concern | Rule |
|---|---|
| Click | A plain click selects that row alone and switches to it — the previous single-row behaviour. |
| Toggle | `Ctrl`/`Cmd`-click adds or removes one row and makes it the anchor. Removing the anchor leaves none, so the next shift-click starts a fresh range instead of guessing. |
| Range | `Shift`-click selects from the anchor to the clicked row over the rows **currently drawn**. A folded folder's children are not reachable by a range until it is open; without a usable anchor (none, or filtered away) the click degrades to a plain selection. |
| Keyboard | `Ctrl`/`Cmd+A` selects the visible rows, `Esc` clears the selection, `Delete` removes it. All three sit behind the text-input guard, so they keep their editing meaning in rename and chat fields; inside the Scenes view a non-empty selection owns `Delete` instead of the `delete_source` hotkey. |
| Dragging | A drag that starts on a selected row moves the **whole** selection, in one undo step. Dragging an unselected row never sweeps the selection along. |
| Atomicity | The batch is validated before anything moves. One member that would violate the hierarchy (self-parent, own subtree, unknown target) refuses the whole drop, changes nothing, and the status line names that scene. Dropping a selection onto one of its own members is refused for the same reason. |
| Colour and kind | The selection's `…` menu applies a colour label or `SceneKind` to every selected scene as one undo step. |
| Delete | Removes every selected scene as one undo step with the existing child-lifting rule; more than one scene is confirmed in a dialog that names the count. |
| Filtering | **The selection is sticky.** A filter can hide selected rows but never deselects them: the status line counts the hidden ones and bulk actions include them, so a filtered dock cannot silently act on half the selection. `Ctrl`/`Cmd+A` is the deliberate exception — it selects only what is visible, because "all" there means what the user can see. |
| Visuals | Selected rows get a tick and a bold name; the active scene keeps its *Active* badge and the studio program scene its *Live* badge, so colour is never the only signal and the three states cannot be confused. |

Search and filtering are delivered as package D (see
[Search and filter](#search-and-filter)).

### Search and filter

Package D ([#351](https://github.com/thoser666/Rivulet/issues/351)) adds the
search box and filters. The rules live in `rivulet_core::scene_dock` next to the
tree rules, so they are testable without a window:

| Concern | Rule |
|---|---|
| Matching | Case-insensitive on the scene name, against the trimmed query. `Match anywhere` is the default; `Starts with` only accepts a prefix. |
| Expansion | A match force-opens its ancestor chain **and** its own subtree for that render only. The persisted fold state is never mutated, so clearing the query restores exactly the fold state the user had, and a matched folder shows what is inside it. |
| Filters | The colour label narrows the rows and counts as a match for expansion. Component scenes can be hidden independently of the query, together with everything below them. |
| No matches | An active filter with an empty result says so (`scenes_search_no_matches`) instead of showing an empty dock. |
| Keyboard | `Ctrl/Cmd+F` focuses the box, `Esc` clears the query and keeps the focus, `Enter` switches to the first match in depth-first order; hidden components are skipped. |
| Persistence | Match mode, component toggle and colour filter are saved with the app settings; the query is not. |


## Live composition

The active scene is not only an authoring surface: it is composed into the
frames that reach the encoder, so recording and streaming show what the scene
dock says is live. The toggle sits next to **Save scene snapshot** in the
Scenes view and under the picture in the Live workspace; it is on by default
and persisted with the settings.

`rivulet-core/src/live_compositor.rs` owns the rule, so it is testable without a
window:

| Concern | Rule |
|---|---|
| Canvas | Every composed frame is 1920x1080, the scene editor's coordinate space. Layer transforms therefore mean the same thing the editor shows, and the encoder sees one stable resolution. |
| Rotated layers | A rotated layer is painted inside the bounding box of its rotated rect, not the unrotated rect, so a 90-degree turn is not clipped; the Live picture maps that same box. |
| Capture layers | `ScreenCapture`, `GameCapture` and `Webcam` layers receive the picture the capture pipeline just produced, whatever its native size. |
| Browser layers | Receive the newest browser-source frame (`BrowserSource::latest_frame`). |
| Other kinds | `Image`, `Text`, `Media`, `Color` and `Audio` keep their stable layout tile until their platform renderers exist ([#217](https://github.com/thoser666/Rivulet/issues/217)); they are never silently blanked. |
| Empty scene | A scene with no visual layer — none at all, or only audio layers — returns `None` and the raw capture frame is recorded unchanged, so a misconfigured scene cannot black out a show. |
| Cost | Composition runs on the CPU once per captured frame. Unrotated layers — every live capture and browser layer — take a row-wise bilinear path instead of the rotation math, and an unrotated 1:1 layer copies rows directly. A fully transparent texel skips the blend: all four samples at alpha zero leave the destination as it was, and that is most of a browser overlay. |
| One full-frame capture | A scene whose only visible layer is an uncropped capture across the whole canvas is scaled straight onto the canvas (`is_full_frame_capture_scene`), because that picture is the capture itself. A 2560x1440 game therefore records at the canvas size without the per-pixel layer walk: the filter runs as two row passes, which measured ~13 ms instead of ~72 ms per frame in a release build. A 1920x1080 capture is copied row for row. |
| Bottom capture | A scene with layers above its game capture keeps the fast path for the layer that is the whole picture: when the bottom-most picture layer is one uncropped, unrotated, full-opacity capture without a transparent pixel across the canvas, `SceneSnapshot::base_full_frame_capture` paints it with the same separable scale and only the layers above it go through the per-pixel rasterizer. A half-transparent capture keeps the walk, because the scale would write its alpha instead of blending it over the canvas background. Every capture layer also shares one `Arc<SnapshotFrame>` instead of copying the frame per layer. A five-layer 1080p scene (1440p game capture, webcam, chat and two text layers) composed in 72.9 ms per frame before this and in 19.5 ms after it, in a release build. |

Recording resolution follows the canvas while composition is on: a 1440p
monitor is composed into 1080p. Turn the toggle off to record the capture's
native resolution.

Tests: `rivulet-core/src/live_compositor.rs` pins the layer-to-frame mapping,
the empty-scene fallback, the canvas size, the tile fallback for unsupported
kinds and the direct scale of a lone full-frame capture (including its sampling
parity with the rasterizer); `rivulet-core/src/scene_snapshot.rs` compares the axis-aligned fast path
against the general mapping, and pins the bottom-capture shortcut against the
pixel walk (`a_full_canvas_capture_at_the_bottom_matches_the_pixel_walk`), the
layers that must keep the walk, and the one shared frame per live capture; `rivulet-gui/src/app.rs` covers the toggle, the
passthrough and the composed output; the `ci_pinning` guard
`live_scene_composition_reaches_the_output` fails if the capture paths stop
going through the compositor or the docs lose this section.

## Migrating an OBS collection

`rivulet import-obs` maps an OBS Studio scene collection onto this model;
`rivulet_core::obs_import` is the same mapper as a library
([#367](https://github.com/thoser666/Rivulet/issues/367)). An OBS collection
lives in `basic/scenes/<collection>.json`.

```bash
# Show every difference, write nothing
rivulet import-obs Stream.json --dry-run
rivulet import-obs Stream.json --dry-run --json   # same report as JSON

# Write a collection the GUI's "Import scene collection" accepts
rivulet import-obs Stream.json --out rivulet-scenes.json
```

The importer maps:

| OBS | Rivulet |
|---|---|
| Source with `"id": "scene"` | `Scene` with `kind = Primary` |
| Group source plus its `groups[]` entry | Folder `Scene`; its members become bindings in it |
| Group inside a group | `parent` of the inner folder points at the outer folder |
| Display order (`scene_order`) | Collection order; a scene inside a group follows its folder |
| Scene item in `settings.items` | Source plus a binding in that scene |
| `pos` and `alignment` | `Transform::x` / `y`, with the anchor converted to a top-left corner |
| `bounds` when `bounds_type` is set | `Transform::width` / `height` |
| `rot` | `Transform::rotation` |
| `resolution` (OBS 31+, else `migration_resolution`) | `pos` and `bounds` scaled onto the 1920x1080 program canvas; `CanvasRescaled` in the report. `canvases` names extra canvases but carries no resolution, so it is not read |
| `crop_left` / `crop_top` / `crop_right` / `crop_bottom` | `Crop` on the binding |
| `visible` / `locked` on the item | Binding visibility and lock |
| `device_id`, `video_device_id`, `device`, `window`, `monitor` | `Source::device_id`, in OBS's own vocabulary |
| Unknown plugin source type | `SourceKind::Placeholder { obs_id }`, keeping the binding, transform, crop and visibility; the renderer paints a layout tile without a capture backend |
| `current_scene` | The active scene |

The first item in an OBS scene's list is drawn last, on top; Rivulet's z-order
runs the other way, so the import reverses the item list. The first OBS item
ends up front-most. When a broken file repeats a source name, every source with
that name keeps a binding.

Everything that has no one-to-one counterpart is reported as an
`ObsImportNote` rather than dropped quietly:

- **Source payloads.** `url`, `file`, `local_file`, `input_file` and `text`
  have no field on `Source`; the payload lives in the per-kind source modules.
  The source and its binding are still imported, and the report names the key
  that was not carried.
- **Placeholder source types.** An OBS plugin source with no Rivulet
  counterpart is imported as `SourceKind::Placeholder { obs_id }`. It keeps its
  original OBS type, scene binding, transform, crop, visibility and lock, and
  the renderer paints the same layout tile as other kinds without live pixels;
  no capture backend is attached. The report counts it in
  `ObsImportReport::placeholders` and lists it as
  `ObsImportNote::PlaceholderSource` ("imported source … as a placeholder").
  `ObsImportReport::skipped` remains for input that cannot be represented at
  all, such as a source with no OBS type.
- **`scale` without `bounds`.** OBS stores scale relative to the source's native
  size, which the collection file does not contain. Such an item keeps the
  default frame size and is listed in the report.
- **The collection's global transition.** Rivulet overrides transitions per
  folder ([#368](https://github.com/thoser666/Rivulet/issues/368)), so a
  collection-wide transition has no destination. Name and duration are
  reported.
- **Broken input.** A missing `scene_order` derives the order from the source
  list (creation order) and says so; an unknown `current_scene` leaves the first
  scene active; an item naming a source the collection does not define is
  reported as dangling; a `groups` entry without a group source keeps its
  members at the top level and is reported; a group that (directly or
  indirectly) contains itself is cut off at the cycle and reported once.

The importer reads the collection file and nothing else - no OBS install, no
capture hardware.

In the GUI, **Scenes -> Import OBS collection...** applies the mapping to the
running collection: the scene tree, group folders, every source and every scene
binding. Nothing changes before the report modal is confirmed, so the user
reads what was mapped, skipped and approximated first. Below the report, the
same dialog lists the differences as a checklist: each row names the fix for one
note (add a missing source, check the layout, set the transition, and so on), so
a skipped source type cannot hide in a paragraph. The first-start welcome step
shows the same rows after its import.

**Replace or merge.** The dialog offers both actions and computes the report for
the chosen one before anything changes. *Replace* swaps the whole collection and
its sources. *Merge* keeps every live scene, source and binding and adds the
imported ones next to them: a scene whose name already exists gets a number
(`Game` -> `Game (2)`, then `Game (3)`), and the modal lists those renames before
Apply. Imported ids are kept, so an imported source is always its own instance
even when a live source has the same name, and an item that an OBS file lists
twice (once in `groups[].items` and once in the group's own item list) is bound
once. The first-start welcome step uses the same merge rule, so a profile it
just created is never replaced.

Apply replaces the live
collection and its sources together - the same state the next restart restores
- and drops state that names the replaced collection: scene selection, fold
state, the drag target, the copied scene item, the composition selection and
Studio Mode's preview/program roles, which re-point at the imported active
scene. Applying is one undo step: `Ctrl+Z` restores the previous collection
and its sources, `Ctrl+Y` re-applies the import. Cancel, closing the modal and
an unreadable file all leave the live
collection untouched; a broken file is reported through the status line and the
global issue surface.

**Reading the file again.** An OBS collection keeps changing after the import,
so the GUI keeps a summary of the last import - the file path, the collection
name, the scene and source names, and the report - and **Scenes -> Check the OBS
file** (enabled once a collection was imported) reads that file again through
the same mapper. The modal lists what the file now has and the import did not
(scenes and sources added in OBS), what the import had and the file no longer
has, a renamed collection, and differences that the import did not report or
that are gone. A rename in OBS shows up as one removed and one added name: the
file carries no identity that survives an edit, so the report never guesses that
`Logo` and `Logo Big` are the same source. Nothing is applied: **Import again**
hands the file to the ordinary staging path, so the Replace/Merge choice and the
checklist still apply. A file that cannot be read is named in the status line
and leaves the collection untouched. `ObsImport::record` builds the summary and
`ObsImportRecord::diff` compares it with a fresh read; the record is persisted
with the app state, so the check also works after a restart.

The CLI stays the report/export path. `--out` writes the scene tree only (the
`SceneManager` JSON the GUI's "Import scene collection" button reads),
atomically through a sibling `.tmp` file and a rename, so source bindings reach
Rivulet through the GUI import rather than a collection file; the command says
so on stderr when it imported any. Input problems (unreadable file, invalid
JSON, no scenes or groups) exit `2`, because the collection file is the
command's configuration; an unwritable `--out` path exits `1`.

## Delivery packages

| Package | Content | Status |
|---|---|---|
| **A. Spec and linking** | This document, README/quality-gate links, cross-references to #294–#297 | done |
| **B. Core model** | `SceneKind`, `set_parent`/`set_color`/`set_kind`, cycle guard, `remove` reparenting, `duplicate_scene` fixes, compatibility + regression tests | done |
| **C. Scene dock** | Tree with indentation, collapse state per collection, colour swatch and picker, drag & drop to re-parent, component toggle | done ([#350](https://github.com/thoser666/Rivulet/issues/350)) |
| **D. Search and filter** | Real-time search with "match anywhere"/"starts with", auto-expand of matches, component filter, persisted collapse state | done ([#351](https://github.com/thoser666/Rivulet/issues/351)) |
| **E. Multi-select and bulk actions** | Selection with click/toggle/range over the drawn rows, atomic bulk move, bulk colour, kind and delete as single undo steps, sticky filter semantics | done ([#366](https://github.com/thoser666/Rivulet/issues/366)) |
| **F. OBS import** | `obs_import` mapper (scenes, folders, nesting, bindings, transform, crop, visibility, lock), typed difference report, `rivulet import-obs` with `--dry-run`/`--out`/`--json`, and the Scenes-menu GUI import that applies scenes, groups and bindings with the report as a confirmation modal; unknown plugin source types arrive as `SourceKind::Placeholder { obs_id }` with their binding and layout (issue [#461](https://github.com/thoser666/Rivulet/issues/461)) | done ([#367](https://github.com/thoser666/Rivulet/issues/367)) |

Packages C and D were tracked as separate issues
([#350](https://github.com/thoser666/Rivulet/issues/350),
[#351](https://github.com/thoser666/Rivulet/issues/351)) so the dock could be
reviewed as UI work and the model as engine work. Both are closed.

## Tests

`rivulet-core/tests/scene_selection.rs` pins the selection rules of
[#366](https://github.com/thoser666/Rivulet/issues/366): click/toggle/extend over
a folded tree, the sticky filter (hidden rows stay selected and counted),
anchors that survive or move with filtering, the atomic bulk move (including a
refusal that names the member and a selection dropped onto itself), one undo
step for colour, kind and delete, child-lifting and transition pruning on bulk
delete, and unknown IDs being skipped.

`rivulet-core/tests/scene.rs` pins the invariants above:

- primary/component defaults and constructors,
- moves, top-level re-parenting, self-parent and cycle refusal,
- unknown scene/parent reporting without side effects,
- lifting children when their folder is removed,
- duplication keeping folder and kind,
- undo for colour and kind,
- export/import round-trip of folder, colour and kind,
- loading a collection written before `kind` existed,
- dangling parent and cyclic import staying visible, unique and terminating.

`rivulet-core/src/scene_tile.rs` pins the tile rules: an empty scene reports
`NoSources`, a scene whose sources are all hidden reports `AllHidden` and paints
nothing, a capture source without a device is named while the picture still
shows the other layers, audio layers stay out of the picture, a layer outside
the canvas is clamped into it, and the paint order follows z-order. The GUI
tests (`scene_surface_tests` in `rivulet-gui/src/app.rs`) pin the multi-view
labels, a component scene staying out of it, a ready switch going live at once,
an unready switch asking first, *Switch anyway* and *Cancel* each doing what
they say, and Studio Mode previewing on a click and taking on a double click.

`rivulet-core/tests/scene_dock.rs` covers the dock on top of that model:

- indentation for nested folders and the unchanged flat order for root scenes,
- folding a subtree, and the live/preview scene staying reachable inside a
  folded folder,
- fold state per collection, its serialization round-trip and pruning of
  removed scenes,
- a dangling parent and a cycle still rendering every row exactly once,
- legal drops (into a folder, back to the top level, undoable) and the refused
  ones (self-parent, unknown target, own subtree) with their messages in both
  locales,
- the component grouping and the palette's contrast on both theme backgrounds.
- search and filter: anywhere vs. starts-with, case-insensitivity, a match
  inside a folded folder (with the fold state asserted unchanged afterwards),
  a matched folder opening its subtree, the component and colour filters, the
  explicit no-match state, `first_match` order and the persisted match mode.

`rivulet-core/tests/obs_import.rs` pins the OBS mapping above against trimmed
copies of real collection documents: scene order and the active scene, a
group's members and their bindings, nested groups and a self-containing group
that is cut off, transform/crop/visibility/lock, every alignment anchor, the
reversed item order (first OBS item front-most), unknown plugin types as
placeholders (in a scene, inside a group, and twice with the same name), a
missing source type still skipped, payload keys, device ids, the global
transition, a dangling item, an unknown
`current_scene`, a missing `scene_order`, the JSON report shape, and the typed
errors for invalid JSON, an empty collection and a missing file. A collection
authored on another base canvas is rescaled onto the 1920x1080 program canvas
(positions and sizes scaled per axis, crop and rotation untouched) and says so
through `CanvasRescaled`; a collection already on 1920x1080 keeps its numbers
and carries no scaling note. A collection without `resolution` takes the canvas
from `migration_resolution`, and one that only lists `canvases` (metadata
without a size) is left unscaled.

`rivulet-cli/src/import.rs` tests the command surface: flag validation (missing
mode, `--dry-run` with `--out`, unknown flag, extra files), a dry run writing
nothing, `--out` producing a file `SceneManager::import_json` can load and
replacing an existing one, and the failure exit codes and messages.

No GStreamer, hardware or filesystem access is involved; the suites run in
milliseconds.

## Scene collections and profiles (#525)

A production is split into two layers, matching OBS:

- a **scene collection** holds scenes, source bindings, transitions and the
  scene state (auto-switch rules and default transition);
- a **profile** holds the named app context today. Applying profile-specific
  settings beyond the stored context is a documented follow-up in
  [`ui-design.md`](ui-design.md).

`rivulet_core::WorkspaceStore` (`rivulet-core/src/workspace.rs`) is the
versioned store (`WORKSPACE_VERSION = 1`). Every collection and profile has a
stable `Uuid` plus a name; names need not be unique and every operation
addresses entries by id. Exactly one collection and one profile are active at a
time. Operations are create, rename, duplicate, delete and switch; deleting the
last collection or profile is refused with a typed error. Duplicated entries
get a fresh id and an independent copy, and undo/redo history is cleared when
an entry is loaded or switched.

The store uses `serde` with `#[serde(default)]`, so an old `APP_KEY` app blob
without a workspace loads and is migrated into exactly one collection plus one
profile from the existing live scene state (covered by the migration test).
`WorkspaceStore::repair()` fixes broken saved data (empty names, nil or duplicate
ids, missing lists, unknown or missing active ids falling back to the first
entry) and returns the issues so the GUI can report them in a non-blocking
warning.

Exports stay secret-free and per collection:

- `export_collection_json` is the existing scene-tree and transition JSON
  (`SceneManager::export_json`); it carries no sources, stream keys or tokens.
- `export_profiles_json` contains only `version` and each profile's `id` and
  `name`.

Stream keys and tokens stay in app settings or the OS credential store and are
never part of the workspace store or its exports. Collection export/import
remains per collection, and the OBS collection import targets the selected
collection (switching first, refused while recording or streaming).

The GUI manager is reachable from the Scenes view and from the Profile and
Scene collection menus: it lists both sets, shows and marks the active pair,
and offers create, rename, duplicate, delete (with the existing confirmation
modal) and switch. The active collection/profile pair stays visible near the
scene controls. Switching while recording or streaming is refused with a
localized message; a successful switch applies the target atomically and starts
with an empty undo/redo history. Unknown or missing ids during restore fall
back to the first entry and are reported through the repair warning.

The `ci_pinning` guard pins the manager methods and the secret-free export
boundary, and the UI test contracts (`ui_smoke`, `ui_accessibility`) cover the
manager surface and the active-pair display.

## Related work

- [#294](https://github.com/thoser666/Rivulet/issues/294) — studio mode
  (preview/program), which builds on the same scene identity.
- [#295](https://github.com/thoser666/Rivulet/issues/295) — scene transitions.
- [#296](https://github.com/thoser666/Rivulet/issues/296) — scene snapshots.
- [#297](https://github.com/thoser666/Rivulet/issues/297) — exit evidence.
- [`feature-detection.md`](feature-detection.md) — how `FeatureInfo` and
  `CaptureBackendInfo` prepare the modern scene surface.
