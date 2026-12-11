# Altered Audio Editor 0.74.16

## New

- Recordings and untitled files are stored as FLAC when you save a session. Each file is written as FLAC, checked against the original sample by sample, and used only if it matches. This can cut their size by half or more. Turn it off in Settings > Cache.
- Clear Unused Edit Results also removes WAVs that were already saved as FLAC, a day after the save.

## Notes

- Recordings are saved as 24-bit FLAC (16-bit files stay 16-bit). Audio over full scale, files with markers, and files open in the Waveform editor stay WAV.
- Undo after a save still works, because the WAV stays for a day.
