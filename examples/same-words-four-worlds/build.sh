#!/usr/bin/env bash
# Build one 15-role Dune dossier and swap it losslessly across 5 templates with --strict.
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
BIN="${ANGSTROM_BIN:-$ROOT/target/debug/angstrom}"
if [[ ! -x "$BIN" ]]; then
  BIN="${ANGSTROM_BIN:-$(command -v angstrom)}"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

rm -f "$DIR"/arrakis-*.angst

echo "1. Building base dossier in Proposal template..."
"$BIN" new "$WORK/empty.angst" "$ROOT/templates/proposal.template"
"$BIN" apply --strict "$WORK/empty.angst" "$DIR/arrakis-proposal.angst" "$DIR/ops.json"

echo "2. Lossless --strict template swap -> Engineering Report..."
"$BIN" template --strict "$DIR/arrakis-proposal.angst" "$DIR/arrakis-report.angst" "$ROOT/templates/engineering-report.template"

echo "3. Lossless --strict template swap -> Essay..."
"$BIN" template --strict "$DIR/arrakis-proposal.angst" "$DIR/arrakis-essay.angst" "$ROOT/templates/essay.template"

echo "4. Lossless --strict template swap -> Notes..."
"$BIN" template --strict "$DIR/arrakis-proposal.angst" "$DIR/arrakis-notes.angst" "$ROOT/templates/notes.template"

echo "5. Lossless --strict template swap -> Imperial Chronicle (A5)..."
"$BIN" template --strict "$DIR/arrakis-proposal.angst" "$DIR/arrakis-chronicle.angst" "$DIR/imperial-chronicle.template"

echo "All 5 documents built with ZERO role or page loss!"
