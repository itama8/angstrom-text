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
> Rust engine core and starter templates are implemented; the CLI, WASM
> bridge, and web editor are next. See [Current status](#current-status).
> Performance and size figures below are targets until measured.

See [RULES.md](RULES.md) for the event rules and compliance checklist that
govern this repo.

## Layout

```text
angstrom-text/
├── crates/
│   ├── engine/   # Pure Rust document engine (no I/O, no DOM, no async)
│   ├── wasm/     # wasm-bindgen bridge over the engine
│   └── cli/      # Single native binary: headless commands + `angstrom serve`
├── web/          # Ultra-lightweight any-device browser editor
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

## Build & run

Prerequisites:

- Rust via [rustup](https://rustup.rs) (stable; tested with `1.100.1`,
  workspace minimum `1.85`) with the `wasm32-unknown-unknown` target.
- [wasm-pack](https://rustwasm.github.io/wasm-pack/) for building the WASM
  module.
- If a system `cargo` shadows rustup's, use `~/.cargo/bin/cargo`.

```bash
cargo test --workspace                    # engine tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo build --release                     # native binary: target/release/angstrom
wasm-pack build --release crates/wasm     # WASM module for the web editor (planned)
angstrom serve                            # LAN editor, URL + QR (planned)
```

CLI commands currently implemented: `angstrom version`, `angstrom --help`.
All other subcommands (`new`, `read`, `numbers`, `edit`, `style`,
`style-block`, `page`, `insert-table`, `set-cell`, `template`, `bench`,
`serve`) are planned.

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
| `crates/engine` `template`, `pages`, `markers` | Implemented: strict template parser/compiler, 18-property registry, single-level `Body` inheritance, page rules and 64th-px sheet geometry, derived auto-numbering markers |
| `crates/engine` `flow` | Implemented: deterministic pagination arithmetic (`reflow`, `resume`, `shift`, `at_top`) over host-supplied measurements |
| `crates/engine` `tables`, `clipboard` | Implemented: rectangular table grid ops (insert/delete/move rows/cols, merge/split, clear, widths/freeze, set cell), zero-DOM HTML/TSV clipboard reader and writer with limits |
| `crates/engine` `draft`, `assist` | Planned |
| `crates/wasm` | Scaffold (`document_version`) |
| `crates/cli` | Scaffold (`version`, `--help`) |
| `web/` editor | Planned; fonts and OFL licenses present |
| `templates/` starter templates | Implemented: proposal, engineering-report, essay, notes (shared 15-role core contract; rationale in [docs/report-formatting.md](docs/report-formatting.md)) |
| `angstrom bench` | Planned |

## Performance & size budgets

| Metric | Target | Measured |
| --- | --- | --- |
| Engine edit + marker recount + reflow (1,000 paragraphs) | < 1 ms | Not yet measured |
| WASM module, gzipped | < 200 KiB | Not yet measured |
| Initial web payload (JS + CSS + WASM, excl. fonts), gzipped | < 250 KiB | Not yet measured |
| Release native binary (with embedded web app) | < 5 MiB | Not yet measured |
| Browser warm load to first keystroke | < 100 ms | Not yet measured |
| Print fidelity | Screen breaks == `@media print` PDF breaks | Not yet measured |

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at
your option. Bundled fonts are licensed separately under the SIL Open Font
License (see `web/fonts/*-OFL.txt`).
