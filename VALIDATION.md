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

2.3.1 removes the periodic Qt Quick screenshot path from settings. The actual wheel integration dispatches twelve consecutive wheel inputs and requires the final scrollbar position before returning. A pure sync test verifies unchanged operations are not sent back to Qt; a migration test verifies automatic installation is enabled once without resetting a later opt-out or unrelated data. Captures verify removed filename/full-size controls and the lightweight layout preview. The user's QRhi crash stack does not identify a precise root cause; removing synchronous frame capture and repeated theme work avoids those settings-triggered paths, without claiming a universal GPU-driver fix.

2.3.3 tests startup/periodic/error-retry scheduling and explicit rechecking after dismissal. The real Qt UI exercise switches the root to its desktop overlay layer and verifies/captures the announcement there, with a demo notice that cannot install anything. Windows system notification delivery also depends on the user's OS notification settings; the in-app desktop notice is independent of them.
