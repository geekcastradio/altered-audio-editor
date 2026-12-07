# Hand test for 0.74.7

1. Load a video, play it in Multitrack, and click the ruler to move the playhead several times while it plays. The window keeps responding. Help > Show Log has no stall of more than a second or two in a row.
2. Open Help > Copy Bug Report Details after step 1. There is no `effect_update_depth_exceeded` entry.
3. Set Settings > Appearance > Interface size to 125%, open a long file in the Waveform editor and play it with Follow Playhead on. The waveform does not shimmer or flicker. Compare with 100%. Try 110% and 150% too.
4. Close a video (File > Close or remove the reference) while it plays. The window does not stop responding.
5. Close the app in the middle of an export, then start it again. No `.part` file is left beside the export.
