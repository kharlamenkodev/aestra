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

# Own only bounded HTTP fixture files here; compiled artifacts and profiles stay on disk.
pipeline_temp_parent=${TMPDIR:-/tmp}
if [ "$(uname -s)" = Linux ] && [ -d /dev/shm ] &&
  [ "$(stat -f -c %T /dev/shm)" = tmpfs ] &&
  [ "$(df -Pk /dev/shm | awk 'NR == 2 { print $4 }')" -ge 131072 ]; then
  pipeline_temp_parent=/dev/shm
fi
pipeline_temp_parent=$(CDPATH='' cd -- "$pipeline_temp_parent" && pwd)
SLS_TEST_RUNTIME_ROOT=$(mktemp -d "$pipeline_temp_parent/sls-ci-runtimes.XXXXXXXX")
export SLS_TEST_RUNTIME_ROOT
trap 'rm -rf -- "$SLS_TEST_RUNTIME_ROOT"' EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
printf '[local-ci] Private HTTP runtime storage: %s\n' "$SLS_TEST_RUNTIME_ROOT"

mkdir -p target/ci
printf 'stage\tstatus\tduration_seconds\n' >target/ci/stages.tsv

for pipeline_stage in ci:preflight fmt:check check ui:check test:web ui:verify-dist test:smoke test:ui-smoke clippy docs lint:workflows lint:shell lint:spelling machete deny lint:commits test:unit test:integration test:e2e test:ui-e2e test:doc coverage ci:artifacts; do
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
