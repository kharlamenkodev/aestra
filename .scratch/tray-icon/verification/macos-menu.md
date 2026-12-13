# macOS menu bar companion — native acceptance evidence

Status: **PENDING — no macOS desktop/GUI session is available in hosted CI or on the Linux
development host. Every native outcome below is marked pending until this procedure is executed on
a real desktop Mac. This record is evidence for the tray feature only; it is not part of the
feature contract.**

Ticket: [10 — Deliver the installed macOS tray and native acceptance evidence](../issues/10-installed-macos-acceptance.md).
Specification: [spec.md](../spec.md).

## Environment record (fill in during the manual run)

| Field               | Value |
| ------------------- | ----- |
| Machine model       | _pending_ |
| macOS version       | _pending_ |
| Xcode / SDK version | _pending_ |
| Rust toolchain      | _pending_ (`rust-toolchain.toml` pin at run time) |
| Commit under test   | _pending_ |
| Build profile       | _pending_ (`cargo build --release -p sls-cli` or `cargo install --path crates/sls-cli --locked`) |
| Display scale       | _pending_ (1x / 2x Retina) |
| Appearance          | _pending_ (light / dark) |
| VoiceOver version   | _pending_ |

## Preparation

1. Install Aestra (the primary `aestra` executable plus the `sls` compatibility alias) into an
   isolated location from the commit under test:
   `cargo install --path crates/sls-cli --locked --root "$(mktemp -d)/prefix"`.
   (The automated e2e coverage instead copies the freshly built `CARGO_BIN_EXE_sls` artifact into
   an isolated root — a copied build artifact, not the `cargo install` package; both routes
   exercise the same single embedded-asset executable.)
2. Run every launch below **from a temporary directory outside the checkout** with an isolated
   runtime: `export SLS_RUNTIME_DIR="$(mktemp -d)"`. The binary embeds all Aestra Cell Mesh artwork
   (`include_bytes!`); no `.scratch`, working-directory, or home-cache asset lookup exists to
   prepare.

## Procedure and outcomes

| # | Step                                                   | Expected result                                              | Outcome   | Evidence (screenshot/recording ref) |
| - | ------------------------------------------------------ | ------------------------------------------------------------ | --------- | ----------------------------------- |
| 1 | `aestra ui` (or `sls ui` compatibility alias; installed copy, isolated runtime) | One Aestra Cell Mesh template icon appears in the menu bar after readiness | _pending_ | _pending_ |
| 2 | Click the icon                                         | Menu opens with the large Cell Mesh symbol, "Aestra server", status line, one version row | _pending_ | _pending_ |
| 3 | Inspect the open menu at 1x and 2x (Retina)            | Cell Mesh proportions with all three open cells, title/status alignment, green indicator, one version row; no clipping; small-icon legibility; no editorial caption or preview strips | _pending_ | _pending_ |
| 4 | Switch light ↔ dark appearance, reopen the menu        | Icon, text, and indicator remain legible in both             | _pending_ | _pending_ |
| 5 | With the menu open, `kill -STOP` the server, wait > 5 s | Status goes neutral `Unknown`, version row shows unavailable while the menu stays open and responsive | _pending_ | _pending_ |
| 6 | `kill -CONT` the server                                | Green `Running` and the verified version recover on the same boot | _pending_ | _pending_ |
| 7 | Dismiss the menu (click away / Escape)                 | Menu dismisses normally; server and any Jobs keep running    | _pending_ | _pending_ |
| 8 | VoiceOver over the open menu                           | "Aestra server" label, "Aestra server status", status line, and version are announced in reading order | _pending_ | _pending_ |
| 9 | `sls server shutdown`                                  | Icon disappears; companion exits on the confirmed stop       | _pending_ | _pending_ |
| 10 | Immediately restart `sls ui`                          | Exactly one new icon bound to the new boot; no mixed boot/version state; the delayed old companion does not re-green | _pending_ | _pending_ |

## Automated checks executed on the Mac (paste the run IDs / logs)

| Check                                                                                        | Command                                                                              | Result    | Log reference |
| -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ | --------- | ------------- |
| Native-target lint                                                                           | `mise run clippy:native`                                                             | _pending_ | _pending_     |
| Full test suite                                                                              | `mise run test`                                                                      | _pending_ | _pending_     |
| Installed appearance e2e                                                                     | `cargo nextest run -p sls-cli --test e2e -E 'test(loads_the_tray_from_an_installed_executable_outside_the_checkout)'` | _pending_ | _pending_ |
| Lease handoff e2e                                                                            | `cargo nextest run -p sls-cli --test e2e -E 'test(hands_the_tray_lease_to_a_replacement_server)'`                     | _pending_ | _pending_ |
| Portable installed serve/shutdown e2e                                                        | `cargo nextest run -p sls-cli --test e2e -E 'test(serves_the_verified_boot_from_the_installed_build) or test(stops_the_installed_servers_boot_cleanly)'` | _pending_ | _pending_ |

## Pipeline references

| Pipeline                  | Run | Result    |
| ------------------------- | --- | --------- |
| Linux `mise run ci`       | _pending_ | _pending_ |
| macOS CI job (headless)   | _pending_ | _pending_ (builds/checks native target; no GUI claimed) |

## Remaining blockers

- We assume hosted `macos-15` runners have no usable GUI session (this cannot be demonstrated
  from a Linux host): they can compile and lint the native target (`mise run clippy:native`) but
  cannot demonstrate any row above marked _pending_.
- Steps 1–10 require a genuine graphical login session on a desktop Mac.
- Signing, notarization, marketplace publication, login auto-start, and non-macOS tray
  implementations are out of scope for this record.
