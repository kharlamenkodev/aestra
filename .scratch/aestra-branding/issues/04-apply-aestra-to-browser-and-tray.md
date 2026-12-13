# 04: Apply Aestra to the browser and tray

**What to build:** Give browser and macOS users the same approved Aestra identity they see in the
repository and terminal. The header, page title, favicon, Graphite brand surfaces, lifecycle
messages, and tray artwork work in the installed application while existing Project and Job
interactions and functional status meanings remain usable.

**Blocked by:** 01 — Publish the Aestra repository identity; 02 — Introduce aestra with legacy
compatibility.

**Status:** ready-for-agent

Source of truth: the approved [feature specification](../spec.md). Reuse the canonical masters from
[ticket 01](01-publish-aestra-repository-identity.md) and the working primary command from
[ticket 02](02-introduce-aestra-command-with-legacy-compatibility.md), including in browser restart
instructions. A broader interface redesign is outside this ticket.

- [ ] The served browser presents Aestra in the header, page title, favicon, and relevant
      product-name messages, using the approved Cell Mesh, Graphite roles, and supplied lettering.
- [ ] The identity is applied to brand surfaces while preserving readable controls and meaningful
      status labels. Functional success, failure, cancellation, and readiness indicators are not
      reduced to ambiguous brand decoration or color-only signals.
- [ ] Logo and favicon resources render from the embedded application with appropriate response
      content types, without external font services, installed fonts, or checkout-relative files.
      Brand imagery has appropriate accessible naming.
- [ ] Project opening, Catalog browsing, server-derived Scenario previews, Job launch and
      monitoring, cancellation, and server lifecycle behavior retain their existing contracts and
      domain vocabulary. Decorative brand images do not replace real Scenario previews.
- [ ] Stopped-server and other relevant lifecycle copy reference the working primary executable
      rather than proposing a command that the installed build does not provide.
- [ ] The native companion uses the approved Cell Mesh template and Aestra product identity.
      Server readiness, running version, single-companion behavior, and read-only observation
      semantics remain observations of the expected shared server boot.
- [ ] Updated artwork and any retained generation process agree on the new geometry. Native
      template exports preserve alpha and support operating-system light/dark recoloring.
- [ ] The browser production bundle and embedded asset inventory are regenerated after the final
      frontend edit and pass the existing clean-build reproducibility check. Installed application
      branding works outside the checkout.
- [ ] Existing real-browser smoke and E2E support verifies served branding and resources together
      with meaningful Project, Scenario, Job, and CLI/browser visibility behavior. Tests observe
      user-facing behavior rather than React state, CSS implementation, or SVG coordinates.
- [ ] Visual checks record the actual final logo, favicon, controls, and status presentation at
      normal and small sizes. Capture at least one real branded application screenshot for the
      documentation handoff; do not substitute the approved design-book mockup.
- [ ] Record native tray appearance and accessibility acceptance on an eligible desktop Mac when
      available. If this host cannot perform it, name the host limitation and mark the manual
      native check pending; a headless pass, skip, or cross-compilation is not native acceptance.
- [ ] The numerical engine, scientific assumptions, server routes, Result ownership, and
      persistence formats remain independent of and unchanged by the presentation work.
- [ ] After the final retained source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate, fix failures, and report its result or explicit blocker. Review EO and
      Angry Tests compliance separately, including changed asset-generation and test support code.
