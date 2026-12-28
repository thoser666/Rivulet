# OBS features aligned with the Rivulet vision

This file is maintained by the OBS upstream workflow. It records candidates
classified as `strong-fit` by `scripts/check-obs-upstream.py` and is intentionally
separate from the committed roadmap: a maintainer must review a candidate before
assigning it to a milestone or marking it as implemented.

## Review policy

A candidate is a strong fit when it matches at least two pillars in
[`scripts/vision-criteria.json`](../scripts/vision-criteria.json). The automatic
classification is keyword-based triage, not product approval. Reviewers should
consider feasibility, duplication with existing work, privacy, platform scope,
and testability before updating the README or creating an issue.

## Candidates

### Reviewed — approved for the roadmap (OBS 32.2.2, 2026-09-03)

| Candidate | Review decision | Roadmap row |
| --- | --- | --- |
| Added copy paste functions to frontend API | Approved — deterministic + embeddable, no duplication with existing work, no privacy impact | [`docs/obs-vision-roadmap.md`](obs-vision-roadmap.md) → Scene-item copy/paste API (M7) |
| Added delete as a hotkey to delete sources on macOS | Approved — automation + cross-platform parity, extension of the existing M5 hotkey registry | [`docs/obs-vision-roadmap.md`](obs-vision-roadmap.md) → Source delete hotkey (M5) |

Both features were added to `scripts/obs-features.json` so future OBS release
notes classify them as already represented, and to the README Feature-Parity
Checklist.

### Reviewed — triaged (OBS 33.0.3, 2026-12-27)

Triaged in the weekly vision review [#496](https://github.com/thoser666/Rivulet/issues/496).

| Candidate | Review decision | Outcome |
| --- | --- | --- |
| Added a check for encoders being missing when loading a profile [derrod] ([#11340](https://github.com/obsproject/obs-studio/pull/11340)) | Declined — OBS profile/dependency internals; Rivulet detects encoders with software fallback instead of storing encoder lists in a profile | No issue |
| Added support for newest NVIDIA Broadcast SDKs for NVIDIA Audio Effects and Video Effects [pkviet] ([#13838](https://github.com/obsproject/obs-studio/pull/13838)) | Declined for core — proprietary third-party SDK; the native OBS plugin bridge in M11 ([#147](https://github.com/thoser666/Rivulet/issues/147)) is the only plausible host | No issue; earlier threads [#339](https://github.com/thoser666/Rivulet/issues/339) and [#456](https://github.com/thoser666/Rivulet/issues/456) stay closed |
| Added guidance regarding the theme system to the top of all theme files [Warchamp7] ([#13733](https://github.com/obsproject/obs-studio/pull/13733)) | Declined — contributor documentation for OBS's theme files; Rivulet's UI theme is egui-based | No issue |
| Added ability to set a file extension filter for OBS_PATH_FILE_SAVE path types [FiniteSingularity] ([#10190](https://github.com/obsproject/obs-studio/pull/10190)) | Declined — libobs plugin property API; Rivulet exposes no libobs property surface | No issue |
| Added obs_canvas_video_active() to check if the video of a canvas is active [exeldro] ([#13110](https://github.com/obsproject/obs-studio/pull/13110)) | Declined — libobs frontend C API; no canvas API exists in Rivulet and none is needed for the WASM plugin host | No issue; earlier threads [#340](https://github.com/thoser666/Rivulet/issues/340), [#378](https://github.com/thoser666/Rivulet/issues/378), [#457](https://github.com/thoser666/Rivulet/issues/457) and [#458](https://github.com/thoser666/Rivulet/issues/458) stay closed |
| Added hotkeys for controlling audio monitoring of a source [Warchamp7] ([#13599](https://github.com/obsproject/obs-studio/pull/13599)) | Accepted as a scoped follow-up — monitoring ships with [#486](https://github.com/thoser666/Rivulet/issues/486); the hotkey actions are split out into [#512](https://github.com/thoser666/Rivulet/issues/512) | [#512](https://github.com/thoser666/Rivulet/issues/512) — roadmap row "Audio monitoring hotkeys" (M6) |

The OBS 33.0.3 removal and deprecation notes were checked for impact on the OBS
import and documented workflows. None breaks them: FFmpeg and Qt are not
Rivulet dependencies (GStreamer and egui instead), the raised Visual Studio,
Windows SDK and clang-format minimums apply only to OBS builds, and the
`ffmpeg_source` OBS source type string that the importer maps to `Media` is
unchanged. The dropped Ubuntu 24.04 target only affects OBS build support;
Rivulet's own Ubuntu 24.04 references (SRT smoke container, flatpak-build
comment) are independent. The two deprecated libobs APIs (the hidden source
API, `obs-studio#13122`, and the audio source `monitoring_type` APIs,
`obs-studio#13599`) concern only the planned M11 OBS plugin compatibility
bridge; the note is recorded on
[#147](https://github.com/thoser666/Rivulet/issues/147).

<!-- OBS-VISION-CANDIDATES:START -->
### 32.2.2

| Candidate | Matching vision pillars |
| --- | --- |
| Added copy paste functions to frontend API [exeldro] | deterministic, embeddable |
| Added delete as a hotkey to delete sources on macOS [PatTheMav] | deterministic, cross-platform |
<!-- OBS-VISION-CANDIDATES:END -->


## Workflow

The current report is generated by:

```bash
python3 scripts/check-obs-upstream.py --fixture scripts/obs-upstream-fixture.json
```

The weekly GitHub Actions run uploads the full report as `obs-upstream-report`.
Only reviewed candidates should be copied into the roadmap and parity checklist.
