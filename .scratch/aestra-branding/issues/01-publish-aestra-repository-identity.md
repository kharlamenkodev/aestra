# 01: Publish the Aestra repository identity

**What to build:** Give a repository visitor the approved Aestra first impression: the Cell Mesh
logo, Graphite colors, solid lettering, and clear purpose in the README. Give contributors a reusable
brand collection and concise guidance, and prepare matching GitHub imagery and metadata.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

Source of truth: the approved [feature specification](../spec.md) and its attached design book and
brand kit. This ticket establishes the repository-facing identity; later tickets apply it to the
executable, application, and complete onboarding documentation.

- [x] The README opens with Aestra, the approved logo, and the agreed purpose: a Rust-based 5G NR
      system-level simulator for reproducible wireless network experiments. Downlink is not presented
      as the permanent purpose of the project.
- [x] One canonical brand collection supplies horizontal and descriptor lockups, stacked lockups,
      symbols, wordmarks, application icons, favicons, native tray templates, and the social preview.
      It includes appropriate SVG, PNG, and ICO exports and single-color template artwork.
- [x] The selected Cell Mesh geometry, Graphite color roles, Cantarell ExtraBold lettering,
      proportions, openings, and flat treatment match the approved design book. Earlier logo and
      palette studies are not substituted for the approved masters.
- [x] SVG lettering is outlined and renders without installed fonts, external font services, or
      author-specific resources. Distributed font files retain the supplied notices and license.
- [x] A concise brand guide explains variant selection, typography, color values and roles, clear
      space, minimum sizes, small-icon use, and how runtime derivatives relate to the canonical
      masters. Retained generation instructions cannot silently recreate obsolete artwork.
- [x] The social preview is supplied at 1280 by 640 px, with a matching ready-to-use GitHub
      description and suggested topics. No remote upload, settings change, repository rename, or
      release publication is performed.
- [x] The repository-facing presentation renders correctly on light and dark backgrounds, in
      monochrome, and at its documented minimum sizes. All local image and guide links resolve.
      Visual review checks the actual exported artifacts rather than SVG coordinate strings.
- [x] Existing installation and command documentation stays truthful during this slice: the new
      visual identity does not claim that a new executable or prebuilt release has already shipped.
- [x] The slice is independently reviewable through the rendered README, reusable asset inventory,
      brand guide, and prepared social image. No runtime, scientific, persistence, or protocol
      behavior changes are required to demonstrate it.
- [x] Applicable formatting, spelling, and resource checks pass. After the final retained source,
      asset, fixture, build, or tooling edit, run the complete local `mise run ci` gate, fix failures,
      and report its result or explicit blocker. Record EO and Angry Tests review separately; do
      not defer this slice's verification to the final documentation ticket.

## Comments

### Implementation notes (2026-12-13)

Implemented the repository-facing Aestra identity in the working tree (uncommitted): the README now
opens with the responsive Cell Mesh / Graphite horizontal logo, the agreed 5G NR purpose statement,
and build/license badges while keeping `sls` documented as the currently shipped command. Added the
canonical brand collection under `docs/brand/` (outlined SVG masters, re-verified PNG/ICO exports,
black-with-alpha tray templates, the 1280×640 social preview, unmodified Cantarell fonts with their
SIL OFL 1.1 notice, color tokens, and a checksummed asset manifest), the concise brand guide, and
prepared GitHub description/topics metadata. An independent code review returned ACCEPT with no
blocking defects; all nine follow-up findings (outlined clear-space label, manifest format/background
and provenance accuracy, template-image recoloring guidance, README header/license-link cleanup,
issue bookkeeping, `uma-los` topic, and export reproduction notes) were addressed and verified with
the complete local `mise run ci` gate.
