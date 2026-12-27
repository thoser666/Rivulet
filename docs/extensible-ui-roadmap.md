# M11 – Extensible UI & Plugin Platform

Rivulet reserves a separate milestone for customizable layouts and UI plugins.
This work must not weaken streaming reliability or expose credentials.

## Design Documents

- **Plugin System RFC** ([`docs/plugin-system-rfc.md`](plugin-system-rfc.md)): complete
  design for manifest format, WASM sandbox, host API, capability model, and
  plugin lifecycle. Builds on the VST3 host boundary shipped in M5.
- **Plugin core (RFC Phases 1–2):** manifest parser/validator
  (`rivulet-core/src/plugin_manifest.rs`) and the wasmtime-based WASM runtime
  (`rivulet-core/src/plugin_runtime.rs`) with per-call fuel budgets,
  epoch-based wall-clock timeouts, the full Loaded → Initialized → Active →
  Inactive → Unloaded lifecycle, and the core host imports (`host_log`,
  `host_config_read/write`, `host_time_now`, `host_ui_invalidate`). Both are
  core-only: the GUI permission/approval flow and panel integration are the
  remaining Phase 3+ work packages below.

## Work packages

- **P1 – Persistable UI layout:** versioned workspace state, migrations, safe defaults,
  and no secrets or runtime handles in storage ([#500](https://github.com/thoser666/Rivulet/issues/500)).
- **P2 – View registry:** stable IDs for built-in and optional views; navigation, Help,
  and accessibility derive from one registry ([#501](https://github.com/thoser666/Rivulet/issues/501)).
- **P3 – Declarative UI plugins:** manifest-defined panels, menu items, help pages,
  enable/disable state, and API compatibility checks.
- **P4 – Permission model:** explicit capabilities for UI, network, filesystem,
  capture, audio, and secrets; sensitive capabilities denied by default.
- **P5 – Isolated execution:** preferably WASM, with timeouts, resource limits,
  and failure isolation so a plugin cannot terminate the GUI.
- **P6 – Quality gate:** compatibility, migration, accessibility, UX, performance,
  security, and example-plugin checks.

## M11 completion gate

M11 is complete only after the common checks in
[`milestone-quality-gates.md`](milestone-quality-gates.md) and all M11-specific
checks pass. The final report must include:

- layout persistence round-trip and migrations from every supported schema;
- registry ordering, duplicate-ID handling, localization, keyboard focus, and labels;
- malformed/incompatible manifest rejection and explicit capability prompts;
- proof that secrets and runtime handles are excluded from persisted state;
- timeout, cancellation, crash-isolation, and disabled-plugin recovery tests;
- CPU, memory, startup, frame-time, and idle-repaint measurements;
- Windows, Linux, and macOS results, or a documented `BLOCKED`/`N/A` reason.

No Blocker or Critical finding may remain. High findings must be fixed or assigned
to a named follow-up issue and milestone. The result is recorded in
`docs/m11-quality-report.md` as `PASS`, `CONDITIONAL`, or `FAIL`.

## Guardrails

- `eframe::Storage` may contain layout and non-sensitive preferences only.
- Stream keys, tokens, passwords, and private endpoints remain in the OS credential
  store and are never exposed to a UI plugin by default.
- Native dynamic libraries are not the initial plugin format because they share the
  GUI process and can crash or compromise it.
- Each plugin must declare an API version and requested capabilities.

The first implementation target is P1. P2 follows once the persistence schema and
migration behavior are stable.
