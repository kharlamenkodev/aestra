# 09: `plot` `--project` migration

**Status:** resolved

**Blocked by:** 01, 02

**What to build:** `sls plot <job-id> <spec> --format png|svg --output <path>` resolves its project
the same way every other command does — via cwd `.sls/` discovery or the global `--project` — instead
of its own local `--project` flag defaulting to `.`. Rendering stays offline and unchanged.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

`plot` is offline: it reads `<root>/.sls/jobs/<job-id>.csv` and shells out to `vl-convert`, using the
existing `OfflinePlot`. The only change is *which* root it uses — today the subcommand owns a
`--project` flag (default `.`); after this ticket it consumes the global `--project` plus the cwd
discovery from ticket 02, and the plot-local flag is removed.

## Files to change

- `crates/sls-cli/src/lib.rs` — remove the plot-local `--project` field from the `plot` subcommand;
  `Action::Plot` now carries the global `project: Option<PathBuf>` (resolved at execution) plus
  `job`, `spec`, `format`, `output`.
- `crates/sls-cli/src/application.rs` — resolve the root (global `--project` or discovery) and pass
  it to `OfflinePlot::new`.

## Code to write / remove

Remove the `#[arg(long, default_value = ".")] project: PathBuf` field from the `plot` subcommand.
In `application.rs`, replace the directly-bound `project` with
`resolve(action.project.as_deref(), &current_dir()?)`.

## Tests to write

- Parse: `sls plot <job> <spec> --format png --output x.png` no longer accepts a plot-local
  `--project`; the global `--project` still parses.
- Discovery/execution: `plot` resolves a `.sls/`-marked tempdir from cwd, and honours the global
  `--project` override (assert the CSV path it reads).
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — the `plot` help no longer shows a local
  `--project`.

## Acceptance criteria

- [x] `sls plot` resolves its project via cwd discovery or the global `--project`.
- [x] The plot-local `--project` flag (and its `.` default) is gone.
- [x] Rendering behaviour is otherwise unchanged and offline.
- [x] `mise run ci` passes.

## Comments

Implementation evidence (2026-12-03):

- `crates/sls-cli/src/lib.rs`: `Action::Plot.project` is now `Option<PathBuf>`; the
  `unwrap_or_else(|| PathBuf::from("."))` dot fallback is removed and the mapping binds the global
  `cli.project` directly. Parse tests: the global `--project` binds `Some(...)` both ahead of the
  plot subcommand and after the plot arguments; `leaves_the_plot_project_unresolved_without_a_flag`
  asserts `None` when no flag is given.
- `crates/sls-cli/src/application.rs`: the `Plot` arm resolves the root through the shared
  `ProjectSelection` seam (`project.as_deref()` override, else cwd walk-up discovery), then passes
  `&root` to the unchanged `OfflinePlot`. Rendering code is untouched and stays offline.
- `crates/sls-cli/tests/application.rs`: new `PlotProbe` (owned temp project with
  `.sls/jobs/<job>.csv` and spec, live discovery record plus a controlled `tiny_http` listener,
  `OwnedHttp::finish` propagating handler/join errors). Tests:
  `renders_a_plot_through_the_project_override` (exit 0; the old `.` default would miss the CSV),
  `never_contacts_a_server_for_a_plot` (zero requests despite a live record),
  `refuses_a_plot_override_without_a_project_store` (typed `Outcome::Failed`). No process-global
  `set_current_dir` anywhere.
- `crates/sls-cli/tests/e2e/plot.rs`: `discovers_the_project_above_the_working_directory` launches
  the real binary with an owned child-process working directory `<project>/a/b` and no `--project`;
  exit 0 proves walk-up discovery and the CSV path `<root>/.sls/jobs/<job>.csv`.
- Long help: regenerated from the post-change binary (`sls --help`, exit 0) and compared with `cmp`
  against `crates/sls-cli/tests/fixtures/long-help.txt` — byte-identical
  (`/tmp/sls-cli-orchestration/09-regenerated-long-help.txt`). The plot-local `--project` was
  already absent from help since ticket 02, so no fixture edit was made.

Validation evidence:

- Baseline gate not duplicated: ticket 08's full-gate log (`/tmp/sls-cli-orchestration/08-ci.log`)
  validates the exact pre-edit source; stage record `09-baseline-stages.tsv`.
- Focused checks (pre-gate, full outputs preserved): sls-cli lib parse tests 56/56,
  `tests/application.rs` 75/75, e2e plot filter 11/11, `cli_contract` 3/3; `mise run fmt:check` and
  `mise run clippy` (`-D warnings`) clean.
- Final full gate: one `mise run ci` after the last edit, PID 433336, full log
  `/tmp/sls-cli-orchestration/09-ci.log`, real exit captured as `ci_exit=0` in
  `/tmp/sls-cli-orchestration/09-ci-exit.txt`; all 23 stages PASS
  (`/tmp/sls-cli-orchestration/09-final-stages.tsv`).
- Prose checks: `.scratch/` is excluded by the dprint and typos configurations, so no prose checker
  applies to this file; no excluded checker pass is claimed.

EO/Angry Tests assessment (manual review of the whole changed production/test diff; automated
success does not certify design compliance): constructors only bind (`PlotProbe::new`/`outside`
follow the existing probe pattern); project resolution stays behind the `Resolution` trait contract;
no utility helpers, getters, receiverless builders, or shared mutable fakes; every acquisition
(tempdirs, listener, serving thread, capture files) has owned cleanup on success and failure with
`finish()` propagating handler/join errors on the normal path; each test is one final assertion,
verb-led, under 40 nonblank lines, with an explicit diagnostic message, no hidden fixture
assertions, and no unspecified error-wording assertions; the typed `Outcome` keeps command failure
distinct from fixture/handler/join failure. No violations identified in the changed code.

Historical note (ticket 05 disclosures, preserved accurately): one broad CSV E2E failure lost its
assertion/status to worker filtering and a subsequent isolated pass does not explain it, and the
`test:web` failure was shown by a controlled probe to be a stale-first-snapshot synchronization
weakness corrected by a bounded owned fixture. Neither is labelled flaky; this ticket's own gate
and focused runs completed without unexplained failures.

### Independent review acceptance

Accepted after DeepSeek review attempt 1 (@thread:thr_6fb2a2x7tw): final `VERDICT: PASS` for Standards, Spec, and Validation. Implementation: @thread:thr_2amw3azwz8. Current-source `mise run ci`: 23/23 stages PASS, `ci_exit=0`; evidence `/tmp/sls-cli-orchestration/09-ci.log`, `09-ci-exit.txt`, and `09-final-stages.tsv`.
