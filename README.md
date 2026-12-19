# Angstrom Text

> **Work in progress — Fireworks Ultra-fast Buildathon (Dec 14–20, 2026, Indie Track).**  
> Built from scratch during the build window with **Claude Code** and **Codex**, both connected to **Fireworks Nexus** (model option **Nexus Auto**, `auto`). Expect active iteration — see [Known limitations](#known-limitations) and [RULES.md](RULES.md).

**A report should look ready to read while it is still being written.**

Angstrom Text is a blazing fast, single-binary editor where typography and formatting rules cannot be broken. Write on your laptop or phone, switch between publication-grade templates in one click, and print or export beautiful looking PDF OR editable Word files with formatting options already ported over to `Styles` in MS Word.

<p align="center">
  <img src="media/desktop-hero.png" alt="Angstrom Text desktop editor showing a typeset starter note with the quiet style rail on the left and the Template switcher on the right" width="100%" />
</p>

---

## Core philosophies

Most document tools force a bad trade-off: word processors let ad-hoc formatting break heading numbers and strand captions at the bottom of a page, while traditional typesetters require a compile loop and desktop toolchain that never reach your phone.

1. **Separate words from rules.** Native `.angst` documents (v2 JSON; see [docs/format.md](docs/format.md)) store only words, semantic roles, tables, inline marks, and a self-contained copy of their template — never manual page breaks, typed section numbers, or cursor coordinates.
2. **The page is the specimen.** Controls stay quiet in the margin while the document carries the typographic richness. Screen pagination matches `@media print` PDF breaks from the first keystroke.
3. **One pure Rust core everywhere.** Editing, derived numbering, 64th-pixel sheet geometry, deterministic pagination, and `.angst`/DOCX export live in one pure Rust crate (`crates/engine`) with zero I/O or DOM calls — compiled to a **3.45 MiB** single native binary (`angstrom`) and a **~219 KiB** gzipped WASM module that reflows 1,000 paragraphs in **~0.75 ms**.
4. **Local-first, one writer at a time.** Run plain `angstrom` for instant browser-local editing, or `angstrom serve --workspace ./writing` on your laptop and scan the QR code to continue on your phone over the same Wi-Fi — with revision checks that never silently overwrite a draft.

---

## One-click templates

All twenty-five starter templates share a **15-role core contract** (`Title`, `Subtitle`, `Meta`, `Heading`, `Heading2`, `Heading3`, `Body`, `Point`, `Callout`, `Finding`, `Quote`, `Caption`, `TableCaption`, `FigureCaption`, `Note`). Switch templates at any time and your entire document restyles — fonts, scale, rhythm, numbering, and table rules — without touching a word. Roles and named pages are kept when you switch templates: a role missing from the target template renders with `Body` and returns to its own styling when you switch back.

<p align="center">
  <img src="media/template-swap.gif" alt="Switching the same document live across Proposal, Engineering Report, Essay, and Notes templates" width="100%" />
</p>

| Template | Character & built-in conventions |
| --- | --- |
| **Proposal** (`templates/proposal.template`) | Deep-teal accent, sans display title + tracked uppercase kicker, serif body (`11.5 pt`), numbered sections (`1.`, `1.1.`), deliverables (`D1`), and shaded booktabs tables. |
| **Engineering Report** (`templates/engineering-report.template`) | Dense, sober navy hierarchy, 3 numbered heading levels (`1.` / `1.1.` / `1.1.1.`), rust `Finding 1:` callouts, `R1.` recommendations, `[1]` IEEE references, and `Page 1 of 1` folios. |
| **Essay** (`templates/essay.template`) | Classic editorial serif (`12/18 pt`), justified book measure, first-line indents with no paragraph gap, unnumbered italic headings, old-style prose numerals, and `* * *` breaks. |
| **Notes** (`templates/notes.template`) | Compact all-sans structure (`Source Sans 3`), `Heading → Point` Enter flow, nested `–` details, `☐` actions, `→` decisions, and monospace `Code` blocks. |
| **APA Paper** (`templates/apa-paper.template`) | US Letter, 12 pt Source Serif 4 double-spaced with 0.5 in first-line indents, centred title page, five-level APA headings, hanging-indent references, and top-right folios. |
| **MLA Paper** (`templates/mla-paper.template`) | US Letter, 12 pt double-spaced with no extra paragraph spacing, left heading block roles, centred title, `Works Cited` heading, `Fig. 1.` captions, and hanging-indent references. |
| **IEEE Paper** (`templates/ieee-paper.template`) | Single-column IEEE-style approximation: US Letter, 10 pt justified serif, 24 pt title, 9 pt bold abstract and keywords, numbered sections, 8 pt captions and `[1]` references, `TABLE 1` above tables. |
| **Exam Paper** (`templates/exam-paper.template`) | A4, clear Source Sans 3, centred institution/paper header, numbered instructions, `Section 1` headings, derived `Question 1` and `(1)` parts, and padded answer space. |
| **Assignment** (`templates/assignment.template`) | A4 worksheet layout with student meta lines, unnumbered section headings, derived `Question 1` / `(1)` prompts, and generous answer space. |
| **Formal Letter** (`templates/formal-letter.template`) | A4 block business letter: letterhead, sender and recipient blocks, date, bold subject, salutation, body, closing and signature, enclosures, and no folio. |
| **DIN 5008 Letter** (`templates/din-5008-letter.template`) | A4 German business letter layout: compact sender block, recipient field, right-aligned date, bold subject, Arial-substitute Source Sans 3 body, signature and enclosure lines. |
| **Memo** (`templates/memo.template`) | A4 internal memorandum with tracked uppercase title, `TO/FROM/DATE/SUBJECT` meta lines, numbered points, `☐` actions, attachments, and signature block. |
| **Software Doc** (`templates/software-doc.template`) | A4 printable docs skeleton: unnumbered sentence-case headings, monospace `Code` and `Endpoint` roles, numbered `Step` procedures, `Callout`/`Warning` blocks, and parameter tables. |
| **Resume** (`templates/resume.template`) | A4 single-column ATS-friendly CV: name and contact block, tracked uppercase section headings, role/date meta lines, bullet points, and no folio. |
| **Meeting Minutes** (`templates/meeting-minutes.template`) | A4 minutes with title and meeting meta, numbered agenda items, `→` decisions, `☐` actions, signature lines, and action tables. |
| **Invoice** (`templates/invoice.template`) | A4 invoice with right-aligned title and meta, party blocks, line-item table with tabular numerals, right-aligned `Total` role, payment notes, and no folio. |
| **Press Release** (`templates/press-release.template`) | A4 release with headline, subheadline, tracked `FOR IMMEDIATE RELEASE` meta, dateline, body, quotes, `###` end mark, boilerplate, and media contact. |
| **SOP** (`templates/sop.template`) | A4 controlled-document layout: doc number/version meta, numbered sections (`1.`, `1.1.`), numbered `Step` procedures, `Warning` callouts, approval signature, and revision tables. |
| **Lab Report** (`templates/lab-report.template`) | A4 IMRaD report with centred title block, indented `Abstract`, section headings, numbered tables and figures, and `[1]` references. |
| **Thesis Chapter** (`templates/thesis-chapter.template`) | A4 double-spaced 12 pt serif with `Chapter 1` markers, `1.1.` / `1.1.1.` sections, 36 pt indents, block quotes, hanging references, and `Table 1:` / `Figure 1:` captions. |
| **Policy Brief** (`templates/policy-brief.template`) | A4 brief with serif deck, numbered sections, derived `Key message 1:` callouts, shaded tables, and `[1]` references. |
| **Grant Application** (`templates/grant-application.template`) | US Letter, 11 pt Source Sans 3, no folio, unnumbered aims/sections, hanging references, and `Table 1:` / `Figure 1:` captions for NIH/NSF-style submissions. |
| **Recipe Card** (`templates/recipe.template`) | A5 card with warm palette, yield/prep meta, uppercase section headings, bullet ingredients, and `1.` numbered method steps. |
| **Personal Planner** (`templates/planner.template`) | A5 daily planner with date/focus meta, green tracked headings, `☐` actions, `→` decisions, nested `–` details, and tracker tables. |
| **Newsletter** (`templates/newsletter.template`) | A4 newsletter with masthead, issue meta, `Lead` intro, story headings, callouts, contact footer, and shaded tables. |

Every template can be edited in place. Modified starter templates gain a **compare / reset** button in the template menu; resetting the library copy does not alter documents already using an earlier copy. The template library is shared across devices under `--workspace`, and browser-only otherwise.

---

## Live typesetting & Template Builder

Click **Typesetting** to edit the rules behind your document. Valid changes preview on the page as you type; press **Tab** for ghost completions (`fs13` → `font-size: 13pt;`, `center` → `text-align: center;`), **Enter** to tidy a rule onto one setting per line, and **Ctrl/Cmd+Enter** to apply.

<p align="center">
  <img src="media/live-typesetting.gif" alt="Editing a Heading rule live in the Typesetting panel and watching the page update as you type" width="100%" />
</p>

Open **Template builder** for a three-pane studio: the syntax-tinted rules editor on the left, an interactive **Playground** specimen (plus a built-in copyable **Guide**) in the center, and your template **Library** on the right.

<p align="center">
  <img src="media/desktop-template-builder.png" alt="Angstrom Text Template Builder with syntax-tinted rules, live Playground specimen, and template library" width="100%" />
</p>

### What a template can express

- **Paper & folios (`Page`, `Page <Name>`, `Page <N>`)** — Sizes (`A3`, `A4`, `A5`, `Letter`, `Legal`), `orientation` (`portrait` / `landscape`), and margin page numbers (`folio: "Page 1 of 1"; folio-position: bottom-center;`, or `folio: none;` on `Page 1` for a clean cover).
- **Single-level `Body` inheritance** — `Body` is the single required rule; every other role inherits from `Body` and only declares what differs.
- **20 typography & flow settings** — `font-family`, `font-size`, `font-weight` (`400`/`600`), `font-style`, `font-variant-numeric` (`lining-nums`, `oldstyle-nums`, `tabular-nums`, `proportional-nums`), `line-height`, `letter-spacing`, `word-spacing`, `color`, `text-align`, `text-indent` (positive for prose, negative for hanging bullets), `text-transform`, `text-decoration`, `padding-top/bottom/left/right`, `next` (role created by Enter), `marker`, and `keep`.
- **Derived auto-numbering (`marker`)** — Write the first value in quotes (`"1."`, `"1.1."`, `"Table 1:"`, `"•"`). Nested counters choose their parent by marker shape and restart automatically, regardless of rule order.
- **Smart page breaks (`keep`)** — `keep: next | previous | together | none` (combinable), with defaults for headings (`next together`), table captions (`next`), and figure captions (`previous`), plus a 2-line widow/orphan minimum on every paragraph.
- **Booktabs tables (`Table`)** — One `Table` rule controls horizontal rules (`rule-top`, `rule-header`, `rule-bottom`, `rule-rows`), `header-fill`, `header-color`, `header-font-weight`, `cell-padding-x/y`, `numeric-align` (`right` / `left`), `width` (`full` / `auto`), repeated frozen header rows (`freeze.rows`), and a `"(continued)"` label across page breaks.

---

## Landscape schedules & publication-grade tables

Press **Alt+P** on a table or passage to switch page orientation from that page onward. Landscape sheets keep their true size between portrait pages, with booktabs rules and right-aligned tabular figures.

<p align="center">
  <img src="media/desktop-landscape-table.png" alt="A true Landscape A4 page between portrait pages showing a booktabs table with right-aligned tabular numerals" width="100%" />
</p>

---

## Laptop & phone on the same Wi-Fi

Run `angstrom launch` on your laptop, then scan the editor’s phone QR code from the same Wi-Fi.

<p align="center">
  <img src="media/mobile-editor.png" alt="Angstrom Text mobile editor with readable wrapped prose and floating style bar" width="320" />
  &nbsp;&nbsp;&nbsp;
  <img src="media/mobile-drawer.png" alt="Angstrom Text mobile tool drawer with document actions, Templates, Typesetting, Page, Print, and Save as" width="320" />
</p>

On phones, text wraps at a readable size without changing printed page geometry. Swipe the floating paragraph-style row for more styles, tap its center chevron for document tools, templates, typesetting, and export, or swipe the row off either side to tuck it into a bookmark above the keyboard. In Rules, Enter or a swipe right accepts the ghost completion.

See [docs/storage.md](docs/storage.md) for where workspace files live, how conditional saves prevent silent overwrites, and how to move an earlier browser draft into a workspace.

---

## Quick start: try the full app from your terminal

macOS (arm64) binaries are built by the **Release** GitHub Actions workflow (run it from the Actions tab, or push a `v*` tag). Linux and Windows binaries are built locally with `./scripts/build-release.sh` (Windows cross-compiling needs `mingw-w64-gcc`, e.g. `sudo pacman -S mingw-w64-gcc`). Unzip the archive and run `angstrom launch` (on Windows, `angstrom.exe launch`).

Or with Rust and Cargo installed ([rustup](https://rustup.rs)), run:

```bash
cargo install --locked --git https://github.com/itama8/angstrom-text angstrom-cli
angstrom launch
```

`angstrom launch` opens the editor in your default browser. On a fresh workspace it opens a starter report with numbered headings and a landscape table. Try changing a heading in **Typesetting**, scan the phone icon’s QR code on the same Wi-Fi to continue editing, then **Save as… → Word document (.docx)**. Keep the terminal open while you use the editor. Use the shared workspace only on a trusted network; it has no password.

The guided workspace is the **Angstrom Text** folder in your home directory. Reinstalling the CLI does not replace it. If you already installed Angstrom, stop its server, repeat the same `cargo install` command with `--force`, then run `angstrom launch` again. If port 3000 is busy, stop the old server or choose a port with `angstrom launch --port 3001`.

The WASM module is already built into the repository; there is no separate web build. Bare `angstrom` still opens the browser-only editor.

Or from a clone, with a shared laptop + phone workspace:

```bash
git clone https://github.com/itama8/angstrom-text.git
cd angstrom-text
cargo run --release -p angstrom-cli -- serve --workspace ./writing
```

- **Keyboard shortcuts:** Hold **Alt** to peek at hints; **Alt+1–9** or **Alt+↑/↓** to style; **Alt+P** for page kind; **Ctrl/Cmd+B/I/U** for bold/italic/underline (on a selection or at a blank caret); **Ctrl/Cmd+Z**, **Shift+Z**, **Y** for undo/redo; **Ctrl/Cmd+P** to print.
- **Export:**
  - **Save `.angst`** (arrow icon in the left rail) is the default file. It is a Word package with the document's own JSON stored inside, so it opens in Word (File → Open) and reopens in Angstrom without losing anything. Plain JSON `.angst` files from earlier builds still open.
  - **Save as… → Word document (.docx)** (or `angstrom export-docx report.angst report.docx`) saves a copy wherever you choose, with named styles, tables, embedded SIL OFL fonts, and live page-number fields.
  - **Save as… → PDF** (or **Print**, `Ctrl/Cmd+P`) opens the print dialog with the screen's exact page breaks — choose “Save as PDF” to pick where the copy goes.
  - Double-click the document name in the left rail to rename it; Enter commits, Escape cancels.

---

## Repository layout

```text
angstrom-text/
├── crates/
│   ├── engine/   # Pure Rust document engine (no I/O, no DOM, no async) + DOCX exporter
│   ├── wasm/     # Thin wasm-bindgen JSON bridge over the engine
│   └── cli/      # Single native binary: headless CLI, `serve`, and shared `workspace`
├── web/          # Plain ES modules + CSS + prebuilt WASM (`web/pkg/`) + SIL OFL fonts (`web/fonts/`)
├── templates/    # 25 starter templates: report, essay, notes, academic, letters, memo, docs, resume, minutes, invoice, press, SOP, lab, thesis, brief, grant, recipe, planner, newsletter
├── docs/         # `.angst` format (format.md), typographic rationale (report-formatting.md), document standards wiki (document-conventions.md) & LAN storage model (storage.md)
├── scripts/      # DOCX pagination check (check-docx-pagination.sh) & storage smoke check (check-storage.cjs)
└── RULES.md      # Governing buildathon rules, guardrails, and compliance checklist
```

---

## Build, test & headless CLI

Prerequisites for full development: Rust via [rustup](https://rustup.rs) with the `wasm32-unknown-unknown` target, plus [wasm-pack](https://rustwasm.github.io/wasm-pack/) when rebuilding WASM. (If a system `cargo`/`rustc` shadows rustup's, prefix commands with `PATH="$HOME/.cargo/bin:$PATH"`.)

```bash
cargo test --workspace                    # engine, WASM bridge, CLI, workspace & template tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
wasm-pack build crates/wasm --target web --release --out-dir ../../web/pkg
cargo build --release                     # native binary: target/release/angstrom
./target/release/angstrom bench 1000      # edit + markers + reflow benchmark
./target/release/angstrom serve --workspace ./writing   # shared docs & templates, URL + QR
./target/release/angstrom --help          # headless CLI usage
```

Implemented CLI commands: `version`, `new`, `read`, `numbers`, `outline`, `table`, `edit`, `replace`, `style`, `style-block`, `page`, `insert-paragraph`, `insert-table`, `set-cell`, `grid`, `apply`, `template`, `export-docx`, `export-angst`, `bench`, `launch`, `serve`, plus per-command `--help` (`angstrom grid --help`, etc.; running `angstrom` with no command is equivalent to `serve`). `serve` accepts `[--port N] [--host H] [--workspace DIRECTORY | --file report.angst] [--no-open]`.

Built for both people and agents: stdout carries the result, stderr carries diagnostics (migration reports, warnings). Pass `--json` to any command to get one JSON object on stdout with a clean stderr: `{ok: true, ...data, warnings}` on success, `{ok: false, error: {code, message}, details?}` on failure. `read --json` returns `{ok, document, warnings}`; plain `read` prints the document JSON alone. Exit codes are `0` ok, `1` content error, `2` usage error, `3` refused by `--strict`. `angstrom version` includes a git build identifier.

- **Template switches are non-destructive.** Roles and named pages stay on the document; `angstrom template` lists every role or page the new template does not style (which render as `Body` / the default page until a template defines them again), and `--strict` refuses to write (exit 3) when any assignment would be left unstyled.
- **`--strict` never fails silently.** It is accepted by every command that reads an `.angst` file (and rejected where it has no effect) and refuses with exit 3, writing nothing, when the input's Word view disagrees with its embedded document, a template switch leaves roles or pages unstyled (including inside `apply`), or an edit (`edit` or `set-cell`) would drop inline marks.
- **`edit` and `set-cell` keep inline marks honest.** When the old text survives once in the new text (for example a prefix insertion such as `Flow` → `Peak Flow`) marks move with it; on a rewrite marks anchored in that paragraph are dropped with a warning naming the paragraph IDs instead of staying on unrelated words. `set-cell` replaces the whole cell — a one-line write removes extra paragraphs, reported in `changes.paragraphs_removed`/`removed_paragraph_ids` and as a warning — while `replace INPUT OUTPUT ID FROM TO TEXT` edits a UTF-16 range inside one paragraph and keeps all other paragraphs and marks (also available as the `replace` op in `apply`).
- **Dual-format `.angst` has one source of truth.** The embedded `angst/document.json` is authoritative; Angstrom never reads `word/document.xml`. Every command that consumes a package warns when the Word view disagrees with the embedded document, and `--strict` refuses to continue.
- **`outline`, `table`, `insert-paragraph`, and `apply`** cover inspection and editing without hand-writing JSON; `apply` runs a JSON array of operations atomically (on failure it reports the operation index and target and writes nothing), supports `"as"`/`"$alias"` references so sections can be built in reading order, and enforces the command-level `--strict` on every operation.

Render pages for visual review (needs Chromium and Poppler's `pdftoppm`; no Node or Playwright):

```bash
scripts/page-images.sh report.angst out/                 # browser print view -> out/page-1.png, page-2.png, ...
scripts/page-images.sh --pages 2-4 --dpi 150 report.angst out/
scripts/page-images.sh --docx report.angst out/          # Word export via LibreOffice instead (needs soffice)
```

Rendering happens in a private temporary directory and is published to `out/` only after the requested pages exist, so a failed or repeated render never erases the last good preview; stale `page-*.png` files from the previous run's `manifest.json` are replaced while unrelated files are left alone. `out/manifest.json` records the renderer and version, input SHA-256, DPI, total and rendered pages, and generated files. `RENDER_TIMEOUT` (default 90 s) bounds each renderer call and failure logs are kept in `out/render-failure.log`.

Example headless workflow (output files are never overwritten):

```bash
angstrom new doc.angst
angstrom edit doc.angst a.angst p1 "Water Supply Proposal"
angstrom insert-table a.angst b.angst p1 table.tsv
angstrom page b.angst c.angst t1 t1 Landscape
angstrom set-cell c.angst d.angst t1 2 2 "2.75"
angstrom numbers d.angst
angstrom export-docx d.angst report.docx
angstrom export-angst d.angst saved.angst
```

### Verification scripts

- **DOCX vs. Chromium print pagination:** Run `scripts/check-docx-pagination.sh` after `cargo build --release` (needs Python 3, Chromium, `curl`, Poppler's `pdftotext`, Node with `playwright-core` on `NODE_PATH`; skips if LibreOffice is absent). Set `ANGSTROM_DOCX_CLICK=1` to also compare the browser download byte-for-byte with CLI output.
- **Workspace & storage smoke check:** Run `node scripts/check-storage.cjs <local-url>` against a disposable LAN-bound `--workspace` server (needs `playwright-core` and Chromium).
- **Packaged native launch check:** Run `python3 scripts/check-native-launch.py ./target/release/angstrom` to launch the binary against a throwaway home directory, verify the guided `Angstrom Text` workspace and starter document are created, and restart it.

---

## Measured performance & size

All measurements below are real runs recorded on **Dec 17, 2026** at commit `2f5d348` (including a fresh-clone release build):

| Metric | Target | Measured |
| --- | --- | --- |
| Engine edit + marker recount + reflow (1,000 paragraphs) | < 1 ms | **0.736–0.777 ms avg / 0.705–0.725 ms min** (6 runs × 25 iterations, `angstrom bench 1000`, release) |
| Release native binary (with embedded web app, WASM, fonts, templates) | < 5 MiB | **3.45 MiB** (3,619,040 bytes, fresh-clone release build with workspace + phone UI) |
| WASM module, gzipped (incl. `.angst` + DOCX export) | < 200 KiB | **224,154 bytes (~218.9 KiB)** — **over budget** (`wasm-pack --release`, `wasm-opt` disabled, `gzip -9`, measured Dec 17, 2026) |
| Initial web payload (`app.js` + `styles.css` + WASM glue + `.wasm`, excl. fonts), gzipped | < 250 KiB | **290,624 bytes (~283.8 KiB)** — **over budget** (`gzip -9`, measured Dec 17, 2026) |
| Cold load vs. warm reload pagination | Identical | **Identical** on 5 test documents in headless Chromium, including a 400 ms font delay |
| Browser warm load to first keystroke | < 100 ms | **59–64 ms warm**; 117 ms cold (headless Chromium on localhost) |
| Print fidelity (`@media print`) | Screen == PDF | **5 rendered sheets → 5-page A4 PDF** in headless Chromium |
| DOCX vs. Chromium PDF pagination (LibreOffice 26.8.1.1 proxy) | Close match | **5/5 page counts match; 29/37 page boundaries match** (report 6/7, proposal 7/7, airy 4/7, trim 5/6, long 7/10) |

---

## Buildathon disclosures & model settings

- **Model settings:** Built with **Claude Code** and **Codex**, both connected to **Fireworks Nexus** (`nexus claude` and `nexus codex`; Provider `Fireworks`, model option **Nexus Auto**, `auto`). **No runtime LLM dependency** — the shipped engine and editor are 100% deterministic and offline-capable.
- **Prior work & originality:** Planning, specification, and a private JavaScript prototype (`omakase-v3`) began on **Dec 14, 2026** while Fireworks Nexus access was pending. That prototype established the v2 document model, template rule grammar, and pagination arithmetic. **All code in this repository** (Rust engine, WASM bridge, CLI/LAN workspace server, web editor, starter templates, DOCX exporter) was written from scratch starting **Dec 16, 2026**. No source code or private/client assets were copied.
- **Third-party dependencies & assets:**
  - `serde`, `serde_json`, `wasm-bindgen` — MIT / Apache-2.0.
  - **Source Serif 4** and **Source Sans 3** in `web/fonts/` — SIL Open Font License 1.1 (license texts ship alongside the font files).

---

## Known limitations

- **Single-writer LAN model:** Built for one person moving between devices on a trusted LAN — not real-time coauthoring, remote access, or offline merge. `angstrom serve` has no authentication; run one server process per shared workspace on a trusted network.
- **DOCX verification & caveats:** Verified against LibreOffice Writer 26.8.1.1 (Microsoft Word was not available; LibreOffice is a compatibility proxy, not a guarantee of Word behavior). Word may wrap lines differently, carry an entire paragraph with a caption where the editor carries only its last lines, and split tables at different rows. OpenType figure requests (tabular/proportional, lining/old-style) depend on the font and reader support. Tables use an equal-width grid or reader auto-fit rather than saved column widths; frozen header rows repeat in DOCX, while the continuation label is omitted. Numbered markers export as editable text (not Word auto-numbering). Numbered page rules after `Page 1` are omitted, a `Page 1` size/orientation change applies to the entire first Word section, and header/footer placement can differ slightly (layout notes appear in the editor and on CLI stderr). Use **Print → Save as PDF** when exact visual parity is required. The dual-format `.angst` package was opened directly in LibreOffice Writer (it opened as a Writer document and converted to PDF) and round-tripped through the editor and CLI; Microsoft Word itself was not available to test, and opening a `.angst` in Word relies on Word reading the package content rather than a registered extension association.
- **PDF export:** PDF comes from the browser's print pipeline (**Save as… → PDF** opens the print dialog; choose “Save as PDF” there). The engine does not write PDF bytes itself. Saving `.angst` and `.docx` uses the browser's file-save dialog where available (File System Access API) and falls back to an ordinary download on browsers without it.
- **Template library scope:** The template library is shared across devices when running with `--workspace`, and browser-only otherwise.
- **Selection & tables:** Text selection spans prose paragraphs and pages; tables select as a whole across blocks, and selection inside a table stays within one cell. A single table taller than one page overflows it.
- **Typography & pagination:** Paragraphs under four lines never split (2-line widow/orphan minimum). The last line before a split in a justified paragraph ends roughly one space short of the margin. Source Sans 3 ships Regular and Semibold only (no italic face, so templates restrict italics to Source Serif 4). Decimal-point alignment (`numeric-align: decimal`) and separately styled markers are not yet implemented.
- **Typing near marks:** Text typed right after an inline mark joins it and text typed right before does not; the browser may briefly show otherwise until the paragraph re-syncs after a typing pause.

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Bundled fonts are licensed separately under the SIL Open Font License 1.1 (see `web/fonts/*-OFL.txt`).
