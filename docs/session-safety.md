# Session safety

Two guards keep a running session from ending by accident, and one restores it
after a crash.

## Closing while an output runs

A close request from the window button or the window manager is cancelled while
a stream or a recording runs. A modal names what runs (a stream, a recording, or
both):

- **Keep running** returns to the session, nothing is stopped.
- **Close anyway** closes the app at once.

`RivuletApp::handle_close_request` sends `ViewportCommand::CancelClose` and
opens the question; `draw_close_confirmation` sends `ViewportCommand::Close`
when the user agrees. `close_confirmed` remembers the decision, so the next
close does not ask again. If the output ends while the question is open, the
next close works without it. The body text is picked from the two booleans by
`close_guard_body`, so the three cases cannot drift apart.

## Autosave and restore

eframe writes the app state on exit, so a crash would lose everything since the
last clean shutdown. `rivulet-gui/src/autosave.rs` keeps two files in
`<local data dir>/Rivulet/autosave`:

- `collection.json` — the scenes and sources, written atomically (temporary
  file plus rename, so a crash mid-write leaves the previous file).
- `session-open` — the session marker. It exists while the app runs and is
  removed in `on_exit`.

A snapshot is written on the first frame, then once a minute, and once more on
exit. A marker that still exists at start means the previous run did not shut
down; the snapshot is then offered instead of being overwritten, and nothing is
written until the user decides:

- **Restore** adopts the snapshot as one undoable compound step, so `Ctrl+Z`
  returns to the fresh profile.
- **Discard** deletes the snapshot and starts clean.

The snapshot holds scenes and sources; undo histories are not part of it, so a
restored collection starts with a clean history, like a freshly opened file. A
snapshot that no longer deserialises (older schema) is treated as missing: the
app starts clean instead of failing to open.

## Tests

`autosave.rs` covers the round trip, the broken file, the marker and the atomic
write. `autosave_tests` in `rivulet-gui/src/app.rs` covers a clean start, an
unclean start that must not overwrite the snapshot, the restore-as-one-step
rule, the discard path and the dialog itself (`egui_kittest`).
