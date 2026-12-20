# S5a – Browser Source Spike

**Status:** ✅ S5a spike done; S5b portable contract and configuration UI implemented  
**Date:** 2026-08-23  
**Author:** Buffy (Codebuff)

## Goal

Evaluate platform webviews for embedding interactive web content as a scene source in Rivulet.
The browser source should render a URL into a GPU texture, support user interaction
(mouse/keyboard), and work on Windows, Linux, and macOS.

## Platform Webview Matrix

| Platform | WebView | Rust Crate | GPU Rendering | Interaction | Transparency | Maturity |
|----------|---------|-------------|---------------|-------------|--------------|----------|
| Windows  | WebView2 (Chromium) | `wry` / `tao` | ✅ via ICoreWebView2 Composition | ✅ Full | ✅ Supported | Production-ready |
| Linux    | WebKitGTK (WebKit) | `wry` / `webkit2gtk` | ⚠️ Requires offscreen → texture copy | ✅ Full | ⚠️ Limited | Production-ready |
| macOS    | WKWebView (WebKit) | `wry` / `cocoa` | ✅ CALayer-based | ✅ Full | ✅ Supported | Production-ready |

## Recommendation: Use `wry`

[`wry`](https://github.com/nicedoc/wry) is the most mature cross-platform WebView crate for Rust.
It abstracts WebView2 (Windows), WebKitGTK (Linux), and WKWebView (macOS) behind a unified API.

### Key Features
- URL loading, HTML content, custom protocols
- JavaScript evaluation and IPC (JavaScript → Rust)
- User input handling (mouse, keyboard)
- Offscreen rendering (headless mode)
- Window/layer embedding

### GPU Texture Integration

The challenge is getting the webview's rendered output into a GStreamer pipeline as a video frame.

**Approach 1: Offscreen Rendering + Pixel Readback**
```rust
// wry supports offscreen rendering
let webview = WebViewBuilder::new()
    .with_offscreen(true)
    .build()?;

// On each frame, read pixels from the webview surface
let pixels = webview.read_pixels()?; // RGBA buffer
// Feed into GStreamer appsrc
```

**Approach 2: Shared Texture (Windows only)**
- WebView2 supports ICoreWebView2CompositionController for direct composition
- Can share the texture with OBS/Rivulet's render pipeline
- Best performance, but platform-specific

**Approach 3: Screenshot Timer**
- Periodically screenshot the webview surface
- Convert to RGBA and push into pipeline
- Simpler but less performant

### Recommended Approach

**Offscreen Rendering + Pixel Readback** for cross-platform compatibility.
Platform-specific optimizations (shared texture on Windows) can be added later.

## Implementation Sketch

```rust
// rivulet-core/src/browser_source.rs

pub struct BrowserSource {
    url: String,
    width: u32,
    height: u32,
    fps: u32,
    interaction_enabled: bool,
    zoom_level: f64,
    custom_css: Option<String>,
    // Internal wry WebView
    webview: Option<WryWebView>,
}

impl BrowserSource {
    pub fn new(url: &str, width: u32, height: u32) -> Self { ... }
    pub fn navigate(&mut self, url: &str) -> Result<()> { ... }
    pub fn execute_js(&self, script: &str) -> Result<String> { ... }
    pub fn read_pixels(&self) -> Option<Vec<u8>> { ... } // RGBA
    pub fn resize(&mut self, width: u32, height: u32) { ... }
}
```

## Dependencies

```toml
[dependencies]
wry = "0.35"
tao = "0.28"   # Event loop (required by wry)
```

## Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| WebKitGTK pixel readback is slow | Medium | Throttle updates, use shared memory |
| WebView2 not available on older Windows | Low | WebView2 runtime installer ships with Rivulet |
| CSS/JS injection security | Medium | Sandbox mode, CSP headers |
| Memory usage (Chromium) | High | Offscreen rendering, lazy loading |

## Conclusion

**Go/No-Go:** ✅ Go

Browser source is feasible on all platforms using `wry`. The main challenge is
GPU texture integration, which can be solved with offscreen rendering + pixel readback.

## S5b implementation status

The first S5b slice is now implemented without coupling `rivulet-core` to a
native window/event loop:

- `rivulet-core/src/browser_source.rs` owns the validated URL, viewport, FPS,
  zoom, transparency, custom CSS, bounded interaction queue, and latest RGBA
  frame contract.
- `BrowserSourceBackend` is the adapter boundary for WebView2 on Windows,
  WebKitGTK on Linux, and WKWebView on macOS. An adapter consumes queued
  `BrowserInput` events and submits `BrowserFrame` values to the source.
- The Scenes view exposes URL, viewport, interaction, transparency, zoom, and
  custom-CSS configuration in both supported UI locales.
- Unit tests cover URL policy, viewport/frame validation, serialization,
  interaction back-pressure, navigation invalidation, and settings bounds.

The native webview adapter and GPU texture upload remain the next implementation
slice. Until that adapter is present, the UI deliberately reports that it is
waiting for the webview renderer instead of pretending a browser frame exists.

### S5c reference backend (M6.9, issue #215)

To de-risk the native adapter, `rivulet-core` now ships a deterministic,
offscreen-safe implementation of the whole `BrowserSourceBackend` contract:

- `SyntheticBrowserBackend` implements every trait method (`navigate`,
  `resize`, `set_transparent`, `set_interaction_enabled`, `set_zoom_level`,
  `evaluate_javascript`, `send_input`, `poll_frame`) without touching a native
  window or event loop, so it runs in headless CI on all three platforms.
- `poll_frame` emits reproducible RGBA frames whose colour is derived from the
  URL, viewport, and monotonic sequence number; two instances navigating to the
  same URL at the same viewport produce byte-identical frames.
- `prime_browser_backend(backend, config)` applies a full `BrowserSource`
  configuration in one call and returns the sequence of the first frame,
  mirroring exactly the steps a GUI driver will take for a real adapter.
- Unit tests cover reproducibility, input/JS forwarding, dimension and zoom
  validation, and the priming driver.

This gives the scene snapshot pipeline and the GUI↔backend wiring a testable
happy path today, and serves as the behavioural template the native `wry`
adapter must reproduce (per the acceptance criteria below).

### Adapter acceptance criteria

A platform adapter can complete S5b when it:

1. creates an off-screen WebView and applies the serialized configuration;
2. forwards pointer/keyboard input only when interaction is enabled;
3. submits correctly sized RGBA frames at or below the configured FPS;
4. preserves alpha when transparency is enabled;
5. runs the same adapter contract tests on Windows, Linux, and macOS.


## Windows POC (M6.9, issue #215) + first adapter slice (#227)

A proof of concept in `rivulet-browser` (described in `rivulet-browser/src/wry_backend.rs`)
proves all remaining #215 risk items on Windows:

- **Embedding:** a real WebView2 viewport is created with `wry` 0.57 on a
  dedicated webview thread that owns a small Win32 host window of its own
  (`CreateWindowExW` with `WS_POPUP` and no `WS_VISIBLE`: the window is never
  shown, so nothing appears on the desktop). The thread pumps that window with
  `GetMessageW`/`TranslateMessage`/`DispatchMessageW`; `wry` builds the
  webview as a child of the host window via `build_as_child` and a
  `raw-window-handle` wrapper around the HWND. No `winit` event loop is
  involved. Earlier the adapter created a second `winit` 0.30 `EventLoop` on
  the thread; winit allows only one event loop per process and eframe already
  owns a winit loop on the main thread, so `EventLoopBuilder` failed with
  `EventLoop can't be recreated` and the backend never started inside the GUI.
  A plain Win32 window has no such limit.
- **Decoupled contract:** commands (`navigate`, `resize`, `zoom`, `evaluate`)
  flow one way over a channel; each queued command posts a private `WM_APP`
  message to the host window so the pump wakes and drains the channel. Frames
  come back the other way through the existing `BrowserSourceBackend`
  contract (`BrowserFrame::new(w, h, rgba, seq)`).
- **Startup failures have their own error kinds:** `spawn` waits for the first
  report of the webview thread. A reported creation failure (host window or
  webview) is `BrowserSourceError::BackendUnavailable(reason)`, a thread that
  ended before reporting is `BackendExited`, and no answer within 5 s is
  `BackendTimeout`. A capture whose PNG cannot be decoded is `FrameDecode`.
  Before this split all of them surfaced as
  `InvalidDimensions { width: 320, height: 180 }` - the size of the spike
  surface, not the user's viewport.
- **Resize is DPI independent:** the resize command sets the WebView2
  controller bounds and sizes the container and host windows in physical
  pixels directly, instead of going through wry's logical `set_bounds`, so a
  capture always has exactly the configured pixel size even on a scaled
  display.
- **Frame capture via `ICoreWebView2::CapturePreview`:** renders PNG into an
  `IStream` (`CreateStreamOnHGlobal`), read back with `Stat`→`cbSize`,
  `Seek(STREAM_SEEK_SET)` and `Read`, then decoded to RGBA on the calling
  thread. GDI (`PrintWindow`/`BitBlt`) was tried first but only ever produced
  white frames because WebView2 composites through DirectComposition, not the
  window DC — the experiment is kept in the git history of the module.
- **Verified end-to-end:** the `#[ignore]` spike test serves a pink
  (`#ca3b7f`) page from a local HTTP server and asserts the captured centre
  pixel matches, with the correct 320×180 size, several runs in a row. Two
  more `#[ignore]` desktop tests pin the app condition: one creates a winit
  event loop first and then spawns the backend (it must still capture - the
  regression that broke the GUI), the other runs two backends in one process
  and checks each captures its own page. The non-ignored test
  `wait_ready_names_each_startup_failure` pins the three startup error kinds.
  Run the desktop tests with `cargo test -p rivulet-browser -- --ignored`.

Issue #227 turns the POC into the first production-adapter slice:

- **Input forwarding (real, not a placeholder):** wry 0.57 hosts WebView2 in
  *windowed* mode (`ICoreWebView2Controller`), so the composition-only
  `SendMouseInput`/`SendPointerInput` APIs are unavailable. Input is instead
  translated to the equivalent Win32 message sequence (`WM_MOUSEMOVE`,
  `WM_LBUTTONDOWN/UP`, `WM_RBUTTONDOWN/UP`, `WM_MBUTTONDOWN/UP`,
  `WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL`, `WM_KEYDOWN/WM_CHAR/WM_KEYUP`) and posted
  to the WebView2 surface HWND (the container's `GW_CHILD`). The pure
  mapping functions (`key_to_vk`, `key_to_char`, `pack_client_coords`,
  `wheel_delta_from_scroll`) are unit-tested without a window. Interaction is
  a no-op while `interaction_enabled` is false.
- **Transparency:** runtime toggle through
  `ICoreWebView2Controller2::SetDefaultBackgroundColor`
  (`COREWEBVIEW2_COLOR{A:0}` → transparent alpha in the captured PNG).
- **Non-blocking poll:** captured PNGs arrive on a persistent channel; the
  GUI tick only `try_recv`s, guarded by an in-flight flag so `CapturePreview`
  never stacks. `WryBrowserBackend` tracks a monotonic frame sequence.
- **GUI wiring:** `rivulet-gui` holds a
  `Box<dyn BrowserSourceBackend<Error = BrowserSourceError>>`, spawns the wry
  adapter on Windows (exactly once; fail → `browser_backend_failed`), and each
  Scenes-frame tick calls `sync_browser_backend` (diff-only settings push),
  drains `take_input_events()`, polls a frame into `browser_source`, and
  uploads it as an egui preview texture. Sync/input/poll are covered by GUI
  tests against `SyntheticBrowserBackend` on every platform.

Implementation notes from the spike that a production adapter must keep:

- The first `CapturePreview` call may fail with `0x8007139F`
  (`ERROR_WRONG_STATE`) while the webview is still on `about:blank`; the poll
  loop treats that as "no frame yet" and retries.
- The test server must fully drain the request headers before answering,
  otherwise WebView2 intermittently rejects the page with
  `chrome-error://chromewebdata/` (classic `ECONNRESET` race on
  `Connection: close`).
- A timed-out spike run leaves a stuck WebView2 browser process behind that
  holds the profile folder; killing stray `msedgewebview2.exe` processes
  restores stability before re-running.
- `data:` URLs are still rejected by the core URL policy, which is why the
  spike navigates to a loopback HTTP server instead.

The remaining #227 scope is on the roadmap: the WebView2 composition
controller route for direct texture sharing, and Linux/macOS adapters that run
the same contract tests.

### Per-source browser settings and frames

Each browser source is its own page: two browser layers never share a picture.

- **Settings on the source**: `Source::browser` (`Option<BrowserSource>`)
  carries that source's URL, viewport, FPS, zoom, transparency, interaction
  flag and custom CSS. It serializes with the collection and copies with
  `SourceManager::duplicate_source` and paste. Sources saved before this
  change have `browser: None` and inherit the persisted app template
  (`RivuletApp::browser_source`) on their first tick or panel edit; a newly
  added browser source starts from that template.
- **Frames keyed by source id**: `compose_scene` and `compose_scene_with_chat`
  take a `HashMap<Uuid, SnapshotFrame>` of newest browser frames, and every
  `Browser` layer is filled from the entry for its own `source_id` (a missing
  entry keeps the layout tile, never another layer's frame). The Live picture
  looks up each browser layer's preview texture by source id for the same
  reason.
- **One runtime per visible source**: the GUI keeps
  `browser_runtimes: HashMap<Uuid, BrowserRuntime>` with the backend, the
  applied-settings diff state and the preview texture for each browser source
  that is needed right now: the visible browser layers of the composed active
  scene and of the Live/Studio preview scene. Backends spawn lazily per
  source; hiding a layer or deleting the source drops its runtime, which
  closes that WebView2, and clears its cached frame. The Scenes panel still
  edits a hidden source's settings; it shows the pending preview until the
  source is visible again.
- **Cheap snapshots**: `BrowserSource::latest_frame` is an `Arc<BrowserFrame>`,
  so the capture worker's scene snapshot every 250 ms shares the frame buffer
  instead of copying it.
- **Panel**: the Scenes browser panel edits the selected browser source (else
  the first browser source of the active scene, else the first in the
  collection). Alert overlay import loads the built widget URL into that same
  source, or into the template when the collection has no browser source.
- **Tests**: `rivulet-core` covers serialization, legacy JSON without the
  field, duplication and the two-overlay composition; `rivulet-gui` tests two
  synthetic backends rendering into two layers, runtime teardown on hide,
  template inheritance, panel/alert targeting and one preview texture per
  source. The existing ignored desktop test `two_backends_capture_independently`
  still proves two native backends in one process.

> Note: the composed picture is still painted in z-order, so a full-canvas
> opaque layer above a browser layer (for example a game-capture tile) covers
> it. That is a scene layout matter, not a shared-frame issue.


## References

- [wry GitHub](https://github.com/nicedoc/wry)
- [WebView2 Docs](https://learn.microsoft.com/en-us/web-platform/webview2)
- [WebKitGTK Docs](https://webkitgtk.org/)
- [WKWebView Docs](https://developer.apple.com/documentation/webkit/wkwebview)
- [OBS Browser Source](https://github.com/obsproject/obs-studio/tree/master/plugins/obs-browser)
