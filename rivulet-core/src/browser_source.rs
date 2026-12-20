use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;

/// Default browser-source viewport width.
pub const DEFAULT_BROWSER_WIDTH: u32 = 1280;
/// Default browser-source viewport height.
pub const DEFAULT_BROWSER_HEIGHT: u32 = 720;
/// Default browser-source refresh rate.
pub const DEFAULT_BROWSER_FPS: u32 = 30;
/// Maximum number of input events retained until a renderer consumes them.
pub const MAX_PENDING_INPUT_EVENTS: usize = 256;

/// Errors returned while configuring a browser source or accepting a frame.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserSourceError {
    /// The URL uses an unsupported or malformed scheme.
    InvalidUrl(String),
    /// The viewport dimensions or frame buffer size is invalid.
    InvalidDimensions {
        /// Viewport width in pixels that was rejected.
        width: u32,
        /// Viewport height in pixels that was rejected.
        height: u32,
    },
    /// The zoom value is outside the supported range.
    InvalidZoom(f32),
    /// The frame does not contain exactly one RGBA pixel per viewport pixel.
    InvalidFrameBuffer {
        /// Bytes required for one RGBA pixel per viewport pixel.
        expected: usize,
        /// Bytes actually supplied by the backend.
        actual: usize,
    },
    /// The native backend could not create its host window or webview.
    BackendUnavailable(String),
    /// The native backend ended before it could answer a command.
    BackendExited,
    /// The native backend did not become ready in time.
    BackendTimeout,
    /// A frame from the native backend could not be decoded.
    FrameDecode(String),
}

impl fmt::Display for BrowserSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(url) => write!(f, "invalid browser URL: {url}"),
            Self::InvalidDimensions { width, height } => {
                write!(f, "invalid browser viewport dimensions: {width}x{height}")
            }
            Self::InvalidZoom(zoom) => write!(f, "invalid browser zoom level: {zoom}"),
            Self::InvalidFrameBuffer { expected, actual } => write!(
                f,
                "invalid browser frame buffer size: expected {expected} bytes, got {actual}"
            ),
            Self::BackendUnavailable(reason) => {
                write!(f, "browser backend could not start: {reason}")
            }
            Self::BackendExited => write!(f, "browser backend stopped"),
            Self::BackendTimeout => write!(f, "browser backend did not become ready in time"),
            Self::FrameDecode(reason) => {
                write!(f, "browser frame could not be decoded: {reason}")
            }
        }
    }
}

impl std::error::Error for BrowserSourceError {}

/// Input delivered to an interactive browser source.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserInput {
    /// Pointer movement in CSS pixels relative to the browser viewport.
    MouseMove {
        /// Horizontal position in CSS pixels from the viewport's left edge.
        x: f32,
        /// Vertical position in CSS pixels from the viewport's top edge.
        y: f32,
    },
    /// Pointer button press/release in CSS pixels relative to the viewport.
    MouseButton {
        /// Horizontal position in CSS pixels from the viewport's left edge.
        x: f32,
        /// Vertical position in CSS pixels from the viewport's top edge.
        y: f32,
        /// Which button changed state.
        button: BrowserMouseButton,
        /// `true` for a press, `false` for a release.
        pressed: bool,
    },
    /// Wheel delta in CSS pixels (positive values scroll up/right).
    Scroll {
        /// Horizontal wheel delta in CSS pixels; positive scrolls right.
        x: f32,
        /// Vertical wheel delta in CSS pixels; positive scrolls up.
        y: f32,
    },
    /// Keyboard key press/release using the platform-independent key name.
    Key {
        /// Platform-independent key name (e.g. `Enter`, `a`, `ArrowLeft`).
        key: String,
        /// `true` for a key-down, `false` for a key-up.
        pressed: bool,
    },
}

/// Mouse buttons understood by the browser input bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserMouseButton {
    /// Primary button.
    Left,
    /// Middle button, usually a wheel click.
    Middle,
    /// Secondary button, usually the context menu.
    Right,
}

/// One RGBA frame produced by a browser renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserFrame {
    /// Frame width in pixels; must match the source viewport.
    pub width: u32,
    /// Frame height in pixels; must match the source viewport.
    pub height: u32,
    /// Packed RGBA pixels, four bytes per pixel, row-major.
    pub rgba: Vec<u8>,
    /// Monotonic renderer frame number, if supplied by the backend.
    pub sequence: u64,
}

impl BrowserFrame {
    /// Construct a frame and validate that its buffer has RGBA layout.
    pub fn new(
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        sequence: u64,
    ) -> Result<Self, BrowserSourceError> {
        let expected = expected_rgba_len(width, height)?;
        if rgba.len() != expected {
            return Err(BrowserSourceError::InvalidFrameBuffer {
                expected,
                actual: rgba.len(),
            });
        }
        Ok(Self {
            width,
            height,
            rgba,
            sequence,
        })
    }
}

/// Configuration and host-side state for an interactive browser source.
///
/// The actual platform webview is deliberately kept behind the
/// [`BrowserSourceBackend`] trait. This keeps the scene model serializable and
/// makes WebView2, WebKitGTK, and WKWebView adapters interchangeable without
/// coupling the core crate to a native window/event-loop implementation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BrowserSource {
    /// URL currently loaded by the source. Only http(s) and local file URLs
    /// are accepted; javascript/data URLs are intentionally rejected.
    pub url: String,
    /// Browser viewport width in CSS pixels.
    pub width: u32,
    /// Browser viewport height in CSS pixels.
    pub height: u32,
    /// Target render rate requested from the platform backend.
    pub fps: u32,
    /// Whether pointer and keyboard events are forwarded to the webview.
    pub interaction_enabled: bool,
    /// Whether the browser surface preserves its alpha channel.
    pub transparent: bool,
    /// Browser zoom factor, from 25% to 500%.
    pub zoom_level: f64,
    /// Optional CSS injected after navigation.
    pub custom_css: Option<String>,
    #[serde(skip)]
    pending_input: VecDeque<BrowserInput>,
    // Shared so cloning a source (the capture worker's scene snapshot, a
    // scene-item paste) never copies the megabyte frame buffer.
    #[serde(skip)]
    latest_frame: Option<Arc<BrowserFrame>>,
}

impl Default for BrowserSource {
    fn default() -> Self {
        Self {
            url: "https://example.com".to_owned(),
            width: DEFAULT_BROWSER_WIDTH,
            height: DEFAULT_BROWSER_HEIGHT,
            fps: DEFAULT_BROWSER_FPS,
            interaction_enabled: true,
            transparent: false,
            zoom_level: 1.0,
            custom_css: None,
            pending_input: VecDeque::new(),
            latest_frame: None,
        }
    }
}

impl BrowserSource {
    /// Create a browser source after validating its initial URL and viewport.
    pub fn new(
        url: impl Into<String>,
        width: u32,
        height: u32,
    ) -> Result<Self, BrowserSourceError> {
        let mut source = Self {
            width,
            height,
            ..Self::default()
        };
        source.set_viewport(width, height)?;
        source.navigate(url)?;
        Ok(source)
    }

    /// Validate a URL without changing a source.
    pub fn validate_url(url: &str) -> Result<(), BrowserSourceError> {
        let Some((scheme, rest)) = url.split_once("://") else {
            return Err(BrowserSourceError::InvalidUrl(url.to_owned()));
        };
        let scheme = scheme.to_ascii_lowercase();
        if url.trim() != url || url.chars().any(char::is_whitespace) {
            return Err(BrowserSourceError::InvalidUrl(url.to_owned()));
        }
        match scheme.as_str() {
            "http" | "https" if !rest.is_empty() && !rest.starts_with('/') => Ok(()),
            "file" if !rest.is_empty() => Ok(()),
            _ => Err(BrowserSourceError::InvalidUrl(url.to_owned())),
        }
    }

    /// Navigate to a new URL. The platform backend should observe the updated
    /// value on its next synchronization pass.
    pub fn navigate(&mut self, url: impl Into<String>) -> Result<(), BrowserSourceError> {
        let url = url.into();
        Self::validate_url(&url)?;
        self.url = url;
        self.latest_frame = None;
        Ok(())
    }

    /// Set the webview viewport in CSS pixels.
    pub fn set_viewport(&mut self, width: u32, height: u32) -> Result<(), BrowserSourceError> {
        if !valid_dimensions(width, height) {
            return Err(BrowserSourceError::InvalidDimensions { width, height });
        }
        self.width = width;
        self.height = height;
        self.latest_frame = None;
        Ok(())
    }

    /// Set the target render rate. Zero is rejected because a browser source
    /// must produce at least one frame when visible.
    pub fn set_fps(&mut self, fps: u32) -> Result<(), BrowserSourceError> {
        if fps == 0 || fps > 240 {
            return Err(BrowserSourceError::InvalidDimensions {
                width: self.width,
                height: self.height,
            });
        }
        self.fps = fps;
        Ok(())
    }

    /// Set the zoom factor. Values are limited to the range supported by all
    /// three native webview families.
    pub fn set_zoom_level(&mut self, zoom_level: f64) -> Result<(), BrowserSourceError> {
        if !zoom_level.is_finite() || !(0.25..=5.0).contains(&zoom_level) {
            return Err(BrowserSourceError::InvalidZoom(zoom_level as f32));
        }
        self.zoom_level = zoom_level;
        Ok(())
    }

    /// Queue an input event for the platform backend. Returns `false` when
    /// interaction is disabled; otherwise the oldest event is evicted if the
    /// bounded queue is full.
    pub fn enqueue_input(&mut self, input: BrowserInput) -> bool {
        if !self.interaction_enabled {
            return false;
        }
        if self.pending_input.len() == MAX_PENDING_INPUT_EVENTS {
            self.pending_input.pop_front();
        }
        self.pending_input.push_back(input);
        true
    }

    /// Drain all queued interaction events for a webview backend.
    pub fn take_input_events(&mut self) -> Vec<BrowserInput> {
        self.pending_input.drain(..).collect()
    }

    /// Number of input events waiting for a backend.
    pub fn pending_input_count(&self) -> usize {
        self.pending_input.len()
    }

    /// Accept a rendered RGBA frame from a platform backend.
    pub fn submit_frame(&mut self, frame: BrowserFrame) -> Result<(), BrowserSourceError> {
        if frame.width != self.width || frame.height != self.height {
            return Err(BrowserSourceError::InvalidDimensions {
                width: frame.width,
                height: frame.height,
            });
        }
        // BrowserFrame already validates its own buffer; retaining this check
        // makes the invariant explicit if the type gains more constructors.
        let expected = expected_rgba_len(frame.width, frame.height)?;
        if frame.rgba.len() != expected {
            return Err(BrowserSourceError::InvalidFrameBuffer {
                expected,
                actual: frame.rgba.len(),
            });
        }
        self.latest_frame = Some(Arc::new(frame));
        Ok(())
    }

    /// Borrow the most recently rendered frame, if a backend has produced one.
    pub fn latest_frame(&self) -> Option<&BrowserFrame> {
        self.latest_frame.as_deref()
    }

    /// Remove the cached frame, for example after the webview is closed.
    pub fn clear_frame(&mut self) {
        self.latest_frame = None;
    }

    /// A concise status string suitable for a scene/source list.
    pub fn summary(&self) -> String {
        format!(
            "Browser · {} · {}x{} @ {} FPS",
            self.url, self.width, self.height, self.fps
        )
    }
}

/// Platform adapter contract for WebView2, WebKitGTK, or WKWebView.
///
/// Adapters own the native webview and event loop. They synchronize the
/// serializable [`BrowserSource`] configuration, consume input events, and
/// return RGBA frames that can be uploaded to a GPU texture by the GUI.
pub trait BrowserSourceBackend {
    /// Error type the adapter reports for navigation, input and frame failures.
    type Error;

    /// Load `url` in the webview; URLs rejected by [`BrowserSource::validate_url`] never reach it.
    fn navigate(&mut self, url: &str) -> Result<(), Self::Error>;
    /// Resize the webview viewport to `width` x `height` CSS pixels.
    fn resize(&mut self, width: u32, height: u32) -> Result<(), Self::Error>;
    /// Turn the surface's alpha channel on or off.
    fn set_transparent(&mut self, transparent: bool) -> Result<(), Self::Error>;
    /// Allow or block forwarding of pointer and keyboard input.
    fn set_interaction_enabled(&mut self, enabled: bool) -> Result<(), Self::Error>;
    /// Set the browser zoom factor, `0.25..=5.0`.
    fn set_zoom_level(&mut self, zoom_level: f64) -> Result<(), Self::Error>;
    /// Run `script` in the page's main world.
    fn evaluate_javascript(&mut self, script: &str) -> Result<(), Self::Error>;
    /// Deliver one input event to the webview.
    fn send_input(&mut self, input: BrowserInput) -> Result<(), Self::Error>;
    /// The next rendered frame if the backend has one, otherwise `None` for "no new frame since the last poll".
    fn poll_frame(&mut self) -> Result<Option<BrowserFrame>, Self::Error>;
}

/// Deterministic, offscreen-safe reference implementation of the
/// [`BrowserSourceBackend`] contract.
///
/// Unlike a real WebView2/WebKitGTK/WKWebView adapter, this backend never
/// touches a native window or event loop, so it runs everywhere (including
/// headless CI) and produces reproducible RGBA frames. Its raster relies only
/// on the configured URL and viewport, which makes it ideal for:
///
/// - exercising the full GUI ↔ backend wiring without platform webview code,
/// - golden-testing the scene snapshot pipeline, and
/// - serving as a behavioural template for the native `wry` adapter.
///
/// Frames carry a monotonic sequence number (see [`BrowserFrame::sequence`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticBrowserBackend {
    url: String,
    width: u32,
    height: u32,
    transparent: bool,
    interaction_enabled: bool,
    zoom_level: f64,
    sequence: u64,
    last_js: Option<String>,
    last_input: Option<BrowserInput>,
    repaint: bool,
}

impl Default for SyntheticBrowserBackend {
    fn default() -> Self {
        Self {
            url: String::new(),
            width: 1280,
            height: 720,
            transparent: false,
            interaction_enabled: true,
            zoom_level: 1.0,
            sequence: 0,
            last_js: None,
            last_input: None,
            repaint: true,
        }
    }
}

impl SyntheticBrowserBackend {
    /// Latest JavaScript snippet passed to [`BrowserSourceBackend::evaluate_javascript`], if any.
    pub fn last_evaluated_javascript(&self) -> Option<&str> {
        self.last_js.as_deref()
    }

    /// Latest input event forwarded by [`BrowserSourceBackend::send_input`], if any.
    pub fn last_input(&self) -> Option<&BrowserInput> {
        self.last_input.as_ref()
    }

    /// Number of frames emitted since the backend was created.
    pub fn frame_count(&self) -> u64 {
        self.sequence
    }

    fn emit_frame(&mut self) -> Result<Option<BrowserFrame>, BrowserSourceError> {
        self.sequence += 1;
        let pixel_count = (self.width as usize) * (self.height as usize);
        let mut rgba = vec![0u8; pixel_count * 4];
        // Deterministic colour derived from the URL + viewport + sequence so
        // the frame is reproducible but visibly distinct between navigations.
        let (r, g, b) = stable_contents_color(&self.url, &(self.width, self.height), self.sequence);
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[r, g, b, 255]);
        }
        BrowserFrame::new(self.width, self.height, rgba, self.sequence).map(Some)
    }
}

impl BrowserSourceBackend for SyntheticBrowserBackend {
    type Error = BrowserSourceError;

    fn navigate(&mut self, url: &str) -> Result<(), Self::Error> {
        BrowserSource::validate_url(url)?;
        self.url = url.to_owned();
        self.sequence = 0;
        self.repaint = true;
        Ok(())
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), Self::Error> {
        if !valid_dimensions(width, height) {
            return Err(BrowserSourceError::InvalidDimensions { width, height });
        }
        self.width = width;
        self.height = height;
        self.repaint = true;
        Ok(())
    }

    fn set_transparent(&mut self, transparent: bool) -> Result<(), Self::Error> {
        self.transparent = transparent;
        self.repaint = true;
        Ok(())
    }

    fn set_interaction_enabled(&mut self, enabled: bool) -> Result<(), Self::Error> {
        self.interaction_enabled = enabled;
        Ok(())
    }

    fn set_zoom_level(&mut self, zoom_level: f64) -> Result<(), Self::Error> {
        if !zoom_level.is_finite() || !(0.25..=5.0).contains(&zoom_level) {
            return Err(BrowserSourceError::InvalidZoom(zoom_level as f32));
        }
        self.zoom_level = zoom_level;
        Ok(())
    }

    fn evaluate_javascript(&mut self, script: &str) -> Result<(), Self::Error> {
        self.last_js = Some(script.to_owned());
        self.repaint = true;
        Ok(())
    }

    fn send_input(&mut self, input: BrowserInput) -> Result<(), Self::Error> {
        if !self.interaction_enabled {
            return Ok(());
        }
        self.last_input = Some(input);
        self.repaint = true;
        Ok(())
    }

    fn poll_frame(&mut self) -> Result<Option<BrowserFrame>, Self::Error> {
        if !self.repaint {
            return Ok(None);
        }
        self.repaint = false;
        self.emit_frame()
    }
}

/// Derive a stable 24-bit colour from source identity + viewport + frame.
fn stable_contents_color(url: &str, viewport: &(u32, u32), sequence: u64) -> (u8, u8, u8) {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in url.bytes().chain(sequence.to_le_bytes()) {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    // Fold the viewport in so different resolutions don't alias.
    hash ^= (viewport.0 as u64) << 20;
    hash ^= (viewport.1 as u64) << 40;
    (
        (hash & 0xff) as u8,
        ((hash >> 8) & 0xff) as u8,
        ((hash >> 16) & 0xff) as u8,
    )
}

/// One-off convenience: drive a [`BrowserSourceBackend`] through the same
/// configuration steps the GUI applies when it starts a browser source.
///
/// Returns the sequence number of the first frame, or `None` when the backend
/// produced no frame (e.g. it still needs a native surface / event loop tick).
pub fn prime_browser_backend(
    backend: &mut dyn BrowserSourceBackend<Error = BrowserSourceError>,
    config: &BrowserSource,
) -> Result<Option<u64>, BrowserSourceError> {
    backend.navigate(&config.url)?;
    backend.resize(config.width, config.height)?;
    backend.set_transparent(config.transparent)?;
    backend.set_interaction_enabled(config.interaction_enabled)?;
    backend.set_zoom_level(config.zoom_level)?;
    Ok(backend.poll_frame()?.map(|frame| frame.sequence))
}

/// Which [`BrowserSource`] knobs a backend already has applied.
///
/// Tracked by the GUI so only *changed* settings are sent to the backend on
/// each frame instead of re-navigating or re-resizing constantly.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BrowserAppliedState {
    /// URL last sent to the backend.
    pub url: String,
    /// Viewport last sent to the backend.
    pub width: u32,
    /// Viewport height last sent to the backend.
    pub height: u32,
    /// Transparency last sent to the backend.
    pub transparent: bool,
    /// Interaction state last sent to the backend.
    pub interaction_enabled: bool,
    /// Zoom factor last sent to the backend.
    pub zoom_level: f64,
}

impl BrowserAppliedState {
    /// Track the settings of `source`.
    pub fn from_source(source: &BrowserSource) -> Self {
        Self {
            url: source.url.clone(),
            width: source.width,
            height: source.height,
            transparent: source.transparent,
            interaction_enabled: source.interaction_enabled,
            zoom_level: source.zoom_level,
        }
    }
}

/// Synchronize a backend with `source`, sending only the settings that
/// differ from the last applied state.
///
/// With `applied == None` (the first call for a backend) every setting is
/// applied — the incremental equivalent of [`prime_browser_backend`].
/// Returns `true` when at least one setting was forwarded, so callers can
/// tell "already in sync" from "just changed".
pub fn sync_browser_backend(
    backend: &mut dyn BrowserSourceBackend<Error = BrowserSourceError>,
    source: &BrowserSource,
    applied: &mut Option<BrowserAppliedState>,
) -> Result<bool, BrowserSourceError> {
    let previous = applied.take();
    let mut changed = false;
    let initial = previous.is_none();
    if let Some(previous) = &previous {
        if previous.url != source.url {
            backend.navigate(&source.url)?;
            changed = true;
        }
        if previous.width != source.width || previous.height != source.height {
            backend.resize(source.width, source.height)?;
            changed = true;
        }
        if previous.transparent != source.transparent {
            backend.set_transparent(source.transparent)?;
            changed = true;
        }
        if previous.interaction_enabled != source.interaction_enabled {
            backend.set_interaction_enabled(source.interaction_enabled)?;
            changed = true;
        }
        if previous.zoom_level != source.zoom_level {
            backend.set_zoom_level(source.zoom_level)?;
            changed = true;
        }
    } else {
        backend.navigate(&source.url)?;
        backend.resize(source.width, source.height)?;
        backend.set_transparent(source.transparent)?;
        backend.set_interaction_enabled(source.interaction_enabled)?;
        backend.set_zoom_level(source.zoom_level)?;
        changed = true;
    }
    *applied = Some(BrowserAppliedState::from_source(source));
    // An initial apply also must clear a stale frame on `source`, which the
    // core setters already do; report it as a change so a poll happens.
    Ok(changed || initial)
}

fn valid_dimensions(width: u32, height: u32) -> bool {
    (1..=8192).contains(&width) && (1..=8192).contains(&height)
}

fn expected_rgba_len(width: u32, height: u32) -> Result<usize, BrowserSourceError> {
    if !valid_dimensions(width, height) {
        return Err(BrowserSourceError::InvalidDimensions { width, height });
    }
    (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(BrowserSourceError::InvalidDimensions { width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, height: u32, sequence: u64) -> BrowserFrame {
        BrowserFrame::new(
            width,
            height,
            vec![0; (width * height * 4) as usize],
            sequence,
        )
        .unwrap()
    }

    #[test]
    fn defaults_are_interactive_and_opaque() {
        let source = BrowserSource::default();
        assert_eq!(source.url, "https://example.com");
        assert_eq!((source.width, source.height, source.fps), (1280, 720, 30));
        assert!(source.interaction_enabled);
        assert!(!source.transparent);
        assert_eq!(source.zoom_level, 1.0);
    }

    #[test]
    fn constructor_validates_url_and_viewport() {
        let source = BrowserSource::new("https://stream.example/live", 1920, 1080).unwrap();
        assert_eq!(source.url, "https://stream.example/live");
        assert!(BrowserSource::new("javascript:alert(1)", 1280, 720).is_err());
        assert!(BrowserSource::new("https://example.com", 0, 720).is_err());
    }

    #[test]
    fn url_validation_allows_web_and_local_content() {
        assert!(BrowserSource::validate_url("http://localhost:3000").is_ok());
        assert!(BrowserSource::validate_url("https://example.com/dashboard").is_ok());
        assert!(BrowserSource::validate_url("file:///tmp/overlay.html").is_ok());
        assert!(BrowserSource::validate_url("data:text/html,hello").is_err());
        assert!(BrowserSource::validate_url("https://").is_err());
        assert!(BrowserSource::validate_url(" https://example.com").is_err());
    }

    #[test]
    fn navigate_clears_stale_frame() {
        let mut source = BrowserSource::default();
        source
            .submit_frame(frame(source.width, source.height, 1))
            .unwrap();
        assert!(source.latest_frame().is_some());
        source.navigate("https://example.org").unwrap();
        assert_eq!(source.url, "https://example.org");
        assert!(source.latest_frame().is_none());
    }

    #[test]
    fn viewport_change_clears_stale_frame() {
        let mut source = BrowserSource::default();
        source
            .submit_frame(frame(source.width, source.height, 1))
            .unwrap();
        source.set_viewport(640, 360).unwrap();
        assert_eq!((source.width, source.height), (640, 360));
        assert!(source.latest_frame().is_none());
    }

    #[test]
    fn zoom_and_fps_are_bounded() {
        let mut source = BrowserSource::default();
        source.set_zoom_level(1.5).unwrap();
        assert_eq!(source.zoom_level, 1.5);
        assert!(source.set_zoom_level(0.1).is_err());
        assert!(source.set_zoom_level(f64::NAN).is_err());
        source.set_fps(60).unwrap();
        assert_eq!(source.fps, 60);
        assert!(source.set_fps(0).is_err());
        assert!(source.set_fps(241).is_err());
    }

    #[test]
    fn input_is_ignored_when_interaction_is_disabled() {
        let mut source = BrowserSource {
            interaction_enabled: false,
            ..BrowserSource::default()
        };
        assert!(!source.enqueue_input(BrowserInput::Scroll { x: 0.0, y: 1.0 }));
        assert_eq!(source.pending_input_count(), 0);
    }

    #[test]
    fn input_queue_preserves_order_and_drains() {
        let mut source = BrowserSource::default();
        assert!(source.enqueue_input(BrowserInput::MouseMove { x: 10.0, y: 20.0 }));
        assert!(source.enqueue_input(BrowserInput::Key {
            key: "Enter".to_owned(),
            pressed: true,
        }));
        assert_eq!(source.pending_input_count(), 2);
        let events = source.take_input_events();
        assert_eq!(events.len(), 2);
        assert!(matches!(events[0], BrowserInput::MouseMove { .. }));
        assert!(matches!(events[1], BrowserInput::Key { .. }));
        assert_eq!(source.pending_input_count(), 0);
    }

    #[test]
    fn input_queue_is_bounded_by_dropping_oldest() {
        let mut source = BrowserSource::default();
        for i in 0..=MAX_PENDING_INPUT_EVENTS {
            source.enqueue_input(BrowserInput::MouseMove {
                x: i as f32,
                y: 0.0,
            });
        }
        assert_eq!(source.pending_input_count(), MAX_PENDING_INPUT_EVENTS);
        let events = source.take_input_events();
        assert_eq!(events[0], BrowserInput::MouseMove { x: 1.0, y: 0.0 });
    }

    #[test]
    fn frames_require_matching_dimensions_and_rgba_size() {
        let mut source = BrowserSource::default();
        assert!(source.submit_frame(frame(1280, 720, 7)).is_ok());
        assert_eq!(source.latest_frame().unwrap().sequence, 7);
        assert!(source.submit_frame(frame(640, 360, 8)).is_err());
        assert!(BrowserFrame::new(2, 2, vec![0; 3], 1).is_err());
    }

    #[test]
    fn transparent_and_css_settings_are_serializable() {
        let source = BrowserSource {
            transparent: true,
            custom_css: Some("body { background: transparent; }".to_owned()),
            ..BrowserSource::default()
        };
        let json = serde_json::to_string(&source).unwrap();
        let restored: BrowserSource = serde_json::from_str(&json).unwrap();
        assert!(restored.transparent);
        assert_eq!(
            restored.custom_css.as_deref(),
            Some("body { background: transparent; }")
        );
        assert_eq!(restored.pending_input_count(), 0);
        assert!(restored.latest_frame().is_none());
    }

    #[test]
    fn clones_share_the_latest_frame_buffer() {
        let mut source = BrowserSource::default();
        source.submit_frame(frame(1280, 720, 3)).unwrap();
        let copy = source.clone();
        assert!(Arc::ptr_eq(
            source.latest_frame.as_ref().expect("source frame"),
            copy.latest_frame.as_ref().expect("copy frame")
        ));
    }

    #[test]
    fn summary_contains_url_viewport_and_fps() {
        let source = BrowserSource::new("https://example.com/chat", 800, 600).unwrap();
        assert_eq!(
            source.summary(),
            "Browser · https://example.com/chat · 800x600 @ 30 FPS"
        );
    }

    // ── SyntheticBrowserBackend / BrowserSourceBackend slice ──────────

    #[test]
    fn synthetic_backend_emits_deterministic_frames() {
        let mut backend = SyntheticBrowserBackend::default();
        backend.navigate("https://example.com").unwrap();
        let first = backend.poll_frame().unwrap().expect("first frame");
        assert_eq!(first.sequence, 1);
        assert_eq!((first.width, first.height), (1280, 720));
        assert!(!first.rgba.is_empty());
        // Same URL + no repaint: idle backend returns no new frame.
        assert!(backend.poll_frame().unwrap().is_none());
    }

    #[test]
    fn synthetic_backend_frames_are_reproducible_across_instances() {
        let mut a = SyntheticBrowserBackend::default();
        let mut b = SyntheticBrowserBackend::default();
        a.navigate("https://example.com/live").unwrap();
        b.navigate("https://example.com/live").unwrap();
        a.resize(320, 180).unwrap();
        b.resize(320, 180).unwrap();
        let fa = a.poll_frame().unwrap().unwrap();
        let fb = b.poll_frame().unwrap().unwrap();
        assert_eq!(fa.rgba, fb.rgba);
        assert_eq!(fa.sequence, fb.sequence);
    }

    #[test]
    fn synthetic_backend_forwards_input_and_javascript() {
        let mut backend = SyntheticBrowserBackend::default();
        backend
            .send_input(BrowserInput::MouseMove { x: 12.0, y: 34.0 })
            .unwrap();
        assert!(matches!(
            backend.last_input(),
            Some(BrowserInput::MouseMove { x: 12.0, y: 34.0 })
        ));
        backend.evaluate_javascript("document.title").unwrap();
        assert_eq!(backend.last_evaluated_javascript(), Some("document.title"));
    }

    #[test]
    fn synthetic_backend_validates_dimensions_and_zoom() {
        let mut backend = SyntheticBrowserBackend::default();
        assert!(backend.resize(0, 720).is_err());
        assert!(backend.set_zoom_level(f64::NAN).is_err());
        assert!(backend.set_zoom_level(6.0).is_err());
    }

    #[test]
    fn prime_browser_backend_applies_config_and_returns_sequence() {
        let config = BrowserSource::new("https://example.com", 640, 360).unwrap();
        let mut backend = SyntheticBrowserBackend::default();
        let sequence = prime_browser_backend(&mut backend, &config).unwrap();
        assert_eq!(sequence, Some(1));
        assert_eq!(backend.url, "https://example.com");
        assert_eq!((backend.width, backend.height), (640, 360));
    }

    // ── BrowserAppliedState / sync_browser_backend ───────────────────

    #[test]
    fn applied_state_tracks_source_settings() {
        let source = BrowserSource::new("https://example.com/live", 800, 450).unwrap();
        let state = BrowserAppliedState::from_source(&source);
        assert_eq!(state.url, "https://example.com/live");
        assert_eq!((state.width, state.height), (800, 450));
        assert!(!state.transparent);
        assert!(state.interaction_enabled);
        assert_eq!(state.zoom_level, 1.0);
    }

    #[test]
    fn sync_applies_everything_on_first_call() {
        let mut config = BrowserSource::new("https://example.com", 640, 360).unwrap();
        config.transparent = true;
        config.zoom_level = 1.5;
        config.interaction_enabled = false;
        let mut backend = SyntheticBrowserBackend::default();
        let mut applied = None;
        let changed = sync_browser_backend(&mut backend, &config, &mut applied).unwrap();
        assert!(changed, "first sync reports a change");
        let state = applied.expect("state after first sync");
        assert_eq!(state.url, "https://example.com");
        assert_eq!((state.width, state.height), (640, 360));
        assert!(state.transparent);
        assert!(!state.interaction_enabled);
        assert_eq!(state.zoom_level, 1.5);
    }

    #[test]
    fn sync_only_sends_changed_settings() {
        let mut config = BrowserSource::new("https://example.com", 640, 360).unwrap();
        let mut backend = SyntheticBrowserBackend::default();
        let mut applied = None;
        sync_browser_backend(&mut backend, &config, &mut applied).unwrap();

        // Nothing changed: no settings forwarded.
        let changed = sync_browser_backend(&mut backend, &config, &mut applied).unwrap();
        assert!(!changed, "no-op sync reports no change");

        // URL change only: navigate happens, resize does not.
        let url = "https://example.org".to_owned();
        config.navigate(url).unwrap();
        // apply navigate via sync
        let changed_after = sync_browser_backend(&mut backend, &config, &mut applied).unwrap();
        assert!(changed_after, "url change reports a change");
        assert_eq!(backend.url, "https://example.org");
        assert_eq!((backend.width, backend.height), (640, 360));

        // Zoom change only.
        config.zoom_level = 2.0;
        let changed_after = sync_browser_backend(&mut backend, &config, &mut applied).unwrap();
        assert!(changed_after, "zoom change reports a change");
        assert_eq!(backend.zoom_level, 2.0);
    }

    #[test]
    fn sync_after_change_to_unchanged_settings_is_noop() {
        let config = BrowserSource::new("https://example.com", 640, 360).unwrap();
        let mut backend = SyntheticBrowserBackend::default();
        let mut applied = None;
        sync_browser_backend(&mut backend, &config, &mut applied).unwrap();
        let changed = sync_browser_backend(&mut backend, &config, &mut applied).unwrap();
        assert!(!changed);
    }

    #[test]
    fn backend_failures_name_their_own_cause() {
        let cases = [
            (
                BrowserSourceError::BackendUnavailable("host window: access denied".to_owned()),
                "browser backend could not start: host window: access denied",
            ),
            (BrowserSourceError::BackendExited, "browser backend stopped"),
            (
                BrowserSourceError::BackendTimeout,
                "browser backend did not become ready in time",
            ),
            (
                BrowserSourceError::FrameDecode("not a PNG".to_owned()),
                "browser frame could not be decoded: not a PNG",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
            // The backend failures used to reuse `InvalidDimensions { 320, 180 }`
            // as a catch-all; none of them may talk about a viewport.
            assert!(!error.to_string().contains("viewport"));
        }
    }
}
