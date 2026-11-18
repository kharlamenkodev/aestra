# 22: List directories for the project picker

**What to build:** a new read-only endpoint `GET /v1/fs?path=<absolute dir>` returns the
directory's sorted entries (`{name, is_dir}`), its canonical path, and its parent, so the UI can
browse this machine's folders. Defaults to the user's home; rejects relative paths, `..`
segments, symlinked paths, and non-directories with a structured `422 invalid_path`.

**Blocked by:** None (can start immediately).

**Status:** completed

> Read first: `crates/sls-server/src/service.rs` (route arms, the `ExportQuery` query-parsing
> pattern, `Problem`), `crates/sls-server/src/discovery.rs` (`UserRuntime` — where `HOME` is
> already read), `crates/sls-cli/src/main.rs` and `monitor.rs` (who constructs the service),
> `docs/api/openapi.yaml` + `docs/api/implemented-openapi.json` (endpoint declaration pattern),
> and `docs/api/server-api.md`.

## Goal & non-goals

**Goal.** One listing endpoint with the exact contract above, documented in the OpenAPI pair and
server prose, tested at the HTTP seam including traversal/symlink rejection (use case B8's
underpinning; the picker UI consumes this in ticket 23).

**Non-goals.** No create/rename/delete, no recursive listing, no file contents, no
authentication, no UI work. No new capability flag — the endpoint is documented, not flagged.

## Architecture

- A `LocalLister` object binds the user's home directory (a collaborator, injected — the server
  must not read `HOME` itself; `main.rs` already resolves it). Its `listing` behavior validates
  and reads the directory. Symlinks are refused two ways: the requested path's canonical form
  must equal the lexical form (a symlink anywhere in the chain changes it), and entry
  `file_type()` is taken without following links, so a symlinked subdirectory appears as
  non-selectable.
- The route arm parses the `path` query parameter with percent-decoding; an absent or empty
  value selects the home.
- `HttpService::new` gains the home collaborator (third parameter). Update every construction
  site: the CLI `Action::Serve`, `tests/support/resources.rs`, and any test constructing the
  service directly.

## Files

- `crates/sls-server/src/fs.rs` — new: `Entry`, `Listing`, `DirectoryListing` trait, `LocalLister`.
- `crates/sls-server/src/service.rs` — literal route arm, a small `ListingQuery`, the new
  constructor parameter, `mod fs;` declaration.
- `crates/sls-cli/src/main.rs` / `src/monitor.rs` — pass the home into `HttpService`.
- `crates/sls-server/tests/support/resources.rs` — pass a temporary home.
- `docs/api/openapi.yaml` + `docs/api/implemented-openapi.json` — the `/v1/fs` path with query
  parameter, `Listing` schema, and `Problem` responses (keep both files identical, as the
  contract requires).
- `docs/api/server-api.md` — a new section with the request/response shapes and error codes.

## Code to write

`crates/sls-server/src/fs.rs` (core; constructors bind only):

```rust
//! Read-only directory listing for the project picker.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::Failure;

/// One entry of a listed directory.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
}

/// The listing document for one directory.
#[derive(Debug, Serialize)]
pub struct Listing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
}

/// Lists directories on the server machine, never following symlinks.
pub trait DirectoryListing {
    fn listing(&self, requested: &str) -> Result<Listing, Failure>;
}

/// A lister bound to the user's home directory.
pub struct LocalLister<'a> {
    home: &'a Path,
}

impl<'a> LocalLister<'a> {
    pub fn new(home: &'a Path) -> Self {
        Self { home }
    }
}

impl DirectoryListing for LocalLister<'_> {
    fn listing(&self, requested: &str) -> Result<Listing, Failure> {
        let selected = if requested.is_empty() {
            self.home.to_path_buf()
        } else {
            let candidate = Path::new(requested);
            if !candidate.is_absolute() {
                return Err("the listing path must be absolute".into());
            }
            if candidate.components().any(|component| component.as_os_str() == "..") {
                return Err("the listing path must not contain ..".into());
            }
            candidate.to_path_buf()
        };
        let canonical = selected.canonicalize().map_err(|error| -> Failure {
            format!("cannot access {selected:?}: {error}").into()
        })?;
        if canonical != selected {
            return Err("the listing path must not traverse symlinks".into());
        }
        if !canonical.is_dir() {
            return Err("the listing path is not a directory".into());
        }
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&canonical)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type()?.is_dir();
            entries.push(Entry { name, is_dir });
        }
        entries.sort_by(|left, right| right.is_dir.cmp(&left.is_dir).then_with(|| left.name.cmp(&right.name)));
        let parent = canonical.parent().filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_string_lossy().into_owned());
        Ok(Listing { path: canonical.to_string_lossy().into_owned(), parent, entries })
    }
}
```

In `service.rs`: literal arm

```rust
("GET", "/v1/fs") => {
    let requested = ListingQuery::new(query).path();
    match LocalLister::new(self.home).listing(requested) {
        Ok(listing) => Reply::new(200, listing, false),
        Err(error) => Problem::new(422, "invalid_path", &format!("{error}")).reply(),
    }
}
```

with `ListingQuery` built exactly like `ExportQuery` (split on `&` and `=`, percent-decode the
`path` value; empty/missing → `""`). `Routes`/`HttpService` gain `home: &'a Path`; the CLI
resolves it once in `main.rs` (where `HOME` is already read for `UserRuntime`) and threads it
through `Application`.

## Test suite

HTTP seam (`crates/sls-server/tests/http/fs.rs`, included from `http.rs` like the other
submodules; use temp directories — canonicalize the fixture path before passing it, since
`/tmp` is a symlink on macOS):

- `lists_a_directory_sorted_directories_first`
- `defaults_to_the_home_directory_without_a_query`
- `reports_the_parent_path_of_the_listed_directory`
- `rejects_a_relative_path_as_invalid_path`
- `rejects_a_dot_dot_segment_as_invalid_path`
- `rejects_a_symlinked_path_as_invalid_path`
- `rejects_a_file_path_as_invalid_path`
- `decodes_percent_escaped_path_names`
- `keeps_listing_entries_without_following_symlinks` (a symlinked subdirectory entry reports
  `is_dir: false`)

## Acceptance criteria & definition of done

- [ ] The endpoint behaves per contract for valid, empty, relative, `..`, symlinked, and non-directory paths.
- [ ] OpenAPI YAML and served JSON stay identical and document `/v1/fs`; the `CapabilitySchema`/`advertises_only_supported_capabilities` tests remain green (no flag was added).
- [ ] `mise run fmt`, `mise run lint:spelling`, and the full `mise run ci` pass locally after the last edit.
- [ ] EO review: `LocalLister` binds only; errors carry the cause text; the query object is a boundary record.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT with zero findings after round 2. The
merge is `759a649` (plus `f8fb522` carrying the ticket-21 verify-ui-dist script fix that remained
uncommitted); the final gate passed 21/21 stages with 1112/1112 instrumented tests. Round 1 found
three findings — the default-home path applied the symlink check inconsistently, the OpenAPI pair
used the non-3.1 `nullable: true`, and `Reply::new` serialized with `expect` inside its constructor
— all fixed and independently verified. Accepted deviations: `mod fs;` declared in `lib.rs` per the
file layout, and the home collaborator threaded as an optional value so non-serve CLI paths need
no `HOME`.
