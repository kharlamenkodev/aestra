# 06: Rename the repository and checkout; verify the complete transition

**What to build:** A user finds and installs the CLI-only Aestra simulator from its canonical
Aestra repository, and a developer continues work from the renamed checkout with working remotes,
tooling, and documentation.

**Blocked by:** 05: Ship only the Aestra executable.

**Status:** ready-for-agent

- [x] Rename the hosted repository to `kharlamenkodev/aestra` and the local checkout directory to
      `aestra` under the same projects parent. Perform the actual transition, not just preparation
      of metadata; report access or environment blockers without claiming completion.
- [x] Update active remote URLs, repository metadata, badges, installer download/API references,
      checkout instructions, and current documentation to the canonical Aestra repository. Aestra
      continues to be described as a 5G NR system-level simulator.
- [x] Preserve checkout identity, history, local work, and user data during relocation. Coordinate
      the active development environment's directory switch and resume validation from the renamed
      checkout; do not leave the thread or development tooling pointing at the old location.
- [x] Verify authenticated repository identity and remotes, canonical documentation/install URLs,
      and development commands from the relocated checkout. Distinguish real hosted observations
      from offline installer-fixture results. Do not publish a release or rewrite historical assets.
- [x] Audit retained source, tests, fixtures, manifests, lockfiles, tooling, workflows, installer,
      and current documentation for old software names and removed-interface dependencies. No
      active SLS compatibility, browser application, embedded bundle, or tray component remains.
- [x] Classify remaining old-name matches as historical records, scientific evidence, third-party
      content, or explicit breaking-change explanations. Preserve historical release names and
      scientific model revisions; repair active links without rewriting historical claims.
- [x] Check that current architecture decisions, glossary, onboarding, and development guidance
      agree on the CLI-only product. Remove obsolete browser/tray setup and acceptance obligations;
      keep generally useful brand assets and independent scientific reference material.
- [x] Demonstrate the complete installed Aestra workflow against the retained server: bare help,
      Project initialization/discovery, Catalog selection, Job execution/inspection/wait, filesystem
      Result access, offline plotting, and shutdown. Confirm no graphical runtime is required.
- [x] Run the complete local `mise run ci` after the final source, test, fixture, build, or tooling
      edit, and verify operation from the renamed checkout. Report its result and failed stage or
      blocker, fix failures and rerun, and review EO/Angry Tests compliance separately. Do not
      substitute an earlier ticket's gate or weaken retained checks for the final acceptance.

## Comments

Completed: GitHub is `kharlamenkodev/aestra`, the checkout is
`/home/kharlamenko/projects/aestra`, and this thread runs in the renamed directory. Repository ID
`R_kgDOVxx8cw`, checkout identity/history/local changes, and historical releases/assets were
preserved. Both origin URLs are canonical; noninteractive SSH access and the repository/installer/
documentation URLs were verified. Description and all nine topics were applied after the user
updated the PAT's Administration write permission. No release was published and no commits pushed.

Final `mise run ci` passed all 18 stages from the renamed checkout after the last source/test edit:
server E2E 49/49, CLI E2E 70/70, plus the public delayed Job-read regression. Coverage passed at
71.96% lines, 70.85% functions, and 67.47% regions with unchanged thresholds. The separate EO/Angry
Tests review completed. Pure-prose completion updates passed formatting/spelling checks.

Verification exposed a full Job-read timeout: the CLI and persistence probe used the one-second
probe budget for requests that may validate a complete CSV. Prerequisite fix `2337a4c` selects the
existing thirty-second bounded data GET without changing configured deadlines, HTTP fields,
scientific validation, datasets, or model revisions. The delayed real-HTTP regression fails before
and passes after the fix; the controlled persistence reproduction fails twice before and passes
twice afterward. The final complete gate also passes the original persistence check.

See [the transition audit](../rename-audit.md) for old-name classification, hosted observations,
relocation proof, scientific preservation, and failed/interrupted/final verification records.
Final log: `/tmp/aestra-ticket06-ci-verified.log`.
