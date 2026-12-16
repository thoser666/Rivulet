//! Windows WebView2 backend (issue #215, M6.9; own window since the
//! event-loop fix).
//!
//! This is the native [`BrowserSourceBackend`] for Windows. It embeds a real
//! WebView2 viewport via [`wry`] and ships each rendered frame as RGBA pixels
//! through the core contract ([`BrowserSourceBackend`], [`BrowserFrame`]).
//!
//! The webview lives on its own thread, in a small Win32 host window that the
//! thread owns: `CreateWindowExW` creates it, `GetMessageW`/`DispatchMessageW`
//! pump its messages, and the thread exits when the backend is dropped. The
//! host window is deliberately **not** a `winit` window: winit allows only
//! one `EventLoop` per process and eframe already owns it on the main thread,
//! so a second winit loop failed with `EventLoop can't be recreated` and the
//! backend never started inside the app. A plain window needs no event loop
//! and leaves the GUI thread fully decoupled: commands go out over a channel
//! and wake the pump with a posted `WM_APP` message, frames come back over a
//! second channel that [`WryBrowserBackend::poll_frame`] only `try_recv`s.
//!
//! Frame capture uses the official WebView2 [`CapturePreview`] API
//! (`ICoreWebView2::CapturePreview`) which yields composited pixels even when
//! the window is off-screen. GDI (`PrintWindow` / `BitBlt`) was tried first
//! but only ever produced white frames, because WebView2 composites through
//! DirectComposition rather than the window DC - that experiment is kept in
//! the git history of this file. `CapturePreview` is also what a production
//! adapter would use. The PNG is decoded back to RGBA on the calling (GUI)
//! thread, so the COM stream stays confined to the webview thread.

use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use rivulet_core::browser_source::{
    BrowserFrame, BrowserInput, BrowserMouseButton, BrowserSource, BrowserSourceBackend,
    BrowserSourceError,
};
use webview2_com::CapturePreviewCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Controller2,
    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, COREWEBVIEW2_COLOR,
};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::IStream;
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetWindow,
    GetWindowRect, LoadCursorW, PostMessageW, RegisterClassExW, SetWindowPos, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, GW_CHILD, IDC_ARROW, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
    WM_APP, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use wry::raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use wry::WebViewExtWindows;

/// Size of the "browser surface" the spike creates.
const SPIKE_WIDTH: u32 = 320;
const SPIKE_HEIGHT: u32 = 180;
/// Window class of the backend's own host window.
const HOST_CLASS_NAME: PCWSTR = w!("RivuletBrowserHost");
/// Private message posted to the host window to wake the message pump after a
/// command was queued in the channel.
const WM_APP_WAKE: u32 = WM_APP + 1;
/// How long [`WryBrowserBackend::spawn`] waits for the webview to be ready.
const READY_TIMEOUT: Duration = Duration::from_secs(5);

/// Commands the GUI thread sends to the webview thread.
#[derive(Debug)]
enum Command {
    Navigate(String),
    Resize {
        width: u32,
        height: u32,
    },
    SetTransparent(bool),
    SetInteractionEnabled(bool),
    SetZoom(f64),
    EvaluateJavaScript(String),
    /// Forward a [`BrowserInput`] event to the WebView2 viewport by posting
    /// the equivalent Windows-message sequence to its shared HWND.
    SendInput(BrowserInput),
    /// Capture a frame with `ICoreWebView2::CapturePreview` and publish the
    /// PNG bytes on the thread's persistent frame channel.
    Capture,
    Shutdown,
}

/// The host window handed to `wry` as the webview's parent.
///
/// `wry::WebViewBuilder::build_as_child` accepts any type that exposes its
/// HWND through `raw-window-handle`; this wrapper provides that for the
/// Win32 window the webview thread created.
struct HostWindow(HWND);

impl HasWindowHandle for HostWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0 .0 as isize).ok_or(HandleError::NotSupported)?;
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(hwnd));
        // SAFETY: the host window outlives this borrow; `HostWindow` only
        // exists while `run_webview_thread` owns the created window.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

/// Window procedure of the host window. The window has no client painting of
/// its own; the webview is a child window, and commands are drained from the
/// channel after the pump returns from `GetMessageW`.
unsafe extern "system" fn host_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Create the backend's own top-level host window. It is a small tool window
/// that is never shown: no `WS_VISIBLE`, so nothing appears on the desktop.
/// The webview child keeps its controller visible, so WebView2 still paints
/// and `CapturePreview` still returns frames.
fn create_host_window(width: u32, height: u32) -> Result<HWND, String> {
    unsafe {
        let module = GetModuleHandleW(None).map_err(|error| error.to_string())?;
        let instance = HINSTANCE(module.0);
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(host_window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: HOST_CLASS_NAME,
            ..Default::default()
        };
        // A second backend in the same process finds the class already
        // registered; the name is fixed, so that is fine.
        RegisterClassExW(&class);
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            HOST_CLASS_NAME,
            w!("Rivulet Browser"),
            WS_POPUP,
            100,
            100,
            width as i32,
            height as i32,
            None,
            None,
            Some(instance),
            None,
        )
        .map_err(|error| format!("host window: {error}"))
    }
}

/// Resize the host window, the webview's container window and the WebView2
/// controller to `width`x`height` physical pixels. Going through wry's
/// `set_bounds` would scale the size by the display DPI, and a capture must
/// have exactly the configured pixel size to pass the core frame check.
fn resize_webview(
    webview: &wry::WebView,
    host: HWND,
    width: u32,
    height: u32,
) -> windows::core::Result<()> {
    let container = WebViewExtWindows::hwnd(webview);
    let controller: ICoreWebView2Controller = WebViewExtWindows::controller(webview);
    let bounds = RECT {
        left: 0,
        top: 0,
        right: width as i32,
        bottom: height as i32,
    };
    unsafe {
        controller.SetBounds(bounds)?;
        SetWindowPos(
            container,
            None,
            0,
            0,
            width as i32,
            height as i32,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
        SetWindowPos(
            host,
            None,
            0,
            0,
            width as i32,
            height as i32,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

/// State owned by the webview thread.
struct WebViewState {
    host: HWND,
    webview: wry::WebView,
    /// Mirrors `BrowserSource::interaction_enabled`; while disabled, posted
    /// input events are dropped instead of forwarded.
    interaction_enabled: bool,
    /// Set while a `CapturePreview` request is in flight; additional capture
    /// commands are dropped so the engine never runs concurrent captures.
    /// Shared with the completion handler so it can be cleared on finish.
    capture_busy: Arc<AtomicBool>,
    /// Persistent sink for captured PNGs, consumed by the backend's poll loop.
    frame_tx: mpsc::Sender<Result<Vec<u8>, String>>,
}

impl WebViewState {
    /// Child window of the webview container that receives the input
    /// messages: wry's `hwnd()` is the container window; the real WebView2
    /// surface is its first child (Chrome_WidgetWin).
    fn webview_hwnd(&self) -> Option<HWND> {
        let container = WebViewExtWindows::hwnd(&self.webview);
        Some(unsafe { GetWindow(container, GW_CHILD) }.unwrap_or(container))
    }

    /// Apply one command. Returns `false` when the thread must stop.
    fn apply(&mut self, command: Command) -> bool {
        match command {
            Command::Navigate(url) => {
                let _ = self.webview.load_url(&url);
            }
            Command::Resize { width, height } => {
                let _ = resize_webview(&self.webview, self.host, width, height);
            }
            Command::SetTransparent(transparent) => {
                let _ = set_webview_transparent(&self.webview, transparent);
            }
            Command::SetInteractionEnabled(enabled) => {
                self.interaction_enabled = enabled;
            }
            Command::SetZoom(zoom) => {
                let _ = self.webview.zoom(zoom);
            }
            Command::EvaluateJavaScript(script) => {
                let _ = self.webview.evaluate_script(&script);
            }
            Command::SendInput(input) => {
                if self.interaction_enabled {
                    if let Some(hwnd) = self.webview_hwnd() {
                        let _ = forward_browser_input(hwnd, &input);
                    }
                }
            }
            Command::Capture => {
                // Never stack concurrent CapturePreview calls; the
                // completion handler clears the flag.
                if !self.capture_busy.swap(true, Ordering::SeqCst) {
                    let busy = Arc::clone(&self.capture_busy);
                    capture_preview(&self.webview, busy, self.frame_tx.clone());
                }
            }
            Command::Shutdown => return false,
        }
        true
    }
}

/// Drain the command channel in order. Returns `false` when the thread must
/// stop (shutdown requested or the backend handle is gone).
fn drain_commands(state: &mut WebViewState, cmd_rx: &mpsc::Receiver<Command>) -> bool {
    loop {
        match cmd_rx.try_recv() {
            Ok(command) => {
                if !state.apply(command) {
                    return false;
                }
            }
            Err(mpsc::TryRecvError::Empty) => return true,
            Err(mpsc::TryRecvError::Disconnected) => return false,
        }
    }
}

/// Body of the webview thread: create the host window and the webview, report
/// readiness, then pump Windows messages until shutdown.
fn run_webview_thread(
    ready_tx: mpsc::Sender<Result<isize, String>>,
    cmd_rx: mpsc::Receiver<Command>,
    frame_tx: mpsc::Sender<Result<Vec<u8>, String>>,
) {
    let host = match create_host_window(SPIKE_WIDTH, SPIKE_HEIGHT) {
        Ok(host) => host,
        Err(reason) => {
            let _ = ready_tx.send(Err(reason));
            return;
        }
    };
    let builder = wry::WebViewBuilder::new()
        .with_url("about:blank")
        .with_visible(true);
    let webview = match builder.build_as_child(&HostWindow(host)) {
        Ok(webview) => webview,
        Err(error) => {
            let _ = ready_tx.send(Err(format!("webview: {error}")));
            unsafe {
                let _ = DestroyWindow(host);
            }
            return;
        }
    };
    let _ = resize_webview(&webview, host, SPIKE_WIDTH, SPIKE_HEIGHT);
    let mut state = WebViewState {
        host,
        webview,
        interaction_enabled: true,
        capture_busy: Arc::new(AtomicBool::new(false)),
        frame_tx,
    };
    if ready_tx.send(Ok(host.0 as isize)).is_err() {
        // The caller stopped waiting; nobody can reach this webview anymore.
        finish_webview_thread(state);
        return;
    }
    drop(ready_tx);
    let mut message = MSG::default();
    loop {
        let received = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if received.0 <= 0 {
            break;
        }
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        if !drain_commands(&mut state, &cmd_rx) {
            break;
        }
    }
    finish_webview_thread(state);
}

/// Tear down the webview before its parent window; the webview is `!Send` and
/// must be dropped on the thread that created it.
fn finish_webview_thread(state: WebViewState) {
    let host = state.host;
    drop(state);
    unsafe {
        let _ = DestroyWindow(host);
    }
}

/// Handle handed to the GUI thread after [`WryBrowserBackend::spawn`].
/// Implements the core [`BrowserSourceBackend`] contract on top of the
/// webview thread.
#[derive(Debug)]
pub struct WryBrowserBackend {
    /// Host-window HWND as an integer because `HWND` is not `Send`; the
    /// wake-up message is posted here.
    host: isize,
    commands: mpsc::Sender<Command>,
    width: u32,
    height: u32,
    sequence: u64,
    /// PNG frames come back over this channel; the GUI poll loop only ever
    /// does `try_recv`, so it never blocks on a slow webview thread.
    frame_rx: mpsc::Receiver<Result<Vec<u8>, String>>,
}

impl WryBrowserBackend {
    /// Spawn the webview thread, which creates its own Win32 host window and
    /// the WebView2 viewport. Waits until the thread reports ready (or
    /// [`READY_TIMEOUT`] elapses); every startup failure has its own error
    /// variant.
    pub fn spawn() -> Result<Self, BrowserSourceError> {
        let (command_tx, command_rx) = mpsc::channel::<Command>();
        let (frame_tx, frame_rx) = mpsc::channel::<Result<Vec<u8>, String>>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();
        std::thread::Builder::new()
            .name("rivulet-browser".to_owned())
            .spawn(move || run_webview_thread(ready_tx, command_rx, frame_tx))
            .map_err(|error| BrowserSourceError::BackendUnavailable(format!("thread: {error}")))?;
        let host = wait_ready(&ready_rx, READY_TIMEOUT)?;
        Ok(Self {
            host,
            commands: command_tx,
            width: SPIKE_WIDTH,
            height: SPIKE_HEIGHT,
            sequence: 0,
            frame_rx,
        })
    }

    fn send(&self, command: Command) -> Result<(), BrowserSourceError> {
        self.commands
            .send(command)
            .map_err(|_| BrowserSourceError::BackendExited)?;
        // Wake the message pump so the thread drains the channel at once.
        unsafe {
            PostMessageW(
                Some(HWND(self.host as *mut c_void)),
                WM_APP_WAKE,
                WPARAM(0),
                LPARAM(0),
            )
        }
        .map_err(|_| BrowserSourceError::BackendExited)
    }

    /// Capture the current WebView2 pixels via `CapturePreview` (PNG) and
    /// decode back to RGBA for the core [`BrowserFrame`]. The capture is
    /// requested asynchronous; PNGs arrive on `frame_rx` and are consumed
    /// with `try_recv`, so this never blocks the GUI thread. Returns `None`
    /// when no frame is ready yet (the poll loop retries later); a capture
    /// that fails while the page is still loading is also "not yet".
    fn capture_frame(&mut self) -> Result<Option<BrowserFrame>, BrowserSourceError> {
        self.send(Command::Capture)?;
        let png = match self.frame_rx.try_recv() {
            Ok(Ok(png)) => png,
            Ok(Err(_)) | Err(mpsc::TryRecvError::Empty) => return Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err(BrowserSourceError::BackendExited);
            }
        };
        // Decode back to RGBA. The dimensions are authoritative from the PNG,
        // so we do not claim a client-rect size that might disagree.
        let image = image::load_from_memory(&png)
            .map_err(|error| BrowserSourceError::FrameDecode(error.to_string()))?
            .to_rgba8();
        let width = image.width();
        let height = image.height();
        self.sequence += 1;
        Ok(Some(BrowserFrame::new(
            width,
            height,
            image.into_raw(),
            self.sequence,
        )?))
    }
}

impl Drop for WryBrowserBackend {
    fn drop(&mut self) {
        let _ = self.send(Command::Shutdown);
    }
}

/// Wait for the webview thread's first report and translate it into the
/// matching error: a reported failure is
/// [`BrowserSourceError::BackendUnavailable`], a closed channel means the
/// thread died before ready ([`BrowserSourceError::BackendExited`]), and
/// silence until `timeout` is [`BrowserSourceError::BackendTimeout`].
fn wait_ready(
    ready_rx: &mpsc::Receiver<Result<isize, String>>,
    timeout: Duration,
) -> Result<isize, BrowserSourceError> {
    match ready_rx.recv_timeout(timeout) {
        Ok(Ok(host)) => Ok(host),
        Ok(Err(reason)) => Err(BrowserSourceError::BackendUnavailable(reason)),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(BrowserSourceError::BackendTimeout),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(BrowserSourceError::BackendExited),
    }
}

impl BrowserSourceBackend for WryBrowserBackend {
    type Error = BrowserSourceError;

    fn navigate(&mut self, url: &str) -> Result<(), Self::Error> {
        BrowserSource::validate_url(url)?;
        self.send(Command::Navigate(url.to_owned()))
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), Self::Error> {
        if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
            return Err(BrowserSourceError::InvalidDimensions { width, height });
        }
        self.width = width;
        self.height = height;
        self.send(Command::Resize { width, height })
    }

    fn set_transparent(&mut self, transparent: bool) -> Result<(), Self::Error> {
        self.send(Command::SetTransparent(transparent))
    }

    fn set_interaction_enabled(&mut self, enabled: bool) -> Result<(), Self::Error> {
        self.send(Command::SetInteractionEnabled(enabled))
    }

    fn set_zoom_level(&mut self, zoom_level: f64) -> Result<(), Self::Error> {
        if !zoom_level.is_finite() || !(0.25..=5.0).contains(&zoom_level) {
            return Err(BrowserSourceError::InvalidZoom(zoom_level as f32));
        }
        self.send(Command::SetZoom(zoom_level))
    }

    fn evaluate_javascript(&mut self, script: &str) -> Result<(), Self::Error> {
        self.send(Command::EvaluateJavaScript(script.to_owned()))
    }

    fn send_input(&mut self, input: BrowserInput) -> Result<(), Self::Error> {
        self.send(Command::SendInput(input))
    }

    fn poll_frame(&mut self) -> Result<Option<BrowserFrame>, Self::Error> {
        self.capture_frame()
    }
}

/// Run `ICoreWebView2::CapturePreview` on the webview thread and forward the
/// resulting PNG bytes over `tx`.
///
/// The completion handler runs on the same UI thread the webview was created
/// on, so this must be called from inside the event-loop thread (see
/// [`Command::Capture`]).
fn capture_preview(
    webview: &wry::WebView,
    busy: Arc<AtomicBool>,
    tx: mpsc::Sender<Result<Vec<u8>, String>>,
) {
    let core: ICoreWebView2 = wry::WebViewExtWindows::webview(webview);
    let stream = match unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) } {
        Ok(stream) => stream,
        Err(e) => {
            busy.store(false, Ordering::SeqCst);
            let _ = tx.send(Err(e.to_string()));
            return;
        }
    };
    let stream_for_result = stream.clone();
    let tx_for_handler = tx.clone();
    let busy_for_handler = Arc::clone(&busy);
    // Webview writes the PNG into `stream`, then invokes the handler.
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
        busy_for_handler.store(false, Ordering::SeqCst);
        match result {
            Ok(()) => {
                let png = read_istream(&stream_for_result).map_err(|e| e.to_string());
                let _ = tx_for_handler.send(png);
            }
            Err(e) => {
                let _ = tx_for_handler.send(Err(e.to_string()));
            }
        }
        Ok(())
    }));
    if let Err(e) = unsafe {
        core.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        )
    } {
        busy.store(false, Ordering::SeqCst);
        let _ = tx.send(Err(e.to_string()));
    }
}

/// Read the whole content of a COM `IStream` into a buffer. Works for the
/// HGLOBAL-backed stream `CreateStreamOnHGlobal` gives us.
fn read_istream(stream: &IStream) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let mut statstg = windows::Win32::System::Com::STATSTG::default();
        stream.Stat(&mut statstg, windows::Win32::System::Com::STATFLAG_NONAME)?;
        let size = statstg.cbSize as usize;
        if size == 0 {
            return Ok(Vec::new());
        }
        // WebView2 wrote the PNG without resetting the stream position; seek
        // back to the start before reading so we capture all bytes.
        stream.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None)?;
        let mut buffer = vec![0u8; size];
        let hresult = stream.Read(
            buffer.as_mut_ptr() as *mut core::ffi::c_void,
            size as u32,
            None,
        );
        hresult.ok()?;
        Ok(buffer)
    }
}

/// Toggle WebView2 transparency at runtime via
/// `ICoreWebView2Controller2::SetDefaultBackgroundColor`. A background alpha
/// of `0` yields transparent pixels (alpha 0) in `CapturePreview` PNGs.
fn set_webview_transparent(webview: &wry::WebView, transparent: bool) -> windows::core::Result<()> {
    let color = if transparent {
        COREWEBVIEW2_COLOR {
            A: 0,
            R: 0,
            G: 0,
            B: 0,
        }
    } else {
        COREWEBVIEW2_COLOR {
            A: 255,
            R: 255,
            G: 255,
            B: 255,
        }
    };
    let controller: ICoreWebView2Controller = wry::WebViewExtWindows::controller(webview);
    let controller2: ICoreWebView2Controller2 = controller.cast()?;
    unsafe { controller2.SetDefaultBackgroundColor(color) }
}

// ── Windows-message input bridge ────────────────────────────────────
//
// WebView2's *windowed* hosting mode receives input as plain Windows
// messages. `forward_browser_input` translates a [`BrowserInput`] into the
// matching message(s) and posts them to the WebView2 surface, so the real
// engine handles hit-testing, focus and scroll targets.

/// Compose a `MAKELPARAM`-style client coordinate from CSS-pixel floats.
fn pack_client_coords(x: f32, y: f32) -> isize {
    let x = (x as i64).clamp(0, 0x7FFF) as u16;
    let y = (y as i64).clamp(0, 0x7FFF) as u16;
    (u32::from(y) << 16 | u32::from(x)) as i32 as isize
}

/// Post a plain mouse message with client coordinates.
fn post_mouse(hwnd: HWND, msg: u32, modifiers: usize, x: f32, y: f32) {
    let _ = unsafe {
        PostMessageW(
            Some(hwnd),
            msg,
            WPARAM(modifiers),
            LPARAM(pack_client_coords(x, y)),
        )
    };
}

/// Post a wheel message; `delta` is in 120ths of a wheel notch and travels in
/// the high word of `wParam`, per `WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL`. The
/// pointer position is taken from the centre of the surface's screen rect so
/// the event always lands on the viewport.
fn post_wheel(hwnd: HWND, msg: u32, delta: i32) {
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
    let (cx, cy) = (
        rect.left + (rect.right - rect.left) / 2,
        rect.top + (rect.bottom - rect.top) / 2,
    );
    let _ = unsafe {
        PostMessageW(
            Some(hwnd),
            msg,
            WPARAM((delta as usize & 0xFFFF) << 16),
            LPARAM(pack_client_coords(cx as f32, cy as f32)),
        )
    };
}

/// `WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL` deltas live in units of `WHEEL_DELTA`
/// (120 = one notch). The core scroll deltas arrive in pixels, so scale one
/// pixel to 120 shares (a pixel-per-notch mapping is the browser convention).
fn wheel_delta_from_scroll(scroll: f32) -> i32 {
    (scroll * 120.0)
        .round()
        .clamp(i32::MIN as f32, i32::MAX as f32) as i32
}

/// Map a platform-independent key name (as used by the core contract) to a
/// Windows virtual-key code. Returns `None` for keys the bridge does not
/// know; those are simply dropped.
fn key_to_vk(key: &str) -> Option<u16> {
    let upper = key.to_ascii_uppercase();
    match upper.as_str() {
        "ENTER" | "RETURN" => Some(0x0D),
        "TAB" => Some(0x09),
        "ESCAPE" | "ESC" => Some(0x1B),
        "SPACE" => Some(0x20),
        "BACKSPACE" => Some(0x08),
        "DELETE" | "DEL" => Some(0x2E),
        "INSERT" => Some(0x2D),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" => Some(0x21),
        "PAGEDOWN" => Some(0x22),
        "ARROWUP" | "UP" => Some(0x26),
        "ARROWDOWN" | "DOWN" => Some(0x28),
        "ARROWLEFT" | "LEFT" => Some(0x25),
        "ARROWRIGHT" | "RIGHT" => Some(0x27),
        "SHIFT" => Some(0x10),
        "CONTROL" | "CTRL" => Some(0x11),
        "ALT" => Some(0x12),
        _ => {
            if let Some(ascii) = single_vk_ascii(&upper) {
                return Some(ascii);
            }
            if let Some(num) = upper.strip_prefix('F').and_then(|s| s.parse::<u8>().ok()) {
                if (1..=24).contains(&num) {
                    return Some(0x70 + num as u16 - 1);
                }
            }
            None
        }
    }
}

/// Single letters/digits map to their ASCII virtual-key code.
fn single_vk_ascii(upper: &str) -> Option<u16> {
    let b = upper.as_bytes();
    if b.len() != 1 {
        return None;
    }
    let byte = b[0];
    match byte {
        b'A'..=b'Z' => Some(byte as u16),
        b'0'..=b'9' => Some(byte as u16),
        _ => None,
    }
}

/// Forward a [`BrowserInput`] to a WebView2 surface by posting the matching
/// Windows messages.
fn forward_browser_input(hwnd: HWND, input: &BrowserInput) -> Result<(), BrowserSourceError> {
    match input {
        BrowserInput::MouseMove { x, y } => {
            post_mouse(hwnd, WM_MOUSEMOVE, 0, *x, *y);
        }
        BrowserInput::MouseButton {
            x,
            y,
            button,
            pressed,
        } => {
            post_mouse(hwnd, WM_MOUSEMOVE, 0, *x, *y);
            let msg = match (button, pressed) {
                (BrowserMouseButton::Left, true) => WM_LBUTTONDOWN,
                (BrowserMouseButton::Left, false) => WM_LBUTTONUP,
                (BrowserMouseButton::Right, true) => WM_RBUTTONDOWN,
                (BrowserMouseButton::Right, false) => WM_RBUTTONUP,
                (BrowserMouseButton::Middle, true) => WM_MBUTTONDOWN,
                (BrowserMouseButton::Middle, false) => WM_MBUTTONUP,
            };
            post_mouse(hwnd, msg, 0, *x, *y);
        }
        BrowserInput::Scroll { x, y } => {
            let dx = wheel_delta_from_scroll(*x);
            let dy = wheel_delta_from_scroll(*y);
            if dy != 0 {
                post_wheel(hwnd, WM_MOUSEWHEEL, dy);
            }
            if dx != 0 {
                post_wheel(hwnd, WM_MOUSEHWHEEL, dx);
            }
        }
        BrowserInput::Key { key, pressed } => {
            let Some(vk) = key_to_vk(key) else {
                return Ok(());
            };
            let wparam = WPARAM(vk as usize);
            let lparam = if *pressed {
                LPARAM(1)
            } else {
                // Bit 31 set marks a key-up transition.
                LPARAM(0xC000_0001usize as isize)
            };
            let _ = unsafe { PostMessageW(Some(hwnd), WM_KEYDOWN, wparam, lparam) };
            if *pressed {
                if let Some(ch) = key_to_char(key) {
                    let _ = unsafe {
                        PostMessageW(Some(hwnd), WM_CHAR, WPARAM(ch as usize), LPARAM(1))
                    };
                }
            } else {
                let _ = unsafe { PostMessageW(Some(hwnd), WM_KEYUP, wparam, lparam) };
            }
        }
    }
    Ok(())
}

/// A printable character for `WM_CHAR`, if the key name is a single glyph.
fn key_to_char(key: &str) -> Option<u16> {
    let upper = key.to_ascii_uppercase();
    let b = upper.as_bytes();
    match b {
        [b'A'..=b'Z'] | [b'0'..=b'9'] => Some(upper.chars().next()? as u16),
        _ => None,
    }
}

#[cfg(test)]
mod input_bridge_tests {
    use super::*;

    #[test]
    fn key_names_map_to_virtual_key_codes() {
        assert_eq!(key_to_vk("Enter"), Some(0x0D));
        assert_eq!(key_to_vk("tab"), Some(0x09));
        assert_eq!(key_to_vk("Esc"), Some(0x1B));
        assert_eq!(key_to_vk("Space"), Some(0x20));
        assert_eq!(key_to_vk("Backspace"), Some(0x08));
        assert_eq!(key_to_vk("ArrowUp"), Some(0x26));
        assert_eq!(key_to_vk("ArrowDown"), Some(0x28));
        assert_eq!(key_to_vk("ArrowLeft"), Some(0x25));
        assert_eq!(key_to_vk("ArrowRight"), Some(0x27));
        assert_eq!(key_to_vk("Delete"), Some(0x2E));
        assert_eq!(key_to_vk("Home"), Some(0x24));
        assert_eq!(key_to_vk("End"), Some(0x23));
        assert_eq!(key_to_vk("Shift"), Some(0x10));
        assert_eq!(key_to_vk("Control"), Some(0x11));
        assert_eq!(key_to_vk("Alt"), Some(0x12));
        assert_eq!(key_to_vk("F5"), Some(0x74));
        assert_eq!(key_to_vk("f12"), Some(0x7B));
        assert_eq!(key_to_vk("a"), Some(0x41));
        assert_eq!(key_to_vk("z"), Some(0x5A));
        assert_eq!(key_to_vk("7"), Some(0x37));
        assert_eq!(key_to_vk("???unknown"), None);
        assert_eq!(key_to_vk(""), None);
    }

    #[test]
    fn printable_keys_yield_wm_char() {
        assert_eq!(key_to_char("a"), Some(0x41));
        assert_eq!(key_to_char("Enter"), None);
        assert_eq!(key_to_char("F5"), None);
    }

    #[test]
    fn client_coords_pack_into_lparam_like_makelparam() {
        // MAKELPARAM(10, 4) → low word 10, high word 4.
        assert_eq!(pack_client_coords(10.0, 4.0), (4i32 << 16 | 10) as isize);
        assert_eq!(pack_client_coords(0.0, 0.0), 0);
        // Negative coords clamp to 0; the low word is the x coordinate.
        require_positive_order();
        fn require_positive_order() {
            let packed = pack_client_coords(1.0, 0.0);
            assert_eq!(packed, 1);
        }
    }

    #[test]
    fn wheel_deltas_scale_to_wheel_units() {
        assert_eq!(wheel_delta_from_scroll(1.0), 120);
        assert_eq!(wheel_delta_from_scroll(-0.5), -60);
        assert_eq!(wheel_delta_from_scroll(0.25), 30);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn wait_ready_names_each_startup_failure() {
        // Creation failed: the thread reported a reason.
        let (ready_tx, ready_rx) = mpsc::channel();
        ready_tx
            .send(Err("host window: access denied".to_owned()))
            .unwrap();
        match wait_ready(&ready_rx, Duration::from_millis(50)) {
            Err(BrowserSourceError::BackendUnavailable(reason)) => {
                assert!(reason.contains("host window"), "got {reason}");
            }
            other => panic!("expected BackendUnavailable, got {other:?}"),
        }

        // The thread died before it reported ready.
        let (ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();
        drop(ready_tx);
        assert_eq!(
            wait_ready(&ready_rx, Duration::from_millis(50)),
            Err(BrowserSourceError::BackendExited)
        );

        // Nobody answered in time.
        let (_ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();
        let started = Instant::now();
        assert_eq!(
            wait_ready(&ready_rx, Duration::from_millis(50)),
            Err(BrowserSourceError::BackendTimeout)
        );
        assert!(started.elapsed() >= Duration::from_millis(40));
    }

    /// Skip the desktop tests in CI/headless runs: they need a desktop session
    /// with WebView2 Runtime. Run locally with
    /// `cargo test -p rivulet-browser -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn spike_wry_renders_offscreen_and_yields_browser_frames() {
        let mut backend = WryBrowserBackend::spawn().expect("spawn webview thread");
        let (width, height, (r, g, b)) = wait_for_pink_frame(&mut backend);
        println!("captured frame {width}x{height} centre pixel #{r:02X}{g:02X}{b:02X}");
        assert_eq!(width, SPIKE_WIDTH);
        assert_eq!(height, SPIKE_HEIGHT);
        // The page background is #ca3b7f -> red 0xca, no tint from the browser
        // chrome defaults.
        assert!((r as i32 - 0xca).abs() <= 40, "expected pink, got {r:02X}");
        assert!(g < 0x80, "expected pink, got green {g:02X}");
    }

    /// A process can hold only one winit `EventLoop`, and the GUI app (eframe)
    /// owns it on the main thread. This test recreates that condition: create
    /// a winit event loop first, then spawn the backend and take a frame. A
    /// second winit loop used to make this fail with
    /// `EventLoop can't be recreated`.
    #[test]
    #[ignore]
    fn spawns_beside_an_existing_winit_event_loop() {
        use winit::event_loop::EventLoop;
        use winit::platform::windows::EventLoopBuilderExtWindows;

        let mut builder = EventLoop::<()>::with_user_event();
        builder.with_any_thread(true);
        let existing = builder.build().expect("first winit event loop");
        let mut backend =
            WryBrowserBackend::spawn().expect("backend must not need a second winit event loop");
        let (width, height, (r, _g, _b)) = wait_for_pink_frame(&mut backend);
        assert_eq!((width, height), (SPIKE_WIDTH, SPIKE_HEIGHT));
        assert!((r as i32 - 0xca).abs() <= 40, "expected pink, got {r:02X}");
        drop(backend);
        drop(existing);
    }

    /// Two backends in one process must not collide over the host window
    /// class; each one captures its own page.
    #[test]
    #[ignore]
    fn two_backends_capture_independently() {
        let mut first = WryBrowserBackend::spawn().expect("first backend");
        let mut second = WryBrowserBackend::spawn().expect("second backend");
        let (w1, h1, (r1, _, _)) = wait_for_pink_frame(&mut first);
        let (w2, h2, (r2, _, _)) = wait_for_pink_frame(&mut second);
        assert_eq!((w1, h1), (SPIKE_WIDTH, SPIKE_HEIGHT));
        assert_eq!((w2, h2), (SPIKE_WIDTH, SPIKE_HEIGHT));
        assert!(
            (r1 as i32 - 0xca).abs() <= 40,
            "expected pink, got {r1:02X}"
        );
        assert!(
            (r2 as i32 - 0xca).abs() <= 40,
            "expected pink, got {r2:02X}"
        );
    }

    /// Serve the pink spike page, navigate there and poll until a frame with
    /// the pink centre pixel arrives (30 s deadline).
    fn wait_for_pink_frame(backend: &mut WryBrowserBackend) -> (u32, u32, (u8, u8, u8)) {
        // Deterministic, offline page with a recognisable background so we can
        // tell a real frame from the initial blank/white paint. Served over
        // plain HTTP so the core URL validation accepts it.
        let (addr, _server) =
            local_http_server(r#"<html><body style="background:#ca3b7f;margin:0"></body></html>"#);
        let url = format!("http://{addr}");
        let mut source = BrowserSource::new(&url, SPIKE_WIDTH, SPIKE_HEIGHT).expect("source");
        backend
            .navigate(&url)
            .expect("navigate to local spike page");
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            if let Some(frame) = backend.poll_frame().expect("poll") {
                source.submit_frame(frame).expect("core accepts frame");
                let frame = source.latest_frame().expect("latest frame");
                // Look for the pink background colour in the middle rows.
                let cy = (frame.height / 2) as usize;
                let row = &frame.rgba[(cy * frame.width as usize) * 4..];
                let centre = &row[(frame.width as usize / 2) * 4..];
                if centre[0] > 0x90 && centre[1] < 0x80 && centre[2] > 0x20 {
                    return (frame.width, frame.height, (centre[0], centre[1], centre[2]));
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("got no pink frame within 30s");
    }

    /// Minimal single-request HTTP server that serves `html` once and then
    /// parks the listener (no threads beyond the caller's poll loop).
    /// Returns the bound `addr` and the (detached) server thread.
    fn local_http_server(
        html: &'static str,
    ) -> (std::net::SocketAddr, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("local addr");
        let handle = std::thread::spawn(move || {
            // Serve a handful of requests (page + potential subresources) and
            // then park; WebView2 may open more than one connection.
            for mut stream in listener.incoming().take(8).flatten() {
                // Drain the request line/headers so the browser's request
                // is fully buffered before we answer and close. Otherwise
                // the client may race our `Connection: close`.
                let _ = {
                    use std::io::{BufRead, BufReader};
                    let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                    let mut line = String::new();
                    let mut result = Ok(());
                    while line != "\r\n" {
                        line.clear();
                        match reader.read_line(&mut line) {
                            Ok(0) => break,
                            Ok(_) => {}
                            Err(e) => {
                                result = Err(e);
                                break;
                            }
                        }
                    }
                    result
                };
                let request = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(),
                    html
                );
                let _ = std::io::Write::write_all(&mut stream, request.as_bytes());
            }
        });
        (addr, handle)
    }
}
