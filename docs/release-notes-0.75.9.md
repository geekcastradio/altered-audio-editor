# Altered Audio Editor 0.75.9

## New

- Mac builds are back. The Apple silicon and Intel files were missing from 0.75.7 and 0.75.8 because GitHub had no Mac machine free to build them. They build again, and Mac users get the update through the same in-app check. They are experimental and not signed, so the first time you open the app on a Mac, right click it and choose Open.
- CAF and MP2 audio files now open in the Files panel, from the open dialogs and by drag and drop.

## Changed

- The development tools were updated to close a security alert in the web tool used to build the app. It was never part of the installed app and was only reachable on a computer running a development build with its network option turned on.

## Known

- The Mac builds have not been tried by a person yet. Tell us what you find.
- The picture can still fall behind with the frame decoder on some MP4 and MKV files after seeking. The playback log (Settings > Video) is for finding out why.
