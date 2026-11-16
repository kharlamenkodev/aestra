# 14: Run the per-tick simulation loop

**Blocked by:** [13: Introduce the scenario file format and validation](13-introduce-scenario-file-format.md).

**Status:** ready-for-agent

> Read first: the ticket 13 brief, `crates/sls-server/src/workload/array/budget.rs`,
> `workload/array/budget/distance.rs`, `workload/array/sweep.rs`, `run_record.rs`,
> `export.rs`, `crates/sls-cli/src/monitor.rs` + `distance.rs`, and
> `docs/api/persisted-observations-v1.json`.

## Goal & non-goals

**Goal.** Make an admitted timeline scenario _run_: the worker evaluates each tick with the accepted
UMa LOS link-budget model (gNodeB geometrically tracking the UE), reports progress and cooperates with
cancellation per tick, and produces, persists and exposes the per-tick time series via `/result`, the
CLI, the TUI, and JSON/CSV export.

**Non-goals.** No streaming (15), no incremental result (16), no changes to `sls-core` or the seven
existing workloads, no scheduler/interference.

## Architecture

- `TimelineWorkload` implements `CooperativeEvaluation` (`controlled(progress)`), mirroring
  `DistanceWorkload`/`SweepWorkload`: a `table(progress)` method iterates ticks, checks
  `progress.checkpoint(index)` before each tick (a `false`/error aborts with no partial result), builds
  one link budget per tick, and returns `Some(json!({"rows": rows}))` or `None` (cancelled).
- `Workload::controlled()` replaces its ticket-13 stub with
  `Configuration::Timeline(input) => return TimelineWorkload::new(input).controlled(progress)`.
- Per tick, resolve each endpoint's `sls_core` antenna/panel/steering from its effective state —
  static node values come from `nodes`, dynamic node values from the tick — and run
  `ArrayLink` + `LinkBudget` + `BudgetRadio` (exactly as `BudgetWorkload::observation` does). gNodeB
  steering is `Geometric`, UE steering `LocalBoresight`.
- The result is a multi-row table; persistence (`JobLifecycle::finish`), `/result`, and the FIFO worker
  are unchanged.

## Files

- `crates/sls-server/src/workload/timeline.rs` — add the cooperative loop, the per-tick budget
  composition, and a `TimelineReport` (a `BudgetReport` impl, like `JsonDistance`/`JsonBudget`).
- `crates/sls-server/src/workload.rs` — replace the `controlled()` stub with the Timeline arm.
- `crates/sls-server/src/run_record.rs` — add `"link.uma-los.timeline" => "TimelineObservation"` to
  `StoredResult::validate`, plus the row-count/ordering check (mirror the sweep arm).
- `docs/api/persisted-observations-v1.json` — add the `TimelineObservation` result shape (one row =
  tick identity + node state + the budget observation; envelope `{rows:[...]}`).
- `crates/sls-server/src/export.rs` — add the `link.uma-los.timeline` `Flatten` (column table below).
- `crates/sls-cli/src/monitor.rs` + new `crates/sls-cli/src/timeline.rs` — render the timeline result
  (paged like `DistanceTable`/`SweepTable`); `ResultTable` must dispatch the timeline kind.
- `docs/api/openapi.yaml` + `implemented-openapi.json` + `server-api.md` — timeline result schema.
- Tests: `crates/sls-server/src/workload/timeline.rs`, `crates/sls-server/tests/http/timeline.rs`,
  `crates/sls-cli/tests/smoke/main.rs` (one tiny timeline smoke).

## Implementation order

1. Add the `TimelineObservation` shape to `persisted-observations-v1.json` and the `StoredResult`
   arm.
2. Implement the cooperative loop + per-tick budget in `timeline.rs`; wire `controlled()`.
3. Unit tests (loop, ordering, cancellation, budget agreement).
4. Add the export column table + the monitor table.
5. HTTP integration (run a small scenario → `/result` matches; failed/cancelled → 409).
6. Smoke: one tiny timeline through the real executable.
7. `mise run fmt`, full `mise run ci`, EO/Angry audit.

## Code & config

Result row shape (each `rows` entry; reuse the exact budget field names from the distance sweep, add
`tick`, `t_s`, and both orientations):

```json
{
  "tick": 0,
  "t_s": 0.0,
  "gnb_position_m": [0, 0, 25],
  "ue_position_m": [100, 0, 1.5],
  "gnb_orientation": { "bearing_deg": 0, "downtilt_deg": 0, "slant_deg": 0 },
  "ue_orientation": { "bearing_deg": 180, "downtilt_deg": 0, "slant_deg": 0 },
  "gnb": { "element_gain_dbi": 4.74, "array_power_gain_linear": 16.0, "total_gain_dbi": 16.78 },
  "ue": { "element_gain_dbi": -22.0, "array_power_gain_linear": 1.0, "total_gain_dbi": -22.0 },
  "propagation": {
    "path_loss_db": 74.63,
    "horizontal_distance_m": 100.0,
    "spatial_distance_m": 102.7,
    "breakpoint_m": 560.0,
    "branch": "pl1"
  },
  "received_signal_w": 1.2e-9,
  "received_signal_dbm": -89.2,
  "noise_w": 1.0e-13,
  "noise_dbm": -100.0,
  "snr_db": 10.8,
  "signal_integration_bandwidth_hz": 20000000,
  "noise_equivalent_bandwidth_hz": 20000000
}
```

`t_s = tick × slot_duration`, where `slot_duration` is derived from `radio.subcarrier_spacing_hz`
(15/30/60/120/240 kHz → 1/0.5/0.25/0.125/0.0625 ms). The loop mirrors `distance.rs::table`:

```rust
impl CooperativeEvaluation for TimelineWorkload<'_> {
    fn controlled(&self, progress: &dyn crate::EvaluationProgress)
        -> Result<crate::EvaluationOutcome, crate::EvaluationFailure>
    {
        self.table(progress).map(|result| match result {
            Some(result) => crate::EvaluationOutcome::Complete(result),
            None => crate::EvaluationOutcome::Cancelled,
        })
    }
}
// fn table(&self, progress) -> Result<Option<Value>, EvaluationFailure>:
//   for (tick, frame) in ticks.iter().enumerate():
//       if !progress.checkpoint(tick as u64)? { return Ok(None); }
//       build ArrayLink from effective gnb/ue state -> LinkBudget::budget(&TimelineReport)
//       push the row (budget + tick/t_s/positions/orientations)
//   if !progress.checkpoint(count)? { return Ok(None); }
//   Ok(Some(json!({"rows": rows})))
```

Export column table (`export.rs` `Flatten` for the timeline), in this exact order: `tick [1]`,
`t_s [s]`, `gnb_position_m_x/_y/_z [m]`, `ue_position_m_x/_y/_z [m]`,
`gnb_orientation_bearing_deg/_downtilt_deg/_slant_deg [deg]`,
`ue_orientation_bearing_deg/_downtilt_deg/_slant_deg [deg]`, then the full budget columns exactly as
the distance sweep (gnb/ue element/array/total gains, `propagation_*`, `received_signal_*`,
`noise_*`, `snr_db`, bandwidths).

## Test suite

**Unit** (`timeline.rs`; verb-led, one assertion, <12 lines, expected AND observed):
`evaluates_each_tick_with_the_link_budget`, `reports_ticks_in_order`, `derives_t_s_from_the_slot_duration`,
`cooperates_at_each_tick_boundary`, `keeps_gnb_array_power_coherent_under_geometric_tracking`,
`updates_geometric_steering_as_the_ue_moves`, `matches_an_independent_two_tick_budget`,
`cancels_without_a_partial_result`.

**Integration** (`tests/http/timeline.rs`): `runs_a_tiny_timeline_to_completion`,
`returns_the_full_time_series_from_result`, `reports_progress_per_tick`,
`returns_409_for_a_cancelled_timeline`, `exports_the_timeline_as_json_and_csv`.

**Smoke** (`tests/smoke/main.rs`): `completes_a_tiny_timeline_scenario` — a 2-tick scenario through the
real `sls run` executable, asserting a finite SNR and the two ordered rows in the monitor.

## Acceptance criteria & definition of done

- [ ] Each tick is evaluated with the accepted link-budget model (auto-track geometric gNodeB steering).
- [ ] Progress is `completed_ticks/total_ticks`; cancellation is checked at tick boundaries.
- [ ] The result is the per-tick time series, persisted and exposed through `/result`.
- [ ] CLI wait, paged TUI inspection, and JSON/CSV export work for a scenario result.
- [ ] `mise run fmt` + full `mise run ci` green; explicit EO/Angry audit documented.
