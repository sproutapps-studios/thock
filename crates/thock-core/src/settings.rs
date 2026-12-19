use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// 0.0..=1.0
    pub volume: f32,
    /// 0.0..=1.0, how much the pitch wobbles randomly between key presses
    pub pitch_variation: f32,
    /// Pitch of single keys in semitones (browser-style key code -> -12..=12). Keys that are
    /// not listed play at their normal pitch.
    pub key_pitch: BTreeMap<String, f32>,
    /// Which recording a key plays, per sound pack (pack id -> target key -> source key).
    /// Set by dragging one key onto another in the key pitch window. Keys that are not
    /// listed play their own recording.
    pub key_sound: BTreeMap<String, BTreeMap<String, String>>,
    pub pack_id: String,
    pub launch_at_login: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: true,
            volume: 0.5,
            pitch_variation: 0.35,
            key_pitch: BTreeMap::new(),
            key_sound: BTreeMap::new(),
            pack_id: "thocky-deep".to_string(),
            launch_at_login: false,
        }
    }
}

impl Settings {
    pub fn clamped(mut self) -> Self {
        self.volume = if self.volume.is_finite() { self.volume.clamp(0.0, 1.0) } else { 0.5 };
        self.pitch_variation =
            if self.pitch_variation.is_finite() { self.pitch_variation.clamp(0.0, 1.0) } else { 0.35 };
        // drop broken or neutral entries, keep the rest inside the allowed range
        let max = crate::MAX_KEY_SEMITONES;
        self.key_pitch.retain(|code, st| {
            if !st.is_finite() { return false; }
            *st = (*st).clamp(-max, max);
            // round to half semitones: the editor works in those steps
            *st = (*st * 2.0).round() / 2.0;
            !code.is_empty() && code.len() <= 32 && *st != 0.0
        });
        // a key that "sounds like itself" is no change; empty packs are dropped
        let ok = |c: &str| !c.is_empty() && c.len() <= 32;
        for map in self.key_sound.values_mut() {
            map.retain(|target, source| ok(target) && ok(source) && target != source);
        }
        self.key_sound.retain(|id, map| !id.is_empty() && !map.is_empty());
        self
    }

    /// Missing or broken file -> defaults. A settings file must never stop the app from starting.
    pub fn load(path: &Path) -> Settings {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default()
            .clamped()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        // write to a temp file first so a crash cannot leave half a file behind
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("thock-test-{}-{}", std::process::id(), name));
        p
    }

    #[test]
    fn roundtrip() {
        let p = temp_path("roundtrip.json");
        let mut s = Settings { enabled: false, volume: 0.25, pitch_variation: 0.9, pack_id: "x".into(), launch_at_login: true, ..Settings::default() };
        s.key_pitch.insert("KeyA".into(), 3.0);
        s.key_pitch.insert("Space".into(), -2.5);
        s.key_sound.entry("thocky-deep".into()).or_default().insert("KeyB".into(), "Space".into());
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn broken_or_missing_file_gives_defaults() {
        let p = temp_path("broken.json");
        fs::write(&p, "{ not json").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        let _ = fs::remove_file(&p);
        assert_eq!(Settings::load(&temp_path("does-not-exist.json")), Settings::default());
    }

    #[test]
    fn partial_file_fills_in_defaults_and_clamps() {
        let p = temp_path("partial.json");
        fs::write(&p, r#"{"volume": 7.0}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(s.volume, 1.0);
        assert_eq!(s.pack_id, "thocky-deep");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn old_settings_files_without_key_pitch_still_load() {
        let p = temp_path("old.json");
        fs::write(&p, r#"{"enabled":true,"volume":0.4,"pitch_variation":0.2,"pack_id":"x","launch_at_login":false}"#).unwrap();
        let s = Settings::load(&p);
        assert!(s.key_pitch.is_empty());
        assert!(s.key_sound.is_empty());
        assert_eq!(s.volume, 0.4);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn key_pitch_is_cleaned_up() {
        let p = temp_path("pitch.json");
        fs::write(&p, r#"{"key_pitch":{"KeyA":99.0,"KeyB":0.0,"KeyC":-3.3,"":2.0,"KeyD":1.0}}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(s.key_pitch.get("KeyA"), Some(&12.0)); // clamped
        assert_eq!(s.key_pitch.get("KeyB"), None); // neutral entries are not stored
        assert_eq!(s.key_pitch.get("KeyC"), Some(&-3.5)); // half-semitone steps
        assert_eq!(s.key_pitch.get(""), None);
        assert_eq!(s.key_pitch.get("KeyD"), Some(&1.0));
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn key_sound_drops_self_mappings_and_empty_packs() {
        let mut s = Settings::default();
        let m = s.key_sound.entry("pack".into()).or_default();
        m.insert("KeyA".into(), "KeyA".into());
        m.insert("KeyB".into(), "Enter".into());
        s.key_sound.entry("empty".into()).or_default().insert("KeyC".into(), "KeyC".into());
        let s = s.clamped();
        assert_eq!(s.key_sound.len(), 1);
        assert_eq!(s.key_sound["pack"].len(), 1);
        assert_eq!(s.key_sound["pack"]["KeyB"], "Enter");
    }
}
