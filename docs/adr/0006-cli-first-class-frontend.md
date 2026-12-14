# The CLI is a first-class frontend alongside the browser

Status: superseded by ADR-0007

ADR-0003 reduced the CLI to lifecycle (`sls ui`, `sls server shutdown`) and made the browser the
sole user surface. We now reverse that: the CLI becomes a co-equal frontend over the same loopback
engine, in the Docker style — the server is the shared engine, and the browser and the CLI are two
frontends. Every browser capability gets a one-shot CLI command: `sls project init` (offline),
`sls scenario ls`, `sls run <scenario>` (attaches by default, `--detach` to background), `sls ps`,
`sls inspect`, `sls stop`, `sls wait`, and the existing offline `sls plot`. Project selection is
stateless and git-like: a command resolves the project from the nearest `.sls/` directory walking
up from the working directory, or from an explicit `--project <abs>` override.

## Considered options

- **A persistent "current project" plus recents** (mirroring the browser's `localStorage` recents
  and Docker's `context use`): rejected — one-shot commands should not carry hidden state; a
  project is just a path.
- **Noun–verb grouping (`sls job ls`/`inspect`/`cancel`) with convenience verbs**: rejected — two
  spellings for one command is ambiguous; top-level verbs (`ps`, `inspect`, `stop`, `wait`) match
  Docker's own dominant style.
- **A `result` noun with `show`/`fields`/`plot`**: rejected — only plotting is needed, and it
  already exists offline; the result CSV itself stays on disk (ADR-0002), never served over HTTP.
- **An explicit daemon lifecycle (`sls server start` first)**: rejected — the server is an
  ephemeral per-boot loopback process; auto-start on demand preserves the friction-free model.

## Consequences

- No new server endpoints: the CLI is a thin client over the existing routes plus offline
  filesystem results, so the numerical engine and server stay independent of both frontends.
- The headless submission and monitoring path returns — but through the same scenario/job routes
  the browser uses, not the removed `sls run`/TUI/tick-streaming machinery of ADR-0003.
- `sls run` and `sls wait` carry script-friendly exit codes (0 success, 1 error, 2 failed,
  3 cancelled).
- The glossary gains **Project**; web UI copy drops "simulation"/"preset" in favour of the
  canonical **Job**/**Scenario**.
