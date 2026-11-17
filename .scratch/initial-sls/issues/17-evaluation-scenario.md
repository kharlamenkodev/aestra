# 17: Create, run, and verify the evaluation scenario

**Blocked by:** [15: Stream large scenarios into job storage](15-stream-large-scenarios-into-job-storage.md), [16: Stream results out incrementally](16-stream-results-out-incrementally.md).

**Status:** completed

> Read first: the ticket 13–16 briefs, `docs/science/reference/distance/` (generate.py +
> independent.json + README pattern), and `crates/sls-cli/tests/e2e/main.rs`.

## Goal & non-goals

**Goal.** Provide the milestone's acceptance gate: a committed 20 000-tick evaluation scenario that
runs through `sls`, plus an offline SNR-vs-distance plot, and an E2E test that verifies every acceptance
check.

**Non-goals.** No new product behavior (this ticket only adds the scenario, its generator/plot
scripts, and an E2E test). No Python in the Rust runtime or in CI. No changes to `sls-core`.

## Architecture

- **Scenario** — `docs/science/reference/scenario/evaluation.toml`, a 20 000-tick timeline: one
  gNodeB at `[0,0,25]` (4×4 panel, geometric steering) and one UE (1×1 panel) moving 100 m along +x,
  `[100,0,1.5] → [200,0,1.5]`, at ~10 m/s over 10 s @ 30 kHz SCS (0.5 ms slots). Carrier 3.5 GHz;
  radio 46 dBm / 20 MHz / 290 K / 7 dB NF.
- **Generator** — `docs/science/reference/scenario/generate.py`: emits `evaluation.toml` (offline,
  never run by tests). Each tick places the UE at `x = 100 + 100·(i/19999)` so the first tick is
  exactly `[100,0,1.5]` and the last exactly `[200,0,1.5]`; the UE `orientation` is the identity
  `{bearing_deg:0, downtilt_deg:0, slant_deg:0}` repeated per tick (the UE is a dynamic node).
- **Independent reference** — `independent.json` (70-digit mpmath, like the distance reference): the
  start-tick and end-tick SNR and path loss.
- **Plot** — `plot.py` (matplotlib, offline): reads the exported CSV and writes `snr-vs-distance.png`
  (SNR on the y-axis vs `t_s` on the x-axis). Not part of `sls` or the CI runtime.
- **E2E** — `crates/sls-cli/tests/e2e/main.rs`: run the scenario through the real executable and
  assert the acceptance checks.

## Files

- `docs/science/reference/scenario/evaluation.toml` — the committed scenario.
- `docs/science/reference/scenario/generate.py` — regenerates it.
- `docs/science/reference/scenario/independent.json` — start/end SNR + path loss reference.
- `docs/science/reference/scenario/plot.py` — produces `snr-vs-distance.png` from the exported CSV.
- `docs/science/reference/scenario/README.md` — provenance + reproduction.
- `crates/sls-cli/tests/e2e/main.rs` — add the evaluation E2E test (+ any support fixture).
- `docs/smoke-tests.md` / `docs/development.md` — a one-line note (per the ticket pattern).

## Implementation order

1. Write `generate.py` and produce `evaluation.toml`; commit both.
2. Compute `independent.json` (mpmath 70-digit) for the first/last tick SNR and path loss.
3. Write the E2E test that runs `sls run --config evaluation.toml`, exports CSV/JSON, and asserts
   every check.
4. Write `plot.py` and `README.md`.
5. `mise run fmt`, full `mise run ci` (the E2E test runs inside it), EO/Angry audit.

## Code & config

Scenario TOML shape (generated; the `ticks` array has 20 000 entries):

```toml
schema_version = 1
kind = "link.uma-los.timeline"
carrier_hz = 3500000000
polarization = "matched-single"

[model]
id = "uma-los-link-budget"
revision = "uma-los-timeline-v1"

[radio]
subcarrier_spacing_hz = 30000
channel_bandwidth_hz = 20000000
total_conducted_power_dbm = 46
source_temperature_k = 290
ue_noise_figure_db = 7

[nodes.gnb]
position_m = [0, 0, 25]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[nodes.gnb.panel]
rows = 4
columns = 4
horizontal_spacing_wavelengths = 0.5
vertical_spacing_wavelengths = 0.5

[nodes.ue]
[nodes.ue.panel]
rows = 1
columns = 1
horizontal_spacing_wavelengths = 0.5
vertical_spacing_wavelengths = 0.5

[[ticks]]
[ticks.ue]
position_m = [100.0, 0.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
# ... 20 000 entries, UE x from 100.0 to 200.0
```

The E2E test asserts, in one test per observation (verb-led, one assertion, <12 lines):

1. the run completes and reports 20 000 ticks (row count == 20 000);
2. the first tick UE position is `[100,0,1.5]` and the last is `[200,0,1.5]`;
3. start and end SNR and path loss agree with `independent.json` within the accepted tolerance;
4. JSON and CSV export succeed and contain the expected columns;
5. the run completes memory-bounded (it exercises tickets 15/16 by construction).

## Test suite

- **E2E** (the acceptance checks above) — the primary deliverable; runs the full streamed pipeline.
- **Offline** — `generate.py` reproduces `evaluation.toml` byte-for-byte; `plot.py` produces a
  nonempty `snr-vs-distance.png` from the exported CSV (documented, run manually, not in CI).
- **No unit/integration/smoke** additions this ticket (the underlying behavior is covered by 13–16).

## Acceptance criteria & definition of done

- [ ] Commit the evaluation scenario file and the offline generator + plotting scripts.
- [ ] `sls run --config` submits and completes the scenario.
- [ ] Exactly 20 000 ticks span 10 s; the first tick places the UE at `[100,0,1.5]`, the last at
      `[200,0,1.5]`.
- [ ] Start and end SNR and path loss agree with the independent reference within the accepted
      tolerance.
- [ ] JSON/CSV export succeeds with the expected columns.
- [ ] The run stays memory-bounded (streamed in and out).
- [ ] The offline plotting script produces the SNR-vs-distance PNG from the exported CSV/JSON.
- [ ] The E2E test runs and verifies the scenario; `mise run fmt` + full `mise run ci` green.
