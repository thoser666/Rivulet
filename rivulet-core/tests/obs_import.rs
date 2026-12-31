//! Regression tests for the OBS scene-collection importer
//! ([#367](https://github.com/thoser666/Rivulet/issues/367)).
//!
//! These pin the mapping `docs/scene-management.md` documents: what becomes a
//! scene, what becomes a folder, how a scene item becomes a binding, and - just
//! as important - that everything without a Rivulet counterpart is *reported*
//! instead of disappearing. A silent drop is the failure mode a migration tool
//! must not have: the user would only notice the missing webcam weeks later.
//!
//! Everything here is pure data; the fixtures are trimmed copies of what OBS
//! writes, keeping the field names (and their OBS quirks) intact.

use rivulet_core::obs_import::{import_collection, source_kind};
use rivulet_core::{
    AudioSourceKind, ChromaKey, MediaType, ObsImport, ObsImportError, ObsImportNote, SceneKind,
    Source, SourceKind,
};

fn import(json: &str) -> ObsImport {
    import_collection(json).expect("fixture must import")
}

fn scene_id(import: &ObsImport, name: &str) -> uuid::Uuid {
    import
        .scenes
        .scenes()
        .iter()
        .find(|scene| scene.name == name)
        .unwrap_or_else(|| panic!("scene {name:?} was not created"))
        .id
}

fn source_id(import: &ObsImport, name: &str) -> uuid::Uuid {
    import
        .sources
        .sources()
        .iter()
        .find(|source| source.name == name)
        .unwrap_or_else(|| panic!("source {name:?} was not imported"))
        .id
}

/// A collection with two scenes, one group holding a webcam, and every item
/// property the mapper reads.
const FULL: &str = r#"{
  "name": "Stream",
  "current_scene": "Game",
  "scene_order": [{"name": "Intro"}, {"name": "Game"}, {"name": "Overlays"}],
  "transition": "Fade",
  "transition_duration": 300,
  "groups": [
    {
      "name": "Overlays",
      "items": [{"name": "Webcam"}, {"name": "Chat"}]
    }
  ],
  "sources": [
    {
      "name": "Intro",
      "id": "scene",
      "settings": {"items": [{"name": "Logo"}]}
    },
    {
      "name": "Game",
      "id": "scene",
      "settings": {
        "items": [
          {
            "name": "Gameplay",
            "visible": false,
            "locked": true,
            "rot": 12.5,
            "pos": {"x": 100.0, "y": 50.0, "alignment": 4},
            "bounds_type": 2,
            "bounds": {"x": 200.0, "y": 100.0, "alignment": 0},
            "crop_left": 1,
            "crop_top": 2,
            "crop_right": 3,
            "crop_bottom": 4
          },
          {"name": "Facecam"}
        ]
      }
    },
    {"name": "Overlays", "id": "group", "settings": {}},
    {"name": "Gameplay", "id": "monitor_capture", "settings": {"monitor": 2}},
    {"name": "Facecam", "id": "v4l2_input", "settings": {"device_id": "/dev/video0"}},
    {"name": "Logo", "id": "image_source", "settings": {"file": "logo.png"}},
    {"name": "Webcam", "id": "dshow_input", "settings": {"video_device_id": "cam-1"}},
    {"name": "Chat", "id": "browser_source", "settings": {"url": "https://example.test/chat"}}
  ]
}"#;

#[test]
fn scenes_follow_scene_order_and_the_active_scene_is_switched() {
    let imported = import(FULL);
    let names: Vec<&str> = imported
        .scenes
        .scenes()
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    assert_eq!(names, ["Intro", "Game", "Overlays"]);
    assert_eq!(names, ["Intro", "Game", "Overlays"]);
    assert!(
        imported
            .scenes
            .scenes()
            .iter()
            .all(|scene| scene.kind == SceneKind::Primary),
        "OBS scenes and groups are primary scenes: {names:?}"
    );
    assert_eq!(imported.scenes.collection(), "Stream");
    assert_eq!(
        imported
            .scenes
            .active_scene()
            .map(|scene| scene.name.as_str()),
        Some("Game")
    );
    assert_eq!(imported.report.scenes, 2);
    assert_eq!(imported.report.folders, 1);
}

#[test]
fn a_group_becomes_a_folder_its_members_point_at() {
    let imported = import(FULL);
    let folder = scene_id(&imported, "Overlays");
    let webcam = source_id(&imported, "Webcam");
    assert_eq!(
        imported.sources.scene_sources(folder).len(),
        2,
        "a folder holds its members as bindings"
    );
    let webcam_binding = imported
        .sources
        .scene_sources(folder)
        .into_iter()
        .find(|binding| binding.source_id == webcam)
        .expect("the webcam is bound in the folder");
    assert!(
        webcam_binding.transform_override.is_none(),
        "a group member has no per-item transform in OBS"
    );
    assert!(
        imported
            .scenes
            .scenes()
            .iter()
            .all(|scene| scene.parent.is_none()),
        "the fixture has no nested groups, so every container is top level"
    );
}

#[test]
fn a_nested_group_points_at_the_enclosing_group() {
    let imported = import(
        r#"{
          "name": "Nested",
          "scene_order": [{"name": "Layout"}],
          "groups": [
            {"name": "Layout", "items": [{"name": "Lower"}, {"name": "Badge"}]},
            {"name": "Lower", "items": [{"name": "Badge"}]}
          ],
          "sources": [
            {"name": "Layout", "id": "group", "settings": {}},
            {"name": "Lower", "id": "group", "settings": {}},
            {"name": "Badge", "id": "color_source", "settings": {}}
          ]
        }"#,
    );
    let outer = scene_id(&imported, "Layout");
    let inner = scene_id(&imported, "Lower");
    assert_eq!(
        imported.scenes.get(inner).and_then(|scene| scene.parent),
        Some(outer),
        "the inner group hangs below the outer group"
    );
    assert_eq!(
        imported.scenes.get(outer).and_then(|scene| scene.parent),
        None
    );
    assert_eq!(imported.report.folders, 2);
    assert_eq!(imported.report.scenes, 0);
    assert!(
        !imported
            .report
            .notes
            .iter()
            .any(|note| matches!(note, ObsImportNote::GroupCycle { .. })),
        "a nested group is not a cycle: {:?}",
        imported.report.notes
    );
}

#[test]
fn a_group_that_contains_itself_is_cut_off_and_reported() {
    let imported = import(
        r#"{
          "name": "Cycle",
          "scene_order": [{"name": "A"}],
          "groups": [
            {"name": "A", "items": [{"name": "B"}]},
            {"name": "B", "items": [{"name": "A"}]}
          ],
          "sources": [
            {"name": "A", "id": "group", "settings": {}},
            {"name": "B", "id": "group", "settings": {}}
          ]
        }"#,
    );
    assert_eq!(
        imported.scenes.scenes().len(),
        2,
        "the cycle must not duplicate a group"
    );
    assert_eq!(
        imported
            .report
            .notes
            .iter()
            .filter(|note| matches!(note, ObsImportNote::GroupCycle { .. }))
            .count(),
        1,
        "closing the cycle is reported exactly once: {:?}",
        imported.report.notes
    );
}

#[test]
fn scene_items_carry_transform_crop_visibility_and_lock() {
    let imported = import(FULL);
    let scene = scene_id(&imported, "Game");
    let gameplay = source_id(&imported, "Gameplay");
    let binding = imported
        .sources
        .scene_sources(scene)
        .into_iter()
        .find(|binding| binding.source_id == gameplay)
        .expect("Gameplay is bound in Game");

    let transform = binding
        .transform_override
        .clone()
        .expect("the item has a transform");
    assert_eq!(transform.width, 200.0);
    assert_eq!(transform.height, 100.0);
    // OBS alignment 4 is the centre, so the top-left corner sits half a size
    // before the anchor.
    assert_eq!(transform.x, 100.0 - 100.0);
    assert_eq!(transform.y, 50.0 - 50.0);
    assert_eq!(transform.rotation, 12.5);
    assert_eq!(binding.crop, rivulet_core::Crop::new(1, 2, 3, 4));
    assert!(!binding.visible, "OBS `visible: false` must hide the item");
    assert!(binding.locked, "OBS `locked: true` must lock the item");
}

#[test]
fn the_first_item_in_the_obs_list_is_the_front_most_item() {
    let imported = import(FULL);
    let scene = scene_id(&imported, "Game");
    let ordered = imported.sources.scene_sources(scene);
    let names: Vec<&str> = ordered
        .iter()
        .map(|binding| {
            imported
                .sources
                .get_source(binding.source_id)
                .map(|source| source.name.as_str())
                .unwrap_or("<unknown>")
        })
        .collect();
    // `scene_sources` sorts by z-order, and higher z renders on top. OBS's
    // top item is drawn last, so it must come out last here as well.
    assert_eq!(names, ["Facecam", "Gameplay"]);
    assert!(
        ordered[1].z_order > ordered[0].z_order,
        "the front-most OBS item needs the higher Rivulet z-order"
    );
}

#[test]
fn alignment_values_are_converted_to_a_top_left_offset() {
    // 0 top-left, 4 centre, 8 bottom-right, row-major in between.
    let cases = [
        (0, (0.0, 0.0)),
        (2, (1.0, 0.0)),
        (4, (0.5, 0.5)),
        (6, (0.0, 1.0)),
        (8, (1.0, 1.0)),
    ];
    for (alignment, (fx, fy)) in cases {
        let imported = import(&format!(
            r#"{{
              "name": "Alignment",
              "scene_order": [{{"name": "Scene"}}],
              "sources": [
                {{
                  "name": "Scene",
                  "id": "scene",
                  "settings": {{
                    "items": [{{
                      "name": "Item",
                      "pos": {{"x": 500.0, "y": 400.0, "alignment": {alignment}}},
                      "bounds_type": 2,
                      "bounds": {{"x": 100.0, "y": 40.0}}
                    }}]
                  }}
                }},
                {{"name": "Item", "id": "color_source", "settings": {{}}}}
              ]
            }}"#
        ));
        let scene = scene_id(&imported, "Scene");
        let transform = imported.sources.scene_sources(scene)[0]
            .transform_override
            .clone()
            .expect("transform");
        assert_eq!(
            transform.x,
            500.0 - fx * 100.0,
            "alignment {alignment} x offset"
        );
        assert_eq!(
            transform.y,
            400.0 - fy * 40.0,
            "alignment {alignment} y offset"
        );
    }
}

#[test]
fn an_item_without_bounds_reports_the_scale_it_could_not_convert() {
    let imported = import(FULL);
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::ScaleNotConverted { scene, source }
                if scene == "Game" && source == "Facecam"
        )),
        "Facecam has no `bounds`, so the scale is not convertible: {:?}",
        imported.report.notes
    );
    let scene = scene_id(&imported, "Game");
    let facecam = source_id(&imported, "Facecam");
    let binding = imported
        .sources
        .scene_sources(scene)
        .into_iter()
        .find(|binding| binding.source_id == facecam)
        .expect("Facecam is bound");
    let transform = binding.transform_override.clone().expect("transform");
    assert_eq!(
        (transform.width, transform.height),
        (1920.0, 1080.0),
        "without bounds the item keeps the default frame size"
    );
}

#[test]
fn unknown_obs_type_is_imported_as_a_placeholder_with_its_binding() {
    let imported = import(
        r#"{
          "name": "Plugins",
          "scene_order": [{"name": "Main"}],
          "sources": [
            {"name": "Main", "id": "scene", "settings": {"items": [
              {
                "name": "Denoiser",
                "pos": {"x": 100.0, "y": 50.0},
                "bounds_type": 2,
                "bounds": {"x": 320.0, "y": 180.0},
                "crop_left": 4,
                "visible": false,
                "locked": true
              },
              {"name": "Colour"}
            ]}},
            {"name": "Denoiser", "id": "obs_nvidia_denoiser", "settings": {}},
            {"name": "Colour", "id": "color_source", "settings": {}}
          ]
        }"#,
    );
    assert_eq!(imported.report.skipped, 0, "nothing is skipped");
    assert_eq!(imported.report.placeholders, 1);
    assert_eq!(imported.report.sources, 2);
    assert_eq!(imported.report.bindings, 2);

    let denoiser = source_id(&imported, "Denoiser");
    let source = imported
        .sources
        .get_source(denoiser)
        .expect("placeholder source");
    assert_eq!(
        source.kind,
        SourceKind::Placeholder {
            obs_id: "obs_nvidia_denoiser".to_string()
        },
        "the placeholder retains the original OBS type"
    );
    assert_eq!(source.kind.obs_id(), Some("obs_nvidia_denoiser"));
    assert_eq!(
        source.kind.display_label(),
        "Placeholder (obs_nvidia_denoiser)"
    );

    let scene = scene_id(&imported, "Main");
    let placeholder_binding = binding(&imported, scene, "Denoiser");
    let transform = placeholder_binding
        .transform_override
        .clone()
        .expect("the placeholder keeps its transform");
    assert_eq!((transform.x, transform.y), (100.0, 50.0));
    assert_eq!((transform.width, transform.height), (320.0, 180.0));
    assert_eq!(
        placeholder_binding.crop,
        rivulet_core::Crop::new(4, 0, 0, 0)
    );
    assert!(!placeholder_binding.visible);
    assert!(placeholder_binding.locked);

    let placeholder_note = imported
        .report
        .notes
        .iter()
        .find(|note| {
            matches!(
                note,
                ObsImportNote::PlaceholderSource { name, obs_id }
                    if name == "Denoiser" && obs_id == "obs_nvidia_denoiser"
            )
        })
        .expect("the report says the source was imported as a placeholder");
    assert_eq!(
        placeholder_note.describe(),
        "imported source \"Denoiser\" as a placeholder: no Rivulet counterpart for OBS type \"obs_nvidia_denoiser\""
    );
    assert_eq!(
        placeholder_note.checklist_hint(),
        "obs_check_hint_replace_placeholder"
    );
    assert!(
        !imported
            .report
            .notes
            .iter()
            .any(|note| matches!(note, ObsImportNote::DanglingItem { .. })),
        "the placeholder item's binding must not be reported as dangling: {:?}",
        imported.report.notes
    );

    let text = imported.report.describe();
    assert!(
        text.contains("sources: 2 mapped (1 as placeholder), 0 skipped"),
        "the report distinguishes placeholders from skipped sources: {text}"
    );
    assert!(
        text.contains("imported source \"Denoiser\" as a placeholder"),
        "{text}"
    );

    // SceneManager and SourceManager JSON round-trip keep the placeholder kind,
    // its OBS type and the binding.
    let scenes_json = imported.scenes.export_json().expect("scenes serialize");
    let restored_scenes =
        rivulet_core::SceneManager::import_json(&scenes_json).expect("scenes restore");
    assert!(restored_scenes
        .scenes()
        .iter()
        .any(|scene| scene.name == "Main"));
    let sources_json = serde_json::to_string(&imported.sources).expect("sources serialize");
    let restored_sources: rivulet_core::SourceManager =
        serde_json::from_str(&sources_json).expect("sources restore");
    let restored = restored_sources
        .get_source(denoiser)
        .expect("the placeholder source survives JSON");
    assert_eq!(restored.kind, source.kind);
    assert_eq!(restored.kind.obs_id(), Some("obs_nvidia_denoiser"));
    assert!(restored_sources
        .scene_sources(scene)
        .iter()
        .any(|binding| binding.source_id == denoiser));
}

#[test]
fn unknown_obs_type_inside_a_group_stays_bound_in_the_folder() {
    let imported = import(
        r#"{
          "name": "Grouped",
          "scene_order": [{"name": "Main"}, {"name": "Effects"}],
          "groups": [{"name": "Effects", "items": [{"name": "Shader"}]}],
          "sources": [
            {"name": "Main", "id": "scene", "settings": {"items": []}},
            {"name": "Effects", "id": "group", "settings": {}},
            {"name": "Shader", "id": "obs_shader_filter", "settings": {}}
          ]
        }"#,
    );
    let folder = scene_id(&imported, "Effects");
    let shader = source_id(&imported, "Shader");
    let source = imported.sources.get_source(shader).expect("placeholder");
    assert_eq!(
        source.kind,
        SourceKind::Placeholder {
            obs_id: "obs_shader_filter".to_string()
        }
    );
    let binding = imported
        .sources
        .scene_sources(folder)
        .into_iter()
        .find(|binding| binding.source_id == shader)
        .expect("the placeholder stays bound inside its group folder");
    assert!(binding.transform_override.is_none());
    assert_eq!(imported.report.placeholders, 1);
    assert_eq!(imported.report.skipped, 0);
}

#[test]
fn two_unknown_types_with_the_same_name_keep_their_own_obs_type() {
    let imported = import(
        r#"{
          "name": "Duplicates",
          "scene_order": [{"name": "Main"}],
          "sources": [
            {"name": "Main", "id": "scene", "settings": {"items": [{"name": "Plugin"}]}},
            {"name": "Plugin", "id": "obs_nvidia_denoiser", "settings": {}},
            {"name": "Plugin", "id": "obs_shader_filter", "settings": {}}
          ]
        }"#,
    );
    let placeholders: Vec<&rivulet_core::Source> = imported
        .sources
        .sources()
        .iter()
        .filter(|source| source.name == "Plugin")
        .collect();
    assert_eq!(placeholders.len(), 2, "both sources are imported");
    let types: Vec<Option<&str>> = placeholders
        .iter()
        .map(|source| source.kind.obs_id())
        .collect();
    assert_eq!(
        types,
        vec![Some("obs_nvidia_denoiser"), Some("obs_shader_filter")],
        "each placeholder keeps its own OBS type"
    );
    assert_eq!(imported.report.placeholders, 2);
    assert_eq!(imported.report.skipped, 0);
    let scene = scene_id(&imported, "Main");
    let scene_ids: Vec<uuid::Uuid> = imported
        .sources
        .scene_sources(scene)
        .into_iter()
        .map(|binding| binding.source_id)
        .collect();
    assert_eq!(scene_ids.len(), 2, "both placeholders stay bound");
    for source in &placeholders {
        assert!(scene_ids.contains(&source.id));
    }
}

#[test]
fn a_source_without_an_obs_type_is_still_skipped_and_reported() {
    let imported = import(
        r#"{
          "name": "Broken",
          "scene_order": [{"name": "Main"}],
          "sources": [
            {"name": "Main", "id": "scene", "settings": {"items": [{"name": "Mystery"}, {"name": "Colour"}]}},
            {"name": "Mystery", "settings": {}},
            {"name": "Colour", "id": "color_source", "settings": {}}
          ]
        }"#,
    );
    assert_eq!(imported.report.skipped, 1);
    assert_eq!(imported.report.placeholders, 0);
    assert_eq!(imported.report.sources, 1);
    assert!(
        imported
            .sources
            .sources()
            .iter()
            .all(|source| source.name != "Mystery"),
        "a source with no OBS type cannot become a placeholder"
    );
    let note = imported
        .report
        .notes
        .iter()
        .find(|note| matches!(note, ObsImportNote::UnsupportedSource { name, .. } if name == "Mystery"))
        .expect("the skipped source is reported");
    assert_eq!(
        note.describe(),
        "skipped source \"Mystery\": the OBS source type is missing"
    );
    assert!(
        imported
            .report
            .describe()
            .contains("sources: 1 mapped (0 as placeholder), 1 skipped"),
        "{}",
        imported.report.describe()
    );
    assert!(
        !imported
            .report
            .notes
            .iter()
            .any(|note| matches!(note, ObsImportNote::DanglingItem { .. })),
        "the skipped item must not also be reported as dangling: {:?}",
        imported.report.notes
    );
}

#[test]
fn payloads_and_devices_are_mapped_or_reported() {
    let imported = import(FULL);
    let gameplay = source_id(&imported, "Gameplay");
    assert_eq!(
        imported.sources.get_source(gameplay).unwrap().device_id,
        "2",
        "OBS monitor indices stay usable as Rivulet device ids"
    );
    let facecam = source_id(&imported, "Facecam");
    assert_eq!(
        imported.sources.get_source(facecam).unwrap().device_id,
        "/dev/video0"
    );
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::PayloadNotCarried { source, field }
                if source == "Logo" && field == "file"
        )),
        "an image path has no field on Source: {:?}",
        imported.report.notes
    );
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::PayloadNotCarried { source, field }
                if source == "Chat" && field == "url"
        )),
        "a browser URL has no field on Source: {:?}",
        imported.report.notes
    );
}

#[test]
fn the_collections_global_transition_is_reported_not_applied() {
    let imported = import(FULL);
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::TransitionNotCarried { name, duration_ms }
                if name == "Fade" && *duration_ms == Some(300)
        )),
        "Rivulet overrides transitions per folder: {:?}",
        imported.report.notes
    );
    assert!(imported
        .scenes
        .folder_transition(scene_id(&imported, "Overlays"))
        .is_none());
}

#[test]
fn an_unknown_active_scene_and_a_dangling_item_are_reported() {
    let imported = import(
        r#"{
          "name": "Damaged",
          "current_scene": "Missing",
          "scene_order": [{"name": "First"}],
          "sources": [
            {"name": "First", "id": "scene", "settings": {"items": [
              {"name": "Ghost"},
              {"name": "Real"}
            ]}},
            {"name": "Real", "id": "color_source", "settings": {}}
          ]
        }"#,
    );
    assert_eq!(
        imported
            .scenes
            .active_scene()
            .map(|scene| scene.name.as_str()),
        Some("First"),
        "the first scene stays active when `current_scene` does not resolve"
    );
    assert!(imported.report.notes.iter().any(|note| matches!(
        note,
        ObsImportNote::ActiveSceneUnknown { name } if name == "Missing"
    )));
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::DanglingItem { scene, source }
                if scene == "First" && source == "Ghost"
        )),
        "{:?}",
        imported.report.notes
    );
    assert_eq!(imported.report.bindings, 1);
}

#[test]
fn a_collection_without_scene_order_derives_the_order_and_says_so() {
    let imported = import(
        r#"{
          "name": "Ordered",
          "sources": [
            {"name": "One", "id": "scene", "settings": {}},
            {"name": "Two", "id": "scene", "settings": {}}
          ]
        }"#,
    );
    let names: Vec<&str> = imported
        .scenes
        .scenes()
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    assert_eq!(names, ["One", "Two"]);
    assert!(imported
        .report
        .notes
        .contains(&ObsImportNote::SceneOrderDerived));
}

#[test]
fn a_collection_name_falls_back_when_obs_omits_it() {
    let imported = import(r#"{"sources":[{"name":"Main","id":"scene","settings":{}}]}"#);
    assert_eq!(imported.report.collection, "Default");
    assert_eq!(imported.scenes.collection(), "Default");
}

#[test]
fn an_unreadable_document_is_refused_with_a_typed_error() {
    assert!(matches!(
        import_collection("{ not json"),
        Err(ObsImportError::InvalidJson(_))
    ));
    let error =
        import_collection(r#"{"sources":[{"name":"Cam","id":"v4l2_input","settings":{}}]}"#)
            .expect_err("a collection without a scene or group has nothing to import");
    assert_eq!(error, ObsImportError::NoScenes);
    assert!(
        error.to_string().contains("no scenes"),
        "the error must say what is missing: {error}"
    );
}

#[test]
fn a_missing_file_reports_the_path() {
    let missing = std::env::temp_dir().join("rivulet-obs-does-not-exist.json");
    let error = rivulet_core::obs_import::import_file(&missing).unwrap_err();
    match error {
        ObsImportError::Io(message) => assert!(
            message.contains("does-not-exist"),
            "the error must name the file: {message}"
        ),
        other => panic!("expected an Io error, got {other:?}"),
    }
}

#[test]
fn a_dangling_group_entry_keeps_its_members_at_the_top_level() {
    let imported = import(
        r#"{
          "name": "Dangling group",
          "scene_order": [{"name": "Loose"}],
          "groups": [{"name": "Ghost", "items": [{"name": "Loose"}]}],
          "sources": [{"name": "Loose", "id": "scene", "settings": {}}]
        }"#,
    );
    let loose = scene_id(&imported, "Loose");
    assert_eq!(
        imported.scenes.get(loose).and_then(|scene| scene.parent),
        None,
        "a member of a group that has no group source stays reachable at the top level"
    );
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::DanglingGroup { name } if name == "Ghost"
        )),
        "{:?}",
        imported.report.notes
    );
}

#[test]
fn the_report_serializes_for_the_json_interface() {
    let imported = import(FULL);
    let json = serde_json::to_string(&imported.report).expect("report serializes");
    assert!(
        json.contains("\"kind\":\"transition_not_carried\""),
        "{json}"
    );
    assert!(json.contains("\"collection\":\"Stream\""), "{json}");
    let text = imported.report.describe();
    assert!(text.contains("scenes: 2 primary, 1 folder(s)"), "{text}");
    assert!(text.contains("differences ("), "{text}");
    assert!(imported.report.has_notes());
}

#[test]
fn known_obs_types_map_to_the_matching_rivulet_kind() {
    let cases = [
        ("monitor_capture", SourceKind::ScreenCapture),
        ("window_capture", SourceKind::ScreenCapture),
        ("game_capture", SourceKind::GameCapture),
        ("dshow_input", SourceKind::Webcam),
        ("wasapi_input_capture", SourceKind::Audio),
        ("ffmpeg_source", SourceKind::Media),
        ("image_source", SourceKind::Image),
        ("browser_source", SourceKind::Browser),
        ("text_gdiplus_v2", SourceKind::Text),
        ("color_source_v3", SourceKind::Color),
    ];
    for (obs_id, expected) in cases {
        assert_eq!(
            source_kind(obs_id),
            Some(expected),
            "{obs_id} must map without guessing"
        );
    }
    for unknown in ["obs_nvidia_denoiser", "shader_filter", "", "scene"] {
        assert_eq!(
            source_kind(unknown),
            None,
            "{unknown:?} has no typed counterpart and becomes a placeholder"
        );
    }
}

/// The `scene_sources` binding of `name` in `scene`, so a test can read the
/// transform and crop the mapper produced.
fn binding<'a>(
    imported: &'a ObsImport,
    scene: uuid::Uuid,
    name: &str,
) -> &'a rivulet_core::SceneSource {
    let id = source_id(imported, name);
    imported
        .sources
        .scene_sources(scene)
        .into_iter()
        .find(|binding| binding.source_id == id)
        .expect("the item must be bound in its scene")
}

#[test]
fn a_collection_on_another_canvas_is_scaled_to_the_program_canvas() {
    // OBS 31+ stores the base canvas a collection was authored on. A 1280x720
    // collection must land where it did in OBS instead of in the top-left
    // corner of Rivulet's 1920x1080 program canvas.
    let imported = import(
        r#"{
          "name": "Small canvas",
          "resolution": {"x": 1280, "y": 720},
          "scene_order": [{"name": "Scene"}],
          "sources": [
            {
              "name": "Scene",
              "id": "scene",
              "settings": {"items": [
                {
                  "name": "Game",
                  "pos": {"x": 640.0, "y": 360.0, "alignment": 4},
                  "bounds_type": 2,
                  "bounds": {"x": 400.0, "y": 200.0},
                  "rot": 15.0,
                  "crop_left": 4,
                  "crop_bottom": 8
                },
                {"name": "Full", "pos": {"x": 0.0, "y": 0.0}}
              ]}
            },
            {"name": "Game", "id": "monitor_capture", "settings": {}},
            {"name": "Full", "id": "color_source", "settings": {}}
          ]
        }"#,
    );
    let scene = scene_id(&imported, "Scene");

    // 1280x720 -> 1920x1080 is a factor of 1.5 on both axes.
    let game = binding(&imported, scene, "Game");
    let transform = game.transform_override.clone().expect("transform");
    assert_eq!((transform.width, transform.height), (600.0, 300.0));
    // Centre anchor: the top-left corner lands half a size before (960, 540).
    assert_eq!((transform.x, transform.y), (660.0, 390.0));
    assert_eq!(
        transform.rotation, 15.0,
        "an angle is canvas-independent and must not be scaled"
    );
    assert_eq!(
        game.crop,
        rivulet_core::Crop::new(4, 0, 0, 8),
        "a crop counts source pixels, not canvas pixels"
    );

    // An item without `bounds` keeps the canvas-sized default frame.
    let full = binding(&imported, scene, "Full");
    let transform = full.transform_override.clone().expect("transform");
    assert_eq!((transform.width, transform.height), (1920.0, 1080.0));

    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::CanvasRescaled {
                from_width: 1280,
                from_height: 720
            }
        )),
        "the report must say the layout was scaled: {:?}",
        imported.report.notes
    );
    assert!(
        imported.report.describe().contains("1280x720 canvas"),
        "{}",
        imported.report.describe()
    );
}

#[test]
fn a_collection_on_the_program_canvas_is_not_rescaled() {
    let imported = import(
        r#"{
          "name": "Full HD",
          "resolution": {"x": 1920, "y": 1080},
          "scene_order": [{"name": "Scene"}],
          "sources": [
            {
              "name": "Scene",
              "id": "scene",
              "settings": {"items": [
                {
                  "name": "Game",
                  "pos": {"x": 100.0, "y": 50.0},
                  "bounds_type": 2,
                  "bounds": {"x": 200.0, "y": 100.0}
                }
              ]}
            },
            {"name": "Game", "id": "monitor_capture", "settings": {}}
          ]
        }"#,
    );
    let scene = scene_id(&imported, "Scene");
    let transform = binding(&imported, scene, "Game")
        .transform_override
        .clone()
        .expect("transform");
    assert_eq!(
        (transform.x, transform.y, transform.width, transform.height),
        (100.0, 50.0, 200.0, 100.0),
        "a collection already on the program canvas keeps its pixels"
    );
    assert!(
        !imported
            .report
            .notes
            .iter()
            .any(|note| matches!(note, ObsImportNote::CanvasRescaled { .. })),
        "no scaling, no note: {:?}",
        imported.report.notes
    );
}

#[test]
fn a_collection_without_a_resolution_uses_its_migration_resolution() {
    // A version-2 collection records the canvas it was migrated from as
    // `migration_resolution`. When the frontend saved no `resolution`, that is
    // the only canvas the file names, so it decides the scale.
    let imported = import(
        r#"{
          "name": "Migrated",
          "migration_resolution": {"x": 1280, "y": 720},
          "scene_order": [{"name": "Scene"}],
          "sources": [
            {
              "name": "Scene",
              "id": "scene",
              "settings": {"items": [
                {
                  "name": "Game",
                  "pos": {"x": 640.0, "y": 360.0, "alignment": 4},
                  "bounds_type": 2,
                  "bounds": {"x": 400.0, "y": 200.0}
                }
              ]}
            },
            {"name": "Game", "id": "monitor_capture", "settings": {}}
          ]
        }"#,
    );
    let scene = scene_id(&imported, "Scene");
    let transform = binding(&imported, scene, "Game")
        .transform_override
        .clone()
        .expect("transform");
    assert_eq!(
        (transform.width, transform.height),
        (600.0, 300.0),
        "1280x720 coordinates scale by 1.5"
    );
    assert_eq!((transform.x, transform.y), (660.0, 390.0));
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::CanvasRescaled {
                from_width: 1280,
                from_height: 720
            }
        )),
        "the report must name the canvas the file recorded: {:?}",
        imported.report.notes
    );
}

#[test]
fn the_saved_resolution_wins_over_the_migration_resolution() {
    // A real 31+ collection can name both: `resolution` is the canvas its
    // coordinates are in, `migration_resolution` the one it was migrated from.
    let imported = import(
        r#"{
          "name": "Migrated then resized",
          "resolution": {"x": 1280, "y": 720},
          "migration_resolution": {"x": 2560, "y": 1440},
          "scene_order": [{"name": "Scene"}],
          "sources": [
            {
              "name": "Scene",
              "id": "scene",
              "settings": {"items": [
                {
                  "name": "Game",
                  "pos": {"x": 640.0, "y": 360.0, "alignment": 4},
                  "bounds_type": 2,
                  "bounds": {"x": 400.0, "y": 200.0}
                }
              ]}
            },
            {"name": "Game", "id": "monitor_capture", "settings": {}}
          ]
        }"#,
    );
    let scene = scene_id(&imported, "Scene");
    let transform = binding(&imported, scene, "Game")
        .transform_override
        .clone()
        .expect("transform");
    assert_eq!(
        (transform.width, transform.height),
        (600.0, 300.0),
        "1280x720 coordinates scale by 1.5; the 2560x1440 history does not apply"
    );
    assert!(
        imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::CanvasRescaled {
                from_width: 1280,
                from_height: 720
            }
        )),
        "{:?}",
        imported.report.notes
    );
}

#[test]
fn canvases_name_a_canvas_without_carrying_its_resolution() {
    // `canvases` in a real 31+ collection is metadata only - `{"info": {"name",
    // "uuid", "private", "flags"}}` - so it cannot scale a collection and must
    // not be mistaken for a resolution.
    let imported = import(
        r#"{
          "name": "Vertical canvas",
          "version": 1,
          "canvases": [
            {"info": {"name": "Vertical", "uuid": "dda7fc5e-9b14-4378-b892-5220b82491fe", "private": false, "flags": 14}}
          ],
          "scene_order": [{"name": "Scene"}],
          "sources": [
            {
              "name": "Scene",
              "id": "scene",
              "settings": {"items": [
                {
                  "name": "Game",
                  "pos": {"x": 100.0, "y": 50.0},
                  "bounds_type": 2,
                  "bounds": {"x": 200.0, "y": 100.0}
                }
              ]}
            },
            {"name": "Game", "id": "monitor_capture", "settings": {}}
          ]
        }"#,
    );
    let scene = scene_id(&imported, "Scene");
    let transform = binding(&imported, scene, "Game")
        .transform_override
        .clone()
        .expect("transform");
    assert_eq!(
        (transform.x, transform.y, transform.width, transform.height),
        (100.0, 50.0, 200.0, 100.0),
        "a canvas name is not a resolution"
    );
    assert!(
        !imported
            .report
            .notes
            .iter()
            .any(|note| matches!(note, ObsImportNote::CanvasRescaled { .. })),
        "no resolution, no scaling: {:?}",
        imported.report.notes
    );
}

#[test]
fn obs_chroma_key_filter_maps_all_fields_and_the_disabled_case() {
    let imported = import(
        r#"{
          "name": "Chroma",
          "scene_order": [{"name": "Main"}],
          "sources": [
            {"name": "Main", "id": "scene", "settings": {"items": [{"name": "Cam"}, {"name": "Cam Off"}, {"name": "Cam Blue"}]}},
            {
              "name": "Cam",
              "id": "v4l2_input",
              "settings": {"device_id": "/dev/video0"},
              "filters": [{
                "name": "Key",
                "id": "chroma_key_filter_v2",
                "enabled": true,
                "settings": {"key_color_type": "custom", "key_color": 197121, "similarity": 650, "smoothness": 120, "spill": 300}
              }]
            },
            {
              "name": "Cam Off",
              "id": "dshow_input",
              "settings": {"device_id": "cam-2"},
              "filters": [{
                "name": "Key",
                "id": "chroma_key_filter",
                "enabled": false,
                "settings": {"key_color_type": "green", "key_color": 65280, "similarity": 500, "smoothness": 50, "spill": 250}
              }]
            },
            {
              "name": "Cam Blue",
              "id": "dshow_input",
              "settings": {"device_id": "cam-3"},
              "filters": [{
                "name": "Key",
                "id": "chroma_key_filter_v2",
                "enabled": true,
                "settings": {"key_color_type": "blue", "key_color": 255, "similarity": 400, "smoothness": 80, "spill": 100}
              }]
            }
          ]
        }"#,
    );

    let cam = imported
        .sources
        .get_source(source_id(&imported, "Cam"))
        .unwrap();
    assert_eq!(
        cam.chroma_key,
        ChromaKey {
            enabled: true,
            color: [1, 2, 3],
            similarity: 0.65,
            smoothness: 0.12,
            spill_reduction: 0.30,
        },
        "the custom key colour unpacks 0xAABBGGRR and the sliders scale to 0..1"
    );

    let off = imported
        .sources
        .get_source(source_id(&imported, "Cam Off"))
        .unwrap();
    assert_eq!(
        off.chroma_key,
        ChromaKey {
            enabled: false,
            color: [0, 255, 0],
            similarity: 0.5,
            smoothness: 0.05,
            spill_reduction: 0.25,
        },
        "a disabled OBS filter keeps its configured values and stays disabled"
    );

    let blue = imported
        .sources
        .get_source(source_id(&imported, "Cam Blue"))
        .unwrap();
    assert_eq!(
        blue.chroma_key.color,
        [0, 153, 255],
        "OBS's blue preset is the light blue of the filter, not its stored key_color"
    );
    assert!(
        !imported
            .report
            .notes
            .iter()
            .any(|note| matches!(note, ObsImportNote::FilterNotCarried { .. })),
        "a mapped chroma key is not reported as dropped: {:?}",
        imported.report.notes
    );
}

#[test]
fn obs_unknown_filters_are_reported_per_filter_with_their_obs_id() {
    let imported = import(
        r#"{
          "name": "Filters",
          "scene_order": [{"name": "Main"}],
          "sources": [
            {"name": "Main", "id": "scene", "settings": {"items": [{"name": "Cam"}]}},
            {
              "name": "Cam",
              "id": "dshow_input",
              "settings": {"device_id": "cam"},
              "filters": [
                {"name": "Key", "id": "chroma_key_filter_v2", "enabled": true, "settings": {"key_color_type": "green"}},
                {"name": "Colour", "id": "color_filter_v2", "enabled": true, "settings": {}},
                {"name": "", "id": "sharpness_filter_v2", "enabled": false, "settings": {}}
              ]
            }
          ]
        }"#,
    );

    let dropped: Vec<&ObsImportNote> = imported
        .report
        .notes
        .iter()
        .filter(|note| matches!(note, ObsImportNote::FilterNotCarried { .. }))
        .collect();
    assert_eq!(
        dropped.len(),
        2,
        "one note per unsupported filter: {dropped:?}"
    );
    assert_eq!(
        dropped[0],
        &ObsImportNote::FilterNotCarried {
            source: "Cam".to_string(),
            filter: "Colour".to_string(),
            obs_id: "color_filter_v2".to_string(),
        }
    );
    assert_eq!(
        dropped[1],
        &ObsImportNote::FilterNotCarried {
            source: "Cam".to_string(),
            filter: "sharpness_filter_v2".to_string(),
            obs_id: "sharpness_filter_v2".to_string(),
        },
        "a nameless filter falls back to its OBS id"
    );
    let text = imported.report.describe();
    assert!(text.contains("color_filter_v2"), "{text}");
    assert!(text.contains("sharpness_filter_v2"), "{text}");
    assert_eq!(
        dropped[0].checklist_hint(),
        "obs_check_hint_recreate_effect"
    );
}

#[test]
fn obs_volume_and_mute_land_in_audio_and_media_payloads_other_kinds_report_them() {
    let imported = import(
        r#"{
          "name": "Levels",
          "scene_order": [{"name": "Main"}],
          "sources": [
            {"name": "Main", "id": "scene", "settings": {"items": [{"name": "Mic"}, {"name": "Clip"}, {"name": "Logo"}, {"name": "Neutral"}]}},
            {"name": "Mic", "id": "wasapi_input_capture", "volume": 0.5, "muted": true, "settings": {"device_id": "default"}},
            {"name": "Clip", "id": "ffmpeg_source", "volume": 0.35, "muted": true, "settings": {"local_file": "C:/clips/intro.mp4"}},
            {"name": "Logo", "id": "image_source", "volume": 0.25, "muted": true, "settings": {"file": "logo.png"}},
            {"name": "Neutral", "id": "color_source", "volume": 1.0, "muted": false, "settings": {}}
          ]
        }"#,
    );

    let mic_id = source_id(&imported, "Mic");
    let mic = imported.sources.get_source(mic_id).unwrap();
    let audio = mic.audio.as_ref().expect("audio source carries a payload");
    assert_eq!(audio.id, mic_id);
    assert_eq!(audio.name, "Mic");
    assert_eq!(audio.device_id, "default");
    assert_eq!(audio.kind, AudioSourceKind::InputDevice);
    assert!((audio.volume - 0.5).abs() < f32::EPSILON);
    assert!(audio.muted);

    let clip = imported
        .sources
        .get_source(source_id(&imported, "Clip"))
        .unwrap();
    let media = clip.media.as_ref().expect("media source carries a payload");
    assert_eq!(media.media_type, MediaType::Video);
    assert_eq!(media.path, std::path::Path::new("C:/clips/intro.mp4"));
    assert!((media.volume - 0.35).abs() < f32::EPSILON);
    assert!(media.muted);

    let logo_id = source_id(&imported, "Logo");
    let logo = imported.sources.get_source(logo_id).unwrap();
    assert!(logo.audio.is_none() && logo.media.is_none());
    let volume_note = ObsImportNote::PayloadNotCarried {
        source: "Logo".to_string(),
        field: "volume".to_string(),
    };
    let muted_note = ObsImportNote::PayloadNotCarried {
        source: "Logo".to_string(),
        field: "muted".to_string(),
    };
    assert!(imported.report.notes.contains(&volume_note));
    assert!(imported.report.notes.contains(&muted_note));
    assert!(
        !imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::PayloadNotCarried { source, field }
                if (source == "Mic" || source == "Clip") && (field == "volume" || field == "muted" || field == "local_file")
        )),
        "values carried in the audio/media payload are not reported as dropped: {:?}",
        imported.report.notes
    );
    assert!(
        !imported.report.notes.iter().any(|note| matches!(
            note,
            ObsImportNote::PayloadNotCarried { source, .. } if source == "Neutral"
        )),
        "default volume/mute on a non-audio kind are not reported: {:?}",
        imported.report.notes
    );

    let mic_round_trip: Source =
        serde_json::from_str(&serde_json::to_string(mic).unwrap()).unwrap();
    assert_eq!(
        &mic_round_trip, mic,
        "the audio payload survives persistence"
    );
    let clip_round_trip: Source =
        serde_json::from_str(&serde_json::to_string(clip).unwrap()).unwrap();
    assert_eq!(
        &clip_round_trip, clip,
        "the media payload survives persistence"
    );
}
