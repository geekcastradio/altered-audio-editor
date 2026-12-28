# Plan: file format compatibility

Project lead, 2026-12-16: bring in the other project, video and audio formats, with the other planned features, and move to Rust where it makes sense as each piece is built. This list is checked against the code on that date. Order inside each group is small and sure first.

## Built today

- Project files in: `.dawproject` (2026-12-16), `.sesx`, old `.ses` (experimental), Audacity `.aup3` and `.aup4` (built 2026-11-24), Reaper `.rpp`, xmeml, FCPXML, OpenTimelineIO, MIDI files, rack files.
- Project files out: `.sesx` copy, xmeml, FCPXML, OpenTimelineIO, EDL, MIDI files.
- Audio in: WAV (BWF, RF64, W64), AIFF, FLAC, MP3, M4A and AAC (including ALAC), Ogg, Opus, and the audio of MKV and MP4.
- Audio out: WAV, FLAC, MP3 with chapters, M4A and AAC, AIFF (16 and 24 bit, no tags or chapters, up to 4 GB) and CAF (16 and 24 bit, no tags or chapters; 2026-12-16).
- Video: H.264 in MP4, MKV and MOV through the built-in reader.

## Open, by group

### Project interchange

| Item | Notes | Where it comes from |
| --- | --- | --- |
| AAF import | Built 2026-12-27 with our own reader (`src-tauri/src/aaf_import.rs`). Tried on one real file, without its audio. | SoundCraft concepts, approved 2026-12-16 |
| Avid-style media databases | After AAF. | SoundCraft concepts |
| OMF import | After AAF, if a real file turns up. | |
| DAWproject import | Built 2026-12-16 (`src-tauri/src/dawproject_import.rs`): audio tracks, clips, fades, markers; audio in the zip is unpacked next to the project. Export built 2026-12-28 (`src-tauri/src/export/dawproject.rs`); not tried in another program. | docs/backlog.md |
| AAF export | Built 2026-12-28 (`src-tauri/src/export/aaf.rs`) with the crate's writer. Opens again in our own reader; not tried in another program. | craft-libs, approved 2026-12-16 |
| `.ptx` session import | Built 2026-12-25 (`src-tauri/src/ptx_import.rs`) on the MIT reader in `src-tauri/vendor/ptx-format`. Tried on two sessions its author made from scratch, not on one a studio made. | ptx-session-kit |

### Audio formats

| Item | Notes |
| --- | --- |
| CAF and MP2 decode | Built 2026-12-16 (symphonia features, tested on a generated tone of each). |
| Ogg and Opus export | Built 2026-12-28 (`src-tauri/src/export/ogg.rs`), with tags, chapters and cover art. |
| AU export | Same size of job as AIFF, but the decoder we use does not read AU, so we could not check what we write. Left out until that is solved. |
| MP2 export | Low priority. |
| Phone video and odd-format audio import | Variable frame rate containers, odd rates and channel counts. Show what was read and what was skipped. |
| Monkey's Audio and Windows Media | Not planned. The format menu says why. |

### Video

| Item | Notes |
| --- | --- |
| H.265, VP9, AV1 in the built-in decoder | Built 2026-12-28. |
| Write the mix back into the video file | Built (`export/mp4mux.rs`), H.264 only. |
| Proxy copy for smooth playback | Plan in the project notes. Waits for the playback log from issue 493. |
| AVI | Stays with the system player. |
| Video ADR | After 1.0. |

## Rust where it fits

Each item above is a Rust reader or writer in `src-tauri/src` first, with the interface only showing the result. The drawing steps of the full Rust interface stay on their own list in `docs/roadmap-1.0.md` because they need the project lead's PC to judge.

## Rules for every item

- A new dependency has its licence checked and credited in `ATTRIBUTION.md` first.
- Code adapted from SoundCraft keeps its notice, goes in one feature at a time and has its own tests.
- Ideas-only sources (ses2als, mpv, AudiForm 2, FormWav) give no code.
- Import runs off the UI thread with progress, and anything skipped is listed in a visible notice.
- Format names appear in the interface as plain file types, never as another product's feature names.
