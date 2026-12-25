# Angstrom CLI Reference

Exact syntax, batch schemas, grid operations, and JSON contracts for `angstrom` (`.angst` v2).

## Global flags and exit codes

- `--json`: Emit one JSON object on stdout and keep stderr clean. Success returns `{"ok": true, ..., "warnings": [...]}`. Failure returns `{"ok": false, "error": {"code": "...", "message": "..."}, "details"?: ...}`. `read --json` returns `{ok, document, warnings}`. Plain `read` prints the document JSON alone.
- `--strict`: Refuse with exit code `3` (writing nothing) when a dual-format `.angst` has a divergent Word view, a `template` switch leaves roles or named pages unstyled, or `edit`/`set-cell` drops inline marks. Rejected on `new`, `bench`, `launch`, `serve`, and `version`.
- `--`: End option parsing for text arguments starting with `-`.
- **No overwrite:** Every command taking `OUTPUT` fails if `OUTPUT` already exists.
- **Exit codes:** `0` ok, `1` content/validation error, `2` usage error, `3` refused by `--strict`.

## Inspection commands

```bash
angstrom version
angstrom read [--json] [--strict] INPUT
angstrom outline [--json] [--strict] INPUT
angstrom numbers [--json] [--strict] INPUT
angstrom table [--json] [--strict] INPUT TABLE_ID
```

- `outline`: TSV with header row (`id`, `role`, `marker`, `page`, preview). Tables report dimensions instead of cell contents.
- `numbers`: TSV (`id<TAB>marker<TAB>text`) for top-level paragraphs with derived markers.
- `table`: TSV with one row per cell paragraph (1-based `row`, `column`, spans, paragraph `id`, `role`, `text`). The table summary prints to stderr.

## Single-edit commands

```bash
angstrom new [--json] OUTPUT [TEMPLATE_FILE]
angstrom edit [--json] [--strict] INPUT OUTPUT PARAGRAPH_ID TEXT
angstrom replace [--json] [--strict] INPUT OUTPUT PARAGRAPH_ID FROM TO TEXT
angstrom style [--json] [--strict] INPUT OUTPUT PARAGRAPH_NUMBER ROLE
angstrom style-block [--json] [--strict] INPUT OUTPUT PARAGRAPH_ID ROLE
angstrom page [--json] [--strict] INPUT OUTPUT FIRST_ID LAST_ID [NAME]
angstrom insert-paragraph [--json] [--strict] INPUT OUTPUT AFTER_ID ROLE TEXT
angstrom insert-figure [--json] [--strict] INPUT OUTPUT AFTER_ID FILE [--png FILE] [--width PERCENT] [--alt TEXT]
angstrom insert-table [--json] [--strict] INPUT OUTPUT AFTER_ID FILE [--html|--tsv]
angstrom set-cell [--json] [--strict] INPUT OUTPUT TABLE_ID ROW COLUMN TEXT
angstrom grid [--json] [--strict] INPUT OUTPUT TABLE_ID OP_JSON
angstrom template [--json] [--strict] INPUT OUTPUT RULES_FILE
```

Behavior notes:
- `new` creates one empty paragraph `p1` using the template's first style rule (`Title` in starter templates).
- `edit` remaps marks only if the old text survives once in the new text. Otherwise it drops marks in that paragraph.
- `replace` edits the 0-based UTF-16 half-open range `[FROM, TO)` inside one paragraph (top-level or inside a table cell). `FROM == TO` inserts. Marks outside the range stay intact.
- `style` targets the 1-based Nth top-level paragraph. `style-block` targets any top-level or cell paragraph by `id`.
- `insert-paragraph` inherits `AFTER_ID`'s `page` and allocates the first free `pN` ID.
- `insert-figure` stores a PNG, JPEG or SVG (up to 5 MB) in the document, inherits `AFTER_ID`'s `page` and allocates the first free `figN` ID. Give an SVG a `--png` copy or Word may not show it. `--width` is 10 to 100 percent of the text width.
- `set-cell` uses 1-based `ROW` and `COLUMN` and replaces the entire cell (removing extra paragraphs in multi-paragraph cells, reported in `warnings` and `changes.removed_paragraph_ids`).
- `page` sets `NAME` on the contiguous top-level block range `FIRST_ID..=LAST_ID`. Omit `NAME` to clear it.

## Atomic batch command (`apply`)

```bash
angstrom apply [--json] [--strict] INPUT OUTPUT OPS.json
cat ops.json | angstrom apply [--json] [--strict] INPUT OUTPUT -
```

Operations execute in order on an in-memory copy. On failure, `angstrom` reports the failing operation index and target and writes nothing.

| `op` | Fields | Notes |
| --- | --- | --- |
| `edit` | `id`, `text` | Replaces whole paragraph text. |
| `replace` | `id`, `from`, `to`, `text` | 0-based UTF-16 range `[from, to)`. |
| `style` | `id`, `role` | Restyles paragraph by ID (like `style-block`). |
| `insert-paragraph` | `after`, `role`, `text`, `as`? | Assigns optional alias for later `$alias` refs. |
| `page` | `first`, `last`, `name`? | Omit `name` or pass `null` to clear. |
| `insert-table` | `after`, `file` or `content`, `format`?, `as`? | `format` is `"tsv"` or `"html"` (auto-detected if omitted). |
| `insert-figure` | `after`, `file`, `png`?, `width`?, `alt`?, `as`? | Paths are relative to the working directory. Follow with a `FigureCaption` paragraph. |
| `set-cell` | `table`, `row`, `column`, `text` | 1-based `row` and `column`. |
| `grid` | `table`, `grid` | Embeds a grid operation object (0-based coordinates). |
| `template` | `file` or `content`, `strict`? | Command-level `--strict` overrides per-op `strict: false`. |

**Aliases:** Any `insert-paragraph`, `insert-figure` or `insert-table` may carry `"as": "name"`. Later ops refer to that generated block ID as `"$name"` in `id`, `after`, `first`, `last`, `table`, or `target`.

## Grid operations (`grid` command and `apply` `grid` op)

All row, column, and index values in `parse_grid_op_json` are **0-based** (top-left cell is `row: 0, column: 0`).

| `type` | JSON shape | Notes |
| --- | --- | --- |
| `insert` | `{"type":"insert","axis":"row\|column","index":1,"count":1}` | `count` defaults to `1`. |
| `delete` | `{"type":"delete","axis":"row\|column","index":1,"count":1}` | Cannot delete the last row or column. |
| `move` | `{"type":"move","axis":"row\|column","index":2,"delta":-1}` | Shifts row or column by signed `delta`. |
| `merge` | `{"type":"merge","row":0,"column":0,"bottom":0,"right":3}` | Inclusive 0-based rectangle; also accepts `r`/`c`. |
| `split` | `{"type":"split","row":0,"column":0}` | Unmerges anchor cell. |
| `clear` | `{"type":"clear","cells":[[1,0],[1,1]]}` | Clears text in listed `[row, col]` pairs. |
| `widths` | `{"type":"widths","widths":[120,240]}` | Pixels per column in `[64, 4000]`; `null` resets to auto. |
| `freeze` | `{"type":"freeze","rows":1,"columns":0}` | Repeats frozen header rows across page breaks; `null` or `{}` clears. |

## Export, benchmark, and server commands

```bash
angstrom export-docx [--json] [--strict] INPUT OUTPUT.docx
angstrom export-angst [--json] [--strict] INPUT OUTPUT.angst
angstrom bench [PARAGRAPHS]
angstrom launch [--port N] [--no-open]
angstrom serve [--port 3000] [--host 0.0.0.0] [--workspace DIR | --file FILE] [--no-open]
```

- `export-docx`: Produces an editable Word file with named styles, tables, embedded SIL OFL fonts, and live page fields. Fidelity warnings (such as omitted continuation labels or Word-unsupported `word-spacing`) go to stderr or `--json` `warnings`.
- `export-angst`: Produces a dual-format zip package containing Word XML plus uncompressed `angst/document.json`.
- `serve`: Loopback needs no key. LAN links carry a per-run access key cookie and enforce `Host`/`Origin` checks. `--workspace` and `--file` are mutually exclusive.

## Document JSON schema (`.angst` v2)

Top-level keys: `version` (`2`), `template` (string), `blocks` (non-empty array), `marks` (array).

- **Paragraph block:** `{"type":"paragraph","id":"p1","role":"Body","text":"...","page"?: "Landscape"}`. No `\n` or `\r` in `text`.
- **Table block:** `{"type":"table","id":"t1","page"?: "Landscape","widths"?: [...],"freeze"?: {"rows":1,"columns":0},"rows":[[cell|null,...]]}`. Merged cells anchor at top-left with `rowSpan`/`colSpan >= 1`, and covered slots are `null`. Each cell carries a non-empty `paragraphs` array (without `type`) and optional scalar `value`.
- **Mark:** `{"kind":"bold"|"italic"|"underline","from":{"id":"p1","offset":0},"to":{"id":"p1","offset":6}}`. Offsets are 0-based UTF-16 code units, strictly ordered (`from < to`), within one text flow (all top-level paragraphs share one flow, and each table cell is its own flow).
