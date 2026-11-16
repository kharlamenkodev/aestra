# 14: Run the per-tick simulation loop

**What to build:** The worker evaluates an admitted scenario tick-by-tick using the accepted
UMa LOS link-budget model, with the gNodeB geometrically tracking the UE; it reports progress and
cooperates with cancellation per tick, and produces, persists and exposes the per-tick time series.

**Blocked by:** [13: Introduce the scenario file format and validation](13-introduce-scenario-file-format.md).

**Status:** ready-for-agent

- [ ] Each tick is evaluated with the accepted link-budget model (auto-track geometric gNodeB
      steering toward the UE).
- [ ] Progress is `completed_ticks/total_ticks`; cancellation is checked at tick boundaries.
- [ ] The result is the per-tick time series (`tick`, `t_s`, node positions/orientations, and the
      full budget columns), persisted and exposed through `/result`.
- [ ] CLI wait, paged TUI inspection, and JSON/CSV export work for a scenario result.
- [ ] Unit and integration tests cover per-tick evaluation, ordering, cancellation, and
      result/export agreement.
