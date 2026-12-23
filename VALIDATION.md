# Rust validation

`cargo test --lib --locked` checks legacy configuration backup, atomic persistence roundtrip, portable theme assets, focus timer pause/resume and single completion, video IDs, Apple Music source IDs and pinned-provider isolation.

The Windows workflow additionally builds the actual installer and verifies:

- Native UI startup and a captured desktop screenshot.
- DirectComposition per-pixel transparency, checked against a known desktop background color outside the widgets.
- Real Windows media session enumeration and WebView2 initialization/IPC.
- Real CPU/RAM counters and recovery after forcibly terminating the metrics worker.
- Preserved legacy memo and the original settings backup.
- Single-instance reopening and cooperative shutdown.
- The executable launched from the installed directory, without an `_internal` Python runtime.

Apple Music account playback and long-duration desktop use require validation on a signed-in user's PC; CI does not contain an Apple Music subscription or the user's GPU/audio device. No playback account or performance gain is inferred from source-name tests.
