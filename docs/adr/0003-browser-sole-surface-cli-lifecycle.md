# The browser is the sole user surface; the CLI is reduced to lifecycle

Status: superseded by ADR-0006

The CLI provided `sls run` (config submission), `sls export`, a TUI monitor, and tick streaming, in
addition to `sls ui` and `sls server shutdown`. We now make the **browser UI the only user-facing
surface** and reduce the CLI to `sls ui` (discover/start the server and open the browser) plus
`sls server shutdown`. `sls run`, `sls export`, the TUI monitor, and client-side tick streaming are
removed.

## Consequences

- The headless submission and export paths disappear; scenario launch and monitoring go through the
  browser, and results are files read out-of-band.
- The milestone E2E test (which drove the CLI) and the documented reproduction steps are rewritten
  against the scenario route and the server-side CSV.
