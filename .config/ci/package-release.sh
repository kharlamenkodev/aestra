#!/bin/sh
set -eu

# Stage the single-executable Aestra release archive and its SHA-256 checksum.
# Usage: package-release.sh <target-triple> <binary-dir> <licenses-file> <output-dir>
if [ "$#" -ne 4 ]; then
  printf '%s\n' 'usage: package-release.sh <target-triple> <binary-dir> <licenses-file> <output-dir>' >&2
  exit 2
fi

target=$1
binary_dir=$2
licenses_file=$3
output_dir=$4
archive="aestra-$target.tar.gz"

if [ ! -f "$binary_dir/aestra" ]; then
  printf 'error: release executable missing: %s\n' "$binary_dir/aestra" >&2
  exit 1
fi
if [ ! -s "$licenses_file" ]; then
  printf 'error: third-party license notices missing: %s\n' "$licenses_file" >&2
  exit 1
fi

mkdir -p "$output_dir"
staging=$(mktemp -d "${TMPDIR:-/tmp}/aestra-package.XXXXXX")
trap 'rm -rf "$staging"' EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

cp "$binary_dir/aestra" "$staging/aestra"
cp "$licenses_file" "$staging/THIRD_PARTY_LICENSES.md"
chmod 755 "$staging/aestra"
chmod 644 "$staging/THIRD_PARTY_LICENSES.md"

tar -czf "$output_dir/$archive" -C "$staging" aestra THIRD_PARTY_LICENSES.md
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$output_dir" && sha256sum "$archive" >"$archive.sha256")
else
  (cd "$output_dir" && shasum -a 256 "$archive" >"$archive.sha256")
fi
