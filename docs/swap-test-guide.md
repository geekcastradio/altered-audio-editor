# Swap test guide (Windows)

For the project lead, 2026-12-21. This is how to try the four rules that can swap to the Rust
answer today, with the full app. Nothing here changes your sessions or settings files except the
two things named under each test. If a test goes wrong, close the program and start it normally:
the switch only lives in the window you started it from.

What a swap is, in one line: the app asks the Rust core for the answer instead of working it out
in TypeScript, and falls back to TypeScript if Rust cannot answer. You should see no difference
on screen. The test is that you see none, and that the log stays clean.

## 1. Get the build

The test build is one program file, not an installer. It is made by hand from the Actions tab.

1. Open https://github.com/geekcastradio/altered-audio-editor/actions/workflows/test-build.yml (a run for commit `d7b3687` was already started on 2026-12-21: https://github.com/geekcastradio/altered-audio-editor/actions/runs/50731706691 , so you can skip to step 3 if it is still within 7 days)
2. Press **Run workflow**, pick the branch `claude/epic-clarke-snnmhf`, press the green button.
3. Wait for the run to finish (about 20 to 30 minutes). Open it and download the artifact
   **aae-test-build-windows** from the bottom of the page. It is kept for 7 days.
4. Unzip it into a new empty folder, for example `C:\AAE-test`. You get `Altered Audio Editor.exe`,
   `BUILD.txt` (names the commit it was built from) and, if its build worked,
   `altered-audio-mcp.exe`.

Check `BUILD.txt` shows the newest commit of PR #671. If you started the run before the latest
push, run it again.

## 2. Start it with the swap on

Open PowerShell in that folder and run:

```powershell
$env:AAE_TWIN_CHECK = "swap"
& ".\Altered Audio Editor.exe"
```

Before you start it, close every other copy of the editor, including an installed one that may be
sitting in the tray. The program lets only one copy run: starting a second one just brings the
first one to the front and exits, so you would be looking at the old copy without the swap on. Check
Task Manager (Details tab) for `Altered Audio Editor.exe` and end it, or run
`Get-Process "Altered Audio Editor" -ErrorAction SilentlyContinue | Stop-Process` after saving your work.

Use the full path to the file you unzipped, so an installed copy is never started by mistake:

```powershell
cd C:\AAE-test
Get-Content .\BUILD.txt
$env:AAE_TWIN_CHECK = "swap"
& "C:\AAE-test\Altered Audio Editor.exe"
Get-Process "Altered Audio Editor" | Select-Object Path
```

The last line must print `C:\AAE-test\Altered Audio Editor.exe`. If it prints a path under
`Program Files` or `AppData`, an installed copy is the one running. `BUILD.txt` must name a commit
that starts with `d7b3687` or a newer one from the PR. The program's own version (0.75.14) is the
same for the test build and the installed release, so it cannot tell them apart.

Start it from that same PowerShell window every time you test. A normal start (double click) has
the switch off, which is also your way back.

If you only want to watch without swapping, use `"shadow"` instead of `"swap"`. Shadow keeps the
TypeScript answer and only logs differences.

## 3. The log: where it is and what clean means

- The file is `twin-parity.log` in the settings folder: `%APPDATA%\Altered Audio` on an installed
  or test-build copy, or `data\config` next to the program for a portable copy. Paste
  `%APPDATA%\Altered Audio` into Explorer's address bar to get there.
- Each line is one difference: time, rule name, what differs, and the input. The file stops at 1 MB.
- **Clean** means there is no `twin-parity.log`, or it exists and has no lines for the rule you
  just tried. Delete the file before each test run so old lines do not confuse you.
- A line that says **Rust could not answer** is not a wrong answer. It means the core did not know
  that rule. Report it, but it is not a fail of the Rust code.
- Limit to know about: the log only records differences. In swap mode a good answer leaves no
  trace, so an empty log does not prove the switch was on. To be sure, make sure you started the
  program from the PowerShell window where you set the variable, and use each feature a few times
  with different values. A follow-up to write one "swap is on" line at start is suggested at the end.

## 4. The four tests

Do them in this order. Close the program between tests 3 and 4.

### Test A: Normalize plan (Effects > Amplitude > Normalize...)

1. Open any audio file in the Waveform editor (File > Open, or drag one in).
2. Make sure you are in the **Waveform** editor (the Waveform button at the top left), not Multitrack.
   Normalize only appears for a file open in the Waveform editor. Then choose Effects > Amplitude >
   Normalize... (Amplitude is a submenu: rest the pointer on it, or click it, and its list opens to the side;
   Normalize... is the fourth item, under Amplify...). If the item is
   greyed out, open a file first.
3. Change the target a few times: type -1, -6, -16, and switch between Peak, Average level (RMS)
   and Loudness (LUFS). Tick and untick the per-side option.

On a long file the dialog now opens at once with "Measuring the file..." and fills in the level table
when the measurement is done (the measurement itself can take several seconds). Wait for it before
judging the plan.

What you should see: the dialog shows the same planned change as before, updates as you change the
target, and nothing flickers, blanks or stays on "working". The numbers you type stay as typed.

Pass: the dialog behaves as always and the log has no `normalize.plan` lines.
Fail: a blank or frozen dialog, a plan that looks wrong (for example a gain that does not change
with the target), or `normalize.plan` lines in the log. Copy the lines and tell me the values you
typed.

### Test B: Normalize History label (History panel)

Only Normalize makes this label, so Apply Voice Chain or other effects do not test it (their
History entries come from other code). Use Normalize for this test.

1. Still in the Normalize dialog, press OK with, for example, Loudness (LUFS) at -16.
2. Open the History panel (Window menu, History).

What you should see: a new top entry reading like `Normalize to -16.0 LUFS` (with `each side` after
Normalize if you ticked the per-side option; Average level adds `RMS` after the unit). Undo (Ctrl+Z)
removes it, Redo (Ctrl+Y) brings it back with the same label.

Pass: the label reads as above, Undo and Redo work, no `normalize.label` lines.
Fail: an empty or odd label, a label that differs from what you chose, or `normalize.label` lines.

### Test C: Network Library update notice

This one shows once, when the program starts. It needs a Network Library folder and a library on
your computer that holds items copied from it.

Setup, done once (use a throwaway folder, not your real shared one):
1. Edit > Settings > Network Library. Choose **Create a new one in a folder...** and make a new empty Network Library in a
   new folder, for example `C:\AAE-test\net`. Tick **When the editor starts, tell me if library
   items copied from the Network Library have newer versions**. Press OK.
2. In the Libraries panel, create or open a normal library of your own. Add a short sound to the
   Network Library (right-click an item > Add to Network Library), then in your own library choose
   **Pull from Network Library...** and pull that item in.
3. Now make the Network Library copy newer: change that item in the Network Library (replace or
   edit it through the Libraries panel with the Network Library open) so it is newer than your copy.
4. Close the program.

Test:
1. Start it again from PowerShell with the swap on (section 2).
2. Wait a few seconds after the window opens.

What you should see: one notice in the middle of the window, like
`1 item in <your library> has a newer version in the Network Library. Nothing changes until you
choose Update from Network Library in the Libraries panel.` With two or more libraries it says
`N libraries` instead of a name, and `items`/`have` instead of `item`/`has`.

Pass: the notice appears with the right counts and wording, and no `network.notice` lines.
Fail: no notice although you have a newer item (first check the setup, step 3), wrong counts or
wording, or `network.notice` lines. If nothing is newer, there should be no notice at all. That is
also a pass.

### Test D: Assistant reads (needs a real assistant, optional)

This one needs a program that speaks the open assistant protocol (Claude Desktop, for example) and
the companion `altered-audio-mcp.exe` from the test build folder. If the companion is missing from
the folder, its build failed in that run: skip this test and tell me.

1. Start the editor with the swap on (section 2) and open or create a session with a few tracks,
   clips and a marker.
2. Edit > Settings > MCP and Tools. Tick **Let an assistant read this session**. Leave the change
   option off. Press OK.
3. In the same page the dialog shows the companion's location and ready-made lines for your
   assistant. Press Copy and paste them into the assistant's settings as that page says. Restart
   the assistant if it asks.
4. Ask the assistant, one at a time: "What tracks does this session have?", "List the clips on the
   first track", "What markers are there?", "Where is the playhead and what is selected?", and "What
   does the History panel show?".

What you should see: answers that match the session on screen, with the same names, times and
counts. Loudness questions use a measurement and are not part of the swap, so skip them here.

Pass: every answer matches the screen and the log has no `assistant.read` lines.
Fail: an answer that is missing, wrong, or different from the screen, an error from the companion,
or `assistant.read` lines.

Nothing leaves the computer except what the assistant itself sends to its own service, which is the
reason the setting is off by default. Turn it off again when you are done.

## Menu delay note

If a menu is slow to open (more than a split second), open Help > Show Log right afterwards. This
build writes a line such as "The Amplitude menu took 4800 ms to appear." for any menu that took
more than 150 ms. Send me that line, and say whether it happened on the first hover or every time.

## 5. After the tests

- Send me, for each test: pass or fail, the build commit from `BUILD.txt`, and any lines from
  `twin-parity.log`.
- The other rules (settings search, stretch settings, marker follow and attach, theme) are shadow
  only today. To check them, start with `"shadow"` and use those features. They log differences but
  never change what you see.
- Suggested follow-up, not built: write one line to the log at start saying which mode is on, so a
  clean log can be told apart from a switch that was never on.
