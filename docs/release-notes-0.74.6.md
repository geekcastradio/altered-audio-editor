# Altered Audio Editor 0.74.6

The update window is fixed, and exports are safer.

## Fixed

- The update window was too narrow in 0.74.4 and 0.74.5: the rows overlapped and the Install button was cut off. It is wider and the rows no longer clip their text.
- Exports (mixdown, stems, selections, Batch Convert) are written to a temporary `.part` file and moved into place only when they finish. A failed or cancelled export no longer leaves half a file or replaces a good one.

## Inside

- A Rust copy of the Mask to Frequency Range box rules, checked against the TypeScript with a shared test file. The app does not use it yet.

- Fixed: the panel layout could revert to the default on start (the layout was saved while the window was still resizing).
