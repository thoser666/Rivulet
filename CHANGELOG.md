# Changelog

## [0.65.0-alpha.361] - 2026-12-28
- docs(m10): add local viewer memory design draft (#514)
- fix(ci): read the live PAT expiry in the expiry guard (#518)
- feat(audio): Advanced Audio Properties (#486) (#497)
- docs(roadmap): triage the OBS 33.0.3 weekly vision review (#496) (#513)
- fix(ci): grant PAT expiry guard issues write permission (#508)
- fix(deps): move ashpd to 0.14.3 and xcap to 0.11.0 to clear RUSTSEC-2026-0724 (#516)
- ci(deps): bump softprops/action-gh-release pin to v3.1.1 (#511)
- feat(obs-import): import unknown OBS source types as placeholder sources (#461) (#498)
- docs: sync M12 roadmap and fix Dependabot auto-merge (#507)
- feat(onboarding): add guided Gaming setup assistant (#495) (#499)
- docs: sync README and OBS roadmap with triage decisions (#494)
- feat(capture): use fallback frame rate for new camera devices (#492)
- fix(ci): filter non-candidates from the OBS weekly report (#493)
- fix(ci): keep obs-upstream candidate threads out of the wish sweep (#472)
- ci(obs): report upstream removals and deprecations (#473)
- fix(ci): keep the weekly review label colour stable (#471)
- fix(ci): re-label OBS candidate issues when the sync updates them (#470)
- feat(gui): scene tiles, a multi-view and a guard before an unready switch (#488)
- feat(gui): OBS switcher batch, an honest update and crash path, and the settings groups (#482)
- fix(deps): move wasmtime to 51.0.1 and serde_json to 1.0.157 (#483)
- feat(gui): add Ctrl/Cmd+1..8 shortcuts for the sidebar views (#476)
- fix(gui): translate the record view's transport buttons (#475)
- feat(gui): fit the live workspace into an 800x600 window (#478)
- ci(scorecard): run the pinned CLI instead of the Docker action (#474)
- docs(readme): correct the M5 rows in the feature-parity table (#466)
- feat(ci): deduplicate OBS candidate issues by upstream title (#464)
- fix(deps): bump cookie to 0.18.3 for RUSTSEC-2026-0594 (#468)
- fix(ci): delete the temporary release branch again (#460)
- fix(deps): bump url to 2.5.9 for RUSTSEC-2026-0592 (#465)
- feat(gui): make applying an OBS import undoable (#453)
- fix(security): bump wasmtime to 49.0.7 (RUSTSEC-2026-0566..-0573, -0587) and take stale action pins
- refactor(deps): replace chrono with time (#451)
- ci: gate the workspace docs and enforce missing_docs in twelve crates (#444)
- ci(deps): bump scorecard action pin to v2.6 (#454)
- feat(gui): import an OBS collection into the running collection (#450)
- ci(deps): bump signpath action pin to v3.1 (#452)
- fix(gui): duplicate a scene with its sources in one undo step (#448)
- ci(deps): bump dependency-review-action to v5.0.1 (#449)
- fix(gui): persist the scene collection across restarts
- feat(scripts): map gone branches to their PR state (#443)
- ci(deps): ignore the unmaintained chrono advisory (#446)
- ci: bump cargo-deny-action to v2.1.2 (#445)
- test(ci): trim the doc-build pin to the invariants it guards (#442)
- ci: build the crate docs on every matrix platform instead of scanning sources (#441)
- feat: import OBS scene collections (core mapper + `rivulet import-obs`) (#440)
- fix: WGC unpadded frames, cfg-aware doc guard, TS recording flake (#439)
- feat(cli): ship `rivulet stream` as binary and library (#437)
- feat(core): capture real frames in the PipeWire and WGC backends (F-M8-004)
- docs(core): document every rivulet-core module and empty the missing_docs allow-list (#342)
- docs(core): activate the missing_docs lint with a pinned allow-list (#342) (#393)
- fix(audio): report a missing track branch instead of dropping frames (#392)
- fix(ci): evaluate every required job in the CI aggregate (#383)
- docs(m2): add the scene-to-stream tutorial (#387 follow-up) (#390)
- docs(m7): record the measured per-channel rebuild result (#288) (#389)
- fix(m7): keep appimagetool working when SOURCE_DATE_EPOCH is exported (#288) (#388)
- feat(m2): compose the active scene into recording and streaming (#387)
- feat(m7): rebuild the release twice and gate on payload byte-identity (#288) (#386)
- fix(m9): size the startup allowance to measured runner noise (#363) (#385)
- fix(m9): prove the resource sampler read the measured process (#363) (#384)
- fix(beta): stop requiring macOS secrets in the beta gate (#382)
- docs(beta): align the v0.66.0 checklist with the gate scope (#381)
- fix(security,ci): redact stream and webhook credentials in Debug and audit dismissed alerts (#380)
- fix(security,ci): redact chat credentials in Debug and retry the macOS GStreamer install (#379)
- docs(security): record alert #93 as a dismissed false positive (#377)
- fix(gui): drop the debug print that put the persisted roster in the log (#375)
- feat(gui,m9): put the picture, scenes and both session toggles on one page (#373)
- feat(gui,core,m9): select several scenes and act on them as one step (#366) (#372)
- feat(gui,core,m9): give folders their own default transition (#368) (#371)
- feat(m9): measure the real binary and gate resource metrics against a baseline (#363) (#370)
- docs(m9): turn the three scene-management gaps into issues and link them (#369)
- docs(m9): link the five workstream issues from the README and the M9 gate (#365)
- docs(guide): add a scene-management tutorial and fix the delivered-status drift (#359)
- feat(gui,core,m9): add search and filter to the scene dock (#358)
- ci(workflows): keep the Scorecard token scopes on the job that needs them (#357)
- feat(gui): render the scene dock as an indented, foldable tree (#356)
- ci(workflows): serialize the scheduled runs that could stack (#355)
- ci(workflows): run signing e2e once per branch push and cancel superseded runs (#354)
- feat(api): publish and enforce the deprecation and migration policy (#353)
- fix(core): report the bytes the finalized recording actually holds (#352)
- feat(core): give scenes a folder-safe hierarchy and a component kind (#349)
- chore(repo): ignore the local Qwen CLI state directory
- fix(core): make encoder availability truthful and deprecate the constant answer
- ci(concurrency): run the CI matrix once per push instead of twice (#346)
- feat(exit-evidence): close #297 — M8 exit evidence docs/README updated (#341)
- Feat/pr 335 change language (#336)
- docs(m8): mark #295 and #296 delivered in the M8 roadmap (#337)
- feat(inspection): Feature-Erkennung als API (#295) + Capture-Backends Trait (#296) (#335)
- fix(deps): close Dependabot alert #5 by refreshing the stale fuzz lockfile (#334)
- fix(camera): enumerate cameras on all platforms (#318) and close #294's E2E gap (#333)
- ci(dependabot): switch GitHub Actions updates to daily with one grouped PR (#330)
- fix(security): bump tokio 1.53.1 to 1.53.3 for RUSTSEC-2026-0386 (#332)
- fix(deps): update yanked clipboard-win 5.4.1 -> 5.4.3 (#331)
- docs(changelog): record #327 (blocking stale-pins gate) and the develop ruleset change (#329)
- ci(stale-pins): make the pin-staleness check a blocking PR check (#327)
- chore(ci): codeql-action v4.39.0 -> v4.39.1 nachgezogen (#326)
- chore(ci): Sechs veraltete Action-Pins innerhalb ihrer Major-Version angehoben (#325)
- Feat/m8 examples run evidence (#324)
- chore(deps): bump actions/upload-artifact from 7.0.1 to 7.0.2 (#313)
- chore(deps): bump github/codeql-action/init from 4.38.2 to 4.38.3 (#317)
- feat(m8): stabile Capture-Backends (#296), strukturierte Encoder-Erkennung (#295) und typisierte Früh-Validierung (#294) (#320)
- fix(security): wasmtime 48.0.5 → 49.0.3, wasmtime-wasi → 49.0.3 und rustls → 0.23.46 (16 RUSTSEC-Advisories) (#321)
- test(m8): run the #293 examples in CI, link their overview, and drain the YouTube fixture request (#310)
- chore(deps): bump rustls from 0.23.43 to 0.23.45 in /fuzz (#308)
- test(core): M8 API-contract proof, wrapper regression guards, and honest delivery state (#307)
- docs(beta): Beta-Scope auf Windows + Linux festgelegt, Kriterium #4 ehrlich formuliert (macOS bewusst zurückgestellt) (#306)
- feat(diagnostics): Crashreport wie in OBS anbieten (Help → Crash reports, ohne Token, ohne Auto-Filing) (#305)
- feat(diagnostics): Crashreport als kopierfertigen Bugreport erzeugen (Settings, lokal, ohne Transport) (#299)
- docs(m8): Meilenstein eroeffnet — sechs Workstream-Issues plus belegter Ist-Zustand (#298)
- test(core): Frame-Budget-Gate misst den Producer-Pfad statt des Schedulers (#287)
- feat(chat): YouTube sendet ueber die offizielle Live-Streaming-API (Issue #100) (#291)
- docs(m7): M7-Abschlussbericht + korrekte Statuszeilen (Conditional Pass) (#290)
- fix(release): Doku-Assets aus der Manifest-Abdeckung ausschliessen (#286)
- ci(release): SHA256SUMS aus einem getesteten Skript, plus Post-Publish-Verifikation (#285)
- ui(game-detect): selbst gezeichnete Launcher-Marken im Szenen-Geraete-Picker (#282)
- feat(game-detect): Steam-Erkennung laeuft auch auf Linux, ueber XDG statt Registry (#284)
- feat(game-detect): Steam-Installationsverzeichnisse fuellen die Executable-Liste (#283)
- feat(game-detect): Epic, GOG, Origin/EA app und Battle.net identifizieren (#281)
- ci: melde verrutschte Action-Pins bei jedem Push statt nur nachts (#280)
- ci: bump the stale rust-toolchain pin and stop treating branch drift as fatal (#279)
- test(m6): pace the resource-report producer so the gate stops depending on machine load (#278)
- test(alerts): stop the EventSub puppet test from losing a subscription POST (#275)
- chore(deps): bump the wasmtime family 48.0.3 -> 48.0.5 for seven advisories (#277)
- ci(security): offene Code-Scanning-Alerts als Gate erzwingen (#274)
- fix(core): make the retry backoff and the filename renderer total (#273)
- fix(core): stop the PMT pre-scan from dropping the last audio track (#272)
- docs(security): document and pin the dismissed Dependabot glib advisory (#271)
- test(core,gui): shared wait_until poll helper replaces hand-rolled deadline loops (#269)
- Mach mit W5 weiter, schreibe tests, update die doku und pushe bitte alles (#270)
- feat(cli,core): batch rendering — video from code (M7 W3, #189)
- test(core): poll async engine state instead of fixed sleeps (timing audit) (#267)
- test(core): deterministic test helpers: golden frames, PTS/DTS, scene state (#266)
- feat(core,cli): report which nondeterminism sources a run used (M7 W2a, #187) (#265)
- test(discord): poll the log buffer instead of a fixed sleep in worker log tests (#264)
- refactor(ci): parse workflow YAML structurally in guard scripts (Part of #231) (#263)
- test(ci): consolidate ci_pinning surface guards, phase 3 (Part of #231) (#262)
- feat(cli): rivulet inspect — pipeline inspector/diagnostics (M7 W5, #191) (#261)
- fix(audio): parse H.265 recording streams so NVENC/x265 pipelines build (#255)
- test(audio): harden the per-track model (issue #242) with isolation, pad, and doc parity (#254)
- fix(core): report a failed pipeline build once per session, not once per frame (#253)
- refactor(ci): slim the pinning suite by origin-tested detail pins (phase 1+2) (#257)
- chore(security): team readiness — CODEOWNERS, staged review gate, clean desk (#251)
- docs(contributing): document the full branch-commit-PR-merge flow (#250)
- test(audio): unit-test the remux funnel fan-in with simulated tsdemux pad waves (#249)
- chore(ci): bump codeql-action pins to v4.38.2 (#248)
- feat(audio): track-model GUI — tracks panel, membership, persistence, i18n (#247)
- feat(audio): container/remux parity for multi-track recordings (#242) (#246)
- feat(audio): build per-bus pipeline branches with live track masters (#242) (#245)
- feat(audio): per-track audio model — bus types, audio_tracks_v1, migration (#242) (#244)
- feat(logging): log redacted pipeline plus GStreamer domain/code on construction failure (#243)
- feat(game-capture): Steam game detection via local manifests (#239) (#240)
- feat(m7): add injectable engine clock with virtual PTS stamping (#187) (#238)
- feat(audio): add macOS Core Audio device capture for the Mixer (#231) (#237)
- feat(audio): add Linux PipeWire device capture for the Mixer (#231) (#236)
- fix(gui): colocate WebView2Loader.dll with the exe on every Windows build
- docs(readme): document the WebView2Loader.dll copy step for local GUI runs
- feat: real wry browser-source adapter with input forwarding and transparency (#227) (#228)
- feat(gui): live-refresh the per-app process picker while it is open
- feat(gui): live-refresh the WASAPI device picker while it is open
- feat(audio): WASAPI device capture for mixer Output/Input sources (#229) (#230)
- feat(m7): scene-item copy/paste with deterministic ids and paste-undo (#192) (#226)
- docs(m6.9): close the interim backlog milestone — README status, shipped #215 (#224)
- feat(m6.9): wry/WebView2 browser-source POC via CapturePreview (#215) (#223)
- M6.9: scene compositing, device picker, browser backend reference (#215, #216, #217) (#222)
- docs(readme): mark M6.9 per-platform stream metadata (#214) as shipped (#221)
- feat(m6.9): per-platform stream title/game drafts in the stream-info editor (#214) (#220)
- feat(obs-ws): add replay-buffer and studio-mode v5 actions for full Stream Deck coverage (#219)
- docs(m69): add interim backlog milestone for scene & stream polish (issues #214-#217) (#218)
- docs(guide): Stream Deck connection steps in the obs-websocket section (#213)
- fix(obs-ws): speak the real v5 wire names so Stream Deck plugins can drive Rivulet (#212)
- feat(alerts): per-source rate limiting with visible suppression notices (#210)
- feat(alerts): parse YouTube engagement events (Super Chats/Stickers/members) from the Innertube poll feed (#209)
- feat(alerts): parse Kick engagement events (subs/gifts) from the Pusher chat stream (#208)
- feat(alerts): make the raid alert direction configurable (out/in/both) (#207)
- test(chat): pin shared-chat reply threading to the joined room's delivery id (#206)
- feat(chat): resolve shared-chat room ids to channel logins via cached Helix lookup (#205)
- fix(alerts): use the directional from_broadcaster_user_id raid condition (#204)
- feat(chat): attribute Twitch Shared Chat messages by source room (#203)
- ci(security): daily PAT expiry guard for SCOOP_BUCKET_TOKEN (#202)
- docs(winget): design the automated winget-pkgs submission flow (#201)
- packaging(aur): bump PKGBUILD to 0.65.0.alpha.208 with real checksums (#200)
- test(pinning): require a git identity in every weekly-promotion committing step (#199)
- docs(user-guide): document the stream-info editor in the combined chat dock (#198)
- feat(chat): stream-info editor in the combined dock (#197)
- ci: bump codeql-action pins v4.38.0 -> v4.38.1 (#196)
- ci(release): delete temporary release branch after a successful release (#195)
- feat(cli): headless rivulet-cli MVP with record subcommand (issue #186) (#194)
- docs(m7): spec and workstream issues for the Automation & Determinism milestone (#193)
- docs(m6): track F-M6-001/002 live-evidence follow-ups (#182/#183) (#184)
- core(stream): mark streaming FLV mux stage for active VodTrack (issue #78) (#185)
- docs: document global status surface and sync stale repo docs with the wiki (#181)
- feat(gui): VOD track settings UI for the streaming view (issue #78) (#180)
- feat(core): VOD track third audio branch in dual-output recording (issue #78) (#179)
- ci(guard): extend apt package parity to all workflows (#178)
- a11y(ui): enforce WCAG 2.5.8 minimum target size (ui-008) (#177)
- a11y(ui): honor prefers-reduced-motion (WCAG 2.3.3, ui-005) (#176)
- ci(guard): enforce apt package parity between ci.yml and nightly.yml (#175)
- a11y(ui): global status surface in the sidebar footer (ui-007) (#174)
- fix(ci): nightly is green again — alsa deps, drifted pins, tag regex (#173)
- a11y(ui): WCAG-AA button states and widget-contrast CI gate (#172)
- feat(ui): re-enable AccessKit and confirm destructive actions (#171)
- docs(user-guide): describe combined chat dock and OS-vault account model (#170)
- docs(m6): creator toolkit completion report and milestone close (#168)
- fix(test): poll EventSub stats until subscriptions are created (#169)
- fix(test): arm EventSub API stub deadline on first request (#167)
- feat(alerts): combined alerts dock — one live list for all platforms (#166)
- feat(chat): combined multi-platform chat dock — one list, one send box (#164)
- fix(ci): weekly promotion sets a git identity before tagging (#165)
- feat(m10): sound/voice generation track for the AI Creative Studio (#162)
- test(resources): M6 resource report — 6 routed sources with full filter chains within budget (#161)
- feat(audio): macOS system-loopback per-app fallback (Phase 5 of #154) (#160)
- feat(audio): Linux PipeWire per-app audio capture backend (Phase 4 of #154) (#158)
- feat(audio): WASAPI per-application capture backend (Phase 3, #154) (#157)
- feat(gui): multi-track audio routing mixer (M6 #154 Phase 2) (#156)
- feat(audio): multi-track audio routing engine core (M6, #154 Phase 1) (#155)
- docs(roadmap): M6 status to In progress with per-criterion gate notes (#153)
- feat(telemetry): emit SceneSwitch, ChatConnect and RecordingError events (#152)
- docs(m10): AI settings placement — Settings page + Assistant tab (closes #149) (#151)
- docs(roadmap): close M5 with honest annotations (#150)
- docs(roadmap): M5 descope annotations — OBS-compat to M11, honest blockers (#148)
- feat(plugins): Phase 3 capability approval + install flow (registry + GUI) (#146)
- ci(distribution): prepare every active channel once per week from weekly-latest (#145)
- feat(plugins): complete Phase 2 WASM plugin runtime (wasmtime sandbox + lifecycle) (#142)
- spike(m10): code-gen model spike — qwen2.5-coder:7b default, harness + artifacts (#144)
- docs(m10): AI Creative Studio (Spark-like) roadmap acceptance + off-switches (#143)
- feat(distribution): AUR PKGBUILD for Arch Linux (#140)
- feat(obs/ws): mobile & HTTP remote companion for LAN scenes/record/stream (M6) (#141)
- feat(alerts): native outbound Twitch EventSub WebSocket transport (M5) (#139)
- Weekly release promotion (fast lane / slow lane) (#138)
- feat(alerts): opt-in loopback webhook receiver (M5) (#132)
- feat(distribution): Flathub Stage 2 preparation (M5) (#135)
- feat(distribution): Scoop bucket for Rivulet (no signing required) (#137)
- chore(signing): paste-in SignPath artifact configuration XML (#136)
- feat(distribution): WinGet Stage 2 preparation (M5) (#134)
- docs(roadmap): mark global hotkeys, Discord RP and chat dock (M5) Done (#133)
- feat(alerts): native chat-dock alert ingestion (M5) (#130)
- docs(signing): record SignPath Foundation application as submitted (#131)
- feat(telemetry): M5 opt-in, privacy-first usage telemetry (#128)
- docs(signing): add ready-to-submit SignPath Foundation application draft (#126)
- feat(wiki): Spanish as third wiki language + topic report in wiki job (#125)
- feat(signing): SignPath Foundation Windows signing path (#50) (#124)
- feat(signing): Linux GPG signing and maintainer setup doc (#50) (#123)
- docs(vst3): Z96-4 hosting contract, platform matrix, and gating (#122)
- feat(docs): auto-derive user-guide topics from GUI i18n keys (#121)
- feat(docs): doc-freshness enforcement for wiki and user manual (#120)
- feat(vst3): host-boundary skip-path tests (Z96-3) (#118)
- feat(vst3): Windows COM host skeleton (Z96-2) with boundary tests (#117)
- feat(gui): source delete hotkey (M5 OBS 32.2 parity) (#113) (#114)
- feat(M6 + Z96-1): restream, auto-clips, VST3 host boundary (#116)
- feat(i18n): complete multi-language support (M5) (#115)
- docs(issues): decompose #78 and #96 into subtasks (#111)
- fix(security): resolve the open code-scanning alerts (#112)
- build(ci): bump the Windows GStreamer runtime pin to 1.28.6 (#108, #109) (#110)
- build(ci): prepare the Windows GStreamer provisioning for the 1.28 installer generation (#109)
- build(deps): upgrade the Windows CI GStreamer runtime 1.24.13 to 1.26.11 (#108)
- fix(release): audit all softprops files lists for duplicate/overlapping uploads (#107)
- fix(release): attach SHA256SUMS exactly once (#106)
- feat(ossf): close the remaining silver-tier repo-side gaps + monitor/window pick fix + coverage-gate root fixes (#105)
- docs(ossf): close the silver-tier repo-side gaps (#104)
- ci(security): per-PR Ruleset Guard proves develop blocks direct pushes (#103)
- ci(ossf): add metal-series passing claims to .bestpractices.json (#102)
- ci(ossf): close the three baseline-1 gaps (#101)
- ci(pinning): guard the OpenSSF .bestpractices.json schema
- fix(gui): expose rivulet-audio to macOS target and import audio types
- fix(audio): target the cpal 0.15.3 stream API on macOS
- docs(contributing): OpenSSF passing-badge policies (review, done, release)
- fix(audio): macOS cpal backend compile errors
- feat(audio): macOS audio capture for the recording pipeline
- test(macos): arm a real engine session in the background-stop test
- fix(macos): make the new macOS recording path compile on macOS
- feat(record): macOS screen/window recording (M5 platform parity)
- refactor(streaming): remove the legacy FFmpeg encoder crate
- feat(streaming): NDI output as a selectable destination (M5 #77)
- fix(ci): qualify the alpha release-branch push destination
- feat(ci): weekly OBS check also reviews Rivulet open issues as a review issue
- fix(gui): streaming stop is non-blocking and cannot leak a session
- feat(gui): visible stop finalization status
- fix(gui): non-blocking recording stop (issue: UI freeze)
- build(deps): bump tokio from 1.49.0 to 1.50.0 (#87)
- build(deps): bump tracing-subscriber from 0.3.22 to 0.3.23 (#85)
- ci(release): gate the alpha release on CI conclusion with auto-resume
- ci(hooks): guard pre-push hook shell syntax with bash -n
- ci(hooks): add optional fast-guard stage to the pre-push hook
- ci(hooks): committed pre-push hook mirrors the CI Lints job
- feat(chat): reply-banner tests, responsive send budget + tooltip, Windows-safe fixtures
- feat(gui): show the live chat send budget above the input
- test(gui): cover the threaded chat reply path with behavior tests
- feat(chat): threaded Twitch replies and phone-verification notice
- ci(pinning): guard the M10 platform-compliance bullets in both docs
- feat(chat): shared per-platform outbound rate limiter
- docs(roadmap): add M10 platform-compliance requirements
- ci(roadmap): add Roadmap-Sync Check against GitHub milestones
- docs(roadmap): insert M6 Creator Toolkit, shift M6–M10 to M7–M11
- feat(discord): dynamic composed presence title line (i18n DE/EN)
- docs(obs): commit the generated 32.2.2 candidates fragment
- chore(deps): include Cargo.lock update for the chat tungstenite dependency
- feat(chat): multi-platform chat dock (Twitch / Kick / YouTube)
- feat(gui): responsive Stream workspace keeps controls reachable
- roadmap(obs): approve the 32.2.2 strong-fit candidates
- ci(obs): fail loudly when the OBS upstream report is empty
- ci(obs): persist last-checked release tag for delta tracking
- fix(updater): reject NUL-poisoned SHA256SUMS entries in parse_checksums
- feat(gui): Meld-style Stream workspace with embedded chat dock
- fix(ci): restore the OBS upstream report (END marker dropped by the writer)
- ci(release): apply release hygiene to the tag-based beta/rc/stable path
- ci(release): verify release-notes completeness before publishing
- ci: weekly deep-fuzz campaign with corpus cache, commit-derived release notes
- build(deps): bump serde_json from 1.0.149 to 1.0.151 (#84)
- ci(fuzz): install the pipewire/spa dev packages the libspa-sys build needs
- ci: serialize alpha releases and complete the fuzz job's build deps
- ci(fuzz): fix the fuzz smoke job's missing glib headers and pin comment
- fix(security): validate shared-memory frame headers against forged geometry
- test(security): fuzz the untrusted-input parsers with a CI smoke gate
- ci(release): write SHA256SUMS outside the scanned directory
- feat(security): verify release installers against SHA256SUMS before install
- ci(wiki): audit repo-doc wiki references backwards too
- ci(wiki): audit interwiki and external links too
- build(deps): bump async-trait from 0.1.89 to 0.1.92 (#86)
- ci(wiki): audit repo-doc links (files + heading anchors)
- build(deps): bump libc from 0.2.180 to 0.2.189 (#88)
- docs(presence): add the application-id rotation runbook
- feat(presence): guarded fallback chain makes the app id updateable
- ci(toolchain): pin rustfmt via rust-toolchain.toml for CI/local parity
- style: bound the release-gate needle so CI and local rustfmt agree
- feat(presence): zero-config Discord Rich Presence with official defaults
- ci(release): include ci: commits in the alpha release gate
- ci(release): ship alpha releases from build/chore commits too
- build(packaging): ship Discord setup assets inside all three installers
- feat(assets): add a dedicated Discord App Icon asset for the member list
- docs(presence): record the member-list rendering limit
- feat(presence): mirror the art asset to small_image for the member list
- docs(presence): fix the CDN verification path and keep the rivulet_logo asset
- fix(presence): update the Unix-socket IPC smoke to the swapped card lines
- feat(presence): swap Discord card lines and add OBS-WS handshake load test
- fix(obs-ws): restore blocking before the handshake to stop CI flake
- feat(ui): warn on Apply when the Discord presence payload violates rules
- ci(presence): enforce Discord SET_ACTIVITY validation rules in CI
- test(presence): omit empty details in the live handshake script + CDN check
- feat(m5): reply in Twitch chat from the Chat dock
- ci(assets): regenerate Discord artwork via the asset generator
- fix(presence): omit empty Discord details field (4000 rejected)
- docs(presence): ship Rivulet Discord artwork + upload guide
- docs(presence): document how to verify Rich Presence on the Discord app
- feat(m5): import stream alert overlays via the browser source
- feat(presence): OBS-style Discord activity card with artwork and clean layout
- feat(m5): Twitch chat dock + visible record-dialog cancellation logging
- feat(ui): validate the Discord client id on Apply
- feat(ui): add one-click Discord reconnect in the Stream view
- fix(presence): use Discord IPC v1 opcode framing
- fix(logging): default the daily log to info level
- fix(presence): drop useless PathBuf conversion flagged by CI clippy
- fix(presence): surface Discord connection diagnostics
- fix(gui): restore persisted app state on startup
- docs(presence): add state-reference table for all six presence states
- feat(ui): status legend with per-state tooltips in the Stream view
- feat(presence): wire up the Error activity state
- fix(presence): sync Discord status every frame, not only in the Stream view
- fix(ui): make tabs responsive so controls stay reachable on small windows
- feat(midi): learn mode and per-device mapping presets (M5)
- fix(ci): unblock MIDI release build and harden obs-websocket shutdown test
- feat(midi): MIDI controller mapping (scene/fader/filter) (M5)
- test(core): fix month-boundary flake in recording path test
- ci(obs-websocket): add loopback smoke job against a real client
- docs(obs-websocket): add Stream Deck / TouchPortal step-by-step guide
- feat(obs-websocket): OBS WebSocket v5 server (#72)
- feat(hotkeys): OBS-style rebinding + global hotkeys (M5 #80)
- feat(presence): configurable Discord client id, game name in status, IPC smoke test
- feat(presence): add opt-out, non-blocking Discord Rich Presence adapter
- ci(nightly): make newer-major action-pin gaps fatal (--fail-on-major)
- feat(m4): real S3 upload after stop_recording (SigV4 PUT) + VST3 hosting issue
- chore(ci): bump codeql-action to v4 and dependency-review to v5
- fix(ci): repair nightly workflow — compound-action pins, stale SHAs, flaky test
- docs(m4): mark M4 milestone complete in README status and parity checklist
- fix(ci): collapse nested filter-restart if and update tracing assertion
- fix(ci): complete AudioFilters literals in linux-only tests
- docs(m4): record the M4 output quality gate
- fix(ci): hoist tr() labels in mixer UI and fix filter-name test
- feat(m4): VST 3.x contract + cloud recordings contract
- feat(m4): audio + video filters/effects
- feat(m4): multi-track audio export with per-track toggles
- feat(m4): advanced rate control (VBR/CQ/CQ-VBR + custom options)
- feat(m4): master audio mix with output VU meter
- ci: verify the wiki remote hash after publish
- test: add local wiki-sync smoke test
- docs: add repository-hygiene policy for .gitattributes/.gitignore
- chore: ignore wiki working clone and Python cache, drop orphaned theme WIP
- docs: normalize README line endings to LF and split merged M4 bullets
- feat(m4): live recording split via splitmuxsink
- feat(m4): recording file management (patterns, split, auto-record)
- feat(m4): execute GStreamer remux after recording stop (#71)
- feat(m4): recording container formats and crash-safe remux
- feat(m4): add sidechain audio ducking filter
- fix(ui): resolve help docs from workspace root
- feat(streaming): complete keyring and transport safeguards
- feat(streaming): secure keys and bound private tests
- fix(gui): show complete help page links
- feat(gui): make help documentation links actionable
- fix(packaging): map msi product version into compared fields
- docs(quality): add M10 completion gate
- docs(roadmap): add extensible UI plugin milestone
- feat(gui): add help documentation menu
- feat(streaming): add RTMPS reachability preflight
- fix(ui): stop idle repaints so the gui rests in egui's reactive mode
- feat(streaming): add platform test ingest defaults
- test(ci): pin release-branch reconciliation to current-source contract
- fix(ci): rebuild release branch from current source
- chore(release): prepare v0.65.0-alpha.55 (#95)
- fix(updater): satisfy non-Windows release builds
- fix(updater): silence non-Windows watchdog parameters
- fix(ci): restore cross-platform updater builds
- fix(update): wait for app exit before replacing files on Windows
- fix(ui): redact secrets from smoke reports
- feat(streaming): add platform setup assistant
- test(streaming): add documented RTMPS smoke test
- docs: add first stream platform checklist
- feat(presence): localize Discord activity and include game name
- feat(presence): document optional Discord adapter roadmap
- fix(windows): make MSI upgrades replace existing install
- fix(m4): derive virtual camera defaults
- fix(gui): show implemented streaming view
- feat(m4): add virtual camera lifecycle contract
- fix(updater): avoid GUI deadlock during installation
- fix(updater): prevent update crash by adding file existence check and deferring installer cleanup
- fix(ci): isolate actionlint archive extraction
- debug(ci): print README head before parity check
- debug(ci): print heading sample when parity section is missing
- test(streaming): de-flake reconnect worker timing test
- docs(security): add responsible-disclosure security policy
- fix(ci): pin docker base and actionlint downloads
- fix(ci): deduplicate test attribute in M3 report test
- docs(m3): close streaming milestone with completion report
- feat(streaming): add NDI output contract; refresh action pins
- feat(streaming): add VOD track configuration model
- fix(ci): pin checkout action in wiki workflow
- feat(streaming): add WHIP session lifecycle and teardown
- fix(ci): validate and publish wiki checkout correctly
- fix(ci): accept wiki translation page pairs
- fix(ci): pass wiki checkout to translation checks
- fix(ci): detect wiki language links across lines
- docs(ci): automate bilingual wiki checks
- docs: define bilingual wiki navigation
- docs: define GitHub Wiki content policy
- docs: add end-user guide
- fix(ci): match RIST identity dump format
- fix(ci): make RIST buffer probe portable
- fix(ci): capture RIST receiver buffer diagnostics
- feat(streaming): complete M3 transport verification
- test(streaming): verify RIST delivery and retry windows
- fix(updater): accept MSI reboot-required exit code
- feat(streaming): expose live bitrate change diagnostics
- fix(updater): launch Windows installer asynchronously
- fix(ci): report RIST sender timeout
- fix(ci): use installed GStreamer binary in RIST smoke
- fix(ci): harden action pin and RIST diagnostics
- fix(gui): persist theme on application exit
- fix(streaming): restore queue telemetry API
- feat(streaming): show per-target queue telemetry
- fix(ci): stabilize RIST receiver readiness check
- fix(ci): bound RIST smoke test runtime
- ci(deps): split Cargo and action update ownership
- test(gui): add accessibility regression contract
- fix(ci): validate RIST image diagnostics
- fix(security): update yanked chacha20 dependency
- fix(ci): build RIST image before inspection
- fix(rist): payload MPEG-TS into RTP via rtpmp2tpay for ristsink
- Inspect Rist plugin (#94)
- fix(ci): declare RIST MPEG-TS caps
- fix(ci): use native RIST MPEG-TS caps
- fix(ci): stop Dependabot bot approval failures
- feat(streaming): add network telemetry to adaptive bitrate
- fix(ci): make RIST smoke caps explicit
- fix(ci): provide RTP caps for RIST smoke
- fix(ci): correct RIST MPEG-TS smoke pipeline
- fix(ci): stabilize release retries and RIST pipeline
- feat(perf): validate runtime resource telemetry
- test(ci): include RIST in required checks
- fix(ci): use valid RIST sink properties
- test(ci): add RIST interoperability smoke test
- feat(streaming): wire health-driven bitrate and WHIP contract
- feat(ci): activate resource efficiency gate
- feat(streaming): expose bounded delay overflow
- fix(release): reset generated files before branch reuse
- fix(ci): run SRT receiver in listener mode
- fix(release): make version branch retries idempotent
- fix(ci): stabilize SRT smoke and pinning checks
- fix(ci): use valid SRT smoke image reference
- feat(streaming): rebuild complete target branches
- test(ci): add reproducible SRT receiver smoke test
- feat(streaming): harden transport interoperability and reconnects
- fix(release): always publish GitHub releases after tagging
- feat(streaming): automate reconnect and transport fanout
- feat(streaming): add cancellable reconnect worker
- feat(streaming): add reconnect runtime contracts
- feat(streaming): harden reconnect and transport supervision
- feat(streaming): integrate multistream fanout
- feat(streaming): add live policy and target fanout contracts
- feat(streaming): add SRT and RIST contribution contract
- feat(streaming): add WHIP signaling client
- feat(streaming): add multistream target model
- fix(ci): unify upload artifact action pin
- feat(streaming): document WHIP strategy spike
- ci: classify OBS features against product vision
- ci: monitor OBS upstream feature releases
- test(gui): add egui regression snapshot job
- test(gui): add cross-platform UI smoke contract
- feat(streaming): add delay and multitrack video support
- feat(streaming): add stream presets and adaptive bitrate policy
- docs(m2): reflect closed milestone status
- docs(m2): close milestone with quality gate
- docs(m2): clarify cross-platform UX review procedure
- docs(m2): record cross-platform UI UX gate
- feat(filters): add per-source chroma key controls
- feat(m2): complete scene workflow controls and quality docs
- fix(ci): satisfy redundant closure lint in scene export
- feat(scenes): add profile workflows and scene overlays
- feat(scenes): add scene hotkeys and auto-switch rules
- feat(scenes): add collection import export and duplication workflows
- fix(ci): prepare releases without protected branch push
- fix(gui): satisfy live preview clippy
- fix(core): satisfy snapshot clippy lint
- feat(gui): add recording live preview
- feat(gui): add deterministic scene snapshots
- fix(ci): resolve current RustSec advisories
- fix(ci): remove yanked image codec dependency
- fix(ci): resolve cargo audit dependency failures
- ci: add dependency gates and distribution readiness
- ci: require security and scorecard checks
- docs(ci): refresh generated action pin table
- docs(security): document develop ruleset bypass
- ci: add required develop branch checks

## [Unreleased]

- fix(ci): **the PAT expiry guard reads the live token expiry and flags a
  stale recorded date.** `pat-expiry-guard.yml` now keeps the authentication
  response headers and parses GitHub's
  `github-authentication-token-expiration` header, so the countdown and the
  `pat-rotation` reminder issue use the token's real expiry date instead of
  only the repo variable `SCOOP_BUCKET_TOKEN_EXPIRES_AT`. The variable stays
  as the fallback when the header is absent; if it differs from the live
  expiry, the run warns with the exact value to set
  (`gh variable set SCOOP_BUCKET_TOKEN_EXPIRES_AT --body YYYY-MM-DD`). The
  pinning test covers the header probe, the live-first precedence and the
  stale-variable warning, and the token rotation docs mention the probe.
- fix(deps): **`zbus` and `field-offset` move to fixed releases, so the
  `Security` check is green again.** RustSec published `RUSTSEC-2026-0724` on
  2026-12-26 (`zbus` stops reading from D-Bus on an unknown header field;
  patched only from `6.9.0`), and `field-offset 0.3.6` was yanked. `ashpd`
  moves from `0.13.13` to `0.14.3` (uses `zbus 6.9.0`, with
  `default-features = false, features = ["async-io", "screencast"]` because
  xcap 0.11 needs ashpd's `async-io` feature and ashpd 0.14 rejects enabling
  both `async-io` and `tokio`; the portal future is still driven by the
  existing tokio runtime through `block_on`), `xcap` from `0.9.8`
  to `0.11.0` (no `zbus` dependency, drops the Linux `drm`/`gbm` tree), and
  `field-offset` to `0.3.8`. The two ashpd call sites in
  `rivulet-core/src/pipewire_capture.rs` follow the 0.14 API
  (`SourceType::MONITOR`/`WINDOW`, `CursorMode::HIDDEN`). `zbus 5.19.0` stays
  in `Cargo.lock` only behind `accesskit_unix` (Linux/BSD tree of
  `accesskit_winit`), which is never compiled: `rivulet-gui` enables eframe's
  `accesskit` feature only on non-Linux targets. `deny.toml` and
  `.cargo/audit.toml` ignore exactly that one advisory; `docs/security.md`
  records why and when the entry ends. `Cargo.lock`, `fuzz/Cargo.lock` and
  the Flatpak offline crate pin
  (`packaging/flatpak/cargo/cargo-sources.json`) move together.
- ci(deps): **`softprops/action-gh-release` moves to v3.1.1.** Upstream released
  v3.1.1 while the open PRs were in review, which made the blocking
  `Stale Action Pins (gate)` fail; the workflow pins, generated pin table and
  pinning test move together.
- fix(ci): **the PAT expiry guard can open its reminder issue again.** The
  `pat-expiry-guard` workflow only requested `contents: read`, so
  `gh issue create` failed with `Resource not accessible by integration` once
  `SCOOP_BUCKET_TOKEN_EXPIRES_AT` entered the 14-day warning window and the
  scheduled job exited 1. It now requests `issues: write` for the issue
  create/close reconciliation, and reminder-issue failures warn without
  failing the token probe. When the recorded expiry date is already in the
  past, the reminder title, body and step summary say how many days ago it
  passed instead of showing negative days left. The pinning test pins the
  permission and the overdue wording.
- docs(m10): **add a design draft for local viewer memory (StreamKin-like).**
  New `docs/m10-viewer-memory.md` proposes a local-first viewer CRM for the
  M10 assistant: per-viewer profiles fed by the shipped chat dock, notes and
  tags, optional AI summaries through local Ollama, a return card in the chat
  dock, retention/delete/export controls and its own default-off kill-switch.
  The README M10 section and the M10 quality gate link the draft. The README
  LLM provider abstraction and parity table, and the M10 spec
  (`docs/m10-ai-creative-studio.md`), now also point to OmniRoute as an
  optional Ollama alternative ([#515](https://github.com/thoser666/Rivulet/issues/515))
  and to the viewer-memory draft. Draft for review only — not accepted into
  M10 and nothing implemented.
- docs(roadmap): **the OBS 33.0.3 weekly vision review is triaged (#496).**
  Reviewed the five open OBS 33.0.3 candidates and the eight removal and
  deprecation notes. The encoder-profile check, theme-file guidance, file
  extension filter, NVIDIA Broadcast SDK effects and
  `obs_canvas_video_active()` stay declined (OBS/libobs internals, contributor
  docs, or no core counterpart). The audio-monitoring hotkeys note is accepted
  as a scoped follow-up to #486 and tracked in new issue #512 (M6, roadmap row
  "Audio monitoring hotkeys"). No removal breaks the OBS import or a
  documented workflow; the two deprecated libobs APIs are recorded on the M11
  OBS plugin bridge (#147). `docs/obs-vision-candidates.md` and
  `docs/obs-vision-roadmap.md` updated.
- feat(onboarding): **guided Gaming setup assistant (#495).** An empty collection
  offers a skippable in-app assistant (also opened from **Set up Gaming scene**
  in the Scenes view) that walks through game/screen capture, webcam and audio,
  then creates and activates the scene `Gaming`. The capture source fills the
  1920x1080 canvas, the webcam starts as a visible bottom-right PiP inside the
  canvas, and selected audio devices bind to existing or new inactive mixer
  sources without starting capture or playback. Every step supports Back, Next
  and Skip; the modal keeps keyboard focus on its primary action and shortcuts
  off the page behind it, the camera preview placeholder keeps its box, and the
  step wording matches the four pages; Cancel changes nothing; Finish is one
  undo step. An existing
  `Gaming` scene is never overwritten (`Gaming (2)`, ... is used instead), and
  missing devices are shown as status and never selected. The assistant starts
  no recording, stream or network request. Core creation/validation lives in
  `rivulet_core::gaming_setup` (exported and listed in the API overview);
  `docs/user-guide.md`, i18n (EN/DE), tests and pinning guards updated.
- feat(obs-import): **unknown OBS plugin sources now import as placeholder
  sources (#461).** `SourceKind` gains `Placeholder { obs_id }` (plus
  `placeholder()`, `obs_id()` and `display_label()`), which keeps the original
  OBS source type and the item's scene binding, transform, crop, visibility and
  lock. The renderer paints the same layout tile as other kinds without live
  pixels and without a capture backend, so the scene keeps its layout after an
  OBS migration. `ObsImportNote::PlaceholderSource` and the new
  `ObsImportReport::placeholders` counter distinguish placeholders from skipped
  input; `skipped` stays for sources that cannot be represented at all (for
  example a missing OBS type). Repeated source names keep a binding per source.
  Pre-1.0 API migration row, `docs/scene-management.md`, roadmap and pinning
  guards updated; existing `SourceManager` JSON loads unchanged.
- feat(audio): **Advanced Audio Properties for routed audio sources (#486).**
  Every source now carries sync offset (-950..=+2000 ms, applied once at the
  capture boundary as a delay queue or leading trim), monitoring
  (`Off`/`MonitorOnly`/`MonitorAndOutput` with an optional output device;
  `MonitorOnly` mutes record/stream/track outputs), pan (-1..=+1 emitted as
  `audiopanorama`), and an ordered filter chain with enable/add/remove/move
  controls whose unsupported GStreamer elements are skipped and reported. The
  Mixer's filter panel becomes the **Advanced audio** dialog with a per-source
  undo/redo stack, monitoring status/error line and device picker, and
  `sync_audio_monitoring` starts/stops playback while a session runs or on a
  manual request. Monitoring a missing device fails without starting, clears
  its error when the config changes, and never blocks recording. The OBS
  importer reports `sync`, `monitoring_type` and `balance` as not carried
  (`AudioPropertiesNotCarried`). Existing `audio_routing_v1` configs load
  unchanged (`#[serde(default)]`), EN/DE i18n keys, tests,
  `docs/m6-audio-routing.md`, API overview, README and the OBS vision roadmap
  updated.
- docs(readme): **the README and OBS vision roadmap now reflect #488 and the
  accepted triage points.** Multi-view is described as delivered (persisted
  scene-grid toggle and scene tiles; click previews in Studio Mode, double
  click takes, click switches otherwise) with native projector routing left as
  a platform follow-up. Advanced Audio Properties (#486), OBS placeholder
  sources (#461), dockable/floating panels with browser docks (#484) and the
  live translation showcase plugin (#252) move into Approved roadmap
  candidates with their milestone, status and definition of done.
- feat(capture): **new camera devices now fall back to a supported frame rate
  (#260).** GStreamer device caps feed `CameraDevice::supported_frame_rates`,
  and `CameraConfig::effective_fps()` keeps a requested rate only when the
  device lists it. A zero or unsupported rate picks the highest supported rate
  at or below `output_fps` (default 30 fps), or the lowest supported rate above
  it when none fits, and the capture pipeline logs when a requested rate was
  replaced. GUI camera recording passes the selected preset's output rate.
  Providers that expose no usable rates keep the previous behaviour. Tests,
  `docs/camera-capture.md` and pinning guard updated.
- fix(ci): **the weekly OBS report no longer misclassifies non-candidates.**
  Candidate extraction now reads only top-level release-note bullets, so
  section headings such as `33.0 New Features` and indented `+` sub-bullets no
  longer count as feature notes. Removal and deprecation bullets stay out of
  the candidate path even when they contain an addition word (for example
  `Removed support for Qt 6.4-6.9`); the informational removals section still
  lists them. Audio-monitoring notes such as `Added hotkeys for controlling
  audio monitoring of a source` are linked to tracking issue #486 under
  `### Tracked by existing issues` instead of being listed as already
  represented, and the candidate sync skips them so it files no duplicate
  issue. Self-test, pinning guard and `docs/obs-upstream-check.md` updated.
- ci(obs): **the weekly vision sweep no longer counts its own OBS candidate
  threads as community wishes.** Every candidate issue carries `feature` and
  `obs-upstream`, so the wish triage picked the open ones up again through the
  `feature` label: each open OBS thread was listed a second time under
  `## Rivulet open issues`, `Feature-request candidates` read 14 instead of 9,
  and the weekly review checklist carried an `OBS:` box *and* a `Wish:` box
  for one upstream change. `analyze_issues` now skips issues labelled
  `obs-upstream` before the wish buckets, so the release-note section stays
  the only place a candidate is reviewed; `CANDIDATE_LABELS` is derived from
  the new `CANDIDATE_LABEL`, so the exclusion cannot drift from the label the
  sync writes. The self-test feeds an `obs-upstream` thread through the triage
  (report and checklist) and
  `obs_upstream_weekly_check_also_reviews_rivulet_open_issues` pins the
  exclusion; `docs/obs-upstream-check.md` and
  `docs/community-wish-candidates.md` document the rule.
- ci(obs): **the weekly OBS sweep now reports upstream removals and
  deprecations.** The feature-note filter matches only addition wording
  (`add`, `new`, `support`, `introduce`, `implemented`), so every line that
  takes behaviour away — `Removed …`, `Deprecated …`, `Dropped support for …`,
  `… is no longer available` — was dropped before the report saw it, although
  a removal is the upstream change most likely to break the OBS import or a
  documented workflow. A separate `REMOVAL_WORDS` filter now extracts those
  lines into a **Removals and deprecations** section with its own
  `Removal/deprecation notes:` count. The notes stay informational: no
  candidate issue, no checklist row, no vision scoring. The self-test feeds a
  release with two removal notes through the report (and asserts the sync
  files nothing for them), and
  `obs_upstream_report_flags_removals_and_deprecations` pins the extractor,
  the section and the candidate path; `docs/obs-upstream-check.md` records the
  rule.
- ci(obs): **the weekly review label keeps its colour.** The workflow creates
  `weekly-vision-review` idempotently with `gh label create --force`, but the
  command passed no `--color`, so every weekly run rewrote the label with gh's
  default green (`#0E8A16`) — the colour silently changed and had to be reset
  by hand. The step now passes `BFD4F2`, and
  `obs_upstream_weekly_check_also_reviews_rivulet_open_issues` pins the colour
  argument so a later edit cannot drop it again.
- ci(obs): **the candidate sweep re-labels the threads it updates, not only the
  ones it files.** A repo-wide label deletion strips `obs-upstream` from every
  issue, and the sync's update path sent a body-only PATCH — so the open
  candidate threads stayed unlabelled while newly filed ones kept their labels,
  and the workflow's idempotent `gh label create --force` did not help. The
  update now sends the labels too, merged with the thread's existing labels
  because a PATCH replaces the whole set: a maintainer's own triage label (for
  example `blocked`) survives instead of being replaced by the candidate pair.
  The self-test asserts the update payload and the merge, and
  `obs_upstream_candidate_issues_are_deduplicated_by_title` pins both payloads
  so a body-only PATCH cannot come back; `docs/obs-upstream-check.md` records
  the rule.
- fix(deps): **wasmtime 51.0.2 clears three December RustSec advisories.**
  RustSec published `RUSTSEC-2026-0691`, `-0692` and `-0693` against wasmtime
  51.0.1 on 2026-12-17 (a nested Wasm entry on an async fiber can abort the
  host, Winch table operations can corrupt host memory, and GC on another
  thread can panic the host). The workspace now requires and resolves
  `wasmtime`/`wasmtime-wasi` 51.0.2 in both lockfiles, the Flatpak offline
  crate pin is regenerated, and the pinning guard encodes the `>= 51.0.2`
  band. A yanked `owned_ttf_parser` 0.25.1 also moves to 0.25.3 in the
  workspace lockfile and Flatpak crate pin, because `Cargo Deny` fails on
  yanked crates.
- ci(deps): **action pins move to CodeQL v4.39.7, action-gh-release v3.1.0
  and SignPath v3.3.** Upstream released these while the branch was in review,
  and the blocking `Stale Action Pins (gate)` rejects same-major updates it
  has not taken. The workflow pins, generated pin table, pinning tests and
  SignPath self-test move together.
- feat(gui): **the scene layer list now reads like OBS.** The source list in
  the Scenes view shows the front layer in the top row (matching paint order,
  where higher `z_order` is drawn later). Dragging a row onto the upper or
  lower half of another row places it directly in front of or behind that
  layer, and the properties panel has clear "Send to back", "Send backward",
  "Bring forward" and "Bring to front" buttons beside the order menu. New
  EN/DE key `composition_layers_hint`; the drag hint and the step labels now
  say forward/backward instead of raise/lower. Tests check that the displayed
  rows are the reverse of `scene_sources` and that the top row's layer is the
  pixel the compositor paints on top.
- fix(browser): **each browser source now renders its own page.** Every browser
  layer used to get the same picture: the app kept one `BrowserSource`, one
  backend and one preview texture, and the compositor handed that frame to
  every `SourceKind::Browser` layer. Browser settings now live on the source
  itself (`Source::browser`: URL, viewport, FPS, zoom, transparency,
  interaction, CSS); existing browser sources inherit the saved browser
  template on their first tick, and a new browser source starts from it. The
  Live picture and the encoder compose each layer from its own source's newest
  frame, and the GUI runs one webview runtime per browser source that is on
  screen; hiding or deleting a source closes its webview and clears its cached
  frame. The newest frame is shared by `Arc`, so the capture worker's periodic
  scene snapshot does not copy megabyte buffers. Tests: core serialization and
  duplication of per-source settings, two browser layers with two different
  frames in the compositor, and GUI tests for per-source backends, hidden
  sources, legacy inheritance, panel/alert-import targeting and preview
  textures.
- fix(browser): **browser overlays finally render inside the app.** The native
  WebView2 backend created its own `winit` event loop on a worker thread, and
  winit allows one event loop per process; eframe already owns it on the main
  thread, so every spawn failed with `EventLoop can't be recreated` and the
  backend never became available. The backend now hosts WebView2 in a hidden
  Win32 window it creates itself (never shown on the desktop) and pumps its
  messages with `GetMessageW` on the worker thread; no winit loop is needed. The three startup failures that all surfaced as "invalid browser
  viewport dimensions: 320x180" now have their own `BrowserSourceError`
  variants (`BackendUnavailable`, `BackendExited`, `BackendTimeout`), and an
  undecodable capture reports `FrameDecode`. Tests: `wait_ready` error
  mapping, the spike capture, a backend spawned beside an existing winit event
  loop, and two backends in one process.
- feat(gui): **the record view says when a take has no audio, and how many
  frames the capture dropped.** A session whose sources all fail to open runs
  with the audio branch off, so the file and the stream carried no sound and
  the user learned it only from the read-back after the stop; the view now says
  it before the take (`record_no_audio_source`). The capture slot's drop
  counter is shown while the take runs and as a note after the stop
  (`record_dropped_note`, EN and DE), so a file that plays slower than the game
  names its own cause.
- perf(core): **a fully transparent texel no longer enters the blend.** The
  row-wise walk sampled the four texels of a pixel and blended even when all of
  them were transparent, which is most of a browser overlay. The result is
  unchanged - a blend with alpha zero leaves the destination as it was.
- feat(gui): **a routed audio source shows its level while it runs.** The
  Mixer rows and the inline strips had no meter outside Linux, so a source that
  delivered only zeros looked the same as a working one. Every routed source's
  capture thread now keeps the peak of its newest frame, the UI swaps that peak
  to zero when it draws and decays the shown level, so the bar falls smoothly
  instead of blinking between two quiet frames. The Linux master VU and the
  per-source bars share one peak helper. New i18n key `audio_source_level`
  (EN/DE) and tests for the peak and the decay.
- feat(gui): **a stopped recording is read back, so an unreadable file cannot
  look saved.** The record status said "Recording saved." whatever the file
  held. New `rivulet_core::check_recording` opens the finished file with the
  GStreamer discoverer and reports its video and audio stream count and
  duration; a missing, empty or unreadable file comes back as a reason. The GUI
  remembers the output path before the stop clears it, runs the check on a
  worker thread after the teardown, and the status then names what the file
  holds: "video and audio", "video only", "no video track", or the parser's
  reason (`recording_check_ok`, `recording_check_video_only`,
  `recording_check_no_video`, `recording_check_failed`, EN and DE). A
  container that declares no duration, or a duration of zero, gets its own
  sentence instead of a made-up "0.0s" (`recording_check_ok_no_duration`,
  `recording_check_video_only_no_duration`, EN and DE).
- perf(core): **a scene with layers over its game capture no longer pays the
  per-pixel walk for the capture itself.** The fast separable scale reached
  only a scene whose single visible layer was one full-canvas capture; a
  five-layer scene rasterized every layer per canvas pixel instead, which
  measured 130-160 ms per frame. A five-layer 1080p scene (1440p game capture,
  webcam, chat and two text layers) composed in 72.9 ms per frame before this
  change and in 19.5 ms after it, in a release build. `SceneSnapshot` now paints
  the bottom-most
  picture layer with that scale when it is one uncropped, unrotated,
  full-opacity capture without a transparent pixel across the whole canvas,
  and the layers above it blend over that picture. A half-transparent capture
  keeps the per-pixel walk, which blends it over the canvas background. Capture layers of one scene also share a single
  `Arc<SnapshotFrame>` instead of copying the live frame per layer, and a
  full-opacity tile fills its rectangle row by row. The result is pinned
  against the pixel walk by
  `a_full_canvas_capture_at_the_bottom_matches_the_pixel_walk`.
- fix(gui): **a mixer source whose audio device is gone no longer breaks the
  recording.** A saved device source can outlive its endpoint; the capture then
  failed after the start, its audio branch stayed without a single frame, and
  the muxer wrote an audio track with no sample description — the MP4 or the
  ingest was unreadable (`Invalid mdhd time scale 0`). The start now probes the
  endpoint, keeps a dead source out of the session (it stays in the mixer and is
  retried next time), and leaves the audio branch off when no source is left.
- fix(gui): **a stream from a monitor, a window or a camera now sends picture.**
  Only a game capture opened its feed, so a stream of another source stayed
  empty. The stream start now picks the source by the recording's order (the
  scene's game window, then the Record view's window, monitor, game and camera
  picks) and runs it through the same worker, slot and drop count as a
  recording of that source.
- fix(gui): **a Windows recording and a stream now carry sound.** Windows has
  no `capture_system`/`capture_mic` switch like Linux; its audio comes from the
  WASAPI captures of the routed mixer sources. Only the Linux and macOS start
  paths enabled the engine's audio branch, so on Windows those captures ran and
  every frame was dropped: the MP4 and the ingest had a video track and nothing
  else. Every recording and stream start now enables audio and starts the
  routed sources right away.
- feat(gui): **the game capture runs at the preset's frame rate.** Windows
  Graphics Capture delivered every frame the window produced, so a 144 Hz game
  with a 60 fps preset filled the hand-over with frames the encoder could not
  use. The capture now keeps the preset's frame interval, and the hand-over
  slot holds two frames instead of one, so a worker that finishes a frame late
  no longer drops the next one. The stop log counts the drops that remain.
- fix(gui): **a stream started without a recording now sends picture.** The
  engine builds its streaming pipeline from the first video frame, and the only
  producer was the recording path: a stream-only session connected nowhere, the
  UI said "Streaming", and the ingest received nothing. The stream start now
  opens the capture feed by the recording's rule, the scene's capture source
  first and the Record view's game pick as the fallback, and reuses a feed that
  already runs. The stream stop ends the feed again, unless a recording still
  needs it.
- feat(gui): **a stopped game capture recording logs where its frame time
  went.** The capture worker now measures the capture wait, the composition and
  the encoder push per frame, and the stop log line reports them as
  milliseconds per frame next to the achieved frame rate, and counts the
  capture frames the hand-over slot dropped, so a worker that falls behind the
  game shows up in the line. A low frame rate is then explainable from the log
  instead of guesswork, and a paused recording counts its skipped frames
  separately.
- fix(gui): **the mixer gain sliders and the Stream and Settings buttons follow
  the design guide.** The two gain sliders carried the hard-coded English track
  labels "Sys" and "Mic"; they now come from `filter_track_system` and
  `filter_track_microphone` in both locales. The Stream and Settings views drew
  their ordinary buttons with a bare `ui.button(...)`; they now use
  `theme::accent_button`, so hover, press and focus show the same accent stroke
  as in the other views. `ui_smoke` also scans `Slider::text` for hard-coded
  text, which is how the slider labels slipped through.
- perf(core): **a recording of a single full-frame game capture no longer pays
  for scene composition.** Such a scene has nothing to compose: the picture is
  the capture itself. `live_compositor` now detects it
  (`is_full_frame_capture_scene`) and scales the capture straight onto the live
  canvas with a separable bilinear pass, instead of walking the layer rasterizer
  per pixel and copying the frame twice for the layout snapshot. A 1920x1080
  capture is copied row for row, so it reaches the encoder unchanged. In a
  release build on a desktop CPU the 2560x1440 -> 1920x1080 rasterizer alone
  drops from ~72 ms to ~13 ms per frame; composition no longer holds the feed
  below the capture rate.
- fix(gui): **a game capture recording keeps running while the game covers the
  window, and it finalizes.** The capture channel was drained inside the UI
  loop: one tick composed and pushed a 2560x1440 frame, and when that took
  longer than the frame interval the producer refilled the slot before the loop
  saw it empty, so the loop never ended and the whole window stopped ticking.
  The recording could not be stopped, the file came out without its index, and
  the app could die on an allocation failure. A capture worker now owns the
  frames: it composes with its own scene snapshot and pushes into the encoder
  through the new `rivulet_core::VideoFramePump`, while the UI only picks up the
  newest preview frame. The queue between capture and worker holds one frame
  and drops a frame that does not fit.
- fix(gui): **stopping a game capture recording resets the app.** The stop
  cleared the window-capture flag but left the game-capture flag, the frame
  channel and the capture handle in place, so the UI kept reporting a recording
  that no longer ran and the finished session was never cleaned up.
- fix(gui): **a running recording keeps the UI ticking.** The first frame of a
  recording can arrive after the click that started it, and the capture thread
  fills a channel that only the UI loop drains. Without a repaint request the
  UI slept and the recording stalled before its first frame; a running session
  now asks for the next frame itself.
- fix(gui): **a recording films the window the scene names.** The Live picture
  already captured the scene's game window, but a recording still took the
  Record view's pick, so the file could show a different window than the
  preview. Both now follow one rule: the scene's capture source first, the
  Record view's pick as the fallback. A window the scene names is captured with
  Windows Graphics Capture on that window; the Vulkan layer stays for the
  Record view's fullscreen game-capture mode (`docs/scene-management.md`).
- fix(gui): **a game capture source can be bound to its window and shows the
  game.** An imported OBS game capture carries no window, so the Live picture
  painted its layout tile and stopped there. The source properties now offer
  the same device list as the add dialog (*Device*, empty = pick later) and
  write it through the new `SourceManager::set_device_id`. The Live picture
  starts a capture for the capture layer the scene names — the selected layer
  first, then paint order, never a hidden one — instead of only for the Record
  view's pick, and the running game windows are refreshed while the app idles
  so the list is there in the Scenes view too. A launcher entry or a camera
  path names no window and keeps the layout tile
  (`docs/scene-management.md`).
- feat(gui): **the scene dock and a new multi-view show what a scene looks
  like.** Every dock row now carries a small layout picture, and the Scenes
  view checkbox *Show multi-view scene grid* opens a window with every
  switchable scene as a 16:9 tile. Both draw `rivulet_core::SceneTile`, the
  visible non-audio layers normalized to the program canvas in the same tile
  colours as the composed fallback, so there is no cache and no stale picture.
  A click previews in Studio Mode and a double click takes; without Studio Mode
  a click switches the scene (`docs/scene-management.md`).
- feat(gui): **a switch to a scene that is not ready asks first.** A scene with
  no source, with every source hidden, or with a capture source that has no
  device chosen is marked with a warning badge in the dock and *Not ready* on
  its multi-view tile. The hover text names each problem, and a switch in
  normal mode opens a short question with *Switch anyway* and *Cancel* instead
  of showing black by accident. New `SceneTile`, `SceneProblem`, `TileLayer`
  and `TileRect` in `rivulet-core`.
- feat(gui): **the OBS collection file can be read again after the import.**
  Rivulet keeps the path, the names and the report of the last import, and
  *Check the OBS file* in the scenes view reads that file again and lists what
  changed in OBS: scenes and sources added or gone, a renamed collection, and
  differences the import did not report or no longer reports. A rename shows up
  as one removed and one added name, never as a guess. Nothing is applied -
  *Import again* hands the file to the usual Replace/Merge dialog. New
  `ObsImport::record` and `ObsImportRecord::diff` in `rivulet-core`
  (`docs/scene-management.md`).
- fix(gui): **the headings in the OBS dialogs are readable.** A bold label
  takes egui's `widgets.active` text colour, which this theme pins to the light
  text of a pressed accent button (ui-006), so the headings of the import
  report, the first-start step and the new re-read report came out near-white
  on a light panel. New `theme::strong_label` names the body colour and keeps
  the weight; the three OBS dialogs use it.
- fix(gui): **the Replace/Merge choice in the OBS import is visible.** The
  palette fills an inactive radio with the panel color and egui draws no
  inactive border, so the option that was not selected looked like plain text
  next to the selected dot. `theme::radio_value` pins a visible ring stroke on
  the indicator in the inactive, hovered and active state (~4:1 against both
  panel fills, WCAG 1.4.11), the import modal uses it, and a kittest asserts
  that both states draw the ring.
- fix(gui): **the statistics dock no longer opens over the navigation rail.**
  egui's cascade put the first open at the top left, on top of the view
  entries. It now opens at the bottom right of the work area; a position the
  user drags it to is remembered (`docs/statistics.md`).
- ci(deps): **`github/codeql-action` moves to v4.39.6.** Upstream published
  v4.39.6 while the branch was in review, and the blocking
  `Stale Action Pins (gate)` fails a PR on any same-major release it has not
  taken. The init/autobuild/analyze/upload-sarif pins move together,
  `docs/ci-action-pins.md` is regenerated and `PINNED_ACTIONS` matches.
- fix(deps): **wasmtime 51.0.1 and serde_json 1.0.157 clear the December
  RustSec advisories.** Fourteen advisories covered `wasmtime` 49.0.7 (memory
  corruption when a component instantiates a non-exported module, Cranelift
  spillslot and jump-offset overflows, fuel amplification, Spectre guards
  missing on bulk memory) and three covered `serde_json` 1.0.151. The patched
  bands are `>= 50.0.4, < 51.0.0` and `>= 51.0.1`, and the 49 line has no
  patched release, so the workspace resolves `wasmtime`/`wasmtime-wasi` 51.0.1
  in both lockfiles and `serde_json` 1.0.157. The Flatpak offline crate pin is
  regenerated from the new lockfile, the pinning guard encodes the new bands
  (51.0.0 is still vulnerable), and the plugin runtime needs no source change:
  it uses `Engine`, `Module`, `Store`, `Linker`, fuel and epoch interruption,
  none of which changed shape. The `cache` feature stays off because the
  sandbox never uses it. A yanked `pin-project-lite` 0.2.16/0.2.17 also moves to
  0.2.19 in both lockfiles, because the yanked check fails on it.
- feat(gui): **an OBS import can merge instead of replace.** The report modal
  now offers *Replace* and *Merge*, shows what the chosen action adds, and names
  every scene it must rename to stay unique (`Game` -> `Game (2)`) before Apply.
  Merge keeps the live scenes, sources and bindings, adds the imported ones as
  their own instances and lands as one undo step. The first-start welcome step
  uses the same rule. New `ObsImport::merge_preview` / `merge_into` and
  `ObsMergePreview` in `rivulet-core` (`docs/scene-management.md`).
- feat(gui): **the OBS import shows a checklist of what to fix.** The report
  modal and the first-start welcome step now list every difference with the fix
  next to it (add a missing source, check the layout, set the transition, and so
  on), so a skipped source type cannot hide in a paragraph. New
  `ObsImportNote::checklist_hint` and `ObsImportReport::checklist`, EN/DE hints.
- feat(gui): **autosave with restore after a crash.** A snapshot of the scenes
  and sources is written on the first frame, once a minute and on exit, next to
  a session marker; a marker left behind means the previous run crashed, and the
  snapshot is offered for restore instead of being overwritten. Restore is one
  undo step, Discard deletes the snapshot, and the write is atomic. New
  `rivulet-gui/src/autosave.rs` (see `docs/session-safety.md`).
- feat(gui): **statistics dock.** A floating window shows the engine's
  recording and stream numbers — frame rate, encoder load, frames, file size,
  uptime, bitrate, dropped frames and queue fill — or an honest idle line when
  nothing runs (`docs/statistics.md`).
- feat(gui): **closing while streaming or recording asks first.** A close
  request from the window button or the window manager is cancelled while an
  output runs, and a short question names what runs: a stream, a recording, or
  both. "Keep running" returns to the session; "Close anyway" remembers the
  decision and closes at once. If the output ends while the question is open,
  closing works again without it. EN/DE keys, tests for the
  body selection and an `egui_kittest` test for the dialog.
- docs: the OBS roadmap lists the open OBS switcher gaps (docks, transitions,
  advanced audio, statistics, filter chain, source groups, collection manager,
  menu bar) and links the three most important ones to their issues (#484,
  #485, #486). No code changes.
- feat(gui): **the first start offers to take over an OBS collection.** The
  welcome step looks in the standard `obs-studio/basic/scenes` folders (new
  core helpers `default_collection_roots`, `find_collections` and
  `find_default_collections`), preselects the most recently written collection,
  imports it through the existing `obs_import` mapper and merges the scenes and
  sources into the current profile (`SourceManager::merge_collection` keeps the
  ids and skips a second import of the same file). It names the differences
  before the user relies on the result: OBS groups become folders, a non-1080p
  canvas is scaled, transitions move from the collection to folders, filters and
  unknown source types do not carry over, and the core report lists every skipped
  or approximated item. The step shows once (`obs_welcome_seen`, persisted),
  and its text exists in English and German.
- feat(gui): **the source list has an OBS-style right-click menu and drag
  order.** A layer row now opens Filters, Properties, Transform (reset
  position/size, reset crop), Order (front, raise, lower, back) and Copy;
  Raise/Lower renumber the paint order through the same helper as the drop, so
  two layers can no longer share a `z_order` and a step cannot become a no-op.
  Dragging a row onto another moves it in front of that row, a locked layer
  keeps its place and says why, and a drop reports "Layer order changed."
  Filters open the existing chroma-key control in a window instead of a second
  filter UI. EN/DE keys, core `move_source_before` tests, GUI menu/drag tests
  and a `ui_smoke` source contract cover the new path.
- feat(gui): **a failed update check says what failed.** The check now tells a
  used-up GitHub request limit (with the time the quota frees again), an
  unreachable network and a server error apart, each with its own sentence,
  instead of showing the raw client text. A `403` that is not a used-up quota
  stays a server error, so a blocked request is not mistaken for a wait.
- fix(gui): **a recording cannot start while an update installs.** The app
  closes as soon as the installer runs, so a take started in that window would
  be cut off. The Record buttons, the hotkey, MIDI and the OBS WebSocket
  `StartRecord` request all refuse, the record buttons now say why, and the
  WebSocket answer names the install instead of a missing source.
- fix(gui): **installing an update waits while a recording or a stream runs.**
  The installer replaces the running files and the app quits right after it
  starts, so a live take would be cut off. Settings now disables
  "Install & Restart" and says why, and a click that arrives anyway is dropped
  instead of queued, so the install cannot start by itself when the session
  ends.
- fix(updater): **a stalled update request gives up instead of hanging.** The
  check stops after 30 seconds (10 to connect) and a package download after
  five minutes; a timed-out attempt shows the usual error and can be retried.
  Before, one stalled request left `Checking` on screen and kept Download and
  Install disabled for the rest of the session.
- feat(gui): **a waiting crash report can be retried from Settings.** The row
  in Settings → Crash report now offers "Try now", which starts one attempt
  even after the launch's three attempts are spent; without it the only way
  was a restart. The attempt still runs alone: the button is disabled while
  another attempt is in flight.
- feat(gui): **a release can be skipped for good.** Settings → Updates offers
  "Skip this version"; the choice is kept across restarts and the top-bar hint
  stays quiet for that release until a newer one appears. "Show it again"
  clears it, and the download button stays available either way.
- feat(updater): **the update check sends the release list's ETag.** An
  unchanged list answers `304 Not Modified`, which costs no GitHub rate-limit
  request; the last offered release stays in a cache, so the hint does not
  disappear when the list is unchanged.
- feat(gui): **the startup update check is throttled.** The time of the last
  check is kept across restarts, and a launch less than six hours after it
  skips the automatic check: the request needs no token, so it shares GitHub's
  per-IP rate limit, and a restart loop must not spend one request per launch.
  The Settings button still checks immediately.
- feat(gui): **a newer release is visible from the first frame.** The update
  check now runs once at startup instead of waiting for Settings to be
  opened, and a quiet top-bar hint opens Settings → Updates; nothing is
  downloaded or installed without a click.
- fix(crash-upload): **a waiting report that expires unsent no longer
  disappears without a word.** Settings → Crash report now says how many
  waiting reports expired unsent, and the queue file keeps their ids apart
  from a deliberate decline; the crash record stays for the manual path.
- fix(crash-upload): **expiry cannot strand a running attempt, an open
  dialog, or a clock that jumped.** A queued report past its month now
  expires only between attempts, so a delivery still reaches the ledger and
  its crash record is removed; a consent dialog closes with its report
  instead of offering buttons that cannot act; and a crash record whose
  timestamp lies more than a day in the future expires instead of keeping
  its body until that timestamp plus a month.

- feat(gui): **Settings can file a feature request on the same local-only
  path as a crash report.** The crash-report section gained a title and a
  description field: the text is redacted for stream URLs and home paths
  (with the counts disclosed in the issue), and the button opens a prefilled
  GitHub issue labeled `enhancement` instead of the crash body. Nothing is
  transmitted by Rivulet — the text is percent-encoded into the issue
  composer, and a browser that cannot be opened leaves the URL on the
  clipboard instead.

- fix(crash-upload): **a queued report expires after 30 days and carries the
  crash's own time.** The queue kept every queued body on disk until it was
  delivered or declined, and stamped `created_unix` with the launch that
  offered it, so a report found a week after the crash looked a week younger
  and a body nobody ever sent stayed forever. A queued report now expires 30
  days after the crash: the queued text and its slot go, the id is remembered
  so the crash record cannot queue it again, and the record itself stays for
  the manual path. The envelope's `created_unix` is the record's
  `timestamp_unix`, not the offering launch's clock, and loading a queue file
  rewrites it without the expired bodies.

- feat(crash-upload): **a build can carry a crash-report sender.** The queue,
  the consent dialog and the retry policy existed without anything on the
  wire. `rivulet-core/src/crash_upload_http.rs` now sends one
  `PUT {endpoint}/reports/{id}` with the JSON envelope (one 30 s budget, no
  redirects followed), maps `2xx` to a delivered link — the
  `Location` header when it is an absolute `https://` URL, the request URL
  otherwise — `408`/`425`/`429`/`5xx` to a retry with `Retry-After` in
  seconds, and a redirect or any other status to a permanent refusal that
  names only the status. It is installed only when the build compiled
  `RIVULET_CRASH_UPLOAD_URL` in (`RivuletApp::new`), and only `https://` is
  accepted, so a shipped build still has no way to send anything.

- fix(gui): **a waiting report says why no attempt starts, and a sender
  that never returns is a retry.** A due report whose launch had spent
  its three attempts, or whose attempt was stuck in a sender that never
  came back, showed a next-attempt time that had already passed and then
  nothing happened. The row now says that an attempt is running, that the
  launch's attempts are spent (the next start tries again), or that the
  attempt starts in the next frame, and an attempt without an answer
  after 60 s is recorded as a retry, so the backoff grows and the late
  answer is dropped instead of applied twice.

- feat(gui): **the crash-report section shows what is still waiting.** The
  section listed only the delivered links, so a report that kept failing
  was invisible — the first real failure looked like nothing happened.
  Above the links it now lists the waiting reports with their title and
  either the next attempt in UTC with the attempt count or the missing
  consent decision, and below the links the last refusal of the service
  with its reason (kept in memory only, never written to disk). The
  one-shot status line no longer duplicates the refusal.

- fix(gui): **a crash report is built from the log of its own day.** The
  report text — and with it the report id — was built from *today's* log, so
  the same crash record rebuilt a different id on a later launch: `Keep
  local` asked about the same crash again, and the ledger of delivered
  reports no longer recognised the one it had already delivered. The report
  now reads the daily log of the day each pending crash happened, still
  appends the record's own `RIVULET CRASH` block, and contributes nothing
  for a day whose log retention already deleted it — the record alone still
  carries the crash. Without a pending record the button keeps reporting
  today's log. Pinned by
  `a_report_is_built_from_the_log_of_the_day_the_crash_happened`; the
  manual procedure in `docs/logging.md` says which log it reads.

- feat(chat): **the chat overlay is adjustable from the dock.** Font size, line
  count and panel opacity were baked into `ChatOverlayStyle::default()`, so
  tuning the panel to a stream meant editing code. The chat dock now has a
  folded **Chat overlay (scene layer)** section with three sliders (font size
  1–6, lines 1–20, panel opacity 0–100 %); the values live in the persisted
  `ChatOverlaySettings`, are clamped before they reach the renderer and are
  part of the frame cache key, so moving a slider rebuilds the panel on the
  next frame. A translucent panel is blended over the scene by the compositor,
  so the Live picture and the recording agree on it. The documented limits —
  no emotes or badges, uppercase-only bitmap font, non-ASCII characters as `?`
  — sit next to the controls and in `docs/twitch-chat.md`.

- feat(core): **crash records carry a backtrace, and reports print it.** A
  record held only the panic message and its `file:line`, so a report said
  where a panic happened but not how the code got there — and with
  `panic = "abort"` there is no later process to reconstruct it. The hook now
  captures `std::backtrace::Backtrace::force_capture()` (independent of
  `RUST_BACKTRACE`), redacts home paths and stream URLs before the record
  reaches the disk, bounds the trace to 40 frames / 8 kB (a cut trace says
  `... N more frame(s) omitted`) and writes it as an indented `backtrace:`
  section. The report prints each block's trace in its own fenced block, and a
  record written before the section existed still parses and simply shows
  none.

- feat(chat): **chat can be put on the scene as a layer.** The dock was the
  only place chat existed, so a streamer could not show it on the program. A
  new `SourceKind::Chat` layer renders the dock's bounded newest messages into
  an RGBA frame (`rivulet-core::chat_overlay`) and the compositor attaches it
  like a capture or browser frame, so the Live picture and the encoded file
  show the same pixels. The frame uses a built-in 5x7 bitmap font (uppercase,
  no emotes yet), wraps long lines, keeps the newest eight by default, renders
  an empty panel for an empty dock and falls back to its coral layout tile
  before the first frame exists. `rivulet-core/tests/chat_scene_layer.rs`
  composes a chat layer and finds its text in the composed canvas.

- feat(gui): **the Live picture shows the preset's output scaling.** A
  `720p30` recording is 1280x720, but the Live picture kept painting the
  1920x1080 scene canvas, so the preview carried detail (and, for the 4:3
  `480p30` preset, framing) that the file never has. The picture box now
  reserves and paints the preset's output size; a preset whose aspect differs
  from the canvas gets the black letterbox `videoscale` adds instead of a
  stretched program. The tests push the rendered picture and the composed frame
  through one model of that scaling, so a preview drift cannot hide behind the
  scaler.

- fix(chat): **Kick chat connects over `wss://` as well as `ws://`.** The Kick
  worker refused a TLS Pusher endpoint with "Kick wss:// is not supported
  yet", so an installation behind a TLS requirement could not join Kick chat at
  all. The socket is now wrapped in a rustls client stream (trusting the OS
  certificate store) when the endpoint starts with `wss://`; the TLS and
  WebSocket handshakes run under their own 10 s budget before the loop's 500 ms
  read timeout applies, and a certificate failure is reported as a TLS error
  instead of a handshake that never finishes.
  `wss_endpoint_completes_a_tls_handshake_and_reads_chat` drives the client
  against a local TLS listener with a self-signed `localhost` certificate and
  reads a Pusher chat event through the encrypted stream.

- fix(core): **the encoder pins BT.709, so a recording keeps the preview's
  colours.** The encoder input caps named only the pixel format (I420/NV12), so
  `videoconvert` chose a matrix from the geometry — BT.601 for SD — and the
  encoder wrote that into the bitstream; a player assuming BT.709 for the file
  then showed it paler than the Live picture. Every backend and codec now asks
  for `colorimetry=bt709` with `range=limited`: the matrix is what lands in the
  VUI, and the range field keeps the conversion deterministic instead of
  relying on `videoconvert`'s default. `rivulet-core/tests/encoder_colorimetry.rs`
  encodes a composed frame with six flat patches (near-black, mid grey,
  near-white and the three primaries), decodes it again, compares every patch
  with the composed colour within eight levels and asserts the file declares
  BT.709 — without the pin an SD file carries BT.601, which is exactly what a
  BT.709 player renders wrong.

- fix(gui): **the Live picture paints the capture, not the composed frame, and
  its box is the 1920x1080 canvas.** While a recording ran, the compositor's
  output frame doubled as the capture thumbnail and the picture used that
  thumbnail as a capture layer's pixels: the program appeared inside itself,
  squeezed into the layer box, while the encoder wrote the raw capture there.
  The output frame and the raw capture now travel in separate previews
  (`recording_preview` follows what the encoder receives, `capture_preview`
  holds the frame the picture paints), and the picture box is reserved from the
  scene canvas instead of the last frame, so a 4:3 monitor preview no longer
  squashes the 16:9 program or shifts the box when the first composed frame
  arrives. Tests:
  `the_program_picture_paints_the_capture_not_the_composed_frame` feeds a scene
  with a placed capture through `compose_output_frame` like a recording tick and
  compares the headless picture with the composed frame,
  `the_preflight_preview_paints_the_raw_capture` does the same for the preflight
  state through `compose_scene`, and
  `the_live_picture_box_is_the_scene_canvas_not_the_last_frame` draws the Live
  picture against a 4:3 capture preview and measures the reserved box. Both
  comparisons also assert the raw quadrant pixels inside the capture box and the
  canvas background around it, so a picture painting the composed canvas into
  the layer cannot pass.

- fix(core): **a scaled layer is filtered bilinearly in the recording and the
  stream, like the Live picture.** `SceneSnapshot::render_rgba` sampled scaled
  layers at the nearest texel while the Live picture's textures use `LINEAR`,
  so every scaled layer was jaggier on air than in the preview — a whole-texel
  jump at every seam. The compositor now interpolates bilinearly with the
  mapping the texture filter uses (canvas pixel centre to texel space, indices
  clamped to the frame), still copies pixels that map onto a single texel
  unchanged (a 1:1 full-canvas capture stays byte-identical), and blends the
  interpolated colour premultiplied. The contract is documented in
  `docs/ui-design.md` ("Picture sampling"); the tolerance test
  `a_scaled_layer_looks_the_same_in_the_preview_and_the_encoded_frame` doubles a
  capture layer's footprint and allows two levels of difference, and
  `a_scaled_layer_samples_bilinearly_between_texels` pins the blended seam.

- ci(deps): **`softprops/action-gh-release` moves to v3.0.5.** Upstream
  published v3.0.5 after the v3.0.4 pin, and the blocking
  `Stale Action Pins (gate)` check fails an open PR on any same-major release
  it has not taken, so the gate would redden this PR for a reason its change
  has no part in. The pin moves `8a0cd65` -> `88b7839` in `ci.yml` and
  `release.yml`; `docs/ci-action-pins.md` is regenerated and the
  `PINNED_ACTIONS` table in `rivulet-core/tests/ci_pinning.rs` matches.

- feat(gui): **the Live picture has a headless renderer, so the preview can be
  compared with the encoded frame automatically.** `app/program_picture.rs`
  runs `draw_program_scene` on an offscreen `egui::Context`, tessellates the
  result and rasterizes the triangles with a small software rasterizer: no
  window, GPU or display, so the same picture is produced on a CI runner.
  `ProgramPicture::to_png_bytes` writes it as a PNG. The picture is drawn
  without editor chrome (layer outlines and names), which is not program
  content, and the tile fallback no longer rounds its corners, a shape the
  encoded frame never had. Tests:
  `the_headless_program_picture_matches_the_encoded_frame` compares every pixel
  of a composed scene (1:1 capture, cropped capture, colour tile) with
  `SceneSnapshot::render_rgba`,
  `the_headless_program_picture_is_written_as_a_png` round-trips the PNG, and
  `a_scene_without_a_picture_renders_nothing` pins the "no program" answer.

- feat(core): **a `rivulet render` layer can carry a crop.** A cropped reference
  frame required the GUI, because `RenderLayerConfig` had a transform but no
  crop, so a headless render of a cropped scene drew the whole source. The new
  `crop` field is written onto the scene binding the config builds, which is
  the same field the compositor reads, so the rendered frame crops exactly like
  the editor's layer: the region is scaled into the transform rect and the
  layer does not move. Omitting the key keeps the whole source, so existing
  configs render unchanged. Tests:
  `a_configured_crop_reaches_the_composed_layer` and
  `a_layer_without_a_crop_keeps_the_whole_source`.

- fix(gui): **a browser layer in the Live picture shows its webview frame, not
  a colour tile.** The compositor already had the browser frames, so the
  recording and the stream carried the page while the program picture showed
  the browser's layout tile - the two looked different for the one layer kind
  whose content is a live page. The Live picture now uploads the newest
  `BrowserFrame` to a texture (a frame whose renderer sequence is already on
  the GPU is skipped) and paints it through the same crop, rotation and
  placement the encoder uses. The browser backend also ticks while the composed
  scene has a browser layer, so the picture keeps up on the Live tab and not
  only while the Scenes browser panel is open. Test:
  `a_browser_layer_previews_the_frame_the_encoder_composes` compares the pixel
  the preview samples with the pixel the composed frame carries, for a cropped
  and an uncropped layer.

- fix(core): **a rotated layer is composed inside its rotated bounding box, not
  cut to the unrotated rect.** Settings aside its crop, a layer turned 90°
  showed a band only as tall as the unrotated rect in the recording and the
  stream: the rasterizer clipped its rotated picture to the transform rect, so
  the corners a rotation reaches outside it were lost, while the Live picture
  drew them. `rivulet_core::layer_bounds` now returns the bounding box of the
  rotated rect (the rect itself when unrotated), which is what the rasterizer
  iterates, and a rotated fallback tile is painted as the rotated quad instead
  of its box, so the corners stay background. Tests:
  `layer_bounds_of_a_rotated_layer_is_the_rotated_bounding_box`,
  `a_rotated_layer_paints_its_rotated_bounding_box` and
  `a_rotated_tile_paints_the_rotated_rect_not_its_box` (core),
  `program_scene_rect_is_the_rotated_bounding_box` (GUI).

- feat(core): **an OBS collection without `resolution` falls back to
  `migration_resolution`.** Checked against real OBS 31+ collections: the base
  canvas is the top-level `resolution` (an item at `pos: 0,0` carries
  `pos_rel: -1.7778,-1.0`, the position normalized on 1920x1080), while
  `migration_resolution` records the canvas a version-2 collection was migrated
  from. A file that names only the latter is now scaled from it instead of
  being taken as 1920x1080. The `canvases` array is not read: OBS stores only
  `{"info": {"name", "uuid", "private", "flags"}}` per canvas, so it names
  canvases without carrying a resolution. Tests:
  `a_collection_without_a_resolution_uses_its_migration_resolution`,
  `the_saved_resolution_wins_over_the_migration_resolution` and
  `canvases_name_a_canvas_without_carrying_its_resolution`.

- fix(gui): **the Live picture shows crop and rotation of the encoded picture.**
  The program picture ignored a layer's crop and drew a rotated layer
  unrotated, so a scene could look different on screen than in the recording
  and the stream - exactly the drift a "what is on air" view must not have. The
  picture is now built from the same `SceneSnapshot` the compositor builds and
  paints through the compositor's own helpers: `rivulet_core::layer_bounds` for
  the placement (transform rect clipped to the canvas, the rect a rotated layer
  is written into), `rivulet_core::crop_region` for the source pixels a layer
  shows (drawn as the texture's UV rectangle, so a crop no longer moves the
  layer), a rotated texture-mapped quad clipped to that same rect, and
  `rivulet_core::layer_tile_color` as the single tile-colour table. A crop that
  consumes the frame falls back to the tile, like the compositor. Tests:
  `program_scene_rects_are_the_encoded_layer_rects`,
  `program_layer_uv_follows_the_layer_crop` and
  `program_layer_quad_rotates_about_the_rect_center` (GUI) pin the mapping;
  `layer_bounds_are_the_rendered_pixel_bounds` and
  `crop_region_is_the_sampled_source_not_the_layer_rect` (core) pin that the
  helpers are what the rasterizer actually paints.

- fix(core): **an audio layer paints no placeholder box in the composed
  program.** A scene with an audio source (an imported OBS collection, for
  example) had the audio layer's transform filled with a grey tile, so the
  recording and the stream carried a box where the sound actually is. Audio
  layers stay in the snapshot (the scene owns them) but paint nothing, and the
  Live picture skips them the same way. Test: `an_audio_layer_paints_no_tile`.

- feat(core): **an OBS collection authored on another canvas is scaled onto the
  1920×1080 program canvas.** OBS 31+ stores the base resolution a collection
  was authored on; a 1280×720 collection was previously imported verbatim, so
  every layer landed in the top-left corner of Rivulet's canvas. Positions and
  sizes are now multiplied by the canvas ratio (each axis on its own, the way
  OBS rescales a collection), while crop (source pixels) and rotation (an
  angle) stay untouched, and the report names the origin resolution in a new
  `CanvasRescaled` note. A collection already on 1920×1080 is imported
  unchanged and carries no note; a collection without a stored resolution (OBS
  30 and older) keeps OBS's 1920×1080 default. Tests:
  `a_collection_on_another_canvas_is_scaled_to_the_program_canvas` and
  `a_collection_on_the_program_canvas_is_not_rescaled`.

- feat(gui): **the Live workspace shows the program scene, not just the capture.**
  After an OBS import the tab listed the imported scenes in the dock and showed
  nothing else, because the picture was the raw capture preview from the Record
  view: the scene only reached the picture once recording or streaming composed
  it. The picture now renders the active scene (Studio Mode: the preview scene)
  over the scene canvas, which is also what the encoder gets. Screen, game and
  webcam layers carry the live capture pixels while a capture preview runs;
  every other layer, and every capture layer without pixels, keeps its
  kind-coloured tile with the source name - the same fallback the snapshot
  export and the compositor already use. Composition off, no active scene or a
  scene without a picture layer keeps the previous capture preview and hint, so
  nothing can blank out. The Record view keeps its raw capture thumbnail
  unchanged.

- fix(gui): **the empty recording preview's hint leads to the source picker.**
  The Live workspace draws the same preview as the Record view but owns no
  source picker, so "Select a source to preview it." sat in the picture area as
  dead text that did nothing when clicked. Outside the Record view the hint is
  now a link that switches to the Record view, where the monitor or window that
  feeds the preview is chosen (hovering it names the target view); the Record
  view keeps the plain instruction right above its own picker.

- feat(gui): **the Settings view has a filter.** Fourteen sections in four
  groups beat one flat column, but "where is that setting?" still meant opening
  every group. A field above the groups now matches section titles in both UI
  languages: groups with a hit open and the matching section gets an accent
  frame, groups without a hit are hidden, and a query that only names a group
  ("advanced", "erweitert") keeps that whole group reachable. The filter is
  transient (never persisted), the clear button resets it, and both the empty
  result and the match count are localized.

- feat(gui): **the Settings view is split into four collapsible groups.** The
  fourteen sections used to be one flat column; they now sit under Recording
  (NDI output, hotkeys), Streaming (obs-websocket, remote companion), Signals
  (alerts, webhook receiver, EventSub) and Advanced (plugins, MIDI, updates,
  theme/motion, Discord presence, telemetry, crash reports), in that order.
  Each group is a `CollapsingHeader` whose open state is stored in the app
  state (`settings_groups`), so a folded group stays folded across view
  switches and restarts; Advanced starts folded, the other three start open.
  Update handling and the plugin permission dialog were hoisted out of the
  sections, so a folded group can neither stall an update nor hide the dialog.
  The four headers are translated in EN+DE (`settings_group_recording`,
  `settings_group_streaming`, `settings_group_signals`,
  `settings_group_advanced`).

- feat(gui): **the sidebar views have `Ctrl/Cmd+1..8` shortcuts.** The eight
  `AppView`s in `AppView::all()` order (Live, Record, Mixer, Scenes, Stream,
  Assistant, Settings, Help) switch on the platform command modifier plus their
  position, and each sidebar entry shows its combo as a dimmed hint
  (`Ctrl+1`…`Ctrl+8`, `Cmd+1`… on macOS, matching the modifier that is actually
  dispatched). The digits are modified on purpose: plain `1`..`8` stay with text
  input and the unmodified `F1`..`F8` scene hotkeys keep their keys, so nothing
  is shadowed. Dispatch shares the scene shortcuts' text-input guard, so typing
  in the chat or a rename field never changes the view; the `ui_smoke` contract
  test `view_shortcuts_bind_ctrl_digits_without_colliding_with_scene_keys` pins
  the mapping, the modifier guard, the sidebar hint and the F-key separation.

- fix(gui): **the record view's transport buttons are translated.** Stop, pause
  and mute were hard-coded English ("⏹ Stop Recording", "⏸ Pause", "▶ Resume",
  "🔇 Mute", "🔊 Unmute") while every other label in the same panel went through
  `tr()`, so a German UI mixed both languages. They now use `stop_recording` and
  the new `pause_recording` / `resume_recording` / `mute_recording` /
  `unmute_recording` keys (EN+DE), and the stop button is built like the Live
  and non-Windows record views' one (`⏹ <label>`), so the same button reads the
  same in every view; the non-Windows record view's four hard-coded labels moved
  to the shared keys as well.

- feat(gui): **the Live workspace is laid out for an 800x600 window.** The view
  used to stack picture, scene dock and mixer in the page's scroll area, so the
  dock started below the fold and the preview was scaled by width only
  (clamped to 50 %) and could overrun the viewport height. The picture and the
  scene dock now share the top row (dock on the right), the mixer is a strip
  below, and the preview fits the remaining width *and* height
  (`fit_preview_size`). The page's scroll area is skipped for this view (every
  other view keeps it), so the heading, the record/stream bar and the whole
  workspace stay on screen at 800x600 without scrolling; only the dock and the
  mixer scroll inside themselves. When the remaining height drops below what the
  layout needs (small window, several status/error lines), the view falls back
  to a scroll area at its minimum height instead of clipping the mixer
  (`live_workspace_needs_scroll` / `live_workspace_min_height`, unit-tested). The preview also reserves its box before the
  first frame — the last frame's aspect ratio, 16:9 while none has arrived — and
  keeps the outline while empty, so the workspace no longer jumps when a frame
  stream starts late or stalls; the Record view keeps its width-only sizing.
  New unit test
  `live_preview_fits_both_dimensions_and_reserves_before_the_first_frame`.

- ci(deps): **`cargo-deny-action` moves to v2.1.5.** Upstream published
  v2.1.4 and then v2.1.5 after the v2.1.3 pin, and the blocking
  `Stale Action Pins (gate)` check fails an open PR on any same-major release
  it has not taken, so the gate would redden this PR for a reason its change
  has no part in. The pin moves `17aeb3c` -> `bb119f7`;
  `docs/ci-action-pins.md` is regenerated and the `PINNED_ACTIONS` table in
  `rivulet-core/tests/ci_pinning.rs` matches.

- ci(scorecard): **the required `OpenSSF Scorecard` check no longer runs from a
  Docker image.** The workflow used `ossf/scorecard-action`, so every run pulled
  `ghcr.io/ossf/scorecard-action:v2.6.0`; on 2026-11-26 that image's multi-arch
  index pointed at two platform manifests that both returned 404, `docker pull`
  failed, and the required check reddened every branch — including PRs that never
  touched the workflow — before a line of repository code ran. `scorecard.yml` now
  downloads the pinned `scorecard` CLI release, verifies the tarball against the
  SHA-256 published with that release, and runs it with `--format=sarif
  --show-details` (the action always rendered finding details; without the flag
  each alert would fall back to a placeholder location instead of the workflow
  line). The SARIF
  writer needs a per-check policy, which the image used to ship as `/policy.yml`,
  so the same policy now lives in `.github/scorecard-policy.yml`. The SARIF
  artifact, the `openssf-scorecard` Code Scanning category and the read-only
  workflow token are unchanged. Publishing to the OpenSSF API moves to a separate,
  **not-required** `OpenSSF Scorecard (publish)` job in the same workflow: only
  `ossf/scorecard-action` can publish (it signs the results with the OIDC token and
  the CLI has no publish mode), so the action stays pinned there with
  `id-token: write`, but the weekly scheduled run is its only trigger: the API
  keeps one record per project (last write wins), so publishing on every
  `develop` push would only overwrite it while re-pulling the image. A broken
  action image now costs at most a week of badge/API freshness, never the
  required check.
  Version and checksum are pinned in the workflow and bumped by hand, because
  Dependabot only updates `uses:` pins;
  `scorecard_workflow_runs_the_pinned_cli_without_a_docker_image` pins the setup
  and `docs/security.md` records the bump rule.

- ci(deps): **`github/codeql-action` moves to v4.39.5.** Upstream published
  v4.39.5 after the previous bump to v4.39.4, and the blocking
  `Stale Action Pins (gate)` check fails an open PR on any same-major release
  it has not taken, so every PR stayed red until the pin moved. The four
  sub-actions (`init`, `autobuild`, `analyze`, `upload-sarif`) share one SHA,
  `1bd86f2` -> `915412f`; `security.yml` and `scorecard.yml` both point at the
  released commit, `docs/ci-action-pins.md` is regenerated and the
  `PINNED_ACTIONS` table in `rivulet-core/tests/ci_pinning.rs` matches.

- fix(deps): **`cookie` moves to 0.18.3, clearing `RUSTSEC-2026-0594`** — a
  medium (6.5) advisory published on 2026-11-23: private cookies took their
  AES-256-GCM nonce from `rand::thread_rng()`, whose buffered bytes survive a
  `fork()`, so parent and child sealed their first private cookies with the
  same nonce — and two cookies that share a nonce leak the XOR of their
  plaintexts and the GHASH key, which forges private cookies. 0.18.3 draws
  nonces from the operating system's generator instead. The crate reaches the
  build only through `wry` 0.57 in `rivulet-browser`, which asks for `0.18`, so
  this is a patch update inside the existing range. `Cargo.lock` and
  `fuzz/Cargo.lock` resolve 0.18.3, the Flatpak offline crate pin is
  regenerated (`packaging/flatpak/cargo/cargo-sources.json`),
  `audited_dependencies_remain_on_fixed_releases` guards the new minimum and
  `docs/security.md` records the fixed release. Rivulet never forks and adds
  no private cookies — and the advisory exempts Windows builds outright — but
  the audit gate fails on any resolved advisory: no ignore entry, no pin-back.

- fix(deps): **`url` moves to 2.5.9, clearing `RUSTSEC-2026-0592`** — a stack
  overflow in `Url::origin()` when it parses nested `blob:` URLs, published by
  RustSec on 2026-11-20. `url` 2.5.8 reached the build twice: through
  `wasmtime-wasi` 49.0.7 on the plugin-sandbox path and through `webbrowser` →
  `egui-winit` in the GUI. `Cargo Audit` and `Cargo Deny` failed the required
  `Security` check on `develop` from that day on, which also kept every open PR
  red. The lockfile now resolves `url` 2.5.9 (with its `form_urlencoded` 1.2.3
  companion) in `Cargo.lock` and `fuzz/Cargo.lock`, and
  `audited_dependencies_remain_on_fixed_releases` guards the new minimum. No
  ignore entry and no pin-back: the fix is a patch update inside the existing
  caret range.

- fix(ci): **the temporary `release/v*` branch is deleted again after a
  release.** The cleanup compared the branch tip against the *tag object*
  that `git tag -a` pushes, so the tag-anchor rule could never match and every
  branch survived; the tag is peeled to its commit first. The deletion uses
  `/git/refs/` — the collection endpoint — because `/git/ref/<ref>` only reads
  and answered 404 on `DELETE`. The delete step now lives in the existing
  release job: Scorecard flags *every* job-level `contents: write`, and a
  dedicated third grant for a ref deletion the release job can do itself only
  produced another Token-Permissions alert. The deletion is the job's last
  step, so the cleanup now runs *before* `Verify published release
  (post-publish)` starts; that job checks out the tag rather than the branch,
  and a failed release is recovered from the tag or the commit SHA — the
  references that outlive the temporary branch — never from the `release/v*`
  branch the cleanup has just removed. To keep that safe the rebuild is
  pinned to the version job's commit SHA instead of the branch (the rebuild
  workflow already accepts a SHA), so publishing still does not wait for
  `Rebuild & Compare` (issue #288) and the deleted branch cannot race it.
  `alpha_release_cleans_up_its_temporary_branch` pins the anchor rule, the
  peeled tag, the refs endpoint, the folded job and the two remaining
  job-level write grants.
- ci(obs): the weekly OBS upstream check keeps one issue per release-note
  candidate instead of filing a fresh copy on every run.
  `scripts/check-obs-upstream.py --sync-issues` matches a candidate against the
  tracked issues by *upstream title* (normalised: the `OBS: ` prefix, an
  upstream PR reference in either shape (the legacy `[author] (#123)` suffix or
  the markdown link `([#123](…))`), a trailing `[author]` tag and the
  `— <decision> (<pillars>)` suffix are ignored) and updates that thread's body with the current release tag,
  decision and quoted note. Closed threads are matched too and deliberately
  stay closed — a candidate whose canonical thread was already decided is
  reported as `left closed`, never reopened, rewritten into a live queue entry,
  or refiled next week; an open thread still wins over a closed one. The
  dedicated tracked fetch reads `state=all` (newest activity first, bounded to
  three pages), while the community-wish sweep keeps reading open issues only.
  New issues are reserved for `strong-fit` and `review` candidates and carry
  the `feature` and `obs-upstream` labels, so a sweep thread is distinguishable
  from the weekly review issue and from a plain community wish; the workflow
  creates `obs-upstream` idempotently (`gh label create --force`) before the
  sync and fails loudly if it cannot, so a missing label can never be dropped
  silently at issue creation. A `not-aligned` note stays in the weekly report
  and checklist. The workflow
  gains a `Sync OBS candidates to tracked issues` step with `GITHUB_TOKEN` and
  no `continue-on-error`, the self-test covers closed-thread keep-alive,
  open-over-closed preference and the creation restriction, the ci_pinning
  guard `obs_upstream_candidate_issues_are_deduplicated_by_title` is extended,
  and `docs/obs-upstream-check.md` documents the rules.
- docs(readme): **the feature-parity table stops understating M5.** Hotkeys and
  the source-delete hotkey were still listed as `Partial`/`Open`, and platform
  parity as `Open`, although all three shipped: the table now names the
  rebindable hotkey set with its persistence and OS-registration rules, the
  `delete_source` action with its deliberately in-app-only scope, and the
  Windows/Linux-verified, macOS-implemented state with the gaps that remain —
  each row pointing at `docs/hotkeys.md` and `docs/platform-feature-matrix.md`.

- fix(security): **the plugin host moves to `wasmtime`/`wasmtime-wasi` 49.0.7,
  clearing the nine advisories that turned `Cargo Audit` red on every commit
  since 2026-11-19** (`RUSTSEC-2026-0566` through `-0573`, and
  `RUSTSEC-2026-0587`). `-0587` is the important one: a WASI filesystem
  sandbox escape on Windows through a drive-prefixed path component, i.e. a
  path out of the plugin sandbox on the platform most users run. The other
  eight describe 49.0.5: unbounded host memory growth through empty writes to
  `AsyncWriteStream` (`-0566`) and to `wasmtime-wasi-http` bodies over HTTP/2
  (`-0571`), a stale GC heap base pointer that lets a guest abort the host
  (`-0568`), a GC heap reservation that aborts the process (`-0573`), aborts
  in builds without the `threads` (`-0567`) or `gc` (`-0570`) feature, a panic
  in `Caller::get_module_export` (`-0569`) and a panic when a component
  cancels a stream or future copy on the wrong end (`-0572`). The 49 line is
  patched by 49.0.6 (`-0566`..`-0573`) and 49.0.7 (`-0587`), so the workspace
  resolves 49.0.7 - a patch update with no plugin ABI change, still on
  wasmtime 49's default feature set without `cache` (see
  [`docs/security.md`](docs/security.md)), so the zstd advisories stay gone.
  The requirement in `Cargo.toml` is raised from `49.0` to `49.0.7`, so a
  lockfile refresh cannot fall back below the patched release. `Cargo.lock`,
  `fuzz/Cargo.lock` and the Flatpak offline crate pin (regenerated with
  `packaging/flatpak/generate-cargo-sources.sh`) move together; `cargo audit`
  reports no vulnerabilities and no advisory is silenced with an ignore entry.

- fix(gui): **duplicating a scene copies its sources instead of leaving the
  copy empty.** The Duplicate button only ever copied the scene node, so the
  new scene opened with no items while the original kept the only ones — OBS's
  "Duplicate Scene" brings every source along. `SceneManager::duplicate_scene`
  still owns the node (fresh id, same folder, same kind), and the GUI pairs it
  with the new `SourceManager::duplicate_scene_bindings`: each scene item is
  copied into the new scene as its own source instance — binding properties
  (transform override, crop, visibility, lock, z-order) preserved, source
  definition under a fresh id with the same ` copy` name paste uses — so
  editing the duplicate never reaches back into the original scene. A binding
  whose source is missing is skipped rather than copied as a dangling item.
  The whole duplicate is **one** undo step: `SceneManager::without_undo` and
  `SourceManager::without_undo` keep the ready-made-node and the item copy out
  of their own histories, and the pre-edit state of both managers travels as a
  single compound step in the app. One `Ctrl+Z` therefore takes the duplicated
  scene and its copied items back together - before this, the first press
  removed only the copied items through the paste stack and left an empty
  duplicated scene behind for a second press. Undo and redo now also pick the
  newest entry by a shared change stamp (`next_change_seq`) instead of a fixed
  paste-then-scene stack priority, so a compound step, a scene edit and a scene
  item paste interleave in the order the user made them. Covered by
  `duplicate_scene_bindings_copies_items_with_own_source_ids`,
  `duplicate_scene_bindings_is_undoable`,
  `duplicate_scene_bindings_of_empty_scene_changes_nothing`,
  `without_undo_keeps_a_scene_copy_out_of_the_paste_history`,
  `without_undo_keeps_an_edit_out_of_the_scene_history`,
  `undo_and_redo_entries_carry_increasing_change_stamps` (core),
  `duplicate_scene_action_copies_the_scene_items_with_own_ids` and
  `duplicate_scene_undo_reverts_the_scene_and_its_items_in_one_step` (GUI).

- feat(gui): **an OBS Studio collection imports straight into the running
  collection, sources and groups included**
  ([#367](https://github.com/thoser666/Rivulet/issues/367)). The Scenes menu
  now has **Import OBS collection…**: it reads the file `rivulet_core::obs_import`
  already maps and shows that report - scenes, group folders, sources, bound
  scene items, and every difference the mapper had to make - in a modal before
  anything changes. Apply replaces the live scene collection and its sources
  with the mapped ones, i.e. exactly the state the next restart restores:
  group sources become folder scenes, group members and scene items become
  bindings with transform, crop, visibility and lock preserved, and
  `current_scene` becomes the active scene. Applying is **one undo step**: the
  pre-edit state of both managers is recorded as the same `CompoundStep` a
  scene duplicate uses, so a single `Ctrl+Z` brings the previous collection and
  its sources back and `Ctrl+Y` re-applies the import. The replacement also
  drops state
  that names the previous collection: scene selection, fold state, the drag
  target, the copied scene item, the composition selection, and Studio Mode's
  preview/program roles, which re-point at the imported active scene. Cancel,
  closing the modal and an unreadable file all leave the live collection
  untouched; a broken file reports through the status line and the global
  issue surface. The CLI stays the report/export path - `import-obs --out`
  still writes the scene tree only, so bindings reach Rivulet through the GUI
  import. Tests: `stage_obs_import_leaves_the_live_collection_untouched`,
  `apply_obs_import_replaces_the_collection_and_its_sources`,
  `apply_obs_import_brings_groups_and_bindings_into_the_collection`,
  `stage_obs_import_reports_a_broken_collection_without_staging_it`,
  `apply_obs_import_is_one_undo_step` (GUI) and
  `obs_import_keys_translate_in_both_locales` (i18n).

- refactor(deps): **`chrono` is replaced by `time`, so the security gate needs
  no advisory exception any more.** `RUSTSEC-2026-0543` (2026-11-17) marks
  `chrono` unmaintained with no fixed release; while it was a direct dependency
  of `rivulet-core` and `rivulet-gui`, `deny.toml` had to ignore that one
  advisory to keep `Cargo Deny` — and the required `Security` check — green.
  Both crates now take their wall-clock timestamps from `time` (already resolved
  transitively), and the formats are unchanged: recording file patterns and the
  daily log name stay `%Y-%m-%d` / `%H-%M-%S`, the replay save dialog keeps
  `%Y-%m-%d_%H-%M-%S`, and the S3 SigV4 headers keep `%Y%m%d` and
  `%Y%m%dT%H%M%SZ` in UTC whatever offset the caller passes. The
  `RUSTSEC-2026-0543` ignore entry is gone; `docs/security.md` records why no
  exception is needed instead. `rivulet_core::local_now()` centralises the
  local-zone lookup used by the log, file-name and crash-report paths and falls
  back to UTC where `time` refuses to guess an offset.

- fix(gui): **the scene collection survives a restart.** `RivuletApp` carried
  `scenes` and `source_manager` behind `#[serde(skip)]`, so `save()` never wrote
  the collection: every restart came back with no scenes, and only a manual
  Export/Import kept them. Both now travel in the app blob with the rest of the
  state (`#[serde(default)]`, so a state file written by an older build still
  loads), which restores the scene tree, folder parents, per-folder transitions,
  the active scene and every scene-local source binding.
  `the_scene_collection_and_its_sources_survive_a_restart` drives the real
  `save()` → `restore_from_storage` path. The switch-back stack stays out of it:
  like undo/redo it is session navigation, so `SceneManager` no longer writes
  `history` into the collection JSON either and a restored collection starts
  with an empty one
  (`manager_export_keeps_the_switch_history_out_of_the_collection_format`).




- ci(deps): **one documented advisory exception keeps the security gate green.**
  RustSec published `RUSTSEC-2026-0543` ("chrono is unmaintained", no safe
  upgrade) on 2026-11-17. `chrono` is a direct dependency of `rivulet-core` and
  `rivulet-gui`, so `Cargo Deny` and with it the required `Security` check failed
  on every branch from that day on, including `develop` itself. `deny.toml` now
  ignores that one advisory and nothing else; `docs/security.md` records why,
  that a new `chrono` advisory still fails, and that the entry ends with the
  migration to `time`.
- docs(crates): **`missing_docs` is on in twelve crates instead of one.** The

  workspace doc build only fails on undocumented items where the lint is on, so
  every crate but `rivulet-core` could grow undocumented API with the gate
  green. `rivulet-audio`, `rivulet-plugins`, `rivulet-vulkan-layer`,
  `rivulet-obs-compat`, `rivulet-updater`, `rivulet-capture` and `rivulet-cli`
  now carry `#![warn(missing_docs)]` and the 85 items they reported are
  documented; `rivulet-launcher`, `rivulet-browser` and
  `rivulet-opengl-hook-dll` take the attribute as well (measured clean), and
  `rivulet-obs-websocket` follows with the 29 items of its backend bridge after
  the protocol layer went first under an attribute on the module.
  `ci_pinning` pins both directions: a crate or module cannot drop the attribute
  silently, and an exception cannot stay listed after it was documented. Entries
  are per crate or per public module, so a crate can enforce the layer that is
  documented while the rest is still open; that list is empty now.
  `rivulet-obs-compat` also drops its unused `cc` build-dependency (it has no
  `build.rs`), removing the last Cargo warning from the doc log.
- feat(core): **an OBS Studio scene collection imports into Rivulet scenes and
  sources, and every difference is reported** (M9,
  [#367](https://github.com/thoser666/Rivulet/issues/367)).
  `rivulet_core::obs_import` reads the JSON OBS writes to
  `basic/scenes/<collection>.json`: scenes, groups and nested groups become
  `Scene`s linked through `parent`, scene and group items become `SourceManager`
  bindings, `pos`/`alignment` become a `Transform` (the anchor is converted to a
  top-left corner), `bounds` becomes width/height, `crop_*` becomes `Crop`, and
  `visible`/`locked` land on the binding; `device_id`, `window` and `monitor`
  feed `Source::device_id`. The first item in an OBS scene's list is drawn on
  top, so the item order is reversed to match Rivulet's z-order. Anything
  without a counterpart lands in a typed `ObsImportReport` instead of
  vanishing: unsupported OBS source types (skipped - a placeholder would need a
  breaking `SourceKind` variant), payload keys such as `url` and `file`,
  `scale` without `bounds`, the collection's global transition (Rivulet
  overrides per folder), a derived scene order, an unknown `current_scene`,
  dangling items and groups, and group cycles. `rivulet import-obs <collection.json>
  --dry-run [--json]` prints the report and writes nothing; `--out <file>`
  writes the scene tree atomically in the format the GUI's "Import scene
  collection" reads (scenes only - the command says so on stderr when it mapped
  sources). An invalid collection exits 2; an unwritable `--out` path exits 1.
  Tests: `rivulet-core/tests/obs_import.rs` and `rivulet-cli/src/import.rs`.
  Spec: [`docs/scene-management.md#migrating-an-obs-collection`](docs/scene-management.md#migrating-an-obs-collection).
- test(core): **the multi-track recording test stops a transport-stream session
  only once audio payload is actually in the file**
  ([#438](https://github.com/thoser666/Rivulet/issues/438)). It stopped after a
  fixed 12 frames plus 100 ms, which on a loaded macOS runner can land before
  the AAC encoder produced its first buffer — and `mpegtsmux` had already listed
  both audio tracks in the PMT, so the recording handed an empty track to the
  remux, the MP4 folded it away and the discoverer reported "0 audio streams".
  `container::scan_mpegts_payload_bytes` now counts the bytes each PMT kind
  carries and how many of the named audio tracks delivered any (a PMT entry
  proves a stream was declared, not delivered), the test keeps recording until
  every named audio track and the video stream carry payload, and its failure
  message names the leg that lost the track along with the payload bytes and
  the delivered/total track count it saw.
- fix(gui): **the Windows graphics-capture fallback delivers packed frames.**
  The GUI's own `GraphicsCaptureApiHandler` read every WGC frame through
  `as_raw_buffer()`, which keeps the compositor's row alignment padding, so a
  window whose width is not a multiple of that alignment arrived skewed: the
  padding bytes were treated as the next row's pixels and the image sheared
  progressively. It now copies through a scratch `Vec` and
  `as_nopadding_buffer()`, the same path the core `MetalWgcBackend` already used
  (F-M8-004).
- feat(cli): **`rivulet stream` publishes to an RTMP/RTMPS ingest** (F-M7-002,
  [#289](https://github.com/thoser666/Rivulet/issues/289)). The follow-up the M7
  non-goal deferred: `rivulet stream --config
  streaming.toml` ships as binary *and* library (`rivulet_cli::stream`,
  `StreamJob`) with the contract `rivulet record` established — one JSON status
  event per line on stdout (`started`, `progress`, `stopped`), human diagnostics
  on stderr, the documented exit codes, and a graceful SIGINT/SIGTERM stop.
  `--dry-run` probes the ingest and prints the plan without publishing; the
  bounded pre-flight TCP connect turns a broken endpoint into a `config`
  (`Rejected`) or `output` (`Unavailable`) failure instead of a mid-stream
  surprise. Twitch/YouTube/Kick presets supply their own TLS ingest, `custom`
  takes `ingest_url`. The stream key never reaches stdout or stderr: the
  `started` event, the dry-run plan and a `failed` event carry the masked
  `fi••••` form, and the ingest URL is reduced to scheme + authority so a
  custom/Kick URL embedding the key in its path cannot leak it (the `failed`
  object gains an optional `stream_config` for this, mutually exclusive with
  `config`). `rivulet-cli/tests/stream_live.rs` publishes video and audio to a
  loopback RTMP server end to end, and `cli_stream_surface_is_pinned` pins the
  subcommand, its events and the docs.
- feat(core): **`PipeWireBackend` and `MetalWgcBackend` capture real frames
  instead of answering `BackendUnavailable`** (F-M8-004, [#343]). The two
  backends were stubs by construction while `XCapBackend` was the only source of
  frames. `PipeWireBackend` now drives an xdg-desktop-portal screencast session
  and reads the compositor's PipeWire stream on Linux/Wayland — the portal
  implementation moved into `rivulet_core::pipewire_capture` so the backend that
  lives in the same crate can reach it, and `rivulet_capture::pipewire_portal`
  re-exports it unchanged — and `MetalWgcBackend` starts a Windows Graphics
  Capture session on the `HWND` a `GameWindow` carries and delivers packed BGRA
  frames on Windows. On the backend's own platform a refusal is now the typed
  `CaptureFailed`; `BackendUnavailable` is reserved for the other platforms, so an
  embedder can tell "not available here" from "the attempt failed".
  `GameCaptureHandle` gained a teardown hook so both engines stop with the
  handle, and the macOS/Metal half stays open on the tracking issue.
- docs(core): **the `missing_docs` lint on `rivulet-core` is a real crate
  attribute instead of a doc-comment example.** `lib.rs` carried
  `//! #![warn(missing_docs)]` — a documentation line that enables no lint —
  so `docs/api-overview.md` reported "not active" on every build while M8
  advertised a documented public API. The attribute is real now, and every
  public item of `lib.rs` and its 74 modules is documented: `stream` (122 items,
  measured 2026-11-09) was the last module behind a counted
  `#[allow(missing_docs)]`, so that allow-list is empty and a new undocumented
  item fails the build instead of hiding behind an attribute. `ci_pinning` pins
  the attribute, the exact allow-list and the `api-overview.md` state, so the
  list can only shrink deliberately. `reconnect` (38 public items), `source`
  (56, the largest module off the list so far), `scene` (17),
  `text_source` (15), `webcam_source` (7), `media_source` (2) and
  `browser_source` (30), `audio_source` (19), `render` (10), `transition` (19),
  `preset` (6), `recording_config` (1), `camera` (14), `output` (13),
  `presence` (10), `telemetry` (12), `benchmark` (8), `alerts` (2),
  `scene_snapshot` (16), `replay` (13), `container` (1),
  `alerts_eventsub` (5), `youtube_chat` (2), `midi` (5), `global_hotkey` (7),
  `file_management` (2), `discord` (2), `capture_channel` (13), `srt` (18) and
  `plugin_runtime` (5), `vulkan_hook` (30), `encoder` (36) and `test_helpers`
  (29), `virtual_camera` (29), `chat` (11), `cloud` (6), `game_detection` (5),
  `alerts_ingest` (9), `opengl_hook` (1), `stream_info` (10), `stream_runtime`
  (20) and `stream` (122) are documented and enforced by the attribute again
  (all 74 modules documented, no items left; the running total equals the sum of
  the counted allow lines, after the 12-item overcount the earlier totals carried
  was retired).
- docs(m2): **the path from a scene to the recorded and streamed picture is now
  a tutorial instead of a reference section.** Live scene composition shipped in
  #387, but the only walkthrough was three steps inside the user guide: how to
  add a source to a scene, what the composition toggle does to the recording
  resolution, and why a scene layer is not the same thing as the recording
  source were never connected. `docs/scene-to-stream-tutorial.md` walks it end to
  end — scene, source, layout, the "send the active scene to recording and
  stream" toggle, a test recording, scene switching and Studio Mode `Take` live,
  what is still a layout tile (#217), and the usual mistakes (black picture,
  "only" 1080p, locked layers). The scene tutorial, user guide and README link
  to it, and a `ci_pinning` guard fails if the tutorial, its required topics or
  those links disappear.
- docs(m7): **the reproducible-build table now carries a measured result
  instead of a `seed` placeholder.** `docs/release-platforms.md` promised that
  no channel would be called bit-reproducible before a real release run
  measured it. `v0.65.0-alpha.323` is that run: both rebuilds on all three
  platforms produced identical payload bytes (2/2 files on Linux, 3/3 on
  Windows, 2/2 on macOS), so the `alpha` row reads `reproducible` and cites the
  run. The rebuild job stages payload only, so its `0 container file(s)` means
  it did not prove container drift, not that containers are byte-identical.
- feat(m2): **the active scene now reaches recording and streaming instead of
  stopping at the Scenes tab.** Scenes could be built, switched and exported as
  a PNG, but the encoder only ever saw the raw capture: a scene with a camera
  PiP, a browser overlay and transforms had no effect on what viewers got, and
  the Record and Stream views showed a picture unrelated to the scene dock. The
  new `rivulet-core::live_compositor` composes the active scene into every frame
  that enters `process_raw_frame`, so recording and streaming share one
  composition and the Record preview shows it as well. Output is the scene
  canvas (1920x1080) while the toggle is on — a persisted, default-on option in
  the Scenes and Live views — and a scene without a visual layer (including an
  audio-only scene) falls back to the raw capture frame instead of a black
  canvas. Screen, game, webcam and
  browser layers carry real pixels; the other kinds keep their layout tile until
  their renderers exist (#217). Because this path runs per frame, the snapshot
  rasterizer gained an axis-aligned fast path that samples one source index per
  column and copies opaque rows instead of running the rotation math per pixel.
- fix(m7): **the Linux alpha build no longer fails when the reproducible-build
  recipe exports `SOURCE_DATE_EPOCH`.** `packaging/linux/build-appimage.sh`
  runs `appimagetool`, which passes `-mkfs-time 0` to `mksquashfs`
  unconditionally, and `mksquashfs` refuses to take a timestamp from the
  environment and from the command line at once — the first alpha release after
  the reproducibility work built Windows and macOS fine and died on Linux with
  `FATAL ERROR: SOURCE_DATE_EPOCH and command line options can't be used at the
  same time`. The AppImage is a container, not part of the gated payload, so the
  builder now unsets the variable for that one call and keeps the timestamps
  `appimagetool` already sets. A `ci_pinning` guard keeps the unset in place.
- feat(m7): **release builds are now proven bit-reproducible by a second,
  independent rebuild instead of being described as such.** Every release built
  its artifacts exactly once: `SHA256SUMS` (issue #190) proves the files a user
  downloads are the files CI uploaded, but nothing proved that a fresh build of
  the same commit produces the same bytes. `.github/workflows/reproducible-build.yml`
  now builds the release ref twice per platform on two separate runners, stages
  both payloads with the same script the release uses, and compares fingerprints.
  A differing **payload** byte fails the job and names the file; container drift
  (ZIP, MSI, AppImage, DMG, `.asc`) and metadata drift (`LICENSE`,
  `SHA256SUMS`) is reported as documented, never gated; a pair that cannot be
  compared (different target, rustc, Cargo, GStreamer version, commit,
  `SOURCE_DATE_EPOCH`, remap destination or linker arguments) is `not
  comparable` rather than a pass. The normalized inputs live in one script
  (`scripts/release-build-env.sh`) that the release build consumes as well —
  `--remap-path-prefix` for the checkout and Cargo home, `SOURCE_DATE_EPOCH`
  from the commit timestamp, and on Windows `/Brepro /DEBUG:NONE` — because
  measuring a different recipe than the one that ships would prove nothing. The
  job runs per release in parallel to publishing (it does not gate it) and still
  fails the workflow run; `docs/release-platforms.md` reports the measured
  result per channel instead of a static claim. Measured while building it: two
  Windows builds of the same source three seconds apart differ in the PE
  timestamp and a synthetic PDB signature, and `/Brepro` alone is not enough —
  with `/DEBUG:NONE` they are identical.
- fix(m7): **the Windows version resource is generated instead of harvested from
  a `HashMap`, removing the last nondeterministic build step.** With
  `/Brepro /DEBUG:NONE` in place, two relinks of a crate that embeds its icon
  through `winres::WindowsResource::new()` + `set_icon` still differed in 115
  bytes, and the diff was the `StringFileInfo` entry order: winres keeps the
  version strings in a `HashMap` and writes them in iteration order, which is
  randomized per process. `rivulet-gui/build.rs` now writes the `.rc` itself in a
  fixed order (same numeric fields, same four strings, same icon id) and hands it
  to `set_resource_file`; three consecutive relinks are byte-identical, and the
  icon, `ProductName` and version still show in Explorer exactly as before. A
  `ci_pinning` guard fails if `set_icon` comes back.
- fix(m9): **the startup allowance absorbs measured shared-runner noise instead
  of failing healthy builds.** With the `ci-linux` baseline committed, the next
  run reported startup 1144 ms against a 411 ms baseline — a 2.8x spread on the
  same workload and runner image with no code change — and passed with only 8 %
  of headroom under the old `+500 ms` floor. The floor is now `+1500 ms`, which
  is where a startup difference stops being scheduling on a shared runner, while
  the 3x factor still trips on a real blow-up (a synchronous plugin scan, a
  network wait). The self-test pins the actual observation: 411 → 1144 ms must
  pass, 2000 ms must fail.
- ci(m9): **the `ci-linux` resource baseline is measured now, not a seed.**
  The seed recorded no numbers, so every run was `blocked` and nothing gated.
  `scripts/resource-metrics-baseline/ci-linux.json` now carries the numbers from
  the first green Resource Metrics run on `ubuntu-latest` (release build, 60 s
  idle, 60 frames of the 720p workload): startup ≈411 ms, p99 frame time
  ≈84 ms, and genuinely `0.0` idle CPU / RSS slope / memory growth — an idle
  recorder does nothing, which is why the absolute targets (2 % CPU, 4 MiB/min,
  64 MiB growth) are the real bound and the report's `sampler` evidence is what
  keeps that zero honest. From now on a change that makes steady-state
  footprint or frame cost worse fails the required `CI` check with the metric,
  baseline, delta and allowance in the log.
- fix(m9): **the resource report proves the sampler read the measured process,
  and refuses a launcher.** An idle recorder genuinely uses ~0 % CPU and a flat
  RSS, so a sampler that silently stopped reading produces a table of `0.0`s
  that satisfies every budget — the run looks exceptionally healthy because
  nothing was measured. Every report now carries a `sampler` object (backend,
  sample count, CPU seconds, RSS range) and the harness aborts when that
  evidence is impossible: zero resident memory, no CPU time across a run that
  initialised the engine and rendered frames, or frames rendered with no sampled
  CPU during the preview. The schema gate requires the object on a measured
  report, so a hand-written report cannot skip it either. `--binary` must be the
  executable, not a wrapper: a launcher's child is a different pid, and
  measuring the shell reports a process that stays idle while the renderer
  works (`.cmd`, `.bat`, `.sh`, `.py`, `.ps1`, `.pl` are refused with that
  reason). Verified end-to-end against a compiled stand-in binary that burns
  19 % CPU and grows 19 MiB/min while idle: the report shows those numbers,
  fails the schema gate, and a calibrated second run passes; pointing the
  harness at the same stand-in's `.cmd` wrapper had reported 0.000 % and a flat
  10.75 MiB.
- feat(gui,m9): **a live workspace shows the picture, the scene switcher, the
  mixer and both session toggles on one page, so a running show stops hopping
  between tabs.** Recording and streaming lived in tabs separate from the scenes
  they send, and neither showed what was on air: checking the picture during a
  broadcast meant leaving the Stream tab, and switching scenes meant leaving it
  again. The new `Live` view (first in the sidebar, and the view the app opens
  on) composes the widgets the detail tabs already own — the encoder preview at
  full width, the scene dock with multi-select and search, the inline mixer, and
  a bar with record start/stop, stream start/stop and Studio `Take` — instead of
  growing a second code path for any of them. `Take` and the stream gate moved
  into `take_studio_preview` and `stream_configured`, so a Take resolves the same
  transition (folder default, collection default, reduced motion) wherever it is
  clicked, and the dock's keys (`Ctrl`/`Cmd+A`, `Esc`, `Delete`, `Ctrl`/`Cmd+F`)
  now follow `AppView::hosts_scene_dock` instead of one hard-coded tab.
- feat(gui,core,m9): **the scene dock selects several scenes and moves, colours,
  retypes or deletes them in one step — or refuses the batch whole**
  ([#366](https://github.com/thoser666/Rivulet/issues/366)). Re-organising a
  40-scene collection meant 40 drags and 40 undo steps, and there was no way to
  put one colour on a set of scenes at all. `rivulet_core::scene_dock::SceneSelection`
  holds the ordered IDs plus the anchor a shift-click extends from, so click,
  toggle and range selection, `Ctrl`/`Cmd+A`, `Esc`, `Delete` and the filter
  rules are testable without a window. A drag that starts on a selected row
  moves the whole selection, and the move is **atomic**: every member is
  validated before anything changes, so a scene that would land in its own
  subtree refuses the drop, leaves the collection untouched and is named in the
  status line — a partially applied move that looks like it worked is the
  failure mode this avoids. `SceneManager::set_parent_many`, `set_color_many`,
  `set_kind_many` and `remove_many` record one snapshot for the batch, so a
  group action is exactly one undo step; bulk delete keeps the child-lifting
  rule of a single delete and asks for confirmation with the count. Filtering is
  sticky by design: hidden selected scenes stay selected, are counted in the
  status line and stay in bulk actions, while `Ctrl`/`Cmd+A` selects only what is
  visible. Selected rows get a tick and a bold name beside the *Active*/*Live*
  badges, so selection, active scene and program scene are never distinguished
  by colour alone. Inside the Scenes view a non-empty selection owns `Delete`, so
  the key cannot also delete a source in the active scene.
  `rivulet-core/tests/scene_selection.rs` pins the range rules over a folded
  tree, the sticky filter, the atomic refusal, one-step colour/kind/delete and
  the prune of a removed folder's transition.
- feat(gui,core,m9): **a folder can carry its own transition, so a show stops
  sharing one duration between a game cut and an intro fade**
  ([#368](https://github.com/thoser666/Rivulet/issues/368)). Switching used the
  single global transition for every scene, so a production that cuts between
  game scenes and fades through the BRB screen had to change the global setting
  between switches during a live show. The folder row's `…` menu now sets a
  default transition for everything inside it, with the same kind/duration
  controls as the collection setting and an "inherits" state while nothing is
  set. The value does **not** become a field on `Scene` — that struct is public
  and constructible literally, so a new field would be a breaking change under
  [`docs/api-migration.md`](docs/api-migration.md) — it lives in the collection
  as `folder_transitions` on `SceneManager`, keyed by the folder's ID, exported
  with the collection and `#[serde(default)]`, and omitted from the JSON while
  nothing is configured, so an untouched collection exports exactly as before.
  `SceneManager::resolve_transition` states the order once: the nearest
  ancestor folder with a default, else the collection default, else the app
  default; the walk is step-bounded, so a hand-edited parent cycle falls back
  instead of hanging the switch. Setting or clearing a default is undoable like
  `set_color`, deleting a folder prunes its entry (undo restores both), and
  folding one does not touch it. Studio mode honours the same resolution: a
  `Take` plays the preview scene's folder default, a `Cut` completes at the
  instant it starts instead of showing a half-faded frame, and a `Fade` uses the
  folder's duration rather than the global one — while reduced motion still
  degrades the runtime transition without changing what the collection stores.
  `rivulet-core/tests/folder_transition.rs` pins the resolution order
  (including a nested folder where only the outer one is set), undo/redo,
  prune-on-delete, the fold-only case, the export/import round trip, a
  collection written before the feature, and the cycle fallback.
- feat(m9): **the resource-efficiency targets are measured by CI now, not by a
  fixture.** `scripts/resource-efficiency-check.py` validated a JSON file whose
  `cpu_delta_percent` and `memory_growth_mb` were `0.0` — it proved the
  validator worked and nothing about the application. Issue #363 closes that:
  `rivulet metrics` (new CLI subcommand) drives the real engine bootstrap, a
  real 60-second idle window, the real headless render path (a committed 720p
  composition, so per-frame cost is a real number rather than a 64x48 fixture's
  scheduling noise) and an optional
  real recording session, marking each phase with `phase_start`/`phase_end`
  events; `scripts/resource-metrics.py` consumes those markers and samples the
  process **from outside** (CPU time, RSS, thread count per platform), so the
  footprint numbers do not come from the process being measured. The new CI job
  measures a **release** build -- a debug binary's render path is orders of
  magnitude slower, and a baseline taken from one would be the wrong reference
  for every later run (`--write-baseline` refuses a debug binary unless
  explicitly allowed). It
  gates idle CPU (2 % target), RSS slope, memory growth, startup and headless
  p99 frame time against a committed per-profile baseline, names the metric,
  baseline and delta on a regression, and records the synthetic capture-on/off
  CPU A/B. Frame percentiles are nearest-rank over the measured frames, so a
  reported p50/p95/p99 is always a frame that was really rendered rather than
  an interpolation between two. Where a shared runner cannot measure something — GPU utilisation,
  battery/thermal — the report says `n/a`/`blocked` with the reason instead of
  inventing a pass, and a profile without a measured baseline does not gate
  until the baseline is committed deliberately with `--write-baseline`. Both
  scripts grew `--self-test` policy tests (too-high idle CPU, growing RSS slope,
  startup regression, a `blocked` record without a reason each fail), the
  validator accepts the new optional fields without invalidating older reports,
  and `docs/resource-efficiency-goal.md` now states what is automated and what
  stays hardware evidence. Ships with `ci_pinning` guards, a CI job and the
  README M9 checkbox.
- docs(m9): **the three scene-management gaps are issues with scope, not
  footnotes in a tutorial.** Multi-select and bulk move
  ([#366](https://github.com/thoser666/Rivulet/issues/366)), the OBS
  collection importer ([#367](https://github.com/thoser666/Rivulet/issues/367))
  and per-folder default transitions
  ([#368](https://github.com/thoser666/Rivulet/issues/368)) are now listed in
  the README M9 checklist and linked from the tutorial's "Was (noch) nicht
  geht", the M9 quality gate and the spec. Two design decisions are written
  down rather than discovered later: a multi-selection move is **atomic** (any
  refused scene refuses the whole drop, with the offending scene named), and
  the per-folder transition does **not** become a `Scene` field, because that
  is a breaking change under the migration policy -- it lives in the collection
  settings keyed by folder ID, so older collections still load.
- docs(m9): **the modern-architecture milestone has workstream issues, not five
  unchecked bullets.** [#360](https://github.com/thoser666/Rivulet/issues/360)
  (WebGPU renderer), [#361](https://github.com/thoser666/Rivulet/issues/361)
  (compute filters), [#362](https://github.com/thoser666/Rivulet/issues/362)
  (zero-copy capture), [#363](https://github.com/thoser666/Rivulet/issues/363)
  (resource metrics) and [#364](https://github.com/thoser666/Rivulet/issues/364)
  (egui foundation) each carry scope, out-of-scope, acceptance criteria and an
  estimate, and are linked from the README M9 section and from the M9 quality
  gate with the criterion each one feeds. Dependencies are named rather than
  implied: the compute filters need the renderer's pass graph, and the
  zero-copy paths need both the renderer's device and the real PipeWire/Metal
  backends from [#343](https://github.com/thoser666/Rivulet/issues/343). Scene
  management stays delivered by #319/#350/#351 and is not duplicated.
- docs(guide,m9): **scene management is documented for users, not only for the
  model.** The spec in `docs/scene-management.md` explains the invariants;
  nothing walked a user through building a folder, marking a scene, separating
  components and finding a scene in a large collection. `docs/scene-management-tutorial.md`
  is that walkthrough: creating scenes, turning a scene into a folder by
  dropping another scene onto it (there is deliberately no separate folder
  type), collapsing per collection, the named colour palette, the
  primary/component toggle, drag & drop onto a folder / between folders / back
  to the top level including the visible refusal, the search box with
  anywhere-vs-prefix, colour and component filters, and the `Ctrl/Cmd+F`,
  `Esc`, `Enter` keys. It also states what does not exist yet (multi-select,
  the OBS importer) instead of implying it. The spec's two stale "follows as
  package D" sentences and the README M9 bullet now say delivered; the
  README checkbox is checked and the user guide links the tutorial from
  *Szenen und Quellen*.
- feat(gui,core,m9): **the scene dock gets a search box and filters**
  ([#351](https://github.com/thoser666/Rivulet/issues/351), package D of
  [#319](https://github.com/thoser666/Rivulet/issues/319)). Scrolling was the
  slowest part of switching once a collection grew past a handful of scenes,
  and a streamer with a dozen folders had to remember which folder a scene was
  in. The dock now filters as the user types: `Match anywhere` (substring) or
  `Starts with`, with the chosen mode persisted next to the fold state. A match
  reveals itself inside a folded folder, and a matched folder opens with its
  subtree, but the expansion is **transient** — the persisted
  `SceneDock::collapsed` set is never written by a search, so clearing the query
  restores exactly the fold state the user had instead of leaving the dock
  unfolded. Folding, folding state and the tree rules stay in
  `rivulet_core::scene_dock`, which keeps the filtering (`dock_rows_filtered`,
  `first_match`) window-free and unit-tested; the GUI only draws the box and
  forwards Esc (clear), Enter (switch to the first match in depth-first order,
  skipping hidden components) and `Ctrl/Cmd+F` (focus). Component scenes can be
  hidden independently of the query, the colour-label filter narrows the list,
  and an active filter that matches nothing says so in both locales
  (`scenes_search_no_matches`) instead of showing an empty dock.
  `docs/scene-management.md` documents the rules and marks package D as done.

- ci(workflows): **the OpenSSF Scorecard workflow keeps its token scopes on the
  `scorecard` job, clearing code-scanning alert #92 (`TokenPermissionsID`,
  high) that turned the required `Security` check red on `develop`.** The
  workflow default repeated `security-events: write` and `id-token: write` at
  the top level although the job already declared both; job-level permissions
  replace the default, so the top-level copies granted nothing and only made
  Scorecard score the workflow 0. The default is now `contents: read`, the
  upload and OIDC publication keep their job scopes, and the ci_pinning guard
  `scorecard_workflow_is_wired_for_sarif_and_provenance` fails if either side
  drifts back.

- fix(security): **the plugin host moves to `wasmtime`/`wasmtime-wasi` 49.0.5,
  clearing the four advisories that turned `Cargo Audit` red on every commit
  since 2026-10-30** (`RUSTSEC-2026-0420`, `-0422`, `-0423`, `-0424`). The
  advisories describe the 49.0.4 the lockfile carried: `-0422` is a missing
  type check for `i31`/`nullref` arguments that can panic, `-0423` a
  cross-engine type confusion with host-created struct types that carry
  supertypes, `-0424` unchecked memory use when transferring borrowed
  resources between components, and `-0420` a `wasmtime-wasi` wasip3 UDP
  `send` that can reach an address only allowed for receiving. The patched
  bands are 49.0.5 and 50.0.1; staying on the 49 line keeps this a patch
  update with no plugin ABI change, and the plugin sandbox keeps the feature
  set it had (`default-features = false` without `cache`, see
  [`docs/security.md`](docs/security.md)), so the zstd advisories stay gone.
  `Cargo.lock`, `fuzz/Cargo.lock` and the Flatpak offline crate pin
  (regenerated with `packaging/flatpak/generate-cargo-sources.sh`) move
  together; `cargo audit` reports no vulnerabilities and the advisory is not
  silenced with an ignore entry.

- feat(gui,core,m9): **the scene list is now a scene dock: indented folders
  that fold per collection, colour labels, drag & drop re-parenting and a
  separate component group** ([#350](https://github.com/thoser666/Rivulet/issues/350),
  package C of [#319](https://github.com/thoser666/Rivulet/issues/319)). The
  old view iterated `ordered_scenes()` into one flat list, so folders, colour
  labels and the primary/component distinction existed only in the model. The
  dock renders the hierarchy the model already guarantees: the rules live in
  the new `rivulet_core::scene_dock` module — free of a window and unit-tested —
  and `rivulet-gui/src/app.rs` only draws them. `dock_rows()` turns the
  depth-first order into indented rows and computes depth defensively, so a
  hand-edited collection with a dangling parent or a cycle still renders every
  scene exactly once; `SceneDock` keeps the fold state **per collection** and
  travels in the persisted app settings, because folding must neither dirty
  the collection nor create an undo step. The scene on air and the preview
  scene (studio mode, #294) are kept reachable even when their folder is
  folded, so a collapsed dock still shows what is live. Colour labels are a
  named palette (`SceneColorLabel`) written through `set_color`, drawn as a
  swatch next to the name, and every entry is legible as a graphical indicator
  on both theme backgrounds (WCAG AA 3:1, tested); the neutral default is drawn
  as an outline, and a colour is never the only signal — the label name is in
  the tooltip and in the picker. Drag & drop moves a scene into a folder, out
  of one, and between them through `apply_drop`, which validates with
  `can_drop` first: a refused move (self-parent, unknown target, or a parent
  inside the dropped scene's own subtree) is painted red while dragging and
  explained in the status line on release, and leaves both the tree and the
  undo history untouched. Components are switched through `set_kind` and
  rendered in their own dimmed group, together with everything below them, so
  they stay switchable without inflating the live list. 25 new strings exist in
  English and German; `rivulet-core/tests/scene_dock.rs` covers the tree,
  folding, broken input, the drop rules and the palette contrast, and the GUI's
  `draw_scene_dock` wiring plus the collapse-state round-trip through
  `eframe` storage are pinned by
  `rivulet-gui/tests/ui_smoke.rs` and `rivulet-gui/src/app.rs`.

- ci(workflows): **a push to a pull-request branch no longer starts the same
  checks a second time.** #346 restricted `ci.yml`, but `Signing E2E` still
  paired an all-branch `push` trigger with `pull_request`, so every branch push
  ran the three signing smoke tests twice (`gh run list` shows the
  `push`/`pull_request` pair for each commit). That trigger now covers only
  `develop`, `master` and `release/**` — the refs that never get a
  `pull_request` run. `Signing E2E`, `Security`, `OpenSSF Scorecard`,
  `Ruleset Guard`, `Flatpak Build` and `Wiki translations` also got the
  concurrency half: runs are grouped by ref and a push to the same
  pull-request branch cancels the superseded run instead of queueing a second
  one, while pushes to `develop`, scheduled runs and manual dispatches are
  never cancelled. The scheduled and manual-only workflows that could stack
  runs got the serializing form (`cancel-in-progress: false`): `nightly`,
  `fuzz-deep` and `obs-upstream` run one at a time, and `distribution-readiness`
  is grouped per channel so a manual check for one channel neither queues
  behind nor cancels the weekly GitHub-channel validation.
  `rivulet-core/tests/ci_triggers.rs` guards both pull-request rules, so a new
  workflow cannot reintroduce the duplicate or forget the group.

- feat(core,m8): **a public name now has a written path out of the API instead
  of disappearing in a minor bump** ([#344](https://github.com/thoser666/Rivulet/issues/344),
  F-M8-005). M8 required an explicit deprecation, migration and compatibility
  policy; the contract, the generated surface and the API pinning existed, but
  nothing said how an item is retired, for how long it is announced, or where a
  consumer reads what replaced it. [`docs/api-migration.md`](docs/api-migration.md)
  is that document: pre-1.0 Cargo may break on a minor bump, but no public name
  is removed inside a `0.x` minor line and every removal is announced for **at
  least one minor release**; a deprecation carries `#[deprecated(since, note)]`
  with the replacement named by path, a changelog entry, a *Scheduled removals*
  row and a test for the replacement; a removal needs an *Applied migrations*
  row with a replacement and a migration note before it merges, and lists what
  counts as a removal — signature changes, dropped variants or fields, a field
  added to a constructible public struct, and a changed answer with an unchanged
  type. Three new guards in `rivulet-core/tests/api_stability.rs` enforce it: the
  crate-root surface of the last released line
  (`rivulet-core/tests/api_surface_baseline.txt`, 324 names) is compared with
  the generated `docs/api-overview.md` table and every missing name must have a
  migration row; every `#[deprecated]` in `rivulet-core/src` must carry `since`
  and a non-empty `note`; and the policy must stay linked from the contract and
  the overview. `python scripts/generate-api-overview.py --write-baseline`
  refreshes the baseline and refuses to drop a name the policy does not
  document, so silencing the guard takes a deliberate edit. Documented in
  `docs/m8-api-contract.md` (contract summary), `docs/api-overview.md` (how the
  surface shrinks) and the M8 report, where F-M8-005 moves to **closed**.

- fix(core,m8): **`RecordingJob::stop()` could report `0` bytes for a file it
  had just written correctly.** The report was snapshotted at the *start* of
  the teardown, before `EOS` reached the muxer, so it described a file that did
  not exist yet: a muxer holds output back until every pad has prerolled and
  appends the index (the MP4 `moov`) at end-of-stream. The downstream consumer
  smoke test caught it on `develop` — its `audio+video` session reported `0`
  bytes while a green run of the same code reported 263 KB — and the same
  snapshot could understate a video-only session too. The counters are now read
  after the sink drained, and for a file session `bytes_written` is the
  finalized file's length, because the sink-pad probe counts every *delivered*
  buffer and therefore also the muxer's in-place header rewrite (it overstated
  the file by 16 bytes). `elapsed` is still taken at the `stop()` call, since
  it times the session rather than the teardown. Pinned by
  `rivulet-core/tests/recording_job.rs`
  (`the_report_counts_every_byte_the_sink_wrote_once_the_file_is_finalized`,
  which ran the fix red against the old code) and by the smoke test's consumer,
  which now asserts the report's byte count *equals* the file length instead of
  merely being non-zero; documented on `SessionReport::bytes_written`.

- feat(core,m9): **scene management gains the model the folder/search work
  needs — folders that cannot be made cyclic, component scenes, and legacy
  collections that still load** ([#319](https://github.com/thoser666/Rivulet/issues/319),
  packages A and B). A scene now carries a `kind`: `Primary` (the
  live-switching list) or `Component` (a reusable intro/BRB/panel layout that
  stays switchable and exportable but stays out of the default picker);
  `#[serde(default)]` means every collection exported before this change loads
  unchanged as all-primary, so no existing user is stranded by an added field.
  Hierarchy changes go through `set_parent`/`set_color`/`set_kind` instead of
  writing `Scene` fields directly, and `set_parent` refuses a scene as its own
  parent and a parent inside the moved scene's own subtree with a typed
  `SceneHierarchyError` — the mutation is validated before the undo snapshot,
  so a refused move leaves both the tree and the history untouched. Deleting a
  folder now lifts its children to the folder's own parent instead of leaving
  them with a parent that no longer exists, `duplicate_scene` keeps the source's
  folder and kind instead of ejecting the copy to the top level, and
  `ordered_scenes()` keeps a visited set so a dangling parent counts as a root
  and a hand-edited cyclic collection cannot hang the traversal or drop a
  scene. The spec — including the OBS group mapping and the split into the
  scene-dock (C) and search (D) packages — is
  [`docs/scene-management.md`](docs/scene-management.md), linked from the M9
  section of the README and the M9 quality gate; 15 hardware-free regression
  tests live in `rivulet-core/tests/scene.rs`.

- ci(concurrency): **a branch push no longer runs the CI matrix twice.** Every
  push to a branch with an open pull request started this workflow twice — once
  for `push` (branches: `**`) and once for `pull_request` — and both ran the
  full 19-job matrix. The duplicate was not just wasted compute: in #341 a hung
  `apt-get install` in one of the two runs held the required `CI` check pending
  for two hours although the very same job had already passed in the other run.
  `push` CI now runs only for refs that never get a `pull_request` run
  (`develop`, `master`, `release/**`) plus `v*` tags, so a PR branch builds
  exactly once — cancelling the duplicate instead was rejected because a
  cancelled run reports its aggregate `CI` job as *failed*, which would block
  the very merge it was meant to unblock. A ref-keyed `concurrency` group
  additionally cancels runs that a newer run for the same ref has already
  replaced (rapid pushes, or a fix pushed while the previous commit builds),
  never the head of a pull request or of `develop`. Tag runs are never
  cancelled, so the beta/rc/stable release path still finishes once it starts —
  the same rule `release.yml`, `weekly-promotion.yml` and `pat-expiry-guard.yml`
  follow; a superseded `develop` run only defers an alpha release to the newer
  run, which covers both commits.

- fix(core,m8): **`detect_encoder_availability()` claimed every encoder was
  available, on every machine — the second public answer to "can this machine
  encode?" contradicted the first one.** `detect_available_encoders_with_info(codec)`
  probes the real GStreamer element factories and carries a `why_not` per
  candidate; the older per-encoder helper ignored its argument and returned
  `RecordingConfigDetect::Available` unconditionally, so a consumer without
  NVENC still got a `true`. Availability is a property of an *(encoder, codec)*
  pair and the old signature has no codec, so it cannot be repaired in place:
  it is now `#[deprecated]`, stays callable and re-exported for the `0.65`
  line, and delegates to the new
  `detect_encoder_availability_for_codec(encoder, codec)` with H.264 — the
  codec it silently assumed all along. The new helper reads the same probe, so
  both surfaces agree and a refusal carries the probe's structured `why_not`.
  `rivulet-core/tests/recording_config.rs` pins the agreement for every
  (encoder, codec) pair plus a hardware-independent source guard (the
  deprecated helper must delegate, never return a constant, and its note must
  name the replacement), and the previous test that asserted "every backend is
  available" is gone — it was asserting the bug. Documented in
  `docs/feature-detection.md` (single source of truth, migration example) and
  `docs/m8-api-contract.md` (the first written deprecation); closes F-M8-006
  (#345).

- fix(deps): **the RustSec `zstd` family is removed instead of ignored —
  `Cargo Audit`, `Cargo Deny` and therefore the required `Security` check
  failed on every new commit.** `RUSTSEC-2026-0391` (`zstd >= 0.14.3`),
  `RUSTSEC-2026-0398` and `RUSTSEC-2026-0403` (`zstd-safe >= 8.2.0`) and
  `RUSTSEC-2026-0410` (`zstd-sys >= 2.1.2`) covered the locked `zstd 0.13.3`,
  which arrived only through `wasmtime-internal-cache`. That crate pins
  `zstd = "^0.13.0"` in every published release (49.0.0 through 50.0.0), so no
  `cargo update` can reach a fixed `zstd`. The plugin sandbox never uses
  wasmtime's on-disk module cache, so the root manifest now declares `wasmtime`
  with `default-features = false` and wasmtime 49's default feature set minus
  `cache`; every other default feature stays enabled, so plugin behaviour is
  unchanged. `Cargo.lock` and `fuzz/Cargo.lock` both drop
  `wasmtime-internal-cache`, `zstd`, `zstd-safe`, `zstd-sys`,
  `directories-next`, `dirs-sys-next` and `redox_users`, and the Flatpak
  offline crate pin (`packaging/flatpak/cargo/cargo-sources.json`) is
  regenerated with the pinned generator so the vendored build cannot keep
  shipping them. Documented in
  `docs/security.md`, guarded by
  `wasmtime_cache_feature_stays_disabled_so_the_zstd_advisories_stay_gone`.

- feat(exit-evidence): M8 closes on external evidence (#297) — the
  downstream-consumer smoke test is now a crate of its own (`downstream-smoke/`),
  so `scripts/run-downstream-smoke.sh` builds and runs it against the unpacked
  `cargo package` artifact — the file set `cargo publish` would upload — instead
  of against the working tree; CI runs it on Linux in the Build & Test job with
  `RIVULET_DOWNSTREAM_REQUIRE_AUDIO=1`. That closes F-M8-001.
  `cargo doc -p rivulet-core --no-deps` now runs with `RUSTDOCFLAGS=-D warnings`
  in the Lints job and is at zero warnings (22 broken intra-doc links fixed:
  unresolved `AlertEvent`/`AlertKind` paths, links to `docs/*.md` files,
  private-item links, redundant explicit targets, a bare URL and `<name>` read
  as an HTML tag), closing F-M8-002. `docs/api-overview.md` is generated from
  `rivulet-core/src/lib.rs` by `scripts/generate-api-overview.py` (self-tested
  and `--check`ed in CI) and lists every `pub mod`, every crate-root re-export
  and every module whose own documentation calls it experimental.
  `ci_pinning` now holds README, quality gate and completion report together
  (`m8_closeout_statements_match_across_readme_gate_and_report`) and pins the
  exit evidence to its artifacts (`m8_exit_evidence_is_wired_into_ci_and_docs`).
  The remaining gaps stay tracked instead of being absorbed into the close-out:
  F-M8-003 (#342, `missing_docs` never activated), F-M8-004 (#343,
  PipeWire/Metal-WGC stubs), F-M8-005 (#344, no written deprecation policy) and
  F-M8-006 (#345, stale `detect_encoder_availability`).
- docs(m8): the roadmap section, the quality gate and the completion report now
  record M8 as delivered, with each gate criterion carrying its own verdict
  (five satisfied, four partial) and the four follow-ups named instead of a
  blanket "gate passed".

- fix(encoder): `FeatureDetectionCache::get_or_insert` held its `Mutex` across
  `compute()`, and `encoder_fallback_for_codec` re-enters the cache for a
  second key while building its entry. `std::sync::Mutex` is not reentrant, so
  the first cold-cache call deadlocked and hung every `encoder_fallback_*`
  test until the 6-hour CI timeout. The cache now computes with the lock
  released (first insert wins, the answer stays stable per key), and the
  downstream consumer smoke test initialises GStreamer before probing element
  factories.
- fix(capture): the #296 enumeration tests stopped being platform-correct.
  `all_registered_backends_implement_trait` unwrapped `XCapBackend::new()`,
  which refuses with `BackendUnavailable` on Windows and macOS, and
  `list_windows_never_panics_for_registered_backends` demanded a non-empty
  window list on headless CI runners — contradicting its own contract. Both
  now assert what holds on every platform: a typed refusal, no panic, no
  fabricated windows, and complete records for any window that is reported.
  New gates cover `Send + Sync` for every registered backend and the
  empty-list fallback of `list_windows_with_default_backend()`. Documented in
  `docs/capture-backends.md`.

- feat(inspection): Feature detection as API (#295) — `detect_available_encoders_with_info()` provides structured encoder info with `why_not`; `encoder_fallback_for_codec()` provides fallback decision; capture backend detector (`detect_capture_backends()`) and hardware decoding/audio sources follow the same pattern. Cache (`FEATURE_DETECTION_CACHE`) avoids repeated GStreamer probes; deterministic tests verify the pattern without real hardware. Documentation under `docs/feature-detection.md`.
- feat(capture): Capture backends behind stable traits (#296) — `CaptureBackend` (Send+Sync, lifecycle, typed CaptureError), stability matrix, enumeration tests, `docs/capture-backends.md`.

- fix(deps): **GitHub Dependabot Alert #5 closed — the outdated
  `fuzz/Cargo.lock` pulled in wasmtime 48.0.5 (GHSA-9pvw-hwfg-92h5, medium:
  panic when "lowering" a host-generated component-model stream,
  vulnerable >= 46.0.0, < 48.0.7 or 49.0.x < 49.0.4).**
  - `cargo update -p wasmtime --precise 48.0.7` in the `fuzz/`
    directory resolves to **49.0.4** — the semver bump was necessary because
    the `rivulet-core` dependency now resolves the 49.x line; the result is
    exactly the same wasmtime version as in the main `Cargo.lock` (patched)
    and is above the advisory threshold.
  - Bringing things up to date surfaced three additional advisory cases in
    the same outdated lockfile, which made `cargo deny` in `fuzz/` fail
    (main lockfile already patched): `rustls` 0.23.45 → 0.23.46
    (RUSTSEC-2026-0346/0347/0348/0349), `rustls-webpki` 0.103.15 → 0.103.16
    (RUSTSEC-2026-0382) and `webpki-roots` 1.0.9 → 1.0.11
    (RUSTSEC-2026-0381, ureq branch).
  - Verified: `cargo deny check advisories` in `fuzz/` now `ok` (previously
    5 errors), root build still `ok`, resolution via `cargo tree` clean.
    Only `fuzz/Cargo.lock` changed; the main `Cargo.lock` is untouched.
  Note: the failed Dependabot security-update run closes itself after the
  merge, once Dependabot sees the new lockfile on `develop`.


- fix(camera): **#318 — `list_cameras()` only queried Linux device
  providers; on Windows and macOS the webcam list was therefore always
  empty, even though GStreamer sees the devices there. Platform-specific
  provider chains, a test table of element/property mappings and a
  dedicated empty-list message.**
  - **Cause 1 (Linux-only providers):** only `video4linux2deviceprovider`
    and `pipewiredeviceprovider` were queried — neither exists on
    Windows/macOS, so `by_name()` returns `None` there. Now a per-platform
    chain in probe-first order: the first provider that yields devices wins
    the whole list (**never a merge** — v4l2 and PipeWire describe the same
    physical cameras in different path formats):
    * Linux: v4l2 → PipeWire (unchanged),
    * Windows: `mfdeviceprovider` → `ksdeviceprovider` →
      `dshowdeviceprovider` — live-verified (2026-10-24) against the installed
      runtime: Media Foundation reports both cameras on this machine
      including virtual ones (`device.api = mediafoundation`), with
      `ksvideosrc`/`dshowvideosrc` as fallback.
    * macOS: `avfdeviceprovider` (gst-plugins-bad `applemedia`, available
      since GStreamer 1.20).
  - **Consuming element and device property now come from a test table:**
    MF and KS devices expect `device-path`, PipeWire expects `path`,
    AVFoundation expects `unique-id` (`device-index` is deprecated and
    non-functional since 1.30), DirectShow expects `device` —
    `start_camera_capture()` previously set `device="…"` everywhere (wrong
    name = `parse_launch` failure on open). The provider entry now yields
    the element via `GstDevice::create_element` (fallback: documented
    provider default) rather than a Linux-only name.
  - **Cause 2 (🔄 button only):** the startup call described in the issue
    was already present on `develop` (`app.rs:11262`); it is now pinned behind
    the `ci_pinning` guard so it won't quietly disappear again. New is the
    camera-specific empty-list message: the webcam picker shows `camera_none`
    ("No camera found.") instead of the generic "No devices detected." —
    this distinguishes "empty" from "unsupported" (i18n parity test included).
  - **Docs:** new page [`docs/camera-capture.md`](docs/camera-capture.md)
    with the per-platform support table (provider, element, property),
    guarantees of the fallback chain and troubleshooting the plugin-path
    collision (msys2 vs. official GStreamer); the README camera bullet
    states the current status.
  - **Tests:** `tests/camera.rs` 4 → 8. New: pinned provider chains for all
    three platforms (the lists are pinned on every OS build, so also from
    the Linux CI), a **stub-provider test** through the new injection point
    `list_cameras_with()` (acceptance criterion: impossible without the fix
    — `list_cameras()` was constructively empty on Windows), the
    fallback/dedup contract over the whole list (the old `dedup_by` missed
    interleaved duplicates), the property table and a real `list_cameras()`
    run within the platform element set.
    Guard `camera_provider_chains_cover_every_platform_and_are_documented`
    chains the provider chain, startup fill, i18n strings and docs — a
    platform chain without a matching doc line fails.
  Verified: `tests/camera` 8/8, `ci_pinning` plus the new guard green,
  `cargo fmt --check` clean.

- feat(m8): **#294 abgeschlossen — die beiden noch offenen
  Akzeptanzkriterien sind jetzt echt belegt: Audio+Video laufen in einer
  Session gleichzeitig in Datei *und* in einen lokalen RTMP-Server,
  end-to-end gegen eine lokale Fixture.**
  - **Neues `audio_and_video_reach_the_file_and_a_local_rtmp_server_in_one_session`
    in `tests/recording_job.rs` (27 → 29 Tests):** ein in den Test
    eingebauter minimaler RTMP-Server auf `127.0.0.1` (C0/C1-Handshake,
    S0/S1/S2, Chunk-Parser mit fmt 0–3 und Set-Chunk-Size, AMF0-Antworten
    auf `connect`/`createStream`/`publish` inkl. generischer `_result`-
    Antwort für `releaseStream`/`FCPublish`) zählt die ankommenden
    Audio- und Video-Nachrichten. Der Test pusht 30 Frames + Audio in eine
    Dual-Output-`RecordingJob`-Session und prüft danach beide Beine:
    Dateileiste (`frames_written`/`audio_samples`) und Stream-Beine
    (Handshake → publish → gezählte Audio- und Video-Nachrichten) — ohne
    Hardware, ohne Netz. Damit ist Akzeptanzkriterium 5 (Datei+Stream aus
    einer Session) und 6 (E2E gegen lokale Fixtures) gedeckt; zuvor wurde
    der Stream-Arm nur als Pipeline-*Besreibungs*-String gepinnt.
  - Fehlt ein Plugin (`flvmux`/`rtmp2sink`/`avenc_aac`), liefert `start`
    wie in der Suite dokumentiert typisiert `MissingElements` — der
    Verweigerungszweig ist ein Vertragsbeweis, kein Skip.
  - **Buchhaltung mitgezogen:** README-Checkbox `- [x]`, Statuszeilen
    „#292, #293 and #294 delivered, three still open“, der #294-Gates-Eintrag
    steht auf „CLOSED — delivered and verified“ (29 Tests + E2E-Nachweis),
    `docs/m8-api-contract.md` auf 29/29. Der Guard
    `m8_opening_is_pinned_to_the_six_workstream_issues` zieht die
    Zustimmungsnadeln (3× `[x]`, 3× `[ ]`) nach und leitet das
    `**CLOSED`-Verbot jetzt aus den README-Checkboxen ab statt aus der
    eingetippten „four still open“-Phrase — ein nicht abgehaktes Workstream-
    Issue kann so nie als CLOSED dastehen, und die Regel tritt nicht
    still zurück, sobald die Zahl sinkt. `cargo fmt`, `tests/camera`,
    `tests/recording_job` (29/29, E2E inklusive) und `ci_pinning` grün.

- ci(dependabot): **Dependabot für GitHub-Actions auf `daily` + einen
  gruppierten Sammel-PR umgestellt — der jetzt aktive `stale_pins`-Gate
  kann dadurch nicht mehr wochenlang rotieren und nicht mehr im
  Multi-Pin-Deadlock hängenbleiben.**
  - `interval: weekly` → `daily`: seit #327 rotiert der Gate
    (`Stale Action Pins (gate)`, Required Check auf `develop`) jeden
    offenen PR, dessen Pin hinter dem Upstream liegt. Im Wochentakt war
    die Exposition damit bis zu sieben Tage — bei der Upstream-Frequenz
    (codeql-action zweimal in Tagen, siehe #325/#326) kein Ausnahme-,
    sondern der Normalzustand. Täglich begrenzt das auf ≤24 h + CI-Zeit.
  - `groups: github-actions` (Pattern `*`): ein Sammel-PR bumppt alle
    veralteten Pins gleichzeitig. Ohne Gruppen öffnet Dependabot pro
    Action einen eigenen PR, und jeder trägt im Merge-Ref weiterhin die
    *anderen* veralteten Pins — gegen den blockierenden Gate wird keiner
    davon je grün (Deadlock, nur per Admin-Merge zu durchbrechen). Im
    gruppierten PR ist der gesamte Pin-Satz current, der Gate geht grün
    und der Auto-Merge legt alles in einem Zug auf `develop`.
  - Guard angepasst: `dependabot_updates_pinned_github_actions` in
    `ci_pinning.rs` fordert jetzt `daily` und das Gruppen-Block statt der
    bisherigen Weekly-Vorgabe (auf dem Branch grün, 123 Tests).
  - `docs/ci-action-pins.md` erklärt die Begründung (Daily + Grouping
    gegen den Gate).

- fix(security): **RUSTSEC-2026-0386 in `tokio` geschlossen — das Advisory
  kam heute (2026-10-24) herein, `tokio 1.53.1` liegt unter der
  Fix-Schwelle ≥ 1.53.3, der Security-Gate (Cargo Deny) rotete erneut.**
  - `cargo update -p tokio@1.53.1 --precise 1.53.3`: exakt die
    Advisory-Schwelle, Lockfile-Diff = 1 Zeile (222 Arbeitsknoten hängen
    an `^1.0`). `AsyncFd` ist seit tokio 1.53.0 deprecated, wird im
    Workspace aber nirgends genutzt — kein Code nötig, kein
    Ignore-Eintrag nötig.
  - `packaging/flatpak/cargo/cargo-sources.json` neu generiert
    (`generate-cargo-sources.sh --verify` grün) — nur die tokio-Zeilen
    ändern sich; das Flatpak-Build pinnt die Crate-Archive offline.
  - Lokal verifiziert: `cargo deny check` (advisories/bans/licenses/
    sources) → alles ok.
  - **Korrektur des #331-Eintrags unten:** er behauptete zunächst,
    develop sei um 08:16 UTC (2026-10-23) noch grün gewesen und der erste
    Yank-Fehler erst um 13:51 — falsch: der Security-Lauf von develop um
    08:16 UTC (run 39923512758) scheiterte bereits auf `error[yanked]`;
    grün war um diese Zeit nur der CI-Lauf (ci.yml), der keinen
    Cargo-Deny-Job enthält.

- fix(deps): **Yank-Lücke bei `clipboard-win` geschlossen — Upstream hat
  5.4.1 heute (2026-10-23) von crates.io yanked und 5.4.2/5.4.3
  nachgelegt, wodurch jeder frische `Cargo Deny`-Lauf mit
  `error[yanked]` rot wurde (develop war um 08:16 UTC bereits rot —
  grün um diese Zeit war nur der CI-Lauf ohne Cargo-Deny-Job).**
  - `cargo update -p clipboard-win`: 5.4.1 → 5.4.3 (gleiche 5.x-Linie,
    transitive Abhängigkeit von `arboard` → `egui-winit` → `eframe`).
    Diff bewusst auf das eine Paket beschränkt (237 andere Deps
    unangetastet), Lockfile-Diff = 2 Zeilen.
  - `packaging/flatpak/cargo/cargo-sources.json` neu generiert
    (`generate-cargo-sources.sh --verify` grün) — das Flatpak-Build ist
    offline und pinnt die Crate-Archive, das File muss aus dem Lock
    folgen.
  - Lokal verifiziert: `cargo deny check advisories` → `advisories ok`.

- chore(ci): **Sechs veraltete Action-Pins innerhalb ihrer Major-Version
  angehoben, bevor die Nightly-Chek (02:17 UTC, `--fail-on-major` + outdated
  immer fatal) dadurch rot wäre.**
  - `actions/download-artifact` v8.0.1 → v8.0.2 (ci.yml, release.yml).
  - `github/codeql-action/{init,autobuild,analyze,upload-sarif}`
    v4.38.3 → v4.39.0 (security.yml, scorecard.yml).
  - `ossf/scorecard-action` v2.4.4 → v2.5.0 (scorecard.yml).
  Alle SHAs per `git ls-remote` gegen die Upstream-Tags verifiziert und
  innerhalb derselben Major (drop-in). Doku-Tabelle neu generiert
  (`generate-action-pins.py --check` grün) und die hartkodierte
  Review-Tabelle `PINNED_ACTIONS` in `ci_pinning` entsprechend angepasst
  (123/123 grün) — genau der beabsichtigte Ablauf: ein Pin-Update zwingt
  eine Review-Änderung im Guard-Test. Kein Gap bei der Abdeckung: alle 16
  Workflows sind SHA-gepinnt, `parse_workflows()` scannt sie alle ohne
  Allowlist; die grüne PR-CI bei outdated Pins ist gewollt
  (`continue-on-error` in ci.yml als Advisory, Gate ist die Nightly).
  `dtolnay/rust-toolchain@stable` bleibt Rolling-Branch-Drift
  (informational, Compilerversion kommt aus `rust-toolchain.toml`).

- chore(ci): **`github/codeql-action` v4.39.0 → v4.39.1 nachgezogen —
  Upstream veröffentlichte v4.39.1 zwischen dem #325-Merge und dem
  manuellen Nightly-Dispatch, der pin-Staleness-Job fiel dadurch erwartbar
  (`Check for stale action pins`, run 39722281528).** Genau das Signal, das
  der Guard täglich fangen soll; der v4.39.0-Bump war zum Merge-Zeitpunkt
  korrekt. Gleiche Prozedur: SHA per `git ls-remote` verifiziert, Doku-
  Tabelle neu generiert (`--check` grün), `PINNED_ACTIONS` angepasst.

- ci(stale-pins): **Pin-Staleness-Check vom Advisory-Step zum blockierenden
  PR-Check gemacht (#327) — verlatene Pins können nicht mehr still auf
  `develop` landen.**
  - ci.yml: der Step `Report stale action pins (advisory)`
    (`continue-on-error`, ohne `--fail-on-major`) ist raus; stattdessen
    läuft der eigene Job `stale_pins` (`Stale Action Pins (gate)`) mit
    `check-action-pins.py --fail-on-major --comment` und `set -o pipefail`
    auf jedem Push/PR — ohne `--on-error`-Kulanz. Ein veralteter Pin rotet
    damit den *offenen* PR, statt erst die Nightly (02:17 UTC) zu färben.
    Genau die Lücke, die bei codeql-action v4.39.1 (#326) sichtbar wurde.
  - Branch-Drift bleibt bewusst nicht fatal (kein `--fail-on-branch-drift`):
    `dtolnay/rust-toolchain@stable` kann keinen PR blockieren.
  - Guard gedreht: `stale_pin_checker_blocks_prs_via_a_dedicated_gate_job`
    pinnt den neuen Vertrag (Job existiert, `--fail-on-major`, kein
    `continue-on-error`, kein `--fail-on-branch-drift`, Advisory-Step weg),
    123/123 grün; die Enforcement-Tabelle in `docs/ci-action-pins.md` ist
    aktualisiert („one gates, one reports" → beide Gates).
  - Ruleset `develop` (ID 8577978) erweitert: `Stale Action Pins (gate)`
    als siebter Required Status Check eingetragen (integration_id 15368;
    `strict`, Conditions und alle übrigen Regeln unverändert). Damit
    *blockiert* GitHub den Merge, nicht nur der Check-Rotstand.
  - End-to-end-Beweis (Test-PR #328, danach geschlossen — kein
    Test-Commit auf `develop`): `actions/download-artifact` v8.0.2 →
    v8.0.1 zurückgedreht, `PINNED_ACTIONS` und Doku-Tabelle folgten, damit
    der Gate der *einzige* rote Required-Check war (47 pass, 2 fail = der
    Gate-Push- und -PR-Lauf). `gh pr merge --squash` scheiterte mit
    „the base branch policy prohibits the merge", `mergeStateStatus:
    BLOCKED` — dagegen war derselbe Ruleset-Status am grünen PR #327
    `CLEAN` und der Merge ging durch.
  - Der in #325 notierte Satz („grüne PR-CI bei outdated Pins ist gewollt …
    Gate ist die Nightly") gilt damit für PRs nicht mehr; die Nightly
    bleibt als zweiter, tagesweiter Beleg aktiv.

- fix(m8): **Pipeline-Beschreibung mit Audio war unparsebar — die
  Audio-Beine klebten an die Muxer-Zeile (`mux_rec.mp4mux`),
  `gst::parse::launch` antwortete auf allen Plattformen mit
  "syntax error".** Betroffen waren alle drei Audio-Formen (Datei,
  Dual-Output, Stream-only); Video-only funktionierte nur zufällig, weil
  dort das leere Audio-Bein durch ein explizites Leerzeichen getrennt
  wird. Aufgefallen erst in CI: lokal war avenc_aac unladbar, der A/V-Test
  lief dort über den typisierten Refusal-Pfad statt über den echten Parse.
  Fix: explizites Trennzeichen nach den Audio-Beinen in allen drei
  Armen; Regressionstest `audio_legs_leave_a_separator_before_the_muxer_line`
  pinnt die drei Beschreibungen als reine Strings (ohne GStreamer) und
  fällt nachgewiesen auf unfixed-Code.

- fix(security): **Vier frische RUSTSEC-Advisories geschlossen —
  RUSTSEC-2026-0378, -0379, -0381, -0382; der seit heute auf develop rote
  Security-Gate (Cargo Audit + Cargo Deny) wird wieder grün.**
  - `rustls-webpki` 0.103.14 → 0.103.16 (RUSTSEC-2026-0382: distrusted
    emSign-Zwischenzertifikate mit bekannten privaten Schlüsseln).
  - `wasmtime`-Familie (`wasmtime`, `wasmtime-wasi`, `wasmtime-environ`,
    `wiggle`, `wasmtime-internal-*`) 49.0.3 → 49.0.4 (RUSTSEC-2026-0378
    Component-Model-Panic, RUSTSEC-2026-0379 Cranelift-`br_table` auf
    aarch64); das Manifest bleibt `"49.0"`, der Whole-Family-Bump war
    nötig, weil `wiggle` `wasmtime-environ = \"=49.0.3\"` pimmt.
  - `webpki-roots` 1.0.9 → 1.0.10 (ureq-Zweig, gleiche emSign-Lücke).
  - RUSTSEC-2026-0381 hat keinen Fix in der 0.26-Linie (jedes
    tungstenite-Release bis 0.30 hängt an `^0.26`): der tungstenite-Zweig
    vertraut jetzt dem OS-Zertifikatsdose — `rustls-tls-native-roots`
    statt `rustls-tls-webpki-roots` — mit Guard-Update in `ci_pinning`
    und Doku-Update in `alerts_eventsub`/`alerts-ingest.md`. **Kein
    Ignore-Eintrag nötig — deny.toml bleibt `ignore = []`.**
  - `packaging/flatpak/cargo/cargo-sources.json` aus dem neuen Lock neu
    erzeugt (`generate-cargo-sources.sh --verify` grün), weil die
    native-certs-Kette (`rustls-native-certs`, `schannel`,
    `openssl-probe`) neu in den gepinnten Archiven liegt.
  Lokal verifiziert: `cargo deny check` (advisories/bans/licenses/sources)
  und `cargo audit` je Exit 0, `cargo fmt` sauber, `clippy -D warnings`
  sauber, `ci_pinning` 123/123, rivulet-browser 4/4, OBS-Smokes 20/20.


- fix(camera): **#318 — `list_cameras()` only queried Linux device
  providers; on Windows and macOS the webcam list was therefore always
  empty, even though GStreamer sees the devices there. Platform-specific
  provider chains, a test table of element/property mappings and a
  dedicated empty-list message.**
  - **Cause 1 (Linux-only providers):** only `video4linux2deviceprovider`
    and `pipewiredeviceprovider` were queried — neither exists on
    Windows/macOS, so `by_name()` returns `None` there. Now a per-platform
    chain in probe-first order: the first provider that yields devices wins
    the whole list (**never a merge** — v4l2 and PipeWire describe the same
    physical cameras in different path formats):
    * Linux: v4l2 → PipeWire (unchanged),
    * Windows: `mfdeviceprovider` → `ksdeviceprovider` →
      `dshowdeviceprovider` — live-verified (2026-10-24) against the installed
      runtime: Media Foundation reports both cameras on this machine
      including virtual ones (`device.api = mediafoundation`), with
      `ksvideosrc`/`dshowvideosrc` as fallback.
    * macOS: `avfdeviceprovider` (gst-plugins-bad `applemedia`, available
      since GStreamer 1.20).
  - **Consuming element and device property now come from a test table:**
    MF and KS devices expect `device-path`, PipeWire expects `path`,
    AVFoundation expects `unique-id` (`device-index` is deprecated and
    non-functional since 1.30), DirectShow expects `device` —
    `start_camera_capture()` previously set `device="…"` everywhere (wrong
    name = `parse_launch` failure on open). The provider entry now yields
    the element via `GstDevice::create_element` (fallback: documented
    provider default) rather than a Linux-only name.
  - **Cause 2 (🔄 button only):** the startup call described in the issue
    was already present on `develop` (`app.rs:11262`); it is now pinned behind
    the `ci_pinning` guard so it won't quietly disappear again. New is the
    camera-specific empty-list message: the webcam picker shows `camera_none`
    ("No camera found.") instead of the generic "No devices detected." —
    this distinguishes "empty" from "unsupported" (i18n parity test included).
  - **Docs:** new page [`docs/camera-capture.md`](docs/camera-capture.md)
    with the per-platform support table (provider, element, property),
    guarantees of the fallback chain and troubleshooting the plugin-path
    collision (msys2 vs. official GStreamer); the README camera bullet
    states the current status.
  - **Tests:** `tests/camera.rs` 4 → 8. New: pinned provider chains for all
    three platforms (the lists are pinned on every OS build, so also from
    the Linux CI), a **stub-provider test** through the new injection point
    `list_cameras_with()` (acceptance criterion: impossible without the fix
    — `list_cameras()` was constructively empty on Windows), the
    fallback/dedup contract over the whole list (the old `dedup_by` missed
    interleaved duplicates), the property table and a real `list_cameras()`
    run within the platform element set.
    Guard `camera_provider_chains_cover_every_platform_and_are_documented`
    chains the provider chain, startup fill, i18n strings and docs — a
    platform chain without a matching doc line fails.
  Verified: `tests/camera` 8/8, `ci_pinning` plus the new guard green,
  `cargo fmt --check` clean.

- feat(m8): **#294 abnahmefähig — `RecordingJob` ist der GUI-freie
  Einbettungs-Einstiegspunkt, `session_embed` demonstriert ihn end-to-end.**
  Eine fremde Crate validiert die Konfiguration, startet die Session,
  schiebt Frames und Audio, abonmiert Events, pausiert/resumt und stoppt —
  oder lässt den Handle fallen, der dann wie `stop()` finalisiert.
  Vier Modul-Fixes, die die Verhaltens-Tests aufgedeckt haben:
  - Der Progress-Ticker wartet jetzt gebunden auf dem Bus: der frühere
    ungebundene Error-only-Pop feuerte auf einer gesunden Pipeline nie ein
    Progress-Event, und `finalize()` konnte auf den Ticker-Join warten.
  - Der tote Paused-Check in `finalize()` ist entfernt — die
    Rück-zu-PLAYING-Migration prüfte eine bereits überschriebene Variable.
  - `pause()`/`resume()` gate-n nur noch den `JobState`: die Pipeline in
    PAUSED zu parken hinterließ nach dem Resume einen flushing
    appsrc-Pad (`PushFailed("Pad is flushing")`). Die Pause landet weiter-
    hin als Zeitstempel-Lücke in der Ausgabe (appsrc stempelt beim Push).
  - Der Preflight prüft per `ElementFactory::make()` statt `find()`: eine
    stale Registry mit unladbarer Plugin-DLL meldet jetzt typisiert
    `MissingElements` statt eines Parse-Fehlers ("link has no sink").
  Verdrahtung: `[[test]]`-Pin in `Cargo.toml`, siebstes Beispiel in der
  `ci.yml`-Run-Matrix, in der Examples-Tabelle (`lib.rs`) und in der
  README-M8-Liste; die README-Zusage zu frame delivery ist auf den neuen
  Stand gebracht (Guard liest die Beispiele aus dem Dateisystem). Gates-
  und API-Contract-Doku aktualisiert. 27/27 Tests, `cargo fmt` und
  `clippy -D warnings` sauber, Beispiel läuft mit Exit 0.

- test(capture): **Die #296-Verhaltens-Tests sind auf die beiden letzten
  Milestone-Dateien ohne Tests portiert — `tests/camera.rs` (4 Tests) und
  `tests/game_capture.rs` (6 Tests).**
  - `camera.rs`: Zero-Config-Vertrag (0 = Quelle beibehalten),
    `CameraDevice`/`CameraFrame`-Datenvertrag mit stabiler Gleichheit,
    `list_cameras()` (v4l2 zuerst, PipeWire nur als Fallback — nie
    gemischt; `element_factory` aus genau diesem Satz; keine doppelten
    device-Pfade; Windows ohne beide Provider → leer), und dass ein
    unbenutzbarer Device die Saite trennt statt den Thread wedge’t.
  - `game_capture.rs`: `GameCaptureConfig::default()` (fps 0 = Match,
    Cursor an), RGBA-Frame-Geometrie, Handle-Drop trennt die Saite
    (Thread endet, kein Leak) auf jeder Plattform,
    `start_vulkan_layer_capture()` plattformkonform (Windows `Some`,
    sonst `None`), `list_game_windows()`-Heuristik (Titel nicht leer,
    strikt >640×480; Windows leer, weil die GUI die Liste selbst
    liefert) und die Delegation an `capture_backend`. Alles headless —
    kein Fenster, keine Kamera, nur Stub-Pfade.

- test(capture): **#296-Backends antworten jetzt mit Verhalten, nicht nur
  mit Typ-Checks — 5 neue Verhaltens-Tests in `tests/capture_backend.rs`.**
  Die neun bisherigen Tests bewiesen nur, dass die Trait-Fläche kompiliert;
  kein einziger prüfte, was ein Backend konkret sagt. Jetzt gepinnt:
  - `PipeWireBackend`: `new()` überall Ok, `list_windows()` leer,
    `start_capture()` antwortet mit exakt
    `BackendUnavailable("PipeWire capture not yet implemented")`, bevor ein
    Fenster je berührt wird.
  - `MetalWgcBackend::new()` / `XCapBackend::new()`: Plattform-Vertrag —
    Ok nur dort, wo der Backend existiert (Windows bzw. Linux), sonst exakt
    "Metal/WGC backend is Windows-only" bzw. "XCap backend is Linux-only";
    auf Windows zusätzlich der Stub-Vertrag (name, leere Fensterliste,
    BackendUnavailable-Meldung).
  - `CaptureBackendChoice::default_backend()`: Linux → "xcap",
    Windows → "metal-wgc", sonst Error "No capture backend available for
    this platform" — inklusive leerer Fallback-Liste von
    `list_windows_with_default_backend()`.
  - `CaptureError`-Display exakt: "window not found",
    "backend unavailable: {msg}", "capture failed: {msg}".
  Läuft headless auf allen drei CI-Plattformen (nur Stub-Pfade, kein
  Display, keine echte Aufnahme).

- docs(m8): **M8-Doku auf den tatsächlichen Stand gezogen — zwei offene
  Issues waren in den Gates als "CLOSED" geführt, und die #296-Lieferung
  fehlte auf beiden Oberflächen.** Befund und Reparatur:
  - `docs/milestone-quality-gates.md` markierte #294 und #295 mit
    "**CLOSED — partial**", beide sind laut GitHub aber OPEN (Stand
    2026-10-19) — im Widerspruch zum eigenen Status-Absatz "four still
    open". Beide Labels heißen jetzt "**OPEN — partial**".
  - Weder README noch Gates notierten, dass #296 bereits die stabile
    `CaptureBackend`-Fläche (`list_windows` / `start_capture` / `name`),
    die PipeWire- und Metal/WGC-Stubs und den `game_capture`-Refactor mit
    9 Regressionstests liefert; beide nennen jetzt Lieferung und Rest
    (die Stubs antworten noch mit `BackendUnavailable`).
  - **Guard `m8_opening_is_pinned_to_the_six_workstream_issues`** verbietet
    jetzt `**CLOSED`, solange der eigene Status-Absatz "four still open"
    sagt: Labels und Status-Zeile können nicht mehr auseinanderlaufen.
    Verifiziert per Mutationstest: zurückgesetztes "**CLOSED — partial**"
    fällt durch, restoreter Baum ist wieder grün.

- feat(core): **#294 (Teil 1): typisierte Früh-Validierung für die
  In-Process-Capture-API — ungültige Konfiguration scheitert vor dem ersten
  Frame, mit benanntem Feld und behebbarem Meldungstext.** Das Gate-Kriterium
  "Invalid configuration fails early with typed, actionable errors" ist damit
  als Fundament geliefert, deterministic und ohne Hardware/Netz/GStreamer
  testbar:
  - Neues `rivulet_core::recording_config`: `RecordingConfig` (Breite, Höhe,
    fps, Bitrate, Codec, Encoder, Container, Pfad) mit `validate()`, das vor
    jedem Pipeline-Bau scheitert. Bewusst hardware- und netzunabhängig — die
    Frage "ist dieser Encoder auf dieser Maschine verfügbar" bleibt #295.
  - Dies ist die erste Teil-Lieferung (#294 Teil 1), nicht die volle In-Process-
    Capture-API. Es fehlt noch der Capture-Einstiegspunkt selbst: eine Session-
    Lebenszyklus-API (Start/Stop/Pause, Drop-Semantik), Audio+Video, Datei und
    Stream aus einer fremden Crate heraus und der zugehörige E2E-Test gegen
    Fixtures. Das Gate-Kriterium "Invalid configuration fails early" ist erfüllt,
    das Issue-Title-Ziel "embed a recording feature in any Rust app" noch nicht.

- feat(core): **#295 Feature Detection API — maschinenlesbare Erkennung
  von Encoder- und Container-Verfügbarkeit.** Ergänzt die typisierte
  Früh-Validierung um Abfragefunktionen, die ohne GStreamer-Pipeline
  laufen und deterministische CI-Prüfungen ermöglichen:
  - `detect_encoder_availability(encoder) → RecordingConfigDetect`: Gibt
    immer `Available` zurück (Verfügbarkeit ist backend-abhängig, nicht
    CI-relevant für static validation). Das ist bewusst kein echter Laufzeit-
    Query — das ist die offene Hälfte des Issues, kein geliefertes Ergebnis.
  - `detect_container_availability(container, codec) → RecordingConfigDetect`:
    Prüft Codec/Container-Kompatibilität mit machine-readable reason:
      * H.265 nicht in MPEG-TS: "H.265 is not supported in MPEG-TS; use
        MP4 or MKV instead"
      * VP9 benötigt MKV: "VP9 requires MKV container; MP4 muxer not available"
    Rückgabe-Enum `RecordingConfigDetect` mit `is_available()` und
    `reason()` für UI-Binding
  - Vollständige Testabdeckung in `tests/recording_config.rs` (14 neue Tests)
  Das Gate-Kriterium "Feature detection and fallback results are available
    without parsing logs" ist teilweise erfüllt: das Container- und Codec-
  Kompatibilitäts-Kriterium ist geliefert, der Encoder-Verfügbarkeits-Teil
  (maschinenlesbare Antwort auf "welcher Encoder läuft hier") noch nicht.
  - `RecordingConfigError` ist typisiert: jede Variante kennt über `field()`
    das schuldige Feld (maschinenlesbar, zum Binden an UI-Controls) und die
    `Display`-Meldung nennt die Behebung (z. B. bei VP9-in-MP4 den
    funktionierenden Container MKV, bei zu hoher Bitrate den
    Bits-vs-Kilobits-Fehler, bei ungerader Breite die Macroblock-Regel).
  - Geprüfte Parameter: Breite/Höhe (0, ungerade, >8192), fps (0, >240),
    Bitrate (0, <100 kbps, >500.000 kbps), Codec/Container-Kompatibilität
    (VP9 nur MKV, H.265 nicht MPEG-TS, H.264 überall) und Pfadendung gegen
    den Container.
  - `tests/recording_config.rs` deckt jeden Parameter einzeln ab und pinnt
    die Feldnamen als Vertrag. Bewusst **nicht** geliefert (bleibt auf #294
    offen): Start/Stop/Pause-Lebenszyklus mit Drop-Semantik, Status-Stream,
    Audio+Video+Datei+Stream-Sitzung und der E2E-Test gegen Fixtures.

- fix(docs,m8): **Die M8-Gate-Checkliste behauptete drei Dinge, die der Baum
  nicht hergibt — bei der Prüfung nach #293 korrigiert und gegen Rückschritt
  gepinnt.** Befund und Reparatur:
  - **`missing_docs` wurde nie aktiviert.** Die Zeile in `rivulet-core/src/lib.rs`
    ist ein Doc-Comment (`//! #![warn(missing_docs)]`), kein Crate-Attribut —
    sie dokumentiert die Idee, schaltet aber nichts ein. Beweis per Probe:
    ein undokumentiertes `pub fn` kompiliert still (0 Warnungen); das echte
    Aktivieren meldet 696 fehlende Docs (gemessen 2026-10-13). README und
    Gate sagten "arrived with #292" bzw. listeten `missing_docs` als
    geliefert — jetzt steht dort, dass der Lint inaktiv bzw. nie aktiviert
    war; #292s Checkbox nennt den Zustand explizit.
  - **Frame streaming war nicht geliefert, wurde aber behauptet.** Kein
    Beispiel in `rivulet-core/examples/` erwähnt Frames; die README-Checkbox
    für #293 nannte "frame streaming" trotzdem. Sie nennt jetzt die sechs
    tatsächlichen Themen und benennt Frame-Delivery als offene Klausal des
    Gate-Kriteriums (braucht die In-Process-API aus #294 als Gegenstück).
  - **Der Gate-Absatz war veraltet.** "Das fehlende Attribut, die fehlende
    examples/-Krate und die Log-only-Feature-Erkennung gelten noch und #292
    muss sie schließen" — #292 und #293 sind geliefert, die examples/-Krate
    existiert und CI führt alle sechs aus. Der Absatz trennt jetzt sauber:
    geliefert (examples/-Krate) vs. nicht geliefert (Lint, Feature-Why,
    Frame-Delivery).
  - **Guard `m8_delivery_claims_match_the_artifacts`** leitet beide Claims
    aus dem Artefakt ab statt aus der Prosa: Lint zählt als aktiv nur bei
    echtem `#!`-Crate-Attribut (nie `//!`), Frame-streaming zählt als
    geliefert nur, wenn ein Beispiel Frames erwähnt. Solange das Artefakt
    den Claim nicht trägt, ist die ehrliche Formulierung selbst gepinnt.
    Verifiziert per Mutationstest: neutrierte Gate-Formulierung, zurück-
    gekehrter README-Frame-Claim und entfernter Lint-Claim fallen je einzeln
    durch, der restorete Baum ist wieder grün.

- fix(security): **Wasmtime 48.0.5 → 49.0.3, wasmtime-wasi → 49.0.3 und rustls
  0.23.45 → 0.23.46 — die 16 offenen RUSTSEC-Advisories sind behoben, der
  Security-Gate (Cargo Audit + Cargo Deny) ist wieder grün.** Die Advisories
  trafen den unveränderten Abhängigkeitsbaum — repo-weit rot seit 2026-10-15,
  betroffen waren damit auch alle Dependabot-PRs und jeder Merge:
  - **wasmtime/wasmtime-wasi** (12×: RUSTSEC-2026-0352 bis -0364 — u. a.
    Komponenten-Model-Panics, nicht erzwungene Async-Entry-Points,
    WASI-Sandbox-Flucht beim Umbenennen von Symlinks mit Schrägstrich):
    gepatcht ab 48.0.6 bzw. 49.0.3. Das Workspace-Manifest geht bewusst auf
    die neueste stabile Hauptversion `49.0` (50 liegt als RC vor).
    `rivulet-core/src/plugin_runtime.rs` brauchte keine Codeänderung — die
    genutzte API (Engine/Config/Module/Store/Linker, Epoch-Interruption) ist
    48→49 kompatibel; alle 87 Plugin- und Registry-Tests laufen grün.
  - **rustls** (4×: RUSTSEC-2026-0346 bis -0349 — u. a. TLS-Secrets in
    `Debug`-Impls, gepufferte Daten nach ECH-Ablehnung): gepatcht ab 0.23.46,
    reiner Lockfile-Bump.
  - Verifiziert: `cargo audit` → 0 Vulnerabilities (nur die 8 lang bekannten,
    in der Konfiguration erlaubten Warnungen bleiben), `cargo check` und die
    Plugin-Suite lokal grün; der Security-Workflow auf dem PR-Branch ist der
    endgültige Beweis.

- test(m8): **#293 ist jetzt auch belegt, nicht nur behauptet — die sechs
  Beispiele werden ausgefuehrt, nicht nur gebaut.** Der Akzeptanzsatz von
  #293 sagt: ein Beispiel, das nur kompiliert aber nicht laeuft, gilt als
  nicht erfuellt. Genau das fehlte. Drei Flaechen sind jetzt gegen die
  Dateiliste in `rivulet-core/examples/` gepinnt:
  - **CI fuehrt alle sechs aus.** Der Schritt `Run rivulet-core examples
    (M8 #293)` in `build_and_test` (ubuntu, windows, macOS) startet
    `simple_record`, `simple_stream`, `dual_output`, `encoder_config`,
    `engine_lifecycle` und `audio_routing` und scheitert bei jedem ungleich
    null — `shell: bash` haelt die Schleife auf allen drei Runnern
    identisch. Lokal alle sechs mit Exit 0 verifiziert (Gesamtlaufzeit
    ~30 s, nur Schlafzeiten, weder Hardware noch Netz noetig).
  - **Crate-Doku verlinkt die Uebersicht.** `rivulet-core/src/lib.rs`
    bekommt eine `## Examples`-Tabelle (was zeigt welches Beispiel, plus
    `cargo run -p rivulet-core --example …`), jeder Eintrag als Link auf die
    Quelldatei. README/M8 verlinkt dieselbe Uebersicht.
  - **Guard, der auch beißt.**
    `ci_pinning::m8_examples_are_run_by_ci_and_linked_from_crate_docs_and_readme`
    liest die Beispielsliste aus dem Verzeichnis (kein kopiertes Literal)
    und prueft CI-Schritt, Crate-Doku und README. Namen werden als ganze
    Tokens verglichen, nicht als Substring — ein `audio_routing_MUTANT` im
    Workflow besteht den Check nicht. Verifiziert per Mutationstest:
    umbenannter CI-Eintrag, geloeschter Doku-Eintrag und geloeschter
    README-Eintrag fallen je einzeln durch, der restorete Baum ist wieder
    gruen.
  Siehe [docs/m8-api-contract.md](docs/m8-api-contract.md) und
  [docs/regression-testing.md](docs/regression-testing.md).

- fix(chat): **YouTube-Worker-Smoke: der Fixture-Read liest die Anfrage
  wieder vollstaendig.** Die Arbeitskopie hatte den `capture_request`-Aufruf
  durch einen einzelnen `read` in einen 8-KB-Puffer ersetzt. Ein einzelner
  Read garantiert aber nicht, dass die Anfrage vollstaendig angekommen ist —
  und genau das ist der Fall, vor dem der Schutz von 7c904ce existiert: auf
  Windows macht eine Antwort bei ungelesenen Request-Bytes den Close zum
  `WSAECONNRESET` statt zu einem sauberen FIN, waerend der Worker retryt (die
  Stoerung trat ~1 von 8 Laeufen auf). Jetzt eine Read-Schleife, die bis zum
  Header-Terminator `\r\n\r\n` liest und die Bytes behaelt (die Verzweigung
  braucht die Request-Line); beide Anfragen des Workers sind koerperlose
  GETs, also endet dort die Anfrage. Der veraltende Kommentar, der auf
  `capture_request` verwies, das dieser Test nicht mehr benutzt, beschreibt
  jetzt die Schleife. Verifiziert: `youtube_chat` 29/29, chat-Familie 87/87,
  `cargo fmt --check` gruen.

- fix(chat): **Der YouTube-Worker-Smoke liefert wieder aus, statt im eigenen
  Fail-fast zu panicken.** Auf CI war
  `worker_connects_and_delivers_messages_to_local_http_listener` rot (1190
  gruen, 1 rot). Ursache war das Fixture: die HTTP-Antwort stand als
  mehrzeiliger String-Literal im Code, also mit einem echten Zeilenumbruch
  statt `\r\n` — der Header-Block endete direkt nach der Statuszeile,
  `Content-Length` landete im *Body*, der Poll-Payload lies sich nicht mehr
  parsen, `run_session` sah keine Continuation und beendete mit `Ok(())`.
  Der Worker meldete daraufhin Disconnected und die Warteschleife panickte.
  Das Fixture las zudem mit einem ersten `read` in die Anfrage hinein und
  weiter danach in einem frischen Puffer — genau die Bytes, auf die es dabei
  wartete, waren bereits verloren. Beides behoben: `capture_request` liest
  die Anfrage vollstaendig *und* behaelt sie (die Verzweigung braucht die
  Request-Line), die Antworten sind wieder einzeilig mit escapten `\r\n`.
  - **Der Worker meldet keinen Fehler, der noch nicht passiert ist.**
    `worker_loop` schrieb oben in der Schleife `Disconnected`: ein erster
    Versuch, der nur laengere Roundtrips braucht, sah damit aus wie eine
    totale Trennung — genau das trifft einen beladenen Runner. Jetzt schreibt
    nur noch die Session `Connected` und nur noch die `match`-Arme
    `Disconnected`, wie schon bei Twitch und Kick; bis zum ersten Ergebnis
    bleibt der Zustand `Off`.
  - **Der Fail-fast muss einen ganzen Retry-Zyklus ueberstehen.** Eine
    einzelne `Disconnected`-Beobachtung unterscheidet nicht zwischen „gibt
    auf“ und „legt sich die Backoff vor dem naechsten Versuch“. Die drei
    Smokes warten mit `fail_if_delivery_is_impossible` auf einen Zustand, der
    laenger haelt als Backoff (1 s) plus Versuch; jede andere Staerke setzt
    den Timer zurueck. Die 20-s-Deadline bleibt die eigentliche Pruefung.
  Verifiziert: youtube-Modul 29/29, 25/25 Stresslaeufe der drei
  Worker-Smokes, Chat-Familie 175/175, `ci_pinning` 121/121,
  `cargo fmt --all --check` und `clippy --workspace --all-targets
  -- -D warnings` gruen. Lokal bleibt die GStreamer-Pipeline-Gruppe wegen
  eines Plugin-Pfad-Konflikts der Maschine rot — derselbe Fehler laeuft ohne
  diese Aenderung (Einzeltest gegen den unveraenderten Baum); CI liest die
  Gruppe gruen.

- test(m8): **Vertrags-, Wrapper- und Dokumentationsarbeit zum
  Auslieferungsstand von #292/#293.** Sechs API-Beispiele und ein
  GUI-Konstruktor kompilieren wieder gegen die stabilisierte API
  (`RateControl::new` statt privater Felder, `RecordingPreset`-Varianten,
  `Result`-Rueckgaben), `cargo clippy --workspace --all-targets --
  -D warnings` bleibt gruen. Neue Regressionstests: `api_stability.rs`
  pinnt die oeffentliche API (#292), `run_cmd.rs` prueft den auditebaren
  Wrapper `scripts/run.cmd` (Ziel-Accept/Reject, Befehlszeile in der
  Audit-Zeile, kein Durchreichen benutzter Umgebungsvariablen in den
  Kindprozess) und `check_sanity.py` wird als Fire-and-Forget-Wrapper
  getestet; `*.cmd` ist in `.gitattributes` auf `eol=crlf` fixiert, weil
  `cmd.exe` LF-only-Batchdateien unzuverlaessig parst. README und
  Quality-Gate nennen den M8-Ist-Zustand ehrlich (#292 und #293
  geliefert, #294-#297 offen) — der ci_pinning-Guard pinnt genau diesen
  Stand und laesst weder „Complete“ noch „Delivered“, solange Workstreams
  offen bleiben. Siehe [docs/m8-api-contract.md](docs/m8-api-contract.md)
  und [docs/regression-testing.md](docs/regression-testing.md).

- feat(diagnostics): **Crashreport wie in OBS — *Help → Crash reports → Upload
  previous crash report* — ohne Token und ohne Auto-Filing.** Der
  Settings-Knopf aus #299 half nur bei *abgefangenen* Fehlern: bei einem
  Panic ist die App tot, bevor irgendetwas kopiert werden kann. Ein Upload im
  Moment des Absturzes ist hier aber **strukturell** unmoeglich — das
  Release-Profil ist `panic = "abort"`, der Hook laeuft noch, aber der
  Prozess ist weg, sobald er zurueckkehrt. Die Kette ist deshalb bewusst
  geteilt:
  - Der Panic-Hook (erstes Statement in `main()`) schreibt **synchron** einen
    Record nach `Rivulet/crashes/` — Panic-Stelle, Nachricht, Zeitstempel —
    und rotiert auf die neuesten fuenf, damit eine Crash-Schleife die Platte
    nicht fuellt. Die Records liegen bewusst neben `logs/`, damit die
    Log-Retention einen noch nicht gemeldeten Absturz nicht loeschen kann.
  - Der naechste Start liest sie beim Start und aktiviert den Menuepunkt; ist
    nichts da, ist er ausgegraut und sagt das.
  - Ein Klick haengt den Record als `RIVULET CRASH`-Block an das Log, geht
    damit durch dieselbe Redaktion wie alles andere und wird danach geloescht
    — ein erledigter Absturz wird nicht noch einmal angeboten.
  - **Ausgeliefert wird kein Upload-Ziel.** `CrashReportSink` ist die Naht,
    die ein spaeter gepruefter Transport benutzt (nach dem Telemetrie-Sink-
    Muster, getestet, von niemandem verdrahtet). Ohne Sink landet der
    redigierte Report wie bisher in der Zwischenablage plus vorbereitetem
    Issue; mit Sink liefert dessen URL, die kopiert statt geoeffnet wird, und
    ein fehlgeschlagener Upload faellt auf den manuellen Weg zurueck, statt
    einen Upload zu behaupten, der nicht stattgefunden hat.
  Tests: 16 in `crash_record.rs` (Persistenz, Rotation, Fingerprint,
  Redaktion, Hook, Sink), 5 GUI-Tests fuer Menuepfad, Sink, Fallback und
  Nicht-Persistenz, dazu ein CI-Guard, der einen verdrahteten Sink im
  ausgelieferten Build verhindert. Siehe [docs/logging.md](docs/logging.md).

- docs(m8): **M8 „Embeddable Engine & API" eroeffnet — sechs
  Workstream-Issues, und ein ehrlicher Befund zum Ist-Zustand statt eines
  Etiketts allein.** Das Meilenstein existierte auf GitHub, hatte aber
  **null Issues** und stand in README und Quality-Gate auf „Planned" —
  es war nie wirklich eroeffnet worden. Der Aufruf „In progress" ist
  trotzdem heikel: bei **null** gelieferten Workstreams behauptet er
  Fortschritt, den niemand zeigen kann, und das ist schlechter als
  „Planned", weil ein Leser daraus schliesst, es arbeite jemand dran. Genau
  die Spiegelbahn zu M7, wo drei Dokumente das Gegenteil des Status
  behaupteten. Deshalb ist der Oeffnungszustand **belegt** festgehalten und
  gepinnt, nicht nur beschriftet:
  - **[#292](https://github.com/thoser666/Rivulet/issues/292)** —
    stabilisierte oeffentliche API: `#![warn(missing_docs)]`,
    crate-spezifische Typen, semver-Politik, Deprecation-Pfad, und pro
    Handle dokumentierte Thread-Safety-/Lifecycle-Zusagen
  - **[#293](https://github.com/thoser666/Rivulet/issues/293)** —
    `rivulet-core/examples/` mit sechs Beispielen (Aufnahme, Stream,
    Dual-Output, Encoder-Wahl, Frame-Streaming, Downstream-Smoke), die in
    CI **ausgefuehrt** werden, nicht nur gebaut
  - **[#294](https://github.com/thoser666/Rivulet/issues/294)** —
    In-Process-Capture-API: eine fremde Crate nimmt eine Aufnahme ohne
    Start der App auf; Konfigurationsfehler scheitern **vor** dem ersten
    Frame typisiert und benannt
  - **[#295](https://github.com/thoser666/Rivulet/issues/295)** —
    `detect_available_encoders()` und Fallback als abfragbare API mit
    maschinenlesbarem Grund statt Log-Parsing
  - **[#296](https://github.com/thoser666/Rivulet/issues/296)** —
    Capture-Backends hinter **einem** stabilen Trait (xcap, PipeWire,
    Metal/WGC) mit expliziten Thread-Safety-Zusagen
  - **[#297](https://github.com/thoser666/Rivulet/issues/297)** — Exit-
    Evidenz: Downstream-Consumer-Smoke-Test, Docs-Build, Beispiel-Matrix,
    oeffentliche API-Review und der M8-Abschlussbericht. Startet **erst**,
    wenn #292 geliefert ist; dieser Punkt schliesst das Meilenstein ab,
    er arbeitet nicht darauf zu.
  **Empfohlener erster Schritt: #292.** Er gatet den Rest — Beispiele,
    Capture-Einstiegspunkt und Backend-Traits brauchen alle eine stabile
    Oberflaeche, und eine dokumentierte bewegliche Oberflaeche ist
    weggeworfene Arbeit.
  **Der Ist-Zustand steht als Zahl drin, nicht als Adjektiv:**
    `rivulet-core` ist `0.65.0-alpha.55` — unter semver `0.x` ist jeder
    Minor-Bump breaking, ein externer Konsument kann sich also noch auf
    nichts verlassen; die Crate hat **66 `pub mod` ohne
    `#![warn(missing_docs)]`**, **keine** `examples/`-Krate, und
    Feature-Erkennung ist ueber Log-Zeilen und GUI-Labels erreichbar statt
    ueber die API. Genau das ist die Luecke, die M8 schliesst.
  **Neu gepinnt in `ci_pinning`:**
  `m8_opening_is_pinned_to_the_six_workstream_issues` haelt den
  Ist-Zustand fest — beide Flaechen muessen „In progress" sagen und
  duerfen **weder** „Planned" **noch** „Complete" behaupten; dasselbe gilt fuer
  „Delivered“, solange Workstreams offen bleiben. Alle sechs Issues muessen
  in README **und** Gate genannt sein, und die Checkbox-Liste muss zur
  Issue-Liste passen (6 = 6): #292 und #293 sind abgehakt (geliefert),
  #294-#297 bleiben offen — ein vorzeitiges [x] bei den offenen
  Workstreams oder ein zurueckgesetztes [ ] bei #292 schlaegt hier fehl.
  Der empfohlene erste Schritt bleibt #292. Dazu die negativen Seiten: keine unbelegte
  „gate passed"-Aussage neben offenen Issues, und #297 traegt seine
  Abhaengigkeit von #292 sichtbar mit sich. Alle Negativproben feuern.
  Das Gate bleibt ausdruecklich **offen** — kein Kriterium ist bisher als
  erfuellt ausgewiesen.
- feat(diagnostics): **Crashreport als kopierfertiger Bugreport — Settings
  → Crash report.** Bisher gab es Crashdiagnostik nur manuell: Tageslog
  finden, Crash-Block plus ~50 Zeilen herauskopieren, Secrets und Pfade
  selbst entfernen, Issue von Hand formulieren. Die Prozedur stand in
  `docs/logging.md`, aber nichts hat sie abgenommen. Der neue Knopf
  erledigt genau diesen Schritt **lokal**: er liest das heutige Log, zieht
  die `RIVULET CRASH`-Bloecke samt Kontext heraus, **redigiert**,
  kopiert das Ergebnis in die Zwischenablage und oeffnet ein bereits
  ausgefuelltes GitHub-Issue.
  **Rivulet sendet selbst nichts.** Kein Token, kein Endpunkt, kein
  Hintergrund-Sender — was das Geraet verlaesst, ist nur das, was der
  Nutzer selbst einfuegt. Das ist der entscheidende Punkt: ein
  Crashlog ist genau die Datenmenge, die nicht ungefragt hochgeladen
  werden darf, und ein "Issue automatisch melden" braucht ein
  Personal-Access-Token in der App. Die Auslieferungsform ist deshalb
  **Zwischenablage plus vorbereiteter Issue-Entwurf**, nicht Auto-Filing
  (die bewusst zurueckgestellte Alternative bleibt in `docs/telemetry.md`
  als undokumentierter Follow-up stehen).
  **Redaktion ist nicht optional und nicht still.** Es gibt keine
  oeffentliche Funktion, die einen unredigierten Report zurueckgibt; der
  einzige Einstieg ist `build_report`, und der redigiert immer.
  Jede Ersetzung wird **gezaehlt und im Report ausgewiesen**
  (`stream URLs redacted: 1`, `home paths redacted: 3`) — stille
  Bereinigung wuerde den Nutzern beibringen, das Tool habe sauber
  aufgeraeumt. Abgedeckt: `rtmp(s)`/`rtmpt`-URLs, **`srt://` samt
  Passphrase im Query**, das Home-Verzeichnis und der Benutzername.
  Die Pfadredaktion ist **segmentbewusst**: `/home/thouser` ist ein
  Praefix von `/home/thouser2`, und eine naive Ersetzung wuerde daraus
  `<user>2/file.mp4` machen — der Report wuerde dann einen Pfad
  beschuldigen, den es nie gab, was schlimmer ist als keine Redaktion.
  **Ein leeres Log wird als leer gemeldet**, nicht als Erfolg: ohne
  Crash-Block sagt der Report das und bittet um Beschreibung, statt
  einen Log-Dump ohne Defekt zu liefern. Die Windows-Startup-Variante
  (`RIVULET PRE-RUST DIAGNOSTIC` statt `RIVULET CRASH`) bleibt
  auffindbar. Begrenzt auf 3 Bloecke und 24 000 Zeichen, vom Ende
  her abgeschnitten — ein Runaway-Log darf keinen Paste erzeugen, den
  keine Issue-Box annimmt.
  **Tests:** 15 im neuen Modul (`rivulet-core/src/crash_report.rs`) und 4
  im Dock. Neu gepinnt in `ci_pinning`:
  `crash_report_stays_local_and_redacted` haelt das **Privacy-Versprechen
  an den Code** — kein `ureq`/`reqwest`/Socket im Modul, kein
  `GITHUB_TOKEN` in der GUI, kein unredigierter Ausstieg, genau **eine**
  Drain-Stelle (sonst öffnet sich der Browser in jedem Frame erneut), und
  die Doku muss „Rivulet transmits nothing" sagen, während die manuelle
  Prozedur als Fallback dokumentiert bleibt. **Dreizehn Negativproben**
  feuern alle.

- test(core): **Frame-Budget-Gate misst den Producer-Pfad statt des
  Schedulers** — `routed_push_stays_below_the_frame_budget_when_paced` ist auf
  einem gesunden Windows-Runner mit p99 8,756 µs gegen ein 5,000-µs-Budget
  rot gelaufen, waehrend es lokal 8/8 durchlief. Ursache: der Harness-Thread
  selbst wird deschedult, und *eine* verzoegerte Runde landet als Einzelprobe
  von ~8,7 ms unter lauter ~30-µs-Proben. Ein Perzentil ueber Rohproben
  misst damit die Scheduler-Vorlage des Runners, nicht den Producer-Pfad.
  **Der Fix reduziert auf das Minimum pro Source-Slot ueber die gepacten
  Runden** (`per_source_min_percentile`), bevor die Perzentile gebildet werden.
  Eine Verzoegerung kann nur *eine* Runde anheben, nie alle 60, also ist das
  Minimum die am wenigsten kontaminierte Schaetzung. Das **stellt den
  uebersteuerten Push aus #276 nicht wieder her**: der Harness schiebt
  weiterhin genau einen Frame pro Source und 10 ms. Es waere naheliegend,
  "mehr Proben" durch mehrere Pushes pro Periode zu gewinnen — das ist genau
  der Bug, den der Pacer verhindert, deshalb ist die Rundform im `ci_pinning`
  Guard mitgepinnt. **Das Budget bleibt unveraendert** — der Schaetzer hat
  sich geaendert, das Gate nicht.
  **Der ehrliche Trade-off:** eine Regression, die nur eine *Minderheit* der
  Runden trifft, liegt unter diesem Schaetzer — genauso wie das
  Scheduler-Rauschen, das den Test unbrauchbar gemacht hat. Beide Richtungen
  sind gepinnt: der eine deschedulte Round muss absorbiert werden, eine
  Regression in *jeder* Runde muss das Budget weiterhin reißen
  (`per_source_min_absorbs_a_single_descheduled_round_but_not_a_real_regression`).
  Die Minderheits-Regression deckt stattdessen das Sustained-CPU-Fenster im
  Haupt-Harness. Die Per-Source-Minima landen als
  `audio_push_per_source_min_us` im Report-JSON, damit ein Lauf
  nachpruefbar ist statt geglaubt werden muss.
  Zehn Negativproben auf den Guard und fuenf auf die Statistik selbst greifen
  alle — darunter der Push-Burst, der zurueck auf #276 wuerde.
- feat(chat): **YouTube kann jetzt ueber die offizielle Live-Streaming-API
  senden — die Doku behauptete es seit langem, der Code konnte es nicht**
  (Issue #100, M10 Platform-Compliance-Baseline). `send_message` auf einem
  YouTube-Konto gab konstant `false` zurueck, `can_send` schloss die
  Plattform hart aus, und es gab weder Quota-Budget noch `parentId` —
  waehrend README und das M10-Gate den offiziellen Sendepfad als erledigt
  fuehrten. Der Innertube-Poller kann per Konstruktion nicht schreiben
  (`get_live_chat` hat keine Schreibseite); die fehlende Haelfte ist jetzt
  die dokumentierte API: `liveChatMessages.insert` mit
  `snippet.liveChatId`, `snippet.type=textMessageEvent` und
  `snippet.textOriginal`, als `Authorization: Bearer` plus `?part=snippet&key=`,
  Body form-urlencoded — und **Antworten echten Thread**, weil
  `snippet.parentId` die Message-Id aus `ChatMessage.id` durchreicht.
  **Drei Eingaben, sonst Observer-Modus:** OAuth-Token (Scope
  `youtube.force-ssl`), Data-API-Key und die `liveChatId` des laufenden
  Broadcasts. Beide Secrets liegen im Vault (zweiter Slot neben dem Token,
  `ChatTokenStore::save_api_key`/`load_api_key`), die `liveChatId`
  persistiert im Kanal-Feld. Fehlt eine, bleibt der Worker beim Lesen und
  meldet es im Dock statt still zu scheitern — `can_send()` fragt jetzt den
  Worker, nicht mehr eine Plattform-Blackliste.
  **Quota wird lokal vorher verbraucht, nicht hinterher von Google
  abgelehnt:** `insert` kostet ~200 der 10 000 Einheiten/Tag, also **~50
  Sendungen/Tag**. `YouTubeQuota` zaehlt das mit injizierbarer UTC-Uhr,
  `try_acquire` verweigert die 51. Sendung, `roll_day` setzt an der
  Tagesgrenze zurueck. Ein Server-Refusal (`quotaExceeded`,
  `dailyLimitExceeded`, `rateLimitExceeded`) wird als *Quota* klassifiziert
  und pinnt das Konto fuer den Rest des UTC-Tags auf read-only — dafuer muss
  der Body lesbar bleiben, also laeuft der ureq-Agent mit
  `http_status_as_error(false)`; sonst waere ein erschöpftes Budget nicht von
  einem kaputten Token zu unterscheiden.
  **Der Drossel-Fenster-Fehler von nebenan mitkorrigiert:**
  `rate_limit::youtube_default()` stand auf `window_secs: 86_400` (1 Sendung
  pro Tag) bei einer Werbung von ~50/Tag — der Default war also **zehnmal
  strenger als dokumentiert**; jetzt `1_728` s, exakt 50/Tag, und die
  bestehende Nadel im `ci_pinning`-Guard vergleicht ihn mit
  `YouTubeQuotaConfig::documented().sends_per_day()`, damit die beiden Zahlen
  nicht mehr auseinanderlaufen koennen.
  **Credentials bleiben unsichtbar:** `YouTubeSendCredentials` hat einen
  manuellen `Debug` (`<missing>` / `<set: N chars>`), alle Log-Zeilen des
  Sendepfads sind statischer Text (CodeQL `rust/cleartext-logging`), und das
  Dock zeigt eine **✓/✗-Auth-Matrix je Konto** (Praesenz, nie ein Wert) —
  samt getrenntem Quota-Hinweis ("YouTube ist heute Nur-Leser"), damit eine
  verbrauchte Quote nicht als fehlende Konfiguration missverstanden wird.
  **Tests:** 28 in `youtube_chat` (Insert gegen lokalen HTTP-Listener mit
  Methoden-, Header-, Key- und Encoding-Pruefung; `parentId`-Threading;
  Quota-Stopp, UTC-Tageswechsel, Refusal-Klassifikation; Observer-Fallback
  fuer jede unvollstaendige Eingabekombination; Maskierung), 5 neue in der
  Fassade (YouTube-Sendepfad, Matrix ohne Werte, halbkonfiguriert =
  read-only, Budget < ein Insert = read-only ohne erfundenen Config-Fehler)
  und 3 im Dock. Neu gepinnt in `ci_pinning`:
  `youtube_official_send_path_is_quota_accounted_and_masked` haelt die
  README-/Gate-/Doku-Aussage an den Code — inklusive Negativnadel gegen die
  alte Plattform-Blackliste im Sende-Input. Doku in
  [`docs/twitch-chat.md`](docs/twitch-chat.md) um einen eigenen Abschnitt
  "YouTube official send path" (Endpunkt, Body, Quota, Observer-Fallback,
  Credential-Hygiene) ergaenzt; die veralteten Read-only-Zusaenge in
  Featureliste, Setup und Testabschnitt sind korrigiert.
- docs(m7): **M7-Abschlussbericht — "Automation & Determinism" ist
  funktional fertig (Conditional Pass)** — alle sieben Workstream-Issues
  (#186–#192) sind geschlossen und gemergt, aber drei Dokumente behaupteten
  das Gegenteil: `docs/m7-automation.md` fuehrte im Status-Header weiter
  "Planned — none started" und empfahl #186 als "recommended first
  implementation step", das Quality-Gate `**Status: Planned**` mit #192
  als "open", und die README-Meilensteinspalte stand auf "In progress
  (CLI MVP shipped)". Wer nur die Roadmap gelesen hat, konnte schliessen,
  das Meilenstein habe nicht begonnen. Korrigiert und belegt:
  **Neu**
  [`docs/m7-automation-completion-report.md`](docs/m7-automation-completion-report.md)
  mit Summary, Lieferuebersicht je Workstream (PR-Nummern, ci_pinning-Guards),
  Gate-Kriterien-Tabelle, Findings und Decision — nach dem Muster von
  `docs/m6-creator-toolkit-completion-report.md`.
  **Zwei Findings ehrlich zugewiesen statt weggeredet:** F-M7-001
  (Release-Artefakte sind *auditiert und download-verifiziert*, aber nicht
  *gemessen bit-reproduzierbar* — es gibt keinen Rebuild-and-compare-Job;
  neu: [#288](https://github.com/thoser666/Rivulet/issues/288)) und
  F-M7-002 (`rivulet stream` war explizites Non-Goal; die CLI-Oberflaeche
  ist inzwischen bewiesen, der Subcommand unblocked, aber nicht
  ausgeliefert — neu:
  [#289](https://github.com/thoser666/Rivulet/issues/289)). Signaturpruefung
  steht bewusst *nicht* als Finding: sie ist secret-gegated und haengt an
  [#50](https://github.com/thoser666/Rivulet/issues/50).
  **Neu: Gate `m7_completion_report_is_linked_and_records_follow_ups`**
  in `ci_pinning` — es pinnt nicht nur Existenz und Links des Berichts,
  sondern die stale Statusaussagen selbst: Spec-Header ohne "Planned",
  Gate-Sektion mit "Status: Complete" und **allen sieben**
  Workstream-Notizen, README-M7-Abschnitt ohne offene Checkbox und mit
  Complete-Status, Roadmap-Zeile nicht mehr "In progress", Parity-Tabelle
  ohne "copy/paste open", jede F-M7-Zeile mit Tracking-Issue in derselben
  Tabellenzeile und **kein** unbedingtes "gate passed" neben vergebenen
  Follow-ups. Der Bericht selbst nennt 1137 Core-Lib-Tests und 116
  Pinning-Tests als Beleg.

- ci(release): **SHA256SUMS aus einem getesteten Skript, plus echte
  Post-Publish-Verifikation** (Issue #190, M7 W4) — die Manifest-Erzeugung
  gab es bereits, aber als **zweimal kopierte** Inline-Pipeline
  (`find | sort | xargs sha256sum`, einmal in `ci.yml`, einmal in
  `release.yml`). Zwei Kopien einer Shell-Pipeline, die niemand testen kann,
  sind eine zu viel; jetzt liegt sie in `scripts/release-manifest.py` —
  **deterministisch** (Eintraege nach Pfad sortiert, `sha256sum`-kompatibles
  `<digest><zwei Leerzeichen><name>`, LF) und vor allem **verifizierbar**,
  was vorher gar nicht ging: `verify` prueft in **beide** Richtungen — jede
  gelistete Datei muss existieren und zum Digest passen, und jede Datei im
  Baum muss gelistet sein. Die zweite Richtung ist die wichtige: ein Manifest,
  das ein Artefakt stillschweigend auslaesst, veroeffentlicht es ohne
  Integritaetsabdeckung, und niemand weiter unten wuerde es merken.
  **Der Manifest-Umfang, praezise:** die Release haengt neben dem
  `release-assets/*`-Glob fuenf Doku-Assets per Pfad an
  (`docs/opengraph.png` und Verwandte). Die sind kein Build-Output und stehen
  nicht im Manifest -- und weil `gh release download` *jedes* Release-Asset
  holt, schliesst die Verifikation genau diese fuenf aus. Ohne diesen
  Ausschluss haette der neue Job **jedes** Release mit vier falschen
  "present but not listed"-Meldungen rotgemeldet; das ist beim Nachbauen des
  echten Download-Layouts aufgefallen und ist jetzt als Fall 10 im Self-Test
  festgeschrieben. Die Ausschlussliste wird im Guard gegen den `files:`-Block
  beider Workflows gepinnt, kann also nicht still auseinanderlaufen.
  **Neu: der `verify_release`-Job** in `release.yml` und `ci.yml`. Er laedt die
  bereits veroeffentlichte Release per `gh release download` herunter und
  prueft sie — nicht das Staging-Verzeichnis, das der Release-Job gehasht
  hat, denn die relevante Frage lautet "was wuerde ein Nutzer tatsaechlich
  herunterladen?". Ein abgeschnittener oder ersetzter Upload ist so der
  einzige Fall, der auffaellt.
  **Ehrliche Abweichung:** Signaturen werden nur geprueft, wenn die Release
  eine wirklich mitbringt. Signieren ist secret-getaktet, also melden
  unsignierte Alpha-/Tag-Builds das explizit, statt so zu tun, als waere
  etwas geprueft. Nichts behauptet eine Signaturpruefung fuer eine Signatur,
  die es nicht gibt.
  **Und die Grenze, die nicht wegdefiniert wird:** kein veroeffentlichter
  Installer ist derzeit **bit-reproduzierbar**. ZIP-Container speichern
  mtimes, squashfs ebenso, das DMG einen Erstellungszeitstempel, WiX vergibt
  beim Harvesten automatische Komponenten-GUIDs. Inhaltlich sind sie
  deterministisch, bitweise nicht. Die Matrix steht mit Begruendung pro Kanal
  in `docs/release-platforms.md` — inklusive der Kanaele, bei denen nur das
  *Manifest* deterministisch ist (Scoop, Chocolatey, WinGet, AUR).
  **Tests:** `scripts/release-manifest.py --self-test` laeuft im *lints*-Job bei
  jedem Push (20 Assertions: Determinismus, Tamper-Erkennung, Abdeckung jedes
  Files, verschachtelte Pfade, Namen mit Leerzeichen, fehlerhaftes Manifest,
  der vollstaendige Release-Ablauf samt seiner Gegenseite,
  leerer Baum, exaktes `sha256sum`-Zeilenformat). Acht **Mutationsproben**
  belegen, dass jede Zusage des Self-Tests auch greift — inklusive der
  Sortier-Zusage, die man nicht durch blosses Entfernen von `sorted()`
  nachweisen kann, weil manche Dateisysteme bereits sortiert aufzaehlen. Der
  `ci_pinning`-Guard pinnt die Verdrahtung in beiden Workflows und die
  Updater-Konstante `CHECKSUMS_ASSET_NAME`, per acht weiteren Negativproben
  abgesichert.

- ui(game-detect): **selbst gezeichnete Launcher-Marken im Szenen-Geraete-Picker**
  — die Sektionen des Pickers tragen jetzt je eine eigene, von Rivulet
  gezeichnete Marke (Balken, Chevrons, Ring, Raute, Sechseck, Blueten; fuer
  die Heuristik ein Fensterrahmen), gemalt mit eguis Painter statt als
  eingebettetes Bild.
  Ausdruecklich **nicht** die Logos der Stores, und das ist eine
  Lizenzentscheidung: Epics *Trademark Usage Guidelines (Non-Licensee)*
  untersagen die Logo-Nutzung "without express written permission", und
  Valves Steam Branding Guidelines verlangen, dass das Logo "stand alone and
  may not be combined with any object, including but not limited to other
  logos" — eine Reihe Store-Logos verstoesse also genau dagegen. Blizzard,
  EA und CD PROJEKT gate ihre Logos ebenfalls. Damit verteilt Rivulet keine
  Fremdmarke, es liegen keine Binaer-Assets im Repo, die Marken bleiben bei
  jedem DPI scharf und der Guard
  `launcher_marks_are_self_designed_and_embed_no_vendor_logos` laesst jeden
  Versuch scheitern, ein echtes Logo-Asset einzubinden.
  Die Einfaerbung ist markennah, aber bewusst dunkel und entsaettigt, damit
  die Stores unterscheidbar bleiben, ohne ihre Marke nachzuahmen. Fuenf neue
  Tests sichern ab, dass jeder Launcher eine **eigene** Marke hat (ein neu
  hinzugefuegter `LauncherKind` ohne Marke faellt durch), dass sich keine zwei
  Launcher eine Form oder Fuellfarbe teilen, dass die Heuristik keine
  Store-Marke bekommt und dass das Zeichnen auch bei entarteten Rechtecken
  nicht panickt. 11 Negativproben verifiziert, darunter ein simuliertes
  `steam_logo.png`.
  Geprueft ist ausschliesslich, dass die Zeichenbefehle die erwarteten Shapes
  erzeugen und nicht ueber ungueltige Rechtecke panicken - egui bietet keine
  oeffentliche Shape-Rueckfrage, und die UI-Tests dieses Repos sind bewusst
  Quelltext-Vertraege statt Pixelvergleiche.

- feat(game-detect): **Steam-Erkennung laeuft jetzt auch auf Linux — ueber
  die XDG-Pfade statt ueber die Registry** — `game_detection.rs` war bis
  hierher faktisch windows-only: alle fuenf Discovery-Helfer
  (`steam_root`, `epic_app_data_path`, `registry_game_entries`,
  `origin_local_content`, `ea_app_local_content`) waren
  `cfg(target_os = "windows")` mit `None`-Stubs, also lieferte
  `list_installed_games()` auf Linux konstant nichts und der Picker blieb bei
  der Fenstergroessen-Heuristik. Steam ist der einzige Launcher, dessen
  Installationsquelle *keine* Registry ist: `steam_root()` fragt jetzt
  `$XDG_DATA_HOME/Steam` (Default `~/.local/share/Steam`), dann die
  Desktop-Entry-Aliase `~/.steam/steam` und `~/.steam/root` und zuletzt den
  Flatpak-Baum `~/.var/app/com.valvesoftware.Steam/data/Steam` ab — erster
  existierender Kandidat gewinnt. **Probing statt Merging ist Absicht:** die
  `~/.steam`-Eintraege sind Symlinks auf dieselbe XDG-Directory, ein
  Zusammenfuehren wuerde dieselben Spiele doppelt aufzaehlen. Ein
  `$XDG_DATA_HOME` wird nur dann verwendet, wenn es ein **absoluter** Pfad
  ist — so verlangt es die Base Directory Specification; leere und
  relative Werte fallen auf `~/.local/share` zurueck. Alles unterhalb der
  Wurzel (`libraryfolders.vdf`, `appmanifest_*.acf`, `rank_candidates`) ist
  derselbe Code wie unter Windows, ein Linux-Nutzer bekommt also echte
  `game:steam:<appid>`-Identitaeten.
  **Konstruiert fuer Testbarkeit auf jeder Plattform:** die XDG-Aufloesung
  und die Kandidatenliste sind portable, reine Funktionen (`xdg_data_home`,
  `steam_roots`), nur das `cfg(not(windows))`-`steam_root()` ist Glue mit
  drei Zeilen. So ist das Linux-Layout von einer Windows-Developerkiste und
  in CI verifizierbar, statt in einem `cfg`-Zweig zu verstecken — die
  bekannte Falle, dass lokales Clippy Nicht-Windows-Stubs gar nicht prueft.
  **Konfidenz-Obergrenze auf Linux: `Score::Medium`, nicht `High`.** Der
  `Running = 1`-Registrywert hat dort keine Entsprechung; die einzige
  portable waere Steam's `SteamAppId` in der Startup-Umgebung eines anderen
  Prozesses — genau die Prozessinspektion, die #239 ausschliesst. Der
  `ci_pinning`-Guard verbietet dafuer die procfs-Einstiegspunkte, damit die
  Obergrenze nicht stillschweigend weggebrochen wird.
  **Scope bewusst klein gehalten:** Epic, GOG, Origin/EA app und Battle.net
  bleiben Windows-gegated — ihre Manifeste sind Registry-basiert, und zu
  ihren Linux-Ports fand ich kein Layout, das ich verifizieren statt raten
  konnte. Lutris (`$XDG_CONFIG_HOME/lutris/games/*.yml`) ist als naechster
  Kandidat belegt und waere der eine Weg, unter Linux auch GOG-/Epic-Titel
  zu erfassen.
  7 neue Unit-Tests (39 im Modul) plus ein Guard-Abschnitt mit **9
  Negativproben**, darunter gegen eine zurueckgebauten Root-Probe und gegen
  eingeschmuggelte Prozessinspektion.
- feat(game-detect): **Steam-Spiele ranken jetzt auch ueber ihr
  Installationsverzeichnis auf `Score::Medium`** — Steam schreibt in
  `appmanifest_*.acf` **kein** `LaunchExecutable`, das Epic und Battle.net
  veroeffentlichen. Damit blieb die Executable-Liste eines Steam-Spiels
  leer und ein Fenster mit dem Binarnamen im Titel (`hl2.exe`,
  `Cyberpunk2077.exe`) blieb ein rohes Heuristik-Fenster statt auf die
  Manifest-Identitaet aufgeloest zu werden. `scan_steam_executables()`
  liest jetzt die `.exe`-Dateien des aufgeloesten Installationsverzeichnisses
  (`installdir` → `steamapps\common\<installdir>`) plus eine
  begrenzte Zahl Unterordner, sortiert und dedupliziert.
  **Bewusst lazy, nicht eager:** `list_installed_games_in_library()` loest nur
  den Pfad auf und fasst den Install-Baum nicht an — sie laeuft im
  GUI-Thread. `detect_running_game()` rankt erst nach den kostenlosen Signalen
  (Steam-Registry `Running = 1`, Anzeigenamen) und fuehrt `enrich_executables()`
  nur dann aus, wenn ein Heuristik-Fenster unerklaert bleibt. Gemessene Kosten
  der eager-Variante: **3,3 s bei 120 Spielen** im GUI-Thread; lazy plus
  Session-Cache (`STEAM_EXECUTABLE_CACHE`) zahlt das hoechstens einmal pro
  Verzeichnis und meist gar nicht.
  **Zwei harte Grenzen:** max. **32** Executables pro Spiel (ein Ordner
  enthaelt oft hunderte `.exe` — Redist-Runtimes, Launcher, Anti-Cheat-Stubs
  — von denen keines ein Top-Level-Fenster besitzt) und max. **8**
  Unterordner (Steam-Spiele legen ihren Einstiegspunkt oft eine Ebene tiefer
  ab, ein rekursiver Lauf ueber 100 GB lohnt aber nicht fuer einen
  Titelvergleich).
  **Trade-off:** ein zur Laufzeit installiertes Spiel behaelt eine leere
  Liste, bis der Cache verworfen wird; `rescan_steam_executables()` ist der
  explizite Weg und leert zusaetzlich die Listen, weil `enrich_executables()`
  bereits gefuellte Listen bewusst ueberspringt.
  6 neue Unit-Tests gegen eingecheckte Fixtures, Guard in `ci_pinning`
  (`launcher_game_detection_surface_is_pinned`) per **7 Negativproben**
  abgesichert — u. a. gegen die Wiedereinfuehrung des Scans auf dem
  Katalog-Build-Pfad.
- feat(game-detect): **Epic, GOG, Origin/EA app und Battle.net erkannt —
  Foreground-Matching schliesst Slice 4** — Rivulet listete „Games" nur
  ueber eine Fenstergroessen-Heuristik und konnte ein Spiel nicht von einem
  grossen Browserfenster unterscheiden. Nach dem Steam-Slice (#240) sind
  jetzt **alle fuenf** Storefront-Launcher abgedeckt, und die Slices 2-4 des
  Issues #239 sind erledigt:
  **Epic** aus den JSON-Manifests `Data\Manifests\*.item`
  (`AppName`/`DisplayName`/`InstallLocation`/`LaunchExecutable`, beide
  Manifest-Generationen inkl. verschachteltem `AppPath`),
  **GOG** aus `HKLM\...\WOW6432Node\GOG.com\Games` (`gameID`, `name`,
  `path`, `exe`, case-insensitive, Subkey-Name als id-Fallback),
  **Origin** aus `%ProgramData%\Origin\LocalContent\<Game>\*.mfst`
  (`&id=` **und** die aeltere `origin2://game/<id>`-Form) sowie die
  **EA app** unter `%ProgramData%\EA Desktop\LocalContent` — mit eigenem
  `game:eaapp:`-Namespace, damit eine migrierte Bibliothek ihre
  Geraete-Ids behaelt — und **Battle.net** aus
  `HKLM\...\Blizzard Entertainment` (Titelschluessel dienen als Id *und*
  Anzeigename).
  **Slice 4:** Launcher ohne publiziertes „running"-Signal (Epic, GOG,
  Origin/EA, Battle.net) ranken jetzt ueber **Foreground-Matching** auf
  `Score::Medium`, statt als roher Fenstertitel zu erscheinen. Der Vergleich
  ist bewusst exakt nach Normalisierung (Case, `- Steam`, ` :: …`-Dekorationen,
  Satzzeichen), damit `Diablo II` niemals `Diablo IV` trifft — genau die
  Verwechslung, an der eine Grossbuchstaben-/Substring-Heuristik scheitert.
  Das gesamte Ranking liegt jetzt in der reinen Funktion
  `rank_candidates(installed, running_app_ids, windows)`; nur
  `detect_running_game()` macht noch I/O. Damit ist die
  Konfidenz-Reihenfolge `High > Medium > Low` **ohne installierten Launcher
  und ohne laufendes Spiel** testbar — 22 neue Unit-Tests gegen
  eingecheckte Fixtures.
  **Ein Bug dabei gefunden und behoben:** `GameIdentity::device_id()`
  vergab fuer heuristische Fenster `game:heuristic:<window-id>` und damit
  die bestehende `game:<window-id>`-Konvention gebrochen, die jedes bereits
  persistierte Szenen-Quellgeraet stillschweigend um-idifiziert haette. Der
  Test dafuer steht jetzt im `ci_pinning`-Guard.
  **GUI:** der Szenen-Geraete-Picker gruppiert nach Launcher (Steam, Epic,
  GOG, Origin, EA app, Battle.net) mit lokalisierten Ueberschriften EN+DE;
  die rohen Heuristik-Fenster bleiben unter **„Other windows" /
  „Sonstige Fenster"** als Fallback erreichbar.
  **Privacy unveraendert:** weiterhin nur lokale Registry-Keys und
  Manifest-Dateien, kein Storefront-API, kein Transport, kein
  `ReadProcessMemory`. Jeder Launcher wird unabhaengig gelesen — fehlt er
  oder ist sein Ordner umgezogen, liefert er nichts und die uebrigen
  Launchers bleiben sichtbar.

- ci: **Stale-Pin-Drift jetzt in der regulären CI sichtbar, nicht erst nachts** —
  der Pin-Checker lief bisher nur im Nightly (einmal täglich 02:17 UTC), ein
  verrutschter Pin fiel also erst nach bis zu 24h auf — praktisch erst, wenn
  jemand den roten Nightly-Lauf liest. Genau das war beim Roll-Branch-Pin
  `dtolnay/rust-toolchain@stable` der Fall, der den Nightly zweimal binnen
  drei Wochen rot setzte (#173, 8+ Tage). Neu ruft [ci.yml](../.github/workflows/ci.yml)
  im Lints-Job denselben Checker als **reinen Report** auf
  (`Report stale action pins (advisory)`, `--comment`,
  `| tee -a "$GITHUB_STEP_SUMMARY"`): Drift landet damit in der Step-Summary
  jedes Push/PR, während der Commit, der einen Pin angefasst hat, noch offen
  ist. Bewusst **kein zweites Gate**: der Schritt trägt `continue-on-error: true`
  und setzt weder `--fail-on-major` noch `--fail-on-branch-drift`, damit ein
  Upstream-Commit bei einer fremden Action niemals den PR eines
  Contributors rot färbt. Das Nightly bleibt das einzige fatale Gate — ein
  zweites wäre nur eine zweite Quelle roter Builds. Beide Aufrufe nutzen
  `set -o pipefail`, damit der Exit-Code des Checkers die Pipe überlebt und die
  Step-Summary auch bei rotem Checker geschrieben wird.
  Abgesichert in [ci_pinning.rs](../rivulet-core/tests/ci_pinning.rs) durch
  `stale_pin_checker_runs_on_every_push_as_an_advisory_report`: der Test
  extrahiert den Schritt strukturell (nächster `- name:`) und erzwingt
  Aufruf im `--comment`-Modus, `continue-on-error`, `pipefail` sowie das
  *Fehlen* beider Fatal-Flags — und dass das Nightly-Gate unangetastet bleibt.
  Doku in [ci-action-pins.md](../docs/ci-action-pins.md) um die Tabelle
  „Zwei Aufrufstellen: eines gate't, eines meldet" ergänzt.

- ci: **Nightly wieder grün — veralteter `dtolnay/rust-toolchain`-Pin** — der
  Job „Check for stale action pins" lief seit dem 2. Oktober rot:
  `**1 outdated within major** (of 15)`, `dtolnay/rust-toolchain` @ `stable`.
  Ursache ist kein Defekt im Checker, sondern der Roll-Branch-Pin selbst:
  `dtolnay/rust-toolchain` wird auf den SHA des `stable`-**Branches** gepinnt
  (nicht auf ein Release-Tag), und der Branch ist gerollt — von `6bed0761`
  (3.9.) auf `89b12181` (1.10., „Retry release-server checksum failures" +
  `--force-non-host`). Der Pin damit überall auf den neuen Tip gehoben
  (14 Stellen in 5 Workflows, plus `ci_pinning.rs` und die generierte
  Doku-Tabelle). Die `action.yml`-Diff zwischen beiden SHAs wurde geprüft:
  **keine Änderung an der `inputs:`-Oberfläche**, nur neue `runs:`-Schritte —
  alle Jobs rufen die Action mit `components:`, ein Input-Umbau hätte sie alle
  gebrochen.
  Und weil das **strukturell** so ist — diesen einen Pin kann Dependabot nicht
  aktualisieren (kein Release, nur ein Branch) — wurde die Gate-Logik
  nachgezogen: der Checker wertet einen gerollten Branch-Pin nicht mehr als
  veralteten Pin, sondern meldet ihn als eigenen Status `branch-drift` und
  lässt ihn **informativ**. Das ist keine Abschwächung, sondern die Korrektur
  einer falschen Prämisse: es ist nichts veraltet, denn der gepinnte SHA
  fixiert weiterhin den ausgeführten Action-Code, und die Compiler-Version
  kommt aus `rust-toolchain.toml` (Kanal 1.98.0), nicht aus dem Branch. Bisher
  hat **jeder** Upstream-Push auf `stable` den Nightly rot gesetzt, ohne dass
  irgendetwas kaputt war — zuletzt 8+ Tage (#173), davor derselbe Effekt beim
  CodeQL-Bump (25.–27.9.). Neu: Drift erscheint als ℹ️-Hinweis in der
  Step-Summary, der Job bleibt grün; wer es streng will, übergibt
  `--fail-on-branch-drift`. Die Fatal-Entscheidung liegt jetzt in
  `fatal_count()` und wird von Exit-Code **und** Markdown-Renderer geteilt,
  damit die Step-Summary nicht grün melden kann, während der Job rot ist.
  Nebenbei behoben: ein Branch-Drift-Pin rendert in der Tabelle eine **leere**
  Statuszelle (im roten Nightly-Log sichtbar) — jetzt mit Tip und Label
  („branch drift").
  `ci_pinning.rs` pinnt die neue Semantik (u. a. dass der Nightly
  `--fail-on-branch-drift` **nicht** setzt) per Negativprobe geprüft; die
  Gate-Matrix (9 Fälle: outdated/major/error/drift je mit und ohne Flag)
  läuft grün. Die Doku nennt außerdem den Review-Befehl
  (`git diff <old> <new> -- action.yml`) und die Prüfbedingung („kein
  `inputs:`-Diff").

- test(m6): **Der Resource-Report-Harness ist unter CPU-Last nicht mehr
  flaky** — `m6_resource_report_6_routed_sources_full_filter_chains` fiel auf
  belasteten Maschinen mit `p99 push latency 6258 µs exceeds half the 10 ms
  frame budget` um (reproduziert: 5 Fehlschläge in 8 Läufen bei 100 % CPU).
  Ursache war kein Produktdefekt, sondern ein Messfehler im Harness: die
  Latenz-Schleife drückte alle 4.800 Frames **ohne Taktung** in die
  Pipeline, also **10- bis 44-fach über Echtzeit** (8 s Audio in
  0,18–0,78 s). Die Audio-Zweige sind `is-live=true do-timestamp=true`, die
  Pipeline ist also für Echtzeit-Verarbeitung gebaut; unter dieser
  Überlastung blockierte `appsrc::push_buffer` auf GStreamer-Backpressure,
  bis die sechs AAC-Zweige aufgeschlossen hatten. Gemessen wurde damit die
  **Drain-Zeit der Pipeline**, nicht der Producer-Pfad, den das Gate
  ausweisen will — p50 und p95 blieben stabil bei ~23/~28 µs, nur p99
  schwankte zwischen 95 µs und 6,3 ms. Das Budget selbst bleibt unverändert
  bei 5.000 µs; korrigiert wurde die Messung.
  Die Schleife läuft jetzt über einen `FramePacer` im 10-ms-Raster der
  Frames selbst, im Report als `audio_push_paced_to_real_time` vermerkt.
  Zusätzlich ist die Bereitschaftsprüfung der Ausgabedatei von „existiert
  und ist nicht leer" auf „enthält eine Top-Level-`moov`-Box" umgestellt:
  die alte Prüfung ist schon mit dem ersten `ftyp` erfüllt, lange bevor der
  Muxer die Track-Metadaten schreibt, und konnte den Discoverer auf eine
  halb geschriebene Datei ansetzen — die im Issue #276 gemeldete Variante
  „`found 0` statt 6 Audiospuren". Der Box-Walker läuft über die
  deklarierten Box-Größen, erkennt also auch keine Payload-Bytes, die
  zufällig `moov` buchstabieren.
  Vier neue Regressionstests halten beides fest: zwei für den Pacer
  (überfällige Runden verkürzen die folgende Periode nicht; ein
  deschedulter Thread resynchronisiert, statt verpasste Perioden im Burst
  nachzuholen), einer für den `moov`-Walker und einer als End-to-End-Guard
  über eine echte 6-Quellen-Session. Belegt mit 6 Läufen des gesamten
  Harness bei ~90 % CPU: 0 Fehlschläge. Preis: die Latenzphase dauert durch
  das Echtzeit-Taktung ~8 s statt ~0,2 s, der Harness gesamt ~28 s statt
  ~18 s.

- chore(deps): wasmtime-Familie 48.0.3 → 48.0.5 (Patch-Bump, gleiche Minor-
  Linie) — schließt **sieben** RustSec-Advisories, die die Supply-Chain-Gates
  rot setzten: `RUSTSEC-2026-0321` (WASI-preview-0-`poll_oneoff` umgeht den
  Fuel-Verbrauch), `RUSTSEC-2026-0322` (übermäßiger Host-Speicher bei Gästen
  ohne stdio), `RUSTSEC-2026-0323` (`fd_readdir` kopiert uninitialisiertes
  Struct-Padding in den Gastspeicher), `RUSTSEC-2026-0324` (Gast paniked den
  Host über einen Filesystem-Zeitstempel vor der Epoch auf wasip3),
  `RUSTSEC-2026-0325` und `RUSTSEC-2026-0326` (GC-Heap-Korruption durch falsch
  typisierte Tag-Imports bzw. fehlendes Rooting von GC-Werten über `try_call`)
  sowie `RUSTSEC-2026-0327` (unvalidierte Callback-Ergebnisanzahl bei
  async-gelifteten Komponenten → nativer Stack-Buffer-Overflow).
  `RUSTSEC-2026-0321` ist für Rivulet der Relevanteste, weil er genau das
  per-Call-Fuel-Budget untergräbt, auf das sich `plugin_runtime` verlässt; der
  Bump hebt die bereits vorhandene CVE-Historie der 29 → 48-Reihe fort.

  Die Advisories erschienen in der Nacht zum 3.10.2026 und trafen **jeden**
  Branch einschließlich `develop` — der letzte grüne `develop`-Lauf lag vor
  ihnen. Erkannt durch `cargo audit` / `cargo deny check` (lokal: 7 Fehler vor,
  `advisories ok` nach), nicht durch einen Quelltext-Pin.

  Kein Manifest-Eingriff nötig, die Anforderung `wasmtime = "48.0"` deckt den
  Patch bereits ab: `cargo update -p wasmtime -p wasmtime-wasi` zieht die
  wasmtime-Familie auf 48.0.5, cranelift 0.135.3 → 0.135.5 und
  wit-component/wit-parser 0.254.0 → 0.254.2 (keine Major-Sprünge).
  `packaging/flatpak/cargo/cargo-sources.json` wurde mit
  `packaging/flatpak/generate-cargo-sources.sh` regeneriert — ohne das schlägt
  der Flatpak-Drift-Check (`generate-cargo-sources.sh --verify`) fehl, weil der
  Flatpak-Build offline gegen die gepinnten Crate-Archive baut.

- test(alerts): **Der EventSub-Puppet-Test ist unter Windows nicht mehr
  flaky** — `delivers_notification_from_a_local_websocket_puppet` schlug auf
  belasteten Windows-Runnern in rund 5 % der Läufe fehl (`created: 3` statt 4,
  nach 10 s Wartezeit). Ursache war kein Timing, sondern das Test-Fixture: der
  Pseudo-Helix-Stub akzeptiert auf einem **non-blocking** Listener, und auf
  Windows **erbt der akzeptierte Socket** diesen Modus (Linux nicht).
  `drain_http_request` las deshalb schon `WouldBlock`, *bevor überhaupt ein
  Request-Byte ankam*, wertete das als „Request vollständig", antwortete und
  droppte den Socket — der Client bekam mitten im POST ein RST und zählte ihn
  als fehlgeschlagen. Dieselbe Falle ist in `alerts_webhook` und
  `rivulet-obs-websocket` bereits dokumentiert und behoben; das Fixture hatte
  sie nur nicht übernommen. Gehärtet sind jetzt: Blocking-Modus plus
  Read-Timeout und Wiederholung statt Abbruch bei
  `WouldBlock`/`TimedOut`/`Interrupted` in `drain_http_request`,
  `Connection: close` in der 202-Antwort (kein Socket-Pooling auf einen sofort
  gedroppten Socket), begrenzte Reads in beiden Fixture-Threads (kein `join`
  kann mehr hängen) und eine vom Test gesetzte Stop-Flag statt des Timers „5 s
  nach der ersten Verbindung" — der war **kürzer** als die 10 s, auf die der
  Test wartete, also stoppte der Stub mitunter genau dann, wenn der letzte POST
  noch offen war. Der Stub meldet seine Zähler über einen Kanal zurück und der
  Test prüft sie gegen die Sicht des Clients, statt in einem abgerissenen
  Thread zu panicen, dessen Meldung `let _ = join()` verschluckt hat.
  Nebeneffekt: der Test braucht 0,4 s statt 5 s. Neuer Regressionstest
  `drain_http_request_waits_for_a_slow_split_request` pinnt die Invariante
  (non-blocking Listener, zweigeteilter Request). Belegt mit 40 Läufen des
  Moduls unter 12-facher CPU-Last: 0 Fehlschläge, vorher 2 von 20.

- chore(ci): **Ein offener Code-Scanning-Alert blockiert jetzt `develop`** —
  Alert #85 (`TokenPermissionsID`, high) blieb offen, obwohl CI grün war: der
  ci_pinning-Guard `code_scanning_alerts_are_resolved_and_pinned` ist rein
  statisch und fragt die Alerts-API nie ab, sodass ein Alert erst auffiel, als
  ein Mensch den Security-Tab ansah. Neu ist
  `scripts/check-code-scanning-alerts.py`: es liest die offenen Alerts über `gh api`
  und lässt das Gate fehlschlagen, solange `ALLOWED_OPEN_ALERTS` leer ist — ein
  Dismissal muss damit eine bewusste Code-Änderung plus dokumentierte
  Begründung in docs/security.md sein. Der Job `security_gate` in
  `.github/workflows/security.yml` führt das Skript mit `security-events: read`
  und `--comment` aus (blockierend auf `develop` und im Zeitplan, auf Pull
  Requests nur beratend, weil ein PR die Alert-Liste des Repositories nicht
  auflösen kann); der Self-Test läuft im Pre-Push-Hook mit. Zwei neue
  ci_pinning-Guards scannen jetzt alle 16 Workflows statt einer handgepflegten
  Liste von 11: `every_workflow_file_is_covered_by_the_pinning_guard` (in beide
  Richtungen) und `open_code_scanning_alerts_are_triaged_in_ci`.

  **Korrektur einer falschen Annahme:** der Versuch, #85 durch eine
  Verengung des Schreib-Rechts auf den `promote`-Job zu schließen, ist
  **verworfen**. Der Alert stammt nicht von CodeQL, sondern vom OpenSSF
  Scorecard-Check `Token-Permissions`, und der meldet *jedes* `contents: write`
  — job-level genauso wie top-level (in `checks/evaluation/permissions.go`
  senkt top-level write den Score auf 0, job-level write wird geloggt, erzeugt
  aber trotzdem ein SARIF-Result auf `level: error`). Die Verengung erzeugte
  deshalb zwei neue high Alerts statt #85 zu schließen und ließ den
  `Scorecard`-Code-Scanning-Check fehlschlagen, was den Merge blockierte. Der
  `promote`-Job muss den `weekly-latest`-Tag tatsächlich bewegen, eine korrektere
  Konfiguration existiert nicht; #85 wird als *won't fix* dismissed. Neu ist
  stattdessen der Guard `every_write_scoped_workflow_is_documented_in_security_docs`:
  jeder Workflow mit Schreib-Scope muss in docs/security.md begründet sein.

- fix(core): **Ein totes Stream-Ziel kann keinen Hot-Loop mehr auslösen** —
  `RetryPolicy::new` (rivulet-core/src/reconnect.rs) hat `initial_backoff` auf
  mindestens 100 ms geklemmt, `max_backoff` aber gegen den **ungeklemmten**
  Wert berechnet. Eine aus Null-Dauern gebaute Policy
  (`RetryPolicy::new(5, ZERO, ZERO)`) hatte damit `max_backoff == 0`, und
  `backoff()` klemmte jeden Versuch auf 0 — `retry_at` stand auf 0 und
  `due_retries()` sah den Retry schon beim nächsten Poll als fällig an: der
  Supervisor baute das gescheiterte Sink in einer engen Schleife neu auf, ohne
  jede Pause. Die Policy bildet jetzt erst den Boden (`MIN_BACKOFF`), leitet
  daraus die Obergrenze ab und floor`t zusätzlich das Ergebnis von `backoff()`.
  Vier neue Tests decken den Null-Ceiling-Fall, eine Obergrenze unter dem
  Boden, degenerierte Versuchsnummern und die beobachtete Nutzlast ab (3 davon
  schlagen gegen den alten Code fehl); gepinnt mit dem Guard
  `retry_backoff_is_clamped_before_the_ceiling_is_derived`.

- fix(core): **Ein kaputtes Dateinamen-Pattern panickt nicht mehr und
  entkommt dem Aufnahme-Ordner nicht** — `FileNamePattern` erbt `Deserialize`,
  validiert dabei aber bewusst *nicht* erneut: eine Settings-Datei mit
  fehlerhaftem Pattern muss noch ladbar sein, damit der Nutzer es in der UI
  reparieren kann. `render` (rivulet-core/src/file_management.rs) vertraute
  darauf und panickte über zwei `.expect()` — ein unterminiertes `{` oder ein
  unbekanntes Token ließ den Aufnahmestart **abstürzen** statt eine Datei
  anzulegen. Außerdem wurde der Literaltext unverändert in den Pfad
  geschrieben, ein Pattern `../../pwned` aus einer Datei ließ den Muxer also
  außerhalb des Aufnahme-Verzeichnisses schreiben. `render` ist jetzt total:
  unbrauchbare Platzhalter rendern als ihr eigener Text (ohne Klammern), und
  Literaltext sowie `{date}`/`{time}` laufen durch `sanitize_literal`, das
  alphanumerische Zeichen, `-`, `_` und einen **einzelnen** `.` behält (damit
  `recording.v2` intakt bleibt) und Punktfolgen von zwei oder mehr Punkten
  kollabiert — genau das verhindert `../../`. Fünf neue Tests (4 rot gegen den
  alten Code) plus der Guard
  `recording_filename_patterns_cannot_panic_or_escape_their_directory`; die
  Doku in `docs/recording-files.md` hat eine neue Tabelle mit den gerenderten
  Ausgaben unvalidierter Patterns.

- fix(core): **Der letzte Audio-Track überlebt den TS→MP4-Remux jetzt** —
  der PMT-Pre-Scan (`scan_mpegts_stream_kinds`, rivulet-core/src/container.rs),
  der vor dem Remux-Start die Muxer-Request-Pads vorab belegt, hatte keine
  Testabdeckung (er liest Bytes von Platte). Die neuen
  `container::tests::pmt_scan_*`-Tests bauen einen Transport-Stream synthetisch
  (PAT+PMT in eine Temp-Datei) und deckten dabei einen echten Bug auf:
  `section_length` zählt die Bytes **nach** dem Längenfeld selbst, das
  Section-Ende liegt also bei `3 + section_len`. Der Parser rechnete mit
  `section_len` und zog danach 4 für die CRC32 ab, landete damit drei Bytes zu
  früh und übersprang konsequent den **letzten** Stream-Eintrag — bei einer
  TS-Aufnahme mit Video + N Audiotracks wurden nur N−1 Audiotracks vorab
  belegt, der letzte landete also nicht im MP4. Genau der Fall, den das
  Per-Track-Modell (#242) abstellen sollte. Zusätzlich gepinnt: die letzte
  PMT-Version gewinnt (mpegtsmux schreibt die PMT beim Entstehen der Streams
  neu), jede PID zählt einmal, und Codec-Familien/Private-Stream-Types werden
  korrekt bzw. gar nicht gezählt. Der Parser ist jetzt korrigiert, die Doku in
  `docs/m6-audio-routing.md` beschreibt beide Feinheiten.

- docs(security): **Dependabot-Alert #3 (`glib` `VariantStrIter`-Unsoundness,
  `RUSTSEC-2024-0429`) als unerreichbar begründet und maschinell gepinnt** —
  die Lockfile führt neben dem gepatchten `glib 0.22.8` (über gstreamer 0.25)
  auch das verwundbare `glib 0.18.5`, dessen `Iterator`/`DoubleEndedIterator`-
  Impls einen C-Out-Parameter über `&` statt `&mut` geben: unter Optimierung
  verwirft der Compiler den Schreibzugriff, jeder Aufruf verletzt dann die
  `CStr::from_ptr`-Sicherheitsbedingung. RustSec führt das Advisory als `INFO`,
  deshalb bleiben `cargo audit`/`cargo deny` mit leerer Ignore-Liste grün.
  Erreichbar ist der Code nirgends: `rivulet-browser` hält `wry = "0.57"` hinter
  `[target.'cfg(windows)'.dependencies]` — Linux/macOS lösen den wry-Baum gar
  nicht erst auf (`cargo tree -i glib@0.18.5 --target x86_64-unknown-linux-gnu`
  druckt nichts), und unter Windows rendert wry über WebView2 statt gtk. Ein
  Upgrade existiert auch nicht: wry 0.57.0 ist die neueste crates.io-Version und
  pinnt weiter den gtk-rs-0.18-Core. Der Alert wird daher mit dem kanonischen
  Grund `not_used` dismissed; Begründung und Wiedervorlage-Bedingung stehen in
  `docs/security.md`, und der neue Guard
  `dependabot_unreachable_glib_advisory_is_documented_and_pinned` schlägt fehl,
  sobald wry nicht mehr hinter `cfg(windows)` liegt — also genau dann, wenn die
  Dismissal-Begründung neu bewertet werden muss.

- ci: **Skript-Self-Tests unter dem Pre-Push-Hook schreiben nicht mehr ins
  echte Repo** — git startet den Pre-Push-Hook mit `GIT_DIR` (& Co.) im
  Environment, und die Self-Test-Fixtures von `scripts/check-release-notes.py`
  und `scripts/generate-release-notes.sh` erbten das: ihre
  `git init`/`git tag`-Aufrufe liefen gegen das echte Repository statt gegen
  das Temp-Verzeichnis (beobachtet: Fixture-Commit im Branch-Verlauf,
  `user.name=Test` in der Repo-Config, Push-Abbruch an „tag
  'v0.1.0-alpha.1' already exists"). Beide Skripte scrubben die GIT_*-Variablen
  jetzt für die Fixture-Aufrufe; Standalone blieben die Self-Tests grün,
  nur der Hook-Kontext war betroffen.

- test(core,gui): **`test_helpers::wait_until` als gemeinsamer Poll-Helfer** —
  der Timing-Audit (#267) hat die Poll-Idiomatik etabliert, aber jeder Modul
  rollte seine eigene Deadline-Schleife (discord.rs hatte einen lokalen
  Helfer, kick/twitch/youtube/eventsub/reconnect/container und die GUI-
  Tests schrieben den Loop inline). Neu ist `wait_until(deadline, condition)`
  in `rivulet_core::test_helpers`: pollt die Bedingung im 25-ms-Takt bis
  `Some(value)` oder die Deadline abläuft, und ist für beide Crates nutzbar
  (GUI-testet gegen die core-Dependency). Helfer-Tests decken
  Sofort-Treffer, wiederholtes Pollen bis zum Umschlagen, Deadline-Abbruch
  und kein Nachpollen nach der Deadline ab. 16 handgerollte Loops sind
  konvertiert (discord.rs lokaler Helfer gelöscht); bewusst nicht konvertiert:
  negative Asserts (fixe Verzögerung macht die Bedingung nur wahrer) und
  Loops mit Fail-Fast-Escape (Chat-Worker-Tests panic'en sofort bei
  `Disconnected`, weil ein Retry nie erfolgreich sein kann). Doku in
  `docs/m7-automation.md` ergänzt.
  Nachtrag aus der CI-Erstrunde des PRs: der Helper-Unit-Test
  `wait_until_does_not_poll_after_the_deadline_has_passed` flaked auf einem
  unter Last stehenden macOS-Runner — der Test ließ die Bedingung per
  Wanduhr erst nach 120 ms wahr werden und erwartete `None` bei 40-ms-
  Deadline, aber der Helper sampelt die Bedingung (dokumentiert) mindestens
  einmal vor der Deadline-Prüfung, und ein 25-ms-Sleep kann unter Last
  >100 ms überlaufen. Der Test pinnt jetzt per Call-Counting (Flip erst nach
  ~100 Polls), Modul-Doc und m7-automation.md halten den Contract explizit
  fest.

- feat(cli): **Maschinenlesbare Fehlerdiagnose mit benannter Stage
  (M7 W5, Issue #191)** — die Abnahmekriterien von W5 waren erfüllt, aber die
  dritte traf nur für den Erfolgsfall zu: `inspect --json` lieferte einen
  Report, während ein *fehlschlagender* Lauf weiterhin nur `error: <anyhow-Kette>`
  auf stderr schrieb und mit einem Exit-Code abbrach. Ein Skript konnte damit
  nicht unterscheiden, ob ein Lauf an den Argumenten, an der Konfiguration, am
  Ausgabeziel, in der Engine oder beim Finalisieren zerbrochen ist — genau das,
  was das Kriterium „a failing run names the failing stage in the machine-readable
  report" verlangt. Neu ist der Typ `rivulet_cli::RunFailure`, der die Stage
  (`usage`/`config`/`output`/`engine`/`finalize`), eine handlungsfähige Meldung
  und — wo bekannt — die redigierte Pipeline und die aufgelöste Konfiguration
  trägt; die Binary rendert ihn als `failed`-Objekt auf stdout plus einer
  menschlichen Zeile auf stderr. Die Streams bleiben getrennt (nie Prosa auf
  stdout), aber der JSON-Strom ist jetzt auf Erfolg *und* Fehler derselbe: ein
  defekter Lauf sieht nicht mehr wie ein leerer erfolgreicher aus. `RecordJob::run`,
  `dry_run` und die `inspect`-Funktionen geben den typisierten Fehler zurück, jede
  Stelle im Aufnahmepfad ordnet ihre Stage explizit zu, und der Exit-Code wird
  aus der Stage *abgeleitet* statt daneben gesetzt — beide können also nicht
  auseinanderlaufen. Unbekanntes wird weggelassen statt als `null` serialisiert,
  damit ein Consumer „noch nicht erreicht" von „leer" unterscheiden kann. Die
  Redaktion ist unverändert wirksam: die gemeldete Pipeline ist derselbe
  redigierte String, den `inspect` ausgibt. An der Doku ist dabei ein echter
  Widerspruch aufgefallen und aufgelöst worden — die Spec behauptete
  „Failures are not JSON events", was dem AC direkt widersprach; § CLI surface
  reference dokumentiert jetzt beides: `failed` in der Event-Tabelle, die
  Stage-Tabelle und ein vollständiges Beispielobjekt. Nebenbei nachgezogen:
  `render` war in der CLI-Referenz noch als „planned, W3" geführt, obwohl W3
  ausgeliefert ist.

- feat(cli): **CI-freundliches Rendering — Video aus Code (M7 W3, Issue #189)**
  — „Video from code" war die verbleibende Säule der M7-Differenzierung, aber
  es gab keinen Weg, aus einer Szenenbeschreibung eine Datei zu erzeugen: eine
  Konfiguration musste interaktiv in der GUI zusammengebaut werden. Neu ist
  `rivulet render` mit zwei Modi. Einzelrender mit `--config scene.toml --frame
  7 --png out.png` schreibt Frame N deterministisch — zweimal gerendert sind die
  Bytes identisch, ohne dass eine Uhr beteiligt ist; `--video` schiebt Frames
  durch die Engine auf einem `VirtualClock`. Der Batch-Modus
  `--config-dir scenes/ --out-dir renders/ --json` fährt einen Job pro Config,
  isoliert Fehler (ein defekter Config bricht den Lauf nicht ab) und schreibt
  eine maschinenlesbare Zusammenfassung mit Status und Ausgabepfaden je Job.
  Die Pfade stehen relativ zu `out_dir`, damit eine Zusammenfassung zwischen
  Runnern diffbar bleibt. `render` hat bewusst ein eigenes Flag-Vokabular und
  einen eigenen Parser, weil es eine Komposition konfiguriert statt einer
  Aufnahme; die Exit-Codes folgen der bestehenden Konvention (0/1/2).
  Die Komposition liegt in `rivulet_core::render` (`SceneRenderConfig` →
  `SceneSnapshot` → `GoldenFrame`), der Prozess in `rivulet_cli::render`.
  Zwei Befunde aus dieser Arbeit sind mitkorrigiert, weil sie in jedem
  gerenderten Report sichtbar waren: die Reproduzierbarkeits-Zusage stand
  unabhängig von der Konfiguration auf `Color`, sodass ein als `GameCapture`
  konfigurierter Render fälschlich als byte-reproduzierbar gemeldet wurde —
  sie folgt jetzt `dominant_source_kind()`, und ein Live-Format stuft die
  Zusage herab; und der Detailtext zu `hardware_encoder` behauptete auch für
  Software-Encoding die Hardware-Eigenschaft. Außerdem meldet `capture_source`
  jetzt korrekt `affects_bytes` — Live-Eingabe verändert die Bytes, das Feld
  stand auf `false`. Aus demselben Grund sind im W2b-Helfer drei Kanten
  nachgezogen: `to_png_bytes` liefert bei einer Geometrie/Buffer-Mismatch jetzt
  `None` statt in der Scanline-Schleife zu panicen, `check_constant_interval`
  meldet eine fallende PTS-Sequenz als Monotonie-Verletzung statt zu
  überlaufen, und `assert_dts_not_after_pts` weist ungleiche Längen zurück, weil
  `zip` sonst nur den kürzeren Teil geprüft hätte. Der Doku-Kommentar zu
  `to_png_bytes` behauptete ein `image`-Crate und ein Feature, die es nie gab.
  End-to-End auf einem Clean Runner nachgewiesen: der neue `Render Smoke`-Job
  führt `scripts/ci-render-smoke.sh` mit der ausgelieferten Binary gegen zwei
  Fixture-Configs aus und prüft Byte-Gleichheit, PNG-Signatur, abweichende
  aufeinanderfolgende Frames, die Batch-Zusammenfassung sowie einen echten
  MP4-Container.

- test(core): **Suite-weites Timing-Audit: letzte Sleep-basierten Asserts auf
  Polling umgestellt** — ein Audit über alle 80 `sleep()`-Stellen in
  rivulet-core und rivulet-gui (Test-Kontexte wie Produktion) klassifizierte
  jede Stelle: Poll-Loops mit Deadline, negative Asserts (`assert_ne!`),
  synchrone Stop-Pfade, intrinsisch zeitgetriebene Tests und Server-Puppets
  sind flake-sicher und blieben unangetastet; Produktionssleeps (Backoff,
  Frame-Pacing, Pipe-Connect) liegen außerhalb des Test-Pfads. Zwei Stellen
  waren flake-gefährdet — ein positiver Assert nach fixem Sleep, unter
  paralleler Testlast zufällig wahr oder falsch: `recording_metrics_report_
  fps_and_file_size` verlangte `file_size_bytes > 0` nach fixen 200 ms (der
  filesink meldet sich asynchron; jetzt bis zu 10 s pollt, bis die Größe
  nicht-null ist), und `records_synthetic_frames_and_fills_replay_buffer`
  prüfte Replay-Ring-Inhalt nach fixen 200 ms (die tee-Verkabelung liefert
  Pakete asynchron; jetzt pollt der Test bis zu 10 s auf Caps plus mehrere
  Pakete plus Keyframe). Beide Tests warten jetzt auf die Bedingung statt auf
  eine Uhr und laufen damit auf langsamen Runnern zuverlässig, auf schnellen
  Maschinen spürbar kürzer.

- test(core): **Deterministische Tests als Bürger erster Klasse — Golden-Frame
  und PTS/DTS-Helfer (M7 W2b, Issue #188)** — die M7-Qualitätsbedingung
  verlangte "nützliche Diffs bei Golden-Frame-/Timestamp-/
  Reproduzierbarkeitsfehlern", aber es gab keinen Golden-Frame-Vergleich, keine
  PTS-Prüfung und kein `TestVideoSource` in core: ein fehlschlagender
  Pipeline-Test konnte nur zwei komplette RGBA-Puffer dumpen. Neu ist
  `rivulet_core::test_helpers` mit zwei Helfern, bewusst dependency-frei auf
  dem Raw-RGBA-Format, das die Engine ohnehin in den appsrc schreibt:
  `GoldenFrame` vergleicht gegen eine Referenz und benennt bei Abweichung
  Frame-Index, abweichende Pixelzahl, maximalen und mittleren Kanaldelta sowie
  die erste abweichende Koordinate — als Panik-Message, als `FrameDiff`
  (`Serialize`, für einen CI-Schritt, der JSON statt Paniktext will) und als
  PNG-Artefakt zum Anschauen (`to_png_bytes`). Längen- und
  Geometriemismatches werden beim Konstruieren abgewiesen statt verglichen,
  weil der Vergleich unzusammenhängender Regionen einen selbstbewusst falschen
  Diff produziert. `Timestamps` hält eine PTS/DTS-Sequenz in Nanosekunden mit
  drei Verträgen — `assert_equals` (exakte Sequenz),
  `assert_constant_interval` (feste Cadence), `assert_monotonic` — plus
  `assert_dts_not_after_pts`; jede `check_*`-Variante liefert eine
  `TimestampViolation` mit dem *Index* des Verstoßes plus erwartetem und
  tatsächlichem Wert, damit ein Fehler "index 3: expected 100000000 ns, got
  101000000 ns" lautet statt zweier gedumpter Sequenzen. `from_buffers` liest
  eine `(pts, dts)`-Liste direkt vom appsink, mit DTS→PTS-Fallback wie in den
  eigenen Probes der Engine. `TestVideoSource` ist dafür aus
  `rivulet-cli` nach core gewandert (die CLI re-exportiert ihn, ihre
  öffentliche Fläche bleibt unverändert) und bringt `frame_at(n, w, h, fps)`
  mit, das Frame *n* aus einer frischen Quelle rendert — eine Referenz hängt
  damit nicht davon ab, wie viele Frames ein Test schon konsumiert hat.
  Dauerhaft abgesichert in `rivulet-core/tests/m7_golden_frames.rs`:
  zwei Golden-Frame-Tests, drei PTS/DTS-Contract-Tests (manipulierter Wert,
  verlorener Frame, echte GStreamer-Pipeline über appsink) und ein
  Pinning-Guard, der nicht nur die Helfer-Oberfläche, sondern auch die
  geforderten Fehleraussagen festschreibt.

- feat(core,cli): **Deterministic Pipeline — reproduzierbarer Lauf-Report (M7
  W2a, Issue #187)** — der injizierbare Engine-Clock (`SystemClock`/
  `VirtualClock` mit `advance_ns`/`step_frames`/`hold`, `RivuletEngine::
  set_clock`) war vorhanden, aber der reproducible-run contract blieb eine
  Zusage ohne Beleg: der Run-Report meldete nicht, welche
  Nondeterminismus-Quellen ein Lauf tatsächlich benutzt hat. Neu ist
  `rivulet_core::inspect::NondeterminismReport` — abgeleitet aus dem
  *tatsächlichen* Engine-Zustand nach dem Lauf (`clock_mode()`,
  `video_encoder()`, `SourceKind::is_live()`), nicht aus der angeforderten
  Config; `rivulet record` gibt ihn im `stopped`-Event aus (`clock`,
  `pts_source`, `encoder`, `reproducible`, `byte_reproducible`,
  `nondeterminism.sources`). Jede Quelle wird bei jedem Lauf gemeldet, mit
  `active` als Trennung zwischen dokumentierter Grenze und tatsächlich
  eingetretener; Live-Quellen (Webcam/Screen/Game-Capture/Audio) sind per
  `SourceKind::is_live()` klassifiziert statt über eine zweite, auseinanderlaufende
  CLI-Liste. Zwei Flags statt einem, weil zwei verschiedene Zusagen gemeint
  sind: `reproducible` betrifft die **Container-Timestamp-Sequenz**
  (`timestamp_risk` markiert Quellen, die nur ein *Risiko* sind — das
  Element-Threading, dessen Ausbleiben erst der Reproduzierbarkeitstest
  belegt), `byte_reproducible` die **kodierten Bytes** und hängt zusätzlich an
  Encoder-Rate-Control, Hardware-Encoder und Wall-Clock-Metadaten
  (`creation_time`, die auch unter Virtual Clock aus der Systemuhr stammen).
  AC1: zwei Läufe mit identischen Eingaben unter Virtual Clock erzeugen
  identische PTS-Sequenzen (über den echten Stamping-Pfad, plus
  Kontrolltest, der beweist, dass eine manipulierte Cadence abweicht);
  AC2: ein Lauf mit Wanduhr meldet die Quellen im Run-Summary — JSON *und*
  stderr-Diagnose.

- test(discord): **Log-Capture-Worker-Tests pollen statt fixer Wartezeit** —
  die beiden Worker-Log-Vertrags-Tests (unix: IPC-Fehler + Delivery,
  windows: IPC-Fehler) haben den Warn des Workers bisher nach einer festen
  `sleep(2300)`-Wartezeit einmalig aus dem Capture-Buffer gelesen; auf
  langsamen Runnern konnte die Worker-Thread-Dispatch-Latenz die 2,3 s
  überschreiten und den Test laut flaky machen (nie falsch-grün). Beide
  Stellen pollen jetzt den Buffer über `wait_until` mit 5-s-Deadline —
  der Warn fliegt vor dem exponentiellen Backoff-Sleep des Workers, die
  Deadline muss also nur die Dispatch-Latenz decken. Die Windows-Variante
  läuft dadurch lokal von 2,3 s auf ~50 ms.

- refactor(ci): **Guard-Scripts parsen Workflow-YAML strukturiert statt per
  Proxy-Pins (Issue #231, Phase 4)** — die drei CI-Guard-Scripts, die
  Workflow-YAML per Text-Slicing oder Proxy-Literale gelesen haben,
  parsen jetzt die echte `jobs:`-Struktur (PyYAML, mit dokumentiertem
  Fallback ohne PyYAML, damit die Checks überall lauffähig bleiben):
  `check-apt-parity.py` lokalisiert seine Anker-Steps über das
  strukturierte `name:`-Feld in `jobs:/steps:` statt per Text-Slicing
  zwischen Step-Überschriften (das deckte nebenbei auf, dass der
  flatpak-builder-Anker nie der exakte Step-Name war — der Suffix
  "(screenshot mirroring)" fehlte); `check-beta-gate.py` liest die
  Build-Matrix aus `strategy:/matrix:` statt per `os: [...]`-Regex, und
  der Fallback-Scanner bleibt als dokumentierter Pfad erhalten;
  `check-develop-ruleset.py` verifiziert die `REQUIRED_CHECKS`-Kontexte
  des Merge-Gates gegen die strukturiert geparsen Job-Namen von
  ci.yml/security.yml/scorecard.yml inkl. Matrix-Expansion
  (`CodeQL (${{ matrix.language }})` → `CodeQL (rust)`), statt die
  Namen nur als Proxy-Literale zu pinnen — ein Rename auf einer der
  beiden Seiten schlägt jetzt laut fehl. Die ci_pinning-Guards pinnen
  statt der Proxy-Literale die Parsing-Contracts (`MERGE_GATE_WORKFLOWS`,
  `workflow_steps`, `ci_platforms`+Matrix). Alle Selbst-Tests
  (apt-parity, beta-gate, ruleset) decken die strukturierten Pfade mit
  Fixtures ab.

- test(ci): **Pin-Paritätsschlankung Phase 3 (Issue #231)** — die
  ci_pinning-Guardsuite von 128 auf 102 Tests konsolidiert, ohne einen
  einzigen Assert zu verlieren: alle 24 verteilten `i18n.rs`-Reads sind
  in einem Paritätstest (`feature_i18n_keys_exist_in_both_locales`)
  zusammengeführt, der die Union aller Feature-Keys als Tabelle prüft
  (exakt-2-Muster bleibt exakt, `>= 2` bleibt `>= 2`, die
  `chat_title`-Werte bleiben wörtlich gepinnt); die Discord-Familie
  (10 → 4), die m6/VOD-Familie (10 → 5), m69 (4 → 1), m10 (3 → 1),
  Plugins (4 → 1), Chat/Kick/Restream/Autoclip (6 → 3), Track-Model
  (2 → 1) und die Stage-2-Distribution-Pins (2 → 1) sind je Familie in
  einen Oberflächentest zusammengelegt (Bodies und Marker unverändert,
  jeder Merge mit Herkunfts-Doc-Kommentar); retained bleiben die
  Verhaltens-Pins mit echtem Verhaltenswert (per-frame Discord-ui()-Sync,
  App-ID-Retirement-Kette, Phase-2-GUI-Surface mit exakt-2-Parität,
  Alerts-Ingest, Rate-Limit-Vertrag, Stage-2-Kontrakt). Die sechs
  Doc-Referenzen auf umbenannte Guards (activity-status, alerts-ingest,
  m10-spec, m6-audio-routing, m6-completion-report, telemetry) sind auf
  die neuen Testnamen umgestellt.

- feat(cli): **`rivulet inspect` — Pipeline-Inspektor/-Diagnose (M7 W5,
  Issue #191)** — `rivulet inspect --config recording.toml [--json]` gibt den
  Pipeline-String aus, den der Engine für die Config bauen *würde*, ohne
  aufzunehmen und ohne die Ausgabedatei anzulegen; `--json` liefert den
  maschinenlesbaren Report (Pipeline + Capability-Report), und
  `rivulet record --dry-run` druckt dieselbe Pipeline über den Record-Pfad
  und beendet mit Exit 0. Die Pipeline stammt aus dem neuen
  `RivuletEngine::pipeline_description()`, das an denselben privaten
  `build_pipeline_str()` delegiert, den der First-Frame-Pfad benutzt — der
  inspizierte String kann nicht vom gebauten abweichen (per Test gepinnt) —
  und der bereits über `redact_pipeline_for_log()` maskiert ist, sodass ein
  eingebetteter Stream-Key auch in der Inspect-Ausgabe als
  `<redacted stream URL>` erscheint. Die Feature-Erkennung liegt in
  `rivulet_core::FeatureReport` (neues Modul `rivulet-core/src/inspect.rs`),
  nicht in der CLI: Verfügbarkeit ist eine Eigenschaft der lokalen
  GStreamer-Installation, und nur core linkt sie. Der Report listet Encoder
  (pro Backend und Codec, inkl. `hardware`), Container (inkl. `crash_safe`),
  Capture-Backends und Audio-Filter mit festem Schlüssel- und
  Listenreihenfolge, damit zwei Reports sauber diffbar sind. Aufnahme- und
  Aufbereitungs-Flags (`--duration`, `--width`, `--height`, `--fps`,
  `--dry-run`) werden unter `inspect` mit Exit 2 abgelehnt, statt still
  ignoriert zu werden.

- fix(cli): **`--container` wurde validiert, aber nie angewendet** — W1 hat
  `mp4`/`mkv`/`mov`/`mpegts` geprüft und dokumentiert, das Mapping auf
  `set_recording_container()` fehlte jedoch, sodass *jedes* Container-Format
  MP4 erzeugte. Beide Befehle teilen sich jetzt das eine
  Config→Engine-Mapping `rivulet_cli::engine_for()`, das den Container
  anwendet; das behebt die Lücke und ist zugleich die Voraussetzung dafür,
  dass `inspect` genau den Muxer meldet, den ein echter Lauf verwendet.

- fix(audio): **H.265-Aufnahme scheitert nicht mehr mit `syntax error`** —
  die H.265-Recording-Pipeline scheiterte deterministisch am
  Pipeline-Parser, sobald der Encoder einen Byte-Stream ausgibt (NVENC
  `nvh265enc`, Software-`x265enc`, und damit der Hardware→Software-
  Fallback): Die untypisierten `video/x-h265`-Caps sind für
  `parse::launch` nicht in den `mp4mux`-Request-Pad-Link übersetzbar
  (`GST_PARSE_ERROR_SYNTAX` — der Nutzer sah `syntax error` /
  `could not link queueN to mux`; der Sturm wurde schon durch den
  Once-per-Session-Guard gelöscht). Fix: `video_branch_str` fügt im
  Nicht-FLV-H.265-Pfad ein `h265parse` hinter den Encoder (analog zum
  `h264parse` im FLV-Pfad), das den Byte-Stream auf `stream-format=avc`/
  `codec_data` normalisiert. Regressionstests: (1) NVENC + Software-
  Fallback parsen in allen Audio-Varianten (Video-only, Mono-Audio,
  Routed-Audio), (2) echter End-to-End-Lauf mit Software-`x265enc`
  (Video-only + Single-Track-Audio), dessen Datei der Discoverer als
  `video/x-h265` identifiziert — beide mit Element-Guard pro Backend, wenn
  die Distribution das jeweilige Vendor-Element nicht mitbringt.

- test(audio): **Per-Track-Modell — Test- & Doku-Härtung (Issue #242)** —
  die Kernel-Behauptungen des Bus-Modells sind jetzt auf String- und
  Verhaltensebene abgesichert: Bus-Master-Volumes reflektieren Live-Gain/
  -Mute pro Track isoliert (`track_<n>_vol` mit effektivem linear-pegel,
  ein Bus-Edit berührt die anderen Buses nicht), Multi-Member-Mixe tragen
  die expliziten ␣Audio-Mixer-Input-Caps in jeder `bus<n>_mixer.sink_i`-
  Leg, die Recording-Legs targetieren pro Container die benannten
  Request-Pads (`mux.audio_<n>`/`mux.video_0`, mpegtsmux `mux.sink_257..`
  mit ES-PIDs ab 0x101 – Video hinter allen Audio-Branches), der Stream
  encodiert auch bei umgestelltem Send-Track ausschließlich diesen, und
  jeder Member-Bus wird unabhängig von der Bus-Anzahl als eigener
  AAC-Track gebaut. Doku: `docs/m6-audio-routing.md` dokumentiert jetzt
  `AudioBus`/`AudioTrackConfig`/`track_members`, die Migration
  `audio_routing_v1 → audio_tracks_v1`, die Live-API
  (`set_audio_bus_gain`/`set_audio_bus_muted`/
  `set_audio_source_track_members`) und die Slice-3-Parität;
  README-M6-Bullet nennt das Bus-Modell.

- chore(deps): wasmtime-Familie 48.0.2 → 48.0.3 (Patch-Bump, gleiche Minor-
  Linie) — schließt drei RustSec-Advisories (Fuel-Amplification via
  `call_ref`/`catch`, Record-Lifting-Allokation jenseits des Hostcall-Fuel-
  Limits, Host-Panic durch Filesystem-Datetime-Overflow), die CI Cargo
  Audit/Deny auf develop blockiert hätten; erkannt durch die Supply-Chain-
  Gates, nicht durch einen Quelltext-Pin.

- refactor(ci): **Pinning-Suite geschlankt (Phase 1+2), 130 → 126 Tests** —
  reine Detail-Pins entfernt, deren echte Verträge bereits am Ursprungsort
  unit-getestet sind: responsive-Layout (Contract lebt in
  `rivulet-gui/tests/ui_smoke.rs`/`ui_accessibility.rs`/`ui_regression.rs`),
  Daily-Logging-Filter (Unit-Test in `rivulet-gui/src/logging.rs`),
  Discord-Wire-Framing (End-to-End-Opcod-Asserts in
  `rivulet-core/src/discord.rs`) und File-Selection-Cancel-Logging (neuer
  Crash-Log-Vertrags-Unit-Test: der Presence-Worker warnt bei IPC-Fehlern
  und loggt Deliveries — via in-memory `tracing`-Capture am Ursprungsort
  statt per Quelltext-Zählen in der GUI). Der Discord-Errors-Pin behält nur
  den GUI-Surfacing-Vertrag. Evidenz: Detail-Pins mussten bei legitimen
  Refactors zweimal nachgezogen werden, ein Bug wurde nie von einem
  gefunden — Supply-Chain- und OpenSSF-Pins bleiben unangetastet.

- chore(security): **Team-Readiness — CODEOWNERS, staged Review-Gate,
  Clean-Desk-Konzept** — kritische Pfade (Remux-Kern, Capture, Release-
  Pipeline, Supply-Chain-Guards, Security-Docs) sind in
  `.github/CODEOWNERS` explizit gelistet und requesten Owner automatisch
  als Reviewer. Der Review-Gate wird **gestuft** geschaltet: solange das
  Repo single-maintainer ist, bleibt `required_approving_review_count: 0`
  (Selbst-Approval ist unmöglich, sonst würde jeder Merge blockieren);
  der Wechsel auf ≥1 Approval folgt dem Runbook
  `docs/team-onboarding-runbook.md` (Ruleset-Flip + Guard-Flag
  `check-develop-ruleset.py --team-mode` in derselben Session). Der
  Ruleset-Checker versteht jetzt beide Modi (9 Self-Test-Szenarien).
  `docs/clean-desk.md` dokumentiert Account-/Session-Hygiene als
  Backdoor-Verteidigung (PAT-Audits, Session-Révokes, Passkeys) und den
  Solo→Team-Übergang als Checkliste.

- fix(ci): **CodeQL-Action-Pins auf v4.38.2 gehoben** — der
  Stale-Pin-Job (check-action-pins) meldete die vier
  `github/codeql-action`-Pins (init/autobuild/analyze/upload-sarif in
  security.yml + scorecard.yml) als outdated innerhalb der v4-Linie;
  SHA + `# v4.38.2`-Kommentar und die Pin-Tabelle in
  `docs/ci-action-pins.md` sind wieder aktuell.

- feat(audio): **Per-Track-Audio-Modell — GUI, Persistenz & i18n, Slice 4
  (Issue #242)** — das OBS-artige Bus-Modell ist im Mixer steuerbar: ein
  Tracks-Panel pro Bus (Enable, Master-Gain -30..+30 dB, Mute,
  Send-Track-Radio für den FLV-Stream), Mitgliedschafts-Toggles pro Quelle
  (sichtbar sobald eine Quelle explizite Bus-Mitgliedschaft hat — sonst
  bleibt die Legacy-Routing-UI maßgeblich). Die Bus-Liste + Send-Track
  persistieren unter dem eigenen versionierten Storage-Key
  `audio_tracks_v1` (getrennt vom App-Blob und `audio_routing_v1`);
  korrupte oder unbekannte Schema-Versionen fallen auf die
  Default-Konfiguration zurück, statt den Restore zu brechen. GUI-Edits
  laufen über `set_audio_track_config` (Engine sanitiziert Bus-Anzahl,
  Send-Track und jetzt auch den Gain auf ±30 dB) und spiegeln das
  sanitizierte Ergebnis zurück in die UI. 9 neue i18n-Keys (EN+DE),
  4 GUI-Tests (Persistenz-Roundtrip, Fallbacks, Sanitize-Mirror,
  Membership-Flow), ci_pinning pinnt Panel, Storage-Key und Keys,
  Doku in `docs/m6-audio-routing.md`.

- fix(audio): **Gain-Clamping in `AudioTrackConfig::sanitized`** —
  Master-Gains außerhalb ±30 dB werden beim Setzen der Konfiguration
  geklemmt (deckungsgleich mit `set_audio_bus_gain`), statt nur im
  Live-Pfad.

- feat(audio): **Per-Track-Audio-Modell — Container/Remux-Parität, Slice 3
  (Issue #242)** — Multi-Track-Recordings überleben jetzt jeden Container
  inklusive Crash-Safe-Remux: Der Test `track_model_records_all_audio_tracks_into_every_container`
  nimmt für MP4/MKV/MOV/TS echte 2-Bus-Recordings auf und verifiziert
  per Discoverer, dass beide Audio-Tracks (+ Video) im finalen MP4
  landen. Dafür zwei Root-Cause-Fixes: (1) mpegtsmapper schreibt die
  initiale PMT aus dem ersten Elementary-Buffer — die Engine hält
  Audio-Buffers an den Bus-Mastern an, bis das erste Video-AU da ist
  (`install_ts_pmt_alignment`), damit die PMT alle PIDs listet, und
  die ES-PIDs starten bei 0x101 (0x100 = PMT/PCR-Kollision); (2) der
  Remux (`remux_to_mp4`) fordert alle Muxer-Request-Pads sofort an und
  blockiert den Downstream (`BLOCK_DOWNSTREAM`), bis der Demuxer alle
  Pad-Wellen (tsdemux: spekulativ vor PMT-Update, real danach) fertig
  hat — Lazy-Claims verloren sonst Audio-Tracks, und tsdemux-Pad-
  Versionen derselben PID teilen sich eine Chain (Kein Kontext-loss
  beim Parser). h264parse/aacparse konvertieren ADTS/Annex-B →
  AVC/raw on-the-fly. Kein Re-Encoding.

- feat(audio): **Per-Track-Audio-Modell — Engine-Branches, Slice 2
  (Issue #242)** — die Pipeline konsumiert das Bus-Modell: Quellen mit
  `track_members` werden pro aktivem Bus gemischt (eine Quelle in Bus
  1+3 erscheint in beiden AAC-Tracks), jeder Bus erhält eine eigene
  Master-Kette (`track_<n>_vol`), sodass Gain/Mute live ohne Pipeline-
  Restart greifen (`set_audio_bus_gain`/`set_audio_bus_muted`), das
  Recording encodiert einen AAC-Track pro Bus, der Stream encodiert
  ausschließlich den Send-Bus (FLV-Einzelspur), und Dual-Output nutzt
  denselben Bus-Tee für beide Muxer (kein dupliziertes Routing).
  `set_audio_source_track_members` normalisiert Memberships (Range
  1..=6, Duplikate, Reihenfolge). Kompatibilität: Quellen mit leerer
  Membership verhalten sich exakt wie zuvor (Legacy-
  Record/Stream-Routing bleibt maßgeblich) — `audio_routing_v1`-
  Konfigurationen sind unverändert gültig. 7 neue Tests (Legacy-
  Gate, Fan-out, Disabled/Empty-Buses, Send-Bus-Only, Dual-Tee,
  Gain-Clamping, Membership-Normalisierung); ci_pinning pinnt die
  Branch-Builder und Live-API.

- feat(audio): **Per-Track-Audio-Modell — Modell + Migration, Slice 1
  (Issue #242)** — Typen und Persistenz für das OBS-artige Bus-Modell:
  `AudioBus` (id, enabled, Master-Gain dB, Mute) und
  `AudioTrackConfig` (4 Buses als Default, max 6, `send_track` für den
  FLV-Stream) mit versionierter `audio_tracks_v1`-JSON-Persistenz
  (Round-Trip, Unknown-Version-Abweisung — gleiches Muster wie
  `audio_routing_v1`). `AudioSource` trägt neu `track_members: Vec<u8>`
  (serde-default, additiv — bestehende `audio_routing_v1`-Configs
  parsen weiter). Migration `audio_routing_v1 → audio_tracks_v1`:
  `routing.record` → Bus 1, `routing.stream` → Send-Bus, leer bleibt
  stumm (Round-Trip-Tests). Engine-API `audio_track_config()` /
  `set_audio_track_config()` (sanitized: Bus-Anzahl auf 6 geklemmt,
  Send-Track in Range); die Pipeline baut die Buses erst im
  Folgeslice, bis dahin bleibt die Record/Stream-Routing maßgeblich.
  Neue Unit-Tests für Defaults, Gain→Linear-Umrechnung, Sanitizing,
  JSON-Round-Trip, Migration und Feld-Additivität; ci_pinning-Test
  pinnt die Modell-Oberfläche.

- feat(game-capture): **Launcher-basierte Spiel-Erkennung — Steam-Slice
  (Issue #239)** — erste echte Spiel-Identifikation für den Game-Capture-
  Picker statt reiner Fenstergrößen-Heuristik. Neu:
  `rivulet-core/src/game_detection.rs` — `GameIdentity` (Launcher,
  stabile Game-ID, Anzeigename, Install-Dir) mit der Device-ID-Konvention
  `game:steam:<appid>` (Muster `camera:`/`monitor:` aus #216),
  Launcher-Kind (`Steam`, Reserven für Epic/GOG/Origin/EA app/Battle.net
  in Folgeslices) und Confidence-Score (High = Launcher-Signal,
  Medium = Vordergrund-Fenster-Match, Low = Heuristik). Steam wird
  ausschließlich lokal gelesen (Privacy-Posture wie die Telemetrie):
  `HKCU\SOFTWARE\Valve\Steam` → `SteamPath`, `steamapps\libraryfolders.vdf`
  (alle Bibliotheken, `\\`-Unescaping), pro Spiel
  `appmanifest_<appid>.acf` (`name`, `installdir`, `StateFlags`-Bit 2 =
  installiert), laufendes Spiel via
  `HKLM\SOFTWARE\WOW6432Node\Valve\Steam\Apps\<appid>` → `Running = 1`.
  Parser sind pur (VDF-Key/Value, appmanifest, libraryfolders) und
  fixture-getestet ohne Steam-Installation; fehlende Quellen degradieren
  zu leerer Liste statt Fehler; Modul ist Windows-gated
  (`winreg` nur Windows-Dependency), andere Plattformen behalten die
  bisherige Heuristik. `detect_running_game()` liefert gerankte
  Kandidaten (Steam-Signal = High); `list_installed_games()` den Katalog
  für den Picker. Docs: `docs/game-detection.md` (Launcher-Matrix,
  Privacy-Posture).

- feat(m7): **Injectable Engine-Clock (Issue #187, Slice A)** —
  erster Schritt des Deterministic-Pipeline-Workstreams (W2a):
  `rivulet-core/src/clock.rs` mit dem `EngineClock`-Trait (`now_ns()`,
  `mode()`, Downcast-Support), `SystemClock` (Wall-Clock-Default, exakt
  das bisherige Verhalten) und `VirtualClock` (skriptbar per
  `advance_ns`/`step_frames(n, fps)`/`hold`, exakte Frame-Intervalle aus
  rationaler FPS in Integer-Nanosekunden — deterministisch über
  Rechner und Läufe, strikt monoton durch Sättigung). Am Engine-
  Eintrittspunkt `RivuletEngine::set_clock(...)` wird die Clock vor
  Session-Start injiziert; ein Wechsel während einer laufenden Session
  wird abgelehnt (Engine-Fehler, kein PTS-Sprung). Unter der virtuellen
  Clock werden Video-PTS explizit als `Session-Base + now_ns()`
  gestempelt (Appsrc-`do-timestamp` aus), unter der System-Clock bleibt
  alles beim Wall-Clock-`do-timestamp`; Audio-PTS bleiben aus
  Sample-Counts abgeleitet und damit clock-unabhängig.
  Run-Report-Flächen: `clock_mode()` (`system`/`virtual`) und
  `pts_source()` (`do-timestamp`/`clock-driven`); der Driver-Handle
  `virtual_clock()` erlaubt Tests/Rendern das Zeit-Scripting zwischen
  Frame-Pushes. Unit-Tests: 12 Clock-Tests plus 5 Engine-Tests
  (Default-Modus, Vor-Session-Injection, Mid-Session-Ablehnung,
  `do-timestamp`-Umschaltung in beiden Modi). Spec:
  docs/m7-automation.md § W2a.

- feat(audio): **Core-Audio-Geräte-Capture (Issue #231, macOS-Slice)** —
  der macOS-Teil der Geräte-Parität, über cpal: `core-audio-in:<name>`
  als dritte geschwisterliche Device-ID-Konvention am `DeviceTarget`
  (der cpal-gemeldete Gerätename — die stabile ID, die cpals öffentliche
  API hergibt; Core-Audio-UIDs sind über cpal nicht erreichbar).
  rivulet-audio gewinnt das macOS-Modul `device_capture_macos`:
  `list_audio_devices()` enumeriert Input-Geräte — loopback-fähige
  virtuelle Treiber (BlackHole, Soundflower, Loopback, VB-Cable, dieselbe
  Keyword-Liste wie das Per-App-Fallback) sortiert zuerst, System-Default
  markiert. `AudioDeviceCapture` streamt ein Input-Gerät als 48 kHz
  stereo f32 und konvertiert das native Sample-Format/Kanäle/Rate auf dem
  Worker-Thread (das `app_audio_macos`-DSP-Muster). Ehrliche
  `OutputDevice`-Semantik: macOS hat keine Render-Loopback-API, ein
  `OutputDevice`-Source ist nur über einen virtuellen Loopback-Treiber
  quellbar — der Picker zeigt den lokalisierten Install-Hint
  (`audio_source_output_device_loopback_hint`), und eine Capture für eine
  Nicht-Loopback-Auswahl scheitert mit beschreibendem Fehler, statt
  stille Stille aufzunehmen. GUI: Device-Picker und Lifecycle auf
  `cfg(any(windows, linux, macos))` entgated, macOS-Tick treibt die
  Device-Lifecycle, ohne Auswahl bleiben die Legacy-Placeholder aktiv.
  Damit ist #231s Vorschlagsliste vollständig: Geräte-Capture deckt
  Windows, Linux und macOS ab. Tests: Klassifikation/Sortierung/ID-
  Round-Trip gerätefrei, macOS-GUI-Tests für Targets/Strip-Labels,
  ci_pinning-Guard erweitert; m6-Spec und README S8 dokumentieren die
  Parität.

- feat(audio): **PipeWire-Geräte-Capture (Issue #231, Linux-Slice)** —
  die Linux-Parität zum WASAPI-Geräte-Capture (#229): `pw-src:<node>`/
  `pw-mon:<node>` als geschwisterliche Device-ID-Konventionen am selben
  `DeviceTarget`-Carrier (rivulet-core; Node-IDs sind session-scoped,
  persistierte Konfigs degradieren wie unter Windows: Picker löscht die
  Auswahl, Legacy-Placeholder bleiben). rivulet-audio gewinnt das
  Linux-Modul `device_capture_pw`: `list_audio_devices()` entnimmt der
  PipeWire-Registry quellbare Nodes (Sinks/`Audio/Sink` zuerst, dann
  `Stream/Input/Audio`-Quellen, Session-Defaults zuerst, Friendly Names
  via `node.description`), die Default-Marker kommen best-effort aus dem
  `default`-Metadata-Objekt (`default.audio.sink`/`default.audio.source`,
  JSON-`name`-Payload — ohne wireplumber-Metadata funktioniert der Picker
  nur ohne Marker). `AudioDeviceCapture` streamt einen Node als 48 kHz
  stereo f32 über eine Capture-Stream mit `target.object = <node id>` —
  Monitor-Capture zusätzlich mit `stream.capture.sink = true` — aus
  privatem Loop/Context/Connection pro Quelle (Per-App-Muster, Teardown
  stört keine andere Capture). GUI: Device-Picker und
  `sync_device_audio_captures`-Lifecycle auf `cfg(any(windows, linux))`
  entgated — der Linux-Mixer zeigt denselben Picker (Friendly Names,
  2-s-Live-Refresh, Auswahl wird bei verschwundenem Node gelöscht),
  geroutete Device-Quellen bekommen je eine Capture-Thread, Strips zeigen
  den Node-Namen; ohne Auswahl bleiben die Legacy-Placeholder aktiv.
  Tests: parse/round-trip + Klassifikation daemon-frei, GUI-
  Linux-Tests für Targets/Strip-Labels, ci_pinning-Guard erweitert;
  m6-Spec und README S8 dokumentieren die Parität.

- fix(gui): **WebView2Loader.dll wird beim Build automatisch neben die GUI-Exe kopiert** —
  seit dem Browser-Adapter (#227) importiert das GUI-Binary die
  WebView2-Loader-DLL; Windows löst Import-DLLs aber nur neben der Exe oder
  auf PATH auf, nicht aus cargos Build-Script-Output — ein schlichtes
  `cargo build` erzeugte damit ein Binary, das vor der ersten Log-Zeile
  still starb. Der GUI-build.rs kolokalisiert die x64-Loader-DLL jetzt bei
  jedem Windows-Build mit der Exe (dasselbe Ziel-Muster wie das
  Vulkan-Layer-Manifest, überlebt auch `cargo clean`); wenn webview2-com-sys
  noch nicht gebaut hat, warnt der Build sichtbar statt still zu sterben.
  Neuer `build_outputs`-Integrations-Test pinnt den Vertrag (Exe + DLL
  nebeneinander, build.rs-Schritt verdrahtet); README Development-Abschnitt
  umgeschrieben (automatisch + manueller Fallback).

- feat(gui): **Live-Refresh für den Prozess-Picker (#154-Follow-up)** —
  derselbe Mechanismus wie beim Device-Picker, jetzt für Application-Quellen:
  der Mixer enumeriert die Prozessliste im offenen Picker erneut, alle 2 s
  gebunden, statt nur beim ersten Öffnen — neu gestartete Prozesse erscheinen
  ohne manuellen Refresh, beendete verschwinden. Eine pid-Auswahl überlebt
  den Refresh, solange der Prozess lebt; ist er weg, wird sie gelöscht
  (Pending-Hint statt toter pid). Der ⟳-Button bleibt Sofort-Refresh;
  Gating-Test um die neuen Marker erweitert, ci_pinning pinnt die
  Live-Refresh-Oberfläche.

- feat(gui): **Live-Refresh für den WASAPI-Device-Picker (#229-Follow-up)** —
  der Mixer enumeriert die Endpoint-Liste im offenen Picker erneut, alle
  2 s gebunden (Muster des Game-Window-Pickers), statt nur beim ersten
  Öffnen: frisch angeschlossene Geräte erscheinen ohne Neustart, gezogene
  verschwinden. Eine Auswahl überlebt den Refresh, solange der Endpoint
  existiert; verschwindet er, wird sie gelöscht, damit der Pending-Hint
  zeigt und kein toter Device-ID landet. Der ⟳-Button bleibt als
  Sofort-Refresh; Tests: Intervall-Vertrag + Auswahl-Semantik, Wiring-
  Tests und ci_pinning-Guard erweitert.

- feat(audio): **WASAPI-Geräte-Capture (Issue #229, S8-Follow-up)** —
  die Geräte-Hälfte der Audio-Matrix: virtuelle Mixer-Kanäle (z. B.
  SteelSeries GG/Sonar) und Mikrofone werden als echte Quellen wählbar.
  Neue Device-ID-Konvention `wasapi-out:<endpoint>`/`wasapi-in:<endpoint>`
  (`DeviceTarget` in rivulet-core; stabile WASAPI-Endpoint-Strings, damit
  persistierte Konfigs Reboots überleben). rivulet-audio gewinnt das
  Windows-Modul `device_capture`: `list_audio_devices()` enumeriert aktive
  Render-/Capture-Endpoints mit Friendly Names und Default-Marker (Render
  zuerst, Default oben), `AudioDeviceCapture` streamt einen Endpoint als
  48-kHz-Stereo-f32 — Shared-Mode-Loopback für Output-Endpoints, plain
  Capture für Inputs, `AUTOCONVERTPCM | SRC_DEFAULT_QUALITY` konvertiert
  das native Mix-Format (kein Resampling im Code). GUI: Device-Picker im
  Mixer für Input/Output-Quellen (Cached List, ⟳-Refresh, Pending-Hint,
  lokalisierter Default-Marker) statt der hartcodierten
  `system_loopback`/`default_input`-Platzhalter; geroutete Device-Quellen
  bekommen je einen Capture-Thread mit demselben mpsc-Drain-Lifecycle wie
  der Per-App-Pfad, Strips zeigen den Friendly Name. Ohne Auswahl bleiben
  die Legacy-Platzhalter aktiv, andere Plattformen sind unverändert.
  Tests: 3 Core-Tests (Konvention), 5 Audio-Tests (Format-Caps, beide
  Flows, Round-Trips), 5 GUI-Tests, neuer ci_pinning-Guard
  `wasapi_device_capture_surface_is_pinned`.
  [#229](https://github.com/thoser666/Rivulet/issues/229)

- feat(m7): **Scene-Item-Copy/Paste (Issue #192, M7 W6, OBS-32.2-Parität)** —
  Szenenelemente sind kopier- und einfügbar: `SourceManager::copy_scene_item`
  nimmt Quelle + Binding wortgetreu in die neue `SceneItemClipboard` auf
  (Transforms, Crop, Lock, Sichtbarkeit, Reihenfolge), `paste_scene_item`
  dupliziert sie in eine beliebige Szene mit neuem `" copy"`-Suffix —
  optional deterministisch (`with_deterministic_ids`, UUIDv5 aus
  Quell-ID + Ziel-Szene, damit Skripte idempotente Pastes bekommen). Jeder
  Paste landet auf einem paste-scoped Undo/Redo-Stack im M2-Muster
  (`can_undo_paste`/`undo_paste`/`redo_paste`); die GUI-Undo-Dispatch
  bevorzugt ihn. GUI: Copy/Paste-Buttons in der Composition-Action-Zeile,
  Ctrl+C/Ctrl+V nur in der Scenes-View (Text-Edit-Bedeutung woanders bleibt
  unangetastet), Statusmeldungen über drei neue i18n-Keys (EN/DE). Tests:
  4 Core-Tests (Identität, Cross-Scene-Nicht-Verschiebe, Idempotenz,
  Undo), 4 GUI-Verhaltenstests, neuer ci_pinning-Guard
  `scene_item_copy_paste_surface_is_pinned`.
  [#192](https://github.com/thoser666/Rivulet/issues/192)

- feat(remote): **Stream-Deck-Kompatibilität (OBS WebSocket v5, echte Wire-Namen)** —
  der Server hat seine Request-Vokabel auf die v5-Schreibweisen umgestellt
  (`StartRecord`/`StopRecord`/`ToggleRecord`, `PauseRecord`/`UnpauseRecord`,
  `StartStream`/`StopStream`/`ToggleStream`); die v4-Schreibweisen
  (`StartRecording`, `ToggleStreaming`, …) werden — wie bei echtem obs-websocket —
  mit `UnknownRequestType` (204) abgelehnt. Neu: `ToggleInputMute` (mit
  `inputName`-Validierung, 300/600) und Pause-Semantik; neues Event
  `InputMuteStateChanged` (Intent `Inputs`), Mute-Zustand läuft durch GUI und
  Snapshot. Der `Hello`/`GetVersion`-Payload ist unverändert v5-konform
  (`obsWebSocketVersion 5.0.0`, `rpcVersion 1`, vollständige
  `availableRequests`-Liste). Neuer CI-Vertragstest
  `tests/streamdeck_compat.rs` fährt exakt die Connect-then-Control-Sequenz
  der obs-websocket-js-basierten Stream-Deck-Plugins (inkl. Auth-Handshake,
  Batch-Refresh und v4-Ablehnung); ein ci_pinning-Guard pinnt die Vokabel.
  Die offiziellen Elgato-"OBS Studio"-Plugins sind native OBS-Plugins ohne
  obs-websocket; der Kompatibilitätshebel für Stream Decks ist die
  v5-Protokolloberfläche selbst.

- feat(m5): extend the OBS WebSocket v5 surface with the replay-buffer action
  set (`GetReplayBufferStatus`, `StartReplayBuffer`, `StopReplayBuffer`,
  `ToggleReplayBuffer`, `SaveReplayBuffer` mit optionalem `saveReplayPath`)
  und Studio-Mode (`GetStudioModeEnabled`, `SetStudioModeEnabled`) — neue
  `ReplayBufferStateChanged`/`ReplayBufferSaved`/`StudioModeStateChanged`-
  Events mit korrektem Intent-Routing, Deck-initiierte Replay-Saves landen im
  Videos-Ordner, und Compat-Vertragstest + Pinning-Guard decken die neuen
  Aktionen ab.
- docs: Replay-Buffer- und Studio-Mode-Deck-Aktionen in der Stream-Deck-
  Anleitung dokumentiert (Repo-Doku + Wiki, alle Sprachen).
- feat(m6.9): **Per-Plattform-Stream-Metadaten** (#214) — der Stream-Info-
  Editor im kombinierten Chat-Dock führt Reiter ein (Alle Plattformen /
  Twitch / Kick / YouTube); jede Plattform behält ihre eigenen Titel- und
  Game-Entwürfe, „Auf alle anwenden" pusht jeden Plattform-Entwurf in
  einem Batch (leere Entwürfe werden übersprungen), Plattform-Reiter haben
  einen dedizierten Apply-Knopf. i18n EN/DE, Doku in twitch-chat.md und
  Bedienungsanleitung, Pinning-Guard erweitert.

- feat(alerts): **Per-Source-Rate-Limiting** — die Alert-Ingest-Queue
  drosselt jetzt pro Lieferkanal (`AlertSource`: Twitch EventSub,
  Streamlabs-Webhook, Kick, YouTube, lokale Vorschau) auf
  `ALERT_SOURCE_WINDOW_CAPACITY` (24) Events pro Quelle und 10-Sekunden-
  Fenster. Überschüsse eines Spam-Bursts werden verworfen und als genau
  **eine** lokalisierte Unterdrückungszeile („… N weitere Alerts
  unterdrückt (Rate-Limit)“) in beiden Docks sichtbar gemacht; die
  Quellen-Lanes sind unabhängig — eine spammingende Plattform kann den
  anderen nichts wegnehmen. Die lokale `push`/`drain`-Route (Vorschau,
  Tests) bleibt unbegrenzt; Tests nutzen eine injizierbare Uhr.

- feat(alerts): **YouTube-Engagement-Alerts** — Super Chats, Super Sticker
  und neue Mitglieder werden aus dem bestehenden Innertube-Poll-Feed des
  Chat-Workers geparst und in die Alert-Pipeline eingespeist:
  `liveChatPaidMessageRenderer` → `Donation` (Super Chat; Betrag/Währung
  aus dem `purchaseAmountText`-Display inkl. Locale-Formate wie `$19.99`,
  `5,00 €`, `US$ 3.50`, `₹1,000.00`), `liveChatPaidStickerRenderer` →
  `Donation` (Super Sticker; `moneyChipBackgroundColor` als Tier-Label),
  Willkommens-Membership-Ticker → `Follow` (neues Mitglied; Monats-
  Milestones bleiben bewusst außen vor). Nicht parsebare Beträge werden
  ehrlich verworfen statt als `0.00` anzukommen. Die Events laufen über
  denselben Alert-Kanal wie Kick und erscheinen mit `[YouTube]`-Badge in
  beiden Docks, lokalisiert über die bestehenden Alert-Kind-Keys. Tests:
  Parser-Unit-Tests (inkl. Locale-Beträge), Worker-e2e über die lokale
  HTTP-Fixture, GUI-Render-Test, erweiterter ci_pinning-Guard.

- feat(alerts): **Kick-Engagement-Alerts** — Subscriptions und Gift-Subs von
  Kick werden jetzt aus dem bestehenden Pusher-Chat-Stream geparst und in die
  Alert-Pipeline eingespeist: `SubscriptionEvent` → `Subscribe` (Tier aus
  `subscription_plan_name` mit Fallbacks), `GiftedSubscriptionsEvent` →
  `GiftSub` (Anzahl aus der Empfängerliste bzw. `quantity`, Gifter aus
  `gifter_username`/`username`). Der Worker führt die Events auf einem
  eigenen Alert-Kanal parallel zu den Chat-Nachrichten; die `MultiChat`-
  Fassade exponiert die Receiver (`Chat::alerts()`/
  `MultiChat::alert_receivers()`) und der GUI-Reconcile drainiert sie in
  dieselbe Ingest-Queue — Kick-Alerts erscheinen mit `[Kick]`-Badge in beiden
  Docks, lokalisiert über die bestehenden Alert-Kind-Keys (keine neuen
  i18n-Keys nötig). Tests: Parser-Unit-Tests, Worker-e2e über eine lokale
  WebSocket-Fixture, Fassaden-Tests, GUI-Render- und Quellpin-Tests plus
  neuer ci_pinning-Guard.

- feat(alerts): **Raid-Richtung konfigurierbar** — die Raid-Alerts sind jetzt
  in den Alert-Einstellungen richtungssteuerbar: **Raid raus**
  (`from_broadcaster_user_id`, bisheriges Verhalten), **Geraidet**
  (`to_broadcaster_user_id`) oder **Beide Richtungen** (zwei Subscriptions,
  eine pro Condition-Feld — Twitch erlaubt beide Felder nicht in einer
  Condition). Die Wahl liegt als `RaidAlertDirection` in der persistierten
  Konfiguration (serde `out`/`in`/`both`), fließt in `EventsubWsConfig` ein
  und der Konfigurationsvergleich in `apply_alerts_eventsub` startet den
  EventSub-Worker neu, sobald die Richtung wechselt — die Subscriptions
  werden mit der neuen Condition neu angelegt. Labels EN/DE, neuer
  Richtungstest (Out/In/Both-Bodies, Key-Roundtrip) und erweiterter
  ci_pinning-Guard.

- feat(chat): **Shared-Chat-Raumnamen** — das `↦`-Badge im kombinierten Dock
  löst die numerische `source-room-id` jetzt über eine gecachte Helix-
  `users`-Abfrage zum Channel-Login auf (`SharedRoomNameService` mit
  128-Einträge-Cache, In-Flight-Kollaps und Raw-ID-Fallback). Die Abfrage
  läuft einmal pro Kanal im Hintergrund (niemals pro Frame), Credentials
  kommen zur Dispatch-Zeit aus dem OS-Tresor und werden nie geloggt oder
  persistiert. Gepinnt durch den ci_pinning-Guard und einen echten
  ureq-Puppet-Test gegen einen lokalen Helix-Doppelgänger.

- feat(chat): **Twitch Shared-Chat-Attribution** — der IRC-Parser führt das
  Tag `source-room-id` (der Raum, aus dem eine Nachricht in einer Shared-Chat-
  Session stammt) als `ChatMessage::source_room_id` durch die Pipeline; das
  kombinierte Dock zeigt dafür ein `↦ <room-id>`-Badge mit übersetztem
  Tooltip (EN/DE). Eigene Nachrichten und alle Kick/YouTube/Alert-Zeilen
  bleiben unverändert (kein Tag → kein Badge). Gepinnt durch den synthetic-
  Test `parses_shared_chat_source_attribution` (echte IRC-Zeile aus der
  Twitch-Doku) und den Guard in `chat_dock_supports_kick_and_youtube`.

- ci(security): **Täglicher PAT-Expiry-Guard** — neuer Workflow
  `pat-expiry-guard.yml` prüft `SCOOP_BUCKET_TOKEN` täglich live (Auth-Probe
  gegen `/user` plus Scope-Probe gegen exakt den Bucket-Pfad, den die
  Promotion touchiert — die 403-Fehlerklasse vom 20.09. surface so innerhalb
  eines Tages statt erst bei der nächsten Promotion) und reconciliert eine
  `pat-rotation`-Reminder-Issue gegen das Ablaufdatum in der Repo-Variable
  `SCOOP_BUCKET_TOKEN_EXPIRES_AT` (14-Tage-Warnfenster, schließt sich nach
  der Rotation selbst). Ohne Secret: Warnung statt Fehlschlag (wie in
  `weekly-promotion.yml`). Gesichert durch den Pinning-Guard
  `pat_expiry_guard_watches_the_scoop_bucket_token`.
- docs(winget): **winget-pkgs-Submission-Flow designed** — nach jeder echten
  Promotion öffnet ein neuer `submit-winget`-Job automatisch den PR auf
  `microsoft/winget-pkgs`: `wingetcreate submit` mit dem byte-verifizierten
  `winget-manifest-<tag>`-Artefakt (keine Regeneration), Dedup gegen
  Katalog-Ordner und offene PRs, abgeschaltet ohne `WINGET_SUBMIT_TOKEN`
  (Phase-A-Rollout wie beim Scoop-Bucket). Spec in
  `docs/winget-pkgs-submission.md`, verlinkt aus `docs/release-platforms.md`.
- packaging(aur): **PKGBUILD auf 0.65.0.alpha.208 gebumpt** — erste
  vollständige AUR-Vorbereitung mit echten sha256sums (AppImage + Icon aus
  den Release-SHA256SUMS, rivulet.desktop aus dem Repo) statt `SKIP`, plus
  generierte `.SRCINFO`. AUR verbietet Bindestriche in `pkgver`
  (PKGBUILD(5)): das promoted Tag steht als dots-Pkgver
  (`0.65.0.alpha.208`), die Source-URLs nutzen einen expliziten `_tag` im
  Upstream-Format (`v0.65.0-alpha.208`). Der Weekly-Check vergleicht
  hyphen-normalisiert; der AUR-Push bleibt extern/manuell
  (Hand-off in docs/release-platforms.md).
- feat(chat): **Stream-Info-Editor im kombinierten Chat-Dock** — Titel und
  Spiel/Kategorie pro Plattform einzeln oder mit einem Klick für alle
  konfigurierten Plattformen ändern (Twitch Helix, Kick Public API,
  YouTube Data API; Game-/Category-lookup vor dem Metadata-Call). Ehrliche
  Per-Plattform-Outcomes (ein Fehler blockiert die anderen nie), Anwendung
  auf einem Background-Thread, Tokens nur zur Laufzeit aus dem
  OS-Credential-Vault. Gesichert durch erweiterte
  `twitch_chat_dock_is_wired_and_covered`-Pins und 6 neue GUI-Tests.
- ci(release): **Temporäre Release-Branches werden automatisch gelöscht** —
  neuer `cleanup_release_branch`-Job in `release.yml` nach dem GitHub-Release;
  Tag-Anchor-Safety-Rule (Löschung nur, wenn Branch-Tip exakt der getaggte
  Commit ist, sonst Behaltung zur manuellen Prüfung), idempotent bei fehlendem
  Branch/Tag. Verhindert die Akkumulation verwaister `release/v*`-Branches
  (200 hatten sich angesammelt). Pinned durch den neuen
  `alpha_release_cleans_up_its_temporary_branch` ci_pinning-Guard.
- feat(m7): **Headless CLI MVP (`rivulet-cli`, `rivulet record`)** — neue Crate
  als dünnster Wrapper um die Engine (Push-Modell: RGBA-Frames via
  `process_raw_frame`, optionale stille Test-Audiospur via `push_audio_frame`).
  TOML-Config (`--config`) plus Flag-Overrides (`--output/--duration/--width/
  --height/--fps/--audio/--container`), strenge Stream-Trennung (JSON-Status-
  Events auf stdout: `started`/`progress`/`stopped`; Diagnostics auf stderr),
  dokumentierte Exit-Codes (0 Erfolg inkl. graceful SIGINT/SIGTERM-Finalize,
  1 Runtime-Fehler, 2 Config-Fehler mit benanntem Key), Library-Pfad
  (`rivulet_cli::record` / `RecordJob` mit austauschbaren Sinks) und
  test-seitige Verifikation (valides MP4 mit `ftyp/moov/mdat/avc1`). Schema
  und Exit-Codes sind durch den neuen `cli_mvp_schema_and_docs_are_pinned`
  ci_pinning-Guard gesichert; Spec W1 (CLI-Referenz + ACs) aktualisiert.
  [#186](https://github.com/thoser666/Rivulet/issues/186)

- docs(m7): **M7-Spec und Workstream-Issues („Render-First“-Meilenstein)** —
  neue Spec [`docs/m7-automation.md`](docs/m7-automation.md) mit den drei
  Säulen (Headless-CLI `rivulet record`, deterministische Pipeline mit
  injizierbarer Clock + Reproducible-Run-Vertrag, CI-freundliches Rendering)
  und vier Support-Workstreams (reproduzierbare Distributions-Inputs,
  Pipeline-Inspector, deterministische Tests als Golden-Frame-/PTS-Helfer,
  Scene-Item-Copy/Paste-API nach OBS-32.2-Parität). Sieben Issues (#186–#192)
  auf dem M7-Meilenstein mit ACs aus der Spec; README-Checkliste verlinkt,
  Quality-Gate-§ M7 mit Statuszeile versehen. Empfohlener Einstieg: #186
  (Headless-CLI).

- core(stream): **VOD-Track-Streaming-Marker (Issue #78, letzter offener Punkt)** —
  bei aktivem VodTrack tragen beide Streaming-FLV-Tails den Marker
  `metadatacreator=Rivulet-ivod` in ihrem `flvmux` (`mux` im Streaming-only-
  und `mux_stream` im Dual-Output-Graph), sodass das FLV-onMetaData die
  VOD-Session sichtbar macht. Design-Entscheidung, im Quality-Gate
  dokumentiert und per ci_pinning gepinnt: Stock-GStreamer-flvmux serialisiert
  nur die Properties `metadatacreator`/`encoder` plus die Tags
  duration/filesize/creator/title — ein literal `ivod`-AMF-Key ist mit
  Stock-Elementen nicht emittierbar und in keinem öffentlichen Protokoll
  (OBS/FFmpeg/GStreamer) beschrieben; der Marker trägt daher das
  `twitch_ivod_flag()`-Signal drahtsichtbar, ohne ein unbelegtes
  Wire-Element zu erfinden. Inaktive Sessions bleiben byte-identisch zum
  VodTrack-freien Graph. Drei neue Pipeline-Vertragstests (Marker in beiden
  Buildern inkl. Property-Nachweis am geparsten Element, inaktiv = keine
  Marker-Fragmente).

- gui(stream): **VOD-Track-Settings-UI (Issue #78)** — der Stream-View erhält
  einen aufklappbaren Abschnitt „VOD-Track“ mit zwei expliziten Schaltern
  (aktivieren + in die Aufnahme aufnehmen) und dem Leakage-Safety-Hinweis;
  beide Stream-Start-Pfade (Button und OBS-WebSocket-Befehl) hängen den
  daraus abgeleiteten `VodTrack` an die Engine-Settings an, sodass die neue
  `audio_src_vod`-Aufnahme-Branch ohne Konfigurationsdatei nutzbar ist.
  i18n EN/DE, vier neue GUI-Tests (Ableitung, beide Startstellen,
  Runtime-only-Konvention, i18n-Beidseitigkeit).

- core(stream): **VOD track recording branch (issue #78, Z78-1–Z78-4)** — in a
  dual-output session an active `VodTrack` now emits a third, independent
  audio branch (`audio_src_vod`) into the recording muxer alongside the
  System/Microphone tracks, using the same named-request-pad mux-leg pattern;
  the live FLV stream path is never touched. PCM frames reach the branch via
  the new `push_audio_vod`, and enabling VOD without `recorded == true` still
  emits nothing (leakage safety preserved). Covered by pipeline-string
  contract tests (branch present when active, absent when inactive or
  streaming-only, redacted surfaces stay clean, dual-output pipeline parses)
  and documented in the M3 completion report.

- ci(guard): **apt package parity is now checked repo-wide** — the guard
  added with the libasound2-dev nightly fix compared only ci.yml against
  nightly.yml. It now covers every workflow that installs apt packages via
  equivalence groups: the Linux build dependency steps of ci.yml,
  nightly.yml, build-package.yml and security.yml (CodeQL), the fuzz build
  dependency steps of ci.yml and fuzz-deep.yml, and the flatpak tooling
  steps of flatpak-build.yml and distribution-readiness.yml. The first run
  on the extended guard immediately found real drift — security.yml's
  CodeQL build was missing `libasound2-dev` — and the parser now also
  handles the inline (`install -y a b`) and two-packages-per-line forms
  used by those workflows.

- a11y(ui): **WCAG 2.5.8 minimum target size enforced (ui-008)** —
  icon-only buttons (⚙ filter, 🗑 remove, ↩ reply, ✕ cancel) and compact
  controls could undershoot the 24×24 CSS-px minimum because egui's stock
  `interact_size.y` is 18 px and its `.small()` button variant skips the
  floor entirely. `theme::init` now raises the global
  `spacing.interact_size.y` floor to `theme::MIN_TARGET_SIZE` (24 px) in
  both schemes — which sizes every `Button`, `DragValue`, `Slider`,
  `Checkbox`, `ComboBox` and collapsing header correctly — and the new
  `theme::icon_button` pins an explicit 24×24 target for glyph-only
  controls. Tests allocate real widgets via `ctx.run_ui` and assert the
  allocated rects.

- a11y(ui): **prefers-reduced-motion is honored (WCAG 2.3.3, ui-005)** —
  preview fades (`animate_bool`) and scene-transition fades animated
  regardless of the OS motion setting. A new persisted motion preference
  (System/Full/Reduced, Settings → Motion) resolves against the OS
  reduce-motion state (Windows "Animation effects", macOS "Reduce motion",
  GNOME "Reduce animation"; probed at most every 10 s because the macOS/
  Linux queries spawn a subprocess). Under reduced motion egui's global
  `animation_time` drops to 0 so every `animate_bool`-based fade snaps to
  its target, and scene-transition Fades collapse to Cuts (Studio "Take"
  included). egui 0.36 has no built-in reduced-motion option, so the
  preference is applied manually via `theme::apply_motion`.

- ci(guard): **apt package parity between ci.yml and nightly.yml is now
  enforced** — the nightly build broke for over a week because
  `libasound2-dev` was added to ci.yml's Linux dependency steps but never
  mirrored into nightly.yml, and nothing compared the two lists. The new
  `scripts/check-apt-parity.py` parses both workflows' `apt-get install`
  steps and asserts lockstep: the Lints clippy dependency lists must be
  exactly equal, and the `build_and_test` Linux lists may differ only by the
  pinned CI-only test tools (Xvfb/xdotool set). Wired into the CI Lints job
  and the pre-push fast-guard stage with a `--self-test`; a pinning test
  keeps the checker itself wired up.

- a11y(ui): **global status surface in the sidebar footer** — a failure
  raised in a background tab (chat account, plugin load, alerts ingestion,
  OBS WebSocket, export …) used to stay invisible until the user navigated
  to the owning view. The app now aggregates all view-local status fields
  into one global issue (`collect_global_issue`, typed by severity
  Error > Warning > Info, ties resolved to the earliest view in sidebar
  order) and shows it in the sidebar footer with a localized severity
  prefix and the origin view; clicking it jumps straight there. The entry
  expires 30 s after the issue first appeared (renewed when a different
  issue takes over) so one-shot confirmations don't linger. Positive and
  idle statuses are classified out (`scene_status` confirmations, service
  "stopped" idle states, keyring saves) via locale-independent matching;
  the inline view displays stay untouched. Pinned by five GUI tests
  (aggregation, severity order, idle filtering, service warnings, stamp
  renewal). Audit finding ui-007, now closed in `docs/ui-audit.md`.
- fix(ci): **nightly is green again** — three independent rot causes:
  (1) the nightly's Linux jobs never installed `libasound2-dev`, so the
  `alsa-sys` build script (pulled in via cpal/midir) panicked and failed
  Lints + ubuntu since the audio crates landed; (2) the dtolnay
  rust-toolchain branch pin and the four CodeQL v4.37.9 pins had drifted,
  failing the stale-pin job (all bumped to current: stable tip
  6bed0761, codeql-action v4.38.0); (3) SignPath's two-segment tags
  (`v2.3`) were rejected by the pin checker's 3-segment-only semver
  regex, reporting a false "no stable semver tags found" error — the
  checker now parses `X.Y` as `X.Y.0`, and the dormant SignPath path was
  moved to the reviewed v3.0 tag (input-identical surface, verified
  against the upstream action.yml diff).
- a11y(ui): **WCAG-AA button states + widget-contrast CI gate** — the
  active/hovered button fills use a deeper accent (teal 800) with a pinned
  light widget text so pressed/hovered buttons meet WCAG AA in both schemes
  (previously ~2.68:1 dark / ~3.49:1 light on the flat teal fill). egui
  paints button text from the widget-state `fg_stroke`, so both fills and
  their text are pinned in `theme.rs`; a new WCAG regression test mirrors
  the hovered-fill derivation exactly. `check-theme-contrast.py` now also
  checks the widget-state pairings — it parses the fill/text consts from
  theme.rs, reproduces ecolor's `linear_multiply` byte-exactly (guarded by
  a `--self-test`), and fails CI on any sub-AA pairing (audit finding
  ui-006, now closed in `docs/ui-audit.md`).
- feat(alerts): **combined alerts dock** — the Stream workspace gains a
  dedicated alerts dock beside the chat (middle column on wide windows,
  stacked below the chat on narrow ones): all drained alert events from
  every ingestion source (loopback webhook receiver, outbound EventSub,
  preview) merge into one live, bottom-anchored list regardless of
  platform, each line with the localized alert text and the origin
  platform badge. The list is bounded independently of the chat history
  (`MAX_ALERT_EVENTS = 200`, so a raid burst can never evict chat) and
  clearable via the header button (also discards pending undrained
  events). The chat-dock alert mirror stays. Pinned by a source-contract
  GUI test and the extended ci_pinning M5 guard; docs updated
  (alerts-ingest.md, twitch-chat.md, user-guide.md, README).
- fix(ci): **weekly promotion sets a git identity before tagging** — the
  annotated `weekly-latest` tag needs a committer, checkout configures
  none, and the scheduled run died with "empty ident name". The tag step
  now configures the `github-actions[bot]` identity (same as release.yml),
  and the ci_pinning guard pins the identity so the pointer cannot go
  stale silently again.
- feat(m10): **AI Creative Studio — sound/voice generation research** — the
  spec gains a sound-generation track (`docs/m10-ai-creative-studio.md` §6):
  alert SFX, jingles and spoken read-outs generated fully locally —
  **Stable Audio Open Small** (341M, free commercial license, on-device) as
  the SFX/stinger default, **Stable Audio Open 1.0** for longer jingles,
  **Kokoro-82M (Apache-2.0, CPU-capable)** for donation/sub voice read-outs;
  AudioLDM 2 excluded for license reasons. Chat model crafts the generation
  prompt, sounds are normalized and **assigned per alert kind** in the alert
  settings, user-supplied files stay replaceable at any time. Kill-switches
  extend with a dedicated "Sound/voice generator" toggle (off by default,
  same master/pause-while-live contract), the gate reviews CPU fallback and
  audio-mux non-blocking rules, and the ci_pinning guard pins all markers.
- fix(chat): **chat tokens live in the OS credential vault** — the combined
  dock's OAuth/session tokens are no longer serialized with the app config
  (final root fix for the CodeQL rust/cleartext-logging alert): the
  keyring-backed `ChatTokenStore` stores them per platform+channel in
  Windows Credential Manager / the Linux kernel keyutils / the macOS
  Keychain, and `ChatAccount` now carries **no token field at all** — the
  token is resolved per-connect via a callback straight into the worker
  config, so no struct derived from the roster can taint a logging sink.
  Tokens are deleted from the vault when an account is removed. The legacy
  migration moves pre-dock tokens into the vault, and the platform backends
  that the `keyring` crate needs are now actually enabled per target (they
  were compiled out before, so even stream keys failed with
  `NoStorageConfigured`). Tests: exact serialized-roster proof, vault
  round-trip, resolver-callback proof, post-migration token-freedom; static
  log messages in `MultiChat`.
- feat(chat): **combined multi-platform chat dock** — the dock no longer
  selects a single platform: it manages a list of accounts (one per
  platform) and connects one worker per account via the new
  `rivulet_core::MultiChat` facade. Messages from every connected
  platform appear in the same list with per-line platform badges; the
  send box broadcasts to all capable accounts with per-platform
  delivery feedback; threaded replies route back to the parent
  message's platform; alert entries keep their ingestion source's
  platform. The account list persists; legacy single-platform configs
  migrate on restore. 9 new core tests + 6 new GUI tests, i18n EN/DE.

- test(resources): **M6 resource report — 6 routed audio sources with full
  filter chains stay within the resource budget (final gate evidence for
  issue [#154](https://github.com/thoser666/Rivulet/issues/154))** —
  new Windows-gated harness `rivulet-core/tests/m6_resource_report.rs`
  measures a real, running recording session with 6 routed `Application`
  sources, each carrying the full filter chain (noise gate, expander,
  compressor, limiter, makeup gain, 10-band EQ): per-source appsrc push
  latency p50/p95/p99 = 12/14/60 µs (budget 5,000 µs), session CPU delta
  ≈ 0 vs. the identical 0-source baseline (budget 2%), working-set growth
  ≤ 3.2 MiB over the sustained window (budget 64 MiB), running-pipeline
  element histograms prove constant 16-element-per-source audio overhead
  (linear; video/mux path constant), and the produced MP4 carries exactly
  6 audio tracks + 1 video track. Engine gains
  `RivuletEngine::pipeline_factory_histogram` (element introspection for
  reports) and winapi gains the `psapi`/`processthreadsapi` features for
  `GetProcessMemoryInfo`/`GetProcessTimes` sampling. The report is written
  as resource-efficiency JSON to `target/m6-audio-resource-report.json`
  (validated PASS by `scripts/resource-efficiency-check.py`) and documented
  in [`docs/m6-audio-resource-report.md`](docs/m6-audio-resource-report.md);
  video-path frame time is honestly `N/A` (G5's capture-side gate).

- feat(audio): **macOS system-loopback per-app fallback (Phase 5 of issue
  [#154](https://github.com/thoser666/Rivulet/issues/154), M6, macOS)** —
  Application-kind audio sources now capture on macOS via the honest
  fallback: macOS has no per-application capture API, so the system loopback
  (the first input device matching BlackHole/Soundflower/VB-Cable — the same
  keyword list as the legacy System capture) is captured once and delivered
  to every routed Application source, with per-source volume/filters/mute
  still applied independently by the engine. `rivulet-audio` gains a
  macos-gated `app_audio_macos` module with the same surface as the Windows
  and Linux backends (`AppAudioCapture` delivering 48 kHz stereo f32 frames
  matching the routed appsrc caps, `list_audio_processes` with the loopback
  device listed first, cpal typed streams with the mandatory explicit
  `play()`, conversion/resampling on the worker thread). The Mixer shows a
  hint about the sharing semantics (`audio_app_fallback_hint`, EN/DE); the
  GUI per-app wiring is now `cfg(any(windows, linux, macos))` everywhere,
  pinned by the new `per_app_capture_gating_covers_all_backends` GUI test
  and the `m6_audio_routing_phase5_macos_fallback_is_pinned` ci_pinning
  guard. Without a loopback driver installed, capture fails with the
  descriptive install hint instead of recording silence.

- feat(audio): **PipeWire per-application capture backend (Phase 4 of issue
  [#154](https://github.com/thoser666/Rivulet/issues/154), M6, Linux)** —
  Application-kind audio sources now capture exactly one application's audio
  on Linux via a native PipeWire capture stream whose `target.object` points
  at the app's sink-input node (`media.class = Stream/Output/Audio`).
  `rivulet-audio` gains a linux-gated `app_audio_pw` module with the same
  surface as the Windows backend (`AppAudioCapture` delivering 48 kHz stereo
  f32 frames matching the engine's routed appsrc caps, `list_audio_processes`
  enumerating sink-input nodes via a registry roundtrip, ascending node-id
  order). Each capture owns a private PipeWire loop/context/connection so
  teardown never disturbs other captures; stopping is signaled via an atomic
  flag between iterate slices, with ordered teardown (listener → disconnect →
  drops). On Linux the `pid:<n>` device id carries the PipeWire node id —
  session-scoped handles on both platforms keep the engine and persistence
  platform-agnostic. The GUI picker/lifecycle/drain wiring is unified across
  Windows and Linux (`cfg(any(windows, linux))`); classification helpers are
  unit-tested without a daemon on every CI run; new ci_pinning guard
  `m6_audio_routing_phase4_linux_backend_is_pinned`; the Linux compile is
  verified against the CI package set (libpipewire-0.3-dev, libclang for
  bindgen).

- feat(audio): **WASAPI per-application capture backend (Phase 3 of issue
  [#154](https://github.com/thoser666/Rivulet/issues/154), M6, Windows)** —
  Application-kind audio sources now capture the exact process tree they
  target via the WASAPI process-loopback virtual audio device
  (`VAD\Process_Loopback`, Windows 10 2004+). `rivulet-audio` gains
  `AppAudioCapture` (event-driven shared-mode capture thread delivering
  48 kHz stereo f32 frames) and `list_audio_processes` (ToolHelp snapshot for
  the picker). The Mixer's Application-kind row shows a refreshable process
  picker; the selected pid becomes the source's `pid:<n>` device id. While a
  session is active the GUI starts one capture per routed Application source
  and drains frames through an mpsc channel into the engine's routed appsrcs
  (the engine is only touched from the UI thread). The activation's
  `PROPVARIANT` is `ManuallyDrop`-wrapped with a documented ownership contract
  so `PropVariantClear` can never free the Rust-owned params blob — a
  double-free caught by the round-trip test. Sources without a pid stay
  `pending_app` and are never activated; non-Windows platforms keep the
  pending-backend hint.

- feat(gui): **multi-track audio routing mixer (Phase 2 of issue
  [#154](https://github.com/thoser666/Rivulet/issues/154), M6)** — the Mixer
  view now hosts the routing matrix: add/remove sources (application, input
  device, output device, mixed), per-source volume slider, mute toggle, and
  the Record/Stream routing checkboxes. The same shared per-source strip is
  embedded as inline mixers in the Record and Stream views (routing badges
  instead of the matrix — one implementation, three placements, no UI drift).
  The per-source filter panel edits gate, compressor, limiter, expander,
  gain and the 10-band EQ, mirroring the legacy per-track filters so a
  source's chain sounds the same as the old System/Mic filters. Volume and
  mute changes apply live to a running session (the routed branches name
  their `volume` elements, and the engine retunes them in place).
  `audio_routing_v1` persists in the eframe app storage and the restore path
  seeds the engine so the first session starts with the saved routing. An
  empty source list keeps the legacy System/Microphone capture fully
  functional (opt-in routed mode); Application-kind sources carry a
  `pending_app` device id until the Phase-3 capture backends resolve them.
  i18n EN/DE with parity. 9 new GUI tests (persistence round-trip, engine
  sync, badges, placements wiring, i18n) + a ci_pinning guard for the GUI
  surface, the live-volume plumbing, and both-locale key parity.

- feat(audio): **multi-track audio routing engine core (Phase 1 of issue
  [#154](https://github.com/thoser666/Rivulet/issues/154), M6)** — audio
  sources are now first-class entities instead of a hardcoded
  System/Microphone pair: each `AudioSource` carries a stable id, its own
  volume/mute, a per-source filter chain (noise gate, expander, compressor,
  limiter, gain, 10-band EQ — availability-checked against the installed
  GStreamer element factories), and an independent record/stream routing
  decision. The engine API (`add_audio_source`, `set_audio_source_volume/
  muted/routing/filters`, `push_audio_source`) builds recording pipelines
  with one branch per record-routed source (its own AAC track in MP4/MKV),
  mixes all stream-routed sources into the single FLV track via `audiomixer`
  (single source bypasses the mixer), and wires both legs in dual output.
  Configuration persists as versioned `AudioRoutingConfig` JSON
  (`audio_routing_v1`; unknown schema versions are rejected, missing fields
  get defaults, and the legacy System/Microphone pair maps to two default
  sources). Starting a recording with audio enabled but no record-routed
  source logs a warning and produces a trackless recording instead of
  failing. 33 source-type tests, 10 engine tests (API round-trip, pipeline
  parse in all three output modes, per-source filter/volume rendering,
  end-to-end one-track-per-source), 2 new ci_pinning guards.

- docs(roadmap): **M6 status updated to 🚧 In progress** — 3 of 4 features
  are shipped and closed (#97 chat auto-clips, #98 multi-platform restream,
  #99 mobile/HTTP remote companion); multi-track audio routing remains the
  last item (design complete in `docs/m6-audio-routing.md`, implementation
  not started). The M6 quality-gate section now carries per-criterion status
  notes separating the shipped criteria from the pending routing/mixer-parity
  criteria and the resource report due with the routing implementation.

- feat(telemetry): **defined events are now emitted** — the M5 follow-up
  closed by issue #127. `SceneSwitch` lands once per successful scene change
  (studio take, scene list, in-app/global hotkeys, MIDI, OBS WebSocket);
  `ChatConnect { ok }` is recorded on each chat connection transition (true on
  `Connected`, false on `Disconnected`, `Off` and steady state stay silent);
  `RecordingError` accompanies every unhealthy `RecordingStop`, with the
  localized error text classified into a stable `TelemetryErrorKind`
  (`classify_record_error` in the GUI) so free-form text still never enters a
  batch. Pinned by the `m5_telemetry_opt_in_is_privacy_safe_and_pinned` guard
  and documented in `docs/telemetry.md`.

- docs(m10): **AI settings placement** — two levels so the Settings page stays
  lean: infrastructure lives in Settings (master switch, Ollama connection +
  model, pause-while-live, T2I backend), feature workflow lives on the
  Assistant tab (per-feature toggles, model choice, overlay folder, test
  events, gallery). `AiSwitches` serialization and the kill-path are
  unchanged. Pinned in README, the M10 quality gate, the spec, and
  `ci_pinning` (infrastructure in Settings, workflow on the Assistant tab).
- ci(distribution): **every active channel consumes the weekly promotion
  once per week** — the Weekly release promotion workflow now prepares Scoop
  (bucket push or artifact), WinGet (byte-verified manifest from the real
  MSI), Chocolatey (byte-verified package from SHA256SUMS), and AUR (bump
  status + hand-off) from the same promoted `weekly-latest` release, behind
  an `up_to_date` gate. External pushes (winget-pkgs PR, `choco push`, AUR)
  stay human-reviewed; artifacts make each a single copy-paste review per
  week.

- docs(roadmap): **M5 closed.** The last open issue, #50 (code signing), was
  kept open but moved out of the milestone — the remaining work is a
  maintainer certificate purchase (SignPath Foundation declined the free tier;
  Windows OV ~$100–200/yr, Apple Developer $99/yr; Linux GPG already active),
  not engineering. README M5 status flipped to ✅ Complete with honest
  annotations: the OBS compatibility bullet is reformatted as *moved to M11*
  (#147) instead of an open checkbox, the multi-channel distribution rollout
  is marked as continuing past the milestone (Stage 2 waits on external
  package reviews), and the quality-gates doc records the M5 closure with all
  three descopes. Milestone closed on GitHub with 5/5 issues resolved.

- fix(alerts): **webhook listener closes connections gracefully** — the
  forged-signature loopback test failed on macOS (`ConnectionReset` while
  reading the 403): the server rejected on the signature check and closed
  while the client's request body was still unread, so the peer kernel sent
  RST and destroyed the queued response (Linux/Windows deliver it anyway;
  macOS is the strictest). The listener now drains the announced body on the
  early-reject path (bounded) and every response closes gracefully — flush,
  `shutdown(Write)` FIN, then a short read-drain before drop — so a response
  can never be lost to an RST. Same hardening class as the earlier
  chat-fixture RST fix; no behavior change for valid requests.
- docs(roadmap): **M5 descope annotations** for an honest milestone closure:
  (1) the OBS plugin compatibility layer moves to M11 (new tracking issue
  [#147](https://github.com/thoser666/Rivulet/issues/147)) — the temporary
  native bridge is a transition convenience for existing OBS users, not a
  requirement for Rivulet's own plugin ecosystem; (2) the legacy "Plugin
  system (native Rust plugins)" checklist item is re-scoped to the WASM-first
  framing actually shipped (a native Rust plugin would just be a build of
  Rivulet itself); (3) issue #50 (code signing) is annotated as **waiting on
  certificate purchase** — SignPath Foundation declined the free tier
  (insufficient stars), so Windows needs an OV certificate and macOS needs
  Apple Developer, while Linux GPG signing is already active; (4) the macOS
  live on-device verification is marked **hardware-blocked** (one manual
  session on a physical Mac, no pending engineering work). README M5/M11
  sections, milestone overview table, docs/milestone-quality-gates.md and
  docs/macos-recording.md updated; no code changes.
- feat(plugins): **Phase 3 — capability approval + install flow** (plugin-system
  RFC): `rivulet_core::plugin_registry` scans the per-user install root for
  plugin bundles and owns the persisted approval store (`PluginApprovals`,
  per-plugin/per-capability decisions with default denial; sensitive
  capabilities `secrets`/`capture` stay denied for WASM at the policy choke
  point regardless of the stored approval). The GUI gains a Settings → Plugins
  section: discovered bundles show name/version/publisher/type/host-API/sandbox
  status before activation, a permission-review dialog records Approve/Deny per
  requested capability, and the enable toggle is blocked until every requested
  capability is decided. Decisions persist with the app state (eframe storage)
  and survive restarts. i18n EN/DE; 8 registry unit tests + 6 GUI approval-flow
  tests + `plugin_registry_phase3_is_implemented` pinning guard.
- fix(plugins): PR #142 green — three root-cause fixes on the Phase 2 branch:
  (1) **wasmtime 29 → 48.0.2** clears the six RUSTSEC advisories that failed
  `cargo audit`/`cargo deny` (RUSTSEC-2025-0046, -0118 and the wasi family);
  (2) **epoch-deadline arm after store creation** — with wasmtime ≥ 32 a fresh
  store under `epoch_interruption` traps with `interrupt` on instantiation
  (deadline == current epoch), so every host-import load skipped with
  `InstantiateError`; the runtime now arms a far-future deadline after store
  creation and `invoke_guarded` keeps setting the real per-call wall-clock
  deadline (new regression test `instantiate_with_epoch_interruption_does_not_trap_immediately`, 79 runtime tests);
  (3) **G5 benchmark smoke no longer times out** — the wasmtime dependency
  grew the cold cargo build past the smoke's 120 s subprocess budget; CI now
  pre-builds with `--no-run` (shared cargo cache) before the smoke step and
  the smoke's own timeout is 600 s. `packaging/flatpak/cargo/cargo-sources.json`
  regenerated for the wasmtime tree (1658 new vendored sources).

- spike(m10): code-gen quality spike harness (`scripts/codegen-spike/`) for the Creative Studio's
  model decision — five real overlay prompts (follower alert, goal bar, chat box, poll widget,
  emote rain), `run-spike.sh` driving Ollama with a strict JSON output contract + per-prompt
  metrics, `scripts/validate-overlay.py` objective validator (structure, no-remote/no-CDN,
  no-crash, size, `node --check` JS syntax, animation) with self-test, and a headless-Edge
  (WebView2-engine) screenshot harness for the visual pass. Doc correction: the previously
  listed `qwen3-coder:8b` does not exist in the Ollama library (30b/480b MoE only); the 8 GB-tier
  candidate is `qwen2.5-coder:7b` — model table + open questions + status tracker updated.
  **Spike executed** (RTX 4060 Ti 8 GB): `qwen2.5-coder:7b` wins as default — 4/5 prompts valid
  at 8–15 s (only miss: goal-bar transition/init); `devstral` (14 GB, CPU-offload) 2/5 valid at
  183–291 s + 3 timeouts, but the most complete outputs — quality pick for 16+ GB cards. Artifacts,
  metrics, and review index committed under `scripts/codegen-spike/results/`.

- docs(m10): AI Creative Studio (Spark-like) accepted into the M10 roadmap as a local-first
  chat-driven code-gen studio (browser-source overlays/widgets/scene packages + optional local
  emote/T2I), with first-class **off-switches**: all AI features off by default, a global master
  switch plus per-feature toggles (assistant / creative studio / emote-T2I) and an optional
  "pause while live" override — persisted, localized, mirrored on the M6 remote-companion
  permission pattern. New spec `docs/m10-ai-creative-studio.md` (Spark feature map, Ollama-code
  vs T2I research, platform upload constraints, kill-switch design), README M10 bullets (creative
  studio + AI off-switches + feature-parity rows), M10 quality-gate bullets, and the
  `m10_creative_studio_is_specified_in_readme_gate_and_spec` ci_pinning guard so the README / gate
  / spec cannot drift.
- feat(obs/ws): Mobile & HTTP remote companion (M6, [#99](https://github.com/thoser666/Rivulet/issues/99)) — a phone or browser on the LAN can switch scenes, start/stop recording, and (with explicit permission) start/stop streaming, driven through the authenticated OBS WebSocket v5 server from M5. New `rivulet-obs-websocket::companion` module serves a dependency-free mobile page (inline HTML/CSS/JS, no CDN; pure-JS SHA-256 fallback for `http://` LAN contexts with a FIPS 180-4 self-test) plus a `/config` JSON endpoint, over an explicit loopback/LAN bind (`BindAddress`, default `127.0.0.1`). Security model: LAN binding requires a non-empty obs-websocket password (refused with `io::ErrorKind::InvalidInput`), remote stream start/stop is gated behind `allow_remote_stream_control` (denied with status `205` + "Remote stream start/stop requires explicit permission" on a LAN bind), no access logging, and CSP/nosniff/no-store headers. GUI: Settings → Remote companion section (toggle, page port 4456, LAN bind, stream-control permission, status line, "Open page"), wired to the obs-websocket options via `start_with_options` while keeping the M5 loopback behaviour for local tooling; serde-persisted settings. Coverage: unit tests, end-to-end `tests/companion_smoke.rs` (page/headers, `/config`, permission gate denial+allow over a real client on `0.0.0.0`, LAN-needs-password refusal, missing-password close 4009, shutdown), `Remote Companion Smoke` CI job in the required aggregate, `m6_remote_companion_is_wired_up_and_pinned` ci_pinning guard, docs (`docs/remote-companion.md`, obs-websocket LAN section, README M6 bullet + platform matrix), i18n EN/DE (528 keys), CHANGELOG. Fixes the latent `obs_ws_restart`-never-reset flag while touching the obs-server restart flow.
- feat(distribution): AUR (Arch User Repository) as a distribution target —
  PKGBUILD downloads the AppImage from GitHub Releases, extracts it, and
  installs to `/opt/rivulet/` with desktop integration (icon, .desktop file,
  /usr/bin symlinks). CI validates the PKGBUILD against real releases via
  the Distribution Readiness workflow. No signing required.
- feat(plugins): Plugin System RFC (`docs/plugin-system-rfc.md`) — complete
  design for manifest format (`rivulet-plugin.toml`), WASM sandbox (WASI-based
  isolation), host API (core + capability-gated imports), capability model
  (default denial, user approval, sensitive-capability guardrails), and plugin
  lifecycle (Discovered → Loaded → Active → Inactive → Unloaded) with crash
  isolation, timeout enforcement, and resource limits. Builds on the VST3 host
  boundary shipped in M5 (Z96). Four plugin categories: UI Panel, Audio Effect,
  Video Filter, Integration. Native DLY bridge for OBS-compat and VST3.

- feat(plugins): Phase 1 — Plugin manifest parser and validator
  (`rivulet-core/src/plugin_manifest.rs`). Implements `rivulet-plugin.toml`
  deserialization with strict validation (reverse-DNS ID, semver, resource hard
  caps, platform whitelist, capability audit). 35 unit tests covering parse,
  validate, error variants, edge cases, and default denial.
- feat(plugins): Phase 2 — WASM runtime, sandbox, and lifecycle
  (`rivulet-core/src/plugin_runtime.rs`). wasmtime-based sandbox with
  fuel-based CPU metering per call and epoch-based wall-clock timeouts
  (interrupt traps and out-of-fuel both surface as `InitTimeout`, and the
  previous join-based timeout that arrested every load for the full timeout
  value is gone). Full RFC lifecycle on `PluginHandle`: `activate` /
  `process` / `deactivate` / `unload` with crash isolation and the
  Loaded → Initialized → Active → Inactive → Unloaded state machine
  (processing failure demotes to `Inactive`, deactivate failure unloads).
  Core host imports: `host_log`, `host_config_read`, `host_config_write`
  (host-managed key-value config), `host_time_now`, `host_ui_invalidate`
  (no-op without the `ui` capability). `WasmPluginRuntime::with_fuel` now
  honors its budget. 15 new tests (config round-trip, ui-capability gating,
  lifecycle transitions, process/data passthrough, timeout and fuel-trap
  enforcement, fast-load regression), 31 total. CHANGELOG guards pinned in
  ci_pinning (`plugin_runtime_phase2_is_implemented`).
- feat(distribution): Chocolatey as a distribution target — the second
  Windows package channel, usable before SignPath approval because the
  community repository accepts unsigned installers (with a moderator
  warning): deterministic package generator
  `packaging/windows/generate-chocolatey-package.ps1` renders
  `rivulet.nuspec` + `tools/chocolateyInstall.ps1` from a release tag with
  the portable-ZIP SHA-256 taken from the release's own `SHA256SUMS`
  (re-render byte-compare via `-ValidateOnly` catches drift) and normalizes
  the version for Chocolatey's no-dots prerelease rule
  (`0.65.0-alpha.163` → `0.65.0-alpha163`); Pester tests (8), a
  **Distribution Readiness → chocolatey** dry-run job, ci_pinning guard,
  and a new "Chocolatey" section in `docs/release-platforms.md` that pins
  the milestone-only submission policy (first beta, not weekly alphas —
  every version is a moderated PR).

- feat(distribution): weekly release promotion — the slow lane for
  package-manager channels: the scheduled **Weekly release promotion**
  workflow (`.github/workflows/weekly-promotion.yml`, Mondays 07:09 UTC,
  manual dispatch with an explicit tag supported) picks the newest published
  (== green; check-runs re-verified) release, moves the `weekly-latest` tag
  onto it (deliberately **no** release of its own — the in-app updater reads
  `/releases` and must keep following the fast lane), generates one digest
  changelog for everything since the previous promotion, and updates the
  Scoop bucket via `SCOOP_BUCKET_TOKEN` (falls back to manifest-as-artifact
  with a warning). `scripts/generate-release-notes.sh` gained `--from-tag
  <tag>` (promoted-range notes) and `--digest` (features listed, everything
  else rolled into per-section counts) with two new self-test cases; pinned
  by `weekly_release_promotion_is_scheduled_and_safe` in ci_pinning and
  documented under "Promotion cadence" in `docs/release-platforms.md`.

- feat(distribution): Scoop bucket — the first native Windows package channel,
  available already because Scoop (unlike winget) requires no code signing:
  deterministic manifest generator `packaging/windows/generate-scoop-manifest.ps1`
  renders `bucket/rivulet.json` from a release tag with the portable-ZIP
  SHA-256 taken from the release's own `SHA256SUMS` (a manifest can never
  reference an unverified binary; `[ordered]` throughout so re-renders are
  byte-stable and `-ValidateOnly` re-verification catches drift), Pester tests
  (5), a **Distribution Readiness → scoop** dry-run job, the live bucket
  repository [thoser666/scoop-bucket](https://github.com/thoser666/scoop-bucket)
  seeded with the v0.65.0-alpha.163 manifest (install:
  `scoop bucket add rivulet https://github.com/thoser666/scoop-bucket` &&
  `scoop install rivulet/rivulet`), ci_pinning guard, and
  `docs/release-platforms.md` Scoop section- feat(signing): CI notice for automatic SignPath activation — once all
  four `SIGNPATH_*` secrets exist, `check-beta-gate.py` appends "the next
  release signs automatically via SignPath Foundation" to the Beta-Gate
  step summary on every push (pure information, verdict-neutral); notice
  logic extracted into `signpath_note()` with a `--self-test` run by the
  beta-gate CI job and pinned by `beta_gate_checker_is_wired_up`- feat(signing): paste-in SignPath artifact configuration
  (`packaging/signpath/artifact-configuration.xml`) matching the release
  workflow's two upload shapes — a `<zip-file>` root Authenticode-signing
  `rivulet-gui.exe`, `rivulet.exe` and `rivulet-updater.exe`, and an
  `<msi-file>` root signing the MSI whole (no deep signing; the installed
  EXEs are signed in the first request) — plus the required `version`
  parameter the submit steps pass; portal setup after SignPath Foundation
  approval is now a paste-in, pinned by `code_signing_automation_is_wired_up`
  (workflow-vs-XML EXE/MSI coverage, parameter declaration, no pinned
  artifact-configuration slug) and documented in `docs/code-signing.md`
- feat(distribution): Flathub Stage 2 preparation — offline-cargo, reproducible
  Flatpak manifest `packaging/flatpak/org.rivulet.Rivulet.yml`
  (org.freedesktop.Platform/Sdk 25.08 + rust-stable SDK extension, with the
  llvm20 extension providing libclang to bindgen build scripts (libspa-sys),
  cargo builds
  fully offline over the pinned crate archives in
  `packaging/flatpak/cargo/cargo-sources.json` — 1239 crates generated from
  `Cargo.lock` by the official `flatpak-cargo-generator` at a pinned commit and
  consumed as merged flatpak sources (URL + SHA-256, extracted to
  `cargo/vendor/...`), `cargo/config.toml` vendored-sources mapping; honest
  finish-args for screen/audio capture, Vulkan/DRM, PipeWire/PulseAudio,
  stream-ingest + opt-in telemetry network and `$HOME` recordings), desktop
  file + AppStream metainfo + icon; new `.github/workflows/flatpak-build.yml`
  job that re-verifies the crate pin (drift guard), builds and runs the
  official Flathub lint (manifest/appstream/desktop) on the result, plus a
  dry-run **Distribution Readiness → flathub** job; honest scope: the Flathub
  submission PR and its permissions/appstream review stay the external gate
  (see `docs/release-platforms.md`)
- feat(distribution): WinGet Stage 2 preparation — deterministic winget
  manifest generator/validator `packaging/windows/generate-winget-manifest.ps1`
  (singleton manifest v1.6, canonical GitHub asset URL + SHA-256 + MSI
  `ProductCode`/`UpgradeCode`, `-ValidateOnly` re-verification), Pester-pinned
  (14 tests), plus a dry-run **Distribution Readiness → winget** job that runs
  the tests and renders/verifies the manifest against the real release MSI;
  honest scope: the `microsoft/winget-pkgs` submission PR stays the external
  gate (stable identity `Rivulet.Rivulet`, see `docs/release-platforms.md`)
- feat(alerts): native alert ingestion for the chat dock (M5) — new
  `rivulet-core::alerts_ingest` contract: `AlertEvent`/`AlertKind` (Follow,
  Subscribe, GiftSub, Donation, Raid), Streamlabs donation + Twitch EventSub
  follow/subscribe/gift/raid JSON parsers, Twitch EventSub HMAC-SHA-256
  signature verification (`verify_twitch_eventsub_signature`, pinned test
  vector, constant-time compare) and a bounded local `AlertIngest` queue
  (default capacity 64, oldest dropped, `Debug` never leaks entry contents);
  `AlertEvent` has no `Serialize` impl and `sanitize_message` strips control
  chars so events stay privacy-safe; GUI surfaces ingested events as
  color-accented chat-dock entries (Settings → Alerts toggle, honest
  local-only note, Preview button queueing one sample per kind, drain into the
  bounded chat list); i18n DE/EN (471 keys), GUI + core
  tests, docs `docs/alerts-ingest.md`, roadmap M5 Alerts row marked **Done**,
  ci_pinning guard `m5_alerts_ingest_is_native_localized_and_pinned`
- feat(alerts): opt-in loopback webhook receiver — new
  `rivulet-core::alerts_webhook`: dependency-free HTTP/1.1 listener bound to
  **127.0.0.1 only** (off by default) accepting `POST /webhook/streamlabs`
  (Streamlabs donations) and `POST /eventsub/twitch` (Twitch EventSub with
  HMAC-SHA-256 verification against the masked Settings secret; empty secret
  disables the route with 403), bounded bodies (64 KiB) and honest status
  codes (Twitch retries non-2xx); parsed events stream into the same
  `AlertIngest` push path and surface as chat-dock entries; honest scope:
  public HTTPS delivery from providers still needs a forwarder/HTTPS
  terminator or tunnel in front (documented follow-up, like the EventSub
  WebSocket transport); bind errors surfacing as Settings warnings, never
  crashes; i18n DE/EN (479 keys), core + socket-level e2e receiver tests
  (valid delivery + forged signature), docs `docs/alerts-ingest.md`
- feat(alerts): native outbound Twitch EventSub WebSocket transport — new
  `rivulet-core::alerts_eventsub`: dials `wss://eventsub.wss.twitch.tv/ws`
  (tungstenite + `rustls-tls-webpki-roots`, the same TLS stack `ureq` already
  uses) and keeps a `channel.follow` (v2) / `channel.subscribe` /
  `channel.subscription.gift` / `channel.raid` (v1) session alive with
  automatic reconnect; parses the session lifecycle (welcome/keepalive/reconnect/
  revocation) and pushes notification frames through
  `parse_twitch_eventsub_notification` into the same `AlertIngest`; creates
  the four subscriptions against the Helix API over TLS (masked client ID +
  user token, scopes `moderator:read:followers`, `channel:read:subscriptions`;
  token acquisition/refresh stays a documented follow-up); live Twitch
  delivery needs **no forwarder, no shared secret and no port**; tokens are
  never logged, never `Debug`-printed and never embedded in events; GUI
  Settings → Alerts gains an opt-in EventSub section (masked credentials,
  broadcaster ID, live connection indicator; missing credentials never dial
  out); i18n DE/EN (512 keys), protocol/unit + WebSocket-puppet e2e tests,
  docs `docs/alerts-ingest.md`, ci_pinning guard m5 extended
- feat(telemetry): M5 opt-in, privacy-first usage telemetry — Settings → Telemetry
  toggle (off by default, persisted; opting out clears pending events);
  identifier-free event model in `rivulet-core::telemetry` (enums/codes/booleans
  only, never titles, paths, URLs, stream keys or usernames; a deterministic test
  pins the serialized payload against free-form text); bounded reporter
  (`TelemetryReporter` auto-flushes at 128 events) with a `TelemetrySink`
  interface and **no transport wired in the shipped build** (nothing leaves the
  device; HTTPS ingestion backend stays a documented follow-up); `Startup` once
  per session and `RecordingStop { duration_secs, healthy }` from every platform
  stop path (Windows/Linux/macOS/aux); i18n DE/EN; docs in
  `docs/telemetry.md` + security policy section; ci_pinning guard
  `m5_telemetry_opt_in_is_privacy_safe_and_pinned`
- docs(signing): SignPath Foundation application **submitted** (Sep 2026);
  `docs/signpath-application-draft.md` now records the submission state and
  tracks review / production certificate / portal setup / secrets / first
  signed release as a checklist, and includes the reputation text as sent
- docs(signing): SignPath Foundation application draft
  (`docs/signpath-application-draft.md`) — ready-to-submit application text
  (project description, repo links, build-system openness, security
  posture), linked from `docs/code-signing.md`
- feat(wiki): Spanish as third wiki language — 11 new Spanish wiki pages
  (Home, Getting Started, Recording guide, Streaming, Troubleshooting,
  Windows/Linux/macOS, Discord Setup + Troubleshooting, Development
  Workflow) published to the GitHub wiki; every EN/DE page's
  language-switch line gains the Español link, `Languages.md` lists the
  new language; `check-wiki-translations.py` accepts `--locales de,es`
  (the workflow now checks EN/DE/ES pairs), translated pages are
  recognized by any known locale suffix regardless of configuration (a
  Spanish page is never mistaken for a canonical English page), and both
  sync scripts share the locale list via the new
  `scripts/check_wiki_locales.py` single source of truth (de, es, fr
  pre-registered — adding a language is now a purely mechanical step);
  `sync-wiki-translations.py` skips every translated stem, not just `-de`
- fix(signing): remove `permissions.actions: read` from build-package.yml —
  GitHub rejects a reusable workflow_call file with that top-level
  permission at startup (bisected as the root cause of the CI
  startup_failure on PR #124: with the permission, every CI run died before
  starting; without it, CI starts normally). It is also unnecessary here:
  on public repositories the default `github.token` downloads workflow
  artifacts without extra permission. The pinning guard and
  `scripts/test-signpath-config.py` now assert the permission is ABSENT so
  it cannot silently return; `docs/code-signing.md` gains a
  "Free signing options for open source" comparison table (SignPath
  Foundation free vs Azure Artifact Signing $9.99/mo vs purchased OV/EV
  certificates vs self-signed vs Apple's $99/yr with no free route vs free
  Linux GPG) with an explicit Rivulet recommendation
- feat(signing): SignPath Foundation Windows signing path — Windows
  artifacts (the three executables + the MSI) can now be signed via
  SignPath Foundation (free OV-level Authenticode for open source)
  through the official `signpath/github-action-submit-signing-request`
  action (pinned `c92b9587`, v2.3) instead of a locally held PFX: the
  unsigned files are uploaded as a GitHub artifact, signed in SignPath's
  HSM (the certificate never leaves the vault) and downloaded back into
  staging. `build-package.yml` gates the path on all four `SIGNPATH_*`
  secrets, gives it precedence over the PFX path (mutually exclusive) and
  adds `actions: read` for the artifact download; `scripts/check-beta-gate.py`
  criterion 4 now accepts **either** the PFX pair **or** the SignPath set
  for Windows (`missing_signing_secrets` / `windows_signing_satisfied`);
  new `scripts/test-signpath-config.py` validates the wiring (secrets,
  pin, upload → submit → copy-back round trips, precedence, wait flag)
  with 5 self-test cases; `docs/code-signing.md` gains the SignPath
  section with the honest hash-vs-file-based distinction (hash-based
  signing is a paid Code Signing Gateway feature); README updated
- feat(signing): Linux GPG signing + maintainer setup doc (issue #50) — the
  release pipeline now signs the Linux AppImage with a detached GPG signature
  (`rivulet-linux-x86_64.AppImage.asc`) when `LINUX_GPG_PRIVATE_KEY` is
  configured (`packaging/linux/sign-gpg.sh`: armored or base64 key import,
  optional `LINUX_GPG_PASSPHRASE`, throwaway keyring, detached ASCII-armored
  output); `build-package.yml` gates it on a new `linux_enabled` check and
  uploads the `.asc` next to the AppImage; `signing-e2e.yml` gains a Linux job
  that smoke-tests the full loop with a throwaway Ed25519 key (armored + base64
  import, verify, missing-key abort) via `packaging/linux/test-gpg-signing.sh`;
  new `docs/code-signing.md` maintainer guide covers all three platforms
  (Windows PFX export, macOS p12 + notarization credentials, Linux GPG key
  creation), verification, and troubleshooting; README code-signing section
  gains the Linux secret list and links the doc; ci_pinning guard
  `code_signing_automation_is_wired_up` pins secrets, scripts, e2e job, doc
  contents and README link so a signing regression fails CI
- docs(vst3): Z96-4 hosting contract, platform matrix, and gating — `docs/vst3.md` gains the binding Z96-4 section documenting what the `vst3` module does today (config/discovery/probe, host contract, Windows COM skeleton, skip-path tests), what it explicitly does **NOT** include (no full plugin stack/process call, no per-track GUI panel, no macOS/Linux host, no Qt UI plugins), the platform matrix with honest status per platform, and the CI gating rules (pinning guard `vst3_host_boundary_and_skeleton_are_wired`, Z96-3 skip-path semantics); `docs/vst3-host-boundary.md` platform matrix updated from "Next subtask" to the shipped state with the gating note; README M5 VST3 bullet rewritten to state contract + skeleton shipped with audio routing open and links to both docs; platform feature matrix row updated; ci_pinning guard extended to pin all Z96-4 doc markers. Closes the last open subtask of issue #96 (M5) — `check-user-guide-freshness.py` now derives feature topics **automatically from the GUI i18n keys**: every `.tr()`/`.tr_fmt()` key is grouped by its first-underscore prefix, and any prefix with ≥5 distinct keys (`MIN_KEYS_PER_TOPIC`) becomes a required topic unless listed in `GENERIC_PREFIXES`; `LABEL_OVERRIDES` fixes awkward labels (obs→obs-websocket, autoclip→Auto-Clip, ndi→NDI, vf→Video), `TOPIC_ALIASES` accepts localized spellings (Composition ↔ Quellen/Sources); a new GUI feature with its own key namespace extends the doc check with **no script edit** — the derivation immediately caught the undocumented 'Composition' topic (22 distinct keys) and the guide now covers it under its section 5 heading alias; `REQUIRED_TOPICS` stays as the explicit floor; extended self-test (derivation, generics filtered, alias accepted, missing-derived-topic fails), ci_pinning guard extended, `docs/wiki-translation-workflow.md` updated
- feat(docs): doc-freshness enforcement for wiki and user manual — `scripts/check-user-guide-freshness.py` derives the navigation surface from the GUI's `AppView` enum and fails CI when `docs/user-guide.md` misses a view or a shipped feature topic (Multistream, Auto-Clip, MIDI, Discord, obs-websocket, Sprache, Replay, Hotkeys); the user guide was updated to document Restream, Chat (Twitch/Kick/YouTube with send + budget), Auto-Clips, Discord Rich Presence, MIDI (incl. Learn-Mode/presets) and obs-websocket control; `check-wiki-translations.py` gains a configurable locale list (`--locales`, default `de`, EN canonical) so future languages extend checking without script changes; `audit-wiki-links.py` gains a staleness report (`--stale`, optional `--strict`) comparing repo-doc mirrors against their wiki pages' last-modified dates; the wiki job now also runs on every PR touching `docs/`, README or CONTRIBUTING (not only weekly); self-tests for both scripts, ci_pinning guard `docs_freshness_is_ci_enforced`, `docs/wiki-translation-workflow.md` extended
- feat(vst3): VST3 host-boundary skip-path tests (Z96-3) — 8 new tests covering every `SkipReason` variant (BundleNotFound/BundleInvalid/NoFactory/NoProcessor/HostError) through mock hosts, verifying that skipped plugins never load into the active process, the chain always produces one result per plugin even when all are skipped, partial-skip chains preserve loaded/skipped separation, and chain validation remains independent of load results. Tests are deterministic (no plugin binary required) and designed so real plugin binaries can be added later without removing the test-only boundary tests
- feat(vst3): Windows VST3 COM host skeleton (Z96-2) — `WindowsVstHost` struct with `resolve_bundle_path()` (absolute path passthrough + search-directory fallback for relative paths), `load_library()` (LoadLibraryW via `windows-sys 0.59` with null-handle guard), and `VstHost` impl dispatching through the four stages (BundleResolve → FactoryObtain → ProcessorCreate → Loaded); non-Windows stubs return `Skipped` for all plugins; auto-discovers `.vst3` bundles in `C:\Program Files\Common Files\VST3` and user directories; 14 unit tests (bundle resolution, library loading, discovery, error paths)
- feat(vst3): VST3 host runtime boundary (Z96-1) — `VstHost` trait with `load_plugin()` → `HostLoadResult` (Loaded/Skipped), `SkipReason` enum (BundleNotFound/BundleInvalid/NoFactory/NoProcessor/HostError), `HostHandle` opaque identity, `ChainLoadResults` summary type, `load_chain()` helper; skip-on-error pattern mirrors `SkippedFilter` (never fatal); `VstChain` remains validatable after load; 8 unit tests with mock hosts (success/skip/mixed/empty chain), `docs/vst3-host-boundary.md`
- feat(autoclip): chat-driven auto-clips (M6) — `SpikeDetector` with sliding-window message-rate threshold, configurable cooldown, and customizable `!clip` command parser; `AutoClipConfig` with validation; auto-clip toggle and settings (threshold, window, cooldown, command) in the Stream view; 16 unit tests, ci_pinning guard, 10 new i18n keys (EN/DE), README M6 updated
- feat(restream): multi-platform restream (M6) — add/remove restream targets in the Stream view with per-platform name, platform selector (Twitch/YouTube/Kick/Custom), ingest URL, and stream key; targets are persisted in app state, wired into `MultistreamSettings` before every stream start via `apply_restream_targets()`, independent health per target via the existing `StreamTargetState` telemetry; max 4 targets with duplicate-name protection, i18n (EN/DE, 14 new keys), 4 GUI unit tests, ci_pinning guard, README + platform feature matrix updated
- feat(i18n): complete multi-language support (M5) — wired all remaining hardcoded GUI strings through locale keys (461 keys EN/DE), added OS locale auto-detection on first launch (`LC_MESSAGES`/`LANG` env vars), added `all_keys_present_in_all_locales` parity test that fails CI if any key drifts between locales, created `docs/i18n.md` architecture doc, updated README M5 checklist and platform feature matrix. EQ band labels ("System"/"Mic") now translate correctly
- feat(gui): source delete hotkey (M5 OBS 32.2 parity) — the selected composition source/scene item can be deleted via the `delete_source` action in the existing hotkey registry, rebindable in Settings → Hotkeys with a `Delete` default (`key_name`/`vk_code` gained the Delete mapping; legacy persisted hotkey configs migrate to `Delete` instead of the placeholder binding via the new serde default). The shared dispatch (`dispatch_hotkey_action`) and the in-app focused-window path both route to `delete_selected_composition_source`, which respects the scene-local lock (locked sources are kept, localized status), clears the selection after removal, and works against the active scene (Studio Mode Preview when enabled). Scope is deliberately honest and documented: destructive and repeat-sensitive, `delete_source` is **in-app only** — never registered as a Windows OS-level global hotkey (would fire while the user types Delete in another app, unlike OBS where remove is also app-local) and never fires while a text field is focused (shares the `!wants_keyboard_input` guard so Delete keeps editing rename/chat input). A visible "Delete source" button was added to the Scenes composition panel next to Lower/Raise/Duplicate for discoverability. New EN+DE i18n keys (`hotkey_delete_source`, `composition_delete_source`, `composition_delete_hint`, `composition_source_locked`, `composition_source_deleted`); the Hotkeys hint updated to state the destructive-in-app scope. Tests: defaults/rebinding, serde round-trip + legacy migration, deliberate absence from `current_global_bindings`, deterministic action-dispatch (delete, lock guard, no scene/selection), and a source-contract pin that the in-app dispatch lives inside the text-input guard. New ci_pinning guard `m5_source_delete_hotkey_is_wired_and_pinned` ties README (checked), `docs/obs-vision-roadmap.md` (**Done**), `docs/hotkeys.md` (action table + in-app-only scope + matrix note) and the GUI wiring together so a silent regression fails CI. README M5 bullet and `docs/platform-feature-matrix.md` hotkeys row updated

- fix(security): resolve the 11 open code-scanning alerts — **#79/#80
  (DangerousWorkflowID, critical):** `.github/workflows/release.yml` checked
  out `github.event.workflow_run.head_sha` in a `workflow_run`-triggered
  workflow with `contents: write` ("untrusted code checkout"); a fork whose PR
  source branch is named `develop` passes the `branches: [develop]` filter and
  the release job would execute fork code with the repository token/secrets
  (pwn request). Both release jobs now check out the protected default branch
  by default (no event `ref`, fully reviewed code) and are gated on the
  triggering run's repository ownership
  (`head_repository.full_name == github.repository`, with the
  `workflow_dispatch` escape), so a foreign fork's CI completion can never
  start a release. **#70–#78 (rust/hard-coded-cryptographic-value):** all nine
  were deterministic OBS auth handshake test vectors (scripted
  password/salt/challenge feeding `compute_secret`/`compute_auth_response` in
  `rivulet-obs-websocket`), confined to `#[cfg(test)]` modules and integration
  tests — dismissed with the canonical `used in tests` reason. New ci_pinning
  guard `code_scanning_alerts_are_resolved_and_pinned` asserts release.yml
  never restores the event-head checkout and carries the ownership guards, and
  that `docs/security.md` keeps documenting the dismissal policy (new
  "Code scanning alert management" section)
- build(ci): prepare the Windows GStreamer provisioning for the 1.28 installer generation — the 1.28 series replaced the classic runtime+devel MSI pair with ONE unified Inno Setup `.exe` installer (cerbero), which the previous inline CI install logic could not handle. All three Windows paths (`ci.yml`, `build-package.yml`, `nightly.yml`) now install through the new shared helper `packaging/windows/install-gstreamer.ps1`, which auto-detects the generation (MSI pair ≤ 1.26 vs. unified `.exe` ≥ 1.28), downloads via cache → mirrored release → freedesktop.org with SHA256 verification against the official `.sha256sum` sidecar (the 1.28 installers are NOT Authenticode-signed), installs silently (`msiexec /qn` or `/VERYSILENT /TYPE=devel /DIR=` with a `/PORTABLE=1` retry for non-elevated hosts) into the fixed `C:\gstreamer\1.0\msvc_x86_64`, and exports the identical env contract as before. The 1.28 path was fully verified locally: SHA256-matched `1.28.6` installer, silent admin install (~3.5 min), 542 plugin DLLs incl. x264/libav/flv, pkg-config resolves 1.28.6, `cargo check -p rivulet-core` green against the 1.28.6 headers (gstreamer-rs 0.25.3 unchanged). `mirror-gstreamer-msi.sh` now auto-detects the `.exe` generation so future 1.28.x versions can be mirrored unchanged; the current pin stays 1.26.11 (the MSI-era head) — moving to 1.28.x is now a one-line pin change plus a mirror run, see the new `docs/gstreamer-ci.md`; ci_pinning guard extended to pin the helper contract
- build(deps): upgrade the Windows CI GStreamer runtime 1.24.13 → 1.26.11 — 1.24 has reached EOL and 1.24.13 dates from June 2025; 1.26.11 (March 2026) is the current, supported head of the 1.26 series, which is the newest release still shipping classic per-component MSIs that CI installs silently (`msiexec /qn`). The 1.28 series replaced the MSIs with a unified cerbero `.exe` installer, which needs its own install step before it can be adopted (mirroring 1.28.6 was attempted first and rejected for exactly this reason). Both MSIs (runtime 88 MB, devel 352 MB) were mirrored to the `gstreamer-msi-1.26.11` release so CI keeps the mirror-first download strategy with freedesktop.org fallback; version pins bumped in `ci.yml`, `build-package.yml`, `nightly.yml` and the `mirror-gstreamer-msi.sh` default, cache keys re-keyed to `gstreamer-msvc-1.26.11` so stale 1.24 caches cannot be restored. The Rust bindings (gstreamer-rs 0.25.3) are already current and stay on the API/ABI-stable 1.x contract. New ci_pinning guard `windows_ci_installs_one_consistent_gstreamer_version` enforces that all Windows CI paths pin the same version, the mirror-first strategy stays intact and no EOL 1.24.13 reference returns; the 28 pipeline-string tests plus the full 3-platform matrix are the behavioral safety net for pad-linking differences (the flvmux hardening from PR #105 was a 1.24-specific parser behavior)
- fix(release): audit all softprops `files:` lists and fix the two remaining upload-overlap issues — (1) the tag-based beta/rc/stable release path in `ci.yml` still named `release-assets/SHA256SUMS` explicitly IN ADDITION to the `release-assets/*` glob, the exact double-upload that failed alpha.138 (`Not Found` on update-a-release-asset, manifest missing); the duplicate is removed and the glob-only contract documented in the workflow; (2) the Linux and macOS build jobs both uploaded a bare binary named `rivulet-gui`, and the release job's `actions/download-artifact` (`merge-multiple: true`) collapses same-named files from different artifacts into ONE file — the live alpha.138 SHA256SUMS listed `rivulet-gui` exactly once, so one platform's bare binary silently vanished. Both stage steps now create platform-qualified upload copies (`rivulet-linux-x86_64-gui`, `rivulet-macos-aarch64-gui`); packaging continues to read the shared `staging/rivulet-gui`. ci_pinning guards extended: `updater_verifies_release_checksums_before_install` now also enforces the glob-only SHA256SUMS attachment on the tag path, and the new `build_package_artifacts_have_platform_unique_basenames` guard pins the unique-basename contract
- docs(m6): add the Multi-Track Audio Routing feature spec (record/stream) — new `docs/m6-audio-routing.md` under the M6 Creator Toolkit: named per-app audio sources (Game, Spotify, Discord, ...) with per-source filter chains, volume and mute, a record/stream routing matrix (checkbox per source × output), persistence across restarts, and per-platform capture (WASAPI per-app on Windows, PipeWire/PulseAudio per-app on Linux, system-loopback fallback on macOS); engine additions are sketched (`AudioSource`, `AudioRouting`, `AudioFilterChain`, source-management API, per-source GStreamer filter chains with a routing tee into record/stream muxes, FLV single-track mix for streaming) with backward compatibility for the legacy System/Microphone pair and `push_audio_track`; GUI adds per-source mixer rows plus inline mixers in the Record and Stream views (single control implementation, three placements) that also close the M5 macOS mixer gap; new EN+DE i18n keys listed; M6-specific quality-gate checks defined (persist round-trip, routing separation test, zero-source warning, macOS fallback behaviour, 5+-source resource budget, i18n parity guard); out of scope: VST3 hosting, cloud remote routing, MIDI switching, ASIO. README M6 roadmap bullet, the M6 quality gate in `docs/milestone-quality-gates.md`, and the new ci_pinning guard `m6_audio_routing_is_specified_in_readme_gate_and_spec` pin the spec so the three cannot drift
- docs(m5): close the two remaining M5 Platform Parity gate gaps — new `docs/platform-feature-matrix.md` documents Windows/macOS/Linux feature parity (screen/window/region capture, game capture, audio incl. filters, recording pipeline, streaming, hotkeys, installers/update, i18n, accessibility, verification) with platform-specific limitations explicitly labelled (macOS: no game-capture hooks, no region picker, no audio filters/volume sliders/monitoring yet, compile-only CI; Linux: portal/PipeWire/X11 requirements and no Windows-style hooks); `docs/obs-websocket.md` gains a "Compatibility / risk boundary (M5 gate)" section marking the OBS WebSocket server as a protocol-compatible surface rather than an OBS Studio equivalent (127.0.0.1-only bind, optional auth, out-of-scope requests → `UnknownRequestType`, Rivulet-owned state); README and the M5 exit evidence in `docs/milestone-quality-gates.md` now link the matrix, and the new ci_pinning guard `m5_platform_parity_evidence_is_linked_and_pinned` pins both evidences so they cannot drift
- fix(release): attach SHA256SUMS exactly once — the alpha.138 release job failed after most uploads with `Not Found` on "update-a-release-asset": the softprops `files:` list named `release-assets/SHA256SUMS` explicitly IN ADDITION to the `release-assets/*` glob, so the same asset was uploaded twice concurrently; one upload won, the duplicate update request 404'd, and the release was left without the manifest the updater requires (every other asset incl. MSI/DMG/AppImage landed fine). The duplicate line is removed (the glob covers the manifest, the OSPS comment even documents that); a failed job rerun republishes the missing SHA256SUMS; ci_pinning guard `updater_verifies_release_checksums_before_install` extended to fail on a duplicate files: entry so the double-upload cannot regress
- fix(ci): pin the assets-image build to a Debian snapshot — the 404 persisted even with `No-Cache=true`: the `deb.debian.org` Fastly edge itself serves a stale Release index intermittently (same SHA passed on the PR runner while the push runner hit a bad edge), so no client-side cache knob can fix it deterministically. The build now points apt at `snapshot.debian.org` pinned to `20250901T000000Z` (immutable archive where index and pool are always consistent), dropping the base image's distro sources; verified locally (snapshot build green, offline asset run byte-identical) and the CI history confirms snapshot-pinned builds are immune to this class of skew
- fix(ci): force fresh apt index in the assets-image build — the push-run failure finally surfaced the real root cause (build-time output is no longer swallowed): apt 404'd on `libperl5.32_5.32.1-4+deb11u5_amd64.deb` from `debian-security`, the classic Debian CDN index/pool skew — the pinned Bullseye base image's cached package index is stale relative to the CDN edge serving the pool, so `apt-get install` fetched the old index (listing deb11u5) while the pool already moved on. `Acquire::http::No-Cache=true` forces the index to be fetched fresh from the origin on every build (plus `Acquire::Retries=5` for transient transport errors), so the listed and available package versions always match
- fix(ci): bake python3+git into the assets-check image at build time — `--network host` was not enough: the pull_request CI run still failed every attempt in ~2.5 s with no container output while the identical push run passed on a different runner, i.e. network-at-run-time inside the container is fundamentally unreliable on GitHub runners (default-bridge DNS blackhole, transparently kept by some runner images). The step now writes a two-line Dockerfile FROM the pinned `dpokidov/imagemagick:7.1.2-12` digest, bakes `python3` + `git` in ONCE via `docker build --network host` (host DNS, 3 attempts, cached layers make retries cheap), and the runtime container then executes generation + pixel comparison fully offline — no network, no flakes, by construction. Verified end-to-end locally (build green, offline run regenerates all 8 assets byte-identical, "All assets match the committed files"); ci_pinning guard updated to pin the build-time bake and offline runtime
- fix(ci): run the Lints assets container with --network host — after the retry wrapper landed, the pull_request CI run still failed all 3 attempts in ~2.5 s each while the identical push run passed on a different runner: the default Docker bridge on GitHub runners frequently has broken DNS while the host resolves fine, so apt inside the container cannot reach the archive no matter how often it retries. The container now shares the host network (`--network host`, mount and entrypoint behavior unchanged); locally verified that the exact command still regenerates all 8 assets byte-identical ("All assets match the committed files"); ci_pinning guard extended to pin the flag so it cannot be dropped again
- fix(ci): make the Lints assets check resilient to runner network flakes — the "Check generated assets are up to date" step runs the pinned ImageMagick container (`dpokidov/imagemagick:7.1.2-12` by digest), whose inner `apt-get update` needs the network on every fresh pull; transient runner/registry network failures made it exit 100 with no output, repeatedly failing the Lints job on ubuntu-latest (observed on PR #105). The step now retries the container run up to 3 times with a 10 s pause and gives apt its own retry/timeout knobs (`Acquire::Retries=3`, `Acquire::http::Timeout=20`), so a network blip cannot fail the job; verified locally that the pinned image regenerates all 8 assets byte-identical ("All assets match the committed files"). New ci_pinning guard `lints_assets_step_retries_the_pinned_container` pins the retry wrapper and the pinned image reference
- fix(ci): provision the statement-coverage job with the GStreamer runtime plugins — the coverage job installed only the *dev* headers (`libgstreamer1.0-dev`, `libgstreamer-plugins-base1.0-dev`), which pull in gst-plugins-base but no x264enc/flvmux/mp4mux/avenc_aac factories; the gate runs the real pipeline and end-to-end recording tests under llvm-cov, so those 18 tests panicked on missing factories ("software encoder unavailable", "pipeline must parse") even though the identical code passed the regular test job and a fully provisioned local repro (88.42 % coverage, zero failures). The job now installs the same runtime plugin packages as the test job (`gstreamer1.0-plugins-{base,good,bad,ugly}`, `gstreamer1.0-libav`, `gstreamer1.0-tools`); ci_pinning guard `ossf_silver_gap_closures_are_pinned` extended to assert the coverage job carries every runtime plugin package, so a future provisioning drift fails CI
- fix(ci): make the statement-coverage gate green under llvm-cov instrumentation (PR #105 coverage job, 18 failures on Ubuntu) — the session pipeline strings that feed an FLV muxer (streaming and dual output) now put an explicit `h264parse` right after the video encoder and link through the muxer's *named* request pads (`mux.video`/`mux.audio`) instead of any-pad `! mux.` links: on GStreamer <= 1.24 (stock Ubuntu) the parser could not infer the caps of a branch starting from a byte-stream H.264 encoder (notably NVENC) through a `tee`/`queue`, so `gst::parse::launch` failed with `could not link … to mux` — meaning Ubuntu users could not start a stream, not just a test issue. `h264parse` exposes a `video/x-h264` src template covering both stream formats and performs the byte-stream → AVC conversion FLV/mp4 require. Recording/container paths keep their muxer any-pad links (verified green there). New `video_mux_leg`/`audio_mux_leg`/`h264_parse_fragment` helpers; all 28 pipeline-string tests + the full 663-test suite verified green on Ubuntu 24.04 / GStreamer 1.24.2 (WSL strict repro) before and 88.42 % statement coverage under real `cargo llvm-cov` instrumentation with the gate's serialized run
- fix(ci): harden `scripts/coverage-gate.sh` — the gate used to pipe the run through `tail -n 15`, which discarded the very failure details CI needed to diagnose a red run (the first coverage run failed 18 tests but the log showed only the summary line). It now keeps the full log in a temp file and prints a `coverage failure details` group (failures, panics, test results, TOTAL) on failure, and runs the suite serially by default (`RUST_TEST_THREADS=1`): GStreamer request-pad linking and the plugin registry are exercised by many tests in parallel, and under llvm-cov instrumentation that contention made parses fail sporadically and starved real-time pipeline tests of CPU. Verified: the previously red coverage job passes locally under identical conditions (Ubuntu 1.24.2, rustc 1.98.0, llvm-cov, serial)
- fix(gui): keep the monitor when picking a window and scope the window list to it — the Window dropdown now lists only the windows of the selected monitor (Windows: `Window::monitor` + `Monitor::index`; Linux/macOS: `xcap::Window::current_monitor`, matched via monitor id/rect), so switching monitors actually changes the offered windows, and selecting a window no longer clears the monitor: the Source dropdown keeps showing the monitor instead of jumping to "Select Monitor". Because both can be selected at once now, the capture source resolves window-before-monitor on Windows and macOS (Linux already did) and the live preview shows the window for the same reason. Platform variants share the new pure, unit-tested `keep_on_selected_monitor` (index-preserving filter; no monitor selected → all windows); docs/user-guide.md updated
- feat(ossf): close the remaining silver-tier repo-side gaps — **coverage gate**: new `scripts/coverage-gate.sh` measures `rivulet-core` statement coverage with `cargo-llvm-cov` and fails CI below 80 % (new `Statement Coverage (rivulet-core >= 80%)` job in ci.yml, wired into the CI aggregator; scope = core library because the platform hook/launcher shims are not headless-testable); **assurance case**: new `docs/security/assurance-case.md` argues the security requirements (threat model, trust boundaries, secure-design argument, common-weaknesses countermeasures incl. fuzzing, secret redaction, fail-closed updates, memory safety); **access continuity**: GOVERNANCE.md gains an `## Access continuity (bus factor)` plan (backup-maintainer onboarding, private credential-contingency procedure, one-week recovery window) that states the current single-maintainer status honestly; **debug info**: Cargo.toml release profile documents that debug info is deliberately preserved (no strip / install -s, RUSTFLAGS `-C debuginfo` passes through). ci_pinning guard `ossf_silver_gap_closures_are_pinned` extended to pin all four; docs/openssf-best-practices.md updated
- docs(ossf): close the OpenSSF silver-tier repo-side gaps — **governance/roles**: new `GOVERNANCE.md` documents the governance model, the Maintainer/Contributor/Reviewer/User roles, decision-making, release process, succession and bus-factor handling; **code of conduct**: new `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1) at the repo root, the standard location GitHub surfaces; **achievements**: the README front page gains a `🏆 Achievements` section hyperlinking the OpenSSF Best Practices badge (`bestpractices.dev/projects/14447`, Baseline-1 + metal Passing at 100 %) plus the license and the community-rule documents; **DCO**: `CONTRIBUTING.md` documents the Developer Certificate of Origin (with the `developercertificate.org` link) and the new `scripts/check-dco.py` verifies every commit in a range carries a `Signed-off-by` trailer matching its author — wired into CI as the `DCO (Signed-off-by)` job in ci.yml (full-history checkout, runs on pull_request) and into the local pre-push hook (skipped when no `origin/develop` ref exists, CI enforces on PRs), with a `--self-test`; **regression tests**: new `docs/regression-testing.md` formalizes the policy (every bug fix ships a regression test that fails on the unfixed code; named exceptions only) and the tracking mechanism (`regression-tested` label + commit trail) as the answer to silver criterion `regression_tests_added50`; the Definition of Done in CONTRIBUTING.md and the new `.github/PULL_REQUEST_TEMPLATE.md` (Definition-of-Done checklist incl. regression test + DCO) encode both. New ci_pinning guard `ossf_silver_gap_closures_are_pinned` pins all five closures and the evidence map
- ci(security): per-PR Ruleset Guard continuously proves the develop ruleset blocks direct pushes — new `.github/workflows/ruleset-guard.yml` runs on every pull request, after every push to `develop`, weekly, and on demand, executing `scripts/check-develop-ruleset.py`, which reads the live rulesets API (read-only, Metadata permission, anonymous-capable for the public repo, so fork-PR-safe) and asserts the `develop` ruleset is `active`, covers `refs/heads/develop`, lists **no bypass actors**, and keeps the `deletion`/`non_fast_forward`/`pull_request` (automated-review, approval count 0)/`required_status_checks` rules with the merge-gate contexts. An actual push probe is deliberately avoided (it would land on develop exactly when the ruleset is broken; `git push --dry-run` never reaches server-side ruleset evaluation). Checker ships an offline `--self-test`; ci_pinning guard `develop_ruleset_guard_proves_direct_pushes_are_blocked` pins the workflow triggers/permissions and the checker invariants; docs/security.md documents the guard and its local invocation
- ci(ossf): extend .bestpractices.json to the metal-series passing level — alongside the 24/24 baseline-1 controls, the file now proposes Met for the 30 passing criteria the repo demonstrably meets and a file can vouch for (contribution + contribution_requirements, floss_license, license_location, documentation_basics, sites_https, discussion, english, repo_public/track/interim, version_unique, release_notes, report_process/tracker/archive, vulnerability_report_process/private, build, test, test_invocation, test_policy, warnings, warnings_fixed, static_analysis, no_leaked_credentials, delivery_mitm, dynamic_analysis, description_good, interact), each with repo evidence and URLs where the criterion requires one; behavioural criteria (maintained, report_responses, know_secure_design, crypto_*, vulnerabilities_fixed_60_days) stay unclaimed for the online questionnaire. ci_pinning extended: the schema guard accepts the full canonical metal-passing key set (new `METAL_PASSING_CRITERIA` const from criteria/criteria.yml) and the new `bestpractices_metal_passing_claims_are_pinned` guard keeps the claimed set exactly in sync with the file; docs/openssf-best-practices.md updated
- ci(ossf): close the three OpenSSF baseline-1 gaps and propose all 24 controls as Met — (1) **osps_ac_03_01**: the live `develop` ruleset (id 8577978) now lists **no bypass actors** (the `RepositoryRole` administrator always-bypass is removed) and drops `required_approving_review_count` to 0, so direct commits to `develop` are rejected for every actor and all changes land as pull requests whose required status checks gate the merge (automated checks are the review in the single-maintainer case); CONTRIBUTING.md Code Review Policy and docs/security.md rewritten accordingly. (2) **osps_le_03_02**: both release paths (release.yml alpha, ci.yml beta/RC/stable tags) copy `LICENSE` into `release-assets/` before generating `SHA256SUMS`, so the MIT license ships with every release and is covered by the checksum manifest. (3) **osps_qa_04_01**: the README gains a `## 📚 Repositories` section listing the primary `thoser666/Rivulet` codebase and the `Rivulet.wiki` docs companion with status and intent. `.bestpractices.json` now claims all 24 baseline-1 controls as Met with evidence (comment updated); ci_pinning extended: the schema guard requires a status key for every canonical control (complete coverage) and the new `ossf_baseline_1_gap_closures_are_pinned` guard pins the three closures (file claims, README repo list, LICENSE-copy step in both workflows, no-bypass wording in CONTRIBUTING/docs/security.md); docs/openssf-best-practices.md updated
- ci(pinning): guard `bestpractices_json_claims_are_schema_valid_and_canonical` validates the OpenSSF badge automation-proposal draft — `.bestpractices.json` (repo root, now committed) must parse as JSON, may only use canonical baseline-1 criterion keys (24-control list pinned in the test, OSPS v2026.08.28) with legal status values (`Met`/`Unmet`/`N/A`/`?`/`unknown`, case-insensitive), every concrete claim needs a non-empty justification, and justifications must pair with their status; because the badge site silently ignores unknown keys and invalid statuses, this makes schema mistakes fail CI instead of silently dropping claims. serde_json added as a rivulet-core dev-dependency (already locked via the workspace). docs/openssf-best-practices.md gains an Automation-proposals section referencing the file and lists the guard under "How this page stays true"
- docs(contribution): close the OpenSSF Best Practices passing-badge repo-side gaps — CONTRIBUTING.md gains a **Code Review Policy** (PR-based review for contributors, exception-only maintainer direct pushes that must pass the pre-push hook + CI, mandatory PR review for workflow/packaging/signing/security changes, automated checks treated as reviewers) and a **Definition of Done (Acceptable Contributions)** section (tests for new functionality as the formal test policy, EN+DE i18n parity, documentation + CHANGELOG updates, green fmt/clippy/tests, Conventional Commits, CVE/GHSA/RUSTSEC identifiers on `fix(security):` commits, no-secrets rule); the Release Strategy gains a **Release Verification** subsection that names the `release_notes`/`release_notes_vulns`/`delivery_mitm` criteria and how each is met (build from the CI-tested SHA, completeness-checked generated notes, fixed-vulnerability identification, `SHA256SUMS` + HTTPS, beta-gate). New `docs/openssf-best-practices.md` maps the criteria to repo evidence and what remains a maintainer action on bestpractices.dev; ci_pinning guard `contributing_defines_code_review_policy_and_definition_of_done` pins all three sections and the evidence map
- feat(streaming): NDI output as a selectable destination (M5 #77) — the engine now embeds the `ndisink` feed into every session pipeline: recording/streaming fan the encoded H.264 video through a pre-mux tee (`ndi_vtee`) into `queue ! h264parse ! ndisink`, dual output attaches the feed as an extra `video_tee` output, and the replay buffer and NDI share the same tee when both are enabled. New `RivuletEngine::set_ndi_output`/`ndi_output` (validated, inactive-by-default, invalid names rejected without mutation) and a Settings → “NDI output (LAN)” section (enable/name/optional group, localized EN+DE, empty-name and missing-plugin warnings) that is applied before every recording and streaming start; `NdiOutput::should_publish` reports whether the NewTek `ndi` plugin is installed. Core pipeline tests (present-by-mode, absent when inactive/default, coexistence with replay, setter validation) + GUI behavior/source-contract tests + ci_pinning guard `ndi_output_is_wired_into_the_engine_and_gui`; README parity row and docs/ndi.md updated — audio-in-NDI, a standalone NDI-only session, and live LAN verification (needs the NewTek runtime) remain follow-ups
- fix(ci): qualify the alpha release-branch push destination — `scripts/release-branch.sh` (and its test fixture) now push `HEAD` to the fully-qualified `refs/heads/<branch>` destination instead of the shorthand `HEAD:<branch>`; newer git versions reject the unqualified form when the source is HEAD ("The destination you provided is not a full refname", observed on the workflow_run-gated release where the version job failed exactly there after CI went green). All three reconcile paths (new branch, fast-forward, force-with-lease overwrite) use the qualified destination; `scripts/test-release-branch.sh` re-runs green locally and the ci_pinning guard was updated to pin the qualified form and reject the old shorthand
- feat(ci): the weekly OBS upstream check now also sweeps Rivulet's own open issues — feature wishes (`feature`/`idea`/`wish` label or feature-reading title; PRs, `bug` reports, and housekeeping excluded) are scored with the same `scripts/vision-criteria.json` and merged into one common review report under a `## Rivulet open issues` section with advisory decisions, an “Already represented” list for catalog-covered wishes (title-only, distinctive terms so generic words like “streaming”/“scenes” cannot mislabel bug reports), and a new `docs/community-wish-candidates.md` review queue for strong-fit wishes (generated between COMMUNITY-WISH-CANDIDATES markers, uploaded as artifact). Roadmap-tracked milestone work (`enhancement`/`epic`) is listed in a separate “Roadmap-tracked” section instead of being re-triaged weekly; the eight open issues were relabelled accordingly and a new `feature` label was created. Instead of living only in the run artifact, the merged report is published as a labeled `weekly-vision-review` GitHub issue (one per week, title carries date + OBS tag) whose body appends a **review checklist** — every OBS candidate and community wish awaiting a decision becomes an unchecked `- [ ]` box; reruns of the same week update that issue, a new week closes older ones so exactly one stays open. The workflow gains `issues: write`, the empty-report guard now requires both section headers, and offline runs can pass `--issues-file` or `--no-issues`. Self-test extended (vision decisions, covered/strong buckets, doc marker round-trip); ci_pinning guard `obs_upstream_weekly_check_also_reviews_rivulet_open_issues`; docs/obs-upstream-check.md updated
- fix(gui): streaming stop is non-blocking and cannot leak a session — the Stream-workspace button and OBS StopStreaming previously only cleared the stream config: a pure-stream session stayed active in the engine (is_recording stuck, silently blocking the next recording/stream start) and any engine stop ran synchronously. Both paths now go through the new `stop_streaming_session()`: a pure-stream session (nothing else running) ends the engine session via the same background teardown as recording stops — with the visible “Finalizing… → Recording saved.” status — while a dual session (recording still active) only drops the stream config and keeps the recording running, since the engine cannot reconfigure a live dual-output pipeline. New engine getter `RivuletEngine::is_recording()`; GUI tests `stopping_a_pure_stream_session_ends_it_in_the_background` and `stopping_the_stream_keeps_a_dual_recording_session_alive`; docs/stream-setup.md updated
- feat(gui): visible stop finalization status — `stop_recording_background` now returns a completion handle that fires when the background teardown (EOS finalization, auto-remux, cloud upload) finished, and the GUI shows “Finalizing recording…” under the record controls while it runs, flipping to “Recording saved.” the moment it completes (i18n recording_finalizing/recording_saved, EN+DE); the record_status field is now cross-platform (rendered in the Windows record view too, previously Linux-only), the per-frame `poll_stop_finalization` flips the status and keeps repainting until done, error/abort paths cancel the pending flip so “Recording saved.” never overwrites a failure reason, and engine-internal push-error stops now also use the background teardown; new GUI behavior test `background_stop_shows_finalizing_status_until_saved`, source-contract guard updated, docs/recording-formats.md updated
- fix(gui): recording stop no longer freezes the UI — `stop_recording` used to run the whole GStreamer teardown synchronously on the caller's thread (EOS push, up-to-10 s wait for the muxer to finalize the file, pipeline → Null) and then the optional auto-remux and S3 cloud upload inline, so clicking “Stop” while recording left the interface unresponsive for the whole duration (seconds to minutes for long recordings with remux/upload enabled). The engine now splits stop into a synchronous detach (`detach_stopped_session` — engine state is reset immediately, a new recording/stream can start right away) and a finalize step (`finalize_stopped_session` — EOS wait, teardown, replay clear, auto-remux, cloud upload) that `stop_recording` runs on the caller thread (tests/API contract unchanged) while the new `stop_recording_background` runs on a background thread; the three GUI stop handlers (Windows, Linux, aux camera/game capture) now call the background variant. New core test `background_stop_returns_immediately_and_finalizes_the_file`, new GUI source-contract guard `gui_recording_stop_never_blocks_the_ui_thread_on_teardown`, docs/recording-formats.md + docs/cloud-recordings.md updated
- ci(release): gate the alpha release on CI conclusion — `release.yml` no longer runs on the push itself but is triggered by the CI workflow completing (`workflow_run` on `CI`, `types: [completed]`, branch `develop`) and only proceeds when that run concluded `success`; a failed/cancelled CI run (e.g. a transient runner flake) leaves the release skipped instead of starting a broken build, and rerunning CI green fires the workflow again automatically (the `workflow_run` payload carries `run_attempt`), so flakes no longer require a manual `gh run rerun` on the release. Both the check and version jobs now checkout `github.event.workflow_run.head_sha` (the CI-tested commit) instead of the default-branch tip; the releasable-commit/Dependabot detection reads the same `LAST_TAG..HEAD` range as `scripts/release-version.sh`. Regression: for commit 861b8d5 a rustup download flake failed CI and the parallel release run was left cancelled, requiring a manual rerun. ci_pinning guard `alpha_release_gates_on_ci_conclusion_and_auto_resumes`; CONTRIBUTING.md, docs/release-backfill.md, docs/m3-streaming-quality-gate.md updated
- test(ci): ci_pinning guard `pre_push_hook_is_valid_bash` runs `bash -n` on `.githooks/pre-push`, so a hook with a shell syntax error fails CI instead of being silently unparsed by git on every push; on Windows the check prefers an explicit Git for Windows bash (a PATH `bash` may be the WSL launcher that cannot read Windows paths) and only skips when no Git Bash is installed — CI ubuntu keeps it enforced; CONTRIBUTING.md updated
- ci(hooks): committed local pre-push hook (`.githooks/pre-push`) mirrors the CI Lints job — `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` run before every push once `git config core.hooksPath .githooks` is set (documented in CONTRIBUTING.md); skippable per push via `RIVULET_SKIP_PRE_PUSH=1` or `git push --no-verify`. An optional **fast-guard stage** (default on, toggle `RIVULET_PRE_PUSH_FAST_TESTS=0`) runs the CI pinning tests (`cargo test -p rivulet-core --test ci_pinning`) and the Lints-job script self-tests (`generate-action-pins.py --check`, parity-checklist/release-notes/theme-contrast checks, `generate-release-notes.sh --self-test`) so repo-internal guards pass pre-push. Regression: commit 06792c6 shipped four GUI tests that were clean under plain `cargo clippy` but failed CI's `-D warnings` Lints job (clippy::field_reassign_with_default); the hook uses the exact CI flags so that class of failure happens pre-push. ci_pinning guard `local_pre_push_hook_mirrors_the_ci_lints_job` pins hook + docs markers
- test(ci): harden the chat local-listener fixtures against Windows connection resets — the YouTube worker smoke failed intermittently on windows-latest with `os error 10054` (WSAECONNRESET): the fixture HTTP server answered before fully reading the request, so Windows dropped the socket with a reset instead of a clean FIN. Every local HTTP fixture (YouTube page + `get_live_chat` poll, Kick chatroom-resolution endpoints) now drains headers + `Content-Length` body before responding (`drain_request` / `drain_http_request`), the Twitch IRC fixture documents why line-based reading needs no draining, and the YouTube wait loop got a generous deadline plus fail-fast on `Disconnected`. Verified 20/20 (YouTube), 15/15 (Kick), 15/15 (Twitch) consecutive local runs; docs/twitch-chat.md updated
- feat(gui): send-budget tooltip with platform + window — the budget line above the chat input now reports, on hover, which platform limit applies and over what window (e.g. “Rate limit for Twitch: 20 messages per 30 s”, i18n chat_rate_window), via the new `chat_rate_limit_detail()` helper (remaining, capacity, window_secs, platform label); the wrapper `chat_rate_budget()` stays for tests/status; new GUI behavior test `chat_rate_limit_detail_reports_platform_and_window`, source-contract + ci_pinning guard extended, docs/twitch-chat.md updated (M10 issue #100)
- test(gui): responsive guard for the send-budget indicator — the budget/notice line above the chat input now renders as an explicitly wrapping label (`egui::Label::new(…).wrap()`), so a long (German) notice can never be clipped at the right edge of a narrow dock column regardless of the style's default wrap mode; the Stream view already lives in the page's vertical scroll area (reachable on short windows). Guards extended: ui_smoke `responsive_contract_keeps_controls_reachable_on_narrow_windows` (wrap markers + ordering banner → budget → input), ui_accessibility `narrow_layout_is_responsive`, in-file `stream_workspace_stays_reachable_on_narrow_windows_in_source` and ci_pinning `stream_workspace_controls_stay_reachable_on_narrow_windows`; docs/ui-smoke-testing.md updated
- test(gui): pin the threaded-reply banner — the dock's ✕ cancel affordance now calls a testable `cancel_chat_reply()` helper, covered by a unit test (disarms without enqueueing or touching the draft), and a source-contract test asserts the translated “Replying to <user>” banner (chat_reply_to/chat_reply_cancel, EN+DE) renders above the chat input only while a reply target is armed and keeps its cancel wiring (GUI suite 154 → 156)
- feat(gui): live send-budget indicator above the chat input — the dock reads the running worker's shared rate limiter (`chat_rate_budget()` helper over `rate_limit_remaining()`/`rate_limit_config()`) and shows how many platform messages are still allowed right now (e.g. "Send budget: 17/20 messages"); the line turns warning-colored at ≤ ¼ capacity and is replaced by a translated pause notice while the bucket is empty, so platform throttling is visible before a send is silently dropped; GUI behavior + source-contract tests, ci_pinning guard extended, docs/twitch-chat.md updated (M10 issue #100)
- feat(chat): threaded Twitch replies and phone-verification notice — `ChatMessage` keeps the IRCv3 `id=` tag (Kick/YouTube stay `None`), `TwitchChat::send_reply(text, reply_to_id)` enqueues a `Msg::SendReply` and the worker writes `@reply-parent-msg-id=<id> PRIVMSG #channel :text`; `parse_notice` classifies NOTICE lines and `msg_requires_verified_phone_number` flips `TwitchChat::phone_verification_required()`; the chat facade forwards both (`Chat::send_reply` rate-limited like plain sends and Twitch-only, `Chat::phone_verification_required`); the chat dock gains a per-message ↩ reply affordance with a “Replying to <user>” banner (cancel via ✕) that routes Send to `ChatAction::SendReply`, plus a translated warning when the bot account must be phone-verified; worker unit + local-listener smoke tests (reply wire format, notice → flag), GUI source-contract + behavior tests (reply gates, `submit_chat_input` arms Send vs. SendReply and consumes the reply target), ci_pinning guard `twitch_replies_thread_the_parent_message_id_and_surface_phone_verification`, docs/twitch-chat.md updated (M10 issue #100)
- ci(pinning): guard m10_platform_compliance_bullets_are_pinned_in_docs pins the M10 platform-compliance contract (Twitch scopes/rate limit/PING-PONG/reply-parent-msg-id/phone verification, Kick session-token self-throttling + read-only degradation, YouTube Live API + youtube.force-ssl + parentId + quota ≈200 units/Innertube fallback) in both the README roadmap section and the M10 quality gate, so the two docs cannot silently drift apart or lose a platform
- feat(chat): shared per-platform outbound rate limiter — new rivulet-core::rate_limit token bucket gates every Chat::send_message before it reaches a worker, with documented platform defaults (Twitch 20 msgs/30 s, Kick 10/30 s conservative for the undocumented API, YouTube quota-bounded 1/day) and per-platform override via ChatConfig::rate_limit; Chat exposes rate_limit_config()/rate_limit_remaining() for the UI, the bucket is clock-injectable for deterministic tests, and unit + facade tests cover burst capacity, refill, cap, reset, fractional accumulation and drop-on-exhausted; ci_pinning guard chat_outbound_is_rate_limited_per_platform, docs/twitch-chat.md rate-limiting section (issue #100 first step)
- docs(roadmap): spell out M10 platform-compliance requirements — the README AI Chat Assistant section and the M10 quality gate now list the hard per-platform constraints the bot must satisfy (Twitch 20 msgs/30 s global rate limit + PING/PONG + reply-parent-msg-id + phone-verification hint; Kick self-throttling and read-only degradation for the undocumented API; YouTube Live Streaming API quota accounting for `insert` ≈200 units with Innertube read-only fallback) and the masked auth/scope matrix (chat:read+chat:edit, Kick session token, youtube.force-ssl)
- ci(roadmap): add a Roadmap-Sync Check — scripts/check-roadmap-sync.py validates that the README "Milestone overview" table (contiguous ascending M-numbers, badges), docs/milestone-quality-gates.md (resource table + `### M<n>:` sections from M2) and the live GitHub milestones (titles, badge ids, M-prefix set) stay in sync; the dedicated CI job runs with issues:read and is required by the aggregate, offline --fixture/--self-test modes included, ci_pinning guard roadmap_sync_check_keeps_docs_and_milestones_aligned + docs/roadmap-sync-check.md added; the overview rows for M4/M8/M11 now use the canonical full milestone names
- roadmap: restructure the milestone sequence — a new **M6 – Creator Toolkit & Interactivity** (chat-driven auto-clips, multi-platform restream, mobile/HTTP remote companion) is inserted right after M5, and the former M6–M10 shift to M7–M11 (Automation & Determinism, Embeddable Engine, Modern Architecture, AI Chat Assistant, Extensible UI). GitHub milestones #7–#10 were retitled, new milestones were created (M6, M11), and the overview table, section order, quality-gate document (including a new M6 resource row + gate section), and all cross-references in the README, ui-design, release-platforms, resource-efficiency, extensible-ui-roadmap, obs-vision docs and M2/M3 reports were renumbered consistently; the Scene-item copy/paste row and its candidates entry move from M6 to M7, AI assistant references move from M9 to M10, Extensible UI from M10 to M11, and Modern Architecture/renderer references from M8 to M9. The feature-parity checklist, obs-upstream checker, and release-notes self-tests stay green.
- ci(obs): persist the last-checked OBS release tag across runs — the checker now records the verified tag in a gitignored state file (scripts/.obs-upstream-state.json, atomic temp+rename write) and the weekly OBS workflow restores it from and saves it back to the actions cache (obs-upstream-state-*, same pattern as the fuzz corpus), so the report shows a real "Previous checked release" delta instead of "none" every run; corrupt or missing state degrades to "none" instead of failing, fixture runs never touch the real state, self-test covers the round-trip, ci_pinning guard obs_upstream_check_persists_checked_release_tag_across_runs + docs updated
- ci(obs): fail loudly when the OBS upstream report is empty — the workflow no longer masks check failures with continue-on-error (the "candidate markers missing" case that silently emptied the weekly artifact now fails the run with its traceback) and a new guard inside the check step asserts the report file is non-empty and carries the "## OBS upstream check" header, aborting with an ::error:: annotation otherwise; report/summary/artifact still publish on failure for diagnosis; ci_pinning guard extended, docs updated
- roadmap(obs): review and approve both strong-fit candidates from the 32.2.2 report — frontend-API copy/paste (deterministic + embeddable) is added as the M7 "Scene-item copy/paste API" row and macOS delete-as-hotkey (automation + cross-platform parity) as the M5 "Source delete hotkey" row in docs/obs-vision-roadmap.md; both are new catalog entries (scripts/obs-features.json) with matching README Feature-Parity rows, README M5/M7 checklist items, and the candidates doc now lists them as reviewed/approved
- feat(gui): responsive Stream workspace — below the new STREAM_WORKSPACE_NARROW_WIDTH threshold (720 px) the action bar (platform/preset + start/stop), the stream-config rows, the chat dock (channel/oauth/send) and the Linux audio section wrap with ui.horizontal_wrapped, and the chat/info columns stack instead of clamping into columns(2), so start/stop, connect, send and mixer controls stay reachable in narrow windows (regression: buttons clipped off-screen); the chat send input keeps a minimum width; guards added in ui_smoke.rs, ui_accessibility.rs, an app.rs in-file test and the ci_pinning test stream_workspace_controls_stay_reachable_on_narrow_windows; docs/ui-smoke-testing.md updated
- feat(chat): multi-platform chat dock — besides Twitch IRC the dock now connects to Kick (Pusher WebSocket: chatroom resolution via the Kick API, App\\Events\\ChatMessageEvent parsing, session-token REST sending) and YouTube (Innertube polling: live-chat page continuation extraction + get_live_chat parsing, read-only); new rivulet-core::chat facade (ChatPlatform/ChatConfig/Chat, tungstenite client added to core), GUI platform selector with per-platform hints/notes, send gate (Twitch/Kick token, YouTube read-only hint), i18n keys EN/DE, end-to-end smoke tests against local WS and HTTP listeners, ci_pinning guard chat_dock_supports_kick_and_youtube, docs/README updated; YouTube endpoints are best-effort (not a stable public API)
- feat(discord): dynamic presence title line — the first card line (`details`) is now composed as "Rivulet · <Status>" (localized, e.g. "Rivulet · Bereit"/"Rivulet · Aufnahme"/"Rivulet · Streamt") so small hover cards identify Rivulet without the registration title; the game name stays on the second line (`state`) whenever a source is selected and is omitted otherwise. The literal bold app title row remains fixed by the Discord application registration (not changeable via the API). Wire/serialization, presence and GUI tests updated, docs/activity-status.md adjusted
- feat(gui): consolidate streaming into one Meld-style Stream workspace — the Stream tab is now a single broadcast page with an action bar (Start/Stop Streaming, stream-config shortcut), a left column embedding the chat dock (channel input, connect/disconnect, message list) and stream status/health/queue information, and a compact audio section at the bottom (Linux: master/output monitoring with the mixer openable from the same page); the chat dock no longer has its own sidebar entry (`AppView::Chat` removed), stream-information i18n keys (`stream_config`, `stream_information`, `open_mixer`, `output_monitoring`) added DE/EN, navigation/source-contract tests and docs/twitch-chat.md updated, ci_pinning guard `stream_workspace_embeds_chat_dock` added
- ci(release): extend the tag-based beta/RC/stable path in ci.yml with the same release hygiene as the alpha channel — the GitHub release now uses the commit-derived notes generator (`scripts/generate-release-notes.sh` → `body_path`, replacing GitHub's PR-based `generate_release_notes`), verifies the body for completeness (`check-release-notes.py --notes-file`, fails before publishing), generates and attaches a `SHA256SUMS` manifest over all assets (the updater previously would have failed closed on stable releases without one), mirrors the alpha file set (Discord assets, activity-status.md) with `fail_on_unmatched_files`, and the checkout fetches full history + tags; ci_pinning guard `tag_based_release_attaches_checksums_and_generated_notes`, CONTRIBUTING.md updated
- ci(release): verify release-notes completeness before publishing — new `scripts/check-release-notes.py` asserts the generated body covers every non-merge, non-prepare commit since the previous tag (conventional prefix stripped, multiset compare) and contains no `chore(release): prepare` leak; it runs in the release workflow against the exact body about to be published (`--notes-file`, fails before the release is created) and as a `--self-test` in the Lints job (fixture repos: end-to-end agreement, dropped bullet rejected, leaked prepare commit rejected); the generator gained an optional repo argument so the checker can validate fixtures; ci_pinning guard `release_notes_completeness_is_checked_in_ci`, CONTRIBUTING.md updated
- ci(release): auto-generate the GitHub release notes from the commits since the previous tag — new `scripts/generate-release-notes.sh` renders the range `previous-tag..HEAD` grouped by conventional-commit type (Features/Bug fixes/Performance/Documentation/Build/CI/Tests/Refactoring/Housekeeping/Other), excludes the pipeline's own `chore(release): prepare` commits by subject (robust against retries where no bump commit sits at HEAD), and is printed via `body_path` instead of GitHub's PR-based `generate_release_notes` (which is sparse for direct-to-develop pushes); the release checkout now fetches full history + tags (`fetch-depth: 0`) so the generator can resolve the previous tag; the SHA256SUMS manifest stays attached; built-in `--self-test` fixture (grouping, prep-commit exclusion, previous-tag boundary) runs in the Lints job, ci_pinning guard `alpha_release_notes_are_generated_from_commits_since_last_tag`, CONTRIBUTING.md updated
- ci(fuzz): scheduled deep-fuzz campaign — new **Deep fuzz (weekly)** workflow (`.github/workflows/fuzz-deep.yml`) runs every Monday (and on demand via `workflow_dispatch`) with a 10-minute libFuzzer budget per target (`FUZZ_MAX_TOTAL_TIME=600` in `scripts/fuzz-smoke.sh`) and persists the grown corpus between runs through the actions cache (`fuzz/corpus/`, `restore-keys: fuzz-corpus-`, per-run save key; LRU eviction), so coverage accumulates instead of restarting from zero; the push-time smoke in ci.yml stays the fast gate; crashes upload as `fuzz-deep-crashes` artifact; ci_pinning guard `deep_fuzz_campaign_is_scheduled_with_corpus_persistence` + docs (fuzz/README.md, security.md, ci-action-pins.md)
- ci(release): serialize alpha release runs with a `release-alpha` concurrency group — two pushes in quick succession raced for the same next version number, release branch and GitHub release object (observed as `v0.65.0-alpha.109` tag-push rejections and an asset-upload "Not Found" while the sibling run mutated the release; the release itself landed complete); `cancel-in-progress: false` queues the latest run instead of discarding it; ci_pinning guard added
- ci(fuzz): install the glib/gstreamer pkg-config files (libglib2.0-dev, libgstreamer1.0-dev, libgstreamer-plugins-base1.0-dev) in the fuzz smoke job — rivulet-core's gstreamer-rs -sys crates need them at build time even though the targets never touch GStreamer; nightly toolchain is now selected via the action's `toolchain:` input instead of a `#nightly` ref comment that generate-action-pins misread as a second branch pin; fuzz guard extended accordingly
- fix(security): validate shared-memory frame headers against forged geometry before reading — `FrameHeader::is_plausible` (core) rejects zero/absurd geometry, unknown pixel formats, `data_size` ≠ width×height×4 (checked u64 math), payloads above a 16 MiB cap and data beyond the mapping; readers now query the real mapping size (Windows `VirtualQuery`, Linux `fstat`-clamped mmap) instead of trusting DEFAULT_SHM_SIZE, copy pixels into a private snapshot immediately, and the Windows reader finally unmaps its view on drop; both writers (Vulkan layer, OpenGL hook DLL) compute `data_size` with checked multiplication and refuse geometry/data disagreement; 4 new capture-channel tests incl. overflow and cap cases, ci_pinning guard `shared_memory_frames_are_validated_before_read`, documented in docs/security.md
- test(security): cargo-fuzz targets for every untrusted-input parser with a CI smoke gate — new `fuzz/` crate (workspace-excluded) with libFuzzer targets `parse_irc_line` (Twitch IRC), `sdp_offer_endpoint` (WHIP endpoint → SDP generator, asserts structural invariants), `parse_latest_release` (GitHub release JSON, now `pub` for the target) and `parse_checksums` (SHA256SUMS manifest); CI job "Fuzz smoke (regression corpus)" builds with cargo-fuzz on the pinned nightly and runs 256 executions per target on Linux, failing the CI aggregate and uploading crash inputs on failure; `scripts/fuzz-smoke.sh` mirrors the job locally (sanitizer-aware: Windows without the VS ASan component skips with instructions, WSL/CI are the supported paths); ci_pinning guard pins targets, symbols, workspace exclusion and CI wiring; docs in fuzz/README.md, security.md and ci-action-pins.md
- feat(security): updater verifies release installers against a SHA256SUMS manifest before install — the release workflow generates `SHA256SUMS` over every attached asset (relative paths, sorted, `-r` for the empty edge case) and attaches it to the release; the updater downloads the manifest for the release tag (`releases/download/<tag>/SHA256SUMS`), looks up the asset name and compares digests fail-closed (missing entry, unreachable manifest, malformed digest and mismatch all refuse the install); the GUI download flow runs the verification between download and the Install button, a failure surfaces as an update error and the installer is never started; 6 updater unit tests incl. a local end-to-end manifest round-trip, 2 ci_pinning guards (workflow generation + GUI wiring, sha2 workspace dependency), docs in update-troubleshooting.md and security.md
- ci(wiki): backwards link audit — `audit-wiki-links.py --check-repo-docs` now also validates wiki references *from* the repo docs: deep `…/wiki/Page[#anchor]` links in docs/*.md, README and CONTRIBUTING must resolve to real wiki pages + heading anchors, and backticked page references must match canonical page names (separator-containing drift like "Getting Started" is reported; single-word identifiers such as the `streaming` commit scope are exempt); fixed the two drift findings in docs/wiki-content-policy.md (`Getting Started` → `Getting-Started`, `Fehlerbehebung und FAQ` → `Troubleshooting-und-FAQ`); wired into the wiki workflow and sync smoke, negative self-test + ci_pinning guard extended
- ci(wiki): full wiki link audit — `scripts/audit-wiki-links.py` now validates all three link kinds: interwiki pages + anchors (including the Languages.md template, code fences are ignored), repo-doc files + GitHub heading anchors, and external URL reachability (HEAD first, GET fallback, `--skip-external` for offline runs); wired into the scheduled wiki workflow and sync smoke check 4; negative self-tests + ci_pinning guard; live run: 86 interwiki + 17 repo-doc links + 2 external URLs across 21 pages, all clean
- docs(presence): add the id-rotation runbook to docs/activity-status.md — the exact steps for rotating the official Discord application id (portal prep, DEFAULT_CLIENT_ID bump, feat-commit + release-notes block, post-release verification via log/handshake/card/custom-id checks); ci_pinning guard keeps the runbook in the versioned docs
- feat(presence): guarded fallback chain for the Discord application id — `effective_client_id`/`effective_large_image_key` (rivulet-core::discord) resolve configured id → official default → adapter off, and the adapter reconcile uses them; this doubles as the retirement path for a deprecated app id: a release bumps `DEFAULT_CLIENT_ID`, documents the change in its release notes and reaches users via the regular updater (the release payload is the updater manifest); core chain tests + ci_pinning guard + docs updated
- ci(toolchain): pin the Rust toolchain via `rust-toolchain.toml` (channel 1.98.0, components rustfmt + clippy) — every local and CI `cargo` invocation now resolves to the exact same compiler/rustfmt, ending the rustfmt version flip-flop that reddened the Lints job in the alpha.100 window; pinned by a new ci_pinning guard and documented in docs/ci-action-pins.md
- feat(presence): zero-config Discord Rich Presence — Rivulet ships the official application id (`1544027006847680532`) and the `rivulet_logo` artwork as defaults, so the branded presence card (logo + status) works on first launch without creating a Discord application; both Settings fields remain as overrides for custom branding, an empty client id now restores the official default, and restores with an empty persisted id are migrated (custom ids stay untouched); core default test, GUI default/migration tests, ci_pinning guard, docs and wiki updated
- ci(release): trigger alpha releases from `build:`/`chore:`/`ci:` commits too — the release gate now treats `feat`/`fix`/`build`/`chore`/`ci` as releasable (build/chore/ci bump the patch version via `scripts/release-version.sh`), so packaging, housekeeping and CI changes ship automatically instead of needing a manual workflow dispatch (the alpha.98/alpha.99 gap); docs/test/style-only pushes still skip the release; ci_pinning guard + CONTRIBUTING.md updated
- build(packaging): ship the Discord Rich Presence setup files (app icon, Rich Presence artwork, activity-status docs) inside all three installers — Windows MSI/portable stage a `discord\` folder into the bundle (harvested into the MSI), the AppImage installs `usr/share/doc/rivulet/discord/`, the macOS bundle carries `Contents/Resources/discord/`, and the GitHub release additionally attaches the three files as standalone downloads; pinned by a new asset integration test
- feat(assets): add a dedicated Discord App Icon asset (`docs/assets/rivulet-app-icon-512.png`, 512×512) — a punchier small-avatar variant of the wave symbol on the dark brand gradient without padding, generated deterministically as step 8 in `scripts/generate-assets.sh`, registered in `scripts/check-assets.py`, covered by new asset contract tests and documented as the upload for the member-list icon swap
- docs(presence): document the Discord platform limit — the server member list renders only the application icon and the registered app name ("Rivulet"), never the payload `details`/`state` lines; the game-controller icon there is replaced by the portal **App Icon** (512×512), not by the Rich-Presence art asset
- feat(presence): mirror the configured art asset to `small_image` so the member list shows the logo instead of the game-controller placeholder — `large_image` renders on the profile card, Discord renders `small_image` in the server member list; the same uploaded asset key covers both (live-verified: Discord accepts and echoes large+small with the resolved asset id), wire-contract test + ci_pinning guard + docs updated
- feat(presence): swap the Discord status-message lines — `details` is Discord's first card line and now always carries the status label ("Recording"/"Aufnahme"), `state` is the second line and carries the selected game name; empty `state` is omitted (Discord rejects empty strings with 4000, same rule previously applied to `details`), the payload wire-contract test, ci_pinning guard and docs/activity-status.md were updated accordingly
- test(obs-ws): add a parallel handshake load test — `parallel_clients_all_complete_handshake_under_load` bursts 24 clients via a `Barrier` at one server, requires every client to complete Hello/Identify plus a request round-trip and a fresh client to still connect afterwards, permanently securing handshake stability under load; the duplicated retry loops in the smoke were unified onto the single `connect_with_retry` helper (`TestClient::connect` now delegates to it), ci_pinning guard + docs/obs-websocket.md updated
- fix(obs-ws): restore blocking on accepted sockets before the WebSocket handshake — the accept loop's non-blocking listener made Windows sockets inherit non-blocking mode, intermittently failing tungstenite's handshake read (`Protocol(HandshakeIncomplete)`) in the CI smoke under parallel load; the auth-rejection smoke now uses the same retry as TestClient::connect, ci_pinning guard + docs/obs-websocket.md updated
- feat(ui): warn immediately in Settings when the Discord presence payload would violate Discord's rules — Apply runs validate_set_activity_payload and shows a red warning for overlong status/game-name text (>128 chars) or an implausible art asset key (empty key stays valid, placeholder icon); DE/EN i18n, GUI tests, ci_pinning guard and docs/activity-status.md updated
- ci(presence): enforce Discord's SET_ACTIVITY validation rules in CI — a dedicated "Discord payload contract check" step serializes every payload variant (6 activities × 2 locales × game/no-game/long-game × asset/no-asset/bad-asset) and asserts the wire JSON satisfies the documented rules (empty `details` omitted, `state`/`details` ≤ 128 chars, plausible `large_image` key); `validate_set_activity_payload` exposes the same contract as a reusable pre-wire validator (`PayloadIssue::FieldTooLong`/`InvalidAssetKey`), the serializer now filters implausible asset keys instead of sending them verbatim (Discord silently drops the image), ci_pinning guard + docs/activity-status.md updated — so a 4000 rejection surfaces locally in CI instead of on a live Discord client
- feat(m5): reply in Twitch chat — the Chat view gains a message input (Enter/Send) that writes PRIVMSG via the worker; sending is non-blocking, gated on a connected chat with an OAuth token (`chat:send`), and never logs the token; core send smoke (local listener) + GUI gate tests + ci_pinning guard + docs updated
- fix(presence): omit the Discord activity `details` field when empty instead of sending an empty string — Discord rejects `SET_ACTIVITY` with `4000: "details" is not allowed to be empty` (verified live), which silently dropped every presence update whenever no game name was selected; regression test + ci_pinning guard + docs updated
- docs(presence): ship a ready-to-upload Discord Rich Presence artwork (`docs/assets/rivulet-rich-presence-1024.png`, 1024×1024 PNG with padding) and document the exact upload path (Developer Portal → Rich Presence → Art Assets, asset name `rivulet_logo`) plus size/format/padding requirements in docs/activity-status.md
- feat(m5): alert overlay import — Streamlabs/StreamElements widget URLs (and any custom https URL) can be imported into the browser source via a guided provider + token flow in the Scenes view; the token is cleared after import and never logged; core URL-shape/validation tests, GUI import tests, ci_pinning guard and docs/alerts.md added
- feat(presence): OBS-style Discord activity card — the payload now carries the art asset (`large_image`) uploaded in the Discord Developer Portal (configurable asset key in Settings, persisted), so the card shows Rivulet artwork instead of the generic placeholder icon; the layout splits state (plain status label) and details (selected game name) like OBS, and the app name is no longer duplicated into the payload (Discord renders it from the application registration); tests + ci_pinning guard + docs updated
- feat(m5): Twitch chat dock — native IRC client (`rivulet-core::twitch_chat`) with CAP/PASS/NICK/JOIN handshake, PING/PONG keepalive and IRCv3 tag parsing (colors, badges, broadcaster, `/me`), plus a Chat view in the sidebar (channel + optional OAuth token, bounded auto-scrolling message list, DE/EN i18n); anonymous read-only works without a token, tokens are never logged; documented in docs/twitch-chat.md (roadmap: docs/obs-vision-roadmap.md M5 community dock)
- fix(logging): log a cancelled recording save dialog at `info` level on all platforms (Windows, PipeWire portal, Linux fallback) instead of `debug`, so a Record press that never starts a capture is diagnosable from the daily log ("File selection cancelled" present = dialog cancelled; absent = no source selected); ci_pinning guard + docs updated
- refactor(streaming): remove the legacy `rivulet-streaming` crate — the pre-GStreamer FFmpeg prototype (`VideoEncoder` shelling out to `ffmpeg`, `Recorder`/`Encoder` placeholders, `record_screen`/`test_encoder` examples) was superseded by the `rivulet-core` GStreamer engine in M1 and is referenced by no crate in the workspace. The crate, its workspace-member entry, and the license-manifest pinning list are gone; the README no longer lists FFmpeg as a runtime prerequisite (only GStreamer remains) and the stale `ffmpeg/`/`ffmpeg.exe`/`ffplay.exe`/`ffprobe.exe` gitignore rules + repo-hygiene row were dropped with it
- feat(record): macOS screen/window recording (M5 Windows/macOS feature parity) — the Record view on macOS is no longer the "screen recording unavailable" placeholder: it lists monitors/windows via xcap (Screen-Recording-permission hint when empty), lets the user pick a monitor or window, preset and overlay, and records through the same GStreamer engine pipeline as Windows/Linux (codec/container, region crop for monitors, replay buffer, NDI, background stop finalization with the visible “Finalizing… → Recording saved.” status). New macOS-only app state + `refresh_macos_sources`/`start_macos_recording`/`drain_macos_frames`/`stop_macos_recording`/`draw_macos_record_view` (per-frame drain keeps the UI responsive; source validation happens before the file dialog), the record hotkey toggles the same path, and i18n keys `mac_permission_hint`/`mac_video_only_hint`/`mac_source_monitor`/`mac_source_window`/`mac_none` (EN+DE) were added. macOS-gated GUI tests cover the stop lifecycle, stale-selection resets and the no-source guard; a platform-independent source-contract test pins the Record-view wiring; docs/macos-recording.md added, README M5 parity row checked + beta-gate now reports criterion 3 met — live on-device verification remains a documented follow-up
- feat(audio): macOS audio capture for the recording pipeline — `rivulet-audio` gains a cpal backend behind the same `AudioCapture` API: the microphone is captured from the default input device, system audio ("what you hear") from an installed loopback driver (BlackHole/Soundflower/VB-Cable); without one, system capture is skipped with a `system_source_note()` hint the Record view surfaces instead of failing the recording. Device-native samples (f32/i16/u16) are converted to interleaved f32, mapped to stereo (mono duplicated, >2ch keep the first pair) and linearly resampled to the engine rate in the new cross-platform `dsp` helpers. The macOS GUI enables the engine's separate audio tracks and drains system/mic frames per-frame into `push_audio_track` (AudioTrack::System/Microphone) like Linux, with pause/mute discarding frames; audio filters, per-source sliders and live monitoring remain documented follow-ups. Unit tests: sample-format conversion, channel mapping, resampling (identity/up/down/stereo) + macOS-gated construct test in rivulet-audio (20 tests); GUI source-contract test extended for the audio wiring; docs/macos-recording.md, README and i18n (mac_audio_hint, EN+DE) updated
- Separate system/microphone recording tracks no longer disappear silently: an
  enabled track whose pipeline branch is missing now reports an error instead of
  dropping frames, and the end-to-end test waits for the recording teardown
  instead of a fixed sleep (nightly flake "found: 1").


## [0.65.0-alpha.55] - 2026-08-30
- feat(ui): validate the Discord client id on Apply in Settings — a non-numeric value, wrong length, or pasted URL shows an immediate warning instead of silently keeping the adapter off; core validator + tests + ci_pinning guard added — shown while the adapter is not connected and a client id is configured; it rebuilds the worker + handshake without restarting the app (tests + ci_pinning guard added) `[opcode:u32][length:u32]` (op 0 = HANDSHAKE, op 1 = FRAME) — the old 4-byte-only framing was rejected by Discord with `{"code":1003,"message":"protocol error"}`, so the status never appeared even with a valid client ID and pipe; verified live against a running Discord client (READY reply), wire tests assert the opcodes end to end, and a ci_pinning guard locks the framing in — EnvFilter::from_default_env() filtered out everything when RUST_LOG was unset, so the daily log stayed empty (no startup, engine, or Discord diagnostics at all); an explicit RUST_LOG still overrides the default; regression tests + ci_pinning guard added — the worker now logs every IPC success/failure (visible in the crash logs) and exposes a shared connection state; the Stream view shows whether the handshake was accepted ("Connected") instead of silently showing only Discord's plain game-detection card; tests + ci_pinning guard + docs updated — save() wrote the eframe storage but nothing read it back, silently dropping every configured setting (theme, Discord client id, hotkeys, OBS WebSocket, MIDI presets, …); RivuletApp::new now restores via eframe::get_value under APP_KEY and re-attaches the live engine + CLI timeout; eframe-storage round-trip tests and a ci_pinning guard added
- docs(presence): add a state-reference table to docs/activity-status.md covering all six states — DE/EN labels, trigger conditions, and transitions; the ci_pinning guard now keeps the documented table in sync with the model
- feat(ui): add a status legend to the Stream view — one row per presence state with a hover tooltip explaining when it appears and what it means; the active state is highlighted, keys are localized DE/EN and pinned by ci_pinning
- feat(presence): wire the previously unused PresenceActivity::Error state — engine/capture failures surface as a localized "Error"/"Fehler" status with priority over activity labels, streaming starts clear stale errors, and the payload never leaks the raw error text (tests + docs updated)
- fix(presence): sync Discord Rich Presence from the global UI update every frame, not only while the Stream view is visible — starting/stopping a recording now updates the Discord status from any tab; regression + ci_pinning guards added, docs updated
- fix(ui): make tabs responsive — the central view content and the navigation sidebar now live in scroll areas (controls stay reachable when the window is shrunk) and main.rs sets a minimum window size; responsive layout is covered by ui_smoke/ui_accessibility/ui_regression source-contract tests and a ci_pinning guard
- feat(m5): MIDI learn mode (capture the next moved control into the add-binding row without dispatching it) and per-device mapping presets (save/apply/delete, keyed by stable port name) in Settings
- feat(m5): add MIDI controller mapping (Korg NanoKontrol etc.) — hardware-free parse/dispatch core in `rivulet-core::midi` (Note/CC → scene switch, master-volume fader, mute, chroma-key toggle), `midir` device bridge in the GUI, Settings section with device picker and binding table, persisted bindings, i18n DE/EN (see docs/midi.md)
- ci: install libasound2-dev on Linux for the midir ALSA backend; add CI wiring test for the MIDI mapping
- feat(m5): add OBS WebSocket v5 remote control server (`rivulet-obs-websocket`) for Stream Deck / TouchPortal — scenes, sources, recording/streaming control, optional SHA-256 auth, event subscriptions, request batches; verified end-to-end with a real WebSocket client (#72)
- feat(gui): wire OBS WebSocket server into Settings (enable/port/password), bridge it to the real scene manager/engine, and broadcast GUI-initiated changes to connected clients (see docs/obs-websocket.md)
- feat(presence): add opt-out, non-blocking Discord Rich Presence adapter (`rivulet-core::discord`) with IPC + graceful degradation
- feat(presence): wire opt-out toggle into the Stream view and persist it
- feat(presence): include the user-selected game/source name in the presence state; make the Discord application client ID configurable in Settings
- test(presence): add CI smoke test that runs the Discord adapter against a local IPC listener (Unix socket + named pipe) and verifies handshake + SET_ACTIVITY
- fix(update): wait for app exit before replacing files on Windows
- fix(ui): redact secrets from smoke reports
- feat(streaming): add platform setup assistant
- test(streaming): add documented RTMPS smoke test
- docs: add first stream platform checklist
- feat(presence): localize Discord activity and include game name
- feat(presence): document optional Discord adapter roadmap
- fix(windows): make MSI upgrades replace existing install
- fix(m4): derive virtual camera defaults
- fix(gui): show implemented streaming view
- feat(m4): add virtual camera lifecycle contract
- fix(updater): avoid GUI deadlock during installation
- fix(updater): prevent update crash by adding file existence check and deferring installer cleanup
- fix(ci): isolate actionlint archive extraction
- debug(ci): print README head before parity check
- debug(ci): print heading sample when parity section is missing
- test(streaming): de-flake reconnect worker timing test
- docs(security): add responsible-disclosure security policy
- fix(ci): pin docker base and actionlint downloads
- fix(ci): deduplicate test attribute in M3 report test
- docs(m3): close streaming milestone with completion report
- feat(streaming): add NDI output contract; refresh action pins
- feat(streaming): add VOD track configuration model
- fix(ci): pin checkout action in wiki workflow
- feat(streaming): add WHIP session lifecycle and teardown
- fix(ci): validate and publish wiki checkout correctly
- fix(ci): accept wiki translation page pairs
- fix(ci): pass wiki checkout to translation checks
- fix(ci): detect wiki language links across lines
- docs(ci): automate bilingual wiki checks
- docs: define bilingual wiki navigation
- docs: define GitHub Wiki content policy
- docs: add end-user guide
- fix(ci): match RIST identity dump format
- fix(ci): make RIST buffer probe portable
- fix(ci): capture RIST receiver buffer diagnostics
- feat(streaming): complete M3 transport verification
- test(streaming): verify RIST delivery and retry windows
- fix(updater): accept MSI reboot-required exit code
- feat(streaming): expose live bitrate change diagnostics
- fix(updater): launch Windows installer asynchronously
- fix(ci): report RIST sender timeout
- fix(ci): use installed GStreamer binary in RIST smoke
- fix(ci): harden action pin and RIST diagnostics
- fix(gui): persist theme on application exit
- fix(streaming): restore queue telemetry API
- feat(streaming): show per-target queue telemetry
- fix(ci): stabilize RIST receiver readiness check
- fix(ci): bound RIST smoke test runtime
- ci(deps): split Cargo and action update ownership
- test(gui): add accessibility regression contract
- fix(ci): validate RIST image diagnostics
- fix(security): update yanked chacha20 dependency
- fix(ci): build RIST image before inspection
- fix(rist): payload MPEG-TS into RTP via rtpmp2tpay for ristsink
- Inspect Rist plugin (#94)
- fix(ci): declare RIST MPEG-TS caps
- fix(ci): use native RIST MPEG-TS caps
- fix(ci): stop Dependabot bot approval failures
- feat(streaming): add network telemetry to adaptive bitrate
- fix(ci): make RIST smoke caps explicit
- fix(ci): provide RTP caps for RIST smoke
- fix(ci): correct RIST MPEG-TS smoke pipeline
- fix(ci): stabilize release retries and RIST pipeline
- feat(perf): validate runtime resource telemetry
- test(ci): include RIST in required checks
- fix(ci): use valid RIST sink properties
- test(ci): add RIST interoperability smoke test
- feat(streaming): wire health-driven bitrate and WHIP contract
- feat(ci): activate resource efficiency gate
- feat(streaming): expose bounded delay overflow
- fix(release): reset generated files before branch reuse
- fix(ci): run SRT receiver in listener mode
- fix(release): make version branch retries idempotent
- fix(ci): stabilize SRT smoke and pinning checks
- fix(ci): use valid SRT smoke image reference
- feat(streaming): rebuild complete target branches
- test(ci): add reproducible SRT receiver smoke test
- feat(streaming): harden transport interoperability and reconnects
- fix(release): always publish GitHub releases after tagging
- feat(streaming): automate reconnect and transport fanout
- feat(streaming): add cancellable reconnect worker
- feat(streaming): add reconnect runtime contracts
- feat(streaming): harden reconnect and transport supervision
- feat(streaming): integrate multistream fanout
- feat(streaming): add live policy and target fanout contracts
- feat(streaming): add SRT and RIST contribution contract
- feat(streaming): add WHIP signaling client
- feat(streaming): add multistream target model
- fix(ci): unify upload artifact action pin
- feat(streaming): document WHIP strategy spike
- ci: classify OBS features against product vision
- ci: monitor OBS upstream feature releases
- test(gui): add egui regression snapshot job
- test(gui): add cross-platform UI smoke contract
- feat(streaming): add delay and multitrack video support
- feat(streaming): add stream presets and adaptive bitrate policy
- docs(m2): reflect closed milestone status
- docs(m2): close milestone with quality gate
- docs(m2): clarify cross-platform UX review procedure
- docs(m2): record cross-platform UI UX gate
- feat(filters): add per-source chroma key controls
- feat(m2): complete scene workflow controls and quality docs
- fix(ci): satisfy redundant closure lint in scene export
- feat(scenes): add profile workflows and scene overlays
- feat(scenes): add scene hotkeys and auto-switch rules
- feat(scenes): add collection import export and duplication workflows
- fix(ci): prepare releases without protected branch push
- fix(gui): satisfy live preview clippy
- fix(core): satisfy snapshot clippy lint
- feat(gui): add recording live preview
- feat(gui): add deterministic scene snapshots
- fix(ci): resolve current RustSec advisories
- fix(ci): remove yanked image codec dependency
- fix(ci): resolve cargo audit dependency failures
- ci: add dependency gates and distribution readiness
- ci: require security and scorecard checks
- docs(ci): refresh generated action pin table
- docs(security): document develop ruleset bypass
- ci: add required develop branch checks

## [0.64.0-alpha.1] - 2026-08-25
- feat(security): add OpenSSF Scorecard analysis

## [0.63.0-alpha.1] - 2026-08-25
- feat(security): enable CodeQL and dependency review

## [0.62.0-alpha.1] - 2026-08-25
- feat(gui): add milestone quality gates and studio mode

## [0.61.1-alpha.1] - 2026-08-25
- fix(gui): avoid nested egui context lock

## [0.61.0-alpha.1] - 2026-08-25
- feat(diagnostics): capture pre-Rust startup failures

## [0.60.1-alpha.1] - 2026-08-25
- fix(logging): record startup diagnostics before GUI launch
- refactor(logging): route diagnostics through tracing

## [0.60.0-alpha.1] - 2026-08-25
- feat(logging): add rotating diagnostic logs

## [0.59.1-alpha.1] - 2026-08-25
- fix(gui): keep transition updates non-blocking

## [0.59.0-alpha.1] - 2026-08-25
- feat(scenes): add cut and fade transitions

## [0.58.0-alpha.1] - 2026-08-25
- feat(composition): add per-scene source editor

## [0.57.0-alpha.1] - 2026-08-25
- feat(scenes): complete remaining M2 organisation work

## [0.56.0-alpha.1] - 2026-08-25
- feat(scenes): add collections and duplication

## [0.55.0-alpha.1] - 2026-08-25
- feat(scenes): add undo and redo history

## [0.54.0-alpha.1] - 2026-08-25
- feat(gui): refine responsive and accessible styling
- refactor(gui): align styling with desktop UI guidance

## [0.53.0-alpha.1] - 2026-08-25
- feat(gui): standardize palette and interaction feedback

## [0.52.0-alpha.1] - 2026-08-25
- feat(sources): add browser source contract and configuration

## [0.51.1-alpha.1] - 2026-08-24
- fix(tests): improve ci_signing skip-worktree error hint, update docs

## [0.51.0-alpha.1] - 2026-08-24
- feat(gui): add hover/active accent strokes and preview fade-in animation

## [0.50.0-alpha.1] - 2026-08-24
- feat: glassmorphism effect — semi-transparent panels

## [0.49.0-alpha.1] - 2026-08-24
- feat: wire theme::init into the GUI and drive colors from the palette

## [0.48.0-alpha.1] - 2026-08-24
- feat: add manual refresh + live window-list update to game-capture preview

## [0.47.1-alpha.1] - 2026-08-24
- fix: move game-window preview methods to a shared linux+windows impl

## [0.47.0-alpha.1] - 2026-08-24
- feat: game capture live preview + window picker on Linux

## [0.46.0-alpha.1] - 2026-08-24
- feat: game capture live preview + fix window title leaking into Source dropdown
- docs: add game capture live preview to M2 roadmap
- test: add theme persistence verification tests

## [0.45.0-alpha.1] - 2026-08-24
- feat: S5a + S6 + S7 + S8 — Browser spike, Media, Color, Audio sources

## [0.44.0-alpha.1] - 2026-08-24
- feat: S3 Text source + S4 Webcam source with i18n and tests

## [0.43.5-alpha.1] - 2026-08-23
- fix(updater): wait for installer on all platforms + fix macOS test

## [0.43.4-alpha.1] - 2026-08-23
- fix(updater): wait for installer process before deleting downloaded file

## [0.43.3-alpha.2] - 2026-08-23
- Initial release or no new commits.

## [0.43.3-alpha.1] - 2026-08-23
- fix: add 3-strategy GStreamer download to build-package.yml

## [0.43.2-alpha.1] - 2026-08-23
- fix: resolve clippy::field_reassign_with_default in source.rs tests

## [0.43.1-alpha.1] - 2026-08-23
- fix: gate source_label() for Linux/Windows only (macOS compilation)

## [0.43.0-alpha.1] - 2026-08-23
- feat: S2 — Image source with single-file and folder slideshow modes

## [0.42.1-alpha.1] - 2026-08-23
- fix: source selection persists when switching to window picker

## [0.42.0-alpha.1] - 2026-08-23
- feat: S1 — Source abstraction layer with transforms
- revert: remove unsupported continue-on-error from release workflow
- ci: make Windows build optional in release workflow (GStreamer 503)

## [0.41.7-alpha.1] - 2026-08-23
- fix: G6 PipeWire — use fully-qualified path for VideoInfoRaw in struct

## [0.41.6-alpha.1] - 2026-08-23
- fix: G6 PipeWire — apply rustfmt to match CI formatting

## [0.41.5-alpha.1] - 2026-08-23
- fix: G6 PipeWire — move all shared state into PipeWireUserData

## [0.41.4-alpha.1] - 2026-08-23
- fix: G6 PipeWire — wrap closures in Arc for Send safety on Linux

## [0.41.3-alpha.1] - 2026-08-23
- fix: G6 PipeWire — fix i32/u32 cast and MainLoopWeak Send issue

## [0.41.2-alpha.1] - 2026-08-23
- fix: G6 PipeWire — fix Linux CI API mismatches (source_type, parse, stream.size)

## [0.41.1-alpha.1] - 2026-08-23
- fix: G6 PipeWire portal — use Rc types for cross-platform compat, add GUI dep

## [0.41.0-alpha.1] - 2026-08-23
- feat: G6 – Linux PipeWire portal fullscreen capture

## [0.40.1-alpha.1] - 2026-08-23
- fix: robust GStreamer download with mirrored release fallback

## [0.40.0-alpha.1] - 2026-08-23
- feat: G5 – Performance verification benchmark framework + CI gate
- ci: add retry logic for GStreamer MSI download
- ci: cache GStreamer MSIs to avoid transient 503 download failures
- ci: cache GStreamer MSIs to avoid transient 503 download failures

## [0.39.3-alpha.1] - 2026-08-22
- fix: gate FrameHeader/DEFAULT_SHM_SIZE imports behind cfg(windows)

## [0.39.2-alpha.1] - 2026-08-22
- fix: gate OpenGL hook DLL behind #[cfg(target_os = "windows")]

## [0.39.1-alpha.1] - 2026-08-22
- fix: remove cfg gate from PathBuf import in opengl_hook.rs

## [0.39.0-alpha.1] - 2026-08-22
- feat: G4 – OpenGL wglSwapBuffers hook for fullscreen game capture

## [0.38.2-alpha.1] - 2026-08-22
- fix(vulkan-layer): fix CI clippy errors for Clippy 1.98

## [0.38.1-alpha.1] - 2026-08-22
- fix(vulkan-layer): fix loader ABI, add live smoke test, close Issue #55
- docs: mark G3 done with the G5 budget caveat, close Issue #56
- chore: fix full-workspace macOS build and clippy warnings

## [0.38.0-alpha.1] - 2026-08-22
- feat: wire Vulkan layer into Windows GUI as preferred game capture backend

## [0.37.1-alpha.1] - 2026-08-21
- fix: cleanup downloaded installer after successful update

## [0.37.0-alpha.1] - 2026-08-21
- feat: G3 build integration — build.rs copies layer manifest to target dir

## [0.36.0-alpha.1] - 2026-08-21
- feat: G3 start_vulkan_layer_capture() — channel-based frame reading from layer

## [0.35.0-alpha.1] - 2026-08-21
- feat: G3 capture channel reader — ShmReader for reading layer frames
- feat: G3 build integration — build.rs copies VkLayer_rivulet_capture.json to target dir, layer DLL + manifest colocated

## [0.34.0-alpha.1] - 2026-08-21
- feat: G3 capture channel — shared memory IPC for frame transfer

## [0.33.0-alpha.1] - 2026-08-21
- feat: G3 layer wiring — VulkanHook::with_backend() + multi-path layer discovery

## [0.35.0-alpha.1] - 2026-08-21
- feat: G3 build integration — build.rs copies VkLayer_rivulet_capture.json to target dir, layer DLL + manifest colocated
- feat: G3 layer activation — VulkanLayerConfig for VK_LAYER_PATH env setup
- feat: G3 layer wiring — VulkanHook::with_backend() enables layer in InstanceCreateInfo
- feat: G3 capture channel — shared memory IPC (FrameHeader protocol, CreateFileMapping/shm_open), 18 layer tests
- feat: G3 capture channel reader — `ShmReader` in rivulet-core for reading frames from layer, 5 tests

## [0.31.0-alpha.1] - 2026-08-21
- feat: G3 layer tests — 14 tests pass, clippy clean

## [0.30.0-alpha.1] - 2026-08-21
- feat: G3 Vulkan capture layer — ash 0.38, vkQueuePresentKHR interception, staging buffer readback

## [0.29.0-alpha.1] - 2026-08-21
- feat: G3 Vulkan capture pipeline — staging buffer readback, 12 tests pass

## [0.28.0-alpha.1] - 2026-08-21
- feat: G3 Vulkan layer (cdylib) — VK_LAYER_RIVULET_capture with vkQueuePresentKHR interception + staging buffer readback
- feat: G3 layer negotiation — vkNegotiateLoaderLayerInterfaceVersion, instance/device/swapchain/present hooks
- feat: G3 capture pipeline — image transition PRESENT_SRC → TRANSFER_SRC, cmd_copy_image_to_buffer, HOST_VISIBLE staging → RGBA pixels
- chore: replace non-compiling `vulkan` crate with `ash` 0.38 (full features)
- docs: link the new roadmap items to their GitHub issues
- docs: update G3 roadmap — layer done, next: recording pipeline integration
- feat: G3 layer activation — `VulkanLayerConfig` for `VK_LAYER_PATH` + `VK_INSTANCE_LAYERS` env var setup, 7 tests
- feat: G3 `VulkanHook::with_backend()` — enables layer in InstanceCreateInfo when backend is Layer

## [0.27.1-alpha.1] - 2026-08-21
- fix: decouple the non-compiling G3 Vulkan draft from the build
- chore: apply rustfmt to the G3 vulkan_hook module
- ci: verify the OBS feature-parity checklist against a machine-readable catalog
- docs: add OBS features without a Rivulet counterpart to the roadmap

## [0.27.0-alpha.1] - 2026-08-21
- feat: G3 Vulkan hook infrastructure for zero-overhead game capture

## [0.26.0-alpha.1] - 2026-08-21
- docs: note Windows GUI backend indicator in G2 roadmap entry
- feat(gui): show active capture backend during Windows recordings (G2)
- ci: make Linux game-window verification robust against window-map timing

## [0.25.0-alpha.1] - 2026-08-21
- fix(release): stop changelog size doubling and repair CHANGELOG.md
- docs: mark G2 DXGI backend done in M2 roadmap
- feat: G2 DXGI Desktop Duplication capture backend
- test: use child ids in scene ordering assertions
- fix: use as_chunks in record_screen example for clippy 1.98
- docs: mark scene management done in M2 roadmap
- feat: scene management - multiple scenes, switching, add/rename/remove
- docs: mark M1 milestone as closed in roadmap table
- docs: fix remaining roadmap status inconsistencies (M4/M5 + features)
- docs: correct M2 status and scene organisation checkbox
- docs: add M1 target date to milestone overview table
- docs: live milestone progress badges in roadmap overview
- chore: ignore .freebuff/ tool artifacts
- docs: replay buffer roadmap status + game capture strategy (G1)
- feat: replay buffer engine module (instant replay)
- feat: game capture implementation & scene organisation
- feat: game capture priority & replay buffer i18n updates

## [0.24.0-alpha.1] - 2026-08-20
- feat: scene organisation - folders, color coding, search/filter
- ci: avoid stale Cargo build artifacts
- test(ci): run Linux game-window test by name
- ci: install xdpyinfo for Linux game-window test
- test(ci): verify Linux game-window enumeration with xdotool
- Merge pull request #52 from thoser666/alert-autofix-47
- Merge pull request #53 from thoser666/alert-autofix-48
- docs: document camera and game capture features
- Potential fix for code scanning alert no. 48: Clear-text logging of sensitive information
- Potential fix for code scanning alert no. 47: Clear-text logging of sensitive information

## [0.23.2-alpha.1] - 2026-08-19

- fix(core): adapt Linux game capture to the xcap 0.9.8 API

## [0.23.1-alpha.1] - 2026-08-19

- fix(gui,core): repair macOS and Linux builds after camera/game capture feature

## [0.23.0-alpha.1] - 2026-08-19

- feat: camera and game capture sources with GUI integration

## [0.22.2-alpha.1] - 2026-08-19

- fix(gui): gate platform-specific recording functions with #[cfg] to fix macOS build

## [0.22.1-alpha.1] - 2026-08-19

- fix(gui): gate timer overlay behind recording platforms to fix macOS build

- docs(readme): clarify per-scene source positioning in M2

- docs(readme): add community-requested features — VST3, Master Mix, Scene Orga, MIDI, Undo/Redo

- docs(readme): prioritize gaming features — Game Capture (M2), Replay Buffer (M4)

- docs(readme): update roadmap — M1 complete, M2/M3/M4 aligned with OBS parity

- docs(readme): update features section (remove outdated version refs, update settings)

- docs(readme): remove redundant 'In Development' section

## [0.22.0-alpha.1] - 2026-08-19

- feat(overlay): add recording timer overlay and FPS counter

- docs(release): add release strategy and enable fix:-commit alpha releases

## [0.21.0-alpha.1] - 2026-08-18

- ci: check status color contrast (WCAG AA) in the lints job

- feat(gui): add theme infrastructure with scheme-aware status colors

## [0.20.0-alpha.1] - 2026-08-18

- feat(gui): add sidebar navigation skeleton with placeholder views

- docs(ui): add UI/design guide for navigation and egui conventions

- docs(release): add backfill tooling and docs for orphaned alpha tags

- fix(gui): show the target version throughout the update flow

## [0.19.1-alpha.1] - 2026-08-18

- fix(signing): verify the nested Windows signature instead of stripping

- fix(signing): resolve self-signed identity and strip pre-existing signature

- fix(signing): verify the Windows signature without root-store trust

- fix(signing): make the macOS smoke-test cert a leaf (CA:FALSE)

- fix(signing): export the macOS smoke-test p12 with -legacy

- fix(signing): use a committed self-signed cert for the Windows E2E test

- fix(signing): give the macOS smoke-test cert the Code Signing EKU

- fix(signing): sign macOS smoke test by identity hash, not name

- fix(signing): generate the Pester cert via .NET to avoid pwsh 7.5 hang

- fix(signing): scope macOS codesign to the throwaway keychain

- ci(signing-e2e): fix macOS p12 import and Windows Pester hang

- fix(signing): use base64 -D for macOS decode compatibility

- chore(deps): upgrade ureq from 2.12 to 3.4 (fix API migration)

- refactor(core): derive Default for VideoCodec (pre-existing clippy violation)

- fix(gui): keep hotkey handling compiling on macOS (no recording engine yet)

## [Unreleased]

- ci(signing-e2e): fix macOS smoke test — a self-signed test cert is never *trusted*, so `security find-identity -v` reported "0 valid identities" and signing aborted; the signer now lists every codesigning identity (no `-v`), imports via the canonical `-A -t cert -f pkcs12` recipe, and skips the RFC3161 timestamp so the test stays offline (p12 is generated with legacy algorithms and a CA:FALSE leaf cert because macOS 26 rejects OpenSSL 3's modern defaults)

- ci(signing-e2e): fix Windows Pester test — cert generation and root-store trust both hang on the runner, so a throwaway cert is committed as a fixture; cmd.exe's Microsoft signature can't be stripped (`signtool remove` fails with 0x57), so the applied signature is nested and is verified with `signtool verify /all /v`; make the RFC3161 timestamp skippable; fix Pester 5 scoping; add job timeouts; test renamed to `sign-pester.tests.ps1`

- ci(security): redact signing-secret details from the beta-gate JSON/comment output (CodeQL alert #45)

## [0.19.0-alpha.1] - 2026-08-18

- feat(region): add region capture with interactive drag selection and multi-monitor selection (Linux & Windows)

## [0.18.0-alpha.1] - 2026-08-18

- feat(preset): add recording preset management (1080p60, 720p30, ...)

## [0.17.0-alpha.1] - 2026-08-18

- feat(codec): add codec selection UI (H.264/H.265/VP9)

- docs(readme): mark hotkeys as done in M1, add to feature list

## [0.16.0-alpha.1] - 2026-08-17

- feat(hotkeys): add record/pause/mute hotkeys with pause & mute support

- refactor(audio): centralize pipeline warn/error messages

- test(audio): capture tracing output to verify record_skipped logs

- refactor(audio): emit the skipped-filter log via a testable helper

- refactor(core): centralize localized filter names in SkippedFilter

- test(gui): assert skipped-filter warnings match the capture log

- refactor(core): make the skipped-filter warning platform-neutral

- fix(audio): re-export SkippedFilter from the crate root

- refactor(audio): return skipped filters from build_source_branch

- docs(changelog): move skipped-filters GUI entry to the current release section

- feat(gui): warn in the Linux audio mixer when filters were skipped

## [0.15.0-alpha.1] - 2026-08-17

- refactor(audio): centralize audio pipeline warn/error messages as testable message functions

- test(audio): capture tracing output to verify record_skipped emits the skipped-filter warning

- refactor(audio): emit the skipped-filter log line via SkippedFilter::log_message and test its exact text

- refactor(core): centralize localized filter names in SkippedFilter::feature_name_in

- test(gui): verify skipped-filter warnings use the same feature names as the capture log

- refactor(core): move SkippedFilter into rivulet-core and make the skipped-filter warning formatting platform-neutral

- feat(gui): warn in the Linux audio mixer when filters were skipped (missing GStreamer elements)

- feat(audio): expose skipped audio filters via AudioCapture::skipped_filters

- docs(readme): document step-by-step signing secret setup

- fix(audio): skip audio filter elements that are not installed

- ci(beta-gate): evaluate beta-readiness on every push

- docs(readme): define the beta-gate criteria in the roadmap

## [0.14.0-alpha.1] - 2026-08-17

- feat(gui): extend the no-frame recording timeout to Linux

- ci(beta-gate): evaluate beta-readiness on every push (scripts/check-beta-gate.py)

- fix(audio): skip audio filter elements that are not installed (e.g. webrtcdsp on Ubuntu) instead of failing the capture

- docs(readme): document step-by-step signing secret setup (certificates + all 7 secrets)

- feat(audio): expose skipped audio filters via AudioCapture::skipped_filters()

## [0.13.0-alpha.1] - 2026-08-17

- feat(gui): make the no-frame recording timeout configurable

- docs(readme): define the beta-gate criteria in the roadmap

## [0.12.0-alpha.1] - 2026-08-17

- feat(gui): abort Windows recording when no frame arrives within 5 s

- feat(gui): make the no-frame timeout configurable via `--no-frame-timeout <seconds>`

- feat(gui): extend the no-frame timeout to Linux recordings (fires mid-recording too)

## [0.11.0-alpha.1] - 2026-08-17

- feat(gui): surface engine and capture errors in the UI

- feat(gui): abort a Windows recording with an error when no frame arrives within 5 s (pipeline never started)

- fix(gui): stop the disconnect probe from swallowing capture frames

- fix(gui): move AtomicBool/Ordering/Arc imports to unconditional scope

- fix(ci): add --entrypoint bash to ImageMagick docker run

- test(gui): add recording state and format_bytes tests

- docs: update README, CHANGELOG, and LINUX_BUILD

## [0.10.0-alpha.1] - 2026-08-17

- feat(updater): add download progress bar

- fix(gui): only stop recording when capture thread actually disconnects

- fix(gui): stop the disconnect probe from swallowing capture frames (no MP4 was written)

- feat(gui): surface engine and capture errors in the UI instead of only on the console

- fix(updater): show MSI installer UI instead of silent install

- fix(gui): enable eframe links feature for hyperlink_to

## [0.9.0-alpha.1] - 2026-08-17

- feat(gui): embed real Rivulet icon in the Windows executable

## [0.8.0-alpha.1] - 2026-08-17

- feat(audio): complete M1 audio module (filters + monitoring)

- ci(actions): add --json and --comment output to the pin checker

- ci(actions): bump pinned actions to current major versions

- ci(actions): separate same-major staleness from newer majors

- ci(actions): detect stale action pins outside Dependabot's schedule

- ci(actions): generate the action-pin table from the workflows

- ci(dependabot): auto-approve and auto-merge Dependabot PRs

- docs(ci): add central reference mapping action SHAs to upstream versions

- ci(dependabot): keep SHA-pinned GitHub Actions current

- ci(workflows): pin third-party actions to full commit SHAs

- ci(assets): pin the ImageMagick image by content digest

- chore(assets): add docker wrapper for regenerating assets

- ci(assets): pin asset generation to a fixed ImageMagick image

- ci(assets): verify generated assets match committed files

- ci(release): attach social preview images as release assets

- docs(assets): add 1200x630 OpenGraph fallback image

- docs(assets): add GitHub social preview (OpenGraph) image

- docs(assets): refine thumbnail contrast and colors

- chore(assets): add macOS app icon and wire it into the bundle

- chore(assets): generate thumbnail and icon reproducibly

- docs(assets): add app thumbnail and Linux AppImage icon

- test(ci): add shellcheck for macOS scripts and Pester tests for sign.ps1

- refactor(ci): extract build/package/sign steps into a reusable workflow

- ci: lint GitHub Actions workflows with actionlint

- ci(packaging): smoke-test code signing with self-signed certificates

- ci(packaging): complete code signing for Windows and macOS

- chore(core): translate remaining German log and error messages to English

## [0.7.0-alpha.1] - 2026-08-16

- feat(packaging): let users choose the Rivulet install directory in the MSI

- fix(updater): enable the ureq tls backend (rustls) for HTTPS requests

- fix(core): make recording metric tests deterministic with injectable clock

- fix(packaging): add Start Menu and Desktop shortcuts to the Windows MSI

## [0.6.0-alpha.1] - 2026-08-16

- feat(updater): add auto-update via GitHub Releases (check, download, install)

- chore: update copyright year in LICENSE

## [0.5.0-alpha.1] - 2026-08-16

- feat(core): track recording performance metrics (FPS, encoder load, file size)

- docs(readme): document M9 bot coexistence with the Vivid bot

## [0.4.0-alpha.1] - 2026-08-16

- feat(core): add i18n layer and switch project to English

- docs(readme): expand roadmap with OBS differentiation (M6-M8)

## [0.3.0-alpha.1] - 2026-08-16

- feat(core): hardware video encoding (NVENC/QuickSync/AMF) with auto-detection

- chore(deps): update eframe requirement from 0.35.0 to 0.36.1

## [0.2.4-alpha.1] - 2026-08-15

- fix(ci): declare MSI package as x64 platform (ICE80)

## [0.2.3-alpha.1] - 2026-08-15

- fix(ci): Win64 mark on harvested MSI components

## [0.2.2-alpha.1] - 2026-08-14

- fix(ci): 64-bit mark in MSI harvest (ICE80)

- chore(ci): fix GitHub Actions warnings

## [0.2.1-alpha.1] - 2026-08-14

- fix(ci): convert MSI version to numeric format

## [0.2.0-alpha.1] - 2026-08-14

- feat(ci): manual alpha release trigger via workflow_dispatch

- fix(ci): fix AppImage and MSI packaging

## [0.1.0-alpha.1] - 2026-08-14

- feat(ci): fix release versioning (first release + manifest update)

## [0.0.0-alpha.1] - 2026-08-14

- Initial release
- feat(exit-evidence): close out #297 — smoke-test docs updated, README checked, M8 close-out recorded (feat/297-closeout)
