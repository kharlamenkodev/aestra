# 13: Introduce the scenario file format and validation

**What to build:** A scenario file (TOML) describing one gNodeB and one UE evolving over
slot-aligned time ticks — a static identity section plus an ordered `ticks` sequence of frames —
parses, validates, and resolves into an immutable frozen snapshot. Invalid scenarios fail with
clear diagnostics; a submitted scenario is admitted with that frozen resolved scenario visible in
the job.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] A scenario TOML with static identity (`carrier_hz`, `model`, `radio`, per-node `panel` and
      `element_parameters`) and a `ticks` sequence of frames (`{position_m, orientation}` per dynamic
      node) parses and validates.
- [ ] Node-level static/dynamic is enforced: a static node declares `position_m`/`orientation`
      once in the static section and never appears in `ticks`; a dynamic node appears in every frame.
- [ ] Tick time is derived (`t = index × slot_duration` from `radio.subcarrier_spacing_hz`); no
      timestamp is stored.
- [ ] Invalid scenarios (unknown fields, non-finite values, inconsistent static/dynamic, frame
      gaps) fail with clear diagnostics.
- [ ] Submitting a scenario admits a job whose snapshot carries the frozen resolved scenario.
- [ ] Unit and integration tests cover the format and validation boundaries.
