# Report formatting: conventions, primitives and starter templates

Research note for Angstrom Text. It covers the typographic conventions that
make technical reports, client proposals, essays and structured notes look
publication-grade, maps them onto what the engine and template grammar can
express today, and proposes four starter templates plus a demo script.

- **Status:** research and recommendations. Nothing here changes engine
  behaviour. All numbers below that depend on rendering (characters per line,
  lines per page) are planning estimates until the measurement bench exists.
- **Grammar baseline:** `crates/engine/src/template.rs`, `markers.rs` and
  `pages.rs` as of commit `0e10548`. All four templates in §3 were parsed with
  `angstrom_engine::parse_template` and run through `number_blocks` at that
  commit (the scratch test was not committed). The marker outputs quoted in §3
  are that run's real output.
- **Content safety:** every name, organisation, figure and table in this note
  is invented. Nothing is drawn from client material.

## Contents

1. [Conventions primer](#1-conventions-primer)
2. [Primitives: prioritised spec](#2-primitives-prioritised-spec)
3. [Four starter templates](#3-four-starter-templates)
4. [Demo content and a 2-minute storyline](#4-demo-content-and-a-2-minute-storyline)
5. [Grammar and feature gaps](#5-grammar-and-feature-gaps)
6. [Publication-grade checklist](#6-publication-grade-checklist)
7. [Sources](#7-sources)

---

## 1. Conventions primer

Condensed from Bringhurst (*The Elements of Typographic Style*), Butterick
(*Practical Typography*), the *Chicago Manual of Style* (tables and
illustrations chapter), the IEEE editorial style and report templates,
ISO 2145 (numbering of divisions), and WCAG 2.x contrast guidance. Where the
sources disagree, the choice for Angstrom Text is stated.

### 1.1 Page geometry and margins

- **Conventions.** Margins frame the text block and carry running matter.
  Business and technical reports on A4 or Letter usually use 20–30 mm side
  margins. Bringhurst's classical proportions (wider outer and foot margins)
  suit bound books more than stapled reports. Reports that will be
  hole-punched or bound need an extra 5–10 mm on the binding edge.
- **Angstrom Text today.** Margins are fixed at 24 mm on every side
  (`MARGIN_MM`). On A4 portrait the engine computes `measure = 612.28 px`
  (≈ 459 pt, 162 mm) and `room = 940 px` (≈ 705 pt). On A4 landscape the
  measure is ≈ 706 pt and the room ≈ 458 pt. Letter portrait is ≈ 476 pt wide.
- **Consequence.** 162 mm is a wide text block for a single column of 11 pt
  text. The templates compensate with type size, or with left and right
  padding where tables are not involved (see §1.4 and gap G7).

### 1.2 Type scale and hierarchy

- **Body size.** 10–12 pt for print (Butterick). Source Serif 4 has a large
  x-height, so 11–11.5 pt reads like 12 pt in a traditional face.
- **Scale.** Use a few distinct steps, not many close ones. A modular ratio
  near 1.2–1.33 works for reports: 9.5 (captions, notes) · 11–11.5 (body) ·
  12–13 (H2) · 15–16 (H1) · 24–28 (title). Two sizes that differ by less than
  about 1 pt look like a mistake.
- **Signal hierarchy with as few cues as possible.** Combine at most two of
  size, weight, face (sans against serif), space above, colour and case.
  Avoid underlining for emphasis. It is a typewriter habit. Keep
  `text-decoration` for links and revision marks.
- **Headings** sit closer to the text they introduce than to the text before
  them. Space above should be about 2–3× the space below.
- **All caps and letter-spacing.** Use caps only for short labels (kickers,
  bylines, table header rows). Always track them by 5–12 % (`0.05em`–`0.12em`).
  Never track lowercase body text.

### 1.3 Font pairing

- **Bundled pair (recommended default).** Source Serif 4 for prose and Source
  Sans 3 for headings, captions, tables and labels. They come from one
  foundry project with matched proportions and are licensed under the SIL OFL.
- **Bundled faces (checked in `web/fonts/`).** Serif: Regular, Italic,
  Semibold, Semibold Italic. Sans: Regular, Semibold. **The sans has no
  italic.** `font-style: italic` on a sans role, or an italic mark in sans
  text, makes the browser synthesise a slanted roman, which looks cheap in
  print. The templates below put italics only on serif roles.
- **OpenType features in the bundled files** (read from the GSUB tables):
  Source Serif 4 has `lnum onum tnum pnum smcp c2sc sups subs frac` (small
  caps only in the upright faces). Source Sans 3 has `onum pnum smcp c2sc sups
  subs frac zero` and **no `tnum`**, because its default figures are already
  tabular lining. So numeric table columns are safe in the sans by default.
  In the serif they need `font-variant-numeric: lining-nums tabular-nums`.
- **Glyph coverage for markers** (checked with `fc-query`). Both families
  have `• – — → ☐ ☑ ✓ § ■ ³ × −`, thin space and narrow no-break space. The
  serif lacks `⁂ ◦ ▪ ‣`. Unicode glyphs missing from the bundled faces fall
  back to system fonts and break print fidelity across devices. The essay
  template therefore uses `* * *` rather than `⁂`.
- **Alternatives for later (all OFL).** IBM Plex Serif/Sans/Mono, a
  superfamily with a matching mono that suits engineering. Literata for long
  reading. EB Garamond for essays (small x-height, so needs 12.5–13 pt).
  Source Code Pro, the natural mono for the Source pair.

### 1.4 Measure (line length)

- Bringhurst: 45–75 characters, with 66 as the ideal for single-column text.
  Butterick: 45–90. Technical reports in practice often run 80–95 on A4 with
  narrow margins. It is readable, but it is the main reason many reports feel
  dense.
- **Planning estimate:** ~0.5 em per character, including spaces, for Source
  Serif 4 running text, so `chars ≈ measure / (0.5 × size)`. On the fixed
  459 pt A4 measure:

  | Body size | No side padding | With 36 pt padding each side (387 pt) |
  | ---: | ---: | ---: |
  | 11 pt | ≈ 83 | ≈ 70 |
  | 11.5 pt | ≈ 80 | ≈ 67 |
  | 12 pt | ≈ 77 | ≈ 65 |

- **Caveat (gap G7).** `padding-left`/`padding-right` on `Body` are inherited
  by every role, and table-cell paragraphs use roles too (usually `Body`). So
  narrowing the measure through `Body` padding would also squeeze table
  cells. The report templates keep `Body` unpadded and choose an 11–11.5 pt
  body. Only the essay template, which normally has no tables, narrows the
  measure through padding.

### 1.5 Line height (leading)

- Butterick: 120–145 % of the point size. Longer lines need more leading.
- Choices: reports 1.40–1.45 (11 pt → 15.4 pt). Essay 1.5 (12 pt → 18 pt).
  Notes 1.4. Headings 1.12–1.3. Display titles 1.1–1.15. Captions and notes
  1.35–1.4.
- Leading must be unitless (the grammar enforces this), so it scales with
  any later size change.

### 1.6 Spacing rhythm

- **Indent or space, never both.** Prose paragraphs are separated either by
  a first-line indent of 1–2 em with no space between (books, essays) or by
  space of about half a line with no indent (reports, notes). The essay
  template uses the indent, and the report templates use space.
- **No indent after a heading** (Bringhurst). The essay template uses a
  `Lead` role, so Heading → `next: Lead` → `next: Body` produces this with
  no extra work for the writer.
- **Base unit.** Derive vertical spacing from the body leading and keep it to
  a small set: ¼, ½, 1 and 1½ lines. On 11 pt × 1.4 (15.4 pt) that is about
  4 / 7–8 / 15 / 22 pt. True baseline-grid snapping is not worth its cost in
  a browser-rendered engine.
- **Padding adds; it does not collapse.** `Body.padding-bottom` (6 pt)
  followed by `Heading.padding-top` (18 pt) gives 24 pt above the heading.
  Set heading `padding-top` with that sum in mind. The engine already drops
  the `padding-top` of the first block on a page (PLAN §5.6), which is the
  correct convention.

### 1.7 Alignment and justification

- **Ragged right (`left`)** is the safe default for reports, notes and
  proposals. A browser without hyphenation produces rivers and loose lines
  when it justifies a 75–85 character measure.
- **Justify** only with hyphenation (`hyphens: auto` plus a correct `lang`)
  and a measure under about 70 characters. The essay template justifies. The
  web shell must enable hyphenation for justified roles (gap G12). Never
  justify captions, table cells or headings.
- **Centre** only titles, display lines, section breaks and pull quotes.
- Set the last line before a page break with normal word spacing. TYPESETTING.md
  notes the engine already corrects a justified last line that stretched to
  the margin.

### 1.8 Heading numbering

- **Decimal hierarchy (ISO 2145).** `1`, `1.1`, `1.1.1`, with at most three
  numbered levels. Deeper structure should become run-in headings or lists.
  ISO 2145 omits a trailing full stop (`1.1`). Many engineering and
  consulting houses write `1.1.`. Both work with the marker grammar
  (`"1.1"` or `"1.1."`). Pick one and use it consistently across levels.
- Number headings only in documents that cross-reference sections (reports,
  proposals, specifications). Essays use unnumbered headings.
- Separate the number from the heading text with a fixed gap (about 0.5–1 em
  or a tab stop) rather than a space, so numbers of different widths still
  align (gap G6).
- Appendices restart with letters (`A`, `A.1`), which is not expressible yet
  (gap G9).

### 1.9 Captions and labels

- **Placement (Chicago, IEEE).** Table captions go **above** the table,
  because a table is read top-down from its title. Figure captions go
  **below** the figure.
- **Format.** Use a label and number, then a separator, then a sentence-case
  description: `Table 3: Pump duty points at design flow`. IEEE uses
  `TABLE III` (small caps, Roman numerals, centred) and `Fig. 3.`. Chicago
  and essays use `Table 3.` with a full stop. Number per document for short
  reports and per chapter (`Table 3.2`) past about 20 tables.
- Captions are 1–2 pt smaller than body and usually in the sans. Bold only
  the label if you can (gap G10, a styled marker separate from its text).
- Put **source and notes** under the table in caption size, left-aligned
  with the table.
- **Attachment.** A table caption must stay on the same page as the table
  header and the first data row. A figure caption must stay with its figure
  (gap G1).

### 1.10 Table design

The consensus across Chicago, Butterick and the LaTeX `booktabs` school:

- **Rules.** Three horizontal rules: a heavier top rule (0.75–1 pt), a thin
  mid rule under the header (0.4–0.5 pt) and a heavier bottom rule. No
  vertical rules. Use light row separators (0.25–0.4 pt, grey) only for long
  or wide tables, or zebra fill at no more than about 4 % grey. Never use a
  full grid in a publication-grade table.
- **Header row.** Sans semibold, the same size as the cells or 0.5 pt
  smaller, optionally small caps or tracked uppercase at 8–8.5 pt. Align
  each header with its column's content alignment. A header bottom-aligns
  when headers wrap to different heights.
- **Alignment.** Text columns align left. Numeric columns align right, or on
  the decimal point when precision varies. Centre only short codes and
  ticks. Never centre a column of numbers of different widths.
- **Figures.** Use tabular lining numerals in numeric columns. Use the same
  precision down a column. Use a true minus `−` (U+2212), not a hyphen.
  Group thousands with a thin space or a comma, consistently.
- **Units** go in the header, not repeated in every cell: `Flow (L/s)`,
  `Cost (USD k)`. Use the narrow no-break space between a number and its
  unit in prose.
- **Size and padding.** Cells are 1–1.5 pt smaller than body (9–10 pt), with
  about 3–4 pt vertical and 6 pt horizontal padding. Tables narrower than
  the measure should not stretch to full width (TYPESETTING.md, first test).
- **Long tables** repeat their header rows on every page, carry
  `Table 3 (continued)`, and must not leave a single orphan row (gap G2). The
  document model already has `freeze.rows`, which is the natural source for
  "repeat these header rows".

### 1.11 Landscape schedules

- Use a landscape page only for content that needs the width: schedules,
  programmes, cost breakdowns. Prose stays portrait. The engine already
  models this as a named page (`Page Landscape`, always present), and a
  change of `block.page` starts a new sheet.
- **Bound or printed orientation (Chicago).** Rotate the sheet so the top of
  the table is at the left (binding) edge, so the reader turns the document
  clockwise to read it. In a PDF the page should display upright on screen.
  Browser print to PDF produces a landscape-sized page (via named `@page`
  rules with `size: landscape`), which displays upright. Duplex printers
  handle the rotation.
- The caption sits on the landscape page above the table. Running headers
  and footers, once they exist, conventionally stay in portrait positions
  (gap G4). Until then they should sit at the landscape page's own top and
  bottom.

### 1.12 Colour and contrast

- **Body text.** Near-black, not pure black on screen: `#1a1d21`–`#222222`,
  15:1 or more on white. In print, very dark greys print as solid black on
  laser printers. Mid greys are dithered and look fuzzy at small sizes.
- **Secondary text** (captions, metadata, notes) must reach at least 4.5:1
  (WCAG AA for normal text). Every colour in the templates below was checked
  (WCAG relative luminance, on white):

  | Colour | Used for | Contrast |
  | --- | --- | ---: |
  | `#1a1d21` | engineering body | 16.9:1 |
  | `#1f2a2e` | proposal body | 14.7:1 |
  | `#0f2a44` / `#12303a` | headings (navy / deep teal) | 14.6 / 13.9:1 |
  | `#7c2d12` | engineering Finding (rust) | 9.4:1 |
  | `#0f4c55` | proposal Callout and Finding | 9.6:1 |
  | `#3d4650` / `#3f5258` | secondary prose | 9.6 / 8.2:1 |
  | `#4b5563` / `#555555` | captions, metadata | 7.6 / 7.5:1 |
  | `#1d6b72` / `#1f6f5c` | proposal kicker / notes accent | 6.2 / 6.0:1 |
  | `#55656b` / `#5b6470` | small metadata | 6.1 / 6.0:1 |

- Use **one accent hue per template**, for structure (headings, labels,
  callouts) and not for decoration. Meaning must never depend on colour
  alone. A Finding has a label as well as a colour, so it survives
  greyscale printing.

### 1.13 Print and PDF fidelity

- Embed every face in use (browsers do this for webfonts) and ship every
  weight and style the templates call for, so the browser never synthesises
  bold or italic.
- Set `@page { size; margin }` from the same numbers as the engine's sheet
  geometry. Use one named `@page` per page rule so screen breaks equal print
  breaks (README fidelity target).
- Avoid hairlines thinner than 0.25 pt. Some RIPs and viewers drop them.
- Fills need `print-color-adjust: exact`. Otherwise browsers strip
  background colours when printing.
- **Accessible PDF.** Emit semantic HTML (`h1`–`h3` derived from the marker
  hierarchy, `table`/`th scope`, `figure`/`figcaption`), a document `lang`
  and a `<title>` (which becomes the PDF title). Chromium can then emit a
  tagged PDF. Markers should exist as real text in the DOM, not only as CSS
  `::before` content. That keeps them reliable for copy, search and screen
  readers.
- Turn on kerning and standard ligatures (browser defaults). Turn off `dlig`.

### 1.14 What makes a demo look publication-grade

The first impression comes from a short list of tells. In rough order:

1. A consistent vertical rhythm. Nothing touches anything, and there are no
   double gaps from empty paragraphs.
2. A clear three-level hierarchy with heading space above greater than
   space below.
3. Numbers that renumber themselves correctly (`2.3.` becomes `3.1.` after a
   move) and captions that count independently.
4. Tables with rules (not grids), right-aligned tabular figures, units in
   headers, and a header that repeats.
5. A real landscape page between portrait pages.
6. Real italics and semibold, not synthesised ones, and real typographic
   characters: curly quotes, en dash for ranges, `×`, `−`, `³`.
7. Nothing left stranded at the bottom of a page: no heading without its
   text, no caption without its table.
8. Page numbers and a running title. These are the first thing a reviewer
   looks for in a "report" and the most visible current gap (G3, G4).

---

## 2. Primitives: prioritised spec

Priority key. **P0** is needed for the buildathon demo to read as
publication-grade. **P1** is needed for a real multi-page report. **P2** is
polish or later work.

### 2.1 Expressible in the current grammar (use them well)

| Primitive | How it is expressed now | Why it matters |
| --- | --- | --- |
| Named paragraph roles with one level of defaults | Style rules + required `Body` | Words carry roles, so template swaps restyle everything at once |
| Type scale and hierarchy | `font-size`, `font-weight` (400/600), `font-family`, `color`, `text-transform`, `letter-spacing` | Covers §1.2 fully within two weights |
| Leading | unitless `line-height` | §1.5 |
| Vertical rhythm | `padding-top`, `padding-bottom` (with the first `padding-top` on each page dropped) | §1.6 |
| Indent-or-space paragraphs | `text-indent` + `padding-bottom: 0pt`, and a `Lead` role reached by `next` | Classic book convention (essay) |
| Hanging indents for lists and references | `padding-left: Xpt; text-indent: -Ypt;` (negative indent is accepted) | Wrapped list lines align with the item text. This assumes the renderer draws the marker inline at the start of the first line. |
| Block quotes, callouts and asides | `padding-left`/`padding-right` + face, colour or style change | Without borders or fills, a callout is set off by indent and a typeface switch |
| Derived multi-level numbering | `marker: "1."`, `"1.1."`, `"1.1.1."` with automatic `within` linking and restarts | §1.8. Survives reordering. |
| Independent counters | `"Table 1:"`, `"Figure 1:"`, `"Finding 1:"`, `"R1."`, `"D1"`, `"[1]"` | Each is a separate top-level sequence |
| Per-chapter numbering | `"Table 1.1:"` links to the `"1."` heading and restarts per chapter | Long reports (G5, fixed: the parent is chosen by marker shape, not template order) |
| Static markers | `"•"`, `"–"`, `"☐"`, `"→"`, `"* * *"`, `"Finding:"` | Bullets, checklists, section-break ornaments |
| Writing flow | `next` | Title → Subtitle → Meta, Heading → Body, Point → Point. Keeps writers from choosing a style on every Enter. |
| Paper and orientation | `Page { size; orientation }`, `Page Landscape`, `Page <N>` | Landscape schedules between portrait sections |
| Alignment | `text-align` | §1.7 |

### 2.2 Gaps, in priority order

| P | Primitive | Proposal | Rationale |
| --- | --- | --- | --- |
| P0 | **Keep with next / keep together** | Split the keep behaviour out of `next` into `keep: next \| together \| none`, defaulting to `next` for headings and captions. Add a minimum of 2 lines for widows and orphans in `flow.rs`. | Without it, headings and captions get stranded at page bottoms, the most visible failure in a demo (§1.9, TYPESETTING.md "One setting, one job") |
| P0 | **Table presentation rules** | A `Table` rule (or `Table <Name>`), using the same grammar style, with: `rule-top`, `rule-header`, `rule-bottom`, `rule-rows` (width in pt + colour), `header-rows` (default from `freeze.rows`), `cell-padding-x/y`, `header-role`, `cell-role`, `numeric-align: right \| decimal`, and `width: auto \| full` | **Done (G2), with a different shape.** One `Table` rule styles every table: `rule-top`, `rule-header`, `rule-bottom`, `rule-rows`, `header-fill`, `header-font-weight`, `header-color`, `cell-padding-x/y`, `numeric-align: right \| left`, `width: full \| auto`, `continued`, plus cell typography (`font-family`, `font-size`, `line-height`, `color`, `font-variant-numeric`). Header rows are the table's `freeze.rows` and repeat on continuation pages under the "(continued)" label. Deferred: decimal alignment, named tables, separate cell roles. |
| P0 | **Cell role separate from Body** | Pasted table cells get role `Cell` (and `HeaderCell`) when the template defines them, otherwise `Body`. Cell paragraphs should not inherit `Body` padding-left/right (or `cell-role` should reset them). | Lets tables use the sans at 9.5 pt with tabular figures, and lets `Body` narrow the measure (G7) |
| P0 | **Numeric figures** | `font-variant-numeric: lining-nums \| oldstyle-nums \| tabular-nums \| proportional-nums` (space-separated), plus `font-feature: smcp` restricted to a whitelist | **Done (G10 numerals).** `font-variant-numeric` on any style and on `Table`: `lining-nums \| oldstyle-nums`, `tabular-nums \| proportional-nums`, `slashed-zero`, or `normal`. The bundled faces carry `onum`, `tnum`, `pnum`, `lnum`. Deferred: `smcp` and a styled marker. |
| P1 | **Page numbers** | Section-level running matter: `Page { footer-center: counter; }` or `Page { folio: "1"; folio-position: bottom-right; }`, with the marker-style first-value syntax reused (`"Page 1 of 1"`) | **Done (G3).** `Page { folio: "Page 1 of 1"; folio-position: bottom-center; }`: the first standalone `1` is the page number, the second the page count; `folio-position` is `bottom-`/`top-` with `left`/`center`/`right`; `Page 1 { folio: none; }` suppresses a cover. | Done |
| P1 | **Running header** | `Page { header-left: role(Title); header-right: role(Heading); }`, taking the current text of a role on the page, plus `Page 1 { header: none; }` for the cover | Report identity on every page (G4) |
| P1 | **Marker gap and hanging marker** | `marker-gap: 6pt;` and `marker-position: hanging \| inline` | Aligns heading numbers of different widths (`9.` and `10.`) and list text without negative-indent tricks (G6) |
| P1 | **Explicit counter parent** | `within: Heading;` overrides the digit-path inference, with an error if it disagrees with the marker depth | Fixes the template-order hazard (G5) |
| P1 | **Hyphenation** | `hyphens: auto \| none` per role, with the document `lang` | Justified text without rivers (G12) |
| P1 | **Margins** | `Page { margin: 25mm 20mm 30mm 20mm; }` (or `margin-inner`/`margin-outer`) with the same 64th-px snapping | Measure control, binding offset, room for running matter (G7) |
| P1 | **Superscript and subscript inline marks** | Mark kinds `sup`, `sub`, mapped to OpenType `sups`/`subs` (both faces have them) | Units (m³ when not precomposed) and exponents in formulas (TYPESETTING.md) |
| P2 | **Counter formats** | Letters and Roman numerals: `"A."`, `"a)"`, `"i."`, with a placeholder syntax that cannot collide with literal text, e.g. `"{A}."` or `counter-style: upper-alpha` | Appendix and annex lettering, lettered sub-lists (G9) |
| P2 | **List restart and continue** | `restart: Heading;` (restart this counter whenever a Heading occurs) for numbered steps under each topic | Local numbered lists that start from 1 (G8) |
| P2 | **Styled marker** | `marker-weight`, `marker-color`, or a `marker-role: Label;` | Bold `Table 1:` label with a regular description (§1.9, G10) |
| P2 | **Borders and fills for callouts** | `border-left: 2pt #0f4c55; background: #eef5f6;` restricted to a few well-behaved forms | Callout boxes. Needs `print-color-adjust` (§1.13). |
| P2 | **Space between same-role siblings** | `padding-between: 2pt;` (or `margin-collapse`) for tight lists followed by normal space after the group | TYPESETTING.md "Space within a group" |
| P2 | **Font weights beyond 400/600** | Optional `700` when a face provides it. Keep 400/600 as the bundled pair. | Bundled faces only ship 400/600. Fine for now. |
| P2 | **Template comments** | Accept `/* … */` and skip it in the parser | Starter templates cannot document themselves (G11) |
| P2 | **Contents and cross-references** | Derived contents with dot leaders and page numbers, and `@` references | TYPESETTING.md implementation order step 4 |

---

## 3. Four starter templates

### 3.1 Shared role contract

**Template swap only works if the roles used in the document exist in the
target template.** Document validation rejects a `role` that the template
does not define. So all four templates define the same 15 **core roles**,
each styled in that template's own way:

```text
Title  Subtitle  Meta
Heading  Heading2  Heading3
Body  Point  Callout  Finding  Quote
Caption  TableCaption  FigureCaption  Note
```

- `Heading`, `Heading2` and `Heading3` match the Tab-assist convention
  (`Heading` + Tab scaffolds `Heading2`). `Title`, `Heading`, `Body`, `Note`
  and `Caption` match `DEFAULT_TEMPLATE`. The default template's `Subheading`
  should become `Heading2` (or the swap operation should alias it, see G13).
- Each template adds a few **extra roles** that only make sense there
  (`Kicker`, `Deliverable`, `ScheduleCaption`, `Signature`; `Recommendation`,
  `Reference`; `Lead`, `Break`, `Footnote`; `Detail`, `Action`, `Decision`,
  `Code`). A document that uses an extra role cannot be swapped to a
  template that lacks it until the engine has a fallback (G13).
- **Template order no longer matters for numbering (G5, fixed).** A nested
  marker counts within the style whose marker has the same text before the
  digits (`Table 1.1:` under `Table 1:`), else within a bare section number
  (`1.1.` and `Table 1.1:` under `1.`), preferring the parent whose
  separator matches (`1.1.` under `1.`, not `1)`). The templates still list
  `Heading` first among numbered styles because it reads best.
- Templates cannot contain comments yet (G11). The rationale lives in this
  note and should move to `templates/README.md` when the files land.

### 3.2 `proposal.template` — client proposal

**Character.** Confident and contemporary: a sans display title with a tracked
uppercase kicker, serif body for readability, deep-teal accent, numbered
sections, callouts, numbered deliverables, and a landscape schedule.

**Key values and why.**

- Body Source Serif 4 at 11.5/16.7 pt, ragged right, 7 pt paragraph space,
  ≈ 80 characters per line on the fixed A4 measure. That is the upper end of
  Butterick's range and the best available without margin control.
- Headings in Source Sans 3 semibold: 28 / 16 / 12 pt, a ratio of about 1.33
  per step. Section `padding-top` of 22 pt plus the body's 7 pt gives about
  1.75 lines above and 6 pt below.
- Kicker is 9 pt caps, tracked `0.12em`, in the accent colour. It is the one
  decorative flourish.
- `Callout` and `Finding` share the accent colour, indented 18 pt, in the
  sans, so they read as an aside without borders.
- `Deliverable` (`D1`, `D2` …) and `ScheduleCaption` (`Schedule 1:`) are
  independent counters for proposal-specific cross-references.
- Real italics only on serif roles (`Subtitle`, `Heading3`, `Quote`).

```css
Page {
  size: A4;
  orientation: portrait;
}
Page Landscape {
  orientation: landscape;
}
Kicker {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9pt;
  font-weight: 600;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: #1d6b72;
  padding-bottom: 6pt;
  next: Title;
}
Title {
  font-family: "Source Sans 3", sans-serif;
  font-size: 28pt;
  font-weight: 600;
  line-height: 1.12;
  letter-spacing: -0.02em;
  color: #12303a;
  padding-bottom: 8pt;
  next: Subtitle;
}
Subtitle {
  font-size: 14pt;
  font-style: italic;
  line-height: 1.35;
  color: #3f5258;
  padding-bottom: 18pt;
  next: Meta;
}
Meta {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  line-height: 1.4;
  color: #55656b;
  padding-bottom: 2pt;
  next: Meta;
}
Heading {
  font-family: "Source Sans 3", sans-serif;
  font-size: 16pt;
  font-weight: 600;
  line-height: 1.25;
  letter-spacing: -0.01em;
  color: #12303a;
  padding-top: 22pt;
  padding-bottom: 6pt;
  marker: "1.";
  next: Body;
}
Heading2 {
  font-family: "Source Sans 3", sans-serif;
  font-size: 12pt;
  font-weight: 600;
  line-height: 1.3;
  color: #12303a;
  padding-top: 12pt;
  padding-bottom: 4pt;
  marker: "1.1.";
  next: Body;
}
Heading3 {
  font-weight: 600;
  font-style: italic;
  padding-top: 6pt;
  padding-bottom: 2pt;
  next: Body;
}
Body {
  font-family: "Source Serif 4", serif;
  font-size: 11.5pt;
  line-height: 1.45;
  color: #1f2a2e;
  text-align: left;
  padding-bottom: 7pt;
}
Point {
  padding-left: 18pt;
  text-indent: -11pt;
  padding-bottom: 3pt;
  marker: "•";
  next: Point;
}
Callout {
  font-family: "Source Sans 3", sans-serif;
  font-size: 10.5pt;
  line-height: 1.45;
  color: #0f4c55;
  padding-left: 18pt;
  padding-right: 18pt;
  padding-top: 6pt;
  padding-bottom: 10pt;
  next: Body;
}
Finding {
  font-weight: 600;
  color: #0f4c55;
  padding-left: 18pt;
  padding-top: 4pt;
  padding-bottom: 8pt;
  marker: "Finding 1:";
  next: Body;
}
Deliverable {
  font-weight: 600;
  padding-left: 18pt;
  padding-bottom: 3pt;
  marker: "D1";
  next: Deliverable;
}
Quote {
  font-style: italic;
  color: #3f5258;
  padding-left: 30pt;
  padding-right: 30pt;
  padding-top: 4pt;
  padding-bottom: 10pt;
  next: Body;
}
Caption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  color: #55656b;
  padding-bottom: 10pt;
  next: Body;
}
TableCaption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  font-weight: 600;
  color: #12303a;
  padding-top: 10pt;
  padding-bottom: 4pt;
  marker: "Table 1:";
  next: Body;
}
FigureCaption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  color: #55656b;
  padding-top: 4pt;
  padding-bottom: 12pt;
  marker: "Figure 1:";
  next: Body;
}
ScheduleCaption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 11pt;
  font-weight: 600;
  color: #12303a;
  padding-bottom: 6pt;
  marker: "Schedule 1:";
  next: Body;
}
Note {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9pt;
  line-height: 1.4;
  color: #55656b;
  next: Body;
}
Signature {
  padding-top: 30pt;
  padding-bottom: 2pt;
  next: Meta;
}
```

Verified numbering for the role sequence `Heading, Point, Point, Heading,
Heading2, Finding, Heading2, TableCaption, Finding, Heading, Heading2,
FigureCaption, TableCaption`: `1.`, `•`, `•`, `2.`, `2.1.`, `Finding 1:`,
`2.2.`, `Table 1:`, `Finding 2:`, `3.`, `3.1.`, `Figure 1:`, `Table 2:`.
Extras: `D1`, `Schedule 1:`.

### 3.3 `engineering-report.template` — technical design report

**Character.** Dense, sober and navigable: three numbered heading levels,
navy accent, rust-coloured findings, IEEE-style numbered references, and
captions that count independently.

**Key values and why.**

- Body 11/15.4 pt serif, ragged right, 6 pt paragraph space. That is
  ≈ 83 characters per line and about 45 lines per A4 page, the density
  engineering readers expect.
- Headings: 15 / 12 pt sans semibold, and `Heading3` 11 pt **serif semibold
  italic** (a real face). Three levels are distinguished by size, then face,
  then style, without a third size step. Markers are `1.` / `1.1.` /
  `1.1.1.`, and ISO 2145 style (`1.1`) is a one-character change.
- `Finding 1:` is bold serif in `#7c2d12` (9.4:1). The label carries the
  meaning, so it survives monochrome print. `R1.` recommendations and `[1]`
  references are independent counters. References hang 22 pt, IEEE style.
- `TableCaption` and `FigureCaption` are 9.5 pt sans. Table captions go above
  the table and figure captions below (§1.9).

```css
Page {
  size: A4;
  orientation: portrait;
}
Page Landscape {
  orientation: landscape;
}
Title {
  font-family: "Source Sans 3", sans-serif;
  font-size: 24pt;
  font-weight: 600;
  line-height: 1.15;
  letter-spacing: -0.015em;
  color: #0f2a44;
  padding-bottom: 4pt;
  next: Subtitle;
}
Subtitle {
  font-family: "Source Sans 3", sans-serif;
  font-size: 13pt;
  line-height: 1.3;
  color: #4b5563;
  padding-bottom: 14pt;
  next: Meta;
}
Meta {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  line-height: 1.4;
  color: #4b5563;
  padding-bottom: 2pt;
  next: Meta;
}
Heading {
  font-family: "Source Sans 3", sans-serif;
  font-size: 15pt;
  font-weight: 600;
  line-height: 1.25;
  color: #0f2a44;
  padding-top: 18pt;
  padding-bottom: 6pt;
  marker: "1.";
  next: Body;
}
Heading2 {
  font-family: "Source Sans 3", sans-serif;
  font-size: 12pt;
  font-weight: 600;
  line-height: 1.3;
  color: #0f2a44;
  padding-top: 12pt;
  padding-bottom: 4pt;
  marker: "1.1.";
  next: Body;
}
Heading3 {
  font-size: 11pt;
  font-weight: 600;
  font-style: italic;
  line-height: 1.35;
  padding-top: 8pt;
  padding-bottom: 2pt;
  marker: "1.1.1.";
  next: Body;
}
Body {
  font-family: "Source Serif 4", serif;
  font-size: 11pt;
  line-height: 1.4;
  color: #1a1d21;
  text-align: left;
  padding-bottom: 6pt;
}
Point {
  padding-left: 18pt;
  text-indent: -11pt;
  padding-bottom: 2pt;
  marker: "•";
  next: Point;
}
Callout {
  font-family: "Source Sans 3", sans-serif;
  font-size: 10pt;
  line-height: 1.45;
  color: #0f2a44;
  padding-left: 18pt;
  padding-right: 18pt;
  padding-top: 4pt;
  padding-bottom: 8pt;
  next: Body;
}
Finding {
  font-weight: 600;
  color: #7c2d12;
  padding-left: 18pt;
  padding-top: 4pt;
  padding-bottom: 8pt;
  marker: "Finding 1:";
  next: Body;
}
Recommendation {
  color: #0f2a44;
  padding-left: 18pt;
  padding-bottom: 6pt;
  marker: "R1.";
  next: Recommendation;
}
Quote {
  font-style: italic;
  color: #4b5563;
  padding-left: 30pt;
  padding-right: 30pt;
  padding-bottom: 8pt;
  next: Body;
}
Caption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  color: #4b5563;
  padding-bottom: 10pt;
  next: Body;
}
TableCaption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  font-weight: 600;
  color: #0f2a44;
  padding-top: 10pt;
  padding-bottom: 4pt;
  marker: "Table 1:";
  next: Body;
}
FigureCaption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  color: #4b5563;
  padding-top: 4pt;
  padding-bottom: 12pt;
  marker: "Figure 1:";
  next: Body;
}
Note {
  font-size: 9.5pt;
  font-style: italic;
  color: #4b5563;
  next: Body;
}
Reference {
  font-size: 9.5pt;
  line-height: 1.35;
  padding-left: 22pt;
  text-indent: -22pt;
  padding-bottom: 3pt;
  marker: "[1]";
  next: Reference;
}
```

Verified numbering for the same sequence: `1.`, `•`, `•`, `2.`, `2.1.`,
`2.1.1.` (Heading3), `Finding 1:`, `2.2.`, `Table 1:`, `Finding 2:`, `3.`,
`3.1.`, `Figure 1:`, `Table 2:`. Extras: `R1.`, `[1]`.

### 3.4 `essay.template` — classic editorial serif

**Character.** Quiet and bookish: all serif except a tracked sans byline,
centred title block, unnumbered italic headings, first-line indents with no
paragraph space, no indent after a heading, justified text on a
book-like measure, pull quotes, and a `* * *` section break.

**Key values and why.**

- Body 12/18 pt, justified. `padding-left`/`padding-right` of 36 pt narrow the
  measure to ≈ 387 pt, about 65 characters, Bringhurst's ideal. This is
  acceptable here because essays rarely contain tables (G7).
- `text-indent: 15pt` (≈ 1.25 em) and `padding-bottom: 0pt`: indent, not
  space (§1.6). Every non-prose role resets `text-indent: 0pt`, because it
  would otherwise inherit the indent from `Body`.
- Heading → `Lead` (no indent) → `Body`, through `next`. The `Break`
  ornament also flows into `Lead`.
- `Heading2` is 9.5 pt tracked caps, a stand-in for small caps until
  `smcp` is exposed (G10, P0 numeric/feature row).
- Captions follow Chicago style (`Table 1.` with a full stop).
- `Finding` has no marker here. The same words that were "Finding 2:" in the
  report become an italic aside. That is the point of the template-swap
  demo.
- `Footnote` is a running endnote counter (`1`, `2` …). True footnotes need
  page-bottom placement (out of scope).
- Justification needs hyphenation in the web shell (G12). Until then, switch
  `Body` to `text-align: left` if rivers appear.

```css
Page {
  size: A4;
  orientation: portrait;
}
Page Landscape {
  orientation: landscape;
}
Title {
  font-size: 30pt;
  line-height: 1.1;
  letter-spacing: -0.01em;
  text-align: center;
  text-indent: 0pt;
  padding-top: 36pt;
  padding-bottom: 10pt;
  next: Subtitle;
}
Subtitle {
  font-size: 14pt;
  font-style: italic;
  line-height: 1.4;
  color: #3d4650;
  text-align: center;
  text-indent: 0pt;
  padding-bottom: 14pt;
  next: Meta;
}
Meta {
  font-family: "Source Sans 3", sans-serif;
  font-size: 8.5pt;
  font-weight: 600;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: #555555;
  text-align: center;
  text-indent: 0pt;
  padding-bottom: 30pt;
  next: Lead;
}
Heading {
  font-size: 14pt;
  font-style: italic;
  line-height: 1.3;
  text-align: left;
  text-indent: 0pt;
  padding-top: 20pt;
  padding-bottom: 6pt;
  next: Lead;
}
Heading2 {
  font-size: 9.5pt;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  text-align: left;
  text-indent: 0pt;
  padding-top: 14pt;
  padding-bottom: 4pt;
  next: Lead;
}
Heading3 {
  font-style: italic;
  text-align: left;
  text-indent: 0pt;
  padding-top: 8pt;
  next: Lead;
}
Lead {
  text-indent: 0pt;
  next: Body;
}
Body {
  font-family: "Source Serif 4", serif;
  font-size: 12pt;
  line-height: 1.5;
  color: #222222;
  text-align: justify;
  text-indent: 15pt;
  padding-left: 36pt;
  padding-right: 36pt;
  padding-bottom: 0pt;
}
Point {
  text-align: left;
  text-indent: -11pt;
  padding-left: 54pt;
  padding-bottom: 2pt;
  marker: "•";
  next: Point;
}
Callout {
  font-size: 15pt;
  font-style: italic;
  line-height: 1.35;
  color: #3d4650;
  text-align: center;
  text-indent: 0pt;
  padding-left: 72pt;
  padding-right: 72pt;
  padding-top: 12pt;
  padding-bottom: 12pt;
  next: Body;
}
Finding {
  font-style: italic;
  text-indent: 0pt;
  padding-top: 6pt;
  padding-bottom: 6pt;
  next: Body;
}
Quote {
  font-size: 11pt;
  line-height: 1.45;
  text-align: left;
  text-indent: 0pt;
  padding-left: 60pt;
  padding-right: 60pt;
  padding-top: 8pt;
  padding-bottom: 8pt;
  next: Lead;
}
Break {
  text-align: center;
  text-indent: 0pt;
  color: #555555;
  padding-top: 10pt;
  padding-bottom: 10pt;
  marker: "* * *";
  next: Lead;
}
Caption {
  font-size: 10pt;
  font-style: italic;
  color: #3d4650;
  text-align: left;
  text-indent: 0pt;
  padding-bottom: 10pt;
  next: Lead;
}
TableCaption {
  font-size: 10pt;
  text-align: left;
  text-indent: 0pt;
  padding-top: 8pt;
  padding-bottom: 4pt;
  marker: "Table 1.";
  next: Lead;
}
FigureCaption {
  font-size: 10pt;
  text-align: left;
  text-indent: 0pt;
  padding-top: 4pt;
  padding-bottom: 10pt;
  marker: "Figure 1.";
  next: Lead;
}
Note {
  font-size: 9.5pt;
  line-height: 1.4;
  color: #3d4650;
  text-align: left;
  text-indent: 0pt;
  padding-bottom: 3pt;
  next: Note;
}
Footnote {
  font-size: 9.5pt;
  line-height: 1.4;
  color: #3d4650;
  text-align: left;
  text-indent: 0pt;
  padding-bottom: 3pt;
  marker: "1";
  next: Footnote;
}
```

Verified numbering for the same sequence: headings and Finding unmarked,
`•`, `•`, `Table 1.`, `Figure 1.`, `Table 2.`. Extras: `* * *`, `1`.

### 3.5 `notes.template` — structured notes and bullets

**Character.** Scannable and compact: all sans, numbered topics, bullets and
dashes for two list levels, checkbox actions, arrow decisions, a green
accent for labels and actions.

**Key values and why.**

- Body Source Sans 3 at 11/15.4 pt, ragged right, 5 pt paragraph space.
  Notes are scanned more than read, so the wide measure is acceptable.
- `Heading` → `next: Point`. After a topic the writer is usually listing,
  so Enter goes straight to a bullet.
- Two list levels: `Point` (`•`, 14 pt / −9 pt hang) and `Detail` (`–`,
  28 pt / −9 pt, 10.5 pt, grey). `Action` uses `☐` and `Decision` uses `→`.
  All of these glyphs are in Source Sans 3.
- `Heading3` is a tracked uppercase label (`DECISIONS`, `ACTIONS`).
- `Finding:` is a static label here, because notes do not cross-reference
  findings.
- `Quote` switches to the serif, because the sans has no italic. `Code` uses
  a system monospace stack, a print-fidelity risk until a mono is bundled
  (G14).

```css
Page {
  size: A4;
  orientation: portrait;
}
Page Landscape {
  orientation: landscape;
}
Title {
  font-size: 20pt;
  font-weight: 600;
  line-height: 1.2;
  letter-spacing: -0.01em;
  color: #111827;
  padding-bottom: 2pt;
  next: Subtitle;
}
Subtitle {
  font-size: 12pt;
  color: #3d4650;
  padding-bottom: 4pt;
  next: Meta;
}
Meta {
  font-size: 9.5pt;
  color: #5b6470;
  padding-bottom: 2pt;
  next: Meta;
}
Heading {
  font-size: 13pt;
  font-weight: 600;
  line-height: 1.3;
  color: #111827;
  padding-top: 16pt;
  padding-bottom: 4pt;
  marker: "1.";
  next: Point;
}
Heading2 {
  font-size: 11pt;
  font-weight: 600;
  color: #111827;
  padding-top: 8pt;
  padding-bottom: 2pt;
  marker: "1.1.";
  next: Point;
}
Heading3 {
  font-size: 8.5pt;
  font-weight: 600;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  color: #1f6f5c;
  padding-top: 8pt;
  padding-bottom: 2pt;
  next: Point;
}
Body {
  font-family: "Source Sans 3", sans-serif;
  font-size: 11pt;
  line-height: 1.4;
  color: #1f2933;
  text-align: left;
  padding-bottom: 5pt;
}
Point {
  padding-left: 14pt;
  text-indent: -9pt;
  padding-bottom: 2pt;
  marker: "•";
  next: Point;
}
Detail {
  font-size: 10.5pt;
  color: #3d4650;
  padding-left: 28pt;
  text-indent: -9pt;
  padding-bottom: 2pt;
  marker: "–";
  next: Detail;
}
Callout {
  color: #1f6f5c;
  padding-left: 14pt;
  padding-top: 2pt;
  padding-bottom: 6pt;
  next: Point;
}
Finding {
  font-weight: 600;
  padding-left: 14pt;
  padding-bottom: 4pt;
  marker: "Finding:";
  next: Point;
}
Action {
  font-weight: 600;
  color: #1f6f5c;
  padding-left: 14pt;
  text-indent: -12pt;
  padding-bottom: 2pt;
  marker: "☐";
  next: Action;
}
Decision {
  font-weight: 600;
  padding-left: 14pt;
  text-indent: -12pt;
  padding-bottom: 2pt;
  marker: "→";
  next: Point;
}
Quote {
  font-family: "Source Serif 4", serif;
  font-style: italic;
  color: #3d4650;
  padding-left: 14pt;
  padding-top: 2pt;
  padding-bottom: 6pt;
  next: Point;
}
Caption {
  font-size: 9.5pt;
  color: #5b6470;
  padding-bottom: 8pt;
  next: Point;
}
TableCaption {
  font-size: 9.5pt;
  font-weight: 600;
  padding-top: 8pt;
  padding-bottom: 4pt;
  marker: "Table 1:";
  next: Point;
}
FigureCaption {
  font-size: 9.5pt;
  color: #5b6470;
  padding-top: 4pt;
  padding-bottom: 8pt;
  marker: "Figure 1:";
  next: Point;
}
Note {
  font-size: 9.5pt;
  color: #5b6470;
  next: Point;
}
Code {
  font-family: ui-monospace, Menlo, Consolas, "Liberation Mono", monospace;
  font-size: 9.5pt;
  line-height: 1.35;
  padding-left: 14pt;
  padding-bottom: 6pt;
  next: Point;
}
```

Verified numbering for the same sequence: `1.`, `•`, `•`, `2.`, `2.1.`,
`Finding:`, `2.2.`, `Table 1:`, `Finding:`, `3.`, `3.1.`, `Figure 1:`,
`Table 2:`. Extras: `–`, `☐`, `→`.

---

## 4. Demo content and a 2-minute storyline

All organisations, people, places and figures below are invented for
demonstration purposes.

### 4.1 Proposal: "Rainwater Harvesting Retrofit, Alder Street School"

Prepared by *Fieldnote Engineering Studio* for the *Larkspur Valley Schools
Trust* (both fictional).

| Role | Text (abridged) |
| --- | --- |
| Kicker | Proposal · Ref FES-P-0412 |
| Title | Rainwater Harvesting Retrofit, Alder Street School |
| Subtitle | Halving mains water use for irrigation and toilets within one school year |
| Meta ×3 | Prepared for Larkspur Valley Schools Trust · Prepared by Fieldnote Engineering Studio · 16 December 2026 |
| Heading | Understanding of the brief |
| Body ×2 | Context, the site's three roof catchments, current water use |
| Callout | We will reuse the existing downpipes; no roof works are required. |
| Heading | Scope of work |
| Heading2 | Survey and concept |
| Point ×3 | Roof survey · Demand audit · Tank siting options |
| Heading2 | Design and documentation |
| Deliverable ×3 | Concept report · Detailed design drawings · Commissioning plan |
| Heading | Programme and fees |
| Body | One line pointing to Schedule 1 |
| ScheduleCaption *(Landscape page)* | Programme and fee schedule |
| *Table (Landscape)* | see TSV below |
| Heading | Why Fieldnote |
| Finding | Similar retrofits at two (fictional) campuses cut irrigation draw by 40–55 %. |
| Quote | Short fictional testimonial |
| Signature, Meta | Name, role (fictional) |

**Landscape schedule (TSV, paste-ready).** Units are in the headers, numbers
are right-aligned and the totals row is last:

```text
Stage	Task	Start	Finish	Duration (wk)	Fee (USD)
1	Roof and catchment survey	2027-01-11	2027-01-22	2	6,400
2	Demand audit and concept options	2027-01-25	2027-02-19	4	11,800
3	Detailed design and drawings	2027-02-22	2027-04-02	6	24,500
4	Tender support	2027-04-05	2027-04-30	4	7,200
5	Construction observation	2027-05-03	2027-07-23	12	18,900
6	Commissioning and handover	2027-07-26	2027-08-06	2	5,600
	Total			30	74,400
```

### 4.2 Engineering report: "Pump Station P-3 Condition Assessment"

For the fictional *Larkspur Valley Utility*. Document number LVU-R-0317,
Rev B.

- Title, Subtitle ("Condition assessment and renewal options"), Meta (doc
  no., revision, date, author initials).
- **1. Executive summary.** Body, then `Finding 1:` "Two of three duty pumps
  operate below 60 % of best-efficiency flow."
- **2. Site and assets.** 2.1 Station layout. 2.2 Asset register, with
  `Table 1:` "Asset register" as a portrait table of 6 rows.
- **3. Assessment.** 3.1 Mechanical (3.1.1 Pumps, 3.1.2 Valves). 3.2 Electrical.
  `Finding 2:` and `Finding 3:`. `Figure 1:` caption placeholder for a pump
  curve. The demo does not need the figure itself.
- **4. Renewal options.** `Table 2:` "Option comparison" on a **Landscape**
  page (columns below).
- **5. Recommendations.** `R1.` to `R3.`
- **References.** `[1]` to `[3]`, all fictional standards or manuals, such as
  "[1] Larkspur Valley Utility, *Pump Station Design Manual*, 4th ed., 2024."

```text
Option	Description	Capital cost (USD k)	Annual energy (MWh)	Life (yr)	Risk	NPV 25 yr (USD k)
A	Refurbish existing pumps	180	412	12	Medium	1,940
B	Replace with right-sized pumps	320	298	25	Low	1,610
C	Replace and add VSDs	395	251	25	Low	1,575
D	Do minimum	40	455	5	High	2,310
```

### 4.3 Essay: "On the Measure of a Line"

A short fictional essay about why line length matters. It is self-referential
and safe to show.

- Title, Subtitle ("What a ruler can tell you about reading"), Meta ("By
  A. N. Writer · December 2026").
- Lead and Body ×3. Callout as a pull quote ("Sixty-six characters is not a
  rule. It is a memory of the hand.").
- Heading "The eye's return" → Lead → Body ×2 → Quote (a fictional quotation)
  → Lead.
- Break (`* * *`).
- Heading "Measure on screens" → Lead → Body. `Finding` (an italic aside) →
  Body.
- Footnote ×2 at the end, as endnotes.

### 4.4 Notes: "Design review — week 51"

- Title, Subtitle ("Pump Station P-3 renewal"), Meta (date, attendees by
  role: "Lead engineer, Client PM, Electrical reviewer").
- **1. Status.** Point ×3, Detail ×2.
- **2. Option comparison.** 2.1 Energy. 2.2 Risk, with Points. `Table 1:`
  is a small 3×4 portrait table pasted from a spreadsheet.
- Heading3 "Decisions" → Decision ×2.
- Heading3 "Actions" → Action ×3 ("Confirm VSD lead time with supplier —
  Electrical reviewer, 8 Jan").
- Finding: "Option C remains preferred on 25-year cost."
- Code: `angstrom numbers notes.omakase`

### 4.5 Storyline (≈ 2 minutes)

This storyline shows the typesetting primitives. It slots into PLAN §7
segments 2–3. The problem statement and the Nexus segment are unchanged.

| Time | On screen | Primitive shown | Line to say |
| --- | --- | --- | --- |
| 0:00–0:15 | A blank A4 sheet, proposal template. Type the Kicker. Enter → Title. Enter → Subtitle. Enter → Meta. | `next` writing flow; template owns style | "I never pick a style. Enter knows what comes next." |
| 0:15–0:35 | Add three Headings with a Heading2 under the second. Drag "Programme and fees" above "Scope of work". Every number changes: `2.` → `3.`, `2.1.` → `3.1.` | Derived multi-level markers, recount on move | "Numbers are derived, never typed, so they can't go stale." |
| 0:35–0:55 | Paste the schedule TSV. It is typeset instantly. Press `Alt+P`: the table moves to its own **Landscape** sheet and the prose stays portrait. Add ScheduleCaption, which shows "Schedule 1:". | Clipboard → table; named landscape page; independent counter | "A real landscape page in the middle of a portrait report." |
| 0:55–1:20 | Open Typesetting. Type `Finding` + Tab (block scaffold), `fw600` Tab, `c#0f4c55` Tab, `pl18` Tab, `marker "Finding 1:"`, `next body` Tab. Apply. Mark two paragraphs as Finding. They show "Finding 1:" and "Finding 2:", and the sheet reflows live with the timing pill visible. | Live rule edit + Tab assist; new counter; sub-millisecond reflow | "The template is a live, strict language. A typo is caught as I type." Optionally type `colro` to show "Try color." |
| 1:20–1:40 | Swap the template to **Engineering report**: navy, denser, and Finding turns rust. Swap to **Essay**: centred serif title, indented paragraphs, and Finding becomes an italic aside with no number. Swap to **Notes**. | Template swap over a shared role contract | "Same words. Four publications." |
| 1:40–1:55 | Swap back to Proposal. `Ctrl+P` → PDF preview. Scroll to the landscape page and show the page breaks match the screen. | Print fidelity | "What you see is the PDF, break for break." |

**Requirements this storyline puts on the build.**

- **Swap-safe roles.** Every role in the demo document must exist in all
  four templates, or the swap at 1:20 fails validation. The proposal extras
  `Kicker`, `Deliverable`, `ScheduleCaption` and `Signature` break this. Do
  one of the following:
  - Add the four extras to the other templates.
  - Make the swap fall back to `Body` with a notice (G13).
  - Simplest for the demo: write the demo document with the 15 core roles
    only. Use a `TableCaption` instead of `ScheduleCaption`, a `Point`
    instead of a `Deliverable`, and a `Meta` instead of the `Kicker`.
- **Rule-edit segment.** The segment at 0:55 creates `Finding` live, so start
  the demo from a copy of `proposal.template` with the `Finding` rule
  deleted. Once the rule is written, the swaps work, because the other three
  templates already define `Finding`.

---

## 5. Grammar and feature gaps

Discovered while writing and verifying the templates above. The IDs are
referenced throughout this note.

| ID | Gap | Evidence | Recommendation | Priority |
| --- | --- | --- | --- | --- |
| G1 | `next` doubles as keep-with-next (TYPESETTING.md), and keep and widow control do not exist yet in `flow.rs` | Captions need "keep with the table **below**", while figure captions belong to the figure **above** | **Done.** `keep: next \| previous \| together \| none` (words combine, like Word's independent flags: `next` = `keepNext`, `together` = `keepLines`, `previous` = `keepNext` on the block before). Unset, headings keep `next together`, table captions `next`, figure captions `previous`. `flow::WIDOW_LINES` = 2 (`widowControl`). The web shell splits paragraphs between lines. | Done |
| G2 | No table presentation in templates | TYPESETTING.md first test | **Fixed.** `Table` rule family (§2.2); `freeze.rows` repeat as header rows on continuation pages under a "(continued)" label from the rule's `continued` setting. Tables split between rows, never inside a merged cell or leaving a single row behind. | Done |
| G3 | No page numbers | — | **Fixed.** `folio` and `folio-position` on `Page` rules; `Page 1 { folio: none; }` suppresses the cover. The folio is derived from the page index, never stored. | Done |
| G4 | No running header or footer | — | Header and footer slots fed by the current text of a role | P1 |
| G5 | **Counter parent inferred from the digit path only, ignoring prefix text and depending on template order** | Verified at `0e10548`: with `Caption { marker: "Table 1:"; }` placed **before** `Heading { marker: "1."; }`, `Sub { marker: "1.1."; }` links to `Caption`. The sequence Heading, Caption, Sub, Heading, Sub numbers as `1.`, `Table 1:`, `1.1.`, `2.`, **`1.2.`** (should be `2.1.`). | **Fixed.** `markers::counter_parent` ranks candidates: same prefix, then a bare section number, then other labels; within a tier, a parent whose text after the digits starts with the child's separator. Template order only settles identical candidates. Regression tests: `caption_declared_before_heading_does_not_capture_sub_numbering`, `per_chapter_labels_count_within_the_bare_section_number`. An explicit `within:` remains possible later work. | Done |
| G6 | No marker gap or hanging-marker control | List alignment relies on `padding-left` + negative `text-indent`, which assumes an inline marker and a single-width glyph. `9.` and `10.` headings shift text. | `marker-gap`, `marker-position: hanging` | P1 |
| G7 | Margins fixed at 24 mm. `Body` padding is inherited by every role, including table-cell paragraphs. | The report measure is ≈ 80+ characters. Narrowing it through `Body` padding would squeeze cells. | `Page { margin… }`, plus a `Cell` role default for table paragraphs | P1 |
| G8 | Numbered lists cannot restart locally | A `"1)"` step list counts across the whole document. Only `within` a `1.` heading restarts it, and then it prints as `2.1`. | `restart: <Role>` or list membership per TYPESETTING.md | P2 |
| G9 | Only arabic counters | Any digit except a standalone `1` is rejected. Letters in a marker are literal (`"A."` renders `A.` on every paragraph). | Counter formats with a placeholder that cannot collide with literal text | P2 |
| G10 | The marker cannot be styled apart from its paragraph, and there is no small caps or `font-variant-numeric` | Wanted: a bold `Table 1:` label with a regular description, and IEEE `TABLE I` in small caps | **Numerals fixed.** `font-variant-numeric` on styles and on `Table`. Still open: `smcp`/`font-feature` and a styled marker (`marker-weight`/`marker-color`/`marker-role`). | P0 numerals done; P2 open |
| G11 | No comments in templates | `/* c */ Body {}` fails with "expected a named block". Starter templates cannot carry their own rationale. | Skip `/* … */` in the parser. Preserve comments for round-trip display in the rule editor. | P2 |
| G12 | No hyphenation control | Justified essay text without hyphenation produces rivers | `hyphens` per role + document `lang`. The web shell emits `lang` on the sheet. | P1 |
| G13 | Template swap fails if any role is missing | Document validation requires `role` ∈ template | Adopt the core role contract (§3.1). Make the swap op map unknown roles to `Body` (or to a declared `fallback:`) and report the mapping. Alias `Subheading` → `Heading2`. | P0 for demo |
| G14 | No bundled italic sans or monospace | `web/fonts` has no Source Sans 3 Italic and no mono | Bundle Source Sans 3 Italic and Source Code Pro (OFL), or ban `font-style: italic` on sans roles in `draft` diagnostics | P1 |
| G15 | Bundled faces only cover 400/600, which is enforced | Fine for now. Keep the grammar and the fonts in lockstep. | Derive the allowed weights from the bundled faces | P2 |
| G16 | Markers outside the bundled glyph set fall back silently | `⁂`, `◦`, `▪`, `‣` are missing from the serif | `draft::check` warns when a marker glyph is not in the bundled cmap for the role's family | P2 |
| G17 | Inline sup/sub missing | Mark kinds are bold, italic and underline only | Add `sup` and `sub` mark kinds, mapped to OpenType `sups`/`subs` | P1 |

**Suggested order for the build window.** G13 (template swap for the demo)
→ G5 (regression test + fix, small) → G1 (keep-with-next in `flow.rs`) →
G2 + G10 numerals (table styling with tabular figures) → G3 (page numbers).
Everything else can wait until after the event.

---

## 6. Publication-grade checklist

Use this before recording the demo or tagging a template.

- [ ] Body text is 10.5–12 pt with leading of 1.35–1.5, and the measure is
      under about 85 characters (under about 70 when justified).
- [ ] No more than three heading levels. Space above each heading is greater
      than the space below it.
- [ ] Headings, captions and the first table row never sit alone at the foot
      of a page.
- [ ] Captions: tables above, figures below, independent counters, 1–2 pt
      smaller than body.
- [ ] Tables have no vertical rules and no full grid. Headers are in the
      sans. Numbers are right-aligned with tabular figures. Units are in
      headers. The header row repeats.
- [ ] A landscape page is used only for wide content, and the caption is on
      the same page.
- [ ] Only real italics and semibold appear (nothing synthesised), and every
      marker glyph is covered by the bundled fonts.
- [ ] Every text colour is at least 4.5:1 and body text is at least 12:1.
      Meaning never depends on colour alone.
- [ ] Use typographic characters: curly quotes, en dash for ranges, `×`, `−`,
      `m³`, and a narrow no-break space between a number and its unit.
- [ ] Screen page breaks equal PDF page breaks. The PDF has a title, a
      language, and semantic headings and tables.
- [ ] All demo content is fictional.

---

## 7. Sources

- Robert Bringhurst, *The Elements of Typographic Style*, 4th ed. (Hartley &
  Marks, 2012). Measure, leading, paragraph indents, headings, tables, page
  proportions.
- Matthew Butterick, *Practical Typography* (practicaltypography.com).
  Point size, line length, line spacing, caps and letter-spacing,
  underlining, tables, font pairing.
- *The Chicago Manual of Style*, 17th–18th ed., chapter on tables and
  illustrations. Caption placement, table structure, units, broadside
  (landscape) tables.
- IEEE Editorial Style Manual and IEEE conference and transactions
  templates. Table and figure caption conventions, numbered references.
- ISO 2145, *Documentation — Numbering of divisions and subdivisions in
  written documents*.
- Simon Fear, `booktabs` package documentation. Rules on formal tables.
- W3C, WCAG 2.2, Success Criterion 1.4.3 (contrast minimum) and the
  relative-luminance definition.
- W3C, *CSS Paged Media Module Level 3*, and *CSS Fonts Module Level 4*
  (`font-variant-numeric`, `font-feature-settings`).
- Project references: `README.md`, `RULES.md`, the omakase-v3 PLAN §§3, 5.3,
  5.4, 5.6, 7, and TYPESETTING.md (read-only behavioural spec).
