// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the playback log says of the computer: the system, processor, memory and graphics card.
//! It is written to the log on this computer only, when the person has turned the log on. No name,
//! no serial number and nothing of the person's files.

/// One line for each thing that could be found out.
pub fn lines() -> Vec<String> {
    let threads = std::thread::available_parallelism().map_or(0, usize::from);
    let mut out = vec![format!(
        "system: {} {}, {threads} threads",
        std::env::consts::OS,
        std::env::consts::ARCH
    )];
    out.extend(found());
    out
}

#[cfg(windows)]
fn found() -> Vec<String> {
    let mut out = Vec::new();
    let nt = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let part = |name: &str| text(nt, name).unwrap_or_default();
    let build = part("CurrentBuild");
    // Windows 11 still calls itself 10 there; its builds begin at 22000.
    let eleven = build.parse::<u32>().is_ok_and(|b| b >= 22_000);
    let name = if eleven { "Windows 11" } else { "Windows" };
    out.push(format!(
        "windows: {name} {} build {build}",
        part("DisplayVersion")
    ));
    let cpu = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0";
    if let Some(cpu) = text(cpu, "ProcessorNameString") {
        out.push(format!("processor: {}", cpu.trim()));
    }
    if let Some((all, _)) = memory() {
        out.push(format!("memory: {:.0} GB", all as f64 / 1_073_741_824.0));
    }
    let cards = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    for i in 0..4 {
        let key = format!("{cards}\\{i:04}");
        if let Some(card) = text(&key, "DriverDesc") {
            let driver = text(&key, "DriverVersion").unwrap_or_default();
            out.push(format!("graphics: {card}, driver {driver}"));
        }
    }
    out
}

/// A text value of the registry's machine part.
#[cfg(windows)]
fn text(key: &str, name: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut buf = [0u16; 256];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: the buffer is as long as `bytes` says, and the strings end in a zero.
    let done = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if done.is_err() {
        return None;
    }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end])).filter(|s| !s.is_empty())
}

/// The memory of this computer in bytes: all of it, and what is free now. None where it is not
/// known how to ask.
#[cfg(windows)]
pub fn memory() -> Option<(u64, u64)> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the length is set, as the call asks.
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    Some((m.ullTotalPhys, m.ullAvailPhys))
}

#[cfg(target_os = "linux")]
pub fn memory() -> Option<(u64, u64)> {
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let of = |name: &str| {
        let line = all.lines().find(|l| l.starts_with(name))?;
        let kb = line.split_whitespace().nth(1)?.parse::<u64>().ok()?;
        Some(kb * 1024)
    };
    Some((of("MemTotal:")?, of("MemAvailable:")?))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn memory() -> Option<(u64, u64)> {
    None
}

#[cfg(target_os = "linux")]
fn found() -> Vec<String> {
    let mut out = Vec::new();
    let after = |path: &str, name: &str| {
        let all = std::fs::read_to_string(path).ok()?;
        let line = all.lines().find(|l| l.starts_with(name))?.to_string();
        Some(line.split_once(':')?.1.trim().to_string())
    };
    if let Some(cpu) = after("/proc/cpuinfo", "model name") {
        out.push(format!("processor: {cpu}"));
    }
    if let Some((all, _)) = memory() {
        out.push(format!("memory: {:.0} GB", all as f64 / 1_073_741_824.0));
    }
    out
}

#[cfg(not(any(windows, target_os = "linux")))]
fn found() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_says_the_system_and_no_name_of_a_person_or_folder() {
        let all = super::lines();
        assert!(all[0].starts_with("system: "));
        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
        let home = home.unwrap_or_default();
        if home.len() > 3 {
            assert!(all.iter().all(|l| !l.contains(&home)));
        }
    }
}
