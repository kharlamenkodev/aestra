# 04: No client path to submit a custom scenario (`sls run --config` retired)

**Status:** needs-triage

**Blocked by:** None.

## Summary

To run "100 Mbps downlink on the existing two-UE scenario with modified parameters", a user needs a
way to submit a scenario with changed `phy`/`radio`/`ticks`. Today there is none: scenarios are
server-owned with fixed parameters, and the retired `sls run --config` submission surface no longer
exists.

## Evidence

- `docs/build-and-run.md` — "The retired `sls run`, `sls export` and monitor subcommands no longer
  exist"; the three bundled scenarios have "parameters … fixed in this version".
- `crates/sls-cli/src/lib.rs` — `rejects_the_retired_run_subcommand` test; only `ui`, `server`,
  and `plot` subcommands remain.
- `crates/sls-server/src/scenario.rs` — the catalog hard-codes `move-away`, `perpendicular-crossing`,
  and `two-ue` via `include_str!`; ids and TOML are embedded in the binary.
- `crates/sls-server/src/workload/timeline.rs` — `resolved()` rejects any client-supplied
  `ticks`: "timeline ticks come from the server-owned scenario catalog".

## Why it matters

Every path to the requested run — new bitrate, new MCS/TBS, or a trajectory that enters the BLER
grid — requires either a code change plus rebuild (add a catalog scenario) or a restored submission
surface.

## Possible resolutions

1. Add a new server-owned catalog scenario (e.g. a "100 Mbps two-UE" variant) and rebuild; simplest
   but requires an engine change per variation.
2. Restore a client submission path (config or scenario upload), which is a larger design change
   touching the retired submission/streaming machinery.

## References

- `.scratch/refactor-server-owned-scenarios/` (the decision that made scenarios server-owned).
- `.scratch/initial-sls/spec.md` (streamed-scenario submission design, now retired).
