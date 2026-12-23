# CI Action Pins

Human-readable reference for the third-party GitHub Actions used in
`.github/workflows`. Every action is pinned to a full 40-character commit SHA
(plus a version comment inline in the workflow) so a repointed tag or branch
cannot swap in a malicious commit.

Dependabot keeps the pins current: when an action releases a new version it
opens a PR that updates both the SHA and the inline version comment. It runs
**daily** and opens **one grouped PR** for all stale action pins (see the
`github-actions` entry in `.github/dependabot.yml`): the blocking `stale_pins`
gate reddens every open PR whose pins are behind upstream, so a per-action PR
would still carry the other stale pins and could never go green, and a weekly
schedule would leave the fleet stale-gated for up to seven days. The table
below is generated from the workflows by `scripts/generate-action-pins.py`
(do not edit it by hand) and is the review aid for those PRs:

- **Action** — the upstream repository.
- **Version** — the upstream release (or branch) this SHA corresponds to.
- **Pinned SHA** — the immutable commit the workflows actually run.
- **Used in** — which workflows reference the action.

<!-- action-pins-table:start -->
| Action | Version | Pinned SHA | Used in |
| --- | --- | --- | --- |
| `EmbarkStudios/cargo-deny-action` | `v2.1.5` | `bb119f768ea239e765aeaef5769558d4f21213aa` | security.yml |
| `actions-rust-lang/audit` | `v1.2.7` | `72c09e02f132669d52284a3323acdb503cfc1a24` | security.yml |
| `actions/cache` | `v6.1.0` | `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` | build-package.yml, ci.yml, fuzz-deep.yml, nightly.yml, obs-upstream.yml, reproducible-build.yml |
| `actions/checkout` | `v7.0.1` | `3d3c42e5aac5ba805825da76410c181273ba90b1` | assets-tool-image.yml, build-package.yml, ci.yml, distribution-readiness.yml, flatpak-build.yml, fuzz-deep.yml, nightly.yml, obs-upstream.yml, release.yml, reproducible-build.yml, ruleset-guard.yml, scorecard.yml, security.yml, signing-e2e.yml, weekly-promotion.yml, wiki-translations.yml |
| `actions/dependency-review-action` | `v5.0.1` | `bbc44d14a204704ccc493733616cd1e93a0321ec` | security.yml |
| `actions/download-artifact` | `v8.0.2` | `9000827ccba6bdab643e8b6fd33ac0654aef8333` | ci.yml, release.yml, reproducible-build.yml |
| `actions/upload-artifact` | `v7.0.2` | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` | build-package.yml, ci.yml, fuzz-deep.yml, obs-upstream.yml, reproducible-build.yml, scorecard.yml, weekly-promotion.yml |
| `dtolnay/rust-toolchain` | `stable` | `89b12181fb390509a0842a86cc55eeb8eb928c1d` | build-package.yml, ci.yml, fuzz-deep.yml, nightly.yml, reproducible-build.yml, security.yml |
| `github/codeql-action/analyze` | `v4.39.7` | `536ab0cf61cdc964bbc218ac93b5274e7c297b2c` | security.yml |
| `github/codeql-action/autobuild` | `v4.39.7` | `536ab0cf61cdc964bbc218ac93b5274e7c297b2c` | security.yml |
| `github/codeql-action/init` | `v4.39.7` | `536ab0cf61cdc964bbc218ac93b5274e7c297b2c` | security.yml |
| `github/codeql-action/upload-sarif` | `v4.39.7` | `536ab0cf61cdc964bbc218ac93b5274e7c297b2c` | scorecard.yml |
| `ossf/scorecard-action` | `v2.6.0` | `23f22cd43608bae7a1f1fa2603d7314dee9538a5` | scorecard.yml |
| `signpath/github-action-submit-signing-request` | `v3.3` | `f6fab66967157cd0cb21458b70a4dcf0d0c273eb` | build-package.yml |
| `softprops/action-gh-release` | `v3.1.0` | `b8fc24e13ab96efed5a0dd7ec0e96411a26065e3` | ci.yml, release.yml |
<!-- action-pins-table:end -->

> `dtolnay/rust-toolchain` is pinned to the `stable` **branch** (not a release
> tag): the SHA pins the action *code*, while the action's default
> `toolchain: stable` input still installs the latest stable Rust. It therefore
> has no semver comment.
>
> Because that pin tracks a rolling branch, it is the one pin **Dependabot
> cannot keep current**: Dependabot proposes updates for released versions,
> and the `stable` branch has no release, so the nightly stale-pin checker is
> the only thing that notices the tip moving. Upstream pushed `6bed0761` →
> `89b12181` on 2026-10-01 ("retry release-server checksum failures",
> `--force-non-host`), which reddened the nightly for several days until the
> bump landed — the second time in three weeks, the first costing 8+ days
> (#173). The checker now reports that as `branch-drift` and keeps it
> **informational**, because nothing is actually stale: the pinned SHA still
> fixes the action code that runs, and the compiler version comes from
> `rust-toolchain.toml` below, not from the branch. Bump it when convenient;
> pass `--fail-on-branch-drift` if you ever want the old strict behaviour back.
>
> When the checker reports drift on this action, verify the diff
>
> ```bash
> git clone -q --filter=blob:none --branch stable --single-branch \
>   https://github.com/dtolnay/rust-toolchain.git /tmp/rtc
> git -C /tmp/rtc log --oneline <old-sha>..<new-sha>
> git -C /tmp/rtc diff <old-sha> <new-sha> -- action.yml
> ```
>
> and confirm that no `inputs:` surface changed — the action is called with
> `components:` in every job, so an input rename would break all of them.
> Runtime changes to the `runs:` steps (retry loops, extra flags) are the
> normal reason a bump exists.
>
> The **compiler version itself is pinned by `rust-toolchain.toml`** (repo
> root, channel `1.98.0`, components rustfmt + clippy): every `cargo`
> invocation in any checkout resolves to that exact toolchain, so local and CI
> `cargo fmt --check` can never diverge the way they did in the 0.65.0-alpha.100
> window (rustfmt 1.9.0 vs the runner's older rustfmt flip-flopped on a long
> `contains()` line). Bump the channel deliberately — a new compiler version
> can change rustfmt output and redden the Lints job until the tree is
> reformatted with the same version.

> **`ossf/scorecard` is two pins, not one.** The required `OpenSSF Scorecard`
> check runs the pinned **CLI** release (version and tarball SHA-256 in
> `.github/workflows/scorecard.yml`), so a broken Docker image cannot redden the
> gate: on 2026-11-26 a ghcr.io image index for `scorecard-action` v2.6.0 pointed
> at two missing platform manifests and failed every branch before the scan
> started. Publishing the results to the OpenSSF API still needs
> `ossf/scorecard-action` (it signs the JSON with the OIDC token; the CLI has no
> publish mode), so the action stays pinned for the `publish` job, which runs on
> the weekly schedule only (the API keeps one record per project, so per-push
> publishing would only overwrite it) and is not a required check. The
> CLI pair is bumped by hand (see `docs/security.md`); the action is covered by
> Dependabot like every other `uses:` pin.

## Reviewing a Dependabot update

When Dependabot opens a PR that bumps a pin, verify that the new SHA really is
the commit behind the advertised release before merging:

```bash
# For a release tag (most actions):
git ls-remote https://github.com/<owner>/<repo>.git refs/tags/<version>
# e.g.:
git ls-remote https://github.com/actions/checkout.git refs/tags/v5.1.0

# Same via the GitHub API:
gh api repos/<owner>/<repo>/commits/<version> --jq .sha

# For the rolling `stable` branch (dtolnay/rust-toolchain only):
git ls-remote https://github.com/dtolnay/rust-toolchain.git refs/heads/stable
```

The printed commit must equal the SHA in the PR. Then run
`scripts/generate-action-pins.py` to refresh this table and update the matching
entry in `rivulet-core/tests/ci_pinning.rs` so the reference and the
enforcement stay in sync (the test suite fails otherwise).

The script only writes when asked to: `--check` reports drift and exits 1,
`--help` prints its usage and returns before reading or writing the table. A
regeneration keeps the file's existing line endings, so running it on a checkout
that differs from `HEAD` only in CRLF/LF leaves no diff behind.

## Auto-merge

`.github/workflows/dependabot-auto-merge.yml` waits for the `CI` workflow to
complete successfully on a Dependabot PR and then enables auto-merge, so a
bump is merged automatically once the required checks pass — the `CI` workflow
runs `rivulet-core/tests/ci_pinning.rs` in its `Pinning-Tests` job. It uses
`workflow_run` instead of `pull_request_target` because GitHub blocks
`pull_request_target` by default in public repositories since 2026-12-02 (such
runs end in `startup_failure` with zero jobs). The workflow never checks out PR
code; it verifies that the PR comes from this repository, targets `develop`, is
authored by `dependabot[bot]` and still points at the CI-tested head commit
before enabling auto-merge. Two repo settings make this take effect (they
cannot be committed):

1. **Settings → General → Pull Requests → "Allow auto-merge"** must be on.
2. **The `develop` ruleset** must require the status checks (including `CI`,
   `Security`, `Pinning-Tests` and `Stale Action Pins (gate)`). Auto-merge
   needs at least one required status check; GitHub then merges only after
   those checks are green.

Without those settings, the workflow's `gh pr merge --auto` step fails on the
next Dependabot PR (visible in the Actions tab) — the intended signal that the
repository is not configured yet.

## Enforcement

- `rivulet-core/tests/ci_pinning.rs` — fails if any third-party `uses:` is not
  a full 40-char SHA, if the reviewed pins are not the ones in use, or if this
  table drifts from those pins.
- `scripts/check-action-pins.py` — compares every pinned SHA against upstream
  (run by the blocking `stale_pins` job in `ci.yml` on every push/PR, and daily
  by the nightly workflow): fails on same-major updates we have not taken.
  Both invoke it with `--fail-on-major`, so **newer major versions also fail
  the check** instead of only being reported — a major gap surfaces on the open
  PR (and as a red Nightly run) rather than as a quiet warning. For a
  branch pin such as `dtolnay/rust-toolchain@stable` the comparison is against
  the branch tip, which moves on every upstream push; that is reported as its
  own `branch-drift` status and stays informational, because the pinned SHA
  still fixes the action code and Dependabot cannot cover a branch. Add
  `--fail-on-branch-drift` to make it fatal — the nightly deliberately does
  not, so an upstream action commit cannot redden the run on its own. The
  "is this fatal?" decision lives in `fatal_count()`, shared by the exit code
  and the Markdown renderer, so the step summary can never claim green while
  the job fails.
  `--json` emits a machine-readable result; `--comment` emits a compact Markdown
  notification that the nightly workflow publishes to the run's step summary.

### The checker runs as a blocking gate in both workflows

| Workflow | Job / step | Flags | Failure |
| --- | --- | --- | --- |
| `ci.yml` | `stale_pins` — `Compare pinned SHAs against upstream tags/branches` | `--fail-on-major --comment` | **fails the PR** (outdated within major, newer major, unresolvable ref) |
| `nightly.yml` | `Check for stale action pins` | `--fail-on-major --comment` | **fails the job** on schedule/dispatch |

`ci.yml` runs on every push and pull request, so an outdated pin reddens the
PR *while it is still open* instead of surfacing only at the next 02:17 UTC
nightly — this closed the gap where a release cut between Dependabot's last
run and the merge (e.g. `github/codeql-action` v4.39.1) landed on `develop`
before the nightly noticed. To make the gate enforce merges, mark the
`Stale Action Pins (gate)` check as a **required status check** on `develop`'s
branch protection.

Branch drift stays informational in both places: a rolling branch pin such as
`dtolnay/rust-toolchain@stable` moving upstream is reported but passes, because
the pinned SHA still fixes the action code and the compiler is pinned by
`rust-toolchain.toml`. Neither invocation passes `--fail-on-branch-drift`.

Both invocations use `set -o pipefail` with a `| tee -a "$GITHUB_STEP_SUMMARY"`
pipeline, so the checker's exit status survives the pipe and the step summary
is written even when the checker itself fails.

`rivulet-core/tests/ci_pinning.rs` asserts the gate
(`stale_pin_checker_blocks_prs_via_a_dedicated_gate_job`): the `stale_pins`
job must exist, run `check-action-pins.py --fail-on-major`, keep
`set -o pipefail` + the step summary, take no `continue-on-error` (so it can
redden a PR), never opt into `--fail-on-branch-drift`, and the retired
advisory step must be gone.
  Compound actions (`owner/repo/path/to/action`) are resolved against the
  `owner/repo` repository that owns the tags, so the sub-path is stripped before
  comparing SHAs.
- `.github/dependabot.yml` — the `github-actions` entry that proposes the
  updates in the first place.
