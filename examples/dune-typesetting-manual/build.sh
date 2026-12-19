#!/usr/bin/env bash
# Build the Dune Typesetting & Composability Manual using the angstrom CLI.
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
BIN="${ANGSTROM_BIN:-$ROOT/target/debug/angstrom}"
if [[ ! -x "$BIN" ]]; then
  BIN="${ANGSTROM_BIN:-$(command -v angstrom)}"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

echo "1. Creating empty document from dune-manual.template..."
"$BIN" new "$WORK/empty.angst" "$DIR/dune-manual.template"

echo "2. Applying atomic batch operations (ops.json) with --strict..."
"$BIN" apply --strict --json "$WORK/empty.angst" "$WORK/applied.angst" "$DIR/ops.json" > "$WORK/apply-result.json"

echo "3. Anchoring validated UTF-16 inline marks..."
python3 - "$WORK/applied.angst" "$WORK/apply-result.json" "$DIR/marks.json" "$WORK/marked.angst" <<'PY'
import json, sys

doc_path, apply_path, marks_path, out_path = sys.argv[1:5]
doc = json.load(open(doc_path))
apply_res = json.load(open(apply_path))
marks_spec = json.load(open(marks_path))

# Map each alias -> created block id from ops.json order + apply results, or match by text
by_id = {}
for b in doc["blocks"]:
    if b["type"] == "paragraph":
        by_id[b["id"]] = b["text"]

def utf16_len(s: str) -> int:
    return len(s.encode("utf-16-le")) // 2

marks = []
for entry in marks_spec:
    target_text = entry["text_contains"]
    kind = entry["kind"]
    substr = entry["substring"]
    matched_id = None
    for b in doc["blocks"]:
        if b["type"] == "paragraph" and target_text in b["text"]:
            matched_id = b["id"]
            break
    if not matched_id:
        raise SystemExit(f"Could not find paragraph matching: {target_text[:60]}")
    full = by_id[matched_id]
    occ = entry.get("occurrence", 1)
    pos = -1
    start_search = 0
    for _ in range(occ):
        pos = full.find(substr, start_search)
        if pos < 0: break
        start_search = pos + len(substr)
    if pos < 0:
        raise SystemExit(f"Substring {substr!r} not found in {matched_id}")
    start_u16 = utf16_len(full[:pos])
    end_u16 = start_u16 + utf16_len(substr)
    marks.append({
        "kind": kind,
        "from": {"id": matched_id, "offset": start_u16},
        "to": {"id": matched_id, "offset": end_u16},
    })

doc["marks"] = marks
with open(out_path, "w") as f:
    json.dump(doc, f, ensure_ascii=False, indent=2)
print(f"   Anchored {len(marks)} UTF-16 inline marks.")
PY

echo "4. Validating marked document with angstrom read --strict..."
"$BIN" read --strict "$WORK/marked.angst" > /dev/null

rm -f "$DIR/dune-manual.angst" "$DIR/dune-manual.docx"
cp "$WORK/marked.angst" "$DIR/dune-manual.angst"

echo "5. Exporting editable Word document (.docx)..."
"$BIN" export-docx --strict "$DIR/dune-manual.angst" "$DIR/dune-manual.docx"

echo "6. Verifying dual-format .angst round-trip..."
"$BIN" export-angst --strict "$DIR/dune-manual.angst" "$WORK/portable.angst"
"$BIN" read --strict "$WORK/portable.angst" > /dev/null

echo "7. Derived markers (angstrom numbers):"
"$BIN" numbers "$DIR/dune-manual.angst" | head -n 35
echo "Done: $DIR/dune-manual.angst and $DIR/dune-manual.docx"
