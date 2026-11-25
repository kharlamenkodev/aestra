# 06: Validate and bind a Vega-Lite spec against the field catalog

**What to build:** A pure function that validates a Vega-Lite spec's field references and filters
against the field catalog from ticket 05, and returns the validated, bound spec (field references
resolved to catalog keys) or a clear error. Validation rules: an unknown field reference is
rejected; a filter applied to a field of the wrong kind is rejected (a range filter on a dimension,
or an equality filter on a measure); equality filters are allowed only on dimensions, range filters
only on measures; multiple filters compose with logical `&&`. A missing measure (empty cell or
`NaN`) is treated as a gap, never as an interpolated point or an error.

**Blocked by:** 05 · Reconstruct the field catalog from the self-describing header

**Status:** ready-for-agent

**Files and symbols:** Extend the pure module from ticket 05, e.g.
`crates/sls-server/src/plot/bind.rs`, with a function like `bind_spec(spec: &Value, catalog:
&FieldCatalog) -> Result<BoundSpec, Failure>`. `BoundSpec` is the resolved field-key view the
renderer consumes. No renderer, no engine dependency.

**Acceptance criteria:**

- [ ] A spec referencing a field the Result does not carry fails loudly, naming the offending field.
- [ ] A range filter (`120 <= horizontal_distance_m <= 180`) on a dimension is rejected; an equality filter (`ue_id == 'ue_1'`) on a measure is rejected.
- [ ] Equality on a dimension and range on a measure, composed with `&&`, validate and bind correctly.
- [ ] An empty or `NaN` measure cell is emitted as a gap (no interpolation, no error, no synthetic point).
- [ ] The bound spec carries the unit-bearing axis titles (the `[unit]` becomes the axis title), so the plot stays interpretable without a schema lookup.
- [ ] Unit tests cover unknown-field rejection, kind-mismatched filter rejection, filter composition, gap handling, and unit-to-title mapping.
- [ ] `mise run ci` is green after the final edit; EO and Angry Tests compliance reviewed separately.
