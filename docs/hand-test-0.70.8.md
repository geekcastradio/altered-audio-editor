# Hand test for 0.70.8

Windows, with the 0.70.8 installer or portable zip (the separator program must sit next to the editor's .exe as `altered-separator.exe`).

1. Put a short clip with speech over music (30 to 60 seconds) on a track. Select it. Clip > Remove Music... opens a dialog. Without a model file it says what to do and offers two buttons.
2. Click Open Download Page. Your browser opens the model's page. Download `htdemucs.safetensors` (about 84 MB). Its licence is not clear: the author says it is for scientific purposes, not MIT like the code; decide whether your use is allowed.
3. Choose Model File... and pick it. The dialog moves on to the Keep choice. A wrong file (any other file, or a tiny one) says "That is not a .safetensors model file." or gives its size.
4. Keep: The voice. Click Remove Music. The progress card shows a percentage. The first run can sit at 0 for a while while the graphics card prepares (first run only). When it finishes, the clip plays with the music gone, and a "Music Removed" folder sits beside the session with the new file. The notice says to listen all the way through.
5. Undo. The original clip is back, with its music.
6. Repeat with Keep: The music. The voice is gone, the music stays.
7. Select two clips on different tracks and run it once. Both change; one undo puts both back.
8. Start it on a longer clip and press Cancel on the progress card. It stops, nothing changes, and the session is as before. Run it again and it works.
9. Lock a clip and select it with an unlocked one. The locked one is left alone and the notice says so.
10. Try it on an old episode, the real test: any music left under the voice, voice damage (watery or thin), and how long it takes on your graphics card. Report the clip length, the time taken and what you hear.

## Also in 0.70.8
1. Files panel: select a long file, press the preview play button and drag the seek bar. The sound jumps there. Drag it with the preview stopped: it starts from that spot.
2. Video panel: open a video, set "Video starts at (s)" to 5 with the playhead at 0. The panel explains that the video starts 5 s into the session. Move the playhead past 5 s and the picture shows.

If the separator says the model could not be loaded, check that the file is `htdemucs.safetensors` and not the 6-stem or fine-tuned one.
