# Altered Audio Editor 0.76.5

Video fixes from issue 493, sound from before Record, and recordings that survive more.

**Video**

- **Full Screen fills the screen at once.** On Windows the picture could stay in the top left corner until you double-clicked twice.
- **Double-click the picture in the Video panel** to fill the screen. Own Window is still its own button.
- **Pick which video plays.** With several videos in a session, right-click the video bar and pick Change Video, right-click a clip and pick Show This Clip's Video, or right-click the file in the Files panel and pick Use as the Session's Video. It lines up with its own sound.
- **Remove Video** is on the video bar's right-click menu. Deleting a video's clip takes away its sound and keeps the picture to cut against, and a message now says so.

**Recording**

- **Keep the sound from before Record.** Settings > Playback and Recording: off, or up to 30 seconds. It is off by default. Pull the clip's left edge out to hear what was kept.
- **A full disk no longer costs you the take.** What was recorded until then is kept, and a message tells you at once.
- **A crash during a take** leaves a file that opens, with all but the last second.
- **Autosave keeps working when the drive with your session goes away**, and tries again after 15 seconds when it fails.

**Sessions**

- Two things Save could lose are fixed: where a missing file was beside the session, and a MIDI instrument's side-chain and slot number.
- AAF and DAWproject files name the right version of the editor.

The guide has new pictures, and every menu it names was checked.
