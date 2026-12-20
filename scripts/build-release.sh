#!/usr/bin/env bash
# Build Linux and Windows release binaries locally. macOS (arm64) is built by
# the Release GitHub Actions workflow (.github/workflows/release.yml).
set -euo pipefail
cd "$(dirname "$0")/.."

# Prefer the rustup toolchain so cross-compilation targets are visible even
# when a distro cargo/rustc shadows it.
if [ -x "$HOME/.cargo/bin/cargo" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

OUT=dist
mkdir -p "$OUT"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "==> Linux (x86_64-unknown-linux-gnu)"
cargo build --release --locked -p angstrom-cli
cp target/release/angstrom "$TMP/angstrom"
tar -czf "$OUT/angstrom-linux-x86_64.tar.gz" -C "$TMP" angstrom

echo "==> Windows (x86_64-pc-windows-gnu)"
if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
  echo "error: missing mingw-w64 cross compiler." >&2
  echo "Install it first, e.g. on Arch: sudo pacman -S mingw-w64-gcc" >&2
  exit 1
fi
rustup target add x86_64-pc-windows-gnu
cargo build --release --locked -p angstrom-cli --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/angstrom.exe "$TMP/angstrom.exe"
(cd "$TMP" && zip -q -FS "$OLDPWD/$OUT/angstrom-windows-x86_64.zip" angstrom.exe)

ls -lh "$OUT"/angstrom-*
