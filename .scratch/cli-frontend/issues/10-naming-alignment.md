# 10: Naming alignment in the web UI

**Status:** resolved

**Blocked by:** None (can start immediately)

**What to build:** The web UI's user-facing copy uses the canonical **Job**/**Scenario** terms
instead of "simulation"/"preset", so the glossary is the single source of truth across both
frontends. No functional change to the web UI.

**Before starting:** read `CONTRIBUTING.md` and the standards it links, then run `mise run ci`
before and after.

## Architecture

This is a mechanical copy change, not a behavioural one. The glossary defines **Job** (avoid
"simulation") and **Scenario** (avoid "preset"); the browser copy currently says "simulation" and
"Preset:". Align the strings and update the tests that assert them.

## Files to change

- `crates/sls-ui/web/src/App.tsx` — "New Simulation" → "New Job"; "No simulations yet" → "No jobs
  yet"; any "simulation(s)" in empty-state copy.
- `crates/sls-ui/web/src/components/Dashboard.tsx` — subtitle "Preset:" → "Scenario:".
- `crates/sls-ui/web/src/components/NewSimulationModal.tsx` — "Start simulation" → "Start job";
  "a running simulation" → "a running job".
- `crates/sls-ui/web/src/components/SimulationList.tsx` and `names.ts` — check for any remaining
  "simulation" in user-facing text (component/type names may stay; only copy changes).
- The affected Vitest/Playwright tests that assert on the old strings.

## Code to write / remove

Only string literals change; no logic. Search the web tree for `simulation` and `Preset:` to catch
every occurrence, then replace the user-visible ones (leaving internal identifiers alone).

## Tests to write

- Update Vitest and Playwright assertions that match the old "simulation"/"preset" text; add none.

## Acceptance criteria

- [x] No user-facing "simulation"/"preset" remains in the web UI copy.
- [x] Web UI behaviour is unchanged; all web tests pass.
- [x] `mise run ci` passes.

### Implementation interruption

Independent DeepSeek review attempt 1 (@thread:thr_hti6987xzi) passed the production copy contract but failed changed-test standards compliance; the 12 affected existing cases require correction without adding tests or changing product behavior. The initial gate was stopped during formatting and preserved as `/tmp/sls-cli-orchestration/10-pre-review-superseded-partial.log`; it is PARTIAL, not validation. Implementation thread @thread:thr_9ybiu3fpxz then stopped with `provider.quota`: the requested Kimi model reached its five-hour usage limit, with no reset time supplied. No corrected candidate or final full CI pass is claimed. Review count: 1 of at most 5. Tickets 01–09 are accepted; this ticket remains open.

### Implementation and CI evidence (attempt 2, after reviews 1–4)

**Implementation.** Production copy is string-only: `App.tsx` ("+ New Job", "No jobs yet", "see its jobs", "has no jobs"), `Dashboard.tsx` (`Scenario:` subtitle), `NewSimulationModal.tsx` ("New Job" title, "Start job", "a running job"). Committed dist rebuilt (`index-C94fLTT4.js`) with `assets_generated.rs` regenerated; `ui:verify-dist` confirms reproducibility. Two independent expected fixtures pinning the previous asset hash were updated to the rebuilt committed asset: `crates/sls-ui/src/lib.rs` (URL) and `crates/sls-server/tests/http/web.rs` (URL + exact byte length 248919). Internal identifiers, CSS classes, and component/type names unchanged; no functional UI/server/numerical change.

**Changed-test conformance (reviews 1–4 findings, all corrected).** The 12 affected existing cases (8 Vitest, 4 Playwright) now have single-assertion bodies with explicit failure messages over composed owned observations; test count and all original observations/timing bounds preserved; no tests added. New test support: `src/testing/mountedUi.tsx` (`MountedUi` owns fetch binding/container/render with acquisition-scoped cleanup, AggregateError-preserving partial-release, exact prior-binding restoration incl. `undefined`; `RecentsRecord` owns the recents key), `src/testing/requestJournal.ts` (binding-only constructor; per-observation unique-key sessionStorage request log with undefined-vs-null-safe encoding), `tests/fixtures/openedProject.ts` (owned picker workflow, no hidden assertions, no swallowed probe failures). Fixture request logs and native deferreds are created per `observed()` call; serving behavior is private instance methods; no shared `fetchMock`/closure state in changed paths; unaffected cases keep baseline support.

**Validation.** Focused logs (all postdate final edits, real exits): `10-r3-test-web.log` (86/86), `10-r3-ui-check.log`, `10-r3-ui-smoke-focused.log`, `10-r3-ui-e2e-focused.log`, `10-r3b-sls-ui-unit.log` (3/3), `10-r3b-web-integration.log` (3/3), `10-r3b-fmt-check.log`, `10-r3b-verify-dist.log`. One genuine gate failure occurred and was diagnosed narrowly (stale asset-hash fixtures; retained red evidence `10-after-review-3-ci.log`, `ci_exit=1`, stage `test:unit`), fixed, and followed by one fresh gate. Final mandatory gate: `/tmp/sls-cli-orchestration/10-after-review-4-ci.log`, `10-after-review-4-ci-exit.txt` with `ci_exit=0`, all 23 stages PASS (`/tmp/sls-cli-orchestration/10-final-stages.tsv`). Earlier interrupted/stopped runs (`10-pre-review-superseded-partial`, `10-review-2-superseded-partial`, `10-review-3-superseded-partial`) are PARTIAL, not validation.

**EO/Angry Tests assessment.** Reviewed the whole changed production/test-support path: constructors bind only (supplied collaborators; unique journal keys generated inside observations); resource acquisition begins before effects with deterministic release on success and failure, including partial setup (nested finally; AggregateError preserves setup and cleanup causes); request logs are genuine bounded per-observation Storage resources, not closure fake memory; no hidden fixture assertions, no static helpers or scenario-string dispatchers, no shared mutable fake state in changed paths. Changed tests: verb-led names, one final assertion expression with explicit message, under 40 nonblank lines, event-based waits with original timing bounds, no explanatory comments. No standard weakened, no exemptions claimed. Historical note retained: the ticket-05 Dashboard `test:web` failure (corrected via event synchronization; controlled probe showed weakness only) and the separate lost-detail broad CSV E2E failure (cause unexplained; later passes do not prove flakiness) remain distinct.

Review count used: 4 of 5; formal review 5 pending on the frozen candidate. Status and checkboxes remain root-owned.

### Independent review acceptance — 2026-12-06

Accepted after DeepSeek review attempt 5 of 5 (@thread:thr_hti6987xzi), final `VERDICT: PASS` for Standards, Spec, and Validation. Implementation: @thread:thr_9ybiu3fpxz, resumed with the requested Kimi model after its quota reset. The unchanged reviewed source passed all 23 stages of `mise run ci`, `ci_exit=0`; evidence: `/tmp/sls-cli-orchestration/10-after-review-4-ci.log`, `10-after-review-4-ci-exit.txt`, and `10-final-stages.tsv`. The failed and partial runs above remain historical evidence. No sixth review or commits were made. All ten CLI-frontend tickets are now resolved.
