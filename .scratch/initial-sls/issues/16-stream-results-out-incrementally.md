# 16: Stream results out incrementally

**What to build:** The time-series result is written incrementally per tick and read back
incrementally on `/result` and export, so large outputs never require a giant in-memory table.

**Blocked by:** [14: Run the per-tick simulation loop](14-run-per-tick-simulation-loop.md).

**Status:** ready-for-agent

- [ ] Result rows are appended incrementally per tick, not held as one in-memory table.
- [ ] `/result` and JSON/CSV export read the result incrementally.
- [ ] A large result exports with bounded memory.
- [ ] Unit and integration tests cover incremental result and export for large outputs.
