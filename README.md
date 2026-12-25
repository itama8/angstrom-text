# Angstrom Text

> Submitted to the Fireworks Ultra-fast Buildathon (Dec 14–20, 2026, Indie Track). Built with Claude Code and Codex on Fireworks Nexus, with no runtime LLM dependency. Details in [docs/buildathon.md](docs/buildathon.md).

**Try the hosted demo:** <https://itama8.github.io/angstrom-text/> — the *Dune* essay *The Stranger in the Tent* open in the live editor, with all 25 templates one click away. No install; edits save in your browser.

**A report should look ready to read while it is still being written.**

Angstrom Text is a single-binary document editor where words and layout rules stay separate. You write in roles (`Title`, `Heading`, `Body`, `Table`), and a template controls the fonts, spacing, numbering, and page breaks.

Word processors let ad-hoc formatting break section numbers and strand captions at the bottom of a page. LaTeX avoids that, but needs a compile loop and never reaches your phone. Angstrom paginates live in the browser to match `@media print` PDF breaks from the first keystroke, exports editable `.docx` files with named Word styles, and hands the same draft to your phone over Wi-Fi with one QR scan.

<p align="center">
  <img src="media/desktop-hero.png" alt="Angstrom Text desktop editor showing a typeset starter note with the quiet style rail on the left and the Template switcher on the right" width="100%" />
</p>

---

## Try it: laptop to phone in one scan

Install the CLI and launch a guided workspace:

```bash
cargo install --locked --git https://github.com/itama8/angstrom-text angstrom-cli
angstrom launch
```

`angstrom launch` opens a starter report in your browser. Edit a heading in **Typesetting** to see the sheet reflow live, then click the phone icon and scan the QR code from a phone on the same Wi-Fi. Both devices edit the same workspace with conditional saves, so neither can silently overwrite the other ([storage model](docs/storage.md)).

The QR code appears both in the editor's phone popup and in the terminal when running `angstrom serve`:

<p align="center">
  <img src="media/qr-in-app.gif" alt="Opening the phone popup in the Angstrom Text editor and showing the QR code with the LAN link" width="48%" />
  &nbsp;&nbsp;
  <img src="media/qr-terminal.png" alt="Terminal output of angstrom serve showing the local and LAN URLs and a scannable QR code" width="48%" />
</p>

On mobile, prose wraps to a comfortable reading width without changing the printed page geometry. Swipe the floating style bar for more roles, tap its center chevron for tools, or swipe it off to the side above the keyboard:

<p align="center">
  <img src="media/mobile-editor.png" alt="Angstrom Text mobile editor with readable wrapped prose and floating style bar" width="320" />
  &nbsp;&nbsp;&nbsp;
  <img src="media/mobile-drawer.png" alt="Angstrom Text mobile tool drawer with document actions, Templates, Typesetting, Page, Print, and Save as" width="320" />
</p>

For prebuilt binaries, Windows builds, custom ports (`--port`), and `--workspace` / `--file` server flags, see [docs/development.md](docs/development.md).

---

## Templates

Angstrom ships 25 starter templates (reports, proposals, essays, APA/MLA/IEEE papers, letters, invoices, notes, and more) sharing a 15-role core contract. Switching templates restyles the whole document without touching your words. Roles or named pages not defined by the new template render with `Body` and keep their original names, so switching back restores them. Full list in [docs/templates.md](docs/templates.md).

<p align="center">
  <img src="media/template-picker.gif" alt="Opening the Template menu in Angstrom Text, switching the same document across templates, and dragging templates to reorder them" width="100%" />
</p>

The menu pins your top five templates with drag reordering and expands to show the rest of the library. Any template can be edited in place, modified starters get a compare/reset toggle, and the library syncs across devices under `--workspace`.

---

## Live typesetting & Template Builder

Open **Typesetting** to edit the rules behind your document. Valid changes preview as you type. Press **Tab** to accept ghost completions (`fs13` → `font-size: 13pt;`), **Enter** to tidy a rule, and **Ctrl/Cmd+Enter** to apply.

<p align="center">
  <img src="media/live-typesetting.gif" alt="Editing a Heading rule live in the Typesetting panel and watching the page update as you type" width="100%" />
</p>

**Template builder** pairs a syntax-tinted rules editor with a live **Playground** specimen, a copyable **Guide**, and your **Library**. Rules cover paper size and folios, 20 typography and flow properties, derived numbering (`marker`), page-break rules (`keep: next | previous | together`), and booktabs tables with repeated headers and `(continued)` labels. Press **Alt+P** on a table or passage to put it on a true landscape sheet mid-document.

<p align="center">
  <img src="media/desktop-template-builder.png" alt="Angstrom Text Template Builder with syntax-tinted rules, live Playground specimen, and template library" width="100%" />
</p>

---

## Benchmarks & footprint

Measured **Dec 20, 2026** on `main` unless noted otherwise (earlier buildathon tables in [docs/buildathon.md](docs/buildathon.md)).

| Metric | Measured |
| --- | --- |
| Edit + marker recount + reflow (1,000 paragraphs) | **0.66 ms avg / 0.64 ms min** (`angstrom bench 1000`, release) |
| Single release binary (CLI, web app, WASM, fonts, 25 templates) | **3.89 MiB** (4,073,800 bytes, Dec 26) |
| WASM module, gzipped (includes `.angst` and DOCX export) | **240 KiB** (245,778 bytes, Dec 26) |
| First web payload (`app.js`, `styles.css`, WASM glue + `.wasm`, excl. fonts) | **316 KiB** gzipped (323,502 bytes, Dec 26) |
| Print fidelity (`@media print`, Dec 17) | **5 sheets → 5-page A4 PDF**, identical screen breaks |
| DOCX vs. Chromium PDF pagination (LibreOffice proxy, Dec 17) | **5/5 page counts match, 29/37 page boundaries** |
| Warm browser load to first keystroke (Dec 17, headless Chromium) | **59–64 ms warm**, 117 ms cold |

---

## Architecture

One pure Rust crate ([crates/engine](crates/engine/src)) with zero I/O, DOM, or async calls drives every surface: the native CLI, the WASM browser editor, pagination, and DOCX export.

| Area | Source |
| --- | --- |
| Document model & validation (`.angst` v2) | [document.rs](crates/engine/src/document.rs) · [docs/format.md](docs/format.md) |
| Template grammar & `Body` inheritance | [template.rs](crates/engine/src/template.rs) |
| 64th-pixel sheet geometry & pagination | [flow.rs](crates/engine/src/flow.rs) · [pages.rs](crates/engine/src/pages.rs) |
| Derived numbering & booktabs tables | [markers.rs](crates/engine/src/markers.rs) · [tables.rs](crates/engine/src/tables.rs) |
| Word `.docx` & dual-format `.angst` export | [docx/mod.rs](crates/engine/src/docx/mod.rs) |
| WASM bridge & browser editor | [crates/wasm/src/lib.rs](crates/wasm/src/lib.rs) · [web/app.js](web/app.js) |
| Pictures: sizing & storage | [figure.rs](crates/engine/src/figure.rs) |
| LAN workspace server, access key & QR | [serve.rs](crates/cli/src/serve.rs) · [workspace.rs](crates/cli/src/workspace.rs) |
| Starter templates & agent skill | [templates/](templates/) · [skills/angstrom/](skills/angstrom/) |

Each `angstrom serve` run generates a per-run access key carried by the LAN link and QR code, validates `Host`/`Origin` headers, and serves from a bounded worker pool.

### Scriptable CLI & agent skill

Every CLI command supports `--json` (one JSON envelope on stdout, clean stderr) and `--strict` (exit `3` without writing if a Word view diverges, a template switch leaves roles unstyled, or an edit drops inline marks). Output files are never overwritten.

```bash
angstrom outline report.angst                # inspect block IDs, roles, pages, markers
angstrom apply --strict in.angst out.angst ops.json  # atomic batch edits
angstrom export-docx report.angst report.docx        # editable Word export
scripts/page-images.sh report.angst out/     # render @media print pages to PNG + PDF
```

An agent skill package with full CLI reference, template grammar, and tested batch recipes lives in [skills/angstrom/SKILL.md](skills/angstrom/SKILL.md).

---

## Limitations

- **Single-writer LAN model.** Built for one person moving between their own devices on a trusted Wi-Fi network. Real-time coauthoring, public internet hosting, and offline merge are out of scope ([docs/storage.md](docs/storage.md)).
- **DOCX verification.** Export is tested against LibreOffice Writer 26.8.1.1 as a stand-in for Word. Word may wrap lines slightly differently, and any fidelity notes appear in the editor and on CLI stderr. Use **Print → Save as PDF** when exact visual parity matters.
- **PDF export.** PDFs come from the browser's print pipeline (or `scripts/page-images.sh` headlessly). The engine does not emit raw PDF bytes directly.
- **Pictures.** PNG, JPEG and SVG pictures sit on their own line at the left margin; text does not wrap around them. Each is stored inside the document (up to 5 MB; the editor shrinks larger photos). Word shows a PNG copy of an SVG where it cannot draw SVG.
- **Tables & markers.** Tables split across pages between rows (repeating frozen headers), so only a single row taller than one page overflows it. Selection inside a table stays within one cell. Decimal-point alignment and separately styled list markers are not implemented yet.

---

## Development & license

Building from source, running tests/clippy, rebuilding WASM, and packaging releases are documented in [docs/development.md](docs/development.md).

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Bundled fonts (`Source Serif 4`, `Source Sans 3`) are licensed under SIL OFL 1.1 (`web/fonts/*-OFL.txt`).
