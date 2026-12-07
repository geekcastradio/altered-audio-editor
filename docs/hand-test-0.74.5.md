# Hand test for 0.74.5

1. Edit > Settings > Appearance: three new color rows (Waveform editor background, Selected area background, Waveform in selected area), each set to Theme.
2. Open an audio file in the Waveform editor. Set the editor background to a dark blue: the whole editing area changes.
3. Select a stretch of audio. Set the selected area background to a lighter color: the stretch shows it, with no white wash over it. Set the waveform in selected area to yellow: the wave inside the stretch is yellow, outside is unchanged.
4. Drag the selection edges and play through it. The colors follow the selection and nothing flickers.
5. Press Theme beside each row: the color goes back to the theme's. Switch between Dark, Light and Classic with the colors unset: no change from 0.74.4.
6. Export Theme, Reset the page, Import Theme: the three colors come back.
7. Drag a panel divider to change the layout, then close the app straight away. Reopen: the layout is kept. Repeat on Linux if you can.
