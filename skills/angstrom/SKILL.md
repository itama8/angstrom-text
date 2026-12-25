---
name: angstrom
description: "Use the angstrom CLI to create, inspect, edit, restyle, or export .angst documents, .template rule files, and print-ready DOCX/PDF outputs."
metadata:
  compatibility: Requires the angstrom CLI binary (.angst v2). Visual page rendering and PDF export require scripts/page-images.sh with Chromium and Poppler (pdftoppm/pdfinfo). The --docx preview mode requires LibreOffice (soffice).
---

# Angstrom CLI

Operate `angstrom` headlessly to build, inspect, edit, restyle, and export `.angst` v2 documents. Words and structure live in blocks. Layout, counters, and page breaks derive strictly from the embedded template.

## Resolve the binary

Run `angstrom version` first. If `angstrom` is not on `PATH` or lags the checkout, use `./target/release/angstrom` or `./target/debug/angstrom`. Pass `--json` to any supported command to get one JSON object on stdout (`{ok, ..., warnings}`) with clean stderr.

## Steps

Choose the narrowest path for the request. Skip steps that do not apply.

1. **Inspect before editing.** On an existing `.angst` file, run `outline` (plus `table` for target tables and `numbers` for counters) before mutating. Do not bulk-read the full JSON unless you need raw `template` rules or `marks`.
   - Done when every target block ID, role, named page, and table coordinate is known from CLI output.
2. **Choose or draft the template.** Pick a starter template from `templates/` or author a custom `.template` file. Read [`TEMPLATE-GRAMMAR.md`](TEMPLATE-GRAMMAR.md) whenever you select among the 25 starter templates, write a `.template` rule, or debug a parse error.
   - Done when `angstrom new <tmp.angst> <template>` exits 0.
3. **Mutate in an atomic stage.** Stage outputs in a temporary directory (`mktemp -d`) because `angstrom` never overwrites an existing output file. Use `angstrom apply --strict` with `$alias` references for two or more edits, and single commands only for one-off edits. Read [`CLI-REFERENCE.md`](CLI-REFERENCE.md) before writing `apply`, `grid`, `replace`, or `insert-table` invocations.
   - Done when the staged `.angst` exits 0 under `angstrom read --strict` with zero unintended warnings.
4. **Anchor inline marks if needed.** The CLI preserves and adjusts existing marks (`replace` keeps sibling marks, while `edit` and `set-cell` drop marks on rewrites unless `--strict` refuses) but has no command to create new marks. Read [`RECIPES.md`](RECIPES.md) when adding new `bold`, `italic`, or `underline` ranges.
   - Done when every added mark uses 0-based UTF-16 code-unit offsets within one flow and `angstrom read --strict` exits 0.
5. **Verify the specimen.** Run `angstrom numbers` to confirm derived counters. Whenever layout, tables, named pages, or template rules changed, render exact print pages via `scripts/page-images.sh` (see [`RECIPES.md`](RECIPES.md)) and inspect the PNGs visually.
   - Done when counters match intent and every rendered page is checked for stranded context, clipped tables, numeric misalignment, and unintended landscape carryover.
6. **Publish outputs.** Move the validated `.angst` into its target path. Run `export-docx --strict` for Word `.docx`, `export-angst --strict` for dual-format Word+Angstrom `.angst`, or copy `print.pdf` from `scripts/page-images.sh` for exact `@media print` PDF.
   - Done when every requested output file exists, passes `read --strict` (for `.angst`), and has no leftover temp files in the workspace.

## Command router

| Goal | Command |
| --- | --- |
| Create blank doc (`p1`) | `angstrom new OUTPUT [TEMPLATE_FILE]` |
| Validate or dump JSON | `angstrom read [--json] [--strict] INPUT` |
| List blocks, roles, pages | `angstrom outline [--json] [--strict] INPUT` |
| List derived markers | `angstrom numbers [--json] [--strict] INPUT` |
| Inspect one table | `angstrom table [--json] [--strict] INPUT TABLE_ID` |
| Batch edits (atomic) | `angstrom apply [--json] [--strict] INPUT OUTPUT OPS.json` |
| Replace paragraph text | `angstrom edit` or UTF-16 range `angstrom replace` |
| Restyle paragraph | `angstrom style-block INPUT OUTPUT ID ROLE` (or 1-based `style`) |
| Set/clear named page | `angstrom page INPUT OUTPUT FIRST_ID LAST_ID [NAME]` |
| Insert paragraph / table | `angstrom insert-paragraph` / `angstrom insert-table ... [--tsv\|--html]` |
| Insert drawing or photo | `angstrom insert-figure INPUT OUTPUT AFTER_ID FILE [--png FILE] [--width PERCENT] [--alt TEXT]`, then a `FigureCaption` paragraph |
| Edit cell / table grid | `angstrom set-cell` / `angstrom grid` |
| Switch template | `angstrom template [--strict] INPUT OUTPUT RULES_FILE` |
| Export Word / portable | `angstrom export-docx` / `angstrom export-angst` |
| Interactive editor | `angstrom serve [--workspace DIR \| --file FILE] [--no-open]` |

## Contracts and traps

- **Exit codes:** `0` ok, `1` content or validation error, `2` usage error, `3` refused by `--strict` (nothing written).
- **Strict safety:** Pass `--strict` on every read/write command by default. Drop `--strict` only when you intentionally allow unstyled roles during a template swap or mark drops during a full rewrite.
- **Coordinate systems differ:** `set-cell`, `style`, and `table` output use **1-based** indices. `grid` JSON (both `angstrom grid` and `apply`'s `"grid"` op) uses **0-based** `row`, `column`, `bottom`, `right`, and `index` values, despite `grid --help` stating 1-based. `replace` and `marks` use **0-based UTF-16 code-unit offsets**.
- **Named pages persist forward:** Assigning `page: "Landscape"` keeps every subsequent block on Landscape until a later block assigns a different named page (such as `Page Portrait`). In templates with only `Page Landscape`, place landscape schedules at the end of the document.
- **Non-destructive template switch:** `angstrom template` keeps unstyled roles and named pages on blocks (rendering them as `Body` or default page so switching back restores them). Use `--strict` to fail if any assignment goes unstyled.
- **Dual-format `.angst` truth:** `angst/document.json` is authoritative, and `word/document.xml` is ignored on read. Divergent Word views trigger a warning (or exit 3 under `--strict`).
- **Table traps:** Column `widths` must stay within `[64, 4000]` pixels. Merging empty cells concatenates blank paragraphs into the anchor cell. Follow `merge` with `set-cell` to collapse the anchor to one paragraph. Keep `Body` horizontal padding at `0pt` when a document contains full-width tables because cells inherit `Body` side padding.
- **No synthesized italic sans:** Bundled `Source Sans 3` has weights `400` and `600` only. Restrict `font-style: italic` to `Source Serif 4` roles.
- **No direct PDF subcommand:** `angstrom` does not emit PDF bytes directly. Render exact `@media print` PDFs and page PNGs with `scripts/page-images.sh`.
