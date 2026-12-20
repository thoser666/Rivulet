# Statistics dock

A small floating window with the numbers the engine already measures. It is
switched on with the **Statistics** checkbox in the scene view's view row and
stays open across restarts. The first open lands at the bottom right of the
work area, clear of the navigation rail and the top bar; wherever you drag it
is remembered from then on.

| Row | Source | Meaning |
| --- | --- | --- |
| Frame rate (FPS) | `RecordingMetrics::fps` | Frames that reached the pipeline over the sliding window |
| Encoder load | `RecordingMetrics::encode_load_percent` | Share of the frame budget the encoder spends; above 100 % it cannot keep up |
| Frames | `RecordingMetrics::frames_captured` | Frames pushed since the recording or stream started |
| File size | `RecordingMetrics::file_size_bytes` | Bytes written so far (KiB, MiB, GiB) |
| Uptime | `RecordingMetrics::uptime_secs` | Time since the output started (`HH:MM:SS`) |
| Bitrate | `StreamStats::kbps` | Estimated bitrate over the sliding window |
| Dropped frames | `StreamStats::frames_dropped` | Frames the pipeline could not take |
| Queue fill | `StreamStats::queue_fill_ratio` | Transport queue fill, `—` when the transport reports none |

While no output runs, the dock shows "Nothing is recording or streaming."
instead of a table of zeros. Nothing is measured here: the window only formats
`RivuletEngine::recording_stats` and `RivuletEngine::stream_stats`, so a number
in the dock is always a number the engine already uses for health decisions.

The rows are built by `stats_rows` and tested with fixed metrics in
`stats_tests`, including the offline queue placeholder and the size/uptime
formatting.
