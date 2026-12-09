# Logging and crash diagnostics

Rivulet initializes file logging before the GUI starts. Logs are written as
`rivulet-YYYY-MM-DD.log` in the per-user application data directory, one file
per local calendar day. ANSI color sequences are disabled so files can be
attached directly to bug reports.

Credentials never reach a log line. Stream keys are redacted out of pipeline
descriptions (see below), and every config type that carries a secret renders
it as `<redacted>` in its own `Debug` output, so a debug line, a panic message
or an error chain cannot surface one:

- chat: `ChatConfig` (Twitch OAuth token, YouTube API key), `TwitchChatConfig`
  (`oauth_token`) and `KickChatConfig` (session `token`),
- streaming: `StreamSettings` (stream key *and* ingest URL, which can embed the
  key) and `WhipSettings` (bearer token),
- platform updates and alerts: `InfoCredentials` (OAuth token) and
  `AlertsReceiverConfig` (Twitch EventSub secret).

`rivulet-core/tests/chat_secret_redaction.rs` and
`rivulet-core/tests/credential_debug_redaction.rs` pin the behaviour; a
`Debug` impl that hides a secret but also hides the endpoint or the port would
fail those tests, because the output has to stay useful for diagnosis.

## Retention

The default retention is **14 days**. Configure it before launching Rivulet:

```text
RIVULET_LOG_RETENTION_DAYS=30
```

The value is clamped to at least one day. Files older than the retention window
are removed at startup; unrelated `.log` files are never touched.

## Crash markers

A crash or fatal startup failure should be recorded using the delimiters:

```text
===== RIVULET CRASH =====
context: <startup|recording|capture|update|logging|panic>
error: <sanitized error text>
backtrace:
  <frame>
  <frame>
===== END RIVULET CRASH =====
```

The `backtrace:` section is optional and only a panic hook writes it. Each
frame is one indented line; a frame's `at file:line` continuation line belongs
to the frame above it and is kept as its own line, so the block stays plain
text. A block without the section (an older record, or a marker written by a
non-panic failure path) is parsed exactly as before.

Windows packaged builds can also contain early-startup markers:

```text
===== RIVULET PRE-RUST EVENT =====
context: launcher-start
message: starting rivulet-gui.exe
===== END RIVULET PRE-RUST EVENT =====
```

`PRE-RUST EVENT` confirms that the launcher ran. `PRE-RUST DIAGNOSTIC` blocks
indicate that the launcher could not start the GUI or that the GUI exited with
a non-zero status. These blocks cover failures before the GUI's tracing
subscriber is available. Do not include stream keys, passwords, or unredacted
personal paths in any marker.

## Pre-Rust crash capture on Windows

Windows release bundles include a tiny `rivulet.exe` launcher. It starts
`rivulet-gui.exe`, records launcher errors and non-zero exit codes using a
`RIVULET PRE-RUST DIAGNOSTIC` block, and therefore covers failures that happen
before the GUI process can initialize Rust logging. The launcher itself has no
GStreamer or GUI dependencies.

For native Windows crashes, set `RIVULET_ENABLE_CRASH_DUMPS=1` before starting
the launcher. The launcher then opts the current user into Windows Error
Reporting full dumps for `rivulet-gui.exe` and stores them in the user's
`%LOCALAPPDATA%\\Rivulet\\crash-dumps` directory. This is intentionally opt-in
because it changes the user's WER LocalDumps registry settings. Disable it by
removing the variable; existing dumps can be deleted manually after diagnosis.

This cannot catch failures before Windows can execute the launcher itself
(e.g. a corrupt launcher binary, blocked SmartScreen policy, or system-wide
loader failure). In those cases use Event Viewer → Windows Logs → Application
and the Windows Error Reporting entry.

## When the application starts but the log is empty

The launcher writes a pre-Rust event before starting the GUI, and the GUI logger
creates the daily file before GStreamer and egui are initialized. A zero-byte
file in a packaged Windows build therefore means the launcher itself did not
run or could not write to `%LOCALAPPDATA%\\Rivulet\\logs`; inspect Event Viewer
and the Windows Error Reporting entry in that case. Otherwise check:

1. Confirm the current local date in the filename (`rivulet-YYYY-MM-DD.log`).
2. Check the platform-specific directory below and verify that the process has
   write permission.

> **Log level:** the daily log defaults to `info` level, so startup, engine,
> and Discord Rich Presence diagnostics are captured out of the box. To
> increase detail (e.g. `debug`/`trace` for GStreamer or IPC internals), set
> `RUST_LOG` (e.g. `RUST_LOG=debug` or `RUST_LOG=rivulet=debug,info`) before
> starting Rivulet — an explicit value always overrides the default. Note
> that older builds (before this default existed) required `RUST_LOG=info`
> to write *any* Rust events at all; a log file containing only
> `RIVULET PRE-RUST EVENT` blocks indicates such a build.

> **Recording start is observable:** pressing Record opens the save dialog;
> if the dialog is cancelled, `File selection cancelled` is written to the
> daily log at `info` level (on all platforms: Windows, PipeWire portal and
> the Linux fallback). A recording that "never starts" after Record is
> therefore always diagnosable: either the dialog was cancelled (entry
> present) or the capture thread logged `Starting capture thread (...)` —
> with neither entry the Record button was never enabled (no source
> selected).

## Pipeline construction errors

When GStreamer rejects the recording/streaming pipeline, the GUI shows a short
error (`Could not create the recording pipeline: <message>`). The daily log
keeps the full diagnostic:

- the GStreamer error **domain and code** (e.g. a bare `syntax error` from
  `parse_launch` becomes `(GStreamer domain gst-parse-error, code 4)` so the
  exact parser failure is identifiable), and
- the **redacted pipeline description** under the `pipeline` log field.

Pipeline descriptions can embed the RTMP(S) ingest URL *including the stream
key* (`rtmp2sink location="rtmps://host/app/KEY"`). Such values are replaced
with `<redacted stream URL>` before logging, so stream keys never reach the
daily log; the rest of the pipeline stays intact for debugging. A pipeline that
refuses to parse is therefore diagnosable from the log alone without leaking
credentials.

> **A failed pipeline build is reported once, not once per frame.** The pipeline
> is constructed lazily from the first video frame. When construction fails
> (parse failure or the pipeline refusing to enter `Playing`), the engine
> **arms a retry guard** and ends the session: the error is surfaced exactly
> once and subsequent frames stop attempting to rebuild the same broken
> pipeline. Otherwise every frame of an active capture would re-run
> `parse_launch` against the identical string, flooding the daily log with one
> identical `Could not create the recording pipeline: ...` line per frame (a
> 21-line storm in under a second in real logs). The user starts a new session
> explicitly once the configuration is corrected — that explicit start clears
> the guard, so the next frame gets exactly one fresh attempt whose result is
> reported once.

4. If file logging cannot be initialized, startup continues and a
   `RIVULET CRASH` block is written to the intended path when possible; the
   bootstrap error is also sent to stderr.
5. If the file remains empty, collect the Windows Event Viewer entry or a
   debugger/minidump because the failure occurred before Rust tracing could run.

Default locations:

- Windows: `%LOCALAPPDATA%\\Rivulet\\logs\\`
- Linux/macOS: the local user data directory under `Rivulet/logs/`

## Crash reports from the Settings tab

**Settings → Crash report → *Copy crash report and open a prefilled issue***
builds the bug report for you: it reads the daily log of the day each
pending crash happened — a crash from yesterday is reported with
yesterday's lines — or today's log when there is no pending crash, extracts
the `RIVULET CRASH` blocks together with the ~50 log lines before each
one, and then

1. **redacts** the result — every `rtmp(s)`/`rtmpt`/`srt` URL (including an
   SRT passphrase) becomes `<redacted stream URL>`, and your home directory
   plus your user name become `<user>`,
2. **copies** the finished report to the clipboard,
3. **opens** a GitHub issue composer with the title and the body already
   filled in.

**Rivulet transmits nothing.** There is no token, no endpoint and no
background sender — what leaves the machine is only what you paste into the
issue yourself. That is deliberate: a crash log is exactly the data that must
not be uploaded uninvited, and an "automatically file a report" feature would
need a personal access token in the app.

Two details worth knowing:

- **Every redaction is counted and shown** in the report header (`stream URLs
  redacted: 1`, `home paths redacted: 3`). Silent cleaning teaches you that
  the tool already removed everything, so it does not.
- **An empty log is reported as empty.** If today's file contains no crash
  block, the report says so and asks you to describe the problem instead of
  shipping a log dump with no defect in it. A Windows startup failure writes
  `RIVULET PRE-RUST DIAGNOSTIC` instead of `RIVULET CRASH`; those are included
  in the excerpt.

The excerpt is bounded (3 crash blocks, 24 000 characters, oldest lines
dropped first) so a runaway log cannot produce a paste that no issue box
accepts. Paths are replaced segment-aware, so a neighbouring account such as
`/home/thouser2` is not mangled into `<user>2`.

## Crash reports from the menu bar

**Help → Crash reports → *Upload previous crash report*** is the OBS path, and
it exists because of one structural fact: the release profile is
`panic = "abort"`. A panic still runs the hook, but the process is gone the
instant the hook returns — there is no unwinding, no worker thread, and no
time for a network round trip. **An upload at the moment of the crash is
therefore impossible**, so the chain is deliberately split:

1. **The crash writes a record.** A panic hook installed as the first thing
   `main()` does writes `crashes/crash-<timestamp>.txt` — panic site, message,
   timestamp and a backtrace — synchronously, and keeps only the newest five so
   a crash loop cannot fill the disk. The backtrace comes from
   `std::backtrace::Backtrace::force_capture()`, so it does not depend on
   `RUST_BACKTRACE`; it is redacted (home paths, stream URLs) *before* it
   reaches the disk and bounded to 40 frames / 8 kB, and a truncated trace
   ends with `... N more frame(s) omitted`. The records live outside `logs/` so
   the retention pass can never delete an unreported crash.
2. **The next launch offers it.** Rivulet reads that directory at startup. If
   a record is there, *Upload previous crash report* is enabled; otherwise it
   is greyed out and says that the last session was clean.
3. **You click it.** The record is appended to the daily log as a
   `RIVULET CRASH` block, so it travels through the same redaction as
   everything else, and is delivered like the report above.
4. **It is then forgotten.** The records are deleted once they have been
   handed over, so a crash you already dealt with is not offered again.

**What the build does not do.** There is **no** upload destination wired up
in the shipped build: no token, no endpoint, no background sender, and
nothing is ever filed automatically. The `CrashReportSink` trait is the seam a
reviewed transport would plug into later — modelled on the telemetry sink,
unit-tested, and installed by nobody. Until one exists, clicking the menu
item copies the redacted report to the clipboard and opens a prefilled issue,
and the status line says exactly that rather than implying an upload.

When a sink *is* wired, its URL is what you get, and it is **copied** rather
than opened, so you keep the window you are reading. A sink that fails falls
back to the manual path with a status that says the upload failed, instead of
leaving you with nothing.

Records carry only what the panic itself stated, plus the stack it unwound
through. A payload that is neither a string nor a `Debug` primitive becomes the
fixed marker `non-string panic payload`, because formatting an arbitrary type
would dump its fields — application state — into a file that is meant to be
shareable. The backtrace is the same kind of text: it is redacted at capture
time, and a frame that only names a module and a `file:line` is exactly what a
reader needs to reproduce the crash.

## Deferred crash-report upload

The menu item above is the manual path. The **deferred** path is what the
queue exists for: the next launch offers the already-redacted report, asks
once, and sends it in the background — on a later launch if it fails, never
twice for the same crash.

The envelope, the queue, the consent dialog, the retry policy and the sender
are unit-tested (`rivulet-core/src/crash_upload.rs`,
`rivulet-core/src/crash_upload_http.rs`, `rivulet-gui/src/app/crash_upload.rs`).
**The sender is compiled in or absent**: `RIVULET_CRASH_UPLOAD_URL` at build
time decides, and the shipped build leaves it unset, so no dialog is offered
and nothing leaves the machine — the same split as telemetry (see
[`telemetry.md`](telemetry.md)). A build that has one sends nothing until a
consent dialog said yes, and then one report at a time.

Why the decision cannot happen at the crash itself: the release profile is
`panic = "abort"`, so the hook writes the record and the process is gone. The
decision, the queue and every attempt therefore belong to the *next* launch.

### Consent, per report

When a build has a transport installed, the launch that finds records
offers one dialog per report, one at a time: the title "Crash report from
the previous session", the exact body a sender would receive (the same
string the manual path copies), its size, the counts of replaced stream
URLs and home paths, and `Keep local` / `Upload` / `Don't ask again`.
There is no `Always`: a permanent yes given
before the first report was ever delivered is a decision on a promise, and
the per-id decision already makes asking cheap — the same crash is never
asked twice. `Don't ask again` drops every queued report body immediately; a
single `Keep local` drops that report and remembers its id. Without a
transport there is no dialog at all: asking for permission to send something
that cannot be sent is worse than silence.

### The queue file

`crashes/upload-state.json`, next to the records and **not** in the eframe
settings blob (that blob is written at shutdown, and a crash never gets
there): `version: 1`, the consent, the queued entries, the ledger of
delivered reports (id, title, URL, delivery time), the declined ids and the
ids of reports that expired unsent. It
is written atomically (temp file, `sync_all`, rename). A missing file is an
empty queue; an unknown version or
a file that does not parse loads empty and uploads nothing — a report body is
never deleted because a parser failed, and the unreadable file is renamed
aside as `upload-state.json.corrupt-<ts>`. The file carries the same redacted
body a sender would receive, never a raw record, a log path or a token. A
rejected report drops its queued body and remembers its id, so the same
crash is not offered again; its crash record stays, so the manual path
still has it, and the service's reason is shown in Settings → Crash
report until the next refusal, never written to disk.

A queued report also **expires**: thirty days after the crash, not after the
launch that offered it, the queued body and its slot go, whether or not a
decision was made. The id is remembered as expired rather than declined, so a
crash record that outlives the queue cannot offer the same report again, the
record itself stays for the manual path, and **Settings → Crash report** can
say the report expired unsent instead of implying a decision that never
happened. The envelope's `created_unix` is the record's `timestamp_unix`,
so an old crash is reported — and expires — as old, not as new.

### One id per defect

The id is `sha256(len(title) ‖ title ‖ len(body) ‖ body ‖ len(version) ‖
version)` in lowercase hex, computed over the **redacted** text, so the same
panic on two launches collapses and a different panic does not; the version
is included, so a crash that survives a build is reported again for the new
build. The upload is `PUT reports/{id}` — `201` the first time, `200` with
the same URL when the service already has it — so a retry after a lost
response cannot duplicate a report. The id is never recomputed per attempt:
it is the idempotency key, and the text comes from the log of the crash's
own day, so the same record rebuilds the same id on the next launch.
Three scopes keep a crash from being offered twice: in the queue (one entry
per id), across launches (a ledger of the
last 32 delivered reports) and within a launch (at most three attempts,
one in flight). A click on **Try now** in a waiting row buys one attempt
past that cap; the in-flight rule still holds.

### Retry, without a held thread

Offline, timeouts, `408`, `425`, `429` and `5xx` are transient; a redirect,
`400`, `413`, `415`, `422` and other `4xx` are permanent for that id and end
its retries with the report kept locally. The schedule is 30 s, 2 min and
8 min (no jitter, clamped to 15 min) and is persisted as an absolute
`next_attempt_at`, so a failed attempt costs one launch a failed request,
not a held process. A `Retry-After` overrides the step within that clamp,
and a `next_attempt_at` more than a day in the future is treated as now. One
attempt runs on a worker thread at a time, with a 60 s deadline: a sender
that never returns is recorded as a retry, so the backoff grows and its
late answer is dropped. The sender itself gives up after 30 s, so the
deadline is the safety net for a transport that ignores its own clock, not
the normal path. A panic inside the sender is caught and mapped to a retry.
Success writes the ledger entry, deletes the
queued body, and deletes the crash records whose envelope reached that
ledger, so the menu item stops offering them. A record whose report never
entered the queue — declined, dropped by `Don't ask again`, or refused by
the queue cap — is kept: it is the only copy of that crash left, and the
menu keeps offering it.

### The delivered reports, after a restart

The returned URL is a capability link, so it has to outlive the launch that
delivered it. The ledger keeps it next to the report's id, title and
delivery time, and **Settings → Crash report** lists the ledger newest
first: the delivery time (UTC) and the redacted report title per row, the
host of the URL for an entry written before the title was stored, and
`Copy link` / `Open report` per row for a stored `https://` link — a row
whose URL is anything else (a local path, another scheme) shows its title
and time but cannot copy or open it. The URL itself is the row's tooltip,
because it does not fit the column. The list is not gated on a transport:
a link that was already delivered stays valid in a build that can no longer
send.

Above the delivered links the section lists the reports still waiting —
their title and the next attempt in UTC with the attempt count, or why no
attempt starts: the decision is missing, an attempt is running, the
launch's three attempts are spent (the next start tries again, or **Try
now** in the row), or the attempt starts in the next frame — and the last
refusal of the service.
Without those rows a report that keeps failing would be invisible: only
successes would appear, and the first real failure would look like
nothing happened.

### What the sender does

The sender is `rivulet-core/src/crash_upload_http.rs`. One attempt is a single
`PUT {endpoint}/reports/{id}` carrying the JSON envelope with
`content-type: application/json`, and one 30 s budget for the whole attempt.
Redirects are **not** followed: a `3xx` is a refusal, because following one
would re-send a report to a host nobody reviewed. A `2xx` is a delivery — the `Location` header is the capability link
when it is an absolute `https://` URL, and the request URL otherwise.
`408`, `425`, `429` and `5xx` are retries, with `Retry-After` in seconds where
the service sent a number; everything else, `400`, `409`, `413` included, is a
permanent refusal whose reason is the status alone — an error body is not shown
and nothing a service says is written to disk.

### What the collector has to provide

The endpoint is compiled in (`option_env!("RIVULET_CRASH_UPLOAD_URL")`), not a
setting or a CLI flag: a user-typed endpoint is one that can point at a host
nobody reviewed, carrying a report that names their home directory. A build
without the variable is inert: it compiles no sender, offers no dialog and
cannot upload anything. The collector behind it must:

- accept `PUT reports/{id}` for a 64-hex id and reject anything else with
  `400` before storing; the body is the JSON envelope, capped at 256 KiB
  (`413` above), with exactly its eight fields,
- answer `201` with a `Location` on the first store and `200` with the same
  URL for the same bytes (`409` for different bytes under the same id),
- rate-limit with `429` and `Retry-After`, and answer `503` with
  `Retry-After` when overloaded,
- store one object per id, with no listing endpoint, no index and no public
  page; the URL is a capability link, not a counter,
- keep the object for **90 days** by a lifecycle rule, use the request's IP
  only for rate limiting and never in the object, and serve TLS only.

A build without the variable — the shipped default — cannot trigger an upload
at all: the menu item copies the report to the clipboard and opens the issue
form, exactly as before. A build with one uploads only what a consent dialog
approved, one report at a time, and never on its own.

## Reporting a problem manually

The button is a shortcut, not a requirement — everything below works with a
plain text editor, and stays the fallback if you prefer not to open a
browser.

1. Note the Rivulet version and operating system.
2. Reproduce the issue once, if safe.
3. Copy the daily log covering the failure.
4. Include the complete crash block and the preceding ~50 lines.
5. On Windows, include the matching `.dmp` file when crash dumps were enabled.
6. Remove secrets, usernames, and private file paths before sharing.

Production diagnostics use `tracing` rather than direct `println!`/`eprintln!`
output, so levels, fields, and daily file routing remain consistent. The only
remaining direct stderr output is the deliberate bootstrap fallback when the
logging subscriber itself cannot be initialized, plus test-only dependency
messages.

The logging module has unit tests for date-based paths, retention filtering,
and crash-marker format. The dependency-free launcher has tests for its
pre-Rust marker format and date handling.
