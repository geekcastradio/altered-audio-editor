# Native interface test guide (Windows laptop)

For the project lead, 2026-12-21. The native window is the Rust copy of the interface, drawn with
the graphics card instead of the web view. It is a preview: it looks like the web interface and
reacts to the pointer and keys, but most buttons only change what the window shows. It is not part
of the app, the app does not start it unless asked, and the web interface stays the default.

## Get it

1. On the pull request (#671), open the check "Native interface window" for the newest commit and
   press its run link. Download the artifact **aae-native-window-windows** from the bottom of the run
   page. It holds `aae-native.exe` (about 7 MB).
2. Unzip it into any folder, for example `C:\AAE-native`.

## Start it

In PowerShell in that folder:

```powershell
.\aae-native.exe                                   # the Waveform editor with a made up file
.\aae-native.exe --file "C:\path\to\a-recording.mp3"   # a real file in the Waveform editor
.\aae-native.exe --session "C:\path\to\a-session.altaudio"   # a real session in the Multitrack view
.\aae-native.exe --empty                           # the empty workspace
```

A real file is read with the app's own decoder, so any file the app opens works. The first start on
a long file builds its peaks (a few seconds for 22 minutes) before the window appears. A clip whose
file cannot be read draws the made up waveform, and the reason is printed in the PowerShell window.

## Keys and mouse

| What | How |
| --- | --- |
| Switch scene | the Waveform and Multitrack switch at the top left, the Editor and Mixer tabs of the middle panel, or View > Waveform Editor / Multitrack Editor and Window > Mixer |
| Shortcuts | the shortcuts the menus show work: a press chooses the matching menu item if it is on (it opens its dialog, or only notes the choice in the status line) |
| Close | `Esc` closes an open menu or dialog first; with none open, it closes the window |
| Play and pause | `Space`, or the transport buttons (no sound; the playhead moves) |
| Waveform editor | press puts the playhead, drag selects, wheel zooms around the pointer, `=` and `-` zoom, arrows scroll, `Home` and `End` jump |
| Multitrack | click a header or lane to select the track, a clip to select it, the ruler to move the playhead, M S R buttons to toggle |
| Mixer | M S R buttons toggle, drag a fader to change the volume |
| Editing (Multitrack) | drag a clip to move it, `Delete` removes the selected clip, `Ctrl+K` cuts the clip under the playhead in two, `Ctrl+Z` undoes, `Ctrl+Y` or `Ctrl+Shift+Z` redoes (the status line names what was undone). The edits change the window's copy only: nothing is saved |
| Menus | click a menu name, move along the bar to switch, rest on a row with an arrow for its submenu, click an item |
| Right-click | a clip, a track header, empty lane space, the ruler, the Files row |
| Dialogs | choose a menu item that opens one (for example Effects > Amplitude > Normalize...); a button, a press outside, or `Esc` closes it; the Settings dialog's page list switches pages |

## What to check against the web interface

Open the same thing in the web interface (or the test build) and look at the native window next to
it. Differences are expected in these places and are listed in `docs/decisions.md`:

- Text edges and weights look a little different (the pictures match about 90% of pixels exactly,
  and about 94% within a small colour step).
- Menus and dialogs: choosing an item that does work (Normalize, Save...) only closes the menu or
  dialog. Fields in dialogs cannot be edited yet.
- The Spectrum and Pitch views, fades, envelopes, markers, sound and recording are not built.
- The Voice Chain, Libraries and Files panels show their look but only a few things react.

Please tell me what looks wrong, with a screenshot of the web interface in the same state next to
it. The window's own size can be changed freely; the layout stretches the middle the way the web
one does.

## What the native interface is not yet

It does not play sound, record, save, or change files. Nothing it does can damage a file or a
session: it only reads them. If a file or session fails to open, the window starts with the made up
data and PowerShell shows why.

## Files panel

Drag an audio file onto the native window: it is added to the Files list and opens in the Waveform editor. Click a row to select it, double-click to open it.

In any dialog, click a check box or radio button to change it, and click or drag a range. The values are not applied or saved yet.

In a dialog, click a drop-down to open its list and click an option. Click a text box and type; Backspace removes a letter. Nothing is applied or saved yet.

## History panel

Choose Window > History. A History tab joins the left bottom group. Make an edit (delete a clip with Delete, or drag one), then click a row to jump back or forward to that point. Choose Window > History again to hide the tab.

## Left bottom tabs

Click Voice Chain, Batch Convert or QuickPass at the left bottom to switch. The Batch Convert and QuickPass bodies are pictures of the web ones; nothing in them reacts yet.

## Sound

The Windows window build plays audio. Start it with `--file <audio file>` or drop a file on it, then press Space or the Play button: the file plays and the playhead follows. With `--session <file.altaudio>` the Multitrack clips whose files can be read play at their places; M and S on the track headers mute and solo them, and the sound follows at once. If nothing is heard, the log line "No sound: ..." at start says why.

## Editing a file

Open a file (`--file` or drop it on the window), drag across the waveform to select, then use Edit > Delete Selection, Crop or Silence, or Effects > Amplitude > Fade In and Fade Out, and play it to hear the edit. Effects > Amplitude > Amplify... takes the dB in its box and applies it to the selection or the whole file. Edit > Undo and the History panel step back and forward. File > Save Audio As... writes the edited audio to the folder shown (type your own folder in the Location box) as a WAV; the status line at the bottom says where it went.

## What to try in the Windows window build (2026-12-21)

Start `aae-native.exe` by its full path (a copy of the app that is installed can swallow it). Add `--file C:\path\voice.wav` to open a file, or `--session C:\path\show.altaudio` to open a session. File > Open and dropping files on the window work too. While a file is opening the status line says "Opening ...".

Sound: Space, or the Play button, plays; the playhead follows the sound; M and S on a track mute and solo it and you hear that at once. If you hear nothing, start it from a terminal and read the first lines ("No sound: ...").

Edit a file (Waveform editor): drag across the wave to select, then Edit > Delete Selection, Crop, Silence, Cut, Copy and Paste (Ctrl+X, Ctrl+C, Ctrl+V at the playhead); Effects > Amplitude > Fade In, Fade Out, Amplify... and Normalize...; Effects > Invert, Reverse; Effects > Pitch and Time > Stretch Selection or File.... Any other item in the Effects menu that is one of the app's own effects (Hum Cut, Speech Leveler, Limiter, Noise Reducer, Speech Denoiser, Echo, and the rest) opens a settings box: move the sliders, press Apply, and it runs over the selection (or the whole file). Each is one Undo step, shown in the History panel (Window > History).

Multitrack: drop an audio file on a track to put it there; select a clip and use any effect item to run it on that clip; the R button arms a track so Record puts the take there; File > Check Loudness... > Measure measures the mix; File > Export > Session Mixdown... writes it as a WAV (type the folder in the Location box first).

Saving: File > Save Audio As... writes the edited file as a 32-bit float WAV (type the folder in the Location box). In the Multitrack editor, File > Save writes "<name> (native edit).altaudio" next to the session. It refuses, naming the clip, when a clip was made in the window. Open that copy in the web app and check it before trusting it.

Known gaps are in `docs/native-working-features.md` (what works) and the last entries of `docs/decisions.md`.
