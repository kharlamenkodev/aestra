# 02: Render animated scenario previews

**What to build:** A user opening the New Simulation dialog sees, above the text of each scenario
card, an animated top-down plan view of that scenario: a fixed gNodeB tower, each UE as a dot that
moves along its path, and a link line from the gNodeB to each UE. The preview loops continuously,
drawn as a static final frame when the user prefers reduced motion.

**Blocked by:** 01, Serve scenario preview geometry.

**Status:** ready-for-agent

- [ ] The New Simulation modal renders exactly one preview above the card text on each of the three
      scenario cards.
- [ ] The preview is an SVG plan view: a fixed green gNodeB tower marker, one shared-color dot per UE
      moving along its path, and a link line from the gNodeB to each UE.
- [ ] The Start simulation button is pinned to the card's bottom edge; the legend shows a single
      "gNodeB" and "UE" entry (one color per role, no per-UE colors).
- [ ] The preview animates continuously and renders a static final frame under
      `prefers-reduced-motion`.
- [ ] The rendering is driven by a pure `projectPreview` projection function; the component only
      binds the loop and accessibility (image role and label).
- [ ] Web unit tests render all three catalog scenarios and assert one preview per card, plus
      projection-geometry checks (move-away UE x strictly increases; perpendicular-crossing UE sweeps
      y from −150 to +150).
- [ ] Playwright e2e asserts every `.pcard` shows one preview element above the name.
- [ ] `mise run ci` is green after the final edit; EO and Angry Tests compliance reviewed separately.
