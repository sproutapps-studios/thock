/// Tiny xorshift generator. Sound variation does not need real randomness,
/// and this keeps the audio thread free of extra dependencies.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    pub fn from_time() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32))
            .unwrap_or(1);
        Rng::new(nanos)
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform float in 0.0..1.0
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_are_in_range_and_vary() {
        let mut r = Rng::new(42);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..1000 {
            let f = r.next_f32();
            assert!((0.0..1.0).contains(&f));
            seen.insert((f * 1000.0) as u32);
        }
        assert!(seen.len() > 200);
    }

    #[test]
    fn zero_seed_does_not_get_stuck() {
        let mut r = Rng::new(0);
        assert_ne!(r.next_u32(), r.next_u32());
    }
}
