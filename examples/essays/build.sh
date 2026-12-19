#!/usr/bin/env bash
# Build all three Dune literary explorations using literary-voices.template and export PDFs.
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
BIN="${ANGSTROM_BIN:-$ROOT/target/debug/angstrom}"
if [[ ! -x "$BIN" ]]; then
  BIN="${ANGSTROM_BIN:-$(command -v angstrom)}"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

for slug in 01-the-stranger-in-the-tent 02-the-skin-of-the-world 03-minds-made-of-flesh; do
  EDIR="$DIR/$slug"
  NAME="${slug#??-}"
  echo "=== Building $slug ==="
  rm -f "$EDIR/$NAME.angst" "$EDIR/$NAME.pdf"
  "$BIN" new "$WORK/$slug-empty.angst" "$DIR/literary-voices.template"
  "$BIN" apply --strict "$WORK/$slug-empty.angst" "$WORK/$slug-applied.angst" "$EDIR/ops.json" > /dev/null

  python3 - "$WORK/$slug-applied.angst" "$EDIR/marks.json" "$WORK/$slug-marked.angst" <<'PY'
import json, sys

doc_path, marks_path, out_path = sys.argv[1:4]
doc = json.load(open(doc_path))
marks_spec = json.load(open(marks_path))

def utf16_len(s: str) -> int:
    return len(s.encode("utf-16-le")) // 2

marks = []
for entry in marks_spec:
    target = entry["text_contains"]
    kind = entry["kind"]
    substr = entry["substring"]
    occ = entry.get("occurrence", 1)
    matched = None
    for b in doc["blocks"]:
        if b["type"] == "paragraph" and target in b["text"]:
            matched = b
            break
    if not matched:
        raise SystemExit(f"No paragraph matching: {target[:60]}")
    full = matched["text"]
    pos = -1
    s = 0
    for _ in range(occ):
        pos = full.find(substr, s)
        if pos < 0:
            break
        s = pos + len(substr)
    if pos < 0:
        raise SystemExit(f"Substring {substr!r} (occ={occ}) not found in {matched['id']}")
    u0 = utf16_len(full[:pos])
    u1 = u0 + utf16_len(substr)
    marks.append({
        "kind": kind,
        "from": {"id": matched["id"], "offset": u0},
        "to": {"id": matched["id"], "offset": u1},
    })

block_order = {b["id"]: i for i, b in enumerate(doc["blocks"]) if b["type"] == "paragraph"}
marks.sort(key=lambda m: (block_order[m["from"]["id"]], m["from"]["offset"], m["to"]["offset"]))

doc["marks"] = marks
with open(out_path, "w") as f:
    json.dump(doc, f, ensure_ascii=False, indent=2)
print(f"   Anchored {len(marks)} inline marks.")
PY

  "$BIN" read --strict "$WORK/$slug-marked.angst" > /dev/null
  cp "$WORK/$slug-marked.angst" "$EDIR/$NAME.angst"

  ANGSTROM_BIN="$BIN" "$ROOT/scripts/page-images.sh" --dpi 110 "$EDIR/$NAME.angst" "$WORK/$slug-preview" > /dev/null
  cp "$WORK/$slug-preview/print.pdf" "$EDIR/$NAME.pdf"
  mkdir -p "$ROOT/examples/pdfs"
  cp "$WORK/$slug-preview/print.pdf" "$ROOT/examples/pdfs/$slug.pdf"
  echo "   Wrote $EDIR/$NAME.angst and $EDIR/$NAME.pdf"
done
