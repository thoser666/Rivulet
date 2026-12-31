//! Regression tests for CI supply-chain hardening: every third-party GitHub
//! Action must be pinned to a full commit SHA (not a mutable tag or branch) so
//! a repointed ref cannot silently swap in a malicious commit.

use std::fs;
use std::path::{Path, PathBuf};

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn read(rel: &str) -> String {
    // The GUI's drawing code is split per view; a pin on the GUI surface has to
    // see all of it, not just the file that keeps the state.
    if rel == "rivulet-gui/src/app.rs" {
        return gui_source();
    }
    fs::read_to_string(repo_file(rel)).unwrap_or_else(|e| panic!("failed to read {rel}: {e}"))
}

/// The GUI sources as one text: the per-view modules first (sorted by name),
/// then `src/app.rs`. Ordering pins therefore still see the view code before
/// the shared helpers.
fn gui_source() -> String {
    let views_dir = repo_file("rivulet-gui/src/app/views");
    let mut sources = Vec::new();
    let mut views: Vec<PathBuf> = fs::read_dir(&views_dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", views_dir.display()))
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .collect();
    views.sort();
    for path in views {
        sources.push(
            fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display())),
        );
    }
    sources.push(app_rs_source());
    sources.join("\n")
}

fn app_rs_source() -> String {
    let path = repo_file("rivulet-gui/src/app.rs");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
}

const WORKFLOWS: &[&str] = &[
    "assets-tool-image.yml",
    "build-package.yml",
    "ci.yml",
    "dependabot-auto-merge.yml",
    "distribution-readiness.yml",
    "flatpak-build.yml",
    "fuzz-deep.yml",
    "nightly.yml",
    "obs-upstream.yml",
    "pat-expiry-guard.yml",
    "release.yml",
    "reproducible-build.yml",
    "ruleset-guard.yml",
    "scorecard.yml",
    "security.yml",
    "signing-e2e.yml",
    "weekly-promotion.yml",
    "wiki-translations.yml",
];

/// Every workflow file checked into `.github/workflows`, sorted.
///
/// [`WORKFLOWS`] deliberately lists *all* of them rather than the ones that
/// happened to exist when the guard was written;
/// `every_workflow_file_is_covered_by_the_pinning_guard` fails when the two
/// drift apart, so a new workflow cannot skip pinning.
fn workflow_files() -> Vec<String> {
    let dir = repo_file(".github/workflows");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", dir.display()))
        .filter_map(|entry| {
            entry
                .ok()
                .map(|e| e.file_name().to_string_lossy().into_owned())
        })
        .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
        .collect();
    names.sort();
    names
}

/// The reviewed pins. `(action@sha, human-readable version)` — the version
/// comment documents which upstream release the SHA corresponds to. Keeping the
/// exact SHA asserted here forces a deliberate, reviewed test change whenever
/// someone updates a pin.
const PINNED_ACTIONS: &[(&str, &str)] = &[
    (
        "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "v7.0.1",
    ),
    (
        "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9",
        "v7.0.2",
    ),
    (
        "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333",
        "v8.0.2",
    ),
    (
        "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
        "v6.1.0",
    ),
    (
        "dtolnay/rust-toolchain@89b12181fb390509a0842a86cc55eeb8eb928c1d",
        "stable",
    ),
    (
        "softprops/action-gh-release@4b16ca36ffa01f3b44351ceb81325d21f48602d5",
        "v3.1.1",
    ),
    (
        "github/codeql-action/init@536ab0cf61cdc964bbc218ac93b5274e7c297b2c",
        "v4.39.7",
    ),
    (
        "github/codeql-action/autobuild@536ab0cf61cdc964bbc218ac93b5274e7c297b2c",
        "v4.39.7",
    ),
    (
        "github/codeql-action/analyze@536ab0cf61cdc964bbc218ac93b5274e7c297b2c",
        "v4.39.7",
    ),
    (
        "github/codeql-action/upload-sarif@536ab0cf61cdc964bbc218ac93b5274e7c297b2c",
        "v4.39.7",
    ),
    (
        "actions/dependency-review-action@bbc44d14a204704ccc493733616cd1e93a0321ec",
        "v5.0.1",
    ),
    (
        "actions-rust-lang/audit@72c09e02f132669d52284a3323acdb503cfc1a24",
        "v1.2.7",
    ),
    (
        "EmbarkStudios/cargo-deny-action@bb119f768ea239e765aeaef5769558d4f21213aa",
        "v2.1.5",
    ),
    (
        "ossf/scorecard-action@23f22cd43608bae7a1f1fa2603d7314dee9538a5",
        "v2.6.0",
    ),
];

fn is_full_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[test]
fn wiki_policy_and_user_guide_are_linked() {
    let readme = read("README.md");
    let policy = read("docs/wiki-content-policy.md");
    assert!(readme.contains("github.com/thoser666/Rivulet/wiki"));
    assert!(readme.contains("docs/wiki-content-policy.md"));
    for required in [
        "## Zweck des Wikis",
        "## Was im Repository bleiben muss",
        "## Pflege-Regeln",
        "## Aktivierung und initiale Einrichtung",
        "Definition of Done",
        "docs/user-guide.md",
    ] {
        assert!(
            policy.contains(required),
            "wiki policy must contain {required}"
        );
    }
}

#[test]
fn streamdeck_compat_surface_is_pinned_to_obs_websocket_v5() {
    // The ecosystem's Stream Deck OBS plugins (obs-websocket-js based,
    // e.g. "OBS Tools", Bitfocus Companion, Touch Portal) speak obs-websocket
    // v5 with the exact wire names below. This guard keeps the server's
    // vocabulary, version payload, and compat CI test from drifting.
    let protocol = read("rivulet-obs-websocket/src/protocol.rs");
    for name in [
        "\"GetVersion\"",
        "\"GetSceneList\"",
        "\"SetCurrentProgramScene\"",
        "\"GetInputList\"",
        "\"GetRecordStatus\"",
        "\"StartRecord\"",
        "\"StopRecord\"",
        "\"ToggleRecord\"",
        "\"PauseRecord\"",
        "\"UnpauseRecord\"",
        "\"GetStreamStatus\"",
        "\"StartStream\"",
        "\"StopStream\"",
        "\"ToggleStream\"",
        "\"ToggleInputMute\"",
        "\"GetReplayBufferStatus\"",
        "\"StartReplayBuffer\"",
        "\"StopReplayBuffer\"",
        "\"ToggleReplayBuffer\"",
        "\"SaveReplayBuffer\"",
        "\"GetStudioModeEnabled\"",
        "\"SetStudioModeEnabled\"",
    ] {
        assert!(
            protocol.contains(name),
            "protocol.rs must support the v5 request {name}"
        );
    }
    // v4 spellings must stay absent from the request table.
    for legacy in [
        "StartRecording",
        "StopRecording",
        "ToggleRecording",
        "StartStreaming",
        "StopStreaming",
        "ToggleStreaming",
    ] {
        assert!(
            !protocol.contains(&format!("\"{legacy}\"")),
            "protocol.rs must not advertise the v4 wire name {legacy}"
        );
    }
    // The compat test exists and pins the plugin-facing contract.
    let compat = read("rivulet-obs-websocket/tests/streamdeck_compat.rs");
    assert!(compat.contains("get_version_advertises_the_v5_action_set_plugins_bind"));
    assert!(compat.contains("full_deck_action_set_round_trips_with_events"));
    assert!(compat.contains("replay_buffer_action_set_round_trips"));
    assert!(compat.contains("studio_mode_action_set_round_trips"));
    assert!(compat.contains("v4_wire_names_are_rejected_as_unknown"));
    assert!(compat.contains("obsWebSocketVersion"));
    assert!(compat.contains("availableRequests"));
    // Hello/GetVersion must keep the version fields plugins gate on.
    let server = read("rivulet-obs-websocket/src/server.rs");
    assert!(server.contains("\"obsWebSocketVersion\": \"5.0.0\""));
    assert!(server.contains("\"rpcVersion\": protocol::RPC_VERSION"));
    assert!(server.contains("ToggleInputMute"));
    // Mute and the replay/studio extension round-trip through the backend
    // and the GUI state.
    let backend = read("rivulet-obs-websocket/src/backend.rs");
    assert!(backend.contains("InputMuteStateChanged"));
    assert!(backend.contains("ToggleMute"));
    assert!(backend.contains("pub muted: bool"));
    assert!(backend.contains("ReplayBufferStateChanged"));
    assert!(backend.contains("ReplayBufferSaved"));
    assert!(backend.contains("StudioModeStateChanged"));
    let app = read("rivulet-gui/src/app.rs");
    assert!(app.contains("ObsCommand::PauseRecording"));
    assert!(app.contains("ObsCommand::UnpauseRecording"));
    assert!(app.contains("ObsCommand::ToggleMute"));
    assert!(app.contains("InputMuteStateChanged"));
    assert!(app.contains("ObsCommand::SaveReplayBufferTo"));
    assert!(app.contains("ObsCommand::SetStudioMode"));
    assert!(app.contains("fn save_replay_to"));
    // Docs advertise the v5 surface (the Stream Deck section).
    let docs = read("docs/obs-websocket.md");
    assert!(docs.contains("`StartRecord`"));
    assert!(docs.contains("`ToggleInputMute`"));
    assert!(docs.contains("`SaveReplayBuffer`"));
    assert!(docs.contains("`SetStudioModeEnabled`"));
    assert!(docs.contains("tests/streamdeck_compat.rs"));
}

#[test]
fn user_guide_is_linked_and_covers_core_workflows() {
    let readme = read("README.md");
    let guide = read("docs/user-guide.md");
    assert!(readme.contains("docs/user-guide.md"));
    for required in [
        "## 3. Eine Aufnahme erstellen",
        "## 5. Szenen und Quellen",
        "## 6. Live-Vorschau",
        "## 7. Streaming einrichten",
        "## 9. Updates",
        "## 10. Logs und Fehler melden",
        "Waiting",
        "Fallback",
        "3010",
    ] {
        assert!(guide.contains(required), "user guide must cover {required}");
    }
}

/// M7 closeout (milestone "Automation & Determinism"): all seven workstream
/// issues #186–#192 are closed and merged, so the roadmap, the spec and the
/// quality gate have to agree with that and link the completion report.
///
/// The stale-status assertions are the point of this guard. While every M7
/// issue was already closed, `docs/m7-automation.md` still said "Planned",
/// the quality gate still said "**Status: Planned**" with #192 "open", and
/// the README roadmap row still said "In progress" — a reader would conclude
/// the milestone had not started. A completion report alone would not have
/// fixed that; these assertions keep it fixed.
#[test]
fn m7_completion_report_is_linked_and_records_follow_ups() {
    let readme = read("README.md");
    let gates = read("docs/milestone-quality-gates.md");
    let spec = read("docs/m7-automation.md");
    let report = read("docs/m7-automation-completion-report.md");

    // The report must be reachable from every surface that states M7 status.
    for (name, doc) in [
        ("README.md", &readme),
        ("docs/milestone-quality-gates.md", &gates),
        ("docs/m7-automation.md", &spec),
    ] {
        assert!(
            doc.contains("docs/m7-automation-completion-report.md"),
            "{name} must link the M7 completion report"
        );
    }

    for required in [
        "## Summary",
        "## Findings and explicit follow-ups",
        "## Decision",
        "CONDITIONAL PASS",
        "F-M7-001",
        "F-M7-002",
        "#288",
        "#289",
    ] {
        assert!(
            report.contains(required),
            "M7 completion report must contain {required}"
        );
    }

    // Every workstream issue must appear in the delivery evidence, so a
    // "complete" verdict cannot silently skip a workstream.
    for issue in ["#186", "#187", "#188", "#189", "#190", "#191", "#192"] {
        assert!(
            report.contains(issue),
            "M7 completion report must record workstream issue {issue}"
        );
    }

    // A follow-up only counts as *assigned* if its own table row names a
    // tracking issue — a mention in prose is not an assignment.
    for finding in ["F-M7-001", "F-M7-002"] {
        let row = report
            .lines()
            .find(|line| line.starts_with(&format!("| {finding} ")))
            .unwrap_or_else(|| panic!("{finding} must be a row in the findings table"));
        assert!(
            row.contains("/issues/"),
            "{finding} must name a tracking issue in its findings row: {row}"
        );
    }

    // The verdict has to be the honest one. An unconditional pass next to two
    // assigned follow-ups is the failure mode this milestone is prone to.
    assert!(
        report.contains("- [x] Conditional pass"),
        "the M7 report must record the conditional-pass decision"
    );
    assert!(
        !report.contains("- [x] M7 gate passed without conditions."),
        "M7 must not claim an unconditional pass while follow-ups are assigned"
    );

    // Scope the two roadmap sections by ASCII anchors so the assertions below
    // cannot be satisfied (or broken) by an unrelated part of the file.
    let m7_gate_section = gates
        .split("### M7: Automation and Determinism")
        .nth(1)
        .and_then(|rest| rest.split("### M8:").next())
        .unwrap_or_default();
    assert!(
        !m7_gate_section.is_empty(),
        "the quality gate must still have an M7 section"
    );
    let readme_m7_section = readme
        .split("Automation & Determinism (\"Render-First\")")
        .nth(1)
        .and_then(|rest| rest.split("Embeddable Engine & API").next())
        .unwrap_or_default();
    assert!(
        !readme_m7_section.is_empty(),
        "the README must still have an M7 section"
    );

    // Spec: the status header drives "which issue do I start with", so it must
    // not point at a next step that is already merged.
    let spec_header = spec.split("## Problem").next().unwrap_or_default();
    assert!(
        !spec_header.contains("Planned"),
        "the M7 spec status header must not claim Planned while #186–#192 are closed"
    );
    assert!(
        !spec.contains("- [ ]"),
        "no M7 acceptance criterion may stay unchecked while the milestone is shipped"
    );

    // Quality gate: a Complete status, and no workstream may drop out of the
    // per-workstream evidence list.
    assert!(
        m7_gate_section.contains("Status: Complete"),
        "the M7 quality gate must state a Complete status"
    );
    assert!(
        !m7_gate_section.contains("**Status: Planned**"),
        "the M7 quality gate must not stay Planned"
    );
    for issue in ["#186", "#187", "#188", "#189", "#190", "#191", "#192"] {
        assert!(
            m7_gate_section.contains(issue),
            "the M7 quality gate must keep the per-workstream note for {issue}"
        );
    }

    // Roadmap: 7/7 checked, a real status line, no "In progress" row, and the
    // OBS parity table must not advertise copy/paste as open after #192.
    assert!(
        readme_m7_section.contains("**Status: Complete"),
        "the README M7 section must state a Complete status"
    );
    assert!(
        !readme_m7_section.contains("**Status: Planned"),
        "the README M7 section must not claim Planned while #186–#192 are closed"
    );
    assert!(
        !readme_m7_section.contains("- [ ]"),
        "every M7 roadmap checkbox must be checked while the milestone is shipped"
    );
    assert!(
        !readme.contains("In progress (CLI MVP shipped"),
        "the README milestone table must not keep the M7 row at 'In progress'"
    );
    assert!(
        !readme.contains("| Scene-item copy/paste (API) | Open (M7"),
        "the OBS parity table must not keep copy/paste open after #192 shipped"
    );
}

#[test]
fn m3_completion_report_is_linked_and_records_follow_ups() {
    let readme = read("README.md");
    let report = read("docs/m3-streaming-completion-report.md");
    assert!(readme.contains("docs/m3-streaming-completion-report.md"));
    for required in [
        "## Summary",
        "## Findings and explicit follow-ups",
        "## Decision",
        "CONDITIONAL PASS",
        "F-M3-001",
        "F-M3-002",
        "F-M3-006",
        "#70",
        "#77",
    ] {
        assert!(
            report.contains(required),
            "M3 completion report must contain {required}"
        );
    }
}

#[test]
fn m6_completion_report_is_linked_and_records_follow_ups() {
    let readme = read("README.md");
    let gates = read("docs/milestone-quality-gates.md");
    let report = read("docs/m6-creator-toolkit-completion-report.md");
    assert!(readme.contains("docs/m6-creator-toolkit-completion-report.md"));
    assert!(gates.contains("docs/m6-creator-toolkit-completion-report.md"));
    for required in [
        "## Summary",
        "## Findings and explicit follow-ups",
        "## Decision",
        "CONDITIONAL PASS",
        "F-M6-001",
        "F-M6-002",
        "#154",
        "#182",
        "#183",
    ] {
        assert!(
            report.contains(required),
            "M6 completion report must contain {required}"
        );
    }
}

/// Consolidates the three M5 feature pins (issue #231 phase 3, was
/// m5_platform_parity_evidence_is_linked_and_pinned,
/// m5_source_delete_hotkey_is_wired_and_pinned and
/// m5_telemetry_opt_in_is_privacy_safe_and_pinned): the platform-parity
/// evidence, the delete-source hotkey and the opt-in telemetry privacy
/// contract. The alerts-ingest pin stays as its own test.
#[test]
fn m5_surfaces_are_pinned() {
    // M5 gate (docs/milestone-quality-gates.md): platform parity requires a
    // platform feature matrix as exit evidence, and the OBS compatibility mode
    // must be explicitly marked as a compatibility/risk boundary. Pinning the
    // markers here fails CI if either document loses its evidence or the
    // README/gate links drift away.
    let readme = read("README.md");
    let gates = read("docs/milestone-quality-gates.md");
    let matrix = read("docs/platform-feature-matrix.md");
    let obs = read("docs/obs-websocket.md");
    let gui = read("rivulet-gui/src/app.rs");
    assert!(readme.contains("docs/platform-feature-matrix.md"));
    assert!(gates.contains("platform-feature-matrix.md"));
    for required in [
        "Platform feature matrix (M5 exit evidence)",
        "Windows",
        "Linux",
        "macOS",
        "## Explicit platform limitations (summary)",
        "docs/milestone-quality-gates.md",
    ] {
        assert!(matrix.contains(required), "matrix must contain {required}");
    }
    assert!(
        obs.contains("## Compatibility / risk boundary (M5 gate)"),
        "OBS doc must carry the compatibility/risk boundary marker"
    );
    for required in [
        "**not** an OBS Studio",
        "127.0.0.1",
        "UnknownRequestType",
        "Authentication is optional",
    ] {
        assert!(obs.contains(required), "OBS doc must contain {required}");
    }

    // M5 roadmap "Source delete hotkey" (OBS 32.2 parity): the action must
    // live in the hotkey registry, be rebindable in the Hotkeys settings, stay
    // honest about scope (destructive, deliberately app-local) and be pinned
    // across the README, the roadmap, the hotkey docs and the GUI wiring so a
    // silent regression fails CI instead of drifting.
    let roadmap = read("docs/obs-vision-roadmap.md");
    let hotkeys_docs = read("docs/hotkeys.md");
    assert!(
        readme.contains("- [x] **Source delete hotkey**"),
        "M5 README bullet must be checked"
    );
    assert!(
        readme.contains("delete_source"),
        "README must document the delete_source action name"
    );
    assert!(
        roadmap.contains("Source delete hotkey"),
        "roadmap must keep the Source delete hotkey row"
    );
    assert!(
        roadmap.contains("**Done** — "),
        "roadmap row must be marked done"
    );
    assert!(
        hotkeys_docs.contains("| `delete_source`"),
        "hotkeys doc must list the delete_source action"
    );
    assert!(
        hotkeys_docs.contains("destructive") && hotkeys_docs.contains("in-app only"),
        "hotkeys doc must document the app-local destructive scope"
    );
    assert!(
        gui.contains("\"delete_source\" => self.delete_source = binding,"),
        "GUI hotkey registry must expose delete_source for rebinding"
    );
    assert!(
        gui.contains("self.delete_selected_composition_source()"),
        "GUI must wire the delete dispatch"
    );
    assert!(
        gui.contains("\"record\", \"pause\", \"mute\", \"save_replay\", \"delete_source\"]"),
        "Hotkeys settings must list delete_source for rebinding"
    );
    assert!(
        gui.contains("is deliberately NOT registered here"),
        "delete_source must stay absent from the OS-global binding list"
    );

    // M5 roadmap "Telemetry (opt-in, privacy-friendly)": the toggle must stay
    // off by default, the event model must stay free of free-form text, the
    // shipped build must wire no transport, and all of it must be pinned
    // across the README, the telemetry doc, the security policy and the GUI
    // wiring so a silent privacy regression fails CI instead of drifting.
    let telemetry_docs = read("docs/telemetry.md");
    let security = read("docs/security.md");
    let core = read("rivulet-core/src/telemetry.rs");
    let changelog = read("CHANGELOG.md");
    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        readme.contains("- [x] **Telemetry (opt-in, privacy-friendly)**"),
        "M5 README bullet must be checked"
    );
    assert!(
        readme.contains("docs/telemetry.md"),
        "README must link the telemetry doc"
    );
    for required in [
        "Off by default",
        "No free-form text",
        "Nothing leaves the device",
        "TelemetryReporter",
        "platform_code",
        "ci_pinning guard",
    ] {
        assert!(
            telemetry_docs.contains(required),
            "docs/telemetry.md must contain {required}"
        );
    }
    assert!(
        security.contains("### Telemetry policy"),
        "security policy must carry a telemetry section"
    );
    assert!(
        security.contains("ships wires **no transport sink**")
            || security.contains("no transport sink"),
        "security policy must document that the shipped build transmits nothing"
    );
    for required in [
        "telemetry_enabled",
        "apply_telemetry_policy",
        "complete_recording_session_telemetry",
        "switch_active_scene",
        "switch_scene_back",
        "apply_chat_state",
        "classify_record_error",
    ] {
        assert!(gui.contains(required), "GUI must wire {required}");
    }
    for required in [
        "TelemetryReporter",
        "set_enabled",
        "TelemetrySink",
        "platform_code",
    ] {
        assert!(
            core.contains(required),
            "telemetry module must define {required}"
        );
    }
    assert!(
        changelog.contains("feat(telemetry)"),
        "CHANGELOG must document the telemetry feature"
    );
}

#[test]
fn m5_alerts_ingest_is_native_localized_and_pinned() {
    // M5 roadmap "Alerts (follows/subs/donations)": event ingestion is a
    // local, provider-neutral contract mapped to localized chat-dock entries.
    // The shipped build wires a bounded LOOPBACK webhook receiver (Streamlabs
    // + Twitch EventSub with HMAC verification) and a native OUTBOUND EventSub
    // WebSocket transport (wss://, forwarder-free for Twitch); public HTTPS
    // webhook delivery still needs a forwarder/terminator, and the honest
    // scope, queue, parsers, signature checks and both transports must stay
    // pinned across README, roadmap, docs and wiring.
    let readme = read("README.md");
    let roadmap = read("docs/obs-vision-roadmap.md");
    let alerts_docs = read("docs/alerts-ingest.md");
    let core = read("rivulet-core/src/alerts_ingest.rs");
    let webhook = read("rivulet-core/src/alerts_webhook.rs");
    let eventsub = read("rivulet-core/src/alerts_eventsub.rs");
    let gui = read("rivulet-gui/src/app.rs");
    let changelog = read("CHANGELOG.md");
    assert!(
        readme.contains("docs/alerts-ingest.md"),
        "README must link the alerts-ingest doc"
    );
    assert!(
        readme.contains("ingest") && readme.contains("chat dock"),
        "README feature row must state native chat-dock ingestion"
    );
    assert!(
        roadmap.contains("| Alerts (follows/subs/donations) |") && roadmap.contains("**Done**"),
        "roadmap Alerts row must be marked Done"
    );
    for required in [
        "Honest scope",
        "loopback",
        "127.0.0.1",
        "EventSub",
        "HMAC-SHA-256",
        "bounded",
        "Streamlabs",
        "ci_pinning guard",
        "WebSocket",
        "wss://eventsub.wss.twitch.tv/ws",
        "forwarder-free",
        "rustls",
    ] {
        assert!(
            alerts_docs.contains(required),
            "docs/alerts-ingest.md must contain {required}"
        );
    }
    for required in [
        "AlertIngest",
        "AlertKind",
        "verify_twitch_eventsub_signature",
        "parse_streamlabs_webhook",
    ] {
        assert!(
            core.contains(required),
            "alerts_ingest module must define {required}"
        );
    }
    for required in [
        "AlertsReceiver",
        "AlertsReceiverConfig",
        "DEFAULT_ALERTS_RECEIVER_PORT",
        "handle_webhook",
    ] {
        assert!(
            webhook.contains(required),
            "alerts_webhook module must define {required}"
        );
    }
    for required in [
        "EventsubReceiver",
        "EventsubWsConfig",
        "EventsubWsError",
        "EventsubWsMessage",
        "parse_eventsub_ws_message",
        "build_subscription_body",
        "DEFAULT_EVENTSUB_WS_ENDPOINT",
        "session_welcome",
        "session_reconnect",
        "rustls-tls-native-roots",
    ] {
        assert!(
            eventsub.contains(required),
            "alerts_eventsub module must define {required}"
        )
    }
    // Shared-session semantics: the raid subscription must stay directional
    // (Twitch rejects a plain broadcaster_user_id for channel.raid), and the
    // per-channel alert isolation (no session-lifecycle subscriptions) must
    // be documented.
    assert!(
        eventsub.contains("subscription_type != \"channel.raid\"")
            && eventsub.contains("from_broadcaster_user_id")
            && eventsub.contains("to_broadcaster_user_id"),
        "channel.raid subscriptions must use the directional from_/to_broadcaster_user_id conditions"
    );
    // Raid direction is user-configurable (out/in/both): the enum must
    // serialize for persistence, the worker config must carry it, and the
    // GUI must offer the choice with the worker restarting on change.
    assert!(
        eventsub.contains("pub enum RaidAlertDirection")
            && eventsub.contains("pub raid_direction: RaidAlertDirection")
            && eventsub.contains("build_subscription_body_with_direction"),
        "the raid direction must be a config field driving the subscription bodies"
    );
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        app.contains("alerts_raid_direction")
            && app.contains("fn raid_direction_label")
            && app.contains("alert_raid_direction_out"),
        "the GUI must expose the raid direction choice with localized labels"
    );
    // The raid-direction label keys are pinned in the shared feature-i18n
    // parity test at the end of this file.
    let alerts_docs = read("docs/alerts-ingest.md");
    assert!(
        alerts_docs.contains("RaidAlertDirection") || alerts_docs.contains("direction"),
        "alerts docs must describe the raid direction setting"
    );
    assert!(
        alerts_docs.contains("Shared Chat sessions")
            && alerts_docs.contains("channel.shared_chat.begin"),
        "alerts docs must describe shared-session alert semantics"
    );
    for required in [
        "alert_ingest: rivulet_core::AlertIngest",
        "alert_ingest_enabled",
        "alerts_receiver_enabled",
        "alerts_twitch_secret",
        "rivulet_core::AlertsReceiver",
        "alerts_eventsub_enabled",
        "alerts_eventsub_token",
        "rivulet_core::EventsubReceiver",
        "fn queue_alert_preview",
        "fn alert_event_to_chat_message",
        "fn apply_alerts_receiver",
        "fn apply_alerts_eventsub",
        // Dedicated combined alerts dock (same ingestion, own bounded list).
        "fn draw_alerts_dock",
        "fn clear_alert_events",
        "const MAX_ALERT_EVENTS: usize = 200;",
        // Per-source rate limiting: every drain site must be source-tagged
        // (one spamming platform must not starve the others' lanes), the
        // suppression line must render, and the chat-worker drain must go
        // through the platform-tagged accessor.
        "push_from(rivulet_core::AlertSource::StreamlabsWebhook, event)",
        "push_from(rivulet_core::AlertSource::TwitchEventSub, event)",
        "push_from(rivulet_core::AlertSource::LocalPreview, event)",
        "AlertSource::Kick",
        "AlertSource::YouTube",
        "fn alert_suppression_to_chat_message",
        "multi.alert_receivers_by_platform()",
    ] {
        assert!(gui.contains(required), "GUI must wire {required}");
    }
    let core = read("rivulet-core/src/alerts_ingest.rs");
    for required in [
        "pub enum AlertSource",
        "pub fn push_from",
        "pub fn drain_with_sources",
        "pub struct AlertSuppressionNotice",
        "ALERT_SOURCE_WINDOW_CAPACITY: usize = 24",
        "ALERT_SOURCE_WINDOW_SECONDS: u64 = 10",
    ] {
        assert!(
            core.contains(required),
            "alerts_ingest must define {required}"
        );
    }
    assert!(
        changelog.contains("feat(alerts)"),
        "CHANGELOG must document the alerts feature"
    );
}

/// Consolidates the four M6.9 pins (issue #231 phase 3, was
/// m69_interim_backlog_is_pinned_in_readme, m69_scene_compositing_api_is_pinned,
/// m69_device_picker_api_is_pinned and m69_browser_backend_reference_is_pinned):
/// the README backlog row plus the scene compositing, device picker and
/// browser backend surfaces.
#[test]
fn m69_surfaces_are_pinned() {
    // M6.9 is an interim backlog milestone for post-M6 follow-up work that
    // belongs in neither M7 nor M8. The README milestone row and the roadmap
    // section must stay in sync with the GitHub milestone and keep its issue
    // scope visible; a lost interim milestone or silently dropped item fails
    // CI.
    let readme = read("README.md");
    assert!(readme.contains("M6.9 – Scene & Stream Polish"));
    assert!(readme.contains("milestones%2F13"));
    assert!(readme.contains("#214"));
    assert!(readme.contains("#215"));
    assert!(readme.contains("#216"));
    assert!(readme.contains("#217"));

    // Issue #217: the scene snapshot compositor must keep its native-frame
    // path stable. A renamed/removed public construction entrypoint for real
    // source frames, the attach hook, or the RGBA renderer fails CI.
    let core_lib = read("rivulet-core/src/lib.rs");
    let snapshot = read("rivulet-core/src/scene_snapshot.rs");
    for required in [
        "pub struct SnapshotFrame",
        "pub fn attach_frames",
        "pub fn render_rgba",
        "fn clamp_frame_to_crop",
    ] {
        assert!(
            snapshot.contains(required),
            "scene compositing must define {required}"
        );
    }
    assert!(core_lib.contains("SnapshotFrame"));

    // Issue #216: the scene device picker needs a persisted per-source device
    // id plus a GUI picker for capture kinds. Dropping the core field,
    // the picker-capable kinds check, or the GUI helpers fails CI.
    let source_core = read("rivulet-core/src/source.rs");
    let gui = read("rivulet-gui/src/app.rs");
    let mut asserts: Vec<(String, bool)> = Vec::new();
    for (label, haystack) in [
        ("pub device_id: String", source_core.as_str()),
        ("with_device_id", source_core.as_str()),
        ("supports_device_picker", source_core.as_str()),
        ("draw_scene_device_picker", gui.as_str()),
        ("scene_device_entries", gui.as_str()),
        ("scene_device_id_for", gui.as_str()),
        ("selected_scene_device_idx", gui.as_str()),
    ] {
        asserts.push((label.to_string(), haystack.contains(label)));
    }
    for (label, found) in &asserts {
        assert!(found, "device picker must define {label}");
    }

    // Issue #215 slice: the testable BrowserSourceBackend reference must stay
    // public and importable before a native wry adapter lands. Losing the
    // synthetic backend or its priming helper fails CI.
    let core_lib = read("rivulet-core/src/lib.rs");
    let browser = read("rivulet-core/src/browser_source.rs");
    for required in [
        "SyntheticBrowserBackend",
        "prime_browser_backend",
        "BrowserSourceBackend",
        "pub trait BrowserSourceBackend",
        "stable_contents_color",
    ] {
        assert!(
            browser.contains(required),
            "browser backend slice must define {required}"
        );
    }
    assert!(core_lib.contains("SyntheticBrowserBackend"));
    assert!(core_lib.contains("prime_browser_backend"));

    // The GUI binary imports WebView2Loader.dll via the wry adapter; the
    // build script must keep colocating it with the executable (Windows
    // never resolves import DLLs from cargo's build-script output, so a
    // lost copy step means every dev GUI start dies silently).
    let build_script = read("rivulet-gui/build.rs");
    for required in [
        "fn copy_webview2_loader",
        "WebView2Loader.dll",
        "webview2-com-sys-",
    ] {
        assert!(
            build_script.contains(required),
            "GUI build.rs must keep the WebView2Loader colocate step: {required}"
        );
    }
}

/// Consolidates the two m6 documentation pins (issue #231 phase 3, was
/// m6_audio_routing_is_specified_in_readme_gate_and_spec and
/// m6_audio_routing_phase1_is_documented): the README/gate/spec sync plus the
/// phase statuses, CHANGELOG deliveries and resource-report evidence.
#[test]
fn m6_audio_routing_is_documented_and_pinned() {
    // M6 audio routing: the README milestone block, the M6 quality gate and
    // the feature spec must stay in sync — a silent edit to any of the three
    // (or a lost spec) fails CI.
    let readme = read("README.md");
    let gates = read("docs/milestone-quality-gates.md");
    let spec = read("docs/m6-audio-routing.md");
    assert!(readme.contains("Multi-track audio routing"));
    assert!(readme.contains("docs/m6-audio-routing.md"));
    assert!(gates.contains("record/stream routing matrix"));
    assert!(gates.contains("Mixer parity"));
    for required in [
        "## Problem",
        "## Goal",
        "## Engine changes",
        "## GUI changes",
        "AudioSource",
        "record: bool",
        "stream: bool",
        "## i18n keys",
        "## Quality gate (M6-specific)",
    ] {
        assert!(
            spec.contains(required),
            "M6 audio-routing spec must contain {required}"
        );
    }

    // The phase milestone states must stay documented: the spec carries the
    // statuses, the README bullet reflects them, and the CHANGELOG records
    // the deliveries.
    let changelog = read("CHANGELOG.md");
    assert!(
        spec.contains("Phase 1 (engine core, 2026-09-13)"),
        "spec must record the Phase-1 status"
    );
    assert!(
        spec.contains("Phase 2 (GUI, 2026-09-13)"),
        "spec must record the Phase-2 status"
    );
    assert!(
        spec.contains("Phase 3 (Windows WASAPI per-app capture, 2026-09-13)"),
        "spec must record the Phase-3 status"
    );
    assert!(
        spec.contains("Phase 4 (Linux PipeWire per-app capture, 2026-09-14)"),
        "spec must record the Phase-4 status"
    );
    assert!(
        spec.contains(
            "Phase 5 (macOS system-loopback fallback for Application sources, 2026-09-14)"
        ),
        "spec must record the Phase-5 status"
    );
    assert!(
        readme.contains(
            "Windows WASAPI, Linux PipeWire and macOS system-loopback fallback per-app capture implemented (Phases 1–5"
        ) && readme.contains("#154"),
        "README M6 bullet must reflect the Phase 1-5 state"
    );
    assert!(
        changelog.contains("feat(audio): **multi-track audio routing engine core"),
        "CHANGELOG must record the Phase-1 delivery"
    );
    assert!(
        changelog.contains("feat(gui): **multi-track audio routing mixer"),
        "CHANGELOG must record the Phase-2 delivery"
    );
    assert!(
        changelog.contains("feat(audio): **WASAPI per-application capture backend"),
        "CHANGELOG must record the Phase-3 delivery"
    );
    assert!(
        changelog.contains("feat(audio): **PipeWire per-application capture backend"),
        "CHANGELOG must record the Phase-4 delivery"
    );
    assert!(
        changelog.contains("feat(audio): **macOS system-loopback per-app fallback"),
        "CHANGELOG must record the Phase-5 delivery"
    );
    // The resource-report gate evidence must stay attached to the feature:
    // the report doc exists, the spec checklist links it as met, and the
    // CHANGELOG records the harness delivery.
    let report = read("docs/m6-audio-resource-report.md");
    for required in [
        "# M6 Resource Report",
        "Result: **PASS**",
        "p50 | 11.6",
        "6 routed audio sources, each carrying the full filter chain",
        "resource-efficiency-check.py",
        // The honest N/A reporting the gates doc requires.
        "`N/A`",
        "G5's gate",
    ] {
        assert!(
            report.contains(required),
            "resource report must contain {required}"
        );
    }
    assert!(
        spec.contains("m6-audio-resource-report.md"),
        "spec must link the resource report for the budget criterion"
    );
    assert!(
        changelog.contains("test(resources): **M6 resource report"),
        "CHANGELOG must record the resource-report harness"
    );
}

/// Consolidates the retired m6 engine pins (issue #231 phase 3): the routing
/// engine API and schema (phase 1) plus the per-track audio model schema,
/// engine API and pipeline slice (issue #242). The GUI/backend phases and the
/// documentation pins stay as their own tests.
#[test]
fn m6_audio_engine_surface_is_pinned() {
    // Issue #154 Phase 1: the engine core ships the routing types, the
    // per-source API, the versioned persistence schema, and the routing-aware
    // pipeline composition. The public surface and the persisted schema are
    // contract — a rename or a schema change must fail CI, not drift silently.
    let lib = read("rivulet-core/src/lib.rs");
    let source = read("rivulet-core/src/audio_source.rs");

    // Engine API surface (the GUI will build on exactly these names).
    for required in [
        "pub fn set_audio_sources(&mut self, sources: Vec<AudioSource>)",
        "pub fn audio_sources(&self) -> &[AudioSource]",
        "pub fn add_audio_source(&mut self, mut source: AudioSource) -> Uuid",
        "pub fn remove_audio_source(&mut self, id: Uuid) -> bool",
        "pub fn set_audio_source_volume(&mut self, id: Uuid, volume: f32) -> bool",
        "pub fn set_audio_source_muted(&mut self, id: Uuid, muted: bool) -> bool",
        "pub fn set_audio_source_routing(&mut self, id: Uuid, routing: AudioRouting) -> bool",
        "pub fn set_audio_source_filters(&mut self, id: Uuid, filters: AudioFilterConfig) -> bool",
        "pub fn push_audio_source(&mut self, id: Uuid, frame: &AudioFrame)",
        "pub fn audio_routing_warning(&self) -> Option<&'static str>",
    ] {
        assert!(
            lib.contains(required),
            "engine audio-routing API must pin {required}"
        );
    }

    // Persistence schema: versioned, rejects unknown versions, legacy
    // defaults map System/Microphone to two sources.
    for required in [
        "AUDIO_ROUTING_SCHEMA_VERSION: u32 = 1",
        "pub struct AudioRoutingConfig",
        // The variant is expanded over several lines so its fields can carry
        // item docs; the pin still requires the variant and both fields.
        "UnknownVersion {",
        "found: u32,",
        "supported: u32,",
        "pub fn legacy_defaults() -> Self",
        "fn system_default() -> Self",
        "fn microphone_default() -> Self",
    ] {
        assert!(
            source.contains(required),
            "audio routing schema must pin {required}"
        );
    }

    // Routing-aware pipeline composition exists for all three output modes.
    assert!(
        lib.contains("fn routed_audio_branch_str"),
        "recording/streaming routed branch builder"
    );
    assert!(
        lib.contains("fn routed_dual_audio_str"),
        "dual-output routed audio section"
    );
    assert!(
        lib.contains("AUDIO_MIXER_INPUT_CAPS"),
        "stream mixer input legs must carry explicit caps (1.24 strict parser)"
    );

    // Issue #242 (per-track audio model): the bus types, the versioned
    // `audio_tracks_v1` schema, the `track_members` field on sources and the
    // migration from `audio_routing_v1` are contract. The engine stores the
    // config now and consumes it in the pipeline slice.
    for required in [
        "pub const AUDIO_TRACK_SCHEMA_VERSION: u32 = 1",
        "pub const AUDIO_TRACK_MAX: u8 = 6",
        "pub struct AudioBus",
        "pub struct AudioTrackConfig",
        "pub enum AudioTrackConfigError",
        "pub fn new() -> Self",
        "pub fn sanitized(mut self) -> Self",
        "pub fn send_bus(&self) -> Option<&AudioBus>",
        "pub fn effective_volume(&self) -> f64",
        "pub fn migrate_routing_to_tracks(",
    ] {
        assert!(
            source.contains(required),
            "audio track model schema must pin {required}"
        );
    }

    // Source-side membership field (additive over audio_routing_v1).
    // The field must carry a serde default; normalize line endings first so
    // the multi-line match also holds on CRLF checkouts.
    let source_lf = source.replace("\r\n", "\n");
    assert!(
        source_lf.contains("#[serde(default)]\n    pub track_members: Vec<u8>"),
        "track_members must default for legacy audio_routing_v1 JSON"
    );

    // Engine API surface (the GUI/pipeline slices build on these names).
    for required in [
        "pub fn audio_track_config(&self) -> &AudioTrackConfig",
        "pub fn set_audio_track_config(&mut self, config: AudioTrackConfig)",
        "pub fn set_audio_bus_gain(&mut self, bus: u8, gain_db: f64) -> bool",
        "pub fn set_audio_bus_muted(&mut self, bus: u8, muted: bool) -> bool",
        "pub fn set_audio_source_track_members(&mut self, id: Uuid, members: Vec<u8>) -> bool",
    ] {
        assert!(
            lib.contains(required),
            "engine audio-track API must pin {required}"
        );
    }

    // Per-track pipeline composition (issue #242, slice 2): the branch
    // builder, the live master chains and the legacy-compat gate exist.
    for required in [
        "fn uses_track_model(&self)",
        "fn track_audio_branch_str(&self, rec_mux: Option<&str>, flv_mux: Option<&str>) -> String",
        "fn track_bus_mix(&self, bus: u8) -> String",
        "fn audio_source_appsrc_names(&self, flv: bool) -> Vec<(Uuid, String)>",
    ] {
        assert!(
            lib.contains(required),
            "audio-track pipeline surface must pin {required}"
        );
    }
    assert!(
        lib.contains("track_{bus}_vol"),
        "track master volume elements must follow the track_<n>_vol convention"
    );

    // The pipeline must stay transport-free; the track model adds no I/O.
    for banned in ["ureq", "reqwest", "ReadProcessMemory"] {
        assert!(
            !source.contains(banned),
            "audio_source.rs must not contain {banned}"
        );
    }
}

/// Consolidates the two VodTrack pins (issue #231 phase 3, was
/// m3_vod_track_recording_branch_is_pinned and
/// m3_vod_track_streaming_mux_marker_is_pinned): the recording branch, the
/// streaming FLV marker and the quality-gate documentation anchor.
#[test]
fn m3_vod_track_pipeline_is_pinned() {
    // Issue #78 (Z78-1/2): an active VodTrack in a dual-output session adds a
    // third, independent audio branch into the recording muxer via the
    // standard named mux-leg pattern, the engine can push PCM into it, and
    // the branch is drained on stop. Leakage safety lives in VodTrack::active.
    let lib = read("rivulet-core/src/lib.rs");
    assert!(lib.contains("fn vod_branch_str"), "VOD branch builder");
    assert!(
        lib.contains("appsrc name=audio_src_vod"),
        "VOD branch appsrc element name"
    );
    assert!(
        lib.contains("pub fn push_audio_vod"),
        "VOD PCM push entry point"
    );
    assert!(
        lib.contains("audio_appsrc_vod"),
        "VOD appsrc must be grabbed, drained (EOS) and torn down"
    );
    // The branch must be gated on the VodTrack activation contract.
    assert!(
        lib.contains("settings.vod_track.active()"),
        "VOD branch gated on vod_track.active()"
    );

    // Issue #78 (streaming-side wiring): an active VodTrack marks the
    // streaming FLV mux stage in BOTH builder tails via
    // `flvmux metadatacreator=Rivulet-ivod` — the only onMetaData-visible,
    // parse-launch-expressible marker with stock GStreamer (stock flvmux
    // skips unknown tag names; see the quality-gate VOD track section).
    let stream = read("rivulet-core/src/stream.rs");
    assert!(
        stream.contains("pub const FLV_STREAMING_MARKER: &'static str = \"Rivulet-ivod\";"),
        "marker constant must exist with its value"
    );
    assert!(
        stream.contains("pub fn flv_streaming_marker_fragment"),
        "marker fragment helper must exist"
    );
    // Both FLV tails must consult the fragment.
    assert!(
        lib.contains("flvmux name=mux_stream streamable=true{} ! rtmp2sink"),
        "dual-output FLV tail carries the marker fragment"
    );
    assert!(
        lib.contains("fanout.push_str(&settings.vod_track.flv_streaming_marker_fragment());"),
        "streaming-only fanout mux carries the marker fragment"
    );
    // The honest documentation anchor for the design decision.
    let gate = read("docs/m3-streaming-quality-gate.md");
    assert!(
        gate.contains("FLV_STREAMING_MARKER"),
        "quality gate must document the marker design"
    );
}

#[test]
fn m6_audio_routing_phase2_gui_surface_is_pinned() {
    // Issue #154 Phase 2: the mixer GUI ships the routing matrix, the shared
    // per-source strip (single implementation, three placements), the inline
    // strips in Record/Stream, the engine-sync hook, and the i18n keys.
    // Renames or removals must fail CI, not drift silently.
    let gui = read("rivulet-gui/src/app.rs");
    let lib = read("rivulet-core/src/lib.rs");

    for required in [
        "fn sync_audio_routing",
        "fn draw_mixer_sources",
        "fn draw_audio_source_strip",
        "fn draw_inline_audio_mixer",
        "fn draw_audio_source_filter_panel",
        "fn draw_audio_filter_fields",
        "fn audio_routing_badges",
        "self.engine.set_audio_sources(self.engine_audio_sources())",
        "audio_mixer_needs_sync",
        "audio_mixer_filter_source",
    ] {
        assert!(
            gui.contains(required),
            "mixer GUI surface must pin {required}"
        );
    }

    // Live volume/mute: the per-source volume element is named so the
    // engine can retune it while a session runs.
    assert!(
        lib.contains("audio_source_volumes: Vec<(Uuid, gst::Element)>")
            && lib.contains("fn apply_audio_source_live_volume"),
        "engine must support live per-source volume application"
    );
    assert!(
        lib.contains("{appsrc_name}_vol"),
        "routed source volume elements must be named for live updates"
    );

    // The GUI's i18n keys for the mixer surface are pinned in the shared
    // feature-i18n parity test at the end of this file.
}

#[test]
fn issue_486_advanced_audio_properties_are_pinned() {
    let source = read("rivulet-core/src/audio_source.rs");
    let lib = read("rivulet-core/src/lib.rs");
    let monitor = read("rivulet-core/src/audio_monitor.rs");
    let gui = read("rivulet-gui/src/app.rs");
    let mixer = read("rivulet-gui/src/app/views/mixer.rs");
    let obs = read("rivulet-core/src/obs_import.rs");
    let docs = read("docs/m6-audio-routing.md");
    let changelog = read("CHANGELOG.md");
    for needle in [
        "pub struct AudioAdvanced",
        "pub enum AudioMonitoring",
        "pub enum AudioFilterKind",
        "pub fn pan_balance_gains",
        "pub fn effective_order",
        "pub fn skipped_elements",
    ] {
        assert!(source.contains(needle), "audio_source must pin {needle}");
    }
    for needle in [
        "pub fn set_audio_source_advanced",
        "pub fn start_audio_monitoring",
        "pub fn stop_audio_monitoring",
        "fn next_sync_frames",
    ] {
        assert!(lib.contains(needle), "engine must pin {needle}");
    }
    assert!(monitor.contains("pub(crate) fn monitoring_sink_plan"));
    for needle in [
        "fn apply_audio_advanced_edit",
        "fn undo_audio_advanced",
        "fn redo_audio_advanced",
        "audio_advanced_undo",
    ] {
        assert!(gui.contains(needle), "GUI must pin {needle}");
    }
    assert!(mixer.contains("fn sync_audio_monitoring"));
    assert!(obs.contains("AudioPropertiesNotCarried"));
    assert!(docs.contains("Advanced audio properties (issue #486)"));
    assert!(changelog.contains("Advanced Audio Properties for routed audio sources (#486)"));
}

/// Consolidates the three backend-phase pins (issue #231 phase 3, was
/// m6_audio_routing_phase3_windows_backend_is_pinned,
/// m6_audio_routing_phase4_linux_backend_is_pinned and
/// m6_audio_routing_phase5_macos_fallback_is_pinned): the per-app capture
/// backends for all three desktop platforms plus the shared GUI wiring.
#[test]
fn m6_audio_backend_phases_are_pinned() {
    // Issue #154 Phase 3: the WASAPI per-application capture backend in
    // rivulet-audio plus the GUI wiring (picker, lifecycle, drain).
    // Renames or removals must fail CI, not drift silently.
    let loopback = read("rivulet-audio/src/process_loopback.rs");
    let audio_lib = read("rivulet-audio/src/lib.rs");
    let gui = read("rivulet-gui/src/app.rs");

    // Backend surface: activation, capture loop, process list, ownership.
    for required in [
        "fn activate_process_loopback_client",
        "fn capture_loop",
        "pub fn list_audio_processes",
        "pub struct AppAudioCapture",
        "VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK",
        "AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK",
        // The double-free guard: the PROPVARIANT must never run
        // PropVariantClear on a blob pointing into Rust-owned memory.
        "ManuallyDrop",
    ] {
        assert!(
            loopback.contains(required) || audio_lib.contains(required),
            "process-loopback backend must pin {required}"
        );
    }

    // The GUI mirror contract lives in a pure, cross-platform helper, and
    // frames cross to the UI thread through an mpsc channel (the engine is
    // only touched from the UI thread).
    assert!(
        gui.contains("fn routed_application_targets"),
        "GUI must derive per-app capture targets from the routed sources"
    );
    assert!(
        gui.contains("std::sync::mpsc::channel::<rivulet_core::AudioFrame>()"),
        "per-app frames must travel through an mpsc channel drained on the UI thread"
    );

    // Live picker refresh (#154 follow-up): the process list re-enumerates
    // while the picker is open, bounded, with exit-aware selection clearing.
    for needle in [
        "fn refresh_app_audio_processes_live",
        "fn app_audio_processes_refresh_due",
        "APP_AUDIO_PROCESSES_REFRESH_INTERVAL",
    ] {
        assert!(
            gui.contains(needle),
            "per-app picker live-refresh surface must be pinned: {needle}"
        );
    }
    // The Phase-3 i18n keys are pinned in the shared feature-i18n parity
    // test at the end of this file.

    // Issue #154 Phase 4: the PipeWire per-application capture backend in
    // rivulet-audio plus the GUI unification (the picker/lifecycle/drain
    // contract is now platform-gated on Windows AND Linux, not Windows only).
    let pw = read("rivulet-audio/src/app_audio_pw.rs");

    // Backend surface: targeting, format contract, enumeration, teardown.
    for required in [
        "pub struct AppAudioCapture",
        "pub struct AppAudioProcess",
        "pub fn list_audio_processes",
        "fn capture_thread",
        "TARGET_OBJECT",
        "STREAM_CAPTURE_SINK",
        "Stream/Output/Audio",
        // Fixed 48 kHz stereo f32 — the engine's routed appsrc caps.
        "PW_CAPTURE_RATE",
        // Pure classification helpers (daemon-free CI coverage).
        "fn is_sink_input_media_class",
        "fn node_display_label",
        // Ordered teardown: listener dropped before disconnect.
        "stream.disconnect()",
    ] {
        assert!(
            pw.contains(required),
            "PipeWire per-app backend must pin {required}"
        );
    }

    // Module registration is linux-gated and re-exports the shared contract.
    for required in [
        "#[cfg(target_os = \"linux\")]",
        "pub mod app_audio_pw",
        "pub use app_audio_pw::{list_audio_processes, AppAudioCapture, AppAudioProcess}",
    ] {
        assert!(
            audio_lib.contains(required),
            "rivulet-audio lib.rs must pin {required}"
        );
    }

    // The GUI picker/lifecycle/drain contract must now cover both backends.
    // The cfg accepts either operand order (rustc treats the disjunction the
    // same way), so the pin must not depend on file text ordering.
    assert!(
        gui.contains("#[cfg(any(target_os = \"windows\", target_os = \"linux\"))]")
            || gui.contains("#[cfg(any(target_os = \"linux\", target_os = \"windows\"))]")
            || gui.contains("#[cfg(any(target_os = \"windows\", target_os = \"linux\", target_os = \"macos\"))]"),
        "GUI per-app capture wiring must be gated on Windows and Linux (order-insensitive)"
    );
    for required in [
        "fn sync_app_audio_captures",
        "fn drain_app_audio_frames",
        "AppAudioCapture::start",
    ] {
        assert!(
            gui.contains(required),
            "GUI per-app capture wiring must pin {required}"
        );
    }

    // Issue #154 Phase 5: the macOS per-app fallback — the system loopback
    // mix delivered to every routed Application source, because macOS has
    // no per-application capture API. The GUI wiring must now cover all
    // three desktop platforms.
    let mac = read("rivulet-audio/src/app_audio_macos.rs");

    // Backend surface: the honest fallback semantics.
    for required in [
        "pub struct AppAudioCapture",
        "pub struct AppAudioProcess",
        "pub fn list_audio_processes",
        "fn capture_loop",
        "pub fn is_fallback_pid",
        "pub const FALLBACK_PID",
        // The system-mix contract: one loopback stream, fanned out.
        "system loopback",
        "LOOPBACK_DEVICE_KEYWORDS",
        // Classification helpers (daemon-free CI coverage).
        "fn is_loopback_device_name",
        "fn classify_device",
        // Known loopback drivers, same list as the legacy backend.
        "blackhole",
        "soundflower",
        // cpal 0.15 requires an explicit play() or no callback fires.
        ".play()",
    ] {
        assert!(
            mac.contains(required),
            "macOS fallback backend must pin {required}"
        );
    }

    // Module registration is macos-gated and re-exports the shared contract.
    for required in [
        "#[cfg(target_os = \"macos\")]",
        "pub mod app_audio_macos",
        "pub use app_audio_macos::{list_audio_processes, AppAudioCapture, AppAudioProcess}",
    ] {
        assert!(
            audio_lib.contains(required),
            "rivulet-audio lib.rs must pin {required}"
        );
    }

    // The GUI wiring must now name macOS in its cfg gates and carry the
    // fallback hint in the Mixer.
    assert!(
        gui.contains("any(target_os = \"windows\", target_os = \"linux\", target_os = \"macos\")"),
        "GUI per-app wiring must gate on all three platforms"
    );
    assert!(
        gui.contains("audio_app_fallback_hint"),
        "GUI must show the macOS fallback hint in the Mixer"
    );
    assert!(
        gui.contains("fn per_app_capture_gating_covers_all_backends"),
        "GUI tests must pin the triple-platform gating"
    );
}

#[test]
fn m6_push_latency_measurement_is_robust_to_scheduler_preemption() {
    // A healthy Windows runner failed `routed_push_stays_below_the_frame_budget_when_paced`
    // with p99 8,756 us against a 5,000 us budget, while passing 8/8 locally.
    // Cause: the harness thread itself is descheduled, and one stalled round
    // lands a single ~8.7 ms sample among 360 healthy ~30 us ones. A percentile
    // over raw per-push samples therefore measures the machine's scheduler.
    //
    // The fix reduces to the per-source minimum across the paced rounds. Pin it:
    // reverting to a raw-sample percentile would silently restore the flake,
    // and it would do so in a way that still looks like a working gate.
    let harness = read("rivulet-core/tests/m6_resource_report.rs");

    for required in [
        "fn per_source_min_percentile",
        "let (p99, per_source_us) = per_source_min_percentile(&rounds_by_slot, SOURCES, 0.99)",
        // The regression test for the estimator itself, both directions.
        "fn per_source_min_absorbs_a_single_descheduled_round_but_not_a_real_regression",
        "fn per_source_min_rejects_a_round_with_the_wrong_slot_count",
        // The budget must stay put: the estimator changed, the gate did not.
        "const PUSH_BUDGET_US: f64 = 5_000.0",
    ] {
        assert!(
            harness.contains(required),
            "push-latency harness must pin {required}"
        );
    }

    // The estimator must consume one sample per source slot per round --
    // that shape is what keeps the real-time pacing of #276 intact. A loop
    // that pushes several frames per period to get more samples would
    // reintroduce the overdriven pipeline the pacer exists to prevent.
    //
    // Pinned as one contiguous slice rather than as separate substrings:
    // `pacer.wait_for_next_frame();` alone occurs four times in this file,
    // so a needle on its own cannot say *where* the pacing has to stay. The
    // slice is unique and covers the whole measured loop -- one push per
    // source, record the round, then wait out the frame period.
    let paced_loop = [
        "    for _ in 0..LATENCY_ROUNDS {",
        "        let mut round = Vec::with_capacity(SOURCES);",
        "        for id in &ids {",
        "            let t = Instant::now();",
        "            let _ = engine.push_audio_source(*id, &audio);",
        "            round.push(t.elapsed().as_secs_f64() * 1e6);",
        "        }",
        "        rounds_by_slot.push(round);",
        "        pacer.wait_for_next_frame();",
        "    }",
    ]
    .join("\n");
    assert!(
        harness.replace("\r\n", "\n").contains(&paced_loop),
        "the measured loop must keep its real-time pacing (#276): exactly one push \
         per source per frame period, the round recorded, then the wait"
    );
    // And the burst shape it must never take: several pushes per period to
    // manufacture extra samples would still "reduce" fine while quietly
    // re-creating the overdrive.
    assert!(
        !harness
            .replace("\r\n", "\n")
            .contains("rounds_by_slot.push(round);\n            engine."),
        "the push loop must not acquire additional pushes per period"
    );
    assert!(
        !harness.contains("let mut push_us = Vec::with_capacity(LATENCY_ROUNDS * SOURCES)"),
        "the raw per-push sample vector must be gone; that estimator is what flaked"
    );

    // The report must document WHY the minimum is taken, so the next reader
    // does not "simplify" it back into a raw percentile.
    let report = read("docs/m6-audio-resource-report.md");
    for required in ["per_source_min_percentile", "audio_push_per_source_min_us"] {
        assert!(
            report.contains(required),
            "M6 resource report must document {required}"
        );
    }
}

#[test]
fn m6_resource_report_harness_is_pinned() {
    // The harness must keep measuring the full gate surface: 5+ sources with
    // complete filter chains, real latency percentiles, CPU/memory sampling,
    // linear graph-scaling proof, output-integrity check, and the honest
    // frame-time N/A. Regressions here silently empty the M6 evidence.
    let harness = read("rivulet-core/tests/m6_resource_report.rs");
    for required in [
        "const SOURCES: usize = 6",
        "noise_gate: Some(NoiseGateConfig::default())",
        "expander: Some(ExpanderConfig::default())",
        "compressor: Some(CompressorConfig::default())",
        "limiter: Some(LimiterConfig::default())",
        "eq: Some(EqConfig",
        "pipeline_factory_histogram",
        "GetProcessTimes",
        "GetProcessMemoryInfo",
        "audio_streams().len()",
        "MAX_MEMORY_GROWTH_MB: f64 = 64.0",
        "PUSH_BUDGET_US: f64 = 5_000.0",
        "p99 < PUSH_BUDGET_US",
        "resource-efficiency schema",
    ] {
        assert!(
            harness.contains(required),
            "resource-report harness must pin {required}"
        );
    }

    // Issue #276: the latency gate only means something while the producer
    // stays inside the live pipeline's real-time envelope, and the output
    // check only means something once the muxer finalized the file. Both
    // regressed silently into load-dependent flakiness, so pin the pacing,
    // the finalized-file readiness and their regression tests.
    for required in [
        "const FRAME_PERIOD: Duration = Duration::from_millis(10)",
        "pacer.wait_for_next_frame()",
        "struct FramePacer",
        "fn mp4_is_finalized",
        "moov",
        "\"audio_push_paced_to_real_time\": true",
        "fn frame_pacer_never_runs_faster_than_real_time",
        "fn frame_pacer_resynchronizes_after_a_long_stall",
        "fn mp4_finalization_is_detected_by_the_moov_box",
        "fn routed_push_stays_below_the_frame_budget_when_paced",
    ] {
        assert!(
            harness.contains(required),
            "resource-report harness must pin {required}"
        );
    }

    // The report documents why the pacing exists; without it the next
    // reader is tempted to "optimize" the loop back to a burst.
    let report = read("docs/m6-audio-resource-report.md");
    for required in [
        "audio_push_paced_to_real_time",
        "frame_pacer_never_runs_faster_than_real_time",
        "routed_push_stays_below_the_frame_budget_when_paced",
    ] {
        assert!(
            report.contains(required),
            "M6 resource report must pin {required}"
        );
    }
}

#[test]
fn code_scanning_alerts_are_resolved_and_pinned() {
    // Alerts #79/#80 (DangerousWorkflowID / untrusted code checkout): the
    // release workflow must never check out a workflow_run event head — a
    // fork PR source branch named "develop" would slip through the branch
    // filter and run fork code with the release token. The branch must
    // instead checkout the protected default branch and gate both release
    // jobs on the triggering run's repository ownership.
    let release = read(".github/workflows/release.yml");
    assert!(
        !release.contains("ref: ${{ github.event.workflow_run.head_sha || github.sha }}"),
        "release.yml must not check out the workflow_run event head_sha (pwn-request vector)"
    );
    assert!(
        release
            .contains("github.event.workflow_run.head_repository.full_name == github.repository"),
        "release.yml jobs must gate on the triggering run's repository ownership"
    );
    assert!(
        release.contains("if: ${{ github.event.workflow_run.head_repository.full_name == github.repository || github.event_name == 'workflow_dispatch' }}"),
        "the check job must carry the repository-ownership guard"
    );
    assert!(
        release.contains("needs.check.outputs.should_release == 'true'"),
        "the version job must keep its release-decision dependency"
    );
    // Alerts #70..#78 (rust/hard-coded-cryptographic-value): deterministic
    // OBS auth-handshake fixtures confined to tests, dismissed `used in
    // tests`. The docs must keep documenting that policy so the dismissal
    // stays auditable.
    let security_docs = read("docs/security.md");
    assert!(security_docs.contains("Code scanning alert management"));
    assert!(security_docs.contains("used in tests"));
    assert!(security_docs.contains("OBS auth handshake"));
}

#[test]
fn dependabot_unreachable_glib_advisory_is_documented_and_pinned() {
    // Dependabot alert #3 (RUSTSEC-2024-0429 / GHSA-wrw7-89jp-8q8g) reports the
    // glib VariantStrIter unsoundness against the glib 0.18.5 entry the
    // lockfile still carries. The crate is unreachable on every supported
    // target — wry sits behind cfg(windows), and wry 0.57.0 (the newest
    // release on crates.io) still pins the vulnerable gtk-rs 0.18 core, so no
    // upgrade removes it. The alert is dismissed `not_used` with that evidence
    // in docs/security.md; this guard keeps the dismissal auditable and fails
    // as soon as wry is ungated or the rationale drifts away.
    let security_docs = read("docs/security.md");
    for needle in [
        "Dependabot alert management",
        "RUSTSEC-2024-0429",
        "GHSA-wrw7-89jp-8q8g",
        "VariantStrIter",
        "glib 0.18.5",
        "glib 0.22.8",
        "not_used",
        "x86_64-unknown-linux-gnu",
        "WebView2",
        "newest release on",
    ] {
        assert!(
            security_docs.contains(needle),
            "docs/security.md must keep documenting the dismissed Dependabot glib \
             advisory (missing: {needle})"
        );
    }

    // The dismissal rests on wry never being built for a non-Windows target.
    // Pin that where it lives: the manifest must keep wry inside the
    // cfg(windows) table and keep its Windows-only rationale next to it.
    let browser = read("rivulet-browser/Cargo.toml");
    assert!(
        browser.contains("# The wry spike is Windows-only for now."),
        "rivulet-browser/Cargo.toml must keep the Windows-only wry rationale comment"
    );
    let windows_gate = browser
        .find("[target.'cfg(windows)'.dependencies]")
        .expect("rivulet-browser must gate its webview dependencies behind cfg(windows)");
    let wry_dep = browser
        .find("wry = ")
        .expect("rivulet-browser must declare wry");
    assert!(
        wry_dep > windows_gate,
        "wry must stay inside the cfg(windows) dependency table — building it on \
         Linux/macOS makes the dismissed Dependabot glib advisory reachable and \
         invalidates its documentation"
    );
    assert!(
        !browser[..windows_gate].contains("wry = "),
        "rivulet-browser must not pull wry in unconditionally"
    );
}

#[test]
fn wasmtime_cache_feature_stays_disabled_so_the_zstd_advisories_stay_gone() {
    // RUSTSEC-2026-0391 (zstd), -0398/-0403 (zstd-safe) and -0410 (zstd-sys)
    // need zstd >= 0.14.3, zstd-safe >= 8.2.0 and zstd-sys >= 2.1.2. The
    // lockfile carried zstd 0.13.3 because `wasmtime-internal-cache` pins
    // `zstd = "^0.13.0"` up to and including wasmtime 50, so cargo could not
    // select a fixed zstd and `Cargo Audit`, `Cargo Deny` and therefore the
    // required `Security` check failed on every new commit. wasmtime 51.0.1
    // moved that crate to `zstd = "^0.14.0"`, so the advisory no longer blocks
    // the feature; it still stays off, because the on-disk module cache is the
    // only thing it adds and the plugin sandbox never uses it. This guard fails
    // if the feature
    // comes back (wasmtime's default set re-adds it), if either lockfile grows
    // one of the removed crates again, or if the rationale is dropped.
    let root = read("Cargo.toml");
    let start = root
        .find("wasmtime = { version =")
        .expect("the root manifest must declare the wasmtime dependency");
    let rest = &root[start..];
    let end = rest
        .find('}')
        .expect("the wasmtime dependency declaration must be closed");
    let wasmtime_dep = &rest[..end];
    assert!(
        wasmtime_dep.contains("default-features = false"),
        "wasmtime must stay at `default-features = false`: its default set turns the \
         module cache back on, which pulls `wasmtime-internal-cache` -> `zstd 0.13.x` \
         and with it RUSTSEC-2026-0391/-0398/-0403/-0410"
    );
    assert!(
        !wasmtime_dep.contains("\"cache\""),
        "wasmtime's `cache` feature must stay out of the feature list: the plugin \
         sandbox never uses the module cache, so enabling it adds unused surface and \
         the zstd chain back to the vendored build"
    );
    for required in ["runtime", "std", "wat", "cranelift"] {
        assert!(
            wasmtime_dep.contains(&format!("\"{required}\"")),
            "the wasmtime feature list must keep {required} so the plugin sandbox \
             behaves exactly as it did before the cache feature was dropped"
        );
    }

    // Both lockfiles must stay free of the cache chain: the workspace one and
    // the fuzz one, which is a separate workspace and previously reported the
    // same advisories. `zstd` is asserted on its own name entry so the check
    // cannot be satisfied by a substring of another crate.
    for lockfile in ["Cargo.lock", "fuzz/Cargo.lock"] {
        let lock = read(lockfile);
        for gone in [
            "wasmtime-internal-cache",
            "zstd",
            "zstd-safe",
            "zstd-sys",
            "directories-next",
            "dirs-sys-next",
        ] {
            assert!(
                !lock.contains(&format!("name = \"{gone}\"")),
                "{lockfile} must not carry {gone} again: it is only reachable through \
                 wasmtime's module cache, whose zstd family is covered by \
                 RUSTSEC-2026-0391/-0398/-0403/-0410"
            );
        }
    }

    // The Flatpak build vendors its crates from `cargo-sources.json`, which is
    // generated from `Cargo.lock`. It drifts silently — the lockfile removal
    // alone left the zstd archives in the vendored build — so it is checked
    // here too, not just by the `generate-cargo-sources.sh --verify` CI step.
    let flatpak_pin = read("packaging/flatpak/cargo/cargo-sources.json");
    for gone in ["wasmtime-internal-cache", "zstd", "zstd-safe", "zstd-sys"] {
        assert!(
            !flatpak_pin.contains(gone),
            "packaging/flatpak/cargo/cargo-sources.json must be regenerated \
             whenever the lockfile changes: it still vendors {gone}"
        );
    }

    let security_docs = read("docs/security.md");
    for needle in [
        "RUSTSEC-2026-0391",
        "RUSTSEC-2026-0398",
        "RUSTSEC-2026-0403",
        "RUSTSEC-2026-0410",
        "wasmtime-internal-cache",
        "default-features = false",
        "wasmtime_cache_feature_stays_disabled_so_the_zstd_advisories_stay_gone",
    ] {
        assert!(
            security_docs.contains(needle),
            "docs/security.md must keep documenting why wasmtime's cache feature is \
             disabled (missing: {needle})"
        );
    }
}

/// The patched bands moved again with the December advisories
/// (`RUSTSEC-2026-0633` and the rest of the Wasmtime 49 set, then
/// `RUSTSEC-2026-0691` through `-0693`): the 49 line has no patched release,
/// and the bands are `>= 50.0.4, < 51.0.0` and `>= 51.0.2`. A plain minimum
/// comparison would accept 51.0.0 and 51.0.1, which are still vulnerable,
/// which is why the release line is part of the check.
fn wasmtime_version_is_patched(version: &str) -> bool {
    let mut parts = version.split('.').map(|part| part.parse::<u64>().ok());
    let (major, minor, patch) = match (parts.next(), parts.next(), parts.next()) {
        (Some(Some(major)), Some(Some(minor)), Some(Some(patch))) => (major, minor, patch),
        _ => return false,
    };
    match major {
        0..=49 => false,
        50 => (minor, patch) >= (0, 4),
        51 => (minor, patch) >= (0, 2),
        _ => true,
    }
}

#[test]
fn wasmtime_stays_on_a_patched_release_for_the_2026_advisories() {
    // RustSec published RUSTSEC-2026-0420 (`wasmtime-wasi`), -0422, -0423 and
    // -0424 against 49.0.4 on 2026-10-29, and RUSTSEC-2026-0566..-0573 plus
    // -0587 (a Windows WASI filesystem sandbox escape) against 49.0.5 on
    // 2026-11-19/20. Each time `Cargo Audit` and with it the required
    // `Security` check failed on every commit until the workspace moved to the
    // patched release, then 49.0.7. On 2026-12-04/05 RustSec published fourteen
    // more against 49.0.7 and left the 49 line without a patched release, so the
    // workspace moved to 51.0.1 (bands `>= 50.0.4` and `>= 51.0.1`), and on
    // 2026-12-17 three advisories against 51.0.1 moved the 51 line to 51.0.2.
    // The manifest requirement is raised too, but a caret range cannot express which
    // releases are excluded, so this
    // guard still pins the patched bands for the advised pair in both lockfiles
    // (the workspace one and the fuzz one, which is a separate workspace and
    // resolves the same crates).
    for lockfile in ["Cargo.lock", "fuzz/Cargo.lock"] {
        let lock = read(lockfile).replace("\r\n", "\n");
        for crate_name in ["wasmtime", "wasmtime-wasi"] {
            let package = lock
                .split("[[package]]")
                .find(|package| package.contains(&format!("name = \"{crate_name}\"")))
                .unwrap_or_else(|| panic!("{lockfile} must contain {crate_name}"));
            let version = package
                .lines()
                .find(|line| line.starts_with("version = \""))
                .and_then(|line| line.split('"').nth(1))
                .unwrap_or_else(|| panic!("{crate_name} must have a lockfile version"));
            assert!(
                wasmtime_version_is_patched(version),
                "{lockfile} locks {crate_name} {version}, which is outside the patched \
                 bands for the 2026 advisories (`>= 50.0.4, < 51.0.0` \
                 or `>= 51.0.2`); bump it instead of ignoring the advisories"
            );
        }
    }

    // The band logic is exercised directly as well, so a future refactor cannot
    // quietly turn it back into a plain minimum: 51.0.0 and 51.0.1 sit above
    // the patched 50 line and still carry the December advisories, and the 49
    // line has no patched release at all.
    for (version, patched) in [
        ("49.0.4", false),
        ("49.0.5", false),
        ("49.0.7", false),
        ("49.1.0", false),
        ("50.0.0", false),
        ("50.0.3", false),
        ("50.0.4", true),
        ("50.9.9", true),
        ("51.0.0", false),
        ("51.0.1", false),
        ("51.0.2", true),
        ("52.0.0", true),
    ] {
        assert_eq!(
            wasmtime_version_is_patched(version),
            patched,
            "wasmtime_version_is_patched must treat {version} as patched={patched}"
        );
    }

    // The triage rationale and this guard's name must stay documented where the
    // other advisory minimums live, so a later reader sees why the band is
    // encoded by hand instead of as a plain minimum.
    let security_docs = read("docs/security.md");
    for needle in [
        "RUSTSEC-2026-0420",
        "RUSTSEC-2026-0422",
        "RUSTSEC-2026-0423",
        "RUSTSEC-2026-0424",
        "RUSTSEC-2026-0566",
        "RUSTSEC-2026-0573",
        "RUSTSEC-2026-0587",
        "RUSTSEC-2026-0691",
        "RUSTSEC-2026-0692",
        "RUSTSEC-2026-0693",
        "wasmtime_stays_on_a_patched_release_for_the_2026_advisories",
    ] {
        assert!(
            security_docs.contains(needle),
            "docs/security.md must keep documenting the patched wasmtime bands \
             (missing: {needle})"
        );
    }
}

#[test]
fn security_policy_is_linked_from_readme_and_docs() {
    let readme = read("README.md");
    let policy = read("SECURITY.md");
    let security_docs = read("docs/security.md");
    assert!(readme.contains("SECURITY.md"));
    assert!(security_docs.contains("SECURITY.md"));
    for required in [
        "## Reporting a Vulnerability",
        "security/advisories/new",
        "## Scope",
        "## Supported Versions",
        "## Coordinated Disclosure",
        "docs/m3-streaming-completion-report.md",
    ] {
        assert!(
            policy.contains(required),
            "SECURITY.md must contain {required}"
        );
    }
}

#[test]
fn contributing_defines_code_review_policy_and_definition_of_done() {
    // OpenSSF Best Practices (passing): the contribution instructions must
    // explain the contribution process and the requirements for acceptable
    // contributions (test policy, coding standard), and the project must
    // document how changes are reviewed. These live in CONTRIBUTING.md and
    // must not drift out of existence, otherwise the badge evidence map in
    // docs/openssf-best-practices.md would silently become stale.
    let contributing = read("CONTRIBUTING.md");
    for marker in [
        "## Code Review Policy",
        "Pull requests for contributors",
        "Maintainer direct pushes",
        "Sensitive changes always get a PR",
        "Automated review is part of review",
        "## Definition of Done (Acceptable Contributions)",
        "Tests for new functionality",
        "i18n parity",
        "Documentation",
        "Checks are green",
        "Commit convention",
        "No secrets",
        "## Release Verification",
        "Built from the tested commit",
        "Notes are complete",
        "Fixed vulnerabilities are identified",
        "Artifacts are integrity-checked",
        "release_notes_vulns",
        "CVE/GHSA/RUSTSEC",
    ] {
        assert!(
            contributing.contains(marker),
            "CONTRIBUTING.md must document the OpenSSF passing-badge policy: {marker}"
        );
    }

    // The OpenSSF evidence map must exist, carry the three mapped sections
    // and link back to the artifacts it vouches for.
    let map = read("docs/openssf-best-practices.md");
    for marker in [
        "# OpenSSF Best Practices Badge — Evidence Map",
        "## Contribution process",
        "## Code review policy",
        "## Release verification",
        "## How this page stays true",
        "## Remaining (maintainer action, not repo files)",
        "CONTRIBUTING.md",
        "SECURITY.md",
        "rivulet-core/tests/ci_pinning.rs",
        "SHA256SUMS",
        "bestpractices.dev",
    ] {
        assert!(
            map.contains(marker),
            "docs/openssf-best-practices.md must contain {marker}"
        );
    }
}

/// Canonical OSPS baseline-1 criterion keys (lowercase `osps_*` form used by
/// `.bestpractices.json` and proposal URLs), from the OpenSSF Baseline
/// criteria (`criteria/baseline_criteria.yml`, OSPS v2026.08.28 — 24 controls).
const BASELINE_1_CRITERIA: &[&str] = &[
    "osps_ac_01_01", // OSPS-AC-01.01 MFA on sensitive repository access
    "osps_ac_02_01", // OSPS-AC-02.01 collaborators get least privilege
    "osps_ac_03_01", // OSPS-AC-03.01 no direct commits to primary branch
    "osps_ac_03_02", // OSPS-AC-03.02 primary-branch deletion protected
    "osps_br_01_01", // OSPS-BR-01.01 untrusted metadata sanitized in CI
    "osps_br_01_03", // OSPS-BR-01.03 untrusted code has no CI credentials
    "osps_br_03_01", // OSPS-BR-03.01 official URIs over encrypted channels
    "osps_br_03_02", // OSPS-BR-03.02 distribution MITM-protected
    "osps_br_07_01", // OSPS-BR-07.01 no unencrypted secrets in VCS
    "osps_do_01_01", // OSPS-DO-01.01 user guides for basic functionality
    "osps_do_02_01", // OSPS-DO-02.01 defect-reporting guide
    "osps_gv_02_01", // OSPS-GV-02.01 public discussion mechanism
    "osps_gv_03_01", // OSPS-GV-03.01 contribution process documented
    "osps_le_02_01", // OSPS-LE-02.01 source license OSI/FSF approved
    "osps_le_02_02", // OSPS-LE-02.02 released-asset license OSI/FSF approved
    "osps_le_03_01", // OSPS-LE-03.01 LICENSE file maintained in the repo
    "osps_le_03_02", // OSPS-LE-03.02 license shipped with release assets
    "osps_qa_01_01", // OSPS-QA-01.01 public repo at a static URL
    "osps_qa_01_02", // OSPS-QA-01.02 public change record (who/when)
    "osps_qa_02_01", // OSPS-QA-02.01 dependency list
    "osps_qa_04_01", // OSPS-QA-04.01 multi-repo codebase list
    "osps_qa_05_01", // OSPS-QA-05.01 no generated executable artifacts
    "osps_qa_05_02", // OSPS-QA-05.02 no unreviewable binary artifacts
    "osps_vm_02_01", // OSPS-VM-02.01 security contacts documented
];

/// Canonical metal-series "passing" criterion keys (short lowercase names
/// used by `.bestpractices.json` and proposal URLs), from the OpenSSF
/// criteria (`criteria/criteria.yml`). Only the passing level is listed;
/// behavioral criteria (maintained, report_responses, know_secure_design,
/// the crypto_* family, vulnerabilities_fixed_60_days, ...) are intentionally
/// included so the file may answer them honestly but are left unclaimed here.
const METAL_PASSING_CRITERIA: &[&str] = &[
    "description_good",
    "interact",
    "contribution",
    "contribution_requirements",
    "floss_license",
    "floss_license_osi",
    "license_location",
    "documentation_basics",
    "documentation_interface",
    "sites_https",
    "discussion",
    "english",
    "maintained",
    "repo_public",
    "repo_track",
    "repo_interim",
    "repo_distributed",
    "version_unique",
    "version_semver",
    "version_tags",
    "release_notes",
    "release_notes_vulns",
    "report_process",
    "report_tracker",
    "report_responses",
    "enhancement_responses",
    "report_archive",
    "vulnerability_report_process",
    "vulnerability_report_private",
    "vulnerability_report_response",
    "build",
    "build_common_tools",
    "build_floss_tools",
    "test",
    "test_invocation",
    "test_most",
    "test_continuous_integration",
    "test_policy",
    "tests_are_added",
    "tests_documented_added",
    "warnings",
    "warnings_fixed",
    "warnings_strict",
    "know_secure_design",
    "know_common_errors",
    "crypto_published",
    "crypto_call",
    "crypto_floss",
    "crypto_keylength",
    "crypto_working",
    "crypto_weaknesses",
    "crypto_pfs",
    "crypto_password_storage",
    "crypto_random",
    "delivery_mitm",
    "delivery_unsigned",
    "vulnerabilities_fixed_60_days",
    "vulnerabilities_critical_fixed",
    "no_leaked_credentials",
    "static_analysis",
    "static_analysis_common_vulnerabilities",
    "static_analysis_fixed",
    "static_analysis_often",
    "dynamic_analysis",
    "dynamic_analysis_unsafe",
    "dynamic_analysis_enable_assertions",
    "dynamic_analysis_fixed",
];

/// A claim key is canonical when it names a baseline-1 control or a
/// metal-series passing criterion.
fn is_canonical_claim_criterion(criterion: &str) -> bool {
    BASELINE_1_CRITERIA.contains(&criterion) || METAL_PASSING_CRITERIA.contains(&criterion)
}

#[test]
fn bestpractices_json_claims_are_schema_valid_and_canonical() {
    // `.bestpractices.json` is the draft automation-proposal file the OpenSSF
    // badge site reads from the repository (see docs/bestpractices-json.md).
    // Because the site silently ignores unknown field names and invalid status
    // values, a typo'd criterion name or a misspelled status would make a
    // claim vanish without any error — the badge would show fewer "Met" rows
    // than the file intends. This guard makes the file's schema a CI
    // contract: it must parse, may only use canonical baseline-1 keys, and
    // may only carry status values the site understands.
    let raw = read(".bestpractices.json");
    let doc: serde_json::Value =
        serde_json::from_str(&raw).expect(".bestpractices.json must be valid JSON");
    let obj = doc
        .as_object()
        .expect(".bestpractices.json must be a JSON object");

    // Non-criteria fields the site accepts in any section, plus our internal
    // documentation comment (unknown keys are ignored by the site).
    let headers = [
        "name",
        "description",
        "license",
        "implementation_languages",
        "_comment",
    ];
    // Legal status values, case-insensitive with surrounding whitespace
    // stripped (site rule); `?`/`unknown` mean "no information" and are
    // ignored entirely by the site, so they are legal placeholders.
    let legal_statuses = ["met", "unmet", "n/a", "?", "unknown"];

    for (key, value) in obj {
        if let Some(criterion) = key.strip_suffix("_status") {
            assert!(
                is_canonical_claim_criterion(criterion),
                ".bestpractices.json: `{key}` is not a canonical baseline-1 or metal-passing criterion key"
            );
            let status = value
                .as_str()
                .unwrap_or_else(|| panic!(".bestpractices.json: `{key}` must be a string"));
            let norm = status.trim().to_ascii_lowercase();
            assert!(
                legal_statuses.contains(&norm.as_str()),
                ".bestpractices.json: `{key}` has illegal status value {status:?} \
                 (expected Met, Unmet, N/A, ? or unknown)"
            );
        } else if let Some(criterion) = key.strip_suffix("_justification") {
            assert!(
                is_canonical_claim_criterion(criterion),
                ".bestpractices.json: `{key}` is not a canonical baseline-1 or metal-passing criterion key"
            );
            assert!(
                value.is_string(),
                ".bestpractices.json: `{key}` must be a string"
            );
            // A justification without its paired status would be ignored by
            // the site and mislead the reviewer about the claim it supports.
            let status_key = format!("{criterion}_status");
            assert!(
                obj.contains_key(&status_key),
                ".bestpractices.json: `{key}` has no paired `{status_key}`"
            );
        } else {
            assert!(
                headers.contains(&key.as_str()),
                ".bestpractices.json: unexpected key `{key}` (not a canonical \
                 baseline-1 criterion field or allowed header)"
            );
        }
    }

    // Every concrete claim (Met/Unmet/N/A — anything except the ignored
    // unknown placeholders) must carry a non-empty justification, so a bare
    // "Met" without evidence cannot silently reach the review form.
    for (key, value) in obj {
        let Some(criterion) = key.strip_suffix("_status") else {
            continue;
        };
        let status = value.as_str().expect("status string checked above");
        let norm = status.trim().to_ascii_lowercase();
        if norm == "?" || norm == "unknown" {
            continue;
        }
        let just_key = format!("{criterion}_justification");
        let justification = obj
            .get(&just_key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert!(
            !justification.trim().is_empty(),
            ".bestpractices.json: `{key}` claims {status:?} but has no \
             non-empty `{just_key}`"
        );
    }

    // Complete coverage: every canonical baseline-1 criterion must carry a
    // status key. A control that silently disappears from the file would
    // revert to `?` on the badge site without any error.
    for criterion in BASELINE_1_CRITERIA {
        let status_key = format!("{criterion}_status");
        assert!(
            obj.contains_key(&status_key),
            ".bestpractices.json must answer every baseline-1 control; \
             missing `{status_key}`"
        );
    }

    // The evidence map must document the file and this very guard, so the
    // schema contract cannot be deleted without a conscious doc+test change.
    let map = read("docs/openssf-best-practices.md");
    assert!(
        map.contains(".bestpractices.json"),
        "docs/openssf-best-practices.md must reference .bestpractices.json"
    );
    assert!(
        map.contains("bestpractices_json_claims_are_schema_valid_and_canonical"),
        "docs/openssf-best-practices.md must list the .bestpractices.json guard"
    );
}

#[test]
fn ossf_baseline_1_gap_closures_are_pinned() {
    // The three baseline-1 gaps that kept .bestpractices.json at 21/24 are
    // closed and must stay closed: the develop ruleset has no bypass actors
    // (osps_ac_03_01), releases ship the license (osps_le_03_02), and the
    // README documents the project's repositories (osps_qa_04_01). Reverting
    // any of them would silently reopen a badge gap.
    let raw = read(".bestpractices.json");
    let doc: serde_json::Value =
        serde_json::from_str(&raw).expect(".bestpractices.json must be valid JSON");
    for criterion in ["osps_ac_03_01", "osps_le_03_02", "osps_qa_04_01"] {
        let status = doc
            .get(format!("{criterion}_status"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert_eq!(
            status, "Met",
            ".bestpractices.json must claim {criterion} as Met (gap closed)"
        );
        let justification = doc
            .get(format!("{criterion}_justification"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert!(
            !justification.trim().is_empty(),
            "{criterion} must carry a non-empty justification"
        );
    }

    // osps_ac_03_01: CONTRIBUTING.md and docs/security.md must keep stating
    // that the ruleset has no bypass actors (direct pushes blocked for every
    // actor, administrators included).
    let contributing = read("CONTRIBUTING.md");
    assert!(
        contributing.contains("no bypass actors"),
        "CONTRIBUTING.md must state the ruleset has no bypass actors"
    );
    let security = read("docs/security.md");
    assert!(
        security.contains("no bypass actors")
            && security.contains("cannot push to `develop` directly"),
        "docs/security.md must describe the no-bypass ruleset"
    );

    // osps_le_03_02: both release paths must copy the license into the
    // release assets before the checksum manifest is generated.
    for workflow in ["release.yml", "ci.yml"] {
        let wf = read(&format!(".github/workflows/{workflow}"));
        assert!(
            wf.contains("Ship the license alongside the release assets")
                && wf.contains("cp LICENSE release-assets/LICENSE"),
            "{workflow} must ship LICENSE as a release asset"
        );
    }

    // osps_qa_04_01: the README must keep the multi-repo list with status
    // and intent for each codebase.
    let readme = read("README.md");
    assert!(
        readme.contains("## 📚 Repositories"),
        "README must keep the Repositories section"
    );
    assert!(
        readme.contains("https://github.com/thoser666/Rivulet/wiki"),
        "README must list the wiki codebase"
    );
    assert!(readme.contains("Status & intent"));

    // The evidence map must document the closures and this guard.
    let map = read("docs/openssf-best-practices.md");
    for marker in [
        "osps_ac_03_01",
        "osps_le_03_02",
        "osps_qa_04_01",
        "ossf_baseline_1_gap_closures_are_pinned",
    ] {
        assert!(
            map.contains(marker),
            "docs/openssf-best-practices.md must mention {marker}"
        );
    }
}

#[test]
fn ossf_silver_gap_closures_are_pinned() {
    // Silver-tier repo-side gap closures (OpenSSF metal "silver" series): the
    // governance/conduct/roles documents, the README achievements block, the
    // DCO automation, and the regression-test policy must stay in place so the
    // corresponding criteria can be answered truthfully. Reverting any of
    // them silently reopens a badge gap.

    // governance / roles_responsibilities: GOVERNANCE.md documents the model,
    // roles, and decision-making.
    let gov = read("GOVERNANCE.md");
    for marker in [
        "# Rivulet Governance",
        "## Governance model",
        "## Roles and responsibilities",
        "### Maintainers",
        "### Contributors",
        "### Reviewers",
        "### Users",
        "## Decision making",
        "## Succession and bus factor",
    ] {
        assert!(gov.contains(marker), "GOVERNANCE.md must contain {marker}");
    }

    // code_of_conduct: the Contributor Covenant lives at the repo root (the
    // standard location GitHub surfaces on the front page).
    let coc = read("CODE_OF_CONDUCT.md");
    assert!(coc.contains("Contributor Covenant Code of Conduct"));
    assert!(coc.contains("contributor-covenant.org/version/2/1"));

    // documentation_achievements: the README front page hyperlinks the
    // OpenSSF best-practices project (badge + community-rule documents).
    let readme = read("README.md");
    assert!(
        readme.contains("bestpractices.dev/projects/14447"),
        "README must link the OpenSSF best-practices achievement"
    );
    assert!(
        readme.contains("## 🏆 Achievements"),
        "README must keep the Achievements section"
    );
    assert!(
        readme.contains("CODE_OF_CONDUCT.md") && readme.contains("GOVERNANCE.md"),
        "README must link the code of conduct and governance docs"
    );

    // dco: CONTRIBUTING documents the sign-off rule and the checker is wired
    // into CI and the local pre-push hook.
    let contributing = read("CONTRIBUTING.md");
    assert!(contributing.contains("Developer Certificate of Origin"));
    assert!(contributing.contains("developercertificate.org"));
    assert!(contributing.contains("Signed-off-by"));
    let dco_script = read("scripts/check-dco.py");
    for marker in ["SIGNOFF_RE", "--self-test", "Signed-off-by"] {
        assert!(
            dco_script.contains(marker),
            "scripts/check-dco.py must contain {marker}"
        );
    }
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("name: DCO (Signed-off-by)")
            && ci.contains("scripts/check-dco.py --base origin/develop"),
        "ci.yml must run the DCO check on PR branch commits"
    );
    let hook = read(".githooks/pre-push");
    assert!(
        hook.contains("scripts/check-dco.py"),
        "the pre-push hook must run the DCO check locally"
    );

    // regression_tests_added50: policy + tracking doc exists and is wired
    // into the Definition of Done and the PR template.
    let regression = read("docs/regression-testing.md");
    assert!(regression.contains("# Regression-Test Policy & Tracking"));
    assert!(regression.contains("regression_tests_added50"));
    let pr_template = read(".github/PULL_REQUEST_TEMPLATE.md");
    assert!(
        pr_template.contains("regression test")
            && pr_template.contains("Signed-off-by")
            && pr_template.contains("Definition of Done"),
        "the PR template must capture the regression-test and DCO requirements"
    );

    // access_continuity + bus_factor: GOVERNANCE.md documents the concrete
    // contingency plan (backup maintainer, credential handover, 1-week
    // recovery window).
    assert!(
        gov.contains("## Access continuity (bus factor)")
            && gov.contains("Backup maintainer")
            && gov.contains("Credential contingency")
            && gov.contains("Recovery window")
            && gov.contains("bus factor 1"),
        "GOVERNANCE.md must document the access-continuity plan"
    );

    // assurance_case: the dedicated assurance-case document exists and argues
    // the security requirements (threat model, trust boundaries, secure
    // design, common weaknesses).
    let assurance = read("docs/security/assurance-case.md");
    for marker in [
        "# Rivulet Assurance Case",
        "Threat model",
        "Trust boundaries",
        "Secure-design argument",
        "Common implementation weaknesses countered",
        "test_statement_coverage80",
    ] {
        assert!(
            assurance.contains(marker),
            "docs/security/assurance-case.md must contain {marker}"
        );
    }

    // test_statement_coverage80: the coverage gate script + CI job exist and
    // require >= 80 % statement coverage on rivulet-core.
    let gate = read("scripts/coverage-gate.sh");
    for marker in ["rivulet-core", "--fail-under-lines", "80"] {
        assert!(
            gate.contains(marker),
            "scripts/coverage-gate.sh must contain {marker}"
        );
    }
    assert!(
        ci.contains("name: Statement Coverage (rivulet-core >= 80%)")
            && ci.contains("bash scripts/coverage-gate.sh"),
        "ci.yml must run the coverage gate"
    );
    assert_aggregate_requires(&ci, "coverage");
    // The coverage job must install the same GStreamer *runtime* plugin
    // packages as the test job: the gate runs the real pipeline/e2e tests
    // under llvm-cov, and without x264enc/flvmux/mp4mux/etc. (dev headers
    // alone pull only gst-plugins-base) those tests panic on missing
    // factories ("software encoder unavailable", "pipeline must parse").
    let cov_job = ci
        .split("name: Statement Coverage (rivulet-core >= 80%)")
        .nth(1)
        .and_then(|s| s.split("name: Roadmap-Sync Check").next())
        .unwrap_or_default();
    for pkg in [
        "gstreamer1.0-plugins-base",
        "gstreamer1.0-plugins-good",
        "gstreamer1.0-plugins-bad",
        "gstreamer1.0-plugins-ugly",
        "gstreamer1.0-libav",
        "gstreamer1.0-tools",
    ] {
        assert!(
            cov_job.contains(pkg),
            "coverage job must install runtime plugin package {pkg} (dev headers alone cannot run pipeline tests)"
        );
    }

    // build_preserve_debug: the release profile preserves debug info (no
    // strip, no install -s) and documents it.
    let cargo = read("Cargo.toml");
    assert!(
        cargo.contains("Debug info is deliberately PRESERVED")
            && cargo.contains("build_preserve_debug"),
        "Cargo.toml must document that release debug info is preserved"
    );

    // The evidence map must document the closures and this guard.
    let map = read("docs/openssf-best-practices.md");
    for marker in [
        "ossf_silver_gap_closures_are_pinned",
        "GOVERNANCE.md",
        "CODE_OF_CONDUCT.md",
        "check-dco.py",
        "regression-testing.md",
        "assurance-case.md",
        "coverage-gate.sh",
        "build_preserve_debug",
    ] {
        assert!(
            map.contains(marker),
            "docs/openssf-best-practices.md must mention {marker}"
        );
    }
}

/// The metal-series passing criteria Rivulet claims as `Met` in
/// `.bestpractices.json` — the repo-evidenced subset. Behavioral criteria
/// (maintained, report_responses, know_secure_design, the crypto_* family,
/// vulnerabilities_fixed_60_days, ...) are deliberately NOT listed: they stay
/// unclaimed for the online questionnaire instead of being asserted from a
/// file. This list must exactly match the claimed `*_status` keys in the file.
const METAL_PASSING_CLAIMS: &[&str] = &[
    "description_good",
    "interact",
    "contribution",
    "contribution_requirements",
    "floss_license",
    "license_location",
    "documentation_basics",
    "sites_https",
    "discussion",
    "english",
    "repo_public",
    "repo_track",
    "repo_interim",
    "version_unique",
    "release_notes",
    "report_process",
    "report_tracker",
    "report_archive",
    "vulnerability_report_process",
    "vulnerability_report_private",
    "build",
    "test",
    "test_invocation",
    "test_policy",
    "warnings",
    "warnings_fixed",
    "static_analysis",
    "no_leaked_credentials",
    "delivery_mitm",
    "dynamic_analysis",
];

#[test]
fn bestpractices_metal_passing_claims_are_pinned() {
    // Every listed metal passing criterion must be claimed Met with evidence,
    // and no other metal passing criterion may carry a status key (adding or
    // removing a claim is a deliberate, reviewed change to this list).
    let raw = read(".bestpractices.json");
    let doc: serde_json::Value =
        serde_json::from_str(&raw).expect(".bestpractices.json must be valid JSON");
    let obj = doc
        .as_object()
        .expect(".bestpractices.json must be a JSON object");
    for criterion in METAL_PASSING_CLAIMS {
        let status_key = format!("{criterion}_status");
        let status = obj
            .get(&status_key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert_eq!(
            status, "Met",
            ".bestpractices.json must claim {criterion} (metal passing) as Met"
        );
        let just_key = format!("{criterion}_justification");
        let justification = obj
            .get(&just_key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert!(
            !justification.trim().is_empty(),
            "{criterion} must carry a non-empty justification"
        );
    }
    for key in obj.keys() {
        let Some(criterion) = key.strip_suffix("_status") else {
            continue;
        };
        if criterion.starts_with("osps_") {
            continue; // baseline-1 controls are pinned by the other guards
        }
        assert!(
            METAL_PASSING_CLAIMS.contains(&criterion),
            ".bestpractices.json claims `{key}` but {criterion} is not in the \
             METAL_PASSING_CLAIMS list (update the list deliberately)"
        );
    }

    // The evidence map must document the metal-series proposals and this
    // guard.
    let map = read("docs/openssf-best-practices.md");
    assert!(
        map.contains("metal") && map.contains("passing"),
        "docs/openssf-best-practices.md must cover the metal passing series"
    );
    assert!(
        map.contains("bestpractices_metal_passing_claims_are_pinned"),
        "docs/openssf-best-practices.md must list the metal-claims guard"
    );
}

#[test]
fn develop_ruleset_guard_proves_direct_pushes_are_blocked() {
    // OSPS-AC-03.01 must stay continuously verified, not merely documented:
    // the Ruleset Guard workflow re-reads the LIVE ruleset on every pull
    // request and after every push to develop, asserting there are no bypass
    // actors and the pull_request/status-check rules stay active. A real push
    // probe is avoided on purpose (a probe would land on develop exactly when
    // the ruleset is broken) and git push --dry-run never reaches GitHub's
    // server-side ruleset evaluation, so the read-only API check is the gate.
    let workflow = read(".github/workflows/ruleset-guard.yml");
    assert!(workflow.contains("name: Ruleset Guard"));
    assert!(
        workflow.contains("pull_request:"),
        "the guard must run on every pull request"
    );
    assert!(
        workflow.contains("branches: [develop]"),
        "the guard must re-verify after every push to develop"
    );
    assert!(
        workflow.contains("schedule:") && workflow.contains("cron:"),
        "a scheduled backstop must exist"
    );
    assert!(workflow.contains("workflow_dispatch:"));
    assert!(
        workflow.contains("permissions:") && workflow.contains("contents: read"),
        "the guard must be read-only so it is safe on fork PRs"
    );
    assert!(
        workflow.contains("scripts/check-develop-ruleset.py")
            && workflow.contains("GITHUB_STEP_SUMMARY"),
        "the workflow must run the ruleset checker and publish its summary"
    );

    // The checker itself must assert the invariants that implement "no direct
    // commits to the primary branch". The required-checks list is not a
    // blind literal pin: the script verifies every REQUIRED_CHECKS context
    // against the structured job names of the merge-gate workflows (PyYAML
    // parse, matrix expansion), so a rename on either side fails loudly
    // instead of drifting.
    let script = read("scripts/check-develop-ruleset.py");
    for marker in [
        "refs/heads/develop",
        "REQUIRED_RULES",
        "pull_request",
        "required_status_checks",
        "no bypass actors",
        "bypass_actors",
        "active",
        "Pinning-Tests",
        "OpenSSF Scorecard",
        "--self-test",
        // The job-name contract (structured YAML parsing instead of proxy
        // pins): the merge-gate contexts must be verified in-repo.
        "MERGE_GATE_WORKFLOWS",
        "verify_merge_gate_contract",
        "_expand_matrix_name",
        "merge_gate_contexts",
    ] {
        assert!(
            script.contains(marker),
            "check-develop-ruleset.py must contain {marker}"
        );
    }

    // The operator-facing docs must point at the guard.
    let security = read("docs/security.md");
    assert!(
        security.contains("scripts/check-develop-ruleset.py")
            && security.contains("ruleset-guard.yml"),
        "docs/security.md must document the Ruleset Guard"
    );
    let map = read("docs/openssf-best-practices.md");
    assert!(
        map.contains("check-develop-ruleset.py"),
        "docs/openssf-best-practices.md must mention the ruleset guard"
    );
}

#[test]
fn third_party_actions_are_pinned_to_full_commit_sha() {
    for name in WORKFLOWS {
        let content = read(&format!(".github/workflows/{name}"));
        for line in content.lines() {
            let Some(rest) = line.trim().strip_prefix("uses:") else {
                continue;
            };
            // Strip an optional inline `# version` comment before parsing.
            let action = rest.split('#').next().unwrap().trim();
            // Local reusable workflows (./...) are part of this repo and are
            // therefore pinned by definition; skip them.
            if action.starts_with("./") {
                continue;
            }
            let (_, refspec) = action.split_once('@').unwrap_or((action, ""));
            assert!(
                is_full_sha(refspec),
                "{name}: action `{action}` must be pinned to a full 40-char commit SHA"
            );
        }
    }
}

#[test]
fn reviewed_action_pins_are_used() {
    let mut all = String::new();
    for name in WORKFLOWS {
        all.push_str(&read(&format!(".github/workflows/{name}")));
        all.push('\n');
    }
    for (action, version) in PINNED_ACTIONS {
        assert!(
            all.contains(action),
            "workflows must pin `{action}` (upstream {version})"
        );
    }
}

#[test]
fn dependabot_updates_pinned_github_actions() {
    // Dependabot is what keeps the SHA pins from going stale: it opens a PR
    // that updates both the commit SHA and the `# vX.Y.Z` comment. Without this
    // entry the pins would freeze forever and only catch up manually.
    let config = read(".github/dependabot.yml");
    let marker = "package-ecosystem: \"github-actions\"";
    let idx = config
        .find(marker)
        .expect("dependabot.yml must configure the github-actions ecosystem");
    let entry = &config[idx..];
    assert!(
        entry.contains("directory: \"/\""),
        "the github-actions entry must scan the repo root"
    );
    // Daily, not weekly: the blocking `stale_pins` gate (see
    // `stale_pin_checker_blocks_prs_via_a_dedicated_gate_job`) reddens every
    // open PR whose pin is behind upstream. A weekly window would leave the
    // whole fleet stale-gated for up to seven days after an upstream release.
    assert!(
        entry.contains("interval: \"daily\""),
        "the github-actions entry must have a daily schedule so the blocking\n\
         stale_pins gate cannot stay red for a week after an upstream release"
    );
    // One grouped PR for all action bumps. Without grouping, each per-action
    // PR still carries the *other* stale pins in its merge ref, so with the
    // blocking gate none of them could ever go green (multi-pin deadlock).
    assert!(
        entry.contains("groups:") && entry.contains("patterns:"),
        "the github-actions entry must group all bumps into one PR, otherwise\n\
         per-action PRs deadlock against the blocking stale_pins gate"
    );
    assert!(
        !config.contains("package-ecosystem: \"cargo\""),
        "Dependabot must not duplicate Renovate's Cargo update ownership"
    );
}

#[test]
fn renovate_owns_grouped_cargo_updates() {
    let config = read("renovate.json");
    assert!(config.contains("\"enabledManagers\": [\"cargo\"]"));
    assert!(config.contains("\":dependencyDashboard\""));
    assert!(config.contains("\"groupName\": \"Rust dependencies\""));
    assert!(config.contains("\"dependencyDashboardApproval\": true"));
    assert!(
        !config.contains("github-actions"),
        "Renovate must not compete with Dependabot for GitHub Actions pins"
    );
}

#[test]
fn action_pin_reference_doc_is_in_sync() {
    // `docs/ci-action-pins.md` is the human-readable map from SHA to upstream
    // version used when reviewing Dependabot PRs. It must stay in lockstep with
    // the reviewed pins enforced here, so each (SHA, version) pair has to be
    // listed together on a single table row.
    let doc = read("docs/ci-action-pins.md");
    for (action, version) in PINNED_ACTIONS {
        let sha = action
            .split_once('@')
            .map(|(_, sha)| sha)
            .expect("pinned action must carry a SHA");
        let on_one_row = doc
            .lines()
            .any(|line| line.contains(sha) && line.contains(version));
        assert!(
            on_one_row,
            "docs/ci-action-pins.md must map {action} to {version} on a single row"
        );
    }
}

#[test]
fn action_pin_table_is_generated_and_checked() {
    let doc = read("docs/ci-action-pins.md");
    assert!(
        doc.contains("<!-- action-pins-table:start -->")
            && doc.contains("<!-- action-pins-table:end -->"),
        "the pin table must be delimited by the generation markers"
    );
    let generator = read("scripts/generate-action-pins.py");
    assert!(
        generator.contains("action-pins-table:start")
            && generator.contains("action-pins-table:end"),
        "generate-action-pins.py must own the table markers"
    );
    assert!(
        generator.contains("--check"),
        "generate-action-pins.py must support --check mode"
    );
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("generate-action-pins.py"),
        "CI must run generate-action-pins.py --check to catch table drift"
    );
}

#[test]
fn stale_pin_checker_is_wired_up() {
    // Dependabot only runs on its own schedule; this checker closes the gap by
    // comparing every pinned SHA against upstream tags/branches on demand.
    let checker = read("scripts/check-action-pins.py");
    assert!(
        checker.contains("git ls-remote"),
        "check-action-pins.py must resolve SHAs via git ls-remote"
    );
    assert!(
        checker.contains("refs/tags/") && checker.contains("refs/heads/"),
        "check-action-pins.py must distinguish tag-pinned and branch-pinned actions"
    );
    assert!(
        checker.contains("latest") && checker.contains("semver"),
        "check-action-pins.py must compare against the latest stable release"
    );
    assert!(
        checker.contains("outdated in v") && checker.contains("newer major"),
        "check-action-pins.py must report same-major and newer-major staleness separately"
    );
    assert!(
        checker.contains("--fail-on-major"),
        "check-action-pins.py must offer --fail-on-major to make major gaps fatal"
    );
    assert!(
        checker.contains("--json") && checker.contains("json.dumps"),
        "check-action-pins.py must offer a --json machine-readable mode"
    );
    // Two-segment release tags (SignPath's `v2.3`/`v3.0`) must be treated as
    // valid semver with an implicit .0 patch — a 3-segment-only regex
    // reported "no stable semver tags found" and failed the nightly stale-pin
    // job even though the pin was exactly the latest tag (regression pinned
    // via semver_key).
    assert!(
        checker.contains("def semver_key"),
        "check-action-pins.py must parse two-segment semver tags via semver_key"
    );
    assert!(
        checker.contains("--comment") && checker.contains("render_comment"),
        "check-action-pins.py must offer a --comment Markdown notification mode"
    );
    assert!(
        checker.contains("timeout=30"),
        "check-action-pins.py must bound upstream lookups"
    );
    let nightly = read(".github/workflows/nightly.yml");
    assert!(
        nightly.contains("check-action-pins.py"),
        "the nightly workflow must run the stale-pin checker daily"
    );
    assert!(
        nightly.contains("GITHUB_STEP_SUMMARY"),
        "the nightly workflow must publish the comment to the step summary"
    );
    assert!(
        nightly.contains("--fail-on-major"),
        "the nightly workflow must treat newer-major gaps as fatal (--fail-on-major)"
    );
    // `dtolnay/rust-toolchain` is pinned to the rolling `stable` *branch*.
    // Dependabot cannot propose updates for a branch (there is no release),
    // so the checker is the only thing that sees the tip moving. Treating that
    // as a stale pin reddened the nightly after every upstream push — twice in
    // three weeks, 8+ days each (#173) — even though the pinned SHA still
    // fixes the action code and the compiler is pinned by rust-toolchain.toml.
    // It must therefore be reported as its own `branch-drift` status and stay
    // informational unless the caller opts in with --fail-on-branch-drift.
    assert!(
        checker.contains("\"branch-drift\""),
        "check-action-pins.py must report a moved branch pin as its own branch-drift status"
    );
    assert!(
        checker.contains("def fatal_count"),
        "check-action-pins.py must decide what is fatal in one place shared by the exit code and the comment"
    );
    assert!(
        checker.contains("--fail-on-branch-drift"),
        "check-action-pins.py must offer --fail-on-branch-drift to make branch drift fatal on demand"
    );
    assert!(
        checker.contains("if fail_on_branch_drift:")
            && checker.contains("total = summary[\"errors\"] + summary[\"outdated\"]"),
        "branch drift must only enter the fatal count behind --fail-on-branch-drift"
    );
    // The comment must not claim green while the job fails, so the drift-aware
    // renderer has to receive both flags instead of hardcoding the old verdict.
    assert!(
        checker.contains("render_comment(results, summary, fail_on_major, fail_on_branch_drift)"),
        "render_comment must take both flags so the step summary agrees with the exit code"
    );
    assert!(
        !nightly.contains("--fail-on-branch-drift"),
        "the nightly must not opt into fatal branch drift; the drift is informational there"
    );
    let toolchain = read("rust-toolchain.toml");
    assert!(
        toolchain.contains("channel = \"1.98.0\""),
        "the compiler must stay pinned in rust-toolchain.toml, independently of the action's rolling branch"
    );
}

/// The blocking stale-pin gate in `.github/workflows/ci.yml`.
///
/// It used to be an advisory step (`continue-on-error: true`, no
/// `--fail-on-major`): visible on every push/PR but never able to redden one.
/// That left a real hole — a release cut between Dependabot's last run and the
/// merge (e.g. `github/codeql-action` v4.39.1) only reddened the *nightly*, up
/// to 24h later, after the stale pin was already on `develop`.
///
/// It is now a dedicated job that runs the checker with the same fatal flags
/// as the nightly, so an outdated pin fails the PR *while it is still open*.
/// The nightly keeps running the same gate for schedule/dispatch runs; this
/// test pins the CI-side contract.
///
/// Branch drift stays non-fatal here: a rolling branch (e.g.
/// `dtolnay/rust-toolchain@stable`) moving upstream is reported but must not
/// block a PR, because the pinned SHA still fixes the action code and the
/// compiler is pinned by `rust-toolchain.toml`.
#[test]
fn stale_pin_checker_blocks_prs_via_a_dedicated_gate_job() {
    let ci = read(".github/workflows/ci.yml");
    const JOB_ID: &str = "stale_pins:";
    let start = ci
        .find(JOB_ID)
        .unwrap_or_else(|| panic!("ci.yml must contain a job id {JOB_ID:?}"));
    // Slice the job body: from the job id to the next top-level job key.
    let rest = &ci[start + JOB_ID.len()..];
    // Find the next line indented at *exactly* two spaces (the next top-level
    // job key or section), skipping deeper-indented body lines like
    // `\n    name:` (four spaces), which would otherwise truncate immediately.
    let mut end = None;
    let mut search = 0;
    while let Some(found) = rest[search..].find("\n  ") {
        let at = search + found;
        let after_two_spaces = at + 3; // skip "\n" + "  "
        let next_byte = rest.as_bytes().get(after_two_spaces).copied();
        if matches!(next_byte, Some(b) if b != b' ' && b != b'#') {
            end = Some(at + 1);
            break;
        }
        search = at + 1;
    }
    let end = end.expect("stale_pins must be followed by another job");
    let job = &rest[..end];

    // The job must actually run the checker with the nightly's fatal flags.
    assert!(
        job.contains("python3 scripts/check-action-pins.py --fail-on-major"),
        "the stale_pins gate must run check-action-pins.py with --fail-on-major"
    );
    assert!(
        !job.contains("continue-on-error"),
        "the stale_pins gate must be able to redden a PR (no continue-on-error)"
    );
    assert!(
        job.contains("GITHUB_STEP_SUMMARY"),
        "the stale_pins gate must still publish its report to the step summary"
    );
    assert!(
        job.contains("set -o pipefail"),
        "the stale_pins gate must keep the checker's exit status instead of tee's"
    );
    // Branch drift must not become a second, accidental blocker in the gate.
    assert!(
        !job.contains("--fail-on-branch-drift"),
        "the stale_pins gate must not treat branch drift as fatal"
    );
    // The old advisory step must be gone — nothing may re-assert
    // continue-on-error around the checker any more.
    assert!(
        !ci.contains("Report stale action pins (advisory)"),
        "the advisory step must be gone; the gate job replaces it"
    );

    // The nightly keeps its own fatal gate for scheduled runs.
    let nightly = read(".github/workflows/nightly.yml");
    assert!(
        nightly.contains("--fail-on-major") && !nightly.contains("--fail-on-branch-drift"),
        "the nightly must remain the fatal gate (--fail-on-major, no --fail-on-branch-drift)"
    );

    // The docs must describe the gate, not the retired advisory report.
    let doc = read("docs/ci-action-pins.md");
    assert!(
        doc.contains("stale_pins") && doc.contains("ci.yml"),
        "docs/ci-action-pins.md must document the blocking stale_pins gate in ci.yml"
    );
}

/// The launcher marks in the scene-device picker are drawn by us, and this
/// test freezes that decision.
///
/// Shipping the vendors' actual logos is not a free choice, which is why the
/// icons are original geometry instead:
///
/// * **Epic** — its *Trademark Usage Guidelines (Non-Licensee)* require
///   express written permission before any logo use.
/// * **Valve** — the Steam Branding Guidelines require the logo to "stand
///   alone and may not be combined with any object, including but not
///   limited to other logos", which a row of launcher logos violates.
/// * **Blizzard**, **EA** and **CD PROJEKT** gate logo use behind their own
///   brand-guideline or media-contact process.
///
/// So the guard pins both halves of the contract: the marks exist and are
/// painted from geometry, and no third-party logo file is embedded anywhere
/// in the GUI. Dropping in a `steam_logo.png` would fail CI.
#[test]
fn launcher_marks_are_self_designed_and_embed_no_vendor_logos() {
    let icons = read("rivulet-gui/src/launcher_icons.rs");
    for needle in [
        "pub enum GlyphShape",
        "pub struct LauncherGlyph",
        "pub fn launcher_glyph",
        "pub fn heuristic_glyph",
        "pub fn paint_glyph",
        "pub const ICON_SIZE",
        // Painted geometry, not rasterised assets.
        "painter.rect_filled",
        "painter.circle_filled",
        "painter.line",
    ] {
        assert!(
            icons.contains(needle),
            "launcher_icons.rs must pin {needle}"
        );
    }

    // The licensing rationale must stay in the file: it is the reason the
    // marks are hand-drawn, and a future contributor needs it before they
    // "just drop in the real logo".
    for rationale in [
        "express written permission",
        "stand",
        "alone",
        "brand-guideline",
    ] {
        assert!(
            icons.contains(rationale),
            "launcher_icons.rs must keep documenting the licensing rationale ({rationale})"
        );
    }

    // No vendor logo asset may be embedded anywhere in the GUI crate.
    let gui_dir = repo_file("rivulet-gui/src");
    let mut offenders = Vec::new();
    for entry in fs::read_dir(&gui_dir).unwrap_or_else(|e| panic!("read_dir: {e}")) {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        for banned in [
            "steam_logo",
            "epic_logo",
            "gog_logo",
            "origin_logo",
            "battlenet_logo",
            "ea_logo",
        ] {
            if source.contains(banned) {
                offenders.push(format!("{}: {banned}", path.display()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "the GUI must not embed vendor logo assets (found {})",
        offenders.join(", ")
    );

    // And the picker must actually paint the marks, not merely define them.
    let gui = read("rivulet-gui/src/app.rs");
    for needle in [
        "fn scene_device_group_icon",
        "fn draw_scene_device_group_icon",
        "launcher_icons::paint_glyph",
        "launcher_icons::launcher_glyph",
        "launcher_icons::heuristic_glyph",
        "launcher_icons::ICON_SIZE",
    ] {
        assert!(
            gui.contains(needle) || icons.contains(needle),
            "missing {needle}"
        );
    }
    let main = read("rivulet-gui/src/main.rs");
    assert!(
        main.contains("mod launcher_icons;"),
        "main.rs must register the launcher_icons module"
    );
}

#[test]
fn apt_parity_checker_is_wired_up() {
    // The nightly build broke for over a week because `libasound2-dev` was
    // added to ci.yml's Linux dependency steps but never mirrored into
    // nightly.yml — nothing compared the two lists. The apt-parity checker
    // must exist, cover both the clippy (exact set) and build_and_test
    // (set-with-CI-only-exceptions) steps, and be wired into both the CI
    // Lints job and the pre-push fast-guard stage. It parses the workflows
    // structurally (PyYAML, steps located by their structured `name:` field
    // inside jobs/steps), not by text-slicing between step headings.
    let checker = read("scripts/check-apt-parity.py");
    for marker in [
        "CI_ONLY_BUILD_PACKAGES",
        "Install GStreamer dependencies for clippy",
        "Install Linux dependencies (if applicable)",
        "--self-test",
        "--json",
        // Structured parsing contract (not proxy text slicing).
        "import yaml",
        "def workflow_steps",
        "def collect_from_data",
        "yaml.safe_load",
        // Repo-wide coverage: the guard must keep checking every workflow
        // that installs apt packages, not only ci.yml vs nightly.yml.
        "EXTRA_WORKFLOWS",
        "build-package",
        "security",
        "fuzz-deep",
        "flatpak-build",
        "distribution-readiness",
    ] {
        assert!(
            checker.contains(marker),
            "check-apt-parity.py must contain {marker}"
        );
    }
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("scripts/check-apt-parity.py --self-test"),
        "ci.yml must run the apt-parity self-test"
    );
    let hook = read(".githooks/pre-push");
    assert!(
        hook.contains("check-apt-parity.py --self-test"),
        ".githooks/pre-push must run the apt-parity self-test"
    );
}

#[test]
fn beta_gate_checker_is_wired_up() {
    // The Beta-Gate (README → Roadmap) is the criteria list that gates leaving
    // alpha. The checker must evaluate all six criteria and CI must publish the
    // result to the step summary on every push.
    let checker = read("scripts/check-beta-gate.py");
    assert!(
        checker.contains("M1 – Solid Recording") && checker.contains("M3 – Streaming"),
        "check-beta-gate.py must evaluate the M1 and M3 roadmap criteria"
    );
    assert!(
        checker.contains("Platform parity") && checker.contains("Windows/macOS feature parity"),
        "check-beta-gate.py must evaluate the platform-parity (M5) criterion"
    );
    assert!(
        checker.contains("REQUIRED_SECRETS") && checker.contains("WINDOWS_CERT_BASE64"),
        "check-beta-gate.py must check the code-signing secrets"
    );
    assert!(
        checker.contains("actions/runs") && checker.contains("conclusion"),
        "check-beta-gate.py must check the latest CI run on develop"
    );
    assert!(
        checker.contains("release-blocker"),
        "check-beta-gate.py must check for open release-blocker issues"
    );
    assert!(
        checker.contains("--json")
            && checker.contains("json.dumps")
            && checker.contains("--comment")
            && checker.contains("render_comment"),
        "check-beta-gate.py must offer --json and --comment output modes"
    );
    assert!(
        checker.contains("--fail"),
        "check-beta-gate.py must offer --fail to turn unmet criteria into exit 1"
    );
    // SignPath auto-signing notice: once all four SIGNPATH_* secrets exist,
    // the beta-gate dashboard must announce that the next release signs
    // automatically — so the maintainer learns the good news from CI, not
    // from reading workflow YAML. The notice must be logic-tested (self-test)
    // and CI must run that self-test.
    assert!(
        checker.contains("def signpath_note")
            && checker.contains("signs automatically")
            && checker.contains("--self-test"),
        "check-beta-gate.py must expose the SignPath notice with a self-test"
    );
    // The build matrix must be read structurally (PyYAML
    // jobs/strategy/matrix parse with a documented line-based fallback), not
    // by scanning `os: [...]` text — a matrix renamed into a different key
    // or moved into a reusable workflow must fail the parity check loudly.
    assert!(
        checker.contains("def ci_platforms")
            && checker.contains("strategy")
            && checker.contains("matrix")
            && checker.contains("def _ci_platforms_lines")
            && checker.contains("--print-platforms"),
        "check-beta-gate.py must parse the build matrix structurally and publish it          through `--print-platforms`, which ci_pinning reads from there"
    );

    // The gate itself lives in the roadmap; the README must define it.
    let readme = read("README.md");
    assert!(
        readme.contains("### Beta-Gate"),
        "README must contain the Beta-Gate section"
    );

    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("check-beta-gate.py"),
        "the CI workflow must run the beta-gate checker"
    );
    assert!(
        ci.contains("check-beta-gate.py --self-test"),
        "CI must run the beta-gate checker self-test"
    );
    assert!(
        ci.contains("GITHUB_STEP_SUMMARY"),
        "the CI workflow must publish the beta-gate result to the step summary"
    );
}

#[test]
fn code_signing_automation_is_wired_up() {
    // Issue #50: release packages are signed when the matching secrets are
    // configured (Windows Authenticode, macOS codesign + notarization, Linux
    // GPG). This pins the whole surface so a signing regression (removed
    // secret, dropped e2e job, missing doc) fails CI instead of silently
    // shipping unsigned packages.
    let build = read(".github/workflows/build-package.yml");
    assert!(
        build.contains("WINDOWS_CERT_BASE64") && build.contains("WINDOWS_CERT_PASSWORD"),
        "build-package.yml must read the Windows signing secrets"
    );
    assert!(
        build.contains("MACOS_CERT_BASE64")
            && build.contains("APPLE_ID")
            && build.contains("APPLE_APP_PASSWORD")
            && build.contains("APPLE_TEAM_ID"),
        "build-package.yml must read the macOS signing secrets"
    );
    assert!(
        build.contains("LINUX_GPG_PRIVATE_KEY") && build.contains("linux_enabled"),
        "build-package.yml must gate Linux GPG signing on LINUX_GPG_PRIVATE_KEY"
    );
    assert!(
        build.contains("Sign Linux AppImage with GPG")
            && build.contains("packaging/linux/sign-gpg.sh"),
        "build-package.yml must run the Linux GPG signing script"
    );
    assert!(
        build.contains("AppImage.asc"),
        "build-package.yml must upload the detached .asc signature"
    );

    // SignPath Foundation path: all four secrets gated, pinned action,
    // upload -> submit -> copy-back round trips, precedence over PFX.
    for secret in [
        "SIGNPATH_API_TOKEN",
        "SIGNPATH_ORGANIZATION_ID",
        "SIGNPATH_PROJECT_SLUG",
        "SIGNPATH_SIGNING_POLICY_SLUG",
    ] {
        // Static message on purpose: interpolating the secret name into the
        // panic message trips CodeQL's clear-text-logging rule.
        assert!(
            build.contains(secret) && build.contains(&format!("${secret}")),
            "build-package.yml must read and gate every SignPath secret"
        );
    }
    assert!(
        build.contains("signpath/github-action-submit-signing-request@f6fab66967157cd0cb21458b70a4dcf0d0c273eb"),
        "build-package.yml must pin the SignPath action to the reviewed SHA"
    );
    assert!(
        build.contains("wait-for-completion: true") && build.contains("output-artifact-directory"),
        "SignPath submits must wait for completion and download the signed artifact"
    );
    assert!(
        build.contains("steps.signpath-upload-exe.outputs.artifact-id")
            && build.contains("steps.signpath-upload-msi.outputs.artifact-id"),
        "SignPath submits must consume the uploaded artifact ids"
    );
    assert!(
        build.contains("Copy-Item \"signpath-signed/exe/rivulet-gui.exe\"")
            && build.contains("Copy-Item \"signpath-signed/msi/rivulet-windows-x86_64.msi\""),
        "signed EXEs and MSI must be copied back into staging"
    );
    assert!(
        build.contains("steps.signing.outputs.signpath_enabled != 'true'"),
        "PFX steps must be skipped when the SignPath path is active (precedence)"
    );
    // The permissions block must NOT grant `actions:`: GitHub rejects a
    // workflow_call file with that top-level permission at startup (bisected
    // startup_failure), and on public repos the default token can download
    // artifacts without it. Match the YAML mapping, not prose that mentions it.
    let has_actions_read = build.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("actions:") && trimmed.contains("read")
    });
    assert!(
        !has_actions_read,
        "build-package.yml must not set permissions.actions: read (GitHub rejects it in reusable workflows at startup)"
    );

    let signpath_check = read("scripts/test-signpath-config.py");
    assert!(
        signpath_check.contains("f6fab66967157cd0cb21458b70a4dcf0d0c273eb")
            && signpath_check.contains("signpath_enabled")
            && signpath_check.contains("--self-test"),
        "test-signpath-config.py must pin the action SHA and offer --self-test"
    );

    // The paste-in artifact configuration (SignPath portal setup) must stay
    // in sync with what the workflow actually uploads: a ZIP with exactly
    // the three EXEs, plus the MSI as a whole-file request. If either side
    // changes, this pin forces the other to change with it.
    let signpath_config = read("packaging/signpath/artifact-configuration.xml");
    assert!(
        signpath_config.contains("http://signpath.io/artifact-configuration/v1"),
        "artifact-configuration.xml must use the SignPath v1 schema namespace"
    );
    assert!(
        signpath_config.contains("<zip-file>") && signpath_config.contains("<msi-file>"),
        "artifact-configuration.xml must define both request shapes (EXE ZIP + MSI)"
    );
    for exe in ["rivulet-gui.exe", "rivulet.exe", "rivulet-updater.exe"] {
        assert!(
            build.contains(&format!("staging/{exe}"))
                && signpath_config.contains(&format!("path=\"{exe}\"")),
            "SignPath artifact configuration and workflow upload must both cover the EXEs"
        );
    }
    assert!(
        build.contains("staging/rivulet-windows-x86_64.msi"),
        "build-package.yml must upload the MSI for SignPath signing"
    );
    assert!(
        signpath_config.contains("name=\"version\"") && signpath_config.contains("required=\"true\""),
        "artifact-configuration.xml must declare the version parameter the workflow passes on every submit"
    );
    assert!(
        !build.contains("artifact-configuration-slug"),
        "submit steps rely on automatic artifact-configuration selection; if slugs are pinned, update the portal setup docs"
    );

    let beta_gate = read("scripts/check-beta-gate.py");
    assert!(
        beta_gate.contains("SIGNPATH_API_TOKEN")
            && beta_gate.contains("WINDOWS_SIGNPATH_SECRETS")
            && beta_gate.contains("windows_signing_satisfied"),
        "check-beta-gate.py must accept the SignPath set as Windows signing"
    );

    let e2e = read(".github/workflows/signing-e2e.yml");
    assert!(
        e2e.contains("Linux GPG signing") && e2e.contains("packaging/linux/test-gpg-signing.sh"),
        "signing-e2e.yml must smoke-test Linux GPG signing without secrets"
    );

    let sign_script = read("packaging/linux/sign-gpg.sh");
    assert!(
        sign_script.contains("LINUX_GPG_PRIVATE_KEY")
            && sign_script.contains("LINUX_GPG_PASSPHRASE")
            && sign_script.contains("detach-sign"),
        "sign-gpg.sh must require the key secret and produce detached signatures"
    );

    let doc = read("docs/code-signing.md");
    // Static message on purpose: a `{secret}` format arg would flow the
    // secret name into a format sink, which CodeQL flags as secret logging.
    for secret in [
        "WINDOWS_CERT_BASE64",
        "WINDOWS_CERT_PASSWORD",
        "MACOS_CERT_BASE64",
        "MACOS_CERT_PASSWORD",
        "APPLE_ID",
        "APPLE_APP_PASSWORD",
        "APPLE_TEAM_ID",
        "LINUX_GPG_PRIVATE_KEY",
        "LINUX_GPG_PASSPHRASE",
        "SIGNPATH_API_TOKEN",
        "SIGNPATH_ORGANIZATION_ID",
        "SIGNPATH_PROJECT_SLUG",
        "SIGNPATH_SIGNING_POLICY_SLUG",
    ] {
        assert!(
            doc.contains(secret),
            "docs/code-signing.md must document every code-signing secret"
        );
    }
    assert!(
        doc.contains("packaging/linux/sign-gpg.sh")
            && doc.contains("packaging/macos/sign-notarize.sh")
            && doc.contains("packaging/windows/sign.ps1")
            && doc.contains("signpath/github-action-submit-signing-request"),
        "docs/code-signing.md must reference all signing scripts and the SignPath action"
    );
    assert!(
        doc.contains("packaging/signpath/artifact-configuration.xml"),
        "docs/code-signing.md must point to the paste-in artifact configuration"
    );
    assert!(
        doc.contains("Hash-based vs. file-based"),
        "docs/code-signing.md must document the hash-vs-file-based distinction"
    );

    let readme = read("README.md");
    assert!(
        readme.contains("docs/code-signing.md")
            && readme.contains("LINUX_GPG_PRIVATE_KEY")
            && readme.contains("SIGNPATH_API_TOKEN"),
        "README must link the code-signing doc and document the Linux GPG + SignPath secrets"
    );
}

#[test]
fn dependabot_auto_merge_workflow_is_wired_up() {
    // Since 2026-12-02 GitHub blocks pull_request_target by default in public
    // repositories (startup_failure with zero jobs), so auto-merge must run
    // from workflow_run after CI completes. It gets a write-capable token and
    // therefore must never check out or execute PR code.
    let wf = read(".github/workflows/dependabot-auto-merge.yml");
    // Ignore comments: a security gate only counts when it is in executable
    // workflow code, not when it is mentioned in a comment.
    let code = wf
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("pull_request_target"),
        "auto-merge must not use pull_request_target: GitHub blocks it by default in public repositories"
    );
    assert!(
        code.contains("workflow_run:")
            && code.contains("workflows: [CI]")
            && code.contains("types: [completed]"),
        "auto-merge must run after CI completes via workflow_run so it gets a write-capable token"
    );
    for gate in [
        "github.event.workflow_run.event == 'pull_request'",
        "github.event.workflow_run.conclusion == 'success'",
        "github.event.workflow_run.head_repository.full_name == github.repository",
        "startsWith(github.event.workflow_run.head_branch, 'dependabot/')",
    ] {
        assert!(code.contains(gate), "auto-merge must gate on `{gate}`");
    }
    assert!(
        code.contains("dependabot[bot]") && code.contains("user.login"),
        "auto-merge must verify the PR author is dependabot[bot]"
    );
    assert!(
        code.contains(".base.ref == \"develop\"")
            && code.contains(".head.repo.full_name == $repo")
            && code.contains(".head.sha == $sha")
            && code.contains("--arg sha \"$HEAD_SHA\"")
            && code.contains("--arg repo \"$GITHUB_REPOSITORY\""),
        "auto-merge must only target same-repo develop PRs whose head is the CI-tested commit"
    );
    assert!(
        code.contains("HEAD_SHA: ${{ github.event.workflow_run.head_sha }}"),
        "auto-merge must use the CI-tested workflow_run head commit"
    );
    assert!(
        code.contains(
            "gh pr merge --auto --squash --match-head-commit \"$HEAD_SHA\" \"$pr_url\""
        ),
        "auto-merge must enable auto-merge for the CI-tested head commit so GitHub merges after required checks pass"
    );
    assert!(
        !code.contains("gh pr review --approve"),
        "auto-merge must not attempt bot approval, which GitHub Actions tokens reject"
    );
    assert!(
        code.contains("secrets.GITHUB_TOKEN"),
        "auto-merge must authenticate with the workflow token"
    );
    assert!(
        code.contains("contents: write") && code.contains("pull-requests: write"),
        "auto-merge must keep contents: write and pull-requests: write; gh pr merge --auto needs both"
    );
    let security = read("docs/security.md");
    assert!(
        security.contains("Alert #100")
            && security.contains("Alert #101")
            && security.contains("dismissed as *won't fix*")
            && security.contains("the workflow can enable auto-merge without"),
        "docs/security.md must document the Alert #100/#101 dismissal and its revisit condition"
    );
    assert!(
        security.contains("| #101 | `TokenPermissionsID` | `won't fix` |")
            && security
                .contains("text-missing:.github/workflows/dependabot-auto-merge.yml:contents: write"),
        "the dismissed-alert register must re-check Alert #101 so the accepted write scope cannot drift silently"
    );
    assert!(
        !code.contains("actions/checkout") && !code.contains("git checkout"),
        "workflow_run auto-merge has write scope and must never check out PR code"
    );
}

#[test]
fn rist_receiver_smoke_is_wired_up() {
    let workflow = read(".github/workflows/ci.yml");
    assert!(workflow.contains("name: RIST Receiver Smoke"));
    assert!(workflow.contains("name: Build RIST smoke image for diagnostics"));
    assert!(
        workflow.contains("docker build --pull=true -t rivulet-rist-smoke:ci docker/rist-smoke")
    );
    let inspect = workflow
        .find("name: Inspect RIST plugin")
        .expect("RIST inspection step");
    let build = workflow
        .find("name: Build RIST smoke image for diagnostics")
        .expect("RIST diagnostic image build");
    assert!(
        build < inspect,
        "the diagnostic image must be built before it is inspected"
    );
    assert!(workflow.contains("rist-receiver-smoke.sh"));
    let smoke_script = read("scripts/rist-receiver-smoke.sh");
    assert!(smoke_script.contains("ristsrc"));
    assert!(smoke_script.contains("gst-launch-1.0 -e"));
    assert!(smoke_script.contains("identity silent=false dump=true"));
    assert!(smoke_script.contains("received_buffers"));
    assert!(smoke_script.contains("[[:xdigit:]]{8}"));
    assert!(smoke_script.contains("hexadecimal buffer dump"));
    assert!(!smoke_script.contains("gst-launch-1.0.0"));
    assert!(smoke_script.contains("address="));
    assert!(smoke_script.contains("timeout --signal=TERM --kill-after=5s 30s"));
    assert!(smoke_script.contains("did not remain running"));
    let smoke = read("scripts/rist-receiver-smoke.sh");
    assert!(!smoke.contains("ristsink uri="));
    assert!(smoke.contains("h264parse ! mpegtsmux alignment=7 !"));
    assert!(smoke.contains("rtpmp2tpay"));
    assert!(smoke.contains("ristsink"));
    assert!(smoke.contains("sender_status"));
    assert!(smoke.contains("-ne 124"));
    assert!(!smoke.contains("application/x-rtp"));
    let checker = read("scripts/check-rist-pipeline.py");
    assert!(checker.contains("RIST pipeline contract OK"));
}

#[test]
fn obs_websocket_smoke_is_wired_up() {
    let workflow = read(".github/workflows/ci.yml");
    assert!(workflow.contains("name: OBS WebSocket Smoke"));
    let smoke_job = workflow
        .find("name: OBS WebSocket Smoke")
        .expect("OBS WebSocket smoke job");
    let aggregate = workflow.find("    name: CI").expect("CI aggregate job");
    assert!(
        smoke_job < aggregate,
        "the OBS WebSocket smoke job must run before the CI aggregate"
    );
    assert!(
        workflow.contains("cargo test -p rivulet-obs-websocket --test client_smoke -- --nocapture"),
        "CI must run the real-client smoke test against the server"
    );
    assert_aggregate_requires(&workflow, "obs_websocket_smoke");
    // The smoke must drive the server over a real loopback TCP connection.
    let smoke = read("rivulet-obs-websocket/tests/client_smoke.rs");
    assert!(smoke.contains("real (non-mock) WebSocket client"));
    assert!(smoke.contains("ws://127.0.0.1:{port}"));
    // Regression: the accept loop runs a non-blocking listener and accepted
    // sockets on Windows inherit that mode, which made tungstenite's handshake
    // read fail intermittently (`Protocol(HandshakeIncomplete)`) under
    // parallel test load. Blocking must be restored **before** the handshake.
    let server = read("rivulet-obs-websocket/src/server.rs");
    let accept = server
        .split_once("fn run_session")
        .map(|(_, rest)| rest)
        .expect("run_session must exist");
    let handshake = accept
        .find("tungstenite::accept_hdr")
        .expect("accept_hdr call");
    let blocking = accept
        .find("set_nonblocking(false)")
        .expect("set_nonblocking call");
    assert!(
        blocking < handshake,
        "set_nonblocking(false) must come before accept_hdr"
    );
    // The auth-close smoke must use the same retry as TestClient::connect so a
    // transient handshake drop cannot flake it.
    assert!(smoke.contains("fn connect_with_retry"));
    // Handshake-under-load must stay covered permanently: the parallel burst
    // test connects many clients at once and requires every one plus a fresh
    // client afterwards to complete Hello/Identify and a request round-trip.
    assert!(smoke.contains("fn parallel_clients_all_complete_handshake_under_load"));
    assert!(smoke.contains("const CLIENTS: usize = 24;"));
    assert!(smoke.contains("std::sync::Barrier"));
    assert!(smoke.contains("TestClient::connect(port, None)"));
}

#[test]
fn m6_remote_companion_is_wired_up_and_pinned() {
    // The M6 mobile & HTTP remote companion (issue #99) is a real network
    // surface: CI must smoke it, the docs must ship it, and the security
    // contract (LAN bind requires a password, remote stream control requires
    // explicit permission) is the point of the feature.
    let workflow = read(".github/workflows/ci.yml");
    assert!(workflow.contains("name: Remote Companion Smoke"));
    let smoke_job = workflow
        .find("name: Remote Companion Smoke")
        .expect("Remote Companion smoke job");
    let aggregate = workflow.find("    name: CI").expect("CI aggregate job");
    assert!(
        smoke_job < aggregate,
        "the Remote Companion smoke job must run before the CI aggregate"
    );
    assert!(
        workflow
            .contains("cargo test -p rivulet-obs-websocket --test companion_smoke -- --nocapture"),
        "CI must run the companion smoke test against the real server"
    );
    assert_aggregate_requires(&workflow, "remote_companion_smoke");
    // The crate must expose the companion surface the GUI wires up: a config,
    // a running handle, and the widened bind + permission options on the obs
    // server.
    let lib = read("rivulet-obs-websocket/src/lib.rs");
    assert!(lib.contains("COMPANION_DEFAULT_PORT"));
    assert!(lib.contains("pub mod companion"));
    let server = read("rivulet-obs-websocket/src/server.rs");
    assert!(server.contains("pub fn start_with_options"));
    assert!(server.contains("BindAddress::All"));
    assert!(server.contains("allow_remote_stream_control"));
    // The permission gate refuses stream start/stop on a LAN bind unless
    // explicitly allowed (the page may switch scenes and record without it).
    assert!(server.contains("STREAM_CONTROL_DENIED_COMMENT"));
    assert!(server.contains("RequestType::StartStream"));
    assert!(server.contains("RequestType::StopStream"));
    // The smoke itself must cover denial AND the existence of the LAN
    // surfaces: binding to 0.0.0.0 without a password is an error.
    let smoke = read("rivulet-obs-websocket/tests/companion_smoke.rs");
    assert!(smoke.contains("lan_bind_without_permission_denies_stream_control"));
    assert!(smoke.contains("lan_bind_with_permission_allows_stream_control"));
    assert!(smoke.contains("lan_bind_refuses_to_start_without_a_password"));
    assert!(smoke.contains("missing_authentication_is_rejected_when_auth_required"));
    assert!(smoke.contains("BindAddress::All"));
    // The GUI must offer the companion settings and reconcile the page
    // server, and the Settings section labels must exist in both locales.
    let app = read("rivulet-gui/src/app.rs");
    assert!(app.contains("reconcile_remote_companion"));
    assert!(app.contains("fn start_remote_companion"));
    // The companion settings i18n keys are pinned in the shared feature-i18n
    // parity test at the end of this file.
    // The docs and the roadmap must reflect the feature (README M6 bullet).
    let readme = read("README.md");
    assert!(readme.contains("Mobile & HTTP remote companion"));
    assert!(readme.contains("docs/remote-companion.md"));
    let doc = read("docs/remote-companion.md");
    assert!(doc.contains("remote companion"));
}

#[test]
fn discord_presence_tracks_record_state_from_every_view() {
    // The Discord adapter must stay in sync with recording/streaming
    // transitions regardless of which view is open: the per-frame reconcile
    // call lives in the ui() entry next to the other reconcilers, NOT only
    // inside the Stream view's draw code. Reverting this lets the presence
    // freeze on "Ready" while the user records from the Record view.
    let gui = read("rivulet-gui/src/app.rs");
    assert!(gui.contains("fn sync_discord_presence"));
    assert!(gui.contains("fn current_presence_status"));
    // The frame-level call must sit INSIDE the ui() entry body, after the
    // reconcile block anchor (fn ui( ... self.reconcile_midi();), NOT merely
    // inside the Stream view's draw_presence_status. Both calls may coexist;
    // the ui() one is what keeps Record-view toggles in sync.
    let ui_fn = gui
        .find("fn ui(&mut self, ui: &mut egui::Ui")
        .expect("ui() entry");
    let body: &str = &gui[ui_fn..];
    assert!(
        body.contains("self.reconcile_midi();"),
        "reconcile block must exist in ui() as the anchor"
    );
    assert!(
        body.contains("self.sync_discord_presence();"),
        "per-frame presence sync must live in the ui() reconcile block"
    );
}

#[test]
fn discord_app_id_retirement_chain_is_guarded() {
    // Rationiertes Update der offiziellen App-ID: die Retirement-Kette
    // (konfigurierte ID → offizieller Default → Adapter aus) muss im Core
    // als zentrale Helper existieren und von der GUI benutzt werden. Das
    // Updater-Manifest ist die Release-Payload selbst — ein ID-Wechsel wird
    // über einen DEFAULT_CLIENT_ID-Bump + Release-Notes-Eintrag ausgerollt.
    let discord = read("rivulet-core/src/discord.rs");
    let chain_helpers = discord.contains("pub fn effective_client_id")
        && discord.contains("pub fn effective_large_image_key");
    assert!(
        chain_helpers,
        "the fallback-chain helpers must exist in the core module"
    );

    let gui = read("rivulet-gui/src/app.rs");
    let chain_wired = gui.contains("effective_client_id(Some(&client_id))")
        && gui.contains("effective_large_image_key(Some(&large_image))");
    assert!(
        chain_wired,
        "the adapter reconcile must resolve ids through the fallback chain"
    );

    // The rotation procedure must stay documented in the versioned docs so
    // the runbook travels with the code that implements it.
    let docs = read("docs/activity-status.md");
    assert!(
        docs.contains("## Runbook: rotating the official application id")
            && docs.contains("DEFAULT_CLIENT_ID")
            && docs.contains("SET_ACTIVITY delivered"),
        "activity-status.md must keep the id-rotation runbook (code bump, \
         release-notes text, verification steps)"
    );
}

/// Consolidates the retired Discord-surface pins (issue #231 phase 3):
/// official defaults + empty-id migration, error-state priority, payload
/// validation warnings, reconnect, client-id validation, OBS-style assets, and
/// the exposed connection state. The client-id/eframe-restore pins live in
/// discord_settings_surface_is_pinned; the behavior-level pins that must stay
/// separate (per-frame ui() sync and the app-id retirement chain) remain as
/// their own tests.
#[test]
fn discord_presence_surface_is_pinned() {
    // Zero-config Rich Presence: the core config must default to the official
    // application id (validated snowflake) plus the official logo asset key,
    // and the GUI must start with those defaults and migrate restores with an
    // empty persisted id to them (custom ids stay untouched).
    let discord = read("rivulet-core/src/discord.rs");
    assert!(
        discord.contains("pub const DEFAULT_CLIENT_ID: &str = \"1544027006847680532\";"),
        "the official application id must be the shipped default"
    );
    assert!(
        discord.contains("pub const DEFAULT_LARGE_IMAGE_KEY: &str = \"rivulet_logo\";"),
        "the official logo asset key must be the shipped default"
    );
    assert!(
        discord.contains("large_image_key: Some(DEFAULT_LARGE_IMAGE_KEY.to_owned())"),
        "DiscordPresenceConfig::default must enable the logo"
    );

    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains(
            "discord_presence_client_id: rivulet_core::discord::DEFAULT_CLIENT_ID.to_owned()"
        ),
        "a fresh install must start with the official client id"
    );
    assert!(
        gui.contains("fn restore_from_storage")
            && gui.contains("Discord client id was empty - applying the official default"),
        "the restore path must migrate empty persisted ids to the default"
    );

    // PresenceActivity::Error must be produced by the presence status logic
    // when the engine reported a failure (last_error set), take priority over
    // the activity labels, and never leak the raw error text. Streaming starts
    // must clear a stale error so the status recovers.
    assert!(gui.contains("PresenceActivity::Error"));
    assert!(
        gui.contains("fn current_presence_activity"),
        "error must have priority in current_presence_activity"
    );
    assert!(
        gui.contains("// Clear a stale error so a new stream starts"),
        "streaming starts must clear last_error"
    );
    // The privacy guarantee lives in the presence payload builder.
    let presence = read("rivulet-core/src/presence.rs");
    assert!(presence.contains("PresenceActivity::Error"));
    assert!(presence.contains("Self::Error => \"presence_error\""));
    // The presence_error key is pinned in the shared feature-i18n parity
    // test at the end of this file.

    // Regression: Discord rejected a SET_ACTIVITY containing an empty string
    // with `4000: "..." is not allowed to be empty` (verified live), silently
    // dropping the whole status update. The payload validator plus the
    // exhaustive wire-contract test must stay wired so such 4000 rejections
    // surface locally in CI instead of on a live Discord client.
    // The reusable pre-wire validator encodes the documented rules.
    assert!(discord.contains("pub enum PayloadIssue"));
    assert!(discord.contains("pub fn validate_set_activity_payload"));
    assert!(discord.contains("FieldTooLong"));
    assert!(discord.contains("InvalidAssetKey"));
    // The serializer must filter implausible asset keys, never send them
    // verbatim (Discord silently drops the image, no error).
    assert!(discord.contains("key.trim().len() <= 64"));
    // The exhaustive contract test serializes every payload variant and
    // asserts the wire output satisfies all three rules.
    assert!(discord.contains("every_payload_variant_conforms_to_discord_rules_on_the_wire"));
    assert!(discord.contains("empty state on the wire"));
    assert!(discord.contains("text.len() <= 128"));
    assert!(discord.contains("implausible large_image on the wire"));
    // CI runs the contract check as a dedicated, named step.
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("Discord payload contract check")
            && ci.contains("cargo test -p rivulet-core --lib payload"),
        "CI must expose a dedicated Discord payload contract check"
    );
    // The Settings UI must warn immediately on Apply: the payload validator
    // runs next to the client-id check and both warnings render with the
    // error palette, in both locales.
    assert!(gui.contains("fn apply_discord_payload_validation"));
    assert!(gui.contains("discord_payload_warning"));
    assert!(gui.contains("discord_payload_error_field_too_long"));
    assert!(gui.contains("discord_payload_error_asset_key"));
    // The payload-warning keys are pinned in the shared feature-i18n parity
    // test at the end of this file.
    // The docs must describe the rules and the 4000 rejection.
    let docs = read("docs/activity-status.md");
    assert!(
        docs.contains("128 characters") && docs.contains("4000"),
        "activity-status.md must document the payload rules and the 4000 rejection"
    );

    // The Stream view must offer a one-click reconnect when the adapter is
    // not connected, and the flag must force a fresh worker + handshake in
    // the reconcile (no app restart needed).
    assert!(gui.contains("discord_reconnect_requested: bool"));
    assert!(
        gui.contains("self.discord_client_id_dirty || self.discord_reconnect_requested"),
        "reconnect must trigger the same rebuild path as a client-id change"
    );
    let draw = gui
        .split_once("fn draw_presence_status")
        .map(|(_, rest)| rest)
        .expect("draw_presence_status must exist");
    assert!(draw.contains("discord_reconnect"));
    assert!(draw.contains("!is_connected"));
    assert!(draw.contains("self.discord_reconnect_requested = true;"));
    // The behavior test must stay wired.
    assert!(gui.contains("discord_presence_reconnect_rebuilds_the_adapter"));
    // The reconnect label key is pinned in the shared feature-i18n parity
    // test at the end of this file.

    // Settings must validate the client id format on Apply and warn instead
    // of silently accepting a mistyped id (which would keep the adapter off).
    assert!(discord.contains("pub fn validate_client_id"));
    assert!(discord.contains("pub enum ClientIdError"));
    assert!(discord.contains("ClientIdError::NotNumeric"));
    assert!(discord.contains("ClientIdError::Length"));
    // The validator must be unit-tested in the core.
    assert!(discord.contains("client_id_validation_accepts_realistic_snowflakes"));
    assert!(discord.contains("client_id_validation_rejects_non_numeric_values"));

    assert!(gui.contains("fn apply_discord_client_id"));
    assert!(gui.contains("validate_client_id(self.discord_presence_client_id.trim())"));
    assert!(gui.contains("discord_client_id_warning"));
    // Behavior test must stay wired.
    assert!(gui.contains("discord_client_id_validation_blocks_invalid_apply_and_warns"));
    // The client-id error keys are pinned in the shared feature-i18n parity
    // test at the end of this file.

    // Like OBS, the activity card should render the app artwork (large image
    // from the Discord Developer Portal) instead of the generic placeholder
    // icon. The first card line (`details`) is the dynamic composed title
    // "Rivulet · <localized status>" so small hover cards identify Rivulet
    // even when they do not render the registration title; the app word is
    // deliberately NOT duplicated into the game slot (`state`) or the assets.
    let presence = read("rivulet-core/src/presence.rs");
    assert!(
        presence.contains("let state = match game"),
        "the game name must live in state (second card line)"
    );
    assert!(
        presence.contains("let details = format!(\"Rivulet · {label}\")"),
        "details must be the composed title \"Rivulet · <status>\""
    );
    assert!(discord.contains("large_image_key: Option<String>"));
    assert!(discord.contains("struct ActivityAssets"));
    assert!(discord.contains("#[serde(rename = \"large_image\")]"));
    // The key is mirrored to small_image (member list) alongside large_image
    // (profile card) so the same uploaded asset replaces the placeholder in
    // both places; Discord renders small_image in the member list.
    assert!(discord.contains("#[serde(rename = \"small_image\")]"));
    assert!(discord.contains("small_image: key,"));
    // Wire-level coverage: assets attached when configured, absent otherwise.
    assert!(discord.contains("set_activity_attaches_large_image_when_configured"));
    // Discord rejects an empty string field (4000: "..." is not allowed to be
    // empty, verified live), so `state` must be omitted when there is no game
    // name instead of being sent empty; `details` always carries the label.
    assert!(
        discord.contains("details: String") && discord.contains("!status.state.trim().is_empty()"),
        "empty state must be omitted, never sent as an empty string"
    );
    assert!(discord.contains("empty_state_is_omitted_not_sent_empty"));
    assert!(gui.contains("discord_presence_large_image"));
    assert!(gui.contains("discord_large_image"));
    // The artwork key must survive the eframe persistence round trip.
    assert!(gui.contains("discord_presence_large_image, \"rivulet_logo\""));

    // Regression: the presence worker used to swallow IPC failures silently,
    // so the GUI showed the desired status while Discord displayed only the
    // plain "Playing Rivulet" game card. The core log contract is unit-tested
    // at the origin in rivulet-core/src/discord.rs
    // (worker_logs_ipc_failures_and_deliveries_and_flips_connection_state); the
    // GUI surfacing is covered by
    // discord_presence_connection_state_is_surfaced_in_the_stream_view there.
    assert!(
        gui.contains("p.connection_state()"),
        "Stream view must poll the real connection state"
    );
    assert!(gui.contains("discord_conn_off"));
    assert!(gui.contains("discord_conn_connected"));
    // The connection-state keys are pinned in the shared feature-i18n parity
    // test at the end of this file.
}

#[test]
fn discord_settings_surface_is_pinned() {
    // Bug regression: `save()` wrote the full app (including the Discord
    // application id) under eframe::APP_KEY, but nothing ever read the value
    // back — every launch started from Default and silently dropped ALL
    // persisted settings. The startup path must restore from storage and
    // re-attach the live engine/CLI values.
    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains("fn restore_from_storage"),
        "a storage restore helper must exist"
    );
    assert!(
        gui.contains("eframe::get_value::<RivuletApp>(storage?, eframe::APP_KEY)"),
        "restore must read via eframe::get_value under APP_KEY"
    );
    // The constructor must actually wire the restore in (not just define it).
    let new_fn = gui
        .split_once("pub fn new(")
        .map(|(_, rest)| rest)
        .expect("RivuletApp::new must exist");
    assert!(
        new_fn.contains("Self::restore_from_storage(cc.storage)"),
        "new() must call restore_from_storage with cc.storage"
    );
    assert!(
        new_fn.contains("restored.engine = app.engine;"),
        "restored state must keep the live engine"
    );
    assert!(
        new_fn.contains("restored.no_frame_timeout"),
        "restored state must keep the CLI no-frame timeout"
    );
    // The regression test that guarantees the round trip must stay wired.
    assert!(gui.contains("discord_client_id_survives_eframe_storage_round_trip"));
    assert!(gui.contains("impl eframe::Storage for MemoryStorage"));
    // A fresh install must start with the official client id, and the restore
    // path must migrate empty persisted ids to the official default
    // (custom ids stay untouched).
    assert!(
        gui.contains(
            "discord_presence_client_id: rivulet_core::discord::DEFAULT_CLIENT_ID.to_owned()"
        ),
        "a fresh install must start with the official client id"
    );
    assert!(
        gui.contains("Discord client id was empty - applying the official default"),
        "the restore path must migrate empty persisted ids to the default"
    );
}

#[test]
fn presence_legend_lists_every_state_with_a_tooltip() {
    // The Stream view renders a legend: one row per state with an explanatory
    // tooltip, highlighting the active row. The i18n tables must translate
    // every tooltip key in both locales (parity test enforces key agreement).
    let presence = read("rivulet-core/src/presence.rs");
    assert!(presence.contains("pub const fn all() -> [PresenceActivity; 6]"));
    assert!(presence.contains("pub const fn tooltip_i18n_key"));
    let gui = read("rivulet-gui/src/app.rs");
    let draw = gui
        .split_once("fn draw_presence_status")
        .map(|(_, rest)| rest)
        .expect("draw_presence_status must exist");
    assert!(draw.contains("presence_legend"));
    assert!(draw.contains("for activity in PresenceActivity::all()"));
    assert!(draw.contains("activity.tooltip_i18n_key()"));
    assert!(draw.contains("response.on_hover_text(tip)"));
    // The six tooltip keys are pinned in the shared feature-i18n parity test
    // at the end of this file.
    // The operator-facing docs must document all six states with their labels
    // and transitions so the model cannot drift from the documented contract.
    let docs = read("docs/activity-status.md");
    assert!(
        docs.contains("## State reference"),
        "docs must have the state table"
    );
    for (de, en) in [
        ("Bereit", "Ready"),
        ("Aufnahme", "Recording"),
        ("Streamt", "Streaming"),
        ("Aufnahme + Stream", "Recording + streaming"),
        ("Pausiert", "Paused"),
        ("Fehler", "Error"),
    ] {
        assert!(
            docs.contains(de) && docs.contains(en),
            "docs must document both labels ({de}/{en})"
        );
    }
    // The documented transition language (arrows) signals the table is alive.
    assert!(docs.contains("Transitions out"));
}

#[test]
fn midi_mapping_is_wired_into_gui_and_ci() {
    // The hardware-free mapping/parse core lives in rivulet-core::midi.
    let midi_core = read("rivulet-core/src/midi.rs");
    assert!(midi_core.contains("pub struct MidiMapping"));
    assert!(midi_core.contains("pub struct MidiPresetLibrary"));
    assert!(midi_core.contains("pub fn parse_midi"));
    assert!(midi_core.contains("pub enum MidiAction"));
    // The GUI owns the midir device bridge.
    let gui_cargo = read("rivulet-gui/Cargo.toml");
    assert!(gui_cargo.contains("midir"), "GUI must depend on midir");
    let gui = read("rivulet-gui/src/app.rs");
    assert!(gui.contains("fn reconcile_midi"));
    assert!(gui.contains("fn apply_midi_action"));
    assert!(
        gui.contains("midi_section"),
        "Settings must expose the MIDI section"
    );
    // (the matching i18n keys are pinned in the shared feature-i18n parity
    // test at the end of this file)
    // Learn mode + per-device presets are part of the MIDI configuration UI.
    assert!(gui.contains("midi_learn"), "Learn mode must be wired up");
    assert!(
        gui.contains("midi_presets"),
        "Device presets must be wired up"
    );
    // Linux needs the ALSA dev headers to build midir; CI must install them
    // in both the test and the release package workflow.
    let workflow = read(".github/workflows/ci.yml");
    assert!(
        workflow.contains("libasound2-dev"),
        "CI must install libasound2-dev for the midir ALSA backend"
    );
    let release = read(".github/workflows/build-package.yml");
    assert!(
        release.contains("libasound2-dev"),
        "Release builds must install libasound2-dev for the midir ALSA backend"
    );
    // The i18n catalogs must cover the MIDI section (incl. learn/presets) in
    // both locales — pinned in the shared feature-i18n parity test at the end
    // of this file.
}

#[test]
fn adaptive_bitrate_live_change_diagnostics_are_wired_up() {
    let runtime = read("rivulet-core/src/stream_runtime.rs");
    let engine = read("rivulet-core/src/lib.rs");
    let docs = read("docs/m3-streaming-quality-gate.md");
    assert!(runtime.contains("pub struct BitrateChange"));
    assert!(runtime.contains("last_change_info"));
    assert!(engine.contains("pub fn last_bitrate_change"));
    assert!(docs.contains("last_bitrate_change()"));
}

#[test]
fn rust_toolchain_is_pinned_for_local_and_ci_parity() {
    // rustfmt output differs between compiler versions (the 0.65.0-alpha.100
    // window failed CI because rustfmt 1.9.0 collapsed a long `contains()`
    // line that the CI runner's older rustfmt wanted wrapped). A repo-root
    // rust-toolchain.toml pins the toolchain for EVERY cargo invocation in
    // any checkout, so local and CI formatting can never diverge again.
    let pinned = read("rust-toolchain.toml");
    assert!(
        pinned.contains("channel = \"1.98.0\""),
        "the toolchain channel must be pinned to an exact version"
    );
    assert!(
        pinned.contains("components = [\"rustfmt\", \"clippy\"]"),
        "rustfmt and clippy must ship with the pinned toolchain"
    );
    // CI installs the same toolchain through the pinned dtolnay action; the
    // rust-toolchain.toml channel keeps `cargo fmt`/`clippy` on that exact
    // version instead of whatever `stable` resolves to that day.
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("components: rustfmt, clippy"),
        "CI must keep installing rustfmt + clippy for the lints job"
    );
}

#[test]
fn wiki_repo_doc_link_audit_is_wired_up() {
    // Wiki pages link to three drifting kinds of targets: other wiki pages,
    // the versioned repo docs (GitHub serves them with HTTP 200 even when
    // the #anchor is gone), and external URLs. The auditor validates all
    // three — interwiki pages + anchors, repo-doc files + GitHub heading
    // slugs, external URL reachability — runs in the scheduled wiki workflow
    // against origin/develop, and is part of the local sync smoke.
    let auditor = read("scripts/audit-wiki-links.py");
    assert!(
        auditor.contains("github_slug") && auditor.contains("heading_anchors"),
        "the auditor must reproduce GitHub's heading-anchor slugs"
    );
    assert!(
        auditor.contains("url_reachable") && auditor.contains("--skip-external"),
        "the auditor must check external URL reachability with an offline skip"
    );
    assert!(
        auditor.contains("in_code_fence"),
        "template/example links inside code fences must be ignored"
    );
    let workflow = read(".github/workflows/wiki-translations.yml");
    assert!(
        workflow.contains("scripts/audit-wiki-links.py")
            && workflow.contains("--develop-from-origin"),
        "the wiki workflow must run the full link audit"
    );
    let smoke = read("scripts/wiki-sync-smoke.sh");
    assert!(
        smoke.contains("audit-wiki-links.py") && smoke.contains("WIKI_LINK_AUDIT_EXTRA"),
        "the local sync smoke must include the full link audit (offline override)"
    );
    // The audit runs in both directions: wiki -> repo docs (forward) and
    // repo docs -> wiki (backwards). Deep wiki links from repo docs must
    // resolve to real pages + heading anchors, and backticked page
    // references must not drift from the canonical page names.
    assert!(
        auditor.contains("--check-repo-docs"),
        "the auditor must support the backwards repo-docs audit mode"
    );
    assert!(
        auditor.contains("WIKI_LINK_RE") && auditor.contains("page_key"),
        "the auditor must validate deep wiki links and fuzzy page-name drift"
    );
    assert!(
        workflow.contains("--check-repo-docs"),
        "the wiki workflow must also audit repo docs for wiki references"
    );
    assert!(
        smoke.contains("--check-repo-docs"),
        "the local sync smoke must include the backwards repo-docs audit"
    );
}

#[test]
fn docs_freshness_is_ci_enforced() {
    // "Wiki and user manual (all languages) always current" is enforced by
    // three mechanisms; this guard pins them so they cannot silently rot:
    //
    // 1. The user guide must cover the shipped feature surface (nav views
    //    + major features) — checked by the freshness script against the
    //    GUI source of truth (AppView) and a required-topics list.
    // 2. Wiki locale pairs are configurable (--locales) so adding a language
    //    extends checking without touching the script.
    // 3. Repo docs mirrored in the wiki get a staleness report (--stale,
    //    optional --strict) in the weekly AND per-PR wiki job.
    let freshness = read("scripts/check-user-guide-freshness.py");
    for marker in [
        "enum AppView",
        "REQUIRED_TOPICS",
        "--self-test",
        "docs/user-guide.md",
    ] {
        assert!(
            freshness.contains(marker),
            "user-guide freshness script must provide {marker}"
        );
    }
    // Feature topics are derived automatically from the GUI i18n keys, so a
    // new GUI feature extends the doc check without editing the script.
    for marker in [
        "derive_required_topics",
        "MIN_KEYS_PER_TOPIC",
        "GENERIC_PREFIXES",
        "LABEL_OVERRIDES",
        "TOPIC_ALIASES",
        ".tr(?:_fmt)?",
    ] {
        assert!(
            freshness.contains(marker),
            "user-guide freshness script must auto-derive topics ({marker})"
        );
    }
    // The guide must actually cover every AppView variant and feature topic.
    let guide = read("docs/user-guide.md");
    for view in [
        "Record",
        "Mixer",
        "Scenes",
        "Stream",
        "Assistant",
        "Settings",
    ] {
        assert!(
            guide.contains(view),
            "user guide navigation must mention the {view} view"
        );
    }
    assert!(
        guide.contains("Hilfe"),
        "user guide must document the Help entry (AppView::Help)"
    );
    for topic in [
        "Multistream",
        "Auto-Clip",
        "MIDI",
        "Discord",
        "obs-websocket",
        "Sprache",
    ] {
        assert!(guide.contains(topic), "user guide must document {topic}");
    }
    // Locale list configurable for future languages.
    let pair_check = read("scripts/check-wiki-translations.py");
    assert!(
        pair_check.contains("--locales") && pair_check.contains("--self-test"),
        "wiki pair check must accept a configurable locale list and self-test"
    );
    // Staleness report is wired into the workflow (weekly + PR).
    let auditor = read("scripts/audit-wiki-links.py");
    assert!(
        auditor.contains("--stale") && auditor.contains("mirrors"),
        "the auditor must support the staleness report with an explicit mirror map"
    );
    let workflow = read(".github/workflows/wiki-translations.yml");
    assert!(
        workflow.contains("pull_request") && workflow.contains("docs/**"),
        "the wiki job must also run on PRs touching docs"
    );
    assert!(
        workflow.contains("--stale"),
        "the wiki job must run the staleness report"
    );
    // The freshness script runs in CI (its own job, self-tested).
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("check-user-guide-freshness.py"),
        "CI must run the user-guide freshness check"
    );
}

#[test]
fn resource_efficiency_gate_is_wired_up() {
    let checker = read("scripts/resource-efficiency-check.py");
    let fixture = read("scripts/resource-efficiency-sample.json");
    let ci = read(".github/workflows/ci.yml");
    assert!(checker.contains("MAX_CPU_DELTA_PERCENT"));
    assert!(checker.contains("MAX_MEMORY_GROWTH_MB"));
    assert!(checker.contains("MAX_FRAME_TIME_REGRESSION_PERCENT"));
    assert!(fixture.contains("schema_version"));
    assert!(fixture.contains("p95_frame_time_ms"));
    assert!(fixture.contains("one_percent_low_fps"));
    assert!(ci.contains("resource-efficiency-check.py"));
}

#[test]
fn release_workflow_publishes_current_source_onto_release_branch() {
    let workflow = read(".github/workflows/release.yml");
    assert!(
        workflow.contains("bash scripts/release-branch.sh \"$RELEASE_BRANCH\""),
        "release workflow must reconcile the release branch via scripts/release-branch.sh"
    );

    let script = read("scripts/release-branch.sh");
    assert!(
        script.contains("git fetch origin \"$BRANCH\"")
            && script.contains("git show-ref --verify --quiet \"refs/remotes/origin/$BRANCH\"")
            && script.contains("git merge-base --is-ancestor \"$REMOTE_TIP\" HEAD")
            && script.contains("DEST=\"refs/heads/$BRANCH\"")
            && script.contains("git push origin \"HEAD:$DEST\"")
            && script.contains("git push --force-with-lease origin \"HEAD:$DEST\""),
        "release-branch.sh must publish current HEAD onto the release branch, \
         fast-forwarding when the remote is at/behind HEAD and force-with-lease \
         overwriting a divergent/stale tip so a release always builds current source"
    );
    assert!(
        !script.contains("git push origin \"HEAD:$BRANCH\""),
        "every push must use the fully-qualified refs/heads/ destination: newer git \
         versions reject an unqualified destination when pushing HEAD (\"The destination \
         you provided is not a full refname\")"
    );
}

#[test]
fn release_gate_includes_build_and_chore_commits() {
    let workflow = read(".github/workflows/release.yml");
    assert!(
        workflow.contains("'^(feat|fix|build|chore|ci)(\\(.*\\))?!?:'"),
        "release.yml must treat build/chore/ci commits as releasable so packaging, \
         housekeeping and CI changes ship without a manual workflow dispatch"
    );

    let script = read("scripts/release-version.sh");
    // Bound the needle so the assert line stays under rustfmt's max_width in
    // every toolchain version (CI rustfmt and local rustfmt must agree).
    let build_rule =
        "build:*|build\\(*\\):*|chore:*|chore\\(*\\):*|ci:*|ci\\(*\\):*) HAS_BUILD=true";
    assert!(
        script.contains(build_rule),
        "release-version.sh must classify build/chore/ci commits as releasable"
    );
    assert!(
        script.contains("HAS_BUILD\" == true"),
        "release-version.sh must bump the patch version for build/chore-only ranges"
    );
    assert!(
        script.contains("No feat/fix/build/chore/ci commits"),
        "release-version.sh must keep the version when only non-releasable \
         commits (docs/test/style) exist, matching the workflow gate"
    );
}

#[test]
fn develop_required_checks_have_stable_job_names() {
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("name: Pinning-Tests")
            && ci.contains("cargo test -p rivulet-core --test ci_pinning")
            && ci.contains("name: CI")
            && ci.contains(
                "needs: [lints, beta_gate, build_and_test, pinning_tests, srt_receiver_smoke, rist_receiver_smoke, obs_websocket_smoke, remote_companion_smoke, render_smoke, resource_metrics, fuzz_smoke, coverage, roadmap_sync]"
            ),
        "CI must expose dedicated Pinning-Tests and aggregate CI checks"
    );

    let security = read(".github/workflows/security.yml");
    assert!(
        security.contains("name: CodeQL (${{ matrix.language }})")
            && security.contains("name: Dependency Review")
            && security.contains("name: Security")
            && security.contains("needs: [codeql, dependency-review, cargo_audit, cargo_deny]"),
        "security.yml must expose stable CodeQL, Dependency Review, and Security check names"
    );
    let scorecard = read(".github/workflows/scorecard.yml");
    assert!(
        scorecard.contains("name: OpenSSF Scorecard"),
        "scorecard.yml must expose a stable OpenSSF Scorecard check name"
    );
}

#[test]
fn roadmap_sync_check_keeps_docs_and_milestones_aligned() {
    // The milestone sequence is owned by GitHub (canonical `M<n> – Title`
    // names). The checker must (1) compare the README overview table, the
    // gates-doc resource rows/sections, and the live GitHub milestones, and
    // (2) be wired into CI as its own stable check with issues read access.
    let checker = read("scripts/check-roadmap-sync.py");
    for marker in [
        "def parse_readme_table",
        "def parse_gates",
        "def local_checks",
        "def github_checks",
        "def fetch_milestones",
        "milestones?state=all&per_page=100",
        "--self-test",
        "--fixture",
    ] {
        assert!(checker.contains(marker), "checker must expose {marker}");
    }
    // The checker must know the structural contracts it validates: README
    // rows carry a badge id that must point at the GitHub milestone with the
    // same title, and gates sections are required from M2 onward (M0/M1
    // predate the gates document).
    assert!(checker.contains("FIRST_GATE_SECTION = 2"));
    assert!(checker.contains("no GitHub milestone is titled"));
    assert!(checker.contains("badge points at"));
    assert!(checker.contains("missing a `### M<n>:` quality-gate section"));

    let readme = read("README.md");
    // Overview table rows must use the full canonical milestone names so the
    // live GitHub title comparison cannot silently pass on shortened labels.
    assert!(readme.contains("M4 – Advanced Output & Capture"));
    assert!(readme.contains("M8 – Embeddable Engine & API"));
    assert!(readme.contains("M11 – Extensible UI & Plugin Platform"));
    let gates = read("docs/milestone-quality-gates.md");
    assert!(gates.contains("### M11: Extensible UI and Plugin Platform"));

    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("name: Roadmap-Sync Check")
            && ci.contains("scripts/check-roadmap-sync.py --self-test")
            && ci.contains("python3 scripts/check-roadmap-sync.py")
            && ci.contains("issues: read"),
        "CI must run the roadmap-sync checker with issues read access"
    );
    assert_aggregate_requires(&ci, "roadmap_sync");
}

#[test]
fn distribution_readiness_workflow_is_opt_in_and_dry_run_first() {
    let workflow = read(".github/workflows/distribution-readiness.yml");
    assert!(
        workflow.contains("workflow_dispatch:")
            && workflow.contains("type: choice")
            && workflow.contains("default: true")
            && workflow.contains("DRY_RUN"),
        "distribution workflow must be dispatchable and dry-run-first"
    );
    assert!(
        workflow.contains("schedule:")
            && workflow.contains("cron:")
            && workflow.contains("25 7 * * 1"),
        "distribution workflow must run on a Monday-morning weekly schedule fronting the newest published release"
    );
    assert!(
        workflow.contains("resolve_tag")
            || workflow.contains("resolved_tag")
            || workflow.contains("gh release list"),
        "the scheduled distribution run must resolve the newest published release when no tag is given"
    );
    assert!(
        workflow.contains("platform:")
            && workflow.contains("- winget")
            && workflow.contains("- scoop")
            && workflow.contains("- chocolatey")
            && workflow.contains("- aur")
            && workflow.contains("- flathub")
            && workflow.contains("- homebrew")
            && workflow.contains("- steam")
            && workflow.contains("- microsoft-store"),
        "distribution workflow must expose the documented channels"
    );
    assert!(
        workflow.contains("Publishing is intentionally not enabled yet")
            && workflow.contains("contents: read")
            && !workflow.contains("contents: write"),
        "distribution preparation must not publish or request write access"
    );

    // Scoop channel (no signing required): the generator takes the portable
    // ZIP SHA-256 from the release's own SHA256SUMS asset, and the CI job
    // re-verifies the rendered manifest byte-exact. The bucket repo carries
    // the generated manifest; the docs must stay in sync with the wiring.
    let scoop_gen = read("packaging/windows/generate-scoop-manifest.ps1");
    assert!(
        scoop_gen.contains("SHA256SUMS")
            && scoop_gen.contains("rivulet-windows-x86_64-portable.zip")
            && scoop_gen.contains("-ValidateOnly"),
        "scoop manifest generator must hash-pin the portable ZIP from SHA256SUMS and support re-verification"
    );
    assert!(
        read("packaging/windows/generate-scoop-manifest.tests.ps1").contains("Invoke-Pester")
            || scoop_gen.contains("Pester"),
        "scoop manifest generator must be covered by Pester tests"
    );
    assert!(
        workflow.contains("prepare-scoop")
            && workflow.contains("generate-scoop-manifest.ps1")
            && workflow.contains("generate-scoop-manifest.tests.ps1"),
        "distribution workflow must run the scoop Pester tests and generator"
    );
    assert!(
        workflow.contains("thoser666/scoop-bucket"),
        "the scoop plan must point at the live bucket repository"
    );
    // Chocolatey channel (community repository, unsigned allowed): the
    // generator takes the portable ZIP SHA-256 from the release's own
    // SHA256SUMS asset, normalizes the prerelease version (Chocolatey
    // forbids dots in the suffix), and the CI job re-verifies the package
    // byte-exact. Submission stays external and milestone-gated.
    let choco_gen = read("packaging/windows/generate-chocolatey-package.ps1");
    assert!(
        choco_gen.contains("SHA256SUMS")
            && choco_gen.contains("rivulet-windows-x86_64-portable.zip")
            && choco_gen.contains("-ValidateOnly")
            && choco_gen.contains("Install-ChocolateyZipPackage"),
        "chocolatey generator must hash-pin the portable ZIP from SHA256SUMS, emit an Install-ChocolateyZipPackage script, and support re-verification"
    );
    assert!(
        read("packaging/windows/generate-chocolatey-package.tests.ps1").contains("Invoke-Pester")
            || choco_gen.contains("Pester"),
        "chocolatey generator must be covered by Pester tests"
    );
    assert!(
        workflow.contains("prepare-chocolatey")
            && workflow.contains("generate-chocolatey-package.ps1")
            && workflow.contains("generate-chocolatey-package.tests.ps1"),
        "distribution workflow must run the chocolatey Pester tests and generator"
    );
    let release_doc = read("docs/release-platforms.md");
    assert!(
        release_doc.contains("choco push") && release_doc.contains("community repository"),
        "release-platforms docs must document the chocolatey submission path"
    );

    // AUR channel (community package, no signing required): the PKGBUILD
    // downloads the pre-built AppImage from GitHub Releases and extracts it;
    // the CI job validates the PKGBUILD version matches the release tag and
    // that required assets exist. Submission to AUR is external.
    let pkgbuild = read("packaging/aur/PKGBUILD");
    assert!(
        pkgbuild.contains("pkgname=rivulet")
            && pkgbuild.contains("pkgver=")
            && pkgbuild.contains("rivulet-linux-x86_64.AppImage")
            && pkgbuild.contains("extract"),
        "AUR PKGBUILD must declare pkgname, pkgver, download the AppImage, and extract it"
    );
    // AUR forbids hyphens in pkgver (PKGBUILD(5)) — the promoted tag is
    // written with dots there (0.65.0.alpha.208), while the source URLs must
    // keep the upstream hyphenated tag via an explicit _tag variable.
    let pkgver_line = pkgbuild
        .lines()
        .find(|line| line.starts_with("pkgver="))
        .expect("PKGBUILD must declare a pkgver");
    assert!(
        !pkgver_line.contains('-'),
        "AUR pkgver must not contain hyphens — write dots instead ({pkgver_line})"
    );
    assert!(
        pkgbuild.contains("_tag=v0.65.0-") && pkgbuild.contains("download/${_tag}/"),
        "the source URLs must download from the upstream release tag via an explicit _tag, not from pkgver"
    );
    assert!(
        workflow.contains("prepare-aur") && workflow.contains("PKGBUILD"),
        "distribution workflow must run AUR PKGBUILD validation"
    );
    assert!(
        release_doc.contains("AUR") && release_doc.contains("PKGBUILD"),
        "release-platforms docs must document the AUR submission path"
    );
}

#[test]
fn audit_lockfile_uses_fixed_quick_xml_releases() {
    let lock = read("Cargo.lock").replace("\r\n", "\n");
    let versions: Vec<&str> = lock
        .split("[[package]]")
        .filter(|package| package.contains("name = \"quick-xml\""))
        .filter_map(|package| {
            package
                .lines()
                .find(|line| line.starts_with("version = \""))
                .and_then(|line| line.split('"').nth(1))
        })
        .collect();
    assert!(
        !versions.is_empty(),
        "Cargo.lock must contain the quick-xml package"
    );
    for version in versions {
        let minor = version
            .split('.')
            .nth(1)
            .and_then(|minor| minor.parse::<u64>().ok())
            .expect("quick-xml version must be valid semver");
        assert!(
            minor >= 41,
            "quick-xml {version} is below the RustSec-fixed 0.41 release"
        );
    }
}

#[test]
fn audited_dependencies_remain_on_fixed_releases() {
    let lock = read("Cargo.lock").replace("\r\n", "\n");
    for (name, minimum) in [
        ("anyhow", (1, 0, 103)),
        ("bytes", (1, 11, 1)),
        ("cookie", (0, 18, 3)),
        ("crossbeam-epoch", (0, 9, 20)),
        ("url", (2, 5, 9)),
    ] {
        let package = lock
            .split("[[package]]")
            .find(|package| package.contains(&format!("name = \"{name}\"")))
            .unwrap_or_else(|| panic!("Cargo.lock must contain {name}"));
        let version = package
            .lines()
            .find(|line| line.starts_with("version = \""))
            .and_then(|line| line.split('"').nth(1))
            .unwrap_or_else(|| panic!("{name} must have a lockfile version"));
        let mut parts = version.split('.').map(|part| part.parse::<u64>().unwrap());
        let actual = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        assert!(
            actual >= minimum,
            "{name} {version} is below the RustSec-fixed release {}.{}.{}",
            minimum.0,
            minimum.1,
            minimum.2
        );
    }
}

#[test]
fn workspace_manifests_declare_the_workspace_license() {
    for manifest in [
        "rivulet-audio/Cargo.toml",
        "rivulet-capture/Cargo.toml",
        "rivulet-core/Cargo.toml",
        "rivulet-gui/Cargo.toml",
        "rivulet-launcher/Cargo.toml",
        "rivulet-obs-compat/Cargo.toml",
        "rivulet-obs-websocket/Cargo.toml",
        "rivulet-opengl-hook-dll/Cargo.toml",
        "rivulet-plugins/Cargo.toml",
        "rivulet-updater/Cargo.toml",
        "rivulet-vulkan-layer/Cargo.toml",
    ] {
        assert!(
            read(manifest).contains("license.workspace = true"),
            "{manifest} must inherit the workspace license for cargo-deny"
        );
    }
}

#[test]
fn lockfile_does_not_reintroduce_yanked_core2() {
    let lock = read("Cargo.lock");
    assert!(
        !lock.contains("name = \"core2\""),
        "the yanked core2 crate must not return through optional image codecs"
    );
}

#[test]
fn updater_verifies_release_checksums_before_install() {
    // The release workflow must attach a SHA256SUMS manifest covering the
    // installer assets, and the updater must verify a downloaded installer
    // against it BEFORE the install path can be reached. This closes the
    // gap where a tampered release asset would be launched unchecked.
    let updater = read("rivulet-updater/src/lib.rs");
    assert!(
        updater.contains("pub fn verify_downloaded_asset"),
        "the updater must expose the manifest-based verification entry point"
    );
    assert!(
        updater.contains("pub fn verify_checksum"),
        "the updater must verify digests fail-closed (malformed digest = reject)"
    );
    assert!(
        updater.contains("SHA256SUMS"),
        "the manifest asset name is part of the public contract"
    );
    assert!(
        updater.contains("checksum mismatch"),
        "digest mismatches must produce an actionable error"
    );

    let workflow = read(".github/workflows/release.yml");
    assert!(
        workflow.contains("Generate SHA256SUMS manifest"),
        "the release workflow must generate the checksum manifest"
    );
    assert!(
        workflow.contains("release-manifest.py generate --dir release-assets"),
        "the manifest must cover every attached asset (relative paths, sorted) \
         and come from the tested implementation (#190)"
    );
    // #190: the manifest is written into `release-assets` by the script, so
    // the glob below is what attaches it. The explicit `release-assets/SHA256SUMS`
    // line this assertion used to pin was only there because the retired
    // inline pipeline spelled the move out (`mv SHA256SUMS.tmp ...`).
    // Regression (v0.65.0-alpha.138): the files list named SHA256SUMS twice
    // (`release-assets/*` glob AND the explicit `release-assets/SHA256SUMS`
    // line), so softprops uploaded the same asset twice concurrently; one
    // upload won, the duplicate hit "Not Found" on update and failed the
    // release job AFTER most uploads - leaving the release without the
    // manifest the updater requires. The glob alone covers the manifest.
    let files_block = workflow
        .split("Create GitHub Release")
        .nth(1)
        .unwrap_or_default();
    assert!(
        files_block.contains("release-assets/*"),
        "the release files list must keep the release-assets/* glob (covers SHA256SUMS)"
    );
    assert!(
        !files_block.contains("release-assets/SHA256SUMS"),
        "SHA256SUMS must be attached exactly once (the glob already covers it); \
         a duplicate files: entry double-uploads the asset and can fail the release"
    );

    // Same contract for the tag-based (beta/rc/stable) release path in ci.yml.
    // ci.yml contains the needle twice (job NAME at the job header and the
    // step name), so take the segment after the LAST occurrence — otherwise
    // the slice spans the manifest step's legitimate `mv`/`cat` lines that
    // must keep naming release-assets/SHA256SUMS.
    let ci_workflow = read(".github/workflows/ci.yml");
    let ci_files_block = ci_workflow
        .rsplit("Create GitHub Release")
        .next()
        .unwrap_or_default();
    assert!(
        ci_files_block.contains("release-assets/*"),
        "the tag-based release files list must keep the release-assets/* glob \
         (covers SHA256SUMS)"
    );
    assert!(
        !ci_files_block.contains("release-assets/SHA256SUMS"),
        "the tag-based release path must also attach SHA256SUMS exactly once; \
         the alpha.138 double-upload failure applies there identically"
    );

    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains("verify_downloaded_asset"),
        "the GUI download flow must verify the installer before Downloaded"
    );
}

#[test]
fn fuzz_targets_cover_the_untrusted_input_parsers() {
    // Every parser that consumes remote-controlled bytes must have a fuzz
    // target, and CI must run a libFuzzer smoke over all of them so parser
    // regressions (panics on crafted input) fail the build.
    for (target, _crate_under_test, symbol) in [
        ("parse_irc_line.rs", "rivulet-core", "parse_irc_line"),
        (
            "sdp_offer_endpoint.rs",
            "rivulet-core",
            "SdpOffer::h264_opus",
        ),
        (
            "parse_latest_release.rs",
            "rivulet-updater",
            "parse_latest_release",
        ),
        ("parse_checksums.rs", "rivulet-updater", "parse_checksums"),
    ] {
        let path = format!("fuzz/fuzz_targets/{target}");
        let source = read(&path);
        assert!(
            source.contains("no_main") && source.contains("fuzz_target!"),
            "{path} must be a real libFuzzer target"
        );
        assert!(source.contains(symbol), "{path} must exercise {symbol}");
    }
    assert!(
        read("fuzz/Cargo.toml").contains("cargo-fuzz = true"),
        "fuzz/Cargo.toml must be a cargo-fuzz crate"
    );
    let workspace = read("Cargo.toml");
    assert!(
        workspace.contains("exclude = [\"fuzz\"]"),
        "the fuzz crate must stay excluded from the normal workspace build"
    );

    let smoke = read("scripts/fuzz-smoke.sh");
    for target in [
        "parse_irc_line",
        "sdp_offer_endpoint",
        "parse_latest_release",
        "parse_checksums",
    ] {
        assert!(smoke.contains(target), "smoke must run {target}");
    }

    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("Fuzz smoke (regression corpus)")
            && ci.contains("scripts/fuzz-smoke.sh")
            && ci.contains("fuzz-crashes"),
        "CI must run the fuzz smoke and upload crash artifacts"
    );
    assert!(
        ci.contains("libglib2.0-dev") && ci.contains("libgstreamer1.0-dev"),
        "the fuzz job must install the glib/gstreamer pkg-config files rivulet-core's -sys crates need"
    );
    assert!(
        !ci.contains("# nightly"),
        "toolchain selection must use the action input, not a ref comment the pin generator misreads"
    );
}

#[test]
fn deep_fuzz_campaign_is_scheduled_with_corpus_persistence() {
    // The weekly deep campaign is the complement to the push-time smoke: it
    // must exist, give each target a 10-minute budget, persist the corpus
    // through the actions cache so coverage accumulates, and stay
    // triggerable on demand. Without it, the smoke-only gate is the only
    // fuzzing the project ever does.
    let deep = read(".github/workflows/fuzz-deep.yml");
    assert!(
        deep.contains("schedule:") && deep.contains("0 2 * * 1"),
        "the deep fuzz workflow must run on a weekly schedule"
    );
    assert!(
        deep.contains("workflow_dispatch:"),
        "the deep fuzz workflow must be triggerable manually"
    );
    assert!(
        deep.contains("FUZZ_MAX_TOTAL_TIME") && deep.contains("\"600\""),
        "the deep campaign must budget 10 minutes (600s) per target"
    );
    assert!(
        deep.contains("actions/cache@")
            && deep.contains("fuzz/corpus/")
            && deep.contains("restore-keys")
            && deep.contains("fuzz-corpus-"),
        "the deep fuzz workflow must persist the corpus via the actions cache"
    );
    let smoke = read("scripts/fuzz-smoke.sh");
    assert!(
        smoke.contains("FUZZ_MAX_TOTAL_TIME") && smoke.contains("-max_total_time=$MAX_TIME"),
        "fuzz-smoke.sh must support the deep time-budgeted campaign mode"
    );
}

#[test]
fn shared_memory_frames_are_validated_before_read() {
    // Shared memory is writable by every process in the session, and the
    // writer runs inside the captured game — an untrusted host. The readers
    // must therefore validate the frame header beyond the magic: geometry,
    // pixel format, data/geometry agreement, an allocation cap and the true
    // mapping size (never a compile-time constant).
    let channel = read("rivulet-core/src/capture_channel.rs");
    assert!(
        channel.contains("pub fn is_plausible"),
        "FrameHeader must expose the plausibility check"
    );
    assert!(
        channel.contains("MAX_PIXEL_BYTES"),
        "pixel payload must be capped before allocation"
    );
    assert!(
        channel.contains("checked_mul"),
        "geometry math must not overflow silently"
    );
    assert!(
        channel.contains("mapped_region_size") && channel.contains("VirtualQuery"),
        "the Windows reader must query the real mapping size"
    );
    assert!(
        channel.contains("libc::fstat"),
        "the Linux reader must bound the mapping by the object size"
    );
    assert!(
        channel.contains("UnmapViewOfFile"),
        "the Windows mapping must be released on drop"
    );
    assert!(
        !channel.contains("data_offset + data_len > self.size"),
        "the old constant-size bounds check must not return"
    );

    // Both readers go through the check.
    let opengl = read("rivulet-core/src/opengl_hook.rs");
    assert!(
        opengl.contains("is_plausible"),
        "the OpenGL hook reader must validate headers too"
    );

    // The writers must not emit headers whose data_size disagrees with the
    // geometry (checked multiplication instead of release-mode wrapping).
    let layer = read("rivulet-vulkan-layer/src/capture_channel.rs");
    assert!(
        layer.contains("checked_mul") && layer.contains("u32::try_from"),
        "the Vulkan layer writer must compute data_size with checked math"
    );
    let dll = read("rivulet-opengl-hook-dll/src/lib.rs");
    assert!(
        dll.contains("checked_mul"),
        "the OpenGL hook writer must refuse geometry/data disagreement"
    );
}

#[test]
fn alpha_release_runs_are_serialized() {
    // Two pushes in quick succession used to race for the same next version
    // number, release branch and GitHub release object (tag-push rejections,
    // asset-upload Not Found). The workflow must serialize itself.
    let workflow = read(".github/workflows/release.yml");
    assert!(
        workflow.contains("concurrency:")
            && workflow.contains("group: release-alpha")
            && workflow.contains("cancel-in-progress: false"),
        "release.yml must serialize runs via a concurrency group"
    );
}

#[test]
fn alpha_release_cleans_up_its_temporary_branch() {
    // The release branch release/$TAG is temporary scaffolding: the tag is
    // pushed onto the branch tip, so the commit stays reachable through the
    // tag after the branch is deleted. The workflow must clean the branch up
    // itself, otherwise stale release/* branches accumulate (200 piled up
    // before the cleanup existed; 38 piled up again while the anchor check
    // compared a tag object against a commit).
    let workflow = read(".github/workflows/release.yml");

    // 1. Cleanup is the last step of the release job, which already carries
    //    `contents: write` for publishing. A dedicated job needed a third
    //    job-level write grant and therefore another Scorecard
    //    Token-Permissions alert for a ref deletion this job can do itself.
    //    The release job waits for `Rebuild & Compare` (it publishes nothing a
    //    rebuild has not reproduced), so the branch is not checked out anywhere
    //    else when the cleanup deletes it.
    let release_job = workflow
        .split("\n  github_release:")
        .nth(1)
        .and_then(|rest| rest.split("\n  verify_release:").next())
        .expect("release.yml must keep a github_release job before verify_release");
    assert!(
        release_job.contains("- name: Delete temporary release branch")
            && release_job.contains("TAG: ${{ needs.version.outputs.tag }}")
            && release_job.contains("RELEASE_BRANCH: ${{ needs.version.outputs.release_branch }}"),
        "the release job must delete the temporary release branch as its last step"
    );
    assert!(
        !release_job
            .lines()
            .find(|line| line.trim_start().starts_with("needs:"))
            .unwrap_or("")
            .contains("reproducible"),
        "the cleanup must not make publishing wait for the rebuild (issue #288)"
    );
    assert!(
        !workflow.contains("cleanup_release_branch"),
        "cleanup must not return as a separate job that needs its own contents: write"
    );
    assert_eq!(
        workflow.matches("      contents: write").count(),
        2,
        "only the version and release jobs may carry a job-level contents: write"
    );

    // 2. An annotated tag (`git tag -a`) makes the ref point at a tag object,
    //    so `.object.sha` is never a commit: compared with the branch tip it
    //    can never match, which kept every branch. The tag must be peeled.
    assert!(
        workflow.contains("git/tags/$tag_sha")
            && workflow.contains("while [[ \"$tag_type\" == \"tag\" ]]; do"),
        "cleanup must peel an annotated tag down to its commit before the anchor check"
    );

    // 3. The tag-anchor safety rule: deletion only when the branch tip is
    //    exactly the (peeled) tagged commit; otherwise keep for inspection.
    assert!(
        workflow.contains("tag-anchor safety rule")
            && workflow.contains("[[ \"$tip_sha\" != \"$tag_sha\" ]]; then")
            && workflow.contains("tag_sha=\"$(gh api")
            && workflow.contains("tip_sha=\"$(gh api"),
        "cleanup must verify the branch tip is exactly the tagged commit before deleting"
    );

    // 4. The deletion goes through the git refs API, with a URL-encoded ref.
    assert!(
        // `//\//%2F` is the form that actually encodes: `//\/%2F` leaves the
        // slash untouched (bash reads it as pattern `\/` with no separator).
        workflow.contains(r"heads/${RELEASE_BRANCH//\//%2F}")
            && workflow.contains("-X DELETE \"repos/$REPO/git/refs/$branch_ref\""),
        "cleanup must URL-encode the slashed branch ref and delete via the refs API"
    );

    // 5. Missing branch/tag are no-ops (idempotent cleanup), not failures.
    assert!(
        workflow.contains("nothing to clean up") && workflow.contains("for manual inspection"),
        "cleanup must tolerate a missing branch or tag instead of failing the release run"
    );
}

#[test]
fn alpha_release_gates_on_ci_conclusion_and_auto_resumes() {
    // The alpha release must be triggered by the CI workflow completing, not
    // by the push itself: a flaky/failed CI run must leave the release
    // skipped (not cancelled), and rerunning CI green must fire this
    // workflow again automatically — no manual release rerun after flakes.
    let workflow = read(".github/workflows/release.yml");
    assert!(
        workflow.contains("workflow_run:")
            && workflow.contains("workflows: [CI]")
            && workflow.contains("types: [completed]")
            && workflow.contains("branches: [develop]"),
        "release.yml must trigger on CI completion on develop (workflow_run)"
    );
    assert!(
        workflow.contains("CONCLUSION")
            && workflow.contains("!= \"success\"")
            && workflow.contains("rerun CI green to auto-resume"),
        "release.yml must gate on the CI conclusion (success only) and \
         document the rerun-green auto-resume path"
    );
    assert!(
        !workflow.contains("ref: ${{ github.event.workflow_run.head_sha || github.sha }}"),
        "release.yml must checkout the protected default branch, NOT the \
         workflow_run event head_sha (untrusted code checkout / pwn-request vector)"
    );
    assert!(
        !workflow.contains("on:\n  push:\n    branches: [ develop ]"),
        "release.yml must no longer run on push directly — it must wait for CI"
    );
}

#[test]
fn alpha_release_notes_are_generated_from_commits_since_last_tag() {
    // The GitHub release body must be derived from the ACTUAL commits since
    // the previous tag (grouped by conventional-commit type) rather than
    // GitHub's PR-based auto-notes, which are sparse for a workflow that
    // pushes commits directly to develop.
    let release = read(".github/workflows/release.yml");
    assert!(
        release.contains("Generate release notes from commits since last tag")
            && release.contains("scripts/generate-release-notes.sh")
            && release.contains("body_path: release-notes.md"),
        "the release workflow must generate its notes body from the commits since the last tag"
    );
    assert!(
        !release.contains("generate_release_notes: true"),
        "GitHub's PR-based auto-notes must be replaced by the commit-derived body"
    );
    assert!(
        release.contains("fetch-depth: 0"),
        "the release checkout must fetch full history + tags for the notes generator"
    );

    let notes = read("scripts/generate-release-notes.sh");
    assert!(
        notes.contains("--self-test")
            && notes.contains("describe --tags --abbrev=0")
            && notes.contains("chore(release): prepare "),
        "the notes generator must ship a self-test and exclude release-prep commits"
    );
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("generate-release-notes.sh --self-test"),
        "the notes generator self-test must run in CI"
    );
}

#[test]
fn weekly_release_promotion_is_scheduled_and_safe() {
    // The slow lane for Stage-2/4 distribution channels (Scoop, WinGet,
    // Chocolatey): a scheduled workflow promotes the newest green release
    // to the `weekly-latest` tag once a week instead of channels consuming
    // the per-push alpha firehose. The guard pins the three safety
    // invariants that make the pointer move trustworthy.
    let promo = read(".github/workflows/weekly-promotion.yml");
    assert!(
        promo.contains("schedule:") && promo.contains("9 7 * * 1"),
        "the weekly promotion must run on a Monday-morning schedule"
    );
    assert!(
        promo.contains("workflow_dispatch:") && promo.contains("release_tag:"),
        "the promotion must be manually triggerable with an explicit tag"
    );
    assert!(
        promo.contains("isDraft == false"),
        "promotion must only pick actually published (== green) releases"
    );
    assert!(
        promo.contains("check-runs"),
        "promotion must assert the release commit has no failed check runs before moving the pointer"
    );
    assert!(
        promo.contains("git tag -f weekly-latest") && promo.contains("git push -f origin refs/tags/weekly-latest"),
        "promotion must move the weekly-latest tag (never create a release — the in-app updater reads /releases and must keep following the fast lane)"
    );
    assert!(
        promo.contains("git config user.name \"github-actions[bot]\"")
            && promo.contains("git config user.email \"41898282+github-actions[bot]@users.noreply.github.com\""),
        "the annotated weekly-latest tag needs a committer identity — checkout configures none, so the tag step must set the bot identity (empty ident name failure)"
    );

    assert!(
        !promo.contains("gh release create"),
        "promotion must never create a release of its own"
    );
    assert!(
        promo.contains("--from-tag") && promo.contains("--digest"),
        "the weekly changelog must use the generator's promoted-range digest modes"
    );
    assert!(
        promo.contains("generate-scoop-manifest.ps1") && promo.contains("-ValidateOnly"),
        "the promotion must render and re-verify the Scoop manifest for the promoted release"
    );
    // The promotion prepares EVERY active channel once per week. Each
    // channel job must be gated on the promote job's `up_to_date` output
    // (no re-render when the slow lane already points at the release) and
    // must stay a validated payload + hand-off, never an automated external
    // push: excerpts flow to winget-pkgs PRs, `choco push`, and the AUR git
    // repo by a human from the published artifacts.
    assert!(
        promo.contains("outputs:")
            && promo.contains("up_to_date:")
            && promo.contains("needs.promote.outputs.up_to_date"),
        "the promote job must expose an up_to_date output and each channel job must gate on it"
    );
    assert!(
        promo.contains("prepare-winget:") && promo.contains("winget-manifest-")
            && promo.contains("Rivulet.Rivulet") && promo.contains("InstallerSha256"),
        "the weekly run must prepare a byte-verified WinGet manifest (identity Rivulet.Rivulet) as an artifact"
    );
    assert!(
        promo.contains("prepare-chocolatey:") && promo.contains("chocolatey-package-")
            && promo.contains("choco push") && promo.contains("checksum64"),
        "the weekly run must prepare a byte-verified Chocolatey package (with a real portable ZIP checksum) as an artifact — external `choco push` stays human"
    );
    assert!(
        promo.contains("prepare-aur:")
            && promo.contains("pkgver")
            && promo.contains("${AUR_VERSION//-/.}")
            && promo.contains("https://aur.archlinux.org/rivulet.git"),
        "the weekly run must validate the AUR PKGBUILD bump status (pkgver compared with hyphens normalized to dots, per PKGBUILD(5)) and hand off the exact push"
    );
    assert!(
        promo.contains("SCOOP_BUCKET_TOKEN") && promo.contains("warning::"),
        "without the bucket token the promotion must warn + publish the manifest as an artifact instead of failing"
    );
    assert!(
        !promo.contains("permissions:\n      actions: read"),
        "no actions: read permission — GitHub rejects workflow_call files carrying it at startup"
    );

    // The flag modes the promotion relies on must be real, tested generator
    // surface, not just strings the workflow happens to pass.
    let notes = read("scripts/generate-release-notes.sh");
    assert!(
        notes.contains("self_test_from_tag") && notes.contains("self_test_digest"),
        "--from-tag and --digest must each have a self-test in the generator"
    );
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("generate-release-notes.sh --self-test"),
        "the generator self-test (now including the flag modes) must run in CI"
    );
}

#[test]
fn weekly_promotion_committing_steps_configure_a_git_identity() {
    // Regression guard for the 2026-09-14 scheduled-run failure: the
    // annotated-tag step ran before any git identity was configured and the
    // cron died with "Committer identity unknown" (exit 128) — fixed for the
    // two known sites in #165. The checkout action deliberately configures no
    // identity, so the rule has to be structural: EVERY step that creates a
    // commit or an annotated tag must configure user.name and user.email in
    // that same step. A future committing step without the setup must fail
    // this pinning test, not the Monday-morning cron.
    let raw = read(".github/workflows/weekly-promotion.yml");
    let promo = raw.replace("\r\n", "\n");
    let steps: Vec<&str> = promo.split("\n      - name:").skip(1).collect();
    assert!(
        steps.len() >= 10,
        "sanity: the workflow must expose scannable step blocks (found {}) — \
         if the step indentation changed, update this splitter",
        steps.len()
    );

    let mut committing = 0;
    for block in &steps {
        // `git commit` covers the plain form, `git -C … commit` the
        // scoop-bucket clone, and `git tag` + `-m` the annotated weekly-latest
        // tag (lightweight tags and read-only `git tag --list/--points-at`
        // need no identity).
        let creates_revision = block.contains("git commit")
            || (block.contains("git -C") && block.contains(" commit"))
            || (block.contains("git tag") && block.contains("-m"));
        if !creates_revision {
            continue;
        }
        committing += 1;
        let label = block.lines().next().unwrap_or("?").trim();
        assert!(
            // `config user.name` (not `git config …`) — the `-C <path>` form
            // used inside the scoop-bucket clone sits between the two words.
            block.contains("config user.name") && block.contains("config user.email"),
            "step '{label}' creates a commit or annotated tag without configuring a git identity \
             in the same step — this is the Sept-14 'Committer identity unknown' failure class"
        );
    }
    assert!(
        committing >= 2,
        "sanity: the annotated-tag step and the scoop-bucket commit step must both be \
         covered by the structural scan (found {committing} committing steps)"
    );

    // Pin the exact identities so silently rewording them stays a reviewed
    // change: the repo-side bot for the weekly-latest tag ...
    assert!(
        promo.contains("git config user.name \"github-actions[bot]\"")
            && promo.contains(
                "git config user.email \"41898282+github-actions[bot]@users.noreply.github.com\""
            ),
        "the weekly-latest tag step must keep the github-actions[bot] identity"
    );
    // ... and the promotion bot inside the cloned scoop-bucket.
    assert!(
        promo.contains("git -C \"$RUNNER_TEMP/scoop-bucket\" config user.name \"rivulet-promotion-bot\"")
            && promo.contains(
                "git -C \"$RUNNER_TEMP/scoop-bucket\" config user.email \"actions@users.noreply.github.com\""
            ),
        "the scoop-bucket commit step must keep the rivulet-promotion-bot identity"
    );
}

#[test]
fn obs_upstream_candidates_doc_keeps_both_generation_markers() {
    // The OBS upstream workflow rewrites the candidates doc between its
    // START/END markers on every run. An earlier version dropped the END
    // marker when writing, so the next run failed with "candidate markers
    // missing" and — masked by continue-on-error — silently emptied the
    // weekly report artifact and step summary. The doc must carry both
    // markers and the writer must write the END marker back.
    let doc = read("docs/obs-vision-candidates.md");
    assert!(
        doc.contains("<!-- OBS-VISION-CANDIDATES:START -->")
            && doc.contains("<!-- OBS-VISION-CANDIDATES:END -->"),
        "the candidates doc must keep both generation markers"
    );
    let script = read("scripts/check-obs-upstream.py");
    assert!(
        script.contains("+ end + text.split(end, 1)[1]"),
        "update_candidate_doc must write the END marker back"
    );
    let workflow = read(".github/workflows/obs-upstream.yml");
    assert!(
        workflow.contains("--update-doc") && workflow.contains("obs-upstream-report"),
        "the weekly workflow must generate the candidates doc and publish the report artifact"
    );
    assert!(
        !workflow.contains("continue-on-error"),
        "the OBS workflow must not mask check failures with continue-on-error"
    );
    assert!(
        workflow.contains("report is empty or malformed")
            && workflow.contains("## OBS upstream check"),
        "the OBS workflow must fail loudly when the report is empty or malformed"
    );
}

#[test]
fn winget_pkgs_submission_is_designed_and_gated() {
    // The weekly promotion's WinGet hand-off is designed to be automated:
    // docs/winget-pkgs-submission.md specifies a `submit-winget` job that
    // opens the upstream PR from the byte-verified manifest artifact of the
    // same run (wingetcreate submit — no regeneration), dedups against the
    // catalog and its own open PRs, and stays disabled without the
    // WINGET_SUBMIT_TOKEN secret (same opt-in rollout as the Scoop bucket).
    // The spec must exist, be referenced from the platforms doc, and the
    // future job must follow the gated + no-regenerate contract.
    let spec = read("docs/winget-pkgs-submission.md");
    assert!(
        spec.contains("wingetcreate submit")
            && spec.contains("WINGET_SUBMIT_TOKEN")
            && spec.contains("up_to_date == 'false'")
            && spec.contains("Dedup rules"),
        "the winget submission spec must pin the mechanism (wingetcreate submit), the token gate, the up_to_date gate and the dedup rules"
    );
    assert!(
        spec.contains("winget-manifest-<tag>"),
        "the submission must consume the prepared winget-manifest-<tag> artifact, never regenerate the manifest"
    );
    let platforms = read("docs/release-platforms.md");
    assert!(
        platforms.contains("docs/winget-pkgs-submission.md"),
        "release-platforms.md must link the winget submission design"
    );
    let promo = read(".github/workflows/weekly-promotion.yml");
    assert!(
        promo.contains("winget-manifest-") && promo.contains("byte-exact"),
        "the weekly promotion must keep publishing the byte-verified winget-manifest-<tag> artifact the submission consumes"
    );
}

#[test]
fn pat_expiry_guard_watches_the_scoop_bucket_token() {
    // The Scoop-bucket auto-push depends on a 90-day PAT, and an expired or
    // under-scoped token fails the promotion at the very end (the
    // 2026-09-20 run died with a 403 on the bucket push after the tag had
    // already moved). The daily pat-expiry-guard workflow shortens that
    // feedback loop to one day: it probes the token live (auth + the exact
    // bucket path the promotion touches) and reconciles a `pat-rotation`
    // reminder issue against the recorded expiry in the
    // SCOOP_BUCKET_TOKEN_EXPIRES_AT repo variable.
    let guard = read(".github/workflows/pat-expiry-guard.yml");
    assert!(
        guard.contains("23 4 * * *") && guard.contains("workflow_dispatch:"),
        "the PAT expiry guard must run daily and stay manually triggerable"
    );
    assert!(
        guard.contains("secrets.SCOOP_BUCKET_TOKEN")
            && guard.contains("::warning::SCOOP_BUCKET_TOKEN is not set"),
        "without the secret the guard must warn (artifact-fallback mode), mirroring weekly-promotion.yml"
    );
    assert!(
        guard.contains("/user")
            && guard.contains("repos/thoser666/scoop-bucket/contents/bucket/rivulet.json"),
        "the guard must probe both the token lifetime (auth) and the exact bucket path the promotion touches (scope)"
    );
    assert!(
        guard.contains("vars.SCOOP_BUCKET_TOKEN_EXPIRES_AT") && guard.contains("WARN_DAYS"),
        "the countdown must read the expiry from the repo variable and keep the warning window configurable"
    );
    assert!(
        guard.contains("--label pat-rotation")
            && guard.contains("SCOOP_BUCKET_TOKEN expires in")
            && guard.contains("issue close"),
        "the reminder issue must be labeled, versioned in the title and closed again after rotation (two-way reconcile)"
    );
    assert!(
        guard.contains("issues: write"),
        "the PAT expiry guard needs issues: write to create and close the pat-rotation reminder issue"
    );
    assert!(
        guard.contains("if (( days < 0 )); then")
            && guard.contains("expiry $expiry passed $overdue $unit ago")
            && guard.contains("SCOOP_BUCKET_TOKEN expiry date passed $expiry"),
        "an already-passed expiry must use past-tense title, body and summary instead of negative days left"
    );
    assert!(
        guard.contains("gh api -i -H \"Authorization: Bearer $SCOOP_BUCKET_TOKEN\" /user")
            && guard.contains("github-authentication-token-expiration")
            && guard.contains("live_expiry=\"$(date -u -d \"$live_expiry_raw\" +%F"),
        "the guard must read the live token expiry from the authentication response header (GitHub's source of truth)"
    );
    assert!(
        guard.contains("expiry=\"$EXPIRES_AT\"")
            && guard.contains("expiry=\"$live_expiry\"")
            && guard.contains("differs from the live token expiry $live_expiry")
            && guard.contains("gh variable set SCOOP_BUCKET_TOKEN_EXPIRES_AT --body $live_expiry"),
        "the live header expiry must win over the recorded variable, and a stale variable must warn with the exact value to set"
    );
    // The rotation duty must stay documented where the token was introduced.
    let spec = read("docs/winget-pkgs-submission.md");
    assert!(
        spec.contains("90 days like `SCOOP_BUCKET_TOKEN`"),
        "the winget submission spec must keep referencing the shared 90-day rotation duty"
    );
}

#[test]
fn obs_upstream_check_persists_checked_release_tag_across_runs() {
    // Delta tracking needs the last-checked release to survive between
    // weekly runs. The checker records it in a gitignored state file
    // (scripts/.obs-upstream-state.json) that the workflow restores from
    // and saves back to the actions cache — never a repo commit, so the
    // workflow keeps its contents:read-only permission.
    let workflow = read(".github/workflows/obs-upstream.yml");
    assert!(
        workflow.contains("actions/cache@")
            && workflow.contains("scripts/.obs-upstream-state.json")
            && workflow.contains("obs-upstream-state-${{ github.run_id }}")
            && workflow.contains("restore-keys")
            && workflow.contains("obs-upstream-state-"),
        "the OBS workflow must persist the checked-release state via the actions cache"
    );
    let script = read("scripts/check-obs-upstream.py");
    assert!(
        script.contains("def persist_state(")
            && script.contains("def previous_tag_from(")
            && script.contains("persist_state(release)"),
        "the checker must write the checked tag and read it back on the next run"
    );
    let gitignore = read(".gitignore");
    assert!(
        gitignore.contains("/scripts/.obs-upstream-state.json"),
        "the state file must stay a gitignored runtime artifact"
    );
}

#[test]
fn obs_upstream_candidate_issues_are_deduplicated_by_title() {
    // Each OBS release-note candidate gets one open issue. The earlier sweep
    // filed the same change again on every run (three copies for one upstream
    // PR), so the checker now matches an existing open issue by upstream title
    // and updates it in place instead of creating a duplicate.
    let script = read("scripts/check-obs-upstream.py");
    assert!(
        script.contains("def candidate_key(")
            && script.contains("def find_candidate_issue(")
            && script.contains("def candidate_issue_body(")
            && script.contains("def sync_candidate_issues("),
        "the checker must normalise candidate titles and upsert issues through one code path"
    );
    assert!(
        script.contains("DECISION_SUFFIX") && script.contains("TRAILING_AUTHOR"),
        "the dedupe key must ignore the decision suffix and the trailing [author] tag"
    );
    assert!(
        script.contains("PR_REFERENCE"),
        "the dedupe key must ignore the upstream PR reference in both its legacy \
         and markdown-link shape, or existing threads are refiled as duplicates"
    );
    assert!(
        script.contains("obs-upstream"),
        "candidate issues must carry the obs-upstream label so they are \
         distinguishable from the weekly review issue"
    );
    assert!(
        script.contains("request(\"PATCH\"") && script.contains("request(\"POST\""),
        "an existing issue is updated (PATCH); only unseen titles are created (POST)"
    );
    // A repo-wide label deletion strips `obs-upstream` from every thread. The
    // update path used to PATCH only the body, so those open candidate threads
    // stayed unlabelled forever; the update has to reconcile the labels too,
    // merged with the thread's own labels because a PATCH replaces the set.
    assert!(
        script.contains("candidate_labels(existing)")
            && script.contains("def candidate_labels(")
            && script.contains("\"labels\": list(CANDIDATE_LABELS)"),
        "both the update and the creation must carry the candidate labels"
    );
    assert!(
        !script.contains("{\"body\": body})"),
        "the update must not fall back to a body-only PATCH that drops the labels"
    );
    assert!(
        script.contains("def fetch_tracked_issues(") && script.contains("state=\"all\""),
        "the dedupe must read closed issues too, so a decided thread cannot come back"
    );
    assert!(
        script.contains("kept_closed") && script.contains("issue_state(existing)"),
        "a closed canonical thread is kept closed instead of being reopened or refiled"
    );
    assert!(
        script.contains("CREATE_DECISIONS") && script.contains("\"strong-fit\", \"review\""),
        "only strong-fit/review candidates may file a new issue"
    );
    let workflow = read(".github/workflows/obs-upstream.yml");
    assert!(
        workflow.contains("--sync-issues") && workflow.contains("GITHUB_TOKEN"),
        "the weekly run must sync candidates with a token so dedupe happens on every sweep"
    );
    assert!(
        !workflow.contains("continue-on-error"),
        "the dedupe step must fail loudly, like the rest of the workflow"
    );
    // GitHub drops labels it does not know without an error, so the workflow
    // has to make sure the candidate label exists before it files an issue.
    let label_step = workflow
        .find("Ensure the obs-upstream label exists")
        .expect("the workflow must create the obs-upstream label before the sync");
    let sync_step = workflow
        .find("Sync OBS candidates to tracked issues")
        .expect("the dedupe step must exist");
    assert!(
        label_step < sync_step,
        "the label must exist before the sync creates labelled issues"
    );
    assert!(
        workflow.contains("obs-upstream\"") && workflow.contains("--force"),
        "creating the label must target obs-upstream and be idempotent (--force)"
    );
}

#[test]
fn obs_upstream_weekly_check_also_reviews_rivulet_open_issues() {
    // The weekly sweep covers Rivulet's own open issues with the same vision
    // scoring and publishes them in the same report, so maintainers review
    // OBS candidates and community wishes in one place.
    let workflow = read(".github/workflows/obs-upstream.yml");
    assert!(
        workflow.contains("issues: write") && workflow.contains("sweep Rivulet issues"),
        "the workflow must request issue write access and run the issue sweep"
    );
    assert!(
        workflow.contains("## Rivulet open issues")
            && workflow.contains("community-wish-candidates.md"),
        "the common report must carry the issue section and the community doc artifact"
    );
    // `gh label create --force` rewrites the label, so a step without
    // `--color` repaints it (#0E8A16) on every weekly run; the colour has to
    // be part of the command to keep it stable.
    assert!(
        workflow.contains("gh label create \"$LABEL\"") && workflow.contains("--color \"BFD4F2\""),
        "the weekly review label must keep its fixed colour on every --force update"
    );
    assert!(
        workflow.contains("weekly-vision-review")
            && workflow.contains("gh issue create")
            && workflow.contains("--checklist-file")
            && workflow.contains("## Review checklist"),
        "the weekly run must publish the merged report as a labeled issue with a checklist"
    );
    let script = read("scripts/check-obs-upstream.py");
    assert!(
        script.contains("def fetch_open_issues(")
            && script.contains("def analyze_issues(")
            && script.contains("def issues_report(")
            && script.contains("def update_community_doc(")
            && script.contains("def review_checklist(")
            && script.contains("COMMUNITY-WISH-CANDIDATES:START")
            && script.contains("vision_fit(text, vision)"),
        "the checker must fetch, score, report, checklist, and persist Rivulet issue wishes"
    );
    assert!(
        script.contains("ROADMAP_LABELS")
            && script.contains("def is_roadmap_tracked(")
            && script.contains("### Roadmap-tracked"),
        "enhancement/epic milestone work must be excluded from the wish review"
    );
    // Candidate issues carry `feature` next to `obs-upstream`, so the wish
    // sweep must exclude them by the dedicated label — otherwise every open
    // OBS thread is reported (and checked off) twice in the same week.
    assert!(
        script.contains("CANDIDATE_LABEL = \"obs-upstream\"")
            && script.contains("CANDIDATE_LABELS = (\"feature\", CANDIDATE_LABEL)")
            && script.contains("if CANDIDATE_LABEL in labels:"),
        "obs-upstream candidate threads must not be re-triaged as community wishes"
    );
    let doc = read("docs/community-wish-candidates.md");
    assert!(
        doc.contains("<!-- COMMUNITY-WISH-CANDIDATES:START -->")
            && doc.contains("<!-- COMMUNITY-WISH-CANDIDATES:END -->")
            && doc.contains("Review policy")
            && doc.contains("Label taxonomy"),
        "the community doc must keep both generation markers and the review/label policy"
    );
}

#[test]
fn obs_upstream_report_flags_removals_and_deprecations() {
    // Saving the behaviour of upstream removals: a "Removed …" / "Deprecated
    // …" line carries none of the feature words, so the candidate filter
    // dropped it and the weekly report stayed silent about the one kind of
    // upstream change that can actually break Rivulet's OBS import. The notes
    // are now extracted separately and listed in their own section, but stay
    // out of the candidate path: a removal has nothing to adopt, so it files
    // no issue and gets no checklist row.
    let script = read("scripts/check-obs-upstream.py");
    assert!(
        script.contains("REMOVAL_WORDS") && script.contains("def removal_lines("),
        "the checker must extract removal/deprecation notes from the release body"
    );
    assert!(
        script.contains("### Removals and deprecations")
            && script.contains("Removal/deprecation notes: {len(removals)}"),
        "the report must carry a removals section and its own count next to the feature count"
    );
    assert!(
        script.contains("removals = removal_lines(release.get(\"body\", \"\"))"),
        "report() must read the removal notes"
    );
    // Both the issue sync and the checklist iterate candidate_lines: keeping
    // that the only candidate source is what guarantees a removal never grows
    // the tracker or the weekly review queue.
    assert!(
        script.contains("for line in candidate_lines(release.get(\"body\", \"\")):")
            && !script.contains("for line in removal_lines("),
        "only feature notes may become candidates, get issues, or get checklist rows"
    );
    let docs = read("docs/obs-upstream-check.md");
    assert!(
        docs.contains("Removals and deprecations")
            && docs.contains("files no issue")
            && docs.contains("REMOVAL_WORDS"),
        "the checker docs must describe the removals section and its informational scope"
    );
}

#[test]
fn obs_upstream_report_skips_non_candidates_and_links_audio_monitoring() {
    // Weekly-report triage fixes: headings and indented `+` sub-bullets are not
    // standalone feature notes, pure removal/deprecation bullets stay out even
    // when they say "support" (e.g. "Removed support for Qt 6.4-6.9"), and
    // audio-monitoring hotkeys belong to open issue #486 rather than the
    // "Already represented" bucket.
    let script = read("scripts/check-obs-upstream.py");
    assert!(
        script.contains("RELEASE_BULLET") && script.contains("def note_lines("),
        "candidate extraction must parse top-level release-note bullets only"
    );
    assert!(
        script.contains("REMOVAL_TERMS")
            && script.contains("REMOVAL_LEAD")
            && script.contains("PASSIVE_REMOVAL")
            && script.contains("ADDITION_LEAD")
            && script.contains("def is_removal_note("),
        "pure removal/deprecation bullets must be excluded from candidates"
    );
    assert!(
        script.contains("TRACKED_ISSUES")
            && script.contains("\"terms\": (\"audio monitoring\",)")
            && script.contains("\"issue\": 486")
            && script.contains("### Tracked by existing issues"),
        "audio-monitoring notes must link to existing issue #486, not Already represented"
    );
    assert!(
        script.contains("if covered or tracked:"),
        "tracked notes must not file a candidate issue or add a duplicate checklist row"
    );
    let docs = read("docs/obs-upstream-check.md");
    assert!(
        docs.contains("## Candidate extraction")
            && docs.contains("top-level Markdown bullets")
            && docs.contains("Removed support for Qt 6.4-6.9")
            && docs.contains("TRACKED_ISSUES")
            && docs.contains("#486"),
        "checker docs must describe candidate filtering and the #486 tracking link"
    );
}

#[test]
fn ndi_output_is_wired_into_the_engine_and_gui() {
    // M5 #77: the NDI contract must actually publish — the engine embeds the
    // `ndisink` feed into every session pipeline and the GUI exposes the
    // destination in Settings, applied before each session start.
    let core = read("rivulet-core/src/lib.rs");
    assert!(
        core.contains("ndi_output: Option<NdiOutput>")
            && core.contains("pub fn set_ndi_output(")
            && core.contains("fn ndi_feed_chain(")
            && core.contains("fn video_tail_fragment("),
        "the engine must own the NDI configuration and its pipeline branches"
    );
    assert!(
        core.contains("ndi_vtee") || core.contains("video_tee. ! queue ! h264parse ! ndisink"),
        "recording/streaming pipelines must fan the encoded video into an NDI sink"
    );
    let gui = read("rivulet-gui/src/app.rs");
    let production = gui
        .split_once("#[cfg(test)]")
        .map(|(head, _)| head)
        .unwrap_or(&gui);
    assert!(
        production.contains("fn apply_ndi_output")
            && production.contains("ndi_output_enabled")
            && production.contains("self.tr(\"ndi_section\")"),
        "the GUI must expose the NDI destination in Settings via apply_ndi_output"
    );
    // The NDI label keys are pinned in the shared feature-i18n parity test
    // at the end of this file.
}

#[test]
fn tag_based_release_attaches_checksums_and_generated_notes() {
    // The beta/rc/stable tag path must ship the same release hygiene as the
    // alpha channel: a SHA256SUMS manifest over the attached assets (the
    // updater fails closed on releases without one) and the commit-derived
    // notes body instead of GitHub's PR-based auto-notes, verified for
    // completeness before the release is created.
    let ci = read(".github/workflows/ci.yml");
    // #190: generated into `release-assets` by the tested script; the
    // `release-assets/*` glob in the release step is what attaches it (the
    // explicit SHA256SUMS line was only there for the retired inline
    // pipeline's `mv`).
    assert!(
        ci.contains("Generate SHA256SUMS manifest")
            && ci.contains("release-manifest.py generate --dir release-assets")
            && ci.contains("release-assets/*"),
        "the tag-based release path must generate and attach SHA256SUMS"
    );
    assert!(
        ci.contains("Generate release notes from commits since last tag")
            && ci.contains("scripts/generate-release-notes.sh")
            && ci.contains("body_path: release-notes.md"),
        "the tag-based release path must use the commit-derived notes generator"
    );
    assert!(
        ci.contains("check-release-notes.py --notes-file release-notes.md"),
        "the tag-based release path must verify notes completeness before publishing"
    );
    assert!(
        !ci.contains("generate_release_notes: true"),
        "GitHub's PR-based auto-notes must be gone from ci.yml"
    );
    assert!(
        ci.contains("fetch-depth: 0"),
        "the tag-based release checkout must fetch full history + tags for the notes generator"
    );
}

#[test]
fn release_notes_completeness_is_checked_in_ci() {
    // The generated notes must cover every non-prepare commit since the
    // previous tag and contain no release-prep commits. The checker runs in
    // two places: as a regression self-test in the Lints job (every push)
    // and — decisively — in the release workflow against the exact body that
    // is about to be published, before the release is created.
    let checker = read("scripts/check-release-notes.py");
    assert!(
        checker.contains("--self-test")
            && checker.contains("--notes-file")
            && checker.contains("chore(release): prepare "),
        "the completeness checker must ship a self-test and detect prepare-commit leaks"
    );
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("check-release-notes.py --self-test"),
        "the completeness checker self-test must run in the Lints job"
    );
    let release = read(".github/workflows/release.yml");
    assert!(
        release.contains("Verify release notes completeness")
            && release.contains("check-release-notes.py --notes-file release-notes.md"),
        "the release workflow must verify the published notes body for completeness"
    );
}

#[test]
fn updater_declares_sha2_dependency() {
    // sha2 is the only crypto the updater needs; pin it through the workspace
    // so cargo-deny and dependabot track a single version.
    let manifest = read("rivulet-updater/Cargo.toml");
    assert!(
        manifest.contains("sha2 = { workspace = true }"),
        "the updater must hash with the workspace sha2 crate"
    );
}

#[test]
fn cargo_dependency_security_gates_are_wired_up() {
    let deny = read("deny.toml");
    assert!(
        deny.contains("[advisories]")
            && deny.contains("yanked = \"deny\"")
            && deny.contains("unmaintained = \"workspace\"")
            && deny.contains("[licenses]")
            && deny.contains("[sources]")
            && deny.contains("unknown-registry = \"deny\"")
            && deny.contains("unknown-git = \"deny\""),
        "deny.toml must define advisory, license, and dependency-source policy"
    );

    let workflow = read(".github/workflows/security.yml");
    assert!(
        workflow.contains("name: Cargo Audit")
            && workflow.contains("name: Cargo Deny")
            && workflow.contains("actions-rust-lang/audit@")
            && workflow.contains("denyWarnings: false")
            && workflow.contains("EmbarkStudios/cargo-deny-action@")
            && workflow.contains("CARGO_AUDIT_RESULT")
            && workflow.contains("CARGO_DENY_RESULT"),
        "security.yml must run and aggregate Cargo Audit and Cargo Deny"
    );
}

#[test]
fn security_workflow_enables_codeql_and_dependency_review() {
    let workflow = read(".github/workflows/security.yml");
    assert!(
        workflow.contains("github/codeql-action/init@")
            && workflow.contains("github/codeql-action/autobuild@")
            && workflow.contains("github/codeql-action/analyze@"),
        "security.yml must initialize, build, and analyze with CodeQL"
    );
    assert!(
        workflow.contains("actions/dependency-review-action@")
            && workflow.contains("fail-on-severity: high")
            && workflow.contains("name: Security")
            && workflow.contains("CODEQL_RESULT")
            && workflow.contains("DEPENDENCY_REVIEW_RESULT")
            && workflow.contains("CARGO_AUDIT_RESULT")
            && workflow.contains("CARGO_DENY_RESULT")
            && workflow.contains("actions-rust-lang/audit@")
            && workflow.contains("denyWarnings: false")
            && workflow.contains("EmbarkStudios/cargo-deny-action@"),
        "security.yml must run and aggregate CodeQL, Dependency Review, cargo-audit, and cargo-deny"
    );
    assert!(
        workflow.contains("security-events: write"),
        "CodeQL must be allowed to upload SARIF security events"
    );
    assert!(
        workflow.contains("pull-requests: write")
            && workflow.contains("comment-summary-in-pr: always"),
        "Dependency Review must be able to publish its PR summary"
    );
    assert!(
        workflow.contains("pull_request:") && workflow.contains("branches: [develop]"),
        "security checks must run for pull requests and develop pushes"
    );
}

/// The value of a `key: "value"` line in a workflow file.
fn quoted_value<'a>(text: &'a str, key: &str) -> &'a str {
    let prefix = format!("{key}: \"");
    text.split(&prefix)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("{key} must be pinned as a double-quoted value"))
}

#[test]
fn scorecard_workflow_runs_the_pinned_cli_without_a_docker_image() {
    // The required check must not depend on the `ossf/scorecard-action` Docker
    // image. On 2026-11-26 ghcr.io served a broken multi-arch index for v2.6.0
    // (both platform manifests 404), so the image pull failed and the check
    // reddened every branch before any repository code ran. The workflow now
    // downloads the pinned CLI release, verifies it against the SHA-256
    // published in the same release and runs it directly, which moves the gate
    // from a container registry to a GitHub release asset.
    let workflow = read(".github/workflows/scorecard.yml");
    assert!(
        workflow.contains("name: OpenSSF Scorecard"),
        "scorecard.yml must keep the stable check name"
    );
    assert_eq!(
        workflow.matches("uses: ossf/scorecard-action@").count(),
        1,
        "the Docker action may only appear in the publication job"
    );

    let version = quoted_value(&workflow, "SCORECARD_VERSION");
    assert!(
        version.split('.').count() == 3
            && version
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())),
        "SCORECARD_VERSION must be a plain release version (got {version:?})"
    );

    let checksum = quoted_value(&workflow, "SCORECARD_SHA256");
    assert!(
        checksum.len() == 64 && checksum.bytes().all(|b| b.is_ascii_hexdigit()),
        "SCORECARD_SHA256 must be the full checksum from the release (got {checksum:?})"
    );

    assert!(
        workflow.contains("scorecard_${SCORECARD_VERSION}_linux_amd64.tar.gz")
            && workflow.contains("releases/download/v${SCORECARD_VERSION}/${asset}"),
        "the CLI download must be derived from the pinned version, not a floating tag"
    );
    let verify = workflow
        .find("sha256sum --check --strict")
        .expect("the downloaded CLI tarball must be checked against SCORECARD_SHA256");
    let unpack = workflow
        .find("tar --extract --gzip")
        .expect("scorecard.yml must unpack the verified CLI");
    assert!(
        verify < unpack,
        "the checksum must be verified before the tarball is unpacked"
    );

    assert!(
        workflow.contains("ENABLE_SARIF: \"1\"")
            && workflow.contains("--format=sarif")
            && workflow.contains("--policy=.github/scorecard-policy.yml")
            && workflow.contains("--output=scorecard-results.sarif")
            && workflow.contains("--show-details")
            && workflow.contains("GITHUB_AUTH_TOKEN: ${{ secrets.GITHUB_TOKEN }}"),
        "scorecard.yml must run the CLI in SARIF mode with the checked-in policy, finding details and a read-only token"
    );

    // The CLI's `--format=sarif` and `--policy` flag are behind ENABLE_SARIF,
    // and the SARIF writer needs a policy entry for every check it renders:
    // without a policy file it aborts with "missing policy for check".
    let policy = read(".github/scorecard-policy.yml");
    assert!(
        policy.contains("version: 1")
            && policy.contains("policies:")
            && policy.contains("mode: enforced"),
        "the SARIF policy must be a versioned per-check policy"
    );
    for check in [
        "Token-Permissions",
        "Branch-Protection",
        "Pinned-Dependencies",
    ] {
        assert!(
            policy.contains(&format!("  {check}:")),
            "the SARIF policy must cover the {check} check"
        );
    }

    assert!(
        workflow.contains("github/codeql-action/upload-sarif@")
            && workflow.contains("category: openssf-scorecard"),
        "scorecard.yml must upload a distinct Code Scanning SARIF category"
    );
    assert!(
        workflow.contains("persist-credentials: false"),
        "Scorecard must avoid persisted checkout credentials"
    );
    assert!(
        workflow.contains("actions/upload-artifact@")
            && workflow.contains("if-no-files-found: error"),
        "scorecard.yml must retain the SARIF artifact and fail if it is missing"
    );

    // Code-scanning alert #92 (`TokenPermissionsID`, high) scored the workflow
    // 0 for a *top-level* `security-events: write`, although the `scorecard`
    // job already declares the write scope it needs. GitHub applies job-level
    // permissions on their own, so the top-level copy was pure redundancy —
    // dropping it clears the alert without narrowing what the job may do. Keep
    // the workflow default read-only and the writes on the job.
    let before_jobs = workflow
        .split("\njobs:")
        .next()
        .expect("scorecard.yml must declare its jobs");
    let defaults: Vec<&str> = before_jobs
        .split("\npermissions:")
        .nth(1)
        .expect("scorecard.yml must declare workflow-level permissions")
        .lines()
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .collect();
    assert!(
        defaults.iter().all(|line| !line.contains(": write")),
        "scorecard.yml workflow-level permissions must stay read-only: a top-level write \
         scope rates the workflow 0 in Scorecard's Token-Permissions check and \
         re-opens alert #92 (got {defaults:?})"
    );
    assert!(
        defaults.iter().any(|line| line.trim() == "contents: read"),
        "scorecard.yml must keep `contents: read` as the workflow-level token default"
    );
    let jobs = workflow
        .split("\njobs:")
        .nth(1)
        .expect("scorecard.yml must declare its jobs");
    // The required scan job must stay Docker-free; only the publication job
    // may run `ossf/scorecard-action`, and that job is gated to the weekly
    // schedule so a broken action image can never redden a pull request or a
    // `develop` push.
    let publish_at = jobs
        .find("\n  publish:")
        .expect("scorecard.yml must declare the publication job");
    let scan_job = &jobs[..publish_at];
    let publish_job = jobs[publish_at..]
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        scan_job.contains("security-events: write") && !scan_job.contains("id-token: write"),
        "the required scorecard job must keep `security-events: write` for the \
         SARIF upload and must not request `id-token: write`"
    );
    assert!(
        !scan_job.contains("ossf/scorecard-action@") && !scan_job.contains("uses: docker://"),
        "the required scorecard job must not depend on a Docker image"
    );
    // The image may only run where a broken pull cannot block a merge, and only
    // weekly: the API keeps one record per project (last write wins), so a
    // publish on every develop push would re-pull the image to overwrite that
    // record. `push` and `schedule` on the default branch are the triggers the
    // action supports; only the scheduled one is worth the pull.
    let publish_if = publish_job
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("if:"))
        .expect("the publication job must gate its trigger");
    assert!(
        publish_if.contains("github.event_name == 'schedule'")
            && publish_if.contains("refs/heads/develop")
            && !publish_if.contains("'push'")
            && !publish_if.contains("'pull_request'"),
        "the publication job must run on the weekly schedule on the default \
         branch only (got {publish_if:?})"
    );
    assert!(
        publish_job.contains("ossf/scorecard-action@")
            && publish_job.contains("publish_results: true")
            && publish_job.contains("id-token: write")
            && !publish_job.contains("\n        run:"),
        "the publication job must publish with the action and contain no `run:` \
         step (the Scorecard API rejects such a workflow)"
    );
}

#[test]
fn build_caches_do_not_restore_stale_target_artifacts() {
    // `target/` contains compiler-version- and dependency-metadata-specific
    // artifacts. Caching it across stable-toolchain updates caused E0460
    // failures (for example, cfg_expr/system_deps) before the build started.
    // Keep only Cargo's downloaded registry/git data in the shared cache.
    for workflow in ["ci.yml", "nightly.yml"] {
        let content = read(&format!(".github/workflows/{workflow}"));
        assert!(
            !content.contains("            target/"),
            "{workflow} must not cache target/ build artifacts"
        );
        assert!(
            content.contains("cargo-registry-${{ hashFiles('**/Cargo.toml') }}"),
            "{workflow} must key registry caches by Cargo manifests"
        );
        assert!(
            !content.contains("restore-keys:"),
            "{workflow} must not restore an unrelated old Cargo cache"
        );
    }
}

/// Consolidates the three community-dock pins (issue #231 phase 3, was
/// twitch_chat_dock_is_wired_and_covered, chat_dock_supports_kick_and_youtube
/// and kick_engagement_alerts_feed_the_alerts_dock): the Stream-workspace chat
/// dock, the multi-platform workers with token hygiene and shared-chat
/// threading, the stream-info editor and the engagement alert feeds.
#[test]
fn chat_dock_surfaces_are_pinned() {
    // M5 community dock: the chat lives inside the Stream workspace (one
    // Meld-style broadcast page with stream start/stop, chat, stream status
    // and compact audio), no longer as its own sidebar entry. The core worker
    // must keep its local-listener smoke test (deterministic in CI without
    // real network), and the feature must be documented.
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        !app.contains("AppView::Chat") && !app.contains("nav_chat"),
        "the chat must be part of the Stream workspace, not a sidebar view"
    );
    assert!(
        app.contains("fn draw_chat_dock") && app.contains("fn reconcile_chat"),
        "the chat dock must have a draw + reconcile path"
    );
    assert!(
        app.contains("self.draw_chat_dock(&mut cols[0], chat_list_height)"),
        "the Stream workspace must embed the chat dock next to the stream info"
    );
    let core = read("rivulet-core/src/twitch_chat.rs");
    assert!(
        core.contains("worker_connects_and_delivers_messages_to_local_listener"),
        "the Twitch worker must keep its local-listener smoke test"
    );
    // The chat_title values are pinned in the shared feature-i18n parity
    // test at the end of this file.
    let docs = read("docs/twitch-chat.md");
    assert!(
        docs.contains("# Chat Dock") && docs.contains("parse_irc_line"),
        "the chat dock must be documented with its architecture"
    );
    // Sending replies: the worker must expose a non-blocking send that is
    // covered by the local-listener smoke, and the GUI must gate the input on
    // an authenticated connection (OAuth token) because Twitch rejects
    // PRIVMSG from the anonymous nick.
    let core = read("rivulet-core/src/twitch_chat.rs");
    assert!(
        core.contains("pub fn send_message") && core.contains("Msg::SendMessage"),
        "the worker must expose a non-blocking send_message"
    );
    assert!(
        core.contains("PRIVMSG {channel} :{text}"),
        "sending must write a PRIVMSG to the joined channel"
    );
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        app.contains("fn send_chat_message") && app.contains("ChatAction::Send"),
        "the GUI must wire a send path into the chat worker"
    );
    assert!(
        app.contains("chat_send_locked"),
        "the UI must show a lock hint when sending is unavailable"
    );

    // M5 community dock: besides Twitch IRC the chat dock can connect to
    // Kick (Pusher WebSocket) and YouTube (Innertube polling). Each platform
    // worker must keep a deterministic local-listener smoke test, the GUI
    // must offer a platform selector and gate sending correctly (YouTube is
    // read-only), and the feature must be localized and documented.
    let core = read("rivulet-core/src/lib.rs");
    assert!(
        core.contains("pub mod kick_chat") && core.contains("pub mod youtube_chat"),
        "the chat modules must be exported from core"
    );
    let kick = read("rivulet-core/src/kick_chat.rs");
    assert!(
        kick.contains("pub fn parse_kick_event")
            && kick.contains("pub fn kick_chatroom_id")
            && kick.contains("worker_connects_and_delivers_messages_to_local_ws_server"),
        "the Kick worker must have a pure parser, chatroom resolution and a local WS smoke test"
    );
    let youtube = read("rivulet-core/src/youtube_chat.rs");
    assert!(
        youtube.contains("pub fn parse_youtube_payload")
            && youtube.contains("pub fn youtube_initial_continuation")
            && youtube.contains("worker_connects_and_delivers_messages_to_local_http_listener"),
        "the YouTube worker must have pure parsers and a local HTTP smoke test"
    );
    let chat = read("rivulet-core/src/chat.rs");
    assert!(
        chat.contains("pub enum ChatPlatform")
            && chat.contains("pub struct ChatConfig")
            && chat.contains("pub fn can_send"),
        "the chat facade must expose a platform enum, config and send capability"
    );
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        app.contains("chat_accounts") && app.contains("ChatPlatform::all()"),
        "the GUI must manage a chat account list (combined dock)"
    );
    assert!(
        app.contains("rivulet_core::MultiChat::from_configs(&configs)")
            && app.contains("send_chat_message")
            && app.contains("send_chat_reply"),
        "the GUI reconcile must spawn the multi-platform worker and route sends through it"
    );
    // Token hygiene (CodeQL rust/cleartext-logging root fix): the roster
    // must stay token-free — tokens flow from the OS credential vault via a
    // resolver closure straight into the worker configs at spawn time.
    let core_chat = chat;
    assert!(
        !core_chat.contains("#[serde(skip)]\n    pub token")
            && !core_chat.contains("#[serde(skip)]\r\n    pub token"),
        "ChatAccount must not carry a token field at all"
    );
    assert!(
        core_chat.contains("token_of: impl Fn(ChatPlatform, &str) -> String"),
        "MultiChat::new must take a token-resolver callback"
    );
    assert!(
        app.contains("ChatTokenStore::default().save")
            && app.contains(".delete(account.platform, &account.channel)"),
        "the GUI must persist and clean chat tokens only via the OS vault"
    );
    // Alert #93 (rust/cleartext-logging): the roster round-trip test printed a
    // 300-character slice of the persisted app state with a leftover
    // `eprintln!("DEBUG …")` line. The assertions next to it already prove the
    // roster is token-free, so the print carried no evidence and only widened
    // the blast radius of a future regression. A debug print of app state must
    // not come back through another test.
    assert!(
        !app.contains("DEBUG chat_accounts") && !app.contains("eprintln!(\"DEBUG"),
        "GUI sources must not print debuggable app state (CodeQL rust/cleartext-logging)"
    );
    assert!(
        app.contains("chat_last_send_outcomes"),
        "the dock must keep per-platform broadcast outcomes for the feedback line"
    );
    assert!(
        app.contains("chat_read_only") && app.contains("ChatPlatform::YouTube"),
        "YouTube chat must be marked read-only in the GUI"
    );
    // The Kick/YouTube chat keys are pinned in the shared feature-i18n
    // parity test at the end of this file.
    let docs = read("docs/twitch-chat.md");
    assert!(
        docs.contains("Kick") && docs.contains("YouTube"),
        "the chat dock documentation must cover Kick and YouTube"
    );
    assert!(
        docs.contains("Combined multi-platform dock"),
        "the chat dock documentation must describe the combined account model"
    );
    // Twitch Shared Chat attribution: the parser must carry the originating
    // room (`source-room-id`) through the pipeline, the dock must badge it,
    // and the synthetic docs line must be pinned as a parser test.
    let twitch = read("rivulet-core/src/twitch_chat.rs");
    assert!(
        twitch.contains("pub source_room_id: Option<String>")
            && twitch.contains("\"source-room-id\"")
            && twitch.contains("fn parses_shared_chat_source_attribution"),
        "the Twitch parser must carry source-room-id and pin the docs line as a test"
    );
    // Reply threading across shared sessions: the delivery id (joined room)
    // — never the origin source-id — must be the reply parent, verified end
    // to end against the local IRC fixture and documented.
    assert!(
        twitch.contains("fn replies_target_the_shared_chat_delivery_id_of_the_joined_room"),
        "shared-chat reply threading must be pinned by the worker test"
    );
    assert!(
        docs.contains("Threaded replies to foreign session messages work"),
        "the chat docs must state the shared-session reply semantics"
    );
    assert!(
        app.contains("message.source_room_id"),
        "the dock must badge shared-chat source rooms with a translated tooltip"
    );
    // Room-name resolution: the numeric source-room-id must be resolvable to
    // a channel login through the cached Helix lookup service, and the dock
    // must render through it (raw id until the lookup lands).
    let rooms = read("rivulet-core/src/chat_rooms.rs");
    assert!(
        rooms.contains("pub struct SharedRoomNameService")
            && rooms.contains("pub fn helix_users_by_id")
            && rooms.contains("MAX_ROOM_NAME_CACHE")
            && rooms.contains("fn helix_resolver_hits_the_users_endpoint_with_headers"),
        "the room-name service must provide the cached Helix lookup with tests"
    );
    assert!(
        core.contains("pub mod chat_rooms") && core.contains("SharedRoomNameService"),
        "the room-name service must be exported from core"
    );
    assert!(
        app.contains("fn shared_room_badge") && app.contains("chat_room_name_rx"),
        "the dock must resolve room ids through the background lookup"
    );
    assert!(
        docs.contains("Shared Chat"),
        "the chat dock documentation must describe shared-chat attribution"
    );
    // Stream-info editor: per-platform drafts (each platform holds its own
    // title/game, #214) and apply-to-all must stay wired through the core
    // API with per-platform outcomes and vault-only token access.
    let core_stream = read("rivulet-core/src/stream_info.rs");
    assert!(
        app.contains("fn apply_chat_stream_info")
            && app.contains("update_platform_stream_info")
            && app.contains("chat_info_apply_all")
            && app.contains("chat_info_scope_all"),
        "the dock must offer per-platform drafts, per-platform updates, and apply-to-all"
    );
    assert!(
        core_stream.contains("pub fn index(self) -> usize"),
        "InfoPlatform must expose a stable per-platform array index"
    );
    assert!(
        app.contains("fn chat_info_credentials_for"),
        "stream-info credentials must be resolved through the dedicated resolver"
    );
    assert!(
        core_stream.contains("fn update_platform_stream_info")
            && core_stream.contains("fn twitch_game_id")
            && core_stream.contains("fn kick_category_id"),
        "the core stream-info API must keep the per-platform updaters and id lookups"
    );
    assert!(
        app.contains("chat_info_outcomes"),
        "stream-info outcomes must be reported per platform"
    );
    // The stream-info editor keys are pinned in the shared feature-i18n
    // parity test at the end of this file.
    assert!(
        docs.contains("Stream info editor"),
        "the chat dock documentation must describe the stream-info editor"
    );

    // Kick subs/gifts are parsed from the same Pusher chat stream the chat
    // worker already maintains: the parser must stay pure and tested, the
    // worker must route engagement payloads to a dedicated alert channel,
    // the MultiChat facade must expose those receivers, the combined alerts
    // dock must drain them, and the feature must be documented.
    let kick = read("rivulet-core/src/kick_chat.rs");
    assert!(
        kick.contains("pub fn parse_kick_alert_event")
            && kick.contains("fn parses_subscription_event")
            && kick.contains("fn parses_gifted_subscriptions_event")
            && kick.contains("fn worker_delivers_engagement_events_to_the_alert_receiver"),
        "the Kick worker must parse engagement events and pin them with parser + worker tests"
    );
    assert!(
        kick.contains("alert_tx.send(event)"),
        "the Kick worker loop must route parsed alerts to the alert channel"
    );
    let chat = read("rivulet-core/src/chat.rs");
    assert!(
        chat.contains("pub fn alerts(&self)") && chat.contains("pub fn alert_receivers("),
        "the chat facades must expose the engagement receivers"
    );
    // YouTube engagement: Super Chats, Super Stickers and new members are
    // parsed from the same Innertube poll feed as the chat messages.
    let youtube = read("rivulet-core/src/youtube_chat.rs");
    assert!(
        youtube.contains("pub fn parse_youtube_alert_events")
            && youtube.contains("fn parses_super_chat_into_a_donation_event")
            && youtube.contains("fn parses_super_sticker_ticker_into_a_donation_event")
            && youtube.contains("fn parses_new_member_ticker_but_skips_milestones")
            && youtube.contains("fn worker_delivers_super_chats_to_the_alert_receiver"),
        "the YouTube worker must parse engagement events and pin them with parser + worker tests"
    );
    assert!(
        youtube.contains("liveChatPaidMessageRenderer")
            && youtube.contains("liveChatPaidStickerRenderer")
            && youtube.contains("liveChatMembershipItemRenderer"),
        "the YouTube parser must keep covering the three Innertube renderers"
    );
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        app.contains("multi.alert_receivers_by_platform()")
            && app.contains("fn kick_engagement_events_drain_into_both_docks_with_badge")
            && app.contains("fn youtube_super_chat_renders_as_a_donation_line_with_badge"),
        "the GUI reconcile must drain chat-worker alerts (platform-tagged for the rate limiter) and pin the rendering"
    );
    let docs = read("docs/alerts-ingest.md");
    assert!(
        docs.contains("Kick") && docs.contains("Super Chat"),
        "the alerts docs must cover the Kick and YouTube engagement sources"
    );
}

/// Consolidates the two stream-extras pins (issue #231 phase 3, was
/// restream_multitarget_fanout_is_wired_and_documented and
/// autoclip_chat_driven_replay_save_is_wired): the multi-platform restream
/// fan-out and the chat-driven auto-clip spike detector.
#[test]
fn restream_and_autoclip_surfaces_are_pinned() {
    // M6 multi-platform restream: the engine already has MultistreamSettings
    // with per-target fan-out, but the GUI must expose add/remove controls,
    // wire MultistreamSettings before streaming starts, and the feature must
    // be localized and documented.
    let core = read("rivulet-core/src/stream.rs");
    assert!(
        core.contains("pub struct MultistreamSettings")
            && core.contains("pub struct StreamTarget")
            && core.contains("pub fn add_target")
            && core.contains("MAX_TARGETS"),
        "stream.rs must expose MultistreamSettings with add_target and MAX_TARGETS"
    );
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        app.contains("restream_targets") && app.contains("RestreamTargetConfig"),
        "the GUI must have restream target fields and config type"
    );
    assert!(
        app.contains("apply_restream_targets") && app.contains("set_multistream_settings"),
        "the GUI must wire MultistreamSettings into the engine before streaming"
    );
    assert!(
        app.contains("draw_restream_section"),
        "the GUI must draw a restream section in the stream view"
    );
    assert!(
        app.contains("restream_add_target") && app.contains("restream_remove_target"),
        "the GUI must offer add/remove target controls with i18n keys"
    );
    // The restream keys are pinned in the shared feature-i18n parity test
    // at the end of this file.
    let readme = read("README.md");
    assert!(
        readme.contains("Multi-platform restream") && readme.contains("restream"),
        "README must reference the multi-platform restream feature"
    );

    // M6 chat-driven auto-clips: the autoclip module must expose a config
    // type, a spike detector, and a !clip command parser; the GUI must offer
    // settings controls, and the feature must be localized.
    let core = read("rivulet-core/src/lib.rs");
    assert!(
        core.contains("pub mod autoclip") && core.contains("pub use autoclip"),
        "the autoclip module must be exported from core"
    );
    let autoclip = read("rivulet-core/src/autoclip.rs");
    assert!(
        autoclip.contains("pub struct AutoClipConfig")
            && autoclip.contains("pub struct SpikeDetector")
            && autoclip.contains("pub fn handle_clip_command"),
        "autoclip.rs must expose config, spike detector and clip command parser"
    );
    assert!(
        autoclip.contains("spike_threshold") && autoclip.contains("cooldown"),
        "config must have spike_threshold and cooldown fields"
    );
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        app.contains("auto_clip_config") && app.contains("auto_clip_detector"),
        "the GUI must have auto-clip config and detector fields"
    );
    assert!(
        app.contains("draw_auto_clip_section"),
        "the GUI must draw an auto-clip section in the stream view"
    );
    // The auto-clip keys are pinned in the shared feature-i18n parity test
    // at the end of this file.
}

#[test]
fn vst3_host_boundary_and_skeleton_are_wired() {
    // Z96-1 + Z96-2: the VST3 module must expose the host boundary trait,
    // the Windows host skeleton, and the skip-on-error contract.
    let vst3 = read("rivulet-core/src/vst3.rs");
    for marker in [
        "pub trait VstHost",
        "pub struct WindowsVstHost",
        "pub fn resolve_bundle_path",
        "pub enum HostLoadResult",
        "pub enum SkipReason",
        "pub struct HostHandle",
        "pub struct ChainLoadResults",
        "fn load_chain",
        "impl VstHost for WindowsVstHost",
        "fn stage_bundle_resolve",
        "fn stage_factory_obtain",
        "fn stage_processor_create",
    ] {
        assert!(vst3.contains(marker), "vst3.rs must provide {marker}");
    }
    // Windows-only: LoadLibraryW / find_vst3_dll (behind #[cfg(target_os = "windows")])
    assert!(
        vst3.contains("LoadLibraryW") && vst3.contains("find_vst3_dll"),
        "vst3.rs must use LoadLibraryW and find_vst3_dll for Windows DLL loading"
    );
    // The boundary doc must exist and carry the honest platform matrix
    // (Z96-4): Windows skeleton shipped, macOS/Linux as follow-up, and the
    // CI gating note.
    let doc = read("docs/vst3-host-boundary.md");
    assert!(
        doc.contains("VstHost") && doc.contains("HostLoadResult"),
        "docs/vst3-host-boundary.md must document the host boundary"
    );
    for marker in [
        "Skeleton shipped",
        "Follow-up (stubs skip cleanly)",
        "vst3_host_boundary_and_skeleton_are_wired",
    ] {
        assert!(
            doc.contains(marker),
            "docs/vst3-host-boundary.md platform matrix must state {marker}"
        );
    }
    // Z96-4: docs/vst3.md must document what hosting means today and what it
    // explicitly does NOT include, with the platform matrix and gating rules.
    let vst3_doc = read("docs/vst3.md");
    for marker in [
        "Z96-4",
        "NICHT dabei",
        "Plattform-Matrix und Gating",
        "vst3_host_boundary_and_skeleton_are_wired",
    ] {
        assert!(
            vst3_doc.contains(marker),
            "docs/vst3.md must contain the Z96-4 marker {marker}"
        );
    }
    // README M5 must state the honest VST3 status (contract + skeleton, audio
    // routing open) and link the docs.
    let readme = read("README.md");
    assert!(readme.contains("VST3"));
    assert!(
        readme.contains("Hosting contract shipped")
            && readme.contains("Windows COM host skeleton shipped"),
        "README M5 VST3 bullet must state the Z96-1/Z96-2 status"
    );
    assert!(
        readme.contains("audio routing through loaded plugins") && readme.contains("docs/vst3.md"),
        "README must name the open follow-up and link docs/vst3.md"
    );
}

#[test]
fn chat_outbound_is_rate_limited_per_platform() {
    // The bot must never burst against a platform limit: every outbound chat
    // send passes through a shared token-bucket limiter in core. Twitch's
    // documented global ceiling is 20 messages / 30 s for non-privileged
    // accounts; Kick has no published limits (undocumented API) so its default
    // throttles harder; YouTube's official insert costs ~200 quota units, so
    // its default is quota-bounded (one send per ~29 min burst). All defaults are
    // configurable per platform.
    let limiter = read("rivulet-core/src/rate_limit.rs");
    for marker in [
        "pub struct RateLimitConfig",
        "pub struct RateLimiter",
        "pub fn try_acquire",
        "pub fn with_clock",
        "pub const fn twitch_default",
        "pub const fn kick_default",
        "pub const fn youtube_default",
        "burst_is_limited_to_capacity",
        "tokens_refill_over_the_window",
    ] {
        assert!(
            limiter.contains(marker),
            "rate_limit.rs must provide {marker}"
        );
    }
    // The defaults must encode the documented/conservative ceilings: Twitch
    // 20/30s, Kick lower than Twitch, YouTube capacity 1 (serialized sends)
    // refilling once per 1_728 s — exactly the ~50 sends/day its API quota allows.
    assert!(limiter.contains("capacity: 20") && limiter.contains("window_secs: 30"));
    assert!(limiter.contains("capacity: 10") && limiter.contains("window_secs: 30"));
    assert!(limiter.contains("capacity: 1") && limiter.contains("window_secs: 1_728"));
    // The chat facade must apply the limiter before enqueueing and expose the
    // remaining budget for the status line.
    let chat = read("rivulet-core/src/chat.rs");
    assert!(
        chat.contains("limiter: Mutex<RateLimiter>")
            && chat.contains("pub fn send_message")
            && chat.contains("pub fn rate_limit_config")
            && chat.contains("pub fn rate_limit_remaining")
            && chat.contains("platform rate limit exhausted"),
        "the chat facade must gate sends through the limiter and expose the budget"
    );
    assert!(
        chat.contains("ChatPlatform::Twitch => RateLimitConfig::twitch_default()")
            && chat.contains("ChatPlatform::Kick => RateLimitConfig::kick_default()")
            && chat.contains("ChatPlatform::YouTube => RateLimitConfig::youtube_default()"),
        "the facade must pick the platform default when no explicit limit is set"
    );
    assert!(
        chat.contains("send_message_drops_when_custom_rate_limit_is_exhausted"),
        "the facade-level rate-limit rejection must be covered by a test"
    );
    // The dock must surface the live budget above the input so throttling is
    // visible before a send is silently dropped (budget line + pause notice).
    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains("fn chat_rate_budget")
            && gui.contains("rate_limit_remaining()")
            && gui.contains("chat_rate_budget")
            && gui.contains("chat_rate_limited"),
        "the chat dock must read and render the send budget"
    );
    // The budget line carries a tooltip with the platform + window the limit
    // applies over (e.g. “20 messages per 30 s on Twitch”), so the bare
    // numbers stay compact but nothing is hidden.
    assert!(
        gui.contains("fn chat_rate_limit_detail")
            && gui.contains("chat_rate_window")
            && gui.contains("on_hover_text(tooltip)"),
        "the budget tooltip must expose platform and window"
    );
    assert!(
        gui.contains("chat_rate_budget_reports_limiter_state")
            && gui.contains("chat_rate_limit_detail_reports_platform_and_window"),
        "the budget accessors must be covered by GUI behavior tests"
    );
    // The budget strings are pinned in the shared feature-i18n parity test
    // at the end of this file.
    // The platform compliance contract (M10 issue #100) stays documented.
    let readme = read("README.md");
    assert!(readme.contains("20 messages/30 s"));
    let gates = read("docs/milestone-quality-gates.md");
    assert!(gates.contains("20-messages/30-s"));
}

#[test]
fn youtube_official_send_path_is_quota_accounted_and_masked() {
    // M10 issue #100 claims YouTube sends through the official Live
    // Streaming API with quota accounting and falls back to the read-only
    // Innertube poller without or over quota. This guard pins that claim to
    // the code so the docs cannot drift back into describing a send path
    // that does not exist.
    let youtube = read("rivulet-core/src/youtube_chat.rs");
    for marker in [
        "pub fn youtube_send_message",
        "liveChatMessages.insert",
        "pub const INSERT_UNITS: u32 = 200;",
        "pub const DAILY_UNITS: u32 = 10_000;",
    ] {
        assert!(
            youtube.contains(marker),
            "youtube_chat.rs must provide {marker}"
        );
    }
    // The insert call itself: official snippet fields, the parentId threading,
    // and a percent-encoded form body (chat text is full of spaces).
    for marker in [
        "snippet.liveChatId",
        "snippet.textOriginal",
        "snippet.parentId",
        "part=snippet&key=",
        "youtube.force-ssl",
        "form_encode_component",
    ] {
        assert!(
            youtube.contains(marker),
            "the official insert path must carry {marker}"
        );
    }
    // Quota accounting: a local budget that stops sends before Google does,
    // a server-side refusal that pins the account to read-only for the day,
    // and a UTC day rollover.
    for marker in [
        "pub struct YouTubeQuota",
        "pub fn try_acquire",
        "pub fn exhaust",
        "pub fn remaining_sends",
        "fn roll_day",
        "youtube_quota_exhausted",
        "quotaExceeded",
        "dailyLimitExceeded",
    ] {
        assert!(
            youtube.contains(marker),
            "the YouTube quota contract must contain {marker}"
        );
    }
    assert!(
        youtube.contains("http_status_as_error(false)"),
        "a quota refusal must keep its body readable, otherwise an exhausted \
         budget is indistinguishable from a bad token"
    );
    // Observer mode is the documented fallback, and it has to hold for every
    // incomplete combination of the three required inputs.
    assert!(
        youtube.contains("worker_stays_read_only_when_the_send_contract_is_incomplete"),
        "the incomplete-contract fallback must be covered by a test"
    );
    // Secrets stay out of Debug output and out of the logs.
    assert!(
        youtube.contains("masked_secret")
            && youtube.contains("<missing>")
            && youtube.contains("<set:"),
        "credential Debug output must mask the values"
    );
    for marker in [
        "credentials_are_masked_in_debug_output",
        "quota_stops_sends_once_the_daily_budget_is_spent",
        "quota_resets_at_the_utc_day_boundary",
        "quota_refusal_is_classified_as_exhausted_not_as_a_bad_token",
        "insert_reaches_the_official_endpoint_and_carries_bearer_and_key",
        "worker_sends_through_the_official_api_and_threads_replies",
    ] {
        assert!(
            youtube.contains(marker),
            "the YouTube send path must be covered by the test {marker}"
        );
    }

    // The facade must actually open YouTube: no hard-coded read-only branch,
    // and replies routed through parentId rather than refused.
    let chat = read("rivulet-core/src/chat.rs");
    for marker in [
        "pub fn can_send",
        "ChatInner::YouTube(c) => c.can_send()",
        "ChatInner::YouTube(c) => c.send_reply(text, reply_to_id)",
        "pub fn quota_exhausted",
        "pub fn any_quota_exhausted",
        "pub fn save_api_key",
        "pub fn load_api_key",
        "youtube_api_key",
        "youtube_live_chat_id",
    ] {
        assert!(chat.contains(marker), "the chat facade must carry {marker}");
    }
    assert!(
        !chat.contains("!matches!(self.inner, ChatInner::YouTube(_))"),
        "the YouTube branch must not blanket-refuse sends any more"
    );
    for marker in [
        "youtube_sends_only_with_the_complete_official_contract",
        "a_budget_smaller_than_one_insert_is_read_only_without_faking_a_config_error",
    ] {
        assert!(
            chat.contains(marker),
            "the facade behaviour must be covered by the test {marker}"
        );
    }

    // The masked auth/scope matrix: presence only, never a value.
    assert!(
        chat.contains("auth_matrix_reports_presence_but_never_a_value")
            && chat.contains("auth_matrix_names_the_platform_specific_requirements"),
        "the auth/scope matrix must be covered by tests"
    );

    // The dock asks the workers whether they can send and shows the matrix.
    let gui = read("rivulet-gui/src/app.rs");
    for marker in [
        "fn chat_sendable_platforms",
        "fn chat_auth_matrix",
        "rivulet_core::chat_auth_matrix",
        "chat_youtube_read_only",
        "chat_api_key_hint_youtube",
        "chat_oauth_hint_youtube",
        "chat_live_chat_id_hint",
        "chat_youtube_quota_hint",
        "MultiChat::any_quota_exhausted",
        "load_api_key",
        "youtube_live_chat_id",
    ] {
        assert!(gui.contains(marker), "the chat dock must carry {marker}");
    }
    assert!(
        !gui.contains(".any(|a| a.platform != rivulet_core::ChatPlatform::YouTube)"),
        "the send input must follow real worker capability, not a platform \
         blacklist that would also hide a fully configured YouTube account"
    );
    for marker in [
        "chat_send_input_follows_worker_capability_not_the_platform_list",
        "chat_auth_matrix_marks_a_youtube_account_read_only_without_credentials",
        "youtube_quota_state_is_reported_separately_from_configuration",
    ] {
        assert!(
            gui.contains(marker),
            "the dock behaviour must be covered by the test {marker}"
        );
    }

    // Every new credential string exists in both locales (the shared
    // feature-i18n parity test checks the key sets match).
    let i18n = read("rivulet-core/src/i18n.rs");
    for key in [
        "chat_oauth_hint_youtube",
        "chat_api_key_hint_youtube",
        "chat_live_chat_id_hint",
        "chat_youtube_quota_hint",
        "chat_youtube_read_only",
    ] {
        assert_eq!(
            i18n.matches(&format!("\"{key}\"")).count(),
            2,
            "{key} must exist in both the English and the German locale"
        );
    }

    // The documented gate wording stays in sync with the implementation.
    let gates = read("docs/milestone-quality-gates.md");
    assert!(
        gates.contains("YouTube sends through the official Live Streaming API")
            && gates.contains("`insert` ≈ 200 units"),
        "the M10 gate must keep describing the official send path"
    );
    let docs = read("docs/twitch-chat.md");
    for marker in [
        "liveChatMessages.insert",
        "liveChatId",
        "parentId",
        "YouTubeQuota",
    ] {
        assert!(
            docs.contains(marker),
            "docs/twitch-chat.md must document {marker}"
        );
    }
    let readme = read("README.md");
    assert!(
        readme.contains("read-only Innertube poller"),
        "the README must keep documenting the read-only fallback"
    );
}

#[test]
fn crash_report_stays_local_and_redacted() {
    // The failure this guards against is quiet and one-sided: a crash-report
    // feature that silently grows an outbound transport. The user is told
    // "nothing is transmitted", so a later `reqwest`/`ureq` call or a token
    // in the config would break a privacy promise the UI makes in two
    // languages. The core module must therefore have no transport, no
    // secrets, and no way to produce an unredacted bundle.
    let core = read("rivulet-core/src/crash_report.rs");
    assert!(
        core.contains("Generated on-device by Rivulet. Nothing was transmitted"),
        "the report body must state that nothing left the device"
    );
    assert!(
        core.contains("out.push_str(\"<user>\");")
            && core.contains("out.push_str(\"<redacted stream URL>\");"),
        "both redaction placeholders must be emitted, not merely mentioned"
    );
    assert!(
        core.contains(r"- stream URLs redacted: {}\n- home paths redacted: {}\n"),
        "every redaction must be disclosed in the report, not silent"
    );
    // No network client in the crash path. `ureq` appears elsewhere in
    // rivulet-core (chat, stream info), so scope the check to this module.
    for forbidden in [
        "ureq::",
        "reqwest",
        "http://",
        "https://api.github.com",
        "TcpStream",
    ] {
        assert!(
            !core.contains(forbidden),
            "crash_report.rs must not reference {forbidden}: the report path stays local"
        );
    }
    // The public surface must offer no unredacted accessor: the only way to
    // get a body is `build_report`, which always redacts.
    for entry in ["pub fn build_report(", "pub fn issue_url("] {
        assert!(core.contains(entry), "the module must expose {entry}");
    }
    assert!(
        !core.contains("pub fn raw_log") && !core.contains("pub fn unredacted"),
        "the module must not expose an unredacted escape hatch"
    );

    // The GUI must hand the report to the clipboard, not to a socket, and the
    // Settings button has to exist in both locales.
    let gui = read("rivulet-gui/src/app.rs");
    for marker in [
        "crash_report_pending",
        "crash_report_text",
        "crash_report_url",
        "fn build_crash_report",
        "fn drain_crash_report",
        "fn reconcile_crash_report",
        "ctx.copy_text(report)",
        "rivulet_core::crash_report::build_report",
        "rivulet_core::crash_report::issue_url",
    ] {
        assert!(gui.contains(marker), "the GUI must carry {marker}");
    }
    // Exactly one drain point, and it must *take* the report: without the
    // take the browser would reopen every frame, long after the user closed
    // the tab.
    assert_eq!(
        gui.matches("fn drain_crash_report(&mut self)").count(),
        1,
        "the crash-report drain must have exactly one definition"
    );
    assert!(
        gui.contains("self.crash_report_text.take()")
            && gui.contains("self.crash_report_url.take()"),
        "the drain must consume the report and the URL"
    );
    assert!(
        gui.contains("if let Some((report, url)) = self.drain_crash_report()"),
        "the update loop must go through the single drain point"
    );
    assert!(
        !gui.contains("GITHUB_TOKEN") && !gui.contains("github_token"),
        "the crash-report path must not need a token"
    );

    let i18n = read("rivulet-core/src/i18n.rs");
    for key in [
        "crash_report_section",
        "crash_report_button",
        "crash_report_note",
        "crash_report_ready",
        "crash_report_no_crash",
    ] {
        assert_eq!(
            i18n.matches(&format!("\"{key}\"")).count(),
            2,
            "{key} must exist in both the English and the German locale"
        );
    }

    // The docs must keep telling the truth about the manual procedure, which
    // is still the fallback when the button is not used.
    let logging = read("docs/logging.md");
    assert!(
        logging.contains("Crash reports from the Settings tab")
            && logging.contains("Copy crash report and open a prefilled issue"),
        "docs/logging.md must document the crash-report button next to the manual procedure"
    );
    assert!(
        logging.contains("Rivulet transmits nothing"),
        "docs/logging.md must state plainly that the button transmits nothing"
    );
    assert!(
        logging.contains("## Reporting a problem manually"),
        "the manual procedure must stay documented as the fallback"
    );
    assert!(
        !read("README.md").contains("Rivulet sends crash reports automatically"),
        "the README must not claim automatic reporting"
    );
}

#[test]
fn m8_closeout_statements_match_across_readme_gate_and_report() {
    // Milestone boundaries are where documentation lies cluster, and the
    // close-out is the boundary where the lie is easiest: a milestone that
    // calls itself delivered while its own report still lists open findings,
    // or a gate that keeps hedging while the roadmap shows six ticks. M7 had
    // the mirror failure — three documents claiming the opposite of reality.
    // So the three surfaces that describe M8 are pinned against each other:
    // the README section, the quality-gate section and the completion report
    // must agree on the status, on the six workstream issues and on what is
    // still open.
    let readme = read("README.md");
    let gates = read("docs/milestone-quality-gates.md");
    let report = read("docs/m8-automation-completion-report.md");

    // Scope both milestone documents by ASCII anchors so the assertions cannot
    // be satisfied or broken by an unrelated part of the file. The README
    // anchor has to be the full section header, not the plain title: the
    // milestone table row above carries the same wording and would win
    // otherwise. The report is only about M8, so it is used whole.
    let readme_m8_section = readme
        .split("### 📦 M8 – Embeddable Engine & API")
        .nth(1)
        .and_then(|rest| rest.split("### ⚡ M9").next())
        .unwrap_or_default();
    assert!(
        !readme_m8_section.is_empty(),
        "the README must still have an M8 section"
    );
    let gates_m8_section = gates
        .split("### M8: Embeddable Engine and API")
        .nth(1)
        .and_then(|rest| rest.split("### M9:").next())
        .unwrap_or_default();
    assert!(
        !gates_m8_section.is_empty(),
        "the quality gate must still have an M8 section"
    );

    // Every surface says delivered, and none of them still claims work in
    // progress: a stale "In progress" next to six ticked boxes is the same
    // drift in the other direction, and it is what a reader would believe.
    for (label, section) in [
        ("README M8 section", readme_m8_section),
        ("M8 quality gate", gates_m8_section),
        ("M8 completion report", report.as_str()),
    ] {
        assert!(
            section.contains("Delivered"),
            "the {label} must state that M8 is delivered"
        );
        assert!(
            !section.contains("In progress"),
            "the {label} must not still claim M8 is in progress now that all six workstreams are delivered"
        );
        assert!(
            !section.contains("**Status: Planned"),
            "the {label} must not still claim Planned"
        );
    }

    // The milestone table row, scoped so the M9/M10 rows cannot satisfy it.
    let m8_row = readme
        .lines()
        .find(|line| line.starts_with("| M8 – Embeddable Engine & API |"))
        .expect("the README milestone table must still have an M8 row");
    assert!(
        m8_row.contains("Delivered"),
        "the README M8 milestone row must show the milestone as delivered"
    );
    assert!(
        !m8_row.contains("In progress") && !m8_row.contains("Planned"),
        "the README M8 milestone row must not contradict the section below it"
    );

    // All six workstream issues are named in all three surfaces. The gate maps
    // them to criteria, the README to the roadmap checkboxes, the report to the
    // delivery table — an issue that disappears from one of them is how a
    // workstream silently leaves the milestone's story.
    for issue in ["#292", "#293", "#294", "#295", "#296", "#297"] {
        for (label, section) in [
            ("README M8 section", readme_m8_section),
            ("M8 quality gate", gates_m8_section),
            ("M8 completion report", report.as_str()),
        ] {
            assert!(
                section.contains(issue),
                "the {label} must reference {issue}"
            );
        }
    }
    // The roadmap checkboxes and the issues are the same six items, so both
    // lists have to stay complete — a missing checkbox or a missing issue is
    // the same silent drift the M7 guard caught. All six are delivered now: a
    // premature tick fails here, and so does an unchecked one the report calls
    // delivered.
    assert_eq!(
        readme_m8_section.matches("- [x]").count(),
        6,
        "the README M8 section must check all six delivered workstreams"
    );
    assert_eq!(
        readme_m8_section.matches("- [ ]").count(),
        0,
        "the README M8 section must not leave a workstream unchecked"
    );
    let readme_m8_checkboxes = [
        ("#292", "- [x]"),
        ("#293", "- [x]"),
        ("#294", "- [x]"),
        ("#295", "- [x]"),
        ("#296", "- [x]"),
        ("#297", "- [x]"),
    ];
    for (issue, expected) in readme_m8_checkboxes {
        let line = readme_m8_section
            .lines()
            .find(|line| line.starts_with("- [") && line.contains(issue))
            .unwrap_or_else(|| {
                panic!("the README M8 section must still carry a checkbox for {issue}")
            });
        assert!(
            line.starts_with(expected),
            "the README M8 checkbox for {issue} must be {expected}, got: {line}"
        );
    }
    assert_eq!(
        gates_m8_section
            .matches("https://github.com/thoser666/Rivulet/issues/29")
            .count(),
        6,
        "the M8 quality gate must link each workstream issue exactly once"
    );

    // A delivered milestone must not read as an unconditional pass while its
    // own report lists open findings: the gate has to name the follow-ups it
    // closed on, and the report has to list each of them with a verdict.
    for finding in ["F-M8-003", "F-M8-004", "F-M8-005", "F-M8-006"] {
        assert!(
            gates_m8_section.contains(finding),
            "the M8 quality gate must name {finding} among the follow-ups it closed with"
        );
        assert!(
            report.contains(finding),
            "the M8 completion report must list {finding}"
        );
    }
    assert!(
        !gates_m8_section.contains("gate passed"),
        "no unconditional gate pass may sit next to four named follow-ups"
    );

    // The two evidence findings of the first conditional pass were closed by
    // this workstream; the report must keep naming them and their closures, so
    // a later reader can tell which gap was fixed and which is still open.
    for finding in ["F-M8-001", "F-M8-002"] {
        let row = report
            .lines()
            .find(|line| line.starts_with(&format!("| {finding} |")))
            .unwrap_or_else(|| panic!("the M8 completion report must keep the {finding} row"));
        assert!(
            row.contains("closed"),
            "the {finding} row must record that it is closed, got: {row}"
        );
    }
    for (finding, issue) in [
        ("F-M8-003", "342"),
        ("F-M8-004", "343"),
        ("F-M8-005", "344"),
        ("F-M8-006", "345"),
    ] {
        let row = report
            .lines()
            .find(|line| line.starts_with(&format!("| {finding} |")))
            .unwrap_or_else(|| panic!("the M8 completion report must keep the {finding} row"));
        assert!(
            row.contains(&format!("/issues/{issue}")),
            "the {finding} row must link its tracking issue #{issue}, got: {row}"
        );
    }
    // A finding that was fixed after the closeout says so in its own row; the
    // remaining ones are still recorded as open. Naming the IDs rather than
    // counting words keeps the three surfaces tied to the report's table.
    // F-M8-004 is the one finding still open, so its row must say so.
    let open_row = report
        .lines()
        .find(|line| line.starts_with("| F-M8-004 |"))
        .unwrap_or_else(|| panic!("the M8 completion report must keep the F-M8-004 row"));
    assert!(
        open_row.contains("| open |"),
        "the still-unfixed F-M8-004 row must be recorded as open, got: {open_row}"
    );
    for finding in ["F-M8-003", "F-M8-005", "F-M8-006"] {
        let row = report
            .lines()
            .find(|line| line.starts_with(&format!("| {finding} |")))
            .unwrap_or_else(|| panic!("the M8 completion report must keep the {finding} row"));
        assert!(
            row.contains("closed"),
            "the fixed {finding} row must record its closure, got: {row}"
        );
    }

    // The acceptance criterion is that *every* gate criterion is recorded
    // individually as satisfied/partial/open — no collapsed "gate passed"
    // beside named follow-ups. Read the criteria table out of the report and
    // require a verdict per row, then check the prose counts against the table:
    // changing a verdict without updating the numbers fails here.
    let criteria_section = report
        .split("## Quality-gate criteria (M8)")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_default();
    assert!(
        !criteria_section.is_empty(),
        "the report must keep its own '## Quality-gate criteria (M8)' section"
    );
    let criteria_rows: Vec<&str> = criteria_section
        .lines()
        .filter(|line| line.starts_with("| "))
        .filter(|line| !line.contains("---") && !line.contains("| Status |"))
        .collect();
    assert!(
        criteria_rows.len() >= 8,
        "the M8 gate has at least nine criteria; the report lists {} row(s)",
        criteria_rows.len()
    );
    let satisfied = criteria_rows
        .iter()
        .filter(|line| line.contains("satisfied"))
        .count();
    let partial = criteria_rows
        .iter()
        .filter(|line| line.contains("partial"))
        .count();
    for line in &criteria_rows {
        assert!(
            line.contains("satisfied") || line.contains("partial") || line.contains("open"),
            "every gate criterion needs its own verdict (satisfied/partial/open): {line}"
        );
    }
    assert_eq!(
        satisfied + partial,
        criteria_rows.len(),
        "every criterion row is either satisfied or partial here; a third verdict would need the prose below to say so"
    );
    let number_word = |value: usize| -> &'static str {
        match value {
            0 => "zero",
            1 => "one",
            2 => "two",
            3 => "three",
            4 => "four",
            5 => "five",
            6 => "six",
            7 => "seven",
            8 => "eight",
            9 => "nine",
            _ => "many",
        }
    };
    // The summary line states the verdict counts; the table is the source of
    // truth, so the sentence has to follow it.
    assert!(
        report.contains(&format!(
            "{} satisfied, {} partial",
            number_word(satisfied),
            number_word(partial)
        )),
        "the report's summary must state the counts the criteria table carries: {satisfied} satisfied, {partial} partial"
    );
    // Every surface names the follow-ups that are still open, and the report's
    // own table decides which those are. Counting them in prose was brittle:
    // the count changes when a follow-up is fixed, the IDs do not.
    let open_findings: Vec<&str> = report
        .lines()
        .filter(|line| line.starts_with("| F-M8-"))
        .filter(|line| line.contains("| open |"))
        .filter_map(|line| line.split('|').nth(1).map(str::trim))
        .collect();
    assert!(
        !open_findings.is_empty(),
        "the report must still record at least one open follow-up"
    );
    for (label, section) in [
        ("README M8 section", readme_m8_section),
        ("M8 quality gate", gates_m8_section),
        ("M8 completion report", report.as_str()),
    ] {
        for finding in &open_findings {
            assert!(
                section.contains(finding),
                "the {label} must name the still-open follow-up {finding}"
            );
        }
    }
}

/// #297 is the milestone's exit evidence, so the evidence itself has to be
/// wired up rather than described: an *external* consumer crate built against
/// the packaging artifact, an API overview generated from the code, and a
/// warning-free `cargo doc`. Each of the three is pinned to its artifact here,
/// because every one of them can be silently weakened without any test failing:
///
/// * a committed `downstream-smoke/Cargo.toml` with `path = "../rivulet-core"`
///   turns the external consumer back into a working-tree test,
/// * a `ci.yml` step that only *builds* the consumer, or that drops
///   `RIVULET_DOWNSTREAM_REQUIRE_AUDIO`, hides the positive audio evidence,
/// * an `api-overview.md` nobody regenerates drifts from `lib.rs` within a
///   release, and a `cargo doc` without `-D warnings` prints the same broken
///   links it did before #297,
/// * a doc step with an `if:`, a `continue-on-error` or a job-level
///   `RUSTDOCFLAGS` is still *found* above, yet never runs the gate.
#[test]
fn m8_exit_evidence_is_wired_into_ci_and_docs() {
    // --- The external consumer crate --------------------------------------
    let template = read("downstream-smoke/Cargo.toml.in");
    assert!(
        template.contains("rivulet-core = { path = \"__RIVULET_CORE_PATH__\" }"),
        "the consumer's only dependency must be the packaged artifact, substituted by the runner script"
    );
    assert!(
        template.contains("[workspace]") && !template.contains("[dev-dependencies]"),
        "the consumer must stay its own workspace root with no dev-dependencies"
    );
    assert!(
        !repo_file("downstream-smoke/Cargo.toml").exists(),
        "a committed downstream-smoke/Cargo.toml would point the consumer at the working tree; \
         the manifest must be generated from Cargo.toml.in"
    );
    let consumer = read("downstream-smoke/src/main.rs");
    assert!(
        consumer.contains("use rivulet_core::{"),
        "the consumer must import the public crate root, not internal paths"
    );
    for marker in [
        "RecordingJob::start",
        "push_frame",
        "push_audio",
        "SessionReport",
        "detect_available_encoders_with_info",
        "JobError::MissingElements",
    ] {
        assert!(
            consumer.contains(marker),
            "the smoke crate must exercise {marker} through the public API"
        );
    }
    assert!(
        !consumer.contains("rivulet_core::tests") && !consumer.contains("gstreamer::"),
        "the consumer must not reach into test helpers or name gstreamer-rs types of its own"
    );

    // --- The runner script ------------------------------------------------
    let script = read("scripts/run-downstream-smoke.sh");
    for marker in [
        "package -p rivulet-core",
        "--no-verify",
        "tar xzf",
        "__RIVULET_CORE_PATH__",
        "RIVULET_DOWNSTREAM_REQUIRE_AUDIO",
        "RIVULET_DOWNSTREAM_SMOKE_DIR",
    ] {
        assert!(
            script.contains(marker),
            "scripts/run-downstream-smoke.sh must keep {marker}"
        );
    }

    // --- CI wiring --------------------------------------------------------
    let ci = read(".github/workflows/ci.yml").replace('\r', "");
    let smoke_step = ci
        .split("Downstream consumer smoke test (M8 #297)")
        .nth(1)
        .unwrap_or_else(|| {
            panic!("ci.yml must run the downstream consumer smoke test that closes #297")
        })
        .split("- name:")
        .next()
        .expect("the smoke step must have a body");
    for marker in [
        "bash scripts/run-downstream-smoke.sh",
        "RIVULET_DOWNSTREAM_REQUIRE_AUDIO: \"1\"",
        "runner.os == 'Linux'",
    ] {
        assert!(
            smoke_step.contains(marker),
            "the downstream smoke step must keep {marker}, got:\n{smoke_step}"
        );
    }

    let overview_step = ci
        .split("Check the public-API overview is current (M8 #297)")
        .nth(1)
        .unwrap_or_else(|| panic!("ci.yml must check the generated public-API overview"))
        .split("- name:")
        .next()
        .expect("the overview step must have a body");
    assert!(
        overview_step.contains("generate-api-overview.py --self-test")
            && overview_step.contains("generate-api-overview.py --check"),
        "the overview step must both self-test and check the document, got:\n{overview_step}"
    );

    // M8 #297 / F-M8-004: rustdoc only sees the `cfg` branches that compile on
    // the runner it runs on, so the warning-denied doc build runs on every matrix
    // platform and nowhere else; a second copy would rebuild the same Linux docs.
    const DOC_STEP: &str =
        "Build workspace API docs without warnings on every platform (M8 #297, F-M8-004)";
    let (matrix_head, job_steps) = ci
        .split("\n  build_and_test:\n")
        .nth(1)
        .expect("ci.yml must keep the Build & Test matrix job")
        .split_once("      - name:")
        .expect("the Build & Test matrix job must keep its steps");
    for os in ["ubuntu-latest", "windows-latest", "macos-latest"] {
        assert!(matrix_head.contains(os), "the doc build's matrix lost {os}");
    }
    let doc_step = job_steps
        .split("      - name:")
        .find(|step| step.trim_start().starts_with(DOC_STEP))
        .unwrap_or_else(|| panic!("the Build & Test matrix must run `{DOC_STEP}`"));
    assert!(
        doc_step.contains("RUSTDOCFLAGS: -D warnings")
            && doc_step.contains("cargo doc --workspace --no-deps"),
        "the doc step must deny warnings and run `cargo doc --workspace --no-deps`, got:\n{doc_step}"
    );
    // The step is found by the assertions above even if it never runs: `if:`
    // skips a runner, `continue-on-error` swallows the failure.
    for banned in ["if:", "continue-on-error"] {
        assert!(
            !doc_step
                .lines()
                .map(str::trim_start)
                .any(|line| line.starts_with(banned)),
            "the doc step must run unconditionally, so it must not carry `{banned}`, got:\n{doc_step}"
        );
    }
    // The step env outranks the job's; a job-level flag would be a second
    // owner that takes over if the step env is ever edited.
    assert!(
        !matrix_head
            .lines()
            .any(|line| line.trim_start().starts_with("RUSTDOCFLAGS")),
        "`RUSTDOCFLAGS` belongs to the doc step alone, got:\n{matrix_head}"
    );
    assert_eq!(
        ci.lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .filter(|line| line.contains("cargo doc --workspace --no-deps"))
            .count(),
        1,
        "the workspace doc build belongs in the Build & Test matrix only"
    );
}

/// A `#[cfg(...)]` over `target_os` that no CI runner satisfies is dead code:
/// `vst3.rs` names `freebsd` today only *alongside* `linux`, so it compiles, but
/// a future `#[cfg(target_os = "android")]` would sit in the tree with no build
/// ever touching it. The Build & Test matrix is the only place such a branch
/// could be seen, so every `target_os` predicate has to be satisfiable by one of
/// its runners.
///
/// Predicates are evaluated once per runner with three-valued logic: an atom
/// this test cannot decide (`unix`, `test`, `feature = "…"`) is `unknown`, so
/// only a predicate that is *false on every runner* fails here. A predicate
/// that names no platform outside the matrix - typically
/// `not(any(…every runner…))` as an "any other platform" fallback - claims no
/// platform of its own and is skipped.
#[test]
fn every_target_os_cfg_is_built_by_a_ci_runner() {
    let platforms = ci_matrix_target_os();
    let mut cfgs = 0;
    let mut dead = Vec::new();
    for path in rust_sources() {
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        for (line, predicate) in cfg_predicates(&source) {
            cfgs += 1;
            let tokens = cfg_tokens(predicate);
            let names_unbuilt = tokens
                .windows(3)
                .any(|w| w[0] == "target_os" && w[1] == "=" && !platforms.contains(&w[2]));
            if !names_unbuilt {
                continue;
            }
            if platforms
                .iter()
                .all(|os| cfg_eval(&tokens, os) == Tri::False)
            {
                let rel = path
                    .strip_prefix(repo_file(""))
                    .unwrap_or(&path)
                    .display()
                    .to_string()
                    .replace('\\', "/");
                dead.push(format!("{rel}:{line}: #[cfg({predicate})]"));
            }
        }
    }

    assert!(
        cfgs >= 100,
        "the scan found only {cfgs} `#[cfg(...)]` attributes; it must still cover the workspace"
    );
    assert!(
        dead.is_empty(),
        "these cfg branches are compiled on none of the CI runners ({}), so no build would \
         ever see them:\n  {}\n\
         Either add a runner for the platform to the Build & Test matrix or drop the cfg.",
        platforms.join(", "),
        dead.join("\n  ")
    );
}

/// The `target_os` of every Build & Test matrix runner.
///
/// The matrix itself is not read here: `scripts/check-beta-gate.py
/// --print-platforms` parses `jobs`/`strategy`/`matrix` (PyYAML, with its
/// documented line-based fallback) and prints the runner labels, so the
/// platform-parity criterion and this test cannot disagree about what CI
/// builds, and a matrix renamed or moved fails both instead of one. Mapping a
/// runner to the `target_os` it compiles for stays here, because that is the
/// side the `cfg` predicates are compared against.
fn ci_matrix_target_os() -> Vec<&'static str> {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let output = std::process::Command::new(python)
        .arg(repo_file("scripts/check-beta-gate.py"))
        .arg("--print-platforms")
        .output()
        .unwrap_or_else(|e| {
            panic!("failed to run `{python} scripts/check-beta-gate.py --print-platforms`: {e}")
        });
    assert!(
        output.status.success(),
        "`check-beta-gate.py --print-platforms` failed:
{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = String::from_utf8_lossy(&output.stdout);
    let mut platforms: Vec<&'static str> = printed
        .lines()
        .map(str::trim)
        .filter(|runner| !runner.is_empty())
        .map(
            |runner| match runner.split('-').next().unwrap_or_default() {
                "ubuntu" => "linux",
                "macos" => "macos",
                "windows" => "windows",
                other => panic!("`{other}` is a runner this test cannot map to a `target_os`"),
            },
        )
        .collect();
    platforms.sort_unstable();
    platforms.dedup();
    platforms
}

/// Every `.rs` file under a workspace crate's `src/`, in a stable order.
fn rust_sources() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut dirs: Vec<PathBuf> = fs::read_dir(repo_file(""))
        .expect("read the repository root")
        .map(|entry| entry.expect("read_dir entry").path().join("src"))
        .filter(|src| src.is_dir())
        .collect();
    while let Some(dir) = dirs.pop() {
        let entries =
            fs::read_dir(&dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
        for entry in entries {
            let path = entry.expect("read_dir entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Every `#[cfg(<predicate>)]` in `source`, as (1-based line, predicate). An
/// attribute may span lines, but always closes with `)]`.
fn cfg_predicates(source: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = source[from..].find("#[cfg(") {
        let start = from + offset;
        // `#[cfg(...)]` quoted inside a comment is documentation, not a branch.
        let line_start = source[..start].rfind('\n').map_or(0, |nl| nl + 1);
        if source[line_start..start].contains("//") {
            from = start + 6;
            continue;
        }
        let Some(closing) = source[start + 6..].find(")]") else {
            break;
        };
        let end = start + 6 + closing;
        found.push((
            source[..start].lines().count(),
            source[start + 6..end].trim(),
        ));
        from = end + 2;
    }
    found
}

/// Split a predicate into words and the `( ) , =` punctuation; strings lose
/// their quotes.
fn cfg_tokens(predicate: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut rest = predicate;
    while let Some(first) = rest.chars().next() {
        let step = first.len_utf8();
        if first.is_whitespace() {
            rest = &rest[step..];
        } else if first == '"' {
            let body = &rest[1..];
            let end = body
                .find('"')
                .expect("unterminated string in a cfg predicate");
            tokens.push(&body[..end]);
            rest = &body[end + 1..];
        } else if "(),=".contains(first) {
            tokens.push(&rest[..step]);
            rest = &rest[step..];
        } else {
            let end = rest
                .find(|c: char| c.is_whitespace() || "(),=".contains(c))
                .unwrap_or(rest.len());
            tokens.push(&rest[..end]);
            rest = &rest[end..];
        }
    }
    tokens
}

#[derive(Clone, Copy, PartialEq)]
enum Tri {
    True,
    False,
    Unknown,
}

impl Tri {
    fn all(self, other: Tri) -> Tri {
        match (self, other) {
            (Tri::False, _) | (_, Tri::False) => Tri::False,
            (Tri::True, Tri::True) => Tri::True,
            _ => Tri::Unknown,
        }
    }

    fn any(self, other: Tri) -> Tri {
        match (self, other) {
            (Tri::True, _) | (_, Tri::True) => Tri::True,
            (Tri::False, Tri::False) => Tri::False,
            _ => Tri::Unknown,
        }
    }

    fn not(self) -> Tri {
        match self {
            Tri::True => Tri::False,
            Tri::False => Tri::True,
            Tri::Unknown => Tri::Unknown,
        }
    }
}

fn cfg_eval(tokens: &[&str], os: &str) -> Tri {
    let mut pos = 0;
    let value = cfg_predicate(tokens, &mut pos, os);
    if pos == tokens.len() {
        value
    } else {
        Tri::Unknown
    }
}

/// Evaluate one predicate for one `target_os`; `unix`, `test`, `feature = "…"`
/// and anything else this test cannot decide stays `Unknown`.
fn cfg_predicate(tokens: &[&str], pos: &mut usize, os: &str) -> Tri {
    let Some(&name) = tokens.get(*pos) else {
        return Tri::Unknown;
    };
    match name {
        "any" | "all" => {
            let is_any = name == "any";
            *pos += 2;
            let mut result = if is_any { Tri::False } else { Tri::True };
            loop {
                let value = cfg_predicate(tokens, pos, os);
                result = if is_any {
                    result.any(value)
                } else {
                    result.all(value)
                };
                match tokens.get(*pos).copied() {
                    Some(",") => *pos += 1,
                    Some(")") => {
                        *pos += 1;
                        return result;
                    }
                    _ => return Tri::Unknown,
                }
            }
        }
        "not" => {
            *pos += 2;
            let value = cfg_predicate(tokens, pos, os);
            *pos += 1;
            value.not()
        }
        _ => {
            *pos += 1;
            if tokens.get(*pos).copied() == Some("=") {
                let value = tokens.get(*pos + 1).copied();
                *pos += 2;
                if name == "target_os" {
                    return if value == Some(os) {
                        Tri::True
                    } else {
                        Tri::False
                    };
                }
            }
            Tri::Unknown
        }
    }
}

/// `#![warn(missing_docs)]` is what makes "documented" enforceable: without it
/// a new public item arrives without documentation and the workspace doc gate
/// stays green, because rustdoc has nothing to report. Every lib crate enables
/// the lint - crate-wide, or, while a crate is only half documented, per public
/// module through `#[warn(missing_docs)]` on the declaration. Whatever is not
/// covered is listed in `PENDING`, and that list is checked in both directions:
/// coverage cannot be dropped silently, and an entry cannot rot there after the
/// crate or module was documented.
///
/// The module form exists so a crate can start enforcing the layer that is
/// done: `rivulet-obs-websocket` documents its protocol types while the backend
/// bridge is still open, and the pin then requires the attribute on every other
/// public module of that crate rather than on the crate as a whole.
#[test]
fn every_lib_crate_enables_the_missing_docs_lint() {
    // `(crate, None)` = the crate still owes documentation as a whole,
    // `(crate, Some(module))` = only that public module does. Each entry
    // disappears in the same change that documents the crate or module; the
    // list is empty because every crate enables the lint today.
    const PENDING: &[(&str, Option<&str>)] = &[];

    /// One lib crate: its name, whether `lib.rs` enables the lint crate-wide,
    /// and its public modules with the same answer per module.
    struct LibCrate {
        name: String,
        crate_lint: bool,
        modules: Vec<(String, bool)>,
    }

    /// Public modules declared in `lib.rs`, each with whether its declaration
    /// carries `#[warn(missing_docs)]`. The attribute lives in the attribute
    /// block above the declaration, next to `#[cfg(...)]` for a gated module.
    fn public_modules(source: &str) -> Vec<(String, bool)> {
        let lines: Vec<&str> = source.lines().map(str::trim).collect();
        let mut modules = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let Some(name) = line
                .strip_prefix("pub mod ")
                .and_then(|rest| rest.strip_suffix(';'))
            else {
                continue;
            };
            let documented = lines[..index]
                .iter()
                .rev()
                .take_while(|line| line.starts_with("#["))
                .any(|line| *line == "#[warn(missing_docs)]");
            modules.push((name.to_string(), documented));
        }
        modules
    }

    let mut crates: Vec<LibCrate> = Vec::new();
    for entry in fs::read_dir(repo_file("")).expect("read the repository root") {
        let dir = entry.expect("read_dir entry").path();
        let lib = dir.join("src").join("lib.rs");
        if !lib.is_file() {
            continue;
        }
        let source = fs::read_to_string(&lib)
            .unwrap_or_else(|error| panic!("failed to read {}: {error}", lib.display()));
        crates.push(LibCrate {
            name: dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            crate_lint: source
                .lines()
                .any(|line| line.trim() == "#![warn(missing_docs)]"),
            modules: public_modules(&source),
        });
    }
    crates.sort_by(|a, b| a.name.cmp(&b.name));

    let mut missing = Vec::new();
    let mut stale = Vec::new();
    for krate in &crates {
        let whole_crate = PENDING.contains(&(krate.name.as_str(), None));
        let mut pending_modules: Vec<&str> = PENDING
            .iter()
            .filter(|(name, module)| *name == krate.name && module.is_some())
            .filter_map(|(_, module)| *module)
            .collect();
        pending_modules.sort_unstable();

        if krate.crate_lint {
            // A crate-wide lint subsumes every entry for the crate.
            if whole_crate {
                stale.push(format!("{} (the crate enables the lint)", krate.name));
            }
            for module in &pending_modules {
                stale.push(format!(
                    "{}::{module} (the crate enables the lint)",
                    krate.name
                ));
            }
            continue;
        }

        if whole_crate {
            for module in &pending_modules {
                stale.push(format!(
                    "{}::{module} (redundant, the whole crate is listed)",
                    krate.name
                ));
            }
            continue;
        }

        if krate.modules.is_empty() {
            missing.push(format!("{} (crate-wide)", krate.name));
        }
        for (module, documented) in &krate.modules {
            let pending = pending_modules.contains(&module.as_str());
            match (documented, pending) {
                (false, false) => missing.push(format!("{}::{module}", krate.name)),
                (true, true) => stale.push(format!(
                    "{}::{module} (the module enables the lint)",
                    krate.name
                )),
                _ => {}
            }
        }
        // An entry for a module the crate no longer declares can never be
        // removed by documenting anything.
        for module in &pending_modules {
            if !krate.modules.iter().any(|(declared, _)| declared == module) {
                stale.push(format!("{}::{module} (no such public module)", krate.name));
            }
        }
    }
    for (name, _) in PENDING {
        if !crates.iter().any(|krate| krate.name == *name) {
            stale.push(format!("{name} (no such lib crate)"));
        }
    }

    // Both lists land in one message: a change that documents a module while
    // another one is still open must not hide the stale entry behind the
    // missing one.
    let mut problems = Vec::new();
    if !missing.is_empty() {
        problems.push(format!(
            "these lib crates or modules must enable `missing_docs` (add a PENDING entry only \
             while they still owe documentation):\n  {}",
            missing.join("\n  ")
        ));
    }
    if !stale.is_empty() {
        problems.push(format!(
            "these PENDING entries are stale, so the crate or module is documented already:\n  {}",
            stale.join("\n  ")
        ));
    }

    assert!(
        crates.len() >= 10,
        "found only {} lib crates, so this scan is not covering the workspace",
        crates.len()
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// #293's acceptance criteria say an example that only compiles but never
/// runs counts as *not delivered*. That claim is only as good as the check
/// behind it, so three surfaces are pinned together:
///
/// 1. `ci.yml` executes every example (the step name, and a `cargo run
///    --example <name>` per file — a `cargo build` would not be caught
///    running anything),
/// 2. the crate documentation carries the "Examples" overview with a link
///    per example, so a consumer reading `cargo doc` finds the embedding
///    path without knowing the repository layout,
/// 3. the README M8 section links that overview, so the roadmap entry and
///    the runnable code cannot drift apart.
///
/// The example list is read from `rivulet-core/examples/` rather than
/// duplicated as a literal: adding or deleting an example fails here until
/// the CI step and both docs mention it.
#[test]
fn m8_examples_are_run_by_ci_and_linked_from_crate_docs_and_readme() {
    let mut names: Vec<String> = fs::read_dir(repo_file("rivulet-core/examples"))
        .expect("rivulet-core/examples must exist")
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .map(|ext| ext == "rs")
                .unwrap_or(false)
        })
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .map(|name| name.trim_end_matches(".rs").to_owned())
        .collect();
    names.sort();
    assert!(
        !names.is_empty(),
        "the examples crate must not be empty; #293's run matrix has nothing to check"
    );

    // Names are matched as *whole tokens*, not substrings: a step that runs
    // `audio_routing_mutant` does not run `audio_routing`, and a substring
    // check would happily accept exactly that drift.
    fn mentions(text: &str, name: &str) -> bool {
        text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|token| token == name)
    }

    let ci = read(".github/workflows/ci.yml");
    let run_step = ci
        .split("Run rivulet-core examples (M8 #293)")
        .nth(1)
        .unwrap_or_else(|| {
            panic!(
                "ci.yml must run the examples step (#293 acceptance: an \
                 example that only compiles is not delivered)"
            )
        })
        .split("- name:")
        .next()
        .expect("the examples step must have a body");
    assert!(
        run_step.contains("cargo run"),
        "the examples step must *run* each example, not just build it"
    );
    for name in &names {
        assert!(
            mentions(run_step, name),
            "ci.yml's examples step must run `{name}` — every example in \
             rivulet-core/examples needs a run, got step:\n{run_step}"
        );
    }

    let lib = read("rivulet-core/src/lib.rs");
    let docs_section = lib
        .split("//! ## Examples")
        .nth(1)
        .unwrap_or_else(|| panic!("the crate docs must have an Examples section"))
        .split("//! #![warn(missing_docs)]")
        .next()
        .expect("the Examples section must end before the crate attribute");
    for name in &names {
        assert!(
            docs_section.contains(&format!("examples/{name}.rs")),
            "the crate docs' Examples section must link `{name}.rs`, got:\n{docs_section}"
        );
    }

    let readme = read("README.md");
    let readme_m8_section = readme
        .split("### 📦 M8 – Embeddable Engine & API")
        .nth(1)
        .and_then(|rest| rest.split("### ⚡ M9").next())
        .unwrap_or_default();
    assert!(
        readme_m8_section.contains("rivulet-core/examples/"),
        "the README M8 section must link the example overview"
    );
    for name in &names {
        assert!(
            mentions(readme_m8_section, name),
            "the README M8 example overview must mention `{name}`"
        );
    }
}

/// #342 turns `#![warn(missing_docs)]` from a doc-comment example into a real
/// crate attribute. That is only worth something while the gap it exposes stays
/// visible: every module whose item documentation is still missing carries an
/// explicit `#[allow(missing_docs)]` naming the follow-up and its item count,
/// and the exact list is pinned here — documenting a module must shorten it,
/// silencing a new one must never lengthen it unnoticed.
#[test]
fn m8_missing_docs_lint_is_active_and_the_allow_list_is_pinned() {
    // Every module's item documentation is complete as of the #342 change (0
    // public items left). Growing this list needs a deliberate edit here plus a
    // reason.
    const STILL_UNDOCUMENTED: &[&str] = &[];

    let lib = read("rivulet-core/src/lib.rs");
    assert!(
        lib.lines()
            .any(|line| line.trim_start().starts_with("#![warn(missing_docs)]")),
        "lib.rs must carry a real crate attribute, not only the `//!` example"
    );

    let lines: Vec<&str> = lib.lines().collect();
    let mut narrowed: Vec<String> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(rest) = line.trim().strip_prefix("pub mod ") else {
            continue;
        };
        let Some(name) = rest.strip_suffix(';') else {
            continue;
        };
        let previous = index
            .checked_sub(1)
            .map(|i| lines[i].trim())
            .unwrap_or_default();
        if !previous.starts_with("#[allow(missing_docs)]") {
            continue;
        }
        assert!(
            previous.contains("F-M8-003") && previous.contains("#342"),
            "the missing_docs allow on `{name}` must name F-M8-003 and #342: {previous}"
        );
        assert!(
            previous.chars().any(|c| c.is_ascii_digit()),
            "the missing_docs allow on `{name}` must carry its item count: {previous}"
        );
        narrowed.push(name.to_string());
    }
    narrowed.sort();
    let pinned: Vec<String> = STILL_UNDOCUMENTED.iter().map(|s| s.to_string()).collect();
    assert_eq!(
        narrowed, pinned,
        "the pinned missing_docs allow-list drifted from lib.rs: documenting a \
         module shortens this list, silencing another must not extend it silently"
    );

    // `docs/api-overview.md` reports the state from the attribute, so the claim
    // and the reach of the lint stay readable side by side.
    let overview = read("docs/api-overview.md");
    assert!(
        overview.contains("`#![warn(missing_docs)]`: **active**"),
        "docs/api-overview.md must report the lint as active; regenerate it with \
         scripts/generate-api-overview.py"
    );
    assert!(
        overview.contains(&format!(
            "Modules narrowed by a reasoned `#[allow(missing_docs)]`: **{}**",
            STILL_UNDOCUMENTED.len()
        )),
        "docs/api-overview.md must report the {}-module allow-list; regenerate it",
        STILL_UNDOCUMENTED.len()
    );

    // The milestone prose must not keep the pre-#342 hedge.
    let readme = read("README.md");
    let gates = read("docs/milestone-quality-gates.md");
    assert!(
        !readme.contains("not an active lint"),
        "the README must stop calling the missing_docs lint inactive"
    );
    assert!(
        !gates.contains("was never activated"),
        "the M8 quality gate must stop saying the lint was never activated"
    );
}

/// Milestone prose claims delivery; only the artifact can prove it. Twice the
/// M8 surfaces claimed things the tree did not do: "`#![warn(missing_docs)]`
/// arrived with #292" (the line in `lib.rs` is a `//!` doc-comment example,
/// so no lint is active) and the #293 checkbox listed "frame streaming" as
/// delivered although no example touches frames. Both claims are therefore
/// derived from the artifact, not from the prose:
///
/// 1. the `missing_docs` lint counts as active only if `lib.rs` carries a
///    *real* crate attribute (a line starting with `#!`), never a `//!`
///    copy — a doc-comment line documents the idea, it enables nothing,
/// 2. "frame streaming" counts as delivered only if at least one example
///    file mentions frames.
///
/// While the artifact does not back a claim, the honest wording itself is
/// pinned: deleting the correction re-introduces the drift and fails here.
#[test]
fn m8_delivery_claims_match_the_artifacts() {
    let lib = read("rivulet-core/src/lib.rs");
    let lint_is_active = lib.lines().any(|line| {
        let t = line.trim_start();
        t.starts_with("#![warn(missing_docs)]") || t.starts_with("#![deny(missing_docs)]")
    });

    let readme = read("README.md");
    let readme_m8_section = readme
        .split("### 📦 M8 – Embeddable Engine & API")
        .nth(1)
        .and_then(|rest| rest.split("### ⚡ M9").next())
        .unwrap_or_default();
    assert!(
        !readme_m8_section.is_empty(),
        "the README must still have an M8 section"
    );
    let gates = read("docs/milestone-quality-gates.md");
    let gates_m8_section = gates
        .split("### M8: Embeddable Engine and API")
        .nth(1)
        .and_then(|rest| rest.split("### M9:").next())
        .unwrap_or_default();
    assert!(
        !gates_m8_section.is_empty(),
        "the quality gate must still have an M8 section"
    );

    if lint_is_active {
        assert!(
            !gates_m8_section.contains("was never activated"),
            "lib.rs now carries a real missing_docs attribute; the gate must \n\
             stop recording it as never activated"
        );
    } else {
        for (label, section) in [
            ("README M8 section", readme_m8_section),
            ("M8 quality gate", gates_m8_section),
        ] {
            assert!(
                !section.contains("arrived with #292"),
                "the {label} must not claim the missing_docs lint arrived with \n\
                 #292 while lib.rs carries only a doc-comment example"
            );
        }
        assert!(
            readme_m8_section.contains("is not active"),
            "the README M8 section must record that the missing_docs lint is \n\
             not active; lib.rs has no real crate attribute"
        );
        assert!(
            gates_m8_section.contains("was never activated"),
            "the M8 quality gate must record that the missing_docs lint was \n\
             never activated; lib.rs has no real crate attribute"
        );
    }

    // "Frame streaming" is delivered only if an example actually touches
    // frames; until then the checkbox must name the gap, not the feature.
    let examples_mention_frames = fs::read_dir(repo_file("rivulet-core/examples"))
        .expect("rivulet-core/examples must exist")
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .map(|ext| ext == "rs")
                .unwrap_or(false)
        })
        .any(|entry| {
            fs::read_to_string(entry.path())
                .map(|source| source.to_ascii_lowercase().contains("frame"))
                .unwrap_or(false)
        });
    if examples_mention_frames {
        assert!(
            !readme_m8_section.contains("is not yet covered"),
            "an example now mentions frames; the README M8 checkbox must stop \n\
             calling frame delivery uncovered"
        );
    } else {
        assert!(
            !readme_m8_section.contains("frame streaming"),
            "the README M8 checkbox must not list frame streaming as delivered \n\
             while no example in rivulet-core/examples mentions frames"
        );
        assert!(
            readme_m8_section.contains("frame delivery is not yet covered"),
            "the README M8 checkbox must name frame delivery as the gap it is"
        );
        assert!(
            gates_m8_section.contains("frame delivery"),
            "the M8 quality gate criterion must keep naming frame delivery so \n\
             the open clause stays visible"
        );
    }
}

#[test]
fn local_pre_push_hook_mirrors_the_ci_lints_job() {
    // Commit 06792c6 shipped four GUI tests that were clean under a plain
    // `cargo clippy` but failed CI's `-- -D warnings` Lints job
    // (clippy::field_reassign_with_default). The committed `.githooks/pre-
    // push` hook must keep mirroring the CI Lints job (fmt + workspace
    // clippy with -D warnings) and stay documented in CONTRIBUTING so the
    // failure happens before the push, not after.
    let hook = read(".githooks/pre-push");
    for marker in [
        "core.hooksPath .githooks",
        "cargo fmt --all --check",
        "clippy --workspace --all-targets -- -D warnings",
        "RIVULET_SKIP_PRE_PUSH",
        "RIVULET_PRE_PUSH_FAST_TESTS",
        "cargo test -p rivulet-core --test ci_pinning",
        "RUSTDOCFLAGS=\"-D warnings\" cargo doc --workspace --no-deps",
        "generate-action-pins.py --check",
        "check-parity-checklist.py --self-test",
        "check-release-notes.py --self-test",
        "generate-release-notes.sh --self-test",
        "check-theme-contrast.py",
        "06792c6",
    ] {
        assert!(
            hook.contains(marker),
            ".githooks/pre-push must mention {marker}"
        );
    }
    let contributing = read("CONTRIBUTING.md");
    assert!(
        contributing.contains("Local pre-push checks")
            && contributing.contains("git config core.hooksPath .githooks")
            && contributing.contains("-D warnings")
            && contributing.contains("RIVULET_PRE_PUSH_FAST_TESTS=0 git push")
            && contributing.contains("RIVULET_SKIP_PRE_PUSH=1 git push"),
        "CONTRIBUTING.md must document the pre-push hook, its -D warnings flags and the toggles"
    );
}

/// The assets comparison runs inside a container because its output depends on
/// the pinned ImageMagick/FreeType build, so the step must keep regenerating and
/// comparing in that image.
///
/// The image itself is resolved by `scripts/assets-tool-image.py` (issue #391):
/// that script owns the pinned publish, the pull and the build backoff, so this
/// guard pins the container run and the two scripts it executes.
#[test]
fn lints_assets_step_runs_the_comparison_in_the_tool_image() {
    let ci = read(".github/workflows/ci.yml");
    let step = ci
        .split("Check generated assets are up to date")
        .nth(1)
        .and_then(|s| s.split("Check status color contrast").next())
        .unwrap_or_default();
    for marker in [
        "python3 scripts/assets-tool-image.py --self-test",
        "python3 scripts/assets-tool-image.py --resolve",
        "docker login ghcr.io",
        "docker run --rm",
        "scripts/generate-assets.sh",
        "scripts/check-assets.py",
    ] {
        assert!(
            step.contains(marker),
            "the assets step must regenerate and compare inside the tool image ({marker})"
        );
    }
    let login = step.find("docker login ghcr.io").expect("GHCR login");
    let resolve = step.find("--resolve").expect("resolver call");
    assert!(
        login < resolve,
        "the pinned image lives in GHCR, so the job must log in before resolving it"
    );
}

/// Bash to run the hook syntax check with. On Unix `bash` on PATH is fine
/// (CI ubuntu enforces the check there). On Windows, `bash` on PATH may
/// resolve to the WSL launcher (`C:\Windows\System32\bash.exe`), which
/// cannot read Windows-style paths and takes seconds to boot — so prefer an
/// explicit Git for Windows bash and skip locally when none is installed
/// (the CI Pinning-Tests job on ubuntu keeps the check enforced).
fn bash_program() -> Option<std::ffi::OsString> {
    if !cfg!(windows) {
        return Some("bash".into());
    }
    const GIT_BASH: &[&str] = &[
        r"C:\Program Files\Git\bin\bash.exe",
        r"C:\Program Files\Git\usr\bin\bash.exe",
        r"C:\Program Files (x86)\Git\bin\bash.exe",
        r"C:\Program Files (x86)\Git\usr\bin\bash.exe",
    ];
    GIT_BASH
        .iter()
        .map(Path::new)
        .find(|path| path.exists())
        .map(|path| path.as_os_str().to_owned())
}

#[test]
fn pre_push_hook_is_valid_bash() {
    // A syntactically broken pre-push hook would fail silently on every git
    // push (git does not run an unparsable hook and reports nothing), which
    // would defeat the fmt/clippy/guard checks the hook provides. `bash -n`
    // parses the script without executing it.
    let Some(program) = bash_program() else {
        eprintln!(
            "pre-push hook syntax check skipped: no bash available (Windows without Git Bash)"
        );
        return;
    };
    let hook = repo_file(".githooks/pre-push");
    let output = std::process::Command::new(&program)
        .arg("-n")
        .arg(&hook)
        .output()
        .expect("run bash -n");
    assert!(
        output.status.success(),
        "bash -n failed for .githooks/pre-push — the hook has a shell syntax error:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn twitch_replies_thread_the_parent_message_id_and_surface_phone_verification() {
    // Twitch replies must use the IRCv3 `@reply-parent-msg-id` tag so the bot
    // answers the exact line a viewer asked about, and the worker must turn
    // the `msg_requires_verified_phone_number` NOTICE into a visible flag so
    // the streamer learns why sending fails (M10 issue #100 reply/phone part).
    let twitch = read("rivulet-core/src/twitch_chat.rs");
    for marker in [
        "pub id: Option<String>",
        "pub fn send_reply",
        "Msg::SendReply",
        "@reply-parent-msg-id=",
        "pub enum TwitchNotice",
        "pub fn parse_notice",
        "msg_requires_verified_phone_number",
        "pub fn phone_verification_required",
    ] {
        assert!(
            twitch.contains(marker),
            "twitch_chat.rs must provide {marker}"
        );
    }
    assert!(
        twitch.contains("CAP REQ :twitch.tv/tags"),
        "replies require the tags capability"
    );
    // The facade must forward replies (rate-limited like plain sends) and
    // expose the phone-verification flag; the GUI dock must arm a reply target
    // per message and surface the server notice.
    let chat = read("rivulet-core/src/chat.rs");
    assert!(
        chat.contains("pub fn send_reply") && chat.contains("pub fn phone_verification_required"),
        "the chat facade must forward replies and the phone flag"
    );
    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains("chat_reply_target") && gui.contains("ChatAction::SendReply"),
        "the chat dock must arm threaded replies"
    );
    assert!(
        gui.contains("phone_verification_required()") && gui.contains("chat_phone_verification"),
        "the chat dock must surface the phone-verification requirement"
    );
    // The reply/notice strings are pinned in the shared feature-i18n parity
    // test at the end of this file.
}

/// Consolidates the three M10 pins (issue #231 phase 3, was
/// m10_platform_compliance_bullets_are_pinned_in_docs,
/// m10_creative_studio_is_specified_in_readme_gate_and_spec and
/// m10_codegen_spike_harness_is_wired): the platform-compliance bullets, the
/// Creative-Studio spec (kill-switch, sound sub-feature) and the codegen spike
/// harness.
#[test]
fn m10_surfaces_are_pinned() {
    // M10 issue #100 (platform-compliance baseline): the bot must satisfy
    // each platform's hard constraints, and that contract is specified in
    // BOTH the README roadmap section and the M10 quality gate. Pinning the
    // key markers here makes a silent edit to either document fail CI, so the
    // two sources cannot drift apart or lose a platform.
    let readme = read("README.md");
    assert!(
        readme.contains("**Platform compliance**"),
        "README M10 must carry the Platform compliance bullet"
    );
    // Twitch: scopes, global rate limit, PING/PONG, reply threading, phone
    // verification.
    for marker in [
        "chat:read` + `chat:edit",
        "20 messages/30 s for non-broadcaster/mod/VIP",
        "`PONG` on every `PING`",
        "`reply-parent-msg-id`",
        "`twitch.tv/tags`",
        "phone-verification hint",
    ] {
        assert!(
            readme.contains(marker),
            "README M10 Twitch bullet must mention {marker}"
        );
    }
    // Kick: session-token sending, conservative self-throttle, read-only
    // degradation for the undocumented API.
    for marker in [
        "session token",
        "undocumented",
        "self-throttles conservatively",
        "degrade to read-only/observer mode",
    ] {
        assert!(
            readme.contains(marker),
            "README M10 Kick bullet must mention {marker}"
        );
    }
    // YouTube: official Live Streaming API + OAuth, parentId, quota
    // accounting, read-only Innertube fallback.
    for marker in [
        "Live Streaming API",
        "`youtube.force-ssl`/`youtube` scope",
        "`parentId`",
        "`insert` ≈ 200 units",
        "read-only Innertube poller",
    ] {
        assert!(
            readme.contains(marker),
            "README M10 YouTube bullet must mention {marker}"
        );
    }

    let gates = read("docs/milestone-quality-gates.md");
    assert!(
        gates.contains("Per-platform chat compliance is implemented and verified")
            && gates.contains("The auth/scope matrix is explicit and masked"),
        "the M10 gate must review compliance behavior and the masked auth/scope matrix"
    );
    for marker in [
        "20-messages/30-s",
        "`PING` with `PONG`",
        "`reply-parent-msg-id`",
        "degrades to read-only",
        "`insert` ≈ 200 units",
        "read-only Innertube poller",
        "`chat:read`+`chat:edit`",
        "Kick session token",
        "`youtube.force-ssl`",
        "ever logged, exported, or screenshotted",
        "per-platform compliance test matrix",
    ] {
        assert!(gates.contains(marker), "M10 gate must review {marker}");
    }

    // M10 feasibility scratch (Spark-like, local-first): the AI Creative
    // Studio must be specified in the README roadmap, the M10 quality gate,
    // AND the spec document, and those three sources must stay in sync. The
    // spec's kill-switch design (off by default, master + per-feature
    // toggles, pause-while-live, persisted, localized) is pinned here so a
    // silent removal of the off-switch contract fails CI.
    let readme = read("README.md");
    assert!(
        readme.contains("AI Creative Studio (Spark-like)"),
        "README M10 must carry the AI Creative Studio bullet"
    );
    for marker in [
        "chat-driven local code-gen of browser-source overlays",
        "docs/m10-ai-creative-studio.md",
        "scripts/codegen-spike/",
    ] {
        assert!(
            readme.contains(marker),
            "README M10 creative-studio bullet must mention {marker}"
        );
    }
    assert!(
        readme.contains("code-gen spike done — `qwen2.5-coder:7b` default on 8 GB GPUs"),
        "README M10 row must carry the spike verdict (qwen2.5-coder:7b default on 8 GB GPUs)"
    );
    assert!(
        readme.contains("AI off-switches"),
        "README M10 must carry the AI off-switches bullet"
    );
    for marker in [
        "off by default",
        "master switch",
        "per-feature toggles",
        "pause while live",
        "docs/m10-ai-creative-studio.md",
    ] {
        assert!(
            readme.contains(marker),
            "README M10 off-switches bullet must mention {marker}"
        );
    }
    // The dual placement marker: infrastructure in Settings, workflow on the
    // Assistant tab — this is the UX contract for M10 AI settings.
    for marker in [
        "Assistant tab",
        "infrastructure in Settings, workflow on the Assistant tab",
    ] {
        assert!(
            readme.contains(marker),
            "README M10 off-switches bullet must mention {marker}"
        );
    }

    let gates = read("docs/milestone-quality-gates.md");
    assert!(
        gates.contains("AI Creative Studio (Spark-like sub-feature)"),
        "the M10 gate must review the creative-studio sub-feature"
    );
    assert!(
        gates.contains("AI off-switches")
            && gates.contains("off by default")
            && gates.contains("pause while live"),
        "the M10 gate must review the kill-switch contract (off by default, pause-while-live)"
    );
    assert!(
        gates.contains("Settings stay lean")
            && gates.contains("Assistant tab")
            && gates.contains("infrastructure in Settings, workflow on the Assistant tab"),
        "the M10 gate must review the Settings-placement contract (infrastructure in Settings, workflow on the Assistant tab)"
    );

    let spec = read("docs/m10-ai-creative-studio.md");
    assert!(
        spec.contains("## Kill-switch design (off by default)")
            && spec.contains("master switch")
            && spec.contains("per-feature")
            && spec.contains("Pause AI while live")
            && spec.contains("precedent")
            && spec.contains("allow_remote_stream_control"),
        "the M10 spec must specify the kill-switch design with its M6 precedent"
    );
    assert!(
        spec.contains("ACCEPTED") || spec.contains("Accepted into M10"),
        "the M10 spec must state its acceptance status"
    );
    assert!(
        spec.contains("window.rivulet.on"),
        "the M10 spec must define the host IPC bridge for reactive overlays"
    );
    assert!(
        spec.contains("qwen3-coder:8b") || spec.contains("qwen3-coder"),
        "the M10 spec must recommend a code-generation model"
    );
    assert!(
        spec.contains("no public emote upload API")
            || spec.contains("no public upload API")
            || spec.contains("no public emote-upload API"),
        "the M10 spec must document platform emote-upload constraints"
    );
    assert!(
        spec.contains("## Settings placement")
            && spec.contains("Assistant tab")
            && spec.contains("infrastructure in Settings, workflow on the Assistant tab")
            && spec.contains("AiSwitches"),
        "the M10 spec must specify the Settings-placement contract (infrastructure in Settings, workflow on the Assistant tab)"
    );
    // Sound/voice sub-feature (T2S/TTS): the spec must keep the researched
    // model choices, the per-alert-kind delivery and the dedicated
    // per-feature switch so the audio path cannot be silently dropped or
    // re-licensed into a non-free model.
    for marker in [
        "Stable Audio Open Small",
        "Kokoro",
        "assigned per alert kind",
        "SoundGeneratorProvider",
        "sound_enabled",
        "Full music generation",
    ] {
        assert!(
            spec.contains(marker),
            "the M10 spec must carry the sound-sub-feature marker {marker}"
        );
    }
    assert!(
        !spec.contains("AudioLDM 2 \" — ✅"),
        "the non-commercial AudioLDM 2 must stay excluded from the sound stack"
    );
    for marker in [
        "sound/voice sub-feature",
        "CPU fallback",
        "never blocks the audio mux",
    ] {
        assert!(
            gates.contains(marker),
            "the M10 gate must review the sound-sub-feature contract: {marker}"
        );
    }
    for marker in [
        "alert-sound/voice generation",
        "Stable Audio Open Small SFX/jingles",
        "Kokoro voice read-outs",
        "Sound/voice generator",
    ] {
        assert!(
            readme.contains(marker),
            "README M10 must mention the sound sub-feature: {marker}"
        );
    }

    // The M10 spike row promises a code-gen quality comparison with real
    // overlay prompts. The harness (prompts, runner, validator, renderer)
    // is repo tooling: pin its pieces so the methodology survives refactors
    // and the results stay regenerable.
    let spike = repo_file("scripts/codegen-spike");
    for file in [
        "run-spike.sh",
        "build-payload.py",
        "extract-response.py",
        "render-screenshots.sh",
        "README.md",
    ] {
        assert!(
            spike.join(file).exists(),
            "the codegen spike harness must ship scripts/codegen-spike/{file}"
        );
    }
    for prompt in [
        "follower-alert",
        "goal-bar",
        "chat-box",
        "poll-widget",
        "emote-rain",
    ] {
        assert!(
            spike
                .join("prompts")
                .join(format!("{prompt}.prompt.md"))
                .exists(),
            "the codegen spike must pin the real overlay prompt {prompt}"
        );
    }
    let runner = read("scripts/codegen-spike/run-spike.sh");
    assert!(
        runner.contains("validate-overlay.py") && runner.contains("extract-response.py"),
        "the spike runner must validate artifacts and use the response extractor"
    );
    let validator = read("scripts/validate-overlay.py");
    for marker in ["no-remote", "no-crash", "animation", "--self-test"] {
        assert!(
            validator.contains(marker),
            "the overlay validator must implement the {marker} check"
        );
    }
    let spec = read("docs/m10-ai-creative-studio.md");
    assert!(
        spec.contains("qwen2.5-coder:7b"),
        "the M10 spec must name the real 8 GB-tier codegen candidate (qwen2.5-coder:7b)"
    );
    assert!(
        !spec.contains("8 GB GPU | `qwen3-coder:8b`") && !spec.contains("Recommended default: **`qwen3-coder:8b`**"),
        "the phantom qwen3-coder:8b tag must not return as the recommended model (it does not exist in the Ollama library)"
    );
}

#[test]
fn stream_workspace_controls_stay_reachable_on_narrow_windows() {
    // Responsive contract of the Meld-style Stream page: below the narrow
    // width threshold the action bar and every control row wrap and the
    // chat/info columns stack, so start/stop, connect, send and mixer stay
    // reachable when the window is shrunk (regression: buttons used to clip
    // off-screen in a plain ui.horizontal / columns(2) layout).
    let app = read("rivulet-gui/src/app.rs");
    assert!(
        app.contains("const STREAM_WORKSPACE_NARROW_WIDTH: f32 = 720.0;"),
        "the stream workspace must define a narrow-width threshold"
    );
    assert!(
        app.contains("action_bar_wraps") && app.contains("horizontal_wrapped"),
        "the action bar and control rows must wrap on narrow windows"
    );
    assert!(
        app.contains("available_width() >= STREAM_WORKSPACE_NARROW_WIDTH")
            && app.contains("self.draw_chat_dock(ui, chat_list_height)"),
        "the chat/info columns must stack instead of clipping on narrow windows"
    );
    assert!(
        app.contains("available_width() - 70.0).max(120.0)"),
        "the chat send input must never get a negative width"
    );
    // The send-budget indicator above the chat input must survive narrow
    // windows too: it renders as an explicitly wrapping Label (.wrap(), never
    // clipped at the right edge of the dock column) and stacks between the
    // reply banner and the input row; the dock itself lives in the page's
    // vertical scroll area (auto_shrink false), so short windows scroll to it.
    let chat = app
        .split_once("fn draw_chat_dock")
        .map(|(_, rest)| rest)
        .expect("draw_chat_dock must exist");
    assert!(
        chat.contains("chat_rate_budget")
            && chat.contains("chat_rate_limited")
            && chat.contains("Label::new")
            && chat.contains(".wrap()"),
        "the send-budget indicator must wrap inside the dock on narrow windows"
    );
    let budget_pos = chat
        .find("chat_rate_budget")
        .expect("budget marker in dock");
    let input_pos = chat
        .find("submit_chat_input")
        .expect("input marker in dock");
    assert!(
        budget_pos < input_pos,
        "the send budget must render above the chat input"
    );
}

#[test]
fn alert_overlay_import_is_wired_through_browser_source() {
    // M5 community dock: alert overlays are imported as browser-source widget
    // URLs (Streamlabs/StreamElements), exactly like OBS. The core must know
    // the provider URL shapes and validate tokens, the GUI must offer the
    // import (provider picker + token + custom URL) and keep it tested, and
    // the feature must be documented.
    let core = read("rivulet-core/src/alerts.rs");
    assert!(core.contains("pub enum AlertProvider"));
    assert!(core.contains("streamlabs.com/alert-box/v2/"));
    assert!(core.contains("streamelements.com/overlay/"));
    assert!(core.contains("pub fn build_overlay_url"));
    assert!(core.contains("pub fn validate_overlay_url"));
    // The generated URLs must keep being accepted by the browser source.
    assert!(core.contains("browser_source_accepts_the_generated_url"));
    let gui = read("rivulet-gui/src/app.rs");
    assert!(gui.contains("fn import_alert_overlay"));
    assert!(gui.contains("alert_provider"));
    assert!(gui.contains("alert_overlay_title"));
    assert!(gui.contains("alert_import_loads_provider_widget_url_into_browser_source"));
    // The overlay-import keys are pinned in the shared feature-i18n parity
    // test at the end of this file.
    let docs = read("docs/alerts.md");
    assert!(
        docs.contains("# Stream Alerts") && docs.contains("streamelements.com/overlay/"),
        "alert import must be documented"
    );
}

#[test]
fn build_package_artifacts_have_platform_unique_basenames() {
    // Regression (v0.65.0-alpha.138): the Linux and macOS build jobs both
    // staged (and uploaded) a bare binary named "rivulet-gui". The release
    // job's actions/download-artifact runs with merge-multiple: true, which
    // collapses same-named files from different artifacts into ONE file —
    // so the release contained a single "rivulet-gui" asset and SHA256SUMS
    // listed it once, silently dropping one platform's bare binary. Every
    // bare-binary upload path must therefore be platform-qualified so no
    // two artifacts contribute the same basename to the merged download.
    let build_package = read(".github/workflows/build-package.yml");

    // The upload list must not contain the colliding bare name.
    let upload_block = build_package
        .split("Upload artifacts")
        .nth(1)
        .unwrap_or_default();
    assert!(
        !upload_block.contains("staging/rivulet-gui\n"),
        "the bare rivulet-gui upload must stay removed from build-package.yml; \
         platform-qualified copies (rivulet-<target>-gui) take its place"
    );
    for qualified in [
        "staging/rivulet-linux-x86_64-gui",
        "staging/rivulet-macos-aarch64-gui",
    ] {
        assert!(
            upload_block.contains(qualified),
            "the upload list must include the platform-qualified bare binary {qualified}"
        );
    }

    // Each platform's stage step must create its qualified copy from the
    // shared rivulet-gui build (packaging steps keep reading the bare name).
    // Since issue #288 the copy is made by `scripts/stage-release-payload.sh`,
    // which the release build and the rebuild-and-compare job both call -- the
    // collision guarantee moved with it, so it is pinned there.
    assert!(
        build_package.contains("bash scripts/stage-release-payload.sh"),
        "build-package.yml must stage through the shared staging script"
    );
    let staging_script = read("scripts/stage-release-payload.sh");
    assert!(
        staging_script
            .contains("cp \"$staging/rivulet-gui\" \"$staging/rivulet-$platform-$arch-gui\""),
        "the Linux/macOS stage must create the platform-qualified upload copy"
    );
    for qualified in ["rivulet-linux-x86_64-gui", "rivulet-macos-aarch64-gui"] {
        assert!(
            staging_script.contains(qualified),
            "the staging self-test must pin the qualified name {qualified}, \
             otherwise a rename would only surface on a release"
        );
    }

    // Windows bare names are already unique (exe suffixes), and the Windows
    // stage renames the launcher to rivulet.exe — but pin the exe uploads
    // too so a future rename cannot reintroduce a cross-platform collision.
    assert!(
        upload_block.contains("staging/rivulet-gui.exe"),
        "the Windows bare GUI binary upload must stay in the list"
    );
    assert!(
        upload_block.contains("staging/rivulet.exe"),
        "the Windows launcher upload must stay in the list"
    );
}

#[test]
fn windows_ci_installs_one_consistent_gstreamer_version() {
    // All Windows CI paths (test matrix, release packaging, nightly) must
    // install the SAME GStreamer MSVC version from the same download
    // strategy: the mirror release first, freedesktop.org as fallback.
    // A drift here means e.g. the release binaries are built and tested
    // against a different GStreamer than nightly, or one path silently
    // stays on an EOL version while the rest moved on (1.24 is EOL; the
    // current pin is 1.26.11 — the newest version still shipping the
    // classic MSI pair; the >= 1.28 unified Inno Setup .exe generation
    // is supported by the shared helper, so moving the pin is a
    // one-line change plus a mirror run). See docs/gstreamer-ci.md.
    let ci = read(".github/workflows/ci.yml");
    let build_package = read(".github/workflows/build-package.yml");
    let nightly = read(".github/workflows/nightly.yml");
    let mirror = read("scripts/mirror-gstreamer-msi.sh");

    let version = "1.26.11";
    for (name, content) in [
        ("ci.yml", ci.as_str()),
        ("build-package.yml", build_package.as_str()),
        ("nightly.yml", nightly.as_str()),
    ] {
        assert!(
            content.contains(version),
            "{name} must pin the Windows GStreamer runtime to {version}"
        );
        assert!(
            !content.contains("1.24.13"),
            "{name} must not reference the EOL 1.24.13 runtime anymore"
        );
    }
    assert!(
        mirror.contains("VERSION=\"${1:-1.26.11}\""),
        "the mirror script default must match the CI-pinned version"
    );
    // Cache keys must carry the version so stale 1.24 MSIs cannot be
    // restored after the bump.
    assert!(
        ci.contains("gstreamer-msvc-1.26.11"),
        "the ci.yml Windows cache key must encode the GStreamer version"
    );
    assert!(
        build_package.contains("gstreamer-msvc-1.26.11"),
        "the build-package.yml Windows cache key must encode the GStreamer version"
    );
    // The mirror-first download strategy must stay intact (CI resilience
    // against freedesktop.org 503s): all three Windows paths must route
    // the installation through the shared helper, which owns the
    // cache -> mirror -> freedesktop fallback and the SHA256 verification
    // against the official freedesktop .sha256sum (the >= 1.28 installers
    // are NOT Authenticode-signed, so the digest is the only anchor).
    for (name, content) in [
        ("ci.yml", ci.as_str()),
        ("build-package.yml", build_package.as_str()),
        ("nightly.yml", nightly.as_str()),
    ] {
        assert!(
            content.contains("packaging/windows/install-gstreamer.ps1 -Version"),
            "{name} must install GStreamer through the shared helper so the \
             download strategy and integrity checks stay in one place"
        );
    }
    // The helper must keep covering BOTH installer generations so the
    // version pin can move to 1.28.x later: classic MSI pair (<= 1.26)
    // and the unified Inno Setup .exe (>= 1.28, which replaced the
    // per-component MSIs upstream).
    let helper = read("packaging/windows/install-gstreamer.ps1");
    for needle in [
        "$exeInstaller = \"gstreamer-1.0-msvc-x86_64-$Version.exe\"",
        "$runtimeMsi = \"gstreamer-1.0-msvc-x86_64-$Version.msi\"",
        "$develMsi = \"gstreamer-1.0-devel-msvc-x86_64-$Version.msi\"",
        "/VERYSILENT",
        "/TYPE=devel",
        "/DIR=`\"$InstallRoot`\"",
        "Get-FileHash",
        "GSTREAMER_1_0_ROOT_MSVC_X86_64",
    ] {
        assert!(
            helper.contains(needle),
            "install-gstreamer.ps1 must keep the {needle} contract (format \
             detection, silent install, digest verification, env export)"
        );
    }
    // The mirror script must auto-detect the .exe generation so future
    // 1.28.x versions can be mirrored without CI changes.
    let mirror = read("scripts/mirror-gstreamer-msi.sh");
    assert!(
        mirror.contains("EXE_INSTALLER=\"gstreamer-1.0-msvc-x86_64-${VERSION}.exe\""),
        "the mirror script must handle the unified .exe installer generation"
    );
    assert!(
        mirror.contains("FORMAT=\"exe\""),
        "the mirror script must branch on the detected installer format"
    );
}

/// Consolidates the two Stage-2 distribution pins (issue #231 phase 3, was
/// m5_flathub_stage2_is_prepared_and_pinned and
/// m5_winget_stage2_is_prepared_and_pinned): the reproducible Flatpak build and
/// the deterministic WinGet manifest generator, both with their review gates.
#[test]
fn distribution_stage2_is_prepared_and_pinned() {
    // M5 distribution rollout Stage 2 (Flathub): a reproducible Flatpak build
    // is wired and stays honest. Cargo is fully offline (CARGO_NET_OFFLINE)
    // and works only against the pinned crate archives in cargo-sources.json
    // (URL + SHA-256, generated by the official flatpak-cargo-generator and
    // merged into the manifest as flatpak sources, exactly like a Flathub
    // transparent build), a CI job builds and lints the bundle against
    // org.freedesktop.Platform 25.08 with the official Flathub lint, bindgen
    // build scripts (libspa-sys) get libclang from the llvm20 SDK extension via
    // LIBCLANG_PATH (25.08 removed libclang from the base SDK),
    // and the external Flathub submission + review remain the documented gate.
    let manifest = read("packaging/flatpak/org.rivulet.Rivulet.yml");
    let generator = read("packaging/flatpak/generate-cargo-sources.sh");
    let config = read("packaging/flatpak/cargo/config.toml");
    let sources = read("packaging/flatpak/cargo/cargo-sources.json");
    let flatpak_ci = read(".github/workflows/flatpak-build.yml");
    let exceptions = read("packaging/flatpak/lint-exceptions.json");
    let metainfo = read("packaging/flatpak/org.rivulet.Rivulet.metainfo.xml");
    let readiness = read(".github/workflows/distribution-readiness.yml");
    let readme = read("README.md");
    let platforms = read("docs/release-platforms.md");
    let changelog = read("CHANGELOG.md");
    assert!(
        manifest.contains("org.rivulet.Rivulet")
            && manifest.contains("org.freedesktop.Platform")
            && manifest.contains("25.08")
            && manifest.contains("org.freedesktop.Sdk.Extension.rust-stable")
            && manifest.contains("org.freedesktop.Sdk.Extension.llvm20"),
        "the Flatpak manifest must pin the freedesktop 25.08 stack with the rust-stable + llvm20 (libclang) extensions"
    );
    assert!(
        manifest.contains("CARGO_NET_OFFLINE")
            && manifest.contains("cargo --offline")
            && manifest.contains("cargo-sources.json")
            && manifest.contains("${FLATPAK_ARCH}-unknown-linux-gnu"),
        "cargo must be fully offline in the flatpak build, consume the pinned archives from cargo-sources.json, and build for the flatpak arch explicitly"
    );
    assert!(
        manifest.contains("cargo/config.toml")
            && config.contains("vendored-sources")
            && config.contains("cargo/vendor"),
        "the cargo offline config must map crates-io to the vendored directory"
    );
    assert!(
        sources.contains("static.crates.io") && sources.contains("cargo/vendor"),
        "cargo-sources.json must carry the vendored crate archives"
    );
    assert!(
        generator.contains("flatpak-cargo-generator")
            && generator.contains("f03a673abe6ce189cea1c2857e2b44af2dd79d1f")
            && generator.contains("--verify"),
        "the source generator must pin the official tool and support a verify mode"
    );
    assert!(
        flatpak_ci.contains("generate-cargo-sources.sh --verify")
            && flatpak_ci.contains("flatpak-builder")
            && flatpak_ci.contains("--mirror-screenshots-url=https://dl.flathub.org/media")
            && flatpak_ci.contains("--compose-url-policy=full")
            && flatpak_ci.contains("flatpak-builder-1.4.10")
            && flatpak_ci.contains("b1721078c0697c8ca1d7db965232b509d1aa87f68b4dae378eb500bddddb9cc1")
            && flatpak_ci.contains("packaging/flatpak/org.rivulet.Rivulet.yml")
            && flatpak_ci.contains("org.flatpak.Builder")
            && flatpak_ci.contains("builddir")
            && flatpak_ci.contains("org.freedesktop.Sdk.Extension.llvm20//25.08"),
        "the flatpak CI job must re-verify the crate pin, build the manifest with screenshot mirroring, run the official lint (appstream/manifest/builddir), and install the llvm20 extension"
    );
    assert!(
        manifest.contains("--filesystem=home")
            && manifest.contains("no --talk-name=org.freedesktop.portal.*")
            && !manifest.contains("  - --talk-name="),
        "the manifest must keep the honest home-filesystem review point and must NEVER carry the never-granted portal/Flatpak talk names"
    );
    assert!(
        flatpak_ci.contains("--user-exceptions packaging/flatpak/lint-exceptions.json")
            && exceptions.contains("finish-args-home-filesystem-access")
            && exceptions.contains("org.rivulet.Rivulet"),
        "the lint dry run must consume the local exceptions file whose only entry is the documented home-filesystem review point"
    );
    assert!(
        metainfo.contains("<developer id=\"org.rivulet\">")
            && metainfo.contains("<name>Rivulet Project</name>")
            && metainfo.contains("<content_rating type=\"oars-1.1\"/>")
            && metainfo.contains("date=\""),
        "the metainfo must use the modern developer tag, an OARS content rating and dated releases (warnings are fatal in the official lint)"
    );
    assert!(
        metainfo.contains("<screenshots>")
            && metainfo.contains("<screenshot type=\"default\">")
            && metainfo.contains("raw.githubusercontent.com/thoser666/Rivulet/")
            && !metainfo.contains("raw.githubusercontent.com/thoser666/Rivulet/main/")
            && !metainfo.contains("raw.githubusercontent.com/thoser666/Rivulet/develop/"),
        "the metainfo must ship at least one screenshot referenced by commit, never by branch (metainfo-missing-screenshots is never grantable)"
    );
    assert!(
        manifest.contains("LIBCLANG_PATH") && manifest.contains("/usr/lib/sdk/llvm20/lib"),
        "the manifest must point bindgen at libclang via LIBCLANG_PATH (llvm20 extension)"
    );
    assert!(
        readiness.contains("prepare-flathub")
            && readiness.contains("flatpak-builder")
            && readiness.contains("packaging/flatpak/org.rivulet.Rivulet.yml"),
        "distribution readiness must contain the prepare-flathub job"
    );
    assert!(
        readme.contains("Flathub preparation") && readme.contains("packaging/flatpak/"),
        "README must document the Flathub preparation state"
    );
    assert!(
        platforms.contains("org.rivulet.Rivulet") && platforms.contains("cargo-sources.json"),
        "release-platforms must document the flatpak id and the offline crate pin"
    );
    assert!(
        changelog.contains("feat(distribution)") && changelog.contains("flathub"),
        "CHANGELOG must record the Flathub Stage 2 preparation"
    );

    // M5 distribution rollout Stage 2 (WinGet): a deterministic manifest
    // generator must stay wired so the winget-pkgs payload stays canonical
    // (GitHub asset URL + SHA-256 + MSI ProductCode/UpgradeCode), covered by
    // Pester tests, exercised by a dry-run readiness job, and honestly
    // documented (external review remains the gate, never a bot).
    let generator = read("packaging/windows/generate-winget-manifest.ps1");
    let pester = read("packaging/windows/generate-winget-manifest.tests.ps1");
    let workflow = read(".github/workflows/distribution-readiness.yml");
    let readme = read("README.md");
    let platforms = read("docs/release-platforms.md");
    let changelog = read("CHANGELOG.md");
    for required in [
        "PackageIdentifier: ",
        "ManifestType: singleton",
        "ManifestVersion: 1.6.0",
        "InstallerType: wix",
        "Scope: machine",
        "InstallerUrl",
        "InstallerSha256",
        "A5C1E5E8-7A3B-4C9D-B6E2-9F1D4C7A8B90",
        "ValidateOnly",
        "Read-MsiProductCode",
    ] {
        assert!(
            generator.contains(required),
            "winget manifest generator must contain {required:?}"
        );
    }
    assert!(
        pester.contains("Invoke-Generator") && pester.contains("ValidateOnly"),
        "Pester tests must cover generation and validation mode"
    );
    assert!(
        workflow.contains("prepare-winget") && workflow.contains("generate-winget-manifest.ps1"),
        "distribution-readiness must contain the prepare-winget job"
    );
    assert!(
        workflow.contains("Invoke-Pester") && workflow.contains("validate-release"),
        "the prepare-winget job must run the Pester tests after asset validation"
    );
    assert!(
        readme.contains("WinGet preparation") && readme.contains("generate-winget-manifest.ps1"),
        "README must document the WinGet preparation state"
    );
    assert!(
        readme.contains("Flathub preparation") && readme.contains("packaging/flatpak/"),
        "README must document the Flathub preparation state"
    );
    assert!(
        platforms.contains("generate-winget-manifest.ps1") && platforms.contains("Rivulet.Rivulet"),
        "release-platforms must document the generator and the stable package identity"
    );
    assert!(
        changelog.contains("feat(distribution)") || changelog.contains("winget"),
        "CHANGELOG must record the WinGet Stage 2 preparation"
    );
}

/// Consolidates the four plugin-system pins (issue #231 phase 3, was
/// plugin_system_rfc_is_wired, plugin_manifest_phase1_is_implemented,
/// plugin_runtime_phase2_is_implemented and plugin_registry_phase3_is_implemented):
/// RFC cross-references, manifest parser, WASM runtime, registry + approval UI.
#[test]
fn plugin_system_surfaces_are_pinned() {
    // The plugin system RFC must exist and be cross-referenced from the
    // extensible UI roadmap and VST3 docs.
    let rfc = read("docs/plugin-system-rfc.md");
    for marker in [
        "rivulet-plugin.toml",
        "WASM",
        "WASI",
        "Capability",
        "Lifecycle",
        "plugin_init",
        "plugin_process",
        "Skipped",
    ] {
        assert!(
            rfc.contains(marker),
            "docs/plugin-system-rfc.md must contain the marker {marker}"
        );
    }
    // The roadmap must reference the RFC.
    let roadmap = read("docs/extensible-ui-roadmap.md");
    assert!(
        roadmap.contains("plugin-system-rfc.md"),
        "docs/extensible-ui-roadmap.md must reference the plugin-system-rfc"
    );
    // The VST3 doc must cross-reference the RFC.
    let vst3_doc = read("docs/vst3.md");
    assert!(
        vst3_doc.contains("plugin-system-rfc.md"),
        "docs/vst3.md must cross-reference the plugin-system-rfc"
    );
    // The CHANGELOG must record the RFC.
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("plugin-system-rfc.md") || changelog.contains("Plugin System RFC"),
        "CHANGELOG must record the Plugin System RFC"
    );

    // Phase 1 of the plugin system RFC: manifest parser + validator.
    let manifest_rs = read("rivulet-core/src/plugin_manifest.rs");

    // Core types must exist
    for marker in [
        "pub enum ManifestError",
        "pub enum PluginKind",
        "pub struct PluginCapabilities",
        "pub struct PluginResources",
        "pub struct PluginManifest",
        "pub fn parse_manifest",
        "fn validate",
    ] {
        assert!(
            manifest_rs.contains(marker),
            "rivulet-core/src/plugin_manifest.rs must contain {marker}"
        );
    }

    // The module must be wired into lib.rs
    let lib = read("rivulet-core/src/lib.rs");
    assert!(
        lib.contains("pub mod plugin_manifest"),
        "rivulet-core/src/lib.rs must declare pub mod plugin_manifest"
    );
    assert!(
        lib.contains("pub use plugin_manifest::"),
        "rivulet-core/src/lib.rs must re-export from plugin_manifest"
    );

    // CHANGELOG must record Phase 1
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("plugin_manifest") || changelog.contains("Plugin Manifest"),
        "CHANGELOG must record the plugin manifest implementation"
    );

    // Phase 2 of the plugin system RFC: WASM runtime + sandbox + lifecycle.
    let runtime_rs = read("rivulet-core/src/plugin_runtime.rs");

    // Core runtime surface must exist.
    for marker in [
        "pub struct WasmPluginRuntime",
        "pub fn load_plugin",
        "pub struct PluginHandle",
        "pub fn activate",
        "pub fn process",
        "pub fn deactivate",
        "pub fn unload",
        "pub enum PluginState",
        "pub enum SkipReason",
        "fn invoke_guarded",
        "epoch_deadline",
        "host_config_read",
        "host_config_write",
        "host_ui_invalidate",
    ] {
        assert!(
            runtime_rs.contains(marker),
            "rivulet-core/src/plugin_runtime.rs must contain {marker}"
        );
    }

    // The module must be wired into lib.rs.
    let lib = read("rivulet-core/src/lib.rs");
    assert!(
        lib.contains("pub mod plugin_runtime"),
        "rivulet-core/src/lib.rs must declare pub mod plugin_runtime"
    );
    assert!(
        lib.contains("pub use plugin_runtime::"),
        "rivulet-core/src/lib.rs must re-export from plugin_runtime"
    );

    // Runtime tests must cover the lifecycle and the resource guards.
    let runtime_tests = read("rivulet-core/src/plugin_runtime.rs");
    for test_marker in [
        "fn lifecycle_activate_process_deactivate_unload",
        "fn init_timeout_is_enforced",
        "fn with_fuel_budget_is_honored",
        "host_config_write_read_roundtrip",
        "fn load_valid_plugin_is_fast",
    ] {
        assert!(
            runtime_tests.contains(test_marker),
            "plugin_runtime.rs tests must contain {test_marker}"
        );
    }

    // CHANGELOG must record Phase 2.
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("plugin_runtime") || changelog.contains("Plugin Runtime"),
        "CHANGELOG must record the plugin runtime implementation"
    );

    // Phase 3 of the plugin system RFC: capability approval + install flow.
    // Core registry: install-root scan + persisted approval store.
    let registry_rs = read("rivulet-core/src/plugin_registry.rs");
    for marker in [
        "pub fn scan_install_root",
        "pub struct DiscoveredPlugin",
        "pub struct PluginApprovals",
        "pub struct PluginRecord",
        "pub enum CapabilityDecision",
        "pub fn fully_decided",
        "pub fn effective_grant",
        "pub fn default_install_root",
    ] {
        assert!(
            registry_rs.contains(marker),
            "rivulet-core/src/plugin_registry.rs must contain {marker}"
        );
    }

    // Sensitive capabilities must stay load-time-denied for WASM (RFC §6.3).
    assert!(
        registry_rs.contains("secrets"),
        "plugin_registry.rs must special-case the sensitive 'secrets' capability"
    );
    assert!(
        registry_rs.contains("is_wasm && matches!(capability, \"secrets\" | \"capture\")"),
        "plugin_registry.rs must deny secrets/capture for WASM at the policy choke point"
    );

    // Registry must be wired into lib.rs.
    let lib = read("rivulet-core/src/lib.rs");
    assert!(
        lib.contains("pub mod plugin_registry"),
        "rivulet-core/src/lib.rs must declare pub mod plugin_registry"
    );

    // GUI surface: plugins section, review dialog, enable gating.
    let app_rs = read("rivulet-gui/src/app.rs");
    for marker in [
        "fn draw_plugins_section",
        "fn draw_plugin_review_dialog",
        "fn open_plugin_review",
        "fn apply_plugin_review",
        "fn set_plugin_enabled",
        "fn plugin_review_state",
        "plugin_approvals: rivulet_core::PluginApprovals",
    ] {
        assert!(
            app_rs.contains(marker),
            "rivulet-gui/src/app.rs must contain {marker}"
        );
    }
    // The enable toggle must be gated on the full-decision review.
    assert!(
        app_rs.contains("fully_decided"),
        "GUI enable path must consult PluginApprovals::fully_decided"
    );

    // i18n: both locales must carry the plugins keys (EN and DE blocks) —
    // pinned in the shared feature-i18n parity test at the end of this file.

    // Docs: RFC phase table + M5 gate status note must reflect Phase 3.
    let rfc = read("docs/plugin-system-rfc.md");
    assert!(
        rfc.contains("Shipped (`plugin_registry.rs`"),
        "RFC phase table must mark Phase 3 as shipped via plugin_registry.rs"
    );
    let gates = read("docs/milestone-quality-gates.md");
    assert!(
        gates.contains("plugin_registry.rs") || gates.contains("Settings → Plugins"),
        "M5 gate note must reference the shipped Phase 3 registry/UI"
    );

    // CHANGELOG must record Phase 3.
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("Phase 3") && changelog.contains("plugin_registry"),
        "CHANGELOG must record the plugin registry / approval UI implementation"
    );
}

#[test]
fn cli_mvp_schema_and_docs_are_pinned() {
    // ── M7 W1 (issue #186): the CLI's external contracts are pinned so a
    // refactor cannot silently change them. ─────────────────────────────

    // 1. The JSON status-event schema is locked (serde renames + tag).
    let config = read("rivulet-cli/src/config.rs");
    for fragment in [
        "tag = \"event\"",
        "rename_all = \"snake_case\"",
        "\"started\"",
        "\"progress\"",
        "\"stopped\"",
        "file_size_bytes",
        "seconds",
    ] {
        assert!(
            config.contains(fragment),
            "config.rs must contain {fragment} (JSON event schema)"
        );
    }

    // 2. Documented exit codes must stay exactly as specified.
    let lib = read("rivulet-cli/src/lib.rs");
    for (needle, why) in [
        ("pub const USAGE: i32 = 2;", "invalid usage/config exits 2"),
        ("pub const RUNTIME: i32 = 1;", "runtime failure exits 1"),
        (
            "pub const OK: i32 = 0;",
            "success (incl. graceful stop) exits 0",
        ),
    ] {
        assert!(lib.contains(needle), "exit codes pinned: {why}");
    }

    // 3. Streams stay separated: JSON on stdout, diagnostics on stderr.
    let main = read("rivulet-cli/src/main.rs");
    assert!(
        main.contains("println!") && main.contains("eprintln!"),
        "binary must keep JSON-on-stdout / diagnostics-on-stderr"
    );

    // 4. Spec § CLI surface reference must document usage, flags, and codes.
    let spec = read("docs/m7-automation.md");
    for fragment in [
        "rivulet record",
        "--config",
        "--duration",
        "exit code",
        "SIGINT/SIGTERM",
    ] {
        assert!(
            spec.contains(fragment),
            "m7 spec CLI reference must document {fragment}"
        );
    }
}

#[test]
fn cli_inspect_surface_is_pinned() {
    // Issue #191 (M7 W5): the pipeline inspector. The point of `rivulet
    // inspect` is that it reports what the engine *would* build, so the
    // shared-code-path guarantee is the contract worth pinning: the accessor
    // must delegate to the engine's own builder, and the config-to-engine
    // mapping (including the container) must be shared with `record`.
    let core = read("rivulet-core/src/lib.rs");
    for needle in [
        "pub fn pipeline_description",
        "pub fn redact_pipeline_for_log",
    ] {
        assert!(
            core.contains(needle),
            "core must expose the inspect surface: {needle}"
        );
    }
    // The description must be built by the same private builder the first
    // frame uses, not a parallel reimplementation.
    let accessor = core
        .split("pub fn pipeline_description")
        .nth(1)
        .expect("accessor present")
        .chars()
        .take(400)
        .collect::<String>();
    assert!(
        accessor.contains("build_pipeline_str"),
        "pipeline_description must delegate to build_pipeline_str (shared code path)"
    );
    assert!(
        accessor.contains("redact_pipeline_for_log"),
        "pipeline_description must redact before handing the string out"
    );

    // Capability detection lives in core next to the elements it probes.
    let inspect_mod = read("rivulet-core/src/inspect.rs");
    for needle in [
        "pub struct FeatureReport",
        "pub fn detect",
        "gstreamer_version",
        "encoders",
        "containers",
        "capture_backends",
        "audio_filters",
    ] {
        assert!(
            inspect_mod.contains(needle),
            "feature report must pin {needle}"
        );
    }
    assert!(
        core.contains("pub use inspect::") && core.contains("FeatureReport"),
        "core must re-export FeatureReport for the CLI"
    );

    // The CLI keeps both commands on one config-to-engine mapping; without
    // that, `--container` silently does nothing (the W1 bug) and inspect would
    // describe a pipeline record never builds.
    let cli_lib = read("rivulet-cli/src/lib.rs");
    for needle in [
        "pub fn engine_for",
        "set_recording_container",
        "pub fn dry_run",
    ] {
        assert!(
            cli_lib.contains(needle),
            "rivulet-cli must share the engine mapping: {needle}"
        );
    }
    let cli_inspect = read("rivulet-cli/src/inspect.rs");
    for needle in [
        "pub fn inspect(",
        "pub fn inspect_json",
        "pub struct InspectReport",
        "pipeline_description",
    ] {
        assert!(
            cli_inspect.contains(needle),
            "rivulet-cli/src/inspect.rs must pin {needle}"
        );
    }

    // The binary must document both subcommands and the dry-run/json flags.
    let main = read("rivulet-cli/src/main.rs");
    for fragment in [
        "rivulet inspect",
        "rivulet record",
        "--dry-run",
        "--json",
        "run_inspect",
    ] {
        assert!(
            main.contains(fragment),
            "binary usage must document {fragment}"
        );
    }

    // The spec must move W5 from planned to shipped and document the report.
    let spec = read("docs/m7-automation.md");
    for fragment in [
        "rivulet inspect",
        "shipped, W5",
        "pipeline",
        "gstreamer_version",
    ] {
        assert!(
            spec.contains(fragment),
            "m7 spec must document the inspect surface: {fragment}"
        );
    }
}

#[test]
fn cli_stream_surface_is_pinned() {
    // Issue #289 (M7 closeout, finding F-M7-002): `rivulet stream` is the CLI
    // deliverable the M7 non-goal deferred. Pin the surface a consumer depends
    // on - binary and library entry points, the status-event schema, the
    // dry-run path, the secret-redaction rule and the docs - so a refactor
    // cannot drop one and leave the spec advertising something unshipped.

    let stream = read("rivulet-cli/src/stream.rs");
    for needle in [
        "pub struct StreamJob",
        "pub fn new(config: StreamConfig)",
        "pub fn run(",
        "pub fn dry_run(",
        "pub enum StreamStatusEvent",
        "pub const USAGE",
        "pub const PROBE_TIMEOUT",
        "pub fn parse_stream_args",
        "pub fn run_stream",
        "pub fn stdout_stderr_sinks",
        "tag = \"event\"",
        "rename_all = \"snake_case\"",
    ] {
        assert!(
            stream.contains(needle),
            "rivulet-cli/src/stream.rs must pin {needle}"
        );
    }

    // The dry run and the real run share one plan builder: a plan that could
    // drift from the session would make `--dry-run` a lie.
    assert!(
        stream.contains("fn plan(&self)"),
        "the stream job must have one plan builder"
    );
    assert_eq!(
        stream.matches("self.plan()?").count(),
        2,
        "run() and dry_run() must both go through plan()"
    );
    assert!(
        stream.contains("pub fn probe(") || stream.contains("fn probe("),
        "the pre-flight ingest probe must stay part of the job"
    );
    assert!(
        stream.contains("RunFailure::output("),
        "an unreachable ingest must stay an `output` failure"
    );

    // Secrets: every serialized surface carries the redacted config, and the
    // ingest URL is reduced to scheme + authority before it is reported.
    assert!(
        stream.contains("with_stream_config(self.config.redacted())"),
        "failures must carry the redacted stream config"
    );
    assert!(
        !stream.contains("with_stream_config(self.config.clone())"),
        "a failure must never carry the live stream config (it holds the key)"
    );
    assert!(
        stream.contains("fn redacted_ingest"),
        "the ingest URL must be reduced before it is reported"
    );

    // The config model lives beside the record config and mirrors its shape.
    let config = read("rivulet-cli/src/config.rs");
    for needle in [
        "pub struct StreamConfig",
        "pub struct StreamOutputConfig",
        "pub fn redacted",
        "stream_config: Option<Box<StreamConfig>>",
    ] {
        assert!(config.contains(needle), "config.rs must pin {needle}");
    }

    // Library and binary entry points: the subcommand ships as both, like
    // `rivulet record`.
    let lib = read("rivulet-cli/src/lib.rs");
    for needle in [
        "pub mod stream;",
        "run_stream",
        "parse_stream_args",
        "StreamJob",
    ] {
        assert!(
            lib.contains(needle),
            "lib.rs must re-export the stream surface: {needle}"
        );
    }
    let main = read("rivulet-cli/src/main.rs");
    for fragment in [
        "rivulet stream",
        "Command::Stream",
        "--ingest",
        "--key",
        "run_stream",
    ] {
        assert!(
            main.contains(fragment),
            "the binary must document and dispatch `rivulet stream`: {fragment}"
        );
    }

    // The end-to-end test is the only proof the frames leave the process.
    let live = read("rivulet-cli/tests/stream_live.rs");
    for needle in [
        "fn a_stream_run_publishes_video_and_audio_to_a_local_ingest",
        "stats.video_msgs > 0",
        "stats.audio_msgs > 0",
    ] {
        assert!(
            live.contains(needle),
            "rivulet-cli/tests/stream_live.rs must keep the end-to-end publish: {needle}"
        );
    }

    // Spec: the surface reference must document the subcommand as shipped, the
    // stream event schema, and the failure's `stream_config`.
    let spec = read("docs/m7-automation.md");
    for fragment in [
        "rivulet stream --config streaming.toml",
        "shipped, #289",
        "stream_config",
        "dropped_ratio",
        "--dry-run",
    ] {
        assert!(
            spec.contains(fragment),
            "m7 spec must document the stream surface: {fragment}"
        );
    }
    assert!(
        !spec.contains("NOT shipped"),
        "the spec must not advertise `rivulet stream` as unshipped"
    );
    assert!(
        !spec.contains("a streaming subcommand is a follow-up"),
        "the non-goal note must record the shipped follow-up, not defer it again"
    );

    // The completion report and the quality gate must stop calling it unshipped.
    for (name, doc) in [
        (
            "docs/m7-automation-completion-report.md",
            read("docs/m7-automation-completion-report.md"),
        ),
        (
            "docs/milestone-quality-gates.md",
            read("docs/milestone-quality-gates.md"),
        ),
    ] {
        assert!(
            doc.contains("#289"),
            "{name} must keep the F-M7-002 tracking issue"
        );
        assert!(
            !doc.contains("unblocked but unshipped"),
            "{name} must not describe `rivulet stream` as unshipped"
        );
    }

    // CHANGELOG: a user-visible surface is documented where users look first.
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("rivulet stream"),
        "CHANGELOG must record the `rivulet stream` subcommand"
    );
}

#[test]
fn obs_import_surface_is_pinned() {
    // Issue #367 (M9): migrating an OBS collection is the entry point for users
    // coming from OBS. Pin the mapper's public surface, the report's honesty
    // rule, the CLI flags and the docs, so neither the "every difference is
    // reported" promise nor the mapping table can quietly disappear.

    let mapper = read("rivulet-core/src/obs_import.rs");
    for needle in [
        "pub struct ObsImport {",
        "pub struct ObsImportReport {",
        "pub enum ObsImportNote {",
        "pub enum ObsImportError {",
        "pub fn import_file(",
        "pub fn import_collection(",
        "pub fn source_kind(",
        "pub fn describe(",
        "pub fn has_notes(",
    ] {
        assert!(
            mapper.contains(needle),
            "rivulet-core/src/obs_import.rs must pin {needle}"
        );
    }

    // Every lossy case is a typed note, so the report cannot degrade into a
    // free-form string that silently forgets a case.
    for variant in [
        "PlaceholderSource",
        "UnsupportedSource",
        "PayloadNotCarried",
        "CanvasRescaled",
        "ScaleNotConverted",
        "SceneOrderDerived",
        "ActiveSceneUnknown",
        "DanglingItem",
        "DanglingGroup",
        "GroupCycle",
        "TransitionNotCarried",
    ] {
        assert!(
            mapper.contains(variant),
            "ObsImportNote must keep the {variant} case"
        );
    }

    // Unknown OBS plugin types become placeholders carrying the OBS type
    // (issue #461); a source with no OBS type stays skipped and a skipped
    // source must not also be reported as a dangling item.
    assert!(
        mapper.contains("SourceKind::placeholder(raw_source.id.clone())"),
        "an unknown OBS type must import as a placeholder"
    );
    assert!(
        mapper.contains("skipped.contains(&item.name)"),
        "a skipped source must not be reported twice"
    );
    let source_model = read("rivulet-core/src/source.rs");
    for needle in [
        "Placeholder {",
        "obs_id: String",
        "pub fn placeholder(",
        "pub fn obs_id(",
        "pub fn display_label(",
    ] {
        assert!(
            source_model.contains(needle),
            "SourceKind must pin the placeholder surface: {needle}"
        );
    }
    // The first OBS list item is drawn on top, so importing it as the
    // front-most item requires reversing the list.
    assert!(
        mapper.contains(".items.iter().rev()"),
        "the item order must stay reversed to match OBS's z-order"
    );
    // `bounds` is the only absolute size OBS stores; `scale` alone cannot be
    // converted, which is what `ScaleNotConverted` reports.
    assert!(
        mapper.contains("bounds_type != 0"),
        "the importer must prefer absolute bounds over relative scale"
    );

    let core_lib = read("rivulet-core/src/lib.rs");
    for needle in ["pub mod obs_import;", "ObsImportNote", "import_collection"] {
        assert!(
            core_lib.contains(needle),
            "lib.rs must expose the OBS importer: {needle}"
        );
    }

    // Binary and library entry points, like every other subcommand.
    let cli = read("rivulet-cli/src/import.rs");
    for needle in [
        "pub const USAGE",
        "pub struct ImportArgs",
        "pub fn parse_import_args",
        "pub fn run_import",
        "--dry-run and --out are mutually exclusive",
        "fn write_atomically",
    ] {
        assert!(
            cli.contains(needle),
            "rivulet-cli/src/import.rs must pin {needle}"
        );
    }
    let cli_lib = read("rivulet-cli/src/lib.rs");
    for needle in ["pub mod import;", "run_import", "ImportArgs"] {
        assert!(
            cli_lib.contains(needle),
            "lib.rs must re-export the import surface: {needle}"
        );
    }
    let main = read("rivulet-cli/src/main.rs");
    for fragment in [
        "rivulet import-obs",
        "Command::ImportObs",
        "rivulet_cli::import::run_import",
    ] {
        assert!(
            main.contains(fragment),
            "the binary must document and dispatch `rivulet import-obs`: {fragment}"
        );
    }

    // The tests that prove the mapping and the command still exist.
    let core_tests = read("rivulet-core/tests/obs_import.rs");
    for needle in [
        "fn the_first_item_in_the_obs_list_is_the_front_most_item",
        "fn unknown_obs_type_is_imported_as_a_placeholder_with_its_binding",
        "fn unknown_obs_type_inside_a_group_stays_bound_in_the_folder",
        "fn two_unknown_types_with_the_same_name_keep_their_own_obs_type",
        "fn a_source_without_an_obs_type_is_still_skipped_and_reported",
        "fn a_group_that_contains_itself_is_cut_off_and_reported",
    ] {
        assert!(
            core_tests.contains(needle),
            "rivulet-core/tests/obs_import.rs must keep {needle}"
        );
    }
    assert!(
        cli.contains("fn out_writes_a_collection_the_gui_can_load"),
        "the CLI test must keep proving that `--out` is GUI-loadable"
    );

    // Docs: the mapping and its limits, the surface reference, the roadmap and
    // the changelog entry users read first.
    let spec = read("docs/scene-management.md");
    for fragment in [
        "## Migrating an OBS collection",
        "rivulet import-obs",
        "ObsImportNote",
        "front-most",
        "atomic",
        "SourceKind::Placeholder { obs_id }",
        "ObsImportNote::PlaceholderSource",
    ] {
        assert!(
            spec.contains(fragment),
            "scene-management.md must document the OBS import: {fragment}"
        );
    }
    let migration = read("docs/api-migration.md");
    assert!(
        migration.contains("Placeholder { obs_id }") && migration.contains("obs_id()"),
        "api-migration.md must document the placeholder source-surface change"
    );
    let overview = read("docs/api-overview.md");
    assert!(
        overview.contains("Source-surface change in this line (#461)"),
        "api-overview.md must explain the placeholder source-surface change"
    );
    let m7 = read("docs/m7-automation.md");
    assert!(
        m7.contains("rivulet import-obs obs.json"),
        "the CLI surface reference must list `rivulet import-obs`"
    );
    let readme = read("README.md");
    assert!(
        readme.contains("[x] OBS scene-collection importer"),
        "the M9 roadmap must show the importer as delivered"
    );
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("#367"),
        "CHANGELOG must record the OBS import"
    );
    assert!(
        changelog.contains("#461"),
        "CHANGELOG must record the placeholder source import"
    );
}

#[test]
fn gaming_setup_surface_is_pinned() {
    // Issue #495: the guided Gaming setup assistant builds a normal `Gaming`
    // scene with skippable game/screen, webcam and audio steps, never
    // overwrites an existing Gaming scene, and never starts an output or a
    // network request.
    let core = read("rivulet-core/src/gaming_setup.rs");
    for needle in [
        "pub const GAMING_SCENE_NAME: &str = \"Gaming\"",
        "pub enum GamingCaptureKind",
        "pub struct GamingSetupPlan",
        "pub enum GamingSetupError",
        "pub fn unique_gaming_scene_name",
        "pub fn create_gaming_scene",
        "pub fn gaming_webcam_pip_transform",
        "GAMING_WEBCAM_WIDTH",
        "GAMING_WEBCAM_HEIGHT",
        "GAMING_WEBCAM_MARGIN",
    ] {
        assert!(core.contains(needle), "gaming_setup.rs must keep {needle}");
    }
    for forbidden in [
        "start_streaming",
        "start_local_recording",
        "ureq::",
        "TcpStream",
        "http://",
        "https://",
    ] {
        assert!(
            !core.contains(forbidden),
            "gaming_setup.rs must never start an output or network request: {forbidden}"
        );
    }
    let lib = read("rivulet-core/src/lib.rs");
    assert!(
        lib.contains("pub mod gaming_setup;")
            && lib.contains("create_gaming_scene")
            && lib.contains("unique_gaming_scene_name"),
        "the gaming_setup surface must stay exported"
    );
    let gui = read("rivulet-gui/src/app.rs");
    for needle in [
        "fn draw_gaming_setup_window",
        "fn open_gaming_setup",
        "fn maybe_offer_gaming_setup",
        "fn gaming_setup_build_plan",
        "fn finish_gaming_setup",
        "rivulet_core::create_gaming_scene(",
        "self.draw_gaming_setup_window(ui.ctx());",
        "self.maybe_offer_gaming_setup();",
    ] {
        assert!(gui.contains(needle), "the GUI must keep {needle}");
    }
    let scenes_view = read("rivulet-gui/src/app/views/scenes.rs");
    assert!(
        scenes_view.contains("self.tr(\"gaming_setup_open\")")
            && scenes_view.contains("self.open_gaming_setup();"),
        "the Scenes view must offer the Set up Gaming scene button"
    );
    let i18n = read("rivulet-core/src/i18n.rs");
    for key in [
        "gaming_setup_open",
        "gaming_setup_title",
        "gaming_setup_step_capture",
        "gaming_setup_step_webcam",
        "gaming_setup_step_audio",
        "gaming_setup_step_review",
        "gaming_setup_game_capture",
        "gaming_setup_screen_capture",
        "gaming_setup_webcam_no_camera",
        "gaming_setup_no_audio_devices",
        "gaming_setup_skip",
        "gaming_setup_back",
        "gaming_setup_next",
        "gaming_setup_finish",
        "gaming_setup_cancel",
        "gaming_setup_created",
        "gaming_setup_name_in_use",
        "gaming_setup_device_missing",
        "gaming_setup_safe_note",
    ] {
        assert_eq!(
            i18n.matches(&format!("\"{key}\"")).count(),
            2,
            "{key} must exist once in the English and once in the German locale"
        );
    }
    let guide = read("docs/user-guide.md");
    for fragment in [
        "Gaming-Setup-Assistent",
        "Gaming-Szene einrichten",
        "Gaming (2)",
        "Überspringen",
        "Abbrechen",
    ] {
        assert!(
            guide.contains(fragment),
            "user-guide.md must document the Gaming setup assistant: {fragment}"
        );
    }
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("#495"),
        "CHANGELOG must record the Gaming setup assistant"
    );
}

#[test]
fn w5_machine_readable_failure_is_pinned() {
    // Issue #191 (M7 W5) acceptance criterion: "a failing run names the failing
    // stage in the machine-readable report". The stage taxonomy and the `failed`
    // event are the contract, so pin the schema, the error type, the exit-code
    // mapping, and the binary's emission.

    // 1. The event schema carries the stage and the machine-readable shape. The
    //    event name "failed" itself comes from the `Failed` variant under the
    //    `rename_all = "snake_case"` already pinned by the W1 test, so pin the
    //    variant and its fields here.
    let config = read("rivulet-cli/src/config.rs");
    for fragment in [
        "pub enum Stage",
        "Failed {",
        "stage: Stage",
        "exit_code: i32",
        "\"usage\"",
        "\"config\"",
        "\"output\"",
        "\"engine\"",
        "\"finalize\"",
    ] {
        assert!(
            config.contains(fragment),
            "config.rs must pin the failure schema: {fragment}"
        );
    }

    // 2. The library error type names the stage and renders both streams.
    let failure = read("rivulet-cli/src/failure.rs");
    for fragment in [
        "pub struct RunFailure",
        "pub fn usage(",
        "pub fn config(",
        "pub fn output(",
        "pub fn engine(",
        "pub fn finalize(",
        "pub fn exit_code",
        "pub fn to_json",
        "pub fn describe",
    ] {
        assert!(
            failure.contains(fragment),
            "failure.rs must pin the structured failure surface: {fragment}"
        );
    }

    // 3. A failing run returns the stage-typed error, and every stage is mapped.
    let lib = read("rivulet-cli/src/lib.rs");
    for fragment in [
        "RunFailure",
        "RunFailure::config",
        "RunFailure::output",
        "RunFailure::engine",
        "RunFailure::finalize",
    ] {
        assert!(
            lib.contains(fragment),
            "lib.rs must map each stage to RunFailure: {fragment}"
        );
    }

    // 4. The binary emits the machine-readable failure on stdout, separate from
    //    the human line on stderr.
    let main = read("rivulet-cli/src/main.rs");
    for fragment in [
        "fn report_failure",
        "failure.to_json()",
        "failure.describe()",
    ] {
        assert!(
            main.contains(fragment),
            "main.rs must emit the `failed` report: {fragment}"
        );
    }

    // 5. The spec documents the failure report and its stage vocabulary.
    let spec = read("docs/m7-automation.md");
    for fragment in ["\"event\": \"failed\"", "failing stage"] {
        assert!(
            spec.contains(fragment),
            "m7 spec must document the failure report: {fragment}"
        );
    }
}

#[test]
fn m7_reproducible_run_report_surface_is_pinned() {
    // Issue #187 (M7 W2a): the reproducible-run contract. What makes it more
    // than a promise is that a run *reports* which nondeterminism sources it
    // used. Pin the whole vertical slice — the injectable clock, the
    // nondeterminism inventory that mirrors the spec table, the derived run
    // summary in the stopped event, and the documented contract — so the
    // guarantee cannot quietly erode into an unchecked claim.
    let clock = read("rivulet-core/src/clock.rs");
    for needle in [
        "pub trait EngineClock",
        "pub struct SystemClock",
        "pub struct VirtualClock",
        "pub fn advance_ns",
        "pub fn step_frames",
        "pub fn hold",
        "pub fn frame_interval_ns",
    ] {
        assert!(
            clock.contains(needle),
            "clock.rs must pin the injectable-clock surface: {needle}"
        );
    }

    let core = read("rivulet-core/src/lib.rs");
    for needle in [
        "pub fn set_clock",
        "pub fn clock_mode",
        "pub fn pts_source",
        "fn video_pts_ns",
        "pub(crate) fn stamped_video_pts",
    ] {
        assert!(
            core.contains(needle),
            "core must pin the run-report surface: {needle}"
        );
    }
    // Under the virtual clock the engine must stamp explicitly; if the mode
    // dispatch ever fell back to `do-timestamp`, the contract would be a lie
    // while every type check still passed.
    let stamp = core
        .split("let stamp_pts = match self.clock.mode()")
        .nth(1)
        .expect("stamping dispatch present")
        .chars()
        .take(320)
        .collect::<String>();
    assert!(
        stamp.contains("video_pts_ns"),
        "virtual mode must stamp explicit PTS: {stamp}"
    );
    assert!(
        stamp.contains("clock::ClockMode::System => None"),
        "system mode must keep appsrc wall-clock stamping: {stamp}"
    );

    let inspect_mod = read("rivulet-core/src/inspect.rs");
    for needle in [
        "pub enum NondeterminismSource",
        "pub struct NondeterminismReport",
        "pub struct NondeterminismEntry",
        "pub fn for_run",
        "pub fn is_reproducible",
        "pub fn is_byte_reproducible",
        "pub fn open_timestamp_risks",
        "const ALL: [NondeterminismSource; 6]",
    ] {
        assert!(
            inspect_mod.contains(needle),
            "nondeterminism report must pin {needle}"
        );
    }
    // Live-source classification lives with the source enum, not in a CLI
    // list that could drift from it.
    let source = read("rivulet-core/src/source.rs");
    assert!(
        source.contains("pub fn is_live"),
        "SourceKind must classify live input for the inventory"
    );

    // The run summary has to be machine-readable and derived from the actual
    // engine state, not from the config that was requested.
    let cli_lib = read("rivulet-cli/src/lib.rs");
    let emit = cli_lib
        .split("let nondeterminism = NondeterminismReport::for_run(")
        .nth(1)
        .expect("run report is derived in RecordJob::run")
        .chars()
        .take(400)
        .collect::<String>();
    for needle in ["engine.clock_mode()", "engine.video_encoder()"] {
        assert!(
            emit.contains(needle),
            "the run report must read the engine state: {needle}"
        );
    }
    let cli_config = read("rivulet-cli/src/config.rs");
    for needle in [
        "clock: String",
        "pts_source: String",
        "byte_reproducible: bool",
        "nondeterminism: NondeterminismReport",
    ] {
        assert!(
            cli_config.contains(needle),
            "the stopped event must carry the run report: {needle}"
        );
    }

    // The spec states the contract and its limits.
    let spec = read("docs/m7-automation.md");
    for fragment in [
        "Nondeterminism inventory",
        "reproducible-run contract",
        "wall-clock metadata",
    ] {
        assert!(
            spec.contains(fragment),
            "m7 spec must document the reproducibility contract: {fragment}"
        );
    }
}

#[test]
fn m7_deterministic_test_helpers_are_pinned() {
    // Issue #188 (M7 W2b): golden-frame and PTS/DTS helpers. The M7 quality
    // gate requires "useful diffs on golden-frame/timestamp/reproducibility
    // failures", so what matters is not merely that the helpers exist but that
    // a failure *says something*: the frame index, the pixel extent, and the
    // offending timestamp index. Pin both the surface and those properties.
    let helpers = read("rivulet-core/src/test_helpers.rs");
    for needle in [
        "pub struct GoldenFrame",
        "pub struct FrameDiff",
        "pub struct PixelDifference",
        "pub fn diff(",
        "pub fn assert_matches",
        "pub fn differing_fraction",
        "pub fn describe",
        "pub struct Timestamps",
        "pub struct TimestampViolation",
        "pub fn from_buffers",
        "pub fn assert_equals",
        "pub fn assert_constant_interval",
        "pub fn assert_monotonic",
        "pub fn assert_dts_not_after_pts",
        // The scene-state counterpart: without it, W6's determinism claims
        // reduce to an opaque whole-collection assert_eq.
        "pub struct SceneState",
        "pub enum SceneStateDifference",
        "pub fn source_count",
        "pub fn check_matches",
    ] {
        assert!(
            helpers.contains(needle),
            "test_helpers.rs must pin the deterministic-test surface: {needle}"
        );
    }
    // A failure must name the frame index and summarize pixels — the exact
    // wording the gate asks for.
    let describe = helpers
        .split("pub fn describe(&self) -> String {")
        .nth(1)
        .expect("FrameDiff::describe present")
        .chars()
        .take(700)
        .collect::<String>();
    assert!(
        describe.contains("at frame"),
        "a golden-frame failure must name the frame index: {describe}"
    );
    assert!(
        describe.contains("pixels differ") && describe.contains("max channel delta"),
        "a golden-frame failure must summarize pixels, not dump a buffer: {describe}"
    );

    // The synthetic frame generator moved to core so the deterministic tests
    // can produce frames from the same code the recording path pushes.
    let core_source = read("rivulet-core/src/source.rs");
    for needle in ["pub struct TestVideoSource", "pub fn frame_at"] {
        assert!(
            core_source.contains(needle),
            "source.rs must pin the deterministic frame source: {needle}"
        );
    }
    let cli_source = read("rivulet-cli/src/source.rs");
    assert!(
        cli_source.contains("pub use rivulet_core::source::TestVideoSource"),
        "the CLI must re-export the core generator so its public surface is unchanged"
    );

    // At least two golden-frame tests and one PTS/DTS contract test, using the
    // helpers as documented.
    let tests = read("rivulet-core/tests/m7_golden_frames.rs");
    let golden_tests = tests.matches("fn golden_frame_test").count();
    assert!(
        golden_tests >= 2,
        "the DoD requires at least two golden-frame tests, found {golden_tests}"
    );
    for needle in [
        "assert_matches",
        "pts_dts_helper_detects_a_tampered_timestamp",
        "TimestampViolationKind::Value",
        "check_constant_interval",
    ] {
        assert!(
            tests.contains(needle),
            "the PTS/DTS contract tests must use {needle}"
        );
    }
    // The integration test needs GStreamer, so the dev-dependency must stay.
    let manifest = read("rivulet-core/Cargo.toml");
    assert!(
        manifest.contains("[dev-dependencies]") && manifest.contains("gstreamer-app"),
        "the deterministic tests drive a real pipeline; the dev-dependency must remain"
    );

    // The spec must document the helpers with usage examples.
    let spec = read("docs/m7-automation.md");
    for fragment in [
        "GoldenFrame",
        "Timestamps",
        "SceneState",
        "m7_golden_frames.rs",
        "assert_matches",
    ] {
        assert!(
            spec.contains(fragment),
            "m7 spec must document the deterministic-test helpers: {fragment}"
        );
    }

    // W6 AC "the operation is covered by the deterministic-test helpers from
    // W2b" must be true in code, not only in the spec checkbox: the scene-item
    // determinism tests have to call the helper.
    let core = read("rivulet-core/src/source.rs");
    let clipboard_tests = core
        .split("// ── Scene-item copy/paste")
        .nth(1)
        .expect("scene-item copy/paste test block present");
    let helper_uses = clipboard_tests.matches("SceneState::new").count();
    assert!(
        helper_uses >= 2,
        "W6's determinism tests must use the W2b SceneState helper, found {helper_uses} uses"
    );
    assert!(
        clipboard_tests.contains("undo_paste_restores_pre_paste_state_exactly"),
        "the undo criterion must keep its own test"
    );
    assert!(
        clipboard_tests.contains("cross_scene_paste_keeps_source_scene_intact"),
        "the duplicate-semantics criterion must keep its own test"
    );
}

#[test]
fn m7_batch_render_surface_is_pinned() {
    // Issue #189 (M7 W3): batch rendering and the CI integration example. The
    // acceptance criteria are about behaviour, not just symbols, so pin the
    // properties that make them hold:
    //   * a still render of the same frame is byte-identical (no wall clock),
    //   * a batch keeps going after a broken config instead of aborting,
    //   * the summary is machine-readable and records per-job output paths,
    //   * CI runs the real binary end to end.
    let render = read("rivulet-core/src/render.rs");
    for needle in [
        "pub struct SceneRenderConfig",
        "pub struct CanvasConfig",
        "pub struct RenderLayerConfig",
        "pub enum RenderVideoTarget",
        "pub struct RenderVideoReport",
        "pub enum RenderError",
        "pub fn render_video",
        "pub fn frame_pts_ns",
        "pub fn write_frame_png",
        "pub fn dominant_source_kind",
        // The determinism guarantee has to be asserted in code, not claimed in
        // a comment.
        "rendering_the_same_frame_twice_is_byte_identical",
        // A live layer kind must downgrade the byte-reproducibility claim;
        // hard-coding Color would let a webcam render claim stability.
        "a_live_layer_kind_downgrades_the_reproducibility_claim",
    ] {
        assert!(
            render.contains(needle),
            "core render.rs must pin the W3 render surface: {needle}"
        );
    }

    let cli_render = read("rivulet-cli/src/render.rs");
    for needle in [
        "pub struct RenderArgs",
        "pub fn parse_render_args",
        "pub fn run_render",
        "pub struct BatchRenderSummary",
        "pub struct BatchRenderJob",
        "pub enum JobStatus",
        "pub fn render_batch",
        "pub fn load_scene_config",
        "pub const SCHEMA_VERSION: u32 = 1",
        "a_batch_run_reports_one_job_per_config_including_failures",
        "a_failing_encoder_is_reported_per_job",
        "the_summary_is_machine_readable",
    ] {
        assert!(
            cli_render.contains(needle),
            "cli render.rs must pin the W3 batch surface: {needle}"
        );
    }
    // A failing job must not abort the batch: the loop collects one job per
    // config and the summary decides the exit code.
    assert!(
        cli_render.contains("if configs.is_empty()") && cli_render.contains("render_one_batch_job"),
        "a batch must render one job per config"
    );

    // The subcommand has to be reachable, not just implemented.
    let cli_main = read("rivulet-cli/src/main.rs");
    for needle in ["Command::Render", "rivulet render --config", "render:"] {
        assert!(
            cli_main.contains(needle),
            "the CLI binary must expose the render subcommand: {needle}"
        );
    }
    let cli_lib = read("rivulet-cli/src/lib.rs");
    assert!(
        cli_lib.contains("pub mod render"),
        "the render module must be part of the rivulet_cli library surface"
    );

    // The CI integration example: the real binary, a batch over >=2 configs,
    // a byte comparison and a summary assertion.
    let script = read("scripts/ci-render-smoke.sh");
    for needle in [
        "cargo run --quiet --locked -p rivulet-cli",
        "--config-dir",
        "--json",
        "cmp -s",
        "schema_version",
        "ftyp",
    ] {
        assert!(
            script.contains(needle),
            "the W3 CI integration example must pin: {needle}"
        );
    }
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("name: Render Smoke") && ci.contains("scripts/ci-render-smoke.sh"),
        "the render smoke job must run on a clean runner"
    );

    // Two scene configs, or the ">=2 configs" criterion is untested.
    let fixtures = read("scripts/ci-render-smoke/card.toml");
    assert!(
        fixtures.contains("[canvas]"),
        "the render smoke fixtures must be real scene configs"
    );
    assert!(
        read("scripts/ci-render-smoke/split.toml").contains("[[layers]]"),
        "the batch criterion needs at least two configs"
    );

    // The spec has to record the surface and the checked criteria.
    let spec = read("docs/m7-automation.md");
    for fragment in [
        "SceneRenderConfig",
        "BatchRenderSummary",
        "ci-render-smoke.sh",
        "render_smoke",
    ] {
        assert!(
            spec.contains(fragment),
            "m7 spec must document the batch-render surface: {fragment}"
        );
    }
}

#[test]
fn scene_item_copy_paste_surface_is_pinned() {
    // Issue #192 (M7 W6): the scene-item copy/paste API is the OBS 32.2
    // frontend-parity item. Pin the full vertical slice — core clipboard
    // model, deterministic-paste API, paste-undo stack, GUI affordances and
    // the spec section — so the surface cannot silently erode.
    let core = read("rivulet-core/src/source.rs");
    for needle in [
        "pub struct SceneItemClipboard",
        "pub fn copy_scene_item",
        "pub fn paste_scene_item",
        "pub fn can_undo_paste",
        "pub fn undo_paste",
        "with_deterministic_ids",
        "paste_undo_stack",
    ] {
        assert!(
            core.contains(needle),
            "source.rs must pin the copy/paste surface: {needle}"
        );
    }

    let gui = read("rivulet-gui/src/app.rs");
    for needle in [
        "scene_item_clipboard",
        "fn copy_selected_composition_source",
        "fn paste_scene_item_clipboard",
        "composition_copy_ok",
        "composition_paste_ok",
        "composition_paste_empty",
        "AppView::Scenes",
    ] {
        assert!(
            gui.contains(needle),
            "app.rs must pin the copy/paste affordances: {needle}"
        );
    }

    // The copy/paste status keys are pinned in the shared feature-i18n
    // parity test at the end of this file.

    let spec = read("docs/m7-automation.md");
    assert!(
        spec.contains("Scene-item copy/paste API — issue"),
        "m7 spec must document the copy/paste workstream"
    );
}

#[test]
fn wasapi_device_capture_surface_is_pinned() {
    // Issue #229 (S8): WASAPI device capture is the device half of the audio
    // matrix — virtual mixer endpoints (e.g. SteelSeries GG/Sonar channels)
    // become selectable sources. Pin the full vertical slice — device-id
    // convention, enumeration/capture backend, GUI picker wiring and the
    // spec section — so the surface cannot silently erode.
    let core = read("rivulet-core/src/audio_source.rs");
    for needle in [
        "pub enum DeviceTarget",
        "wasapi-out:",
        "wasapi-in:",
        // Issue #231: the PipeWire sibling conventions ride on the same
        // DeviceTarget carrier.
        "pw-src:",
        "pw-mon:",
        // Issue #231: the macOS cpal convention rides the same carrier.
        "core-audio-in:",
        "pub fn device_target",
        "pub fn wasapi_device",
    ] {
        assert!(
            core.contains(needle),
            "audio_source.rs must pin the device-id convention: {needle}"
        );
    }

    let audio = read("rivulet-audio/src/device_capture.rs");
    for needle in [
        "pub fn list_audio_devices",
        "pub struct AudioDeviceCapture",
        "pub fn start_for_target",
        "AUDCLNT_STREAMFLAGS_LOOPBACK",
        "AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM",
    ] {
        assert!(
            audio.contains(needle),
            "device_capture.rs must pin the WASAPI backend: {needle}"
        );
    }

    let gui = read("rivulet-gui/src/app.rs");
    for needle in [
        "audio_mixer_new_source_device_id",
        "fn routed_device_targets",
        "fn sync_device_audio_captures",
        "fn drain_device_audio_frames",
        "fn refresh_audio_devices_live",
        "fn audio_devices_refresh_due",
    ] {
        assert!(
            gui.contains(needle),
            "app.rs must pin the device-picker wiring: {needle}"
        );
    }

    // Issue #231: the Linux device picker/capture lifecycle must stay
    // un-gated — same wiring on `cfg(any(windows, linux))` as the per-app
    // path, and the tick must drive the device lifecycle on Linux too.
    let pw = read("rivulet-audio/src/device_capture_pw.rs");
    for needle in [
        "pub fn list_audio_devices",
        "pub struct AudioDeviceCapture",
        "pub fn start_for_target",
        "TARGET_OBJECT",
        "STREAM_CAPTURE_SINK",
        // Enumeration classification (daemon-free CI coverage).
        "Stream/Input/Audio",
        "Audio/Sink",
        "fn is_source_media_class",
        "fn is_sink_media_class",
        "fn node_display_label",
        "fn default_name_from_metadata",
        "default.audio.sink",
        "default.audio.source",
        // Fixed 48 kHz stereo f32 — the engine's routed appsrc caps.
        "PW_CAPTURE_RATE",
        // Ordered teardown: listener dropped before disconnect.
        "stream.disconnect()",
    ] {
        assert!(
            pw.contains(needle),
            "PipeWire device backend must pin {needle}"
        );
    }
    let audio_lib = read("rivulet-audio/src/lib.rs");
    for required in [
        "#[cfg(target_os = \"linux\")]",
        "pub mod device_capture_pw",
        "pub use device_capture_pw::{list_audio_devices, AudioDeviceCapture, AudioDeviceInfo}",
    ] {
        assert!(
            audio_lib.contains(required),
            "rivulet-audio lib.rs must pin {required}"
        );
    }

    // Issue #231 (macOS slice): the Core Audio device backend must stay
    // pinned — enumeration shape, cpal capture surface, and the honest
    // OutputDevice semantics (no silent silence).
    let mac = read("rivulet-audio/src/device_capture_macos.rs");
    for needle in [
        "pub fn list_audio_devices",
        "pub struct AudioDeviceCapture",
        "pub fn start_for_target",
        "LOOPBACK_DEVICE_KEYWORDS",
        "fn is_loopback_device_name",
        "pub fn picker_sort_rank",
        "pub fn output_loopback_unavailable_error",
        "build_input_stream",
        ".play()",
        // Fixed 48 kHz stereo f32 — the engine's routed appsrc caps.
        "MACOS_CAPTURE_RATE",
        "dsp_resample",
    ] {
        assert!(
            mac.contains(needle),
            "Core Audio device backend must pin {needle}"
        );
    }
    for required in [
        "#[cfg(target_os = \"macos\")]",
        "pub mod device_capture_macos",
        "pub use device_capture_macos::{list_audio_devices, AudioDeviceCapture, AudioDeviceInfo}",
    ] {
        assert!(
            audio_lib.contains(required),
            "rivulet-audio lib.rs must pin {required}"
        );
    }

    // The device-picker and loopback-hint keys are pinned in the shared
    // feature-i18n parity test at the end of this file.

    let spec = read("docs/m6-audio-routing.md");
    assert!(
        spec.contains("WASAPI device capture — issue"),
        "m6 spec must document the device-capture workstream"
    );
    assert!(
        spec.contains("PipeWire device capture — issue"),
        "m6 spec must document the Linux device-capture parity"
    );
}

#[test]
fn launcher_game_detection_surface_is_pinned() {
    // Issue #239 (all slices): launcher-based game identification must stay
    // local-only (registry + manifest files, no transport, no process
    // memory) and fixture-testable without any launcher installed. The
    // parsers are pure, so a CI machine with no Steam, Epic, GOG, Origin or
    // Battle.net still exercises every launcher path.
    //
    // Epic/GOG/Origin/Battle.net stay Windows-gated; Steam additionally
    // resolves through the XDG base directories off Windows (the Linux
    // slice), which the needles below pin together with the privacy ceiling
    // that goes with it.
    let detection = read("rivulet-core/src/game_detection.rs");
    for needle in [
        "pub struct GameIdentity",
        "pub fn device_id",
        "game:{}:{}",
        "pub enum LauncherKind",
        "pub enum Score",
        "pub struct RunningGameCandidate",
        "pub fn parse_vdf_key_value",
        "pub fn parse_appmanifest",
        "pub fn parse_libraryfolders",
        "pub fn list_installed_games",
        "pub fn detect_running_game",
        "state_flags.map(|flags| flags & 4 == 0)",
        // Slices 2-4: every launcher reader, the pure parsers behind them,
        // and the ranking that gives launchers without a running signal a
        // Medium score via foreground-window matching.
        "pub struct RegistryGameEntry",
        "pub fn parse_epic_manifest",
        "pub fn list_epic_games_in",
        "pub fn gog_games_from_entries",
        "pub fn parse_origin_mfst",
        "pub fn list_origin_games_in",
        "pub fn battlenet_games_from_entries",
        "pub fn rank_candidates",
        "pub fn window_matches_game",
        "fn deduplicate_by_device_id",
        // The Steam install-directory scan. Steam was the one launcher whose
        // `executables` list stayed empty forever, because its manifest has
        // no `LaunchExecutable` field -- so Steam games could never reach
        // Score::Medium through foreground matching.
        "pub fn scan_steam_executables",
        "pub fn enrich_executables",
        "pub fn rescan_steam_executables",
        "pub fn clear_steam_executable_cache",
        "STEAM_EXECUTABLE_CACHE",
        "MAX_EXECUTABLES_PER_GAME",
        "MAX_SUBDIRS_PER_GAME",
        // Bounded work: the scan must stay capped and must not run on the
        // catalog build path, which is on the GUI thread.
        "const MAX_EXECUTABLES_PER_GAME: usize = 32",
        "is_executable_file",
        "eq_ignore_ascii_case(\"exe\")",
        "LauncherKind::BattleNet",
        "LauncherKind::EaApp",
        "pub fn all()",
        "pub fn xdg_data_home",
        "fn xdg_data_dir",
        "pub fn steam_roots",
        "std::env::var_os(\"XDG_DATA_HOME\")",
        ".join(\".local/share\")",
        ".join(\".steam\")",
        ".join(\".var\")",
        ".join(\"com.valvesoftware.Steam\")",
        "data_home.join(\"Steam\")",
        "dirs::home_dir()",
        // Windows gating: the registry readers must not compile elsewhere.
        "cfg(target_os = \"windows\")",
        // Privacy invariants: only local sources.
        "HKEY_CURRENT_USER",
        "HKEY_LOCAL_MACHINE",
    ] {
        assert!(
            detection.contains(needle),
            "game_detection.rs must pin {needle}"
        );
    }
    // The non-Windows Steam root must delegate to the portable, unit-tested
    // probes instead of open-coding paths: that is what makes the Linux
    // layout verifiable from a Windows dev box and in CI. Slice the function
    // body out and reject hardcoded path literals inside it.
    // Normalise first: a Windows CI checkout has CRLF, so a multi-line
    // needle would miss there while passing locally.
    let detection_lf = detection.replace("\r\n", "\n");
    let glue_at = detection_lf
        .find("fn steam_root() -> Option<PathBuf> {\n    steam_roots(")
        .expect("the non-Windows steam_root must delegate to steam_roots");
    let glue_end = detection_lf[glue_at..]
        .find("\n}\n")
        .map(|offset| glue_at + offset + 3)
        .expect("steam_root must end");
    let glue = &detection_lf[glue_at..glue_end];
    assert!(
        glue.contains("steam_roots(") && glue.contains("xdg_data_home()"),
        "the non-Windows steam_root must go through steam_roots/xdg_data_home"
    );
    assert!(
        !glue.contains('"'),
        "the non-Windows steam_root must not hardcode platform paths: {glue}"
    );

    // No transport in the detection module (local reads only).
    for banned in [
        "ureq",
        "reqwest",
        "http://",
        "https://",
        "ReadProcessMemory",
        // The Linux slice reaches Score::Medium and must stay there: reading
        // another process' startup environment is the route issue #239 rules
        // out. The banned literals are the procfs entry points such an
        // implementation would need, so the module stays at Medium.
        "/proc",
        "/environ",
        "/cmdline",
    ] {
        assert!(
            !detection.contains(banned),
            "game_detection.rs must stay transport-free (found {banned})"
        );
    }

    let lib = read("rivulet-core/src/lib.rs");
    for required in [
        "pub mod game_detection",
        "pub use game_detection::{",
        "GameIdentity, LauncherKind, RunningGameCandidate",
    ] {
        assert!(
            lib.contains(required),
            "rivulet-core lib.rs must pin {required}"
        );
    }

    let cargo = read("rivulet-core/Cargo.toml");
    assert!(
        cargo.contains("[target.'cfg(target_os = \"windows\")'.dependencies]")
            && cargo.contains("winreg"),
        "winreg must stay a Windows-only dependency"
    );

    // Every launcher's local source must stay a documented registry key or
    // manifest path. A storefront API call would show up here as a bare
    // path/URL, so pin the sources we intend to read.
    for source in [
        // Each registry-backed launcher must actually be enumerated, not
        // merely mentioned in a doc comment.
        "gog_games_from_entries(&registry_game_entries(",
        "battlenet_games_from_entries(&registry_game_entries(",
        "r\"SOFTWARE\\WOW6432Node\\GOG.com\\Games\"",
        "r\"SOFTWARE\\WOW6432Node\\Blizzard Entertainment\"",
        "r\"SOFTWARE\\WOW6432Node\\Epic Games\\EpicGamesLauncher\"",
        "AppDataPath",
        // Assembled with Path::join, so the segments appear literally while
        // the joined path does not.
        "\"Origin\"",
        "\"EA Desktop\"",
        "\"LocalContent\"",
        "ProgramData",
    ] {
        assert!(
            detection.contains(source),
            "game_detection.rs must read {source} locally"
        );
    }

    // Laziness is the point: `list_installed_games` runs on the GUI thread
    // when the picker opens, so building the catalog must not walk install
    // trees. Measured cost of the eager variant was 3.3 s for a 120-game
    // library, so the scan has to stay behind `detect_running_game`.
    // Laziness is the point, and the *reader* is where it is decided --
    // `list_installed_games()` delegates to `steam_installed_games()`, which
    // delegates to `list_installed_games_in_library`. Checking a slice
    // between the two public entry points would miss the reader itself,
    // because it is defined earlier in the file, so slice its body out.
    let reader_at = detection
        .find("pub fn list_installed_games_in_library")
        .expect("the Steam library reader must exist");
    let reader_end = detection[reader_at + 1..]
        .find("\npub fn ")
        .map(|offset| reader_at + 1 + offset)
        .expect("the Steam library reader must end before the next public fn");
    let reader = &detection[reader_at..reader_end];
    assert!(
        !reader.contains("steam_executables("),
        "the Steam library reader must not scan install directories; the scan is lazy"
    );
    assert!(
        reader.contains("join(\"common\")"),
        "the Steam library reader must still resolve installdir against steamapps/common"
    );

    // And the scan must be reachable from the detection entry point.
    let detect_at = detection
        .find("pub fn detect_running_game()")
        .expect("detect_running_game must exist");
    assert!(
        detection[detect_at..].contains("enrich_executables(&mut"),
        "detect_running_game must run the lazy executable pass"
    );

    let gui = read("rivulet-gui/src/app.rs");
    for needle in [
        "fn refresh_installed_games",
        "list_installed_games()",
        "detect_running_game()",
        "game_detection_running_marker",
        // The picker groups by launcher and keeps a heuristic fallback
        // header, so the user can see which store a game came from.
        "enum SceneDeviceGroup",
        "struct SceneDeviceEntry",
        "fn scene_device_group_label",
        "SceneDeviceGroup::OtherWindows",
        "rivulet_core::LauncherKind::all()",
        "game_detection_group_steam",
        "game_detection_group_epic",
        "game_detection_group_gog",
        "game_detection_group_origin",
        "game_detection_group_eaapp",
        "game_detection_group_battlenet",
        "game_detection_group_other_windows",
    ] {
        assert!(gui.contains(needle), "GUI must pin {needle}");
    }

    // Heuristic windows are not a launcher and must keep the pre-#239
    // device id: adding a launcher segment would silently re-id every
    // already-persisted scene source, because a raw window's id is the only
    // stable key it has.
    assert!(
        detection.contains("LauncherKind::Heuristic => format!(\"game:{}\", self.game_id)"),
        "heuristic windows must keep the game:<window-id> device id"
    );

    // The running-game marker key is pinned in the shared feature-i18n
    // parity test at the end of this file.

    let docs = read("docs/game-detection.md");
    for fragment in [
        "local reads only",
        "game:steam:",
        "Launcher matrix",
        // Every launcher is now documented as shipped, not planned.
        "Epic Games Store",
        "GOG",
        "Origin",
        "Battle.net",
        "game:gog:",
        "game:epic:",
        "game:battlenet:",
    ] {
        assert!(
            docs.contains(fragment),
            "game-detection doc must pin {fragment}"
        );
    }
}

/// Consolidates the two per-track-model pins (issue #231 phase 3, was
/// track_model_container_remux_parity_is_pinned and
/// track_model_gui_surface_is_pinned): the crash-safe remux parity plus the
/// tracks-panel GUI surface.
#[test]
fn track_model_surface_is_pinned() {
    // Issue #242 (slice 3): every container's track-model recording must
    // survive the crash-safe remux with all its audio tracks, and the remux
    // must not re-encode. The engine TS gate (PMT completeness) and the
    // remux pad-claim strategy are the load-bearing invariants.
    let lib = read("rivulet-core/src/lib.rs");
    for needle in [
        "fn install_ts_pmt_alignment",
        "const MPEGTS_PID_BASE: usize = 0x100 + 1",
    ] {
        assert!(
            lib.contains(needle),
            "engine TS-PMT alignment surface must pin {needle}"
        );
    }

    let container = read("rivulet-core/src/container.rs");
    for needle in [
        "fn remux_to_mp4",
        "funnel",
        "request_pad_simple",
        "fn attach_pad",
        "first_wave_pads",
        "aacparse",
        "h264parse",
    ] {
        assert!(
            container.contains(needle),
            "container remux surface must pin {needle}"
        );
    }
    // The PMT/PID collision rationale must stay documented.
    assert!(
        lib.contains("0x100 itself stays free"),
        "the TS PID base rationale must stay documented"
    );

    // Issue #242 (slice 4): the OBS-style per-track model ships its GUI
    // surface — tracks panel (enable/gain/mute/send), per-source membership
    // toggles, the dedicated `audio_tracks_v1` persistence key with a
    // corrupt-payload fallback, and the i18n keys. Renames or removals must
    // fail CI, not drift silently.
    let gui = read("rivulet-gui/src/app.rs");
    for needle in [
        "fn draw_audio_tracks_panel",
        "fn uses_track_model",
        "fn mark_audio_tracks_dirty",
        "audio_track_needs_sync",
        "AUDIO_TRACKS_STORAGE_KEY",
        "set_audio_source_track_members",
        "set_audio_track_config",
        "engine.audio_track_config()",
        // The restore path must not trust unparseable payloads.
        "audio_tracks_v1 could not be parsed; using defaults",
    ] {
        assert!(
            gui.contains(needle),
            "track-model GUI surface must pin {needle}"
        );
    }

    // Persistence: the save path writes the versioned JSON next to the main
    // app blob, and the sanitized config is what gets stored.
    let core = read("rivulet-core/src/audio_source.rs");
    for needle in [
        "pub fn sanitized(mut self) -> Self",
        "pub fn to_json(&self)",
        "pub fn from_json(json: &str)",
    ] {
        assert!(
            core.contains(needle),
            "audio track config surface must pin {needle}"
        );
    }

    // The tracks-panel i18n keys are pinned in the shared feature-i18n
    // parity test at the end of this file.

    // Docs: the tracks-panel section and the storage-key split are
    // documented, and the quality gate records the persistence round trip.
    let doc = read("docs/m6-audio-routing.md");
    for needle in ["### Per-track buses (issue #242)", "audio_tracks_v1"] {
        assert!(doc.contains(needle), "m6 audio doc must pin {needle}");
    }
}

#[test]
fn team_readiness_surface_is_pinned() {
    // Issue #242 team-readiness: CODEOWNERS routes critical paths, the
    // staged review model (solo now, >= 1 approval after the runbook flip)
    // is documented in three places, and the ruleset guard understands
    // both modes. Renames or removals must fail CI, not drift silently.
    let owners = read(".github/CODEOWNERS");
    for needle in [
        "/rivulet-core/src/container.rs",
        "/rivulet-gui/src/app.rs",
        "/.github/workflows/release.yml",
        "/scripts/check-develop-ruleset.py",
        "/rivulet-core/tests/ci_pinning.rs",
        "/docs/team-onboarding-runbook.md",
        "docs/team-onboarding-runbook.md step 2",
    ] {
        assert!(owners.contains(needle), "CODEOWNERS must pin {needle}");
    }

    let contributing = read("CONTRIBUTING.md");
    for needle in [
        "Human review is a staged flip, not a settings change",
        "docs/team-onboarding-runbook.md",
        "docs/clean-desk.md",
    ] {
        assert!(
            contributing.contains(needle),
            "CONTRIBUTING.md must pin the staged review model: {needle}"
        );
    }

    let security = read("docs/security.md");
    assert!(
        security.contains("team-onboarding-runbook.md") && security.contains("--team-mode"),
        "docs/security.md must document the staged review flip"
    );

    // The runbook itself: the flip is step-ordered, verifies with the
    // guard, and never suggests a bypass actor.
    let runbook = read("docs/team-onboarding-runbook.md");
    for needle in [
        "required_approving_review_count: 1",
        "--team-mode",
        "never a ruleset\n      bypass actor",
    ] {
        assert!(
            runbook.contains(needle),
            "onboarding runbook must pin {needle}"
        );
    }

    // Clean desk: account hygiene is the documented backdoor defense.
    let clean_desk = read("docs/clean-desk.md");
    for needle in ["Personal access tokens", "team-onboarding-runbook.md"] {
        assert!(
            clean_desk.contains(needle),
            "clean-desk doc must pin {needle}"
        );
    }
}

/// Union of every feature-surface i18n key that used to be asserted inline in
/// the individual pinning tests above (issue #231 phase 3). EN and DE are one
/// `("key", ...) => ...` entry each, so every key must occur exactly twice —
/// or at least twice when a key is also produced by non-literal code (the
/// pre-merge inline checks used `>= 2` for exactly those keys).
#[test]
fn feature_i18n_keys_exist_in_both_locales() {
    let i18n = read("rivulet-core/src/i18n.rs");

    // (key, minimum count). 2 means exactly-two unless listed with 3/4 below;
    // for clarity the exact-two keys are split out further down.
    // The chat_title values themselves are pinned verbatim below the table.
    let exactly_two: &[&str] = &[
        // m5 alerts ingest (raid direction + kinds + receivers).
        "alert_raid_direction_out",
        "alert_raid_direction_in",
        "alert_raid_direction_both",
        "alert_kind_follow",
        "alert_receiver_enable",
        "alert_eventsub_enable",
        // m5 alert overlay import.
        "alert_import",
        "alert_token",
        "alert_overlay_title",
        // m6 audio routing: engine/gui + phase 3 (WASAPI per-app).
        "audio_source_add",
        "audio_source_remove",
        "audio_source_name",
        "audio_source_mute",
        "audio_routing_record",
        "audio_routing_stream",
        "audio_routing_hint",
        "audio_routing_inline",
        "audio_routing_sources",
        "audio_routing_legacy_active",
        "audio_filter_per_source",
        "audio_source_pick_process",
        "audio_source_refresh_processes",
        "audio_source_no_process_selected",
        "audio_source_pid_required",
        "audio_app_capture_failed",
        // m6 remote companion settings.
        "remote_companion_section",
        "remote_companion_lan_requires_password",
        // m6 audio track model (tracks panel).
        "audio_tracks_panel_title",
        "audio_tracks_hint",
        "audio_tracks_track",
        "audio_tracks_enabled",
        "audio_tracks_gain",
        "audio_tracks_send",
        "audio_tracks_send_hint",
        "audio_tracks_members",
        "audio_tracks_membership_hint",
        // Discord presence (error state, payload warnings, reconnect,
        // client-id errors, connection states, tooltips).
        "presence_error",
        "discord_payload_error_field_too_long",
        "discord_payload_error_asset_key",
        "discord_reconnect",
        "discord_client_id_error_not_numeric",
        "discord_client_id_error_length",
        "discord_conn_off",
        "discord_conn_connecting",
        "discord_conn_connected",
        "presence_tooltip_ready",
        "presence_tooltip_recording",
        "presence_tooltip_streaming",
        "presence_tooltip_recording_streaming",
        "presence_tooltip_paused",
        "presence_tooltip_error",
        // MIDI mapping.
        "midi_section",
        "midi_learn",
        "midi_presets",
        // NDI output.
        "ndi_section",
        "ndi_plugin_missing",
        // Chat dock: kick/youtube notes, shared-chat tooltip, stream-info
        // editor, restream, autoclip, rate-limit budget, replies/phone.
        "chat_note_kick",
        "chat_note_youtube",
        "chat_channel_hint_kick",
        "chat_channel_hint_youtube",
        "chat_info_apply_all",
        "chat_info_updated",
        "chat_info_scope_all",
        "chat_info_apply_platform",
        "restream_section",
        "restream_add_target",
        "restream_target_key",
        "autoclip_section",
        "autoclip_enabled",
        "autoclip_spike_threshold",
        "chat_rate_budget",
        "chat_rate_limited",
        "chat_rate_window",
        "chat_reply_to",
        "chat_phone_verification",
        // Plugin settings/review dialog.
        "plugins_section",
        "plugins_review",
        "plugins_enable_blocked_hint",
        "plugins_dialog_title",
        "plugins_dialog_sensitive",
        "plugins_dialog_done",
        // Scene item copy/paste.
        "composition_copy_ok",
        // WASAPI device capture picker.
        "audio_source_pick_device",
        "audio_source_output_device_loopback_hint",
        // Launcher game detection.
        "game_detection_running_marker",
        "game_detection_group_steam",
        "game_detection_group_epic",
        "game_detection_group_gog",
        "game_detection_group_origin",
        "game_detection_group_eaapp",
        "game_detection_group_battlenet",
        "game_detection_group_other_windows",
    ];
    for key in exactly_two {
        let needle = format!("(\"{key}\",");
        assert_eq!(
            i18n.matches(&needle).count(),
            2,
            "i18n key {key} must exist exactly once in EN and once in DE"
        );
    }

    // The twitch chat title carries a literal translation; pin the values
    // themselves so a silent rewording fails CI.
    assert!(
        i18n.contains("(\"chat_title\", \"Chat dock\")")
            && i18n.contains("(\"chat_title\", \"Chat-Dock\")"),
        "the chat view must be localized in DE and EN"
    );

    // Array-form keys (not `("key", ...)` rows): they must simply occur in
    // both locale tables, so `>= 2` occurrences are the honest check.
    let at_least_two: &[&str] = &["chat_shared_chat_source_tooltip"];
    for key in at_least_two {
        assert!(
            i18n.matches(key).count() >= 2,
            "{key} must exist in both locale tables"
        );
    }
}

#[test]
fn retry_backoff_is_clamped_before_the_ceiling_is_derived() {
    // `RetryPolicy::new` used to derive `max_backoff` from the *unclamped*
    // `initial_backoff`, so a zero ceiling survived and every `backoff()` was
    // clamped to zero — the supervisor then retried a dead sink in a tight
    // loop with no delay. The floor must be established first, and `backoff`
    // must never report a zero delay for degenerate attempt numbers.
    let reconnect = read("rivulet-core/src/reconnect.rs");
    assert!(
        reconnect.contains("const MIN_BACKOFF: Duration = Duration::from_millis(100);"),
        "reconnect.rs must define the MIN_BACKOFF floor"
    );
    assert!(
        reconnect.contains("let initial_backoff = initial_backoff.max(MIN_BACKOFF);"),
        "RetryPolicy::new must clamp initial_backoff into a local first"
    );
    assert!(
        !reconnect.contains("initial_backoff: initial_backoff.max(MIN_BACKOFF),"),
        "RetryPolicy::new must not clamp inline: the ceiling is derived from the same value"
    );
    // Single-line needles only: the sources use CRLF, so a multi-line needle
    // would silently never match.
    assert!(
        reconnect.contains("            .max(MIN_BACKOFF)"),
        "backoff() must chain a MIN_BACKOFF floor after clamping to the ceiling"
    );
}

#[test]
fn recording_filename_patterns_cannot_panic_or_escape_their_directory() {
    // `FileNamePattern` derives Deserialize without re-running `new()`s
    // validation, so a settings file can carry a pattern `new()` would have
    // rejected. `render` used to `.expect()` a closing brace and an unknown
    // token (panic on record start) and pushed literal text verbatim (a
    // `../../` pattern wrote outside the recording directory).
    let fm = read("rivulet-core/src/file_management.rs");
    let render = fm
        .split("pub fn render(")
        .nth(1)
        .and_then(|rest| rest.split("\n    }").next())
        .expect("FileNamePattern::render must exist");
    assert!(
        !render.contains(".expect(") && !render.contains("panic!("),
        "render must stay total: it may not panic on an unvalidated pattern"
    );
    assert!(
        render.contains("let Some(close) = after_open.find('}') else {"),
        "render must handle an unterminated placeholder instead of expecting a brace"
    );
    assert!(
        render
            .contains("Some(PatternToken::Name) => out.push_str(&sanitize_component(&vals.name)),")
            && render.contains("None => {"),
        "render must keep unknown placeholders literal rather than unwrapping the token"
    );
    assert!(
        render.contains("out.push_str(&sanitize_literal(&rest[..open]));")
            && render.contains("out.push_str(&sanitize_literal(rest));"),
        "literal pattern text must be sanitized before it reaches the output path"
    );
    assert!(
        fm.contains("fn sanitize_literal(s: &str) -> String {"),
        "file_management.rs must keep the literal-text sanitizer"
    );
    let sanitizer = fm
        .split("fn sanitize_literal(s: &str) -> String {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("sanitize_literal must exist");
    assert!(
        sanitizer.contains("if run == 1"),
        "sanitize_literal must collapse dot runs so `..` cannot survive"
    );
}

#[test]
fn every_write_scoped_workflow_is_documented_in_security_docs() {
    // Alert #85 (TokenPermissionsID, high) stayed open while CI stayed green.
    // The lesson is not "no write scopes" - the `promote` job genuinely has to
    // move the weekly-latest tag - but that every deliberate write scope is
    // accounted for in docs/security.md. A new workflow that grants write
    // access therefore needs a documented justification, which is the thing
    // that was missing for #85.
    let docs = read("docs/security.md");
    let mut undocumented: Vec<String> = Vec::new();
    for name in workflow_files() {
        let text = read(&format!(".github/workflows/{name}"));
        // Comment lines are excluded: the workflows explain the rule in prose,
        // and a comment must never count as a declaration.
        let grants_write = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .any(|line| {
                [
                    "contents: write",
                    "pull-requests: write",
                    "security-events: write",
                ]
                .iter()
                .any(|scope| line.contains(scope))
            });
        if grants_write && !docs.contains(&name) {
            undocumented.push(name);
        }
    }
    assert!(
        undocumented.is_empty(),
        "workflows granting write scopes must be justified in docs/security.md: {undocumented:?}"
    );
}

#[test]
fn every_workflow_file_is_covered_by_the_pinning_guard() {
    // The pinning guard only checks the files it knows about. A workflow added
    // later would otherwise be pinned by nobody: five workflows
    // (fuzz-deep, obs-upstream, pat-expiry-guard, weekly-promotion,
    // wiki-translations) sat outside the list until this guard was added.
    let on_disk = workflow_files();
    let mut unlisted: Vec<String> = on_disk
        .iter()
        .filter(|name| !WORKFLOWS.contains(&name.as_str()))
        .cloned()
        .collect();
    unlisted.sort();
    assert!(
        unlisted.is_empty(),
        "these workflows are not pinning-guarded - add them to WORKFLOWS: {unlisted:?}"
    );
    // ...and the other direction: a listed file that no longer exists.
    let mut stale: Vec<String> = WORKFLOWS
        .iter()
        .filter(|name| !on_disk.iter().any(|f| f == *name))
        .map(|name| name.to_string())
        .collect();
    stale.sort();
    assert!(
        stale.is_empty(),
        "WORKFLOWS lists workflows that do not exist: {stale:?}"
    );
}

#[test]
fn open_code_scanning_alerts_are_triaged_in_ci() {
    // Alert #85 stayed open for days because every guard in this file is
    // static: nothing ever asked the alerts API what GitHub had open. The
    // Security workflow must therefore run the triage script, with the scope
    // that makes the call possible.
    let security = read(".github/workflows/security.yml");
    assert!(
        security.contains("scripts/check-code-scanning-alerts.py"),
        "security.yml must run the code-scanning alert triage script"
    );
    assert!(
        security.contains("security-events: read"),
        "the triage job needs security-events: read to list code-scanning alerts"
    );
    assert!(
        security.contains("continue-on-error: ${{ github.event_name == 'pull_request' }}"),
        "the triage step must stay non-blocking on pull requests (a PR that fixes \
         an alert always sees the base branch's alerts re-reported by CodeQL)"
    );
    assert!(
        security.contains("- name: Require security checks to pass"),
        "the triage step must not replace the existing security gate"
    );
}

#[test]
fn release_manifest_generation_and_post_publish_verification_are_pinned() {
    // Issue #190 (M7 W4): reproducible distribution inputs. Two halves that
    // used to be missing or duplicated:
    //
    // 1. ONE implementation of the SHA256SUMS manifest. The inline
    //    `find | sort | xargs sha256sum` pipeline was copy-pasted into ci.yml
    //    and release.yml, where the two copies could drift and neither could
    //    be tested.
    // 2. A post-publish verification job, which did not exist at all:
    //    re-download what a user would actually fetch and verify it.
    //
    // Normalise line endings before any multi-line slice: a Windows CI
    // checkout is CRLF, so a `\n`-based needle would miss there while passing
    // locally.
    let ci = read(".github/workflows/ci.yml").replace("\r\n", "\n");
    let release = read(".github/workflows/release.yml").replace("\r\n", "\n");
    let script = read("scripts/release-manifest.py").replace("\r\n", "\n");

    for (name, workflow) in [("ci.yml", &ci), ("release.yml", &release)] {
        assert!(
            workflow.contains("python3 scripts/release-manifest.py generate --dir release-assets"),
            "{name} must generate the manifest through the tested script"
        );
        assert!(
            !workflow.contains("xargs -0 -r sha256sum"),
            "{name} must not reintroduce the inline find|sha256sum pipeline"
        );
        assert!(
            !workflow.contains("SHA256SUMS.tmp"),
            "{name} must not reintroduce the temp-file manifest pipeline"
        );
    }

    // Post-publish verification: download the published assets, verify them,
    // and report the inventory. Both channels, because both publish.
    for (name, workflow) in [("ci.yml", &ci), ("release.yml", &release)] {
        assert!(
            workflow.contains("verify_release:"),
            "{name} must have a post-publish verification job (#190)"
        );
        assert!(
            workflow.contains("gh release download"),
            "{name} verification must re-download the published release"
        );
        assert!(
            workflow.contains("python3 scripts/release-manifest.py verify --dir published"),
            "{name} verification must check the published assets against SHA256SUMS"
        );
        // Verification must run against the release, not the staging folder
        // the release job hashed -- otherwise it proves nothing.
        assert!(
            workflow.contains("--dir published"),
            "{name} verification must operate on the downloaded release"
        );
    }
    assert!(
        release.contains("needs: [check, version, github_release]"),
        "the alpha verification job must run after the release is published"
    );
    assert!(
        ci.contains("needs: github_release"),
        "the tag-path verification job must run after the release is published"
    );

    // Signature checking is honest about its scope: signing is secret-gated,
    // so an unsigned release must report that instead of failing, while a
    // signature whose artifact is missing must fail.
    for (name, workflow) in [("ci.yml", &ci), ("release.yml", &release)] {
        assert!(
            workflow.contains("published/*.asc"),
            "{name} must check detached signatures where they exist"
        );
        assert!(
            workflow.contains("signing secrets are not configured"),
            "{name} must document the unsigned-channel deviation"
        );
    }

    // The manifest's exclusion set must equal the non-artifact assets the
    // release steps attach by path. `gh release download` fetches *every*
    // release asset into the verification directory, so an asset attached
    // outside `release-assets/` but missing from DEFAULT_EXCLUDES turns every
    // release into a false "present but not listed" failure. This is the one
    // place the two lists can drift apart, so pin their equality rather than
    // a hand-copied list of names.
    let excluded: Vec<&str> = script
        .split("DEFAULT_EXCLUDES = (")
        .nth(1)
        .and_then(|block| block.split(')').next())
        .map(|block| {
            block
                .lines()
                .filter_map(|line| {
                    let name = line.trim().trim_end_matches(',').trim_matches('"');
                    (!name.is_empty() && name != "MANIFEST_NAME").then_some(name)
                })
                .collect()
        })
        .unwrap_or_default();
    assert!(
        !excluded.is_empty(),
        "DEFAULT_EXCLUDES must be a readable tuple of asset names"
    );
    for (name, workflow) in [("ci.yml", &ci), ("release.yml", &release)] {
        // Scan *every* `files: |` block: upload-artifact steps use the same key,
        // so taking the first occurrence would read a step that attaches no
        // documentation assets at all.
        let mut attached: Vec<String> = Vec::new();
        for block in workflow.split("files: |").skip(1) {
            for line in block.lines() {
                // The block starts right after the `|` and therefore begins with
                // an empty line; skipping it avoids breaking out immediately.
                if line.trim().is_empty() {
                    continue;
                }
                if !line.starts_with("  ") {
                    break;
                }
                if line.trim_start().starts_with("docs/") {
                    let asset = line
                        .trim()
                        .rsplit('/')
                        .next()
                        .unwrap_or_default()
                        .to_string();
                    if !attached.contains(&asset) {
                        attached.push(asset);
                    }
                }
            }
        }
        assert!(
            !attached.is_empty(),
            "{name} must still attach its documentation assets"
        );
        for asset in &attached {
            assert!(
                excluded.contains(&asset.as_str()),
                "{name} attaches {asset} outside release-assets/, so the manifest tool must \
                 exclude it or post-publish verification fails on every release"
            );
        }
        assert_eq!(
            attached.len(),
            excluded.len(),
            "{name} attaches {} assets outside release-assets/ but the manifest excludes \
             {excluded:?} - the lists must match exactly",
            attached.len(),
        );
    }

    // The script's guarantees, pinned in code rather than in prose.
    for needle in [
        "MANIFEST_NAME = \"SHA256SUMS\"",
        "def render(",
        "def parse(",
        "def verify(",
        // Both directions, not just "does it still hash to the same value".
        "listed but missing:",
        "digest mismatch:",
        "present but not listed:",
        "manifest is empty",
        "not a sha256sum entry",
        // Determinism and the updater-compatible line shape.
        "return sorted(found)",
        "{digest}  {name}",
        "newline=\"\\n\"",
    ] {
        assert!(
            script.contains(needle),
            "scripts/release-manifest.py must pin {needle}"
        );
    }

    // The self-test is the regression net and must run in the lints job on
    // every push, not first on a published release.
    assert!(
        script.contains("--self-test"),
        "the manifest script must ship a self-test"
    );
    assert!(
        ci.contains("python3 scripts/release-manifest.py --self-test"),
        "the manifest self-test must run in the lints job"
    );

    // The updater's contract must not drift away from what we publish.
    let updater = read("rivulet-updater/src/lib.rs").replace("\r\n", "\n");
    assert!(
        updater.contains("pub const CHECKSUMS_ASSET_NAME: &str = \"SHA256SUMS\""),
        "the updater must keep consuming the manifest this workflow writes"
    );
}

#[test]
fn the_previous_crash_upload_is_a_seam_that_ships_empty() {
    // What this guards against is the quiet, one-sided change: a public
    // `CrashReportSink` trait is exactly the kind of API that later grows a
    // default implementation plus an endpoint, and then the menu item that
    // says "nothing is transmitted" quietly stops being true. So the trait
    // must stay public and empty: no transport in the module that owns the
    // data, no sink wired in the shipping application, and no token anywhere
    // near the crash path.
    let core = read("rivulet-core/src/crash_record.rs");
    for marker in [
        "pub trait CrashReportSink",
        "pub fn install_panic_hook",
        "pub fn read_latest",
        "pub fn read_all",
        "pub fn write_record",
        "pub fn clear(",
        "pub fn fingerprint",
        "pub fn as_log_block",
        "MAX_CRASH_RECORDS",
        // The bounded-disk promise is the one that protects a user in a
        // crash loop, so it has to stay a named, tested constant.
        "pub const MAX_CRASH_RECORDS: usize = 5;",
    ] {
        assert!(core.contains(marker), "crash_record.rs must carry {marker}");
    }
    for forbidden in [
        "ureq",
        "reqwest",
        "TcpStream",
        "http://",
        "api.github.com",
        "obsproject",
        "0x0.st",
        "paste.",
        "GITHUB_TOKEN",
        "github_token",
        "access_token",
        "bearer",
    ] {
        assert!(
            !core.contains(forbidden),
            "crash_record.rs must not reference {forbidden}: the seam ships empty"
        );
    }
    // `impl<F> CrashReportSink for F` is the blanket closure impl. A second,
    // named impl in the same module would be a concrete transport again.
    assert_eq!(
        core.matches("impl CrashReportSink for").count(),
        0,
        "no concrete sink may be implemented in the module that owns the data"
    );

    // The GUI holds the sink as a field, so a downstream build can install
    // one — but the shipping default is `None` and nothing in the binary
    // constructs one.
    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains("crash_report_sink: Option<Box<dyn rivulet_core::CrashReportSink>>"),
        "the app must be able to hold a sink"
    );
    assert!(
        gui.contains("crash_report_sink: None,"),
        "the shipping default must install no sink"
    );
    assert!(
        !gui.contains("impl rivulet_core::CrashReportSink")
            && !gui.contains("impl CrashReportSink for"),
        "no concrete sink may live in the GUI"
    );

    // The hook has to be installed before anything that can panic, and the
    // startup read is what turns a record into a menu entry.
    let main_rs = read("rivulet-gui/src/main.rs");
    let hook = main_rs
        .find("crash_record::install_panic_hook")
        .expect("main must install the panic hook");
    let logging_init = main_rs
        .find("logging::init")
        .expect("main initializes logging");
    let engine = main_rs
        .find("RivuletEngine::new()")
        .expect("main builds the engine");
    assert!(
        hook < logging_init && hook < engine,
        "the crash hook must be installed before the app can panic"
    );
    for marker in [
        "rivulet_core::crash_record::read_all(&app.crash_record_dir)",
        "rivulet_core::crash_record::clear(&self.crash_record_dir)",
        "ui.add_enabled(crashed, upload)",
        "self.tr(\"help_menu\")",
        "self.tr(\"crash_report_menu\")",
        "self.tr(\"crash_upload_previous\")",
        "self.tr(\"crash_upload_none\")",
    ] {
        assert!(gui.contains(marker), "the GUI must carry {marker}");
    }
    // A sink that returns a link must not also open it: opening would take
    // the user away from the status line that says where the report went.
    assert!(
        gui.contains("crash_report_open_browser"),
        "the delivered link and the prefilled composer must not be conflated"
    );

    let logging = read("rivulet-gui/src/logging.rs");
    assert!(
        logging.contains("pub fn crash_record_directory()"),
        "the record directory must be one named place, not a path spelled twice"
    );
    assert!(
        !logging.contains("crash_record_directory()")
            || !read("rivulet-gui/src/app.rs").contains("join(\"crashes\")"),
        "the record directory must not be spelled out again in the GUI"
    );

    // Every new string exists in both locales.
    let i18n = read("rivulet-core/src/i18n.rs");
    for key in [
        "help_menu",
        "crash_report_menu",
        "crash_upload_previous",
        "crash_upload_none",
        "crash_upload_ready",
        "crash_upload_failed",
        "crash_upload_local",
    ] {
        assert_eq!(
            i18n.matches(&format!("\"{key}\"")).count(),
            2,
            "{key} must exist in both the English and the German locale"
        );
    }

    // The docs must keep stating the two facts a user relies on: the crash
    // survives to the next launch, and nothing is transmitted.
    let logging_doc = read("docs/logging.md");
    assert!(
        logging_doc.contains("Upload previous crash report")
            && logging_doc.contains("Crash reports from the menu bar"),
        "docs/logging.md must document the menu item next to the Settings button"
    );
    assert!(
        logging_doc.contains("no** upload destination wired up"),
        "docs/logging.md must state that no upload destination ships"
    );
    assert!(
        read("README.md").contains("Upload previous crash report"),
        "the README must document the menu item"
    );
    assert!(
        !read("README.md").contains("Rivulet sends crash reports automatically"),
        "the README must not claim automatic reporting"
    );
}

#[test]
fn camera_provider_chains_cover_every_platform_and_are_documented() {
    // Issue #318: before the fix only the two Linux device providers were
    // queried, so on Windows and macOS `list_cameras()` returned an empty
    // list by construction. The chains, the startup fill, the localized
    // empty-state message and docs/camera-capture.md must move together —
    // extending a chain without documenting it fails here.
    let camera = read("rivulet-core/src/camera.rs");
    let providers = [
        "video4linux2deviceprovider",
        "pipewiredeviceprovider",
        "mfdeviceprovider",
        "ksdeviceprovider",
        "dshowdeviceprovider",
        "avfdeviceprovider",
    ];
    for provider in providers {
        assert!(
            camera.contains(provider),
            "camera.rs must keep `{provider}` in its platform chain"
        );
    }

    // The docs page carries the platform-support claim; every provider and
    // every consuming element of the code must appear on it.
    let docs = read("docs/camera-capture.md");
    for provider in providers {
        assert!(
            docs.contains(&format!("`{provider}`")),
            "docs/camera-capture.md must document the provider `{provider}`"
        );
    }
    for element in [
        "v4l2src",
        "pipewiresrc",
        "mfvideosrc",
        "ksvideosrc",
        "dshowvideosrc",
        "avfvideosrc",
    ] {
        assert!(
            docs.contains(&format!("`{element}`")),
            "docs/camera-capture.md must name the consuming element `{element}`"
        );
    }

    // The app fills the picker at startup; the 🔄 button is a second chance,
    // not the only one (#318 defect 2).
    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains("app.refresh_camera_devices();"),
        "the camera list must be filled at app startup, not only on refresh"
    );
    assert!(
        gui.contains("camera_none"),
        "the webcam picker must render the camera-specific empty message"
    );

    // Both locales carry the message the picker shows for an empty list.
    let i18n = read("rivulet-core/src/i18n.rs");
    assert!(
        i18n.contains("(\"camera_none\", \"No camera found.\")"),
        "the English locale must say 'No camera found.'"
    );
    assert!(
        i18n.contains("(\"camera_none\", \"Keine Kamera gefunden.\")"),
        "the German locale must say 'Keine Kamera gefunden.'"
    );
}

#[test]
fn camera_fallback_frame_rate_is_pinned_and_documented() {
    // Issue #260: new capture devices and unsupported requested rates must use
    // a supported fallback frame rate instead of failing negotiation. The
    // rule, its caps source, the GUI output-rate hand-off, docs and changelog
    // move together.
    let camera = read("rivulet-core/src/camera.rs");
    assert!(
        camera.contains("pub supported_frame_rates: Vec<u32>")
            && camera.contains("pub fn fallback_frame_rate(")
            && camera.contains("pub fn effective_fps(")
            && camera.contains("frame_rates_from_caps(device.caps())"),
        "camera.rs must read supported rates from device caps and resolve a fallback"
    );
    assert!(
        camera
            .contains("Requested camera frame rate is not supported by the device; using fallback"),
        "a replaced requested frame rate must be logged"
    );
    let gui = read("rivulet-gui/src/app.rs");
    assert!(
        gui.contains("output_fps: self.selected_preset.effective_fps(30)"),
        "camera recording must pass the selected output rate to the fallback rule"
    );
    let docs = read("docs/camera-capture.md");
    assert!(
        docs.contains("Fallback frame rate for new devices (#260)")
            && docs.contains("highest supported")
            && docs.contains("rate at or below")
            && docs.contains("lowest supported rate")
            && docs.contains("fallback_frame_rate"),
        "docs/camera-capture.md must explain the fallback rule and its API"
    );
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("new camera devices now fall back to a supported frame rate")
            && changelog.contains("#260"),
        "the changelog must record the camera fallback change"
    );
}

/// M9 #363: the resource-efficiency gate must measure the real binary and gate
/// it against committed numbers, not validate a fixture that says `0.0`.
///
/// This pins the whole chain, because each link is easy to lose silently: the
/// CLI phases the harness drives, the external sampler (a process reporting its
/// own footprint would make the numbers unfalsifiable), the baseline policy,
/// the honest blocked/n-a semantics, the CI job, and the docs that say which
/// numbers are automated and which stay hardware evidence.
#[test]
fn resource_metrics_gate_measures_the_binary_and_gates_a_baseline() {
    let harness = read("scripts/resource-metrics.py");
    for required in [
        "--self-test",
        "--write-baseline",
        "def gate(",
        "def run_self_test",
        "idle_cpu_percent",
        "rss_slope_mb_per_min",
        "startup_ms",
        "ABSOLUTE_MAX",
        "scripts/resource-metrics-baseline",
        "seed",
        "\"delta\"",
    ] {
        assert!(
            harness.contains(required),
            "the resource harness must keep {required} -- removing it drops the measurement, the baseline or the named delta"
        );
    }
    // The footprint numbers must be sampled from outside the measured process.
    for required in ["/proc/{pid}/stat", "GetProcessTimes", "ps\", \"-o", "rss="] {
        assert!(
            harness.contains(required),
            "the harness must sample the child process externally, missing {required}"
        );
    }
    // Where it cannot measure, it must say so instead of inventing a pass.
    for required in ["\"blocked\"", "\"n/a\"", "reason"] {
        assert!(
            harness.contains(required),
            "the harness must record blocked/n-a with a reason, missing {required}"
        );
    }
    // A sampler that silently stopped reading reports a perfectly quiet
    // process, so the harness must be able to prove it saw this one, and must
    // refuse a launcher whose child does the actual work.
    for required in [
        "def assert_sampler_live",
        "def sampler_evidence",
        "LAUNCHER_SUFFIXES",
    ] {
        assert!(
            harness.contains(required),
            "the harness must prove its sampler read the measured process, missing {required}"
        );
    }
    // The preview workload must be a real composition: frame time on the 64x48
    // render-smoke fixture is scheduling noise, not a measurement.
    let preview = read("scripts/ci-resource-metrics/preview.toml");
    for required in ["width = 1280", "height = 720", "[[layers]]"] {
        assert!(
            preview.contains(required),
            "the frame-time workload must keep {required} -- a tiny canvas makes \
             the p99 number meaningless"
        );
    }
    assert!(
        harness.contains("ci-resource-metrics"),
        "the harness must measure the 720p workload, not the 64x48 smoke fixture"
    );

    // The CLI phases it drives must exist and be reachable from the binary.
    let metrics = read("rivulet-cli/src/metrics.rs");
    for required in [
        "pub fn run_metrics",
        "phase_start",
        "phase_end",
        "\"report\"",
        "RivuletEngine::new",
        "render_frame",
        "set_video_encoder(VideoEncoder::Software)",
    ] {
        assert!(
            metrics.contains(required),
            "`rivulet metrics` must keep {required}"
        );
    }
    let main = read("rivulet-cli/src/main.rs");
    for required in ["\"metrics\" =>", "rivulet metrics"] {
        assert!(main.contains(required), "the binary must expose {required}");
    }

    // The schema gate validates the new fields and still fails a regression.
    let checker = read("scripts/resource-efficiency-check.py");
    for required in [
        "--self-test",
        "MAX_IDLE_CPU_PERCENT",
        "MAX_RSS_SLOPE_MB_PER_MIN",
        "STATUS_NEEDS_REASON",
        "def run_self_test",
        "OPTIONAL_NUMERIC_FIELDS",
    ] {
        assert!(
            checker.contains(required),
            "resource-efficiency-check.py must keep {required}"
        );
    }

    // The CI job runs both policy self-tests, the measured profile and the
    // artifact upload, and the aggregate CI job depends on it.
    let ci = read(".github/workflows/ci.yml");
    for required in [
        "resource_metrics:",
        "python3 scripts/resource-efficiency-check.py --self-test",
        "python3 scripts/resource-metrics.py --self-test",
        "--profile ci-linux",
        // Release, not debug: a baseline calibrated on a debug build is the
        // wrong reference for every later run.
        "cargo build --locked --release -p rivulet-cli",
        "--binary target/release/rivulet",
        "name: resource-metrics",
    ] {
        assert!(
            ci.contains(required),
            "ci.yml must wire the resource metrics job: missing {required}"
        );
    }
    assert_aggregate_requires(&ci, "resource_metrics");
    assert!(
        harness.contains("fn baseline_refusal") || harness.contains("def baseline_refusal"),
        "a baseline must not be written from a debug binary without an explicit opt-in"
    );
    // The schema gate must reject a measured report whose readings cannot be
    // shown to come from the measured process.
    assert!(
        checker.contains("def _validate_sampler"),
        "the schema gate must require sampler evidence on a measured report"
    );

    // A baseline exists per gated profile, and the seed state is explicit so a
    // missing measurement can never look like a pass.
    let baseline = read("scripts/resource-metrics-baseline/ci-linux.json");
    assert!(
        baseline.contains("\"profile\": \"ci-linux\""),
        "the ci-linux baseline must name its profile"
    );
    assert!(
        baseline.contains("\"status\": \"seed\"") || baseline.contains("\"status\": \"measured\""),
        "a baseline must declare whether it gates (`measured`) or not (`seed`)"
    );

    // Docs, roadmap and changelog stay attached to the delivery.
    let goal = read("docs/resource-efficiency-goal.md");
    for required in [
        "What CI measures, and what stays manual",
        "Baselines and thresholds",
        "rivulet metrics",
        "`BLOCKED`",
        "seed",
    ] {
        assert!(
            goal.contains(required),
            "the resource goal doc must explain {required}"
        );
    }
    let cli_doc = read("docs/m7-automation.md");
    assert!(
        cli_doc.contains("rivulet metrics"),
        "the CLI surface reference must list `rivulet metrics`"
    );
    let readme = read("README.md");
    assert!(
        readme.contains(
            "- [x] Performance and footprint metrics (idle CPU/RAM, laptop battery) as CI checks ([#363]"
        ),
        "the README M9 checkbox must record the delivery"
    );
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("feat(m9): **the resource-efficiency targets are measured by CI now"),
        "CHANGELOG must record the resource-metrics delivery"
    );
}

#[test]
fn release_rebuild_and_compare_is_pinned_to_the_release_workflow() {
    // Issue #288 (M7 F7-M7-001): "reproducible builds" used to be a claim in
    // the docs. The claim is only a guarantee if a job keeps making it, so this
    // guard pins the wiring: two builds of the same ref on two runners, one
    // comparison of the staged payload, and one shared recipe for the release
    // build and the rebuild.
    //
    // Normalise line endings before any multi-line slice: a Windows checkout is
    // CRLF, so a `\n`-based needle would miss there while passing locally.
    let rebuild = read(".github/workflows/reproducible-build.yml").replace("\r\n", "\n");
    let release = read(".github/workflows/release.yml").replace("\r\n", "\n");
    let build_package = read(".github/workflows/build-package.yml").replace("\r\n", "\n");

    // 1. Called by the release, and dispatchable so it can be exercised on
    //    develop before a release depends on it.
    for required in [
        "workflow_call:",
        "workflow_dispatch:",
        "on:\n  workflow_call:",
    ] {
        assert!(
            rebuild.contains(required),
            "reproducible-build.yml must stay callable and dispatchable: missing {required}"
        );
    }

    // 2. The same ref is built twice, per platform, on separate runners: a
    //    second build on the *same* machine would share every cache and prove
    //    nothing about an independent rebuild.
    for required in [
        "        platform: [linux, windows, macos]",
        "        run: [a, b]",
        "    runs-on: ${{ matrix.os }}",
        "ref: ${{ inputs.ref }}",
    ] {
        assert!(
            rebuild.contains(required),
            "the rebuild matrix must build every release platform twice on fresh runners: missing {required}"
        );
    }

    // 3. The comparison is the gate and it must report: divergence names the
    //    file in the job summary, and a missing fingerprint fails instead of
    //    silently skipping a platform.
    for required in [
        "  compare:",
        "    needs: rebuild",
        "reproducible-build.py compare",
        "fingerprints/fingerprint-$platform-a.json",
        "fingerprints/fingerprint-$platform-b.json",
        "--summary",
        "\"$GITHUB_STEP_SUMMARY\"",
        "pattern: fingerprint-*",
        "merge-multiple: true",
        "if-no-files-found: error",
        "exit \"$severity\"",
    ] {
        assert!(
            rebuild.contains(required),
            "the compare job must consume and publish the fingerprints: missing {required}"
        );
    }
    // All six artifacts are downloaded with `merge-multiple: true`, so a shared
    // file name would collapse them into one file and five rebuilds would never
    // be compared. The produced name must be the one the compare job reads.
    assert!(
        rebuild.contains("--out \"fingerprint-${{ matrix.platform }}-${{ matrix.run }}.json\"")
            && rebuild.contains("path: fingerprint-${{ matrix.platform }}-${{ matrix.run }}.json"),
        "each rebuild must fingerprint into a platform- and run-unique file, otherwise \
         `merge-multiple: true` overwrites five of the six fingerprints"
    );
    // One platform's divergence must not hide the other verdicts.
    assert!(
        rebuild.contains("set -uo pipefail"),
        "the compare loop must keep running after a divergence so every platform is reported; \
         `set -e` would stop at the first failing platform"
    );

    // 4. It rebuilds exactly the targets the release builds. A stale target
    //    list would compare a channel nobody publishes.
    let mut targets = 0;
    for target in [
        "x86_64-unknown-linux-gnu",
        "x86_64-pc-windows-msvc",
        "aarch64-apple-darwin",
    ] {
        assert!(
            release.contains(target),
            "release.yml no longer builds {target}; update the rebuild matrix with it"
        );
        if rebuild.contains(target) {
            targets += 1;
        }
    }
    assert_eq!(
        targets, 3,
        "the rebuild must cover every release target; otherwise a channel is never checked"
    );

    // 5. One recipe, two consumers. If the rebuild re-implemented the flags or
    //    the staging layout, a green result would describe a build nobody ships.
    for (path, workflow) in [
        ("build-package.yml", &build_package),
        ("reproducible-build.yml", &rebuild),
    ] {
        let env_step = workflow
            .find("bash scripts/release-build-env.sh")
            .unwrap_or_else(|| panic!("{path} must derive the deterministic build inputs"));
        let build = workflow
            .find("cargo build --release --package rivulet-gui")
            .unwrap_or_else(|| panic!("{path} must build the release binaries"));
        let stage = workflow
            .find("bash scripts/stage-release-payload.sh")
            .unwrap_or_else(|| panic!("{path} must stage the payload with the shared script"));
        assert!(
            env_step < build,
            "{path} must export the deterministic build inputs before `cargo build`, \
             otherwise the build is not normalized"
        );
        assert!(build < stage, "{path} must stage after the build");
    }
    // The inline copies this replaced must not come back: a second definition of
    // the layout is exactly what makes a green comparison meaningless.
    for forbidden in [
        "cp target/${{ inputs.target }}/release/rivulet-gui staging/",
        "strip staging/rivulet-gui",
        "Copy-Item \"target/${{ inputs.target }}/release/rivulet-gui.exe\"",
    ] {
        assert!(
            !build_package.contains(forbidden),
            "build-package.yml must stage through scripts/stage-release-payload.sh, found {forbidden}"
        );
    }

    // 6. The release wires the job, and publishing must not wait for it: the
    //    alpha channel publishes on every qualifying push, and a brand-new gate
    //    must report loudly without retroactively blocking a built release.
    assert!(
        release.contains("uses: ./.github/workflows/reproducible-build.yml"),
        "release.yml must call the rebuild-and-compare workflow"
    );
    assert!(
        release.contains("revision: ${{ steps.bump.outputs.revision }}")
            && release.contains("echo \"revision=$(git rev-parse HEAD)\"")
            && release.contains("ref: ${{ needs.version.outputs.revision }}"),
        "the rebuild must be pinned to the published commit SHA: the release job \
         deletes the release branch, and a branch name is a moving ref"
    );
    let github_release = &release[release
        .find("  github_release:")
        .expect("release.yml must keep the GitHub release job")..];
    let needs = github_release
        .lines()
        .find(|line| line.trim_start().starts_with("needs:"))
        .expect("the GitHub release job must declare its needs");
    assert!(
        !needs.contains("reproducible"),
        "the rebuild must not gate publishing (issue #288: report, do not block), found {needs}"
    );
    let reproducible = &release[release
        .find("  reproducible:")
        .expect("release.yml must declare the reproducible job")..];
    let rebuild_needs = reproducible
        .lines()
        .find(|line| line.trim_start().starts_with("needs:"))
        .expect("the reproducible job must build after the release build");
    for required in ["check", "version", "build"] {
        assert!(
            rebuild_needs.contains(required),
            "the rebuild must run after {required}, found {rebuild_needs}"
        );
    }

    // 7. The scripts' own guarantees are regression-tested on every push
    //    instead of first being exercised on a release.
    let ci = read(".github/workflows/ci.yml").replace("\r\n", "\n");
    for required in [
        "python3 scripts/reproducible-build.py --self-test",
        "bash scripts/release-build-env.sh --self-test",
        "bash scripts/stage-release-payload.sh --self-test",
    ] {
        assert!(
            ci.contains(required),
            "ci.yml must run the self-test that keeps this gate honest: missing {required}"
        );
    }
    // A literal backtick inside a single-quoted shell string reads like command
    // substitution (SC2016) and fails the Lints job; linting the hook in CI is
    // what keeps that class of mistake out of the workflow `run:` blocks too.
    assert!(
        ci.contains(".githooks/pre-push"),
        "the Lints job must shellcheck .githooks/pre-push: the hook is bash and a \
         syntax error there disables every local pre-push check without a message"
    );

    // 8. The tool must keep the three buckets, the comparability fields and the
    //    refusal to call "nothing measured" a pass.
    let tool = read("scripts/reproducible-build.py");
    for required in [
        "CONTAINER_SUFFIXES",
        "METADATA_NAMES",
        "COMPARABLE_FIELDS",
        "NOT_COMPARABLE",
        "def render_summary",
        "def _exit_code",
        "SOURCE_DATE_EPOCH",
        "no payload files",
    ] {
        assert!(
            tool.contains(required),
            "reproducible-build.py must keep {required} -- without it a divergence, a documented drift and an unmeasured pair become the same report"
        );
    }
    let env_script = read("scripts/release-build-env.sh");
    for required in [
        "--remap-path-prefix",
        "SOURCE_DATE_EPOCH",
        "/Brepro",
        "/DEBUG:NONE",
        "cygpath",
    ] {
        assert!(
            env_script.contains(required),
            "release-build-env.sh must keep {required}; a build that is not normalized \
             would make the comparison fail for reasons nobody can fix"
        );
    }

    // The translation must be gated on the runner OS, not on `cygpath` existing:
    // Git Bash ships `cygpath` on every Windows runner, so keying off the binary
    // rewrote the Linux half of the self-test (`/home/runner/...` became
    // `C:\Program Files\Git\home\...`, whose space the whitespace check refused)
    // and the Windows build job went red while Linux stayed green.
    assert!(
        env_script.contains("to_native \"$runner_os\""),
        "release-build-env.sh must pass the runner OS into the path translation; \
         a translation keyed on `cygpath` alone rewrites Linux paths on Windows runners"
    );
    assert!(
        env_script.contains("if [[ \"$runner_os\" == \"Windows\" ]]"),
        "release-build-env.sh must translate POSIX paths on Windows runners only"
    );

    // 8b. The linker flags are not enough on Windows: winres writes the
    //     version-info fields from a `HashMap`, so the resource bytes change
    //     from build to build even with /Brepro (measured: 115 differing bytes,
    //     with the StringFileInfo entries in a different order). The crate must
    //     therefore generate a fixed-order resource file itself.
    let gui_build = read("rivulet-gui/build.rs");
    assert!(
        gui_build.contains("set_resource_file"),
        "rivulet-gui/build.rs must compile a generated, fixed-order resource file; \
         `WindowsResource::new()` + `set_icon` is nondeterministic (winres writes its \
         `HashMap`s in random order, issue #288)"
    );
    assert!(
        !gui_build.contains("set_icon("),
        "rivulet-gui/build.rs must not go back to `set_icon`, which makes the Windows \
         payload differ between two builds of the same commit"
    );

    // 8c. The recipe exports SOURCE_DATE_EPOCH for every later step, but
    //     appimagetool always passes `-mkfs-time 0` to mksquashfs, and
    //     mksquashfs refuses both at once. The first alpha build after #386
    //     failed exactly there, on Linux only, after the payload had been
    //     staged successfully.
    let appimage = read("packaging/linux/build-appimage.sh");
    assert!(
        appimage.contains("unset SOURCE_DATE_EPOCH"),
        "packaging/linux/build-appimage.sh must unset SOURCE_DATE_EPOCH for the \
         appimagetool call: the tool passes `-mkfs-time 0` and mksquashfs rejects \
         an epoch from the environment at the same time"
    );

    // 9. The Windows runner executes these very scripts through Git Bash; a
    //    CRLF checkout turns `set -euo pipefail` into a syntax error, so the
    //    line-ending policy is part of the gate, not a formatting preference.
    let attributes = read(".gitattributes");
    for required in [
        "*.sh text eol=lf",
        "*.py text eol=lf",
        ".githooks/* text eol=lf",
    ] {
        assert!(
            attributes.contains(required),
            ".gitattributes must keep `{required}`: the Windows runner runs the \
             deterministic-build and staging scripts through Git Bash, and a CRLF \
             checkout breaks them there while Linux CI stays green"
        );
    }

    // 10. Docs and changelog stay attached to the delivery.
    let platforms = read("docs/release-platforms.md");
    for required in [
        "reproducible-build.yml",
        "payload",
        "container",
        "not comparable",
    ] {
        assert!(
            platforms.contains(required),
            "docs/release-platforms.md must document the rebuild-and-compare job: missing {required}"
        );
    }
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("reproducible"),
        "CHANGELOG.md must record the rebuild-and-compare delivery"
    );

    // 10b. The measured-results table must not fall back to a placeholder. A
    //      row that claims `reproducible` is a user-facing statement (release
    //      notes are allowed to repeat it), so it has to come from a run that
    //      was actually made and cited — the alpha row was measured on 2026-11-05.
    let alpha_row = platforms
        .lines()
        .find(|line| line.starts_with("| `alpha`"))
        .expect("docs/release-platforms.md must carry a results row for the alpha channel");
    assert!(
        alpha_row.contains("reproducible"),
        "the alpha row must record the measured payload result, not a placeholder"
    );
    assert!(
        !alpha_row.contains("seed"),
        "the alpha row must not fall back to the `seed` placeholder: \
         v0.65.0-alpha.323 measured every platform as reproducible"
    );
    assert!(
        alpha_row.contains("actions/runs/"),
        "the alpha row must cite the run it was measured on"
    );
}

#[test]
fn security_docs_pin_the_dismissal_checklist() {
    // A dismissal is only auditable if it is written down, and the checklist is
    // what separates "we looked at the data flow" from "we clicked the button".
    // Alert #93 had both halves: a real leftover debug print that had to go
    // (#375), and a finding CodeQL keeps re-reporting for a type that cannot
    // hold a secret. Dismissing without a revisit condition would have been the
    // silent version of that.
    let docs = read("docs/security.md");
    let section = docs
        .split("#### Dismissing an alert (checklist)")
        .nth(1)
        .expect("docs/security.md must keep the alert-dismissal checklist");
    let section = section
        .split("### Dependabot alert management")
        .next()
        .expect("the checklist must stay inside the code-scanning section");
    for needle in [
        "false positive",
        "used in tests",
        "won't fix",
        "Revisit when",
    ] {
        assert!(
            section.contains(needle),
            "the dismissal checklist must keep naming `{needle}`"
        );
    }
    assert!(
        section.contains("root fix"),
        "the checklist must keep asking for the root fix before a dismissal"
    );
}

#[test]
fn macos_gstreamer_install_retries_against_registry_flakes() {
    // 2026-11-02: the `Install macOS dependencies` step of a docs-only pull
    // request died on `curl: (6) Could not resolve host: ghcr.io` (Homebrew
    // bottles) while every other job was green, which blocked a documentation
    // change for half an hour. `brew install` is idempotent, so the three
    // workflows that provision GStreamer on macOS retry it before failing -
    // and a bare install must not come back.
    for workflow in ["ci.yml", "nightly.yml", "build-package.yml"] {
        let text = read(&format!(".github/workflows/{workflow}"));
        assert!(
            text.contains("for attempt in 1 2 3; do"),
            "{workflow} must retry the Homebrew install against ghcr.io flakes"
        );
        assert!(
            text.contains("if brew install gstreamer"),
            "{workflow} must retry the GStreamer install itself, not another formula"
        );
        let unretried = text
            .lines()
            .any(|line| line.trim_start().starts_with("brew install gstreamer"));
        assert!(
            !unretried,
            "{workflow} still runs a bare `brew install gstreamer` outside the retry loop"
        );
    }
    let docs = read("docs/gstreamer-ci.md");
    assert!(
        docs.contains("## macOS runners (Homebrew)"),
        "docs/gstreamer-ci.md must document the macOS Homebrew path"
    );
    assert!(
        docs.contains("ghcr.io")
            && docs.contains("macos_gstreamer_install_retries_against_registry_flakes"),
        "the macOS section must name the failure mode and the guard that pins it"
    );
}

#[test]
fn credential_types_redact_their_debug_output() {
    // `#[derive(Debug)]` on a type that carries a credential is the sink CodeQL
    // `rust/cleartext-logging` reports: any `{:?}` renders the secret. The
    // runtime tests (chat_secret_redaction.rs, credential_debug_redaction.rs)
    // prove the hand-written impls behave; this guard proves the impls still
    // exist and that no derive came back, so a revert cannot pass unnoticed in
    // a build that never formats these types.
    let types = [
        ("rivulet-core/src/chat.rs", "ChatConfig"),
        ("rivulet-core/src/twitch_chat.rs", "TwitchChatConfig"),
        ("rivulet-core/src/kick_chat.rs", "KickChatConfig"),
        ("rivulet-core/src/stream.rs", "StreamSettings"),
        ("rivulet-core/src/stream.rs", "WhipSettings"),
        ("rivulet-core/src/stream_info.rs", "InfoCredentials"),
        ("rivulet-core/src/alerts_webhook.rs", "AlertsReceiverConfig"),
    ];
    for (path, name) in types {
        let source = read(path).replace("\r\n", "\n");
        assert!(
            source.contains(&format!("impl std::fmt::Debug for {name}")),
            "{name} in {path} must implement Debug by hand instead of deriving it"
        );
        assert!(
            source.contains("<redacted>"),
            "{path} must render the credential as <redacted>"
        );
        // The line directly above the struct is its attribute list: if `Debug`
        // reappears there, the hand-written impl would be shadowed by a derive.
        let marker = format!("pub struct {name} ");
        let index = source
            .find(&marker)
            .unwrap_or_else(|| panic!("{name} not found in {path}"));
        let attribute = source[..index]
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default();
        assert!(
            !attribute.contains("Debug"),
            "{name} in {path} derives Debug again: {attribute}"
        );
    }
    for test_file in [
        "rivulet-core/tests/chat_secret_redaction.rs",
        "rivulet-core/tests/credential_debug_redaction.rs",
    ] {
        assert!(
            read(test_file).contains("#[test]"),
            "{test_file} must exist and pin the redaction behaviour"
        );
    }
}

#[test]
fn dismissed_alerts_are_registered_and_rechecked() {
    // A dismissal removes an alert from the open-alert gate, so from then on
    // nothing noticed when its reason expired - #93 was recorded in prose only.
    // The register in docs/security.md carries the revisit condition, the
    // checker evaluates it, and two jobs run the checker (the weekly Security
    // gate and the Lints self-test).
    let docs = read("docs/security.md");
    assert!(
        docs.contains("### Dismissed alert register"),
        "docs/security.md must keep the dismissed-alert register"
    );
    for marker in [
        "derive-debug:rivulet-core/src/chat.rs:ChatConfig",
        "derive-debug:rivulet-core/src/stream.rs:StreamSettings",
        "text-missing:.github/workflows/dependabot-auto-merge.yml:contents: write",
        "Revisit when",
        "grandfathered",
    ] {
        assert!(docs.contains(marker), "the register must keep '{marker}'");
    }
    let checker = read("scripts/check-dismissed-alerts.py");
    for marker in [
        "derive-debug",
        "text-missing",
        "text-present",
        "state=dismissed",
        "REGISTER_HEADING",
        "REGISTER_ENFORCED_FROM",
        "--self-test",
    ] {
        assert!(
            checker.contains(marker),
            "the dismissed-alert checker must keep '{marker}'"
        );
    }
    assert!(
        read(".github/workflows/security.yml")
            .contains("scripts/check-dismissed-alerts.py --comment"),
        "the Security workflow must re-check dismissed alerts"
    );
    assert!(
        read(".github/workflows/ci.yml").contains("scripts/check-dismissed-alerts.py --self-test"),
        "the Lints job must self-test the dismissed-alert checker"
    );
}

#[test]
fn beta_checklist_matches_the_gate_scope() {
    // The checklist claimed macOS signing was mandatory and listed eleven
    // secrets, while scripts/check-beta-gate.py deliberately keeps macOS out of
    // the beta scope (`REQUIRED_SECRETS = ... # macOS excluded`). Anyone
    // following it would have bought an Apple membership for a Windows+Linux
    // release that never needed one, so the scope, the secret names, the links
    // and the anchor are pinned together here.
    let checklist = read("docs/beta-scope-windows-linux/BETA-v0.66.0-checklist.md");

    assert!(
        checklist.contains("The beta scope is Windows and Linux"),
        "the checklist must name the beta scope (Windows and Linux)"
    );
    assert!(
        checklist.contains("macOS is not part of this beta scope"),
        "the checklist must state explicitly that macOS is outside the beta scope"
    );
    // Either Windows path satisfies the gate, so both must stay documented.
    for env_var in [
        "WINDOWS_CERT_BASE64",
        "WINDOWS_CERT_PASSWORD",
        "SIGNPATH_API_TOKEN",
        "SIGNPATH_ORGANIZATION_ID",
        "SIGNPATH_PROJECT_SLUG",
        "SIGNPATH_SIGNING_POLICY_SLUG",
    ] {
        assert!(
            checklist.contains(env_var),
            "the checklist must name every Windows secret the gate requires"
        );
    }
    // The exact drift this guard exists for: macOS secrets demanded for a beta
    // that does not ship macOS.
    for macos_var in ["MACOS_CERT_BASE64", "APPLE_ID", "APPLE_APP_PASSWORD"] {
        assert!(
            !checklist.contains(macos_var),
            "the checklist must not require a macOS secret for a Windows+Linux beta"
        );
    }
    assert!(
        checklist.contains("scripts/check-beta-gate.py"),
        "the checklist must point at the gate script"
    );
    assert!(
        read("docs/code-signing.md").contains("BETA-v0.66.0-checklist.md"),
        "docs/code-signing.md must link the beta checklist so the two cannot drift apart"
    );

    // Relative links are the other way this file rotted: it sits one directory
    // deeper than its targets but linked them as if it were at the repo root.
    for (link, target) in [
        ("](../code-signing.md)", "docs/code-signing.md"),
        (
            "](../../.github/workflows/build-package.yml)",
            ".github/workflows/build-package.yml",
        ),
        (
            "](../../scripts/check-beta-gate.py)",
            "scripts/check-beta-gate.py",
        ),
        ("](../../README.md#beta-gate)", "README.md"),
    ] {
        assert!(
            checklist.contains(link),
            "the checklist must link {target} as {link}"
        );
        assert!(
            repo_file(target).exists(),
            "{target} does not exist - the checklist links into a void"
        );
    }
    // A relative link is only half the promise: the anchor has to exist too.
    assert!(
        read("README.md").contains("### Beta-Gate"),
        "README.md must keep the '### Beta-Gate' heading the checklist links to"
    );
}
#[test]
fn beta_gate_does_not_require_macos_secrets() {
    // `v0.66.0` ships Windows and Linux, so criterion 4 has to be reachable
    // without an Apple Developer membership. The checker and the README row it
    // documents once disagreed with the checklist, which demanded the Windows
    // secrets only: the checker appended the five macOS secrets to `missing`
    // anyway, so the gate could never be met.
    let checker = read("scripts/check-beta-gate.py");
    assert!(
        !checker.contains("missing += [s for s in MACOS_SECRETS"),
        "check-beta-gate.py must not report the macOS secrets missing for a Windows+Linux beta"
    );

    let readme = read("README.md");
    let row = readme
        .lines()
        .find(|line| line.contains("Code-signing secrets configured"))
        .expect("README must document the code-signing gate criterion");
    assert!(
        row.contains("WINDOWS_CERT_") && row.contains("#50"),
        "the README criterion must require the Windows secrets and defer macOS (issue #50)"
    );
    assert!(
        !row.contains("MACOS_CERT_*`/`APPLE_*` secrets set"),
        "the README criterion must not demand macOS secrets for the beta"
    );
}

/// Live composition is only worth having if every capture path uses it and the
/// contract stays documented. This fails if a drain pushes raw frames again, if
/// the canvas or the empty-scene fallback disappears, or if a doc drops the
/// section that tells users where the toggle is.
#[test]
fn live_scene_composition_reaches_the_output() {
    let lib = read("rivulet-core/src/lib.rs");
    assert!(lib.contains("pub mod live_compositor;"));
    assert!(lib.contains("ComposedFrame"));

    let compositor = read("rivulet-core/src/live_compositor.rs");
    for marker in [
        "pub const LIVE_CANVAS_WIDTH: u32 = 1920;",
        "pub const LIVE_CANVAS_HEIGHT: u32 = 1080;",
        "pub fn accepts_live_capture",
        "pub fn compose_scene(",
        "SourceKind::ScreenCapture | SourceKind::GameCapture | SourceKind::Webcam",
        "fn scene_without_visible_layers_returns_none",
    ] {
        assert!(
            compositor.contains(marker),
            "live_compositor.rs must keep: {marker}"
        );
    }

    let app = read("rivulet-gui/src/app.rs");
    assert!(app.contains("fn compose_output_frame("));
    // The Live picture must keep using the compositor's own geometry instead of
    // a second layout implementation, or a crop/rotation would silently read
    // differently on screen than in the encoded frame.
    let snapshot = read("rivulet-core/src/scene_snapshot.rs");
    for marker in [
        "pub fn layer_bounds(",
        "pub fn crop_region(",
        "pub fn layer_tile_color(",
    ] {
        assert!(
            snapshot.contains(marker),
            "scene_snapshot.rs must share {marker} with the Live picture"
        );
    }
    for marker in [
        "rivulet_core::layer_bounds(",
        "rivulet_core::crop_region(",
        "rivulet_core::layer_tile_color(",
    ] {
        assert!(
            app.contains(marker),
            "the Live picture must paint through {marker}"
        );
    }
    assert!(app.contains("scene_composition_default"));
    assert!(app.contains("compose_scene: scene_composition_default()"));
    assert!(app.contains("#[serde(default = \"scene_composition_default\")]"));
    let lines: Vec<&str> = app.lines().collect();
    let mut pushes = 0;
    for (index, line) in lines.iter().enumerate() {
        if !line.trim_start().starts_with(".process_raw_frame(&") {
            continue;
        }
        pushes += 1;
        let start = index.saturating_sub(30);
        // Composition happens right here for the UI-thread drains, or on the
        // capture worker, whose frame the UI only hands to the encoder to start
        // the pipeline.
        let composed_nearby = lines[start..index]
            .iter()
            .any(|line| line.contains("compose_output_frame("));
        let from_capture_worker = lines[start..index]
            .iter()
            .any(|line| line.contains("game_feed.as_mut()"));
        assert!(
            composed_nearby || from_capture_worker,
            "a capture frame reaches the encoder without composition at app.rs:{}",
            index + 1
        );
    }
    assert_eq!(pushes, 7, "one encoder push per capture drain");

    let i18n = read("rivulet-core/src/i18n.rs");
    assert_eq!(i18n.matches("(\"scene_composition_toggle\"").count(), 2);
    assert_eq!(i18n.matches("(\"scene_composition_hint\"").count(), 2);

    let doc = read("docs/scene-management.md");
    assert!(doc.contains("## Live composition"));
    assert!(doc.contains("1920x1080"));
    assert!(doc.contains("live_scene_composition_reaches_the_output"));
    let guide = read("docs/user-guide.md");
    assert!(guide.contains("Szenen-Komposition in Aufnahme und Stream"));
    assert!(guide.contains("1920x1080"));
    let readme = read("README.md");
    assert!(readme.contains("**Live scene composition**"));
    let changelog = read("CHANGELOG.md");
    assert!(changelog.contains("live_compositor"));
}

/// GitHub's heading anchor: lowercase, keep letters and digits, turn spaces into
/// hyphens and drop the rest of the punctuation (`5. Szenen` -> `5-szenen`).
fn heading_slug(heading: &str) -> String {
    let mut slug = String::new();
    for ch in heading.trim().chars() {
        if ch.is_alphanumeric() || ch == '-' {
            slug.extend(ch.to_lowercase());
        } else if ch == ' ' {
            slug.push('-');
        }
    }
    slug
}

#[test]
fn scene_to_stream_tutorial_connects_scene_authoring_to_the_output() {
    // The user guide documents the composition toggle and the scene tutorial
    // documents the scene list, but neither explains the path between them:
    // that a scene layer is not the recording source, what the toggle does to
    // the recording resolution and what is still a layout tile. The tutorial is
    // that path, so its sections and its quoted UI labels are pinned here.
    let tutorial = read("docs/scene-to-stream-tutorial.md");

    for heading in [
        "## 1. Eine Szene anlegen",
        "## 2. Eine Quelle hinzufügen",
        "## 3. Layout: Reihenfolge, Position, Größe, Zuschnitt",
        "## 4. Der Schalter",
        "## 5. Im Aufnehmen-Tab prüfen",
        "## 6. Live und Stream",
        "## 7. Was heute noch eine Kachel ist",
    ] {
        assert!(
            tutorial.contains(heading),
            "docs/scene-to-stream-tutorial.md must keep the section `{heading}`: \
             it is one of the steps that connect a scene to the sent picture"
        );
    }

    // A tutorial that invents labels is worse than none, so every quoted label
    // has to exist in the i18n catalogue the GUI actually renders.
    let i18n = read("rivulet-core/src/i18n.rs");
    for (key, german) in [
        ("scenes_add", "Szene hinzufügen"),
        ("composition_add_source", "Quelle hinzufügen"),
        ("composition_layers", "Ebenen"),
        (
            "composition_layers_hint",
            "Die oberste Zeile ist die vordere Ebene.",
        ),
        ("composition_menu_back", "Ganz nach hinten"),
        ("composition_lower", "Nach hinten"),
        ("composition_raise", "Nach vorne"),
        ("composition_menu_front", "Ganz nach vorn"),
        ("composition_delete_source", "Quelle löschen"),
        ("scenes_save_snapshot", "Szenen-Snapshot speichern"),
        (
            "scene_composition_toggle",
            "Aktive Szene in Aufnahme und Stream senden",
        ),
        ("studio_mode", "Studio-Modus"),
        ("studio_take", "Take"),
    ] {
        let entry = format!("(\"{key}\", \"{german}\")");
        assert!(
            i18n.contains(&entry),
            "the tutorial quotes `{german}`, so rivulet-core/src/i18n.rs must \
             still carry it as `{entry}`"
        );
        assert!(
            tutorial.contains(german),
            "docs/scene-to-stream-tutorial.md must name the UI label `{german}` \
             for the `{key}` control"
        );
    }

    // The canvas size in the prose is the one the compositor uses; a change
    // there has to reach the tutorial instead of leaving a stale number behind.
    let compositor = read("rivulet-core/src/live_compositor.rs");
    assert!(compositor.contains("LIVE_CANVAS_WIDTH: u32 = 1920"));
    assert!(compositor.contains("LIVE_CANVAS_HEIGHT: u32 = 1080"));
    assert!(
        tutorial.contains("1920×1080"),
        "the tutorial must state the 1920×1080 canvas the compositor works in"
    );
    assert!(
        tutorial.contains("issues/217"),
        "the tutorial must link the still-tiled source kinds to #217"
    );

    // The tutorial has to be reachable from every entry point a reader starts
    // at, otherwise it will rot unnoticed.
    for entry in [
        "docs/scene-management-tutorial.md",
        "docs/user-guide.md",
        "README.md",
    ] {
        assert!(
            read(entry).contains("scene-to-stream-tutorial.md"),
            "{entry} must link docs/scene-to-stream-tutorial.md"
        );
    }
    assert!(
        tutorial.contains("scene-management-tutorial.md"),
        "the tutorial must link back to the scene-management tutorial"
    );
    assert!(
        tutorial.contains("scene-management.md#live-composition"),
        "the tutorial must link the technical live-composition section"
    );
    assert!(
        read("CHANGELOG.md").contains("scene-to-stream-tutorial.md"),
        "CHANGELOG.md must record the tutorial delivery"
    );

    // Its own relative links must resolve, including the anchor, so a renamed
    // heading cannot silently break the cross-references.
    for target in tutorial
        .split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
    {
        if target.starts_with("http") {
            continue;
        }
        let (path, anchor) = match target.split_once('#') {
            Some((path, anchor)) => (path, Some(anchor)),
            None => (target, None),
        };
        let linked = read(&format!("docs/{path}"));
        if let Some(anchor) = anchor {
            let wanted = anchor.to_string();
            let found = linked
                .lines()
                .filter_map(|line| line.strip_prefix('#'))
                .map(|heading| heading_slug(heading.trim_start_matches('#')))
                .any(|slug| slug == wanted);
            assert!(
                found,
                "docs/scene-to-stream-tutorial.md links `{target}`, but \
                 docs/{path} has no heading with the anchor `{anchor}`"
            );
        }
    }
}

#[test]
fn ci_aggregate_evaluates_every_required_job() {
    // `CI` is a required status check on `develop`, so it has to judge the whole
    // `needs` context. It used to interpolate one `needs.<job>.result` per line:
    // `render_smoke` was missing from that list (a failing Render Smoke could
    // not turn `CI` red) and a job cancelled before it started surfaced only as
    // "A required CI job finished with: abandoned", naming neither the job nor
    // the recovery.
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("CI_NEEDS_JSON: ${{ toJSON(needs) }}")
            && ci.contains("python3 scripts/check-ci-jobs.py"),
        "the CI aggregate job must evaluate the whole needs context"
    );
    assert!(
        !ci.contains("A required CI job finished with")
            && !ci.contains("${{ needs.lints.result }}"),
        "the CI aggregate job must not fall back to the hand-maintained result list"
    );
    assert!(
        ci.contains("scripts/check-ci-jobs.py --self-test"),
        "CI must run the aggregate evaluator self-test"
    );
    assert!(
        ci.contains("render_smoke, resource_metrics"),
        "`CI` must still depend on render_smoke; the evaluator now covers it"
    );

    let checker = read("scripts/check-ci-jobs.py");
    for marker in [
        "def evaluate",
        "sorted(needs)",
        "--self-test",
        "abandoned",
        "gh run rerun",
    ] {
        assert!(
            checker.contains(marker),
            "check-ci-jobs.py must contain {marker}"
        );
    }
}
/// The jobs the aggregate `CI` job depends on.
///
/// The aggregate used to interpolate one `needs.<job>.result` per line, so the
/// tests asserted on those strings. It now hands the whole `needs` context to
/// `scripts/check-ci-jobs.py`; what makes a job gate the check is its membership
/// in `needs`, which is what these helpers read.
fn aggregate_needs(ci: &str) -> Vec<String> {
    let job = ci
        .split("    name: CI\n")
        .nth(1)
        .or_else(|| ci.split("    name: CI\r\n").nth(1))
        .expect("the CI aggregate job must exist");
    let line = job
        .lines()
        .find(|line| line.trim_start().starts_with("needs: ["))
        .expect("the CI aggregate job must list its needs");
    line.trim()
        .trim_start_matches("needs: [")
        .trim_end_matches(']')
        .split(',')
        .map(|entry| entry.trim().to_string())
        .filter(|entry| !entry.is_empty())
        .collect()
}

fn assert_aggregate_requires(ci: &str, job: &str) {
    let needs = aggregate_needs(ci);
    assert!(
        needs.iter().any(|entry| entry == job),
        "the CI aggregate job must require `{job}` in needs (found: {needs:?})"
    );
}

/// A workflow that runs a repository script is only as reliable as the file
/// being in the checkout.
///
/// The aggregate once failed with `python3: can't open file
/// .../scripts/check-ci-jobs.py` although both the step and the script were
/// part of the branch: a merge of `develop` into the pull request had dropped
/// the file. The scan below reads every `python3 scripts/<name>` invocation in
/// the workflow and checks it against the working tree, so a dropped or renamed
/// script fails here instead of on a 20-minute CI run.
/// `scripts/branch-hygiene.py` decides whether a gone branch may be deleted, so
/// its `git for-each-ref` parsing, PR mapping and exit-code rule are the parts
/// that can rot unseen. The self-test covers them; this pin keeps that self-test
/// wired into the two places that run the other script self-tests.
#[test]
fn branch_hygiene_self_test_is_wired_into_ci_and_the_pre_push_hook() {
    let script = read("scripts/branch-hygiene.py");
    assert!(
        script.contains("\"--self-test\"") && script.contains("def self_test()"),
        "scripts/branch-hygiene.py must keep its --self-test entry point"
    );

    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("python3 scripts/branch-hygiene.py --self-test"),
        "the Lints job must run the branch-hygiene self-test"
    );

    let hook = read(".githooks/pre-push");
    assert!(
        hook.contains("python scripts/branch-hygiene.py --self-test"),
        "the pre-push fast stage mirrors the Lints-job self-tests"
    );
}

/// `generate-action-pins.py` owns a file, so a flag it does not know must not
/// fall through to the write path: before #444 `--help` printed nothing and
/// rewrote `docs/ci-action-pins.md`, which looked like a local modification git
/// could not diff. This runs the script and compares the doc's bytes.
#[test]
fn the_action_pin_generator_help_writes_nothing() {
    let doc = repo_file("docs/ci-action-pins.md");
    let before = std::fs::read(&doc).expect("read docs/ci-action-pins.md");
    let script = repo_file("scripts/generate-action-pins.py");

    // `python3` first: on macOS runners `python` is a stub that exits non-zero
    // with a hint instead of running anything, and only an interpreter that
    // actually runs can tell us whether the script behaves.
    let mut failures = Vec::new();
    let mut output = None;
    for python in ["python3", "python"] {
        match std::process::Command::new(python)
            .arg(&script)
            .arg("--help")
            .output()
        {
            Ok(attempt) if attempt.status.success() => {
                output = Some(attempt);
                break;
            }
            Ok(attempt) => failures.push(format!(
                "{python}: {}",
                String::from_utf8_lossy(&attempt.stderr).trim()
            )),
            Err(error) => failures.push(format!("{python}: {error}")),
        }
    }
    let Some(output) = output else {
        // Nothing to verify with: report it rather than pretending the script is
        // fine, but do not fail a checkout for lacking an interpreter.
        eprintln!(
            "skipping: no working python interpreter ({})",
            failures.join("; ")
        );
        return;
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Usage:") && stdout.contains("--check"),
        "`--help` must print the usage text, got: {stdout}"
    );
    assert!(
        std::fs::read(&doc).expect("re-read docs/ci-action-pins.md") == before,
        "`--help` must not touch docs/ci-action-pins.md"
    );
}

#[test]
fn every_script_the_workflow_runs_exists_in_the_repository() {
    let ci = read(".github/workflows/ci.yml");
    let mut checked = 0;
    for line in ci.lines() {
        let Some(rest) = line.split("python3 scripts/").nth(1) else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
            .collect();
        assert!(!name.is_empty(), "unparseable script reference: {line}");
        let path = format!("scripts/{name}");
        assert!(
            repo_file(&path).is_file(),
            "the workflow runs {path} but the repository does not contain it"
        );
        checked += 1;
    }
    assert!(
        checked >= 1,
        "the scan found no python3 scripts/<name> invocation in ci.yml"
    );
    let aggregate = read("scripts/check-ci-jobs.py");
    assert!(
        aggregate.contains("def evaluate("),
        "the aggregate evaluator lost its evaluation function"
    );
}

/// The text of the aggregate `CI` job: its `name: CI` line up to the next job
/// key at the same indentation.
fn aggregate_job_body(ci: &str) -> String {
    let normalised = ci.replace("\r\n", "\n");
    let header = "    name: CI\n";
    let start = normalised
        .find(header)
        .expect("the CI aggregate job must exist")
        + header.len();
    let mut body = String::new();
    for line in normalised[start..].lines() {
        let is_next_job = line.starts_with("  ")
            && !line.starts_with("   ")
            && !line.trim_start().starts_with('#')
            && line.trim_end().ends_with(':');
        if is_next_job {
            break;
        }
        body.push_str(line);
        body.push('\n');
    }
    body
}

/// The aggregate job runs a repository script, so it needs the checkout first.
///
/// Without it the job finished in three seconds with `python3: can't open file
/// .../scripts/check-ci-jobs.py` while all thirteen required jobs were green.
#[test]
fn ci_aggregate_checks_out_the_repository_before_running_its_script() {
    let body = aggregate_job_body(&read(".github/workflows/ci.yml"));
    let checkout = body.find("actions/checkout").unwrap_or_else(|| {
        panic!("the CI aggregate job must check out the repository; steps were:\n{body}")
    });
    let script = body
        .find("python3 scripts/check-ci-jobs.py")
        .expect("the CI aggregate job must run the evaluator");
    assert!(
        checkout < script,
        "the CI aggregate job must check out the repository before running the evaluator"
    );
}

/// Issue #391: a Debian mirror outage must not fail the required `Lints` job
/// before the asset comparison runs.
///
/// The assets step built its tool image from `snapshot.debian.org` on every pull
/// request, so a CDN 503 turned `Lints` (and the aggregate `CI`) red on unrelated
/// PRs while the comparison itself never executed. The image is now published
/// once and pinned by digest, the local build retries with real backoff, and the
/// Dockerfile falls back to `deb.debian.org` — the pinned ImageMagick base keeps
/// the canonical output identical either way.
#[test]
fn assets_tool_image_is_pinned_and_survives_a_snapshot_mirror_outage() {
    let dockerfile = read("scripts/assets-tool.Dockerfile");
    assert!(
        dockerfile.contains("dpokidov/imagemagick:7.1.2-12@sha256:"),
        "the assets tool image must keep its pinned ImageMagick base"
    );
    assert!(
        dockerfile.contains("snapshot.debian.org"),
        "the tool layer must try the pinned Debian snapshot first"
    );
    assert!(
        dockerfile.contains("deb.debian.org") && dockerfile.contains("falling back"),
        "the tool layer must fall back to deb.debian.org and log that it did"
    );
    assert!(
        dockerfile.contains("python3") && dockerfile.contains("git"),
        "check-assets.py needs python3 and git inside the container"
    );

    for line in read("scripts/assets-tool-image.txt").lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        assert!(
            line.contains("@sha256:"),
            "the assets tool image must be pinned by digest: {line}"
        );
    }

    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("python3 scripts/assets-tool-image.py --self-test")
            && ci.contains("python3 scripts/assets-tool-image.py --resolve"),
        "the assets step must self-test and resolve its image through the script"
    );
    assert!(
        !ci.contains("assets image build failed (attempt"),
        "the retry loop moved into scripts/assets-tool-image.py; its backoff is tested there"
    );
    assert!(
        !ci.contains("rivulet-assets.Dockerfile"),
        "the tool image must be the committed scripts/assets-tool.Dockerfile"
    );

    let workflow = read(".github/workflows/assets-tool-image.yml");
    assert!(
        workflow.contains("workflow_dispatch"),
        "publishing the tool image must stay a manual workflow"
    );
    assert!(
        workflow.contains("scripts/assets-tool.Dockerfile") && workflow.contains("docker push"),
        "the workflow must build and push the shared tool image"
    );
    assert!(
        workflow.contains("RepoDigests") && workflow.contains("scripts/assets-tool-image.txt"),
        "the workflow must print the digest the pin file expects"
    );
    let header = workflow.split("jobs:").next().unwrap_or_default();
    assert!(
        !header.contains(": write"),
        "the publish workflow must keep write scopes job-level; Scorecard fails a          workflow-level write permission as Token-Permissions"
    );
    assert!(
        workflow.contains("check action pins") || workflow.contains("actions/checkout@3d3c42e5"),
        "the publish workflow must use a pinned checkout action"
    );
}

/// `docker pull` and `docker build` print progress on stdout, while `ci.yml`
/// captures `--resolve` with `$(...)`. Letting that progress through produced a
/// multi-line "reference" and `docker: invalid reference format` (exit 125) on
/// the first pull of the published tool image.
#[test]
fn assets_tool_resolver_keeps_stdout_for_the_image_reference_only() {
    let resolver = read("scripts/assets-tool-image.py");
    assert!(
        resolver.contains("stdout=sys.stderr"),
        "docker output must go to stderr so `--resolve` prints only the reference"
    );
}
#[test]
fn issue_525_workspace_manager_and_secret_free_export_are_pinned() {
    let core = read("rivulet-core/src/workspace.rs");
    for needle in [
        "pub const WORKSPACE_VERSION: u32 = 1;",
        "pub struct WorkspaceStore",
        "pub struct SceneCollection",
        "pub struct Profile",
        "pub struct ProfilesExport",
        "#[serde(default)]",
        "pub fn create_collection(",
        "pub fn rename_collection(",
        "pub fn duplicate_collection(",
        "pub fn delete_collection(",
        "pub fn switch_collection(",
        "pub fn create_profile(",
        "pub fn rename_profile(",
        "pub fn duplicate_profile(",
        "pub fn delete_profile(",
        "pub fn switch_profile(",
        "WorkspaceError::LastCollection",
        "WorkspaceError::LastProfile",
        "pub fn export_collection_json(",
        "pub fn export_profiles_json(",
        "SceneManager::export_json",
        "pub fn repair(",
        "clear_history",
        "set_context_names",
    ] {
        assert!(core.contains(needle), "workspace store must keep {needle}");
    }
    // Exports must stay secret-free: no credential or token field may enter
    // the production workspace model or its export structs (the workspace test
    // module asserts that the exported JSON has no secret fields).
    let (production, _) = core.split_once("#[cfg(test)]").unwrap_or((&core, ""));
    for forbidden in [
        "stream_key",
        "access_token",
        "refresh_token",
        "oauth",
        "client_secret",
        "password",
    ] {
        assert!(
            !production.contains(forbidden),
            "workspace exports must not carry {forbidden}"
        );
    }
    let export_profiles = core
        .split_once("pub fn export_profiles_json(")
        .map(|(_, rest)| {
            rest.split_once("\n    }")
                .map(|(body, _)| body)
                .unwrap_or(rest)
        })
        .expect("export_profiles_json must exist");
    assert!(
        export_profiles.contains("ProfilesExport")
            && !export_profiles.contains("sources")
            && !export_profiles.contains("scenes"),
        "profile export must only carry id and name"
    );
    let profile_struct = production
        .split_once("pub struct Profile {")
        .map(|(_, rest)| {
            rest.split_once(
                "
}",
            )
            .map(|(body, _)| body)
            .unwrap_or(rest)
        })
        .expect("Profile struct must exist");
    assert!(
        profile_struct.contains("pub id: Uuid")
            && profile_struct.contains("pub name: String")
            && !profile_struct.contains("token")
            && !profile_struct.contains("secret"),
        "Profile must stay named app context (id + name) only"
    );
    let collections = core
        .split_once("pub fn export_collection_json(")
        .map(|(_, rest)| {
            rest.split_once("\n    }")
                .map(|(body, _)| body)
                .unwrap_or(rest)
        })
        .expect("export_collection_json must exist");
    assert!(
        collections.contains("export_json()")
            && !collections.contains("sources")
            && !collections.contains("stream_key"),
        "collection export must use the existing secret-free scene JSON"
    );

    let views = read("rivulet-gui/src/app/views/workspace.rs");
    for needle in [
        "migrate_workspace_from_legacy",
        "sync_workspace_from_live",
        "load_collection_into_live",
        "load_active_collection_into_live",
        "handle_workspace_repairs",
        "switch_collection(",
        "switch_profile(",
        "create_workspace_collection(",
        "create_workspace_profile(",
        "duplicate_workspace_collection(",
        "duplicate_workspace_profile(",
        "rename_workspace_collection(",
        "rename_workspace_profile(",
        "delete_workspace_collection(",
        "delete_workspace_profile(",
        "request_delete_workspace_collection(",
        "request_delete_workspace_profile(",
        "export_workspace_collection_file(",
        "export_profiles_file(",
        "import_workspace_collection_file(",
        "import_obs_collection_into(",
        "workspace_switch_blocked_output",
        "PendingConfirmation::DeleteCollection",
        "PendingConfirmation::DeleteProfile",
        "workspace_active_pair",
    ] {
        assert!(
            views.contains(needle),
            "the workspace GUI manager must keep {needle}"
        );
    }
    let scenes = read("rivulet-gui/src/app/views/scenes.rs");
    for needle in [
        "workspace_active_pair",
        "workspace_manager_open",
        "export_workspace_collection_file(",
        "import_workspace_collection_file(",
        "dispatch_scene_undo()",
        "dispatch_scene_redo()",
        "set_studio_mode(",
    ] {
        assert!(
            scenes.contains(needle),
            "the Scenes view must keep {needle}"
        );
    }
    let gui = read("rivulet-gui/src/app.rs");
    for needle in [
        "migrate_workspace_from_legacy()",
        "sync_workspace_from_live()",
        "handle_workspace_repairs(",
        "load_active_collection_into_live()",
        "workspace_warning",
        "PendingConfirmation::DeleteCollection",
        "PendingConfirmation::DeleteProfile",
    ] {
        assert!(gui.contains(needle), "the app must keep {needle}");
    }
    let i18n = read("rivulet-core/src/i18n.rs");
    for key in [
        "workspace_manager_open",
        "workspace_manager_title",
        "workspace_manager_hint",
        "workspace_active_pair",
        "workspace_active_entry",
        "workspace_collections_section",
        "workspace_profiles_section",
        "workspace_switch_blocked_output",
        "workspace_last_collection",
        "workspace_last_profile",
        "workspace_repaired_warning",
        "confirm_dialog_delete_collection_title",
        "confirm_dialog_delete_collection_message",
        "confirm_dialog_delete_profile_title",
        "confirm_dialog_delete_profile_message",
    ] {
        assert_eq!(
            i18n.matches(&format!("\"{key}\"")).count(),
            2,
            "{key} must exist in both the English and the German locale"
        );
    }
    let scene_doc = read("docs/scene-management.md");
    assert!(
        scene_doc.contains("Scene collections and profiles (#525)")
            && scene_doc.contains("WorkspaceStore")
            && scene_doc.contains("secret-free"),
        "docs/scene-management.md must document the workspace manager and export boundary"
    );
    assert!(
        read("docs/ui-design.md").contains("Menu bar (#526)")
            && read("docs/ui-design.md").contains("Profile settings follow-up (#525)"),
        "docs/ui-design.md must document the menu bar and the profile-settings follow-up"
    );
    assert!(
        read("docs/user-guide.md").contains("Szenensammlungen und Profile (#525)"),
        "docs/user-guide.md must document collections and profiles"
    );
    let changelog = read("CHANGELOG.md");
    assert!(
        changelog.contains("(#525)") && changelog.contains("(#526)"),
        "CHANGELOG.md must mention both issues"
    );
}

#[test]
fn issue_526_menu_structure_and_shared_action_paths_are_pinned() {
    let gui = read("rivulet-gui/src/app.rs");
    let top_bar = gui
        .split_once("fn draw_top_bar(")
        .map(|(_, rest)| {
            rest.split_once("\n    fn menu_hotkey_hint")
                .map(|(body, _)| body)
                .unwrap_or(rest)
        })
        .expect("draw_top_bar must exist");
    for call in [
        "self.draw_file_menu(ui);",
        "self.draw_edit_menu(ui);",
        "self.draw_view_menu(ui);",
        "self.draw_docks_menu(ui);",
        "self.draw_profile_menu(ui);",
        "self.draw_collection_menu(ui);",
        "self.draw_tools_menu(ui);",
        "self.draw_help_menu(ui);",
    ] {
        assert!(top_bar.contains(call), "the top bar must keep {call}");
    }
    for needle in [
        "fn draw_file_menu(",
        "fn draw_edit_menu(",
        "fn draw_view_menu(",
        "fn draw_docks_menu(",
        "fn draw_profile_menu(",
        "fn draw_collection_menu(",
        "fn draw_tools_menu(",
        "fn draw_help_menu(",
        "fn menu_item(",
        ".shortcut_text(",
        ".binding_for_action(action)",
        ".map(|_| self.hotkeys.label_for(action))",
        "self.dispatch_scene_undo()",
        "self.dispatch_scene_redo()",
        "self.copy_selected_composition_source()",
        "self.paste_scene_item_clipboard()",
        "self.delete_selected_composition_source()",
        "self.set_studio_mode(!studio_enabled)",
        "self.set_replay_buffer_enabled(!replay_active)",
        "self.save_replay_now()",
        "self.open_workspace_manager()",
        "self.switch_collection(*id)",
        "self.switch_profile(*id)",
        "on_disabled_hover_text(self.tr(\"workspace_switch_blocked_output\"))",
        "for view in AppView::all()",
        "view.shortcut_hint()",
        "self.navigate_to_settings_section(",
        "self.open_logs_folder()",
        "self.tr(\"crash_report_menu\")",
        "ui.add_enabled(crashed, upload)",
        ".selected(self.view == *view)",
        "self.tr(\"view_reset_layout_unavailable\")",
        "self.tr(\"dock_user_docks_unavailable\")",
    ] {
        assert!(gui.contains(needle), "the menu bar must keep {needle}");
    }
    let scenes = read("rivulet-gui/src/app/views/scenes.rs");
    for needle in [
        "self.dispatch_scene_undo()",
        "self.dispatch_scene_redo()",
        "self.set_studio_mode(studio_enabled)",
        "workspace_active_pair",
        "workspace_manager_open",
    ] {
        assert!(
            scenes.contains(needle),
            "the Scenes controls must share the menu action path: {needle}"
        );
    }
    let stream = read("rivulet-gui/src/app/views/stream.rs");
    assert!(
        stream.contains("chat_dock_visible") && stream.contains("alerts_dock_visible"),
        "the Docks menu must control the real Stream docks"
    );
    let i18n = read("rivulet-core/src/i18n.rs");
    for key in [
        "file_menu",
        "edit_menu",
        "view_menu",
        "docks_menu",
        "profile_menu",
        "collection_menu",
        "tools_menu",
        "help_menu",
        "edit_undo",
        "edit_redo",
        "view_switch_workspace",
        "view_enter_studio_mode",
        "view_leave_studio_mode",
        "dock_chat",
        "dock_alerts",
        "dock_stats",
        "tools_replay_buffer",
        "help_documentation",
    ] {
        assert_eq!(
            i18n.matches(&format!("\"{key}\"")).count(),
            2,
            "{key} must exist in both the English and the German locale"
        );
    }
    assert!(
        read("docs/user-guide.md").contains("Menüleiste und Tastenkürzel (#526)"),
        "docs/user-guide.md must document the menu bar"
    );
}
