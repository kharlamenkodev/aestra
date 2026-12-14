# Proposed Aestra server API v1

Status: historical design proposal, kept for reference only. The server _is_
implemented, but along the different lines recorded in
[server-api.md](server-api.md) and the served
[OpenAPI contract](implemented-openapi.json): server-owned scenarios launched by
id and a server-side job-owned CSV result. The current CLI-only architecture is
recorded in [ADR-0007](../adr/0007-cli-only-simulator.md). The
endpoints described below — configuration submission, `/result`, `/manifest`,
`/export`, CLI/TUI clients — were not adopted in this form; do not treat this
page as a description of the running server. The HTTP/JSON contract of the
original proposal is described by [future-openapi.yaml](future-openapi.yaml);
the operational rules below complete that interface.

This design retains the agreed one-user, loopback-only, shared-background-server architecture.
CLI, TUI, and external clients use the same endpoints. The core numerical module knows nothing
about HTTP, terminal rendering, project directories, or job persistence.

Cancellation precedence, partial-result visibility, restart recovery, and shutdown behavior below
are new proposed decisions for review, not claims that the original interview settled them.

## Resources and endpoints

All paths are under `/v1`. IDs are opaque UUIDs. JSON uses snake_case keys, UTC RFC 3339 timestamps,
finite numbers, and explicit units. Request objects reject unknown fields; clients tolerate unknown
response fields. Unknown workload/schema-version variants in stored responses are retained as opaque read-only
configuration snapshots so clients can still display job status and generic result tables. That
fallback is never accepted as a submission schema. No authentication, remote access, streaming events, or arbitrary file-download
interface is introduced in this initial version.

| Method | Path                                               | Purpose                                                                        |
| ------ | -------------------------------------------------- | ------------------------------------------------------------------------------ |
| GET    | `/v1/health`                                       | Readiness check; 200 when ready, otherwise 503                                 |
| GET    | `/v1/server`                                       | Boot identity, build version, supported workloads/models, feature availability |
| GET    | `/v1/openapi.json`                                 | Contract for the running build                                                 |
| POST   | `/v1/projects`                                     | Register/reopen an existing absolute project directory                         |
| GET    | `/v1/projects/{project_id}`                        | Read canonical project metadata                                                |
| POST   | `/v1/projects/{project_id}/jobs`                   | Validate/freeze inputs and submit an asynchronous job                          |
| GET    | `/v1/projects/{project_id}/jobs`                   | List project jobs, optionally filtered by state                                |
| GET    | `/v1/projects/{project_id}/jobs/{job_id}`          | Read state, progress, frozen inputs, provenance, or failure                    |
| POST   | `/v1/projects/{project_id}/jobs/{job_id}/cancel`   | Request cancellation                                                           |
| GET    | `/v1/projects/{project_id}/jobs/{job_id}/manifest` | Read completed-run interpretation and provenance                               |
| GET    | `/v1/projects/{project_id}/jobs/{job_id}/result`   | Read an immutable result-table page                                            |
| GET    | `/v1/projects/{project_id}/jobs/{job_id}/export`   | Download all completed results as JSON or CSV                                  |
| POST   | `/v1/server/shutdown`                              | Shut down an idle shared server                                                |

The listener port comes from local discovery, not a hard-coded client default. The OpenAPI server
port is illustrative. Server startup/discovery ownership is a local process protocol; it is not an
HTTP endpoint that can be called before the server exists.

## Server and project identity

The server advertises a new `server_id` for every process boot. Clients use it to distinguish a
restarted service from a lost TCP connection. `server_version` identifies the executable; `api_major`
identifies the HTTP compatibility contract. Workload capabilities advertise kind and supported
configuration-schema versions; approved model revisions identify their compatible workloads.

The client opens a project with an absolute existing directory, for example:

```json
{
  "root": "/home/alice/projects/radio-study"
}
```

The server canonicalizes the path. The same canonical root returns the same project ID: 201 for a
new registration, 200 when reopening. Identity persists across server restarts once durable project
storage is implemented. Aliases through symlinks do not create duplicate projects. Folder moves and
project import/clone semantics are outside this version's identity guarantee.

Project registration does not edit the user's TOML configuration. Project metadata/run records may
be created in the agreed project-local store. Unavailable directories, malformed metadata, and
non-writable storage receive structured errors rather than silently switching projects.

The CLI reads TOML and submits its JSON representation. The job endpoint does not accept a path to
a configuration file that the server might reread later. Defaults and model choices are resolved by
the server before admission, then retained as the immutable job snapshot.

## Scientific configuration

The transport envelope is independent of each numerical workload. The initial typed payloads are
`antenna.element.evaluate` and `antenna.element.sweep`; the latter accepts an ordered list of local
angle pairs. Array, LOS/link-budget, and PDSCH payload schemas are added by their implementation and
scientific-reference tickets. An undefined payload is rejected, not accepted as an opaque bag of
parameters. The API does not silently settle the deferred PHY assumptions.

Example request shape, using a model revision that must actually be advertised by the server:

```json
{
  "configuration": {
    "schema_version": 1,
    "kind": "antenna.element.evaluate",
    "model": {
      "id": "3gpp.element",
      "revision": "approved-revision-from-server-metadata"
    },
    "direction": {
      "azimuth_deg": 0,
      "zenith_deg": 90
    }
  }
}
```

These example model identifiers are illustrative, not a claim that a scientific preset has already
been registered or calibrated. The server advertises approved revisions and their exact document
references. No numerical antenna defaults are invented here.

The local coordinate proposal uses a right-handed frame: zenith is measured from +Z; azimuth is
measured from +X toward +Y, in [-180, 180) degrees. Zenith is in [0, 180] degrees. The orientation
implementation must map this explicitly to its selected reference conventions.

If `model.revision` is omitted, resolve the registered approved default. If the full optional
`element_parameters` block is omitted, resolve the preset's parameters. A supplied block must be
complete. Every returned resolved configuration includes the revision and complete parameters;
scientific model validation may impose stricter bounds than the generic wire schema. The model
registry pins the Release 19 baseline and any explicitly adopted Release 20 verification material.

Before queueing, check schema, supported workload/revision, physical ranges, finite values, and the
known sweep directions. A bad request creates no job. An execution-time numerical failure after
admission becomes a failed job with a stable error code. Required scientific results never become
NaN, Infinity, missing cells, or fabricated successful values.

The configuration hash is SHA-256 of the fully resolved configuration encoded using
[RFC 8785 JSON canonicalization](https://www.rfc-editor.org/rfc/rfc8785.html). It identifies inputs;
it is not a claim of bit-identical floating-point output across platforms. The result manifest also
records engine/model revisions and reference/dataset provenance.

## Submission and retry semantics

A new job returns 202, its job representation, and a relative `Location` pointing to that job.
Admission does not wait for numerical execution. The job is immediately queryable. One worker runs
at a time; accepted work queues FIFO by server admission order, not by client-supplied timestamps.
Status requests remain responsive during numerical work.

Clients should send an `Idempotency-Key` for each intended run. This is a project-defined retry
contract, not a claim that POST itself is idempotent:

- Scope keys to the project. Retain their association for the lifetime of the job record.
- The same key and semantically identical submitted configuration return 200 and the original job
  ID/current snapshot, even if model defaults changed after its first admission.
- The same key with a different submitted configuration returns 409 `idempotency_conflict`.
- Concurrent requests with the same key create at most one job.
- A new deliberate run uses a new key. Without a key, repeating POST can create another job.

Compare canonical submitted configurations before re-resolving defaults on a replay. Store the
accepted snapshot and key association together. Do not confuse a digest of the resolved configuration
with the replay comparison of the original submitted configuration.

The server advertises `job_submission`, `cancellation`, `durable_jobs`, and `exports` features as they
are implemented. A skeleton can advertise no workloads. Unimplemented operations return 501
`feature_not_available`; an unsupported numerical workload returns 422 `unsupported_workload`.
While `durable_jobs` is false, accepted jobs are queryable in that boot but do not carry a restart
persistence promise. First-party clients must display that limitation when relevant. Once true,
accepted records/results and key associations are durable under the restart contract below.

## Job state, cancellation, and recovery

The state graph is deliberately small:

```mermaid
stateDiagram-v2
    [*] --> queued
    queued --> running
    queued --> cancelled
    queued --> failed: interrupted before execution
    running --> succeeded
    running --> failed
    running --> cancelled
```

Progress contains `completed_points` and `total_points`, with completed <= total. It describes
finished evaluation points, not a promise about time remaining. A cancelling running job retains
state `running` and sets `cancellation_requested` until the worker reaches a cancellation checkpoint.
Terminal states never change. Started/finished timestamps are present when applicable; failed jobs
include a stable error code and useful message.

Proposed cancellation contract:

- Queued work cancels atomically without executing: return 200 and the cancelled job.
- Running work records a cancellation request: return 202 and the current snapshot; poll for the
  terminal outcome. Cooperate at documented bounded checkpoints, at least between sweep points.
- If cancellation was recorded before terminal completion is committed, cancellation wins. Commit
  the flag/terminal transition through one concurrency contract so timing cannot report two outcomes.
- If completion was already committed, return 200 with that unchanged terminal job. A late cancel
  must not turn a successful result into a cancelled one.
- Repeated cancellation is safe. Client disconnects do not cancel jobs.

Proposed result policy: expose complete result tables only for succeeded jobs. Failed/cancelled jobs
retain progress and diagnostic metadata, but expose no partial scientific table/export in v1.
Requests for their result, manifest, or export return 409 `result_not_available`. This avoids silently
presenting an incomplete sweep as a full result.

When durable storage is implemented, startup marks unfinished queued/running records as `failed`
with code `server_interrupted` and a recovery timestamp. It does not resume or requeue computation.
Existing succeeded/failed/cancelled records remain terminal and readable. Crash atomicity must
prevent a succeeded record from referring to an absent result; interrupted writes cannot become
plausible completed results.

## Reading jobs and results

Job listing uses opaque cursors, ordered by created_at descending then ID descending. `limit` defaults
to 100 and is bounded to 1–1000. Repeated `state` parameters filter states. A cursor is bound to the
project and filters; mismatches return 400 `invalid_cursor`. State filters are evaluated on each
request, so this is not a frozen status-membership snapshot. A TUI refreshes its first page to discover
new jobs and polls known job IDs for state changes.

Job/result reads are immediate snapshots, not long-running simulation calls. Polling is sufficient
for v1; no event stream or WebSocket is required. CLI waiting is client behavior over the same job
endpoint. Clients honor `Retry-After` when a draining/not-ready response supplies it.

Successful result tables are immutable. The result endpoint uses `offset` and `limit`, preserving
deterministic evaluation order. Offsets past the final row return an empty page, with no next offset.
Columns contain a stable key, explicit unit (`1` for dimensionless), and value type. Each row has
exactly one finite, correctly typed value per column. Complex observations use explicitly named
real/imaginary or magnitude/phase columns; no undocumented string encoding is introduced.

The manifest provides the complete resolved configuration/hash, model/engine/reference provenance,
column interpretation, and row count. JSON export embeds that manifest and all rows. CSV uses normal
CSV quoting, a decimal point independent of locale, and round-trip numeric precision. It includes
job ID/configuration hash columns plus canonical unit-bearing result column names. Its `Link` header
points to the manifest with `rel="describedby"`; first-party CSV export saves that JSON manifest
alongside the CSV. This retains full scientific provenance without nonstandard comment rows.

Downloads set `Content-Disposition`; files are streamed rather than requiring a client page loop.
The API returns response data, not server-side export filenames supplied by the client. No job
mutation/deletion endpoint is included in this initial contract.

## Errors and HTTP behavior

Errors use `application/problem+json` with the standard fields from
[RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html), plus stable `code`, `request_id`, and optional
field errors. Field errors identify body JSON Pointers or named query/header/path parameters.
Every response includes `X-Request-Id`. Clients branch on HTTP status and stable codes, not prose.

| Status | Examples                                                                            |
| ------ | ----------------------------------------------------------------------------------- |
| 400    | Malformed JSON, invalid pagination/cursor/header syntax                             |
| 404    | Unknown project/job, or a job accessed through the wrong project                    |
| 409    | Idempotency conflict, unavailable complete result, busy shutdown                    |
| 413    | Request exceeds the documented server request-size limit                            |
| 415    | A mutation does not use application/json                                            |
| 422    | Structurally valid but unsupported/physically invalid configuration or project root |
| 501    | Feature has not yet been implemented/advertised                                     |
| 503    | Server is not ready or is draining                                                  |
| 500    | Unexpected server failure, correlated by request ID                                 |

Cancel and shutdown take an empty JSON object. All mutations require JSON content type; CORS is
not enabled and the listener accepts its configured loopback host names/addresses. This keeps the
local protocol explicit without introducing account authentication. Responses use no-store caching
initially; immutable results can gain conditional caching in a later compatible change.

## Shutdown

Proposed shutdown is idle-only. If any job is queued/running, return 409 `server_busy` and leave
normal operation unchanged; clients can explicitly cancel work first. Otherwise atomically enter
`draining`, return 202, reject later admissions and other mutations with 503, flush durable records, and exit. Admission
and the shutdown decision must be serialized so a job cannot sneak in after the idle check.
Closing a TUI or dropping the last HTTP client never initiates shutdown.

## Rust modules and tests

Keep the HTTP adapter thin over project/job/result resource contracts. A server resource represents
readiness/metadata/shutdown; a project resource represents its root and job collection; a job resource
represents observation/cancellation/result access. Traits remain narrow according to the EO policy;
construction only binds collaborators, and serialization records stay at the transport seam.

Use the same core evaluation contract from standalone numerical tests and server adapters. Use
owned storage/clock/worker collaborators for deterministic state-transition tests, not runtime type
inspection or mutable global registries. The long-running numerical work must not occupy HTTP
request handling or hold a public request open until completion.

- Unit: configuration/default freezing, state transitions, cancellation precedence, replay comparison,
  pagination rules, and independent numerical behavior through their public contracts.
- Integration: real HTTP requests against the schema, structured failures, equivalent CLI/external
  submissions, concurrent replay/cancel/shutdown races, durable restart behavior, and real exports.
- E2E: startup/discovery from project directories, TUI monitoring/cancellation, client closure,
  restart/reopen, and export.
- Smoke: readiness plus one tiny advertised job/result path, followed by owned cleanup. A server
  skeleton only claims the health/project-list smoke path it actually implements.

The existing full local pipeline remains required for implementation. The OpenAPI design can be
validated now, but runtime conformance cannot be claimed before those handlers and tests exist.
