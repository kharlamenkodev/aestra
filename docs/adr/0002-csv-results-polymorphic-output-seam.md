# Server-side CSV results behind a polymorphic output seam

Status: accepted

Results were served over HTTP (`/result`, `/export` as JSON or CSV, `/manifest`) and rendered or
exported by clients. We now write one **job-owned CSV result file on the server** on success, through
a polymorphic output seam (CSV is the only format now; other formats plug in later). The CSV is
self-describing: it embeds the job's provenance and resolved configuration as a metadata section,
followed by the per-tick table. Results are never served over HTTP; consumers read the file
out-of-band from the server's filesystem for later processing or plotting.

## Consequences

- The `/result`, `/export`, and `/manifest` endpoints and every export button are removed.
- The browser UI is control/monitoring only: it shows run information, never results.
- The milestone E2E test and the scenario READMEs read the CSV from the project store instead of
  over HTTP.
