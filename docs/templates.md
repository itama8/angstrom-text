# Starter Templates

Angstrom Text ships **25 starter templates**. All of them share a **15-role core contract** (`Title`, `Subtitle`, `Meta`, `Heading`, `Heading2`, `Heading3`, `Body`, `Point`, `Callout`, `Finding`, `Quote`, `Caption`, `TableCaption`, `FigureCaption`, `Note`). Switch templates at any time and the whole document restyles — fonts, scale, rhythm, numbering, and table rules — without touching a word. Roles and named pages are kept when you switch: a role missing from the target template renders with `Body` and returns to its own styling when you switch back.

Every template can be edited in place. Modified starter templates gain a **compare / reset** button in the template menu; resetting the library copy does not alter documents already using an earlier copy. The template library is shared across devices under `--workspace`, and kept in the browser otherwise.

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

For the rule grammar these templates are written in, see [format.md](format.md) and the template grammar in [skills/angstrom/TEMPLATE-GRAMMAR.md](../skills/angstrom/TEMPLATE-GRAMMAR.md).
