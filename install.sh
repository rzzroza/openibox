#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="${1:-}"
if [ -z "$DEST" ]; then
  if [ -w /usr/local/bin ] 2>/dev/null; then
    DEST=/usr/local/bin/openibox
  else
    DEST="$HOME/.local/bin/openibox"
  fi
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found; install a Rust toolchain first (https://rustup.rs)" >&2
  exit 1
fi
(cd "$ROOT" && cargo build --release)
mkdir -p "$(dirname "$DEST")"
install -m 755 "$ROOT/target/release/openibox" "$DEST"
echo "installed: $DEST"
case ":$PATH:" in
  *":$(dirname "$DEST"):"*) ;;
  *) echo "add to PATH: export PATH=\"$(dirname "$DEST"):\$PATH\"" ;;
esac
echo "next: openibox key <ibk_...>"
echo "optional: openibox enable  (guard persistence across reboot/login)"
