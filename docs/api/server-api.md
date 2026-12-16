# Aestra local server API v1

Status: current build. The server-owned timeline scenario is the only public job
admission: a client launches one of the four bundled scenarios by id through the
scenario route, follows the job to a terminal state, and reads the result as the
job-owned CSV file in the project's job store. Results are never served over
HTTP. The Scenario CLI (`aestra`) is the first-party client of this HTTP API. The retired configuration
submission (`POST /v1/projects/{project_id}/jobs`), tick upload
(`POST /v1/projects/{project_id}/jobs/{job_id}/ticks`) and result/export routes
(`GET .../result`, `GET .../manifest`, `GET .../export`) answer 404
`route_not_found`. The [OpenAPI contract](openapi.yaml) and identical
[runtime JSON artifact](implemented-openapi.json) describe this build; the
[future proposal](future-server-api.md) remains a separate, unadopted design.

## Implemented operations

| Method | Path                                                     | Behavior                                                                           |
| ------ | -------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| GET    | `/v1/health`                                             | 200 `{status: "ready", server_id: UUID}`                                           |
| GET    | `/v1/server`                                             | Boot UUID, build version, API major 1, ready state, capability flags               |
| GET    | `/v1/openapi.json`                                       | This build's OpenAPI 3.1 document as JSON                                          |
| GET    | `/v1/scenarios`                                          | Metadata-only catalog of the four bundled timeline scenarios                       |
| GET    | `/v1/fs`                                                 | Read-only directory listing for the project picker; defaults to the user's home    |
| POST   | `/v1/projects`                                           | `{root: "/absolute/existing/directory"}`; 201 on first registration, 200 on reopen |
| GET    | `/v1/projects/{project_id}`                              | Project UUID, canonical root, UTC RFC 3339 created_at                              |
| GET    | `/v1/projects/{project_id}/jobs`                         | 200 admission-ordered job page with optional continuation cursor                   |
| GET    | `/v1/projects/{project_id}/jobs/{job_id}`                | 200 persisted job snapshot, or 404/500 per the storage contract                    |
| POST   | `/v1/projects/{project_id}/scenarios/{scenario_id}/jobs` | Atomic scenario launch: 202, or 404 for an unknown scenario/project                |
| POST   | `/v1/projects/{project_id}/jobs/{job_id}/cancel`         | Cooperative cancellation; 200/202 with the actual job snapshot                     |
| POST   | `/v1/server/shutdown`                                    | Requires `{}`; 202 `{server_id: UUID, state: "draining"}`, then listener closes    |

Any other `/v1/*` method/path combination — including the retired submission,
upload, result, manifest and export shapes — returns 404 `route_not_found`;
retired POST shapes are rejected before body parsing, content-type checks and
record lookup. Non-API paths return the structured 404 route problem; no browser application is served.

Projects are selected independently of server working directory. Canonical aliases share an ID;
distinct roots have separate project-local `.aestra/project.json` UUIDs. Metadata carries
`record_version: 1`, root and original creation time. Same-root identity survives client/service
restart. Moving/copying an initialized store to a different canonical root fails with 422
`invalid_project_root`; no migration/import policy is implied. Opening does not read/edit TOML.

### Directory listing

`GET /v1/fs?path=<absolute dir>` lists one directory so API clients can browse this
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

### Server identity and capabilities

`GET /v1/server` advertises `job_submission`, `cancellation` and `durable_jobs`
as true. The only supported workload is `link.uma-los.timeline`, schema 3, model
`uma-los-link-budget`, revision `uma-los-timeline-v4`, launched by scenario id:
each committed tick is evaluated bidirectionally for every rostered UE — a
downlink exchange (gNodeB 46 dBm / 7 dB NF, PDSCH) and an uplink exchange (UE
23 dBm / 5 dB NF, PUSCH) — with cooperative per-tick progress and cancellation.
Downlink-only schema-2 documents are rejected with no backward-compatibility
shim. The ingredient models (element, array, UMa LOS, budget, distance
revisions) remain implemented inside the numerical engine and stay listed under
`model_revisions` as scientific provenance; they are not publicly admissible.

### Scenario catalog

`GET /v1/scenarios` returns metadata for each bundled scenario, in catalog
order: `id` (`move-away`, `perpendicular-crossing`, `two-ue`), human-readable
`label`, `description`, `tags`, the committed
`tick_count`, the roster-derived `ue_count` (1, 1 and 2) and a server-derived
`preview` of the scenario geometry: the fixed node roster (one `gnb`, then the
UEs in catalog order), the plan-view `bounds` rectangle spanning the sampled
positions, and at most 120 uniformly downsampled `frames` with every roster
node's `[x, y, z]` position per frame. No configuration
or tick content is ever returned. The server owns the scenario TOML: it parses
the committed definitions once at startup and fails startup loudly if any
committed document is malformed, before readiness; the startup error names the
offending scenario and retains the original parse cause, including the TOML
source line and column for syntax errors. Malformed frame poses carry their
tick, node and offending component (for example a coordinate index or angle
name) with the observed value and accepted bounds; nonfinite TOML floats are
validated in their raw form and never lose their value through a JSON
conversion, and a nonfinite authored static radio, panel or element value is
rejected naming its node and field rather than silently defaulted. Frame and
topology validation precedes the shared-selector checks, so a simultaneous
frame and selector defect reports the frame defect first. The carrier
selector is validated against the strict open interval `(0.5e9, 100e9)` Hz
shared with the core propagation contract, so both endpoints are rejected.

### Atomic scenario launch

`POST /v1/projects/{project_id}/scenarios/{scenario_id}/jobs` with an empty JSON
object (`{}`) is the only job admission. The server resolves the configuration
and provenance from the parsed catalog definition, records the optional
`scenario_id` and `scenario_label` fields on the job, and sets the known tick
count and the roster-derived UE count under `configuration.tick_count`,
`configuration.ue_count` and `progress.total_points` (ticks), enqueuing the job
immediately: there is no awaiting-upload state and no per-job tick store.
Both count fields are server-owned: a client-authored value is rejected at
resolution, and persisted counts are re-checked against the immutable roster on
every read.
The response is 202 with the queued job snapshot (UUID, admission_sequence,
progress 0/N). A nonempty request body returns 400 `invalid_action`; an unknown
scenario id returns 404 `scenario_not_found`; an unknown or unopened project
returns 404 `project_not_found`.

### Job list, detail and cancellation

`GET /v1/projects/{project_id}/jobs` lists the project's jobs in admission
order. It accepts `limit` 1–1000 (default 100), repeated valid `state` filters
and a previous page's `next_cursor`; it returns `{items, next_cursor}` with
`next_cursor` null on the final page. An unknown cursor value returns 400
`invalid_cursor`; malformed parameters (bad `limit`, bad `state` filter, or a
malformed cursor) return 400 `invalid_query`. Historical jobs never re-enter
the worker queue.

`GET /v1/projects/{project_id}/jobs/{job_id}` retrieves one persisted job
snapshot: state, progress, lifecycle timestamps, the immutable resolved
configuration and provenance, the terminal result summary or error, and, on
scenario-launched jobs, `scenario_id`/`scenario_label`. Missing or
wrong-project job IDs return 404; malformed, incompatible or incomplete
persisted data returns 500 `invalid_run_record` with the preserved cause.

`POST /v1/projects/{project_id}/jobs/{job_id}/cancel` requires `{}` and returns
the actual job snapshot. Queued cancellation returns 200 with state cancelled;
running cancellation returns 202 with state running and
`cancellation_requested: true`. Repeated requests are safe. Terminal
cancellation returns 200 without changing the terminal job or timestamps.
Unknown/wrong-project jobs return 404; nonempty actions return 400
`invalid_action`.

### Queue, cancellation and owned execution

The service assigns a strictly increasing boot-local `admission_sequence` before
publication. One owned worker consumes an unbounded global FIFO channel across
all projects; there are no timestamp ties or per-project workers. Admission
returns a queued snapshot without waiting for evaluation. Reads and project
registration remain available during numerical execution. Allocation/storage/
channel exhaustion is an error, never silently dropped work.

States are queued, running, succeeded, failed and cancelled. Each snapshot
includes `cancellation_requested`, `completed_points` and `total_points` (the
launched scenario's committed tick count). Queued jobs have no `started_at`;
running jobs gain `started_at`; terminal jobs gain `finished_at`. Progress uses
an owned atomic eight-byte sidecar during execution, avoiding rewrites of frozen
inputs. Per-job owned OS file locks serialize start, progress, cancellation and
terminal commit. A cancellation recorded before terminal commit wins over
success or failure; a committed terminal outcome never changes. Client
disconnection never requests cancellation.

Timeline evaluation checks cooperative cancellation immediately before each
UE evaluation and once after the final tick; a UE evaluation already permitted
may finish, and progress counts fully evaluated ticks, never observations, so
repeated checkpoints within one tick legitimately carry the same completed
count. A refusal prevents the next UE observation: a cancellation between UEs
never waits for the rest of the tick, and a partial tick never advances
completed-tick progress. A cancellation at any checkpoint publishes no partial
result (the partial CSV is discarded) and the terminal record carries no
result. Before the result session opens, the worker
preflights every immutable configuration: the shared radio, the gNB panel and
element parameters, then each UE's panel and element parameters in
lexicographic UE order, each panel before its element parameters. A
configuration violation fails the whole job before any row is emitted, with a
configuration location that names the scenario and the offending scope and
never invents a tick or UE. A tick whose geometry or radio fails the accepted
model fails the job with the link-budget error codes
(`invalid_link_budget_input`, `unsupported_link_budget_input`,
`zero_array_response`, `unresolved_array_response`,
`unrepresentable_link_budget`) and no result; the persisted error carries a
`context` object (`scenario_id`, and for link failures `tick`, `t_s`, `ue_id`,
plus `parameter` as a JSON-pointer path, string `observed` and string
`expected`, and `node_id` when one endpoint is responsible) and a `cause`
object rendering the original typed scientific cause. Persisted contexts are
combination-validated: a link context always carries its tick, time and UE
identity together with a finite nonnegative time, and a configuration context
never invents a tick or UE. Array null and unresolved responses identify the
real endpoint node (`gnb` or the evaluated UE identity) through the
`/links/<ue>/<direction>/array_power` derived parameter (with `direction` in the link context and error message) and
the accepted 1e-22 resolution bound. First failure is
deterministic: chronological ticks, lexicographic UE identities, and the
documented preflight order. A runtime or collaborator fault
completes the admitted job as failed with `worker_evaluation_failed`; a caught
evaluator panic becomes failed with `worker_panicked`. Terminal publication
commits the terminal record first; discarding a failed or cancelled run's
partial CSV afterwards is mandatory, and a cleanup fault propagates through the
operational-failure reporting path without reverting the committed terminal
state and without inventing a successful result. Only success atomically
publishes the terminal record: the `{"rows": N}` summary counts directional link
observations (twice the admitted tick count times the frozen UE count), while
progress reports completed ticks and reaches its own total/total independently.

### Timeline execution

An admitted scenario runs on the shared worker. The timeline workload reads the
parsed catalog tick frames one at a time (held in memory, parsed once, shared
and immutable) and evaluates both link directions for every rostered UE with the
accepted UMa LOS link-budget model, resolving both endpoints' antenna/panel
state from the scenario nodes and both endpoints' poses from the tick frame —
every frame carries the complete position and orientation of every declared
node, stationary nodes included. For each `(tick, UE)` pair it runs a downlink
`LinkBudget` (gNodeB 46 dBm conducted power, UE 7 dB noise figure; gNodeB emits
PDSCH, the UE receives on its own per-node draw stream) and an uplink
`LinkBudget` (UE 23 dBm conducted power, gNodeB 5 dB noise figure; the UE emits
its own PUSCH load, the gNodeB receives on that UE link's dedicated draw stream). Every observation freshly
positions and steers the 4x4 gNodeB panel geometrically toward the selected UE
while the 1x1 UE stays `local-boresight`; no steering state or power division is
shared. Each evaluated directional row is appended immediately to the job-owned
CSV result (buffered and synchronized at the final checkpoint), never
accumulated as an in-memory table.

Each row is one `(tick, UE, direction)` observation: `tick` (zero-based), `t_s`
(tick index times the slot duration: 15/30/60/120/240 kHz SCS give
1/0.5/0.25/0.125/0.0625 ms), the observation's `ue_id` identity, the `direction`
dimension (`downlink` then `uplink`), the effective `gnb_position_m`/`ue_position_m`
centres metres and `gnb_orientation`/`ue_orientation` angle triples degrees, then
the complete directional budget observation (endpoint element/array/total gains,
propagation loss/distances/breakpoint/branch, received signal/noise in W and dBm,
SNR dB, common bandwidths and conventions) and that direction's `phy_*` verdict
fields. On the reciprocal LOS geometry, the 23 dBm uplink power (`-23 dB`) offset
by the quieter 5 dB versus 7 dB receiver (`+2.00 dB`) places the uplink SNR
exactly 21.00 dB below the downlink SNR. Tick time derives from the tick index
and the slot duration implied by `radio.subcarrier_spacing_hz`; no timestamp is
stored. Provenance reuses the accepted link-budget provenance and adds
`time_convention: "slot-aligned-ticks-v1"`, the explicit interpretation
`link_interpretation: "independent-full-power-links-v1"`, and the pinned
`uplink_radio` block (`open-loop-full-power-uplink-v1`, recording the resolved
UE conducted power and gNodeB noise figure; defaults 23 dBm UE power class 3,
5 dB gNodeB NF). Rows are ordered by increasing tick, then lexicographic UE
identity, then `downlink` before `uplink`, independent of node declaration order.

### The job-owned CSV result

A succeeded job's result is exactly one file, `.aestra/jobs/<job_id>.csv` in the
opened project's store, written incrementally one row per (tick, ue_id, direction) observation and read back by
out-of-band consumers (including the milestone E2E and the offline plotting
scripts). It is never served over HTTP. The file is self-describing:

1. two `# key: <compact JSON>` metadata records — `provenance` then
   `configuration` — carrying the immutable resolved snapshot;
2. one RFC 4180 header record of unit-bearing `key [unit]` column names
   (`propagation_branch` has no unit), CRLF-terminated;
3. one CRLF-terminated record per observation, in canonical (tick, then
   lexicographic UE identity, then downlink/uplink) order, numbers rendered with round-trip binary64
   precision and text cells quoted per RFC 4180, including UE identities that
   contain commas, quotes or embedded line endings.

The same column table flattens positions to `_x`/`_y`/`_z` and orientation
angles to `_bearing_deg`/`_downtilt_deg`/`_slant_deg` per endpoint. The reader
contract mirrors the writer: a missing metadata record, a missing header, an
unterminated quote or a row wider than its header is invalid; record framing is
quote-aware, so a quoted line ending never splits a record.

Failed, cancelled or unfinished jobs publish no CSV. A succeeded record whose
CSV is missing, whose row count differs from the checked tick-times-UE-times-2
summary, whose header is not the current layout, or whose rows do not reproduce
the complete ordered (tick, ue_id, direction) identity sequence is rejected as an invalid run
record, so a terminal record can never silently point at an absent or
incomplete table.

### Persisted run schema and recovery

`.aestra/jobs/<job UUID>` stores one schema-1 complete JSON record: original
job/project/submitting-boot IDs, admission sequence, lifecycle metadata, the
complete resolved configuration and model/spec/reference provenance. A timeline
job persists only the checked observation-count summary `{"rows": N}` as its
result, where N is twice the admitted tick count times the frozen UE count, because
its rows are appended per (tick, ue_id, direction) observation to the job-owned
`.aestra/jobs/<job UUID>.csv` during execution; `finish` stores the summary in the
record and the full table lives only in the CSV. Scenario-launched records additionally carry the optional
top-level `scenario_id` and `scenario_label` fields.

The job store recognizes the record, the `.csv` result and the transient
`.pending`, `.lock` and `.progress` sidecars; legacy `.ticks` and `.result`
artifacts from development records are tolerated when reopening a project and
are never read as new work. Unknown files are neither migrated nor deleted.
Record compatibility note: the timeline configuration contract and the
timeline result both changed inside the unreleased schema-1 record during
development (tick frames moved out of `configuration.ticks` into job-owned
storage with a server-recorded `configuration.tick_count`; the embedded `rows`
array became the `{"rows": N}` summary plus the job-owned CSV); development
records from before those changes are not re-readable and no migration is
implied. Historical reads never read TOML, evaluate science, or fill omitted
current defaults. Known compatible historical engine versions remain readable,
including ingredient records from before scenario-only admission: list and
detail still serve them as immutable snapshots. This validates structure and
provenance, not cryptographic integrity or revalidation of scientific numbers.

The service retains an exclusive OS lock on every opened project store until
after its worker joins; clients of that boot share the lease. A competing live
boot cannot initialize/recover/admit to the same store. Registration and
admission remain serialized by the service. Reopening a project lazily recovers
it before publishing its boot registration: prior-boot queued/running records
become `failed` with `error.code: server_interrupted`, `recovered_at` and
`finished_at`. Original progress, cancellation_requested, IDs/sequence, inputs
and provenance remain unchanged. No result or automatic resumption is supplied.
Committed succeeded/failed/cancelled records are immutable. Repeated recovery
does not rewrite terminal records. Historical jobs never enter the FIFO.

File publication creates a unique owned pending file in the destination
directory, writes/flushes and syncs it, renames it over the record, then syncs
the parent directory. Pending files are ignored, retained after uncatchable
interruption, and never read as jobs. Normal process-crash atomicity assumes
local filesystem atomic same-directory rename, working OS locks and
readable/writable sync support. No physical power-loss, media-corruption or
arbitrary filesystem guarantee is claimed. Progress sidecars contain only
counts; unsuccessful jobs never expose partial tables.

Malformed stored reads return 500 `invalid_run_record` with a structured cause;
missing or wrong-project job IDs remain 404. Damaged project metadata/records or
recovery/lease failures return 422 `invalid_project_root` with a preserved
`causes` chain. Opened projects with unreadable job state can make shutdown
fail with 500 `job_storage_error`; it never fabricates an idle/successful
outcome.

The service owns and joins its worker before releasing boot storage on every
exit path. An injected evaluator must honor the tick-boundary contract; there
is no resumability, idempotency-key replay or automatic retry.

### Request and response envelope

Mutations require `application/json` (optional media-type parameters allowed)
and a Content-Length of at most 65536 bytes; there are no streamed or chunked
request bodies. Unknown project-request fields and nonempty shutdown actions
return 400. Malformed JSON returns 400 `invalid_json`; unavailable, relative or
non-directory project roots return 422 `invalid_project_root`; missing JSON
media type returns 415 `json_required`; oversized or unbounded request bodies
return 413 `request_too_large`. Buffered JSON responses advertise their exact
Content-Length, including the API document. Errors use
`application/problem+json`, with `type`, `title`, `status`, `detail`, stable
`code`, and UUID `request_id`. All application responses include the matching
`X-Request-Id` and `Cache-Control: no-store`. CORS is not enabled. Host must be
`127.0.0.1:<port>` or `localhost:<port>`; other hosts receive 400
`invalid_host`. This is a loopback-only, single-user protocol without
authentication.

## Local discovery and process ownership

Online CLI commands select the shared per-user server at `$HOME/.local/state/aestra`,
discovering or starting it automatically. Bare invocation shows help without resource acquisition.
`AESTRA_RUNTIME_DIR` selects an absolute alternate location for isolated sessions
and tests. The runtime directory must be private (mode 0700); files inherit its
protection. A symlink or a directory accessible to other users is rejected.

`startup.lock` serializes discover-or-start operations; acquisition is bounded
to thirty seconds. `service.lock` is held by the service for its entire lifetime
and prevents a stale/unresponsive registration from creating a competing
server. Locks are OS file locks, automatically released on process exit, not
PID files.

`server.json` contains `api_major: 1`, a boot UUID, an optional informational
OS PID and a nonzero port. A new listener binds `127.0.0.1:<port>`; the port
is selected by the `AESTRA_PORT` environment variable, then the `server.toml`
file in the runtime directory, then the default `8935`; `port = 0` keeps
ephemeral binding. A bind conflict fails startup with an error naming the port
and where to change it; there is no silent fallback. The record is published by
atomic rename. Before reusing a record clients check `/v1/health` for both
readiness and the recorded boot identity. HTTP client calls are bounded to
thirty seconds, ignore proxy environment settings, and do not follow redirects. The
classification is:

| Observation                                                                      | Discover-or-start behavior                                           |
| -------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Record absent (`NotFound`)                                                       | Start under the startup lock                                         |
| Valid record, TCP connection refused                                             | Treat as stale; start under the startup lock                         |
| Valid ready health with a different boot UUID                                    | Treat as a mismatched record; start under the startup lock           |
| Matching UUID and valid ready health                                             | Reuse the exact verified record                                      |
| Malformed/incompatible record, record I/O error, HTTP protocol/JSON/schema error | Fail with the preserved cause; do not replace or overwrite discovery |
| Probe timeout, reset/other transport error, non-200 health, non-ready state      | Fail; do not infer staleness or attempt replacement                  |

A thirty-second deadline is an uncertain/unresponsive probe, not proof that a
service is absent. The lifetime lock independently prevents competing services
even after a refused/mismatched record. Damaged discovery requires explicit
operator repair; clients never silently destroy its evidence. Shutdown uses
discover-only behavior: absent/stale discovery fails nonzero and never creates
a server.

The child runs in a separate process group so terminal interrupts to the client
do not stop it. The child reports readiness over a pipe only after acquiring
the lifetime lock, binding and publishing discovery. The parent waits at most
thirty seconds, checks the published identity through HTTP and kills/reaps its
child on startup failure. Service diagnostics are retained in `server.log`.
A normal explicit shutdown removes
discovery; after a crash the next startup validates and replaces stale
discovery. Startup reclaims recognized files in old `projects-<UUID>` indexes
and regular `server.pending` files in its private runtime namespace; symlink
roots and names outside that reserved namespace are left alone. Project `.aestra/`
stores are never recursively reclaimed.

The pinned `tiny_http` 0.12.0 response implementation already treats broken
pipe, aborted, refused and reset writes as peer closure; other response,
serialization, listener and shutdown errors still propagate. The receive loop
uses fallible `recv`, rather than an iterator that hides listener failures.
Request-body reads remain serial and do not have a server-side deadline;
first-party probe deadlines do not imply forced takeover of a slow service.

Full Job reads (`GET /v1/projects/{project_id}/jobs/{job_id}`) may validate an entire completed
CSV Result. The first-party CLI uses the bounded data-read transport for these requests, and every
route shares a thirty-second deadline because the loopback server is single-threaded and can be
briefly busy. No server-side
latency guarantee or scientific validation is removed by this distinction.

## Shutdown

Closing the CLI leaves the service alive. `aestra
server shutdown` discovers an existing server without starting one, then calls
the public shutdown route. A missing/stale service returns a nonzero failure.
If any job is queued/running, shutdown returns 409 `server_busy` and leaves
normal operation unchanged; a running cancellation request remains busy until
terminal. Otherwise idle shutdown enters draining atomically with admission,
returns 202, closes the listener, joins its worker and releases boot storage.
Project stores survive shutdown; no automatic computation resumption happens on
restart.

## User surface

The CLI (`aestra`) controls the simulator over the shared
loopback HTTP API. External clients use the same Project, Catalog, and Job routes.
`aestra project init` initializes the local `.aestra/` store offline, while
`scenario ls`, `run`, `ps`, `inspect`, `wait`, `stop`, `server status`, and
`server shutdown` drive the shared loopback server; `aestra plot` reads the
job-owned CSV from the Project filesystem offline without contacting the server.
The legacy TOML-submission `aestra run`/`sls export` commands, the interactive
monitor, and the corresponding HTTP routes are retired. External HTTP clients
can drive the same public routes as the CLI.

Tests use independent private runtime/project directories, ephemeral ports,
bounded readiness pipe/HTTP events, and owned process groups or joined server
threads; cleanup runs during unwinding too. No test consults or shuts down a
real user service. The numerical engine has no HTTP or terminal dependencies.
