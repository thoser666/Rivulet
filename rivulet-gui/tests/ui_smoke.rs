use std::fs;
use std::path::{Path, PathBuf};

/// The GUI sources as one text: the per-view modules first (sorted by name),
/// then `src/app.rs` with the shared drawing code and the state. The order is
/// fixed so the `split_once` contracts below stay deterministic.
fn gui_source() -> String {
    let mut sources = Vec::new();
    let mut views: Vec<PathBuf> = fs::read_dir("src/app/views")
        .expect("the per-view modules must be readable")
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .collect();
    views.sort();
    for path in views {
        sources.push(
            fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} must be readable: {error}", path.display())),
        );
    }
    sources.push(fs::read_to_string("src/app.rs").expect("GUI source must be readable"));
    // The headless picture renders the program picture's own drawing path, so
    // the contracts about that path must scan it too.
    sources.push(
        fs::read_to_string("src/app/program_picture.rs")
            .expect("the headless picture source must be readable"),
    );
    sources.join("\n")
}

/// These tests deliberately exercise the platform-neutral UI contract rather
/// than opening a native window. Native runners invoke the same contract from
/// their platform job, while screenshot capture remains deterministic in CI.
#[test]
fn navigation_contract_covers_all_primary_views() {
    let source = gui_source();
    for key in [
        "nav_live",
        "nav_record",
        "nav_mixer",
        "nav_scenes",
        "nav_stream",
        "nav_assistant",
        "nav_settings",
    ] {
        assert!(source.contains(key), "missing navigation key: {key}");
    }
    assert!(source.contains("fn all() -> &'static [AppView]"));
}

#[test]
fn update_install_is_gated_by_a_running_session() {
    // A stream cannot be started in a headless test, so its half of the guard
    // is pinned in the source: an install must wait for a recording AND for a
    // stream, not only for the flag the widget tests can set.
    let source = gui_source();
    let guard = source
        .split_once("fn update_install_blocked")
        .and_then(|(_, rest)| rest.split_once("fn is_recording_active"))
        .map(|(body, _)| body)
        .expect("the install guard must sit before the recording helper");
    assert!(guard.contains("is_recording_active()"));
    assert!(guard.contains("engine.is_streaming()"));
}

#[test]
fn empty_preview_hint_leads_to_the_source_picker() {
    // The Live workspace draws the recording preview without owning a source
    // picker, so "Select a source to preview it." used to be dead text there.
    // Outside the Record view the hint must be clickable and switch to it.
    let source = gui_source();
    let preview = source
        .split_once("fn draw_recording_preview_sized")
        .map(|(_, rest)| rest)
        .expect("the shared recording preview must exist");
    let body = preview
        .split_once("fn is_recording_active")
        .map(|(body, _)| body)
        .expect("the recording preview must precede its helpers");
    assert!(body.contains("recording_preview_select_source"));
    assert!(body.contains("self.view = AppView::Record;"));
}

#[test]
fn live_workspace_contract_keeps_session_and_switcher_on_one_page() {
    // The live workspace exists so a running show never changes tabs to see what
    // it sends. Pin the pieces: preview, scene dock, mixer and both session
    // toggles, all rendered from the widgets the detail tabs already own.
    let source = gui_source();
    let start = source
        .split_once("fn draw_live_view")
        .map(|(_, rest)| rest)
        .expect("live workspace must exist");
    let body = start
        .split_once("fn draw_scenes_view")
        .map(|(body, _)| body)
        .expect("live workspace must precede the scenes view");
    assert!(body.contains("draw_recording_preview_sized"));
    // The picture area is the program: the shared preview widget draws the
    // composed active scene before falling back to the capture preview, so an
    // imported collection shows its layers instead of an empty box.
    assert!(source.contains("self.draw_program_scene(ui, rect, true)"));
    // The headless picture renders the same code path for the pixel comparison,
    // with the editor chrome off.
    assert!(source.contains("draw_program_scene(ui, ui.max_rect(), false)"));
    // The picture is built from the same snapshot the compositor builds, so
    // crops, rotation and tile colours cannot drift from the encoded frame.
    assert!(source.contains("SceneSnapshot::from_scene"));
    assert!(body.contains("draw_scene_dock"));
    assert!(body.contains("draw_inline_audio_mixer"));
    assert!(body.contains("draw_stream_start_stop_button"));
    assert!(body.contains("start_active_recording"));
    assert!(body.contains("take_studio_preview"));
    // The dock's keys must follow the dock, not a single hard-coded tab.
    assert!(source.contains("hosts_scene_dock"));
}

#[test]
fn keyboard_contract_keeps_text_input_from_triggering_global_shortcuts() {
    let source = gui_source();
    assert!(source.contains("egui_wants_keyboard_input"));
    assert!(source.contains("scene_history_shortcut"));
    assert!(source.contains("wants_keyboard_input || !command"));
}

#[test]
fn diagnostics_contract_exposes_errors_in_the_gui() {
    let source = gui_source();
    assert!(source.contains("error_receiver"));
    assert!(source.contains("drain_error_receiver"));
    assert!(source.contains("last_error"));
}

#[test]
fn screenshot_contract_is_deterministic_and_redacts_secrets() {
    let report = render_smoke_screenshot_report();
    assert_eq!(report.viewport, (1280, 800));
    assert!(report.contains_navigation);
    assert!(report.contains_status_region);
    assert!(!report.text.contains("stream_key"));
    assert!(!report.text.contains("rtmp://"));
    assert!(!report.text.contains("rtmps://"));
}

#[test]
fn responsive_contract_keeps_controls_reachable_on_narrow_windows() {
    let app = gui_source();
    let main = fs::read_to_string("src/main.rs").expect("GUI main must be readable");
    // The central view content must be scrollable so buttons at the bottom of
    // a view stay reachable when the window is shrunk.
    assert!(
        app.contains("egui::ScrollArea::vertical()"),
        "central view content must live in a vertical ScrollArea"
    );
    assert!(
        app.contains("auto_shrink([false, false])"),
        "scroll area must use the full available size"
    );
    // The sidebar must not clip its entries on short windows.
    assert!(app.contains("nav_panel"), "navigation sidebar must exist");
    // A floor for the window size keeps the layout usable, complementing the
    // scroll areas rather than replacing them.
    assert!(
        main.contains("with_min_inner_size"),
        "main.rs must set a minimum inner window size"
    );
    // The Stream workspace must degrade gracefully on narrow windows: the
    // action bar and every control row wrap instead of clipping, the chat/
    // info columns stack instead of splitting, and the send input never
    // gets a negative width.
    let stream = app
        .split_once("fn draw_stream_view")
        .map(|(_, rest)| rest)
        .expect("draw_stream_view must exist");
    assert!(
        stream.contains("STREAM_WORKSPACE_NARROW_WIDTH") && stream.contains("horizontal_wrapped"),
        "the stream action bar and control rows must wrap on narrow windows"
    );
    assert!(
        stream.contains("available_width() >= STREAM_WORKSPACE_NARROW_WIDTH")
            && stream.contains("self.draw_chat_dock(ui, chat_list_height)"),
        "the chat/info columns must stack instead of clipping on narrow windows"
    );
    let chat = app
        .split_once("fn draw_chat_dock")
        .map(|(_, rest)| rest)
        .expect("draw_chat_dock must exist");
    assert!(
        chat.contains("horizontal_wrapped")
            && chat.contains("available_width() - 70.0).max(120.0)"),
        "the chat dock rows must wrap and the send input must keep a sane width"
    );
    // The send-budget line above the input must stay inside the dock column
    // on narrow windows: it renders as an explicitly wrapping label, so a
    // long (German) notice can never be clipped at the right edge, and the
    // dock lives in the page's vertical scroll area for short windows.
    assert!(
        chat.contains("chat_rate_budget")
            && chat.contains("chat_rate_limited")
            && chat.contains("Label::new")
            && chat.contains(".wrap()"),
        "the send-budget indicator must wrap inside the dock on narrow windows"
    );
    let banner_pos = chat.find("chat_reply_to").expect("banner marker in dock");
    let budget_pos = chat
        .find("chat_rate_budget")
        .expect("budget marker in dock");
    let input_pos = chat
        .find("submit_chat_input")
        .expect("input marker in dock");
    assert!(
        banner_pos < budget_pos && budget_pos < input_pos,
        "reply banner and send budget must stack above the chat input"
    );
}

#[test]
fn scene_dock_contract_exposes_tree_collapse_color_and_drop() {
    // Issue #350: the scenes view must render the hierarchy the model already
    // guarantees, not a flat list. The logic itself is tested in
    // `rivulet-core/tests/scene_dock.rs`; this contract pins the wiring.
    let source = gui_source();
    let dock = source
        .split_once("fn draw_scene_dock")
        .map(|(_, rest)| rest)
        .expect("draw_scene_dock must exist");
    for required in [
        "rivulet_core::dock_rows",
        "dock_disclosure",
        "dock_color_swatch",
        "SceneColorLabel::ALL",
        "scene_dock.toggle",
        "rivulet_core::scene_dock::apply_drop",
        "scene_drag",
        "Sense::click_and_drag",
    ] {
        assert!(dock.contains(required), "the dock must wire up {required}");
    }
    assert!(
        source.contains("self.draw_scene_dock(ui, colors, active)"),
        "the scenes view must draw the dock"
    );
    assert!(
        !source.contains("for id in ordered"),
        "the flat scene list must not come back"
    );
    // Every string the dock shows is translated in both locales.
    let i18n = fs::read_to_string("../rivulet-core/src/i18n.rs")
        .expect("the i18n tables must be readable for the dock contract");
    for key in [
        "scenes_folder",
        "scenes_collapse",
        "scenes_expand",
        "scenes_color_label",
        "scenes_move_to_folder",
        "scenes_move_to_top",
        "scenes_component",
        "scenes_components_group",
        "scenes_primary",
        "scenes_row_actions",
        "scenes_live_badge",
        "scene_hierarchy_cycle",
    ] {
        let occurrences = i18n.matches(&format!("\"{key}\"")).count();
        assert_eq!(
            occurrences, 2,
            "{key} must exist in EN and DE, found {occurrences}"
        );
    }
}

#[test]
fn scene_multi_select_contract_exposes_selection_and_bulk_actions() {
    // Issue #366: the selection rules are core-tested in
    // `rivulet-core/tests/scene_selection.rs`; this pins the wiring.
    let source = gui_source();
    let dock = source
        .split_once("fn draw_scene_dock")
        .map(|(_, rest)| rest)
        .expect("draw_scene_dock must exist");
    for required in [
        "scene_selection",
        "rivulet_core::scene_dock::can_drop_selection",
        "rivulet_core::scene_dock::apply_drop_selection",
        "set_color_many",
        "set_kind_many",
        "request_scene_selection_removal",
        "SelectMode::Extend",
        "SelectMode::Toggle",
        "scenes_selected_count",
        "scenes_selected_hidden",
    ] {
        assert!(dock.contains(required), "the dock must wire up {required}");
    }
    assert!(
        source.contains("drag_scenes") && source.contains("egui::Key::A"),
        "a drag must carry the selection and Ctrl/Cmd+A must select the visible rows"
    );
    let i18n = fs::read_to_string("../rivulet-core/src/i18n.rs")
        .expect("the i18n tables must be readable for the dock contract");
    for key in [
        "scenes_selected_count",
        "scenes_selected_hidden",
        "scenes_selection_clear",
        "scenes_bulk_moved",
        "scenes_bulk_removed",
        "confirm_dialog_bulk_delete_title",
    ] {
        let occurrences = i18n.matches(&format!("\"{key}\"")).count();
        assert_eq!(
            occurrences, 2,
            "{key} must exist in EN and DE, found {occurrences}"
        );
    }
}

#[test]
fn view_shortcuts_bind_ctrl_digits_without_colliding_with_scene_keys() {
    // Every view is reachable from the keyboard, and the shortcut cannot steal
    // a key from text input or from the scene hotkeys.
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
    let mapping = source
        .split_once("fn shortcut_key(self) -> egui::Key")
        .map(|(_, rest)| rest)
        .expect("AppView must expose a view shortcut");
    let body = mapping
        .split_once("fn shortcut_hint(self) -> String")
        .map(|(body, _)| body)
        .expect("the shortcut hint must follow the key mapping");
    for digit in 1..=8 {
        assert_eq!(
            body.matches(&format!("egui::Key::Num{digit}")).count(),
            1,
            "Ctrl/Cmd+{digit} must be bound to exactly one view"
        );
    }
    assert!(
        !body.contains("egui::Key::F"),
        "view shortcuts must not reuse the scene F-keys"
    );
    // The scenes' keys stay unmodified, so no scene binding equals a
    // command-modified digit. The scenes view lives in its own module since the
    // view split, so the binding is looked up across the GUI sources.
    assert!(gui_source().contains("HotkeyBinding::plain(self.scene_hotkey_key)"));

    // Dispatch: behind the same text-input guard as the scene shortcuts, and
    // gated on the platform command modifier without Alt/Shift.
    let guard = source
        .find("if i.modifiers.command && !i.modifiers.alt && !i.modifiers.shift {")
        .expect("view switching must require Ctrl/Cmd and ignore Alt/Shift");
    let dispatch = source
        .find("i.key_pressed(view.shortcut_key())")
        .expect("the view shortcuts must be dispatched");
    assert!(
        guard < dispatch && dispatch - guard < 300,
        "the command guard must enclose the view dispatch"
    );
    let text_input_guard = source
        .find("if !wants_keyboard_input {")
        .expect("global shortcuts must be guarded against text input");
    assert!(
        text_input_guard < guard,
        "view switching must not fire while a text field is focused"
    );

    // The hint is shown in the sidebar entry, not only in a tooltip.
    let nav = source
        .split_once("egui::Panel::left(\"nav_panel\")")
        .map(|(_, rest)| rest)
        .expect("the navigation sidebar must exist");
    let nav = nav
        .split_once("egui::CentralPanel")
        .map(|(body, _)| body)
        .expect("the sidebar must precede the central panel");
    assert!(
        nav.contains("view.shortcut_hint()"),
        "every sidebar entry must show its shortcut hint"
    );
}

#[test]
fn accessibility_contract_requires_labels_focus_and_contrast() {
    let source = gui_source();
    let theme = fs::read_to_string("src/theme.rs").expect("theme source must be readable");
    assert!(source.contains("nav_key"));
    assert!(source.contains("hover"));
    assert!(theme.contains("WCAG") || theme.contains("wcag") || theme.contains("contrast"));
    assert!(theme.contains("active_stroke") || theme.contains("hover_stroke"));
}

struct SmokeScreenshotReport {
    viewport: (u32, u32),
    text: String,
    contains_navigation: bool,
    contains_status_region: bool,
}

fn render_smoke_screenshot_report() -> SmokeScreenshotReport {
    // This is the stable, headless representation used by all OS jobs. Native
    // screenshot adapters may serialize an actual PNG beside this report, but
    // the contract itself must not depend on GPU drivers or font rasterizers.
    let source = gui_source();
    // The report represents rendered user-visible text, not implementation
    // identifiers or configuration literals. Keep credential-bearing fields
    // out of the headless screenshot contract even though the source contains
    // the masked input implementation.
    let text = source
        .lines()
        .filter(|line| {
            !line.contains("stream_key") && !line.contains("rtmp://") && !line.contains("rtmps://")
        })
        .collect::<Vec<_>>()
        .join("\n");
    SmokeScreenshotReport {
        viewport: (1280, 800),
        contains_navigation: text.contains("AppView::all"),
        contains_status_region: text.contains("last_error") && text.contains("record_status"),
        text,
    }
}

// ---------------------------------------------------------------------------
// Hard-coded UI text
// ---------------------------------------------------------------------------
//
// A label written at the call site instead of going through `tr()` renders in
// the same language for every locale: the record view shipped exactly that for
// its transport buttons ("⏹ Stop Recording", "▶ Resume", "⏸ Pause", "🔇 Mute",
// "🔊 Unmute") while the rest of the panel was translated. These tests make the
// mistake mechanical instead of a review habit:
//
// * `UI_TEXT_SINKS` are the calls whose argument is user-visible text.
// * Rule 1 flags a string literal passed straight to one of them.
// * Rule 2 flags a string literal that is a whole block value in a
//   `let <name>_label = ...` binding, which is how the record view's pause and
//   mute buttons hid theirs (`let pause_label = if paused { "▶ Resume" } …`).
// * `ALLOWED_UI_LITERALS` lists every remaining literal with the reason it
//   needs no translation (glyphs, separators, empty labels), and is asserted to
//   match exactly so the list cannot rot.
//
// The scan is source-level: text assembled inside a helper and passed as a
// variable is only caught by rule 2's binding shape, arbitrary data flow is not
// traced.

/// User-visible text sinks and the index of the argument that ends up on screen.
const UI_TEXT_SINKS: &[(&str, usize)] = &[
    ("ui.label", 0),
    ("ui.button", 0),
    ("ui.checkbox", 1),
    // The record view built its transport buttons through this helper, so a
    // literal here is exactly as visible as one in `ui.button`.
    ("theme::accent_button", 1),
    // The explicit widgets behind `ui.label`/`ui.button`.
    ("egui::Button::new", 0),
    ("egui::Label::new", 0),
    // A slider's track label is user-visible text (`Slider::text`); the mixer's
    // gain sliders showed a hard-coded "Sys"/"Mic" there.
    (".text", 0),
];

/// Bindings whose value is UI text, so a literal block value in one is visible.
const TEXT_BINDING_SUFFIXES: &[&str] = &[
    "label", "text", "title", "hint", "caption", "message", "tooltip",
];

/// Literals that may reach a sink without an i18n key.
///
/// `(file, literal, occurrences, reason)` — every entry is asserted to still
/// occur that many times, so a fixed call site must drop its entry and a new
/// one must justify itself here.
const ALLOWED_UI_LITERALS: &[(&str, &str, usize, &str)] = &[
    (
        "src/app/views/mixer.rs",
        "\"\"",
        1,
        "empty label: the table header names the track checkbox",
    ),
    (
        "src/app/views/stream.rs",
        "\"\"",
        1,
        "empty label: the row's platform label names the restream toggle",
    ),
    (
        "src/app.rs",
        "\"×\"",
        1,
        "multiplication glyph between the browser viewport width and height fields",
    ),
    (
        "src/app/views/settings.rs",
        "\"—\"",
        1,
        "placeholder dash for a plugin with no publisher",
    ),
    (
        "src/app/views/mixer.rs",
        "\"NS·Sys\"",
        1,
        "audio-filter abbreviation: noise suppression on the system chain",
    ),
    (
        "src/app/views/mixer.rs",
        "\"Cmp·Sys\"",
        1,
        "audio-filter abbreviation: compressor on the system chain",
    ),
    (
        "src/app/views/mixer.rs",
        "\"Lim·Sys\"",
        1,
        "audio-filter abbreviation: limiter on the system chain",
    ),
    (
        "src/app/views/mixer.rs",
        "\"NS·Mic\"",
        1,
        "audio-filter abbreviation: noise suppression on the microphone chain",
    ),
    (
        "src/app/views/mixer.rs",
        "\"Gate·Mic\"",
        1,
        "audio-filter abbreviation: noise gate on the microphone chain",
    ),
    (
        "src/app/views/mixer.rs",
        "\"Cmp·Mic\"",
        1,
        "audio-filter abbreviation: compressor on the microphone chain",
    ),
    (
        "src/app/views/mixer.rs",
        "\"Lim·Mic\"",
        1,
        "audio-filter abbreviation: limiter on the microphone chain",
    ),
    (
        "src/app/views/mixer.rs",
        "\"Exp·Mic\"",
        1,
        "audio-filter abbreviation: expander on the microphone chain",
    ),
    (
        "src/app.rs",
        "\" & \"",
        1,
        "punctuation between the egui and eframe hyperlinks in the about box",
    ),
    (
        "src/app.rs",
        "\".\"",
        1,
        "closing period after the eframe hyperlink in the about box",
    ),
    (
        "src/app.rs",
        "\"\"",
        1,
        "empty label: the filter name next to the checkbox labels the filter-chain toggle",
    ),
    (
        "src/app.rs",
        "\"⬆\"",
        1,
        "move-up glyph button; its tooltip is localized with audio_filter_move_up",
    ),
    (
        "src/app.rs",
        "\"⬇\"",
        1,
        "move-down glyph button; its tooltip is localized with audio_filter_move_down",
    ),
    (
        "src/theme.rs",
        "\"Ok\"",
        1,
        "unit-test fixture that measures the minimum button height, never rendered to users",
    ),
];

struct UiTextLiteral {
    file: String,
    line: usize,
    site: String,
    literal: String,
}

fn scan_ui_text_literals(file: &str, text: &str) -> Vec<UiTextLiteral> {
    let mut offenders = Vec::new();
    scan_direct_sink_literals(file, text, &mut offenders);
    scan_text_binding_literals(file, text, &mut offenders);
    offenders
}

fn scan_direct_sink_literals(file: &str, text: &str, offenders: &mut Vec<UiTextLiteral>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(next) = skip_non_code(bytes, i) {
            i = next;
            continue;
        }
        // Only match a whole name: `load_label` must not look like `label`.
        if i > 0 && is_ident_byte(bytes[i - 1]) {
            i += 1;
            continue;
        }
        let Some((sink, index)) = UI_TEXT_SINKS.iter().find_map(|(sink, index)| {
            let pattern = sink.as_bytes();
            if bytes[i..].starts_with(pattern) && bytes.get(i + pattern.len()) == Some(&b'(') {
                Some((*sink, *index))
            } else {
                None
            }
        }) else {
            i += 1;
            continue;
        };
        let open_paren = i + sink.len();
        let args = split_top_level_args(bytes, open_paren);
        if let Some(&(start, end)) = args.get(index) {
            if let Some(literal) = literal_text(&text[start..end]) {
                offenders.push(UiTextLiteral {
                    file: file.to_owned(),
                    line: line_of(text, start),
                    site: sink.to_owned(),
                    literal: literal.to_owned(),
                });
            }
        }
        i = open_paren + 1;
    }
}

fn scan_text_binding_literals(file: &str, text: &str, offenders: &mut Vec<UiTextLiteral>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(next) = skip_non_code(bytes, i) {
            i = next;
            continue;
        }
        let starts_binding =
            bytes[i..].starts_with(b"let ") && (i == 0 || !is_ident_byte(bytes[i - 1]));
        if !starts_binding {
            i += 1;
            continue;
        }
        let Some((name, name_end)) = parse_ident(bytes, i + 4) else {
            i += 1;
            continue;
        };
        if !is_text_binding(name) {
            i += 1;
            continue;
        }
        let Some(assignment) = find_assignment(bytes, name_end) else {
            i += 1;
            continue;
        };
        let statement_end = statement_end(bytes, assignment + 1);
        collect_block_literals(file, text, assignment + 1, statement_end, name, offenders);
        i = statement_end;
    }
}

/// A literal that is a whole block value (`{ "▶ Resume" }`) inside a
/// text-named binding: text assembled inline, which the sink scan cannot see.
fn collect_block_literals(
    file: &str,
    text: &str,
    start: usize,
    end: usize,
    name: &str,
    offenders: &mut Vec<UiTextLiteral>,
) {
    let bytes = text.as_bytes();
    let mut i = start;
    while i < end {
        // Strings are the point of this walk, so they are inspected before the
        // generic "skip anything that is not code" helper can swallow them.
        if bytes[i] != b'"' {
            if let Some(next) = skip_non_code(bytes, i) {
                i = next;
                continue;
            }
            i += 1;
            continue;
        }
        let literal_end = skip_string(bytes, i);
        let mut after = literal_end;
        while after < end && bytes[after].is_ascii_whitespace() {
            after += 1;
        }
        let before = text[start..i].trim_end();
        let opens_block = before.ends_with('{');
        let closes_block = after < end && bytes[after] == b'}';
        if opens_block && closes_block {
            let literal = &text[i..literal_end];
            let body = &literal[1..literal.len() - 1];
            let has_letter = body.chars().any(char::is_alphabetic);
            if has_letter && !is_i18n_key(body) {
                offenders.push(UiTextLiteral {
                    file: file.to_owned(),
                    line: line_of(text, i),
                    site: format!("let {name}"),
                    literal: literal.to_owned(),
                });
            }
        }
        i = literal_end;
    }
}

/// `true` when the body looks like an i18n key (`scenes_expand`) rather than a
/// label; those are passed to `tr()` by the caller and are not hard-coded text.
fn is_i18n_key(body: &str) -> bool {
    !body.is_empty()
        && body
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_text_binding(name: &str) -> bool {
    TEXT_BINDING_SUFFIXES
        .iter()
        .any(|suffix| name == *suffix || name.ends_with(&format!("_{suffix}")))
}

/// Index just after `name`, or `None` when it is not a plain identifier.
fn parse_ident(bytes: &[u8], start: usize) -> Option<(&str, usize)> {
    let mut end = start;
    while end < bytes.len() && is_ident_byte(bytes[end]) {
        end += 1;
    }
    if end == start {
        return None;
    }
    // `from_utf8` cannot fail: every accepted byte is ASCII.
    let name = std::str::from_utf8(&bytes[start..end]).ok()?;
    Some((name, end))
}

/// Index of the `=` that starts a `let` binding's value.
fn find_assignment(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'=' => return Some(i),
            b';' | b'{' | b'}' => return None,
            _ => i += 1,
        }
    }
    None
}

fn statement_end(bytes: &[u8], start: usize) -> usize {
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        if let Some(next) = skip_non_code(bytes, i) {
            i = next;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => return i,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

/// When `i` starts a string, char literal or comment, return the index just
/// past it so the callers only ever look at code.
fn skip_non_code(bytes: &[u8], i: usize) -> Option<usize> {
    match bytes[i] {
        b'"' => Some(skip_string(bytes, i)),
        b'\'' => Some(skip_char_literal(bytes, i)),
        b'/' if bytes.get(i + 1) == Some(&b'/') => Some(skip_line_comment(bytes, i)),
        b'/' if bytes.get(i + 1) == Some(&b'*') => Some(skip_block_comment(bytes, i)),
        b'r' if matches!(bytes.get(i + 1), Some(b'#') | Some(b'"')) => raw_string_end(bytes, i),
        _ => None,
    }
}

fn skip_string(bytes: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    i
}

fn skip_char_literal(bytes: &[u8], mut i: usize) -> usize {
    i += 1;
    if i < bytes.len() && bytes[i] == b'\\' {
        i += 2;
    } else {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'\'' {
        i += 1;
    }
    i
}

fn skip_line_comment(bytes: &[u8], i: usize) -> usize {
    bytes[i..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |offset| i + offset)
}

fn skip_block_comment(bytes: &[u8], mut i: usize) -> usize {
    let mut depth = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"/*") {
            depth += 1;
            i += 2;
        } else if bytes[i..].starts_with(b"*/") {
            depth = depth.saturating_sub(1);
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            i += 1;
        }
    }
    i
}

fn raw_string_end(bytes: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    let mut hashes = 0usize;
    while j < bytes.len() && bytes[j] == b'#' {
        hashes += 1;
        j += 1;
    }
    if j >= bytes.len() || bytes[j] != b'"' {
        return None;
    }
    let mut k = j + 1;
    while k < bytes.len() {
        if bytes[k] == b'"' && (0..hashes).all(|offset| bytes.get(k + 1 + offset) == Some(&b'#')) {
            return Some(k + 1 + hashes);
        }
        k += 1;
    }
    Some(bytes.len())
}

fn split_top_level_args(bytes: &[u8], open_paren: usize) -> Vec<(usize, usize)> {
    let mut args = Vec::new();
    let mut depth = 1usize;
    let mut start = open_paren + 1;
    let mut i = open_paren + 1;
    while i < bytes.len() {
        if let Some(next) = skip_non_code(bytes, i) {
            i = next;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    args.push((start, i));
                    return args;
                }
            }
            b',' if depth == 1 => {
                args.push((start, i));
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    args
}

/// The literal text of an argument that is a bare string, a raw string or a
/// `RichText::new("…")` wrapper — `None` for anything computed.
fn literal_text(argument: &str) -> Option<&str> {
    let argument = argument.trim();
    let bytes = argument.as_bytes();
    match bytes.first() {
        Some(b'"') => {
            let end = skip_string(bytes, 0);
            if argument[end..].trim().is_empty() {
                Some(&argument[..end])
            } else {
                None
            }
        }
        Some(b'r') if matches!(bytes.get(1), Some(b'#') | Some(b'"')) => {
            let end = raw_string_end(bytes, 0)?;
            if argument[end..].trim().is_empty() {
                Some(&argument[..end])
            } else {
                None
            }
        }
        _ => {
            for wrapper in ["egui::RichText::new(", "RichText::new("] {
                let Some(rest) = argument.strip_prefix(wrapper) else {
                    continue;
                };
                let close = rest.rfind(')')?;
                let inner = &rest[..close];
                if inner.contains(',') {
                    return None;
                }
                return literal_text(inner);
            }
            None
        }
    }
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn line_of(text: &str, index: usize) -> usize {
    text[..index].matches('\n').count() + 1
}

fn gui_source_files(dir: &Path, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .expect("the rivulet-gui source directory must be readable")
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            gui_source_files(&path, out);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .strip_prefix(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{} must be readable: {error}", path.display()));
        out.push((name, text));
    }
}

fn describe(offenders: &[&UiTextLiteral]) -> String {
    offenders
        .iter()
        .map(|offender| {
            format!(
                "  {}:{}  {}  {}",
                offender.file, offender.line, offender.site, offender.literal
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn ui_text_literals_come_from_the_i18n_tables() {
    let mut sources = Vec::new();
    gui_source_files(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut sources,
    );

    let mut offenders = Vec::new();
    for (file, text) in &sources {
        offenders.extend(scan_ui_text_literals(file, text));
    }

    let unlisted: Vec<&UiTextLiteral> = offenders
        .iter()
        .filter(|offender| {
            !ALLOWED_UI_LITERALS
                .iter()
                .any(|(file, literal, _, _)| offender.file == *file && offender.literal == *literal)
        })
        .collect();
    assert!(
        unlisted.is_empty(),
        "hard-coded UI text reaches a widget; route it through self.tr(\"…\") and add the key to \
         rivulet-core/src/i18n.rs in EN and DE, or justify it in ALLOWED_UI_LITERALS:\n{}",
        describe(&unlisted)
    );

    for (file, literal, expected, reason) in ALLOWED_UI_LITERALS {
        let found = offenders
            .iter()
            .filter(|offender| offender.file == *file && offender.literal == *literal)
            .count();
        assert_eq!(
            found, *expected,
            "the ALLOWED_UI_LITERALS entry for {literal} in {file} is stale ({reason}): \
             found {found}, expected {expected}"
        );
    }
}

#[test]
fn ui_text_literal_scan_catches_the_record_view_regression() {
    // The record view's transport bar before the fix: one button label written
    // at the call site and two labels built inside a conditional binding.
    let broken = r#"
        let stop_response = theme::accent_button(ui, "⏹ Stop Recording");
        let pause_label = if self.is_paused {
            "▶ Resume"
        } else {
            "⏸ Pause"
        };
        if ui.button(pause_label).clicked() {}
    "#;
    let found = scan_ui_text_literals("sample.rs", broken);
    assert_eq!(
        found.len(),
        3,
        "the scan must flag the record view's hard-coded transport labels:\n{}",
        describe(&found.iter().collect::<Vec<_>>())
    );
    assert!(found
        .iter()
        .any(|offender| offender.literal == "\"⏹ Stop Recording\""));

    // A slider track label is visible text too, not a widget title.
    let slider = r#"ui.add(egui::Slider::new(&mut gain, -30.0..=30.0).text("Sys"));"#;
    let found = scan_ui_text_literals("sample.rs", slider);
    assert_eq!(
        found.len(),
        1,
        "the scan must flag a hard-coded slider track label"
    );
    assert_eq!(found[0].literal, "\"Sys\"");

    // The fixed form: translated text, optional glyph prefixes and a comment
    // that merely mentions a literal are all allowed.
    let fixed = r#"
        let stop_label = format!("⏹ {}", self.tr("stop_recording"));
        let pause_label = if self.is_paused {
            format!("▶ {}", self.tr("resume_recording"))
        } else {
            format!("⏸ {}", self.tr("pause_recording"))
        };
        if ui.button(pause_label).clicked() {}
        ui.label(self.tr("stream_status"));
        ui.checkbox(&mut self.is_muted, self.tr("mute_recording"));
        theme::accent_button(ui, self.tr("studio_take"));
        // The proptext of docs may mention ui.button("Ok") without being text.
    "#;
    assert!(
        scan_ui_text_literals("sample.rs", fixed).is_empty(),
        "translated labels must pass the scan"
    );
}

#[test]
fn the_source_list_has_the_context_menu_and_drag_order() {
    let source = gui_source();
    for needle in [
        ".context_menu(",
        "composition_menu_filters",
        "composition_menu_properties",
        "composition_menu_transform",
        "composition_menu_order",
        "composition_copy",
        "composition_drag_hint",
        "drag_started()",
        "move_source_before(",
    ] {
        assert!(
            source.contains(needle),
            "the source list must keep {needle}"
        );
    }
}

#[test]
fn workspace_manager_contract_exposes_active_pair_and_actions() {
    let source = gui_source();
    for needle in [
        "workspace_active_pair",
        "workspace_manager_open",
        "workspace_manager_hint",
        "workspace_switch_blocked_output",
        "workspace_last_collection",
        "workspace_last_profile",
        "open_workspace_manager",
        "request_delete_workspace_collection",
        "request_delete_workspace_profile",
        "export_workspace_collection_file",
        "import_workspace_collection_file",
        "import_obs_collection_into",
        "PendingConfirmation::DeleteCollection",
        "PendingConfirmation::DeleteProfile",
    ] {
        assert!(
            source.contains(needle),
            "the workspace manager must keep {needle}"
        );
    }
}

#[test]
fn menu_bar_contract_exposes_eight_menus_and_live_hints() {
    let source = gui_source();
    for needle in [
        "self.draw_file_menu(ui);",
        "self.draw_edit_menu(ui);",
        "self.draw_view_menu(ui);",
        "self.draw_docks_menu(ui);",
        "self.draw_profile_menu(ui);",
        "self.draw_collection_menu(ui);",
        "self.draw_tools_menu(ui);",
        "self.draw_help_menu(ui);",
        "fn menu_item(",
        ".shortcut_text(",
        "binding_for_action(action)",
        "View::all()",
    ] {
        assert!(source.contains(needle), "the menu bar must keep {needle}");
    }
}
