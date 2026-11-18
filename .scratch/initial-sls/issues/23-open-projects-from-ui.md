# 23: Open projects from the UI

**What to build:** the UI's project picker, exactly as designed in
`18-web-ui-design/project-picker.html`: browse directories through `GET /v1/fs`, open a folder
through `POST /v1/projects`, remember recent projects in `localStorage` (cap 10), and
auto-reopen the most recent one on load with a graceful fallback when its directory is gone.

**Blocked by:** [21: Serve the embedded UI at the web root](21-serve-embedded-ui-at-web-root.md),
[22: List directories for the project picker](22-list-directories-for-project-picker.md).

**Status:** completed

> Read first: the design page [`../18-web-ui-design/project-picker.html`](../18-web-ui-design/project-picker.html),
> `crates/sls-ui/web/src/api.ts` and `src/App.tsx`, the `/v1/projects` and `/v1/fs` sections of
> `docs/api/server-api.md`, and the spec's stories 5–8, 22.

## Goal & non-goals

**Goal.** From a fresh browser tab: open the picker, walk the directory tree (breadcrumbs, `..`,
files shown but not selectable), open a folder, see the project switcher populated and the
main pane show the empty simulation state. Recents persist across reloads; the last project
auto-reopens; a moved/deleted directory produces a readable error and lands on the picker.

**Non-goals.** No simulation list (ticket 24), no New Simulation modal, no server-side UI
state endpoint (recents stay in `localStorage`).

## Architecture

- State lives in `App` (React state): `project: Project | null`, `pickerOpen: boolean`,
  `openError: string | null`. `Project` is `{ id: string; root: string; name: string }` where
  `name` is the last path segment.
- `api.ts` gains `listDirectory(path: string): Promise<Listing>` and
  `openProject(root: string): Promise<Project>` (maps the `201`/`200` `/v1/projects` response
  to the `Project` shape).
- `recents.ts` — a small pure module: `loadRecents(): Recent[]`, `remember(recent): void`
  (dedupe by root, newest first, cap 10, persist under the key `sls-ui.recents`),
  `forget(root): void`. All JSON-safe.
- Components: `ProjectSwitcher` (button opening the picker; shows project name + root),
  `ProjectPicker` (modal), `DirectoryBrowser` (path state, breadcrumb segments, entries list,
  up row, error line), `Recents` (list from `loadRecents`). The auto-reopen runs once on mount:
  if recents are non-empty, try `openProject(recents[0].root)`; on `ApiError` show the picker
  with the error banner instead of crashing.

## Files

- `crates/sls-ui/web/src/api.ts` — add the two functions above.
- `crates/sls-ui/web/src/recents.ts` — new.
- `crates/sls-ui/web/src/components/ProjectSwitcher.tsx`, `ProjectPicker.tsx`,
  `DirectoryBrowser.tsx`, `Recents.tsx` — new.
- `crates/sls-ui/web/src/App.tsx` — wire state, auto-reopen, empty simulation state
  ("No simulations yet" card in the main pane).
- `crates/sls-ui/web/src/styles.css` — picker/breadcrumb/row styles per the design page.

## Code to write

Key contracts (bodies follow the design page; visual details must match it):

```ts
export type Listing = {
  path: string;
  parent: string | null;
  entries: { name: string; is_dir: boolean }[];
};
export type Project = { id: string; root: string; name: string };

export function listDirectory(path: string): Promise<Listing>; // GET /v1/fs?path=...
export function openProject(root: string): Promise<Project>; // POST /v1/projects {root}
```

`DirectoryBrowser` behavior: the `path` shown is the listing's canonical `path`; clicking a
directory row requests `path + "/" + name`; the `..` row requests `parent`; non-directory rows
are dimmed and unclickable (exactly the mockup's `notes.txt`); a rejected request renders the
`ApiError.detail` inline and keeps the previous listing.

`Recents` behavior: rows render `name` + root; clicking one calls `openProject` and closes the
picker; a failure renders the error inline.

## Test suite

Vitest, mocked `fetch`, one assertion per test (use cases B6–B10 plus story 8):

- `browses_into_a_subdirectory_and_back_via_the_parent`
- `updates_the_breadcrumb_when_the_directory_changes`
- `renders_files_as_not_selectable`
- `opens_the_selected_directory_as_a_project`
- `remembers_an_opened_project_in_recents_newest_first`
- `caps_the_recent_projects_list_at_ten`
- `auto_reopens_the_most_recent_project_on_load`
- `falls_back_to_the_picker_when_the_recent_project_directory_is_gone`
- `shows_the_api_error_inline_without_crashing`

## Acceptance criteria & definition of done

- [ ] The picker walks any directory the server can list, opens projects, and renders errors inline.
- [ ] Recents survive a page reload (same origin) and the last project auto-reopens; a deleted directory falls back cleanly.
- [ ] `mise run ui:check` and `mise run test:web` pass; `mise run fmt` and the full `mise run ci` are green locally after the last edit.
- [ ] The rendered picker matches `project-picker.html` (palette, rows, recents column).

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; ACCEPT with zero findings after round 3. The
merge is `a498758`; the final gate passed 21/21 stages (web 22/22, e2e 165/165). Round 1 ACCEPTED
with seven quality findings, rounds 2–3 closed the remaining test-intent gaps. Also fixed here: the
pre-existing `returns_a_detached_job_identifier` e2e flake (bounded `yield_now` terminal-state
poll). Blessed deviation (finding 5): the Open button opens the currently browsed directory rather
than a highlighted row — the ticket's DirectoryBrowser contract has no selection state; the
current-directory semantics are blessed as the contract.
