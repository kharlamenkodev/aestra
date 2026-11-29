# 06: Scientific acceptance and full verification gate

**Blocked by:** 05 · Multi-UE: one node and PHY per UE

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `docs/science/reference/README.md` — the independent-reference convention.
> - `crates/sls-server/src/workload/timeline_tests.rs` — the existing timeline evaluation tests.
> - `crates/sls-core/src/phy/` — the PHY/traffic contract and the `bler` lookup from tickets 02–05.
> - `crates/sls-server/src/run_record.rs` — provenance, where deterministic-given-a-seed is verified.

## Goal & non-goals

**Goal.** Commit independent reference observations for the BLER lookup and a committed evaluation
scenario; complete the boundary/rejection, traffic-load, and reproducibility coverage across the
public core and HTTP boundaries; pass the full local `mise run ci` with the EO/Angry Tests review
recorded. This closes the feature and makes the deterministic-given-a-seed guarantee observable.

**Non-goals.** No production behavior change (fixes found here are separate tickets). No new feature
surface. No weakening of the determinism guarantee — it is narrowed explicitly, not silently.

## Architecture

The lookup is proven against an independent source: a committed `reference-observations.json` under
`docs/science/reference/pdsch-bler/` records points from a high-precision route distinct from Sionna.
A committed scenario fixture runs the PHY + traffic path end-to-end. Boundary tests drive the public
`BlerCurveRepository` and the HTTP result with in-range boundaries and just-outside rejections;
traffic tests check goodput scaling and saturation; reproducibility tests re-run a seeded job and
assert identical columns plus the recorded seed in provenance.

## Files to change

- `docs/science/reference/pdsch-bler/reference-observations.json` — **new** (independent points).
- `crates/sls-server/tests/` (or the scenario fixtures directory) — **modified** (add a committed PHY + traffic scenario).
- `crates/sls-core/src/phy/` tests and `crates/sls-server/src/workload/timeline_tests.rs` — **modified** (boundary + traffic + reproducibility).

## Code to write

`docs/science/reference/pdsch-bler/reference-observations.json` (shape):

```json
{
  "channel": "pdsch",
  "source": "<independent high-precision route>",
  "tolerance": { "bler_abs": 1e-6 },
  "points": [
    { "mcs": 2, "tbs": 480, "snr_db": 0.0, "bler": 0.87321 },
    { "mcs": 4, "tbs": 960, "snr_db": 10.0, "bler": 0.10234 }
  ]
}
```

The boundary test reads this file, calls `BlerCurveRepository::bler` at each point, and asserts
agreement within tolerance — a shared production-formula mistake then cannot pass self-comparison.
Traffic tests drive several bitrates (below, near, above capacity) and assert goodput ≈ offered ×
(1 − BLER), saturating at capacity × (1 − BLER) above capacity.

Notes for the implementer:

- The independent route must not reuse Sionna or the production equations; document it in `source`.
- The reproducibility test narrows the guarantee: deterministic _given the recorded seed_, and the
  seed + curve version must be visible in provenance (recorded by tickets 03–04).
- Keep tests Angry-Test compliant: one declarative assertion per test, fixture-owned observations.

## Tests to write

- `bler_lookup_matches_the_independent_reference` — each committed point agrees within tolerance.
- `boundary_and_rejection_are_covered` — in-range boundaries return values; just-outside SNR/MCS/TBS reject at core and HTTP boundaries.
- `goodput_scales_and_saturates_with_load` — below/near/above capacity bitrates behave per the traffic contract.
- `deterministic_given_a_seed_is_verified_end_to_end` — a seeded job re-run reproduces identical columns; seed + curve version in provenance.
- `full_ci_is_green` — the local `mise run ci` passes.

## Implementation order

1. Commit `reference-observations.json` and the committed PHY + traffic scenario fixture.
2. Add the independent-reference, boundary, and traffic tests.
3. Add the reproducibility end-to-end test.
4. Run `mise run fmt` then the full `mise run ci`; record the EO/Angry Tests review.

## Acceptance criteria & definition of done

- [ ] The BLER lookup matches independent reference data within tolerance (no self-comparison).
- [ ] Boundary/rejection, traffic-load, and reproducibility coverage exist at the public core and HTTP boundaries.
- [ ] The deterministic-given-a-seed guarantee is observable end-to-end; the seed is in provenance.
- [ ] Full `mise run ci` is green with the EO/Angry Tests review recorded.
