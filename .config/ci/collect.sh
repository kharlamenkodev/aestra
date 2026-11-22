#!/bin/sh
set -eu

# Keep the repository's instrumented build location; honor an explicit coverage target.
CARGO_LLVM_COV_TARGET_DIR=${CARGO_LLVM_COV_TARGET_DIR:-target/llvm-cov-target}
export CARGO_LLVM_COV_TARGET_DIR
coverage_temp_parent=${TMPDIR:-/tmp}
if [ "$(uname -s)" = Linux ] && [ -d /dev/shm ] &&
  [ "$(stat -f -c %T /dev/shm)" = tmpfs ] &&
  [ "$(df -Pk /dev/shm | awk 'NR == 2 { print $4 }')" -ge 131072 ]; then
  coverage_temp_parent=/dev/shm
fi
coverage_temp_parent=$(CDPATH='' cd -- "$coverage_temp_parent" && pwd)
coverage_profiles=$(mktemp -d "$coverage_temp_parent/sls-ci-profiles.XXXXXXXX")
trap 'rm -rf -- "$coverage_profiles"' EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
LLVM_PROFILE_FILE_NAME=$coverage_profiles/system-level-simulator-%6m.profraw
export LLVM_PROFILE_FILE_NAME
printf '[coverage] Private raw counter storage: %s\n' "$coverage_profiles"

# The workspace clean below removes target/ui: cargo llvm-cov clean --workspace wipes
# non-cargo subdirectories such as target/ui (observed on the pinned tool) while
# sparing target/nextest, so the Playwright JUnit reports written by the earlier
# UI stages are staged outside the target directory and restored after the clean.
ui_report_staging=$coverage_profiles/ui-reports
if [ -d target/ui ]; then
  mkdir -p "$ui_report_staging"
  cp -R target/ui/. "$ui_report_staging/"
fi
cargo llvm-cov clean --workspace
if [ -d "$ui_report_staging" ]; then
  mkdir -p target/ui
  cp -R "$ui_report_staging/." target/ui/
fi
if cargo llvm-cov nextest --workspace --all-features --locked --no-report --no-tests=fail --retries 0 --flaky-result fail -E 'kind(lib) | kind(bin)'; then
  coverage_status=0
else
  coverage_status=$?
fi
coverage_files=0
for coverage_profile in "$coverage_profiles"/*.profraw; do
  if [ -f "$coverage_profile" ]; then
    cp -p "$coverage_profile" "$CARGO_LLVM_COV_TARGET_DIR/"
    coverage_files=$((coverage_files + 1))
  fi
done
if [ "$coverage_files" -eq 0 ] && [ "$coverage_status" -eq 0 ]; then
  printf '%s\n' 'Coverage collection produced no raw counter files.' >&2
  exit 1
fi
printf '[coverage] Preserved %s raw counter files in %s\n' "$coverage_files" "$CARGO_LLVM_COV_TARGET_DIR"
if [ "$coverage_status" -ne 0 ]; then
  exit "$coverage_status"
fi
cargo llvm-cov report --html --output-dir target/coverage
cargo llvm-cov report --lcov --output-path target/coverage/lcov.info
cargo llvm-cov report --cobertura --output-path target/coverage/cobertura.xml
cargo llvm-cov report --json --summary-only --output-path target/coverage/summary.json
cargo llvm-cov report --fail-under-lines 85 --fail-under-functions 85 --fail-under-regions 85 --fail-under-file-lines 85
