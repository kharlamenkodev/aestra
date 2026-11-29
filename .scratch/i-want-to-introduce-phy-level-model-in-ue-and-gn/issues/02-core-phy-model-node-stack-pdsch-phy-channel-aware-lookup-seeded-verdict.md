# 02: Core PHY model: node, stack, PDSCH PHY, channel-aware lookup, seeded verdict

**Blocked by:** 01 · Generate versioned PDSCH BLER curves offline

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-core/src/lib.rs` — the engine contract style: `Response`, `InputValidity`,
>   `InvalidInput`, and how `BudgetEvaluation`/`BudgetReport` keep the core serialization-free.
> - `crates/sls-core/src/array/budget.rs` — `LinkBudget`, `BudgetRadio`, `BudgetEvaluation::budget`,
>   `BudgetReport::observation(... snr_db)`: the SNR the PHY consumes.
> - `crates/sls-server/src/workload/timeline.rs` — `TimelineWorkload::table` (ticket 04 will wire the
>   node tick loop here); read only, do not change in this ticket.

## Goal & non-goals

**Goal.** Add to `sls-core` a per-node protocol-stack abstraction: a `Node` that encapsulates one
`Stack`, whose bottom layer is a PDSCH-only `PhyLayer`. The node exposes `simulate_tick(frame, link)`
as its only drive point. A caller hands a `PhyMessage` (channel, MCS, TBS, payload) plus the
link-budget SNR to the PHY receive half and gets a deterministic `Verdict` (delivered/errored, with
BLER and goodput). The BLER lookup is channel-aware, rejects out-of-range inputs, and the outcome is
a seeded draw — no HTTP, no serialization, no stored-result getter.

**Non-goals.** No traffic source (ticket 03). No server integration (ticket 04). No multi-UE
per-node PRNG (ticket 05). No PUSCH/PDCCH/PUCCH — only `PdschPhy` is real. No effective-SINR
aggregation, waveform, GPU, or Python.

## Architecture

A `phy` module in `sls-core`, mirroring the `array`/`propagation` module style. The `Node` owns a
`Stack`; the stack's first layer is `PdschPhy`. The timeline drives a node only through
`simulate_tick` — it never reaches into layers. The receiver demultiplexes on `message.channel`,
then runs the channel-aware lookup and the seeded draw.

```rust
// crates/sls-core/src/phy.rs
pub enum PhyChannel { Pdsch }

pub struct PhyMessage {
    pub channel: PhyChannel,
    pub mcs: u8,
    pub tbs: u64,
    pub payload: Vec<u8>,
}

pub enum Verdict {
    Delivered { bler: f64, goodput: u64 },
    Errored { bler: f64 },
}

pub trait PhyLayer {
    fn receive(&self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError>;
}

pub struct Stack {
    phy: Box<dyn PhyLayer>,
}

pub struct Node {
    node_id: String,
    stack: Stack,
}

impl Node {
    /// Drive this node for one tick. The gNB transmit half and the UE receive
    /// half are both reached through this one method (the frame/link are the
    /// caller's per-tick inputs); ticket 03 adds the gNB traffic source here.
    pub fn simulate_tick(&mut self, _frame: &Value, _link: &LinkBudget) -> Result<(), PhyError> {
        todo!("tickets 03–04")
    }
}

pub struct PdschPhy {
    curves: Arc<BlerCurveRepository>,
    prng: Prng,
}

// crates/sls-core/src/phy/bler.rs
pub trait BlerCurveRepository {
    fn bler(&self, channel: PhyChannel, snr_db: f64, mcs: u8, tbs: u64) -> Result<f64, PhyError>;
}

// crates/sls-core/src/phy/prng.rs
pub struct Prng { /* seed + state */ }
impl Prng {
    pub fn new(seed: u64) -> Self;
    pub fn next_uniform(&mut self) -> f64; // u in [0, 1)
}
```

The receive path: demux on `message.channel` → `curves.bler(Pdsch, snr, mcs, tbs)` → draw
`u = prng.next_uniform()` → `if u < bler { Errored } else { Delivered }`. Out-of-range SNR/MCS/TBS
or an unknown channel is a `PhyError`, never silent interpolation.

## Files to change

- `crates/sls-core/src/phy.rs` — **new** (`Node`, `Stack`, `PhyLayer`, `PdschPhy`, `PhyMessage`, `Verdict`, `PhyChannel`, `PhyError`).
- `crates/sls-core/src/phy/bler.rs` — **new** (`BlerCurveRepository`, the typed curve data, a loader).
- `crates/sls-core/src/phy/prng.rs` — **new** (the seeded `Prng`).
- `crates/sls-core/src/lib.rs` — **modified** (`mod phy;` + re-export the public items).

## Code to write

`crates/sls-core/src/phy/bler.rs` (consumes ticket 01's JSON, keyed by `(channel, mcs, tbs)`):

```rust
#[derive(Clone, PartialEq)]
pub enum PhyChannel { Pdsch }

#[derive(Clone)]
pub struct BlerCurve {
    pub channel: PhyChannel,
    pub mcs: u8,
    pub tbs: u64,
    pub points: Vec<(f64, f64)>,   // (snr_db, bler), sorted by snr_db
}

#[derive(Clone)]
pub struct BlerCurveRepository {
    curves: BTreeMap<(PhyChannel, u8, u64), BlerCurve>,
}

impl BlerCurveRepository {
    pub fn new(curves: Vec<BlerCurve>) -> Self;
    pub fn bler(&self, channel: PhyChannel, snr_db: f64, mcs: u8, tbs: u64) -> Result<f64, PhyError>;
}
```

`crates/sls-core/src/phy.rs`:

```rust
impl PhyLayer for PdschPhy {
    fn receive(&self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        if message.channel != PhyChannel::Pdsch {
            return Err(PhyError::UnknownChannel);
        }
        let bler = self.curves.bler(message.channel, snr_db, message.mcs, message.tbs)?;
        let mut prng = self.prng.clone();
        let u = prng.next_uniform();
        Ok(if u < bler {
            Verdict::Errored { bler }
        } else {
            Verdict::Delivered { bler, goodput: message.tbs }
        })
    }
}
```

Notes for the implementer:

- Follow the core contract style: the PHY exposes no stored-result getter and no `serde`; the caller
  observes the `Verdict` as `BudgetReport` observes the budget.
- `Prng` must be `Clone` with per-instance state so a seed replays; ticket 05 derives per-node
  streams from `(job seed, node identity)`.
- `bler()` rejects: unknown channel, SNR outside the grid, unknown MCS/TBS. Never interpolate.

## Tests to write

- `bler_lookup_returns_the_committed_value` — an in-range `(Pdsch, snr, mcs, tbs)` returns the exact committed `bler`.
- `bler_lookup_rejects_out_of_range` — SNR below/above the grid, unknown MCS, unknown TBS each return `PhyError`.
- `bler_lookup_rejects_an_unknown_channel` — a non-PDSCH channel is rejected.
- `seeded_draw_is_reproducible` — a fixed seed reproduces the same verdict sequence; a different seed may differ.
- `draw_treats_bler_as_a_probability` — over many draws the error fraction approaches BLER (never a hard threshold).
- `demux_routes_on_the_channel_tag` — a Pdsch message reaches `PdschPhy`; a non-Pdsch tag is rejected before any lookup.
- `node_owns_its_stack` — a `Node` encapsulates its `Stack`; the only drive point is `simulate_tick`.

## Implementation order

1. Add `phy/prng.rs` (no dependencies).
2. Add `phy/bler.rs` (`BlerCurveRepository` + loader + `PhyError`).
3. Add `phy.rs` (`Node`, `Stack`, `PhyLayer`, `PdschPhy`, `PhyMessage`, `Verdict`).
4. Wire `mod phy;` + re-exports in `lib.rs`.
5. `mise run fmt`, `cargo clippy -p sls-core --all-targets -- -D warnings`, `cargo test -p sls-core --lib`.
6. EO/Angry audit.

## Acceptance criteria & definition of done

- [ ] `sls-core` exposes a per-node `Node` encapsulating a `Stack` with a `simulate_tick` drive point.
- [ ] `PhyLayer::receive(message, snr)` returns a deterministic `Verdict` with no HTTP/serialization.
- [ ] `BlerCurveRepository::bler(channel, snr, mcs, tbs)` is channel-aware and rejects out-of-range inputs.
- [ ] The verdict is a seeded draw (`u < BLER` ⇒ errored); BLER is a probability, not a threshold.
- [ ] Effective SNR equals the link-budget SNR; no effective-SINR aggregation.
- [ ] Unit tests cover the above; `mise run fmt` + `cargo clippy -p sls-core` + `cargo test -p sls-core --lib` green.
