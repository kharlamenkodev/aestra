# 05: Reconstruct the field catalog from the self-describing header

**What to build:** A pure, renderer-free function that reads a Result CSV's self-describing header
and returns the field catalog: for every column, its **key** (the `[unit]` suffix stripped), its
**unit** (the bracketed suffix, or `1` when none), and its **kind** — a bare key (`ue_id`,
`propagation_branch`) is a **dimension** (text, filter/group-only) and a `key [unit]` label is a
**measure** (numeric, plottable on an axis). The same function produces the clean data binding:
the metadata section is stripped and the unit-bearing header is mapped to bare field keys, so the
renderer sees a field-key view and never touches the raw header.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

**Files and symbols:** Add a pure module in the server crate next to the result writer, e.g.
`crates/sls-server/src/plot/catalog.rs`, exposing a function like `field_catalog(header: &[String]) ->
Result<FieldCatalog, Failure>` plus the header→key mapping used by the data binding. `FieldCatalog`
carries `key`, `unit`, and `kind` (`Dimension` | `Measure`). It must not depend on the renderer or
the numerical engine.

**Acceptance criteria:**

- [ ] A `distance [m]` column yields key `distance`, unit `m`, kind `Measure`; a `ue_id` column yields key `ue_id`, no unit, kind `Dimension`.
- [ ] A `key [1]` label yields unit `1` (a measure), not a bare key.
- [ ] A header that violates the convention (e.g. an unbracketed numeric-looking key, or a bracketed key with no content) is rejected with a loud, specific error rather than guessed at.
- [ ] The data binding returns the field-key view: metadata stripped, every header cell mapped to its bare key.
- [ ] Unit tests cover unit-stripping, dimension-vs-measure classification, the `[1]` case, and header rejection (this is the ticket-04 rule set locked down without a renderer).
- [ ] `mise run ci` is green after the final edit; EO and Angry Tests compliance reviewed separately.
