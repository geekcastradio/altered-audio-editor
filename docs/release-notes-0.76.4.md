# Altered Audio Editor 0.76.4

The last things the Rust interface did not have yet.

- **A video's audio tracks are listed under it** in the Files panel (issue 493), each with its title or language. Drag one to a track or double-click it. A clip plays that track of the video itself, so no copy is made and it is saved that way. They are there again when you open the session.
- **Sound from AVI, WMV and ASF files.** Windows decodes it, and a WAV in the cache folder is what you edit. Windows only.
- **Check Loudness starts with your region.** Until you pick one, the broadcast region comes from your computer's time zone. Nothing is sent anywhere.
- **A loading box, if you like one:** Settings > Appearance > Show a box while files load. It is off by default. It has the look of the other boxes, you can keep working behind it, and closing it leaves the loading alone.
