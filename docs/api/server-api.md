# SLS local server API v1

Status: ticket10 is accepted and integrated at baseline
`e4c9b19ec395a88b14e8af99297fca65c5b58cea`; the parent reported a passing plain main gate before launch.
Ticket11 project persistence is integrated at `6e72fef`. Ticket12 JSON/CSV export is implemented in
its separate worktree, pending independent review.
The [OpenAPI contract](openapi.yaml) and identical [runtime JSON artifact](implemented-openapi.json)
describe this build. The [future proposal](future-server-api.md) remains a separate design;
only the recorded persistence/recovery and export subset is adopted. Testing boundaries are confirmed.
Timeline results are streamed: ticket 16 changed the timeline so each result row is appended
per tick to job-owned storage, the persisted record holds only a `{"rows": N}` summary, and
`/result` plus JSON/CSV export read the store back incrementally with chunked responses.

## Implemented operations

| Method | Path                                                     | Behavior                                                                           |
| ------ | -------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| GET    | `/v1/health`                                             | 200 `{status: "ready", server_id: UUID}`                                           |
| GET    | `/v1/server`                                             | Boot UUID, build version, API major 1, ready state, capability flags               |
| GET    | `/v1/openapi.json`                                       | This build's OpenAPI 3.1 document as JSON                                          |
| GET    | `/v1/scenarios`                                          | Metadata-only catalog of the two bundled timeline scenarios                        |
| GET    | `/v1/fs`                                                 | Read-only directory listing for the project picker; defaults to the user's home    |
| POST   | `/v1/projects`                                           | `{root: "/absolute/existing/directory"}`; 201 on first registration, 200 on reopen |
| GET    | `/v1/projects/{project_id}`                              | Project UUID, canonical root, UTC RFC 3339 created_at                              |
| GET    | `/v1/projects/{project_id}/jobs`                         | 200 admission-ordered job page with optional continuation cursor                   |
| POST   | `/v1/projects/{project_id}/scenarios/{scenario_id}/jobs` | Atomic scenario launch: 202, or 404 for an unknown scenario/project                |
| POST   | `/v1/server/shutdown`                                    | Requires `{}`; 202 `{server_id: UUID, state: "draining"}`, then listener closes    |

Projects are selected independently of server working directory. Canonical aliases share an ID;
distinct roots have separate project-local `.sls/project.json` UUIDs. Metadata carries
`record_version: 1`, root and original creation time. Same-root identity survives client/service
restart. Moving/copying an initialized store to a different canonical root fails with 422
`invalid_project_root`; no migration/import policy is implied. Opening does not read/edit TOML.

### Embedded web root

`GET /` serves the committed SLS UI build embedded at compile time: the app shell as
`text/html; charset=utf-8`, and each hashed build asset by exact path lookup, for example
`/assets/index-*.js` as `application/javascript` and `/assets/index-*.css` as
`text/css; charset=utf-8`. Every web response carries `Cache-Control: no-store` and an exact
`Content-Length`. Any other `GET` outside `/v1` is looked up the same way; a path with no
matching asset — which includes any `..` segment, since the lookup is exact-match — returns the
standard 404 `route_not_found` problem. `/v1/*` routes are unaffected.

### Directory listing

`GET /v1/fs?path=<absolute dir>` lists one directory so the UI can browse this
machine's folders for the project picker. The response is
`{path, parent, entries}`: `path` is the directory's canonical absolute path,
`parent` its canonical parent (`null` at the filesystem root), and `entries`
is `{name, is_dir}` pairs sorted directories first, then by name. A missing or
empty `path` query value selects the user's home directory; the `path` value is
percent-decoded. The listing is read-only and non-recursive; no file contents
are served.

A requested path is refused with 422 `invalid_path` when it is relative,
contains a `..` segment, traverses a symlink (its canonical form differs from
the requested lexical form), or is not a directory. Inside a listed directory,
entry types are read without following links, so a symlinked subdirectory
reports `is_dir: false` and stays non-selectable.

Unknown/unopened project IDs return 404 `project_not_found`.

`job_submission`, `cancellation`, `durable_jobs` and `exports` are true.
`GET /v1/server` advertises all eight implemented workload kinds, including
`link.uma-los.timeline` with schema 1 and its `uma-los-link-budget` /
`uma-los-timeline-v1` model selection, and `link.uma-los.sweep` with schema 1
and its `uma-los-link-budget` / `uma-los-distance-v1` model selection.
Previously supported workloads and model revisions remain advertised alongside
them.
Standalone workload: `antenna.element.evaluate`, schema 1; model: `3gpp-element`, revision
`tr38901-19.1.0-v1`. [The scientific contract](../science/element-contract.md) pins the baseline,
local conventions, defaults, configurable envelope, independent constants and numerical tolerance.

`POST /v1/projects/{project_id}/jobs` accepts `{configuration: ...}` and returns 202 with a
queued job, UUID, global admission_sequence, progress 0/1 and a fully resolved immutable configuration/provenance snapshot.
`GET /v1/projects/{project_id}/jobs/{job_id}` retrieves the job; append `/result` for its
successful result (gain_dbi, zenith_deg, azimuth_deg, plus resolved configuration and provenance).
Successful jobs have state succeeded, progress 1/1 and finished_at. Failed numerical jobs have
state failed, finished_at and `{code: "invalid_element_input", message: ...}` with the invalid
field/value/range; no gain is fabricated. Range validation happens during execution, so finite
out-of-range observations are admitted and then fail. Malformed shapes, unknown fields, unsupported
schema/workload/model/revision return 422 invalid_configuration before admission. Storage publication
failure returns 500 job_storage_error. Missing jobs return 404 job_not_found; an unsuccessful
job's result returns 409 result_not_available. A succeeded job also serves `/manifest` and `/export`
with JSON or CSV; failed, cancelled or unfinished jobs return the same 409 there. Cancellation is
described below. These are implemented routes; the separately linked future proposal is not adopted
wholesale.

### Persisted run schema and recovery

The [chosen operational contract](../../.scratch/initial-sls/11-operational-contract.md)
was recorded before changing durable execution. `.sls/jobs/<job UUID>` stores one
schema-1 complete JSON record: original job/project/submitting-boot IDs, admission
sequence, lifecycle metadata, complete resolved configuration and model/spec/reference
provenance. Successful terminal metadata for the seven buffered workloads and their entire
scientific result share one atomic file publication. A timeline job instead persists only a
row-count summary `{"rows": N}` as its result, because its rows are appended per tick to the
job-owned `.sls/jobs/<job UUID>.result` store (JSON Lines, one row per line) during execution;
`finish` stores the summary in the record and the full table lives only in the store.
There is no separate result reference that can become missing for the buffered workloads.
A timeline scenario admitted through the two-phase streaming path additionally
owns `.sls/jobs/<job UUID>.ticks`, the append-only JSON Lines store of its
streamed tick frames; every timeline job owns `.sls/jobs/<job UUID>.result`, the
append-only JSON Lines store of its evaluated rows. Both are job-owned data that
survive restart exactly like the record and are read one line at a time; a
scenario launched through the atomic launch route has no `.ticks` store — its
parsed frames are held in memory and evaluated one at a time. The job store also recognizes
the transient `.pending`, `.lock` and `.progress` sidecars; those artifacts and the two
job-owned stores are the only recognized files besides the record itself. A succeeded timeline record whose result store is
missing, shorter than the summary, or corrupt (an unparsable line, or a row whose tick
does not match its zero-based index) is rejected as an invalid run record, mirroring the
"succeeded record missing its result" rule, so a terminal record can never silently point
at an absent table. Record compatibility note:
ticket 15 changed the timeline configuration contract inside the unreleased
schema-1 record (tick frames moved out of `configuration.ticks` into the job-owned
store, with a server-recorded `configuration.tick_count`); development records from
before this change are not re-readable and no migration is implied. Ticket 16 changed
the persisted timeline result inside the unreleased schema-1 record from an embedded
`rows` array to the `{"rows": N}` summary plus the job-owned `.result` store; development
records from before this change are not re-readable and no migration is implied.
Historical reads never read TOML, evaluate science, or fill omitted current defaults.
The [pinned observation shapes](persisted-observations-v1.json) and public Rust
`RunValidity` contract reject incompatible model/configuration/record versions,
incomplete snapshots, malformed progress/causes/results and unknown job files.
Known compatible historical engine versions remain readable. This validates structure
and provenance, not cryptographic integrity or revalidation of scientific numbers.

The service retains an exclusive OS lock on every opened project store until after
its worker joins; clients of that boot share the lease. A competing live boot cannot
initialize/recover/admit to the same store. Registration and admission remain serialized
by the service. Reopening a project lazily recovers it before publishing its boot
registration: prior-boot queued/running records become `failed` with
`error.code: server_interrupted`, `recovered_at` and `finished_at`. Original progress,
cancellation_requested, IDs/sequence, inputs and provenance remain unchanged. No result
or automatic resumption is supplied. A recorded running cancel request that never
reached terminal publication is therefore interrupted failure; the earlier worker
cancel/completion linearization contract still governs actual worker commits. Committed
succeeded/failed/cancelled records are immutable. Repeated recovery does not rewrite
terminal records. A failed recovery publication fails opening with preserved causes;
a later open retries remaining unfinished records. Historical jobs never enter the FIFO.

File publication creates a unique owned pending file in the destination directory,
writes/flushes and syncs it, renames it over the record, then syncs the parent directory.
Pending files are ignored, retained after uncatchable interruption, and never read as
jobs. A post-rename sync error can return failure after a complete record became visible;
POST retry is not idempotent. Normal process-crash atomicity assumes local filesystem
atomic same-directory rename, working OS locks and readable/writable sync support.
No physical power-loss, media-corruption or arbitrary filesystem guarantee is claimed.
Progress sidecars contain only counts; unsuccessful jobs never expose partial tables.

Malformed stored reads return 500 `invalid_run_record` with a structured cause; missing
or wrong-project job IDs remain 404. Damaged project metadata/records or recovery/lease
failures return 422 `invalid_project_root` with a preserved `causes` chain. Unknown files
are neither migrated nor deleted. Opened projects with unreadable job state can make
shutdown fail with 500 `job_storage_error`; it never fabricates an idle/successful outcome.

### JSON and CSV export

Only a succeeded job exports. `GET /v1/projects/{project_id}/jobs/{job_id}/manifest` returns the
manifest, `GET .../export` returns `{manifest, rows}` as JSON by default, and
`GET .../export?format=csv` returns the same rows as `text/csv`. A queued, running, failed or
cancelled job returns 409 `result_not_available` with `job_state`; unknown or wrong-project jobs
return 404 `job_not_found`; an unrecognized nonempty `format` value returns 400 `invalid_query`.
Missing/empty `format` and unknown query parameters select JSON. Malformed or incomplete stored export data, including a result that cannot be
flattened, returns 500 `invalid_run_record` with its preserved cause chain. No partial sweep,
failed-run table or fabricated row is exported.

Both representations use one canonical flattened table. Stored object paths join with `_`
(`gnb.element.gain_dbi` becomes `gnb_element_gain_dbi`), a position vector becomes `_x`, `_y`, `_z`,
a complex value becomes `_real`, `_imaginary`, and the direct-path phase matrix becomes
`direct_path_phases_rad_<r>_<c>` with `r` over UE elements and `c` over gNodeB elements (columns
fastest). A scalar result is one row; a sweep is one row per stored point in index order. Angular
sweep wavelength/spacing constants repeat as constant columns so one column list describes the whole
table. Every column has a stable key, an explicit unit (`dBi`, `dB`, `dBm`, `deg`, `m`, `W`, `Hz`,
`rad`, or `1`) and kind `number` or `string`; `branch` is the textual cell without a unit.
Bandwidth/noise convention identifiers and other pure metadata stay in the manifest configuration or
provenance instead of becoming columns.

The manifest carries `schema_version: 1`, `job_id`, `configuration_hash`, `row_count`, the ordered
`{key, unit, kind}` columns, the immutable resolved configuration and provenance.
`configuration_hash` is SHA-256 over the sorted-key JSON serialization of the resolved
configuration; it is a deterministic input fingerprint, not RFC 8785 canonicalization.

JSON numbers use round-trip binary64 precision. CSV follows RFC 4180 with `,` separators, `\r\n`
rows, a `.` decimal point, a `key [unit]` header (`branch` has no bracket) and quoting of fields
containing a comma, quote or line break. A CSV response adds
`Content-Disposition: attachment; filename="<job_id>.csv"` and
`Link: </v1/projects/{project_id}/jobs/{job_id}/manifest>; rel="describedby"`. Both representations
keep `Cache-Control: no-store` and `X-Request-Id`.

`sls export <job-id> [--format json|csv] [--output <directory>]` discovers/starts the shared service,
opens the current project, and writes `<job_id>.json` or `<job_id>.csv` plus
`<job_id>.manifest.json`. It exits nonzero with the structured error for any non-200 response. In the
monitor, `e <job UUID>` plus Enter writes `<job_id>.json`, `<job_id>.csv` and
`<job_id>.manifest.json` into the selected project directory and reports the paths. Filenames are
chosen only by clients.

### Queue, cancellation and owned execution

`POST /v1/projects/{project_id}/jobs/{job_id}/cancel` requires `{}` and returns
the actual job snapshot. Queued cancellation returns 200 with state cancelled;
running cancellation returns 202 with state running and `cancellation_requested: true`.
Repeated requests are safe. Terminal cancellation returns 200 without changing the
terminal job, result or timestamps. Unknown/wrong-project jobs return 404;
nonempty actions return 400 invalid_action. Other mutation protections apply.

The service assigns a strictly increasing boot-local `admission_sequence` before
publication. One owned worker consumes an unbounded global FIFO channel across
all projects. There are no timestamp ties or per-project workers. Admission returns
a queued snapshot without waiting for evaluation. Reads and project registration
remain available during numerical execution. Allocation/storage/channel exhaustion
is an error, never silently dropped work. The existing serial request-body boundary
is retained; a slow HTTP body is distinct from background numerical execution.

States are queued, running, succeeded, failed and cancelled. Each snapshot includes
`cancellation_requested`, completed_points and total_points. Queued jobs have no
started_at; running jobs gain started_at; terminal jobs gain finished_at. Progress uses an owned atomic eight-byte sidecar during execution, avoiding rewrites of frozen inputs. Snapshot reads take the same lock and terminal records embed their complete progress. Per-job
owned OS file locks serialize start, progress, cancellation and terminal commit.
A cancellation recorded before terminal commit wins over success or failure;
a committed terminal outcome never changes. Queued cancellation prevents any evaluator
invocation. Client/TUI disconnection never requests cancellation.

Scalar evaluation checks before and after its single point. Angular/distance sweeps
check before each point and after the final point; each intervening checkpoint also
publishes the preceding completed point. A point already in flight finishes before
cooperation. Progress counts successfully evaluated points even when cancellation
arrives during a point; a failed point does not count. These are bounded scientific
point boundaries, without a wall-clock latency guarantee. Completed_points can equal
total_points on a cancelled job when cancellation wins the final commit race.

Only succeeded atomically publishes complete result and terminal metadata together.
Failed/cancelled jobs retain truthful progress and diagnostics but no partial result;
`/result` returns 409 result_not_available with `job_state`, allowing clients to distinguish pending from terminal unavailable results without downloading a successful table twice. Configuration, scientific model revisions
and provenance are immutable. Ordinary evaluation failures and caught evaluator
panics release the worker for subsequent FIFO jobs. A runtime or collaborator fault
(a damaged or missing job-owned store, an incompatible admitted snapshot, or another
boundary failure) completes the admitted job as failed with `worker_evaluation_failed`
and a readable record; a panic becomes failed with
worker_panicked; the panic hook retains its diagnostic, without runtime downcasting.
Storage/channel/runtime faults that prevent truthful publication fail the service
boot with the original cause; the service does not continue serving an eternally
running job. Project-local records survive the boot; recovery is specified below.

The service owns and joins its worker before releasing boot storage on every exit
path. Cleanup closes admission and requests cooperative stop. An injected evaluator
must honor the point-boundary contract; arbitrary forced thread termination is
unsupported. No resumability, idempotency-key replay, export or PHY work is added.
The [pre-implementation decisions](../../.scratch/initial-sls/10-operational-contract.md)
record the adopted proposal subset and remaining lifetime limits.

Listing accepts limit 1–1000 (default 100), repeated valid state filters and a previous page's
next_cursor. It returns admission-ordered project jobs, next_cursor null on the final page;
unknown cursors return 400 invalid_cursor. Invalid parameters return 400 invalid_query.
The monitor traverses all job-list pages before rendering. Sweep result pages are a separate client display window; they do not truncate stored/retrieved rows.

### Oriented endpoint evaluation

`antenna.endpoints.evaluate`, schema 1, uses model `3gpp-element`, revision
`tr38901-19.1.0-orientation-v1`. Read the [orientation contract](../science/orientation-contract.md)
for the exact Release 19 sources, right-handed axes, intrinsic z-y-x rotation order,
angle ranges, numerical tolerances, and canonical seam/pole policy. This workload is
separate from the unchanged standalone local element workload.

`direction` is the global unit ray from gNodeB toward UE, in degrees: zenith
from +z, azimuth from +x toward +y. Each endpoint evaluates the same scalar element
in its own mechanically rotated frame. UE looks back toward gNodeB along the opposite
ray. Both orientations default to identity; UE never steers automatically.
Each required endpoint object (`gnb`, `ue`) accepts optional/null `orientation`
and `element_parameters`. A supplied orientation requires `bearing_deg`,
`downtilt_deg`, `slant_deg`, all finite in [-180,180]. Positive downtilt points
boresight toward -z. Pattern blocks use the same complete five-field contract
as standalone elements. Each endpoint resolves its own defaults. Optional/null
`polarization` resolves to `matched-single`; other selections fail admission.
Slant rotates geometry without polarized-field or mismatch calculations.

The result `observation` has `gnb` and `ue` objects, each with local `zenith_deg`,
`azimuth_deg`, `gain_dbi`, plus `global_direction`, `gnb_global_look_direction`,
`ue_global_look_direction` angle pairs. Global directions preserve the input-inclusive
seam convention; local directions use [-180,180) and canonical zero azimuth at poles.
At a global pole the displayed input azimuth remains an input label, not a unique
physical meridian. Local pole pattern evaluation uses the canonical meridian.
The result envelope retains the fully resolved configuration and provenance,
including `coordinate_convention: right-handed-intrinsic-zyx-v1` and exact clauses.
The monitor displays the global ray, both local directions and gains with units.

Admission, execution failures, result retrieval and project-local lifetime follow the
scalar lifecycle above. Invalid finite geometry is admitted then becomes a failed
job with `invalid_element_input`, a named field/value/range and no result. Nonfinite
JSON/TOML cannot become a successful gain: invalid JSON numbers fail decoding;
TOML NaN/Infinity serialized as null fails configuration admission (422).
No positions, range, path attenuation, array beamforming or gain-to-power calculation
is implied. This workload adds no further scientific models, durability, exports or PHY.

```toml
schema_version = 1
kind = "antenna.endpoints.evaluate"
polarization = "matched-single"

[model]
id = "3gpp-element"

[direction]
zenith_deg = 90
azimuth_deg = 0

[gnb.orientation]
bearing_deg = 32.5
downtilt_deg = 0
slant_deg = 0

[ue.orientation]
bearing_deg = 180
downtilt_deg = 0
slant_deg = 0
```

Run this with the same wait/detach commands below. gNodeB sees local (90,-32.5)
and 5 dBi; UE sees local (90,0) and 8 dBi, within the documented numerical tolerance.
Leaving UE at its identity default instead produces the rear response, -22 dBi.

### TOML submission

Run `sls run --config sls.toml` in the selected project. It discovers/starts the same service,
submits through the public API, waits by default and prints the JSON result. `--detach` prints only
the admitted UUID, without waiting. A failed job or rejected submission exits nonzero with its error.
Client wait is bounded to ten seconds; reaching that deadline retains admitted server work. For a
`link.uma-los.timeline` configuration the client parses the TOML locally, validates and
serializes the parsed `[[ticks]]` entries to one JSON line per tick before submitting
anything (a configuration without `[[ticks]]` or with nonfinite tick numbers is rejected
locally, before any server contact), then submits the static configuration, streams the
prepared lines through the public `/ticks` route with the declared count, and waits as
usual. The client therefore materializes one line per tick in memory; server-side
processing stays bounded to a single line at a time. If streaming fails after admission,
the client cancels the admitted job before reporting the error. Scenario files stay on
the client and the server never reads a file path.

```toml
schema_version = 1
kind = "antenna.element.evaluate"

[model]
id = "3gpp-element"
# Optional revision defaults to the pinned revision and is frozen in the record.

[direction]
zenith_deg = 122.5
azimuth_deg = 32.5
```

This returns 2 dBi. Omitting element_parameters (or passing JSON null) resolves all five defaults.
A null model revision also selects the pinned default. If supplied, that table
must contain all five names documented by OpenAPI; unknown fields are rejected. The monitor reads jobs/results and supports explicit cancellation: it displays gain and local angles with units and displays structured failures.
Editing the TOML file later does not change the admitted snapshot.

Mutations require `application/json` (optional media-type parameters allowed) and a Content-Length
of at most 65536 bytes, except the timeline tick stream below. Unknown project-request fields and
nonempty shutdown actions return 400. Malformed JSON returns 400 `invalid_json`; unavailable,
relative or non-directory project roots return 422 `invalid_project_root`; missing JSON media type
returns 415 `json_required`; oversized or unbounded request bodies return 413
`request_too_large`. Streaming/chunked bodies are supported only for `POST .../ticks`.
Buffered JSON responses normally advertise their exact Content-Length, including large tables and the API document; this avoids forcing clients into a streaming JSON decoder for already-buffered finite data. Streaming/chunked response bodies are used for the timeline `/result` observation and for timeline JSON/CSV export (rows read one at a time from the job-owned result store); streaming/chunked _request_ bodies are supported only for `POST .../ticks`. Chunked framing requires an HTTP/1.1 client: an HTTP/1.0 client would make the server framework buffer the whole streamed body, so the bounded-memory guarantee holds only for HTTP/1.1 (all first-party clients speak HTTP/1.1). Errors use `application/problem+json`, with `type`, `title`, `status`, `detail`, stable `code`, and UUID
`request_id`. All application responses include the matching `X-Request-Id` and `Cache-Control:
no-store`. CORS is not enabled. Host must be `127.0.0.1:<port>` or `localhost:<port>`; other hosts receive
400 `invalid_host`. This is a loopback-only, single-user protocol without authentication.

## Local discovery and process ownership

Plain `sls` selects the current directory and opens a monitor. Discovery lives at
`$HOME/.local/state/sls`, outside project directories. `SLS_RUNTIME_DIR` selects an absolute alternate
location for isolated sessions and tests. The runtime directory must be private (mode 0700); files
inherit its protection. A symlink or a directory accessible to other users is rejected.

`startup.lock` serializes discover-or-start operations. Acquisition is bounded to five seconds.
`service.lock` is held by the service for its entire lifetime; it prevents a stale/unresponsive
registration from creating a competing server. Locks are OS file locks, automatically released on
process exit, not PID files that require guessing whether a process still owns a lock.

`server.json` contains `api_major: 1`, a boot UUID, an optional informational OS PID and a nonzero port. A new listener binds
`127.0.0.1:<port>`; the port is selected by the `SLS_PORT` environment variable, then the
`server.toml` file in the runtime directory, then the default `8935`, and `port = 0` keeps ephemeral
binding. A bind conflict fails startup with an error naming the port and where to change it; there is
no silent fallback. The record is published by atomic rename. Before reusing a record clients check
`/v1/health` for both readiness and the recorded boot identity. HTTP client calls are bounded to one
second, ignore proxy environment settings, and do not follow redirects. Two bounded operations are
wider than this interactive bound. Raw export calls (`/v1/projects/{id}/jobs/{job}/manifest` and
`/export`) stream every stored result row one at a time, so a 20 000-row timeline CSV transfer
legitimately exceeds the interactive one-second bound (the deep suite's own evidence uses a
ten-second budget for exactly this transfer); they are bounded to thirty seconds in total. Streamed
submissions (`POST .../ticks`) carry no total-time deadline at all — only per-operation stalls are
bounded, to thirty seconds, so a large scenario is not capped by a fixed transfer window. The classification
is:

| Observation                                                                      | Discover-or-start behavior                                           |
| -------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Record absent (`NotFound`)                                                       | Start under the startup lock                                         |
| Valid record, TCP connection refused                                             | Treat as stale; start under the startup lock                         |
| Valid ready health with a different boot UUID                                    | Treat as a mismatched record; start under the startup lock           |
| Matching UUID and valid ready health                                             | Reuse the exact verified record                                      |
| Malformed/incompatible record, record I/O error, HTTP protocol/JSON/schema error | Fail with the preserved cause; do not replace or overwrite discovery |
| Probe timeout, reset/other transport error, non-200 health, non-ready state      | Fail; do not infer staleness or attempt replacement                  |

A one-second deadline is an uncertain/unresponsive probe, not proof that a service is absent. The
lifetime lock independently prevents competing services even after a refused/mismatched record.
Damaged discovery requires explicit operator repair; clients never silently destroy its evidence.
Shutdown uses discover-only behavior: absent/stale discovery fails nonzero and never creates a server.

The child runs in a separate process group so terminal interrupts to the monitor do not stop it.
The child reports readiness over a pipe only after acquiring the lifetime lock, binding and publishing
discovery. The parent waits at most five seconds, checks the published identity through HTTP and
kills/reaps its child on startup failure. Errors reach the executable as failures; service diagnostics
are retained in `server.log`. Failed startup never opens a successful monitor. A normal explicit
shutdown removes discovery; after a crash the next startup validates and replaces stale discovery.
After acquiring the exclusive lifetime lock, startup reclaims recognized files in old `projects-<UUID>` indexes and
regular `server.pending` files in its private runtime namespace. Symlink roots and names outside that
reserved namespace are left alone. Boot indexes contain only registrations and admission-order metadata. Cleanup removes only recognized regular index/pending files and empty boot directories; unknown files, nested directories and symlinks are preserved. Project `.sls/` stores are never recursively reclaimed.

The pinned `tiny_http` 0.12.0 response implementation already treats broken pipe, aborted, refused and
reset writes as peer closure. The adapter additionally classifies returned peer-close write failures
(including `NotConnected` and `WriteZero`) as connection-local delivery outcomes and reports them in
service diagnostics. Other response, serialization, listener and shutdown errors still propagate.
The receive loop uses fallible `recv`, rather than an iterator that hides listener failures. A real
HTTP regression waits for `100 Continue` before aborting a body sender, then verifies health and
reuse of the original boot. Request-body reads remain serial and do not have a server-side deadline;
first-party probe deadlines do not imply forced takeover of a slow service.

## Monitor and shutdown

The monitor renders the selected root, project ID and an ID/state/progress
table. Rows are rendered from the received `items`, validating UUID identities, known state values,
progress counts and the page envelope. `No jobs` is rendered only for an empty array; malformed pages
fail visibly. A non-null `next_cursor` is displayed as a first-page limitation, not silently ignored.
`c <job UUID>` plus Enter requests cancellation through the public cancel route. The next refresh shows the actual terminal outcome. `e <job UUID>` plus Enter exports the selected completed job into the project directory and reports the written paths; unknown or unsuccessful jobs show the public error without changing refresh, close or cancel behavior. `r` plus Enter refreshes immediately; it also refreshes once per second. `q` plus Enter or
input EOF closes the monitor. On a terminal the screen redraws in place; redirected output remains
readable for controlled automation. Refreshes use the same public project/job-list routes as external
HTTP clients. A service failure is reported rather than shown as a successful refresh.

Closing a monitor leaves the service alive. `sls server shutdown` discovers an existing server without
starting one, then calls the public shutdown route. A missing/stale service returns a nonzero failure.
If any job is queued/running, shutdown returns 409 server_busy and leaves normal operation unchanged. A running cancellation request remains busy until terminal. Otherwise idle shutdown enters draining atomically with admission, returns 202, closes the listener, joins its worker and releases boot storage. Project stores survive shutdown; publication synchronizes complete records as described below.

Tests use independent private runtime/project directories, ephemeral ports, bounded readiness pipe/
HTTP events, and owned monitor process groups, Linux service process handles or joined server threads. Cleanup
runs during unwinding too.
No test consults or shuts down a real user service. The numerical engine has no HTTP or terminal
dependencies.

### Normalized rectangular arrays

`antenna.array.evaluate`, schema 1, model `3gpp-array`, revision
`tr38901-19.1.0-array-v1`, implements the [array contract](../science/array-contract.md).
Required inputs are `carrier_hz` and `gnb`/`ue` objects with `position_m: [x,y,z]`
in global metres. Each endpoint additionally accepts the existing optional complete
`orientation` and `element_parameters`, optional complete `panel` (rows, columns,
`horizontal_spacing_wavelengths`, `vertical_spacing_wavelengths`), and optional
`steering`. Omitted/null blocks resolve to documented defaults. Supported steering
objects are `{mode: "geometric"}`, `{mode: "local-boresight"}`, or
`{mode: "global-direction", zenith_deg: ..., azimuth_deg: ...}`. Extra fields fail
admission. Default gNodeB is 4x4 and geometric; default UE is 1x1 and local-boresight.
Neither electrical steering nor gNodeB ideal steering rotates the UE scalar pattern.
Only `polarization: "matched-single"` is supported, defaulted if absent/null.

The complete selected modes, dimensions, wavelength spacing ratios, positions,
orientations and scalar parameters are frozen with model revision and provenance.
Finite invalid numerical inputs fail execution with `invalid_array_input`, including
the field/value/range; no gain or phase is supplied. Shapes/models/unsupported
polarization fail admission with 422 `invalid_configuration`. Carrier, geometry,
far-field, spacing and dimension support bounds are documented in the array contract.
The job lifecycle uses the shared asynchronous queue/cancellation contract above.

Each endpoint result distinguishes `element` (local angles degrees, gain dBi),
`array_factor` (real/imaginary amplitude), and `array_power_gain` (linear power).
`wavelength_m`, `gnb_spacing_m` and `ue_spacing_m` expose physical units.
`direct_path_phases_rad` is the centered direct-path matrix [UE][gNodeB], row-major
within each panel, columns fastest. `coefficient` is complex antenna-only amplitude,
including the negative-distance center phase. It contains no path attenuation,
received-power, noise or SNR. Fixed total conducted power and unit-norm endpoint
weights yield coherent N power gain per endpoint. At cancellation zeros phase
argument is undefined; real/imaginary components remain usable without an invented
combined phase angle. The monitor labels dimensions, steering, array power, element
angles/gain, complex coefficient and direct-path phase matrix separately.

```toml
schema_version = 1
kind = "antenna.array.evaluate"
carrier_hz = 3.5e9
[model]
id = "3gpp-array"
[gnb]
position_m = [0, 0, 25]
[ue]
position_m = [100, 0, 1.5]
[ue.orientation]
bearing_deg = 180
downtilt_deg = 0
slant_deg = 0
```

Use the same `sls run --config array.toml` wait behavior, or `--detach` for the
admitted UUID. The monitor and external HTTP clients inspect the same result.
The numerical definitions here remain antenna-only; operational queue/cancellation is shared above.

## Implemented angular sweeps (ticket 06)

`antenna.array.sweep` uses the array model/revision above. Supply `origin_m`,
`distance_m`, `carrier_hz`, `grid`, `gnb` and `ue`. Endpoint antenna blocks
have the scalar array orientation/pattern/panel/steering fields, without positions:
the gNodeB center is the origin; each UE center is generated from the fixed radius
and global gNodeB-to-UE ray. Mechanical orientations and explicit steering angles
remain fixed. Geometric steering follows each point. The UE default stays
local-boresight, including for multi-element receivers.

Each grid axis requires `start_deg`, `end_deg`, `samples` and `end`
(`included`/`excluded`). The [complete numerical contract](../science/sweep-contract.md)
defines indexed binary64 construction, endpoint rules, unique seam/pole policy,
zenith/azimuth ranges, maximum 256 points and maximum 65536 phase entries.
Grid/sizing/shape invalidity returns 422 `invalid_configuration`; a physical point
failure completes the admitted job as failed with `invalid_sweep_input` and its
zero-based row index plus numerical cause. Progress counts each successfully evaluated point; success atomically publishes the whole table with N/N. Failed jobs have no result; `/result` returns
409 `result_not_available`. No partial result rows are exposed; the shared cancellation contract above applies.

The immutable configuration resolves the exact `grid.resolved_directions_deg`,
all fixed inputs and the `angular-count-grid-v1` convention. The existing array
provenance also carries `grid_convention`. Each ordered `observation.rows` entry
contains `index`, `global_direction` (degrees), `gnb_position_m`, `ue_position_m`,
`gnb`/`ue` scalar element and array observations, complex antenna `coefficient`
and `direct_path_phases_rad`. Wavelength and endpoint spacing in metres apply
to the entire table. Model versions are retained in the enclosing provenance.

Result retrieval always returns **all rows**; no result-row limit/cursor or silent
truncation. Job-list pagination remains independent. CLI wait prints this entire
JSON envelope and detach prints the admitted UUID. The monitor traverses job-list
pages and offers `n`/`p` + Enter for eight-row result pages, with explicit row/page
counts and stable first/last boundaries. It displays angles (deg), element gain
(dBi), array power (linear) and complex coefficient components. It does not plot,
edit parameters or submit work.

A runnable [three-point TOML example](../science/reference/sweep/tiny.toml)
is suitable for `sls run --config <path>` or `sls run --config <path> --detach`.

## Implemented UMa outdoor LOS attenuation (ticket 07)

`propagation.uma-los.evaluate`, schema 1, model `3gpp-uma-los`, revision
`tr38901-19.1.0-uma-los-v1`, evaluates one deterministic scalar path. Submit an
explicit `carrier` with numeric `value` and `unit` (`Hz` or `GHz`), and `geometry`
with `representation` (`horizontal` or `spatial`), `distance_m`, `bs_height_m`
and `ut_height_m`. There are no implicit physical inputs. The
[runnable TOML example](../science/reference/uma-los/tiny.toml) uses the agreed
3.5 GHz, 25/1.5 m heights and 35 m horizontal separation.

Supported horizontal distance is [10,5000] m, BS exactly 25 m, UT [1.5,13) m,
carrier strictly between 0.5 and 100 GHz. Spatial input must exceed the physical
height difference; the converted horizontal distance governs applicability.
See the [scientific contract](../science/uma-los-contract.md) for exact equations,
standard versus project restrictions, and binary64 conversion conventions.
The table's rounded c=300000000 m/s governs this model's breakpoint, independently
of the existing antenna model's exact-SI wavelength convention.

The immutable resolved configuration retains the original explicit unit and
geometry representation plus the pinned model revision. Provenance retains the
baseline clauses, rounded speed convention, deterministic 1 m effective environment
height and disabled shadow fading. Results expose `path_loss_db` (positive power
attenuation), `horizontal_distance_m`, `spatial_distance_m`, `breakpoint_m` and
`branch` (`pl1` includes breakpoint equality; `pl2` is strictly above).
No antenna gain is included in attenuation. No received power, noise or SNR exists
in this slice. No stochastic LOS selection, NLOS, penetration or multipath.

Unknown fields/units/model/revision/schema fail admission with HTTP 422
`invalid_configuration`. Physical invalidity completes the admitted job as failed
with `invalid_propagation_input`; out-of-domain combinations use
`unsupported_propagation_input`. Both retain the causal field/value/requirement
message and publish no result; result retrieval returns 409 `result_not_available`.

Existing `sls run --config <path>` waits and prints the complete result;
`--detach` prints its admitted UUID. The monitor labels propagation attenuation
in dB, both distances and breakpoint in metres, branch and disabled shadow fading,
separately from antenna gains. There is no distance-sweep submission yet.

## Static aggregate link budget

`link.uma-los.evaluate`, schema 1, model `uma-los-link-budget`, optional revision
`uma-los-budget-v1`, composes the accepted antenna and scalar UMa models. Input
uses the array workload's `carrier_hz`, `gnb`, `ue`, and optional `polarization`.
Panel centers are above a common flat z=0 ground; propagation derives heights and
horizontal distance from these same positions. The intersection of array and
UMa applicability bounds applies. Existing workloads/revisions remain available.

Optional `radio` fields resolve independently: `total_conducted_power_dbm=46`,
`channel_bandwidth_hz=20000000`, `subcarrier_spacing_hz=30000`,
`source_temperature_k=290`, `ue_noise_figure_db=7`. Omitted/null radio and fields
resolve these defaults. Complete endpoint and radio values are frozen in the
job snapshot; default UE steering is explicitly `local-boresight`. The
[scientific contract](../science/link-budget-contract.md) defines finite ranges,
noise reference, common signal/noise bandwidth and provenance. Try
[the reference TOML](../science/reference/link-budget/tiny.toml) with
`sls run --config <path>`; `--detach` returns only the admitted identifier.

`observation.gnb` and `.ue` report `element_gain_dbi`,
`array_power_gain_linear` and `total_gain_dbi`. `observation.propagation` reports
`path_loss_db`, both distances and breakpoint metres, and `pl1`/`pl2` branch.
The result also reports `received_signal_w`, `received_signal_dbm`, `noise_w`,
`noise_dbm`, `snr_db`, `signal_integration_bandwidth_hz`,
`noise_equivalent_bandwidth_hz`, and explicit bandwidth/noise convention IDs.
Transmit power is total conducted power before element and unit-norm array gain;
propagation attenuation is applied once. Signal and noise use the same rectangular
channel passband. SCS is metadata and does not invent NR occupied bandwidth or
PDSCH allocation. Noise is input-referred k*B*(Tsource+290*(10^(NF/10)-1)); the NF
reference remains 290 K when configurable source temperature changes. These are
aggregate signal power and noise-only SNR, not RSRP or SINR. The monitor labels
separate components and units. Provenance retains separate accepted model revisions,
antenna exact SI c, empirical UMa rounded c, exact k and receiver assumptions.

Unsupported schema/model/polarization and malformed wire inputs fail admission.
Physical failures complete admitted jobs as failed: `invalid_link_budget_input`
or `unsupported_link_budget_input` with original numerical message and nested
`cause.message` where the accepted component supplied a cause. Exact zero response
is `zero_array_response`; nonzero array power <=1e-22 is
`unresolved_array_response`; unrepresentable positive powers are
`unrepresentable_link_budget`. No floor, NaN, Infinity or partial budget is published.
This scientific workload retains its accepted admission/execution definitions; the shared queue/cancellation lifecycle above applies. The shared persistence and JSON/CSV export contracts apply; PHY remains deferred.

### LOS distance sweep

`link.uma-los.sweep`, schema 1, model `uma-los-link-budget`, revision
`uma-los-distance-v1` composes the accepted link budget independently at each
horizontal sample. The [distance contract](../science/distance-contract.md) and
[executed reference evidence](../science/reference/distance/README.md) pin all
geometry, scientific versions, adapters and tolerance budgets. No other workload
schema or model revision changes.

Required inputs: carrier Hz, `track` with `gnb_position_m`, `ue_height_m` and
`azimuth_deg`, `grid` with `start_m`, `end_m`, `samples`, and antenna-only `gnb`/`ue`
blocks using the angular sweep endpoint schema. Optional radio and polarization
follow the accepted budget schema/defaults. The inclusive count grid has 1–256
rows, equal singleton or increasing bounds, exact supplied endpoints and strict
ordering; phase entries across the sweep remain bounded to 65536. The reference
TOML uses 194 points, 35–1000 m at 5 m spacing, [0,0,25] m gNodeB and 1.5 m UE,
azimuth zero. UE local boresight/orientation stay fixed; gNodeB geometric steering
updates for each point's elevation. No hidden UE steering.

Resolved configuration retains the full antennas/radio/track and
`grid.resolved_distances_m`, convention `distance-count-inclusive-v1`. Resubmitting
that snapshot must reproduce exactly; altered resolved samples/conventions fail
admission. Invalid grids, unknown fields/model/schema and oversize work fail with
422 `invalid_configuration`. Invalid finite physical samples fail the admitted
job as `invalid_distance_point`, with zero-based `error.index`, original
`error.cause.message` and an indexed message. A defensive execution grid rejection
uses `invalid_distance_grid`. No rows/results are published on failure; progress
retains successfully completed points. Success atomically publishes the entire ordered table with N/N.
Nonfinite JSON/TOML cannot enter successful physics; nonfinite grid values fail
admission, with no fake gain/power floor.

Every row includes sample/index, actual centers/heights metres, global departure
and local endpoint look angles degrees, component/total gains dBi and linear
array powers, complete UMa loss/distances/breakpoint/branch, signal/noise watts and
dBm, SNR dB, common signal/noise bandwidths and conventions. Fixed antenna/radio
inputs and detailed model provenance in the envelope apply to every row.
The public HTTP result and CLI wait output contain the whole bounded table;
detach prints its job ID. The monitor shows eight complete rows per page with
n/p navigation, including the final page. Angular-sweep navigation is unchanged.
Queue/cancellation uses the shared lifecycle above. The shared persistence and JSON/CSV export contracts apply; PHY remains deferred.

### Timeline scenario admission (two-phase streaming)

`link.uma-los.timeline`, schema 1, model `uma-los-link-budget`, revision
`uma-los-timeline-v1`, admits one time-evolving UMa LOS scenario in two phases
so scenario size is not bounded by the ordinary request cap:

1. `POST /v1/projects/{project_id}/jobs` with the static configuration (an
   optional empty or absent `ticks` sequence) returns 202 with the job id. The
   static identity is `carrier_hz`, optional `polarization`, optional `radio`
   and per-node `panel`/`element_parameters`. Node keys must be exactly `gnb`
   and `ue`; each node is either static — declaring both `position_m` and
   `orientation` — or dynamic — declaring neither; any half-state fails
   admission. Static-node positions must be finite within [-10000,10000] m and
   orientation angles finite within [-180,180] deg. `polarization` defaults to
   `matched-single`; radio resolves the accepted budget defaults (46 dBm,
   20 MHz, 30 kHz metadata SCS, 290 K, 7 dB NF) and `subcarrier_spacing_hz`
   must be one of 15000, 30000, 60000, 120000, 240000. A non-empty inline
   `ticks` sequence is rejected: tick frames must be streamed. The job is
   recorded `queued` with zero total points and is not yet enqueued; unknown
   fields, nodes other than `gnb`/`ue`, unsupported
   schema/model/revision/polarization/subcarrier-spacing and nonfinite or
   out-of-range static values fail admission with 422 `invalid_configuration`.
2. `POST /v1/projects/{project_id}/jobs/{job_id}/ticks` with a streamed JSON
   Lines body (one tick frame per line, each holding exactly the dynamic nodes
   with positions in [-10000,10000] m and orientation angles in [-180,180] deg)
   and a required `X-Tick-Count: N` header (N ≥ 1) declaring the exact number
   of tick frames the stream carries. The body is read incrementally with no
   Content-Length cap, no total-time deadline and no tick-count limit; memory
   stays bounded to one line at a time, so a single tick line itself must fit
   in memory and no explicit line-length cap is enforced. Each validated frame
   is appended to a pending store; when the declared count is reached, the
   completed store is published under the job lock to the job-owned
   `.sls/jobs/<job_id>.ticks` store, the server records the admitted
   `tick_count` and only then enqueues the job to the worker, returning 202
   with the updated snapshot. A missing or invalid `X-Tick-Count` header
   returns 400 `invalid_tick_count`. An empty stream, a stream truncated at a
   line boundary (the line count then differs from the declared count), a
   malformed line or an invalid frame returns 422 `invalid_configuration`,
   discards the partial store and never enqueues the job — a client that
   aborts mid-stream cannot shorten a scenario silently. A failure to create,
   write or synchronize the job-owned store returns 500 `job_storage_error`.
   Unknown or wrong-project job IDs return 404 `job_not_found`; jobs that are
   not queued timeline scenarios awaiting ticks (including a racing
   cancellation or a second stream) return 409 `ticks_refused`.

Admission freezes the validated static scenario into an immutable,
deterministic snapshot: defaults filled in for element parameters and radio,
the model revision and polarization pinned, `nodes` preserved verbatim, so
re-resolution yields identical bytes and persisted replay matches; the snapshot
adds `tick_count` once the stream completes. The tick frames are job-owned
data in the project store and survive restart exactly like the job record; the
job-list store recognizes `.ticks` files and rejects other unknown files.
Provenance reuses the accepted link-budget provenance and adds
`time_convention: "slot-aligned-ticks-v1"`; tick time derives from the tick
index and the slot duration implied by `subcarrier_spacing_hz`, and no
timestamp is stored. The shared admission snapshot/provenance and persistence
contracts apply. Cancelling a queued scenario that still awaits ticks retains
the record without a result, like any queued cancellation.

### Atomic scenario launch (server-owned catalog)

`POST /v1/projects/{project_id}/scenarios/{scenario_id}/jobs` with an empty
JSON object launches one of the two bundled scenarios by id
(`GET /v1/scenarios` lists the ids and their committed tick counts). The
server resolves the configuration and provenance from the parsed committed
TOML, records the optional `scenario_id` and `scenario_label` fields on the
job, sets the known tick count under `configuration.tick_count` and
`progress.total_points`, and enqueues immediately: there is no awaiting-ticks
state and no per-job `.ticks` store is materialized. Evaluation reads the
parsed in-memory tick frames one at a time; the succeeded result is the same
`{"rows": N}` summary plus job-owned `.result` store, served by the existing
`/result` path, and its per-tick values equal the streamed path's. An unknown
scenario id returns 404 `scenario_not_found`; an unknown or unopened project
returns 404 `project_not_found`. The legacy two-phase configuration admission
plus `/ticks` streaming above remains available and unchanged. Scenario record
note: the schema-1 job record gains the optional top-level `scenario_id` and
`scenario_label` fields, present only on jobs launched through this route.

### Timeline execution and result

An admitted scenario runs on the shared worker: the timeline workload reads its
tick frames one at a time — from the job-owned tick store for a streamed
admission, or from the parsed in-memory frame set of a scenario launched
through the atomic launch route — and evaluates each tick with the accepted UMa
LOS link-budget model, resolving both endpoints' antenna/panel state from the
effective per-tick node state (static node values from `nodes`, dynamic node
values from the tick frame) and running the accepted
`ArrayLink` + `LinkBudget` + `BudgetRadio` composition. The streamed path
stays bounded to one tick frame and one result row at a time; a
scenario-launched job holds its parsed frame set in memory (parsed once,
shared, immutable) and consumes one frame and one result row at a time. Each evaluated row
is appended immediately to the job-owned `.result` store (buffered and
synchronized at the final checkpoint), never accumulated as an in-memory table;
gNodeB steering is automatic
geometric tracking toward the effective UE position; the UE stays
`local-boresight`. Progress is `completed_ticks/total_ticks`: the worker checks
cooperative cancellation before each tick and once after the final tick, so a
tick already in flight finishes before cooperation; a cancellation at any tick
boundary publishes no partial result (the partial `.result` store is discarded by
`finish`) and `/result` returns 409
`result_not_available` with `job_state: "cancelled"`. A tick whose geometry or
radio fails the accepted model fails the job with the link-budget error codes
and no result. Success atomically publishes the terminal record with the
`{"rows": N}` summary and N/N progress; the ordered table itself remains in the
job-owned `.result` store.

Each `observation.rows` entry is one tick: `tick` (zero-based), `t_s`
(tick index times the slot duration: 15/30/60/120/240 kHz SCS give
1/0.5/0.25/0.125/0.0625 ms), the effective `gnb_position_m`/`ue_position_m`
centres metres and `gnb_orientation`/`ue_orientation` angle triples degrees,
then the complete budget observation exactly as the distance sweep rows
(endpoint element/array/total gains, propagation loss/distances/breakpoint/branch,
received signal/noise in W and dBm, SNR dB, common bandwidths and conventions).
The public HTTP result and CLI wait output contain the whole table; detach
prints the admitted job ID. JSON/CSV export uses the flattened column table
(`tick`, `t_s`, per-axis positions, per-angle orientations, then the budget
columns). The monitor renders eight rows per page with `n`/`p` navigation and
explicit row/page counts. Queue/cancellation uses the shared lifecycle above;
scenario input streaming (ticket 15) and incremental result streaming (ticket 16)
are both implemented: `/result` and both export formats read the `.result` store
one row at a time and send the response with chunked transfer framing, so the
server never buffers the table; clients observe the identical JSON shapes and
row order.

```json
{
  "schema_version": 1,
  "kind": "link.uma-los.timeline",
  "carrier_hz": 3500000000,
  "model": { "id": "uma-los-link-budget", "revision": "uma-los-timeline-v1" },
  "nodes": {
    "gnb": {
      "position_m": [0, 0, 25],
      "orientation": { "bearing_deg": 0, "downtilt_deg": 0, "slant_deg": 0 },
      "panel": {
        "rows": 4,
        "columns": 4,
        "horizontal_spacing_wavelengths": 0.5,
        "vertical_spacing_wavelengths": 0.5
      }
    },
    "ue": {
      "panel": {
        "rows": 1,
        "columns": 1,
        "horizontal_spacing_wavelengths": 0.5,
        "vertical_spacing_wavelengths": 0.5
      }
    }
  }
}
```

The tick frames are streamed afterwards, one JSON object per line, for example:

```text
{"ue":{"position_m":[100,0,1.5],"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}
{"ue":{"position_m":[100.005,0,1.5],"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}
```
