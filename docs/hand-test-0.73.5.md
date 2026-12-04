# Hand test for 0.73.5

1. Open the Clip menu: there is one Remove Music item. Open the File menu: there is no Remove Music from Files item.
2. With no session open, choose Clip > Remove Music. The window opens with "Recordings from disk" picked and the clips choice greyed out.
3. If no model file is in place, the window says so. Click Open Settings > Music Remover: Settings opens on that page with the Demucs card, "Needs its file", the licence line and the download and choose buttons. Choose the model file: the card says "In place".
4. Close Settings and open Remove Music again. The window names the model with a Change in Settings link. Pick Recordings from disk, click Choose Recordings, pick a short file, click Remove Music and pick a folder: the new file is made and your original is unchanged.
5. Open a session, select a clip and open Remove Music: "The selected clips" is picked by default. Run it on a short clip: it is swapped for a copy and one undo puts it back.
6. In Settings, type "model file" in the search box: Music Remover is listed.
7. On Linux: turn on Follow Smooth, play a long session and watch the waveform and ruler. They should not flicker. Tell us if they still do.
