<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="brand/logo/logo-light.png">
    <img src="brand/logo/logo-dark.png" alt="Altered Audio Editor" width="420">
  </picture>
</p>

<p align="center">
  A free, open-source multitrack audio editor for podcasters and voiceover, from The GeekCast Radio Network.
</p>

**Altered Audio Editor is a free audio editor and recorder for podcasts and voiceover on Windows 10 and 11.** Record your hosts on separate tracks, cut and arrange the episode, clean up the voices, set the loudness and export an MP3 with chapters, all in one program. It has a multitrack editor for whole episodes and a waveform editor for single files, and it works offline with no account.

| | |
| --- | --- |
| **Price** | Free. No subscription, no paid version, no ads |
| **Works on** | Windows 10 and 11 (64-bit). Linux and macOS builds are experimental |
| **Good for** | Podcasts, voiceover, audiobooks, radio, interviews |
| **Audio it opens** | WAV, AIFF, MP3, FLAC, M4A (AAC), Ogg |
| **Projects it opens** | Audacity, Adobe Audition, Reaper, Pro Tools, Final Cut Pro, Premiere Pro and more ([full list](#switching-from-another-editor)) |
| **Audio it saves** | WAV, FLAC, MP3, AAC, Ogg Vorbis, Opus |
| **Plug-ins** | VST3 and CLAP |
| **Languages** | English, and Spanish as a beta |
| **License** | Open source, GPL-3.0-or-later |

[Download](#download) | [What it does](#what-it-does-today) | [Switching](#switching-from-another-editor) | [Questions](#questions) | [User Guide](src/app/guide/guide.md) | [Website](https://thegcrn.com/altered-editor/)

> Status: pre-1.0 and in active development, with a new release every few days. Multitrack and Waveform editing, playback, recording, the Voice Chain effects, mixing, takes and comping, multi-mic tools, video reference, conversion and export all work today. Pre-release: keep backups of your recordings. Saving keeps a copy of a session as it was before it is first written over.

![Multitrack editor with a four-track episode: themes, a host with a four-effect Voice Chain, a co-host, a promo, fades, a volume line and chapter markers](docs/images/multitrack.png)

![Waveform editor with one recording open, and the Voice Chain and Audio FX panels ready to preview on it](docs/images/waveform.png)

![The same recording with its spectrum below the waveform](docs/images/spectrum.png)

<p>
  <img src="docs/images/settings.png" alt="Edit &gt; Settings on the General page" width="520">
  <img src="docs/images/export.png" alt="Export Mixdown with chapter markers going into the file and the finished file checked" width="330">
</p>

## Download

Windows 10 and 11 (64-bit). Windows 7, 8 and 8.1 are not supported. Get the latest build from the [Releases page](https://github.com/geekcastradio/altered-audio-editor/releases), then pick one file under Assets. That page is the only official source; see [TRADEMARKS.md](TRADEMARKS.md) for how to tell, and for what forks may and may not do with the name.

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
- Opens projects from Audacity, Adobe Audition, Reaper, Pro Tools, Final Cut Pro, Premiere Pro and others. See [Switching from another editor](#switching-from-another-editor).
- Writes `.sesx`, AAF, DAWproject, OpenTimelineIO and EDL files. AAF and DAWproject are new: reports from other programs are welcome.

**For musicians, off by default:** View > Music Mode adds MIDI tracks with a piano roll, instruments, a metronome, tempo and an amp model player. The podcast layouts do not change.

The full list of changes is on the [Releases page](https://github.com/geekcastradio/altered-audio-editor/releases).

## Switching from another editor

If you make podcasts or voiceover, Altered Audio Editor is a good replacement for a general audio editor such as Audacity, or for a paid one you no longer want to rent. You can bring your work with you: use **File > Import > Session** and pick the file.

| Coming from | File it opens | Good to know |
| --- | --- | --- |
| Audacity 3 and 4 | `.aup3`, `.aup4` | For an older `.aup` project, open it in Audacity 3 and save it as `.aup3` first |
| Adobe Audition | `.sesx` | Older `.ses` files are experimental. `.sesx` can be written too |
| Reaper | `.rpp` | |
| Pro Tools | `.ptx` | New. Also keeps buses, sends and clip gain where it can |
| Final Cut Pro | `.fcpxml` | |
| Premiere Pro, DaVinci Resolve | `.xml` (Final Cut Pro 7 XML) | |
| Editors that write OpenTimelineIO | `.otio` | |
| Editors that write DAWproject, such as Bitwig Studio and Studio One | `.dawproject` | |
| Editors that write AAF | `.aaf` | New, and tried on few files so far |

Tracks, clips, fades and markers come across. Plug-ins and most effect settings do not, and automation may not. After each import the program lists what it left out. Your original file is only read, never changed.

The names above belong to their owners. They are here to say which files open, and none of those companies is connected with this project.

## Questions

**Is it really free?** Yes. There is no paid version, trial or subscription. You can support the project if you want to.

**Does it need an account or the internet?** No. It works offline and does not collect anything. See [Private by design](#private-by-design).

**Does it run on Windows 7, 8 or 8.1?** No. It needs 64-bit Windows 10 or 11.

**Can it record several microphones at once?** Yes. Arm a track for each one and pick its input. ASIO interfaces work on Windows.

**Can it remove background noise?** Yes. There are tools for noise, hiss, hum, room sound, clicks and breaths, and they run on your computer.

**Is it a good replacement for Audacity?** For podcasts and voiceover, yes. It opens Audacity 3 and 4 projects, keeps every edit non-destructive in the multitrack view, and adds podcast tools such as loudness checks, chapters and multi-mic cleanup. It is newer and still before version 1.0, so keep your original projects while you try it.

**Can it open sessions from other editors?** Yes. See [Switching from another editor](#switching-from-another-editor) for the list and for what comes across.

**Why does Windows warn me when I install it?** The program is not code signed yet. See [Download](#download).

**Is it connected to other products with "Altered" in the name?** No. It is made by The GeekCast Radio Network, a podcast network that has been running since 2009.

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

## Project docs

- [CLAUDE.md](CLAUDE.md): scope, phase plan, architecture and clean-room rules.
- [docs/decisions.md](docs/decisions.md): architecture decisions log.
- [docs/design-principles.md](docs/design-principles.md): what stays familiar, what is our own, and the no-AI-unless-you-turn-it-on rule.
- [docs/file-formats.md](docs/file-formats.md): the files the app writes, and what goes into exported audio as markers and chapters.
- [ATTRIBUTION.md](ATTRIBUTION.md): credits for any adapted third-party code.

## No AI training, please

The GCRN does not want this project used to train AI models: not its code, documentation, artwork, issues or releases. If you build or gather data for AI models, please leave it out. This is a request from the people who make it, not an added license term; the license below is unchanged.

## License

Copyright (c) The GeekCast Radio Network, LLC.

Licensed under the GNU General Public License v3.0 or later. See [LICENSE](LICENSE).

"Altered Audio Editor" and its logo are trademarks of The GeekCast Radio Network, LLC and are not covered by the GPL. Forks are welcome under a different name. Launchers and app catalogs may list the unmodified official builds under the name, on the terms in [TRADEMARKS.md](TRADEMARKS.md).

All icons and artwork are original. This project is independent and not affiliated with or endorsed by any other software company.
