<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="brand/logo/logo-light.png">
    <img src="brand/logo/logo-dark.png" alt="Altered Audio Editor" width="420">
  </picture>
</p>

<p align="center">
  A free, open-source multitrack audio editor for podcasters and voiceover, from The GeekCast Radio Network.
</p>

It follows the editing workflow that experienced audio editors already know, with its own original design, then adds tools built for podcast production.

> Status: pre-1.0 and in active development, with a new release every few days. Multitrack and Waveform editing, playback, recording, the Voice Chain effects, mixing, takes and comping, multi-mic tools, video reference, conversion and export all work today. Pre-release: keep backups of your recordings.

![Multitrack editor with a four-track episode: themes, a host and a co-host with the Podcast Voice chain on the host track, a promo, fades, a volume envelope and chapter markers](docs/images/multitrack.png)

![Waveform editor previewing a Voice Chain on one recording, with the Parametric EQ's response graph in the panel and a selection ready to apply to](docs/images/waveform.png)

![Spectrum view with a whistle boxed for removal](docs/images/spectrum.png)

<p>
  <img src="docs/images/settings.png" alt="Edit &gt; Settings on the General page" width="520">
  <img src="docs/images/batch.png" alt="Batch Convert with five files saved, normalize to -1 dB and fades on" width="270">
</p>

![Export Mixdown dialog set to a 192 kbps MP3 with chapter markers written into the file](docs/images/export.png)

## Download

Windows 10 and 11 (64-bit). Get the latest build from the [Releases page](https://github.com/geekcastradio/altered-audio-editor/releases), then pick one file under Assets. That page is the only official source; see [TRADEMARKS.md](TRADEMARKS.md) for how to tell, and for what forks may and may not do with the name.

- **`Altered-Audio-Editor-<version>-setup.exe`** is the installer. It adds a Start menu entry and an uninstaller, and works per user or for all users.
- **`Altered-Audio-Editor-<version>-portable.zip`** needs no install. Unzip it anywhere, including a USB drive, and run the app.
- **`Altered-Audio-Editor-<version>-x64.msi`** is the same app as an MSI package, for managed computers and schools that install with Group Policy or similar tools.
- **`SHA256SUMS.txt`** lists a checksum for each file so you can confirm your download is intact.

The app is not code signed yet, so Windows SmartScreen may say it does not recognize it. Choose More info, then Run anyway. Builds are made by GitHub Actions from this repository's source, so what you download matches what is in it. How the files will be signed is in the [code signing policy](docs/CODE_SIGNING_POLICY.md).

A few antivirus scanners may flag the installer with a low-confidence guess. That is common for new, unsigned installers and goes away as the file builds a reputation. To check your copy, compare its SHA-256 with `SHA256SUMS.txt` (in PowerShell: `Get-FileHash <file>`).

**Linux and macOS (experimental).** Releases also carry a Linux AppImage and `.deb`, and a macOS `.dmg` for Apple silicon Macs and one for Intel Macs. They are built from the same source but not tested by us yet, so reports are welcome. The macOS app is not notarized: the first time, right-click it and choose Open. AAC export uses a built-in encoder on these systems (Windows uses its own); it is untested by us off Windows.

Versions before 1.0 are early releases. Expect rough edges and keep backups of your recordings.

## User Guide

The full guide is built into the app: choose **Help > User Guide**. It is searchable and has pictures. Its source is [src/app/guide/guide.md](src/app/guide/guide.md), so you can read it here too. It covers, in order:

- Start here, your first episode, and what happens when you open an older session
- Privacy
- Recording, marking good and bad takes as you go, and punch-in (the audio it records over goes quiet until you stop)
- Tracks, clips, ripple editing, Sync Lock and markers
- Takes and comping
- Multi-mic shows and double-enders: Reduce Bleed, Auto Mic Mix, Sync Tracks, Close Dead Space
- Process chains
- Music, stretching and fitting to length
- Voice Chain and effects, QuickPass
- The Mixer, buses and routing
- Automation
- Hardware controllers
- Plug-ins
- Waveform Editor
- Video
- Exporting, edit lists and loudness
- Libraries, files and settings
- When something goes wrong

## What it does today

- **Multitrack editing:** move, razor, slip and time-selection tools; trim, split, merge, loop and copy clips; fades and crossfades; clip volume and pan envelopes; markers; ripple delete. Snapping has a strength you set by right-clicking the Snapping button; double-click a clip's level or fade handle to reset it; a red line marks where clips overlap (crossfades are left alone), and the LY key on such a track unfolds each layer into a band of its own, where dragging a clip up or down restacks it. Edit Clip Part opens just the part of the file a clip uses, and File > Export > Selected Clips saves the chosen clips. File > Restore From Backup brings back an earlier numbered backup of a session. Clip > Mask to Frequency Range makes a clip's Voice Chain act only inside a box of time and frequency, such as a hum below 180 Hz in one stretch; the rest of the clip plays untouched, the original file never changes, and Clip > Remove Mask undoes it.
- **Waveform editor:** open any file on its own to cut, silence, amplify and fade it, try a Voice Chain on it as a live preview and apply it to the selection or the whole file (undoable), then save it in place as WAV, FLAC, MP3 or M4A, or as a new file.
- **Opens what call recorders export:** WAV (including 8-bit and ADPCM), FLAC, MP3, AAC/M4A, ALAC, Ogg Vorbis, Ogg FLAC and Opus. Insert Files as Tracks puts each speaker's file on its own track, straight from the downloaded zip.
- **Spectrum and pitch views:** see frequencies over time, select an unwanted sound (a whistle, a buzz, a chair squeak) with a box, lasso or brush and reduce, remove or repair just that, leaving the voice under it alone. Spot Repair fills a painted click or cough from the audio around it. Run the Voice Chain on just the selected area and keep everything else, and preview it first with two seconds of untouched sound around it, so you hear the change in context. The Spectrum Controls panel (Window menu) holds the view settings, with a Fire palette.
- **Audio drivers:** the system driver everywhere, and ASIO on Windows (release builds), with every input channel of an interface pickable per track, including devices that report 24-bit output. ASIO is not yet tried on much real hardware.
- **Open Recent and searching:** File > Open Recent has a search row, Clear Recent Files and a right-click Remove from Recent Files. Search boxes across the program match every word you type, in any order.
- **Recording:** arm tracks, pick each one's input, and record them to their own files while the session plays. Punch in over a time selection with pre-roll, and set a latency offset so takes line up. On Windows, a "System audio" input records what the computer plays, such as a call, next to your mics.
- **Voice Chain:** up to 16 effects on any clip or track, heard live and included in every export: Parametric EQ, Hum Cut, Dynamics, Limiter, Breath Gate, De-Esser, Speech Leveler, Gain, Noise Reducer, Noise Print Reducer and Sound Eraser (both learn from a selection), Hiss Reducer, Room Reducer, Click Repair, Clip Repair, DC Offset Fix, Band EQ (10, 20 or 30 bands), Curve EQ (drag its points on the graph), Notch Filter, Precision Filter (Butterworth, Chebyshev, Bessel or Elliptic), Multiband Compressor, Center Remover, Phase Rotate (phase angle, per-channel polarity and a fine delay, to line up tracks that partly cancel) and Pitch Shift, plus Delay and Echo, Chorus, Flanger, Phaser and Distortion. Each effect's settings open in their own movable window, and any setting can move over time: draw its points on the clip, like a volume envelope. Sliders change the sound as you drag, without stopping playback, and meters show the track chain's level in and out. EQs and filters draw their response. Start from presets like Podcast Voice or Voice Over, and from the built-in presets that most single effects carry, and save your own.
- **Playback:** live mixing with per-track volume, pan, mute, solo and polarity; Loop Playback and Skip Selection; stereo meters on every track with peak hold and clip lights. Moving, trimming, fading or muting a clip while it plays changes the sound after a fraction of a second, without restarting the audio. If the sound breaks up, the status bar shows a dropout count with the usual causes.
- **Libraries:** keep your show's intros, outros, promos and ads in one place and drag them straight onto tracks.
- **Mixdown and stems:** export the session, a selection or each track as WAV (4-bit ADPCM, 8, 16, 24 or 32-bit float), FLAC, MP3 (constant or variable bit rate), AAC/M4A, Ogg Vorbis or Opus at any sample rate, with a loudness check (LUFS and true peak). File > Export > Multitrack Session (.sesx) writes a copy for editors that read that format (tracks, clips, levels and fades; effects stay behind).
- **Loudness Match:** set each clip or track to a podcast, platform or broadcast target in one step. Broadcast targets follow your region (US by default).
- **QuickPass:** scan for silences, short noises, clicks, clipping or the parts with sound. Remove silences (keeping a short natural pause), turn them down, split or mark them; repair clicks and clipped peaks into a copy of the clip's audio so the original is never touched. Comes with presets and saves your own.
- **Time stretch:** fit a clip to an exact length (a 15, 30 or 60 second ad slot, or a time selection) keeping the pitch, or change speed and pitch together like tape.
- **Music Fit:** make a music bed an exact length without changing its speed. It cuts out or repeats whole sections where the music lines up, keeps the intro and ending, and leaves the joins as editable crossfades. Offers up to three plans that join in different places, and says where each one joins.
- **Phase Align:** line up two recordings of the same voice (a host mic and a room mic, a camera and a recorder) to the sample, flipping polarity when needed.
- **Chapters:** chapter markers export as a timestamp list for video descriptions, a CSV spreadsheet, or podcast chapters JSON, with an optional link each and tips on titles. They are written into exported WAV, FLAC, MP3 and M4A files and read back when you open one.
- **Batch Convert:** turn a folder of files into WAV, FLAC, MP3, AAC, Ogg Vorbis or Opus in one go, optionally running a Voice Chain preset on each, then normalizing the peak and fading the ends, with naming, a destination folder, sample rate, channel and dither settings, per-file progress, and tags copied across or set for every file (WAV, FLAC, MP3 and M4A).
- **Speaker Balance and host profiles:** level every voice track to the quietest in one click before processing, and start each host's track from a Close Mic, Standard Mic or Remote Guest profile.
- **Settings:** zoom, fades, colors, output device, autosave, solo, meter colors, recording offset, time format, loudness defaults, session backups and a record count-in in one place (Edit > Settings).
- **Session templates:** start every episode from your show's track layout.
- **Music Mode (off by default):** View > Music Mode adds the music tools without changing the podcast layouts: MIDI tracks with a piano roll and VST3 or CLAP instruments, an Amp Model effect that loads Neural Amp Modeler captures, a metronome, a tempo strip and Bars and Beats time. The Music workspace (Window > Workspace) turns it on for you. Also built: buses, sends and sidechain, VST3 plug-ins in Voice Chains (each in its own process), a Phase Wheel, and a 3D Space panel (Window menu).
- **Export check and Publish Package:** after each export the app reopens the file and confirms it opens, decodes, has the right length and sample rate, is not silent and holds its chapters. A loudness scan shows the result before you export. File > Publish Package exports the MP3 and writes a folder with episode.json (RSS.com API fields), show notes, chapters (JSON and WebVTT), ad positions and soundbites. Nothing is uploaded.
- **From the Audiform project:** Convolution Reverb, Vox Strip, Reverse and Invert Polarity, fade bending, and searchable effect lists (see ATTRIBUTION.md).
- **Duck Music Under Voice and the Audio FX Panel:** Multitrack > Duck Music Under Voice turns a music track down while a voice track talks (light, medium or deep), using plain Dynamics effects you can still edit. The Audio FX Panel gives a voice Restoration, Level, Clarity and Polish at Light, Medium or Strong in one step; it writes ordinary Voice Chain effects, so nothing is hidden.
- **Help > Check for Updates** finds new versions and can install them (installer copies only; the portable zip gets the download page).
- **Imports `.sesx` and `.ptx` sessions, `.rpp` projects and `.otio` timelines:** brings in tracks, clips, positions, fades, markers and regions from multitrack session files (`.otio` carries clips, positions, track names and markers only). What cannot come across (plug-ins, sends, automation, transitions) is listed in a notice.
- **Takes and comping:** stack several takes of a line over one stretch, pick the best part of each over a time selection, and flatten them into ordinary clips. Takes that are not playing stay silent and out of every export.
- **Multi-mic shows and double-enders:** Auto Mic Mix and Talk Time turns each mic down while someone else speaks and reports who talked how long. Reduce Bleed cleans one mic of the other voices it picked up, with ordinary signal processing and no model. Sync Tracks lines up two recordings of the same conversation. Close Dead Space and Find Isolated Short Clips tighten a long edit.
- **Remove Music (Windows, first version):** Clip > Remove Music splits selected clips into voice and music with the Demucs model, on your own graphics card, and keeps the part you choose. Each clip is copied, so your files are not changed and one undo puts it back. The same window also splits whole recordings on disk, a list at a time, with no session needed. The model file (about 84 MB) is not included and never downloaded by the app: you save it from its download page in your browser and add it in Settings > Music Remover. Its authors say the trained model is for research use, so check that your use is allowed.
- **Process chains:** run a saved list of steps (Auto Mic Mix, Close Dead Space, Loudness Target, a Voice Chain preset, QuickPass) on a session as one undo.
- **Video reference:** open a video and cut against its picture in the Video panel (its settings are on Edit > Settings > Video). MP4, M4V, MOV, MKV and WebM open for their sound everywhere; AVI, WMV and ASF sound opens on Windows through the system decoder; a file with the wrong or no extension opens by its first bytes. MKV pictures can drift from the sound after a jump during playback, and an MP4 copy avoids it. A Video Reference bar sits under the ruler. Mixdown Into Video writes a copy of an H.264 video with your mix as its sound, without re-encoding the picture (Windows).
- **Edit lists:** File > Export > Edit Lists writes EDLs, a marker list or an OpenTimelineIO file for other editors.
- **Very large files:** opens and writes RF64, BW64 and Wave64 audio past 4 GB.
- **Speech Denoiser:** takes background noise out of a voice with the RNNoise model, or with DeepFilterNet3 in its High Quality version, running on your computer. The Limiter has a true-peak mode.
- **Marking while recording:** Retake, Cut This and Great Bit markers at the press of a key, and a Review panel that steps through them.
- **Control surfaces:** map MIDI faders and knobs, with a Mackie Control layout. Motor fader feedback is experimental.

## Under the hood
- **A Rust audio engine.** Memory-safe by design, and the app itself forbids `unsafe` code. The one place that needs it, talking to VST3 and CLAP plug-ins, is a separate program (the plug-in host).
- **Plug-ins run in their own process.** A plug-in that crashes shows an error on its slot; your session carries on.
- **Predictable output.** The same session renders to the same bits every time, whatever block size the sound card uses, and every built-in effect gives identical results on a repeat run. Tests check this on every change.
- **Native 64-bit.** Big sessions are fine.
- **Live audio on the CPU.** Playback, recording and the effects chain stay off the graphics card on purpose: the work is light, and the CPU keeps latency low and results the same on every machine. Heavy offline jobs use the graphics card only when you ask: Remove Music does, and transcription may later.

## Private by design

- No account and no login. Ever.
- No telemetry, analytics or tracking. The app makes no network calls on its own.
- Update checks run only when you click Help > Check for Updates, or if you turn on the update notice in Settings (every start, or once a week). Nothing installs without your click, unless you turn on the install-at-start option, which is off by default.
- Your audio never leaves your computer, and is never used to train AI.

## Support the project

Altered Audio Editor is free. If it helps your show, you can support it at [paypal.me/scp21](https://paypal.me/scp21).

## Contributing

Bug fixes and features are welcome through pull requests. See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems privately as described in [SECURITY.md](SECURITY.md).

Thanks to everyone listed in [CONTRIBUTORS.md](CONTRIBUTORS.md).

## Build from source (Windows)

First time on this machine? Follow [docs/setup-windows.md](docs/setup-windows.md). It covers installing Rust, Node and the Microsoft build tools step by step.

Then, from the repo folder:

```powershell
npm install
npm run tauri dev
```

## Checks

These are the same checks CI runs. Run them before every commit.

```powershell
npm run check
npm test
npm run build
cd src-tauri
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
```

## File formats

Every file the app writes is versioned JSON with a `format` and `schema_version` header. Schemas live in [`/schemas`](schemas).

| File | Format id | Extension |
| --- | --- | --- |
| Session | `altaudio.session` | `.altaudio` |
| Library index | `altaudio.library` | `library.json` |
| Session template | `altaudio.template` | `.altemplate` |
| Workspace | `altaudio.workspace` | `.alworkspace` |
| Host voice profile | `altaudio.host_profile` | `.alhost` |
| Keyboard shortcuts | `altaudio.keymap` | `.alkeys` |
| App preferences | `altaudio.preferences` | `.alprefs` |

## Markers and chapters inside exported files

What Export Mixdown writes into the audio file itself, and what we have checked. "Checked" means the app reads the file back after export, and our test suite also runs `ffprobe` and `flac -t` on the files. Other programs differ in what they read, so the last column says what to expect rather than promising it.

| Format | What is written | Names | Ranges | Checked here | Notes |
| --- | --- | --- | --- | --- | --- |
| MP3 | ID3v2.3 chapters (`CHAP` frames and a `CTOC` table of contents), with a link per chapter | yes | start and end | read back by the app and `ffprobe` | Chapter markers only. The format podcast apps read. |
| M4A | A `chpl` chapter list | yes | start only | read back by the app and `ffprobe` | Chapter markers only. |
| FLAC | `CHAPTERnnn` and `CHAPTERnnnNAME` comments | yes | start only | read back by the app and `ffprobe` | Chapter markers only. |
| FLAC, optional cue sheet | A `CUESHEET` block with a track at each marker start, for every marker type | no | start only | `flac -t` accepts it | Off by default. A cue sheet has no names, and programs built on ffmpeg then show it as unnamed chapters in place of the named ones. Use it only when a program asks for a cue sheet. |
| WAV | `cue ` points with `labl` names, and an `ltxt` length for ranges | yes | start and length | read back by the app | By default chapter markers only. With "Add all markers", every marker type goes in. `ffprobe` does not show cue points as chapters. Not written to RF64 files (over 4 GB). |

Audio editors that keep markers in WAV cue chunks, which includes most of the editors the app imports from, are the ones to try first for WAV markers. We have not tested every editor, so if one drops names or ranges, open an issue with the editor and version.

## Project docs

- [CLAUDE.md](CLAUDE.md): scope, phase plan, architecture and clean-room rules.
- [docs/decisions.md](docs/decisions.md): architecture decisions log.
- [docs/design-principles.md](docs/design-principles.md): what stays familiar, what is our own, and the no-AI-unless-you-turn-it-on rule.
- [ATTRIBUTION.md](ATTRIBUTION.md): credits for any adapted third-party code.

## No AI training, please

The GCRN does not want this project used to train AI models: not its code, documentation, artwork, issues or releases. If you build or gather data for AI models, please leave it out. This is a request from the people who make it, not an added license term; the license below is unchanged.

## License

Copyright (c) The GeekCast Radio Network, LLC.

Licensed under the GNU General Public License v3.0 or later. See [LICENSE](LICENSE).

"Altered Audio Editor" and its logo are trademarks of The GeekCast Radio Network, LLC and are not covered by the GPL. Forks are welcome under a different name. Launchers and app catalogs may list the unmodified official builds under the name, on the terms in [TRADEMARKS.md](TRADEMARKS.md).

All icons and artwork are original. This project is independent and not affiliated with or endorsed by any other software company.
