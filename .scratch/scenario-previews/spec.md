# Scenario previews on the catalog picker

Status: ready-for-agent

Design confirmed: 2026-11-24. Test boundaries explicitly approved during the design interview.
The visual design is attached as a standalone page in `design/new-simulation.html` and is part of
this specification.
This specification authorizes the described feature; publishing it does not implement the feature.

## Problem Statement

The browser's New Simulation dialog lists each cataloged scenario as a text-only card: a label, a
short description, the free-text `trajectory` key, and tick/UE counts. A user is free to pick any
scenario, but cannot see what the scenario actually does before launching it — the geometry and
motion are invisible until a job runs and results are read out-of-band. A user choosing between the
bundled scenarios needs a clear, at-a-glance understanding of each scenario's behavior before
committing to a run.

## Solution

Add a **scenario preview** above each scenario card: an animated, top-down plan view of the
scenario's geometry — a fixed gNodeB tower, each UE as a dot that moves along its path, and a link
line from the gNodeB to each UE — rendered as SVG. The preview loops continuously, but renders a
static final frame when the user prefers reduced motion.

The server derives the preview geometry from its own parsed scenario TOML — the same source it runs
from — downsamples it to a bounded set of frames, and serves it as a `preview` field on
`GET /v1/scenarios`, replacing the free-text `trajectory` key. The browser therefore shows the
scenario's real motion without ever receiving scenario content or tick streams.

## User Stories

1. As a simulation user, I want to see each scenario's motion before launching it, so that I can choose the scenario I actually intend.
2. As a simulation user, I want a top-down plan view of the geometry, so that I can read the gNodeB and UE layout at a glance.
3. As a simulation user, I want the gNodeB shown as a fixed tower marker, so that I can tell the base station from the UEs.
4. As a simulation user, I want each UE shown as a dot that moves along its path, so that I can see the trajectory shape.
5. As a simulation user, I want a link line from the gNodeB to each UE, so that I can see the relationship the scenario is evaluating.
6. As a simulation user, I want the preview to animate continuously, so that motion is communicated without interaction.
7. As a simulation user, I want a static final frame when I prefer reduced motion, so that the preview respects my accessibility setting.
8. As a simulation user, I want all UE dots drawn in one shared color with a single "UE" legend entry, so that scenarios with many UEs stay legible.
9. As a simulation user, I want the Start simulation button pinned to the bottom edge of each card, so that cards of differing description length keep aligned actions.
10. As a simulation user, I want the preview above the card text, so that I read the picture before the words.
11. As a simulation user, I want the preview to reflect the scenario's actual authored motion, so that what I see is what will be simulated.
12. As a radio engineer, I want the "Move Away" preview to show the UE receding along the x-axis, so that I recognize increasing distance and falling SNR.
13. As a radio engineer, I want the "Perpendicular Crossing" preview to show the UE sweeping past the boresight, so that I recognize the closest-approach SNR peak.
14. As a radio engineer, I want the "Two UEs" preview to show one moving and one stationary UE, so that I recognize the multi-UE topology.
15. As a maintainer, I want the preview derived server-side from the parsed scenario, so that the browser cannot drift from the scenario the server will run.
16. As a maintainer, I want the preview payload bounded to a fixed number of frames, so that large scenarios do not produce large catalog responses.
17. As a maintainer, I want the free-text `trajectory` key removed, so that the catalog has one authoritative depiction rather than a redundant string.
18. As an accessibility user, I want the preview to expose an image role and label, so that assistive technology can describe the scenario.
19. As a scenario author, I want adding a scenario to require no new client art or animation code, so that the preview is produced automatically.
20. As a scenario author, I want scenarios with more than two UEs to preview without a growing color legend, so that UE count does not complicate the card.

## Implementation Decisions

### Server-derived preview, bounded and catalog-parse-time

- Preview geometry is derived in the server layer from the already-parsed `TimelineScenario`, not in
  the numerical engine, so the engine stays independent of presentation concerns (per the repository's
  engine/server separation). The derivation runs once at catalog parse time and is stored alongside
  each cataloged scenario.
- Downsampling is a fixed frame budget of **120 frames**: uniform stride over the tick axis with the
  first and last ticks always included. Where `tick_count` is at most 120, every tick is used. The
  bundled scenarios are piecewise-linear in position, so uniform sampling captures them exactly.
- The preview carries every node's `[x, y, z]` position per sampled frame plus a `bounds` rectangle,
  so the client projects plan-view pixels without a second pass and without assuming a coordinate
  range.

### Catalog payload change

- `GET /v1/scenarios` items gain a `preview` field and lose the free-text `trajectory` field. The
  rest of the catalog metadata (label, description, tags, tick/UE counts) is unchanged. Launching
  remains scenario-by-id through the existing route; no launch behavior changes.
- The `preview` shape (agreed during the design interview):

  ```json
  {
    "nodes": [{ "id": "gnb", "kind": "gnb" }, { "id": "ue", "kind": "ue" }],
    "bounds": { "x": [0.0, 210.0], "y": [-150.0, 150.0] },
    "frames": [
      { "nodes": { "gnb": [0.0, 0.0, 25.0], "ue": [100.0, 0.0, 1.5] } }
    ]
  }
  ```

  `nodes` is the fixed roster (one `gnb`, then the UEs in catalog order); `frames` is the sampled
  sequence with every roster node present in every frame; `bounds` spans the true minimum and maximum
  over all sampled positions.

### Client rendering

- The browser renders the preview as SVG through a thin `ScenarioPreview` component driven by a pure
  projection function that maps the server's `preview` (using `bounds`) into plan-view pixel
  coordinates and link segments for a given viewport. The pure function is the unit-test seam; the
  component only binds the loop and accessibility.
- The animation is a `requestAnimationFrame` loop stepping through sampled frames; a triangle-wave
  phase produces a seamless back-and-forth loop. Under `prefers-reduced-motion`, no loop starts and
  the final frame is drawn statically.
- The gNodeB is a fixed green tower marker; every UE is an identically colored dot; each gNodeB-to-UE
  link is a line whose endpoint tracks its UE. The legend shows only "gNodeB" and "UE" — one color per
  role, so a future many-UE scenario does not grow a per-UE color legend.
- The card uses the preview above the text; the Start simulation button is pinned to the card's bottom
  edge (the description flexes so equal-height cards align their buttons).
- The attached page `design/new-simulation.html` encodes the layout, palette (the existing SLS dark
  theme), density, and wording and is part of this specification, following the convention used by the
  web-UI design pages.

## Testing Decisions

### Approved seams

The user explicitly approved these four seams during the design interview.

1. **Server unit — preview derivation.** Extend the existing scenario/timeline tests for: frame count
   equals `min(tick_count, 120)`; first and last frames match the first and last tick positions;
   uniform stride; `bounds` span the real minimum and maximum; the two-UE scenario yields two UE nodes.
2. **Server HTTP — payload shape.** Extend the catalog listing tests to assert every item carries a
   well-shaped `preview` (roster, bounds, sampled frames with all roster nodes present) and no longer
   carries `trajectory`.
3. **Web unit (Vitest) — all three cards render a preview.** Render the full catalog and assert each
   of the three cards shows exactly one preview, plus pure projection-function geometry checks (the
   move-away UE x strictly increases; the perpendicular-crossing UE sweeps y from −150 to +150).
4. **Web e2e (Playwright) — per-card preview.** Extend the New Simulation modal test to assert every
   `.pcard` shows one preview element above the name, and drop the removed `.preset-path` assertion.

### What makes a good test

- Test observable behavior — the served payload and the rendered card — never internal component state
  or the loop's frame scheduling. The projection function is tested as a pure, side-effect-free
  transformation with known inputs and outputs.
- Prior art: the existing server scenario/catalog tests, the catalog listing HTTP tests, the Vitest
  `NewSimulationModal` component test, and the Playwright `d15-new-simulation-modal` e2e spec.

## Out of Scope

- 3D or perspective views, SNR-vs-time curves, and interactive scrub/zoom of the preview.
- Per-scenario hand-authored art, Lottie/GIF assets, or any client-side hardcoded geometry.
- Rendering results, provenance, or scientific values in the browser (unchanged by this feature).
- Changing scenario physics, trajectories, tick counts, or the catalog's launch-by-id behavior.
- A new preview endpoint: the preview is inlined into the existing `GET /v1/scenarios` listing.

## Further Notes

The interview is complete and the user confirmed the shared design before requesting publication,
including the two visual refinements (button pinned to the card bottom edge; all UE dots one shared
color with a single legend entry so future many-UE scenarios scale). The approved testing seams were
discussed explicitly; no additional interview or approval is needed to publish this specification.

The decision to derive previews server-side is recorded in
`docs/adr/0005-server-derived-scenario-previews.md`; the term "Scenario preview" is defined in
`GLOSSARY.md`. This specification preserves the accepted ADRs for server-owned scenarios (0001),
CSV results (0002), browser-only interaction (0003), and internal ingredient stages (0004).

Primary repository context:

- [Domain glossary](../../GLOSSARY.md).
- [Visual design (New Simulation modal)](design/new-simulation.html).
- [Server-derived scenario previews](../../docs/adr/0005-server-derived-scenario-previews.md).
- [Server-owned scenarios](../../docs/adr/0001-server-owned-scenarios.md).
- [Browser interaction](../../docs/adr/0003-browser-sole-surface-cli-lifecycle.md).
- [Multi-UE specification](../multi-ue/spec.md).

Publish and track implementation locally using the project's Markdown issue-tracker conventions. If
implementation is divided into tickets, create one numbered issue per ticket; this specification
remains the feature contract rather than a combined ticket file.
