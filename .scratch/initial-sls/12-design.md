# Ticket12 export code design

This is the code-level contract for the ticket12 implementation thread. It pins the
module layout, objects and traits, the per-workload column tables, the wire shapes, and
the test plan. Behavioral decisions live in [12-operational-contract.md](12-operational-contract.md);
where the two differ, the operational contract governs.

Read `AGENTS.md`, `CONTRIBUTING.md`, `docs/standards/elegant-objects.md`,
`docs/standards/angry-tests.md`, `.scratch/initial-sls/spec.md`, and
`docs/api/server-api.md` before changing code. `mise run ci` is the final gate after the
last edit.

## 1. Where code lives

- `crates/sls-server/src/export.rs` (new): the flattening/column model, manifest, CSV
  encoder, and configuration hash. Server-side only; no HTTP or serde of the wire
  envelope lives here beyond plain `serde_json::Value` for inputs/outputs.
- `crates/sls-server/src/service.rs`: add the `manifest` and `export` route handlers and
  set `features.exports = true` in the `/v1/server` payload. Routing already recognizes
  `manifest`/`export` as valid trailing parts; implement the previously-`501` arms.
- `crates/sls-cli/src/export.rs` (new): the shared client-side export (fetch manifest,
  JSON and CSV; write the three files).
- `crates/sls-cli/src/lib.rs`: add the `sls export <job-id>` subcommand to `Cli`/
  `Commands`/`Action` and dispatch it in `Application::execute`.
- `crates/sls-cli/src/monitor.rs`: add the `e <job UUID>` interaction to the monitor
  input loop.
- `crates/sls-cli/src/...` `HttpClient`/`Exchange` (in `sls-server` `lib.rs`): add a
  raw-body read so the client can receive `text/csv`.
- `docs/api/openapi.yaml`, `docs/api/implemented-openapi.json`, `docs/api/server-api.md`:
  document the two routes and the `exports:true` capability. YAML and served JSON must
  remain identical; the prose must match.

## 2. Objects and traits (EO)

All objects are immutable, constructors only bind, and behavior is on narrow traits
(< 5 public methods). No getters, statics, mutable caches, or interior mutability.

- `Column` — a wire record (`key: String`, `unit: String`, `kind: ColumnKind` where
  `ColumnKind` is `Number | String`). Serialization-only, no behavior.
- `Manifest` — binds `job_id`, `configuration_hash`, `row_count`, `columns: Vec<Column>`,
  `configuration`, `provenance`; a `render()` (or `json()`) behavior returns its
  `serde_json::Value`/bytes. Construction binds only.
- `Flatten` (trait) with `fn rows(&self) -> Result<Rows, Failure>` and
  `fn columns(&self) -> Result<Vec<Column>, Failure>` (two methods) — the contract
  that turns a succeeded job's `configuration` + `result` into the flattened table.
  `Rows` is a small owned structure (ordered column keys + row value maps), not a domain
  bag.
- `Export` — binds a `Flatten` collaborator and the manifest inputs; behavior
  `fn json(&self) -> Result<Value, Failure>` and `fn csv(&self) -> Result<Vec<u8>,
  Failure>`. It delegates flattening, so JSON and CSV share one column/row source.
- `Csv` (encoder) — binds the column list; `fn encode(&self, rows: &Rows) -> Result<Vec<u8>,
  Failure>` implements RFC 4180 quoting, `\r\n` rows, `.` decimals, `key [unit]`
  header, round-trip `f64` Display. A small object, not a utility namespace.
- `ConfigurationHash` — binds the resolved `configuration`; `fn sha256(&self) -> Result<String,
  Failure>` returns the hex digest of the sorted-key serialization. Uses the `sha2`
  crate (add `sha2 = "0.10"` to `[workspace.dependencies]` and `sls-server` deps).

Errors reuse the crate's `Failure` alias (`Box<dyn Error + Send + Sync>`), preserving
causes; no downcasting. Stored results are already schema-validated by `RunValidity`, so
flattening a succeeded result is deterministic; a shape mismatch must return an error
rather than panic, but no new error taxonomy is required.

The per-workload flattening is a fixed set of small `Flatten` implementations (one per
kind) rather than one large switch, mirroring how `workload` dispatches. Each maps a
known, schema-validated result to the ordered column list. Reuse the resolved
`configuration` (panel dims, grid) to size the phase-matrix columns; do not re-derive
science.

## 3. Canonical columns per workload

`kind` is `number` except the `branch` columns (string). `unit` is `1` for
dimensionless. Column keys are the mechanical full-path flattening of the stored result
(source field names preserved verbatim, `_`-joined). Order is the exact order columns
appear in JSON rows and CSV headers; `Flatten` must emit this curated order and must not
depend on the source JSON map's iteration order. `[r]`/`[c]` are 0-based matrix indices.

### 3.1 `antenna.element.evaluate` (1 row)

`gain_dbi [dBi]`, `zenith_deg [deg]`, `azimuth_deg [deg]`.

### 3.2 `antenna.endpoints.evaluate` (1 row)

`gnb_zenith_deg [deg]`, `gnb_azimuth_deg [deg]`, `gnb_gain_dbi [dBi]`,
`ue_zenith_deg [deg]`, `ue_azimuth_deg [deg]`, `ue_gain_dbi [dBi]`,
`global_direction_zenith_deg [deg]`, `global_direction_azimuth_deg [deg]`,
`gnb_global_look_direction_zenith_deg [deg]`, `gnb_global_look_direction_azimuth_deg [deg]`,
`ue_global_look_direction_zenith_deg [deg]`, `ue_global_look_direction_azimuth_deg [deg]`.

### 3.3 `antenna.array.evaluate` (1 row)

`gnb_element_zenith_deg [deg]`, `gnb_element_azimuth_deg [deg]`, `gnb_element_gain_dbi [dBi]`,
`gnb_array_factor_real [1]`, `gnb_array_factor_imaginary [1]`, `gnb_array_power_gain [1]`,
`ue_element_zenith_deg [deg]`, `ue_element_azimuth_deg [deg]`, `ue_element_gain_dbi [dBi]`,
`ue_array_factor_real [1]`, `ue_array_factor_imaginary [1]`, `ue_array_power_gain [1]`,
`wavelength_m [m]`, `gnb_spacing_m_horizontal [m]`, `gnb_spacing_m_vertical [m]`,
`ue_spacing_m_horizontal [m]`, `ue_spacing_m_vertical [m]`,
`coefficient_real [1]`, `coefficient_imaginary [1]`, then
`direct_path_phases_rad_<r>_<c> [rad]` for each of the `ue_elements * gnb_elements`
entries, `r` over UE elements, `c` over gNodeB elements.

### 3.4 `antenna.array.sweep` (one row per point)

`index [1]`, `global_direction_zenith_deg [deg]`, `global_direction_azimuth_deg [deg]`,
`gnb_position_m_x [m]`, `gnb_position_m_y [m]`, `gnb_position_m_z [m]`,
`ue_position_m_x [m]`, `ue_position_m_y [m]`, `ue_position_m_z [m]`, then the per-row
array columns of 3.3 (`gnb_element_*`, `ue_element_*`, `*_array_factor_*`,
`*_array_power_gain`, `coefficient_*`, `direct_path_phases_rad_*`), then the table-level
constants `wavelength_m [m]`, `gnb_spacing_m_horizontal [m]`,
`gnb_spacing_m_vertical [m]`, `ue_spacing_m_horizontal [m]`, `ue_spacing_m_vertical [m]`
as constant columns.

### 3.5 `propagation.uma-los.evaluate` (1 row)

`path_loss_db [dB]`, `horizontal_distance_m [m]`, `spatial_distance_m [m]`,
`breakpoint_m [m]`, `branch [string]`.

### 3.6 `link.uma-los.evaluate` (1 row)

`gnb_element_gain_dbi [dBi]`, `gnb_array_power_gain_linear [1]`, `gnb_total_gain_dbi [dBi]`,
`ue_element_gain_dbi [dBi]`, `ue_array_power_gain_linear [1]`, `ue_total_gain_dbi [dBi]`,
`propagation_path_loss_db [dB]`, `propagation_horizontal_distance_m [m]`,
`propagation_spatial_distance_m [m]`, `propagation_breakpoint_m [m]`,
`propagation_branch [string]`, `received_signal_w [W]`, `received_signal_dbm [dBm]`,
`noise_w [W]`, `noise_dbm [dBm]`, `snr_db [dB]`,
`signal_integration_bandwidth_hz [Hz]`, `noise_equivalent_bandwidth_hz [Hz]`.

### 3.7 `link.uma-los.sweep` (one row per point)

`index [1]`, `sample_distance_m [m]`, `gnb_position_m_x [m]`, `gnb_position_m_y [m]`,
`gnb_position_m_z [m]`, `ue_position_m_x [m]`, `ue_position_m_y [m]`, `ue_position_m_z [m]`,
`global_direction_zenith_deg [deg]`, `global_direction_azimuth_deg [deg]`,
`gnb_zenith_deg [deg]`, `gnb_azimuth_deg [deg]`, `ue_zenith_deg [deg]`,
`ue_azimuth_deg [deg]`, then the full budget column set of 3.6 in the same order.

Column names match the stored field paths so a value's origin is unambiguous. The
implementer must reconcile these tables with the actual stored JSON (the pinned
`persisted-observations-v1.json` shapes and the `result` objects produced in
`workload/`), and must not rename or drop a numerical field silently.

## 4. Wire shapes

Manifest (served at `/manifest` and embedded as `manifest` in the JSON export):

```json
{
  "schema_version": 1,
  "job_id": "<uuid>",
  "configuration_hash": "<64-hex>",
  "row_count": 1,
  "columns": [{ "key": "gain_dbi", "unit": "dBi", "kind": "number" }],
  "configuration": {},
  "provenance": {}
}
```

JSON export: `{ "manifest": { }, "rows": [ { "gain_dbi": 2.0 }, ... ] }`.

CSV: header `gain_dbi [dBi],...` then one `\r\n`-terminated row per flattened row.

## 5. Routes and errors

Reuse the existing `Jobs::job` read (it returns the validated record with `result`).
Build a `Flatten` only for `state == "succeeded"`; otherwise return the existing 409
`result_not_available` reply with `job_state`. Keep `manifest`/`export` behind the same
`parts.len() == 7` GET branch; parse `format` from the query (`format=csv`, anything else
or missing -> json; an unrecognized non-empty value -> 400 `invalid_query`).

CSV needs a non-JSON response: extend `Reply` (or a sibling) so a route can return raw
bytes with a chosen `Content-Type` plus extra headers (`Content-Disposition`, `Link`).
Do not funnel CSV through `serde_json`.

`sls-server/src/lib.rs`: add a method to `Exchange` (now two methods) or a separate
`Text` trait so `HttpClient` can return a raw string body for `text/csv`; the existing
`exchange` stays JSON-only.

## 6. CLI and TUI

`sls export <job-id> [--format json|csv] [--output <path>]`:

- discovers/starts the shared service, opens the current project, fetches the manifest
  and the selected export, and writes it. Default `--output` is the current directory,
  writing `<job_id>.json` / `<job_id>.csv` (and always writing `<job_id>.manifest.json`
  alongside so CSV provenance is retained).
- exits nonzero on any non-200 with the structured error, mirroring `Submission`.
- `--help`/`--version` remain side-effect free.

Monitor `e <job UUID>`: fetch and write the same three files into the selected project
directory and print the paths on the next frame. Unknown/unsuccessful jobs report the
public error; refresh/close/cancel behavior is unchanged.

## 7. Test plan

- **Unit (`sls-server` `export.rs` tests)**: column lists per kind; phase-matrix column
  count from resolved panel dims; round-trip `f64` CSV cells (`.`, no locale); RFC 4180
  quoting of `,`/`"`/newline; config-hash stability and sensitivity to a changed input;
  `rows()` ordering equals `index` order. Fixtures return raw observations; tests hold
  the one assertion.
- **Integration (`sls-server` HTTP tests)**: `/manifest` and `/export` (`json` and
  `?format=csv`) for a scalar and a sweep job through the public API; JSON and CSV agree
  row-for-row with `/result`; CSV `Link`/`Content-Disposition`/header units; 409 for
  failed/cancelled; 404 for unknown/wrong-project; 400 for a bad `format`; `exports:true`
  advertised.
- **Smoke (`sls-cli` tests)**: one tiny completed result exported via the real `sls
  export` executable path and asserted to contain the promised field/unit values; kept
  within the 2 s per-test budget.
- **E2E**: the monitor `e <job-id>` interaction writes the three files and reports them.

No test calls a real user service; every test owns its runtime/project/process, uses
ephemeral ports and bounded readiness, and joins/reaps children. The numerical engine,
all seven workloads, revisions and scientific fixtures remain byte-identical.

## 8. Docs and OpenAPI

Add `manifest` and `export` paths, the manifest/export response schemas, and flip the
`exports` capability to `true` in both OpenAPI artifacts and `docs/api/server-api.md`.
Run `mise run docs` and the prose/spelling checks; keep YAML and served JSON identical.

## 9. Dependencies

Add `sha2 = "0.10"` (workspace + `sls-server`). No CSV crate: the internal `Csv` encoder
is small and fully tested. `serde_json` already has `float_roundtrip`; no `preserve_order`
is enabled, so map serialization is already sorted-key deterministic.
