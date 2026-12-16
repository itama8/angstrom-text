# Angstrom Text

A sub-millisecond, zero-install typesetting editor where typography rules
cannot be broken. Write on any device with a text input and print
publication-grade reports from line 1.

Angstrom Text separates **words** from **typesetting rules**: the template is
a strict, live-editable, composable rule language, and the entire document
engine is a pure Rust core compiled both to a tiny single native binary
(`angstrom`, including a LAN `serve` mode) and to a ~150 KiB WASM module that
runs identically in any browser on any device.

## Layout

```text
angstrom-text/
├── crates/
│   ├── engine/   # Pure Rust document engine (no I/O, no DOM, no async)
│   ├── wasm/     # wasm-bindgen bridge over the engine
│   └── cli/      # Single native binary: headless commands + `angstrom serve`
├── web/          # Ultra-lightweight any-device browser editor
└── templates/    # Starter .template files (proposal, engineering report, essay, notes)
```

## Prior work & originality disclosure

An earlier JavaScript prototype, **omakase-v3** (private), served as the
design inspiration and reference specification for Angstrom Text: it
established the `.omakase` v2 document model, the template rule grammar, and
the pagination arithmetic that this project's specification is derived from.

**Every line of code in this repository** — the Rust engine, the WASM bridge,
the CLI and LAN server, the web editor, and the starter templates — was
written from scratch between **Dec 14 and Dec 20, 2026**, as part of the
Fireworks Ultra-fast Buildathon, using a Fireworks Nexus-connected coding
agent (Nexus Auto). No source code was ported or copied from the prototype.

## Build & run

Requires Rust via [rustup](https://rustup.rs) (stable, with the
`wasm32-unknown-unknown` target) and [wasm-pack](https://rustwasm.github.io/wasm-pack/).

```bash
cargo test --workspace          # engine tests
cargo build --release           # native binary: target/release/angstrom
wasm-pack build --release crates/wasm   # WASM module for the web editor
angstrom serve                  # zero-install editor on your LAN (prints URL + QR)
```

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at
your option.
