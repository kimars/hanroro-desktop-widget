# Validation

`cargo test --lib --locked` checks configuration backup, persistence, portable scene assets, focus timers, Apple Music identifiers and provider isolation. Linux tests also verify that restoring the original layout preserves live content and runs only once.

`HanroroUiPreview --exercise --data-dir <temporary-directory>` operates the real settings controls and records `ui-interactions.json`: theme switching, memo input, task creation, custom select menu clicks, smooth wheel scrolling, shortcut saving and appearance restoration. It changes the supplied test profile.

The settings Windows workflow captures all ten pages, the original widget scene, and scaled/font layouts. The production Windows workflow builds and verifies the actual installer before publishing:

- Actual Qt/QML desktop startup and transparent-background pixels.
- Windows media session enumeration, real CPU/RAM and metrics-worker recovery.
- Preserved memo, original layout and migration backup.
- Single-instance reopening and cooperative shutdown.
- Multiple animated wallpaper rotations with settings open; requires at least two completed fades and rejects QML lifetime errors.
- Packaged Qt dependencies, installer helper independence and the actual installed executable.

The build fails if any required check fails. Apple Music account playback, long-term idle/resume and the user's GPU/audio device require observation on a signed-in user's PC; no account playback or speed improvement is inferred from identifier tests.

Settings captures include the light and dark blue themes and the app-owned select popup. A migration test verifies removal of the built-in tee/furniture while retaining imported photographs.

2.3 settings checks reset background/widget/shortcut scrolling after revisiting a page, reject sidebar overflow, verify wallpaper rows have no duplicate default text or overlapping filename/duration areas, search for clock controls, and verify percentage input reaches Rust as a scale. The Windows capture matrix includes 125% and 150% with all three font presets and long hashed wallpaper filenames. Reordering rejects incomplete or duplicate model indices; missing music metadata is hidden.
