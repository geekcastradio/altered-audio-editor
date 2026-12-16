# Plan: AAF import (and OMF), no code yet

Written 2026-12-16 after reading the `craft-aaf` crate in `storytold/craft-libs` (MIT or Apache-2.0, same repo and licence as the `craft-audio` and `craft-video` crates we already pin). Nothing here is built.

## What the crate gives us

- A reader and a writer for AAF (Edit Protocol, structured storage) and for OMF Interchange 2.0 (sound only), over one composition model. Clean-room, from the public specifications.
- `aaf::sniff` and `omf::sniff` to tell the files apart from their bytes.
- A strict **turnover reader** (`aaf::turnover::read` or `read_from` with a seekable reader). It returns the selected composition's audio tracks as cuts with exact rational seconds (timeline start, end, and offset into the file), plus the list of external files (name, locator, channels, sample rate, frame count). A clip with no source reads as silence with a warning. Embedded audio is refused with a plain error without reading its data. Unsupported structures give a warning, not a crash. This is the right first import: it is what an editor hands over for sound work.
- Embedded audio: the full reader returns it as PCM in the model, and `aaf::preview::Preview` streams it for large files. That is a second step (we would write it out as WAV files next to the project, the way the DAWproject import unpacks audio).
- The writer makes AAF and OMF from the same model, with external or embedded audio, gain, transitions and markers. This makes **AAF export** much cheaper than the older plan said ("not built in SoundCraft either"). The crate has it; what we would write is the mapping from our session.
- Input is treated as untrusted: damaged files give an error or a warning, never a panic or an allocation sized by a count in the file.
- Tested by its authors only against Premiere Pro layouts. It has not been compiled here.

## Dependencies

`craft-aaf` needs `craft-cfb`, `craft-timeline` and `craft-audio` (with `decode-native` and `pcm-encode`). We already pin `craft-audio` at one revision (`0ebc591`), so this adds two small crates and one more feature on a crate we have. The project's craft-libs rules apply (decisions, 2026-11-29): pin a commit, credit it in `ATTRIBUTION.md`, run the privacy guard (`scripts/check-privacy.mjs`) over the new code first, one crate per change, optional until tested on a real file.

## Build order, each its own PR with tests

1. **Dependency, behind a Cargo feature that is off by default.** Add `craft-aaf` at the pinned revision, credit it, run the privacy guard, check compile time and binary size on Windows and Linux CI. Nothing in the interface yet.
2. **Turnover import.** `src-tauri/src/aaf_import.rs`: read the file, pick the composition (the first top-level one, or ask when there are several), map each audio track to a track and each cut to a clip (start, length, offset into the file, name), resolve each external file through the same lookup the other importers use (`media_for`), keep clips whose file is missing placed and named, and list every warning in the import notice. Same wiring as `.dawproject`: Import and Open dialogs, drag and drop, `isProjectFile`.
3. **Round-trip tests without a real file.** Build a small `Document` with the crate's writer, read it back through our importer, and check places, lengths and offsets. This proves our mapping and the plumbing, but not that real exports from other programs read right.
4. **A real file.** One AAF exported by a real editor or DAW is needed to turn the feature on by default. A short session with two or three tracks, a fade, and external audio (not embedded) is enough. Ask the project lead to export one, and the matching audio.
5. **Embedded audio.** Unpack PCM to WAV files in a `<name> media` folder next to the project, with the same safety rules as the DAWproject import (no overwrite, size cap).
6. **OMF import** (sound only), only if a real file turns up.
7. **AAF export** from a session: clips as source clips, level as clip gain, markers, transitions from fades. Last, because a wrong export is worse than none.
8. **Avid-style media databases**, after AAF, from the SoundCraft concepts.

## What would stop this

- craft-libs wants every crate in one dependency graph on the same commit (their `versioning.md`). Taking `craft-aaf` may therefore move the pin of `craft-audio` and `craft-video` as well, which is its own PR with a check of the video path (Dean's files) before it goes in. Step 1 finds out whether the current pin already has `craft-aaf` in a compatible shape.
- A compile or size problem from the extra codecs `craft-audio` pulls in with `decode-native`. Step 1 measures it before anything else is written. If it is too heavy, a thinner feature set or reading only the turnover path is the fallback.
- A real file that the crate reads wrongly. The crate was tested against Premiere layouts only, so other exporters are the real risk.

## What the interface says

The notice names what was skipped (video, effects other than gain and fades, speed changes) and which files are missing, as the other importers do. The name in the UI is the plain file type (AAF), never another product's feature name.
