use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
        Arc, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

use tauri::{AppHandle, Emitter, Manager};
use thock_core::{
    pack::{self, PackInfo},
    settings::Settings,
};

/// A key going down or up, already translated to a browser-style key code.
#[derive(Debug, Clone, Copy)]
pub struct Input {
    pub code: &'static str,
    pub down: bool,
}

/// Everything the audio thread is told about.
pub enum AudioMsg {
    Input(Input),
    LoadPack { dir: PathBuf, builtin: bool },
    SetVolume(f32),
    SetPitch(f32),
    /// pitch of single keys in semitones (replaces the whole table)
    SetKeyPitch(std::collections::BTreeMap<String, f32>),
    /// which recording each key plays, per pack (replaces the whole table)
    SetKeySound(std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>),
    SetEnabled(bool),
    Preview,
    /// play the sound of one key (used by the custom sound editor)
    PreviewKey(String),
}

pub struct AppState {
    pub settings: Arc<Mutex<Settings>>,
    pub settings_path: PathBuf,
    pub packs: Mutex<Vec<PackInfo>>,
    pub warnings: Mutex<Vec<String>>,
    pub tx: Sender<AudioMsg>,
    pub builtin_dir: PathBuf,
    pub user_dir: PathBuf,
    /// true when the blur-behind effect could be applied to the window
    pub vibrancy: AtomicBool,
    /// mirrors whether the popover is shown, so the audio thread never has to ask the UI thread
    pub window_visible: AtomicBool,
    /// while true the popover stays open when it loses focus (file dialogs, microphone prompt)
    pub pinned: AtomicBool,
    /// when the popover last closed because it lost focus (see tray::toggle_window)
    pub last_blur_hide: Mutex<Option<Instant>>,
    save_pending: Arc<AtomicBool>,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // a poisoned lock only means another thread panicked; the data is still usable
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(
        settings: Settings,
        settings_path: PathBuf,
        tx: Sender<AudioMsg>,
        builtin_dir: PathBuf,
        user_dir: PathBuf,
    ) -> Self {
        AppState {
            settings: Arc::new(Mutex::new(settings)),
            settings_path,
            packs: Mutex::new(Vec::new()),
            warnings: Mutex::new(Vec::new()),
            tx,
            builtin_dir,
            user_dir,
            vibrancy: AtomicBool::new(false),
            window_visible: AtomicBool::new(false),
            pinned: AtomicBool::new(false),
            last_blur_hide: Mutex::new(None),
            save_pending: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Re-reads the bundled packs and the user's packs. A user pack with the same id as a
    /// bundled one replaces it.
    pub fn refresh_packs(&self) {
        let (mut packs, mut warnings) = pack::scan(&self.builtin_dir, true);
        let (user, user_warnings) = pack::scan(&self.user_dir, false);
        warnings.extend(user_warnings);
        for p in user {
            if let Some(existing) = packs.iter_mut().find(|e| e.id == p.id) {
                *existing = p;
            } else {
                packs.push(p);
            }
        }
        *lock(&self.packs) = packs;
        *lock(&self.warnings) = warnings;
    }

    /// The pack chosen in the settings, or the first available one.
    pub fn current_pack(&self) -> Option<PackInfo> {
        let id = lock(&self.settings).pack_id.clone();
        let packs = lock(&self.packs);
        packs.iter().find(|p| p.id == id).or_else(|| packs.first()).cloned()
    }

    pub fn load_current_pack(&self) {
        if let Some(p) = self.current_pack() {
            let _ = self.tx.send(AudioMsg::LoadPack { dir: p.dir, builtin: p.builtin });
        }
    }

    /// Writes the settings soon. Many quick changes (a slider being dragged) cause one write,
    /// and that write always contains the latest values.
    pub fn save(&self) {
        if self.save_pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let path = self.settings_path.clone();
        let settings = Arc::clone(&self.settings);
        let pending = Arc::clone(&self.save_pending);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(400));
            pending.store(false, Ordering::SeqCst);
            let snapshot = lock(&settings).clone();
            let _ = snapshot.save(&path);
        });
    }

    /// Writes the settings right now (used when quitting).
    pub fn save_now(&self) {
        let snapshot = lock(&self.settings).clone();
        let _ = snapshot.save(&self.settings_path);
    }
}

/// Turns the sound on or off from anywhere (UI, tray menu, hotkey) and tells everyone.
pub fn set_enabled(app: &AppHandle, enabled: bool) {
    let state = app.state::<AppState>();
    lock(&state.settings).enabled = enabled;
    state.save();
    let _ = state.tx.send(AudioMsg::SetEnabled(enabled));
    crate::tray::update_tooltip(app, enabled);
    let _ = app.emit("state-changed", ());
}
