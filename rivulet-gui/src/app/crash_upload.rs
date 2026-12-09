//! Deferred crash-report upload: the consent dialog and the worker.
//!
//! The core half lives in [`rivulet_core::crash_upload`]: the envelope, the
//! queue and its policy. This module is the GUI half — it owns the persisted
//! queue file next to the crash records, shows the consent dialog, and runs
//! one attempt at a time on a background thread.
//!
//! Inert unless the build compiled an endpoint in:
//! [`CrashUploadHost::install_transport`] is called from `RivuletApp::new` with
//! [`rivulet_core::crash_upload_http::HttpCrashUploadTransport`] only when
//! `RIVULET_CRASH_UPLOAD_URL` was set at build time, and without a transport
//! there is **no dialog** — asking for permission to send something that cannot
//! be sent is worse than silence. The tests below are the other place a
//! transport exists: they drive a fake one.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use eframe::egui;
use rivulet_core::crash_upload::MAX_CLOCK_SKEW_SECONDS;
use rivulet_core::{
    Consent, CrashEnvelope, CrashUploadTransport, Enqueue, EntryState, UploadOutcome, UploadQueue,
};

use super::{now_unix, RivuletApp};

/// One finished attempt, handed from the worker thread to the UI thread.
struct Attempt {
    /// The queue id the outcome belongs to (the idempotency key).
    id: String,
    /// What the transport did.
    outcome: UploadOutcome,
}

/// The transport, shared with the worker thread for the duration of an attempt.
///
/// Shared instead of moved into the thread: the host keeps its transport even
/// when a thread cannot be started, and a panic inside `upload` is caught in
/// the worker, never in the frame loop.
type SharedTransport = Arc<Mutex<Box<dyn CrashUploadTransport + Send>>>;

/// How long one attempt may run before the worker counts as lost.
///
/// The transport has its own timeouts, but a sender that never returns
/// would park the report for the rest of the launch: the host would hold an
/// `in_flight` id that no frame can clear, and the queue would look stuck
/// without a row saying why.
const ATTEMPT_DEADLINE_SECONDS: u64 = 60;

/// The redacted report the consent dialog offers, exactly as it would be sent.
#[derive(Debug, Clone)]
pub(crate) struct ConsentDialog {
    /// The queue id the decision belongs to.
    pub(crate) id: String,
    /// The redacted body, byte for byte what a transport would receive.
    pub(crate) body: String,
    /// Size of the serialized envelope in bytes.
    pub(crate) bytes: usize,
    /// Stream URLs the report replaced.
    pub(crate) redacted_stream_urls: usize,
    /// Home paths the report replaced.
    pub(crate) redacted_home_paths: usize,
}

/// What the last finished attempt did, for the app's status line.
#[derive(Debug, Clone)]
pub(crate) enum CrashUploadEvent {
    /// Stored by the service.
    Delivered {
        /// Where the service stored it.
        url: String,
    },
    /// Transient: scheduled again, without asking again.
    Retry,
    /// Refused for good: the report stays local.
    ///
    /// The reason is not part of the event: the host keeps it for the
    /// Settings section, and the app only drops its one-shot status.
    Rejected,
}

/// The GUI half of the deferred upload: the persisted queue, the consent
/// dialog and one worker slot.
///
/// Pure logic except [`UploadQueue::load`] and [`UploadQueue::save`], so the
/// tests drive it without a window, and a launch never blocks the frame loop
/// on network I/O.
#[derive(Default)]
pub(crate) struct CrashUploadHost {
    /// The persisted queue: entries, consent, ledger and backoff state.
    queue: UploadQueue,
    /// The crash-record directory the queue file lives in.
    directory: PathBuf,
    /// The installed transport, if any (none in a shipped build).
    transport: Option<SharedTransport>,
    /// The dialog currently offered, if any.
    dialog: Option<ConsentDialog>,
    /// The id of the attempt running on the worker thread.
    in_flight: Option<String>,
    /// When that attempt started, for [`ATTEMPT_DEADLINE_SECONDS`].
    in_flight_started: Option<u64>,
    /// The worker's result channel for that attempt.
    rx: Option<Receiver<Attempt>>,
    /// The last finished attempt, until the app takes it.
    event: Option<CrashUploadEvent>,
    /// Why the service refused the last report, until the next refusal.
    ///
    /// In memory only: the reason is text the transport supplied, and the
    /// rule that it never reaches the disk still holds. Settings → Crash
    /// report shows it, so a refusal is not a one-shot status line.
    last_rejection: Option<String>,
    /// Whether the previous crash was already offered in this launch.
    offered: bool,
}

impl CrashUploadHost {
    /// Load the queue next to the crash records.
    ///
    /// A missing file is an empty queue; a corrupt or unknown one loads empty
    /// and uploads nothing (failing closed is the core's decision, and this
    /// only passes the directory on).
    pub(crate) fn load(directory: PathBuf) -> Self {
        let queue = UploadQueue::load(&directory);
        Self {
            queue,
            directory,
            ..Self::default()
        }
    }

    /// Install the transport that attempts send through.
    ///
    /// Called by step 4 (the reviewed sender) and by the tests (a fake). Until
    /// then no dialog is offered.
    pub(crate) fn install_transport(&mut self, transport: Box<dyn CrashUploadTransport + Send>) {
        self.transport = Some(Arc::new(Mutex::new(transport)));
    }

    /// Whether a transport is installed. The dialog is offered only then.
    pub(crate) fn has_transport(&self) -> bool {
        self.transport.is_some()
    }

    /// Whether the previous crash was already offered in this launch.
    pub(crate) fn offered(&self) -> bool {
        self.offered
    }

    /// Offer one envelope to the queue, saving the file when it is queued.
    ///
    /// The first offer of a launch marks the launch as answered: a second
    /// offer would ask about the same crash again after the decision.
    pub(crate) fn offer(&mut self, envelope: CrashEnvelope) -> Enqueue {
        self.offered = true;
        let enqueued = self.queue.enqueue(envelope);
        if enqueued == Enqueue::Queued {
            self.save();
        }
        enqueued
    }

    /// The dialog currently offered, if any.
    pub(crate) fn dialog(&self) -> Option<&ConsentDialog> {
        self.dialog.as_ref()
    }

    /// Why the service refused the last report, until the next refusal.
    pub(crate) fn last_rejection(&self) -> Option<&str> {
        self.last_rejection.as_deref()
    }

    /// The id of the attempt running right now, if any.
    pub(crate) fn in_flight(&self) -> Option<&str> {
        self.in_flight.as_deref()
    }

    /// Whether this launch already made its attempts.
    pub(crate) fn launch_budget_spent(&self) -> bool {
        self.queue.launch_budget_spent()
    }

    /// The recorded consent decision.
    pub(crate) fn consent(&self) -> Consent {
        self.queue.consent()
    }

    /// The persisted queue (tests and the status line).
    pub(crate) fn queue(&self) -> &UploadQueue {
        &self.queue
    }

    /// Set the consent decision, dropping queued text when it is `Never`.
    pub(crate) fn set_consent(&mut self, consent: Consent) {
        self.queue.set_consent(consent);
        if consent == Consent::Never {
            self.dialog = None;
        }
        self.save();
    }

    /// The user approved the report: record the decision, then start it.
    pub(crate) fn accept(&mut self, id: &str, now_unix: u64) {
        self.dialog = None;
        if self.queue.grant(id, now_unix) {
            self.save();
            self.start_due(now_unix);
        }
    }

    /// The user kept it local: drop the text and remember the id.
    pub(crate) fn decline(&mut self, id: &str) {
        self.dialog = None;
        self.queue.decline(id);
        self.save();
    }

    /// The Settings "Try now" button: one attempt for `id`, right now.
    ///
    /// The clicked row starts, not the oldest due report: `start_due` would
    /// send another report and spend the freed launch attempt on it. The
    /// in-flight guard stays, and without a transport nothing is spent: a
    /// click that cannot act must not change the queue.
    pub(crate) fn retry_now(&mut self, id: &str, now_unix: u64) {
        if self.in_flight.is_some() || self.transport.is_none() {
            return;
        }
        if !self.queue.retry_now(id, now_unix) {
            return;
        }
        self.save();
        let Some(transport) = self.transport.clone() else {
            return;
        };
        let Some(entry) = self
            .queue
            .entries()
            .iter()
            .find(|entry| entry.id == id && entry.state == EntryState::Pending)
        else {
            // `retry_now` only says yes for a pending entry, so this is a
            // queue that changed underneath the click: keep the budget free
            // for the next frame instead of starting a report that is gone.
            return;
        };
        let envelope = entry.envelope();
        let id = entry.id.clone();
        self.start(envelope, id, now_unix, transport);
    }

    /// Advance the host once per frame: poll the worker, offer the next
    /// dialog and start the next due attempt, at most one in flight.
    pub(crate) fn pump(&mut self, now_unix: u64) {
        self.poll(now_unix);
        self.expire_stale(now_unix);
        self.show_dialog();
        self.start_due(now_unix);
    }

    /// The last finished attempt, consumed once.
    pub(crate) fn take_event(&mut self) -> Option<CrashUploadEvent> {
        self.event.take()
    }

    /// Persist the queue; a failed save is logged, never fatal.
    fn save(&mut self) {
        if let Err(error) = self.queue.save(&self.directory) {
            tracing::warn!(%error, "Could not save the crash-upload queue");
        }
    }

    /// Drop the queued text of reports older than
    /// `rivulet_core::crash_upload::MAX_QUEUE_AGE_SECONDS`.
    ///
    /// After the poll, so a finished attempt is recorded before its entry can
    /// expire, and before `show_dialog`, so a report past its month is never
    /// offered. An attempt that is still running is left alone: expiring its
    /// entry would orphan the answer it is about to hand over, the delivery
    /// would miss the ledger, and the crash record would stay even though the
    /// service has the report. It expires one frame after the attempt
    /// resolves.
    ///
    /// The crash records stay on disk: they are the manual path's copy, and
    /// expiring a queued body is not deleting the crash.
    fn expire_stale(&mut self, now_unix: u64) {
        if self.in_flight.is_some() {
            return;
        }
        if !self.queue.expire_stale(now_unix) {
            return;
        }
        tracing::debug!("Expired a queued crash report past its month");
        self.save();
    }

    /// Pick up a finished attempt and record its outcome.
    ///
    /// A dropped sender is a lost worker, not a decision: the entry keeps its
    /// state and the next `pump` starts it again.
    fn poll(&mut self, now_unix: u64) {
        if let Some(started) = self.in_flight_started {
            // The same bound the queue uses for a clock that jumped: a
            // start time a day behind the frame clock does not describe
            // one attempt (a test's fixed time, or a clock that moved),
            // so it is re-anchored instead of expiring on arrival.
            if now_unix.saturating_sub(started) > MAX_CLOCK_SKEW_SECONDS {
                self.in_flight_started = Some(now_unix);
            } else if now_unix.saturating_sub(started) >= ATTEMPT_DEADLINE_SECONDS {
                self.expire_attempt(now_unix);
                return;
            }
        }
        let Some(rx) = &self.rx else {
            return;
        };
        let attempt = match rx.try_recv() {
            Ok(attempt) => attempt,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
                self.in_flight = None;
                self.in_flight_started = None;
                return;
            }
        };
        self.rx = None;
        self.in_flight = None;
        self.in_flight_started = None;
        if let UploadOutcome::Rejected { reason } = &attempt.outcome {
            self.last_rejection = Some(reason.clone());
        }
        self.queue
            .record_outcome(&attempt.id, &attempt.outcome, now_unix);
        self.save();
        self.event = Some(match &attempt.outcome {
            UploadOutcome::Delivered { url } => CrashUploadEvent::Delivered { url: url.clone() },
            UploadOutcome::Retry { .. } => CrashUploadEvent::Retry,
            UploadOutcome::Rejected { .. } => CrashUploadEvent::Rejected,
        });
    }

    /// Give up on an attempt that never returned.
    ///
    /// The worker thread cannot be killed, so its late answer is dropped:
    /// the channel goes, the id leaves `in_flight` and the queue records
    /// the retry, so the backoff grows and the row stops looking stuck.
    fn expire_attempt(&mut self, now_unix: u64) {
        let Some(id) = self.in_flight.take() else {
            return;
        };
        tracing::warn!(id = %id, "The crash-upload attempt did not finish in time");
        self.rx = None;
        self.in_flight_started = None;
        self.queue
            .record_outcome(&id, &UploadOutcome::Retry { after: None }, now_unix);
        self.save();
        self.event = Some(CrashUploadEvent::Retry);
    }

    /// Offer the next report waiting for consent, if any.
    ///
    /// Only with a transport installed and consent `Ask`: a dialog without a
    /// destination, or under `Never`, would ask for a decision that cannot be
    /// honoured.
    ///
    /// Only an entry that still carries its report text is offered. A body
    /// `Never` cleared — or a hand-edited queue file — must never show a
    /// preview of an empty report: there would be nothing to send and nothing
    /// to decide about.
    fn show_dialog(&mut self) {
        // A dialog must not outlive the entry it asks about: an expiry (or a
        // hand-edited queue file) can take the entry away, and approving a
        // report that is no longer queued would silently do nothing. This
        // runs after the expiry, so it is also what keeps a report past its
        // month from being offered at all.
        let stale_dialog = self.dialog.as_ref().is_some_and(|dialog| {
            !self
                .queue
                .entries()
                .iter()
                .any(|entry| entry.id == dialog.id)
        });
        if stale_dialog {
            self.dialog = None;
        }
        if self.dialog.is_some() || self.transport.is_none() {
            return;
        }
        if self.queue.consent() != Consent::Ask {
            return;
        }
        let Some(entry) = self
            .queue
            .entries()
            .iter()
            .find(|entry| entry.state == EntryState::AwaitingConsent && !entry.body.is_empty())
        else {
            return;
        };
        let envelope = entry.envelope();
        let bytes = envelope.bytes();
        self.dialog = Some(ConsentDialog {
            id: entry.id.clone(),
            body: envelope.body,
            bytes,
            redacted_stream_urls: entry.redacted_stream_urls,
            redacted_home_paths: entry.redacted_home_paths,
        });
    }

    /// Start one attempt for the oldest due entry, at most one at a time.
    fn start_due(&mut self, now_unix: u64) {
        if self.in_flight.is_some() {
            return;
        }
        let Some(transport) = self.transport.clone() else {
            return;
        };
        let Some(entry) = self.queue.due(now_unix) else {
            return;
        };
        let envelope = entry.envelope();
        let id = entry.id.clone();
        self.start(envelope, id, now_unix, transport);
    }

    /// Run one attempt on its own thread (the `chat_info_rx` precedent): the
    /// UI thread only starts it and polls the result, so the frame loop never
    /// blocks on network I/O.
    fn start(
        &mut self,
        envelope: CrashEnvelope,
        id: String,
        now_unix: u64,
        transport: SharedTransport,
    ) {
        let attempt_id = id.clone();
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("crash-upload".to_owned())
            .spawn(move || {
                // A panic inside the transport is a transient failure of the
                // sender, not a crash of the app it is reporting on.
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut transport = transport
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    transport.upload(&envelope)
                }))
                .unwrap_or(UploadOutcome::Retry { after: None });
                // If the receiver is gone, the host was dropped mid-attempt.
                let _ = tx.send(Attempt {
                    id: attempt_id,
                    outcome,
                });
            });
        match spawned {
            Ok(_) => {
                self.in_flight = Some(id);
                self.in_flight_started = Some(now_unix);
                self.rx = Some(rx);
            }
            Err(error) => {
                tracing::warn!(%error, "Could not start the crash-upload worker");
            }
        }
    }
}

impl RivuletApp {
    /// Install the transport that the deferred upload sends through.
    ///
    /// The step-4 seam: the shipping build calls this with nothing, so the
    /// queue stays inert and no dialog is offered.
    pub(crate) fn install_crash_upload_transport(
        &mut self,
        transport: Box<dyn CrashUploadTransport + Send>,
    ) {
        self.crash_upload.install_transport(transport);
    }

    /// A timestamp as the report lists show it: UTC, so a row does not
    /// move with the machine's time zone.
    pub(crate) fn crash_upload_time(timestamp_unix: u64) -> String {
        time::OffsetDateTime::from_unix_timestamp(timestamp_unix as i64)
            .ok()
            .and_then(|at| {
                at.format(time::macros::format_description!(
                    "[year]-[month]-[day] [hour]:[minute] UTC"
                ))
                .ok()
            })
            .unwrap_or_default()
    }

    /// Why the queued report `entry` is not on the wire right now.
    ///
    /// A due report whose launch spent its attempts would otherwise show a
    /// next-attempt time that already passed, and a stuck attempt would
    /// show nothing at all: the row says which one it is.
    pub(crate) fn crash_upload_waiting_text(
        &self,
        entry: &rivulet_core::crash_upload::UploadEntry,
    ) -> String {
        if entry.state == EntryState::AwaitingConsent {
            return self.tr("crash_upload_waiting_awaiting").to_owned();
        }
        if self.crash_upload.in_flight() == Some(entry.id.as_str()) {
            return self.tr("crash_upload_waiting_attempt").to_owned();
        }
        if !entry.is_due(now_unix()) {
            return self.tr_fmt(
                "crash_upload_waiting_next",
                &[
                    Self::crash_upload_time(entry.next_attempt_at),
                    entry.attempts.to_string(),
                ],
            );
        }
        if self.crash_upload.launch_budget_spent() {
            return self.tr("crash_upload_waiting_next_launch").to_owned();
        }
        self.tr("crash_upload_waiting_due").to_owned()
    }

    /// Drive the deferred upload once per frame.
    ///
    /// Offers the crashes the previous runs left behind once per launch, then
    /// polls the worker, offers the next consent dialog and starts the next
    /// due attempt. Inert in a shipped build: no transport is installed, so
    /// no envelope is offered and nothing leaves the machine.
    pub(crate) fn reconcile_crash_upload(&mut self) {
        if !self.crash_upload.has_transport() {
            return;
        }
        if !self.crash_upload.offered() && !self.crash_record_pending.is_empty() {
            // A crash loop leaves up to `MAX_CRASH_RECORDS` records behind,
            // so every one of them gets its own envelope, oldest first: with
            // one report per launch, all but the last crash of a loop would
            // be lost as soon as the loop stops.
            let reports: Vec<_> = self
                .crash_record_pending
                .iter()
                .map(|record| {
                    (
                        record.timestamp_unix,
                        self.build_crash_report_with(std::slice::from_ref(record)),
                    )
                })
                .collect();
            let version = env!("CARGO_PKG_VERSION");
            let platform = rivulet_core::telemetry::platform_code();
            let home = dirs::home_dir();
            for (timestamp_unix, report) in &reports {
                // The envelope's time is the crash's own, not this launch's:
                // a report offered days after the crash must not look days
                // younger, and the queue expires by that time.
                let envelope = CrashEnvelope::from_report(
                    report,
                    version,
                    platform,
                    home.as_deref(),
                    *timestamp_unix,
                );
                if let Some(envelope) = envelope {
                    // Remember which record the id belongs to: a delivery
                    // may only take the records whose envelope it handed
                    // over, and it has to know that after the fact.
                    self.crash_record_envelopes
                        .push((*timestamp_unix, envelope.id.clone()));
                    self.crash_upload.offer(envelope);
                }
            }
        }
        self.crash_upload.pump(now_unix());
        if let Some(event) = self.crash_upload.take_event() {
            match event {
                CrashUploadEvent::Delivered { url } => {
                    // Only the records whose envelope reached the ledger
                    // were handed over: a record whose report never made
                    // it into the queue (declined, or refused by the cap)
                    // still carries the only copy of its crash, because
                    // declining drops the queued text. It stays, and the
                    // menu keeps offering it. The queued envelopes keep
                    // the reports that were not delivered yet anyway.
                    let ledger: Vec<String> = self
                        .crash_upload
                        .queue()
                        .ledger()
                        .iter()
                        .map(|entry| entry.id.clone())
                        .collect();
                    let handed_over: Vec<u64> = self
                        .crash_record_envelopes
                        .iter()
                        .filter(|(_, id)| ledger.iter().any(|known| known == id))
                        .map(|(timestamp_unix, _)| *timestamp_unix)
                        .collect();
                    self.crash_record_pending
                        .retain(|record| !handed_over.contains(&record.timestamp_unix));
                    if let Err(error) =
                        rivulet_core::crash_record::remove_where(&self.crash_record_dir, |record| {
                            handed_over.contains(&record.timestamp_unix)
                        })
                    {
                        tracing::warn!(%error, "Could not clear the uploaded crash records");
                    }
                    self.crash_report_status =
                        Some(self.tr_fmt("crash_upload_delivered", std::slice::from_ref(&url)));
                }
                CrashUploadEvent::Retry => {
                    self.crash_report_status = Some(self.tr("crash_upload_retry").to_owned());
                }
                CrashUploadEvent::Rejected => {
                    // The section shows the refusal until the next one;
                    // a status line would only print it a second time and
                    // keep the previous attempt's text next to it.
                    self.crash_report_status = None;
                }
            }
        }
    }

    /// Draw the consent dialog, if one is offered.
    ///
    /// The preview shows the exact redacted body a transport would receive —
    /// the same string the manual clipboard path copies — and `Keep local` is
    /// the default that Escape picks. Nothing here opens a browser or files an
    /// issue: the upload is the whole flow.
    ///
    /// A modal, so Escape and a backdrop click only decide about this dialog:
    /// [`egui::ModalResponse::should_close`] consumes the key just while this
    /// is the top-most modal and no popup is open. Closing a menu, a combo box
    /// or another dialog with Escape therefore never declines the report; that
    /// window keeps its own answer.
    pub(crate) fn draw_crash_upload_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.crash_upload.dialog().cloned() else {
            return;
        };
        let mut decision = None;
        let mut never = false;
        let response =
            egui::Modal::new(egui::Id::new("rivulet_crash_upload_consent")).show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.heading(self.tr("crash_upload_consent_title"));
                ui.add_space(6.0);
                ui.label(self.tr_fmt(
                    "crash_upload_consent_body",
                    &[format!("{:.1}", dialog.bytes as f64 / 1024.0)],
                ));
                ui.small(self.tr("crash_upload_consent_not_sent"));
                ui.small(self.tr_fmt(
                    "crash_upload_consent_counts",
                    &[
                        dialog.redacted_stream_urls.to_string(),
                        dialog.redacted_home_paths.to_string(),
                    ],
                ));
                egui::ScrollArea::vertical()
                    .max_height(180.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(&dialog.body).monospace()).wrap(),
                        );
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .button(self.tr("crash_upload_consent_keep_local"))
                        .clicked()
                    {
                        decision = Some(false);
                    }
                    if ui.button(self.tr("crash_upload_consent_upload")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.tr("crash_upload_consent_never")).clicked() {
                        never = true;
                    }
                });
                ui.small(self.tr("crash_upload_consent_never_note"));
            });
        let now = now_unix();
        match decision {
            Some(true) => self.crash_upload.accept(&dialog.id, now),
            Some(false) => self.crash_upload.decline(&dialog.id),
            None if never => self.crash_upload.set_consent(Consent::Never),
            // Escape or a backdrop click is the same answer as `Keep local`.
            None if response.should_close() => self.crash_upload.decline(&dialog.id),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use rivulet_core::crash_upload::{MAX_QUEUE_AGE_SECONDS, STATE_FILE_NAME};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    const NOW: u64 = 1_800_000_000;
    const VERSION: &str = "0.65.0-alpha.55";
    const DELIVERED_URL: &str = "https://example.invalid/reports/1";

    /// A scratch directory that cleans itself up, so a test never writes into
    /// the developer's real crash-record directory.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let unique = format!(
                "rivulet-crash-upload-gui-{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            );
            let path = std::env::temp_dir().join(unique.replace(['(', ')', ' '], "_"));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A transport that answers with a canned outcome and counts the calls.
    struct FakeTransport {
        calls: Arc<AtomicUsize>,
        bodies: Arc<Mutex<Vec<String>>>,
        created: Arc<Mutex<Vec<u64>>>,
        reply: UploadOutcome,
    }

    impl FakeTransport {
        fn new(calls: &Arc<AtomicUsize>, reply: UploadOutcome) -> Self {
            Self {
                calls: calls.clone(),
                bodies: Arc::new(Mutex::new(Vec::new())),
                created: Arc::new(Mutex::new(Vec::new())),
                reply,
            }
        }

        /// The `created_unix` of every envelope this transport received.
        fn created_handle(&self) -> Arc<Mutex<Vec<u64>>> {
            self.created.clone()
        }
    }

    impl CrashUploadTransport for FakeTransport {
        fn upload(&mut self, envelope: &CrashEnvelope) -> UploadOutcome {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.bodies
                .lock()
                .expect("lock the recorded bodies")
                .push(envelope.body.clone());
            self.created
                .lock()
                .expect("lock the recorded times")
                .push(envelope.created_unix);
            self.reply.clone()
        }
    }

    /// A transport that never answers until the test releases it.
    struct HangingTransport {
        release: Arc<AtomicBool>,
        /// Attempts the host asked for, so a test can see a click that starts
        /// no second request.
        calls: Arc<AtomicUsize>,
    }

    impl HangingTransport {
        fn hanging() -> (Self, Arc<AtomicBool>) {
            let release = Arc::new(AtomicBool::new(false));
            (
                Self {
                    release: release.clone(),
                    calls: Arc::new(AtomicUsize::new(0)),
                },
                release,
            )
        }
    }

    impl CrashUploadTransport for HangingTransport {
        fn upload(&mut self, _envelope: &CrashEnvelope) -> UploadOutcome {
            self.calls.fetch_add(1, Ordering::SeqCst);
            while !self.release.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            delivered()
        }
    }

    /// A transport that panics: the worker must map that to `Retry`.
    struct PanickingTransport(Arc<AtomicUsize>);

    impl CrashUploadTransport for PanickingTransport {
        fn upload(&mut self, _envelope: &CrashEnvelope) -> UploadOutcome {
            self.0.fetch_add(1, Ordering::SeqCst);
            panic!("the transport is broken");
        }
    }

    fn delivered() -> UploadOutcome {
        UploadOutcome::Delivered {
            url: DELIVERED_URL.to_owned(),
        }
    }

    fn envelope(marker: &str) -> CrashEnvelope {
        let body = format!("## Crash report\n\n{marker}\n");
        CrashEnvelope {
            id: CrashEnvelope::id_for("Crash report (panic)", &body, VERSION),
            title: "Crash report (panic)".to_owned(),
            body,
            app_version: VERSION.to_owned(),
            platform: "linux".to_owned(),
            created_unix: NOW,
            redacted_stream_urls: 1,
            redacted_home_paths: 2,
        }
    }

    fn host(name: &str) -> (TempDir, CrashUploadHost) {
        let dir = TempDir::new(name);
        let host = CrashUploadHost::load(dir.path().to_path_buf());
        (dir, host)
    }

    /// Pump until the worker finishes an attempt, or fail the test.
    fn wait_for_event(host: &mut CrashUploadHost) -> CrashUploadEvent {
        for _ in 0..10_000 {
            host.pump(NOW);
            if let Some(event) = host.take_event() {
                return event;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the crash-upload worker did not finish the attempt");
    }

    /// A host whose launch already spent all three attempts on one queued
    /// report, with a fake transport that always asks for a retry.
    ///
    /// Returns the scratch dir (keep it alive), the host, the transport's call
    /// counter and the queued report's id. The report is due again by the real
    /// clock, so the row shows the spent budget, not a backoff time.
    fn spent_launch(name: &str) -> (TempDir, CrashUploadHost, Arc<AtomicUsize>, String) {
        let now = now_unix();
        let (dir, mut host) = host(name);
        let calls = Arc::new(AtomicUsize::new(0));
        host.install_transport(Box::new(FakeTransport::new(
            &calls,
            UploadOutcome::Retry { after: None },
        )));
        let base = now.saturating_sub(10_000);
        let mut report = envelope("boom");
        report.created_unix = base;
        let id = report.id.clone();
        assert_eq!(host.offer(report), Enqueue::Queued);
        host.pump(base);
        host.accept(&id, base);
        let mut at = base;
        for step in 0..rivulet_core::crash_upload::MAX_ATTEMPTS_PER_LAUNCH {
            loop {
                host.pump(at);
                if host.take_event().is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            at += if step == 0 { 40 } else { 200 };
        }
        assert!(host.queue().launch_budget_spent());
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert!(
            host.queue().entries()[0].is_due(now),
            "the fixture must be due, so the row shows the spent budget"
        );
        assert!(
            host.queue().due(now).is_none(),
            "the spent budget must block a start"
        );
        (dir, host, calls, id)
    }

    /// A spent launch still gets one attempt from the waiting row.
    #[test]
    fn the_waiting_row_offers_one_attempt_after_the_budget_is_spent() {
        let (dir, busy, calls, id) = spent_launch("try-now");
        let app = RivuletApp {
            crash_upload: busy,
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_crash_upload_reports(ui),
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();
        assert!(
            harness.root().query_by_label("Try now").is_some(),
            "a spent launch must offer the attempt in the row"
        );
        harness.root().get_by_label("Try now").click();
        harness.run();
        assert_eq!(
            harness.state().crash_upload.in_flight(),
            Some(id.as_str()),
            "the click must start an attempt at once"
        );
        for _ in 0..1_000 {
            if calls.load(Ordering::SeqCst) >= 4 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            calls.load(Ordering::SeqCst),
            4,
            "the click must start exactly one attempt"
        );
        drop(dir);
    }

    /// A click on one row must start that report, not the oldest due one:
    /// `start_due` would send the older report and spend the freed attempt on
    /// it.
    #[test]
    fn retry_now_starts_the_report_it_was_pressed_on() {
        let now = now_unix();
        let (dir, mut host, _calls, first_id) = spent_launch("try-now-second");

        // A second waiting report, newer than the first, so two rows exist.
        let mut second = envelope("other");
        second.created_unix = now;
        let second_id = second.id.clone();
        assert_eq!(host.offer(second), Enqueue::Queued);
        host.pump(now);
        host.accept(&second_id, now);
        assert_eq!(
            host.in_flight(),
            None,
            "the spent budget blocks every start"
        );

        host.retry_now(&second_id, now);

        assert_eq!(
            host.in_flight(),
            Some(second_id.as_str()),
            "the click must start its own row, not the older {first_id}"
        );
        drop(dir);
    }

    /// Without a transport the row must not offer the button: a click that
    /// cannot act is a promise the build does not keep.
    #[test]
    fn the_waiting_row_hides_try_now_without_a_transport() {
        let now = now_unix();
        let (dir, mut host) = host("try-now-no-transport");
        let mut report = envelope("boom");
        report.created_unix = now;
        let id = report.id.clone();
        assert_eq!(host.offer(report), Enqueue::Queued);
        // No transport: no dialog is offered, so approve the report directly.
        host.accept(&id, now);
        assert_eq!(host.in_flight(), None);

        let app = RivuletApp {
            crash_upload: host,
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| app.draw_crash_upload_reports(ui),
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();
        assert!(
            harness.root().query_by_label("Try now").is_none(),
            "a build without a transport must not offer the attempt"
        );
        drop(dir);
    }

    /// The in-flight guard, directly: a click during an attempt must change
    /// nothing, so it cannot free an attempt that never starts.
    #[test]
    fn retry_now_does_nothing_while_an_attempt_is_in_flight() {
        let now = now_unix();
        let (dir, mut holding) = host("try-now-guard");
        let (transport, release) = HangingTransport::hanging();
        let calls = Arc::clone(&transport.calls);
        holding.install_transport(Box::new(transport));
        let mut report = envelope("boom");
        report.created_unix = now;
        let id = report.id.clone();
        assert_eq!(holding.offer(report), Enqueue::Queued);
        holding.pump(now);
        holding.accept(&id, now);
        assert_eq!(holding.in_flight(), Some(id.as_str()));
        // The worker counts the request when it enters `upload`: wait for
        // that, so "still one request" means something.
        for _ in 0..1_000 {
            if calls.load(Ordering::SeqCst) >= 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        // The whole queue, not two fields: a freed attempt, a moved backoff
        // or a changed state must all show up as a difference.
        let queue_before = format!("{:?}", holding.queue().entries());
        assert_eq!(calls.load(Ordering::SeqCst), 1, "one request is running");

        holding.retry_now(&id, now + 10);

        assert_eq!(
            format!("{:?}", holding.queue().entries()),
            queue_before,
            "a click must leave the queue untouched while an attempt runs"
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "a click must not start a second request"
        );
        assert_eq!(holding.in_flight(), Some(id.as_str()));
        release.store(true, Ordering::SeqCst);
        drop(dir);
    }

    #[test]
    fn nothing_is_offered_or_attempted_without_a_transport() {
        let (_dir, mut host) = host("no-transport");
        assert_eq!(host.offer(envelope("boom")), Enqueue::Queued);
        for _ in 0..10 {
            host.pump(NOW);
        }
        assert!(
            host.dialog().is_none(),
            "no consent UI without a destination: asking for a decision that cannot be honoured"
        );
        assert!(host.take_event().is_none());
        assert_eq!(host.queue().entries()[0].attempts, 0);
    }

    /// A queue file with one entry in `state` that carries `body`, created
    /// now: the queue expires by the crash time, so a fixture with a fixed
    /// date would age out of its month.
    fn queue_file(state: &str, body: &str) -> String {
        queue_file_created(state, body, now_unix())
    }

    /// A queue file with one entry in `state`, created at `created_unix`.
    fn queue_file_created(state: &str, body: &str, created_unix: u64) -> String {
        serde_json::json!({
            "version": 1,
            "consent": "ask",
            "entries": [{
                "id": "9f2c4b1a7d3e",
                "title": "Crash report from the previous session",
                "body": body,
                "app_version": VERSION,
                "platform": "linux",
                "created_unix": created_unix,
                "redacted_stream_urls": 0,
                "redacted_home_paths": 0,
                "state": state,
                "attempts": 0,
                "next_attempt_at": 0,
            }],
            "ledger": [],
            "declined": [],
        })
        .to_string()
    }

    #[test]
    fn a_body_less_entry_is_never_offered() {
        // A hand-edited or older queue file can hold `awaiting_consent` with
        // no text, e.g. after `Never` cleared the body. Offering it would
        // ask to upload an empty report, which the service rightly refuses.
        let dir = TempDir::new("body-less");
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            queue_file("awaiting_consent", ""),
        )
        .expect("seed the queue file");
        let mut host = CrashUploadHost::load(dir.path().to_path_buf());
        host.install_transport(Box::new(FakeTransport::new(
            &Arc::new(AtomicUsize::new(0)),
            delivered(),
        )));
        for _ in 0..10 {
            host.pump(now_unix());
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            host.dialog().is_none(),
            "an empty report must never be offered for consent"
        );
        assert!(host.take_event().is_none());
    }

    #[test]
    fn an_entry_with_a_body_is_still_offered() {
        let dir = TempDir::new("body");
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            queue_file("awaiting_consent", "## Crash report\n\nboom\n"),
        )
        .expect("seed the queue file");
        let mut host = CrashUploadHost::load(dir.path().to_path_buf());
        host.install_transport(Box::new(FakeTransport::new(
            &Arc::new(AtomicUsize::new(0)),
            delivered(),
        )));
        for _ in 0..10 {
            host.pump(now_unix());
            if host.dialog().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let dialog = host.dialog().expect("a dialog for a queued report");
        assert_eq!(dialog.body, "## Crash report\n\nboom\n");
    }

    #[test]
    fn the_dialog_shows_exactly_what_would_be_sent_and_nothing_leaves_before_the_decision() {
        let (_dir, mut host) = host("consent");
        let calls = Arc::new(AtomicUsize::new(0));
        host.install_transport(Box::new(FakeTransport::new(&calls, delivered())));
        let envelope = envelope("boom at <user>/src/main.rs");
        assert_eq!(host.offer(envelope.clone()), Enqueue::Queued);

        for _ in 0..10 {
            host.pump(NOW);
            std::thread::sleep(Duration::from_millis(1));
        }
        let dialog = host
            .dialog()
            .expect("a dialog for the entry awaiting consent");
        assert_eq!(dialog.id, envelope.id);
        assert_eq!(
            dialog.body, envelope.body,
            "the preview must be the exact body a transport would receive"
        );
        assert_eq!(dialog.bytes, envelope.bytes());
        assert_eq!(calls.load(Ordering::SeqCst), 0, "no attempt before consent");
        assert!(host.take_event().is_none());
    }

    #[test]
    fn a_delivered_report_leaves_the_queue_and_is_not_offered_again() {
        let (dir, mut host) = host("delivered");
        let calls = Arc::new(AtomicUsize::new(0));
        host.install_transport(Box::new(FakeTransport::new(&calls, delivered())));
        let envelope = envelope("boom");
        let id = envelope.id.clone();
        let repeated = envelope.clone();
        assert_eq!(host.offer(envelope), Enqueue::Queued);
        host.pump(NOW);
        host.accept(&id, NOW);

        match wait_for_event(&mut host) {
            CrashUploadEvent::Delivered { url } => assert_eq!(url, DELIVERED_URL),
            other => panic!("expected a delivery, got {other:?}"),
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(host.queue().entries().is_empty(), "a delivery is not due");
        assert_eq!(host.queue().ledger().len(), 1);
        assert_eq!(host.queue().ledger()[0].id, id);
        assert_eq!(
            host.queue().ledger()[0].url,
            DELIVERED_URL,
            "the ledger is what the settings list shows after a restart"
        );

        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("## Crash report"),
            "the delivered body must be dropped from the queue file: {raw}"
        );

        let mut reloaded = CrashUploadHost::load(dir.path().to_path_buf());
        assert_eq!(
            reloaded.offer(repeated),
            Enqueue::Duplicate,
            "the same crash must not be offered twice across launches"
        );
    }

    #[test]
    fn a_panicking_transport_becomes_a_retry_with_the_same_id() {
        let (_dir, mut host) = host("panic");
        let calls = Arc::new(AtomicUsize::new(0));
        host.install_transport(Box::new(PanickingTransport(calls.clone())));
        let envelope = envelope("boom");
        let id = envelope.id.clone();
        assert_eq!(host.offer(envelope), Enqueue::Queued);
        host.pump(NOW);
        host.accept(&id, NOW);

        match wait_for_event(&mut host) {
            CrashUploadEvent::Retry => {}
            other => panic!("a broken sender must not crash the app: {other:?}"),
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let entry = &host.queue().entries()[0];
        assert_eq!(entry.id, id, "a retry must keep the idempotency key");
        assert_eq!(entry.attempts, 1);
        assert_eq!(entry.next_attempt_at, NOW + 30);
        assert!(
            host.dialog().is_none(),
            "a retry must not ask again about the same crash"
        );
        // The backoff is respected: repeated frames do not start a second
        // attempt before the schedule says so.
        for _ in 0..10 {
            host.pump(NOW);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    /// Escape is the "Keep local" answer for the consent dialog, and the
    /// answer has to reach the queue: the dialog closes and the report is
    /// declined, never uploaded. Driven through `egui_kittest`, so the key
    /// goes through the real input path and no window is opened.
    #[test]
    fn escape_declines_the_report_in_the_consent_dialog() {
        let dir = TempDir::new("escape");
        let mut host = CrashUploadHost::load(dir.path().to_path_buf());
        let calls = Arc::new(AtomicUsize::new(0));
        host.install_transport(Box::new(FakeTransport::new(&calls, delivered())));
        let envelope = envelope("boom at <user>/src/main.rs");
        let id = envelope.id.clone();
        assert_eq!(host.offer(envelope), Enqueue::Queued);
        for _ in 0..10 {
            host.pump(NOW);
            if host.dialog().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(host.dialog().is_some(), "the dialog must be offered first");

        let app = RivuletApp {
            crash_upload: host,
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_crash_upload_dialog(ui.ctx());
            },
            app,
        );
        harness.key_press(egui::Key::Escape);
        harness.run();

        let app = harness.into_state();
        assert!(
            app.crash_upload.dialog().is_none(),
            "Escape must close the consent dialog"
        );
        assert!(
            app.crash_upload.queue().entries().is_empty(),
            "Escape declines the report, so it leaves the queue"
        );
        assert_eq!(app.crash_upload.queue().declined(), [id].as_slice());
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "Escape must never upload the report"
        );
    }

    /// The Settings list is the only place a delivered report's link lives
    /// after a restart, so a row that showed nothing but the date made two
    /// reports of one day look identical. Driven through the real widget tree
    /// from a seeded `upload-state.json`, so the assertions cover what a
    /// screen reader and a screenshot see: a stored title, and the host for
    /// an entry written before the ledger kept one.
    #[test]
    fn the_settings_rows_show_the_title_and_fall_back_to_the_host() {
        let dir = TempDir::new("ledger-rows");
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            serde_json::json!({
                "version": 1,
                "consent": "ask",
                "entries": [],
                "ledger": [
                    {
                        "id": "9f2c4b1a7d3e",
                        "title": "Crash report (panic) on v0.65.0-alpha.55",
                        "delivered_unix": 1_800_000_000u64,
                        "url": "https://example.invalid/reports/1",
                    },
                    {
                        // An entry written before the ledger kept a title.
                        "id": "5c0d8e2f4a1b",
                        "delivered_unix": 1_800_003_600u64,
                        "url": "https://legacy.invalid:8443/reports/2",
                    },
                ],
                "declined": [],
            })
            .to_string(),
        )
        .expect("seed the ledger file");

        let app = RivuletApp {
            crash_upload: CrashUploadHost::load(dir.path().to_path_buf()),
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_crash_upload_delivered_list(ui);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();

        let root = harness.root();
        assert!(
            root.query_by_label("Uploaded reports").is_some(),
            "the rows need their own label above them"
        );
        assert!(
            root.query_by_label("Crash report (panic) on v0.65.0-alpha.55")
                .is_some(),
            "a stored title must label its row"
        );
        assert!(
            root.query_by_label("legacy.invalid:8443").is_some(),
            "an entry without a title must fall back to the host of its URL"
        );
        assert_eq!(
            root.get_all_by_label("Copy link").count(),
            2,
            "each seeded delivery needs its own buttons"
        );
        assert_eq!(root.get_all_by_label("Open report").count(), 2);
        for label in ["2027-01-15 08:00 UTC", "2027-01-15 09:00 UTC"] {
            assert!(
                root.query_by_label(label).is_some(),
                "each row needs its own delivery time: {label}"
            );
        }
    }

    /// A crash that keeps failing must not be invisible: the section shows
    /// the waiting reports with their next attempt, and the last refusal,
    /// instead of only the links of the reports that made it.
    #[test]
    fn the_settings_section_shows_waiting_reports_and_the_last_refusal() {
        let dir = TempDir::new("waiting-rows");
        let next = now_unix() + 3_600;
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            serde_json::json!({
                "version": 1,
                "consent": "ask",
                "entries": [{
                    "id": "9f2c4b1a7d3e",
                    "title": "Crash report (recording failure) on v0.65.0-alpha.55",
                    "body": "## Crash report\n\nboom\n",
                    "app_version": VERSION,
                    "platform": "linux",
                    "created_unix": now_unix(),
                    "redacted_stream_urls": 0,
                    "redacted_home_paths": 0,
                    "state": "pending",
                    "attempts": 2,
                    "next_attempt_at": next,
                }],
                "ledger": [],
                "declined": [],
            })
            .to_string(),
        )
        .expect("seed the queue file");

        let mut app = RivuletApp {
            crash_upload: CrashUploadHost::load(dir.path().to_path_buf()),
            ..Default::default()
        };
        app.crash_upload.last_rejection = Some("413 payload too large".to_owned());
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_crash_upload_reports(ui);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();

        let root = harness.root();
        assert!(
            root.query_by_label("Waiting reports").is_some(),
            "the queued reports need their own label"
        );
        assert!(
            root.query_by_label("Crash report (recording failure) on v0.65.0-alpha.55")
                .is_some(),
            "a waiting report is named by its title"
        );
        assert!(
            root.query_by_label_contains(&RivuletApp::crash_upload_time(next))
                .is_some(),
            "the next attempt must be visible"
        );
        assert!(
            root.query_by_label_contains("attempt 2").is_some(),
            "how often it already failed must be visible"
        );
        assert!(
            root.query_by_label_contains("413 payload too large")
                .is_some(),
            "the last refusal must stay visible, not only in the status line"
        );
    }

    /// A waiting report that expires unsent must not vanish without a word:
    /// the section names the expiry, so the empty list is explained.
    #[test]
    fn the_settings_section_says_a_report_expired_unsent() {
        let dir = TempDir::new("expired-row");
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            serde_json::json!({
                "version": 1,
                "consent": "ask",
                "entries": [],
                "ledger": [],
                "declined": [],
                "expired": ["9f2c4b1a7d3e"],
            })
            .to_string(),
        )
        .expect("seed the queue file");
        let app = RivuletApp {
            crash_upload: CrashUploadHost::load(dir.path().to_path_buf()),
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_crash_upload_reports(ui);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();
        assert!(
            harness
                .root()
                .query_by_label_contains("Expired unsent")
                .is_some(),
            "an expired waiting report must be named instead of vanishing"
        );
        assert!(
            harness
                .root()
                .query_by_label_contains("1 waiting report")
                .is_some(),
            "the note must say how many reports expired unsent"
        );
    }

    /// A deliberate decline is not an expiry: the section must not claim a
    /// report expired when the user said no.
    #[test]
    fn a_decline_is_not_reported_as_an_expiry() {
        let dir = TempDir::new("declined-row");
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            serde_json::json!({
                "version": 1,
                "consent": "ask",
                "entries": [],
                "ledger": [],
                "declined": ["9f2c4b1a7d3e"],
            })
            .to_string(),
        )
        .expect("seed the queue file");
        let app = RivuletApp {
            crash_upload: CrashUploadHost::load(dir.path().to_path_buf()),
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_crash_upload_reports(ui);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();
        assert!(
            harness
                .root()
                .query_by_label_contains("Expired unsent")
                .is_none(),
            "a decline must not read as an expiry"
        );
    }

    /// A sender that never returns must not park the report: after the
    /// deadline the attempt counts as a retry, the slot frees and the late
    /// answer is dropped instead of applied twice.
    #[test]
    fn a_hung_attempt_is_a_retry_after_the_deadline() {
        let (dir, mut host) = host("hung");
        let (transport, release) = HangingTransport::hanging();
        host.install_transport(Box::new(transport));
        let envelope = envelope("boom");
        let id = envelope.id.clone();
        assert_eq!(host.offer(envelope), Enqueue::Queued);
        host.pump(NOW);
        host.accept(&id, NOW);
        host.pump(NOW);
        assert_eq!(host.in_flight(), Some(id.as_str()));

        host.pump(NOW + ATTEMPT_DEADLINE_SECONDS - 1);
        assert_eq!(
            host.in_flight(),
            Some(id.as_str()),
            "nothing is given up before the deadline"
        );
        assert!(host.take_event().is_none());

        host.pump(NOW + ATTEMPT_DEADLINE_SECONDS);
        assert!(
            matches!(host.take_event(), Some(CrashUploadEvent::Retry)),
            "a lost worker is a retry, not a delivery"
        );
        assert_eq!(host.in_flight(), None, "the lost worker must free the slot");
        let entry = &host.queue().entries()[0];
        assert_eq!(entry.attempts, 1);
        assert_eq!(
            entry.next_attempt_at,
            NOW + ATTEMPT_DEADLINE_SECONDS + 30,
            "the retry must grow the backoff from the deadline"
        );

        release.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        host.pump(NOW + ATTEMPT_DEADLINE_SECONDS + 1);
        assert!(host.take_event().is_none(), "a late answer must be ignored");
        assert_eq!(host.queue().entries()[0].attempts, 1);
        drop(dir);
    }

    /// The row must say why nothing is on the wire: the launch's spent
    /// attempts, or the attempt that is running right now.
    #[test]
    fn the_waiting_row_says_why_the_attempt_is_not_running() {
        let now = now_unix();

        // An attempt is in flight: the row names it, even though the next
        // attempt time is already behind us.
        let (dir, mut holding) = host("in-flight-row");
        let (transport, release) = HangingTransport::hanging();
        holding.install_transport(Box::new(transport));
        let mut report = envelope("boom");
        // From this launch, not from the helper's fixed date: the queue
        // expires by the crash time, and a timestamp beyond the tolerated
        // skew is a clock that jumped.
        report.created_unix = now;
        let id = report.id.clone();
        assert_eq!(holding.offer(report), Enqueue::Queued);
        holding.pump(now);
        holding.accept(&id, now);
        holding.pump(now);
        assert_eq!(holding.in_flight(), Some(id.as_str()));
        let app = RivuletApp {
            crash_upload: holding,
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_crash_upload_reports(ui);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();
        assert!(
            harness
                .root()
                .query_by_label_contains("attempt running")
                .is_some(),
            "a running attempt must be named as one"
        );
        release.store(true, Ordering::SeqCst);
        drop(dir);

        // The launch made its three attempts: the row names the next start.
        let (dir, busy, _calls, _id) = spent_launch("budget-row");
        let app = RivuletApp {
            crash_upload: busy,
            ..Default::default()
        };
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui: &mut egui::Ui, app: &mut RivuletApp| {
                app.draw_crash_upload_reports(ui);
            },
            app,
        );
        harness.set_size(egui::vec2(900.0, 400.0));
        harness.run();
        assert!(
            harness
                .root()
                .query_by_label_contains("spent all attempts for this start")
                .is_some(),
            "a due report without attempts left must name the next start"
        );
        drop(dir);
    }

    #[test]
    fn a_rejection_is_terminal_and_frees_its_slot() {
        let (dir, mut host) = host("rejected");
        let calls = Arc::new(AtomicUsize::new(0));
        host.install_transport(Box::new(FakeTransport::new(
            &calls,
            UploadOutcome::Rejected {
                reason: "413 payload too large".to_owned(),
            },
        )));
        let envelope = envelope("boom");
        let id = envelope.id.clone();
        assert_eq!(host.offer(envelope), Enqueue::Queued);
        host.pump(NOW);
        host.accept(&id, NOW);

        match wait_for_event(&mut host) {
            CrashUploadEvent::Rejected => {
                assert_eq!(host.last_rejection(), Some("413 payload too large"));
            }
            other => panic!("expected a rejection, got {other:?}"),
        }
        assert!(
            host.queue().entries().is_empty(),
            "a rejection must leave the queue, so it cannot take a slot"
        );
        assert_eq!(host.queue().declined(), [id.clone()].as_slice());
        assert!(host.dialog().is_none());

        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("413 payload too large"),
            "transport-supplied text must not be persisted: {raw}"
        );
    }

    #[test]
    fn declining_drops_the_body_and_stops_the_offer() {
        let (dir, mut host) = host("declined");
        host.install_transport(Box::new(FakeTransport::new(
            &Arc::new(AtomicUsize::new(0)),
            delivered(),
        )));
        let envelope = envelope("boom at <user>/src/main.rs");
        let id = envelope.id.clone();
        let repeated = envelope.clone();
        assert_eq!(host.offer(envelope), Enqueue::Queued);
        host.pump(NOW);
        assert!(host.dialog().is_some());

        host.decline(&id);
        assert!(host.dialog().is_none());
        assert!(host.queue().entries().is_empty());
        assert_eq!(host.queue().declined(), [id.clone()].as_slice());
        host.pump(NOW);
        assert!(
            host.dialog().is_none(),
            "a declined crash is not offered again"
        );

        let mut reloaded = CrashUploadHost::load(dir.path().to_path_buf());
        assert_eq!(reloaded.offer(repeated), Enqueue::Duplicate);
    }

    #[test]
    fn never_drops_the_queued_text_and_closes_the_dialog() {
        let (dir, mut host) = host("never");
        host.install_transport(Box::new(FakeTransport::new(
            &Arc::new(AtomicUsize::new(0)),
            delivered(),
        )));
        let envelope = envelope("boom");
        let id = envelope.id.clone();
        assert_eq!(host.offer(envelope), Enqueue::Queued);
        host.pump(NOW);
        assert!(host.dialog().is_some());

        host.set_consent(Consent::Never);
        assert_eq!(host.consent(), Consent::Never);
        assert!(host.dialog().is_none());
        assert!(
            host.queue().entries().is_empty(),
            "Never must drop the queued entry now"
        );
        assert_eq!(host.queue().declined(), [id].as_slice());
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("## Crash report"),
            "Never must delete the queued text now: {raw}"
        );
    }

    #[test]
    fn one_attempt_is_in_flight_at_a_time() {
        let (_dir, mut host) = host("one-at-a-time");
        let calls = Arc::new(AtomicUsize::new(0));
        host.install_transport(Box::new(FakeTransport::new(&calls, delivered())));
        let first = envelope("first");
        let second = envelope("second");
        let first_id = first.id.clone();
        let second_id = second.id.clone();
        assert_eq!(host.offer(first), Enqueue::Queued);
        assert_eq!(host.offer(second), Enqueue::Queued);
        host.pump(NOW);
        host.accept(&first_id, NOW);
        // A second approval while an attempt runs must wait its turn.
        host.accept(&second_id, NOW);
        assert!(host.in_flight.is_some());

        match wait_for_event(&mut host) {
            CrashUploadEvent::Delivered { url } => assert_eq!(url, DELIVERED_URL),
            other => panic!("expected a delivery, got {other:?}"),
        }
        match wait_for_event(&mut host) {
            CrashUploadEvent::Delivered { url } => assert_eq!(url, DELIVERED_URL),
            other => panic!("expected a delivery, got {other:?}"),
        }
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(host.queue().ledger().len(), 2);
    }

    /// The pump must expire a report *before* offering it: a report old
    /// enough to expire must never reach the consent dialog. The fixture is
    /// relative to the real clock, so only the pump can satisfy this — the
    /// load path sees a report inside its month — and the installed transport
    /// is what makes the dialog observable at all.
    #[test]
    fn the_pump_expires_a_report_before_it_is_offered() {
        let dir = TempDir::new("expired");
        let created = now_unix().saturating_sub(24 * 60 * 60);
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            queue_file_created("awaiting_consent", "## Crash report\n\nold\n", created),
        )
        .expect("seed the queue file");
        let mut host = CrashUploadHost::load(dir.path().to_path_buf());
        host.install_transport(Box::new(FakeTransport::new(
            &Arc::new(AtomicUsize::new(0)),
            delivered(),
        )));

        host.pump(created.saturating_add(MAX_QUEUE_AGE_SECONDS + 1));
        assert!(
            host.queue().entries().is_empty(),
            "only the pump can expire this report; the load path saw it inside its month"
        );
        assert!(
            host.dialog().is_none(),
            "an expired report must not be offered: the expiry has to run before show_dialog"
        );
        assert_eq!(host.queue().expired(), ["9f2c4b1a7d3e"].as_slice());
        assert!(
            host.queue().declined().is_empty(),
            "an expiry must not be recorded as a decline"
        );
        let raw = std::fs::read_to_string(dir.path().join(STATE_FILE_NAME)).expect("read");
        assert!(
            !raw.contains("## Crash report"),
            "the pump must persist the expired body's removal: {raw}"
        );
    }

    /// A dialog that is already on screen must not outlive its report: the
    /// buttons would act on an entry that is no longer queued.
    #[test]
    fn an_open_dialog_goes_when_its_report_expires() {
        let dir = TempDir::new("expired-dialog");
        let created = now_unix().saturating_sub(24 * 60 * 60);
        std::fs::write(
            dir.path().join(STATE_FILE_NAME),
            queue_file_created("awaiting_consent", "## Crash report\n\nold\n", created),
        )
        .expect("seed the queue file");
        let mut host = CrashUploadHost::load(dir.path().to_path_buf());
        host.install_transport(Box::new(FakeTransport::new(
            &Arc::new(AtomicUsize::new(0)),
            delivered(),
        )));

        host.pump(now_unix());
        assert!(
            host.dialog().is_some(),
            "a report inside its month is offered first"
        );

        host.pump(created.saturating_add(MAX_QUEUE_AGE_SECONDS + 1));
        assert!(host.queue().entries().is_empty());
        assert!(
            host.dialog().is_none(),
            "the dialog must go with the entry it asks about"
        );
    }

    /// An attempt that is running must not have its entry expired underneath
    /// it: its answer would be dropped, the delivery would miss the ledger
    /// and the crash record would stay even though the service has it.
    #[test]
    fn a_running_attempt_is_not_expired_underneath_itself() {
        let (_dir, mut host) = host("in-flight-expiry");
        let (transport, release) = HangingTransport::hanging();
        host.install_transport(Box::new(transport));
        let created = now_unix().saturating_sub(24 * 60 * 60);
        let mut report = envelope("boom");
        report.created_unix = created;
        let id = report.id.clone();
        assert_eq!(host.offer(report), Enqueue::Queued);
        host.pump(created);
        host.accept(&id, created);
        assert_eq!(host.in_flight(), Some(id.as_str()));

        host.pump(created.saturating_add(MAX_QUEUE_AGE_SECONDS + 1));
        assert_eq!(
            host.queue().entries().len(),
            1,
            "an in-flight report must not expire until its attempt resolves"
        );
        assert_eq!(host.in_flight(), Some(id.as_str()));

        release.store(true, Ordering::SeqCst);
        match wait_for_event(&mut host) {
            CrashUploadEvent::Delivered { url } => assert_eq!(url, DELIVERED_URL),
            other => panic!("expected the attempt's answer, got {other:?}"),
        }
        assert_eq!(
            host.queue().ledger().len(),
            1,
            "the answer must still reach the ledger once the attempt resolves"
        );
    }

    /// The envelope's time is the crash's, not the launch's: the queue
    /// expires by it, so a report found days later must not get a fresh month.
    /// The crash time is relative to the real clock, so the queue's own
    /// expiry cannot take the report before the dialog is read.
    #[test]
    fn a_report_carries_the_crash_time_not_the_launch_time() {
        let (dir, mut host) = host("crash-time");
        let calls = Arc::new(AtomicUsize::new(0));
        let transport = FakeTransport::new(&calls, delivered());
        let created = transport.created_handle();
        host.install_transport(Box::new(transport));

        let crash_time = now_unix().saturating_sub(3 * 24 * 60 * 60);
        let mut app = RivuletApp {
            crash_upload: host,
            crash_record_dir: dir.path().to_path_buf(),
            crash_record_pending: vec![rivulet_core::crash_record::CrashRecord {
                timestamp_unix: crash_time,
                location: "src/main.rs:1".to_owned(),
                message: "boom".to_owned(),
                backtrace: Vec::new(),
            }],
            ..Default::default()
        };
        app.reconcile_crash_upload();
        let id = app
            .crash_upload
            .dialog()
            .expect("a dialog for the pending record")
            .id
            .clone();
        app.crash_upload.accept(&id, now_unix());

        for _ in 0..10_000 {
            app.reconcile_crash_upload();
            if !created.lock().expect("lock the times").is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            created.lock().expect("lock the times").as_slice(),
            [crash_time],
            "the envelope must carry the crash's own time, not the offering launch's"
        );
    }
}
