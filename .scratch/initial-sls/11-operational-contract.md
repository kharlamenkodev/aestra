# Ticket11 persistence and recovery contract

Chosen before durable execution changes, on accepted ticket10 baseline
`e4c9b19ec395a88b14e8af99297fca65c5b58cea` in the separate ticket11 worktree.

Project records belong to the selected canonical root's `.sls/`, independently of
user discovery and boot storage. A versioned project record fixes its UUID and
canonical root. Symlink aliases share identity. Moving/copying an initialized
store to a different canonical root is rejected; automatic migration/import is
out of scope. Initialization holds an OS lock; an opened project is exclusively
leased by one live service, shared by that service's clients. A competing boot
cannot recover or admit work into a live project's store.

A service has no durable catalog of arbitrary user project roots: discovery stays
transient and startup never walks the user filesystem. Consequently the proposal's
startup recovery is performed lazily at selected-project activation. Unopened
records cannot be served or executed. Recovery occurs when a project is opened by a new boot, before publishing its
registration or admitting work. Prior-boot queued/running records become terminal
`failed`, `error.code=server_interrupted`, with `recovered_at` and `finished_at`.
Original submitted boot ID, admission sequence, snapshot/provenance, progress and
cancellation_requested are preserved. No result is invented, no work is enqueued,
and no computation resumes. A cancellation request uncommitted as a terminal
outcome is still interrupted failure: ticket10 cancellation precedence applies
only to a worker terminal commit within its boot. A committed cancellation,
success or failure is immutable, including under repeated recovery/late cancel.
Recovery uses the same job lock and atomic publication as completion. Publication
failure prevents successful project opening; repeated opening retries only still
unfinished records, never rewrites recovered terminal records.

Record schema version 1 is explicit. IDs, state/timestamp/progress relationships,
complete resolved configuration, supported model/schema, provenance and result
presence/shape are validated before records are exposed. Stored inputs are read
without consulting TOML or applying present-day defaults; unsupported versions
and corrupt/malformed/incomplete records fail visibly with preserved causes.
One damaged record fails its project's opening/listing; it never becomes a
plausible job or another project's data. Unknown files are not deleted or migrated.
Only owned atomic pending files are ignored, and never interpreted as records.

One service still owns a global FIFO queue; only new admissions enter it. Boot
UUID plus strictly increasing admission sequence identifies order within a boot;
historical IDs/sequences cannot reexecute or consume another job's queue slot.
Terminal metadata and its complete result share one atomic JSON publication,
so a successful metadata record cannot reference a separately missing result.
Progress sidecars are checkpoint counts, never partial scientific results.

Atomic publication writes a uniquely owned pending file, syncs the file, renames
it within the same directory, then syncs the parent directory. A failure after
rename can leave a complete visible record while returning an error: callers
must not infer absence or retry POST as idempotent admission. Process crashes
leave either a previous complete publication or its complete replacement under
normal local filesystem rename semantics. Hardware/filesystem sync compliance,
media corruption and physical power-loss proof are not guaranteed. Recovery
requires a readable, writable local project filesystem with working OS locks,
atomic same-directory rename and sync support. No blanket cleanup or migration
is authorized. Help/version remain side-effect free.

Before registration, records claiming the activating boot's identity are rejected:
this boot cannot have admitted jobs into an unopened project. Silently accepting
such a queued record would leave an unexecutable busy job. Cross-boot listing uses
parsed creation instants for boot grouping, then boot UUID/sequence/job UUID;
clock order never chooses FIFO execution within a boot.

Missing project metadata alongside existing run storage is corruption, not a new
project: opening fails and leaves that evidence/history untouched. A replacement
UUID is never assigned around orphaned historical records.
