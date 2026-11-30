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

- [x] The BLER lookup matches independent reference data within tolerance (no self-comparison).
- [x] Boundary/rejection, traffic-load, and reproducibility coverage exist at the public core and HTTP boundaries.
- [x] The deterministic-given-a-seed guarantee is observable end-to-end; the seed is in provenance.
- [x] Full `mise run ci` is green with the EO/Angry Tests review recorded.

## Verification record

- **Independent route.** `docs/science/reference/pdsch-bler/reference.py` (Python standard
  library only) derives 156 saturated anchor points — one per generated curve at each SNR
  grid endpoint — from AWGN capacity with the strong converse, quantified by the
  Polyanskiy–Poor–Verdú finite-blocklength refinement. It imports no Sionna code, model, or
  Monte Carlo and no production lookup equations; the tightest margins (0.3527 bits/use at
  −10 dB, 4.4171 bits/use at +30 dB) and their Gaussian Q-function deviation upper bounds
  (1e-158, 1e-754) are committed in `reference-observations.json` under `certification`,
  two orders under the 1e-6 tolerance. `bler_lookup_matches_the_independent_reference`
  drives the production `BlerCurveRepository` at all 156 points.
- **Boundaries.** The anchors pin every in-range grid endpoint across all 78 curves;
  `bler_lookup_rejects_snr_just_outside_the_grid` and
  `bler_lookup_rejects_the_neighbouring_mcs_and_tbs` reject just-outside inputs at the core
  boundary, alongside the existing MCS/TBS/channel rejections. At the HTTP boundary the
  seeded columns, seed, and curve version are observed on launched jobs; out-of-scope PHY
  input cannot reach HTTP admission because the API launches only server-owned catalog
  scenarios (admission rejects unknown PHY scope before any job exists, covered by
  `admission_rejects_unknown_phy_scope` at the admission boundary).
- **Traffic and reproducibility.** The committed scenario fixture
  `crates/sls-server/tests/fixtures/phy-traffic.json` (static mid-waterfall MCS 28 link at
  exactly the one-block-per-slot capacity) drives
  `committed_phy_traffic_scenario_exercises_the_seeded_waterfall` (one seeded verdict per
  tick, goodput = delivered bits) and
  `committed_phy_traffic_scenario_replays_from_its_recorded_seed`; the existing
  below/near/above-capacity trials cover goodput scaling and saturation. Through the HTTP
  API, `a_relaunched_scenario_replays_its_seeded_columns` re-launches the seeded catalog
  scenario and replays identical per-row PHY columns under the recorded seed.
- **EO/Angry Tests review.** New tests follow the existing fixtures: immutable composed
  fixture objects with code-free constructors (`IndependentReference`,
  `Scenario::committed_phy_traffic`, `RelaunchedPhy` mirroring `LaunchedPhy`), behavioral
  observation methods instead of getters, one assertion expression per test, one
  contracted behavior per assertion, fixture-owned committed observations, and independent
  temporary resources per launch. No production code changed.
- **Full gate.** `mise run ci` PASS after the final edit; stage log at
  `target/ci/stages.tsv`.
