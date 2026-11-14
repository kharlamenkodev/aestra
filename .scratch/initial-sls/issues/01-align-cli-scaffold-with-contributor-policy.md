# 01: Align the CLI scaffold with contributor rules

**What to build:** Keep existing help/version/error behavior while making the current CLI tests and supporting objects conform to the project rules, so future work starts from compliant examples.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Preserve the observable help, version, unsupported-option exit behavior, and existing regression intent; do not delete a check merely because its structure changes.
- [ ] Replace imperative, overlong, multi-assertion, or assertion-free tests with small verb-named tests containing one final assertion and useful diagnostics; use compliant fixture objects.
- [ ] Keep generated argument records at the framework boundary and put any authored behavior behind narrow contracts; constructors only bind supplied collaborators.
- [ ] Confirm and record the proposed public testing boundaries: core evaluation, public HTTP API, and a small process/TUI suite. Do not treat coverage as proof of EO or Angry Tests compliance.
- [ ] The complete local pipeline passes with its current coverage, duration, dependency, and formatting gates unchanged.

Prefactoring prerequisite; introduces no simulation behavior.

- [ ] **Unit tests:** cover the authored public CLI help/error contract with one final assertion per case and useful failure messages; do not test framework constructors or private methods.
- [ ] **Integration tests:** preserve executable help/version/unsupported-option behavior and fixture isolation while the scaffold is refactored; existing regression intent remains intact.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
