//! The sender behind the deferred crash upload: one `PUT reports/{id}`.
//!
//! [`crate::crash_upload`] is policy and deliberately has no network code; this
//! module is the wire. A build installs it only when it compiled an endpoint
//! in (`RIVULET_CRASH_UPLOAD_URL`, see `docs/logging.md`), so a shipped build
//! without one still has no way to send anything.
//!
//! The transport sees only a [`CrashEnvelope`]: no record, no log path, no
//! home directory. It classifies the answer into the three outcomes the queue
//! understands — stored, try later, refused for good — and never turns a
//! service's text into more than one short line, because that line is shown in
//! Settings and never written to disk.

use std::time::Duration;

use crate::crash_upload::{CrashEnvelope, CrashUploadTransport, UploadOutcome};

/// Longest one attempt may take, in seconds.
///
/// One budget instead of separate connect and read timeouts: ureq's global
/// timeout is end-to-end and already covers the connect, and a collector that
/// answers in 25 s is as dead to the queue as one that never connects. The
/// GUI's 60 s attempt deadline stays as the net for a transport that ignores
/// this one.
const UPLOAD_TIMEOUT_SECONDS: u64 = 30;

/// Sends envelopes to `{endpoint}/reports/{id}`.
///
/// One instance per application: the [`ureq::Agent`] keeps its connection
/// pool, and the worker calls [`CrashUploadTransport::upload`] on one thread
/// at a time.
pub struct HttpCrashUploadTransport {
    /// The compiled-in base URL, without a trailing slash.
    endpoint: String,
    /// The HTTP client: statuses come back as statuses, redirects are not
    /// followed, and both timeouts are bounded.
    agent: ureq::Agent,
}

impl HttpCrashUploadTransport {
    /// The transport for `endpoint`, or `None` if the endpoint is unusable.
    ///
    /// Only `https://` with a host is accepted: the envelope names the user's
    /// home directory and the report's text, so a plaintext endpoint would
    /// leak more than the report. `http://` on the loopback interface is the
    /// one exception — it cannot leave the machine, and it is what a test
    /// needs. A query, a fragment, a userinfo or whitespace is refused
    /// outright: the path is fixed by the contract, so an endpoint that
    /// already carries one would put a different URL on the wire.
    pub fn new(endpoint: &str) -> Option<Self> {
        let endpoint = endpoint.trim().trim_end_matches('/');
        if !is_acceptable_endpoint(endpoint) {
            return None;
        }
        let config = ureq::config::Config::builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(UPLOAD_TIMEOUT_SECONDS)))
            .build();
        Some(Self {
            endpoint: endpoint.to_owned(),
            agent: ureq::Agent::new_with_config(config),
        })
    }

    /// The request URL of `id`: the endpoint plus the contract's path.
    ///
    /// Also the capability link when the service names none: the service
    /// stores the report under this URL, so it is where the report is.
    pub fn report_url(&self, id: &str) -> String {
        format!("{}/reports/{}", self.endpoint, id)
    }
}

impl CrashUploadTransport for HttpCrashUploadTransport {
    fn upload(&mut self, envelope: &CrashEnvelope) -> UploadOutcome {
        let url = self.report_url(&envelope.id);
        let body = match serde_json::to_vec(envelope) {
            Ok(body) => body,
            // The envelope serializes by construction; if it ever stops, the
            // report is a local file and a retry cannot fix a broken encoder.
            Err(_) => {
                return UploadOutcome::Rejected {
                    reason: "the report could not be encoded".to_owned(),
                }
            }
        };
        let sent = self
            .agent
            .put(&url)
            .header("content-type", "application/json")
            .send(&body[..]);
        match sent {
            Ok(response) => {
                let headers = response.headers();
                let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
                classify(
                    response.status().as_u16(),
                    header("location"),
                    header("retry-after"),
                    &url,
                )
            }
            // Offline, a refused connection or a timeout: a transient
            // failure of the sender, so the local schedule decides.
            Err(_) => UploadOutcome::Retry { after: None },
        }
    }
}

/// Turn one service answer into the queue's three outcomes.
///
/// `location` is the `Location` header, `retry_after` the `Retry-After`
/// value, and `request_url` the capability link when the service names none.
///
/// A redirect is a refusal, not a second destination: the agent does not
/// follow one, and re-sending a report to wherever an endpoint points is
/// exactly the unreviewed hop the compiled-in endpoint exists to prevent.
fn classify(
    status: u16,
    location: Option<&str>,
    retry_after: Option<&str>,
    request_url: &str,
) -> UploadOutcome {
    match status {
        200..=299 => UploadOutcome::Delivered {
            url: capability_link(location, request_url),
        },
        // The collector contract's transient set: offline reaches the error
        // branch above, and these are the statuses a service uses to say
        // "later" without meaning "never".
        408 | 425 | 429 | 500..=599 => UploadOutcome::Retry {
            after: retry_after_seconds(retry_after).map(Duration::from_secs),
        },
        // 3xx and every other 4xx, including the contract's 400, 409 (another
        // body under this id) and 413.
        _ => UploadOutcome::Rejected {
            reason: format!("HTTP {status}"),
        },
    }
}

/// The link a delivered report is reachable at.
///
/// The service's `Location` wins, but only as an absolute `https://` link:
/// the ledger offers to open it, so a relative or plaintext value must not
/// become a button that points somewhere else.
fn capability_link(location: Option<&str>, request_url: &str) -> String {
    match location.map(str::trim) {
        Some(location) if location.starts_with("https://") => location.to_owned(),
        _ => request_url.to_owned(),
    }
}

/// `Retry-After` in delta-seconds, as the collector contract sends it.
///
/// An HTTP-date is not parsed: the local schedule is a fine fallback, and a
/// second parser for a value the queue clamps anyway would be surface without
/// a user. Zero is ignored for the same reason — it would mean "now".
fn retry_after_seconds(value: Option<&str>) -> Option<u64> {
    value?
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|seconds| *seconds > 0)
}

/// Whether a compiled endpoint may carry a report.
///
/// The whole authority is checked, not just the scheme: `https:///reports`
/// has no host, and a URL with a query, a fragment or a userinfo would put
/// something other than `{endpoint}/reports/{id}` on the wire.
fn is_acceptable_endpoint(endpoint: &str) -> bool {
    let (secure, rest) = match endpoint.strip_prefix("https://") {
        Some(rest) => (true, rest),
        None => match endpoint.strip_prefix("http://") {
            Some(rest) => (false, rest),
            None => return false,
        },
    };
    if rest.contains(['?', '#', '@']) || rest.contains(char::is_whitespace) {
        return false;
    }
    let host = host_of(rest);
    if host.is_empty() {
        return false;
    }
    secure || is_loopback_host(host)
}

/// The host part of `rest` — scheme remainder, path included — without the
/// port or the IPv6 brackets. Empty when there is no host at all.
fn host_of(rest: &str) -> &str {
    let authority = rest.split('/').next().unwrap_or_default();
    match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    }
}

/// Whether `host` is the loopback interface.
fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{self, Receiver};

    /// Serve exactly one HTTP request with `response`, returning the base URL
    /// and the raw request the transport sent.
    ///
    /// A real socket instead of a mocked agent: the contract is the wire
    /// format, so a test that never serializes a request cannot pin it.
    fn serve_once(response: &'static str) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a loopback port");
        let address = listener.local_addr().expect("the bound address");
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept one connection");
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            let header_end = loop {
                let read = stream.read(&mut chunk).expect("read the request");
                assert!(read > 0, "the client closed before the headers ended");
                request.extend_from_slice(&chunk[..read]);
                if let Some(position) = request.windows(4).position(|window| window == b"\r\n\r\n")
                {
                    break position + 4;
                }
            };
            let head = String::from_utf8_lossy(&request[..header_end]).to_ascii_lowercase();
            let length: usize = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(0);
            while request.len() - header_end < length {
                let read = stream.read(&mut chunk).expect("read the body");
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
            }
            stream
                .write_all(response.as_bytes())
                .expect("answer the request");
            stream.flush().expect("flush the answer");
            let _ = sender.send(String::from_utf8_lossy(&request).to_string());
        });
        (format!("http://{address}"), receiver)
    }

    fn envelope(id: &str) -> CrashEnvelope {
        CrashEnvelope {
            id: id.to_owned(),
            title: "Crash report (panic)".to_owned(),
            body: "## Crash report\n\nboom\n".to_owned(),
            app_version: "0.65.0-alpha.55".to_owned(),
            platform: "linux".to_owned(),
            created_unix: 1_800_000_000,
            redacted_stream_urls: 1,
            redacted_home_paths: 0,
        }
    }

    fn request_of(receiver: &Receiver<String>) -> (String, String) {
        let raw = receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("the transport must send one request");
        let mut parts = raw.splitn(2, "\r\n\r\n");
        let head = parts.next().unwrap_or_default().to_owned();
        let body = parts.next().unwrap_or_default().to_owned();
        (head, body)
    }

    #[test]
    fn a_report_is_put_to_the_contract_path_as_json() {
        let id = "a".repeat(64);
        let (base, received) = serve_once(
            "HTTP/1.1 201 Created\r\n\
             Location: https://reports.example.invalid/r/1\r\n\
             Content-Length: 0\r\n\
             Connection: close\r\n\r\n",
        );
        let mut transport = HttpCrashUploadTransport::new(&base).expect("a loopback endpoint");

        assert_eq!(
            transport.upload(&envelope(&id)),
            UploadOutcome::Delivered {
                url: "https://reports.example.invalid/r/1".to_owned(),
            },
            "a 201 stores the report and names a capability link"
        );

        let (head, body) = request_of(&received);
        let head = head.to_ascii_lowercase();
        assert!(
            head.starts_with(&format!("put /reports/{id} http/1.1")),
            "the contract path and method are the request: {head}"
        );
        assert!(
            head.contains("content-type: application/json"),
            "the body must announce itself as JSON: {head}"
        );
        let parsed: serde_json::Value =
            serde_json::from_str(&body).expect("the envelope travels as JSON");
        assert_eq!(parsed["id"], id);
        assert_eq!(parsed["platform"], "linux");
        assert_eq!(parsed["redacted_stream_urls"], 1);
    }

    #[test]
    fn a_repeat_delivery_without_a_location_uses_the_request_url() {
        let id = "b".repeat(64);
        let response = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (base, received) = serve_once(response);
        let mut transport = HttpCrashUploadTransport::new(&base).expect("a loopback endpoint");
        assert_eq!(
            transport.upload(&envelope(&id)),
            UploadOutcome::Delivered {
                url: format!("{base}/reports/{id}"),
            },
            "without a Location the request URL is the link"
        );
        let _ = request_of(&received);
    }

    #[test]
    fn a_refusal_is_permanent_and_names_only_the_status() {
        let (base, received) = serve_once(
            "HTTP/1.1 413 Payload Too Large\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        let mut transport = HttpCrashUploadTransport::new(&base).expect("a loopback endpoint");
        assert_eq!(
            transport.upload(&envelope(&"c".repeat(64))),
            UploadOutcome::Rejected {
                reason: "HTTP 413".to_owned(),
            },
            "a refusal carries no service text, only the status"
        );
        let _ = request_of(&received);
    }

    #[test]
    fn a_rate_limit_carries_the_retry_after() {
        let (base, received) = serve_once(
            "HTTP/1.1 429 Too Many Requests\r\n\
             Retry-After: 90\r\n\
             Content-Length: 0\r\n\
             Connection: close\r\n\r\n",
        );
        let mut transport = HttpCrashUploadTransport::new(&base).expect("a loopback endpoint");
        assert_eq!(
            transport.upload(&envelope(&"d".repeat(64))),
            UploadOutcome::Retry {
                after: Some(Duration::from_secs(90)),
            },
            "429 asks for a later attempt, and says when"
        );
        let _ = request_of(&received);
    }

    #[test]
    fn an_unreachable_endpoint_is_a_retry() {
        // Bind a port and drop the listener: nothing accepts the connection,
        // which is what an offline launch looks like.
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a loopback port");
        let address = listener.local_addr().expect("the bound address");
        drop(listener);
        let mut transport =
            HttpCrashUploadTransport::new(&format!("http://{address}")).expect("loopback");
        assert_eq!(
            transport.upload(&envelope(&"e".repeat(64))),
            UploadOutcome::Retry { after: None },
            "a refused connection is transient, never a permanent refusal"
        );
    }

    #[test]
    fn only_https_or_loopback_plaintext_may_carry_a_report() {
        for accepted in [
            "https://reports.example.invalid",
            "https://reports.example.invalid/",
            "https://reports.example.invalid/base/",
            "http://127.0.0.1:8080",
            "http://localhost:8080/",
            "http://[::1]:8080",
            "https://reports.example.invalid:8443/base",
        ] {
            assert!(
                HttpCrashUploadTransport::new(accepted).is_some(),
                "{accepted} must be usable"
            );
        }
        for refused in [
            "",
            "https://",
            "http://reports.example.invalid",
            "reports.example.invalid",
            "ftp://reports.example.invalid",
            // No host at all: the old check only looked for a non-empty
            // remainder, so these reached ureq and failed as a retry forever.
            "https:///reports",
            "http:///reports",
            // Anything that would end up on the wire next to the contract
            // path, or in front of the host, is refused instead of appended.
            "https://reports.example.invalid/?a=1",
            "https://reports.example.invalid/#frag",
            "https://user:pass@reports.example.invalid",
            "https://reports example.invalid",
            "http://localhost:8080?x=1",
        ] {
            assert!(
                HttpCrashUploadTransport::new(refused).is_none(),
                "{refused} must be refused: a report does not travel in the clear"
            );
        }
    }

    /// The agent, not just `classify`: a `3xx` must come back as a response
    /// the classifier can refuse. If ureq turned the refused redirect into an
    /// error instead, the queue would read it as a transient failure and retry
    /// the same hop three times a launch, forever.
    #[test]
    fn a_redirect_from_the_service_is_a_refusal() {
        let response = concat!(
            "HTTP/1.1 302 Found\r\n",
            "Location: https://elsewhere.invalid/r\r\n",
            "Content-Length: 0\r\n",
            "Connection: close\r\n\r\n"
        );
        let (base, received) = serve_once(response);
        let mut transport = HttpCrashUploadTransport::new(&base).expect("a loopback endpoint");
        assert_eq!(
            transport.upload(&envelope(&"f".repeat(64))),
            UploadOutcome::Rejected {
                reason: "HTTP 302".to_owned(),
            },
            "a redirect must be refused, not retried and not followed"
        );
        let _ = request_of(&received);
    }

    #[test]
    fn a_redirect_is_a_refusal_not_a_second_destination() {
        let url = "https://reports.example.invalid/reports/1";
        assert_eq!(
            classify(302, Some("https://elsewhere.invalid/r"), None, url),
            UploadOutcome::Rejected {
                reason: "HTTP 302".to_owned(),
            },
            "a redirect must not move the report to an unreviewed host"
        );
    }

    #[test]
    fn a_relative_location_falls_back_to_the_request_url() {
        let url = "https://reports.example.invalid/reports/1";
        for location in [Some("/reports/1"), Some("http://plain.invalid/r"), None] {
            assert_eq!(
                classify(201, location, None, url),
                UploadOutcome::Delivered {
                    url: url.to_owned()
                },
                "{location:?} is not an absolute https link"
            );
        }
    }

    #[test]
    fn a_retry_after_that_is_a_date_is_ignored() {
        let url = "https://reports.example.invalid/reports/1";
        assert_eq!(
            classify(503, None, Some("Wed, 21 Oct 2015 07:28:00 GMT"), url),
            UploadOutcome::Retry { after: None },
            "an unparseable hint falls back to the local schedule"
        );
        assert_eq!(
            classify(503, None, Some("0"), url),
            UploadOutcome::Retry { after: None },
            "a zero delay is the local schedule, not an immediate storm"
        );
    }
}
