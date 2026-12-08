# 09: Keep the menu honest through failures and server replacement

**What to build:** an already-running tray continues to report honest status during slow, malformed,
or failed probes, updates while its menu is open, recovers when the same server becomes verifiable,
and releases itself when its server is stopped or replaced. It never uses an old boot's readiness
with a new boot's version or starts a replacement service while observing.

**Blocked by:** 07 — Show the live server in a C3-branded native menu.

**Publication:** review draft; assign `Status: ready-for-agent` when approved and published.

Parent: [Tray specification](../spec.md). Architecture: [Draft implementation guide](README.md).

This ticket can start without the automatic-launch ticket: invoke the same internal companion
entry point against an owned server. Test final automatic replacement/lease handoff after both
tickets land; that combined acceptance is part of the installed-macOS ticket.

## Files to add or change

| File                                                        | Work                                                                                                                                                                                      |
| ----------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/sls-tray/src/presence.rs`                           | Complete boot-consistent verification, typed wire decoding, unknown-versus-stopped distinctions, and error cause retention.                                                               |
| `crates/sls-tray/src/session.rs`                            | Bounded sequential observation, freshness invalidation, stop/replacement decisions, cancellation, and rejection of obsolete worker messages.                                              |
| `crates/sls-tray/src/native/macos.rs`                       | Neutral unknown presentation and main-thread status/version changes during ordinary and menu-tracking event modes.                                                                        |
| `crates/sls-tray/tests/session.rs`, `tests/support/mod.rs`  | Scripted local HTTP responses, replaceable registration, controlled time/events, and recording-presenter observations.                                                                    |
| `crates/sls-cli/tests/e2e/tray.rs`, `tests/support/tray.rs` | Add owned real-server stop/restart observations if the same process-level fixture is already available. Do not make this ticket depend on automatic launch merely to access that fixture. |
| `docs/development.md`                                       | Document status/error semantics and how to reproduce tracking-mode updates with an isolated service.                                                                                      |

## Transition rules to implement

These are the proposed defaults being reviewed with the ticket breakdown. Keep the table as the
behavioral contract; exact enum/module names are an implementation choice.

| Observed condition                                                                                | Visible result and session effect                                                                                                                                      |
| ------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Registration, ready health, and valid server information all identify the expected boot           | Show green `Running` and that server's version together. An idle server and one executing a Job have the same readiness status.                                        |
| One request times out, returns malformed data/non-success status, or uses an unsupported protocol | Show neutral `Unknown` and `Version unavailable`; retain the cause in diagnostics, keep the session, and continue bounded observation. Do not restart the server.      |
| No complete verified observation arrives within the agreed freshness window                       | Invalidate green on the main thread even if a worker is delayed; do not wait indefinitely for another message to update the UI.                                        |
| A subsequent complete valid observation identifies the same expected boot                         | Restore `Running` and its verified version; discard older outstanding observations.                                                                                    |
| Registration is absent or the selected listener explicitly refuses the connection                 | Remove the old icon and end its session after the complete absence decision; do not call startup. Do not reinterpret a timeout or health-identity mismatch as refusal. |
| Registration identifies a replacement boot                                                        | Remove/end the old boot's companion. The replacement server's launch owns its new companion; do not make this one an always-resident service.                          |
| Health and server information disagree on UUID, or registration changes during the observation    | Never publish the mixed observation as ready. Re-read enough current registration to distinguish replacement from an unresolved transient race.                        |
| An old worker message arrives after a newer observation or stop decision                          | Ignore it; it cannot re-green or resurrect the presentation.                                                                                                           |

Default cadence is one second after each completed observation, with no overlapping probes; the
proposed maximum age of verified presentation is five seconds. Keep durations supplied to the
session so tests use event-controlled timing rather than long sleeps. Preserve existing HTTP
request deadlines, and cancel/complete owned worker resources when the session ends.

## Code to write, in order

1. Preserve the existing discovery error categories. `live_record()` can return absence for a
   mismatched health UUID, so do not equate every `None` with process death without considering
   the expected boot/current registration. Do not branch on formatted error strings.
2. Parse server information at the wire seam and validate required identity/version/API/readiness
   fields before producing a complete verified observation. Keep raw wire records separate from
   behavior-bearing objects. Compare the expected boot across all relevant observations; reject
   mixed-version or mixed-identity presentation rather than filling missing fields with local values.
3. Implement immutable observation outcomes and monotonically ordered delivery. A single worker
   simplifies ordering; native queued messages still need stop/staleness protection. Do not
   introduce a shared mutable cached "last healthy" domain object or a global status registry.
4. Implement main-thread freshness invalidation using the safe event mechanism proven by ticket 06.
   Exercise native menu tracking explicitly; a timer that fires only after menu dismissal is wrong.
5. Restore ready presentation only after a new complete valid observation. Release UI and worker
   resources on established stop/replacement. Status observation remains GET/discovery-only.

## Code to remove or replace

- Remove happy-path shortcuts that retain green indefinitely, use the tray build's version, fall
  back to fabricated values, or treat every observation error as a successful stopped result.
- Replace any overlapping poll scheduling or unbounded UI-message queue with the bounded session
  flow. Preserve failure causes rather than suppressing them.
- Do not change existing server shutdown/busy-Job semantics, global HTTP timeout policy, or CLI
  JSON status output. Do not add a new public health route, heartbeat file, or restart supervisor.

## Tests to write

Exercise the public session contract with real local HTTP plus deterministic fixture-owned events.
Use separate regression cases, not a Boolean conjunction of unrelated outcomes:

- `invalidates_running_after_a_probe_timeout`: first establish ready, then withhold a response;
  observe neutral status while the server's existence remains unresolved.
- `invalidates_running_when_observations_become_stale`: hold worker progress and advance the
  fixture-controlled freshness signal; observe invalidation without another HTTP completion.
- `recovers_running_after_the_same_boot_recovers`: release a valid later observation and verify
  the paired ready/version presentation is restored.
- `rejects_a_boot_change_between_health_and_server_information`: change identities between the two
  responses; the mixed observation is never presented as ready.
- `ignores_a_stale_response_after_server_replacement`: delay a response from boot A, publish boot B,
  then release A; the old session cannot revive.
- `preserves_unknown_for_malformed_or_incompatible_responses`: parameterize distinct protocol
  failures and retain semantic cause categories without asserting unspecified wording.
- `leaves_the_server_stopped_after_observation_ends`: verify absence remains absence and the
  session produces no service-start side effect.
- `keeps_running_while_a_job_executes`: use an owned real server/Job where practical; readiness
  does not become a fabricated busy/job-progress state. Do not duplicate scientific acceptance.

Native check: keep the actual menu open while controlled failures, recovery, and expiry happen.
Verify both status text/color and the version row update responsively before dismissing the menu.

## Acceptance criteria and final checks

- [ ] Every transition in the table has externally observable coverage or recorded native evidence.
- [ ] Unknown/error status cannot present green or a fabricated current version, and transient errors do not imply proven stop.
- [ ] Obsolete observations cannot overwrite a newer boot or resurrect a removed icon.
- [ ] The UI stays responsive and fresh during menu tracking; worker and queue resources are bounded.
- [ ] No observation path starts a server, changes Projects/Jobs, or affects Results.
- [ ] The final full local `mise run ci`, native tracking-mode evidence, and separate EO/Angry Tests review are reported.
