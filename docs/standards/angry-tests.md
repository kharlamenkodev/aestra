# Angry Tests in this Rust project

Angry Tests is mandatory for unit, integration, end-to-end, property, and regression tests. Elegant
Objects has higher priority, including the single-assertion-expression test structure described in
[the EO policy](elegant-objects.md).

## Primary reference and baseline

Use Yegor Bugayenko's [Angry Tests book](https://www.yegor256.com/angry-tests.html) and his
[published principles](https://github.com/yegor256/at/tree/f88b726c61d75571e52aca8716ede0ab6819dac9).
The linked principles revision is pinned so upstream edits do not silently change this policy.
Read the applicable rules at that revision; the following is a concise adoption guide, not a replacement
for the complete published list.

## Required discipline

- Keep tests below twelve lines, with one final assertion and an explicit failure message.
- Name each test as a verb-led English sentence; use Rust snake_case spelling.
- Exercise public contracts and concrete failure risks, including intermediate outcomes in separate tests.
- Use distinctive inputs and independent fixtures; avoid shared setup/teardown and mock frameworks.
- Keep tests free of explanatory comments; names and fixture objects explain the scenario.
- Do not test trivial accessors, construction, private methods, log text, or unspecified error details.
- Assert directly; success means a verified observation, not merely absence of an exception.
- Preserve regressions rather than deleting inconvenient tests; never relax an expectation to hide a bug.
- Use temporary directories, ephemeral ports, bounded execution, and event-based waiting.
- Keep test execution independent of Internet access; use real local resources and contractual fakes.
- Generate incidental large data through fixture objects; keep independent reference data versioned.
- Use adversarial inputs, parameterization, properties, fuzzing, and mutation checks where applicable.

## Rust application

Use exactly one final assertion macro/expression in each test, with diagnostic context. Choose an
assertion or matcher that exposes the expected and observed values; a Boolean expression that
conceals why it failed is insufficient. Do not combine unrelated scenarios into a tuple or a Boolean
conjunction just to satisfy the assertion count.

The under-twelve-line limit counts nonblank lines inside the test body after rustfmt. Move reusable
fixture behavior into small compliant objects rather than compressing code or disabling formatting.
The test remains one assertion expression; fixture composition supplies named inputs where necessary.

Give each test its own owned resources. RAII releases handles on both success and failure; arrange
isolation before the observation rather than relying on a previous test's cleanup. Preserve useful
failure artifacts when needed without making another test depend on them. Use a trait-compatible
fake for an unavailable collaborator, and real temporary files for file-system behavior.

A test support object may acquire a temporary directory or launch a process through its behavior.
Its constructor still only binds collaborators. Keep support code in test targets; production objects
must not gain test-only paths or visibility. A fixture must not assert on behalf of the test or compute
an expected scientific answer by calling the implementation under test.

A failed or flaky test is evidence to investigate. Record reproducing inputs/seeds. Do not hide failure
with automatic success-on-retry, wider numerical tolerances, arbitrary sleeps, or an ignored test added
solely to get a green build. If a regression must be disabled, preserve it with a precise reason and a
tracked local defect; that does not make the unresolved defect accepted. Distinguish deliberate
repeat/stress experiments from retrying a failed gate until it passes.

Classify small isolated checks as fast and full process/resource checks as deep, while retaining the
existing unit/integration/E2E suite boundaries. Keep fast checks below 100 ms and use the current test
runner's timeout for deep checks; a genuinely slow test belongs in an explicitly classified deep suite.
Future concurrency tests must exercise adverse schedules rather than serialize away the fault.

Rust test attributes and module-level documentation required by the compiler are framework metadata;
they do not justify explanatory comments around individual test functions. Native assert macros or
small Rust matchers serve the assertion role; no Java library dependency is implied.

## SLS-specific acceptance

Test the numerical engine through its public evaluation contracts, the server through HTTP, and a
small set of actual client/server workflows through process boundaries. Error categories and output
fields belong in assertions only when the API promises them. CLI output is a contracted user result;
internal diagnostic logs are not.

For antenna and propagation tests, identify the numerical defect each test would catch, independent
reference provenance, units, and an explicit tolerance rationale. Check degeneracies and boundaries,
not only nominal geometry. Generated cases must retain enough information to reproduce a failure.
Coverage measures exercised code; reference agreement and defect detection establish correctness.

## Review

For every changed test, identify its threatened contract, independent observation, single assertion,
failure explanation, isolation, and runtime bound. The existing automated tools check formatting,
compilation, test outcomes, and coverage; they do not certify Angry Tests compliance. Review fixture
objects as carefully as production objects and apply the higher-priority EO rules to both.
