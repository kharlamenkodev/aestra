# The CLI is the sole simulator frontend

Status: accepted

The web frontend and macOS tray are no longer needed. Aestra retains the CLI over the shared
loopback server and its public HTTP API, while removing browser assets, page serving, browser
launching, and the desktop companion. Bare invocation shows help without starting resources;
online commands still discover or start the shared service on demand.

This supersedes ADR-0006's co-equal browser surface. Server-owned Scenarios, Project/Job
semantics, filesystem Results, offline plotting, and the numerical engine remain independent
of presentation. Catalog preview metadata stays available through the HTTP API; removing its
browser consumer does not remove that public contract. The macOS tray and its native dependencies are also removed; no desktop session is required.
