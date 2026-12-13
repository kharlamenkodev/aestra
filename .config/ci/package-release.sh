#!/bin/sh
set -eu

# Stage the dual-command Aestra release archive and its SHA-256 checksum.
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

for binary in aestra sls; do
  if [ ! -f "$binary_dir/$binary" ]; then
    printf 'error: release executable missing: %s\n' "$binary_dir/$binary" >&2
    exit 1
  fi
done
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
cp "$binary_dir/sls" "$staging/sls"
cp "$licenses_file" "$staging/THIRD_PARTY_LICENSES.md"
chmod 755 "$staging/aestra" "$staging/sls"
chmod 644 "$staging/THIRD_PARTY_LICENSES.md"

tar -czf "$output_dir/$archive" -C "$staging" aestra sls THIRD_PARTY_LICENSES.md
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$output_dir" && sha256sum "$archive" >"$archive.sha256")
else
  (cd "$output_dir" && shasum -a 256 "$archive" >"$archive.sha256")
fi
