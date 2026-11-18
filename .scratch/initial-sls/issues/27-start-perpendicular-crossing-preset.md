# 27: Start the Perpendicular Crossing preset with numerical spot-checks

**What to build:** the second New Simulation card ("Perpendicular Crossing", exact metadata from
`new-simulation.html`) submitting its committed assets through the ticket-26 pipeline, plus the
scientific spot-checks the spec demands: run the preset against an owned server and assert the
SNR parabola — the crossing tick has the highest SNR, and the start/end ticks agree within
tolerance.

**Blocked by:** [26: Start the Move Away preset from the UI](26-start-move-away-preset.md).

**Status:** ready-for-agent

> Read first: `docs/examples/boresight-crossing/README.md` (the parabola claim and trajectory —
> the committed source of truth), the ticket-26 pipeline files (`presets.ts`,
> `NewSimulationModal.tsx`, `api.ts`), `crates/sls-server/tests/support/` (owned-server pattern),
> and the timeline result-row vocabulary in `docs/api/server-api.md` ("Timeline execution and
> result").

## Goal & non-goals

**Goal.** The modal shows both preset cards; starting Perpendicular Crossing runs the committed
30 000-tick scenario to success with the derived name. A deep Rust test proves the physics the
card promises: `snr_db` at the crossing tick exceeds the start and end ticks, and start ≈ end
(symmetric trajectory) within the documented tolerance.

**Non-goals.** No changes to the scenario TOMLs, no new scientific models, no charts in the UI
(plotting stays offline), no third preset.

## Architecture

- The UI work is additive: extend the `Preset` catalog with
  `{ id: "perpendicular-crossing", label: "Perpendicular Crossing", ... }` using the committed
  asset URLs (`/presets/perpendicular-crossing/...`), and render the second card with its exact
  tags (`link.uma-los.timeline`, `30 000 ticks`, `30 s`), description, and trajectory line
  (`UE [100,−150,1.5] → [100,+150,1.5] · 10 m/s`). `submitPreset` is unchanged.
- The spot-check test lives in `crates/sls-server/tests/http/timeline.rs` style — an owned
  server, the preset assets submitted through the public API exactly as the browser would, then
  `/result` rows inspected: index 15 000 (the crossing, closest approach) versus index 0 and
  29 999. Use the existing independent-reference vocabulary for tolerance justification:
  start and end `snr_db` must agree to the recorded tolerance (the trajectory is symmetric, so
  agreement is exact up to the reference tolerance — record the value you assert and its
  rationale in the test).

## Files

- `crates/sls-ui/web/src/presets.ts` — add the second preset entry.
- `crates/sls-ui/web/src/components/NewSimulationModal.tsx` — render both cards.
- `crates/sls-ui/web/src/components/NewSimulationModal.test.tsx` — the second card's fixed
  metadata test.
- `crates/sls-server/tests/http/timeline.rs` (or a new `tests/http/presets.rs` included the same
  way) — the numerical spot-check test, reading the committed assets via `env!("CARGO_MANIFEST_DIR")`.

## Code to write

The catalog entry (exact):

```ts
export const PERPENDICULAR_CROSSING: Preset = {
  id: "perpendicular-crossing",
  label: "Perpendicular Crossing",
  description:
    "The UE crosses the beam at a fixed range, ±150 m across boresight. SNR traces a parabola peaking at closest approach.",
  tags: ["link.uma-los.timeline", "30 000 ticks", "30 s"],
  trajectory: "UE [100,−150,1.5] → [100,+150,1.5] · 10 m/s",
  configUrl: "/presets/perpendicular-crossing/configuration.json",
  ticksUrl: "/presets/perpendicular-crossing/ticks.jsonl",
};
```

The spot-check test (shape; exact assertions per the rules above):

```rust
#[test]
fn peaks_snr_at_the_crossing_and_matches_at_the_symmetric_ends() {
    // owned server + private project; submit configuration.json and stream ticks.jsonl
    // (the same X-Tick-Count contract as the browser); fetch /result
    // one final assertion comparing rows[15000].snr_db, rows[0].snr_db, rows[29999].snr_db
    // with the recorded tolerance and the peak/equality expectations stated in the message
}
```

## Test suite

- Vitest: `renders_the_perpendicular_crossing_card_with_its_fixed_metadata`.
- Deep Rust: `peaks_snr_at_the_crossing_and_matches_at_the_symmetric_ends` (classified as a
  deep test; it runs a 30 000-tick scenario through the real server code — keep it in the deep
  suite, not the fast one).

## Acceptance criteria & definition of done

- [ ] Both preset cards render with the exact mockup metadata; starting the crossing preset reaches succeeded with the derived name.
- [ ] The spot-check test passes with a recorded tolerance and a stated rationale; it is independent of the UI code.
- [ ] `mise run ui:check`, `mise run test:web`, and the full `mise run ci` pass locally after the last edit.
- [ ] The committed scenario TOMLs are untouched.
