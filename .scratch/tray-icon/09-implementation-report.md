# Ticket 09 implementation handoff: honest tray through failures and replacement

Status: **implemented and verified headless on the Linux dev host (2026-12-09);
the macOS native tracking-mode run remains host-blocked and is recorded as a
manual Mac step. Nothing is committed; the parent orchestrator commits after
independent review.**

Ticket: [09 — Keep the menu honest through failures and server replacement](issues/09-freshness-and-replacement.md).
Route: extends the ticket-07/08 `sls-tray` crate (safe objc2-app-kit + dispatch2
`MainThreadBound` path) and the `sls-cli` companion composition.

## What was built

### `crates/sls-tray/src/presence.rs` (rewritten)

- `Presence` now owns its runtime `PathBuf` (no lifetime; the session's
  observation worker is a scoped thread) and performs full boot-consistent
  verification per observation:
  1. Registration `record()` read — existing discovery error categories
     preserved (`RecordError::Io/Json/Unsupported`); only a missing file is
     confirmed absence → `Stopped`; other record failures → `Unknown`
     (cause `Registration`).
  2. Registration boot ≠ expected → `Stopped` (replacement boot).
  3. Typed health probe (`HealthWire { status, server_id }` decoded at the
     wire seam): an explicit `ConnectionRefused` (matched on the typed
     `ureq::Error::Io` kind, never on formatted strings) → `Stopped`;
     transport errors, non-200, malformed body, or not-ready → `Unknown`
     (cause `Health`); health identity ≠ expected → `disagreement()`.
  4. Registration is re-read after health and again before publishing
     readiness, so a replacement published mid-observation ends the session
     as `Stopped` even when a stale in-flight response later completes.
  5. Typed server-information probe (`InformationWire { server_id,
     server_version, api_major, state }`): transport/non-200/malformed/
     unsupported `api_major`/non-ready `state`/empty version → `Unknown`
     (cause `Information`); identity ≠ expected → `disagreement()`.
  6. Only then `Running { version }` with the **observed server's**
     `server_version`.
- `disagreement()` implements the ticket's race rule: an identity mismatch
  between health/server-information and the expected boot re-reads the current
  registration — a replacement/absent registration → `Stopped`; the expected
  boot still registered → `Unknown` (cause `Identity`, an unresolved
  transient race, session kept). Never filled with local values.
- `Observation::Unknown` gained a typed `Cause` (`Registration`, `Health`,
  `Information`, `Identity`, `Freshness`) plus a retained `detail` string for
  diagnostics — semantic cause categories without unspecified-wording
  dependence. Wire records stay private at the seam; observations remain
  immutable and whole.

### `crates/sls-tray/src/session.rs` (rewritten)

- One sequential observation producer inside `std::thread::scope`; each
  observation carries a monotonically increasing sequence number and the
  delivery loop ignores any sequence not newer than the last delivered one
  (obsolete worker messages cannot re-green or resurrect a stopped session).
- Bounded, non-overlapping cadence: the producer pauses `pause` after each
  completed observation and never issues overlapping probes; default 1 s.
- Freshness invalidation: the delivery loop uses `recv_timeout(fresh)`; when
  no complete observation arrives within the supplied window (default 5 s)
  it presents one `Unknown { cause: Freshness, .. }` and keeps observing —
  invalidation does not wait for another worker message even while a probe
  is delayed. Consecutive duplicate presentations are collapsed so the
  presentation boundary sees only real transitions.
- Stop/replacement: `Stopped` is presented exactly once and ends the session
  with `Ok`; a worker that ends without a stop decision is an error.
- Cancellation: public `Cancellation` token; `Run::run` delegates to
  `RunUntil::run_until(&Cancellation)` with a fresh token. On cancellation
  the producer exits its pause promptly, the scope completes owned threads,
  and `run_until` returns `Ok`. The internal stop token never cancels the
  caller's token.
- `Session::new(server, presenter, pause, fresh)` — both durations supplied
  by the composer, so tests drive timing with fixture-controlled durations
  and channels rather than sleeps.

### `crates/sls-tray/src/native/macos.rs`

- `Companion::run` passes `FRESHNESS` (5 s) to the session and owns a
  `Cancellation`: the worker runs `run_until`; when `NSApplication::run`
  returns (normal stop presentation, which is delivered through the
  ticket-06 `DispatchQueue::main().exec_async` path and therefore also while
  the menu is tracking), the main thread cancels and joins the worker before
  releasing the presentation and lease.
- Freshness invalidation reaches the main thread through the exact same
  `MainThreadBound` + main-queue delivery proven by ticket 06 — no timer,
  no selector, no `unsafe`; a timer firing only after menu dismissal would
  be wrong by construction here.
- Neutral initial presentation stays `Unknown` (gray indicator) with
  `Version unavailable`; `Unknown` now logs the typed cause plus retained
  detail to the deliberate diagnostics stream (wording is not asserted by
  any test).

### Tests

`crates/sls-tray/tests/session.rs` + rewritten `tests/support/mod.rs`:

- New fixture: a scripted loopback boot (`FixtureScript`: registration
  identity, health script, server-information plan with repeat-last,
  close-after budget, and a `Hold` gate), replaceable registration
  (`publish_registration`), a refused-port variant (`Fixture::refusing`),
  and a `Driven` session recorder with event-synchronized
  `await_presentations(count, bound)` and a `finish` that cancels, joins
  every owned thread, and returns the complete ordered presentation
  sequence. No sleeps in tests; all waiting is channel/deadline based.
- Named ticket cases (each one assertion expression):
  - `invalidates_running_after_a_probe_timeout` — ready established, then a
    withheld response; neutral `Unknown` (`Information` cause) while the
    server's existence stays unresolved.
  - `invalidates_running_when_observations_become_stale` — worker held by a
    gated probe, fixture-controlled 300 ms freshness window; `Unknown`
    (`Freshness`) without another HTTP completion.
  - `recovers_running_after_the_same_boot_recovers` — after stale
    invalidation the released probe restores the paired
    `Running`/`9.9.9-remote` presentation exactly.
  - `rejects_a_boot_change_between_health_and_server_information` — health
    names the expected boot, server information names another; the mixed
    observation is presented as `Unknown` (`Identity`), never ready, and the
    later replacement registration ends the session `Stopped`.
  - `ignores_a_stale_response_after_server_replacement` — a delayed boot-A
    response is released after a replacement registration is published;
    presentations are `Running → Unknown(Information) → Stopped`; the stale
    response cannot revive or re-green the old session.
  - `preserves_unknown_for_malformed_or_incompatible_responses` —
    parameterized: health malformed/503/not-ready, information
    malformed/503/`api_major` 2/`draining`/versionless; each retains its
    semantic `Cause` category (asserted as categories, not wording).
  - `leaves_the_server_stopped_after_observation_ends` — refused listener
    ends the session as `Stopped` immediately; the fixture owns no launch
    path, so no service start is structurally possible.
  - Pre-existing ticket-07 cases (`presents_the_verified_servers_version`,
    `refuses_to_present_a_different_boot_as_running`,
    `keeps_an_unverified_server_information_unknown`,
    `removes_the_presentation_after_normal_server_stop`) were re-expressed
    against the new fixture and pass unchanged in intent.
- Ticket-08 lease exercises are preserved verbatim, and the two ticket-07
  absence regressions are restored: `leaves_an_absent_server_stopped`
  (absent runtime → `[Stopped]`) and `creates_no_registration_for_an_absent_server`
  (the runtime still has no `server.json` after the observation; the portable
  session owns no launch path or lease, so a service start is structurally
  impossible, not merely unobserved). New registration-decoding cases:
  `keeps_a_malformed_registration_unknown_until_it_recovers` (corrupt record
  → `Unknown(Registration)`, the session keeps observing, and an atomically
  published repair restores `Running`) and `keeps_an_incompatible_registration_unknown`
  (`api_major: 2` and `port: 0` records → `Unknown(Registration)`).

`crates/sls-cli/tests/e2e/tray.rs` + `tests/support/tray.rs`:

- Portable `keeps_running_while_a_job_executes`: a real `sls server serve`
  process in an isolated runtime, a portable companion session (100 ms
  cadence, 5 s freshness) driven through `sls_tray::Session` against the
  real boot, a real admitted Job (`move-away`) polled to `running` before
  the first presentation is consumed, the Job then proven to terminate
  `succeeded` (the exercise errors on any other terminal state), and a public
  shutdown;
  every recorded presentation is either the verified `Running { version:
  <server version> }` or an honest `Unknown` (a probe racing the listener
  close), ending in `Stopped` — readiness never becomes a fabricated
  busy/job-progress state.
- macOS-gated `replaces_the_companion_after_a_server_restart` (deliverable
  5, same process-level fixture): stop the owned server, observe the lease
  release, restart via a new client, and assert the held lease records the
  replacement boot UUID. Skips with an explicit message on headless hosts.

### Docs

`docs/development.md` gained a "Companion status and error semantics"
subsection under the menu-bar verification section: the three observations,
the typed causes, the freshness/cadence defaults, the stop-confirmation
rules, and a reproduction recipe for tracking-mode updates with an isolated
service (`SLS_RUNTIME_DIR`, hold/kill/restore while the menu is open).

## Verified (headless, this Linux host)

- `cargo check --workspace --all-targets --all-features --locked`: pass
  (Cargo.lock regenerated for the two new sls-tray dependency edges:
  `serde`/`serde_json`/`ureq`, all workspace-pinned versions already in the
  lock).
- `cargo clippy --target aarch64-apple-darwin -p sls-tray -p sls-cli
  --all-targets -- -D warnings`: pass — the macOS-gated freshness plumbing,
  cancellation, and macOS-gated e2e tests type-check (type-check only; no
  link, no GUI).
- `cargo nextest run -p sls-tray`: 19/19 pass.
- `cargo nextest run -p sls-cli --lib`: 79/79; `--test application`: 79/79.
- `cargo nextest run -p sls-cli --test e2e -E 'test(tray)'`: 2/2 pass on
  this headless host (`keeps_running_while_a_job_executes` ~35 s, dominated
  by the real Job execution; bounded by event waits, not sleeps).
- `cargo fmt --all` then `cargo fmt --all -- --check`: clean;
  `mise run fmt:check` (dprint/shfmt/taplo): clean;
  `mise run lint:spelling`: clean.

The full `mise run ci` is the parent's gate per the ticket instructions and
was not run here.

## Blocked (host limitations, honestly stated)

- **No macOS GUI run was possible.** Menu-tracking freshness invalidation,
  neutral-unknown rendering, main-thread status/version updates while the
  menu is open, and the two new macOS-gated e2e tests
  (`replaces_the_companion_after_a_server_restart` and the ticket-08 trio
  exercising assertions only on an eligible session) are **not** verified.
  Manual Mac step, extending the ticket-08 recipe:
  1. `cargo clippy -p sls-tray -p sls-cli --all-targets -- -D warnings`
     (links AppKit for real);
  2. `export SLS_RUNTIME_DIR="$(mktemp -d)"; sls ui` — one C3 icon appears;
  3. open the menu and keep it open; with the menu tracking, stop the
     server process abruptly — within ~5 s the status line goes gray
     `Unknown` and the version row shows `Version unavailable` without
     dismissing the menu; then `sls server shutdown` — icon disappears;
  4. restart `sls ui` — a replacement companion appears bound to the new
     boot; the stale boot's companion must not re-green;
  5. run `cargo nextest run -p sls-cli --test e2e -E 'test(companion) or
     test(restart)'` to execute the native lifecycle assertions.

## Deviations from the ticket's proposed file map

- `sls-tray/Cargo.toml` gained `serde`, `serde_json`, and `ureq`
  (workspace-pinned) — required for typed wire decoding and for matching
  the typed `ureq::Error::Io(ConnectionRefused)` refusal category; no
  second HTTP stack is introduced (all requests still go through the
  shared `sls_server::HttpClient`).
- `Presence` owns a `PathBuf` instead of borrowing the runtime path: the
  session's single observation worker is a scoped thread, and the owned
  value keeps the public constructor a pure binding. Behavior unchanged.
- The obsolete-message rule is enforced by the session's delivery loop
  (sequence-order rejection) plus the presence-level registration re-reads;
  with one sequential worker the sequence is monotonic by construction, so
  no artificial multi-worker race is injected into tests.
- `keeps_running_while_a_job_executes` is portable (runs on this Linux
  host) and asserts through the real executable; the stop/restart lease
  observation (`replaces_the_companion_after_a_server_restart`) is
  macOS-gated because the companion only launches automatically in an
  eligible desktop session — exactly the ticket's "if the same
  process-level fixture is already available" condition.

## Review corrections applied (2026-12-09, HOLD response)

An independent review returned HOLD; the findings are fixed in the same
uncommitted working tree.

- **Standards Major 1 — restored regressions.** The two ticket-07 absence
  tests dropped in the first pass, `leaves_an_absent_server_stopped` and
  `creates_no_registration_for_an_absent_server`, are restored against a new
  `Fixture::absent()` (owned tempdir, no registration, no listener). The
  no-start witness is external: after the observation the runtime still has
  no `server.json`, and the portable session owns no launch path or lease,
  so a service start is structurally impossible rather than unobserved.
- **Spec Major 1 — registration-decoding coverage.** New
  `keeps_a_malformed_registration_unknown_until_it_recovers` (corrupt
  `server.json` → `Unknown(Registration)`, session keeps observing, atomic
  repair publication restores `Running`) and
  `keeps_an_incompatible_registration_unknown` (`api_major: 2` and
  `port: 0` records → `Unknown(Registration)`).
- **Spec Minor 1 — final registration re-read ignores the port.** The
  post-information re-read now requires `Expected(current) if current ==
  port` and otherwise falls through to `disagreement()`, closing the
  same-UUID-new-port mixed-version hole.
- **Spec Minor 2 — job-overlap evidence.** `SessionDuringJob` now polls the
  admitted Job to `running` before taking the first presentation (so the
  verified `Running` is observed during execution; the snapshot state
  `running`/`succeeded` is part of the witness), requires the terminal job
  state to be exactly `succeeded` (any other terminal state fails the
  exercise), and the presentation matcher allows repeated `Running` between
  the first `Running` and `Stopped` instead of forbidding them.
- **Spec Minor 3 + Standards Minor 4a — synchronized atomic publication.**
  `publish_registration` now writes `server.pending` + rename (atomic, like
  `sls-server`'s readiness write) and records a publication event; the
  combined `Driven::publish_replacement(id, bound)` behavior publishes and
  awaits that event, so tests no longer rely on a 50 ms pause racing a
  non-atomic write.
- **Standards Minor 1 — unspecified wording.** `recovers_running_after_the_same_boot_recovers`
  now matches on the sequence `[Running, Unknown { cause: Freshness, .. },
  Running]` with version equality guards instead of pinning the literal
  freshness detail string.
- **Standards Minor 2 — cancellation contract.** `Cancellation::cancel` is
  now trait behavior: `pub trait Cancel { fn cancel(&self); }`, exported
  alongside `Cancellation`; all callers import `Cancel`.
- **Standards Minor 3 — fixture object.** The string-dispatched
  `unknown_cause(&str)` helper is replaced by a `ProtocolFailure` fixture
  object binding identity-free `HealthKind`/`InfoKind` replies and its
  expected `Cause`; its `observed()` behavior runs the session and reports
  the observed/expected cause pair.
- **Standards Minor 4b — hot spin.** `SessionDuringJob`'s job-state polls
  now sleep the file's existing `POLL` interval (100 ms) inside a bounded
  deadline instead of `yield_now()` spinning.
- **Report accuracy.** Corrections recorded in place: the ticket-07 cases
  were re-expressed (two absence tests were deleted in the first pass and
  are now restored, not "unchanged"); `leaves_the_server_stopped_after_observation_ends`
  covers the *refused-listener* stop decision (registration present, listener
  closed) — the absence-plus-no-start contract is covered by the two
  restored tests; the Job claim is stated as "polled to `running` and
  proven `succeeded`", not merely "executed to completion".
- **Docs.** `docs/development.md` lost-space typo (`interface,service`)
  fixed.

Targeted verification after corrections (full `mise run ci` is the parent's
gate): `cargo check --workspace --all-targets --all-features --locked` pass;
`cargo clippy --target aarch64-apple-darwin -p sls-tray -p sls-cli
--all-targets -- -D warnings` pass; `cargo nextest run -p sls-tray` 19/19;
`cargo nextest run -p sls-cli --test e2e -E 'test(tray)'` 2/2;
`cargo fmt --all -- --check` clean; `mise run fmt:check` and
`mise run lint:spelling` clean. Nothing was committed.

## EO / Angry Tests self-review notes

- Constructors bind only (`Presence::new`, `Session::new`,
  `Cancellation::new`, fixture constructors); effects happen in
  `observe`, `run_until`, `drive`, `launch`. No global status registry, no
  shared mutable "last healthy" domain object — the session keeps only the
  last *presented* immutable observation for duplicate collapsing.
- No `unwrap`/`expect` in production paths. Deliberate `let _ =` swallows
  are commented: the recorder's notify after the test stops awaiting, the
  fixture's late response to a gone client, best-effort fixture cleanup in
  `Drop`, and the fixture's wake-up probe.
- Each test is exactly one assertion expression with a diagnostic message;
  multi-step flows are fixture-composed and event-synchronized
  (channels/gates/publication events, no sleeps); unknown-cause assertions
  match on the typed `Cause` category without pinning unspecified detail
  wording (including the freshness invalidation, matched by cause only);
  no log-wording assertions in behavioral tests.
- Residual risk, restated honestly: the 1 s shared per-request HTTP budget
  bounds every probe (including gated ones), so the timeout/staleness
  tests are deterministic by construction; the `keeps_running_while_a_job_executes`
  e2e duration depends on the real Job's runtime (bounded by an event poll,
  currently ~45 s).
