# Hand test: AVI and WMV sound (Windows)

AVI, WMV and ASF files open through the decoders built into Windows. Their sound is copied to a WAV in the cache (Streams folder) and that WAV is what the session uses.

1. File > Open an .avi that has sound (any codec Windows can play). A WAV named after the file appears in the Files panel and plays.
2. Do the same with a .wmv. The sound is there and the length matches the video.
3. Drag an .avi from Explorer into the window. Same result.
4. Open the same file twice. No second copy appears in the Streams folder (Settings > Cache).
5. Open an .avi with no sound track. A notice says it could not read the sound. Nothing is added.
6. Open an .avi whose sound uses a codec Windows lacks. A notice says it could not read the sound. The app stays responsive.
7. Edit > Clear Cache removes the copy once the file is no longer in use.

Not covered: the picture. The Video panel may or may not show AVI and WMV; note what it does.
