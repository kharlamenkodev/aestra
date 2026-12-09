# Ticket 08 implementation handoff: automatic desktop companion

Status: **implemented and verified headless on the Linux dev host (2026-12-09);
the macOS native lifecycle run remains host-blocked and is recorded as a
manual Mac step. Nothing is committed; the parent orchestrator commits after
independent review.**

Ticket: [08 — Launch one tray automatically with the desktop server](issues/08-automatic-companion.md).
Route: the readiness relay + companion composition demonstrated by
[ticket 06](research/02-native-feasibility.md), extending the ticket-07
`sls-tray` crate.

## What was built

- **Readiness relay (`crates/sls-cli/src/readiness.rs`, new)** — the
  mechanical `Write` adapter from the ticket-06 spike, productionized:
  `ReadinessRelay<Inner, Listener>` forwards every byte and every flush to
  the wrapped writer unchanged, frames the one complete flushed record
  (newline-terminated), and calls `Announce::announced` only after a
  successful inner flush of the complete record. No GUI or network work
  inside `write`/`flush`. Five unit tests pin the public `Write` contract:
  bytes forwarded unchanged, every flush forwarded, only the complete
  flushed record announced (a partial record flushed early is not
  announced), and write/flush failures of the wrapped stream propagated
  (never a fabricated readiness).
- **Desktop launch composition (`crates/sls-cli/src/desktop.rs`, new)** —
  - `Desktop` trait (`serve(&self, service: &dyn Service, readiness: &mut
    dyn Write)`); `Headless` passes through to `Service::serve` untouched —
    non-macOS builds and headless sessions initialize no UI.
  - `Eligibility` trait + `MacosSession` (macOS-gated): the positive
    platform query `CGSessionCopyCurrentDictionary().is_some()`
    (objc2-core-graphics `CGSession` feature, safe API) — a window-server
    session dictionary exists only inside a genuine graphical login
    session. No `DISPLAY` heuristic, no SSH variable as policy. An
    eligibility-query error is reported as a diagnostic and the server
    serves headless.
  - `Launch` trait + `CompanionLaunch`: spawns the known executable path
    (never a shell string) as `sls server tray <uuid>` with the announced
    boot UUID parsed from the readiness record, `SLS_RUNTIME_DIR` set
    explicitly, `stdin(null)`/`stdout(null)` (the child never keeps the
    client or readiness pipes open), `stderr(inherit)` (deliberate
    diagnostics routing into the same server log), `process_group(0)`, and
    a named reaper thread so an exited companion never lingers as a zombie.
    Nothing waits for the companion's UI; std file descriptors are
    CLOEXEC, so no server/startup lease ownership is inherited.
  - `Companion<S, L>` (the eligible-session `Desktop`): spawns one named
    launch worker *before* serving; serves through `ReadinessRelay`, whose
    listener does a non-blocking `try_send` of the complete announcement
    (capacity 1 — notify once); the worker performs the launch off the
    serving thread. If startup fails before readiness, the relay's drop
    disconnects the channel and the worker exits without launching (join
    on every path — the waiting launch is torn down on startup failure).
    A launch failure after a successful serve is reported to the
    diagnostics boundary and does **not** change the serve result; genuine
    server/stdout failures keep their fatal path.
- **CLI wiring** — `Application` gained a `desktop: Box<dyn Desktop>`
  collaborator (constructors bind only); `Action::Serve` now composes
  `HttpService::with_port` (unchanged inputs: runtime, `SLS_PORT`,
  `StaticAssets`, home) and serves through the injected desktop
  attachment. `main.rs` composes `Companion::new(MacosSession,
  CompanionLaunch::new(runtime, executable), stderr diagnostics)` on macOS
  and `Headless` elsewhere; the help/version information early exit is
  untouched (no desktop or runtime work happens before it). New public
  exports: `Desktop`, `Headless`, `Companion`, `CompanionLaunch`,
  `Eligibility`, `Launch`, and (macOS only) `MacosSession`; `Announce` and
  `ReadinessRelay` stayed crate-internal (review correction). `sls-cli/Cargo.toml` gained the macOS-target-gated
  `objc2-core-graphics = { version = "0.3", features = ["CGSession"] }`.
  `RemoteServer`, CLI JSON status output, health routes, shutdown
  behavior, browser assets, `sls-server` (`service.rs`, `discovery.rs`)
  and numerical modules are untouched — no server-library change was
  needed; the existing writer seam sufficed.
- **Companion lease (`crates/sls-tray/src/lease.rs`, new)** — a
  runtime-scoped `tray.lock` distinct from `startup.lock`/`service.lock`.
  `CompanionLease::new(runtime, expected).acquire()`:
  - free lock → acquire, record the expected boot UUID into the file,
    return `Activation::Owned(Lease)`;
  - held lock + recorded boot == expected → `Activation::Redundant`
    (a duplicate launch for the boot already presented);
  - held lock + different/unreadable boot → bounded handoff (10 s
    deadline, 50 ms attempts) awaiting the replaced companion's release,
    then acquire and record the new boot; timeout is an error.
  `Lease` unlocks deterministically on drop (explicit `Drop`); the lock
  file is never unlinked — existence alone is not ownership, the held lock
  is. File existence, not PID files, is the observation surface.
- **Session/native integration** — `sls_tray` exports
  `Activation`/`CompanionLease`/`Lease`; the macOS `Companion::run` now
  acquires the lease **before** any native resource, returns success
  immediately on `Redundant` (no second icon), and holds the lease through
  the presentation's release on normal stop (dropped only after the worker
  joined and the `MainThreadBound` presentation was released). The
  portable `Session` contract is unchanged.
- **Tests**
  - `crates/sls-cli/src/readiness.rs` unit tests (5): partial writes,
    complete flushed record, per-flush forwarding, propagated write and
    flush failures.
  - `crates/sls-cli/tests/application.rs`: the nine existing
    `Application::new` call sites now pass `Box::new(Headless)`;
    new desktop-launch exercises against a **real** `HttpService` composed
    through `Companion` with contractual fixture launchers (no process
    overrides, no shell variables): `announces_server_readiness_before_desktop_initialization_finishes`
    (the launcher blocks on a fixture-owned event after announcing its
    start; the real service answers `GET /v1/health` with 200 while the
    launcher is still blocked — a synchronous launch inside `flush` would
    deadlock/fail this), `keeps_the_server_available_when_desktop_launch_fails`
    (failing launcher; health 200 observed *after* the failure event; the
    serve loop's own result must stay `Ok` and shutdown returns 202
    structurally), and `keeps_a_diagnostic_when_desktop_launch_fails`
    (the diagnostics stream is non-empty; wording is not asserted).
  - `crates/sls-tray/tests/session.rs` + support: real file leases —
    `refuses_a_duplicate_activation_for_the_same_boot`
    (`["owned", "redundant"]`), `reacquires_the_lease_after_a_normal_release`,
    `hands_the_lease_to_a_replacement_boot_within_the_bound` (threaded
    replacement acquires after the first lease drops),
    `keeps_the_lease_file_after_release` (never unlink).
  - `crates/sls-cli/tests/e2e/tray.rs` + `tests/support/tray.rs` (new,
    registered in `tests/e2e/main.rs`): real-executable lifecycle with
    owned `sls ui`/`sls server shutdown` child processes, isolated
    runtimes, stubbed browser, and lease observation by probe-locking
    `tray.lock` (no PID-name matching, no `let _ =` on child lifecycles).
    Portable: `initializes_a_desktop_companion_only_in_an_eligible_session`
    (the lease appears iff the same public eligibility query the product
    uses says eligible; on this headless host it asserts **no** companion
    and a usable server). macOS-gated: `keeps_one_companion_for_concurrent_client_startup`
    (3 overlapping clients → the held lease records the live boot UUID;
    actual icon count is the native manual step),
    `keeps_the_companion_after_the_starting_client_exits`, and
    `releases_the_companion_after_server_shutdown` (lease becomes
    acquirable again after `sls server shutdown` — lease reuse, not a PID
    file). Each early-returns with an explicit skip message when the macOS
    host has no eligible desktop session; a skipped native check is not
    recorded as native acceptance.
- **Docs** — `docs/build-and-run.md` gained a "Menu bar companion (macOS)"
  section (automatic appearance, one icon per server, disappears on stop,
  optional failure keeps the server usable, headless sessions unchanged —
  no manual tray command introduced); `docs/development.md` gained a
  "Menu bar companion verification" subsection splitting headless vs
  native verification.

## Verified (headless, this Linux host)

- `cargo check --workspace --all-targets --all-features --locked`: pass.
- `cargo clippy --target aarch64-apple-darwin -p sls-tray -p sls-cli
  --all-targets -- -D warnings`: pass — the macOS-gated session query,
  lease integration, and macOS e2e tests compile (type-check only; no
  link, no GUI).
- `cargo nextest run -p sls-cli --lib`: 65/65 (includes the 5 relay tests).
- `cargo nextest run -p sls-cli -E 'binary(application)'`: 79/79,
  including the three new desktop-launch exercises.
- `cargo nextest run -p sls-tray`: 10/10, including the four lease tests.
- `cargo nextest run -p sls-cli --test e2e -E 'test(companion) or
  test(desktop)'`: `initializes_a_desktop_companion_only_in_an_eligible_session`
  passes on this headless host (server usable, no companion lease).
- **Final `mise run ci`: PASS — 23/23 stages** (run by the parent orchestrator
  after `cargo fmt --all` fixed rustfmt drift left by the interrupted
  implementer run). `test:e2e` 296s, `test:ui-e2e` 166s, `coverage` 41s,
  `test:integration` 160s, `fmt:check` 240s.

## Blocked (host limitations, honestly stated)

- **No macOS GUI run was possible.** The eligible-session automatic
  launch, actual single icon in the menu bar, companion survival past the
  client, icon removal on shutdown, and the three macOS-gated e2e tests
  executing their assertions (they skip on headless hosts) are **not**
  verified. Manual Mac step: in a real desktop session,
  1. `cargo clippy -p sls-tray -p sls-cli --all-targets -- -D warnings`
     (links AppKit for real);
  2. `export SLS_RUNTIME_DIR="$(mktemp -d)"; sls ui` — expect one C3 icon
     in the menu bar within ~2 s of the browser opening;
  3. run `sls ui` again (and concurrently) — still exactly one icon;
     `$SLS_RUNTIME_DIR/tray.lock` contains the live `server_id`;
  4. close the client terminal — icon and server remain;
  5. `sls server shutdown` — the icon disappears and the companion exits
     within ~2 s; `cargo nextest run -p sls-cli --test e2e -E
     'binary(e2e) and test(companion)'` executes the native lifecycle
     assertions;
  6. over SSH into the same Mac (no GUI session) — server starts, no icon,
     no `tray.lock`.

## Deviations from the ticket's proposed file map

- None in file layout: `desktop.rs`, `readiness.rs`, `lease.rs`,
  `e2e/tray.rs`, `support/tray.rs` all exist as proposed;
  `service.rs`/`discovery.rs` are unmodified (the writer seam sufficed, so
  no neutral notification extension was needed).
- The lease tests exercise the public `CompanionLease`/`Activation`
  contract directly with real file leases rather than through a portable
  session wrapper: the lease-then-present composition lives in the
  macOS-gated `Companion::run` (the lease must span the main-thread native
  lifetime, which the portable `Session` does not own), and a portable
  wrapper used only by tests would be production dead code. Session-level
  duplicate behavior on a real desktop is covered by the macOS e2e tests
  and the manual step.
- The ticket's `does_not_initialize_a_desktop_in_a_headless_session` is
  implemented as `initializes_a_desktop_companion_only_in_an_eligible_session`:
  the same observation, but asserting the eligibility-consistent behavior
  in both directions so the test also stays honest on an eligible
  developer Mac (where a hardcoded "no companion" assertion would fail).
  Existing help/version/status contract tests are unchanged and pass.
- `support/mod.rs` gained `pub(super)` on `Process::with_path` (reused by
  the tray fixtures) — no behavioral change; the tray support lives in
  `support/tray.rs` mounted only by the e2e binary, so the smoke binary's
  dead-code surface is untouched.
- `mise.toml` unchanged: all new tests join existing enrolled targets
  (sls-cli lib/application/e2e, sls-tray integration), so no stage edits
  were needed.

## EO / Angry Tests self-review notes

- Constructors bind only (`Companion::new`, `CompanionLaunch::new`,
  `CompanionLease::new`, `ReadinessRelay::new`, fixture constructors);
  effects (eligibility query, thread spawn, child spawn, file locking,
  native acquisition) happen in `serve`/`launched`/`acquire`/`run`. No
  global registries; one sequential observation worker (unchanged) plus
  one launch worker per serve; no `unwrap`/`expect` in production paths;
  no getters added for tests (the relay's tests observe through a
  test-owned shared `Write` recorder; the spike's `into_inner` was
  deleted in review).
- Production `let _ =` swallows, each deliberate and commented: the relay
  listener's notify-once `try_send` (worker death surfaces at the join);
  the reaper thread's `child.wait()` (a failed reap leaves only a zombie,
  never a fabricated status); and `Lease::drop`'s advisory `unlock` (a
  failed unlock cannot be acted on during drop, and the lock file is
  never unlinked, so existence stays honest). Launch/eligibility/
  scheduling failures become diagnostics; server/stdout failures stay
  fatal.
- Each test asserts exactly one outcome expression with a diagnostic
  message (the review's first pass found multi-assertion tests in
  `desktop.rs`; they were split so each test owns its fixture and asserts
  one thing); synchronization is event-based (channels, probe-locks,
  bounded deadline polls for state changes); fixtures own tempdirs,
  listeners, threads, and child processes with deterministic cleanup; no
  mock frameworks, no log-wording assertions in behavioral tests (the
  desktop unit tests pin exact diagnostic lines because the diagnostics
  boundary is the specified observation surface), no Internet.

## Review corrections applied (2026-12-09, HOLD response)

An independent review returned HOLD; the findings below are fixed in the
same uncommitted working tree. `Announce` and `ReadinessRelay` are no
longer re-exported from `lib.rs` (they are `pub(crate)` in the private
`readiness` module); the public surface keeps `Desktop`, `Headless`,
`Companion`, `CompanionLaunch`, `Eligibility`, `Launch`, and (macOS)
`MacosSession`.

- **Spec Major 1 — spawn failure aborted server startup.** `Companion::serve`
  no longer propagates the launch-worker `Builder::spawn` failure: on spawn
  error it reports one best-effort diagnostic (`sls tray: cannot schedule
  the desktop launch: …`) and falls back to a headless `service.serve`
  through the explicit `serve_without_launch` composition, mirroring the
  ineligible branch. std spawn failure cannot be forced deterministically,
  and the spawn-failure branch is a trivial delegation to
  `serve_without_launch` — not a live-branch test — so the delegation
  target is pinned by three dedicated unit tests
  (`serves_headless_when_the_launch_cannot_be_scheduled`,
  `serves_exactly_once_when_the_launch_cannot_be_scheduled`,
  `diagnoses_the_scheduling_failure`). Fourteen unit tests in `desktop.rs`,
  each with exactly one assertion, cover the composition contract:
  eligibility-error → headless serve, exactly-once serve, no launch, one
  diagnostic; launch failure after a successful serve → serve stays `Ok`
  + one diagnostic; server failure + launch failure → the *server's*
  failure is returned and the launch failure is still diagnosed; panicked
  launch worker → serve result governs + one diagnostic (deliberate
  decision: a worker panic is a desktop-side failure, reported
  best-effort, never surfaced as a serve error after the server ran);
  broken diagnostics stream never preempts or falsifies the serve.
- **Spec Minor 1 — launch diagnostic dropped when the server also failed.**
  Both `(Ok, Err)` and `(Err, Err)` arms now report the launch cause
  best-effort before returning; the server result still governs.
- **Spec Minor 2 — eligibility diagnostic could preempt startup.** All
  diagnostics are best-effort (`Companion::diagnose` swallows report
  failures deliberately); an eligibility-query error reports and continues
  headless.
- **Spec Minor 3 — same-boot duplicate race.** On a held lock with
  unreadable/empty content, `CompanionLease::acquire` now re-reads the
  lease within a short bound (`RECORD_WAIT` 500 ms, `RECORD_PAUSE` 10 ms)
  before deciding a handoff, closing the owner's `try_lock`-to-`owned`
  write window; a record matching the expected boot still answers
  `Redundant`, a different record goes straight to handoff, and a held
  lock file is still never unlinked.
- **Spec Minor 4 — named test deviation.** Confirmed recorded: the
  ticket's `does_not_initialize_a_desktop_in_a_headless_session` is
  implemented as `initializes_a_desktop_companion_only_in_an_eligible_session`,
  asserting eligibility-consistent behavior in both directions (see
  "Deviations" above); no functional change.
- **Spec Minor 5 — report `let _ =` honesty.** Corrected: the report had
  claimed the only production `let _ =` was the relay `try_send`; the
  reaper's `child.wait()` (`desktop.rs`) and `Lease::drop`'s `unlock`
  (`lease.rs`) also swallow deliberately. All three are now annotated
  with justifying comments in code and the EO self-review above.
- **Standards Minor 1 — `into_inner` getter for tests.** Deleted from
  `ReadinessRelay`; the relay tests observe through a test-owned shared
  `Write` adapter (`SharedSink` holding `Rc<RefCell<…>>` clones). No
  `#[cfg(test)]` production path.
- **Standards Minor 2 — unnecessary public API.** `Announce` and
  `ReadinessRelay` are `pub(crate)` and unexported from `lib.rs`.
- **Standards Minor 3 — handoff test did not prove contention.** The
  replacement thread now probe-locks `tray.lock` before signaling: if the
  lease is free it fails the exercise, so the subsequent `acquire` must
  genuinely take the bounded handoff path (a broken `handoff` that errors
  on `WouldBlock` now fails the test instead of passing on a free lock).
- **Standards Minor 4 — readiness-ordering test could hang.** The
  composed-serve observer now posts `/v1/server/shutdown` even when the
  observation fails (shutdown result combined after the observation
  result), and `GatedDesktopLaunch` holds a `ReleaseOnDrop` guard so the
  gated launch worker is released however the observation ends; a
  regression now fails the test cleanly instead of hanging the suite.

Targeted verification after corrections (full `mise run ci` is the
parent's gate): `cargo check --workspace --all-targets --all-features
--locked` pass; `cargo clippy --target aarch64-apple-darwin -p sls-cli
-p sls-tray --all-targets -- -D warnings` pass; `cargo nextest run
-p sls-cli --lib` 79/79 (65 pre-existing + 14 single-assertion
desktop-composition tests); `cargo nextest run -p sls-tray` 10/10
(handoff now contention-proving); desktop-launch exercises in the
`application` binary (29/29 selected) pass; `cargo fmt --all` clean;
`mise run lint:spelling` pass.

Re-review follow-up (2026-12-09): the re-review's remaining Standards
blocker — multi-assertion unit tests in `desktop.rs` — was fixed by
splitting them into one-assertion tests as listed above; the report's
"one assertion expression" claim now holds and is stated accurately in
the EO self-review. Residual risk, restated honestly: the handoff
determinism relies on the real 10 s bounded handoff in a threaded
exercise (contention is proven by the probe lock, but the replacement
observes the release via the same file-lock semantics the product uses);
and the spawn-failure branch remains a trivial delegation to
`serve_without_launch`, pinned by delegation-target tests rather than a
live forced spawn failure, which std does not allow to be forced
deterministically.

## Exact added files

- `crates/sls-cli/src/desktop.rs`
- `crates/sls-cli/src/readiness.rs`
- `crates/sls-cli/tests/e2e/tray.rs`
- `crates/sls-cli/tests/support/tray.rs`
- `crates/sls-tray/src/lease.rs`
- `.scratch/tray-icon/08-implementation-report.md` (this report)

Modified: `Cargo.lock`, `crates/sls-cli/Cargo.toml`,
`crates/sls-cli/src/{lib.rs,main.rs,application.rs}`,
`crates/sls-cli/tests/{application.rs,project.rs,e2e/main.rs,support/mod.rs}`,
`crates/sls-tray/src/{lib.rs,native/macos.rs}`,
`crates/sls-tray/tests/{session.rs,support/mod.rs}`,
`docs/build-and-run.md`, `docs/development.md`. `sls-server`, `RemoteServer`,
CLI JSON status output, health routes, shutdown behavior, browser UI
assets, numerical modules, `deny.toml`, `mise.toml`, and the lint policy
are untouched. Nothing was committed.
