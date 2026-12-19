// no console window in release builds on Windows
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod commands;
mod keys;
mod state;
mod tray;

use std::{path::PathBuf, sync::mpsc};

use tauri::{path::BaseDirectory, App, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use thock_core::settings::Settings;

use crate::state::{AppState, AudioMsg};

/// Bundled sound packs: next to the installed app, or (during development) in the repo.
fn bundled_packs_dir(app: &App) -> PathBuf {
    let candidates = [
        app.path().resolve("sound-packs", BaseDirectory::Resource).ok(),
        Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../sound-packs"))),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("sound-packs"))
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    // menu-bar style app on macOS: no Dock icon
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    let settings_path = app.path().app_config_dir()?.join("settings.json");
    let user_dir = app.path().app_data_dir()?.join("packs");
    let _ = std::fs::create_dir_all(&user_dir);

    let settings = Settings::load(&settings_path);
    let (tx, rx) = mpsc::channel::<AudioMsg>();
    let state = AppState::new(settings, settings_path, tx.clone(), bundled_packs_dir(app), user_dir);
    state.refresh_packs();
    {
        let s = state::lock(&state.settings);
        let _ = tx.send(AudioMsg::SetVolume(s.volume));
        let _ = tx.send(AudioMsg::SetPitch(s.pitch_variation));
        let _ = tx.send(AudioMsg::SetEnabled(s.enabled));
    }
    state.load_current_pack();
    app.manage(state);

    // the state must exist before these threads start
    audio::spawn(rx, app.handle().clone());
    keys::spawn(tx);
    tray::build(app.handle())?;

    if let Some(win) = app.get_webview_window("main") {
        // flat design: no blur behind the window (kept for a possible glass theme later)
        let _ = &win;
        let applied = false;
        app.state::<AppState>()
            .vibrancy
            .store(applied, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

/// Frosted-glass background behind the popover. Returns false if the system cannot do it,
/// in which case the UI draws a solid background instead.
#[allow(dead_code)]
#[cfg(target_os = "windows")]
fn apply_window_effect(win: &tauri::WebviewWindow) -> bool {
    // Windows 11: system acrylic. Windows 10: acrylic through the older API. Fallback: mica.
    window_vibrancy::apply_acrylic(win, Some((16, 16, 22, 110)))
        .or_else(|_| window_vibrancy::apply_mica(win, Some(true)))
        .is_ok()
}

#[allow(dead_code)]
#[cfg(target_os = "macos")]
fn apply_window_effect(win: &tauri::WebviewWindow) -> bool {
    window_vibrancy::apply_vibrancy(win, window_vibrancy::NSVisualEffectMaterial::HudWindow, None, Some(18.0)).is_ok()
}

#[allow(dead_code)]
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn apply_window_effect(_win: &tauri::WebviewWindow) -> bool {
    false
}

fn main() {
    tauri::Builder::default()
        // a second Thock would play every sound twice: bring up the first one instead
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_window(app, None);
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::set_enabled,
            commands::set_volume,
            commands::set_pitch,
            commands::set_key_pitch,
            commands::set_key_pitches,
            commands::set_key_sounds,
            commands::preview_key,
            commands::open_pitch_window,
            commands::set_pack,
            commands::preview,
            commands::reload_packs,
            commands::open_packs_folder,
            commands::set_launch_at_login,
            commands::quit_app,
            commands::hide_window,
            commands::set_pinned,
            commands::custom_status,
            commands::save_custom_sound,
            commands::remove_custom_sound,
            commands::reset_custom_sounds,
        ])
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                WindowEvent::Focused(false) => tray::hide_on_blur(window.app_handle()),
                WindowEvent::CloseRequested { api, .. } => {
                    // closing the popover must not quit the app: it lives in the tray
                    api.prevent_close();
                    tray::hide(window.app_handle());
                }
                _ => {}
            }
        })
        .setup(setup)
        .run(tauri::generate_context!())
        .expect("error while running Thock");
}
