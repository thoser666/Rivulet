# Chat Dock (Twitch / Kick / YouTube)

Rivulet can display the live chat of a streaming platform directly in the
app — no browser source or overlay needed for monitoring chat while
streaming. The dock supports **Twitch** (IRC), **Kick** (Pusher WebSocket)
and **YouTube** (Innertube polling, plus an official Live Streaming API
send path) from one unified UI.

## Features

- **Combined multi-platform dock**: the dock holds a list of **accounts**
  (one per platform — Twitch, Kick, YouTube) instead of a single selector.
  Connecting spawns one worker per account (`rivulet_core::MultiChat`), and
  **every platform's messages appear in the same combined list**, each line
  badged with its platform (`[Twitch]`, `[Kick]`, `[YouTube]`). Alerts from
  the ingestion pipeline carry their source platform too (EventSub events
  are Twitch; Streamlabs aggregates several providers and stays unbadged).
  A broadcast send goes to **every capable account at once**, with
  per-platform delivery feedback (rejected legs are named — read-only
  YouTube or a rate-limited account never fail silently). Threaded replies
  are routed back to the platform the parent message came from.
- **Account management**: the "Add" row (platform, channel, optional token)
  appends an account; duplicates per platform are refused with a hint, and
  removing an account re-arms the worker rebuild and deletes its vault
  entry. Accounts persist **only platform and channel**: the account struct
  carries no token field at all — the entered token goes straight into the
  OS credential vault (Windows Credential Manager / kernel keyutils / macOS
  Keychain) and is resolved per-connect via a callback, never stored on the
  roster or in the config file. A failed vault write is reported via a
  status hint. Configs saved before the combined dock migrate their single
  platform/channel/token triple into the list on restore and move the
  legacy token into the vault.
- **Native Twitch IRC client** (`rivulet-core::twitch_chat`): connects to
  `irc.chat.twitch.tv`, handles the CAP/PASS/NICK/JOIN handshake, answers
  PING/PONG keepalives and parses IRCv3 tags (display name, color, badges,
  broadcaster marker) plus `/me` actions.
- **Kick WebSocket client** (`rivulet-core::kick_chat`): resolves the
  channel slug to its chatroom id via the Kick API, connects to the Pusher
  WebSocket, subscribes to the chatroom channel and parses
  `App\Events\ChatMessageEvent` payloads (username, color, badges). The
  endpoint may be `ws://` or `wss://`: a TLS endpoint is wrapped in a rustls
  stream that trusts the operating system's certificate store, so a machine
  behind a TLS requirement reaches the same chat.
- **YouTube client** (`rivulet-core::youtube_chat`): fetches the
  live-chat page to extract the continuation token, then polls the Innertube
  `get_live_chat` endpoint for new messages (author, color, badges). Best
  effort: YouTube's endpoints are not a stable public API, so a failure
  surfaces as a connection error instead of pretending chat works.
- **Official YouTube sending** (Live Streaming API): with an OAuth token, a
  Data API key and the broadcast's `liveChatId` the same worker *sends* via
  `liveChatMessages.insert` and threads replies through `snippet.parentId`.
  Without the complete contract — or with the daily budget spent — the
  worker stays a read-only observer instead of failing the send silently.
  See [YouTube official send path](#youtube-official-send-path).
- **Chat dock on the Stream page**: the chat is embedded in the **Stream**
  workspace (Meld-style single broadcast page) — left column, with the
  combined alerts dock beside it and the stream status/health to the right.
  Channel input, connect/disconnect, optional token, and a bounded,
  auto-scrolling message list render in the dock; the chat no longer has its
  own sidebar entry.
- **Anonymous by default**: read-only chat works without any token on
  Twitch, Kick and YouTube. With a token you get colors and badges for your
  own messages. On YouTube *sending* additionally needs a Data API key and
  the `liveChatId`; a read-only account still receives everything.
- **Reply in chat**: Twitch and Kick show a message input under the chat
  list when connected and a token is configured (Twitch OAuth `chat:send`,
  Kick session token) — type and press Enter (or click **Send**). Sending
  is **non-blocking** (enqueued to the worker thread). **YouTube shows the
  input only once the official send contract is complete**; otherwise the
  worker is an observer and the hint explains which half is missing. An
  account that *was* able to send and has since spent its daily quota is
  reported separately ("YouTube is read-only today") so a spent budget is
  not mistaken for missing configuration.
- **Send-budget indicator**: directly above the input field the dock shows
  how many platform messages are still allowed right now (e.g. “Send
  budget: 17/20 messages”). The line turns warning-colored at ≤ ¼ capacity
  and is replaced by a pause notice while the bucket is empty, so the
  platform rate limit is visible *before* a send is silently dropped.
  Hovering the line shows which platform limit applies and over what
  window (e.g. “Rate limit for Twitch: 20 messages per 30 s”), so the
  numbers stay compact without hiding the window.
- **Threaded replies (Twitch)**: every Twitch message keeps its IRCv3
  `id=` tag; clicking the **↩** affordance on a message arms a reply
  target (banner: “Replying to <user>”, cancel with ✕) and the next Send
  goes out as `@reply-parent-msg-id=<id> PRIVMSG`, so the bot answers the
  exact line a viewer asked about. Kick/YouTube messages carry no IRC id
  and stay plain sends.
- **Phone-verification notice (Twitch)**: when the server rejects sending
  with `msg_id=msg_requires_verified_phone_number`, the worker sets a flag
  and the dock shows a warning that the bot account must be phone-verified
  before it can chat (cleared on reconnect).
- **Privacy-safe**: tokens are never written to logs or the message model
  (dedicated test) and never persisted to the config file (serde skip +
  JSON-absence test) — they live in the OS credential vault.

## Chat on the scene

`SourceKind::Chat` puts the dock's bounded message list on the canvas: a scene
layer whose pixels are the chat, not a capture. Pick **Chat** in the scene's
source list and the layer renders the newest messages; the compositor attaches
that frame with `compose_scene_with_chat` exactly like a capture or browser
frame, and the Live picture uploads the same frame as a texture, so the preview
and the encoded file composite identical pixels.

The renderer lives in `rivulet-core::chat_overlay`:

- **Bounded**: `ChatOverlayStyle::max_lines` (default 8) keeps the newest
  messages; older lines drop out instead of shrinking the font.
- **Wrapped**: long messages wrap at the panel width, and a single overlong
  word is hard-broken so it cannot push the rest off the panel.
- **Deterministic**: a built-in 5x7 bitmap font (uppercase; any non-ASCII
  character renders as `?`). No font file, no platform text API, so the frame is
  identical on every machine and the parity tests can compare it byte for byte.
- **Empty dock**: the layer still renders its panel, so it reads as an empty
  chat rather than a missing layer.
- **No frame yet** (composition off, or no chat layer in the active scene): the
  layer keeps its coral layout tile from `layer_tile_color`.

**Settings**: the chat dock carries a folded **Chat overlay (scene layer)**
section with three controls, persisted with the rest of the app state
(`ChatOverlaySettings`):

- **Font size** — `font_scale` 1–6, default 3: one font pixel becomes that many
  frame pixels.
- **Lines** — `max_lines` 1–20, default 8: how many of the newest messages the
  panel keeps; older ones drop out instead of shrinking the font.
- **Panel opacity** — `panel_opacity` 0–100 %, default 100: the panel's alpha.
  Below 100 % the scene shows through, because the compositor blends the panel
  with the same straight-alpha path it uses for a layer's opacity and the Live
  picture uploads the same frame — the preview and the file stay identical. The
  text itself is fully opaque at every setting, so a transparent panel is still
  readable.

Out-of-range values in a hand-edited or older config are clamped
(`ChatOverlaySettings::clamped`), so a zero scale or a 200 % opacity cannot
reach the renderer. The style is part of the frame cache key, so moving a
slider rebuilds the panel on the next frame rather than on the next message.

**Limits**: the font is a built-in 5x7 bitmap, so the overlay has no emotes, no
badge images, no per-user colours and no lowercase — text is folded to
uppercase, and every non-ASCII character (umlauts, emoji, CJK) renders as `?`.
There is no font file and no platform text API, which is what keeps the frame
byte-identical on every machine and lets the parity tests compare it directly.

Multiple chat layers in one scene share the frame rendered for the first one,
sized to that layer. `rivulet-core/tests/chat_scene_layer.rs` composes a chat
layer and asserts the rendered text lands in the composed canvas.

## Setup

1. Open the **Stream** tab — the chat dock sits in the left column.
2. Pick the platform (default: Twitch).
3. Enter the target:
   - **Twitch**: channel name without `#`, e.g. `yourtwitchname`.
   - **Kick**: channel slug, e.g. `forsen`.
   - **YouTube**: live video id, e.g. the `v=` value of the live stream URL.
     For *sending* you also enter the broadcast's `liveChatId` (the dock
     copies it from the live-chat URL) — reads work without it.
4. Click **Connect**. The status line shows `Connected` / `Disconnected —
   retrying` / `Off`.
5. Optional: paste a token into the token field **before** connecting —
   Twitch OAuth (`oauth:...`, `chat:read` to read with colors, `chat:send`
   to reply) or a Kick session token (`x-sess-token`, required to send).
   YouTube needs no token to read. To send, supply an OAuth token
  (scope `https://www.googleapis.com/auth/youtube.force-ssl`) **and** a
  Data API key; both go into the credential vault, the `liveChatId` into the
  channel field. A half-configured YouTube account stays read-only.

## Configuration notes

- The Twitch channel is lowercased on connect (case-insensitive).
- Kick chatroom ids are resolved once per connect and re-resolved on
  reconnect; the WebSocket URL and API base are overridable (used by the
  tests against local listeners).
- If the worker cannot reach the platform (offline, no network, stream
  ended), it retries with backoff and the view keeps showing the last
  messages.
- The message list is bounded to a fixed maximum (`MAX_CHAT_MESSAGES`) so a
  long stream does not grow memory unboundedly.

### Stream info editor

The combined dock also carries a **stream info editor** with scope tabs:
**All platforms**, **Twitch**, **Kick**, **YouTube**. Every platform holds
its **own title and game/category drafts** — switching tabs never copies
values between platforms. In the *All platforms* view each configured
platform shows its own row (title + game side by side); a platform tab
edits that platform's drafts alone. **Apply to all** pushes *each
platform's own values* in one batch (platforms with empty drafts are
skipped, not failed), and a platform tab has a dedicated **Apply to
&lt;platform&gt;** button. Each apply runs on a background thread and
reports an honest per-platform outcome:

| Platform | API | Notes |
| --- | --- | --- |
| Twitch | Helix `PATCH /channels` | game name resolved via `GET /games`; needs the EventSub client ID, broadcaster ID and the account token |
| Kick | `PATCH /public/v1/channels` | category name resolved via `/public/v2/categories`; needs the account token |
| YouTube | Data API `videos.update` | title only in practice; the chat account's channel field must hold the live video ID |

A failure on one platform never blocks the others; the failed platform
shows its error inline until the next apply. Tokens are read from the OS
credential vault at apply time and never enter persisted state or logs.

### Twitch Shared Chat attribution

When the joined Twitch channel participates in a **Shared Chat** session
("Stream Together"), messages duplicated from other participating channels
arrive on the normal IRC connection with a `source-room-id` tag naming the
room they were *sent from* (the per-delivery `id` stays unique, the original
message id is preserved in `source-id`). Rivulet parses that tag into
`ChatMessage::source_room_id` and shows a small `↦ <name>` badge before the
sender name, with a translated hover text explaining the origin.

- **Room-name resolution**: the numeric room id is resolved to the channel
  login via a cached Helix `users` lookup
  (`rivulet_core::SharedRoomNameService`). Unknown ids render as the raw id
  and start one batched background lookup (collapsed while in flight, retry
  released when no Twitch credentials are configured); results land in a
  bounded cache (128 entries) so the lookup runs at most once per channel,
  never per frame, and never blocks rendering. Credentials (client ID and
  the Twitch chat account token) are read from the vault at dispatch time
  and never logged or persisted.
- Messages sent in the joined room itself carry no `source-room-id` and
  render exactly as before — outside shared sessions nothing changes.
- **Threaded replies to foreign session messages work** and are pinned by an
  end-to-end worker test (`replies_target_the_shared_chat_delivery_id_of_the_joined_room`):
  every shared-chat delivery carries its **own unique `id`** while the origin
  is preserved in `source-id` (IRC docs: "Each of these messages will have
  their own unique Message ID"). Rivulet's reply button arms the delivery
  `id` — never `source-id` — and `send_reply` threads exactly that id
  through `@reply-parent-msg-id` into a PRIVMSG aimed at the joined
  channel. Because the referenced id belongs to the joined room's delivery,
  the thread is valid for everyone in the combined session. The same holds
  on the Helix send path (`POST /chat/messages` with
  `reply_parent_message_id`): replies are addressed to the joined room the
  bot is connected to, not to the message's origin room, and Twitch
  fan-outs the sent message to all session participants.
- Kick and YouTube have no shared-chat equivalent; their parsers always
  leave `source_room_id` empty, and alert previews never grow the badge.

### Outbound rate limiting

Every outbound bot message passes through a shared token-bucket limiter
(`rivulet-core::rate_limit`) before it reaches a worker channel, so the bot
can never burst against a platform limit:

| Platform | Default | Rationale |
| --- | --- | --- |
| Twitch | 20 msgs / 30 s | documented global ceiling for non-broadcaster/mod/VIP accounts |
| Kick | 10 msgs / 30 s | undocumented API — deliberately more conservative than Twitch |
| YouTube | 1 msg / 29 min (burst 1) | `insert` costs ~200 of the 10 000 units/day, i.e. ~50 sends/day; serialized sends never overdraw |

- The default applies when `ChatConfig::rate_limit` is `None`; a custom
  `RateLimitConfig { capacity, window_secs }` overrides it per platform.
- `Chat::send_message` drops (and logs) a send when the bucket is empty;
  `Chat::rate_limit_remaining()` exposes the current budget for a status
  line, and `Chat::rate_limit_config()` for the settings UI.
- The bucket is clock-injectable (`RateLimiter::with_clock`) so the unit
  tests are deterministic; the production clock is monotonic.
- The dock reads the live budget through `Chat::rate_limit_remaining()`
  and `Chat::rate_limit_config()` (helpers `chat_rate_limit_detail()` /
  `chat_rate_budget()` in the app) and renders it above the input —
  warning at ≤ ¼ capacity, pause notice while empty. The tooltip
  (`chat_rate_window`) names the platform and the window the limit
  applies over.

### YouTube official send path

The Innertube poller is fine for *reading* chat, but it cannot send: the
`get_live_chat` endpoint has no write side, and the unofficial trick of
posting through the website form is exactly the kind of thing that breaks
without notice. Sending therefore goes through the documented **Live
Streaming API**:

| Input | Where it goes | Why it is needed |
| --- | --- | --- |
| OAuth token, scope `youtube.force-ssl` | vault, next to the account | authorizes the write |
| Data API key | vault, next to the account | `liveChatMessages.insert` requires `?key=` |
| `liveChatId` of the running broadcast | persisted channel field | addresses the live chat, not the video |

With all three present, `youtube_send_message` issues
`POST https://www.googleapis.com/youtube/v3/liveChat/messages?part=snippet&key=<key>`
with `Authorization: Bearer <token>` and a form-urlencoded body:

```
snippet.liveChatId=<liveChatId>&snippet.type=textMessageEvent
&snippet.textOriginal=<url-encoded text>[&snippet.parentId=<id>]
```

`snippet.parentId` is what makes a reply a reply — the same `id` the dock
puts in the `↩` affordance, mirrored from `ChatMessage.id`.

**Quota accounting (`YouTubeQuota`).** The insert costs ~200 of the
project's 10 000 units/day, i.e. **~50 sends per day**. `YouTubeQuota`
tracks that locally with an injectable UTC clock, so the budget is spent
*before* Google refuses rather than after:

- `try_acquire()` denies the 51st send; the dock then shows
  "YouTube is read-only today" instead of an input field.
- A server refusal (`quotaExceeded` / `dailyLimitExceeded` /
  `rateLimitExceeded`) is classified by `youtube_quota_exhausted` and pins
  the account read-only for the rest of the UTC day — the response body has
  to stay readable for that, which is why the HTTP agent runs with
  `http_status_as_error(false)`.
- `roll_day()` resets the budget at the UTC day boundary, so a long stream
  recovers on its own without a restart.

**Observer fallback.** Any incomplete contract — no token, no key, no
`liveChatId`, or an empty budget — leaves the worker in the same read-only
mode it always had: chat keeps scrolling, and the send path is simply not
offered. `can_send()` asks the worker instead of a hard-coded platform
blacklist, so a fully configured YouTube account really can send while an
unconfigured one cannot.

**Credentials.** Both halves are secrets: `YouTubeSendCredentials` has a
manual `Debug` impl that prints `<missing>` / `<set: N chars>` and never a
value, and every log line on the send path is static text (CodeQL
`rust/cleartext-logging`). The dock shows a per-platform ✓/✗ credential
matrix so you can see what is configured without ever seeing it.

### Threaded replies and phone verification (Twitch)

- `ChatMessage.id` carries the Twitch `id=` tag (`None` on Kick/YouTube).
  `TwitchChat::send_reply(text, reply_to_id)` enqueues a
  `Msg::SendReply`; the worker writes
  `@reply-parent-msg-id=<id> PRIVMSG #channel :text` (the tags capability
  is always requested on connect). `Chat::send_reply` forwards it through
  the same shared rate limiter as plain sends and rejects non-Twitch
  platforms.
- `parse_notice(line) -> Option<TwitchNotice>` classifies IRC NOTICE lines
  by their `msg-id` tag. `msg_requires_verified_phone_number` flips
  `TwitchChat::phone_verification_required()` (also forwarded on the
  facade); the dock renders a translated warning while the flag is set.
  Other notices are deliberately ignored.

## Architecture

```
rivulet-core::chat                         # unified facade
  ├─ ChatPlatform (Twitch / Kick / YouTube) / ChatConfig / Chat
  ├─ rate_limit  RateLimiter / RateLimitConfig             # token bucket,
  │                                                         #   per-platform defaults
  ├─ twitch_chat  parse_irc_line -> Option<ChatMessage>   # pure, deterministic
  ├─ kick_chat    parse_kick_event / kick_chatroom_id     # pure + API resolution
  └─ youtube_chat parse_youtube_payload / youtube_initial_continuation
                 youtube_send_message / YouTubeQuota  # official insert
  └─ worker_loop(rx, cfg, stop)            # dedicated thread per platform, I/O here

rivulet-gui::app
  ├─ chat_action_pending / ChatAction          # Connect/Disconnect/Send/SendReply
  ├─ reconcile_chat()                          # one action per frame
  ├─ send_chat_message(text)                   # token + platform gate
  ├─ send_chat_reply(text, parent_id)          # threaded reply
  ├─ chat_auth_matrix() / chat_sendable_platforms()  # ticks, never a value
  ├─ chat_rate_budget()                        # live (remaining, capacity)
  ├─ draw_chat_dock(ui, max_list_height)       # platform selector + inputs + reply
  │                                            #   affordance + phone warning +
  │                                            #   send-budget line, embedded in
  │                                            #   the Stream workspace
  └─ i18n keys: chat_* (DE/EN)
```

## Tests

- `rivulet-core`: parser unit tests for all three platforms (Twitch IRC
  tags/colors/badges/`/me`, Kick chat events, YouTube Innertube payloads +
  continuation extraction), privacy-safe serialization, disabled-state
  behavior and end-to-end smoke tests that run the **real workers** against
  local listeners (deterministic in CI, no real network); the token-bucket
  rate limiter is covered by deterministic clock-injected unit tests (burst
  capacity, refill over the window, capacity cap, reset, fractional
  accumulation) and facade tests (platform defaults, drop on exhausted
  limit, read-only platforms do not consume tokens):
  - Twitch: local TCP listener asserts CAP/NICK/JOIN, PING→PONG,
    `PRIVMSG #channel :text` after `send_message`, the threaded
    `@reply-parent-msg-id=<id> PRIVMSG` after `send_reply`, and that a
    `msg_requires_verified_phone_number` NOTICE flips the
    `phone_verification_required()` flag. `parse_notice` is covered by
    unit tests (recognized notice vs. ignored notices/PRIVMSG/PING).
    IRC is line-based and every worker reply is read before the fixture
    closes, so no HTTP-style request draining is needed (documented in
    the fixture).
  - Kick: local HTTP listener serves the chatroom resolution and a local
    WebSocket server (`tungstenite::accept`) delivers a parsed chat event.
  - YouTube: a local HTTP listener serves the initial page (continuation)
    and one `get_live_chat` poll response. The send path is covered against
    the same kind of local listener: `insert_reaches_the_official_endpoint_and_carries_bearer_and_key`
    asserts method, `?part=snippet&key=`, the bearer header and the
    percent-encoded `snippet.textOriginal`; the threaded-reply case asserts
    `snippet.parentId`; `quota_refusal_is_classified_as_exhausted_not_as_a_bad_token`
    pins that a 403 quota body is read as *quota*, not as a broken token.
- **Chat scene layer**: `rivulet-core/tests/chat_scene_layer.rs` renders a
  two-message overlay, composes it through `compose_scene_with_chat` and finds
  the text and name glyph pixels inside the layer rect, the canvas background
  outside it, the coral tile when no frame is rendered, and the panel for an
  empty dock. `chat_overlay` unit tests cover the line bound, wrapping, the
  empty list and the non-ASCII fallback.
- **Windows RST hygiene**: every local HTTP fixture (YouTube page +
  `get_live_chat` poll, Kick chatroom-resolution endpoints) fully drains
  the incoming request — headers plus any `Content-Length` body
  (`drain_request` / `drain_http_request`) — before answering. Answering
  while request bytes are still unread makes Windows close the socket
  with `WSAECONNRESET` (os error 10054) instead of a clean FIN, which
  intermittently failed the YouTube worker smoke on windows-latest until
  fixed; the Kick WebSocket fixture is unaffected (tungstenite performs the
  full HTTP upgrade read itself). The drain must *keep* the bytes when the
  fixture needs them: peeking at the request with one `read` and draining
  into a fresh buffer afterwards loses exactly what the drain then waits for.
- **Header framing is part of the fixture contract.** A response must carry
  its headers *before* the blank line. The YouTube smoke once wrote that
  response as a multi-line string literal — a literal line break instead of
  `\r\n` — which ended the header block right after the status line, pushed
  `Content-Length` into the body and made the poll payload unparseable:
  `run_session` found no continuation, ended with `Ok(())`, the worker
  reported `Disconnected` and the wait loop's fail-fast panicked on CI.
  Same class as the read/drain bug above: complete on the way in, correctly
  framed on the way out.
- **Fixture lifetime must cover the worker loop, not just one cycle.** The
  YouTube worker polls in a loop (3 s interval), so a fixture that answers a
  fixed *number* of requests goes away mid-session: the next poll fails, the
  worker falls back to `Disconnected` with growing backoff against a closed
  port, and a test waiting for a `Connected` worker then waits out its whole
  window for a state that can never return. This is platform-timing
  dependent, not deterministic — it passed on windows-latest and failed on
  ubuntu/macos-latest in the same run. Local listeners for looping workers
  therefore serve until their guard is dropped (`YouTubePollFixture`), not
  `for _ in 0..N`.
- `rivulet-gui`: navigation contract (no standalone chat sidebar entry; chat
  is part of the Stream workspace), view coverage and i18n parity, plus
  behavior tests for the send and threaded-reply paths (no token / no
  worker / whitespace / missing parent id rejected, YouTube read-only;
  `submit_chat_input` arms `Send` vs. `SendReply`, clears the input and
  consumes the armed reply target, an empty submit keeps the target, and
  `cancel_chat_reply` (banner ✕) disarms without touching the draft) and
  source-contract tests that the reply input only renders when connected,
  a token is configured and **the worker itself reports `can_send()`**
  (`chat_send_input_follows_worker_capability_not_the_platform_list`, so a
  fully configured YouTube account is not hidden by a platform blacklist),
  plus `chat_auth_matrix_marks_a_youtube_account_read_only_without_credentials`
  and `youtube_quota_state_is_reported_separately_from_configuration`, and that the
  “Replying to <user>” banner (translated, above the input) keeps its ✕
  cancel affordance wired to the testable cancel helper.
- `ci_pinning.rs`: guards that the chat dock stays embedded in the Stream
  workspace, each platform worker keeps its local-listener smoke test, the
  send path (`send_message` / `ChatAction::Send` / `PRIVMSG`) stays covered,
  Twitch replies stay threaded (`send_reply` / `@reply-parent-msg-id` /
  `chat_reply_target` / `submit_chat_input` / `ChatAction::SendReply`) with
  the phone-verification flag surfaced in the dock and i18n, and the
  YouTube send path itself
  (`youtube_official_send_path_is_quota_accounted_and_masked`: official
  endpoint, quota constants and accounting, masked credentials, observer
  fallback, both-locale i18n keys and this documentation) cannot silently
  regress. The send-budget indicator is pinned too
  (`chat_rate_budget` helper + rendered keys + translated strings).

## Roadmap

Chat and alerts are tracked in `docs/obs-vision-roadmap.md` (M5
"Community-Dock": chat for Twitch/Kick/YouTube + alert import via the
existing browser source). Alert overlays (Streamlabs/StreamElements or own
EventSub → overlay) are a follow-up item. Native alert ingestion
(follows/subs/donations/raids parsed from provider webhooks and surfaced in
the chat dock) ships in `rivulet-core::alerts_ingest`, with an opt-in
loopback webhook receiver (`alerts_webhook`) and a native outbound
**EventSub WebSocket** transport (`alerts_eventsub`, `wss://`, no forwarder)
— see [`docs/alerts-ingest.md`](alerts-ingest.md).