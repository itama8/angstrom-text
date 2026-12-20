# Angstrom CLI Recipes

End-to-end patterns for atomic authoring, tables, inline marks, template swaps, and visual PDF/PNG verification.

## 1. Atomic multi-section document with a Landscape table

Stage inside a temp directory, build in reading order using `$alias` references, validate with `--strict`, then publish:

```bash
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

angstrom new "$WORK/empty.angst" templates/engineering-report.template

cat <<'EOF' > "$WORK/ops.json"
[
  {"op": "style", "id": "p1", "role": "Title"},
  {"op": "edit", "id": "p1", "text": "Pump Station P-3 Assessment"},
  {"op": "insert-paragraph", "after": "p1", "role": "Heading", "text": "Summary", "as": "h1"},
  {"op": "insert-paragraph", "after": "$h1", "role": "Body", "text": "Peak demand reached 150 m3/d.", "as": "b1"},
  {"op": "insert-paragraph", "after": "$b1", "role": "TableCaption", "text": "Asset register", "as": "tc1"},
  {"op": "page", "first": "$tc1", "last": "$tc1", "name": "Landscape"},
  {"op": "insert-table", "after": "$tc1", "format": "tsv", "as": "t1",
   "content": "Asset\tStatus\tFlow (m3/d)\nPump A\tActive\t75.0\nPump B\tStandby\t75.0"},
  {"op": "grid", "table": "$t1", "grid": {"type": "freeze", "rows": 1}},
  {"op": "grid", "table": "$t1", "grid": {"type": "widths", "widths": [180, 140, 120]}},
  {"op": "page", "first": "$t1", "last": "$t1", "name": "Landscape"}
]
EOF

angstrom apply --strict --json "$WORK/empty.angst" "$WORK/built.angst" "$WORK/ops.json" > /dev/null
angstrom read --strict "$WORK/built.angst" > /dev/null
mv "$WORK/built.angst" report.angst
```

To return to portrait after a mid-document Landscape table, define `Page Portrait { size: A4; orientation: portrait; ... }` in the template and assign `"name": "Portrait"` to the next section heading.

## 2. Clean merged category row inside a table

`grid merge` uses 0-based coordinates and appends empty paragraphs from covered cells into the anchor. Collapse the anchor cell with 1-based `set-cell` right after merging:

```json
[
  {"op": "grid", "table": "$t1", "grid": {"type": "merge", "row": 1, "column": 0, "bottom": 1, "right": 3}},
  {"op": "set-cell", "table": "$t1", "row": 2, "column": 1, "text": "Group Header"}
]
```

## 3. Add validated UTF-16 inline marks

Because no CLI subcommand creates new marks, compute UTF-16 code-unit offsets in Python, sort marks in document order, write `marks`, and validate with `angstrom read --strict`:

```bash
python3 - "$WORK/built.angst" "$WORK/marked.angst" <<'PY'
import json, sys

doc = json.load(open(sys.argv[1]))
specs = [
    ("p2", "italic", "important phrase"),
    ("p2", "bold", "key figure"),
]

def u16_len(s: str) -> int:
    return len(s.encode("utf-16-le")) // 2

by_id = {b["id"]: b["text"] for b in doc["blocks"] if b["type"] == "paragraph"}
order = {b["id"]: i for i, b in enumerate(doc["blocks"]) if b["type"] == "paragraph"}

marks = []
for pid, kind, sub in specs:
    full = by_id[pid]
    idx = full.find(sub)
    assert idx >= 0, f"{sub!r} not found in {pid}"
    start = u16_len(full[:idx])
    marks.append({
        "kind": kind,
        "from": {"id": pid, "offset": start},
        "to": {"id": pid, "offset": start + u16_len(sub)},
    })

marks.sort(key=lambda m: (order[m["from"]["id"]], m["from"]["offset"], m["to"]["offset"]))
doc["marks"] = marks
json.dump(doc, open(sys.argv[2], "w"), ensure_ascii=False, indent=2)
PY

angstrom read --strict "$WORK/marked.angst" > /dev/null
```

To edit text inside a paragraph that already carries marks without dropping them, use `angstrom replace` (0-based UTF-16 `[from, to)`).

## 4. Visual specimen review and exact `@media print` PDF export

`scripts/page-images.sh` serves the `.angst` file in an isolated temp server, prints it through headless Chromium, and publishes `page-1.png`, `page-2.png`, ..., `print.pdf`, and `manifest.json`:

```bash
# Exact browser @media print PNGs + print.pdf
ANGSTROM_BIN=./target/release/angstrom scripts/page-images.sh --dpi 110 report.angst /tmp/preview/

# Selected pages only
scripts/page-images.sh --pages 1-3 --dpi 150 report.angst /tmp/preview/

# Compare against LibreOffice DOCX rendering
scripts/page-images.sh --docx report.angst /tmp/preview-docx/

# Keep the exact PDF
cp /tmp/preview/print.pdf report.pdf
```

Inspect every rendered PNG for:
- Stranded headings or captions at page bottoms (fix with `keep: next` or `keep: next together`).
- Clipped or cramped tables (adjust `widths` or move to `Page Landscape`).
- Unintended Landscape pages continuing past a wide table (add `Page Portrait` or move the table to the end).
- Left-aligned numeric cells (strip prefixes like `< ` or `%` from numeric columns so `numeric-align: right` detects pure numbers).

## 5. Lossless template swap and Word exports

```bash
# Fail with exit 3 if any role or named page would go unstyled
angstrom template --strict report.angst report-essay.angst templates/essay.template

# Export editable Word (.docx) with embedded SIL OFL fonts
angstrom export-docx --strict report.angst report.docx

# Export dual-format .angst (opens in both Word and Angstrom)
angstrom export-angst --strict report.angst report-portable.angst
```
