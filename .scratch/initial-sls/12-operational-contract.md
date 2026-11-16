# Ticket12 JSON/CSV export contract

Chosen before implementation, on accepted ticket11 main baseline `364f9fd` (ticket11
integrated at `6e72fef`). The design below follows it in [12-design.md](12-design.md);
that document is the code-level contract handed to the implementation thread.

## Scope and capability

Export is read-only retrieval of a completed job's result as JSON or CSV, plus a
manifest that carries the interpretation and provenance needed to use the numbers
outside SLS. It adds no scientific model, no parameter editor, no TUI submission, no
plots, and no Python or other foreign runtime. The numerical engine, all seven
workloads, model revisions and their scientific fixtures are unchanged. Tickets 13–16
remain deferred.

The `exports` capability flag becomes `true`; `durable_jobs`, `job_submission` and
`cancellation` are unchanged. A single-point result and a multirow sweep both export
through the same contract. The TUI export and the public API return the same bytes for
the same job.

## What can be exported

Only a **succeeded** job exports. A queued/running/failed/cancelled job returns 409
`result_not_available` with `job_state`, exactly as `/result` does today. No partial
sweep, no failed-run table, and no fabricated success is exported. Unknown or
wrong-project jobs return 404 `job_not_found`.

## Canonical flattened row model

Both JSON and CSV export the **same** flattened rows. Each result is flattened into an
ordered set of columns; a scalar result is one row, a sweep is one row per point in the
stored evaluation order (row `index` order, matching the resolved grid). The mapping is
deterministic from the pinned observation shapes and the resolved configuration, and is
enumerated per workload in [12-design.md](12-design.md).

- Object fields flatten by joining the full path with `_` (`gnb.element.gain_dbi` ->
  `gnb_element_gain_dbi`, `propagation.path_loss_db` -> `propagation_path_loss_db`).
  Source field names, including their embedded unit suffixes, are preserved verbatim.
- A three-vector position flattens to `_x`, `_y`, `_z` (`gnb_position_m_x`).
- A complex value flattens to `_real`, `_imaginary` (`coefficient_real`).
- The direct-path phase matrix flattens to indexed columns `direct_path_phases_rad_<r>_<c>`
  (0-based row/column), row-major within each panel, columns fastest — the same
  `[UE][gNodeB]` convention the result documents. The column count is the product of the
  two resolved panel element counts and is bounded by the existing panel/sweep limits.
- Table-level scalar constants (e.g. an angular sweep's `wavelength_m`, `gnb_spacing_m`,
  `ue_spacing_m`) become constant columns repeated on every row, so one column list
  describes the whole table.

Every column has a stable `key`, an explicit `unit` (from the vocabulary `dBi`, `dB`,
`dBm`, `deg`, `m`, `W`, `Hz`, `rad`, or `1` for dimensionless), and a `kind` of
`number` or `string`. `branch` is the one per-row string column (`pl1`/`pl2`); pure
metadata constants such as the bandwidth/noise convention identifiers remain in the
manifest's provenance/configuration rather than becoming columns.

## Numerical precision and CSV

Numbers serialize with round-trip precision (the shortest decimal that round-trips to
the same binary64; `serde_json` with `float_roundtrip` already does this for JSON, and
Rust's default `f64` Display matches for CSV). The decimal point is a `.` independent of
locale. CSV follows RFC 4180: `\r\n` row separators, `,` field separators, and quoting
of fields containing a comma, quote or line break by wrapping in `"` and doubling `"`.
The header row is the unit-bearing column name `key [unit]` (`gain_dbi [dBi]`,
`gnb_array_power_gain [1]`, `branch` without a unit). No comment or metadata rows are
embedded in the CSV.

## Manifest

The manifest identifies and interprets one completed run:

- `job_id`, `configuration_hash`, `row_count`, and `schema_version: 1`.
- `columns`: the ordered `[{key, unit, kind}]` list that names every CSV/JSON column.
- `configuration`: the immutable resolved configuration snapshot.
- `provenance`: the immutable model/engine/reference provenance.

`configuration_hash` is SHA-256 over the deterministic sorted-key JSON serialization of
the resolved configuration (the project serializes `serde_json` maps with sorted keys).
It fingerprints the frozen input for external correlation; it is **not** RFC 8785
canonicalization, and no such conformance is claimed.

## API

Two routes are added under the existing project/job path:

- `GET /v1/projects/{project_id}/jobs/{job_id}/manifest` -> 200 manifest JSON.
- `GET /v1/projects/{project_id}/jobs/{job_id}/export` -> JSON export (default).
- `GET /v1/projects/{project_id}/jobs/{job_id}/export?format=csv` -> CSV export.

The JSON export body is `{manifest, rows}` where `rows` is the flattened row array. The
CSV response is `text/csv` with `Content-Disposition: attachment; filename="<job_id>.csv"`
and `Link: </v1/projects/{project_id}/jobs/{job_id}/manifest>; rel="describedby"`.
Responses keep `Cache-Control: no-store` and `X-Request-Id`. An unsupported `format`
value returns 400 `invalid_query`; a non-succeeded job returns 409 as above.

## First-party clients

The TUI gains an `e <job UUID>` export interaction that writes `<job_id>.json`,
`<job_id>.csv` and `<job_id>.manifest.json` into the selected project directory and
reports the paths. A noninteractive `sls export <job-id>` command selects JSON or CSV
(`--format`, default json) and an output path (`--output`), so external analysis can be
scripted without the terminal UI. Both read through the public API; the client does not
recompute or re-serialize scientific numbers. Filenames are chosen by the client, never
by the server.

## Out of scope

No RFC 8785 canonicalization conformance, no server-side export filenames, no streaming
or chunked download, no export of failed/cancelled partial results, no new submission or
mutation surface, no export of a different workload than the seven already stored, and
no PHY/PDSCH work.
