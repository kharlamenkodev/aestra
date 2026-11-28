# 06: Scientific acceptance and full verification gate

**Blocked by:** 05 (per-UE PHY streams and the committed two-UE `[phy]` scenario).

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-core/tests/budget.rs` — the independent-reference pattern: `include_str!("../../../docs/science/reference/.../independent.json")`, a `Reference` fixture, and `assert_eq!(..., "message")` with one assertion per test.
> - `docs/science/reference/pdsch-bler/bler-curves.json` and `spot-checks.json` — the committed curves and the independent cross-check (ticket 01 `validate.py` output: `{ "checks": {...}, "subset": [{"mcs","qm","tbs_bits","waterfall_snr_db","capacity_snr_db"}] }`).
> - `docs/science/reference/scenario/generate.py` — the `Budget`-based reference generator whose `ReferenceArtifact::write` emits `independent.json` (start/end SNR + path loss); extend it with PHY observations.
> - `docs/science/reference/scenario/README.md` — the provenance + reproduction convention.
> - `crates/sls-core/src/phy.rs` — `BlerCurveRepository::bler(channel, snr_db, mcs, tbs_bits)`, `Prng::{new, uniform, for_node}`, `TrafficSource::blocks_per_tick`.
> - `crates/sls-server/tests/` — the existing HTTP snapshot/replay and reproducibility test patterns.
> - `docs/science/link-budget-contract.md` — the accepted contract-document style (primary references, assumptions, tolerances).

## Goal & non-goals

**Goal:** Close the scientific loop. Commit an **independent curve-lookup reference** and an
**independent per-tick PHY reference** for the committed evaluation scenario, both computed outside
the Rust engine (the curve waterfalls by ticket 01's `validate.py`; the PHY verdicts by reimplementing
the SNR→BLER interpolation, FNV-1a seed derivation, and xorshift64* draw in Python). Add Rust tests at
the public core and HTTP boundaries that reproduce these references, complete the boundary/rejection
and reproducibility coverage, and document the deterministic-given-a-seed guarantee. Then pass the
full local `mise run ci` and record the EO/Angry Tests review.

**Non-goals:** No new product behavior, no new channels/traffic models, no new HTTP routes, no change
to the committed curves themselves. This ticket only adds reference fixtures, verification tests, one
contract document, and the recorded review; it must not alter any numerical output.

## Architecture

The ticket is verification, not feature work. The independent references live in `docs/science/`
(where the repo already keeps its oracles); the Rust tests read them via `include_str!` exactly like
`tests/budget.rs` reads `link-budget/independent.json`. The two references are:

1. **Curve lookup** — `spot-checks.json` already records, per subset curve, the BLER=0.1 waterfall SNR
   and the AWGN capacity SNR, computed by the independent `validate.py`. A new core test re-reads the
   committed curves and asserts the Rust `bler(...)` lookup reproduces those waterfalls and respects
   the Shannon bound.
2. **Evaluation scenario** — `scenario/generate.py`'s `ReferenceArtifact` gains a PHY section that, for
   the committed sample ticks, independently computes the offered/delivered blocks, BLER and goodput by
   reimplementing the interpolation and PRNG in Python, and commits them to `independent.json`; a server
   test asserts the produced CSV matches.

Key signatures (exact):

```rust
// crates/sls-core/tests/curve_reference.rs (new)
fn repository() -> sls_core::BlerCurveRepository;                 // parses bler-curves.json
fn spot_checks() -> serde_json::Value;                            // parses spot-checks.json

// docs/science/reference/scenario/generate.py (modified)
class PhyReference:                       # independent BLER + seeded delivered count
    def __init__(self, snr_db: float, config: dict): ...
    def observation(self) -> dict: ...    # {"phy_bler", "phy_offered_blocks", "phy_delivered_blocks", "phy_goodput_bps"}
```

## Files to change

- **new** `crates/sls-core/tests/curve_reference.rs` — validate the lookup against `spot-checks.json`.
- **modified** `docs/science/reference/scenario/generate.py` — emit independent per-tick PHY observations.
- **modified** `docs/science/reference/scenario/independent.json` — the regenerated reference.
- **new** `docs/science/phy-contract.md` — the deterministic-given-a-seed guarantee, tolerances, provenance.
- **modified** `crates/sls-server/tests/` — reproducibility/boundary HTTP tests.

## Code to write

`crates/sls-core/tests/curve_reference.rs` (new):

```rust
//! Independent BLER-curve lookup reference through the public core boundary.
use serde_json::Value;
use sls_core::{BlerCurve, BlerCurveRepository, Channel};

fn repository() -> BlerCurveRepository {
    let value: Value = serde_json::from_str(include_str!(
        "../../../docs/science/reference/pdsch-bler/bler-curves.json"
    ))
    .expect("committed curve fixture");
    let curves = value["curves"]
        .as_array()
        .expect("curve array")
        .iter()
        .map(|entry| {
            BlerCurve::new(
                Channel::Pdsch,
                entry["mcs"].as_u64().expect("mcs") as u8,
                entry["tbs_bits"].as_u64().expect("tbs_bits") as u32,
                entry["snr_db"]
                    .as_array()
                    .expect("snr grid")
                    .iter()
                    .map(|v| v.as_f64().expect("snr f64"))
                    .collect(),
                entry["bler"]
                    .as_array()
                    .expect("bler grid")
                    .iter()
                    .map(|v| v.as_f64().expect("bler f64"))
                    .collect(),
            )
        })
        .collect();
    BlerCurveRepository::new(curves)
}

fn spot_checks() -> Value {
    serde_json::from_str(include_str!(
        "../../../docs/science/reference/pdsch-bler/spot-checks.json"
    ))
    .expect("committed spot-check fixture")
}

#[test]
fn committed_waterfalls_respect_the_awgn_capacity_bound() {
    let spot = spot_checks();
    assert!(
        spot["subset"].as_array().expect("subset").iter().all(|entry| {
            entry["waterfall_snr_db"].as_f64().expect("waterfall")
                >= entry["capacity_snr_db"].as_f64().expect("capacity") - 1.0
        }),
        "every committed BLER=0.1 waterfall must sit at or above the AWGN capacity SNR"
    );
}

#[test]
fn lookup_reproduces_the_independent_waterfall_reference() {
    let spot = spot_checks();
    let repo = repository();
    assert!(
        spot["subset"].as_array().expect("subset").iter().all(|entry| {
            let mcs = entry["mcs"].as_u64().expect("mcs") as u8;
            let tbs_bits = entry["tbs_bits"].as_u64().expect("tbs_bits") as u32;
            let snr_db = entry["waterfall_snr_db"].as_f64().expect("waterfall");
            let bler = repo.bler(Channel::Pdsch, snr_db, mcs, tbs_bits).expect("lookup");
            (bler - 0.1).abs() < 0.05
        }),
        "the Rust lookup must reproduce the independently recorded BLER=0.1 waterfall"
    );
}
```

`docs/science/reference/scenario/generate.py` — extend `ReferenceArtifact::write` to append, for each
sampled tick, an independent PHY observation (reuse the `Budget` reference SNR, then reimplement the
interpolation and PRNG in Python so it is independent of the Rust engine):

```python
import json
from pathlib import Path

MASK = 0xFFFFFFFFFFFFFFFF
FNV_OFFSET = 0xcbf29ce484222325
FNV_PRIME = 0x100000001b3
PRNG_MIX = 0x9E3779B97F4A7C15
PRNG_MUL = 0x2545F4914F6CDD1D
PHY = {"mcs": 13, "tbs_bits": 4096, "seed": 42,
       "bitrate_bps": 5000000.0, "max_blocks_per_slot": 10}

def fnv1a(node_id: str) -> int:
    h = FNV_OFFSET
    for byte in node_id.encode():
        h ^= byte
        h = (h * FNV_PRIME) & MASK
    return h

def bler_at(curves: dict, snr_db: float, mcs: int, tbs_bits: int) -> float:
    for curve in curves["curves"]:
        if curve["mcs"] == mcs and curve["tbs_bits"] == tbs_bits:
            snr, bler = curve["snr_db"], curve["bler"]
            for i in range(len(snr) - 1):
                if snr_db <= snr[i + 1]:
                    f = (snr_db - snr[i]) / (snr[i + 1] - snr[i])
                    return bler[i] + f * (bler[i + 1] - bler[i])
    raise ValueError("curve not found")

def delivered_blocks(bler: float, seed: int, node_id: str, blocks: int) -> int:
    state = ((seed ^ fnv1a(node_id)) + PRNG_MIX) & MASK
    delivered = 0
    for _ in range(blocks):
        x = state
        x ^= x >> 12
        x ^= (x << 25) & MASK
        x ^= x >> 27
        state = x & MASK
        draw = ((x * PRNG_MUL) & MASK) >> 11
        if draw / (1 << 53) >= bler:
            delivered += 1
    return delivered

class PhyReference:
    """Independent per-tick PHY observation for one sampled geometry."""
    def __init__(self, snr_db: float, curves: dict, slot_s: float):
        self._snr_db = snr_db
        self._curves = curves
        self._slot_s = slot_s

    def observation(self) -> dict:
        bler = bler_at(self._curves, self._snr_db, PHY["mcs"], PHY["tbs_bits"])
        demand = (PHY["bitrate_bps"] * self._slot_s) / PHY["tbs_bits"]
        blocks = min(int(demand), PHY["max_blocks_per_slot"])
        delivered = delivered_blocks(bler, PHY["seed"], "ue", blocks)
        return {"phy_offered_blocks": blocks, "phy_delivered_blocks": delivered,
                "phy_errored_blocks": blocks - delivered, "phy_bler": bler,
                "phy_goodput_bps": delivered * PHY["tbs_bits"] / self._slot_s}
```

The `ReferenceArtifact::write` then loads `bler-curves.json` once, computes each sampled tick's SNR via
the existing `Budget` route, and stores `PhyReference(snr_db, curves, 0.0005).observation()` under the
sample's `"phy"` key in `independent.json`.

`docs/science/phy-contract.md` (new) — a short contract recording:

- **Determinism:** results are deterministic-given-a-seed; the recorded `seed` plus the node identity
  reproduce byte-identical PHY columns; this narrows (does not remove) the prior determinism guarantee.
- **Curve provenance:** `bler-curves.json` (Sionna 2.2.0, AWGN, LDPC), channel `PDSCH`, TS 38.214
  Table 5.1.3.1-1, TS 38.212; linear SNR interpolation; no cross-MCS/TBS interpolation; out-of-range rejected.
- **Tolerances:** BLER=0.1 waterfall agrees with the independent reference within `0.05`; Shannon-bound
  margin `1.0 dB`; per-tick goodput `1e-6` relative.

**Notes for the implementer**

- The Python `PhyReference` reimplements the exact FNV-1a + xorshift64* + linear interpolation, so a
  Rust bug in the PRNG, seed derivation, or interpolation shows up as a mismatch — this is the same
  "independent route" discipline the existing mpmath references use, not a copy of the Rust code.
- Match the Rust bit-width exactly: mask every `<<` and `*` to 64 bits (`& MASK`) so Python's arbitrary
  integers never drift from `u64::wrapping_*` semantics.
- `slot_s` is `0.0005` (30 kHz SCS) for the committed scenario; keep it consistent with `generate.py`.
- Regenerate `independent.json` with the frozen reference interpreter and commit `git diff` clean, as in
  the scenario README.
- Do not run `generate.py` in CI; it stays an offline reference, and Python is not a runtime/CI dependency.

## Tests to write

Core (`crates/sls-core/tests/curve_reference.rs`):

- `committed_waterfalls_respect_the_awgn_capacity_bound` — every committed subset waterfall sits at/above `capacity_snr_db − 1.0`.
- `lookup_reproduces_the_independent_waterfall_reference` — `bler(channel, waterfall_snr_db, mcs, tbs_bits)` lands within `0.05` of BLER `0.1` for every subset entry.
- `lookup_rejects_out_of_range_snr` — `bler(..., -999.0, ...)` and `bler(..., 999.0, ...)` fail with `PhyError::SnrOutOfRange`.
- `lookup_rejects_unknown_mcs_and_tbs` — `bler(..., mcs = 99, ...)` and `bler(..., tbs_bits = 9999, ...)` fail with `UnsupportedMcs`/`UnsupportedTbs`.

Server (`crates/sls-server/tests/`):

- `scenario_phy_columns_match_the_independent_reference` — the committed `move-away` run's sample-tick PHY columns equal the `independent.json` `"phy"` observations within `1e-6`.
- `scenario_phy_result_replays_from_the_seed` — relaunching with the same recorded seed reproduces the CSV byte-for-byte.
- `two_ue_phy_result_replays_from_the_seed` — same for the two-UE scenario.
- `no_python_at_runtime` — the server starts and runs a PHY job with no Python subprocess or environment dependency.

## Implementation order

1. Write `docs/science/phy-contract.md` (determinism guarantee + tolerances).
2. Write `crates/sls-core/tests/curve_reference.rs`; run `cargo test -p sls-core --test curve_reference`.
3. Extend `docs/science/reference/scenario/generate.py` with `PhyReference` and regenerate `independent.json`; verify `git diff` is clean after regeneration.
4. Write the server reproducibility/boundary HTTP tests; run `cargo test -p sls-server -p sls-cli`.
5. Run `mise run fmt`, then `mise run ci` in full.
6. Record the EO/Angry Tests review (Standards + Spec) separately; automated success does not certify design compliance.

## Acceptance criteria & definition of done

- [ ] The Rust BLER lookup reproduces the independent `spot-checks.json` waterfalls and respects the AWGN capacity bound.
- [ ] The committed evaluation scenario's PHY columns match the independent Python reference within tolerance.
- [ ] Re-running with the recorded seed reproduces byte-identical PHY columns for single-UE and multi-UE scenarios.
- [ ] Boundary/rejection coverage (SNR out of range, unknown MCS/TBS) is present at the core boundary and exercised through HTTP where applicable.
- [ ] `docs/science/phy-contract.md` documents deterministic-given-a-seed, provenance, and tolerances.
- [ ] `mise run fmt` and `mise run ci` pass; the EO/Angry Tests review is recorded.