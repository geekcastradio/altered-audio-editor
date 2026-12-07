# Altered Audio Editor 0.74.5

Three new color settings for the Waveform editor, and the panel layout is written before the window closes.

## Added

- Settings > Appearance has three new colors: Waveform editor background, Selected area background and Waveform in selected area (#469). They are empty by default, so the theme colors apply. Export Theme and Import Theme carry them.

## Fixed

- Closing the window now writes the panel layout first, so a change made just before closing is kept (#470). If the layout still comes back as Default after this, please send the saved workspace file from the app's config folder.
