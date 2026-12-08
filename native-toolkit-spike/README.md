# Toolkit spike (egui and egui_dock)

Not shipped and not part of the app build. It answers one question: can a full Rust interface
handle what the app needs? Menus over a drawn waveform, docking, text and input methods, a long
list, a dial and a meter, a dialog and a context menu.

Run it on Windows from this folder with `cargo run --release`, or take the `.exe` from the
workflow run (Actions, Toolkit spike, the run, Artifacts). It writes `toolkit-spike.log` and
`toolkit-spike-layout.json` next to where you start it.

## What is in the window

- Menu bar: File, Edit, Window, Help. Open them while the waveform is behind them.
- Dock layout: Files, Effects and Text on the left, Waveform in the middle, Time Info and Levels
  on the right. Drag tabs to move or split them. Right-click a tab and choose Float this panel.
  Window > Save layout, Restore layout and Reset to default layout.
- Waveform: wheel to zoom at the pointer, drag to scroll, click to move the playhead, Space to play
  or stop (Space goes to a text field when one has focus).
- Files: 10,000 rows with a search box.
- Effects: a dial (drag, Ctrl fine, Shift coarse, double-click resets), a settings dialog, and a
  right-click menu.
- Text: a one-line field, a many-line field, text samples in six scripts, and a list of the input
  events the window receives.
- Levels: two bars that move at the frame rate.

## The checks, in order

1. Start it. Note how long it takes to show the window, and the memory in Task Manager.
2. Zoom and scroll the waveform fast and slow. Look at the frame time in Time Info.
3. Open each menu with the waveform behind it. Does it draw above, take the mouse, close cleanly?
4. Drag tabs, split, float one, save the layout, drag things about, restore it.
5. Type in both text fields. Select, copy, paste, undo (Ctrl+Z), Home and End.
6. Switch to the US International keyboard layout and type an accent (apostrophe then e).
   If you have a Japanese or Chinese input method, type with it and watch the Input events list.
7. Look at the text samples. Are Japanese, Chinese, Korean, Arabic and Hebrew shown? Arabic and
   Hebrew need joining and right-to-left order. egui does not do that, so expect it to be wrong.
8. Search the Files list. Scroll it fast.
9. Turn the dial. Open the dialog. Right-click the box.
10. Set Windows display scale to 125% and 150% and start it again. Waveform and text sharp, no shimmer?
11. Press Space and letters in different places. Do they go where they should?

## What to send back

`toolkit-spike.log`, a screenshot of anything that looks wrong, the graphics card (it is in the
log), the Windows display scale you tested, and the memory use and start time you saw.

## Second build (2026-12-08)

Text and input method events now also go to `toolkit-spike.log` (lines starting with `input:`), so a
test with an input method leaves a record even without a screenshot. Key presses stay on screen only.
