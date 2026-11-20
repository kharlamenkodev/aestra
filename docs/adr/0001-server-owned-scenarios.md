# Server-owned, catalog-only scenarios

Status: accepted

Timeline scenarios were originally streamed client-to-server: a client read a TOML, translated it,
admitted the static configuration, then streamed tick frames over `POST /ticks` into a job-owned
`.ticks` store. We now make scenarios **server-owned and catalog-only**: the server embeds each
scenario's canonical TOML, parses it once at startup into configuration plus ordered tick frames,
and exposes only a metadata catalog (`GET /v1/scenarios`). Clients launch a scenario by id
(`POST /v1/projects/{project_id}/scenarios/{scenario_id}/jobs`) and the server runs it entirely from
its own parsed TOML, so no scenario content ever leaves the server and no client streams ticks.

## Consequences

- The two-phase "admit then stream ticks" contract collapses into atomic scenario admission; the
  "awaiting ticks" job state disappears.
- The `/ticks` streaming endpoint and the per-job `.ticks` store are removed (the job owns only its
  result). Memory-boundedness now comes from parsing the small, fixed scenario once and streaming
  only results out.
- Ticket-15/16 client-streaming machinery and its peak-RSS regression guard are retired.
