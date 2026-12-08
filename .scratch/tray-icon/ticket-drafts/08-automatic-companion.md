# 08: Launch one tray automatically with the desktop server

**What to build:** existing SLS server-start workflows automatically produce one C3 tray in an
eligible macOS desktop session. The tray survives the launching CLI/browser client, follows the
shared server's lifetime, and cannot make server startup fail. Headless workflows initialize no UI.

**Blocked by:** 07 — Show the live server in a C3-branded native menu.

**Publication:** review draft; assign `Status: ready-for-agent` when approved and published.

Parent: [Tray specification](../spec.md). Architecture: [Draft implementation guide](README.md).

## Architecture and startup ordering

Keep launch composition in the executable layer. The server library already publishes readiness
through `Service::serve`'s writer; it flushes before entering the HTTP receive loop. Use the strategy
demonstrated by ticket 06 to relay that announcement to an independently scheduled launch operation.
It must neither wait for GUI initialization nor synchronously probe HTTP from `write`/`flush`.

The companion is another process of the installed executable, not the CLI client's thread and not
an AppKit event loop inside the HTTP server. Its runtime-scoped lease is independent of the existing
startup/service leases. Repeated clients and redundant companion attempts must not yield two icons.

## Files to add or change

| File                                                                             | Work                                                                                                                                                                   |
| -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/sls-cli/src/application.rs`                                              | Compose automatic desktop attachment in `Action::Serve`; retain the ordinary readiness and service result contracts.                                                   |
| `crates/sls-cli/src/desktop.rs` — new                                            | Own the optional launch/session-eligibility composition and diagnostics, using the readiness strategy established by feasibility.                                      |
| `crates/sls-cli/src/readiness.rs` — new if relay strategy is selected            | A mechanical writer/channel adapter only: preserve partial-write/flush semantics and notify after a complete announcement. It does not contain GUI or network work.    |
| `crates/sls-cli/src/lib.rs`, `crates/sls-cli/src/main.rs`                        | Declare the composition modules; capture any new genuine environment/session inputs at the executable seam. Preserve the information-only early exit for help/version. |
| `crates/sls-tray/src/lease.rs` — new                                             | Own the companion-specific lease and boot association, including duplicate handling and bounded old-to-new boot handoff.                                               |
| `crates/sls-tray/src/session.rs`, `crates/sls-tray/src/native/macos.rs`          | Hold the lease through native resource lifetime; refuse duplicate activation and release on normal stop.                                                               |
| `crates/sls-cli/tests/application.rs`                                            | Extend existing application exercises for optional launch failure and unchanged readiness/service behavior.                                                            |
| `crates/sls-cli/tests/e2e/tray.rs`, `crates/sls-cli/tests/support/tray.rs` — new | Real executable lifecycle observations and owned companion cleanup. Register the E2E module in `tests/e2e/main.rs`.                                                    |
| `crates/sls-tray/tests/session.rs`, support fixtures                             | Exercise duplicate activation/lease release through session behavior with real file leases.                                                                            |
| `docs/build-and-run.md`, `docs/development.md`                                   | Explain automatic appearance and headless eligibility without introducing a public manual-tray prerequisite.                                                           |

`crates/sls-server/src/service.rs` and `discovery.rs` are reference points. The preferred composition
does not modify them. If feasibility proves a small neutral startup notification extension is
necessary, state its compatibility contract and tests before editing; do not add a native dependency
or smuggle desktop decisions into server routing.

## Code to write, in order

1. Implement positive desktop-session eligibility using the platform mechanism proven in ticket 06.
   Capture environment inputs at the executable seam and keep the query explicit. Linux and genuine
   headless sessions select behavior that runs the service without touching native UI. Do not use
   missing `DISPLAY` as a macOS detection algorithm or treat an SSH variable as the entire policy.
2. Bind the optional launcher before serving; launch only after the actual ready announcement.
   Forward stdout bytes and flush behavior unchanged. If using the relay, frame partial writes
   correctly, notify once for the complete announcement, and let the existing HTTP loop proceed
   immediately. Tear down the waiting launch resource if startup fails before readiness.
3. Start the companion with an argument vector containing the expected UUID and runtime location.
   Use the known executable path, never a shell string. Detach child stdin/stdout from the client
   and server-readiness pipe; route diagnostics deliberately. The companion must not keep those
   pipes open after the originating client exits or inherit server/startup lease ownership.
4. Handle child creation, native startup, and eligibility failures as optional desktop failures:
   retain an observable diagnostic and continue serving. Preserve fatal errors from actual server
   startup/stdout publication. Do not turn every error into success with `let _ = ...`.
5. Acquire the tray lease before activating native UI. Record enough boot association to recognize
   a redundant launch versus a handoff from a stopped boot. A redundant same-boot launch exits
   successfully without creating another icon; a replacement launch can await release within a
   bounded handoff. File existence alone is not lease ownership. Do not unlink held lock files.
6. Keep the companion independent of client lifetime. On server stop it releases UI and lease,
   exits, and is reaped by the owner where applicable. Do not tie menu dismissal to server shutdown
   or introduce a background login service/automatic crash-restart supervisor.

## Code to remove or replace

- Replace the direct `Action::Serve` composition only to the extent needed for optional launch;
  preserve `HttpService::with_port`, the same runtime/home inputs, and the service result.
- Remove any product dependency on a manually invoked tray command for normal user workflows.
  Keep the hidden entry point because the launcher uses it.
- Do not replace shared-server discovery, move `LocalService` into the tray, delete existing startup
  leases, or let companion code acquire/hold the server's service lease.
- Do not add a public test-helper executable override or shell-command environment variable. Use
  injected contractual launch collaborators in application tests and owned child processes in E2E.

## Tests to add or strengthen

Reuse existing process ownership, isolated runtime directories, and explicit shutdown support:

- `announces_server_readiness_before_desktop_initialization_finishes`: make the desktop launcher
  wait on a fixture-owned event; the real service must answer health before that event is released.
  This distinguishes asynchronous launch from a startup deadlock.
- `keeps_the_server_available_when_desktop_launch_fails`: inject a failing launch collaborator;
  verify the server remains reachable and can shut down through the normal API. Do not assert
  incidental log wording as the feature contract.
- `keeps_one_companion_for_concurrent_client_startup`: exercise multiple real clients using one
  isolated runtime and observe a single session/lease activation; use native acceptance to verify
  actual icon count on macOS.
- `keeps_the_companion_after_the_starting_client_exits`: first client terminates; the owned server
  and companion remain until an explicit normal server stop.
- `releases_the_companion_after_server_shutdown`: observe companion completion and lease reuse,
  not merely absence of a PID file. Keep cleanup bound to owned resources to avoid PID-reuse races.
- `does_not_initialize_a_desktop_in_a_headless_session`: verify existing help/version/status and
  headless startup remain usable. GUI tests run only in a genuinely suitable desktop environment;
  a skipped native check is not recorded as native acceptance.
- If a relay is introduced, add narrowly focused public `Write` contract regressions for partial
  writes, the complete flushed record, and propagated stdout failures. These are justified protocol
  risks; do not mirror every private buffer operation.

## Acceptance criteria and final checks

- [ ] Existing desktop startup creates one tray automatically after server readiness.
- [ ] Neither native initialization nor HTTP probing blocks readiness or the server receive loop.
- [ ] Duplicate launches, failed startup, and normal shutdown release only their owned resources.
- [ ] Client exit does not remove a live server's tray or cancel its Jobs.
- [ ] Optional tray failure leaves the server usable with an observable cause; actual server failures remain failures.
- [ ] Headless execution and non-macOS builds remain usable without UI initialization.
- [ ] Final local `mise run ci`, separate native lifecycle observations, and EO/Angry Tests review are reported.
