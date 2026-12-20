# Angstrom Text

> **Work in progress — Fireworks Ultra-fast Buildathon submission (Dec 14–20, 2026, Indie Track).** Built with Claude Code and Codex on Fireworks Nexus. See [docs/buildathon.md](docs/buildathon.md) for disclosures.

**A report should look ready to read while it is still being written.**

Angstrom Text is a single-binary editor that keeps words separate from layout rules. You write in semantic roles — `Title`, `Heading`, `Body`, `Table` — and a template owns the fonts, spacing, numbering and page breaks. Switch templates and the whole document restyles without touching a word. Print or export to PDF, or save an editable `.docx` whose styles are already set up in Word.

<p align="center">
  <img src="media/desktop-hero.png" alt="Angstrom Text desktop editor showing a typeset starter note with the quiet style rail on the left and the Template switcher on the right" width="100%" />
</p>

---

## The problem

Word processors let ad-hoc formatting break heading numbers and strand captions at the bottom of a page. LaTeX and traditional typesetters fix that, but they need a compile loop and a desktop toolchain that never reaches your phone.

Angstrom Text takes the middle path. The document stores only words, roles, tables and inline marks — never manual page breaks or typed section numbers ([`.angst` format](docs/format.md)). The page you see on screen paginates exactly like the printed PDF from the first keystroke. And because the server is a single native binary, your laptop can hand the same draft to your phone over Wi-Fi with one QR scan.

---

## From laptop to phone in one scan

Install the CLI and run `angstrom launch`:

```bash
cargo install --locked --git https://github.com/itama8/angstrom-text angstrom-cli
angstrom launch
```

That opens the editor with a starter report. Change a heading in **Typesetting** and watch the page update; then open the phone icon and scan the QR code from a phone on the same Wi-Fi. The phone loads the same workspace — and saves are conditional, so neither device can silently overwrite the other ([storage model](docs/storage.md)).

The QR code lives in the editor's phone popup, and `angstrom serve` also prints it in the terminal with the LAN address:

<p align="center">
  <img src="media/qr-in-app.gif" alt="Opening the phone popup in the Angstrom Text editor and showing the QR code with the LAN link" width="85%" />
</p>

<p align="center">
  <img src="media/qr-terminal.png" alt="Terminal output of angstrom serve showing the local and LAN URLs and a scannable QR code" width="55%" />
</p>

On the phone:

<p align="center">
  <img src="media/mobile-editor.png" alt="Angstrom Text mobile editor with readable wrapped prose and floating style bar" width="320" />
  &nbsp;&nbsp;&nbsp;
  <img src="media/mobile-drawer.png" alt="Angstrom Text mobile tool drawer with document actions, Templates, Typesetting, Page, Print, and Save as" width="320" />
</p>

On phones, text wraps at a readable size without changing printed page geometry. Swipe the floating paragraph-style row for more styles, tap its center chevron for tools, or swipe it off either side to tuck it above the keyboard.

Prebuilt binaries: macOS (arm64) is built by the **Release** GitHub Actions workflow (run it from the Actions tab, or push a `v*` tag); Linux and Windows are built locally with `./scripts/build-release.sh` (Windows cross-compiling needs `mingw-w64-gcc`). On Windows run `angstrom.exe launch`. Bare `angstrom` opens the browser-only editor; `angstrom serve --workspace ./writing` is the shared-workspace form. If port 3000 is busy, use `--port 3001`. To upgrade, stop the server and rerun `cargo install ... --force`.

---

## One-click templates

All 25 starter templates share a 15-role core contract. Roles and named pages survive a template switch: a role the new template doesn't style falls back to `Body` and returns when you switch back. The full catalogue is in [docs/templates.md](docs/templates.md).

<p align="center">
  <img src="media/template-picker.gif" alt="Opening the Template menu in Angstrom Text, switching the same document across Default, Proposal, Notes, APA Paper and Formal Letter, and dragging templates to reorder them" width="100%" />
</p>

The menu keeps your top five templates and drag-reorders them; **Show 22 more** opens the full library. Every template can be edited in place, modified starters get a compare / reset button, and the library is shared across devices under `--workspace`.

---

## Live typesetting & Template Builder

Click **Typesetting** to edit the rules behind your document. Valid changes preview as you type; **Tab** accepts ghost completions (`fs13` → `font-size: 13pt;`), **Enter** tidies a rule, and **Ctrl/Cmd+Enter** applies it.

<p align="center">
  <img src="media/live-typesetting.gif" alt="Editing a Heading rule live in the Typesetting panel and watching the page update as you type" width="100%" />
</p>

**Template builder** adds a syntax-tinted rules editor, a live **Playground** specimen with a copyable **Guide**, and your template **Library**. A template controls paper and folios, 20 typography and flow settings, derived numbering (`marker`), smart page breaks (`keep: next | previous | together`), and booktabs tables with repeated headers and `(continued)` labels. **Alt+P** switches a table or passage to a true landscape sheet mid-document.

<p align="center">
  <img src="media/desktop-template-builder.png" alt="Angstrom Text Template Builder with syntax-tinted rules, live Playground specimen, and template library" width="100%" />
</p>

---

## Numbers

Measured **Dec 20, 2026** on the current checkout unless dated otherwise.

| Metric | Measured |
| --- | --- |
| Edit + marker recount + reflow, 1,000 paragraphs | **0.66 ms avg / 0.64 ms min** (`angstrom bench 1000`, release) |
| Release binary, including web app, WASM, fonts and templates | **3.82 MiB** (4,001,048 bytes) |
| WASM module, gzipped (includes `.angst` and DOCX export) | **230 KiB** (235,761 bytes) |
| First web payload (`app.js` + `styles.css` + WASM glue + `.wasm`, excl. fonts), gzipped | **303 KiB** (310,146 bytes) |
| Print fidelity (`@media print`) | **5 sheets → 5-page A4 PDF**, screen breaks identical (Dec 17) |
| DOCX vs. Chromium PDF pagination (LibreOffice proxy) | **5/5 page counts match; 29/37 boundaries** (Dec 17) |
| Browser warm load to first keystroke | **59–64 ms warm**, 117 ms cold (Dec 17, headless Chromium) |

WASM and initial-payload sizes remain over the original 200 KiB / 250 KiB budgets. Earlier full measurement tables are in [docs/buildathon.md](docs/buildathon.md).

---

## How it's built

One pure Rust engine powers every surface — the native CLI, the browser WASM build, pagination and DOCX export:

- **Document model & validation** — [crates/engine/src/document.rs](crates/engine/src/document.rs), schema in [docs/format.md](docs/format.md)
- **Template rule parser** — [crates/engine/src/template.rs](crates/engine/src/template.rs)
- **Flow & pagination (64th-pixel geometry)** — [crates/engine/src/flow.rs](crates/engine/src/flow.rs), [pages.rs](crates/engine/src/pages.rs)
- **Derived numbering** — [crates/engine/src/markers.rs](crates/engine/src/markers.rs)
- **Tables & booktabs** — [crates/engine/src/tables.rs](crates/engine/src/tables.rs)
- **DOCX exporter (named styles, embedded fonts, page fields)** — [crates/engine/src/docx/mod.rs](crates/engine/src/docx/mod.rs)
- **WASM bridge** — [crates/wasm/src/lib.rs](crates/wasm/src/lib.rs)
- **LAN server, access key & QR** — [crates/cli/src/serve.rs](crates/cli/src/serve.rs), [workspace.rs](crates/cli/src/workspace.rs)
- **Web editor** — [web/app.js](web/app.js), [web/styles.css](web/styles.css)
- **Starter templates** — [templates/](templates/)

The engine crate has no I/O, DOM or async calls. Each server run creates a private access key carried by the LAN link and QR code, checks Host/Origin headers, and serves from a bounded worker pool.

### Built for agents too

Every CLI command supports `--json` (one JSON object on stdout, clean stderr) and `--strict` (exit 3 instead of writing a document whose Word view diverges, a template switch leaves roles unstyled, or an edit drops inline marks). An agent skill covering the full workflow lives in [skills/angstrom/SKILL.md](skills/angstrom/SKILL.md), with [CLI-REFERENCE.md](skills/angstrom/CLI-REFERENCE.md) and [RECIPES.md](skills/angstrom/RECIPES.md).

```bash
angstrom --help                 # all commands
angstrom grid --help            # per-command usage and examples
angstrom outline report.angst   # inspect blocks, roles, pages, markers
angstrom apply in.angst out.angst ops.json   # atomic batch edits
scripts/page-images.sh report.angst out/     # render print pages to PNG for review
```

Output files are never overwritten. Exit codes: `0` ok, `1` content error, `2` usage error, `3` refused by `--strict`.

---

## Build & test

Rust via [rustup](https://rustup.rs) (with `wasm32-unknown-unknown`) and [wasm-pack](https://rustwasm.github.io/wasm-pack/) for WASM. Tests, lint, release build, verification scripts and prerequisites are in [docs/development.md](docs/development.md).

### Repository layout

```text
angstrom-text/
├── crates/engine/   # Pure Rust document engine + DOCX exporter
├── crates/wasm/     # Thin wasm-bindgen JSON bridge
├── crates/cli/      # Single binary: headless CLI, serve, workspace
├── web/             # ES modules, CSS, prebuilt WASM (web/pkg/), SIL OFL fonts
├── templates/       # 25 starter templates
├── skills/angstrom/ # Agent skill: workflow, CLI reference, recipes, template grammar
├── docs/            # format, templates, conventions, storage, development, buildathon
├── scripts/         # release build, page renderer, verification scripts
└── RULES.md         # Buildathon guardrails and compliance checklist
```

---

## Current scope

- **One writer at a time.** Built for one person moving between their own devices on the same network. Real-time coauthoring, internet access and offline merge are out of scope ([storage.md](docs/storage.md)).
- **DOCX output** is checked against LibreOffice Writer 26.8.1.1 as a stand-in for Word. Word may make its own small layout choices; any notes appear in the editor and on CLI stderr. **Print → Save as PDF** gives an exact visual match.
- **PDF** goes through the browser print pipeline. Saving `.angst` and `.docx` uses the system file dialog where supported and a download elsewhere.
- **Selection & tables** span paragraphs and pages; a table is best kept within one page. Decimal-point alignment and separately styled list markers are on the roadmap.

---

## Buildathon & license

Built during the **Fireworks Ultra-fast Buildathon (Dec 14–20, 2026, Indie Track)** with Claude Code and Codex on Fireworks Nexus (`auto`). No runtime LLM dependency. Full disclosures and dated measurements: [docs/buildathon.md](docs/buildathon.md).

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Bundled fonts are under the SIL Open Font License 1.1 (`web/fonts/*-OFL.txt`).
