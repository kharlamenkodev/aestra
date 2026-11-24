# 03: Remove the trajectory field

**What to build:** The scenario catalog no longer advertises the redundant free-text `trajectory`
key; the browser no longer reads or renders it. The preview is the single authoritative depiction of
each scenario.

**Blocked by:** 02, Render animated scenario previews.

**Status:** ready-for-agent

- [ ] `GET /v1/scenarios` items no longer include the `trajectory` field.
- [ ] The client `Scenario` type and the scenario card no longer read or render `trajectory` (the
      `.preset-path` element is gone).
- [ ] The `.preset-path` assertions are removed from the component test and the Playwright e2e spec.
- [ ] `mise run ci` is green after the final edit; EO and Angry Tests compliance reviewed separately.
