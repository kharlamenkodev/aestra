# 03: Online client and `scenario ls`

**Status:** resolved

**Blocked by:** 01 (typed execution outcome)

**What to build:** `sls scenario ls` prints the scenario catalog — id, label, description, tags,
tick count, UE count — as a table by default and as raw JSON with `--json`. It auto-starts the
server if none is running. This establishes the thin online client (connect + HTTP) that every later
online command reuses.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

The CLI wraps the server crate's existing seams — `LocalService` (`connect()` discover-or-start) and
`HttpClient` (`Exchange::exchange`) — into typed operations in a new `client` module. `scenario ls`
is the first, simplest consumer: it needs no project, only `GET /v1/scenarios`. `--json`/`-q` are
per-subcommand flags (not global); `--project` is global (already added in ticket 02).

## Files to change

- New `crates/sls-cli/src/client.rs` — `connect()` (returns the service record via
  `LocalService::connect`), a small `get_json(path)` helper over `HttpClient::exchange`, and
  `list_scenarios()` returning typed metadata.
- `crates/sls-cli/src/lib.rs` — add a `scenario ls` subcommand with a `--json` flag, and an
  `Action::ScenarioList { json: bool }` variant.
- `crates/sls-cli/src/application.rs` — handle `Action::ScenarioList`.
- New `crates/sls-cli/src/output.rs` (or similar) — the table renderer shared by later list
  commands.

## Code to write / remove

```rust
// client.rs
pub struct Scenario { pub id: String, pub label: String, pub description: String,
                      pub tags: Vec<String>, pub tick_count: u64, pub ue_count: u64 }
pub fn connect(executable: &Path, runtime: &Path) -> Result<ServiceRecord, Failure>;
pub fn list_scenarios(port: u16) -> Result<Vec<Scenario>, Failure>;
```

Output: a table with columns `ID`, `LABEL`, `TICKS`, `UES`; `--json` prints the raw
`GET /v1/scenarios` array.

## Tests to write

- Parse: `sls scenario ls` → `Action::ScenarioList`; `--json` is captured.
- Execution: `Application::execute` for `scenario ls` against a controlled `tiny_http` listener plus
  a written `server.json` discovery record (prior art: `tests/application.rs`). The fake server must
  answer `GET /v1/health` (ready, matching `server_id`, so `connect()` resolves without spawning)
  and `GET /v1/scenarios` with a canned catalog; assert the table text and the `--json` output.
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — `sls --help` now lists `scenario ls`.

## Acceptance criteria

- [x] `sls scenario ls` lists the catalog as a table; `--json` emits the raw array.
- [x] The command auto-starts the server when none is running.
- [x] The client module exposes `connect` + `list_scenarios` for later tickets to reuse.
- [x] `mise run ci` passes.

## Comments

### Implementation notes (2026-12-03, Kimi implementation child)

- New `crates/sls-cli/src/client.rs`: the reusable online client as stateful objects with trait
  contracts and code-free constructors — `Connect`/`OnlineService` (discover-or-start through
  `LocalService::connect`, so the server auto-starts when absent) and `Catalog`/`RemoteCatalog`
  (`GET /v1/scenarios` through `HttpClient::exchange`). `Scenario` carries the typed metadata
  (id, label, description, tags, tick_count, ue_count) plus the verbatim served record, so `--json`
  never drops fields the client does not model (e.g. `preview`). Non-200 replies and non-array
  bodies surface operational `Failure`s; no new HTTP routes were added.
- New `crates/sls-cli/src/output.rs`: the `Report` output boundary (`StandardOutput` owns the bound
  `std::io::Stdout` stream) and the reusable `Table`/`Render` column renderer for later list
  commands. A row whose cell count differs from the header fails loudly instead of rendering a
  sentinel cell; present-but-empty cells stay valid.
- `crates/sls-cli/src/lib.rs`: `scenario ls` subcommand with a per-subcommand `--json` flag (no
  `-q` offered), `Action::ScenarioList { json: bool }`, and parse tests covering the default table
  selection, `--json`, the global `--project` interaction, and `-q` rejection.
- `crates/sls-cli/src/application.rs`: `Application` now binds its output collaborator explicitly
  through its single code-free constructor (`main.rs` supplies `StandardOutput`); the
  `ScenarioList` branch connects, lists, renders table or raw JSON, and reports through the bound
  boundary. Existing branches report through the same boundary with unchanged text.
- Tests (`crates/sls-cli/tests/application.rs`): the approved dominant seam — a controlled
  `tiny_http` loopback listener on an ephemeral port plus a written `server.json` discovery record
  answering a ready, identity-matching `GET /v1/health` and a canned catalog. Single-assertion
  tests observe the actual requests (`GET /v1/health` then `GET /v1/scenarios`), the aligned table
  text, the raw JSON preserving the unmodeled `preview` field, the `Ok(0)` typed outcome, and
  operational failures for a non-array reply and a rejected (500) request. `long-help.txt`
  regenerated for the new subcommand.
- Spelling gate: the first full run failed at `lint:spelling` (`UES` header, `user equipments`).
  Fixed by registering the legitimate radio abbreviation `UES` beside `UE` in `_typos.toml`
  (narrow domain token, not an exclusion) and rewording to "user equipment (UE) nodes".
- EO steering corrections before the final gate: `StandardOutput` binds the stdout stream instead
  of reaching for the global in behavior; the receiver-less `Table::line` helper became a bound
  `Line` object; the missing-cell sentinel became a real rendering failure. `Render::text` is now
  fallible.
- CI evidence: the initial full run failed at `lint:spelling` (exit 2; later stages not run), log
  `/tmp/sls-cli-orchestration/03-ci-fail-spelling.log`; `03-ci-initial-failed.log` is a separate
  partial run that stopped during `fmt:check` and is not the spelling failure. The next full
  `mise run ci` after those fixes passed all 23 stages, exit 0; log
  `/tmp/sls-cli-orchestration/03-ci-2.log`, stages
  `/tmp/sls-cli-orchestration/03-final-stages.tsv` (291 unit tests passed in the coverage stage).
  A superseded partial run (terminated after the EO corrections were requested) is preserved as
  `03-ci-superseded-partial.log`. EO/Angry Tests compliance was reviewed separately by hand;
  automated success does not certify it.

### Review 1 corrections (2026-12-03, Kimi implementation child)

Review 1 (`/tmp/sls-cli-orchestration/03-review-1.md`) failed on two Standards blockers; the Spec
axis passed. Corrections applied:

- `RemoteCatalog::decoded` (receiver-less static helper) replaced by the bound `CatalogEntry`
  object: the raw served record is bound at construction and `scenario()` decodes from its own
  state; `Catalog::scenarios` maps records through it.
- Negative tests no longer pin unspecified error wording. `tests/application.rs` maps the observed
  `Application::execute` result into the test-owned `Outcome` category (`Exit(i32)` / `Failed`);
  fixture setup failures stay on the separate `Failure` path so a broken fixture cannot masquerade
  as the expected command failure. The malformed-row table test asserts the failure category
  (observed `None` vs rendered text) instead of the message. Malformed-reply, rejected-request,
  and malformed-row regression coverage is preserved.
- `CatalogProbe::catalog` (receiver-less static test-data builder) removed; the canned catalog is
  bound inline by the `listing` secondary constructor, and the JSON expectation is an independent
  literal in the test.
- `CapturedOutput` no longer uses `Arc<Mutex<String>>`; it binds a fixture-owned temporary file
  (created in fixture behavior, constructor only binds) and writes through `&File` with no
  interior mutability. Stdout text is still observed through `Application::execute`.
- The stale `Execution` trait doc comment now mentions the scenario catalog listing.
- Evidence citation corrected above: `03-ci-fail-spelling.log` is the actual `lint:spelling`
  failure; `03-ci-initial-failed.log` is a partial `fmt:check` run.
- Follow-up residuals in the same fixture, corrected before the final gate: the request record no
  longer uses `Arc<Mutex<Vec<String>>>` — the server thread owns a fixture-created request-log
  file, writes each request line before responding, and the observation is read back from that
  owned file after execution; `CatalogProbe` now binds the raw JSON reply text (primary
  constructor binds only, the `listing` secondary constructor only delegates with a literal), and
  decoding happens in the explicit `run` fixture behavior. The gate started before these two
  corrections was stopped and preserved as `03-fix-1-superseded-partial.log` (killed during
  `fmt:check`; never a pass).
- Normal-path fixture completion: `OwnedHttp::finish` now stops the listener and joins the serving
  thread on the normal path, propagating join and request-handler failures instead of discarding
  them in `Drop` (which remains deterministic cleanup for failed/unwinding paths). Both
  `CatalogProbe::run` and `RejectedShutdown` complete the fake server explicitly before returning
  observations, so a broken server fixture can no longer masquerade as the command's expected
  operational failure. `RejectedShutdown` also observes the test-owned `Outcome` category instead
  of an opaque boolean. The gate started before these edits was stopped and preserved as
  `03-fix-1-final-superseded-partial.log` (killed during `fmt:check`; never a pass).
- Final gate evidence for this iteration: `mise run ci` passed all 23 stages, exit 0, after the
  last fixture edit; log `/tmp/sls-cli-orchestration/03-after-review-1-ci.log`, stages
  `/tmp/sls-cli-orchestration/03-final-stages.tsv` (291/291 instrumented unit tests in the
  coverage stage).

### Independent review (2026-12-03)

- PASS on attempt 2 of 5: @thread:thr_jbg9iczzmd (DeepSeek V4.1 Flash 1017).
- Attempt 1 required bound decoder behavior and failure-category assertions; test-support corrections removed shared mutable fake memory and static fixture builders, and explicit server completion now propagates fixture errors.
- Current full local `mise run ci`: 23/23 stages PASS, EXIT:0 (`/tmp/sls-cli-orchestration/03-after-review-1-ci.log`). Review 2 verified this exact candidate; previous failed/partial logs are not passes.
- Implementation: @thread:thr_vqz3p6vck2 (kimi-for-coding, low reasoning). Reports: `03-review-1.md`, `03-review-2.md` in the orchestration evidence directory.
