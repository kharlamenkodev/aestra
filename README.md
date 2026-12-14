<picture>
  <source
    media="(prefers-color-scheme: dark)"
    srcset="docs/brand/assets/lockups/aestra-logo-dark.svg"
  >
  <img
    alt="Aestra — Cell Mesh logo"
    src="docs/brand/assets/lockups/aestra-logo-light.svg"
    width="320"
  >
</picture>

# Aestra

**A Rust-based 5G NR system-level simulator for reproducible wireless network experiments.**

_Reproducible wireless network experiments._

[![CI](https://github.com/kharlamenkodev/system-level-simulator/actions/workflows/ci.yml/badge.svg)](https://github.com/kharlamenkodev/system-level-simulator/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/kharlamenkodev/system-level-simulator)](https://github.com/kharlamenkodev/system-level-simulator/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-1D2329)](#license)

Aestra's current version models one-gNodeB downlink experiments with antenna patterns,
deterministic UMa LOS propagation, link budgets, and bounded PDSCH delivery; downlink-only
operation is a current-version limitation rather than the project's permanent scope. The primary
command is `aestra`, with `sls` retained as a compatibility alias over the same implementation,
Project store, and shared server. The browser UI and macOS tray companion present the same Cell
Mesh identity.

**Contents:** [Install](#install) · [First Job](#first-job) · [Implemented models](#implemented-models-and-functions) ·
[Worked example](#worked-example) · [Result workflow](#result-workflow) · [Current limitations](#current-limitations) ·
[Future direction](#future-direction) · [Development](#development-and-contribution) · [License](#license)

## Install

Prebuilt support covers Linux x86_64 (`x86_64-unknown-linux-gnu`) and macOS on Apple Silicon
(`aarch64-apple-darwin`); no other operating system or architecture is published. Building,
installing, and running Aestra requires no Node.js or Python runtime.

### Prebuilt installer

```sh
curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/system-level-simulator/main/install.sh | sh
```

The installer downloads the release metadata and archive, verifies the archive against
`sha256sums.txt` before extracting or replacing any file, then installs mode-`0755` commands and
`THIRD_PARTY_LICENSES.md` into `~/.local/bin` (override with `SLS_INSTALL_DIR`). If that directory is
not on `PATH`, it appends the export line once when your `.bashrc` or `.zshrc` already exists and
otherwise prints the line for you to add manually. Re-running the same command updates the binaries
in place without moving Projects, Results, or runtime configuration (`$SLS_RUNTIME_DIR`, default
`~/.local/state/sls`).

- **Branded archives (`aestra-<target>.tar.gz`, prepared):** the packaging and installer support
  are implemented, but no branded prebuilt release has been published yet. When published, each
  archive installs both `aestra` (primary) and `sls` (compatibility alias).
- **Currently published `v0.1.0` (`sls-<target>.tar.gz`, legacy):** predates the rename and
  installs `sls` only; the installer reports that this build does not yet include `aestra`.

To run the current source with the Aestra identity today, use the source install below. See
[build and run](docs/build-and-run.md#install) for archive layout and failure behavior.

### From source

Install [mise](https://mise.jdx.dev/installing-mise.html), Rust via
[rustup](https://rustup.rs/) (pinned in `rust-toolchain.toml`), Git, and a native compiler/linker
(on Debian/Ubuntu: `build-essential`). Then, from the repository root:

```sh
mise trust
mise install --locked
mise run install        # cargo install --path crates/sls-cli --locked -> ~/.cargo/bin
```

Or install directly with Cargo into a chosen prefix:

```sh
cargo install --path crates/sls-cli --locked                        # ~/.cargo/bin/aestra and sls
cargo install --path crates/sls-cli --locked --root "$HOME/.local"  # $HOME/.local/bin/aestra and sls
```

Both entry points run the same command implementation over the same Project store and shared
loopback server, so existing scripts, Projects, Results, and runtime configuration continue to
work. Node is needed only for frontend development and Playwright browser tests. The optional
`vl-convert` renderer (pinned in `mise.toml`) is used solely by the offline `aestra plot` command.

## First Job

Both the **CLI** and the **browser UI** are first-class frontends over one shared loopback server
(default `http://localhost:8935`, configurable via `SLS_PORT` or `server.toml`). Until a branded
release is published, the prebuilt installer provides `sls` only, so substitute `sls` for `aestra`
in these steps (or use the source install above). Run the CLI steps after installing, or substitute
`mise exec -- cargo run -p sls-cli -- <args>` from a checkout:

```sh
# 1. Create the directory (project init requires an existing directory), then initialize .sls/
mkdir -p ~/aestra-demo
aestra project init --project ~/aestra-demo

# 2. Inspect the Catalog; discovers or starts the shared loopback server
aestra scenario ls

# 3. Launch a bundled Scenario as a Job and wait for completion (prints Job id + summary)
aestra run move-away --project ~/aestra-demo

# 4. List Jobs and inspect the frozen configuration and Provenance
aestra ps --project ~/aestra-demo
aestra inspect <job-id> --project ~/aestra-demo

# 5. Locate the self-describing CSV Result and render a static plot offline
ls ~/aestra-demo/.sls/jobs/<job-id>.csv
aestra plot <job-id> docs/examples/first-job/snr-vs-distance.vl.json \
  --project ~/aestra-demo --format png --output snr-vs-distance.png

# 6. Stop the shared server explicitly when finished (refused while Jobs are active)
aestra server shutdown
```

Step 5 uses the Plot spec from a source checkout (or your own copy of the spec) and requires
the optional `vl-convert` renderer (`mise install --locked`); prebuilt archives ship only the
binaries and license notices.

To use the **browser** instead, run `aestra` (or `aestra ui`, or `sls ui`): it starts or reuses the
same server and opens the Aestra UI in your default browser. Pick the existing `~/aestra-demo`
directory in the project picker, click **New Job**, choose one of the four bundled Scenarios — **Move Away**
(`move-away`), **Perpendicular Crossing** (`perpendicular-crossing`), **Two UEs** (`two-ue`), or
**Throughput Falloff** (`throughput-falloff`) — and follow live progress, the frozen resolved
configuration, and Provenance. Work submitted in the browser appears in `aestra ps` and vice versa;
closing the tab never stops the server or its Jobs. For full command and tray details, see
[build and run](docs/build-and-run.md).

## Implemented models and functions

Each model is pinned to an explicit contract and validated against independent reference fixtures;
see [the science contracts](docs/science/) and [reference provenance](docs/science/reference/).

| Area                   | Implemented behavior and supported bounds                                                                                                                                                                                                                                                                 |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Element pattern        | TR 38.901 V19.1.0 Table 7.3-1 scalar power pattern (dBi). Defaults: 8 dBi peak, 65°/65° horizontal/vertical 3 dB beamwidths, 30 dB caps. Configurable envelope: H beamwidth [1, 360]°, V [1, 180]°, peak [−100, 100] dBi, caps [0, 100] dB.                                                               |
| Rectangular arrays     | Uniform 1–8 × 1–8 panels (default 4×4 gNodeB, 1×1 UE), 0.1–1λ spacing (default 0.5λ), unit-norm weights, plane-wave far-field gate, exact SI `c = 299792458` m/s.                                                                                                                                         |
| Orientation & steering | Right-handed intrinsic z–y–x rotations (bearing, downtilt, slant in [−180, 180]°), zenith [0, 180]°, azimuth [−180, 180]°, opposite UE look direction. Electrical steering: `geometric` toward the peer (default gNodeB), `local-boresight` (default UE), or explicit `global-direction`.                 |
| UMa LOS path loss      | Deterministic TR 38.901 Table 7.4.1-1 (`pl1` / `pl2` across the 560 m breakpoint at 3.5 GHz), rounded `c = 300000000` m/s. Bounds: 10–5000 m horizontal separation, BS height exactly 25 m, UE height [1.5, 13) m, carrier strictly (0.5, 100) GHz. No shadow fading or stochastic environment selection. |
| Link budget            | `Pr = Pt + Gt + Gr − PL`; thermal noise `N = k·B·(Tsource + Te)` with `Te = 290·(10^(NF/10) − 1)`; `SNR = Pr − N`. Defaults: 46 dBm conducted power, 20 MHz rectangular bandwidth, 290 K, 7 dB NF. Power [−100, 100] dBm, bandwidth [1, 400] MHz, NF [0, 40] dB. Not RSRP or SINR.                        |
| Slot-aligned timelines | Tick-indexed slot frames (`t = i·0.0005 s` at 30 kHz SCS) with explicit per-tick node poses, global FIFO scheduling, cooperative cancellation, and persisted Project recovery.                                                                                                                            |
| Multi-UE evaluation    | Independently evaluated UE links, each with its own gNodeB geometric steering at full configured power (`two-ue`: 20 000 ticks → 40 000 `(tick, ue_id)` rows).                                                                                                                                            |
| PDSCH BLER lookup      | Offline-generated Sionna 2.2.0 LDPC AWGN curves (`pdsch-bler-v1`): TS 38.214 Table 5.1.3.1-1 MCS 3–28, TBS {1024, 2048, 3072} bit, −10…30 dB SNR grid (1 dB steps, linear interpolation in SNR; no cross-TBS interpolation). Offered-block lookups outside the grid are rejected.                         |
| Traffic & goodput      | Constant-bitrate downlink offering `floor(bitrate·slot/TBS)` whole blocks capped at one block per slot (e.g. 3072 bit / 0.5 ms = 6.144 Mbps), a per-tick seeded draw (`u < BLER` errors the block), and delivered `phy_goodput_bits`.                                                                     |

## Worked example

The [first-Job example](docs/examples/first-job/README.md) records the exact commands, Job ids,
configuration, units, and Provenance behind these captures. The screenshots below come from the
implemented branded browser; the plot is generated offline by `aestra plot` from the completed
20 000-tick `move-away` Result (`b66c959c-2099-429b-8635-41bf73e2c8a9`).

<img alt="Aestra New Job catalog with four bundled Scenarios and server-derived previews" src="docs/examples/first-job/browser-catalog.png" width="640">

<img alt="Aestra Move Away dashboard showing live progress and the resolved configuration frozen at admission" src="docs/examples/first-job/browser-dashboard.png" width="640">

In that run, one 4×4 geometric-steered gNodeB at `[0, 0, 25]` m serves one 1×1 UE moving from
`[100, 0, 1.5]` m to `[200, 0, 1.5]` m at 10 m/s over 10 s (3.5 GHz, 46 dBm, 20 MHz, 290 K,
7 dB NF; model revision `uma-los-timeline-v3`). As distance doubles from 100 m to 200 m, path loss
rises from 83.138 dB to 89.570 dB and link-budget SNR falls from **54.371 dB to 48.309 dB**,
matching the independent 70-digit `mpmath` reference within 1e-8 dB.

![Real Aestra Result plot: Move Away SNR vs horizontal distance (54.37 dB at 100 m falling to 48.31 dB at 200 m)](docs/examples/first-job/snr-vs-distance.png)

A second recorded run, `throughput-falloff` (`ecf4c62c-6c18-4d1e-a4b8-5403c8ddb7fc`), carries a
full 6.144 Mbps one-block-per-slot PDSCH load (MCS 28, TBS 3072 bit, seed 42) from 1000 m to
2500 m: SNR falls from 28.589 dB to 12.680 dB, and seeded block delivery drops from full 3072-bit
blocks to zero across the MCS 28 BLER transition band (1.644–1.835 km).

## Result workflow

A succeeded Job publishes one job-owned, self-describing CSV at `<project>/.sls/jobs/<job-id>.csv`:
two `# provenance:` / `# configuration:` JSON header lines followed by a unit-bearing RFC 4180
header (`snr_db [dB]`, `propagation_horizontal_distance_m [m]`, …) and one row per `(tick, ue_id)`.
Failed or cancelled Jobs publish no Result.

Plotting is an **offline CLI step**, separate from simulation:

```sh
aestra plot <job-id> <spec.json> --format png|svg --output <path>
```

The Plot spec is a Vega-Lite JSON document referencing Result field keys (`x`/`y` numeric measures,
optional `color`/`detail` dimension grouping, and optional `filter`-only transforms); the CLI
validates fields and units against the CSV header before invoking the external `vl-convert` binary.
The numerical engine, server, and browser have no plotting dependency, and `vl-convert` (pinned via
mise) is needed only to render plots. **Results are not served over HTTP**, and the browser UI does
not plot or download Result CSVs.

## Current limitations

- **Downlink only**, with **one gNodeB** and PDSCH as the sole generated PHY curve family.
- **Independent UE links:** UEs are not scheduled together, and there is no shared power budget,
  interference/SINR aggregation, HARQ, or multi-cell coordination.
- **Fixed bundled Scenarios:** the four Catalog Scenarios have fixed parameters; arbitrary
  Scenario authoring or custom TOML submission is not supported in this version.
- **Bounded PDSCH curves:** MCS 3–28, TBS {1024, 2048, 3072} bit, −10…30 dB SNR; out-of-grid
  offered-block lookups fail rather than extrapolating.
- **No full protocol stack or waveform:** no OFDM resource-grid/RB allocation, control channels,
  or MAC/RLC/PDCP layers; the matched-rectangular bandwidth is an engineering noise convention.
- **Deterministic LOS only:** no NLOS, multipath, Ricean/Rayleigh fading, polarization mismatch,
  or stochastic shadowing.

## Future direction

Downlink-only operation is a limitation of the current version, not the permanent identity of
Aestra. Planned directions include **uplink** operation, **broader 3GPP network functions**, and
**richer propagation** (such as NLOS and stochastic channel behavior). These are research and
development directions only: no delivery dates, full 3GPP conformance, or official calibration are
claimed.

## Development and contribution

See [CONTRIBUTING.md](CONTRIBUTING.md) for the mandatory policy: **Elegant Objects** has priority
over **Angry Tests**, which has priority over the official Rust style. Read the
[development guide](docs/development.md) for test boundaries, coverage, and offline reference tools.

```sh
mise run hooks:install                  # Conventional Commits validation for this clone
mise run fmt                            # rustfmt, Taplo, dprint, shfmt
mise run test:smoke                     # quick real-executable readiness checks
mise run ci                             # complete mandatory local gate (all 23 stages, incl. coverage)
```

| Crate        | Responsibility                                                                                               |
| ------------ | ------------------------------------------------------------------------------------------------------------ |
| `sls-core`   | Numerical engine: antenna element/array response, orientation, UMa LOS path loss, link budget, PDSCH PHY     |
| `sls-server` | Shared-server lifecycle, discovery, HTTP API, Project registration, job store, and embedded web root         |
| `sls-cli`    | The `aestra` executable (with the `sls` alias): browser launch, Project/Catalog/Job commands, offline `plot` |
| `sls-tray`   | macOS menu bar companion: read-only observation of one expected server boot and its Cell Mesh status menu    |
| `sls-ui`     | The Aestra UI frontend (React + TypeScript), its committed build, and compile-time asset embedding           |

Packages are private (`publish = false`). The implemented HTTP contract is documented in
[server-api.md](docs/api/server-api.md) and [openapi.yaml](docs/api/openapi.yaml). Visual identity,
outlined SVG masters, and the [Cantarell SIL Open Font License 1.1](docs/brand/fonts/Cantarell-LICENSE.txt)
notice live in the [brand guide](docs/brand/README.md) and [prepared GitHub metadata](docs/brand/github-metadata.md).

## License

The project is licensed under either the [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE) license, at your option. Bundled third-party dependency notices ship as
`THIRD_PARTY_LICENSES.md` with release archives.
