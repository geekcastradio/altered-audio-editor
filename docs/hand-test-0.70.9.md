# Hand test for 0.70.9

1. File > Remove Music from Files. Choose two short recordings (one with music under speech), keep the voice, pick a new folder. Both finish, two WAV files appear named "... Voice Only", the originals are unchanged.
2. Run it again into the same folder. The new files get a number instead of replacing the first ones.
3. Add a file that is not audio (rename a text file to .mp3) with a good one. The bad one is listed with a reason and the good one is still split.
4. Start a list of three and press Cancel on the progress card during the first. The notice says it stopped and the rest were not split.
5. Open any effect window for Hum Cut, Notch Filter, Band EQ (10) and Curve EQ. The Presets menu lists the new presets, and picking one moves the controls and the response graph.
6. Play a voice through Curve EQ "Steep Low Cut, 80 Hz" and Band EQ "Cut Rumble". The low end drops and nothing clicks.
