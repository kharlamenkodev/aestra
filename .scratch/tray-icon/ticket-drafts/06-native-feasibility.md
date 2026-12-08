# 06: Prove the complete native tray interaction without unsafe Rust

**What to build:** a disposable macOS experiment that opens the requested custom menu, shows a real
server's status/version, updates while the menu is open, and disappears when that server stops.
Use it to establish a viable implementation route before committing the product to native bindings.

**Blocked by:** None (can start immediately).

**Publication:** review draft; assign `Status: ready-for-agent` when approved and published.

Parent: [Tray specification](../spec.md). Architecture: [Draft implementation guide](README.md).

## Why this goes first

The selected layout needs a custom native view, not only standard text menu items. Existing research
found safe view-construction methods but also unsafe selector/delegate/timer methods. A static logo
window is not proof of the required dynamic interaction. This task must prove the whole path under
the existing Rust safety and EO rules. It is the spec's explicit feasibility gate, not permission to
start a Swift port or relax `unsafe_code = "forbid"`.

## Files and artifacts

| File or area                                                           | Work                                                                                                                                                                                                                                                                                      |
| ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `.scratch/tray-icon/spikes/safe-appkit/` — new disposable experiment   | Keep the isolated Cargo project, lockfile, minimal experiment source, and reproduction instructions here if retaining experiment code. Do not add it to the production workspace yet; keep its workspace membership explicit so Cargo does not accidentally inherit the parent workspace. |
| `.scratch/tray-icon/research/02-native-feasibility.md` — new report    | Record toolchain/SDK/binding versions, commands, observed behavior, launch handoff choice, minimum macOS evidence, and pass/blocker outcome. Include screenshots and links to artifacts.                                                                                                  |
| `.scratch/tray-icon/assets/sls-logo-c3-reference.png` — existing input | Use the selected symbol as reference; do not overwrite or regenerate the approved concept board.                                                                                                                                                                                          |
| `Cargo.toml`, `crates/sls-cli/`, `crates/sls-server/`                  | Inspect only in this ticket. Do not add product dependencies, CLI commands, or server hooks before feasibility is established.                                                                                                                                                            |

## Code and investigation steps

1. Obtain an actual macOS development/desktop session with the required SDK. Record whether the
   available environment supports real menu interaction. Linux-only reading/cross-compilation is
   useful evidence but cannot resolve this ticket's native acceptance criteria.
2. Start an isolated real SLS server through the existing executable. Capture its runtime directory
   and boot UUID; keep it separate from the developer's ordinary SLS service. Constructors bind
   paths and collaborators; explicit behavior starts the server and acquires native resources.
3. Build the minimum AppKit status item and menu using composed native views. Prove image, title,
   status text, green indicator, and a separate version row. Do not start with custom Objective-C
   subclasses if safe composition suffices. Temporary simplified artwork is acceptable in the
   experiment; final C3 exports belong to the production-menu ticket.
4. Put discovery and bounded HTTP on a worker; hand immutable observations to the main-thread
   native presenter. Prove wakeup, freshness invalidation, and changes while the menu is open,
   including menu-tracking run-loop behavior. Do not accidentally perform network I/O on the UI
   thread or rely on unsafe callback registration hidden by a local wrapper.
5. Stop the owned server and observe icon removal, worker termination, and native resource release.
   Do not use a menu quit command, kill an unrelated PID, or cancel Jobs to make the experiment end.
6. Demonstrate the proposed asynchronous readiness handoff in isolation. Inspect the existing
   writer protocol: a complete record, newline, flush, then HTTP serving. Pick the smallest
   composition that forwards readiness unchanged and schedules optional launch without blocking
   that receive loop. Record the chosen modules and ownership, including teardown on startup error.
7. Record the concrete decision: native bindings/versions, safe main-thread event path, minimum
   supported macOS evidence, session eligibility check, and how the companion can run from the
   installed executable without acquiring a server dependency on AppKit.

## Code to remove or avoid

- Remove experimental variants that are no longer used from the retained experiment; preserve
  failures as findings in the report rather than shipping multiple unused implementations.
- Do not add `allow(unsafe_code)`, first-party unsafe blocks/impls, blanket lint suppressions,
  runtime class inspection, global mutable callback registries, or constructors that start work.
- Do not copy documentation examples' `unwrap`, shared mutable state, or selector declarations as
  a framework exemption. A third-party dependency's internal unsafe code does not authorize SLS
  to write unsafe code.
- Do not change the parent specification or close existing Wayfinder decisions as a shortcut.

## Verification to perform

- Compile the complete experiment with the unsafe prohibition active; report real results and
  which APIs were exercised. An unused safe import does not demonstrate the required behavior.
- Use controlled local responses to force status change while the menu is tracking; observe that
  the UI remains responsive and does not keep a stale green indicator.
- Capture click/open/dismiss and stop/removal evidence on macOS. Check that the server remains
  healthy when the companion fails independently.
- Run the repository's complete final `mise run ci` after retained source/tooling edits, as required
  by project policy. Also run the isolated experiment's own build/check commands; repository CI
  does not discover an unregistered experiment automatically. Record host blockers explicitly.

## Acceptance criteria

- [ ] An actual macOS run demonstrates every interaction in **What to build**, with reproducible commands.
- [ ] The experiment and proposed product route preserve the existing unsafe and EO rules.
- [ ] The report identifies the exact safe event-delivery and ownership strategy needed by the next ticket.
- [ ] Readiness forwarding and optional launch do not block the server's HTTP startup.
- [ ] The report distinguishes native evidence from builds and headless checks.
- [ ] If no safe complete route works, report the exact blocker and leave downstream native tickets blocked. A Swift target or policy change requires an explicit decision before proceeding.
- [ ] Automated checks, native observations, and any unresolved rule conflicts are reported separately.
