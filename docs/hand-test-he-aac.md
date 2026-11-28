# Hand test: HE-AAC high band (feature `pure-he-aac`, off in release builds)

Build with `cargo tauri build -- --features pure-he-aac`, or run a dev build with the feature.

1. Import the 5 second HE-AAC sample from issue 321. The Files panel shows 48 kHz, about 5 seconds and "AAC (HE)", not "without high band".
2. Open it in the Waveform editor. It plays at the right speed. Turn the Spectrum on: there is sound above 12 kHz.
3. Play it next to the same file in a player you trust. The brightness should be close.
4. Seek near the end and press Play. No click or silence at the start.
5. Drop it on a track, save the session, close and reopen: still the right length and speed.
6. Import an ordinary AAC (LC) file. It plays as before.
