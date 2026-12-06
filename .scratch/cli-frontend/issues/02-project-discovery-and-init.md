# 02: Project discovery and `project init`

**Status:** resolved

**Blocked by:** 01 (typed execution outcome)

**What to build:** `sls project init` creates a project — the `.sls/` store with its identity record
— in the current directory, offline (no server). A reusable discovery function finds the nearest
project by walking up the directory tree for `.sls/`. This establishes the project-resolution seam
that every job/result command consumes.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

A project is a root directory marked by a `.sls/` directory holding `project.json` (identity:
`record_version`, `id`, `root`, `created_at`). Two offline concerns land here:

1. **Discovery** — a pure function that, given a start directory, walks up to the filesystem root
   looking for `.sls/`, returning the first directory that contains one.
2. **Init** — writes that identity record. The record's on-disk shape stays owned by `sls-server`
   (it already writes it in the server's project-open path), exposed as one public function so there
   is a single source of truth — the CLI does not hand-roll the format.

The git-style "not a project" error and the `--project` override are wired in this ticket's
resolver, so later job-command tickets only consume it.

## Files to change

- `crates/sls-server/src/project.rs` — add a public `init` that canonicalizes the root, creates
  `.sls/` and `.sls/jobs/`, and writes `project.json` with a fresh id and timestamp (idempotent:
  reuse an existing valid identity rather than destroying it). Export it from
  `crates/sls-server/src/lib.rs`. Reuse the record shape already produced in
  `crates/sls-server/src/archive.rs` (factor the identity creation so the two stay in sync).
- `crates/sls-cli/src/lib.rs` — add a `project init` subcommand and an `Action::Init` variant; add a
  global `--project <abs>` flag (`#[arg(long, global = true)]`) carried through to the action.
- New `crates/sls-cli/src/project.rs` — the pure `discover(start: &Path)` walk-up, plus
  `resolve(root: Option<&Path>, start: &Path)` that returns the canonical root from `--project`
  (canonicalized) or from discovery (failing with the git-style message when absent).
- `crates/sls-cli/src/application.rs` — handle `Action::Init`.

## Code to write / remove

```rust
// sls-server project.rs — public init, record shape must match archive.rs exactly
pub fn init(root: &Path) -> Result<(), Failure> { /* canonicalize, create .sls/, write project.json */ }

// sls-cli project.rs — pure discovery + resolution
pub fn discover(start: &Path) -> Result<PathBuf, Failure>; // walk up for .sls/
pub fn resolve(root: Option<&Path>, start: &Path) -> Result<PathBuf, Failure>;
// error when absent: "not a system level simulator project (or any parent directory): .sls/"
```

The `project.json` record: `{"record_version":1,"id":"<uuid>","root":"<canonical path>","created_at":"<rfc3339>"}`.

## Tests to write

- `sls-server`: unit tests for `init` — creates `.sls/project.json`, round-trips, is idempotent,
  rejects relative/non-directory roots.
- `sls-cli`: parse test (`sls project init` → `Action::Init`); discovery unit tests (finds a parent
  `.sls/`, reports the nearest, errors from a bare directory, resolves a nested subdirectory, honours
  `--project`). Prior art: the pure `opener` function unit tests in `browser.rs`.
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — `sls --help` now lists `project init`.

## Acceptance criteria

- [x] `sls project init` creates `.sls/project.json` offline; re-running reports the directory is already a project without destroying the identity.
- [x] `discover` walks up to the nearest `.sls/`; `resolve` honours `--project` and errors with the git-style message otherwise.
- [x] The identity record shape lives only in `sls-server`; the CLI calls the public `init`.
- [x] `mise run ci` passes.

## Comments

### Implementation notes (2026-12-03, Kimi implementation child)

- `crates/sls-server/src/project.rs`: new public offline-init contract — `Initialize` trait,
  `ProjectInitialization` object (code-free constructor), and `Initialization` outcome
  (`Created`/`Existing`). It canonicalizes via the existing `ProjectDirectory`, creates `.sls/` and
  `.sls/jobs/`, writes `project.json` atomically through `LocalRecord`, and validates/preserves an
  existing identity. The record shape was factored here from `archive.rs` into `FreshIdentity`
  (creation) and `StoredIdentity`/`Record` (validation), so server open and CLI init share one
  source of truth; `archive.rs` now consumes both. Exported `Initialization`, `Initialize`,
  `ProjectInitialization` from `crates/sls-server/src/lib.rs`.
- `crates/sls-cli/src/project.rs` (new): `Resolution` trait with `NearestProject` (pure walk-up for
  `.sls/`, git-style error `not a system level simulator project (or any parent directory): .sls/`)
  and `ProjectSelection` (`--project` override canonicalized via `ProjectDirectory`, discovery
  fallback). Per orchestrator steering, an explicit override without a `.sls/` store is refused
  (``the selected project has no .sls/ store; run `sls project init` first``), so later job
  commands cannot silently initialize a bare override; `project init` itself selects its target
  independently (current dir or `--project`).
- `crates/sls-cli/src/lib.rs`: `project init` subcommand, `Action::Init { project }`, and a global
  `--project <PROJECT>` flag (`global = true`). The plot command's local `--project` was removed in
  favour of the global flag; its mapping keeps the `"."` default, so existing plot parse/e2e
  behavior is unchanged and there is no clap collision.
- `crates/sls-cli/src/application.rs`: `Action::Init` handled offline — canonicalize target,
  initialize, print git-style `Initialized empty project in <path>` /
  `Reinitialized existing project in <path>`, exit `ExitCode::Success`.
- `crates/sls-cli/tests/fixtures/long-help.txt` regenerated from the built binary (`sls --help`
  lists `project` and the global `--project`).
- Tests: server init evidence tests (canonical root binding, RFC 3339 creation time, store entries,
  Created/Existing outcomes, seeded-identity preservation, relative/file root rejections); CLI
  discovery/resolution evidence tests (nested, nearest, bare-directory message, initialized
  override, bare-override refusal, discovery fallback); parse tests (init, init + `--project`,
  global flag before subcommand); offline execution integration tests
  (`crates/sls-cli/tests/project.rs`: store entries, empty runtime footprint proving no server
  contact, success outcome, seeded identity preserved across reruns); e2e process tests
  (`crates/sls-cli/tests/e2e/init.rs`: both announcements with exit code 0).
- Steering rework: replaced string-scenario/bool fixtures with typed evidence objects returning
  observed values compared against explicit expected values (`assert_eq!` diagnostics); no fixture
  asserts on behalf of tests and no catch-all scenario arms.

### CI evidence

- Full `mise run ci` after the final source/test/fixture edit: PASS, exit 0, all 23 stages
  (`ci:preflight` … `ci:artifacts`), including `fmt:check` (228 s), `clippy`, `test:unit` (25 s),
  `test:integration` (157 s), `test:e2e` (303 s), `coverage`.
- Log: `/tmp/sls-cli-orchestration/02-ci.log`; stage table:
  `/tmp/sls-cli-orchestration/02-final-stages.tsv` (copy of `target/ci/stages.tsv`).
- Pre-edit baseline: orchestrator-provided ticket-01 final gate (`02-baseline-stages.tsv`,
  `01-final-ci.log`); no duplicate baseline was run.

### Review 1 correction (2026-12-03)

- Blocking Standards finding fixed in
  `crates/sls-server/src/project.rs` `records_the_creation_time_in_rfc3339`: the
  `assert!(parse(...).is_ok())` concealed the observed parse failure; it is now
  `assert_eq!(parse(...).map(|_| ()), Ok(()), ...)` so a failure shows the expected `Ok(())`
  against the observed `Err` with its parse cause. No behavior or other test changed.
- Focused regression: `cargo test -p sls-server --lib project::tests::records_the_creation_time`
  passes; `cargo fmt --check` clean.
- Full `mise run ci` after this final test edit: PASS, exit 0, all 23 stages. Log:
  `/tmp/sls-cli-orchestration/02-fix-1-ci.log`; refreshed stage table:
  `/tmp/sls-cli-orchestration/02-final-stages.tsv`.

### Independent review (2026-12-03)

- PASS on attempt 2 of 5: @thread:thr_gqdsyvfbba (DeepSeek V4.1 Flash 1017).
- Attempt 1 required a timestamp assertion diagnostic fix; Spec and Validation passed. The correction passed a fresh full `mise run ci` (23/23 stages), then review 2 closed the blocker.
- Reports: `/tmp/sls-cli-orchestration/02-review-1.md` and `02-review-2.md`; fresh gate: `02-fix-1-ci.log`.
- Implementation and correction: @thread:thr_head2nhbdq (kimi-for-coding, low reasoning).
