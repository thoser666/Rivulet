# GitHub Security Controls

Rivulet uses GitHub-native security controls plus repository-owned CI checks. The
controls are intentionally layered: repository settings prevent credential leaks,
while workflows scan source and dependency changes.

Public security reports are handled through [`SECURITY.md`](../SECURITY.md):
support scope, the responsible-disclosure procedure, the private advisory
channel, and the coordination timeline live there. This document records the
enabled controls and the operational incident-response runbook.

## Enabled Repository Features

The following settings are enabled for `thoser666/Rivulet`:

- **Secret Scanning** detects credentials in the repository and its history.
- **Push Protection** blocks supported secrets before they are pushed.
- **Dependabot Security Updates** is enabled for vulnerable dependency updates.
- **Renovate** is configured for grouped Cargo version updates and its dependency dashboard;
  Dependabot remains responsible for GitHub Actions SHA pins only.

Secret Scanning and Push Protection are repository settings, not workflow files.
They must therefore be checked through the GitHub UI or API after repository
migration, fork creation, or permission changes:

```bash
gh api repos/thoser666/rivulet \
  --jq '.security_and_analysis | {
    secret_scanning: .secret_scanning.status,
    push_protection: .secret_scanning_push_protection.status,
    dependabot_updates: .dependabot_security_updates.status
  }'
```

Expected output:

```json
{"secret_scanning":"enabled","push_protection":"enabled","dependabot_updates":"enabled"}
```

The API command reports configuration state only. It does not expose secret
values. A token with repository administration permission is required to change
these settings.

## CI Checks

`.github/workflows/security.yml` runs:

- **CodeQL** for Rust on pushes to `develop`, pull requests, weekly scheduled
  scans, and manual dispatch. SARIF results are uploaded to GitHub Code
  Scanning.
- **Dependency Review** on pull requests. The check fails for high-severity or
  critical dependency advisories and posts a summary to the pull request.
- **OpenSSF Scorecard** on pushes to `develop`, pull requests, weekly scheduled
  scans, and manual dispatch. The workflow downloads the pinned Scorecard CLI
  release, verifies the tarball against the SHA-256 published with that release,
  and runs it with the checked-in `.github/scorecard-policy.yml` and
  `--show-details`, so alerts keep pointing at the offending workflow line; it
  stores the SARIF artifact for 14 days and uploads a separate
  `openssf-scorecard` category to GitHub Code Scanning. The required job runs no
  Docker image and requests no `id-token: write`, so neither a container-registry
  outage nor a missing OIDC grant can redden the check before the scan starts.
  Version and checksum are the only pins Dependabot cannot bump, because it only
  updates `uses:` references — take a new release and its
  `scorecard_checksums.txt` line together. Its required check is named `OpenSSF
  Scorecard`.
- **OpenSSF Scorecard (publish)** is a separate, **not required** job in the same
  workflow. Only `ossf/scorecard-action` can publish: it signs the JSON results
  with the workflow's OIDC token, the CLI has no publish mode, and the Scorecard
  API only accepts a job with no `run:` steps, no job-level env and no containers.
  That job therefore keeps the action pinned, requests `id-token: write`, and runs
  only on the weekly schedule: the action supports `push` and `schedule` on the
  default branch, and because the API keeps one record per project (last write
  wins) a publish on every `develop` push would only overwrite it while
  re-pulling the image. If the action's image breaks, the badge and API data go
  stale for at most a week; the required check is unaffected. To refresh them
  before the next scheduled run, see
  [Publishing a Scorecard result on demand](#publishing-a-scorecard-result-on-demand).
- **Cargo Audit** checks the committed lockfile against the RustSec Advisory
  Database and fails on vulnerabilities; informational warnings remain visible
  in the step summary.
- **Cargo Deny** enforces the checked-in `deny.toml` policy for advisories, bans,
  licenses, and dependency sources.
- **Security** is an aggregate required check. It requires CodeQL, Cargo Audit,
  and Cargo Deny to succeed and accepts the Dependency Review job as either
  successful or skipped when the event is not a pull request.

Dependency update ownership is deliberately split: Renovate manages Cargo
updates, while Dependabot manages GitHub Actions SHA pins. This prevents duplicate
PRs and keeps action-pin review separate from Rust dependency upgrades.

Every third-party action in the security workflows is pinned to a full commit
SHA. The pins are listed in [`ci-action-pins.md`](ci-action-pins.md) and enforced
by `rivulet-core/tests/ci_pinning.rs`. The nightly checker resolves each
pinned ref with `git ls-remote`; each request has a 30-second timeout so a
GitHub/network outage cannot hang the workflow indefinitely. It reports a
newer major separately from same-major staleness.

### Publishing a Scorecard result on demand

`OpenSSF Scorecard (publish)` fires on the weekly schedule only (Mondays 04:17
UTC, `cron: "17 4 * * 1"`). A pull request, a `develop` push and a manual
dispatch all run the required scan without publishing, because the job's `if:` is
the schedule guard. The OpenSSF API keeps one record per project (last write
wins), so refreshing the badge and that record before the next scheduled run
means widening the guard for one merge:

1. In a pull request against `develop`, extend the `publish` job's guard so a
   `develop` push qualifies:

   ```yaml
   if: (github.event_name == 'schedule' || github.event_name == 'push') && github.ref == 'refs/heads/develop'
   ```

   The same pull request has to relax the matching assertion in
   `scorecard_workflow_runs_the_pinned_cli_without_a_docker_image`
   (`rivulet-core/tests/ci_pinning.rs`), which rejects `'push'` in that line by
   design. Without both edits the pinning gate stays red.

2. Merge. The push to `develop` runs the whole workflow, and `OpenSSF Scorecard
   (publish)` publishes the signed result.

3. Confirm the publication: `gh run list --workflow=scorecard.yml --limit 3`
   then `gh run view <run-id> --log`; the action logs whether the API accepted
   the result. The record itself is
   `https://api.securityscorecards.dev/projects/github.com/thoser666/Rivulet`,
   the payload the badge reads.

4. Revert both edits in a follow-up pull request. That revert publishes once
   more — the same record with a newer timestamp — which is harmless.

While the widened guard is on `develop`, every merge publishes and re-pulls the
action's image, so keep that window short. `'push'` is preferred over
`'workflow_dispatch'`, which the action still documents as experimental. If a
scheduled run already exists, re-running all of its jobs keeps the original
`schedule` event and `develop` ref, so the guard still matches — check the job
list afterwards, and fall back to the widening above when the job stayed
skipped.

### Code scanning alert management

GitHub Code Scanning (CodeQL + Scorecard SARIF) reports alerts under
`Security → Code scanning`. The policy for new alerts: fix them on `develop`
through a pull request, and pin the fix in `rivulet-core/tests/ci_pinning.rs`
so the pattern cannot regress. Dismiss only when the alert is not a real
vulnerability, using one of the canonical GitHub reasons.

Current state:

- **Workflow hardening (#79/#80, `DangerousWorkflowID` / "untrusted code
  checkout"):** `.github/workflows/release.yml` previously checked out
  `github.event.workflow_run.head_sha` in a `workflow_run`-triggered
  workflow with `contents: write`. A fork whose PR source branch is named
  `develop` would pass the `branches: [develop]` filter, and the release job
  would then execute fork code with the repository token and secrets (pwn
  request). Both release jobs now check out the protected default branch by
  default instead, and gate on the triggering run's repository ownership
  (`head_repository.full_name == github.repository`). Pinned by the ci_pinning
  guard `code_scanning_alerts_are_resolved_and_pinned`.
- **Test fixtures (#70–#78, `rust/hard-coded-cryptographic-value`):** all nine
  alerts point at deterministic OBS auth handshake test vectors (scripted
  password/salt/challenge pairs feeding `compute_secret`/`compute_auth_response`
  in `rivulet-obs-websocket`). They are confined to `#[cfg(test)]` modules and
  integration tests and are dismissed with the canonical `used in tests`
  reason so the dismissed state stays auditable. The vectors are not
  credentials and are never installed as secrets.
- **Alert #85 (`TokenPermissionsID`, high, dismissed as *won't fix*):**
  the finding comes from the **OpenSSF Scorecard** `Token-Permissions` check,
  not from CodeQL. `.github/workflows/weekly-promotion.yml` declares
  `permissions: contents: write` at the top level while only its `promote` job
  pushes a tag; `prepare-winget`, `prepare-chocolatey` and `prepare-aur` only
  read the repository. Narrowing the write scope to the job was tried and
  **rejected**: Scorecard's `Token-Permissions` rule reports *every*
  `contents: write`, at the job level just as much as at the top level, so
  moving the scope does not clear the alert — it only moves it (see
  `checks/evaluation/permissions.go`: top-level write drives the score to 0,
  job-level write is logged as a warning but still emits a SARIF result at
  `level: error`). The experiment produced two new high alerts
  (`dependabot-auto-merge.yml` and `weekly-promotion.yml`) and failed the
  `Scorecard` code-scanning check, which blocked the merge.
  `.github/workflows/dependabot-auto-merge.yml` carries the same pattern
  (Alert #56 on `develop`, Alert #100 on PR #507, and Alert #101 on `develop`
  after PR #507 merged).
  This is accepted deliberately: the `promote` job genuinely has to move the
  `weekly-latest` tag, so no narrower correct configuration exists, and
  Scorecard's heuristic cannot tell a needed write from an unneeded one.
- **Alert #100 (`TokenPermissionsID`, high, dismissed as *won't fix*):**
  the same Scorecard finding on PR #507 for the rewritten
  `.github/workflows/dependabot-auto-merge.yml`. `gh pr merge --auto` needs
  both `contents: write` and `pull-requests: write`; removing either would
  break auto-merge, and moving them to the job level still triggers
  `Token-Permissions` (#85). The workflow is firewalled to same-repository
  `dependabot/` branches after a successful `CI` run, verifies the PR author
  is `dependabot[bot]`, targets `develop` and still points at the CI-tested
  head commit, never checks out PR code, and the `develop` ruleset remains the
  final merge gate. The dismissal applies to the PR ref; the accepted pattern
  on `develop` is Alert #56 (grandfathered before the register).
  **Revisit when:** the workflow can enable auto-merge without
  `contents: write`/`pull-requests: write`, stops being limited to Dependabot
  PRs, or starts checking out PR code.
- **Alert #101 (`TokenPermissionsID`, high, dismissed as *won't fix*):**
  the same Scorecard `Token-Permissions` finding on `develop` for
  `.github/workflows/dependabot-auto-merge.yml` after PR #507 merged. The root
  fix was already tried and rejected for #85: narrowing the scopes to the job
  level still emits the finding, and `gh pr merge --auto` needs both
  `contents: write` and `pull-requests: write`. The workflow keeps the #100
  firewall: it runs only after a successful `CI` run for same-repository
  `dependabot/` PRs, verifies the PR author is `dependabot[bot]`, targets
  `develop` at the CI-tested head commit, never checks out PR code, and the
  `develop` ruleset remains the final merge gate. Registered below with
  machine checks so the dismissal is re-triaged if the write scopes disappear,
  the Dependabot-only gate is removed, or a checkout step appears.
  **Revisit when:** the workflow can enable auto-merge without
  `contents: write`/`pull-requests: write`, stops being limited to Dependabot
  PRs, or starts checking out PR code.
- **Alert #92 (`TokenPermissionsID`, high, fixed):** Scorecard scored
  `.github/workflows/scorecard.yml` 0 for a top-level `security-events: write`
  on 2026-10-30 and the blocking triage step failed the `Security` check on
  `develop`. Unlike #85 this one was **redundancy, not a requirement**: the
  `scorecard` job already declared the scopes it needed (`security-events: write`
  for the SARIF upload and, at the time, `id-token: write` for
  `publish_results`), and job-level permissions replace the
  workflow default rather than add to it, so the top-level copies granted
  nothing. They are gone; the workflow default is `contents: read` and every
  write scope lives on the job that needs it. This also supersedes the reason
  recorded for the earlier dismissal (#62): the upload is satisfied by the job
  scope, not by a workflow-level grant. Pinned by
  `scorecard_workflow_runs_the_pinned_cli_without_a_docker_image`, which fails if
  a workflow-level write scope comes back, if the job loses
  `security-events: write`, or if the job starts requesting `id-token: write`
  again.
- **Alert #93 (`rust/cleartext-logging`, high, dismissed as *false
  positive*):** CodeQL reports `self.chat_accounts` on its way to a log sink
  and pins the instance to the remove-account confirmation in
  `rivulet-gui/src/app.rs`. The roster cannot carry a secret: `ChatAccount` is
  `platform` + `channel` only, the OAuth/session tokens live in the OS
  credential vault (`ChatTokenStore`) and are read there at connect time, and
  every chat log line in the tree is a static string (`MultiChat` documents
  why). The first attempt was a root fix, not a dismissal: the roster
  round-trip test still had a leftover `eprintln!` of the persisted state from
  September - exactly the pattern the rule describes - so it was removed
  (#375) and `chat_dock_surfaces_are_pinned` now fails if a `DEBUG` print of
  app state returns. The alert survived that analysis and came back unchanged
  at the same line, so what is left is CodeQL's modelling of the account list,
  not a reachable leak. The canonical reason is `false positive`. The type that
  *does* carry the secret - `ChatConfig`, with the token and the YouTube API
  key - now implements `Debug` by hand and renders both as `<redacted>`, as do
  `TwitchChatConfig` and `KickChatConfig`, so a future debug line cannot
  reopen the same finding through the config path;
  `rivulet-core/tests/chat_secret_redaction.rs` pins all three.
  **Revisit when:** a token-bearing type reaches the roster, or a chat-derived
  value is interpolated into a log line - then the finding is real and has to
  be fixed, not re-dismissed.

#### Alert triage gate

Up to now the only enforcement of this policy lived in a human reading the
  `Security` tab: the ci_pinning guard
  `code_scanning_alerts_are_resolved_and_pinned` is purely static and never
  talks to the alerts API, so a new finding could sit open on `develop` while
  CI stayed green — exactly how #85 survived.

  `scripts/check-code-scanning-alerts.py` closes that gap. It reads the open
  alerts through `gh api`, applies an `ALLOWED_OPEN_ALERTS` allow-list that is
  empty by default, and can be limited to the alerts at or above a severity
  threshold (`--fail-on`). Without allow-list entries every open alert fails
  the gate, so a dismissal has to be a deliberate edit plus a written reason in
  this file. The `security_gate` job in `.github/workflows/security.yml`
  runs it with `security-events: read` and `--comment`; the report is posted
  as a job summary and written as a pull-request comment. On pull requests the
  step is advisory (`continue-on-error`), because a pull request cannot resolve
  the repository's alert list; on `push` to `develop` and on `schedule` it is
  blocking. `python3 scripts/check-code-scanning-alerts.py --self-test` runs as
  part of the pre-push hook.

  Note that dismissing an alert on GitHub also removes it from the gate's
  input: the script only sees *open* alerts. A dismissal therefore has to be
  justified in this section, not just clicked in the UI.

#### Dismissing an alert (checklist)

A dismissal is the exception, never the first move - and clicking the button is
not the record; the written reason is. Work through these steps in order, and
stop at the first one that turns the alert into a real finding:

1. **Try the root fix first.** The alert names a line, so look at what actually
   reaches it. #93 is the cautionary case in both directions: a leftover debug
   print of app state really was in the tree and had to go (#375), but removing
   it did not clear the finding, because the flagged sink was the token-free
   roster.
2. **Follow the data, not the message.** Ask which type carries the secret and
   where it lives: a value that is token-free by construction (like
   `ChatAccount`) cannot leak one, however the line is read.
3. **Check whether the finding is reachable.** Deterministic test vectors, a
   `#[cfg(test)]`-only path or a helper without a caller are not a
   vulnerability; a token that is written to a log, a panic message or an error
   chain is, even if nothing logs it today.
4. **Use a canonical GitHub reason** - `false positive`, `used in tests` or
   `won't fix`. The free-text note is capped at 280 characters, so the full
   argument goes here, not into the note.
5. **Record the evidence in this file** under `Current state`: what you changed,
   why the alert survived the fix attempt, and what would make it real.
6. **Write a `Revisit when:` condition.** An alert dismissed for a reason that
   expires silently is a dismissal nobody can audit. If the condition can no
   longer be expressed, the dismissal is wrong.

`security_docs_pin_the_dismissal_checklist` fails if this checklist, the three
canonical reasons or the `Revisit when` rule disappear from this section.

### Dismissed alert register

`check-code-scanning-alerts.py` fails on **open** alerts only, which is exactly
why a dismissal needs its own record: from the moment the button is clicked,
nothing looks at that finding again. This table is that record, and
`scripts/check-dismissed-alerts.py` enforces it - it runs in the Security
workflow (weekly, after every push to `develop`, and non-blocking on pull
requests for the same reason the open-alert gate is):

- a dismissed alert without a row here fails, unless it predates the register,
- a row whose alert is no longer dismissed (fixed or re-opened) fails, because
  the register has to shrink when its reason disappears,
- a row whose documented reason disagrees with the dismissal GitHub recorded
  fails, and
- a row whose machine check is true again fails: the condition under which the
  alert must be re-triaged has returned.

Dismissals made **before 2026-11-03** are grandfathered: they were dismissed
before there was a place to write a revisit condition down, and demanding a row
for each of them would fail the gate on day one for reasons nobody can still
reconstruct. The checker counts them (`grandfathered` in `--json`) instead of
failing. Every dismissal from that date on needs a row - a new alert dismissed
with a free-text note alone is exactly what this register exists to prevent.

| Alert | Rule | Reason | Revisit when | Machine check |
| --- | --- | --- | --- | --- |
| #93 | `rust/cleartext-logging` | `false positive` | a credential-bearing config derives `Debug` again, or a new secret field is added to one without redaction | `derive-debug:rivulet-core/src/chat.rs:ChatConfig; derive-debug:rivulet-core/src/twitch_chat.rs:TwitchChatConfig; derive-debug:rivulet-core/src/kick_chat.rs:KickChatConfig; derive-debug:rivulet-core/src/stream.rs:StreamSettings; derive-debug:rivulet-core/src/stream.rs:WhipSettings; derive-debug:rivulet-core/src/stream_info.rs:InfoCredentials; derive-debug:rivulet-core/src/alerts_webhook.rs:AlertsReceiverConfig` |
| #101 | `TokenPermissionsID` | `won't fix` | the workflow can enable auto-merge without `contents: write`/`pull-requests: write`, stops being limited to Dependabot PRs, or starts checking out PR code | `text-missing:.github/workflows/dependabot-auto-merge.yml:contents: write; text-missing:.github/workflows/dependabot-auto-merge.yml:pull-requests: write; text-missing:.github/workflows/dependabot-auto-merge.yml:startsWith(github.event.workflow_run.head_branch, 'dependabot/'); text-missing:.github/workflows/dependabot-auto-merge.yml:dependabot[bot]; text-present:.github/workflows/dependabot-auto-merge.yml:actions/checkout; text-present:.github/workflows/dependabot-auto-merge.yml:git checkout` |

The machine check is a deliberately small DSL - a register nobody can evaluate
mechanically is prose with a table around it. Cells separate several checks with
`;`, and a check is true when the revisit condition has returned. The kinds are
`derive-debug:<path>:<Type>` (`<Type>` in `<path>` carries
`#[derive(.., Debug, ..)]` again), `text-missing:<path>:<text>` (`<text>` is
absent from `<path>`) and `text-present:<path>:<text>` (`<text>` is present in
`<path>`). Add a kind only together with its parser and a `--self-test` case in
the checker.

Run it locally:

```bash
python3 scripts/check-dismissed-alerts.py --self-test   # offline logic test
python3 scripts/check-dismissed-alerts.py               # needs gh + security-events:read
```

### Dependabot alert management

GitHub Dependabot reports vulnerable dependencies under
`Security → Dependabot alerts`. The policy matches code scanning: upgrade the
dependency on `develop` through a pull request and pin the fix in
`rivulet-core/tests/ci_pinning.rs`. Dismiss only when the alert does not
describe a reachable vulnerability, using one of the canonical GitHub reasons
and recording the evidence here.

Current state:

- **Alert #3 (`glib` unsoundness, `RUSTSEC-2024-0429` /
  `GHSA-wrw7-89jp-8q8g`, medium):** `glib::VariantStrIter`'s `Iterator` /
  `DoubleEndedIterator` impls (`next`, `last`, `nth`, `next_back`,
  `nth_back`) handed an out-parameter to C through `&` instead of `&mut`.
  Recent compilers discard that unsound write under optimization, so every
  call then violates the `CStr::from_ptr` safety contract and crashes. Fixed
  in `glib >= 0.20.0`. RustSec classifies the advisory as `INFO`, which is why
  the `Cargo Audit` and `Cargo Deny` gates stay green with an empty ignore
  list in `deny.toml`.

  The lockfile does resolve a vulnerable `glib 0.18.5` next to the patched
  `glib 0.22.8` (which comes in through `gstreamer 0.25`), but the crate is
  unreachable on every supported target:

  - `rivulet-browser` keeps `wry = "0.57"` behind
    `[target.'cfg(windows)'.dependencies]`, so the Linux and macOS builds never
    resolve the wry tree at all — `cargo tree -i glib@0.18.5 --target
    x86_64-unknown-linux-gnu` prints nothing. On Windows, wry renders through
    WebView2 and its gtk-rs dependencies are Linux-only, so `gtk 0.18` and
    `webkit2gtk 2.0` are never compiled either.

  - There is also no upgrade to pull in: `wry 0.57.0` is the newest release on
    crates.io and still pins the gtk-rs 0.18 core. The lockfile entry can only
    disappear when upstream wry moves to the `glib >= 0.20` core (or if the
    browser backend is dropped).

  Dismissed with the canonical `not_used` reason. Revisit when either of those
  happens: the `dependabot_unreachable_glib_advisory_is_documented_and_pinned`
  guard fails as soon as wry is no longer Windows-gated, which is precisely
  when this entry has to be re-evaluated.

### Cargo dependency policy

The lockfile is checked for yanked crates in CI. When RustSec reports a yanked
transitive dependency, update the affected package explicitly (for example
`cargo update -p chacha20`) and commit the resulting lockfile and checksum
change. Do not silence the advisory or pin back to the yanked release.


`deny.toml` is the reviewed policy for dependency hygiene:

- RustSec advisories and yanked releases fail the gate.
- The fixed releases for the advisories detected on previous CI runs are
  `anyhow >= 1.0.103` (`RUSTSEC-2026-0190`), `bytes >= 1.11.1`
  (`RUSTSEC-2026-0007`), `cookie >= 0.18.3` (`RUSTSEC-2026-0594`),
  `crossbeam-epoch >= 0.9.20` (`RUSTSEC-2026-0204`),
  `url >= 2.5.9` (`RUSTSEC-2026-0592`), and `wasmtime`/`wasmtime-wasi` >=
  48.0.5 (`RUSTSEC-2026-0321` through `RUSTSEC-2026-0327`). `cookie` reaches
  the tree only through `wry`'s browser backend, and the advisory needs a
  `fork()` followed by private (encrypted) cookies on the forking thread —
  Rivulet does neither and never forks on Windows at all — but 0.18.3 takes
  its nonces from the OS generator, so the patch is taken instead of an
  ignore entry. `url` 2.5.8 was
  reached twice: through `wasmtime-wasi` 49.0.7 on the plugin-sandbox path and
  through `webbrowser` → `egui-winit` in the GUI, and the advisory is a stack
  overflow in `Url::origin()` while parsing nested `blob:` URLs, published on
  2026-11-20. `RUSTSEC-2026-0321`
  is the one that matters here: a WASI preview 0 `poll_oneoff` that
  circumvents fuel consumption defeats the per-call fuel budget the plugin
  sandbox relies on. These minimums are regression-tested against the
  committed lockfile; those advisories are not silenced with an ignore entry.
- The policy carries **no ignore entries**. One narrow entry
  (`RUSTSEC-2026-0724`) was used while the lockfile still resolved `zbus
  5.19.0`; it was removed with the 2026-12-31 update below. History is still
  worth recording here,
  because an entry may be proposed again: on 2026-11-17 RustSec
  published `RUSTSEC-2026-0543`, which marks `chrono` unmaintained with "No safe
  upgrade is available". `chrono` was then a direct dependency of `rivulet-core`
  and `rivulet-gui`, so `unmaintained = "workspace"` failed `Cargo Deny` — and
  with it the required `Security` check — with no upgrade to take. Both crates
  now take their wall-clock timestamps from `time` (already resolved
  transitively), so `chrono` left the dependency graph, the advisory has nothing
  left to match, and the ignore entry was removed with it: a new advisory of
  that kind fails the gate again.
- On 2026-10-29 the RustSec database published four more `wasmtime` advisories:
  `RUSTSEC-2026-0422` (a missing `i31`/`nullref` argument type check that can
  panic), `RUSTSEC-2026-0423` (cross-engine type confusion with host-created
  struct types that carry supertypes), `RUSTSEC-2026-0424` (unchecked memory
  use when transferring borrowed resources between components) and, in
  `wasmtime-wasi`, `RUSTSEC-2026-0420` (a wasip3 UDP `send` can deliver a
  datagram to an address that is only allowed for receiving). All four describe
  `wasmtime`/`wasmtime-wasi` 49.0.4, the version the lockfile carried, so
  `Cargo Audit` failed the required `Security` check on every commit from
  2026-10-30 onwards. The patched bands are `49.0.5` and `50.0.1`; the
  workspace now resolves `49.0.5`, which keeps the change a patch update inside
  the existing `49.0` requirement — no plugin ABI change, and the feature set
  above (still no `cache`) is untouched. `fuzz/Cargo.lock` and the Flatpak
  offline crate pin (`packaging/flatpak/cargo/cargo-sources.json`, regenerated
  with `packaging/flatpak/generate-cargo-sources.sh`) were updated in the same
  change. The requirement is a caret range, so later `49.x` patches resolve
  automatically; no ignore entry was added.
  `wasmtime_stays_on_a_patched_release_for_the_2026_advisories` regression-tests
  both lockfiles against those bands. It encodes the bands instead of a single
  minimum, because `50.0.0` sits above the 49.x patch line and is still
  vulnerable. The bands moved again with the 2026-11 advisories below.
- On 2026-11-19 the RustSec database published eight `wasmtime` advisories
  (`RUSTSEC-2026-0566` through `RUSTSEC-2026-0573`) and a ninth on 2026-11-20
  (`RUSTSEC-2026-0587`), all matching 49.0.5, the release the lockfile then
  carried. `-0587` is the one that matters most here: it is a WASI filesystem
  sandbox escape on Windows through a drive-prefixed path component, i.e. a
  path out of the plugin sandbox on the platform most users run. The others are
  denial-of-service and panic bugs in the runtime and the WASI host: unbounded
  host memory growth through empty writes to `AsyncWriteStream` (`-0566`) and
  to `wasmtime-wasi-http` bodies over HTTP/2 (`-0571`), a stale GC heap base
  pointer that lets a guest abort the host (`-0568`), a GC heap reservation
  that is not a page-size multiple aborting the process (`-0573`), aborts in
  builds without the `threads` (`-0567`) or `gc` (`-0570`) feature, a panic in
  `Caller::get_module_export` (`-0569`) and a panic when a component cancels a
  stream or future copy on the wrong end (`-0572`). The patched bands are
  `49.0.6` / `50.0.2` for the eight and `49.0.7` / `50.0.3` for `-0587`, so the
  workspace resolves `49.0.7` and the requirement in `Cargo.toml` is raised
  from `49.0` to `49.0.7`: a lockfile refresh can no longer fall back below a
  patched release. The feature set is unchanged (wasmtime 49's defaults without
  `cache`, see below), so `wasmtime-internal-cache` and the zstd family stay
  out. `Cargo.lock`, `fuzz/Cargo.lock` and the Flatpak offline crate pin
  (`packaging/flatpak/cargo/cargo-sources.json`, regenerated with
  `packaging/flatpak/generate-cargo-sources.sh`) move together; `cargo audit`
  reports no vulnerabilities and no ignore entry was added.
- On 2026-12-04/05 the RustSec database published fourteen `wasmtime`
  advisories (`RUSTSEC-2026-0633` through `-0643`, `-0646` through `-0648`) and
  three `serde_json` advisories (`-0649`, `-0650`, `-0659`), all against the
  versions the lockfile carried (`wasmtime` 49.0.7, `serde_json` 1.0.151). The
  Wasmtime set covers memory corruption when a component instantiates a
  non-exported module, Cranelift spillslot and jump-offset overflows, fuel
  amplification through LICM, Spectre guards missing on bulk memory, and a
  `table.grow` call-hook null dereference. The patched bands are
  `>= 50.0.4, < 51.0.0` and `>= 51.0.1`; the 49 line was left without a patch,
  so the workspace moved to `wasmtime`/`wasmtime-wasi` 51.0.1 and `serde_json`
  1.0.157. `51.0.0` is still vulnerable, which is why the pinning guard encodes
  the bands instead of a minimum. No plugin ABI changed: the runtime uses
  `Engine`, `Module`, `Store`, `Linker`, fuel and epoch interruption only, and
  none of them changed shape in 50 or 51. `Cargo.lock`, `fuzz/Cargo.lock` and
  the Flatpak offline crate pin move together, and the `cache` feature stays
  off for the reason below (wasmtime 51 would allow it again).
- On 2026-12-17 the RustSec database published three more `wasmtime`
  advisories against 51.0.1: `RUSTSEC-2026-0691` (a nested Wasm entry on an
  async fiber gets a fresh stack limit and can abort the host),
  `RUSTSEC-2026-0692` (Winch `table.copy`, `table.fill` and `table.init`
  desynchronise the native stack pointer and can corrupt host memory) and
  `RUSTSEC-2026-0693` (GC on another thread misses Wasm stack roots and can
  panic the host). The patched band is
  `>= 51.0.2`; the workspace moves to `wasmtime`/`wasmtime-wasi` 51.0.2 in
  both lockfiles and the Flatpak offline crate pin, and the pinning guard
  now encodes the 51.0.2 band. The feature set is unchanged and no ignore
  entry was added.
- On 2026-12-26 the RustSec database published `RUSTSEC-2026-0724` (`zbus`
  stops reading from the D-Bus connection when a message carries an unknown
  header field, so any peer that can send a message can cut the program off
  from the bus). RustSec lists `^5.19.1` and `>= 6.9.0` as patched; the
  lockfile carried `5.19.0` at the time. On Linux the lockfile reached `zbus`
  through `ashpd 0.13.13` and `xcap 0.9.8`, both of which compiled it into the
  build.
  `ashpd` moves to `0.14.3` (which uses `zbus 6.9.0`) and `xcap` to `0.11.0`
  (which has no `zbus` dependency any more). Both crates declare `ashpd` with
  `default-features = false, features = ["async-io", "screencast"]`: `xcap`
  0.11 requires the `async-io` feature and `ashpd` 0.14 stops compiling when
  both `async-io` and `tokio` are enabled. The portal future is still awaited
  from the existing tokio runtime through `block_on`; zbus runs its async-io
  reactor on its own threads. The two ashpd call sites in
  `rivulet-core/src/pipewire_capture.rs` follow the 0.14 API
  (`SourceType::MONITOR`, `SourceType::WINDOW`, `CursorMode::HIDDEN`).
  `field-offset 0.3.6`, yanked and pulled in by `gtk 0.18.2` on the Linux
  browser path, moves to `0.3.8`; `Cargo.lock`, `fuzz/Cargo.lock` and the
  Flatpak offline crate pin (`packaging/flatpak/cargo/cargo-sources.json`) move
  together.

  A second `zbus` copy stays in `Cargo.lock`: `zbus` is also resolved for the
  Linux/BSD `accesskit_unix` tree of `accesskit_winit`, which Cargo locks
  regardless of target. It is never compiled on any shipped target:
  `rivulet-gui` enables eframe's `accesskit` feature only on non-Linux targets,
  where `accesskit_winit` uses `accesskit_macos`/`accesskit_windows` instead, and
  on Linux the feature is off, so `accesskit_unix`, `atspi` and `zbus 5` are
  not built at all. `accesskit_unix 0.21.1` still requires `zbus ^5.19`, so the
  lockfile keeps a 5.x copy next to `ashpd`'s 6.x one. That copy moved to
  `5.19.2` on 2026-12-31 (see the next bullet), which fixes
  `RUSTSEC-2026-0724` and `RUSTSEC-2026-0740`; no ignore entry remains.
- On 2026-12-31 the RustSec database published `RUSTSEC-2026-0740` (`zbus`:
  one message can cut a program off from D-Bus or use up its memory; patched
  in `^5.19.2` and `>= 6.10.0`) and `RUSTSEC-2026-0741` (`zvariant`:
  untrusted data can use up memory or cause a panic; patched in `>= 5.15.2`),
  both against the releases the lockfile then carried (`zbus 5.19.0`,
  `zbus 6.9.0`, `zvariant 5.14.0`). `cargo update` moves `zbus` to `5.19.2`
  (the `accesskit_unix` tree) and `6.11.1` (the `ashpd` tree) and `zvariant` to
  `5.15.2`, with `zbus_macros`, `zbus_utils`, `zvariant_derive`,
  `zvariant_utils`, `zocket` and `zruntime` moving along. `zbus 5.19.2` also
  sits above the `^5.19.1` patch line of `RUSTSEC-2026-0724`, so the ignore
  entry is removed from `deny.toml` and `.cargo/audit.toml` and no new entry
  is added. `Cargo.lock`, `fuzz/Cargo.lock` and the Flatpak offline crate pin
  (`packaging/flatpak/cargo/cargo-sources.json`) move together.
- The `zstd` family is removed rather than ignored, because no upgrade can
  reach a fixed release. `RUSTSEC-2026-0391` (`zstd >= 0.14.3`),
  `RUSTSEC-2026-0398` and `RUSTSEC-2026-0403` (`zstd-safe >= 8.2.0`) and
  `RUSTSEC-2026-0410` (`zstd-sys >= 2.1.2`) all describe the `zstd 0.13.3` the
  lockfile carried, but that version arrived only through
  `wasmtime-internal-cache`, which pinned `zstd = "^0.13.0"` up to and
  including wasmtime 50 (51 moved it to `zstd = "^0.14.0"`, so the upgrade is no
  longer blocked). Cargo therefore could not select a fixed
  `zstd`, and `cargo update` fails with
  ``failed to select a version for the requirement `zstd = "^0.13.0"```.
  The plugin sandbox never uses the on-disk module cache, and the cache is the
  only thing wasmtime's `cache` feature adds, so the root manifest declares
  `wasmtime` with `default-features = false` and wasmtime 49's default feature
  set minus `cache`. That drops `wasmtime-internal-cache`, `zstd`,
  `zstd-safe`, `zstd-sys`, `directories-next`, `dirs-sys-next` and
  `redox_users` from both `Cargo.lock` and `fuzz/Cargo.lock`. The Flatpak
  offline crate pin (`packaging/flatpak/cargo/cargo-sources.json`) is
  regenerated from the same lockfile with
  `packaging/flatpak/generate-cargo-sources.sh`, so the vendored build cannot
  keep shipping the removed crates either. Plugin behaviour
  is unchanged — every other default feature (including `cranelift`, `wat` and
  `runtime`) stays enabled, and the 87 plugin-runtime library tests (WAT
  loading, fuel budget, epoch interruption, lifecycle) pass as before.
  `wasmtime_cache_feature_stays_disabled_so_the_zstd_advisories_stay_gone`
  fails if the feature comes back, if either lockfile grows one of the removed
  crates again, or if this rationale disappears.
- Unmaintained advisories are evaluated for workspace dependencies; duplicate
  versions are warnings until explicitly triaged.
- Only the crates.io registry is allowed; Git dependencies are not allowed.
- Dependencies must use one of the explicitly allowed SPDX licenses. Every
  first-party workspace crate inherits the `MIT` license from the root manifest
  via `license.workspace = true`, so cargo-deny does not treat local packages as
  unlicensed.

Run the same checks locally when the tools are installed:

```bash
cargo audit
cargo deny check --all-features
```

The CI actions install and run these tools in isolated Ubuntu jobs. The lockfile
is committed so CI and local audits resolve the same dependency versions.The GUI and capture crates disable unused optional image codecs so the yanked

`core2` crate is not pulled in through AVIF support. No security advisory is
ignored at present: `deny.toml` and `.cargo/audit.toml` carry an empty `ignore`
list (the `RUSTSEC-2026-0724` entry was removed on 2026-12-31, see above). If a
future audit reports a new advisory, upgrade the dependency or document a
bounded, reviewed mitigation before considering any temporary exception.

The required Scorecard job runs the CLI and needs no `id-token: write`: only
`security-events: write` for the SARIF upload sits on it. The OIDC scope lives on
the separate, not-required `OpenSSF Scorecard (publish)` job, where the action
signs the results for the OpenSSF API. `persist-credentials: false` stays on
every checkout.
The workflow sets `persist-credentials: false` during checkout and does not
request write access to repository contents. Review the first score regularly;
Scorecard findings are improvement signals, not a substitute for threat
modeling or maintainer review.

## GitHub App & External Check Enablement

Rivulet uses a mix of GitHub-native automations and repository-owned workflows.
This section records which GitHub Apps / external checks are active and which
are recommended but not yet enabled, so the decision is traceable.

### Active

| Automation | Status | Notes |
| --- | --- | --- |
| Dependabot | Enabled | GitHub Actions SHA pins (see the ownership split above). |
| Renovate | Enabled | Grouped Cargo updates + dependency dashboard. |
| CodeQL | Enabled | Run by `security.yml` (workflow, not the GitHub App); SARIF uploaded to Code Scanning. |
| OpenSSF Scorecard | Enabled | Run by `scorecard.yml` with the pinned CLI; SARIF uploaded to Code Scanning. Badge/API data published by the not-required `OpenSSF Scorecard (publish)` job via `ossf/scorecard-action`. |
| Secret Scanning + Push Protection | Enabled | Repository settings, not a workflow. |

### Recommended but not yet enabled

These are considered for future enablement. Enable each only after reviewing its
permissions and data handling; GitHub Apps can request broad repository scopes.

| App | Purpose | Decision / risk |
| --- | --- | --- |
| [github/accessibility-scanner](https://github.com/github/accessibility-scanner) (or **AccessLint**) | Post automated accessibility findings on pull requests, complementing the in-process `ui_accessibility` report. | Recommended. Needs a deployed/reachable app URL for full function; the in-process contract in `rivulet-gui/tests/ui_accessibility.rs` already covers the deterministic baseline while the app is not installed. Tracked as finding `ui-001` in `docs/ui-audit.md`. |
| **rust-doctor** | Review Rust change risk and suggest targeted fixes on PRs. | Optional; Clippy + the workspace lints already run in CI (`-D warnings`), so value is advisory feedback, not a gate. |
| **Conventional Commits** checkout bot | Enforce the Conventional Commits format used by `release.yml` versioning. | Nice-to-have; the release workflow already skips non-releasable commits (`feat`/`fix`/`build`/`chore`/`ci` release, everything else is ignored), so a breaking/malformed commit only delays a release rather than corrupting it. Prefer tightening the release check before adding a bot. |
| **Clippy Review** bot | Surface clippy suggestions inline on PRs. | Redundant with the CI `Lints (Fmt & Clippy)` job; only adds ergonomics for reviewers. |

### Enablement policy

- An app must request the minimum permission scope and be documented here before
  installation.
- Any app that posts on pull requests must remain advisory and must never become
  a blocking required check until its false-positive rate is reviewed across
  several PRs.
- Apps that require a deployed service (AccessLint/accessibility-scanner) are
  deferred until there is an always-available deployment to point them at.

### Removed / deactivated (2026-08-31)

Several GitHub Apps were installed on the repository without ever being
configured. Because the apps subscribe to `push` events and request the
`checks: write` permission, every push created a check suite that stayed
`queued` forever (no workflow/config in the repo ever completed it). These
queued suites kept the combined commit status of every commit in `pending`
indefinitely, even though all six required checks were green. The apps were
deactivated via **Settings -> Applications -> GitHub Apps -> Configure ->
Uninstall**:

| App | Why it was removed |
| --- | --- |
| codecov | No `codecov.yml`/`codecov.yaml`, no coverage upload in any workflow. |
| deepsource.io | No `deepsource.toml` or analyzer configuration. |
| nx-cloud | No `nx.json` or Nx configuration anywhere in the repo. |
| cypress | No `cypress.config.*` or `cypress/` directory; UI tests use `ui_smoke`/`ui_accessibility` instead. |
| docker-scout | No Docker Scout configuration or workflow reference. |
| mistralai | No Mistral configuration or workflow reference. |

**Kept on purpose:**

- **Renovate** stays enabled — it is actively configured (`renovate.json`) and
  drives grouped Cargo updates next to Dependabot.
- **freebuff-web** stays enabled — it is the GitHub integration used by the
  Freebuff development session (commits/issues) and is not part of this cleanup.

**Operational note:** uninstalling an app does **not** retroactively remove check
suites that were already created. Historical commits (e.g. `0abb497`) keep their
queued suites and their combined status therefore stays `pending`; only commits
pushed after the uninstall are free of the removed apps' suites. When verifying
an uninstall, push a throwaway commit and check its check suites rather than
re-reading an old commit's status.

## Required Repository Settings

The active `develop` branch ruleset requires pull requests and these exact status
checks before merging:

- `CI` — aggregate of the lint, beta-gate, three-platform build/test, and
  pinning jobs.
- `Security` — aggregate of CodeQL, Dependency Review, Cargo Audit, and Cargo Deny.
- `OpenSSF Scorecard` — repository supply-chain analysis.
- `CodeQL (rust)` — the repository-owned Rust CodeQL analysis.
- `Dependency Review` — pull-request dependency security review.
- `Pinning-Tests` — dedicated SHA-pinning regression tests.

Direct updates to `develop` are blocked for **every** actor: the active ruleset
lists **no bypass actors** (no `RepositoryRole` administrator exception), so even
repository administrators cannot push to `develop` directly — every change
lands as a pull request whose required status checks must pass. Because this is
a single-maintainer repository the ruleset does not require a second human
approval (count 0); the automated checks are treated as the review (see the
Code Review Policy in `CONTRIBUTING.md`). The ruleset also prevents deletions
and non-fast-forward updates.

The review requirement is **staged**: when a second maintainer gets access,
the ruleset flips to `required_approving_review_count: 1` and the ruleset
checker switches to `--team-mode` (it then *fails* unless the live ruleset
requires a human approval). The exact, ordered procedure — including why the
flip must never happen while the repo is still single-maintainer — is the
runbook in [`docs/team-onboarding-runbook.md`](team-onboarding-runbook.md);
the account/workspace hygiene behind it is
[`docs/clean-desk.md`](clean-desk.md).

The release workflow still uses `GITHUB_TOKEN` to push generated version commits
and tags — but only to `release/<tag>` branches and tags, never to `develop`, so
the ruleset does not affect it. Verify each release run after a ruleset change;
if GitHub ever rejects that push, move versioning/tagging to an
administrator-approved pull request or use a separately scoped release
credential rather than weakening the ruleset.

Inspect the live ruleset with:

```bash
gh api repos/thoser666/rivulet/rulesets \
  --jq '.[] | select(.name == "develop") | {id, name, enforcement, bypass_actors, conditions, rules}'
```

A **Ruleset Guard** continuously verifies this configuration instead of trusting
it: the workflow `.github/workflows/ruleset-guard.yml` runs on every pull
request, after every push to `develop`, weekly as a backstop, and on demand,
executing `scripts/check-develop-ruleset.py` against the live rulesets API
(read-only, `contents: read` — safe on fork PRs). The checker asserts that the
`develop` ruleset is `active`, covers `refs/heads/develop`, lists **no bypass
actors**, and still carries the `deletion`, `non_fast_forward`, `pull_request`
(automated-review) and `required_status_checks` rules with the merge-gate
contexts. The merge-gate contexts are verified in-repo against the structured
job names of `ci.yml`/`security.yml`/`scorecard.yml` (PyYAML parse with matrix
expansion) instead of a proxy literal — a rename on either side fails loudly.
Run it locally — no credentials are needed for the public repo:

```bash
python3 scripts/check-develop-ruleset.py           # live check
python3 scripts/check-develop-ruleset.py --self-test  # offline logic test
```

A real push probe would be stronger but is deliberately avoided: a probe lands
on `develop` exactly when the ruleset is broken, and `git push --dry-run` never
reaches GitHub's server-side ruleset evaluation.

Configure these settings in **Settings -> Rules -> Rulesets** or the equivalent
branch protection UI for `develop`:

- Require the checks listed above before merging.
- Require CodeQL alerts to be resolved when CodeQL is made a blocking check.
- Keep pull-request approvals enabled for changes to workflows and packaging.
- Keep Actions permissions restricted to the minimum required by each workflow.

The first CodeQL runs should be reviewed before making alerts a merge blocker.
False positives and generated/native integration code should be triaged and
tracked rather than silently dismissed.

## Secret Handling

- Keep signing certificates, Apple credentials, and stream keys in GitHub
  Actions Secrets or environment-specific secret stores.
- Never place secrets in `README.md`, fixtures, test output, release assets, or
  issue comments.
- Remove personal paths and tokens from logs before attaching them to issues.
- Rotate a credential immediately if Push Protection reports it or if it appears
  in a commit, even when the commit is later removed.
- Credential-bearing config types render their secrets as `<redacted>` in their
  own `Debug` output (`ChatConfig`, `TwitchChatConfig`, `KickChatConfig`,
  `StreamSettings` - stream key and ingest URL - `WhipSettings`,
  `InfoCredentials`, `AlertsReceiverConfig`). A `{:?}` must never be a way to
  write a token to a log line, a panic message or an error chain;
  `chat_secret_redaction.rs` and `credential_debug_redaction.rs` pin the
  behaviour and a ci_pinning guard keeps the hand-written impls in place.

Push Protection does not replace credential rotation, least-privilege tokens, or
review of external release assets. It also cannot detect every proprietary or
newly issued credential format.

### Release asset integrity (updater)

The release workflow generates a `SHA256SUMS` manifest over every attached
release asset and attaches it to the release. The updater downloads the
manifest for the release tag and verifies the installer's SHA-256 digest
before the install can start; missing entries, unreachable manifests, and
digest mismatches all fail closed (see
[`docs/update-troubleshooting.md`](update-troubleshooting.md)). A ci_pinning
guard keeps the manifest generation, the attachment, and the verification
wiring in place. Transport security (HTTPS) plus this digest check protect
the update path; artifact signing (Authenticode/codesign) is exercised by the
signing E2E workflow and can be layered on top later.

### Shared-memory capture channel hardening

The game-capture shared-memory channel (`rivulet_capture_shm`) transfers
frames from the injected Vulkan layer / OpenGL hook (inside the captured
game — an untrusted host) to the Rivulet reader. Any process in the session
can also write the region directly, so the readers treat the header as
untrusted input:

- `FrameHeader::is_plausible` validates, beyond the magic: non-zero geometry
  (≤ 16384 px per axis), the single defined pixel format (RGBA8),
  `data_size == width × height × 4` with checked math (no overflow), an
  allocation cap (`MAX_PIXEL_BYTES`, 16 MiB), and that the data fits inside
  the **actual mapping**.
- Readers query the true mapping size (Windows `VirtualQuery`, Linux
  `fstat` on the shm object clamped to the default size) instead of
  trusting a compile-time constant; frames are copied out of shared memory
  immediately so later writes cannot race the validated snapshot.
- The writers compute `data_size` with checked multiplication and refuse
  frames whose geometry and byte length disagree, so a broken swapchain
  cannot produce a header the reader must reject.

A ci_pinning guard keeps the validation, the mapping-size queries, and the
writer-side checked math in place.

### Fuzzing the untrusted-input parsers

Every parser that consumes remote-controlled bytes has a libFuzzer target in
`fuzz/` (see `fuzz/README.md`): Twitch IRC lines, the WHIP endpoint feeding
the SDP generator, the GitHub Releases JSON behind the update check, and the
`SHA256SUMS` manifest itself. The CI job **Fuzz smoke (regression corpus)**
builds the targets with cargo-fuzz (nightly toolchain) and runs a fixed,
short number of executions each; a crash fails the build and the offending
input is uploaded as an artifact. The smoke guards against parser
regressions (panics on crafted input). Beyond it, the scheduled **Deep fuzz
(weekly)** workflow runs every Monday with a 10-minute budget per target
(`FUZZ_MAX_TOTAL_TIME=600`, also triggerable manually) and persists the
grown corpus between runs via the actions cache, so coverage accumulates
instead of restarting from zero. A ci_pinning guard keeps the targets, the
workspace exclusion, and the CI wiring (including the deep campaign) in
place.

### Telemetry policy

The M5 opt-in telemetry (`rivulet-core/src/telemetry.rs`, see
[`docs/telemetry.md`](telemetry.md)) is designed so that a future collector
cannot accidentally leak user data:

- Collecting is **off by default**; the persisted Settings toggle is the only
  way to start capturing, and opting back out clears everything pending.
- The event model carries **no free-form text**: only enums, numeric codes and
  booleans. Window titles, paths, URLs, stream keys and usernames are not part
  of the model, and a ci_pinning guard pins the serialized payload against
  free-form content.
- The shipped build wires **no transport sink** — nothing leaves the device.
  Any future transport must be reviewed separately before it is allowed to
  call into `TelemetrySink`.

## Code signing policy

The project's code signing policy is documented in
[`docs/code-signing.md`](docs/code-signing.md). It is published on the project's
homepage and download page so users and administrators can verify where signed
artifacts come from and how they are built.

## Incident Response

1. Stop the affected workflow or release if a credential may be exposed.
2. Revoke and rotate the credential at its provider.
3. Inspect the alert under **Security -> Secret scanning** and identify every
   affected commit, branch, artifact, and log.
4. Remove the value from the repository history where appropriate, but do not
   treat history rewriting as a substitute for rotation.
5. Record the remediation in the related issue without copying the secret.

For dependency findings, review the advisory, affected transitive path, and
available upgrade. If an upgrade is not immediately possible, document the
scope, mitigation, and owner before accepting a temporary exception.
