# Altered Audio Editor 0.75.8

## Fixed

- The assistant connection (MCP) now opens when you turn it on. Before, the switches in Settings > MCP and Tools did nothing until a restart that also did nothing, so the companion found a closed pipe. Saved switches are applied when the editor starts.
- Ripple Delete of a time selection on all tracks in the Multitrack view now closes up the markers with the audio.
- The loading screen background matches its logo.

## Changed

- Edit > Settings sub-menu folds up from its row instead of running to the bottom of the screen.
- The Settings window is larger, so the General page does not need the scroller straight away. Check boxes, notes and number fields are tidier across the pages.
- The Plug-in Manager now uses the same frame as Settings.
- Old Cool Edit sessions (.ses) now bring in each track's volume and balance, each clip's start inside its file, and clip volume and pan lines. These are read from the file's data and have not been checked against the original program, so the import notice says they are experimental. Look them over before you rely on them.

## New

- Settings > General: "Show Settings as its own menu next to Help". Off by default.
- Settings > Video: "Write a playback log", with a button to show the file. It records what the frame decoder does while you play and seek. If video stutters, turn it on, play the file for a minute with a few seeks, and send the log.

## Known

- The picture can still fall behind with the frame decoder on some MP4 and MKV files after seeking. The playback log is for finding out why.
- The assistant companion has been tried only once with a real assistant, and only after this fix.
