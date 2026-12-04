# Altered Audio Editor 0.73.3

Small fixes for Dean's report on #359 and one setting from #414. No new keyboard shortcuts.

## New

- **Skip the Re-encode the MP3 question.** Settings > Autosave has a new box, "Ask before Save encodes an MP3 again". It is ticked by default. Untick it and Save on an MP3 goes straight through. Each Save of an MP3 still loses a little quality.

## Changed

- **L and R play the side they name.** L plays the left side only and R plays the right side only. Click the one that is on to hear both again.

- **Music Remover licence wording.** The model step now says the licence of the Demucs model is not clear and that its author says it is for scientific purposes, instead of "research use". The Open Download Page button was already there.

## Fixed

- The Spectrum no longer stays blank while Follow Smooth scrolls the view. It keeps one fetch going at a time and draws the result when it lands.

## Known limitations

- Windows is the tested system. The Spectrum still needs a hand test for speed: this fix stops it going blank but does not make one fetch faster.
- Everything listed as a known limitation in 0.73.0 still holds.
