//! Read back a finished recording: what a stop can prove about the file.
//!
//! A recording that ends without an index, without a sample description or
//! without a second of video looks finished on disk. This module opens the
//! file with the GStreamer discoverer, so the caller can say what the file
//! actually contains instead of trusting the pipeline that wrote it.
//!
//! The check reads the container, not the picture: it reports the stream
//! count and the duration, never a decoded frame.

use gstreamer as gst;
use gstreamer_pbutils as gst_pbutils;
use std::path::Path;

/// What a finished recording file contains.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordingCheck {
    /// Number of video streams in the file.
    pub video_streams: usize,
    /// Number of audio streams in the file.
    pub audio_streams: usize,
    /// Container duration in seconds, when the file declares one.
    pub duration_seconds: Option<f64>,
}

impl RecordingCheck {
    /// Whether the file carries a picture.
    pub fn has_video(&self) -> bool {
        self.video_streams > 0
    }

    /// Whether the file carries sound.
    pub fn has_audio(&self) -> bool {
        self.audio_streams > 0
    }
}

/// Read `path` back and report its streams.
///
/// Returns the reason as text when the file is missing, empty or unreadable to
/// the container parser. A damaged file usually fails here, which is exactly
/// what the caller wants to tell the user after a stop.
pub fn check_recording(path: &Path) -> Result<RecordingCheck, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("no readable file at {}: {error}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    if metadata.len() == 0 {
        return Err(format!("{} is empty", path.display()));
    }
    if gst::init().is_err() {
        return Err("GStreamer could not be initialised".to_string());
    }
    let uri = gst::glib::filename_to_uri(path, None)
        .map_err(|error| format!("{} has no file URI: {error}", path.display()))?
        .to_string();
    let discoverer = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(10))
        .map_err(|error| format!("discoverer unavailable: {error}"))?;
    let info = discoverer
        .discover_uri(&uri)
        .map_err(|error| format!("{error:?}"))?;
    Ok(RecordingCheck {
        video_streams: info.video_streams().len(),
        audio_streams: info.audio_streams().len(),
        duration_seconds: info.duration().map(|duration| duration.seconds_f64()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_reported_instead_of_a_summary() {
        let path = std::env::temp_dir().join("rivulet-media-check-missing.mp4");
        let _ = std::fs::remove_file(&path);
        let error = check_recording(&path).expect_err("a missing file has no streams");
        assert!(error.contains("no readable file"), "{error}");
    }

    #[test]
    fn an_empty_file_is_not_a_recording() {
        let path = std::env::temp_dir().join(format!(
            "rivulet-media-check-empty-{}.mp4",
            std::process::id()
        ));
        std::fs::write(&path, b"").expect("temp file must be writable");
        let error = check_recording(&path).expect_err("an empty file has no streams");
        assert!(error.contains("is empty"), "{error}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_garbage_file_is_reported_as_unreadable() {
        let path = std::env::temp_dir().join(format!(
            "rivulet-media-check-garbage-{}.mp4",
            std::process::id()
        ));
        std::fs::write(&path, b"this is not a container").expect("temp file must be writable");
        if gst::init().is_err() {
            let _ = std::fs::remove_file(&path);
            return;
        }
        assert!(
            check_recording(&path).is_err(),
            "garbage must not read as a recording"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_finished_recording_reads_back_with_its_video_stream() {
        // The check must accept the file the engine just wrote: an MP4 with one
        // H.264 stream and a duration. Audio is not enabled here, so the file
        // must report no audio stream rather than a broken one.
        if gst::init().is_err() || gst::ElementFactory::find("x264enc").is_none() {
            return;
        }
        let mut engine = crate::RivuletEngine::default();
        engine.set_video_encoder(crate::VideoEncoder::Software);
        engine.set_auto_remux(false);
        let path = std::env::temp_dir().join(format!(
            "rivulet-media-check-recording-{}.mp4",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        engine.start_local_recording(path.clone());
        let (width, height) = (160u32, 120u32);
        let mut video = vec![0u8; (width * height * 4) as usize];
        for i in 0..12 {
            for (index, byte) in video.iter_mut().enumerate() {
                *byte = ((index / 97 + i * 7) % 256) as u8;
            }
            engine.process_raw_frame(&video, width, height);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        engine.stop_recording();

        let check = check_recording(&path).expect("the written file must read back");
        assert_eq!(check.video_streams, 1, "one video stream");
        assert_eq!(check.audio_streams, 0, "audio was not enabled");
        assert!(check.has_video());
        assert!(!check.has_audio());
        assert!(
            check.duration_seconds.is_some_and(|seconds| seconds > 0.0),
            "a written recording declares a duration, got {check:?}"
        );
        let _ = std::fs::remove_file(&path);
    }
}
