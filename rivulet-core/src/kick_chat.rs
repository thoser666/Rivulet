//! Optional Kick chat reader for the streamer-facing chat dock.
//!
//! Kick exposes chat through a Pusher WebSocket (the same infrastructure the
//! kick.com web app uses). This module mirrors the Twitch chat worker design:
//!
//! 1. **Pure parsing** — [`parse_kick_event`] turns one Pusher `chat_message`
//!    JSON payload into a [`ChatMessage`] without any I/O.
//! 2. **Non-blocking** — all socket I/O happens on a worker thread; the GUI
//!    enqueues connect/disconnect and polls a channel for messages.
//! 3. **Testable endpoints** — the WebSocket URL and the Kick API base are
//!    configurable, so CI runs the real worker against a local WebSocket
//!    server (`tungstenite::accept`) plus a local HTTP listener for the
//!    chatroom resolution, deterministically.
//! 4. **Privacy-safe** — only the configured slug and (optionally) a session
//!    token for sending are transmitted; tokens are never logged.
//!
//! The Pusher endpoint may be `ws://` or `wss://`. A `wss://` endpoint is
//! wrapped in a rustls client stream that trusts the operating system's
//! certificate store, so an installation behind a TLS requirement reaches the
//! same chat as one that allows the plain endpoint.
//!
//! Sending is gated on a session token: the worker POSTs to the Kick message
//! endpoint with the token as a Bearer credential (anonymous clients cannot
//! send on Kick).

use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tungstenite::stream::MaybeTlsStream;

use crossbeam_channel::{unbounded, Receiver, Sender};

use crate::twitch_chat::{ChatConnState, ChatMessage};

/// Config for connecting to Kick chat. Defaults to the public Pusher endpoint
/// and Kick API; tests override them with local listeners.
#[derive(Clone, PartialEq, Eq)]
pub struct KickChatConfig {
    /// Pusher WebSocket URL (`ws://` or `wss://`). Defaults to the public
    /// `ws-us2` endpoint Kick uses with the client app key. A `wss://` URL is
    /// wrapped in TLS with the OS certificate store.
    pub ws_endpoint: String,
    /// Kick API base (`https://kick.com`). Used for chatroom resolution and
    /// message sending; tests point it at a local listener.
    pub api_base: String,
    /// Channel slug to resolve (e.g. `forsen`).
    pub channel: String,
    /// Session token (`x-sess-token` style) for sending. Empty = read-only.
    pub token: String,
}

/// The session token is a credential, so `Debug` is written by hand and reports
/// it as `<redacted>` - a `{:?}` of this config must never reach a log line or
/// a panic message (CodeQL `rust/cleartext-logging`). Everything else stays
/// readable.
impl std::fmt::Debug for KickChatConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KickChatConfig")
            .field("ws_endpoint", &self.ws_endpoint)
            .field("api_base", &self.api_base)
            .field("channel", &self.channel)
            .field("token", &"<redacted>")
            .finish()
    }
}

impl Default for KickChatConfig {
    fn default() -> Self {
        Self {
            // The app key below is the public client key the kick.com web
            // app ships with; it changes rarely but is not part of the
            // product promise. The endpoint is overridable for tests.
            ws_endpoint: "ws://ws-us2.pusher.com/app/eb1d5f283081a6698b56?protocol=7&client=js&version=8.3.0&flash=false"
                .to_owned(),
            api_base: "https://kick.com".to_owned(),
            channel: String::new(),
            token: String::new(),
        }
    }
}

/// Parse one Pusher chat event payload into a chat message.
///
/// Kick delivers chat as `App\Events\ChatMessageEvent` events whose `data`
/// object looks like:
///
/// ```json
/// {
///   "id": "123",
///   "content": "hello",
///   "sender": {
///     "username": "viewer",
///     "identity": { "color": "#FF0000", "badges": [{"type":"broadcaster"}] }
///   },
///   "type": "message"
/// }
/// ```
///
/// Pure and deterministic — no I/O. Returns `None` for non-message events
/// (subscription acks, connection events, deleted messages, …).
pub fn parse_kick_event(payload: &str) -> Option<ChatMessage> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    let event = value.get("event")?.as_str()?;
    if !event.ends_with("ChatMessageEvent") {
        return None;
    }
    let data = value.get("data")?;
    let content = data.get("content")?.as_str()?;
    let text = content.trim();
    if text.is_empty() {
        return None;
    }
    let sender = data.get("sender")?;
    let user = sender
        .get("username")
        .and_then(|u| u.as_str())
        .unwrap_or("viewer")
        .to_owned();
    let identity = sender.get("identity");
    let mut color = identity
        .and_then(|i| i.get("color"))
        .and_then(|c| c.as_str())
        .map(str::to_owned);
    if color.as_deref() == Some("#000000") || color.as_deref() == Some("") {
        color = None;
    }
    let mut badges: Vec<String> = Vec::new();
    let mut broadcaster = false;
    if let Some(badge_list) = identity
        .and_then(|i| i.get("badges"))
        .and_then(|b| b.as_array())
    {
        for badge in badge_list {
            if let Some(kind) = badge.get("type").and_then(|t| t.as_str()) {
                if kind == "broadcaster" {
                    broadcaster = true;
                }
                badges.push(kind.to_owned());
            }
        }
    }
    Some(ChatMessage {
        user,
        text: text.to_owned(),
        action: false,
        color,
        badges,
        broadcaster,
        // Kick chat has no IRC-style message id; replies are not supported.
        id: None,
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        platform: Some(crate::chat::ChatPlatform::Kick),
        source_room_id: None,
    })
}

/// Parse one Pusher engagement-event payload into an [`crate::alerts_ingest::AlertEvent`].
///
/// Kick delivers engagement events on the same chatroom Pusher channel as
/// chat messages. Handled shapes (event name suffix → kind):
///
/// - `SubscriptionEvent` → [`crate::alerts_ingest::AlertKind::Subscribe`] (tier from
///   `data.subscription_plan_name`, falling back to `subscription_plan`)
/// - `GiftedSubscriptionsEvent` → [`crate::alerts_ingest::AlertKind::GiftSub`] (count from
///   `data.gifted_usernames` length, or `data.quantity`, gifter from
///   `data.gifter_username`/`data.username`)
///
/// Everything else (chat messages, deletion events, Pusher protocol events)
/// yields `None`. Pure and deterministic — no I/O. Names are sanitized by
/// [`crate::alerts_ingest::AlertEvent`] validation at queue time, and the
/// event carries no tokens.
pub fn parse_kick_alert_event(payload: &str) -> Option<crate::alerts_ingest::AlertEvent> {
    use crate::alerts_ingest::{AlertEvent, AlertKind};

    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    let event = value.get("event")?.as_str()?;
    let data = value.get("data")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if event.ends_with("SubscriptionEvent") && !event.ends_with("GiftedSubscriptionsEvent") {
        let user = data
            .get("username")
            .and_then(|u| u.as_str())
            .map(str::trim)
            .filter(|u| !u.is_empty())?;
        let tier = data
            .get("subscription_plan_name")
            .and_then(|t| t.as_str())
            .or_else(|| data.get("subscription_plan").and_then(|t| t.as_str()))
            .map(str::to_owned)
            .unwrap_or_else(|| "Tier 1".to_owned());
        return Some(AlertEvent {
            kind: AlertKind::Subscribe,
            user: user.to_owned(),
            recipient: None,
            count: 0,
            tier: Some(tier),
            amount: None,
            currency: None,
            message: None,
            timestamp: now,
            platform: Some(crate::chat::ChatPlatform::Kick),
        });
    }
    if event.ends_with("GiftedSubscriptionsEvent") {
        let user = data
            .get("gifter_username")
            .or_else(|| data.get("username"))
            .and_then(|u| u.as_str())
            .map(str::trim)
            .filter(|u| !u.is_empty())?;
        let count = data
            .get("gifted_usernames")
            .and_then(|g| g.as_array())
            .map(|list| list.len() as u32)
            .or_else(|| {
                data.get("quantity")
                    .and_then(|q| q.as_u64())
                    .map(|q| q as u32)
            })
            .unwrap_or(1)
            .max(1);
        return Some(AlertEvent {
            kind: AlertKind::GiftSub,
            user: user.to_owned(),
            recipient: None,
            count,
            tier: None,
            amount: None,
            currency: None,
            message: None,
            timestamp: now,
            platform: Some(crate::chat::ChatPlatform::Kick),
        });
    }
    None
}

/// Resolve the numeric chatroom id for a channel slug via the Kick API
/// (`GET {api_base}/api/v2/channels/{slug}` → `chatroom.id`). Deterministic
/// against a local listener in tests.
pub fn kick_chatroom_id(api_base: &str, slug: &str) -> anyhow::Result<u64> {
    let slug = slug.trim().trim_start_matches('/');
    if slug.is_empty() {
        anyhow::bail!("empty Kick channel slug");
    }
    let url = format!("{api_base}/api/v2/channels/{slug}");
    let response = ureq::get(&url)
        .header("User-Agent", "rivulet-kick-chat")
        .call()?;
    let body = response.into_body().read_to_string()?;
    let value: serde_json::Value = serde_json::from_str(&body)?;
    let id = value
        .get("chatroom")
        .and_then(|c| c.get("id"))
        .and_then(|i| i.as_u64())
        .ok_or_else(|| anyhow::anyhow!("Kick channel response has no chatroom id"))?;
    Ok(id)
}

/// Send a chat message on Kick via the message REST endpoint. Gated on a
/// session token (anonymous clients cannot send).
pub fn kick_send_message(
    api_base: &str,
    chatroom_id: u64,
    token: &str,
    text: &str,
) -> anyhow::Result<()> {
    let text = text.trim();
    if text.is_empty() {
        anyhow::bail!("empty message");
    }
    if token.trim().is_empty() {
        anyhow::bail!("Kick sending requires a session token");
    }
    let url = format!("{api_base}/api/v2/messages/send/{chatroom_id}");
    let body = serde_json::json!({ "content": text });
    let response = ureq::post(&url)
        .header("User-Agent", "rivulet-kick-chat")
        .header("Authorization", format!("Bearer {}", token.trim()))
        .send_json(body)?;
    response.into_body().read_to_string()?;
    Ok(())
}

/// Handle to a running Kick chat worker. Non-blocking by construction.
pub struct KickChat {
    tx: Option<Sender<Msg>>,
    messages: Option<Receiver<ChatMessage>>,
    alerts: Option<Receiver<crate::alerts_ingest::AlertEvent>>,
    stop: Arc<AtomicBool>,
    conn: Arc<std::sync::atomic::AtomicU8>,
}

enum Msg {
    Disconnect,
    SendMessage(String),
}

impl KickChat {
    /// Spawn the worker. Returns a disabled handle when the slug is empty.
    pub fn new(config: &KickChatConfig) -> Self {
        if config.channel.trim().is_empty() {
            return Self::disabled();
        }
        let (tx, rx) = unbounded();
        let (msg_tx, msg_rx) = unbounded();
        let (alert_tx, alert_rx) = unbounded();
        let stop = Arc::new(AtomicBool::new(false));
        let conn = Arc::new(std::sync::atomic::AtomicU8::new(0));
        let worker_conn = Arc::clone(&conn);
        let worker_stop = Arc::clone(&stop);
        let cfg = config.clone();
        let spawned = std::thread::Builder::new()
            .name("rivulet-kick-chat".to_owned())
            .spawn(move || worker_loop(rx, cfg, worker_stop, worker_conn, msg_tx, alert_tx))
            .is_ok();
        if !spawned {
            return Self::disabled();
        }
        Self {
            tx: Some(tx),
            messages: Some(msg_rx),
            alerts: Some(alert_rx),
            stop,
            conn,
        }
    }

    fn disabled() -> Self {
        Self {
            tx: None,
            messages: None,
            alerts: None,
            stop: Arc::new(AtomicBool::new(true)),
            conn: Arc::new(std::sync::atomic::AtomicU8::new(0)),
        }
    }

    /// Whether a worker is actually running.
    pub fn enabled(&self) -> bool {
        self.tx.is_some()
    }

    /// Current connection state for the GUI status line.
    pub fn connection_state(&self) -> ChatConnState {
        match self.conn.load(Ordering::SeqCst) {
            2 => ChatConnState::Disconnected,
            1 => ChatConnState::Connected,
            _ => ChatConnState::Off,
        }
    }

    /// Receiver for parsed chat messages, polled by the GUI each frame.
    pub fn messages(&self) -> Option<&Receiver<ChatMessage>> {
        self.messages.as_ref()
    }

    /// Receiver for parsed engagement events (subscriptions/gifts), drained
    /// by the GUI into the local alert ingest queue each frame.
    pub fn alerts(&self) -> Option<&Receiver<crate::alerts_ingest::AlertEvent>> {
        self.alerts.as_ref()
    }

    /// Enqueue a chat message to send. Returns `false` when the worker is
    /// disabled or the text is empty; the actual REST call happens on the
    /// worker thread.
    pub fn send_message(&self, text: &str) -> bool {
        match &self.tx {
            Some(tx) => {
                let text = text.trim();
                if text.is_empty() {
                    return false;
                }
                let _ = tx.try_send(Msg::SendMessage(text.to_owned()));
                true
            }
            None => false,
        }
    }

    /// Stop the worker. Safe to call repeatedly.
    pub fn disconnect(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Disconnect);
        }
        self.tx = None;
    }
}

impl Drop for KickChat {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Disconnect);
        }
    }
}

fn worker_loop(
    rx: Receiver<Msg>,
    cfg: KickChatConfig,
    stop: Arc<AtomicBool>,
    conn: Arc<std::sync::atomic::AtomicU8>,
    msg_tx: Sender<ChatMessage>,
    alert_tx: Sender<crate::alerts_ingest::AlertEvent>,
) {
    let mut backoff = 1u64;
    while !stop.load(Ordering::SeqCst) {
        conn.store(1, Ordering::SeqCst);
        match run_session(&cfg, &msg_tx, &alert_tx, &rx) {
            Ok(()) => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                conn.store(2, Ordering::SeqCst);
                std::thread::sleep(Duration::from_secs(backoff));
            }
            Err(e) => {
                conn.store(2, Ordering::SeqCst);
                tracing::warn!(error = %e, backoff_secs = backoff, "Kick chat connection failed");
                std::thread::sleep(Duration::from_secs(backoff));
                backoff = (backoff * 2).min(30);
            }
        }
    }
}

/// Split a `ws://host:port/path` or `wss://host:port/path` URL into host and
/// port (80/443 defaults). The scheme also decides whether the caller wraps
/// the socket in TLS.
fn ws_host_port(url: &str) -> anyhow::Result<(String, u16)> {
    let rest = url
        .strip_prefix("ws://")
        .or_else(|| url.strip_prefix("wss://"))
        .ok_or_else(|| anyhow::anyhow!("unsupported Kick WebSocket URL: {url}"))?;
    let hostport = rest.split('/').next().unwrap_or(rest);
    match hostport.rsplit_once(':') {
        Some((host, port)) => {
            let port: u16 = port
                .parse()
                .map_err(|_| anyhow::anyhow!("bad port in Kick WebSocket URL: {url}"))?;
            Ok((host.to_owned(), port))
        }
        None => Ok((
            hostport.to_owned(),
            if url.starts_with("wss://") { 443 } else { 80 },
        )),
    }
}

/// Read timeout of the message loop.
///
/// Short so outbound messages are handled promptly between reads;
/// `WouldBlock`/`TimedOut` means "no input yet" and the loop drains the
/// outbound queue.
const READ_TIMEOUT: Duration = Duration::from_millis(500);

/// Budget for the TCP, TLS and WebSocket handshakes.
///
/// [`READ_TIMEOUT`] is far too short for a TLS handshake over a real network,
/// so the stream keeps this budget until it is connected.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Connect the Pusher WebSocket, wrapping the socket in TLS for `wss://`.
///
/// `connector` is `None` in production, which trusts the operating system's
/// certificate store; the TLS test passes a rustls connector that trusts the
/// local test certificate instead.
fn connect_websocket(
    cfg: &KickChatConfig,
    connector: Option<tungstenite::Connector>,
) -> anyhow::Result<tungstenite::WebSocket<MaybeTlsStream<TcpStream>>> {
    let (host, port) = ws_host_port(&cfg.ws_endpoint)?;
    // Connect manually so the handshake timeout applies before the request
    // (`tungstenite::connect` does not expose the underlying stream).
    let tcp = TcpStream::connect((host.as_str(), port))?;
    tcp.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    let stream = if cfg.ws_endpoint.starts_with("wss://") {
        MaybeTlsStream::Rustls(tls_stream(&host, tcp, connector)?)
    } else {
        MaybeTlsStream::Plain(tcp)
    };
    let (ws, _) = tungstenite::client::client_with_config(cfg.ws_endpoint.as_str(), stream, None)
        .map_err(|e| anyhow::anyhow!("Kick WebSocket handshake failed: {e}"))?;
    set_read_timeout(ws.get_ref(), READ_TIMEOUT)?;
    Ok(ws)
}

/// Wrap `tcp` in a rustls client stream for `host`.
///
/// The handshake is driven to completion here so a certificate or protocol
/// failure is reported as a TLS error instead of as a WebSocket handshake that
/// never finishes.
fn tls_stream(
    host: &str,
    tcp: TcpStream,
    connector: Option<tungstenite::Connector>,
) -> anyhow::Result<rustls::StreamOwned<rustls::ClientConnection, TcpStream>> {
    let config = match connector {
        Some(tungstenite::Connector::Rustls(config)) => config,
        Some(_) => anyhow::bail!("the Kick WebSocket needs a rustls TLS connector"),
        None => Arc::new(native_roots_config()?),
    };
    let server_name = rustls::pki_types::ServerName::try_from(host.to_owned())
        .map_err(|_| anyhow::anyhow!("invalid Kick WebSocket host: {host}"))?;
    let mut stream = rustls::StreamOwned::new(
        rustls::ClientConnection::new(config, server_name)
            .map_err(|e| anyhow::anyhow!("Kick TLS setup failed: {e}"))?,
        tcp,
    );
    {
        let rustls::StreamOwned { conn, sock } = &mut stream;
        conn.complete_io(sock)?;
    }
    Ok(stream)
}

/// Client TLS config that trusts the operating system's certificate store,
/// the same roots the EventSub WebSocket transport uses.
fn native_roots_config() -> anyhow::Result<rustls::ClientConfig> {
    install_crypto_provider();
    let loaded = rustls_native_certs::load_native_certs();
    let mut roots = rustls::RootCertStore::empty();
    for cert in loaded.certs {
        roots.add(cert)?;
    }
    if roots.is_empty() {
        anyhow::bail!("no trusted root certificates for the Kick WebSocket");
    }
    Ok(rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth())
}

/// Install rustls' `ring` provider once per process.
///
/// `ring` is the provider the workspace enables (ureq selects it); installing
/// it explicitly keeps the build independent of which crate configured rustls
/// first.
fn install_crypto_provider() {
    static PROVIDER: std::sync::Once = std::sync::Once::new();
    PROVIDER.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Put `timeout` on the TCP stream under an optional TLS layer.
fn set_read_timeout(stream: &MaybeTlsStream<TcpStream>, timeout: Duration) -> anyhow::Result<()> {
    match stream {
        MaybeTlsStream::Plain(tcp) => tcp.set_read_timeout(Some(timeout))?,
        MaybeTlsStream::Rustls(tls) => tls.sock.set_read_timeout(Some(timeout))?,
        _ => {}
    }
    Ok(())
}

fn run_session(
    cfg: &KickChatConfig,
    msg_tx: &Sender<ChatMessage>,
    alert_tx: &Sender<crate::alerts_ingest::AlertEvent>,
    rx: &Receiver<Msg>,
) -> anyhow::Result<()> {
    let chatroom_id = kick_chatroom_id(&cfg.api_base, &cfg.channel)?;

    let mut ws = connect_websocket(cfg, None)?;

    // Pusher handshake: subscribe to the chatroom channel.
    let subscribe = serde_json::json!({
        "event": "pusher:subscribe",
        "data": { "auth": "", "channel": format!("chatrooms.{chatroom_id}.v2") }
    });
    ws.send(tungstenite::Message::Text(subscribe.to_string().into()))?;

    // Static message: no config-derived value in log sinks (the config
    // carries the session token; rust/cleartext-logging).
    tracing::info!("Kick chat connected");

    loop {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Disconnect => return Ok(()),
                Msg::SendMessage(text) => {
                    if let Err(e) = kick_send_message(&cfg.api_base, chatroom_id, &cfg.token, &text)
                    {
                        tracing::warn!(error = %e, "Kick send failed");
                    }
                }
            }
        }
        match ws.read() {
            Ok(tungstenite::Message::Text(text)) => {
                if let Some(event) = parse_kick_alert_event(text.as_str()) {
                    let _ = alert_tx.send(event);
                }
                if let Some(message) = parse_kick_event(text.as_str()) {
                    if !message.is_empty_artifact() {
                        let _ = msg_tx.send(message);
                    }
                }
            }
            // Ping is answered automatically by tungstenite; a Close ends
            // the session (the worker reconnects with backoff).
            Ok(tungstenite::Message::Close(_)) => return Ok(()),
            Ok(tungstenite::Message::Ping(_)) => {}
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(tungstenite::Error::ConnectionClosed) => return Ok(()),
            Err(e) => return Err(anyhow::anyhow!("Kick WebSocket error: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::wait_until;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Read one complete HTTP request (headers plus any body announced via
    /// `Content-Length`) from the socket. The fixture must fully drain the
    /// request before answering: responding (and dropping the socket) while
    /// the client is still sending unread bytes makes Windows close with
    /// `WSAECONNRESET` (os error 10054) instead of a clean FIN, which failed
    /// the YouTube worker smoke intermittently until it was fixed there; the
    /// same fixture pattern is used for the Kick chatroom-resolution HTTP
    /// endpoints (see also youtube_chat.rs::drain_request).
    fn drain_http_request(stream: &mut std::net::TcpStream) -> std::io::Result<()> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let header_end = loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
            let n = stream.read(&mut chunk)?;
            if n == 0 {
                return Ok(()); // client closed; nothing more to expect
            }
            buf.extend_from_slice(&chunk[..n]);
        };
        // Drain a request body announced via Content-Length (POST send).
        let headers = String::from_utf8_lossy(&buf[..header_end]);
        let content_length = headers
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .and_then(|value| value.trim().parse::<usize>().ok())
            })
            .unwrap_or(0);
        let mut received = buf.len();
        let needed = header_end + content_length;
        while received < needed {
            let n = stream.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            received += n;
        }
        Ok(())
    }

    #[test]
    fn parses_chat_message_event() {
        // r##"…"## because the JSON contains a "# sequence ("#00FF00").
        let payload = r##"{
            "event": "App\\Events\\ChatMessageEvent",
            "data": {
                "id": "1",
                "content": "hello kick",
                "sender": {
                    "username": "ViewerOne",
                    "identity": { "color": "#00FF00", "badges": [{"type":"broadcaster"}] }
                },
                "type": "message"
            }
        }"##;
        let msg = parse_kick_event(payload).expect("message");
        assert_eq!(msg.user, "ViewerOne");
        assert_eq!(msg.text, "hello kick");
        assert_eq!(msg.color.as_deref(), Some("#00FF00"));
        assert!(msg.badges.contains(&"broadcaster".to_owned()));
        assert!(msg.broadcaster);
        assert_eq!(
            msg.platform,
            Some(crate::chat::ChatPlatform::Kick),
            "the kick parser must tag its messages"
        );
    }

    #[test]
    fn ignores_non_message_events() {
        assert!(
            parse_kick_event(r#"{"event":"pusher:connection_established","data":"{}"}"#).is_none()
        );
        assert!(
            parse_kick_event(r#"{"event":"pusher:subscription_succeeded","data":"{}"}"#).is_none()
        );
        assert!(parse_kick_event(
            r#"{"event":"App\\Events\\ChatMessageDeletedEvent","data":{"id":"1"}}"#
        )
        .is_none());
        assert!(parse_kick_event("not json").is_none());
        assert!(parse_kick_event(
            r#"{"event":"App\\Events\\ChatMessageEvent","data":{"content":"   "}}"#
        )
        .is_none());
    }

    #[test]
    fn resolves_chatroom_id_from_local_api() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = drain_http_request(&mut stream);
            let body = r#"{"chatroom":{"id":42},"id":1}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });
        let id = kick_chatroom_id(&format!("http://{addr}"), "testchannel").expect("id");
        assert_eq!(id, 42);
    }

    #[test]
    fn sending_requires_a_token_and_non_empty_text() {
        assert!(
            kick_send_message("http://127.0.0.1:1", 1, "", "hello").is_err(),
            "anonymous send must fail"
        );
        assert!(
            kick_send_message("http://127.0.0.1:1", 1, "tok", "   ").is_err(),
            "empty text must fail"
        );
    }

    #[test]
    fn disabled_when_slug_empty() {
        let chat = KickChat::new(&KickChatConfig {
            channel: String::new(),
            ..Default::default()
        });
        assert!(!chat.enabled());
        assert_eq!(chat.connection_state(), ChatConnState::Off);
        assert!(!chat.send_message("hello"));
    }

    /// End-to-end smoke: the real worker resolves the chatroom id against a
    /// local HTTP listener, connects to a local WebSocket server, subscribes
    /// and delivers a parsed chat message.
    #[test]
    fn worker_connects_and_delivers_messages_to_local_ws_server() {
        use tungstenite::accept;

        let api_listener = TcpListener::bind("127.0.0.1:0").expect("bind api");
        let api_addr = api_listener.local_addr().expect("api addr");
        std::thread::spawn(move || {
            let (mut stream, _) = api_listener.accept().expect("accept api");
            let _ = drain_http_request(&mut stream);
            let body = r#"{"chatroom":{"id":7}}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });

        let ws_listener = TcpListener::bind("127.0.0.1:0").expect("bind ws");
        let ws_addr = ws_listener.local_addr().expect("ws addr");
        let ws_thread = std::thread::spawn(move || {
            let (stream, _) = ws_listener.accept().expect("accept ws");
            let mut ws = accept(stream).expect("ws handshake");
            // Read the subscribe frame.
            let _ = ws.read().expect("subscribe");
            let payload = r##"{"event":"App\\Events\\ChatMessageEvent","data":{"id":"2","content":"hello from kick ws","sender":{"username":"KickFan","identity":{"color":"#FF00FF"}},"type":"message"}}"##;
            ws.send(tungstenite::Message::Text(payload.into()))
                .expect("send message");
            ws.flush().expect("flush");
            std::thread::sleep(Duration::from_millis(200));
        });

        let cfg = KickChatConfig {
            ws_endpoint: format!("ws://{ws_addr}/app/test"),
            api_base: format!("http://{api_addr}"),
            channel: "testchannel".to_owned(),
            token: String::new(),
        };
        let mut chat = KickChat::new(&cfg);
        assert!(chat.enabled());

        let msg = wait_until(Duration::from_secs(5), || {
            chat.messages().and_then(|rx| rx.try_recv().ok())
        })
        .expect("message delivered");
        assert_eq!(msg.user, "KickFan");
        assert_eq!(msg.text, "hello from kick ws");
        assert_eq!(msg.color.as_deref(), Some("#FF00FF"));

        ws_thread.join().expect("ws server joined");
        chat.disconnect();
    }

    #[test]
    fn parses_subscription_event() {
        let payload = r#"{
            "event": "App\\Events\\SubscriptionEvent",
            "data": {
                "username": "SubFan",
                "subscription_plan_name": "Tier 2"
            }
        }"#;
        let event = parse_kick_alert_event(payload).expect("subscription alert");
        assert_eq!(event.kind, crate::alerts_ingest::AlertKind::Subscribe);
        assert_eq!(event.user, "SubFan");
        assert_eq!(event.tier.as_deref(), Some("Tier 2"));
        assert_eq!(event.count, 0, "plain subs carry no gift count");
        assert_eq!(
            event.platform,
            Some(crate::chat::ChatPlatform::Kick),
            "kick alerts must carry the platform badge"
        );
    }

    #[test]
    fn subscription_tier_falls_back_to_plan_id_and_default() {
        // Numeric plan id instead of a display name.
        let event = parse_kick_alert_event(
            r#"{"event":"App\\Events\\SubscriptionEvent","data":{"username":"a","subscription_plan":"tier_3"}}"#,
        )
        .expect("alert");
        assert_eq!(event.tier.as_deref(), Some("tier_3"));
        // Neither field present → default tier label.
        let event = parse_kick_alert_event(
            r#"{"event":"App\\Events\\SubscriptionEvent","data":{"username":"a"}}"#,
        )
        .expect("alert");
        assert_eq!(event.tier.as_deref(), Some("Tier 1"));
    }

    #[test]
    fn parses_gifted_subscriptions_event() {
        let payload = r#"{
            "event": "App\\Events\\GiftedSubscriptionsEvent",
            "data": {
                "gifter_username": "GenerousGifter",
                "gifted_usernames": ["rec1", "rec2", "rec3"]
            }
        }"#;
        let event = parse_kick_alert_event(payload).expect("gift alert");
        assert_eq!(event.kind, crate::alerts_ingest::AlertKind::GiftSub);
        assert_eq!(event.user, "GenerousGifter");
        assert_eq!(event.count, 3, "count comes from the recipient list length");
        assert_eq!(
            event.platform,
            Some(crate::chat::ChatPlatform::Kick),
            "kick alerts must carry the platform badge"
        );
    }

    #[test]
    fn gift_count_falls_back_to_quantity_field() {
        let event = parse_kick_alert_event(
            r#"{"event":"App\\Events\\GiftedSubscriptionsEvent","data":{"gifter_username":"g","quantity":5}}"#,
        )
        .expect("gift alert");
        assert_eq!(event.count, 5);
        // No list, no quantity → at least one.
        let event = parse_kick_alert_event(
            r#"{"event":"App\\Events\\GiftedSubscriptionsEvent","data":{"username":"anon-gifter"}}"#,
        )
        .expect("gift alert");
        assert_eq!(event.count, 1);
        assert_eq!(event.user, "anon-gifter", "username is the gifter fallback");
    }

    #[test]
    fn ignores_non_engagement_events_and_malformed_payloads() {
        // Chat messages are the chat parser's job, not the alert parser's.
        assert!(parse_kick_alert_event(
            r#"{"event":"App\\Events\\ChatMessageEvent","data":{"content":"hi","sender":{"username":"u"}}}"#
        )
        .is_none());
        // Pusher protocol frames.
        assert!(parse_kick_alert_event(r#"{"event":"pusher:ping","data":"{}"}"#).is_none());
        // GiftedSubscriptionsEvent must not be swallowed by the plain-sub arm.
        assert!(parse_kick_alert_event(
            r#"{"event":"App\\Events\\GiftedSubscriptionsEvent","data":{}}"#
        )
        .is_none());
        // Malformed JSON / missing fields.
        assert!(parse_kick_alert_event("not json").is_none());
        assert!(parse_kick_alert_event(r#"{"event":"App\\Events\\SubscriptionEvent"}"#).is_none());
        assert!(
            parse_kick_alert_event(
                r#"{"event":"App\\Events\\SubscriptionEvent","data":{"username":"   "}}"#
            )
            .is_none(),
            "blank usernames must not become alerts"
        );
    }

    /// End-to-end: the real worker routes an engagement event pushed over the
    /// chat WebSocket to the alert receiver while chat messages keep flowing
    /// on their own channel.
    #[test]
    fn worker_delivers_engagement_events_to_the_alert_receiver() {
        use tungstenite::accept;

        let api_listener = TcpListener::bind("127.0.0.1:0").expect("bind api");
        let api_addr = api_listener.local_addr().expect("api addr");
        std::thread::spawn(move || {
            let (mut stream, _) = api_listener.accept().expect("accept api");
            let _ = drain_http_request(&mut stream);
            let body = r#"{"chatroom":{"id":7}}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });

        let ws_listener = TcpListener::bind("127.0.0.1:0").expect("bind ws");
        let ws_addr = ws_listener.local_addr().expect("ws addr");
        let ws_thread = std::thread::spawn(move || {
            let (stream, _) = ws_listener.accept().expect("accept ws");
            let mut ws = accept(stream).expect("ws handshake");
            let _ = ws.read().expect("subscribe");
            let chat_msg = r##"{"event":"App\\Events\\ChatMessageEvent","data":{"id":"9","content":"chat line","sender":{"username":"Chatter"},"type":"message"}}"##;
            let sub_msg = r#"{"event":"App\\Events\\SubscriptionEvent","data":{"username":"WsSubber","subscription_plan_name":"Tier 1"}}"#;
            ws.send(tungstenite::Message::Text(chat_msg.into()))
                .expect("send chat");
            ws.send(tungstenite::Message::Text(sub_msg.into()))
                .expect("send sub");
            ws.flush().expect("flush");
            std::thread::sleep(Duration::from_millis(200));
        });

        let cfg = KickChatConfig {
            ws_endpoint: format!("ws://{ws_addr}/app/test"),
            api_base: format!("http://{api_addr}"),
            channel: "testchannel".to_owned(),
            token: String::new(),
        };
        let mut chat = KickChat::new(&cfg);
        assert!(chat.enabled());

        // The chat line arrives on the message receiver…
        let chat_delivered = wait_until(Duration::from_secs(5), || {
            chat.messages().and_then(|rx| rx.try_recv().ok())
        });
        assert_eq!(chat_delivered.expect("chat delivered").text, "chat line");

        // …and the subscription lands on the alert receiver.
        let alert_delivered = wait_until(Duration::from_secs(5), || {
            chat.alerts().and_then(|rx| rx.try_recv().ok())
        });
        let event = alert_delivered.expect("alert delivered");
        assert_eq!(event.kind, crate::alerts_ingest::AlertKind::Subscribe);
        assert_eq!(event.user, "WsSubber");

        ws_thread.join().expect("ws server joined");
        chat.disconnect();
    }

    /// A self-signed test CA plus the `localhost` leaf it signs (SAN
    /// `DNS:localhost`), valid until 2126 and used only by the TLS test below.
    /// A CA is needed because rustls refuses a CA certificate as an end entity.
    /// Regenerate with:
    ///
    /// ```text
    /// openssl ecparam -name prime256v1 -genkey -noout -out ca.key
    /// openssl req -new -x509 -key ca.key -out ca.pem -days 36500 \
    ///   -subj "/CN=Rivulet Test CA" \
    ///   -addext "basicConstraints=critical,CA:TRUE" \
    ///   -addext "keyUsage=critical,keyCertSign,cRLSign"
    /// openssl ecparam -name prime256v1 -genkey -noout -out srv.key
    /// openssl req -new -key srv.key -out srv.csr -subj "/CN=localhost"
    /// printf 'subjectAltName=DNS:localhost\nbasicConstraints=critical,CA:FALSE\n' \
    ///   > srv.ext
    /// openssl x509 -req -in srv.csr -CA ca.pem -CAkey ca.key \
    ///   -CAcreateserial -out srv.pem -days 36500 -extfile srv.ext
    /// openssl x509 -in ca.pem -outform DER | base64 -w0
    /// openssl x509 -in srv.pem -outform DER | base64 -w0
    /// openssl pkcs8 -topk8 -nocrypt -in srv.key -outform DER | base64 -w0
    /// ```
    const TEST_CA_DER_B64: &str = "MIIBnDCCAUGgAwIBAgIUQOCS2e6vlJB4pzoPfYj7GTrD9SAwCgYIKoZIzj0EAwIwGjEYMBYGA1UEAwwPUml2dWxldCBUZXN0IENBMCAXDTI2MTIwMTA5MzcxM1oYDzIxMjYxMTA3MDkzNzEzWjAaMRgwFgYDVQQDDA9SaXZ1bGV0IFRlc3QgQ0EwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAARZ5Ob6rUyIU3udNFEKgzZDOPppr90x7Ni+S9jJtRrhpuYEQBHz8n8hOwaD0CiqPmeeXhyO7y7cgEBNyVIfWCFKo2MwYTAdBgNVHQ4EFgQUDXPT+gj+avSBnaDgbmZ4SPBAirUwHwYDVR0jBBgwFoAUDXPT+gj+avSBnaDgbmZ4SPBAirUwDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMCAQYwCgYIKoZIzj0EAwIDSQAwRgIhAPwt/3fZUpEPceNf2zj5GLE2Km4l5MoP93XsZYHMNe/5AiEAs6rK27j90ZwyixwYK+Eh4bA/bi7wEEiMKedkRSHxIfY=";

    /// The `localhost` leaf certificate signed by [`TEST_CA_DER_B64`].
    const TEST_CERT_DER_B64: &str = "MIIBvjCCAWWgAwIBAgIUNox6r56PtR9F4M9+gxFnijabSIUwCgYIKoZIzj0EAwIwGjEYMBYGA1UEAwwPUml2dWxldCBUZXN0IENBMCAXDTI2MTIwMTA5MzcxOFoYDzIxMjYxMTA3MDkzNzE4WjAUMRIwEAYDVQQDDAlsb2NhbGhvc3QwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAAS3zvFB541VSPx0D/IrAQcuRJ500Gk0AYen9Cq+NiGv/DaspX5KIY0atjJNxPo9jjxeV3JNxO8gw7w2XwNXiinro4GMMIGJMBQGA1UdEQQNMAuCCWxvY2FsaG9zdDAMBgNVHRMBAf8EAjAAMA4GA1UdDwEB/wQEAwIHgDATBgNVHSUEDDAKBggrBgEFBQcDATAdBgNVHQ4EFgQUcsOQzbW37ns4s/Rf/vE8lOREvMAwHwYDVR0jBBgwFoAUDXPT+gj+avSBnaDgbmZ4SPBAirUwCgYIKoZIzj0EAwIDRwAwRAIgWIf+0YC4DYjFqvcFLcsg8FbMNpMxdMe0PiDA+QuLV08CIHv4CeyI/DM8dTMZQC5L0fUWn1HZUvz30FzczokRW2ly";

    /// The PKCS#8 private key of [`TEST_CERT_DER_B64`].
    const TEST_KEY_DER_B64: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQglQh4ugYyHfU44gbnYdQLRqFM3bUU5iOFTQCv/8RXRtmhRANCAAS3zvFB541VSPx0D/IrAQcuRJ500Gk0AYen9Cq+NiGv/DaspX5KIY0atjJNxPo9jjxeV3JNxO8gw7w2XwNXiinr";

    /// `(ca, leaf, leaf key)` as DER, decoded from the constants above.
    fn test_certificate() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        use base64::Engine;
        let decode = |value: &str| {
            base64::engine::general_purpose::STANDARD
                .decode(value)
                .expect("embedded DER is valid base64")
        };
        (
            decode(TEST_CA_DER_B64),
            decode(TEST_CERT_DER_B64),
            decode(TEST_KEY_DER_B64),
        )
    }

    /// A connector that trusts the local test CA, the way production trusts the
    /// operating system's store.
    fn test_client_connector() -> tungstenite::Connector {
        install_crypto_provider();
        let (ca, _, _) = test_certificate();
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(rustls::pki_types::CertificateDer::from(ca))
            .expect("the test CA is a root");
        let config = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        tungstenite::Connector::Rustls(Arc::new(config))
    }

    /// The TLS path behind the old `wss://` refusal: a TLS-capable Pusher
    /// endpoint completes both handshakes against a local TLS listener and a
    /// chat event arrives through the encrypted stream.
    #[test]
    fn wss_endpoint_completes_a_tls_handshake_and_reads_chat() {
        install_crypto_provider();
        let (ca, cert, key) = test_certificate();
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind tls");
        let port = listener.local_addr().expect("tls addr").port();
        let server = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().expect("accept tls");
            let config = rustls::ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(
                    vec![
                        rustls::pki_types::CertificateDer::from(cert),
                        rustls::pki_types::CertificateDer::from(ca),
                    ],
                    rustls::pki_types::PrivateKeyDer::Pkcs8(
                        rustls::pki_types::PrivatePkcs8KeyDer::from(key),
                    ),
                )
                .expect("server TLS config");
            let tls = rustls::StreamOwned::new(
                rustls::ServerConnection::new(Arc::new(config)).expect("server connection"),
                tcp,
            );
            let mut ws = tungstenite::accept(tls).expect("ws handshake over TLS");
            let payload = r#"{"event":"App\\Events\\ChatMessageEvent","data":{"id":"77","content":"secure hello","sender":{"username":"viewer"},"type":"message"}}"#;
            ws.send(tungstenite::Message::Text(payload.into()))
                .expect("send over TLS");
            ws.flush().expect("flush");
            // Keep the socket open until the client has read the frame.
            std::thread::sleep(Duration::from_millis(200));
        });

        let cfg = KickChatConfig {
            ws_endpoint: format!("wss://localhost:{port}/app/eb1d5f283081a6698b56?protocol=7"),
            api_base: String::new(),
            channel: "testchannel".to_owned(),
            token: String::new(),
        };
        let mut ws = connect_websocket(&cfg, Some(test_client_connector())).expect("TLS connect");

        // The loop's short read timeout can expire before the frame lands;
        // retry the way the production loop does.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let payload = loop {
            match ws.read() {
                Ok(frame) => break frame.to_text().expect("text frame").to_owned(),
                Err(_) if std::time::Instant::now() < deadline => continue,
                Err(e) => panic!("no chat frame over TLS: {e}"),
            }
        };
        let message = parse_kick_event(&payload).expect("parsed chat event");
        assert_eq!(message.user, "viewer");
        assert_eq!(message.text, "secure hello");

        server.join().expect("tls server joined");
    }
}
