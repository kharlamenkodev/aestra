# Which observations can an engineer plot together?

Type: grilling
Label: wayfinder:grilling
Status: resolved
Assignee: DeepSeek (this session)
Blocked by: 01

## Question

What information must a measurement expose before it can be selected, filtered, grouped or paired with another? Decide the behavior for same-row values, repeated coordinates, missing values and measurements recorded at different times or for different entities. Use hypothetical future measurements to test the rule.

## Answer

Five rules agreed with the user (2026-11-25):

1. **Field identity**: a field is named by its CSV column key with the `[unit]` suffix stripped; the unit rides along as axis-title metadata. **Dimensions** (text — `ue_id`, `propagation_branch`) are filter/group-only; **measures** (numeric) are plottable on axes.
2. **Pairing**: same-row only — x and y come from one `(tick, ue_id)` row; the row *is* the join. Cross-row/cross-entity joins are out of scope for v1.
3. **Filtering**: equality on dimensions (`ue_id == 'ue_1'`) and range on measures (`120 <= horizontal_distance_m <= 180`), composable with `&&`. No phantom columns.
4. **Missing values**: `NaN` = "not observed", rendered as a gap (no interpolation, no error). The engine-side choice of `NaN` rows vs omitted rows is separate.
5. **Multiple entities / repeated coordinates**: `color`/`detail` defaults to `ue_id` (one series per UE); repeated coordinates are allowed and drawn as-is.

Worked example against a real `two-ue` job: [../../docs/result-analysis/demo-filter.html](../../docs/result-analysis/demo-filter.html).
