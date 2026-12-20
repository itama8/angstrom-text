# Angstrom Template Grammar and Starter Library

Reference for writing `.template` files and choosing among the 25 built-in templates in `templates/`.

## Rule blocks

A `.template` file is a sequence of CSS-like rule blocks. Comments (`/* ... */`), `{` or `}` inside values, `!`, and `var(` are rejected. Every template must define a `Body` rule.

### 1. Page rules (`Page`, `Page <N>`, `Page <Name>`)

```text
Page {
  size: A4;
  orientation: portrait;
  folio: "Page 1 of 1";
  folio-position: bottom-center;
}
Page 1 { folio: none; }
Page Landscape { orientation: landscape; folio: "Page 1 of 1"; folio-position: bottom-right; }
Page Portrait { size: A4; orientation: portrait; folio: "Page 1 of 1"; folio-position: bottom-center; }
```

- `size`: `A3`, `A4`, `A5`, `Letter`, `Legal`. Margins are fixed at 24 mm (`64th-px` snapped).
- `orientation`: `portrait` or `landscape`.
- `folio`: `none` or a quoted string with up to two standalone `1` tokens (first = page number, second = total pages). Examples: `"1"`, `"Page 1 of 1"`, `"— 1 —"`.
- `folio-position`: `top-left`, `top-center`, `top-right`, `bottom-left`, `bottom-center`, `bottom-right`.
- **Scopes:** `Page` sets defaults. `Page <N>` applies from page `N` onward (`Page 1 { folio: none; }` suppresses cover folio). `Page <Name>` is referenced by block `page` fields and persists forward until another named page is assigned.

### 2. Style rules and single-level `Body` inheritance

Every named style rule inherits all unset visual properties directly from `Body` in one flat hop (no multi-level cascade).

**17 visual properties:**

| Property | Accepted values | Notes |
| --- | --- | --- |
| `font-family` | Font stack string | Bundled OFL faces: `"Source Serif 4", serif` and `"Source Sans 3", sans-serif`; monospace stack allowed for code. |
| `font-size` | Positive `pt` | Print prose: `10–12pt`. |
| `font-weight` | `400` or `600` | Only bundled weights are valid. |
| `font-style` | `normal` or `italic` | Keep `italic` on `Source Serif 4` only (`Source Sans 3` has no italic face). |
| `line-height` | Unitless positive float | Scales with `font-size`: `1.4–1.55` prose, `1.08–1.28` display. |
| `letter-spacing` | Finite `em` | Negative on display (`-0.02em`), positive on uppercase labels (`0.08–0.14em`), `0` on prose. |
| `word-spacing` | Finite `pt` | Dropped on DOCX export with a warning. |
| `color` | Hex `#rgb` or `#rrggbb` | Target WCAG AA (`>= 4.5:1` on white; body `>= 12:1`). |
| `text-align` | `left`, `center`, `right`, `justify` | Use `justify` only on narrowed measures (~65 chars). |
| `text-indent` | Finite `pt` | Positive for book prose; negative with `padding-left` for hanging bullets/quotes. |
| `text-transform` | `uppercase`, `capitalize`, `lowercase`, `none` | Pair `uppercase` with positive `letter-spacing`. |
| `text-decoration` | `underline`, `line-through`, `none` | Avoid `underline` for emphasis. |
| `font-variant-numeric` | `normal`, or non-conflicting combo of `lining-nums`/`oldstyle-nums`, `tabular-nums`/`proportional-nums`, `slashed-zero` | Prose: `oldstyle-nums proportional-nums`. Tables: `lining-nums tabular-nums`. |
| `padding-top`, `padding-bottom` | Non-negative `pt` | Additive (never collapse). `padding-top` drops automatically on the first block of every page. |
| `padding-left`, `padding-right` | Non-negative `pt` | Keep `0pt` on `Body` when using full-width tables. |

**3 flow and behavior properties (not inherited from `Body`):**

- `next: <Role>;`: Role created on Enter (defaults to self). Must name an existing rule in the template.
- `marker: "<first>";`: Derived numbering or static glyph. Write only the **first** value in quotes. Any ASCII digit other than a standalone `1` fails parse. Static strings with no digits (`"•"`, `"–"`, `"☐"`, `"→"`, `"* * *"`) repeat unchanged. Nested markers (`"1.1."`, `"1.1.1."`, `"Table 1.1:"`) bind to their parent by shape (same prefix -> bare section counter -> separator match), independent of rule order, and reset automatically when the parent increments.
- `keep: <flags>;`: `none`, or any combination of `next`, `previous`, and `together`. Omitted defaults: headings and titles get `next together`, table captions get `next`, figure captions get `previous`, and all paragraphs keep a fixed 2-line widow/orphan floor.

### 3. Single `Table` rule

One `Table` rule styles every table in the document (booktabs horizontal rules only, no vertical gridlines):

| Property | Default | Accepted values |
| --- | --- | --- |
| `font-family`, `font-size`, `line-height`, `color` | Cell role | Standard visual property syntax. |
| `font-variant-numeric` | `lining-nums tabular-nums` | OpenType numeral keywords. |
| `header-font-weight` | `600` | `400` or `600`. |
| `header-color` | Cell color | Hex color. |
| `header-fill` | `none` | `none` or hex color. |
| `rule-top` / `rule-bottom` | `1pt #4b5563` | `none` or `<width>pt [#hex]`. |
| `rule-header` | `0.5pt #4b5563` | `none` or `<width>pt [#hex]`. |
| `rule-rows` | `0.25pt #d1d5db` | `none` or `<width>pt [#hex]`. |
| `cell-padding-x` / `cell-padding-y` | `6pt` / `3pt` | Non-negative `pt`. |
| `numeric-align` | `right` | `right` or `left` (right-aligns pure numeric cells). |
| `width` | `full` | `full` or `auto`. |
| `continued` | `"(continued)"` | Quoted text or `none` (omitted in DOCX export). |

## Shared 15-role core contract and 25 starter templates

All 25 files in `templates/` implement the 15-role core contract: `Title`, `Subtitle`, `Meta`, `Heading`, `Heading2`, `Heading3`, `Body`, `Point`, `Callout`, `Finding`, `Quote`, `Caption`, `TableCaption`, `FigureCaption`, `Note` (plus `Page Landscape`). Documents restricted to these roles swap across all 25 templates with `angstrom template --strict` exit 0.

| Category | Templates in `templates/` |
| --- | --- |
| Reports & Proposals | `proposal.template`, `engineering-report.template`, `policy-brief.template`, `lab-report.template`, `grant-application.template` |
| Editorial & Academic | `essay.template`, `apa-paper.template`, `mla-paper.template`, `ieee-paper.template`, `thesis-chapter.template`, `newsletter.template` |
| Technical & Operations | `software-doc.template`, `sop.template`, `notes.template`, `meeting-minutes.template`, `memo.template` |
| Business & Correspondence | `formal-letter.template`, `din-5008-letter.template`, `invoice.template`, `press-release.template`, `resume.template` |
| Education & Everyday | `exam-paper.template`, `assignment.template`, `recipe.template`, `planner.template` |

Inspect any starter template directly before using domain-specific extra roles (`Kicker`, `Deliverable`, `Lead`, `Break`, `Step`, `Warning`, `Code`, `Action`, `Decision`, `Total`, `Reference`, `Footnote`).
