//! Commands the settings window can call (`window.__TAURI__.core.invoke(...)`).

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;
use thock_core::{custom, pack::PackInfo, settings::Settings};
use std::{path::PathBuf, sync::atomic::Ordering};

use crate::{
    audio::HOTKEY_LABEL,
    state::{lock, AppState, AudioMsg},
};

#[derive(Serialize)]
pub struct StateDto {
    settings: Settings,
    packs: Vec<PackInfo>,
    warnings: Vec<String>,
    version: &'static str,
    /// false when the window could not get its blur-behind effect (the UI then draws a solid look)
    vibrancy: bool,
    hotkey: &'static str,
    user_packs_dir: String,
    /// id of the pack that is actually playing (the key pitch window keys its sounds by it)
    current_pack_id: Option<String>,
}

#[tauri::command]
pub fn get_state(app: AppHandle, state: State<'_, AppState>) -> StateDto {
    let mut settings = lock(&state.settings).clone();
    // the real autostart entry is the truth; the setting is just a copy
    if let Ok(on) = app.autolaunch().is_enabled() {
        settings.launch_at_login = on;
    }
    // Before the struct literal: a lock taken inside it is held until the whole
    // expression ends, and current_pack() locks settings and packs itself (deadlock).
    let current_pack_id = state.current_pack().map(|p| p.id);
    StateDto {
        settings,
        packs: lock(&state.packs).clone(),
        warnings: lock(&state.warnings).clone(),
        version: env!("CARGO_PKG_VERSION"),
        vibrancy: state.vibrancy.load(std::sync::atomic::Ordering::Relaxed),
        hotkey: HOTKEY_LABEL,
        user_packs_dir: state.user_dir.display().to_string(),
        current_pack_id,
    }
}

#[tauri::command]
pub fn set_enabled(app: AppHandle, enabled: bool) {
    crate::state::set_enabled(&app, enabled);
}

#[tauri::command]
pub fn set_volume(state: State<'_, AppState>, volume: f32) {
    let volume = volume.clamp(0.0, 1.0);
    lock(&state.settings).volume = volume;
    let _ = state.tx.send(AudioMsg::SetVolume(volume));
    state.save();
}

#[tauri::command]
pub fn set_pitch(state: State<'_, AppState>, pitch: f32) {
    let pitch = pitch.clamp(0.0, 1.0);
    lock(&state.settings).pitch_variation = pitch;
    let _ = state.tx.send(AudioMsg::SetPitch(pitch));
    state.save();
}

/// Pitch of one key in semitones. 0 removes the entry (the key goes back to normal).
#[tauri::command]
pub fn set_key_pitch(state: State<'_, AppState>, code: String, semitones: f32) {
    let map = {
        let mut s = lock(&state.settings);
        if semitones.is_finite() && semitones != 0.0 {
            s.key_pitch.insert(code, semitones);
        } else {
            s.key_pitch.remove(&code);
        }
        let cleaned = s.clone().clamped();
        s.key_pitch = cleaned.key_pitch;
        s.key_pitch.clone()
    };
    let _ = state.tx.send(AudioMsg::SetKeyPitch(map));
    state.save();
}

/// Replaces all per-key pitches at once ("set all keys", "reset all").
#[tauri::command]
pub fn set_key_pitches(state: State<'_, AppState>, pitches: std::collections::BTreeMap<String, f32>) {
    let map = {
        let mut s = lock(&state.settings);
        s.key_pitch = pitches;
        let cleaned = s.clone().clamped();
        s.key_pitch = cleaned.key_pitch;
        s.key_pitch.clone()
    };
    let _ = state.tx.send(AudioMsg::SetKeyPitch(map));
    state.save();
}

/// Which recording each key plays in the current sound pack (target key -> source key).
/// Replaces the whole table for that pack; keys that are not listed play their own recording.
#[tauri::command]
pub fn set_key_sounds(state: State<'_, AppState>, sounds: std::collections::BTreeMap<String, String>) {
    let Some(pack_id) = state.current_pack().map(|p| p.id) else { return };
    let map = {
        let mut s = lock(&state.settings);
        s.key_sound.insert(pack_id, sounds);
        let cleaned = s.clone().clamped();
        s.key_sound = cleaned.key_sound;
        s.key_sound.clone()
    };
    let _ = state.tx.send(AudioMsg::SetKeySound(map));
    state.save();
}

/// Plays one key's sound with its pitch (used when you click or drop onto a key in the editor).
#[tauri::command]
pub fn preview_key(state: State<'_, AppState>, code: String) {
    let _ = state.tx.send(AudioMsg::PreviewKey(code));
}

/// Opens (or brings up) the key pitch window: a keyboard where pitch can be dragged between keys.
/// Must be async: building a window inside a sync command deadlocks the event loop on Windows.
#[tauri::command]
pub async fn open_pitch_window(app: AppHandle) -> Result<(), String> {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
    if let Some(win) = app.get_webview_window("pitch") {
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }
    WebviewWindowBuilder::new(&app, "pitch", WebviewUrl::App("pitch.html".into()))
        .title("Thock - Key pitch")
        .inner_size(1000.0, 640.0)
        .min_inner_size(760.0, 520.0)
        .resizable(true)
        .center()
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn set_pack(state: State<'_, AppState>, id: String) -> Result<(), String> {
    if !lock(&state.packs).iter().any(|p| p.id == id) {
        return Err(format!("unknown sound pack: {id}"));
    }
    lock(&state.settings).pack_id = id;
    state.save();
    state.load_current_pack();
    Ok(())
}

#[tauri::command]
pub fn preview(state: State<'_, AppState>) {
    let _ = state.tx.send(AudioMsg::Preview);
}

/// Re-scans the pack folders (after the user added or removed a pack).
#[tauri::command]
pub fn reload_packs(app: AppHandle, state: State<'_, AppState>) {
    state.refresh_packs();
    state.load_current_pack();
    let _ = app.emit("state-changed", ());
}

#[tauri::command]
pub fn open_packs_folder(state: State<'_, AppState>) -> Result<(), String> {
    std::fs::create_dir_all(&state.user_dir).map_err(|e| e.to_string())?;

    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";

    std::process::Command::new(program)
        .arg(&state.user_dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_launch_at_login(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let result = if enabled { manager.enable() } else { manager.disable() };
    result.map_err(|e| e.to_string())?;
    lock(&state.settings).launch_at_login = enabled;
    state.save();
    Ok(())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    crate::tray::quit(&app);
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    crate::tray::hide(&app);
}

/// Keeps the popover open while a file dialog or the microphone prompt takes the focus.
#[tauri::command]
pub fn set_pinned(state: State<'_, AppState>, pinned: bool) {
    state.pinned.store(pinned, Ordering::SeqCst);
}

fn custom_dir(state: &AppState) -> PathBuf {
    state.user_dir.join(custom::DIR_NAME)
}

/// Re-reads the packs after the custom sounds changed and tells the UI.
fn custom_changed(app: &AppHandle, state: &AppState, select_custom: bool, preview_key: Option<String>) {
    state.refresh_packs();
    if select_custom {
        lock(&state.settings).pack_id = custom::PACK_ID.to_string();
    } else if let Some(p) = state.current_pack() {
        // the custom pack may be gone now: show the pack that is really in use
        lock(&state.settings).pack_id = p.id;
    }
    state.save();
    state.load_current_pack();
    if let Some(code) = preview_key {
        let _ = state.tx.send(AudioMsg::PreviewKey(code));
    }
    let _ = app.emit("state-changed", ());
}

#[tauri::command]
pub fn custom_status(state: State<'_, AppState>) -> custom::Status {
    custom::status(&custom_dir(&state))
}

/// `target` is "all" or a key code like "KeyA"; `wav` is a complete WAV file.
#[tauri::command]
pub fn save_custom_sound(app: AppHandle, state: State<'_, AppState>, target: String, wav: Vec<u8>) -> Result<custom::Status, String> {
    let dir = custom_dir(&state);
    custom::save(&dir, &target, &wav)?;
    let key = if target == "all" { "KeyA".to_string() } else { target };
    custom_changed(&app, &state, true, Some(key));
    Ok(custom::status(&dir))
}

#[tauri::command]
pub fn remove_custom_sound(app: AppHandle, state: State<'_, AppState>, target: String) -> Result<custom::Status, String> {
    let dir = custom_dir(&state);
    custom::remove(&dir, &target)?;
    custom_changed(&app, &state, false, None);
    Ok(custom::status(&dir))
}

#[tauri::command]
pub fn reset_custom_sounds(app: AppHandle, state: State<'_, AppState>) -> custom::Status {
    let dir = custom_dir(&state);
    custom::reset(&dir);
    custom_changed(&app, &state, false, None);
    custom::status(&dir)
}
