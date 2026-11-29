/// The uniform-draw contract at the PHY verdict boundary.
///
/// The verdict compares one draw against the looked-up BLER; a deterministic
/// fake stream can be supplied at this seam to pin the draw in a test.
pub trait DrawStream {
    /// The next uniform draw in `[0, 1)`.
    fn next_uniform(&mut self) -> f64;
}

/// A seeded uniform-draw stream with per-instance state.
///
/// The stream is the splitmix64 generator: deterministic given its seed,
/// so a cloned or re-seeded stream replays the identical draw sequence.
/// A later milestone derives one stream per node from the job seed and the
/// node identity, keeping verdicts independent across nodes while the whole
/// run stays reproducible from the recorded seed.
#[derive(Clone)]
pub struct Prng {
    state: u64,
}
impl Prng {
    /// Bind the stream seed without drawing.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }
}
impl DrawStream for Prng {
    fn next_uniform(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // The shifted value fits 53 bits, so the conversion to binary64 is exact.
        (z >> 11) as f64 / 9_007_199_254_740_992.0
    }
}
