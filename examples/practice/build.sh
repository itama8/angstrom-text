#!/usr/bin/env bash
# Build the 3 interactive Dune practice documents via the angstrom CLI.
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
BIN="${ANGSTROM_BIN:-$ROOT/target/debug/angstrom}"
if [[ ! -x "$BIN" ]]; then
  BIN="${ANGSTROM_BIN:-$(command -v angstrom)}"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

for name in 01-inheritance-litany 02-markers-ecology 03-tables-and-landscape; do
  num="${name%%-*}"
  rm -f "$DIR/$name.angst"
  "$BIN" new "$WORK/$name-empty.angst" "$DIR/$name.template"
  "$BIN" apply --strict "$WORK/$name-empty.angst" "$DIR/$name.angst" "$DIR/${num}-ops.json"
  "$BIN" read --strict "$DIR/$name.angst" > /dev/null
  echo "Built $name.angst"
done
