// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The computer's audio inputs, for each track's input picker, plus on
//! Windows each output as a 'System audio' input. Only names and
//! channel counts are read; nothing is opened or recorded.

use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

use crate::engine::record::SYSTEM_AUDIO_PREFIX;
use tauri::async_runtime::spawn_blocking;

#[derive(Debug, Clone, Serialize)]
pub struct AudioInput {
    /// Device name as the system reports it.
    pub name: String,
    /// Input channels on the device.
    pub channels: u16,
    pub is_default: bool,
}

/// An ASIO driver opens for one program at a time, so right after the
/// app starts (an update restarts it while the old copy is still letting
/// go), or after a plug-in that crashed, a lookup can come back empty even
/// though the drivers are installed. In that one case ask again a few
/// times before giving up. The system driver is never retried.
fn retry_if_empty<T>(asio: Option<bool>, mut look: impl FnMut() -> Vec<T>) -> Vec<T> {
    let mut found = look();
    let want = asio.unwrap_or_else(crate::engine::host::asio) && crate::engine::host::ASIO_BUILT;
    if !found.is_empty() || !want || crate::engine::host::asio_drivers().is_empty() {
        return found;
    }
    for _ in 0..4 {
        std::thread::sleep(std::time::Duration::from_millis(400));
        found = look();
        if !found.is_empty() {
            break;
        }
    }
    found
}

/// Keeps the first of any devices that share a name. A pick is stored by
/// name, so twins cannot be told apart, and the pickers key their rows by it.
fn unique_by_name(mut devices: Vec<AudioInput>) -> Vec<AudioInput> {
    let mut seen = std::collections::HashSet::new();
    devices.retain(|d| seen.insert(d.name.clone()));
    devices
}

fn list(asio: Option<bool>) -> Vec<AudioInput> {
    let host = crate::engine::host::host_for(asio.unwrap_or_else(crate::engine::host::asio));
    let default = host
        .default_input_device()
        .and_then(|d| d.description().ok())
        .map(|d| d.name().to_string());
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    let mut out: Vec<AudioInput> = devices
        .filter_map(|d| {
            let name = d.description().ok()?.name().to_string();
            let channels = d.default_input_config().map(|c| c.channels()).unwrap_or(0);
            Some(AudioInput {
                is_default: default.as_deref() == Some(name.as_str()),
                name,
                channels,
            })
        })
        .filter(|d| d.channels > 0)
        .collect();
    out.sort_by_key(|d| (!d.is_default, d.name.to_lowercase()));
    // Windows can record what an output plays, such as a call app.
    if cfg!(windows) {
        if let Ok(outputs) = host.output_devices() {
            let mut sys: Vec<AudioInput> = outputs
                .filter_map(|d| {
                    let name = d.description().ok()?.name().to_string();
                    let channels = d.default_output_config().ok()?.channels();
                    Some(AudioInput {
                        name: format!("{SYSTEM_AUDIO_PREFIX}{name}"),
                        channels,
                        is_default: false,
                    })
                })
                .collect();
            sys.sort_by_key(|d| d.name.to_lowercase());
            out.extend(sys);
        }
    }
    unique_by_name(out)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutput {
    pub name: String,
    pub is_default: bool,
}

fn outputs(asio: Option<bool>) -> Vec<AudioOutput> {
    let host = crate::engine::host::host_for(asio.unwrap_or_else(crate::engine::host::asio));
    let default = host
        .default_output_device()
        .and_then(|d| d.description().ok())
        .map(|d| d.name().to_string());
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    let mut out: Vec<AudioOutput> = devices
        .filter_map(|d| {
            let name = d.description().ok()?.name().to_string();
            d.default_output_config().ok()?;
            Some(AudioOutput {
                is_default: default.as_deref() == Some(name.as_str()),
                name,
            })
        })
        .collect();
    out.sort_by_key(|d| (!d.is_default, d.name.to_lowercase()));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// The speakers and headphones available now, the system default first.
#[tauri::command]
pub async fn audio_outputs(asio: Option<bool>) -> Result<Vec<AudioOutput>, String> {
    spawn_blocking(move || retry_if_empty(asio, || outputs(asio)))
        .await
        .map_err(|e| e.to_string())
}

/// Plays through `name` from the next time playback starts; None (or a
/// name that is not connected) uses the system default.
#[tauri::command]
pub fn set_audio_output(name: Option<String>) {
    crate::engine::output::set_choice(name);
}

/// Which outputs playback uses (from 0): the stereo mix's left and right,
/// and each speaker by name for 3D Space sessions heard on speakers.
#[tauri::command]
pub fn set_output_map(stereo: [u16; 2], speakers: std::collections::HashMap<String, u16>) {
    crate::engine::output::set_map(crate::engine::output::OutputMap { stereo, speakers });
}

/// How many outputs the playback device has.
#[tauri::command]
pub async fn output_channels() -> Result<u16, String> {
    spawn_blocking(crate::engine::output::output_channels)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDriver {
    /// This build can use ASIO.
    pub asio_built: bool,
    /// ASIO is in use now.
    pub asio: bool,
    /// Installed ASIO drivers.
    pub drivers: Vec<String>,
}

/// Which driver is in use, and the ASIO drivers installed.
#[tauri::command]
pub async fn audio_driver() -> Result<AudioDriver, String> {
    spawn_blocking(|| AudioDriver {
        asio_built: crate::engine::host::ASIO_BUILT,
        asio: crate::engine::host::asio(),
        drivers: crate::engine::host::asio_drivers(),
    })
    .await
    .map_err(|e| e.to_string())
}

/// What an ASIO driver says about itself: real channel names, rates, buffer range, latency.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AsioDetails {
    pub name: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub rates: Vec<u32>,
    pub rate: Option<u32>,
    /// Smallest, largest and preferred buffer in frames.
    pub buffer: Option<(i32, i32, i32)>,
    /// Input and output latency in frames, before any stream is open.
    pub latency: Option<(i32, i32)>,
}

/// The driver has to be free, and no driver is read while sound plays.
fn driver_free(
    transport: &crate::engine::transport::Transport,
    preview: &crate::engine::preview::PreviewPlayer,
) -> Result<(), String> {
    if transport.is_playing() || preview.status().playing {
        return Err("Stop playback and recording first. The driver can only be used by one thing at a time.".into());
    }
    Ok(())
}

/// Reads one installed ASIO driver's own details. Nothing is played or recorded, and the
/// driver is let go again right after.
#[tauri::command]
pub async fn asio_details(
    transport: tauri::State<'_, crate::engine::transport::Transport>,
    preview: tauri::State<'_, crate::engine::preview::PreviewPlayer>,
    driver: String,
) -> Result<AsioDetails, String> {
    driver_free(&transport, &preview)?;
    let d = spawn_blocking(move || altered_os_asio::details(&driver))
        .await
        .map_err(|e| e.to_string())??;
    Ok(AsioDetails {
        name: d.name,
        inputs: d.inputs,
        outputs: d.outputs,
        rates: d.rates,
        rate: d.rate,
        buffer: d.buffer,
        latency: d.latency,
    })
}

/// Asks an ASIO driver to run at `rate`. Returns the rate it reports afterwards.
#[tauri::command]
pub async fn asio_set_rate(
    transport: tauri::State<'_, crate::engine::transport::Transport>,
    preview: tauri::State<'_, crate::engine::preview::PreviewPlayer>,
    driver: String,
    rate: u32,
) -> Result<u32, String> {
    driver_free(&transport, &preview)?;
    spawn_blocking(move || altered_os_asio::set_sample_rate(&driver, rate))
        .await
        .map_err(|e| e.to_string())?
}

/// Opens an ASIO driver's own control panel.
#[tauri::command]
pub async fn asio_control_panel(
    transport: tauri::State<'_, crate::engine::transport::Transport>,
    preview: tauri::State<'_, crate::engine::preview::PreviewPlayer>,
    driver: String,
) -> Result<(), String> {
    driver_free(&transport, &preview)?;
    spawn_blocking(move || altered_os_asio::open_control_panel(&driver))
        .await
        .map_err(|e| e.to_string())?
}

/// Uses ASIO (true) or the system driver (false) from the next time
/// playback, recording or a preview starts.
#[tauri::command]
pub fn set_audio_driver(asio: bool) {
    crate::engine::host::set_asio(asio);
}

/// Asks the driver for a buffer of this many frames from the next time playback,
/// recording or a preview starts (0: the driver's own). Experimental.
#[tauri::command]
pub fn set_audio_buffer(frames: u32) {
    crate::engine::host::set_buffer_frames(frames);
}

/// The audio inputs available now. Empty when there are none.
#[tauri::command]
pub async fn audio_inputs(asio: Option<bool>) -> Result<Vec<AudioInput>, String> {
    spawn_blocking(move || retry_if_empty(asio, || list(asio)))
        .await
        .map_err(|e| e.to_string())
}

/// Opens the system's own sound settings, where inputs are set up.
/// Local only: it starts the system settings app, nothing on the web.
#[tauri::command]
pub fn open_sound_settings() -> Result<(), String> {
    use std::process::Command;
    #[cfg(target_os = "windows")]
    let tries: &[(&str, &[&str])] = &[
        ("explorer", &["ms-settings:sound"]),
        ("control", &["mmsys.cpl"]),
    ];
    #[cfg(target_os = "macos")]
    let tries: &[(&str, &[&str])] = &[(
        "open",
        &["x-apple.systempreferences:com.apple.preference.sound"],
    )];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let tries: &[(&str, &[&str])] = &[
        ("pavucontrol", &[]),
        ("gnome-control-center", &["sound"]),
        ("systemsettings", &["kcm_pulseaudio"]),
    ];
    for (cmd, args) in tries {
        if Command::new(cmd).args(*args).spawn().is_ok() {
            return Ok(());
        }
    }
    Err("Could not open the system's sound settings.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_driver_is_looked_up_once() {
        let mut calls = 0;
        let found: Vec<u8> = retry_if_empty(Some(false), || {
            calls += 1;
            Vec::new()
        });
        assert!(found.is_empty());
        assert_eq!(calls, 1);
    }

    fn input(name: &str, channels: u16, is_default: bool) -> AudioInput {
        AudioInput {
            name: name.into(),
            channels,
            is_default,
        }
    }

    #[test]
    fn devices_with_the_same_name_are_listed_once() {
        let found = unique_by_name(vec![
            input("Mic", 2, true),
            input("Line", 2, false),
            input("System audio: Monitor", 2, false),
            input("System audio: Monitor", 2, false),
        ]);
        let names: Vec<&str> = found.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["Mic", "Line", "System audio: Monitor"]);
    }

    #[test]
    fn a_list_that_has_items_is_not_asked_for_again() {
        let mut calls = 0;
        let found = retry_if_empty(Some(true), || {
            calls += 1;
            vec![1u8]
        });
        assert_eq!(found, vec![1]);
        assert_eq!(calls, 1);
    }
}
