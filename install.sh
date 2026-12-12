#!/bin/sh
# Install or update the SLS binary to the latest GitHub release.
#
# Usage (one-liner):
#   curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/system-level-simulator/main/install.sh | sh
#
# Honors SLS_INSTALL_DIR to override the install prefix (default: ~/.local/bin).
# Install and update are the same command: re-running it replaces the binary with
# the latest release.

set -eu

repo='kharlamenkodev/system-level-simulator'
install_dir=${SLS_INSTALL_DIR:-"$HOME/.local/bin"}

log() {
  printf '%s\n' "$*"
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

require_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "required command not found: $1"
}

detect_target() {
  case "$(uname -s)" in
  Linux)
    case "$(uname -m)" in
    x86_64) target='x86_64-unknown-linux-gnu' ;;
    *) die "unsupported Linux architecture: $(uname -m) (only x86_64 is published)" ;;
    esac
    ;;
  Darwin)
    case "$(uname -m)" in
    arm64) target='aarch64-apple-darwin' ;;
    *) die "unsupported macOS architecture: $(uname -m) (only Apple Silicon is published)" ;;
    esac
    ;;
  *) die "unsupported operating system: $(uname -s) (only Linux and macOS are published)" ;;
  esac
}

verify_checksum() {
  if ! grep -F "$archive" "$tmpdir/sha256sums.txt" >"$tmpdir/expected.sha256"; then
    die "no checksum entry for $archive in sha256sums.txt"
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$tmpdir" && sha256sum -c expected.sha256)
  elif command -v shasum >/dev/null 2>&1; then
    (cd "$tmpdir" && shasum -a 256 -c expected.sha256)
  else
    die "no checksum tool found (need sha256sum or shasum)"
  fi
}

ensure_path() {
  case ":$PATH:" in
  *":$install_dir:"*) return 0 ;;
  esac
  path_line="export PATH=\"$install_dir:\$PATH\""
  rc=''
  case "${SHELL:-}" in
  *zsh*) rc="$HOME/.zshrc" ;;
  *bash*) rc="$HOME/.bashrc" ;;
  esac
  if [ -n "$rc" ] && [ -f "$rc" ]; then
    {
      printf '\n# sls installer: add %s to PATH\n' "$install_dir"
      printf '%s\n' "$path_line"
    } >>"$rc"
    log "added $install_dir to PATH in $rc; restart your shell or run:"
    log "  $path_line"
  else
    log "$install_dir is not on your PATH. Add it with:"
    log "  $path_line"
  fi
}

main() {
  require_cmd curl
  require_cmd tar

  detect_target

  tmpdir=$(mktemp -d "${TMPDIR:-/tmp}/sls-install.XXXXXX")
  trap 'rm -rf "$tmpdir"' EXIT

  log "resolving the latest sls release for $target ..."

  latest=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest")
  tag=$(printf '%s\n' "$latest" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p')
  [ -n "$tag" ] || die "could not determine the latest release version"

  base="https://github.com/$repo/releases/download/$tag"
  archive="sls-$target.tar.gz"

  log "downloading $archive ($tag) ..."
  curl -fsSL -o "$tmpdir/$archive" "$base/$archive"
  curl -fsSL -o "$tmpdir/sha256sums.txt" "$base/sha256sums.txt"

  log "verifying checksum ..."
  verify_checksum

  log "installing to $install_dir ..."
  mkdir -p "$install_dir"
  tar -xzf "$tmpdir/$archive" -C "$tmpdir"
  install -m 755 "$tmpdir/sls" "$install_dir/sls"
  install -m 644 "$tmpdir/THIRD_PARTY_LICENSES.md" "$install_dir/THIRD_PARTY_LICENSES.md"

  if [ "$(uname -s)" = Darwin ] && command -v xattr >/dev/null 2>&1; then
    xattr -d com.apple.quarantine "$install_dir/sls" 2>/dev/null || true
  fi

  ensure_path

  log "installed sls $tag to $install_dir/sls"
  "$install_dir/sls" --version || true
  log "run 'sls' to open the UI; re-run this installer to update."
}

main "$@"
