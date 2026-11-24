# 01: Serve scenario preview geometry

**What to build:** A user opening the New Simulation dialog gets, for every cataloged scenario, a
server-derived preview of that scenario's geometry: the fixed gNodeB and the per-tick UE positions,
downsampled to a bounded set of frames, served as a `preview` field on `GET /v1/scenarios`. The
`trajectory` field stays for now so the existing client remains green.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Each cataloged scenario derives a `preview` with a node roster (one `gnb`, then the UEs in
      catalog order), a `bounds` rectangle spanning the true minimum and maximum over all sampled
      positions, and at most 120 uniformly-sampled frames with the first and last ticks always
      included and every roster node present in every frame.
- [ ] `GET /v1/scenarios` returns `preview` alongside the existing metadata; `trajectory` is still
      present.
- [ ] The two-UE scenario's preview roster contains exactly two UE nodes.
- [ ] Server unit tests cover: frame count equals `min(tick_count, 120)`; first and last frames match
      the first and last tick positions; uniform stride; `bounds` span the real min/max; two-UE node
      count.
- [ ] HTTP test asserts every catalog item carries a well-shaped `preview` (roster, bounds, sampled
      frames with all roster nodes present).
- [ ] `mise run ci` is green after the final edit; EO and Angry Tests compliance reviewed separately.
