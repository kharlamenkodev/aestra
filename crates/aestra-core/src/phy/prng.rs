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
/// [`Prng::for_node`] derives one stream per node from the job seed and the
/// node identity, keeping verdicts independent across nodes while the whole
/// run stays reproducible from the recorded seed. [`Prng::for_link`] derives
/// one stream per directed link, keeping a shared receiver's verdicts
/// independent across its transmitters.
#[derive(Clone)]
pub struct Prng {
    state: u64,
}
impl Prng {
    /// Bind the stream seed without drawing.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }
    /// Derive a per-node stream from the job seed and the node identity.
    ///
    /// The seed is the job seed folded with the FNV-1a hash of the node
    /// identity, so two node identities never share a stream, yet each
    /// stream reproduces exactly from `(job_seed, node_id)`.
    pub fn for_node(job_seed: u64, node_id: &str) -> Self {
        let mut identity: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in node_id.as_bytes() {
            identity = (identity ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        Self::new(job_seed ^ identity)
    }
    /// Derive a stream for one receiver's view of one transmitter link, so the
    /// gNodeB's uplink verdicts are independent per UE while the run reproduces
    /// from `(job_seed, receiver_id, transmitter_id)`.
    pub fn for_link(job_seed: u64, receiver: &str, transmitter: &str) -> Self {
        let key = format!("{receiver}->{transmitter}");
        Self::for_node(job_seed, &key)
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
