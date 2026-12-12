# Hand test 0.74.17

Cache, video streams and ASIO (needs Windows).

1. Open a video with two audio streams. Open each stream in the Waveform editor from the Files panel. Each copy is named by the stream title, and the picture stays with the stream.
2. Open the same stream again. No new copy is made.
3. Reverse a clip that uses the second stream. It plays the second stream, reversed. Do the same with a masked clip.
4. File > Open Recent: pick a video. It plays and is listed in Files.
5. Edit > Clear Cache: a notice says how much was freed. Open sessions and open Waveform files still play.
6. Settings > Cache > Clear Everything Not In Use: click twice. Files in use stay.
7. Close the app with "When the app closes" ticked. Open Settings > Cache after restart: the folder is small. Untick it, work, close: nothing is removed.
8. Record, save, reopen: the take plays (FLAC from 0.74.16). Undo after the save still works.
9. Settings > Audio: the ASIO driver list is there. Pick an ASIO device and play, then record.
