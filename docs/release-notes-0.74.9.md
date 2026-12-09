# Altered Audio Editor 0.74.9

Video playback that copes with far-apart key frames, arrow keys that move the playhead a visible distance, and several layout fixes.

## Fixed

- Video playback and jumps on files with far-apart key frames. The decoder now times a seek against reading on, and when seeks are the dearer, it reads forward up to 20 seconds instead of seeking again and again. Reported as stop-and-go with seconds-long jumps (slowest picture about 3.5 s). This is the likely cause, to be confirmed on the same file. (#426)
- The native waveform (experimental, Windows) no longer shows a blank lane when the Spectrum or Pitch view is on. It steps aside for those views, and the page redraws. (#426)
- Arrow keys now move the playhead 4 pixels per press, and speed up the longer the key is held. Stepping starts from where you last clicked, not from the old playhead spot. Works in Waveform, Spectrum and Multitrack.
- Update dialog and Settings search: list rows overlapped each other because the shared dialog button height squeezed multi-line rows. Rows now size to their text.

## New

- A video with more than one audio stream lists each stream under its file in the Files panel (named by its title, language, channels and codec). Drag a stream to a track to use it, and drag several to put more than one stream of the same video on separate tracks. Files with one audio stream show nothing new. (#493)
- Select a stream in the Files panel and the preview plays that stream. (#493)
- A Video workspace in the Window menu.

## Inside

- The finished airspace and Tauri window spikes are removed from the repository (they stay in git history). This clears three dependency alerts on code nobody builds.
- Not done yet for #493: the Waveform editor still opens the default stream, and reversed or masked clips on a chosen stream read the default one.
