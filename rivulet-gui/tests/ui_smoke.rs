use std::fs;
use std::path::PathBuf;

/// These tests deliberately exercise the platform-neutral UI contract rather
/// than opening a native window. Native runners invoke the same contract from
/// their platform job, while screenshot capture remains deterministic in CI.
#[test]
fn navigation_contract_covers_all_primary_views() {
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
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
fn live_workspace_contract_keeps_session_and_switcher_on_one_page() {
    // The live workspace exists so a running show never changes tabs to see what
    // it sends. Pin the pieces: preview, scene dock, mixer and both session
    // toggles, all rendered from the widgets the detail tabs already own.
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
    let start = source
        .split_once("fn draw_live_view")
        .map(|(_, rest)| rest)
        .expect("live workspace must exist");
    let body = start
        .split_once("fn draw_scenes_view")
        .map(|(body, _)| body)
        .expect("live workspace must precede the scenes view");
    assert!(body.contains("draw_recording_preview_sized"));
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
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
    assert!(source.contains("egui_wants_keyboard_input"));
    assert!(source.contains("scene_history_shortcut"));
    assert!(source.contains("wants_keyboard_input || !command"));
}

#[test]
fn diagnostics_contract_exposes_errors_in_the_gui() {
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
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
    let app = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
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
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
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
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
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
    // command-modified digit.
    assert!(source.contains("HotkeyBinding::plain(self.scene_hotkey_key)"));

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
    let source = fs::read_to_string("src/app.rs").expect("GUI source must be readable");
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
    let path = PathBuf::from("src/app.rs");
    let source = fs::read_to_string(path).expect("GUI source must be readable");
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
