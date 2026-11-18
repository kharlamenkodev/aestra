#!/bin/sh
set -eu

# Rebuild the frontend from a clean install and require the committed dist to match.
repo_root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
web_dir=$repo_root/crates/sls-ui/web
committed_dist=$repo_root/crates/sls-ui/dist

verify_parent=${TMPDIR:-/tmp}
verify_build=$(mktemp -d "$verify_parent/sls-verify-dist.XXXXXXXX")
trap 'rm -rf -- "$verify_build"' EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

npm --prefix "$web_dir" ci
# `build` chains the asset-embed step, so reproduce the bundle through the raw
# vite entrypoint to keep the outDir override on the bundler.
npm --prefix "$web_dir" run vite-build -- --outDir "$verify_build/dist" --emptyOutDir

if ! diff -r "$committed_dist" "$verify_build/dist"; then
  printf '%s\n' 'The committed frontend dist does not match a fresh build. Run mise run ui:build.' >&2
  exit 1
fi
printf '%s\n' '[ui:verify-dist] committed dist reproduces from source'
