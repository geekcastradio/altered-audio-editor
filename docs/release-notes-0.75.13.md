# Altered Audio Editor 0.75.13

## New

- Effects > Mark Breaths (experimental). Select one or more clips, pick it, and a marker is added over each breath found, as one undoable step. It only marks. It never cuts or turns anything down, so you can check each one by ear first.
- The finder tells a breath from quiet speech by the sound, not only how loud it is. A breath is airy, has no steady pitch, sits well under the voice and sits next to speech. Quiet voiced speech has a pitch, so it is left alone. The settings are first guesses, tuned by ear, so please tell us what it gets wrong.

## Changed

- Network Library: files that your sync program has not downloaded yet are now listed with a clear note instead of failing quietly.
- Apple silicon Mac files are included in this release.

## Known

- Mark Breaths is new and will miss some breaths and mark some things that are not breaths. Very noisy rooms and heavy compression are the likely trouble.
- The system player can still fall a little behind the sound on MKV files after a jump (issue 493).
- Mac builds have not been tried by a person yet.
