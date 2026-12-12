// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reading the sound of a media file through the decoders built into the operating system.
//!
//! The app's own decoder cannot read AVI or WMV. On Windows, Media Foundation can, along with
//! the audio formats inside them (WMA, MP3, AC-3 where the system has it, PCM and others). The
//! sound comes back as 16-bit interleaved samples and the app writes it out as a WAV copy.
//!
//! This is its own small crate because talking to the system needs `unsafe` calls, and the app
//! crate forbids `unsafe` everywhere. Other systems: `read_audio` returns an error that says so.

use std::path::Path;

/// True where this build can read these files.
pub const AVAILABLE: bool = cfg!(windows);

/// Why it is not available here, for the error message.
pub const UNAVAILABLE: &str =
    "Opening AVI and WMV files uses the decoders built into Windows. On this system, convert the file to MP4 or MKV first.";

/// The sound's format, known before the first samples arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub rate: u32,
    pub channels: u16,
}

/// Decodes the first audio stream of `path`. `start` is called once with the format, then
/// `write` with each block of interleaved 16-bit samples, in order. Returns the number of
/// frames (samples per channel) delivered.
pub fn read_audio(
    path: &Path,
    start: impl FnOnce(Format) -> Result<(), String>,
    write: impl FnMut(&[i16]) -> Result<(), String>,
) -> Result<u64, String> {
    imp::read_audio(path, start, write)
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn read_audio(
        _path: &Path,
        _start: impl FnOnce(Format) -> Result<(), String>,
        _write: impl FnMut(&[i16]) -> Result<(), String>,
    ) -> Result<u64, String> {
        Err(UNAVAILABLE.into())
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Media::MediaFoundation::{
        IMFAttributes, IMFMediaType, IMFSample, IMFSourceReader, MFAudioFormat_PCM,
        MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio, MFShutdown, MFStartup,
        MFSTARTUP_LITE, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_NUM_CHANNELS,
        MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_VERSION,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    /// MF_SOURCE_READER_FIRST_AUDIO_STREAM and MF_SOURCE_READER_ALL_STREAMS.
    const FIRST_AUDIO_STREAM: u32 = 0xFFFF_FFFD;
    const ALL_STREAMS: u32 = 0xFFFF_FFFE;
    /// MF_SOURCE_READERF_ENDOFSTREAM.
    const END_OF_STREAM: u32 = 0x2;

    fn err(what: &str, e: windows::core::Error) -> String {
        format!("Windows decoder ({what}): {e}")
    }

    /// Starts Media Foundation (and COM if needed) and shuts them down again on drop.
    struct Session {
        com: bool,
    }

    impl Session {
        fn start() -> Result<Self, String> {
            unsafe {
                // Fine if COM is already set up on this thread in either mode.
                let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_LITE) {
                    if com {
                        CoUninitialize();
                    }
                    return Err(err("start", e));
                }
                Ok(Self { com })
            }
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
                if self.com {
                    CoUninitialize();
                }
            }
        }
    }

    fn pcm_request() -> Result<IMFMediaType, String> {
        unsafe {
            let t = MFCreateMediaType().map_err(|e| err("media type", e))?;
            let a: &IMFAttributes = &t;
            let guid = |k: &GUID, v: &GUID| a.SetGUID(k, v).map_err(|e| err("media type", e));
            guid(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            guid(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
            a.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)
                .map_err(|e| err("media type", e))?;
            Ok(t)
        }
    }

    fn open(path: &Path) -> Result<IMFSourceReader, String> {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), None::<&IMFAttributes>)
                .map_err(|e| err("open the file", e))
        }
    }

    pub fn read_audio(
        path: &Path,
        start: impl FnOnce(Format) -> Result<(), String>,
        mut write: impl FnMut(&[i16]) -> Result<(), String>,
    ) -> Result<u64, String> {
        let _session = Session::start()?;
        let reader = open(path)?;
        unsafe {
            reader
                .SetStreamSelection(ALL_STREAMS, false)
                .map_err(|e| err("select streams", e))?;
            reader
                .SetStreamSelection(FIRST_AUDIO_STREAM, true)
                .map_err(|_| "This file has no sound the system can read.".to_string())?;
            // Ask for 16-bit PCM; the system puts a decoder in front of whatever the file holds.
            reader
                .SetCurrentMediaType(FIRST_AUDIO_STREAM, None, &pcm_request()?)
                .map_err(|e| err("this sound format is not supported", e))?;
            let got = reader
                .GetCurrentMediaType(FIRST_AUDIO_STREAM)
                .map_err(|e| err("format", e))?;
            let a: &IMFAttributes = &got;
            let rate = a
                .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                .map_err(|e| err("sample rate", e))?;
            let channels = a
                .GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)
                .map_err(|e| err("channels", e))? as u16;
            if rate == 0 || channels == 0 {
                return Err("The sound in this file has no usable format.".into());
            }
            start(Format { rate, channels })?;

            let mut frames = 0u64;
            let mut block: Vec<i16> = Vec::new();
            loop {
                let mut flags = 0u32;
                let mut sample: Option<IMFSample> = None;
                reader
                    .ReadSample(
                        FIRST_AUDIO_STREAM,
                        0,
                        None,
                        Some(&mut flags),
                        None,
                        Some(&mut sample),
                    )
                    .map_err(|e| err("read", e))?;
                if let Some(s) = sample {
                    let buf = s
                        .ConvertToContiguousBuffer()
                        .map_err(|e| err("buffer", e))?;
                    let mut ptr: *mut u8 = std::ptr::null_mut();
                    let mut len = 0u32;
                    buf.Lock(&mut ptr, None, Some(&mut len))
                        .map_err(|e| err("buffer", e))?;
                    block.clear();
                    if !ptr.is_null() {
                        let bytes = std::slice::from_raw_parts(ptr, len as usize);
                        block.extend(
                            bytes
                                .as_chunks::<2>()
                                .0
                                .iter()
                                .map(|b| i16::from_le_bytes(*b)),
                        );
                    }
                    buf.Unlock().map_err(|e| err("buffer", e))?;
                    // Whole frames only, so the channels stay lined up.
                    let whole = block.len() - block.len() % usize::from(channels);
                    if whole > 0 {
                        write(&block[..whole])?;
                        frames += (whole / usize::from(channels)) as u64;
                    }
                }
                if flags & END_OF_STREAM != 0 {
                    break;
                }
            }
            Ok(frames)
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn other_systems_say_why_not() {
        let r = read_audio(Path::new("a.avi"), |_| Ok(()), |_| Ok(()));
        assert_eq!(r.unwrap_err(), UNAVAILABLE);
        assert!(!AVAILABLE);
    }
}
