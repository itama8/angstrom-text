# Report Formatting: Typographic Conventions, Primitives & Starter Templates

Design and typographic reference for Angstrom Text. It summarizes the conventions that make technical reports, client proposals, essays, and structured notes read as publication-grade, maps them onto what the engine and template grammar express today, documents the four starter templates in `templates/`, and tracks the remaining grammar gaps.

- **Status:** Living design reference, updated against the current engine (`crates/engine`), starter templates (`templates/*.template`), and web editor (`web/`) as of **Dec 17, 2026**.
- **Content safety:** Every organization, person, place, figure, and table below is fictional. Nothing is drawn from client material.

## Contents

1. [Typographic conventions primer](#1-typographic-conventions-primer)
2. [Primitives: implemented vs. open gaps](#2-primitives-implemented-vs-open-gaps)
3. [Four starter templates (`templates/`)](#3-four-starter-templates-templates)
4. [Fictional demo corpus & 2-minute storyline](#4-fictional-demo-corpus--2-minute-storyline)
5. [Publication-grade checklist](#5-publication-grade-checklist)
6. [Sources](#6-sources)

---

## 1. Typographic conventions

Distilled from Bringhurst (*The Elements of Typographic Style*), Butterick (*Practical Typography*), the *Chicago Manual of Style*, IEEE editorial style, ISO 2145 (section numbering), `booktabs`, and WCAG 2.2 contrast guidance.

### 1.1 Page geometry and margins
- Business and technical reports on A4 or Letter typically use 20–30 mm margins.
- Angstrom Text currently fixes sheet margins at **24 mm** (`MARGIN_MM` in `crates/engine/src/pages.rs`), snapping sheet dimensions to 64ths of a pixel to match Chromium layout rounding.
- On A4 portrait, this yields a measure of `612.28 px` (≈ 459 pt / 162 mm) and `940 px` (≈ 705 pt) of height. On A4 landscape, measure is ≈ 706 pt and height ≈ 458 pt.

### 1.2 Type scale and hierarchy
- **Body size:** 10–12 pt for print. Source Serif 4 has a generous x-height, so 11–11.5 pt reads like 12 pt in a traditional face.
- **Modular scale:** Use distinct steps (~1.2–1.33×): 9.5 pt (captions/notes) · 11–11.5 pt (body) · 12–13 pt (H2) · 15–16 pt (H1) · 24–28 pt (title).
- **Restraint:** Signal hierarchy with at most two cues at a time (size, weight, serif vs. sans, space above, color, case). Avoid underlining for emphasis.
- **Heading spacing:** Place headings closer to the text they introduce than to the text above (roughly 2–3× more space above than below).
- **All caps:** Reserve for short labels (kickers, bylines, table headers) and always track them by `0.05em`–`0.12em`. Never track lowercase body prose.

### 1.3 Bundled font pairing (`web/fonts/`)
- **Source Serif 4** (Regular, Italic, Semibold, Semibold Italic) for prose, paired with **Source Sans 3** (Regular, Semibold) for headings, captions, tables, and labels — both SIL OFL 1.1.
- **No italic sans:** Source Sans 3 ships without an italic face. Keep `font-style: italic` strictly on serif roles so browsers never synthesize a slanted roman.
- **OpenType figures (verified in GSUB):** Source Serif 4 supports `lnum`, `onum`, `tnum`, `pnum`, `smcp`, `c2sc`, `sups`, `subs`, `frac`. Source Sans 3 defaults to tabular lining figures and supports `onum`, `pnum`, `smcp`, `c2sc`, `sups`, `subs`, `frac`, `zero`. Both families work cleanly with `font-variant-numeric`.
- **Marker glyph coverage (verified with `fc-query`):** Both families cover `• – — → ☐ ☑ ✓ § ■ ³ × −`, thin space, and narrow no-break space. Source Serif 4 lacks `⁂ ◦ ▪ ‣`, so `essay.template` uses `* * *` instead of `⁂` to avoid system-font fallback.

### 1.4 Measure, leading, and spacing rhythm
- **Measure:** Bringhurst recommends 45–75 characters (ideal 66); Butterick 45–90. On the fixed 459 pt A4 measure:
  - 11 pt ≈ 83 chars (no side padding) / ≈ 70 chars (with 36 pt side padding)
  - 11.5 pt ≈ 80 chars / ≈ 67 chars
  - 12 pt ≈ 77 chars / ≈ 65 chars
  - Because `Body` horizontal padding is inherited by table-cell paragraphs (gap G7), report templates keep `Body` unpadded at 11–11.5 pt, while `essay.template` narrows its measure with `36pt` side padding.
- **Leading:** Always unitless `line-height` so it scales with `font-size`: 1.4–1.45 for reports/notes, 1.5 for essays, 1.12–1.3 for headings/titles.
- **Indent or space, never both:** Separate prose paragraphs with either `padding-bottom` (reports, notes) or `text-indent` with `padding-bottom: 0pt` (essays, using `Heading → next: Lead → next: Body` to suppress indent after headings).
- **Padding adds (does not collapse):** `Body.padding-bottom` + `Heading.padding-top` gives total space above a heading. The engine drops `padding-top` on the first block of every page.

### 1.5 Alignment, numbering, captions, and tables
- **Alignment:** Ragged right (`left`) is the safe default for reports and notes; justify only on narrower measures (essay); center only display titles, pull quotes, and section ornaments.
- **Heading numbering (ISO 2145):** Decimal hierarchy (`1.`, `1.1.`, `1.1.1.`), at most three numbered levels. Essays use unnumbered headings.
- **Captions:** Table captions sit **above** tables (`keep: next`); figure captions sit **below** figures (`keep: previous`). Set 1–2 pt smaller than body in the sans.
- **Tables (`booktabs`):** Horizontal rules only (heavier top/bottom, thinner header rule, optional subtle row rules; never a full grid or vertical rules). Left-align text, right-align numbers with tabular lining figures, put units in headers, repeat frozen header rows (`freeze.rows`) with a `"(continued)"` label across page breaks.
- **Landscape schedules:** Use `Page Landscape` only for wide tables/schedules; keep captions on the same landscape page.

### 1.6 Color and WCAG contrast
Use near-black body text (`#1a1d21`–`#222222`) and at most one structural accent hue per template. Meaning never depends on color alone (findings carry explicit labels). All template colors exceed WCAG AA (4.5:1):

| Color | Used for | Contrast on white |
| --- | --- | ---: |
| `#1a1d21` / `#1f2a2e` | Engineering / Proposal body | 16.9:1 / 14.7:1 |
| `#0f2a44` / `#12303a` | Engineering / Proposal headings | 14.6:1 / 13.9:1 |
| `#0f4c55` / `#7c2d12` | Proposal Callout & Finding / Engineering Finding | 9.6:1 / 9.4:1 |
| `#3d4650` / `#3f5258` | Secondary prose | 9.6:1 / 8.2:1 |
| `#4b5563` / `#555555` | Captions, metadata | 7.6:1 / 7.5:1 |
| `#1d6b72` / `#1f6f5c` | Proposal kicker / Notes accent | 6.2:1 / 6.0:1 |
| `#55656b` / `#5b6470` | Small metadata | 6.1:1 / 6.0:1 |

### 1.7 What makes a document look publication-grade
1. Consistent vertical rhythm (no double gaps from empty paragraphs).
2. Clear three-level hierarchy with more space above headings than below.
3. Self-updating derived numbering (`2.3.` → `3.1.` on move) and independent caption counters.
4. Booktabs tables with right-aligned tabular figures, units in headers, and repeated headers across splits.
5. True landscape sheets nestled between portrait sheets.
6. Real semibold and italic faces (never synthesized) and real typographic characters (`“ ”`, `–`, `—`, `×`, `−`, `³`).
7. No stranded headings or captions (`keep`), 2-line widow/orphan control, and live page numbers (`folio`).

---

## 2. Primitives: implemented vs. open gaps

### 2.1 Implemented in the current engine & grammar

| Primitive | How it is expressed today | Notes |
| --- | --- | --- |
| Named roles & `Body` inheritance | `Body { ... }` + any named rule | Single-level inheritance from `Body`; `apply_template` keeps role labels and renders roles missing from the active template with `Body` (G13 done). |
| Type scale, hierarchy & alignment | `font-family`, `font-size`, `font-weight` (400/600), `font-style`, `color`, `text-transform`, `text-decoration`, `letter-spacing`, `word-spacing`, `line-height`, `text-align` | Covers §1.2–1.5 within bundled 400/600 faces. |
| Numeric figures (G10 numerals) | `font-variant-numeric: lining-nums \| oldstyle-nums \| tabular-nums \| proportional-nums \| slashed-zero \| normal` | Available on any style rule and on `Table`. |
| Rhythm & hanging indents | `padding-top/bottom/left/right`, `text-indent` (positive or negative) | First block on each page drops `padding-top`. |
| Writing flow | `next: <Role>;` | Drives Enter transitions (`Title → Subtitle → Meta`, `Heading → Body`, `Point → Point`). |
| Derived numbering (G5 done) | `marker: "1."`, `"1.1."`, `"1.1.1."`, `"Table 1:"`, `"Finding 1:"`, `"•"` | Counter parent chosen by marker shape (same prefix → bare section → matching separator), never template order. |
| Keep & widow/orphan rules (G1 done) | `keep: next \| previous \| together \| none` (combinable) + fixed 2-line `WIDOW_LINES` | Unset defaults: headings `next together`, table captions `next`, figure captions `previous`. Paragraphs split cleanly between lines across pages. |
| Page geometry & folios (G3 done) | `Page`, `Page <Name>`, `Page <N>` with `size`, `orientation`, `folio: "Page 1 of 1" \| none`, `folio-position` | 64th-px snapping; `Page 1 { folio: none; }` suppresses cover folio; `Alt+P` switches named pages from current page onward. |
| Table presentation (G2 done) | `Table { ... }` with `rule-top/header/bottom/rows`, `header-fill/color/font-weight`, `cell-padding-x/y`, `numeric-align`, `width`, `continued`, and cell typography | Frozen header rows (`freeze.rows`) repeat across page splits under the `continued` label. |

### 2.2 Remaining open gaps

| ID | Priority | Gap | Recommended direction |
| --- | --- | --- | --- |
| G4 | P1 | **Running headers / footers** | `Page { header-left: role(Title); header-right: role(Heading); }` plus cover suppression (`Page 1 { header: none; }`). |
| G6 | P1 | **Marker gap & hanging-marker control** | `marker-gap: 6pt;` and `marker-position: hanging \| inline` so `9.` and `10.` headings align without negative-indent tricks. |
| G7 | P1 | **Configurable margins & dedicated `Cell` role** | `Page { margin: ... }` (snapped to 64th-px) plus a `Cell` role default so narrowing `Body` measure does not squeeze table cells. |
| G12 | P1 | **Hyphenation control** | `hyphens: auto \| none` per role paired with document `lang` for justified prose without rivers. |
| G14 | P1 | **Bundled italic sans & monospace** | Bundle Source Sans 3 Italic and Source Code Pro (OFL), or warn on `font-style: italic` for sans roles. |
| G17 | P1 | **Superscript / subscript inline marks** | Add `sup` and `sub` mark kinds mapped to OpenType `sups`/`subs`. |
| G8 | P2 | **Local list restart** | `restart: <Role>;` to restart numbered lists under each heading without printing hierarchical prefixes. |
| G9 | P2 | **Non-arabic counter formats** | Letters and Roman numerals (`A.`, `i.`) for appendices and sub-lists. |
| G10 | P2 | **Styled marker & small caps** | Separate marker styling (`marker-weight`/`marker-color`) and `smcp` feature support. (Numerals portion is already done.) |
| G11 | P2 | **Template comments** | Support `/* … */` comments in `.template` files and preserve them in the rule editor. |
| G15 | P2 | **Weights derived from bundled faces** | Derive allowed `font-weight` values from bundled faces rather than hardcoding 400/600. |
| G16 | P2 | **Missing-glyph diagnostics** | Warn in `draft::check` when a `marker` glyph is absent from the bundled font's cmap. |

---

## 3. Starter templates (`templates/`)

### 3.1 Shared 15-role core contract
All sixteen starter templates define the same **15 core roles**, styled in each template’s voice:

```text
Title  Subtitle  Meta
Heading  Heading2  Heading3
Body  Point  Callout  Finding  Quote
Caption  TableCaption  FigureCaption  Note
```

Each template also adds domain-specific extra roles. When switching templates, `apply_template` maps any role missing from the target template to `Body`, while documents written with only the 15 core roles swap losslessly across all sixteen templates.

### 3.2 Starter template overview

Authoritative rule definitions live directly in `templates/` (so this doc never drifts from the compiled templates):

| Template file | Character | Body & folio | Numbering & extras | Table style |
| --- | --- | --- | --- | --- |
| [`templates/proposal.template`](../templates/proposal.template) | Contemporary client proposal; deep-teal accent (`#12303a` / `#1d6b72`), sans display title + tracked uppercase `Kicker`. | Source Serif 4 `11.5 pt / 1.45`, ragged right, `7 pt` gap; folio `"1"` bottom-right. | `1.`, `1.1.`, `Finding 1:`, `Table 1:`, `Figure 1:`; extras: `Kicker`, `Deliverable` (`D1`), `ScheduleCaption` (`Schedule 1:`), `Signature`. | Source Sans 3 `9.5 pt`, tabular lining numerals, `#eef5f6` header fill, `#12303a` booktabs rules, `width: full`. |
| [`templates/engineering-report.template`](../templates/engineering-report.template) | Dense, sober technical report; navy accent (`#0f2a44`) and rust findings (`#7c2d12`). | Source Serif 4 `11 pt / 1.4`, ragged right, `6 pt` gap; folio `"Page 1 of 1"` bottom-center. | `1.`, `1.1.`, `1.1.1.`, `Finding 1:`, `Table 1:`, `Figure 1:`; extras: `Recommendation` (`R1.`), `Reference` (`[1]`, 22 pt IEEE hang). | Source Sans 3 `9.5 pt`, tabular lining numerals, unshaded header, `#1a1d21` booktabs rules, `width: full`. |
| [`templates/essay.template`](../templates/essay.template) | Quiet bookish editorial; centered serif title, tracked sans byline, first-line indents, no paragraph gap. | Source Serif 4 `12 pt / 1.5`, justified, `15 pt` indent, `36 pt` side padding, `oldstyle-nums proportional-nums`; folio `"1"` bottom-center. | Unnumbered italic headings (`next: Lead`), Chicago captions (`Table 1.`, `Figure 1.`); extras: `Lead`, `Break` (`* * *`), `Footnote` (`1`). | `10.5 pt`, tabular lining numerals, no row rules (`rule-rows: none`), `width: auto`. |
| [`templates/notes.template`](../templates/notes.template) | Compact, scannable all-sans notes with green accent (`#1f6f5c`) and `Heading → Point` flow. | Source Sans 3 `11 pt / 1.4`, ragged right, `5 pt` gap; folio `"1"` bottom-right. | `1.`, `1.1.`, static `Finding:`, `Table 1:`, `Figure 1:`; extras: `Detail` (`–`), `Action` (`☐`), `Decision` (`→`), `Code` (monospace, `keep: together`). | `10 pt`, tabular lining numerals, `#f3f4f6` header fill, `#1f2933` booktabs rules, `width: full`. |

All four original templates set `keep: next together` on titles/headings, `keep: next` on table/schedule captions, and `keep: previous` on figure/general captions.

### 3.3 Day-0 document templates

Twelve format-specific templates implement the Tier 1 shortlist from
[`docs/document-conventions.md`](document-conventions.md). They follow the same
core contract and `keep` rules (APA places figure titles above figures, so its
`FigureCaption` keeps `next`).

| Template file | Format | Body & page | Numbering & extras |
| --- | --- | --- | --- |
| [`templates/apa-paper.template`](../templates/apa-paper.template) | APA 7 student paper | US Letter, Source Serif 4 `12 pt / 2.0`, `36 pt` first-line indent, folio top-right | `Table 1`, `Figure 1`; extras: `Abstract`, `Keywords`, `TableTitle`, `Reference` |
| [`templates/mla-paper.template`](../templates/mla-paper.template) | MLA 9 paper | US Letter, Source Serif 4 `12 pt / 2.0`, `36 pt` indent, folio top-right | `Table 1`, `Fig. 1.`; extras: `WorksCitedHeading`, `Reference` |
| [`templates/ieee-paper.template`](../templates/ieee-paper.template) | IEEE conference (single-column approximation) | US Letter, Source Serif 4 `10 pt / 1.15` justified, no folio | `1.`, `1.1.`, `TABLE 1`, `Fig. 1.`, `[1]`; extras: `Abstract`, `Keywords`, `Reference` |
| [`templates/exam-paper.template`](../templates/exam-paper.template) | Exam / question paper | A4, Source Sans 3 `11 pt / 1.45`, `Page 1 of 1` bottom-centre | `Section 1`, `Question 1`, `(1)`; extras: `Instruction`, `Question`, `Part`, `Answer`, `Marks` |
| [`templates/assignment.template`](../templates/assignment.template) | Assignment / worksheet | A4, Source Sans 3 `11 pt / 1.5`, `Page 1 of 1` bottom-centre | `Question 1`, `(1)`; extras: `Question`, `Part`, `Answer` |
| [`templates/formal-letter.template`](../templates/formal-letter.template) | International block business letter | A4, Source Serif 4 `11 pt / 1.4`, no folio | no markers; extras: `Sender`, `Recipient`, `Date`, `Subject`, `Salutation`, `Closing`, `Signature`, `Enclosure` |
| [`templates/din-5008-letter.template`](../templates/din-5008-letter.template) | DIN 5008 German business letter | A4, Source Sans 3 `11 pt / 1.4`, right-aligned date, no folio | no markers; extras: `Recipient`, `Date`, `Subject`, `Salutation`, `Closing`, `Signature`, `Enclosure` |
| [`templates/memo.template`](../templates/memo.template) | Internal memo / briefing | A4, Source Serif 4 `11 pt / 1.45`, `Page 1 of 1` bottom-centre | `1.`, `1.1.`, `☐`; extras: `Action`, `Attachment`, `Signature` |
| [`templates/software-doc.template`](../templates/software-doc.template) | Printable software / API docs | A4, Source Sans 3 `10.5 pt / 1.55`, `Page 1 of 1` bottom-centre | unnumbered headings, `1.` steps; extras: `Step`, `Code`, `Endpoint`, `Warning` |
| [`templates/resume.template`](../templates/resume.template) | ATS-friendly resume / CV | A4, Source Sans 3 `10 pt / 1.4`, no folio | no markers; extra: `Date` |
| [`templates/meeting-minutes.template`](../templates/meeting-minutes.template) | Meeting minutes | A4, Source Serif 4 `10.5 pt / 1.45`, `Page 1 of 1` bottom-centre | `1.`, `1.1.`, `☐`, `→`; extras: `Action`, `Decision`, `Signature` |
| [`templates/invoice.template`](../templates/invoice.template) | Invoice / receipt | A4, Source Sans 3 `10 pt / 1.4`, no folio | no markers; extras: `PartyLabel`, `Party`, `Total`, `Signature` |

Known approximations are documented in the templates wiki: fixed 24 mm margins,
no two-column IEEE layout, no true footnotes, no running header beyond the
folio, and system monospace for `Code`/`Endpoint` (not embedded in DOCX).

### 3.4 Tier 2 document templates

Nine further templates cover the rest of the buildable shortlist.

| Template file | Format | Body & page | Numbering & extras |
| --- | --- | --- | --- |
| [`templates/press-release.template`](../templates/press-release.template) | Press release | A4, Source Serif 4 `11 pt / 1.45`, folio `"1"` bottom-right | `###` end mark; extras: `Dateline`, `EndMark`, `Boilerplate`, `Contact` |
| [`templates/sop.template`](../templates/sop.template) | SOP / work instruction | A4, Source Sans 3 `10.5 pt / 1.45`, `Page 1 of 1` bottom-centre | `1.`, `1.1.`, `1.` steps; extras: `Step`, `Warning`, `Signature` |
| [`templates/lab-report.template`](../templates/lab-report.template) | Lab report (IMRaD) | A4, Source Serif 4 `11.5 pt / 1.5`, `Page 1 of 1` bottom-centre | `Table 1:`, `Figure 1:`, `[1]`; extra: `Abstract` |
| [`templates/thesis-chapter.template`](../templates/thesis-chapter.template) | Thesis / dissertation chapter | A4, Source Serif 4 `12 pt / 2.0`, `36 pt` indent, folio `"1"` bottom-centre | `Chapter 1`, `1.1.`, `1.1.1.`, `Table 1:`, `Figure 1:`; extra: `Chapter` |
| [`templates/policy-brief.template`](../templates/policy-brief.template) | Policy brief / white paper | A4, Source Serif 4 `11 pt / 1.45`, folio `"1"` bottom-right | `1.`, `1.1.`, `Key message 1:`, `Table 1:`, `[1]` |
| [`templates/grant-application.template`](../templates/grant-application.template) | Grant application (NIH/NSF-style) | US Letter, Source Sans 3 `11 pt / 1.35`, no folio | unnumbered headings, `Table 1:`, `Figure 1:`, `[1]` |
| [`templates/recipe.template`](../templates/recipe.template) | Recipe card | A5, Source Serif 4 `10.5 pt / 1.4`, no folio | `1.` steps; extra: `Step` |
| [`templates/planner.template`](../templates/planner.template) | Personal planner | A5, Source Sans 3 `10 pt / 1.4`, folio `"1"` bottom-right | `☐`, `→`, `–`; extras: `Action`, `Decision`, `Detail` |
| [`templates/newsletter.template`](../templates/newsletter.template) | Newsletter | A4, Source Serif 4 `11 pt / 1.45`, folio `"1"` bottom-centre | unnumbered headings, `Table 1:`; extras: `Lead`, `Contact` |


---

## 4. Fictional demo corpus & 2-minute storyline

All organizations, people, places, and figures below are invented.

### 4.1 Four fictional sample outlines
- **Proposal — "Rainwater Harvesting Retrofit, Alder Street School"** (*Fieldnote Engineering Studio* for *Larkspur Valley Schools Trust*): Kicker, Title, Subtitle, Meta, `Understanding of the brief`, `Callout`, `Scope of work` with `Point`s & `Deliverable`s, Landscape `Schedule 1:` fee/programme table (6 stages + Total, USD 74,400), `Finding`, `Quote`, `Signature`.
- **Engineering report — "Pump Station P-3 Condition Assessment"** (*Larkspur Valley Utility*, LVU-R-0317 Rev B): 3-level numbering (`1.` → `3.1.1.`), `Finding 1:`–`Finding 3:`, portrait asset register (`Table 1:`), Landscape renewal options comparison (`Table 2:`), `R1.`–`R3.` recommendations, `[1]`–`[3]` fictional references.
- **Essay — "On the Measure of a Line"** (by A. N. Writer): Centered serif title, `Lead → Body` indented prose, `Callout` pull quote, `* * *` `Break`, italic `Finding` aside, `Footnote` endnotes.
- **Notes — "Design review — week 51"**: Numbered topics flowing into `Point`/`Detail`, compact 3×4 portrait table, `DECISIONS` (`→`), `ACTIONS` (`☐`), static `Finding:`, and `Code` (`angstrom numbers notes.angst`).

### 4.2 Two-minute typesetting demo storyline

| Time | On screen | Primitive shown | Narration beat |
| --- | --- | --- | --- |
| 0:00–0:15 | Blank A4 sheet (Proposal). Type Title → Enter → Subtitle → Enter → Meta. | `next` writing flow | *"I never pick a style. Enter knows what comes next."* |
| 0:15–0:35 | Add `Heading`s and a `Heading2`; reorder or restyle a section and watch `2.` / `2.1.` update live. | Derived multi-level markers | *"Numbers are derived, never typed, so they can't go stale."* |
| 0:35–0:55 | Paste a TSV schedule; press `Alt+P` to put it on its own **Landscape** sheet with `TableCaption`. | Clipboard table, named landscape page, booktabs `Table` rule | *"A real landscape page in the middle of a portrait report."* |
| 0:55–1:20 | Open **Typesetting**; edit a rule with `Tab` completions (`fw600`, `c#0f4c55`) and live preview; Apply. | Live strict template language + sub-ms reflow | *"The template is a live, strict language — typos are caught as I type."* |
| 1:20–1:40 | Swap template: Proposal → Engineering Report → Essay → Notes. | Template swap over shared 15-role contract | *"Same words. Four publications."* |
| 1:40–1:55 | `Ctrl+P` → PDF preview (or Save as… → Word) + phone QR handoff. | Print fidelity, DOCX export, LAN workspace | *"What you see is the PDF, break for break."* |

> **Demo tip:** Keep demo documents to the 15 shared core roles so every template swap is completely lossless.

---

## 5. Publication-grade checklist

Use before recording a demo or tagging a new starter template:

- [ ] Body text is 10.5–12 pt with unitless leading 1.35–1.5, and measure is under ~85 characters (under ~70 when justified).
- [ ] At most three heading levels, with space above greater than space below.
- [ ] Headings, captions, and the first table row never sit stranded at the foot of a page (`keep` + 2-line widow/orphan control).
- [ ] Table captions sit above tables; figure captions sit below figures; independent counters; 1–2 pt smaller than body.
- [ ] Booktabs tables: no vertical rules, no full grid, sans headers, right-aligned tabular figures, units in headers, repeated frozen header rows.
- [ ] Landscape sheets are used only for wide content, with captions on the same page.
- [ ] Real semibold and italic faces only (no synthesized italics on Source Sans 3); all marker glyphs covered by bundled fonts.
- [ ] Every text color is ≥ 4.5:1 (body ≥ 12:1); meaning never relies on color alone.
- [ ] Real typographic punctuation (`“ ”`, `–`, `—`, `×`, `−`, `³`, narrow no-break space before units).
- [ ] Screen page breaks match `@media print` PDF breaks.
- [ ] All demo content is fictional.

---

## 6. Sources

- Robert Bringhurst, *The Elements of Typographic Style*, 4th ed. (Hartley & Marks, 2012).
- Matthew Butterick, *Practical Typography* (practicaltypography.com).
- *The Chicago Manual of Style*, 17th–18th ed. (tables and illustrations).
- IEEE Editorial Style Manual and conference/transactions templates.
- ISO 2145, *Documentation — Numbering of divisions and subdivisions in written documents*.
- Simon Fear, LaTeX `booktabs` package documentation.
- W3C WCAG 2.2 (SC 1.4.3 contrast) and CSS Paged Media L3 / CSS Fonts L4 (`font-variant-numeric`).
- Project references: `README.md`, `RULES.md`, `docs/format.md`, `docs/storage.md`, and the private `omakase-v3` design/typesetting specification (a prior behavioral reference, not included in this repository).
