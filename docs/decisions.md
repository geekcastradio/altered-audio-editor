# Decisions log

Newest first. Each entry: date, decision, reason.

## 2026-10-26: Hearing effects while recording, ASIO monitoring, and progress when applying a chain

Decision: three fixes from the same user report.

- **Input monitoring on ASIO.** The monitor used the output picked in Settings. With ASIO, that can belong to another driver than the input, and ASIO opens one driver at a time, so monitoring started silently and the player heard nothing. It now plays on the input's own driver. We could not test ASIO ourselves, so this is the likely cause and the first thing to check if it still does not work.
- **Effects while monitoring.** A monitored track is heard through the built-in effects in its Voice Chain, with its gains and mix. VST3 plug-ins are left out on purpose: they run in another process and their delay would be heard, which makes it harder to play or speak. Effects that listen to another track are left out too. The chain is read when monitoring starts, so a change made while recording is heard the next time monitoring starts. The recording itself is always the clean input; effects are never recorded in.
- **Waveform editor.** A new setting, Hear the input while recording in the Waveform editor (Settings > Playback and Recording), off by default so a speaker cannot feed back into the microphone. When on, the file's Voice Chain is heard the same way.
- **Apply Voice Chain** shows progress, the time left (once it is 5 percent through) and a Cancel button. Cancel leaves the file as it was. It was only a busy cursor before, which looked frozen with slow plug-ins.

## 2026-10-26: ASIO device lists that come back empty

Decision: when ASIO is chosen and its drivers are installed but a device lookup finds nothing, ask again, and give the user a way to ask again.

- A user reported the ASIO choices disappearing after a plug-in failed to load, and again when the app was started right after an update; restarting fixed both. An ASIO driver opens for one program at a time, so a lookup made while an earlier run or a failed plug-in still holds the driver comes back empty. We could not reproduce it ourselves, so this is the likeliest cause, not a proven one.
- The lookup now retries up to four times, 0.4 seconds apart, but only for ASIO, and only when the registry shows drivers are installed. The system driver is looked up once, as before.
- Settings tries twice more by itself, then shows a note and a Refresh Devices button.

## 2026-10-26: Delay presets

Decision: four built-in single-effect presets for Delay and Echo, in a new "Delay" group in the Voice Chain preset list: Slapback Echo, Podcast Room Echo, Ping-Pong Echo and Long Dark Echo.

- Each adds one Delay and Echo slot, like the other single-effect groups, and leaves the rest of the chain alone.
- Our own starting points, tuned for spoken word: short and quiet for the room feel, longer and darker for effect. A pack of presets copied from another project was not taken, so every setting here is one we chose.

## 2026-10-26: Delay and Echo, and Hide All Effect Windows

Decision: the first delay effect, and the Effects menu's Hide All Effect Windows.

- **Delay and Echo** (Effects > Delay and Reverb). Delay time (1 ms to 2 s), Feedback (up to 95%), Tone (a low-pass on the repeats, so they darken as they fade), Echo level and Ping-pong (the repeats cross between left and right). The dry sound always passes at full level and the echo adds to it, so Echo level is the only blend control and the Voice Chain's own Mix still works on top. It adds no latency. Changing the delay time while playing, or with automation, glides to the new time over about 40 ms and bends the repeats like tape instead of clicking. It sits in "Time and Pitch" for color in the Voice Chain; a Reverb entry is still to come.
- **Hide All Effect Windows.** Closes the floating settings window and asks any open plug-in window to close. It takes no setting and does nothing else. Reason: plug-in windows pile up while mixing and Escape only closes the one with focus.

## 2026-10-26: Split Channels to Tracks, Capture Noise Print, and export at a loudness

Decision: three podcast and Audition-parity features that finish the multichannel work and the Restoration tools.

- **Split Channels to Tracks** (Clip menu). A clip of a file with two or more channels becomes one stereo track per channel, right under its track, each playing only that channel the way the original clip played it (its Source Channels, or the default fold-down). With every new track on, the mix sounds as the original did, so the LFE track starts muted, because the default fold-down leaves it out. The original clips are muted, not removed, and the whole thing is one undoable step. Reason: editing or processing one channel of a multichannel recording meant working inside the Source Channels grid. Choice: stereo tracks with a channel mix instead of mono tracks with a pan, so the sound stays exactly the same and nothing depends on the pan law. Effects and automation on the original clip are not copied.
- **Capture Noise Print** (Effects menu, Shift+P). Learns the noise in the time selection and puts it on a Noise Print Reducer in the Voice Chain of the selected clip or track (the one already there is updated), as one undoable step. It uses the same learning the Voice Chain's Learn button uses; the menu item was marked "Not built yet" and the command already existed. Reason: Audition's workflow is select the noise, capture, then reduce.
- **Export at a loudness** (File > Export > Mixdown > Loudness). The export can bring the file to a Check Loudness target (podcast -16 or -19 LUFS, louder platforms, broadcast, custom). The mix is measured first with the same render, then written with one fixed gain that never takes true peaks past the target's limit, so a mix with high peaks can end up a little quieter than the target. The session is not changed. A 3D Space speaker bed is written as mixed. Reason: Loudness Match changes the session's gains, and a podcaster just wants the file at -16. Choice: a fixed gain, not a limiter, so the sound is untouched; limiting the voice first is still the way to a louder file.

## 2026-10-26: Second Audiform batch (0.3.5)

Decision: three more of nwh212's feature commits are taken by cherry-pick (`32a69ed`, `6f1b01c`, `2aaaf8f`) and one more (`8731249`, phase-locked time stretch). Four commits were weighed and not taken as they stood.

- **Taken.** Dragging the playhead follows the pointer smoothly and playback jumps there on release. Automation lanes resize by dragging their bottom edge (kept with the session, undoable). The automation picker groups each effect's controls under it, and plug-ins the scan could not read show their controls once running. Time stretch uses a phase-locked phase vocoder (clearer chords and voices, sharp attacks, stable stereo) for playback and export.
- **Not taken: fade shapes (`0cc9e3e`).** It would drop Logarithmic and make Straight the default, changing every new fade. We keep S curve, Straight and Logarithmic with S curve first. Drag-to-bend can be added on top later.
- **Not taken: effect presets (`3a37f79`).** The commit mixes presets with Moonlight theme art and rewrites the plug-in host, session ops and the Voice Chain panel we rebuilt in 0.3.1. Presets will be built here against our code, using the commit as a reference. `push_states` and plug-in `set_state` come with that work.
- **Held back from the first pass.** The installer firewall change (`b0788b9`) waits until we know why it needs the rule. Effects (Notch, Convolution Reverb, EQ family) come one at a time, with their own tests.

## 2026-10-26: Multichannel files and Channel Routing, taken from Audiform

Decision: four feature commits by nwh212 (Broman) from his fork, Audiform, are merged here by cherry-pick (`932e944`, `c860b62`, `b65448d`, `608384c`). Audiform's name, brand, credits, FX Chain wording and panel looks are not taken. The rules for deciding are in `docs/audiform-intake.md`.

- **Record is Shift+Space** (Audition's shortcut), and the old rule that pulled the view back to the playhead is gone. Follow Playhead alone pages the view.
- **Source Channels.** A file of more than two channels (5.1, 7.1.4, a multi-track recorder's file) keeps every channel. Its clips draw one named row per channel and the waveform cache keeps up to 64. Properties gets a grid with a Left and a Right amount for each channel, presets (standard fold-down, with the LFE, one pair, one channel, mono sum, swapped), a polarity flip and Reset; one undoable step, applied to every selected clip whose file has the same channels. The default fold-down plays the fronts straight, the center and surrounds 3 dB down, and leaves the LFE out. The section appears only when a selected clip's file has more than two channels, so mono and stereo clips look as before (a change from Audiform). New session fields are optional, so older versions drop them on save.
- **Channel Routing** (Edit > Settings) picks the outputs the stereo mix plays on and an output for each speaker name of a 3D Space layout. 3D Space's Listen menu gains Speakers (each on its own output). The device opens in its default setting when that has enough outputs, otherwise in its widest at the same rate.
- **Multichannel files in the Waveform editor.** One named lane and on/off button per channel; edits that render audio (Apply chain, Stretch, Reverse, Invert, spectral Remove and Repair, edits limited to some channels) work a pair of channels at a time and write every channel back; Save writes a multichannel WAV in chunks; FLAC and MP3 are refused for such files with a message.
- **Not taken yet:** each channel of a multichannel clip playing from its own 3D speaker (`fab9bf3`). It needs a multi-output setup to test.
- **Untested on hardware at merge:** Channel Routing with real multi-output interfaces and the Speakers listen mode. Plain stereo playback, recording and mixdown must be checked against 0.3.x before release, because the change rewrites part of the playback core.
- **Credit:** the work is nwh212's, under `CLA.md`; the commits keep him as author.

## 2026-10-25: In-app updates built (0.3.1)

Decision: Help > Check for Updates now checks, and offers Install and Restart. An optional weekly check (Settings > Privacy, off by default) shows one line when a newer version exists. Plan from 2026-10-14 followed: the Tauri updater reads a signed `latest.json` from `releases/latest/download/`; nothing is sent about the user; nothing installs without a click.

- **Releases are now published as normal releases, not pre-release.** GitHub's "latest" skips pre-releases, so the updater would find nothing. Chosen over hosting `latest.json` on thegcrn.com (extra manual step each release) and a bot-committed pointer (more CI plumbing). The README still says the software is pre-release.
- **Signing.** The Windows installer is signed with the project's update key in the Release workflow (secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`); the public key is in `tauri.conf.json`. Losing the private key means installed copies can no longer update and must be reinstalled by hand, so it is backed up outside the repo. Signing is switched on in CI by `src-tauri/tauri.updater.conf.json`, so ordinary builds need no key.
- **Windows installer only.** The portable zip, Linux and macOS get the release page instead (`uninstall.exe` beside the program marks an installer copy).
- **Privacy guard** now allows the updater plugin and requires its endpoint to be this project's GitHub releases and the public key to be set. `PRIVACY.md`, the Settings text and About were updated to match.
- **Unsaved work.** Install runs the same unsaved-work questions as File > Exit before restarting.

## 2026-10-25: PR #11 merged as 0.3.0, with every music tool behind Music Mode

Decision: nwh212's second pull request (#11: spectral EQ, MIDI tracks and the piano roll, the Amp Model effect, the metronome and tempo strip, Bars and Beats, 3D Space and more) is merged by us into `main` as 0.3.0. All the music tools sit behind **View > Music Mode** (off by default, an app-wide setting) and a separate **Music** workspace. The Default, Podcast and Voiceover layouts and menus are unchanged.

- **Gated by Music Mode:** the metronome and its track, the Tempo strip, Bars and Beats as a time format, the Amp Model effect in the Voice Chain menu, MIDI tracks (Add Tracks and the multitrack menu) and the piano roll. Turning Music Mode off also turns the metronome off. Opening the Music workspace turns Music Mode on.
- **Music workspace:** Editor with the Mixer behind it, Properties on the right, Levels and Time Info below, Files and Voice Chain on the left. It is a Window > Workspace entry like the others.
- **3D Space** stays its own panel, opened from the Window menu. It is in no built-in layout.
- **Why:** the app is a podcast and voiceover editor first. Music tools should be there for people who want them and invisible for people who do not. Future music features go behind the same switch.
- **Known limits at release:** MIDI, the Amp Model, real VST3 plug-ins, buses and 3D Space have had little hardware testing. Sessions saved by 0.3.0 may carry new optional fields (space, MIDI data, tempo changes, automation display); 0.2.0 and older drop them when they save. Plug-in class ids are stored per platform, so a session using a VST3 plug-in may need the plug-in re-picked on another operating system.
- **Process note:** the pull request was large and mixed several features. We merged it anyway after review. Asked of contributors from now on: smaller pull requests, one feature each, and anything that changes menus or layouts is discussed first.
- **Credits:** the Amp Model loads Neural Amp Modeler captures; NeuralAmpModelerCore (MIT) is credited in `ATTRIBUTION.md`. Rule kept: ask the project lead before porting more than one algorithm into a release.
- **Housekeeping fixes in the merge:** clippy `as_chunks` lints, platform-specific VST3 id byte order in tests (looked up by name), and a variable renamed in `amp.rs` so the private-term check passes.

## 2026-10-24: first outside contributor, and how his agreement is recorded

Decision: nwh212 (Discord: Broman) is the project's first outside contributor, listed in `CONTRIBUTORS.md`. On Discord on 2026-10-24 he wrote that he has read `CLA.md` and agrees to it for his pull request and his future contributions, licensed under GPL v3.0 or later as `CLA.md` describes. His work (MIDI tracks and the piano roll, plug-in hosting in a separate process, buses, sends and sidechain, the Phase Wheel and Properties panels, session import fixes) is merged on the `next` branch.
Reason: the agreement bot is the normal way to agree, but he agreed in writing before the merge. A screenshot of the message is kept in the private `private/cla-records/` folder (never committed). For the public record, `CONTRIBUTORS.md` names the agreement. Ask him to also confirm in a comment on the pull request so the agreement lives on GitHub too.

## 2026-10-14: Formats in and out, Batch Convert, Export Mixdown dialog, per-speaker tracks, system audio, bulk trim, track meters

Decision:
- Opening: Opus (`.opus`, Ogg Opus) now decodes through the pure-Rust `opus-decoder` crate (MIT or Apache-2.0), wrapped as a decoder in our codec registry. Checked against every format a common call recorder exports: FLAC, WAV (16-bit, 8-bit, MS and IMA ADPCM), AAC (M4A), ALAC, Ogg Vorbis, Ogg FLAC and Opus open. HE-AAC does not: the decoder handles AAC-LC only. Audacity 3 projects (`.aup3`) are a possible later import.
- Writing: one encoder module writes WAV (16, 24, 32-bit float), FLAC (16, 24; pure-Rust `flacenc`, Apache-2.0, streamed frame by frame so long episodes never sit in memory) and MP3 (LAME 3.100 through `mp3lame-encoder`, LGPL, built from source; constant 32 to 320 kbps or variable quality 0 to 9). It converts channels and sample rate on the way, keeping the exact length. Mixdowns, Batch Convert and Waveform saves all use it.
- Waveform editor: FLAC and MP3 files save in place in their own format (no conversion needed). Saving an MP3 in place, or Save As to MP3, warns that MP3 re-encoding loses quality. Formats we can read but not write (M4A, Ogg, Opus) go through Save As. Save As offers WAV, FLAC and MP3.
- File > Export > Session Mixdown opens our Export Mixdown dialog: what to mix (whole session, time selection, selected clips), name and folder, format, sample rate, channels, bit depth or MP3 bit rate, a summary of what the file will be with its rough size, and "Add the file to the Files panel". It remembers the last format and folder and asks before replacing a file. Include markers and metadata is shown disabled until metadata export exists.
- Batch Convert panel (the left column tab): a list of files (Add Files, Add Folder, add the Files panel's selection, or drop files, folders or zips), naming with text before and after the name, output next to each original or into one folder, Replace existing files, the same format controls, and Remove finished files from the list. Converts one file at a time on a worker; each row shows progress, Done, or why it failed, and the rest carry on. Stop discards only the file in progress. Every file is written under a temporary name and moved into place when complete, so a stopped or failed file never leaves a partial file and converting a file onto itself is safe. Rows that would write the same file, or replace their own source without Replace on, are flagged and skipped.
- Multitrack > Insert Files as Tracks: each file goes on its own new track at the session start, named after the file without a leading speaker number ("1-name.flac" becomes "name"). Zips (a call recorder's per-speaker download) are extracted into a folder beside the zip first; only audio is extracted, every file lands directly in that folder, entries with paths that climb out are skipped. Importing or dropping a zip anywhere does the same. Insert Selected Files as Tracks does it for the Files panel's selection.
- Recording a call: there is no direct link to any chat service (that would need an account and the network, which the privacy rules rule out). Instead, on Windows each output device is offered as an input named "System audio: device", recording what the computer plays (the call) while mics record on their own tracks. Windows sends nothing while the output is silent, so the recorder pads silence by the clock to keep the take in sync.
- Edge trims on a selected clip trim every selected clip by the same amount (the grabbed clip snaps; each clip stops at its own limits), as one undo step. Trim cursors are a bracket with an arrow.
- Track meters: left and right bars, green to -12 dB, yellow to -3 dB, red above, with a held peak line and a clip light per channel. Clip lights (track and Levels panel) stay lit after stopping until clicked.
- CI uses actions/checkout and actions/setup-node v5 (Node 24).

Reason: the project lead's shows record calls as per-speaker FLAC, edit in WAV and publish MP3; this removes the conversion steps around that and makes multi-speaker imports one action. The dialogs and panels follow the common behaviors of these tools; their layout, wording and names are our own.

## 2026-10-14: Track layout pass: collapse, resize, track scrollbar, meters, box select, live recording

Decision:
- Each track header has a collapse arrow (folds the track to its name row; saved as `collapsed`, left out of files when off) and a resize edge at the bottom (drag; one undoable step).
- A track scrollbar on the right of the lanes shows each track's color. Drag the thumb to scroll; drag either end of the thumb to make every track taller or shorter.
- A Zoom Out Full button at the end of the overview bar fits the whole session across and every track into the lanes' height. The overview window has a clearer border and grips on both ends.
- With the Move tool, dragging empty space draws a dashed box that selects the clips it touches (Shift adds); a click still moves the playhead. The Time Selection tool keeps the full-height time selection.
- A slim vertical meter sits at the right edge of each header: the input level while the track is armed (inputs open for metering as soon as a track is armed, without recording), playback level otherwise. While recording, each take draws its waveform on its track as it arrives.
- Razor tool: a razor blade cursor, and the cut line also marked in the ruler. Clips get a subtle raised edge; alternate lane shading is stronger.
- Volume and pan dials are larger with small symbols. The automation menu lists Off, Read, Write, Latch and Touch; only Read can be chosen until automation arrives (P5).
- The Editor tab names what it shows: "Editor - session name" (with a star when unsaved), or the file open in the Waveform editor.

Reason: long sessions with many tracks need folding, sizing and a way to see and reach every track; recording needs a level before and while you record. The look follows our own design; only the behaviors are common practice.

## 2026-10-14: Recording v1, spectral tools, pitch view, double-click to edit

Decision:
- Recording (moved up from P4 at the project lead's request): Record in the transport bar or the Multitrack menu. Every armed track records the input picked on its header into its own 32-bit float WAV, starting at the playhead, while the rest of the session plays. With no track armed, the selected track is armed. Takes go in a Recordings folder next to the saved session, or the app's cache folder until the session is saved. On stop, each take becomes a clip on its track and shows in the Files panel, as one undoable step. In the Waveform editor, Record inserts the take into the file at the playhead.
- Recording engine: one thread per input device. The device callback only copies samples into a lock-free ring buffer (two seconds deep); the same thread writes each track's channels to disk every 10 ms. Input strings from the picker ("Mono: device 1", "Stereo: device 1-2") route channels; a missing device gives a plain error.
- Not yet: input monitoring through the app, latency compensation, punch-in, metronome. The Monitor button saves its setting now.
- Audio Hardware... in the input picker opens the system's own sound settings (Windows Sound settings; pavucontrol or the desktop's sound panel on Linux; System Settings on macOS). It starts a local settings app only.
- Tool strip: Spectrum and Pitch view toggles, then Move, Razor, Slip, Time Selection, then four spectral tools: Box Select, Lasso Select, Brush Select (with a size slider) and Spot Repair. Spectral tools work in the Waveform editor; choosing one turns the spectrum on. Shift adds to a selection. The Slip icon now shows a clip with arrows so it reads clearly.
- Spectral selections are shapes in time and frequency. For an edit, the interface turns them into a grid of weights and the core applies Reduce, Remove or Repair inside it with softened edges. Repair fills each frequency band from the level just before and after the area, keeping the original phase; Spot Repair runs it as soon as the stroke ends.
- Pitch view draws the fundamental frequency (60 Hz to 1 kHz, difference-function method on audio low-passed at 1.1 kHz and thinned to about 11 kHz) over the spectrum; with the spectrum off, the spectrum stays as a dim backdrop. The line breaks at octave jumps.
- The waveform and spectrum share the Waveform editor with a draggable divider.
- Double-clicking a clip in the Multitrack (Move or Slip tool) opens its file in the Waveform editor.

Reason: recording a single host or a voiceover directly is basic to the job, and the spectral tools cover the repairs editors reach for most (clicks, coughs, whistles, phone buzz) without a separate app. Names are our own and describe what each tool does.

## 2026-10-14: Spectrum view v1, host profile names

Decision:
- Waveform editor: a Spectrum button (and View > Show Spectrum) shows frequencies over time under the waveform. Log frequency axis from 30 Hz to Nyquist, 2048-point frames, colors from near black through indigo, teal and amber to warm white over 100 dB. It renders the edit list, so it shows exactly what plays. The view covers up to 20 minutes at once; zoom in for longer files.
- Drag a rectangle on the spectrum to select an area of time and frequency. Effects > Spectrum (and a small bar over the selection) offers Reduce Selected Area 12 dB, Reduce Selected Area 24 dB and Remove Selected Area. The core cuts the stretch into overlapping frames, scales the bins inside the rectangle with soft edges, and rebuilds it; outside the rectangle the audio comes back unchanged. The changed stretch is written to a new file in the app's cache folder and swapped into the edit list as one undoable step. Saving renders it into the file as usual.
- Next for spectral editing: lasso and brush selections, and healing that fills a selection from the audio around it.
- Built-in host profiles are named for what they are: Close Mic (-14 dB), Standard Mic (-20 dB), Remote Guest (-30 dB, telephone EQ, heavier noise reduction).

Reason: removing a single sound (a whistle, a phone buzz, a chair squeak) without touching the voice under it is a common repair. A first testable version lets people try it early. Profile names should say what each one is for.

## 2026-10-14: Track header controls, timeline toggles, interface font, public repo cleanup

Decision:
- Track headers are their own raised panel, a step lighter than the lanes, with a dark gutter between the header column and the lanes and under each track. Headers are 214 px wide.
- Each header: drag grip, name, Mute, Solo, Arm and Monitor Input; round Volume and Pan dials (drag up or right, Shift for fine, double-click to reset); Invert Polarity, which flips the track's gain sign in playback and mixdown (stored as `polarity_inverted`, left out of files when off, so old files are unchanged); an input picker listing Default, None, every mono channel and stereo pair of the computer's audio inputs (names only, nothing is opened); and an automation mode menu shown disabled until track automation (P5). Rows hide on short tracks.
- Timeline toggles beside the header view strip: Metronome (disabled until P4), Follow Playhead (pages the lanes during playback, on by default, saved), Snapping (the existing setting) and Add Cue Marker. The sample rate moved to the editor toolbar.
- Interface font: Source Sans 3 (SIL Open Font License), bundled through `@fontsource/source-sans-3`, Latin regular and semibold only. Base size 13 px. Nothing loads from the network. Credited in ATTRIBUTION.md.
- Public repo cleanup before the first public release: personal names, private presets, notes about reference material and other products' feature names were removed from tracked files. Private notes live in `CLAUDE.local.md` and the gitignored `private/` folder. The repo history restarts from a clean first commit.

Reason: dense headers need to read as separate from the lanes and from each other, and the controls an editor reaches for most (input, monitor, polarity, dials) belong on the track. An open humanist font reads well at small sizes. The public repo should carry only original, shareable material.

## 2026-10-14: Track separation, Loop Playback, Skip Selection, Files preview, app icon, README previews

Decision:
- Multitrack lanes: a 3 px dark break under every track, alternating row shades, and a clearly lighter shade across the whole selected track (header and lane). Each header has a 5 px color strip in the track's color; tracks with no color take the clip palette by row, and their clips do too.
- Loop Playback (transport bar) repeats the time selection; Skip Selection plays around it, so a cut can be heard before it is made. They are one setting with three states (normal, loop, skip), saved between runs. The renderer jumps at the boundary, sample-accurate, with no fade at the seam. Starting inside a skipped range starts after it; starting after a loop plays straight on. Changing the mode while playing restarts from the same spot.
- Zoom row: Zoom In/Out Amplitude now in the Multitrack too (display only, up to 16x; Alt + wheel as in the Waveform editor), plus Taller and Shorter Tracks, which change every track's height in one undoable step.
- Above the track headers: a header view strip. Mix (the current controls) is the only view built; Inputs/Outputs, Effects, Sends and EQ show disabled with the phase that builds them (P4, P5).
- Files panel: Play/Stop Preview, Loop Preview and Auto-Play (preview a file when selected) under the list. Loop and Auto-Play are saved. No Space shortcut was added to the Files list, because new shortcuts need the project lead's approval; Libraries already has one.
- Voice Chain items (Clip vs Track Effects, the presets row, input and output trim) are logged for P5, not built now.
- App icon: `npx tauri icon brand/icon/icon-1024.png` for every size, then `brand/icon/icon.ico` copied over `src-tauri/icons/icon.ico` to keep the simpler glyph at small sizes. The About dialog shows the logo.
- README: the logo (light and dark), two preview images of the app from a demo session made of generated audio (no real show audio), feature and privacy highlights, and the support link.

Reason: in a busy session tracks blurred together and the selected track did not stand out. Loop, skip and the full zoom row are part of a common podcast editing workflow. Placeholders follow the existing rule: unbuilt items are visible but disabled with the reason, never fake.

## 2026-10-14: New Session dialog, session templates, clip envelope chip

Decision:
- File > New Session asks for a name, a folder (default Documents/Altered Audio/Sessions), an optional template, sample rate, bit depth and mix (stereo or mono). With a folder, the session gets its own folder and is saved at once, so merged clips and copies have a home from the start; leave it blank to save later. A clash with an existing session reopens the dialog with the reason. The last-used folder, template, rate, depth and mix are remembered; New Audio File remembers its rate, channels and depth too.
- Templates: File > Save as Session Template saves the open session (tracks, levels, clips such as a show's intro and outro, markers, libraries) as a `.altemplate` in the app's config folder. New sessions made from a template take its rate, depth and mix, get their own id, and record which template they came from. Templates can be deleted from the dialog.
- Mix: Mono sets the master to mono, and mixdowns of the session are written mono unless an export asks otherwise.
- Each clip's title bar shows a small envelope chip ("Volume", "Pan", "Vol + Pan" or "Envelopes"); clicking it switches the volume and pan lines.
- Ctrl+A under a dialog no longer selects the page's text.

Reason: these are the dialog choices and clip header details an experienced editor expects. A show template is what makes a weekly episode a two-click start.

## 2026-10-14: Tool strip, tools, transport bar, six starting tracks

Decision:
- A strip under the menu bar switches between the Waveform and Multitrack editors and holds the tools: Move (default), Razor, Slip, Time Selection. Edit > Tool lists the same tools. Shortcuts R (Razor), V (Move), T (Time Selection) and Y (Slip), all approved by the project lead.
- Razor: click a clip to split it there, Shift splits every track at that time, Alt ignores snapping; a dashed guide shows the cut. Slip: drag inside a clip to move its audio while the clip stays put (loops change phase). Time Selection: drag anywhere, even over clips. In the Waveform editor only Time Selection applies.
- Both editors share one bar under the editor: position clock (click to change format), stop, play or pause, go to start, rewind and fast forward (5 s, Shift 1 s), go to end, record and loop (disabled until recording, P4), and zoom buttons (amplitude zoom in the Waveform editor).
- New sessions start with six empty stereo tracks, Track 1 to Track 6. Opening audio into an empty session puts each file on the next empty track.

Reason: a common podcast workflow needs quick tool switching and one transport for both editors. Layout and icons are our own; behavior matches what an experienced editor expects.

## 2026-10-14: Waveform editor design

Decision: the Waveform editor edits one audio file at a time, shown in the Editor panel in place of the multitrack lanes (View > Waveform Editor, or Clip > Open in Waveform Editor, or double-click a file in the Files panel). Internally the file is a second, private session in the core with one track whose clips are the edit list: the first clip covers the whole file, and every edit (delete, cut, paste, silence, gain, fades, crop) splits and rearranges those clips with the same ops, undo and renderer the multitrack uses. Nothing touches the file until Save, which renders the edit list (clip settings only, original channel count) to a temporary file beside the original and then replaces it. Save As writes a new file and leaves the original alone. Files that are not WAV always go through Save As. The Waveform editor has its own undo history; Edit menu commands go to whichever editor is showing.

Built (2026-10-14): double-click a file in Files (or Clip > Open in Waveform Editor, or View > Waveform Editor). Edits: Delete, Cut, Copy, Paste (replaces a selection, otherwise inserts at the playhead), Crop, Silence, Fade In, Fade Out (equal-power curve written into piece envelopes so fades cross earlier edits), Amplify, Normalize (peak target, measured by the core), and a quick level control: drag to raise or lower the selection or whole file. Level scale in dB on the right, amplitude zoom (Alt + wheel or the bar buttons), and a shared transport and zoom bar under the editor. The action registry gained overlays: while the Waveform editor shows, Edit, Save, Close, Zoom and play commands act on it. File menu labels change to Save Audio, Save Audio As and Close Audio File so it is always clear which document they act on.

Reason: one editing engine for both views means one set of rules and tests; the edit list keeps every step undoable without copying audio on each edit, and the file on disk only changes when the user saves. Overwriting a file changes every clip that plays it, which is what Make Unique Copy is for, and the save confirmation says so.

## 2026-10-14: Loop Clip

Decision: Clip > Loop Clip (a checked toggle) makes a clip repeat its source region. The model gains `looped: { length, phase }` on Clip: `length` is the clip's timeline length in session samples, `phase` is where the clip's left edge falls inside the region, in source samples. Looped clips trim right with no limit and trim left back to the session start; left trims, splits and ripple deletes move the phase so every piece keeps its place in the loop. Turning looping off plays the region once from the phase, so nothing jumps. The renderer seeks back to the region start at the end of each pass. The lane shows a dashed line at each repeat and a "Looped" tag. Optional field with a serde default, so older sessions load unchanged and schema_version stays 1.

Reason: music beds and room tone under long segments, without making copies of the file.

Seams: a 2.5 ms dip on each side of every seam inside the clip (not at the clip's own edges, which have their fades), so a region whose ends don't line up never clicks. Found by Check Loudness: a looped pure tone measured +1 dB true peak before the dip.

## 2026-10-14: Make Unique Copy

Decision: Clip > Make Unique Copy gives each selected clip (not locked) its own file: just the part of the source it plays, copied untouched at the source's rate and channel count as 32-bit float, into a "Clip Copies" folder beside the session. The clip keeps its id, position, gain, fades and envelopes; only its file changes. One undo step. Unsaved sessions are asked to save first.

Reason: gives a clip a file of its own before destructive work in the Waveform editor, so other clips sharing the source are never affected. Copying only the used region keeps copies small.

## 2026-10-14: Clip pan envelopes

Decision: View > Envelopes > Clip Pan shows a cyan line per clip, full left at the top, center in the middle, full right at the bottom. Same gestures as volume: press the line to add a point, drag to move, Shift locks time, right-click to delete a point or reset. A tip beside the pointer shows the value while dragging ("Pan L 40", "Volume -6.0 dB"). Pan is a balance, the same rule as track pan: centered plays both sides at full level. The pan envelope's id is the clip id with its lowest bit flipped, so add and remove round-trip exactly. Split, trim and ripple delete carry pan points with the audio, like volume.

Reason: P3 item. One shared envelope path for volume and pan keeps a single set of rules, tests and gestures.

## 2026-10-14: Merge Clips

Decision: Clip > Merge Clips takes two or more selected clips on one track (none locked), renders them with only their own settings (gain, fades, volume and pan envelopes; not the track fader, track pan, mute or Master) to a 32-bit float WAV in a "Merged Clips" folder beside the session, and swaps them for one clip at the first clip's start. One undo step; original files are never touched. Names never overwrite ("l Merged 2.wav"). An unsaved session asks to be saved first, since the merged file needs a home.

Reason: track settings still apply to the merged clip, so baking them would apply them twice. Float keeps any level above 0 dBFS intact.

## 2026-10-14: Public repo prep

Decision:
- Support link: Help > Support Altered Audio Editor opens https://paypal.me/scp21. `paypal.me` joins the link allow list. Nowhere else in the app.
- License stays `GPL-3.0-or-later`.
- The project's private host profiles and personal presets moved to `CLAUDE.local.md`, which is gitignored. Public built-ins are generic: Host, Co-host, Guest profiles; Breath Gate - Low (-14 dB, 2/50/200 ms) and Breath Gate - Medium (-20 dB, same timing). The host profile test fixture is `host.alhost`.
- Test data uses generic names (Host, Show) instead of real people and shows.
- GitHub: under the GeekCast Radio Network organization, repo for Altered Audio Editor.
- There is no separate spec doc. CLAUDE.md plus this file are the source of truth.
- CLAUDE.md intro now says it is a purpose-built tool, not a clone of any commercial product.

Reason: the repo goes public; personal voice settings stay private, while the settings that work still ship as neutral presets.

## 2026-10-14: Update checks, off by default

Decision: Help > Check for Updates always works when clicked. An automatic weekly check exists but is off by default (Preferences, and an unticked box on the first-run screen). Updates come from GitHub Releases via the Tauri updater, signed with the project's release key, fetched as a release file (not the GitHub API, which rate-limits at 60 an hour per IP). A found update is one status bar line; never a pop-up, never mid-playback or recording, never auto-installed. No launcher: one app doesn't need one.

Reason: bug fixes need a way to reach people, but the zero-network promise is the product. Off by default keeps "nothing leaves your machine unless you ask" true. Rejected: on by default (breaks the promise), auto-install (swapping a production tool mid-episode), a launcher with login (wrong for a single open-source app).

## 2026-10-14: Check Loudness (File menu)

Decision: File > Check Loudness measures the mix (or the time selection) with EBU R128 (`ebur128` crate): integrated, loudness range, true peak, sample peak, plus a mono fold-down. Targets, from published podcast loudness guidance: podcast stereo -16 LUFS, podcast mono -19 LUFS, Spotify -14 LUFS, broadcast -23 LUFS, all with true peak at or below -1 dBTP. Pass within 1 LU. When master gain alone reaches the target without breaking the peak ceiling, a one-click "Raise/Lower Master" button applies it as an undoable edit and measures again. When it can't, the advice points to limiting vocals (a limiter at -6 dB, or -3 dB, depending on the episode).

Reason: loudness is the most common podcast delivery mistake, and measuring the real mix (same renderer as export) means what you check is what you ship. Gain only, no hidden limiting: the Voice Chain Limiter (P5) owns peak control.

## 2026-10-14: Privacy, Help links, security hardening

Decision: zero logins, telemetry, tracking or network calls, written into CLAUDE.md, `PRIVACY.md` and the About dialog. Help menu gains "Book: Altered Audio, Podcasting Demystified" (Barnes & Noble) and "Support Altered Audio Editor..." (disabled until `LINKS.support` is set). `scripts/check-privacy.mjs` runs in `npm run check` and fails the build on network APIs, tracking libraries, HTTP or telemetry crates, sockets in Rust, or a CSP looser than self. CI gains a security job: the privacy guard, `npm audit`, `cargo audit`. Library Clean Up now dry-runs and confirms, refuses folders that aren't the library's own, skips symlinks and non-audio files. Added `SECURITY.md`, `CONTRIBUTING.md`, issue and PR templates.

Reason: trust is the product for a free tool. A guard in the build keeps the promise true as contributors arrive, instead of relying on review.

## 2026-10-14: Clip volume envelopes

Decision: View > Envelopes > Clip Volume shows a yellow volume line on every clip, at 0 dB until it has points. Press on the line to add a point there; drag a point to move it in time (it stays between its neighbors) and level; hold Shift to change only the level. Right-click a point to delete it, or the line to reset the envelope. Each change is one undo step. The setting is saved with the editor settings.
- Levels run from +12 dB at the top of the clip to -60 dB at the bottom, and the bottom is silence. Between points the level moves in a straight line in dB; before the first point and after the last it holds. Playback and every mixdown follow it exactly (same plan and renderer).
- Points are stored on the clip in session samples from the clip start (the `envelopes` field that was already in the model). The volume envelope's id is the clip's id, so undo and redo give exactly the same session.
- Moving a clip moves its envelope with it. Trimming the left edge, splitting, and ripple deletes keep the points lined up with the audio, adding a point at each cut so the level there does not jump.
- Clip Pan envelopes and track automation come later.

Reason: the everyday use is ducking a music bed under a voice and riding a loud or quiet moment, without a separate effect.

## 2026-10-14: Libraries panel redesign: show libraries and bins

Decision (a livelier Libraries panel, organized per show with bins for Ads, Promos, Clips, Intro/Outro and so on):
- One library per show is the model (it already was). The panel header now shows the show: a colored badge with the show's initials, the name, and item and bin counts. Click the name to switch libraries or make a new one; click the badge to set the show color (Automatic picks a stable color from the name).
- Collections are called bins in the interface. The data stays `collections` in `library.json`, so nothing breaks. Bins gain an optional color, and libraries an optional show color (serde defaults; schema regenerated; no version bump).
- New show libraries start with podcast bins: Intro / Outro, Ads, Promos, Clips, Music Beds, Sound Effects, Legal Reads, each with its own color. Older libraries get them from Add Starter Bins (only the missing ones are added).
- Bins show as a strip of chips under the header, each with a color dot and a count, plus All. Click a chip to show that bin. Drag items from the list onto a chip to add them (the chip lights up). Right-click a chip to rename, recolor, move it left or right, or delete it. The + chip makes a new bin.
- Rows are taller and show a colored stripe (the item's color, else its first bin's), a play button on hover for a quick preview, the name with the item's bin dots and first tags under it, a small waveform of the whole file, and the duration.
- The details area under the list adds bin toggles: one chip per bin, on when the item is in it. The details area is capped so the list always keeps room.
- An item can still be in several bins, which suits audio better than one folder per file (a promo can also be an ad).

Reason: matches how a show's assets are actually used, and makes the panel scannable at a glance. Names and look are our own.

## 2026-10-14: Track stems, clip groups, timecode display

Decision, Track Stems (File > Export > Track Stems): pick a folder, and every track that has clips and is not muted is written as its own stereo WAV named "Session - 01 Track.wav". Each stem runs the full length of the session, so stems line up when imported anywhere else. A stem plays its track even if another track is soloed, with the track's volume, pan and the master volume applied. Progress shows per stem, and Cancel stops the rest.

Decision, clip groups (Clip > Group Clips, Ungroup Clips, and right-click): a new optional `group` field on clips (serde default, so no version bump and old files open unchanged; schema regenerated). Clicking any clip in a group selects the whole group, so moves, deletes, copies and exports act on all of it. Ctrl+click adds or removes a whole group. Split parts stay in their group. Pasted copies get a group of their own, apart from the originals. Grouped clips show "Grouped" in their title bar.

Decision, timecode display (View > Time Format > Timecode): hh:mm:ss:ff at a fixed 30 frames per second, non-drop. Used by the ruler, the clock, Time Info and the Markers panel. Clicking the clock cycles time, samples, timecode. A frame rate setting can come with video support if ever needed.

## 2026-10-14: Workspaces, panel tab menu, saved editor settings, Default left column

Decision, Default layout: the left column (Files over Voice Chain, Batch Convert, QuickPass) runs the full window height. Levels and Time Info sit only under the center and right columns. The right column and Time Info are both 270 px so their edges line up. Default layout version 5, so older saved Default arrangements are rebuilt once.

Decision, panel tabs: tabs have no close button. Each group's active tab shows a menu button with three stacked dots (chosen over a hamburger icon so it reads as "more options", not navigation) that opens the same menu as right-clicking the tab. The active tab's title is underlined, in the accent color when its group has focus and in a dim color otherwise; the old accent line along the top of the tab is gone. The left column is now 270 px, like the right column, so the three tabs in the left group fit with the button (Default layout version 6). Right-click a tab for Float Panel (or Dock Group when floating), Maximize Group or Restore Group, Close Panel, Close Other Panels in Group, and Close Group. Panels still turn on and off from the Window menu. This makes it hard to break the layout by accident. Panel-specific items (for example in the Voice Chain) will join this menu when those panels are built.

Decision, workspaces (options beyond Default, so the app covers a full editing job out of the box). This replaces the earlier "Default only" rule in CLAUDE.md.
- Built in: Default; Focused Edit (timeline, files, levels only); Mixing (Mixer up front, tall meters, files and markers); Voiceover (files and markers, libraries); Review and Export (markers and history, wide meters). Names and layouts are our own and describe the job.
- Each workspace remembers its arrangement on its own, saved as you change it, in `workspaces/<id>.alworkspace` in the app config folder. The single saved layout from before is moved there as Default on first run.
- Window > Workspace: pick one; Reset Workspace (a built-in one goes back to its starting layout, a user one to how it was last saved); Save Changes to Workspace (user ones); Save as New Workspace; Delete Workspace (user ones, asks first). Reset to Default Layout stays in the Window menu.
- The workspace in use is remembered between runs.
- Each built-in layout has a version; changing a preset later rebuilds saved arrangements of it once, like the Default.

Decision, editor settings: snapping, Automatic Crossfades and the time display format are saved in preferences and restored at start.

## 2026-10-14: Time selection, ripple delete, clipboard, mixdown, markers (P3, second part)

Decision, time selection:
- Drag on the ruler, on empty lane space, or below the last track to select a time range. A plain click moves the playhead and clears the range. The range is saved with the view (not an edit, so not undoable), shows in the ruler and lanes, and Time Info shows its start, end and duration.
- Uses: Zoom to Selection, Clip > Trim > To Time Selection, Ripple Delete, Add Range Marker, and mixdown or bounce of the range.

Ripple Delete (Edit menu):
- Selected Clips: deletes them and pulls later clips on the same track left by the space they took.
- Time Selection in Selected Track / in All Tracks: removes that stretch of time. Clips inside are deleted, clips across an edge are trimmed, a clip spanning the whole range is split around it, and everything after moves left. Fades at the cut are kept or shortened to fit.
- Gap Between Clips: closes the empty space under the playhead on the selected track.
- A locked clip in the way stops the edit with a message; nothing changes.

Cut, Copy and Paste work on clips in the Editor. Paste puts the clips at the playhead, with the topmost on the selected track, keeping their spacing and track layout. The clipboard is the app's own, not the system clipboard, and lasts until the app closes.

Snapping (Edit > Snapping): on/off, to clips, to the playhead, to markers, and to ruler ticks (off by default). Shift while dragging still turns snapping off for that drag. These settings are not saved between runs yet.

Automatic Crossfades (Clip > Fades, on by default): when a move or trim makes clips overlap on a track, the earlier one fades out and the later one fades in across the overlap. A clip fully inside another is left as a layer.

Clip Color (Clip menu and right-click): six palette colors or the track color. Stored as a palette token so it follows the theme.

Mixdown:
- File > Export > Session Mixdown or Time Selection writes a stereo WAV.
- Multitrack > Mix Down to New File does the same and adds the result to the Files panel.
- Multitrack > Bounce to New Track does the same and places the result on a new track where the range started.
- The mix uses the same plan and renderer as playback at the session rate, so it sounds like what plays. The file uses the session bit depth (16 or 24-bit with triangular dither, or 32-bit float). Progress shows in a dialog with Cancel, and a cancelled export deletes its partial file. If the mix went over full scale, the notice says so and by how much.
- MP3 and loudness checks come with Publish Package (P7) and the loudness scan (P5).

Markers:
- Edit > Markers > Add Cue Marker (at the playhead) and Add Range Marker (from the time selection).
- Markers show as flags on the ruler, with dashed lines through the lanes. Drag a flag to move it (it snaps), click it to jump there, right-click it to rename or delete. Right-click empty ruler to add one.
- The Markers panel (Window menu, not in the Default layout) lists every marker. Click to jump, double-click the name to rename, change Cue or Subclip, delete. Chapter, Ad Slot and Social Clip kinds arrive with their phases.
- Core ops: `add_markers`, `remove_markers`, `set_markers`, all undoable. Markers stay sorted by time.

Dev build speed: the audio crates (symphonia, rubato, FFT, cpal, hound) are optimized in dev builds and our own code is built at opt-level 1. Without this, a mixdown in a dev build ran at about twice real time, too slow for a full episode. Other crates stay unoptimized so builds stay quick.

Reason: these are the edits a podcast cut needs day to day (cut out a stretch across all tracks, close gaps, move bits around, export the episode). `hound` moved from a test-only dependency to a normal one for writing WAV, as the stack list already planned.

## 2026-10-14: Clip editing (P3, first part)

Decision: clips can now be edited in the Editor.
- Drag a clip to move it in time or onto another track. Several selected clips move together and keep their spacing. The group stops at the session start and at the first and last track.
- Drag the lower part of a clip's left or right edge to trim it. Trims stop at the ends of the file and never leave a clip shorter than 10 ms.
- Drag the small square handles in a clip's title bar to set the fade in and fade out. New fades start as an S-curve, which sounds smoothest on speech. The fades never overlap.
- Moves, trims and fade drags snap to the playhead, the session start and other clips' edges within 8 pixels. Hold Shift while dragging to turn snapping off.
- Clip menu and right-click: Split at Playhead (Ctrl+K) splits the selected clips under the playhead, or every clip under it when none are selected. Split All Clips at Playhead always splits every track. Also Trim Start/End to Playhead, Mute Clip, Lock Position, Clip Gain, Fade In and Fade Out. The Fade In and Fade Out menu items add a one-second fade or remove it.
- Locked clips cannot be moved or trimmed. Each drag is one undo step and shows its result live while dragging.

Split moves the fade out to the right part and keeps the fade in on the left part.

Not yet: cut, copy and paste of clips, ripple delete, time selection, crossfades, clip color, merging and grouping. Those come next in P3.

Reason: this is the minimum to cut a real episode. The edit rules are pure functions in `src/panels/editor/clip-edit.ts` with tests; the core enforces locks and file bounds again in `set_clips`, so a bad edit from any source is refused.

## 2026-10-14: File > Open takes audio files

Decision: File > Open shows sessions (.altaudio), .sesx sessions and audio files in one dialog, and several files can be picked. A session opens as before; a .sesx is imported. Audio files go into the Files panel and are selected. If the session has no clips yet, each audio file is also placed on its own track at the start and the view zooms to fit, so opening one recording is enough to start listening and editing. Picking two sessions at once opens the first and says which were skipped.

Reason: opening single audio files, not just sessions, is a basic need. The Waveform editor (single-file destructive editing) is not built yet, so the multitrack is where an opened file can be played. When the Waveform editor arrives, opening an audio file can open it there instead; that is a one-line change in `openAudio`.

Clip playback: clip gain, clip mute and fades (linear, logarithmic, cosine) now shape playback. Changing them restarts playback in place, like moving a clip.

## 2026-10-14: Overview strip, Session Properties, clip edit op

Decision: the Editor gets an overview strip above the ruler. It shows every clip in the session, the playhead, and a window over what the lanes show. Drag the window to scroll, drag its edges to zoom, click outside it to jump, wheel to zoom, double-click to fit.

Session Properties (Multitrack menu) edits name, sample rate and bit depth as one undoable step. Changing the rate converts every timeline position (clips, fades, envelopes, markers, view) so nothing moves in time. Undo restores the exact original sample values rather than converting back, so repeated changes never drift. Source files are never touched; they are converted as they play.

The core has a new `set_clips` op (move, move to another track, trim, gain, mute, lock, fades). Locked clips refuse moves and trims, and a trim can never reach past the end of its file. The editor does not use it yet; dragging, trimming and splitting clips come next (P3), along with clip gain and fades in playback.

Reason: P2 is complete apart from bus tracks and sends. Buses are deferred until effects arrive (P5), because without a Voice Chain on a bus they only group volume, while clip editing is what makes the editor usable for a real episode. Buses can move back up if they are needed sooner.

## 2026-10-14: Mixer and Time Info panels

Decision: the Mixer shows one strip per track plus a Master strip. Each strip has pan, Mute, Solo, a fader and a meter. The fader scale runs from -inf to +12 dB with a bend at -24 dB, so the useful range near 0 dB gets most of the travel. Meters use the same scale as the fader so a level lines up with the fader mark. Master volume is a new `set_master_volume` op, so it is undoable and fader drags merge into one undo step like track faders. Double-click a fader to reset it to 0 dB.

Time Info shows the playhead, and Start, End and Duration of the selected clips (their combined span). The footer shows session length, sample rate, bit depth and a size estimate for a stereo mixdown at the session bit depth.

Reason: the Mixer is the second tab of the center group in the Default layout, and Time Info is in Default under Levels. Both read state the core already has, so they cost little and make the Default layout complete apart from P5 panels. Time selection ranges arrive with editing tools; until then the selected clips define the range.

## 2026-10-14: Playback (P2 start)

Decision:
- Space plays and pauses from the playhead. Stop returns the playhead to where playback started; Pause leaves it where playback reached. Go to Start is a toolbar button (no new shortcut). Clicking the ruler or an empty lane while playing jumps playback there.
- Three threads, per the real-time rule: a render thread decodes and resamples every track's clips into one lock-free ring buffer per track, about half a second ahead; the device callback only mixes those rings with the current gains and writes peak meters. It never allocates, locks, or touches the disk.
- Volume, pan, mute and solo apply on the next audio buffer, from atomics. Edits that move audio in time (adding, removing or moving clips or tracks) restart playback from the same spot.
- Pan is a balance control: centered plays both sides at full level and panning turns the far side down, so a centered voice plays at exactly the fader's level. Solo: if any track is soloed, only soloed tracks play; mute always wins.
- Seeking is sample-accurate, and resampled files have the resampler's delay removed, so a 44.1 kHz file and a 48 kHz file line up exactly (tested with a click track).
- Track headers: drag the dB or pan value left or right (Shift for fine steps), double-click to reset. A drag is one undo step. Small level meters show under each track while playing.
- The Levels panel shows the output level, left and right, from -60 dB to 0 dB with peak hold and over lights.
- The editor pages along to keep the playhead in view while playing. The playhead is saved in the session only when playback stops, so playing never marks the session as changed.
- Previewing a file in Drive Manager or Libraries stops session playback, and the reverse.

Reason: P2 playback per CLAUDE.md (cpal, rtrb, real-time thread rules).

## 2026-10-14: .sesx session import (task 11)

Decision:
- File > Import Session (.sesx) reads the user's own `.sesx` multitrack sessions for interoperability. It reads only the XML structure seen in real files; no other product's code or design is reused.
- Imported: tracks (name, mono or stereo, height, mute, solo, arm, volume as dB, pan), clips (position, source range, fade lengths and log or linear shape, lock), and media files. Media is looked for relative to the `.sesx` first, then at the stored absolute path, then by name beside the `.sesx`.
- Not imported, with a count in the status bar: effects (track, clip and master), buses, sends and automation. Effects are rebuilt in Voice Chain in P5.
- Missing media gets a placeholder so its clips still show where they were, marked "Media offline". The Files panel lists the file as an error.
- The import becomes a new, unsaved session named after the `.sesx` file. Saving it writes an `.altaudio`; the `.sesx` is never changed.
- Checked against two real production sessions: every track, clip and position came across. Real sessions live in `samples/`, which git ignores; `cargo test --test sesx_samples -- --ignored --nocapture` imports whatever is there.

Reason: CLAUDE.md task 11 and the P1 exit gate.

## 2026-10-14: Session save, open, autosave and recovery (task 12)

Decision:
- File > New (Ctrl+N), Open (Ctrl+O), Open Recent (last 10), Save (Ctrl+S), Save As, Save All, Close and Close All. With one session open, Save All and Close All act on it.
- New, Open, Close, Import Session and Exit (including the window close button) ask Save, Don't Save or Cancel when there are unsaved changes. The window title shows the session name with a star while unsaved.
- Sessions save atomically (temporary file, then rename). Each media file is stored with its absolute path and, when on the same drive, a path relative to the session file. Open tries the relative path first, so a show folder can move between drives or machines. Files not found show as errors in the Files panel.
- Files in the Files panel that no clip uses yet are saved with the session too, and so are the open libraries, which reopen with it.
- Autosave writes a recovery copy to the app data folder every 2 minutes while there are unsaved changes. Saving or closing cleanly deletes it. A copy found at startup means the app did not close normally: the user can Recover (it opens as unsaved work, saving to the original file) or Discard.
- Save As, or the first save of an untitled session, names the session after its file.
- The dock never saves or restores an empty layout. That could only come from a failed load and would leave the next start blank.

Reason: CLAUDE.md task 12 and charter rule 7 (work is never lost).

## 2026-10-14: Multitrack view (task 10)

Decision:
- The core owns the open session. The interface sends each edit as an op (add track, move track, set track, add media, add clips, remove clips, and a batch of these). The core applies it and returns the new session plus the op that reverses it, which goes on the undo stack. New ids come from the interface, so redo recreates exactly the same tracks and clips. A batch that fails part way changes nothing. This puts the session where the P2 audio engine will need it.
- Waveforms come from a peak cache (`.alpk`) in the app cache folder: min and max of every 256, 4,096 and 65,536 frames, 16-bit, at most two channels. It is a rebuildable cache, so it is compact binary with a version header, not JSON. It is rebuilt when the source file's size or modified time changes, or when it is damaged. Building runs off the UI thread and shows a percentage on the clip.
- Dropping files, Files panel rows, Drive Manager rows or library items onto a track adds them as clips one after another, starting where they were dropped. Dropping below the last track makes a new track. Files are added to the Files panel too. That is two undo steps (Import, then Add Clips).
- New sessions are 48 kHz. Clips from files at other rates are placed at their correct length; the engine resamples in P2.
- Track headers: name (double-click to rename), mono or stereo badge, Mute, Solo, Arm. Volume and pan are shown but adjusted in P2. Drag a header to reorder; every change is undoable.
- Zoom: Ctrl+= and Ctrl+- (the approved shortcuts), Ctrl+mouse wheel around the pointer, Zoom to Session. Shift+wheel scrolls sideways. Click or drag on the ruler to move the playhead.
- Delete in the Editor deletes selected clips. Removing a file from the Files panel keeps any file a clip still uses.
- Not in P1, now marked with their phase in the menus: markers, snapping, timecode display and time selection (P3), bus tracks (P2).
- The task 3 dev sandbox is gone; the Editor panel shows the real view in every build.

Reason: CLAUDE.md task 10, and the architecture rule that the core owns state the engine will play.

## 2026-10-14: Libraries panel (task 9)

Decision:
- A library is a folder with `library.json` and an `audio/` folder. New libraries go in Documents\Altered Audio\Libraries\<name> (home folder if there is no Documents folder). Any folder can be opened as a library.
- Files are copied in by default; the original path is kept. Files already inside the library folder are used in place.
- Every library change (add, remove, rename, tags, notes, color, collections) is one undo step on the same undo stack as the session. Undo saves the previous `library.json`. Removing an item never deletes its file, so undo always works. Library menu > Clean Up Library Folder deletes copied files that no item uses.
- Which libraries are open, and which one is showing, are remembered between runs (preferences, not undo).
- Space previews, Enter or double-click adds to the session, drag adds to the Files panel or onto a track. Drop files on the panel to copy them in. Delete removes selected items when the Libraries panel was clicked last.
- Collections are named, ordered groups; an item can be in several.

Reason: CLAUDE.md task 9. Network-wide libraries (P7) use the existing `scope` field.

## 2026-10-14: Drive Manager and preview playback (task 8)

Decision:
- Drive Manager lists drives (Windows drive letters; on Linux and macOS the root, mounted drives and /Volumes), plus Home, Desktop, Documents, Music and Downloads. Back, Forward, Up, a typed path, a filter box, Audio only, and Auto-play. Hidden and system files are skipped.
- Preview plays through the core, not the web view, to keep the rule that the interface never touches audio. A preview thread decodes and resamples to the output device's rate (rubato) into a lock-free ring buffer (rtrb); the device callback (cpal) only copies. This is the first piece of the P2 engine.
- The selected file's format, codec, rate, channels and length show at the bottom with a progress bar; click the bar to preview from that point.
- Double-click a folder to open it, a file to add it to the session; drag rows onto the Files panel or a track.
- Small interface settings (last folder, toggles, open libraries) are saved in `preferences.alprefs` in the app config folder. Never browser storage.
- Linux builds now need the ALSA headers (`libasound2-dev`) for audio output.

Reason: CLAUDE.md task 8.

## 2026-10-13: Platform priority

Decision: Windows first, Linux (Zorin OS) second, macOS third. Only Windows ships for now, but the code stays portable from the start instead of being ported later.

- Interface differences by OS live in `src/lib/platform.ts`: the reveal command is Show in Explorer, Show in File Manager, or Reveal in Finder, and help text names the right file manager.
- Duplicate detection in the Files panel ignores path case on Windows and macOS only. On Linux `Intro.wav` and `intro.wav` are different files.
- Claude's workspace is Linux, so every Rust test and live check already runs there. Windows is checked by the project lead.
- Left for later, when a second platform becomes a release target: Linux and macOS installers, Linux CI, Cmd for Ctrl on macOS, macOS signing and notarizing, and per-platform checks of audio devices (P2) and GPU features (P7).

Reason: the project lead may move to Zorin OS. Keeping platform differences in one place now costs little; finding Windows assumptions across the codebase later costs a lot.

## 2026-10-13: QuickPass scope

QuickPass is specified by behavior:

- QuickPass scans selected clips (or all clips) for problems and lists each finding with its start time, length, and clip.
- Silence finding uses two rules: audio below a quiet level for at least a set time is silence; audio above a content level for at least a set time is speech. Both levels and times are user settings, with a "suggest levels" button that measures the clip.
- For each finding, or all at once, the user can Remove it (ripple, so the multitrack stays in sync), Split the clip there and leave the pieces selected for review, or Mark it.
- Later scan types (clicks, clipping) follow the same find, review, act pattern.
- The QuickPass presets in CLAUDE.md (Trim Long Silent Pauses, Mark Non-Silent Areas, and the rest) are starting settings for these scans.

Phase: not assigned yet. It needs the multitrack view, clip splitting (P3), and level analysis, so P5 at the earliest.

## 2026-10-13: Files panel (task 7)

Decision:
- Decoding uses symphonia 0.6.1 (MPL-2.0, GPL-compatible). 0.6 has been the stable line since May 2026 and 0.5 is in maintenance. Only the formats we need are enabled: WAV, AIFF, MP3, FLAC, M4A/MP4 (AAC-LC and ALAC), raw AAC, and OGG Vorbis.
- Import measures each file in the core: format, codec, sample rate, channels, bit depth (lossless only), size, and exact length in samples. The first packet is decoded, so a file we cannot play (for example HE-AAC, which symphonia does not decode) fails at import with a clear reason, not later on the timeline. Files with no stored length (some MP3s) are measured by reading packet headers to the end, without decoding.
- Up to 4 files are measured at once, off the UI thread. Each row shows Reading, Ready, or Error, and the error text is in the row tooltip. Right-click > Try Reading Again re-checks a failed file.
- Importing and removing files are undoable commands. Measuring is not an edit, so Undo then Redo of an import does not re-read the files.
- Dropping files or folders from Explorer: the window's native drop events are hit-tested against panels. A drop that misses every panel still imports into the Files panel, so a drop never silently does nothing. Folders are searched up to 8 levels deep, at most 5,000 files per drop. Files already in the list are skipped (paths compared without case).
- The Import dialogs open from the core (tauri-plugin-dialog used from Rust), so the interface gets no file system permissions.
- Delete, Select All, Deselect All, and Find act on the area the user last clicked. For now that is only the Files panel; the Multitrack view joins in task 10. Menus show why these items are disabled elsewhere.
- Columns: Name, Status, Duration always fit at the 250px default; Sample Rate and Channels appear when the panel is wider. Click a header to sort, click again to reverse, a third time for import order.
- Close Unused Media waits for task 10, since "unused" needs clips to exist.

Reason: CLAUDE.md task 7, plus the charter rules on undo, drag and drop everywhere, and never freezing the window.

## 2026-10-13: Keymap (task 6)

Decision:
- Shipped shortcuts live in `src/keymap/default.json` (format `altaudio.keymap`, version 1). It holds exactly the 15 approved shortcuts; a test fails on any other.
- The user's changes are saved to `keymap.alkeys` in the app config folder, holding only what differs from the defaults. New defaults in later versions still reach users who never changed that command. A cleared command is stored as an empty list.
- Chords have one spelling: modifiers in the order Ctrl, Alt, Shift, then the key (`Ctrl+Shift+K`).
- Edit > Keyboard Shortcuts (also Help > Keyboard Shortcuts) lists every menu command with search, Change, Clear, and Default per row, and Reset All. Taking a shortcut that another command holds asks first, then moves it.
- One dispatcher routes key presses to actions. It ignores keys while typing in a text field or while a dialog is open. Held keys repeat only for Undo, Redo, and Zoom; Space fires once per press.
- Release builds block the webview's reload, print, and page-search keys (F5, Ctrl+R, Ctrl+P and similar) so a stray key cannot discard work. This adds no shortcuts.
- Menus and tooltips read shortcut text from the keymap, so a change shows everywhere at once.

Reason: CLAUDE.md asks for an editable keymap as data with only approved defaults. Saving only differences keeps upgrades clean.

## 2026-10-13: Window menu and Help links

Decision:
- The Window menu is back: every panel toggle, Reset to Default Layout, Minimize. View keeps editors, zoom, time format, envelopes, and the Podcast and Voiceover modes. Menu ids `view.panel.*` became `window.panel.*`; `session.*` became `multitrack.*`.
- Help gets The GCRN Website (https://thegcrn.com/) and GCRN Plugins, one link to a single plugins page. The plugins page is not live, so that item is disabled until `LINKS.plugins` in `src/app/links.ts` is set.
- Links open in the default browser through the core, which only allows https links on thegcrn.com.

Reason: Window is where long-time editors look for panels. One plugins page means new plugins never need an app update.

## 2026-10-13: Drive Manager

Decision: the drive and folder browser panel is Drive Manager (`drive-manager`), replacing File Manager. Default layout version 4.

Reason: says exactly what it browses, and reads clearly apart from the Files panel.

## 2026-10-13: Multitrack menu name

Decision: the track and mixdown menu is called Multitrack, not Session. Opens with Alt+M.

Reason: Multitrack is the industry-standard term. The menu contents and the rest of the tree stay our own.

## 2026-10-13: Name cleanup

Decision:
- Panels: the selection readout panel is now Time Info (`time-info`); the media browsing panel is now File Manager (`file-manager`). Default layout version bumped to 3 so saved layouts with the old ids are replaced.
- Effects get our own names: Noise Reducer, Speech Leveler, Dynamics, Limiter, Click Repair, Breath Gate. The full map of old names is kept in the private naming map.
- Presets: four EQ presets become Hum Cut 60 Hz (US), Hum Cut 50 Hz (Europe), Rumble Cut, Subsonic Cut, rebuilt with our own settings. Other preset names stay for now.
- Tests now fail on any of the old names in menus or panel titles.

Reason: CLAUDE.md bans other products' panel and feature names in the UI. The remaining preset names were judged to be ordinary descriptions.

## 2026-10-13: Default layout v2

Decision: right column is Audio FX over Libraries. The selection readout (now Time Info) moves to the right end of the bottom strip, beside Levels. Saved layouts now record which Default they came from (`defaultVersion`); a layout from an older Default is replaced on next launch.

Reason: Libraries needed a home in Default, and pre-release it is better to roll everyone onto the new Default than keep stale arrangements.

## 2026-10-13: Menu bar (task 5)

Decision:
- Seven menus: File, Edit, Session, Clip, Effects, View, Help, grouped around the common podcast workflow. The Window menu is folded into View > Panels; the saved-commands panel is dropped; track and mixdown commands live under Session.
- Items use our names (Voice Chain, Loudness Match, QuickPass, Settings) and our own effect groupings. Branded, video, CD, account and extension items are left out.
- Podcast workflow items sit at their workflow step: Speaker Balance, Transcribe Session and Remove Filler Words under Session; Check Loudness and Publish Package under File; Remove Music under Clip.
- Menus are data (`src/app/menus/model.ts`). Every item names an action id; actions live in one registry (`src/app/actions.ts`). No registered action means disabled, with the reason as a tooltip.
- Only the shortcuts approved in CLAUDE.md appear, each once. A test enforces this and bans other products' feature names.
- Keyboard: Alt plus the underlined letter opens a menu (standard Windows menu access, not an app shortcut). Arrows, Enter and Escape work as in any Windows menu.
- Built now: Undo and Redo (labels name the edit), every panel toggle, Reset to Default Layout, About, Exit. Exit gets an unsaved-changes prompt in task 12.
- The menu bar is drawn in the app, not a native Windows menu, so it matches the dark theme.

Reason: CLAUDE.md allows similar menus but not an identical tree. Folding Window into View and merging the track menus gives a structure experienced editors find their way around in seconds, with a tree of our own.

## 2026-10-13: Panel dragging uses pointer events

Decision: the docking layout uses `dndStrategy: "pointer"`. Floating groups get a Dock button and a Dock item on the tab right-click menu, which return their panels to their home spot. App drag and drop (Files to tracks, clips between tracks) must also use pointer events, not HTML5 drag and drop.

Reason: panels could be dragged out but not back in. On Windows, the webview swallows HTML5 drop events while Tauri's native file drop is on, and native file drop is the only way to get real file paths from Explorer (task 7). Pointer events work with it on.

## 2026-10-13: Visual direction: panel framing and value color

Decision: each panel group now sits in its own frame with a 2px dark gutter. Added a `--value` token (light blue) for editable numbers and actionable names, used from task 7 on. Kept our own tab treatment, icons, and header layout. No per-panel menu icon in the header.

Reason: density, framing, and color for editable values are common to pro audio tools and help in long sessions. Header chrome stays our own, per the originality rules in CLAUDE.md.

## 2026-10-13: Docking shell and Default layout

Decision:
- Use the `dockview` package, not `dockview-core` directly. In version 8, `dockview-core` is marked internal and ships no stylesheet; `dockview` re-exports it with the CSS.
- Default layout: left column 250px (Files on top; Voice Chain, Batch Convert, QuickPass tabbed below), center Editor and Mixer tabs, right column 200px (Audio FX over the selection readout, now Time Info), Levels across the full bottom.
- Markers and History are not in Default and can be turned on. The saved-commands panel is dropped.
- One Default layout, no named presets. The user's arrangement saves itself to `workspace.alworkspace` in the app config folder (never browser storage), 400 ms after the last change. Reset to Default deletes it and rebuilds.
- A damaged or unreadable saved layout falls back to Default with a message instead of blocking startup.
- Turned-off panels come back to a fixed home spot (registry `home` list), falling back to a window edge.
- Layout changes are not session edits and do not go through the undo stack.
- Every group has float and maximize buttons (shown on hover) and a right-click tab menu with the same plus close.
- Panels without features show a plain "not built yet" note naming the task or phase, never fake controls.
- A temporary Panels menu in the top bar holds the toggles and Reset until the View menu exists (task 5).

Reason: puts the common podcast workflow in reach, keeps the theme ours (compact strips, our tokens), and keeps layout state out of the session file.

## 2026-10-13: CLAUDE.md layout conflict resolved

Decision: removed a second, conflicting "Confirmed Default workspace layout" section. Kept the original Default. Dropped the saved-commands panel from the task 5 menu list.

Reason: two Default layouts contradicted each other, and the second one conflicted with the original-design guardrail.

## 2026-10-13: CLAUDE.md rewrite applied to finished work

Decision: aligned tasks 1 to 3 with the revised CLAUDE.md.
- Redo is Ctrl+Y. Ctrl+Shift+Z is not bound (standard Windows shortcuts only).
- `HostProfile` now means a host voice profile (for example Host, Co-host, Guest): gate settings plus the Voice Chain preset to load. It no longer describes podcast hosting export settings. Tracks reference it with `host_profile_id`.
- New scaffolding fields: `Track.role` (Standard or Guest, P5), `MarkerKind::AdSlot` with `contracted_duration` (P5), `MarkerKind::SocialClip` (P7), `Library.scope` (Show or Network, P7), `Session.modes` (podcast and voiceover toggles), `EpisodeMetadata.show_id` (P6).
- Comments use the app's own names (for example Voice Chain).
- The v1 fixtures and schemas were regenerated.

Reason: the format is unreleased and no real files exist yet, so changing v1 costs nothing now. After the first real session is saved, v1 is frozen and changes need a migration.

## 2026-10-13: Undo stack design

Decision:
- Commands may be async. The stack runs every operation strictly one at a time, in call order, so fast repeated Ctrl+Z presses are safe while edits round-trip to the Rust core.
- A command that throws is not recorded. A failed undo leaves the position unchanged.
- Rapid edits of the same kind (fader drags) merge into one entry when they arrive within 750 ms and the command allows it.
- `CompoundCommand` records several changes as one entry and rolls back on partial failure.
- Commands must never call the stack. Synchronous nesting is caught; async nesting would deadlock, so it is a rule.
- History tracks a save point, so the stack can tell whether the session has unsaved changes. Task 12 uses this for the title bar and autosave.
- One stack per open document. In P1 that is a single `sessionHistory`.
- Limit: 1000 entries, oldest dropped first.

Reason: the core is async from day one, and losing or reordering an undo is the worst bug an editor can have.

## 2026-10-13: Dev sandbox

Decision: a dev-only sandbox (`src/app/dev/CommandSandbox.svelte`) drives the undo stack until real editing exists. It is compiled out of release builds. Delete it when the multitrack view (task 10) produces real commands.

Reason: the History panel has nothing to show until there are edits, and the project lead needs to try it to sign off.

## 2026-10-13: Hard-coded undo and redo shortcuts

Decision: Ctrl+Z and Ctrl+Y are bound in `src/app/shortcuts.ts` until the keymap (task 6) replaces them. They are skipped while typing in a text field so the field's own undo works.

## 2026-10-11: File format ids and extensions

Decision: every file has a `format` header (`altaudio.session`, `altaudio.library`, `altaudio.template`, `altaudio.workspace`, `altaudio.host_profile`) next to `schema_version`. Extensions: `.altaudio`, `library.json`, `.altemplate`, `.alworkspace`, `.alhost` (host voice profile).

Reason: the header lets the loader reject the wrong kind of file with a clear message instead of a confusing parse error. `.altemplate` and `.alhost` are new names, not set in CLAUDE.md, and can still change before any are shipped.

## 2026-10-11: Versioning rules

Decision:
- Adding a field with a serde default is not a version bump.
- Renaming, removing, or changing the meaning of a field is. It needs a `migrate_step`, a new fixture folder, and a passing fixture test.
- Files from a newer app are refused with a message to update, never half-loaded.
- A template's nested session is upgraded with the session migrations.

Reason: "never break an old file." Frozen fixtures in `src-tauri/tests/fixtures/v<N>/` are opened by every build, so a breaking change fails CI.

## 2026-10-11: Schemas generated from Rust, checked in CI

Decision: JSON Schemas in `/schemas` are generated from the Rust types with `schemars`. A test fails when they drift. Regenerate with `UPDATE_SCHEMAS=1 cargo test --test schemas`.

Reason: one source of truth. The schemas can never silently disagree with the code. Field doc comments become schema descriptions.

## 2026-10-11: Units in the session model

Decision: timeline positions are integer samples at the session rate. Clip source offsets are integer samples at the source file's own rate. Levels in dB. Pan from -100 to 100.

Reason: integers avoid float drift on long sessions and match how `.sesx` stores positions. Keeping source offsets in the file's own rate means a 44.1 kHz file in a 48 kHz session is never rounded.

## 2026-10-11: Atomic saves

Decision: saves write a `.tmp` file beside the target, sync it, then rename it over the target.

Reason: a crash or power cut during save leaves the old file intact. Needed for autosave (P1 task 12).

## 2026-10-11: Session validation reports, it does not refuse

Decision: `session::validate` returns a list of issues (missing media, unknown bus, routing loops, duplicate ids). Loading does not fail on them.

Reason: a slightly broken session should still open so the user can fix it. Refusing to open work is worse than showing a warning.

## 2026-10-11: Model placement

Decision: `HostProfile` and `Workspace` live in `session/` beside the session model. (`export/` is P3+ and gets no code in P1.) `Library`, `LibraryItem` and `Template` live in `library/`. A `MediaRef` type (source file reference) was added, though not in the CLAUDE.md type list, because clips need to point at a file.

Reason: `session/` owns all file formats and migrations. `export/` is P3+ and gets no code in P1.

## 2026-10-11: TypeScript 5.9, not 7

Decision: pin TypeScript `~5.9`.

Reason: TypeScript 7 (the native rewrite) is out, but `svelte-check` supports 5 and 6 only. Proven over new.

## 2026-10-11: License identifier

Decision: `GPL-3.0-or-later`.

Reason: the FSF's recommended form, and it stays compatible with GPL code from Audacity. Change to `GPL-3.0-only` before the first public release if preferred. It is one find-and-replace plus the header check.

## 2026-10-11: Rust lib name

Decision: the crate builds a library named `altered_audio_editor_lib` plus the app binary.

Reason: the standard Tauri 2 layout. It lets integration tests in `src-tauri/tests` use the core without starting a window, and avoids a Windows name clash between the lib and the exe.

## Windows distribution

The installer (NSIS, per-user or all-users, shows the GPL license) is the main download. A portable zip with the bare exe is attached beside it. Builds run in GitHub Actions on version tags and make a draft release, so nothing goes public until it's tested. MSI is skipped unless someone asks. Files are unsigned until code signing is set up.

## 2026-10-15: Empty-track right-click menu, nested menus, Batch Convert templates

Decision:

- The right-click menu on empty lane space is the session menu: Paste, Ripple Delete, Select, Groups, Track, Insert, Marker, Mixdown Session to New File, Export Mixdown, Bounce to New Track, Session Properties. Clips keep their own menu (clip items plus track items). Right-clicking empty space keeps any chosen clips and makes that lane the chosen track.
- Context menus now nest. A row with an arrow opens its submenu on hover or with the Right arrow key, and Left arrow or Escape closes it. A submenu flips to the left or lifts up when it would run off screen.
- Every entry in the menu runs a registered app action, so it cannot drift from the menu bar. Entries whose feature is not built show disabled, with the reason as a tooltip.
- New Select actions, also added to Edit > Select: Next Clip in Selected Track, Clips to End of Track, Clips to Start of Session, Clips to End of Session, Select Current View Time, Select All Time, Select Time Around Selected Clips, Clear Time Selection. The "clips to" actions count from the earliest chosen clip, or from the playhead when none is chosen. The rules are in `src/app/clip-select.ts` with tests.
- No keyboard shortcuts were added.
- Batch Convert naming is one template with tokens: {name}, {number} (position in the list, at least two digits), {date} (2026-10-15) and {format}. Buttons under the field insert a token at the cursor. Settings saved with the old Before and After boxes become a template on load, so nothing is lost.

Reason: the empty-lane menu is where an editor reaches for track and session actions without going to the menu bar. Templates replace two boxes with something that can number a batch and date-stamp it, which is what people do with a folder of call recordings.

## 2026-10-15: QuickPass silence scan built

QuickPass now scans the selected clips (or every clip on a track that plays when none are selected) and lists silences. The Rust side only measures: `quickpass_levels` renders each clip as it plays (gain and Voice Chain included) and returns its level in 10 ms windows. All the rules live in `src/panels/quickpass/quickpass.ts` so they are unit-tested: a stretch below the quiet level for at least the set time is a silence, and a burst of sound shorter than the speech time does not break it. Suggest Levels sets the two levels from the clip's own noise floor and speaking level. Each finding can be removed (gap closes), split out (the piece is left selected), or marked (range marker); "all" versions of each make a single undo step. Remove closes the gap on the clip's own track by default; a setting closes it on all tracks to keep them in sync. Clicking a row moves the playhead. Settings are remembered. No new shortcuts. Click and clipping scans follow the same find, review, act pattern later. Presets (Trim Long Silent Pauses and so on) wait for P5 with the rest of the effects presets.

## 2026-10-15: first release is v0.1.1

The repository history was rewritten into one clean commit before going public, and the first `v0.1.0` tag and draft pointed at the old history. The first public release is therefore v0.1.1, so the number alone shows it came from the clean history. Version lives in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`; change all five together.

## 2026-10-16: QuickPass layout, key and transport fixes

QuickPass now has a Scan view and a Settings view with a preset list (built-in plus the user's own, saved with a name). Settings hold the silence level and time, the sound level and time, Find Levels, and what fixing does: remove (keeping an optional short pause so speech does not run together, default 100 ms), split, or mark. The Scan view lists findings; click selects a row and moves the playhead, Ctrl+click adds to the selection, Fix and Fix All act, Clear Fixed tidies the list. Fixes: clicking away from a text field (such as the Libraries search box) now releases keyboard focus, so Space plays and pauses again; Stop also ends a recording in progress; the transport buttons sit in the centre of the bar with zoom on the right.

## 2026-10-17: community feature requests

Seven groups of requests came in from the project's Discord group and are filed in `docs/backlog.md`. Decisions made while filing them:

- **VST2 is not planned.** The VST2 SDK can no longer be licensed, so a public VST2 host is a legal risk. VST3 (MIT licensed SDK) comes first, CLAP possibly after.
- **No OpenAPI spec.** The app has no HTTP interface and the privacy rule forbids network access. Schemas and generated TypeScript types cover the same need.
- **MCP endpoint is local and off by default.** It uses a companion program and a local pipe, starts read-only, and every assistant edit is a labelled, undoable History entry.
- **Scripting is sandboxed with no file, network or process access**, calling the same actions as the menus.
- **Alt+Drag for time stretch is not assigned.** New shortcuts need the project lead's approval. Until then stretch is a menu command.
- **Broadcast loudness gets two presets**, -23 LUFS (European) and -24 LUFS (US), instead of picking one.
- **Silence and breath management uses volume envelopes**, not splits, so clips stay whole.
- **Video preview needs its own decoder path.** A web view cannot step exact frames.
- ASIO, FFmpeg, Rubber Band and any plugin SDK need their licence terms checked and credited before they ship.

## 2026-10-17: loudness regions, Loudness Match, Turn Down, low-bit WAV, chapter export

- **Broadcast loudness by region.** The project lead chose the US standard as the default with a region setting. Regions: United States and Canada (ATSC A/85, -24 LUFS, -2 dBTP), Europe and the UK (EBU R128, -23, -1), Australia and New Zealand (OP-59, -24, -2), Japan (ARIB TR-B32, -24, -1). The region is saved once and used by Check Loudness and Loudness Match. A note reminds users that a broadcaster's own delivery spec wins.
- **Loudness Match (Effects menu).** Measures each selected clip on its own, or each track as a whole when nothing is selected, and changes clip gain to reach the target. Track mode moves every clip on the track by the same amount so the balance inside a track stays. Measurement leaves out track volume, pan and the Master (`clip_only`), since the change goes into clip gain. Rows that would push true peaks over the target's limit start unticked; we do not limit yet (that arrives with effects). One undoable step.
- **QuickPass Turn Down.** A fourth fix action lowers each silence with clip volume envelope points (10 ms ramps, default -15 dB) instead of cutting. Existing envelope levels either side are kept, and the dip adds to whatever the envelope was. Clips stay whole. New preset: Turn Down Breaths and Pauses. Breath detection here is level based, so it catches breaths quieter than speech; a dedicated breath detector waits for the effects engine.
- **WAV 8-bit and 4-bit IMA ADPCM export.** 8-bit is dithered PCM through the existing WAV writer. ADPCM is our own encoder for the public IMA format (block sizes 256, 512 or 1024 bytes per channel by sample rate, `fact` chunk with the exact length). Both read back through our own decoder and through FFmpeg in tests. The export dialog notes that both are lossy or noisy and not for masters. These depths only come from an explicit choice; "keep the source's depth" still rounds up to 16, 24 or 32.
- **Chapter markers and export.** Chapter becomes a marker type you can pick, and Edit > Markers > Add Chapter Marker works (at the playhead, or over the time selection). File > Export > Markers and Chapters writes a timestamp list, CSV or podcast chapters JSON (version 1.2.0 of the open format), with a preview and warnings for lists video sites reject (must start at 0:00, at least three chapters, each 10 seconds or more). Embedding chapters inside MP3 files waits for the metadata work (P7). A new `export_text` command writes only to the path the user picks in the save dialog.

## 2026-10-17: QuickPass scan types and the podcast clean-up preset

QuickPass now scans for three things, picked from "Scan for", each with its own presets and settings:

- **Silence**, as before. New built-in preset **Clean Up Podcast Interview**: cuts silences and the junk inside them in one pass. A cough, bump or click shorter than the speech time (300 ms) that sits inside a silence is treated as part of it and removed with it, keeping a 150 ms pause. Starting values: silence below -50 dB for 600 ms, sound above -40 dB. The project lead's own settings from his old workflow can replace these numbers once he has them.
- **Short noises** (coughs, bumps, clicks between sentences): sound above a level, no longer than a set time, with quiet on both sides so short words are never caught. Presets: Turn Down Coughs and Bumps (envelope dip of 30 dB, clips stay whole) and Cut Coughs and Bumps.
- **Clipping**: spots where samples reach a level near full scale (default -0.3 dBFS), found from per-window peaks the core now reports. Mark or split only, since cutting does not fix clipping.

Clicks inside speech need spectral analysis and wait for the effects engine; the option shows disabled with that reason. Preset "Remove Digital Dropouts" is renamed "Trim Short Digital Dropouts" to match the planned preset list.

## 2026-10-17: time stretch, Levels for every kind of playback, waveform checks

- **Time stretch (Clip > Time Stretch, Clip > Remove Stretch).** A clip gains an optional `stretch` field (`ratio`, `keep_pitch`); old files open unchanged and the session schema is regenerated. The clip keeps its source range; only how long it plays changes. Range 25% to 400%, with a note past 25% either way for speech. Two modes: keep pitch, using our own waveform-similarity overlap-add engine (`src-tauri/src/dsp/stretch.rs`, 30 ms frames, similarity search of a quarter frame; tests check length within 2% and pitch within a few hertz), and tape style, which reads the file as if its rate were scaled so pitch moves with speed. Envelope points and fades scale with the clip so they stay on the same words. Quick buttons fit 15, 30 and 60 second slots, and Fit to Time Selection moves the clip into the selection. Looped clips cannot stretch (and stretched clips cannot loop) to keep the model simple. Splits, trims and slips of a stretched clip account for the stretch. The clip title shows the percentage. The drag-the-edge gesture waits for the project lead's approval of a shortcut; until then it is the menu command. If our engine is not good enough on real voices, Rubber Band (GPL) is the fallback.
- **Levels panel follows what is playing.** It only listened to the multitrack transport, so it stayed flat while the Waveform editor or a Files, Drive Manager or Libraries preview played. It now follows the multitrack session, the Waveform editor and previews (the preview player reports peaks), showing whichever played last.
- **Waveform checks.** A clip whose waveform is ready but empty now says "No waveform data" instead of staying blank, raw peak bytes are accepted in any form the webview hands back, and a library row whose waveform failed shows a red line with the reason on hover. These are to pin down the blank MP3 waveforms reported on Windows, which do not reproduce on Linux.

## 2026-10-17: a version for every release

The project lead asked for the version to go up with every update. Each release bumps the last number (0.1.1, 0.1.2, ...); a finished phase bumps the middle number; 1.0.0 marks the first version stable for daily podcast work. Bumps are per release, not per commit. `npm run bump` changes all five files that carry the version at once, without a byte order mark, so they never disagree. The next release is 0.1.2.

## 2026-10-17: Alt+drag stretches a clip

Approved by the project lead. Holding Alt while grabbing a clip's left or right edge stretches the clip instead of trimming it: the audio range stays the same and the clip plays longer or shorter. The edge snaps like a trim (Shift turns snapping off), a label shows the percentage while dragging, and the clip keeps its pitch mode (keep pitch unless it was already set to tape style). Looped and locked clips trim as usual. One clip at a time.

## 2026-10-17: AAC export, Generate, Insert Silence, punch-in, recording offset, marker colors and notes

- **AAC (M4A) export uses the encoder built into the operating system.** The project lead's call: a bundled encoder only where a system has none. Windows has one in Media Foundation (every Windows 10 and 11 install), so AAC export works there at 44.1 or 48 kHz, mono or stereo, 96 to 192 kbps. The calls need `unsafe`, which the app crate forbids, so they live in a separate small crate (`src-tauri/os-aac`) and the app keeps its no-unsafe rule. macOS will use Audio Toolbox the same way; Linux has no system AAC encoder, so it will need a bundled one (FFmpeg's native AAC encoder is the GPL-compatible candidate; the Fraunhofer encoder's licence does not fit GPL). Other systems show AAC disabled with the reason. The Windows code is type-checked against the library's source but can only be compiled and tested on Windows (CI and the project lead's PC).
- **Generate Tone and Noise (Effects > Generate).** Writes a new 32-bit float WAV to a Generated folder beside the session and places it at the playhead on the selected track. Tone: sine at any frequency and peak level, with 5 ms fades so it never clicks. Noise: pink (default, like room tone) or white, at an average level.
- **Insert Silence (Multitrack > Insert Silence at Playhead, Effects > Generate > Silence, and the empty-lane menu).** Makes room at the playhead: clips after it move later and a clip under it is split. On every track by default (markers move too, keeping sync), or only the selected track. Locked clips in the way stop it with a message.
- **Punch-in.** With a time selection, Record starts a pre-roll before it (2 s by default), stops by itself at the end, keeps only the selected range, and replaces what was there on the recorded tracks. Without a selection, recording works as before. Multitrack > Recording Options turns punch-in and replacing off and sets the pre-roll.
- **Recording offset (latency compensation).** A setting in Recording Options trims that many milliseconds from the start of each take, so takes line up with what they were played against. The dialog explains how to measure it with a clap. Automatic measurement can come later.
- **Marker colors and notes.** Markers gain an optional color (the type's color when unset) and the Markers panel edits notes (the existing description field) on a second line under each marker. Click the swatch to pick a color; right-click it to go back to the type's color.

## 2026-10-18: editing batch (silence over a selection, audio types, Add Tracks, ad and social markers, embedded chapters, Playlist)

- **Insert Silence over a time selection.** With a time selection, Insert Silence offers to silence that range in place: clips are split at both edges and the audio inside removed, nothing moves. Without a selection it inserts new silence and pushes audio later, as before.
- **Audio types on clips.** Clips can be marked Dialogue, Music, Sound Effects or Ambience (Clip > Audio Type, and the clip right-click menu). Edit > Select > Clips of Audio Type selects every clip of a type. The Audio FX will use the same field when effects arrive. New optional field `audio_type`; old files open unchanged.
- **Add Tracks dialog.** Several mono or stereo tracks at once, with an optional base name ("Guest" gives Guest, Guest 2, Guest 3), placed after the selected track. Bus tracks wait for effects (they route audio through effect chains), and 5.1 surround tracks stay out of scope for podcast work; both show in the dialog as unavailable with the reason.
- **Ad slot and social clip markers.** Add Ad Slot asks for the contracted read length; the Markers panel shows the duration in red when the slot is off by more than 5 seconds. Add Social Clip marks the time selection. Both types can be picked in the Markers panel.
- **Chapters inside exported files.** Export Mixdown writes chapter markers into MP3 (ID3v2.3 CHAP and CTOC frames) and FLAC (Vorbis comment CHAPTERnnn tags), on by default when the session has chapter markers. A time-selection export carries only the chapters inside it, starting at 0. Our own writer, no new dependency; FFmpeg reads the chapters back from both formats in testing. AAC files do not get chapters yet; Windows' writer has no chapter support.
- **Playlist panel (Window > Playlist).** Range markers in an order you choose, saved in the session (`playlist`, undoable). Play All runs them back to back without moving clips; each row plays from there; Export Each writes one file per range, numbered in playlist order, in the last export format.
- **Already in place and checked:** Paste to New File and Mix Paste (Waveform editor).
- **Not in this batch:** markers in the Waveform editor (they need saving into the WAV file as cue points and moving with cuts), hearing the input through the speakers while recording, ASIO, Batch Convert metadata, AAC encoder-delay trim, `.aup3` import. HE-AAC is not offered by the encoder built into Windows, so it would need a bundled encoder.

## 2026-10-18: Waveform editor markers, input monitoring, Batch Convert tags; `.aup3` parked

- **Markers in the Waveform editor.** Markers are saved inside the WAV file as cue points (a `cue ` chunk with `LIST adtl` names, lengths for ranges and notes), the form most editors and samplers read. Other formats keep markers only while the file is open; the save notice says so. Cuts move later markers left and pull markers inside the cut to its start; pastes and inserts push them right; Crop keeps the ones inside and moves them to the new start. The Markers panel follows whichever editor is in front.
- **Input monitoring.** The Monitor Input button on a track header now works: while the track is armed, its input plays through the default output, mono inputs to both sides. It is software monitoring, so there is a short delay (the device buffers plus 10 to 30 ms); the queue to the speakers is capped at 80 ms so it never creeps up. An interface's own direct monitoring has no delay and is still the better choice when available. The output must run at the input's sample rate; if it cannot, monitoring stays off and the status bar says why. System audio inputs are never monitored (they are already what the speakers play). The tooltip warns to use headphones.
- **Batch Convert tags.** Keep each file's tags and markers (on by default) copies title, artist, album, year, genre, comment and track number into the output, and a WAV's markers when the output is WAV too (scaled to the new sample rate). Fields typed in the panel replace the file's own and can use the name tokens. Written into WAV (`LIST INFO`, placed before the audio so streaming readers see it), FLAC (Vorbis comments) and MP3 (ID3v2.3). Tags and embedded chapters keep each other when both are written. M4A outputs convert fine and show a note that tags are not written yet. Our own writers, no new dependency.
- **`.aup3` import parked.** The project lead's call: keep it as a possible later feature. What it would take is in `docs/backlog.md`.
- **ASIO stays open.** It needs the project lead's interface to test against and a check of the ASIO SDK licence terms before any build that includes it ships.

## 2026-10-18: effects, first batch (P5 starts)

The project lead asked to start the effects phase, with three pages of public help documentation on noise reduction and restoration, time and pitch, and filter and EQ effects as behavior references. They describe what such effects do; our names, controls, layouts and code are our own, and nothing was taken from any product's code.

- **Where effects run.** In the render thread that reads clips ahead of the audio device, never in the audio callback, so the real-time rule holds. Each clip's Voice Chain runs on that clip (after its gain and fades), then each track's chain on the track, before the fader. Export Mixdown and stems use the same renderer, so what you hear is what exports.
- **Look-ahead is compensated.** An effect that looks ahead (the Limiter) delays its output. The renderer reads that track or clip early by the same amount and primes the chain with the frames in between, so a limited track stays in sync with the others. The dry part of the Mix control is delayed to match.
- **Changing a chain restarts playback from the same spot**, like moving a clip. Sliders commit on release, not while dragging, so a drag is one undoable step and one restart. Smooth live tweaking can come later.
- **Effects are data.** The core lists every effect with its controls, ranges and defaults (`effects_catalog`), and the Voice Chain panel draws the controls from that list. Saved chains store values by key; missing keys take defaults and unknown effects stay in the file and are skipped, so old and newer files always open.
- **The first eight effects**, all original code: Parametric EQ (high-pass and low-pass at 12, 24 or 48 dB per octave, two shelves, three bands), Hum Cut (60 or 50 Hz and overtones), Dynamics (a compressor with soft knee), Limiter (look-ahead that never passes the ceiling, -6 dB by default per the loudness defaults), Breath Gate, De-Esser (a high shelf that dips only when S sounds flare), Speech Leveler (rides speech toward a target and holds still in pauses so room noise is not pumped up), and Gain. Filter coefficients follow the published audio EQ cookbook formulas, credited in `ATTRIBUTION.md`.
- **Voice Chain panel.** Clip Effects and Track Effects tabs, 16 numbered slots with colored badges, bypass, reorder and remove per slot, chain power, input and output gain, and Mix (dry/wet). Presets: the Voice chain presets replace the chain; Breath gate and EQ presets add one effect. Built-in presets are our own starting points for the names listed in CLAUDE.md; Noise Reducer is left out of them until it exists. Users can save and delete their own presets (stored in the app's settings).
- **Effects menu.** Dynamics and EQ and Filters list the effects; picking one adds it to the selected clip's chain (one clip selected) or the selected track's, and shows the panel.
- **Not yet:** Noise Reducer and Click Repair (next batch), chain meters, master chain (the master is mixed in the audio callback today; it moves to the render thread with buses), Pitch and Time effects, applying effects destructively in the Waveform editor, and the Audio FX.

## 2026-10-18: effects, second batch (restoration), and the look of QuickPass and Batch Convert

- **The project lead's call on the look:** QuickPass and Batch Convert keep the same layout and control set as the editors podcasters already know (same controls in the same places and order), with our own labels, icons, colors and spacing. No copied styling, wording or panel names. This keeps the legal guardrails and still feels the same in the hand.
- **Full effect set planned, renamed.** The behavior references cover noise and restoration, time and pitch, and filter and EQ effects. Every one gets an equivalent under our own name, built in batches. Restoration came first, at the project lead's choice.
- **Restoration effects built (original code):** Noise Reducer (learns the steady background per frequency from the quietest recent moments and turns it down under the voice), Hiss Reducer (the same, above a set frequency only), Room Reducer (models the decaying tail of a room and turns down what matches it), Click Repair (finds spikes far above the signal's usual sample-to-sample change and fills them with a smooth curve from each side), Clip Repair (rebuilds flattened peaks the same way, then lowers the level), DC Offset Fix. The spectral three share one streaming engine (40 ms frames, 75% overlap, same gains on both channels so stereo stays put). All report their latency, which playback and export already compensate.
- **Presets.** Podcast Voice, Podcast Voice 2 and 4 now start with Noise Reducer, matching the chain order in this file. New: Remote Guest Cleanup, and one-effect Repair presets (Remove Clicks, Repair Clipping, Reduce Hiss, Reduce Room Echo, Fix DC Offset).
- **Still to come in restoration:** Noise Print Reducer and Sound Eraser (both learn from a selection, so they need a capture step in the interface), and Phase Align for stereo.

## 2026-10-18: Batch Convert rework and Music Fit

- **Batch Convert, agreed layout.** The panel is now a file list (Name, Status, Stage), a Process with list (any Voice Chain preset, built-in or the user's, run on every file before it is saved; or nothing), and an Output Settings dialog holding naming (before and after text, or a template with tokens), where files go, replace existing, format, encoder settings, tags, and taking finished files off the list. Sample Settings has its own dialog: rate, channels with how much of each side goes into a mono file, and bit depth with dither on or off. Our own labels and look throughout.
- **Processing in Batch Convert** uses the same effects as playback. Mono files run through the chain as stereo and fold back. The chain's look-ahead delay is trimmed from the start and flushed at the end, so the new file is exactly as long as the old one and in time with it (tested with a limiter plus gain). Files with more than two channels convert but cannot be processed yet; the row says why.
- **Music Fit (Clip > Fit Music to Length).** Asked for on 2026-10-18 for music beds and ad slots. It finds the tempo and beats, fingerprints each beat by its harmony and tone, and finds joins where the music on both sides matches. To shorten it skips one section; to lengthen it repeats one section as many times as needed. The intro and ending are always kept. Whatever is left (under half a beat) is taken up by a stretch of a percent or two. The result goes on the track as grouped clips with 40 ms crossfades, so every join stays editable, and the whole fit is one undoable step. Music without a steady beat is refused with a pointer to Time Stretch. Our own analysis code, no new dependency.

## 2026-10-18: QuickPass repair scans

- **New scan types.** Click Repair (clicks, pops, mouth noise), Clip Repair (flattened peaks), and Mark Audio (the parts with sound, for marking or splitting) join Remove Silence and Short noises. The panel keeps the agreed layout: scan type, presets with save and delete, Scan and Settings views, a findings table (fixed, start, length, clip), Fix, Fix All and Clear Fixed, and a count of what was found and fixed.
- **Clicks and clipping are found in the core**, on each clip as it plays (gain and Voice Chain included), sample by sample, with the same detectors as the Click Repair and Clip Repair effects. Silence, short noises and sound still come from window levels on the interface side.
- **Repair keeps the multitrack non-destructive.** Fixing writes a copy of just the clip's part of its file, with only the chosen spots repaired and every other sample untouched, into a Repaired folder beside the session; the clip then plays the copy. The original file is never changed, and one undo puts every clip back. Looped and stretched clips are skipped with a note, since their timeline positions do not map one to one onto the file. Mark and Split still work for every type.
- **New presets:** Remove Clicks, Remove Mouth Clicks (sensitive), Repair Clipping, Mark Non-Silent Areas.

## 2026-10-18: effects, third batch (filters, pitch), and panel fixes

- **Filter and EQ effects built (original code, cookbook formulas):** Band EQ in 10 (octave), 20 (half-octave) and 30 (third-octave) bands, each band plus or minus 15 dB; Notch Filter with six notches of set depth; Precision Filter with Butterworth, Chebyshev and Bessel designs at 2nd to 8th order, as low-pass, high-pass, band-pass or band-stop; Curve EQ, a smooth zero-phase response through eight points applied in the spectrum; Center Remover, which takes out what sits in the middle of a stereo mix (usually the lead vocal) and keeps the bass. Elliptic designs and a drawn curve editor come later.
- **Pitch Shift built:** changes pitch without changing speed by stretching with the same pitch-keeping engine as Time Stretch, then reading it back faster or slower. Plus or minus 12 semitones with fine tune. Tested an octave up, an octave down and a third up. A fixed 75 ms delay keeps the output steady and is compensated like the Limiter's look-ahead. Formant keeping, Pitch Tune and Pitch Curve come later.
- **Presets.** Batch Convert no longer offers the per-voice track chains (Podcast Voice 1 to 4, Radio Announcer Voice, Voice Over, Remote Guest Cleanup); those belong on a host's track in the Voice Chain. The project lead's call. New one-effect Processing presets for both: Hard Limit to -0.1 dB, Voice-Over Compressor, Raise Pitch, Lower Pitch, Remove Vocals.
- **Voice Chain always shows a chain.** With nothing selected it showed only a hint and looked empty. It now follows the selected track, or the selected clip's track, or the first track, with a Track picker in the panel to choose another.
- **Smaller controls.** QuickPass's Scan and Settings tabs and its action buttons, and Batch Convert's footer buttons, were drawn at the browser's default size and wrapped in a narrow panel. They now use the panel's 11 px text at 20 px tall and stay on one line.

## 2026-10-18: effects, fourth batch: live chains, Waveform apply, learned prints, alignment

- **Live chain edits.** A Voice Chain change no longer restarts playback. The playback layout now covers only timing; chains are tracked apart. When a chain changes and its look-ahead stays the same, the new chain swaps into the render thread and is first warmed on the last stretch of input the old chain heard (the look-ahead plus 100 ms), so it picks up sample-accurate where the old one was (tested: swapping in an identical chain gives identical output). A look-ahead change (the Limiter's look-ahead control, for one) still restarts, since the input is read from a different point. The change is heard once the half second already rendered ahead has played.
- **Sliders apply while dragging**, about ten times a second, and one drag is still one undo step (consecutive edits to the same control merge). Controls that change an effect's look-ahead apply on release, so dragging them never restarts playback over and over; the core marks those controls by building the effect at the control's ends.
- **Chain meters.** Each track chain reports its peak in and out per rendered block, tagged with the block's position; the status call only hands over readings for audio the device has played, so the meters line up with what is heard. Clip chains are not metered yet.
- **Voice Chain in the Waveform editor.** The chain sits on the open file as a preview: it plays, but is not part of the file. Saving, spectral edits and every destructive edit work on the file without it, so a preview can never be saved by accident. Apply renders the selection (or the whole file) through the chain, warmed on a quarter second before the selection, with the look-ahead trimmed and a 5 ms blend at each end, then swaps the stretch in as one undoable edit and clears the preview. Effects menu entries add to the preview chain in the Waveform editor.
- **Noise Print Reducer.** Learn from Selection captures the noise (a pause with only the hum or fan in it) as 128 bands evenly spaced in pitch, stored in the effect's own settings so it saves with the session and travels in presets. The print is learned from the raw audio of that track or clip (no chain, unity gain). With nothing learned it changes nothing. Original code on the shared spectral engine.
- **Sound Eraser.** Same learning step, of the sound to remove (a chime, a siren). Each frame it reads how loud the sound is from the bands where the sound is strong, using one of the lower readings since other sound only adds to a band, and only acts when those bands agree with the learned shape, so a voice across the same bands is left alone. Tested: a chime at a third of its learned level comes out by more than 12 dB over a steady tone, and broadband sound with no chime is kept.
- **Phase Align (Clip > Phase Align).** Select two clips of the same sound on two tracks; the upper one is the reference. The core cross-correlates the raw audio (up to 30 s, 100 ms either way) and the interface moves the lower clip by the lag and flips its track's polarity if the best match is upside down, as one undoable edit, with the match percentage in the notice.
- **Elliptic Precision Filter.** Even orders 2 to 8, with passband ripple and stopband depth controls. Designed by the textbook method (Landen's transformation for the Jacobi elliptic functions), credited in `ATTRIBUTION.md`; tested for ripple, edge and stopband depth at every order.
- **Response graphs.** Every EQ and filter draws its response in the Voice Chain, measured by sending a click through the effect itself, so the graph is exactly what plays. The Curve EQ's points drag on the graph (frequency left and right, gain up and down).
- **Batch Convert normalize and fades.** A level row after the preset: normalize the peak to a level (-30 to 0 dBFS) and fade in and out by milliseconds (an S curve). Normalize and fade out read the file twice (the first pass runs the preset too, so the peak is the processed one); progress runs once across both.
- **M4A tags.** Our own writer for the MP4 item list (`moov/udta/meta/ilst`): title, artist, album, year, genre, comment, track number. Other boxes in the movie header (chapters) are kept. When the header sits before the audio, every chunk offset moves by the size change. Batch Convert now tags M4A files.
- **Music Fit plan choice.** The core returns up to three plans, best first, each joining at least two beats from any better plan; the dialog lists them with where each one cuts or which section repeats.

## 2026-10-18: Edit > Settings

- **Asked for by the project lead** with screenshots of a settings dialog as the behavior reference. Same idea (a page list on the left, one page of settings at a time, OK and Cancel), our own page names, wording, grouping and look. Pages that do not fit this app were left out (another product's memory sharing, video).
- **Pages:** General, Appearance, Audio Devices, Channel Routing, Autosave, Editing, Effects, Cache and Files, Markers, Multitrack, Clips, Playback and Recording, Spectrum Views, Time Display, plus two of our own: Loudness and Privacy.
- **What works now:** Ctrl+wheel zoom step and whether it zooms around the mouse or the playhead; the shape new fades start with; what the space bar does while playing (pause, or stop and go back); color overrides for the waveform, playhead, accent and selected lane; the output device for playback, previews and monitoring (falls back to the system default when unplugged); autosave on or off and its interval; showing the Voice Chain when adding from the Effects menu; exclusive solo (one undoable step); clip auto-crossfade; follow playhead; meter yellow and red levels; the recording latency offset, punch-in and pre-roll; time format; loudness region and target; cache sizes and clearing the waveform drawings (rebuilt on demand).
- **Shown greyed out with the reason**, per the rule for unbuilt controls: channel routing and driver type (with ASIO), buffer size, numbered session backups, edge crossfades in the Waveform editor, pan law (with buses), spectrum detail and range, timecode frame rate, scrubbing, the record countdown, the weekly update check (after the first public release, off by default).
- **One draft.** The dialog edits everything as one draft: OK applies it all, Cancel drops it. Settings that already lived in other places (the editor's time format and crossfade switch, Recording Options, the loudness region) are edited in the same draft and stored where they were, so nothing moved.
- **Cache clearing is limited to waveform drawings.** Edit results, untitled Waveform files and unsaved recordings may still be in use by an open file or session, so Settings shows their size but does not delete them.

## 2026-10-19: 0.1.3, podcast workflow batch

- **Speaker Balance (Multitrack > Speaker Balance).** Step 3a of the podcast workflow. Measures each voice track's integrated loudness raw (no Voice Chain, no fader, no pan), takes the quietest as the reference and brings the others down to it with clip gain, as one undoable edit. Coming down never pushes anyone into clipping. Differences under 0.5 LU are left alone. Voice tracks are the unmuted tracks with clips that are dialogue or untyped; music, sound effect and ambience tracks are skipped. A new `dry` mixdown option measures without any chain.
- **Host profiles (Multitrack > Host Profile).** Close Mic (gate -14 dB), Standard Mic (gate -20 dB) and Remote Guest (gate -30 dB) on the selected track, from the table in CLAUDE.md. Each replaces the track's Voice Chain with a starting chain ending in the profile's breath gate (attack 2 ms, hold 50 ms, release 200 ms): Podcast Voice for the mic profiles, Remote Guest Cleanup plus a 7 kHz low-pass for the guest. Remote Guest also sets the track's role to guest (Guest track mode). The track remembers its profile; Clear Profile removes the mark and leaves the chain. Track changes now carry `role` and `host_profile_id`.
- **Settings items that went live:** numbered session backups (each save first copies the previous file into a Backups folder beside the session, named with the date and time, keeping the newest 1 to 50; only our own timestamped names are ever pruned), a 3 or 5 second count-in before recording (press Record again to cancel), the name new markers start with, and the timecode frame rate (24, 25, 30, 50 or 60).
- **Master chain and buses held back, with a reason.** The fader choice for 0.1.3 was "instant faders, chains before them, the master chain hearing the mix after the faders." Building it showed the last part cannot hold together: faders are instant because the audio thread applies them, and effects can only run on the render thread, half a second ahead (the audio thread must never allocate or wait, and several effects allocate). So a chain that hears the faded mix necessarily hears fader moves half a second late. The real choices go back to the project lead: (a) when the master or a bus has a chain, the mix moves to the render thread and track faders lag half a second while it is on, with the master fader staying instant after the chain; or (b) master and bus chains run before their own faders only, and never hear track fader moves live (export would then also ignore track fader moves for those chains, so playback still matches export).
- **Still greyed out:** Waveform editor edge crossfades (the delete op needs the split pieces' ids to overlap them; planned with the next Waveform batch), scrubbing, spectrum detail and range, pan law (with buses), channel routing and driver type (ASIO), controllers, the update check, a light theme, moving the cache.

## 2026-10-19: fixes found while retaking the README screenshots

- **Edit > Settings did not open.** The dialog copied its starting values with `structuredClone`, which fails on the reactive object Svelte hands it, so the click did nothing. It now takes a plain snapshot first. Checked by opening every Settings page and pressing OK in a browser run of the interface.
- **Batch Convert's Normalize and Fade row took the file list's space.** The panel's grid had one row too few after the row was added, so the list was squeezed and the row stretched. The row now has its own grid row, wraps in two groups (Normalize, then the fades) in the narrow left column, and the panel can no longer grow wider than its column.
- **README screenshots retaken** on the current build with a demo session (generic HOST and CO-HOST names, no real host names): multitrack with the Voice Chain, the Waveform editor previewing a chain with the EQ graph, the spectrum view, Settings, Batch Convert and Export Mixdown. The old per-speaker shot is retired.

## 2026-10-19: Design principles, wording, Settings trim

- **Design principles written down** in `docs/design-principles.md`: keep conventions, make the expression ours; no AI unless the user turns it on; no "clone" or "alternative" wording in public.
- **"Donate" is gone from the code.** The Help item, link setting and action id are now "support" (`help.support`, `LINKS.support`).
- **Settings: Controllers page removed.** Settings only holds things this app has or plans. Channel Routing stays because ASIO is planned.

## 2026-10-19: Experimental Linux and macOS builds

- **Why:** a user asked for Mac and Linux. Windows stays the main target and the only tested one.
- **Linux:** CI job (clippy and tests) plus AppImage and deb on tagged releases. Marked experimental until someone confirms audio on real Linux.
- **macOS:** Apple silicon dmg on tagged releases, ad hoc signed only (no Apple developer account, no cost). Users open it with right-click Open. Experimental, untested by us. Cmd-for-Ctrl and Mac-specific audio checks are still later work.
- **Both** are separate release jobs that add files to the same draft and cannot fail the Windows release.
- **Workflows are delivered as `ci-linux-mac.zip`** because `.github/workflows` is a protected path.

## 2026-10-19: Waveform editor Save includes the Voice Chain

- **Bug report:** "effects and pitch changes did not carry over." In the Waveform editor, effects from the Effects menu (Pitch Shift included) were a preview, and Save left them out without saying so.
- **Decision (project lead):** the chain is on by default and Save writes it into the file, with no question. To save without it, bypass the chain first. Multitrack already worked this way: chains are saved in the session file and included in exports.
- **How:** Save and Save As apply the enabled chain to the whole file right before writing, as one undoable step ("Apply Voice Chain"), then clear the chain so it is not heard twice. A bypassed chain is left out. Cancelling the save dialog changes nothing.

## 2026-10-19: Experimental Linux and macOS builds

- **Why:** a user asked for Mac and Linux. Windows stays the main target and the only tested one.
- **Linux:** CI job (clippy and tests) plus AppImage and deb on tagged releases. Marked experimental until someone confirms audio on real Linux.
- **macOS:** Apple silicon dmg on tagged releases, ad hoc signed only (no Apple developer account, no cost). Users open it with right-click Open. Experimental, untested by us. Cmd-for-Ctrl and Mac-specific audio checks are still later work.
- **Both** are separate release jobs that add files to the same draft and cannot fail the Windows release.
- **Workflows are delivered as `ci-linux-mac.zip`** because `.github/workflows` is a protected path.

## 2026-10-19: Waveform editor warns before dropping a preview chain

- **Bug report:** "effects and pitch changes did not carry over." In the Waveform editor, effects from the Effects menu (Pitch Shift included) go into a preview chain, and Save left them out without saying so. They only reach the file through Apply in the Voice Chain panel.
- **Fix:** Save and Save As now ask "Apply the Voice Chain first?" (Apply and Save, Save Without Effects, Cancel) when the preview chain has an enabled effect. The notice after adding an effect says it is a preview and to press Apply.
- **Still open:** whether Effects menu items in the Waveform editor should apply immediately instead of previewing. Previewing lets you hear and tweak before committing, but it is easy to miss. Left for the project lead to decide.

## 2026-10-19: 0.1.4 user report fixes

A user report on 0.1.3 listed five problems. All five are addressed in 0.1.4.

- **Input picker was one long list.** Track inputs are now grouped: the default input and None first, then Mono and Stereo submenus, each split by device, with channels listed inside. The stored value did not change, so existing sessions keep their inputs.
- **Recording more in the Waveform editor was lost to the session.** The session kept the file's old length, so a clip could never reach the new audio. Now, when the Waveform editor saves a file the session uses, the session reads the file's new length (`set_media`, one undoable step called Update Changed File). Clips that ran to the old end run to the new end; clips past a shorter end are trimmed to it.
- **Effect settings opened below the slot list.** They now open in a floating window (see backlog).
- **Opus.** File > Open ignored `.opus` (the interface's list of audio types missed it), and importing was slow because the `opus-decoder` crate computed one FFT as a direct DFT. A patched copy in `src-tauri/vendor/opus-decoder` uses `rustfft` instead: a 7 minute mono file went from about 89 s to about 1.2 s to decode in our test build. A small `tone.opus` test file checks the length, level and pitch of the decoded tone.
- **Opening another file in the Waveform editor asked to save.** The file open now is set aside with its unsaved edits and undo history, and comes back as it was when opened again. Nothing is written to disk until you save. Quitting with set-aside unsaved files asks before discarding them.

## 2026-10-19: More 0.1.4 report fixes

- **Mouse wheel over the multitrack lanes zoomed nothing.** Plain wheel only scrolled the tracks; zoom needed Ctrl. Now the wheel over the lanes and the Waveform editor zooms (around the pointer or the playhead, per Settings), the wheel over the track headers scrolls the tracks, Shift + wheel scrolls sideways, and Ctrl + wheel always zooms. Edit > Settings > General can turn plain-wheel zoom off.
- **Loop Playback with no time selection played on into silence.** It now loops the whole session, from the start to the end of the last clip. With a time selection it loops the selection, as before.
- **The open session was missing from the Files panel.** It is now the first row (name, unsaved star, length, sample rate). Double-click shows it in the Multitrack view.
- **No way to pick the Waveform editor's recording input.** Edit > Settings > Audio Devices now has "Waveform editor records from" (system default, or any mono channel or stereo pair). Multitrack tracks still pick inputs in their headers. Edit > Settings itself did not open in 0.1.3; that was already fixed for 0.1.4.
- **Time Info did not follow Waveform editor playback.** It only ever showed the multitrack session. It now shows the open file, its selection and its playback while the Waveform editor is in front.
- **ASIO** was asked for again. Still planned with per-channel routing; it needs a real ASIO interface to build and test, and the ASIO SDK's license has to be checked against GPLv3 before it goes in.

## 2026-10-19: 0.1.5: Phase Rotate, effect automation, .sesx export, ASIO

- **Phase Rotate** (Effects > Stereo and Channels): turns the phase of every frequency by -180 to 180 degrees (one channel or both), flips either channel's polarity, and adds a 0 to 20 ms delay. It works on the spectrum with 75% overlapped frames (about 43 ms latency, compensated like every look-ahead). Asked for to fix music that sits partly out of phase.
- **Effect automation on clips.** Any setting of an effect in a clip's Voice Chain can change over time. The file format already had `EnvelopeTarget::EffectParam`; now playback reads it (every 256 frames the chain gets the new values). Effects that can take a new value in place (Phase Rotate, Gain) glide; others are rebuilt at the new value, which can click on fast moves, so Phase Rotate is the one to automate for now. In the lanes: the clip's envelope chip > Effect Setting picks which setting to draw (View > Envelopes > Clip Effect Settings shows them). Points move with the audio on split and trim. Track-level automation is later. Settings that change the look-ahead are not offered.
- **Export as .sesx, not save as .sesx.** Our file stays `.altaudio`, because a `.sesx` cannot hold Voice Chains, envelopes, loops, stretch or markers, and saving to it would quietly lose them. File > Export > Multitrack Session (.sesx) writes a copy with tracks, clips, levels, pan, mute, solo, lock and fades, and says what it left out. Our own importer reads it back the same (tested). Not yet checked by opening it in the other editor; the project lead will try it.
- **ASIO.** The ASIO SDK is dual licensed by Steinberg, proprietary or GPLv3; we use the GPLv3 option, so it fits our license. It is a Cargo feature (`asio`, off by default) because building it needs LLVM and the SDK, which cpal's build script downloads. Release builds turn it on, and fall back to a build without it if that fails. A separate CI job checks the ASIO build. Settings > Audio Devices picks System or ASIO; device lists follow the picked driver. Sample rate and buffer size come from the driver's own control panel. If the ASIO driver cannot open, the system driver plays. We use the name ASIO only to say what is supported, never the logo, per Steinberg's trademark rules. Not tested on real ASIO hardware yet.
- **The 3:17 FLAC that looked 15 minutes long in the Waveform editor.** Probing the file gives the right length (checked with 44.1 and 96 kHz FLAC). The likely cause: the Waveform editor fitted the file to the panel's width while the panel was still narrow, right after switching from Multitrack, so the view showed several times the file's length. It now fits again while the width settles, until you zoom or scroll. Waiting on the reporter to confirm.

## 2026-10-19: Release workflow fix

- **Old v0.1.1 files showed up in the v0.1.5 draft**, and Linux and macOS files never arrived. The `out/` and `portable/` folders from an earlier local packaging run were committed, and the workflow packaged into `out/` in the checkout, so it picked them up. Separately, the Linux and macOS jobs tried to add files to a draft by tag, which can fail silently for drafts.
- **Fix:** every platform builds in its own job, stages files in the runner's temp folder (never the checkout) and hands them over as build artifacts. A last job makes the draft from whatever built, with one `SHA256SUMS.txt` for all files, and warns when the installer was built without ASIO. `out/` and `portable/` are gitignored and removed from the repository.

## 2026-10-20: 0.1.6 tester report fixes

- **Only the first recorded take got the effects.** Not the chain: the Noise Reducer (and Hiss and Room Reducer, which share its noise tracker) learned the background from the digital silence between clips, decided the noise was zero, and stopped working from the second clip on. They now ignore digital silence and keep what they learned. A test renders three clips with gaps through Gain, Limiter and Noise Reducer and checks every clip is processed.
- **Waveform playback ran on past the end.** Playback in both editors now stops at the end of the last clip (not while looping, and never while recording).
- **Loop over a time selection did nothing.** The selection reached the core up to 300 ms late (view changes are batched), so pressing Play right after selecting looped nothing. Play now sends any waiting view change first.
- **The quick level box in the Waveform editor** only responded on its small dial. The whole box is the handle now, and up or right turns it up.
- **QuickPass in the Waveform editor** said there were no clips: it only looked at the multitrack session. It now scans the open file (Repair stays a multitrack action; the Waveform editor has the Click and Clip Repair effects).
- **Files panel right-click** gains Edit File and Insert into Multitrack (at the playhead on the selected track, or as new tracks) and Remove Unused Files.
- **Right-click menus:** a disabled row in a submenu closed the whole submenu, so a menu seemed to vanish over unbuilt items. It now stays open. The space below the last track gets the session menu too.
- **Envelope points** snap to 0 dB and center (hold Alt to place them freely).
- **Custom loudness target** (Settings > Loudness): your own LUFS and true peak, offered as Custom in Check Loudness and Loudness Match.
- **Meter response** (Settings > Playback and Recording): Fast, Medium or Slow. The peak marker always shows the true peak.
- **Blocky waveforms when zoomed in on short files.** The finest waveform drawing was one value per 256 samples. Files up to 10 minutes now get a 32-sample level, up to an hour a 64-sample level (about 22 MB at most). Cache format version 2; old caches rebuild by themselves.
- **Stretch in the Waveform editor** (Effects > Pitch and Time, or Clip > Time Stretch while the Waveform editor is in front): type the new length of the selection or file (30, 14.99, 1:02.5) and it is re-timed with the pitch kept, and what follows moves up or back. For spots that must hit an exact length.
- **Clip > Move to Track Above / Below.** Asked for as Alt+Up and Alt+Down; they have no default shortcut until the project lead approves one (Edit > Keyboard Shortcuts can set them now).
- **CI:** Linux jobs pinned to ubuntu-24.04 (ubuntu-latest moves to 26.04), and the Linux release build gets the extra packages and the extract-and-run setting the AppImage tools need without FUSE.

## 2026-10-20: roadmap audit and the second round of tester documents

- **Why:** the project lead asked whether the items in a new set of tester documents, and a seven-part request for scripting, time stretch, plugin hosting, ASIO, MIDI, markers and video, and podcast tools, were built, planned or new. No credits were available to build, so this was an audit and a documentation update only. No code changed.
- **Result:** most of the seven-part request was already planned in `docs/backlog.md` (added earlier this month) and several parts are now built. The backlog has a status table and a list of what remains. The document's menu screens, settings walk-through and manual pages became a grouped list of behavior to match, in our own names and layout.
- **Decisions kept:** VST2 stays out (the SDK is no longer licensed). No OpenAPI spec, because there is no HTTP API and adding one would break the no-network rule. The `.altaudio.session` style file names in the request are not used; our extensions are `.altaudio`, `.altemplate`, `.alworkspace`, `.alhost`, `.alkeys`, `.alprefs` and `library.json`. Scripting and the assistant endpoint stay off by default and local only. Rubber Band is a candidate for time stretch only after listening tests, with an `ATTRIBUTION.md` note, because it is GPL.
- **Decisions made:** Monkey's Audio and Windows Media formats are not planned (no maintained Rust codec for the first, proprietary and Windows-only for the second); the format menu says so. Control surface protocols come after generic MIDI-learn because they cannot be tested without the hardware. Other products' keyboard shortcut sets are not shipped as presets, and no new shortcut is added without the project lead's approval; candidates are listed in the backlog.
- **Open for the project lead:** what the window shows on launch (empty, last session, or new session); the master chain and fader behavior (unchanged from the earlier question); which shortcut candidates to approve.

## 2026-10-20: approvals and the third round of tester documents

- **Shortcuts approved.** The project lead approved using the common defaults tester documents listed ("the same shortcuts"). They are listed in `CLAUDE.md` and each is assigned when its feature ships. Shortcuts are not protected expression, and we still do not ship another product's full set or preset names. Where a key clashes with an existing one (Up and Down, Alt+Up and Alt+Down), the Waveform editor or Multitrack context decides, and Edit > Keyboard Shortcuts still lets users change them.
- **Launch window:** empty, not a session with tracks. A setting offers last session or new session.
- **Master and bus chains (the project lead had no preference, so the recommended option was taken):** chains run on the render thread half a second ahead; track faders then lag that long when a chain follows them; the master fader stays on the audio thread and is instant. Reason: the audio thread can never allocate or lock, and the other option (chains before their own fader) makes the fader feel dead on the track it controls. Reversible before any code is written.
- **Third document:** 228 pages of effect and multitrack manual text. Grouped into the backlog by effect family and by area, with status. OMF and Final Cut interchange export is not planned for now. Surround and the guitar amp suite are out of scope. Everything else is either built, listed, or part of the video phase.

## 2026-10-20: reference documents stay private; podcast AI feasibility

- **Rule.** The tester documents and their screenshots are private working material. They are never committed or published: `/reference/`, `*Bugs*.pdf` and `/private/` are in `.gitignore`, and `scripts/check-private-terms.mjs` (part of `npm run check`) fails the build if any term in `private/banned-terms.txt` appears in a tracked file. The list lives in `private/` so the names in it never reach the repo. Public docs describe features in our own words and name no other product. The source-to-feature mapping is kept in `private/`.
- **Podcast AI features** (text-based editing, filler and retake removal, studio sound, voice tools, clips, chapters, show notes, soundboard, remote recording) were checked for feasibility; the table is in `docs/backlog.md`. Decisions: everything stays local and optional; local transcription with word timestamps comes first because most of the rest depends on it; remote recording is not compatible with the no-network rule, so we keep Guest tracks and import separate recordings; language-model writing features stay outside the core and go through the optional local assistant endpoint rather than a bundled model; voice cloning needs consent, a visible label and no watermark removal before any code.
- **Update, same day:** the project lead judged the podcast AI ideas not feasible for this project. They are parked in `docs/backlog.md`, not scheduled, and dropped from the order of work. The earlier P7 plans (local transcription, filler word removal, Publish Package, Social clip markers) are unchanged.
- **Final scope, same day:** the project lead agreed with the feasibility advice. Planned: local transcription, transcript export, text-based editing, filler word removal, a Clean Voice preset, the soundboard. Shelved: everything else in that table (retake finder, edit for clarity, clip finder, chapter suggestions, language-model writing, text to speech, cloning, translation, studio sound model, remote recording, publishing, video layouts, built-in libraries).

## 2026-10-20: Settings > Devices crash logged as the first item for the next round

- Reported by a tester and reproduced by the project lead, also without an audio interface: the app closes when the Devices page opens. Cause not confirmed. Leading suspect is the ASIO driver list, which makes every installed driver load itself, and a native crash in a driver cannot be caught. Fix plan and the information needed are in `docs/backlog.md` ("Next round"). No code changed yet.
- Next-round order: this crash, the small certain items, assigning the approved shortcuts, then the larger build order.

## 2026-10-20: cache and files go to a default folder in Documents, changeable

- First asked for with nothing preselected, then revised the same day by the project lead: default to a designated folder in Documents and let people change it. Reason for the revision: a setup screen is friction, a visible default is easy to find, and Settings still offers Browse for every location. Logged for the next round, second after the Devices crash. The main risk is Documents being redirected into a sync service, so first run checks for that and warns. Layout, folders and trade-offs are in `docs/backlog.md` ("Next round"). Nothing built yet.

## 2026-10-20: live recording waveform must match the final waveform

- Reported as: Waveform editor recordings show nothing until Stop. The project lead then widened it: any recording, in either editor, must show exactly how the finished waveform will look, with no approximate picture swapped out afterwards. Reading the code showed why the multitrack picture changes at Stop: live blocks are 1024 frames and drawn by a separate path, while the finished file uses the peak cache (32 or 64 frames) and the normal renderer. Decision: build the peak cache incrementally while recording and draw it with the normal renderer, so live and final are the same data. Third in the next-round order. Not built.

## 2026-10-20: macOS microphone permission fix prepared

- Cause (from the tester's report): no microphone usage string in `Info.plist` and no audio-input entitlement, so macOS silently denies input and recording is flat. Prepared: `src-tauri/Info.plist`, `src-tauri/Entitlements.plist` and `bundle.macOS` in `tauri.conf.json` (checked against Tauri's config schema; not built or run on a Mac). Kept the ad hoc signature: there is no Apple Developer ID, so no notarization. A suggested `infoPlistPath` key was not used because the real key is `infoPlist` and a wrong key fails the build. Also planned: a clear note when input is silent. Listed as item 1b of the next round.

## 2026-10-20: long-job bugs logged (apply across files, export blocks the app)

- Reported: switching files during Apply to Whole File breaks the job; a multitrack export locks the app and a second copy offers to recover the session being exported. From the code: results are applied to the current file instead of the file the job started on; the export's progress overlay is modal although the work runs on a worker thread; recovery cannot tell a live copy's autosave from a crashed one. Fix plan (background tasks bound to their file, non-blocking export progress with Cancel, per-instance lock files for recovery) is item 3b of the next round in `docs/backlog.md`. Not built.

## 2026-10-21: creator feedback on chapters, ad markers and filler removal

- **Chapters:** embedded chapters and chapters JSON already exist. Added to the plan: chapter links and images, a title-length warning based on the major directory's published guidance, and saving the chapters JSON beside an export. Hosts differ on whether they read embedded chapters, so the plan does not promise a universal feed import.
- **Ad markers:** no standard exists; export them as a separate timestamp file, never as chapters.
- **Filler removal:** changed from "select all and cut" to a reviewed, per-item keep or cut with a minimum pause kept, short crossfades, shorten and turn-down options, and Cut All only after review. Reason: fillers can carry emotion and mass cuts break cadence. `CLAUDE.md` updated.

## 2026-10-21: 0.1.7 Devices crash fix and contributor kit

- Settings > Devices now runs its three lookups one after another, and the ASIO driver list is read from the registry instead of loading every driver. A driver is only loaded when the user turns ASIO on. Reason: loading drivers in parallel is the leading suspect for the instant close; unverified until run on Windows. If it still crashes, the next step is the crash-guard marker file.
- Added a contributor kit (CONTRIBUTING, ROADMAP with starter issues and project goals, issue forms, PR checklist). The goals section describes what users should be able to do and names no outside sources or products.

## 2026-10-21: 0.1.8 scope and choices

- Kept 0.1.8 to fixes that are small and certain; Invert and Reverse, the live recording waveform, export progress and the track-header wheel work went to contributor issues (ROADMAP.md). Reason: limited build credits, and each needs its own design pass.
- Crash recovery skips autosaves whose writing copy has a lock file touched in the last 150 seconds. Cost: after a real crash, restarting within 2.5 minutes hides the recovery offer until the lock goes stale. Chosen over a process-list check to stay portable with no new dependency.
- Apply Voice Chain checks that the same file is still open when the result arrives and refuses otherwise. A true background task with progress and Cancel is a contributor issue.
- Working files default to `Documents\Altered Audio Editor\Cache`, picked folder stored in `cache-folder.txt` in the app config folder. Recordings and untitled files stay inside that cache folder for now (not the Sessions and Templates subfolders planned earlier). Existing files are not moved; drawings rebuild.
- Silent-recording note triggers when the loudest input peak for a take of one second or more stays under about -66 dBFS.
- GitHub and Discord added to the Help link allow list (github.com and discord.gg hosts). The app still makes no network requests of its own.

## 2026-10-21 (second pass): live waveform, Invert and Reverse, export card, bulk selection

- Live recording waveform now uses the finished file's own peak form: the core reports 32-frame min and max blocks per channel, 16-bit, scaled and rounded as the peak builder does; the interface merges to coarser levels at 10 and 60 minutes and picks levels the way a finished file does; both editors draw it with the same code as clips. It replaces the old 1024-frame block path. Reason: nothing may be swapped or redrawn at Stop. The live data is not byte-compared against the finished cache yet (a contributor test); a partial last block under 32 frames is not drawn live.
- Reverse and Invert render the range to a new file in the working folder and replace it, like Stretch, so they are undoable and destructive only to the file's edit list.
- Export, bounce, stems and playlist export use a corner progress card (the core exports a cloned session). Other long jobs (save audio, merge, repair) keep the blocking dialog because they change the open session.
- Ctrl+wheel over track headers (one track) and Ctrl+Shift+wheel (all tracks) were requested by the project lead and are approved.
- Closing the session and working without one is logged as backlog 3e with a proposed start screen; not built.

## 2026-10-22: bug round 5

- Playback and previews open the chosen driver first, then the system driver if the chosen one has no output. Reason: ASIO drivers open for one program at a time and a recording holds it.
- Device lists keep the last non-empty result per driver (note shown). Reason: a busy driver returns an empty list, which looked like all devices were forgotten.
- Mouse wheel rule set by the project lead: lanes scroll tracks, ruler zooms time, track headers resize tracks. The "wheel zooms over the timeline" setting is gone.
- A blank, untouched session shows a start screen. The core still holds a blank session; a real Close Session command is backlog 3e.

## 2026-10-22: shortcuts and Space bar queued

- The project lead asked for every approved shortcut to be assigned, including for unbuilt features (disabled items with the chord shown), and for Space to play, or stop when playing or recording. Queued as backlog 3g for the next round, to be done at the desk. No shortcut changes were made yet.

- 2026-10-22: ruler drag becomes a pan, not a selection (backlog 3h), queued for the next round with 3g.
- 2026-10-22: middle-button drag pans the view (backlog 3i), queued with 3g and 3h.

- 2026-10-22: multitrack tab/panel menu and Track Visibility (hide, show only by kind or clips, presets) queued as backlog 3j. Needs a track `hidden` field.

- 2026-10-22: clip envelope selector menu (Add/Remove Effects, Rack Input, Output, Mix, Power) queued as backlog 3k.

- 2026-10-22: fade handles move below the clip title bar and get bigger and clearer (backlog 3l).

- 2026-10-22: clip waveforms get much higher contrast against the clip body (backlog 3m).

- 2026-10-22: ruler gets finer labels and ticks at every zoom; timeline extent defaults to 4 hours and grows only for longer content (backlog 3n).

- 2026-10-22: dragging a clip near the lane edge auto-scrolls the timeline with it (backlog 3o).

- 2026-10-22: Alt+wheel over lanes resizes track height with a vertical scroll view, never drawn as peaking (backlog 3p); conflicts with Alt amplitude zoom, resolve at the desk.

- 2026-10-22: Voice Chain rows get the power toggle left of the name, gear and remove at the right, no arrows or color codes, drag to reorder (backlog 3q). Effect editors get Presets and centered pop-ups; Dynamics becomes a transfer-curve editor with a segment table (backlog 3r).

- 2026-10-22: presets for most effects, with the Limiter editor layout as the pattern (backlog 3r d).

- 2026-10-22: added character voice chains (Godlike, Demonic, Evil Voice, Ethereal, Angelic) to the Voice Chain presets using pitch, EQ, dynamics and limiter. Reverb, delay, modulation and stereo imaging are queued as new effects (backlog 3s). Preset values from other tools are not importable and are not copied.

- 2026-10-22: fades get a drag handle to bend the curve freely (backlog 3t); the existing `curve` field is wired through the drawing, engine and export.

- 2026-10-22: while playing, a click in the lanes no longer moves the playhead; only the ruler does. The ruler triangle now sits on the same pixel column as the playhead line (multitrack and Waveform editor). The bottom horizontal scrollbar in the multitrack is removed, because the overview strip at the top scrolls and zooms the same range.

- 2026-10-22: panel tab strips lose the float and maximize buttons; active tab gets a menu icon, overflow gets a chevron list (backlog 3u). Float and maximize stay in the panel menu (3j).

- 2026-10-22: the panel menu opens from the active tab's menu icon or a tab right-click, with a Panel Group Settings submenu (backlog 3u, shared with 3j).

- 2026-10-22: QuickPass gets a Fix by dropdown on every scan and stops closing gaps by default (backlog 3v); Editor tab before Mixer (3w); left panels never scroll sideways (3x, partly done: QuickPass columns, Voice Chain, Batch Convert).

- 2026-10-22: QuickPass results list detail (verb buttons follow the Fix by choice, sortable Start, check marks, counts, rounded scan time) added to backlog 3v.

- 2026-10-22: Split Silence and Strip Silence behavior spelled out (backlog 3v); clip right-click menu audit queued (backlog 3y).

- 2026-10-22: Libraries get an Empty start option, deletable and reorderable bins, saved custom starter sets and an empty-state message (backlog 3z).

- 2026-10-22: built the 0.1.9 batch (backlog 3g, 3h, 3i, 3l, 3m, 3n, 3o, 3p, 3u, 3v, 3w, 3x). Space stops when playing or recording and the Pause/Stop setting was removed. Alt+wheel over lanes resizes the track and Alt+Shift+wheel zooms the waveform (Waveform editor keeps Alt+wheel for amplitude). Strip now leaves the gap open by default; closing gaps is an opt-in setting. Panel group buttons removed; floating lives in the panel menu. Small Tabs lasts for the session only. 3t (fade bending) and 3z (libraries) were left for a later version by the project lead.

- 2026-10-22: added a `hidden` field to tracks (backlog 3j). Hidden tracks leave the Editor and Mixer lists but still play and mix; the flag is optional and left out of the file when off, so old files load unchanged. Voice Chain rows reworked with drag reorder (3q). Clip envelope menu gained Add/Remove Effects; chain-level envelopes stay disabled until the engine supports them (3k).

- 2026-10-23: the web view's own right-click menu (Back, Refresh, Print, Share, in the system language) is blocked everywhere except text fields (bug report from a tester). The app's own menus are unaffected.

- 2026-10-23: the multitrack right-click menu for empty space now also opens when no session is open (items that need a session are disabled with a reason). File > Export > Markers and Chapters works on the open file in the Waveform editor, using its markers, and saves beside that file by default (tester request).

- 2026-10-23: empty-space right-click menu lined up with the tester's reference: Groups and Bounce gain the missing entries (shown disabled until built), Ripple Delete gains Time Selection in Selected Clips (disabled), the video track entry is removed. Our Marker entries keep their own names (Range, Chapter, Ad Slot, Social Clip).

- 2026-10-23: broadcast and CD features stay in the plan (project lead). Added CD Track and Cart Timer marker kinds (Rust enum, schema, TS, Markers panel, menus), Add Subclip Marker, and 16 new shortcuts assigned to the items we have (CLAUDE.md table). Disabled items hold their chords: Alt+B, Ctrl+Shift+G, Alt+Backspace. Video and 5.1 stay out.

- 2026-10-23: the right-click and marker work ships as 0.1.10, a bug-fix release on top of 0.1.9 (docs/release-0.1.10-plan.md). FCPXML export and MCP control noted in the backlog for later.

## 2026-10-24: bus tracks, sends, master chain and sidechain

Built on the 2026-10-20 decision (chains on the render thread, track faders lag, the master fader stays instant). Proposed as a contribution; the project lead decides whether it goes in.

- **Mix graph (`engine/graph.rs`).** Everything between a track's clips and the master fader now runs in one place on the render thread: track chains, track faders and pans, outputs, aux sends, bus chains and faders, and the master chain. The renderer now only renders clips (with their clip chains). Mixdowns, stems, loudness checks and Speaker Balance use the same graph, so export still sounds exactly like playback.
- **Two shapes, so plain sessions lose nothing.** With every track going straight to the master, no sends, no master chain and no sidechain, the graph runs only the track chains and hands each track to the audio thread, which applies faders as before (instant). Routing a track to a bus, turning on a send, putting an effect on the master or using a sidechain moves the whole mix to the render thread; track and bus faders are then heard about half a second late and the master fader stays instant. The Mixer says "Faders lag ½ s" under the master while that is so. Level changes ramp over one block instead of stepping, so faders never click. A bus that nothing feeds changes nothing.
- **Look-ahead stays sample exact.** Each chain may delay its sound (limiters, spectral effects). The graph holds every route back just enough that all of a bus's inputs arrive in step, so the mix is delayed by one fixed amount; the renderer runs that far ahead and the graph is primed with it. A click on a direct track and the same click through a bus with a 5 ms limiter land on the same sample (tested).
- **Routing order and loops (`session/routing.rs`).** Tracks and buses run in an order where everything comes after what feeds it, counting outputs, sends and sidechain keys. Any edit that would feed sound back into itself is refused ("That routing would feed the sound back into itself.") and changes nothing; the Mixer and Voice Chain lists leave such choices out. A damaged file with a loop still plays: the edge that closes the loop goes to the master.
- **Sends.** Each send has a level, its own pan, on/off and pre- or post-fader. Post-fader follows the fader but not the track pan. Pre-fader ignores fader and pan. Both follow mute and solo. Turning a send on or off needs no restart; adding, removing or retargeting one restarts playback in place, like other routing changes.
- **Solo through buses.** Soloing a bus plays it and everything that feeds it. Soloing a track plays it through its bus and its send buses. Exclusive solo (Settings) unsolos tracks and buses alike.
- **Sidechain.** A new optional `sidechain` field on an effect slot names the track or bus whose sound drives the effect's detector. Dynamics and Breath Gate use it (for example, music ducked under a voice, or a gate opened by another mic). The key is the source's sound after its Voice Chain and before its fader, so turning the voice down or muting it does not change the ducking. Inside a chain the key is held back by the look-ahead of the effects before it, so key and signal stay lined up. Clip chains do not take a key. This is the live version of auto-ducking the backlog mentions; the one-setting Auto-Duck dialog is still to do.
- **Ops (all undoable).** `add_bus`, `remove_bus`, `restore_bus`, `move_bus`, `set_bus`, `set_sends`, `output` on `set_track`, and a `bus` target for `set_effects`. Removing a bus sends what fed it to the master, drops sends to it and unkeys effects listening to it, and undo puts all of it back in one step. A key may keep pointing at a removed track, so undoing the removal brings the ducking back.
- **File format.** `sidechain` is optional and left out when unset; buses, outputs and sends were already in the format (scaffolding since P1), so old files open unchanged and there is no version bump. Schemas regenerated.
- **Interface.** Multitrack > Add > Bus Track (Alt+B, approved 2026-10-23). The Mixer shows bus strips after the tracks (tinted, marked BUS; right-click or double-click to rename, right-click to delete), and every track and bus strip has an output picker and its sends (drag a send's level sideways, P for pre-fader, the dot for on and off). The Voice Chain's Track Effects picker lists buses and the Master, and clicking a bus or the Master strip shows its chain, with meters. Dynamics and Breath Gate settings windows gain "Listen to". `.sesx` export writes every track straight to the mix and says how many tracks and buses lost their routing.
- **Editor (after the first tester run, who expected buses on the timeline and a send on every track).** Bus tracks show as rows below the audio tracks: a header with mute, solo, volume and pan, and a lane that holds no clips and says how to route to it. The header view switch's Sends button now works: every track and bus header shows its output and its sends, with "+ Send" on each. The track right-click menu gains Output To and Add Send To. The Add Tracks dialog can add stereo buses, the Editor toolbar has "+ Bus", and the right-click Track submenu adds mono or stereo buses. One send and output control (`SendList.svelte`) serves the Mixer and the Editor.
- **Not in this change.** Reordering or resizing bus rows in the Editor, Show Only Bus Tracks, hardware outputs in the output picker, track automation of bus levels, learning a noise print on a bus, and the Auto-Duck dialog.
- **Alt+Up and Alt+Down on clips (tester report).** Move to Track Above and Below (built in 0.1.6) did nothing when a Voice Chain row still had keyboard focus: the Editor's lanes stop the browser's default on press, so clicking a clip never took focus away, and the row used Alt+Up and Alt+Down to reorder its effects. A click on anything that cannot take focus now leaves the focused row, button or list, as a plain web page would (containers marked `tabindex="-1"` do not count as focusable). Moving clips also skips hidden tracks, the same as the Editor lists them.
- **Editor rows (tester requests).** Each track and bus header has a grab strip on its left edge, in the track's color, to drag it up or down (the whole header still drags too). Buses sit anywhere among the tracks: a bus stores how many tracks are above it (`position`, optional, display only), so moving a track never drags a bus along, and dragging a bus between two tracks is one undoable step. Tracks on the default color used to change color when moved, since the default follows the row; moving a track now fixes the current color of every default-colored track in the same step. Right-click a track for Track Color..., a bus for Bus Color... (the palette or any custom color). A Master row closes the Editor: its volume, its meter, and an fx button that shows the master Voice Chain.
- **Mono buttons (tester request, for mastering).** Tracks and buses have a Mono button (MO in the Editor and Mixer): it folds left and right into one centered signal after the Voice Chain and before the fader, pan and sends, so pan still places it. It is part of the mix (saved as an optional `mono` field, heard in exports) and applies live without a restart. The master's Mono button is a listening check instead: the audio thread folds everything that plays to mono, at once. It is not saved and never changes an export, so a check cannot end up as a mono master by mistake; a mono file is still a choice in Export.

## 2026-10-24: VST3 plug-ins

Proposed as a contribution, with the rest of the bus work. Follows the plan in `docs/backlog.md` ("Plugin hosting"): VST3 only, in a separate process.

- **Crash isolation.** Every plug-in runs in a host process of its own: the editor's executable started again with `--plugin-host` (or `--plugin-scan <bundle>` to read a bundle). No second program to install or sign. The hosting code is its own crate, `src-tauri/plughost`, because talking to plug-ins needs unsafe code, which the app crate forbids. A plug-in that crashes, or does not answer a block within 4 seconds, is bypassed (its dry sound still delayed by its look-ahead, so the track stays in time), the slot shows why in red, and Restart Plug-in starts it again. Scanning works the same way: a bundle that crashes while being read is listed as failed.
- **Pipes, not shared memory.** Audio goes over the host's stdin and stdout in blocks (a kind byte, a length, then interleaved f32 plus any control changes; JSON for everything else). Playback renders half a second ahead on the render thread, so a pipe round trip per block costs nothing audible, and it needs no unsafe code on the editor's side.
- **Live, and kept running.** Playback keeps one host per chain slot for as long as the session uses it, so a plug-in's window, settings and inner state carry on across stops, starts and chain edits (only the values that changed are sent; a chain holding a plug-in is not warmed up again on audio the plug-in already heard). Mixdowns and stems get fresh hosts of their own, loaded with the slot's saved settings, so an export never disturbs playback. Removing a slot from the session stops its host.
- **Settings.** Plug-in controls are stored like any effect's (`p<parameter id>`, normalized 0 to 1, so they can be automated); everything else set in the plug-in's own window is saved as `plugin_state` on the slot (the plug-in's component and controller state, base64; an optional field, so old files are unchanged). The interface polls running plug-ins twice a second: controls moved in a plug-in's window, and its settings after a change or when its window closes, come back into the session as one undoable "Plug-in Settings" step. Save, Save As and exports fetch every running plug-in's settings first. Values given at load or moved while stopped are handed to the plug-in with a zero-length block (allowed by VST3), so they count in saved settings before playback starts.
- **Latency.** Each plug-in reports its look-ahead; the mix graph compensates it like any effect's. When a plug-in changes it (switching modes), playback starts again from where it is so every track stays aligned.
- **Plug-in windows.** On Windows the host opens a plain window and lets the plug-in draw into it; a window that hangs never freezes the editor. Elsewhere, and for plug-ins without one, the plug-in's controls show in the effect window as sliders. Linux and macOS plug-in windows are later work, and macOS bundles are not loaded yet.
- **Plug-in Manager (Effects menu).** The standard VST3 folders (which can be turned off) and the user's own (Add Folder, Remove), Scan for new and changed bundles, Rescan All, every plug-in found (maker, kind, look-ahead, whether it has a window) and every bundle that failed, with the reason. Results are cached in `plugins.json` in the app's config folder. Plug-ins show in the Voice Chain's Add effect list under Plug-ins (VST3), on clips, tracks, buses and the master.
- **Not in this change.** Monitoring a live input through a plug-in while recording (it needs a low-latency path of its own), sidechain inputs on plug-ins, instruments (they need notes: added the same day with MIDI tracks, below), plug-in presets in the Voice Chain preset list, and immersive formats (an object panner such as an Atmos one needs multichannel buses and a renderer; the app is stereo).
- **Tests.** A test plug-in built from the `vst3` crate's example (gain, a 32-sample look-ahead, saved settings and a crash switch) is built by the tests and put in a real bundle. The host crate's test scans it, processes audio, checks look-ahead, control changes, block splitting, saved settings and a crash; the app's test scans a user folder, mixes through the plug-in with the editor's own executable as host, checks timing and level, restores settings in a fresh host, and checks that a crash or a missing plug-in leaves the mix playing. The Windows window code is checked to compile for Windows; it has not run on Windows yet.

## 2026-10-24: MIDI tracks and VST3 instruments

Proposed as a contribution with the bus and plug-in work (the tester asked for MIDI tracks with tempos, notes and a VST3 instrument).

- **MIDI tracks are tracks.** A track has a kind (`kind: "midi"`, left out of the file for audio tracks), so a MIDI track has everything a track has: Voice Chain, fader, pan, mute, solo, mono, output, sends, and it can key a sidechain. It holds MIDI clips instead of audio clips (the core refuses the wrong kind with "Audio clips go on audio tracks, MIDI clips on MIDI tracks.") and one optional instrument, an effect slot holding a VST3 instrument.
- **Beats, not samples.** MIDI clips and their notes are placed in beats (`start`, `length`, and each note's `pitch`, `velocity` 1 to 127, `start` and `length`), against one session tempo and meter (`tempo`, default 120 BPM in 4, left out of the file at the default). Changing the tempo moves the notes with it. Tempo changes along the timeline are later work.
- **Ops (all undoable).** `add_track` with `midi: true`, `set_midi_clips` (the whole list for a track: every clip edit, the piano roll's included, is one step) and `set_tempo`; `set_track` takes `instrument` and `clear_instrument`. Old files open unchanged; schemas regenerated.
- **How notes become sound.** The renderer plays each MIDI track's notes through its instrument, and what the instrument plays is the track's sound, before its Voice Chain. Notes go to the instrument as early as its look-ahead, the way clip chains read early, so an instrument with look-ahead stays in time and the mix graph does not change. Starting or jumping into the middle of a note plays it from there; a loop or a skip lets every note go. The instrument is told the tempo. Mixdowns get a fresh instrument of their own, like any plug-in. The session's end counts MIDI clips, so playback and export reach the last one. A track without an instrument (or with one that is missing or crashed) is silent and nothing else breaks.
- **Host protocol.** Audio blocks to the plug-in host now carry note events (frame offset, on or off, pitch, velocity); the host hands them to the instrument as VST3 events, split across blocks at their frames. `Tempo` is a new request. A plug-in with a note input and no audio input counts as an instrument (also any whose category says Instrument): the scan now lists instruments instead of skipping them, the Voice Chain's effect list leaves them out, and MIDI tracks offer them. `plugins.json` goes to version 2 so the next scan reads every bundle again and finds instruments in bundles scanned before.
- **Interface.** Multitrack > Add > MIDI Track, "+ MIDI" in the Editor toolbar and MIDI in the Add Tracks dialog (no new shortcuts). A MIDI track's header picks its instrument from those scanned and opens the instrument's window; Record and input monitoring are hidden on MIDI tracks. The lane shows bars and beats and each clip's notes; double-click empty space for a one-bar clip, drag a clip to move it and its right edge to change its length (both snap to beats), right-click for Edit Notes, Duplicate, Mute, Rename and Delete; Delete and Select All work on MIDI clips too. The piano roll (double-click a clip) adds a note on click, moves and resizes notes on a chosen grid (bar, beat, 1/8 to 1/32, triplets, or off), deletes with double-click, right-click or Delete, and sets velocity in its own lane or for the picked notes; Done or Escape keeps the changes as one step, Cancel drops them. The tempo and beats per bar sit in the Editor toolbar. Settings changed in an instrument's window come back into the session (as for effects) and are saved with it.
- **Not in this change.** See the backlog: a free (non-snapping) stretch for MIDI clips once clip stretching covers them (requested by the tester), hearing notes while drawing, recording from a MIDI keyboard, `.mid` files, tempo changes along the timeline, quantize, controllers and sustain.
- **Tests.** The test plug-in gains a test instrument ("Altered Test Synth": no audio input, a note input, a steady level while any note is held, from the note's exact frame). The host crate's test plays notes across blocks and through a reset; the app's test scans the bundle (the synth is listed as an instrument and kept out of the effect list), mixes a MIDI track through it and the gain plug-in on its Voice Chain, and checks the note starts and stops on the exact sample, plays from the middle, follows a tempo change, sets the session's end, and that no instrument means silence.

## 2026-10-24: plug-in scans no longer hang

- **Tester report:** a scan sat for ten minutes and found nothing; a single bundle "took too long to load and was skipped". The scanner waited for each scan process to finish before reading what it printed. A plug-in with many controls prints more than a pipe holds (about 4 KB on Windows), so the scan process waited for the editor to read it while the editor waited for it to finish, until the one-minute limit. Real plug-ins nearly all have that many controls; the test plug-in has two, so the tests never filled the pipe. The scanner now reads while the scan runs (tested with a 300 KB answer).
- Bundles are now read four at a time, the Plug-in Manager shows how far the scan is and which bundle it is reading, and plug-in processes start COM and OLE on Windows, as Windows plug-ins expect of their host.
- **Second report: "It crashed while loading, so it was skipped."** The scan opened a bundle once to list its plug-ins and again inside each plug-in it read; closing that second copy told the plug-in's code to shut down (`ExitDll`) while the first copy still used it. The VST3 SDK counts these calls, so the test plug-in never minded, but plug-ins that do not count them (JUCE-based ones, which is most commercial plug-ins) shut down under the scan and crashed it before it answered. A bundle is now opened once and shared, and nothing is closed before the scan answers.
- **Scans keep what they got.** The scan process now prints one line per step: the bundle's plug-ins by name first, then each one as it is read. A plug-in that crashes part way is still listed (marked ⚠ in the Plug-in Manager, with where it stopped and the Windows crash code in words, such as "a file it needs is missing (DLL not found)"); its controls and look-ahead are learned when it runs. A bundle that dies before naming anything fails with the same detail. Text plug-ins print themselves is ignored. Failed and partly read bundles are tried again at every Scan, and `plugins.json` version 3 rereads everything once.

## 2026-10-24: plug-ins open in their own window, a shorter Add effect menu

- **Tester requests, restated as behavior** (the request compared both to another editor; per the guardrails, reframed here): opening a plug-in should show the plug-in's own interface, not a list of sliders; and adding an effect should be a short menu of families that open as submenus, not one long list.
- Clicking a plug-in's name or its settings button (and adding a plug-in) opens the plug-in's own window. The slider list is still there: the ☰ button, or Show Controls in the slot's right-click menu. A plug-in with no window of its own, or one that stopped (so Restart Plug-in can be reached), opens the slider list as before.
- "+ Add effect" is now a button that opens the effect families as submenus (the same menu as the slot right-click's Replace With). Plug-ins sit under VST3, grouped by type (from the plug-in's own categories, such as Reverb or Dynamics; Other when it has none) and then by maker. VST (version 2) stays listed as not supported.
- Add MIDI Track is in the Editor's right-click menus too: the empty lane's Track submenu and the track header menu.

## 2026-10-24: plug-in scans can be stopped, and no longer wait on helper programs

- **Tester report: a bulk scan froze.** A scan process that took too long was ended, but the editor then waited for its output pipes to close. Some plug-ins start helper programs (licence checks, background services) that inherit those pipes and keep them open after the scan process is gone, so the wait never ended and the scan never finished. Now, once a scan process has ended, the editor takes what it printed within two seconds and moves on.
- A scan process that has printed its last line is done, even if the plug-in then hangs while the process closes (some do, unloading their code); the editor ends it at once instead of waiting out the minute.
- **Stop Scan.** The Plug-in Manager's Scan button becomes Stop Scan while scanning, and closing the window during a scan stops it too. Running scan processes are ended, no new bundles start, everything read so far is kept, and bundles not reached are read at the next Scan.
- Tests: fake scanners that leave a helper holding the pipes, hang after finishing, or are stopped part way all return within seconds.

## 2026-10-24: tester round (track picking, Waveform zoom, file-only imports, piano roll, instrument picker)

- **Instrument picker did nothing.** Pressing on a track header starts a row drag unless the press is on a control, and dropdowns were not counted as controls, so the instrument list (and the automation mode list) never opened. Dropdowns, labels and links now count.
- **Which track the Voice Chain works on.** The row whose chain the Voice Chain panel shows (track, bus or master) gets an accent outline and an FX tag, so it is always clear where effects go. Picking a track in the panel's own list now selects it in the Editor too. The grab strip's tooltip says a click selects the track.
- **Waveform editor zoom.** Zooming out stops when the whole file fills the view, instead of showing empty time past the end. Zooming in now goes down to 32 pixels per sample. Past 8 source frames per pixel the waveform is drawn from the file's exact samples (read by a new core command, `media_frames`), as a line through them with a dot on each sample once they are 6 pixels apart, through each piece's gain, envelope and fades. Looped and stretched pieces keep the peak drawing. The ruler gains steps down to 0.1 ms.
- **Importing files without a session.** The app always has a session to hold the Files panel. A never-saved session with nothing in it (no clips, MIDI clips, markers, buses or effects) is no longer listed as Untitled Session, marked unsaved, autosaved or offered for saving, even after files are imported; the files simply sit in the Files panel for the Waveform editor. As soon as something goes on the timeline it is a session as before.
- **Piano roll.** A Snap switch next to the grid size. Dragging near a note's left end stretches its start (the end stays), near its right end its end, the middle moves it. Shift-click and Shift-drag (a box) pick several; moving or stretching one picked note does the same to all of them, with the grabbed note landing on the grid. Copy, Cut and Paste (buttons and Ctrl+C, Ctrl+X, Ctrl+V, standard shortcuts inside the dialog) paste at the last spot clicked, marked with a line; pasting past the clip's end lengthens the clip to the next bar line. The grid runs two bars past the clip's end, shaded, so notes there can be seen and moved back.
- **Fix (same day, tester report: no tracks could be added).** The Editor's start screen showed for any never-saved session without audio clips, markers or buses, hiding its track rows. So after File > New Session, or after adding mono, stereo or MIDI tracks, the tracks never appeared and files dropped there did not land. The empty-session rule above had also applied to new sessions made on purpose. Now both apply only to the blank session the app opened with (`SessionStore.isScratch`): never saved, its tracks as they were at launch, and nothing in it. A session made with New Session or opened from a file, or any track or clip added, shows the tracks and counts as a session to save.
- **Fix (same day): zoomed-in Waveform went blank on Windows.** Raw bytes from the core come back to the interface as an ArrayBuffer in some webviews and as a typed view or plain array in others (the peak cache already allowed for this); the exact-samples reader assumed an ArrayBuffer, failed on Windows, and drew nothing in its place. A shared `rawBytes` helper reads all three. The peak drawing now stays up whenever exact samples are not ready or cannot be read, and a file that cannot jump to a spot is read from the start instead.
- **Voice Chain tint (tester request).** The Voice Chain panel takes the color of what it is working on: the selected clip's color (or its track's) on Clip Effects, the track's or bus's on Track Effects, the accent for the master. Its surfaces and outlines are mixed from the theme's dark values and that color, so the lighter and darker parts keep their order. There is one dark theme; a light theme would use a lighter mix. The FX tag in the Editor stays.
- **Fix (same day): new tracks looked like they were not added.** They were, below the rows on screen, and the Editor did not scroll to them, so with six tracks filling the view nothing seemed to happen. A newly selected track or bus (a new one is always selected) now scrolls into view when it is off screen. Found by running the real app under a virtual display and driving it over WebDriver (tauri-driver).
- The Editor's FX tag sits on the grab strip, written sideways, so it no longer covers the automation list.

## 2026-10-24: Phase Wheel panel (tester request)

- **Restated as behavior** (the request pointed at another editor's panel): a panel that shows, while audio plays, how two signals line up frequency by frequency, with a choice of which two and of how many samples are analysed, so slower computers can use a lighter setting. Our own design and name: Phase Wheel, in the Window menu, not in the Default layout.
- **Capture.** The audio thread writes each output frame (after the master fader and the mono check) into a fixed ring of 32,768 frames of atomics: two relaxed stores a frame, no allocation, no locks (`engine/scope.rs`). Reads may tear against a write; for a picture that is fine.
- **Analysis (core, `scope_phase`).** The newest 1,024 to 16,384 frames, Hann-windowed, both signals through a real FFT. Per bin: the phase of one relative to the other, the level (0 at -72 dBFS, 1 at full scale) and the pitch on a log scale. Plus the correlation over the window. Signals: left, right, mid (L+R) and side (L-R); the app plays in stereo, so there are no surround channels to pick yet.
- **Picture.** Each frequency is a dot: its angle is the phase (straight up when the two move together, straight down when opposite and they would cancel in mono, ±90° to the sides), its distance from the center its level, its color its pitch (red low to violet high). Dots leave a short trail. A correlation bar under the wheel runs from -1 to +1. It refreshes about 15 times a second while anything plays (session or Waveform editor) and holds the last picture when stopped.
- Tests: in-phase, opposite and quarter-turn tones give 0, half a turn and +90° at the right level, correlations +1, -1 and 0; the ring returns the newest frames in order after wrapping.
- **Vertical zoom bar (tester request).** The track scrollbar on the Editor's right edge always shows its thumb (full height when every track fits), with grips on both ends. Dragging an end zooms vertically like the timeline's zoom bar: the thumb covers the share of the session that fits the view, and every open track takes the same height so that it does, previewed live and applied as one undoable step, keeping the other end in place. Double-click the bar to fit every track in the view at one height. Before, the thumb only appeared when tracks overflowed and its ends scaled each track by its own size.
- **New Session names.** The suggested name is the first "Untitled Session N" with no session folder of that name in the folder it will be saved in (`session_next_name`), instead of a count since the app started.
- **Fix (same day): adding a MIDI track froze the Editor (tester report).** A stereo track added fine; a MIDI track did not show, nothing after it updated, and the track headers stopped drawing part way down. The MIDI track header lists the instruments, keyed by effect id, and Svelte throws on two items with one key. On a real system the same plug-in is often installed twice (two scanned folders, or an old copy beside a new one), giving two registry entries with one class id. The registry now keeps one entry per class id (the fully read copy, else the first), on every scan and when `plugins.json` loads; the Editor's instrument list also drops duplicates, and the Plug-in Manager's lists no longer key by id, so a list can never break on them again.
- Errors nothing else catches (in an interface update, an effect or a promise) now show in the status bar, and a session listener that throws is reported and skipped instead of stopping the others, so a fault is visible and the rest of the interface stays current.

## 2026-10-24: instruments that load slowly, wheel zoom, analysis colors (tester round)

- **No sound from VST instruments (tester report).** Play waited 5 seconds for playback to be ready, and the first time an instrument (or any plug-in) played, it was loaded inside that wait. Real instruments often take longer (licence checks, sample libraries), so playback gave up ("The audio device did not respond") and nothing sounded. The test instrument loads in milliseconds, so the tests never saw it. Now plug-ins and instruments start loading in the background as soon as they are in the session (every edit, and opening a session; `instance::warm`), one start per slot (a second request waits for the first rather than starting another), and Play waits up to 30 seconds when the session has plug-ins. Tested: an instrument warmed in the background is running without playback asking for it.
- **Mouse wheel (tester request).** Over the Multitrack lanes the plain wheel now zooms in time around the pointer, as in the Waveform editor; over the track headers it scrolls the tracks; Alt+wheel still resizes tracks and Shift+wheel scrolls in time. A switch for it (on by default, shared with the Waveform editor) is now in Settings > General.
- **Phase Wheel.** It redraws on each screen refresh while playing, up to 60 times a second (Refresh: 15, 30 or 60, for slower computers), one request in flight at a time. Dot colors now follow real frequency, 20 Hz to 20 kHz on a log scale (the output rate is noted when playback starts), and run around the whole color wheel from red to magenta by default, with a key under the wheel.
- **Analysis colors (tester request).** The spectrogram (quiet and loud) and the Phase Wheel (low and high notes) each take two colors, blended around the color wheel between them: right-click the spectrogram (Spectrogram Colors...) or the Phase Wheel, or Edit > Settings > Appearance. Saved with the app's settings; Default goes back to the built-in colors (the spectrogram keeps its original palette until a color is picked).

## 2026-10-24: tester round (Phase Wheel layout, follow playhead, close zoom, drop preview, copy by dragging)

Several requests compared behavior to another editor; per the guardrails they are restated here as behavior, in our own design.

- **Phase Wheel, laid out by frequency.** On the tester's phase-shifted file the right channel's phase against the left rose smoothly from about 4° at 20 Hz to 133° at 20 kHz, fully coherent. The first wheel put loudness on the radius, drew one dot per FFT bin and measured the angle the other way, so a clean relationship came out as a scattered cloud turning the wrong way, with the colors not matching the key. Now the distance from the center is the frequency (20 Hz in the middle to 20 kHz at the ring, the same log scale as the color key), the angle is the phase of "Compare to" against "Signal" (clockwise when it leads), and the spectrum is split into 128 log-spaced bands, each measured over all its bins (summed cross spectrum), so a steady relationship is one steady dot per band and a delay or phase shift draws one clean curve. Brightness is the band's level; dot size how steady its phase is across the band (coherence).
- **Follow Playhead lets go.** During playback, moving the view away from the playhead by hand (overview bar, wheel, scrollbar, zoom) pauses following until the playhead is back in view or playback starts again, in the Multitrack and the Waveform editor. The follow's own paging does not count as a move.
- **Playhead triangle.** The ruler canvas was set to the lanes' width but stretched by `flex: 1` to fill its row, which became wider than the lanes when the track scrollbar grew; the triangle drifted right of the line, more so toward the right. The ruler now keeps exactly the lanes' width.
- **Close zoom in the Multitrack.** It now zooms in to 32 pixels per sample, as the Waveform editor does, and past 8 source frames per pixel each clip is drawn from its file's exact samples (a line, with a dot on each sample once they are 6 pixels apart). Exact samples come from one shared cache (`stores/exact-samples.ts`); looped and stretched clips keep the peak drawing.
- **Drop preview.** While files dragged from the system or within the app hover over the lanes, the Editor shows where each would land: a box per file, one after another from the pointer, on the track under it or as a new track below the last, with its name and length. The drop router passes the hover position and the files to the panel (`onMove`). Audio dropped on a MIDI track now goes to a new track instead of failing.
- **Copy by dragging: Alt+drag a clip (proposed; a new mouse gesture, for the project lead to approve).** Holding Alt when releasing a clip drag puts copies where it was dropped, on any track, and leaves the originals; grouped clips copy as a new group; "Copy" shows while dragging. Alt on a clip edge still time-stretches it. One undoable step.
- **Files panel (tester request).** Removing files that clips on the timeline use asks first: remove them with those clips (one undoable step), keep them (removing only the unused ones), or cancel. Before, used files were silently skipped, so nothing could be removed from a session in use. Dragging from empty space in the list draws a box that picks every file it touches (Ctrl or Shift adds to the picked ones). The panel's toolbar gains New Session and New Audio File, before Import Files and Import Folder.
- **CI gate.** The privacy check flagged a method named `fetch` in the exact-samples cache (a name only; it calls the local core). Renamed; local checks now gate on each command's exit status rather than on its printed summary.

## 2026-10-24: clip pitch and stretch types, Phase Wheel follow and density, ruler scrub, files kept across sessions

- **Restated as behavior** (the request pointed at another editor's clip settings): a clip can change its pitch in semitones (-24 to +24) without changing its length, and its stretch picks how it works: keep the pitch for a single voice or instrument (monophonic), keep it for music with several notes at once (polyphonic, longer analysis frames), or change pitch with speed like tape (varispeed). A clip can also be marked to be worked out ahead (rendered) rather than live. Playback and export sound the same either way here, so the mark only keeps files from other editors intact.
- **How pitch works.** The file is read faster by 2^(semitones/12), which raises the pitch and shortens it, then the pitch-keeping stretch lengthens it by the clip's ratio times that factor, so it fills the clip again. The stretch range for this inner step is 1/8 to 8. Finer settings (analysis window, transient sensitivity, formants, precision) are stored; only the window changes the sound for now.
- **Phase Wheel.** 1,024 bands instead of 128, so the wheel fills in like a cloud; dot size follows the level. While stopped it analyses the mix (or the Waveform editor's file) just before the playhead, rendered in the core (`scope_phase_at`), and follows the playhead as it moves. Its choices (signals, samples, refresh up to 120 a second) live in the settings, so every file and session uses them.
- **Ruler.** Click or drag on the ruler and the playhead follows the mouse (both editors). While playing, playback moves there on release. The middle mouse button still slides the timeline. Replaces the earlier drag-to-slide on the ruler, at the tester's request.
- **Files across sessions.** A new or opened session adds its files to the Files panel and keeps those already there, instead of replacing the list. A file listed twice takes the session's id, which its clips use. Close Unused Files clears the rest.

## 2026-10-24: .sesx plug-ins, buses and stretch; drop a session to open it

- **Import.** VST3 plug-ins in effect racks on clips, tracks, buses and the master come across in slot order with their saved settings and on/off state. In the file, a plug-in's settings are base64 of the component and controller lengths as 64-bit numbers, then both parts; we turn that into our own form (a 32-bit component length, then both parts). The class id is written as four groups of eight hex digits; its byte layout differs by platform, so the importer tries both against the scanned plug-ins and otherwise uses this platform's. Plug-ins not scanned on this computer still come in, keep their settings and are named in the notice, so a scan or install brings them back. The other editor's built-in effects cannot be hosted; they are counted and named in the notice.
- **Buses and routing.** Bus tracks become buses (name, level, pan, mute, effects), placed where they sat among the tracks, and each track's output follows. Master level and effects come across. Automation is still left out.
- **Stretch.** A clip's stretch element brings its ratio, pitch (semitones), type (single voice, several notes, or varispeed), live or rendered mode and its finer settings. A stretched clip's source points are stored in stretched time in that format, so the importer divides them by the ratio (checked against the tester's session, where the same take appears stretched and not).
- **Export** (File > Export > Multitrack Session) writes the same things back: stretch and pitch, and VST3 plug-ins with their settings on clips, tracks and the master. Built-in effects, buses and loops are still left out and counted.
- **Drop to open.** Dropping a `.altaudio` or `.sesx` file anywhere on the window opens it, with any audio files dropped along with it, the same as File > Open.

## 2026-10-24: Properties panel and stretch handles

- **Restated as behavior** (the request pointed at another editor's clip settings panel and its corner handles): a panel that shows the selected clip's details (start, length, natural length, file) and its stretch and pitch: mode (Off, Live, Rendered), type (Single voice, Several notes, Varispeed), stretch in percent, pitch in semitones with -1 and +1 steps and Reset, and finer settings under Advanced. With several clips selected a change applies to all of them, as one undoable step. Our own name: Properties (Window menu, and Clip > Stretch and Pitch..., also on the clip right-click menu).
- **Stretch handles.** A toggle in the timeline options (beside Follow Playhead) shows a white triangle in each top corner of every clip that can stretch. Dragging one stretches the clip from that side, the same as Alt+drag on the edge, without holding Alt. The setting is saved with the other editor settings. Clip titles show the stretch and any pitch change ("125% +3 st").
- **Fix.** Changing a clip's length kept only the speed and pitch mode and dropped any pitch change and type; it now keeps them. Remove Stretch (and Mode Off) returns the clip to natural speed and pitch.

## 2026-10-24: loading speed, plug-ins side by side, clips on top cover, wheel

- **Loading.** Measured on a stand-in for the tester's session (80 files, 23 tracks, 259 clips, 27 plug-ins): reading the `.sesx` takes about 30 ms and building every waveform cache about 1 to 2 seconds in the core. The slow part was the interface: each file's waveform arriving redrew every track lane (80 files times 23 lanes). A lane now redraws only when one of its own files changes, which halved the time the window was busy. Waveform caches build up to four at a time (was two). Plug-ins in an opened or imported session start loading a few at a time (half the processor's cores, two to six) instead of all at once, so dozens of heavy plug-ins no longer slow the whole computer while the session opens.
- **Plug-ins side by side.** Each plug-in runs in its own host process and the mix waits for its answer. Tracks whose chains hold a plug-in, and that listen to no other track, now run their chains at the same time on separate threads before the rest of the mix, so a session with many heavy plug-ins no longer adds up their times every block. Buses, sidechained tracks and the master still run in order.
- **Restated as behavior** (the request pointed at another editor's overlapping clips): on one track, a clip on top covers the clips under it. They come through only where the top clip fades: under its fade in they fade out as it fades in, and under its fade out they fade back in. Where the clip underneath has its own fade across the same span (a crossfade, as the automatic crossfade makes), both play through their own fades. A later clip in the track's list is on top, as drawn. This replaces layering, where a clip fully inside another played along with it. Imported `.sesx` clips keep their stacking order.
- **Wheel.** Over the ruler and the overview the wheel zooms in time; over the lanes and track headers it scrolls the tracks up and down; over the track scrollbar it zooms vertically (every open track the same height, one undoable step once the wheel stops). Ctrl + wheel still zooms in time anywhere, Alt + wheel still resizes the track under the pointer. The "wheel zooms" setting now applies to the Waveform editor only.

## 2026-10-24: track header Effects view, routing in the header, effects in any slot

- **Restated as behavior** (the request pointed at another editor's track header): the header's Mix view grows with the track. A taller track shows its input, then its output (the master or a bus), then its automation mode, then its sends with "+ Send". The separate Sends view is gone; buses show their output and sends the same way.
- **Effects view** (the fx button above the headers): each track's and bus's Voice Chain in its header: the chain's power, then the numbered slots, each with its power and name. Click a name to open the effect (a plug-in in its own window), the arrow or an empty slot to add, replace, bypass or remove. Drag an effect to another slot to move it, or onto another track's or bus's slots (or the Voice Chain panel) to copy it with every setting, plug-in settings included. Each change is one undoable step.
- **Effects in any slot.** An effect can sit in any of the 16 numbered slots, with gaps (`position` on the slot; effects still run top to bottom in list order). Every empty slot in the Voice Chain offers "+ Add effect" for that slot (later ones show on hover). Moving an effect into a taken slot moves the one there down. `.sesx` import keeps each plug-in's slot number, and export writes it.
- **Dragging uses pointer events**, not the browser's drag and drop: the window's file drop turns that off on Windows, which is why reordering effects in the Voice Chain did not work there.

## 2026-10-24: instrument picker grouped like the Add effect menu

- A MIDI track's instrument is picked from a menu instead of a flat list: instruments by type (Piano, Synth, Sampler and so on, from the plug-in's own categories), then by maker, with No Instrument at the end and the current one checked. The word "Instrument" is left out of the type, as "Fx" is for effects, since every entry is one.

## 2026-10-24: hear notes while editing, right-drag erase, menus that fit the window

- **Hearing notes.** In the piano roll a note sounds through the track's instrument when it is drawn, picked up, moved to another pitch or given a new velocity, and the keys on the left play their note when clicked. The core plays it on the preview output (`midi_audition`): note on, held for the note's length (0.15 to 1 second), note off, then a short tail. The preview player now takes generated sound as well as files. A note cut short by the next one is still let go, so it never hangs on. Nothing plays while the session is playing, since the instrument is busy then. The note is heard without the track's effects.
- **Erasing.** Holding the right button and dragging over notes erases each one it passes over (a right-click still deletes one). The changes stay one undoable edit with the rest of the piano roll's.
- **Menus.** A menu or submenu taller than the window scrolls instead of running off the bottom, and submenus are placed against the window beside their row (left of it when there is no room on the right). Scrolling a menu closes its open submenu. Plug-in names sort with numbers in order ("2" before "10").

## 2026-10-24: a reverb plug-in on a MIDI track (tester report)

- The tester heard no reverb from a VST3 reverb on a MIDI track during playback, while built-in effects worked. Checked with a real open-source reverb (Dragonfly Plate Reverb, from the distribution's packages, unpacked into a scratch folder) after the test synth on a MIDI track: its tail rings in export and in playback alike, so the mix path itself is sound (`a_real_reverb_rings_on_a_midi_track`, run with REVERB_DIR set).
- One weak spot fixed on the way: when a plug-in reported an error from its processing call, the host passed the dry sound through even if the plug-in had filled its outputs. Some plug-ins do report errors while processing normally, so the host now keeps whatever the plug-in wrote, and passes the sound through untouched only when nothing was written.
- Still open: which reverb and instrument the tester used, to reproduce it on Windows.

## 2026-10-24: mixdown with only MIDI tracks

- Multitrack > Mix Down to New File (and File > Export > Session Mixdown, Go to End, Zoom Out Full) measured the session by its audio clips only, so a session with only MIDI tracks showed them greyed out ("no clips yet"). They now use the session's end with MIDI clips included, as the core's mixdown already did.

## 2026-10-24: Mix Down to New File opens in the Waveform editor

- **Restated as behavior** (the tester asked for the mixdown to open as a file in the app rather than asking where to save it): Multitrack > Mix Down to New File (Entire Session, Time Selection, Selected Clips) renders the mix into a new untitled 32-bit float file and opens it in the Waveform editor, with no save dialog, the same way Paste to New File works. It counts as unsaved work; Save As puts it on the drive. Plug-ins' latest settings are saved into the session first, progress shows as for an export, and it can be cancelled. File > Export > Session Mixdown still writes straight to a file of your choice.

## 2026-10-24: drag MIDI clips between MIDI tracks

- A MIDI clip dragged up or down onto another MIDI track moves there, keeping its notes and its place in time (plus any sideways move, snapped to beats); that track's instrument plays them. With Alt held it is copied instead (new ids), the same proposed Alt+drag copy gesture as audio clips, which still needs the project lead's approval. The track under the pointer is outlined while dragging. Both tracks change in one undoable step. Audio and bus rows are not drop targets for MIDI clips.

## 2026-10-25: spectrum zoom and options, zoom toward the pointer

- **Restated as behavior** (the request pointed at another editor's spectral display and its right-click menu): the mouse wheel over the Waveform editor's spectrum zooms time, as over the waveform. Over its frequency scale it zooms the frequencies, keeping the frequency under the pointer in place, never past 0 Hz or the Nyquist frequency of the file's sample rate, never narrower than 40 Hz. A right-click on the spectrum offers Zoom In, Zoom Out and Zoom Reset (Frequency); Hertz or Notes on the scale; More Logarithmic, More Linear, Full Logarithmic and Full Linear (five steps between linear and log); Increase and Decrease Spectral Resolution (analysis frames from 512 to 16,384 samples, 2,048 by default); and Spectrogram Colors. No shortcuts are added. The view settings last for the run of the app, across files.
- **How.** The core's spectrogram takes the view's row edges in Hz and a frame length; without them it draws the edits' fixed log axis as before. Spectral selections stay on that fixed axis, so a box, lasso or brush stays on the same sounds while the view zooms or changes scale.
- **Zoom toward the pointer.** Over the time ruler (Waveform editor and Multitrack) the wheel always zooms toward the pointer, whatever the wheel anchor setting says for the lanes, and the Waveform ruler zooms even with "wheel zooms" off. The wheel over the track scrollbar zooms the track heights toward the track under the pointer: that spot keeps its place in the view.

## 2026-10-25: Parametric EQ graph editor

- **Restated as behavior** (the request pointed at another editor's parametric equalizer): the Parametric EQ's window opens with a large graph of its response over the sound. Each band is a node: drag it sideways for frequency and up or down for gain (the high-pass and low-pass move sideways only). A band's width (Q) shows as a dashed span with a handle at each end; drag a handle, or turn the mouse wheel over the node, to narrow or widen it. Double-click the high-pass or low-pass node to switch it on or off. Hovering or dragging shows the band's frequency, gain and Q. Behind the curve is the spectrum of what is playing (after the whole chain and the master, 20 Hz to 20 kHz, -96 to 0 dBFS), live while playing; when stopped, the audio just before the playhead (the session's, or the Waveform editor file's). Each drag is one undoable step, the same as the controls below the graph.
- **How.** A new core command (`scope_spectrum`) analyses the playback ring while playing, or renders the mix before the playhead while stopped (the same render the Phase Wheel uses when stopped). The graph is its own component (`EqGraph.svelte`, maths in `eq-graph.ts`); the Voice Chain panel only chooses it for the Parametric EQ, so the change there is small.

## 2026-10-25: Phase Curve

- **Restated as behavior** (the request pointed at another editor's per-frequency phase shifter): a new effect, Phase Curve (Filter and EQ), turns the phase of each frequency by its own angle along a curve of up to eight points, leaving every frequency's level as it was. It is for restoration: lining up a second mic that is out of phase only in some frequencies, or undoing a filter's phase smear. Our own name and layout.
- **The curve.** Points are frequency and angle. The curve runs straight between them on a log frequency scale, or smoothly through them with Spline on (the default), and holds level beyond the first and last points. Range sets ±180° or ±360°. Channel picks both, left or right. FFT size (1,024 to 65,536 samples, 8,192 by default) sets the frame length: longer follows the curve more finely in the low frequencies, at more look-ahead (reported as latency, so the chain stays in time).
- **Ready for automation.** Each point is two ordinary numeric controls (`p1_freq`, `p1_phase` up to `p8`), plus `points` for how many are in use, so the points can be automated like any other control once automation recording arrives; the effect already takes new points, spline, range and channel while playing. Only a new FFT size rebuilds it.
- **Graph editor.** Drag a point; click empty space to add one; double-click or right-click a point to remove it (two always stay); Reset gives a flat curve at 0°. Controls for unused points are hidden below the graph.
- **.sesx import.** The other editor's phase shifter now comes across as Phase Curve. Its saved settings, read from the tester's sessions, are 32-bit floats: the sample rate; the axis ends at 6 and 7 as shares of half the sample rate; the point count at 10; then each point as two numbers from 0 to 1, position along the axis and phase (0.5 is 0°). The axis is taken as a log scale and the phase range as ±180°; neither is confirmed, and two other settings in it are not yet understood, so channel and FFT size keep our defaults. More than eight points are thinned evenly. The import notice says how many came across.

## 2026-10-25: Effect windows use dials and value fields

- **Restated as behavior** (the request asked for effect windows that look more like another editor's): an effect's settings window shows each setting as a small dial with a number box under it, one column per band or group (High-pass, Band 1, Point 1 and so on), instead of a long list of sliders. A whole Parametric EQ fits under its graph with no scrolling. The look is our own: the same dials as the track headers.
- **Using them.** Drag a dial or its value up or down to change it (Ctrl for fine steps, Shift for coarse), or turn the mouse wheel over the value. Click the number box to type a value ("1.5k" is 1,500 Hz); Enter sets it, Escape leaves it. Double-click a dial for its default. A group's On switch is the dot in its heading; switched off, its controls dim. Choices stay drop-down lists and other switches are On/Off buttons. A drag or a wheel turn is one undoable step.
- **How.** `EffectControls.svelte` and `ValueField.svelte`, with the maths in `effect-controls.ts`. The Voice Chain panel only swaps its slider list for the new component, so the change there is small.

## 2026-10-25: Sessions keep their audio in their own folder

- **What.** A saved session can hold every audio file it uses in its own folder, so the folder can be moved, backed up or handed over whole. Importing audio into a saved session copies it into an `Audio` folder beside the session file, and the session and the Files panel use the copy. The original is never moved or changed. Files already anywhere inside the session folder (recordings, earlier copies) stay where they are. Importing the same file again finds its copy (same name, size, and first and last 64 KB) instead of copying twice; a different file with the same name gets a numbered name. A copy is written under a temporary name first, so a copy cut short never looks finished.
- **Settings > Session Media.** Copy imported audio always (the default), ask each time, or never; the folder name (Audio by default); "When saving, copy in audio still outside the session folder" (on by default), which catches files imported before the first save and working files such as untitled mixdowns; and "Leave library files where they are" (on by default, since libraries keep their own copies).
- **File > Collect Session Media** copies everything the session and the Files panel use into the folder at any time, library files included. Collecting is one undoable step: Undo points the session back at the originals (the copies stay on disk).
- **How.** The core copies (`media_copy_in`, `session/collect.rs`). The Files panel gets a placing step that runs before new files are listed, so every import path (the Files panel, drops on tracks, Insert Files, bounces) uses the copy. Moving existing media is `set_media` ops plus a Files panel repath, combined into one command. Waveform drawings are rebuilt once for the copies, since their cache is keyed by path.

## 2026-10-25: Editing one channel in the Waveform editor

- **What.** A stereo file shows an L and an R button beside the level scale. Switching one off dims that channel, and edits then reach only the channel still on: Amplify, the level HUD, Normalize, Silence, fades, Reverse, Invert, Voice Chain apply and spectral edits. Delete and Cut silence the active channel instead of removing time, since one channel can't get shorter than the other. Copy with one channel on remembers which channel it came from. Paste with one channel on writes over that channel from the selection or playhead, keeping the file's length, so copying the left channel onto the right is: right off, select, Copy; left off, right on, Paste. A one-channel copy pasted with both on fills both. Edit > Activate Left Channel and Activate Right Channel (Up and Down, from the approved table) pick one channel alone, or both again. Switching both off is not possible: switching off the last one switches the other on. Each file opens with both on. Playback is not affected.
- **How.** The Waveform editor's file is an edit list of clips, so a one-channel edit is rendered: the core (`wave_channel_edit`) applies the edit to a copy, renders the range before and after, and takes each channel from one or the other; the interface swaps that range in as one undoable step. Stretch and Crop change length and still work on both channels.

## 2026-10-25: Time Info times can be dragged and typed

- **What.** Time Info shows the playhead, then a small table: Start, End and Duration for the time selection and for the part of the timeline in view. Drag any of these left or right to move it (one pixel moves as far as one pixel of the timeline; Ctrl for fine steps, Shift for coarse), turn the mouse wheel over it, or click it to type a time in the current display format (Enter sets it, Escape leaves it). Moving the playhead works while playing. Changing the View times scrolls or zooms the editor. When there is no time selection but clips are selected, the row reads Clips and shows their span, read-only. Works in both editors.
- **How.** `TimeField.svelte` and `time-info.ts`. The editors report their lane width (`laneWidths`) so the View row can show and set the visible range. Selection and view changes are view changes, not edits, as everywhere else.

## 2026-10-25: Shaped Noise Reducer

- **Restated as behavior** (the request pointed at another maker's noise reduction plug-in): a new effect, Shaped Noise Reducer (Restoration). Learn from Selection takes a print of the noise, as the Noise Print Reducer does. Then each frequency works as its own gate: louder than its threshold, it passes; quieter, it is turned down by up to Reduction. The threshold follows the learned noise, moved up or down by Threshold and by five shaping bands (a bell, low shelf or high shelf each, with frequency, gain and width), so more can be removed in one range (rumble, hiss) and less in another (the voice). Knee softens the step at the threshold. Attack and Release set how fast each frequency opens and closes. Adaptive lets the print follow a noise that drifts, learning only from frames that sound like noise alone. Output can be the cleaned audio or only what is being removed, to hear what is lost. Our own name, layout and look.
- **Graph.** The window shows the sound (filled), the learned noise (grey) and the threshold (orange) on one dB scale. The core lines the print up with the spectrum view, so a steady noise reads the same on both. Each shaping band is a node on the threshold: drag it sideways for frequency and up or down to raise or lower the threshold there, turn the mouse wheel over it for width, and double-click to switch it on or off. Each drag is one undoable step.
- **How.** `dsp/effects/shaped.rs` builds on the Noise Print Reducer's print and frame engine (75% overlap, both channels share gains). The graph's curves come from the core (`shaped_noise_curves`), so the drawing and the sound use the same maths. Every control is an ordinary setting, so presets, `.sesx`-style automation later and undo all work as for other effects.

## 2026-10-25: Opto Leveler and Tube Preamp

- **Restated as behavior** (the request pointed at a classic optical tube leveling amplifier and a 1960s studio's tube console preamp): two new effects with our own names, maths and look.
- **Opto Leveler** (Dynamics). A leveling amplifier whose gain cell behaves like a light-dependent resistor: it catches in about 10 ms and lets go in two stages, the first half in about 60 ms and the rest in 0.5 to 3 s, more slowly the longer it has been working (program-dependent release). Controls: Peak Reduction (how hard it works), Gain (makeup, 40 is unity), Compress or Limit (3:1 with a wide knee, or 20:1 with a narrow one), Emphasis (listens harder to high frequencies, to tame sibilance), Tube (the warm, mostly even harmonic color of a tube output stage), Mix, and a meter switch for gain reduction or output.
- **Tube Preamp** (Amplitude). Input gain into an asymmetric tube stage run at twice the sample rate (mostly even harmonics, low aliasing), an output transformer (a little weight around 70 Hz and a soft top, switchable), broad Low and High tone controls, Output and Mix.
- **Windows.** Both draw their own panel: big numbered dials for the main controls, a needle meter fed by the effect itself, lever switches, small dials for the rest, and a number box under every dial. A charcoal faceplate with brass trim, our own design.
- **Effect meters.** Effects can now report their own meter (gain reduction and output) by slot: the processor gets a pair of atomics when it is built (off the audio thread), the audio thread only stores into them, and the window reads them with `effect_meter` about 30 times a second.

## 2026-10-25: Real-time mixdown for plug-ins that need it

- **What.** Settings > Effects > "Mix down sessions that use VST3 plug-ins in real time" (off by default). With it on, any mixdown, stem export or Mix Down to New File of a session with VST3 plug-ins runs at playback speed, a block ahead of the clock, as playback does. Some plug-ins only work at normal speed: pitch correction, immersive panners and other tools that follow the clock or talk to each other while playing. Mixdowns already save every plug-in's latest settings first; this changes only the pace. Built-in effects never need it, so it stays off by default: with it on, an hour of audio takes an hour to export.
- **Not covered yet.** Plug-ins whose output has more than two channels (immersive beds and objects) are heard as stereo, as in playback; hosting multichannel buses is a separate piece of work.

## 2026-10-25: Clip stacking when dragging, and leftover crossfades

- **Stacking.** Where clips on a track overlap, the one higher in the stack plays and the ones under it come through only where it fades. A clip you drag lands on top of the clips it now overlaps, unless it was already tucked under one of them on the same track; then it stays under. Drag it off and back on and it goes over. Clip changes carry an optional `layer` (place in the track's stacking order), which undo restores; moving a clip to another track and undoing now also puts it back in its old place in the order.
- **Crossfades.** An automatic crossfade made while a clip overlapped another's edge is taken away once that overlap is gone, for example when the clip is dragged wholly inside the other (it then simply covers it) or clear of it. Only fades exactly as long as the old overlap count as automatic, so fades you set yourself stay.

## 2026-10-25: Several sessions open at once

- **What.** New Session, Open and Import Session no longer close the session in front: it is set aside with its unsaved changes and its undo history, and listed under it in the Files panel (in plain text, status "Open"). Double-click a session row to bring it to the front. Click a session row and press Delete, use the remove button, or the × on the row, to close it; it asks to save first if it has changes. Closing the session in front brings the last one set aside forward, or starts a blank session when none is left. File > Close All closes them one by one, asking for each. Opening a session that is already open brings it forward instead of opening it twice. Quitting warns about sessions set aside with unsaved changes. A blank session nobody has touched is dropped rather than kept.
- **How.** The core keeps the sessions set aside (`ParkedSessions`, `session_park`, `session_resume`, `session_forget`); the interface keeps their undo histories (`UndoStack.stash`/`restore`, as the Waveform editor does for its files). Setting a session aside first fetches plug-in settings and writes a recovery copy if it has unsaved changes. Playback stops on a switch. The Files panel keeps every session's audio files listed, as before.

## 2026-10-25: Effect and plug-in windows stay put

- **Effect windows.** While an effect's window is open, the Voice Chain panel stays on that effect's chain, so clicking another track or clip in the editor no longer takes the window away. Closing the window lets the panel follow the selection again.
- **Plug-in windows (Windows).** A VST3 plug-in's own window now belongs to the main window: it stays above it when you click in the main window, and minimizes with it. The plug-in host gets the main window's handle with the open request (`owner`).

## 2026-10-25: Clip level handle, and session rows' own menu

- **Clip level handle.** Every clip has a small handle in its bottom-left corner (an up-and-down arrow, our own glyph). Drag it up or to the right to raise the clip's level, down or to the left to lower it (0.1 dB a pixel; Shift for 0.02). The level shows beside the handle while it is not 0, and while dragging. One undoable step ("Clip Level"). The level was already a clip setting; it no longer repeats in the title bar.
- **MIDI clips** get a level too (`gain_db` on MIDI clips, saved only when not 0). It makes the clip's notes play harder or softer by that much (their velocity is scaled), up to the hardest a note can play, since an instrument's sound follows how hard it is played.
- **Files panel.** Right-click a session row for Switch to This Session (or Show in Multitrack), Save, Close Session and Close All (sessions and audio files).

## 2026-10-25: Bars and beats, more time formats, ruler menu

- **Time formats.** Times can show as Minutes and Seconds, Seconds (65.250), Bars and Beats (bar.beat.tick from 1.1.000, 960 ticks to a beat, at the session tempo), Samples or Timecode. Pick one by right-clicking the time ruler (Time Display), from View > Time Display, or by clicking the transport clock to step through them. The ruler, Time Info and the transport clock all follow it; in Bars and Beats the ruler marks bars (or beats when zoomed in), and typed times in Time Info read bar.beat.tick, bar.beat or a bar number.
- **Snapping to the ruler.** Snap to Ruler Marks is on for new settings and on the ruler's right-click menu (also Edit > Snapping > To Ruler Ticks). It snaps to the marks the ruler shows, so in Bars and Beats clips and selections snap to bars and beats.
- **Following the playhead.** Scrolling or zooming by hand during playback now stops the following outright, until playback starts again, the playhead is moved, or Follow Playhead is switched on again. Before, it only stopped when the playhead went off screen, so small scrolls were pulled back.
- **MIDI clips between tracks.** Moving and Alt-copying MIDI clips onto another MIDI track failed: the copy step could not copy the editor's live state. Fixed there, and in copying an effect between track headers and duplicating tracks, which used the same step.

## 2026-10-25: Plug-ins that talk to each other, and their song position

- **Run together.** Some plug-ins talk to each other while they play: an immersive panner on each track sends to a renderer on the mix, which lists every panner it finds. That only works when they share one process, and until now every plug-in ran in a process of its own (so one crash never stops another). Now a host process can run several plug-ins: each frame on its pipes is marked with which plug-in it is for (a `SELECT` frame before frames for another plug-in; a process with one plug-in never sends one, so nothing changes for it), and `Unload` removes one plug-in while the rest carry on. Plug-ins from a maker set to run together share one process for playback, and each mixdown gets one of its own. The Plug-in Manager lists each maker with a Run together box; Fiedler Audio is ticked by default, since its immersive panner and renderer need it. Changing a maker's box saves its running plug-ins' settings into the session, then restarts them the new way at the next playback. The cost: if one plug-in in a shared process crashes or hangs, the others from that maker stop with it.
- **Song position.** Plug-ins were told the song started at 0 every time playback started. Every audio block now carries the timeline position of its first frame, and the plug-in is told that as its song position, so it follows the playhead, jumps and loops, in playback and in mixdowns (timing tools, start and end points in renderers, synced effects).
- **Maker names.** A plug-in that leaves its maker blank now takes the maker its file declares, so grouping by maker (and the Maker column) works for it.
- **Not yet.** Plug-ins are still connected in stereo. Immersive renderers may also want a multichannel bed; that is the next piece if they still hold back.

## 2026-10-25: Metronome, and tempo and time signature changes

- **Restated request.** Asked for "the metronome like in" another editor, with tempo and time signature beside it, and time signatures that can change partway through a song. Restated as behavior: a click on every beat, heard during playback and recording and never in an export, turned on from the transport bar, with its sound, level, accented first beat and clicks between beats in a menu beside it; the tempo and time signature where the playhead is sit next to it; and a tempo map holds changes at bars.
- **Tempo map.** The session's `tempo` gains `beat_unit` (the bottom of the time signature, 4 when left out, so older files read as before) and `changes`: each a bar number (from the session start) with its own tempo and time signature. Changes sit on bar lines, so a change before it never leaves a later one mid-bar, and the map is simple to lay out: each stretch starts where the previous one's bars end. Beats stay quarter notes everywhere (MIDI clips and notes), so a bar of 6/8 is three of them. `set_tempo` now replaces the whole map as one undoable step, tidied in the core (one change per bar, in order, values in range, power-of-two bottoms). Ramps between tempos are not supported.
- **What follows it.** MIDI notes, Bars and Beats times, the ruler marks, MIDI lane grids, new MIDI clips (one bar where they are made), the piano roll's bar grid (the bar length where the clip starts), and plug-ins: each block tells a plug-in the tempo and time signature playing there, and where that stretch began, so its musical position and bar position are right across changes.
- **Where it is.** The metronome button, its settings arrow, and the tempo and time signature fields sit beside the transport clock in the Multitrack editor. The fields show and change the stretch the playhead is in. The old tempo fields in the track toolbar and the disabled metronome button by the ruler are gone. Changes show as flags on a Tempo strip under the ruler (shown when there are changes or the time display is Bars and Beats): drag a flag to another bar, double-click it to change it, right-click it to delete it, double-click an empty spot to add one; the ruler's right-click menu and the metronome menu also add one at the nearest bar.
- **How the click plays.** The render thread makes the click for each block at that block's timeline position, so it follows loops, skips and tempo changes, and hands it to the audio thread on a ring of its own. The audio thread adds it after the master fader, the meters and the scope, so it is never metered and is untouched by faders. Settings are atomics read once per block, so turning it on is heard after the half second already rendered ahead. Sounds (Tick, Wood, Beep, Shaker) are made in code, our own. Settings are kept with the app settings; "Recording only" is switched on just before a recording's playback starts, so the first beat is heard.

## 2026-10-25: Piano roll zoom and scroll

- **Restated request.** Asked for the piano roll's zoom and scroll options to be "more like" another app's. Restated as behavior: get around a long clip quickly with the mouse alone, zoom time and key height separately, and always see which bar you are in.
- **What it does.** A plain wheel scrolls up and down the keys; Shift and the wheel scrolls along time; Ctrl and the wheel zooms time around the pointer; Alt and the wheel makes the keys taller or shorter around the pointer (key height is kept while the app runs). Dragging with the middle button pans both ways. A bar ruler runs along the top (session bar numbers, through tempo and time signature changes at the clip's start), and the wheel over it zooms time. Under the roll, a zoom bar shows the part of the clip in view: drag it to scroll, drag either end to zoom with the other end held, click beside it to jump, double-click to fit the clip. The header gains Fit and taller and shorter key buttons beside the time zoom buttons. These are pointer gestures and buttons only, no new keyboard shortcuts.
- **Note colors.** MIDI notes take their clip's color, which is the track's unless the clip was given its own: in the clips on the lanes (full color with a light outline, instead of a pale tint) and in the piano roll (notes and velocity bars, instead of the app's accent color).

## 2026-10-25: Amp Model (neural amp captures)

- **Request.** Play neural amp captures (`.nam` files), which are widely shared now. The format and its reference player are open (MIT, Neural Amp Modeler by Steven Atkinson). The free official player is a VST3 and already runs through the plug-in host; this is a built-in effect so a capture works in any chain, preset or session without a plug-in.
- **What it plays.** WaveNet captures (the standard, lite, feather and nano sizes, all one layout) and LSTM captures, which are nearly all the captures in circulation. Newer kinds (the 2026 "A2" WaveNet, slimmable and container files) are refused when loading, with a plain message, rather than played wrongly. Captures are mono: both channels are summed going in and get the result.
- **Checked against the reference.** The forward passes were written fresh in Rust from reading the reference code (an algorithm port; credited in ATTRIBUTION.md, MIT, so compatible). A test runs the reference's example captures and compares with output from the reference built from source on the same input: the largest difference is about 6e-6. That test needs the reference on disk (`NAM_REF`), so it is ignored by default. It uses the same quick tanh as the official plug-in, so captures sound the same as there.
- **Speed.** The math runs along time in blocks of 256 frames, so the compiler vectorizes it. A standard capture takes about 11% of one core in a release build (10 s of audio in 1.1 s); smaller captures much less. A later step could use wider vector instructions where the processor has them.
- **Around the capture.** A noise gate before it (on by default at -80 dB, as players usually have), Input (drive), Bass, Middle and Treble after it, Output, and Level Match, which uses the loudness a capture file records to bring every capture to about -18 dB, so switching captures is a fair comparison. A cabinet impulse response (WAV, AIFF or FLAC, mixed to mono, up to a second) can be loaded too; it runs through a partitioned FFT convolution that adds 128 frames of delay, which the chain's delay matching handles. Turning the Cabinet switch off keeps that delay, so the sound never moves in time.
- **Where the files live.** The capture and cabinet are read into the slot itself: a new `data` field on effect slots (JSON text, absent for every other effect, so older files are unchanged). A session or preset then carries its amp with it and never points at a file somewhere else, which suits keeping sessions self-contained. A capture is a few hundred KB of text; a parsed capture is cached while the app runs, so rebuilding a chain does not read it again. Loading a capture or cabinet is one undoable edit.
- **Rates.** A capture plays at the session's rate. When it was made at another rate (usually 48 kHz), the window says so: its tone shifts a little until the session matches. Resampling around the capture is a possible later step.
- **Clippy.** The new field made a track change too big for its enum, so a track change now holds its instrument boxed. Nothing outside the core sees the difference.

## 2026-10-25: Metronome track, and waveforms follow clip level

- **Restated request.** The metronome button was hard to find, and the person asked for the metronome to be "its own track up top", as another editor does. Restated as behavior: a metronome button by the ruler turns the metronome on and off; while it is on, a Metronome track sits above the session's tracks with its mute, level, sound, and the tempo and time signature where the playhead is; turning it off removes the track.
- **Built as.** A fixed row under the ruler (and the Tempo strip), not a row in the track list, so it never moves clips, drop targets or track numbering, and is never saved in the session. Its lane shows bar lines (accent color) and beat lines. Its header: Mute (silent, track stays), level dial, sound, tempo and time signature boxes; its menu (the dots button or a right-click) has Playback and recording or Recording only, clicks between beats, the higher first beat, Add Tempo Change, and Turn Off. The metronome group beside the transport clock is gone, so the controls live in one place. Settings stay with the app settings (kept between runs); the click is still never in a mixdown or export.
- **Waveforms follow clip level.** Dragging the level handle in a clip's corner now grows or shrinks its waveform as it goes (the drawing is scaled by the clip's level), so what you see matches what you hear.

## 2026-10-25: 3D Space sessions

- **Restated request.** The person mixes for an immersive speaker format, where tracks are placed in a room rather than panned, and its plug-ins need the host to run them live. They asked for a session type where every track is one point (mono) or two (stereo) in a 3D room, set in a window of its own instead of a pan, with the speaker format easy to change, every format exportable from one project (5.1, 7.1.2, 2.0 and so on), and a binaural mix for headphones. Real-time export of plug-ins stays as it was, for plug-ins that need it.
- **The room.** A 3D Space session (`session.space`) has a speaker layout (2.0, 5.1, 7.1, 5.1.2, 7.1.2, 5.1.4, 7.1.4) and a listening mode. Each track and bus feeding the master has a spot (`space`: x left to right, y back to front, z floor to ceiling, size, and width for stereo sources). Spots are kept in room terms, never as speaker levels, so changing the layout moves nothing and any export can pick any layout. Turning 3D Space off keeps the spots, and the session plays as plain stereo with its pans again.
- **Placing a sound (our own method, `dsp/space.rs`).** One axis at a time: between the floor and ceiling speakers by height, then between the two rows of speakers either side of it (front, side, back), then between the two speakers either side of it in each row, sharing power at each step (cos and sin) so loudness holds as it moves. Size blends toward every speaker of the layers in use, keeping power at one. Stereo sources are two points, width either side of the spot. Sounds are never placed in the low-frequency channel (it stays silent for now).
- **Engine.** A 3D session always mixes on the render thread. Where a track or bus feeds the master, its sound goes into the speaker bed by its gains instead of being added in stereo; the gains travel with the live levels, so moving a dot is heard during playback without a restart. Faders, mutes, solos, sends, buses and chains work as before; a bus feeding the master is placed as one source, and tracks into it play where it sits. The master chain is not run in a 3D session (it would only change the listening mix, not the speakers), and track pans do nothing there; the track headers and the Mixer show a 3D button or tag in place of the pan. Plain sessions never touch any of this: one check per route per block.
- **Listening.** Stereo folds each sound to left and right by where it sits. Headphones (binaural) renders the layout's speakers as if around a head (`dsp/binaural.rs`): a spherical head model, the textbook one, with the far ear's extra delay and a head-shadow filter that dulls it more the further it faces away, and a gentle top lift for height speakers. No measured head responses are used, so there is no outside data to license. It is a first version: it places sounds left, right, front and back well; height and front-back are weaker than a measured set would give.
- **Export.** The Export Mixdown dialog has a Speakers choice in 3D sessions: any layout, or Headphones (binaural stereo). Layouts with more than two speakers are written as WAV with the extensible header and channel mask in the standard channel order (L R C LFE, surrounds, heights), by our own writer (`export/wav_multi.rs`), since the general encoder stops at eight channels. 2.0 and binaural go through the normal encoder in any format. Stems and clip mixes stay stereo.
- **The window.** Window > 3D Space (or Multitrack > 3D Space, or a track's 3D button) opens beside the Editor. It shows the room from above, front at the top, with the layout's speakers (height speakers as dashed diamonds) and a dot for each source (a linked L and R pair for stereo). Drag a dot to move it; the wheel over it raises or lowers it. The picked source's height, size, width and position have sliders beside the room (below it when the panel is narrow). Moves are live and merge into one undo step per drag. In an ordinary session the panel offers to make it a 3D Space session.
- **Later.** Automation of spots over time, the low-frequency channel, a surround view in the Phase Wheel, playing to a multichannel output device, and an object-based export format.

## 2026-10-25: Newer amp captures

- **What failed.** A capture made by a current trainer (the 2026 layout: a "slimmable" container holding the same capture at two sizes, each a WaveNet with its own kernel size and activation per layer, a narrower bottleneck and a 16-tap head) was refused on loading, and the window only said nothing was loaded.
- **Now.** The WaveNet reader takes both layouts: per-layer kernel sizes, dilations and activations (LeakyReLU with its slope), a bottleneck narrower than the layer width, gated layers, and a head that is a short causal filter rather than a single tap. A container plays its full-size capture, as the reference player does by default. Features no shared capture uses yet (conditioning models, FiLM, grouped convolutions, per-layer slimming) are still refused with a plain message. Checked against the reference player built from source: its example in the new layout and the person's own capture match within about 3e-7. A failed load now says why in the amp's window.

## 2026-10-25: 3D Space: rotation, low-frequency send, lower heights, every channel metered

- **Rotation.** A stereo source's two sides can be turned around its spot (`space.rotation`, -180 to 180 degrees, clockwise seen from above), so a stereo instrument can face any way in the room, not only left to right. Set it with the Rotation slider, Alt+drag on either side's dot, or Shift+wheel over the source. These are pointer gestures inside the 3D Space room, not keyboard shortcuts.
- **Low-frequency send.** Each source has an LFE send (`space.lfe`, 0 to 1). Its sound goes to the layout's low-frequency channel at that level through a 120 Hz low-pass (two biquads), on top of where it is placed. 2.0 has no such channel, so the send does nothing there. This is the easy way to feed a kick or a bass into the sub.
- **Lower heights.** Height runs from -1 (below ear level) to 1 (ceiling). No layout has speakers below the ear, so a low sound plays from the ear-level speakers, and the headphone mix tilts it down a little.
- **Meters.** In a 3D Space session the core reports the master's level per speaker channel, after the master fader. The Levels panel shows a row per channel with its name (L, R, C, LFE, then surrounds and heights in file order), sharing the panel's height so all of them fit; the Mixer's master strip and the Editor's Master row show a narrow bar per channel, named on hover. They show every channel while stopped too, so the layout is visible before playing. Plain sessions keep the two-channel meters.
- **Exporting a layout.** The 3D Space panel has an Export Mixdown button beside the layout; the export window's Speakers list picks the layout for that file (any of them, or headphones), whatever layout the session is set to.
- **The window.** The room view was tidied: a lit floor with distance rings, the listener's head, speaker names outside the room, tags for each source, and a single dot when a stereo source has no width.

## 2026-10-25: Track automation lanes

- **Restated request.** The person asked for a toggle under each track that opens automation, working like volume and pan elsewhere in a session. Restated as behavior: each track can show lanes under it, one per setting (volume, pan or an effect control), each a line of points over the session's time that the track follows while it plays.
- **Showing lanes.** The lanes button (a small line-and-points icon) sits on the automation mode row of a tall track, or on the output row of a shorter one; the track's right-click menu has Show or Hide Automation Lanes too. Whether lanes show is saved with the track (`show_automation`), so it is undoable like other header changes.
- **Lanes.** A track with no automation shows one Volume lane to start; it is saved only once a point is added. Each lane's header picks its setting (Volume, Pan, or any gliding control of the track's Voice Chain: on/off switches, lists and controls that change look-ahead are left out), turns the lane on (Read) or off, adds a lane (+) or removes it (x). A lane whose effect was removed from the chain stays, named "Removed effect", and plays nothing until it is pointed at another setting or removed.
- **Editing.** Click a lane to add a point and drag to place it; drag a point to move it (Shift keeps its time); double-click a point to remove it. Volume snaps to 0 dB and pan to center when close; Alt places freely. Right-click: Delete Point, Add Point at Playhead, Delete Points in Time Selection, Clear Lane, lane on or off, Add Lane, Remove Lane, Hide Automation Lanes. Each finished change is one undoable step (`set_envelopes`). Frequencies and other log controls are drawn on a log scale.
- **Mode.** The header's mode list now works: Read plays every lane that is on; Off turns every lane off (the fader, pan and effects hold still). Write, Latch and Touch (recording moves while playing) stay listed and disabled until built.
- **Playing.** Unchanged from the engine work: a volume lane takes the fader's place, a pan lane the pan's, effect lanes move their control every 256 frames. Editing a lane while playing carries on from the same spot.
- **Later.** Lanes for bus tracks (the engine plays bus envelopes already; buses need the show setting), curve shapes between points, recording moves (Write, Latch, Touch), and the fader and pan dials following the lanes while playing.

## 2026-10-25: Fixes and small additions after the 3D Space test

- **Delete Track (Ctrl+Alt+Backspace).** The Files list, when a session row was picked, took Backspace with any modifiers and closed the session instead; it now takes only plain Delete and Backspace. Delete Track also removes a picked bus, and the track of the picked clips when no track is picked.
- **Close Session from the right-click menu** did nothing: the menu closed (clearing which session it was for) before its item ran. The item now keeps the session's id.
- **Dropping files near the start.** With snapping on, files dropped close to the session start land at 0 (within three times the usual snap distance), and elsewhere they snap to the usual targets.
- **Several files at once.** Edit > Settings > General: several files dropped on the Editor go one after another on one track (as before), or side by side, each on its own track from the same time: the first on the track under the pointer, the rest on the audio tracks below it, then on new tracks named after the files.
- **The wheel over track headers** now makes every track taller or shorter, as over the track scrollbar (Alt+wheel: only the track under the pointer). Over a header's effect slots it still scrolls the tracks.
- **Effects > Plug-ins** listed nothing (a placeholder from before plug-ins were hosted). It now lists every scanned effect plug-in, by maker then name, and adds it to the selected track or clip like the built-in effects.
- **Low-frequency channel.** The 120 Hz low pass is now 8th order (48 dB per octave, was 24) and a 20 Hz high pass (24 dB per octave) cuts rumble below hearing, so the LFE send carries only the band the subwoofer is for.

## 2026-10-25: 3D Space: Spread, Spatialize, pair handles, faders, snapping

- **Restated requests.** "Spread sounds acoustically" and a "spatialize" setting that works like two named upmixing products were restated as behavior: (1) a control that turns part of a source into a diffuse field around the listener, not just a wider blend between speakers; (2) for stereo sources, a control that opens the sound out into the surround and height speakers by sending what differs between its sides there with delay and phase changes, and what the sides share to the center. No other product's method was looked at; both are our own, built from textbook parts.
- **Spread** (`space.spread`, 0 to 1, any source): part of the source (its mid, left plus right) goes through a decorrelator (`dsp/diffuse.rs`: four paths, each a 5 to 19 ms pre-delay and three all-pass sections, so level is kept and the copies no longer line up) to every speaker of the layers its height uses, equal power, never the LFE. The placed sound gives up the same power, so the total stays as loud. Size stays as it was: a level blend toward more speakers.
- **Spatialize** (`space.spatialize`, 0 to 1, stereo sources): the side sound (left minus right) goes through a second decorrelator to every speaker that is not in the front row, left ones in phase and right ones inverted; the mid is fed to the center speaker at half the amount; the front pair gives up 30% at full. In 2.0 it only adds the decorrelated side to the fold.
- **Listening.** Both are part of the speaker mix (so exports and the headphone mix have them) and are folded to stereo by each speaker's left-right place when listening on stereo speakers. The decorrelators are made when the mix is built, so playing never allocates.
- **Handles.** A stereo pair now has a center diamond that moves the pair. Dragging its L or R dot sets the width by its distance from the center (Alt also turns the pair toward the pointer). A picked pair shows two turn arrows across its axis: dragging one rotates the pair around its center. A pair with no width still shows its L and R dots a little apart so they can be grabbed.
- **Snapping** (the Snap button on the 3D Space bar, saved in settings, on by default): spots snap onto speakers, the center lines and a quarter-room grid, widths onto quarter steps, turns onto 15 degrees. Alt places freely.
- **Faders.** The side controls are horizontal faders in the Mixer's fader style (a recessed slot with ticks and a block cap with a center line), with drag, Ctrl for fine steps, the wheel, arrow keys and double-click for the default. The bar's lists and buttons use the app's flat, square-cornered controls.

## 2026-10-25: Meters in mixed sessions stopped flickering

- **Why they flickered.** In sessions mixed on the render thread (every 3D Space session, and any with buses, sends or chains), track, bus and speaker meters come from a queue of mixed blocks matched to what the device has played. A status read that arrived before the next block was played got an empty reading, so the meters blinked toward silence between reads.
- **Now.** A read with no newly played block gives the last reading again, and the Levels panel keeps its speaker rows if a reading arrives without them.

## 2026-10-25: Editor layout and selections from bus lanes

- **Gap under the Metronome track.** The Editor laid its strips out on a grid with a fixed number of rows, so when the Metronome track (and the Tempo strip) showed, the stretching row fell on the Metronome track instead of the tracks, leaving an empty band. The Editor is now a column where only the tracks stretch.
- **Selections from bus and master lanes.** A drag that starts on a bus lane, the master lane or the space below the last track now makes the same selection as one on empty track space (a box with the Move tool, a time range with the others), so a selection can sweep over every track when zoomed in. A click there still picks the bus or master.

## 2026-10-25: 3D Space automation, playhead follow, wheel zoom anchor

- **3D Space settings over time.** In a 3D Space session a track's automation lanes can move its spot: left/right, back/front, height, size, spread, LFE send, and for stereo sources width, rotation and spatialize (new envelope target `{"type":"space","param":...}`). Pan is left out of the picker there (it does nothing in such a session). The core works out the spot's gains once per mixed block, at the middle of the block, from the spot with the automated settings in place; settings without a lane keep the spot's own value, so moving a dot in the 3D Space window still works for them. This is done on the render thread, which mixes about half a second ahead of the speakers, so working out new gains there (a few small lists a block) never touches the audio device's thread.
- **Leaving the playhead behind.** Follow Playhead was switched back on by any change to the Editor's state (selection, tool, view), not only when you turned it on, so dragging the overview while playing was pulled back to the playhead at once. Now it picks up again only when switched on, when playback starts or the playhead is moved, or when you have stopped moving the view for a moment with the playhead in view.
- **Wheel zoom anchor.** Edit > Settings > General adds "Between the pointer and the middle of the view": the zoom centers 40% of the way from the pointer to the middle, so zooming drifts less. It is the default for new settings; the pointer and the playhead stay as choices. Over the rulers the zoom always centers on the pointer.
- **Phase Wheel and 3D sessions.** Rather than one view of every speaker, the plan is to let the Phase Wheel compare any two signals: two speaker channels of a 3D session, or two tracks.

## 2026-10-26: Audiform intake, first batch (0.5.2)

- **Picked up from Audiform (GPL-3.0-or-later), each adapted or cherry-picked and credited in its commit:** Ctrl+Alt shortcuts read the physical key (AltGr on Windows), peak caches with more than two channels read back, files removed from the Files panel close in the Waveform editor, and the Waveform editor fits the file exactly with no empty time after its end.
- **Written for our code, not copied:** Mix Down and Bounce of selected clips now include MIDI clips, with their span taken from the tempo map (our clip export ignored MIDI clips entirely). A mixdown checks its request without starting plug-ins, which used to start every plug-in twice.
- **Left out on purpose:** themes, branding and the rename, the .audfrm file format, the FX Chain rename, 3D Space and Channel Routing, the Save and Close buttons removed from the Waveform header (we keep them), Mix Down to New File saving beside the session (we keep the untitled file and Save As), and the MIDI instrument warmup and plug-in message pump (MIDI synths only).
- **Not taken yet:** the second batch (Vox Strip, the phase vocoder stretch, Convolution Reverb, effect presets, Reverse and Invert Polarity, fade curves, automation lane resizing, live copies of Waveform edits, effect search, MOGG and DTS decoding, Pre-render) is being looked at one feature at a time.

## 2026-10-27: FLAC export safety and chapters from the Waveform editor (0.5.6)

- **Oversized FLAC frames.** The FLAC encoder crate (flacenc 0.5.1) can choose a predictor that writes a frame far larger than the samples it holds. In a 2-hour 24-bit test, one frame of 84,375 came out at about 100 MB, and the stream's largest-frame field is only 24 bits wide, so it wrapped to a small number and players sized their buffers from it and crashed. Every block is now checked after encoding, and one larger than its raw samples is encoded again as raw samples. The cost: loud, noisy 24-bit audio can compress worse than with other encoders. Moving to libFLAC stays an option if that matters.
- **Tag and chapter writes stream.** Writing chapters or tags into a FLAC read the whole file into memory and built a second copy, several gigabytes for a long 24-bit file. It now reads only the metadata blocks and copies the audio across.
- **Chapters from the Waveform editor.** Save and Save Audio As write chapter-type markers into an MP3 or FLAC, as Export Mixdown does. Other marker types still stay only in WAV files. Markers in every format that can hold them, with a check after each export, is planned for 0.6.0.
- **Long submenus and a narrow Time Info.** Submenus are capped to the window and scroll. The Time Info grid turns on its side in a narrow panel and its columns never shrink below their text.
- **Releases check their tag.** 0.5.1 shipped with 0.5.0 inside because the tag was made before the version was bumped. The release workflow now runs scripts/check-release-version.mjs first and stops if the tag and the version files disagree.
- **0.5.5 was burned.** The v0.5.5 tag was made before the version bump, so that release carried a 0.5.2 installer (its updater signature named Altered Audio Editor_0.5.2_x64-setup.exe) and would have kept the updater in a loop. It was deleted. GitHub keeps the tag name of a deleted release, so the same changes ship as 0.5.6. The Windows job now also picks the installer by the tag's version and stops if there is none, so an older installer left in the build cache cannot be packaged under a new tag.

## 2026-10-27: 0.6.0 scope (markers, export check, publish package)

- **One release.** Wave 2a (Reverb, Vox Strip, Reverse/Invert, fade bend), markers in every format, the export check, Publish Package and the loudness scan ship together as 0.6.0.
- **Markers.** WAV uses `cue ` and `LIST/adtl`; M4A a Nero `chpl` box; MP3 ID3 CHAP/CTOC (link as a WXXX subframe); FLAC `CHAPTERnnn` Vorbis comments. Files that already hold cue points, and RF64, are refused rather than rewritten.
- **Export check.** Our own decode-based check runs after each export (default on); CI adds `flac -t` and `ffprobe` on Linux, where the tools are required.
- **Publish Package writes files only.** No upload: the privacy guard forbids network code. The RSS.com API step stays a separate, opt-in decision.
- **Deferred past 0.6.0:** FX Panel analysis suggestions, A/B compare and Separate Speakers (large, untuned); VST3 shared-folder presets.

## 2026-10-28: Duck, Audio FX v1, package additions (toward 0.7.0)

- **Auto-duck is plain effects.** Multitrack > Duck Music Under Voice adds one keyed Dynamics slot per voice track to the music track's Voice Chain (threshold -45 dB, attack 30 ms, release 500 ms, ratio from the chosen depth against a voice about 25 dB over the threshold). Running it again replaces its own slots; Remove Ducking takes them out. With two voices talking at once the reductions add up; a bus key is the alternative if that proves too strong. A Rust test checks that "Medium" drops the music about 10 dB.
- **Audio FX is a front end, not an engine.** Four dialogue looks (Restoration, Level, Clarity, Polish), each Off, Light, Medium or Strong, write ordinary slots at the front of the chain, tagged `Audio FX: <look>/<strength>` so the panel can read them back and replace them. It aims at the selected clip, else the selected track, else the Waveform editor's preview chain. One undo step, named after the looks. Left for 0.8.0: suggested settings from analysis, loudness-matched A/B, before and after readout, other audio types, host profile auto-load.
- **Publish Package** also writes chapters.vtt (WebVTT, each chapter ending where the next starts) and midrolls.json.

## 2026-10-28: Multiband Compressor, Amp Model setting, roadmap order

- Added the Multiband Compressor (three bands, Linkwitz-Riley splits, each band with its own threshold, ratio and gain). It is the first of the Audition catch-up features planned across 0.7.0 and 0.8.0.
- Settings gets "Offer the Amp Model in the Add effect menus without Music Mode" (off by default), so it can live in the tabbed side panels outside the Music workspace.
- Zoom Reset (All Axes) already exists in the menu and keymap; the old backlog note was stale.
- Order set by the owner: Audition parity first (next two releases), then QOL. Transcripts and captions, then on-device AI (voice cloning last), after 0.9.0. Scripting and a local-only MCP endpoint ride with the opt-in RSS.com upload near the end, both off by default. Video comes later and must save the edited audio back into its original container (industry-standard formats only). MIDI mapping, soundboard pads and CLAP stay out for now; VST3 only.

## 2026-10-28: Record with nothing open

- With the "Nothing open" start screen showing, Record (button, menu or shortcut) asks for a new audio file first, then starts recording into it, as Audition does. Cancelling the dialog records nothing.
- On that screen every transport and zoom button is greyed out except Record. They work again as soon as a file or session is open.

## 2026-10-28: Release 0.7.0

- 0.7.0 ships duck music, the Audio FX v1, the Multiband Compressor, the Amp Model setting, WebVTT and midroll files in the package, and the Record-with-nothing-open fix.
- The metadata panel and a click, clip and hum report, first planned for 0.7.0, move to 0.8.0 with the effect families so this release is not held up. Modulation effects, determinism tests and the "Under the hood" README section also wait for 0.8.0.

## 2026-10-28: Modulation family (0.8.0 pre-build)

- Added Chorus, Flanger and Phaser under a new Modulation family, written from textbook methods (swept delay lines, swept all-pass chain). Each passes the sound untouched at zero mix.
- Audiform leftovers move to 0.9.0 unless they touch 0.8.0 files. 0.8.0 order: modulation, Channel Mixer and Stereo Expander, distortion, algorithmic reverb, expander mode, analysis panels, editing items.

## 2026-10-28: Determinism tests and "under the hood" wording

- Added tests that a session renders to identical bits on repeat and at different block sizes, and that every built-in effect is deterministic. They run with the normal cargo tests.
- README gets an "Under the hood" section. It claims only what is tested or visible in the code: Rust engine, no unsafe code in our own crates, plug-ins in a separate process, identical output, 64-bit, audio on the CPU. It does not claim "no memory leaks" (the web view side is not soak-tested) and does not claim GPU acceleration (not wanted for audio).

## 2026-10-29: Channel Mixer, Stereo Expander and Distortion

- Channel Mixer (Amplitude) is a 2x2 gain matrix, each cell from -200% to 200%, with a polarity flip per output. Defaults pass the sound untouched. Swap, mono fold and flip are the same control set to different numbers.
- Stereo Expander (new Stereo Imagery family) scales the side signal of a mid/side split from 0% (mono) to 300%. "Keep bass centered below" leaves the side signal under that frequency at its own level, so low notes do not spread. It uses a one-pole split, a gentle slope by design.
- Distortion (new Special family) has four curves (soft clip, hard clip, tube, fold), Drive, a Tone low-pass after the curve, Output and Mix. It evaluates the curve at the frame and its midpoint and averages them, which tames aliasing a little but is not full oversampling. A proper oversampled mode can come later if the harshness shows in real use.
- All three add no latency and pass the existing determinism test.

## 2026-10-29: Room Reverb and Tape Delay

- Room Reverb is an algorithmic reverb (eight damped feedback combs per side into four all-pass diffusers, the right side slightly longer for width), so there is a reverb that needs no impulse file. Each comb's feedback is set from its own length and the Decay time, so the tail falls 60 dB in about that many seconds, and its input is scaled so the wet level stays about the same at any Decay. Size stretches the delay lengths. Convolution Reverb stays for real spaces.
- Tape Delay (an analog-style delay) darkens each repeat with a low-pass, softens it with a bounded saturation, and wobbles the delay time slightly. The saturation is level-neutral for small sounds, so turning it up does not change the repeat level, and it keeps even 95% feedback from running away. Delay and Echo stays as the clean, exact version.
- Both pass the sound untouched at zero mix, add no latency, and pass the determinism test.

## 2026-10-29: Expander / Gate

- One Dynamics effect with two modes. Expander cuts quiet sound by (ratio - 1) dB for every dB it sits under the threshold, never more than Max reduction. Gate drops straight to Max reduction once the sound has stayed under the threshold for the Hold time. Attack is how fast it opens, Release how fast it closes, and it can listen to another track as a sidechain like Breath Gate.
- Breath Gate stays as the simple one-knob-set version for voice. Normalize already exists as an Amplitude menu action, which is the right shape for it because it needs the loudest sample of the whole file; it is not an effect in a chain.

## 2026-10-29: Analysis menu, and the new effects in the Effects menu

- A new Analysis menu has Frequency Analysis, Amplitude Statistics and Histogram. They share one window with a tab for each and measure the mix, or the time selection when there is one, through the same render a mixdown uses. So the numbers describe what is heard, and nothing about them reads a file the export would not.
- Frequency Analysis is the average of half-overlapped Hann-windowed 8192-point blocks of the mono mix, drawn on a log frequency axis from 20 Hz. A full-scale sine reads about 0 dB. Statistics report peak, min and max sample, RMS, DC offset and clipped samples per side, plus the quietest, average and loudest 50 ms window and the crest figure. The histogram counts samples in 1 dB steps below full scale, drawn on a log scale so quiet detail shows.
- The Effects menu now lists everything built so far that was only reachable from the Voice Chain: Multiband Compressor, Expander / Gate, Chorus, Flanger, Phaser, Room Reverb, Tape Delay, Distortion, Channel Mixer and Stereo Expander. The "more effects arrive later" placeholder under Delay and Reverb is gone.

## 2026-10-29: Export dialog redesign (pack 1)

- Export Mixdown now shows the choices as summary boxes (format, sample rate and bit depth, loudness, metadata) with a Change… button each, instead of one long form. An (i) icon beside Format explains what each format is for.
- Settings are remembered per format. Switching from MP3 to FLAC and back restores each format's own bitrate, depth and options. Stored in the `export.mixdown` pref under `formats`.
- M4A (AAC in an MP4 container) and raw AAC (ADTS, `.aac`) are separate choices. Raw AAC sits under "Other formats" so the common list stays short. Both use Windows Media Foundation, so they are Windows only; the raw path is not yet tested on a real encoder.
- Loudness normalization is a checkbox with a target drop-down, off by default.

## 2026-10-29: Convert Sample Type parity (export pack 2)

- Sample settings gain a Preset menu (CD, podcast mono and stereo, video and broadcast, high resolution, voice only, telephone). A preset sets rate, channels and depth together; anything else the user already chose stays.
- Resample quality has four steps (Draft, Good, Best, Highest) that set the length of the resampling filter. Best is the filter exports used before, so existing exports are unchanged. Shown only when a rate is chosen.
- Dither now has a shape (triangular, rectangular, gaussian), an amount (0.25 to 2 steps of the target depth) and noise shaping (none, light, strong). Light is a first-order error feedback, Strong second order. Both are plain error feedback on the quantizer, kept per channel, with the stored error clamped so a clipped peak cannot make the loop ring. Defaults are the old behavior: triangular, one step, no shaping.
- The numbers are our own and are not claimed to match Audition's presets or filters one for one.
- The same controls appear in Export Mixdown (Sample type window) and Batch Convert (Sample Settings).

## 2026-10-29: Marker compatibility (export pack 3)

- Export Mixdown has a second marker checkbox for WAV and FLAC. For WAV it writes every marker, of any type, as a cue point with its name, and gives range markers an `ltxt` length. It replaces the chapter cue points, since chapters are among the markers. The Check step then compares all of them.
- For FLAC it writes a CUESHEET block with a track at each marker start. It is off by default: a cue sheet has no names, and ffmpeg (so ffprobe and players built on it) turns the cue sheet into chapters and then ignores the named CHAPTER comments. A test now pins that behavior, and `flac -t` accepts the file.
- MP3 and M4A keep chapters only, since their chapter formats are for podcast chapters, not general markers.
- The README has a table of what each format holds. It says which parts are checked here and does not promise how other editors read them.

## 2026-10-30: Editing pack (0.8.0 part 9)

- Two more fade shapes: Exponential (slow start, the mirror of Logarithmic) and Equal Power (a quarter sine, so an equal-power pair keeps constant power across a crossfade). Clip > Fades has a Shape item for each, which reshapes the fades a clip already has and leaves clips without fades alone. Settings > General can start new fades in either. Export to Audition's session format writes Equal Power as its S curve and Exponential as linear, because that format has no names for them.
- Edit > Snap Selection to Zero Crossings moves both edges of a Waveform editor selection to the nearest place the sound crosses zero, within 20 ms either way, averaging the channels. It is an action, not a mode: it runs when asked and tells you how far each edge moved. A mode that snaps every selection waits for 0.9.0.
- Edit > Paste with Crossfade pastes like Paste, then lets the audio on each side of both joins run on by the chosen length (1 to 500 ms) and fades across the overlap, using the file's own audio past each join. Where no audio is left to run on, that join is left as a plain cut. It is three undo steps at most (delete if a selection was replaced, paste, crossfade) because each step reuses the existing edit path.
- Loudness Match can match by Peak or RMS as well as by loudness. Peak and RMS read both channels of the clip or track; RMS combines them as power. A change that would push the loudest sample past full scale is flagged and starts unticked, as with loudness.

## 2026-10-30: Problems report and file tags (0.8.0 part 10)

- Analysis > Find Problems reports clicks, clipped and flattened peaks, and mains hum (50 or 60 Hz with its harmonics) as a tab in the Analysis dialog, with times you can read off. It reports; it does not repair. Repair stays in the effects that already exist, so one report cannot silently change audio.
- File > Edit File Tags opens a small dialog for title, artist, album, year, genre, track and comment on a WAV, FLAC, MP3 or M4A file. Only filled-in fields are written, so blank fields never wipe what a file has, and chapters and audio are untouched. A file open in the Waveform editor is refused so two writers never touch one file.
- It is a dialog, not a docked Metadata panel. The panel waits for 0.9.0.

## 2026-10-30: Release 0.8.0

- Version bumped to 0.8.0 with `scripts/bump-version.mjs`. Release notes are in `docs/release-notes-0.8.0.md` and say what is untested (raw AAC on real encoders, Find Problems on varied recordings).
- Moved to 0.9.0: FX Panel analysis, suggested settings and A/B (needs raw recordings), the installer, leftover Audiform items, the User Guide, a persistent snap-to-zero mode, a docked Metadata panel, and the CI Node 20 warning.

## 2026-10-30: Snap to zero crossings as a mode (0.9.0)

- Edit > Snap Selections to Zero Crossings (Always) is a checked setting, off by default and saved between runs. When on, a dragged Waveform editor selection moves its edges to the nearest zero crossings within 20 ms when the mouse is let go. A click (no drag) is unchanged. If the lookup fails or the edges would meet, the selection stays where it was dragged. The one-shot Edit action stays.

## 2026-10-30: Metadata panel (0.9.0)

- Window > Metadata is a docked panel for the tags inside WAV, FLAC, MP3 and M4A files: add files, search them (by name, title, artist, album or genre), edit one file's fields, and keep named tag sets such as a show's artist, album and genre. A set can fill the open file's fields (nothing is written until Save) or be written to every file in the list. Sets are stored in the app preferences.
- It reuses the File > Edit File Tags writer, so the same rules hold: only filled-in fields are written, clearing a field does not remove it from the file yet, chapters and audio are untouched, and a file open in the Waveform editor is refused. Year must be four digits and Track a number or a number and total.
- Cover art is MP3 only (an ID3v2.3 APIC frame, JPEG or PNG, up to 8 MB, one picture, replaced when a new one is chosen). Writing text tags keeps the picture. FLAC and M4A cover art wait; the MP3 path is the one podcast hosts read.
- The File > Edit File Tags dialog stays for a quick edit of one file.

## 2026-10-30: Frequency bands (0.9.0)

- Clip > Split into Frequency Bands cuts a clip into two or three tracks (Low, Mid, High) at the frequencies you type, so each band can be compressed or EQ'd on its own. Each new track plays a copy of the clip through pairs of 2nd-order Butterworth Precision Filters at each edge, which is a 4th-order Linkwitz-Riley crossover. It is built from the filters that already exist, so everything can be opened and changed in the Voice Chain, and it is one undoable step. The original clip is muted, not removed.
- A cargo test adds the bands back together and requires the result within 0.4 dB of flat. With three bands that only holds when the two frequencies are at least six times apart (200 and 1200 Hz pass, 250 and 1000 do not, about 1 dB off), so the dialog refuses closer pairs. Four bands were also tried and dipped about 0.9 dB, so the limit is three. Fixing both needs an all-pass slot, which the effect list does not have.
- Reversed and locked clips are skipped. Clip volume and pan envelopes are not copied to the band clips.
- Precision Filter already has Butterworth, Chebyshev, Bessel and Elliptic, Phase Curve is the graphic phase shifter, and Hum Cut exists, so those roadmap items are not gaps.

## 2026-10-30: Pitch Tune and Pitch Curve (0.9.0)

- Effects > Pitch and Time > Pitch Tune and Pitch Curve work in the Waveform editor on the selection or the whole file, as one undoable edit. Pitch Tune pulls a voice toward a key and scale (strength, speed, and a limit past which a note is left alone as probably intended). Pitch Curve bends the pitch along straight lines between a start, an optional middle and an end point, up to 700 cents either way.
- One engine does both: the Show Pitch tracker reads the pitch every 10 ms, marks are placed on the waveform's peaks, and one-period grains are laid back at the new spacing (pitch-synchronous overlap-add). Each grain keeps its own spectrum, so the voice keeps its character and its formants stay where they were, which is the formant keeping the roadmap listed. Stretches with no clear pitch are left as they are, with 6 ms fades at the ends of the stretches that change.
- It is for one voice or instrument and small moves. A pure test tone gets a smeared waveform edge from the overlap, and large moves, several voices at once and noisy recordings will sound worse. Tests check the result with numbers (the pitch lands on the note, the bend follows its line, level and stereo balance hold, noise is untouched, strength 0 returns the audio unchanged) but nobody has listened to it on real speech yet, so the release notes call it experimental.
- Stereo and multichannel files move together: the pitch is read from the average of the channels and the same grains are moved in each.

## 2026-10-30: Release 0.9.0

- Version bumped to 0.9.0 with `scripts/bump-version.mjs`; notes in `docs/release-notes-0.9.0.md`. Adaptive noise reduction was on the plan but the Noise Reducer already learns the background as it plays, so nothing was added. The roadmap items that need a design call (master track and bus chains, automation modes) and the items that need Steve at the PC (Audiform, FX Panel analysis from raw recordings, installer, User Guide) are left for the next version.

## 0.9.0: Files panel menus

Right-click in the Files panel now gives two menus laid out like Audition's: one for empty space (New, Open, Import, Close Selected Files, Close All, Link Media, Dismiss Error Messages, Cancel Running Operations) and one for a file (Edit File, Insert into Multitrack, the same close group, Reveal, Import). Remove Unused Files, Try Reading Again and Select All stay as this editor's own extras. Close All removes every file and asks first when clips use them; it is undoable. Link Media points one selected file (and its session entry) at a new location in one undo step, then reads it again. Dismiss Error Messages removes the failed entries; Cancel Running Operations stops reads still waiting (a read already under way finishes). Middle-click on a file or session row closes it, like a browser tab. Context menus are now light with a blue highlight so they stand out from the dark panels. There is no separate file browser panel, so the Reveal in browser command is left out.

## 0.9.0: Browser-style tab keys

Approved by the project lead (2026-10-29), for a mouse with macro buttons that send browser tab keys. Ctrl+W and Ctrl+F4 run Close (the Audio File or session in front). Ctrl+Tab or Ctrl+PageDown steps to the next entry in the Files panel (sessions first, then ready files) and Ctrl+Shift+Tab or Ctrl+PageUp to the previous, wrapping around. A session comes to the front in Multitrack; a file opens in the Waveform editor. File menu: Next Session or File, Previous Session or File.

## 0.9.0: Clip look closer to Audition

The solid colored title bar on multitrack clips is gone; the clip name now floats over the clip in light text, as in Audition, and the Envelopes or Volume chip stays at the top right. The volume line's readout is a light box with dark text centered under the pointer and always signed (+0.0 dB). Other readouts (pan, fades, level handle) use the same box.

The fade handles at the top corners of each clip are no longer solid white boxes. Each is a small two-tone box that draws that fade's curve (light under the curve, dark above), rising for the fade in and falling for the fade out, so the shape shows at a glance.

## 0.9.0: Small fixes from real use

- Volume and pan dials draw their origin (0 dB, center) at 12 o'clock; the ends sweep 135 degrees either way.
- End in the Waveform editor goes to the end of the file (it used the multitrack's end before). In Multitrack, Home and End go to the start and the end of the last clip in the session.
- Dragging the view with the middle button shows the grabbing hand over the clips.
- QuickPass: the Scan button shows how far the scan is (`quickpass-progress` events, one per clip). A single long clip jumps from 0 to 100.
- Voice Chain presets open as a pop-out menu: Voice Chains split into Podcast Voices, Character Types, Cleanup and Voice Over, then the one-effect groups. Each built-in chain has a short description on the right (`PRESET_INFO` in chain.ts). Save your own chain under a name like "Podcast Voice - Host" to keep it in the Yours group.

## 0.9.0: QuickPass strip, delete and track choice

Delete (or Backspace) on the findings list strips the highlighted findings whatever Fix by is set to; Ctrl+A highlights them all; right-click gives Strip Selected, Strip All, the current action for selected or all, and Select All. A Tracks button lists the tracks with check marks to leave some out of the scan; locked clips are always left alone. The Scan tab shows the Gaps choice (leave open, close on that track, close on all tracks) when Fix by is Strip, so it is visible before stripping. A test pins that "leave open" moves nothing after the gap.

The Razor tool's toolbar icon and cursor are now a safety-razor blade (flat blade with a slot and two holes, one bevelled edge) instead of a knife.

Grouped clips share a color of their own (picked from the group), so a group stands out from single clips. A clip's own color is ignored while it is grouped and returns when it is ungrouped.

The volume line shows by default for new settings (as in Audition); the Envelopes chip still turns it off. Over the volume line and its points the pointer is the normal arrow. Check marks in context menus sit in the left margin so labels line up whether or not a row has one.

Ripple Delete is in the clip right-click menu, and Shift+Delete joins Shift+Backspace for it. Menu items now report errors instead of failing silently. An edit shortcut that cannot run (nothing selected, wrong panel) shows why in a notice.

Effect settings windows open in the middle of the screen and have a light title bar (title, On/Off and close button) so they stand out from the dark panels.

## 0.9.0: Speech Leveler window, panel sizes, scan progress

- The Speech Leveler window follows the classic speech leveler layout: Target Volume Level, Leveling Amount, Target Dynamic Range, Boost Low Signals, and an Advanced section with a Compressor (threshold) and a Noise Gate (offset). Our Most boost, Most cut, Response and Ignore below stay under Advanced. New engine settings: `amount`, `range`, `boost_low`, `comp_on`, `comp_thr`, `gate_on`, `gate_off`. Target Dynamic Range is our approximation: it widens the zone around the target where the level is left alone (range / 20 dB each side), so the default 45 gives a little over 2 dB. The compressor is a fixed 4:1 on the peaks left after leveling. The gate eases the sound down 20 dB below the floor plus the offset. Not tuned by ear.
- Every dockable panel has a minimum size (`MIN_SIZE` in docking/registry.ts), applied to groups, so a panel no longer squeezes its controls together.
- The loudness scan in the export dialogs shows a percent like the QuickPass scan.
- The Linux release job moves to ubuntu-22.04 and the AppImage loses "linux" from its name, after the AppImage catalog test failed on glibc 2.39. `release.yml` is delivered separately (a workflow file).

## 2026-10-29 Dynamics suite effect

- New effect `altaudio.dynamics_suite` (Effects > Dynamics): Gate, Compressor, Expander and Limiter in one window, run in that order, each section with its own On switch (Gate on by default, the rest off).
- It reuses the existing Gate, Compressor, Expander and Limiter processors, so the sound is the proven one. Latency is the limiter's.
- Built-in preset names from Audition (Hard Limiting, Noise Gate, and so on) are not shipped yet: single-effect presets are user-saved only. Held until Steve picks the values.

## 2026-10-29 Startup freeze fix

- The panel minimum sizes re-triggered a layout change every time they were set, which froze the window on "Connecting to core...". Limits are now set only when they change, and never re-entered. Reproduced in a browser: old code never finishes loading, fixed code does.

## 2026-10-30 0.9.5 part A: settings safety

- Settings stay in the per-user app config folder (never the install folder: uninstall and upgrade wipe it, and it is often read-only). A `portable` file next to the program switches to a `data` folder beside it. All config lookups go through `paths::config_dir`.
- `.aaebackup` is a zip with a manifest and the config files. Export Everything, Import (Merge keeps mine and adds what is missing, a differing file comes in as "(restored)"; Replace takes a snapshot first), per-category checklist. Keys and tokens are left out unless asked.
- Automatic snapshots: on any launch where something changed, and always before the first launch of a new version; the newest 10 are kept (hand-made backups are never pruned); optional copy to a sync folder. Backups live in Documents\Altered Audio Editor\Backups.
- Settings > Backup and Restore is the page. A restore asks for a restart.

## 2026-10-30 0.9.5 part B: Audition shortcut import

- Edit > Keyboard Shortcuts > Import from Audition reads Audition's exported XML. Each Audition command that has a matching action here (96 of them, matched by the keys Audition ships) takes the export's keys; our own extra default keys that Audition does not use stay (so Ctrl+F4 still closes). Any other action holding an imported key gives it up. Commands with no matching action and keys the reader can't decode are counted in the notice, never dropped silently.
- Importing your own export changes three actions (extra Audition keys on Deselect, Add Cue Marker and Settings).

## 2026-10-30 0.9.5 part C: theme lift

- Surface, border, lane and header tokens in `styles/tokens.css` are one to two steps lighter (Audition-like charcoal) and text is slightly brighter. The scope graphs (EQ, phase, spectrum) stay deep dark on purpose.
- Settings > Appearance > Panel brightness: Standard, or Classic (the old darker values, kept as `:root[data-surface="classic"]`). Stored as `surface` in the app settings and applied on start and on OK.

## 2026-10-29: 0.9.5 parts D, E, F (Libraries, Audio FX, layout)

- **Libraries are sections, not chips.** The bin chip strip is gone. The list is grouped into collapsible sections (by bin, by type, or none), with Filter, Group, Sort and list/tile controls in one toolbar row. The view is remembered (`libraries.view` in preferences). The panel always shows the whole library now; a bin is a section you fold, and dragging items onto a section header files them. Pictures (JPEG, PNG, up to 8 MB) are library items (`kind: "image"`, with width and height) and are copied into the library's `images` folder. Tiles show real thumbnails. Clean Up Library Folder now covers `images` as well as `audio` and still asks first.
- **Pictures drop onto cover art.** A picture dragged from Libraries onto the Metadata panel's cover slot sets MP3 cover art (`cover_set`). Chapter pictures are URLs in the chapter field, so local pictures do not drop there yet.
- **Audio FX is the quick tab.** Renamed from Audio FX Panel. Changes apply a moment after the last click under one History label ("Audio FX"), so a run of tweaks is one undo step. Auto can be turned off for an Apply button. Descriptions moved to tooltips and the duplicate "Off" word is gone.
- **Sound Types is the guided tab.** Dialogue, Music, SFX, Ambience: tick the jobs, pick a preset, set one Amount. It writes tagged ordinary slots (`Sound Types: <type>/<job>/<preset>/<amount>`) at the front of the chain. Sync is one way. If the effects are edited in the Voice Chain the preset reads "(Custom)" and the next change here rebuilds them. Sound Types and Audio FX replace each other's slots instead of stacking, so noise reduction is never doubled. Names avoid other products' panel names.
- **Status bar** shows the session's sample rate and bit depth and the free space on the session's drive (Documents when unsaved), refreshed every 30 seconds. New dependency `fs4` (MIT or Apache-2.0), credited in ATTRIBUTION.md.
- **Workspace switcher** sits at the right of the menu bar and uses the existing workspaces (Default, Focused Edit, Mixing, Voiceover, Music, Review and Export, plus saved ones). No second system.
- **Alt+1 to Alt+0 show or hide panels** (Files, Voice Chain, Audio FX, Sound Types, Libraries, Markers, Metadata, History, Levels, Mixer). Approved by the project lead in the 0.9.5 plan.
- **Dynamics window** draws the transfer curve (threshold and ratio handles drag on it) with sliders underneath, and ships six built-in presets listed apart from the user's own. Built-in presets are a general mechanism (`BUILTIN_EFFECT_PRESETS`) other effects can use.
- Track header width already resizes (drag its right edge) and the track meter is already vertical, so neither changed.

## 2026-10-30: UI polish after 0.9.5 testing

- **Slight rounding everywhere.** New tokens `--radius-sm` (3px), `--radius` (5px), `--radius-lg` (7px). Context menus, the menu bar's drop-downs, dialogs (and their title bars) and fields use them. The Audition look is a small rounding, not pills.
- **Readable drop-downs.** Option lists now take the theme's text and surface colors, and a disabled row such as "(No saved presets yet)" is dimmed grey instead of black on dark.
- **Effect windows lose their paragraphs.** How-to text moved behind an (i) in the window's title bar (`effect-help.ts`: the effect's description plus any how-to). Amp, Tube/Opto, Parametric EQ, Shaped Noise and Phase Curve no longer print hint lines.
- **One power button.** The "On/Off" text in an effect window's title bar is now the same power icon as the Voice Chain rows, in a rounded box. The row buttons got the same box so both read as buttons.
- **Amp Model dressed like the app.** Neutral surfaces, the app accent for labels, the same green as the power buttons for "on". The grille and orange are gone.

## 2026-10-30: 0.9.6 Audition chains and effect favorites

- **Import Chains from Audition** (Voice Chain > Presets, last row). Reads the racks in Audition's `EffectPresets.xml` (Windows: `%AppData%\Adobe\Audition\<version>\`), and makes a Voice Chain preset named "<rack> (Audition)" for each, under Yours. Same effects in the same order; effects switched off in the rack are left out so the chain sounds as it did there; effects with no equivalent here (its reverbs, channel mixer, graphic EQs and a few others) are skipped and named in the notice. Values are ours, except the limiter ceiling, which is stored as 1 + dB/100 and matches the preset names (0.999 is -0.1 dB, 0.97 is -3, 0.94 is -6). Everything else Audition keeps as normalized numbers or binary chunks whose scales we have not worked out; decoding more needs paired samples (a preset saved at known settings). Factory preset values are not in the file at all (names only), and Adobe's factory set is not bundled.
- **Effect favorites.** A star in the effect window's title bar adds an effect to Favorites, a short list kept in preferences (`effects.favorites`) and shown first in every effect menu (Voice Chain rows, track header effects).

## 2026-10-30: 0.9.7 plug-in settings and open audio files

- **Plug-ins in the Waveform editor are synced.** The Voice Chain in the Waveform editor lives in the open file's own document, but `PluginSync` only watched the multitrack session, so settings changed in a plug-in's window never reached the chain. Events for the file's slots were dropped, and the next rebuild pushed old values back (issue #27). `PluginSync` now takes extra documents (`more`) and commits to them as "Plug-in Settings" in the file's own history. Alternative considered: capture only before Apply and before playback. Rejected as the only fix because it misses plug-ins that change without telling the host, so open windows are also read every `POLL_EVERY` rounds (about 2 seconds), skipped while audio plays so a slow state read never stalls the sound.
- **Hosts survive session edits.** `session_apply` stopped every plug-in not in the multitrack session, which included the open audio file's. It now keeps those of the file open in the Waveform editor and the ones set aside (`kept_plugin_slots`).
- **Open audio files are listed.** The Files panel showed imported files and sessions only; files made by New Audio File, Paste to New File and Mix Down to New File had no row, so a second new file hid the first (issue #28). `waveRows` lists the open file and the set-aside ones, leaving out any already shown as imported files.
- **Bug report details.** Errors the app shows in the status bar are also kept in memory (the last twenty, with stack traces, user folders replaced by `<user>`). Help > Copy Bug Report Details puts them on the clipboard with the version, system, editor mode and plug-in ids. A report like "effect_update_depth_exceeded" names no component, and the stack does. No file or network is involved. The menu says "Bug Report Details" because another product uses another name for a similar item.

## 2026-10-31: 0.10.0 automation modes

- **Model.** `record_mode` (`write`, `latch`, `touch`; none means Read/Off) on tracks and buses, set with `set_track`/`set_bus` using `RecordChoice` (`off|write|latch|touch`; a plain `Option<Option<..>>` loses null on the wire). It is optional, so old files and the fixtures are unchanged. Picking a mode sets the lanes' on/off and the record setting as one undo step.
- **Recording is done in the frontend, per take.** `AutoTake` (Play to Stop) feeds moves into `Take` (auto-record.ts), which writes segments, merges them into the old lane (hold point just before, 20 ms glide back after a release) and thins them (Douglas-Peucker on the value axis, tolerance = share of the lane's range from the Settings slider). The result is committed once as `set_envelopes`.
- **Hearing it.** While a lane is being written the control's value is held over the lane in the engine through a small live-override table (`automation_live`, `automation_live_clear`; try_lock on the audio side, empty on contention, so audio never waits). Outside a write the control is applied directly with no history, then restored on stop so undo restores the lanes and nothing else.
- **Position.** Points are placed at the playhead. In routed sessions the mix runs half a second behind the fader; that only delays hearing, not where the point lands.
- **Effect settings.** Voice Chain sliders of built-in effects on tracks and buses go through the same take (`rec()` in VoiceChainPanel: grab on the first drag, move while dragging, release on commit). The direct step rewrites the slot's param in the chain without history; stop puts the original value back. Plug-in (VST3) controls are not recorded because lanes only exist for the built-in catalog.
- **Not yet.** The master lane (the engine does not play master envelopes), clip effects and the Waveform editor's chain.
- **Output None.** `Output::None` plays nowhere. In the graph it is `Dest::Nowhere`: the strip is processed and metered, its sends go on, but nothing reaches the master (same treatment as a send to a missing bus). A track with None counts as routed (`is_routed`), so the render thread mixes it. Exports use the same graph, so a track set to None is silent in a mixdown; the User Guide says so. Hardware outputs by channel are 0.11.0 (needs the engine to open a multichannel device and give strips their own channel pairs).
- **User Guide and welcome.** One Markdown file, `src/app/guide/guide.md`, is bundled with the app (`?raw`), parsed by a small parser (`guide.ts`: `##` sections, paragraphs, lists, bold and code) and shown in `GuideDialog`; the same file can go on a website later. No network. The welcome shows once when no settings were ever saved (`welcomeDue`); a saved `welcomeSeen` stops it, and existing installs (settings saved, no `welcomeSeen`) never see it.

## 2026-10-31: 0.11.0 hardware controllers (MIDI in)

- **Why a Rust module.** The rule is that the interface never touches hardware. `controllers.rs` opens inputs with `midir`, decodes only control change, note and pitch bend, and queues them. The interface polls every 25 ms (`controller_events`), like plug-in events; this avoids an event flood and keeps one path for tests. Pitch bend (a Mackie fader) is coalesced to where it ended up; knobs are never coalesced because a relative encoder sends how far it turned. The queue is capped at 512.
- **Mapping.** A binding is a source (kind, channel, number) and a target (a strip's volume, pan, mute, solo, arm or fader touch, the master, a menu command, or a bank move). One source has one binding; the same target can have many sources. Stored in settings (`controllerPorts`, `controllerBindings`) and cleaned on load.
- **Mackie layout.** Faders are pitch bend on channels 1 to 8 (the master is channel 9), knobs are CC 16 to 23 sending turns, buttons are notes (arm 0 to 7, solo 8 to 15, mute 16 to 23), fader touch is notes 104 to 111, bank buttons 46 to 49 and transport 91 to 95. Built from the published Mackie Control note map; not verified on a BCF2000 yet (needs a tester).
- **Faders and automation.** A moved fader goes through `AutoTake.control`, the same path as the mouse, so Write, Latch and Touch work with hardware. With a touch note the grab and release are exact; without one, a fader counts as let go 400 ms after its last move.
- **Not yet.** Motor feedback (needs MIDI out and a way to say where each fader should sit when the bank changes or automation plays), scribble strips and meters, jog wheel, MIDI keyboard input for recording. Hardware outputs by channel (the other 0.11.0 item) are separate.

## 0.12.0: tag clearing, FLAC and M4A cover art

- A tag field sent as an empty string means "remove it"; a field left out (None) means "leave it". Only the tag editors send empty strings (`saveTags`). Batch overlay still treats blank as keep-old, so batch convert is unchanged.
- WAV and M4A tag writers already rebuild the whole list, so cleared fields drop there; MP3 and FLAC remove the matching frame or comment.
- Cover art is dispatched by extension in `export/cover.rs`. FLAC uses a PICTURE block placed after STREAMINFO; M4A keeps the `covr` item across text-tag writes, and cover writes keep every other item. Width and height in the FLAC block are read from the PNG or JPEG header, zero when unknown.
- CI: upload-artifact v6 and download-artifact v7 are the first majors on the Node 24 runtime; checkout v5, setup-node v5 and rust-cache v2 already were.

## 0.12.0: welcome dialog on install and big upgrades only

- `welcomeSeen` (a flag) became `welcomeRev` (the newest page revision seen). Pages live in `src/app/welcome.ts` with a `rev`; `WELCOME_REV` is the highest. A fresh install shows all pages; rev 0 is install-only. An upgrade shows only pages newer than the saved revision, then records the new revision. Old `welcomeSeen: true` and settings saved before the welcome existed both count as revision 1.
- Rule for adding a page: only for a change worth stopping the person for (a new way of working, not a fix). Pictures are optional PNGs in `src/assets/welcome/`, matched by name; a missing file shows text only.

## 0.12.0: tag clearing, FLAC and M4A cover art

- A tag field sent as an empty string means "remove it"; a field left out (None) means "leave it". Only the tag editors send empty strings (`saveTags`). Batch overlay still treats blank as keep-old, so batch convert is unchanged.
- WAV and M4A tag writers already rebuild the whole list, so cleared fields drop there; MP3 and FLAC remove the matching frame or comment.
- Cover art is dispatched by extension in `export/cover.rs`. FLAC uses a PICTURE block placed after STREAMINFO; M4A keeps the `covr` item across text-tag writes, and cover writes keep every other item. Width and height in the FLAC block are read from the PNG or JPEG header, zero when unknown.
- CI: upload-artifact v6 and download-artifact v7 are the first majors on the Node 24 runtime; checkout v5, setup-node v5 and rust-cache v2 already were.

## 0.12.0: welcome dialog on install and big upgrades only

- `welcomeSeen` (a flag) became `welcomeRev` (the newest page revision seen). Pages live in `src/app/welcome.ts` with a `rev`; `WELCOME_REV` is the highest. A fresh install shows all pages; rev 0 is install-only. An upgrade shows only pages newer than the saved revision, then records the new revision. Old `welcomeSeen: true` and settings saved before the welcome existed both count as revision 1.
- Rule for adding a page: only for a change worth stopping the person for (a new way of working, not a fix). Pictures are optional PNGs in `src/assets/welcome/`, matched by name; a missing file shows text only.


## 2026-11-19: Update notice is a corner toast, with an every-start option

Decision (Steve, after a Discord request): the optional update check can run at every start as well as weekly, and a found update shows a small non-modal notice in the bottom right corner with a "See what's new" button, instead of one status bar line. This replaces the "never a pop-up" part of the 2026-10-14 decision. Still true: off by default, never during playback or recording at launch, one small file from GitHub releases, nothing installs without a click. Same day, Steve added: install at launch only if the user turns it on (Settings > Privacy, "Install it for me when the program starts", off by default). It only runs for copies that can update themselves, uses the same signature check, asks about unsaved work as File > Exit does, and falls back to the corner notice if declined or if it fails.

## 2026-11-19: 100% Rust, no webview, done in phases

Decision (Steve): the goal is 100% Rust, or as close as possible, with no WebView2/Chromium. Python is acceptable only as optional tooling or a clearly isolated AI sidecar, and ONNX in Rust is preferred. Each release moves some logic across. 0.43.0 adds `src-tauri/src/events.rs` (an `EventSink` trait that every progress and file event goes through) and `src-tauri/src/selection.rs` (Rust copy of the selection and playhead rules), both checked against `shared-fixtures/selection.json` from vitest and cargo test. Rust is about 50% of the code by size at this point; the rest is TypeScript and Svelte, and falls as panels are ported.

## 2026-11-20: AppCore handle, and releases can start from GitHub without a tag

Phase 0 of the native move: `src-tauri/src/app_core.rs` adds `AppCore`, a cloneable handle that holds the event sink and is managed at startup. Core logic will take it instead of `AppHandle`; commands move behind it a few at a time, and shared state joins the handle as they do. The module is not named `core` so it cannot be confused with the Rust `core` crate.

The Release workflow also accepts a manual start (Actions, Release, Run workflow, with the version). The tag in file names, update links and the draft title comes from one `TAG` value, which is the pushed tag or `v` plus the typed version. Manual starts only run from main and still stop if the version files do not match. The draft is created with its target set to the built commit; GitHub makes the tag when the draft is published. Reason: the cloud session that prepares releases cannot push tags, and this removes the one manual step before a draft.

## 2026-11-20: Startup timing log (Phase 1 of the native move)

`src-tauri/src/startup.rs` stamps each launch stage with the time since the process began and writes `startup-timing.log` in the settings folder, replacing the last launch's file. The interface adds its own stages through the `startup_mark` command. Local file only, no network, no personal data. Reason: Steve reports a launch of about a minute; it must be measured before a native shell inherits the cause. The first reading needs a cold start on his Windows PC. Whatever the log shows as the biggest gap is fixed next, as its own change.

## 2026-11-20: AppCore carries the folders; first commands moved behind it

`AppCore` now holds a `Dirs` value (settings folder, backups folder) worked out once at startup by `paths`, each keeping its error text so commands report failures as before. `keymap`, `preferences` and `workspace` commands take `State<AppCore>` and use `core.config_dir()`. Their logic already lived in `session::*` as plain functions, so these commands were the cheapest to move and show the pattern: a command resolves nothing itself, it hands the core's folder to a plain function. Next families: backup, template, library, cache, links. Engine and recording commands last.

## 2026-11-20: Backup and template commands move behind AppCore

`AppCore` now also carries the app version (`with_version`, set once at start-up) and gives the templates folder (`templates_dir`, the settings folder plus `templates`). The backup commands (info, export, import, snapshot now, set options) and the template commands (list, save, delete) use it instead of `AppHandle`. The two backup commands that open a file dialog (`backup_pick_save`, `backup_pick_open`) still need the window and stay as they are until dialogs get their own seam. Next families: library, cache, links.

## 2026-11-20: A tag push for an already released version builds nothing

Publishing a draft made by a manual start creates the tag, and the Release workflow also starts on tag pushes, so each publish began a second build that would have made a duplicate draft (seen with 0.44.0 and 0.45.0). The first job now checks whether a release for the pushed tag already exists. If it does, the run says so and every build job is skipped. Manual starts and a fresh tag with no release behave as before. Limit: a draft release is invisible to the workflow's read-only token, so a tag pushed while only a draft exists would still build. That is the old tag-first route and is rare now.

## 2026-11-20: Drag the edges of a time selection (issue 125)

`src/panels/editor/selection-edge.ts` holds the pure part: which border the pointer is over (`edgeAt`, within 6 pixels, so reach follows zoom) and which border stays put (`anchorFor`). The Waveform Editor and the multitrack Time Selection tool both start their normal range drag with the opposite border as the anchor, so snapping, edge scrolling and the zero-crossing snap all work unchanged. A press-and-release on a border changes nothing. The hover cursor is a resize arrow. Only the Time Selection tool in the multitrack view picks up borders: with the Move tool a press on empty space still draws a box, because clips and the box select need that press. Reason: the reporter's other half of the request. The keyboard half shipped in 0.43.0.

## 2026-11-20: Kdenlive added as a reference source; OTIO import planned (issue 120)

Steve approved Kdenlive (GPL-3.0-or-later overall, per-file headers vary) as a third reference source, on the same rules as the other two: algorithms and formats only, no interface, workflow or data model, credit in `ATTRIBUTION.md`, ask before porting more than one algorithm, check every file's SPDX header. The goal is the cleanest and cheapest route to each feature, not the most features. OpenTimelineIO import (issue 120) is built from the OTIO JSON spec in Rust, with Kdenlive's own exported files as test samples when available. Export already exists since 0.27.0. Kdenlive reads and writes OTIO since 25.04 (C++ libraries).

## 2026-11-20: Scheduled document reviews

Steve: legal, security, readme and how-to documents are reviewed every 5th release, and every 10th release gets the full review with the licence checks. The list and the schedule are in `docs/doc-review-checklist.md`, and `CLAUDE.md` Conventions points to it. The review is the first item of that release. The first one due is 0.50.0 (full), covering everything since 0.40. Reason: the app and its promises change faster than the documents that describe them, and the privacy, security and licence documents are the ones that cost something when they are wrong.

## 2026-11-20: What is in 1.0

Steve: 1.0 is a fully workable program, as close to 1:1 with the reference editor as possible, that schools can use cleanly. It includes the full Rust interface, video, MIDI tracks and instruments, soundboard live play and localization. Anything that uses AI or makes outside calls comes after 1.0: transcription (Whisper), the Transcript panel, text-based editing, filler word removal, captions from speech, show notes, Music Remover, new speech or enhancement models, RSS.com upload, Podcast Manager sync, the local MCP endpoint. The noise reducers already shipped run on the user's machine and stay. The P7 items in `CLAUDE.md` marked for transcription, text-based editing, Podcast Manager sync, Publish Package upload, Music Remover and the social clip extractor are therefore post-1.0 in practice. Reason: a smaller, finished program that schools can trust is worth more than a longer feature list, and every outside call needs the privacy work to be redone.

Confirmed by Steve the same day: the noise reducer built on nnnoiseless stays in 1.0, and the Chapters and Podcast Publish panels keep their local parts (chapter editing, local export) in 1.0 while the upload and transcript parts come after. DeepFilterNet, which also ships and runs locally, was not named in the answer; it stays as built until Steve says otherwise.

## 2026-11-20: centered notices for results people must not miss

Export finished or stopped, stem export, mixdown and the session upgrade message now show in a centered, non-blocking message (`showCenterNotice` in App.svelte). Other notices stay in the status bar. Reason: the status bar notice sat in a corner and was missed. Steve asked for the move.

## 2026-11-20: opening several audio files only fills the Files panel

Supersedes the File > Open entry that placed each audio file on its own track in an empty session. Two or more files opened by File > Open, a recent file or the file manager now go to the Files panel only. A multitrack is made by dropping files on the Editor together or dragging them from the Files panel onto tracks. Reason: Steve found that opening files should not create a session he then has to save or close.

## 2026-11-20: bottom-left panel group can shrink to its tabs

The Voice Chain, Batch Convert and QuickPass minimum height went from 220 to 260 down to 36 (the tab strip), so the group can be dragged down or tucked away. Batch Convert now scrolls when short, like the other two. Reason: Steve could not drag the group down. Other groups keep their minimums until reported.

## 2026-11-20: spectrogram color schemes (issue 141)

The Spectrogram Colors popover gets a row of schemes (`SPECTRUM_PRESETS` in app/colors.ts). Two are named by Steve: **Default** (purple, red, orange, yellow, the look the reporter asked for, our own values) and **AAE** (the earlier teal and gold look). The rest are quiet and loud pairs run through the existing palette. One new setting, `colors.spectrumScheme` ("" for Default, "aae"), applies only while quiet and loud are both empty; custom colors win over it. Reason: the teal path cannot be made from a two-color pair. Consequence: people who never set colors now see the new Default; AAE restores the old look.

## 2026-11-20: OpenTimelineIO import (issue 120)

File > Import Session (.otio) builds a new session from an OTIO JSON timeline (`src-tauri/src/otio_import.rs`, command `session_import_otio`), modeled on the .rpp import. Written from the public format description with `serde_json`, no new dependency and nothing ported. Brought in: audio tracks, clips, gaps, timeline and track markers, enabled state. Reported as left out: transitions, clip effects and speed changes, markers on clips, video tracks, nested sequences, clips with no media. Media start times are subtracted so a clip that starts at a timecode offset still reads the right part of the file. A video frame rate is never used as the session rate; those files get 48 kHz. A round-trip test reads back what our own export writes. Not tested yet against a real Kdenlive file; one was requested on the issue.

## 2026-11-20: no rebuild from scratch; AudiForm 2 is read for ideas only

Steve decided the Rust move continues as a port (the interface and its logic move onto the existing Rust core step by step, behind `AppCore`), not a rebuild from scratch. Reason: every release stays usable and hand-tested, and the audio core is already Rust. Steve also approved reading AudiForm 2 (a GPL-3.0-or-later Rust editor by the author of an earlier fork of this program) for ideas only: learn from its public README and docs, take nothing from its code, and build our own where it makes sense. Recorded in CLAUDE.md under Reference sources. Its performance claims are its own and unverified.

## 2026-11-20: ideas adopted from AudiForm 2's README

Steve agreed all nine ideas listed in docs/backlog.md ("Ideas adopted from reading AudiForm 2's README") are needed, with one change: no named theme set. The only theme work is a light and dark pair with a toggle. Items 1 to 3 (Report a Problem diagnostics, the ASIO probe, the speed benchmark) go into 0.50.0 with the document review and the next AppCore batch.

## 2026-11-20: update notice moves to the middle of the window

Steve found the bottom right corner notice too easy to miss. The update notice now sits in the middle of the window, still non-blocking (work continues behind it), with "See what's new" and "Later". The fallback after a declined install-at-launch uses the same notice. Rules unchanged: off by default, never during playback or recording.

## 2026-11-20: DeepFilterNet stays in 1.0; new features are written in Rust

Steve, after publishing 0.49.0: DeepFilterNet goes into 1.0, and sooner rather than later. It is already in Rust and shipping: Speech Denoiser (High Quality), DeepFilterNet3 through `deep-filter-rt` on tract, since 0.36.0. So the work left is the tuning and speed side, not a port. It stays on the user's machine, so it fits the 1.0 rule (no outside calls). Also from Steve: new features are built in Rust. From now on the logic of every new feature goes in the Rust core (`AppCore` and the engine, with tests that run on Linux), and the Svelte side stays a thin view over it, so each feature moves to the native interface with no rewrite. The open question of freezing new Svelte-only features at the Phase 2 gate is settled by this rule.

## 2026-11-20: 0.50.0 document review done (full)

Ran the full review in `docs/doc-review-0.50.0.md`. Fixed the README downloads, ROADMAP (1.0 line, product name), PRIVACY (links, Report a Problem, Copy Bug Report Details), SECURITY wording and RELEASING (real release flow). npm licences are clean. Open for Steve: a Rust licence audit in CI (`cargo deny`), a pass over other products' names outside the deliberate compatibility mentions, the in-app guide pass, and the web pages outside the repo.

## 2026-11-20: AppCore batch for 0.50.0 (libraries root, working-files folder, peaks)

Three more pieces of logic moved out of Tauri command bodies into `AppCore`, so an interface that is not Tauri can call them: `libraries_root()` (where new libraries go), `cache_root()` (the working-files folder, honouring the folder picked in Settings) and `peaks_ensure()` (builds waveform peaks and sends `peaks-progress` through the event sink). `Dirs` now also carries the Documents, home and app cache folders, worked out once at startup. The commands `library_default_root`, `peaks_ensure` and `cache::cache_root` are thin wrappers, so nothing in the interface or in other commands changed. Tests cover the Documents, home and app cache fallbacks and the picked-folder rule, and run on Linux.

## 2026-11-20: type a value into a dial; export progress in the middle

Steve: the number beside a track's volume dial (for example -2.0) should be clickable so he can type a value. Every dial now does this (track, bus and master volume, pan, click level): click the number, type, press Enter (Escape cancels). Volume takes "-2", "+3.5" or "-6 dB"; pan also takes "L30", "R20" and "C". Values outside the dial's range are held to its ends, and a bad entry changes nothing. Each typed value is one undoable edit, like a drag. Same day: the export progress box (mixdown, stems, bounce, playlist, video) sits in the middle of the window, still without blocking work behind it, instead of the lower right corner.

## 2026-11-20: keep unknown fields on load and save (sessions)

From the AudiForm 2 README idea list, agreed by Steve. `Session`, `Track` and `Clip` now carry an `extra` map (`#[serde(flatten)]`, skipped when empty, left out of the published JSON Schema). A key this version does not know is read, kept and written back on save, so a session that passes through an older build, or between the old and the native interface, loses nothing. This is not a version bump: files without extra keys are written exactly as before. Side effect to know: a key the interface sends inside a track or clip that the core does not model is now saved instead of dropped, so the interface should not send private working fields in those objects. Covered by two tests in `tests/roundtrip.rs`. Other document types (library, template, workspace, host profile) are still plain; add the same field when one of them needs it.

## 2026-11-20: light and dark theme with a toggle (idea 5)

Steve wanted themes limited to one light and one dark with a toggle, nothing else. `theme` (dark or light, default dark) is an app setting, switched from View > Light Theme (the label flips to Dark Theme) or Settings > Appearance > Theme. The light theme is a second set of the same color tokens in `src/styles/tokens.css` (`:root[data-theme="light"]`), so panels, docking tabs and dialogs follow it with no per-panel code; canvases that read tokens when they draw are asked to redraw on a switch. The Classic panel brightness option only affects the dark theme. No keyboard shortcut was added (needs Steve's approval). Not checked by eye yet: canvas drawings that use fixed hex colors (about 40 places in the editor panels) may still look dark-theme-only on the light theme until Steve reports them; those are fixed one panel at a time by moving the color into a token. Also fixed in passing: the Appearance help text no longer names another product.

## 2026-11-20: Drive Manager locations move onto AppCore

`browse_locations` no longer reads folders from the Tauri handle. `Dirs` now holds the user's common folders (Home, Desktop, Documents, Music, Downloads) and `AppCore::browse_locations` builds the list, so the native interface can call it with no webview. The command is a thin wrapper. A test covers that only folders that exist are listed.

## 2026-11-20: Autosave and new-session folders move onto AppCore

`AppCore::autosave_dir` and `AppCore::sessions_default_folder` now work out the crash-recovery folder and the default folder for new sessions. The session commands call them; `session_default_folder` takes the core directly and `autosave_dir` is a one-line wrapper, so no command signature changed. Media and export commands were checked and left alone: they only use the Tauri handle for file dialogs (shell UI) and progress events, which already go through the event sink.

## 2026-11-20: README claim-by-claim audit (for 0.51.0)

Each statement in the README was checked against the code, CI and this log. Fixed: the Speech Denoiser line now names DeepFilterNet3 (High Quality) beside RNNoise; the "Music Remix" bullet is gone (no such feature, it repeated Music Fit); `.otio` import is listed; "Also from this release" is reworded; the update line now says the install-at-start option exists (off by default); the file-formats table gains the preferences file (`altaudio.preferences`, `.alprefs`); the build line says "from this repository's source" (releases are built from main, and the tag is made when the draft is published); the clippy command matches CI (`--workspace`); a comma typo; the CPU line covers live audio only (the app crate forbids `unsafe` and the plug-in host is the one exception, stated). Checked and true: the determinism claims (tests render the same bits at every block size and for every built-in effect), installer modes, MSI name, schema list, update-check settings, 16 slots.

Not verified here, to check in the 0.55 review: the Windows-only claims (System audio input, Mixdown Into Video, AAC export), Publish Package file contents, the markers table (ffprobe and flac -t results), and the guide's chapter list.

## 2026-11-20: 0.51.0 batch, Waveform editor commands on AppCore, dead frontend code out

The Waveform editor's commands (`wave.rs`, `wave_fx.rs`, 12 in all) take the core instead of the Tauri handle: cache folder through `AppCore::cache_root`, progress through `AppCore::emit`. Frontend code that nothing references was removed, found by listing every exported name that appears once in `src` (its own definition) and checking each by hand: the four old single-layout and wave_get invoke wrappers in `core.ts`, `setToTags`, `isTake`, `describeSetup`, `rotationToward`, and the unused constants `TARGETS`, `DEFAULT_THIN`, `AAC_RATES`, `DEFAULT_BATCH`. Kept on purpose: the Rust commands `workspace_load`, `workspace_save`, `workspace_clear` and `wave_get` (registered but never called by the interface today; they go when the native interface settles which calls it needs) and the keymap format constants.

## 2026-11-21: Phase 2 spike started, in `native-spike/`

The native interface spike is its own crate with its own workspace, so the app's CI and releases never build it. It uses egui (eframe) and egui_dock: a dock layout, a transport bar with a frame-time readout, a synthetic three-hour waveform drawn each frame, thirty-two animated meters and text fields. It writes `spike-timing.log`. A separate workflow, "Native spike", builds it on Windows and keeps the `.exe` as a run artifact, so Steve can try it without a toolchain. The spike is not shipped and adds no dependency to the app. Licences of its dependencies are checked, and credited in `ATTRIBUTION.md`, only for the toolkit that is chosen at the Phase 2 gate; Slint's terms still need a read. Steve's goal is the gate result in Q1 2027, with the spike starting before Phase 0 is finished. Also: the cloud box has disk again (the old 0.41 build cache was cleared with Steve's approval), so Rust changes can be checked locally with `cargo check`.

## 2026-11-21: export and plug-in scan progress through AppCore

The five export commands that report progress (`export_mixdown`, `export_mix_into_video`, `export_merge`, `loudness_check`, `analyze_audio`) and `plugins_scan` take the core and send `export-progress` and `plugins-scan-progress` through `AppCore::emit`. The file dialogs in `export.rs`, `media.rs` and `session.rs` stay on the Tauri handle on purpose: a dialog and its parent window belong to the interface layer, and the native interface will bring its own. The video commands (`video.rs`) fetch their state from the handle inside a worker thread; moving them needs a shared handle type for open videos, so they wait for a change that is worth its risk.

## 2026-11-21: startup log gets more stages and joins the bug report

A cold-start reading from Steve's PC (0.50.0) showed the first frame at 1.42 s, with 0.33 s in the core and 1.08 s for the interface to mount in WebView2. His launches feel much longer than that, so the slow part is outside what the log covered. The interface now also stamps "settings loaded", "libraries restored", "settings applied", "recovery checked" and "launch files opened". Help > Copy Bug Report Details includes the log (new command `startup_timing`). Time before the process starts (a Windows scan of a new `.exe`, a cold WebView2) cannot be logged from inside the app; the stopwatch from double-click to window remains the way to see it.

## 2026-11-21: where settings, backups and Documents live no longer needs the window handle

`paths.rs` took the Tauri handle to find the per-user config area and Documents. It now takes a plain `SystemDirs` (config area, the two older settings folders, Documents), filled once from the shell at startup (`SystemDirs::from_tauri`). `config_dir`, `backups_dir`, `migrate_settings` and `migrate_documents` use it, with a test, so a native interface can fill the same struct from its own system calls. What still takes the Tauri handle on purpose: file dialogs and their parent windows, opening links, the plug-in window owner, the updater and the video commands (state fetched inside a worker thread). That is the shell. The core's own logic is now independent of the handle, which was the goal of Phase 0.

## 2026-11-21: dial input rules in Rust

Typed dial values (`parseNumber`, `parsePan`) now have a Rust copy in `src-tauri/src/dial_input.rs`. Both copies are tested against `shared-fixtures/dial-input.json`, the same way as the selection rules. Reason: Phase 3 moves interface logic to Rust, and a shared fixture proves the two agree before the TypeScript copy goes away. No behavior change in the app; the interface still uses the TypeScript copy.

## 2026-11-21: time input rules in Rust

Typed times and selection edits (`parseTime` for the time, samples, timecode and seconds formats, and `editSelection`) now have a Rust copy in `src-tauri/src/time_input.rs`, tested against `shared-fixtures/time-input.json` with the TypeScript copy. The bars format stays in TypeScript because it needs the session tempo, which has not moved to the core. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: dial maths in Rust

The dial's drag, key and pointer rules (`src/app/knob.ts`) now have a Rust copy in `src-tauri/src/knob.rs`, tested against `shared-fixtures/knob.json` with the TypeScript copy (compared to 1e-9, since the two languages may differ in the last bit). No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: the startup log is written atomically

CI on the dial maths PR failed once on `startup::tests::marks_are_written_once_a_folder_is_set`. Cause: the log was rewritten with a plain write, which empties the file first, so a reader could see it empty or half written while another stage was being stamped. The log is now written to a side file and swapped in, with a direct write as the fallback if the swap fails. A new test reads the log while another thread stamps 400 stages; it fails with the old write. This also covers Help > Copy Bug Report Details and anyone opening the log while the program runs.

## 2026-11-21: In and Out rules in Rust

The In and Out point rules (`markIn`, `markOut`, `clearIn`, `clearOut` in `src/app/in-out.ts`) now have a Rust copy in `src-tauri/src/in_out.rs`, tested against `shared-fixtures/in-out.json` with the TypeScript copy. It reuses the `Selection` type from `selection.rs`. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: audiobook delivery check in Rust

The audiobook delivery check (`acxCheck` in `src/app/delivery.ts`) now has a Rust copy in `src-tauri/src/delivery.rs`, tested against `shared-fixtures/delivery.json` with the TypeScript copy. The expected values come from the TypeScript check, so the grades, the gain figure and the advice text match word for word. Two JavaScript behaviors needed exact copies: `Math.round` sends halves toward positive infinity (Rust's `round` sends them away from zero, which differs for negative gains), and `toFixed(1)` rounds an exact tie up in size. Both have helpers and tests. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: color ramps in Rust

The analysis color rules (`src/app/colors.ts`: hex and HSL conversion, `ramp`, and the 256-entry `spectrumLut`) now have a Rust copy in `src-tauri/src/colors.rs`, tested against `shared-fixtures/colors.json` with the TypeScript copy. Hex strings and palette bytes match exactly across six color pairs, including an unreadable color that falls back to the default. The native interface will draw spectrograms from this. The JavaScript-compatible `js_round` and `js_to_fixed1` helpers moved to `src-tauri/src/js_compat.rs` so the delivery check and the colors share one copy. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: fader maths in Rust

The mixer fader rules (`src/panels/mixer/fader.ts`: travel to dB and back, and the dB and pan labels) now have a Rust copy in `src-tauri/src/fader.rs`, tested against `shared-fixtures/fader.json` with the TypeScript copy. The labels match exactly, including JavaScript's rounding of halves: a pan of -50.5 reads L50 and -0.5 reads C. Writing the fixture exposed a gap in the shared `toFixed` helper: JavaScript prints negative zero as 0.0, so `js_to_fixed1` now does too, with a test. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: Dynamics curve in Rust

The Dynamics window's graph maths (`src/panels/voice-chain/dynamics.ts`: `transfer`, `curvePoints`, `ratioFromSlope`) now has a Rust copy in `src-tauri/src/dynamics_curve.rs`, tested against `shared-fixtures/dynamics-curve.json` with the TypeScript copy (6 curves across 16 input levels, point lists with the default and custom ranges, and the slope clamp). Rust has no default arguments, so the default range and steps are named constants. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: the ASIO build fetches its own SDK, and a missing ASIO build is stated on the draft

Issue 167: ASIO was greyed out in 0.51.0 and 0.52.0. What the 0.52.0 Release log shows: the ASIO build step failed inside `asio-sys`'s build script. It downloaded the SDK from Steinberg, extracted it, then could not find `asio_sdk\host`. That script is meant to rename the extracted folder (any name starting with "asio") to `asio_sdk`, and that did not happen. The release workflow then fell back to a build without ASIO and logged only a warning, so two releases shipped without ASIO. CI did not catch it because the ASIO check job restores a cached build and never reruns the build script.

What is not proven: why the rename did not happen. Today's download unpacks to a folder named `ASIOSDK`, which that lookup should accept, so the download may have been laid out differently when the release ran, or something else in the temp folder got in the way. The fix does not depend on the answer.

Fix: a small shared step (`.github/actions/asio-sdk`) downloads the SDK, finds the folder that holds both `host/pc` and `common`, and sets `CPAL_ASIO_DIR` to it, so cpal's own lookup is never used. If it cannot find them it prints the SDK's folder layout. The ASIO check job in CI runs the same step, so a change to the SDK fails CI instead of the next release; on its first run it built `asio-sys` from scratch on a fresh Windows runner and passed. In the release workflow the step is allowed to fail (the release still falls back), but the draft release text now starts with a plain "No ASIO in this build" note when that happens. The in-app updater notes are not changed by it. ASIO has still not been tested with real hardware.

## 2026-11-21: Time display in Rust

The Decimal time display (`src/lib/time.ts`: `samplesToSeconds`, `formatDecimal`) now has a Rust copy in `src-tauri/src/time.rs`, tested against `shared-fixtures/time.json` with the TypeScript copy (22 sample positions at 4 sample rates, the seconds conversion, and the five bad sample rates that must be rejected). Positions are `f64` in Rust, as they are numbers in TypeScript, so the two agree on fractional samples. A tiny negative position keeps the sign ("-0:00.000"), as it does today. Bad rates return an error instead of throwing. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: Matroska and WebM audio (issue 174), and a length fix for `.mkv`

Issue 174 asked for Matroska. The reader was already built in (Symphonia's `mkv` feature) and `.mkv` was on the import list, but `.mka` (audio-only Matroska) and `.webm` were not, so those files were refused as "not an audio file". Both are added to the list in `codecs/mod.rs` (the Open dialog, drops and folder scans all read that one list) and to the copy in `src/app/session-files.ts`.

Testing with ffmpeg-made files showed a second problem that was already there: Opus, Vorbis, FLAC and AAC inside Matroska probed with length 0. These containers store no duration per packet for those codecs, so adding up packet durations gave zero, and an import would have made an empty clip. Fix in `codecs/probe.rs`: when the packet durations add up to zero, the length is the span from the first packet time to the last, plus one average packet for the last packet itself. That is an estimate, off by up to about one packet (roughly 20 to 90 ms on the samples), and it errs long, not short, so no audio is cut off. An exact length would need a full decode on every import, which was not worth the wait on a long episode. Not changed: files whose container or header gives a duration keep using it.

Tests: six half-second sample files in `src-tauri/tests/media` (FLAC, Opus, Vorbis, AAC and MP3 in `.mka`, and Opus in `.webm`) are probed for codec, rate and length, and decoded end to end. `docs/codecs.md` lists the formats and the length note. Not covered: a Matroska file with several audio tracks (the first one is read, as for other formats), and a `.webm` with video (its sound opens; the picture does not, since `.webm` is not on the video list).

## 2026-11-21: The Waveform editor follows a recording again (issue 178)

Reported on issue 167: while recording in the Waveform editor the view stopped scrolling with the new audio, which 0.34.1 had fixed. Cause: `setView` limits the scroll so the view never runs past the end of the file (added in 0.42.0), but a take in progress is not part of the file yet, so each follow scroll was clamped back to the end of the old audio. Recording into an empty file left the view stuck at the start.

Fix: the limit is now a small function, `maxScroll` in `src/panels/editor/follow.ts`, that knows where the recording has got to. Following may page the view so the end of the recording sits 20 pixels from the left edge, as playback does. A scroll by hand may reach the end of the recording but not pass it. With no recording the limit is exactly what it was. The function has unit tests. What is not tested: the live behavior in the window, since the workspace cannot record audio; it needs a hand test (record into an empty file and into one with audio, at a normal zoom and zoomed in, and check the view follows; scroll by hand and check it holds until the next take).

## 2026-11-21: Clip selection rules in Rust

The rules behind Edit > Select and the empty-track menu (`src/app/clip-select.ts`: `anchorStart`, `clipsFrom`, `clipsUpTo`, `nextClipId`) now have a Rust copy in `src-tauri/src/clip_select.rs`, tested against `shared-fixtures/clip-select.json` with the TypeScript copy (six clip layouts, including shuffled order, clips that start together and fractional starts, against twelve chosen sets and eleven playhead positions). Clips that start together keep their track order in both copies, since both sorts are stable. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: Bug report link in Rust

The Help > Report a Problem link (`src/app/bug-report-link.ts`: `osFrom`, `reportUrl`) now has a Rust copy in `src-tauri/src/bug_report_link.rs`, tested against `shared-fixtures/bug-report-link.json` with the TypeScript copy (16 user agents, and 17 version strings plus "none" against each, compared as whole URLs). The link still carries only the app version and the system name, and a version that looks like a path or a sentence is left out; the fixture includes both. The query is encoded by a small function that follows the browser's form encoding (a plus in a version becomes `%2B`), so no new dependency is added. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: Analysis number formats and scales in Rust

The number formats and scales behind the Analysis panel (`src/app/analysis.ts`: `fmtDb`, `fmtSample`, `fmtHz`, `fmtAt`, `logX`, `dbY`, `histogramBars`, `binDb`, `FREQ_TICKS` and `humCutFix`) now have a Rust copy in `src-tauri/src/analysis.rs`, tested against `shared-fixtures/analysis.json` with the TypeScript copy (levels around the silence floor and at rounding ties, sample values, axis labels, times past a minute and an hour, the log axis for four ranges, the histogram scale and eight hum findings).

To match JavaScript's `toFixed` and number printing, `js_compat.rs` now has `js_to_fixed(x, digits)` (the old one-decimal function is a thin wrapper) and `js_number_to_string`. The first handles exact ties by rounding up in size, as JavaScript does and Rust's own formatting does not. The second covers the ranges the interface uses and not the exponent forms for numbers below 1e-6 or from 1e21.

Left in TypeScript on purpose: `findings`, the finding texts. They write counts with `toLocaleString()`, which groups digits by the machine's language, so a Rust copy would either change what some people see or need a locale table. That is a decision for the move of the interface itself, not for a port that promises no change. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: Loudness Match arithmetic in Rust

The arithmetic behind Loudness Match (`src/app/loudness-match.ts`: `changeFor`, `matchRow`, `levelsOf`, `levelRow`, `truePeakRow` and the constants) now has a Rust copy in `src-tauri/src/loudness_match.rs`, tested against `shared-fixtures/loudness-match.json` with the TypeScript copy (about 450 gain changes at rounding ties and tolerances, and rows for loudness, peak, RMS and true peak against nine readings including silence, NaN and the infinities, with the peak warning checked in each). NaN and the infinities are written as text in the fixture, since JSON cannot hold them, and both sides decode them the same way.

Left in TypeScript on purpose: `matchChanges` and `matchItems`, which read the session and build the clip gain edit. They move with the session, not before it. No behavior change; the interface still uses the TypeScript copy.

## 2026-11-21: QuickPass lists only tracks with audio

The Tracks menu offered every track, including empty ones. It now lists tracks that hold at least one clip, and the button only appears when two or more do. The count text uses the same set. Scan behavior is unchanged (empty tracks never had clips to scan).

## 2026-11-21: Batch Convert one-job starter chains

A user asked for a quick list of single-job batch presets (de-ess, reduce noise, fades, peak level, hum, pitch, vocal removal, DC offset, telephone). Reframed as a function: the Chain picker in Batch Convert should offer one pick per common single job. Added 16 starter chains built from presets and steps we already had, plus a De-Ess Voice preset. A test checks that every preset a starter names exists. Not tested by ear.

## 2026-11-21: Track names in Rust

`src/app/track-names.ts` (a track name from a file name, and "Track N" or "Guest N" names for new tracks) now has a Rust copy in `src-tauri/src/track_names.rs`. White space follows JavaScript's rules, and the leading recorder number backs off the way the regular expression did. Both copies read `shared-fixtures/track-names.json`. The TypeScript copy stays in use until the interface moves to Rust.

## 2026-11-21: Ideas from a competitor's screenshots (clean-room reframe)

The project lead shared screenshots of another editor's settings and stem-separation pages. Per the clean-room rule we take only functions, written in our own words, and nothing of the layout, look or names:
- Stem separation (after 1.0, AI): pick a model by purpose (vocals, instruments, denoise), show size and a quality figure before download, run on the graphics card with a processor fallback, an overlap quality setting.
- Settings ideas to check against ours: a one-line reason under each setting, a Reset This Page button, a log file for audio device problems with a Copy Path button, a note when a device is unplugged and the system default plays instead, session media copy policy (copy in, ask, leave) with a collect-all command, a backups count per session, linked crossfades, mouse wheel zoom centered on the pointer or the playhead.
Each will get its own backlog line and be designed fresh before building.

## 2026-11-21: Speaker Balance arithmetic in Rust

The numbers behind Multitrack > Speaker Balance (`balance` and `describeBalance` in `src/app/speaker-balance.ts`) now have a Rust copy in `src-tauri/src/speaker_balance.rs`, built on the Loudness Match rows. Both read `shared-fixtures/speaker-balance.json`. Left in TypeScript on purpose: which tracks count as voices and the clip gain changes, since they read the session. The TypeScript copy stays in use until the interface moves to Rust.

## 2026-11-21: File tag helpers in Rust

The helpers behind the File Tags dialog and the Metadata panel (`cleanTags`, `saveTags` and the list of formats that take tags in `src/app/tags.ts`) now have a Rust copy in `src-tauri/src/tags.rs`. Trimming follows JavaScript's white space rules, which moved to `js_compat.rs` so track names and tags share it. Both copies read `shared-fixtures/tags.json`. The TypeScript copy stays in use until the interface moves to Rust.

## 2026-11-21: Type to jump in Rust

The type-to-jump rules for lists and menus (`src/app/typeahead.ts`) have a Rust copy in `src-tauri/src/typeahead.rs`. The clock is passed in, as the TypeScript allows. Key lengths count UTF-16 units and lowercasing follows JavaScript. Both copies read `shared-fixtures/typeahead.json`. The TypeScript copy stays in use until the interface moves to Rust.

## 2026-11-21: Reduce Bleed notice and mixdown size in Rust

The clip filter and the notice text for Multitrack > Reduce Bleed (`bleedWork`, `bleedSummary` in `src/app/bleed.ts`) and the mixdown size arithmetic (`mixdownBytes` in `src/app/session-properties.ts`) have a Rust copy in `src-tauri/src/bleed_notice.rs`. Both copies read `shared-fixtures/bleed-notice.json`. The edit builders in those files read the session document and stay in TypeScript. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-21: Editing rules in Rust (Follow Playhead, selection edges, silence span)

The Follow Playhead rules (`followEffect`, `maxScroll`), the grab rule for a time selection's border (`edgeAt`, `anchorFor`) and the volume dip for Silence Time Selection (`silenceSpan`, with `levelAt`) have a Rust copy in `src-tauri/src/editor_rules.rs`. All read `shared-fixtures/editor-rules.json`. The functions that read the session document (`silenceChanges`) stay in TypeScript. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-21: Clip level handle and Time Info view rules in Rust

The arithmetic for the clip level handle (`gainBox`, `dragGain`, `gainText` in `src/panels/editor/clip-gain.ts`) and for Time Info's View row (`viewRange`, `viewFor`, `editSelection` in `src/panels/time-info/time-info.ts`) have a Rust copy in `src-tauri/src/clip_gain.rs`. The canvas drawing and the typed-time parser (which already has its own Rust copy in `time_input.rs`) are not part of it. Both copies read `shared-fixtures/clip-gain.json`. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Playlist and review marks rules in Rust

The Playlist rules (`src/panels/playlist/playlist.ts`: items, what is available, add, remove, move, next start and export file names) and the review marks rules (`src/panels/review/review.ts`: which marker is a Cut this, Retake or Great bit, filtering, counts and stepping) have a Rust copy in `src-tauri/src/playlist.rs` and `review.rs`. The Rust functions take the markers and the saved id list, not the whole session. Both copies read `shared-fixtures/playlist-review.json`. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Phase Align notice and response graph maths in Rust

The notice line and the start rule for Clip > Phase Align (`describeAlign` and the start in `alignOps`, `src/panels/editor/align.ts`) and the response graph maths (`xOf`, `freqAt`, `yOf`, `dbAt`, `range`, `src/panels/voice-chain/graph.ts`) have a Rust copy in `src-tauri/src/align.rs` and `graph.rs`. Both copies read `shared-fixtures/align-graph.json`. Finding the clip pair, building the edit and the curve handles read the session or effect info and stay in TypeScript. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Track visibility rules in Rust

The pure parts of `src/panels/editor/visibility.ts` (which tracks change when only some should show, hidden track names, matching a track to a saved preset, saving and reading presets, the clip overlap test) have a Rust copy in `src-tauri/src/visibility.rs`. Both copies read `shared-fixtures/visibility.json`. Names are matched lower-cased and trimmed; the fixture uses plain and accented letters, and exotic case rules (such as the Turkish dotted capital I) are not matched. The TypeScript copy stays in use until the interface moves to Rust.

## 2026-11-22: Envelope, silence dip, stretch input and session tab rules in Rust (first batch)

The pure parts of `envelope.ts` (level maths, snapping, value text, point add, move and slice, chip label and box), `silence-span.ts` (the Silence Time Selection dip), `stretch.ts` (percent text and the time-entry reader) and `session-tabs.ts` have a Rust copy in `src-tauri/src/envelope.rs`. All read `shared-fixtures/envelope-batch.json`. From now on related ports go in one PR and one release, so there are fewer builds to hand-test. Functions that read the session or the effect catalog stay in TypeScript, and the TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Timeline view rules in Rust (second batch)

The pure parts of `src/panels/editor/timeline.ts` (pixel and sample conversion, edge scrolling, zoom limits and zoom around a point, fit, the ruler ticks, time and timecode text, peak level picking and ranges, the overview strip and its edge drag, default track colors and track heights) have a Rust copy in `src-tauri/src/timeline.rs`. Both read `shared-fixtures/timeline.json`. Timecode is tested with whole frame rates (24, 25, 30), the only ones the setting offers. Bars and beats, the display format switch (it reads settings) and the tempo grid stay in TypeScript. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Check Loudness and recording rules in Rust (third batch)

The pure parts of `src/app/loudness.ts` (the broadcast regions, the region a time zone suggests, the target list, the pass or fail verdict with its advice, and the export prediction) and all of `src/app/recording.ts` (reading saved options, the punch-in plan, when a punch-in stops, and where a finished take lands) have a Rust copy in `src-tauri/src/loudness_check.rs` and `recording.rs`. Both read `shared-fixtures/loudness-recording.json`; silent mixes appear in it as the text "-Infinity". Reading the computer's time zone and the custom target held in settings stay in TypeScript. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Output format rules in Rust (fourth batch)

The pure parts of `src/app/output-format.ts` (which bit depths a format offers, the format a file name suggests, reading saved settings back, the lines that say what a file will be, the size estimate and the per-format memory) have a Rust copy in `src-tauri/src/output_format.rs`. Both read `shared-fixtures/output-format.json`. Menu labels, help text, the sample-type presets and the dither patch helpers stay in TypeScript. The TypeScript copy stays in use until the interface moves to Rust.

## 2026-11-22: Pitch edit choices, welcome plan and bug report text in Rust (fifth batch)

The pure parts of `src/app/pitch-edit.ts` (reading saved choices back, the edit they make, the no-change test and the report sentence), `welcomePlan` in `src/app/welcome.ts` (what to show on a fresh install or after an upgrade) and `src/app/bug-info.ts` (scrubbing user names from paths, keeping the last 20 errors and building the copyable text) have a Rust copy in `src-tauri/src/pitch_edit.rs`, `welcome.rs` and `bug_info.rs`. All read `shared-fixtures/app-rules.json`. The scrub is written by hand, with no regex crate, to match the case-blind Windows form and the Linux and macOS forms exactly. The welcome page text, the error capture hooks and the clock stay in TypeScript. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Marker, chapter, Voice Chain math, clip property and Files format rules in Rust (sixth batch)

The pure parts of `src/panels/markers/markers.ts` and `chapters.ts` (kinds and colors, new marker names, picking and searching, range length, kind change, playlist toggle, the chapter lists and the three chapter file formats with their warnings, embedded and cue-point lists, link check and title tips) have a Rust copy in `src-tauri/src/markers.rs`, tested against `shared-fixtures/markers.json`. Markers there use a small `Mark` type with plain text ids, filled from the session's `Marker` with `From`, so the rules do not depend on how the session names ids.

The EQ graph width handles, the phase curve (points, spline, add and remove) and the band split edges (`eq-graph.ts`, `phase-curve.ts`, `band-split.ts`) are in `voice_chain_math.rs`; the channel mix (`channel-mix.ts`) and the Music Fit plan text (`musicfit.ts`) are in `clip_props.rs`; the Files panel's duration, rate, channel and size text (`files/format.ts`) is in `file_format.rs`. All read `shared-fixtures/panel-rules.json`. `js_compat.rs` gains `js_string_to_number` (JavaScript's `Number(text)`), used by the band edge reader. Rates are tested as whole numbers (the browser's number grouping is only copied for those, plus up to three decimals). Functions that read the session, the effect catalog or settings, and sorting and searching of Files items, stay in TypeScript. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Match EQ and Publish Package in Rust (seventh batch)

`src/app/match-eq.ts` (the cookbook filter response, the log-axis resampling and smoothing, the greedy least-squares fit of two shelves and three bands, the built-in neutral speech target and Voice AutoEQ) has a Rust copy in `src-tauri/src/match_eq.rs`, tested against `shared-fixtures/match-eq.json`. Fit values are compared to a relative 1e-6, because sine, power and log come out a hair different between the two languages. One difference on purpose: a reference spectrum with no points returns no fit in Rust, where the TypeScript would produce NaN values.

`src/app/publish.ts` (episode checks, every file of the Publish Package, the WebVTT chapter file) has a Rust copy in `src-tauri/src/publish.rs`, tested against `shared-fixtures/publish.json` and the markers in `markers.json`. The episode and soundbite files are written by a small ordered JSON printer that matches `JSON.stringify(value, null, 2)`. `slugOf` stays in TypeScript: it strips accents with Unicode normalization, and a Rust version would need a new dependency, which needs a licence check first. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Automation lane rules in Rust (eighth batch)

The pure parts of `src/panels/editor/automation.ts` (lane height, the volume, pan and 3D Space value ranges, target keys, mapping between a lane's pixels and its values on linear and log scales, snapping to 0 dB and center, the value text for every kind of lane, the value at a position, adding, moving and group-moving points) and `thin` in `src/app/auto-record.ts` (dropping recorded points that sit close to the line between their neighbors) have a Rust copy in `src-tauri/src/automation.rs`, tested against `shared-fixtures/automation.json`. Points reuse the type from `envelope.rs`. What stays in TypeScript: the functions that read an owner's effect chain and the effect catalog (choices, names, orphan check, rest value, next target), lane creation with a random id, and the recording state machine in `auto-record.ts`. The TypeScript copies stay in use until the interface moves to Rust.

## 2026-11-22: Library view and Files list rules in Rust (ninth batch)

The pure parts of `src/panels/libraries/arrange.ts` (reading a saved view back, grouping items into bins, types or one list, filtering by kind, sorting by name or date, the draw order for range selection, which sections start folded, opening and folding a section) and of `src/panels/files/format.ts` (sorting the Files list by name, status, duration, rate or channels, and the search box match) have a Rust copy in `src-tauri/src/library_view.rs`, tested against `shared-fixtures/library-view.json`.

Sorting by name is the one place the copy is not exact. The interface uses the browser's locale collation; `natural_cmp` copies it only for names made of letters, digits and spaces (numbers by value, capitals ignored, a space before a digit before a letter), and the fixture stays inside that range, where the two agree. Names with punctuation or accents can sort differently in Rust. When the interface moves to Rust, this needs a real collation library, which needs its licence checked first. The TypeScript copies stay in use until then.

## 2026-11-22: Take recorder, favorites, effect controls and curve presets in Rust (tenth batch)

Four more pure pieces have a Rust copy, each tested against a shared fixture that Vitest also reads:

- `src-tauri/src/auto_record.rs`: the take recorder behind Write, Latch and Touch automation (arm, grab, set, release, finish, the merge with the old lane, the glide, the lane tolerance). `shared-fixtures/auto-record.json` holds six hand-written takes and 40 seeded random ones. Lanes keep the order they were armed in, as the TypeScript map does.
- `src-tauri/src/effect_ui.rs`: effect favorites (cleaning a saved list, toggling, the starter set), the effect window's control columns, typed values like "1.5k" or "-6 dB", and keeping a value to a control's step and range. List lengths count UTF-16 units, as the TypeScript does.
- `src-tauri/src/curve_presets.rs`: turning a segment table into Dynamics Curve points, and the built-in curve presets. The fixture holds every preset's final settings, so a changed table in either language fails a test.

The state that sits around the take recorder (`AutoTake` in `src/app/auto-take.ts`) reads the session and talks to the engine, so it stays in TypeScript until the interface moves. The TypeScript copies stay in use.

## 2026-11-22: Official source statement in TRADEMARKS.md

Steve asked for a way for people to tell the official program from forks that keep the name. The rename rule for forks and the launcher terms were already in `TRADEMARKS.md` (2026-11-19). Added: a short "The official version" section (the GitHub releases page of this repository, with `SHA256SUMS.txt`, and updates signed with our key), and a line saying a fork that is only a copy, backup or pull request staging area on GitHub may keep the default repository name, because the rule bites on releasing or distributing a changed build. The README Download section now points to it. No new legal claims are made: no registration is stated, and the wording is plain. A lawyer should read it before it is relied on in a dispute.

## 2026-11-22: Effect presets, tag sets, soundboard pads and library bins in Rust (eleventh batch)

More pure rules have a Rust copy, each tested against a shared fixture that Vitest also reads:

- `src-tauri/src/effect_presets.rs`: making a preset from a slot, keeping the bank of saved presets in order, applying a preset to one slot, and reading a bank back from preferences (`shared-fixtures/effect-presets.json`). The built-in preset tables stay in TypeScript, since they are data and the effect catalog owns the ranges.
- `src-tauri/src/metadata_rules.rs`: saved tag sets, the year and track checks, the file list filter, adding paths without repeats (`shared-fixtures/panel-lists.json`).
- `src-tauri/src/pads_bins.rs`: soundboard pads (labels, reading saved pads back, putting a file on a pad) and the library bin helpers (starter bins, badge letters, default color).
- `js_compat::js_slice_units`: JavaScript's `slice(0, n)` on UTF-16 units, without cutting a character in two.

Two name orders are involved and they differ, as in the TypeScript. Preset banks sort with numbers by value (`natural_cmp`, "Take 2" before "Take 10"). Tag sets sort with the browser's default order (`locale_cmp`, "Show 10" before "Show 2"). Both match the browser only for names made of letters, digits and spaces; names with punctuation or accents can sort differently in Rust, and a collation library (licence checked first) is needed when the interface moves. The TypeScript copies stay in use.

## 2026-11-22: Batch Convert naming, list and saved-chain rules in Rust (twelfth batch)

`src-tauri/src/batch_rules.rs` is the Rust copy of the pure parts of `src/panels/batch/batch.ts` and `batch-chain.ts`, tested against `shared-fixtures/batch-rules.json` (read by Vitest too): level settings and the work they stand for, reading saved Batch settings back (including the older layouts with only a template, or before and after boxes), the name tokens {name}, {number}, {date} and {format}, where each file converts to, the checks for two rows writing one file or a row replacing its source, adding files without repeats, and saved chains (reading, saving, removing, applying, describing) with the built-in starter chains. The list store itself (`batchRows`) stays in TypeScript.

The name tokens copy how JavaScript's `replace` treats a text replacement, so a file called `a$&b` fills the same way in both languages. The fixture includes such names. The date in a token comes in as year, month and day, so the Rust side needs no clock or time zone. The TypeScript copies stay in use.

## 2026-11-22: Retry the macOS disk image step in release builds

The 0.61.0 Release run lost its Apple silicon build when the disk image tool (`bundle_dmg.sh`) failed about 16 seconds after the app itself had built and signed. The Intel build, which runs the same step, passed in the same run, and 0.60.0 built both, so this looks like a one-off failure on the hosted runner and not a problem in the app. The cause is not proven from the log, which only says the script failed.

Both macOS jobs now run `scripts/build-mac.sh`, which unmounts any leftover images, removes half-written ones and tries the build up to three times. The Rust code is already built by the second try, so a retry costs seconds. If all three fail, the job still fails and the draft still ships without that build, as before. This cannot be tested outside a Release run, so the next release shows whether it helped.

## 2026-11-22: Help link to GitHub Discussions

Help gets one more item, "Ask a Question or Share an Idea...", under the GitHub link. It opens the repository's Discussions page in the browser. The project lead's reason: it keeps questions and ideas on the official repository, which builds the project's own standing, and leaves Issues for bugs. No new host is allowed (github.com was already on the list), so the privacy guard is unchanged. The Discord item stays as it is until a permanent invite to a dedicated AAE channel exists.

## 2026-11-22: Key chords, library list, tempo map and MIDI edits in Rust (thirteenth batch)

Four more pure modules have a Rust copy, each tested against `shared-fixtures/keys-tempo-midi.json` (read by Vitest too): `chord.rs` (`src/keymap/chord.ts`: reading a typed chord and building one from a key press, including the Windows AltGr case), `library_list.rs` (`src/stores/library-list.ts`: reading, cleaning and writing the list of libraries that moves between computers), `tempo_map.rs` (`src/stores/tempo.ts`: the tempo and time signature map, beats and seconds, bar lines, and the add, move, edit and remove steps) and `midi_edit.rs` (`src/panels/editor/midi.ts`: beats and samples, snapping, note names, and every clip and note edit; the two helpers that read a whole session stay in TypeScript). The TypeScript copies stay in use.

One bug fix found while porting: the chord reader looked names up in a plain object, so the key names "constructor" and "__proto__" were read as real keys and a typed chord like "Ctrl+constructor" came out as the text of a function. Names are now looked up as the object's own keys only, and both sides return nothing for them. The fixture pins it.

The library list file keeps its key order (format, version, libraries) on the Rust side by writing a struct, not a JSON value, since a JSON value sorts its keys.

## 2026-11-22: Play Selected Area where the selection is

Issue #218 said the Spectrum view could not play only the selection. It can: Effects > Spectrum > Play Selected Area has been there since 0.34.0 (our first comment on the issue wrongly said it was not built, and a correction was posted). The real fault was that the command was only in a menu. It is now also a Play button on the bar over the selection and the first item in the Spectrum view's right-click menu. No new shortcut. The backlog idea of looping the selected area is not built.

## 2026-11-22: Source Channels and channel switches in Rust (fourteenth batch)

`channel_rules.rs` is the Rust copy of two pure modules, checked against `shared-fixtures/channel-rules.json` (Vitest reads it too): `src/panels/properties/channel-mix.ts` (channel names for any channel count, the standard fold-down, filling out a clip's own mix, the quick settings and finding which one a mix matches) and the pure part of `src/panels/editor/wave-channels.ts` (switching Waveform editor channels on and off, solo, which channels an edit or paste reaches, and the label for an edit). The TypeScript copies stay in use. The playback copy of the names and fold-down in `dsp/channels.rs` is unchanged; the fixture pins that both agree on names.

Not ported yet, and why: `takes.ts`, `rows.ts`, `dead-space.ts` and `split-channels.ts` read whole sessions through `clip-edit.ts`, so they wait for that module. `soundtypes.ts` waits for the Voice Chain presets in `chain.ts`.

## 2026-11-22: Clip number rules in Rust (fifteenth batch)

`clip_math.rs` has the Rust copy of the number rules under clip editing, checked against `shared-fixtures/clip-math.json` (Vitest reads it too): a clip's length and end on the timeline (with stretch limits, loops and files at another sample rate), the shortest clip and top layer constants, MIDI clip spans through the tempo map, nearest-target and marker snapping, the fade shape list and which fades a shape change reaches. These come from `clip-edit.ts` and `session.ts`; the TypeScript copies stay in use. The rest of `clip-edit.ts` (moves, trims, splits, ripple, paste, crossfades) works on whole sessions and builds edit steps, so it waits for a Rust session edit layer and is not started.

## 2026-11-22: Reference sources and backlog additions

The project lead asked for the useful ideas from a short review of four open-source tools to go into the plan. Transit (MIT or Apache-2.0) joins SoundCraft and Kdenlive as a source we may study and rewrite from, for interchange, plug-in hosting and take recording. Gtk Wave Cleaner (GPL-2.0 only) is for ideas only, never ported, because it cannot be combined with a GPLv3 program. AudiForm 2's releases moved to a new owner name; the ideas-only rule is unchanged and CLAUDE.md names both addresses. Eight backlog items were added in `docs/backlog.md`, each described by what it does.

## 2026-11-22: User Guide reader and session document rules in Rust (sixteenth batch)

Two modules have a Rust copy, checked against `shared-fixtures/guide-media.json` (Vitest reads it too). `guide.rs` reads the User Guide's Markdown into sections (headings, paragraphs, lists, pictures, bold and code runs, wrapped lines) and searches them, from `src/app/guide/guide.ts`; the fixture includes the first part of the real guide and odd cases such as unclosed bold, empty picture names and Windows line ends. `session_rules.rs` holds the rules that read or change a session document as JSON: which files to copy into a session's folder and how the session then points at the copies (`session-media.ts`), the Session Properties choices and edit (`session-properties.ts`), the edit that swaps clips for bleed-cleaned copies (`replaceOps` in `bleed.ts`), and the built-in host profile list. The TypeScript copies stay in use. The bleed notice and mixdown size were already in `bleed_notice.rs`. Host profile chains (`profileChain`) wait for the Voice Chain presets in `chain.ts`.

## 2026-11-22: Mix routing, Duck Music Under Voice and Sync Tracks rules in Rust (seventeenth batch)

`mix_routing.rs` has a Rust copy of three rule sets that read or change a session document as JSON, checked against `shared-fixtures/routing-duck-sync.json` (Vitest reads it too; 14 random sessions plus edge cases, including loops, ghost buses and locked clips). Routing (`panels/mixer/routing.ts`): which buses a track or bus may send to without making a loop, sidechain key choices, output names, send add, edit and remove, and the bus solo and mute edit. Duck (`duck.ts`): the Dynamics settings for each depth, voice and music track detection, the plan for which tracks get ducked, and adding or removing the duck slot with deterministic ids. Sync (`sync-tracks.ts`): the move for a synced track (before start, blocked, locked), the sync result wording and the trust label. The TypeScript copies stay in use.

## 2026-11-22: Update notice is now a card with highlights

The centre-of-window update notice was one plain line, easy to miss. It is now a card with an accent stripe, the new and current version, the first four changes from the release notes (`highlights` in `src/app/update.ts`), and Later, All changes and Install and Restart buttons. It stays non-modal, never shows during playback or recording, and still never installs without a click unless the off-by-default option is on. Builds that cannot self-update get a Download button instead. Ideas only from a public release page of another project (an in-app window that shows the notes); no code or layout taken.

## 2026-11-22: Offer to show the file when an export finishes

The finished notice for a mixdown, stem export or playlist export now has a button that shows the file in the system file manager (Show in Explorer, Reveal in Finder, Show in File Manager), using the existing `media_reveal` command. It is the backlog item 2 from the reference review, described by what it does. A setting in Settings > Effects ("Offer to show the file when an export finishes", on by default) turns it off. Stems and playlist exports show the last file written. The notice stays up eight seconds longer when the button is there. Backlog items 9 (check the Linux look) and 10 (known limitations list) were added.

## 2026-11-22: Playhead keys, update notice rules and insert wording in Rust (eighteenth batch)

Three small modules have a Rust copy, checked against `shared-fixtures/playhead-update.json` (Vitest reads it too). `playhead_keys.rs`: where the arrow keys send the playhead (step, page, In and Out) and how the selection edges nudge, from `playhead-keys.ts`; typed jumps reuse `time_input::parse_time`, and the bars format stays in TypeScript because it needs the tempo. `update_notes.rs`: when the optional update check is due, release notes as plain text and the first changes for the update card, from `update.ts`. There is no regular expression crate in the project and none was added, so the five Markdown patterns are written by hand to match what the JavaScript ones do: which characters count as white space (including across line ends), which characters start a line, and lengths counted in UTF-16 units. The fixture holds 160 random Markdown strings built from tricky fragments (CRLF, lone CR, U+2028, stars and backticks that do not pair, seven hashes). `session_rules.rs` gained `mix_name` and `insert_notice` from `insert-session.ts`. The TypeScript copies stay in use. `loudness.ts` was already ported (`loudness_check.rs`).

2026-11-22, port batch 20: Voice Chain slot rules and presets in Rust. `voice_chain.rs` holds the slot logic from `panels/voice-chain/chain.ts`: adding, moving, pinning and bumping slots (16 numbered slots, with and without pinned positions), setting parameters, the clamp, the log and linear sliders, the parameter text, and applying, sanitizing and saving presets. Chains are handled as JSON values, so the core keeps whatever fields a session file carries. The built-in presets are not typed out a second time: they live in `src-tauri/data/voice-presets.json`, which Rust reads with `include_str!`, and a permanent Vitest test (`presets-data.test.ts`) fails if that file stops matching the list in `chain.ts`. The shared fixture (`voice-chain.json`, 280 KB) caught one real difference: a fractional slot number (2.6) is kept as the slot position in JavaScript while only its whole part picks the place in the list, and NaN stays NaN; Rust now does the same. `Math.min` and `Math.max` return NaN for NaN where Rust's do not, so the 0 to 1 clamp uses `clamp`. The menu grouping of plug-ins was left in TypeScript because it sorts with a locale-aware compare. The TypeScript copies stay in use. `mix_routing::truthy` became crate-visible.

## 2026-11-22: Band split, Phase Curve editor and Fit Music rules in Rust (nineteenth batch)

Three modules have a Rust copy, checked against `shared-fixtures/band-phase-fit.json` (Vitest reads it too). `band_split.rs` (from `band-split.ts`): reading typed frequencies, the checks on them, the Precision Filter slots for each band, and the edit that puts each band on a new track and mutes the original; session edits are JSON and ids come from a counter in the tests so the two sides agree. `phase_curve_ui.rs` (from `phase-curve.ts`): the points in use, the curve the graph draws (straight or smooth), adding and removing a point, and which control groups show; the sound itself stays in `dsp/effects/phase_curve.rs`. `music_fit.rs` (from `musicfit.ts`): the edit that replaces a clip with the fitted pieces and the two description lines in the dialog. The fixture found one real difference: JavaScript lets a NaN edge pass the range check (both comparisons are false), so the Rust check is written as two comparisons, not a range, with a note. The TypeScript copies stay in use. `silence-span.ts` was already ported (`silence_span` in `envelope.rs`).

2026-11-22, port batch 21: host profiles and Sound Types in Rust. `host_profiles.rs` builds the chain a host profile puts on a track (the Podcast Voice or Remote Guest Cleanup chain with the gate last and the phone-band low-pass for guests) and the edit that applies or clears it, from `app/host-profiles.ts`. `sound_types.rs` makes the plain effects a Sound Type, its ticked jobs and an Amount produce, reads a setup back from the tagged slots (the tag pattern is hand-matched, no regex crate), says when the effects were changed away from it, and places or removes them, from `panels/audio-fx/soundtypes.ts`. The type list is data in `src-tauri/data/sound-types.json`, kept equal to the TypeScript list by `types-data.test.ts`. One shared fixture (108 KB, `sound-host.json`) covers both modules in Rust and Vitest, and all of it matched on the first run. The TypeScript copies stay in use.

2026-11-22, port batch 22: preset packs and Batch Convert recipes in Rust. `preset_pack.rs` writes and reads a preset pack, makes names unique (" (2)", " (3)", cut to 60 characters) and merges a pack into the saved Voice Chains and single-effect presets without replacing anything, from `preset-pack.ts`. `batch_recipes.rs` builds the one-effect Batch Convert recipes from the built-in single-effect presets, from `batch-recipes.ts`. Those presets are data in `src-tauri/data/effect-presets.json`, kept equal to the TypeScript list by `effect-presets-data.test.ts`. The fixture (128 KB, `pack-recipes.json`) caught one difference: a chain with `0` and the same chain with `0.0` are the same to JavaScript but different to a JSON value compare, so the merge compares numbers by value. Two known small differences remain: objects compare with their keys in any order (the TypeScript compares the written text), and sorting uses `natural_cmp`, as in the saved-preset port, not the browser's locale compare. The TypeScript copies stay in use.

2026-11-22, port batch 23: Waveform file rows and the 3D Space room maths in Rust. `wave_rows.rs` lists the audio files open in the Waveform editor for the Files panel (the one in front, then the ones set aside, none shown twice), from `panels/files/wave-rows.ts`. `space_ui.rs` holds each layout's speakers and channel names, the tidy-up of a source's spot, the room view's pixel and room-unit sums, the two sides of a stereo source, angle wrapping, and snapping to a speaker, the quarter-room grid or 15 degree steps, from `panels/space/space.ts`. The fixture (25 KB, `wave-space.json`) matched on the first run. NaN cannot be written in JSON, so the fixture holds none; the Rust copies keep JavaScript's NaN behavior in the clamps anyway. The TypeScript copies stay in use.

2026-11-23, port batch 24: QuickPass scanning rules in Rust. `quickpass_scan.rs` holds the scanning half of `panels/quickpass/quickpass.ts`: the saved settings and their clean-up, the silent, short-noise, sound and clipping runs, the findings for measured clips and for the core's click and clipping spots (ids, timeline order), the starting levels suggested from a clip, and the Scan button label. The scan types, defaults and 8 built-in presets are data in `src-tauri/data/quickpass.json`, kept equal to the TypeScript lists by `quickpass-data.test.ts`. The fixture (40 KB, `quickpass-scan.json`) runs every setting set, including each built-in preset, over four generated clips on two tracks, and matched on the first run. Runs are counted in windows kept as numbers so a huge window count compares as in JavaScript. When two findings start at the same sample the track tie-break uses `natural_cmp`, not the browser's locale compare. The edit-building half (removing, splitting, turning down, markers) stays in TypeScript until the clip-edit layer is ported, which also gates `chain-actions.ts`.

## 2026-11-23: Rust port, batch 25 (clip editing, first part)

`src-tauri/src/clip_edit.rs` ports the first half of `clip-edit.ts` on JSON sessions: envelope ids, cutting a clip left or right, trim, fades, split, loop on and off, pieces, isolating a range, clips under a point, and trim to playhead or range. The default fade shape is passed in as a parameter instead of read from Settings. New ids come from a callback. The fixture (120 KB, `clip-edit.json`) runs seven clips (looped, stretched, locked, enveloped, with and without media rates) through every function with edge cases, and matched on the first run. Moving, ripple delete, gaps, copy and paste, crossfades, groups and the rest stay in TypeScript for the next batch.

## 2026-11-23: Rust port, batch 26 (clip editing, moving and ripple)

Adds moving clips (with snapping and track rows), ripple delete of a range or of clips, gap lookup and gap closing with sync lock to `clip_edit.rs`. The fixture (35 KB, `clip-edit-2.json`) covers five tracks (synced, unsynced, MIDI and locked clips) with ranges, tracks and `only` sets, and matched on the first run. Copy and paste, crossfades, groups, insert time and clear range follow in the next batch.

## 2026-11-23: Rust port, batch 27 (clip editing, the rest)

Finishes `clip_edit.rs`: copy and paste (files brought along, matched by path), track previews for a drag, stacking layers, automatic crossfades, fade shape changes, group expansion, insert time, clear range and copy-moved. Settings values the TypeScript read directly are now parameters: the default fade shape for crossfades, and whether groups are suspended. The fixture (170 KB, `clip-edit-3.json`) checks all of it, including a session whose old crossfades must be taken away, and matched on the first run. Path matching lower-cases with Rust rules, which can differ from the browser for a few rare letters; the fixture keeps to plain ones. With this done, QuickPass edits, takes, dead space and chain actions can be ported next.

## 2026-11-23: Rust port, batch 28 (takes and editor rows)

Adds `takes.rs` (take sets, next take number, make takes, comping a range, flatten, delete take, silent gaps) and `rows.rs` (editor rows with buses placed among tracks, and the edits that move a row). Comping reuses `clip_edit::isolate`. Ties between clips that start together order by id with the natural compare, close to the browser compare for plain ids. The fixture (185 KB, `takes-rows.json`) has two take sets with off takes, locked and overlapping clips, 19 comping cases, and 804 row moves over four bus layouts and three listed-track sets. It matched on the first run.

## 2026-11-23: Rust port, batch 29 (QuickPass edits, dead space, split channels)

Adds `quickpass_edit.rs` (apply local edits, remove, split, turn down, markers, finding shifts, cut range), `dead_space.rs` (Close Dead Space) and `split_channels.rs` (Split Channels to Tracks, using the channel rules already in Rust). Both fixtures (`quickpass-edit.json` 103 KB, `dead-split.json` 37 KB) matched on the first run, including locked clips, MIDI-blocked tracks and clips that must stay muted. `chain-actions.ts` stays in TypeScript: it leans on the multitrack, loudness and Voice Chain modules, which need their own ports first. The marker name check (`Silence 12` style) is hand-written, since there is no regex crate.

## 2026-11-23: Rust port, batch 30 (chain actions)

Adds `chain_actions.rs`: the pure parts of `chain-actions.ts` (loudness target step, mic options, Voice Chain preset step, QuickPass clip list, settings and step). The async handlers that talk to the interface stay in TypeScript. The region guess and custom loudness target are parameters in Rust, so the result does not depend on the time zone. The fixture (`chain-actions.json`, 346 KB, over the usual size because of the QuickPass cases) covers silent mixes, unknown effects and locked clips, and matched on the first run.

## 2026-11-23: backlog items 11 and 12, Known limitations scope

Added mono-aware recording and phone video and odd-format import to `docs/backlog.md` as ideas, with OpenTimelineIO import at low priority. The project lead confirmed that the Known limitations list is for anything not on Windows, since only Windows is tested and audited; the intro in `docs/known-limitations.md` now says so. The 0.63.0 notes stay as published.

## 2026-11-23: Rust port, batch 31 (Waveform editor edits)

Adds `wave_edit.rs`: clamp, delete, crop, silence, amplify, fade in and out, copy, paste, mix paste, crossfading joins, replace, stretch and insert for the Waveform editor, with the marker moves that go with them. It builds on the clip editing already in Rust (`isolate`, ripple delete, `with_crossfades`). The fade shape for crossfades is a parameter, not a read of the settings. The length of the file counts audio clips only, since a Waveform editor file has no MIDI. `wave-edit.ts` stays in use. The fixture (`wave-edit.json`, 317 KB) covers three files (one track, two tracks, and a locked one), a stretched clip, a looped clip, a file with no sample rate, and boards copied at another rate. It matched on the first run once the looped clip used the real `{length}` shape.

## 2026-11-23: Voice Chain preset favorites

The star button beside Presets was disabled. It now stars the preset picked last, and starred presets are listed under Favorites at the top of the Presets menu, in the order they were starred. The list is kept in app settings (`voicechain.favoritePresets`), starts empty and holds at most 40 names. A name that no longer exists (a deleted user preset) is skipped in the menu and stays in the list. The star is disabled until a preset has been picked in this session, since the panel does not track which preset a chain came from after edits.

## 2026-11-23: Bounce to New Track, Selected Track and Selected Clips in Time Selection

Both entries were disabled with "Not built yet". They now run through the same bounce path as the other two. Selected Track bounces every clip on the selected track, from its first clip start to its last clip end. Selected Clips in Time Selection bounces the selected clips that touch the time selection, limited to that range. Each is disabled with a reason when its input is missing (no track with clips, or no selected clips inside the range). The menu bar, the Multitrack menu and the lane right-click menu share the same two actions.

## 2026-11-23: Rust port batch 34 (plug-in slot sync and chain drag edits)

`plugin_sync.rs` mirrors the pure parts of `src/app/plugin-sync.ts` (instrument slots, chain slots, plug-in slots, and the edits that bring plug-in events and fetched settings into the session, one `set_effects` per chain and one `set_track` per MIDI instrument) and `src/panels/voice-chain/slot-drag.ts` (owner keys, the chain a target names, the move or copy edit a drop makes, header row targets). It reuses the chain functions already in `voice_chain.rs`. Rust and Vitest read `shared-fixtures/plugin-sync.json` (127 KB). The timer class and the pointer drag stay in TypeScript. The TS copies stay in use.

## 2026-11-23: Rust port batch 33 (video helpers, open rules, screen rules)

Two modules ported with one shared fixture (`shared-fixtures/video-open.json`, 13 KB). `video_view.rs` mirrors `src/app/video.ts`: the Video panel line, reading the frame bytes (16-byte header then RGBA), video time mapping, timecode, when to fetch a new picture, the width to ask for, and error text of any shape. `open_rules.rs` mirrors parts of `session-files.ts`, `filedrop.ts` and `stores/settings.ts`: what File > Open does with each file, the import summaries for .sesx, .rpp and .otio, the session display name, drop scale, wheel zoom anchor and ratios, theme color variables and meter position. Settings reads became parameters. The TypeScript copies stay in use. Rust and Vitest read the same fixture.

## 2026-11-23: Rust port, batch 32 (spectrum view)

Adds `spectrum_view.rs`: the frequency axis, view range, zoom, scale marks, the color table and the rasterizing of Box, Lasso and Brush selections into a mask. It sits beside the axis maths already in `dsp/spectral.rs`. The fixture (`spectrum-view.json`) covers eight views, four Nyquist rates, zoom in and out at three pitches, scale marks at two gaps, and eleven selections (reversed, out of range, one point, empty), each rasterized at the full and a small grid. It matched on the first run.

## 2026-11-23: Rust port batch 37 (stretch edits, Auto Mic Mix)

`stretch_mix.rs` mirrors `src/panels/editor/stretch.ts` (natural length, the change that fits a clip to a length with envelope points and fades following, removing a stretch, percent labels, reading a typed time) and `src/app/multitrack.ts` (mic tracks, duration and talk-time lines, the volume lanes an analysis writes as one batch edit, the result line). Lane ids for new lanes come from a closure the caller passes, so tests can use a fixed sequence. Rust and Vitest read `shared-fixtures/stretch-mix.json` (297 KB), 480 stretch cases across clips with envelopes, pitch, loops, short fades and three media rates. The TS copies stay in use.

## 2026-11-23: Rust port batch 36 (store rules)

`store_rules.rs` mirrors small rules from the stores: library paths (absolute check, join with the folder's own separator, item path), tag parsing and retagging, folder-safe names, file names from either path style, the level meter fall and peak hold (speed is now a parameter, with the same three speeds), meter position on a dB floor, whether a session is blank, and reading saved editor settings against a base. Rust and Vitest read `shared-fixtures/store-rules.json` (47 KB), which steps each meter speed through 86 readings. Case folding uses Rust `to_lowercase`, which can differ from JS for a few non-ASCII letters. The TS copies stay in use.

## 2026-11-23: Rust port batch 35 (settings sanitizer)

`settings_clean.rs` mirrors `sanitizeSettings` in `src/stores/settings.ts` and `cleanBindings` in `src/app/controller/map.ts`: saved settings with defaults for anything missing, out of range or the wrong type, the metronome and phase wheel groups, theme colors, speaker outputs, the media folder name, the meter yellow and red ordering, and controller bindings (damaged ones dropped, a source bound twice keeps the last in the first place). The Rust defaults are checked against `DEFAULT_SETTINGS`. 160 odd inputs share `shared-fixtures/settings-clean.json` (179 KB, each case stores only the differences from defaults). The crate got `recursion_limit = "512"` for the large JSON literal. Text slices count characters, not UTF-16 units, which only differs for characters outside the basic plane. The TS copy stays in use.

## 2026-11-23: Rust port batch 39 (Audio FX looks)

`audio_looks.rs` mirrors `src/panels/audio-fx/audiofx.ts`: the four looks, the plain Voice Chain effects each makes at Light, Medium and Strong, reading looks back from tagged slots, writing looks at the front of a chain (Sound Types slots replaced, other effects kept, nothing written when the chain would overflow), removing them, and the History name. It reuses the effect blocks in `sound_types.rs`, which are now crate-visible. Rust and Vitest read `shared-fixtures/audio-looks.json` (50 KB). The TS copy stays in use.

## 2026-11-23: Rust port batch 40 (panel rules)

`panel_misc.rs` mirrors three small pieces: the Parametric EQ graph nodes and on-switches (`eq-graph.ts`), the edits that delete selected clips, audio and MIDI alike, and the MIDI clip id list (`midi.ts`), and file-safe workspace ids and the smallest size of a panel group (`docking/registry.ts`). The panel and workspace tables themselves are not ported yet, only their sizes. Rust and Vitest read `shared-fixtures/panel-misc.json` (12 KB). The TS copies stay in use.

## 2026-11-23: Rust port batch 38 (controller map and feedback)

`controller_map.rs` mirrors `src/app/controller/map.ts` (source keys, names, matching, position and encoder turn, pan with a dead zone, target names and choices, the eight-strip preset) and `feedback.ts` (fader pitch bend values, pan ring bytes, and the frames a surface should show for a set of bindings and strips). Rust and Vitest read `shared-fixtures/controller-map.json` (52 KB). The controller class and its timers stay in TypeScript. The TS copies stay in use.

## 2026-11-23: Rust port batch 42 (view helpers)

`view_helpers.rs` mirrors `reveal.ts` (scroll to reveal a position), `session-tabs.ts`, `video-lane.ts` (the Video Reference bar and drag) and the pure functions of `wave-channels.ts` (active channels, edit and paste takes, labels). Rust and Vitest read `shared-fixtures/view-helpers.json`. The TS copies stay in use.

## 2026-11-23: Rust port batch 43 (bars and beats ruler)

`bar_ruler.rs` mirrors the bars part of `timeline.ts`: bar.beat.tick text and parsing, ruler ticks and grid lines through tempo and time signature changes, on top of `tempo_map.rs`. Rust and Vitest read `shared-fixtures/bar-ruler.json` (250 KB). The TS copies stay in use.

## 2026-11-23: Rust port batch 44 (list selection, folders, solo rules)

`panel_nav.rs` mirrors `files/selection.ts` (click and arrow selection), `parentFolder` from `drive-manager/paths.ts`, `mixer/solo.ts` (the exclusive solo edit and which tracks are silent) and `planDuration` and `formatSeconds` from `properties/remix.ts`. Rust and Vitest read `shared-fixtures/panel-nav.json`. The TS copies stay in use.

## 2026-11-23: Rust port batch 41 (clip edit helpers)

`edit_ops.rs` mirrors `silence-span.ts` (silence a time range in selected clips), `clip-order.ts` (bring to front, send to back), `align.ts` (the Phase Align pair and edit), `clip-lookup.ts`, and `findMidiClips` and `snapTargets` from `clip-edit.ts`. Rust and Vitest read `shared-fixtures/edit-ops.json` (35 KB). The TS copies stay in use.

## 2026-11-23: Linux CI frees disk first

The Linux job linked 80 separate test binaries in a debug build and the linker died with a bus error on three runs (the runner ran short of disk). The job now removes the .NET, Android, Haskell, CodeQL and Boost folders first, which it never uses. Re-running the failed job also cleared it, so this only removes the cause.

## 2026-11-23: cookie 0.18.3 (RUSTSEC-2026-0594)

A new advisory (private cookie nonces can repeat in processes that fork) failed `cargo audit` on every branch. `cookie` is only reached through Tauri and the app never forks or uses private cookies, but the fix is a lockfile-only patch bump to 0.18.3, so it is taken.

## 2026-11-23: Known limitations: controllers

The Known limitations page still said motor fader feedback was not built. It was built in 0.22.0 (`feedback.ts`, the "Send feedback to the devices" option) and has only ever been checked against the Mackie message layout, never a real surface. The line now says that. Scribble strips and jog wheels are still not built.

## 2026-11-23: Rust port batch 45 (automation lane choices and edits)

`auto_lanes.rs` mirrors the owner and catalog parts of `automation.ts`: which settings a lane can move (including the 3D Space spot), a lane name, range and resting value, orphan lanes, the next free target, adding, replacing and dropping lanes (ids come from a closure), and the automation mode choices. Rust and Vitest read `shared-fixtures/auto-lanes.json` (27 KB). The TS copies stay in use.

## 2026-11-23: AAC and M4A on every system (the project lead chose option 1)

The Linux and macOS release builds now pass `--features pure-aac`, so they write AAC and M4A with the built-in encoder (`filmcraft-aac`, MIT or Apache-2.0, clean-room, no unsafe). Windows keeps its system encoder, so the Windows installers and their patent position are unchanged. Export, Batch Convert and the format pickers no longer grey out M4A and AAC off Windows (`formatAvailable` and `format_available` return true; the fixture's expected values changed). The risk is the one `docs/codecs.md` already named: AAC is covered by patents held by a licensing pool, and a software encoder shipped in the app is not the same position as the operating system's. The project lead decided to ship it anyway; a short legal opinion is still worth getting. The encoder has been checked against FFmpeg's decoder in tests and has not been listened to on Linux or macOS yet, so the limitations page says so.

## 2026-11-23: Rust port batch 46 (key dispatch)

`key_dispatch.rs` mirrors `decide` in `src/keymap/dispatch.ts` (what a key press does: the keymap action, repeat rules, browser keys blocked in release builds, text fields and dialogs) and `ownsArrowKeys` in `owns-arrows.ts`. The checks that read the page (is the target a text field, should a click take focus) stay in the interface; the Rust side takes what they found. Rust and Vitest read `shared-fixtures/key-dispatch.json` (about 210 KB, key and modifier combinations across every context). The TypeScript copies stay in use.

## 2026-11-23: Rust port batch 48 (settings draft and sizes)

`settings_draft.rs` mirrors `cleanDraft` and `sizeText` in `src/app/settings/pages.ts`: the Settings draft checked before it is saved (the app settings through the existing `sanitize_settings`, the editor flags and time format, the recording offset rounded and clamped, the pre-roll clamped, the loudness choice copied) and sizes as short text. Rust and Vitest read `shared-fixtures/settings-draft.json` (145 KB, odd values for every field). The dialog stays in TypeScript. The TypeScript copies stay in use.

## 2026-11-23: Rust port batch 47 (chain run notices)

`chain_run_notes.rs` mirrors `preflight` and `chainSummary` in `src/app/chains.ts`: why a process chain cannot run (problems found in the file, or steps the app has no handler for, each named once) and the one notice after a run. Rust and Vitest read `shared-fixtures/chain-run-notes.json` (24 KB). The command that runs the steps and its undo stay in TypeScript. The TypeScript copies stay in use.

## 2026-11-23: Rust port batch 50 (effect envelopes on a clip)

`envelope_fx.rs` mirrors the effect parts of `src/panels/editor/envelope.ts`: the control behind an effect lane, the settings a clip's chain offers for an envelope (hidden and retiming controls left out), the lane shown (the picked one, else the first enabled), its range with a step that falls back to 0.01, its points, resting value, name and the clip change that sets it. The effect catalog is passed in; clips are plain JSON. Rust and Vitest read `shared-fixtures/envelope-fx.json` (220 KB, clips with missing, disabled, duplicate and unknown effects). The TypeScript copies stay in use.
## 2026-11-23: Theme switch, and one look for dialog title bars

The project lead reported that View > Light Theme only changed the menu item. Cause: the action stored the new theme but never told the window to draw it (`applyAppSettings` set the `data-theme` attribute only when Settings was closed with OK). The action now applies it, and the theme is also re-applied when the computer's setting changes.

- **Three choices.** `theme` is now `dark`, `light` or `system` (older files read the same). View > Theme lists Light Mode, Sync with System and Dark Mode, and the tool strip carries three icons at its right end (sun, monitor, moon) with a hover description each. The icons are plain shapes drawn for this app. Settings > Appearance has the same three. With Sync, the window follows the computer's light or dark setting (read locally, nothing is sent) and changes when it does. The old View > Light Theme item (`view.theme`) is gone.
- **Dialog title bars.** The shared rule in `tokens.css` gave a title bar to a dialog whose first child is the title. Plug-in Manager and Controllers got it (Controllers with the wrong padding, so it sat off its edges); Settings and Keyboard Shortcuts put the title in a header with other controls and got none. The rule now covers a header too, Controllers sets its padding for the bar and uses the same title size. All four show the same bar. Its color is still the `--title-bar` token (off white in the dark theme, dark in the light theme), as decided earlier; if the project lead prefers the darker bar everywhere, it is one token.
- **Light palette.** The existing light values are unchanged. A screenshot of another product's light interface was supplied as a color example; nothing was taken from it (see the clean-room rules). Specific colors the project lead likes can be named and set in the tokens.

## 2026-11-23: Meter range (issue 269)

A recording with a noise floor below -60 dB showed nothing on the level meters. Settings > Playback and Recording has a new Meter range (0 to -24, -48, -60, -72, -96 or -120 dB; -60 stays the default), and right-clicking the Levels meter offers the same choices with the current one ticked. The Levels panel and the Voice Chain meters both follow it, with scale marks that suit each depth, and the yellow and red points are placed on the chosen scale. The setting is `meterRangeDb` in `settings.ts` and `settings_clean.rs`, and the shared settings fixture gained its default and five cases. Faders, automation and loudness ranges are unchanged: this is only how far down the meters look.

## 2026-11-23: Rust port batch 49 (panel placement rules)

`docking.rs` mirrors the helpers in `src/app/docking/registry.ts`: find a panel, pick where a turned-on panel goes given the panels that are open, find a built-in workspace, make a file-safe workspace id that does not clash, and the smallest size of a group of panels. The panel list, the Default layout, the built-in workspaces and the size limits are one data file, `src-tauri/data/docking.json`, written from the TypeScript lists. A Vitest check compares the file to the lists, so a change to either one fails until the file is written again. Rust and Vitest read `shared-fixtures/docking.json` (33 KB). The TypeScript copies stay in use.

## 2026-11-23: Every window header on the one title bar

Effect settings windows (they had a fixed off-white bar), Piano Roll (Edit Notes) and the color popover now use the `--title-bar` tokens like the dialogs. The Piano Roll controls moved into a toolbar row under its bar. The shared header rule now also offsets the bar for dialogs that have padding.

## 2026-11-23: Side panels collapse to their title strip

The divider between the Voice Chain group and Properties would not go all the way down because a tabbed group takes the largest minimum height of its panels (Properties 160, Takes 140, Loudness Match 160). Every side panel now has a 36 px minimum height, like the Voice Chain group already had, so any group can be dragged down to its tab strip. Its body scrolls when short. The Editor, Mixer, Levels, Time Info, Video and 3D Space keep their limits. Reason: the user asked for it.

## 2026-11-23: Conversion target "75% by spring" and how it is counted

Request (project lead): have the app 75% converted to Rust by spring 2027 (March to May).

How it is counted, so progress is a number and not a feeling: Rust share of lines = Rust lines divided by (Rust lines + Svelte lines + TypeScript lines that are not tests). Ported TypeScript counts as remaining until it is deleted. Measured 2026-11-23: Rust 90,054; Svelte 43,975; TypeScript logic 25,116. That is 56.6% today.

What 75% means in lines: about 29,000 more lines moved. The unported TypeScript logic is the small part (about a quarter of 25,000). The rest, roughly 23,000 lines, has to come from the interface, which is about half of the Svelte code. So 75% by spring is a native interface that is already carrying about half of the panels, not a faster pace of logic ports.

What has to be true: the toolkit decision (the Phase 2 spike on the project lead's PC) happens in December or January, not Q1; the first native panels (transport, Time Info, Levels, then the Waveform editor) start in January; and more than one assistant works in parallel (Claude, Copilot, Gemini) on panels that have fixtures. Risks: text input and docking in Rust toolkits, two copies of the logic during the move, and review time from one person.

Not decided: toolkit, hybrid or side by side, and whether 1.0 waits for the full interface. Re-measure at each release and report the number in the release notes.

## 2026-11-23: Tool strip, Light theme contrast, theme switch repaint

- **Tool strip.** The theme switch added in 0.66.0 shared a rule with the tool buttons, and that rule pushed the tools to the right end of the strip. Only the theme switch sits at the right now; the tools are back on the left where 0.65.0 had them.
- **Light theme.** Lanes and track headers are darker, so clips stand out and the page is no longer too bright. In the light theme a clip body has a stronger tint, its waveform and envelope lines are drawn dark, its name is dark text, and a selected clip gets a blue wash with a dark outline (white on dark lanes still). The blue value color and the accent are darker, so blue text reads on gray buttons.
- **Contrast test.** `src/app/contrast.test.ts` reads `tokens.css` and checks text, value and accent colors against every surface in both themes (4.5:1 for text, 3:1 for the accent). A color change that drops a pair under the line fails the test.
- **Theme switch repaint.** The canvases (lanes, overview, ruler, Waveform editor, Spectrum view) now watch a theme counter and redraw in the same frame as the switch, instead of waiting for a delayed resize event.

## 2026-11-23: Rust port batch 51 (shortcut import)

`shortcut_import.rs` mirrors `src/keymap/audition-import.ts`: reading another editor's shortcut export (commands with their keys and modifiers, repeats skipped, unmapped commands and unreadable keys counted) and applying it to the user's changes (imported chords first, our own default chords kept when no imported command wants them, a chord taken from any other action that held it). There is no regex crate here, so the XML reading is a small hand-written scan that follows the same rules as the patterns in the TypeScript. The command map is the same `src/keymap/audition-map.json` the interface reads. Rust and Vitest read `shared-fixtures/shortcut-import.json` (about 190 KB: 203 exports, 161 imports with 238 taken chords). It matched on the first run. The Rust side lists taken chords in sorted order, so the tests compare them sorted. The TypeScript copies stay in use.

## 2026-11-23: Keep unread `.sesx` effects for write-back

Importing a `.sesx` session left out the effects we have no equivalent for and kept nothing, so an export lost them. Voice Chains now carry an optional `foreign` list: name, power, slot number and the effect's own element exactly as read. Nothing plays from it and nothing edits it. The `.sesx` export writes each one back into its slot, next to any plug-ins, and does not count it as left out. The import notice still lists the names and now says the original settings are kept. Chosen over converting at default settings (2026-11-23, project lead picked option B) because the settings are binary and a conversion would only guess. The field is optional and skipped when empty, so the session format stays at version 1 and old files open unchanged; schemas regenerated. Tests: export and re-import keeps the element byte for byte over two trips; an old chain without the key still loads.

## 2026-11-23: FLAC compression levels

Export and Batch Convert get a FLAC compression level from 0 to 8, default 5. All levels are lossless. The encoder (`flacenc`) has no single level knob, so each level sets the predictor search: 0 uses fixed predictors only and skips the stereo search, 1 fixed predictors only, 2 to 8 use linear prediction at order 4, 6, 8, 10, 12, 16 and 24. Level 5 is the encoder's own default, so files written before this setting are reproduced at the default. The raw-frame safeguard in the encoder is kept for every level. The setting is `flacLevel` in the remembered output format (missing means 5, out of range is clamped). Tests: every level reads back identical samples on loud 24-bit noise and a 16-bit tone, no file outgrows its raw samples, level 8 is no larger than level 0. The flacenc build here does not use its experimental optimizer, so the gap between levels is modest on speech.
## 2026-11-23: Import labels no longer name another product

Three labels named another editor: the shortcut import button, the Voice Chain presets menu item and its "no chains found" notice. They now read "Import shortcuts...", "Import chains from a .xml file..." and a plain description of the file to pick. Naming rule from CLAUDE.md. Release notes 0.9.5 and 0.9.6 are published and stay as they are. Still open for the project lead: the welcome screen text "Shortcuts now follow Audition" and the Settings note "On, as in Audition" name the product too. Left alone because the shortcut match was approved on purpose and the welcome text may be deliberate.

## 2026-11-24: effect chain import reader ported to Rust

`src-tauri/src/rack_import.rs` reads the racks in another editor's effect presets file and builds Voice Chain presets, with the same results as `src/panels/voice-chain/audition-presets.ts`. The shared cases are in `shared-fixtures/rack-import.json` (23 cases: entities, nested lists, odd numbers, duplicate keys, broken input). Both sides test against it. The TypeScript stays until the Rust command replaces it. Part of the move to Rust for 1.0.

## 2026-11-24: Roseus spectrogram palette

Steve chose to use the Roseus colormap (MIT, Myungchul Keum, dofuuz/roseus), suggested by a tester, as a spectrogram scheme. Only the 256-entry color table is used, rounded to bytes, in `src/panels/editor/roseus-lut.ts`; it is credited in `ATTRIBUTION.md`. It is the default spectrogram look (scheme empty); the earlier orange look stays as Classic and AAE and the single-color schemes stay as options, to be refined from tester reports. The settings sanitizer in TypeScript and Rust accepts it.

## 2026-11-24: spectrum view, blocky low rows and automatic resolution (from a tester's report)

- **Blocky lower half in the logarithmic scale.** At 96 kHz a 2048-sample frame has 47 Hz bins, wider than the rows below about 200 Hz, so neighbouring rows read the same bins and showed as flat blocks. A row narrower than one bin now blends the two bins either side of its center. Wider rows still show their loudest bin. A Rust test checks a 100 Hz tone lands on the right row and the low rows differ.
- **Stretched look when zoomed in, and "the resolution control works backwards".** It does not work backwards: a longer frame resolves pitch finer and time coarser, and at a close zoom (about 9 samples a pixel) a 2048 frame is about 220 pixels wide. The default is now Automatic: the frame is about six columns wide, never under 256 or over 4096, so a zoomed-in view is sharp in time and a zoomed-out one keeps pitch detail. Increase and Decrease Spectral Resolution still pick a fixed frame; Automatic Resolution in the right-click menu returns to it.
- **Not done:** the waveform's step in detail at some zoom levels (a peak-level change, to be looked at separately) and a new spectrogram palette; the suggested colormap set is MIT-licensed, but its data was not fetched here.

## 2026-11-24: Waveform editor, no step in detail while zooming in (from a tester's report)

The Waveform editor drew exact samples only at 8 or fewer source frames per pixel and peaks above that. Peaks come from blocks of at least 32 frames, so between about 9 and 32 frames a pixel the blocks were wider than a pixel and the waveform looked choppy, then jumped to the sample line. The exact samples now take over wherever a pixel covers fewer frames than the finest peak block (`exactSampleLimit`, between 8 and 64). At that point peaks and samples draw the same picture, so there is no step. A file whose finest level is 256 frames keeps a step between 65 and 256 frames a pixel: closing that needs a finer peak level for long files, which costs cache size, so it is left for a later look. The Multitrack view is unchanged.

## 2026-11-24: side panels can be squished to a narrow strip

Every side panel (Files, Voice Chain group, Audio FX, Libraries, Markers, Video and the rest) now has a 48 px minimum width instead of 260 to 320, so a column can be dragged to the window's edge and out of the way. The Editor, Mixer, Levels, Time Info and 3D Space keep their limits. The panel body is clipped, not reflowed, when narrow. Default sizes are unchanged (270). Reason: the user asked for it; a saved workspace (a copy of Default) had come back with wide side columns and the only fix was to resize by hand within the old limits. `data/docking.json` and the group cases in `shared-fixtures/docking.json` were written again from `registry.ts`.

## 2026-11-24: Four more built-in workspaces

Steve sent screenshots of workspace arrangements from another editor and of his own saved layout, and asked to capture some. We take the idea of the jobs (panels grouped by task), not the other product's names, positions or look: the new workspaces use our own names, our own panels and our own sizes. Added: **Production Desk** (the Default plus Markers and Loudness Match beside the voice chain and a Soundboard, Video and Takes group under it, which is his saved arrangement), **Loudness** (Loudness Match above the editor, properties and files left), **Video Edit** (video reference above files on the left, audio types on the right) and **Broadcast** (voice chain and history left, file metadata right). The Default is unchanged: it still leaves out Markers, History and the rest. Not added: an analysis workspace, because frequency, amplitude and phase views are not docked panels here yet. Reference notes from the Metadata screenshots (tabbed BWF, ID3, iXML, RIFF, cart and XMP editing, a radio view of the RIFF fields with category lists) are for a later look at the Metadata panel and are not scheduled.

## 2026-11-24: Follow Playhead in the Waveform editor

The Follow Playhead setting (View menu, A key) only drove the Multitrack view; the Waveform editor always scrolled with playback. It now honors the setting too, and its toolbar has a Follow button (tooltip "Toggle Playback Auto-Scroll") next to Spectrum. Steve's call: waveform only, no ruler-corner button. No new shortcut: the button runs the existing action. Consequence: turning Follow off in either editor turns it off in both, since it is one setting.

## 2026-11-24: Close button on the older dialogs

Steve asked for every settings and pop-up dialog to share the title bar look. The nine dialogs that had their own markup (Analysis, Keyboard Shortcuts, Controllers, Plug-in Manager, Edit Notes, Isolated Clips, Output Settings, Sample Settings, Settings) now have a title bar with a close X at the right, styled once in `tokens.css`. The X does what Escape does and is disabled while work that must not be interrupted runs. Progress and choice dialogs have no X on purpose.

## 2026-11-24: Waveform selection fixes (issue 294)

Three reports from a tester. Double-click in the Waveform editor now selects what is in view, not the whole file (Select All still selects everything). Zoom to Selection fills the view from edge to edge: it left a five percent gap on each side before. While a selection that fills the view plays, the view no longer scrolls to follow the playhead, which had shifted the view near the end of the selection. Not changed: the wheel zoom centre is a setting (Edit > Settings > General) and its default stays; Save Selection As and codec options on Save are not built yet and stay on the list.

## 2026-11-24: Import of .aup3 and .aup4 projects

File > Import Project (.aup3, .aup4) brings a project in as a new, unsaved session, and Open routes those extensions the same way. Both formats are SQLite databases: one row holds a name dictionary and the project document in a compact binary tag form, and a table holds the audio in blocks. The decoder is our own, written from the observed structure of two sample files, and reads the file read-only through `rusqlite` (new dependency, MIT, SQLite bundled; credited in ATTRIBUTION.md). Audio is written as 32-bit float WAV files in a folder named "<project> Imported Audio" beside the project, so the session never depends on the database. Stereo (two linked wave tracks) becomes one stereo track; gain, pan, mute, solo, clip offset and trims carry over; label tracks become cue markers. Not brought in, and listed in the notice: track effects, clip envelopes with points, time stretch (plays unstretched), unsupported sample formats. Missing audio blocks become silence and are counted. Blocked in tests by a synthetic project writer; a real-file test runs when `AUP_SAMPLES` points at a folder holding `a.aup3` and `a.aup4`.

## 2026-11-24: Track menu: swap stereo channels, split stereo to center mono

Two track actions, in the Track right-click menu and the Multitrack menu, no shortcuts. Each sets Source Channels on every unlocked stereo clip of the selected track, as one undoable step: swap sends left to right and right to left; center mono sends both sides to both speakers at half level. Nothing is rendered and the files are untouched. Clips added to the track later play as recorded. Not built: per-track Resample and per-track sample format. The multitrack is non-destructive and a track has no rate or format of its own, so both would mean writing new files. Waiting on Steve's call on whether that belongs in a track menu or only in the Waveform editor and Batch Convert.

## 2026-11-24: Markers and QuickPass lists follow and undo (issue 294)

Three reports. Clicking a marker now scrolls the Editor to it when it was out of view (it only moved the playhead, and the view follows the playhead only while playing); the same for a QuickPass finding. Clicking a range marker selects its whole span, so it can be played and looped. The Go To item in the marker menu does the same. In QuickPass, each fix remembers the list as it was before; Undo puts the findings back, active again, with their old positions. A rescan or Clear Fixed forgets the remembered steps. Shared helper: `src/panels/editor/show-time.ts`.

## 2026-11-24: Save Selection As in the Waveform editor

File > Save Selection As (Ctrl+Alt+S, approved earlier; in the Waveform editor the Export > Time Selection entry and that chord save the selection instead of exporting a mixdown) writes the selected part of the open file as a new file and leaves the open file, its edits and its selection alone. It opens the same format dialog as Export, in a simple form without the Files panel, chapter and loudness choices, so the format, sample type and encoder settings (MP3 mode and bit rate, AAC bit rate, FLAC level, dither) are all there. Edits count; a previewed Voice Chain does not. WAV can carry the markers inside the part as cue points, moved to sit on the same audio. It refuses to overwrite the open file. New command `wave_save_selection` runs the existing mixdown with a range, through a temporary file. Mono and stereo files only for now. Not done: the same format dialog for plain Save As in the Waveform editor, which still picks the format from the extension.

## 2026-11-24: Old .ses import waits for sample files

Decision: direct import of old `.ses` sessions (Cool Edit, Cool Edit Pro, early Audition) is approved in principle, but is built only after a user supplies real sample files. Reason: the project lead has no way to test the format, and a reader written blind would be guesswork. This replaces the 2026-11-03 "convert to `.sesx` first" answer as the long-term plan; that stays as the workaround. Tracked in `docs/backlog.md` and issue 311.

## 2026-11-24: One Import Session item, Import submenu, more formats in Open

Decision: File > Import is a submenu (Files, Folder, Session). Session opens one dialog whose file type list picks the format: all session and project files, .sesx, .rpp, .aup3/.aup4, .otio. The four separate import items are gone (`file.import-session` replaces them). File > Open also lists and opens .rpp, .aup3, .aup4 and .otio, one project at a time, like .sesx. Reason: the flat list had grown to four near-identical items, and the file dialog already has a type dropdown for this. Open Recent still re-imports foreign projects through the same routing. Requested by the project lead.

## 2026-11-24: Codec options on Save Audio As

Decision: in the Waveform editor, Save Audio As opens the same format dialog as Save Selection As (whole file scope): file name and folder, then format, bit depth or sample type, bitrate, constant or variable encoding, channels. `wave_save` takes an optional `OutputFormat`; without it the file name's extension decides, as before, so plain Save and the close-and-save prompts are unchanged. Reason: issue 294 asked for output settings on save; one dialog keeps both save paths the same. Reported on the issue after release.

## 2026-11-25: Light theme without light blue, Waveform selection in light mode

Light theme surfaces and borders are slightly darker for contrast, the pale blue lane and button fills are gone (the selected lane is a neutral gray, the on state of small buttons a deep blue), and accent and value colors darkened to keep the contrast tests passing. The dark theme is unchanged by decision. In the Waveform editor, grid lines and the selection wash turn dark in light mode, and a "Selected track lane" color set in Settings now also colors the selection wash in both themes. Clicking a marker clears the time selection (range markers still select their span), so Space plays from the marker (issue 294).
## 2026-11-25: Favorites bar and Favorites menu

Decided with the project lead after community requests. A Favorites menu sits in the menu bar, and an optional quick actions bar sits in the empty gap of the tool strip. View > Quick Actions Bar turns the bar on or off; when off it is not drawn at all. Both show one shared list that starts empty. Users pin a command from its right-click menu in any menu. Commands that only work in the Waveform or Multitrack editor grey out in the other view. No new keyboard shortcuts, no starter favorites, and recording a favorite macro is a separate later feature. Settings fields: `quickActionsBar` (default off) and `favorites` (unique command ids, at most 24), mirrored in Rust and the shared fixtures.

## 2026-11-25: Full document review for 0.70.0

Ran the full review in `docs/doc-review-0.70.0.md`: Rust and npm licence audits clean, a missing licence file added for the vendored `opus-decoder`, the guide and SECURITY scope brought up to date, THANKS extended. The other-editor-name cleanup (old release notes, `docs/audition-shortcuts.md`) stays open for Steve. Reviews for 0.55 and 0.60 were never recorded; this one covers everything since 0.50.
## 2026-11-25: Ask before Save (issue 294)

Optional setting `askBeforeSave`, off by default, on the Autosave page of Settings. With it on, Save in the Waveform editor asks before writing over the original audio file. Save Audio As is not asked (it picks a new file) and an MP3 re-encode keeps its own question. Mirrored in Rust and the shared fixtures.

## 2026-11-25: Leaving the Music workspace turns Music Mode off

Reported after 0.70.0: View showed Music Mode ticked with nothing visible. Cause: opening the Music workspace turned Music Mode on, but switching to another workspace through Window > Workspace never turned it off (only the View mode items did). Fix: leaving the Music workspace also turns Music Mode and the metronome off. Turning it on by hand in View still stays until you turn it off. A Music Mode left on by an earlier version stays on until you untick it once in View.

## 2026-11-25: ResizeObserver message in the status bar

Reported after 0.70.0: the status bar showed "ResizeObserver loop completed with undelivered notifications" in red on load. Cause: the Favorites bar measured which favorites fit inside its own resize observer callback, and the measure changes the layout. Fix: the measure waits for the next frame. The global error handler also ignores that one browser message when it carries no error object, because it is the browser's note about frame timing and not a fault. Every other error still shows.

## 2026-11-25: Dropping the same files twice no longer fails or duplicates

Reported after 0.70.0: a drag and drop of two FLAC files into a session copied "could not be copied ... os error 32", then froze briefly, and a second drop left duplicate files in the Files panel. Cause: two imports overlapped. Both decided the files were new, both copied them into the session folder, and both wrote the same half-finished copy name, which Windows refuses to share. The loser fell back to the original path, so the same audio was listed twice. Fix: the Files panel runs one import at a time (the second drop waits and then sees what the first added), the copy step takes one job at a time with its own half-copy name per job, and the drop preview is cleared when a drop ends.
## 2026-11-25: Audition 3 .ses import (issue 311)

Built the first direct reader for old `.ses` sessions, as a bug fix for 0.70.1. It reads the layout with a `TRKS` chunk and a `bk25` clip list, checked against one real sample (6 tracks, 2 clips): track names, clip start and length, and which track each clip sits on. A clip that plays only part of its file is placed whole, with a visible notice, because the source offset is not proven. The older layout (`trks`, `bk20`) is recognised and refused with a plain message: its clip records do not show which track a clip is on, so a guess could silently put clips on the wrong tracks. This corrects the 2026-11-24 entry, which assumed all `.ses` layouts could be read once samples arrived. Open, drop and the Import > Session picker all accept `.ses`. More samples (a second Audition 3 file, an older file with known track layout) would let the refused layout be added. Tracked in issue 311.

## 2026-11-25: Startup log tests take turns

The Linux job failed once on `marks_are_written_once_a_folder_is_set`. Two startup tests point the shared log at their own folder, so run in parallel one moved the log away from the other's folder. The tests now take a lock in turn. Test code only; no change to the program.

## 2026-11-25: Menus regrouped toward the reference order (0.70.1)

Layout only: no new items, no new shortcuts, every action id kept (checked against the old list). Edit: Undo, Redo and Repeat Last Command together; Tool; clipboard block; Delete, Ripple Delete, Silence, Crop; then Select, Markers, Zero Crossings (the two snap items folded into one submenu), Snapping, Find; Keyboard Shortcuts, Controllers and Settings last. Multitrack: track actions under a Tracks submenu, Insert group (Insert Session as Clip moved into it), the play, record and speed items under one submenu named Playback and Recording (not a top-level Transport menu, as decided), podcast tools, profile, soundboard and 3D Space, then Mix Down and Bounce. Clip: Open in Waveform Editor first, split and merge group, channel group, takes, gain and flags, a Stretch submenu (Time Stretch, Stretch and Pitch, Fit Music to Length, Remove Stretch), Fades, Trim, Group and Nudge, move and order, Show in Files Panel. View: Zoom submenu and a Waveform Channels submenu. Window: panels in groups that follow the default layout (left column, center, right column), the rest by name. Not done, because they are new features: Link Media, Copy to New, Rename, Insert submenu, Interpret Sample Rate, Edit Favorites, metering and status bar toggles. Effects, Favorites and Help are unchanged for now. Shortcuts are unaffected, they bind to action ids.

## 2026-11-26: Convert Sample Type keeps going when its file name is taken (issue 321)

Reported: Convert Sample Type "mostly does nothing" or says "File could not be converted". Cause found in the code: the converted file is saved beside the original as "name (converted)", and the conversion refused to replace a file already there, so the second try on the same file always failed. The message also dropped the real reason. Now a taken name gets a number ("name (converted) 2"), the notice names the file that was saved, and a real failure shows its reason. Convert Sample Type still writes a new file and does not change the open file or its tab; that is by design, and the Waveform editor tab shows the file as saved. Not fixed here: showing the converted file in the open tab (a decision for the project lead).

## 2026-11-26: Space at the end of the audio starts again from the top (issue 321)

Reported on 0.70.1: with the playhead at the end of the audio and nothing selected, Space played on past the end into silence while the timer kept counting. Cause: playback only stops at the end when it started before the end, so starting at the end never stopped. Now Space with the playhead at or past the end starts from the beginning. An explicit start (a click on the ruler, recording) is left alone.

## 2026-11-26: HE-AAC files import at the right speed (issue 321)

Reported: a 48 kHz AAC file played at double speed. Cause: the file is HE-AAC, which stores a half-rate core plus a band replication layer. Our decoder (symphonia) does not apply that layer, so it returned half the samples each packet while the file said 48 kHz. Now the first packet is checked: when it decodes to half what its timestamps promise, the file is read at the core rate (24 kHz here), the length is halved to match, and the codec label says "AAC (HE, without high band)". Speed and length are right; sound above about 12 kHz is missing. Not done: a real band replication decoder, which is a large job. The test fixture is the 5 second clip the user sent (`src-tauri/tests/fixtures/he-aac-48k.m4a`); no HE-AAC encoder is available here to make our own.

## 2026-11-27: Built-in video decoder, first step (H.264 in MP4), off by default

The project lead wants video pictures that do not depend on what Windows has installed (blank pictures for AV1, VP9 and HEVC, and some H.264 files), and asked to use ArtCraft's codecs first. ArtCraft's `craft-libs` repository holds clean-room pure-Rust decoders for H.264, HEVC, VP9 and AV1 (MIT or Apache-2.0, no `unsafe`). They are not on crates.io under those names, so `craft-video` is a git dependency pinned to one commit (`0ebc591`), with only the `h264-decode` feature on. It sits behind the `pure-video` feature of `os-video` (off by default; nothing ships with it yet) and a `set_prefer_built_in` switch; any file it cannot read falls back to the system decoder. This step covers MP4 and MOV files with H.264. The file reader is the one the audio side already uses (symphonia), which gives decode times, not display times, so display times are handed out from the smallest unused decode time as pictures come out in display order. Seeking reads a window before the target, queues packets from the last key picture, and decodes forward; a test checks that a seek gives the same picture as stepping through the clip, on a clip with B-frames. Known gaps: no rotation, 8-bit 4:2:0 only, no Matroska yet. Next: HEVC, AV1 and VP9 from the same crate, a Video panel switch, a real camera file, and speed checks on Windows. The patent question for H.264 and HEVC stays open before this can be on by default. Test fixture: six seconds of ffmpeg's test pattern.

## 2026-11-27: Spectrum box can be adjusted, typed in, and made from a frequency band (issue 331)

Reported: the Box select in the Spectrum view is a one-shot drag; the user wants a box he can move and resize, a frequency range selection for jobs like hum at 0 to 180 Hz, and typed values. Now (1) a single committed box can be moved by dragging inside it and resized by its edges and corners, (2) its start, end, low and high show above it and can be typed in (any entry gives a valid box: ends are put in order and held inside the file and axis), and (3) a drag on the Hz scale selects a band across the time selection, or the whole file when there is none. Logic is in `spectrum-box.ts` with tests; the view only wires it. Not done here: separate left and right spectrum views and targeting one channel, the playhead and Space inside the Spectrum view, and a Repair strength setting. The edit axis starts at 30 Hz, so a band cannot go lower; the guide says so. No new shortcuts and no new tool. Not tried by hand yet: needs the project lead on Windows.

## 2026-11-27: Interface size setting (issue 321)

Requested: a font size setting, and larger Time Info numbers. The interface has fixed pixel sizes in many places, so changing one font variable would miss most of it and break layouts. Decision: Settings > Appearance gets Interface size (90, 100, 110, 125, 150, 175, 200 percent, default 100). It uses the window's own zoom, so text, numbers and controls scale together, and Time Info grows with the rest. It needs one permission (`core:webview:allow-set-webview-zoom`) in `src-tauri/capabilities/default.json`; nothing else changes there. The setting is cleaned in TypeScript and Rust the same way (shared fixture cases added). Reset on the Appearance page puts it back to 100. Limits: it scales everything, not only text, and it is not a separate text-only size. A text-only size would come with the native interface work. Not tried by hand yet; needs the project lead on Windows to check panel layout at 150 percent.

## 2026-11-27: Mute left, mute right and mono buttons on the transport bar (issue 321)

Requested: buttons to mute one side and to hear mono. Mono check already existed on the master and in the Mixer; it was not in reach in the Waveform editor. Decision: a small group of three buttons (L, R, M) at the end of the transport group of the shared bar, so both editors have it. M is the existing mono check. L and R are new listening mutes in the audio thread (`MUTE_LEFT`, `MUTE_RIGHT`, relaxed atomics like the mono check, applied before the meters and scope so they show what is heard). With mono on and one side muted, the side that is left plays on both. Listening only: not saved, and no export or file changes. The preview player used by the Files panel does not follow them. No new shortcut. Not tried by hand yet.

## 2026-11-27: Play Selected Area shows a playhead, and Space plays it (issue 331)

Reported: pressing Play on a Spectrum selection gives no sign of where playback is, and there is no way to stop it from the keyboard. Cause: the area plays through the preview player, which the editor's playhead does not follow. Decision: the preview already reports its position, so a small store (`spectralAudition`) holds the position in file samples while it plays and the Spectrum view draws a line from it. Space in the Waveform editor plays the selected area when the spectrum is shown and something is selected, and stops it while it plays; otherwise Space is unchanged. Stop also ends it. No new shortcut, no new audio path. Left and right views, channel targeting and a Repair setting are still open. Not tried by hand yet.

## 2026-11-27: Convert Sample Type opens the converted copy (issue 321)

Requested: convert the sample type in place. Choice made by the project lead: keep writing a copy, then open it. Reasons: the original is never touched, nothing new in the Waveform editor's edit model, and no risk of a Save overwriting a source file at a different rate. After a successful conversion the copy opens in the Waveform editor; the file that was open is set aside with its edits, as when any other file is opened. The conversion reads the file on disk, so unsaved edits are not in the copy (the guide says to save first). An undoable in-file conversion is not planned. Not tried by hand yet.

## 2026-11-27: Repair strength, and a channel-aware Spectrum view (issue 331)

Requested: a Repair setting, and separate left and right spectrum views with a way to target one channel. Findings: spectral edits already went through the Waveform editor's channel switches (L and R beside the waveform), because they use the same edit path as other range edits. What was missing was the view and the preview. Decision: (1) Repair gets a strength, 5 to 100 percent, as a slider beside the button; it scales how far each cell moves toward the fill (100 is the old behavior, so nothing changes by default). It is not saved; it starts at 100. (2) The spectrogram and Play Selected Area now follow the channel switches: with the left off the view shows the right only, and the preview plays only the sides that are on. A file with both on behaves as before. A stacked left and right pair of spectrums is not built: it would need every screen-to-frequency mapping and every selection tool changed for two panes, and a selection would need to remember its pane. It is the next step if wanted. No new shortcuts. Not tried by hand yet.

## 2026-11-27: Built-in video decoder switch in Settings, and in release builds

The project lead asked for the built-in H.264 decoder to be a setting in the next update, and said ArtCraft code that is clean Rust and replaces something we need can be used. Decision: `pure-video` is now on in the Windows, Linux and macOS release builds (it was off everywhere, so there was nothing to switch). Settings > Playback and Recording has a Video box, "Use the built-in video decoder first", saved as `videoBuiltIn` (off by default, cleaned the same in TypeScript and Rust, fixture cases added). The Video panel applies it when it opens and reopens the open picture when it changes. A build without the feature greys the box out with the reason. With the box off, nothing changes: the system decoder is used. With it on, a file the built-in decoder cannot read still falls back to the system decoder. On Linux, where there is no system decoder, the built-in one is the only decoder and is used whatever the box says. The `craft-video` credit was missing from `ATTRIBUTION.md` and is added. The patent question for H.264 stays open before the box can default to on. CI now builds the feature on Windows (with ASIO) and runs clippy and the decoder tests on Linux. Not tried by hand: needs a real H.264 MP4 on Windows, box on and off.

## 2026-11-27: Music Remover and vocal separation: engine in the app, models as an optional download (after 1.0)

Question: should source separation (Demucs, and the MDX-Net models used by Ultimate Vocal Remover) be an add-on or built in? Both are neural networks, so there is no classic-DSP version of them, and the 1.0 scope decision already puts anything that uses AI after 1.0. The weight is in the model files (about 200 MB for Demucs, 28 to 66 MB for the MDX-Net ones), not in the code that runs them. Decision (project lead, same day): the engine is built into the app, written in Rust on Burn (not ONNX Runtime, which is a large native C++ library and breaks the Rust-or-ArtCraft rule). The models are an optional download kept off the installer, so updates stay small. The menu item is always present and shows disabled with the reason "needs a model file" until one is found. The app never downloads anything (the no-network rule): the person opens a link from the Help menu in their own browser, then puts the file in a models folder or uses a Choose model file button. Model files carry their own version number. If many listeners want it, a second installer that includes the models can be offered beside the small one. Before any model ships, its licence is checked file by file and credited in `ATTRIBUTION.md` (Demucs is MIT; UVR's list has community additions). First step when this is picked up: a spike that runs one Demucs model on a short clip and compares the output with the Python reference, with speed and memory numbers on the project lead's PC. Not started.

## 2026-11-27: Spectrum fixes after 0.70.3 feedback (issue 331)

A tester found five problems. (1) The Play Selected Area playhead showed once and then went, or flashed at the start. Cause: a second play could start while the first was still making its sound (a repeated Space, or a second press while a long selection was being made), and the first play's poll then stopped the second one's line. Plays now count up, a second play waits for the first to be made, and a few missed answers in a row are ignored before the line is dropped. The file match uses the file name, not the full path text. This could not be tried on a screen here; it needs the project lead or the tester to confirm. (2) Lasso selections took a long time to start playing, because the outline was tested against every cell of the grid one by one. It is now filled a row at a time between the places the outline crosses, which gives the same cells (a test compares it with the old way) and takes milliseconds. (3) The Low value stopped at 30 Hz. The selection axis starts at 30 Hz, so a box on the floor now reads 0 Hz and, in the core, also takes everything below 30 Hz (a mask that reaches the floor takes the bins under it; one that starts above it leaves them alone). (4) A box on the bottom or right edge lost its border; the outline is kept inside the picture. (5) The top mark on the frequency scale could overlap the "Hz" heading; marks stay clear of it. Not tried by hand.

## 2026-11-28: no player controls in the Video panel, no maximize button (issue 321)

A tester asked for a control bar in the Video panel (play, pause, stop, seek slider) and for a Maximize Panel Group button. Decision (project lead): neither is built. The video is a reference picture that follows the multitrack playhead; the sound comes from the session, so a second set of transport buttons in the panel would only duplicate the transport bar and could confuse which one is in charge. Space, the transport bar and the ruler already drive it. The maximize and restore commands stay in the panel menu (the dots on the active tab, or a right-click), because the 2026-10-22 decision removed buttons from tab strips so a stray click cannot rearrange the layout. A pop-out window for a second monitor is on the backlog, since that is the real need behind both requests.

## 2026-11-28: stacked left and right Spectrum views (issue 331)

Decision: View > Stack Left and Right Spectrum shows two Spectrum views for a stereo file, left over right. The setting lives in the spectrum view store, so it is kept for the run of the app and not saved with the other editor settings.

Why: a selection tool that works on two panes could mean two selections, one per pane, edited and played together. That is more state and more ways to get a confusing result. One selection that remembers the pane it was drawn in (`spectralChannel`) keeps the data the same as before. A selection with no owner (drawn in the single view, or before stacking) follows the channel switches, as it always did, and shows in both panes.

How it works: each pane asks for the spectrogram of its own channel. Drawing, adjusting, the band drag, Spot Repair and the typed fields all write through one function that records the pane. A pane shows the selection only when it owns it. Remove, Repair, -12 dB, -24 dB and Play Selected Area use the owner's channel; the edit goes through the same one-channel edit path as the channel switches, so the other channel keeps its audio exactly. Undo labels name the channel.

Not done: more than two channels (the option is greyed out with the reason), a selection spanning both panes at once.

## 2026-11-28: HE-AAC high band behind a `pure-he-aac` feature (issue 321)

Decision (project lead, same day): build the high band decoding for HE-AAC files. Done with ArtCraft's `craft-audio` AAC decoder, which includes the SBR tool, at the same git revision as `craft-video`. It is a Cargo feature, not a Settings checkbox, and it is off in release builds until the AAC patent opinion that `docs/codecs.md` already asks for is in.

Why a feature and not a setting: a file's sample rate and length are saved when it is imported. With a runtime switch, a session saved with the half-rate core could be reopened with the switch on, and the reader would return twice the samples for the same stored length. A build-time choice keeps import and playback in step.

How it works: the probe and the reader still use symphonia to find the file and cut it into packets. When the first AAC packet decodes to half the expected length (the existing core-only check), and the feature is on and the track's AudioSpecificConfig is readable, the reader redoes that packet with ArtCraft's decoder and decodes every later packet with it, at twice the core rate. Otherwise nothing changes: the core is read at half the rate and the label says the highs are missing. The probe reports the real rate, the same length and the label "AAC (HE)".

Checked: on the issue 321 sample, the rate, length and a seek are right, and the energy above the core's range matches FFmpeg's decode (0.0815% against 0.0813%). Not compared sample by sample. Known limit: about 10 ms of decoder delay is not trimmed. HE-AAC v2 (parametric stereo) is not decoded. CI builds, lints and tests the feature; release builds do not include it.

## 2026-11-28: old Cool Edit `.ses` layout opens (issue 311)

Decision (project lead, same day): read the older Cool Edit Pro 1.2 to 2.1 `.ses` layout (`trks`, `blk `, `LISTFILE`) too, instead of refusing it.

How it was worked out, from behavior only: three real sessions from the issue (two to eight tracks, up to eleven clips) were read as plain data. The clip record's track number is proven by the eleven-clip session, where every clip sits on the track whose name matches it (bass clips on the bass track, the organ on the organ track). The start and length are proven by clips that follow each other exactly (a clip starts at the length of the one before it). A clip's file is found by handle, not by position, because the handles in the file list are not in order. Nothing from any other program's code was used.

Not read, and said in the import notice: where a clip starts inside its file (clips start at the beginning of the file), track volume, pan, effects, EQ and envelopes. Files are looked for where the session says and next to the session. The `bk20` layout (`trks` with `bk20`) is still refused with a message, because no sample of it has been checked.

We do not register `.ses` as a file type of the installer. Audition's sessions use the same extension, and taking it over on install would surprise people. File > Open reads them.

## 2026-11-29: MIDI file import and export (pre-1.0)

File > Import > MIDI File and File > Export > MIDI File. The reading and writing of Standard MIDI Files is in `src-tauri/src/midi_file.rs`, written from the public file layout with no new dependency, and is plain Rust so a native shell can use it unchanged. A format 0, 1 or 2 file with a time division in ticks per beat is read; a file counted in frames per second is refused with a message, because its times are not tied to beats. Running status, note-on with velocity 0, held notes (ended with their track) and tempo and time signature events are handled. A track that uses more than one channel becomes one track per channel.

Import adds each file track as a new MIDI track at the end of the session with one clip from the start, in one undoable step. The session keeps its own tempo: if the file's differs, the notice says so, rather than changing the session without being asked. Export writes a format 1 file: a tempo track (tempo changes and the opening time signature), then one track per MIDI track that has notes, each on its own channel. Muted clips and notes past a clip's end are left out, because they do not play. Tempo is stored in whole microseconds per beat, so a tempo of 90 reads back as 89.99995.

Not in this change: pitch bend, controllers and program changes (only notes are read), tempo changes on import, and drum channel naming.

## 2026-11-29: undo history bookkeeping ported to Rust (Phase 3)

The rules of the undo history (entries, position, dropping the redo side, merging quick edits, the length cap, the save point and its three special ids, stash and restore) now live in `src-tauri/src/undo_history.rs`, written from the behavior of `src/commands/undo-stack.ts`. It holds no commands and runs nothing: the caller runs a command and records it, so the same rules serve the Svelte interface now and a native one later. The queue that keeps asynchronous commands in order, and the guard against a command running another command, stay in the interface, because they belong to its async model.

One shared file, `shared-fixtures/undo-history.json`, holds ten scenarios and the expected state after every step. The expected values were produced by the TypeScript stack, and both the Rust test and a TypeScript test check against them, so the two cannot drift apart. Nothing calls the Rust version yet; the interface keeps using the TypeScript one until the native shell exists.

## 2026-11-29: Favorites list rules ported to Rust

The pin, unpin, clean-up and short-label rules from `src/app/favorites.ts` now have a Rust copy in `src-tauri/src/favorites.rs`. Both are tested against `shared-fixtures/favorites.json`. Nothing calls the Rust copy until the native shell exists. The menu label lookup stays in TypeScript because it reads the menu model.

## 2026-11-29: Open Recent remembers dropped files, and how many is a setting

Issue 359: files dragged into the app never reached Open Recent, because only a single file opened with File > Open was noted. Every file imported through the Files panel or dropped on the Editor is now noted too. How many are kept is a setting (Edit > Settings > Autosave, "Open Recent remembers the last N files and sessions", 1 to 20, default 10). The Open Recent menu has 20 slots; unused ones stay hidden. The Rust settings cleaner and the shared fixture carry the new `recentCount`.

## 2026-11-29: built-in presets for six more effects

Issue 359 asked for presets on the filters that have none. De-Esser (voice and mic types), Hiss Reducer, Room Reducer, Sound Eraser (Gentle to Maximum), Gain and Pitch Shift now have built-in presets in `effect-presets.ts`, mirrored to `src-tauri/data/effect-presets.json`. Hum Cut already has presets in the Voice Chain list. Effects whose settings include a choice list (Hum Cut, Notch Filter) and the Band and Curve EQs are not done in this batch.
## 2026-11-29: the window reopens where it was left

Another editor's release notes listed this and it was missing here. On a normal close the window's size, position and maximized state are saved with the other preferences (`window.bounds`). At the next start the size is restored; the position is restored only when the title bar is still on a connected screen, so an unplugged monitor cannot leave the window out of reach. A maximized window keeps its last normal size for when it is restored down. A saved size under 1024 by 640 is ignored. The pure rules are in `src/app/window-bounds.ts`; the window permissions for resizing and moving are added to the default capability. The Rust copy of the rules follows with the native shell.

## 2026-11-29: Click Repair gets a Fine crackle setting

A vinyl crackle sample from issue 149 showed Click Repair catching the loud pops but leaving the dense small ones: at Sensitivity 100 a spike still has to be four times the usual change. A new "Fine crackle" setting (0 to 100%, default 0, so nothing changes for existing chains) lowers that bar by up to 55%. Three Vinyl Crackle presets use it. QuickPass scans are unchanged for now. A second pass shaped for dense small clicks may still be needed; test by ear on real records.

## 2026-11-29: Save All and Don't Save Any when closing

Closing the app with more than one unsaved item (the session in front, other open sessions, the file in the Waveform editor) now offers Save All and Don't Save Any next to Save, Don't Save and Cancel. The answer covers the rest without asking again: Save All brings each other open session to the front and saves it (Save As where it has no name yet), Don't Save Any skips the other questions. Recovery copies are kept either way. Audio files set aside in the Waveform editor can only be saved from the Files panel, so Save All still asks about those. Idea from another editor's release notes; the wording and the flow are ours.

## 2026-11-29: Music Remover (Clip > Remove Music), in 0.70.8

The project lead asked for it in the next release so he can strip music from old episodes. CLAUDE.md puts it after 1.0 with the other AI features; this moves it earlier at his request, so the 1.0 scope line stays as written until he decides to change it.

- **What it does.** Clip > Remove Music splits each selected clip into a voice part and a music part (everything that is not voice, added together) and the clip plays the part chosen. Each clip is copied first; the original file is never changed, and one undo brings every clip back. It follows Reduce Bleed: the new audio goes in a folder next to the session ("Music Removed"), the clips are swapped in one batch edit, and locked, looped and stretched clips are left alone and counted in the notice.
- **A separate program.** The separator is `src-tauri/separator`, its own program started once per clip, so a crash or a graphics driver fault cannot take the editor down (the same reason the plug-in host is separate). It reads one WAV, writes `voice.wav` and `music.wav`, and prints progress as JSON lines. Cancel ends the process. It has its own Cargo workspace and `Cargo.lock`, because Burn and wgpu are large and the editor's own checks never need them; CI has a job of its own for it, and the release workflow builds it on Windows and puts it next to the editor in the installer and the portable zip. If its build fails the release still ships, and the draft says so. Linux and macOS builds do not include it yet.
- **The engine.** `demucs-core` from demucs-rs (Apache-2.0), pinned to revision 9f156d0, running Hybrid Transformer Demucs (the four-stem `htdemucs` model, about 84 MB) through Burn and wgpu (Vulkan on Windows and Linux, Metal on macOS). It is a dependency, not a port. No Python, no ONNX Runtime DLLs. Credit is in `ATTRIBUTION.md`.
- **The model file is not bundled and not downloaded by the app.** The privacy guard bans network code, so the dialog opens the model's download page in the user's browser (a new allowed host, `huggingface.co`, opened only when the user clicks) and the user picks the downloaded `htdemucs.safetensors`. The editor checks it looks like a safetensors file of the right size and keeps a copy in `models/` in its settings folder. A one-click download would need a logged exception to the privacy rules; that is the project lead's call and has not been made.
- **Licence of the weights (update, same day): treat as research-only.** The project lead supplied a summary, with links, of the Demucs author's answer in issue 327: the pretrained weights are not covered by the MIT licence and are provided for scientific and research purposes, because the training data (MUSDB18-HQ and an internal Meta set) carries non-commercial terms. This matches the earlier issues below, and I could not open the pages myself. The dialog, guide, README and release notes now say so plainly. A free app that makes the user fetch the file keeps us from redistributing it, but using it on a business's own episodes is the use most likely to fall outside "research". It is the project lead's call whether to ship as is, or find a separately licensed model. Original note follows.
- **Open licence question for the weights.** The Demucs code is MIT. Whether the trained weights are MIT or research-only is open: earlier issues on the Demucs project said they are provided for research, the Hugging Face model card says MIT, and a question about it on the author's page has had no answer. Several third-party conversions say MIT. Because we neither bundle nor host the file, we redistribute nothing, but the project lead should decide whether he is comfortable shipping a feature that depends on it before the release is published, and whether to say so in the Help text. The dialog already tells users the terms are set by the model's authors.
- **Not tested with real weights.** The workspace this was written in cannot reach Hugging Face and has no graphics card. The separator's own pieces (arguments, WAV reading and writing, progress counting, the line format), the model file check, the dialog logic and the edit are tested. The separation itself, the GPU setup and the speed on an RTX-class card are first run on the project lead's computer. The model file name and download page are taken from demucs-rs's own metadata and were not opened.
- **Known limits.** A clip is read whole into memory, so a very long clip uses a lot (a few gigabytes for an hour of stereo); the hand test says to try a short clip first. "Voice" means anything the model hears as vocals, so singing counts as voice, and some voice may leak into the music part or the reverse. The first run compiles the graphics card's programs and takes longer. No keyboard shortcut was added.

## 2026-11-29: Remove Music from Files, and presets for four filters

The project lead asked for a batch way to take music out of old episodes. Clip > Remove Music already does many selected clips in one undo step, so the gap was recordings with no session. File > Remove Music from Files splits whole files one after another with the same separator program and writes a new WAV for each into a folder the user picks. The separator launch was moved into one shared function used by both. Cancel sets a flag so it ends the list, not just the running file. A failed file is reported and the rest carry on. No new shortcut.

Presets added for Hum Cut, Notch Filter, Band EQ (10 and 20 bands) and Curve EQ, written in TypeScript with the other built-in presets, with range tables in the preset test. The 30-band Band EQ has none yet. Values are starting points to check by ear.

## 2026-11-29: craft-libs crates are allowed when they help, under five rules

The project lead said to use Craft Libraries where they further our cause without redeveloping the wheel, and to modify them to work offline if needed. We already use `craft-audio` and `craft-video`, pinned to one revision. `craft-libs` also holds `craft-aaf` (AAF and OMF 2.0 read and write, tested only against Premiere layouts), `craft-midi`, `craft-sf2`, `craft-captions`, `craft-media`, MCP and JSON-RPC crates, `craft-i18n`, `craft-sniff` and `craft-testkit`. None beyond the first two has been compiled here.

Rules for taking one:
1. The privacy guard comes first. A crate with network code is used only as a patched, offline copy in `src-tauri/vendor` (as with `opus-decoder`), with the change listed in `ATTRIBUTION.md` and here.
2. Pin the revision, credit it in `ATTRIBUTION.md`, and keep the feature optional until tested.
3. One crate per change, tested on a real file. For `craft-aaf` that means a project from the DAW we claim to support.
4. Check Rust 1.95 and the build size, and wrap the crate in our own module.
5. Replacing something that works needs a measured gain.

Their `versioning.md` says every craft-libs crate in one dependency graph must use the same tag or commit. Adopting a new crate therefore moves the pin for `craft-audio` and `craft-video` too, so a pin move is its own PR with a real-file check.

Order when the hold on new features lifts: `craft-aaf`, then the MCP crates, `craft-i18n`, `craft-captions`, `craft-midi` and `craft-sf2`, `craft-testkit` and `craft-sniff`. The reasons and the full table are in the project doc "decision-use-craft-libs".

Process ideas read from their `clean-room.md`, `porting.md`, `versioning.md` and `development.md`, none adopted yet:
- When a crate lands, add a short "what we verified" note with the sample file and its SHA-256, as their clean-room standard asks. Check whether `craft-aaf` has its own `clean-room/` record before we rely on it.
- For the Rust migration, a states file (a reset, then steps) with one screenshot per state, old against new, would catch UI drift. Worth building only when the migration starts.
- Long tasks keep a short report with a Resume section: the step, what is done, the next command.
- Their `cl` tooling, gallery and `craft-automation` belong to their egui framework and are not for us.

## 2026-11-30: HE-AAC high band on in release builds; searchable preset picker; Smallest click

The project lead asked for AAC from the craft libraries "if able to be clean Rust". `craft-audio` is clean-room pure Rust (MIT OR Apache-2.0), already pinned at one revision and checked on the issue 321 sample, so `pure-he-aac` is now in every release build (Windows, Linux, macOS). Plain `cargo build` still leaves it off, and CI still builds and tests it. The patent position in `docs/codecs.md` has not changed: a software decoder with the band replication tool inside the program is not the same as the operating system's decoder. The short legal opinion is still open and is the one risk this change takes on. Not done: blank video pictures (needs a sample file).

Also in 0.71.0:
- Click Repair has a Smallest click setting (-60 to -30 dB, default -40 dB, which is the old fixed floor, so old sessions sound the same). Vinyl Crackle presets (Light, Medium, Strong) use lower floors. QuickPass has the same setting for its click scan. Plop Cut preset (Precision Filter, 130 Hz, steep).
- Audition 3 `.ses` clips find their file by the handle in the clip record. The file number in that record was 1 in every clip of one real file, so it is only a fallback now.
- Spectrum Play Selected Area runs the Waveform editor's Voice Chain, so the preview matches what Apply will do.
- 30-band Band EQ presets.
- Effect windows use a searchable preset picker (type to narrow, every word must match, arrows and Enter pick) instead of a long drop-down. The chain-level Presets pop-out is unchanged.
- Help menu: a second Discord link for the editor forum beside the community link. Allowed host already covered it.
- Dependabot zip alerts (5, `src-tauri/separator/Cargo.lock`): dismissed. The old zip is only reached through the optional `burn-candle` path, which no build compiles in. The real fix is a `burn` and `demucs-core` bump that needs a GPU test with Remove Music.

## 2026-12-01: offline bundled AI allowed before 1.0; AAC patent question closed

AI rule narrowed. The 1.0 scope decision of 2026-11-20 put anything that uses AI after 1.0. The project lead agreed to lift it for AI that stays offline and ships bundled with the app: no network, no download at run time, no account. Anything that makes outside calls is still after 1.0, and so are the features that were listed there (text-based editing, filler word removal, transcription, Podcast Manager sync, Publish Package upload, Music Remover, the social clip extractor). The first candidate is a speech noise reducer with DeepFilterNet3. Before anything is built: check the model weights' licence on the model card (the code licence is not enough), credit it in `ATTRIBUTION.md`, and measure the installer size cost. The Privacy section of CLAUDE.md is unchanged.

AAC patent. The project lead considers the question closed and wants the decoders and encoders already in the program kept as they are, including `pure-he-aac` in release builds. No legal opinion was obtained. This is a recorded decision, not a legal finding.

Still open: the Remove Music model weights are research-only per the Demucs author's answer in issue 327 (the code is MIT). The project lead had not seen that note. Decide before promoting Remove Music as a native tool.

Bugs found in the 0.71.0 hand test, fixed after it: the window flickered at startup because it was created maximized and then un-maximized, resized and maximized again to restore the saved bounds (now starts hidden and shows after the restore); video playback seeked for every picture, which on a file with far-apart key frames cost seconds each (now reads forward when the next picture is wanted). Hardware decoding did not help because the time went to decoding forward from the key frame, not to the decoder type.

## 2026-12-01: 0.71.1, startup and video fixes

Cut from main after #377 (window starts hidden, shown after the saved size is restored, 5 s fallback) and #378 (video reads forward within 1 s of the last picture, seeks only on jumps). Nothing new was added, because the bug-first hold stands. Release notes in `docs/release-notes-0.71.1.md`.

## 2026-12-02: Remove Music, console window and menu

The project lead ran File > Remove Music from Files on a 78 minute episode and saw a black console window (the separator program) open on top of the editor for the whole run. The separator is now started with the no-window flag on Windows. The progress card also sat at 0% for about four minutes before it moved; that is not fixed here and is logged as its own item.

He also asked for Remove Music to sit with the editing tools, not in File. Remove Music from Files moved from File to the Clip menu, directly under Remove Music, so both are in one place. Clip > Remove Music already works on clips in the multitrack (copy, split, swap in one undoable step, original untouched); the whole-file version is for recordings with no session. No new shortcut, ids unchanged.

## 2026-12-02: Remove Music from Files, output format and a Preparing step

Running File > Remove Music from Files on a 78 minute MP3 sat at 0% for about four minutes, then ran fast. The slow part was not the model: the recording is first read and copied to a 32-bit float WAV for the separator (about 1.6 GB for that episode), and the progress card said nothing about it. Two changes:

- **A step with its own label.** The core now sends a `stage` with the progress events: `preparing` while the recording is read and copied, `saving` while the result is written in its format. The progress card shows what is running, with the file number in a list. The copy itself still has no percentage.
- **Output format.** The dialog has a Save as choice: WAV, FLAC, MP3 or M4A. FLAC is the default for the files version (lossless, roughly half the size). MP3 and M4A are lossy and re-compress audio that was already compressed; the dialog says so. The new file is written by the existing converter (`convert_file`) with that format's default settings (MP3 192 kbps constant bit rate), and the temporary WAV is deleted. M4A uses the system AAC encoder, so it fails with the converter's message on systems without it. The Clip > Remove Music version is unchanged: it keeps WAV files beside the session, because the clips point at them.

Not changed: the temporary input copy is still a 32-bit float WAV of the whole file. Streaming it in pieces would cut the wait and the disk use, but it changes how the separator is fed and needs its own work and testing. Not tried on a real long file yet: needs the project lead on Windows.

## 2026-12-02: Waveform editor, steps in the outline at medium zoom

The project lead saw blocky "digital" steps in the Waveform editor's outline around the halfway point of zooming in. The cause: between about 64 source frames per pixel (where exact samples stop) and one block of the finest level (256 on a long file), each pixel read the one block under it, so several neighbouring columns showed identical values. `smoothPeakRange` blends the two blocks around a column's centre when the column is narrower than a block, so the outline changes with every column. Columns as wide as a block or wider read the blocks exactly as before. Only the Waveform editor uses it so far; the Multitrack lanes read blocks the old way. Not yet seen on screen: needs the project lead on Windows, on the same 78 minute file.

## 2026-12-02: a dropped .ses opens

The project lead dropped `garden.ses` on the window from the browser and got "Not opened: ... Pick one session at a time". File > Import Session read it fine. The drop and Open path sorted files by type and knew `.sesx` but not `.ses`, so it put the file in the skipped list. `.ses` now goes the same way as `.sesx` there. The app is still not registered as the system handler for `.ses` or `.sesx`, so double-clicking one in the file manager opens whatever program owns it; drag it onto the window, or use File > Open or Import Session.

## 2026-12-02: Spectrum Controls panel and a fire palette

The project lead wanted the spectrum's controls out of the right-click menu and into a panel of their own, beside Levels, and a fire (heat map) color look. The new Spectrum Controls panel (Window menu, not in the Default layout) holds the frequency range, the linear to logarithmic scale, Hertz or note labels, the analysis resolution, stacked left and right views and the palette choice. It changes the same `spectrumView` store and color settings the right-click menu does, so the two never disagree. The fire palette is a fifth named scheme (black, deep red, orange, yellow, warm white). Its color stops live in the Rust core (`spectrum_view.rs`, `fire_lut`) and the interface copy in `spectrum.ts`, and the settings sanitizers in both accept `fire`. Default stays Roseus. The panel is a plain side panel for sizing (the narrow strip rule). The registry data file and the panel fixture were regenerated from `registry.ts`.

## 2026-12-02: File > Restore From Backup

Saves already keep numbered copies in a `Backups` folder beside the session, but there was no way back to one except opening the file by hand and saving it over the original. File > Restore From Backup lists the open session's copies (ordinary save copies, the original from before a version upgrade, and earlier "before restore" copies), newest first. Picking one puts it in place of the session file and reads it again. The file being replaced is first copied to `<name> before restore <stamp>` in the same folder, and if that copy fails nothing is restored. Like the upgrade copies, "before restore" copies are never pruned, because ordinary pruning only matches the plain timestamp name. Unsaved changes are asked about first (Save, Don't Save or Cancel), since a restore drops them. The listing and the restore live in the Rust core (`session_backups.rs`, with unit tests); the interface only shows the list and reopens the file. No keyboard shortcut was assigned. It is disabled with a reason until the session has a file.

## 2026-12-02: Voice Chain effects inside a Spectrum selection only

Issue 359 and a Discord request (an effect on just a frequency range) both ask for the Voice Chain to act on the area drawn in the Spectrum view and nothing else. Play Selected Area already plays only the selected sounds through the chain; it did not let the chain change the file inside the selection while the rest stayed put. Effects > Spectrum > Apply Voice Chain to Selected Area (and the same item in the Spectrum right-click menu) does that. The core renders the stretch, runs the chain over it the way Apply does (with a quarter second of warm-up before it), then moves each time and frequency cell from the original toward the processed sound by its weight in the selection: `original + keep_inside(processed - original)`. Because the selection edit is linear this is exact, needs no new filter bank, and works with every effect in the chain, including plug-ins. Edges fade the way Remove and Repair edges do. The result swaps in as one undoable edit, the left and right switches are respected, and, like Apply, the chain is emptied afterwards because its effect is now in the file. Not built yet: the same blend for a live preview that keeps the surrounding audio, and for clip effects in the Multitrack view. The core function is `dsp::spectral::apply_inside` (unit tested for both a change that stays inside the mask and an empty mask); the command is `wave_spectral_chain`. No shortcut was assigned.

## 2026-12-03: three open-a-file glitches (issues 390 and 388, discussion 376)

Issue 390: a file dragged from the file manager onto an empty Multitrack opened in the Waveform editor instead of becoming a clip. That behavior was meant for the blank session the app opens with, so one dropped file can be edited at once, but the check only looked for "no clips", so a session made with File > New Session did it too. It now needs the startup session (`isScratch`), through `dropOpensAlone` in `filedrop.ts`. Every other session places the file as a clip.

Issue 388: after dragging a clip and letting go, it showed at its old place for a moment before jumping to the new one. The drag preview was cleared the instant the button came up, and the edit takes a round trip to the core before the document changes. The preview now stays until the edit lands (a drag counter stops a late finish from clearing the next drag's preview). The same report says playback drops out at that moment. That is by design for now: a change of clip timing restarts playback (`session_apply` calls `transport.sync`), where level changes follow at once. Moving clips without a restart is engine work that needs a hardware test, so it stays on the backlog.

Discussion 376 (macOS): MP3 files did not appear in Finder's Open With list, and choosing the app from All Applications started it without opening the file. Two causes. Only `.altaudio` was a registered file type, so the app is now also registered for wav, aif, aiff, mp3, flac, m4a, aac, ogg and opus, ranked Alternate so it shows in Open With but never takes over a type from the user's own player (on Windows this also adds it to Open With). And macOS gives Finder opens to an app as an event, not as arguments, which the app never listened for. The run loop now handles `RunEvent::Opened` on macOS (`commands::app::deliver_opened`): files that arrive before the interface has asked for its launch files wait for that first request, later ones go to the window as `open-paths`, so a double-click on a cold start and on a running app both open. The URL to path step is a tested function; the macOS event hook itself could not be run on the Linux workspace and needs a Mac to confirm.

## 2026-12-02: snap strength, handle reset, overlap mark (#382)

Three small asks from #382. Snap distance is now a saved setting (`snap.px`, 2 to 40 pixels, default 8), picked from a right-click menu on the Snapping button: Light 4, Normal 8, Strong 16, Very Strong 28. A double-click on a clip's level handle puts it back to 0 dB, and on a fade handle removes that fade and its curve, one undo step each (before this a double-click there opened the clip's file). Where another clip lies on a clip, a short red line runs along the top of the covered span; an overlap that both clips fade through is a crossfade, made on purpose, and is not marked. The store rules in Rust and the shared fixture carry `px` too.

Also from #382: Selected Clips mixdown export already existed as a scope in the Export dialog, but only File > Export > Session Mixdown reached it. File > Export > Selected Clips... (and the same entry in the Export Mixdown submenu of the lane right-click menu) now opens the dialog on that scope. No new shortcut.

## 2026-12-02: edit only a clip's part in the Waveform editor (#382)

Double-clicking a clip opened its whole source file, which for a clip trimmed from a long file is not what the person is after. New Clip > Edit Clip Part in Waveform Editor copies the part the clip plays, plus one second either side to trim into, to a "Clip Parts" folder beside the session (same copy code as Make Unique Copy), repoints that one clip at the copy in one undo step, opens the copy and selects the part. A Save in the Waveform editor then changes this clip and no other clip of the same file. Settings > Clips has "When I edit a clip in the Waveform editor, open only that clip's part" (`clipEditPart`, off by default, so double-click keeps opening the whole file until someone turns it on). A locked or backwards clip opens its whole file with a notice. A clip already playing its own part (a Clip Parts file no other clip uses) opens that file as it is, so copies do not pile up. Looped and stretched clips work, since the region is in source terms.
## 2026-12-02: clip edits during playback swap in, not restart (#388)

Moving, trimming, fading or muting a clip while playing used to restart the whole audio stream from the same spot, which is a gap you can hear. When only clips changed (same tracks, same routing, same MIDI, same sample rate and speed), `Transport::sync` now builds the new plan and hands it to the render thread, which swaps it in at the next block (`Renderer::set_plan`). A clip that did not change keeps its open reader and chain; one that changed reopens at the current spot. The change is heard after the already rendered half second, like chain edits. Anything else (track added, routing, MIDI, rate, speed, a chain with a new look-ahead) still restarts. Unit tests cover the swap; the audible result needs a hardware check on Windows.

## 2026-12-02: 0.72.0

Cut from main after #381 to #394. New: Edit Clip Part, Export Selected Clips, Spectrum Controls and Fire, Restore From Backup, Apply Voice Chain to Selected Area, snap strength, overlap mark. Fixed: clip edits while playing no longer restart the stream (#388), Remove Music console window and formats, the Waveform editor medium-zoom steps, `.ses` import, three open-a-file glitches including macOS Finder. Release notes in `docs/release-notes-0.72.0.md`.

## 2026-12-03: Rust port batch 52 (clip overlap marks and handle reset)

Two rules added in 0.72 now have a Rust copy: `src-tauri/src/clip_overlap.rs` (where clips on a track cover each other, with a crossfade left alone) and `clip_gain::handle_at_rest` (when a double-click on a clip's level or fade handle has nothing to do). Both are tested against shared fixtures, `shared-fixtures/clip-overlap.json` (new, seven cases) and a new `handleAtRest` list in `clip-gain.json`, read by vitest and by `src-tauri/tests/clip_gain_fixture.rs`. The Rust overlap rule takes each clip's length on the timeline from the caller instead of working it out from the media, so it holds only the rule. The TypeScript stays until the Rust interface replaces it. Also moved a misplaced doc comment in `clip-gain.ts`.

## 2026-12-03: Preview Voice Chain on Selected Area (0.73)

Effects > Spectrum > Preview Voice Chain on Selected Area (also in the Spectrum view's right-click menu, no new shortcut) plays the stretch around a Spectrum selection with the Voice Chain applied only inside the selected area, and the sound around it left as it is, two seconds before and after. It answers the in-context part of #359: Play Selected Area plays only the selected sound (with the chain, since 0.71), while this one lets the project lead hear the change among the surrounding audio before committing with Apply Voice Chain to Selected Area. It uses the same weighting as Apply (`dsp/spectral.rs::apply_inside`); the rendering was pulled out of `wave_spectral_chain` into `chain_in_mask`, so the preview and the apply cannot drift apart. The new command is `wave_spectral_preview`; the played file is temporary and nothing in the open file changes. `SpectralPlay` gained `start` so the playing line sits in the right place. Needs a hand check on real audio: this was built and type-checked, but not listened to. Clip effects in the Multitrack view (live) are still to do.

## 2026-12-03: Dropout indicator on the status bar (0.73)

The engine already counted buffers it could not fill (`underruns` in the transport status) but nothing showed it. The status bar now shows "Dropouts: N" in the warning colour while a playback has broken up, with a hover that names the usual causes (busy processor, heavy effect or plug-in, slow drive, small buffer) and where to change the buffer. The count is per playback: it is the engine's running count minus its value at the first reading after playback started from a stop, and a seek during playback keeps counting. It stays until the next start. Scope: playback only. Recording and disk dropouts have no counter in the core yet, so the planned short codes (CPU, plug-in, recording, disk) are not built; the engine cannot tell the causes apart today, so the hover says "common causes", not a diagnosis. Idea from AudiForm 2 v2.4.0, our own design. Needs a hand check on Windows with a deliberately heavy session.

## 2026-12-03: Presets for six more effects (0.73)

Delay and Echo, Chorus, Flanger, Phaser, Distortion and the Multiband Compressor had no built-in single-effect presets, so their preset menu was empty. Each now has four or five (about 28 in all), written for speech and podcast work first. They are in `BUILTIN_EFFECT_PRESETS` and in `src-tauri/data/effect-presets.json`, kept equal by the existing data test. The range test now has a table for each of the six effects, so a value outside the effect's real range fails. Multiband presets list every setting so one fully replaces another. Not listened to yet: the values come from the effects' ranges and common starting points, so the project lead should try each on a voice.

## 2026-12-03: Remove Music uses less memory and skips a copy for WAV files (0.73)

Two changes to the files version of Remove Music, both aimed at long episodes (a 78 minute stereo file is over 1.6 GB as float samples).
- **The separator reads a WAV straight into its left and right sides.** Before, it first read every sample into one interleaved list and then split that into two, so for a moment it held about twice the audio. Now the two sides are filled as the file is read, which halves that peak. The result is the same; the separator's tests plus a new 24-bit test pass (checked in a scratch crate, since the full separator build needs the graphics libraries).
- **A plain WAV goes in as it is.** If the chosen file is a mono or stereo WAV that has audio in it (`plain_wav`), the editor passes it to the separator directly and skips the "preparing" copy, which for a WAV master was a whole-file copy and the step you waited through. Every other format, and WAVs with more than two channels or a damaged header, are still copied to a plain WAV first. `run_separator` now takes the output folder explicitly (it was derived from the input's folder, which would have written next to the original). The original file is never changed or deleted: only the work folder is removed afterwards.
Not changed, on purpose: feeding the model in overlapping pieces (true streaming). It would cut memory further, but it changes how the model is fed, seams between pieces can change the sound, and it cannot be tested without the model and a graphics card. Needs the project lead on Windows with a long file to measure the gain. The clip version (Clip > Remove Music) is unchanged.

## 2026-12-03: View > Time Format > Timecode Rate
- The View menu now has a Timecode Rate submenu (24, 25, 30, 50, 60 frames a second) that sets the same `timecodeFps` setting as Settings, and switches the display to timecode. The menu item used to say "Timecode (30 fps)" whatever the rate was; it now says "Timecode". Reason: the rate was only reachable in Settings, and the label could be wrong. Drop-frame rates (29.97, 59.94) are not offered; they need their own counting rule and a fixture before they go in.

## 2026-12-03: Frequency masks on clips (Cached, step 1)
- A clip can carry a frequency mask: one or more boxes of time (session samples from the clip's left edge) and frequency (Hz). The clip's Voice Chain changes the sound only inside the boxes; the rest of the clip plays as it is. Stored as the optional clip field `spectral_mask` (`ClipMask` with `MaskBox` entries); old files open unchanged and an unmasked clip writes nothing.
- How it plays: the core runs the clip's chain over the clip's region once, blends the result in with `dsp::spectral::apply_inside` (the same rule as Apply Voice Chain to Selected Area), and keeps the result as a copy in the cache folder (`Masked`, `engine/clip_mask.rs`). The plan points the clip at that copy with an empty live chain. The copy's name comes from the file, the region, the boxes and the chain, so a change to any of them makes a new copy. Playback and mixdowns share the plan, so export sounds like playback.
- Why a cached copy and not a streaming mask: a live version needs a streaming STFT on every masked clip in the render thread, cannot be listened to in the cloud workspace, and risks dropouts. The cached copy costs nothing at playback, reuses a tested rule and leaves the original untouched. The cost is a short render wait after the mask or the chain changes. A Live mode may follow behind its own setting once the cached mode has been heard; the setting is not added before the mode exists, since Settings only lists what works.
- Edit: Clip > Mask to Frequency Range... (typed from, to, low and high) and Clip > Remove Mask. One undoable step each. The dialog renders the copy first (`clip_mask_prepare`), then applies the mask, so playback never waits for it. No new shortcuts.
- Limits of step 1: one clip at a time; mono and stereo files; a reversed, looped or stretched clip ignores its mask (the menu item says why); changing the clip's chain after masking renders a new copy at the next play, which can pause once for a long clip; no drawing on the clip yet; old copies stay in the cache folder until the cache is cleared. Not listened to on real audio: needs the project lead on Windows.

## 2026-12-03: Effect search also matches the family
- The Add effect search box (Voice Chain slot menus) matched an effect's name or a plug-in's maker only. It now matches the family too, so "reverb" finds every effect in that family and "dynamics" finds the ones under Dynamics even when the word is not in the name. Idea checked against AudiForm 2's release notes (search by name, maker or category); the box itself was already built. Test added in `slot-drag.test.ts`.

## 2026-12-03: Unfold Layers

- A track with overlapping clips gets an LY key in its header. It shows each layer in a band of its own (`clip-layers.ts`: clips are placed in stacking order, each in the first band where it does not overlap one already placed, so clips that never overlap share the top band). It is a view only: nothing is saved in the session, the state lives in the editor store and is not kept between runs.
- In an unfolded track the hit tests work inside the clip's band, so trims, fades, the level handle and envelopes all work as in a normal lane, just shorter. Dragging one clip up or down into another band restacks it (down is toward the front, up toward the back) as part of the same undoable move.
- Not seen on screen from here: needs a Windows look for band heights, the band lines and the drag feel.
## 2026-12-03: record-over silence and guide sections

- A punch-in that replaces audio now silences the armed tracks' clips from the punch point until recording stops (`engine::plan::set_record_silence`, applied when the plan is built, so it needs no change to the real-time thread). The pre-roll still plays the old audio. It is cleared on stop and on a failed start. Only the clip length is cut, so fades and effects tails behave as for a shorter clip. Not tested by ear here: needs a Windows hand-test.
- The User Guide gained sections on overlapping clips and on masking a clip to a frequency range.

## 2026-12-03: 0.73.0 bump and release notes

- Version bump to 0.73.0, release notes and hand-test page. Covers #397 to #407. Enhancement models (if the listening test favours one) go to a later 0.73.x. The release is built and published by the project lead.

## 2026-12-03: typed playhead time, and the L R M group

- Clicking the position clock now opens a field to type a time (Enter jumps and clamps to the end, Escape cancels, a bad entry turns the field red and keeps editing). The format cycle that a click used to do moved to a right-click menu on the clock, which lists the five formats with the current one checked. No new keyboard shortcut. The reading rule is `parseTime` (TypeScript) with a Rust copy `time_entry.rs`, both against `shared-fixtures/time-entry.json` (28 cases). Inner minutes and seconds must be under 60 and frames under the frame rate, so a typo is refused, not guessed at. Bars and beats cannot be typed yet (a plain number there means seconds).
- L, R and M sit in a group with a speaker icon, are outlined while any is on, and grey out when idle or for a one-channel file in the Waveform editor. A key that is on stays clickable so it can always be turned off. The Multitrack editor treats the mix as stereo, so only idle greys them there.
- Reframed from "like another editor does it" to the function above, per the naming and legal rules. Not seen on screen from here.
## 2026-12-03: Rust port batch 54 (preset picker)

- The searchable preset picker's rules (`filter_groups`, `flat_names`, `columns_for`, `move_highlight`, `keep_highlight`) have a Rust copy in `preset_picker.rs`, tested against `shared-fixtures/preset-picker.json` on both sides (7 filter, 7 column, 9 move and 5 keep cases). The Rust test sits in `app_rules_fixture.rs`.
## 2026-12-03: Rust port batch 53 (Unfold Layers band rule)

- The band rule behind Unfold Layers (`place_in_bands`, `row_at_y`) has a Rust copy in `clip_layers.rs`. TypeScript got `placeInBands` (the rule on its own, from each clip's start and length) so both sides read `shared-fixtures/clip-layers.json` (8 band cases, 9 row-at-y cases). The Rust test sits in `clip_gain_fixture.rs` to keep the number of test binaries down.

## 2026-12-03: Dean's Spectrum and Follow items (#359)

- Moving a Spectrum Box keeps its on-screen height. On a non-log frequency view the box is moved by pixels and converted back to the edit axis (`moveBox`), and stops at the view's top and bottom instead of squashing.
- Follow in the Waveform editor cycles Follow (pages at the edge), Follow Smooth (the view holds until the playhead reaches the middle, then scrolls with it) and off. `followSmooth` is saved with the other editor settings. The rule is `smoothScroll` in `follow.ts`.
- The Spectrum fetches a strip half a view wider on each side and fetches again only when the view nears the strip's edge or the zoom, size or settings change. Paging during playback and dragging the slider stay on drawn pixels. Not timed on a long file here; needs a Windows check.

## 2026-12-03: Close prompt and snapping strength in the menu (#359)

- The close question for a session on its own is Save, Don't Save and Cancel. Save All and Don't Save Any are offered only when more than one audio file has unsaved edits (`offerSaveAll` in `close-prompt.ts`). The dialog is wider and its buttons wrap and keep their text on one line, so long labels no longer spill out.
- Snapping strength (Light, Normal, Strong, Very Strong) is also in Edit > Snapping, as four checked items that follow Snap On. It was only in the Snapping button's right-click menu before, which Dean could not find.

## 2026-12-03: 0.73.2 and a pause for bugs

- Version bump to 0.73.2, release notes and hand-test page. Covers #410 to #413 and #415. There was no published 0.73.1. The release is built and published by the project lead.
- The project lead paused new work after this release: bugs only until the usage reset. No 0.73.5 features and no new Rust conversions until then.

## 2026-12-03: Setting to skip the Re-encode the MP3 question (#414)

- Edit > Settings > Autosave (next to Ask before Save writes over the original) has a new tick, Ask before Save encodes an MP3 again. It is on by default, so the warning stays unless someone turns it off. `askBeforeReencode` has a Rust copy in `settings_clean.rs` and is in both settings fixtures. Not tried on Windows. Settings search was not built: it needs an index of every setting's text per page, which is a bigger change than this one.
## 2026-12-03: Spectrum fetch no longer starves during smooth scroll (#359)

- Dean still saw the Spectrum blank for seconds during Follow Smooth in 0.73.2. Cause: the fetch waited 90 ms after the last view change and restarted that wait on every scroll step, and a finished fetch was dropped if the view had moved. Smooth scrolling changes the view every frame, so no fetch ever landed. Now one fetch runs at a time, its result is kept unless the zoom or settings changed, and the view is checked again when it lands. Not timed here; the project lead says the Spectrum should feel almost instant, so the cost of one fetch is the next thing to look at if it is still slow.

## 2026-12-03: L and R play the side they name (#359)

- Dean read the L and R keys as "play left" and "play right", and the old behaviour (L mutes the left side, so you hear the right) looked swapped to him. The project lead decided they should work as people expect. L now plays the left side only and R the right side only, on both speakers; clicking the lit one brings both back. The engine still takes two mutes underneath, so nothing changed there. `soloSide` in `mono-check.ts` is the rule the keys show.

## 2026-12-03: 0.73.3

- Version bump to 0.73.3, release notes and hand-test page. Covers #417 (Spectrum fetch no longer starves during Follow Smooth), #418 (setting to skip the Re-encode the MP3 question, #414) and #419 (L and R play the side they name). Bugs and small settings only; the Music Remover model plan stays in the backlog until the reset. The release is built and published by the project lead.

## 2026-12-03: Demucs licence wording

- The Remove Music dialog, the guide and the 0.70.8 notes said the authors call the Demucs model "research use only". The fork's README says the weights' licence "is not clear" (MUSDB contains some research-only music) and the author's issue #327 reply says "scientific purposes". Wording now follows those two sources. The dialog already had an Open Download Page button, so no new link. The six-source Demucs variant is never offered. Approved by the project lead, 2026-12-03.

## 2026-12-03: Music Remover window lists its models

- The Remove Music dialog now draws a card per model from `SEPARATOR_MODELS` in `src/app/music-remover.ts`: name, size, what it splits into, who made it, the licence in plain words, whether its file is in place, and the Open Download Page and Choose File buttons. The licence stays visible after the file is in place. Only Demucs is listed. The bundled MRX model and a real picker wait for the listening test on the MWIRE clips (see the backlog doc); when MRX is built it is one more entry in the list. Nothing about how the separator runs changed.

## 2026-12-03: Settings search (#414)

- A search box tops the Settings page list. The index is not a list kept by hand: `src/app/settings/search.ts` reads the text each page shows from the dialog's own markup (and `BackupPage.svelte`), so a new setting is found as soon as it is on a page. Words are all required, case does not matter, and the page name counts. Matches are painted on the opened page with the browser's text highlight where it has one (Chromium and WebView2 do). Limit: text that comes from data rather than markup (the color names on Appearance, device names) is not searched. No new keyboard shortcut: Escape clears the box, then closes the dialog as before. Not tried on Windows.

## 2026-12-03: Spectrum columns run on several threads

- The project lead says the Spectrum should feel almost instant. Each column of the picture is its own transform (up to 2048 columns of up to 4096 samples per fetch), done one after another on one thread. `spectrogram_rows` now splits the columns across the machine's cores (at least 96 columns per thread, so a narrow view stays on one). Same bytes out; a test checks the threaded picture against single-column strips. Not timed on the project lead's PC: this workspace has two cores. Cost not yet looked at: the render of the strip (`render` in `commands/spectral.rs`) and file decode, which still run on one thread.

## 2026-12-03: 0.73.4

- Version bump to 0.73.4, release notes and hand-test page. Covers #422 (Spectrum columns on several threads), #423 (Settings search, #414) and #424 (Remove Music model card). Not in it: Convert Sample Type in place and HE-AAC v2 (not safe to build without Windows to test on), the bundled MRX model and model picker (waits for the listening test). The release is built and published by the project lead.

## 2026-12-04: Canvases keep their surface while the view scrolls (#426)

- Garretiko reports flicker with Follow Smooth on Linux Mint (AMD graphics, 0.73.4). The Waveform editor's waveform and ruler, the Multitrack ruler and the overview strip set `canvas.width` and `canvas.height` in every redraw. Setting either throws away the canvas's drawing surface and makes a new one, once per scroll step, which is the likely cause of the flicker (the web view on Linux draws canvases differently from the one on Windows). `prepareCanvas` in `src/panels/editor/canvas-size.ts` sets the size only when it changes, then clears and scales as before. Not reproduced here (no display on Linux in this workspace), so the reporter is asked to try the next build. If the flicker stays, the next suspect is redrawing every layer on each scroll step, and the playhead being placed separately from the waveform. Other canvases (Libraries, Phase wheel) were left alone: they do not redraw while scrolling.

## 2026-12-04: AI before 1.0 when it fills a need

- The project lead widened the AI rule in CLAUDE.md. Before: AI came before 1.0 only if it ran offline from a model bundled with the app. Now: local AI may come before 1.0 when it fills a need somewhere in the editing process, either bundled small or as a separate helper with a user-picked model file (off by default when not bundled). Outside calls are still after 1.0, and the privacy rules are unchanged (no accounts, no telemetry; the only network use is the update check). What is checked and credited in `ATTRIBUTION.md` is the licence of the program that runs the model, not the training data, which is a gray area on nearly every model (project lead, 2026-12-03 and 2026-12-04). Voice restoration (ClearerVoice, then Resemble Enhance, then a mix of the denoised original, as in CrispVoice) is noted for later; nothing is built and the round 3 listening test has not been run. No new code with this entry.

## 2026-12-04: One Remove Music window, models in Settings

- The project lead asked for model set-up to move out of the prompt, and for one menu item instead of two. Clip > Remove Music is now the only entry. File > Remove Music from Files and its action are removed. The window has a Source choice (selected clips or files from disk); with no clips selected it opens on files. Model cards, download page and file picking moved to Settings > Music Remover (`MusicRemoverPage.svelte`, in the Settings search index). The window shows the model in place and a link to Settings; with no model it says so and opens Settings on that page. Only Demucs exists, so the card list is still one entry. A timeline panel version stays a later item. The bundled model (MRX) waits for the listening test. Version bump to 0.73.5 with #427 (canvas flicker, #426).

## 2026-12-04: Waveform double buffer and read-ahead (#426 again)

- Garretiko still saw the Follow Smooth flicker in 0.73.5, so the canvas size was not the (only) cause. Without a Linux screen to test, two changes that remove the places the picture could change between frames. 1) The waveform is drawn on an off-screen canvas and copied to the visible one in one step (`presentCanvas`, composite `copy`), so the visible canvas never holds a cleared or half-drawn frame. 2) At deep zoom the exact samples are now read ahead when the view comes within half a view of the edge of what is loaded, with one read in flight per file. Before, the view could leave the loaded stretch while scrolling and fall back to the coarse bar drawing until the read finished, then switch back, which is a flicker with Follow Smooth. Also the Linux guide section (WebKitGTK switches, X11 or Wayland) and a Linux details field in the bug form (distribution and version, session, WebKitGTK version, graphics, install method). The project lead's rule: reports always ask for the OS version and the options people use. Not verified on Linux; the reporter is asked to retest. No version bump yet.

## 2026-12-04: Pre-drawn waveform, Spectrum picture cache, GPU drawing on Linux, 0.73.6

- The project lead asked for: waveform and Spectrum drawn ahead off screen so zooming and scrolling are ready; rendering on the graphics card and not software only; and executables for every operating system on every release. Built: the waveform's grid and peaks are drawn once into a content canvas two views wide (half a view of margin on each side) and scrolling copies from it; it is redrawn when the audio, zoom, theme, selection preview, time format or pixel density changes, or when the view leaves it. The playhead, selection, markers, past-the-end shade, live take and level scale are drawn per frame on top. The Spectrum keeps its colored picture per image and per palette and draws off screen. The Multitrack lane canvas draws off screen and no longer resizes on every redraw (the same cause as #426). Linux: the WebKitGTK view is set to always use hardware acceleration at start (`src/linux_graphics.rs`; `ALTERED_SOFTWARE_DRAWING=1` restores the system's choice). Risk: on some drivers always-on acceleration is the thing that glitches; the env var and WebKitGTK's own switches are the way out, and the guide lists them. Windows (WebView2) and macOS (WKWebView) already draw on the graphics card.
- Not built yet: drawing the whole file's waveform and Spectrum at several zoom levels ahead of time (a tile cache), which needs a memory budget; the whole-file Spectrum plan stands.
- Release rule from the project lead: every release has Windows, Linux, macOS Apple silicon and macOS Intel builds. 0.73.5's Apple silicon job was cancelled by the runner after 15 minutes and was re-run. A release is not called done until all four are on the draft. Version bump to 0.73.6.
- The Release workflow's last step used `gh release create`, which does nothing useful when the release already exists. After 0.73.5's Apple silicon job was re-run, its files stayed off the published release. The step now uploads to an existing release with `--clobber` (files, `latest.json` and `SHA256SUMS`), so a re-run of a failed build job fills the release in. 0.73.5's Apple silicon build is the `macos` artifact of run 47373507079; the sandbox cannot download artifacts, so it has to be attached by hand or by running the Release workflow for 0.73.5 again with this step in place.

## 2026-12-04: Whole-file Spectrum overview and a memory budget, 0.73.7

- The project lead wants the waveform and Spectrum to appear instantly, with nothing visibly happening behind the scenes, using memory sensibly and freeing what has not been used lately. Built the whole-file Spectrum plan: `spectrum-overview.ts` builds the file's Spectrum in the background, one chunk of 1024 columns per request through the existing `wave_spectrogram` command, nearest the view first, paused while the view scrolls or fetches its own strip. Columns are 512 samples wide (about 10 ms at 48 kHz) and 256 rows; a longer file gets coarser columns so one overview takes at most 40% of the 320 MB budget. The overview is drawn under the strip, so what is on screen is never blank, and at a wide zoom (a pixel at least a column) it is the only thing drawn and no strip is fetched. Its colored picture is made per chunk for the 16 chunks nearest the view only, so the colored copies do not multiply memory. After an edit the overview is rebuilt once things have been quiet for 1.2 s; the strip keeps the view exact meanwhile.
- Memory: overviews live in `OverviewCache` (least recently used first over budget, anything unused for 10 minutes dropped, the one in use never dropped, a once-a-minute sweep that stops when nothing is left). `PeakStore` gained the same kind of release for waveform peaks (10 minutes idle, or over 256 MB among files idle for a minute); released peaks reload from the disk cache. Both limits are constants for now; a setting is a possible later step. Not done: pre-drawn waveform at several zoom levels (the 0.73.6 content picture covers scrolling; peaks are already instant once loaded), and an on-disk copy of the Spectrum overview (RAM only for now, because the compute is multi-threaded and cheap next to decoding; revisit if the project lead's files show otherwise). GPU: the colored pictures are canvases, which the browser keeps on the graphics card when it can.
- Not verified on a real computer: speed, and how the memory settles. The hand test asks for both.

## 2026-12-04: Waveform picture as a slid layer, 0.73.7 (#426)

- The reporter on X11 with WebKitGTK 2.52.6 sees the whole waveform flicker only under Follow Smooth, with the ruler, scale and playhead steady, and neither WebKit switch helps. The ruler is cleared and redrawn every frame and is steady, so the cost is the large waveform canvas being redrawn and re-copied every frame. The waveform picture (grid and peaks, two views wide) now lives on its own canvas under a transparent overlay canvas and is moved with a CSS `translate3d`, rounded to a device pixel (`contentOffset` in `follow.ts`). The overlay still draws selection, markers, the live take, the past-end shade, the playhead and the level scale each frame. Not verified on Linux; the hand test and the issue ask for a retest.

## 2026-12-04: Follow Smooth at a deep zoom, 0.73.8 (#426)

- 0.73.7 did not fix it on Windows 10 (and Linux was not reported yet). New detail from the reporter: the lag gets worse the more he zooms in, a "stop and go" at eight zoom steps on a three-minute file. Reading the draw path: at a deep zoom the waveform is drawn from exact samples, and `needFrames` read a new stretch every half view of scrolling, which is many times a second there, and each read replaced `exact`, which was part of the content cache signature, so every read redrew the whole picture. Changes: reads are nine views wide (capped at 1.5 million frames) and start three views behind, with the next read at one view from an edge; the signature uses `exactTick`, bumped only when a read lands that a drawn picture was waiting for; the content picture is three views wide, capped at 8192 device pixels, and placed mostly ahead of the scroll direction (`contentPlan`); the sample line is drawn without per-sample allocations and with a constant gain for pieces with no envelope or fades.
- Still a guess: no profile from a real screen. The release notes name the Spectrum strip as the next place to look if the stall stays.

## 2026-12-05: Insert menu names its modes (#434)

- A user dropped many files and got them on separate tracks, then found the one-track choice only in Settings > General. The Files panel's Insert into Multitrack item followed that setting without saying so. `placeOps` and `placeFiles` now take the mode: "At the Playhead on the Selected Track" became "One After Another on the Selected Track" (always one track), a new `files.insert-each-track` ("Each on Its Own Track, From the Playhead") uses the side-by-side placement, and As New Tracks is unchanged. Drag and drop still follows the setting. The reporter's other uses (joining Mumble or field-recorder files, then splitting channels) are covered by the one-track choice plus Merge Clips; a silence-trimming join is not built.
## 2026-12-05: AudiForm 2.5.2 intake, and Stop recording off the window thread

- Checked the 2.5.2 notes (pasted by the project lead; ideas only) against the tree. Already built: Interface size (Settings > Appearance, `textSize`), snapping options (`SnapSettings`: clips, playhead, markers, ruler, strength), History click to jump (`jumpTo`), double-click a fade or level handle to reset it (`onLaneDouble`), Select All in the Files panel, punch-in with a time selection and record-over silence.
- Fixed: `record_stop` was a plain command, which Tauri runs on the window's thread, so finishing a long take froze the window. It is now `async`, which runs it on the worker pool. The take is still finished before the call returns (a worker waits, not the window). Not tried with a microphone.
- Not built, with reasons: punch with R during a take (R is the Razor tool here and new shortcuts need the project lead's approval; the idea, arming a track mid-take so it joins the running take, needs engine work and a microphone to test); dragging a spectral selection to move it (visual work to check by eye); more separation models (Duet, Karaoke, Dereverb, Aspiration, Crowd, Guitar): they follow the Remove Music pattern of a user-picked model file, so they wait for the listening test and the model licence check; first tour page theme picker (no tour); metronome row zoom and scroll sync; fixes for a clip dragged during playback and per-frame panel redraws not checked yet.


## 2026-12-05: First minute of a file is ready before you scrub it

- Project lead, 2026-12-05: the waveform and Spectrum should be drawn instantly for the first so many seconds after a file loads, so scrubbing there never waits or draws. There is no timing reference for the lag, so this is built as a guarantee, not a measured fix.
- Spectrum: the overview builds the opening 90 seconds (`HEAD_SECONDS`) first, in order, and those chunks no longer wait for the view to be still. The rest follows nearest the view as before (`buildOrder` takes the head length). Files under about 93 minutes already get the finest overview column width, so the head being ready means no strip fetch there.
- Waveform editor: the first 1,000,000 frames of the file are read as soon as it opens, so zooming to samples and scrubbing the start needs no read.
- Same day: both separators are to be pure Rust; MDX-Net is to be built in, and the licence checked is the one of the program that runs the model, not the weights (per the 2026-12-04 rule). Not built yet: needs a real MDX-Net file to test against. Translations (Slovak, from a community member) are welcome as a feature with their own settings section; not started, watch the issues.

## 2026-12-05: Rust port batch 55 (Follow and waveform content picture rules)

- The Follow Playhead rules and the waveform content-picture rules (`followEffect`, `maxScroll`, `smoothScroll`, `contentOffset`, `contentPlan`) have a Rust copy in `follow_rules.rs`, tested against `shared-fixtures/follow.json` on both sides. The fixture was made from the TypeScript functions, so the two agree by construction. The Rust test sits in `clip_gain_fixture.rs`. JavaScript's `Math.round` (halves go up) is copied exactly.
- Project lead, 2026-12-05: every open fix must be in the next release; the other music separation model and its on/off toggle ship with it; both separators are to run natively in Rust. Issue replies and closing wait until the release is out. Not built yet: the second model and toggle, native port of both separators.

## 2026-12-05: MDX-Net engine in pure Rust (second Music Remover engine, first part)

- The separator has a second mode, `--arch mdx`. `onnx.rs` reads the parts of an ONNX file the model uses (operations, attributes, weights). `mdx.rs` runs the network (convolutions, batch normalisation, matrix products, transposed convolutions) on the burn backend the Demucs engine uses, with our own segmenting and Fourier transform (`rustfft`). No ONNX runtime, no Python.
- Model: UVR-MDX-NET-Voc_FT from UVR's own release page; settings (n_fft 7680, hop 1024, 3072 bins, 256 frames, compensation 1.021) from UVR's model list, found by UVR's file hash.
- Checked against a numpy and onnxruntime version of the same pipeline on an 8-second clip of MWIRE-Outro: the Rust voice matches to 127 dB signal-to-error (largest sample difference 7e-7). The processor-only build took 3.5 minutes for 8 seconds; the graphics-card build is the one users get.
- Not done yet: the Remove Music window and Settings toggle between engines, resampling to 44.1 kHz before the helper (it refuses other rates), bundling the model file in the installer (about 67 MB), a listening check on the project lead's PC, and the hand test.

## 2026-12-05: MDX-Net engine choice, 44.1 kHz handling and the built-in model

- Settings > Music Remover lists both models with a "Use this model" choice (setting `musicRemoverEngine`, default MDX-Net). The Remove Music window has the same choice in a Model list, and says when the chosen model has no file yet. Both engines go through the same command with an `engine` argument; the helper gets `--arch`.
- The MDX-Net model is looked for first in a `models` folder next to the editor (where the installer puts it), then in the app's own models folder (a copy the person picked). A picked file is checked (an .onnx file of a believable size).
- The helper now takes any sample rate for MDX-Net: it converts to 44.1 kHz with rubato (the same crates the editor uses) and converts the voice and music back, so the files keep the recording's rate. The round trip is within half a sample of the original, which is the rounding of the filter delay.
- The Windows release job fetches UVR-MDX-NET-Voc_FT.onnx from UVR's public release, checks its SHA-256, and puts it in the installer and the portable zip. If the fetch fails the release still ships and the window asks for the file like Demucs does. Decided on the licence of the program that runs the model (project lead, 2026-12-04).
- Not done: the Linux and macOS release jobs do not ship the separator at all yet, so Remove Music is Windows only in every release so far. Listening check on voice output is the project lead's.

## 2026-12-05: Audio added to a session stays where it is by default

- The "Copy into the session folder?" window no longer appears by default. Settings > Session Media now defaults to "Leave them where they are" (setting `copyMedia` is `never`). The other two choices are "Ask me each time, so I can decide for each session" and "Copy them into the session folder". Saved settings keep whatever the person chose before; only the default changed (project lead, 2026-12-05).

## 2026-12-06: Remove Music ships on every platform

Anything built for one system is built for all (project lead). The Linux, macOS Apple silicon and macOS Intel release jobs now build the separator and fetch the built-in MDX-Net model through one shared step (`.github/actions/music-remover-bundle`), with the same hash check the Windows job uses. A failed part leaves that part out and the build goes on. The editor looks for the separator and the models folder next to its own file (Windows), in `Contents/Resources` (macOS app) and in `lib/Altered Audio Editor` beside `bin` (Linux AppImage and deb). Not tried on real Linux or macOS hardware yet; those builds stay experimental.

## 2026-12-06: 0.74.0 content

0.74.0 rolls up the unreleased 0.73.8 work and the 2026-12-05 work: the MDX-Net engine and engine choice, Remove Music in every build, Normalize to peak, RMS or loudness with per-side leveling, the RMS overlay and the Voice Chain shown in the waveform (#443), the playhead as a moving element (#426, stays open until the reporters confirm), the Batch Convert fixes (#437, #438, #439), the Insert menu (#434) and the Session Media default of leaving files where they are. Not released until the project lead says go.

## 2026-12-06: Video and playback lag, measured (follow-up to #426)

Reports on 0.74.0: the playhead lag is smaller but not gone, the waveform still flickers a little, a 25 fps video shows at about 5 fps while the Multitrack plays, and an error "drawImage ... canvas with a width or height of 0" shows in the status bar. What was done:

- **Video read-ahead.** The decoder thread now decodes the next picture while nobody is waiting, so a request for the next frame only scales and sends it. Timed on a 1080p 25 fps clip with the built-in decoder, with 25 ms between requests (the window receiving and drawing a picture): 49 ms to answer at full size and 40 ms at 1280 wide before, 21 ms and 13 ms after. The system decoders share the same loop but were not timed, because the Media Foundation and AVFoundation paths cannot run in the Linux workspace. Cost: one raw picture held in memory (8 MB at 1080p).
- **Fewer copies in the window.** A picture is no longer copied again when it is read out of the bytes sent by the core.
- **Zero-size canvas.** Drawing a canvas with no width or height throws. The off-screen picture and the spectrogram pictures are now skipped when they have no size (a collapsed pane, an empty chunk).
- **Help > Show Log.** Lists every error since the app started (the bug report still keeps the newest twenty) and, only while audio plays or records, how the window and video kept up: window stalls over 100 ms, long tasks, how long each video picture took from asking to showing, and how long the waveform and spectrogram took to draw. Memory only, nothing sent. Copy puts it on the clipboard. The point is that the next report about lag carries numbers from the machine that lags.

Not done: a headless frame-capture test of the Waveform view. It needs a mocked core for the whole app and was not built. The log is the way to get real numbers instead.

## 2026-12-06: 0.74.1 speed work for #426

Two more measured speedups after the 0.74.0 reports. The video scaler sums each source row once per column instead of once per output pixel, with a fast path when no shrinking is needed. It is tested pixel for pixel against the old careful version, which stays as the fallback for short buffers and as the test reference. Theme colors for the Waveform and Spectrum draw code are read through a one-second cache that clears on a theme change. #426 stays open until the reporters confirm on Windows, where the Media Foundation path could not be timed here. Not released until the project lead says go.

2026-12-06, later: the project lead asked for near-instant video, Waveform and Spectrum, not just faster. Video: the decoder keeps a line of about a second of pictures, scaled to the last width asked for and capped at 48 MB; a different width or a miss clears it. Spectrum: strips on a grid one view wide (three wide each) with the neighbors fetched while idle and kept (up to 14). Waveform: the front layer is not redrawn on a scroll when it holds only the level scale. Timing on Windows still needs the project lead's PC (Help > Show Log).

## 2026-12-06: waveform columns on a fixed grid (#426)

A reporter showed that the waveform outline changes between frames while playing (gaps appear and vanish). Cause: the content picture started at `scroll - room * behind`, an arbitrary sample, so each redraw cut the audio into pixel columns at different places. The start is now rounded down to a multiple of the samples per pixel, so a column always holds the same stretch of audio however often the picture is drawn. Test in `follow.test.ts`. Not timed or watched on a real screen here.

## 2026-12-06: 0.74.2 content

A patch for #426: the waveform picture's columns sit on a fixed grid (see the entry above). #426 stays open until the reporters confirm. Not released until the project lead says go.

## 2026-12-06: Editor tab title follows the open file (#456)

Close Audio File cleared the open file but only the edit list and the session notified the tab title, so the old name stayed until a second close. The title now also updates when the open file changes. No test: the title is set in `App.svelte`, which has no test harness; checked by type check and the existing suite.

## 2026-12-06: Multitrack playback no longer redraws the lanes

- The playhead in the lanes and on the ruler is now a moving element (moved by the graphics card), not part of the lane and ruler pictures. During playback nothing redraws each frame.
- Each lane draws with its scroll rounded to a whole pixel column, so a column always holds the same stretch of audio and a sub-pixel scroll does not redraw the lane.
- Reason: lanes and the ruler were redrawn on every playhead move, the same cost that caused the Waveform stutter. Not tested on Windows from here; the Show Log timings will show it.

## 2026-12-06: a view change is not new audio (#426, from the 0.74.2 logs)

Logs from two testers on 0.74.2 showed the waveform picture drawn 20 to 30 times a second (average 12 ms each) and stalls up to 590 ms with the Spectrum open. Cause: a scroll, zoom or playhead step makes a new session object (`setView` copies it), and the Waveform's redraw signature, the Spectrum overview key and the strip cache I added in 0.74.1 all compared the session object itself. Every scroll step so looked like new audio: the picture slid by the graphics card was drawn again each frame, and the overview and strips were thrown away or restarted. They now compare the tracks and media (`sameAudio`), which every edit changes and a view change does not. Also: the picture's start moves in steps of whole device pixels (4 pixels at 125%, 10 at 110%), because the soft shimmer that testers saw at 110% and 125% came from redraws landing columns on fractional device pixels. Not watched on a real screen here. #426 stays open.

## 2026-12-06: Follow Smooth in Multitrack (#426 request)

A reporter asked for the Follow / Follow Smooth switch in Multitrack. The button now cycles Off, Follow, Follow Smooth, Off, like the Waveform editor's, and shares its setting. Follow Smooth reuses `smoothScroll` (the view stays put until the playhead reaches the middle, then scrolls with it), limited to the end of the content. No new keyboard shortcut. Not watched on a real screen here.

## 2026-12-06: 0.74.3 diagnostics and the overview strip

- The overview strip drew again on every playhead step and every view change. It now draws only when the tracks, the rate, the width or the theme change, and the playhead is a moving element.
- Show Log gains draw timings for the lanes, ruler, overview strip and Spectrum colors, so a report of stutter says which picture is slow.
- Reason: after 0.74.2 the Waveform and Spectrum causes were found by their timings. Multitrack and the strip had none, so a stall there could not be traced.

## 2026-12-06: Spectrum strips load in the playing direction; long tasks say what ran inside them

- A synthetic 54 minute MP3 (`examples/bench_strip.rs`) reads a 6 s stretch in about 60 ms at any depth in the file (164 ms for the first seek), so reading deep into a large file is not what makes the Spectrum fill slowly.
- The view did wait on whatever strip was already being made, and it made the strips behind the view as often as the ones ahead. Now up to two strips are made at once, the one the view is on is never held behind a strip made in advance, and the strips ahead in the direction of travel come first.
- Show Log's note for a slow task now lists the timed drawings that ran inside it, or says none did. The 110 to 125 ms stalls every 10 s in the 0.74.3 report have no known cause yet; this tells us whether drawing is involved.

## 2026-12-06: 0.74.4

- Content: Open Recent grouping, the first of several opened files opens in the Waveform, Spectrum strips load ahead in the direction of travel, slow-task notes in Show Log. Details are in the entries above.

## 2026-12-06: Classic theme, theme files, Settings regrouped, Update window with a picture per change

- Classic is a third theme, chosen in Settings only. It is the darker look the old Panel brightness option gave, now a theme of its own. The tool strip icons and View > Theme still show Light, Sync with System and Dark. Older settings files that had the darker panels become Classic when they load. This replaces the 2026-11-20 rule of no other named themes, at the project lead's request (2026-12-06). Dark stays the default and Light stays as tuned.
- Classic uses our own palette. It is not sampled from any other product's screen. A person who wants another look makes it with the color pickers and can share it.
- Custom themes: the color pickers on the Appearance page already set colors on top of any theme. Export Theme and Import Theme save and load them as a small `.altheme` file (JSON, `format` `altaudio.theme`). Import keeps only plain `#rrggbb` colors, a known spectrogram scheme and a known base theme, so a hand-edited file cannot do more than set colors.
- Settings pages: Automation (notes only) is gone, Markers and Clips are part of Multitrack, the Amp Model option sits on Effects, Time Display follows Appearance, and the explanatory notes are shorter.
- Update window: changes are listed on the left, tagged Fixed, New, Changed or Under the hood from the release notes' headings, and the one picked shows a small drawn icon and its full line on the right. Notes with no bullets show as plain text as before.
- Reason: the Settings pages had grown by feature, one held nothing to set, and the update window showed a wall of text.

## 2026-12-07: Three more colors in Settings (#469)

- Settings > Appearance gains Waveform editor background, Selected area background and Waveform in selected area. They are settings only, empty by default, and each falls back to the theme. Export Theme and Import Theme carry them.
- The selected stretch is drawn in the picture behind the playhead, clipped to the selection, so its own background and waveform color replace the first drawing there. With a selected area background set, the white wash over the selection is not drawn. The picture is made again when the selection moves, and only when one of these colors is set.

## 2026-12-06: Layout is written before the window closes (#470)

- The dock layout was saved 400 ms after a change and never on exit, so closing the window right after a change could lose it. Closing now writes the layout and waits for it, as it already did for preferences.
- #470 (Linux Mint, AppImage, 0.74.3) says even a saved workspace comes back as Default. Reading the code found no other cause, and the Rust storage round-trips in tests. The reporter is asked for the saved workspace file, which settles whether the write or the read is failing.

## 2026-12-07: 0.74.5

- Carries the three Waveform editor colors (#469) and the layout write on close (#470). #470 stays open until the reporter confirms, since the cause of a layout that comes back as Default after a quiet close is still unknown.

## 2026-12-07: Rust copy of the Mask to Frequency Range box rules (port batch 56)

- `src-tauri/src/clip_mask.rs` copies `clip-mask.ts` (typed seconds and Hz to a valid box, the box back to typed values, and the one line the dialog shows), checked against `shared-fixtures/clip-mask.json` by both test suites. The fixture has 216 cases across three sample rates and clip lengths, written from the TypeScript.
- JavaScript rounding and `toFixed` come from `js_compat`. serde_json can read a number one step off in the last digit, so the Rust test compares derived seconds with a 1e-9 tolerance and everything else exactly.
- Not used by the app yet, as with the other copies; the interface still calls the TypeScript.

## 2026-12-07: Exports write to a temporary file first

- `export::encode::Writer` now creates `name.ext.part` beside the destination and renames it over the destination in `finish`. A writer dropped before `finish` (an error, a cancelled export) removes the part file and leaves any old file alone. This covers mixdown, stems, selections and Batch Convert, which all use the writer.
- Reason: encoders wrote straight to the final path, so a failure part way left a half file in place of a good one. Session saves, backups and Batch Convert already used a temporary name. A part file left by a crash is not cleaned up at launch yet.

## 2026-12-07: 0.74.6

Layout held while the window resizes (0.74.6, for #470): the window is put back to its saved size shortly after start, and the dock is built at the starting size. Layout changes during that resize could be saved over the person's arrangement. Saves are now held until the window is at its final size, then the saved layout is applied again. Not reproduced on a real machine, so this is a likely cause, not a confirmed one.

- Carries the update window fix (#475), exports written to a temporary file first (#476) and the Rust mask box copy (#477).


## 2026-12-07: Step 2 window spike started

`native-window-spike/` is a separate program (own workspace, own workflow) with a winit window, a wgpu waveform drawn on the GPU and, on Windows, a transparent child web view strip. It answers the step 2 questions in `docs/native-rendering-plan.md`. It is not in the app build. The project lead runs it on his PC and sends back the log. Crates: winit 0.30, wgpu 24, wry 0.51, pollster, bytemuck (licences to be credited in ATTRIBUTION.md if the spike is kept).

## 2026-12-07: Leftover export temp files are removed at launch

Exports write to a `.part` file first (0.74.6). If the app dies mid export, that file stayed. Each open `.part` path is now noted in `export-parts.txt` in the config folder and dropped when the file is moved into place or removed. At launch the app deletes whatever the list still names. Only names ending in `.part` are touched, so a folder scan is never needed.


## 2026-12-07: FormWav added as an ideas-only reference

The project lead asked whether FormWav and FormEncoder could help. FormWav is Apache-2.0, which is compatible with GPLv3, but it is young, written with agents and claims parity with other editors, so its clean-room status is not ours to rely on. It joins AudiForm 2 as ideas only. FormEncoder is not added: it drives a pinned LGPL FFmpeg, which cuts against the pure Rust goal, and it has no public release yet.

## 2026-12-07: serde_json updated for two new advisories

RUSTSEC-2026-0649 and RUSTSEC-2026-0650 (published 2026-12-06) hit serde_json before 1.0.157 and failed the security check on every PR. `serde_json` is updated to 1.0.157 in the app lockfile and the Music Remover separator lockfile. Patch update only, no code change. The unmaintained warnings (chrono, proc-macro-error, zbus_names) have no fix and do not fail the check.


## 2026-12-07: Rust copy of the window position rules (port batch 57)

`src-tauri/src/window_bounds.rs` mirrors `src/app/window-bounds.ts` (what a saved window size and position is worth, whether it is still on a connected screen, and what to do at start). `shared-fixtures/window-bounds.json` holds 143 cases made from the TypeScript; both languages are tested against it. JSON has no negative zero, so the TypeScript test compares through JSON. The interface still uses the TypeScript copy.


## 2026-12-07: Rust copy of the isolated short clips check (port batch 58)

`src-tauri/src/isolated_clips.rs` mirrors `src/panels/quickpass/isolated-clips.ts` (stray short clips left alone on their track after QuickPass), built on the existing Rust clip length rules. `shared-fixtures/isolated-clips.json` holds 150 generated sessions, 131 with at least one result and 62 with a clip that overlaps another track. Looped, stretched, locked, muted and unknown file rate cases are included. Ties in order compare track names as plain text, so the fixture uses plain letters. The interface still uses the TypeScript copy.


## 2026-12-07: Rust copies of six small interface rules (port batch 59)

`src-tauri/src/small_rules.rs` mirrors the level meter scale and direction rules, the Open Recent order, the session length text, the backup size and restore wording, and where imported audio lands (`tracks_with_room`, `side_by_side_targets`, built on the Rust clip length rules). `shared-fixtures/small-rules.json` holds the cases, including 120 generated sessions for the track placement. Two things came up. A first copy of the 72 dB tick list left out the -6 mark, and the fixture test caught it. A meter depth of 1e21 prints with an exponent in JavaScript, which `js_number_to_string` documents as unsupported, so that case is not in the fixture. Open Recent matches ASCII extensions only. The interface still uses the TypeScript copies.

## 2026-12-07: Rust twins for small text rules (batch 60)

`src-tauri/src/app_text.rs` copies six small interface rules into Rust: when the close question offers Save All, the how-to text behind an effect's (i), the changes list read from release notes, platform names, theme file text and the Amp Model summary. `shared-fixtures/app-text.json` is made from the TypeScript and read by `src/app/app-text-fixture.test.ts` and `src-tauri/tests/app_text_fixture.rs`, so both sides must agree. The release note heading and bullet patterns are hand-written to match the JavaScript ones, including the odd cases (a bare `###` heading gives the text "#"). Nothing in the app calls the Rust copies yet; they are ready for the native window. Why: pure Rust is the long-term goal, and shared fixtures keep each port honest.

## 2026-12-07: Rust twin for the spectral box (batch 61)

`src-tauri/src/spectrum_box.rs` copies `src/panels/editor/spectrum-box.ts`: what the pointer is on, cursors, moving and resizing, moving by view units, typed numbers, bands and the range line. `shared-fixtures/spectrum-box.json` comes from the TypeScript and is read by `spectrum-box-fixture.test.ts` and `tests/spectrum_box_fixture.rs`. Whole samples must match exactly; axis positions (which go through logs and powers) match to 1e-9. Not called from the app yet. Why: the spectrum view is on the list for the native window, and the box rules are pure.
## 2026-12-07: Video calls no longer wait behind a picture (issue #426)

`video_frame` held the open-readers lock for the whole decode, and `video_stats` (polled once a second by the Video panel) and `video_close` took the same lock as plain commands, which run on the window's thread. So while a slow seek decoded (4 to 14 seconds on the report's long video), the next stats poll froze the whole window, and the log showed the same stall every few seconds. Readers are now shared (`Arc`), the lock is held only to look one up, and `video_close` runs off the window's thread because dropping a reader waits for its decoder thread. This is the likely cause of the freeze in the Dean-Corso report; the Svelte `effect_update_depth_exceeded` lines in that log are not explained by it and stay open. A very slow picture itself (89 s once) is the decoder and is still to look at.

## 2026-12-07: View loop guard and whole-device-pixel waveform picture (issue #426)

- **Same view, no news.** `SessionStore.setView` now returns without publishing when zoom, scroll, playhead and selection are all unchanged (`sameView`). Only `WaveformView` had this guard (the 0.12.2 fix for `effect_update_depth_exceeded`); the Multitrack panel's follow effect could ask again and again for a view it could not reach (Follow Smooth rounds the scroll it asks for, so the ask never equals the stored value), and each ask published a new document that re-ran the effect. That is the likely source of the same error in Dean-Corso's log when seeking during playback. Alternative considered: guard only `EditorPanel.setView`. Rejected because the store is the one place every caller goes through.
- **The waveform picture is a whole number of device pixels wide.** A canvas holds whole device pixels, so a picture whose CSS width times the display scale is not whole (1013 px at 125% is 1266.25) was stretched a little, blurring columns by a different amount along its length. `contentPlan` now picks a width that is a multiple of `wholeDevicePixels(dpr)` (4 CSS pixels at 125%). This is a likely, not certain, cause of the shimmer at 125% (Garretiko, #426): the earlier start-in-whole-device-pixels rule fixed the picture's left edge, not its width. The Rust twin (`follow_rules.rs`) was behind the TypeScript (no pixel-grid start) and now matches it, with five new shared fixture cases at fractional scales.

## 2026-12-07: Rust twins for Remove Music wording and MIDI notes (batch 62)

`src-tauri/src/music_midi_rules.rs` copies the progress titles, file names, summaries and progress fraction from `src/app/music-remover.ts`, and `trackNotes` and `clipLengthFor` from `src/app/midi-file.ts`. `shared-fixtures/music-midi.json` comes from the TypeScript and is read by `music-midi-fixture.test.ts` and `tests/music_midi_fixture.rs`. Which clips can be split is the same rule as Reduce Bleed, so it reuses `bleed_notice::bleed_work`. Not called from the app yet.
## 2026-12-07: 0.74.7

Fixes for #426: video calls no longer wait behind a picture decode, an unchanged view is never republished, and the waveform picture is a whole number of device pixels wide. The shimmer fix is a likely cause, not a confirmed one. The `effect_update_depth_exceeded` source is a likely cause (the follow effect) and is also not confirmed on a real machine. The periodic 100 to 450 ms stalls without video in Dean-Corso's second log are still unexplained (garbage collection is the best guess), as is the single 89 second picture. Also in this release: `.part` cleanup at launch (#479), `serde_json` update (#482) and Rust twins of small rules (batches 59 to 61).

## 2026-12-08: List the audio streams of a file (issue #493, step 1)

`codecs::audio_streams` and the `media_audio_streams` command list every audio stream in a file: a stable id, a number, codec, sample rate, channels, language, the stream's own title, and the default and commentary flags. Nothing changes for the user yet, and nothing is shown when a file has one audio stream. The decoder does not pass on the language or title of MP4 family tracks, so `codecs/mp4_names.rs` reads them from the movie header (language from the media header, title from the handler name; generic handler names such as SoundHandler are ignored). A damaged header gives no names, never an error. Later steps: choose a stream when loading, a picker only when there is more than one, and a video workspace of its own. Alternative considered: wait for the decoder to expose the tags. Rejected because the labels are what tells a viewer which stream is which.

## 2026-12-08: The reader can open a chosen audio stream (issue #493, step 2a)

`AudioReader::open_stream` takes the id of an audio stream from `audio_streams`. `open` is unchanged and calls it with None. None, or an id that is not an audio stream of the file, reads the default stream, so an old session never breaks. Nothing calls it with a stream yet. Still to do: the same choice in the file probe and the peak cache, and a stream id on the clip's source reference (a new optional field, so old files load as before), then the picker.

## 2026-12-08: A media entry can name an audio stream (issue #493, step 2b)

`MediaRef` has an optional `stream` (the id from `audio_streams`). None plays the file's default stream, is not written to the file, and is what every existing session has, so old files load and save unchanged. It sits on the media entry, not the clip: a video imported twice with different streams is two media entries, and clips keep pointing at a media id. Schemas regenerated; the TypeScript type has the same optional field. Nothing reads the field yet. Next: use it where media is opened (peaks, playback, export), then the picker.

## 2026-12-08: Probe and peaks can take an audio stream (issue #493, step 3)

`probe_stream(path, stream)` and the peak functions `ensure_stream`, `read_level_stream` and `release_stream` take the id of an audio stream. The old `probe`, `ensure`, `read_level` and `release` call them with None, so no caller changes. The held peaks are keyed by file and stream, so two streams of one file never share a picture and letting go of one leaves the other. None, or an id that is not an audio stream of the file, uses the default stream. Nothing passes a stream yet. Still to do: playback and export open the stream a media entry names, then the picker.

## 2026-12-08: Playback and mixdown open the stream a media entry names (issue #493, step 4)

A clip plan carries the `stream` of its media entry, and the render thread opens its reader with it. Mixdown and stems share the plan, so they follow. Copies the engine makes itself (reversed or masked clips) are plain files, so they carry no stream. Reverse and mask of a clip whose media is not on its default stream still read the default stream; that is left for the step that adds the picker, since nothing sets a stream yet. Convert, region export and the path-only peak commands come next.

## 2026-12-08: Peak, frame, RMS and region commands take an optional stream (issue #493, step 5)

`peaks_ensure`, `peaks_level`, `media_frames`, `media_rms` and `export_region_copy` accept an optional `stream`. The interface can leave it out, so nothing changes for current callers. `copy_region_stream` is the stream-aware twin of `copy_region`. Batch Convert opens files from disk, not media entries, so it keeps the default stream. The interface passing the stream, the picker and the Files panel rows come next.

## 2026-12-08: Native Waveform surface, first slice (hybrid native, step A2a)

Behind Edit > Settings > General > Native waveform (Windows, off by default), the Waveform editor lanes are drawn by a winit child window with a wgpu surface, placed over the lane box. The page reports the box (CSS pixels and `devicePixelRatio`) each frame it changes; only the latest box is applied per turn, and the surface is reconfigured only after the box holds still for 120 ms (the spike showed about 70 ms per reconfigure). The graphics start on first use, and the surface draws only when told to, so the setting costs nothing while off.

What it draws: the waveform columns, built in Rust from the held peaks (`native_wave.rs`, tested everywhere), the selection and the playhead. It takes only the plain case: one clip from the start of one file at the file's rate, no gain, fades, volume envelope, loop or stretch, shown as peaks (not exact samples), with no markers, preview, RMS, level knob, HUD, hidden channel or custom selection colors. Anything else, and any moment a menu, dialog or floating panel covers the lanes, uses the old drawing, which is also what shows while the surface is hidden. Covering is found by sampling the topmost page element over the box, plus any modal dialog or menu in the page.

Mouse and wheel on the surface go back to the page as client coordinates and are dispatched as pointer, wheel, double-click and context-menu events on the existing elements, so the existing handlers do the editing. Keyboard focus goes back to the page after each press. Known gaps: no edge-resize cursor, and the cursor is the default arrow.

New Windows-only dependencies: winit, wgpu, pollster, bytemuck (credited in ATTRIBUTION.md). Only Windows CI builds the surface, so a hand test on the work PC (three monitors, mixed scale) is the exit check.

## 2026-12-09: 0.74.8

A patch release. It carries the narrow Voice Chain fix, centered level strip, the 1280 px cap on video pictures (a mitigation for the stop-and-go in #426, not a confirmed cause: `video_stats` and the reader lock were checked and do not block), startup timing marks around the window restore (the window starts hidden, so the first-paint mark waits for `show()`, which makes the window restore the likely source of the gap), the audio stream groundwork for #493 (core only), and the native Waveform surface as an experimental Windows-only setting, off by default. Released as a patch because everything a user sees by default is a fix.


## 2026-12-09: stream keys for peaks and samples (#493)

Stores keyed by file path (peaks, exact samples) are now keyed by a source key: the plain path for a file with one audio stream (unchanged), the path plus the stream id for a chosen stream (`src/app/media-source.ts`). The core wrappers (`peaksEnsure`, `peaksLevel`, `mediaFrames`, `mediaRms`) take the key and pass the stream on, so the Multitrack lanes draw the stream a media entry names. The Waveform editor still reads the default stream. Nothing in the interface chooses a stream yet.

A file that can hold several audio streams (`mp4`, `mkv`, `mov`, `webm` and similar) is asked for its stream list once it has been measured. With more than one stream, each stream gets its own item under the file in the Files panel (named by its title, language, channels and codec), measured with its stream. Dragging a stream item to a track writes a media entry with that stream, so the clip plays and draws that stream. Files with one stream, and every other kind of file, show no extra rows. Stream items go with their file when it is removed, and stay under it when the list is sorted. Still open: the Waveform editor and Files preview read the default stream, and reversed or masked clips on a chosen stream read the default one.

## 2026-12-09: finished spikes removed

The airspace and Tauri window spikes answered their questions (the hybrid native route is a go; the code that came out of it lives in the main crate). Their folders and workflows are removed so their lockfiles stop raising dependency alerts (glib, rand) on code nobody builds. They stay in git history.

## 2026-12-09: 0.74.9

A patch release. The video worker now times a seek against a plain read and reads forward up to 20 seconds when seeks are dearer (Dean's file showed a 3.5 s slowest picture after jumps, a long key frame gap; to be confirmed on his file). It also carries the native waveform fix for the Spectrum and Pitch views, arrow-key steps of 4 pixels that speed up when held and start from the clicked spot, the fix for list rows squeezed by the shared 26 px dialog button height (update dialog, Settings search), stream rows in the Files panel with preview of the chosen stream (#493), and the removal of the finished spikes. Still open for #493: the Waveform editor reads the default stream (saving would write over the video), and reversed or masked clips on a chosen stream read the default.

## 2026-12-10: 0.74.10

Adds Settings > Video > Show the video picture (default on), a stopgap for video stutter: off keeps audio playing without decoding pictures. Adds a small Matroska header reader (`src-tauri/src/codecs/mkv_names.rs`) so MKV and WebM stream rows carry their titles and languages like MP4 ones. MKV pictures are untested: Windows Media Foundation may refuse some MKV files, and the built-in decoder switch is the route, to be confirmed by a tester.

## 2026-12-10: video details, picture sharpness setting and layout fixes

- The Video panel's details line now splits each picture's cost into seeks, reads on (with the mean frames read) and scaling, so a report from a slow machine says where the time goes. The work PC showed about a second per picture on both hardware and software decoding, even for a few pictures at rest, which a decoder swap would not change.
- New Settings > Playback and Recording > Picture sharpness while playing: Automatic (the shrink-to-keep-up rule from 0.74.9), Full size always, Half size, Quarter size. The picture returns to full size on stop. A tester's screenshot of another editor's video preferences (display scaling, reduced resolution while playing, full resolution on stop, a timecode overlay, a full screen mirror) was taken as a functional description only: a choice of picture sharpness while playing, full sharpness on stop, an on-picture timecode and a second-monitor view. Only the first two are built here. The rest stay on the list.
- The Video panel's picture now fills the height the panel has, with its shape kept, instead of leaving the lower half empty.
- The transport bar wraps to a second row when the panel is narrow, so the clock no longer sits on the buttons.

## 2026-12-10: the Video panel plays through the web view's own video player

Dean (#426) and the project lead's work PC both saw stop-and-go video on Windows with every decoder (hardware, software, built-in) and worse with a bigger panel. The cause is the frame decoder's design, not the decoder: the page asks for one picture at a time, a late picture costs a seek back to the last full picture, and each full-size picture (about 8 MB at 1080p) is copied into the page and painted there.

Options weighed: FFmpeg (tens of MB, a per-platform build, patent questions for an H.264 decoder we would ship, and it would not fix the copy and paint), GStreamer (a large runtime), proxy files (fixes seeks only), our own continuous decode thread, or the web view's own `<video>` player. The player was chosen: it adds no dependency, decodes on the graphics card, plays continuously and draws straight to the screen, which is what every other video player does. Its sound is muted; the session plays the sound, and the player is kept in step with the playhead by nudging its speed (up to 5%) and seeking on jumps and while stopped.

- The asset protocol is on, with an empty scope: `video_allow_player` adds only the picked video file, and only for video file types. `http://asset.localhost` is a local address; the privacy check allows that one address and no other.
- Files the player cannot open (some MKV, or Linux without H.264 support) fall back to the frame decoder, which is unchanged. Settings > Playback and Recording > Video player picks the frame decoder on purpose.
- Picture sharpness while playing now defaults to Full size, since both testers disliked the automatic softening. Automatic stays a choice.
- MP4 track titles are also read from `trak/udta/name`, where ffmpeg writes them; `two-audio.mp4` stays as it was and `titled-audio.mp4` is a new ffmpeg-made test file.

## 2026-12-10: release 0.74.11, and no change for stale pictures

The frame fallback asks for one picture at a time and the newest request wins, so an old picture cannot land after a newer one. A guard that skipped stale paints would starve playback when every request is slow, so none was added. The picture jumping while stopped is left to the system player; if it persists, it gets a log first.

## 2026-12-10: the Spectrum draws a whole long file

The Spectrum no longer refuses a view longer than 20 minutes. The view is cut into pieces of 20 minutes or less, each drawn into its own share of the columns and joined, so zooming all the way out shows the whole file and only one piece is held in memory at a time. The frame length is chosen once from the whole view, so the pieces match. Pitch view and spectral edits keep their 20 minute limit.
## 2026-12-10: release 0.74.12

A video's sound is decided by the audio reader when the system's video reader says there is none, because Media Foundation's answer was wrong for a screen recording that plays sound. The ASIO build gets the SDK root on the compiler include path (CFLAGS and CXXFLAGS), since newer SDK headers include files from the root.

## 2026-12-10: Clear Unused Edit Results

Settings > Cache has a button that deletes Spectrum and Voice Chain results no open session, open or set-aside Waveform file, or recent saved session lists, and only when the file is over a day old. It asks for a second click. Untitled files and recordings are never touched, because they can be unsaved work. A session saved somewhere the app does not remember can still lose results, so the button's note says so. An automatic cleanup at start or exit was not added for that reason. Compressing finished recordings and untitled files (lossless FLAC, using the flacenc crate already in the build) is the next step and is not done.
## 2026-12-10: a chosen audio stream is kept when editing a video's sound

Editing a clip's part, Make Unique Copy and Edit Original copied the file's default audio stream and swapped the clip over to it, so a clip that played another stream of a video lost it (#493). They now pass the clip's stream. A double-click on a stream row in the Files panel copies that stream to the working folder and opens the copy in the Waveform editor, so the editor holds exactly that stream.

## 2026-12-10: release 0.74.14, and FLAC for cached files waits

0.74.14 carries the ASIO bindings fix. Compressing recordings and untitled files as FLAC is not in it. The files change name, saved sessions point at them by name, and the session save takes its media list from the interface, so a safe version rewrites a session's references as that session is saved. That is a change to the save path that cannot be hand-tested from here, so it waits for a hand test on the project lead's PC.

## 2026-12-10: release 0.74.15

The ASIO include path goes to the compiler and to bindgen with forward slashes, because bindgen splits its arguments like a shell and ate the backslashes of the Windows path in 0.74.14.

## 2026-12-11: recordings and untitled files are stored as FLAC when a session is saved

Recordings are 32-bit float WAV, and untitled Waveform files are WAV too. They sit in the cache and can run to gigabytes. On Save, each WAV the session uses from the cache's Recordings or Untitled folder is written again as FLAC (`export/cache_flac.rs`), read back and compared with the WAV sample by sample, and only then does the session point at the FLAC. The interface does the repointing through the same undoable step "Collect Session Media" uses, so the save writes the FLAC names and Undo still works.

Choices and why:
- 24-bit FLAC for float and 24-bit sources, 16-bit for 16-bit sources, no dither. FLAC cannot hold float. A float take from a 16 or 24-bit converter fits in 24 bits exactly. Audio that was processed in float is rounded to the nearest 24-bit step, far below any microphone's noise. The check allows one step of difference and no more.
- Audio over full scale fails the check and stays WAV, rather than being clipped.
- A WAV with cue markers stays WAV, because FLAC would drop them. Only the chunk headers are read, so a long file costs a few reads.
- Files used by an open or set-aside Waveform file or a set-aside session are left alone, as are files under 10 seconds old.
- The WAV is not deleted by the save. Clear Unused Edit Results removes a WAV that has a FLAC beside it, is over a day old, and is not used by an open, set-aside or recent saved session. Until then Undo can still point at it.
- Settings > Cache > "When saving, store recordings and untitled files as FLAC", on by default. It is in `settings_clean.rs` and the shared fixtures too.
- A failure never stops a save: the session saves with the WAV it had.

## 2026-12-11: release 0.74.16

Carries the FLAC storage of recordings and untitled files (see the entry above). Hand test: `docs/hand-test-0.74.16.md`.

## 2026-12-11: stream copies are made once, and the cache can be cut hard

Opening a video's audio stream from the Files panel wrote a new full-length 32-bit WAV into the Untitled folder every time, with a name like "stream 2" and a counter. Dean found 6 GB of them, and Clear Unused never touched that folder. Now `cache_stream_copy` writes one WAV per stream into a `streams` folder, named after the video and the stream's title (or language, or "Audio N"). Asking again reuses it while the video is unchanged, and a copy that stops half way never looks finished (written as `.part`, then renamed). `streams` is in the folders Clear Unused and the start-up tidy-up cover, because it can be rebuilt from the video.

Also added: Settings > Cache "Clear Everything Not In Use" (two clicks, with a plain warning; files from the last minute stay), and "When the app starts, remove old edit results and stream copies nothing uses", on by default, which runs 30 seconds after start and says so only when it frees over 50 MB.

## 2026-12-11: reversed and masked clips follow the chosen audio stream

A reversed clip and a masked clip play from a copy made once in the cache. The copy was made from the file's default audio stream and named only from the file, so a clip set to another audio track of a video played the default track's sound, and two streams of one file would have shared a copy. `reverse::prepare`, `reverse::cached` and the mask `Job` now take the stream, read that stream, and add it to the copy's name. A file with no chosen stream keeps its old copy names, so copies already made stay valid.

## 2026-12-11: a Windows release always has ASIO

Until now a failed ASIO build in the release workflow fell back to an installer without ASIO and put a warning on the draft. Releases 0.74.11 to 0.74.13 shipped that way, and the project lead asked that ASIO always be there. The fallback is gone: if the ASIO SDK step or the ASIO build fails, the release run fails and no draft is made. The MSI always builds with ASIO too. The risk is that a release is blocked by an SDK or runner problem. Every pull request already builds the same way in the "Windows ASIO build" check, so a break shows up before it can reach a release. That check caught a clippy failure on 2026-12-11, before it was merged.
## 2026-12-11: the cache tidies itself when the app closes, and Edit > Clear Cache

Dean asked for an easy way to keep the cache small, and the project lead asked for the footprint to stay as small as the work allows. Added:
- Settings > Cache > "When the app closes, remove edit results and stream copies", on by default. On exit the same clean-up as Clear Unused runs without the one-day grace (files under 5 seconds old stay), still keeping what any recent saved session uses. It waits at most 4 seconds, so closing is never held up. Recordings and untitled files are not touched here, because they can be unsaved work; "Clear Everything Not In Use" is the deliberate way to remove those.
- Edit > Clear Cache: one click, no dialog, the same clean-up, with a notice of how much was freed and a pointer to Settings > Cache for more. It has no shortcut.
- The start-up tidy-up from the earlier entry stays.
Cost: a video's audio stream is copied out again the next time it is opened after a close. That is the price of not keeping the 1.4 GB per hour copies around.
## 2026-12-11: a video's picture stays with an audio stream opened in the Waveform editor

Opening one audio stream of a video from the Files panel copies that stream out and opens the copy. The copy is an audio file, so the Video panel dropped the picture, while opening the video's default sound kept it. The video is now attached for a stream copy too. The copy starts at the video's start, so picture and sound line up at offset 0.

## 2026-12-12: release 0.74.17

Cache cut, stream copies, close-time clean-up, Edit > Clear Cache, reversed and masked stream fix, picture follows stream, and ASIO always built. Release notes in `docs/release-notes-0.74.17.md`, hand test in `docs/hand-test-0.74.17.md`.

## 2026-12-12: native Waveform surface takes clip gain

A clip with a gain setting no longer sends the Waveform editor back to the page drawing. The surface scales the columns by the gain and cuts them at full scale, the same as the page drawing does. Start offset, fades, volume envelopes, muted clips, loops and stretch still use the page drawing. Hand test: with the native waveform setting on, change a clip's gain in the Waveform editor and check the picture matches the page drawing with the setting off.

## 2026-12-12: 0.75 document review started

The guide gains a video's audio tracks and cache clean-up. The review record is `docs/doc-review-0.75.0.md`. It lists what is still open, including the other-product names in the guide, which are left for the project lead to decide.

## 2026-12-12: other products' names removed from the guide and Welcome dialog

The user guide, the Welcome dialog and three code comments no longer name another editor. Shortcuts are described as the common editor keys. The two file-format mentions (the .sesx export and the shortcut import) use neutral wording. The keymap import code keeps its file and function names, since they describe a file format that is read as data. Project lead approved, 2026-12-12.

## 2026-12-12: the lane keeps its background and grid while recording

While a take was recording into the Waveform editor, the stretch it covered was painted with a flat background, which hid the level grid, the time grid and the centre lines. That stretch now gets the same background and the same grid, and only the old audio under the take is hidden. The grid drawing was pulled out of the content picture into one function that both use. Reported by the project lead with screenshots.

## 2026-12-12: effect menu search works from any row, and Close Audio File clears the Files panel

The right-click menu for an effect slot has Edit Effect and Remove Effect above its search box. The menu only searched when the search box was the first row, so typing did nothing there. Rows above the search box now stay and the matches replace the rows below it (`src/app/context-search.ts`, tested).

Close Audio File (Ctrl+F4, Ctrl+W) closed the Waveform editor but left the file listed in the Files panel. It now also removes the file from the panel when no clip of the open session uses it. A file a clip uses stays. One undo puts it back. Both reported by the project lead.

## 2026-12-12: native waveform draws the level and time grid

The native Waveform surface now draws the same level lines (0, -3, -6, -9, -12, -18, -24 dB that fit the zoom) and the labeled time lines as the page drawing, so switching Native waveform on no longer changes the look. The page sends the line positions in the scene (`levelLines` as fractions of a lane's half height, `timeLines` as pixel columns), the surface packs them into the uniforms, and the shader draws them under the centre line and waveform. The lane half height now scales its 2 px margin by the device pixel ratio. While recording the page drawing is used (it kept its background and grid since the recording fix), so the look matches either way. Needs a look on Windows.

## 2026-12-12: MOV and M4V open as audio sources

A .mov (or a renamed .mp4) loaded in the video panel but not in Waveform or Multitrack, and Edit File was greyed out, because .mov and .m4v were in the video list only. Both are now in the audio lists too (`SUPPORTED_EXTENSIONS`, `open_rules.rs`, `session-files.ts`, shared fixture), like .mp4 and .mkv. AVI and WMV are not added: the decoder we use cannot read audio from them, so listing them would only add files that fail. Reading the file header instead of the extension is a larger change and stays on the list (reported by Dean, #493).

## 2026-12-12: release 0.74.18

Native waveform grid and gain, recording grid fix, effect-menu search, Close Audio File clean-up, MOV and M4V as audio sources, renames of other products' names. MKV seek drift and AVI/WMV audio stay open.

## 2026-12-12: lane looks the same past the end of the audio

The Waveform editor no longer darkens the lane past the end of the file. That dim split the lane in two while recording, because the end moves with the take. The grid now runs across the whole lane and a thin line marks the end when not recording. Asked for by the project lead after comparing the lane with another editor's behavior (the behavior, not the colors).

## 2026-12-12: AVI, WMV and ASF sound through Media Foundation

Our own decoder (symphonia) has no AVI or ASF reader, so these files could not open for audio. A new small crate, `src-tauri/os-mf-read` (same pattern as `os-aac`: unsafe system calls kept out of the app crate), reads the first audio stream through Windows Media Foundation as 16-bit PCM. `cache_convert_video` writes it as a WAV in the cache's Streams folder, named with a short code of the source path, and the app opens that WAV. Other systems get a clear "not available" message. Chosen over writing our own AVI reader: it covers WMV and WMA too with little code; cost is Windows only and that it opens only what Windows can decode. Written without a Windows machine, so it needs the hand test in `docs/hand-test-avi-wmv.md`. Requested by Dean (#493) and the project lead.

## 2026-12-12: Open Recent gets search, clear and remove

Asked for by Dean (#493). File > Open Recent now has Find Recent File... (a list with a search box over every entry, reusing the menu search row), Clear Recent Files... (asks first), and a right-click on an entry offers Remove from Recent Files. Search is a popup item inside the submenu because the menu bar only supports a search box on top-level menus; making the submenu itself searchable would need a bigger change to the menu bar and costs one more click. Needs a look on Windows.

## 2026-12-12: the file header decides when the extension does not

Reported by Dean (#493): an .mp4 renamed to .mov, or a file with another or no extension, was refused. A new `codecs::sniff` reads the first 16 bytes and recognises WAV, RF64, Wave64, AIFF, FLAC, Ogg, MP3, ADTS, MP4/MOV (ftyp) and MKV/WebM as audio, and AVI and ASF as "convert" (Windows decodes the sound). `probe` accepts a file whose header is recognised even when its extension is not, and File > Open and drops run files the extension did not place through `sniff_files`. The extension lists stay as the first guess so folder scans and the Files panel stay quick and do not read every file.

## 2026-12-12: 0.75.0 with the light document review

0.75.0 is cut with AVI/WMV sound, Open Recent search, header sniffing and the lane fixes. The light review is in `docs/doc-review-0.75.0.md`; ROADMAP and the shortcut table were left for the next release. The MKV picture and sound offset after a seek is still open: ffprobe on a sample file showed ordinary timestamps with key frames 10 seconds apart, so it points at seek handling, not the file. Needs a diagnostic on Windows.

## 2026-12-12: Close with files selected in the Files panel

Reported: with the Files panel in front and a file selected, Close left the file in the panel, and the tester had to right-click and remove it. Close (Ctrl+W, File > Close) only closed the open session or the open audio file. Now, when the Files panel was the last place worked in and files are selected there, Close removes those files, the same as Delete does there (it asks first if the open file has unsaved edits). With nothing selected, or another panel in front, Close is unchanged. Close All was not changed: it already clears the panel, and the report may have been about this path. To confirm on the tester's PC.
## 2026-12-12: Video has its own Settings page; the picture seeks paused

Video settings (show the picture, Video player, sharpness, built-in decoder) moved from Playback and Recording to their own Settings > Video page, because testers had to search for them. Same keys, nothing about saved settings changed.

A tester on a 10 second key frame MKV saw the picture 1 to 2 seconds off the sound (4 to 5 with the frame decoder) only after seeking while playing; stop and play was fine. With the system player, a seek while it plays can land well off in such files, and the old rule seeked again each time it was more than half a second out. Now, while the session plays and the playhead jumps, the player is paused, seeked, and played again once the seek lands, picking up the playhead as it is by then. Not tried on a real file here: needs the tester's MKV. The frame decoder case (4 to 5 seconds) is not changed yet.

## 2026-12-12: lag readout for the frame decoder

With the frame decoder, a tester saw the picture 4 to 5 seconds off the sound after a seek during playback, fine again after stop and play. The panel asks for one picture at a time and the newest request wins, so after a far jump a request that takes seconds (far-apart key frames) returns a picture for a time the playhead has already passed. Whether the decoder then catches up by reading forward, or keeps asking for seeks, is not clear from the code. The Video details line now adds "picture N s behind the playhead" while playing (only past a quarter of a second), using the time the decoder reports for the picture. This is for finding the cause; it changes no decoding.

## 2026-12-13: 24-bit audio devices, and search boxes match every word

A tester's ASIO driver reported 24-bit output and playback failed with "Unsupported output sample format: i24". Playback, preview, recording and the input side now build 24-bit streams too (the sample type cpal provides). It compiles and the conversion is cpal's own; it has not been tried on ASIO hardware, so the issue reply asks for a test.

Search boxes now match every word typed, in any order and across the fields (`src/app/text-match.ts`): Open Recent, Drive Manager, Libraries, Markers, Plugin Manager, Keyboard Shortcuts and the Voice Chain effect search. "depeche silence" finds "Depeche Mode - Enjoy The Silence". Reported by a tester on #493.

## 2026-12-13: 0.75.1

A small release for the 0.75.0 reports: Video settings page, paused seek for the system player, Close with files selected, 24-bit device streams, multi-word search, and the frame decoder lag readout. The MKV frame decoder lag and the reported native waveform trouble stay open and are listed as known in the notes.

## 2026-12-13: README and user guide catch up

The README had not changed since 0.73.5, and the 0.75 review skipped it. It and the guide now cover Settings > Video, audio from MOV, M4V, AVI, WMV and ASF, opening files by header, the Open Recent search, Clear and Remove, multi-word search boxes, 24-bit devices, and the MKV drift with its MP4 workaround. They ship with the next release. The README and the guide are on the review list for every release that adds a user-facing feature, not only every fifth.

## 2026-12-13: the Video Reference bar scrubs; a grip moves the picture

A tester's picture start had moved to 65.682 s without him setting it, and MKV pictures drifted 1 to 5 seconds off the sound. The Video Reference bar sits under the ruler, spans the whole video, and any drag of 3 pixels or more on it moved the picture's start. Scrubbing near the ruler could drag it by accident. Now a click or drag on the bar moves the playhead, as the ruler does, and only a small grip at its left end moves the picture (or the Video starts at box in the Video panel). The project lead picked this over a lock and over a larger drag threshold. This likely explains part of the reported drift; the MKV sync trouble with the system player may have other causes.

## 2026-12-13: drivers that report 0 Hz

On #426, after the 24-bit fix, an ASIO driver failed with "sample rate must be at least 1 Hz": the driver's default rate came back as 0. Output now takes a rate from the device's own list (48000, 44100, 96000, 88200 or 32000 if listed, else its highest) when the default is 0, for playback and preview. Input and recording are not changed. Not tried on hardware.

## 2026-12-13: sliding the view on both rulers, and a bigger Waveform scroll bar

A request (#572) asked for dragging the ruler to scroll. Clicking the ruler to place the playhead is the common habit, so it stays. Instead both rulers get a hand strip along their top edge (6 pixels): dragging there slides the view. The middle button slides the view over both rulers, and over the Waveform editor's waveform (the Multitrack lanes already did). The Waveform editor's scroll bar is taller (14 px), its thumb has a higher contrast and a larger minimum width, and a click on the bar beside the thumb centers the thumb there. No new shortcuts.

## 2026-12-14: 0.75.2

Video Reference bar scrubs and a grip moves the picture, drivers that report 0 Hz, sliding the view from the ruler's top edge and with the middle button, a bigger Waveform scroll bar. See the entries above and `docs/release-notes-0.75.2.md`.

## 2026-12-14: ad read length warning on export

Ad Slot markers stored a contracted length, but nothing compared it with the read. After a mixdown export, the notice now names any ad slot whose range is more than 5 seconds away from its contracted length ("Ad read length: Mid 1 is 42 s, contracted 30 s."). Slots that are points, or have no contracted length, are skipped. It is a note, not a block: an editor may keep a long read on purpose. Logic and tests are in `src/panels/markers/markers.ts`.

## 2026-12-14: FilmCraft compatibility starts with the file loop we already have

A tester asked for an Audition-to-Premiere style link with FilmCraft. FilmCraft (ArtCraft, MIT OR Apache-2.0) reads and writes FCP7 XML, FCPXML, AAF and OTIO, and re-reads media that changes on disk. It has no command that sends a clip to an outside editor. We cannot add that half. Our half already works: a single audio file on the command line opens in the Waveform editor, and Save replaces the file through a temporary file and a rename. This is written up in the guide with `docs/hand-test-filmcraft-loop.md`. Next, only if the loop proves useful: FCP7 XML session exchange (next to `.sesx`), then a written request to the ArtCraft team for an "edit in external editor" command. The research is saved in the project as `plan-filmcraft-compat-2026-12-13.md`.

## 2026-12-14: the built-in video decoder steps back when a seek is past the end

A tester saw "Video (seek): seek error: requested seek timestamp is out-of-range for stream" after loading a video. The built-in decoder (`os-video`, `pure_impl.rs`) asks the file to seek a little before the playhead. When the playhead is past the end of the video, that time does not exist, and the whole picture request failed. Now a failed seek before the start widens the window and tries again, ending at the start of the file. Only a failure at the start is reported. Not tried on the reporter's file.

## 2026-12-14: Native waveform hidden

Dean reported the native Waveform editor lanes draw junk. The project lead said to hide it for now. The Experimental checkbox is gone from Settings > General, and the Waveform editor ignores a saved "on" value, so everyone gets the usual drawing. The code and the saved setting stay in place, so it can come back behind the checkbox once the native step is reworked.

## 2026-12-14: 0.75.3 release

Patch release with the seek-past-end video fix, the ad read length note at export, the video editor loop section in the guide, and the native waveform hidden. Draft only; the project lead publishes it.

## 2026-12-14: Per-chapter picture

A chapter marker can carry a picture web address (`ChapterInfo.image`, now text instead of a file path, because hosts and players read a web address, not a file on this computer). It is set in the Markers panel under the chapter link, undoable, and written as `img` in `chapters.json` and in each chapter of `episode.json` when set. MP3 chapters inside the file do not carry it yet. Uploading the picture to RSS.com (their upload id) stays after 1.0 with the other upload work, because it makes outside calls.

## 2026-12-14: Chapters in raw AAC files

A raw `.aac` file (ADTS) has no container, so it takes the same ID3v2.3 chapter tag at the front that an MP3 does; podcast apps that read ID3 chapters read it there. Export Mixdown, the Waveform editor Save, Batch Convert and Publish Package now write and read chapters for MP3, AAC (raw and in M4A), FLAC and WAV. M4A uses the chapter list box as before. The guide and the export dialog list AAC with the others.

## 2026-12-14: OTIO export checked against FilmCraft, ASIO licence checked

- **OTIO.** A session written by Export > Edit Lists > OpenTimelineIO was read with FilmCraft's own OpenTimelineIO importer (its `filmcraft-interchange` crate, run on this side with no window). It imported with no warnings: both audio tracks by name, every clip at the right start, length and source offset (to the sample, converted exactly to its ticks), the media links, and the marker. FilmCraft adds an empty video track. Not yet tried in the FilmCraft window by a person, and media links are absolute paths, so a copy on another computer needs the folders kept together. No code change; sessions with video, fades or effects are not carried, as before.
- **ASIO licence.** Steinberg's ASIO SDK has been available under GPLv3 as well as its proprietary licence since October 2025 (their press release; trade and open-source press agree). We use the GPLv3 option, and `ATTRIBUTION.md` already says so. Nothing to change. The trademark rule stays: the name only to say what is supported, never the logo.
- **Native ASIO from transit.** transit (MIT or Apache-2.0) has a native ASIO backend, `crates/audio-asio`, written without the Steinberg SDK. Its README says releases use it. Not read yet. What the project lead decided: use it only if it is truly off the SDK and its licence allows. Still to check before any port: the licence of that crate, that it really has no SDK code, and whether it fixes what cpal's ASIO path does not (all outputs, packed 24-bit, stream recovery, latency). A port larger than one algorithm needs the project lead's yes, and a credit in `ATTRIBUTION.md`.

## 2026-12-14: Chapter pictures inside MP3 files

Each chapter's picture web address is now also written into the MP3 as a linked picture frame (APIC with the type "-->", the address as its data) under that chapter, and read back when a file is opened or converted. Podcast apps mostly read the chapters JSON, so this is for players that read the file's own tags. Other formats have no place for a chapter picture. Why: it finishes the per-chapter picture work without changing any shape the chapter list already had (the key is only sent when set).

## 2026-12-14: Driver details and control panel for ASIO, beside the audio library

The project lead asked to pull the most useful parts of transit's native ASIO backend (real channel names, the driver's control panel, buffer, sample rate and latency, packed 24-bit, driver reset requests, a stall watchdog) without risking what works.

**Built, as a new small crate `src-tauri/os-asio`:** one worker thread per request loads the driver, reads its channel names, rates, buffer range and latency, can set the sample rate, can open its control panel, then lets it go. A watchdog stops waiting after 10 seconds, leaves a stuck driver alone and refuses further requests until the app restarts. No new dependencies: the few system calls are declared in the source, written from the published ASIO interface. Settings > Audio Devices has Read Driver Details, Driver Control Panel and sample rate buttons; the real input names then show in the track input menu and in Settings. Nothing in playback or recording uses it. It is refused while playing, and the driver may be busy while recording.

**Not built, and why:** driver reset requests, packed 24-bit samples and a stall watchdog for running streams all live inside the audio callback, which the audio library owns. Having them means replacing the library's ASIO path with our own stream code, a roughly 5,000 line port that cannot be tested without a Windows machine and an interface. The project lead said not to risk working audio, so that stays a later, opt-in step (a setting beside the library path, tried by Dean first).

Written without a Windows machine: the pure parts have tests; the Windows module was type-checked here and compiles on Windows CI only. Needs `docs/hand-test-asio-details.md`.

## 2026-12-14: Native ASIO streams planned as an off-by-default test

The project lead's call: the rest of transit's native ASIO ideas (driver reset requests, packed 24-bit samples, a watchdog for running streams) come in as an opt-in test, checked on or off in Settings > Audio Devices. Rules: off by default; if it fails to open or stalls it falls back to the audio library's path in the same session and says so; turning it off restores today's behavior exactly; it stays unfinished (greyed out in Settings, with the reason) until it can be fully integrated. The project lead has no ASIO interface, so testing relies on community testers such as Dean. Not built; the greyed-out entry in Settings holds its place. Order of work: stream open and close on one driver with the callback copying into our ring buffer, then reset requests, then packed 24-bit, then the stall watchdog, each behind the same switch.

## 2026-12-14: Premiere hand-off through Final Cut Pro 7 XML, both ways

The project lead wants to move a cut between this editor and Premiere. Premiere's own `.prproj` is undocumented, version-fragile compressed XML, and a bad write could damage someone's project, so it is not built. Premiere both imports and exports Final Cut Pro 7 XML (xmeml), so the round trip goes through that. Built: File > Export > Edit Lists > Final Cut Pro 7 XML (`export/xmeml.rs`; clips in whole frames, a stereo file on a left and a right track, markers on the sequence) and File > Import > Session for `.xml` (`xmeml_import.rs`; reads audio tracks, clip places and markers, merges a split stereo pair into one stereo track, reports what it left out). Fades, volume, effects, speed changes and video are not carried. Checked here by reading our file with FilmCraft's FCP7 reader (no warnings, same clips, positions, split stereo tracks and marker) and by importing our own file back. Not yet checked in Premiere or Resolve: `docs/hand-test-premiere-xml.md`. FCPXML (Final Cut Pro X) is not built yet.

## 2026-12-14: Final Cut Pro export (FCPXML 1.9)

Added File > Export > Edit Lists > Final Cut Pro (.fcpxml) (`export/fcpxml.rs`), so Final Cut users get a native file and not only the older XML. One project, one gap spine, one connected lane per session track, exact fractional times on whole frames, markers on the gap. A stereo file is one clip. Same limits as the Premiere XML: no fades, volume, effects or speed changes, and positions are rounded to frames. Checked by reading our file with FilmCraft's FCPXML reader (no warnings, clip places and source offsets match). Not yet opened in Final Cut: `docs/hand-test-final-cut-xml.md`. Importing FCPXML back is not built. The honest scope for video hand-off: timelines go both ways through interchange files, finished sound goes as rendered mixdown or stems, and there is no live link between programs.

## 2026-12-15: 0.75.4

Release 0.75.4 bundles the chapter picture link, AAC chapters, ASIO driver details, the Premiere and Final Cut hand-off files, and the greyed native ASIO entry. Cut before the answers on issues 493 and 311 arrived, at the project lead's call. Anything from those goes into 0.75.6.

## 2026-12-15: FCPXML import

File > Import Session opens `.fcpxml` (`fcpxml_import.rs`). The first project is read: main storyline clips become a track, connected lanes become a track each, markers and chapter markers come across as cue markers. Times are read as exact fractions of a second. Video-only clips, compound and multicam clips, titles, effects and volume are left out and named in the report. `.fcpxmld` bundles are not read yet (the folder form of the format). Checked by round trip with our own export. Not yet tried with a file saved by Final Cut.

## 2026-12-15: built-in decoder reads Matroska files that start late (issue 493)

Reported again by the tester: "seek error: requested seek timestamp is out-of-range for stream" on a video, and the picture out of step. Reproduced here with a Matroska file whose first picture comes at half a second (common, and normal for files cut from longer ones). The file reader refuses a seek to any time before the first picture, so asking for time zero or a time near the start failed, and the 0.75.3 step-back could not help because the failure was at the very start. Now a failed seek at the start reopens the file and reads from its first packet, the first key picture counts even when it is later than the target, and a time before the first picture shows the first picture instead of "no picture at this time". The Matroska reader is declared in `os-video` itself (the app already built it in). A fixture and test cover it. Found while checking: Matroska reports no duration to this reader, and 4:4:4 H.264 files give blank pictures with no message (the decoder says 4:2:0 only). Neither is changed here. The one second lag the tester sees with the system player and with the frame decoder on MP4 as well as MKV does not come from the container, so it is not this fix. Not tried on the tester's file.

The guide has a new Supported formats section answering his request for a list of what opens. H.265, VP9 and AV1 need Windows codec extensions with the system player; the built-in decoder reads H.264 only. Building HEVC, VP9 and AV1 into the built-in decoder with the craft-libs decoders is possible but a large job (its own reader setup per codec, test files, and Windows testing): proposed, not started.

## 2026-12-15: clip gain and fades go to and from the video editor files

Edit lists for Premiere, Resolve and Final Cut now carry a clip's gain and fades. A fade is written as five level points along its own curve (the shape and bend of the fade), on top of the clip gain. The FCP7 XML file gets an Audio Levels filter with level keyframes (linear level, keyframe times in frames of the media file); the FCPXML file gets an adjust-volume with the gain and keyframes in dB (times in the clip's own time, which starts at its source start). Importing reads the gain back, and a level change that is a fade in at the start and a fade out at the end comes back as fades (always the plain linear shape, since the other editors do not keep ours). Any other level change over time is left out and named in the report. Effects, pan and speed changes are still not carried. Checked by round trip and by FilmCraft's readers (both read all ten keyframes at the right times for a clip that starts at the beginning of its file). Not checked: a clip that starts partway into its file in Premiere, and any of this in Premiere, Resolve or Final Cut.

## 2026-12-15: Settings menu, and the frame rate the system decoder reports (issue 493)

A tester opens Settings often while trying video options and asked for quicker access. Added a Settings menu next to Help with one entry per Settings page; each opens the dialog on that page. Edit > Settings stays. The page list in the menu is checked by a test against the dialog's own list so they cannot drift. A toolbar button or a customisable toolbar is not built; this covers the need with one click and one more.

The same tester saw the frame decoder report 12.5 frames a second for a 25 fps file when the built-in decoder was off. The system decoder read the rate from the converted picture type. It now reads the file's own type first and falls back to the converted one. This is written from the documentation and cannot be built or run here (Windows only), so it is a guess at the cause until he tries it. Playback stutter with the frame decoder is not addressed; it needs a log from his PC.

## 2026-12-15: Settings pages in the Edit menu too

The project lead wanted the page list in Edit as well as in the new Settings menu. Edit > Settings is now a submenu: Settings... first (same shortcut, same as before), then one entry per page. Both menus open the same dialog; each entry has its own id so the shortcut list and Favorites keep working.

## 2026-12-15: 0.75.6 release

Cut from main with the video editor round trip (FCPXML import, gain and fades), the Settings menu, the late-start Matroska fix and the video reader seek fix and the loading window. 0.75.5 was skipped on purpose. Nothing here is checked in the real video editors or on the tester's PC.

## 2026-12-15: a loading window at start, and a wider About

The main window starts hidden while it loads and puts itself back where it was, so after launch the person saw nothing for a moment. A small plain loading window (logo, a thin moving bar, the word Loading) now opens first from the core and closes after the main window shows, never sooner than 0.9 seconds after it opened so a fast start does not flash it. If the interface never shows the main window, the existing 5 second fallback shows it and closes the loading window too. It has no access to the core (its own page, no commands) and sends nothing anywhere. It is dark only, since the main window starts dark. Not run on Windows here; the look and the timing are for the project lead to judge. A setting to turn it off is not built. About is 500 px wide (was 420) in case a list of dependencies goes in; the list itself is not decided.

## 2026-12-15: the video reader reuses a picture it just gave, and keeps track of where the decoder sits (issue 493)

The tester's details line showed 22 to 26 seeks during playback, which should be nearly none. Two causes in the reader thread. A request for the picture just handed out again (a player that asks twice for one picture, or a little early) was not in the line of ready pictures, so it cleared the line and seeked back to a key picture. And the "time of the last picture" used to decide whether to read on was the one handed out, not where the decoder had actually got to while reading ahead, so a request that missed the line could read from the wrong place or seek. The reader now keeps the last picture it gave and returns it for any request within half a picture of it, and tracks the decoder's own position separately. A test plays with repeats and jitter and allows one seek; it failed with 15 seeks before. Not tried on the tester's PC. The system decoder shares this code, so it gets the same change, but the 12.5 fps report and the lag with the frame decoder may have other causes.

## 2026-12-15: MCP control goes ahead, for any agent

The project lead said yes to MCP control and to letting people connect the AI agent of their choice. Plan in `docs/plan-mcp.md`: one small companion program speaking the open protocol over standard input and output, which any client can start; a local pipe or socket to the running editor with a per-user token, never a network port; interface-side handlers so every change is an ordinary undoable action labelled as the assistant's; two separate off-by-default switches (read, change). This moves the item from Later to P5 work after 0.75.6. Nothing is built yet.

## 2026-12-15: MCP clients are Claude, Gemini and local models, over stdio only

The project lead chose Claude, Gemini and local models as the supported clients. They all start a local program over standard input and output, so no HTTP mode is built. ChatGPT is left out because it only connects to remote servers, which would mean a tunnel and sending editor data over the internet. Recorded in `docs/plan-mcp.md`.

## 2026-12-15: the built-in decoder says why it cannot read a picture

H.264 that is not 8-bit 4:2:0 (4:4:4, 4:2:2, 10-bit) used to open and show a blank picture with no message. The decoder settings in the file now say what it is, and opening is refused with the reason, so the system decoder is tried instead. Tests with a 4:4:4 file and a 10-bit file.
## 2026-12-15: queue after 0.75.6

The project lead queued MCP read-only, the pre-export loudness card, one-setting auto-ducking, MOV, AVI and the other video codecs, and a dependencies list in About. Filler-word review is held until later because it needs Whisper; its review panel will dock beside Levels. See `docs/backlog.md`.

## 2026-12-15: no AVI reader for the built-in decoder

An AVI reader of our own would only help for H.264 in AVI, which is rare. Most AVI files hold DivX, Xvid or MJPEG pictures. Those are not read by the built-in decoder, and adding them is a bigger job than the container. AVI stays with the system player for pictures and with the system decoder for sound.
## 2026-12-15: MOV checked in the built-in decoder

The guide already said the built-in decoder reads H.264 in MOV. A 3 second MOV (H.264 and AAC) now has a test that opens it and seeks; it passed with no code change. AVI does not open in the built-in decoder: the reader library has no AVI support, so it needs our own small reader (next step, with test files). H.265 in MOV is the same case as H.265 in MP4: not read yet.

## 2026-12-15: Road to 1.0 list, and the network library plan

The project lead asked for the slated work to be checked against what is built, a pre-1.0 list and a post-1.0 list, bugs first and the Rust conversion second. Wrote `docs/roadmap-1.0.md`. Checking it found the old backlog was behind: Duck Music Under Voice, Sync Tracks, Reduce Bleed, Auto Mic Mix, .mid import and export, tempo changes, controller mapping and the soundboard pads are all built. Items found open: quantize and keyboard note recording, free stretch of MIDI clips, sidechain inputs and live monitoring through plug-ins, plug-in windows on Linux and macOS, ADR cues and a visual pre-roll, writing the mix back into a video file, H.265, VP9 and AV1, the smarter breath detector, the Music Remover window merge and Settings page, localization, the network library, the MCP bridge and the release work. Two items could not be confirmed from the code and are marked Not checked.

The network library plan is `docs/plan-network-library.md`: a shared folder (drive or cloud-synced), one small file per item and versions that are never overwritten so sync conflicts cannot happen, copy-in by default with an origin tag and an Update from Network Library step. It differs from the older note that linked items propagate by themselves; the plan explains why and leaves that as a later choice.
## 2026-12-15: Settings back to Edit only

The project lead showed another editor's Edit menu where Preferences is one submenu with a page list, and suggested the separate Settings menu next to Help could go. Removed it. Edit > Settings stays as the one place: Settings... first, then one entry per page. This frees the menu bar and keeps the menu count the same as before 0.75.6. Cost: one more click than the short-lived menu. The page list is still checked by a test against the dialog's own list. A Favorite that pointed at an old Settings menu id will no longer resolve; the menu shipped for one release only.

## 2026-12-15: Loudness check setting, and a quick scan

The project lead asked that the loudness card stay optional but be there, with a setting to check always, never or quickly. Settings > Loudness has Loudness check in the export windows: only when asked (the default), quick scan on its own, full scan on its own, or never show it. Nothing blocks an export. A scan that finds a problem says so in plain words and the export still goes ahead.

The quick scan reads eight 30-second slices spread across the mix and feeds one meter, so a long episode takes seconds. It is an estimate: a peak between the slices is not seen, and the card says so. A mix under six minutes is read whole. Pros: fast on a long show. Cons: the number can be a little off, so a mix that is close to the line should get a full scan.

The card now shows room tone and length, and it also shows when the file is left as mixed. As mixed it grades only the peaks, because there is no goal: over -1 dBTP is close, over full scale is fail. The same rule is in the Rust port and the shared fixture.

## 2026-12-15: The assistant companion is a separate console program

`altered-audio-mcp` (crate `src-tauri/mcp`) is the program an assistant starts. It speaks the Model Context Protocol over standard input and output and passes each tool call to the running editor through the local pipe from the assistant bridge. It reads `assistant-bridge.json` from the editor's settings folder, so it follows a portable install, and it reconnects after the editor restarts because the token changes on every start.

Why a separate console program and not the editor with a flag: the editor's Windows build is a windowed program, and a windowed program has no standard input or output for a client to talk to. Cost: one more file to ship, built in the release workflow with `continue-on-error` like the separator, so a failure there never blocks a release.

This step offers read tools only (`editor_status`, `get_session`, `get_tracks`, `get_clips`, `get_markers`, `get_selection_and_playhead`, `get_loudness`, `get_history`, `list_actions`). Every one is marked read only. Change tools come later, one group at a time, each as one labelled undo step. Not tried with a real assistant yet; the tests use a scripted client and a fake pipe.
## 2026-12-15: Assistant bridge, step one (MCP)

Built the core half of `docs/plan-mcp.md`: `src-tauri/src/mcp_bridge.rs`, four commands (`assistant_configure`, `assistant_status`, `assistant_ready`, `assistant_answer`) and Settings > MCP and Tools with the two off-by-default switches (`assistantRead`, `assistantChange`, mirrored in `settings_clean.rs` and the shared fixtures). Turning either switch on opens a local pipe and writes `assistant-bridge.json` (endpoint and a new random token) in the settings folder, mode 0600 on Unix. Both off closes the pipe and removes the files. A request without the token is dropped and the connection closed. `ping` answers with both switches off so the companion can say why a tool is refused. Read tools (`get_*`, `list_actions`) need the read switch; every other name, including unknown ones, needs the change switch. Tool calls are forwarded to the interface as an `assistant-request` event and answered through `assistant_answer`; with no handler ready (as in this step) they answer "cannot answer that yet", and a silent interface times out after 8 seconds with a plain "busy" message.

One new dependency: `interprocess` 2.4 (0BSD or Apache-2.0) and its small helpers, credited in `ATTRIBUTION.md`. It is a local pipe, not a network crate, and the privacy guard still bans `std::net`. The pipe is in the core and tested on Linux with a real socket; the Windows named pipe uses the same code and is compiled by CI only. Nothing here is tried with a real assistant. The companion program and the read tools in the interface are the next two steps.

## 2026-12-15: The interface answers the assistant's read tools

`src/app/assistant/read-tools.ts` turns the open session into plain JSON for the nine read tools. Times go out in seconds, lists stop at 500 rows and say `truncated`, a missing session gives a plain sentence, and an unknown tool name is refused. App.svelte listens for `assistant-request`, answers through `assistant_answer` and tells the core it is ready only after the listener is in place (and not ready again when it goes away). The core still decides whether reading is allowed; this code never looks at the switches. Loudness for the session or one clip runs the same check as Check Loudness, so it can take a few seconds on a long session. Nothing here changes the session.

## 2026-12-15: The companion ships with the Windows installer and portable zip

The release workflow builds `altered-audio-mcp` with `continue-on-error`, adds it to the installer resources and copies it into the portable zip, the same way as the separator. A failed build ships a release without it. The release draft does not yet warn when it is missing; the Settings page will say so once the setup lines (step 4) show where the program is. Untried until a release is dispatched. Linux and macOS builds do not include it yet.

## 2026-12-15: Setup lines for assistants in Settings

Settings > MCP and Tools shows where the companion program is (next to the editor's own file) and, for Claude Desktop, Claude Code, Gemini CLI and local programs such as LM Studio, the exact lines to paste, each with a Copy button. When the build has no companion (a development build, or a failed release step) the page says so instead of showing lines. The lines come from `src/app/assistant/setup-lines.ts` and none has been tried against the real program yet; the page says that.
## 2026-12-15: Find Music and Identify Music, royalty-free replacement

Decision (project lead, same day): add a local Find Music scan before 1.0 and an optional Identify Music lookup after 1.0, with royalty-free replacement as the way to make a region usable.

Reasons and limits. Find Music is local and fits the privacy rules. Identify Music makes outside calls, so it is after 1.0, off by default and sends fingerprints only. Neither is a safety promise: a match is not a verdict, and removing vocals or altering a song does not make it licensed.

Correction (project lead, same day): the editor never bundles anyone's tracks, royalty-free or not, and has no easy hot swap that pulls or replaces music from another library. The user places their own track by the usual means (drag, Music Fit on that clip). Licensing is the user's responsibility. The Help menu may recommend outside sources of royalty-free music, as links that open in the browser through the allow list; the editor itself fetches nothing. The tool says nothing like "safe".

## 2026-12-15: Video panel keeps one picture size for both decoders (issue 493)

Dean found the picture shrinks by about 24 px in height when he switches from the system player to the Frame Decoder. The cause I found by reading the panel: the "Try hardware decoding" row appears only for the Frame Decoder, and the picture takes whatever height is left, so that row took 24 px from it. The row now always keeps its place and is hidden and disabled with the system player. Cost: system player users get a picture 24 px shorter than before. Not run here; Dean is asked to confirm.
## 2026-12-15: Network library answers, and the folder reader

Answers to the three open questions in `docs/plan-network-library.md`: the team can write with no lock (additions only, versions never overwritten), old versions are kept, and the UI name is Network Library. Reason for no lock: a lock file on a synced folder is unreliable, and additive writes cannot collide. Known limit: a shared folder cannot stop a deletion.

`library/network.rs` reads such a folder into an ordinary `Library` (scope Network) with item paths relative to the folder, so the existing panels and `item_path` work unchanged. A bad item, a missing audio file or a sync program's leftover is reported and left out, and never hides the rest. No commands, panel or Settings row yet. The JSON Schemas for the three file types (`network-library.json`, `item.json`, collection files) are not published yet; that comes with the commands step.

## 2026-12-15: Clean-up of stale status text

CLAUDE.md's "Current phase" paragraph still told the 0.1.6 story. It now points to `docs/roadmap-1.0.md` for what is built and open, and `docs/decisions.md` for history. The roadmap's network library and assistant connection rows and its suggested order now match the code (reader, commands and Settings page built; companion and nine read tools built).
## 2026-12-15: Network library commands and the per-machine folder setting

`network_library_create` and `network_library_scan` expose the folder reader to the interface. The folder path is the new setting `networkLibraryPath` (empty when not connected), saved on that machine only because the same drive has a different path on each computer. It is mirrored in `settings.ts`, `settings_clean.rs` and both settings fixtures. No panel or Settings row uses it yet.

## 2026-12-15: Network Library settings page

Edit > Settings > Network Library connects the shared folder (Connect, Create a new one, Disconnect), shows what it holds and anything in it that could not be used, and has two switches: open it read-only on this computer (on by default; a guard against slips, since only the folder's own permissions stop another program) and tell me on session open when items have newer versions (off by default, never replaces anything without asking). The page says plainly that browsing and copying items comes next. The two switches are mirrored in the settings store, the Rust cleaner and both fixtures. The Settings page for the assistant connection no longer says the companion is missing.

## 2026-12-15: Network Library in the Libraries panel (step 1, read only)

The Libraries panel list has "Open Network Library". It reads the folder set in Settings > Network Library and shows it as a library, read only. It is never added to the known list and never reopened at start, since the Settings page holds the folder. Adding, removing or editing items there is refused with a plain message until the add and update steps are built.

## 2026-12-15: Add to Network Library (step 2)

Right-click items in a show library: Add to Network Library. Each item is copied into the shared folder as a new item at version 1 (`items/<id>/v1.<ext>`, audio first, `item.json` last, temp name then rename). Nothing already in the folder is touched. Audio whose fingerprint (FNV-1a 64 bit, a change check and not a security hash) matches an item already there is skipped and named, so adding the same bumper twice makes one item. It is greyed out with the reason when no folder is connected, when read only is on (the default), or when the items are already network items. Adding to the shared folder is not an undo step: it only adds, and the app has no way to delete from the shared folder. Project lead decision 2026-12-15: manage the Network Library in the Libraries panel, with small dialogs only where a choice from a list is needed (Update, Export). Dropping files straight onto an open Network Library, origin tags, Update and Export come next.

## 2026-12-15: Export Network Library, and why the live library stays a folder

Export Network Library writes the whole shared folder, every version of every item, to one `.aaelib` file (a plain zip with `export-manifest.json` listing each file, its size and a fingerprint). It stores files uncompressed, skips sync leftovers, never changes the shared folder, and writes a temp name then renames. Progress shows in the panel. The live shared library stays a folder, not a zip: two people adding at once to one zip would overwrite each other or make conflicted copies, and every add would re-upload the whole file. Share the folder from the drive's own Share menu; the editor adds no accounts or network calls (project lead raised sharing 2026-12-15). Panel menu also gets Show Network Library Folder. Import from an `.aaelib` is next, so an export can be restored. Another product keeps its library backups as a zip with a manifest and the files inside. Only that workflow idea is used; the format, names and manifest are our own.

## 2026-12-15: Origin tags and Update from Network Library

Library items gain an optional `origin` (network library id, item id, version, fingerprint). The scan sets it on every network item, and Add to Network Library sets it on the new item, so copying an item carries its origin with it. In the Network Library, right-click: Copy to <show library> (one undo step; the copy is the show library's own, and removing it never touches the shared folder). In a show library, right-click: Update from Network Library. It rescans the folder, lists copies whose original has a newer version or different audio, and replaces only the ticked ones, keeping name, tags, notes and bins, as one undo step. Nothing is ticked by default and nothing is replaced without a click. The replaced file stays in the show library's folder (nothing is deleted). Sessions keep using the files they already point to. The `library` JSON schema is regenerated. The `networkLibraryCheckOnOpen` setting (off by default) now gives one notice when the editor starts, after settings and libraries load: it scans the Network Library and says how many copied items have newer versions. It never replaces anything.

## 2026-12-15: Restore from a Network Library export

Settings > Network Library has "Restore from an export (.aaelib)...". Pick the file, pick an empty folder (or the folder of the same library), and the folder is connected. Files already in the folder are never overwritten (a merge keeps them). Each file's size and fingerprint are checked against the manifest as it is written; a mismatch stops the import and removes the half-written file. Only plain relative paths under `items/` and `collections/` are accepted, so a crafted file cannot write elsewhere. The index file is written last, so a folder that has one is complete. A folder holding a different library, or other files, is refused.

## 2026-12-15: 0.75.7 prepared

Version files bumped to 0.75.7, with release notes and a hand test. The release draft is dispatched only after this merges and CI is green; the project lead publishes it. The MCP companion packaging step has not run in a release yet, so the first run is also its first test (`continue-on-error`, so it cannot block the release).

## 2026-12-15: 0.75.7 published

Published by the project lead. The release run built the assistant companion and added it to the Windows installer and portable zip (both steps succeeded). It has not been tried with a real assistant. The Network Library has not been tried on a real shared or synced folder. Docs updated to say so.

## 2026-12-16: Settings next to Help as an option, and a video playback log

Both come from issue #493 (Dean). (1) Settings > General: "Show Settings as its own menu next to Help" (off by default). It adds a Settings menu before Help with the same pages as Edit > Settings. Edit > Settings stays. (2) Settings > Video: "Write a playback log" (off by default). It writes one line per picture request to `video-playback.log` in the settings folder, on this computer only, fresh each time it is turned on: the time asked for, whether the picture came from the read-ahead line, was read on, or needed a seek, what each cost, and the pace estimates the decoder uses. Why: Dean's numbers show many seeks (340 ms each) during playback and pictures at 42 ms against a 40 ms budget, but we cannot reproduce it here, so one run of his files will show where the time goes. The log makes no network call and holds no file names.
## 2026-12-16: the assistant switches now reach the bridge

Turning on "Let an assistant read this session" did nothing: the code that opens the pipe watched `settings.current` inside a Svelte effect, and the settings store is not reactive state, so it ran once at start (switches still off) and never again. No pipe and no `assistant-bridge.json` were made, so the companion program had nothing to connect to. Found on Steve's PC by listing the settings folder. The bridge now listens to the settings store and applies a change only when a switch really changes, so saved switches also apply at start.

## 2026-12-16: old session files bring in clip volume and pan lines

The old Cool Edit sessions carry a line chunk (`envp`) with one entry per clip: volume points, then pan points, each with a position in samples from the start of the file and a value from 0 to 1. Ten real sessions parse to the exact end of the chunk, and the shapes make sense (dips under a voice, muted gaps, ramps). The import now turns flat lines into nothing and edited lines into clip volume (gain to dB) and pan (0.5 is centre) lines, cut at the clip end. What is not proven: that the first group is volume and the second is pan, that volume is linear gain, that pan 0 is left, and that points count from the file start rather than the clip start. No copy of the original program could be run to check, so the import notice says the lines are experimental. Lines on a clip that starts inside its file are placed as if it started at the file start, the same limit the import already has. Ramps run in dB between points, so a fade to silence drops faster than the original may have.
## 2026-12-16: Ripple Delete on all tracks closes up the markers

Insert Time already moved markers with the audio, and the Waveform editor's Delete did too, but Ripple Delete of a time selection on all tracks in the Multitrack view left them where they were, so markers drifted off their audio. It now uses the same marker rule as the Waveform editor (later markers move left, markers inside land at the cut, ranges shrink). One undo step. Ripple on a single track or on selected clips still leaves markers alone, since the other tracks keep their audio in place.

## 2026-12-16: old session files bring in track levels and where a clip starts in its file

Reading how a public converter lays out the old session records (ideas only, no code taken; the repo has no licence file) showed two fields we were not using. Each track record starts with a left and a right gain. The values in ten real sessions sit on whole dB steps (-11, -12 and so on), so the louder side is taken as the fader and the quieter side as the balance. Each clip record holds the sample where the clip starts inside its file, and the volume and pan lines count from the start of the file, so a line is now moved by that amount and points before the clip are dropped. A clip that starts inside its file now gets that start instead of the beginning of the file. The balance law and the fader meaning are read from the numbers and not checked against the original program, so the import notice marks track levels and lines as experimental.

The project lead approved two more ideas-only reference sources on 2026-12-16: ses2als (old session records, no licence file, nothing copied) and mpv (seek, pacing and hardware decode for the video work). Both are listed in CLAUDE.md under Reference sources.

## 2026-12-16: 0.75.8 prepared

Version files bumped to 0.75.8, with release notes and a hand test. The first dispatch of the release workflow failed on purpose at the version check because the files still said 0.75.7. The draft is dispatched only after this merges and CI is green; the project lead publishes it.

## 2026-12-16: macOS builds pinned to the macos-26 image

The last Mac builds were in 0.75.6. In 0.75.7 and 0.75.8 the two Mac release jobs and the Mac CI check waited 15 minutes for a runner that never came, then were cancelled with no steps run. Windows and Linux were not affected. The project lead wants Mac builds and every compatibility built up to 0.75.6 to keep shipping. A test on 2026-12-16 tried four images at once: macos-26 got a runner at once and passed, macos-15-intel started, while macos-15 (what the latest label points to) and macos-14 got none. The Mac jobs now name macos-26. If it stops getting runners later, try macos-15-intel for the Intel build.

## 2026-12-16: Release workflow gets a Mac-only option

Start a release with the new Mac only box ticked to build just the two Mac files and add them to the release that already exists for that version. It does not rebuild Windows or Linux, so the published installers and their signatures stay as they were. The manifest the updater reads and the checksum list are read back from the release and extended with the Mac entries, never rebuilt. Reason: 0.75.8 went out without Mac files because no Mac runner was available, and the project lead wants them attached to 0.75.8 instead of waiting for 0.75.9. The Mac files are built from main at the time of the run, which for 0.75.8 differs from the release only in docs and CI files.
## 2026-12-16: SoundCraft concepts may be adapted, plug-in hosting stays as it is

The project lead approved adapting original SoundCraft code and concepts that we lack. Both its licence files (MIT and Apache-2.0) were read; the code is dual licensed and GPLv3 can include it with the notices kept. AAF import there is a thin layer over the shared `craft-aaf` crate (about 430 lines of mapping in the app), so the plan is the craft-libs rules (pin, credit, optional until tested on a real file) plus a read of that mapping, and not a copy of their interface. OMF import and export and AAF export are not built there yet, so they are not available to adapt. The project lead does not want more VST3 hosting work: what exists stays, and new plug-in work is about compatibility. A public plug-in directory is used as a list of plug-ins to try against our host.

## 2026-12-16: Stale planning docs corrected, check before planning

The project lead pointed out that time and tokens were lost because older docs listed built work as not started. `docs/backlog.md` now opens with a warning and its stale headings and status rows are corrected (assistant connection, MIDI controllers, video, podcast tools, `.aup3` and `.aup4` import). `CLAUDE.md` now says to search decisions.md and the code before planning or saying something is missing, and to fix any stale note found in the same change. The roadmap and the format plan are the status documents.
## 2026-12-16: File format compatibility plan

The project lead asked for the other project, video and audio formats to be brought in alongside the other features, moving to Rust where it makes sense as each piece is built. `docs/plan-format-compatibility.md` lists what is built and what is open (AAF and OMF import on craft-aaf, `.aup3`, DAWproject, CAF and MP2 decode, Ogg and Opus export, odd-format import, H.265, VP9 and AV1, writing the mix back into video) with the rules each item follows.
## 2026-12-16: Video ADR after 1.0, Mac builds keep retrying

Video ADR (ADR cues, the visual pre-roll cue and loop regions for re-recording) moves to after 1.0 (project lead). Writing the mix back into the video file and the extra video codecs stay before 1.0. Mac builds: the Mac jobs get a runner only some of the time, so the project lead wants them retried until they build. If a release goes out without Mac files, the Mac-only run is repeated, and if it keeps failing the Mac files are held for the next release.

## 2026-12-16: 0.75.9 release prep

Version bumped to 0.75.9 in the five version files. Release notes and hand test written. The release carries the Mac builds (missing from 0.75.7 and 0.75.8 because no Mac machine was free; now on the macos-26 image), the frame line fix for issue 493, DAWproject import, CAF and MP2 decode, piano roll Quantize, the marker change tools for the assistant, and the vite security update. The 0.75.8 release is immutable, so its Mac files could not be added afterwards; the Mac only option of the release workflow is for a draft that is not yet published.

## 2026-12-16: CAF and MP2 files open

Turned on the `caf` and `mp2` features of symphonia (both MPL-2.0, the same licence as the rest of it, credited in `ATTRIBUTION.md`). CAF and MP2 files now open in the Files panel, the open dialogs and by drag and drop, and a renamed CAF is recognised from its first bytes. Tests open a quarter second tone of each (`src-tauri/tests/fixtures/tone.caf` and `tone.mp2`, made from a generated sine, no outside audio). Checked on Linux only; other CAF codecs (for example Apple lossless inside CAF) depend on what symphonia supports and are not promised. `docs/plan-format-compatibility.md` lists these as done.
## 2026-12-16: Vite updated to 8.3.7 (security alert 17)

Vite before 8.3.7 let a request to its dev server run code when the dev server is opened to the network. Our config binds the dev server to this computer only unless `TAURI_DEV_HOST` is set (phone testing), and the shipped app has no dev server, so it was not reachable in normal use. Updated anyway to the patched 8.3.7 line: package.json range `^8.3.7`, lock file pinned to 8.3.7. The lock file also gains the optional WebAssembly packages the new bundler lists. Do not set `TAURI_DEV_HOST` on an untrusted network.
## 2026-12-16: Backlog status check, first pass

Checked the October 2026 sections of `docs/backlog.md` against decisions.md and the repo. Confirmed built and marked: the Devices page crash fix, the macOS microphone files, the default working folder in Documents, Mono buttons, Channel Routing. Items that could not be confirmed quickly are marked not re-checked instead of being guessed. A full item by item pass of the rest is still open.

## 2026-12-16: The Mac-only run works on a draft, not on a published release

The first Mac-only run for 0.75.8 built both Mac files on the macos-26 image (the runner arrived within 10 minutes) and merged the Mac entries into the manifest and checksum list, then the upload failed with "Cannot upload assets to an immutable release". GitHub does not allow adding files to a release once it is published. Nothing on the published 0.75.8 changed. So the Mac-only option is for a release that is still a draft: start it before publishing. For a release that is already out, the Mac files go in the next version. The Mac build itself, on macos-26 with the project's current scripts, is confirmed to work.

## 2026-12-16: the macOS check no longer runs on pull requests

The informational macOS video job could not get a Mac machine from GitHub on many pull requests ("The job was not acquired by Runner of type hosted even after multiple attempts"). It never ran a step, but a cancelled job marked the whole run as failed, so green pull requests showed a red X. It now runs only on pushes to main. Pull requests still run Windows, Linux, the ASIO build, the privacy check and the separator check. The cost: a Mac-only break in the video code shows up after a merge, not before. The release workflow is unchanged and still builds the Mac files.
## 2026-12-16: MIDI quantize in the piano roll

Edit Notes has a Strength choice (100, 75, 50, 25 percent) and a Quantize button. It pulls the starts of the picked notes (all notes when none is picked) toward the current grid by that fraction, keeps lengths, and never starts a note before the clip. It needs Snap on and a grid, because the grid is what it rounds to. The button is inside the dialog, so it has no menu entry and no shortcut (none approved). The sums live in `quantizeNotes` (`midi.ts`) and `quantize_notes` (`midi_edit.rs`), tested against the same cases in `shared-fixtures/keys-tempo-midi.json`. Look and placement of the toolbar controls have not been seen by the project lead.
## 2026-12-16: Assistant change tools, markers first

The first group of change tools is markers: `add_marker`, `update_marker`, `remove_markers`. They answer only when Let an assistant make changes is on (the bridge already holds every non-read method to that switch). Each call is one edit labelled `Assistant: ...` in History, so one Undo takes it back. They are refused while a recording runs, check each id and length before editing, cap names at 200 and notes at 2000 characters, and offer cue and chapter kinds only. The companion lists them with `readOnlyHint` false and `destructiveHint` true for removal. The handler is `src/app/assistant/change-tools.ts`, tested with a stub view. Not tried with a real assistant yet. Next groups: playhead and selection, then clip edits.
## 2026-12-16: frame decoder seeks once a second in steady play (issue 493 log)

Dean's playback log (0.75.8) showed the frame decoder doing a slow SEEK (80 to 530 ms) about every second while the picture line was full and nothing had jumped. Every one of those requests (0.682, 2.162, 2.282, 2.402) sat exactly halfway between two pictures 40 ms apart. `take_ready` only took a picture within half a frame of the request, so a request exactly between two pictures missed on a rounding error, cleared the line and seeked. It now takes the nearest picture within half a frame with a rounding margin, and when two are equally near (the midpoint case) the earlier one, which is what a seek to that time gives (a first version took the later one and the pure-video test that compares the line with a seek caught it). A picture the decoder never delivered is covered by the one before it, and still misses on a jump back, a jump past the line or a new width. The "same picture again" check gets the same margin. Four unit tests cover it. This should remove most of the stop-and-go; the first MKV pictures after a real seek and the system player's lag on MKV are separate and still open. Not tried on Dean's files.
## 2026-12-16: DAWproject import

File > Import Session and Open now read `.dawproject` files (an open exchange format, a zip holding `project.xml` and the audio). Written from the published format description; no code taken from anywhere. Audio tracks come across with name, level, pan, mute and solo. Audio clips keep place, length, where in the file they start, fades and name; markers come across. Times use the first tempo (beats become seconds); tempo changes, plug-ins and effects, automation, note tracks and tempo warping are left out and named in the notice. Audio kept inside the zip is unpacked to a folder next to the project, `<name> media`, because a session needs real files; nothing already there is overwritten, each file is capped at 4 GB, and only plain relative paths inside the zip are accepted, so a crafted file cannot write elsewhere. External audio keeps its path; a file that cannot be found is still placed. Tested with a hand-built project and a real zip. Not tried on a file from a real DAW, so the notice is the only warning that something differed. Export is not built.
## 2026-12-16: roadmap lines checked against decisions.md again

The roadmap still said the Network Library panel, adding items, origin tags and Update were open. All of them were built on 2026-12-15 (see the entries from that day). The roadmap paragraph now lists what is built and what is open (placeholder handling, Download now, pulling by collection). The backlog's Analysis line said Not built; Frequency Analysis, Amplitude Statistics, Histogram and Find Problems are built, and only the Frequency Band Splitter is unchecked.
## 2026-12-16: AAF import plan written, no code

Read `craft-aaf` in craft-libs (MIT or Apache-2.0). It already reads and writes AAF and OMF 2.0 and has a strict turnover reader for external audio, so AAF import is a thin mapping and AAF export is cheaper than the older note said. Plan, build order and risks are in `docs/plan-aaf-import.md`. First step is the dependency behind a Cargo feature that is off by default, measured for compile time and size. A real AAF file from the project lead is needed before it is on by default, because the crate was tested only against Premiere layouts.
## 2026-12-16: free stretch of MIDI clips

In a MIDI lane, Alt+drag on a clip's right edge stretches the clip and its notes together, without snapping: every note's start and length scale by the same factor, so the clip plays slower or faster. A plain drag on the edge still changes only the length, snapped to a beat, and leaves notes where they are. This is the same Alt+drag the audio clips use for time stretch, so no new shortcut. It is one undo step, labelled Stretch Clip. The sums are `stretchClip` (`midi.ts`) and `stretch_clip` (`midi_edit.rs`), tested against the same cases in `shared-fixtures/keys-tempo-midi.json`. While dragging, the notes inside the clip are not redrawn at the new scale until you let go. Request from a tester; the look has not been seen by the project lead.

## 2026-12-16: assistant tool to change a track's mix

`update_track` joins the change tools. It sets a track's name, mute, solo, level (-60 to 12 dB, the fader range) and pan (-1 to 1) in one undoable step labelled `Assistant: Edit Track`. It needs the Let an assistant make changes switch, waits while recording, and checks the id and every value first. It cannot delete or add tracks. Not tried with a real assistant yet.
## 2026-12-16: second backlog check

Checked more backlog lines against decisions.md and the code, because the project lead keeps losing time to lines that say Not built about built things. Corrected: chapters inside MP3 and FLAC exports, the blank start window, Snap to Zero Crossings, Channel Mixer, Multiband Compressor and Expander, Delete Empty Tracks, track hiding, and the Quick Actions bar and Favorites menu. Each line says what was checked and what was not. About forty other open claims in the backlog and the 157 project notes are still unchecked, and the backlog keeps its banner saying it is a wish list, not status.
## 2026-12-16: AIFF export, larger start window

The project lead showed a long list of formats another program saves and asked for ours to match where it makes sense. We now write AIFF: whole-number PCM at 16 or 24 bits, big-endian, with the sizes patched in at the end (`src-tauri/src/export/aiff.rs`, no new dependency). It stops at 4 GB with a message that points to WAV. It has no tags or chapters yet. Dither works as for FLAC. It is in the Export, Batch Convert and Save As format lists under the less common formats. Tests: the 80-bit rate bytes, sizes and byte order, odd-length padding, and a write and decode round trip at both depths. Not done: AU and CAF (same kind of job, next), Ogg and MP2 (an encoder with a checked licence is needed first), WMA and Monkey's Audio (not planned). The start window keeps its 480 by 260 size. The logo picture was cropped to its artwork and its background made see-through (it is still a 2124 px wide picture, so it stays sharp), and it now shows at 430 px instead of 340 px with padding, so the title is about 60 percent bigger. A true vector logo would need the original artwork file; the brand folder holds an older design.

## 2026-12-16: first real AAF file

The project lead supplied a Premiere Pro AAF with external audio. The crate's strict reader refuses it because the descriptor length is in video frames, not samples (details in `docs/plan-aaf-import.md`). The fixture is kept in `src-tauri/tests/fixtures`. AAF import stays off until a reader accepts this file. Nothing in 0.75.9 depends on it.

## 2026-12-16: CAF export

CAF joins AIFF as a written format: whole-number PCM, 16 or 24 bit, little-endian samples, eight-byte sizes (`src-tauri/src/export/caf.rs`, no new dependency). Same lists and limits as AIFF (no tags or chapters), tested by writing and decoding at both depths. AU is left out: our decoder cannot read AU, so every export check that decodes the result would fail.
## 2026-12-16: swing for quantize

Quantize in the piano roll (Edit Notes) gets a Swing choice: None, Light (10%), Medium (25%) and Heavy (50% of a grid step). Every second grid line is pushed later by that amount, and strength still decides how far each note moves. The TypeScript and Rust versions (`quantizeNotes`, `quantize_notes`) are tested against the same fixture cases. No shortcut or menu entry (dialog only). The idea came from reading a list of what a free music program offers (ideas only, no code).

## 2026-12-17: markers that follow a clip

Decided by the project lead: markers move with clips. A marker can now be attached to one clip (`clip_id` on the marker, optional, saved in the session; old files load unchanged). When any edit changes that clip's start, the marker moves by the same amount in the same undo step. This covers drags, nudges, ripple deletes, pastes and the assistant's edits, because the store adds the marker move in one place (`followMarkers`, `src/panels/markers/marker-follow.ts`). Attach and detach are in the marker right-click menu (ruler flag and Markers panel): Attach to Clip picks the clip under the marker, a selected clip first. A marker is never moved twice: an edit that already moves the marker itself is left alone. Dragging the marker itself keeps it attached and changes its offset. Deleting the clip leaves the marker where it was, and the stale link is ignored. Added the same day: an attached marker draws a solid line on the lanes and shows a small clip tag in the Markers panel, and splitting a clip hands a marker that sits in the right part to the new right clip (TypeScript and the Rust twin, one shared fixture case). No new shortcuts.

ProWave added to the CLAUDE.md reference list as ideas only (project lead, 2026-12-17).

## 2026-12-17: Open source notices in About

Help > About gets an "Open source notices" button that opens a searchable list of every Rust crate and npm package that ships in the app, with its version and licence. The list is a saved file, `src/assets/third-party.json`, built by `scripts/gen-notices.mjs` from `cargo metadata` (normal dependencies only) and `package-lock.json` (runtime dependencies only), so the app never reads the network to show it. It includes crates used only on some systems, and the dialog says so. Why: MIT, Apache and BSD licences ask for their notices to travel with the program, and ATTRIBUTION.md covers adapted code, not every dependency. The file is regenerated at every 5th release (added to `docs/doc-review-checklist.md`). A test checks the file's shape. No new shortcut.
## 2026-12-17: a test that the audio callback never allocates

The rule that the audio thread never allocates, locks or does I/O was only a comment. `the_audio_callback_never_allocates` in `engine/transport.rs` now runs the real output mix several times (including a run that ends in an underrun) and fails if it allocates even once. It uses the dev dependency `allocation-counter` (MIT or Apache-2.0, licence checked, credited in ATTRIBUTION.md, never shipped). We cannot write our own counter because the project forbids unsafe code. The test also proves the counter sees a known allocation. Idea taken from reading ProWave (ideas only, no code). Not covered yet: the recording callback and the plug-in host path.


## 2026-12-17: the playback log gets the page's own timing (issue 493)

Dean's 0.75.9 log showed the decoder reading each picture in about 15 ms with a full line, yet the page asked for a new picture only every 70 to 80 ms (about 13 a second). The log only held decoder time, so the part after it (moving a full-size RGBA picture into the page, then painting it) could not be seen. With the playback log on, the panel now adds one line per picture to the same file: `page  at=..  get=..ms  paint=..ms  gap=..ms  size=WxH`, sent in batches of 25 so the log itself does not slow the panel. The text stays on this computer. Reading of the earlier log: the decoder is not the slow part, so another decoder would not help; the next steps (smaller or YUV pictures, asking for the next picture before painting the last) wait for these numbers and for Dean trying Settings > Video > Automatic sharpness.
## 2026-12-17: a setting to attach new markers to clips

Attaching a marker to a clip stays a menu choice by default, because a marker pinned to the timeline is just as common a wish. Settings > Editing now has "Attach new markers to the clip under them" (`attachMarkersToClips`, off by default, project lead's call). When on, any `add_markers` op (also inside a batch) gives each marker that has no clip the clip under its position, a selected clip first, as part of the same undo step. Markers over no clip stay free. The rule lives in one place, `attachNewMarkers` in `marker-attach.ts`, called by the session store next to `followMarkers`, so every way of adding a marker is covered. The setting is in the Rust settings cleaner and the shared fixture too.

## 2026-12-17: picture sharpness while playing starts at Automatic (issue 493)

Dean's log shows the decoder is quick (about 15 ms a picture) and the time goes on carrying a full-size picture into the page and painting it; the playhead updates wait behind that work, so pictures are asked for only about 13 times a second. A smaller picture is the cheapest cut in that cost, and Automatic only shrinks when the computer cannot keep up and returns to full size when playback stops. Full size had been the default since 0.75.x because two testers disliked the softening; the project lead asked for the fix to come first (2026-12-17). The default is now Automatic. A saved "Full size always" cannot be told from the old default, so a new `videoAutoRev` setting moves everyone to Automatic once; anyone who then picks Full size again keeps it. Both the TypeScript and Rust cleaners and the shared fixtures carry the rule. Not done: sending the picture as YUV. Every decoder (system, built-in, macOS) hands back converted RGBA today, so that would change three decode paths and could not be tried here; it waits for the page timing lines in the playback log (PR 660) to show the carry and paint split.

## 2026-12-17: craft-sf2 added (SoundFont reader, nothing plays it yet)

Project lead: "Take whatever we don't already have and build it in now if it's working. Add craft-i18n, craft-captions, craft-sf2." This is the first of the three, one crate per change under the craft-libs rules of 2026-11-29.

- **What.** `craft-sf2` from the pinned craft-libs revision (0ebc591), MIT OR Apache-2.0, 510 lines, one dependency (`thiserror`, already ours). `src-tauri/src/soundfont.rs` wraps it: `describe_file` and `describe_bytes` return the font name, the sample count and the presets (name, bank, program, zones), and refuse files over 512 MB or damaged files.
- **Test.** A real SoundFont file is written with the crate's own test writer into a temp folder, read back and described; a cut-off file and junk bytes are refused.
- **What it does not do.** There is no sampler, so a MIDI track without a VST3 instrument still makes no sound. The reader is the first half of that; the second half (playing zones, loops and envelopes on the render thread) is its own piece of work and is not started. No menu entry, setting or shortcut was added.
- **Privacy and size.** The crate has no network code; the privacy guard passes.


## 2026-12-17: video pictures asked for several at a time (#493)

Dean's 0.75.11 playback log (350 `page` lines, Frame Decoder, a 500x281 panel) found where the time goes. The decoder reads a picture in about 14 ms and painting takes 0.1 ms, but the page waited about 63 ms per picture (median) and asked for them strictly one at a time, so playback topped out near 16 pictures a second. That is the half-speed look, and it is why a smaller panel and Automatic sharpness changed nothing: the cost is the round trip between the page and the decoder, not the picture size or the paint. The earlier guess (carrying and painting a full-size picture) was wrong and is withdrawn.

- **Change.** `VideoPanel.svelte` keeps up to 3 requests out at once while the playhead moves forward in small steps (the same video, less than half a second ahead of the last request). Any other request (a jump, a new file) still waits for the ones in flight, so a stale request cannot cause a wasted seek. The decoder already queues requests in order on its worker thread, so nothing changed in Rust. A picture that arrives after a newer one is on screen is dropped.
- **Picture size control.** While pictures overlap, the Automatic sharpness measure uses the time between pictures, not one round trip, so it does not step the size down for a delay that is now hidden.
- **Not verified here.** The workspace has no Windows web view, so the gain is untested. The playback log's `page` lines will show it: `gap` should fall toward the decoder's 14 to 25 ms. If the round trip itself turns out to cost per byte (about 40 ms for 560 KB), the next step is sending less (a YUV picture is 3/8 the size) or drawing from Rust.
## 2026-12-17: craft-captions added (caption files, no transcript yet)

Second of the three crates the project lead asked for on 2026-12-17.

- **What.** `craft-captions` from the pinned craft-libs revision (0ebc591), MIT OR Apache-2.0. It pulls in `craft-time`, `craft-timeline`, `craft-xml` (same revision and licence) and `quick-xml` (MIT). `src-tauri/src/captions.rs` wraps it: `read` takes SRT, WebVTT, SCC, MCC, EBU STL, TTML, ASS and others and returns plain cues in seconds with the reader's warnings; `write` writes SRT, WebVTT or TTML; `chapter_cues` turns chapters into cues by the same rule as the Publish Package's chapter file. Files over 64 MB are refused.
- **Tests (real output).** The chapter WebVTT that the Publish Package writes today is read back by the crate and matches the chapters; every written kind reads back with the same times and text; an SRT with a missing index, dot milliseconds and inline tags reads correctly; junk and bad numbers are refused or handled without a panic.
- **Not changed.** `chapters_vtt` in `publish.rs` still writes the chapter file; it works, and replacing it needs a measured gain (rule 7 of 2026-11-29). No menu entry, setting or shortcut was added.
- **Why it waits.** Transcription is not built, so there is no transcript to export or caption yet. When it exists, its export (SRT, WebVTT, plain text) goes through this module and Publish Package gets a transcript file.


## 2026-12-17: craft-i18n held for a later date

Project lead asked for craft-i18n with the other two crates, then chose to hold it. Reasons recorded: the interface is Svelte in the web view, which already has plural rules, number and date formats, language names and right-to-left handling (`Intl`); the crate targets Rust-drawn interfaces and adds about 85 crates; and the real work (pulling English strings out of the Svelte files) is the same either way. When localization starts: a small TypeScript layer with one JSON catalog per language, fallback from region to language to English, menus and Settings first. If the interface moves to Rust drawing, look at craft-i18n again and keep the catalog format close to its own. Plan: `claude/plan-localization-2026-11-19.md` in the Project.

## 2026-12-17: a shorter route for video pictures, and a privacy guard exception for it

Next step after the page timing: the round trip for one picture is about 60 ms against about 14 ms of decoding (see the entry on several pictures at once). Tauri sends every command over the web view's fetch path and its routing and permission layer. Its own notes point to a custom URI scheme for heavy binary traffic.

- **What.** The core answers a new `altvideo` address with the same picture bytes as the `video_frame` command (`serve_frame`, `frame_bytes` in `commands/video.rs`; `parse_frame_query` is unit tested). The page fetches `altvideo` through `src/app/video-fast.ts`. If the web view refuses the fetch, the page uses the command route for the rest of the run; a real error from the core is reported as before. Setting `videoFastRoute`, on by default, Settings > Video: "Fetch pictures straight from the program". Dean can turn it off to compare. The playback log's `page` lines now end with `route=fast` or `route=standard`.
- **Privacy guard exception (project lead, 2026-12-17).** `scripts/check-privacy.mjs` bans `fetch()` and any `connect-src`. Two narrow exceptions now exist, both checked by the guard: `fetch()` is allowed in `src/app/video-fast.ts` only, and only for an address built by `convertFileSrc("frame", "altvideo")` with no other address in the file; and `connect-src` may list only `'self'`, `ipc:`, `http://ipc.localhost`, `altvideo:` and `http://altvideo.localhost`. Nothing here reaches the network: the scheme is answered inside the program. A test run of the guard confirmed it still fails for a `fetch` anywhere else, an address in the allowed file, or a remote host in the policy.
- **Also.** While the log is on, the system player's offset from the playhead, speed, seek state and dropped pictures are written once a second (`player` lines), because Dean reports the MKV picture still behind the sound after a seek and the log has no data on that path yet. No change to the sync code until those lines show the size of the lag.
- **Not verified here.** The workspace has no Windows web view. Whether the shorter route is faster is for Dean's next log to show; the `route=` field says which route each picture took.

## 2026-12-17: network library notices a file that is still in the cloud

Reason: a cloud-synced library folder can list an item whose audio bytes are not on the disk yet. The scan now checks the Windows offline and recall attributes. Such an item stays in the list and the scan adds a plain notice that the sync program fetches it on first use. Other systems report nothing, because they have no reliable flag. Not built: a Download now button (reading the file already makes the sync program fetch it), and pulling items by collection. Tests cover the attribute bits and an ordinary file; the real placeholder case needs a OneDrive folder on a PC.

## 2026-12-17: backlog lines 3l to 3w marked built

Checked nine backlog lines that still said Not built (3l fade handles, 3m waveform contrast, 3n ruler and 4 hour cap, 3o drag auto-scroll, 3p Alt+wheel track height, 3t fade bending, 3u panel tabs, 3v QuickPass Fix by, 3w tab order) against decisions.md (2026-10-22 entries for the 0.1.9 batch and the fade bend) and the code (`fadeGain` takes the curve in `LaneCanvas.svelte`, the edge scroll in `timeline.ts` and `EditorPanel.svelte`, the tab order in `docking/registry.ts`). Each now says Built. Not re-checked: 3r (effect editor layouts), 3s (the effects exist: reverb, echo, modulation and stereo files are in `dsp/effects`, but the preset list was not compared) and 3y (clip menu audit). The backlog still stands as a wish list, not status.

## 2026-12-20: Rust twin for the Spectrum overview rules (batch 63)

`src-tauri/src/spectrum_overview.rs` copies `src/panels/editor/spectrum-overview.ts`: how a file is cut into overview chunks under a memory budget, which chunks a view needs, the build order (opening stretch first, then nearest the view's centre), coverage, and the cache that drops idle or over-budget overviews while keeping the one in use. `shared-fixtures/spectrum-overview.json` is made from the TypeScript and read by `spectrum-overview-fixture.test.ts` and `tests/spectrum_overview_fixture.rs`. The Rust cache holds sizes only; picture bytes stay with the drawing code. Nothing in the app calls it yet. Why: the Spectrum view is step 2 of the native interface list, and these rules are pure. The TypeScript stays until the native view replaces it. Checked here with `cargo test` and `clippy -D warnings` in a scratch crate and with vitest, because this Linux box lacks the GTK headers for the full crate; CI runs the full build.

## 2026-12-20: Rust twin for the marker attach rules (batch 64)

`src-tauri/src/marker_attach.rs` copies the clip choice in `src/panels/markers/marker-attach.ts`: which clip a marker at a position attaches to (a selected clip first, else the first in track order, both edges count), whether a marker's clip still exists, and which new markers join a clip when "attach new markers to clips" is on (markers that already carry a clip, or sit over none, are left alone). The caller gives each clip's end, as with the overlap rule. The batch walk over ops stays with the command stack. `shared-fixtures/marker-attach.json` is made from the TypeScript (20 cases over five sessions and four selections) and read by `marker-attach-fixture.test.ts` and `tests/marker_attach_fixture.rs`. Not called from the app yet. `area.ts` was looked at and left: it reads the page's elements, so it is not pure.

## 2026-12-20: Rust twins for Normalize and the waveform RMS combining (batch 65)

`src-tauri/src/normalize.rs` copies `src/panels/editor/normalize.ts` (target kinds and limits, level by side, the gain plan for both sides together or each alone, the 24 dB up and 96 dB down limit, the plain-language reasons, the History label), using `js_compat` for the rounding and the one-decimal text so the wording matches. `src-tauri/src/rms_overview.rs` copies `rmsOver` from `src/panels/editor/rms.ts`: steps combined by power, a very wide pixel sampled evenly. Fixtures `shared-fixtures/normalize.json` (378 plans, 63 levels) and `rms.json` are made from the TypeScript and read on both sides. Not called from the app yet. One test-only change: `serde_json` gets `float_roundtrip` in `[dev-dependencies]`, because the default parser read a fixture number one bit off and a sum then differed in the last digit; it adds no crate.

## 2026-12-20: Rust twins for the scrubber and the stretch settings view (batch 66)

`src-tauri/src/scrubber.rs` copies `src/panels/editor/scrubber.ts`: audible scrubbing restarts playback at the pointer at most every 70 ms, skips a repeated position, does nothing when the setting is off or playback was already running, and on release pauses (only if it started) then seeks. It returns the transport actions instead of calling the transport, so the caller keeps the async part. `src-tauri/src/stretch_settings.rs` copies `settingsOf` and `varispeedSemitones` from `src/panels/properties/clip-props.ts` (what the Properties panel shows for a clip's stretch: mode, type, percent, pitch, advanced settings with defaults filled in; a looped clip shows as not stretched). The clip-change half of `clip-props.ts` stays with the stretch length rules. Fixtures `shared-fixtures/scrubber.json` and `stretch-settings.json` come from the TypeScript and are read by `scrubber-fixture.test.ts`, `tests/scrubber_fixture.rs` and `tests/stretch_settings_fixture.rs`. A module named `clip_props.rs` already holds the channel mix and Music Fit lines, which is why the new one has another name. Not called from the app yet.

## 2026-12-20: Rust twin for the Network Library update rules (batch 67)

`src-tauri/src/network_updates.rs` copies `src/stores/network-library.ts`: which copied library items have a newer version or different audio in the Network Library (items from another network library, items gone from it and items already current are left out), the per-library counts, and the one-line notice with its singular and plural wording. It reads only the item ids and origin fields, so any library shape can be passed. `shared-fixtures/network-updates.json` is made from the TypeScript and read by `network-updates-fixture.test.ts` and `tests/network_updates_fixture.rs`. Not called from the app yet.

## 2026-12-19: Mark Breaths (experimental)

Effects > Mark Breaths (experimental) adds a marker over each breath found in the selected clips, as one undoable step. The finder (`src-tauri/src/breath_detect.rs`) tells a breath from quiet speech by the sound, not only the level: a breath is airy (energy above 2 kHz), has no steady pitch, sits 12 to 40 dB under the speaker's usual level, lasts 0.15 to 1.5 seconds and is next to speech. Quiet voiced speech has a pitch, so it is left alone. The numbers are starting values to be tuned by ear. It only marks; it never cuts. No new shortcut. QuickPass is unchanged; joining the two is a later step once the finder has been judged by ear.

## 2026-12-20: Native Waveform preview pictures, checkable on a laptop

Project lead: build the native work so it can be checked visually from a laptop, not only the main PC, and stop adding Rust twins that nothing uses. `src-tauri/src/native_wave_preview.rs` draws what the native Waveform surface draws (background, selection, level and time lines, lane dividers, the waveform columns, the playhead) on the processor, following `os-surface/src/native_wave.wgsl` line by line, and writes a PNG with no new crate. `cargo run --example native_wave_preview -- <folder>` writes mono, stereo and zoomed-out pictures; the Linux CI job runs it and uploads them as the `native-wave-preview` artifact, so any computer with a browser can look at them. The shader stays the source of truth; this file is the copy to fix if they differ. It cannot show what depends on the graphics card, its driver or the window system, which is where the reported junk on Dean's machine likely sits.

Found while writing it: the shader draws the lane centre line only where `abs(y - mid) < 0.5` at the pixel centre. With an even lane height the middle sits between two pixel rows, each exactly 0.5 away, so no row is drawn. An odd height draws it. The test `centre_line_follows_the_shader_rule` pins today's behaviour. Not changed here: whether the page drawing shows the line at even heights needs a look on the PC before the shader is touched.

Next step, not done: render the real shader offscreen on a Windows CI runner with the software adapter (WARP) and upload that picture beside this one, so the GPU path itself is compared, not only its logic.

## 2026-12-20: Edit Lists can bake in Voice Chain effects

File > Export > Edit Lists has a new box, Bake in Voice Chain effects. Ticked, each playing clip is rendered with its own and its track's Voice Chains, gain, fades and automation to its own 24-bit WAV in a "<session> Media" folder beside the edit list, and the EDL, OTIO, Premiere XML or FCPXML points at those files, so another editor plays the processed sound at the same cuts. It reuses the Merge Clips render (`clip_only`), so track volume, pan, buses and the Master are not applied, and a note says so when they are set. The session itself is never changed: the writers get a flattened copy. Existing files are never overwritten. The marker EDL ignores the box. Chosen by the project lead as the answer to "can I open my session in another editor" (issue 311). A full-project export for other DAWs (DAWproject) stays open.

## 2026-12-19: Pull from Network Library (by bin)

The Libraries panel right-click menu has Pull from Network Library..., which lists the Network Library's bins with how many items in each the open library does not have yet. Ticked bins are copied with the same origin tags as a single copy. It adds only. A copy already held, of any version, is never replaced (Update from Network Library does that), and nothing in a session changes. Chosen by the project lead as the default (add-new-only, button in the panel).

## 2026-12-20: Rust twins for the keymap and the settings search (batch 68)

Project lead: keep building the Rust versions of features, each ready to swap in as it is completed, until Svelte, TypeScript and Tauri can be removed with a hot swap. `src-tauri/src/keymap_state.rs` copies the `Keymap` class in `src/keymap/keymap.ts`: shipped defaults plus the user's changes, assigning a chord (taking it from whoever held it), clearing, resetting one action or all, loading changes with the chords cleaned up, and which action a chord runs. Bindings keep their insertion order because the first holder keeps a chord that a hand-edited file lists twice. It uses the existing `chord.rs` parser. `src-tauri/src/settings_search.rs` copies `words`, `searchSettings` and `snippetAround` from `src/app/settings/search.ts`, counting positions in UTF-16 units like the TypeScript so accents and emoji cut the same. Not ported on purpose: reading page text out of the dialog's Svelte markup (`visibleText`, `pageTexts`) and the DOM highlighting, which exist only because the pages are Svelte; a native settings window supplies its own page text. Fixtures `shared-fixtures/keymap.json` (three scenarios, one with the shipped defaults) and `settings-search.json` (the real page index plus accented and emoji pages) come from the TypeScript and are read on both sides.

## 2026-12-20: Rust twin for the action registry (batch 69)

`src-tauri/src/action_registry.rs` copies `ActionRegistry` from `src/app/actions.ts`: actions by id with optional enabled, checked, label, reason and visible parts; overlays that stand in for an action while a condition holds (the newest that holds wins); unregistering only when no newer action took the id; running only an enabled action; and the Repeat Last Command target, set only by the repeatable commands. This is what a native menu, shortcut table and toolbar all sit on. `run` is synchronous; an action with async work starts it inside. `shared-fixtures/action-registry.json` drives three scenarios from the TypeScript with flag-controlled actions, and both sides replay them. Not called from the app yet.

## 2026-12-20: Rust twin for markers following their clip (batch 70)

`src-tauri/src/marker_follow.rs` copies `followMarkers` from `src/panels/markers/marker-follow.ts`: a marker attached to a clip moves by the same amount as the clip whenever an edit changes the clip's start, looking inside batches, never moving a marker the edit already moves itself, never below 0, and doing nothing when no clip with a marker moves. It works on the few facts it reads (clip starts, the markers' clip and position, the clip and marker changes of the edit) and returns the marker moves; the caller adds them as one more `set_markers` step inside a batch. `shared-fixtures/marker-follow.json` holds 48 cases made from the TypeScript (four marker sets against twelve edits, nested batches included) and both sides replay them. Not called from the app yet.

## 2026-12-20: Rust menu model and shipped shortcuts (batch 71)

`src-tauri/src/menu_model.rs` reads the menu bar as data (menus, submenus, items with their pending reason, pop-up lists, dividers, the Settings menu placed before Help) from `shared-fixtures/menus.json`, and answers `menu_action_ids` and `command_list` like the TypeScript, so a native menu bar can be built from it. Same pattern as `data/docking.json`: the file is the menus in `src/app/menus/model.ts` written out, and `menu-fixture.test.ts` fails when they differ (write the file again with `UPDATE_FIXTURE=1`). `keymap_state::default_bindings()` now reads `src/keymap/default.json` at build time and canonicalizes it, so the Rust keymap starts from the same shipped shortcuts; a test checks it against the TypeScript's and that no shipped chord is bound twice (the Rust reader sorts keys, which could only matter for a chord held twice). Not called from the app yet.

## 2026-12-20: Rust twins for theme, listening mute and ASIO names (batch 72)

`src-tauri/src/shell_rules.rs` copies three small shell rules: the three theme choices with their labels and hover text and which theme to draw (`effectiveTheme`, with Sync with System following the computer), the L and R listening buttons (which side is the only one heard, what a solo press does including a second press bringing both back, and what a mute toggle does), and the remembered ASIO input channel names with the `Mic 1 (1)` or `Channel 3` picker label, including channel numbers below 1. `shared-fixtures/shell-rules.json` is written by `src/app/shell-rules-fixture.test.ts`, which runs the real TypeScript (the listening store with the engine call mocked) and fails when the file is stale (`UPDATE_FIXTURE=1` writes it again); the Rust test replays it. Not called from the app yet.

## 2026-12-20: Rust twin for the Presets menu, and two more shell rules (batch 73)

`src-tauri/src/preset_menu.rs` builds the Voice Chain Presets pop-out as a tree, like `presetMenu` in `src/panels/voice-chain/preset-menu.ts`: starred presets in star order (a name that is gone is skipped), the user's own, the Voice Chains grouped by category with their one-line descriptions (a chain with no description falls in Cleanup), the single-effect groups, and the export and import rows. Each row carries what choosing it does as data (`RowAction`), so any toolkit can draw it. The descriptions come from the `info` table of `data/voice-presets.json` through `info_from_json`. `shared-fixtures/preset-menu.json` is written by `preset-menu-fixture.test.ts` from the real TypeScript with the real built-in presets (six cases), and that test fails when the file is stale. `shell_rules.rs` also gets `is_fresh` (how long a request to open a Properties section stays valid) and `clamp_box` (keeping a floating effect window's title bar on screen), checked by the shell-rules fixture. Not called from the app yet.

## 2026-12-20: The swap seam (shadow and swap modes for the Rust copies)

Project lead: build the seam that lets the Rust copies run beside the TypeScript, so features can be swapped one at a time. `AAE_TWIN_CHECK` (unset, `1`/`shadow`, or `swap`) picks the mode; unset is off and then the interface never calls the core for this, so the running app behaves as before (a Vitest check asserts the rules' answers and that nothing is asked). Core: `src/twin_check.rs` answers five rules by name with the same JSON the TypeScript returns (`normalize.plan`, `normalize.label`, `settings.search`, `network.notice`, `stretch.settings`) and compares two answers; `commands/twins.rs` has `twin_mode`, `twin_compare` (refuses when off, logs differences to `twin-parity.log` in the settings folder, capped at 1 MB) and `twin_run` (swap mode only). Interface: `src/app/twin.ts` with `twinShadow` for sync rules (the TypeScript answer is always the one used) and `twinCall` for async callers (Rust answer, TypeScript fallback). The shapes are checked by feeding every case of the existing shared fixtures through the Rust side (`tests/twin_check_fixture.rs`). Alternative considered: a setting in the Settings dialog. Rejected for now: it would change the settings file format and the backup tests, and the variable keeps the normal run untouched. How to use it: `docs/swap-seam.md`. Not verified in the running app: this box cannot run it; the commands are registered in `lib.rs` and the Linux and Windows builds on CI compile them.

## 2026-12-20: Three more rules behind the swap seam

`marker.follow` (`followMarkers`), `marker.attach` (`clipForMarker`) and `theme.effective` (`effectiveTheme`) join the five rules the seam can answer. Their Rust inputs and outputs are checked against the existing marker follow, marker attach and shell rules fixtures (`tests/twin_check_fixture.rs`), and a Vitest check confirms the hooks send what the core needs and build nothing while the seam is off. `twinOn()` lets a hook skip building a big input (the clips of a session) when the seam is off. Project lead: build more in tandem so it can all be tested, then swap once the bugs in the Rust parts are worked out in tests.

## 2026-12-20: Rust twins for the marker menu and the assistant read tools (batches 74 and 75)

- **Marker menu (`marker_menu.rs`).** `markerMenuItems` as a tree of rows, each with what choosing it does as data (go to, show in panel, rename, set the playlist to these ids, change the marker with this label, delete). It reuses `markers.rs` for the playlist toggle, the range length and the type change. Design call: the TypeScript menu holds closures, so the Rust rows hold an action value instead; a native menu draws the rows and acts on the value. 40 cases (five markers against four dependency sets) are written from the real TypeScript by `marker-menu-fixture.test.ts` and replayed in Rust. Not hooked into the seam: the TypeScript builds closures, not data.
- **Assistant read tools (`assistant_read.rs`).** `answerRead` for the tools that only read the session (list actions, history, session, tracks, clips, markers, selection and playhead), working on the session as JSON so the bridge can answer with no web view. Same error words, same 500-row cut. `get_loudness` needs a measurement: the module checks the clip id and then says the measurement answers it. 54 cases (three sessions, eighteen calls) from the TypeScript in `read-fixture.test.ts`. This one is behind the swap seam as `assistant.read` (shadow only; `get_loudness` is left to the TypeScript), since assistant calls are rare and the input is the whole session.

## 2026-12-20: Rust edit stack with commands (batch 76)

Project lead: port the edit stack. `src-tauri/src/undo_stack.rs` is the Rust `UndoStack` and `CompoundCommand` from `src/commands/undo-stack.ts` and `compound.ts`, built on the history rules that were already in `undo_history.rs` (entries, merging, the cap, the save point, stash and restore). A `Command` has a label, `do_`, `undo` and an optional `merge_with` (given the incoming command, which it can look at through `as_any`). `execute` runs the command first and records it only if it succeeded; a failed `undo` or `do_` leaves the position where it was; `jump_to` stops at the first failure; a compound command rolls its finished children back when one fails and returns the rollback's own error if that fails too; compound commands never merge. Two things the TypeScript did with a queue and a guard hold by construction here: commands run one at a time because they are synchronous, and a command cannot call the stack from inside itself because the stack is borrowed while it runs. `shared-fixtures/undo-stack.json` (eight scenarios of recording commands, including failing ones) is written from the real TypeScript by `undo-stack-fixture.test.ts`, which fails when the file is stale, and the Rust test replays it comparing the calls, their order, the errors and the history after every step. The mixer op builders (`bus_op`, `track_op`) were already in Rust (`mix_routing.rs`, `panel_nav.rs`). Not on the swap seam, because the stack is stateful, not a call with an answer. Not ported yet: `AutoTake` and the MIDI `Controller`; their pieces (the take, the automation lanes, the controller map and feedback, the mixer ops, and now the stack) are all in Rust, so the next step is the two state machines themselves.

## 2026-12-20: Rust automation recording and hardware controller (batches 77 and 78)

Project lead: keep converting, as strict 1:1 ports that change nothing in the running app.

- **`auto_take.rs`** is `AutoTake` from `src/app/auto-take.ts`: a take starts at Play (Write lanes that exist start writing at once and hold their value over the lane), a moved control is heard at once without an undo step, and at Stop the controls go back where they were and the lanes take what was written as one "Record Automation" step (a batch when two owners wrote). It uses the take in `auto_record.rs` and the lane helpers in `auto_lanes.rs`, which were already in Rust. What the app provides (session, playhead, ops, the engine's held values, the effect catalog, ids for new lanes) comes through `AutoTakeDeps`.
- **`controller_engine.rs`** is `Controller` from `src/app/controller/controller.ts`: messages from fader boxes and surfaces become the same edits the mouse makes (through the take when one records), banking, the Mackie touch sensors, relative encoders, learning, and feedback to the surface (only what changed is sent; a fader being moved is left alone and gets its position when let go). It uses `controller_map.rs`, `fader.rs`, `mix_routing.rs` and `panel_nav.rs`.
- **Design call, to mirror the TypeScript exactly:** the TypeScript starts timers with callbacks. Here the app starts the timer through the dependency (`set_timer`) and calls `Controller::fire_timer(handle)` when it runs out, which does what the callback did; a cleared timer never fires. `learn()` returns an id, and `cancel_learn(id)` does nothing once a later `learn` has taken over, like the TypeScript's check that the learner is still the same function. `commit` and `apply_direct` are synchronous calls here; the TypeScript awaits them in the same order.
- **Checks:** `auto-take-fixture.test.ts` (eight scenarios) and `controller-fixture.test.ts` (eight scenarios, with the shipped Mackie bindings and custom ones, feedback, banks and learning) run the real TypeScript with recording dependencies and write the calls in order; the Rust tests replay the same steps and compare every call. Both files fail the TypeScript test when stale (`UPDATE_FIXTURE=1` writes them again). Not on the swap seam: both are stateful.

## 2026-12-20: Swap mode wired for four rules, and the removal list

Project lead: keep building the swaps now, test later, then begin removing old code. With `AAE_TWIN_CHECK=swap` the Rust answer now drives the app where the call site is already asynchronous and one-shot: `assistant.read` (an assistant reading the session; the Rust `{ok}` or `{error}` becomes the answer or the thrown error, and the TypeScript answers if the core cannot be asked), `normalize.plan` and `normalize.label` (when OK is pressed in Effects > Normalize) and `network.notice` (the start-up check). Each goes through `twinCall`, which returns the TypeScript answer unchanged unless the mode is `swap`. The other rules stay shadow only, on purpose: their call sites are synchronous (a `$derived`, the edit path, a menu build), and a Rust call is asynchronous, so a swap there would change when the screen updates; they need the call site rebuilt in the native interface. `docs/swap-removal.md` lists, per feature, what is wired, the exact TypeScript to delete after sign-off and what stops it being deleted yet. Nothing is deleted. With the variable unset the only change from before is that the pressed-OK and start-up paths wait for the one-time question to the core for the mode (answered `off`, already asked once by the shadow hooks), then return the TypeScript answer.

## 2026-12-20: Web interface reference pictures in CI, and why no native panel was drawn tonight

Project lead: convert the interface too, strict 1:1, behind a switch, off by default. What was built: a CI job, "Web UI pictures", that serves the built web interface and takes pictures of it at three sizes with the browser the runner already has (no program added to the project; the job only reports and cannot fail the run). With the core absent the interface shows an empty session and a "Core not connected" line, which is fine as a layout reference. `docs/native-interface-plan.md` says how a native panel is compared with its web picture. What was not built: a native panel. A 1:1 native panel needs the toolkit, the text drawing and the hybrid-or-full question settled first (all three are still open in this file and in the roadmap), and a panel drawn against a guessed toolkit would be redone. Nothing about the running app changes.

## 2026-12-20: Hybrid chosen for the native interface (toolkit and text provisional)

Project lead: **hybrid**. Menus, dialogs and forms keep a web view for now; native panels come first. This answers the third open question of the native interface (hybrid or full). It is the shape the window spike tested (a native wgpu surface in the window, the web interface around it) and the shape the native Waveform surface already has (`src-tauri/os-surface`, hidden since 0.75.3).

The other two questions were not answered by the project lead. Another session suggested egui with egui_dock for the toolkit and Source Sans 3 loaded into egui for text (SIL Open Font License, a credit in `ATTRIBUTION.md`). Both are **provisional** and neither is started: egui was suggested for a full native interface, and under hybrid the next step is the existing wgpu surface, not an egui dock. The text question only matters if the native surfaces draw their own labels; today the page draws them. The project lead can overrule either.

Next step under hybrid, not started: make the native Waveform surface match the page drawing where it still falls back to it (start offset, fades, volume envelopes, muted clips, loops, stretch), each checked first as a CPU picture next to the web picture (`native-wave-preview` and `web-ui-pictures` in CI), then on the project lead's PC with the setting on. The surface shader is compiled on the Windows runner only, so each change to it needs a CI round and a look on a real screen.

## 2026-12-20: native-ui, the first native panels, drawn on the processor (provisional)

Project lead: build all the panels and the Rust despite what is unsettled, and tweak as needed. `native-ui/` (its own workspace, like the spikes, so the app build never sees it) draws the default workspace with egui in Source Sans 3 and renders it to pictures with a small triangle renderer on the processor (`raster.rs`), so there is no window and no graphics card. The toolkit (egui) and the font loading are the **provisional** choices another session suggested; hybrid is the project lead's. Nothing in the app calls it. CI builds, tests and draws it ("Native interface pictures", artifact `native-ui-pictures`) beside the web interface's pictures (`web-ui-pictures`). Measured against the web picture at 1600 x 900: 93.5% of pixels within a small tolerance and a mean difference of about 2 levels of 255. What is not matched, and why, is in `docs/native-interface-plan.md`. Dependencies: egui 0.38 only (79 packages, all permissive; credited in `ATTRIBUTION.md`); the font files are Source Sans 3 from Adobe's repository under the SIL Open Font License, with the notice in `native-ui/fonts/OFL.txt`. Source Sans 3 TTFs are new files in the repository; the web interface already bundles the same typeface from `@fontsource`.

## 2026-12-20: The Waveform editor, first native panel with data; web pictures made with a pretend core

Project lead: start with Waveform. `native-ui/src/waveform.rs` draws the Editor panel in the Waveform editor with a stereo file's peaks (same level-picking and min and max per column as the page and the native surface). To have a real web picture of the same state to compare with, `native-ui/reference/` holds a pretend core (`mock-core.js`, outside the app, injected only by the picture script) that answers the few commands the editor needs for one synthetic file, and `web-reference.cjs` which opens the Waveform editor in Playwright's browser and takes the pictures. The CI job "Web UI pictures" now uses it (Playwright installed for the job only, not a project dependency), so the empty and waveform pictures share one layout; the earlier job used the runner's browser, whose window left out about 15 px, which is why the native layout's bottom row is now 124 px, not 139. Measured at 1600 x 900: the Editor panel agrees with the web picture on about 92% of pixels exactly; the full empty picture on about 93%. What is not matched is listed in `docs/native-interface-plan.md`. The drawing still has no data path from the core: it uses the synthetic file; wiring it to real peaks is a later step.

## 2026-12-20: Cache size limit, Start a new log, bake on by default (from issue 493 and 311)

Settings > Cache and Files has Limit the cache to (No limit, 500 MB, 1, 2, 5, 10, 20 GB), off by default. Over the limit, the program first runs the same tidy as Clear Unused Edit Results (files it can rebuild, over a day old, nothing open uses), then, if still over, shows one notice per session that points at Settings. It never deletes recordings or untitled files by itself; Clear Everything Not In Use stays a click the person makes. Checked 30 seconds after start and every 10 minutes. Settings > Video has Start a new log: the playback log started fresh only when turned on or at program start, and loading another video did not clear it, so Dean could not tell where a test began. Edit Lists: the Bake in Voice Chain effects box now starts ticked when any clip or track has effects, since another editor cannot replay them. Requested by Dean (493) and the project lead.

## 2026-12-21: A native window and the start-up switch (off by default)

Project lead: build the window next. `native-ui/` gets a feature `window` and a program `aae-native` (eframe on wgpu) that shows the same drawing as the pictures, live, at the window's size; the Waveform editor with the synthetic file by default, `E` for the empty workspace, `Esc` to close. A new workflow, "Native interface window", builds `aae-native.exe` on Windows and keeps it as an artifact (as the spikes do), so it can be downloaded and run on a laptop with a graphics card. The window is only a preview of the drawing: no session, no sound, no clicks yet. In the app, `src-tauri/src/ui_switch.rs` is the start-up switch: `--ui=native` or `AAE_UI=native` starts `aae-native` from the program's own folder and ends the start-up; if it is missing or does not start, the web interface starts as usual; with neither set nothing changes (the first thing `run()` does is read the arguments and one environment variable). This is the "old interface stays embedded and selectable" rule in its simplest form. Alternative considered: a setting in Settings and a Help menu command. Not done: it changes the settings file format and its backup tests, which wants the project lead's go-ahead, and the window does not open sessions yet, so there is nothing to remember a choice for.

## 2026-12-21: Native Multitrack scene, matched to a web picture (demo session)

Project lead: have the web Multitrack editor draw the same demo session, then match the native details to it. `native-ui/reference/mock-core.js` now serves a three-track session (Host, Guest, Music over the synthetic file) when the page sets `window.__AAE_MULTITRACK__`; `web-reference.cjs` takes `multitrack-*.png` from it. `native-ui/src/multitrack.rs` draws the same session natively: track headers (colour bar, name, M S R and two more buttons, volume and pan knobs with values, MO, input box, meter), stereo clips drawn from the same peaks as the Waveform editor, level line, fade handles, Volume tag, the Master row and the playhead. Window key `M`. Measured over the tracks area (x 272 to 1314, y 152 to 510 at 1600x900): about 84% of pixels exact, 88% within 12 levels. **Not matched 1:1 yet:** the glyph icons (chevron, record and monitor and link buttons, signal icon, fx button, lane resize and FX badges), the knob look, the second toolbar row and overview strip contents above the lanes, text weights, the meter fill, the scroll bar thumb, selection and hover states, and everything interactive (this is view only). Web stays the default and nothing was removed.

## 2026-12-21: Native side panels with a session open (Files, Voice Chain, Time Info)

Project lead: start the next panels. With the demo session open, the native Files panel shows the session row, the Voice Chain panel shows presets, the track picker, the slot list, the Input and Output boxes and the Mix control, and Time Info shows the playhead and view times (`native-ui/src/panels.rs`, `shell.rs`). Levels has no data difference with a session open, so it is unchanged. Measured against the web `multitrack-1600x900.png`: Files 90% of pixels exact, Voice Chain 78%, Time Info 84%, whole picture 87% exact and 92% within 12 levels. **Not matched 1:1 yet:** all icons (toolbar, preview buttons, preset save, delete and star, the four buttons under Mix), the dropdown arrows, knob look, meter scale, inactive tab colours, the preview strip's play, loop and volume controls, and anything interactive. Web stays the default and nothing was removed.

## 2026-12-21: Native icons drawn from the web interface's own icon markup

Project lead: start the icons. `native-ui/reference/gen-icons.py` copies the 16 x 16 icon markup out of `ToolStrip.svelte` and `TransportBar.svelte` into `native-ui/src/icon_data.rs`, and `native-ui/src/icons.rs` draws it (paths with lines, curves and arcs, rectangles, circles, fill, stroke, width, opacity; concave fills by ear clipping), so both interfaces draw the same shapes from one source. Wired in: the Waveform and Multitrack switch, the tool buttons, the theme switch and nine transport buttons. No new dependency. Measured against the web `multitrack-1600x900.png`: toolbar row 85% of pixels exact, transport row 93%, whole picture 87% exact and 92% within 12 levels. **Not drawn yet:** dashed strokes and round caps (the skip-selection icon loses its dashes), the icons in `EditorPanel.svelte` (track header chevron, monitor, link, fx, lane resize) and the other panels, the right-hand transport group (listening checks, zoom buttons), and the dividers between groups. Web stays the default and nothing was removed.

## 2026-12-21: Native track header icons, right-hand transport group, Mixer tab, Libraries with a session

Project lead: do the whole list. `gen-icons.py` now also copies the icons from `EditorPanel.svelte` (some at 10 x 10); `icons.rs` reads the view size and parses arc flags written without separators. Drawn natively now: the track header chevron, monitor and link icons, the view buttons in the ruler row's header cell, the right-hand transport group (listening, amplitude and track height zoom, zoom in and out, zoom to selection, zoom full, L R M) and the dividers. New scene `Mixer` (window key `X`, `mixer-*.png`, `web-reference.cjs` takes the web picture by clicking the Mixer tab): three track strips and the Master strip, drawn in `panels.rs`. Libraries buttons use the enabled colour when a session is open. Audio FX needs no change (same text with a session open). Measured against the web pictures at 1600x900: Multitrack 88% of pixels exact (92% within 12 levels), Mixer 91% exact (96% within 12), Audio FX 93% exact, Levels 95% exact. **Not matched 1:1 yet:** the "fx" text icon is plain text, dashed strokes and round caps, the meter fills and fader detail in the Mixer, the Mixer's strip menus, the menu bar and tool strip's text weight (83% exact), and everything interactive. Web stays the default and nothing was removed.

## 2026-12-20: Meters back off when nothing moves (idle cost)

Compared with another editor's note that it avoids idle redrawing, the needle meter in effect windows asked the core for a reading every screen refresh (about 60 a second) and the Voice Chain strip meters every 33 ms, whether or not anything was playing. Both now drop to about four asks a second once the reading has not changed for a second (the needle also stops being redrawn once it has settled), and return to full rate the moment the reading moves. Nothing else about the meters changed. Other always-on loops were looked at: the controller poll runs only when a controller port is set, the playback pollers run only while playing or recording, and the peak and phase panels stop when not playing. Memory use in large sessions has not been measured; that needs a big session on the project lead's PC.

## 2026-12-20: Video pictures ask on their own clock while playing (issue 493)

Dean's logs (ticked and unticked fast route) showed the same uneven gaps between pictures (about 56 to 57 percent on time, about 40 percent late, 3 to 5 percent over 100 ms) although fetching a picture fell from about 61 ms to 8 to 20 ms, and the decoder (about 14 ms) and paint (about 0.1 ms) were quick. The panel asked for one picture per playhead update, and the update arrives about 28 times a second, so playback was capped near that rate with uneven gaps. While playing, the frame decoder route now keeps its own clock between updates (held at most 150 ms, so a stalled transport cannot run the picture away from the sound) and, on each screen refresh, asks for the picture the playhead will have reached when it arrives (lead = the recent fetch time, up to 80 ms), one video frame at a time, with up to three requests out at once as before. Stopped or scrubbing, the old per-update request is unchanged. The playback log lines now end with the lead. No new setting: Dean's next logs against the 0.75.14 baseline show whether the gaps even out. If they do not, the web view's drawing is the limit and the native drawing step is the answer. Not tested with real video here; needs Dean or the project lead to play a file.

## 2026-12-21: Native window no longer copies the no-core error messages

Project lead (after trying `aae-native.exe` from the icons build on a laptop): fix those. The web reference pictures were taken with no core behind them, so the native drawing had copied "Core not connected: ..." in the status line and "Effects could not load: ..." in Voice Chain. Both are removed. The status line now reads "Core 0.75.12" and "Session format v1" (numbers stand in until this interface talks to the real core), plus the sample rate and bit depth on the right when a session is open. Voice Chain with no session shows the web text for that state, "Add a track to the session to give it effects." The native pictures now differ from the no-core web pictures in those two places on purpose.

## 2026-12-21: Native window starts the interactive side (selection, playhead, opening a session file)

Project lead: fix those and start. Built in `native-ui` (still its own workspace, off by default): a `View` (scene, tracks, selected track and clip, playhead, end) that the window draws; a click on a track header or empty lane selects the track, a click on a clip selects the clip (accent outline), a click on the ruler moves the playhead; the Files row, Voice Chain track picker, Mixer strips and Time Info follow the open session. `model.rs` reads a `.altaudio` file (versioned JSON; only names, colours, clip positions and the playhead, unknown fields ignored) with serde and serde_json, which the app already uses and the project stack lists (MIT or Apache-2.0). Start the window with `aae-native.exe --session <file.altaudio>` to open one in the Multitrack view. **Not built yet:** real waveforms (clips of a loaded session draw the synthetic file, not their media), the selected clip's real look (the accent outline is a guess, no web picture compared), drag, scroll and zoom, keyboard, playback, editing, undo, saving, and the selected-track look in the Mixer. Web stays the default and nothing was removed.

## 2026-12-21: Slow menus are noted in the log

Hand test (project lead, test build of 0.75.14): the Effects > Amplitude submenu took about 5 seconds to open on a 22 minute MP3 while every other menu opened at once. Reading the code found nothing slow in it (every Amplitude item answers "enabled" with a cheap check, and the submenu opens on pointer-enter with no timer), and the web interface with a pretend 22 minute file opens it in about 60 ms, so the cause is not known. Added `recordMenuOpen` to `src/app/perf-log.ts` and a timer in `MenuBar.svelte`: the time from the pointer or key that opens a menu or submenu to the second frame after is noted in Help > Show Log when it is over 150 ms. Unlike the rest of that log it is always on, because a slow menu happens while nothing plays. Nothing is stored or sent. No change to what any menu shows.

## 2026-12-21: Normalize dialog opens at once

Hand test (project lead, 22 minute MP3): after choosing Effects > Amplitude > Normalize... nothing showed for several seconds. Cause: `waveNormalize` waited for the core to measure the whole file (peak, average level and loudness) before it opened the dialog, and the Amplitude submenu itself was fast (log showed no slow menu, the window was idle in Task Manager). Now the dialog opens at once with "..." in the level table, "Measuring the file..." and the Normalize button off, and fills in when the measurement ends. Cancel while measuring drops the late result. The measurement itself takes as long as before; this only stops the window seeming to ignore the menu. No change to the plan, the History label or the swap rules. Checked with a pretend core that answers after 2.5 s: the dialog shows after about 70 ms and fills in when the answer comes.

## 2026-12-21: Waveform columns joined on screens scaled to a fraction (comb gaps)

Hand test (project lead, 22 minute MP3, Windows): the waveform drew as separate thin vertical lines with dark gaps, at every zoom, not as a filled envelope. The peak data was right: the core's own peak builder was run on a voice like MP3 and the data drew as a solid envelope at a whole-number scale. The gaps appeared only when the web view's pixel ratio was a fraction (checked at 125%, and 150% the same way): each column is one CSS pixel wide, which is 1.25 device pixels, so its edges fall inside device pixels, the canvas blends each edge, and two neighbouring blended edges do not add up to a full pixel. The app's own interface zoom (Settings) also changes the ratio even when Windows is at 100%. Fix: `deviceColumn` in `canvas-size.ts` puts each waveform column on whole device pixels (never narrower than one), used for the peak columns, the average level (RMS) bars and the Voice Chain preview columns in `WaveformView.svelte`. At a whole-number scale nothing changes. Before and after pictures: `native-ui/reference/real-wave.cjs` draws the editor from real peak levels. Not changed: the multitrack lanes (`LaneCanvas.svelte` draws the same way and probably shows the same gaps on a fractional scale; not checked yet) and the live recording take.

Follow-up the same day (project lead: fix Multitrack too): the Multitrack lanes (`LaneCanvas.svelte`) and the live recording take (`WaveformView.svelte`) now draw their columns with `deviceColumn` as well. Checked with the three-track demo session drawn from real peak levels at 125%: before, every clip showed comb gaps; after, the clips are filled. The live take has no picture (it needs a recording) and is covered by the same helper and its unit tests. `native-ui/reference/real-wave-multitrack.cjs` draws the Multitrack picture.

## 2026-12-21: Rust twins, batches 79 to 82 (the last of the pure TypeScript logic)

Project lead: build out the rest of the TypeScript in Rust. A check of which non-test TypeScript files no Rust file or test names found 40 files and about 5,000 lines left, and nearly all of those are glue: `core.ts` (the Tauri call wrappers, which have no counterpart once there is no web view), `dock.ts` (the docking shell, DOM bound), stores that hold open files, peaks, the open session and preferences, and the seam itself. The pure rules left were small. Done, each with a fixture made from the real TypeScript and a Rust test (all passed on the first run):
- Batch 79, `text_rules.rs`: the search boxes' word match, the open source notices filter, media source keys (`sourceKey`, `splitSourceKey`, `mayHaveManyStreams`), stream labels, the playhead key step size and the assistant setup lines (`shared-fixtures/text-rules.json`).
- Batch 80, `peak_columns.rs`: `smoothPeakRange`, `exactSampleLimit` and `deviceColumn`, the rules that turn peak blocks into pixel columns (`shared-fixtures/peak-columns.json`).
- Batch 81, `ad_read.rs`: the ad read length check and its export sentence (`shared-fixtures/ad-read.json`).
- Batch 82, `perf_log.rs`: the performance log with its note limit, the slow menu notes and the lines for Help > Show Log, with the clock passed in (`shared-fixtures/perf-log.json`). The window's own frame and long task feeds are not covered by the fixture, because the browser supplies them.
Not ported, on purpose: files that only wrap the core or the DOM, and `slugOf` (needs Unicode NFKD, which would add a dependency for one string) and `shortDate` (uses the browser's locale). No call site was changed: these are copies for the Rust side to use, and nothing is hooked into the swap seam yet.

## 2026-12-21: Native menus and tool strip, driven by the web interface's own menus

Project lead: knock out a decent chunk of the Svelte interface in `native-ui`. Two parts, each compared with web pictures:
- **Menus.** `native-ui/reference/menu-dump.cjs` opens every menu and submenu of the web interface in three states (no session, the Waveform editor with a file, the Multitrack editor with the demo session) and writes what is in them, with the geometry of every row, to `native-ui/data/menu-dump-*.json` plus a picture of each. `menus.rs` draws the drop-downs from those files, with hover, submenus that open on rest, switching menus along the bar, closing on a press elsewhere, and choosing an item (which only closes the menu and notes the choice: nothing runs behind the items yet). 150 menus and submenus compared with the web pictures (`MENU_PICTURES=1 cargo run --release --bin preview -- <folder>`, then compare with the files from the dump script): about 90% of pixels exact, 94% within 16 levels on average. The remaining difference is text and shadow rendering. The Effects search box is drawn, but cannot be typed into yet.
- **Tool strip.** It now follows the scene as the web one does (Waveform and Multitrack show different buttons on, a different tool chosen, the shown editor lit and underlined, dividers between groups), and clicking the editor switch changes the scene and a tool button chooses that tool. 90% of the strip's pixels match the web pictures in both scenes. Dashed icon strokes are drawn now (the marquee and lasso).
**Not matched 1:1 yet:** menu text weight and the drop shadow, the Effects search typing, keyboard use of menus (arrows, mnemonics, Alt), the Favorites list entries (taken as the web showed them with nothing pinned), and right-click menus. Web stays the default and nothing was removed.

## 2026-12-21: Native transport, track buttons and Mixer faders work

Project lead: keep building the Svelte interface in `native-ui`. The transport buttons now work as state (play and pause, stop, to start, back and forward 5 s, to end, record, loop; Space plays and pauses in the window), the playhead advances while playing, loops or stops at the end, and the big time readout and Time Info follow it. No sound is made. The M, S and R buttons in each track header and on each Mixer strip toggle together (mute blue, solo yellow, arm red with a red meter outline, as the web page shows them with the same states set in the pretend core), the volume knob turns and its value shows with a plus sign for a gain, and a Mixer fader can be pressed and dragged to change the volume (0 dB is 10 pixels a decibel down to minus 12, then the rest of the slot to minus 60: a guess from the web picture, not the web page's real fader law). Compared with the web pictures of the same states (`STATES_PICTURES=1 cargo run --release --bin preview -- <folder>`): the headers and strips match closely. **Not matched 1:1 yet:** the real fader law and pan, the Master strip's fader and meters, the knob pointer angles, MO (mono) buttons, sends, the output choice, and sound. Web stays the default and nothing was removed.

## 2026-12-21: Native window opens real audio files and sessions with real waveforms

Project lead: knock out a decent chunk of the Svelte interface, and help test on the laptop. `native-ui` has a feature `media` (on in the window build) that includes the app's own `codecs` and `peaks` source files (the same decoder and peak builder the app uses, with the same crate versions: symphonia, hound, rubato, audioadapter-buffers, opus-decoder, zip, thiserror) and one copied function, `dsp::channels::mix_into`. `media::wave_data` turns a file into the peak levels the Waveform editor draws from, so a file is read and summarised exactly as the app does it. `aae-native.exe --file <audio file>` opens it in the Waveform editor (mono files get one lane, labels and ticks follow the file's length: a ten minute file shows 0:00 to 10:00), and `--session <file.altaudio>` shows each clip with the waveform of its own file, falling back to the made up one for a file that cannot be read (the reason is printed). CI checks and tests the `media` build next to the default one, including a ten minute stereo file drawn in the editor. **Not matched 1:1 yet:** no zoom or scrolling of the Waveform editor (it always shows the whole file), no spectrum, no selection, no playback sound, the bit depth shown is always 32-bit, and sessions are read only for track names, colours, clip positions and files. Web stays the default and nothing was removed.

## 2026-12-21: Native Waveform editor selects, zooms and scrolls

Project lead: keep building the Svelte interface in `native-ui`. In the Waveform editor, a press in the lanes puts the playhead there and clears the selection, dragging (three pixels or more) makes a selection, the wheel zooms around the pointer (the frame under it stays put), `=` and `-` zoom around the middle, the arrow keys scroll an eighth of the view, Home and End go to the ends, and zooming all the way out shows the whole file again. The ruler, its grid lines and the scroll bar thumb follow the view, the playhead has its marker on the ruler, and Time Info shows the selection (start, end, duration) and the view. The selection wash (ruler and lanes) was measured from a web picture with a selection set, 94.5% of the editor's pixels within 12 levels. **Chosen without a web reference, to check:** wheel zooms (the web page may need Ctrl, or use its own setting), the zoom step of 0.8, the key set, and the 3 pixel drag limit. **Not built yet:** the Spectrum and Pitch views, the gain pill's own controls, dragging selection edges, fades, and the web picture of a zoomed view (the pretend core's view is overridden by the page's own fit). Web stays the default and nothing was removed.

## 2026-12-21: Native side panels for a file in the Waveform editor

The Files panel shows the open file's row (a note mark, its name, "New"), the Voice Chain panel shows the preview chain (presets, "Preview on the open file", five slots, Input, Output, Mix, the explanation and the Apply and Clear Preview buttons, "Apply to Selection" once a selection exists), and the Audio FX panel shows its four strength groups (Restoration, Level, Clarity, Polish: Off, Light, Medium, Strong) and Auto. The strengths and Auto can be clicked; they change nothing else yet. Compared with the web picture of the same state: the whole Waveform picture went from 86% to 89% of pixels exact. **Not matched 1:1 yet:** the icons beside the presets (save, delete, star) and under the Mix control, the QuickPass tab's badge, the Remove button's enabled look, and what the strengths do. Web stays the default and nothing was removed.

## 2026-12-21: Native right-click menus

Project lead: keep building the Svelte interface in `native-ui`. `reference/context-dump.cjs` right-clicks a clip, a track header, empty lane space, the ruler, the Master lane, a Files row and a Voice Chain slot in the web interface (Multitrack, demo session) and writes each menu with its geometry to `native-ui/data/context-dump.json`; `context.rs` draws the menus from it (the light menu, shadow, hover, submenus that open on rest with the first row lit, choosing an item, a press elsewhere closes) and opens them at the pointer, kept inside the window. 37 menus and submenus compared with the web pictures (`CONTEXT_PICTURES=1 cargo run --release --bin preview -- <folder>`): about 87% of pixels exact on average. In the window a right press opens the menu of what is under it (a clip also becomes selected), and Escape closes it. Choosing an item only closes the menu and notes the choice. **Not built yet:** the other right-click targets (markers, the Files panel's other rows, the Libraries panel, Voice Chain slots with an effect, tabs), the menu search box typing, and arrow-key use. Web stays the default and nothing was removed.

## 2026-12-21: Native dialogs, replayed from the web interface

Project lead: keep knocking out the Svelte interface. `reference/dialog-dump.cjs` opens every dialog the web interface's menus can open ("Name..." items that are on) in the Waveform editor and in the Multitrack editor, and writes each as a list of drawing steps (boxes, borders, text lines with their size, weight and colour, check boxes, radio buttons, sliders, select arrows and buttons) to `native-ui/data/dialogs-*.json`. `dialogs.rs` replays those steps over the window, so choosing the menu item that opens a dialog shows it as the web page does: about 50 dialogs (Normalize, Amplify, New Audio File, Export Mixdown, Check Loudness, Publish Package, Session Properties, Recording Options, Loudness Match, Match EQ, Generate Tone and Noise, Pitch Tune, Stretch, Edit Lists, Insert Silence, Auto Mic Mix, Close Dead Space, Sync Tracks, Reduce Bleed, Add Ad Slot, Save as Template, Save as New Workspace, the Log, About, the User Guide, Keyboard Shortcuts and the Settings dialog with all 18 of its pages, switched from its page list), compared with the web pictures at about 91% of pixels exact on average over 87 pictures. A button closes the dialog and the choice is noted, a press outside closes it, Escape closes it. **What this is not:** the dialogs are pictures of the web dialogs with working buttons that only close them. Fields cannot be typed in or changed and the buttons do not do the work; the dialogs the dump could not open (the Plug-in Manager, Export from the Files panel and anything that needs a real core answer) are not there yet. The Keyboard Shortcuts dialog is kept without the rows that were scrolled out of view in the web page, so it shows the visible part only. Web stays the default and nothing was removed.

## 2026-12-21: Native keyboard shortcuts and menu choices that act

The shortcuts the menus show (about 130, read from the menu dumps) work in the native window: a key press chooses the menu item with that shortcut when the item is on in the scene, as a click on it does. Choosing an item opens its dialog when it has one, and these also act: View > Waveform Editor, Multitrack Editor and Window > Mixer switch the scene (the Editor and Mixer tabs of the middle panel are clickable too), View > Zoom (in, out, out full, reset) and Edit > Select (all, deselect, clear time selection) change the Waveform editor, and Edit > Tool picks a tool. Everything else is noted in the status line ("... (only noted here)"). The window's own letter keys for switching scenes (W, M, X, E) were removed because the web interface uses those letters for real shortcuts. **Not built yet:** undo and redo, cut, copy and paste, delete, split and the other edits, because they need the edit stack to act on a session. Web stays the default and nothing was removed.

## 2026-12-21: Native edits with undo and redo

Project lead: knock out a decent chunk of the interface, after "port the edit stack". The native window now makes real edits to the tracks it shows, each recorded in the app's own history bookkeeping (`undo_history.rs`, included from the app's source, so undo, redo, the merging of quick edits and the saved mark follow the web rules): the M, S and R buttons (header and Mixer), the volume (a fader or knob dragged through many values is one "Track Volume" entry, taken when the button is let go), moving a clip by dragging it, deleting the selected clip (Delete, or Clip menu and right-click menu), and cutting the clip under the playhead in two (Ctrl+K, the Clip menu or the clip's right-click menu). Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z undo and redo; the status line names what was undone. The edits act on the window's copy of the session only, nothing is written to a file. **Not built yet:** saving, cut and paste, ripple delete, trimming and fading clips, snapping to other clips, and the History panel (the stack is there, no list shows it). The Edit menu's Undo and Redo rows stay as the web dump had them (off), because the dump was taken with nothing to undo. Web stays the default and nothing was removed.

### 2026-12-21: native window, Files panel list

Drop an audio file on the native window and it joins the Files list and opens in the Waveform editor. A click on a row selects it, a double click opens it. The list shows the open file in the highlight colour with status New. Not matched 1:1 yet: column headers sorting, the toolbar buttons and the preview strip. Native stays off by default.

### 2026-12-21: native window, dialog fields

Check boxes, radio buttons and ranges in the native dialogs now change when pressed (a range also follows a drag). A radio group is the run of radios in one column within 40 px of each other, which is a guess from the web pictures. Values reset when another dialog opens and are not saved or applied. Not matched 1:1 yet: drop-down lists and text boxes.

### 2026-12-21: native window, dialog drop-down lists

Selects in the native dialogs open a list of their real options (taken from the web dialogs by `dialog-dump.cjs`) and keep the pick. Not 1:1: the web page shows the browser's own list, which the dump cannot capture, so the native list is drawn in the app's dark colours. Picks are not applied or saved. Text boxes still cannot be typed in.

### 2026-12-21: native window, dialog text boxes

Text boxes in the native dialogs take typing: a click puts a caret in the box, typed text is added, Backspace removes the last letter. Not 1:1 yet: no cursor movement, selection, paste or Enter to confirm, and the text is not applied or saved. While a dialog is open, Space, Delete and the menu shortcuts no longer act on the editor behind it.

### 2026-12-21: native window, History panel

Window > History adds a History tab to the left bottom group (where the web dock puts it). It lists the base state and every edit; the current row is lit, undone rows are dim, a press on a row jumps there, and the footer counts the undos. Not 1:1 yet: undone rows are not italic (no italic font loaded), the footer has no undo and redo buttons, the row tooltip with the time is missing, the Window menu shows no check mark for it, and the list does not scroll.

### 2026-12-21: native window, Undo and Redo in the Edit menu

Edit > Undo and Redo turn on and show the edit's name ("Undo Delete clip") once the history has something to take back or do again, as the web menu does. Not 1:1: the drop-down keeps the width of the empty-history dump, so a long name can run past its edge, where the web menu sizes itself to the text.

### 2026-12-21: native window, Batch Convert and QuickPass tabs

The tabs of the left bottom group switch (a press on a tab, or Window > Batch Convert, QuickPass, Voice Chain). `reference/panel-dump.cjs` brings each tab to the front in the web interface and writes its body as the same drawing steps the dialog dump uses (`data/panels-multitrack.json`); the native window replays them. The QuickPass body matches the web picture at about 86% of pixels exact. Not 1:1: the bodies are pictures, so nothing in them reacts yet; the save and delete icons are empty boxes; disabled buttons are not dimmed (the dump does not carry opacity); the web tab strip's overflow arrow and count are not drawn; the web window shows an error line at the bottom that comes from the pretend core, not drawn here. The Waveform editor uses the same bodies.

### 2026-12-21: native window plays sound

The native window's transport now plays real audio through the system output (project lead, 2026-12-21: "Wire playback next"). Play, Stop, the jump buttons and Loop drive a sound device; the playhead follows the device so it stays with what is heard. In the Waveform editor the open file plays from the playhead. In the Multitrack editor the clips of tracks that sound play at their place, with the track volume; muted tracks are left out and a soloed track silences the others. The device is `native-ui/src/device.rs` (cpal and rtrb, the versions the app's engine uses, so no new licence to credit); the audio thread only copies and adds, and commands and freed lists travel over lock-free queues. It is the `sound` feature of `native-ui`, built into the Windows window workflow (`window,sound`); builds without it are silent as before.

**What this is not:** it does not use the app's own audio engine (`src-tauri/src/engine`) yet, only its decoder. Whole files are decoded into memory when opened (30 minutes at most) on the window's thread, so opening a long file pauses the window. No effects, sends, automation, metering or recording. A press on the ruler or the waveform, an edit, undo or redo while playing restarts the sound at once from the new place, so a fader dragged while playing is heard when the button is let go. Only 32-bit float and 16-bit outputs are supported. The sound code was type checked for Windows from Linux and unit tested with a stand-in device here; nobody has heard it yet, so it is untested on a real output.

### 2026-12-21: native Waveform editor edits and Save Audio As

The Waveform editor in the native window edits the open file with the app's own rules. The file is a one-track session whose clips are the edit list; `wave_edit.rs`, `clip_edit.rs`, `clip_math.rs`, `envelope.rs`, `tempo_map.rs`, `mix_routing.rs` and `js_compat.rs` are the app's source files, included by `native-ui/src/lib.rs` as `undo_history` already is. Edit > Delete Selection, Crop, Silence Time Selection, Effects > Silence, the Fade In and Out items of Effects > Amplitude (equal power and linear) and the Amplify dialog (its OK reads the dB typed in the box; the selection, or the whole file without one) change that session. The picture and the sound are rendered from it, so what is drawn is what plays, and Undo, Redo and the History panel step the session back and forth (one entry per edit, named for it). The menu rows turn on when there is a selection. File > Save Audio As writes the edited audio as a 32-bit float stereo WAV to the folder and name in the dialog, and the status line says where it went or why not.

**What this is not:** the app's `session::ops::apply` is not used. It pulls in the effects tables, the engine and more, so the native window applies the small set of operations `wave_edit` builds (clips removed, restored and changed) with its own applier in `native-ui/src/waveedit.rs`; undo goes back to the session before. The audio is rendered whole in memory at the sound output's rate on every edit, so very long files are slow to edit, and a file without a sound output cannot be edited (the window needs the decoded audio). Only WAV is written; the format list, Browse and the sample type buttons do nothing. Copy, Paste, Mix Paste, Normalize and the effects are not wired yet. Multitrack edits (move, split, delete clip) still act on the window's demo session, not on a saved session file. Nothing is written back to the opened file.

### 2026-12-21: native Normalize

The Normalize dialog's Normalize button measures the selection (the whole file without one) with the `ebur128` crate for loudness and plain peak and RMS sums, plans the gain with the app's own `normalize.rs` (included as source, the same rules as the web dialog and the Rust twin), and applies it as one Amplify edit named Normalize. The target and the kind come from the dialog's text box and drop-down. Not done: the table of measured levels in the dialog still shows the web picture's example numbers, not this file's; "each side on its own" with two different gains is not supported (the status line says so); the dialog does not preview or show the result message in the dialog, only in the status line.

### 2026-12-21: native effects, Cut and Paste, recording

Edit > Cut, Copy and Paste (Ctrl+X, C and V) work inside the open file with the app's own `copy_range` and `paste_at`: Paste opens a gap at the playhead and puts the copied audio in; it only pastes into the file it was copied from. Effects > Invert and Reverse change the audio itself over the selection (the whole file without one): the file is rendered as it is, changed, and starts again as one clip; Undo brings back the session and audio from before. Record captures from the system's default input (cpal) while the button is on; when it stops, the take becomes a new file in the Files list ("Recording 1.wav"), open in the Waveform editor, playable, editable and saveable like any file. A mono input is put on both sides and the rate is changed to the output's by straight-line interpolation, which is plain. **Not done:** the recording is not written to disk until Save Audio As; there is no level meter, no input choice (the default input is used), no recording onto a Multitrack track, no monitoring, no latency compensation, and the input code was only type checked for Windows from Linux, never run on a real microphone.

### 2026-12-21: native session save

File > Save (and Ctrl+S) in the Multitrack editor writes the session with the changes made in the window (each track's mute, solo, arm and volume; clips moved, cut and deleted) to "<name> (native edit).altaudio" beside the opened file. It never writes over the opened file, because the native window has not been checked against the app's own loader. The rest of the file is kept as it was (the file's JSON is edited, not rebuilt), a clip cut in two keeps its first part's id and the second part gets a new one (a random id, as the app makes). Only a session opened with `--session` can be saved. Not done: the app has not opened a file written this way (open one in the web app before trusting it), no autosave, no backup list, no Save As name choice, no new sessions, no import of audio files onto tracks.

### 2026-12-21: native File > Open

File > Open... (Ctrl+O) in the native window shows the system's Open window (the `rfd` crate, MIT, checked and credited in `ATTRIBUTION.md`, built only in the Windows `sound` feature of `native-ui`) and opens the file picked: a `.altaudio` session in the Multitrack editor, anything else as an audio file in the Waveform editor. Drops and the start options use the same code. A failure shows in the status line. Not done: Open Recent, Import, opening several files, remembering the last folder.

### 2026-12-21: native Stretch and the Normalize table

Effects > Pitch and Time > Stretch Selection or File... in the Waveform editor makes the whole file the length typed (seconds, or minutes:seconds) with the app's own pitch-keeping stretcher (`dsp/stretch.rs`, included as source; one edit, one Undo). A stretch can change the length between 1/8 and 8 times; the status line says when it cannot. The Normalize dialog now shows this file's measured peak, average and loudness for the left side, right side and both (for the selection, or the whole file) in place of the picture's example numbers. Not done: the two result lines under the target ("+0.20 dB", "Highest peak afterwards") still show the picture's text; stretching a selection only, and the Multitrack Stretch dialog.

### 2026-12-21: native drop onto a track

An audio file dropped on a track of the Multitrack editor becomes a clip on the track under the pointer (the selected track when the pointer is not over one), starting at the time under the pointer, with its real audio. It plays with the rest, and Undo takes it away. **Not done:** Save does not write such a clip yet (the session file would need a media entry for it, whose fields have not been checked against the app's loader), so a dropped clip is lost on save; there is no snapping, no new track when dropped below the last, and no drag from the Files panel.

### 2026-12-21: native Session Mixdown

File > Export > Session Mixdown... in the Multitrack editor writes the playing clips (track volume, mute and solo applied) as a 32-bit float stereo WAV, mixed a second at a time as it is written. The Export button turns on once a folder is typed in the Location box, as in the web dialog (it shows its dimmed look until the dialog is drawn again, because the picture comes from the dump). The file name box starts as the session name. Not done: other formats, the sample type, loudness targets, the checks after saving, adding the file to the Files panel, and chapters; there is no master chain, sends or effects in the mix, because the window does not run the app's mix engine.

### 2026-12-21: native Check Loudness

File > Check Loudness... > Measure measures the whole Multitrack mix (stereo integrated loudness, the mix folded to mono, true peak) with `ebur128`, grades it with the app's own `loudness_check.rs` (targets and verdict, included as source), and writes the result and the advice into the two lines of the dialog; the dialog stays open. The US broadcast region and a custom target of -18 LUFS and -1 dBTP are used. File > Save Audio (Ctrl+S) in the Waveform editor opens Save Audio As, since the window never writes over the opened file. Not done: the ACX audiobook target, the region choice, the custom target boxes, and the pass or fail colours and Publish Package gate.

### 2026-12-21: native window opens files off the window's thread

Opening a file (start options, drop, File > Open) now reads its peaks and decodes its sound on a worker thread, so the window keeps drawing and the status line says "Opening name..." until it is done ("Opened name", or the reason it failed). A session's media files are read the same way. Playing, editing and saving are unchanged. Not done: a progress bar and a way to cancel; several files at once each start their own thread.

### 2026-12-21: native recording onto a track

In the Multitrack editor a recording lands as a clip on the first armed track (R on its header), starting where the playhead was when Record was pressed; without an armed track it becomes a new file in the Waveform editor as before. Like a dropped file it is not written by Save yet: a saved session would need a media entry (path, rate, channels, length) and a clip with all of the app's clip fields, and a recording has no file on disk until it is saved as audio.

### 2026-12-21: native window runs the app's built-in effects

`native-ui` now includes the app's `dsp/effects` (with `biquad`, `stft`, `convolve`, `nam`, `meters`, `elliptic`, `stretch`), the session data model's `model.rs` and `document.rs` (what the effects read their settings from) and the speech denoisers' crates (`nnnoiseless`, `deep-filter-rt`, `ndarray`, all the app's own dependencies, nothing new to credit) as source, in the `media` feature. A stand-in `plugins` module says there are no VST3 plug-ins. An Effects menu item whose name is an effect in the app's catalog runs that effect with its default settings over the selection (the whole file without one) in the Waveform editor, lined up for the effect's delay, as one undoable edit named for the effect. A test runs every one of the 49 effects over a tone and checks the audio stays finite; others check that Hum Cut removes a 60 Hz hum and the Limiter holds its ceiling. **Not done:** settings (every effect runs at its defaults), the Voice Chain as slots on tracks and clips, live use while playing, effects that need a noise print or a sidechain, presets, and the Multitrack editor (it says so). The effect code is the same source as the app's, so a fix there reaches the native window.

### 2026-12-21: native effect settings dialog

An Effects menu item that is one of the app's built-in effects now opens a settings dialog first, made from the effect's own list of settings in the app's catalog (name, range, unit, step, logarithmic scale, on and off, list choices): a slider for a number, a check box for a switch, a list for a choice, each with its value beside it as it changes, and Cancel and Apply. Apply runs the effect with those settings over the selection (the whole file without one) as one undoable edit named for the effect. The dialog is the native window's own design, not a copy of the web's Voice Chain panel (the web has no such dialog). Not done: effects with more than twelve settings show only the first twelve (the band EQs), typing a number into a setting, presets, hearing the effect before applying it, and an Effects item showing the dialog's current look in the Voice Chain panel. The status line no longer says "(only noted here)" for messages, only for menu choices nothing ran behind.

### 2026-12-21: native effects on Multitrack clips

With a clip selected in the Multitrack editor, an Effects menu item that is one of the app's built-in effects (and its settings dialog) runs the effect over the clip's audio (the part the clip plays) and the clip plays the result instead: a new audio file in memory, as one undoable swap. The original file is not touched. A session with a clip made in the window (dropped, recorded or run through an effect) now refuses to save, naming the clip, instead of leaving it out. Not done: saving such clips (they need a file on disk and a media entry), an effect on several clips or on a track, and the effect staying editable afterwards (it is applied, not kept as a chain).

### 2026-12-21: native export formats

Save Audio As and Session Mixdown now write with the app's own writers (`export/encode.rs` and its WAV, AIFF, CAF and AAC writers, included as source; `altered-os-aac`, `flacenc` and `mp3lame-encoder` are the app's own dependencies): the Format list picks WAV (32-bit float), FLAC (24-bit), MP3 (192 kbps, constant), M4A (AAC; needs the Windows system encoder, so it says so elsewhere), AIFF (24-bit), CAF (24-bit) or raw AAC, and the type shown after the name box follows the list. The files are written through the app's dither and resampler paths; a test writes each of WAV, FLAC, MP3, AIFF and CAF and reads them back with the app's decoder (length and level). Not done: the sample type, format settings and mixdown option buttons, tags and cover art, the check after saving, and loudness targeting before writing.

### 2026-12-21: native saves start where you opened, and never overwrite

The Save Audio As and Session Mixdown dialogs start in the folder of the file or session opened last, named after it (for audio "<name> (edited)"). A save never writes over a file that exists: it says so in the status line and writes nothing; the session copy "<name> (native edit).altaudio" is the one file the window rewrites, since the window made it.

### 2026-12-21: native Paste over a selection, Loop on a selection

Paste in the Waveform editor replaces the selection when there is one and goes in at the playhead when there is not, as the web editor does (one undo step). Loop with a selection repeats the selection: at its end the sound restarts at its start, with a very short gap at the seam (the web renderer jumps without one). Not done: Skip Selection, the three-state loop setting, and the gapless jump.

### 2026-12-21: native Add Track and Delete Track

Multitrack > Tracks > Add Track puts an empty track after the selected one; Delete Track (on when a track is selected) takes the selected track and its clips out. Both are undoable. A session whose tracks were added or removed in the window refuses to save, naming the reason, because the saved file would need the app's whole track record. Not done: Duplicate Track, Delete Empty Tracks, naming a track, Insert Files as Tracks.

### 2026-12-21: native Insert Files

Multitrack > Insert Files at Playhead... and Insert Files as Tracks... show the system's Open window and put the file picked on the selected track at the playhead, or at the start of a new track after the selected one, with its real audio, undoable. Not done: several files at once, folders, Insert Session as Clip, and saving such clips (see the drop onto a track).

### 2026-12-21: native window streams long files

Project lead: "Stream long files next". The decoded audio under the clips is now an `Audio` (`native-ui/src/audio.rs`): in memory when it is under two minutes, otherwise a temporary file of 32-bit float stereo read back in pieces. The sound thread reads from a ten second window that a helper thread keeps filled around the playhead and never waits or reads the disk (a window that is not ready plays silence and is counted as a dropout); everything else (peaks, loudness, effects, Stretch, Normalize, export) reads the file directly a piece at a time. The Waveform editor plays and draws from the file's clips over that audio instead of a rendered copy, so Delete, Crop, Silence, Cut, Copy, Paste, fades and Amplify cost no audio memory or time at all. Fades and drawn volume play as a volume curve on the source. Invert, Reverse, effects and Stretch read the file as it sounds and write a new temporary file. Measured with a 25 minute file (Linux): 34 MB after opening, 61 MB after an effect over the whole file, 141 MB at its highest, where the first build would have needed about 1 GB (see `docs/native-vs-web-measurements.md`). Not done: temporary files from a crashed run are not cleaned up on the next start; the window is a single ten second block, so a jump far away plays silence for up to 40 ms until the helper catches up; Mixer-side effects (nothing yet runs live).

### 2026-12-21: native sessions reopen in the app

Project lead: "Sessions first". File > Save in the Multitrack editor now writes through the app's own session types and saver (`session/model.rs`, `file.rs` and `validate.rs`, included as source; `pathdiff` is the app's own dependency). The session that was opened is read with the app's loader (`file::open`, which finds media by the path from the session's folder first), the window's changes are put into the typed session, and `file::save` writes "<name> (native edit).altaudio" beside it (never over the original; refused if the two paths were the same). Changes carried: each track's mute, solo, arm and volume; clips moved, cut (the second half gets its own id), deleted; clips dropped or inserted (a pointer to the file, not a copy); takes recorded and clips run through an effect (written as WAV files into "<name> (native edit) media" beside the session, the clip pointing at its file); tracks added or taken out. Everything else in the session (effects chains, sends, envelopes, markers, anything a newer build writes) is kept as it was, because the original is rewritten, not rebuilt. After the write the file is read back with the app's loader and checked with the app's validator, and the status line says if the check found anything. A test (`native-ui/tests/session_roundtrip.rs`) makes a session with the app's types, changes it in the window (a cut and a move, an effect on one half, a file on a new track, a take), saves, and reads it back with the app's loader and validator: no problems, every file found, ids unique, the original file byte for byte unchanged. **Not done:** it has not been opened in the real app (only the app's loader and checks, which are its own code); the media folder is not cleaned when a later save makes a smaller session; clip fades and gain edits made in the Waveform editor are not carried to a session (that editor works on a file, not a session); the old JSON-patch saver (`model::edited_json`) is kept but no longer used.

### 2026-12-21: native Voice Chain on tracks

Project lead: "Send Voice Chain". In the Multitrack editor the Voice Chain tab (Track Effects) now holds a real chain per track, the same list the app saves in a track's `effects.slots`. The first empty row opens a list of all the app's built-in effects; picking one opens its settings (the dialog made from the effect's own settings) and Apply puts it in the slot. A press on a slot's name opens its settings with the values it has; its number turns it on and off; its arrow, or Delete with the slot picked, takes it out. Each change is one undo step. **How it plays:** the chain is applied by processing, not live: when a track's chain (or a clip's cut) changes, each clip of that track is run through the chain on a worker thread a piece at a time into a new temporary audio file, and the clip plays that file from then on; until it is ready the clip plays as it was and the status line says "Processing the Voice Chain...". A turned-off slot plays the clip as it was at once; a chain already processed is reused. This keeps the sound thread free of effects (they may allocate and keep state) and works on a 25 minute clip in constant memory, at the price of a wait after each change (the app's own engine runs chains live on a render thread, which the native window does not have). Chains are saved with the session (an effect slot already in the file keeps its sidechain, plug-in state and position, only its on or off and settings come from the window) and read back from it; a chain from a saved session is processed when the session opens. A test builds a chain through the panel's clicks, checks the clip quiet after processing, plays as it was when the slot is off, and undoes; another saves a chain and reads it back with the app's loader. **Not done:** the Clip Effects tab, presets, Input and Output levels, the Mix control, dragging slots to reorder, plug-in slots (kept in the file, skipped when processing), effects that need a sidechain or noise print, live preview while a setting is dragged, and the master and bus chains.

### 2026-12-21: native Voice Chains play live

Project lead: "Make chains live". The earlier version processed each clip into a temporary file after every chain change; that is gone. A track with a Voice Chain on now plays through it as it goes (`native-ui/src/live.rs`): a render thread (one helper thread per such track) mixes the track's clips and runs the chain over them, a piece at a time, up to eight seconds ahead of the playhead, and keeps the result in a window the sound thread reads from without waiting (the same way a long file is read; a window that is not ready plays silence and counts a dropout). The effects, which may allocate and keep state, never run on the sound thread. The fader comes after the chain. **A change is heard in about half a second:** when a setting is moved, a slot turned off or an effect added, what is already made for the next half second keeps playing and the rest is made again with the new chain after a half second warm-up (so a filter or reverb is not cold at the join); the app's own engine works the same way (chains run half a second ahead, see the 2026-10-20 decision). A slot's settings are heard while they are being set: moving a slider in a chain slot's settings box changes the sound before Apply, Cancel puts it back, Apply keeps it (one undo step). The same live audio is what Session Mixdown and Check Loudness read, so exports include the chains. Tests: a track plays quiet through Hum Cut and loud again after the chain is turned off while it plays (no block missed after start-up); the panel test builds a chain through clicks and checks the mix. **Not done:** effects whose settings the app can change without rebuilding (`Processor::update`) are rebuilt instead, so the filter state restarts at each change (the warm-up hides it); a track with its first effect added while playing restarts the sound; no live preview for single-clip effects; the other limits of the 2026-12-21 Voice Chain entry (Clip Effects tab, presets, levels, Mix, reordering, plug-in slots, master and bus chains) stand.

### 2026-12-21: native Voice Chain panel: presets, levels, reordering

Project lead: "Finish Voice Chain". In the Track Effects tab of the native Voice Chain panel:

- **Presets.** The Presets box opens the list of the app's own 45 built-in Voice Chain presets (`src-tauri/data/voice-presets.json`, read as it is: Podcast Voice and its Host, Guest and Co-Host versions, Voice Over, Radio Announcer, Breath Gate, Hum Cut, Rumble Cut, Telephone and the rest); picking one replaces the track's chain and levels with the preset's in one undo step, and the box shows its name until the chain is changed another way. Saving your own presets is not done.
- **Levels.** Input and Output gain (in dB) and Mix (how much of the sound is the chain, how much is the track before it) now do what they say and are saved in the session with the track's chain (`effects.input_gain_db`, `output_gain_db`, `mix`). Over a level box the mouse wheel changes the gain half a dB per step and a press puts it back to 0 dB; the Mix slider follows a press and drag (one undo step). The dry part is lined up with the chain's own delay, so a Mix under 100 % does not smear.
- **Reordering.** A press on a slot's name picks it; letting go on the same row opens its settings, letting go on another row moves it there (one undo step).
- Tests: a preset becomes the chain and levels and shows its name; the wheel, press and Mix drag change the levels with the right undo steps; a slot dragged to another row moves and undoes; a live track with Mix 0, 50 and 100 % and with gain in and out plays the right levels; a saved session returns the levels through the app's own loader.

**Not done:** the Clip Effects tab (a chain on a single clip, run before the track's; the tab is still a picture), saving and deleting presets of your own, typing a level, the master and bus chains. The design for a clip's chain is the same live audio per clip placed under the track's chain, which is a day of work, not a part of this one.

## 2026-12-21: native Clip Effects tab

The Clip Effects tab of the native Voice Chain panel now works. A clip carries its own chain and levels (read from and saved to the clip's `effects` in the `.altaudio`). The tab pair switches `clip_scope`; with no clip picked the panel says "Select a clip to give it effects." and presses do nothing. Edits go through the same `Edit::Chain`, now with an optional clip, so undo covers them. In playback a clip with an enabled chain gets its own live source (key track*100000+clip+1) that runs before the track's chain and fader. Web stays the default; native stays behind its flag.

## 2026-12-21: typing level values in the native Voice Chain panel

A press on the Input or Output box now lets a number be typed (web: click the value to type). The first key replaces the old text; Enter or a click elsewhere sets it, held to plus or minus 24 dB, as one undo step; Escape or text that is not a number keeps the old value. Only digits, minus, plus and the point are taken. A double click on the dial beside the box resets it to 0 dB (before, a single press on the box reset it). The wheel still moves it half a dB. Works on the track chain and, with the Clip Effects tab in front, on the picked clip.

## 2026-12-21: native master chain

The native window has a Voice Chain on the master. A press on the Master strip in the Mixer picks it (the panel label reads "Master"; the Clip Effects tab does not apply to it). It uses the same slots, presets, levels, typing and undo as a track, through `Edit::Chain` with the target `MASTER`. In playback the master chain runs on the whole mix after the track faders, as one live source on a helper thread, so a track fader move is heard about half a second late while a master chain is on (decided 2026-10-20; the master has no fader of its own in the native window yet). A fader move rebuilds the master's live source, so it can gap briefly. It is saved to `master.effects` in the `.altaudio` through the app's own saver and read back on open. Bus chains are not built: the native model has no bus tracks or routing yet.

## 2026-12-21: native markers

The native window now has markers (Multitrack editor only). Edit > Markers adds Cue, Retake, Cut this, Great bit, CD Track, Cart Timer and Chapter markers at the playhead, named as the app names them ("Marker 3", "Track 2"), each one undo step; Delete Selected and Delete All work, and the shortcut keys come from the menu. A marker draws as in the web editor: a flag and name on the ruler, a faded dashed line over the lanes, a faded bar for a range. Window > Markers adds a Markers tab next to Voice Chain (buttons + Cue, + Range, Delete, Delete All; rows with colour, name, start and type; a click picks, the cross deletes). Markers are read from the session on open and written back through the app's own saver: a marker already in the file keeps its description, chapter link and other fields, and a position the window did not move stays exactly as stored. Not built: + Range (the native editor has no time selection yet), Search, renaming, changing a marker's type or colour, dragging a flag on the ruler, and File > Export > Markers and Chapters (the web dialog has not been dumped for the native replay). Chapter markers made here are saved, so the app's own chapter export works on the saved session. The one timing test for live tracks now allows up to 24 missed blocks at start, after it failed on a busy machine.

## 2026-12-21: live track dropouts traced and fixed (native window)

Cause. The live-track test missed 5 to 6 blocks on a busy machine. Measured with a scratch test that logged where each miss fell: (1) the first reads came before the helper thread had made anything (misses at frame 0 and 2048); (2) the sound thread read the window with `try_lock`, and the helper thread took the same lock for every step it made and while it trimmed the old audio, so a read that landed inside that short hold failed. During the helper's catch-up bursts about one read in ten collided; at real playback speed it is rarer but would still click now and then (about once in ten minutes by estimate, which is not measured). Rendering speed was not the cause: a 10 s hum cut renders in about 20 ms. The test reads about 40 times faster than real time, which only made the collisions more frequent.
Change. The window is now a fixed ring read without a lock (a copy checked after the fact against the writer's start and a generation count; a copy that raced the writer counts as a dropout and plays silence), nothing is allocated or moved while the writer works, and the first half second is made before the track is handed out. The file-backed window in `audio.rs` keeps its lock but the old window is freed after the lock is let go. The test limit stays at 5 (it measured 0 here, idle and with 16 busy loops on 4 cores, 6 runs). A new test reads a ramp while the helper rewrites the window, with seeks, and checks every sample.
The current app is not affected. Its output callback takes audio from `rtrb` queues (`bed.pop()`), which are lock-free; its `try_lock` calls (plan, levels, chains) are on the render thread, where a failed lock only delays picking up a change by one loop. Its audio can still underrun when the render thread falls behind, and `underruns` counts that.

## 2026-12-21: Short playback log (issue 493)

The playback log wrote a line for every picture and every read-ahead, so a short test made a file too long to post. It now writes one summary line a second: on the page side the picture count, get and paint times, the gaps between pictures (45 to 100 ms and over 100 ms are counted) and the look-ahead; on the decoder side the counts and times of read-ahead, pictures taken from the line and read-on steps. Seeks still get their own line, since they are rare and show the jump cost. The system player line is unchanged. A minute of playback is now about 60 lines per kind instead of thousands. The old per-picture detail can come back if a short log is not enough.

## 2026-12-21: native Publish Package

File > Publish Package... in the Multitrack editor opens the dialog drawn from the web dump (Title, Description, Season, Episode, Type, Explicit, Folder with Browse, Format, Preset, Sample rate, Channels, MP3 mode and bit rate, Loudness, Scan loudness, Cancel, Make Package). Make Package turns on once a folder is typed or picked, as in the Session Mixdown dialog. It makes one folder named for the episode (`native-ui/src/package.rs`): the mix brought to the chosen loudness by one fixed gain (the app's rule: integrated loudness to the target, held back so the true peak stays under the limit), written in the chosen format with the app's own writers, the chapter markers written inside the file (`export/chapters.rs`), the finished file read back and checked (`export/verify.rs`), and the files to copy into a host (`publish.rs`: chapters.json, episode.json and the rest), all the app's own code included as source. It runs on its own thread with the status line saying so; nothing is sent anywhere. Differences from the web dialog: a package that already exists is refused (nothing is written over a file) where the web asks to replace it; the file is mixed at the sound device's rate, always stereo, so the Preset, Sample rate and Channels lists are shown but not used; the folder name uses a table of accented Latin letters in place of the web page's Unicode decomposition; Scan loudness does nothing yet; the Description box is one line. Not built: File > Export > Markers and Chapters. Its dialog is not in the dump, because the demo session the dump runs on has no markers and the item stays off there; adding markers to the demo changes every picture, so it needs its own step.

## 2026-12-22: native Markers and Chapters export, and a reference dump with markers

File > Export > Markers and Chapters... works in the Multitrack editor (the menu item is on once the session has markers). The frame is the web dialog's dump, taken with three markers in the session: `AAE_ONLY="File > Export > Markers and Chapters..." node native-ui/reference/dialog-dump.cjs <url> <out>` opens only that item with `window.__AAE_MARKERS__` set (the mock session then holds an Intro and an Interview chapter and a cue), and writes `dialogs-only.json`, so no existing dump or picture changes; the result is `native-ui/data/dialog-markers-chapters.json`. The Format list (timestamp list, CSV, podcast chapters JSON), the two choices (chapter markers only, every marker; the first is off, with the page's note, when there are no chapter markers), the preview and the warnings are made by the app's own chapter code (`markers.rs`: `chapters_of`, `render`, `warnings`), so the text is what the web page writes; the dialog redraws on every choice, and the box and buttons move with the number of warnings as the page's do. Save... asks where to put the file (name "<session> markers" or "<session> chapters", the type's extension) and closes the dialog when it is written. Compared with the web picture of the same state: frame, text, boxes and buttons line up; the preview text is drawn a little heavier, and the web select shows a focus ring that the native one does not. The marker flags and lines on the ruler and lanes were compared with the same picture: positions match to about one pixel.

## 2026-12-21: Windows CI job gets 55 minutes

The Windows CI job was cancelled twice (PR 681 once, PR 682 once) at exactly its 40 minute limit, after every real step had passed, while it saved the Rust cache. Runs take 25 to 40 minutes depending on the runner, so the limit was too tight. It is now 55 minutes. No test was skipped or changed.

## 2026-12-22: the native interface in the program, for testing (experimental switch)

Project lead: "push all this in the backend of the program for testing and swapping out", "have it in settings for testing to toggle these on and off for experimental and we can remove it once in rust when we remove typescript and svelte functions"; the standing rule from 2026-12-20 holds: the old interface stays embedded until the native one is checked as 1:1, and only then is it removed.

How it is wired. Nothing of the web interface is removed or changed in behaviour; the native window is a second program (`aae-native`, built from `native-ui/`) that sits beside the main one, and the main program's start-up (`src-tauri/src/ui_switch.rs`, which already started it for `--ui=native`) now also reads a saved setting:
- The choice is made in this order: the argument `--ui=web` or `--ui=native`, then `AAE_UI`, then the preference `experimental.native-ui` in `preferences.alprefs` (read from the config folder, or `data/config` in portable mode, before any window exists), then the web interface. So `--ui=web` is always a way back, whatever is saved.
- Edit > Settings > General has an Experimental box, "Start the native interface instead of this one". It saves at once (not with OK) and takes effect the next time the program starts. The native window shows the same page (re-dumped from the web page) and its box reads and writes the same preference, so the switch works in both directions: from the native window, tick it off, close, start again, and the web interface comes up.
- If `aae-native` is not beside the program, or does not start, the web interface starts as usual (this was already so).
- A file given to the program (File Explorer's Open with) is passed on: a session file as `--session`, anything else as `--file`.
- Test builds: `.github/workflows/test-build.yml` now also builds `native-ui` (features `window,sound`) and puts `aae-native.exe` in the same folder as the program in the artifact; if that build fails the test build still finishes with the web interface only (BUILD.txt says which). Release builds and installers are not changed: the native program is not in them yet.
Not done: the installers do not carry the native program; relaunching after the switch is changed is by hand (close and start the program again); the switch is not in Settings search. Removal later: delete the Experimental box in `SettingsDialog.svelte`, `src/app/experimental.ts`, `ui_switch.rs`, and the native program's use of it, when the web interface goes.

## 2026-12-22: native time selection in the Multitrack editor

The project lead asked for the time selection (item 1 of the list). The Waveform editor already had its own (drag in the file, the Time Selection tool, Silence, Crop and the rest); what the Multitrack editor lacked was one, so that is what was built. With the Time Selection tool (Edit > Tool > Time Selection) a drag on empty lane space selects a stretch of time; a drag on the ruler does the same with any tool and leaves the playhead where it was; a click without a drag clears it (and a click on the ruler moves the playhead, as before). It draws as the web editor's does: a pale band over the lanes with a line at each edge, and a paler band on the ruler. Time Info shows it. Edit > Select > Clear Time Selection clears it. Markers use it as the web page's do: Add Range Marker and Add Subclip Marker are on only with a selection and mark it; Add Chapter Marker and Add Cart Timer Marker mark the selection when there is one and the playhead otherwise; the Markers tab's + Range button is on with a selection. Not built: grabbing an edge of an existing selection, snapping, edge scrolling while dragging, and the edits that work on a selection in the Multitrack editor (delete or ripple delete the time selection, trim to it, silence it in the selected clips): those are the next piece.

## 2026-12-22: native clip gain and fades carried through a session

Item 2 of the list ("Waveform fades and gain carried into sessions"). What the native Multitrack editor lost: a clip's gain and fades in a session file were kept on save only for a clip taken whole; they were not heard (playback and the mixdown ignored them), and a clip cut in two gave both halves the whole clip's fades. Now a clip carries its gain and its two fades (length, shape and bend) from the file (`ClipLook`, read in `model.rs`). They are heard: the gain multiplies the clip's level and the fades become a volume curve on the clip's source (the shapes and the bend are the app's own `fade_curve` rules), before the clip's own Voice Chain and the track's fader, and the same sources are what Session Mixdown, Check Loudness and Publish Package read. A cut gives the first half the fade in and the second half the fade out. Saving writes them back through the app's saver: values the window did not change stay exactly as the file had them; a cut clip's halves get their own fades. The Waveform editor itself already played and drew gain and the volume curve of the open file's clips (`waveedit::clip_sources`), and Save Audio As bakes them. Not carried: a clip's volume envelope (the points of the Volume envelope, as opposed to its fades), clip gain and fades cannot yet be changed in the native Multitrack editor (no handles, no Clip > Fade menu items), and crossfades between overlapping clips are not drawn or heard.

## 2026-12-22: native, the smaller pieces (item 5)

Built:
- **Publish Package:** an episode that is already in the folder is asked about ("Replace the episode?", Cancel or Replace) instead of refused; Replace deletes the old audio file and writes the package again. The Sample rate and Channels lists work (the rate is resampled by the app's writer; Mono folds the mix; Stereo keeps two), and the check reads the file back at that rate. Scan loudness measures the mix as it would be written (on its own thread) and says in the status line how loud it is and what the chosen target would do to it (the page shows this under the button; the native text is in the status line, not in the dialog). The Description box takes new lines (Enter) and shows its text from the top. The Preset list still does nothing.
- **Markers:** double-click a row in the Markers tab (or Edit > Markers > Rename Selected Marker...) to type a name (Enter keeps it, Escape does not; one undo step); a click on a row's type moves it to the next type (the page uses a list; one undo step); a search box under the toolbar keeps the rows whose name has the text; a marker's flag on the ruler is dragged to move it (one undo step) and a click on it goes to it. Not built: the colour of a marker, and the type list.
- **Voice Chain presets of your own:** the save and bin icons beside the Presets box (drawn natively, not the page's icons). Save asks for a name and keeps the chain of the track (or the master) in the preferences under the page's key `voiceChain.presets`, so the web page shows the same presets; they come after the app's in the Presets list. The bin deletes the shown preset when it is one of yours. A built-in name is refused. Not built: the star (favourites), import and export of preset packs.
Not built: **plug-in slots** (VST3 hosting runs in a separate host process in the app, and the native window does not start or talk to it yet; a slot that holds a plug-in is skipped), and the marker colour.

## 2026-12-22: native video pictures

The last item of the list. The native window can show a video's pictures, through the app's own video reader (`src-tauri/os-video`, built into the native program as a path dependency, feature `video`, which the window turns on): the system's decoder on Windows and the built-in H.264 decoder (the app's `pure-video`, ArtCraft's craft-video, already credited) as the app's builds use them. Opening a file with a video type (mp4, m4v, mov, mkv, webm, avi, wmv) opens its sound the usual way and, beside it, its pictures on a thread; if the pictures cannot be opened the status line says why and the sound still plays. A Video tab joins the left bottom group (Window > Video turns it on and off; it comes to the front when a video opens) with the picture at the playhead and four lines: the file, its size, frame rate and codec, how many pictures were made and how long each took, and how many came late and how many asks were skipped. The sound is the clock: the window asks for the picture at the playhead each frame; the decoder works on a thread of its own, takes the newest ask, and a picture it was too slow for is skipped, never waited for, so a slow decoder shows as numbers (late, skipped) and never holds the sound or the window up. This is also how to find out whether the current build's video trouble is in the web view or in the decoder (docs/native-vs-web-measurements.md): the same decoder runs in both; if the numbers here are good on a file where the current build stutters, the web view's bridge and canvas are the difference.
Checked: a test with a stand-in source (the newest ask wins, a slow decoder is skipped and counted late, the tab follows the playhead), and a test that makes an H.264 file with ffmpeg and decodes it with the real decoder on Linux (skipped where there is no ffmpeg). Not checked: the Windows decoder (CI builds it; nobody has run it), long files, files with a rotation, seeking far across a file, and a video with several audio tracks. Not built: the Video tab is not the web Video panel's layout (it was not dumped); there is no offset control, no frame stepping, no Mixdown Into Video, and the picture is not drawn in the preview pictures.

## 2026-12-22: Playback keeps its picture on a small step back of the panel's clock (issue 493)

Dean's 0.75.16 logs (both routes) show the decoder asked to SEEK about once a second, always with the decoder one second ahead of the request and the read-ahead line full. A request that lands before the first picture in the line, by more than half a frame, cannot be served from the line, so the line is thrown away and the decoder goes back to an earlier keyframe. Each such seek cost 25 ms right after the start and up to 690 ms ten seconds in, and the next seconds then show gaps of 300 to 700 ms and falling read-ahead: the stop and go he describes. The decoder, the paint and the fast fetch are all fast in the same logs. The likely source is the panel's own clock (the playhead number plus the time since it arrived plus a lead) stepping back by a frame or more now and then. The panel now skips a request that is less than 0.25 s behind the one asked for last in the same run of playback, so the picture on screen stays until the clock catches up. A step of 0.25 s or more still goes through as a real jump, and a seek while stopped is never held. The window line in the playback log gains `held-back=N`, how many requests were skipped that way, so the next logs show whether this was the cause. Alternative considered: serve a small step back from the picture already shown inside the decoder. Rejected for now because the decoder does not know whether it is playing (a frame step back must still seek). Not verified on Windows; Dean is asked to repeat the two 30 second runs.

## 2026-12-22: Native video moved up the Rust order (issue 493)

The project lead asked for native drawing of the video picture to remove the hand-offs that Dean's logs show (decoder fast, paint fast, gaps still uneven). Video now follows the native surface fix and the Waveform editor step, ahead of Spectrum, Meters and the Multitrack lanes. Plan, decoder decision (keep the current decoder, copy each picture into a GPU texture) and gates are in `docs/plan-native-video.md`. First built: the SEEK line of the playback log gains `line=first..last  shown=time`, the line's span and the last picture given when a request missed, and `os-draw` gains `video_fit` and `pick_picture` with tests. Alternative considered: build the video surface before fixing the Waveform junk. Rejected because both use the same child surface, and a flaw in it would show up twice. Not built: any window or texture code. Steps from V1 on need the project lead's PC and Dean's.

## 2026-12-22: Native surface, three causes of junk and lag found by reading (V1 of the native video plan)

Read only; not run, because the surface is Windows only and the build workspace has no Windows target. Dean's report on 0.75.0 was a messed up waveform, lag and blank areas. Three causes in `os-surface`: 1) when the peaks of a file were not built yet, the column builder answered with an empty list, the upload was skipped, and the buffer kept the last picture's columns while the shader was told to draw a full width of them, so old or other columns showed. The columns are now always one pair for each column and channel, zero filled. 2) The page sends a scene for each scroll step, and the surface rebuilt the columns for every one of them on its own thread, one after the other, so it fell behind. The columns are now rebuilt once, when the next picture is drawn. 3) A drawing that failed (surface lost or out of date) was set up again but never redrawn, which left the box blank until some other event. It now asks again, up to five times in a row. Not found: whether the window and the surface size disagree during the 120 ms before a resize settles (the picture could stretch for that moment). Not verified: needs Dean's PC and the project lead's. The setting stays hidden until one of them has tried it.

## 2026-12-23: Native window merged into main, both interfaces kept (project lead)

The project lead asked for the native window branch to be taken over and merged, with a toggle between the two interfaces, and for web view code to be removed once the Rust interface works, only for the parts that are at parity. The web interface stays the default. Removal follows the stages in `docs/swap-removal.md`. Not done yet: nobody has run the native window on a real PC, it does not use the app's audio engine, releases do not ship it, and it runs on Windows only as a window build. Licences in `native-ui` were checked from `cargo metadata`: permissive, plus MPL-2.0 (symphonia) and LGPL-3.0 (mp3lame), which the app already uses. Alternative considered: wait for parity before merging. Rejected because the branch gets harder to merge the longer it stays apart.

## 2026-12-23: Native Video tab made comparable with the web panel (issue 493, project lead)

To see whether drawing video without the web view cures the stalls, the two have to be measured alike. The native Video tab now decodes at the panel's width (up to 1280) instead of a fixed 480, holds the picture on a step back under 0.25 s while playing, and writes the same per-second line to `video-playback.log` (`route=native`). The one switch is the playback log in Settings: the app passes the log file to the native window when it starts it. Still different, and to be kept in mind when reading a comparison: the native window plays sound through its own path, not the app's engine, and its video panel is the narrow right column.

## 2026-12-23: First run of the native window: icons, About and text (project lead)

Steve's first test found missing icons, no app or About picture and odd text alignment. The Files toolbar and the Voice Chain's bottom buttons now draw the web page's icons; About shows the logo and the real version; dialog text no longer keeps the line breaks of the web page's source; the window and the Windows program carry the app icon (`tauri-winres`, already used by the app, MIT). The misaligned top menus did not show in the rendered pictures and wait for a screenshot.

## 2026-12-23: Native top menu names no longer move when a menu opens (project lead)

The bar placed names by the native text widths while the open menu, and the click areas, used the positions read from the web page, so a name jumped a few pixels on click (up to about 9 at Help). Both now use the same positions.

## 2026-12-23: Pan from old sessions was 100 times too small

Decision: the old session importer writes track pan and clip pan lines in the session's own unit, -100 to 100. It wrote -1 to 1 before, so every imported pan played close to the middle. Track pan keeps the two side levels stored in the file, so the mix sounds the same. The original program shows pan on another curve, so our number can be smaller than its readout. Volume values and volume lines were checked against a screenshot of the original program and match. Clip pan lines have not been checked against it. Sessions imported before this need to be imported again.

## 2026-12-23: Native Files toolbar and Voice Chain power button respond (project lead)

The restored icons did nothing when clicked. The five Files toolbar buttons now act (the two New buttons open the same dialogs as the menu, which do not create anything yet; Import Folder opens the audio files in the folder, not in its subfolders; Remove takes the picked file off the list and refuses the one open in the editor). The Voice Chain power button turns all effects off or on as one undo step. The level show or hide button and the preview buttons still do nothing.

## 2026-12-23: QuickPass works in the native window (project lead)

The native QuickPass panel was a picture. It now scans and fixes, on the same `quickpass_scan.rs` rules and presets as the web interface, with the window measuring moved there from the Tauri command so both use one copy. In: Remove Silence, Short noises and Mark Audio; Mark, Split and Strip (gaps open, or closed on the track or all tracks); settings steps, Find Levels, the built-in presets, one undo step per fix. A scan runs on its own thread.

Not yet in native: Click Repair and Clip Repair, Turn Down (needs volume envelopes), Voice Chains in the measured audio, saved presets and settings, choosing tracks (it scans the selected clip, or every track that is not muted), and the Waveform editor's open file. After an undo the list asks for a new scan.

## 2026-12-23: Native video has a large view (project lead)

The native video picture sat in the narrow left column, too small to compare with the web interface's Video panel. A press on it now shows it over the editor, at up to the same 1280 pixel decode width, with the transport left free; a press on the large picture goes back. The playback log line says which view it was (`view=large` or `view=panel`), so test logs can be compared at a like size.

## 2026-12-23: The native window plays the multitrack through the app's engine (project lead)

The window first played with its own small mixer, so it could not be judged against the web interface. Its Multitrack editor now builds the app's session from what it shows (the same code that saves) and plays it with the app's transport and engine, compiled from the app's own source. Audio that only lives in memory is written once to a temporary folder, removed on exit. `AAE_OLD_AUDIO=1` keeps the first path, to compare.

Still on the window's own path: the Waveform editor, recording, and any session the engine refuses (the status line says why). Plug-ins and instruments are silent in the native window, clip masks that run a Voice Chain are refused, and engine meters are not shown yet. Not heard on real hardware.

The native window's CI now also runs when `src-tauri/src` changes, since it compiles those files.

## 2026-12-23: Batch Convert works in the native window (project lead)

The native panel was a picture. It now converts a list of files on a worker thread with the app's own `export/convert.rs`, and tags and markers carry over through `batch_carry.rs`, moved out of the command so both interfaces share it. It never replaces a file: a taken name gets a number. Loudness targets (-16, -19, -14 LUFS with a -1 dB ceiling), silence trim and 10 ms fades were added the same day. Not yet in native: custom values, format settings, saved presets and choosing tags.

## 2026-12-23: Speaker Balance and Sync Tracks in the native window

Built from the app's own `speaker_balance.rs` and `dsp/sync.rs`, so both windows give the same numbers. Each voice track is rendered alone (clip gain and fades, no Voice Chain, no fader) on a worker thread. The result is one undo step, and is thrown away if the clips changed while measuring. Auto Mic Mix waits for track volume envelopes in the native window.

## 2026-12-23: Libraries panel in the native window

Uses the app's own `library` module, so a library made in either window opens in the other. New, open, add files (copied in) and To Track at the playhead. Not built yet: bins, search, preview, pictures, removing items, remembering open libraries and Network Libraries.

## 2026-12-23: Clip and track commands in the native window

The native right-click menu only ran Delete Clip and Split. The commands the session file already supports now run from it and from the menus, each as one undo step, following the web interface (a new fade is one second, a nudge is one timeline pixel). Mute, lock, polarity and audio type are carried on the native clip and written to the saved session, so the app's engine plays them. A duplicated track gets new ids when saved. Mics commands now read the audio type from the clip.

## 2026-12-23: Host profiles in the native window

The three profiles and their chains follow `src/app/host-profiles.ts`, built from the same preset file. The profile id and guest role are saved in the session.

## 2026-12-23: Mark Breaths in the native window

It runs with the same detector (`breath_detect.rs`), so both interfaces find the same breaths. It reads one selected clip with its chain and track volume left out, because the detector judges the recording, not the mix.

## 2026-12-23: Built Rust work ships under Experimental (project lead)

The project lead asked for all built Rust to be ready under the experimental switches. Windows releases now carry the native window (`aae-native.exe`) beside the program, in the installer and the portable zip; the web interface stays the default, and a failed native build does not stop a release. The native Waveform drawing has its checkbox back, off by default, under a new setting key so an old saved "on" (hidden 2026-12-14) does not return by itself; the 2026-12-22 fixes have not been seen on real hardware, and this is how they get tried. The privacy check now covers `native-ui`. Alternative considered: keep both in test builds only, which keeps untried code away from users but left the switch doing nothing in a release.
The Rust rule checks (the swap seam) are a choice there too, not only an environment variable, and a button opens the native window beside the web one. A button was chosen over running both from one switch: two programs keep the web interface untouched while comparing.

## 2026-12-23: Closing during a recording asks first

- Closing the window or Quit while a take runs now asks. Keep Recording is the default.
- Stop and Close ends the take, puts it in the session, then asks about saving as usual.
- Reason: closing mid-take could lose the take. Seen while reading a reference editor's release notes.

## 2026-12-23: Autosave in the native window

It uses the app's own autosave files, so recovery is the web interface's and nothing new is needed to read them. The copy has an id derived from the session's, so it cannot overwrite the app's copy of the same session when both are open, and it recovers to the "(native edit)" file, never over the original.

## 2026-12-23: Native window, the session's video

- The native window reads, keeps and saves a session's video and its start time.
- Video tab: Open or Change, Starts at, Remove, timecode, and black with a reason outside the video.
- A video opened over a session becomes its video. Its sound goes on the first track only when the session is empty.
- File > Export > Mixdown Into Video writes a copy with the mix from the video's first picture.
- The native mix uses the native window's own playback mix, so it carries the same limits as what that window plays.
- Still web only: audible scrubbing, the Video Reference bar, choosing a video's audio track.

## 2026-12-23: Native window, ruler scrubbing

- A click or drag on either ruler moves the playhead, as in the web interface. Time is selected in the lanes.
- With "Play audio while scrubbing" on, the sound follows the drag, using the same rule as the web (`scrubber.rs`).
- A recording still running when the native window closes is ended first, so it is in the recovery copy.

## 2026-12-23: Native window, a video's audio tracks

- A session clip now plays the audio stream the session chose. Before, the native window played the default stream.
- Opening a file with several audio streams in the Waveform editor lists each other stream in Files, named by its title.
- Not yet: stream rows as a tree, and dragging a stream to a track.


## 2026-12-23: the Rust window's Multitrack lanes zoom and scroll

The native Multitrack showed one fixed stretch of about 25 seconds with a painted ruler, so a real episode could not be tested in it. The scroll and zoom now live in one place (`native-ui/src/timeline.rs`) that drawing, hit testing, dragging and the keys all read. The wheel zooms at the pointer, sideways scroll moves the lanes, the zoom keys and Zoom Out Full work, the ruler labels follow the zoom, and playback turns the page when the playhead leaves the view. There is no scroll bar yet. Later the same day the tracks gained vertical scroll, and the wheel was matched to the web app: it scrolls the tracks over the lanes and headers, and zooms in time over the ruler or with Ctrl. Clip > Split All Clips at Playhead works too.

## 2026-12-23: the Rust window shows the session's video as a bar under the ruler

When a session has a video, the native Multitrack adds a row under the ruler with a bar from the video's start to its end (to the right edge while the length is unknown). Clicking or dragging on the row scrubs like the ruler. Dragging the grip at the bar's left end changes when the picture starts, as one undo step, never before the session start.

## 2026-12-23: Zoom to Selection and double-click select in the Rust window

View > Zoom > Zoom to Selection fills the editor with the time selection (or the selected clip in the Multitrack), Zoom to Session shows the whole session, and a double press on the waveform selects the part in view, as on the web.

## 2026-12-23: Export Selected Clips in the Rust window

File > Export > Selected Clips... opens the Session Mixdown box for the selected clip alone, starting at zero, with its gain, fades, effects and track fader. The Rust window selects one clip at a time, so it exports one.

## 2026-12-23: Export Track Stems in the Rust window

File > Export > Track Stems... asks for a folder and writes one WAV for each track that has audio and is not muted, all as long as the whole mix, as the web export does. It will not write over a file that is already there.

## 2026-12-23: trim and fade by dragging in the Rust window

Dragging a clip's left or right edge trims it, never past the audio its file holds. Dragging a fade handle sets the fade's length and a double press on the handle clears it. Each drag is one undo step. Locked clips do not move.

## 2026-12-23: playhead keys in the Rust window, and two double shortcuts fixed

In the Multitrack, the arrows step the playhead one pixel, PageUp and PageDown move it one screen, Alt with Left or Right jumps to the nearest marker, clip or selection edge, and Ctrl+Alt with them jumps between markers. These are the web app's own shortcuts. Ctrl+= zoomed twice and Ctrl+S in the Multitrack asked for two saves, because the window and the menus both answered; now only the menus do.

## 2026-12-23: a video request that arrives out of order no longer seeks (issue 493)

The playback logs showed the frame decoder sent back to a key frame about once a second during plain playback, 100 to 850 ms each time, with the read-ahead thrown away. The panel has up to three requests out at once, each on a thread of its own, so two can swap places, and the panel's clock can step back a little. 0.75.17 only guarded the clock. The decoder now keeps the last few pictures it gave or passed over (at most 12, about 32 MB) and answers a small step back from those, so neither cause makes it seek. A real jump still seeks. The fix is in the shared decoder, so the web panel and the Rust window both get it.

Measured on this build box with a 1280x720 H.264 file, a key frame every 10 seconds, 499 pictures at 25 a second, two neighbours swapped once a second: 20 seeks and a worst wait of 836 ms before, 1 seek and 1 ms after. In order, both give 1 seek. Not yet tried on the reporter's file or on Windows' own decoder.

## 2026-12-23: one program, with the native interface inside it

Project lead: no separate app, and the web view interface is to be removed once the native one looks and works the same. The native interface was a second program (`aae-native.exe`) that the editor started. It is now built into the editor (feature `native-ui`, on in release and test builds): the Experimental switch, `--ui=native` and "Open the Native Window Now" all open it from the same file. It opens empty, as the app does. If it cannot open, the web interface starts as before, and `--ui=web` always brings that back. A small stand-alone program stays in the source for quick work on the drawing and is not shipped. A failed native build now fails the release instead of leaving it out silently.

## 2026-12-23: Rust code may be taken from more of the approved sources

Project lead: take what is needed from the approved sources that are Rust, including ones that were ideas only, when their Rust code helps. So AudiForm 2, ProWave (both GPL-3.0-or-later) and FormWav (Apache-2.0) join SoundCraft and craft-libs as sources whose Rust code may be ported. Each file's own licence header is read first, the notice is kept, and `ATTRIBUTION.md` names what was taken. Their interfaces, names and themes are still not copied. Not possible whatever the use: ses2als (no licence) and Gtk Wave Cleaner (GPL-2.0 only).

## 2026-12-23: snapping, crossfades, time formats and dragging between tracks in the Rust window

The Snapping, Automatic Crossfades, Time Format, Clip Volume and Follow Playhead rows work and their check marks show the choice. They are read from and saved to the same setting the web interface uses, so both agree. Clips, clip edges, markers and time selections snap; Shift lets go. A clip can be dragged to another track, and a drop that overlaps another clip crossfades, as one undo step. Time readouts past an hour show the hour.

## 2026-12-23: panels, tabs and workspaces in the Rust window

The panels had fixed places. They now live in a tree of splits and tab groups (`native-ui/src/dock.rs`), built from the same list of steps as the web interface's workspaces (`src-tauri/src/docking.rs`), so all eleven workspaces and every panel row of the Window menu work. Lines between panels drag, tabs drag to another group or to the side of one, and each workspace keeps the arrangement it was left in (saved apart from the web interface's own, which has another form). The Default comes out in the same place as before to the pixel, held by a test. Panels not built yet open where they belong and say so.

## 2026-12-23: the Rust window's lanes drawn to match the web page

Checked by putting the two pictures of one session side by side. Added: the overview strip (drag the window to scroll, its grips to zoom, a press beside it to jump, and the button that shows the session), the tracks' scroll bar in the tracks' colours, the playhead's triangle, fade handles as boxes, the ribbed colour bars, the sample rate, and tabs that do not fit going into a list. Quiet sound is always at least a one pixel line. Numbers use the system's Cascadia Mono or Consolas, the faces the web page asks for; nothing is bundled for it. Panels are cut off at their own edge.

## 2026-12-23: Native interface: six more panels, several clips at once, and edits by the app's own operations

Decision: Properties, Soundboard, Playlist, Review, Takes and Metadata work in the native interface, and new session edits there go through the app's own operations.

- **One way to edit a session.** What the window shows is put into the app's session type, the operations the web page sends (`session/ops.rs`) run on it, and the window shows the result, as one undo step (`native-ui/src/doc.rs`). Rules already written in Rust for the web page (takes first) are used as they are, and everything a session holds that is not shown yet goes along. Reason: every feature still to come would otherwise need its rules written a second time.
- **Fixed: saving could change clips.** A stretched or looped clip, or one whose file has another sample rate than the session, was shown with the wrong length, and saving from the native window wrote that length. Clips now show and save as they are, to the sample when nothing was changed.
- **Track and master knobs** drag, reset with a double press, and take a typed value. Pan, Mono and the master's volume were shown as if always at rest; they show and save their real values.
- **Several clips.** Ctrl and a press adds a clip to the selection; moving, deleting, muting, locking, gain and Properties act on all of them.
- **Panels are described once** (`native-ui/src/form.rs`): the same description is drawn and is what a press is looked up in, so a button cannot be drawn in one place and work in another.
- Not there yet: Remix and Source Channels in Properties, and a picture of the cover in Metadata (it says whether there is one).

## 2026-12-23: Native interface: exports are the app's own mix, the open file's Voice Chain works, and dead buttons are counted

Decision: found while checking what is behind what is drawn, and fixed first because it changes files people make.

- **Exports, stems, the package, the video's sound and Check Loudness** used the native window's own simple mixer, which knew gain and fades but not pan, volume lines, buses, sends, ducking, stretch or loops. They now come from the app's engine, the one that plays (`native-ui/src/session_mix.rs`).
- **The Voice Chain and Audio FX panels for an open file** were pictures. The chain is now heard while the file plays and Apply writes it as one undo step. Audio FX and Sound Types work on tracks and clips too.
- **Settings.** Every control on every page shows and saves the setting the web page does. Which control is which setting was read off the web page itself by a script (`native-ui/reference/settings-map.cjs`), not by hand. Colors, the light theme and text size are saved but do not change the native window yet.
- **Dialogs.** A test opens every dialog, presses every button and counts the ones that do nothing (`native-ui/tests/dialog_buttons.rs`). The count may only go down: 30 dialogs in the Multitrack editor and 24 in the Waveform editor have at least one such button today. The older count of menu commands (170 of 214) did not see these, so it was too kind.

## 2026-12-24: Third-level menus open, and the native interface gets live dialogs, shortcuts and real track rows

- **A bug in the web interface, found while checking the menus side by side.** Menus three levels deep (Go To, Playback Speed, Add Track, Track Visibility, Clips of Audio Type, Adjust Selection, Timecode Rate) showed an arrow but never opened, by pointer or keys. Fixed in `MenuBar.svelte`. The native menus lacked them too, and the parity count did not see that; it counts them now.
- **Dialogs with results of their own** (`native-ui/src/modal.rs`) are described once, like the side panels, instead of being drawn from a recording. Long work runs beside the window with its progress and a Cancel button. Built this way: Loudness Match, the four Analysis pages, Match EQ, Auto Mic Mix, Reduce Bleed, Find Isolated Short Clips, Add Tracks, User Guide, Keyboard Shortcuts, About and the Log.
- **The mic tools moved** from the web interface's commands to `src-tauri/src/mic_tools.rs`, so both interfaces run the same code.
- **Shortcuts** follow the user's own keymap, second keys included, and changes are kept in the same file.
- **The Log in the native window** measures how it keeps up while playing, with the same rules as the web one, so the two can be compared on the same session.
- **Track rows** have heights, fold, hide, and show their input, output and automation as there is room; buses have rows. Clips are drawn by the page's rules: gain and fades shape the wave, mono files have one lane, automation shows its points, takes that wait are pale. A clip cut in two now keeps its own part of its automation; before, both halves got all of it.

## 2026-12-24: Lines and the level handle can be dragged in the native Multitrack

- Press a volume or pan line to add a point, drag a point to move it, Delete to take it away. Shift keeps its time, Alt turns off the snap to no change.
- The level handle in a clip's lower left corner raises and lowers the clip; a double press puts it back.
- Not yet: picking several points at once, lines for one effect's value, and stretch handles.

## 2026-12-24: Native New Session, templates and recording options

- New Session, New Audio File, Save as Session Template and Recording Options are live dialogs in the native window. New Session now starts with six tracks, as the web one does; before, the native one started empty.
- The code that makes a session or a template moved to `session_start.rs`, so both interfaces share it.
- Native recording now follows Recording Options: the latency trim, punching into the time selection with a run-up, stopping at its end, and replacing what was there. Before, it ignored them. Not yet: silencing the replaced part while the punch records, and several armed tracks at once.

## 2026-12-24: native interface: clip clipboard, five clipboards and Browse

- Cut, Copy and Paste of clips did nothing in the native multitrack view (they only worked on an
  open Waveform file). They work now, with Paste at the playhead on the selected track.
- Also added: Set Current Clipboard 1 to 5, Clips to Start and End of Session, Copy Bug Report
  Details, and Zoom to Session in the Waveform editor. Browse works in Save Audio As and Session
  Mixdown.
- Not the same as the web view yet: clips cannot be pasted into another session, and pasted copies
  of grouped clips are not grouped.
- Convert Sample Type works in the native interface: the Sample Settings choices, saved as
  "<name> (converted).<ext>" beside the source, then opened. It asks you to save first when the
  file has edits that are not on disk.
- Settings pages: Reset (Channel Routing), Open System Sound Settings, Open Download Page and Open
  the Native Window Now answer in the native interface.

## 2026-12-24: native interface: Ripple Delete and clip selection

- The five Ripple Delete commands now use the app's own rules (`clip_edit.rs`, `wave_edit.rs`).
  Before this, Ripple Delete of selected clips removed them without closing the gap.
- Added: Select All Clips in Track, Clips to End of Track, Next Clip in Selected Track, Time Around
  Selected Clips, Clear In and Out Point.
- The menu check (`tests/parity.rs`) only counts rows that are on in a fresh view, so it overstated
  parity: many rows that need a selection are still not built natively.

## 2026-12-24: native Bounce to New Track and Mix Down to New File

The native interface renders these with the same mixdown code as the web view, off the window's thread. One difference: a native bounce does not ask for a file path. The audio is saved with the session, and Save Audio As on a new mix keeps it as a file.

## 2026-12-24: a written file never goes silent for a missing source

Playback leaves a clip silent when its file is not there. A mixdown, export or loudness check did the same, with no warning, so a show could be written with a voice missing. They now stop and name the clips. Muted tracks and clips, and tracks left out by Solo, do not count. The idea that a missing file must never be turned into silence came from a fix in SoundCraft's history; the code is our own.

## 2026-12-24: native groups, Loop Clip, Make Unique Copy and Merge Clips

Same rules as the web view (`clip_edit.rs` and the session operations), one undo step each. Make Unique Copy writes to a "Clip Copies" folder beside the saved session, like the web view. Merge Clips keeps the merged audio with the session, like a native bounce, and does not write a "Merged Clips" folder.

## 2026-12-24: native Effects menu in the Multitrack editor

The effect entries now add to the selected track's (or clip's) Voice Chain, as the web view does. A native effect with settings opens them first and adds the effect on OK; the web view adds it and then opens its window.
This replaces the unused native path that processed the selected clip's audio for these entries: their rows were greyed, so it could not be reached from the menu.

## 2026-12-24: a cut never changes which of two overlapping clips is heard

On a track a later clip covers an earlier one. Splitting, range cuts and their undo added pieces at the end of the list, so a piece of the clip underneath came out on top. The session core now keeps each clip, and each piece cut from one, at that clip's height, and a removed clip goes back where it was. It is done once in `session/ops.rs`, so no editing command changes. SoundCraft's history showed the same class of bug; the code is our own.

## 2026-12-24: native menu rows for clip selections

Select All, Delete, Silence Time Selection in Selected Clips, Make Takes, Flatten Takes and Export Selected Clips are now switched on in the native Multitrack menus when they can be used.

## 2026-12-24: more native clip commands

Add Social Clip, Remove Stretch, Open in Waveform Editor, Export Time Selection and Insert Selected Files as Tracks now work in the native Multitrack menus. Export Time Selection opens the Session Mixdown dialog and writes only the selected part.

## 2026-12-24: saving waits out a file another program holds

A save writes a temporary file and renames it over the session. On Windows that rename is refused while a virus scanner, the indexer or a folder sync holds the file, and the save failed. It is now tried again for about a second. Other errors fail at once. The idea came from reviewing recent fixes in an approved source; the code is our own.

## 2026-12-24: native clip colors, session audio in the Files panel, three Clip rows

The native window drew a clip colored from the palette in its track color, because it only read `#rrggbb` and the page saves palette tokens. It now reads both. After opening a session it also lists the session audio in the Files panel, as the web view does; a listed file that was edited stays when another session opens. Clip Color, Split Channels to Tracks and Show in Files Panel now work there. The split uses the same Rust code as the page. Close Unused Media stays off in the native window until it can tell whether a listed file has unsaved edits.

## 2026-12-24: Duck Music Under Voice in the native window

Same rules as the page (`mix_routing.rs`). The tracks are read and changed in one pass, because a track added since the last save gets a new id each time the window builds the session.

## 2026-12-24: native Stretch and Loop Playback menu rows

Clip > Stretch > Time Stretch and Stretch and Pitch open the Properties panel, as on the page. The native window was listening for an older menu path, so the rows were greyed. Loop Playback was greyed although the Loop button worked.

## 2026-12-24: native Show in File Manager and Collect Session Media

Collect uses the app's own copy code on a worker thread. A file the session already names is now taken from the session, not from where the window first opened it, so the copy is what plays and saves.

## 2026-12-24: native Save keeps backups, and Restore From Backup works there

Native Save wrote over its own file with no copy kept, whatever the Keep older copies setting said. It now keeps copies the same way the web view does; the copy code moved to `session_backups.rs` so both use it. File > Restore From Backup is built in the native window (the newest 12 copies). Native Save still never writes over the session file that was opened.

## 2026-12-24: Phase Align in the native window

Clip > Phase Align uses the same correlation and notice line as the web view. One difference: when the best match is upside down, the native window flips the moved clip, not its whole track, because the native window keeps polarity on clips.

## 2026-12-24: Split into Frequency Bands in the native window

Uses the same split as the web view (`band_split.rs`): a track per band with Precision Filters, the original clip muted, one undo step.

## 2026-12-24: Check Loudness was greyed in the native Waveform editor

The command worked but its menu row stayed off with a file open. Fixed. The Analysis menu is also off in the native Waveform editor, and that one is a real gap: it can only measure the session so far.

## 2026-12-24: native export says when the mix clipped

The web view warns when a mix goes over full scale; the native window held the samples to full scale and said nothing. It now gives the same warning, for a mix and for stems. Saving an edited audio file as a fixed format is not checked yet.

## 2026-12-24: Analysis in the native Waveform editor

The native menus were recorded with no file open, so Analysis was greyed for a single file. It now measures the open file or its selection: the audio is written to a temporary float WAV and handed to the same analysis the app uses, then removed. Add Hum Cut stays a Multitrack action and says so.

## 2026-12-24: Save Selection As in the native Waveform editor

The selection of the open file is written through the same dialog as Save Audio As, with "(selection)" in the name. A format with a fixed ceiling now reports clipping there too. Zoom to Selection and the Select rows, recorded greyed with no file open, are on when a file is.

## 2026-12-24: the two fills in the native Waveform editor

Fill Single Click and Fill with Room Tone now work in the native window, with the sound made by the same code as the web view and the same limits. The room tone scan has no progress bar or Cancel here yet.

## 2026-12-24: the other ways to paste in the native Waveform editor

The native interface now has Mix Paste, Paste with Crossfade and Paste to New File in the Waveform editor. They use the same edits as the web view (`wave_edit`). Paste with Crossfade is one undo step here. Paste to New File writes the copied audio out a piece at a time, so a long copy does not have to fit in memory. Not yet in the native window: pasting into one channel only, and Paste to New File from clips in the Multitrack.

## 2026-12-24: stereo track commands in the native interface

Multitrack > Tracks > Swap Stereo Channels and Split Stereo to Center Mono now work in the native window. They set the same channel mix on the same clips as the web view.

## 2026-12-24: more File and selection rows in the native interface

Next and Previous Session or File, Close Unused Media and Snap Selection to Zero Crossings now work in the native window. Close Unused Media is more careful than the web view: it keeps files that are open, changed here or not saved on disk.

## 2026-12-24: marker commands in the native Waveform editor

They added markers to the multitrack session, not to the open file. The native window has no file markers yet, so these commands now say so and change nothing.

The same fix covers Delete: with nothing selected in the Waveform editor it removed the selected clip from the hidden session.

## 2026-12-24: the native interface keeps one undo history per thing

Opening a file in the Waveform editor cleared the only undo history, which also held the session unsaved flag, so closing afterwards did not ask to save. The session and each file now have their own history, as in the web view. Leaving asks about each unsaved thing in turn, and autosave follows the session.

## 2026-12-24: the native interface asks before another session replaces an unsaved one

Opening a session, by any route, silently dropped unsaved changes in the open one. It now asks to save first. The web view keeps several sessions open, so it did not have this.

## 2026-12-24: the native interface plays to the chosen output

It always played to the system's default. It now opens the output picked in Settings > Audio Devices (in the web view), falling back to the default. A change takes effect after a restart. Recording in the native window still uses the system's default input, and the Audio Devices page there does not list devices yet.

## 2026-12-24: Open Recent in the native interface

The submenu now lists the same saved entries as the web view, sessions first, and adds to the list when a file or session is opened or saved. It shows full paths, so two files with one name can be told apart. Sessions from other editors are listed greyed, since this window cannot open them. Find Recent File and the right-click remove are not there yet.

## 2026-12-24: user workspaces in the native interface

Save as New Workspace, Save Changes, Reset and Delete now work, and saved ones are listed in Window > Workspace. They are stored apart from the web view's, because the two describe a panel arrangement differently, so they do not carry across.

## 2026-12-24: Repeat Last Command in the native interface

It remembers the last Effects command. Repeat runs one that has no box of its own; Repeat Last Command Dialog opens the box again. Unlike the web view it does not yet rerun a boxed command with the same values, so that row stays grey after one.

## 2026-12-24: the native Waveform editor keeps a WAV file's markers

Markers kept inside a WAV were not read, so a copy saved from the native Waveform editor lacked them (the original file was never written over). They are now read when the file is opened, move with cuts and inserts, and are written into the saved WAV. They are not drawn or editable there yet.

## 2026-12-24: markers show on a file in the native Waveform editor

A file's markers are drawn as flags on the ruler with a line down the lanes. M adds one at the playhead, a range marker takes the selection, and Delete All Markers works. Each is one undo step. A WAV file keeps only plain and range markers, so the other kinds say so. Picking, renaming and dragging a file marker are not built in the native interface.

## 2026-12-24: the native Audio Devices page lists devices

Settings > Audio Devices in the native window lists the machine's outputs and inputs, keeps the choice where the web view keeps it, and has a working Refresh Devices. A new output opens once nothing is playing. The Waveform editor records from the chosen input, one channel or a pair. Multitrack tracks still record from the system default, since per-track inputs are not built there. Not checked on real hardware.

## 2026-12-24: Drive Manager in the native window

The native window has the Drive Manager: places, back, forward and up, a path box, filter, audio only, preview with auto-play, and import by button or double press. Folders are listed by the app's own browse code off the window's thread, and the choices are saved where the web view keeps them. Several rows can be picked and dragged onto Files or a track, the right-click menu is there, and the preview uses the app's own preview player. Not there yet: the arrow keys in the list and the date column.

## 2026-12-24: double press opens a clip in the native window

A double press on a clip in the native Multitrack editor opens its file in the Waveform editor, as in the web view. Fade handles and the volume line keep their own double press. Opening only the clip's part (the "Edit Clip Part" setting) is not built there.

## 2026-12-24: the Voice Chain over the waveform never runs a plug-in

A user reported that applying effects became slow with heavy VST3 plug-ins. The picture of what the Voice Chain makes of the waveform (0.74.0, #443) ran the audio through the chain after every change of a setting or the view, and an older run was not stopped by a newer one. Now a chain with a plug-in switched on in it is not drawn, a newer run stops the older one, and View > Hide Voice Chain in Waveform turns the picture off. What is heard, Apply and export never needed it. In the menu and not in Settings because Average Level (RMS), the other picture over the waveform, is switched there too. No new shortcut.

## 2026-12-24: the native window plays through the chosen device everywhere

The native Multitrack editor played through the app's engine, which was never told the choices in Settings, so it always used the system's default output. It is now told the driver, buffer size, output and channel routing when settings load or change. A new output whose sample rate differs from the one open files were decoded at waits for the next start in the Waveform editor, because those files would play at the wrong speed. The native window builds with ASIO when the main program does. The native Waveform editor's own output does not use ASIO yet and plays through the system driver. Not checked on real hardware.

## 2026-12-24: the native window records with the app's own recorder

The native window had a recorder of its own that kept takes in memory, recorded one track, always made a new file in the Waveform editor, and lost a take that ran past the end of the session. It is gone. The window now uses the app's recorder (`engine/record.rs`), as the web view does: every armed track records its own input to a file on disk as it runs, in the Recordings folder beside the session or in the cache until it is saved. A recording runs on past the end. In the Waveform editor the take goes in at the playhead. Takes on several tracks are one undo step, and the whole take stays behind its clip. The count before recording, input monitoring and a track's input menu work. A take is put in before the window closes or asks about unsaved changes. Not checked on real hardware.

## 2026-12-24: live meters and takes in the native window

Track, bus, master, Mixer and Voice Chain meters move in the native window, with the web view's rise, fall, held peak and over lights and the meter speed and colours from Settings. An armed track shows its input. A take is drawn on its track as it records. Asking the engine for the playhead's place also used up its level readings, so the Levels panel missed peaks; both now come from one reading. The Waveform editor's playback is metered too. Not yet: clicking an over light to clear it, and the growing take in the Waveform editor.

## 2026-12-24: the native Mixer matches the web one

The native Mixer has a strip for each track and bus that shows, scrolls when there are more than fit, and has outputs, sends (level, pre-fader, on and off, remove), pan, mono, a working master fader and MONO listening check, the wheel over faders, double press for 0 dB, and Rename and Delete on a bus's right-click menu. It uses the app's own fader travel and routing rules. Bus volume and pan knobs in the track headers can be turned, and faders and knobs are heard while they move. Playing with the Mixer in front goes through the app's engine like the Editor tab; before, it used the window's simpler path. Not yet: fader and pan moves recorded as automation, and the 3D label in 3D Space sessions.

## 2026-12-24: one transport bar under both native editors

The native Waveform editor had no transport buttons, and in the Multitrack editor Skip Selection, the L, R and M listening checks, the wave height, row height and zoom buttons were drawn but did nothing. Both editors now share one bar (`native-ui/src/transport_bar.rs`), laid out from the panel's middle and right edge so it is in place at any window size. Loop Playback and Skip Selection work in both editors, the engine doing it for a session. Playing starts inside a time selection. The clock can be pressed to type a time and right-pressed for the time format. The count before a recording is shown.

## 2026-12-25: The spectrum, one-side editing and finer rulers in the native interface

- The native Waveform editor has the spectrum under the waveform, as the web view does: the picture, the pitch line, left over right, box, lasso, brush and spot repair, the buttons over the area, reduce, remove, repair, play, and the Voice Chain on or previewed in the area. The Spectrum Controls panel is built.
- The sound work is the app's own `dsp::spectral`, on its own thread. Zoomed out, only the frames each column shows are read, so the picture of a long file costs no more than a close-up and no whole-file overview has to be built first.
- An edit whose file changed while it ran is dropped and says so.
- Activate Left or Right Channel and the L and R badges choose which side edits reach. An edit is made on both and the other side is then put back from the audio before it, in the one place every edit goes through. Deleting on one side silences it, so the sides stay the same length.
- Audio copied in one file can be pasted into another. Before, the native interface refused.
- Both native rulers now use the app's own marks. The old ones stopped at half a second, which showed the same label twice and none at all close up.
- The Roseus colors are in Rust too (`roseus_lut.rs`), the same numbers and notice as the TypeScript file.

## 2026-12-25: VST3 plug-ins in the native interface

- The native interface runs plug-ins with the app's own host code (`plugins`), each in a process of its own, instead of a stand-in that had none. The Plug-in Manager, a searchable effect list with plug-ins by maker, plug-ins' own windows, and what is set in them coming back into the chain are built. A test builds the app's own test plug-in and runs it through a real host process.
- A Voice Chain slot has an id, so its plug-in keeps running for it. A copy of a chain gets ids of its own: two slots cannot share one running plug-in.
- Applying, exporting and drawing use copies of a plug-in of their own, so the one that plays is left alone.

## 2026-12-25: dialogs fit any window, and a way back that is always there

- A tester found the native Settings page running past its box, over its own buttons and out of reach. Recorded dialogs stood where they were recorded, for a 1600 by 900 window. They are now put in the middle of any window, the backdrop covers all of it, and the Settings page is cut off at its edges and scrolls.
- "Back to the Normal View" is always at the bottom right of the native window, over any dialog. It turns the native interface off, asks about unsaved work, closes and opens the usual interface. An experimental view must never be one someone cannot leave.

## 2026-12-25: controls in the native window that looked alive and were not

The + Mono, + Stereo and + Bus row, the level box over the waveform, the Files panel's search and Edit > Find did nothing when pressed. They work now, as in the web view. The Files list scrolls. Show HUD, Show Average Level (RMS), Snap Selections to Zero Crossings (Always) and the Music, Podcast and Voiceover modes are built, saved where the web view saves them.

## 2026-12-25: the Phase Wheel in the native window

The Phase Wheel is built, with the app's own analysis. The native Waveform editor's player now feeds it as the engine does. While the Multitrack editor is stopped it shows the last sound heard rather than the sound at the playhead, which would need the whole mix worked out again for each move. The Loudness Match panel opens its dialog.

## 2026-12-25: Native view: noise print, .sesx export, file tags, cache and frequency masks

- Capture Noise Print, File > Export > Multitrack Session (.sesx), Edit File Tags, Clear Cache, Mask to Frequency Range and Remove Mask work in the native view. The learning, the writer, the tag code and the masked copy are the app's own files, so both interfaces do the same.
- What Clear Cache may delete moved to `cache_clean.rs`, and running a chain over a stretch moved to `chain_range.rs`. Both interfaces use them; nothing changed in the web view.
- The native view now plays a clip mask made in the web view. Before, it ran the chain over the whole clip.
- In the native view a mask keeps its place in the sound when a clip is cut or its left edge is moved. The web view keeps the box at the clip's left edge, which masks the wrong part of the right half after a split. Left as it is there, since that view is being replaced.

## 2026-12-25: Native view: updates, clip parts, Remix, and saving a file made here

- Help > Check for Updates works in the native view. It starts this same program without a window (`update_helper.rs`) and that runs the app's signed updater, so there is one updater, one address and one signature check. The download finishes first; the installer starts only when the window has closed. The optional check at start only says a version is out in the status line; "install it for me" is not done from the native view yet.
- Edit Clip Part, Insert Session as Clip, Meter Input Signal and Fit Music to Length (Remix) work there. An inserted session's mix is kept in the session's own audio, not in a folder of its own.
- Save in the native Waveform editor writes over a file the native view made (a copy from Save Audio As, or a clip's part). Any other file is still never written over while the native view is experimental: Save asks for a place.
- Fixed: in a session whose rate is not the sound card's, Merge Clips, Bounce and Mix Down gave sound at the wrong speed in the native view (44.1 kHz sessions on a 48 kHz card played fast).

## 2026-12-25: Native view: themes, favorites, Remove Music and process chains

- The light and classic themes and Sync with System are a last pass over the finished picture (`skin.rs`): everything is still drawn in the dark theme's colours, and greys are changed to the chosen theme's. Clip and waveform colours keep their hue. This keeps one set of drawing code and covers dialogs recorded from the web page.
- Favorites (the menu, a right press on a menu row, and the Quick Actions bar) use the same saved list as the web view.
- Remove Music's work moved to `remover_run.rs` and the process chain loader to `chain.rs`; both interfaces use them. A process chain in the native view works on a copy of the session and is taken in as one step at the end, so a step that fails leaves nothing behind.

## 2026-12-25: The 3D Space panel in the native interface

`native-ui/src/space_panel.rs` draws the room and its faders. Where a spot goes, snaps and turns is `src-tauri/src/space_ui.rs`, the rules the web panel follows, and every move goes through the app's own session operations as one undo step. With this the native interface has every built panel except the piano roll, which belongs to Music Mode.

## 2026-12-25: MIDI tracks and the piano roll in the native interface

`native-ui/src/midi_lane.rs` draws MIDI lanes, `midi_acts.rs` does what a press on them asks for, and `piano_roll.rs` is Edit Notes. The sums are the app's own `midi_edit.rs`, `midi_file.rs` and `tempo_map.rs`, and every change is one of its session operations. Adding a MIDI track needs View > Music Mode, as in the web interface; tracks a session already has show without it. Instruments a session plays with are now kept running too: the native interface used to let go of them because it only counted effects.

## 2026-12-25: Automation lanes, header effects and the ruler's corner in the native interface

Counting menu commands missed what is only pressed: the buttons left of the native ruler were drawn and did nothing. They work now (`native-ui/src/corner.rs`): the headers' mix and effects views, Follow and Follow Smooth, stretch handles, Snapping with its strengths, and a cue marker. Alt and a clip's edge stretches it, which the shortcut table always promised. A track's automation lanes (`auto_rows.rs`, `auto_acts.rs`) use the app's own lane rules. The status line no longer calls a command that ran "only noted here".

## 2026-12-25: Buses and automation recording in the native interface

A test showed that a bus fader or pan moved in the native interface was neither heard nor saved: only what the app's own operations changed on a bus reached the session. The session now takes a bus's fader, pan and Voice Chain from the window, and the Voice Chain panel shows and edits a chosen bus. Write, Latch and Touch record volume and pan moves through the app's own `auto_take.rs`. Moves of an effect's controls are not recorded from the native interface yet. A tall header shows its sends.

## 2026-12-25: The metronome, the tempo strip and bars and beats in the native interface

`native-ui/src/tempo_rows.rs` and `tempo_acts.rs`, with the app's own `tempo_map.rs` and `bar_ruler.rs`. All of it is behind View > Music Mode, as in the web interface, and a test checks that nothing of it shows with Music Mode off. The menus come from a dump of the web interface with Music Mode off, so its two rows (Bars and Beats, MIDI Track) are added to the native menus when it is on.

## 2026-12-25: Effect setting lines on clips in the native interface

A clip's line for a setting of one of its own effects shows, is picked from the small menu on the clip's title bar, and is dragged, cut with the clip and saved. Several points of a line are picked with Shift or Ctrl. The picked setting is kept by the id of the chain slot, not the clip, so it stays after an edit that loads the session again. Every menu command of both editors now answers in the native interface (`tests/parity.rs` allows none missing).

## 2026-12-25: The tools over the Multitrack lanes in the native interface

A check of the web view's pointer code, one gesture at a time, found that counting menu commands had hidden a lot. In the native interface the Razor and Slip tools could be picked and did nothing, the Time Selection tool dragged clips, a click on empty space did not move the playhead, and a plain click on a clip near a snap target could move or trim it. `native-ui/src/lane_tools.rs` now holds what every tool does: moving several clips over tracks, copies with Alt, the Razor (Shift for every track), slipping, selecting time over clips and moving its borders, the box, picking the space between two clips, trimming several clips together, bending fades, sliding the view with the middle button or by holding a drag at an end, and the pointer's shape. A press is a drag only after three pixels.

## 2026-12-25: Right-click menus, the wheel and the Waveform editor's pointer in the native interface

**Right-click menus are built when they open.** They were drawn from a picture-perfect copy of the web view's menus with one demo session, so rows such as Group Clips and Paste were always off, and most rows only noted what was picked. `native-ui/src/context_rows.rs` now builds each menu from the session; rows that are also in the menu bar take their state and shortcut from it. There are menus for clips, tracks, buses, empty lanes, the ruler, markers, the open file and its ruler, the Files panel and Voice Chain slots. A test presses every row of every menu and fails if one answers nothing. The arrow at the end of a Voice Chain slot opens its menu, as in the web view; it used to take the effect out.

**The wheel counts notches.** The window passed the wheel's smoothed pixels to code that takes one step for each call, so one notch over the Files list, a fader or the ruler was many steps. `native-ui/src/wheel.rs` counts whole notches and holds the web view's rules: headers and the track scroll bar size the tracks, Alt sizes one, Alt+Shift scales the waves, Ctrl and the ruler zoom in time.

**The Waveform editor** (`wave_tools.rs`): the borders of the selection can be moved, Shift reaches further, clicks and edges land on markers when snapping is on, the scroll bar and the top of the ruler slide the view, and so does the middle button.

## 2026-12-25: The Files panel's list in the native interface

`native-ui/src/files_list.rs`. The list picked one file at a time, its preview buttons were drawn and did nothing, and a file could not be dragged from it to a track. Now files are picked with Ctrl, Shift, a box and the arrow keys; headings sort and size their columns; the strip plays, loops, follows the picked row and seeks; and files are dragged to a track, the Waveform editor, Batch Convert or a library. Several files land on a track each or one after another, by the setting the web view uses, as one step of the history. Delete closes files only while the list has the keyboard, and never one with changes that are not saved. Files dropped from outside the window follow the same setting; they used to land on top of each other.

## 2026-12-25: The Libraries panel in the native interface

- The native Libraries panel is now the web page's: several libraries and the list of known ones, bins that fold and take what is dropped on them, search, filter, group and sort, tiles, colors, covers, details and tags for one item or several, the starter bins, clean up, and the Network Library (open read only, add, copy, pull a bin, update, export).
- A library is held as the JSON of its `library.json` and read and written by the app's own `library` module, so a field one window does not know is not lost. Every change is one step of the history. An undo writes the library back to its folder, as in the web page.
- What is open, the list, the view and the details are kept under the same preference names as the web page, so switching between the two interfaces keeps them.
- Waveforms and pictures in the list are read one at a time off the window's thread the first time they show.
- Bins are listed under each other, so their menu says Move Up and Move Down.
- Pull from Network Library shows the shared bins as a menu and takes one bin at a time. The web page has a box with ticks.
- Pictures need a decoder: `image` (MIT or Apache-2.0) with its PNG and JPEG readers only. It was already in the program's dependency list for other platforms.

## 2026-12-25: Track headers in the native interface

- The headers' right edge drags to make them wider (214 to 520 pixels, kept under the web page's name). What sits at a header's right end moves with it.
- A track or bus is dragged to another place by its header, with the app's own rules for it (`move_row_ops`), as one undo step.
- New in the headers: Invert Polarity, the 3D button in a 3D Space session, a bus's automation mode when the header is wide enough, and picking the Master by its row, which shows its Voice Chain.
- Tracks without a color of their own now have the same six default colors as the web page. They had four others.
- Fixed in both interfaces: a header let go over its own upper half sent the track to the bottom. It now stays.
- Fixed in the web page: in the narrowest headers the meter covered the Invert Polarity button.

## 2026-12-25: What goes along with something else, in the native interface

- Markers attached to a clip move with it, in the same undo step, however the clip was moved. They can be attached and let go from the marker's right-click menu, and new ones attach themselves when the setting says so. A clip made in the window is given its id then, and the session is written with it.
- Follow Playhead lets go of the view when it is scrolled by hand, and not when it is zoomed, by the web page's rules. The Waveform editor did not follow at all; it now does.
- The Levels panel stands its meters up in a tall panel, a press on a light puts it out, and a right press sets how far down the meters reach. The lights in the track headers go out the same way.
- Properties has Source Channels for files of more than two channels.
- Paste to New File works with copied clips.
- A take that is recorded into the Waveform editor grows there.
- Fixed: the line over the Waveform editor said "Not saved yet" and "32-bit" for every file.

## 2026-12-25: Settings pages that show what is on this computer, in the native interface

- Network Library, Cache and Files, Backup and Restore and Music Remover were pictures of the page
  with dead buttons. Their right side is now described in Rust (`native-ui/src/live_pages.rs`) and
  every button works through the same core code as the web pages. Work on folders runs off the
  window's thread.
- Export Theme and Import Theme work on the Appearance page, with the same file.
- Bringing a backup in drops the Settings dialog's own unsaved copy, so OK cannot write the old
  settings over the ones that were just restored.
- The native interface asks the system where Documents, Music and the other folders are, as the web
  one does. It guessed them from the home folder, so with Documents moved to OneDrive or another
  drive the two interfaces used different cache folders. This uses the `dirs` crate, which was
  already in the app.

## 2026-12-25: Unfold Layers in the native interface

- The LY button shows in a track's header when clips lie over each other, takes its room from the
  name, and gives every layer a band of its own. Edges, fades, lines, the level handle and the small
  menu of lines work inside each clip's own band.
- One clip dragged down to another band goes in front, dragged up it goes behind, as on the web.
- Whether a track is unfolded is no part of an edit, so undo and redo leave it as it is.

## 2026-12-25: Long files in the native Waveform editor

- **An edit writes only what it changed.** Every effect, however short its selection, wrote the whole
  file again, and every edit read the whole file for its picture, all on the window's thread: about a
  second per half hour of audio. New audio now goes on the end of what is there (`Audio::Joined`),
  its clip plays it from there, and the picture comes from peaks that are known already. Only the
  blocks at a cut are read again.
- **No silence at a cut or at the start.** A long file is read through one window around the
  playhead, which could not follow a jump from one cut to the next, so playing over a cut in a file
  over two minutes dropped a few hundredths of a second, and so did starting in the middle. Cuts are
  now mixed ahead of the playhead, and what is heard first is read before it starts.
- **Long work runs beside the window.** Effects, the Voice Chain, Stretch, Reverse and Invert over
  more than 20 seconds show their share and a Cancel button.
- **Stretch goes by the selection.** It stretched the whole file whatever was selected. Markers move
  with it. An effect leaves its stretch selected, as on the web.
- **Pitch Tune and Pitch Curve** have their dialog in the native interface.

## 2026-12-25: Effect windows in the native interface

- An effect opens a window that floats over the editor, as on the web: it moves by its title, what is
  set in it is heard at once, and the rest of the app can be used beside it. The box with sliders and
  an Apply button it replaces is gone, and so is its code.
- One change is one undo step with the setting's name ("Limiter Ceiling"). A drag is a step when it
  is let go, the wheel when it rests. The open file's chain in the Waveform editor is a preview until
  Apply writes it, so it makes no steps.
- The windows have the web ones' faces: the Parametric EQ's graph over the sound, response graphs,
  the points of Dynamics Curve and Phase Curve, Dynamics, Speech Leveler, Opto Leveler, Tube Preamp,
  Convolution Reverb, Vox Strip, Amp Model and Shaped Noise Reducer. Response curves are measured
  from the effect itself, away from the window's thread.
- Presets for one effect, the star, bypass, "Listen to" (sidechain), Learn, and the help text are in
  the window. Turning a dial while a track records automation writes the move into its lane.
- Reading an impulse response, an amp capture or a cabinet moved from the web commands into the
  effects, so both interfaces read the same files the same way.
- Two faults of the web windows found while comparing: Dynamics was too narrow for its numbers, and
  the levers on the Opto Leveler and Tube Preamp pointed away from the side that was on.

## 2026-12-25: Controllers and the assistant bridge in the native interface

- Edit > Controllers works: MIDI fader boxes run the faders, pans, buttons and transport by the same
  rules as on the web (`controller_engine.rs`), with learning, the Mackie layout and feedback. The
  devices are listened to on a thread of their own, which wakes the window only when something was
  sent. It needs the `midir` crate, which was already in the app.
- Settings, MCP and Tools works: the pipe opens only while one of its two switches is on, and its
  calls are answered with this window's session. `assistant_change.rs` is the Rust copy of the web's
  change tools. A track or clip made in the window gets an id that stays, so an assistant can name it.
- **Pan for an assistant was a hundred times too small.** The tool takes -1 to 1 and the session
  keeps -100 to 100, so "full left" set L1. Both interfaces now convert it, reading and writing.
- Turning a dial of an effect while its track records automation writes its lane, now under test.

## 2026-12-25: Other programs' sessions and Edit Lists in the native interface

- File > Open and File > Import > Session read .sesx, .ses, .rpp, .aup3, .aup4, .otio, .xml, .fcpxml
  and .dawproject with the app's own readers. The native window only offered audio files there, and
  took a session of another program for audio. The result is a new session that is not saved yet,
  and the status line says what came across. Several files can be opened at once.
- File > Export > Edit Lists was a picture of the web's dialog with nothing behind it. It now writes
  all five kinds, with baked effects. The writer moved out of the web's command into
  `export/edit_lists.rs`, so both interfaces share it.
- A file that cannot be read stays in the Files panel as an error row with its reason. Link Media
  points the session at where it is now, as one undo step; Try Reading Again, Dismiss Error Messages
  and Cancel Running Operations work. Recordings being finished are never cancelled.

## 2026-12-25: Export, Publish Package and Check Loudness in the native interface

- Export Mixdown, Save Audio As, Save Selection As, Publish Package and Check Loudness were pictures
  of the web's dialogs with a few places that answered. They are real dialogs now: every format with
  its sample type and settings (remembered for each, in the same preference as the web's), what to
  mix, 3D Space layouts, chapters and markers, a loudness target with a scan, the check of the
  finished file, and the replace question. They write with the app's own `mixdown`, so both
  interfaces give the same file. The window keeps answering while they run, and Cancel works.
- A file is written beside its place and renamed when it is done, so a stopped or failed export
  leaves the file it would have replaced as it was.
- Track Stems no longer holds the window, and the Playlist panel has Export Each.
- Results that should not be missed show in the middle of the window, with Show in Explorer.
- Import Files, Import Folder and a drop on the Files panel list the files and leave what is open
  open, as on the web. A zip is unpacked beside itself.
- tests/painted.rs presses every button of every dialog that is still drawn from a picture and fails
  when one has nothing behind it.
- **Two faults of the web found while comparing.** Exporting at another sample rate than the
  session's always ended in "The check found a problem", because the mix told the check its own rate
  and length and not the file's. And FLAC's compression level could not be reached: the export
  dialog said FLAC had no settings.
- The Rust copy of the output format rules knows AIFF and CAF, which only the web's copy did.

## 2026-12-25: Typing in fields, and the clipboard keys, in the native interface

- **Ctrl+C, Ctrl+X and Ctrl+V did nothing in the native window.** The windowing library sends them as
  events of their own and not as keys, so no command ever saw them. They reach the commands now, and
  so does Shift+Delete, which Windows sends as Cut.
- **Letters typed in a panel's search box were also shortcuts:** an M added a marker and Space
  played. While something is typed, the keyboard is that field's.
- Undo, Redo and Delete each had two ways in and could run twice for one press. They have one.
- Every field has a caret that goes where it is pressed, a selection (drag, Shift, double press,
  Ctrl+A), word jumps, the clipboard, undo inside the field, and Tab to the next one. The rules are
  in one place (`typing.rs`), whichever part of the window keeps the text.
- Imported files join the session as one undo step, so they are saved with it, as on the web.
- A file dropped from the system's file browser waits for the first move of the pointer: Windows does
  not say where the pointer is while files are dragged, so a drop landed where the pointer had been.

## 2026-12-25: several open sessions in the Rust interface

- Opening or making another session no longer replaces the one in front. That one is set aside with
  its edits, undo history, selection and view, and keeps a row in the Files panel, as on the web.
- A session that is open already comes to the front instead of loading twice. A new session nobody
  touched is dropped when another opens.
- Only closing asks about unsaved changes. Close All and Exit ask for each open session.
- Every session with unsaved changes has a recovery copy of its own, written when it is set aside and
  removed when it is saved or closed. Before, there was room for one.
- Sessions cannot be changed during a recording, because the takes belong to the one in front.
- Two open sessions that play the same file share its decoded sound.

## 2026-12-25: tabs beside the Editor, and speaker meters, in the Rust interface

- Choosing the Editor or the Mixer brings it in front of a panel docked beside it (3D Space, Video).
  Before, the tab lit up and the other panel stayed on screen. Opening a session or a file does too.
- The Mixer opens from the Waveform editor while a session is open, and leaving it goes back there.
- In a 3D Space session the Levels panel, the Mixer's master and the master's header show a meter for
  every speaker, and the Mixer's strips say 3D in place of the pan.

## 2026-12-25: The Markers and History panels in the Rust interface

- The Markers panel is the web's table: a press picks a marker and goes there, Ctrl and Shift pick
  more, columns are sized by their edges, and the name, description and a chapter's link and picture
  are typed in place. Types and colors are picked from lists. The list of colors is our own; Other
  Color takes a `#` code, because the system's color picker belongs to the web view.
- Descriptions, chapter links, colors and agreed ad lengths are read from and written to the session.
  Before, the Rust interface kept what the file had but could not show or change it.
- With the Waveform editor in front the panel lists the open file's markers.
- The History panel scrolls, keeps the step you are at in view, and has its Undo and Redo buttons. A
  press under the last row used to redo everything; it does nothing now.

## 2026-12-25: Time Info in the Rust interface

- Its times are the web's: drag one sideways, turn the wheel over it, or press it to type. The view
  row shows the part of the timeline in sight; it used to say the whole session. Without a time
  selection it shows the span of the picked clips. The line under it is read from the session; it
  was a picture that always said 48,000 Hz and 0 B.
- Metadata shows the cover art and takes a picture dropped on it, and a comment has two lines.

## 2026-12-25: Save, and settings that were not listened to, in the Rust interface

- Every setting the web page reads was looked up in the Rust interface's code. Eight did nothing there
  and now do: interface size, the Settings menu on the bar, showing the Voice Chain when an effect is
  added, the name of new markers, take lanes, opening only a clip's part, the Amp Model without Music
  Mode, and installing an update at start. Asking before a save and before an MP3 is encoded again
  work too. Copying media into the session folder on import and on save is still to come.
- Save in the Waveform editor writes over the open file as the web does: same kind, rate, channels and
  bit depth, through a file beside it, with the Voice Chain in it. It asks first when clips play the
  file. It used to open Save Audio As for any file the window had not made. A file with more than two
  channels still does, because this window works in stereo.
- The line at the foot shows the session's real format, free disk space and dropouts. The format was a
  fixed "48 kHz, 32-bit".

## 2026-12-25: Session media settings in the Rust interface

- Audio brought into a saved session is copied into the folder beside it when Settings say always or
  the question is answered with Copy, before it is read, so it is one undo step. A save copies in what
  is still outside first. Files of open libraries stay when that is set.
- A session can be saved on a computer with no sound output. It said there was nothing to save.

## 2026-12-25: QuickPass in full in the Rust interface

- The panel has every scan, fix, number and preset of the web one, and shares its saved settings and
  presets. Clips are heard as they play, Voice Chain included. Fixes go through the app's own
  operations, so locked clips and clip links are treated the same in both.
- After an Undo of a fix, the findings go back to how they were before it.

## 2026-12-25: Batch Convert in full in the Rust interface

- The panel has the web one's chains, steps, saved settings, zips, dropped files, naming, tags and
  Output Settings, by the same rules. A file with something in its way says why when it is picked.
- A list longer than the window scrolls with the wheel. Before, its last rows could not be reached.

## 2026-12-25: The Voice Chain panel rebuilt in the Rust interface

- The panel was measured from one picture and did less than the web one. It is now laid out like the
  other panels, takes the room it has, and does what the web one does.
- A preset of one effect joins the chain. It took the place of the whole chain before.
- A chain whose power is off in a session file stays off, and effects keep their numbered slots. The
  window turned the first on and closed the gaps in the second, and saved that.
- With no track picked the panel shows the picked clip's track, or the first one, as the web does.

## 2026-12-25: Drive Manager and Video tab in the Rust interface

- The Drive Manager's list has dates, icons and the keyboard, and its menu shows what cannot be done
  greyed out instead of leaving it out.
- The Video tab keeps the picture's shape in the room there is, with the time on the picture and the
  start as a number to type. Its buttons could be cut off before. Another video in place of the first
  keeps the start, as in the web one.
- With the video picture off in Settings nothing is decoded.

## 2026-12-25: Dialogs with live answers in the Rust interface

- Insert Silence, Generate, Session Properties, Close Dead Space, Add Ad Slot, Normalize, Amplify,
  Stretch, Sync Tracks and Export Markers and Chapters were pictures of the web dialogs with a few
  parts that worked. Each is now a dialog of its own that shows what is true now and says what is
  wrong with an answer while it is typed.
- Normalize shows the change before it is made and can do each side by itself. Insert Silence can
  silence the time selection where it is. Sync Tracks asks which two tracks and shows how good the
  match is before anything moves. It moved the track at once before.
- Audio FX and Sound Types keep what they do not know about the other effects in a chain. They
  dropped the settings made in a plug-in's own window, what an effect had loaded and its slot.
- The mouse wheel over a fader writes into an automation take, as a short touch.
- The welcome pages are read from the web interface's own file, and both keep one note of what was
  seen, so nobody sees them twice.
- Pulling from and updating from the Network Library asks for each bin and each item.
- A small box says what a button is for once the pointer rests on it, with its shortcut, in the
  web page's words. The Rust interface had none, and most of its buttons are only pictures.
- A greyed menu command says why, when it is pointed at or pressed, and what to do first.

## 2026-12-25: A saved file keeps its tags, cover art and broadcast information

- Saving in the Waveform editor writes the sound anew. The title, artist, cover art and a WAV's
  `bext` and `iXML` chunks were left behind, in both interfaces. They are read before the save and
  put into the new file (`export/kept.rs`), as they are between two files of one kind.
- Chapters and markers are not carried this way. They follow the edits and are written as before.
- A file whose tags cannot go over is still saved. The sound is what matters.

## 2026-12-25: Starting and closing in the Rust interface

- Work left behind by a run that did not end well is offered back at the next start. Only the web
  interface did that. The recovered session is a copy that is not saved yet. Save puts it beside
  the session it came from and never over it.
- An autosave that is already there and is not this window's own is never written over.
- The window comes back where it was, with the size it had. Its title names the session.
- Files opened from the file manager go to the window that is open. Two windows know of each other
  by a lock file in the settings folder, and hand files over through a folder there. Nothing goes
  over the network.
- Half a minute after the start the cache is tidied, and its size is compared with the limit every
  ten minutes, by the settings both interfaces share.
- Going to the Music workspace turns the music tools on, and leaving it turns them off.

## 2026-12-25: Which file Save writes, and closing with several edited files

- Save, the Voice Chain and the open file's name go by the file that is shown in the Waveform
  editor. They went by the row picked in the Files panel, so a click on another row before Save
  could have written over the wrong file. That was found before any release had it.
- Closing with more than one edited audio file offers Save All and Don't Save Any in both
  interfaces. The answer covers every item that is left. Closing a place question without an answer
  stops the closing.
- Storing cache recordings as FLAC on save is one shared function
  (`export/cache_flac.rs`, `compress_files`).
- Files dropped from outside, a library or the Drive Manager on the tracks of the Rust interface are
  listed first and land together when all are read, as one undo step and in their order. They snap,
  they go below on the next track with room, and the drag shows where. Before, each was read and
  placed by itself, so the order was chance and a clip could land on audio that was there.

## 2026-12-25: An input that goes away while recording

- An input that is unplugged, or that sends nothing for two seconds, was only written to the log.
  The take stopped growing and nobody was told. Both interfaces now say it at once.
- What was recorded stays. Every three seconds the same input is looked for, and when it is back
  with the same format the take goes on. What was missed is silence, so it stays in step with the
  other tracks. Another input is never taken in its place.
- A track that has had no sound at all five seconds into a take is named. Before, that was said
  only after the take, and only when every input was silent.
- System audio is left out of this: Windows sends nothing while nothing plays.

## 2026-12-25: `.ptx` session import

- Read by the reading half of ptx-session-kit (MIT, clean-room, licence checked, credited), copied to
  `src-tauri/vendor/ptx-format`. It has no network code and forbids `unsafe`. Its two dependencies
  were in the program already. 21,500 damaged copies of its two sessions were read without a crash.
- Comes across: audio tracks, clips, clip groups (taken apart), fades, crossfades, clip gain, volume
  and pan automation, mute, solo, buses, sends, outputs, the master fader, and markers.
- A stereo track kept as one mono file a side becomes two tracks, L and R, panned as it was. Making
  a stereo copy would write files during an import.
- Left out and named in the notice: plug-ins, MIDI and instrument tracks, alternate playlists, group
  faders, loops (a looped clip plays once).
- Both interfaces have it. Dropping a `.fcpxml` or `.dawproject` file opens it now too; only the
  menus did that.

## 2026-12-25: Saving a session in the Rust interface (project lead)

- Until the web view is removed, File > Save in the Rust interface keeps writing
  "<name> (native edit).altaudio" beside the original.
- When the web view is removed, every session opens in the Rust interface, and Save writes over the
  original with a backup, as the web interface does. This is part of the removal, not a later step.

## 2026-12-25: Pre-render Track

- A track carries a switch (`pre_render`), nothing else. Its clips and effects stay as they are, and
  undo has one step for the switch. Nothing is baked into the session.
- With it on, the track is mixed alone in the background, up to the end of its Voice Chain, into a
  32-bit float WAV in the cache ("pre-render"). The fader, pan, mute, sends and volume and pan
  automation come after that and stay live.
- The file has a number made from everything that went into it. Any change to the clips, effects or
  their automation gives another number, so the effects play at once and a new file is made when the
  editing pauses. A wrong or old file can therefore not be heard.
- No file is made while anything plays or records, so it never takes time from the sound. A file that
  is finished during playback is used from the next Play, so nothing jumps.
- Exports always run the effects. The file is a playback aid only.
- Not for tracks whose effects listen to another track, or come after the fader: the button says so.
- Files not used for 14 days are removed. Settings > Cache shows and clears them.

## 2026-12-25: Lines for a whole Voice Chain, and effects after the fader

- Chain Input Gain, Output Gain, Mix and Power can move over time on clips, tracks and buses. They are
  saved as effect lines with a nil slot, so splitting, copying and undo work as for any effect line,
  and an older version of the program keeps them and plays without them.
- Power is on or off: it holds until the next point, and the change glides over a few milliseconds so
  it does not click. A chain that is switched off, or empty, still answers to its lines.
- The effects of a track or bus can come after its fader and pan (`after_fader` on the chain). Sends
  taken before the fader then carry the sound without the effects. Presets and copied chains do not
  move the effects to the other side. `.sesx` import and export keep the setting.

## 2026-12-25: Not offered any more

- VST2 is out of the menus, along with 5.1 tracks and two panel commands that were never planned
  (project lead: remove what cannot be licensed). Greyed entries are for what is coming.

## 2026-12-25: No AI training (project lead)

- The README asks that this project is not used to train AI models. It is a request and not a license
  term: GPLv3 section 7 lets anyone remove an added restriction, and a changed license would no
  longer be the GPL that the parts we build on need.
- The program does not train on anything either: PRIVACY.md says so. The speech models in it only run.

## 2026-12-25: CLAP plug-ins

- Hosted by the same separate program as VST3 (`plughost/src/clap.rs`), behind one type for both kinds
  (`any.rs`). A chain slot holding one has the effect id `clap:<plug-in id>`.
- The bindings are `clap-sys` (MIT or Apache-2.0), from the same author as our VST3 bindings. The
  approved clack library was looked at and not needed: it is not on crates.io, and the C interface is
  small enough to use directly beside the VST3 code.
- Controls are kept as 0 to 1, like VST3's, and turned into the plug-in's own range on the way in.
- CLAP names which thread each call belongs to. A lock holds the audio side still while the main
  thread restarts the plug-in or takes its control moves, and the test plug-in checks this.
- Windows have the same limits as VST3's: on Windows only for now.
- Not in yet: a plug-in's preset lists, per-note modulation, side-chain inputs.

## 2026-12-26: a new picture size while playing no longer sends the decoder back (issue 493)

The Frame Decoder stopped about once a second. While a video plays, the panel asks for smaller or larger pictures to suit the machine (`PictureScale`), and the decoder threw its ready pictures away at each new size, then went back to the key frame for the next one. That was slow, which made the panel change the size again. A picture that is ready is now given at the size it has; only the picture on screen, asked for larger once playing has stopped, is decoded again. A test plays through size changes and counts the seeks: 7 before, 1 now. An earlier fix (2026-12-23) dealt with requests out of order, which is another cause. Not confirmed on the tester's machine yet.

## 2026-12-26: jumps in the sound of an MKV land where they should (issue 493)

After a jump, the sound of a video in an MKV began up to 5 seconds away from the time asked for, with either player; MP4 was exact. `symphonia-format-mkv` 0.6.1 took the time of a cue for the time of the cluster it is in, and jumped past the other tracks' blocks. A patched copy is in `src-tauri/vendor/symphonia-format-mkv`. `AudioReader::seek` also stopped trusting a file's index: it starts a little earlier, goes further back when it lands too late, and lines the sound up by the time each packet carries. A reader that has read to the end of an MP4 or MKV, which could not seek any more, opens the file again. `tests/mkv_seek.rs` finds the sound itself after each jump.

## 2026-12-26: the Rust interface is compared with the web one in the real program

- The project lead: the Rust interface has to look and work the same as the web one before anything new goes in, and the web view is removed only after that. Earlier comparisons used a made-up session with no document behind it, so the start of the program, recording and the transport were never compared.
- Now the real program runs twice on the same computer, once in each interface, gets the same clicks and keys, and the pictures are laid side by side. What was found and made the same: how the program starts, recording and its controls, the transport, track headers, names and numbers typed in place, dialogs, splitting and moving clips, undo keeping the selection, menus by keyboard and by letter, the search in the Effects menu, where an effect from the menu goes, zoom and step keys (each did its work twice), and how text is drawn.
- Two faults did not come from a missing part. A press was taken at the place the pointer had reached when a frame was drawn, not where the button went down, so a quick drag began in the wrong spot. And a double press was handled before its own second press.
- The status line shows messages for six seconds. The name of a command that was run is no message.
- The menus' rows are recorded from the web page (`native-ui/reference/menu-dump.cjs`). They were recorded again; one row had been missing.

## 2026-12-26: the drawn Voice Chain keeps its scale at the end of a file

In the Waveform editor the result of a Voice Chain is drawn over the waveform. When the part asked for reached past the end of the file, the core squeezed what there was over all the columns, so the drawing did not line up with the waveform. It now gives fewer columns, each as wide as was asked for.

## 2026-12-26: the playback log says what computer it is

The log under Settings > Video starts with the system, processor, memory and graphics card with its driver. It is still a file on the person's own computer, made only while they have the log switched on. It holds no name and no path of the person's.

## 2026-12-26: dialogs and panels of the Rust interface, compared one by one

- About thirty dialogs and most side panels were opened in both interfaces and laid side by side. Widths, words, order of buttons, small print, boxes around choices and what is drawn dim now follow the web page. One-question dialogs (Clip Gain, Amplify, Stretch, Close Dead Space, Add Ad Slot, the name questions) share one look.
- Convert Sample Type and Batch Convert ask with the same Sample Settings dialog, as in the web view. The converted copy is always a WAV, also as there; the Rust one kept the file's own type before.
- Every saved choice the web view keeps was checked against the Rust interface. Loudness Match, Normalize and the widths of the Files columns were not kept, and Generate began in mono; all follow the web view now, in the same places, so a change in one shows in the other.
- A panel opened from the Window menu becomes the lit one. Long file names in the Files panel no longer run into the Status column.

## 2026-12-26: Settings and drags of the Rust interface, compared

- Every Settings page was laid beside the web one. Appearance showed the colours as cut-off text and its Theme buttons did nothing; it is now drawn by the Rust interface itself, with a chart to pick from. What a switch turns off is dim and cannot be pressed.
- A fade drawn by its handle takes the shape set under New fades start as (it was a straight line), ends where the pointer is, and stops at the other fade. Automatic crossfades take that shape too.
- A dragged marker moves from where it was, not to the pointer.
- On a system without a Documents folder the working files go where the web interface puts them.

## 2026-12-26: the Rust interface follows the video settings, and edits leave the selection as the web view does

- The Rust interface did not follow the built-in decoder, picture sharpness and playback log choices under Settings > Video, and had no switch for a hardware decoder. It has them all now, and another decoder chosen opens the video again. Automatic sharpness makes smaller pictures while the computer cannot keep up and full ones again when it can, with the web view's own numbers.
- In the Waveform editor every edit dropped the selection. Now a paste selects what was pasted, a crop selects all, a cut or delete leaves the playhead where the part was, and everything else keeps the selection.
- The six workspaces compared side by side have the same panels in the same places.

## 2026-12-26: the Rust interface's Light theme, icons and new tracks

Compared with the web view side by side again. Clips, track colors and the spectrum keep their own colors in the Light theme, as in the web view, instead of being run through the theme's color change (`skin::as_drawn`). Icons are turned into pixels by how much of each pixel they cover, which is what the browser does, and are kept once made; the lines drawn before lost their gaps at small sizes. A row that was just picked scrolls into view, so a new track under the others is seen. A session that has a file goes by the file's name after an edit, too; one without a file goes by the name in its properties. The Metronome and MIDI headers and the Voice Chain panel have the web view's layout. Checked on Linux only.

The same day, QuickPass, Batch Convert, Review, Takes, Spectrum Controls, automation lanes and the piano roll were compared as well. Spectrum Controls was rebuilt in the web panel's groups. It shares the row under the timeline with Levels, where a side panel takes 270 pixels elsewhere. Left different on purpose: the piano roll is larger and has a bar ruler, Batch Convert's steps are stacked, and the number of picked clips is not written over the tool strip (Time Info says it).

## 2026-12-27: Rust interface, differences seen in 0.75.24

- Compared again with a filled library, narrow windows and a saved workspace, which the earlier side by side pictures did not cover.
- Workspaces saved in the web view are read into the Rust interface once each (`native.workspaces-read`), so one deleted there does not come back. The one in use in the web view is opened the first time. The files of the web view are not changed.
- The workspace picker in the menu bar opens.
- The Effects view of the track headers is drawn from the same parts as the web view's: the chain's power, the number of effects, and sixteen numbered slots that scroll. It lives in `head_fx.rs`.
- The transport bar wraps into two or three rows in a narrow window, so no button is left out.
- With nothing open, a press over the empty editor does nothing.
- Effect menus have a search box and work from the keyboard.

## 2026-12-27: Rust interface held to the web view by tests

- Every menu row (name, shortcut, tick, greyed or not) is compared with the web view in eight states, every right-click menu with its submenus in twenty, and every built-in workspace panel by panel. The web side is read out by the tools in `native-ui/reference` and kept in `native-ui/tests/data`. Differences that are on purpose are listed in the tests with the reason.
- What is greyed is decided in one place, `menu_state.rs`, by the web view's own rules.
- Edit > Delete, Select All and Deselect All work on the panel pressed last (Files, Libraries, Batch Convert or the editor), as in the web view.
- Whatever a right press opens is drawn as a right-click menu, never as the list of a picker.
- Settings > Audio Devices and Channel Routing are real pages now. The driver, ASIO details, rate and control panel, and Mono were only a picture before.
- An open file takes Retake, Cut This, Great Bit, Subclip, CD Track and Cart Timer markers.
- Groups of panels that no workspace gives a height share theirs evenly at any window size.
- Kept different: Loop Playback also works in the Multitrack editor, Analysis and Check Loudness work on an open file without a session, and MIDI and tempo rows stay hidden in right-click menus until Music Mode is on.

## 2026-12-27: Project lead's list on the Rust interface

- Zoomed in past its peaks, a waveform is drawn from the file's own samples (`exact.rs`), by the web view's limits: up to the finest peak block in the Waveform editor, 8 frames a pixel in the lanes. Peaks wider than a pixel are blended, not stepped.
- One module draws and moves every scroll bar (`scroll_bars.rs`): Files, each described panel and its lists, the Mixer, Settings pages and dialogs. The Files list scrolls by the pixel, with the open sessions in it.
- Tabs for open sessions are a setting, off by default, in both interfaces (`sessionTabs`, Settings > Multitrack). The Files panel switches between sessions.
- Loudness Match works in its panel in both interfaces. Dialog and panel are one tool: in the web view one state with a flag (`match-view.svelte.ts`), in the Rust interface the panel's match stands in for the dialog's while it works. In the Rust panel, rows measured before the clips changed are not applied.
- Pick lists in Rust panels are filled with the darkest surface, as the web view's look on Windows, so they stand out from the panel. Dialogs keep the web view's color.
- Track headers were measured again from the web page's own boxes (`getBoundingClientRect`), not from scaled pictures, and moved by up to three pixels.
- Video in the Rust interface: while playing, the decoder works up to six pictures ahead and each is shown when its time comes; more than two pictures behind, it skips to the sound. It was asked for one picture at a time at the playhead before, so each came at least one decode late. The idea of a line of pictures timed by the sound is common to players; the code is our own. Not confirmed on issue 493 until its reporter says so.

## 2026-12-27: Two more sources, long audio in memory, and the rest of the panels

- Sources approved by the project lead: lumina-video (MIT or Apache-2.0) and Clint (MIT). Both may be adapted with credit, one feature at a time. Nothing has been taken yet. RustVideo and ReactPlayer-Rust are off limits because of their licences.
- **Long audio stays in memory when the computer has room (`ram.rs`).** The Rust interface decoded every file over two minutes into a temporary file, about 1.4 GB for an hour of stereo. It is now kept in pieces of two minutes: in memory up to a quarter of what is installed (0.75.28: an eighth, and 2 GB at most), with a fifth (2 GB at least) always left free, and in a temporary file only past that. Checked piece by piece, so one long file can be part in memory and part on the drive. Reason: less wear and waiting, and the project lead asked for no massive cache files. On macOS the memory is not asked for yet, so it works as before there.
- Temporary folders left by a crash are deleted at the next start. A lock file held open says a folder is in use; folders of older versions, which have no lock, go after a week.
- Nothing is written to the drive for waveforms, the spectrum or video pictures, and that stays so. The next step for video is to hand the decoder's own picture format to the graphics card and convert there.
- Removing a file that clips use asks first, as in the web view: with its clips (one undo step), or not at all.
- Panel tabs move along so that the one in front shows whole. The list at the end has the ones that are hidden.
- Kept different from the web view on purpose: Markers' search goes under the buttons when there is no room beside them (the web view cuts it off), and markers are listed by time at once instead of after the next edit. The count of selected clips is in the line over the overview, because in the web view it pushes the tool buttons away.
- `zbus` 5 got a security advisory on 2026-12-26 (RUSTSEC-2026-0724, Linux only), fixed only in 6.9. The two Tauri plug-ins that use it have no release with the fix, so patched copies are in `src-tauri/vendor` until they do. The advisory was not put on the ignore list, because a fix exists.

## 2026-12-27: Video pictures drawn by the graphics card (Rust interface)

- The decoder's own planes (light, and color at half size) go to the graphics card, which colors, turns and shrinks them (`video_gpu.rs`). The processor did this before, one pixel at a time, at the video's full size. A 1080p picture is 3 MB this way, 8 MB in colors.
- Off by default: Video panel > Draw pictures with the graphics card. The project lead decided (2026-12-27) that it becomes the default once he has seen it work on his computer. The plain way stays for computers without a graphics card, for pictures larger than the card takes, and for files whose decoder cannot give planes. A picture that fails that way is asked for again the plain way.
- Works with both decoders: the built-in one, and Windows' own, which is asked for NV12.
- Picture sharpness does not apply to it: the picture is made as large as it is shown, which costs the card nothing worth measuring.
- Checked on Linux with a graphics card made of software: a 1080p test video played at a steady rate where the plain way fell to one or two pictures a second on two processor cores. This says nothing yet about a real card, or about issue 493.
- The code is our own. lumina-video was not used for it.
- A still picture shown larger is made again at that size. It was only stretched before.
- **Decoding on the graphics card (Windows, 0.75.28).** With both ticks in the Video panel on (hardware decoding, and drawing with the graphics card), Windows' decoder gets a Direct3D 11 device and decodes on the card. Before, "Try hardware decoding" only allowed hardware transforms without giving a device, and Windows' own decoders do not use the card without one, so it likely changed little. The older way is left as it was for the web view.
- The ways to open a video are a ladder: the card decodes and draws, the card draws, the processor does it all. The next one is taken when one does not open or fails on a picture, at the same place in the video. The Video panel says what the card does.
- The picture still goes from the card to memory and back once. Leaving it on the card (sharing it between Direct3D 11 and the window's Direct3D 12) is the next step, after the project lead has tried this one.

## 2026-12-27: Memory, processor and drive use (project lead: lean, unlike the big products)

Measured on Linux in the real program, memory as the system counts it for the program and all it starts.

- **A long WAV is played from the file itself** (`audio::direct`): 16, 24 or 32 bit, any channel count, when its rate is the output's. No copy in memory or on the drive. An hour of stereo took 1599 MB in 0.75.27 and takes about 270 now, of which 190 is the program with nothing open. Files on another computer are still copied, so a slow network is not heard. When a file that is playing is written over and the system will not allow it, the program first takes a copy for itself (`let_go`).
- **What has to be decoded** (MP3, M4A, FLAC, a WAV at another rate) stays in memory up to an eighth of what is installed and 2 GB at most. A stretch that is the same left and right, as most speech is, is kept once. An hour of mono MP3: 1292 MB and a 368 MB file before, 974 MB and no file now.
- **A closed file's audio goes.** The Rust interface never let go of the sound, spectrum and measurements of files closed in the Waveform editor, so memory grew with every file opened in a sitting (an hour of MP3: 980 MB before and after closing it, now 980 and then about 220). The sound device hands its copy back on Stop. On Linux the C library is told to return large pieces to the system at once. What the session, the clipboards and the undo steps play stays.
- **Undo steps hold what they changed** (`kept.rs`). Each held the whole session twice, and one made by a session operation held the session file as well. Clips are now shared between steps, and the session file under a step is packed on a thread of its own once four newer steps exist. A simple edit in a session of 3000 clips took 2.5 MB and takes 50 kB; 300 mixed edits with 100 ripple deletes take under 100 MB. A history takes 256 MB at most (never fewer than 100 steps), and 10 GB of the drive for audio that effects made (never fewer than 5). The oldest steps go first.
- **Temporary files left by a crash** go at the next start: folders of older versions after a day (was a week), and now also the work files of the music remover and the analysis windows.
- **While playing the window is drawn about 60 to 80 times a second**, not as often as the screen can (144, 240), and five times a second when it cannot be seen.
- The helper thread of a long file slows down when nothing plays, and lets its ten seconds of sound go after a minute.
- Playing an hour-long file with its spectrum: the program takes 21% of one core (12% was written here first, measured beside a build) and the sound thread 0.4%. The drawing itself is the graphics card's work (measured here without one, so that part is not a number for a real computer).
- No leak seen: memory was level after 144 zooms and after 36 deletes with undo.
- Checked and left: the cache is tidied at start and close, waveform drawings are only in memory (256 MB at most), logs start fresh or stop at 1 MB, automatic settings copies keep the newest 10.

## 2026-12-27: Compressed files in pieces, jumps to the sample, the graphics card first (0.75.29)

- **A jump into an MP3 or OGG landed 23 to 25 ms off.** The reader counted what the encoder puts before the sound (its delay) as time after a jump, but not when it played from the start. OGG had a second cause: its first packet after a jump gives no sound, and was counted. Both interfaces read through this code. Every format now gives the same samples after a jump as when played up to it (`native-ui/tests/pieces.rs`). A damaged packet is now silent for its own length, so what follows stays in its place; it used to move everything after it earlier.
- **Long MP3, FLAC, OGG and Opus files, and WAVs at another rate, are decoded a second at a time** as they are asked for (`native-ui/src/pieces.rs`), and so are never whole in memory or on the drive. An hour of MP3: 932 MB before, 286 MB now. It is only done for a file whose sound does not depend on where decoding began: the packets have to follow each other without a gap, and four places are decoded in two ways and compared when the file opens. Any other file is decoded whole, as before. M4A files from encoders that store noise as "make noise here" (ffmpeg's does) are among those. Three decoders to a file, so a picture being made does not keep the sound waiting.
- **The cost:** the spectrum of a whole hour has to decode as it goes. A thousand places in a 15 minute file took 2 seconds at 48 kHz and 9 at 44.1 kHz, on two slow cores.
- **The cache has a limit of 5 GB by default** (project lead). Settings saved before hold a 0 that nobody picked, so a 0 without the new mark `cacheLimitChosen` becomes 5 GB too. "No limit" can be picked again and stays.
- **Video is decoded and drawn by the graphics card by default in the Rust interface** (project lead: use the card instead of the processor where able). Each step falls back by itself. New with it: if the program ends while a card is being used for the first time, the next start uses the processor and says so. Not tried on a real card yet. The rest of the window was already drawn by the card, and the strongest one is picked.
- **Where the time goes while playing:** of the 21% of a core, 70% was waiting for this machine's made-up graphics card, 9% the program's own drawing. There is no other work in it to move to the card.
- **Open:** the reader does not leave out the encoder's delay of M4A files (21 to 48 ms at the start), as it does for MP3. Changing it moves the clips of sessions that use such files, so it needs a decision.

## 2026-12-27: The last known differences of the Rust interface

- **Files dragged in from another program** show where they will land: a dashed edge on the Files panel, the tracks, Libraries or Batch Convert, and on the tracks a box as long as the audio. The window library does not say where the pointer is during such a drag. On Windows the system is asked; on Linux and macOS both main places show.
- **Every color is picked from the same chart**, with a box to type one in: clips, tracks, buses, markers, libraries, the Phase Wheel, the spectrum and Appearance. Markers and the spectrum had only the box.
- **A workspace saved again in the web view is read again.** One changed or deleted in the Rust interface stays as it is until then.
- **Tab, Shift+Tab, Enter, Space and the arrows** reach and press everything (`reach.rs`). The browser gave the web view this; the Rust interface had it only for menus and between text fields. Space plays, as before, until Tab has moved to a control. A press with the mouse takes over again. No new shortcut: these are the keys the web view already answers to.
- **Screen readers.** The same list goes to the system's accessibility interface (`read_out.rs`, through AccessKit, which the drawing library supports; MIT or Apache-2.0, no network). Windows and macOS only: the Linux part uses a version of zbus with a security advisory, so a copy without it is in `src-tauri/vendor/accesskit_winit` until they move on. It costs nothing until a reader is running. A test fails when anything on screen has no name. Not tried with a real reader yet. Effect windows and clips on the timeline are not in it.
- **Screen scaling** at 125 and 150 percent looks right. At 200 percent on a small screen the smallest window was larger than the screen; it now shrinks to fit.

## 2026-12-27: What 1.0 is, and AAC starts, AAF import, side-chain inputs (0.75.31)

- **1.0 is full Rust** (project lead): no web view in it, everything the web view has, and everything on the pre-1.0 list. Reported issues come first, 1:1 parity second.
- **M4A, MP4 and MOV files start with their sound.** An AAC encoder puts 21 to 48 ms of silence in front, and the file says so (its edit list, or an `iTunSMPB` comment). The reader now leaves it out, as it did for MP3. More than half a second is not a delay but a cut, and stays.
- **Older sessions sound the same.** New sessions carry a mark (`sound_starts`). One without it is counted anew when opened (`session/late_starts.rs`): each clip's place in the file moves back by the delay, and a clip that began inside the delay now begins with the sound, at the same moment. Fades, volume points, effect lanes and frequency boxes keep their moment. Then the program asks once whether to move those clips earlier, to where they belong (project lead: fix new sessions, offer it on old ones). It is one undo step. "Leave" is remembered with the session. A file that is not there waits for the next time.
- A looped clip whose region began in the delay loops that much sooner each time, since the silence was part of every round. Reversed copies and pre-rendered tracks made from such files are made again.
- An older version that opens a session saved by this one plays such clips late by the delay.
- **AAF import** (`aaf_import.rs`), in Open, Import Session and by dropping the file. Written from the public specifications, with the `cfb` crate for the storage, which was already in the program. The craft-libs reader was not used: it refuses the project lead's real file, because the file gives lengths in pictures and not in samples. Ours does not use those lengths at all: the audio file says how long it is. Tracks, clips, gain (still and moving), fades, crossfades and markers come across; sound kept inside is written next to the file, never over one that is there. Sound kept inside as MXF, video, speed changes and other effects are named as left out. Tested on one real file (without its audio) and made-up parts; other programs' files are still to be tried.
- **Side-chain inputs of plug-ins.** A VST3 or CLAP plug-in with a second input now has the same "Listen to" list as Dynamics and Breath Gate, on tracks and buses. The key goes to the plug-in's process with each block; with nothing picked it hears silence there, as before. Whether a plug-in has the input is read by the scan; one from an older list shows the choice until it is scanned again.

## 2026-12-28: Hearing yourself through plug-ins, live pads and the MIDI keyboard

- **Monitoring runs on a thread of its own.** A slow or hung effect can never hold up the recording. The plug-ins heard are second copies, so playback and monitoring never share one. A plug-in that looks ahead more than 12 ms is left out, with a note: that delay would be heard. The recording and the mix are not affected. Controls moved while recording are heard at once.
- **Soundboard pads play live.** Pressed while the session plays or records, a pad is heard at once, over everything else, from a player of its own. Placing a clip in the middle of playback would restart the sound, so the clips are placed after the stop, where they were heard, on a track called Soundboard (with more tracks when sounds overlap). One undo step. With the session stopped, a pad places its clip at the playhead as before. The nine pads can be given to a controller's buttons.
- **MIDI keyboard.** MIDI tracks have an R button. While armed, the track's instrument is heard live through its Voice Chain, from a second copy. Record keeps the notes. The place of each key comes from the moment it was pressed against the playhead, evened out over the take, not from when the window looked. The sustain pedal lengthens notes. Notes that all lie in one clip join it; otherwise they get a clip of whole bars. A punch-in keeps the notes in its range and adds them: it does not remove what is there. Keys and pads that the controller's list uses are not recorded.
- **One connection for each MIDI input.** Some systems let an input be opened only once, so a keyboard that is also a controller is opened once for both.
- **Order.** Find Music, other languages and plug-in windows on Linux and macOS come after the full Rust interface (project lead, 2026-12-28).
- **An edit no longer moves the playhead back (web interface).** An edit made within a third of a second of a view change came back from the core with the old view. The waiting view is now sent first.
- **Soundboard keys in the Rust interface.** A key or a controller button given to a pad found no menu row, because the row also says what the pad holds. It finds it now, and the menu names the sound in each pad.
- **H.265, VP9 and AV1 in the built-in decoder.** From the same library and revision as the H.264 one (`craft-video`). More than 8 bits and more color detail are brought down to what the screen drawing takes, and HDR gets a plain brightness curve. When the system has no decoder for a video, the built-in one takes over by itself, so an H.265 video opens on a PC without Microsoft's extension. H.265 has patent pools; the project lead asked for it knowing that.
- **A video filmed sideways stands up in the built-in decoder too.** It reads the turn from the MP4 or MOV file.
- **The sound of some H.265 videos would not open.** The file reader refuses a whole file when its H.265 settings are longer than a kilobyte, and a common encoder writes a long note there. The settings are now read by our own code and kept from the file reader (`codecs/mp4_boxes.rs`).

## 2026-12-28: Libraries panel and menus, from the project lead's test of 0.75.31

Both interfaces. He finds the Rust interface matches the web view and fixes some of its problems.

- **Menus have slightly round corners** (6 px), the menu bar's and the right-click ones.
- **The library's picture opens a menu**: Choose Picture, Use Selected Picture, Remove Picture and Show Color. It opened only the color before. A PNG or JPEG dropped on it takes its place, copied into the library and set as one undo step; so does a picture dragged up from the list.
- **The list and tiles button seemed to do nothing** when every bin was shut, because it changes what is inside the bins. It now opens the bins that have something in them when none is open.
- **The Libraries search box lines up with the picture above it.** A search box too narrow for its hint says Search instead of a cut-off sentence.

## 2026-12-28: A release waits for every platform, and what 1.0 still takes

- **No draft without Linux and both Macs.** Version 0.75.32 went out without the Intel Mac files, because GitHub had no Mac machine free and cancels a job after a wait. The release workflow now makes the draft only when Windows, Linux and both Mac builds are there, and stops if one expected file is missing. Each Mac build has a second and a third try, on other kinds of Mac machine (`.github/workflows/mac-build.yml`). If all fail, Re-run failed jobs picks up where it stopped.
- **Pre-1.0 now has Ogg, Opus, AAF and DAWproject export** (project lead).
- **The assistant connection is on hold** (project lead). What is built stays, off by default. More tools come after the other features, once there is a map of the jobs worth automating.
- **The web view goes once the project lead, the reporter of issue 493 and others have checked the Rust interface.** He starts with real episodes.
- **No paid signing.** 1.0 does not wait for a certificate. The free ways are listed in `docs/roadmap-1.0.md`.

## 2026-12-28: Ogg, Opus, AAF and DAWproject export

- **Ogg Vorbis and Opus** in every place that has the format list: Export, Batch Convert and Save Audio As, in both interfaces. The encoders are pure Rust with a BSD licence (`vorbis-enc`, `opus-pure`), each checked by its author against the reference encoder. Opus is always 48 kHz: the format works at that rate inside. Tags, chapters and cover art go in and come out again with the sound untouched.
- **The Opus decoder is the same library now.** The old one kept 8 bits for a value that needs 16, so some Opus files came out slightly wrong, and our wrapper did not cut off the 6.5 ms the encoder puts in front or the padding at the end. A session made with an Opus file plays it 6.5 ms earlier than before, which is where it belongs.
- **AAF and DAWproject** are two more kinds in File > Export > Edit Lists. The AAF file is written by `craft-aaf`, from the same library and revision we already have; reading AAF stays our own code. DAWproject is our own writer, from the published description.
- **What the formats cannot say is rendered.** Clips that are stretched, reversed, looped, inverted or have volume or pan drawn on them are written to new audio files, so they sound the same in the other program. Voice Chains are baked in only when the box is ticked. In DAWproject a clip's gain is rendered too: the format has no place for it that programs agree on.
- **Overlapping clips get a track of their own,** and in AAF a stereo clip goes on a left and a right track, because most readers hold one clip and one channel at a time.
- **All audio of an AAF is at the session's rate.** Programs differ on whether a place in a file is counted in the file's samples or the track's. With one rate both are the same number.
- Both files open again in our own importers with every clip in its place (tests). Neither has been tried in another program.

## 2026-12-28: Remove Music on a clip, and fetching Network Library files

- **Remove Music is in a clip's right-click menu**, where the editing steps say it belongs. It opens the same window.
- **Download Network Library Files** is in the menu of the Libraries list. A sync program can list a file without having it. Reading such a file is what makes the program fetch it, so that is all this does; the editor still opens no connection. Only Windows says which files are waiting. It says how many came and names the first that did not.

## 2026-12-28: What the web interface did at the start and the Rust one did not

Compared line by line, for the day the web view goes. The Rust interface missed four things:

- **Reversed clips played and exported forwards,** from the wrong place. The engine plays a reversed copy of the file, and the Rust interface never said where those copies go, so it fell back to the file itself. A test now listens to the mixdown.
- **Settings were not backed up at launch,** nor before a new version first used them.
- **Half-written exports** of a run that died stayed on the drive.
- **Settings of very old versions** were not moved to their present folder. That is now done before either interface starts.

What still ties the Rust interface to the web shell is listed at the top of `docs/swap-removal.md`.

## 2026-12-28: The program without the web view, its updater and its installers

Project lead: "Fix These: Web view replacements: started, not finished", with SignPath and the Microsoft Store for Windows, and the Mac app left unsigned.

- **A second, thin program (`app/`)** is the Rust interface, the plug-in host and the updater, with nothing of the web shell in it. Releases keep both interfaces until the project lead says otherwise. Building it now, and trying its installers on every system, means the changeover is a change of folder and not a leap.
- **The updater is ours and a crate of its own** (`src-tauri/updater`). It is the only code allowed online. The privacy check reads its source: one address, one fetch, nothing sent, and the signature check in place. It keeps the address, the key and the file names of today's updater, so old and new versions can follow each other. One thing is stricter: the number an update was signed for has to match the number announced, so an old release cannot be passed off as a new one.
- **The normal view keeps the web shell's updater.** It is proven, and an updater that fails strands people. The Rust interface goes first.
- **The encryption library is the one we already had** (`ring`). The newer choice brings a C build with it.
- **The web shell's packager is still used, as a tool.** It works on a finished program, and only the same packager makes an installer that takes the place of the old one in the same folder with one uninstall entry. The program does not contain it.
- **Files from Finder** come as an event. `src-tauri/os-open` listens from the moment the system lets it, before the first event is handed out.
- **Signing is in two rounds,** the programs and then the installers, with the update signature last. It does nothing until the settings are filled in. The Store package is made from the same signed files, and a file in it turns the updater off.
- **A Store copy keeps its settings apart.** Windows does that on its own. Asking to be let out of it needs a special permission from Microsoft, which would make the review harder for little gain.
- **Found on the way:** the Rust interface read HE-AAC files at half their rate and could not write AAC on Linux and Mac, because two build choices did not reach it. The MSI and the Linux and Mac builds did not have the Rust interface at all, so the switch was missing there. All fixed.
- **The packages for Linux bring `libxkbcommon-x11`.** The Rust window loads it as it opens, and not every system has it; the check on GitHub's bare machine found that. When a window cannot open at all, the program with both interfaces now starts the normal view, and the one without says why.

## 2026-12-28: Matching looks, from the project lead's screenshots

- **Measured, not judged by eye.** Both views were compared pixel by pixel. The colors were already the same; the difference was in weight, places and a few boxes.
- **Dark text boxes everywhere in the panels** (project lead: "I like the darker text box").
- **Text weight on Windows.** The web view there draws light letters on dark about a tenth heavier than on Linux, where the Rust text was matched. `theme::text_weight` makes up for it, in the dark themes on Windows only.
- **The browser's raw controls are not copied.** The grey buttons, beveled boxes and arrowed scroll bars in the web view are the browser's defaults, not a design. The Rust interface keeps its own. The web view's sliders now take the program's blue, so the two agree.
- **Five palettes left the Spectrum Controls panel** in the Rust interface. They are in Spectrogram Colors, as in the web view.

## 2026-12-29: Find Music, and plug-ins on Linux and Mac

- **Find Music is a measure, not a model.** It counts tones that hold still from one moment to the next, and a beat that repeats. Hum that never stops is left out. The three settings were set against real recordings: themes and beds were found whole, solo voices gave nothing, and a 20 minute interview gave about eleven short false marks at Normal. So it lists what it found and changes nothing until a button is pressed.
- **It is in the Rust interface only.** The normal view shows the menu row greyed, with the reason. Building it twice for a view that is leaving would be wasted.
- **Plug-in windows on Linux** follow the XEmbed convention. Plug-ins there have no message loop of their own, so the host gives them timers and file events: `IRunLoop` for VST3, and the timer and file support extensions for CLAP.
- **Mac plug-ins did not load at all.** The host refused them outright. A Mac plug-in is a bundle whose Info.plist names the program in it, and a VST3 one is told which bundle it is in through `bundleEntry`. Both are done now. The window is made with the Objective-C runtime directly, in the host process, which stays out of the Dock.
- **Not settled:** a Mac program with the hardened runtime may refuse a library signed by somebody else unless it is signed with an entitlement that allows it. GitHub's Macs load the test plug-in without it, but they check less than a person's Mac does.
- **craft-libs moved to 00becd3.** The video decoder gave the same pictures bit for bit in three test files, at the same speed.

## 2026-12-29: The way in for other languages

- **The English words are the key**, looked up where text is drawn and measured (`native-ui/src/lang.rs`). The other way, a code name for each phrase, would have meant changing about 3,600 places at once, in a program people are editing shows with.
- **English costs one look at a flag.** With no language chosen nothing else happens.
- **No language is included.** Which come first is the project lead's choice, and a machine-made list has to be read by somebody who speaks the language before it is offered.

## 2026-12-29: A saved session's folder is where it was saved, not where it was made

- **The fault.** The Rust interface makes a new session in a temporary folder and keeps that path as the session's source after Save gives it a place. Takes, Reduce Bleed, the export folder and Session Properties asked the source for the folder, so takes recorded after the first save went to the temporary folder.
- **The fix.** Everything that wants the session's folder asks `session_folder` (or `session_file`), which knows where it was saved. Until it is saved, takes go to the cache, as in the web view, and Reduce Bleed asks for a save first.
- **The rescue.** A save copies any audio in an `aae-new-` temporary folder into the session's media folder and names the copy. The file it came from is left alone.

## 2026-12-29: Prepared for 0.76.0: the Rust interface by default, and Save writes the session

Held on its own branch until the project lead has approved the Rust interface. Fixes go out as 0.75.x and are merged in here.

- **On unless turned off.** Somebody who turned it off in an earlier version keeps that choice. `--ui=web` and the button in the status bar lead back, and the normal view starts when the window cannot open.
- **Save writes the opened file.** The window tells tracks and clips apart by what the opened file held, so once that file is written over, later saves start from a copy of it kept in the temporary folder.
- **The original is safe first.** The first save over a file always leaves a copy in Backups, also when Settings keeps none. So does one over a file that something else changed, which is told from the text this window read or wrote last. When that copy cannot be made, nothing is written.
- **The new file is read back** and compared before it takes the old one's place, and a session the app's own check finds new faults in is refused with the reason.
- **The web view's code stays in the program** until the project lead, the testers and the reporters say it can go. That change is of the folder releases are built from (`app/`).

## 2026-12-29: Open With on Linux

The Linux package's menu entry named no file types and did not hand the file over, so a file manager could not open a session with the program. The entry is now ours (`packaging/linux`), with the audio types and one for sessions. The deb and the AppImage carry the same entry; an AppImage only shows in Open With when something on the system installs its entry.

## 2026-12-29: Sessions open at once in the Rust interface

- **The fault.** Opening a session decoded every file in full, one after another, before the session showed. Three minutes for an episode on a USB drive, with nothing on the screen (project lead, first full episode in the Rust interface).
- **Stand-ins.** Each file starts as a flat line as long as the session says it is (`WaveData::stand_in`), and what is read takes its place wherever it is used, found by its pointer. That way nothing that counts on a clip having a file had to change. Three waveforms are read at a time, since more only makes a hard disk jump about. The sound the Waveform editor needs comes last, one file at a time; the session itself plays from the files.
- **Missing files** are named in a question once the session shows. Linking one looks for the others in the same folder.

## 2026-12-29: Pointers drawn by the system

The Razor and the clip edges have pictures of our own as pointers, the same ones as the normal view. Drawing them in the window would leave them behind the hand when the window is busy, so the system draws them. Only the event loop can make such pointers, so the Rust interface now runs its own loop around eframe's (`native-ui/src/own_loop.rs`). eframe's reason for not opening a window is caught from its log, so the way back to the normal view still says why.

## 2026-12-29: One click takes the track, two take the gap

A click on empty space between clips used to pick the gap, which got in the way of only picking the track (project lead). Now a double-click picks the gap, in both interfaces.

## 2026-12-29: The scroll bars are as in the browser after all

The entry of 2026-12-28 kept the Rust interface's own thin scroll bars. The project lead asked for the ones he sees in the normal view on Windows, with their arrows. They were measured from his screenshot, and what scrolls gives them a lane of their own. The grey buttons of the start screen are still not copied.

## 2026-12-29: Spanish as a beta, and a switch for plug-ins

- **Spanish first** (project lead). It was made by machine and is marked beta until a speaker has read it. Short names on buttons and rows were chosen to fit.
- **Use VST3 and CLAP plug-ins** (Settings > Effects) stops every plug-in from being started or scanned, on every system. Sessions keep the ones they have.
- **On a Mac only the plug-in host may load other makers' code.** `com.apple.security.cs.disable-library-validation` goes on a small program of its own in the app, not on the editor, which uses the microphone. The packaged app is checked for that in every build.

## 2026-12-29: 0.76.0 held for two things, and how Spanish is checked

- The project lead held 0.76.0 for Remove from Recent Files in the Rust interface and for the lines still in English in the Spanish one. Both are done.
- There were many more English lines than thought. The script that lists the phrases lost its place at the first quotation mark written as a character, skipped any sentence with `>` or `;` in it, and never looked at the program's own rules, effects and presets. A test now paints every screen in both languages, so this cannot come back unseen.
- More languages wait until somebody asks for one in the Issues. German, Russian and Portuguese are the likely next ones. Russian also needs a font with its letters.
- Names a person gave stay as they are, also when they are words of the interface (a track called Host).

## 2026-12-30: a video shows as soon as its first sound track is read (0.76.1)

- Reported on issue 493 for 0.76.0: a video takes long to load in the Rust interface. Each sound track was read from start to end twice, first for the waveform and then for the sound, one track after another, and nothing showed until all of them were done.
- The waveform and the sound are now read side by side, and the file shows when its main track is ready. The other tracks are listed after it, one by one. On a 40 minute, 2 GB test video with three tracks this went from about 41 to 17 seconds as MP4, and from about 20 to 6 as MKV.
- The two checkboxes in the Video panel did nothing until the video was opened again when it was open in the Waveform editor. They now take effect at once there too.

## 2026-12-30: opening a session, missing files and reading (0.76.2)

- Project lead, after opening an episode with three missing files in the Rust interface: a session should just open, missing files belong in one list, and the box that says which file is read is in the way of the tracks.
- **One look at the disk.** Until its first edit, a session was read from its file again each time the window needed it, and each time every audio file was looked for, some of it on the thread that draws. It is now read once, on the thread that opens it (`opened.rs`). The kept copy counts only while the file says the same, and opening a session always looks again. Saving still reads the file itself.
- **Files Not Found is a list**, a line for each file with its state and folder. Link Media and Search a Folder work from it, it stays open, and each line says when its file is linked. The system's own window still opens to pick the file or folder. This replaces the question with two buttons.
- **No box while files are read.** Each clip has a thin bar and its percent, the Files rows and the editor's tab show it too, and the status bar has the total, the time left and Cancel. This replaces the card over the editor, also for a single file.

## 2026-12-30: right-click menus and the bar over a spectrum selection (0.76.2)

- **Right-click menus are dark** in the Rust interface (project lead). They were light so they would stand out, with a cool tint, a black outline and a blue of their own, and looked as if they came from another program beside the dark menu bar menus. They now use the same colours as those, with a lighter edge and a softer shadow to stand off the panels.
- **One row over a selection in the spectrum:** Play, turn down by 12 or 24 dB, Repair, Remove, three dots and Clear. It had eleven controls in two rows over the sound being worked on. The box shows its own times and frequencies at its sides.
- **The details are in Spectrum Controls** (project lead: simple unless the panel is open). It has a Selection group while something is selected, with From, To, Low, High and Repair strength. The three dots bring that panel to the front.
- A core test failed now and then because two tests share the table of held settings and each emptied it for both. They now take turns. The third try for a Mac build asked for a machine GitHub no longer has; it now asks for a current one.

## 2026-12-30: the video in its own window, and the Clean Up workspace (0.76.3)

- Project lead: hardware decoding looks blurred, there is no real large view, the Video panel needs work, and there should be a workspace for restoration and one for video.
- **Hardware decoding.** Windows' video processor was always put after the decoder. It gave 1184x2544 for a 1170x2532 file: the picture stretched over the decoder's padding, with nothing said of it. The decoder's own pictures are now taken first and only the padding is left out. The processor is used only when the decoder makes another format (10-bit), and is told the file's size. Found by reading the sizes on his screen; it cannot be tried on the build machines, so he checks it.
- **Own window.** The large view covered the editor, and did nothing useful when the Video tab was in the editor's own group. It is now a window of the system, with full screen. Space, F, F11 and Escape work only in that window and are not in the shortcut table.
- **Details.** File, facts and the two decoder switches are closed by default. Trouble with a picture shows either way.
- **Video Edit** has the video over the timeline. An arrangement nobody changed follows; a changed one is kept.
- **Clean Up** is our name for it. It holds our own panels. Analysis became a panel as well as a box, one tool in two places.
- These are only in the Rust interface: `src-tauri/data/docking-more.json` adds to the shared lists. When the web view goes the two files can be one.

## 2026-12-30: files put on a track are there at once (0.76.3)

- Reporter of issue 493: with a video, the track stayed empty for a while and the file never came into the Files panel; the web view had it at once.
- A file for the list or a track was read in full before anything showed, and one put straight on a track skipped the list. Its length now comes from its header, it goes in the list, the session and on the track with the stand-in a session's files have, and is read behind it. If the header was a little off, clips that play it to the end follow when the true length is known.
- Its other audio streams are read after that and listed.
- Project lead: a video's sound always shows in the Multitrack editor. It goes on the first track with nothing on it, else on a new one, where the video starts. This was only so for a session with no clips.

## 2026-12-30: what only the web view had (0.76.4)

- Project lead: be sure nothing is lost before the web view goes. Every public function of the core was looked for in the Rust interface. What only the web view's commands used: opening one audio stream of a video as itself, the system's decoder for AVI and WMV, and the broadcast region from the time zone. All three are in now. The rest of the list is helpers the Rust interface has in its own code.
- **Streams.** A row under its file, with the file and the stream's id. It is read when it is first used: a video with six languages would otherwise be decoded six times. A clip of one is saved as that stream of the file, as the web view saved it. The rows made before were loose, marked New, and saved as a full copy.
- **AVI and WMV.** The code moved from the command layer to `system_decode.rs`, so both interfaces use it until one goes.
- **A loading box is a choice** (project lead, after he and the reporter wanted opposite things): off by default, in the frame every other box has, and it holds nothing up.

## 2026-12-31: sound from before Record

- Project lead: keep it, with a setting from off to 30 seconds, so a person who wants ten gets ten. Off by default.
- **Where.** An armed track's input is open for its meter already. Its thread keeps the last seconds in memory, only the channels that are used. The device callback does nothing new.
- **On Record** the thread answers first, so playback starts at once, then writes what it kept to the file and goes on with what came in meanwhile. The take says how much of it is from before (`Take::lead`), and its clip starts after that.
- **It is kept only while the input is open.** So not in the Waveform editor, whose input opens with Record, and not for a track that Record arms by itself. An input that went away and came back starts over, because there is a hole in it.
- **Inputs stay open when Record starts** even if Meter Input Signal has more of them open than are recorded. Before, they were closed and opened again, which would have lost it.
- Only the Rust interface has it. The web view keeps the setting as it is saved.

## 2026-12-31: the document review for 0.80, ahead of time

- Done while the removal of the web view waits. What it found is in `docs/doc-review-0.80.0.md`.
- **The guide is tested against the menus** (`native-ui/tests/guide_places.rs`): every place it names has to be there. Twelve were not.

## 2026-12-31: the session format, looked at before it is locked

- The layout of every release was compared (22 versions of the session's schema and 4 of the library's, over 178 releases). Nothing was ever taken out or changed its meaning; fields were only added.
- **A file of each layout** with every field filled in is kept in `src-tauri/tests/fixtures/v1/releases`. Two tests open them: the core's own (`tests/fixtures.rs`), and the Rust interface's, which also saves them (`native-ui/tests/every_release.rs`). Nothing in them may be lost.
- **Two things were, on Save.** Where a missing file was beside the session was forgotten or worked out again from a path on another computer, so putting the folder back did not help. And a MIDI track's instrument lost its side-chain and slot number. Both are kept now.
- AAF and DAWproject files made by the Rust interface named version 0.0.1 as the program that wrote them.

## 2026-12-30: The web view is taken out

Prepared on 2026-12-30 and held: it goes in when the project lead says so, after he has made a whole episode in the Rust interface and the reporter of issue 493 is content with how videos load. On 2026-12-31 he decided not to wait for the reporter any longer: what is left there is about the Rust interface, and two interfaces slow down every fix. It goes in as 0.77.0, after he installed the test build over his own version and found it good. 0.76.6 is the last with both.

- **Gone:** the Svelte interface (`src/`), the command layer it called (`src-tauri/src/commands`), Tauri and its plugins, the switch between the two interfaces and its box in Settings, the comparison of the two sets of rules, and the native Waveform surface inside the web page.
- **What is released** is built from `app/`, the program that has been built and tested on every change since 0.75.34. Name, folder, uninstall entry, file types and update key are the same, so it replaces an older version in place.
- **Kept:** the fixtures in `shared-fixtures/`. They were written by the TypeScript rules and hold the answers the Rust ones must go on giving. Comments that name a file under `src/` say where a rule came from; the file is in the history.
- **Moved:** the guide, its pictures, the notices and the welcome pages to `native-ui/assets`, the shortcuts to `src-tauri/data/keymap`.
- **npm** is needed for two things only: the packager, which is a tool and not in the program, and the small check scripts.
- **The cost:** there is no second interface to fall back on. A computer whose graphics card or driver cannot open the window gets a message that says so. Versions up to the last one with both interfaces stay on the releases page.

## 2026-12-31: the video's full screen, and which video a session shows (issue 493)

- **Full Screen** opened a window that was full screen from its first frame. On Windows the picture stayed at the size the window was asked for, in the top left corner, until a double click took it out of full screen and back. The window now opens first and fills the screen a frame later, the way the double click did.
- **A double click on the picture in the Video panel fills the screen**, as video players do. One press does nothing now; Own Window is its own button.
- **A session still shows one video at a time.** Which one can be picked from the Video Reference bar, from a clip and from the Files panel. It lines up with its own sound.
- **Deleting the video's clip keeps the picture.** Cutting other sound against a picture is what the reference is for. A message says where to remove it, and the bar has a menu with Remove Video.
- Only the Rust interface has these.

## 2026-12-31: a full disk or a lost drive costs less

- Found while reading what another open-source editor fixed this week. No code was taken.
- **A take that cannot be written further is kept up to there.** Before, a full disk lost the whole take, from every track on that input. Its header is put right in place, which works on a full disk, and a message says at once that the recording stopped.
- **A take is a whole file every second**, header too. A crash leaves a file that opens with all but the last second. Before, the header said it was empty.
- **Autosave no longer needs the session's own file.** It read that file each time, so with its drive gone nothing was kept, although the copies are on another disk. What was read before is used, and audio that cannot be reached is named as it was.
- An autosave that did not work is tried again after 15 seconds, not after the full wait.

## 2026-12-31: a video and its sound go together

- Project lead, after 0.76.5: removing a movie should take its audio away. The reporter of issue 493 expected the same the other way round. This replaces "deleting the video's clip keeps the picture" from earlier today.
- Remove Video takes out every clip of its sound. Delete, Ripple Delete and Delete Track take the picture out with the last clip of its sound. Each is one undo step. The file stays in the Files panel, and another video's sound is not touched.
- Cut does not take the picture, because Paste would not bring it back. To keep the picture without the sound, mute the clip.
- Only the Rust interface has this.

## 2026-12-31: room in the boxes on the Settings pages

- Project lead: they looked squashed. The recorded layout set a box's name on its top edge, as a web page does with a line behind it. With a filled box there is no room left. The name now stands 9 points under the edge and the first line 14 points lower than before (`roomy` in `dialogs.rs`), on every page, and what is below moves down.
- He also installed the test build without the web view over his own version and found it good, so 0.77.0 goes out without it.

## 2027-01-01: signing policy on the front page, and the Store page written ahead

- SignPath was asked for free signing on 2026-12-31. Its rules want the code signing policy on the project's page, so the README has a part with that name. It says plainly that nothing is signed yet. The status changes only after they accept and the first signed release is out.
- `docs/windows-store.md` has every text the Microsoft Store asks for, and `docs/store/` has the pictures. The project lead opens the account and gives three values; the Release run then makes the package.

## 2027-01-01: moving panels, a Master workspace, and four reports on video (0.77.1)

- **Moving a panel** (project lead: hard to tell where it can go). The places that can take it are outlined, the rest goes darker, and the lit place has the size the panel will have, worked out by doing the move on a copy. The Editor and the Mixer say that they stay.
- **Spectrum Controls** has three forms: roomy, closer together, and in lines without headings. A test holds it to the height of Levels in windows from 1366 to 1920 wide.
- **Master** is the project lead's own arrangement, shipped as a workspace beside the others. The Default does not change.
- **Issue 493, a removed video could not come back.** Remove Video takes the bar away, and with it the menu. Putting a video's clip down by hand now brings its picture when the session has none, in the same undo step. Add Video is on the ruler's and the lanes' menus while there is no bar.
- **Issue 493, Full Screen.** Opened from the panel there is no smaller window to go back to, so the first Escape closes it.
- **Issue 493, Settings search.** The box was drawn but did nothing in the Rust interface, although the guide described it. Parity missed it because it is drawn as part of a recorded page. A page that is not found moves out of sight and keeps its place in the dialog's steps, because typed values are kept by place.
- **The system decoder is still there.** What went with the web view was its own video player. Unticked, "Use the built-in video decoder first" means the system's decoder is tried first.
