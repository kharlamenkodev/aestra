# Ticket10 operational decisions

Recorded before implementation against accepted baseline
`e9c656aaef86181c5d34e943cf999e72eea1c103` in the separate ticket10 worktree.
These are concrete engineering choices within ticket10, adopting only the operational
subset of the future API proposal. They are not earlier interview approvals.

- Admission is serialized by the service, assigns a strictly increasing boot-local
  `admission_sequence`, publishes `queued`, then enqueues on one owned FIFO channel.
  Order is global across projects, independent of clocks; no ties exist. Listing
  retains ascending order and existing cursor/filter semantics. The queue is unbounded;
  allocation/storage exhaustion is a real failure, never a dropped successful admission.
- States are queued, running, succeeded, failed, cancelled. Terminal states are immutable.
  Every job has `cancellation_requested`; started_at exists only after execution starts,
  finished_at only at terminal publication. Configuration and provenance never change.
- A per-job owned OS file lock serializes start, progress, cancellation and terminal
  publication. Queued cancel publishes cancelled and returns 200. Running cancel
  publishes cancellation_requested and returns 202; repeated requests remain 202 until
  terminal. Late/repeated terminal cancellation returns 200 with the actual terminal job.
  Cancellation recorded before terminal commit wins, including against failure.
- One owned worker executes globally. A cancelled queued job never invokes evaluation.
  Scalar evaluation checks before/after its one point; sweeps check before each point
  and after each completed point. A point in flight finishes cooperatively. Progress
  counts successfully evaluated points, including a point completed after a request;
  failed points do not count. There is no wall-clock cancellation latency guarantee.
- Only succeeded publishes a result, atomically with its terminal metadata. Failed and
  cancelled retain completed-point progress but no partial table; result returns 409.
  Numerical equations, scientific fixtures, workload schemas/revisions and report ports
  remain unchanged. Scheduling belongs to the server, without HTTP/TUI in the engine.
- Ordinary evaluator errors publish failed with preserved causes and release the FIFO
  worker. An evaluator panic publishes worker_panicked (the panic hook retains diagnostics)
  and the worker proceeds. A storage/channel/runtime fault that prevents truthful state
  publication fails the service boot with its cause; it is never silently swallowed or
  left serving an eternally running record. Restart/recovery remains ticket11.
- Idle shutdown returns 202 and closes admission. Any queued/running job returns 409
  server_busy without changing service state. A running cancellation request remains busy
  until terminal. Admission and shutdown decisions share the serialized request boundary.
- The service owns its channel and joined worker lifetime. All exit paths close admission,
  request cooperative stop and join before boot storage is removed. A blocked third-party
  evaluator must honor its evaluation boundary contract; arbitrary forced thread killing
  is unsupported. Client/TUI disconnection leaves admitted work alive.
- The TUI accepts `c <job UUID>` plus Enter and calls the same documented empty-object
  HTTP cancel route as external clients. It monitors outcomes; no submission/editor,
  export, persistence, idempotency-key or new PHY behavior is introduced.
