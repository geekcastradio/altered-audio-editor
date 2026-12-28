// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The thread that listens to hardware controllers and sends feedback to them, so that opening a
//! slow device never holds the window up. The window is woken only when something was sent.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use serde_json::Value;

use crate::controllers::Controllers;
use crate::surface::Say;

/// How often the devices are looked at while any is open.
const OFTEN: Duration = Duration::from_millis(10);

pub enum Heard {
    Messages(Vec<Value>),
    Ports(Vec<String>),
}

pub struct Wire {
    say: Sender<Say>,
    pub heard: Receiver<Heard>,
}

impl Wire {
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        let (say, asked) = channel();
        let (tx, heard) = channel();
        std::thread::spawn(move || {
            let devices = Controllers::default();
            let mut open = false;
            loop {
                let wait = if open {
                    OFTEN
                } else {
                    Duration::from_secs(3600)
                };
                match asked.recv_timeout(wait) {
                    Ok(Say::Open(names)) => open = !devices.open(&names).is_empty(),
                    Ok(Say::Keys(names)) => {
                        devices.listen(names, crate::engine::keys::heard);
                    }
                    Ok(Say::Send(port, all)) => {
                        devices.send(&port, &all);
                    }
                    Ok(Say::Look) => {
                        if tx.send(Heard::Ports(Controllers::ports())).is_err() {
                            return;
                        }
                        wake();
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let all: Vec<Value> = devices
                    .events()
                    .iter()
                    .filter_map(|m| serde_json::to_value(m).ok())
                    .collect();
                if !all.is_empty() {
                    if tx.send(Heard::Messages(all)).is_err() {
                        return;
                    }
                    wake();
                }
            }
        });
        Self { say, heard }
    }

    pub fn say(&self, what: Say) {
        let _ = self.say.send(what);
    }
}
