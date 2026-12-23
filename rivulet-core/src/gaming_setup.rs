//! Guided Gaming scene creation (#495).
//!
//! The setup assistant walks a new streamer through three optional choices —
//! game or screen capture, webcam, and audio — and then creates a normal scene
//! named `Gaming`. This module holds the pure creation and validation logic so
//! the GUI only owns navigation and presentation:
//!
//! - [`GamingSetupPlan`] carries the selections; every part is optional because
//!   every step can be skipped.
//! - [`unique_gaming_scene_name`] never overwrites an existing `Gaming` scene;
//!   a collision gets `Gaming (2)`, `Gaming (3)`, ... instead.
//! - [`create_gaming_scene`] validates the selections before mutating anything,
//!   creates the capture source on the full 1920x1080 canvas, places a webcam
//!   source as a visible bottom-right PiP inside the canvas, and reuses or adds
//!   the selected mixer sources without starting capture or playback.
//!
//! The assistant never starts a stream, a recording or a network request.

use std::collections::HashSet;

use uuid::Uuid;

use crate::audio_source::{AudioSource, AudioSourceKind};
use crate::scene::{Scene, SceneManager};
use crate::source::{Source, SourceKind, SourceManager, Transform};

/// Scene name the assistant creates when it is free.
pub const GAMING_SCENE_NAME: &str = "Gaming";

/// Width of the scene canvas in scene pixels.
pub const GAMING_CANVAS_WIDTH: f32 = 1920.0;

/// Height of the scene canvas in scene pixels.
pub const GAMING_CANVAS_HEIGHT: f32 = 1080.0;

/// Default webcam PiP width in scene pixels.
pub const GAMING_WEBCAM_WIDTH: f32 = 480.0;

/// Default webcam PiP height in scene pixels.
pub const GAMING_WEBCAM_HEIGHT: f32 = 270.0;

/// Gap between the webcam PiP and the canvas edges, in scene pixels.
pub const GAMING_WEBCAM_MARGIN: f32 = 32.0;

/// The capture choice in step 1 of the assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamingCaptureKind {
    /// Capture a game window, using local game detection when available.
    Game,
    /// Capture a monitor or window.
    Screen,
}

impl GamingCaptureKind {
    /// The source kind this choice creates.
    pub fn source_kind(self) -> SourceKind {
        match self {
            Self::Game => SourceKind::GameCapture,
            Self::Screen => SourceKind::ScreenCapture,
        }
    }
}

/// A selected capture source for the Gaming scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamingCaptureSelection {
    /// Game capture or screen capture.
    pub kind: GamingCaptureKind,
    /// Source name shown in the scene list; empty uses the kind label.
    pub name: String,
    /// Device id from the existing picker; empty means the automatic default.
    pub device_id: String,
}

/// A selected webcam source for the Gaming scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamingWebcamSelection {
    /// Source name shown in the scene list.
    pub name: String,
    /// Camera id from the existing camera list. Must not be empty.
    pub device_id: String,
}

/// A selected audio mixer source for the Gaming scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamingAudioSelection {
    /// Source name shown in the mixer.
    pub name: String,
    /// Device id from the existing audio device list. Must not be empty.
    pub device_id: String,
}

/// Which part of the plan named a device that is not available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamingDeviceKind {
    /// The webcam step.
    Webcam,
    /// The microphone selection in the audio step.
    Microphone,
    /// The system/desktop audio selection in the audio step.
    DesktopAudio,
}

impl GamingDeviceKind {
    /// Short English name for error messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::Webcam => "webcam",
            Self::Microphone => "microphone",
            Self::DesktopAudio => "desktop audio",
        }
    }
}

/// Why a Gaming scene could not be created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GamingSetupError {
    /// A selected step names a device with no id; missing devices are never
    /// treated as selected.
    MissingDevice(GamingDeviceKind),
}

impl std::fmt::Display for GamingSetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingDevice(kind) => {
                write!(f, "the selected {} is not available", kind.label())
            }
        }
    }
}

impl std::error::Error for GamingSetupError {}

/// All choices made in the assistant. Defaults to every step skipped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GamingSetupPlan {
    /// Game or screen capture, or `None` when the step was skipped.
    pub capture: Option<GamingCaptureSelection>,
    /// Webcam, or `None` when the step was skipped.
    pub webcam: Option<GamingWebcamSelection>,
    /// Microphone mixer source, or `None` when none was selected.
    pub microphone: Option<GamingAudioSelection>,
    /// System/desktop audio mixer source, or `None` when none was selected.
    pub desktop_audio: Option<GamingAudioSelection>,
}

/// What [`create_gaming_scene`] created or reused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamingSetupOutcome {
    /// Id of the created scene.
    pub scene_id: Uuid,
    /// Final scene name (unique when `Gaming` was already taken).
    pub scene_name: String,
    /// Scene-bound source ids in creation order (capture, then webcam).
    pub source_ids: Vec<Uuid>,
    /// Mixer source ids bound by the audio step (existing or newly added).
    pub audio_source_ids: Vec<Uuid>,
}

/// The full-canvas transform used by the capture source.
pub fn gaming_capture_transform() -> Transform {
    Transform::new(0.0, 0.0, GAMING_CANVAS_WIDTH, GAMING_CANVAS_HEIGHT)
}

/// The default webcam PiP transform: bottom-right, fully inside the canvas.
pub fn gaming_webcam_pip_transform() -> Transform {
    Transform::new(
        GAMING_CANVAS_WIDTH - GAMING_WEBCAM_WIDTH - GAMING_WEBCAM_MARGIN,
        GAMING_CANVAS_HEIGHT - GAMING_WEBCAM_HEIGHT - GAMING_WEBCAM_MARGIN,
        GAMING_WEBCAM_WIDTH,
        GAMING_WEBCAM_HEIGHT,
    )
}

/// `Gaming`, or `Gaming (2)`, `Gaming (3)`, ... — the first free name.
///
/// An existing scene called `Gaming` is never overwritten or renamed.
pub fn unique_gaming_scene_name(scenes: &SceneManager) -> String {
    let taken: HashSet<&str> = scenes
        .scenes()
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    unique_name(GAMING_SCENE_NAME, &taken)
}

fn unique_name(base: &str, taken: &HashSet<&str>) -> String {
    if !taken.contains(base) {
        return base.to_owned();
    }
    let mut index = 2;
    loop {
        let candidate = format!("{base} ({index})");
        if !taken.contains(candidate.as_str()) {
            return candidate;
        }
        index += 1;
    }
}

fn validate_selection(
    name: &str,
    device_id: &str,
    kind: GamingDeviceKind,
) -> Result<(), GamingSetupError> {
    if name.trim().is_empty() || device_id.trim().is_empty() {
        return Err(GamingSetupError::MissingDevice(kind));
    }
    Ok(())
}

/// Create the Gaming scene from `plan`.
///
/// Validation runs before any collection changes, so an error leaves the
/// scenes, sources and mixer untouched. The new scene becomes active even when
/// the collection already had an active scene. Scene and source additions are
/// recorded as one scene-manager undo step; a caller that spans several
/// managers can wrap the call in `without_undo` and record its own compound
/// step.
///
/// Audio selections bind to a matching existing mixer source (same kind and
/// device id) or add a new inactive [`AudioSource`]; nothing here starts a
/// capture, playback, recording or stream.
pub fn create_gaming_scene(
    plan: &GamingSetupPlan,
    scenes: &mut SceneManager,
    sources: &mut SourceManager,
    audio_sources: &mut Vec<AudioSource>,
) -> Result<GamingSetupOutcome, GamingSetupError> {
    if let Some(webcam) = &plan.webcam {
        validate_selection(&webcam.name, &webcam.device_id, GamingDeviceKind::Webcam)?;
    }
    if let Some(mic) = &plan.microphone {
        validate_selection(&mic.name, &mic.device_id, GamingDeviceKind::Microphone)?;
    }
    if let Some(desktop) = &plan.desktop_audio {
        validate_selection(
            &desktop.name,
            &desktop.device_id,
            GamingDeviceKind::DesktopAudio,
        )?;
    }

    let scene_name = unique_gaming_scene_name(scenes);
    let scene_id = scenes.add(Scene::new(scene_name.clone()));
    // Activation is part of the same step: suspend its own history entry, so
    // one undo reverts both the scene and the activation.
    scenes.without_undo(|scenes| {
        scenes.switch_to(scene_id);
    });

    let mut source_ids = Vec::new();
    if let Some(capture) = &plan.capture {
        let capture_name = if capture.name.trim().is_empty() {
            capture.kind.source_kind().label().to_owned()
        } else {
            capture.name.trim().to_owned()
        };
        let mut source = Source::new(capture_name, capture.kind.source_kind());
        if !capture.device_id.trim().is_empty() {
            source = source.with_device_id(capture.device_id.trim());
        }
        let transform = gaming_capture_transform();
        source.transform = transform.clone();
        let id = sources.add_source(source);
        sources.bind_source(id, scene_id, Some(transform));
        source_ids.push(id);
    }
    if let Some(webcam) = &plan.webcam {
        let mut source = Source::new(webcam.name.trim().to_owned(), SourceKind::Webcam)
            .with_device_id(webcam.device_id.trim());
        let transform = gaming_webcam_pip_transform();
        source.transform = transform.clone();
        let id = sources.add_source(source);
        sources.bind_source(id, scene_id, Some(transform));
        source_ids.push(id);
    }

    let mut audio_source_ids = Vec::new();
    for (selection, audio_kind) in [
        (&plan.microphone, AudioSourceKind::InputDevice),
        (&plan.desktop_audio, AudioSourceKind::OutputDevice),
    ] {
        let Some(selection) = selection else {
            continue;
        };
        let device_id = selection.device_id.trim();
        if let Some(existing) = audio_sources
            .iter()
            .find(|source| source.kind == audio_kind && source.device_id == device_id)
        {
            audio_source_ids.push(existing.id);
            continue;
        }
        let source = match audio_kind {
            AudioSourceKind::InputDevice => {
                AudioSource::input_device(selection.name.trim(), device_id)
            }
            AudioSourceKind::OutputDevice => {
                AudioSource::output_device(selection.name.trim(), device_id)
            }
            _ => AudioSource::new(selection.name.trim(), device_id, audio_kind),
        };
        let id = source.id;
        audio_sources.push(source);
        audio_source_ids.push(id);
    }

    Ok(GamingSetupOutcome {
        scene_id,
        scene_name,
        source_ids,
        audio_source_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan_with_capture_and_webcam() -> GamingSetupPlan {
        GamingSetupPlan {
            capture: Some(GamingCaptureSelection {
                kind: GamingCaptureKind::Game,
                name: "Game Capture".to_owned(),
                device_id: "game:steam:570".to_owned(),
            }),
            webcam: Some(GamingWebcamSelection {
                name: "Webcam".to_owned(),
                device_id: "camera:/dev/video0".to_owned(),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn skipped_plan_creates_an_empty_active_gaming_scene() {
        let mut scenes = SceneManager::new();
        let mut sources = SourceManager::new();
        let mut audio = Vec::new();
        let outcome = create_gaming_scene(
            &GamingSetupPlan::default(),
            &mut scenes,
            &mut sources,
            &mut audio,
        )
        .expect("all steps skipped is valid");
        assert_eq!(outcome.scene_name, "Gaming");
        assert_eq!(scenes.active(), Some(outcome.scene_id));
        assert!(outcome.source_ids.is_empty());
        assert!(outcome.audio_source_ids.is_empty());
        assert!(sources.sources().is_empty());
        assert!(audio.is_empty());
        assert_eq!(scenes.scenes().len(), 1);
    }

    #[test]
    fn capture_and_webcam_get_full_canvas_and_bottom_right_pip() {
        let mut scenes = SceneManager::new();
        let mut sources = SourceManager::new();
        let mut audio = Vec::new();
        let outcome = create_gaming_scene(
            &plan_with_capture_and_webcam(),
            &mut scenes,
            &mut sources,
            &mut audio,
        )
        .expect("valid plan");
        assert_eq!(outcome.source_ids.len(), 2);
        let bindings = sources.scene_sources(outcome.scene_id);
        assert_eq!(bindings.len(), 2);
        let capture = sources.get_source(bindings[0].source_id).expect("capture");
        assert_eq!(capture.kind, SourceKind::GameCapture);
        assert_eq!(capture.device_id, "game:steam:570");
        let capture_transform = bindings[0]
            .transform_override
            .as_ref()
            .expect("capture transform override");
        assert_eq!(capture_transform.x, 0.0);
        assert_eq!(capture_transform.y, 0.0);
        assert_eq!(capture_transform.width, 1920.0);
        assert_eq!(capture_transform.height, 1080.0);
        let webcam = sources.get_source(bindings[1].source_id).expect("webcam");
        assert_eq!(webcam.kind, SourceKind::Webcam);
        assert_eq!(webcam.device_id, "camera:/dev/video0");
        let pip = bindings[1]
            .transform_override
            .as_ref()
            .expect("webcam transform override");
        assert_eq!(pip.width, GAMING_WEBCAM_WIDTH);
        assert_eq!(pip.height, GAMING_WEBCAM_HEIGHT);
        assert!(pip.x > 0.0 && pip.y > 0.0);
        assert!(pip.x + pip.width <= GAMING_CANVAS_WIDTH);
        assert!(pip.y + pip.height <= GAMING_CANVAS_HEIGHT);
        assert_eq!(
            pip.x + pip.width,
            GAMING_CANVAS_WIDTH - GAMING_WEBCAM_MARGIN
        );
        assert_eq!(
            pip.y + pip.height,
            GAMING_CANVAS_HEIGHT - GAMING_WEBCAM_MARGIN
        );
        assert!(bindings[1].visible);
    }

    #[test]
    fn screen_capture_is_supported_in_step_one() {
        let mut scenes = SceneManager::new();
        let mut sources = SourceManager::new();
        let mut audio = Vec::new();
        let plan = GamingSetupPlan {
            capture: Some(GamingCaptureSelection {
                kind: GamingCaptureKind::Screen,
                name: "Screen Capture".to_owned(),
                device_id: "monitor:1".to_owned(),
            }),
            ..Default::default()
        };
        let outcome = create_gaming_scene(&plan, &mut scenes, &mut sources, &mut audio)
            .expect("valid screen plan");
        let source = sources
            .get_source(outcome.source_ids[0])
            .expect("capture source");
        assert_eq!(source.kind, SourceKind::ScreenCapture);
        assert_eq!(source.device_id, "monitor:1");
    }

    #[test]
    fn an_existing_gaming_scene_is_never_overwritten() {
        let mut scenes = SceneManager::new();
        let existing = scenes.add(Scene::new("Gaming".to_owned()));
        scenes.add(Scene::new("Gaming (2)".to_owned()));
        let mut sources = SourceManager::new();
        let mut audio = Vec::new();
        let outcome = create_gaming_scene(
            &GamingSetupPlan::default(),
            &mut scenes,
            &mut sources,
            &mut audio,
        )
        .expect("valid plan");
        assert_eq!(outcome.scene_name, "Gaming (3)");
        assert_ne!(outcome.scene_id, existing);
        assert_eq!(
            scenes.get(existing).map(|scene| scene.name.as_str()),
            Some("Gaming")
        );
        assert_eq!(
            unique_gaming_scene_name(&scenes),
            "Gaming (4)",
            "the next collision keeps counting"
        );
    }

    #[test]
    fn creation_activates_the_new_scene_over_an_existing_one() {
        let mut scenes = SceneManager::new();
        let existing = scenes.add(Scene::new("Main".to_owned()));
        let mut sources = SourceManager::new();
        let mut audio = Vec::new();
        let outcome = create_gaming_scene(
            &GamingSetupPlan::default(),
            &mut scenes,
            &mut sources,
            &mut audio,
        )
        .expect("valid plan");
        assert_eq!(scenes.active(), Some(outcome.scene_id));
        assert_ne!(scenes.active(), Some(existing));
    }

    #[test]
    fn missing_devices_are_refused_without_changing_anything() {
        let mut scenes = SceneManager::new();
        let mut sources = SourceManager::new();
        let mut audio = vec![AudioSource::system_default()];
        let plan = GamingSetupPlan {
            capture: Some(GamingCaptureSelection {
                kind: GamingCaptureKind::Game,
                name: "Game Capture".to_owned(),
                device_id: "game:steam:570".to_owned(),
            }),
            webcam: Some(GamingWebcamSelection {
                name: "Webcam".to_owned(),
                device_id: "   ".to_owned(),
            }),
            microphone: Some(GamingAudioSelection {
                name: "Microphone".to_owned(),
                device_id: "wasapi-in:missing".to_owned(),
            }),
            desktop_audio: None,
        };
        let error = create_gaming_scene(&plan, &mut scenes, &mut sources, &mut audio)
            .expect_err("a webcam without a device id is not selectable");
        assert_eq!(
            error,
            GamingSetupError::MissingDevice(GamingDeviceKind::Webcam)
        );
        assert!(scenes.scenes().is_empty());
        assert!(scenes.active().is_none());
        assert!(sources.sources().is_empty());
        assert_eq!(audio.len(), 1);

        let mic_error = create_gaming_scene(
            &GamingSetupPlan {
                microphone: Some(GamingAudioSelection {
                    name: "Microphone".to_owned(),
                    device_id: String::new(),
                }),
                ..Default::default()
            },
            &mut scenes,
            &mut sources,
            &mut audio,
        )
        .expect_err("a microphone without a device id is missing");
        assert_eq!(
            mic_error,
            GamingSetupError::MissingDevice(GamingDeviceKind::Microphone)
        );
        let desktop_error = create_gaming_scene(
            &GamingSetupPlan {
                desktop_audio: Some(GamingAudioSelection {
                    name: "Desktop Audio".to_owned(),
                    device_id: String::new(),
                }),
                ..Default::default()
            },
            &mut scenes,
            &mut sources,
            &mut audio,
        )
        .expect_err("desktop audio without a device id is missing");
        assert_eq!(
            desktop_error,
            GamingSetupError::MissingDevice(GamingDeviceKind::DesktopAudio)
        );
        assert!(scenes.scenes().is_empty());
    }

    #[test]
    fn audio_binds_to_existing_mixer_sources_or_adds_inactive_ones() {
        let mut scenes = SceneManager::new();
        let mut sources = SourceManager::new();
        let existing = AudioSource::input_device("Microphone", "wasapi-in:mic");
        let existing_id = existing.id;
        let mut audio = vec![existing];
        let plan = GamingSetupPlan {
            microphone: Some(GamingAudioSelection {
                name: "Microphone".to_owned(),
                device_id: "wasapi-in:mic".to_owned(),
            }),
            desktop_audio: Some(GamingAudioSelection {
                name: "Desktop Audio".to_owned(),
                device_id: "wasapi-out:speakers".to_owned(),
            }),
            ..Default::default()
        };
        let outcome = create_gaming_scene(&plan, &mut scenes, &mut sources, &mut audio)
            .expect("valid audio plan");
        assert_eq!(outcome.audio_source_ids.len(), 2);
        assert_eq!(outcome.audio_source_ids[0], existing_id);
        assert_eq!(audio.len(), 2, "the microphone is reused, desktop is added");
        assert_eq!(audio[1].kind, AudioSourceKind::OutputDevice);
        assert_eq!(audio[1].device_id, "wasapi-out:speakers");
        assert!(!audio[1].active, "the assistant never starts capture");
        assert!(outcome
            .audio_source_ids
            .iter()
            .all(|id| audio.iter().any(|source| source.id == *id)));
    }

    #[test]
    fn creation_is_one_scene_undo_step() {
        let mut scenes = SceneManager::new();
        let existing = scenes.add(Scene::new("Main".to_owned()));
        let mut sources = SourceManager::new();
        let mut audio = Vec::new();
        let outcome = create_gaming_scene(
            &plan_with_capture_and_webcam(),
            &mut scenes,
            &mut sources,
            &mut audio,
        )
        .expect("valid plan");
        assert_eq!(scenes.scenes().len(), 2);
        assert_eq!(scenes.active(), Some(outcome.scene_id));
        assert!(scenes.undo(), "creating the scene is one undo step");
        assert_eq!(scenes.scenes().len(), 1);
        assert_eq!(scenes.active(), Some(existing));
        assert!(scenes.get(outcome.scene_id).is_none());
        assert_eq!(
            sources.scene_sources(outcome.scene_id).len(),
            2,
            "the compound owner restores the source manager alongside the scenes"
        );
    }
}
