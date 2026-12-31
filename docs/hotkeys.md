# Hotkeys & Remapping

M5 issue **#80**. OBS-style hotkey handling: bind each action to a key plus
optional modifiers, rebind in the GUI, and — on Windows — have the bindings keep
working while the app is unfocused.

## Actions

| Action            | Default  | Meaning                         |
| ----------------- | -------- | ------------------------------- |
| `record`          | `F9`     | Start / stop recording          |
| `pause`           | `F10`    | Pause / resume recording        |
| `mute`            | `F11`    | Mute / unmute capture audio     |
| `save_replay`     | `F12`    | Save the replay buffer as clip  |
| `delete_source`   | `Delete` | Delete the selected source/scene item (locked sources are kept) |
| `monitor_toggle`  | — (unbound) | Toggle monitoring of the selected audio source (off ↔ last active mode) |
| `monitor_cycle`   | — (unbound) | Cycle monitoring of the selected audio source (off → monitor only → monitor and output → off) |
| Scene hotkeys     | —        | Switch to a scene (assigned per scene) |

## Rebinding

The **Settings → Hotkeys** screen lists every action with a key ComboBox and
`Ctrl` / `Alt` / `Shift` toggles. Changes are written straight back into the
persisted `HotkeyConfig` and flagged for OS-level re-registration, so they apply
from the next frame and survive a restart.

## In-app vs. global

- **In-app (all platforms):** the focused window dispatches the bindings itself
  (`HotkeyBinding::pressed_in`). This works identically on Windows, Linux and
  macOS and is what powers the binding even without OS registration.
- **Global (Windows, while unfocused):** the bindings are registered with the OS
  via `RegisterHotKey` behind a dedicated message-pump thread
  (`rivulet-core::GlobalHotkey`). A `WM_HOTKEY` fires the same action dispatch
  used by the in-app path, so recording toggles, replay save and scene switching
  keep working while Rivulet is not the foreground window. Bindings are
  re-registered in place whenever the config changes.
- **`delete_source` is in-app only, deliberately.** It is destructive and
  repeat-sensitive: like OBS, the remove-item shortcut is app-local and is
  never registered with the OS, so an unfocused Rivulet cannot delete sources
  while you press Delete in another application. It also shares the text-input
  guard (it never fires while a text field is focused), so `Delete` keeps doing
  its ordinary editing job in rename fields and chat input. It is still fully
  rebindable through Settings → Hotkeys and deletes the selected source in the
  active scene (Studio Mode Preview when enabled); scene-locked sources are
  kept.

- **`Delete` inside the scene dock is the selection's key.** While the Scenes
  view or the Live workspace is active and the dock has a non-empty selection,
  `Delete` removes the selected scenes (asking for confirmation when more than one is selected)
  instead of deleting the selected composition source. The same block adds
  `Ctrl`/`Cmd`-click, `Shift`-click, `Ctrl`/`Cmd+A` and `Esc` for the selection;
  all of them stay behind the text-input guard, and `Ctrl`/`Cmd+F` focuses the
  search box wherever the dock is drawn. See
  [`scene-management.md`](scene-management.md#multi-select-and-bulk-actions).

- **Audio monitoring hotkeys (`monitor_toggle`, `monitor_cycle`).** Both actions
  ship unbound and are rebindable in **Settings → Hotkeys**. They act on the
  audio source selected in the Mixer (click the source name, or open its
  **Advanced audio** dialog); scenes carry no audio-source records, so the
  selection lives in the Mixer rather than in a scene item. Toggle switches
  monitoring off or back to the last active monitoring mode (default: monitor
  and output); cycle walks off → monitor only → monitor and output → off. With
  no selection (or a stale/non-audio selection) the action is a no-op and shows
  the Mixer status line instead. Both actions stay behind the text-input guard
  and never fire while a text field is focused; when bound they are registered
  at the OS level like `mute`. They reuse the #486 monitoring lifecycle: a
  missing or failed device keeps monitoring off and shows the existing
  `Monitoring unavailable: …` line, and starting or stopping monitoring never
  blocks an active recording or stream. Monitoring stays local playback only;
  no device name or audio leaves the machine. New EN/DE keys:
  `hotkey_monitor_toggle`, `hotkey_monitor_cycle`, `hotkey_monitor_toggle_hint`,
  `hotkey_monitor_cycle_hint`, `hotkey_unbound`,
  `audio_monitoring_no_source`, `audio_monitoring_select_hint`.

## Platform matrix (honest)

| Platform | In-app rebinding | OS-level while unfocused |
| -------- | ---------------- | ------------------------ |
| Windows  | ✅               | ✅ (`RegisterHotKey`)    |
| Linux    | ✅               | ⏳ not yet (needs X11 grab / Wayland shortcuts portal) |
| macOS    | ✅               | ⏳ not yet (needs Carbon `RegisterEventHotKey`)         |

`delete_source` is a deliberate exception to OS-level registration on every
platform (in-app only), because a global, unguarded `Delete` is a destructive
footgun — see the note above. It is still rebindable everywhere.

The GUI falls back cleanly: on platforms without OS registration the bindings
still fire whenever the app is focused, and there is no visual or functional
regression.

## Implementation notes

- `rivulet-core/src/global_hotkey.rs` is UI-agnostic: it takes action names plus
  `KeyCode` (Windows virtual-key code) and a `ModMask` bitfield (Ctrl/Alt/Shift/
  Super). The GUI translates egui keys to VK codes via `vk_code`.
- Modifier-only or unmapped keys are never registered at the OS level (a lone
  modifier is not a usable global hotkey).
- Actions are delivered over a non-blocking channel and dispatched on the next
  UI frame, so a fired hotkey never blocks the message pump.