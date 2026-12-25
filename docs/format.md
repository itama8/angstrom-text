# The `.angst` Document Format

`.angst` is Angstrom Text's native document format: a document whose content is UTF-8 JSON (schema **v2**) that stores **words and rules, never layout**. Page breaks, section numbers, table rules, folios, and sheet geometry are always derived from the document plus its template, so the same file paginates identically on a laptop, a phone, and in print.

A `.angst` file saved from the editor or CLI is a **dual-format package** — a Word document with that JSON stored inside (see [Saved file form](#saved-file-form-one-file-for-angstrom-and-word)). Plain JSON `.angst` files remain valid input everywhere.

The schema is defined by `crates/engine/src/document.rs` and validated by `Document::validate`.

---

## Top-level object

```json
{
  "version": 2,
  "template": "Page {\n  size: A4;\n  orientation: portrait;\n}\nBody {\n  font-family: \"Source Serif 4\", serif;\n  font-size: 11pt;\n  line-height: 1.45;\n}\nHeading {\n  font-size: 16pt;\n  font-weight: 600;\n  next: Body;\n  keep: next together;\n}\n",
  "blocks": [
    {
      "type": "paragraph",
      "id": "p1",
      "role": "Heading",
      "text": "Context and objectives"
    },
    {
      "type": "paragraph",
      "id": "p2",
      "role": "Body",
      "text": "Alder Street School draws most of its non-potable water from the municipal network."
    }
  ],
  "marks": []
}
```

| Field | Type | Notes |
| --- | --- | --- |
| `version` | integer | Must be `2`. |
| `template` | string | Self-contained copy of the document's typesetting rules (template grammar, below). Documents never depend on an external template library to render. |
| `blocks` | array | Non-empty, ordered list of paragraphs and tables. |
| `marks` | array | Inline emphasis ranges. May be empty. |

Workspace files saved under `angstrom serve --workspace` additionally carry internal `_angstrom` revision metadata for conditional saves and bounded history. **Save `.angst`** exports a clean document without that metadata. See [storage.md](storage.md).

---

## Saved file form: one file for Angstrom and Word

A `.angst` file saved from the editor (**Save `.angst`**), the CLI (`angstrom export-angst`), or written back by `serve --file` is a zip package that is simultaneously:

- **A Word document** — the same parts `export-docx` writes (`word/document.xml`, styles, embedded fonts, headers/footers), so Word can open the file directly (File → Open, or associate `.angst` with Word).
- **An Angstrom document** — the document's native JSON (the schema above) stored as `angst/document.json`, uncompressed (zip method 0) so the reader needs no inflater.

`[Content_Types].xml` declares the part as `application/json`; Word ignores parts it has no relationship to. The engine reads the JSON back byte-for-byte, so opening a saved `.angst` in Angstrom loses nothing to the Word view. `export_angst` and `read_angst` in `crates/engine/src/angst.rs` implement both directions.

**Which copy wins:** the embedded `angst/document.json` is the source of truth. Angstrom never reads `word/document.xml` when opening a file, so edits made to the Word view (in Word or by another tool) are ignored on reopen. Every CLI command that reads a package performs a conservative text check and warns when `word/document.xml` no longer contains the embedded document's paragraphs (in `--json` output the warning is in `warnings`); `--strict` refuses to continue with exit code 3. Editing in Word is not a supported two-way workflow.

- **Plain JSON `.angst` files** (written by earlier builds and by workspace storage) still open: `read_angst` treats any input that does not start with a zip header as UTF-8 JSON.
- **Workspace files** under `--workspace` stay plain JSON with internal revision metadata; only downloaded/saved `.angst` files are dual-format.
- **Word fidelity** matches DOCX export: the Word view is a formatting-faithful copy, and layout notes reported on export apply to it.

---

## Blocks

Every block has a unique, non-empty `id`. Ids are stable across edits and anchor inline marks.

### Paragraph

```json
{ "type": "paragraph", "id": "p2", "role": "Body", "text": "…", "page": "Landscape" }
```

| Field | Type | Notes |
| --- | --- | --- |
| `type` | `"paragraph"` | |
| `id` | string | Unique across the whole document, including table-cell paragraphs. |
| `role` | string | Must name a style rule in `template` (for example `Body`, `Heading`, `Finding`). |
| `text` | string | Must not contain `\n` or `\r`; each paragraph is a single line of source text that wraps at layout time. |
| `page` | string *(optional)* | Names a `Page <Name>` rule in `template`; omitted means the document's default page. |

### Table

```json
{
  "type": "table",
  "id": "t1",
  "page": "Landscape",
  "widths": [320, 180, 180],
  "freeze": { "rows": 1, "columns": 0 },
  "rows": [
    [
      { "rowSpan": 1, "colSpan": 1, "paragraphs": [{ "id": "c1", "role": "TableHead", "text": "Item" }] },
      { "rowSpan": 1, "colSpan": 1, "paragraphs": [{ "id": "c2", "role": "TableHead", "text": "Cost" }] }
    ],
    [
      { "rowSpan": 1, "colSpan": 1, "value": 2.75, "paragraphs": [{ "id": "c3", "role": "Table", "text": "2.75" }] },
      null
    ]
  ]
}
```

| Field | Type | Notes |
| --- | --- | --- |
| `id` | string | Unique across the whole document. |
| `page` | string *(optional)* | Named page rule. |
| `widths` | array of numbers *(optional)* | One finite width in pixels per column, each in `[64, 4000]`. Omitted lets the template's table rule decide. |
| `freeze` | object *(optional)* | `{ "rows": n, "columns": n }` frozen rows/columns; counts must not exceed the grid size. Frozen header rows repeat across page breaks. |
| `rows` | 2-D array | Rectangular, row-major grid of cells or `null`. |

**Cells** use camelCase keys:

- `rowSpan`, `colSpan` — integers ≥ 1, within the grid bounds. Merged cells are anchored at their top-left slot; every slot they cover is `null` in `rows`. Slots that are neither anchors nor covered must contain a cell.
- `value` *(optional)* — a typed scalar: boolean, finite number, or string, stored alongside the cell's rendered paragraphs.
- `paragraphs` — non-empty array of paragraph objects (same shape as top-level paragraphs, without `type`). Each paragraph id is unique document-wide.

### Figures

```json
{ "type": "figure", "id": "fig1", "image": "data:image/svg+xml;base64,PHN2Zy…", "size": [706, 501], "width": 80, "alt": "Section through the wet well" }
```

| Field | Type | Notes |
| --- | --- | --- |
| `type` | `"figure"` | A picture on its own line, stored inside the document. |
| `id` | string | Unique across the whole document. |
| `image` | string | PNG, JPEG or SVG as a base64 `data:` URI. Links to files or web pages are refused. |
| `fallback` | string *(optional)* | For an SVG only: a PNG `data:` URI of the same picture, shown by Word versions that cannot draw SVG. |
| `size` | array | The picture's own `[width, height]` in CSS pixels. |
| `width` | number *(optional)* | Printed width, 10 to 100 percent of the text width. Without it the picture prints at its own size. |
| `alt` | string *(optional)* | Description for readers who cannot see the picture. |
| `page` | string *(optional)* | Named page rule. |

The height is derived. A figure never prints wider than the text or taller than 88% of the page, and never splits. Its caption is an ordinary paragraph after it; in the starter templates `FigureCaption` numbers itself and stays on the figure's page (`keep: previous`).

### Generated contents and lists

```json
{ "type": "generated", "id": "gen1", "kind": "toc", "levels": [1, 3] }
```

| Field | Type | Notes |
| --- | --- | --- |
| `type` | `"generated"` | Live block whose entries are derived, never stored. |
| `id` | string | Unique across the whole document. |
| `kind` | string | `"toc"` (table of contents), `"lot"` (list of tables), or `"lof"` (list of figures). |
| `title` | string *(optional)* | Overrides the default heading ("Table of Contents", "List of Tables", "List of Figures"). |
| `levels` | array *(optional)* | For `toc`: `[from, to]` inclusive heading levels, default `[1, 3]`. Headings map `Heading`→1, `Heading2`/`Subheading`→2, `Heading3`→3, `Heading4`→4, `Heading5`→5. |
| `label` | string *(optional)* | For `lot`/`lof`: caption prefix to match, default `"Table"` / `"Figure"`. Matches `TableCaption`/`FigureCaption` roles, or `Caption` paragraphs whose marker/text starts with the label. |
| `page` | string *(optional)* | Named page rule. |

Entries carry the target paragraph's derived marker, text, heading level, and target id. Page numbers are supplied by the host's pagination. In Word exports a generated block becomes a dirty `TOC` field (`\o "1-3"` for contents, `\c "Table"` / `\c "Figure"` for lists) inside a structured document tag, with heading outline levels on the matching role styles.

---

## Inline marks

```json
{ "kind": "bold", "from": { "id": "p2", "offset": 0 }, "to": { "id": "p2", "offset": 12 } }
```

- `kind` — `"bold"`, `"italic"`, or `"underline"`.
- `from` / `to` — `{ "id", "offset" }`, where `id` names a paragraph and `offset` is measured in **UTF-16 code units** (matching JavaScript string indices), within `[0, text.length]`.
- Both endpoints must lie in the same **text flow**: all top-level paragraphs share one flow; each table cell is its own flow.
- `from` must come strictly before `to` in document order, or at a smaller offset within the same paragraph.

---

## Template rules embedded in `template`

The `template` string is a sequence of CSS-like rule blocks in Angstrom's template grammar (parsed by `crates/engine/src/template.rs`):

```text
Page {
  size: A4;
  orientation: portrait;
  folio: "Page 1 of 1";
  folio-position: bottom-center;
}
Page Landscape {
  orientation: landscape;
}
Body {
  font-family: "Source Serif 4", serif;
  font-size: 11pt;
  line-height: 1.45;
  color: #1b1f24;
}
Heading {
  font-size: 16pt;
  font-weight: 600;
  padding-top: 18pt;
  padding-bottom: 6pt;
  marker: "1.";
  next: Body;
  keep: next together;
}
Table {
  rule-top: 1pt solid #12303a;
  rule-header: 0.75pt solid #12303a;
  rule-bottom: 1pt solid #12303a;
  numeric-align: right;
}
```

- **`Page` / `Page <Name>`** — paper size (`A3`, `A4`, `A5`, `Letter`, `Legal`), orientation, margins, folios. `Page <N>` applies from page N onward; `Page <Name>` is referenced by a block's `page` field.
- **Style rules** — named roles. `Body` is the single required rule; every other role inherits unset properties from `Body` in one level only.
- **Properties** — 17 visual settings (`font-family`, `font-size`, `font-weight`, `font-style`, `line-height`, `letter-spacing`, `word-spacing`, `color`, `text-align`, `text-indent`, `text-transform`, `text-decoration`, `padding-top/bottom/left/right`, `font-variant-numeric`) plus flow controls `next` (role created by Enter), `marker` (derived auto-numbering, e.g. `"1."`, `"1.1."`, `"Table 1:"`), and `keep` (`next`, `previous`, `together`, `none`; combinable).
- **`Table`** — booktabs rules, header fill/color/weight, cell padding, numeric alignment, width, and `freeze.rows`.

Everything not written into the file is **derived at read time**: page breaks, marker numbers, folio text, table continuation labels, sheet geometry, and DOCX output. This is why `.angst` files remain stable and portable across templates.

---

## Validation invariants

`Document::validate` rejects a document unless all of these hold:

- `version` is `2`; `blocks` is non-empty.
- Every block and cell-paragraph `id` is non-empty and unique.
- Paragraph `role` and `page` values are semantic labels. A name the embedded template does not define is valid: it renders with `Body` / the default page and regains its styling when a template defines the name again.
- Paragraph text contains no newlines.
- Tables are rectangular, non-empty, with valid spans, no overlapping or dangling merged slots, at least one paragraph per cell, valid `widths`, and in-bounds `freeze`.
- Numbers in `value` and `widths` are finite.
- Marks reference existing paragraphs, stay within text bounds, share one flow, and are strictly ordered.

---

## Inspecting and creating files from the CLI

```bash
angstrom new doc.angst                                  # starter document with default template
angstrom read doc.angst                                 # validate and print the document
angstrom outline doc.angst                              # ids, roles, markers, pages, previews
angstrom table doc.angst t1                             # inspect one table cell by cell
angstrom edit doc.angst a.angst p1 "Water Supply Proposal"
angstrom replace a.angst a2.angst p1 7 12 "criteria"   # range edit; keeps marks outside the range
angstrom insert-paragraph a2.angst b.angst p1 Body "Design basis"
angstrom template b.angst c.angst templates/essay.template   # switches template; keeps role/page labels
angstrom template --strict c.angst d.angst templates/essay.template  # refuses if a role/page is unstyled
angstrom numbers c.angst                                # derived heading numbers, not stored in the file
angstrom grid c.angst d.angst t1 '{"type":"freeze","rows":1}'
angstrom apply c.angst e.angst ops.json                 # batch operations, all-or-nothing
angstrom export-docx e.angst report.docx                # editable Word export
angstrom export-angst e.angst saved.angst               # dual-format .angst (opens in Word too)
```

`edit` and `set-cell` remap inline marks when the old paragraph text survives once in the new text (for example a prefix insertion) and drop marks anchored in a rewritten or removed paragraph with a warning naming the paragraph IDs when the text is rewritten (`--strict` refuses instead). `set-cell` replaces the whole cell: a one-line write removes any extra paragraphs, reported as `paragraphs_removed` with `removed_paragraph_ids` and surfaced as a warning. `replace` edits a UTF-16 half-open range inside one paragraph and keeps every other paragraph and mark; the same op is available in `apply`.

Output contract: stdout carries the result (`wrote path`, or the document/listing); stderr carries diagnostics. `--json` prints one JSON object on stdout and keeps stderr clean: `{ok: true, ...data, warnings}` on success, `{ok: false, error: {code, message}, details?}` on failure. `read --json` returns `{ok, document, warnings}`; plain `read` prints the document JSON alone. Exit codes: `0` ok, `1` content error, `2` usage error, `3` refused by `--strict`.

`--strict` is accepted by every command that reads an `.angst` input (and rejected by commands where it has no effect). It refuses with exit code 3 and writes nothing when (a) the input's Word view disagrees with its embedded document, (b) a template switch leaves a role or named page unstyled by the new template, or (c) an edit would drop inline marks. Template switches never rewrite roles or pages: unstyled names are kept and render as `Body` / the default page, so switching back restores them. Inside `apply`, the command-level flag applies to every operation; a per-operation `"strict"` must be a JSON boolean. Run `angstrom <COMMAND> --help` for usage and examples (including every `grid` operation, the `apply` batch schema, and `"as"`/`"$alias"` references).

The CLI, the WASM bridge used by the browser editor, and `.angst`/DOCX export all call the same pure engine functions in `crates/engine`.
