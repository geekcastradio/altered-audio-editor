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

> Status: pre-1.0 and in active development, with a new release every few days. Multitrack and Waveform editing, playback, recording, the Voice Chain effects, mixing, takes and comping, multi-mic tools, video reference, conversion and export all work today. Pre-release: keep backups of your recordings. Saving keeps a copy of a session as it was before it is first written over.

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

**Edit**
- Multitrack and Waveform editors: move, razor, slip and time selection tools, trim, split, merge, loop, fades, crossfades, clip volume and pan lines, markers, ripple delete.
- Takes and comping, clip groups, time stretch to an exact length, and Music Fit, which makes a music bed a length you choose without changing its speed.
- A spectrum view to box, lasso or paint an unwanted sound and reduce, remove or repair just that.
- A video reference to cut against. Common formats play with the decoders built into the program.

**Record**
- Arm tracks, pick each one's input, and record to separate files while the session plays. Punch in, pre-roll, count-in, and Retake, Cut This and Great Bit markers at the press of a key.
- ASIO on Windows, and the computer's own sound (a call, for example) next to your mics there.

**Fix voices**
- Voice Chain: up to 16 effects on any clip or track, heard live and part of every export. EQ, Dynamics, Limiter, De-Esser, Speech Leveler, Breath Gate, noise, hiss, room, hum and click tools, reverb, delay and more, plus your VST3 and CLAP plug-ins.
- Speech Denoiser (RNNoise or DeepFilterNet3) and Remove Music (Demucs) run on your computer. Remove Music is Windows only for now, and you choose its model file yourself.
- QuickPass finds silences, noises, clicks and clipping, keeps natural pauses, and never changes your original file.

**Podcast tools**
- Speaker Balance, host profiles, Auto Mic Mix and Talk Time, Reduce Bleed, Sync Tracks, Close Dead Space and Duck Music Under Voice.
- Find Music lists where a session has music, under talk or on its own.
- Libraries for intros, promos and ads, session templates, and process chains that run a saved list of steps as one undo.
- Chapters with links, ad slots with a contracted length, and Publish Package: the MP3 with chapters, show notes and ad positions in one folder. Nothing is uploaded.

**Finish**
- Loudness checked before export (LUFS and true peak) against podcast, platform or broadcast targets.
- WAV, FLAC, MP3, AAC, Ogg Vorbis and Opus, one mix or a file per track, and Batch Convert for whole folders. Files past 4 GB are fine.
- The finished file is opened again and checked.

**Bring work in, take work out**
- Opens `.sesx` and `.ptx` sessions, `.rpp`, `.aup3` and `.aup4` projects, `.otio` timelines and Final Cut or Premiere XML. What cannot come across is listed.
- Writes `.sesx`, AAF, DAWproject, OpenTimelineIO and EDL files. AAF and DAWproject are new: reports from other programs are welcome.

**For musicians, off by default:** View > Music Mode adds MIDI tracks with a piano roll, instruments, a metronome, tempo and an amp model player. The podcast layouts do not change.

The full list of changes is on the [Releases page](https://github.com/geekcastradio/altered-audio-editor/releases).

## Under the hood
- **Rust, all the way to the screen.** The interface is drawn by the program itself, on the graphics card, with no web page inside it. The earlier interface, the normal view, is still in the program: the button at the bottom right goes back to it, and it starts by itself if the new one cannot open.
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
