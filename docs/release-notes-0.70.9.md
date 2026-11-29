# Altered Audio Editor 0.70.9

A small release after 0.70.8. It adds a way to take music out of a whole pile of old episodes at once, and fills in presets for four filter effects. No new keyboard shortcuts.

## New

- **File > Remove Music from Files.** Pick as many recordings as you like, choose to keep the voice or the music, pick a folder, and they are split one after another. No session is needed. Each result is a new WAV named after the original with "Voice Only" or "Music Only" added. Your originals are not changed. A file that cannot be read is listed with the reason and the rest carry on. Cancel on the progress card stops the whole list. It uses the same model file and the same research-use caution as Clip > Remove Music.
- **Presets for Hum Cut, Notch Filter, Band EQ and Curve EQ.** Hum Cut has 60 Hz and 50 Hz settings in light, full and narrow forms. Notch Filter has hum with overtones, feedback rings and an old screen whine. Band EQ (10 and 20 bands) has voice, mud, rumble, lift and telephone shapes. Curve EQ has voice clean-up, steep low and high cuts, a telephone band and a warm smooth curve. They are in each effect window's Presets menu. Check them by ear on your own voices.

## Known limitations

- Windows only for now, as in 0.70.8.
- The 30-band Band EQ has no presets yet.
- Everything listed as a known limitation in 0.70.8 still holds.
