//! Deferred crash-report upload: the envelope, the queue and its policy.
//!
//! Design: per-report consent, the client id as the service's idempotency
//! key, no encryption at rest, and uploading as the whole flow (filing an
//! issue stays manual). This module is the **policy** half of that design:
//! the envelope, the queue, the backoff and the consent. It holds no network
//! code and no worker — the sender is [`crate::crash_upload_http`], and the
//! thread, the dialogs and the queue file belong to `rivulet-gui`. A build
//! installs a sender only when it compiled an endpoint in, so "the policy
//! exists" and "data leaves the device" stay separate facts — exactly like
//! [`crate::crash_record`].
//!
//! Five properties matter, and tests pin all five:
//!
//! 1. **The envelope is the privacy boundary.** A [`CrashUploadTransport`]
//!    only ever receives a `&CrashEnvelope`. It has no path to a
//!    [`CrashRecord`](crate::crash_record::CrashRecord), the daily log, the
//!    home directory or the application, so a new sender cannot widen what
//!    leaves the machine without changing this type.
//! 2. **The same crash is offered once.** The id is a hash of the redacted
//!    text, so a crash loop produces one id per defect, not one per launch,
//!    and the id is never recomputed per *attempt* — it is the idempotency
//!    key the service answers for.
//! 3. **A failed attempt is not a lost report.** The queue is on disk, the
//!    backoff is an absolute `next_attempt_at`, and no thread is held open
//!    for it. A crash loop cannot hammer the service: three attempts per
//!    launch, one entry at a time.
//! 4. **Consent is a recorded decision, not a click that already happened.**
//!    There is no `Always`: per-report consent is the whole point, and a
//!    "don't ask again" box would be a permanent decision made before the
//!    first report was ever delivered.
//! 5. **Declining really deletes.** `Never` and a per-report decline drop
//!    the queued report text from disk immediately. The crash record stays
//!    for the manual clipboard path, which is unchanged.
//!
//! There is no encryption at rest (decision 4): the queued body is the
//! already-redacted report, the same string the clipboard path copies, and it
//! already sits unencrypted next to it as `crashes/crash-*.txt`. A key store
//! would add a way to lose a report, not a way to protect one — the threat
//! this would defend against is another process under the same user, which can
//! read the records anyway. [`STATE_VERSION`] leaves room for a different
//! answer later without guessing at the file's contents.
//!
//! A queued body also ages out: thirty days after the crash
//! ([`MAX_QUEUE_AGE_SECONDS`]) the queued text goes, whether or not anyone
//! decided about it. The crash record stays, so the manual path still has
//! the only copy that matters, and the id is remembered so that record cannot
//! put the same report back in the queue.
//!
//! Uploading and opening a public issue are **alternatives, not steps**: a
//! delivered report is reported by URL, and filing an issue stays the manual,
//! reviewed path. Nothing here files an issue, and nothing opens a browser.

use std::io;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Largest envelope a transport may be handed, in bytes.
///
/// [`crate::crash_report::build_report`] already caps the excerpt at
/// [`crate::crash_report::MAX_LOG_CHARS`], so this is a tripwire rather than
/// a truncation feature: an over-size envelope is refused locally and is
/// never queued, because a service that rejects a huge body would otherwise
/// burn attempts on it.
pub const MAX_ENVELOPE_BYTES: usize = 256 * 1024;

/// How many upload attempts one launch makes, for all queued reports.
///
/// Not a per-report budget: a launch is the user's session, and a crash loop
/// that restarts the app must not turn every restart into three requests.
pub const MAX_ATTEMPTS_PER_LAUNCH: u8 = 3;

/// Delay before the next attempt, indexed by the attempt count for an id.
///
/// 30 s, 2 min, 8 min: an outage is absorbed without a retry storm, and the
/// last step is reused for every further attempt.
pub const BACKOFF_SECONDS: [u64; 3] = [30, 120, 480];

/// Longest delay a schedule or a `Retry-After` can ask for, in seconds.
pub const MAX_BACKOFF_SECONDS: u64 = 15 * 60;

/// How many delivered ids are remembered, newest kept.
pub const MAX_LEDGER_ENTRIES: usize = 32;

/// How many declined ids are remembered, newest kept.
pub const MAX_DECLINED_IDS: usize = 32;

/// How many expired-unsent ids are remembered, newest kept.
pub const MAX_EXPIRED_IDS: usize = 32;

/// How many reports are queued at once, newest kept.
pub const MAX_QUEUE_ENTRIES: usize = 16;

/// How long a queued report may wait before it expires locally, in seconds.
///
/// Thirty days after the crash, not after the launch that offered it: a
/// report found late must not get a fresh month. What expires is the queued
/// text and its slot; the crash record and the manual path are untouched.
pub const MAX_QUEUE_AGE_SECONDS: u64 = 30 * 24 * 60 * 60;

/// A `next_attempt_at` this far past `now` is treated as `now`.
///
/// A clock that jumped forwards must not park a report until the service is
/// unreachable for a day; the tolerance is a day because a timezone-sized
/// jump is common and a year-sized one is not.
pub const MAX_CLOCK_SKEW_SECONDS: u64 = 24 * 60 * 60;

/// Longest `app_version` kept, in characters.
///
/// `CARGO_PKG_VERSION` is far shorter; the cap is here so a caller cannot
/// smuggle arbitrary text into a field a reviewer would not expect to be free
/// form.
pub const MAX_VERSION_CHARS: usize = 32;

/// File name of the queue, next to the crash records.
///
/// Deliberately not inside the eframe settings blob: that blob is written at
/// shutdown, and a crash never reaches the shutdown path.
pub const STATE_FILE_NAME: &str = "upload-state.json";

/// On-disk format of [`STATE_FILE_NAME`].
pub const STATE_VERSION: u32 = 1;

/// Platform codes an envelope may carry, in the order the report names them.
pub const PLATFORM_CODES: [&str; 4] = ["windows", "linux", "macos", "other"];

/// Whether reports may leave the device, as the user decided it.
///
/// Deliberately only two values. There is no `Always`: a permanent yes given
/// before the first report was ever delivered is a decision on a promise, and
/// the per-report consent (`UploadEntry::state == AwaitingConsent`) already
/// makes asking cheap — the same crash is asked once, not once per launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Consent {
    /// Ask per report. The dialog is shown on the launch that adopted it.
    #[default]
    Ask,
    /// Never upload. Queued report text is dropped immediately.
    Never,
}

/// One rendered crash report, as far as a transport can see it.
///
/// Built **only** by [`CrashEnvelope::from_report`], after the report
/// builder's redaction and after a second
/// `redact_record_text` pass.
/// Exactly eight keys: no machine id, no username, no OS build, no scene
/// names and no free-form metadata bag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CrashEnvelope {
    /// Lowercase hex SHA-256 of the scrubbed text and the version.
    pub id: String,
    /// The report's title, already redacted.
    pub title: String,
    /// The report body, already redacted.
    pub body: String,
    /// `CARGO_PKG_VERSION` of the build that crashed.
    pub app_version: String,
    /// One of [`PLATFORM_CODES`], never a build string.
    pub platform: String,
    /// Seconds since the Unix epoch, from the crash record.
    pub created_unix: u64,
    /// Stream URLs the report replaced (from the report header).
    pub redacted_stream_urls: usize,
    /// Home paths the report replaced (from the report header).
    pub redacted_home_paths: usize,
}

impl CrashEnvelope {
    /// Build an envelope from a redacted report, or refuse it locally.
    ///
    /// Returns `None` when the report has no text, or when the serialized
    /// envelope would exceed [`MAX_ENVELOPE_BYTES`]. `app_version` and
    /// `platform` are passed in because the report does not carry them and
    /// inventing them from the record would be a second source of truth.
    ///
    /// The text is scrubbed **again** here. That is belt and braces, and it
    /// is cheap: the helper is idempotent and already covered by tests. The
    /// id is computed over the scrubbed text, so the id always describes
    /// exactly what would be sent.
    pub fn from_report(
        report: &crate::crash_report::CrashReport,
        app_version: &str,
        platform: &str,
        home_dir: Option<&Path>,
        created_unix: u64,
    ) -> Option<Self> {
        if report.title.trim().is_empty() || report.body.trim().is_empty() {
            return None;
        }
        let title = crate::crash_report::redact_record_text(&report.title, home_dir);
        let body = crate::crash_report::redact_record_text(&report.body, home_dir);
        let app_version = sanitize_token(app_version, MAX_VERSION_CHARS);
        if app_version.is_empty() {
            return None;
        }
        let envelope = Self {
            id: Self::id_for(&title, &body, &app_version),
            title,
            body,
            app_version,
            platform: platform_code(platform),
            created_unix,
            redacted_stream_urls: report.redacted_stream_urls,
            redacted_home_paths: report.redacted_home_paths,
        };
        if envelope.bytes() > MAX_ENVELOPE_BYTES {
            return None;
        }
        Some(envelope)
    }

    /// The id two reports of the same crash share.
    ///
    /// `sha256(len(title) ‖ title ‖ len(body) ‖ body ‖ len(version) ‖
    /// version)`, lowercase hex. The length prefixes keep `("ab", "c")` and
    /// `("a", "bc")` apart. No key and no salt: nothing secret is in the
    /// input, and a stable id is what lets the service dedupe instead of
    /// trusting either side alone.
    ///
    /// The redacted body and not the record file name, because the same
    /// crash on two launches has different timestamps and identical text;
    /// the version, because a crash that survives a build must be reported
    /// for the new build.
    pub fn id_for(title: &str, body: &str, app_version: &str) -> String {
        let mut hasher = Sha256::new();
        for part in [title, body, app_version] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Size of the envelope as a service would receive it, in bytes.
    ///
    /// The serialized form and not the sum of the fields: the JSON is what a
    /// transport sends and what [`MAX_ENVELOPE_BYTES`] bounds.
    pub fn bytes(&self) -> usize {
        serde_json::to_vec(self)
            .map(|json| json.len())
            .unwrap_or(usize::MAX)
    }
}

/// What a transport did with an envelope.
///
/// Three classes, because a retry policy has to tell "offline, try later"
/// from "rejected, never again". [`crate::crash_record::CrashReportSink`]
/// returns `Option<String>` and cannot, which is why this is a second trait
/// rather than a wider one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadOutcome {
    /// Stored by the service.
    Delivered {
        /// Where the service stored it.
        url: String,
    },
    /// Transient: offline, timeout, 408, 429, 5xx.
    ///
    /// `after` lets a `429 Retry-After` override the local schedule
    /// (clamped to [`MAX_BACKOFF_SECONDS`]).
    Retry {
        /// Reschedule hint from the service, if it sent one.
        after: Option<Duration>,
    },
    /// Permanent: 400, 413, 422, or a payload the service refuses.
    ///
    /// Terminal for that id: the report stays local and the manual path
    /// stays available. The reason is shown, and is **not** persisted — it is
    /// transport-supplied text, and text from a service has no business in a
    /// file that is meant to be readable by hand.
    Rejected {
        /// What the transport said. Shown once, never persisted.
        reason: String,
    },
}

/// Sends one envelope and classifies the result.
///
/// Mirrors [`crate::crash_record::CrashReportSink`] on purpose. It has exactly
/// one implementation in the workspace,
/// [`crate::crash_upload_http::HttpCrashUploadTransport`], and a build
/// installs it only when it compiled an endpoint in — so a shipped build has
/// no way to send a report at all.
pub trait CrashUploadTransport {
    /// Send one envelope. Called off the UI thread, at most once at a time.
    fn upload(&mut self, envelope: &CrashEnvelope) -> UploadOutcome;
}

/// What [`UploadQueue::enqueue`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enqueue {
    /// Queued, waiting for consent or for the next attempt.
    Queued,
    /// The id is already queued, delivered or declined.
    Duplicate,
    /// Larger than [`MAX_ENVELOPE_BYTES`]; refused locally.
    TooLarge,
    /// Consent is [`Consent::Never`]; the id was remembered and dropped.
    Suppressed,
    /// [`MAX_QUEUE_ENTRIES`] reports are already queued.
    Full,
}

/// Where one queued report is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryState {
    /// The user has not decided yet. Never attempted.
    #[default]
    AwaitingConsent,
    /// Consent given (or already recorded); waiting for `next_attempt_at`.
    Pending,
    /// Rejected by the service, or dropped by [`Consent::Never`]. Terminal.
    ///
    /// Such an entry never stays in the queue: it leaves it and its id is
    /// remembered in the declined list, so it cannot take a queue slot. The
    /// variant stays because an older or hand-edited queue file still loads.
    Abandoned,
}

/// One queued report: the envelope plus its policy state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadEntry {
    /// The envelope's id, kept for every attempt (it is the idempotency key).
    pub id: String,
    /// The report title, redacted.
    pub title: String,
    /// The report body, redacted; emptied once the entry is terminal.
    pub body: String,
    /// `CARGO_PKG_VERSION` of the build that crashed.
    pub app_version: String,
    /// One of [`PLATFORM_CODES`], never a build string.
    pub platform: String,
    /// Seconds since the Unix epoch, from the crash record.
    pub created_unix: u64,
    /// Stream URLs the report replaced.
    #[serde(default)]
    pub redacted_stream_urls: usize,
    /// Home paths the report replaced.
    #[serde(default)]
    pub redacted_home_paths: usize,
    /// Where the entry is in its life.
    #[serde(default)]
    pub state: EntryState,
    /// Attempts so far, across launches. Indexes [`BACKOFF_SECONDS`].
    #[serde(default)]
    pub attempts: u8,
    /// Absolute time of the next attempt, in Unix seconds.
    ///
    /// Persisted instead of a sleeping thread: a failed attempt costs one
    /// launch a failed request, not a held process.
    #[serde(default)]
    pub next_attempt_at: u64,
}

impl UploadEntry {
    fn from_envelope(envelope: CrashEnvelope) -> Self {
        Self {
            id: envelope.id,
            title: envelope.title,
            body: envelope.body,
            app_version: envelope.app_version,
            platform: envelope.platform,
            created_unix: envelope.created_unix,
            redacted_stream_urls: envelope.redacted_stream_urls,
            redacted_home_paths: envelope.redacted_home_paths,
            state: EntryState::AwaitingConsent,
            attempts: 0,
            next_attempt_at: 0,
        }
    }

    /// Whether this entry is due at `now_unix`, with the same clock-skew
    /// rule as [`UploadQueue::due`].
    pub fn is_due(&self, now_unix: u64) -> bool {
        is_due(self.next_attempt_at, now_unix)
    }

    /// The envelope this entry would send, for the consent preview and for
    /// the transport.
    pub fn envelope(&self) -> CrashEnvelope {
        CrashEnvelope {
            id: self.id.clone(),
            title: self.title.clone(),
            body: self.body.clone(),
            app_version: self.app_version.clone(),
            platform: self.platform.clone(),
            created_unix: self.created_unix,
            redacted_stream_urls: self.redacted_stream_urls,
            redacted_home_paths: self.redacted_home_paths,
        }
    }
}

/// One delivered report, so a crash loop is uploaded once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    /// The envelope's id, kept so the same crash is never queued again.
    pub id: String,
    /// The report title, redacted. Empty in an entry written before the
    /// ledger kept it; [`Self::host`] is the label for such a row.
    #[serde(default)]
    pub title: String,
    /// Seconds since the Unix epoch of the delivery.
    pub delivered_unix: u64,
    /// Where the service stored the report.
    pub url: String,
}

impl LedgerEntry {
    /// The host of the report, for a row whose entry carries no title.
    pub fn host(&self) -> &str {
        host_of(&self.url)
    }

    /// Whether the stored link may be copied or opened.
    ///
    /// Only `https://`. The ledger is a file another process with write
    /// access to the data directory can edit, and `open::that` starts a
    /// program when it is handed a path (`ShellExecuteW` on Windows), so a
    /// tampered `url` must never become a program start. Fails closed:
    /// anything else is shown, but not acted on.
    pub fn is_https(&self) -> bool {
        self.url.starts_with("https://")
    }
}

/// The host of `url`: no scheme, path, query or fragment.
///
/// The port stays, because it is part of which destination answered; the
/// rest is what a settings row cannot show next to the buttons.
fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    // Scanned instead of split so the MSRV stays at 1.70: a char-array
    // pattern for `split` needs 1.71.
    rest.char_indices()
        .find(|(_, c)| matches!(c, '/' | '?' | '#'))
        .map_or(rest, |(index, _)| &rest[..index])
}

/// Persisted state of the queue.
///
/// `version` gates migration. An unknown version keeps the file untouched and
/// starts with an empty queue, and nothing is uploaded: failing closed is the
/// only safe direction for a file that decides whether data leaves the
/// machine.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
struct StateFile {
    version: u32,
    #[serde(default)]
    consent: Consent,
    #[serde(default)]
    entries: Vec<UploadEntry>,
    #[serde(default)]
    ledger: Vec<LedgerEntry>,
    /// Ids the user declined, newest last.
    #[serde(default)]
    declined: Vec<String>,
    /// Ids whose queued body expired unsent, newest last. Kept apart from
    /// `declined`: an expiry is not a decision, and Settings has to say so.
    #[serde(default)]
    expired: Vec<String>,
}

/// Only the version, so an unknown format is recognized before its fields
/// are trusted.
#[derive(Debug, Deserialize)]
struct VersionProbe {
    version: u32,
}

/// The persisted upload queue: entries, consent, ledger and backoff.
///
/// Pure logic, with paths passed in, so it is testable without a data
/// directory. [`Self::load`] and [`Self::save`] are the only I/O.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UploadQueue {
    consent: Consent,
    entries: Vec<UploadEntry>,
    ledger: Vec<LedgerEntry>,
    declined: Vec<String>,
    expired: Vec<String>,
    /// Attempts started in this launch, for [`MAX_ATTEMPTS_PER_LAUNCH`].
    /// Not persisted: a launch is a session, not a file.
    attempts_this_launch: u8,
}

impl UploadQueue {
    /// Load the queue from `directory`, or start empty.
    ///
    /// A missing file is an empty queue. A file with an unknown
    /// [`STATE_VERSION`] is left untouched and loads as empty. A file that
    /// does not parse is renamed to `upload-state.json.corrupt-<ts>` and loads
    /// as empty — a report body is never deleted because a parser failed, and
    /// nothing is uploaded from a file that could not be read. A file that
    /// loads also expires its old reports (see [`Self::expire_stale`]) and is
    /// rewritten without their bodies, so a body past
    /// [`MAX_QUEUE_AGE_SECONDS`] does not wait for the next unrelated save.
    pub fn load(directory: &Path) -> Self {
        let path = directory.join(STATE_FILE_NAME);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        if let Ok(probe) = serde_json::from_str::<VersionProbe>(&raw) {
            if probe.version != STATE_VERSION {
                return Self::default();
            }
        }
        match serde_json::from_str::<StateFile>(&raw) {
            Ok(state) => {
                let mut queue = Self::from_state(state);
                if queue.expire_stale(now_unix()) {
                    // The point of the expiry is the text on disk: drop it
                    // here instead of on the next unrelated save. A failed
                    // save leaves the longer file behind, and the next load
                    // expires it again.
                    let _ = queue.save(directory);
                }
                queue
            }
            Err(_) => {
                let aside = directory.join(format!("{STATE_FILE_NAME}.corrupt-{}", now_unix()));
                let _ = std::fs::rename(&path, aside);
                Self::default()
            }
        }
    }

    /// Persist the queue atomically: temp file, `sync_all`, rename.
    ///
    /// Atomic because a crash during this write must not leave a half-written
    /// queue that the next launch treats as corrupt.
    pub fn save(&self, directory: &Path) -> io::Result<()> {
        std::fs::create_dir_all(directory)?;
        let state = StateFile {
            version: STATE_VERSION,
            consent: self.consent,
            entries: self.entries.clone(),
            ledger: self.ledger.clone(),
            declined: self.declined.clone(),
            expired: self.expired.clone(),
        };
        let json = serde_json::to_string_pretty(&state)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        let path = directory.join(STATE_FILE_NAME);
        let temp = directory.join(format!("{STATE_FILE_NAME}.tmp-{}", std::process::id()));
        {
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }
        if let Err(err) = std::fs::rename(&temp, &path) {
            let _ = std::fs::remove_file(&temp);
            return Err(err);
        }
        Ok(())
    }

    /// Offer one envelope to the queue.
    ///
    /// The three dedupe scopes in one place: an id already queued
    /// ([`Enqueue::Duplicate`]), an id already delivered (the ledger), and an
    /// id the user declined or whose queued report expired unsent. Consent is
    /// applied here as well, so a caller
    /// cannot queue under [`Consent::Never`] by forgetting to check.
    pub fn enqueue(&mut self, envelope: CrashEnvelope) -> Enqueue {
        if envelope.bytes() > MAX_ENVELOPE_BYTES {
            return Enqueue::TooLarge;
        }
        if self.consent == Consent::Never {
            self.remember_declined(&envelope.id);
            return Enqueue::Suppressed;
        }
        if self.knows(&envelope.id) {
            return Enqueue::Duplicate;
        }
        if self.entries.len() >= MAX_QUEUE_ENTRIES {
            return Enqueue::Full;
        }
        self.entries.push(UploadEntry::from_envelope(envelope));
        Enqueue::Queued
    }

    /// Record that the user approved this id, and make it due now.
    pub fn grant(&mut self, id: &str, now_unix: u64) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        if entry.state != EntryState::AwaitingConsent {
            return false;
        }
        entry.state = EntryState::Pending;
        entry.next_attempt_at = now_unix;
        true
    }

    /// Give `id` one attempt now, even when this launch spent its budget.
    ///
    /// Settings → Crash report calls this for its "Try now" button. It buys
    /// exactly one attempt: the spent budget is lowered just enough for
    /// [`Self::due`] to pick the entry, and the outcome spends it again, so a
    /// click cannot turn into a request loop. An entry still waiting for
    /// consent is not touched — an unapproved report must never go on the
    /// wire — and the click ignores the backoff, because "now" is the point.
    pub fn retry_now(&mut self, id: &str, now_unix: u64) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        if entry.state != EntryState::Pending {
            return false;
        }
        entry.next_attempt_at = now_unix;
        if self.attempts_this_launch >= MAX_ATTEMPTS_PER_LAUNCH {
            self.attempts_this_launch = MAX_ATTEMPTS_PER_LAUNCH - 1;
        }
        true
    }

    /// The entry to attempt now, if any.
    ///
    /// Oldest-due first, one at a time, and nothing at all once this launch
    /// has made [`MAX_ATTEMPTS_PER_LAUNCH`] attempts or consent is
    /// [`Consent::Never`]. Entries waiting for consent are never due: an
    /// unapproved report must not be sent because a clock advanced.
    pub fn due(&self, now_unix: u64) -> Option<&UploadEntry> {
        if self.consent == Consent::Never || self.attempts_this_launch >= MAX_ATTEMPTS_PER_LAUNCH {
            return None;
        }
        self.entries
            .iter()
            .filter(|entry| {
                entry.state == EntryState::Pending && is_due(entry.next_attempt_at, now_unix)
            })
            .min_by(|left, right| {
                left.next_attempt_at
                    .cmp(&right.next_attempt_at)
                    .then(left.created_unix.cmp(&right.created_unix))
                    .then_with(|| left.id.cmp(&right.id))
            })
    }

    /// Whether this launch already made its attempts.
    ///
    /// [`UploadQueue::due`] answers `None` from now on, so a due report
    /// waits for the next launch, not for a moment: a caller that shows
    /// `next_attempt_at` must say so instead of a time that already
    /// passed.
    pub fn launch_budget_spent(&self) -> bool {
        self.attempts_this_launch >= MAX_ATTEMPTS_PER_LAUNCH
    }

    /// Record what the transport did with the entry `id`.
    ///
    /// A retry keeps the id — it is the idempotency key the service already
    /// answered for, or answers for on the next attempt — and only moves
    /// `next_attempt_at`. A delivery moves the entry to the ledger and drops
    /// the queued body. A rejection ends retries and drops the body, which is
    /// a duplicate: the crash record stays for the manual path.
    ///
    /// Only an outcome for a queued entry spends the per-launch budget: an
    /// id that is no longer queued made no request in this launch.
    pub fn record_outcome(&mut self, id: &str, outcome: &UploadOutcome, now_unix: u64) {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            // An orphaned in-flight id (the entry was dropped meanwhile, or a
            // transport from an earlier launch answered late) must not spend
            // one of the three attempts: this launch made no request for it.
            return;
        };
        self.attempts_this_launch = self.attempts_this_launch.saturating_add(1);
        match outcome {
            UploadOutcome::Delivered { url } => {
                let entry = self.entries.remove(index);
                self.ledger.push(LedgerEntry {
                    id: entry.id,
                    title: entry.title,
                    delivered_unix: now_unix,
                    url: url.clone(),
                });
                trim_start(&mut self.ledger, MAX_LEDGER_ENTRIES);
            }
            UploadOutcome::Retry { after } => {
                let entry = &mut self.entries[index];
                entry.attempts = entry.attempts.saturating_add(1);
                let step =
                    usize::from(entry.attempts.saturating_sub(1)).min(BACKOFF_SECONDS.len() - 1);
                let delay = match after {
                    Some(after) => after.as_secs(),
                    None => BACKOFF_SECONDS[step],
                };
                entry.next_attempt_at = now_unix.saturating_add(delay.min(MAX_BACKOFF_SECONDS));
            }
            UploadOutcome::Rejected { .. } => {
                // The queued copy goes: the crash record on disk is the
                // authoritative copy, and a second one has no purpose. The
                // entry leaves the queue as well, so a refused report frees
                // its slot instead of filling [`MAX_QUEUE_ENTRIES`] with dead
                // entries, and the id is remembered so the same crash is
                // never offered again.
                let entry = self.entries.remove(index);
                self.remember_declined(&entry.id);
            }
        }
    }

    /// The user declined this report: drop it and stop offering it.
    pub fn decline(&mut self, id: &str) {
        self.entries.retain(|entry| entry.id != id);
        self.remember_declined(id);
    }

    /// Set the consent decision, dropping queued bodies when it is `Never`.
    pub fn set_consent(&mut self, consent: Consent) {
        self.consent = consent;
        if consent == Consent::Never {
            self.clear_bodies();
        }
    }

    /// Drop every queued report body and end its attempts.
    ///
    /// Exactly what disabling telemetry does to pending events: the text goes
    /// now, not at the next attempt. The entries leave the queue too, so a
    /// disabled queue does not hold slots a new report needs, and their ids
    /// are remembered as declined, so enabling `Ask` again never offers a
    /// report that no longer has text. The crash record on disk is what
    /// still names the pending crash for the manual path.
    pub fn clear_bodies(&mut self) {
        let entries = std::mem::take(&mut self.entries);
        for entry in entries {
            self.remember_declined(&entry.id);
        }
    }

    /// Drop the queued reports older than [`MAX_QUEUE_AGE_SECONDS`].
    ///
    /// Expiry is about the text on disk: the body goes whether the report was
    /// offered, granted or never decided, and the entry leaves the queue so a
    /// dead report does not hold one of [`MAX_QUEUE_ENTRIES`] slots. The id is
    /// remembered as expired, not as declined, so a crash record that outlives
    /// its queued report cannot queue it again, and Settings can say the
    /// report expired unsent instead of implying a decision that never
    /// happened. The crash record itself is never touched here — it is the
    /// manual path's copy.
    ///
    /// A `created_unix` more than [`MAX_CLOCK_SKEW_SECONDS`] in the future is
    /// not an age at all — it is a clock that jumped — so the report expires
    /// instead of keeping its body until that timestamp plus a month. A skew
    /// inside the tolerance is treated like any other clock difference,
    /// exactly as [`Self::due`] treats a `next_attempt_at`.
    ///
    /// The core cannot know whether an attempt is running, so it drops the
    /// entry either way; a caller that owns the attempt should not call this
    /// while one is in flight, or the answer it is about to receive becomes
    /// orphaned. Returns whether anything was dropped, so a caller can
    /// persist.
    pub fn expire_stale(&mut self, now_unix: u64) -> bool {
        let mut expired = Vec::new();
        self.entries.retain(|entry| {
            let stale = is_stale(entry.created_unix, now_unix);
            if stale {
                expired.push(entry.id.clone());
            }
            !stale
        });
        for id in &expired {
            self.remember_expired(id);
        }
        !expired.is_empty()
    }

    /// The recorded consent decision.
    pub fn consent(&self) -> Consent {
        self.consent
    }

    /// The queued entries, oldest first.
    pub fn entries(&self) -> &[UploadEntry] {
        &self.entries
    }

    /// The delivered ids, oldest first.
    pub fn ledger(&self) -> &[LedgerEntry] {
        &self.ledger
    }

    /// The declined ids, oldest first.
    pub fn declined(&self) -> &[String] {
        &self.declined
    }

    /// The ids whose queued report expired unsent, oldest first.
    ///
    /// Kept apart from [`Self::declined`] so a caller can say a report expired
    /// instead of implying the user decided against it.
    pub fn expired(&self) -> &[String] {
        &self.expired
    }

    /// How many attempts this launch has made.
    pub fn attempts_this_launch(&self) -> u8 {
        self.attempts_this_launch
    }

    fn knows(&self, id: &str) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
            || self.ledger.iter().any(|entry| entry.id == id)
            || self.declined.iter().any(|known| known.as_str() == id)
            || self.expired.iter().any(|known| known.as_str() == id)
    }

    fn remember_declined(&mut self, id: &str) {
        if self.declined.iter().any(|known| known.as_str() == id) {
            return;
        }
        self.declined.push(id.to_owned());
        trim_start(&mut self.declined, MAX_DECLINED_IDS);
    }

    fn remember_expired(&mut self, id: &str) {
        if self.expired.iter().any(|known| known.as_str() == id) {
            return;
        }
        self.expired.push(id.to_owned());
        trim_start(&mut self.expired, MAX_EXPIRED_IDS);
    }

    fn from_state(state: StateFile) -> Self {
        let mut queue = Self {
            consent: state.consent,
            entries: Vec::new(),
            ledger: state.ledger,
            declined: state.declined,
            expired: state.expired,
            attempts_this_launch: 0,
        };
        // An older file can still hold an abandoned entry: it has no body and
        // no attempt left, so it must not take a slot in this launch either.
        for entry in state.entries {
            if entry.state == EntryState::Abandoned {
                queue.remember_declined(&entry.id);
            } else {
                queue.entries.push(entry);
            }
        }
        // A hand-edited file must not grow the queue past its bound. Newest
        // kept, like the crash records themselves.
        trim_start(&mut queue.ledger, MAX_LEDGER_ENTRIES);
        trim_start(&mut queue.declined, MAX_DECLINED_IDS);
        trim_start(&mut queue.expired, MAX_EXPIRED_IDS);
        trim_start(&mut queue.entries, MAX_QUEUE_ENTRIES);
        queue
    }
}

/// Whether a persisted `next_attempt_at` means "due".
///
/// A value more than [`MAX_CLOCK_SKEW_SECONDS`] ahead is treated as now: a
/// clock that jumped forwards must not park a report forever.
fn is_due(next_attempt_at: u64, now_unix: u64) -> bool {
    next_attempt_at <= now_unix || next_attempt_at > now_unix.saturating_add(MAX_CLOCK_SKEW_SECONDS)
}

/// Whether a queued report created at `created_unix` has expired at `now`.
///
/// Two cases: an age past [`MAX_QUEUE_AGE_SECONDS`], and a timestamp more
/// than [`MAX_CLOCK_SKEW_SECONDS`] in the future. The second is not an age —
/// a report cannot be that young — but a clock that jumped, and a timestamp
/// that cannot be trusted must not keep the body: the crash record stays for
/// the manual path. A skew inside the tolerance is an ordinary clock
/// difference, so a machine an hour ahead still gets its month.
fn is_stale(created_unix: u64, now_unix: u64) -> bool {
    created_unix > now_unix.saturating_add(MAX_CLOCK_SKEW_SECONDS)
        || now_unix.saturating_sub(created_unix) > MAX_QUEUE_AGE_SECONDS
}

/// Keep the newest `keep` entries, dropping the oldest.
fn trim_start<T>(entries: &mut Vec<T>, keep: usize) {
    if entries.len() > keep {
        let excess = entries.len() - keep;
        entries.drain(..excess);
    }
}

/// Normalize a platform report into one of [`PLATFORM_CODES`].
///
/// A build string (`Windows 11 (22631.1)`) must not leave the device, so
/// anything that is not exactly a code becomes `other`.
pub fn platform_code(raw: &str) -> String {
    let lowered = raw.trim().to_ascii_lowercase();
    if PLATFORM_CODES.contains(&lowered.as_str()) {
        return lowered;
    }
    "other".to_owned()
}

/// Keep only the characters a version may contain, truncated to `max`.
///
/// `app_version` comes from `CARGO_PKG_VERSION`, but a caller can pass
/// anything; a field a reviewer reads as a version should not become free
/// text, and a newline in it would break a hand-read file.
fn sanitize_token(raw: &str, max: usize) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
        .take(max)
        .collect()
}

/// Seconds since the Unix epoch, or 0 if the clock is before it.
fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A scratch directory that cleans itself up, so the tests never write
    /// into the user's real data directory.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let unique = format!(
                "rivulet-crash-upload-{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            );
            let path = std::env::temp_dir().join(unique.replace(['(', ')', ' '], "_"));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const VERSION: &str = "0.65.0-alpha.55";
    const TITLE: &str = "Crash report (panic) on v0.65.0-alpha.55";
    const HOME: &str = "/home/thouser";

    fn report(body: &str) -> crate::crash_report::CrashReport {
        crate::crash_report::CrashReport {
            body: body.to_owned(),
            title: TITLE.to_owned(),
            redacted_stream_urls: 1,
            redacted_home_paths: 2,
            has_crash: true,
        }
    }

    fn envelope(body: &str) -> CrashEnvelope {
        CrashEnvelope {
            id: CrashEnvelope::id_for(TITLE, body, VERSION),
            title: TITLE.to_owned(),
            body: body.to_owned(),
            app_version: VERSION.to_owned(),
            platform: "linux".to_owned(),
            created_unix: now_unix(),
            redacted_stream_urls: 0,
            redacted_home_paths: 0,
        }
    }

    fn envelope_numbered(index: usize) -> CrashEnvelope {
        let body = format!("## Crash report\n\ncrash number {index}\n");
        envelope(&body)
    }

    fn queued(body: &str) -> UploadQueue {
        let mut queue = UploadQueue::default();
        assert_eq!(queue.enqueue(envelope(body)), Enqueue::Queued);
        queue
    }

    /// The Settings button is the way out of a spent budget: exactly one
    /// extra attempt, never a reset of the cap.
    #[test]
    fn a_manual_retry_allows_one_attempt_after_the_budget_is_spent() {
        let now = 1_800_000_000;
        let mut queue = queued("## Crash report\n\nboom\n");
        let id = queue.entries()[0].id.clone();
        assert!(queue.grant(&id, now));

        let retry = UploadOutcome::Retry {
            after: Some(std::time::Duration::ZERO),
        };
        for _ in 0..MAX_ATTEMPTS_PER_LAUNCH {
            let due = queue.due(now).expect("an attempt must be due").id.clone();
            queue.record_outcome(&due, &retry, now);
        }
        assert!(queue.launch_budget_spent());
        assert!(
            queue.due(now).is_none(),
            "the cap must hold without a click"
        );

        assert!(queue.retry_now(&id, now));
        assert!(
            queue.due(now).is_some(),
            "the click must allow one more attempt"
        );
        let due = queue.due(now).expect("due after the click").id.clone();
        queue.record_outcome(&due, &retry, now);
        assert!(queue.launch_budget_spent());
        assert!(queue.due(now).is_none(), "one click must not reset the cap");
    }

    #[test]
    fn a_manual_retry_ignores_the_backoff_and_skips_a_pending_decision() {
        let now = 1_800_000_000;
        let mut queue = queued("## Crash report\n\nboom\n");
        let id = queue.entries()[0].id.clone();
        assert!(
            !queue.retry_now(&id, now),
            "a report waiting for consent must not be sent by a click"
        );
        assert!(queue.grant(&id, now));

        queue.record_outcome(
            &id,
            &UploadOutcome::Retry {
                after: Some(std::time::Duration::from_secs(3600)),
            },
            now,
        );
        assert!(queue.due(now).is_none(), "the backoff must hold");
        assert!(queue.retry_now(&id, now));
        assert!(
            queue.entries()[0].is_due(now),
            "the click must make the entry due now, not after the backoff"
        );
        assert!(queue.due(now).is_some());
    }

    #[test]
    fn the_id_is_stable_for_the_same_crash() {
        let first = CrashEnvelope::from_report(
            &report("## Crash report\n\nboom\n"),
            VERSION,
            "linux",
            Some(Path::new(HOME)),
            1_790_000_000,
        )
        .expect("envelope");
        let second = CrashEnvelope::from_report(
            &report("## Crash report\n\nboom\n"),
            VERSION,
            "linux",
            Some(Path::new(HOME)),
            1_790_001_000,
        )
        .expect("envelope");
        assert_eq!(first.id, second.id, "a crash loop must produce one id");
        assert_eq!(first.id.len(), 64);
        assert!(
            first.id.chars().all(|c| c.is_ascii_hexdigit()),
            "the id must be lowercase hex: {}",
            first.id
        );
    }

    #[test]
    fn the_id_depends_on_the_text_and_the_version() {
        let base = CrashEnvelope::id_for(TITLE, "boom", VERSION);
        assert_ne!(base, CrashEnvelope::id_for(TITLE, "other", VERSION));
        assert_ne!(
            base,
            CrashEnvelope::id_for(TITLE, "boom", "0.65.0-alpha.56")
        );
        assert_ne!(base, CrashEnvelope::id_for("other", "boom", VERSION));
    }

    #[test]
    fn the_length_prefixes_keep_adjacent_text_apart() {
        // Without the length prefixes both pairs hash the same bytes, and two
        // different crashes would collapse into one report.
        assert_ne!(
            CrashEnvelope::id_for("ab", "c", VERSION),
            CrashEnvelope::id_for("a", "bc", VERSION),
        );
    }

    #[test]
    fn the_envelope_scrubs_the_report_a_second_time() {
        let envelope = CrashEnvelope::from_report(
            &report(&format!(
                "## Crash report\n\nat {HOME}/src/main.rs\nrtmp://live/SUPERSECRET\n"
            )),
            VERSION,
            "linux",
            Some(Path::new(HOME)),
            1_790_000_000,
        )
        .expect("envelope");
        assert!(!envelope.body.contains("thouser"), "{}", envelope.body);
        assert!(!envelope.body.contains("SUPERSECRET"), "{}", envelope.body);
        assert!(envelope.body.contains("<user>"), "{}", envelope.body);
        // The counts describe the report header, which is what the user saw.
        assert_eq!(envelope.redacted_stream_urls, 1);
        assert_eq!(envelope.redacted_home_paths, 2);
    }

    #[test]
    fn the_envelope_json_has_exactly_the_eight_expected_fields() {
        let envelope = CrashEnvelope::from_report(
            &report("## Crash report\n\nboom\n"),
            VERSION,
            "linux",
            None,
            1_790_000_000,
        )
        .expect("envelope");
        let json: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&envelope).expect("serialize"))
                .expect("parse");
        let mut keys: Vec<&str> = json
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "app_version",
                "body",
                "created_unix",
                "id",
                "platform",
                "redacted_home_paths",
                "redacted_stream_urls",
                "title",
            ],
            "a new field in the envelope is a new privacy decision: {json}"
        );
    }

    #[test]
    fn a_build_string_never_becomes_the_platform_code() {
        assert_eq!(platform_code("Windows 11 (22631.1)"), "other");
        assert_eq!(platform_code("windows"), "windows");
        assert_eq!(platform_code(" Linux "), "linux");
        assert_eq!(platform_code("macos"), "macos");
        assert_eq!(platform_code(""), "other");
        for code in PLATFORM_CODES {
            assert_eq!(platform_code(code), code);
        }
    }

    #[test]
    fn a_version_token_cannot_carry_free_text() {
        assert_eq!(
            sanitize_token("0.65.0-alpha.55", MAX_VERSION_CHARS),
            "0.65.0-alpha.55"
        );
        assert_eq!(
            sanitize_token("0.65.0\nboom", MAX_VERSION_CHARS),
            "0.65.0boom"
        );
        assert_eq!(
            sanitize_token(&"1".repeat(100), MAX_VERSION_CHARS).len(),
            32
        );
    }

    #[test]
    fn an_oversize_report_is_refused_before_it_is_queued() {
        let huge = "x".repeat(MAX_ENVELOPE_BYTES);
        assert!(
            CrashEnvelope::from_report(&report(&huge), VERSION, "linux", None, 0).is_none(),
            "an over-size envelope must never be built"
        );
        let mut queue = UploadQueue::default();
        assert_eq!(queue.enqueue(envelope(&huge)), Enqueue::TooLarge);
        assert!(queue.entries().is_empty());
    }

    #[test]
    fn a_report_without_text_is_refused() {
        assert!(CrashEnvelope::from_report(&report("   "), VERSION, "linux", None, 0).is_none());
        let mut empty_title = report("## Crash report\n\nboom\n");
        empty_title.title = " ".to_owned();
        assert!(CrashEnvelope::from_report(&empty_title, VERSION, "linux", None, 0).is_none());
        assert!(
            CrashEnvelope::from_report(&report("## Crash report\n\nboom\n"), "", "linux", None, 0)
                .is_none(),
            "an envelope without a version cannot be deduped"
        );
    }

    #[test]
    fn the_same_crash_is_queued_once() {
        let mut queue = UploadQueue::default();
        assert_eq!(queue.enqueue(envelope("same")), Enqueue::Queued);
        assert_eq!(queue.enqueue(envelope("same")), Enqueue::Duplicate);
        assert_eq!(queue.entries().len(), 1, "one entry per id, not per launch");
    }

    #[test]
    fn a_declined_id_is_not_offered_again() {
        let mut queue = queued("declined");
        let id = queue.entries()[0].id.clone();
        queue.decline(&id);
        assert!(queue.entries().is_empty());
        assert_eq!(queue.declined(), [id.clone()].as_slice());
        assert_eq!(queue.enqueue(envelope("declined")), Enqueue::Duplicate);
    }

    #[test]
    fn consent_never_suppresses_the_queue_and_drops_the_bodies() {
        let mut queue = queued("never");
        let id = queue.entries()[0].id.clone();
        queue.set_consent(Consent::Never);
        assert_eq!(queue.consent(), Consent::Never);
        assert!(
            queue.entries().is_empty(),
            "Never must drop the queued report text and its entry immediately"
        );
        assert_eq!(queue.declined(), [id.clone()].as_slice());
        assert_eq!(queue.due(1_790_000_000), None);
        assert_eq!(queue.enqueue(envelope("later")), Enqueue::Suppressed);
        assert_eq!(queue.entries().len(), 0);
    }

    #[test]
    fn asking_again_after_never_never_offers_a_body_less_report() {
        // `Never` drops the body and marks the entry abandoned. Asking again
        // must not resurrect a decision from an entry that no longer has a
        // report: the dialog may only offer what could actually be sent.
        let mut queue = queued("never-then-ask");
        let id = queue.entries()[0].id.clone();
        queue.set_consent(Consent::Never);
        queue.set_consent(Consent::Ask);
        assert_eq!(queue.consent(), Consent::Ask);
        assert!(
            queue.entries().is_empty(),
            "a report without text must not keep a queue slot"
        );
        assert_eq!(queue.declined(), [id].as_slice());
        assert_eq!(queue.due(1_790_000_000), None);
    }

    #[test]
    fn nothing_is_due_before_consent_is_recorded() {
        let queue = queued("consent");
        assert_eq!(
            queue.due(1_790_000_000),
            None,
            "an unapproved report must never be sent"
        );
    }

    #[test]
    fn granting_consent_makes_the_entry_due() {
        let mut queue = queued("grant");
        let id = queue.entries()[0].id.clone();
        assert!(queue.grant(&id, 1_790_000_000));
        assert_eq!(queue.entries()[0].state, EntryState::Pending);
        let due = queue.due(1_790_000_000).expect("due after consent");
        assert_eq!(due.id, id);
        assert!(
            !queue.grant(&id, 1_790_000_000),
            "granting twice must not restart a pending entry"
        );
    }

    #[test]
    fn a_retry_keeps_the_id_and_grows_the_backoff() {
        let mut queue = queued("retry");
        let id = queue.entries()[0].id.clone();
        queue.grant(&id, 1_000);

        queue.record_outcome(&id, &UploadOutcome::Retry { after: None }, 1_000);
        assert_eq!(queue.entries()[0].attempts, 1);
        assert_eq!(
            queue.entries()[0].next_attempt_at,
            1_000 + BACKOFF_SECONDS[0]
        );
        assert_eq!(
            queue.entries()[0].id,
            id,
            "the id is the idempotency key: a retry must not recompute it"
        );
        assert_eq!(queue.due(1_000), None, "the entry is not due yet");

        queue.record_outcome(&id, &UploadOutcome::Retry { after: None }, 1_030);
        assert_eq!(queue.entries()[0].attempts, 2);
        assert_eq!(
            queue.entries()[0].next_attempt_at,
            1_030 + BACKOFF_SECONDS[1]
        );

        queue.record_outcome(&id, &UploadOutcome::Retry { after: None }, 1_150);
        assert_eq!(queue.entries()[0].attempts, 3);
        assert_eq!(
            queue.entries()[0].next_attempt_at,
            1_150 + BACKOFF_SECONDS[2]
        );
    }

    #[test]
    fn a_retry_after_override_wins_but_is_clamped() {
        let mut queue = queued("override");
        let id = queue.entries()[0].id.clone();
        queue.grant(&id, 1_000);

        queue.record_outcome(
            &id,
            &UploadOutcome::Retry {
                after: Some(Duration::from_secs(5)),
            },
            1_000,
        );
        assert_eq!(queue.entries()[0].next_attempt_at, 1_005);

        queue.record_outcome(
            &id,
            &UploadOutcome::Retry {
                after: Some(Duration::from_secs(3_600)),
            },
            1_005,
        );
        assert_eq!(
            queue.entries()[0].next_attempt_at,
            1_005 + MAX_BACKOFF_SECONDS,
            "a Retry-After must be clamped, not trusted"
        );
    }

    #[test]
    fn a_delivery_moves_the_entry_to_the_ledger_and_drops_the_body() {
        let dir = TempDir::new("delivered");
        let mut queue = queued("delivered");
        let id = queue.entries()[0].id.clone();
        queue.grant(&id, 1_000);
        queue.record_outcome(
            &id,
            &UploadOutcome::Delivered {
                url: "https://example.invalid/crash/1".to_owned(),
            },
            1_100,
        );
        assert!(queue.entries().is_empty(), "a delivered report is not due");
        assert_eq!(queue.ledger().len(), 1);
        assert_eq!(queue.ledger()[0].id, id);
        assert_eq!(
            queue.ledger()[0].title,
            TITLE,
            "the settings list labels a row with the report title"
        );
        assert_eq!(queue.ledger()[0].url, "https://example.invalid/crash/1");

        queue.save(dir.path()).expect("save");
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("## Crash report"),
            "the delivered body must be dropped from the queue file: {raw}"
        );

        let mut reloaded = UploadQueue::load(dir.path());
        assert_eq!(reloaded.enqueue(envelope("delivered")), Enqueue::Duplicate);
        assert_eq!(reloaded.ledger(), queue.ledger());
    }

    #[test]
    fn an_older_ledger_entry_without_a_title_shows_its_host() {
        // The ledger gained the title after releases shipped a ledger
        // without it, so an older file still has to load: its row falls
        // back to the host instead of showing an empty label.
        let dir = TempDir::new("ledger-title");
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            serde_json::json!({
                "version": 1,
                "consent": "ask",
                "entries": [],
                "ledger": [{
                    "id": "9f2c4b1a7d3e",
                    "delivered_unix": 1_100,
                    "url": "https://example.invalid/report/1",
                }],
                "declined": [],
            })
            .to_string(),
        )
        .expect("seed the queue file");
        let queue = UploadQueue::load(dir.path());
        assert_eq!(queue.ledger().len(), 1, "an older ledger must load");
        assert_eq!(queue.ledger()[0].title, "");
        assert_eq!(queue.ledger()[0].host(), "example.invalid");
    }

    #[test]
    fn only_an_https_link_may_be_copied_or_opened() {
        let entry = |url: &str| LedgerEntry {
            id: "9f2c4b1a7d3e".to_owned(),
            title: TITLE.to_owned(),
            delivered_unix: 1_100,
            url: url.to_owned(),
        };
        assert!(entry("https://example.invalid/report/1").is_https());
        for rejected in [
            "http://example.invalid/report/1",
            "HTTPS://example.invalid/report/1",
            "file:///C:/Windows/System32/calc.exe",
            r"C:\Windows\System32\calc.exe",
            "/usr/bin/true",
            "javascript:alert(1)",
            "",
        ] {
            assert!(
                !entry(rejected).is_https(),
                "a stored {rejected:?} must never be opened or copied as a link"
            );
        }
    }

    #[test]
    fn the_host_of_a_url_is_the_part_a_row_shows() {
        assert_eq!(
            host_of("https://example.invalid/report/1"),
            "example.invalid"
        );
        assert_eq!(
            host_of("https://example.invalid:8443/report"),
            "example.invalid:8443"
        );
        assert_eq!(host_of("example.invalid/report"), "example.invalid");
        assert_eq!(
            host_of("https://example.invalid?report=1"),
            "example.invalid"
        );
        assert_eq!(host_of("https://example.invalid#top"), "example.invalid");
        assert_eq!(host_of(""), "");
    }

    #[test]
    fn a_rejection_ends_retries_without_persisting_the_reason() {
        let dir = TempDir::new("rejected");
        let mut queue = queued("rejected");
        let id = queue.entries()[0].id.clone();
        queue.grant(&id, 1_000);
        queue.record_outcome(
            &id,
            &UploadOutcome::Rejected {
                reason: "413 payload too large".to_owned(),
            },
            1_000,
        );
        assert!(
            queue.entries().is_empty(),
            "a rejection leaves the queue, so it cannot take a slot"
        );
        assert_eq!(queue.declined(), [id.clone()].as_slice());
        assert_eq!(queue.due(1_000_000), None, "a rejection is terminal");

        queue.save(dir.path()).expect("save");
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("413 payload too large"),
            "transport-supplied text must not be persisted: {raw}"
        );
    }

    #[test]
    fn an_abandoned_entry_from_an_older_file_is_not_queued_again() {
        let dir = TempDir::new("abandoned-file");
        let mut queue = queued("abandoned");
        let id = queue.entries()[0].id.clone();
        queue.entries[0].state = EntryState::Abandoned;
        queue.entries[0].body.clear();
        queue.save(dir.path()).expect("save");
        let reloaded = UploadQueue::load(dir.path());
        assert!(
            reloaded.entries().is_empty(),
            "an abandoned entry must not take a queue slot"
        );
        assert_eq!(reloaded.declined(), [id].as_slice());
    }

    #[test]
    fn a_queued_report_expires_after_thirty_days() {
        let dir = TempDir::new("expiry");
        let mut queue = queued("expires");
        let id = queue.entries()[0].id.clone();
        let created = queue.entries()[0].created_unix;

        assert!(
            !queue.expire_stale(created.saturating_add(MAX_QUEUE_AGE_SECONDS)),
            "thirty days is the deadline, not the first expired second"
        );
        assert_eq!(queue.entries().len(), 1);

        assert!(queue.expire_stale(created.saturating_add(MAX_QUEUE_AGE_SECONDS + 1)));
        assert!(
            queue.entries().is_empty(),
            "the queued text must go, so it cannot hold a slot or be sent"
        );
        assert_eq!(queue.expired(), [id.clone()].as_slice());
        assert!(
            queue.declined().is_empty(),
            "an expiry is not a decline: the user decided nothing"
        );
        assert_eq!(
            queue.due(created.saturating_add(MAX_QUEUE_AGE_SECONDS + 1)),
            None
        );

        queue.save(dir.path()).expect("save");
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("\"body\": \"expires\""),
            "an expired body must not stay in the queue file: {raw}"
        );
        assert_eq!(
            queue.enqueue(envelope("expires")),
            Enqueue::Duplicate,
            "the crash record that outlives the queue must not put it back"
        );
    }

    #[test]
    fn a_crash_time_in_the_future_does_not_keep_the_body_forever() {
        // An age cannot be negative: a timestamp beyond the tolerated skew is
        // a clock that jumped, not a young report, and it must not keep the
        // body until that timestamp plus a month.
        let mut queue = queued("future-clock");
        let id = queue.entries()[0].id.clone();
        let seen = queue.entries()[0].created_unix;

        // A skew inside the tolerance is an ordinary clock difference.
        queue.entries[0].created_unix = seen.saturating_add(3_600);
        assert!(
            !queue.expire_stale(seen),
            "an hour ahead is still a report from now, not an expiry"
        );

        // A year ahead is not: the report expires instead of never.
        queue.entries[0].created_unix = seen.saturating_add(365 * 24 * 60 * 60);
        assert!(queue.expire_stale(seen));
        assert!(queue.entries().is_empty());
        assert_eq!(queue.expired(), [id].as_slice());
        assert!(queue.declined().is_empty());
    }

    #[test]
    fn loading_expires_a_body_past_its_month_and_rewrites_the_file() {
        let dir = TempDir::new("expiry-load");
        let mut queue = queued("old");
        let id = queue.entries()[0].id.clone();
        queue.entries[0].created_unix = now_unix().saturating_sub(MAX_QUEUE_AGE_SECONDS + 1);
        queue.save(dir.path()).expect("save");

        let loaded = UploadQueue::load(dir.path());
        assert!(
            loaded.entries().is_empty(),
            "a month-old body must not be loadable into the queue"
        );
        assert_eq!(loaded.expired(), [id].as_slice());
        assert!(
            loaded.declined().is_empty(),
            "loading an expiry must not record a decline"
        );
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("\"body\": \"old\""),
            "loading must persist the shorter file, not only drop it in memory: {raw}"
        );
    }

    #[test]
    fn a_refused_report_frees_its_queue_slot() {
        let mut queue = UploadQueue::default();
        let mut ids = Vec::new();
        for index in 0..MAX_QUEUE_ENTRIES {
            let envelope = envelope_numbered(index);
            ids.push(envelope.id.clone());
            assert_eq!(queue.enqueue(envelope), Enqueue::Queued);
        }
        assert_eq!(
            queue.enqueue(envelope_numbered(MAX_QUEUE_ENTRIES)),
            Enqueue::Full,
            "the queue is bounded while its reports are alive"
        );
        for id in &ids {
            queue.record_outcome(
                id,
                &UploadOutcome::Rejected {
                    reason: "413 payload too large".to_owned(),
                },
                1_000,
            );
        }
        assert!(
            queue.entries().is_empty(),
            "refused reports leave no entries"
        );
        assert_eq!(queue.declined().len(), ids.len());
        assert_eq!(
            queue.enqueue(envelope_numbered(MAX_QUEUE_ENTRIES)),
            Enqueue::Queued,
            "sixteen refusals must not leave the queue full"
        );
    }

    #[test]
    fn a_launch_makes_at_most_three_attempts() {
        let mut queue = queued("attempts");
        let id = queue.entries()[0].id.clone();
        queue.grant(&id, 0);
        assert!(
            !queue.launch_budget_spent(),
            "the launch still has attempts"
        );
        for attempt in 0..MAX_ATTEMPTS_PER_LAUNCH {
            let now = 1_000 * u64::from(attempt + 1);
            let due = queue.due(now).expect("due while attempts remain");
            assert_eq!(due.id, id);
            queue.record_outcome(&id, &UploadOutcome::Retry { after: None }, now);
            assert_eq!(queue.attempts_this_launch(), attempt + 1);
        }
        assert_eq!(
            queue.due(1_000_000),
            None,
            "a crash loop must not hammer the service"
        );
        assert!(
            queue.launch_budget_spent(),
            "a caller must be able to say the next launch tries again"
        );
        // The entry survives, so the next launch tries again.
        assert_eq!(queue.entries().len(), 1);
    }

    #[test]
    fn an_orphaned_outcome_does_not_spend_the_attempt_budget() {
        let mut queue = queued("orphaned");
        let id = queue.entries()[0].id.clone();
        // A transport from an earlier launch answers for an id that is no
        // longer queued (the entry was dropped meanwhile): it must not spend
        // one of the three attempts, since this launch made no request.
        for _ in 0..10 {
            queue.record_outcome("unknown", &UploadOutcome::Retry { after: None }, 1_000);
        }
        assert_eq!(queue.attempts_this_launch(), 0);
        queue.grant(&id, 1_000);
        assert!(
            queue.due(1_000).is_some(),
            "the budget must still allow the queued report"
        );
        queue.record_outcome(&id, &UploadOutcome::Retry { after: None }, 1_000);
        assert_eq!(
            queue.attempts_this_launch(),
            1,
            "an outcome for a queued entry still counts"
        );
    }

    #[test]
    fn clock_skew_does_not_park_a_report_forever() {
        let mut queue = queued("skew");
        let id = queue.entries()[0].id.clone();
        queue.grant(&id, 0);
        queue.record_outcome(&id, &UploadOutcome::Retry { after: None }, 0);
        queue.entries[0].next_attempt_at = MAX_CLOCK_SKEW_SECONDS + 1;
        assert!(
            queue.due(0).is_some(),
            "a clock that jumped forwards must be treated as now"
        );

        queue.entries[0].next_attempt_at = 60;
        assert!(
            !queue.entries()[0].is_due(0),
            "a normal backoff is still respected"
        );
        assert!(queue.entries()[0].is_due(60));
        assert_eq!(queue.due(0), None, "a normal backoff is still respected");
        assert_eq!(queue.due(60).map(|entry| entry.id.clone()), Some(id));
    }

    #[test]
    fn the_oldest_due_entry_is_served_first() {
        let mut queue = UploadQueue::default();
        queue.enqueue(envelope("first"));
        queue.enqueue(envelope("second"));
        let first = queue.entries()[0].id.clone();
        let second = queue.entries()[1].id.clone();
        queue.grant(&first, 0);
        queue.grant(&second, 0);
        queue.entries[0].next_attempt_at = 5;
        queue.entries[1].next_attempt_at = 2;
        assert_eq!(
            queue.due(10).map(|entry| entry.id.clone()),
            Some(second.clone())
        );
        queue.record_outcome(
            &second,
            &UploadOutcome::Rejected {
                reason: String::new(),
            },
            10,
        );
        assert_eq!(queue.due(10).map(|entry| entry.id.clone()), Some(first));
    }

    #[test]
    fn the_queue_is_bounded() {
        let mut queue = UploadQueue::default();
        for index in 0..MAX_QUEUE_ENTRIES {
            assert_eq!(queue.enqueue(envelope_numbered(index)), Enqueue::Queued);
        }
        assert_eq!(queue.enqueue(envelope_numbered(99)), Enqueue::Full);
        assert_eq!(queue.entries().len(), MAX_QUEUE_ENTRIES);
    }

    #[test]
    fn the_ledger_is_bounded() {
        let mut queue = UploadQueue::default();
        for index in 0..MAX_LEDGER_ENTRIES + 8 {
            let envelope = envelope_numbered(index);
            let id = envelope.id.clone();
            assert_eq!(queue.enqueue(envelope), Enqueue::Queued);
            queue.record_outcome(
                &id,
                &UploadOutcome::Delivered {
                    url: format!("https://example.invalid/crash/{index}"),
                },
                1_000 + index as u64,
            );
        }
        assert_eq!(queue.ledger().len(), MAX_LEDGER_ENTRIES);
        assert_eq!(
            queue.ledger().last().map(|entry| entry.url.clone()),
            Some(format!(
                "https://example.invalid/crash/{}",
                MAX_LEDGER_ENTRIES + 7
            )),
            "the newest deliveries must survive"
        );
    }

    #[test]
    fn the_queue_round_trips_through_disk() {
        let dir = TempDir::new("roundtrip");
        let mut queue = UploadQueue::default();
        queue.set_consent(Consent::Ask);
        queue.enqueue(envelope("first"));
        queue.enqueue(envelope("second"));
        let id = queue.entries()[1].id.clone();
        queue.grant(&id, 1_000);
        queue.record_outcome(&id, &UploadOutcome::Retry { after: None }, 1_000);
        queue.save(dir.path()).expect("save");

        let loaded = UploadQueue::load(dir.path());
        assert_eq!(loaded.consent(), Consent::Ask);
        assert_eq!(loaded.entries(), queue.entries());
        assert_eq!(loaded.ledger(), queue.ledger());
        assert_eq!(loaded.declined(), queue.declined());
        assert_eq!(loaded.expired(), queue.expired());
        assert_eq!(
            loaded.attempts_this_launch(),
            0,
            "the per-launch budget must not be inherited from a file"
        );
    }

    #[test]
    fn an_expiry_is_not_a_decline_in_the_file() {
        let dir = TempDir::new("expired-declined");
        let mut queue = queued("expired-declined");
        let id = queue.entries()[0].id.clone();
        let created = queue.entries()[0].created_unix;

        queue.decline("declined-on-purpose");
        queue.entries[0].created_unix = created.saturating_sub(MAX_QUEUE_AGE_SECONDS + 1);
        assert!(queue.expire_stale(created));

        assert_eq!(queue.declined(), ["declined-on-purpose"].as_slice());
        assert_eq!(queue.expired(), [id.clone()].as_slice());
        assert_eq!(
            queue.enqueue(envelope("expired-declined")),
            Enqueue::Duplicate,
            "an expired report must not be queued again"
        );

        queue.save(dir.path()).expect("save");
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            raw.contains("\"expired\""),
            "the file must name the expiry, not fold it into `declined`: {raw}"
        );
        let loaded = UploadQueue::load(dir.path());
        assert_eq!(loaded.declined(), ["declined-on-purpose"].as_slice());
        assert_eq!(loaded.expired(), [id].as_slice());
    }

    #[test]
    fn a_queue_file_without_the_expired_ids_still_loads() {
        // The field is new: a file from before it keeps its declines and loads
        // with an empty expiry list instead of being treated as corrupt.
        let dir = TempDir::new("legacy-expired");
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            r#"{"version":1,"consent":"ask","entries":[],"ledger":[],"declined":["abc"]}"#,
        )
        .expect("write the older file");
        let queue = UploadQueue::load(dir.path());
        assert_eq!(queue.declined(), ["abc"].as_slice());
        assert!(queue.expired().is_empty());
        assert_eq!(queue.consent(), Consent::Ask);
    }

    #[test]
    fn a_missing_file_is_an_empty_queue() {
        let missing = std::env::temp_dir().join("rivulet-crash-upload-does-not-exist-xyz");
        let queue = UploadQueue::load(&missing);
        assert_eq!(queue, UploadQueue::default());
        assert_eq!(queue.consent(), Consent::Ask);
    }

    #[test]
    fn an_unknown_version_loads_empty_and_leaves_the_file() {
        let dir = TempDir::new("unknown-version");
        let path = dir.path().join(STATE_FILE_NAME);
        let raw = r#"{"version":2,"consent":"ask","entries":[{"id":"aa","title":"t","body":"b"}]}"#;
        std::fs::write(&path, raw).expect("write");

        let queue = UploadQueue::load(dir.path());
        assert!(
            queue.entries().is_empty(),
            "an unknown format must fail closed"
        );
        assert_eq!(queue.due(1_790_000_000), None);
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            raw,
            "an unknown version must leave the file untouched"
        );
    }

    #[test]
    fn a_corrupt_file_is_set_aside_and_the_queue_starts_empty() {
        let dir = TempDir::new("corrupt");
        let path = dir.path().join(STATE_FILE_NAME);
        std::fs::write(&path, "{ this is not json").expect("write");

        let queue = UploadQueue::load(dir.path());
        assert!(queue.entries().is_empty());
        assert!(!path.exists(), "the unreadable file must be moved aside");
        let aside = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .any(|name| name.starts_with(&format!("{STATE_FILE_NAME}.corrupt-")));
        assert!(aside, "the report body must never be deleted by a parser");
    }

    #[test]
    fn declining_drops_the_body_from_the_queue_file() {
        let dir = TempDir::new("delete");
        let declined = envelope("## Crash report\n\nboom at /home/thouser/src/main.rs\n");
        let mut queue = UploadQueue::default();
        assert_eq!(queue.enqueue(declined.clone()), Enqueue::Queued);
        let id = queue.entries()[0].id.clone();
        queue.decline(&id);
        queue.save(dir.path()).expect("save");
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("boom at"),
            "a declined report must not stay on disk in the queue: {raw}"
        );
        let mut reloaded = UploadQueue::load(dir.path());
        assert_eq!(reloaded.enqueue(declined), Enqueue::Duplicate);
    }

    #[test]
    fn saving_creates_a_missing_directory() {
        let dir = TempDir::new("create-dir");
        let nested = dir.path().join("crashes");
        UploadQueue::default().save(&nested).expect("save");
        assert!(nested.join(STATE_FILE_NAME).exists());
    }

    #[test]
    fn an_outcome_for_an_unknown_id_changes_nothing() {
        let mut queue = queued("unknown");
        let before = queue.clone();
        queue.record_outcome(
            "does-not-exist",
            &UploadOutcome::Delivered {
                url: "https://example.invalid/crash/1".to_owned(),
            },
            1_000,
        );
        assert_eq!(queue.entries(), before.entries());
        assert!(queue.ledger().is_empty());
    }
}
