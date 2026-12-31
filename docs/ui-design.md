# Rivulet UI / Design Guide

## Theme persistence

The selected `System`, `Dark`, or `Light` theme is persisted with the eframe
application state. Normal eframe saves and the native exit callback both cover
window-close flows, so a theme selected immediately before clicking the window
close button is restored on the next launch before the first rendered frame.

This document describes the GUI's structure and the egui conventions new
features must follow. It is the single reference for *where* UI code lives and
*how* it is written, so the growing feature set (M1 recording, M2 scenes,
M3 streaming, M10 assistant) stays consistent and navigable. The M2 completion
gate is the cross-platform workflow and usability review in
[`m2-ui-ux-review.md`](m2-ui-ux-review.md); new UI work must remain testable
against that checklist.

The GUI is a single egui/eframe application in `rivulet-gui/`:

- `src/main.rs` — window setup, icon, native options
- `src/app.rs` — `RivuletApp` (all state), `update()`, the drawing helpers that
  several views share, platform capture handlers, and the pure-logic unit tests
- `src/app/views/<view>.rs` — the drawing code of one sidebar view each

### View modules

Every sidebar view owns one module and is entered through a single
`draw_<view>_view` method on `RivuletApp`:

| Module | Entry point | Owns |
| --- | --- | --- |
| `views/live.rs` | `draw_live_view` | the Live workspace: preview, scene dock, inline mixer, record/stream bar |
| `views/record.rs` | `draw_record_view`, `draw_macos_record_view` | capture source, region, codec, preset, overlays and the recording controls |
| `views/mixer.rs` | `draw_mixer_view` | audio sources, filters, monitoring and levels |
| `views/scenes.rs` | `draw_scenes_view` | scenes, collections/profiles, sources, composition and transitions |
| `views/stream.rs` | `draw_stream_view` | stream targets, health, queue telemetry, reconnect and delay diagnostics |
| `views/settings.rs` | `draw_settings_view` | hotkeys, updates, language, general settings, plugins |
| `views/help.rs` | `draw_help_view` | the help view |
| `views/assistant.rs` | `draw_assistant_view` | the planned-milestone placeholder (M10) |

Rules for this split:

- State stays on `RivuletApp`; the modules only borrow `&mut self`. There is no
  view-local state, so a view can be entered, left and re-entered without
  losing or duplicating anything.
- A helper that exactly one view reaches belongs in that view's module. A
  helper more than one view reaches (or `update()` and the tests use) stays in
  `app.rs`; the view modules import that shared surface with
  `use super::super::*;`.
- Platform variants of the same method (`open_region_editor`,
  `preview_monitor_target`, `preview_window_target`, `scene_monitor_entries`,
  `selected_monitor_idx_for_preview`, `selected_window_idx_for_preview`) live
  in one module and keep their `#[cfg(...)]` gate. A method that came from a
  platform-gated `impl RivuletApp` block carries that gate on the method.
- Methods are `pub(crate)` so `app.rs` and the sibling modules can call them.
- The source contracts (`ui_smoke`, `ui_regression`, `ui_accessibility`, and the
  text pins in `app.rs`'s own test module) read the whole GUI source through a
  `gui_source()` helper: the view modules first, then `app.rs`. A method that
  moves between modules therefore keeps its contract.

## Window facts

| Aspect | Value |
| --- | --- |
| Default size | `800 × 600` (`main.rs`, `with_inner_size`) |
| App ID | `rivulet_main_window` |
| Title | set from the crate name at startup |
| Icon | embedded `assets/rivulet_logo.ico` (`create_icon`) |

## Navigation structure

**Current layout:** a fixed left navigation panel (`egui::Panel::left`) drives
the main navigation. Each sidebar entry maps to an `AppView` variant and the
central panel renders the corresponding section. The app opens on `Live`, the
workspace a running show needs first; the detail tabs keep the per-area
configuration and are never the only way to reach the picture or a scene switch. A future compact/collapsed
sidebar may be added once iconography and keyboard navigation are specified.

| Sidebar section | AppView | Milestone | Content |
| --- | --- | --- | --- |
| Live | `Live` | M9 | the workspace: encoder preview, scene switcher, inline mixer and the record/stream bar on one page |
| Record | `Record` | M0/M1 | capture source (screen/window/camera/game), region, codec, preset, timer/FPS overlay |
| Mixer | `Mixer` | M1 | audio filters, monitoring, levels |
| Scenes | `Scenes` | M2 | scenes, named collections/profiles, duplication, sources, composition, transitions |
| Stream | `Stream` | M3 | Streaming targets, health, queue telemetry, reconnect and delay diagnostics |
| Assistant | `Assistant` | M10 | placeholder (local LLM chat) |
| Settings | `Settings` | — | hotkeys, updates, language, general |

The top bar contains only app-level actions (File and Language); feature
content stays in the central panel and is separated with `ui.separator()`.
The top bar and navigation use the shared translucent `theme::glass_frame()`.

## Layout conventions

- **Top bar** (`egui::Panel::top` + `egui::MenuBar`): app-level actions only
  (File, Language, later View/Help). Never put section content here.
- **Main content**: `egui::CentralPanel`. Sections are introduced with
  `ui.label(egui::RichText::new(self.tr("key")).strong())` followed by a
  `ui.separator()`.
- **Modal editors** (e.g. the region selector): floating
  `egui::Window::new(...)` rendered *after* the panels so it draws on top.
  Their content uses `ui.max_rect()`/available bounds and preserves aspect ratio
  instead of assuming a fixed desktop viewport.
  Modal windows must be drawn via a dedicated `draw_<name>_editor` method and
  gated by a `bool`/`Option` field on `RivuletApp`.
- **Live previews** (e.g. `RegionPreview`, `GamePreview`): a struct holding
  an `egui::TextureHandle` plus the frame size and the identity of what was
  captured (monitor name / window id). The frame is grabbed off the UI thread
  (via xcap) and refreshed on selection change or on a fixed interval
  (`GAME_PREVIEW_REFRESH_INTERVAL`), then drawn with
  `ui.painter().image(texture.id(), rect, uv, ...)`. Keep the refresh
  decision (`should_refresh`) as pure logic so it is unit-testable, and show a
  localized error when the frame cannot be captured.
- **Recording thumbnail**: the Record view renders one shared thumbnail above
  the recording controls. Before recording, it consumes a low-rate xcap
  preflight stream for the selected monitor/window; during recording, it uses
  the latest frame already handed to the encoder. Texture uploads are capped
  at 5 Hz (`RECORDING_PREVIEW_INTERVAL`) and the preview has explicit ready,
  waiting, and active states. Do not create a second full-rate recording
  pipeline for the thumbnail.

- **Live workspace** (`AppView::Live`, OBS's main window as the reference):
  composes the widgets the detail tabs already own — `draw_recording_preview_sized`
  for the picture, `draw_scene_dock` for the switcher, `draw_inline_audio_mixer`
  for the audio strip, plus the record and stream toggles — instead of duplicating
  any of them. Anything both places share must be a helper, not a copy: `Take`
  goes through `take_studio_preview` and the stream gate through
  `stream_configured`, so behaviour cannot drift between tabs. The dock's keys
  follow `AppView::hosts_scene_dock`, so a view that draws the dock gets them.
- **Live picture is the program.** The Live workspace's picture field
  (`draw_recording_preview_sized`) draws the active scene through
  `draw_program_scene` instead of the raw capture, because the encoder receives
  the composed scene (`compose_output_frame`). The picture is **not a second
  layout engine**: it builds the same `SceneSnapshot` the compositor builds and
  reads its layers, so order, visibility, crop, rotation, opacity and the
  fallback tiles cannot drift from the encoded frame.
  - *Placement*: `scene_layer_rect` maps `rivulet_core::layer_bounds` — the
    compositor's placement rule (the transform rect clipped to the canvas, or
    the bounding box of the rotated rect) — onto the picture rect, so a layer
    sits exactly where the encoder paints it, including one that hangs over an
    edge (clipped to the picture, not painted outside).
  - *Crop*: `rivulet_core::crop_region` decides which source pixels a layer
    shows, and `layer_uv` turns that into the texture's UV rectangle. A crop
    changes the sampled pixels, never the layer's rect; a crop that consumes
    the frame falls back to the tile, like the compositor.
  - *Rotation*: a rotated layer is a texture-mapped quad about its rect's centre
    (`program_layer_quad`) clipped to the bounding box of the rotated rect,
    which is where the rasterizer writes it, so a rotation reads the same on
    screen and in the file.
  - *Headless picture*: `app/program_picture.rs` runs the picture's own drawing
    code on an offscreen `egui::Context`, tessellates the shapes and rasterizes
    them in software, so a CI job can write the picture as a PNG and compare it
    pixel for pixel with `SceneSnapshot::render_rgba`. It draws the program
    without editor chrome (layer outlines and names), because chrome is not part
    of the encoded frame.
  - *Tiles*: `rivulet_core::layer_tile_color` is the one colour table for layers
    without live pixels. Screen, game and webcam layers carry the capture
    texture, browser layers the newest `BrowserFrame` of their own source
    (one preview texture per active browser source, uploaded once per renderer
    sequence while that source is on screen); a browser layer with no frame
    yet keeps its tile; audio layers paint
    nothing, and a rotated tile is drawn as the rotated quad the rasterizer
    fills.

  `scene_layer_rect`, `layer_uv` and `program_layer_quad` are pure and unit
  tested (`program_scene_rects_are_the_encoded_layer_rects`,
  `program_layer_uv_follows_the_layer_crop`,
  `program_layer_quad_rotates_about_the_rect_center`); the other half of the
  contract lives in the core (`layer_bounds_are_the_rendered_pixel_bounds`,
  `crop_region_is_the_sampled_source_not_the_layer_rect`), so a change to the
  compositor's placement breaks one of the two. An imported OBS collection is
  therefore visible before a session starts. Composition off, no active scene,
  or a scene without a picture layer falls back to the capture preview and the
  "select a source" hint, so a misconfigured scene can never blank the
  workspace; the Record view keeps its raw capture thumbnail.
- **Live lists** (e.g. the game-window picker): while the picker is open its
  underlying list is re-enumerated periodically (`GAME_WINDOWS_REFRESH_INTERVAL`)
  so new/closed windows appear without manual action. Re-resolve the current
  selection **by id** (`preserve_selected_game_window`) instead of by index so
  an auto-refresh never silently deselects the window the user chose; keep that
  re-mapping pure and unit-tested. Also expose a manual refresh button (🔄,
  localized `refresh_game_windows` hover) for an immediate, full re-scan that
  clears the selection.
- **Footers**: pin to the bottom of the panel with
  `ui.with_layout(egui::Layout::bottom_up(...), ...)`.
- **Theme entry point**: the app calls `theme::init(&ctx, pref)` once at
  startup (`RivuletApp::new`) and again whenever the preference changes in
  Settings. It applies the preference, loads the bundled Inter font
  (`assets/fonts/Inter-Regular.ttf` via `inter_font_definitions()`), and
  writes the palette visuals for **both** schemes (`set_visuals_of`), so a
  runtime switch keeps the branded look.
- **Status colors** (`theme::StatusColors::for_ui(ui)`, no custom hex unless
  necessary):
  - green — success / up-to-date
  - yellow — warning / paused
  - red — error
  - blue — informational state (e.g. muted, listening)
  - gray — secondary/hint text
  Each resolves per scheme (dark/light) and is WCAG-AA verified in
  `theme.rs` tests.
- **Structural palette** (`theme::ThemePalette::for_ui(ui)`):
  `accent`, `panel_fill`, `background`, `text`, `scrim`. Use the scrim for
  overlays that dim a captured preview (e.g. the region editor) instead of a
  hard-coded alpha color. Component fills and text colors should derive from
  this palette or `StatusColors`; image white is only valid as a texture tint.
- **Scene management**: keep the active collection and profile visible near scene controls. Duplication must create a fresh identity and must not implicitly bind the copy to existing scenes; provide explicit feedback for the resulting action. Collections/profiles expose named context and JSON import/export; imported state starts with empty undo/redo history, while applying profile-specific settings remains a follow-up.
- **Menu bar (#526)**: the in-app top bar carries the OBS-style menus
  **File, Edit, View, Docks, Profile, Scene collection, Tools, Help** on every
  platform. Every item calls the same method or action as its View button (for
  example Undo/Redo dispatch the shared scene history, Studio Mode uses the
  shared setter, replay buffer and save-replay use the shared helpers), so the
  menu can never drift from the visible controls. Disabled states are honest:
  Undo/Redo without history, Save replay without an active replay buffer, and
  collection/profile switches while an output runs are disabled with a reason.
  Hotkey hints come live from the hotkey registry (`binding_for_action` /
  `label_for`) and update after a rebind in Settings → Hotkeys. Labels are
  localized in English and German; the menus use egui's keyboard focus and
  screen-reader semantics, and text focus never triggers global hotkeys.
  The sidebar, Ctrl/Cmd+1..8 view shortcuts and the existing View buttons stay
  in place; no view is removed. Language remains a submenu under View, crash
  reports stay under Help, and future dockable panels (#484) are the disabled
  entries until that work lands.
- **Profile settings follow-up (#525)**: the workspace store carries profiles
  as named app context (id + name) today. Applying per-profile settings beyond
  that — for example output, audio or hotkey overrides per profile — remains a
  follow-up; the model and manager are ready for it without changing the
  secret-free export boundary.
- **Composition**: scene bindings own their transform, crop, visibility, lock, and z-order. Composition edits must target the binding—not the source default—so the same source can be laid out differently per scene. The Scenes view exposes these properties in a layer/source editor; its layer list shows the front layer in the top row (matching paint order), drops a dragged row in front of or behind another row based on the hovered half, and offers explicit back, backward, forward and front buttons. Native media rendering, transform copy/paste, and binding-level undo history remain follow-up work.
- **Transitions**: expose Cut and Fade beside scene controls. Fade duration is bounded and shown in
  milliseconds; scene switches start a transition without blocking the egui frame loop. Use
  `request_repaint_after` for progress updates rather than a busy loop. Stinger transitions are a later extension.
- **Studio Mode**: keep Preview and Program roles explicit. Selecting a scene changes Preview only;
  `Take` promotes it to Program through the configured Cut/Fade transition. Composition editing in
  Studio Mode targets Preview, while the live Program scene remains unchanged until Take.
- **Scene snapshots**: keep the export action beside scene context controls and clearly state what is exported. The current cross-platform snapshot is a deterministic 1920×1080 layout PNG with visible layers, scene-local transforms, opacity, visibility, and z-order. Layers that supply a real RGBA frame (each browser layer from its own source's newest frame) are composited as actual source pixels; the remaining source kinds fall back to stable source-kind tiles until their native renderers are connected (#217).
- **M2 reviewability**: every new scene/source workflow must have a visible active state,
  immediate success/error feedback, keyboard/focus behavior, and a documented failure path.
  Validate it across the profiles and workflows in [`m2-ui-ux-review.md`](m2-ui-ux-review.md)
  before marking the related roadmap item complete.
- **Scene hotkeys and auto-switching**: assign visible, conflict-free F1–F8 shortcuts per scene and ignore them while text input is focused. Auto-switch rules use exact window-title matching and must remain opt-in with visible feedback; native OS focus notifications remain a follow-up.
- **Chroma key**: expose the filter per source with a clear opt-in state and bounded similarity/smoothness controls. Keep the filter disabled by default and show that renderer support is required for pixel-level removal.
- **Scene overlays**: keep optional text overlays visually separate from recording burn-in overlays. Show the enabled state and editable text inline, and reserve image/PiP overlays for a later renderer-backed implementation.
- **Scene history**: expose undo/redo actions near scene management controls,
  disable them when unavailable, and keep `Ctrl+Z` / `Ctrl+Y` reserved for scene
  history unless a text field currently owns keyboard input.
- **Interaction feedback**: use `theme::accent_button` for ordinary buttons and
  `theme::paint_interaction_stroke` for custom/selectable controls. Focus gets
  the opaque accent stroke; hover uses
  the palette accent at 60% alpha and a 1.5 px stroke; active press uses the
  opaque accent and a 2 px stroke. Do not replace egui's default disabled
  visuals, focus indicators, or contrast behavior. These helpers are covered by
  unit tests in `theme.rs`.

## Picture sampling (preview and output)

The Live picture and the encoded frame must show a scaled layer the same way.
The contract is **bilinear on both sides**:

- The picture uploads capture and browser frames with
  `egui::TextureOptions::LINEAR` (`RecordingPreview::update`,
  `upload_browser_previews`), so scaling happens in the GPU filter.
- `SceneSnapshot::render_rgba` — the compositor behind recording, streaming,
  export and `rivulet render` — interpolates bilinearly with the same mapping: a
  canvas pixel centre maps onto the source as
  `(x + 0.5 - layer.x) * source_width / layer.width - 0.5` texels, indices are
  clamped to the frame (clamp-to-edge), and a coordinate exactly on a texel
  centre takes that texel unchanged. A 1:1, pixel-aligned layer is therefore
  byte-identical on both sides.
- The rasterizer keeps a copy fast path only for pixels that map onto a single
  texel (an exact 1:1 layer, or a frame edge); it never falls back to nearest
  sampling as an optimisation. Nearest would jump a whole texel at every seam,
  which is exactly the preview-versus-file difference this contract removes.
- Colours are interpolated premultiplied, like a GPU filter over egui's
  premultiplied textures. Both sides agree exactly for the opaque captures the
  live pipeline produces; a semi-transparent source may differ by a rounding
  level.
- `a_scaled_layer_looks_the_same_in_the_preview_and_the_encoded_frame`
  (`rivulet-gui/src/app/program_picture.rs`) doubles a capture layer's footprint
  and fails on any channel more than two levels apart — a nearest-filtered
  encoder fails it at every seam.

- The picture box is the preset's output size, not the scene canvas. A
  `720p30` recording is 1280x720, so the Live picture paints the program there
  instead of at 1920x1080, and a preset whose aspect differs (`480p30`, 4:3)
  shows the black letterbox `videoscale` adds (`add-borders`) rather than a
  stretched program. The frame-rate half of a preset is not visible in a still
  picture. `the_live_picture_box_is_the_preset_output_size`,
  `the_preview_at_the_output_size_is_the_encoder_frame_scaled` and
  `the_preview_pushed_through_the_encoder_scaling_is_the_encoded_frame`
  (`rivulet-gui/src/app/program_picture.rs`) pin it by pushing the picture and
  the composed frame through the same scaling.

- `encoder_parity` (`rivulet-core/tests/encoder_parity.rs`) closes the loop
  through the real encoder: a composed scene with a flat tile, a hard edge, a
  saturated patch chart and a glyph frame is encoded to H.264/MP4, decoded and
  compared against the preview frame per region, each with its own PSNR floor
  and mean CIE76 ΔE ceiling. The flat tile catches a range error, the patch
  chart a matrix error, the glyph strokes a bitrate or subsampling regression —
  a single global threshold would let one through or fail the other.

Rotated layers go through the same bilinear sampling, but the picture still
clips a rotated layer to its unrotated rect while the compositor paints its
rotated bounding box, so rotation parity is outside this contract.

## Naming conventions

- Rendering methods: `fn draw_<thing>(&mut self, ui: &mut egui::Ui)` (or
  `&egui::Context` for floating windows). See `draw_update_status`,
  `draw_region_editor`.
- Background work: `fn spawn_<action>(&self, ctx: egui::Context, ...)` — the
  method starts a thread, stores a shared state handle, and ends with
  `ctx.request_repaint()`. See `spawn_update_check`, `spawn_update_download`.
- UI-triggered actions consumed once per frame:
  `fn handle_<action>(&mut self, ctx: egui::Context)` — a `bool` flag is set
  by the button click and consumed here (see `handle_update_actions`).

## Localization (mandatory)

**Every user-visible string goes through the i18n layer** in
`rivulet-core/src/i18n.rs` — never hard-code UI text.

- `self.tr("key")` — plain translation
- `self.tr_fmt("key", &[arg1, arg2])` — positional `{0}`/`{1}` substitution
  (args are `String`)

Rules:

1. Add the key to **both** locales (`Locale::En`, `Locale::De`) at the same
   relative position — the test `all_locales_share_the_same_keys` enforces
   identical key sets *and order*.
2. Use semantic keys (`update_downloading`, `region_status`), not literal
   sentences.
3. Platform logs (stdout/stderr) stay in English; only GUI strings are
   localized.

## State management

- All UI state lives as fields on `RivuletApp`.
- Long-running operations (update check, download, install) follow the
  `UpdateUi` pattern: a `#[derive(Debug, Clone, PartialEq, Default)]` enum
  inside an `Arc<Mutex<...>>`, snapshotted per frame via
  `update_ui_snapshot()` and matched in `draw_*`. Busy states are derived with
  `matches!(...)`.
- Keep pure logic (formatting, geometry, state transitions) in plain
  functions/structs *outside* the egui code so it is unit-testable.

## Platform-specific UI

- Platform code is gated with `#[cfg(target_os = "windows")]` /
  `#[cfg(target_os = "linux")]` blocks *inside* the render method, with a
  fallback `#[cfg(not(any(...)))]` arm for unsupported platforms.
- Never break the build on one platform to serve another: the CI builds all
  three OSes, and the GUI compiles on macOS even where capture is absent.

## Async / busy UI

- Never block the UI thread: use `std::thread::spawn` + shared state
  (`Arc<Mutex<...>>` or atomics) + `ctx.request_repaint()` when done.
- Progress: `egui::ProgressBar::new(fraction)` with a human-readable text
  (see the update download bar; use the `format_bytes` helper for sizes).

## Testing conventions

Unit tests live in `#[cfg(test)] mod tests` at the bottom of `app.rs`
(pure-logic only — no UI automation). Tests that pin the source text read it
through `gui_source()`, which concatenates `src/app/views/*.rs` (sorted) and
`src/app.rs`, so they keep working when drawing code moves between view
modules. Existing categories to follow:

- scene history transitions (`SceneManager::undo` / `redo`, including redo
  invalidation after a new edit)
- `format_bytes` (size formatting)
- stalled-frames / no-frame-timeout logic (`should_abort_for_stalled_frames`,
  `--no-frame-timeout` argument parsing)
- frame-drain and error-receiver helpers
- skipped-filter warning formatting (`format_skipped_filters`)
- region geometry (`region_rect_in`, crop + drag-region math)

Add a test for any new pure function; the CI runs these on all three
platforms.

## Checklist for a new feature

- [ ] New section content is wrapped in its `AppView` variant (or, until the
      sidebar lands, placed below the recording controls with a separator).
- [ ] View drawing goes into that view's module under `src/app/views/`; only
      helpers shared by several views stay in `app.rs`.
- [ ] All strings added to `i18n.rs` in both locales, same relative order.
- [ ] No hard-coded text; colors from `StatusColors` / `ThemePalette`.
- [ ] Buttons use `theme::accent_button` and custom interactive controls use
      `theme::paint_interaction_stroke` for consistent hover/active feedback.
- [ ] `draw_*` for rendering, `spawn_*` for background work, `handle_*` for
      one-shot actions — no inline `thread::spawn` in the panel code.
- [ ] Long-running work updates a shared state enum and calls
      `ctx.request_repaint()`.
- [ ] Platform-specific code is `cfg`-gated with a fallback arm.
- [ ] Pure logic extracted and covered by a unit test in `app.rs`.
- [ ] `cargo fmt`, `cargo clippy -p rivulet-gui --no-deps` (no new warnings),
      `cargo test` green.
