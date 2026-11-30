//! Loading of Mechvibes-compatible sound packs (config version 2, `definition_method: "multi"`).
//!
//! Layout of a pack folder:
//!   config.json   - id, name, options and `definitions` (key code -> audio file + [start, duration] in ms)
//!   *.wav         - the audio files

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Debug, Deserialize)]
struct RawConfig {
    id: String,
    name: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    definition_method: String,
    #[serde(default)]
    options: RawOptions,
    #[serde(default)]
    definitions: HashMap<String, RawDef>,
    /// Thock extension: one sound that every key without its own definition plays.
    #[serde(default)]
    default_audio_file: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawOptions {
    recommended_volume: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct RawDef {
    audio_file: String,
    /// `[[start_ms, duration_ms], ...]`; the first entry is the key-down sound.
    #[serde(default)]
    timing: Vec<(f64, f64)>,
}

/// What the UI needs to list a pack, without decoding any audio.
#[derive(Debug, Clone, Serialize)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub tags: Vec<String>,
    pub recommended_volume: f32,
    /// true for packs shipped with the app, false for packs the user added
    pub builtin: bool,
    #[serde(skip)]
    pub dir: PathBuf,
}

/// One playable sound: interleaved f32 samples.
#[derive(Debug)]
pub struct Sound {
    pub channels: u16,
    pub sample_rate: u32,
    pub samples: Arc<[f32]>,
}

#[derive(Debug)]
pub struct Pack {
    pub info: PackInfo,
    sounds: HashMap<String, Arc<Sound>>,
    /// played by keys without their own sound, if the pack has one
    default: Option<Arc<Sound>>,
    /// every distinct sound, used for keys the pack does not define
    all: Vec<Arc<Sound>>,
}

impl Pack {
    pub fn sound_count(&self) -> usize {
        self.all.len() + usize::from(self.default.is_some())
    }

    /// The sound for a key code. Keys the pack does not define get one of its other
    /// sounds (chosen by `rnd`) so that every key still makes a noise.
    pub fn pick(&self, code: &str, rnd: u32) -> Option<&Arc<Sound>> {
        if let Some(s) = self.sounds.get(code) {
            return Some(s);
        }
        if let Some(s) = &self.default {
            return Some(s);
        }
        if self.all.is_empty() {
            None
        } else {
            self.all.get(rnd as usize % self.all.len())
        }
    }
}

fn read_config(dir: &Path) -> Result<RawConfig, String> {
    let path = dir.join("config.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let cfg: RawConfig =
        serde_json::from_str(&text).map_err(|e| format!("{}: invalid config: {e}", path.display()))?;
    if !cfg.definition_method.is_empty() && cfg.definition_method != "multi" {
        return Err(format!(
            "{}: definition_method \"{}\" is not supported yet (only \"multi\")",
            path.display(),
            cfg.definition_method
        ));
    }
    if cfg.id.trim().is_empty() {
        return Err(format!("{}: pack has no id", path.display()));
    }
    Ok(cfg)
}

fn info_from(cfg: &RawConfig, dir: &Path, builtin: bool) -> PackInfo {
    PackInfo {
        id: cfg.id.clone(),
        name: cfg.name.clone(),
        author: cfg.author.clone(),
        description: cfg.description.clone(),
        tags: cfg.tags.clone(),
        recommended_volume: cfg.options.recommended_volume.unwrap_or(1.0).clamp(0.0, 1.0),
        builtin,
        dir: dir.to_path_buf(),
    }
}

/// Lists all valid packs in `root` (one sub-folder per pack).
/// Broken packs are skipped; their problems are returned as messages.
pub fn scan(root: &Path, builtin: bool) -> (Vec<PackInfo>, Vec<String>) {
    let mut packs = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return (packs, problems);
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for dir in dirs {
        if !dir.join("config.json").exists() {
            continue;
        }
        match read_config(&dir) {
            Ok(cfg) => packs.push(info_from(&cfg, &dir, builtin)),
            Err(e) => problems.push(e),
        }
    }
    (packs, problems)
}

struct Decoded {
    channels: u16,
    sample_rate: u32,
    samples: Vec<f32>,
}

fn decode_wav(path: &Path) -> Result<Decoded, String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = reader.spec();
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .collect::<Result<_, _>>()
            .map_err(|e| format!("{}: {e}", path.display()))?,
        hound::SampleFormat::Int => {
            // scale integers of any bit depth (8, 16, 24, 32) to -1.0..1.0
            let max = (1i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 / max))
                .collect::<Result<_, _>>()
                .map_err(|e| format!("{}: {e}", path.display()))?
        }
    };
    Ok(Decoded { channels: spec.channels.max(1), sample_rate: spec.sample_rate, samples })
}

/// Cuts `[start_ms, start_ms + dur_ms)` out of a decoded file and fades the edges
/// a little so that cutting mid-wave never produces a click.
fn slice(d: &Decoded, start_ms: f64, dur_ms: f64) -> Sound {
    let ch = d.channels as usize;
    let total_frames = d.samples.len() / ch;
    let to_frames = |ms: f64| ((ms.max(0.0) / 1000.0) * d.sample_rate as f64).round() as usize;

    let (start, mut len) = if dur_ms > 0.0 {
        (to_frames(start_ms).min(total_frames), to_frames(dur_ms))
    } else {
        (0, total_frames)
    };
    len = len.min(total_frames - start);

    let mut out: Vec<f32> = d.samples[start * ch..(start + len) * ch].to_vec();
    let fade_in = ((d.sample_rate as usize) / 2000).min(len / 2); // 0.5 ms
    let fade_out = ((d.sample_rate as usize) / 250).min(len / 2); // 4 ms
    for i in 0..fade_in {
        let g = i as f32 / fade_in as f32;
        for c in 0..ch {
            out[i * ch + c] *= g;
        }
    }
    for i in 0..fade_out {
        let g = i as f32 / fade_out as f32;
        let frame = len - 1 - i;
        for c in 0..ch {
            out[frame * ch + c] *= g;
        }
    }
    Sound { channels: d.channels, sample_rate: d.sample_rate, samples: out.into() }
}

/// Decodes a whole pack. Files that are missing or broken are skipped, but the pack
/// only fails if nothing at all could be loaded.
pub fn load(dir: &Path, builtin: bool) -> Result<Pack, String> {
    let cfg = read_config(dir)?;
    let info = info_from(&cfg, dir, builtin);

    let mut decoded: HashMap<String, Option<Decoded>> = HashMap::new();
    let mut cache: HashMap<String, Arc<Sound>> = HashMap::new();
    let mut sounds: HashMap<String, Arc<Sound>> = HashMap::new();
    let mut all: Vec<Arc<Sound>> = Vec::new();

    // iterate in a stable order so `all` is reproducible
    let mut keys: Vec<&String> = cfg.definitions.keys().collect();
    keys.sort();

    for key in keys {
        let def = &cfg.definitions[key];
        // never follow paths out of the pack folder
        if def.audio_file.contains("..") || def.audio_file.contains('/') || def.audio_file.contains('\\') {
            continue;
        }
        let (start, dur) = def.timing.first().copied().unwrap_or((0.0, 0.0));
        let cache_key = format!("{}|{:.3}|{:.3}", def.audio_file, start, dur);

        let sound = if let Some(s) = cache.get(&cache_key) {
            s.clone()
        } else {
            let file = decoded
                .entry(def.audio_file.clone())
                .or_insert_with(|| decode_wav(&dir.join(&def.audio_file)).ok());
            let Some(d) = file.as_ref() else { continue };
            let s = Arc::new(slice(d, start, dur));
            if s.samples.is_empty() {
                continue;
            }
            all.push(s.clone());
            cache.insert(cache_key, s.clone());
            s
        };
        sounds.insert(key.clone(), sound);
    }

    let mut default = None;
    if let Some(file) = cfg.default_audio_file.as_deref() {
        if !(file.contains("..") || file.contains('/') || file.contains('\\')) {
            if let Ok(d) = decode_wav(&dir.join(file)) {
                let s = slice(&d, 0.0, 0.0);
                if !s.samples.is_empty() {
                    default = Some(Arc::new(s));
                }
            }
        }
    }

    if sounds.is_empty() && default.is_none() {
        return Err(format!("{}: no playable sounds found", dir.display()));
    }
    Ok(Pack { info, sounds, default, all })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packs_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sound-packs")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("thock-pack-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn write_wav(path: &Path, rate: u32, channels: u16, bits: u16, frames: usize) {
        let spec = hound::WavSpec { channels, sample_rate: rate, bits_per_sample: bits, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        let amp = ((1i64 << (bits - 1)) - 1) as f64 * 0.5;
        for i in 0..frames {
            let v = ((i as f64 * 0.2).sin() * amp) as i32;
            for _ in 0..channels {
                w.write_sample(v).unwrap();
            }
        }
        w.finalize().unwrap();
    }

    #[test]
    fn all_shipped_packs_load() {
        let root = packs_root();
        if !root.exists() {
            return;
        }
        let (infos, problems) = scan(&root, true);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(infos.len() >= 6);
        for info in infos {
            let pack = load(&info.dir, true).unwrap_or_else(|e| panic!("{}: {e}", info.id));
            assert!(pack.sound_count() >= 1, "{}", info.id);
            for code in ["KeyA", "Space", "Enter", "Backspace", "Digit1"] {
                let s = pack.pick(code, 0).unwrap_or_else(|| panic!("{} has no {code}", info.id));
                assert!(!s.samples.is_empty());
                assert!(s.samples.iter().all(|v| v.is_finite() && v.abs() <= 1.0001));
            }
            // a key the pack does not define still gets a sound
            assert!(pack.pick("MetaLeft", 7).is_some());
        }
    }

    #[test]
    fn slicing_respects_timing_and_channels() {
        let dir = temp_dir("slice");
        write_wav(&dir.join("a.wav"), 48000, 2, 16, 48000); // 1 second stereo
        fs::write(
            dir.join("config.json"),
            r#"{"id":"t","name":"T","definition_method":"multi","definitions":{
                "KeyA":{"audio_file":"a.wav","timing":[[100,50]]},
                "KeyB":{"audio_file":"a.wav"}}}"#,
        )
        .unwrap();
        let pack = load(&dir, false).unwrap();
        let a = pack.pick("KeyA", 0).unwrap();
        assert_eq!(a.channels, 2);
        assert_eq!(a.samples.len(), 2400 * 2); // 50 ms at 48 kHz, two channels
        let b = pack.pick("KeyB", 0).unwrap();
        assert_eq!(b.samples.len(), 48000 * 2); // no timing -> whole file
        // the cut edges are faded to silence
        assert_eq!(a.samples[0], 0.0);
        assert!(a.samples[a.samples.len() - 2].abs() < 0.01);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handles_24_bit_audio() {
        let dir = temp_dir("bits24");
        write_wav(&dir.join("a.wav"), 96000, 1, 24, 9600);
        fs::write(
            dir.join("config.json"),
            r#"{"id":"t","name":"T","definitions":{"KeyA":{"audio_file":"a.wav","timing":[[0,50]]}}}"#,
        )
        .unwrap();
        let pack = load(&dir, false).unwrap();
        let s = pack.pick("KeyA", 0).unwrap();
        let peak = s.samples.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.3 && peak <= 0.51, "peak {peak}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unsupported_format_and_path_escapes() {
        let dir = temp_dir("bad");
        fs::write(dir.join("config.json"), r#"{"id":"t","name":"T","definition_method":"single","definitions":{}}"#).unwrap();
        assert!(load(&dir, false).unwrap_err().contains("not supported"));

        write_wav(&dir.join("a.wav"), 48000, 1, 16, 4800);
        fs::write(
            dir.join("config.json"),
            r#"{"id":"t","name":"T","definitions":{"KeyA":{"audio_file":"../a.wav"}}}"#,
        )
        .unwrap();
        assert!(load(&dir, false).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_skips_broken_packs() {
        let root = temp_dir("scan");
        fs::create_dir_all(root.join("broken")).unwrap();
        fs::write(root.join("broken/config.json"), "nope").unwrap();
        fs::create_dir_all(root.join("empty-folder")).unwrap();
        let (infos, problems) = scan(&root, false);
        assert!(infos.is_empty());
        assert_eq!(problems.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }
}
