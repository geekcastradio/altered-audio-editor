# Attribution

Code ported or adapted from other projects is credited here. Each entry lists the project, the source file, its license, and what was used. Required license notices are kept in the adapted files.

| Project | Source file | License | What was used | Our file |
| --- | --- | --- | --- | --- |
| NeuralAmpModelerCore (sdatkinson/NeuralAmpModelerCore, Copyright (c) 2023 Steven Atkinson) | `NAM/wavenet/model.cpp`, `NAM/lstm.cpp`, `NAM/conv1d.cpp`, `NAM/dsp.cpp`, `NAM/activations.h` | MIT | How a `.nam` capture's weights are laid out and played (the WaveNet and LSTM forward passes, written fresh in Rust), and its quick tanh formula, so captures sound as they do in that project's plug-in. Our output was checked against theirs on their example captures (largest difference about 6e-6). | `src-tauri/src/dsp/nam.rs` |
| `vst3` crate (coupler-rs/vst3-rs, Copyright (c) Micah Johnston) | `examples/gain.rs` | MIT or Apache-2.0 | The example gain plug-in, as the base of a test plug-in (look-ahead, saved settings and a crash switch added). Used by the plug-in tests only; never shipped. | `src-tauri/plughost/testplug/src/lib.rs` |
| Audiform (nwh212/Audiform) | Convolution Reverb, Vox Strip, Reverse and Invert Polarity, fade curve bending, sorted and searchable effect and VST3 lists, menu type-ahead | GPL-3.0-or-later (offered under this project's CLA) | Feature commits cherry-picked or adapted; headers and wording restored to this project's. Per-commit credit is in the git history. | Effects, clip and menu code; see `docs/audiform-intake.md` |
| Roseus colormap (dofuuz/roseus, Copyright (c) 2021 Myungchul Keum) | `roseus/cmap/roseus.py` | MIT | The 256-entry color table, rounded to bytes, as the "Roseus" spectrogram palette. Data only, no code. | `src/panels/editor/roseus-lut.ts` |
| `rfd` crate (PolyMeilex/rfd, Copyright (c) Poly) | the crate, as a dependency of `native-ui` only (feature `sound`, Windows; shipped in the experimental native interface) | MIT | The system's Open window for the native interface. Checked 2026-12-21. | `native-ui/src/bin/window.rs` |

## Published formulas

| Source | Use | Our file |
| --- | --- | --- |
| Robert Bristow-Johnson, "Cookbook formulae for audio EQ biquad filter coefficients" (published freely for use) | Coefficient formulas for the low-pass, high-pass, band-pass, notch, peak and shelf filters behind Parametric EQ, Hum Cut and De-Esser. Formulas only; the filter code is our own. | `src-tauri/src/dsp/biquad.rs` |
| Sophocles J. Orfanidis, "Lecture Notes on Elliptic Filter Design" (Rutgers University, freely published) | The textbook elliptic design method: Landen's transformation for the Jacobi elliptic functions, the degree equation, and the pole and zero formulas. Method only; the code is our own. | `src-tauri/src/dsp/elliptic.rs` |
| Klaus Seyerlehner, Tim Pohle, Markus Schedl and Gerhard Widmer, "Automatic Music Detection in Television Productions" (DAFx 2007) | The idea that music holds steady tones: strong peaks that stay at one pitch from frame to frame are counted. Idea only; the measure, the limits and the code are our own. | `src-tauri/src/dsp/find_music.rs` |
| MP4 file format (ISO/IEC 14496-12 box layout, as publicly documented) | The box layout for writing M4A tags (`moov/udta/meta/ilst`). Our own writer. | `src-tauri/src/export/m4a_tags.rs` |

## Bundled assets

| Asset | Source | License | Use |
| --- | --- | --- | --- |
| Source Sans 3 (regular, semibold; Latin) | npm package `@fontsource/source-sans-3` | SIL Open Font License 1.1 | Interface font, bundled into the app build. The license travels with the package. |

The experimental native interface (`native-ui/`, its own workspace, shipped beside the app on Windows) also carries Source Sans 3 as TrueType files from github.com/adobe-fonts/source-sans (SIL Open Font License 1.1, copy and notice in `native-ui/fonts/`), the same typeface as above.

## Libraries with notable licenses

Most dependencies are MIT or Apache-2.0 and are listed in `Cargo.lock` and `package-lock.json`. These are called out because of their license or what they do:

| Library | License | Use |
| --- | --- | --- |
| egui 0.38 and its dependencies (emilk/egui; `native-ui/`, the experimental native interface, shipped beside the app on Windows) | MIT or Apache-2.0 (79 packages, all permissive; where a package offers a choice such as `Apache-2.0 OR GPL-2.0-only` or `MIT OR Apache-2.0 OR LGPL-2.1-or-later`, the MIT or Apache-2.0 option is used) | Drawing the native interface's panels, and a processor-only renderer that makes the comparison pictures. |
| image 0.25 with zune-jpeg and png (image-rs/image, etemesi254/zune-image; `native-ui/`) | MIT or Apache-2.0 (zune-jpeg also Zlib) | Covers and pictures in the native Libraries panel. |
| LAME 3.100 (via `mp3lame-sys` and `mp3lame-encoder`) | LGPL-2.0-or-later (LAME); LGPL-3.0 (the two Rust binding crates, as their `Cargo.toml` declares) | MP3 encoding. Built from source and linked into the app; LGPL-2.0-or-later and LGPL-3.0 are both compatible with the app's GPL-3.0-or-later. The app's source is public, which meets the relinking terms. |
| `flacenc` | Apache-2.0 | FLAC encoding. |
| `allocation-counter` (fornwall/allocation-counter) | MIT or Apache-2.0 | Test-only (a dev dependency, never shipped): counts heap allocations so a test can prove the audio callback never allocates. |
| `ureq` 3.6 (Martin Algesten), with `rustls`, `ring` (Brian Smith; Apache-2.0 AND ISC) and `rustls-platform-verifier` | MIT or Apache-2.0 | Fetches the update file and the new version, in `src-tauri/updater` only. |
| `minisign-verify` (Frank Denis) | MIT | Checks that an update is signed with the project's key. |
| Tauri updater plug-in 2.14.1 (Tauri Programme within The Commons Conservancy) | MIT or Apache-2.0 | Our own updater puts a new version in place the way it does; rewritten, for `src-tauri/updater/src/place.rs`. The normal view still uses the plug-in itself. |
| `x11rb` (the x11rb contributors) | MIT or Apache-2.0 | The window a plug-in is shown in on Linux. |
| `objc2` and `objc2-foundation` (Steven Sheldon, Mads Marquart) | MIT (`objc2`); MIT, Apache-2.0 or Zlib (the frameworks) | The window a plug-in is shown in on a Mac. |
| `winresource` (Max Resch, Benjamin Fry) | MIT | Build step only: the icon and details of the Windows programs. |
| `opus-pure` 0.2.7 (Stephen Berry; follows libopus, Xiph.Org) | BSD-3-Clause | Reads and writes Opus. The notices are in `docs/THIRD-PARTY-ogg-opus.md`. |
| `vorbis-enc` 0.1.2 (a port of aoTuV by Aoyumi, on libvorbis by Xiph.Org) | BSD-3-Clause | Writes Ogg Vorbis files. The notices are in `docs/THIRD-PARTY-ogg-opus.md`. |
| `craft-aaf`, with `craft-cfb`, `craft-timeline` and `craft-audio` (ArtCraft `craft-libs`, same revision as `craft-video`) | MIT OR Apache-2.0 | Writes AAF files (`src-tauri/src/export/aaf.rs`). Reading them is our own code. |
| `symphonia-format-mkv` 0.6.1 | MPL-2.0 | Reads MKV and WebM. A patched copy lives in `src-tauri/vendor/symphonia-format-mkv` (seeking lands where it was asked to); see the note there. |
| `tauri-plugin-opener` 2.7.1 and `tauri-plugin-single-instance` 2.5.5 | MIT or Apache-2.0 | Open links and folders; keep one window of the program. Patched copies live in `src-tauri/vendor` (a fixed `zbus` on Linux, RUSTSEC-2026-0724); see the notes there. |
| `ptx-format` 0.7.0, from ptx-session-kit (John Forward (jbl>>FF) / knobmob prod.) | MIT | Reads `.ptx` session files. The reading half, copied to `src-tauri/vendor/ptx-format` with its licence; see the note there. Its converter shaped how `src-tauri/src/ptx_import.rs` places clips and crossfades. Licence read 2026-12-25. |
| ASIO SDK 2.3 (Steinberg, via `cpal`'s `asio` feature, Windows release builds only) | GPL-3.0 (dual licensed by Steinberg; we use the GPLv3 option) | Talking to ASIO audio drivers. ASIO is a trademark of Steinberg Media Technologies GmbH. We do not use the ASIO logo. |
| transit's native ASIO backend (`crates/audio-asio`, transit-audio, ideas only) | MIT OR Apache-2.0 | Studied for how to load an ASIO driver on its own thread with a window, release it on that same thread, and guard against a driver that stops answering. `src-tauri/os-asio` was then written from the published ASIO interface description and does not copy its code. Credited anyway because it shaped the design. |
| `fs4` | MIT or Apache-2.0 | Asking the operating system how much free space a drive has, for the status bar. |
| `accesskit` and its Windows and macOS parts (AccessKit; a changed copy of `accesskit_winit` is in `src-tauri/vendor`) | MIT or Apache-2.0 | Tells a screen reader what is in the native interface's window. |
| `flate2` with `zlib-rs` | MIT or Apache-2.0; Zlib | Packing the older undo steps of the native interface in memory. |
| `cfb` (Matthew D. Steele) | MIT | Reading the storage inside `.aaf` files. It was already part of the program through Tauri. |
| `zip` | MIT | Reading zip downloads of recordings, and writing and reading settings backups. |
| `vst3` (bindings generated from the VST 3 SDK headers) and `com-scrape-types` | MIT or Apache-2.0 | Hosting VST3 plug-ins, in a separate process (`src-tauri/plughost`). The VST 3 SDK itself is MIT licensed by Steinberg (since 2025). VST is a trademark of Steinberg Media Technologies GmbH; we do not use the VST logo. VST2 is not supported (its SDK is no longer licensed). |
| `clap-sys` (micahrj, Copyright (c) Micah Johnston) | MIT or Apache-2.0 | The C types of the CLAP plug-in standard, for hosting CLAP plug-ins in the same separate process. CLAP itself is MIT licensed by its authors. |
| `interprocess`, with `doctest-file`, `recvmsg` and `widestring` | `interprocess`, `doctest-file` and `recvmsg` 0BSD (`interprocess` is 0BSD or Apache-2.0); `widestring` MIT or Apache-2.0 | The local pipe (a named pipe on Windows, a Unix socket elsewhere) that the assistant bridge listens on. It is not a network port. Licences read from crates.io on 2026-12-15. |
| `libloading` | ISC | Loading a plug-in's library inside the plug-in host process. |
| `windows-sys` (Windows only, plug-in host) | MIT or Apache-2.0 | The window a plug-in draws its own controls in. |
| Symphonia | MPL-2.0 | Decoding WAV, AIFF, FLAC, MP2, MP3, AAC, ALAC, Ogg Vorbis, ADPCM and CAF (the CAF reader is the symphonia-format-caf crate, also MPL-2.0). |
| `nnnoiseless` (RNNoise, Xiph.Org) | BSD-3-Clause, including the trained model weights | Speech Denoiser: removes background noise from speech. The notice is reproduced in `docs/THIRD-PARTY-nnnoiseless.md`; the license forbids using Xiph.Org's name to endorse the app. Compatible with the app's GPL-3.0-or-later. |
| `deep-filter-rt` (DeepFilterNet3, Hendrik Schröter), with `tract` | MIT or Apache-2.0, including the trained model weights | Speech Denoiser (High Quality): removes harder background noise from speech. Pure Rust, the model is built in, nothing is downloaded. The notice is reproduced in `docs/THIRD-PARTY-deepfilternet.md`. Compatible with the app's GPL-3.0-or-later. |
| `windows` (Windows only) | MIT or Apache-2.0 | Calls the AAC encoder built into Windows (Media Foundation) for M4A export. No AAC encoder is bundled; the operating system provides it. |
| `craft-video`, with `craft-media` (optional, `pure-video` feature) | MIT OR Apache-2.0 | ArtCraft's pure-Rust H.264, H.265, VP9 and AV1 decoders (clean-room; no `unsafe`), pinned to one commit. They decode video pictures inside the program when Settings > Video > Use the built-in video decoder first is ticked, and by themselves when the system has no decoder for a video. Included in release builds. The patent question is in `docs/codecs.md`. |
| `craft-audio` (optional, `pure-he-aac` feature only; ArtCraft `craft-libs`, same revision as `craft-video`) | MIT OR Apache-2.0 | A clean-room pure-Rust AAC decoder with the SBR tool, used to rebuild the high band of HE-AAC files (HE-AAC v1; parametric stereo is not decoded). Off in release builds until the AAC patent opinion is in. See `docs/codecs.md`. |
| `craft-sf2` (ArtCraft `craft-libs`, same revision as `craft-video`) | MIT OR Apache-2.0 | A SoundFont 2 reader (`src-tauri/src/soundfont.rs`): lists a font's presets and checks that it can sound. Nothing plays it yet. |
| `craft-captions`, with `craft-time`, `craft-timeline`, `craft-xml` (ArtCraft `craft-libs`, same revision as `craft-video`), and `quick-xml` | MIT OR Apache-2.0 (craft-libs crates); MIT (quick-xml) | Reads and writes caption files: SRT, WebVTT, TTML and more (`src-tauri/src/captions.rs`). Today it reads the chapter file the Publish Package writes, as a check, and nothing in the program makes cues from speech yet. |
| `demucs-core` (demucs-rs by nikhilunni, pinned to one revision), with `burn` and `wgpu` | Apache-2.0 (demucs-core); MIT or Apache-2.0 (burn, wgpu) | The Music Remover's separator (`src-tauri/separator`): Hybrid Transformer Demucs inference in Rust on the graphics card. It is a separate program with its own `Cargo.lock`, run one clip at a time. Demucs itself is by Alexandre Défossez, Simon Rouard and colleagues at Meta; its code is MIT. **The trained model file is not included and not downloaded by the app.** The user downloads it by hand. The Demucs authors have said the trained weights are provided for research and are not covered by the MIT licence (their issue 327); a model card elsewhere says MIT. Treat them as research-only. See `docs/decisions.md`, 2026-11-29. |
| `rustfft` (by Allen Welkie and Elliott Mahler) | MIT or Apache-2.0 | The Fourier transform in the Music Remover's MDX-Net engine (`src-tauri/separator`). |
| `winit`, `wgpu`, `pollster`, `bytemuck` (Windows only) | Apache-2.0 (winit, pollster); MIT or Apache-2.0 (wgpu); Zlib, Apache-2.0 or MIT (bytemuck) | The experimental native Waveform surface (`src-tauri/src/native_wave_surface.rs`): a child window drawn on the graphics card. Off by default (Edit > Settings > General). |
| UVR MDX-Net model, `UVR-MDX-NET-Voc_FT` (Ultimate Vocal Remover, by Anjok07 and aufr33; MDX-Net design by Kuielab and Woosung Choi) | UVR code: MIT. No separate licence is stated for the trained model; its training data is not stated. | The second engine of the Music Remover. The network is written in Rust in `src-tauri/separator/src/mdx.rs` and reads the model's weights from its ONNX file with our own reader (`onnx.rs`); no ONNX runtime is used. UVR asks that users of its models credit UVR and its developers: this line is that credit. The licence that decides whether the model may be bundled is that of the program that runs it (decided by the project lead, 2026-12-05). Not yet bundled; see `docs/decisions.md`. |
| `filmcraft-aac` and `filmcraft-bitstream` (optional, `pure-aac` feature only) | MIT OR Apache-2.0 | A pure-Rust AAC-LC encoder (clean-room, from ISO/IEC 14496-3; no `unsafe`) used instead of the Windows system encoder when the program is built with `--features pure-aac`. Off in release builds. See `docs/codecs.md`, including the patent note. |
| Other MPL-2.0 crates (`cssparser`, `selectors` and their helpers, pulled in through Tauri's `tauri-utils`) | MPL-2.0 | Used unmodified. MPL-2.0 applies to those files only and is compatible with GPL-3.0-or-later. |
| `webpki-root-certs` | CDLA-Permissive-2.0 | Root certificate data pulled in through Tauri's HTTP client (`reqwest`), which the Check for Updates feature uses. Data license; permissive. The program's own code makes no other network calls (see `PRIVACY.md`). |
| `rusqlite` (bundles SQLite) | MIT; SQLite is public domain | Reading `.aup3` and `.aup4` project files, which are SQLite databases, read-only. The project document decoder is our own, written from the structure of sample files. |
