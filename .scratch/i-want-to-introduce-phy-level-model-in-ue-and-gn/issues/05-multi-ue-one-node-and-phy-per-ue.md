# 05: Multi-UE: one node and PHY per UE

**Blocked by:** 04 · Server timeline integration for a single UE with traffic load

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-server/src/workload/timeline.rs` — `table()` already loops `for ue_id in &ue_ids`,
>   building a fresh `ArrayLink`/`LinkBudget` per UE each tick (the per-link independence you extend).
> - `crates/sls-core/src/phy.rs` / `phy/prng.rs` — `Node`, `Stack`, `PdschPhy`, `Prng` from tickets
>   02–04, where per-node streams belong.
> - `crates/sls-core/src/phy/traffic.rs` — the gNB `CbrTrafficSource` (unchanged here).

## Goal & non-goals

**Goal.** A multi-UE scenario gives each UE its own `Node` (stack + PHY) instance, bound to that UE's
own link-budget SNR and its own per-node PRNG stream derived from `(job seed, node identity)`. All
UEs share one immutable `BlerCurveRepository` per job. Adding or removing a UE cannot change another
UE's verdict, and the run stays reproducible from the single recorded seed.

**Non-goals.** No new PHY/traffic behavior (tickets 02–03). No per-UE curve data — one shared
immutable repository. No cross-UE interference or scheduling.

## Architecture

The PHY is per-node, not a singleton. For one gNB and M UEs there are M+1 `Node`s, M+1 stacks, and
M+1 PHY instances; the gNB node additionally owns the CBR `TrafficSource`. Each UE node is an
independent receive half. The seeded PRNG becomes per-node: `Prng::for_node(job_seed, node_id)`
derives a distinct stream per node, so verdicts are independent across UEs while the run reproduces
from the recorded seed. The shared `BlerCurveRepository` is immutable (`Arc`).

```rust
// crates/sls-core/src/phy/prng.rs
impl Prng {
    /// Derive a per-node stream from the job seed and node identity.
    pub fn for_node(job_seed: u64, node_id: &str) -> Self;
}
```

## Files to change

- `crates/sls-core/src/phy/prng.rs` — **modified** (add `Prng::for_node`).
- `crates/sls-server/src/workload/timeline.rs` — **modified** (construct one UE `Node` per UE; share the repository; fan the tick out).

## Code to write

`crates/sls-core/src/phy/prng.rs`:

```rust
impl Prng {
    /// Deterministic per-node stream: mix the job seed with a stable hash of
    /// `node_id` so `ue_1` and `ue_2` never collide, yet each stream reproduces
    /// exactly from `(job_seed, node_id)`.
    pub fn for_node(job_seed: u64, node_id: &str) -> Self {
        // e.g. splitmix64(job_seed) ^ fnv1a(node_id), then seed the generator.
        ...
    }
}
```

In `TimelineWorkload::table` (ticket 04 already builds the repository and gNB node once):

```rust
let curves: Arc<BlerCurveRepository> = ...;        // shared, immutable
let mut ue_nodes = BTreeMap::new();
for ue_id in &ue_ids {
    let prng = Prng::for_node(seed, ue_id);         // per-node stream
    ue_nodes.insert(*ue_id, Node::ue(curves.clone(), prng));
}
// inside the tick loop, drive the per-UE node instead of a shared PHY:
let verdict = ue_nodes[ue_id].receive(&block, snr_db)?;
```

Notes for the implementer:

- The repository is `Arc` (shared immutably); the `Prng` is owned per node.
- Reuse the existing `for ue_id in &ue_ids` loop and per-UE `LinkBudget` construction — the PHY
  follows the same per-UE shape; do not hoist a shared `PdschPhy`.
- Preserve the cancellation checkpoint behavior: the per-UE node is inside the existing loop, after
  `progress.checkpoint`.

## Tests to write

- `each_ue_has_an_independent_stream` — `for_node(seed, "ue_1")` vs `for_node(seed, "ue_2")` differ; each reproduces from its inputs.
- `adding_or_removing_a_ue_does_not_change_other_verdicts` — a two-UE scenario vs the same with one UE removed: the surviving UE's verdict columns are unchanged.
- `multi_ue_result_reproduces_from_the_seed` — re-running the same multi-UE job reproduces every UE's verdict columns from the recorded seed.

## Implementation order

1. Add `Prng::for_node` in `sls-core` with a unit test.
2. In `table()`, build one UE `Node` per UE over the shared `Arc` repository.
3. Drive the per-UE node in the tick loop.
4. `mise run fmt`, `cargo clippy -p sls-core -p sls-server --all-targets -- -D warnings`,
   `cargo test -p sls-core -p sls-server --lib`, then HTTP/process smoke tests.
5. EO/Angry audit.

## Acceptance criteria & definition of done

- [ ] One `Node` per UE (M+1 nodes for one gNB + M UEs), each with its own link-budget SNR.
- [ ] Each UE draws from its own per-node PRNG stream derived from `(job seed, node identity)`.
- [ ] All UEs share one immutable `BlerCurveRepository` per job.
- [ ] Adding/removing a UE leaves the other UEs' verdicts unchanged; the run reproduces from the seed.
- [ ] Tests cover the above; `mise run ci` green (EO/Angry Tests reviewed).
