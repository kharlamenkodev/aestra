# Aestra-only CLI simulator transition

Status: ready-for-agent

Implementation: completed on 2026-12-14; all six issues passed their required final local gates.

Approved scope and six-ticket breakdown: user conversation, 2026-12-14.

## Outcome

Aestra is a 5G NR system-level simulator controlled through its CLI over the shared loopback
server. Remove the web UI and macOS tray completely. Complete the breaking rename of active
software, configuration, storage, development tooling, installation, and repository identity.
The approved outcome has no legacy compatibility or data migration.

## Decisions

- Keep the CLI, shared server, HTTP API, server-owned Catalog and Scenarios, Project and Job
  workflows, filesystem Results, and offline plotting. The numerical engine remains independent
  of server and client details.
- Remove the web frontend, committed browser bundle, embedded static assets, page-serving code,
  browser launcher, `ui` command, browser tests, and frontend-specific build and CI dependencies.
- Remove the macOS tray, its launch and observation machinery, assets, native desktop dependencies,
  tests, and dedicated verification tasks. Preserve generally useful brand masters and scientific
  reference material; those are not frontend runtime dependencies.
- Bare `aestra` displays CLI help without starting a server, launching a browser, creating a
  Project, or starting a desktop companion. Retain on-demand service startup for online commands.
- Use only Aestra configuration and storage: `AESTRA_*` variables, `.aestra/` Project stores, and
  an Aestra runtime directory. Delete browser recents with the frontend rather than porting them.
  Ignore legacy overrides and do not discover old stores or runtime directories. Never move,
  rewrite, or delete existing user data as part of this transition.
- Rename retained packages, imports, executable identification, diagnostics, thread names, test
  resources, development tasks, and release artifacts. Ship only `aestra`; remove the `sls`
  executable and legacy installer/archive fallback. No compatibility packages or aliases are added.
- Rename GitHub to `kharlamenkodev/aestra` and the local checkout to
  `/home/kharlamenko/projects/aestra`. Update active remotes, URLs, onboarding, and metadata.
- Continue describing Aestra as a system-level simulator. Keep the approved brand identity; no
  replacement logo or visual redesign is requested.
- New software identification uses Aestra. Physical assumptions, equations, model revisions,
  independent numerical fixtures, scientific reference identities, and existing Results stay
  unchanged. Do not relabel old scientific evidence as output of the renamed build.
- Preserve historical reports, published release names and artifacts, and the historical bodies
  of architecture decisions. Update active links and record supersession where applicable, so
  historical browser/tray decisions do not remain the current architectural guidance.

## Delivery boundaries

The six issue files in this feature directory are the approved implementation breakdown.
Dependency edges are recorded in each ticket. Tickets 01, 02, and 03 have no blockers; 04 requires
01 and 02; 05 requires 03 and 04; 06 requires 05. Being unblocked does not mean concurrent edits in
one checkout are safe: coordinate changes to shared manifests, CLI composition, and CI definitions.

The retained workspace rename is an atomic mechanical refactor after removal of the two graphical
components. The user explicitly rejected compatibility, so do not introduce temporary duplicate
packages or public aliases to implement the rename. Existing compatibility is removed by ticket 05.
Every delivered ticket must pass its own required gate; verification is not deferred to ticket 06.

Ticket 06 includes the actual remote repository and local checkout transition. It does not publish
a release, modify historical releases, or delete installations and user data. Coordinate moving
the checkout with the active development environment so work resumes from the new absolute path.

## Acceptance and verification

- Every implementation ticket includes focused public-behavior checks and current documentation
  for its change, rather than leaving those to a separate horizontal cleanup ticket.
- Verify real CLI and server workflows with isolated, owned Projects and runtimes. Installation
  tests use local artifacts outside the source checkout and do not depend on network services.
- Removing graphical test suites does not remove coverage for retained Project, Catalog, Job,
  Result, server-lifecycle, or offline-plotting contracts.
- Read the contribution policy, applicable EO and Angry Tests standards, initial simulator
  specification, and development guide before implementation. Record a current CLI-only
  architecture decision and update the shared glossary where these decisions change terminology.
- After the final source, test, fixture, build, or tooling edit for each ticket, run `mise run ci`
  locally. Update its enrolled stages and artifact requirements to reflect actual component
  removal; do not weaken retained checks, coverage gates, or design standards to obtain a pass.
- Report the complete gate result and any failed stage or execution blocker. Review EO and Angry
  Tests compliance separately; automated success does not certify design compliance.
- Completion requires an audit of old names and removed-component dependencies. Remaining matches
  must be historical, scientific, third-party, or explicitly necessary descriptions of the break,
  not active compatibility behavior or stale current instructions.

## Implementation record

| Ticket | Commit |
| --- | --- |
| 01: remove web UI | `a6fc0f8` |
| 02: remove macOS tray | `c16ac4c` |
| 03: Aestra configuration/storage | `d77da67` |
| 04: retained workspace rename | `31a4bc0` |
| 05: Aestra-only distribution | `beb2060` |
| Prerequisite: full Job read reliability | `2337a4c` |
| 06: repository/checkout transition and final audit | Included with this implementation record |

Canonical repository: `https://github.com/kharlamenkodev/aestra`.
Local checkout: `/home/kharlamenko/projects/aestra`.
The [final audit](rename-audit.md) records verification and preserved historical/scientific names.
