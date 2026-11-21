# 11: Show run information only in the dashboard

**What to build:** The simulation list and dashboard show only run information — state, live progress, resolved configuration, timestamps, scenario label, cancel, and shutdown. Provenance and results are not rendered anywhere in the browser.

**Blocked by:** 10, Launch browser scenarios from the catalog.

**Status:** ready-for-agent

## Architecture

The job record still carries `provenance` and a `configuration` section, and the browser receives both in `JobDetail` (`crates/sls-ui/web/src/api.ts:108-127`). The dashboard currently renders provenance through `crates/sls-ui/web/src/components/ProvenanceSection.tsx`, which prints the provenance JSON. Results are already server-side (CSV), so the remaining work is to stop rendering provenance and to confirm no result payload is shown.

Keep `ConfigurationSection` (resolved configuration) and the meta/timestamp grid, but only as run information. The contract "no provenance, no results" is a UI property, not a server change: the server may still return the fields for the job detail.

## Implementation order and files

1. In `crates/sls-ui/web/src/components/Dashboard.tsx`, remove the `ProvenanceSection` usage and its import. Delete `crates/sls-ui/web/src/components/ProvenanceSection.tsx`.
2. Audit the remaining dashboard components — `ConfigurationSection.tsx`, `SettingsSection.tsx`, `MetaGrid.tsx`, `ProgressCard.tsx`, `SimulationList.tsx` — and `App.tsx` for any other provenance or result rendering. Remove only user-visible provenance/results; keep state, progress, resolved configuration, timestamps, and scenario label.
3. Confirm cancel and shutdown remain reachable (they are unchanged; verify no dashboard cleanup removes their controls).
4. Update `crates/sls-ui/web/src/api.ts` only if a type is now unused; do not change the wire contract.

## Tests to write or adapt

- In `crates/sls-ui/web/src/components/Dashboard.test.tsx` and `App.dashboard.test.tsx`, assert the dashboard renders run information (state, progress, resolved configuration, timestamps, scenario label) and does not render provenance or any result content. Use an explicit absence assertion with a diagnostic message.
- In `crates/sls-ui/web/tests/e2e/e20-dashboard-identity.spec.ts`, assert the visible dashboard shows run information and that no provenance block appears.

## Acceptance criteria

- [ ] No provenance or result content is rendered anywhere in the served UI.
- [ ] State, live progress, resolved configuration, timestamps, and scenario label are still shown.
- [ ] Cancel and shutdown keep working.
- [ ] Run `mise run fmt` and the full `mise run ci` after the final implementation edit. Report the result and any failed stage. Separately review EO boundaries and Angry Tests coverage, including fixtures.
