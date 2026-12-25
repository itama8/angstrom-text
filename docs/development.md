# Development & Verification

## Prerequisites

- Rust via [rustup](https://rustup.rs) with the `wasm32-unknown-unknown` target.
- [wasm-pack](https://rustwasm.github.io/wasm-pack/) when rebuilding WASM.
- If a system `cargo`/`rustc` shadows rustup's, prefix commands with `PATH="$HOME/.cargo/bin:$PATH"`.

## Install & run

```bash
cargo install --locked --git https://github.com/itama8/angstrom-text angstrom-cli
angstrom launch
```

- **Guided workspace:** `angstrom launch` creates/opens the **Angstrom Text** folder in your home directory with a starter report. Reinstalling the CLI does not replace it. To upgrade, stop the running server, repeat `cargo install` with `--force`, and run `angstrom launch` again.
- **Bare `angstrom`:** opens the browser-only editor (no files on disk, drafts in `localStorage`).
- **Shared workspace:** `angstrom serve --workspace ./writing` shares documents and the template library across devices on the same Wi-Fi and prints the LAN URL + QR code.
- **Single file:** `angstrom serve --file report.angst` serves one existing document instead.
- **Ports & host:** `serve` accepts `[--port N] [--host H] [--no-open]`. The default port is 3000; if it is busy, pass `--port 3001`.
- **Windows:** run `angstrom.exe launch` (or `angstrom.exe serve ...`).
- **Prebuilt binaries:** macOS (arm64) archives come from the **Release** GitHub Actions workflow; Linux and Windows archives are built locally with `./scripts/build-release.sh` (see [Releases](#releases)).

## Build & test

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

The WASM module is already built into `web/pkg/`; there is no separate web build step unless you change the Rust engine.

## Headless CLI

Implemented commands: `version`, `new`, `read`, `numbers`, `outline`, `table`, `edit`, `replace`, `style`, `style-block`, `page`, `insert-paragraph`, `insert-figure`, `insert-table`, `set-cell`, `grid`, `apply`, `template`, `export-docx`, `export-angst`, `bench`, `launch`, `serve`, plus per-command `--help`. Running `angstrom` with no command is equivalent to `serve`. `serve` accepts `[--port N] [--host H] [--workspace DIRECTORY | --file report.angst] [--no-open]`.

- **Machine output:** stdout carries the result, stderr carries diagnostics (migration reports, warnings). `--json` returns one JSON object on stdout with clean stderr: `{ok: true, ...data, warnings}` on success, `{ok: false, error: {code, message}, details?}` on failure. `read --json` returns `{ok, document, warnings}`; plain `read` prints the document JSON alone.
- **Exit codes:** `0` ok, `1` content error, `2` usage error, `3` refused by `--strict`.
- **`--strict`:** accepted by every command that reads an `.angst` file (and rejected where it has no effect). Refuses with exit 3, writing nothing, when the input's Word view disagrees with its embedded document, a template switch leaves roles or pages unstyled (including inside `apply`), or an edit (`edit` or `set-cell`) would drop inline marks.
- **Inline marks:** `edit` and `set-cell` move marks when the old text survives once in the new text; on a rewrite, marks anchored in that paragraph are dropped with a warning naming the paragraph IDs. `set-cell` replaces the whole cell and reports removed paragraphs in `changes.paragraphs_removed`/`removed_paragraph_ids`. `replace INPUT OUTPUT ID FROM TO TEXT` edits a UTF-16 range inside one paragraph and keeps all other paragraphs and marks (also the `replace` op in `apply`).
- **Dual-format `.angst`:** the embedded `angst/document.json` is authoritative; Angstrom never reads `word/document.xml`. Commands warn when the Word view disagrees; `--strict` refuses.
- **`apply`:** runs a JSON array of operations atomically (on failure reports the operation index and target and writes nothing), supports `"as"`/`"$alias"` references so sections can be built in reading order, and enforces `--strict` on every operation.

Example workflow (output files are never overwritten):

```bash
angstrom new doc.angst
angstrom edit doc.angst a.angst p1 "Water Supply Proposal"
angstrom insert-table a.angst b.angst p1 table.tsv
angstrom insert-figure a.angst b.angst p1 plan.svg --png plan.png --width 80 --alt "Site plan"
angstrom page b.angst c.angst t1 t1 Landscape
angstrom set-cell c.angst d.angst t1 2 2 "2.75"
angstrom numbers d.angst
angstrom export-docx d.angst report.docx
angstrom export-angst d.angst saved.angst
```

## Rendering pages for visual review

Needs Chromium and Poppler's `pdftoppm`; no Node or Playwright:

```bash
scripts/page-images.sh report.angst out/                 # print view -> out/page-1.png, page-2.png, ...
scripts/page-images.sh --pages 2-4 --dpi 150 report.angst out/
scripts/page-images.sh --docx report.angst out/          # Word export via LibreOffice (needs soffice)
```

Rendering runs in a private temporary directory and publishes to `out/` only after the requested pages exist. `out/manifest.json` records renderer and version, input SHA-256, DPI, total and rendered pages, and generated files. `RENDER_TIMEOUT` (default 90 s) bounds each renderer call; failure logs are kept in `out/render-failure.log`.

## Verification scripts

- **DOCX vs. Chromium print pagination:** `scripts/check-docx-pagination.sh` after `cargo build --release` (needs Python 3, Chromium, `curl`, Poppler's `pdftotext`, Node with `playwright-core` on `NODE_PATH`; skips if LibreOffice is absent). Set `ANGSTROM_DOCX_CLICK=1` to compare the browser download byte-for-byte with CLI output.
- **Workspace & storage smoke check:** `node scripts/check-storage.cjs <local-url>` against a disposable LAN-bound `--workspace` server (needs `playwright-core` and Chromium).
- **Pictures in the editor:** `node scripts/check-figures.cjs <local-url>` against a disposable `--workspace` server (same needs). Inserts, resizes, pastes, drops and removes pictures and times typing beside a large photo.
- **Packaged native launch check:** `python3 scripts/check-native-launch.py ./target/release/angstrom` launches the binary against a throwaway home directory, verifies the guided `Angstrom Text` workspace and starter document are created, and restarts it.

## Releases

- macOS (arm64) binaries are built by the **Release** GitHub Actions workflow (run it from the Actions tab, or push a `v*` tag).
- Linux and Windows binaries are built locally with `./scripts/build-release.sh` (Windows cross-compiling needs `mingw-w64-gcc`, e.g. `sudo pacman -S mingw-w64-gcc`).
