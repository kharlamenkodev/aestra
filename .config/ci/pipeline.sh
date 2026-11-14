#!/bin/sh
set -eu

if [ "${1:-}" = "--help" ] && [ "$#" -eq 1 ]; then
  exec cat docs/local-pipeline.md
fi
if [ "$#" -ne 0 ]; then
  printf '%s\n' 'usage: mise run ci [--help]' >&2
  exit 2
fi

export NEXTEST_PROFILE=ci
export MISE_AUTO_INSTALL=false
export MISE_EXEC_AUTO_INSTALL=false
export MISE_LOCKED=true

mkdir -p target/ci
printf 'stage\tstatus\tduration_seconds\n' >target/ci/stages.tsv

for pipeline_stage in ci:preflight fmt:check check test:smoke clippy docs lint:workflows lint:shell lint:spelling machete deny lint:commits test:unit test:integration test:e2e test:doc coverage ci:artifacts; do
  printf '\n[local-ci] RUN %s\n' "$pipeline_stage"
  pipeline_stage_started=$(date +%s)
  if mise run "$pipeline_stage"; then
    pipeline_duration=$(($(date +%s) - pipeline_stage_started))
    printf '%s\tPASS\t%s\n' "$pipeline_stage" "$pipeline_duration" >>target/ci/stages.tsv
    printf '[local-ci] PASS %s (%ss)\n' "$pipeline_stage" "$pipeline_duration"
  else
    pipeline_status=$?
    pipeline_duration=$(($(date +%s) - pipeline_stage_started))
    printf '%s\tFAIL\t%s\n' "$pipeline_stage" "$pipeline_duration" >>target/ci/stages.tsv
    printf '[local-ci] FAIL %s (exit %s); later stages were not run.\n' "$pipeline_stage" "$pipeline_status" >&2
    exit "$pipeline_status"
  fi
done

printf '\n%s\n' '[local-ci] PASS: all automated stages completed. EO/Angry Tests design review remains required.'
printf '%s\n' '[local-ci] Stage measurements: target/ci/stages.tsv'
