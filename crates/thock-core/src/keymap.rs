//! Maps key names from the keyboard-hook library (`rdev::Key`, via its Debug name)
//! to browser-style key codes (`KeyboardEvent.code`), which is what Mechvibes packs use.

pub fn dom_code(rdev_name: &str) -> Option<&'static str> {
    Some(match rdev_name {
        "KeyA" => "KeyA", "KeyB" => "KeyB", "KeyC" => "KeyC", "KeyD" => "KeyD",
        "KeyE" => "KeyE", "KeyF" => "KeyF", "KeyG" => "KeyG", "KeyH" => "KeyH",
        "KeyI" => "KeyI", "KeyJ" => "KeyJ", "KeyK" => "KeyK", "KeyL" => "KeyL",
        "KeyM" => "KeyM", "KeyN" => "KeyN", "KeyO" => "KeyO", "KeyP" => "KeyP",
        "KeyQ" => "KeyQ", "KeyR" => "KeyR", "KeyS" => "KeyS", "KeyT" => "KeyT",
        "KeyU" => "KeyU", "KeyV" => "KeyV", "KeyW" => "KeyW", "KeyX" => "KeyX",
        "KeyY" => "KeyY", "KeyZ" => "KeyZ",

        "Num0" => "Digit0", "Num1" => "Digit1", "Num2" => "Digit2", "Num3" => "Digit3",
        "Num4" => "Digit4", "Num5" => "Digit5", "Num6" => "Digit6", "Num7" => "Digit7",
        "Num8" => "Digit8", "Num9" => "Digit9",

        "F1" => "F1", "F2" => "F2", "F3" => "F3", "F4" => "F4", "F5" => "F5", "F6" => "F6",
        "F7" => "F7", "F8" => "F8", "F9" => "F9", "F10" => "F10", "F11" => "F11", "F12" => "F12",

        "Return" => "Enter",
        "Space" => "Space",
        "Backspace" => "Backspace",
        "Tab" => "Tab",
        "Escape" => "Escape",
        "CapsLock" => "CapsLock",
        "ShiftLeft" => "ShiftLeft",
        "ShiftRight" => "ShiftRight",
        "ControlLeft" => "ControlLeft",
        "ControlRight" => "ControlRight",
        "Alt" => "AltLeft",
        "AltGr" => "AltRight",
        "MetaLeft" => "MetaLeft",
        "MetaRight" => "MetaRight",

        "LeftArrow" => "ArrowLeft",
        "RightArrow" => "ArrowRight",
        "UpArrow" => "ArrowUp",
        "DownArrow" => "ArrowDown",

        "Delete" => "Delete",
        "Insert" => "Insert",
        "Home" => "Home",
        "End" => "End",
        "PageUp" => "PageUp",
        "PageDown" => "PageDown",
        "PrintScreen" => "PrintScreen",
        "ScrollLock" => "ScrollLock",
        "Pause" => "Pause",
        "NumLock" => "NumLock",

        "BackQuote" => "Backquote",
        "Minus" => "Minus",
        "Equal" => "Equal",
        "LeftBracket" => "BracketLeft",
        "RightBracket" => "BracketRight",
        "SemiColon" => "Semicolon",
        "Quote" => "Quote",
        "BackSlash" => "Backslash",
        "IntlBackslash" => "IntlBackslash",
        "Comma" => "Comma",
        "Dot" => "Period",
        "Slash" => "Slash",

        "Kp0" => "Numpad0", "Kp1" => "Numpad1", "Kp2" => "Numpad2", "Kp3" => "Numpad3",
        "Kp4" => "Numpad4", "Kp5" => "Numpad5", "Kp6" => "Numpad6", "Kp7" => "Numpad7",
        "Kp8" => "Numpad8", "Kp9" => "Numpad9",
        "KpReturn" => "NumpadEnter",
        "KpMinus" => "NumpadSubtract",
        "KpPlus" => "NumpadAdd",
        "KpMultiply" => "NumpadMultiply",
        "KpDivide" => "NumpadDivide",
        "KpDelete" => "NumpadDecimal",

        _ => return None,
    })
}

/// Windows virtual-key code -> browser-style key code.
/// Used by the Windows key poller, which reads key states directly instead of using a hook
/// (so it never interferes with dead keys or other typing).
pub fn dom_code_from_vk(vk: u32) -> Option<&'static str> {
    const LETTERS: [&str; 26] = [
        "KeyA", "KeyB", "KeyC", "KeyD", "KeyE", "KeyF", "KeyG", "KeyH", "KeyI", "KeyJ", "KeyK", "KeyL", "KeyM",
        "KeyN", "KeyO", "KeyP", "KeyQ", "KeyR", "KeyS", "KeyT", "KeyU", "KeyV", "KeyW", "KeyX", "KeyY", "KeyZ",
    ];
    const DIGITS: [&str; 10] = [
        "Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9",
    ];
    const NUMPAD: [&str; 10] = [
        "Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8",
        "Numpad9",
    ];
    const FKEYS: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
    Some(match vk {
        0x41..=0x5A => LETTERS[(vk - 0x41) as usize],
        0x30..=0x39 => DIGITS[(vk - 0x30) as usize],
        0x60..=0x69 => NUMPAD[(vk - 0x60) as usize],
        0x70..=0x7B => FKEYS[(vk - 0x70) as usize],
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x13 => "Pause",
        0x14 => "CapsLock",
        0x1B => "Escape",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "ArrowLeft",
        0x26 => "ArrowUp",
        0x27 => "ArrowRight",
        0x28 => "ArrowDown",
        0x2C => "PrintScreen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x5B => "MetaLeft",
        0x5C => "MetaRight",
        0x6A => "NumpadMultiply",
        0x6B => "NumpadAdd",
        0x6D => "NumpadSubtract",
        0x6E => "NumpadDecimal",
        0x6F => "NumpadDivide",
        0x90 => "NumLock",
        0x91 => "ScrollLock",
        0xA0 => "ShiftLeft",
        0xA1 => "ShiftRight",
        0xA2 => "ControlLeft",
        0xA3 => "ControlRight",
        0xA4 => "AltLeft",
        0xA5 => "AltRight",
        0xBA => "Semicolon",
        0xBB => "Equal",
        0xBC => "Comma",
        0xBD => "Minus",
        0xBE => "Period",
        0xBF => "Slash",
        0xC0 => "Backquote",
        0xDB => "BracketLeft",
        0xDC => "Backslash",
        0xDD => "BracketRight",
        0xDE => "Quote",
        0xE2 => "IntlBackslash",
        _ => return None,
    })
}

/// Short label for the live key preview in the UI.
pub fn label(code: &str) -> String {
    if let Some(rest) = code.strip_prefix("Key") {
        if rest.len() == 1 {
            return rest.to_string();
        }
    }
    if let Some(rest) = code.strip_prefix("Digit") {
        return rest.to_string();
    }
    match code {
        "Space" => "Space",
        "Enter" | "NumpadEnter" => "Enter",
        "Backspace" => "Back",
        "ShiftLeft" | "ShiftRight" => "Shift",
        "ControlLeft" | "ControlRight" => "Ctrl",
        "AltLeft" | "AltRight" => "Alt",
        "MetaLeft" | "MetaRight" => "Win",
        "Escape" => "Esc",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        other => other,
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_keys_map() {
        assert_eq!(dom_code("KeyA"), Some("KeyA"));
        assert_eq!(dom_code("Num1"), Some("Digit1"));
        assert_eq!(dom_code("Return"), Some("Enter"));
        assert_eq!(dom_code("Dot"), Some("Period"));
        assert_eq!(dom_code("LeftArrow"), Some("ArrowLeft"));
        assert_eq!(dom_code("KpReturn"), Some("NumpadEnter"));
    }

    #[test]
    fn unknown_keys_give_none() {
        assert_eq!(dom_code("Function"), None);
        assert_eq!(dom_code("Unknown(1234)"), None);
    }

    #[test]
    fn windows_virtual_keys_map() {
        assert_eq!(dom_code_from_vk(0x41), Some("KeyA"));
        assert_eq!(dom_code_from_vk(0x5A), Some("KeyZ"));
        assert_eq!(dom_code_from_vk(0x31), Some("Digit1"));
        assert_eq!(dom_code_from_vk(0x20), Some("Space"));
        assert_eq!(dom_code_from_vk(0x0D), Some("Enter"));
        assert_eq!(dom_code_from_vk(0x7B), Some("F12"));
        assert_eq!(dom_code_from_vk(0xDC), Some("Backslash"));
        // mouse buttons and unassigned codes are not keys
        assert_eq!(dom_code_from_vk(0x01), None);
        assert_eq!(dom_code_from_vk(0x02), None);
        assert_eq!(dom_code_from_vk(0xFF), None);
    }

    #[test]
    fn every_vk_code_exists_in_the_shipped_packs() {
        // every key the Windows poller can report should have a sound in the packs
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sound-packs/thocky-deep/config.json");
        let Ok(text) = std::fs::read_to_string(root) else { return };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let defs = v["definitions"].as_object().unwrap();
        let mut missing = Vec::new();
        for vk in 0u32..=255 {
            if let Some(code) = dom_code_from_vk(vk) {
                if !defs.contains_key(code) {
                    missing.push(code);
                }
            }
        }
        // only Windows keys and the ISO extra key are undefined; they fall back to another sound
        missing.sort();
        assert_eq!(missing, vec!["IntlBackslash", "MetaLeft", "MetaRight"]);
    }

    #[test]
    fn labels_are_short() {
        assert_eq!(label("KeyQ"), "Q");
        assert_eq!(label("Digit7"), "7");
        assert_eq!(label("Backspace"), "Back");
        assert_eq!(label("F5"), "F5");
    }
}
