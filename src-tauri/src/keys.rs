//! Global key detection. Only key *states* are read, never text: Thock does not record what
//! you type, it only needs to know that "a key went down".

use crate::state::AudioMsg;
use std::sync::mpsc::Sender;

#[cfg(windows)]
mod platform {
    use super::*;
    use crate::state::Input;
    use std::{thread, time::Duration};
    use thock_core::keymap::dom_code_from_vk;

    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
    }

    #[link(name = "winmm")]
    extern "system" {
        fn timeBeginPeriod(period: u32) -> u32;
    }

    fn is_down(vk: i32) -> bool {
        // SAFETY: GetAsyncKeyState has no preconditions; any integer is a valid argument.
        let state = unsafe { GetAsyncKeyState(vk) };
        (state as u16) & 0x8000 != 0
    }

    /// Polls the keyboard state a few hundred times per second.
    ///
    /// Unlike a low-level keyboard hook this never sits in the path of your typing: it cannot
    /// slow keys down, get removed by Windows when it is too slow, or disturb dead keys
    /// (^ ´ ` on German keyboards).
    pub fn spawn(tx: Sender<AudioMsg>) {
        let spawned = thread::Builder::new().name("thock-keys".into()).spawn(move || {
            // ask Windows for 1 ms timer accuracy so the 5 ms sleep below really is ~5 ms
            // SAFETY: plain Win32 call without pointers.
            unsafe {
                timeBeginPeriod(1);
            }

            let table: Vec<(i32, &'static str)> = (8u32..=254)
                .filter_map(|vk| dom_code_from_vk(vk).map(|code| (vk as i32, code)))
                .collect();

            // start from the current state so keys already held at launch do not make noise
            let mut was_down = [false; 256];
            for &(vk, _) in &table {
                was_down[vk as usize] = is_down(vk);
            }

            loop {
                for &(vk, code) in &table {
                    let now = is_down(vk);
                    if now != was_down[vk as usize] {
                        was_down[vk as usize] = now;
                        if tx.send(AudioMsg::Input(Input { code, down: now })).is_err() {
                            return; // the audio thread is gone, the app is closing
                        }
                    }
                }
                thread::sleep(Duration::from_millis(5));
            }
        });
        if let Err(e) = spawned {
            eprintln!("thock: could not start the key listener: {e}");
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use crate::state::Input;
    use rdev::{listen, EventType};
    use std::thread;
    use thock_core::keymap::dom_code;

    pub fn spawn(tx: Sender<AudioMsg>) {
        let spawned = thread::Builder::new().name("thock-keys".into()).spawn(move || {
            let result = listen(move |event| {
                let (key, down) = match event.event_type {
                    EventType::KeyPress(k) => (k, true),
                    EventType::KeyRelease(k) => (k, false),
                    _ => return,
                };
                if let Some(code) = dom_code(&format!("{key:?}")) {
                    let _ = tx.send(AudioMsg::Input(Input { code, down }));
                }
            });
            if let Err(e) = result {
                eprintln!("thock: key listener stopped: {e:?} (on macOS: allow Thock under Privacy > Input Monitoring / Accessibility)");
            }
        });
        if let Err(e) = spawned {
            eprintln!("thock: could not start the key listener: {e}");
        }
    }
}

pub fn spawn(tx: Sender<AudioMsg>) {
    platform::spawn(tx);
}
