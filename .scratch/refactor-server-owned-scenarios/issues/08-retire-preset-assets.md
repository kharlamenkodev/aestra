# 08: Stop generating and serving preset JSON and JSONL

**What to build:** The browser can open the embedded UI and launch either catalog scenario. A direct request for any of the four former configuration and tick assets receives the server's ordinary unknown-asset response.

**Blocked by:** 06's conversion of the crossing numerical test to catalog launch, and 10, Launch browser scenarios from the catalog, which moves the browser submission and Playwright setup off the four assets. Can land before or after 07. The CLI translator still has a consumer until 12.

**Status:** ready-for-agent

## Architecture

Today Vite copies the contents of `crates/sls-ui/presets/` into the distribution because `publicDir` points there. The embed script walks that distribution and emits one Rust lookup arm per file. The server's `Routes::serve_web` serves the entry page at the root and otherwise performs an exact asset lookup. Removing the four files from this chain makes the ordinary 404 path do the work. A route-specific denylist would still ship the bytes.

The generator lives in `sls-scenario` beside the translator used by the CLI. Remove the output-to-files operation here. The catalog already embeds the two canonical TOML documents directly. Ticket 09 removes what remains of the translation crate.

## Implementation order and files

1. Confirm the ticket 10 cutover in the browser sources and tests. Check `crates/sls-ui/web/src/presets.ts`, the New Simulation modal and `web/tests/helpers/sls.ts` for live fetches. A working dialog alone is insufficient if Playwright setup still fetches `ticks.jsonl`. Confirm the 30,000-tick Rust test now launches by catalog ID. Fix a remaining caller in its owning migration before deleting inputs.
2. In `crates/sls-scenario/src/lib.rs`, remove `WritesPresetAssets` and `PresetAssetsWriter` plus imports used only by file generation. Remove `src/bin/sls-preset-assets.rs`, its explicit `[[bin]]` manifest entry and `tests/presets.rs`, which exercises that binary and the committed asset bytes. Keep `Translation`, `ScenarioTranslator`, `Translated`, ordered JSON-line translation and its validation while the CLI consumes them. Remove the crate's `tempfile` dev-dependency if its last use was in the deleted tests. If dependency edges change, refresh `Cargo.lock` narrowly.
3. Remove the two source files in each of `crates/sls-ui/presets/move-away/` and `crates/sls-ui/presets/perpendicular-crossing/`. In `crates/sls-ui/web/vite.config.ts`, remove the custom preset `publicDir` setting. Keep the current output directory and clean-output behavior. Remove the obsolete preset-directory exclusions in `dprint.json` and `_typos.toml`. Update the generator description in the `sls-scenario` row of `README.md` if that row still exists.
4. Run `mise run ui:install` if dependencies are missing, then `mise run ui:build`. This invokes Vite and then `crates/sls-ui/scripts/embed.mjs`. Include the resulting deletions under `crates/sls-ui/dist/` and regenerated `crates/sls-ui/src/assets_generated.rs` in the same change. Keep the build script's generic directory walk. Inspect the diff for accidental changes to the app shell or unrelated assets.
5. Update the old positive preset test in `crates/sls-ui/src/lib.rs`. In `crates/sls-server/tests/http/web.rs`, exercise each former URL through the real service. Its `WebAsset` observation already reads the status, media type and problem detail. Expose the problem `code` in the test observation if needed. The HTTP assertion should identify the failing URL. Keep the existing positive root and hashed-asset cases.

## Test cases

| GET request                                    | Expected response                                             |
| ---------------------------------------------- | ------------------------------------------------------------- |
| `/move-away/configuration.json`                | 404, `application/problem+json`, `route_not_found`            |
| `/move-away/ticks.jsonl`                       | Same unknown-asset problem                                    |
| `/perpendicular-crossing/configuration.json`   | Same unknown-asset problem                                    |
| `/perpendicular-crossing/ticks.jsonl`          | Same unknown-asset problem                                    |
| `/` and a hashed asset referenced by the shell | 200 with the corresponding HTML, JavaScript or CSS media type |
| `/v1/scenarios`                                | Both catalog IDs and their metadata                           |

Use the existing catalog launch and Playwright runs to verify both scenarios. The crossing CSV assertion from 06 supplies the numerical check. For distribution verification run `mise run ui:verify-dist`, which compares a fresh Vite build to committed files. Compile and exercise `StaticAssets` as well: the dist comparison alone does not check the generated Rust index.

## Acceptance criteria

- [ ] All four GETs return the structured 404 and both catalog scenarios are still launchable. The web root and its shipped assets load.
- [ ] The four source assets, four distribution copies, their Rust embed entries, writer and generator executable are removed. A clean UI rebuild reproduces the committed distribution.
- [ ] While the CLI translator is still a consumer, its crate and translation tests build and pass. Neither canonical TOML nor the numerical reference values change.
- [ ] After the final implementation edit, run `mise run fmt` and `mise run ci`. Record the result and check the changed test fixtures against EO and Angry Tests separately.
