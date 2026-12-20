# Buildathon Disclosures & Model Settings

Angstrom Text was built during the **Fireworks Ultra-fast Buildathon (Dec 14–20, 2026, Indie Track)**.

- **Model settings:** Built with **Claude Code** and **Codex**, both connected to **Fireworks Nexus** (`nexus claude` and `nexus codex`; Provider `Fireworks`, model option **Nexus Auto**, `auto`). **No runtime LLM dependency** — the shipped engine and editor are 100% deterministic and offline-capable.
- **Prior work & originality:** Planning, specification, and a private JavaScript prototype (`omakase-v3`) began on **Dec 14, 2026** while Fireworks Nexus access was pending. That prototype established the v2 document model, template rule grammar, and pagination arithmetic. **All code in this repository** (Rust engine, WASM bridge, CLI/LAN workspace server, web editor, starter templates, DOCX exporter) was written from scratch starting **Dec 16, 2026**. No source code or private/client assets were copied.
- **Third-party dependencies & assets:**
  - `serde`, `serde_json`, `wasm-bindgen` — MIT / Apache-2.0.
  - **Source Serif 4** and **Source Sans 3** in `web/fonts/` — SIL Open Font License 1.1 (license texts ship alongside the font files).

## Measurements recorded Dec 17, 2026 (commit `2f5d348`, fresh-clone release build)

| Metric | Target | Measured |
| --- | --- | --- |
| Engine edit + marker recount + reflow (1,000 paragraphs) | < 1 ms | **0.736–0.777 ms avg / 0.705–0.725 ms min** (6 runs × 25 iterations, `angstrom bench 1000`, release) |
| Release native binary (with embedded web app, WASM, fonts, templates) | < 5 MiB | **3.45 MiB** (3,619,040 bytes, fresh-clone release build with workspace + phone UI) |
| WASM module, gzipped (incl. `.angst` + DOCX export) | < 200 KiB | **224,154 bytes (~218.9 KiB)** — **over budget** (`wasm-pack --release`, `wasm-opt` disabled, `gzip -9`) |
| Initial web payload (`app.js` + `styles.css` + WASM glue + `.wasm`, excl. fonts), gzipped | < 250 KiB | **290,624 bytes (~283.8 KiB)** — **over budget** (`gzip -9`) |
| Cold load vs. warm reload pagination | Identical | **Identical** on 5 test documents in headless Chromium, including a 400 ms font delay |
| Browser warm load to first keystroke | < 100 ms | **59–64 ms warm**; 117 ms cold (headless Chromium on localhost) |
| Print fidelity (`@media print`) | Screen == PDF | **5 rendered sheets → 5-page A4 PDF** in headless Chromium |
| DOCX vs. Chromium PDF pagination (LibreOffice 26.8.1.1 proxy) | Close match | **5/5 page counts match; 29/37 page boundaries match** (report 6/7, proposal 7/7, airy 4/7, trim 5/6, long 7/10) |
