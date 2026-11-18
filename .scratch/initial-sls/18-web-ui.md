# SLS UI: browser interface for predefined simulations

Status: saved locally; ready for agent (local Markdown publication; the project has no external
issue tracker or triage labels). Follows the to-spec template. The visual design is attached as
standalone pages in `18-web-ui-design/` and is part of this specification.

## Problem Statement

The simulator today is reachable only through a terminal: the TUI monitor, noninteractive CLI
commands, and the shared loopback server's HTTP API. Starting a run, following its progress,
cancelling it, and auditing what actually executed require remembering commands, job UUIDs, and
export flags. There is no human-friendly interface, and the agreed desktop-application plan was
abandoned because it could only be developed and tested on macOS. A radio engineer should be able
to open a browser, pick a project, start one of the predefined scenarios, and follow it to
completion without a terminal — from any machine that can reach the loopback server, and without a
native application.

## Solution

Serve a web interface, **SLS UI**, from the existing shared loopback server at its web root. The
browser is the only client surface: a React + TypeScript single-page application talks to the
unchanged `/v1` API same-origin. The server port becomes static and configurable so the address is
stable and bookmarkable; `sls ui` discovers or starts the server and opens the default browser at
that address. Projects are chosen with a bb-style server-side directory picker, with recent
projects remembered in the browser and auto-reopened. Two frozen predefined timeline scenarios are
the only things a user can start in this version. Each simulation gets a dashboard with identity,
timestamps, progress, the frozen resolved configuration and provenance, cancellation, and a
copyable job ID for CLI export. Closing the tab never stops a simulation.

## User Stories

1. As a radio engineer, I want to open the SLS UI by pointing a browser at a stable local address, so that I do not need a terminal to run or follow predefined simulations.
2. As a user, I want `sls ui` to discover or start the shared server and open the UI at the configured address, so that the backend exists before I browse to it.
3. As a user, I want the server port to be static and configurable, so that the address is bookmarkable and survives server restarts.
4. As a user, I want a clear error when the configured port is already taken, so that a foreign service never silently moves my UI to a different address.
5. As a user, I want to choose a project through a server-side directory browser, so that I can navigate this machine's folders from the browser the same way bb does.
6. As a user, I want invalid or non-directory paths reported readably, so that a bad path never breaks the picker.
7. As a user, I want recent projects remembered across sessions and auto-reopened, so that returning to work is one click.
8. As a user, I want a graceful fallback when a recent project's folder no longer exists, so that a moved directory does not block the UI.
9. As a user, I want the simulation list to distinguish queued, running, succeeded, failed, and cancelled states with filter chips, so that I can focus on the work I care about.
10. As a user, I want running simulations to show live progress, so that I can follow long runs from the browser.
11. As a user, I want jobs submitted from the CLI to appear in the UI and the other way around, so that the browser and the terminal share one view of the project.
12. As a radio engineer, I want to start one of two predefined timeline scenarios from a modal, so that I can reproduce the documented behaviors without editing configuration.
13. As a user, I want the predefined scenarios' parameters frozen and displayed read-only, so that a started run matches its documented scenario exactly.
14. As a user, I want to cancel queued or running simulations, so that I can stop unwanted computation.
15. As a user, I want closing the browser tab never to stop a running simulation, so that tab lifetime does not determine simulation lifetime.
16. As a radio engineer, I want the dashboard to show the simulation name, preset, timestamps, resolved configuration, and provenance, so that I can audit what actually ran.
17. As a user, I want simulation names derived automatically from the preset and start time, so that runs are identifiable without a manual naming step.
18. As a user, I want to copy the job ID, so that I can export results with `sls export` from the terminal.
19. As a user, I want failed or cancelled simulations to show a structured error card, so that the failure cause is readable rather than silent.
20. As an operator, I want to shut the server down from the UI when it is idle, so that lifecycle control exists without the CLI.
21. As an operator, I want shutdown refused visibly while jobs are active, so that busy-state protection is not hidden behind an error code.
22. As a user, I want a readable connection-error state with retry when the server dies, so that an interrupted backend is not a dead page.
23. As a project maintainer, I want the shipped frontend assets committed to the repository and reproducible from source, so that the Rust build stays Node-free and the served UI is auditable.
24. As a project maintainer, I want the web UI tested through real browser workflows against the real server, so that the served artifact, not a mock, is the acceptance evidence.

## Implementation Decisions

- **Delivery.** The shared loopback server serves the embedded UI at its web root; `/v1/*` remains
  the unchanged public API and the UI is a same-origin client. No CORS, no authentication, no
  proxy, loopback-only host restriction unchanged. The earlier Tauri/native-desktop plan is
  abandoned.
- **Entry point.** The browser is the primary entry: a stable, configurable, bookmarkable address.
  `sls ui` performs the existing discover-or-start and opens the default browser at the configured
  address, printing the address as a fallback when no opener exists. The TUI is untouched.
- **Port.** Default `8935`; configurable through a TOML config in the runtime directory and an
  environment override. `0` means ephemeral (test isolation). A bind conflict is a readable
  startup failure with no silent fallback to another port. Discovery keeps publishing the actual
  bound port.
- **Project picker.** A new read-only directory-listing endpoint serves the bb-style picker:
  start at the user's home, breadcrumb navigation, directories selectable, files shown but not
  selectable. Paths are canonicalized server-side; relative paths, `..` escapes, and symlink
  traversal are rejected; non-directories are errors. Recent projects live in the browser's
  `localStorage` (cap 10) because the origin is now stable; the most recent project auto-reopens
  on load with a graceful fallback to the picker. No server-side UI state endpoint.
- **Presets.** Exactly two frozen predefined scenarios, both `link.uma-los.timeline`: **Move
  Away** (the committed evaluation scenario, UE moving 100 m away along boresight) and
  **Perpendicular Crossing** (the committed boresight-crossing template, UE crossing the beam so
  SNR traces a parabola). Parameters are fixed: the UI offers no editing controls and displays the
  frozen values read-only. Each shipped preset is fidelity-checked against its committed source.
- **Naming.** Simulation names are derived as `Preset — YYYY-MM-DD HH:MM` (local time). No
  renaming in this version; nothing is ever written into `.sls/` project stores.
- **Dashboard scope.** Identity, preset label, workload kind, project, created/started/finished
  timestamps, job UUID with a Copy Job ID button, progress counts with a bar and Cancel for
  active jobs, collapsible read-only resolved configuration and provenance, and a structured
  error card for failed/cancelled jobs. CSV export stays in the CLI; the UI does not export,
  delete, rename, re-run, or edit.
- **List.** Sidebar list with filter chips for every state, progress bars on active rows, and a
  one-second polling refresh.
- **Visual design.** Dark-only, bb-like visual language. The three attached pages
  (`18-web-ui-design/`) encode the layout, palette, density, and wording decisions and are part
  of this specification.
- **Assets and toolchain.** The built frontend is committed; a check verifies it reproduces from
  source. The Rust build has no Node dependency; Node enters the pinned toolchain only for
  frontend development and browser tests. No WebKitGTK, no display server, no Tauri.

## Testing Decisions

**Seams.** Testing happens at the highest seams: (1) the existing public HTTP seam for the new
listing endpoint and asset serving, (2) the new browser seam — the served UI driven as a black box
by Playwright against a real server process and a headless Chromium, and (3) the new component
seam — React components exercised in jsdom with a mocked fetch boundary. The core engine and CLI
seams are untouched. Exactly one state a pinned preset cannot honestly produce — a failed run — is
tested at the component seam with a mocked response instead of being fabricated at the browser
seam.

**What makes a good test.** Tests assert external behavior only: real server binaries with private
runtime directories, ephemeral ports, and temporary project directories; never a real user store.
Determinism and zero retries, per the existing policy; setup may use the public API to seed honest
states (queued, running, cancelled) that presets alone cannot produce on demand.

**Prior art.** The owned-server HTTP integration suite, the deep E2E suite with the real
executable, the smoke readiness suite, and the ticket-17 scenario E2E test are the patterns this
work extends.

**Use-case catalog.** The following cases are the browser-UI e2e boundary; the layer column
assigns each to browser (Playwright), component (Vitest + React Testing Library), or HTTP (Rust).

| ID  | Use case                                                                             | Layer          | Smoke |
| --- | ------------------------------------------------------------------------------------ | -------------- | ----- |
| A1  | Serve the UI: real binary starts, `/` renders, footer shows server identity          | Browser        | yes   |
| A2  | Static configured port binds; environment override wins                              | HTTP + Browser | no    |
| A3  | `sls ui` starts the server and prints the configured address                         | Browser        | no    |
| A4  | Recent projects survive a server restart (fixed port) and auto-reopen                | Browser        | yes   |
| A5  | Killed server shows a readable connection error; Retry reconnects                    | Browser        | no    |
| B6  | Browse from home into a directory tree; breadcrumb updates; select opens the project | Browser        | no    |
| B7  | Navigate up and through breadcrumbs; files shown but not selectable                  | Browser        | no    |
| B8  | Nonexistent or non-directory paths produce a readable inline error                   | Browser        | no    |
| B9  | Recents list, most recent first, reopens with the same project ID                    | Browser        | no    |
| B10 | Auto-reopen falls back to the picker when the project directory is gone              | Browser        | no    |
| C11 | Empty state → first run goes queued → running with progress → succeeded              | Browser        | yes   |
| C12 | State filter chips narrow the list correctly                                         | Browser        | no    |
| C13 | CLI-submitted jobs appear in the UI; closing the tab does not stop a run             | Browser        | yes   |
| C14 | More than one page of jobs is traversed without losing rows                          | Browser        | no    |
| D15 | New Simulation modal shows exactly two preset cards with fixed metadata              | Browser        | no    |
| D16 | Move Away runs end-to-end to succeeded with the frozen configuration shown           | Browser        | yes   |
| D17 | Perpendicular Crossing runs end-to-end to succeeded                                  | Browser        | no    |
| D18 | Cancelling a running job reaches the cancelled terminal state                        | Browser        | yes   |
| D19 | Cancelling a queued job prevents execution while the other job completes             | Browser        | no    |
| E20 | Dashboard renders derived name, timestamps, preset, project, and job UUID            | Browser        | no    |
| E21 | Copy Job ID places the UUID on the clipboard; `sls export` succeeds with it          | Browser        | no    |
| E22 | Failed-state dashboard renders the structured error card                             | Component      | no    |
| F23 | Shutdown from the UI drains an idle server and the UI reports it stopped             | Browser        | no    |
| F24 | Shutdown while a job runs shows the busy refusal and leaves the job running          | Browser        | no    |

The smoke shortlist is A1, A4, C11, D16, D18, C13; the remaining browser cases run in the standard
deep suite. Path-traversal rejection for the listing endpoint is additionally pinned at the HTTP
seam with its own cases.

**Pipeline gates.** Each crate's test suites run as separate nextest runs with their own global
budget; all per-test deadlines are removed. Global budgets: standard runs 15 minutes, smoke 5
minutes. Existing test fixtures are pinned to ephemeral ports. The pipeline criteria document and
nextest configuration change accordingly, and CI gains Node and headless Chromium only.

## Out of Scope

- Custom user scenarios and scenario parameter editing (a later version).
- Rename, delete, re-run, and JSON export in the UI; charts and plots in the UI.
- A server-side UI state endpoint or any UI metadata written into `.sls/` stores.
- Remote access, authentication, multi-user tenancy, CORS, and exposing the UI beyond loopback.
- Changes to the TUI or its contracts; a native desktop application; code signing, notarization,
  and auto-update.

## Further Notes

The work splits into three tickets: (18) scaffold, embedded-asset serving, static-port
configuration, the `sls ui` command, the directory-listing endpoint, the project picker, recents,
and the simulation list; (19) the two presets with submission, progress, and cancellation,
including numerical spot-checks of the crossing preset against the core contracts; (20) the
dashboard, Copy Job ID, the full browser test catalog, CI integration, and documentation. With
ticket 18 land the recorded amendments: the main specification's out-of-scope list moves from "no
graphical interface" to "no native desktop application; web UI in scope", the delivery plan gains
the three tickets, and the pipeline criteria and nextest configuration adopt the gate changes
above.

Preset sources: Move Away is the committed evaluation scenario; Perpendicular Crossing is the
committed boresight-crossing template (30 000 ticks, 15 kHz SCS, ±150 m at 100 m range), which
supersedes the earlier 20 000-tick sketch. The committed out-and-back template exists but is not a
v1 preset; it remains candidate material for the custom-scenario version.

Documentation prescribes `http://localhost:8935` as the canonical address: `localhost` and
`127.0.0.1` are distinct browser origins with separate `localStorage`, so prescribing one spelling
keeps the recents list stable.
