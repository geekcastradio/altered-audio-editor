# Codec inventory

Every audio and video codec and container the program reads or writes, who supplies it, and under what license. Written for contributors, packagers and anyone who has to answer "what is in this build, and who owns it?"

Last checked against 0.75.34. If you add, remove or switch a codec, change this page in the same pull request. Third-party licenses are also listed in `ATTRIBUTION.md`.

## At a glance

- No codec library is downloaded at run time, and none is installed alongside the program.
- Everything below is either **compiled into the program** (a Rust crate or LAME built from source), or **provided by the operating system** (Windows Media Foundation, macOS AVFoundation). The program never ships FFmpeg, FDK-AAC, libx264 or a similar library.
- Patent-encumbered formats (AAC, H.264, HEVC) are handled by the operating system's own decoders and encoder by default. The one exception is the optional `pure-aac` build, described below.

## Audio in (decoding)

| Format | Supplied by | License | Notes |
| --- | --- | --- | --- |
| WAV, BWF, RF64, W64 (PCM, float, IMA ADPCM) | Symphonia, plus our own long-file reader (`src-tauri/src/codecs/longwav.rs`, `wavlong.rs`) | MPL-2.0 (Symphonia); our code GPL-3.0-or-later | The long-file reader handles files over 4 GB. |
| AIFF, AIFC | Symphonia | MPL-2.0 | |
| FLAC | Symphonia | MPL-2.0 | |
| MP3 | Symphonia | MPL-2.0 | |
| AAC, M4A, MP4 audio | Symphonia | MPL-2.0 | Decoding is pure Rust, on every system. |
| ALAC | Symphonia | MPL-2.0 | |
| Ogg Vorbis | Symphonia | MPL-2.0 | |
| Opus (`.opus`, Ogg Opus) | `opus-pure` | BSD-3-Clause | Pure Rust, checked by its author against the reference decoder. The Ogg container is read by Symphonia. |
| Matroska and WebM audio (`.mkv`, `.mka`, `.webm`) | Symphonia | MPL-2.0 | Opus, Vorbis, FLAC, AAC and MP3 inside. These containers store no length per packet, so the length is estimated from the packet times and can be off by up to one packet. |
| Sound from video files (`.mov`, `.m4v`, `.mp4`, `.mkv`, `.webm`) | Symphonia | MPL-2.0 | Opened as audio sources. |
| Sound from `.avi`, `.wmv`, `.asf` | **Windows only:** the system decoder (Media Foundation), through `src-tauri/os-mf-read`, which writes a WAV into the cache folder first | Nothing bundled | Other systems say the format is not supported. Not yet tried on real files at the time of writing. |
| Files with a wrong or missing extension | Our own header check (`codecs/sniff.rs`) reads the first 16 bytes | GPL-3.0-or-later | Used only when the extension is not recognised. |
| Tags and cover art (ID3v2, MP4 `ilst`) | Symphonia; our own M4A tag writer (`export/m4a_tags.rs`) | MPL-2.0; GPL-3.0-or-later | |

## Audio out (encoding)

| Format | Supplied by | License | Notes |
| --- | --- | --- | --- |
| WAV (8, 16, 24, 32-bit, float), RF64 over 4 GB | Our own writer (`codecs/wavlong.rs`) | GPL-3.0-or-later | |
| WAV, 4-bit IMA ADPCM | Our own writer (`export/adpcm.rs`), from the public IMA recommendation | GPL-3.0-or-later | |
| FLAC | `flacenc` | Apache-2.0 | Pure Rust. |
| MP3 | LAME 3.100 through `mp3lame-sys` and `mp3lame-encoder`, built from source and linked in | LAME: LGPL-2.0-or-later. The two Rust crates declare LGPL-3.0. | Linking LGPL code into a GPL-3.0-or-later program is allowed; the source for the whole program is public, which satisfies the relinking terms. |
| AAC in M4A, raw AAC (ADTS `.aac`) | **Windows:** the system encoder (Media Foundation), through `src-tauri/os-aac`. Plain `cargo build` on any system without `pure-aac` also uses it, so AAC fails with a clear message off Windows. | Nothing bundled | The Linux and macOS release builds turn on `pure-aac` (below). |
| AAC in M4A, raw AAC (ADTS `.aac`) | **`pure-aac` build:** `filmcraft-aac` (a clean-room encoder from ISO/IEC 14496-3, no `unsafe`), through `src-tauri/src/export/aac_pure.rs`. The M4A container is written by our own code. | `filmcraft-aac`: MIT OR Apache-2.0 | Off in a plain build; on in the Linux and macOS release builds. Works on every system. See below. |
| Ogg Vorbis (`.ogg`) | `vorbis-enc` (`src-tauri/src/export/ogg.rs`) | BSD-3-Clause | Pure Rust port of aoTuV. Quality 0 to 10, up to 96 kHz, mono or stereo. |
| Opus (`.opus`) | `opus-pure` (`src-tauri/src/export/ogg.rs`) | BSD-3-Clause | Pure Rust. Always 48 kHz, 24 to 256 kbps, mono or stereo. |
| Ogg and Opus tags, chapters and cover art | Our own code (`export/ogg.rs`) | GPL-3.0-or-later | Comment lines in the file's header. |
| Chapter and marker data (WAV cue and labl, FLAC cue sheet and tags, ID3 CHAP, MP4 `chpl`) | Our own writers | GPL-3.0-or-later | |

### The `pure-aac` feature

Build with `cargo build --features pure-aac` (or `tauri build -- --features pure-aac`).

- Same Export dialog and same limits (44.1 or 48 kHz at 96 to 192 kbps) as the system encoder, so the dialog does not change.
- Writes M4A with an edit list that trims the encoder's start delay, so a file plays the length that went in.
- Mono and stereo only for M4A today.
- Verified against the program's own post-export check (opens, every sample decodes, length matches) and decoded by an independent decoder (FFmpeg) in the tests.
- **Patents.** AAC is covered by patents held by a licensing pool. A software encoder shipped inside the program is a different position from the operating system's encoder, whose maker already carries the license. Get a short legal opinion before turning this on in a public release. The project lead chose on 2026-11-23 to turn it on in the Linux and macOS release builds. The Windows installers stay on the system encoder.

### The `pure-he-aac` feature

Build with `cargo build --features pure-he-aac`. HE-AAC files (an AAC core at half the rate plus a high band layer) then import and play at their real rate with the high band rebuilt, instead of the core alone at half the rate with the top of the sound missing.

- Decoder: ArtCraft's `craft-audio` (MIT OR Apache-2.0, clean-room, written from ISO/IEC 14496-3), at the same git revision as the video decoder. Demuxing stays with the system reader (symphonia); only the decoding of AAC packets of an HE-AAC file changes. Other AAC files do not go through it.
- HE-AAC v1 only. Parametric stereo (v2) is not decoded: a v2 file's mono core stays mono.
- Checked on the 5 second sample from issue 321: the real rate (48 kHz), the true length, and the share of energy above the core's range matches FFmpeg's decode of the same file (0.0815% against 0.0813%). Not compared sample by sample.
- Known limit: the decoder delays its output by the SBR filter delay (a few hundred samples, about 10 ms at 48 kHz). The file's edit list is not applied.
- It is a compile-time switch, not a setting, because a file's rate and length are stored when it is imported; a setting that changed later could make a saved session read a file at the wrong rate.
- **Patents.** Same position as the `pure-aac` encoder: a software decoder inside the program, with the spectral band replication tool, is different from the operating system's decoder. The project lead chose on 2026-11-30 to turn it on in release builds and on 2026-12-01 closed the patent question: the program keeps the decoders it has (see docs/decisions.md). Off in plain `cargo build`.

## Video (pictures only)

| What | Supplied by | License | Notes |
| --- | --- | --- | --- |
| Video preview (H.264, usually HEVC, others as the system allows) | Windows Media Foundation, through `src-tauri/os-video`; macOS AVFoundation behind the `apple-video` feature (not yet built on a Mac) | Nothing bundled | One frame at a time. Linux has no system decoder, so it uses the one below. |
| Video preview inside the program: H.264 (8-bit 4:2:0), H.265, VP9 and AV1 (8-bit and more, any color detail) in MP4, MOV, MKV and WebM | `craft-video`, through `src-tauri/os-video` (feature `pure-video`, in release builds) | MIT OR Apache-2.0 | First when the user picks it in Settings, by itself when the system has no decoder for the file, and always on Linux. VP9 and AV1 are royalty-free. H.264 and H.265 have patent pools: the project lead closed that question for the decoders in the program on 2026-12-01 and asked for H.265 on 2026-12-28. |
| Putting a mix back into a video (picture copied, not re-encoded) | `mp4` crate | MIT | H.264 in `.mp4`, `.m4v`, `.mov` only. The sound is the exported M4A. |

## Not used

- No FFmpeg, libav, GStreamer or libmpv.
- No FDK-AAC or any crate derived from it (license incompatible with GPL-3.0-or-later).
- No VST2 (the SDK is no longer licensed). VST3 plug-ins are hosted in a separate process; see `src-tauri/plughost`.
- Speech models (RNNoise through `nnnoiseless`, DeepFilterNet3 through `deep-filter-rt`) are not codecs. They are listed in `ATTRIBUTION.md` with their licenses.

## Open items

- Legal opinion on AAC, H.264 and HEVC before any bundled software codec is on by default.
- `symphonia`'s MPL-2.0 license applies to its own files only. We use it unmodified, apart from the debug-profile override in `Cargo.toml`, which changes build settings and not code.
