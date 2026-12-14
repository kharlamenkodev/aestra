# 06: Rename the repository and checkout; verify the complete transition

**What to build:** A user finds and installs the CLI-only Aestra simulator from its canonical
Aestra repository, and a developer continues work from the renamed checkout with working remotes,
tooling, and documentation.

**Blocked by:** 05: Ship only the Aestra executable.

**Status:** ready-for-agent

- [ ] Rename the hosted repository to `kharlamenkodev/aestra` and the local checkout directory to
      `aestra` under the same projects parent. Perform the actual transition, not just preparation
      of metadata; report access or environment blockers without claiming completion.
- [ ] Update active remote URLs, repository metadata, badges, installer download/API references,
      checkout instructions, and current documentation to the canonical Aestra repository. Aestra
      continues to be described as a 5G NR system-level simulator.
- [ ] Preserve checkout identity, history, local work, and user data during relocation. Coordinate
      the active development environment's directory switch and resume validation from the renamed
      checkout; do not leave the thread or development tooling pointing at the old location.
- [ ] Verify authenticated repository identity and remotes, canonical documentation/install URLs,
      and development commands from the relocated checkout. Distinguish real hosted observations
      from offline installer-fixture results. Do not publish a release or rewrite historical assets.
- [ ] Audit retained source, tests, fixtures, manifests, lockfiles, tooling, workflows, installer,
      and current documentation for old software names and removed-interface dependencies. No
      active SLS compatibility, browser application, embedded bundle, or tray component remains.
- [ ] Classify remaining old-name matches as historical records, scientific evidence, third-party
      content, or explicit breaking-change explanations. Preserve historical release names and
      scientific model revisions; repair active links without rewriting historical claims.
- [ ] Check that current architecture decisions, glossary, onboarding, and development guidance
      agree on the CLI-only product. Remove obsolete browser/tray setup and acceptance obligations;
      keep generally useful brand assets and independent scientific reference material.
- [ ] Demonstrate the complete installed Aestra workflow against the retained server: bare help,
      Project initialization/discovery, Catalog selection, Job execution/inspection/wait, filesystem
      Result access, offline plotting, and shutdown. Confirm no graphical runtime is required.
- [ ] Run the complete local `mise run ci` after the final source, test, fixture, build, or tooling
      edit, and verify operation from the renamed checkout. Report its result and failed stage or
      blocker, fix failures and rerun, and review EO/Angry Tests compliance separately. Do not
      substitute an earlier ticket's gate or weaken retained checks for the final acceptance.
