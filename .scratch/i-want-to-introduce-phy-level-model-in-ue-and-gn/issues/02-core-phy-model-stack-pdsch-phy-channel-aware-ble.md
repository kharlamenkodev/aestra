# 02: Core PHY model: node, stack, PDSCH PHY, channel-aware lookup, seeded verdict

**Blocked by:** 01 (the committed `bler-curves.json` and its shape).

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-core/src/lib.rs` — `InputValidity`, `InvalidInput { field, value, minimum, maximum }`, `Response`, `Element`, `Parameters`: the crate's trait + typed-error + finite-envelope style.
> - `crates/sls-core/src/array/budget.rs` — `BudgetReport` (caller-owned `type Observation`), `BudgetEvaluation::budget<R: BudgetReport>`, and the `BudgetError` enum with `Display` + `Error::source()`: the exact "one-method contract + report port + causal error enum" pattern to mirror.
> - `crates/sls-core/src/array.rs` — `ArrayLink` / `ArrayResponse` / `PositionedArray`: private fields accessed freely inside one module file (this is why the PHY module is one file).
> - `crates/sls-core/tests/budget.rs` — the `Scenario`/`Reference` fixture structs, `assert_eq!(..., "message")` with one assertion per test, and `include_str!` fixture loading.
> - `crates/sls-core/Cargo.toml` — `serde_json` is the only dev-dependency (integration tests build JSON fixtures).
> - `deny.toml` — license allowlist `MIT`/`Apache-2.0`/`Unicode-3.0`; add no dependencies (the PRNG is hand-rolled safe Rust).
> - `.scratch/phy-layer-pdsch/spec.md` — the PHY contract: `bler(channel, snr, mcs, tbs)`, tag-based demux, seeded draw, out-of-range rejection, one PHY per node.
> - `docs/science/reference/pdsch-bler/bler-curves.json` — the committed curve data (ticket 01); its `curves[]` entries are `{channel, mcs, qm, tbs_bits, snr_db[], bler[]}`. The server loads it in ticket 03; this ticket's tests use a small in-memory `BlerCurve`.

## Goal & non-goals

**Goal:** Add the PDSCH-only physical layer to `sls-core` as a per-node `Node` that encapsulates a
`Stack` whose bottom layer is a `PdschPhy`. A caller hands a `PhyMessage` (channel, MCS, TBS,
payload) plus a link-budget SNR in dB and receives a deterministic delivered/errored verdict from a
channel-aware `BlerCurveRepository` lookup and an explicit seeded draw. Everything lives in the
numerical engine, tested at the public core boundary with no HTTP.

**Non-goals:** No server/HTTP/CLI/UI change (ticket 03), no timeline or `simulate_tick` loop (ticket
03), no multi-UE independence (ticket 04), no CBR traffic source (ticket 03), no JSON loading of the
committed curves (the server does that in ticket 03; this ticket uses an in-memory fixture). Only the
`Pdsch` channel exists; PUSCH/PDCCH/PUCCH are later tickets.

## Architecture

Everything goes in one module, `crates/sls-core/src/phy.rs`, mirroring `array.rs` (private fields are
shared across the whole file, so `PdschPhy::receive` can read `PhyMessage`'s private fields directly).
The public contract uses the existing **report port** pattern: `PhyLayer::receive` is generic over a
`VerdictReport` the caller implements, so the core stores no result bag and has no serialization.

Object graph: `Node { node_id, stack }` → `Stack { phy: PdschPhy }` → `PdschPhy { curves:
BlerCurveRepository }`. The `PhyMessage` carries a `Channel` tag; the lookup is
`BlerCurveRepository::bler(channel, snr_db, mcs, tbs_bits)` (channel-aware, so later channels add a
variant and a curve family without a new signature). The stochastic verdict is split into a pure
decision (`receive(..., draw)`) plus a deterministic `Prng` the caller draws from, so the verdict is
reproducible given `(seed, message, snr_db)`.

Key signatures (exact, as written below):

```rust
pub enum Channel { Pdsch }

pub struct PhyMessage { /* channel, mcs: u8, tbs_bits: u32, payload: Vec<u8> */ }
impl PhyMessage {
    pub fn new(channel: Channel, mcs: u8, tbs_bits: u32, payload: Vec<u8>) -> Self;
    pub fn channel(&self) -> Channel;
    pub fn payload(&self) -> &[u8];
}

pub struct Prng { /* state: u64 */ }
impl Prng {
    pub fn new(seed: u64) -> Self;
    pub fn uniform(&self) -> (f64, Prng);   // value in [0, 1) and advanced generator
}

pub struct BlerCurve { /* channel, mcs, tbs_bits, snr_db: Vec<f64>, bler: Vec<f64> */ }
impl BlerCurve { pub fn new(channel: Channel, mcs: u8, tbs_bits: u32, snr_db: Vec<f64>, bler: Vec<f64>) -> Self; }

pub struct BlerCurveRepository { /* curves: Vec<BlerCurve> */ }
impl BlerCurveRepository {
    pub fn new(curves: Vec<BlerCurve>) -> Self;
    pub fn supports(&self, channel: Channel, mcs: u8, tbs_bits: u32) -> Result<(), PhyError>;
    pub fn bler(&self, channel: Channel, snr_db: f64, mcs: u8, tbs_bits: u32) -> Result<f64, PhyError>;
}

pub trait VerdictReport {
    type Observation;
    fn observation(&self, delivered: bool, bler: f64, snr_db: f64) -> Self::Observation;
}
pub trait PhyLayer {
    fn receive<R: VerdictReport>(&self, message: &PhyMessage, snr_db: f64, draw: f64, report: &R) -> Result<R::Observation, PhyError>;
    fn transmit(&self, mcs: u8, tbs_bits: u32, payload: Vec<u8>) -> Result<PhyMessage, PhyError>;
}
pub struct PdschPhy { /* curves: BlerCurveRepository */ }
impl PdschPhy { pub fn new(curves: BlerCurveRepository) -> Self; }
impl PhyLayer for PdschPhy { /* receive + transmit */ }

pub struct Stack { /* phy: PdschPhy */ }
impl Stack { pub fn new(phy: PdschPhy) -> Self; pub fn receive<R: VerdictReport>(...); pub fn transmit(...); }

pub struct Node { /* node_id: String, stack: Stack */ }
impl Node {
    pub fn new(node_id: String, stack: Stack) -> Self;
    pub fn node_id(&self) -> &str;
    pub fn receive<R: VerdictReport>(...);
    pub fn transmit(...);
}

pub enum PhyError {
    UnsupportedMcs(u8),
    UnsupportedTbs(u32),
    SnrOutOfRange { value: f64, minimum: f64, maximum: f64 },
    InvalidDraw { value: f64 },
    InconsistentCurve,
}
```

## Files to change

- **new** `crates/sls-core/src/phy.rs` — the whole PHY module (Channel, PhyMessage, Prng, BlerCurve,
  BlerCurveRepository, VerdictReport, PhyLayer, PhyError, PdschPhy, Stack, Node).
- **modified** `crates/sls-core/src/lib.rs` — declare `mod phy;` and re-export its public items.
- **new** `crates/sls-core/tests/phy.rs` — the public-boundary integration tests.

## Code to write

`crates/sls-core/src/phy.rs` (complete):

```rust
//! PDSCH-only physical layer: per-node stack, channel-aware BLER lookup, seeded verdict.

/// Physical channel discriminator for channel-aware BLER curve selection.
///
/// Only the downlink shared channel exists in this milestone; later channels add
/// a variant plus their own curve family without changing the lookup signature.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Channel {
    /// PDSCH: downlink shared data channel, LDPC-coded (TS 38.212).
    Pdsch,
}

/// One transport block handed to the receiving PHY, tagged with its channel.
#[derive(Clone)]
pub struct PhyMessage {
    channel: Channel,
    mcs: u8,
    tbs_bits: u32,
    payload: Vec<u8>,
}
impl PhyMessage {
    /// Bind a channel tag, MCS index, transport-block size and opaque payload
    /// without validation or calculation.
    pub fn new(channel: Channel, mcs: u8, tbs_bits: u32, payload: Vec<u8>) -> Self {
        Self {
            channel,
            mcs,
            tbs_bits,
            payload,
        }
    }

    /// The physical channel tag the receive path demultiplexes on.
    pub fn channel(&self) -> Channel {
        self.channel
    }

    /// The opaque transport-block payload bytes.
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

/// Deterministic seeded generator producing uniform values in `[0, 1)`.
#[derive(Clone)]
pub struct Prng {
    state: u64,
}
impl Prng {
    /// Bind a seed; construction performs no draw.
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
        }
    }

    /// Draw a uniform value in `[0, 1)` and return the advanced generator.
    pub fn uniform(&self) -> (f64, Prng) {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let value = (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / 9_007_199_254_740_992.0;
        (value, Prng { state: x })
    }
}

/// One (channel, MCS, TBS) AWGN BLER curve as parallel ascending SNR/BLER grids.
#[derive(Clone)]
pub struct BlerCurve {
    channel: Channel,
    mcs: u8,
    tbs_bits: u32,
    snr_db: Vec<f64>,
    bler: Vec<f64>,
}
impl BlerCurve {
    /// Bind a curve's channel, MCS, TBS and parallel SNR/BLER grids.
    pub fn new(channel: Channel, mcs: u8, tbs_bits: u32, snr_db: Vec<f64>, bler: Vec<f64>) -> Self {
        Self {
            channel,
            mcs,
            tbs_bits,
            snr_db,
            bler,
        }
    }
}

/// Immutable, versioned, channel-aware BLER curve repository.
#[derive(Clone)]
pub struct BlerCurveRepository {
    curves: Vec<BlerCurve>,
}
impl BlerCurveRepository {
    /// Bind the committed curve set without validation or calculation.
    pub fn new(curves: Vec<BlerCurve>) -> Self {
        Self { curves }
    }

    fn curve(&self, channel: Channel, mcs: u8, tbs_bits: u32) -> Result<&BlerCurve, PhyError> {
        self.curves
            .iter()
            .find(|curve| curve.channel == channel && curve.mcs == mcs && curve.tbs_bits == tbs_bits)
            .ok_or_else(|| {
                if self
                    .curves
                    .iter()
                    .any(|curve| curve.channel == channel && curve.mcs == mcs)
                {
                    PhyError::UnsupportedTbs(tbs_bits)
                } else {
                    PhyError::UnsupportedMcs(mcs)
                }
            })
    }

    /// Validate that an MCS and TBS have a committed curve (used by `transmit`).
    pub fn supports(&self, channel: Channel, mcs: u8, tbs_bits: u32) -> Result<(), PhyError> {
        self.curve(channel, mcs, tbs_bits).map(|_| ())
    }

    /// Interpolate the BLER at a given SNR (linear between ascending grid points).
    ///
    /// Rejects SNR outside the generated grid, unknown MCS/TBS, and empty or
    /// mismatched grids; there is no cross-MCS or cross-TBS interpolation.
    pub fn bler(
        &self,
        channel: Channel,
        snr_db: f64,
        mcs: u8,
        tbs_bits: u32,
    ) -> Result<f64, PhyError> {
        let curve = self.curve(channel, mcs, tbs_bits)?;
        if curve.snr_db.is_empty() || curve.snr_db.len() != curve.bler.len() {
            return Err(PhyError::InconsistentCurve);
        }
        let minimum = curve.snr_db[0];
        let maximum = curve.snr_db[curve.snr_db.len() - 1];
        if !snr_db.is_finite() || snr_db < minimum || snr_db > maximum {
            return Err(PhyError::SnrOutOfRange {
                value: snr_db,
                minimum,
                maximum,
            });
        }
        for index in 0..curve.snr_db.len() - 1 {
            let low = curve.snr_db[index];
            let high = curve.snr_db[index + 1];
            if snr_db <= high {
                let fraction = (snr_db - low) / (high - low);
                return Ok(curve.bler[index] + fraction * (curve.bler[index + 1] - curve.bler[index]));
            }
        }
        Ok(curve.bler[curve.bler.len() - 1])
    }
}

/// A caller-owned representation of one transport-block delivery verdict.
pub trait VerdictReport {
    /// The caller's representation, independent of the numerical engine.
    type Observation;
    /// Represent the verdict: delivered flag, the BLER used, and the input SNR.
    fn observation(&self, delivered: bool, bler: f64, snr_db: f64) -> Self::Observation;
}

/// Physical-layer contract: transmit and receive one tagged transport block.
pub trait PhyLayer {
    /// Decide delivery from the BLER lookup and an explicit uniform draw.
    fn receive<R: VerdictReport>(
        &self,
        message: &PhyMessage,
        snr_db: f64,
        draw: f64,
        report: &R,
    ) -> Result<R::Observation, PhyError>;
    /// Build a PDSCH transport-block message for a supported MCS and TBS.
    fn transmit(&self, mcs: u8, tbs_bits: u32, payload: Vec<u8>) -> Result<PhyMessage, PhyError>;
}

/// Original scientific cause retained without fabricated finite output.
#[derive(Debug, PartialEq)]
pub enum PhyError {
    /// MCS index outside the generated Table 1 curve set.
    UnsupportedMcs(u8),
    /// Transport-block size outside the generated curve set.
    UnsupportedTbs(u32),
    /// SNR outside the generated grid; no extrapolation is allowed.
    SnrOutOfRange {
        /// The rejected SNR in dB.
        value: f64,
        /// The generated grid's inclusive lower bound in dB.
        minimum: f64,
        /// The generated grid's inclusive upper bound in dB.
        maximum: f64,
    },
    /// The uniform draw is not in `[0, 1)`.
    InvalidDraw {
        /// The rejected draw.
        value: f64,
    },
    /// A curve's parallel SNR/BLER grids are empty or mismatched.
    InconsistentCurve,
}
impl std::fmt::Display for PhyError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedMcs(mcs) => write!(output, "unsupported MCS index {mcs}"),
            Self::UnsupportedTbs(tbs) => {
                write!(output, "unsupported transport-block size {tbs} bits")
            }
            Self::SnrOutOfRange {
                value,
                minimum,
                maximum,
            } => write!(output, "snr_db: observed {value}; expected [{minimum}, {maximum}]"),
            Self::InvalidDraw { value } => write!(output, "draw: observed {value}; expected [0, 1)"),
            Self::InconsistentCurve => write!(output, "inconsistent BLER curve grids"),
        }
    }
}
impl std::error::Error for PhyError {}

/// PDSCH-only physical layer: LDPC data channel with a seeded BLER verdict.
pub struct PdschPhy {
    curves: BlerCurveRepository,
}
impl PdschPhy {
    /// Bind the committed curve repository without validation or calculation.
    pub fn new(curves: BlerCurveRepository) -> Self {
        Self { curves }
    }
}
impl PhyLayer for PdschPhy {
    fn receive<R: VerdictReport>(
        &self,
        message: &PhyMessage,
        snr_db: f64,
        draw: f64,
        report: &R,
    ) -> Result<R::Observation, PhyError> {
        if !draw.is_finite() || !(0.0..1.0).contains(&draw) {
            return Err(PhyError::InvalidDraw { value: draw });
        }
        let bler = self
            .curves
            .bler(message.channel, snr_db, message.mcs, message.tbs_bits)?;
        Ok(report.observation(draw >= bler, bler, snr_db))
    }

    fn transmit(&self, mcs: u8, tbs_bits: u32, payload: Vec<u8>) -> Result<PhyMessage, PhyError> {
        self.curves.supports(Channel::Pdsch, mcs, tbs_bits)?;
        Ok(PhyMessage::new(Channel::Pdsch, mcs, tbs_bits, payload))
    }
}

/// A node's protocol stack; its first (bottom) layer is the PDSCH-only PHY.
pub struct Stack {
    phy: PdschPhy,
}
impl Stack {
    /// Bind the PHY layer without validation or calculation.
    pub fn new(phy: PdschPhy) -> Self {
        Self { phy }
    }

    /// Decide delivery of one tagged transport block.
    pub fn receive<R: VerdictReport>(
        &self,
        message: &PhyMessage,
        snr_db: f64,
        draw: f64,
        report: &R,
    ) -> Result<R::Observation, PhyError> {
        self.phy.receive(message, snr_db, draw, report)
    }

    /// Build a PDSCH transport-block message.
    pub fn transmit(
        &self,
        mcs: u8,
        tbs_bits: u32,
        payload: Vec<u8>,
    ) -> Result<PhyMessage, PhyError> {
        self.phy.transmit(mcs, tbs_bits, payload)
    }
}

/// One network node encapsulating its protocol stack.
pub struct Node {
    node_id: String,
    stack: Stack,
}
impl Node {
    /// Bind a node identity and stack without validation or calculation.
    pub fn new(node_id: String, stack: Stack) -> Self {
        Self { node_id, stack }
    }

    /// The stable node identity (used later for per-node PRNG streams).
    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// Decide delivery of one tagged transport block.
    pub fn receive<R: VerdictReport>(
        &self,
        message: &PhyMessage,
        snr_db: f64,
        draw: f64,
        report: &R,
    ) -> Result<R::Observation, PhyError> {
        self.stack.receive(message, snr_db, draw, report)
    }

    /// Build a PDSCH transport-block message.
    pub fn transmit(
        &self,
        mcs: u8,
        tbs_bits: u32,
        payload: Vec<u8>,
    ) -> Result<PhyMessage, PhyError> {
        self.stack.transmit(mcs, tbs_bits, payload)
    }
}
```

`crates/sls-core/src/lib.rs` — append at the end (after the existing `pub use array::{...};`):

```rust
mod phy;
pub use phy::{
    BlerCurve, BlerCurveRepository, Channel, Node, PdschPhy, PhyError, PhyLayer, PhyMessage, Prng,
    Stack, VerdictReport,
};
```

**Notes for the implementer**

- Mirror `array/budget.rs`: the `receive` method is generic over `R: VerdictReport` so the core stores
  no result bag and the caller owns the representation — do not add a `Verdict` struct with getters.
- Keep everything in the one `phy.rs` module so `PdschPhy` can read `PhyMessage`'s private fields (the
  existing `array.rs` does the same for `ArrayLink`/`PositionedArray`).
- The `draw: f64` parameter keeps `receive` a pure function; the `Prng` is drawn by the caller (and
  later, by the timeline in ticket 03). This is the "seeded PRNG at the PHY outcome boundary" seam.
- `Prng` is a safe-Rust xorshift64*; the workspace forbids `unsafe` and has no `rand` dependency, so
  do not add one. The seed constant avoids the zero-state fixed point.
- `Channel` has only `Pdsch` now; adding PUSCH/PDCCH/PUCCH later adds a variant, a curve family, and a
  real demux dispatch, without changing `bler(channel, ...)`.
- `payload` is opaque (the demux and verdict never inspect it); its `payload()` accessor exists for
  round-trip tests and to avoid a dead field. `mcs`/`tbs_bits`/`channel` are read by `receive`.
- Interpolation is linear only between adjacent SNR grid points; below/above the grid, unknown
  MCS/TBS, and empty/mismatched grids are rejected. No cross-MCS or cross-TBS interpolation.
- Every public item needs a doc comment (`missing_docs = "warn"` is denied in CI).
- These core tests use a small in-memory `BlerCurve`, not the committed `bler-curves.json`; the server
  loads that file in ticket 03.

## Tests to write

All in `crates/sls-core/tests/phy.rs`, one assertion per test (a two-point curve — BLER `1.0` at
`0 dB`, `0.0` at `10 dB` — for MCS 0/TBS 1024 and MCS 1/TBS 4096; `Verdict` reports `(bool, f64)`):

- `delivers_when_the_draw_is_above_the_bler` — draw `0.9` at `5 dB` (BLER `0.5`) → `Ok((true, 0.5))`.
- `errors_when_the_draw_is_below_the_bler` — draw `0.1` at `5 dB` → `Ok((false, 0.5))`.
- `interpolates_bler_between_grid_points` — `7.5 dB` interpolates to BLER `0.25`.
- `returns_the_exact_grid_bler_at_a_grid_snr` — `0 dB` returns exactly `1.0`.
- `rejects_snr_below_the_generated_grid` — `-1.0 dB` → `Err(SnrOutOfRange { minimum: 0.0, maximum: 10.0 })`.
- `rejects_snr_above_the_generated_grid` — `11.0 dB` → the matching `Err`.
- `rejects_nonfinite_snr` — `f64::NAN` → `Err` whose `Display` is `"snr_db: observed NaN; expected [0, 10]"`.
- `rejects_an_unknown_mcs` — MCS `99` → `Err(UnsupportedMcs(99))`.
- `rejects_an_unknown_tbs` — TBS `9999` → `Err(UnsupportedTbs(9999))`.
- `rejects_an_out_of_range_draw` — draw `1.0` → `Err(InvalidDraw { value: 1.0 })`.
- `transmit_builds_a_pdsch_message` — `transmit(0, 1024, ..)` returns a message with `channel() == Channel::Pdsch`.
- `transmit_round_trips_the_payload` — `transmit(0, 1024, vec![1, 2, 3])` returns `payload() == [1, 2, 3]`.
- `transmit_rejects_an_unsupported_mcs` — `transmit(99, 1024, ..)` → `Err(UnsupportedMcs(99))`.
- `prng_is_deterministic_for_a_seed` — `Prng::new(42).uniform().0` equals itself across two constructions.
- `prng_draw_is_within_the_unit_interval` — `Prng::new(7).uniform().0` lies in `[0, 1)`.
- `node_receive_delegates_to_its_stack` — `Node::receive` at `5 dB`/draw `0.9` → `Ok((true, 0.5))`.
- `node_retains_its_identity` — `Node::new("ue_1", ..).node_id() == "ue_1"`.
- `seeded_verdict_is_reproducible` — the same seed's first draw yields the same verdict twice.

## Implementation order

1. Create `crates/sls-core/src/phy.rs` with `Channel`, `PhyMessage`, `Prng`, `BlerCurve`,
   `BlerCurveRepository`, `VerdictReport`, `PhyLayer`, `PhyError`, `PdschPhy`, `Stack`, `Node`.
2. Edit `crates/sls-core/src/lib.rs`: add `mod phy;` and the `pub use phy::{...};` block.
3. Write `crates/sls-core/tests/phy.rs` with the fixtures and the named tests above.
4. Run `cargo test -p sls-core --test phy` and fix until green.
5. Run `mise run fmt` (rustfmt formats `phy.rs` and the test file).
6. Run `mise run ci` (must stay green; `clippy -D warnings`, `missing_docs`, `typos`, and coverage gates all apply).

## Acceptance criteria & definition of done

- [ ] `crates/sls-core/src/phy.rs` and `crates/sls-core/tests/phy.rs` exist; `lib.rs` re-exports the public PHY items.
- [ ] A caller can construct a `Node` → `Stack` → `PdschPhy` → `BlerCurveRepository`, hand a `PhyMessage` plus an SNR in dB and a draw, and receive a deterministic delivered/errored verdict with no HTTP.
- [ ] The BLER lookup is channel-aware and rejects SNR outside the grid, unknown MCS/TBS, and an out-of-range draw (`PhyError` variants).
- [ ] `Prng` is deterministic for a seed and yields draws in `[0, 1)`.
- [ ] No new dependency is added to `Cargo.toml` (safe-Rust PRNG only).
- [ ] Every public item has a doc comment; `mise run fmt` and `mise run ci` both pass.