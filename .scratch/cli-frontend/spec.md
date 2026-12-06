# CLI as a first-class frontend

Status: ready-for-agent

Design confirmed: 2026-12-03 via the grill-with-docs interview. Test boundaries were explicitly
approved before writing this specification. The architectural decision is recorded in
`docs/adr/0006-cli-first-class-frontend.md`, and the `Project` term is defined in `GLOSSARY.md`.
This specification authorizes the described feature; publishing it does not implement the feature.

## Problem Statement

Today the browser is the only surface that can launch, monitor, inspect, and cancel jobs; the CLI
(`sls`) is reduced to opening the browser, shutting down the server, and rendering one offline plot.
A user who prefers the terminal — or who wants to script, automate, or compare several projects —
cannot perform any of the web UI's day-to-day operations without opening a browser. The user wants
the CLI to expose the same capabilities as the web UI, in a Docker-like shape: the loopback server
is the shared engine, and the browser and the CLI are two equivalent frontends over it.

## Solution

Extend the CLI into a full, one-shot, stateless command surface over the existing loopback engine.
Every web-UI capability becomes a command: initialize a project, list the scenario catalog, launch
a job (attaching by default or detached), list/inspect/cancel/wait on jobs, render a job's result
as a static plot, and query or shut down the server. Commands are one-shot — invoked, processed,
done — with no remembered "current project." A command resolves its project from the nearest
`.sls/` directory walking up from the working directory, or from an explicit `--project` override.
Output is a human table by default, `--json` for machines, and `-q` for bare identifiers. No new
server endpoints are introduced: the CLI is a thin client over the routes the browser already uses,
plus the offline filesystem results the plot command already reads.

## User Stories

1. As a terminal user, I want to initialize a project in the current directory, so that it becomes a place where jobs and results are recorded.
2. As a terminal user, I want `project init` to run offline without a server, so that I can set up a project before any simulation has run.
3. As a terminal user, I want `project init` to tell me clearly if the directory is already a project, so that I do not clobber existing work.
4. As a terminal user, I want a job or result command to find my project by walking up from the current directory, so that I do not have to type the project path every time.
5. As a terminal user, I want a clear error when I am not inside a project and gave no `--project`, so that I know to initialize or change directory.
6. As a terminal user, I want to target a specific project with `--project`, so that I can operate on several projects from one place for comparison and scripting.
7. As a terminal user, I want to list the scenario catalog with each scenario's id, label, description, tags, tick count, and UE count, so that I can see what I am able to run.
8. As a terminal user, I want scenarios referenced by stable slug ids, so that I can type them into `run` and into scripts.
9. As a terminal user, I want to launch a scenario by id, so that a job is admitted and starts running.
10. As a terminal user, I want `run` to block and show progress until the job finishes, so that one command is processed and done.
11. As a terminal user, I want `run --detach` to return immediately with the job id, so that I can start long jobs in the background.
12. As a terminal user, I want `run` to print the job id, so that I can use it in later commands.
13. As a scripting user, I want a blocking `run` to exit with a code that reflects success, failure, or cancellation, so that my scripts can branch on the outcome.
14. As a terminal user, I want to list jobs with their state, progress, scenario label, and created time, so that I can see what is running and what has finished.
15. As a terminal user, I want to filter the job list by state, so that I can focus on running or failed jobs.
16. As a terminal user, I want to inspect a job to see its state, progress, resolved configuration, provenance, and error, so that I understand a job fully.
17. As a terminal user, I want to cancel a queued or running job, so that I can stop work I no longer need.
18. As a terminal user, I want to re-attach to an existing job and block until it is terminal, so that I can wait on a detached or externally started job.
19. As a terminal user, I want `wait --progress` to show live progress, so that I can watch a long job.
20. As a terminal user, I want to render a job's result to a static PNG or SVG from a plot spec, offline, so that I get a chart without opening a browser.
21. As a terminal user, I want `server status` to report whether a server is running and its id, port, and version, so that I can see the engine state.
22. As a terminal user, I want `server status` to never start a server, so that a status check has no side effects.
23. As a terminal user, I want `server shutdown` to stop the server and refuse while jobs are busy, so that I control the engine lifecycle safely.
24. As a scripting user, I want `--json` on every data command, so that I can consume structured output.
25. As a scripting user, I want `-q` on `run` and `ps` to emit bare identifiers, so that I can pipe ids into the next command.
26. As a terminal user, I want human-readable table output by default, so that reading command output is pleasant.
27. As a terminal user, I want the CLI to say "job" and "scenario" rather than "simulation" or "preset", so that its language matches the documentation.
28. As a maintainer, I want the CLI to use the existing server routes with no new endpoints, so that the numerical engine and server stay independent of frontends.
29. As a maintainer, I want results to remain on disk and never served over HTTP, so that the CSV result contract is preserved.
30. As a user, I want an explicit project init step, so that becoming a project is a deliberate action rather than a silent side effect of the first command.

## Implementation Decisions

### Command surface

The CLI gains a one-shot, stateless command surface. Job operations are top-level verbs (matching
Docker's dominant style); nouns group the catalog, project, and server operations.

- `project init` — create the project store (`.sls/` and its identity record) in the current
  directory. Offline.
- `scenario ls` — list the catalog: id, label, description, tags, tick count, UE count. Online.
- `run <scenario-id>` — admit and launch a job. Attaches by default (blocks to a terminal state,
  showing progress); `--detach` prints the job id and returns.
- `ps` — list jobs, all states by default, with `--state` to narrow. Online.
- `inspect <job-id>` — show a job's state, progress, resolved configuration, provenance, and error.
  Online.
- `stop <job-id>` — cancel a queued or running job. Online.
- `wait <job-id>` — block until a job is terminal, with `--progress`. Online.
- `plot <job-id> <spec> --format png|svg --output <path>` — render a result offline (already exists).
- `server status` — report the running server's id, port, and version, or `stopped`; never starts
  one. Online.
- `server shutdown` — stop the server, refusing while jobs are busy (already exists).
- `server serve` (hidden) and `ui` — unchanged.

There is deliberately no `job` noun: `run`/`ps`/`inspect`/`stop`/`wait` are the only spellings.

### Global flags and output

- `--project <abs>` overrides project detection and is accepted on every project-scoped command.
- `--json` emits the raw structured representation on every data command (`scenario ls`, `run`,
  `ps`, `inspect`, `wait`, `server status`). It is mutually exclusive with `-q`.
- `-q` emits bare identifiers only, on `run` (the job id) and `ps` (job ids); it is not offered on
  `scenario ls`, whose ids are already human slugs.

### Project resolution and init

- A project is a root directory marked by a `.sls/` store. Project detection walks up from the
  working directory to the filesystem root; when absent, a job/result command fails with a git-style
  message naming the missing `.sls/`.
- `--project <abs>` overrides detection, so several projects can be driven from one directory.
- `project init` is offline and writes the project identity record itself. The record's shape stays
  owned by the server crate, exposed as one public function, so there is a single source of truth
  for the on-disk format.

### Online/offline split and server lifecycle

- Online commands (`scenario ls`, `run`, `ps`, `inspect`, `stop`, `wait`, `server status`,
  `server shutdown`) talk HTTP to the loopback server, auto-starting it on demand (one process per
  user) except `server status`, which discovers only.
- Offline commands (`project init`, `plot`) touch the filesystem only and never contact the server.
- The result CSV remains on disk and is read out-of-band (per ADR-0002); no result content is served
  over HTTP.

### Job lifecycle semantics

- `run` without `--detach` submits then attaches: it polls the job until terminal and exits with the
  outcome code. `--detach` prints the job id and returns immediately. `wait` re-attaches to an
  existing job. `stop` cancels (queued jobs cancel immediately; running jobs request cancellation).
- Exit codes: 0 success, 1 operational error, 2 job failed, 3 job cancelled. This requires the
  execution seam to return a typed outcome rather than a bare success/failure, so the binary maps
  `run` and `wait` to the right code.

### Naming and glossary alignment

- The CLI uses the canonical **Job**/**Scenario** terms and never "simulation" or "preset". The web
  UI's user-facing copy is aligned to the same terms in this feature, so the glossary is the single
  source of truth.

## Testing Decisions

### Approved seams

The user approved these seams before this specification was written.

1. **Argument parsing (`Invocation`).** Pure: each command and flag maps to the right action. Extend
   the existing parse tests for every new command, its flags, defaults, and the `-q`/`--json`/
   `--project` interactions.
2. **Execution (`Application::execute`) — the dominant seam.** Run each command against a controlled
   fake loopback HTTP service (a `tiny_http` listener on an ephemeral port) plus a written discovery
   record, asserting the requests made, the stdout, and the typed outcome/exit code. Offline commands
   (`project init`, `plot`) run against a tempdir with no server. Prior art: the existing shutdown
   contract test that drives `Application::execute` against a controlled HTTP service.
3. **Project discovery (pure function).** The walk-up-for-`.sls/` logic is a pure, unit-tested
   function over a starting directory, so the cwd-dependent behavior is covered in isolation without
   mutating process state under parallel test runners. The execution-seam tests always pass
   `--project <tempdir>`.

### What makes a good test

- Test observable behavior — the requests a command makes, the text it prints, and the outcome it
  returns — never internal state or the polling loop's scheduling. The discovery function is tested
  as a pure transformation with known inputs and outputs.
- Prior art: the existing arg-parse tests, the `--help`/unknown-option contract tests, the
  controlled-HTTP-service execution test, and the server crate's route-level tests.

## Out of Scope

- Animated scenario previews in the CLI (catalog listing is metadata only).
- Displaying or exporting the result CSV, and a field-catalog command (`plot` is the only result
  operation).
- A `logs` command (monitoring is `wait --progress` plus the existing plot command).
- A persistent "current project" or recents list.
- Noun–verb grouping (`sls job …`).
- A `server stop` alias (the existing `server shutdown` spelling is kept).
- Changes to the numerical engine, the server's HTTP routes, or the on-disk result format.
- Web UI functional changes beyond aligning its user-facing copy to the canonical terms.

## Further Notes

The architectural decision is recorded in `docs/adr/0006-cli-first-class-frontend.md`, which
supersedes ADR-0003 (browser-sole-surface). The `Project` term was added to `GLOSSARY.md`, and the
`Job` definition was tightened to drop the now-stale "browser presents jobs as simulations"
sentence. This specification preserves the accepted ADRs for server-owned scenarios (0001), CSV
results (0002), and internal ingredient stages (0004), and the new two-frontends decision (0006).

The numerical engine stays independent of both frontends: this feature adds no server endpoints and
touches no numerical code. After implementation, the repository's `mise run ci` gate must pass.

Primary repository context:

- [Domain glossary](../../GLOSSARY.md).
- [CLI as a first-class frontend](../../docs/adr/0006-cli-first-class-frontend.md).
- [Server-owned scenarios](../../docs/adr/0001-server-owned-scenarios.md).
- [CSV results](../../docs/adr/0002-csv-results-polymorphic-output-seam.md).
- [Browser interaction (superseded)](../../docs/adr/0003-browser-sole-surface-cli-lifecycle.md).

Publish and track implementation locally using the project's Markdown issue-tracker conventions. If
implementation is divided into tickets, create one numbered issue per ticket; this specification
remains the feature contract rather than a combined ticket file.
