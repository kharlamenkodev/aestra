# 17: Create, run, and verify the evaluation scenario

**What to build:** The committed evaluation scenario — one gNodeB and one UE, the UE moving 100 m
from `[100, 0, 1.5]` to `[200, 0, 1.5]` over 10 s at 30 kHz SCS (20 000 ticks) — runs through
`sls` and passes every acceptance check, including the SNR-versus-time PNG.

**Blocked by:** [15: Stream large scenarios into job storage](15-stream-large-scenarios-into-job-storage.md), [16: Stream results out incrementally](16-stream-results-out-incrementally.md).

**Status:** ready-for-agent

- [ ] Commit the evaluation scenario file and an offline plotting script.
- [ ] `sls run --config` submits and completes the scenario.
- [ ] Exactly 20 000 ticks span 10 s; the first tick places the UE at `[100, 0, 1.5]`, the last at
      `[200, 0, 1.5]`.
- [ ] Start and end SNR and path loss agree with an independent reference within the accepted
      tolerance.
- [ ] JSON/CSV export succeeds with the expected columns.
- [ ] The run stays memory-bounded (streamed in and out).
- [ ] The offline plotting script produces the SNR-versus-time PNG from the exported CSV/JSON.
- [ ] An E2E test runs and verifies the scenario.
