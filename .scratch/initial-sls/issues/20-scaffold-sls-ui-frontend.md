# 20: Scaffold the SLS UI frontend

**What to build:** a React + TypeScript application (Vite) with the approved dark shell — "SLS
UI" wordmark, empty project state — plus its toolchain: Node pinned via mise, dprint formatting
for TypeScript, ESLint, Vitest, and a committed, reproducible production build. This is the
frontend that later tickets grow; no simulation behavior lands here.

**Blocked by:** None (can start immediately).

**Status:** completed

> Read first: [the web UI specification](../18-web-ui.md) (Implementation Decisions and story
> 23), the three design pages in [`../18-web-ui-design/`](../18-web-ui-design/main.html) — the
> palette and typography below come from them verbatim — plus `mise.toml`, `dprint.json`,
> `_typos.toml`, and `docs/local-pipeline.md`.

## Goal & non-goals

**Goal.** `crates/sls-ui/web/` is a working Vite + React + TypeScript app: `npm run dev` serves
it, `npm run build` produces a deterministic `crates/sls-ui/dist/`, `npm run typecheck | lint |
test` pass, and the dist is committed so the Rust build stays Node-free. Node joins the mise
toolchain; nothing else changes.

**Non-goals.** No API calls beyond a placeholder health check, no project picker, no
simulation list, no Playwright. No changes to `pipeline.sh` (stage wiring is ticket 32).

## Architecture

- `crates/sls-ui/web/` — frontend source and `package.json`/`package-lock.json` (committed).
- `crates/sls-ui/dist/` — the committed production build (Vite output), later embedded by
  ticket 21.
- Design tokens copy the approved mockups exactly: background `#0e0f12`, panel `#15161a`,
  border `#26282e`, text `#e7e8ea`, muted `#989aa2`, accent `#22c55e`, running `#60a5fa`,
  queued `#d4a72c`, succeeded `#4ade80`, failed `#f87171`; monospace
  `ui-monospace, SFMono-Regular, Menlo, monospace`.
- Toolchain: npm (ships with the pinned Node); dprint TypeScript plugin for formatting (fits the
  existing single-formatter setup); ESLint with `typescript-eslint` for linting (strict, no
  `any`); Vitest + React Testing Library with a mocked `fetch` boundary for component tests.

## Files

- `mise.toml` — add `"node" = "22"` to `[tools]` (mise resolves and pins the exact version into
  `mise.lock`; regenerate with `mise install --locked` after editing).
- `crates/sls-ui/web/package.json`, `package-lock.json` — scripts: `dev`, `build`, `typecheck`
  (`tsc -b`), `lint` (`eslint src`), `test` (`vitest run`). Dependencies: `react`,
  `react-dom`; devDependencies: `vite`, `@vitejs/plugin-react`, `typescript`, `eslint`,
  `typescript-eslint`, `@eslint/js`, `eslint-plugin-react-hooks`, `vitest`, `@testing-library/react`,
  `@testing-library/jest-dom`, `jsdom`, `@types/react`, `@types/react-dom`.
- `crates/sls-ui/web/vite.config.ts` — React plugin; `build.outDir: "../dist"`, `emptyOutDir:
  true`; `publicDir: "../presets"` (preset assets land later, ticket 25).
- `crates/sls-ui/web/tsconfig.json` — `strict: true`, bundler module resolution, JSX
  `react-jsx`.
- `crates/sls-ui/web/vitest.config.ts` — environment `jsdom`, `setupFiles` with
  `@testing-library/jest-dom`.
- `crates/sls-ui/web/eslint.config.js` — flat config: `@eslint/js` + `typescript-eslint`
  strict + `react-hooks`; forbid `any`.
- `crates/sls-ui/web/src/styles.css` — the CSS custom properties above + base typography.
- `crates/sls-ui/web/src/main.tsx`, `src/App.tsx` — the shell: sidebar with the "S" mark and
  "SLS UI" title (as in `main.html`), main area with the empty state "Open project" card.
- `crates/sls-ui/web/src/api.ts` — typed `fetch` wrapper: `getJson<T>(path)`,
  `postJson<T>(path, body)`, each throwing `ApiError { status, code, detail }` parsed from the
  problem+json envelope; base URL is the same origin (paths start with `/`).
- `dprint.json` — add the TypeScript plugin via `dprint config add typescript` (pins the exact
  plugin URL and hash), add `"**/node_modules/**"`, `"**/package-lock.json"`,
  `"crates/sls-ui/dist/**"` to excludes.
- `_typos.toml` — add `"node_modules"` and `crates/sls-ui/dist` to `extend-exclude` (with the
  established comment style).
- `mise.toml` — new tasks: `ui:install` (`npm ci` in `crates/sls-ui/web`), `ui:dev`
  (`npm run dev`), `ui:build` (`npm run build`), `ui:check` (`npm run typecheck && npm run
  lint`), `test:web` (`npm run test`), `ui:verify-dist` (see below). **Replace the
  ticket-32 guards:** the `ui:check`, `test:web`, and `ui:verify-dist` tasks currently skip
  while `crates/sls-ui/web/package.json` is absent; once this ticket creates the scaffold, make
  them unconditional (drop the `if [ -f ... ]` wrappers and run the real commands).
- `.config/ci/verify-ui-dist.sh` — new script: `npm ci`, build into a temporary directory, and
  `diff -r` it against `crates/sls-ui/dist`; nonzero on any difference. Follow the existing
  shell style (shfmt + shellcheck scan `.config/ci/*.sh`).
- `docs/development.md` — one short paragraph: frontend tooling, `ui:*` tasks, Node requirement
  scope ("Node is required only for frontend development and browser tests; the Rust build and
  the runtime stay Node-free").

## Code to write

The shell in `App.tsx` (structure only — copy visual details from `18-web-ui-design/main.html`):

```tsx
export function App() {
  return (
    <div className="shell">
      <aside className="sidebar">
        <header className="brand">
          <span className="mark">S</span>
          <span className="title">SLS UI</span>
          <span className="version">v0.1</span>
        </header>
        {/* project switcher, New Simulation, filters, and the simulation list land in later tickets */}
      </aside>
      <main className="content">
        <section className="empty-state">
          <h1>Open project</h1>
          <p>Pick a folder on this machine to see its simulations.</p>
        </section>
      </main>
    </div>
  );
}
```

`api.ts` exact contract:

```ts
export class ApiError extends Error {
  constructor(readonly status: number, readonly code: string, readonly detail: string) {
    super(`${code}: ${detail}`);
  }
}

export async function getJson<T>(path: string): Promise<T>; // fetch, throw ApiError on !ok
export async function postJson<T>(path: string, body: unknown): Promise<T>; // JSON content-type
```

Both functions parse `application/problem+json` error bodies into `ApiError`; a network failure
rethrows the original error (ticket 31 renders it).

## Test suite

- Vitest (`src/App.test.tsx`): `renders_the_brand_and_empty_project_state` — one assertion per
  test, verb-led names, no snapshots.
- Vitest (`src/api.test.ts`): `parses_a_problem_response_into_an_api_error`,
  `rethrows_a_network_failure_as_the_original_error` — use a mocked `fetch` that the test
  replaces; never call a real server.

## Acceptance criteria & definition of done

- [ ] `mise run ui:check`, `mise run test:web`, `mise run ui:build`, and `mise run ui:verify-dist` all pass locally.
- [ ] `crates/sls-ui/dist/` is committed and reproducible (`ui:verify-dist` green).
- [ ] `mise run fmt` formats the new TypeScript through dprint; `mise run lint:spelling` stays clean; `mise run ci` is green locally (ui stages are not in the pipeline yet, so their tasks must pass when run directly).
- [ ] `mise.lock` regenerated and committed with the pinned Node; `ci:preflight` still passes (`mise ls --missing` is empty after `mise install --locked`).

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT with zero findings after the second
round. The merge is `c41b810`; the final gate passed 21/21 stages from a node_modules-free state.
Round 1 found seven findings (no npm ci on clean checkouts, unignored node_modules/tsbuildinfo,
missing direct vite dependency, a four-assertion test, missing prescribed shell test, stale guard
docs, unpinned dprint TypeScript plugin) — all fixed and independently verified in round 2. The
four modified `.scratch` issue files in the commit are formatting-only dprint side effects of the
TypeScript plugin (markdown fenced-code formatting).
