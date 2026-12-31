# Road to 1.0: what is built, what is open, what waits

Checked against the code and `docs/decisions.md` on 2026-12-15, for the project lead. This list replaces the old "Roadmap audit" in `docs/backlog.md` as the place to look. The backlog keeps the history and the detail of each idea; this file says what is left.

Rules for the work, in order (project lead, 2026-12-15):

1. Bugs first. Fix and close them before anything else.
2. Rust conversion second, around the bugs and the planned additions.
3. Then the pre-1.0 features below, small and sure ones first.

How to read the status: **Built** means it is in main and tested here. **Needs a PC** means it is built or half built but nobody has tried it on real hardware. **Open** means not started. **Not checked** means I could not find it in the code and did not look further.

## Scope (project lead, 2026-12-15, widening the 2026-11-20 and 2026-12-04 decisions)

**Decided 2026-12-27 (project lead):** 1.0 is full Rust, with no web view in it, and has everything the web view has as well as everything on the pre-1.0 list. Order: reported issues, 1:1 parity, then the rest. Built that day for 0.75.31: side-chain inputs of plug-ins, AAF import, and AAC files that start with their sound.

Before 1.0: the network library, all remaining audio plug-in work, the podcast tools, the cleanup list, MIDI, video and ADR, soundboard live play, localization and the full Rust interface. Local AI may come before 1.0 when it fills a need and runs on this computer with no network and no account. Anything that makes outside calls stays after 1.0.

## Pre-1.0: bugs

- Issue 493 (video, Dean): the seek fix is merged (0.75.6 plus later). 0.75.7 is out; still to ask Dean for the Video panel details line. Open until he says it plays.
- Issue 311 (.ses import): the reporter's sessions were checked against his screenshots. The track pan fix shipped in 0.75.18; he has yet to try it and say so.
- Any new report from the issue list is looked at before the features below.

## Pre-1.0: features

### Podcast tools

| Item | Status |
| --- | --- |
| Duck Music Under Voice (keyed Dynamics on the music track) | Built. The old backlog still lists it as not started. |
| Sync Tracks (mic alignment) | Built, rules in Rust. |
| Auto Mic Mix and Talk Time | Built. |
| Reduce Bleed | Built. |
| Loudness Match, region targets | Built. |
| Loudness card in the export windows | Built in PR 603: ask, quick, full or never; never blocks export. Room tone and length are shown. |
| Marker keys (previous and next marker) | Built (`transport.prev-marker`, `transport.next-marker` in the keymap). |
| Smarter breath detector (tells a breath from quiet speech) | Built (`breath_detect.rs`, in QuickPass, marked experimental). Tuned by ear on few voices; more breathing clips would help. |
| Markers move with their clip | Built 2026-12-17 (Attach to Clip in the marker menu; attached markers show a solid line and a clip tag; a split hands the marker to the right piece). |

### Network library

Built, but not tried on a real shared or synced folder. Plan in `docs/plan-network-library.md`. A shared folder on a drive or a cloud-synced folder; the app never uses the network itself. Built: the folder reader, create and scan, the per-machine folder setting and Settings page (connect, read-only and update-notice switches), the Libraries panel section (read only, with Show Network Library Folder), Add to Network Library, origin tags with Copy to a show library and Update from Network Library, Export to a `.aaelib` file and Restore from one. Built 2026-12-17: a listed but not downloaded file (cloud placeholder) is noticed on Windows and reported in the scan; needs a OneDrive folder to try. Built 2026-12-28: Download Network Library Files, in the Libraries panel's list menu, fetches them. Built 2026-12-25: a show library can copy whole bins from it.

### Audio plug-ins

| Item | Status |
| --- | --- |
| VST3 hosting in its own process, Plug-in Manager, plug-in windows on Windows | Built. Needs a PC for more plug-ins than the ones tried. |
| Plug-in windows on Linux and macOS, and plug-ins on a Mac at all | Built 2026-12-29. Tried with test plug-ins on GitHub's machines, not yet with a real one. |
| Sidechain inputs on plug-ins | Built 2026-12-27. Tried with our two test plug-ins only. |
| Monitoring a live input through a plug-in | Built 2026-12-28. Needs a PC with a microphone and real plug-ins. |
| Effects while monitoring (built-in effects only) | Built. |
| VST2 | Not planned (it cannot be licensed any more). Its menu item is gone. |
| CLAP | Built 2026-12-25, in the same separate program as VST3. Few plug-ins tried. |

### MIDI

| Item | Status |
| --- | --- |
| MIDI tracks, piano roll, VST3 instruments, tempo map, tempo and time signature changes | Built. |
| Import and export of .mid files | Built. |
| Controller mapping (transport, faders, pads) | Built, needs a controller to try. |
| Quantize | Built 2026-12-16 (piano roll button and strength; the look is unchecked). |
| Recording notes from a keyboard | Built 2026-12-28. Needs a keyboard to test. |
| Free stretch of MIDI clips | Built 2026-12-16 (Alt+drag the clip edge; the look is unchecked). |

### Video and ADR

| Item | Status |
| --- | --- |
| Video panel, reference track, frame decoder, built-in H.264 reader (MP4, MKV, MOV) | Built. Speed on a real PC is the open question in issue 493. |
| H.265, VP9 and AV1 in the built-in decoder | Built 2026-12-28. Tested on made clips; needs real phone and camera files on a PC. |
| AVI | Stays with the system player. A reader would help only for the rare H.264 AVI. |
| Count-in beeps for recording | Built. |
| Visual pre-roll cue, ADR cues, loop regions for re-recording | After 1.0 (project lead, 2026-12-16). |
| Write the finished mix back into the video file without re-encoding the picture | Built (Mixdown with Video, `export/mp4mux.rs`). |
| Interchange with video editors (xmeml, FCPXML export and import) | Built. Only checked against one tool, not against the real editors. |

### Soundboard and recording

| Item | Status |
| --- | --- |
| Soundboard pads and panel | Built. |
| Live play from a controller while recording | Built 2026-12-28, untested on a real controller. The nine pads are in the controller's list of actions. A pad pressed while the session plays or records is heard at once and lands on a Soundboard track after the stop. |
| Hearing yourself through plug-ins while recording | Built 2026-12-28. Needs a PC with a microphone and real plug-ins. |
| Recording a MIDI keyboard | Built 2026-12-28 (Music Mode). Needs a tester with a keyboard. |
| ASIO | Needs a PC with an ASIO interface. The project lead has none. A tester is needed. |
| Sound from before Record: the last seconds of an armed input, kept in memory and put behind the take's left edge | Built 2026-12-31 in the Rust interface. Off by default, up to 30 seconds. Needs a PC with a microphone. |
| Buffer, latency and sample rate controls | Built: buffer request in Settings > Audio Devices, ASIO sample rate and reported delay, recording offset. Real drivers untested (no ASIO interface). The "Next" list in CLAUDE.md is stale on this. |

### Music Remover and speech cleanup

| Item | Status |
| --- | --- |
| Music Remover with the Demucs model file the user picks | Built. |
| Speech noise reducers (RNNoise, DeepFilterNet3) | Built. No language model. |
| One Remove Music window with a switch for selected clips or files | Built (Rust interface 2026-12-25). |
| Settings page holding the model cards | Built (Settings > Music Remover). |
| Remove Music from a panel on the timeline | Built 2026-12-28: Remove Music in a clip's right-click menu. |
| A smaller built-in separator | Waits on the listening test. |
| Voice restoration | Wanted (project lead, 2026-12-31). Two rounds of listening tests in December 2026 found no free model that repairs the voice itself. Two newer ones that rebuild the speech, Sidon and UniPASE, are to be tried next. |
| Find Music: a local scan that marks regions with music under or between speech, as markers with the Music audio type, then offers Remove Music, mute, duck or replace with a track from the user's own library | Built 2026-12-29 in the Rust interface: mark, mute, or hand to Remove Music. On real recordings it finds themes and beds whole and leaves a few short false marks in long talk. Ducking under it is the usual tool. |
| Replacing a marked region with other music | Open, with Find Music. No one-click swap and nothing pulled in by the editor: the user places their own track by the usual means (drag, Music Fit on that clip). The editor never bundles or fetches anyone's tracks, and licensing is the user's responsibility. Help may link to outside sources of royalty-free music (opens the browser, allow list), each with its own terms. |

### The assistant connection (MCP)

Built, not tried with a real assistant: the local pipe, token file and two off-by-default switches, the companion program (`altered-audio-mcp`, MCP over stdio), nine read tools, the Settings page with paste-in setup lines, and release packaging (built and bundled in the 0.75.7 Windows installer and portable zip; still not tried with a real assistant). Marker change tools built 2026-12-16 (add, update, remove; one labelled undo step each; not tried with a real assistant). On hold (project lead, 2026-12-28): no more tools until the other features are in and there is a map of the jobs an assistant should do. First ideas for the map: closing gaps, placing files, and setting Voice Chains and cleanup by the kind of file added.

### Language

Localization: Spanish is in as a beta (2026-12-29); other languages when someone asks. The older note: after the full Rust interface (project lead, 2026-12-28). There is no string table yet, so the first step is moving text into one place. It is cheaper after the full Rust interface exists than before, but a string table in the current interface would carry over.

### Cleanup and release work

| Item | Status |
| --- | --- |
| Menu items that read "Not built yet" | Done. None are left. |
| Schools and districts page, SECURITY.md | Exist. |
| About: list of dependencies | Built (0.75.10): Help > About > Open source notices, a searchable list made by `scripts/gen-notices.mjs`. |
| Document review (legal, security, readme, how-to) | The full review for 0.80 was done ahead on 2026-12-31 (`docs/doc-review-0.80.0.md`). |
| Linux AppImage and deb, macOS dmg | Experimental builds exist. A release waits for every platform (2026-12-28). Testers still open. |
| Signed installers | No paid certificate (project lead, 2026-12-28), and 1.0 does not wait for one. The free ways are built and wait for their accounts: SignPath for the Windows files (`docs/signing-windows.md`) and a Microsoft Store package (`docs/windows-store.md`). Apple has no free way for a company, so the Mac app stays unsigned. |
| Ogg, Opus, AAF and DAWproject export | Built 2026-12-28. The AAF and DAWproject files are not yet tried in another program. |
| Soak (two clean weeks, fixes only), format freeze | Open, last. |

### Full Rust interface

2026-12-27: every menu command and shortcut answers in it, the keyboard reaches every control, and a screen reader can read it. What is left is use on a real PC (`docs/hand-test-0.75.34.md`), then the changeover in `docs/swap-removal.md`.

2026-12-23: the native window (`native-ui/`, handoff in `docs/native-handoff.md`) is the road to this. It sits beside the web interface, which stays the default, behind Edit > Settings > General > Experimental. Test builds and Windows releases carry it. Web code is removed piece by piece, only for what has reached parity (`docs/swap-removal.md`). The hybrid surface steps below are paused while the native window is tried.

The 1.0 basis (decided 2026-11-19). Today the core is Rust and the panels, menus, dialogs and drawing are web. Order from the ranked note of 2026-12-12:

1. Native surface made solid (the junk Dean saw on the Waveform lanes), then Waveform editor drawing on it (offset, fades, selection tools, markers), then default for one release.
2. Video picture (moved up 2026-12-22 for issue 493; plan in `docs/plan-native-video.md`, decoder decision made: keep the current decoder).
3. Spectrum and pitch views.
4. Meters, Levels, time display.
5. Multitrack lanes, last.
6. Revisit the full interface when 1 to 5 have shipped.

Each step needs the project lead's PC to judge the look. Menus, dialogs, settings and forms stay web until the drawing steps are done.

File format compatibility has its own list in `docs/plan-format-compatibility.md` (added 2026-12-16).

## Suggested order for the features

Small and sure first, big and hardware-bound last.

1. Loudness card setting (done, PR 603).
2. Export to Ogg, Opus, DAWproject and AAF (built 2026-12-28). (More assistant tools are on hold, 2026-12-28.)
3. Network library: built, to be tried on a real synced folder.
4. MIDI: quantize, free stretch.
5. Music Remover: one window, Settings page.
6. Smarter breath detector.
7. Plug-ins: sidechain inputs (built 2026-12-27), live monitoring (built 2026-12-28).
8. Video: writing the mix back (ADR cues and the visual pre-roll moved to after 1.0 on 2026-12-16).
9. Video: H.265, VP9, AV1 (built 2026-12-28).
10. The full Rust interface, with the web view removed.
11. Then: localization (the way in was built 2026-12-29, see `docs/languages.md`; Spanish is included as a beta, and a speaker has to read it). (Find Music and plug-in windows on Linux and macOS were built 2026-12-29.)
12. Release work: 0.80 review, soak.

## After 1.0 (outside calls, or not worth holding 1.0 for)

- Video ADR: ADR cues, the visual pre-roll cue and loop regions for re-recording (moved here 2026-12-16 by the project lead).
- Filler word review. Held until Whisper is in. It needs its own panel beside Levels (Podcast mode only) that shows the transcript, follows the playing audio and lets the editor remove marked words quickly. Reviewed item by item, never automatic, one undoable step each.
- Transcription (Whisper), the Transcript panel, text-based editing, auto-captions, show notes.
- Social clip extractor (needs transcript snippets).
- Podcast Manager sync, RSS.com upload and the upload part of Publish Package.
- A network library that needs a server. The folder version is pre-1.0.
- Identify Music: look up the marked regions by fingerprint (AcoustID first, or a service the user holds a key for) and list title and artist per region, with a report. Off by default, labeled, sends fingerprints only, never audio. A match is not a verdict: it cannot know about licences, and a clean scan promises nothing. Check the lookup service's terms for commercial use before choosing one.
- Any plug-in store or hub (not planned).

## Things that need the project lead's hands

- Premiere, Resolve and Final Cut files (`docs/hand-test-premiere-xml.md`, `docs/hand-test-final-cut-xml.md`).
- The hand test list for each release.
- Startup timing lines from Help > Report a Problem right after launch (the loading window timing).
- A recording and a PC for each native drawing step.
- ASIO, a MIDI keyboard and a controller, if any are available. Otherwise a tester.
