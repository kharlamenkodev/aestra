# Project instructions

Before changing source, tests, fixtures, examples, or development infrastructure, read
[CONTRIBUTING.md](CONTRIBUTING.md) and the standards documents it links for the affected work.

Elegant Objects has highest priority among project design/style rules, followed by Angry Tests for
testing, then the official Rust style. Apply the same rules to test support code. Existing scaffold
code and third-party examples are not exemptions. Passing Clippy or tests does not prove compliance.

Before committing, follow the Conventional Commits section of [CONTRIBUTING.md](CONTRIBUTING.md).
Use the repository hook; do not bypass it to create a nonconforming message.

Before changing product behavior, physical assumptions, or architecture, read the implemented
models and limitations in [README.md](README.md), the [science contracts](docs/science/), the
[server API](docs/api/server-api.md), and [GLOSSARY.md](GLOSSARY.md). Read the
[development guide](docs/development.md) when changing tooling or deciding which checks to run. Keep
the numerical engine independent of server and client details.

After every source, test, fixture, build, or tooling change, run `mise run ci` locally after the final
edit, including bug fixes and refactoring. The pipeline stages are defined in `.config/ci/pipeline.sh`
and the test configuration in `.config/nextest.toml`; these files are the source of truth. A subset of
checks, an earlier run, or hosted CI does not
replace this gate. Report its result and failed stage; fix failures and rerun before claiming the
work is verified. If execution is blocked, report the blocker explicitly and do not claim a pass.
Review EO/Angry Tests compliance separately; automated success does not certify design compliance.

## Agent skills

### Issue tracker

Issues and specs live as GitHub issues in `kharlamenkodev/aestra`. See `.agents/issue-tracker.md`.

### Triage labels

Five canonical roles; each label string equals its role name (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `.agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` at the repo root. See `.agents/domain.md`.
