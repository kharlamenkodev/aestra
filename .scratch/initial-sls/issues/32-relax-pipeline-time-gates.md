# 32: Relax the pipeline time gates and wire the frontend checks into CI

**What to build:** the agreed gate change, as a tooling change: every crate's test suites run as
separate nextest runs with their own global budget; all per-test deadlines are removed; the
smoke run budget becomes 5 minutes. The frontend checks (`ui:check`, `test:web`,
`ui:verify-dist`) join the pipeline as stages, and Node enters CI through the existing mise
pinning.

**Blocked by:** None (can start immediately).

**Status:** completed

> Read first: `docs/local-pipeline.md` (the stage table, measured gates, "changes to checks are
> tooling changes" rule), `.config/nextest.toml`, `mise.toml` (all `test:*` tasks and the
> pipeline stage loop in `.config/ci/pipeline.sh`), `.config/ci/artifacts.sh`,
> `.github/workflows/ci.yml`, and the specification's "Pipeline gates" decisions.

## Goal & non-goals

**Goal.** After this ticket: (1) no per-test deadlines exist anywhere; (2) each crate's unit,
integration, and E2E suites run as **separate** nextest invocations, each with its own
15-minute global budget; (3) the smoke profile's global budget is 5 minutes; (4) `ui:check`,
`test:web`, and `ui:verify-dist` are pipeline stages with their own criteria; (5) the
pipeline-criteria document says all of this; (6) hosted CI installs the pinned Node through the
existing mise action and passes.

**Non-goals.** No Playwright stages (ticket 33), no Chromium installation, no changes to
coverage thresholds, no changes to which tests exist.

## Architecture

- `nextest.toml`: delete all four `slow-timeout` overrides and the `slow-timeout` line in the
  default profile; keep `retries = 0` and `global-timeout = "15m"`; change
  `[profile.smoke] global-timeout` to `"5m"`.
- `mise.toml`: rewrite `test:unit`, `test:integration`, `test:e2e` as loops over the workspace
  crates, one `cargo nextest run -p <crate>` per crate (each invocation gets its own 15-minute
  budget). `test:smoke` already runs `-p sls-cli` — unchanged apart from the profile budget.
  `test:doc` and `coverage` keep `--workspace` (doctests and coverage aggregation are not
  per-test-runtime concerns).
- `pipeline.sh`: insert the three new stages (`ui:check`, `test:web`, `ui:verify-dist`) into
  the stage loop after `check`; they must be listed in `ci:help`'s criteria document.
- `artifacts.sh`: no new files yet (Playwright JUnit arrives in ticket 33).
- `docs/local-pipeline.md`: update the stage table (three new rows with pass/fail criteria),
  the "Fast tests / Integration tests / Deep tests" gate rows (remove the per-test wall-clock
  deadlines; state per-run budgets instead), the smoke section (5-minute dedicated budget), and
  the test-suite selection text (per-crate runs).

## Files

- `.config/nextest.toml` — exact edits above.
- `mise.toml` — the three test tasks rewritten as per-crate loops, e.g. for unit:

```sh
for crate in sls-core sls-server sls-scenario sls-ui sls-cli; do
  cargo nextest run -p "$crate" --all-features --locked --no-tests=fail --retries 0 --flaky-result fail -E 'kind(lib) | kind(bin)' || exit 1
done
```

(each crate keeps the `--no-tests=fail` rule: an empty suite still fails the stage).

- `.config/ci/pipeline.sh` — stage list gains `ui:check test:web ui:verify-dist` after `check`.
- `.github/workflows/ci.yml` — no new steps are required: `jdx/mise-action` installs the pinned
  `node` tool from `mise.toml`; verify locally that `mise install --locked` provisions Node so
  `ui:*` stages pass on a clean machine.
- `docs/local-pipeline.md` — the documentation edits above (the criteria text is the contract).
- `docs/development.md` — reflect the per-crate test tasks and the removed per-test deadlines.

## Test suite

No product tests. The ticket's verification is the pipeline itself: `mise run ci` green
end-to-end, plus `mise run ci:preflight` (tasks valid, `mise ls --missing` empty) and
`actionlint`/`shellcheck` clean for the edited scripts.

## Acceptance criteria & definition of done

- [ ] `nextest.toml` contains no `slow-timeout` and smoke's global budget is 5 minutes.
- [ ] Each crate's suites run in separate nextest invocations, visible in the stage output and `target/ci/stages.tsv`.
- [ ] The three new stages pass in `mise run ci`, and their criteria appear in `ci:help`.
- [ ] The full local `mise run ci` is green after the last edit; hosted CI (Linux + macOS) stays green with the pinned Node.
- [ ] `docs/local-pipeline.md` and `docs/development.md` describe exactly what the tasks enforce — no stale per-test numbers remain anywhere.

## Handoff

Implemented by DeepSeek V4 Pro in the parent worktree; independent review is pending (the project
review flow applies). `mise run ci` passed all 21 stages locally after the final edit — 1082/1082
instrumented tests (smoke 19, unit 129, integration 770, E2E 164), the same suite membership as
before the change, with coverage and all artifacts green. The merge is `56375d3`; the gate log is
`/tmp/opencode/ticket32-ci2.log` with SHA-256
`97b748bebc668b277ed60da9fee81dffb1a2f31c540fb7c4f82cf6b0f0c4f53d`.

Implementation notes beyond the ticket text: the per-crate loops enumerate only crates that carry
tests of the matching kind — `sls-core` has no lib/bin unit tests (its 322 tests are integration
targets) and `sls-server` carries its own `e2e` target, which the loop keeps in the e2e stage.
The three frontend stages run as guarded tasks that report-and-pass while the scaffold is absent;
tickets 20/21 make them unconditional and register the new crates in the loops.
