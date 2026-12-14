#!/bin/sh
# Install or update the Aestra simulator from the latest GitHub release.
# Installs the primary `aestra` command and the retained `sls` compatibility
# command when the release publishes an aestra-<target> archive. For earlier
# releases that only publish sls-<target> archives, installs the `sls` command
# and reports that the build predates the `aestra` executable.
#
# Usage (one-liner):
#   curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/system-level-simulator/main/install.sh | sh
#
# Honors AESTRA_INSTALL_DIR to override the install prefix (default: ~/.local/bin).
# AESTRA_RELEASE_API_URL and AESTRA_RELEASE_DOWNLOAD_BASE override the release
# metadata and download endpoints (used by offline local release tests).
# Install and update are the same command: re-running it replaces the commands
# without touching Projects, Results, or runtime configuration.

set -eu

repo='kharlamenkodev/system-level-simulator'
install_dir=${AESTRA_INSTALL_DIR:-"$HOME/.local/bin"}
release_api=${AESTRA_RELEASE_API_URL:-"https://api.github.com/repos/$repo/releases/latest"}
download_base=${AESTRA_RELEASE_DOWNLOAD_BASE:-"https://github.com/$repo/releases/download"}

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

select_archive() {
  archive="aestra-$target.tar.gz"
  if grep -q "\"name\": *\"$archive\"" "$tmpdir/release.json"; then
    layout='aestra'
    log "release $tag publishes $archive with the aestra and sls commands"
    return 0
  fi
  archive="sls-$target.tar.gz"
  if grep -q "\"name\": *\"$archive\"" "$tmpdir/release.json"; then
    layout='legacy'
    log "release $tag publishes only the legacy $archive asset; installing the sls command (this build does not include aestra)"
    return 0
  fi
  die "release $tag publishes neither aestra-$target.tar.gz nor sls-$target.tar.gz for this platform"
}

verify_checksum() {
  awk -v name="$archive" '$2 == name || $2 == "*" name { print; found = 1 } END { exit !found }' \
    "$tmpdir/sha256sums.txt" >"$tmpdir/expected.sha256" ||
    die "no checksum entry for $archive in sha256sums.txt"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$tmpdir" && sha256sum -c expected.sha256) ||
      die "checksum verification failed for $archive"
  elif command -v shasum >/dev/null 2>&1; then
    (cd "$tmpdir" && shasum -a 256 -c expected.sha256) ||
      die "checksum verification failed for $archive"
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
    if ! grep -Fqx "$path_line" "$rc" 2>/dev/null; then
      {
        printf '\n# aestra installer: add %s to PATH\n' "$install_dir"
        printf '%s\n' "$path_line"
      } >>"$rc"
    fi
    log "ensured $install_dir is on PATH in $rc; restart your shell or run:"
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

  tmpdir=$(mktemp -d "${TMPDIR:-/tmp}/aestra-install.XXXXXX")
  trap 'rm -rf "$tmpdir"' EXIT

  log "resolving the latest Aestra release for $target ..."
  curl -fsSL -o "$tmpdir/release.json" "$release_api"
  tag=$(sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' "$tmpdir/release.json" | head -n 1)
  [ -n "$tag" ] || die "could not determine the release version from $release_api"
  select_archive

  base="$download_base/$tag"
  log "downloading $archive ($tag) ..."
  curl -fsSL -o "$tmpdir/$archive" "$base/$archive"
  curl -fsSL -o "$tmpdir/sha256sums.txt" "$base/sha256sums.txt"

  log "verifying checksum ..."
  verify_checksum

  mkdir -p "$tmpdir/extract"
  tar -xzf "$tmpdir/$archive" -C "$tmpdir/extract"
  [ -f "$tmpdir/extract/sls" ] || die "archive $archive does not contain the sls executable"
  [ -f "$tmpdir/extract/THIRD_PARTY_LICENSES.md" ] ||
    die "archive $archive does not contain THIRD_PARTY_LICENSES.md"
  if [ "$layout" = aestra ]; then
    [ -f "$tmpdir/extract/aestra" ] || die "archive $archive does not contain the aestra executable"
  fi

  log "installing to $install_dir ..."
  mkdir -p "$install_dir"
  if [ "$layout" = aestra ]; then
    install -m 755 "$tmpdir/extract/aestra" "$install_dir/aestra"
  fi
  install -m 755 "$tmpdir/extract/sls" "$install_dir/sls"
  install -m 644 "$tmpdir/extract/THIRD_PARTY_LICENSES.md" "$install_dir/THIRD_PARTY_LICENSES.md"

  if [ "$(uname -s)" = Darwin ] && command -v xattr >/dev/null 2>&1; then
    if [ "$layout" = aestra ]; then
      xattr -d com.apple.quarantine "$install_dir/aestra" 2>/dev/null || true
    fi
    xattr -d com.apple.quarantine "$install_dir/sls" 2>/dev/null || true
  fi

  ensure_path

  if [ "$layout" = aestra ]; then
    log "installed aestra $tag to $install_dir/aestra (compatibility command: $install_dir/sls)"
    "$install_dir/aestra" --version || true
    log "run 'aestra' (or 'sls') to show CLI help; re-run this installer to update."
  else
    log "installed sls $tag to $install_dir/sls (legacy release; this build does not include the aestra command)"
    "$install_dir/sls" --version || true
    log "run 'sls' to show CLI help; re-run this installer after a branded release is published to add 'aestra'."
  fi
}

main "$@"
