//! Platform-independent core of Thock: sound packs, key names, settings.
//! Everything that touches the OS (keyboard hook, audio device, tray) lives in `src-tauri`.

pub mod custom;
pub mod keymap;
pub mod pack;
pub mod rng;
pub mod settings;

/// Playback speed for a random pitch shift.
/// `variation` is the user slider (0.0..=1.0), `r` is a random number in 0.0..1.0.
/// At full variation the speed moves by at most +-12 %.
pub fn pitch_factor(variation: f32, r: f32) -> f32 {
    let v = variation.clamp(0.0, 1.0);
    1.0 + (r.clamp(0.0, 1.0) * 2.0 - 1.0) * v * 0.12
}

/// Highest per-key pitch shift in either direction, in semitones (+-12 = one octave).
pub const MAX_KEY_SEMITONES: f32 = 12.0;

/// Playback speed for a per-key pitch given in semitones (0 = unchanged, +12 = twice as fast).
/// Like a tape: higher pitch also means a slightly shorter click.
pub fn semitone_factor(semitones: f32) -> f32 {
    let st = if semitones.is_finite() { semitones.clamp(-MAX_KEY_SEMITONES, MAX_KEY_SEMITONES) } else { 0.0 };
    2f32.powf(st / 12.0)
}

/// How much louder the slider's top position is than the pack's own level (about +12 dB).
/// The extra headroom is for people whose own keyboard is loud; loud peaks go through
/// `soft_clip`, so it gets loud without turning into harsh crackling.
pub const LOUDNESS: f32 = 4.0;

/// Final amplitude from the master slider (0.0..=1.0) and the pack's recommended volume.
/// The slider is squared so the lower half is usable for quiet typing.
pub fn gain(master: f32, pack_recommended: f32) -> f32 {
    let m = master.clamp(0.0, 1.0);
    m * m * pack_recommended.clamp(0.0, 1.0) * LOUDNESS
}

/// Smooth limiter: values up to 0.6 pass unchanged, louder values bend towards +-1.0
/// instead of being cut off flat.
pub fn soft_clip(x: f32) -> f32 {
    const KNEE: f32 = 0.6;
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        x.signum() * (KNEE + (1.0 - KNEE) * ((a - KNEE) / (1.0 - KNEE)).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_is_neutral_without_variation() {
        assert_eq!(pitch_factor(0.0, 0.0), 1.0);
        assert_eq!(pitch_factor(0.0, 1.0), 1.0);
    }

    #[test]
    fn pitch_stays_within_twelve_percent() {
        assert!((pitch_factor(1.0, 0.0) - 0.88).abs() < 1e-6);
        assert!((pitch_factor(1.0, 1.0) - 1.12).abs() < 1e-6);
        assert!((pitch_factor(1.0, 0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn semitones_double_and_halve() {
        assert_eq!(semitone_factor(0.0), 1.0);
        assert!((semitone_factor(12.0) - 2.0).abs() < 1e-6);
        assert!((semitone_factor(-12.0) - 0.5).abs() < 1e-6);
        assert!((semitone_factor(1.0) - 1.059_463).abs() < 1e-5);
    }

    #[test]
    fn semitones_are_clamped_and_safe() {
        assert!((semitone_factor(99.0) - 2.0).abs() < 1e-6);
        assert_eq!(semitone_factor(f32::NAN), 1.0);
    }

    #[test]
    fn gain_is_silent_at_zero_and_clamped() {
        assert_eq!(gain(0.0, 1.0), 0.0);
        assert!((gain(2.0, 1.0) - LOUDNESS).abs() < 1e-6);
        assert!((gain(0.5, 0.8) - 0.8).abs() < 1e-6);
    }

    #[test]
    fn soft_clip_never_exceeds_one_and_keeps_quiet_sound() {
        assert_eq!(soft_clip(0.3), 0.3);
        assert_eq!(soft_clip(-0.5), -0.5);
        for x in [0.7_f32, 1.0, 2.0, 10.0, 1000.0] {
            let y = soft_clip(x);
            assert!(y > 0.6 && y <= 1.0, "{x} -> {y}");
            assert_eq!(soft_clip(-x), -y);
        }
        assert!(soft_clip(0.9) > soft_clip(0.7)); // still rising
    }
}
