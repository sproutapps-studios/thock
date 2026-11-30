//! The user's own recorded or uploaded sounds. They are stored as a normal sound pack
//! ("My sounds") in the user's pack folder, so the rest of the app needs no special case:
//!
//!   all.wav          - played by every key that has no sound of its own
//!   key-<Code>.wav   - the sound of one key, e.g. key-KeyA.wav
//!   config.json      - written by this module after every change
//!
//! The UI records or decodes the audio and sends a ready-made WAV file; this module only
//! checks it and files it.

use serde::Serialize;
use std::{fs, io::Cursor, path::Path};

pub const PACK_ID: &str = "my-sounds";
/// Folder name inside the user's pack folder.
pub const DIR_NAME: &str = "my-sounds";

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_SECONDS: f64 = 3.0;
const MIN_SECONDS: f64 = 0.005;

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Status {
    /// there is a sound for "all keys"
    pub has_all: bool,
    /// key codes (browser style, e.g. "KeyA") that have their own sound
    pub keys: Vec<String>,
}

/// `"all"` or a key code such as `KeyA`, `Space`, `Digit1`.
pub fn valid_target(t: &str) -> bool {
    t == "all" || (!t.is_empty() && t.len() <= 24 && t.chars().all(|c| c.is_ascii_alphanumeric()))
}

fn check_wav(wav: &[u8]) -> Result<(), String> {
    if wav.len() > MAX_BYTES {
        return Err("that sound is too big".into());
    }
    let reader = hound::WavReader::new(Cursor::new(wav)).map_err(|e| format!("not a valid WAV file: {e}"))?;
    let spec = reader.spec();
    if !(1..=2).contains(&spec.channels) || !(8_000..=192_000).contains(&spec.sample_rate) {
        return Err("unsupported audio format".into());
    }
    let seconds = reader.duration() as f64 / spec.sample_rate as f64;
    if seconds < MIN_SECONDS {
        return Err("that sound is too short".into());
    }
    if seconds > MAX_SECONDS {
        return Err("that sound is too long (3 seconds at most)".into());
    }
    Ok(())
}

pub fn status(dir: &Path) -> Status {
    let mut st = Status::default();
    let Ok(entries) = fs::read_dir(dir) else { return st };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "all.wav" {
            st.has_all = true;
        } else if let Some(code) = name.strip_prefix("key-").and_then(|n| n.strip_suffix(".wav")) {
            if valid_target(code) && code != "all" {
                st.keys.push(code.to_string());
            }
        }
    }
    st.keys.sort();
    st
}

fn file_for(target: &str) -> String {
    if target == "all" {
        "all.wav".into()
    } else {
        format!("key-{target}.wav")
    }
}

fn write_config(dir: &Path) -> Result<(), String> {
    let st = status(dir);
    let path = dir.join("config.json");
    if !st.has_all && st.keys.is_empty() {
        let _ = fs::remove_file(path);
        return Ok(());
    }
    let mut defs = serde_json::Map::new();
    for k in &st.keys {
        defs.insert(k.clone(), serde_json::json!({ "audio_file": file_for(k) }));
    }
    let default_file: Option<&str> = if st.has_all { Some("all.wav") } else { None };
    let cfg = serde_json::json!({
        "id": PACK_ID,
        "name": "My sounds",
        "author": "You",
        "description": "Your own recorded and uploaded sounds",
        "tags": ["Yours"],
        "definition_method": "multi",
        "options": { "recommended_volume": 1.0 },
        "definitions": defs,
        "default_audio_file": default_file,
    });
    fs::write(path, serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Stores `wav` for `target` ("all" or a key code). "all" replaces everything: single-key
/// sounds are removed so that the new sound really plays on every key.
pub fn save(dir: &Path, target: &str, wav: &[u8]) -> Result<(), String> {
    if !valid_target(target) {
        return Err(format!("invalid key: {target}"));
    }
    check_wav(wav)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    if target == "all" {
        for k in status(dir).keys {
            let _ = fs::remove_file(dir.join(file_for(&k)));
        }
    }
    fs::write(dir.join(file_for(target)), wav).map_err(|e| e.to_string())?;
    write_config(dir)
}

pub fn remove(dir: &Path, target: &str) -> Result<(), String> {
    if !valid_target(target) {
        return Err(format!("invalid key: {target}"));
    }
    let _ = fs::remove_file(dir.join(file_for(target)));
    write_config(dir)
}

pub fn reset(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("thock-custom-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&p);
        p
    }

    fn wav(frames: usize, amp: f32) -> Vec<u8> {
        let spec = hound::WavSpec { channels: 1, sample_rate: 44_100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = hound::WavWriter::new(&mut buf, spec).unwrap();
            for i in 0..frames {
                w.write_sample(((i as f32 * 0.2).sin() * amp * 32000.0) as i16).unwrap();
            }
            w.finalize().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn target_names() {
        assert!(valid_target("all") && valid_target("KeyA") && valid_target("Digit1"));
        assert!(!valid_target("") && !valid_target("../x") && !valid_target("Key A"));
    }

    #[test]
    fn key_sound_overrides_the_all_sound() {
        let dir = temp_dir("mix");
        save(&dir, "all", &wav(2000, 0.2)).unwrap();
        save(&dir, "KeyA", &wav(3000, 0.8)).unwrap();
        assert_eq!(status(&dir), Status { has_all: true, keys: vec!["KeyA".into()] });

        let pack = pack::load(&dir, false).unwrap();
        assert_eq!(pack.info.id, PACK_ID);
        assert_eq!(pack.pick("KeyA", 0).unwrap().samples.len(), 3000);
        assert_eq!(pack.pick("KeyZ", 5).unwrap().samples.len(), 2000); // everything else: "all"
        assert_eq!(pack.pick("MetaLeft", 1).unwrap().samples.len(), 2000);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_for_all_keys_clears_single_keys() {
        let dir = temp_dir("all");
        save(&dir, "KeyA", &wav(1000, 0.5)).unwrap();
        save(&dir, "all", &wav(2000, 0.5)).unwrap();
        assert!(status(&dir).keys.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_single_keys_still_works_and_removing_the_last_removes_the_pack() {
        let dir = temp_dir("keys");
        save(&dir, "Space", &wav(1000, 0.5)).unwrap();
        let pack = pack::load(&dir, false).unwrap();
        assert!(pack.pick("KeyQ", 3).is_some()); // other keys reuse the single sound
        remove(&dir, "Space").unwrap();
        assert!(!dir.join("config.json").exists());
        assert_eq!(status(&dir), Status::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_bad_input() {
        let dir = temp_dir("bad");
        assert!(save(&dir, "../evil", &wav(1000, 0.5)).is_err());
        assert!(save(&dir, "KeyA", b"not a wav").is_err());
        assert!(save(&dir, "KeyA", &wav(10, 0.5)).is_err()); // far too short
        assert!(save(&dir, "KeyA", &wav(44_100 * 4, 0.5)).is_err()); // too long
        assert!(!dir.join("config.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
