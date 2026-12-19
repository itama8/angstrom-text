# Angstrom Text — Dune Examples & Typesetting Manual

A collection of publication-grade `.angst` documents, templates, and reproducible CLI scripts built headlessly with `angstrom`. Every literary specimen is drawn verbatim from Frank Herbert’s *Dune* (Books I–III, Appendix I, Appendix IV, and Cartographic Notes), paired with a citation, a single line of story context, and technical commentary on Angstrom’s typesetting primitives, data structures, and rule composability.

---

## Directory layout

| Path | Description |
| --- | --- |
| [`essays/`](essays/) | **Three 7-page literary essays** set in `templates/essay.template` with verbatim *Dune* passages, UTF-16 interior-thought italics, and exported `@media print` PDFs: *The Stranger in the Tent* (Paul’s awakening & Jessica’s growing fear), *The Skin of the World* (Arrakis felt through thirst, flesh & metaphor), and *Minds Made of Flesh* (humanity after the thinking machines). |
| [`dune-typesetting-manual/`](dune-typesetting-manual/) | **Flagship 18-page Typesetting & Composability Manual** (*The Architecture of Sand & Rules*). Walks chronologically from Castle Caladan (Ch. 1) to the Arrakeen Residency (Ch. 48), teaching all 20 style properties, single-level `Body` inheritance, UTF-16 inline marks, derived `marker` trees, OpenType numerals, booktabs `Table` rules (`freeze`, `merge`, `widths`), `keep` constraints, and a true mid-document `Page Landscape` spread returning cleanly to `Page Portrait`. Includes `dune-manual.angst`, `dune-manual.docx`, `dune-manual.template`, `ops.json`, `marks.json`, and `build.sh`. |
| [`same-words-four-worlds/`](same-words-four-worlds/) | **Lossless Template-Swap Showcase** (*Water & Sovereignty on Arrakis*). One dossier authored strictly on Angstrom’s **15-role core contract** plus `Page Landscape`, transformed losslessly (`angstrom template --strict`, exit 0) across all four starter templates (`proposal`, `engineering-report`, `essay`, `notes`) and a custom A5 `imperial-chronicle.template`. |
| [`practice/`](practice/) | **Three focused interactive labs** designed for live editing in the Typesetting panel: `01-inheritance-litany` (`Body` inheritance & Voice), `02-markers-ecology` (derived counters & parallel streams), and `03-tables-and-landscape` (booktabs tables, OpenType figures & `Page Landscape`). |

---

## Try it with the CLI

Run any of these from the repository root (replace `./target/debug/angstrom` with `angstrom` if installed on your `PATH`):

```bash
# Open the flagship manual in the live browser editor (edit rules live in Typesetting)
angstrom serve --file examples/dune-typesetting-manual/dune-manual.angst

# Inspect derived section, exhibit, principle, and table markers (never stored in text)
angstrom numbers examples/dune-typesetting-manual/dune-manual.angst

# View the structural outline across portrait and landscape pages
angstrom outline examples/dune-typesetting-manual/dune-manual.angst

# Render exact @media print PNG previews of any example
scripts/page-images.sh examples/dune-typesetting-manual/dune-manual.angst /tmp/dune-manual-pages/

# Verify a strict lossless template swap yourself (exits 0 with zero role fallbacks)
angstrom template --strict \
  examples/same-words-four-worlds/arrakis-proposal.angst \
  /tmp/arrakis-test.angst \
  templates/essay.template

# Open a practice lab to experiment with live rule edits
angstrom serve --file examples/practice/01-inheritance-litany.angst
```

---

## Rebuilding from scratch

Each directory contains a self-contained `build.sh` that reconstructs its `.angst` (and `.docx`) outputs atomically from its template and `ops.json` via `angstrom new`, `angstrom apply --strict`, `angstrom template --strict`, and `angstrom export-docx`:

```bash
examples/dune-typesetting-manual/build.sh
examples/same-words-four-worlds/build.sh
examples/practice/build.sh
```
