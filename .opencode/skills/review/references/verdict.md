# Review verdict format

A review closes with a verdict block. Findings are grouped by axis
(**Standards** / **Spec**), and each finding carries:

- `file:line` of the violation;
- the exact rule/clause or acceptance criterion it violates;
- why it violates;
- a concrete correction.

## Severity taxonomy

| Severity  | Meaning                                       | Blocks acceptance?                         |
| --------- | --------------------------------------------- | ------------------------------------------ |
| MANDATORY | correctness / portability / acceptance defect | yes                                        |
| HIGH      | near-blocking defect                          | yes                                        |
| MEDIUM    | real defect, limited blast radius             | no (must be resolved or explicitly waived) |
| LOW       | minor defect or smell                         | no                                         |
| MINOR     | wording / hygiene; no behavior impact         | no                                         |
| optional  | non-blocking observation                      | no                                         |

## Closing block

```
- Verdict: ACCEPT | HOLD
- Counts: resolved N, open N, new N. Worst severity: X.
- Readiness: <one line>
- Residual limits: <what was not re-verified>
```

- **Readiness** is either "ready to commit/integrate" or the exact list of fixes
  still required.
- **Residual limits** records what the reviewer did _not_ re-verify — e.g. an
  external reference hash, a pipeline inspected (not rerun), a third-party tool
  treated as inspection-only. This is required, not optional: it bounds what the
  verdict actually certifies.

## Re-review (HOLD → round N+1)

1. State the fix mapping: finding → what changed to address it.
2. Re-verify each prior finding is actually resolved (not just claimed).
3. Re-run the regression check; note where the production diff is unchanged.
4. Re-state `Counts: resolved/open/new` and `Worst severity`.

An ACCEPT must carry **zero open MANDATORY/HIGH findings**. Lower findings may be
accepted as documented limitations only if they are recorded honestly in the
failure-history/limits section of the implementation report, never dropped.

## What the orchestrator does next

- ACCEPT → sanity-check the evidence yourself, then commit, integrate, run the
  full gate, and record the handoff (commit hash, gate result, test counts, log
  location) in the delivery plan.
- HOLD → convert the findings into a concrete fix list for the implementer, apply
  the fixes, then spawn a fresh re-review round. Do not fix and re-review in the
  same context.
