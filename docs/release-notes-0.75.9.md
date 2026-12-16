# Altered Audio Editor 0.75.9

## Fixed

- Video with the frame decoder: it no longer stops and starts about once a second. The log from a tester showed a slow seek each time the playback position fell exactly between two pictures, even with a full second of pictures ready. It now takes the nearer picture instead. Seeking by hand and the system player are unchanged.
- A security alert in the web tool used to build the app (vite) was closed by moving to the fixed version. It was never part of the installed app and could only be reached on a computer running a development build with its network option on.

## New

- Mac builds are back. The Apple silicon and Intel files were missing from 0.75.7 and 0.75.8 because GitHub had no Mac machine free to build them. They are experimental and not signed, so the first time you open the app on a Mac, right click it and choose Open.
- Open and import `.dawproject` files (File > Import Session, or Open). Audio tracks come across with name, level, pan, mute and solo; audio clips with place, length, start in the file, fades and name; markers too. Audio kept inside the file is unpacked to a folder next to it. Effects, automation, tempo changes and note tracks are left out and listed in the notice. Tried only on files made for the tests, so look the result over.
- CAF and MP2 audio files now open in the Files panel, from the open dialogs and by drag and drop.
- Edit Notes (piano roll): a Quantize button with Strength and Swing choices pulls the picked notes (all notes when none is picked) toward the grid. Note lengths stay. It needs Snap on and a grid. There is no keyboard shortcut.
- MIDI clips: Alt+drag the right edge of a MIDI clip stretches it freely, and the notes inside scale with it. A plain drag still snaps to a beat.
- Save and export AIFF and CAF files (16 and 24 bit, no tags or chapters; AIFF stops at 4 GB). It is in the Export, Batch Convert and Save As format lists under the less common formats.
- The start window shows the logo larger: the picture was cropped to the artwork and its background removed, at the same window size.
- Assistant connection: marker tools (add, change, remove) for an assistant, behind the Let an assistant make changes switch. Each one is a single step in the undo history, labelled Assistant, and none runs while recording. Not tried with a real assistant yet. A track tool changes a name, mute, solo, level (-60 to 12 dB) and pan, also as one undoable step.

## Known

- The first pictures after a real jump on some MKV files are still slow with the frame decoder, and the system player still falls a little behind on MKV after seeking. The playback log (Settings > Video) is for finding out why.
- The Mac builds have not been tried by a person yet. Tell us what you find.
