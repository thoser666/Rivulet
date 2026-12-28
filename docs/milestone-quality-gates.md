# Milestone Quality Gates

This document defines the product-quality gate for every milestone after the
recording foundation. It complements automated tests and code review with a
repeatable check of usability, accessibility, platform behavior, diagnostics,
and user trust.

A milestone is not complete merely because its implementation and unit tests are
green. Its advertised workflows must also be understandable, recoverable, and
usable on the platforms and display configurations that the milestone supports.

## Gate levels

Use the smallest gate that matches the change, then run the full gate before a
milestone is closed or a release channel changes.

| Level | When to use | Required evidence |
| --- | --- | --- |
| Feature check | One isolated feature or bug fix | Focused workflow, regression test, error path |
| Milestone check | Milestone implementation complete | Common checks plus milestone-specific matrix |
| Release check | Beta, RC, or stable release | Full platform matrix, accessibility review, diagnostics, open-findings decision |

The M2 review in [`m2-ui-ux-review.md`](m2-ui-ux-review.md) is the first full
milestone-check implementation. Future milestone reports should use the same
structure and link their evidence from release notes.

## Common gate for every milestone

Run these checks for all user-facing work, including CLI, API, and background
features where the equivalent developer workflow applies.

### Core workflow

- The primary task can be completed from a clean profile without undocumented
  setup steps.
- The current state, active target, progress, and completion result are visible.
- Actions have predictable placement, labels, icons, and disabled states.
- Long names, empty states, first-run states, and unavailable hardware have an
  intentional presentation.
- Cancel, retry, undo, and recovery behavior are clear where an operation can
  fail or take more than a moment.

### Accessibility and visual quality

- Keyboard navigation reaches all primary actions and has a logical focus order.
- Focus is visible in dark and light themes and is not conveyed by color alone.
- Text, controls, status colors, and disabled states remain readable at the
  supported display scales, including 125% and 150% on desktop platforms.
- No important labels, controls, status messages, or dialogs overlap or clip at
  the minimum supported window size.
- Localization does not mix languages in one workflow and translated text fits
  its containers.
- Motion is brief, purposeful, non-blocking, and does not hide state changes.

### Reliability and recovery

- The UI thread remains responsive during capture, encoding, streaming, update,
  refresh, and transition operations.
- Failure states are shown in the GUI, not only in a console or log file.
- Logs and crash diagnostics identify the failing operation without exposing
  stream keys, credentials, or unnecessary personal paths.
- Restarting after a failure does not silently discard persistent settings or
  leave a false active state.
- Platform limitations and fallback backends are named in the UI and docs.

### Automated baseline

Run the checks appropriate for the repository state before manual review:

```bash
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Also run the applicable CI checks: workflow linting, ShellCheck, action-pin
validation, asset drift, signing/packaging tests, parity checks, and the
roadmap-sync check (README overview table + gates doc vs the GitHub
milestones — see [`roadmap-sync-check.md`](roadmap-sync-check.md)). Hardware,
GPU, WebView, and display-server checks must be marked `PASS`, `BLOCKED`, or
`N/A` with a reason; they must not be silently omitted.

## Cross-cutting resource-efficiency gate

This gate applies to **every milestone M0–M12**, in addition to the milestone-specific checks below. It is scaled to the feature: a CLI or API feature may use process CPU/RAM and determinism measurements, while capture/rendering features must also measure frame time, GPU, queues, and power where available.

Use [`resource-efficiency-goal.md`](resource-efficiency-goal.md) as the source of thresholds and methodology. Every milestone report must record:

- CPU and GPU impact compared with a documented baseline;
- p95/p99 frame-time impact and 1% lows for interactive video/game workflows;
- memory usage and growth over a representative session;
- behavior when a resource or hardware budget is unavailable;
- queue bounds, cancellation, and UI responsiveness;
- `PASS`, `BLOCKED`, or `N/A` for hardware-only measurements, including a reason.

| Milestone | Minimum resource-efficiency evidence |
| --- | --- |
| M0 | Capture/recording CPU, GPU, RAM, frame-time baseline |
| M1 | Encoder, audio, overlay, replay-buffer overhead |
| M2 | Scene composition, preview, transitions, and source-count scaling |
| M3 | Fan-out queues, reconnect isolation, bitrate and delay overhead |
| M4 | Replay, filters, remux, and virtual-camera resource behavior |
| M5 | Plugin, hotkey, updater, and cross-platform overhead/fallback behavior |
| M6 | Chat/replay fan-out, restream concurrency, remote-control, and clip-write overhead |
| M7 | Headless resource limits and deterministic CI execution |
| M8 | Host-application overhead, lifecycle, and bounded background work |
| M9 | GPU-direct, zero-copy, renderer, thermal, and battery measurements |
| M10 | Local model CPU/RAM/VRAM budget, responsiveness, and graceful degradation |
| M11 | Layout persistence, registry/plugin overhead, sandbox limits, and failure isolation |
| M12 | Shared master bus DSP, persistence, and cross-platform strip overhead |

A milestone cannot claim resource efficiency from compilation or unit tests alone. Attach the report or mark the measurement `BLOCKED`/`N/A`; never silently omit it.

## Milestone-specific gates

### M2: Scenes and Composition

Use the complete workflow and accessibility matrix in
[`m2-ui-ux-review.md`](m2-ui-ux-review.md). The review must cover:

- Scene creation, organization, collections/profiles, duplication, and removal.
- Preview/Program Studio Mode, Take, Cut/Fade transitions, and recovery from a
  failed or interrupted transition.
- Source identity, per-scene composition, transforms, crop, visibility, lock,
  z-order, and undo/redo.
- Game/window/monitor selection, live preview refresh, and platform fallbacks.
- Small windows, DPI scaling, dark/light themes, keyboard focus, localization,
  and empty/error states.

Exit rule: no open Blocker or Critical finding; every High finding is fixed or
assigned to a follow-up milestone with an owner and issue.

### M3: Streaming

Review the complete lifecycle on every supported streaming platform or protocol:

- Configure a destination without displaying or persisting a stream key in the
  wrong place; the UI must mask the key and logs/diagnostics must never include it.
- Validate URL, platform, codec, audio, and bitrate settings before connecting;
  reject empty keys and non-TLS URLs for platform presets before starting.
- Verify Twitch, YouTube, Kick, and custom presets show the selected destination,
  quality preset, and effective bitrate without requiring the user to remember
  endpoint details.
- Start, observe, pause or stop, reconnect, and recover from network loss.
- Distinguish Connecting, Good, Warning, Poor, Offline, and authentication
  failure states with actionable text.
- Verify dual output does not duplicate controls or hide which output failed.
- Confirm stream-key masking, safe clipboard behavior, and log redaction.
- Verify adaptive bitrate is opt-in, stays within configured minimum/maximum bounds,
  lowers quality on Poor health, and recovers conservatively on Good health; the
  current policy layer must not be presented as live encoder reconfiguration until
  that integration is complete.
- Verify stream delay is opt-in, bounded, visible in status, and does not block the
  UI; test zero, typical, and maximum accepted delay values.
- Verify Multitrack Video clearly reports the selected track count and refuses
  unsupported values; do not claim per-track transport negotiation until it is
  implemented.
- Test narrow windows and long platform/server names.

Exit evidence: a redacted stream-health recording or screenshots, preset and
validation results, adaptive-bitrate boundary tests, delay-boundary tests,
multitrack configuration tests, reconnect results, and a protocol/platform
compatibility table.

### M4: Advanced Output and Capture

Review output safety and data-loss behavior:

- Save Replay is discoverable, reports the exact output path, and handles an
  empty or too-short buffer without a false success.
- Remux, format conversion, file splitting, and recording recovery explain
  progress, cancellation, overwrite behavior, and partial files.
- Filters expose safe defaults, reset behavior, bypass state, and meaningful
  unsupported-plugin errors.
- Virtual camera lifecycle is visible to other applications and has a clear
  stop/release path.
- Audio ducking, master mix, and VST/plugin failures cannot silently mute the
  wrong source or crash the recording.

Exit evidence: valid output files, failure/recovery cases, and a data-loss review.

### M5: Ecosystem and Platform Parity

**Milestone closed.** All engineering criteria below are met (plugin Phase 3
shipped via PR #146). Recorded descopes: the OBS compatibility layer moved to
M11 ([#147](https://github.com/thoser666/Rivulet/issues/147)); real signing
identities wait on certificate purchase ([#50](https://github.com/thoser666/Rivulet/issues/50),
kept open outside the milestone); macOS live on-device verification is
hardware-blocked (one manual session on a physical Mac).

Review trust, permissions, installation, and cross-platform consistency:

- Installer, updater, signing failure, rollback, and restart paths are clear.
- Plugin installation identifies publisher, permissions, compatibility, and
  sandbox status before activation.
  - **Status note:** the WASM plugin runtime core (RFC
    [`docs/plugin-system-rfc.md`](plugin-system-rfc.md) Phases 1–2) is shipped
    — manifest validation, sandboxed lifecycle with fuel/timeout limits, crash
    isolation, and core host imports are implemented and tested. Phase 3 (the
    **installation/permission approval UI**, "identifies … before activation")
    is also shipped: the Settings → Plugins section scans the install root,
    shows publisher/type/host-API/sandbox status per bundle, records
    per-capability user decisions (`plugin_registry.rs`, persisted in the app
    state), and gates enabling on a completed review — sensitive capabilities
    (secrets/capture) stay denied for WASM regardless of the stored approval.
    The OBS compatibility layer was **descoped to M11**
    ([#147](https://github.com/thoser666/Rivulet/issues/147)): it is a
    transition convenience for existing OBS users, not a requirement for
    Rivulet's own plugin ecosystem, and lives with the M11 plugin-platform
    work. The gate bullet below applies to that layer once M11 implements it.
- OBS compatibility mode is explicitly marked as a compatibility/risk boundary.
  - **Status note:** not implemented in M5 (descoped to M11, #147); the
    acceptance criteria there include the explicit risk-boundary labeling.
- Global hotkeys and remapping show conflicts, scope, reserved keys, and reset.
- Windows, macOS, and Linux expose equivalent core workflows or clearly label
  platform-specific limitations.
- Accessibility, locale coverage, and diagnostics are checked in each package.

Exit evidence: [platform feature matrix](platform-feature-matrix.md), installer/update recordings, and plugin
trust/permission review.

### M6: Creator Toolkit and Interactivity

**Status: Done** — all 4 features are shipped and their issues are closed
(#97 auto-clips, #98 restream, #99 remote companion, #154 multi-track audio
routing); the completion report records the honest follow-ups:
[`docs/m6-creator-toolkit-completion-report.md`](m6-creator-toolkit-completion-report.md).
Per-criterion status below.

Review creator workflows that build on shipped chat/replay/remote building
blocks:

- Chat-driven auto-clips respect per-channel enable/disable, thresholds,
  cooldown, and duration; a clip is only saved when a real replay buffer is
  available and the save reports the exact output path.
  - **Status note:** shipped (PR merged, #97 closed) — sliding-window
    message-rate detector plus `!clip` command, threshold/window/cooldown
    configurable in the Stream view, replay-buffer availability checked
    before saving, i18n EN/DE.
- Restreaming to multiple platforms keeps per-platform keys, bitrates, and
  health independent; one failing target never takes down the others or the
  local recording.
  - **Status note:** shipped (PR merged, #98 closed) — per-target name/
    platform/ingest/key persisted, independent per-target health
    (Connecting/Live/Degraded/Failed), max 4 targets with duplicate-name
    protection.
- Mobile/HTTP remote control is authenticated, bound to the LAN where
  configured, and cannot start or stop streams without explicit permission.
  - **Status note:** shipped (PR merged, #99 closed) — self-contained
    mobile page (no CDN), explicit LAN bind, LAN-requires-password policy,
    permission gate for remote stream start/stop; see
    [`docs/remote-companion.md`](remote-companion.md).
- Multi-track audio routing: per-source volume/mute/filter settings and the
  record/stream routing matrix survive a persist→restore round-trip; a source
  routed to record never reaches the stream and vice versa; zero record-routed
  sources starts recording with a warning and no audio tracks; per-app capture
  degrades gracefully where the platform lacks it (macOS loopback hint).
  - **Status note:** shipped (PRs merged, #154 closed) — Phases 1–5
    implemented: engine routing matrix + persistence, mixer UI in all three
    placements, WASAPI per-app capture on Windows, PipeWire node capture on
    Linux, and the macOS system-loopback fallback (captured once, delivered to
    every routed Application source; Mixer hint about the sharing semantics).
    All quality-gate criteria in
    [`docs/m6-audio-routing.md`](m6-audio-routing.md) are checked. The resource
    report is done:
    [`docs/m6-audio-resource-report.md`](m6-audio-resource-report.md)
    (6 sources, full filter chains, PASS).
- Mixer parity: the same per-source controls (volume, mute, filters) are
  reachable in the Record view, the Stream view, and the Mixer view — macOS
  ships the same mixer controls as Windows/Linux (closes the M5 mixer follow-up).
  - **Status note:** shipped (Phase 2) — the shared per-source strip renders
    in all three placements (full routing matrix in the Mixer view, inline
    mixers with badges in the Record and Stream views), implemented in the
    same code path on Windows, Linux, and macOS; the M5 mixer follow-up is
    closed as part of it.
- Clip writes, restream fan-out, and remote sessions stay within the
  documented CPU/memory/frame-time budgets (see the resource table above).
  - **Status note:** evidenced — clip/restream/remote shipped and tested;
    the creator-session resource report is done
    ([`docs/m6-audio-resource-report.md`](m6-audio-resource-report.md)):
    6 routed audio sources with full filter chains in a live recording
    session stay at push p99 ≤ 60 µs, CPU delta ≈ 0 and memory growth
    ≤ 3.2 MiB; video-path frame time remains G5's capture-side gate.

Exit evidence: clip trigger/save tests, per-target restream failure tests,
remote-auth tests, audio-routing round-trip/routing-separation tests, and a
resource report for active creator sessions.

### M7: Automation and Determinism

**Status: Complete (conditional: one assigned follow-up)** — spec:
[`docs/m7-automation.md`](m7-automation.md); workstream issues #186–#192 on the
M7 milestone (headless CLI, deterministic clock, golden-frame tests, CI
rendering, reproducible distribution, inspector, scene-item copy/paste) are all
closed and merged. Completion review:
[`docs/m7-automation-completion-report.md`](m7-automation-completion-report.md).

This is a developer-experience gate as well as a UI gate:

- CLI help, examples, configuration errors, and exit codes are actionable.
- A clean invocation produces deterministic output or reports every source of
  nondeterminism.
- Progress and cancellation work in terminals and CI without interactive-only
  assumptions.
- JSON/status output is stable, documented, and separated from human-readable
  diagnostics.
- Logs identify the pipeline, input, configuration, and failing stage without
  leaking secrets.
- Golden-frame, timestamp, and reproducibility failures show useful diffs.

Exit evidence: clean-machine command transcript, reproducibility comparison,
and machine-readable schema validation.

Per-workstream status:

- **#186 (headless CLI)** — shipped: `rivulet record`/`inspect` with TOML config,
  stable JSON status events, documented exit codes, graceful SIGINT/SIGTERM.
- **#187 (deterministic clock)** — shipped: injectable `SystemClock`/
  `VirtualClock`, and every remaining nondeterminism source *reported* with
  separate `reproducible`/`byte_reproducible` flags in the `stopped` event.
- **#188 (golden-frame tests)** — shipped: `rivulet_core::test_helpers` with
  `GoldenFrame`, `Timestamps` and `SceneState`, each failure naming the frame
  index or offending timestamp index.
- **#189 (CI rendering)** — shipped: `rivulet render` renders frame N
  deterministically, pushes video through the engine on the virtual clock, and
  drives a batch (one job per config, isolated failures, machine-readable
  summary with relative output paths). The `Render Smoke` job runs the shipped
  binary end-to-end on a clean runner and checks byte-identity, the PNG
  signature, the summary, and a real MP4 container.
- **#190 (reproducible distribution)** — shipped: one tested
  `scripts/release-manifest.py` generates and verifies `SHA256SUMS` for every
  published artifact, and a post-publish `verify_release` job re-downloads the
  live release and checks it. Per-channel bit-reproducibility is documented
  honestly — installers are content-deterministic (timestamps, harvested
  MSI GUIDs), not bit-identical, and `docs/release-platforms.md` says which is
  which and why.
- **#288 (rebuild-and-compare)** — shipped: `reproducible-build.yml` builds the
  release ref twice per platform on separate runners and compares the staged
  payload byte for byte (`scripts/reproducible-build.py`). Payload divergence
  fails the job and names the file; container/signature drift is reported as
  documented instead of gated; an uncomparable pair is `not comparable`, never a
  pass. The normalized inputs come from one script
  (`scripts/release-build-env.sh`) that the release build uses too, and the
  staging layout from `scripts/stage-release-payload.sh`, so the comparison
  measures the artefact that ships.
- **#191 (inspector)** — shipped: `rivulet inspect`/`record --dry-run` print the
  pipeline the engine would build plus a capability report, and a failing run
  appends a machine-readable `failed` object naming the stage
  (`usage`/`config`/`output`/`engine`/`finalize`) — the exit code is derived from
  that stage, so the report and the exit status cannot disagree.
- **#192 (scene-item copy/paste)** — shipped: `copy_scene_item` captures source
  plus binding verbatim (transforms, crop, lock, visibility, order),
  `paste_scene_item` duplicates into any scene (`" copy"` suffix) and can do so
  deterministically via `with_deterministic_ids` (UUIDv5 from source ID + target
  scene, so scripted pastes are idempotent); every paste lands on a paste-scoped
  undo/redo stack that the GUI undo dispatch prefers, plus copy/paste buttons and
  Scenes-view-scoped Ctrl+C/Ctrl+V and three i18n keys (EN/DE).

Exit evidence recorded by the completion report: the `Render Smoke` CI job runs
the shipped binary on a clean runner (byte-identity, PNG signature, batch
summary, real MP4 container), the `Verify published release` job re-downloads and
verifies the live release, the rebuild-and-compare job proves two independent
builds of the same ref produce identical payload bytes, and the schema guards in
`ci_pinning` pin all three contracts. The one finding that was assigned rather
than silently accepted — F-M7-002, the deferred `rivulet stream`
([#289](https://github.com/thoser666/Rivulet/issues/289)) — is closed by that
subcommand shipping as binary and library, gated by a loopback-RTMP end-to-end
test. F-M7-001 (rebuild-and-compare —
[#288](https://github.com/thoser666/Rivulet/issues/288)) is closed by that job.

### M8: Embeddable Engine and API

**Status: Delivered** — opened 2026-10-05, closed 2026-10-27. Six workstream
issues, #292, #293, #294, #295, #296 and #297 delivered. The milestone closed on
the exit evidence of #297, not on its own prose: an external consumer crate
built against the `cargo package` artifact, a warning-free `cargo doc`, the
example run matrix, a generated public-API overview, and the
[M8 completion report](m8-automation-completion-report.md), which records every
criterion below as satisfied, partial or open. Four follow-ups stay named
(F-M8-003 to F-M8-006) and are tracked in their own issues — the gate did not
close by declaring them finished. Three of them are closed since
(F-M8-003 by [#342](https://github.com/thoser666/Rivulet/issues/342), F-M8-005 by
[#344](https://github.com/thoser666/Rivulet/issues/344), F-M8-006 by
[#345](https://github.com/thoser666/Rivulet/issues/345)); F-M8-004 stays open for
the macOS/Metal half only — `PipeWireBackend` (Linux/Wayland) and
`MetalWgcBackend` (Windows) capture real frames now.

Review the API as a product consumed by another developer:

- Public names, defaults, error types, lifecycle, and thread-safety guarantees
  are coherent and documented.
- Examples compile and cover recording, streaming, dual output, encoders, and
  frame delivery.
- Feature detection and fallback results are available without parsing logs.
- Versioning, deprecation, migration, and compatibility policy are explicit.
- Invalid configuration fails early with typed, actionable errors.
- API docs and examples work without depending on GUI-only state.

Exit evidence: docs build, example build/run matrix, public API review, and a
small downstream-consumer smoke test.

Workstream issues:

- [x] [#292](https://github.com/thoser666/Rivulet/issues/292) — stabilized public
  API (crate-style types, semver policy, deprecation path). Covers the first,
  fourth and part of the second criterion. The `missing_docs` lint is a real
  crate attribute now, with an explicit, counted `#[allow(missing_docs)]`
  allow-list for the modules still missing item docs — see the closing note
  and F-M8-003.
- [x] [#293](https://github.com/thoser666/Rivulet/issues/293) — API docs plus a
  `rivulet-core/examples/` crate whose examples are **run**, not just built.
  Covers the GUI-independence criterion and, for the example criterion,
  every clause: frame delivery is demonstrated against the in-process API
  from #294 (`session_embed`, below), so no part of the example criterion
  is left open.
  - **Evidence:** the `Run rivulet-core examples (M8 #293)` step in the
    Build & Test job executes all seven examples (`simple_record`,
    `simple_stream`, `dual_output`, `encoder_config`, `engine_lifecycle`,
    `audio_routing`, `session_embed`) on every push and fails on a non-zero
    exit, so an example that stops running turns CI red instead of staying
    silently broken. The same seven are listed in the `rivulet-core` crate
    documentation ("Examples" section) and linked from the README M8
    overview; `ci_pinning` pins step, list and both links.
- [x] [#294](https://github.com/thoser666/Rivulet/issues/294) — in-process capture
  API so a foreign crate can record without starting the app. Covers the
  early-typed-errors criterion and the embedding promise itself.
  - **CLOSED — delivered and verified** — both layers exist and are now
    proven end-to-end. The typed early validation:
    `RecordingConfig::validate()` answers with `RecordingConfigError` that
    names the offending field and states the fix, checked per-parameter by
    `tests/recording_config.rs`, so invalid configuration fails before any
    pipeline construction with a typed, field-named, actionable error.
    The embedding entry point itself: the GUI-free `RecordingJob`
    (`rivulet-core/src/recording_job.rs`) validates, builds, runs and
    finalizes a whole session from a foreign crate — frames and audio
    pushed by the embedder, progress events, pause/resume/stop through a
    typed `JobState`/`JobError` contract, `Drop` finalizing like `stop()`,
    and an inspectable `pipeline_description()` (stream keys redacted
    before logging). Pinned by 29 tests in `tests/recording_job.rs`
    (explicit `[[test]]` target), including the acceptance-closing
    `audio_and_video_reach_the_file_and_a_local_rtmp_server_in_one_session`,
    which runs audio+video into file *and* stream in one session against a
    loopback RTMP fixture. The session entry point is also demonstrated
    end-to-end by `examples/session_embed.rs`, which CI runs with the other
    examples. Closed on GitHub after review of that evidence.
- [x] [#295](https://github.com/thoser666/Rivulet/issues/295) — feature detection
  and fallback as a queryable API with a machine-readable reason.
  **DELIVERED** — `detect_available_encoders_with_info()`
  probes the real GStreamer element factories per codec, `encoder_fallback_for_codec()`
  reports the chosen backend plus a `why_chosen` reason, and `why_not` strings are
  non-localised, so no log parsing is needed anywhere; `RecordingConfigDetect`
  plus `detect_container_availability()` cover the codec/container axis and are
  tested in `rivulet-core/tests/recording_config.rs`. The older per-encoder helper
  is deprecated and delegates to `detect_encoder_availability_for_codec()`, so it
  can no longer disagree with the structured API (F-M8-006, closed by
  [#345](https://github.com/thoser666/Rivulet/issues/345)).
- [x] [#296](https://github.com/thoser666/Rivulet/issues/296) — capture backends
  behind one stable trait, with explicit lifecycle and thread-safety promises.
  Feeds the first criterion.
  **DELIVERED — every supported platform captures** — the stable `CaptureBackend`
  trait (`list_windows` / `start_capture` / `name`), the three backends and the
  `game_capture` refactor onto it are delivered with the regression tests in
  `tests/capture_backend.rs` and the stability matrix in
  `docs/capture-backends.md`. `XCapBackend` (Linux/X11), `PipeWireBackend`
  (Linux/Wayland portal screencast) and `MetalWgcBackend` (Windows Graphics
  Capture) all produce real frames and answer `BackendUnavailable` only off their
  own platform; the macOS/Metal half is still unimplemented (F-M8-004).
- [x] [#297](https://github.com/thoser666/Rivulet/issues/297) — exit evidence:
  downstream-consumer smoke test, docs build, example run matrix, public API
  review and the M8 completion report. Started only once #292 was delivered; it
  closed the milestone, it did not work toward it.
  - **CLOSED — delivered and verified.** `downstream-smoke/` is a crate of its
    own — not a workspace member, no internal paths, `rivulet-core` as its only
    dependency — and `scripts/run-downstream-smoke.sh` builds and runs it
    against the unpacked `cargo package` artifact, i.e. the file set
    `cargo publish` would upload, on Linux in the Build & Test job with
    `RIVULET_DOWNSTREAM_REQUIRE_AUDIO=1`. `cargo doc --workspace --no-deps`
    runs with `RUSTDOCFLAGS=-D warnings` on all three platforms of the Build &
    Test matrix and is at zero warnings, from 22 broken intra-doc links in
    `rivulet-core` and six more in the other crates.
    `docs/api-overview.md` is generated from `lib.rs` by
    `scripts/generate-api-overview.py` and checked on every push. Running the
    doc build on every platform is what makes it cover `cfg`-gated items: rustdoc
    only sees the branches that compile on the runner, and that gap left
    `ShmFrameReader`'s non-Windows stub methods undocumented until #436 changed
    Linux code (F-M8-004). This closes F-M8-001 and F-M8-002, the two evidence
    gaps the first conditional pass recorded.

The gate closed on the criteria above with four follow-ups named in the report
rather than absorbed into a "done" verdict: F-M8-003 (`missing_docs` activated with a pinned per-module allow-list, **closed by
[#342](https://github.com/thoser666/Rivulet/issues/342)** once that list reached
zero), F-M8-004 (the macOS/Metal half — PipeWire and WGC
capture now), F-M8-005 (written deprecation and migration policy, **closed by
[#344](https://github.com/thoser666/Rivulet/issues/344)** — see
[`api-migration.md`](api-migration.md)) and F-M8-006 (the stale per-encoder
availability helper, **closed by [#345](https://github.com/thoser666/Rivulet/issues/345)**).
None of them blocks the criterion it sits under — the structured API, the trait
contract, the pinned API surface and the documented contract all exist — which
is why the milestone is delivered while the gaps stay visible in
[m8-automation-completion-report.md](m8-automation-completion-report.md) and in
their own tracking issues.

As recorded when the milestone opened, `rivulet-core` was `0.65.0-alpha.55`
(under semver `0.x` every minor bump is breaking) with 66 public modules and no
`#![warn(missing_docs)]`, no `examples/` crate, and feature detection reachable
only through log output. The module count is a snapshot and has grown since;
`docs/api-overview.md` reports the current numbers from the code on every push.
`#![warn(missing_docs)]` is a real crate attribute since [#342](https://github.com/thoser666/Rivulet/issues/342):
`lib.rs`'s own public items and those of its 74 modules are documented, and the
counted `#[allow(missing_docs)]` list is empty (the last 122 items were `stream`,
measured 2026-11-09), so "stabilized public API" and "fully documented public
API" no longer differ by undocumented items and F-M8-003 is closed.

### M9: Modern Architecture

Review perceived performance and hardware fallback behavior:

- Startup, idle, preview, scene switch, and recording transitions remain
  responsive on supported hardware tiers.
- CPU, GPU, memory, battery, and frame-time behavior is measured rather than
  inferred from visual impression; apply the game-first targets in
  [`resource-efficiency-goal.md`](resource-efficiency-goal.md).
- GPU-direct and fallback paths show which backend is active and why.
- Scaling, high-DPI rendering, color handling, and resize behavior remain stable.
- Effects and compute filters provide progress or frame-budget feedback when
  they cannot keep up.
- Capture and streaming leave bounded headroom for the game; p95/p99 frame-time,
  idle CPU, memory stability, and fallback evidence are recorded.
- Unsupported GPUs degrade gracefully without blank previews or silent output.
- Scene organization survives what users actually do to it: a folder cannot be
  dropped into its own subtree, deleting a folder keeps its scenes reachable,
  a collection written before scene kinds existed still opens, and a
  hand-edited collection with a dangling parent or a cycle still lists every
  scene exactly once. See [`scene-management.md`](scene-management.md).

Exit evidence: representative performance report, backend matrix, and screenshots
or recordings at the minimum and recommended hardware profiles, plus the
resource-metrics CI artifact (`scripts/resource-metrics.py`) as the trend those
runs are compared against.

Workstream issues:

- [#360](https://github.com/thoser666/Rivulet/issues/360) — WebGPU renderer
  (device shared with egui, preview without a CPU round-trip, compositor,
  render graph, fallback with a named reason). Feeds criteria 1, 3 and 7.
- [#361](https://github.com/thoser666/Rivulet/issues/361) — compute-based
  video/audio filters on that graph, with a CPU-reference parity harness and
  per-pass frame-budget feedback. Feeds criterion 5.
- [#362](https://github.com/thoser666/Rivulet/issues/362) — zero-copy/GPU-direct
  capture paths (DMA-BUF, WGC/NVENC-direct, Metal IO), coordinated with the
  capture backends in [#343](https://github.com/thoser666/Rivulet/issues/343).
  Feeds criteria 3, 6 and 7.
- [#363](https://github.com/thoser666/Rivulet/issues/363) — performance and
  footprint metrics as CI checks, applying the game-first targets in
  [`resource-efficiency-goal.md`](resource-efficiency-goal.md). Feeds
  criterion 2 and the exit evidence. **Delivered for the machine-checkable
  subset:** `rivulet metrics` exposes the real startup, idle, preview and
  record phases; `scripts/resource-metrics.py` samples the process externally
  and gates idle CPU, RSS slope, memory growth, startup and headless frame time
  against a committed baseline, keeps the synthetic capture-on/off A/B, and
  records GPU utilisation and battery/thermal as `N/A`/`BLOCKED` with the
  reason. The `ci-linux` baseline is `measured` (2026-11-04) and each report
  carries `sampler` evidence that the readings came from the measured process —
  a sampler that stopped reading would otherwise report a perfectly quiet
  recorder and pass every budget. Still hardware evidence: the game-side p99
  frame-time delta, real capture-backend overhead, GPU counters and laptop power
  behaviour.
- [#364](https://github.com/thoser666/Rivulet/issues/364) — egui UI foundation:
  modules, widgets, tokens, i18n catalogue, kittest harness and the platform
  parity matrix. Feeds criteria 1, 4 and 7.
- Scene organization (criterion 8) was delivered by
  [#319](https://github.com/thoser666/Rivulet/issues/319) with packages C and D
  in [#350](https://github.com/thoser666/Rivulet/issues/350) and
  [#351](https://github.com/thoser666/Rivulet/issues/351); see
  [`scene-management.md`](scene-management.md) and the user tutorial
  [`scene-management-tutorial.md`](scene-management-tutorial.md).

Scene follow-ups are extensions, not gaps in criterion 8. Per-folder default
transitions ([#368](https://github.com/thoser666/Rivulet/issues/368)) are
delivered: resolution, undo, prune-on-delete and the studio `Take` are pinned by
`rivulet-core/tests/folder_transition.rs`. Multi-select and bulk move
([#366](https://github.com/thoser666/Rivulet/issues/366)) are delivered too and
pinned by `rivulet-core/tests/scene_selection.rs` (atomic batch moves, one undo
step per group action, documented sticky-filter semantics). The OBS collection
import ([#367](https://github.com/thoser666/Rivulet/issues/367)) ships its core
mapper and `rivulet import-obs`, pinned by `rivulet-core/tests/obs_import.rs`,
`rivulet-cli/src/import.rs` and the `obs_import_surface_is_pinned` guard; the
GUI entry point is still open.

### M10: AI Chat Assistant

Review privacy, control, and failure boundaries:

- The user can tell whether a request is processed locally or sent to a cloud
  endpoint before enabling it.
- Provider, model, channel, persona, memory, and moderation settings are
  discoverable and persist as documented.
- Tokens and chat content are masked in logs, exports, screenshots, and errors.
- The assistant distinguishes suggestions from actions and requires explicit
  confirmation for destructive or externally visible operations.
- Rate limits, provider outages, malformed responses, moderation blocks, and
  context overflow have understandable recovery paths.
- Bot coexistence and duplicate-response suppression are visible and testable.
- Per-platform chat compliance is implemented and verified: Twitch honors the
  global 20-messages/30-s limit for non-privileged accounts (token bucket, no
  bursting), answers `PING` with `PONG`, and sends replies via
  `reply-parent-msg-id`; Kick self-throttles conservatively (undocumented API,
  no published ceiling) and degrades to read-only when the endpoints break;
  YouTube sends through the official Live Streaming API with quota accounting
  (`insert` ≈ 200 units) and falls back to the read-only Innertube poller
  without or over quota.
- The auth/scope matrix is explicit and masked: Twitch token with
  `chat:read`+`chat:edit`, Kick session token, YouTube API key + OAuth
  (`youtube.force-ssl`), none of them ever logged, exported, or screenshotted;
  the UI surfaces missing scopes and the Twitch phone-verification requirement.
- The **AI Creative Studio (Spark-like sub-feature)** keeps every stage local
  and non-blocking: generated overlays render through the browser source
  without stalling the capture pipeline (bounded input queue, RGBA frame
  hand-off), code generation is cancellable and stays within the local-model
  budget, generated code is reviewed before it reaches a live scene, and the
  optional emote/asset T2I path degrades gracefully (overlay-only) when the
  generator or VRAM budget is unavailable. The **sound/voice sub-feature**
  (alert SFX, jingles, spoken read-outs) follows the same contract: local
  T2S/TTS in a separate worker, CPU fallback for the small TTS model, and
  graceful degradation to user-supplied sound files when the worker is
  unavailable — generated audio never blocks the audio mux. Scope and
  research live in [`docs/m10-ai-creative-studio.md`](m10-ai-creative-studio.md).
- **AI off-switches** are the first-class kill path: every AI feature is
  **off by default** — nothing loads until the user opts in — a global
  master switch disables the chatbot, the creative studio, the
  emote/T2I generator, and the sound/voice generator (no model load, no
  workers), each
  feature is independently disableable, the switches persist and localize,
  and an optional "pause while live" override suspends models on Go Live
  without blocking streaming; the default-off and switch round-trip
  states are verified by tests.
- **Settings stay lean** (infrastructure in Settings, workflow on the Assistant tab): the Settings page hosts only the machine-level AI
  config (master switch, Ollama connection, T2I engine, resource budget,
  pause-while-live); the work-contextual toggles and studio controls
  (per-feature switches, model choice, overlay folder, test events,
  gallery) are rendered on the **Assistant tab**. Placement must not
  change storage or the kill-path — `AiSwitches` serialization stays in
  the existing Settings round-trip.
  See
  [`docs/m10-ai-creative-studio.md`](m10-ai-creative-studio.md).
- **Viewer memory (draft for review)** — a proposed local-first viewer CRM
  (per-viewer profiles, notes/tags, optional local-Ollama summaries, return
  card, deletion/retention/export controls and its own default-off
  kill-switch), not accepted into M10 yet; design draft in
  [`docs/m10-viewer-memory.md`](m10-viewer-memory.md). If accepted, this gate
  covers its privacy, local-only summary, deletion/retention and
  kill-switch criteria.

Exit evidence: privacy review, redacted chat transcript, provider failure cases,
confirmation/permission checks, and a per-platform compliance test matrix
(rate-limit throttle, reply threading, quota fallback, scope masking).

### M11: Extensible UI and Plugin Platform

Review customization without sacrificing safety, accessibility, or responsiveness:

- A clean profile opens with a safe default layout; persisted layout state survives
  restart and is migrated from every supported schema version.
- Layout persistence stores only versioned, non-sensitive preferences; secrets,
  tokens, private endpoints, runtime handles, and process state are excluded.
- Built-in and optional views use one stable registry with deterministic ordering,
  collision handling, localization, keyboard focus, and accessible labels.
- Plugin manifests declare API version, publisher/integrity information, requested
  capabilities, and compatibility before activation.
- UI-only plugins receive no network, filesystem, capture, audio, or secrets access
  unless explicitly granted; denied capabilities produce actionable feedback.
- A plugin cannot freeze or terminate the GUI: timeouts, resource limits, cancellation,
  and crash isolation are observable and tested.
- Disabled, incompatible, corrupted, and removed plugins leave the core navigation
  and persisted layout usable.
- Plugin panels remain readable at supported DPI scales, in both themes and locales,
  and do not obscure primary recording/streaming controls.
- The plugin registry and runtime stay within the documented CPU, memory, startup,
  and frame-time budgets; idle plugins do not force continuous repainting.

Exit evidence: layout round-trip and migration tests, registry collision/accessibility
checks, permission-denial tests, malformed-manifest tests, plugin timeout/crash
isolation evidence, and a resource-efficiency report for an enabled/disabled plugin set.

### M12: Audio and Mixing

Review the shared master bus across every active audio output:

- The master fader (0–150 % linear gain, shown as percent and dB), mute, and
  limiter toggle persist across restarts in their own versioned config; corrupt
  or missing master data falls back to safe defaults without discarding the track
  configuration.
- Master gain and mute apply live after track gain/mute and before the encoder
  on every active output branch, including both branches of a dual output before
  its `tee`; separate recording tracks stay separate.
- The master limiter enforces a -1 dBFS ceiling with one linked gain for all
  channels, instant attack, 100 ms release, live bypass, and no added latency;
  its DSP is a clean, MIT-compatible implementation.
- The master meter reports the real post-master output across active branches,
  keeps values above 0 dBFS visible, and shows peak hold, clipping latch
  (detected before the fader and limiter), and limiter gain reduction.
- One shared master strip is usable on Windows, Linux and macOS in the Mixer
  view and as a compact control in the Stream view; the legacy Linux preview
  master stays consistent with the engine master.
- MIDI master control moves the engine master, EN/DE labels are localized, and
  narrow windows, DPI scaling, keyboard focus and screen-reader labels are usable.

Exit evidence: persistence and migration tests for the master config, pipeline
and dual-output tests showing the master stage affects every active branch and
preserves separate recording tracks, limiter ceiling/release/latency tests,
meter clipping and gain-reduction tests, cross-platform UI evidence, and a
resource-efficiency report for the added DSP stage.

## Platform and viewport matrix

For a release-level gate, use at least these profiles and expand them for the
supported hardware. `N/A` requires a documented platform limitation and issue.

| Profile | Environment | Common checks |
| --- | --- | --- |
| P1 | Windows, 100%, dark theme | Core workflow and milestone-specific checks |
| P2 | Windows, 150%, light theme | Accessibility, layout, localization, recovery |
| P3 | Linux X11, 100%, dark theme | Core workflow and capture/backend checks |
| P4 | Linux Wayland, 125%, light theme | Portal, scaling, permissions, recovery |
| P5 | macOS, Retina/system theme | Core workflow, package, parity, fallback checks |
| P6 | Clean profile / clean machine | First-run, installer, update, defaults, diagnostics |

Do not claim platform parity from compilation alone. A compiled binary is not
proof that capture, permissions, rendering, audio, update, or recovery workflows
are usable on that platform.

## Findings and decision record

Use the following severity definitions:

- **Blocker:** the advertised workflow cannot be completed.
- **Critical:** data loss, unsafe credential handling, unrecoverable freeze/crash,
  or a release platform cannot perform its core workflow.
- **High:** a core task is misleading, inaccessible, or repeatedly fails with
  only a fragile workaround.
- **Medium:** substantial friction or inconsistent feedback without data loss.
- **Low:** non-blocking polish, copy, spacing, or minor visual inconsistency.

Record findings with a stable ID, profile, reproduction, owner, issue, and retest
result. A milestone decision must be one of:

- `PASS`: no Blocker/Critical findings and High findings are closed.
- `CONDITIONAL`: only documented Medium/Low work remains, or High work has an
  explicit owner, issue, and follow-up milestone accepted by the release owner.
- `FAIL`: any release-blocking finding remains without an approved mitigation.

## Report template

Create `docs/<milestone>-quality-report.md` from this template:

```markdown
# <Milestone> Quality Report

- Commit/build:
- Review date (UTC):
- Reviewers:
- Profiles executed:
- Result: PASS / CONDITIONAL / FAIL

## Automated checks

- Format:
- Tests:
- Clippy/lint:
- CI-specific checks:

## Workflow results

| Workflow | Windows | Linux | macOS | Evidence / issue |
| --- | --- | --- | --- | --- |

## Accessibility and usability

| Check | Result | Evidence / issue |
| --- | --- | --- |
| Keyboard/focus |  |  |
| Contrast/themes |  |  |
| Scaling/layout |  |  |
| Localization |  |  |
| Error/recovery |  |  |
| Responsiveness |  |  |
| Privacy/log redaction |  |  |

## Findings

| ID | Severity | Reproduction | Owner / issue | Retest |
| --- | --- | --- | --- | --- |

## Decision

- [ ] Milestone gate passed.
- [ ] Conditional pass with assigned follow-ups.
- [ ] Gate failed; release-blocking work remains.
```

Keep completed reports linked from the milestone release notes. The checklist
should evolve only when a new regression, platform, workflow, or security risk
requires an additional check.
