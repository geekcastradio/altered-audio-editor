# Hand test: 0.75.34

Use a copy of a real session. Turn on Edit > Settings > General > Experimental > Start the native interface instead of this one, and restart.

1. Sound: play, stop, pause. Change the output device and play again.
2. Record a minute on two tracks. Listen back.
3. Open a VST3 plug-in's window from a Voice Chain. Move a control while it plays.
4. Open a video session. Play for two minutes with Frame Decoder, then with System Player. Note any stop, and whether picture and sound stay together. Change Picture sharpness and hardware decoding in Settings > Video and play again.
5. Edit an episode for half an hour as you normally would. Note anything that is slow, missing or in the wrong place.
6. Switch to the Light theme (the sun at the right of the tool strip). Clips and waveforms are easy to read.
7. QuickPass: scan for silence, fix one, fix all, undo. Batch Convert: add three files, pick a chain, convert.
8. Add tracks until they go past the bottom. Each new one scrolls into view.
9. Export the session. Compare it with the same export from the normal view.
10. Save. The file is named "(native edit)" beside the original. Open it in the normal view: everything is there.
11. Put the normal view and the Rust interface side by side in two half-screen windows, with the same session, library and workspace. Note anything that is different.
12. Click the fx button above the track headers. Add an effect from a header, drag it to another slot, then onto another track. Undo each.
13. Pick a workspace you saved from the list at the top right. The panels are where you left them.
14. Settings > Audio Devices: pick another output, play. If you have an ASIO driver, pick ASIO, read its details, play, and go back to System.
15. Settings > Channel Routing: tick Mono, play, untick it.
16. Open each menu with nothing open, with a clip picked, and with a file in the Waveform editor. Greyed rows are the same as in the normal view.
17. Open a file in the Waveform editor with the spectrum on. Zoom in all the way with Ctrl and the wheel: the waveform is a clean line, then a line with a dot on each sample. Do the same on a clip in the Multitrack editor.
18. Open enough files to fill the Files panel. Scroll with the wheel and by dragging the bar. Make a dialog, the Mixer and Libraries scroll too.
19. Window > Loudness Match, in both interfaces: Measure, untick one, Apply, undo.
20. Open two sessions. There are no tabs over the Multitrack editor; click each in the Files panel. Tick Settings > Multitrack > Show a tab for each open session, and the tabs are there.
21. Open a session with an hour of audio on several tracks. In Task Manager, the editor's memory goes up and the Temp folder has no new files of a gigabyte. Play, jump around, cut and undo.
22. Pick a file in the Files panel that is on the timeline and press Delete. Try each answer, then undo.
23. Open Markers, Review and Takes from the Window menu so the tabs no longer fit. The one you picked shows whole; the rest are under the arrow.
24. With Music Mode on, double-click a MIDI clip. Add, move, stretch and delete notes, scroll with the bar, press Done, undo.
25. Open a video session. In the Video panel, Draw pictures with the graphics card is ticked. Untick it and tick it again: the video opens again. Colors are the same as before. Play for five minutes in the panel and in the large view, jump around, scrub, and stop: no black or green picture, and it stays with the sound. Do it with hardware decoding on and off, and with a vertical phone clip.
26. With both video ticks on, the Video panel says "graphics card decodes and draws". Play for five minutes, jump around and scrub. Turn on the playback log first and keep it.
27. Open an hour-long WAV. In Task Manager the program stays under about 400 MB. Play, cut, undo, and save over the file: it still sounds right, and so does undo.
28. Open an hour-long MP3 and close it again, three times over. Memory comes back down after each close.
29. Make a hundred edits in a large session. Memory hardly moves. Undo them all.
30. Open an hour-long MP3 in the Waveform editor. Memory stays under about 400 MB. Jump around while it plays: no gaps. Zoom all the way out with the spectrum on, while it plays: no gaps.
31. Settings > Cache and Files says 5 GB. Pick No limit, restart: it stays.
32. Drag an audio file from Explorer over the window, slowly: over Files, over the tracks, over Libraries. The place under the pointer has a dashed edge, and the file lands there.
33. Marker, clip and track colors, and the spectrum's two: pick one from the chart, type one, undo.
34. Without the mouse: Tab to a track's Mute, press Space, Tab on to Play. Open Settings and do the same. Press Space with nothing reached: it plays.
35. Turn on Narrator (Ctrl+Win+Enter) and Tab through the window and Settings. Each stop is read by name.
36. If you have a second monitor or scaling above 100 percent: move the window between them, close, and start again.
37. New session: put a phone video's sound under its picture, or an M4A beside the WAV it was made from. They line up.
38. Open an old session with M4A or video sound (a copy of it). It asks whether to move the clips. Leave them: it sounds as before. Save, open again: it does not ask. Open the old copy again, move them, undo.
39. File > Open an `.aaf` from your video editor, with its audio beside it. Tracks, clips and fades are where they were. Try one with the audio kept inside.
40. Scan plug-ins. Put a compressor plug-in with a side-chain input on the music track and pick the voice under Listen to. The music ducks when you talk.
41. Arm a track, switch Monitor Input on and add a plug-in to its Voice Chain. Record while you talk, with headphones: you hear the plug-in, and a control you move is heard at once. The recording has no gaps.
42. Fill two Soundboard pads. Play the session and press them, also twice quickly. You hear them at once. Stop: they are on a Soundboard track where you pressed them. Do the same while recording. Undo takes them away in one step.
43. If you have a pad controller: Edit > Controllers, give two buttons the actions Soundboard Pad 1 and 2, and do 42 with them.
44. If you have a MIDI keyboard: View > Music Mode, add a MIDI track, pick an instrument, press R and play. How long until you hear it? Record along with the metronome, play it back: the notes are where you played them.
45. Open an H.265 video from a phone, held upright, and one in MKV. Turn on the built-in decoder in Settings > Video and open them again. The picture stands up, and the sound opens.
46. Libraries: click the show's picture and choose another, then drop a picture on it. Undo takes each back. Close every bin and press the tiles button: the full bins open as tiles.
47. File > Export > Session Mixdown: pick Ogg Vorbis, then Opus. Export an episode with chapters each time and play it in another player. The chapters are there.
48. File > Export > Edit Lists: pick AAF. Open the file in Premiere Pro or Resolve. The clips sit where they do here, with their fades and gain.
49. The same with DAWproject, if you have a program that opens it.
50. Right-click a clip, Remove Music. The window opens with that clip.
51. In the Rust interface, reverse a clip with talking in it and play it, then export. It is backwards in both.
