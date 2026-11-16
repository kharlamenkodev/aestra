# Ticket12 implementation report

## Baseline and worktree

- Baseline main: `b7da1d33d020d13cc34e62e3652cdaecea2f6c49` (ticket11 integrated at
  `6e72fef`; ticket12 design committed in `b7da1d3`).
- Worktree:
  `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_b967rmdxxe-1/system-level-simulator`.
- All work is **uncommitted** for independent Kimi review. No other ticket, review, thread or main
  state was modified.
- Code contract: [12-design.md](12-design.md). Behavioral contract:
  [12-operational-contract.md](12-operational-contract.md).

## Pre-chosen contract

The implementation follows the chosen operational contract: read-only export of a succeeded job as
JSON or CSV plus a manifest; no scientific model, parameter editor, TUI submission, plots, Python
runtime, resumption or PHY/PDSCH work. Only succeeded jobs export. Queued, running, failed and
cancelled jobs return 409 `result_not_available` with `job_state`; unknown/wrong-project jobs return
404 `job_not_found`; an unsupported nonempty `format` returns 400 `invalid_query`.

Both representations share one canonical flattened table. Object paths join with `_`, vectors
flatten to `_x`/`_y`/`_z`, complex values to `_real`/`_imaginary`, and the direct-path phase matrix
to `direct_path_phases_rad_<r>_<c>` (UE rows, gNodeB columns, columns fastest). A scalar is one row;
a sweep is one row per stored point in index order. Angular sweep wavelength/spacing constants repeat
as constant columns. CSV is RFC 4180 with `\r\n`, `.` decimals, round-trip binary64 text, and a
`key [unit]` header (`branch` has no unit). JSON is `{manifest, rows}`. The manifest carries
`schema_version: 1`, `job_id`, `configuration_hash`, `row_count`, ordered `{key, unit, kind}` columns,
resolved configuration and provenance. The hash is SHA-256 over the sorted-key `serde_json`
serialization of the resolved configuration.

### Design/stored-shape reconciliation

Every numerical field in the design's per-workload tables was reconciled against
`crates/sls-server/src/workload/**` and `docs/api/persisted-observations-v1.json`. No numerical field
is renamed or silently dropped. Two mechanical notes were recorded rather than inventing columns:

- The `link.uma-los.evaluate` and `link.uma-los.sweep` stored results also carry the string metadata
  `bandwidth_convention` and `noise_convention`. Per the operational contract these remain in the
  manifest's configuration/provenance rather than becoming table columns; no numerical field is
  omitted.
- Distance rows store the endpoint local angles beside endpoint budget fields. Design table 3.7 places
  `gnb_zenith_deg`, `gnb_azimuth_deg`, `ue_zenith_deg`, `ue_azimuth_deg` before the full budget set;
  the implementation follows that curated order without dropping any stored budget value.
- JSON row objects are serialized by `serde_json` without `preserve_order`, so their object-key order
  is sorted rather than insertion order. The canonical column order is explicit in the manifest
  `columns` list and the CSV header, both emitted from the same `Flatten::columns` source. This is
  consistent with design section 9 (no `preserve_order`); row values and row order are exact.

## Files changed

Production/server:

- `crates/sls-server/src/export.rs` (new): column wire record, manifest, configuration SHA-256,
  canonical `Rows`, RFC 4180 `Csv`, `Export`, `Flatten` and per-workload flatteners, `Flattened`
  selector.
- `crates/sls-server/src/export/tests.rs` (new): unit contracts for columns, rows, phase sizing,
  quoting, precision, hash stability/sensitivity, ordering and shape errors.
- `crates/sls-server/src/lib.rs`: export module; raw-body `Raw` client contract.
- `crates/sls-server/src/service.rs`: `/manifest` and `/export` routes, CSV attachment reply,
  `export_not_available`/`invalid_query` handling, `features.exports = true`; removed the now
  unreachable 501 job-operation fallback.
- `crates/sls-server/Cargo.toml`, workspace `Cargo.toml`, `Cargo.lock`: `sha2 = "0.10"`.

Production/client:

- `crates/sls-cli/src/export.rs` (new): shared first-party export client (manifest, JSON, CSV, file
  writing, structured non-200 failures).
- `crates/sls-cli/src/export/tests.rs` (new): fake-client unit coverage of selections, success and
  every failure stage.
- `crates/sls-cli/src/lib.rs`: `sls export <job-id> [--format json|csv] [--output <dir>]`.
- `crates/sls-cli/src/monitor.rs`: dispatch plus `e <job UUID>` interaction writing and reporting the
  three files.

Tests/support:

- `crates/sls-server/tests/http.rs`: export integration module declaration; `exports:true` capability.
- `crates/sls-server/tests/http/export.rs` (new): scalar and sweep manifest/JSON/CSV, agreement with
  `/result`, headers, 409/404/400, tampered phase matrix, exports capability.
- `crates/sls-server/tests/support/mod.rs`, `tests/support/export.rs` (new): owned export HTTP
  fixtures.
- `crates/sls-cli/tests/support/mod.rs`: real `sls export` and monitor export workflows.
- `crates/sls-cli/tests/smoke/main.rs`: one real executable export smoke.
- `crates/sls-cli/tests/e2e/main.rs`: one real monitor `e` export E2E.
- `crates/sls-cli/tests/fixtures/long-help.txt`: export subcommand in help.

Documentation:

- `docs/api/openapi.yaml`, `docs/api/implemented-openapi.json`: manifest/export paths and schemas,
  `exports:true`, CSV headers, 400/404/409/500 responses. The two artifacts were checked with a YAML
  and JSON load and are semantically identical.
- `docs/api/server-api.md`, `docs/development.md`, `docs/smoke-tests.md`: implemented behavior,
  verification boundaries and ticket12 smoke/E2E notes.

No file under `crates/sls-core`, `docs/science/reference`, `crates/sls-server/src/workload`, model
revisions or scientific fixtures changed.

## Acceptance evidence

Final complete plain gate, after the last edit:

- Command: `mise run ci`
- Result: **PASS, all 18 stages**, no worker/deadline/threshold override.
- Log: `/tmp/ticket12-ci-rereview7.log`
- Log SHA-256: `28bf410d95b4b97e274a87af322a95251ca78e312530036f65fcaa1fc5bc4b9d`
- Stage measurements: `target/ci/stages.tsv`.
- Test suites:
  - smoke: 18/18
  - unit: 70/70
  - integration: 720/720
  - E2E: 159/159
  - doctests: 0 available, pass
  - final instrumented coverage run: 967/967
- Coverage:
  - total lines **96.40%** (threshold 95)
  - total functions **96.27%** (threshold 95)
  - total regions **92.95%** (threshold 90)
  - minimum per-file line coverage **90.02%** (`crates/sls-server/src/service.rs`, threshold 90)
  - new export modules: `sls-server/src/export.rs` 98.79% lines, `sls-cli/src/export.rs` 98.95%
    lines.

Unit and integration evidence covers:

- column lists per workload, including a 1x2 gNodeB angular-sweep column list, full first row and CSV
  header/row; phase-matrix sizing from resolved panels; stored row ordering; RFC 4180 quoting;
  round-trip binary64 cells; configuration-hash sorted-key stability and sensitivity;
- scalar and sweep `/manifest`, `/export` JSON and `?format=csv` through public HTTP, with complete
  JSON and parsed CSV rows compared against independent expected rows and the complete `/result`
  observation, embedded/standalone manifest equality, CSV header/`Link`/`Content-Disposition`;
- complete scalar manifest identity, schema, row count, columns, configuration, provenance and
  independently computed SHA-256 of the sorted-key configuration;
- failed, cancelled and wrong-project jobs (409 with state, 404), unsupported `format` (400),
  valueless/unknown query parameters selecting JSON, tampered stored result returning 500 with a
  preserved `causes` chain, `exports:true`;
- one actual `sls export` process writes readable CSV plus manifest with units;
- one actual monitor `e <job-id>` interaction writes/report JSON, CSV and manifest.

## Independent review follow-up

Exact finding-to-fix mapping for the blocking review:

- **S1 (fixture-computed booleans/json!(true))** — fixed in all three cited places.
  `crates/sls-server/src/export/tests.rs` now returns both raw digests from the fixture and the named
  test asserts both against independent SHA-256 constants. `crates/sls-server/tests/http/export.rs`
  now returns the raw `(status, problem)` manifest response and asserts status, code, detail and
  `causes` against an independent literal. `crates/sls-cli/src/export/tests.rs` now gives `FakeClient`
  a contact counter, returns the raw contact count and UUID parse error, and asserts
  `(0, "invalid character: found `n` at 0")`; it no longer reduces the observation to `is_err()`.
- **P1 (full-row /result agreement)** — added complete scalar and sweep cases. Each fetches
  `/result`, the manifest, JSON export and CSV export; the test compares complete manifest columns,
  complete JSON rows, complete parsed CSV rows and the complete raw `/result` observation against
  independent expected records (units included).
- **P2 (angular-sweep coverage)** — added an independent 1x2 gNodeB angular-sweep column list, a full
  first-row record with two phase columns and repeated table constants, and a complete CSV
  header/row assertion.
- **P3 (manifest identity)** — added tests for schema `1`, the job identity matching `/result`, row
  count, columns, complete configuration, complete provenance and an independent SHA-256
  (`f088ef7a...e311fa97`) of the sorted-key scalar configuration.
- **P4 (valueless format)** — `ExportQuery::format` now treats a valueless `format` as JSON; the test
  asserts `200 application/json`.
- **P5 (unknown query parameters)** — uncontracted parameters are ignored; the test asserts
  `200 application/json`.
- **P6 (missing route tests)** — added a running-cancel-then-export test returning 409
  `result_not_available` with `job_state: cancelled`, and a job-in-project-A read under project B
  returning 404 `job_not_found`.
- **S8 (flattened error cause chain)** — the export 500 paths that preserve causes are: the
  `Flattened::selection` failure, the manifest render failure, the JSON render failure, the CSV encode
  failure, and the three defensive missing-identifier/missing-configuration/missing-result paths.
  All of them use the existing `FailureProblem` reply, which emits `causes`. The tampered-manifest
  test asserts the complete `causes` chain, and both OpenAPI artifacts plus `server-api.md` document
  cause-chain retention for malformed/incomplete stored export data.
- **S5 (unused receiver)** — replaced `Export::failure(&self, ...)` with `ExportFailure`, a small
  immutable object binding operation/status/body with a `failure()` behavior; the unused receiver is
  gone.

### Second-round review follow-up

- **Residual S1 (raw observations in export fixtures)** — `RawResponse::headers` now returns the raw
  `X-Request-Id` string, and the CSV-header test asserts the raw header values plus that the request
  ID parses as a UUID in the test. The CLI smoke/monitor scenarios now return the actual monitor
  `view`, CSV text, JSON export and manifest content (and path-aware read errors), rather than
  `monitor`/`csv_listed`/`json_listed`/`manifest_written` booleans. The smoke tests assert the raw
  CSV and manifest contents; one E2E test asserts raw JSON, CSV and manifest contents, and a second
  E2E test asserts the monitor view result/unit line and all three export paths. The malformed-UUID
  case already uses the contact counter and raw parse error.
- **S8 (three defensive 500s)** — the missing identifier, configuration and result branches now wrap
  their messages in `Failure` and route through `FailureProblem`, so `causes` is populated; the
  report and OpenAPI/server-api wording now name the exact preserved paths.
- **P1 (sweep `/result` constants)** — the complete sweep comparison now also includes
  `result["observation"].wavelength_m`, `gnb_spacing_m` and `ue_spacing_m`; expected literals are
  `0.5`, `{horizontal:0.25, vertical:0.25}` and `{horizontal:0.25, vertical:0.25}`.
- **S7 (actual)** — `reports_a_manifest_failure_without_writing_files` now returns the raw error and
  output-directory entry names and asserts the directory is empty, so the file-system contract in its
  name is observed.
- **Deferred backlog integrity** — the backlog above restores the first review's S2 (session and
  harness duplication), all S3 pairs, all S9 message locations, S4, S6, the actual S7 item and
  Optional 1-6.

### Third-round review follow-up

- **N1 (E2E line limit)** — added `MonitorExportExpectation`, an owned fixture holding the expected
  CSV, JSON gain, manifest row count and view-token set. Both E2E tests now fetch the raw workflow
  observation and compare it with fixture-owned expected records. Each body is below twelve nonblank
  lines after rustfmt, has one assertion, and the view test compares the found token list with the
  fixture-owned expected token set rather than an inline `.all(...)` predicate.
- **S9 backlog citation** — added the previously omitted
  `crates/sls-server/src/export/tests.rs:499` exact-message assertion
  (`unsupported export workload kind: phy.pdsch.evaluate`, test at `:505`) and corrected the wording
  to list every cited location rather than claiming a complete set of six.
- **Citation drift** — S2 now points at the actual `launch` (`support/export.rs:462`), and S3 points
  `ArrayEndpoint::values` at `:443` and `Coefficient::values` at `:472`.
- **Manual audit claim** — the report now states that ticket12 export test bodies are below twelve
  nonblank lines after the third-round refactor, with the only over-limit items being pre-existing
  E2E tests outside this ticket.

### Fourth-round review follow-up

- **N1 (view-test line limit)** — moved view-token filtering into
  `MonitorExportExpectation::missing_tokens`, which returns the raw list of expected tokens absent
  from the rendered view. The view test now asserts
  `assert_eq!(expectation.missing_tokens(view), Vec::<String>::new(), "... observed {view}")`.
  `MonitorExportExpectation::observation` composes the workflow and returns its raw observation.
  Brace-aware nonblank counts after rustfmt: `completes_a_real_element_job_and_exports_it_from_the_monitor`
  = 9, `renders_the_result_and_export_paths_after_the_monitor_export` = 10.
- **Manual audit wording** — the claim is now true after the fix: both ticket12 E2E export test bodies
  are below twelve nonblank lines.

## Deferred review backlog

These are the first review's non-blocking items, restored in full rather than narrowed to the
follow-up subset. They remain deferred unless a note says this round changed the promised observation.

- **S2 (duplicated test harness)** — `crates/sls-server/tests/support/export.rs` duplicates
  `endpoints.rs` AND `session.rs`: `NotifiedEvaluation` at `support/export.rs:578`,
  `Completion` at `:609`, the server launch at `:462`, and the HTTP session at `:143` duplicate
  `support/endpoints.rs:177`, `:207` and `support/session.rs:4`; only the raw-response read is new.
  Rationale: test-support deduplication is tracked separately and does not affect the export contract.
- **S3 (duplicated column/value enumerations)** — all cited pairs remain separate:
  `ArrayEndpoint::columns`/`values` at `crates/sls-server/src/export.rs:432`/`:443`,
  `Coefficient::columns`/`values` at `:466`/`:472`,
  `PropagationColumns`/`PropagationObservation` at `:712`/`:737`,
  `BudgetColumns`/`BudgetObservation` at `:831`/`:861`, and
  `DistanceFlatten::column_list`/`values` at `:897`/`:920`.
  Rationale: each pair must stay aligned; a shared schema object is a non-blocking refactor.
- **S4 (stateless `BudgetColumns` namespace)** — `crates/sls-server/src/export.rs:831`. Rationale:
  the unit-struct namespace is stateless but currently harmless and tracked for EO cleanup.
- **S6 (fixture getter)** — `crates/sls-server/tests/support/export.rs:370` exposes `project_id()`.
  Rationale: a test-only accessor used to build the expected manifest link, tracked separately.
- **S7 (test name promises an unasserted observation)** — the actual first-review item is
  `crates/sls-cli/src/export/tests.rs:277`
  `reports_a_manifest_failure_without_writing_files`, which previously asserted only the error string.
  This round now also observes the output directory and asserts it is empty, so the promised
  file-system observation is asserted; the residual naming/duplication concern remains deferred.
- **S9 (assertions on private error wording)** — all cited exact-message locations remain, including
  the previously omitted `:499`:
  `crates/sls-server/src/export/tests.rs:442`, `:458`, `:474`, `:499`, `:537`, `:567`, and
  `crates/sls-cli/src/export/tests.rs:261`, `:277`, `:305`, `:329`, `:350`.
  Rationale: internal diagnostic stability, tracked for less brittle matchers.
- **Optional 1 (unread observation in column construction)** — `crates/sls-server/src/export.rs:571`
  and `:579` (also `:674`/`:676`) call `ArrayEndpoint::new("gnb", self.result)` and
  `Coefficient::new(self.result)` for `columns()` although the observation is never read. Rationale:
  constructor shape only; no runtime effect.
- **Optional 2 (phase diagnostic naming)** — `crates/sls-server/src/export.rs:549` names phase
  reading columns without the row index. Rationale: diagnostic wording only.
- **Optional 3 (agent construction dedup)** — `crates/sls-server/src/lib.rs:69` and `:97` repeat ureq
  agent configuration between `exchange` and `raw`. Rationale: small boundary duplication.
- **Optional 4 (`json!(json!(..))` double-wrap)** — e.g. `crates/sls-server/tests/http/export.rs:293`,
  `:321`, `:432`, `:467`. Rationale: test-support serialization only.
- **Optional 5 (sorted-key column-order wording)** — this report's reconciliation note third bullet.
  Rationale: wording clarification between JSON object order and manifest/CSV canonical order.
- **Optional 6 (default-format smoke)** — `crates/sls-cli/tests/smoke/main.rs:103` exercises CSV
  rather than the default JSON representation. Rationale: JSON is covered by unit/integration and
  the monitor E2E, while the smoke keeps one real executable export.

## Failure history and limits

1. The first complete `mise run ci` passed all test stages but failed coverage thresholds: total
   lines 92.90%, functions 93.24%, regions 89.24%; per-file `sls-server/src/export.rs` 76.10%,
   `sls-cli/src/export.rs` 82.50%, `sls-server/src/service.rs` 87.64%. I added independent row/column,
   error-shape, fake-client and tampered-record tests, covered query errors, and removed the
   unreachable 501 fallback. The final gate passes.
2. Direct diagnostic `mise run coverage` runs without the pipeline's private runtime root hit
   pre-existing timing-sensitive tests (100 ms HTTP sweep/runtime checks and 1 s distance CLI/E2E
   channel waits). Targeted reruns passed; the official `mise run ci` sets
   `SLS_TEST_RUNTIME_ROOT` to private tmpfs storage and passed 967/967. Deadlines, workers, retries
   and thresholds were not changed. This does not establish a host-wide timing guarantee.
3. An early tampered-result fixture initially wrote the modification before terminal publication
   completed, so the worker overwrote it. The fixture now waits for an actual terminal state through
   the public job route before tampering. This was a test-fixture ordering defect, not a product
   defect.
4. Logs from failed diagnostic attempts are retained at `/tmp/ticket12-ci.log`,
   `/tmp/ticket12-coverage*.log`; they must not be cited as passing evidence. The passing evidence is
   `/tmp/ticket12-ci-rereview7.log`.

## Manual EO/Angry Tests audit

- Production objects are immutable and constructors only bind values/collaborators. `Column` is an
  explicit serialization-boundary record; `Rows` is the small owned flattened table. Behavior is on
  narrow traits: `Flatten` (2 methods), `Exporting` (3), `Rendering` (1), `Fingerprinting` (1),
  `CsvEncoding` (1), `Recording` (1), `Selecting` (1), and the CLI `ExportFiles`/`Execution` traits.
  There are no public statics, getters, mutable caches or interior mutability. Errors use the crate
  `Failure` alias and preserve causes; no downcasting.
- The server keeps HTTP/wire concerns at the boundary; flattening uses stored result shapes and
  resolved panel dimensions only, and does not re-derive science. A shape mismatch returns an error
  rather than panicking or inventing a column.
- New ticket12 export tests are verb-led, have one final assertion, and each test body is below
  twelve nonblank lines after the third-round refactor (checked mechanically for the new/changed
  export tests; the only over-limit items reported are pre-existing E2E tests outside this ticket).
  Expected column/row references are independent literal JSON data, not calculations performed by the
  implementation under test.
  Tests own their project/runtime/process resources, use ephemeral ports and bounded readiness, and
  existing owned fixtures join/reap children. No sleeps, ignored tests, retries-to-green, weakened
  gates or numerical tolerance changes were introduced.
- Automated success does not certify design compliance; this manual audit is separate from the green
  pipeline.

## Remaining limits

- No streaming/chunked export, server-side filenames, RFC 8785 canonicalization claim, failed/partial
  result export, resumption, plots, parameter editor, TUI submission, Python runtime or PHY/PDSCH
  work was added.
- JSON object-key order is serde_json's sorted map order; the manifest `columns` list and CSV header
  are the canonical order, as described above.
- The worktree remains uncommitted pending independent Kimi review and a parent commit request.
