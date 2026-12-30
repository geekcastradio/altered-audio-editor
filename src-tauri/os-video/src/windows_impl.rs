// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video through Media Foundation's source reader.
//!
//! The reader opens the file, picks the first video stream and hands back
//! pictures as 32-bit color (it runs the decoder's own color conversion).
//! A seek goes to the key frame before the time and decodes forward, so a
//! file with far-apart key frames takes longer to land on a picture.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Multithread, ID3D11Texture2D,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC,
};
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFAttributes, IMFDXGIBuffer, IMFDXGIDeviceManager, IMFMediaBuffer, IMFMediaType,
    IMFSample, IMFSourceReader, MFCreateAttributes, MFCreateDXGIDeviceManager, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Video, MFShutdown, MFStartup, MFVideoFormat_NV12,
    MFVideoFormat_RGB32, MFSTARTUP_LITE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE, MF_MT_VIDEO_NOMINAL_RANGE,
    MF_MT_VIDEO_ROTATION, MF_MT_YUV_MATRIX, MF_PD_DURATION,
    MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SOURCE_READER_D3D_MANAGER,
    MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
    MF_VERSION,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use super::{Backend, How, Planes, RawFrame, VideoInfo};

/// The source reader's names for "the first video stream", "the first audio
/// stream", "every stream" and "the file itself".
const FIRST_VIDEO: u32 = 0xFFFF_FFFC;
const FIRST_AUDIO: u32 = 0xFFFF_FFFD;
const ALL_STREAMS: u32 = 0xFFFF_FFFE;
const MEDIA_SOURCE: u32 = 0xFFFF_FFFF;
/// Stream flags from a read: an error, and the end of the stream.
const FLAG_ERROR: u32 = 0x1;
const FLAG_END: u32 = 0x2;
/// The pictures have another shape in memory from here on.
const FLAG_NEW_TYPE: u32 = 0x20;

/// Most pictures decoded and thrown away to land on one time after a seek.
const MAX_DECODE: usize = 1500;

fn err(what: &str, e: windows::core::Error) -> String {
    super::explain(what, e.code().0 as u32, &e.to_string())
}

/// Media Foundation and COM started for this thread; stopped when dropped.
struct Mf {
    com: bool,
}

impl Mf {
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

impl Drop for Mf {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

/// A graphics card for Media Foundation to decode on. Without one its own decoders use the
/// processor, whatever else they are asked for.
unsafe fn card() -> Result<IMFDXGIDeviceManager, String> {
    let mut device: Option<ID3D11Device> = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        None,
    )
    .map_err(|e| err("graphics card", e))?;
    let device = device.ok_or("Video: no graphics card.")?;
    // The decoder works on threads of its own.
    let threads: ID3D11Multithread = device.cast().map_err(|e| err("graphics card", e))?;
    let _ = threads.SetMultithreadProtected(true);
    let mut token = 0u32;
    let mut manager: Option<IMFDXGIDeviceManager> = None;
    MFCreateDXGIDeviceManager(&mut token, &mut manager).map_err(|e| err("graphics card", e))?;
    let manager = manager.ok_or("Video: no graphics card.")?;
    manager
        .ResetDevice(&device, token)
        .map_err(|e| err("graphics card", e))?;
    Ok(manager)
}

/// How many rows the first plane has when the picture is on the graphics card; the card may round
/// it up past what the media type says. None for one in ordinary memory.
unsafe fn rows_on_card(buf: &IMFMediaBuffer) -> Option<u32> {
    let on_card: IMFDXGIBuffer = buf.cast().ok()?;
    let mut texture: Option<ID3D11Texture2D> = None;
    let to: *mut Option<ID3D11Texture2D> = &mut texture;
    on_card.GetResource(&ID3D11Texture2D::IID, to.cast()).ok()?;
    let mut about = D3D11_TEXTURE2D_DESC::default();
    texture?.GetDesc(&mut about);
    Some(about.Height)
}

/// How a picture lies in memory when it comes as the decoder made it (NV12): a plane of light, and
/// under it one of blue and red differences.
#[derive(Clone, Copy, Debug)]
struct Shape {
    /// The rows of the first plane, some of them maybe outside the picture (1088 for 1080).
    rows: u32,
    /// Bytes to a row where the buffer does not say.
    pitch: u32,
    /// Where the picture starts in it, and its size.
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    hd: bool,
    full_range: bool,
}

impl Shape {
    /// What a media type says of its pictures.
    unsafe fn of(t: &IMFMediaType) -> Result<Self, String> {
        let a: &IMFAttributes = t;
        let size = a.GetUINT64(&MF_MT_FRAME_SIZE).map_err(|e| err("size", e))?;
        let (wide, rows) = ((size >> 32) as u32, size as u32);
        let mut s = Self {
            rows,
            pitch: a
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .map_or(wide, |v| (v as i32).unsigned_abs()),
            left: 0,
            top: 0,
            width: wide,
            height: rows,
            // 1 is BT.709 and 2 is BT.601. When it does not say, by the size.
            hd: match a.GetUINT32(&MF_MT_YUV_MATRIX) {
                Ok(1) => true,
                Ok(2) => false,
                _ => rows >= 720,
            },
            full_range: a.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE) == Ok(1),
        };
        // The part that is shown: two offsets (a fraction and a whole number each), then a size.
        let mut b = [0u8; 16];
        if a.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut b, None)
            .is_ok()
        {
            let whole = |i: usize| u32::from(u16::from_le_bytes([b[i], b[i + 1]]));
            let long = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
            let (left, top, w, h) = (whole(2), whole(6), long(8), long(12));
            let inside = left.checked_add(w).is_some_and(|x| x <= wide)
                && top.checked_add(h).is_some_and(|y| y <= rows);
            if w > 0 && h > 0 && inside {
                // The color plane has one row and column for two.
                (s.left, s.top, s.width, s.height) = (left & !1, top & !1, w, h);
            }
        }
        if s.width == 0 || s.height == 0 {
            return Err("Video: the picture has no size.".into());
        }
        Ok(s)
    }

    /// Leaves out a decoder's padding where its own media type does not say there is any: the
    /// file's size is a little smaller than what came.
    fn trim_to(&mut self, file: Option<(u32, u32)>) {
        let Some((w, h)) = file else { return };
        let padded = |all: u32, part: u32| part <= all && all - part < 64;
        if self.left == 0 && self.top == 0 && padded(self.width, w) && padded(self.height, h) {
            (self.width, self.height) = (w, h);
        }
    }
}

pub struct Decoder {
    reader: IMFSourceReader,
    width: u32,
    height: u32,
    /// Bytes per row as the media type reports it; negative means bottom row first.
    stride: i32,
    /// One frame in 100-nanosecond units.
    frame_len: i64,
    /// Clockwise quarter turns that stand the picture upright.
    turns: u32,
    /// Set when pictures come as the decoder made them.
    shape: std::cell::Cell<Option<Shape>>,
    // Last, so it is dropped after the reader.
    _mf: Mf,
}

impl Decoder {
    /// The next decoded picture and its time (100 ns units), or None at the end.
    unsafe fn read(&self) -> Result<Option<(IMFSample, i64)>, String> {
        // A read can come back with no picture (a gap marker); ask again.
        for _ in 0..64 {
            let mut flags = 0u32;
            let mut at = 0i64;
            let mut sample: Option<IMFSample> = None;
            self.reader
                .ReadSample(
                    FIRST_VIDEO,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut at),
                    Some(&mut sample),
                )
                .map_err(|e| err("read", e))?;
            if flags & FLAG_ERROR != 0 {
                return Err("Video: the decoder reported an error.".into());
            }
            if flags & FLAG_NEW_TYPE != 0 && self.shape.get().is_some() {
                let now = self
                    .reader
                    .GetCurrentMediaType(FIRST_VIDEO)
                    .map_err(|e| err("format", e))?;
                let mut s = Shape::of(&now)?;
                // The file keeps its size: only the padding can have changed.
                s.trim_to(Some((self.width, self.height)));
                self.shape.set(Some(s));
            }
            if let Some(s) = sample {
                return Ok(Some((s, at)));
            }
            if flags & FLAG_END != 0 {
                return Ok(None);
            }
        }
        Ok(None)
    }

    /// Copies a decoded sample into rows of our own, top row first.
    unsafe fn raw(&self, sample: &IMFSample, at: i64) -> Result<RawFrame, String> {
        if let Some(shape) = self.shape.get() {
            return self.planes(sample, at, shape);
        }
        let w = self.width as usize;
        let h = self.height as usize;
        let row = w * 4;
        let buf = sample
            .ConvertToContiguousBuffer()
            .map_err(|e| err("buffer", e))?;
        let mut bgra = vec![0u8; row * h];
        if let Ok(b2) = buf.cast::<IMF2DBuffer>() {
            // The 2D lock gives the top row and a signed pitch, whichever way the rows run.
            let mut scan0: *mut u8 = std::ptr::null_mut();
            let mut pitch = 0i32;
            b2.Lock2D(&mut scan0, &mut pitch)
                .map_err(|e| err("buffer", e))?;
            for y in 0..h {
                let src = scan0.offset(y as isize * pitch as isize);
                std::ptr::copy_nonoverlapping(src, bgra.as_mut_ptr().add(y * row), row);
            }
            b2.Unlock2D().map_err(|e| err("buffer", e))?;
        } else {
            let mut ptr: *mut u8 = std::ptr::null_mut();
            buf.Lock(&mut ptr, None, None)
                .map_err(|e| err("buffer", e))?;
            let pitch = self.stride.unsigned_abs() as usize;
            for y in 0..h {
                // A negative stride means the bottom row comes first in memory.
                let from = if self.stride < 0 { h - 1 - y } else { y };
                std::ptr::copy_nonoverlapping(
                    ptr.add(from * pitch),
                    bgra.as_mut_ptr().add(y * row),
                    row,
                );
            }
            buf.Unlock().map_err(|e| err("buffer", e))?;
        }
        Ok(RawFrame {
            width: self.width,
            height: self.height,
            stride: row,
            bgra,
            time: at as f64 / 10_000_000.0,
            planes: None,
        })
    }

    /// Copies a decoded sample's two planes, only the part that is shown.
    unsafe fn planes(&self, sample: &IMFSample, at: i64, s: Shape) -> Result<RawFrame, String> {
        let buf = sample
            .ConvertToContiguousBuffer()
            .map_err(|e| err("buffer", e))?;
        // The card's own height says where the colors start, and that the rows are all there.
        let card_rows = rows_on_card(&buf);
        let s = Shape {
            rows: card_rows.unwrap_or(s.rows),
            ..s
        };
        if s.rows % 2 != 0 || s.rows < s.top + s.height {
            return Err("Video: the picture is smaller than it says.".into());
        }
        let long = buf.GetCurrentLength().map_err(|e| err("buffer", e))? as usize;
        let two = buf.cast::<IMF2DBuffer>().ok();
        let mut top: *mut u8 = std::ptr::null_mut();
        let mut pitch = s.pitch as i32;
        match &two {
            Some(b) => b.Lock2D(&mut top, &mut pitch),
            None => buf.Lock(&mut top, None, None),
        }
        .map_err(|e| err("buffer", e))?;
        // A plain buffer has its padding counted in its length; the other kind has not.
        let row = if two.is_some() {
            s.left + s.width
        } else {
            s.pitch
        };
        let have = match card_rows {
            Some(rows) => rows as usize * 3 / 2,
            None => long / row.max(1) as usize,
        };
        let made = copy_planes(top, pitch, have, s);
        match &two {
            Some(b) => b.Unlock2D(),
            None => buf.Unlock(),
        }
        .map_err(|e| err("buffer", e))?;
        let (y, uv) = made?;
        Ok(RawFrame {
            width: s.width,
            height: s.height,
            stride: 0,
            bgra: Vec::new(),
            time: at as f64 / 10_000_000.0,
            planes: Some(Planes {
                width: s.width,
                height: s.height,
                y,
                uv,
                hd: s.hd,
                full_range: s.full_range,
                turns: 0,
            }),
        })
    }
}

/// The two planes at `top`, rows `pitch` apart. `have` is how many rows the buffer has, so one
/// smaller than its size says is refused, not read past.
unsafe fn copy_planes(
    top: *const u8,
    pitch: i32,
    have: usize,
    s: Shape,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let wide = (s.left + s.width) as usize;
    let whole = s.rows as usize * 3 / 2;
    if top.is_null() || (pitch as i64) < wide as i64 || have < whole {
        return Err("Video: the picture is smaller than it says.".into());
    }
    let pitch = pitch as usize;
    let (w, h) = (s.width as usize, s.height as usize);
    let (left, first) = (s.left as usize, s.top as usize);
    let mut y = Vec::with_capacity(w * h);
    for row in first..first + h {
        y.extend_from_slice(std::slice::from_raw_parts(top.add(row * pitch + left), w));
    }
    let colors = top.add(s.rows as usize * pitch);
    let cw = w.div_ceil(2) * 2;
    let mut uv = Vec::with_capacity(cw * h.div_ceil(2));
    for row in first / 2..first / 2 + h.div_ceil(2) {
        uv.extend_from_slice(std::slice::from_raw_parts(
            colors.add(row * pitch + left),
            cw,
        ));
    }
    Ok((y, uv))
}

/// Who makes the pictures when they come as decoded.
#[derive(Clone, Copy, PartialEq)]
enum Made {
    /// The decoder alone, so nothing scales or blends them on the way.
    ByDecoder,
    /// With Windows' video processor after it, for what the decoder gives in another format
    /// (10-bit video).
    ByProcessor,
}

impl Backend for Decoder {
    fn open(path: &Path, how: How) -> Result<(Self, VideoInfo), String> {
        if how.hardware && how.planes {
            if let Ok(d) = Self::open_as(path, how, Made::ByDecoder) {
                return Ok(d);
            }
        }
        Self::open_as(path, how, Made::ByProcessor)
    }

    fn frame_at(&mut self, seconds: f64) -> Result<RawFrame, String> {
        self.picture_at(seconds)
    }

    fn next_frame(&mut self) -> Result<Option<RawFrame>, String> {
        unsafe {
            match self.read()? {
                Some((s, at)) => self.raw(&s, at).map(Some),
                None => Ok(None),
            }
        }
    }

    fn quarter_turns(&self) -> u32 {
        self.turns
    }
}

/// The size the file gives its first video stream.
unsafe fn size_in_file(reader: &IMFSourceReader) -> Option<(u32, u32)> {
    let t = reader.GetNativeMediaType(FIRST_VIDEO, 0).ok()?;
    let a: &IMFAttributes = &t;
    let size = a.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
    Some(((size >> 32) as u32, size as u32)).filter(|(w, h)| *w > 0 && *h > 0)
}

impl Decoder {
    fn open_as(path: &Path, how: How, made: Made) -> Result<(Self, VideoInfo), String> {
        let mf = Mf::start()?;
        unsafe {
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            // Let the reader convert the picture to plain color for us.
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 3).map_err(|e| err("settings", e))?;
            let attrs = attrs.ok_or("Video: could not make settings.")?;
            // Decoding on the graphics card goes with pictures as decoded: the Rust interface's
            // new way. The card then also makes any change of format. The older way stays as it was.
            if how.hardware && how.planes {
                attrs
                    .SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &card()?)
                    .map_err(|e| err("graphics card", e))?;
                if made == Made::ByProcessor {
                    attrs
                        .SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)
                        .map_err(|e| err("settings", e))?;
                }
            } else {
                attrs
                    .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
                    .map_err(|e| err("settings", e))?;
            }
            if how.hardware {
                // Without this the reader decodes on the CPU only.
                attrs
                    .SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)
                    .map_err(|e| err("settings", e))?;
            }
            let reader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), &attrs)
                .map_err(|e| err("open", e))?;
            reader
                .SetStreamSelection(ALL_STREAMS, false)
                .map_err(|e| err("streams", e))?;
            reader
                .SetStreamSelection(FIRST_VIDEO, true)
                .map_err(|e| err("streams", e))?;
            let want = MFCreateMediaType().map_err(|e| err("format", e))?;
            let a: &IMFAttributes = &want;
            a.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|e| err("format", e))?;
            // As the decoder makes it when that is asked for and can be had, else as colors.
            let mut planes = how.planes;
            if planes {
                a.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
                    .map_err(|e| err("format", e))?;
                // The processor would stretch the picture over the decoder's padded rows and columns,
                // which softens it, and say no more of its size: it is told the size to make.
                let size = size_in_file(&reader)
                    .filter(|(w, h)| made == Made::ByProcessor && w % 2 == 0 && h % 2 == 0);
                if let Some((w, h)) = size.filter(|_| how.hardware) {
                    let size = u64::from(w) << 32 | u64::from(h);
                    a.SetUINT64(&MF_MT_FRAME_SIZE, size)
                        .map_err(|e| err("format", e))?;
                    planes = reader.SetCurrentMediaType(FIRST_VIDEO, None, &want).is_ok();
                    if !planes {
                        a.DeleteItem(&MF_MT_FRAME_SIZE)
                            .map_err(|e| err("format", e))?;
                    }
                }
                planes = size.is_some_and(|_| how.hardware && planes)
                    || reader.SetCurrentMediaType(FIRST_VIDEO, None, &want).is_ok();
            }
            if !planes && made == Made::ByDecoder {
                return Err("Video: the decoder makes another kind of picture.".into());
            }
            if !planes {
                a.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                    .map_err(|e| err("format", e))?;
                reader
                    .SetCurrentMediaType(FIRST_VIDEO, None, &want)
                    .map_err(|e| err("format", e))?;
            }
            let got = reader
                .GetCurrentMediaType(FIRST_VIDEO)
                .map_err(|e| err("format", e))?;
            let g: &IMFAttributes = &got;
            let size = g.GetUINT64(&MF_MT_FRAME_SIZE).map_err(|e| err("size", e))?;
            let (mut width, mut height) = ((size >> 32) as u32, size as u32);
            let mut shape = None;
            if planes {
                let mut s = Shape::of(&got)?;
                if made == Made::ByDecoder {
                    s.trim_to(size_in_file(&reader));
                }
                // Rows and columns come in twos in this kind of picture.
                if s.rows % 2 != 0 || s.pitch % 2 != 0 {
                    return Err("Video: a picture of an odd size.".into());
                }
                (width, height) = (s.width, s.height);
                shape = Some(s);
            }
            if width == 0 || height == 0 {
                return Err("Video: the picture has no size.".into());
            }
            // The file's own frame rate first: the converted type can carry a different one for
            // some files (a tester saw 12.5 where the file is 25). Both are fractions in a u64.
            let native_rate = reader
                .GetNativeMediaType(FIRST_VIDEO, 0)
                .ok()
                .and_then(|n| {
                    let a: &IMFAttributes = &n;
                    a.GetUINT64(&MF_MT_FRAME_RATE).ok()
                })
                .filter(|r| (*r as u32) > 0 && (*r >> 32) > 0);
            let rate = native_rate.unwrap_or_else(|| g.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
            let fps = if (rate as u32) > 0 {
                f64::from((rate >> 32) as u32) / f64::from(rate as u32)
            } else {
                0.0
            };
            let stride = g
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .map(|v| v as i32)
                .unwrap_or(width as i32 * 4);
            let hns = reader
                .GetPresentationAttribute(MEDIA_SOURCE, &MF_PD_DURATION)
                .ok()
                .and_then(|v: PROPVARIANT| u64::try_from(&v).ok())
                .unwrap_or(0);
            // The rotation the file asks for (phone clips). Media Foundation names it in
            // degrees counterclockwise; flip this if a vertical clip comes out upside down.
            let degrees = reader
                .GetNativeMediaType(FIRST_VIDEO, 0)
                .ok()
                .and_then(|n| {
                    let a: &IMFAttributes = &n;
                    a.GetUINT32(&MF_MT_VIDEO_ROTATION).ok()
                })
                .unwrap_or(0);
            let turns = ((360 - degrees % 360) / 90) % 4;
            let (shown_w, shown_h) = if turns % 2 == 1 {
                (height, width)
            } else {
                (width, height)
            };
            let has_audio = reader.GetNativeMediaType(FIRST_AUDIO, 0).is_ok();
            let codec = reader
                .GetNativeMediaType(FIRST_VIDEO, 0)
                .ok()
                .and_then(|n| {
                    let a: &IMFAttributes = &n;
                    a.GetGUID(&MF_MT_SUBTYPE).ok()
                })
                .map(|g| super::codec_name(g.data1))
                .unwrap_or_default();
            let info = VideoInfo {
                width: shown_w,
                height: shown_h,
                fps,
                duration: hns as f64 / 10_000_000.0,
                has_audio,
                codec,
            };
            let frame_len = if fps > 0.0 {
                (10_000_000.0 / fps) as i64
            } else {
                333_333
            };
            Ok((
                Self {
                    reader,
                    width,
                    height,
                    stride,
                    frame_len,
                    turns,
                    shape: std::cell::Cell::new(shape),
                    _mf: mf,
                },
                info,
            ))
        }
    }

    fn picture_at(&mut self, seconds: f64) -> Result<RawFrame, String> {
        unsafe {
            let target = (seconds.max(0.0) * 10_000_000.0) as i64;
            self.reader
                .SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(target))
                .map_err(|e| err("seek", e))?;
            let slack = self.frame_len / 2;
            let mut last: Option<(IMFSample, i64)> = None;
            for _ in 0..MAX_DECODE {
                match self.read()? {
                    None => break,
                    Some((s, at)) => {
                        let reached = at + slack >= target;
                        last = Some((s, at));
                        if reached {
                            break;
                        }
                    }
                }
            }
            match last {
                Some((s, at)) => self.raw(&s, at),
                None => Err("Video: there is no picture at that time.".into()),
            }
        }
    }
}
