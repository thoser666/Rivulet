//! Session autosave and restore after a crash.
//!
//! eframe writes the app state on exit, so a crash loses everything since the
//! last clean shutdown. This module keeps a snapshot of the scene and source
//! managers next to a session marker: the marker exists while a session runs,
//! so a marker found at start means the previous run did not shut down and the
//! snapshot is offered for restore instead of being overwritten.
//!
//! The snapshot is written atomically (temporary file + rename), so a crash in
//! the middle of a write can never leave a truncated collection behind.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rivulet_core::{SceneManager, SourceManager};
use serde::{Deserialize, Serialize};

/// The file name of the snapshot inside an autosave directory.
const SNAPSHOT_FILE: &str = "collection.json";
/// The file name of the session marker inside an autosave directory.
const MARKER_FILE: &str = "session-open";

/// One autosave file: both managers plus the wall-clock time it was written.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Autosave {
    /// Scenes and folders at the time of the write.
    pub scenes: SceneManager,
    /// Sources and their bindings at the time of the write.
    pub sources: SourceManager,
    /// Milliseconds since the Unix epoch, for the "last autosave" line.
    pub saved_at: u64,
}

/// `<local data dir>/Rivulet/autosave`, next to the logs and plugins.
pub fn default_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Rivulet")
        .join("autosave")
}

/// The snapshot file inside `dir`.
pub fn snapshot_path(dir: &Path) -> PathBuf {
    dir.join(SNAPSHOT_FILE)
}

/// The marker file that exists while a session runs.
pub fn marker_path(dir: &Path) -> PathBuf {
    dir.join(MARKER_FILE)
}

/// Milliseconds since the Unix epoch.
pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Write `autosave` atomically so a crash mid-write leaves the old file.
pub fn write_snapshot(dir: &Path, autosave: &Autosave) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // MSRV 1.70: `std::io::Error::other` only exists from 1.74.
    let json = serde_json::to_string(autosave)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::Other, error))?;
    let path = snapshot_path(dir);
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, json)?;
    std::fs::rename(&temporary, &path)
}

/// The snapshot in `dir`, or `None` when there is none or it does not parse.
///
/// A file from an older schema that no longer deserialises is treated the same
/// way as a missing one: the app starts clean instead of failing to open.
pub fn read_snapshot(dir: &Path) -> Option<Autosave> {
    let json = std::fs::read_to_string(snapshot_path(dir)).ok()?;
    serde_json::from_str(&json).ok()
}

/// Delete the snapshot, after the user restored it or discarded it.
pub fn remove_snapshot(dir: &Path) {
    let _ = std::fs::remove_file(snapshot_path(dir));
}

/// Mark a session as running.
///
/// Returns `true` when a marker already existed, which means the previous run
/// did not shut down cleanly.
pub fn mark_session_start(dir: &Path) -> bool {
    let marker = marker_path(dir);
    let previous = marker.exists();
    if let Err(error) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&marker, "")) {
        tracing::warn!(%error, "Could not write the autosave session marker");
    }
    previous
}

/// Mark the session as ended cleanly, so the next start does not offer a
/// restore.
pub fn mark_session_end(dir: &Path) {
    let _ = std::fs::remove_file(marker_path(dir));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rivulet-autosave-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    fn snapshot(scene_name: &str) -> Autosave {
        let mut scenes = SceneManager::new();
        let scene = scenes.add(rivulet_core::Scene::new(scene_name.to_string()));
        let mut sources = SourceManager::new();
        let source = sources.add_source(rivulet_core::Source::new(
            "Facecam".to_string(),
            rivulet_core::SourceKind::Webcam,
        ));
        sources.bind_source(source, scene, None);
        Autosave {
            scenes,
            sources,
            saved_at: 1_760_000_000_000,
        }
    }

    #[test]
    fn a_snapshot_round_trips_with_its_managers() {
        let dir = scratch("roundtrip");
        let saved = snapshot("Game");
        write_snapshot(&dir, &saved).expect("write");
        let loaded = read_snapshot(&dir).expect("read");
        // The undo stacks are not part of the snapshot: a restored collection
        // starts with a clean history, like a freshly opened file.
        assert_eq!(loaded.scenes.scenes(), saved.scenes.scenes());
        assert_eq!(loaded.scenes.active(), saved.scenes.active());
        assert_eq!(loaded.scenes.collection(), saved.scenes.collection());
        assert_eq!(
            loaded.sources.current_collection(),
            saved.sources.current_collection()
        );
        assert_eq!(loaded.saved_at, saved.saved_at);
        assert!(
            !snapshot_path(&dir).with_extension("tmp").exists(),
            "the atomic write must not leave a temporary file"
        );
    }

    #[test]
    fn a_missing_or_broken_snapshot_reads_as_none() {
        let dir = scratch("broken");
        assert!(read_snapshot(&dir).is_none());
        std::fs::write(snapshot_path(&dir), "not json").expect("write");
        assert!(read_snapshot(&dir).is_none());
    }

    #[test]
    fn the_marker_reports_an_unclean_previous_run() {
        let dir = scratch("marker");
        assert!(!mark_session_start(&dir), "the first start is clean");
        assert!(marker_path(&dir).exists());
        assert!(
            mark_session_start(&dir),
            "a second start with the marker still there is unclean"
        );
        mark_session_end(&dir);
        assert!(!marker_path(&dir).exists());
        assert!(!mark_session_start(&dir));
    }

    #[test]
    fn removing_the_snapshot_leaves_the_marker_alone() {
        let dir = scratch("remove");
        write_snapshot(&dir, &snapshot("Intro")).expect("write");
        mark_session_start(&dir);
        remove_snapshot(&dir);
        assert!(!snapshot_path(&dir).exists());
        assert!(marker_path(&dir).exists());
    }
}
