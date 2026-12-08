# SLS tray implementation breakdown — review draft

> Published: use the [implementation guide](../implementation.md) and its linked issues.
> These drafts are retained as review history; the published issues are authoritative.

Publication: draft; awaiting approval of granularity and dependency edges.

Parent: [SLS menu bar icon and server status menu](../spec.md).

These are complete review drafts, not published implementation issues. After approval, publish each
numbered draft under the existing feature's `issues/` directory with `Status: ready-for-agent`.
Numbers 01–05 already identify Wayfinder decisions; implementation numbering continues at 06 to
preserve their identity. Do not overwrite those decisions or modify the parent specification.

The user explicitly requested file paths and detailed code/test guidance. This overrides the
ticketing skill's usual advice to omit paths and snippets. Existing file names below were checked
against this checkout; names of new files and symbols are proposals, not existing code.

## Proposed slices and dependency graph

1. [Prove the complete native tray interaction without unsafe Rust](06-native-feasibility.md).
   No blockers. This prerequisite experiment establishes whether the proposed native architecture
   can actually work on macOS and fixes the implementation decisions needed by the later slices.
2. [Show the live server in a C3-branded native menu](07-live-branded-menu.md).
   Blocked by **Prove the complete native tray interaction without unsafe Rust**. A hidden companion
   invocation displays real server readiness/version and the selected artwork; it exits on normal
   server stop. This is the first production tracer bullet.
3. [Launch one tray automatically with the desktop server](08-automatic-companion.md).
   Blocked by **Show the live server in a C3-branded native menu**. Existing server-start workflows
   create one independent companion in an eligible desktop session while headless operation and
   startup readiness remain intact.
4. [Keep the menu honest through failures and server replacement](09-freshness-and-replacement.md).
   Blocked by **Show the live server in a C3-branded native menu**. The same companion remains
   responsive, clears unverified healthy status, recovers from transient errors, and never mixes
   different boots' status or versions. Automatic launch is not a logical prerequisite: this can
   be demonstrated through the internal companion entry point.
5. [Deliver the installed macOS tray and native acceptance evidence](10-installed-macos-acceptance.md).
   Blocked by **Launch one tray automatically with the desktop server** and **Keep the menu honest
   through failures and server replacement**. An installed SLS works outside the checkout with
   embedded artwork; native interaction/accessibility and the automated macOS path are verified.

```mermaid
flowchart LR
    F[06 Native feasibility] --> M[07 Live C3 menu]
    M --> A[08 Automatic launch]
    M --> R[09 Failure and replacement handling]
    A --> I[10 Installed macOS acceptance]
    R --> I
```

The first ticket is an explicit feasibility prerequisite from the spec, not a horizontal product
layer. The remaining tickets each deliver observable behavior through presentation, integration,
and tests. Do not split out separate "assets", "HTTP client", or "tests" tickets. There is no
justified broad prefactoring ticket: current discovery, HTTP, and readiness interfaces are usable.
Any minimal mechanical extraction needed for launch composition belongs at the start of the ticket
that consumes it, with existing behavior covered before adding the feature.

## Architecture for the proposed Rust route

This is the recommended plan being reviewed, not a claim that the native stack has been verified.
Ticket 06 must demonstrate the complete safe event path. A failure there blocks downstream native
work; a Swift target or Rust safety-policy change is not silently authorized by these drafts.

```mermaid
flowchart TB
    User[Existing sls commands] --> Server[sls server serve]
    Server --> Ready[Existing readiness announcement]
    Ready --> Launch[CLI desktop launch composition]
    Launch --> Child[Separate sls server tray process]
    Child --> Session[sls-tray session]
    Session --> Observe[Worker: discovery and public HTTP]
    Session --> Menu[Main thread: native C3 menu]
    Observe --> Shared[Existing loopback server]
    Observe -->|Immutable observations| Menu
```

### Responsibilities and dependency direction

- **Numerical engine:** no new responsibility or dependency.
- **Server library:** retains service ownership, registration, health, server information, jobs,
  and shutdown. It does not import AppKit or the proposed tray crate.
- **CLI composition:** owns the hidden companion entry point and the optional desktop launch tied
  to service startup. It supplies explicit paths, boot identity, executable location, captured
  session inputs, and diagnostics. UI initialization does not occur during ordinary command parsing.
- **New `sls-tray` crate:** contains the long-lived companion session, read-only server observation,
  owned companion lease, and native presentation. Keep portable orchestration buildable on Linux;
  gate native bindings and native implementation by target OS. It depends on existing shared
  discovery/HTTP contracts, not on `sls-cli`, avoiding a CLI/tray dependency cycle.
- **Native adapter:** owns status item/menu/image resources on the main thread. A worker performs
  bounded I/O and hands over immutable observations. Framework mutation stays in this owned OS
  resource adapter; it is not permission for mutable domain models or global registries.

Use a small public session-running contract, with real variation represented by narrow contracts
for observation/presentation/launch where needed. A recording presentation adapter for portable
session tests and an AppKit adapter implement the same contract. Do not publish getters or every
native sub-operation just to test them. Construction binds dependencies; `run`, observation,
presentation, and launch operations perform their own effects explicitly. Keep types below five
public behavioral methods and put public behavior in trait implementations.

### Existing code and important traps

- `crates/sls-cli/src/application.rs` dispatches `Action::Serve` and already implements discover-only
  `Action::ServerStatus`. The latter is prior art, not a command to spawn repeatedly from the tray.
- `crates/sls-server/src/discovery.rs` provides `Discovery::live_record`, `Registration::record`,
  `LocalService::connect`, and existing service/startup leases. `connect` can start the server;
  a tray refresh must not call it. `current` returns an error on absence, while `live_record`
  distinguishes normal absence from protocol/I/O failures.
- `crates/sls-server/src/service.rs` writes the readiness record, newline, and flush **before**
  entering its HTTP receive loop. An in-process synchronous health check from that write/flush
  callback can stall startup. Relay the announcement without waiting for desktop initialization
  or a health response. Prefer composing the existing writer/channel seam at the CLI; do not
  introduce an AppKit callback into server routing.
- If a `Write` adapter relays readiness, it is only a mechanical protocol adapter: forward bytes
  correctly, frame the one complete flushed record, and notify a worker. Actual launch and
  health-check behavior live outside `write`/`flush`. Preserve underlying stdout errors; keep
  optional desktop failures separate from fatal server startup failures.
- `crates/sls-server/src/lib.rs` already provides a proxy-disabled loopback HTTP client with bounded
  operations. `crates/sls-cli/src/client.rs` exposes `RemoteServer::info`, but the proposed tray
  crate cannot import the CLI. Reuse shared `HttpClient` directly; do not introduce a second
  HTTP stack or move presentation into the server just to share a tiny client wrapper.
- `mise.toml` explicitly enumerates crates for unit/integration/E2E stages. Merely adding a workspace
  member will not enroll its tests in all those stages. `--no-tests=fail` also means an empty
  target-gated suite needs deliberate handling. Workspace coverage already discovers all crates;
  native macOS code still needs its own real platform checks.

### Proposed defaults requiring agreement with this breakdown

These fill the spec's remaining operational details so a junior developer has a concrete starting
point. Ticket 06 must record any change needed by actual native feasibility.

- One companion per selected runtime in an eligible local macOS graphical session. Use an owned
  runtime-scoped lease distinct from `startup.lock` and `service.lock`; never unlink a live lock
  file as a way to acquire ownership.
- Each companion is bound to the server boot UUID supplied at launch. A replacement boot makes the
  old companion release its resources; the new server's launch creates the replacement companion.
  Allow bounded lease handoff so the new launch is not dropped while the old companion exits.
- The one version row reports the observed server's `server_version`, not the companion's build
  version. Require consistent boot identity across registration, readiness, and server information.
- Show green plus `Running` only after a complete valid observation. On an observation failure,
  show a neutral `Unknown` status and `Version unavailable`, retaining the cause in diagnostics.
  These are display defaults, not new user actions.
- Use one sequential observation worker, initially with a one-second pause after each completed
  observation. Do not accumulate overlapping timer requests. Invalidate healthy presentation after
  five seconds without a complete verified observation; native event-loop feasibility must include
  this invalidation while the menu is tracking. These are presentation freshness defaults, not
  changes to the HTTP client's existing per-request timeout.
- A timeout, malformed response, or unsupported protocol means unknown, not stopped. Confirm normal
  absence, refusal/stale registration, or replacement before exiting the old companion. The detailed
  transition table is in the failure/replacement ticket.
- Detect a genuine eligible graphical session; do not treat the absence of `DISPLAY` as proof that
  macOS is headless, or a terminal/SSH environment variable alone as proof that AppKit is available.
  Keep the platform eligibility query behind explicit behavior with captured inputs.
- No settings, quit command, login agent, public tray-launch requirement, new HTTP endpoint, or
  browser UI redesign. The hidden entry point is an implementation protocol for the companion.

## How to use each ticket

Each draft supplies: the end-to-end result, prerequisites, a small module/file map, numbered coding
steps, code to replace/remove, named regression cases, acceptance criteria, and final verification.
The proposed file names are concrete guidance; changing an internal split is acceptable when the
same responsibility and public behavior remain clear. A new library does not automatically justify
new interfaces or a broad rewrite.

For every implementation ticket, read CONTRIBUTING and the linked EO/Angry Tests documents first,
then run the complete local `mise run ci` after the final source/test/fixture/build/tooling edit.
Do not substitute one crate's tests or a hosted run for that gate. Report an actual failed stage or
host blocker. Review EO/Angry Tests independently. No production implementation or full CI run is
part of preparing these prose drafts.
