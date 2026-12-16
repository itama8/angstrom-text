# Angstrom Text

A sub-millisecond, zero-install typesetting editor where typography rules
cannot be broken. Write on any device with a text input and print
publication-grade reports from line 1.

Angstrom Text separates **words** from **typesetting rules**: the template is
a strict, live-editable, composable rule language, and the entire document
engine is a pure Rust core compiled both to a tiny single native binary
(`angstrom`, including a LAN `serve` mode) and to a small WASM module that
runs identically in any browser on any device.

> **Status:** in active development for the Fireworks Ultra-fast Buildathon
> (Dec 14–20, 2026), **Indie Track**, built with **Claude Code** connected to
> **Fireworks Nexus** (model option **Nexus Auto**, model `auto`). The pure
> Rust engine core, starter templates, headless CLI, WASM bridge, web editor,
> and `angstrom serve` are implemented. See [Current status](#current-status)
> and [Known limitations](#known-limitations).

See [RULES.md](RULES.md) for the event rules and compliance checklist that
govern this repo.

## Layout

```text
angstrom-text/
├── crates/
│   ├── engine/   # Pure Rust document engine (no I/O, no DOM, no async)
│   ├── wasm/     # wasm-bindgen bridge over the engine
│   └── cli/      # Single native binary: headless commands + `angstrom serve`
├── web/          # Ultra-lightweight any-device browser editor (plain ES modules + WASM)
│   ├── pkg/      # Prebuilt WASM bridge (rebuild with wasm-pack)
│   └── fonts/    # Bundled SIL OFL fonts + license texts
├── templates/    # Starter .template files (proposal, engineering report, essay, notes)
├── docs/         # Design and research notes (report-formatting.md)
└── RULES.md      # Governing event rules, working agreements, compliance checklist
```

## Prior work & originality disclosure

Planning and specification work, plus a private JavaScript prototype
(**omakase-v3**), began on **Dec 14, 2026** while Fireworks Nexus access was
pending. That prototype established the `.omakase` v2 document model, the
template rule grammar, and the pagination arithmetic from which this project's
specification is derived.

**All code in this repository** — the Rust engine, the WASM bridge, the CLI
and LAN server, the web editor, and the starter templates — is being written
from scratch during the build window, starting **Dec 16, 2026**, as part of
the Fireworks Ultra-fast Buildathon. No source code was ported or copied from
the prototype; `omakase-v3` is a behavioral reference and specification only.

**Material AI assistance:** Claude Code (Anthropic) connected to Fireworks
Nexus via the Nexus CLI, using model option **Nexus Auto** (model `auto`).
Nexus Auto is used only at build time; the shipped project has no runtime LLM
dependency.

**Third-party assets and dependencies:**

- `serde`, `serde_json`, `wasm-bindgen` — MIT / Apache-2.0.
- Source Serif 4 and Source Sans 3 fonts in `web/fonts/` — SIL Open Font
  License 1.1; license texts are included alongside the font files.

The `.omakase` file extension and v2 JSON schema name are retained for
compatibility with existing `.omakase` v2 documents.

## Quick start

Needs only Rust ([rustup](https://rustup.rs)). The WASM module is prebuilt in
`web/pkg/`, so wasm-pack is not required to run the editor.

```bash
cargo install --git https://github.com/itama8/angstrom-text angstrom-cli
angstrom                          # starts the editor and opens it in your browser
```

Or from a clone: `cargo run --release -p angstrom-cli`.

The terminal shows the local URL and a QR code for the LAN URL. Scan it with
a phone on the same Wi-Fi to edit the same document from the phone's browser;
the phone icon at the top right of the editor shows the same QR. Use
`angstrom serve --file report.omakase` to keep the document in a file both
devices save to, `--port N` to pick a port (otherwise the first free port from
3000), and `--no-open` to skip opening the browser.

## Build & run

Prerequisites:

- Rust via [rustup](https://rustup.rs) (stable; tested with `1.100.1`,
  workspace minimum `1.85`) with the `wasm32-unknown-unknown` target.
- [wasm-pack](https://rustwasm.github.io/wasm-pack/) for building the WASM
  module.
- If a system `cargo` shadows rustup's, use `~/.cargo/bin/cargo`.

```bash
cargo test --workspace                    # engine, WASM JSON, CLI, and template tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
wasm-pack build crates/wasm --target web --release --out-dir ../../web/pkg
                                          # rebuild the editor’s WASM before embedding it
cargo build --release                     # native binary: target/release/angstrom
./target/release/angstrom bench 1000      # edit + markers + reflow benchmark
./target/release/angstrom serve --file report.omakase   # LAN editor: URL + QR
./target/release/angstrom --help          # headless CLI usage
```

CLI commands currently implemented: `version`, `new`, `read`, `numbers`,
`edit`, `style`, `style-block`, `page`, `insert-table`, `set-cell`, `grid`,
`template`, `export-docx`, `bench`, `serve`, plus `--help`; running `angstrom` with no
command is the same as `serve`. `serve` embeds `web/`, the prebuilt WASM
package, fonts, and starter templates into the single binary, binds
`0.0.0.0` on the first free port from 3000 (or exactly `--port N`), opens the
editor in the default browser (unless `--no-open`), prints a LAN URL + ASCII
QR code, serves the same QR to the editor's phone popover via
`GET /api/network`, and serves `GET/PUT /api/doc` against `--file` so desktop
and phone share one document.
Example headless flow:

```bash
angstrom new doc.omakase
angstrom edit doc.omakase a.omakase p1 "Water Supply Proposal"
angstrom insert-table a.omakase b.omakase p1 table.tsv
angstrom page b.omakase c.omakase t1 t1 Landscape
angstrom set-cell c.omakase d.omakase t1 2 2 "2.75"
angstrom numbers d.omakase
```

If a system `rustc` shadows rustup's, prefix the `wasm-pack` command with
`PATH="$HOME/.cargo/bin:$PATH"`. Prebuilt WASM files live in `web/pkg/` so a
fresh clone can run `cargo test` and `cargo build --release` without rebuilding
WASM first.

## Export

- **Download DOCX** in the editor (next to **Print**), or run
  `angstrom export-docx report.omakase report.docx`. The CLI does not
  overwrite an existing file. The export contains editable paragraphs,
  named styles, tables, embedded bundled fonts, and live page-number fields.
  It does not include comments, tracked changes, or other fields. Numbered
  paragraph markers are editable text, not Word auto-numbering.
- **Print** opens the browser’s print dialog. Choose **Save as PDF** when
  preserving the editor’s page breaks matters more than continued editing.
- On phones, the editor wraps text at a readable size without changing printed
  page geometry. Swipe the floating paragraph-style row for more styles, or tap
  its center chevron for page settings, templates, typesetting and export.
  Typesetting has separate Rules and Preview views; Template builder adds
  Sample, Guide and Library views.

Run `scripts/check-docx-pagination.sh` after the release build to compare the
fictional experiment corpus with Chromium print-to-PDF. The check needs
Python 3, Chromium (`CHROMIUM` overrides `/bin/chromium`), `curl`, Poppler’s
`pdftotext`, and Node with `playwright-core` on its module path (`NODE_PATH`).
It skips if LibreOffice is absent. Set `ANGSTROM_DOCX_CLICK=1` to click the
browser button as well and compare the download to the CLI output byte for
byte. The script prints a temporary directory with both PDFs and the DOCX.

On the five-document corpus, Chromium print and LibreOffice 26.8.1.1 matched
**29 of 37 page boundaries** (report 6/7, proposal 7/7, airy 4/7, trim 5/6,
long 7/10), up from 21/38. All five page counts match; the long report no
longer has an extra DOCX page. The check requires the same source word on the
same page and counts unidentified or extra page starts as misses. The older
prototype measured 37/38 against a browser that did not split paragraphs or
tables; its saved output also scores 21/38 against the current print PDFs.
The export uses native paragraph and row keep rules, not fixed content page
breaks. Named page-kind changes still use sections for geometry.

### Model settings

- Coding agent: Claude Code.
- Router/provider: Fireworks Nexus CLI (`nexus claude`), Provider `Fireworks`.
- Model option: Nexus Auto (`auto`).
- Runtime model settings: none — the engine and web editor are deterministic
  and offline-capable; there are no LLM calls in the product.

## Current status

| Area | Status |
| --- | --- |
| `crates/engine` `document` + `error` | Implemented: `.omakase` v2 schema, serde JSON, validation invariants, error types, pure edit operations (`style_block`, `set_page`, `apply_template`, `toggle_mark`) |
| `crates/engine` `editing` | Implemented: `replace_range` (edits spanning paragraphs and tables, mark mapping with sticky mark ends) and `split_paragraph` — the operations behind the single editing surface |
| `crates/engine` `template`, `pages`, `markers` | Implemented: strict template parser/compiler, page rules with size, orientation, `folio` pattern (`"Page 1 of 1"`; `none` suppresses it on a cover `Page 1` or any named page) and `folio-position`, 20-property registry (`keep: next | previous | together | none`, separate from `next`; unset, headings keep `next together`, table captions `next`, figure captions `previous`; `font-variant-numeric` for lining/old-style and tabular/proportional figures), a `Table` rule (booktabs rules, header weight/fill, cell padding, numeric alignment, width, continuation label, cell typography; G2), single-level `Body` inheritance, page rules and 64th-px sheet geometry, derived auto-numbering markers whose counter parent is chosen by marker shape (same prefix, then bare section number, then matching separator), never by template order (G5) |
| `crates/engine` `flow` | Implemented: deterministic pagination arithmetic (`reflow`, `resume`, `shift`, `at_top`) over host-supplied measurements, with keep-with-next, keep-with-previous, keep-together and a fixed 2-line widow/orphan minimum (G1; mirror Word's `keepNext` / `keepLines` / `widowControl`) |
| `crates/engine` `tables`, `clipboard` | Implemented: rectangular table grid ops (insert/delete/move rows/cols, merge/split, clear, widths/freeze, set cell), zero-DOM HTML/TSV clipboard reader and writer with limits |
| `crates/engine` `draft`, `assist` | Implemented: a tolerant reader for half-typed templates; `press` decides every key in the template editor (Enter re-prints the rule one setting per line and opens the next line, an empty line's Enter leaves the rule, a loose name's Enter opens it, brackets/quotes pair and step over, `}` tidies, Backspace removes empty pairs/lines); `complete` offers only at the end of a line — settings the rule lacks (prefix, initials `fs`, part `bottom`, letters `pdl`), values other rules use most, units, attached values (`fs13`, `c#333`), words that bring their setting (`center`), and new rules copied from the rule their name points to; `check` places each problem on its text; `tidy` prints the canonical template for Apply |
| `crates/wasm` | Implemented: JSON bridge over engine operations (`validate_document`, `parse_template`, `numbers`, edits, clipboard/table grid, `sheet_metrics`, `reflow_pages`, `check_draft`, `rules_press`, `rules_complete`, `rules_check`, `rules_tidy`, `rules_next_value`, `replace_range`, `split_paragraph`) |
| DOCX export | Editable OOXML from one pure exporter, called by CLI and browser; the browser fetches font bytes on demand. |
| `crates/cli` | Implemented: headless commands plus `serve` (embedded web/WASM/fonts/templates, LAN URL + ASCII QR, `GET/PUT /api/doc`) |
| `web/` editor | Implemented: one contenteditable surface across all paginated sheets (native mouse/keyboard/touch selection across paragraphs and pages) shown at one shared scale with aligned left margins, so landscape sheets keep their true size and scroll sideways only when needed, brackets and quotes that close themselves in prose, drag-to-reorder styles (rewrites the template's rule order), live re-pagination while typing, paragraphs that split between lines across pages and stay editable as one paragraph (typing, selection and deletion across the break), the first pagination waiting for the bundled faces so a cold open breaks pages exactly as a warm reload (and re-measuring if a face arrives later), Enter role transitions, rendered bold/italic/underline, floating selection toolbar with Ctrl/Cmd+B/I/U (also at a blank caret: the next typed text takes the chosen formatting), page kinds that change from the current page onward, page numbers in the margin from the `Page` rule's `folio` (hidden on screen from selection and from print only where suppressed), a ghost dot on a paragraph's previous style that travels to the new one when you move on, Alt peek for shortcut hints and Alt+↑/↓ to step styles, undo/redo via Ctrl/Cmd+Z, Shift+Z, Y, table cell editing styled by the template's `Table` rule (booktabs rules, header fill and weight, padding, right-aligned tabular figures, tables that split between rows with repeated header rows and a "(continued)" label), clipboard table and multi-line paste, a right-hand template menu that names the active template when the report's template matches one, a typesetting editor (tinted rule parts, ghost completion at the caret, problems beside their line, Tab/Enter/Ctrl+Enter) with a template builder (an editable portrait playground page showing every style in its own look with its numbering, a guide page explaining Page, Body and every setting with copyable examples, live as rules change, and a library of starter and saved templates whose rules copy in with one click, shown as they appear in a report and dropping a `next` the template cannot resolve), continuous ArrowUp/ArrowDown across page boundaries, print CSS, a readable phone editing view with a thumb-height tool drawer, localStorage + `/api/doc` save |
| `templates/` starter templates | Implemented: proposal, engineering-report, essay, notes (shared 15-role core contract; rationale in [docs/report-formatting.md](docs/report-formatting.md)) |
| `angstrom bench` | Implemented |

## Performance & size budgets

| Metric | Target | Measured |
| --- | --- | --- |
| Engine edit + marker recount + reflow (1,000 paragraphs) | < 1 ms | **0.614–0.655 ms avg / 0.583 ms min** over 5 runs after all four gaps (release, `angstrom bench 1000`, 25 iterations each, Dec 17 2026; 0.630 ms avg on the pre-G1 commit on the same machine) |
| WASM module, gzipped | < 200 KiB | **222,225 bytes (~217.0 KiB)** with DOCX export (`wasm-pack --release`, `wasm-opt` disabled, `gzip -9`, Dec 17 2026) |
| Initial web payload (JS + CSS + WASM, excl. fonts), gzipped | < 250 KiB | **269,896 bytes (~263.6 KiB)** at the DOCX milestone (sum of `gzip -9` WASM + JS glue + app JS + CSS) |
| Release native binary (with embedded web app) | < 5 MiB | **3.31 MiB** at the DOCX milestone (includes web app, fonts, WASM, templates) |
| Cold load vs warm reload pagination | Identical page breaks | **Identical** on 5 test documents (report, essay, table, table-essay, folio) in headless Chromium, including a cold load with font responses delayed 400 ms; first pagination waits for all 6 bundled faces |
| Browser warm load to first keystroke | < 100 ms | **59–64 ms warm reloads**; 117 ms cold headless Chromium on localhost |
| Print fidelity | Screen breaks == `@media print` PDF breaks | Verified on the sample document: 5 rendered sheets produced a 5-page A4 PDF in headless Chromium |

## Known limitations

- Microsoft Word was not available for verification. LibreOffice Writer is
  the compatibility proxy, not a guarantee of Word rendering or editing
  behavior. Word may wrap lines differently and can carry an entire paragraph
  with a caption where the editor carries only its last lines. Tables can
  also split at different rows. Use Print / PDF to preserve the editor’s
  layout.
- DOCX requests tabular/proportional and lining/old-style figures via Word's
  OpenType properties. The result depends on the font and the reader's
  support. Tables use an equal-width grid or reader auto-fit rather than
  saved column widths; frozen header rows repeat but the continuation label
  is omitted.
- Page numbers and totals stay live. First-page folio changes and named
  section folios are supported; numbered page rules after Page 1 are omitted.
  A Page 1 size/orientation change applies to the entire first Word section.
  Header/footer placement can differ slightly from the browser. Export offers
  layout notes in the editor and warnings on CLI stderr.

- Selection runs across prose paragraphs and pages; a table is selected as a
  whole (deleting a range that spans it removes it), and selection inside a
  table stays within one cell.
- Templates saved from the template builder live in this browser's local
  storage; they are not yet stored on the `serve` host.
- Text typed right after a mark joins it and text typed right before does not;
  the browser may briefly show otherwise until the paragraph re-syncs after a
  typing pause.
- The web shell splits paragraphs between lines: its measurement adapter
  reports each line's starting text offset, and a split paragraph is drawn as
  one piece per sheet. A paragraph under four lines never splits (two lines
  must stay on each side).
- The last line before a split in a justified paragraph ends about one space
  short of the margin, because its trailing space still hangs.
- Tables split between rows, repeat their header rows (`freeze.rows`, default
  one) and a "(continued)" label from the `Table` rule on each continuation
  page; a table taller than one page overflows it. Decimal-point alignment
  (`numeric-align: decimal`) and a styled marker separate from its text
  (G10 label weight) are not implemented.
- Source Sans 3 ships Regular and Semibold only (no italic face); templates
  restrict italics to Source Serif 4.
- `serve` has no authentication; use it on a trusted LAN and keep sensitive
  documents private.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at
your option. Bundled fonts are licensed separately under the SIL Open Font
License (see `web/fonts/*-OFL.txt`).
