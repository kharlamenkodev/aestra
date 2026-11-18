# 31: Manage server lifecycle from the UI

**What to build:** the UI's footer and lifecycle controls: server identity in the footer
(mockup), a Shutdown button that drains an idle server and renders the `409 server_busy`
refusal readably while jobs run, and a connection-error state with Retry when the server dies.

**Blocked by:** [21: Serve the embedded UI at the web root](21-serve-embedded-ui-at-web-root.md).

**Status:** ready-for-agent

> Read first: `docs/api/server-api.md` ("Monitor and shutdown" — the `server_busy` semantics:
> any queued/running job, including a pending cancellation, refuses shutdown; idle shutdown
> returns `202` and drains), the `/v1/server` and `/v1/health` sections, the design page
> [`../18-web-ui-design/main.html`](../18-web-ui-design/main.html) (footer), and
> `crates/sls-ui/web/src/api.ts`.

## Goal & non-goals

**Goal.** Footer shows `localhost:<port> · server <short id>` (from the same origin and
`GET /v1/server`). The Settings area gets a Shutdown button: `POST /v1/server/shutdown` with
body `{}`; `202` leads to a "server stopped" screen (the app polls health once more and renders
the stopped state); `409 server_busy` renders the structured refusal and leaves everything
running. Any fetch failure — health, list, detail — surfaces a banner: "Cannot reach the local
server" with a Retry button that resumes polling.

**Non-goals.** No restart button (restart is `sls ui`'s job), no drain progress, no changes to
the server's shutdown contract, no auto-shutdown.

## Architecture

- `api.ts` gains `serverInfo(): Promise<{server_id: string; port: string}>` (port from
  `window.location.port`, id from `/v1/server`), `shutdownServer(): Promise<void>` (accepts
  `202`), and `health(): Promise<void>` (throws on any failure).
- `App` state gains `connection: "ok" | "down" | "stopped"` and `lifecycleError: string | null`.
  A central `usePolling` hook already drives the list/detail refreshes; it now classifies
  network rejections as `down` (banner) and `ApiError`s as ordinary errors (inline). Retry
  clears the banner and immediately re-polls health.
- `ServerFooter` and `SettingsSection` components; shutdown success sets `stopped` and renders
  the full-pane "SLS UI server stopped — start it again with `sls ui`" state.

## Files

- `crates/sls-ui/web/src/api.ts` — `serverInfo`, `shutdownServer`, `health`.
- `crates/sls-ui/web/src/App.tsx` — connection state machine, banner, stopped screen.
- `crates/sls-ui/web/src/components/ServerFooter.tsx`, `SettingsSection.tsx` — new.
- `crates/sls-ui/web/src/styles.css` — banner and footer styles.

## Code to write

```ts
export type ServerInfo = { server_id: string; port: string };
export async function serverInfo(): Promise<ServerInfo>;
export async function shutdownServer(): Promise<void>; // 202 only; 409 → ApiError with code "server_busy"
export async function health(): Promise<void>;         // any non-200 or network failure rejects
```

The connection state machine (exact transitions): `ok --fetch rejects--> down`; `down --Retry
click--> ok | down`; `ok --shutdown 202--> stopped`; `stopped --no polling--> stopped`. A `409`
or other `ApiError` never flips the connection state — it renders inline only.

## Test suite

Vitest, mocked `fetch` (use cases F23, F24, A5):

- `renders_the_server_identity_in_the_footer`
- `shuts_down_an_idle_server_and_shows_the_stopped_state`
- `renders_the_busy_refusal_and_keeps_the_jobs_running`
- `shows_the_connection_banner_when_the_server_dies`
- `retries_and_recovers_when_the_server_returns`
- `stops_polling_in_the_stopped_state`

## Acceptance criteria & definition of done

- [ ] Shutdown works idle; the busy refusal is readable and leaves running jobs untouched; a dead server shows the banner and Retry recovers.
- [ ] The stopped screen tells the user to restart with `sls ui` (the CLI owns restart).
- [ ] `mise run ui:check` and `mise run test:web` pass; `mise run fmt` and the full `mise run ci` are green locally after the last edit.
- [ ] Browser e2e for the same flows (A5, F23, F24) remains ticket 33's job; nothing here fakes the server.
