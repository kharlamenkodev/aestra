# 05: Multi-UE: one node and PHY per UE

**Blocked by:** 04 (the `[phy]` timeline step and the per-tick PHY columns).

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-core/src/phy.rs` — `Prng` (`new`, `uniform() -> (f64, Prng)`): you add `Prng::for_node` here; also `BlerCurveRepository`, `TrafficSource::blocks_per_tick`, `Channel::Pdsch`.
> - `crates/sls-core/tests/phy.rs` — the existing `Prng` tests (`prng_is_deterministic_for_a_seed`, `prng_draw_is_within_the_unit_interval`); add the `for_node` tests here.
> - `crates/sls-server/src/workload/timeline.rs` — `TimelineWorkload::table` (the per-`(tick, ue_id)` loop you change from one shared `Prng` to per-UE streams) and `ue_ids()` (lexicographic UE order).
> - `crates/sls-server/src/evaluation_tests.rs` and `crates/sls-server/src/scenario_tests.rs` — the `ScenarioCatalog::for_test` small-scenario fixture pattern.
> - `.scratch/multi-ue/spec.md` — the accepted independence contract: one gNB, one or more UEs, each link evaluated independently at full power; adding a UE cannot change another UE's observation.
> - `docs/science/reference/two-ue/evaluation.toml` and `docs/science/reference/two-ue/generate.py` — the committed two-UE scenario you extend with `[phy]`.

## Goal & non-goals

**Goal:** Make the PHY decision per-node. Each UE already gets its own link-budget SNR (the accepted
multi-UE contract); this ticket gives each UE its own **per-node PRNG stream** derived from the job
seed plus the node identity (`Prng::for_node`), while every UE still shares the one immutable
`BlerCurveRepository`. The result: adding or removing a UE cannot change another UE's PHY verdict, and
the whole multi-UE run stays reproducible from the recorded seed.

**Non-goals:** No new channels (PUSCH/PDCCH/PUCCH), no new traffic models, no queueing/scheduling, no
`Node`/`Stack` construction inside the server (the server composes the existing `PdschPhy` +
`TrafficSource` + `Prng` + `BlerCurveRepository` directly; the `Node`/`Stack` wrappers remain a
core-only abstraction exercised by their own ticket 02/03 tests). No fixed UE-count cap or performance
budget.

## Architecture

The server's `table` loop already iterates `for ue_id in &ue_ids`, evaluating each UE's link
independently. Today (ticket 04) it draws from a single `Prng` reconstructed per row; this ticket
replaces that with one `Prng` per UE, built once before the tick loop via `Prng::for_node(seed,
ue_id)`, and threaded across ticks so each UE's draws advance independently. The seed derivation is a
small `sls-core` addition (FNV-1a over the node id, xored with the seed, then the existing `new`
mix), so it is deterministic, pure safe Rust, and testable at the core boundary.

Key signatures (exact):

```rust
// sls-core/src/phy.rs — added to the existing impl Prng
impl Prng {
    /// Derive a per-node stream from a job seed and a stable node identity.
    pub fn for_node(seed: u64, node_id: &str) -> Self;
}

// sls-server/src/workload/timeline.rs — inside table(), before the tick loop:
//   let mut streams: Option<Vec<sls_core::Prng>> = self.input.phy.as_ref().map(|phy| {
//       ue_ids.iter().map(|ue_id| sls_core::Prng::for_node(phy.seed, ue_id)).collect()
//   });
// and the UE loop changes from `for ue_id in &ue_ids` to
//   for (ue_index, ue_id) in ue_ids.iter().enumerate() { ... let rng = &mut streams[ue_index]; ... }
```

## Files to change

- **modified** `crates/sls-core/src/phy.rs` — add `Prng::for_node`.
- **modified** `crates/sls-core/tests/phy.rs` — add the `for_node` unit tests.
- **modified** `crates/sls-server/src/workload/timeline.rs` — per-UE PRNG streams in `table`.
- **modified** `docs/science/reference/two-ue/evaluation.toml` and `docs/science/reference/two-ue/generate.py` — add a `[phy]` section.
- **modified** `crates/sls-server/src/evaluation_tests.rs` (and any pinned two-UE column fixtures) — the multi-UE PHY tests.

## Code to write

`crates/sls-core/src/phy.rs` — inside the existing `impl Prng`, add:

```rust
    /// Derive a per-node stream from a job seed and a stable node identity.
    ///
    /// FNV-1a 64-bit over the identity is xored with the job seed, then mixed
    /// by `new` so a zero state can never occur. Distinct identities yield
    /// distinct deterministic streams; the same `(seed, node_id)` always
    /// reproduces the same stream.
    pub fn for_node(seed: u64, node_id: &str) -> Self {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in node_id.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Self::new(seed ^ hash)
    }
```

`crates/sls-server/src/workload/timeline.rs` — in `TimelineWorkload::table`, immediately after
`let ue_ids = self.ue_ids();`, build the per-UE streams; change the UE loop to enumerate and reuse
each UE's stream:

```rust
let ue_ids = self.ue_ids();
// One PRNG stream per UE, derived from the job seed plus the node identity, so
// each UE draws independently and deterministically from the recorded seed.
let mut streams: Option<Vec<sls_core::Prng>> = self.input.phy.as_ref().map(|phy| {
    ue_ids
        .iter()
        .map(|ue_id| sls_core::Prng::for_node(phy.seed, ue_id))
        .collect()
});

// ... inside the tick loop, replace `for ue_id in &ue_ids {` with:
for (ue_index, ue_id) in ue_ids.iter().enumerate() {
    // ... existing budget computation unchanged ...
    if let (Some(phy), Some(streams)) = (&self.input.phy, &mut streams) {
        let snr_db = row["snr_db"].as_f64()
            .ok_or_else(|| EvaluationFailure::Runtime("budget row has no snr_db".into()))?;
        let source = sls_core::TrafficSource::new(
            phy.bitrate_bps, phy.mcs, phy.tbs_bits, slot_s, phy.max_blocks_per_slot,
        );
        let blocks = source.blocks_per_tick().map_err(EvaluationFailure::from)?;
        let bler = execution.curves
            .bler(sls_core::Channel::Pdsch, snr_db, phy.mcs, phy.tbs_bits)
            .map_err(EvaluationFailure::from)?;
        let rng = &mut streams[ue_index];
        let mut delivered = 0u32;
        for _ in 0..blocks {
            let (draw, next) = rng.uniform();
            *rng = next;
            if draw >= bler { delivered += 1; }
        }
        row["phy_offered_blocks"] = json!(blocks);
        row["phy_delivered_blocks"] = json!(delivered);
        row["phy_errored_blocks"] = json!(blocks - delivered);
        row["phy_bler"] = json!(bler);
        row["phy_goodput_bps"] = json!(f64::from(delivered) * f64::from(phy.tbs_bits) / slot_s);
    }
    // ... existing flatten + write unchanged ...
}
```

`docs/science/reference/two-ue/evaluation.toml` (and the `TimelineArtifact::write` in `generate.py`
that emits it) — add after `[radio]`:

```toml
[phy]
mcs = 13
tbs_bits = 4096
seed = 42
bitrate_bps = 5000000.0
max_blocks_per_slot = 10
```

**Notes for the implementer**

- The single `Prng` from ticket 04 becomes per-UE: build `streams` once (indexed by the same
  lexicographic `ue_ids` order the loop uses), and advance only that UE's stream per row. Do not
  reconstruct the stream per tick — that would reset each UE's draws and break independence.
- `Prng::for_node` uses a fixed FNV-1a mix, not `DefaultHasher` (whose output is not guaranteed stable
  across Rust versions), so a recorded seed reproduces byte-for-byte forever.
- The FNV prime is `0x100000001b3` and the offset basis `0xcbf29ce484222325`; keep them as `u64`
  literals and use `wrapping_mul` (no overflow panics, and the workspace forbids `unsafe`).
- Each UE already receives its own SNR from its own `ArrayLink`/`LinkBudget` (the multi-UE contract);
  this ticket only changes the draw stream. The shared `BlerCurveRepository` is untouched.
- `[phy]` remains optional; a multi-UE scenario without it still runs with no PHY columns.

## Tests to write

Core (`crates/sls-core/tests/phy.rs`):

- `prng_for_node_is_deterministic` — `Prng::for_node(42, "ue_1").uniform().0` equals itself across two constructions.
- `prng_for_node_differs_from_the_unmixed_seed_stream` — `Prng::for_node(42, "ue_1").uniform().0` differs from `Prng::new(42).uniform().0` (the node identity actually changes the stream).
- `prng_for_node_derives_distinct_streams_for_distinct_nodes` — the first draw of `for_node(42, "ue_1")` differs from that of `for_node(42, "ue_2")`.

Server evaluation (`crates/sls-server/src/evaluation_tests.rs`), using `ScenarioCatalog::for_test`
with small one- and two-UE scenarios that share the same first UE geometry:

- `adding_a_ue_does_not_change_an_existing_ues_verdict` — the first UE's per-tick `phy_delivered_blocks`/`phy_bler`/`phy_goodput_bps` are identical between the one-UE and two-UE runs.
- `each_ue_uses_its_own_seeded_stream` — two UEs at identical geometry (and thus identical SNR) still advance independent streams, so their `phy_delivered_blocks` sequences come from distinct per-node `Prng`s (assert reproducibility of each UE's sequence across two runs with the same seed rather than equality between the two UEs).
- `multi_ue_run_reproduces_from_the_seed` — two runs of the two-UE scenario with the same seed produce byte-identical PHY columns for both UEs.
- `each_ue_has_phy_columns` — a two-UE result has `phy_offered_blocks`/`phy_delivered_blocks`/`phy_errored_blocks`/`phy_bler`/`phy_goodput_bps` per `(tick, ue_id)` row.

HTTP/E2E (`crates/sls-server/tests/`):

- `two_ue_phy_scenario_completes` — the committed `two-ue` scenario with `[phy]` reaches `succeeded`, with one PHY row per `(tick, ue_id)`.
- `two_ue_phy_result_is_reproducible` — relaunching `two-ue` with the recorded seed reproduces the same PHY columns.

## Implementation order

1. Add `Prng::for_node` in `crates/sls-core/src/phy.rs` and its unit tests in `crates/sls-core/tests/phy.rs`; run `cargo test -p sls-core --test phy`.
2. In `crates/sls-server/src/workload/timeline.rs`, build the per-UE `streams` and switch the UE loop to `enumerate` + per-UE draws.
3. Add `[phy]` to `docs/science/reference/two-ue/evaluation.toml` and `generate.py`; regenerate it.
4. Write the server evaluation and HTTP tests; update any pinned two-UE column fixtures.
5. Run `cargo test -p sls-core -p sls-server -p sls-cli` and fix until green.
6. Run `mise run fmt` and then `mise run ci`.

## Acceptance criteria & definition of done

- [ ] `Prng::for_node(seed, node_id)` is deterministic, safe Rust, and yields distinct streams for distinct node identities.
- [ ] Each UE in a multi-UE scenario draws from its own per-node stream; all UEs share the one `BlerCurveRepository`.
- [ ] Adding or removing a UE does not change any other UE's PHY columns; a run with the recorded seed is reproducible.
- [ ] `[phy]` is resolved for the two-UE scenario and its per-`(tick, ue_id)` PHY columns are written and replayed through the HTTP API and the real executable.
- [ ] `mise run fmt` and `mise run ci` both pass.