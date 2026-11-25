# 08: Plot semantics and end-to-end reproducibility

**What to build:** Lock down the plot's observable semantics and its reproducibility end to end.
`x` and `y` come from the same `(tick, ue_id)` row — the row is the join, with no cross-row or
cross-entity joins. When a Result has more than one `ue_id`, the `color`/`detail` channel defaults
to `ue_id` so the plot shows one series per UE. Axes are titled with the fields' physical units
(the `[unit]` suffix carried into the title). A missing measure renders as a visible gap. A saved
spec re-run against the same Job reproduces the same plot, so the saved spec is a reproducible
recipe.

**Blocked by:** 07 · `sls plot` offline command with the vl-convert renderer

**Status:** ready-for-agent

**Files and symbols:** End-to-end/process tests (mirroring the existing terminal smoke checks in
`crates/sls-server/tests/`), exercising the real `sls plot` command against a fixture multi-UE
Result. The semantics themselves mostly live in the tickets 05–06 pipeline; this ticket's work is
the assertions and any binding defaults (default `color` to `ue_id`, axis-title unit mapping) that
surfaced only at the process boundary.

**Acceptance criteria:**

- [ ] Plotting SNR against horizontal distance for a single UE produces one series; the same spec against a multi-UE Result produces one series per UE (color/detail defaults to `ue_id`).
- [ ] Axis titles carry the physical units (e.g. `horizontal distance [m]`, `SNR [dB]`), so the plot is interpretable without a schema lookup.
- [ ] Filtering by `ue_id` and by a distance range, composed with `&&`, narrows the plotted rows correctly.
- [ ] A missing measurement renders as a gap, not an interpolated or erroneous point.
- [ ] Re-running the same saved spec against the same Job produces the same plot (byte-stable or visually identical PNG/SVG), establishing the reproducible-recipe property end to end.
- [ ] `mise run ci` is green after the final edit; EO and Angry Tests compliance reviewed separately.
