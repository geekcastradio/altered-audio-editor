// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reads details from an ASIO driver (real channel names, sample rates, buffer sizes, latency),
//! sets its sample rate and opens its own control panel.
//!
//! This is its own small crate because talking to a driver needs `unsafe` calls, and the app crate
//! forbids `unsafe` everywhere. It never plays or records: audio still runs through the audio
//! library, so nothing that works today depends on this crate. Every call can fail or be refused
//! without touching playback.
//!
//! How it stays safe around drivers:
//! - One short-lived worker thread per request. It starts its own apartment, loads the driver,
//!   asks, releases the driver and ends.
//! - A watchdog: the caller waits a limited time. A driver that does not answer is left alone on
//!   its thread (never killed, never released from another thread), and later requests are
//!   refused until the app restarts, so a stuck driver cannot stall anything else.
//! - Only a driver the registry lists is loaded.
//!
//! The driver interface is the public ASIO one (a COM object whose method order has been fixed
//! since ASIO 2.0). The layout below was written from that published interface description. The
//! study of another open-source project's approach is credited in `ATTRIBUTION.md`.
//!
//! 64-bit Windows only. Elsewhere every call returns an error that says so.

/// What a driver reported about itself.
#[derive(Debug, Clone, PartialEq)]
pub struct DriverDetails {
    pub name: String,
    pub version: i32,
    /// One name per input channel, as the driver spells them.
    pub inputs: Vec<String>,
    /// One name per output channel.
    pub outputs: Vec<String>,
    /// The common rates this driver accepts.
    pub rates: Vec<u32>,
    /// The rate it runs at now.
    pub rate: Option<u32>,
    /// Smallest, largest and preferred buffer, in frames.
    pub buffer: Option<(i32, i32, i32)>,
    /// Input and output latency in frames, as reported before any stream is open.
    pub latency: Option<(i32, i32)>,
}

/// Rates asked about, in the order they are listed.
pub const PROBE_RATES: [u32; 7] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 32_000];

/// A fixed 32-byte driver string up to its first zero, with the junk some drivers leave removed.
pub fn clean_name(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let text: String = raw[..end]
        .iter()
        .map(|&b| {
            if (32..127).contains(&b) {
                b as char
            } else {
                '?'
            }
        })
        .collect();
    text.trim().to_string()
}

/// `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}` as the registry spells it.
pub fn parse_guid(text: &str) -> Option<[u8; 16]> {
    let t = text.trim().trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = t.split('-').collect();
    if parts.len() != 5
        || [8, 4, 4, 4, 12]
            .iter()
            .zip(&parts)
            .any(|(n, p)| p.len() != *n)
    {
        return None;
    }
    let mut out = [0u8; 16];
    let d1 = u32::from_str_radix(parts[0], 16).ok()?;
    let d2 = u16::from_str_radix(parts[1], 16).ok()?;
    let d3 = u16::from_str_radix(parts[2], 16).ok()?;
    out[0..4].copy_from_slice(&d1.to_le_bytes());
    out[4..6].copy_from_slice(&d2.to_le_bytes());
    out[6..8].copy_from_slice(&d3.to_le_bytes());
    let tail = format!("{}{}", parts[3], parts[4]);
    for i in 0..8 {
        out[8 + i] = u8::from_str_radix(&tail[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// The `CLSID` value out of `reg query` output.
pub fn clsid_from_reg(output: &str) -> Option<String> {
    output.lines().find_map(|l| {
        let l = l.trim();
        let rest = l.strip_prefix("CLSID")?;
        let at = rest.find('{')?;
        Some(rest[at..].trim().to_string())
    })
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod win;
#[cfg(all(windows, target_pointer_width = "64"))]
pub use win::{details, open_control_panel, set_sample_rate};

#[cfg(not(all(windows, target_pointer_width = "64")))]
const ONLY_WINDOWS: &str = "ASIO drivers are only on Windows.";

#[cfg(not(all(windows, target_pointer_width = "64")))]
pub fn details(_driver: &str) -> Result<DriverDetails, String> {
    Err(ONLY_WINDOWS.into())
}

#[cfg(not(all(windows, target_pointer_width = "64")))]
pub fn open_control_panel(_driver: &str) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

#[cfg(not(all(windows, target_pointer_width = "64")))]
pub fn set_sample_rate(_driver: &str, _rate: u32) -> Result<u32, String> {
    Err(ONLY_WINDOWS.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_strings_stop_at_the_zero_and_lose_junk() {
        let mut raw = [0u8; 32];
        raw[..9].copy_from_slice(b"Analog In");
        raw[10] = 0xff;
        assert_eq!(clean_name(&raw), "Analog In");
        assert_eq!(clean_name(b"  Mic 1 \0\0"), "Mic 1");
        assert_eq!(clean_name(&[0xe9, b'a']), "?a");
    }

    #[test]
    fn registry_guids_parse_in_the_com_byte_order() {
        let g = parse_guid("{0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9}").unwrap();
        assert_eq!(&g[0..4], &[0x3d, 0x2c, 0x1b, 0x0a]);
        assert_eq!(&g[4..6], &[0x5f, 0x4e]);
        assert_eq!(&g[6..8], &[0x71, 0x60]);
        assert_eq!(&g[8..], &[0x82, 0x93, 0xa4, 0xb5, 0xc6, 0xd7, 0xe8, 0xf9]);
        assert!(parse_guid("not a guid").is_none());
        assert!(parse_guid("{0A1B2C3D-4E5F-6071-8293}").is_none());
    }

    #[test]
    fn the_clsid_is_found_in_reg_output() {
        let out = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\ASIO\\Test\r\n    CLSID    REG_SZ    {0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9}\r\n    Description    REG_SZ    Test\r\n";
        assert_eq!(
            clsid_from_reg(out).as_deref(),
            Some("{0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9}")
        );
        assert_eq!(clsid_from_reg("    Description    REG_SZ    x"), None);
    }

    #[cfg(not(all(windows, target_pointer_width = "64")))]
    #[test]
    fn other_systems_say_so() {
        assert!(details("x").is_err());
        assert!(open_control_panel("x").is_err());
        assert!(set_sample_rate("x", 48_000).is_err());
    }
}
