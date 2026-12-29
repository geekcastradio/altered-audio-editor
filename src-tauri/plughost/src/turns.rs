// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What plug-in windows need from the host's main thread on Linux: to be called when a timer is
//! due or when something came in on a file (their own connection to the display, mostly). Windows
//! and macOS have this built into the system; on Linux the host gives it, for VST3 (`IRunLoop`) and
//! CLAP (timer and file support) alike. All of it stays on the main thread.

use std::cell::RefCell;
use std::os::fd::RawFd;
use std::time::{Duration, Instant};

/// Whose it is, to take it out again: a pointer as a number, and a number of the plug-in's own.
pub type Whose = (usize, u32);
type Call = std::rc::Rc<dyn Fn(u32)>;

struct Timer {
    whose: Whose,
    every: Duration,
    due: Instant,
    call: Call,
}

struct File {
    whose: Whose,
    fd: RawFd,
    /// Read 1, write 2, error 4, as CLAP counts them.
    flags: u32,
    call: Call,
}

#[derive(Default)]
struct Turns {
    timers: Vec<Timer>,
    files: Vec<File>,
}

thread_local! {
    static TURNS: RefCell<Turns> = RefCell::default();
}

pub fn add_timer(whose: Whose, ms: u64, call: Call) {
    let every = Duration::from_millis(ms.max(10));
    let due = Instant::now() + every;
    TURNS.with_borrow_mut(|t| {
        t.timers.push(Timer {
            whose,
            every,
            due,
            call,
        });
    });
}

pub fn add_file(whose: Whose, fd: RawFd, flags: u32, call: Call) {
    TURNS.with_borrow_mut(|t| {
        t.files.push(File {
            whose,
            fd,
            flags,
            call,
        });
    });
}

pub fn change_file(whose: usize, fd: RawFd, flags: u32) -> bool {
    TURNS.with_borrow_mut(|t| {
        let f = t
            .files
            .iter_mut()
            .find(|f| f.whose.0 == whose && f.fd == fd);
        f.map(|f| f.flags = flags).is_some()
    })
}

/// Takes out the timers `gone` says yes to. True when there was one.
pub fn drop_timers(gone: impl Fn(Whose) -> bool) -> bool {
    // Dropped after the borrow ends: letting go of a plug-in's object can call back in here.
    let out: Vec<Timer> =
        TURNS.with_borrow_mut(|t| t.timers.extract_if(.., |t| gone(t.whose)).collect());
    !out.is_empty()
}

pub fn drop_files(gone: impl Fn(Whose, RawFd) -> bool) -> bool {
    let out: Vec<File> =
        TURNS.with_borrow_mut(|t| t.files.extract_if(.., |f| gone(f.whose, f.fd)).collect());
    !out.is_empty()
}

/// Something is waiting for turns, so the main thread should not sleep long.
pub fn any() -> bool {
    TURNS.with_borrow(|t| !t.timers.is_empty() || !t.files.is_empty())
}

/// Calls everything that is due. A plug-in may add and take out turns while it is called.
pub fn run() {
    let files: Vec<(Whose, RawFd, u32, Call)> = TURNS.with_borrow(|t| {
        let all = t.files.iter();
        all.map(|f| (f.whose, f.fd, f.flags, f.call.clone()))
            .collect()
    });
    let mut polls: Vec<libc::pollfd> = files
        .iter()
        .map(|f| libc::pollfd {
            fd: f.1,
            events: if f.2 & 1 != 0 { libc::POLLIN } else { 0 }
                | if f.2 & 2 != 0 { libc::POLLOUT } else { 0 },
            revents: 0,
        })
        .collect();
    if !polls.is_empty() {
        // SAFETY: the list and its length are our own, and it does not wait.
        unsafe { libc::poll(polls.as_mut_ptr(), polls.len() as _, 0) };
    }
    for ((whose, fd, flags, call), p) in files.iter().zip(&polls) {
        let mut now = 0;
        if p.revents & libc::POLLIN != 0 {
            now |= 1;
        }
        if p.revents & libc::POLLOUT != 0 {
            now |= 2;
        }
        if p.revents & (libc::POLLERR | libc::POLLHUP) != 0 {
            now |= 4;
        }
        // One called before it may have taken this one out.
        let there = TURNS.with_borrow(|t| t.files.iter().any(|f| f.whose == *whose && f.fd == *fd));
        if there && now & (flags | 4) != 0 {
            call(now);
        }
    }
    let now = Instant::now();
    let due: Vec<(Whose, Call)> = TURNS.with_borrow_mut(|t| {
        let ready = t.timers.iter_mut().filter(|t| t.due <= now);
        ready
            .map(|t| {
                // Late ones are not made up for.
                t.due = now + t.every;
                (t.whose, t.call.clone())
            })
            .collect()
    });
    for (whose, call) in due {
        if TURNS.with_borrow(|t| t.timers.iter().any(|t| t.whose == whose)) {
            call(whose.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn a_timer_comes_round_until_it_is_taken_out_even_by_itself() {
        let n = Rc::new(Cell::new(0));
        let m = n.clone();
        add_timer(
            (1, 5),
            10,
            Rc::new(move |id| {
                assert_eq!(id, 5);
                m.set(m.get() + 1);
                if m.get() == 2 {
                    assert!(drop_timers(|w| w == (1, 5)));
                }
            }),
        );
        for _ in 0..6 {
            std::thread::sleep(Duration::from_millis(12));
            run();
        }
        assert_eq!(n.get(), 2);
        assert!(!any());
    }

    #[test]
    fn a_file_is_told_about_only_when_something_is_in_it() {
        let mut ends = [0; 2];
        // SAFETY: pipe writes two numbers into our array; both ends are closed below.
        assert_eq!(unsafe { libc::pipe(ends.as_mut_ptr()) }, 0);
        let n = Rc::new(Cell::new(0));
        let m = n.clone();
        add_file((9, 0), ends[0], 1, Rc::new(move |f| m.set(m.get() + f)));
        run();
        assert_eq!(n.get(), 0);
        // SAFETY: one byte from our own text into our own pipe.
        unsafe { libc::write(ends[1], b"x".as_ptr().cast(), 1) };
        run();
        assert_eq!(n.get(), 1);
        assert!(drop_files(|w, fd| w.0 == 9 && fd == ends[0]));
        run();
        assert_eq!(n.get(), 1);
        // SAFETY: our own two ends, closed once.
        unsafe {
            libc::close(ends[0]);
            libc::close(ends[1]);
        }
    }
}
