#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./install.sh [DEST]

Builds the release binary with Cargo and installs it as `openibox`.
DEST defaults to /usr/local/bin/openibox when writable, otherwise ~/.local/bin/openibox.

Environment:
  OPENIBOX_BINARY   Path to a prebuilt openibox binary (skips Cargo build)
EOF
}

if [ "${1:-}" = "-h" ] || [ "${1:-}" = "--help" ]; then
  usage
  exit 0
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="${1:-}"
if [ -z "$DEST" ]; then
  if [ -w /usr/local/bin ] 2>/dev/null; then
    DEST=/usr/local/bin/openibox
  else
    DEST="$HOME/.local/bin/openibox"
  fi
fi

SRC="${OPENIBOX_BINARY:-}"
if [ -z "$SRC" ]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo not found; install a Rust toolchain (>=1.88) first (https://rustup.rs)" >&2
    echo "or download a prebuilt binary from GitHub Releases and set OPENIBOX_BINARY" >&2
    exit 1
  fi
  (cd "$ROOT" && cargo build --release --locked)
  SRC="$ROOT/target/release/openibox"
fi

if [ ! -f "$SRC" ]; then
  echo "error: binary not found: $SRC" >&2
  exit 1
fi

mkdir -p "$(dirname "$DEST")"
install -m 755 "$SRC" "$DEST"
echo "installed: $DEST"
case ":$PATH:" in
  *":$(dirname "$DEST"):"*) ;;
  *) echo "add to PATH: export PATH=\"$(dirname "$DEST"):\$PATH\"" ;;
esac
echo "next: openibox key <ibk_...>"
echo "optional: openibox enable  (guard persistence across reboot/login)"
