use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// 0.0..=1.0
    pub volume: f32,
    /// 0.0..=1.0, how much the pitch wobbles between key presses
    pub pitch_variation: f32,
    pub pack_id: String,
    pub launch_at_login: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: true,
            volume: 0.5,
            pitch_variation: 0.35,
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
        let s = Settings { enabled: false, volume: 0.25, pitch_variation: 0.9, pack_id: "x".into(), launch_at_login: true };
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
}
