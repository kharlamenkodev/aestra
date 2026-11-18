---
name: Independent Code Review
description: Orchestrate an independent code review by spawning a separate reviewer subagent/thread with a read-only mandate, two review axes (standards + spec), evidence-backed findings, and an ACCEPT/HOLD verdict, then gatekeep before committing and running the pipeline. Use when reviewing, re-reviewing, or verifying a change, ticket, or worktree before it is committed or integrated.
---

# Independent code review orchestration

Review a change through a **separate reviewer** — a fresh subagent/thread that
cannot see the implementer's reasoning — so it genuinely catches what the
implementer missed. The orchestrator (you) stays the **gatekeeper**: you never
rubber-stamp the reviewer's verdict. You verify its evidence, drive re-review
rounds until it converges, and only then commit, integrate, and run the full
pipeline gate.

## Core principles

1. **Separate context.** Implementation and review always run in different
   subagents/threads. A reviewer that shares the implementer's context is not
   independent. Spawn the reviewer with `subagent` (or a fresh session) and give
   it no implementation reasoning and no prior review text.
2. **Read-only reviewer.** The reviewer never modifies files; it reports findings
   and a verdict. Fixes are assigned back to the implementer (or to you), then
   re-reviewed in a new round.
3. **Two independent axes.** Review (a) Standards and (b) Spec separately. Every
   finding names its axis and the exact clause it violates.
4. **Evidence, not opinion.** Every finding cites `file:line`, quotes the rule or
   acceptance criterion, and proposes a concrete correction.
5. **Severity + counts + verdict.** Classify every finding, close with
   `Counts: resolved/open/new` and `Worst severity`, and give a one-line
   readiness verdict (ACCEPT or HOLD).

## Workflow

1. **Collect inputs.** The diff/worktree/branch, the ticket or issue (with its
   acceptance criteria), the specification, and the standards docs.
2. **Spawn the reviewer** with the prompt in
   [`references/reviewer-prompt.md`](references/reviewer-prompt.md). Do not pass
   implementation reasoning.
3. **Read the verdict.** If HOLD, hand the findings back to the implementer as a
   fix list, then re-spawn the reviewer in a new round with the fix mapping. A
   re-review must verify both that the findings are resolved **and** that nothing
   regressed.
4. **Gatekeep on ACCEPT.** Independently sanity-check the reviewer's evidence,
   then commit, integrate, and run the full pipeline gate (`mise run ci` in this
   repo). Record the handoff — commit hash, gate result, test counts, and the
   gate log location — in the delivery plan.

## Verdict handling

See [`references/verdict.md`](references/verdict.md) for the exact format and
severity taxonomy. The rules that matter:

- Only an ACCEPT with **zero open MANDATORY/HIGH findings** authorizes a commit.
- Non-blocking notes and documented limitations do not block, but must be
  recorded honestly — never silently dropped.
- Every review states its **residual limits**: what it did _not_ re-verify
  (external reference hashes, a pipeline it inspected rather than reran, etc.).

## Conventions in this repository

- Tickets/issues: `.scratch/initial-sls/issues/NN-*.md` (acceptance criteria).
- Spec: `.scratch/initial-sls/spec.md`. Standards: `docs/standards/elegant-objects.md`
  and `docs/standards/angry-tests.md`.
- Per-ticket artifacts: `<NN>-design.md` / `<NN>-operational-contract.md` (the
  pre-work contract), `<NN>-implementation-report.md` (implementer), and the
  reviewer verdicts (`<NN>-*-review.txt`, `<NN>-*-accepted.txt`).
- Delivery plan + handoffs: `.scratch/initial-sls/tickets.md`.
- Gate: `mise run ci` after the final edit; report its result and the failed
  stage if any. Automated success does not certify design (EO/Angry Tests)
  compliance — that is what the separate review is for.
