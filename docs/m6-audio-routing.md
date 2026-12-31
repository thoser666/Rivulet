# M6 — Multi-Track Audio Routing (Record / Stream)

**Status:** Done — **Phases 1–5 implemented and merged** (issue [#154](https://github.com/thoser666/Rivulet/issues/154) closed; completion report in [`docs/m6-creator-toolkit-completion-report.md`](m6-creator-toolkit-completion-report.md)). **Advanced Audio Properties (issue [#486](https://github.com/thoser666/Rivulet/issues/486)):** sync offset, monitoring, pan and the ordered filter chain are implemented across core, engine and GUI.

**Phase 1 (engine core, 2026-09-13):** the `AudioSource`/`AudioRouting`/`AudioFilterConfig` types, the per-source engine API (`add_audio_source`, `set_audio_source_volume/muted/routing/filters`, `push_audio_source`), the versioned `AudioRoutingConfig` persistence (v1, unknown versions rejected, legacy System/Microphone defaults), and the routing-aware pipeline composition for recording (one branch per record-routed source), streaming (stream-routed sources mixed into the single FLV track), and dual output (both legs). Per-source `volume` elements are named (`<appsrc>_vol`) so volume/mute changes apply live to a running session.

**Phase 2 (GUI, 2026-09-13):** the Mixer view with the full routing matrix (add/remove sources, per-source volume/mute/routing checkboxes), the shared per-source strip reused as inline mixers in the Record and Stream views (badges instead of the matrix, single implementation, three placements), the per-source filter panel (gate, compressor, limiter, expander, gain, 10-band EQ), `audio_routing_v1` persistence in the eframe app storage with restore-to-engine seeding, and the i18n keys (EN/DE). An empty source list keeps the legacy System/Microphone capture fully functional (opt-in routed mode). Application-kind sources are created with a `pending_app` device id until the Phase-3 capture backends resolve them.

**Phase 3 (Windows WASAPI per-app capture, 2026-09-13):** the first platform capture backend is live. `rivulet-audio` gains a process-loopback module that activates the WASAPI virtual audio device (`VAD\Process_Loopback`, Windows 10 2004+) via `ActivateAudioInterfaceAsync` with the target pid in a `VT_BLOB` params — the activation params are stack/Box-owned and the `PROPVARIANT` is `ManuallyDrop`-wrapped so `PropVariantClear` can never `CoTaskMemFree` a Rust-owned pointer (a real double-free bug caught by the round-trip test during development). The Mixer's Application-kind row shows a process picker (ToolHelp snapshot, refreshable — and re-enumerated live while the picker is open, bounded to 2 s like the #229 device picker, with exit-aware selection clearing); the selected pid becomes the source's `pid:<n>` device id. While a session is active, the GUI starts one `AppAudioCapture` thread per routed Application source and drains its frames through an mpsc channel into the engine's routed appsrcs (the engine is only touched from the UI thread). Sources without a pid stay `pending_app` and are never activated. Non-Windows platforms still show the pending-backend hint for Application sources.

**Phase 4 (Linux PipeWire per-app capture, 2026-09-14):** the Linux equivalent rides on a native PipeWire capture stream whose `target.object` points at the application's *sink-input* node (`media.class = Stream/Output/Audio`) — PipeWire routes everything a client plays through such a node, so a targeted capture stream receives exactly its audio. `rivulet-audio` gains a linux-gated `app_audio_pw` module with the same `AppAudioCapture`/`AppAudioProcess`/`list_audio_processes` contract as the Windows backend (48 kHz stereo f32, matching the routed appsrc caps; enumeration via a registry roundtrip; per-source private loop/context/connection so teardown never disturbs other captures; stop signaled via an atomic flag between iterate slices). On Linux the `pid:<n>` device id carries the PipeWire *node id* — both are session-scoped handles to "the thing the user picked", so the engine and persistence layers stay platform-agnostic. The GUI picker/lifecycle/drain wiring is now unified across Windows and Linux (`cfg(any(windows, linux))`), and the classification helpers (`is_sink_input_media_class`, `node_display_label`) are unit-tested without a daemon on every CI run.

**Phase 5 (macOS system-loopback fallback for Application sources, 2026-09-14):** macOS has no per-application capture API, so the fallback is the honest one: the system loopback — the first input device matching a known loopback driver (BlackHole, Soundflower, VB-Cable; the same keyword list as the legacy System capture) — is captured **once** and delivered to *every* routed Application source, with per-source volume/filters/mute still applied independently by the engine. `rivulet-audio` gains a macos-gated `app_audio_macos` module with the same `AppAudioCapture`/`AppAudioProcess`/`list_audio_processes` surface as the other backends (48 kHz stereo f32 matching the routed appsrc caps; cpal typed streams with the mandatory explicit `play()`; convert + resample on the worker thread so the realtime callback only copies bytes; atomic-flag stop with clean joins). The picker lists the loopback device first (capturable) followed by regular inputs; a Mixer hint states the sharing semantics (`audio_app_fallback_hint`, EN/DE). Without a loopback driver installed, capture fails with the descriptive install hint instead of recording silence. GUI wiring is now `cfg(any(windows, linux, macos))` everywhere, pinned by the new `per_app_capture_gating_covers_all_backends` GUI test and the `m6_audio_backend_phases_are_pinned` ci_pinning guard. **Follow-up (Core Audio device capture — issue [#231](https://github.com/thoser666/Rivulet/issues/231), macOS slice, 2026-09-25):** the macOS leg of the device half, via cpal. Device ids follow the `core-audio-in:<name>` convention (the cpal-reported device name — the stable identifier cpal's public API exposes; Core Audio device UIDs are not reachable through cpal). `rivulet-audio` gains the macOS-gated `device_capture_macos` module: `list_audio_devices()` enumerates input devices with loopback-capable virtual drivers (BlackHole, Soundflower, Loopback, VB-Cable — the per-app keyword list) sorted first, and `AudioDeviceCapture` streams one input device as 48 kHz stereo f32, converting the device's native sample format/channels/rate on the worker thread (the `app_audio_macos` DSP pattern). Honest `OutputDevice` semantics: macOS has no render-loopback API, so an `OutputDevice` source is only capturable through a virtual loopback driver — the picker reports loopback drivers as output-capable and shows the localized install hint (`audio_source_output_device_loopback_hint`), and a capture for a non-loopback output selection fails with a descriptive error instead of silently recording silence. The GUI picker and capture lifecycle are un-gated to `cfg(any(windows, linux, macos))`; without a selection the legacy placeholders keep working. With this slice, #231's proposal list is complete: device capture now covers Windows, Linux and macOS.

 **Follow-up (PipeWire device capture — issue [#231](https://github.com/thoser666/Rivulet/issues/231), 2026-09-25):** the *Linux* mirror of the device half. The `DeviceTarget` carrier gains the `pw-src:<node id>` (source node — microphone, virtual device) and `pw-mon:<node id>` (sink monitor — what that output plays) conventions alongside the WASAPI ones, parsed by the same `DeviceTarget::parse` so the GUI wiring stays platform-agnostic. `rivulet-audio` gains the Linux-gated `device_capture_pw` module: `list_audio_devices()` drains the PipeWire registry for capturable nodes (`media.class = Audio/Sink` monitors first, then `Stream/Input/Audio` source nodes, session defaults first), resolving the default markers from the `default` metadata object (`default.audio.sink` / `default.audio.source` JSON payloads, best-effort — without wireplumber metadata the picker works, only unmarked). `AudioDeviceCapture` streams one node as 48 kHz stereo f32 through a capture stream with `target.object = <node id>` — monitor capture adds `stream.capture.sink = true` — from a private loop/context/connection per source (the per-app pattern, so teardown never disturbs other captures). The GUI device picker and the `routed_device_targets`/`sync_device_audio_captures` lifecycle are un-gated to `cfg(any(windows, linux))`: the Linux Mixer's Input/Output rows show the same picker (friendly `node.description` labels, live 2 s refresh, cleared selection when a node vanished), routed device sources get one capture thread each, and strips show the friendly node name. Without a selection the legacy placeholders keep working. Pinned by an extension of `wasapi_device_capture_surface_is_pinned` (reusing the shared i18n keys `audio_source_pick_device` …); no new i18n keys were needed.

 **Follow-up (WASAPI device capture — issue [#229](https://github.com/thoser666/Rivulet/issues/229), 2026-09-24):** the *device* half of the audio matrix. The Mixer's Input/Output kinds were hardcoded to the legacy `default_input`/`system_loopback` placeholders; on Windows they now offer a WASAPI endpoint picker instead. Device ids follow the `wasapi-out:<endpoint id>` / `wasapi-in:<endpoint id>` convention (parsed by the new `DeviceTarget` in `rivulet-core`, the stable endpoint string so persisted configs survive reboots). `rivulet-audio` gains a Windows-gated `device_capture` module: `list_audio_devices()` enumerates active render/capture endpoints with friendly names and the console-default marker (render first, default first), and `AudioDeviceCapture` streams one endpoint as 48 kHz stereo f32 — shared-mode render **loopback** for output endpoints (e.g. the SteelSeries GG/Sonar virtual mixer channels), plain shared-mode capture for input endpoints, `AUTOCONVERTPCM | SRC_DEFAULT_QUALITY` converting the endpoint's native mix format so no resampling lives here. The GUI device picker mirrors the process picker (cached list, manual refresh, pending-selection hint, localized default marker) and re-enumerates live while it is open — bounded to one `MMDevice` enumeration every 2 s (the game-window-picker pattern), so plugged/unplugged endpoints appear or drop out without a restart and a selection is cleared when its endpoint vanished; routed device sources get one capture thread each via the same mpsc-drain lifecycle as the per-app path, and strips show the friendly endpoint name instead of the raw device id. Without a selection the legacy placeholders keep working, and non-Windows platforms are unchanged (macOS/Linux parity is a follow-up). Pinned by the `wasapi_device_capture_surface_is_pinned` ci_pinning guard; i18n keys `audio_source_pick_device`, `audio_source_refresh_devices`, `audio_source_no_device_selected`, `audio_source_default_device`, `audio_source_device_required`, `audio_device_capture_failed` (EN/DE).

**Not implemented yet:** none — all five phases plus the resource report are
merged (see the [completion report](m6-creator-toolkit-completion-report.md)
for the honest platform-evidence follow-ups). The #229 WASAPI device-capture
follow-up above ships with the same quality gates (unit + behavior tests,
i18n parity guard).
**Tracked in:** Milestone M6 — Creator Toolkit & Interactivity

## Problem

Today Rivulet's Mixer exposes two audio sources: **System** (all desktop audio
mixed) and **Microphone**. Both share a single filter chain and volume. OBS
studio lets streamers route individual apps (game, Spotify, Discord) to
separate tracks with independent filters and volume — essential for clean
recordings and stream mixes where e.g. music plays on stream but not in the
recording, or mic levels differ between record and stream.

## Goal

A **multi-track audio routing system** that lets the user:

1. Capture **individual application audio streams** (game, Spotify, Discord,
   browser, etc.) as separate named sources — not just one "System" mix.
2. Apply **independent filters and volume per source** (per-source filter chain:
   noise gate, compressor, expander, limiter, gain, EQ — same elements as
   today, but owned by each source).
3. Route each source **independently to the Record and Stream outputs**
   (checkbox matrix: Source × Output). A source can go to record only, stream
   only, both, or neither.
4. Persist the full routing configuration (source names, filter settings,
   volume, routing matrix) across restarts.
5. Expose everything through a **localised Mixer UI** (EN + DE i18n parity).

## Scope per platform

| Platform | App-specific capture mechanism | Status |
| --- | --- | --- |
| Windows | WASAPI process loopback (`ActivateAudioInterfaceAsync` on the virtual audio device) | **Implemented** (Phase 3) |
| Linux | PipeWire capture stream targeted at the app's sink-input node (`target.object=<node-id>`) | **Implemented** (Phase 4) |
| macOS | **System-loopback fallback**: one shared capture of the loopback device delivered to every Application source (no per-app capture API) | **Implemented** (Phase 5) |

> **Note:** per-app capture on macOS is limited. A fallback is to capture
> the system loopback and let the user split via routing in OS audio settings.
> The feature must degrade gracefully when per-app capture is unavailable.

## Engine changes

### New types

```rust
/// A named audio source — replaces the hardcoded System/Microphone pair.
pub struct AudioSource {
    pub id: AudioSourceId,       // unique, persisted
    pub name: String,            // user-editable, e.g. "Spotify"
    pub capture_backend: AudioCaptureBackend, // platform-specific
    pub volume: f64,             // 0.0 – 2.0, default 1.0
    pub muted: bool,
    pub filters: AudioFilterChain, // per-source filters
    pub routing: AudioRouting,     // record/stream matrix
}

/// Which outputs receive this source.
pub struct AudioRouting {
    pub record: bool,
    pub stream: bool,
}

/// Filter chain — same GStreamer elements as today, owned per-source.
pub struct AudioFilterChain {
    pub noise_gate: Option<NoiseGateConfig>,
    pub compressor: Option<CompressorConfig>,
    pub expander: Option<ExpanderConfig>,
    pub limiter: Option<LimiterConfig>,
    pub gain_db: f64,
    pub eq: Option<EqConfig>, // 10-band, same as today
}
```

### Engine API additions

```rust
impl RivuletEngine {
    // Source management
    pub fn add_audio_source(&mut self, source: AudioSource) -> AudioSourceId;
    pub fn remove_audio_source(&mut self, id: AudioSourceId);
    pub fn audio_sources(&self) -> &[AudioSource];
    pub fn set_audio_source_volume(&mut self, id: AudioSourceId, volume: f64);
    pub fn set_audio_source_muted(&mut self, id: AudioSourceId, muted: bool);
    pub fn set_audio_source_routing(&mut self, id: AudioSourceId, routing: AudioRouting);
    pub fn set_audio_source_filters(&mut self, id: AudioSourceId, filters: AudioFilterChain);
}
```

### Pipeline changes

The GStreamer pipeline gains per-source filter chains. Each audio source gets:

```
[app capture] ! queue ! audioconvert ! audioresample !
  [per-source filters: gate ! compressor ! expander ! gain ! EQ] !
  [routing tee] ──┬── record_tee → record mux
                  └── stream_tee → stream mux
```

When `separate_audio_tracks` is enabled for recording, each routed source
becomes its own AAC-encoded track in the MP4/MKV container. For streaming
(FLV), routed sources are mixed into the single FLV audio track (FLV only
supports one).

### Backward compatibility

- The existing `AudioTrack::System` / `AudioTrack::Microphone` pair becomes
  the default two sources when no user-configured sources exist.
- `push_audio_track()` continues to work for external callers; the engine
  maps it to the legacy System source.
- The `separate_audio_tracks` toggle remains but now controls per-source
  AAC encoding rather than a fixed two-track layout.

## GUI changes

### Mixer view

- **Source list:** each audio source appears as a row with name, volume
  slider, mute toggle, and filter button (opens filter panel).
- **Routing matrix:** two checkboxes per source row — "Record" and "Stream".
  Headers are column labels. Grayed-out when the output is not active.
- **Add / Remove:** "+" button to add a new source (platform-dependent:
  WASAPI app picker on Windows, PipeWire node picker on Linux, loopback
  driver hint on macOS); trash icon to remove.
- **Filter panel:** same filters as today (noise gate, compressor, expander,
  limiter, gain, 10-band EQ), but scoped to the selected source.

#### Live source levels

Every routed source row carries a level bar next to its name, in the Mixer view
and in the inline strips. The bar is fed by the source's own capture thread (the
WASAPI device or per-app capture on Windows, the PipeWire or Core Audio capture
elsewhere): the thread stores the peak of each frame, the UI swaps that peak to
zero when it draws the bar and decays the shown level, so a meter falls smoothly
instead of jumping between two quiet frames. A routed source that stays silent
is therefore visible before a take starts, and a device that delivers zeros
reads as silence rather than as a working source. The Linux master VU and the
per-source bars share `audio_peak_of`, so they cannot disagree about full scale.
The meter state of a source is dropped with the source in `sync_audio_routing`,
so adding and removing sources does not grow it.

### A session without an audio branch says so first

A device source whose endpoint no longer opens is left out of the session, and a
session with no source left runs with the audio branch off: the file and the
stream then carry no sound at all. `prepare_windows_audio` sets
`audio_warning` in that case, and the record view shows
`record_no_audio_source` under the status before the take starts. The read-back
after the stop reports the same fact, but only once the file exists.

### Inline mixers in Record / Stream views

The same per-source controls (volume, mute, filter) must be reachable without
leaving the active workflow — the Mixer sidebar alone is not enough:

- **Record view:** a compact mixer strip under the preview (volume + mute per
  source, routing badges "R"/"S", filter button) so recording start/stop never
  requires a view switch.
- **Stream view:** extend the existing audio section into the same inline
  mixer (volume + mute per source + live level meters), consistent with the
  Record strip. The full routing matrix stays in the Mixer view.
- Both inline mixers share the same rendered controls as the full Mixer view
  (single implementation, three placements) to avoid UI drift.

This also fixes the macOS gap: with per-source volume/filters becoming part of
the M6 routing feature, the macOS mixer must ship the same controls as
Windows/Linux (closing the M5 mixer follow-up from `docs/macos-recording.md`).

### Per-track buses (issue #242)

The OBS-style per-track model layers **mixing buses (tracks)** on top of the
per-source routing:

- **Tracks panel** (Mixer view): one row per bus with an enable checkbox, a
  master-gain slider (-30..+30 dB), a mute toggle, and a radio button for the
  streaming **send track** (the single bus encoded into FLV/RTMP).
- **Membership toggles:** every source strip shows one `N Track` toggle per
  enabled bus once any source has explicit membership (the track-model gate).
  A source feeds every bus it is a member of; empty membership keeps the
  legacy record/stream routing authoritative.
- **Persistence:** the bus list + send track live under their own versioned
  storage key `audio_tracks_v1` (separate from the main app blob and from
  `audio_routing_v1`). Corrupt or unknown-schema payloads fall back to the
  default four-bus config instead of breaking the restore.
- **Engine mirror:** GUI edits flag the config dirty; the next frame pushes
  it through `set_audio_track_config` (sanitized: bus count, send track and
  gain are clamped) and mirrors the sanitized result back into the UI.

**Core model** (`rivulet-core/src/audio_source.rs`):

```rust
/// The maximum number of mixing buses a session can configure (OBS parity).
pub const AUDIO_TRACK_MAX: u8 = 6;

/// One mixing bus ("track"): stable 1-based id, enabled flag, master gain
/// in dB (-30..+30) and a mute toggle. `effective_volume()` converts the
/// pair to the linear `volume` element scale (0.0 when muted).
pub struct AudioBus { pub id: u8, pub enabled: bool, pub gain_db: f64, pub muted: bool }

/// The persisted per-track configuration (`audio_tracks_v1`): the bus list
/// in track order plus the 1-based streaming send track.
pub struct AudioTrackConfig { pub version: u32, pub tracks: Vec<AudioBus>, pub send_track: u8 }
```

`AudioSource` carries **track membership** (`pub track_members: Vec<u8>`,
additive over the legacy `routing` booleans via `#[serde(default)]`); a
source feeds every bus whose id is in the list. The engine opts into the
track model as soon as **any** source has non-empty membership
(`uses_track_model`); with all-empty membership the legacy record/stream
routing stays authoritative, so existing `audio_routing_v1` configs behave
exactly as before.

**Migration:** `migrate_routing_to_tracks(routing, sources)` builds a
default `AudioTrackConfig` and maps a legacy `audio_routing_v1` config onto
membership — `routing.record` → member of track 1, `routing.stream` → member
of the send track, neither → empty membership (silent everywhere, as before).
It is a pure, round-trip-safe transform: the legacy booleans remain in the
payload and stay authoritative until the pipeline builder consumes the track
model.

**Engine API additions** (`rivulet-core/src/lib.rs`):

```rust
impl RivuletEngine {
    pub fn audio_track_config(&self) -> &AudioTrackConfig;                    // sanitized view
    pub fn set_audio_track_config(&mut self, config: AudioTrackConfig);       // sanitized (count/send/gain)
    pub fn set_audio_bus_gain(&mut self, bus: u8, gain_db: f64) -> bool;      // ±30 dB, live
    pub fn set_audio_bus_muted(&mut self, bus: u8, muted: bool) -> bool;      // live
    pub fn set_audio_source_track_members(&mut self, id: Uuid, members: Vec<u8>) -> bool;
}
```

Gain/mute changes apply **live** to the running pipeline without a restart:
each bus mix ends in a named `volume name=track_<n>_vol` element whose
`volume` property is re-set via `apply_track_live_volume` (a failed lookup —
unknown/disabled/empty bus or no built pipeline — returns `false`).

**Pipeline changes:** every enabled bus with at least one member becomes its
own independently editable mix (`track_bus_mix`: single-member direct chain,
multi-member through an `audiomixer` with the explicit F32/2ch/48 kHz input
caps) feeding its own `avenc_aac` branch. Which muxers see a bus is selected
by the caller:

- *recording only* — one AAC track per member bus,
- *streaming only (FLV/RTMP, single audio track)* — only the send bus is
  encoded,
- *dual output* — the bus mix fans through a `bus<n>_tee` into the recording
  encoder **and** the stream encoder, so both outputs reuse the same
  live-editable chain (no duplicated routing logic).

Slice 3 (container/remux parity): per-track branches target the muxer's
**named** request pads so the video branch can never attach to an audio pad —
`mux.audio_<n>`/`mux.video_0` on mp4mux/qtmux/matroskamux, and on mpegtsmux
the generic `mux.sink_<pid>` pads where the pid is `0x101 + index` (the video
branch takes the pid after all audio branches; 0x100 itself is reserved for
the PMT/PCR). The recording therefore carries all audio tracks from MP4, MKV,
MOV and TS **and** through the crash-safe intermediate remux
(`remux_to_mp4`, `RemuxPlan`) to the final MP4 — verified E2E for all four
`RecordingContainer` values with a Discoverer assertion.

The TS path counts its streams from a pure-byte PMT pre-scan
(`scan_mpegts_stream_kinds`) so every muxer request pad exists before the
remux pipeline starts and pad assignment cannot race the muxer's
"refuse pads once configured" rule. Two details in that parser decide whether
the last audio track survives the remux and are pinned by the
`container::tests::pmt_scan_*` unit tests (they synthesize a transport stream in
a temp file, so no recording is needed): `section_length` counts the bytes
*after* the length field, so a section ends at `3 + section_len` (minus the
trailing CRC32) — using `section_len` directly ends three bytes early and skips
the final stream entry; and mpegtsmux rewrites the PMT as streams materialize,
so the **last** PMT version wins rather than the first.

A PMT entry is not evidence that a track reached the file, only that it was
declared: `mpegtsmux` lists a stream as soon as its pad is configured, while the
encoder behind it may still be priming. `scan_mpegts_payload_bytes` counts the
payload bytes each PMT kind actually carries (pinned by
`container::tests::payload_scan_*`, same synthetic-stream approach), and the
audio-track recording test uses it instead of a fixed sleep: it keeps recording
until **every** audio track the PMT names has carried payload (plus the video
stream), and only then stops — a per-kind total would also pass with one track
still priming, and the assertions that follow claim both tracks survive. That closes
the intermittent macOS failure in
[#438](https://github.com/thoser666/Rivulet/issues/438) — a session stopped
during encoder priming left audio tracks that existed in the PMT and nowhere
else, and the assertion now names the leg (recording or remux) and the payload
bytes it saw instead of reporting a bare "0".

### Settings

- Persisted in `eframe::Storage` under a versioned JSON schema:
  `audio_routing_v1: { sources: [...], routing: [...] }`
- Per-track buses (issue #242) persist separately as
  `audio_tracks_v1: { version, tracks: [...], send_track }`.
- Secrets / tokens are never stored here (same rule as M11 P1).

### Advanced audio properties (issue #486)

Every audio source carries an `AudioAdvanced` block and an ordered filter chain:

- **Sync offset:** `sync_offset_ms` is clamped to -950..=+2000 ms. The engine
  applies it once at the capture boundary in `push_audio_source`
  (`AudioSyncState`): positive offsets hold frames in a delay queue, negative
  offsets trim leading frames once, and zero bypasses the queue. The pipeline
  carries no delay element, so the offset is never applied twice.
- **Monitoring:** `AudioMonitoring::{Off, MonitorOnly, MonitorAndOutput}` with an
  optional `monitoring_device`. `MonitorOnly` mutes the source in recording and
  streaming pipelines (and track buses) while local playback runs through
  `audio_monitor::AudioMonitorOutput` (`wasapisink` / `pipesink` /
  `pipewiresink` / `osxaudiosink` / `autoaudiosink`). A missing or unsupported
  device fails, keeps monitoring off, and stores the error for the dialog;
  changing the monitoring config clears the error. A valid device starts and
  stops playback.
- **Pan:** `pan` is clamped to -1.0..=+1.0; `pan_balance_gains` returns the
  `(left, right)` gains for -1/0/+1 (full left, centre, full right). The engine
  adds `audiopanorama method=simple panorama=<value>` to the source head when
  the factory exists.
- **Ordered filter list:** `AudioFilterConfig.order` holds
  `AudioFilterEntry { kind, enabled }`. An empty order keeps the legacy
  canonical order. `add_filter`, `remove_filter`, `move_filter`,
  `move_filter_up`, `move_filter_down` and `set_filter_enabled` edit the list;
  disabled stages stay in the list without emitting a pipeline element.
  Unsupported GStreamer elements are still skipped and reported through
  `skipped_elements`.
- **GUI:** the gear button opens the **Advanced audio** dialog with sync offset,
  pan, monitoring mode/device/status and the filter chain (enable, reorder,
  remove, add, gain/EQ values). Edits go through a per-source undo/redo stack
  in `RivuletApp`, and `sync_audio_monitoring` starts/stops monitoring for an
  active session, a manual start, or stops it after a failure/user stop.
- **Monitoring hotkeys (issue #512):** `monitor_toggle` and `monitor_cycle` in
  the hotkey registry (unbound by default, rebindable in Settings → Hotkeys)
  act on the audio source selected in the Mixer. Toggle switches off or back to
  the last active monitoring mode (`AudioMonitoring::toggled`), cycle walks
  off → monitor only → monitor and output → off (`AudioMonitoring::cycled`).
  The dispatch reuses the #486 edit path and `audio_monitoring_manual`, so the
  configured device and the existing error/status line apply and a missing or
  stale selection is a no-op with the Mixer hint. Both stay behind the
  text-input guard and never block an active recording or stream.
- **Persistence and OBS:** `AudioAdvanced` and `AudioFilterConfig.order` use
  `#[serde(default)]`, so existing `audio_routing_v1` configs load unchanged.
  The OBS importer reports `sync`, `monitoring_type` and `balance` as
  `AudioPropertiesNotCarried` because scenes carry no audio-source records.

## i18n keys (new)

| Key | EN | DE |
| --- | --- | --- |
| `audio_source_add` | Add Source | Quelle hinzufügen |
| `audio_source_level` | Level | Pegel |
| `audio_source_remove` | Remove | Entfernen |
| `audio_source_name` | Source name | Quellenname |
| `audio_routing_record` | Record | Aufnahme |
| `audio_routing_stream` | Stream | Stream |
| `audio_routing_hint` | Choose which outputs receive this source | Wähle, welche Ausgaben diese Quelle erhalten |
| `audio_filter_per_source` | Filters for {name} | Filter für {name} |
| `audio_advanced_title` | Advanced audio — {0} | Erweitertes Audio — {0} |
| `audio_sync_offset` | Sync offset (ms) | Sync-Versatz (ms) |
| `audio_pan` | Pan / Balance | Panorama / Balance |
| `audio_monitoring_mode` | Audio monitoring | Audio-Monitoring |
| `audio_monitoring_off` | Monitor off | Monitoring aus |
| `audio_monitoring_only` | Monitor only (mute output) | Nur abhören (Ausgabe stumm) |
| `audio_monitoring_and_output` | Monitor and output | Abhören und ausgeben |
| `audio_monitoring_device` | Monitoring device | Wiedergabegerät |
| `audio_monitoring_default_device` | Default output | Standardausgabe |
| `audio_monitoring_start` | Start monitoring | Monitoring starten |
| `audio_monitoring_stop` | Stop monitoring | Monitoring stoppen |
| `audio_monitoring_running` | Monitoring active | Monitoring aktiv |
| `audio_monitoring_stopped` | Monitoring stopped | Monitoring gestoppt |
| `audio_monitoring_error` | Monitoring unavailable: {0} | Monitoring nicht verfügbar: {0} |
| `audio_monitoring_no_source` | Select an audio source in the Mixer first. | Wähle zuerst eine Audio-Quelle im Mixer aus. |
| `audio_monitoring_select_hint` | Select this audio source for the monitoring hotkeys | Diese Audio-Quelle für die Monitoring-Tastenkürzel auswählen |
| `audio_filter_chain` | Filter chain | Filterkette |
| `audio_filter_add` | Add filter | Filter hinzufügen |
| `audio_filter_move_up` | Move up | Nach oben |
| `audio_filter_move_down` | Move down | Nach unten |
| `audio_filter_noise_gate` | Noise gate | Noise Gate |
| `audio_filter_expander` | Expander | Expander |
| `audio_filter_compressor` | Compressor | Kompressor |
| `audio_filter_limiter` | Limiter | Limiter |
| `audio_filter_gain` | Gain | Verstärkung |
| `audio_filter_equalizer` | 10-band equalizer | 10-Band-Equalizer |
| `audio_advanced_undo` | Undo | Rückgängig |
| `audio_advanced_redo` | Redo | Wiederholen |
| `obs_check_hint_check_audio` | Set the audio properties in the Mixer's Advanced audio dialog | Die Audioeigenschaften im Dialog „Erweitertes Audio“ des Mixers setzen |
| `audio_capture_app_select` | Select application audio | Anwendungs-Audio auswählen |
| `audio_capture_loopback_hint` | System loopback required — install BlackHole (macOS) or configure PipeWire (Linux) | System-Loopback erforderlich — installiere BlackHole (macOS) oder konfiguriere PipeWire (Linux) |
| `audio_tracks_panel_title` | Tracks | Tracks |
| `audio_tracks_hint` | Sources feed every track they are members of; the recording gets one track per track. The stream encodes the send track. | Quellen speisen jeden Track, in dem sie Mitglied sind; die Aufnahme erhält einen Track pro Track. Der Stream kodiert den Send-Track. |
| `audio_tracks_track` | Track | Track |
| `audio_tracks_enabled` | Enabled | Aktiv |
| `audio_tracks_gain` | Master gain | Master-Pegel |
| `audio_tracks_send` | Send | Send |
| `audio_tracks_send_hint` | Encode this track into the stream | Diesen Track in den Stream kodieren |
| `audio_tracks_members` | Member of | Mitglied von |
| `audio_tracks_membership_hint` | Feed this source into the track | Diese Quelle in den Track einspeisen |

## Quality gate (M6-specific)

The following M6-specific checks must pass before this feature ships:

- [x] Per-source volume, mute, and filter settings survive a serialize →
  deserialize round-trip (unit test).
- [x] Routing matrix: a source routed to record only does NOT appear in the
  stream output, and vice versa (integration test with mock pipeline).
- [x] At least one source routed to record: recording starts without error.
  Zero sources routed: recording starts with a warning and no audio tracks.
- [x] Stream mix contains exactly the sources with `stream = true` (FLV
  single-track verification).
- [x] Platform fallback: on macOS where per-app capture is unavailable, the
  UI shows the loopback hint and the system source acts as the single
  "System" capture (behaviour test).
- [x] CPU/memory/frame-time stays within the M6 resource budget when
  5+ sources with full filter chains are active simultaneously —
  measured, see [`docs/m6-audio-resource-report.md`](m6-audio-resource-report.md)
  (6 sources, full chains: push p99 ≤ 60 µs, CPU delta ≈ 0, memory growth
  ≤ 3.2 MiB, linear graph scaling, 6 AAC tracks in the output; harness
  `rivulet-core/tests/m6_resource_report.rs`, JSON validated by
  `scripts/resource-efficiency-check.py`). Video-path frame-time impact is
  `N/A` here (G5's capture-side gate, synthetic video feed).
- [x] i18n parity: every new key exists in EN and DE locale files
  (`ci_pinning` guard).
- [x] Per-track buses (issue #242): bus config + send track survive the
  eframe storage round trip under the dedicated `audio_tracks_v1` key;
  corrupt or unknown-schema payloads restore the default config, and the
  engine receives the sanitized config (unit tests in the GUI crate).
- [x] Advanced audio properties (issue #486): sync offset/monitoring/pan survive
  save/restore and undo/redo, offsets and pan clamp, pan gains at -1/0/+1 are
  full left/centre/full right, a missing monitoring device stays off and
  reports an error while a valid device starts/stops, filter reordering is
  deterministic and reports unsupported elements, OBS audio settings are
  reported as not carried, and EN/DE i18n keys exist.

## Out of scope (this feature)

- VST3 plugin hosting (tracked separately in `docs/vst3.md`).
- Cloud/streaming remote audio routing.
- MIDI-triggered audio source switching.
- ASIO backend (Windows pro-audio niche; follow-up if requested).
