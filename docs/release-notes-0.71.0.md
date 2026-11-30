# Altered Audio Editor 0.71.0

A small release after 0.70.9. It fixes opening some Audition 3 sessions, lets Click Repair find quieter clicks, and makes effect presets easier to find. No new keyboard shortcuts.

## New

- **Smallest click in Click Repair and QuickPass.** A setting from -60 to -30 dB. Lower finds quieter pops. The default (-40 dB) is what earlier versions used, so old sessions sound the same.
- **Vinyl Crackle presets (Light, Medium, Strong)** use lower floors for a quiet bed of crackle. Check them by ear.
- **Plop Cut** preset for Precision Filter: a steep cut at 130 Hz. It thins deep male voices, so listen first.
- **30-band Band EQ presets.**
- **Searchable preset picker** in each effect window. Type to narrow the list, use the arrow keys and Enter to pick.
- **Help > Altered Audio Editor Forum on Discord.**

## Fixed

- **Audition 3 `.ses` sessions** whose clips all pointed at the first file now find the right file for each clip.
- **Spectrum view, Play Selected Area** now plays through the Voice Chain, so what you hear matches Apply.

## Changed

- **HE-AAC files** now import at their real rate with the top of the sound intact, on Windows, Linux and macOS. This uses a built-in decoder written in Rust. HE-AAC v2 (parametric stereo) is not decoded yet.

## Known limitations

- Windows only for now, as in 0.70.9. Remove Music has not been retested on this release.
- The Smallest click effect and the `.ses` fix have not been checked on real recordings yet.
- Everything listed as a known limitation in 0.70.9 still holds, except the 30-band presets.
