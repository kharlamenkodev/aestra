# 15: Stream large scenarios into job storage

**What to build:** The client streams tick entries to the server over HTTP; the server stores them
in job-owned storage with bounded memory; the worker reads ticks one-by-one. The ordinary
request-size cap no longer applies to the scenario path, and there is no tick-count limit.

**Blocked by:** [14: Run the per-tick simulation loop](14-run-per-tick-simulation-loop.md).

**Status:** ready-for-agent

- [ ] The client streams tick entries to the server over HTTP rather than one in-memory body.
- [ ] The server writes ticks to job-owned storage with bounded memory.
- [ ] The worker reads ticks one-by-one during execution.
- [ ] A many-tick scenario submits without hitting the request-size cap.
- [ ] Unit and integration tests cover the streaming path and bounded memory.
