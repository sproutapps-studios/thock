//! Tray icon and the settings popover that opens next to it.

use std::{sync::atomic::Ordering, time::{Duration, Instant}};

use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Rect, WebviewWindow,
};

use crate::state::{lock, set_enabled, AppState};

const TRAY_ID: &str = "thock";
/// Distance between the popover and the screen edge / taskbar, in logical pixels.
const MARGIN: f64 = 10.0;

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let settings_item = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(app, "toggle", "Turn sound on/off", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Thock", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings_item, &toggle_item, &separator, &quit_item])?;

    let enabled = lock(&app.state::<AppState>().settings).enabled;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(tooltip(enabled))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "settings" => show_window(app, None),
            "toggle" => {
                let now = lock(&app.state::<AppState>().settings).enabled;
                set_enabled(app, !now);
            }
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                toggle_window(tray.app_handle(), Some(rect));
            }
        });

    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))
        .ok()
        .or_else(|| app.default_window_icon().cloned());
    if let Some(icon) = icon {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

fn tooltip(enabled: bool) -> &'static str {
    if enabled {
        "Thock - sound on"
    } else {
        "Thock - sound off"
    }
}

pub fn update_tooltip(app: &AppHandle, enabled: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(tooltip(enabled)));
    }
}

pub fn quit(app: &AppHandle) {
    app.state::<AppState>().save_now();
    app.exit(0);
}

/// Called when the popover loses focus: hide it and remember when, so the click on the
/// tray icon that caused the focus loss does not immediately open it again.
pub fn hide_on_blur(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.pinned.load(Ordering::SeqCst) {
        return;
    }
    if state.window_visible.swap(false, Ordering::SeqCst) {
        *lock(&state.last_blur_hide) = Some(Instant::now());
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

pub fn toggle_window(app: &AppHandle, anchor: Option<Rect>) {
    let state = app.state::<AppState>();
    if state.window_visible.load(Ordering::SeqCst) {
        hide(app);
        return;
    }
    let just_closed_by_blur = lock(&state.last_blur_hide)
        .map(|t| t.elapsed() < Duration::from_millis(300))
        .unwrap_or(false);
    if just_closed_by_blur {
        return;
    }
    show_window(app, anchor);
}

pub fn hide(app: &AppHandle) {
    app.state::<AppState>().window_visible.store(false, Ordering::SeqCst);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

pub fn show_window(app: &AppHandle, anchor: Option<Rect>) {
    let Some(win) = app.get_webview_window("main") else { return };
    place(&win, anchor);
    let _ = win.show();
    let _ = win.set_focus();
    app.state::<AppState>().window_visible.store(true, Ordering::SeqCst);
    let _ = win.emit("popover-open", ());
}

/// Puts the popover above (taskbar at the bottom) or below (menu bar at the top) the tray icon,
/// and keeps it inside the usable screen area.
fn place(win: &WebviewWindow, anchor: Option<Rect>) {
    let scale = win.scale_factor().unwrap_or(1.0);
    let Ok(size) = win.outer_size() else { return };
    let (w, mut h) = (size.width as f64, size.height as f64);
    let margin = MARGIN * scale;

    let (icon_x, icon_y, icon_w, icon_h) = match anchor {
        Some(rect) => {
            let pos = rect.position.to_physical::<f64>(scale);
            let sz = rect.size.to_physical::<f64>(scale);
            (pos.x, pos.y, sz.width, sz.height)
        }
        None => {
            // no icon position known (e.g. opened from the menu): use the bottom right corner
            match win.primary_monitor() {
                Ok(Some(m)) => {
                    let right = m.position().x as f64 + m.size().width as f64;
                    let bottom = m.position().y as f64 + m.size().height as f64;
                    (right - 40.0 * scale, bottom - 40.0 * scale, 0.0, 0.0)
                }
                _ => return,
            }
        }
    };
    let center_x = icon_x + icon_w / 2.0;

    let monitor = win
        .app_handle()
        .monitor_from_point(center_x, icon_y)
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };

    let area = monitor.work_area();
    let left = area.position.x as f64;
    let top = area.position.y as f64;
    let right = left + area.size.width as f64;
    let bottom = top + area.size.height as f64;

    // small screens: shrink the popover to fit (the sound list simply scrolls)
    let max_h = (bottom - top - 2.0 * margin).max(300.0 * scale);
    if h > max_h {
        h = max_h;
        let _ = win.set_size(PhysicalSize::new(size.width, h.round() as u32));
    }

    let x = (center_x - w / 2.0).clamp(left + margin, (right - w - margin).max(left + margin));
    let y = if icon_y > top + (bottom - top) / 2.0 {
        // icon in the lower half of the screen: open upwards
        (icon_y - h - margin).min(bottom - h - margin)
    } else {
        // icon in the upper half: open downwards
        icon_y + icon_h + margin
    }
    .max(top + margin);

    let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}
