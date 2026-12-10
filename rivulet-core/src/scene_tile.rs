//! What a switcher asks about a scene before it puts it on air: what does the
//! layout look like, and is anything wrong with it.
//!
//! Both answers come from the scene model alone, so the scene dock, the
//! multi-view and every test read the same truth. The picture is a layout, not
//! a frame: most source kinds keep a stable kind tile until their native
//! renderer produces pixels, and a scene that is not on air has no frames at
//! all, so painting what the model knows is the honest maximum. The health
//! problems are the ones the model can prove - an empty scene, a scene whose
//! sources are all hidden, and a capture source with no device chosen yet.

use crate::scene::Scene;
use crate::scene_snapshot::{DEFAULT_CANVAS_HEIGHT, DEFAULT_CANVAS_WIDTH};
use crate::source::{SourceKind, SourceManager};

/// A layer rectangle, normalized to the program canvas: `0.0..=1.0` on both
/// axes, `x`/`y` at the top-left corner, the same anchor the transform uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileRect {
    /// Left edge, `0.0` at the canvas left.
    pub x: f32,
    /// Top edge, `0.0` at the canvas top.
    pub y: f32,
    /// Width as a share of the canvas width.
    pub width: f32,
    /// Height as a share of the canvas height.
    pub height: f32,
}

impl TileRect {
    /// Whether the rectangle covers any area at all.
    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// One visible layer of a scene tile, in paint order (back to front).
#[derive(Debug, Clone, PartialEq)]
pub struct TileLayer {
    /// Source name, for hover text and tests.
    pub source: String,
    /// Source kind, which decides the tile color.
    pub kind: SourceKind,
    /// Where the layer sits on the canvas.
    pub rect: TileRect,
}

/// A reason a scene is not ready to go on air.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneProblem {
    /// The scene has no bound source, so it shows the background only.
    NoSources,
    /// Every bound source is hidden, so the scene looks empty on air.
    AllHidden,
    /// A capture source has no device chosen yet.
    NoDevice {
        /// Name of the source that needs a device.
        source: String,
    },
}

impl SceneProblem {
    /// i18n key the GUI shows for this problem.
    pub fn i18n_key(&self) -> &'static str {
        match self {
            Self::NoSources => "scene_health_no_sources",
            Self::AllHidden => "scene_health_all_hidden",
            Self::NoDevice { .. } => "scene_health_no_device",
        }
    }

    /// The name the message needs, when it names one.
    pub fn subject(&self) -> Option<&str> {
        match self {
            Self::NoSources | Self::AllHidden => None,
            Self::NoDevice { source } => Some(source),
        }
    }

    /// One human-readable line, for the CLI, the status line and tests.
    pub fn describe(&self) -> String {
        match self {
            Self::NoSources => "the scene has no source".to_string(),
            Self::AllHidden => "every source in the scene is hidden".to_string(),
            Self::NoDevice { source } => {
                format!("{source:?} has no capture device chosen")
            }
        }
    }
}

/// The layout picture and the health of one scene.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneTile {
    /// Visible picture layers, back to front.
    pub layers: Vec<TileLayer>,
    /// Everything that is wrong with the scene, in a stable order.
    pub problems: Vec<SceneProblem>,
}

impl SceneTile {
    /// Build the tile of one scene from its bindings.
    ///
    /// Hidden bindings and hidden sources are left out of the picture but still
    /// counted for [`SceneProblem::AllHidden`]; audio bindings are left out
    /// because they have no picture. A layer with no area is left out too: a
    /// zero-size rectangle would be invisible anyway.
    pub fn of_scene(scene: &Scene, sources: &SourceManager) -> Self {
        let bindings = sources.scene_sources(scene.id);
        let mut layers = Vec::new();
        let mut problems = Vec::new();
        if bindings.is_empty() {
            problems.push(SceneProblem::NoSources);
        }
        let mut any_visible = false;
        for binding in &bindings {
            let Some(source) = sources.get_source(binding.source_id) else {
                continue;
            };
            let visible = binding.visible && source.visible;
            any_visible |= visible;
            if needs_device(&source.kind) && source.device_id.trim().is_empty() {
                problems.push(SceneProblem::NoDevice {
                    source: source.name.clone(),
                });
            }
            if !visible || matches!(source.kind, SourceKind::Audio) {
                continue;
            }
            let transform = binding.effective_transform(&source.transform);
            let rect = normalize(transform.x, transform.y, transform.width, transform.height);
            if rect.is_empty() {
                continue;
            }
            layers.push(TileLayer {
                source: source.name.clone(),
                kind: source.kind.clone(),
                rect,
            });
        }
        if !bindings.is_empty() && !any_visible {
            problems.push(SceneProblem::AllHidden);
        }
        Self { layers, problems }
    }

    /// Whether the scene has nothing that would stop a switch.
    pub fn is_ready(&self) -> bool {
        self.problems.is_empty()
    }

    /// The problems as one line, for the status line and the confirmation.
    pub fn summary(&self) -> String {
        self.problems
            .iter()
            .map(SceneProblem::describe)
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Whether this source kind captures a device the user has to pick.
///
/// Browser, media, image and text sources carry their payload elsewhere
/// (`docs/scene-management.md`); only the capture kinds name a device, and an
/// empty id means "the default, or pick one later".
fn needs_device(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::GameCapture | SourceKind::ScreenCapture | SourceKind::Webcam
    )
}

/// Map canvas pixels onto the unit square, clamped to the canvas.
fn normalize(x: f32, y: f32, width: f32, height: f32) -> TileRect {
    let canvas_w = DEFAULT_CANVAS_WIDTH as f32;
    let canvas_h = DEFAULT_CANVAS_HEIGHT as f32;
    let left = (x / canvas_w).clamp(0.0, 1.0);
    let top = (y / canvas_h).clamp(0.0, 1.0);
    TileRect {
        x: left,
        y: top,
        width: (width / canvas_w).clamp(0.0, 1.0 - left),
        height: (height / canvas_h).clamp(0.0, 1.0 - top),
    }
}

#[cfg(test)]
mod scene_tile_tests {
    use super::*;
    use crate::scene::{Scene, SceneManager};
    use crate::source::{Source, Transform};

    fn scene_with(
        bindings: &[(&str, SourceKind, Option<Transform>, bool)],
    ) -> (Scene, SourceManager) {
        let mut scenes = SceneManager::new();
        let id = scenes.add(Scene::new("Game".to_string()));
        let scene = scenes.get(id).expect("the scene exists").clone();
        let mut sources = SourceManager::new();
        for (name, kind, transform, visible) in bindings {
            let mut source = Source::new((*name).to_string(), kind.clone());
            source.visible = *visible;
            if let Some(transform) = transform {
                source.transform = transform.clone();
            }
            let source_id = sources.add_source(source);
            sources.bind_source(source_id, id, None);
        }
        (scene, sources)
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Option<Transform> {
        Some(Transform {
            x,
            y,
            width,
            height,
            ..Transform::default()
        })
    }

    #[test]
    fn a_scene_without_sources_is_not_ready() {
        let (scene, sources) = scene_with(&[]);

        let tile = SceneTile::of_scene(&scene, &sources);

        assert_eq!(tile.problems, vec![SceneProblem::NoSources]);
        assert!(tile.layers.is_empty());
        assert!(!tile.is_ready());
        assert!(tile.summary().contains("no source"));
    }

    #[test]
    fn hidden_sources_leave_an_empty_picture_and_say_so() {
        let (scene, sources) = scene_with(&[(
            "Logo",
            SourceKind::Image,
            rect(0.0, 0.0, 960.0, 540.0),
            false,
        )]);

        let tile = SceneTile::of_scene(&scene, &sources);

        assert!(tile.layers.is_empty(), "a hidden source is not painted");
        assert_eq!(tile.problems, vec![SceneProblem::AllHidden]);
    }

    #[test]
    fn a_capture_source_without_a_device_is_named() {
        let (scene, sources) = scene_with(&[
            (
                "Game",
                SourceKind::GameCapture,
                rect(0.0, 0.0, 1920.0, 1080.0),
                true,
            ),
            (
                "Logo",
                SourceKind::Image,
                rect(0.0, 0.0, 100.0, 100.0),
                true,
            ),
        ]);

        let tile = SceneTile::of_scene(&scene, &sources);

        assert_eq!(
            tile.problems,
            vec![SceneProblem::NoDevice {
                source: "Game".to_string()
            }]
        );
        assert_eq!(tile.layers.len(), 2, "the picture still shows both layers");
        assert!(tile.summary().contains("Game"));
    }

    #[test]
    fn a_ready_scene_has_normalized_layers_and_no_problems() {
        let mut capture = Source::new("Game".to_string(), SourceKind::GameCapture);
        capture.device_id = "monitor-1".to_string();
        let mut scenes = SceneManager::new();
        let id = scenes.add(Scene::new("Game".to_string()));
        let scene = scenes.get(id).expect("the scene exists").clone();
        let mut sources = SourceManager::new();
        let capture_id = sources.add_source(capture);
        let logo = sources.add_source(Source::new("Logo".to_string(), SourceKind::Image));
        let audio = sources.add_source(Source::new("Mic".to_string(), SourceKind::Audio));
        sources.bind_source(capture_id, id, None);
        sources.bind_source(logo, id, None);
        sources.bind_source(audio, id, None);

        let tile = SceneTile::of_scene(&scene, &sources);

        assert!(tile.is_ready(), "got {:?}", tile.problems);
        assert_eq!(tile.layers.len(), 2, "audio has no picture");
        for layer in &tile.layers {
            assert!(
                (0.0..=1.0).contains(&layer.rect.x)
                    && (0.0..=1.0).contains(&layer.rect.y)
                    && layer.rect.width > 0.0
                    && layer.rect.height > 0.0
                    && layer.rect.x + layer.rect.width <= 1.0001
                    && layer.rect.y + layer.rect.height <= 1.0001,
                "{:?} must sit inside the canvas",
                layer.rect
            );
        }
        assert_eq!(tile.layers[0].source, "Game", "paint order follows z-order");
    }

    #[test]
    fn a_layer_outside_the_canvas_is_clamped_to_it() {
        let (scene, sources) = scene_with(&[(
            "Logo",
            SourceKind::Image,
            rect(-200.0, -100.0, 4000.0, 3000.0),
            true,
        )]);

        let tile = SceneTile::of_scene(&scene, &sources);

        let layer = &tile.layers[0];
        assert_eq!(layer.rect.x, 0.0);
        assert_eq!(layer.rect.y, 0.0);
        assert!((layer.rect.width - 1.0).abs() < 0.0001);
        assert!((layer.rect.height - 1.0).abs() < 0.0001);
    }
}
