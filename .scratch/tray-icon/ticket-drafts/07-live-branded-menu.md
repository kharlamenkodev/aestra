# 07: Show the live server in a C3-branded native menu

**What to build:** an internal companion invocation that connects to an already-running local SLS
server and shows a native menu with the selected C3 icon, "sls server", verified green `Running`
status, and the actual server version. Closing the menu leaves the server alone; normal server stop
removes the icon and ends the companion. This is a complete manual demonstration path, not the
final automatic launch experience.

**Blocked by:** 06 — Prove the complete native tray interaction without unsafe Rust.

**Publication:** review draft; assign `Status: ready-for-agent` when approved and published.

Parent: [Tray specification](../spec.md). Architecture: [Draft implementation guide](README.md).

## Architecture and responsibility

Add the proposed `sls-tray` library as the owner of the companion's observation/presentation session.
The CLI dispatches a hidden `sls server tray` operation on the companion's main thread. Pass the
selected runtime and expected boot UUID explicitly. This internal protocol does not create a new
user-facing launch requirement. The native session uses the event path proven by ticket 06.

The portable orchestration owns a single bounded observation worker and communicates through a
narrow presentation contract. The AppKit adapter owns native resources; a recording adapter allows
the same session behavior to be exercised with real local HTTP in headless tests. Do not expose
private parsers or native getters just to write tests.

## Files to add or change

| File                                                                                          | Work                                                                                                                                                                                                                |
| --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Cargo.toml`, `Cargo.lock`                                                                    | Add the workspace member and only the dependencies actually selected by feasibility. Keep workspace lints inherited.                                                                                                |
| `crates/sls-tray/Cargo.toml` — new                                                            | Declare the portable library and target-specific native dependencies. Linux builds must not require AppKit, GTK, or a webview.                                                                                      |
| `crates/sls-tray/src/lib.rs` — new                                                            | Export a small session-running trait and construction entry point; keep other implementation details private unless another real caller needs them.                                                                 |
| `crates/sls-tray/src/session.rs` — new                                                        | Compose worker, immutable observations, native presenter, stop handling, and owned cleanup.                                                                                                                         |
| `crates/sls-tray/src/presence.rs` — new                                                       | Read-only discovery plus health/server-information verification. Keep wire records separate from behavior-bearing objects.                                                                                          |
| `crates/sls-tray/src/native/mod.rs`, `crates/sls-tray/src/native/macos.rs` — new              | Isolate the proven native event loop and menu adapter behind macOS target selection.                                                                                                                                |
| `crates/sls-tray/assets/` — new                                                               | Add production artwork derived from C3: source vector geometry and supported transparent/template raster exports. Embed runtime assets so the application does not read the planning directory.                     |
| `crates/sls-cli/Cargo.toml`, `crates/sls-cli/src/lib.rs`, `crates/sls-cli/src/application.rs` | Add the tray dependency, hidden command parsing, typed invocation data, and mechanical dispatch to the session.                                                                                                     |
| `crates/sls-cli/tests/cli_contract.rs` and command tests in `src/lib.rs`                      | Cover hidden entry parsing, invalid identity/options, and preserved public command behavior.                                                                                                                        |
| `crates/sls-tray/tests/session.rs`, `crates/sls-tray/tests/support/mod.rs` — new              | Public-session tests using owned local HTTP fixtures and a recording presenter.                                                                                                                                     |
| `mise.toml`                                                                                   | Enroll new portable integration tests in the existing explicit crate list. Add unit-test participation only if the new crate actually has unit tests; do not create placeholder tests to satisfy `--no-tests=fail`. |

Proposed new file names are an implementation guide, not a reason to create empty modules. If a
small responsibility can remain local without obscuring ownership, keep the implementation compact.

Also update the root `README.md` workspace table when introducing the crate. If the CLI invocation
carries a typed `Uuid`, move its existing workspace UUID dependency from dev-only to normal
dependencies instead of adding another version. Keep broader documentation cleanup outside this
feature.

## Code to write, in order

1. Introduce the crate with target-specific native imports and inherited lints. Reuse shared
   `Discovery`, `Registration`, `ServiceRecord`, and `HttpClient`; the tray crate must not depend
   on the CLI or introduce a second HTTP stack. Run focused build checks while wiring the graph.
2. Add the hidden command with an explicit expected server UUID and selected runtime. Validate the
   command's transport inputs at the executable seam. Unsupported targets reject direct internal
   tray execution clearly; normal Linux commands keep working.
3. Implement an observation of the expected boot. Require valid registration, health readiness,
   matching server identity, and valid server information before producing a verified-ready
   presentation. Use server version rather than `env!("CARGO_PKG_VERSION")` for the displayed row.
   Never call `connect`, spawn `sls server status`, or run a POST during refresh.
4. Compose the long-lived session with a single worker. Deliver the complete ready observation
   together rather than setting green first and filling in version later. Provide basic honest
   unknown/absence behavior from the start; ticket 09 completes adversarial recovery/freshness.
5. Reconstruct the approved C3 geometry as clean production artwork: four staggered rounded tiles,
   plus the heavy angular wordmark where the full logo is used. Do not trace the editorial caption,
   background, or preview strips into a product icon. Do not invent a font family name. The compact
   menu bar item uses the symbol; the menu header keeps the explicit text "sls server".
6. Create the native status item with an attached menu: large symbol, title, second-line dot/status,
   separator, and one version row. Let macOS place/dismiss the menu. Use monochrome template
   rendering for the menu bar and readable native colors/typography for status information.
7. Keep HTTP on the worker, including when the menu is open. Handle normal service disappearance
   by releasing the item and ending the session. Keep OS resources alive for the necessary lifetime
   and release them explicitly through ownership; do not leave a worker running after the UI exits.

## Code to remove or avoid

- Replace experiment-only hardcoded versions, placeholder icons, and fixed green status with the
  real observation and embedded C3 assets. Do not copy the disposable experiment wholesale.
- Do not alter or remove `RemoteServer`, CLI JSON status output, health routes, shutdown behavior,
  browser UI assets, or numerical modules. There is no obsolete production tray implementation.
- Do not add settings, quit/update commands, a new public status endpoint, native getters for tests,
  global callback registries, or a mandatory desktop dependency in `sls-server`.

## Tests and observations

Add public-session regression cases with verb-led names, one assertion expression, and useful
diagnostics. Use real local responses and the recording presentation adapter, not native-call mocks:

- `presents_the_verified_servers_version`: use a distinctive remote version different from the
  fixture/build version and observe the ready menu presentation.
- `refuses_to_present_a_different_boot_as_running`: registration/health identity differs from the
  expected UUID; no verified-ready presentation is emitted.
- `leaves_an_absent_server_stopped`: the session does not create registration or start a service.
- `removes_the_presentation_after_normal_server_stop`: observe presenter release and session exit
  after an owned server stops, rather than only asserting that a method returned without error.
- Command regression checks cover hidden parsing and preserved help/version/status behavior. Avoid
  a new public command solely for test inspection.

On macOS, click the real icon and inspect title, status, version, C3 geometry, light/dark appearance,
and removal on server stop. A headless recording adapter is not evidence that AppKit drew the menu.

## Acceptance criteria and final checks

- [ ] A developer can run the hidden companion against an isolated existing server and demonstrate the complete menu.
- [ ] C3 assets are embedded, clean of presentation-board artifacts, and readable at actual native icon size.
- [ ] `Running` and the version come from a consistent verified server observation.
- [ ] Closing/dismissing the menu leaves the server and Jobs alive; normal server stop removes the icon.
- [ ] No server startup, Project selection, Job operation, or Result access occurs during observation.
- [ ] Linux workspace checks do not require native desktop libraries, and new substantive tests actually run in the configured stages.
- [ ] Final `mise run ci` passes after the last source/asset/test/build/tooling edit; macOS native evidence and EO/Angry Tests review are recorded separately.
