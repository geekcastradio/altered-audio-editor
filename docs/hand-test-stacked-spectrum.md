# Hand test: stacked left and right Spectrum views

Needs a stereo file with something different in each channel.

1. Open the file in the Waveform editor and show the Spectrum. Choose View > Stack Left and Right Spectrum. Two views appear, marked L on top and R below.
2. Open a mono file. The menu entry is greyed out with the reason "Needs a stereo file."
3. Box select in the L view. The box shows only there. Press Play: only the left channel is heard.
4. Press Remove. Only the left channel changes. The right channel looks the same. The History entry names the left channel. Undo takes it back.
5. Draw a lasso in the R view, then Repair. Only the right channel changes.
6. Draw a box in L, then draw one in R. The first box goes away.
7. Switch the stack off. One view returns and follows the L and R switches as before.
8. Brush and Spot Repair in each view, and drag the playhead line: it shows in both views.
