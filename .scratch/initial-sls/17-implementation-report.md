# Ticket 17 implementation report: evaluation scenario (milestone acceptance gate)

Status: implemented; review HOLD findings fixed; UNCOMMITTED in worktree `thr_nc467fa4yp-1`
for independent re-review.
Contract: [.scratch/initial-sls/issues/17-evaluation-scenario.md](../initial-sls/issues/17-evaluation-scenario.md).
Baseline: `d54fbe0a0c6576bfdc2a85389ef91d9c3b62dc69` (ticket 16 integrated), plus the parent's
directives applied identically to main: `a2130e8` (E2E slow-timeout 10 min, nextest
global-timeout 15 min) and `bb73661` (test-body line limit relaxed to 40 in
`docs/standards/angry-tests.md` and `docs/smoke-tests.md`).
No production behavior changed; `sls-core` untouched; no Python in the Rust runtime or CI.

## Review HOLD round → fix mapping

Second HOLD round (macOS CI + doc accuracy):

- **MANDATORY (macOS CI)** — the memory test and the `/proc/<pid>/status` (`VmHWM`) observation
  are `#[cfg(target_os = "linux")]`-gated end to end: the test and its `MEMORY_BOUND_KIB`
  constant in `e2e/scenario.rs`, the `peak_rss_kib` behavior and the `server_pid` field in the
  fixture (with a matching non-Linux constructor and dispatch call site). macOS neither runs the
  test nor carries dead code; `cargo check -p sls-cli --tests --target x86_64-apple-darwin` is
  clean. Documented reason: procfs does not exist on macOS. The README states the 64 MiB check
  runs on Linux only; all other acceptance checks are platform-neutral.
- **MINOR 1** — the P6 mapping bullet and the stage-timings line now cite the final
  `stages.tsv` values (fmt:check 35 s, test:e2e 26 s, coverage 44 s).
- **MINOR 2** — stored-text figures corrected from the row-value payload to the full store
  sizes: 2.4 MB ticks + ~19.9 MB result ≈ ~22 MB stored text (test comment, README,
  report); the 64 MiB argument only strengthens.
- **MINOR 3** — `plot.py` now points at the public `/export?format=csv` route (with `sls export`
  noted for small results only), since `sls export` is not verified at 20 000 ticks.

First HOLD round:

- **S1 (WAIVED by parent)** — with the 40-line limit (`bb73661`, applied byte-identically), the
  export test body is within policy; not shrunk.
- **S2 (HIGH, EO)** — the receiver-less `csv_rows` helper returning an opaque 4-tuple is replaced
  by the `CsvObservation` object: the constructor binds the exported text, and the `observation()`
  behavior returns the named record (row count, raw unit-bearing header, named first/last rows).
  The fixture method now acts through its object. The report's EO wording no longer claims
  "no statics" as a virtue; it describes the actual design.
- **S3** — the 64 MiB peak-RSS bound now carries a derived rationale in the test, the README and
  `docs/local-pipeline.md`: measured peak ≈ 10.5 MiB for the 20 000-tick streamed run, so 64 MiB
  is ~6× headroom; buffering all tick frames/result rows as parsed JSON (~10–20× the ~22 MB of
  stored text: 19.9 MB result rows + 2.4 MB tick frames) on top of the baseline would exceed it. `local-pipeline.md` keeps its "memory
  budgets remain unset" statement with a scoped exception noting this single regression tripwire
  is not a general memory budget.
- **P1 (ACCEPTED AS A DOCUMENTED LIMITATION)** — product behavior untouched. The README
  reproduction block now uses only the working path (`--detach` + job-list polling + public
  export via `curl`), sets up the isolated `SLS_RUNTIME_DIR`/project first, and states explicitly
  that interactive `sls run` (10 s wait) and `sls export` (1 s response bound) are **not verified
  at 20 000 ticks**, fail visibly, and are a tracked follow-up. The same statement is recorded
  below in "Failure history / limits".
- **P2** — README link corrected to `../../../api/server-api.md`.
- **P3** — README reproduction now creates the isolated runtime/project, copies the scenario,
  runs from the project directory, and derives port/project IDs from the owned stores.
- **P4** — `snr-vs-time.png` removed from the worktree (generated artifact, not committed);
  `plot.py` regenerates it and the README says so.
- **P5** — no action; the `.config/nextest.toml`/docs timeout change stays byte-identical to
  main `a2130e8` for the parent to merge.
- **P6** — report corrected: the export column contract is 32 fields (not 33); the "no statics"
  phrase is removed (S2); the Angry audit cites the relaxed 40-nonblank-line limit (`bb73661`);
  stage timings match `target/ci/stages.tsv` (fmt:check 35 s, test:e2e 26 s, coverage 44 s).

## Files changed

- `docs/science/reference/scenario/evaluation.toml` — **new**, the committed 20 000-tick scenario:
  gNodeB `[0,0,25]` (4×4 panel, geometric steering, static node), UE 1×1 panel moving along +x,
  `x = 100 + 100·(i/19999)` per tick (identity orientation repeated), 3.5 GHz, 46 dBm / 20 MHz /
  290 K / 7 dB NF, 30 kHz SCS. 2.4 MB, taplo-canonical (generator output is byte-identical).
- `docs/science/reference/scenario/generate.py` — **new**, offline generator; regenerates
  `evaluation.toml` and `independent.json` beside the script; reuses the accepted ticket08
  70-digit mpmath `Budget` route (same provenance as the distance reference `expected` column)
  composed on the first/last endpoint geometries.
- `docs/science/reference/scenario/independent.json` — **new**, 70-digit mpmath start/end SNR and
  path loss (string decimals; the Rust test rounds to binary64 only for comparison), tolerance
  pinned at 1e-8 dB, both endpoint configurations recorded verbatim.
- `docs/science/reference/scenario/plot.py` — **new**, offline matplotlib script: exported CSV →
  `snr-vs-time.png` beside the script (verified: SNR falls 54.37 → 48.31 dB over 10 s). The PNG
  itself is a generated artifact and is deliberately not committed.
- `docs/science/reference/scenario/README.md` — **new**, provenance, measured errors, working
  reproduction, documented first-party client limitation.
- `crates/sls-cli/tests/e2e/scenario.rs` — **new**, the five acceptance E2E tests.
- `crates/sls-cli/tests/support/scenario.rs` — **new**, `EvaluationWorkflow` fixture (owned
  runtime/project/process; detach submission; public job-list polling; HTTP/1.1 export reads with
  the deep-suite 10 s budget and a 64 MiB body limit; `/proc` peak-RSS observation) and the
  `CsvObservation` parsing object.
- `crates/sls-cli/tests/support/mod.rs` — dispatch `evaluation-*` workflows (passes the discovered
  port and service PID).
- `crates/sls-cli/tests/e2e/main.rs` — `mod scenario;`.
- `crates/sls-cli/Cargo.toml` + `Cargo.lock` — `ureq` added as a **dev-dependency** (workspace-pinned)
  for the large streamed export reads in the fixture; no runtime dependency changes.
- `.config/nextest.toml`, `docs/development.md`, `docs/local-pipeline.md` — identical to main
  `a2130e8` (E2E 10 min / global 15 min), per the parent directive.
- `docs/standards/angry-tests.md`, `docs/smoke-tests.md` — identical to main `bb73661` (40-line
  test-body limit), per the parent directive.
- `docs/development.md` — one-line Ticket17 note (ticket pattern).
- `docs/local-pipeline.md` — scoped exception sentence for the scenario's pinned peak-RSS
  regression bound (S3 reconciliation).
- `_typos.toml` — registers this worktree's opaque id (project convention).

## Acceptance evidence

1. **Run completes, exactly 20 000 ticks** — `completes_and_reports_twenty_thousand_ticks`:
   `{"exit":0,"state":"succeeded","reported_ticks":20000,"total_points":20000}` from the real
   `sls run --config evaluation.toml --detach` plus the public job list.
2. **First/last positions** — `places_the_ue_at_both_trajectory_endpoints`: tick 0 at
   `[100,0,1.5]` m (`t_s = 0`), tick 19999 at `[200,0,1.5]` m (`t_s = 9.9995`), from the
   exported rows.
3. **Independent agreement** — `matches_the_independent_start_and_end_snr_and_path_loss`:
   absolute errors start loss 0.0 / start SNR 7.1e-15 / end loss 0.0 / end SNR 0.0 dB against the
   70-digit reference; budget 1e-8 dB.
4. **JSON/CSV export** — `exports_json_and_csv_with_the_expected_columns`: 20 000 rows in both
   representations, pinned 32-field column contract (CSV header with units; sorted JSON keys).
5. **Memory-bounded** — `stays_memory_bounded_while_streaming_the_evaluation_scenario`: service
   peak RSS (`VmHWM`) ≤ 64 MiB — ~6× headroom over the measured ≈ 10.5 MiB (derived rationale in
   the test and `local-pipeline.md`) — while the 2.4 MB tick stream and ~20 MB result store flow
   through the job-owned stores. **Linux only**: the observation reads `/proc/<pid>/status`
   (procfs), so the test, the observation and the service-PID plumbing are
   `#[cfg(target_os = "linux")]`-gated and macOS compiles them out (no skip, no dead code;
   `cargo check --target x86_64-apple-darwin` is clean); all other acceptance checks are
   platform-neutral.

Byte-for-byte reproduction: `generate.py` executed twice; both `evaluation.toml` and
`independent.json` reproduced exactly (`sha256sum -c`); the TOML is taplo-canonical
(`taplo fmt --check` clean). Plot: `plot.py` produced a nonempty, physically correct
`snr-vs-time.png` from the exported CSV (manual, offline, not in CI; the PNG is not committed).

## Final gate

`mise run fmt` clean; complete plain `mise run ci` after the final edit: **all 18 stages PASS**
(preflight, fmt:check, check, test:smoke, clippy, docs, lint:workflows, lint:shell,
lint:spelling, machete, deny, lint:commits, test:unit, test:integration, test:e2e, test:doc,
coverage, ci:artifacts — no retries to green; the only worker changes are the parent-directed
`a2130e8`/`bb73661` doc/config applications).

- Tests: **1082 passed, 0 skipped** (unit 129, integration 770, e2e 164, smoke 19; baseline 1077
  - 5 new scenario tests).
- Coverage totals (final run): lines **96.45 %**, functions **95.98 %**, regions **92.99 %**;
  minimum measured file 91.56 % lines (every measured file ≥ 90 %).
- Stage timings (final `target/ci/stages.tsv`): fmt:check 35 s, test:e2e 26 s, coverage 44 s;
  the five scenario E2E tests each pass in ≈ 25–79 s depending on host load (deep budget 10 min).

## Manual EO / Angry audit

- Objects: `EvaluationWorkflow` binds only collaborators at construction; every behavior acts on
  its own state (`admitted`/`completed`/`export`/`peak_rss_kib`); no interior mutability, no
  getters, errors preserve causes; the export agent is built inside the behavior that uses it.
  `CsvObservation` binds the exported text at construction and exposes the parsed record through
  its `observation()` behavior (S2). The fixture returns raw observations and never asserts;
  expected scientific answers come only from the versioned `independent.json`, never from the
  implementation.
- Tests: verb-led, one final assertion each (the physics test composes four expected/observed
  pairs in one zipped tolerance assertion, mirroring the existing `assert_rendered_direction`
  macro pattern), explicit failure messages with expected and observed values, bodies within the
  relaxed 40-nonblank-line limit (`bb73661`), owned temporary runtime/project/process resources
  per test, ephemeral ports, bounded event-driven polling (240 s deadline against the 10-minute
  classification), no sleeps, no retries, no ignored tests. Distinct scenarios per observation:
  two run-only workflows and three export workflows; no shared state between tests.
- Deliberate limits: the peak-RSS observation reads `/proc/<pid>/status` and exists only on
  Linux (`cfg`-gated, compiled out on macOS with no skip and no dead code); the fixture polls the
  job **list** (light validation) and reads exports through an HTTP/1.1 client with the accepted
  deep-suite budget instead of the interactive client's one-second bound (documented limitation,
  P1).

## Failure history / limits

0. **HOLD round (S2/S3/P1–P4/P6)** — fixes mapped in the section above: `CsvObservation` object,
   derived 64 MiB RSS rationale (test/README/`local-pipeline.md`), README rewritten to the
   working `--detach` + public-export reproduction with the isolated runtime/project setup and
   the first-party client limitation stated, broken link fixed, `snr-vs-time.png` removed,
   report claims corrected (32 fields, 40-line limit, stage timings).
1. **First-party client budgets vs. the 20 000-tick scenario (P1, ACCEPTED AS A DOCUMENTED
   LIMITATION)** — the interactive `sls run` wait (10 s) and the `sls export` response bound
   (1 s) cannot carry this scenario in debug builds (evaluation ~15–20 s; streamed JSON export
   ~21 MB ≈ 5 s server-side). Both fail visibly with a timeout and the server retains the work.
   They are **not verified at 20 000 ticks**; extending them is a tracked follow-up. The E2E uses
   `--detach` + public job-list polling and raw HTTP/1.1 export reads with the same ten-second
   budget the ticket-16 integration suite uses; the README reproduction uses the same working
   path. No product change was made (out of ticket scope).
2. A single-record `GET` on a succeeded 20 000-tick job validates every stored row (accepted
   ticket-16 thorough-read contract, O(rows)) and exceeds the one-second interactive bound in
   debug builds; the light listing validation is the fast public observation.
3. ureq's default 10 MiB body limit rejected the 21 MB JSON export; the fixture raises the read
   limit to 64 MiB for these two requests.
4. First parallel run of the five tests exceeded the then-60 s deep budget under CPU contention;
   resolved by the parent-directed E2E 10-minute timeout (`a2130e8`). An interim host-wide flock
   serialization was removed in favor of fully independent tests.
5. Clippy `collapsible_if` in the polling loop — fixed by collapsing the `let` chain.
6. Removed `__pycache__` directories and the generated `snr-vs-time.png` (neither is source).
