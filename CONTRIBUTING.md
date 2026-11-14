# Contributing

All contributors, including coding agents, must follow this policy. It applies to production code,
tests, fixtures, examples, and infrastructure. Existing code is not permission to introduce or retain
a violation in code being changed.

## Rule priority

Resolve conflicts in this order:

1. **Elegant Objects**, by Yegor Bugayenko: mandatory object design and applicable test-structure rules.
2. **Angry Tests**, by Yegor Bugayenko: mandatory testing discipline where it does not conflict with
   Elegant Objects.
3. **The official Rust Style Guide**, implemented by the pinned rustfmt toolchain: Rust formatting
   and naming conventions where the higher-priority rules leave a choice.
4. General Rust advice, library examples, and other engineering recommendations.

Read the [Elegant Objects rules and Rust mappings](docs/standards/elegant-objects.md) before designing
or changing an interface, object, constructor, dependency, or error path. Read the
[Angry Tests rules and Rust mappings](docs/standards/angry-tests.md) before writing or changing tests,
fixtures, matchers, or test infrastructure. These documents are binding project interpretations of
the linked primary sources; they do not replace those sources with an optional checklist.

This priority governs software design and style. The simulator's agreed physical behavior, 3GPP
baseline, units, and validation requirements remain requirements: changing program structure must
preserve them.

## Rust style

Use the [official default Rust style](https://doc.rust-lang.org/style-guide/) rather than a bespoke
company style. Use the pinned Rust 2024 style edition, four-space indentation, the default
100-character line width, snake_case functions/modules, and UpperCamelCase types/traits. Format with
`mise run fmt`; formatting decisions belong to rustfmt, not manual alignment.

Elegant Objects governs what a type represents and whether a method should exist; rustfmt governs
how the accepted design is laid out. A Clippy suggestion cannot justify violating a higher-priority
rule. A genuine lint conflict needs a narrowly scoped suppression with its rule reference and reason;
blanket lint suppression is not acceptable.

## Commit messages

Every contributor must use [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/)
for every commit, including commits made by coding agents. Use this subject structure:

```text
<type>[optional scope][!]: <description>
```

Use `feat` for a feature and `fix` for a bug fix. The other built-in types are `build`, `chore`, `ci`,
`docs`, `perf`, `refactor`, `revert`, `style`, and `test`. The project also registers `calibration` in
`cog.toml`; register additional descriptive types there before using them. A scope is optional;
choose a meaningful area such as `antenna`, `core`, `server`, `cli`, or `hooks`. The description must
be nonempty. Separate an optional body or footer section from the subject with a blank line.

Mark a breaking change with `!` before the colon or a `BREAKING CHANGE:` footer, and explain its impact.
For example:

```text
chore(hooks): enforce conventional commit messages
```

```text
feat(antenna)!: use zenith angles for array orientation

BREAKING CHANGE: orientation inputs now use zenith angles instead of elevation angles.
```

Install the local hook after installing development tools:

```sh
mise run hooks:install
```

The versioned `.githooks/commit-msg` hook checks the proposed message with the pinned Cocogitto tool
before Git creates a commit. The wrapper also checks the required blank separator before a body
or footer because the validator alone does not enforce that boundary. It rejects malformed messages and fails if the validator is unavailable;
it never downloads tools during a commit or rewrites a message. Merge, revert, and temporary commits
receive no automatic exemption: give them a conventional subject too. Do not bypass the hook to
submit a nonconforming commit. Hooks are local checks, not server-side protection.

Git does not activate repository hooks merely by cloning files: each clone must run the installation
command. The command changes only that repository's `core.hooksPath` to `.githooks`; it does not change
global Git configuration. If a clone already has a custom hooks path, integrate these checks into that
setup before replacing it. To inspect the active path, run `git config --get core.hooksPath`.

## Contribution workflow

1. Read the relevant specification and both applicable standards documents.
2. Identify the public behavior and contract affected by the change. Preserve the separation of
   numerical engine, server, and clients.
3. Write or strengthen a focused regression test for the failure the change addresses. A test must
   distinguish the intended behavior from an identified incorrect implementation.
4. Implement the change through small, immutable, contract-based objects. Keep incidental framework
   details at the boundary.
5. Format with `mise run fmt`, then run the complete `mise run ci` pipeline locally after the final
   code, test, fixture, build, or tooling edit. This includes bug fixes and refactoring. Coverage is
   included. A partial check or hosted CI is not a substitute. For prose-only changes, run the
   applicable formatting and spelling checks. See [pipeline criteria](docs/local-pipeline.md).
6. Review the diff against Elegant Objects and Angry Tests explicitly. Passing CI is necessary but
   does not certify these design rules. Report the validation performed and any unresolved violations.

See the [development guide](docs/development.md) for tool installation and commands.

## Review requirements

A contribution is acceptable only when its changed code satisfies the higher-priority rules, tests
exercise public contracts with useful failure diagnostics, and applicable automated checks pass.
Review numerical changes against independent references and recorded tolerances; coverage alone is
not acceptance evidence.

Keep changes to standards visible and separate from incidental refactoring. Do not weaken a rule,
add a framework exemption, or suppress a failing test merely to make the current change pass.
