# Altered Audio Editor 0.75.10

## New

- Markers can follow a clip. Right-click a marker (on the ruler or in the Markers panel) and pick Attach to Clip. It attaches to the clip under it, a selected clip first. After that, anything that moves the clip moves the marker by the same amount, in the same undo step: dragging, nudging, ripple delete, pasting and assistant edits. Detach from Clip lets it go. An attached marker draws as a solid line on the tracks and shows a small clip tag in the Markers panel. If you split a clip, a marker in the right part goes with the new right clip. Old sessions open as before.
- Help > About has an Open source notices button: a searchable list of every library the app is built on, with its version and licence. It works offline.

## Under the hood

- A new test proves the audio callback never allocates memory, which is a rule for keeping playback free of glitches. It runs the real output mix and fails if anything allocates.
- Notes for the project: ProWave was added to the ideas-only reference list, and the road to 1.0 list was corrected (the buffer size request and ASIO delay readout were already built).

## Known

- Markers are not attached when you add them. Attach is a menu choice. Say if you would rather it happen on its own when a marker is placed over a clip.
- The first pictures after a real jump on some MKV files are still slow with the frame decoder (see issue 493). The playback log in Settings > Video is for finding out why.
- Mac builds have not been tried by a person yet.
