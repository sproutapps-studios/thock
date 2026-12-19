//! The audio thread. It owns the output device and the loaded sound pack, and plays a sound
//! for every key press. Nothing else touches audio, so a slow UI can never make typing laggy.

use std::{
    collections::HashSet,
    sync::{atomic::Ordering, mpsc::{Receiver, RecvTimeoutError}, Arc},
    thread,
    time::Duration,
};

use rodio::{buffer::SamplesBuffer, OutputStream, OutputStreamHandle, Source};
use tauri::{AppHandle, Emitter, Manager};
use thock_core::{
    keymap,
    pack::{self, Pack, Sound},
    rng::Rng,
};

use crate::state::{lock, set_enabled, AppState, AudioMsg, Input};

/// Ctrl + Alt + Shift + T switches the sound on and off.
pub const HOTKEY_LABEL: &str = "Ctrl + Alt + Shift + T";

pub fn spawn(rx: Receiver<AudioMsg>, app: AppHandle) {
    let spawned = thread::Builder::new().name("thock-audio".into()).spawn(move || {
        let mut engine = Engine::new(app);
        loop {
            match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(msg) => engine.handle(msg),
                Err(RecvTimeoutError::Timeout) => engine.on_idle(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    if let Err(e) = spawned {
        eprintln!("thock: could not start the audio thread: {e}");
    }
}

struct Engine {
    app: AppHandle,
    /// The stream must stay alive as long as we want to play; the handle starts sounds.
    output: Option<(OutputStream, OutputStreamHandle)>,
    pack: Option<Pack>,
    enabled: bool,
    volume: f32,
    pitch_variation: f32,
    /// pitch of single keys in semitones
    key_pitch: std::collections::BTreeMap<String, f32>,
    /// which recording a key plays, per pack (pack id -> target -> source)
    key_sound: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    rng: Rng,
    pressed: HashSet<&'static str>,
    refreshed_since_key: bool,
}

/// The key whose recording `code` plays: itself, unless another key's sound was dragged onto it.
fn sound_source<'a>(
    key_sound: &'a std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    pack: &Pack,
    code: &'a str,
) -> &'a str {
    key_sound
        .get(&pack.info.id)
        .and_then(|m| m.get(code))
        .map(String::as_str)
        .unwrap_or(code)
}

fn open_output() -> Option<(OutputStream, OutputStreamHandle)> {
    OutputStream::try_default().ok()
}

impl Engine {
    fn new(app: AppHandle) -> Self {
        let state = app.state::<AppState>();
        let (enabled, volume, pitch_variation, key_pitch, key_sound) = {
            let s = lock(&state.settings);
            (s.enabled, s.volume, s.pitch_variation, s.key_pitch.clone(), s.key_sound.clone())
        };
        Engine {
            app,
            output: open_output(),
            pack: None,
            enabled,
            volume,
            pitch_variation,
            key_pitch,
            key_sound,
            rng: Rng::from_time(),
            pressed: HashSet::new(),
            refreshed_since_key: false,
        }
    }

    fn handle(&mut self, msg: AudioMsg) {
        match msg {
            AudioMsg::Input(input) => self.on_input(input),
            AudioMsg::LoadPack { dir, builtin } => match pack::load(&dir, builtin) {
                Ok(p) => self.pack = Some(p),
                Err(e) => {
                    eprintln!("thock: {e}");
                    let _ = self.app.emit("pack-error", e);
                }
            },
            AudioMsg::SetVolume(v) => self.volume = v.clamp(0.0, 1.0),
            AudioMsg::SetPitch(v) => self.pitch_variation = v.clamp(0.0, 1.0),
            AudioMsg::SetKeyPitch(map) => self.key_pitch = map,
            AudioMsg::SetKeySound(map) => self.key_sound = map,
            AudioMsg::SetEnabled(e) => self.enabled = e,
            AudioMsg::Preview => self.preview(),
            AudioMsg::PreviewKey(code) => self.preview_key(&code),
        }
    }

    /// If nothing was typed for a while, reopen the output device. That way, after you
    /// switch headphones or a Bluetooth device, the next key press plays on the new device.
    fn on_idle(&mut self) {
        if !self.refreshed_since_key {
            self.output = open_output();
            self.refreshed_since_key = true;
        }
    }

    fn on_input(&mut self, input: Input) {
        if !input.down {
            self.pressed.remove(input.code);
            return;
        }
        // holding a key down repeats "down" events; only the first one should click
        if !self.pressed.insert(input.code) {
            return;
        }
        self.refreshed_since_key = false;

        if input.code == "KeyT" && self.modifiers_for_hotkey() {
            set_enabled(&self.app, !self.enabled);
            return;
        }
        if !self.enabled {
            return;
        }
        self.play_key(input.code);

        // the settings window shows the pressed key; skip the work while it is closed
        let state = self.app.state::<AppState>();
        if state.window_visible.load(Ordering::Relaxed) {
            let _ = self.app.emit("keypress", keymap::label(input.code));
        }
    }

    fn modifiers_for_hotkey(&self) -> bool {
        let any = |a: &str, b: &str| self.pressed.contains(a) || self.pressed.contains(b);
        any("ControlLeft", "ControlRight") && any("AltLeft", "AltRight") && any("ShiftLeft", "ShiftRight")
    }

    fn play_key(&mut self, code: &str) {
        let Some(pack) = &self.pack else { return };
        let which = self.rng.next_u32();
        let Some(sound) = pack.pick(sound_source(&self.key_sound, pack, code), which).cloned() else { return };
        let gain = thock_core::gain(self.volume, pack.info.recommended_volume);
        let speed = self.key_speed(code) * thock_core::pitch_factor(self.pitch_variation, self.rng.next_f32());
        self.play(sound, gain, speed);
    }

    /// Playback speed from the pitch the user set for this key (1.0 when none was set).
    fn key_speed(&self, code: &str) -> f32 {
        thock_core::semitone_factor(self.key_pitch.get(code).copied().unwrap_or(0.0))
    }

    fn play(&mut self, sound: Arc<Sound>, gain: f32, speed: f32) {
        if self.output.is_none() {
            self.output = open_output();
        }
        let Some((_, handle)) = &self.output else { return };
        // gain and a soft limiter in one pass: very loud settings bend instead of crackling
        let samples: Vec<f32> = sound.samples.iter().map(|&x| thock_core::soft_clip(x * gain)).collect();
        let source = SamplesBuffer::<f32>::new(sound.channels, sound.sample_rate, samples).speed(speed);
        if handle.play_raw(source).is_err() {
            // the device went away; open a new one on the next key
            self.output = None;
        }
    }

    /// Plays the sound of a single key once (for the custom sound editor).
    fn preview_key(&mut self, code: &str) {
        let Some(pack) = &self.pack else { return };
        let which = self.rng.next_u32();
        let Some(sound) = pack.pick(sound_source(&self.key_sound, pack, code), which).cloned() else { return };
        let gain = thock_core::gain(self.volume.max(0.15), pack.info.recommended_volume);
        let speed = self.key_speed(code);
        self.play(sound, gain, speed);
    }

    /// A short typing demo for the "Test sound" button, played even while the sound is off.
    fn preview(&mut self) {
        for code in ["KeyT", "KeyH", "KeyO", "KeyC", "KeyK", "Space"] {
            let Some(pack) = &self.pack else { return };
            let which = self.rng.next_u32();
            let Some(sound) = pack.pick(sound_source(&self.key_sound, pack, code), which).cloned() else { return };
            let gain = thock_core::gain(self.volume.max(0.15), pack.info.recommended_volume);
            let speed = self.key_speed(code) * thock_core::pitch_factor(self.pitch_variation, self.rng.next_f32());
            self.play(sound, gain, speed);
            thread::sleep(Duration::from_millis(95));
        }
    }
}
