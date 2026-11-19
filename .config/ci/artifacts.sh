#!/bin/sh
set -eu

for pipeline_artifact in target/nextest/smoke/junit.xml target/ui/smoke-junit.xml target/ui/e2e-junit.xml target/nextest/ci/junit.xml target/coverage/html/index.html target/coverage/lcov.info target/coverage/cobertura.xml target/coverage/summary.json target/ci/stages.tsv; do
  if [ ! -s "$pipeline_artifact" ]; then
    printf 'Missing or empty pipeline artifact: %s\n' "$pipeline_artifact" >&2
    exit 1
  fi
done

# The browser suites must report their full catalogs: six smoke cases and the
# remaining seventeen deep cases, each one Playwright test.
reported_tests() {
  sed -n 's/.*<testsuite [^>]*tests="\([0-9][0-9]*\)".*/\1/p' "$1"
}
ui_suite_count() {
  count=0
  for suite_total in $(reported_tests "$1"); do
    count=$((count + suite_total))
  done
  printf '%s' "$count"
}
for suite_spec in "target/ui/smoke-junit.xml:6" "target/ui/e2e-junit.xml:17"; do
  suite_file=${suite_spec%%:*}
  suite_expected=${suite_spec##*:}
  suite_observed=$(ui_suite_count "$suite_file")
  if [ "$suite_observed" != "$suite_expected" ]; then
    printf 'UI suite %s reported %s tests; %s are required.\n' \
      "$suite_file" "$suite_observed" "$suite_expected" >&2
    exit 1
  fi
done
printf '%s\n' 'Test, coverage, and stage-measurement artifacts are present and nonempty.'
