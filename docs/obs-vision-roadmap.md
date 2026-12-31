# OBS feature candidates aligned with the Rivulet vision

This is the curated companion to the automated
[`obs-vision-candidates.md`](obs-vision-candidates.md) review queue. Features
are added here only after maintainers confirm that they support Rivulet's own
vision rather than merely copying OBS.

## Approved roadmap candidates

| Feature | Vision fit | Planned milestone | Definition of done |
| --- | --- | --- | --- |
| WebRTC/WHIP first-class publishing | Low latency, modern transport, streamer value | M3 | H.264/Opus publish via SDP offer/answer to a WHIP endpoint, ICE/reconnect lifecycle, token-safe diagnostics, and local-SFU plus platform smoke evidence |
| SRT/RIST contribution | Reliable low-latency transport and professional workflows | M3 | Configuration contract validated (endpoint, latency, passphrase); negotiated media pipeline, reconnect/error states, and interoperability tests remain open |
| Multistreaming | Direct streamer value and automation | M3 | Multiple independent targets with per-target health, retry/isolation, secret redaction, and deterministic start/stop tests |
| NDI output | Cross-platform production interoperability | M3 | `NdiOutput` config contract done (validated name/group, quote-escaped GStreamer fragment, `ndisink` probe, off-by-default). Remaining: real NewTek NDI runtime/LAN interoperability evidence |
| VOD audio track | Streamer value and user control | M3 | `VodTrack` config model done (deterministic `enabled`/`recorded`, `ivod` flag, off-by-default, leakage-safe unit tests). Remaining: explicit routing UI and actual per-track GStreamer routing into the muxed output |
| Virtual camera | Reusable output and ecosystem interoperability | M4 | Platform-neutral contract with validated format/resolution/FPS and explicit lifecycle states; platform driver, permission handling, and consumer smoke test remain open |
| Audio ducking | Better live production workflow | M4 | Sidechain policy with bounded attenuation/attack/release, bypass/reset, tests, and clear mixer feedback |
| Remux and crash-safe file workflow | Reliability and deterministic output handling | M4 | MKV/MOV-to-MP4 remux with progress, cancellation, overwrite policy, recovery tests, and validated output files |
| Global hotkeys and remapping | Automation and accessible control | M5 | **Done** — hotkey registry with per-action rebinding in a localized Settings → Hotkeys UI, OS-level registration that keeps working while the app is unfocused on Windows (with an id-rotation and first-launch cleanup runbook so a stale binding can never fire after uninstall), reserved-key handling and a text-input guard (destructive actions are deliberately app-local and never OS-registered), persistence across restarts, and an honest platform matrix (Windows OS-registerable; app-local on macOS/Linux) — see `docs/hotkeys.md`, [#80](https://github.com/thoser666/Rivulet/issues/80) |
| obs-websocket compatibility | Automation, embeddability, and ecosystem migration | M5 | **Done** — versioned v5 (JSON) compatible subset (scenes, sources, recording/streaming control), optional SHA-256 auth, deterministic request responses, event subscriptions, and end-to-end tests against a real WebSocket client (see `docs/obs-websocket.md`, #72) |
| Optional Discord Rich Presence adapter | Streamer-oriented status visibility without coupling the engine to a platform SDK | M5 | **Done** — non-blocking adapter consumes the local `PresenceStatus` model, explicit opt-out (persisted Settings toggle), never sends secrets, URLs, paths, window titles or local identifiers (id-rotation + retirement chain pinned in `docs/activity-status.md`), handles Discord unavailability gracefully (error state and reconnect wired into the status model), ships official defaults and empty-id migration, with lifecycle/privacy tests and a CI-enforced Discord payload contract check |
| Chat dock (Twitch IRC) | Core streamer interaction: reading the live chat while streaming | M5 | **Done** — native chat view in the GUI connected to Twitch IRC (anonymous read or OAuth) plus Kick WebSocket and YouTube polling in the Stream workspace, parsing `PRIVMSG`/tags/actions/notice, PING/PONG keepalive, reconnect with backoff, message list with user color and per-platform rate-limited outbound, i18n DE/EN, and tests against a local IRC/WebSocket listener — see `docs/twitch-chat.md` |
| Alerts (follows/subs/donations) | Streamer engagement: surface events without coupling to a platform SDK | M5 | **Done** — native event ingestion contract in `rivulet-core::alerts_ingest` (`AlertEvent`/`AlertKind`, `AlertIngest` bounded local queue, Streamlabs donation + Twitch EventSub follow/subscribe/gift/raid parsers, EventSub HMAC-SHA-256 signature verification with pinned test vector) surfaced as localized entries in the chat dock, with an opt-in loopback webhook receiver in `rivulet-core::alerts_webhook` (HTTP/1.1 on `127.0.0.1`, Streamlabs donation + Twitch EventSub routes, HMAC check, bounded bodies, honest status codes) **and** a native outbound EventSub WebSocket transport in `rivulet-core::alerts_eventsub` (`wss://eventsub.wss.twitch.tv/ws` via tungstenite + rustls, four alert subscriptions created against the Helix API, automatic reconnect — forwarder-free for Twitch, no shared secret, no port), honest scope documented (webhook receiver loopback-only by design; public HTTPS webhook delivery still needs a forwarder/HTTPS terminator or tunnel in front — documented follow-up, like OAuth token acquisition for EventSub), redaction/privacy tests (no `Serialize` on events, `Debug` never leaks entry contents, name/message sanitization, secrets never embedded/logged), i18n DE/EN, pinned by `m5_alerts_ingest_is_native_localized_and_pinned` (see `docs/alerts-ingest.md`) |
| Scene-item copy/paste API | Determinism and embeddability: scriptable scene composition, OBS 32.2 frontend-API parity | M7 | Engine-level duplicate/paste of scene items within and across scenes (deterministic offset placement, source reuse, undo integration), exposed through a scriptable API and covered by deterministic unit tests; no GUI-only coupling |
| Source delete hotkey | Automation and cross-platform parity: OBS 32.2 added delete-as-hotkey on macOS; the action should exist on every platform | M5 | **Done** — `delete_source` action in the existing hotkey registry, rebindable in Settings → Hotkeys, default `Delete`; in-app-only by design (destructive action, never OS-registered, text-input-guarded, locked sources kept), platform matrix updated honestly, deterministic action-dispatch and lock-guard tests (`docs/hotkeys.md`, tests in `rivulet-gui/src/app.rs`) |
| Audio monitoring hotkeys | Direct streamer value and user control: toggle or cycle per-source audio monitoring without opening the Advanced audio dialog (OBS 33.0.3 parity) | M6 | **Done** — `monitor_toggle` and `monitor_cycle` actions in the hotkey registry, unbound by default and rebindable in Settings → Hotkeys with legacy configs loading unchanged; they act on the audio source selected in the Mixer, toggle restores the last active mode, cycle walks off → monitor only → monitor and output → off, a missing or stale selection is a no-op with the Mixer hint, both stay behind the text-input guard and reuse the #486 monitoring lifecycle (a missing device stays off with the existing status line, monitoring never blocks recording or streaming); EN/DE i18n and tooltips, `docs/hotkeys.md`, `docs/m6-audio-routing.md`, `CHANGELOG.md` and a `ci_pinning` guard — [#512](https://github.com/thoser666/Rivulet/issues/512) |
| Advanced Audio Properties | Direct streamer value and user control: per-source audio offset, monitoring, pan and an ordered filter chain | M6 | **Done** — every source carries sync offset (−950..=+2000 ms), monitoring (`Off`/`MonitorOnly`/`MonitorAndOutput` with an optional output device), pan (−1..=+1) and an ordered filter chain whose unsupported GStreamer elements are skipped and reported; the Mixer's *Advanced audio* dialog has per-source undo/redo, a monitoring status/error line and a device picker, and the OBS importer reports `sync`, `monitoring_type` and `balance` as not carried; i18n EN/DE, `docs/m6-audio-routing.md`, `docs/api-overview.md`, `CHANGELOG.md`, README and this roadmap updated — [#486](https://github.com/thoser666/Rivulet/issues/486) |
| OBS placeholder sources for unsupported source types | Cross-platform parity and honest OBS migration: keep scene layout when a plugin source has no Rivulet counterpart | M9 | **Done** — `SourceKind::Placeholder { obs_id }` carries the original OBS type, unknown plugin types import as visible layout tiles with their scene binding, transform, crop and visibility, `ObsImportNote::PlaceholderSource` and `ObsImportReport::placeholders` distinguish them from skipped input, and `docs/scene-management.md`, `docs/api-overview.md`, `docs/api-migration.md`, `CHANGELOG.md` and pinning guards are updated — [#461](https://github.com/thoser666/Rivulet/issues/461) |
| Dockable and floating panels, custom browser docks | Cross-platform parity and extensible UI: saved workspace layouts and local-only browser docks | M11 | **Accepted — planned (M11)** — add the layout model in `rivulet-core` (dock tree, split/tabs, sizes, floating rects), GUI drag-to-dock/float/layout menu, restart persistence with display clamping, and custom browser docks through `rivulet-browser` (local-only, browser-source privacy defaults); overlaps M11 [P1 #500](https://github.com/thoser666/Rivulet/issues/500)/[P2 #501](https://github.com/thoser666/Rivulet/issues/501) — [#484](https://github.com/thoser666/Rivulet/issues/484) |
| Live translation showcase plugin | Deterministic, embeddable plugin platform showcase with explicit privacy gates | M11 | **Accepted — planned (M11)** — host-side STT transcript stream feeds a WASM plugin that translates with a capability-gated network import and renders bilingual subtitles burnable into stream and recording; requires `host_transcript_subscribe`, overlay subtitle channel, i18n, docs and `CHANGELOG.md` updates — [#252](https://github.com/thoser666/Rivulet/issues/252) |
| Master bus | Real cross-platform output control and protection: shared fader, mute, limiter and post-master meters | M12 | **Accepted — planned (M12)** — share one versioned master config (0–150 % linear gain, mute, limiter toggle) across all outputs, apply live gain/mute after track gain/mute and before the encoders on every active branch, add a clean-room -1 dBFS limiter (instant attack, 100 ms release, live bypass, no added latency), report pre-master clipping and post-master peak/limiter gain reduction, and expose one cross-platform master strip with MIDI, i18n and docs. Separate recording tracks stay separate; no Trim All Sources, no separate monitoring/device output, and no GPL code copied from `rivulet-mix`. Work packages: [#502](https://github.com/thoser666/Rivulet/issues/502) (P1 config/persistence), [#503](https://github.com/thoser666/Rivulet/issues/503) (P2 gain/mute/pipeline), [#504](https://github.com/thoser666/Rivulet/issues/504) (P3 limiter DSP), [#505](https://github.com/thoser666/Rivulet/issues/505) (P4 telemetry), [#506](https://github.com/thoser666/Rivulet/issues/506) (P5 strip/MIDI/docs) |

## OBS switcher gaps (not yet scheduled)

The OBS import (`docs/scene-management.md`, `rivulet-core::obs_import`) and the
first-start welcome step take over a collection, and the sources list has
OBS-style right-click actions and drag ordering. These OBS workflows still have
no Rivulet counterpart. The table is a backlog, not a
commitment: a row moves into *Approved roadmap candidates* above only after it
has a named milestone, a testable definition of done, and an issue.

| Gap | What an OBS user does today | Rivulet today | Tracking |
| --- | --- | --- | --- |
| Transitions beyond Cut and Fade | stingers, luma wipes, slides, a transition per scene, per-source show/hide transitions | `TransitionKind` has `Cut` and `Fade`; folders can override; import reports the collection transition as not carried | [#485](https://github.com/thoser666/Rivulet/issues/485) |
| Statistics dock | dropped frames, render and encode time, bandwidth | **delivered** — a floating dock formats the engine's recording and stream metrics (`docs/statistics.md`) | done |
| Video filter chain on sources | colour correction, crop/pad, sharpen, LUT, chained and reorderable | chroma key only, configured in the composition panel | engine [#361](https://github.com/thoser666/Rivulet/issues/361), import [#462](https://github.com/thoser666/Rivulet/issues/462) |
| Source groups in the sources list | groups sources in place and collapses them | OBS groups become folders that hold scenes; the sources list has no nesting | none yet |
| Scene collection and profile manager | creates, switches, duplicates and deletes collections and profiles | name fields exist; no create/switch/duplicate/delete UI | none yet |
| OBS-style menu bar | File, Edit, Docks, Profile, Scene Collection, Tools and Help with hotkey hints | a top bar of workspaces plus a Settings view | none yet |

Delivered in the OBS switcher batch: the first-start welcome step, the import
checklist (the differences as fix hints), the close guard while an output runs
(`docs/session-safety.md`), autosave with restore after a crash, the
statistics dock, and scene tiles with the persisted scene-grid multi-view
([#488](https://github.com/thoser666/Rivulet/pull/488)). The guided Gaming
setup assistant ([#495](https://github.com/thoser666/Rivulet/issues/495),
[PR #499](https://github.com/thoser666/Rivulet/pull/499)) is offered on an
empty collection and from the Scenes-view button, and creates a ready, editable
`Gaming` scene with skippable capture, webcam and audio steps and one undo
step. Unknown OBS plugin sources now import as placeholder sources that keep
their scene binding and layout ([#461](https://github.com/thoser666/Rivulet/issues/461),
[PR #498](https://github.com/thoser666/Rivulet/pull/498)).

Already covered and deliberately not listed as gaps: scene-grid multi-view
([#488](https://github.com/thoser666/Rivulet/pull/488)) and projector previews
(view toggles; native fullscreen projector routing remains a platform
follow-up), studio mode, undo/redo, global hotkeys, the obs-websocket control
surface and the OBS collection import itself.

## Decision rules

- The table is a roadmap commitment, not an implementation claim.
- Existing issues remain the execution source of truth; create or link an issue
  before marking a row complete.
- A candidate must have a named milestone, testable acceptance criteria, and a
  privacy/security review before promotion from the automated queue.
- Features that only reproduce OBS internals without improving Rivulet's
  determinism, embeddability, modern rendering, parity, privacy, or streamer
  workflow are intentionally excluded.

## Relationship to automated monitoring

The weekly OBS workflow classifies release-note candidates using
[`scripts/vision-criteria.json`](../scripts/vision-criteria.json). It updates
the automated queue, while this document is updated during maintainer review.
This separation prevents a noisy release note from silently changing the public
roadmap.
