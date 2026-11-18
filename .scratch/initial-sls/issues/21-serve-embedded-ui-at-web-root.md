# 21: Serve the embedded UI at the web root

**What to build:** the shared loopback server serves the committed SLS UI build at `/` — the
index page and its hashed assets with correct content types — while `/v1/*` behaves exactly as
before. `GET /` today returns `404 route_not_found`; after this ticket a browser at the server
address sees the app shell from ticket 20.

**Blocked by:** [20: Scaffold the SLS UI frontend](20-scaffold-sls-ui-frontend.md).

**Status:** completed

> Read first: `crates/sls-server/src/service.rs` (routing match, `Reply`/`Reply::attachment`,
> `Reply::send` conventions), `crates/sls-server/tests/support/resources.rs` and
> `tests/http.rs` (owned-server pattern, the `advertises_the_exact_buffered_response_length`
> test), and the specification's story 23 (committed, reproducible assets; no Node in the Rust
> build).

## Goal & non-goals

**Goal.** A Rust `sls-ui` library crate embeds the committed `dist/` at compile time (no Node in
the Rust build) behind a small asset interface; the server routes any `GET` that is not under
`/v1` to it. Content types, `Cache-Control: no-store`, and exact `Content-Length` follow the
existing response conventions. Missing assets get the standard `404 route_not_found` problem.

**Non-goals.** No `/v1/fs` (ticket 22), no SPA client-side routing, no caching changes, no
changes to existing `/v1` behavior or its tests.

## Architecture

- `crates/sls-ui` becomes a two-part crate: the frontend (from ticket 20) plus a small Rust
  library. The library exposes an asset source trait; the server depends on the library and
  routes through it. The server therefore knows nothing about UI internals.
- Vite emits hashed filenames; a small Node script (run as part of `ui:build`) regenerates
  `crates/sls-ui/src/assets_generated.rs` — a lookup from URL path to
  `(include_bytes!(...), content_type)` — and that file is committed like the dist itself.
- Routing: the existing fallback `_` arm currently answers every non-`/v1/projects` path with
  `404 route_not_found`. Add a `GET` web-root branch there; the asset lookup is exact-match, so
  path traversal cannot exist (a `..` path simply has no match).

## Files

- `crates/sls-ui/Cargo.toml` — new library crate (private, no runtime dependencies).
- `crates/sls-ui/src/lib.rs` — asset interface + `StaticAssets`.
- `crates/sls-ui/src/assets_generated.rs` — generated lookup (committed).
- `crates/sls-ui/scripts/embed.mjs` — regenerates `assets_generated.rs` from `dist/`.
- `crates/sls-ui/web/package.json` — add `embed` script (`node ../scripts/embed.mjs`), run it
  inside `build` (`vite build && npm run embed`).
- `Cargo.toml` — add `crates/sls-ui` to workspace members.
- `crates/sls-server/Cargo.toml` — add the `sls-ui` path dependency.
- `crates/sls-server/src/service.rs` — hold an asset collaborator; route non-`/v1` `GET`s to it.
- `mise.toml` — add `sls-ui` to the crate list of the `test:unit` per-crate loop (ticket 32
  introduced the loops); this ticket must therefore give the `sls-ui` library at least one
  real unit test (see below) so the stage's no-tests rule passes.
- `crates/sls-server/tests/support/resources.rs` — construct the server with the static assets.
- `docs/api/server-api.md` — document the web root under the implemented operations.

## Code to write

`crates/sls-ui/src/lib.rs`:

```rust
//! Compile-time-embedded SLS UI assets for the shared server.

/// One served asset: bytes and its content type.
#[derive(Debug, Clone, Copy)]
pub struct Asset {
    pub bytes: &'static [u8],
    pub content_type: &'static str,
}

/// Serves the embedded UI by exact URL path.
pub trait AssetSource {
    fn entry(&self) -> Asset;
    fn asset(&self, path: &str) -> Option<Asset>;
}

/// The committed `dist/` build embedded at compile time.
pub struct StaticAssets;

include!("assets_generated.rs");

impl AssetSource for StaticAssets {
    fn entry(&self) -> Asset {
        Asset { bytes: include_bytes!("../dist/index.html"), content_type: "text/html; charset=utf-8" }
    }

    fn asset(&self, path: &str) -> Option<Asset> {
        lookup(path)
    }
}
```

`scripts/embed.mjs` walks `dist/` recursively and writes a `pub fn lookup(path: &str) ->
Option<Asset>` with one `match` arm per file, mapping the URL path (`/assets/index-abc123.js`)
to `include_bytes!("../dist/assets/index-abc123.js")` and a content type chosen from the
extension: `html` → `text/html; charset=utf-8`, `js` → `application/javascript`, `css` →
`text/css; charset=utf-8`, `svg` → `image/svg+xml`, `json` → `application/json`, `map` →
`application/json`, everything else → `application/octet-stream`.

In `service.rs`:

- `Routes<'a>` gains `web: &'a dyn AssetSource`; `HttpService` gains the same collaborator and
  its constructor becomes `pub fn new(directory: &Path, web: &'a dyn AssetSource) -> Self`.
- In the fallback `_` arm, before the final `route_not_found` reply, add:

```rust
if method == "GET" && path != "/v1/openapi.json" {
    return self.web(path);
}
```

where the exact-literal `("/v1/openapi.json")` arm above keeps serving the contract:

```rust
fn web(&self, path: &str) -> Reply {
    let asset = if path == "/" || path.is_empty() {
        self.web.entry()
    } else {
        match self.web.asset(path) {
            Some(asset) => asset,
            None => return Problem::new(404, "route_not_found", "Unknown asset").reply(),
        }
    };
    Reply::attachment(asset.bytes, asset.content_type, Vec::new())
}
```

`Reply::attachment` is the existing constructor (exact `Content-Length` + `no-store` through the
central `Reply::send`). Update every `HttpService::new` call site: the CLI `Action::Serve` in
`crates/sls-cli/src/monitor.rs` (pass `&sls_ui::StaticAssets`), and the test support
`resources.rs`.

## Test suite

- Unit (`crates/sls-ui/src/lib.rs`, `#[cfg(test)]` — required so the crate passes the `test:unit`
  stage's no-tests rule): `serves_the_entry_page_as_html`, `finds_a_hashed_asset_with_its_content_type`,
  `rejects_an_unknown_asset_path`.
- `crates/sls-server/tests/http.rs` (or a new `tests/http/web.rs` included the same way):
  `serves_the_ui_index_at_the_web_root` (200, `text/html`, body contains `SLS UI`),
  `serves_a_hashed_asset_with_its_content_type` (the JS asset from `dist`, 200,
  `application/javascript`, exact `Content-Length` per the existing pattern),
  `rejects_an_unknown_asset_as_route_not_found` (404 problem envelope),
  `keeps_the_v1_api_working_when_the_web_root_exists` (`/v1/health` unchanged),
  `answers_a_traversal_path_with_route_not_found` (`/../Cargo.toml` and similar never match an
  asset), `sends_no_store_for_the_web_root` (header `Cache-Control: no-store`).

## Acceptance criteria & definition of done

- [ ] A browser at the running server's root renders the committed SLS UI shell; `GET /` is no longer `404`.
- [ ] `/v1/*` responses are byte-identical to before this ticket (existing suites green).
- [ ] The embedded lookup is regenerated by `ui:build` and the regenerated file is committed; `ui:verify-dist` still passes.
- [ ] `mise run fmt`, `mise run lint:spelling`, and the full `mise run ci` pass locally after the last edit.
- [ ] EO review: the server holds the asset source behind a narrow trait; no UI knowledge leaks into `service.rs` beyond the two routing lines.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT with zero findings after round 2. The
merge is `fb4a49d`; the final gate passed 21/21 stages with 1102/1102 instrumented tests and
`sls-ui` at 100% coverage. Round 1 found one finding — the web fallback leaked into unknown `/v1`
GETs — fixed by restricting the fallback to non-`/v1` paths with a body-level regression test.
Four accepted deviations: the vite-build/embed script split (npm arg-forwarding), the
`Reply::attachment` `to_vec()` conversion, the secondary constructors taking the collaborator,
and the documented `pub fn lookup`.
