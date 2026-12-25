# Document Standards & Conventions — A Working Wiki

*Compiled December 2026 for Angstrom Text template design.*

This wiki maps the document formats that large groups of people produce in
standardized ways, the authorities that define them, and the typographic and
structural conventions each one carries. It is written to be **actionable**:
every domain ends with a template blueprint in Angstrom's grammar and a list of
what the current engine cannot yet express.

**Evidence labels** used throughout:

- **Standard** — codified in a named standard, style manual, or official
  template (e.g. APA 7, IEEE conference template, DIN 5008, 37 CFR 1.52).
- **Official guidance** — published by a government or agency but advisory
  (e.g. Federal Plain Language Guidelines, GOV.UK style, NIH/NSF instructions).
- **Common practice** — widely observed convention with no single authority.
- **Platform** — one platform's house style (Medium, Substack, GitHub).

Where a numeric spec is labelled *common practice*, treat it as a default to
start from, not a compliance rule. Standards change; re-check before claiming
compliance in a template name.

---

## 0. Executive summary

1. **Standards constrain surprisingly few levers.** Almost every document
   standard specifies: paper size, margins, one body face and size, line
   spacing, a heading hierarchy, numbering/citation scheme, caption placement,
   and front-matter order. Everything else (colour, display faces, tracking)
   is house style.
2. **There are two dominant typographic families in standards:**
   - **Serif, print-first, formal:** Times New Roman 12 pt (or 10–14 pt) —
     academic papers, theses, legal filings, medical manuscripts, patents,
     technical reports. Georgia and Cambria appear as alternatives.
   - **Sans, screen/accessibility-first:** Arial/Helvetica 11–12 pt (or larger)
     — government documents, letters, plain-language and accessible documents,
     exams, resumes, modern software docs.
   - A third, smaller group: **monospace** for code and RFC diagrams, and
     **display/editorial** faces for online writing (Charter, Spectral, Georgia).
3. **Angstrom bundles only Source Serif 4 (4 faces) and Source Sans 3
   (2 faces, no italic).** Every standard can be *approximated* with these two
   families, but not *reproduced*. See §4 for an equivalence map and a short
   list of OFL faces worth bundling if fidelity matters (italic sans,
   monospace).
4. **Current engine limits shape what is buildable today** (details in §5):
   fixed 24 mm margins, no columns, no footnotes, no running headers beyond a
   folio, no tables of contents, no page-number restart or
   roman numerals, no hyperlinks, no superscript/subscript, no bundled
   monospace. Templates that depend on those conventions need role-based
   workarounds or engine work.
5. **Day-0 template opportunity.** The four starter templates cover generic
   proposal, report, essay, and notes. The highest-value gaps for real users
   are in §6: **formal letter (US block + DIN 5008), memo, academic paper
   (APA/MLA), exam/question paper, software doc/reference, resume, meeting
   minutes, invoice, SOP/checklist, and press release.** A ranked shortlist
   with build specs is in §6.

---

## 1. Quick-reference matrix

| Domain | Flagship formats | Authority / standard | Paper | Body type (spec) | Spacing | Margins | Signature structure | Angstrom readiness |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Technical & government | Consulting report, policy brief, specification, EIA, tender response | Agency style guides; MIL-STD-961E; ISO/IEC/IEEE 29148; plain-language guidance | A4 (intl) / Letter (US) | Times New Roman 11–12 or Arial 11–12 | 1.15–1.5 | 2.5 cm / 1 in | Numbered sections, exec summary, findings/recommendations, appendices | **High** (existing report template close) |
| Software docs | README, how-to, API reference, ADR, RFC, changelog, runbook | Diátaxis; Google & Microsoft style guides; RFC 7322/7991; Keep a Changelog; SemVer | Screen-first, A4/Letter for PDF | Sans (Segoe UI, Roboto, system); monospace for code | 1.4–1.6 | n/a | Task-oriented headings, code blocks, callouts, numbered steps | **Medium** (no monospace, no links/code styling beyond role) |
| Online writing | Blog, newsletter, essay, article, op-ed, case study | Platform house styles; Butterick's *Practical Typography* | Screen-first | Serif body (Charter, Georgia, Spectral) or sans (Inter) | 1.2–1.45 (120–145%) | 45–90 chars/line | Title, deck, byline/date, subheads, pull quotes, footnotes/endnotes | **High** (essay template close) |
| Formal communication | Business letter, DIN 5008 letter, memo, letterhead, cover letter | DIN 5008; US business-letter conventions; GOV.UK; NF Z 10-011 | A4 / Letter | Arial 11–12 or Times New Roman 11–12 | 1.15–1.5 | DIN: left 2.5 cm, right ≥1 cm; US: 1 in | Sender/date/recipient, subject, salutation, body, closing, signature, enclosures | **Medium** (needs role tricks for address blocks, no margin control) |
| Personal | Lists, notes, checklists, applications, journal, itinerary | None (habits + platform defaults) | Any | System sans/serif | 1.3–1.5 | n/a | Short lines, checkboxes, dates, single column | **High** (notes template close) |
| Academic | Paper, assignment, exam, question paper, thesis, lab report | APA 7; MLA 9; Chicago/Turabian 17; IEEE; ACM; LNCS; Harvard; OSCOLA; AMA; Vancouver | Letter (US) / A4 (intl) | Times New Roman 12 (or APA alternatives); IEEE 10 | Double (papers); single (IEEE/LNCS) | 1 in (thesis binding: 1.5 in left) | Title page, abstract, numbered headings, captions, references | **Medium** (no footnotes, headers, TOC, roman folios, columns) |
| Other standardized | Resume, legal brief, invoice, SOAP note, lab notebook, SDS, press release, grant, patent, minutes | Court local rules; EN 16931; GHS/OSHA; NIH/NSF; USPTO 37 CFR 1.52 | Letter / A4 | Varies by spec | Varies | Varies | Fixed section order and metadata blocks | **Medium–High** (mostly role + marker driven) |

---

## 2. Domain chapters

### A. Technical, consulting, contractor & government documents

**Who produces these:** consultancies, engineering firms, contractors, public
agencies, NGOs, auditors, grant-funded teams. They are usually written in
Word/Google Docs and reviewed by non-designers, so conventions favour
predictability over flair.

**Authorities and reference points**

- **Plain-language guidance** — US *Federal Plain Language Guidelines*;
  UK GOV.UK content design; Australian Government Style Manual. All push
  short sentences, active voice, clear headings, and accessible formatting.
- **Defence / government specifications** — **MIL-STD-961E** (Defense and
  Program-Unique Specifications: format and content; Change 4, 2020) fixes the
  section order for specifications (scope, applicable documents,
  requirements, verification, packaging, notes) and uses numbered paragraphs.
- **Requirements engineering** — **ISO/IEC/IEEE 29148** (requirements
  engineering) informs structure for requirements specs, SRS/SyRS documents,
  and traceability tables.
- **Document control** — ISO 9001 §7.5 (documented information) and ISO 19011
  (auditing) drive revision blocks, approval tables, and controlled-copy
  footers in quality-management documents.
- **Procurement** — tender/RFP responses follow the buyer's response schedule
  (compliance matrix, method statements, CVs, pricing tables) more than a
  single international standard.
- **GHS / OSHA** — chemical safety data sheets are a separate standardized
  genre (see §2.G).

**Document catalogue**

| Document | Purpose | Signature conventions |
| --- | --- | --- |
| Engagement / consulting report | Deliver findings and recommendations to a client | Cover + title block, executive summary, numbered sections, findings (often numbered `F1`, `R1`), appendices, confidentiality/revision block |
| Policy brief / white paper | Argue a position for decision-makers | 1–8 pages, executive summary/“key messages”, problem–evidence–options–recommendation, short reference list |
| Government guideline / standard | Instruct practitioners | Scope, definitions, numbered clauses, “must/should/may” (RFC-2119-like), annexes, revision history |
| Technical specification / SRS | State testable requirements | Numbered requirement IDs (`REQ-001`), normative language, verification method per requirement, traceability matrix |
| Feasibility study / business case | Justify investment | Options analysis, cost–benefit tables, risk register, recommendation |
| EIA / planning statement | Regulatory disclosure | Fixed statutory headings, baseline/impact/mitigation tables, appendices of data |
| Tender / RFP response | Win a contract | Compliance matrix mapped to buyer requirements, methodology, team CVs, references, pricing schedule |
| Audit / inspection report | Evidence against a standard | Scope, criteria, findings with clause references, non-conformities, corrective actions |
| SOP / work instruction | Make a task repeatable | Purpose, scope, responsibilities, numbered steps, records/forms, revision table |
| Incident / postmortem report | Explain failure and prevention | Timeline, impact, root cause, contributing factors, corrective actions with owners/dates |
| Annual / impact report | Public accountability | Chair's letter, highlights, financial summary, programme sections, donor/partner lists |
| Patent application (USPTO) | Secure invention rights | Title, cross-reference, field/background, summary, drawings, detailed description, claims, abstract; numbered paragraphs (`[0001]`) |

**Typography and page**

- **Paper:** A4 outside North America; US Letter for US federal/state
  documents. Reports often use A4 even at multinationals.
- **Body font:** **Standard/common practice:** Times New Roman 11–12 pt or
  Arial/Helvetica 11–12 pt. Government plain-language and accessibility
  guidance leans sans-serif (Arial, Verdana, Calibri, Helvetica) at ≥12 pt;
  many technical reports and specifications remain serif for print density.
- **Headings:** Bold sans (Arial/Helvetica) over serif body is the classic
  consultancy pairing; fully sans is increasingly common for digital-first
  reports.
- **Line spacing:** 1.15–1.5; single-spaced tables and captions. Long reports
  often use 1.3–1.4 for readability.
- **Margins:** 2.5 cm / 1 in all round; some agencies require 2 cm.
- **Folios:** “Page X of Y” bottom-centre or “X” top-right; cover pages
  usually suppress folios.
- **Colour:** Restrained accent colour (one primary, one accent) plus
  semantic callout colours; print-safe contrast.

**Structure and numbering**

- Numbered headings (`1.`, `1.1.`, `1.1.1.`) are the norm in specs and
  reports; policy briefs often use unnumbered bold headings.
- Executive summary always precedes the body and is written last.
- Findings and recommendations are frequently *derived* lists (`Finding 1:`,
  `R1.`, `D1` deliverables) — Angstrom's marker system is unusually good at
  this.
- Appendices lettered `A`, `B`, `C`; figures and tables numbered by chapter
  (`Table 3.1`) in long reports or sequentially (`Table 1`) in short ones.
- Tables are booktabs-style (top/header/bottom rules, light row rules, no
  vertical lines); numeric columns right-aligned with tabular figures.
- Revision/version block on the cover or footer: version, date, author,
  approver, status (Draft/Final/Approved).

**Angstrom blueprint**

```text
Page { size: A4; folio: "Page 1 of 1"; folio-position: bottom-center; }
Page Landscape { orientation: landscape; }
Title / Subtitle / Meta            # cover block
Heading { marker: "1."; }          # 1.
Heading2 { marker: "1.1."; }       # 1.1.
Heading3 { marker: "1.1.1."; }
Body                                # Source Serif 4, 11pt, 1.4
Point { marker: "•"; }              # bullets
Finding { marker: "Finding 1:"; }
Recommendation { marker: "R1."; }
Callout / Quote / Note
TableCaption { marker: "Table 1:"; keep: next; }
FigureCaption { marker: "Figure 1:"; keep: previous; }
Reference { marker: "[1]"; }
Table { ...booktabs rules, tabular nums, continued: "(continued)"; }
```

Existing `templates/engineering-report.template` already implements this
almost completely. The main missing piece for government work is a
**memo/brief** variant and a **specification** variant with clause-style
numbering (`4.2.1`).

---

### B. Software documentation

**Who produces these:** product/engineering teams, developer advocates,
technical writers, open-source maintainers. Almost all are Markdown in a repo
or a docs site (Read the Docs, Docusaurus, Mintlify, MDN, Microsoft Learn,
Google Developers), not print PDFs — but printable PDFs exist for API
references, architecture docs, and release packs.

**Authorities and reference points**

- **Diátaxis** — the dominant content model: four documentation kinds —
  **tutorials** (learning-oriented), **how-to guides** (task-oriented),
  **reference** (information-oriented), **explanation** (understanding-oriented).
  Mixing them is considered a design smell.
- **Google developer documentation style guide** — voice/tone, formatting,
  code samples, UI elements, accessibility.
- **Microsoft Writing Style Guide** — modern, bias-free, UI/code conventions.
- **Apple Human Interface Guidelines / Apple Style Guide** — San Francisco as
  the system face; title case and terminology rules.
- **IETF RFCs** — RFC 7322 (RFC Style Guide) and the RFCXML v3 format
  (RFC 7991); the canonical RFC layout is single-column text with monospace
  diagrams, numbered sections (`1.`, `1.1.`), and “MUST/SHOULD/MAY”
  normative keywords defined in RFC 2119.
- **Conventions**: Keep a Changelog (changelogs), Semantic Versioning
  (`MAJOR.MINOR.PATCH`), Architecture Decision Records (ADR: Context,
  Decision, Consequences, Status), C4 model for architecture diagrams,
  Google's design-doc practice.
- **Docs-as-code** conventions: one sentence per line in source, fenced code
  blocks with language tags, sentence-case headings, numbered steps for
  procedures, `Note`/`Warning`/`Tip` callouts.

**Document catalogue**

| Document | Purpose | Signature conventions |
| --- | --- | --- |
| README | Orient a newcomer in 2 minutes | Project name, one-line description, badges, install/quickstart, usage, links to full docs, licence/contributing |
| Quickstart / tutorial | Teach by doing | One happy path, numbered steps, copy-pasteable code, expected output, next step |
| How-to guide | Solve one task | Goal-stated title (“How to rotate an API key”), prerequisites, numbered steps, verification |
| Reference / API docs | Look up exact facts | Generated or hand-written; every endpoint/parameter/flag/type; consistent entry schema; examples |
| Explanation / concept doc | Build understanding | Narrative, diagrams, trade-offs, alternatives, no step-by-step instructions |
| ADR | Record a decision | Title, status, context, decision, consequences, date |
| RFC / design doc | Propose a change for review | Metadata header (author, status, date), motivation, guide-level and reference-level explanation, drawbacks, alternatives, unresolved questions |
| Changelog | Record user-visible changes | Grouped by version and date under Added / Changed / Deprecated / Removed / Fixed / Security |
| Release notes | Announce a release | Highlights, breaking changes, upgrade steps, known issues |
| Runbook | Operate a service under stress | Trigger, preconditions, step-by-step with exact commands, rollback, escalation, verification |
| Postmortem | Learn from an incident | Summary, impact, timeline (UTC), root cause, what went well/badly, action items with owners |
| Contributing guide / CoC | Define collaboration rules | Setup, branch/PR/commit conventions, review expectations, code of conduct link |
| Help-centre article | Answer an end-user question | Task-first title, short answer, numbered steps, screenshots, troubleshooting, related links |
| Man page | CLI reference on Unix | NAME, SYNOPSIS, DESCRIPTION, OPTIONS, EXAMPLES, FILES, EXIT STATUS, SEE ALSO (groff conventions) |
| Status page update | Communicate outage | Status, affected services, timeline of updates, ETA, workaround |

**Typography and page**

- **Screen-first:** system UI stacks are the norm (San Francisco, Segoe UI,
  Roboto, Inter, `system-ui`); docs sites frequently use Source Sans/Source
  Serif (Python docs use Source Sans Pro / Source Code Pro; Read the Docs
  themes use Lato/Roboto).
- **Code:** true monospace with clear `0/O` and `1/l/I` distinction — Source
  Code Pro, JetBrains Mono, IBM Plex Mono, Fira Code, Consolas, Menlo, or
  `ui-monospace`. Code is 85–90% of body size, on a subtle background tint.
- **Body size:** 16 px on screen (~12 pt print); line height 1.5–1.6.
- **Measure:** 60–80 characters for prose columns; wider for reference tables.
- **Headings:** sentence case, hierarchy by size and weight rather than
  colour; anchor links on hover.
- **Inline code:** monospace on a light grey background; UI labels in bold;
  file paths and flags in code style.

**Structure and numbering**

- Sections are usually numbered only in RFCs/design docs (`1.`, `1.1.`);
  modern docs sites use unnumbered sentence-case headings.
- Numbered lists for procedures; bullets for options; tables for parameters
  (name, type, default, description).
- Admonitions/callouts for notes, warnings, tips, important.
- Versioned docs; changelogs reverse-chronological; “last updated” metadata.
- Cross-references are hyperlinks, not page numbers.

**Angstrom blueprint**

```text
Page { size: A4; folio: "Page 1 of 1"; folio-position: bottom-center; }
Title / Subtitle / Meta            # product, version, date
Heading { marker: ""; }            # unnumbered, sentence case (omit marker)
Heading2 / Heading3
Body                               # Source Sans 3, 10.5–11pt, 1.55
Code                               # monospace role (system fallback today)
Callout / Note                     # Note / Warning / Tip variants
Point { marker: "•"; }             # options
Step { marker: "1."; }             # procedures
TableCaption / FigureCaption
Reference { marker: "[1]"; }
Table { ... minimal rules, tabular nums }
```

**Gaps:** no bundled monospace, no inline code marks, no hyperlinks, no code
blocks that preserve whitespace/line breaks (paragraphs are single lines), no
images/diagrams, no callout icons, no two-column reference tables. A
“Software Doc” template today is a *printable* doc skeleton, not a docs-site
replacement.

---

### C. Online writing (blogs, essays, articles, newsletters)

**Who produces these:** independent writers, publications, marketing/content
teams, academics writing public-facing essays. There is no enforcement body;
conventions come from platform house styles and editorial craft.

**Authorities and reference points**

- **Butterick's *Practical Typography*** — the most-cited numeric defaults:
  body 10–12 pt print / 15–25 px screen, line spacing 120–145%, line length
  45–90 characters (ideally ~66), one space after periods, curly quotes.
- **Platform house styles:** Medium (Charter for stories, Inter/system for
  UI); Substack (Spectral for body, Georgia/system fallbacks); Ghost and
  WordPress themes vary widely; most modern sites use a serif body + sans UI
  pairing.
- **AP Stylebook** — news articles, press releases, dates/numbers/abbreviations.
- **Editorial conventions:** headline + deck/standfirst, byline + date,
  subheads every 300–500 words, short paragraphs (1–3 sentences), pull quotes,
  captions, author bio, related links, footnotes/endnotes for citations.
- **SEO/accessibility:** semantic heading order (`h1` → `h2` → `h3`), alt text,
  descriptive link text, meta description; WCAG 2.2 contrast and text spacing.

**Document catalogue**

| Document | Purpose | Signature conventions |
| --- | --- | --- |
| Blog post | Share insight or tutorial | Catchy title, intro hook, scannable subheads, short paragraphs, conclusion + CTA |
| Newsletter issue | Regular subscriber value | Subject/preheader (email), issue number/date, personal intro, 1 lead story or 3–5 curated items, sign-off |
| Long-form essay / feature | Argue or explore a theme | Title, deck, byline, narrative arc, subheads or section breaks (`* * *`), endnotes, author bio |
| Op-ed | Persuade in ~600–800 words | One-sentence thesis up front, 3 arguments, counterpoint, call to action, author affiliation line |
| News article | Report an event | Inverted pyramid (lede = who/what/when/where/why), quotes, attribution, dateline |
| Tutorial / recipe post | Teach a repeatable process | Ingredient/materials list, numbered steps, photos, tips, printable card |
| Case study | Prove outcomes | Customer/context, challenge, solution, results (metrics), quote, CTA |
| Product launch post | Announce and explain | Problem, what's new, benefits, how to try, availability |
| Listicle / roundup | Curated options | Numbered items with consistent fields, summary table |
| Podcast show notes | Accompany audio | Episode title, guest bio, summary, timestamped chapters, links, transcript |
| Wikipedia article | Neutral encyclopedic summary | Lead summary, structured sections, citations, external links, no original research |
| FAQ | Answer recurring questions | Question-form headings, 1–3 paragraph answers |
| About page / author bio | Establish credibility | Short bio, credentials, photo, contact/social links |
| Ebook / zine chapter | Long-form self-published | Chapter titles, section breaks, endnotes, colophon/licence |

**Typography and page**

- **Body:** serif (Charter, Georgia, Spectral, Source Serif, Merriweather,
  Tiempos) for long reading; sans (Inter, system UI) for short/news/product
  content. 15–25 px on screen; ~12 pt print.
- **Line spacing:** 1.2–1.45; 1.5–1.7 for screen body text is also common.
- **Measure:** 45–90 characters; 60–75 is the sweet spot.
- **Hierarchy:** display title (often 2–3× body), deck/subtitle, small-caps
  or uppercase kicker, byline/date in muted small text.
- **Accent colour:** one brand accent for links, rules, and kickers.
- **Paragraphs:** space between paragraphs rather than first-line indent;
  justified text is avoided on the web (rivers/accessibility).
- **Quotes/breaks:** block quotes indented or with a left rule; `* * *` or
  ornaments for section breaks; pull quotes at 1.3–1.5× body.

**Structure and numbering**

- Headings unnumbered; subheads are sentence case or title case by house
  style.
- Citations via hyperlinks; footnotes/endnotes for long-form and newsletters.
- Metadata: publish date, updated date, reading time, author, tags/categories.
- Lists are short; numbered steps only for procedures.

**Angstrom blueprint**

```text
Page { size: A4; folio: "1"; folio-position: bottom-center; }
Title / Subtitle / Meta            # kicker, title, deck, byline + date
Heading { font-style: italic; }    # unnumbered subheads
Heading2 { text-transform: uppercase; letter-spacing: 0.08em; }
Lead                               # first paragraph, slightly larger
Body                               # Source Serif 4, 12pt, 1.55, left
Quote                              # indented italic block quote
Break { marker: "* * *"; }         # section ornament
Caption / FigureCaption
Note                               # endnote/footnote-as-paragraph
Reference { marker: "1."; }        # endnotes
```

Existing `templates/essay.template` already covers much of this (classic
editorial serif, justified measure, italic headings, old-style numerals,
`* * *` breaks). A **Newsletter** variant (narrower feel via larger margins
not possible today — use a shorter measure by eye, sans meta, callouts) and
a **Long-form / Op-ed** variant are natural additions.

---

### D. Formal communication (letters, letterheads, memos)

**Who produces these:** businesses, government offices, universities,
individuals, and professional firms. These formats are heavily standardized
because they carry legal, administrative, and identity weight.

**Authorities and reference points**

- **DIN 5008** (Germany, current edition) — the most explicit letter layout
  standard in wide use: A4, **Form A** (fold marks and address field for
  window envelopes) vs **Form B**; sender/letterhead max 7 lines; address
  field; date; subject line (bold, without the word “Subject”); margins:
  left 2.5 cm, right at least 1 cm; body in **Arial 11–12 pt or Times New
  Roman 11–12 pt** (common implementation); blank line between paragraphs;
  signature and enclosures.
- **US business-letter conventions** — block, modified block, and semi-block
  formats on US Letter; 1 in margins; date, inside address, salutation,
  body, complimentary close, signature block, enclosure/cc lines. No single
  ISO-style body font is mandated; Times New Roman 12 or Arial/Calibri 11–12
  dominate.
- **UK government (GOV.UK)** — GOV.UK Design System uses GDS Transport where
  licensed and **Arial** as the open substitute; letters are plain, short,
  and accessible; GOV.UK Notify letters do not allow bold, italics, underline,
  or different typefaces because they harm readability. Letter templates use
  a clear sans face (Arial) at a readable size (~12 pt) with generous spacing.
- **French business letters** — NF Z 10-011 and common practice: A4, sender
  block top-left, recipient block, place and date, `Objet:` line, `Madame,
  Monsieur,` salutation, formal closing formula, signature; Arial or Times
  New Roman 11–12 pt.
- **Government/agency letters (India and many Commonwealth systems)** —
  letterhead with emblem/address, file/reference number, date, addressee,
  subject, salutation, body, designation + signature, copy-to list; A4;
  Times New Roman or Arial 11–12 pt.
- **Memo conventions** — heading block (`TO:`, `FROM:`, `DATE:`, `SUBJECT:`
  or `RE:`), single-page body, numbered paragraphs, attachments line; US
  military memos have a formal prescribed heading format.
- **Email** — no formal typography; plain text, clear subject, one ask,
  signature block with contact details.

**Document catalogue**

| Document | Purpose | Signature conventions |
| --- | --- | --- |
| Business letter (block) | Formal external correspondence | All text left-aligned; date; inside address; salutation; body; “Sincerely,”; signature block; enclosures/cc |
| Modified / semi-block letter | Traditional correspondence | Date and closing right-of-centre; paragraphs indented (semi-block) or flush (modified) |
| DIN 5008 letter | German formal/business letter | Form A/B; sender block, address field, date, bold subject, salutation, body, closing, signature, enclosures |
| Letterhead / stationery | Branded official paper | Logo/wordmark, organisation name, address/contact in a restrained header/footer, consistent type |
| Memo | Internal communication | `TO/FROM/DATE/SUBJECT` block, purpose sentence, numbered points, action/attachment |
| Cover letter | Accompany a CV/application | Applicant contact, date, recipient, role reference, 3–4 paragraphs (fit, evidence, motivation), closing |
| Reference / recommendation letter | Endorse a person | Relationship, duration, specific evidence, comparison to peers, contact details |
| Offer / employment letter | Formal terms | Role, start date, compensation, conditions, acceptance/signature blocks |
| Resignation / notice letter | Formal exit | Date, recipient, statement of resignation and effective date, thanks, signature |
| Demand / complaint letter | Assert rights or resolve issue | Sender details, reference, facts chronology, requested remedy, deadline, signature |
| Notice / circular / bulletin | Broadcast an administrative instruction | Issuing office, number/date, subject, body, distribution list, signature/designation |
| Invitation / RSVP | Event correspondence | Host, event name, date/time/venue, dress code, RSVP contact/deadline |
| Certificate / award | Recognise achievement | Recipient, citation, date, signatures/seals, issuing body |
| Press statement | Media response | Date, spokesperson quote, boilerplate, media contact |

**Typography and page**

- **Paper:** A4 outside North America; US Letter in the US/Canada.
- **Body:** Arial/Helvetica 11–12 pt (DIN 5008, GOV.UK, accessibility) or
  Times New Roman 11–12 pt (traditional professional). Calibri 11 is common
  in modern Word defaults.
- **Letterhead:** restrained; logo + organisation identity; address/contact
  small (8–9 pt); no more than 7 lines in DIN 5008.
- **Spacing:** single or 1.15 line spacing, blank line between paragraphs
  (DIN 5008); 1 in / 2.5 cm margins; DIN left 2.5 cm, right ≥1 cm.
- **Date formats:** locale-specific (`12 December 2026` UK/EU; `December 12,
  2026` US; ISO `2026-12-12` in technical/admin contexts).
- **Signature block:** name, title, organisation, contact; handwritten
  signature space above the typed name.

**Structure and numbering**

- Address blocks and reference numbers at top; subject line bold; salutation
  and closing formula matched to formality and locale.
- Body paragraphs short, one topic each; numbered points only for lists of
  items or conditions.
- Enclosures/attachments listed after the signature; `cc:`/`copy to:` lines
  for distribution.
- No headings in a standard letter; memo uses its fixed header block.

**Angstrom blueprint**

```text
Page { size: A4; folio: "none"; }          # letters normally have no folio
Letterhead { font-family: "Source Sans 3"; font-size: 9pt; ... }
Sender / Recipient                         # address blocks as roles
Date                                       # role
Subject { font-weight: 600; }              # bold subject line
Salutation / Closing / Signature           # role paragraphs
Body                                       # Source Serif 4 or Sans, 11pt, 1.3
Enclosure { font-size: 9pt; }              # enclosures/cc
```

**Gaps:** address blocks at fixed positions and fold marks cannot be
positioned precisely; DIN 5008's window-envelope address field and right
margin (≥1 cm) are not configurable (margins fixed at 24 mm); no separate
header/footer zones; no right-aligned closing block without a dedicated role
using `text-align: right`.

---

### E. Personal documents (applications, lists, notes)

**Who produces these:** everyone, mostly by hand or in a notes app. There is
no formal authority; conventions come from usability and platform defaults
(Apple Notes, Google Keep, Notion, Obsidian, paper planners).

**Conventions and reference points**

- **Notes / journal:** single column, short lines, date-stamped entries,
  headings or bullet points, checkboxes, highlights/tags, backlinks
  (digital) or margins and index (paper).
- **To-do / checklists:** checkbox + verb-first task; grouped by project or
  day; due dates; priority markers; completed items checked/struck.
- **Planner / calendar:** date navigation, time blocks, weekly/monthly
  spreads, habit trackers, review prompts.
- **Personal applications:** personal statements, cover letters, visa/rental
  forms, scholarship applications — short, structured prompts; clean
  single-column prose; clear section headings; word/character limits.
- **Recipes:** title, yield, prep/cook time, ingredient list with quantities,
  numbered steps, notes/storage; often card-sized.
- **Travel:** itinerary with dates, times, locations, confirmation numbers,
  contacts; packing lists.
- **Financial:** budget/expense tables (date, category, amount, balance);
  invoices/receipts for freelancers (see §2.G).
- **Health:** symptom log, medication schedule, appointment notes, insurance
  details.
- **Study:** lecture notes (Cornell format: cue column, notes, summary),
  flashcards, reading lists, exam countdowns.

**Typography and page**

- System sans/serif at 11–12 pt print / 16 px screen; 1.3–1.5 spacing;
  generous whitespace; high-contrast minimal palette.
- Checkboxes (`☐`), arrows (`→`), bullets (`•`), and em dashes are the
  vocabulary of notes; monospace for code/commands in tech notes.
- Headings are often small, bold, uppercase or coloured for scanability.
- Paper sizes: A5/A4 notebooks, US Letter; planner grids (Hobonichi, Bullet
  Journal: dot grid, 5 mm).

**Angstrom blueprint**

```text
Page { size: A5 or A4; folio: "1"; }
Title / Meta                               # date, context
Heading { font-size: 12pt; text-transform: uppercase; letter-spacing: 0.08em; }
Point { marker: "•"; }                     # bullets
Action { marker: "☐"; }                    # checkboxes
Decision { marker: "→"; }                  # arrows
Detail { marker: "–"; padding-left: ...; } # nested details
Note / Callout                             # highlight blocks
Code                                       # monospace-ish (system fallback)
Table { ... light rules }                  # budget/expense grids
```

Existing `templates/notes.template` already covers this well (compact sans,
`☐` actions, `→` decisions, nested `–` details). A **Planner** variant (A5,
date heading, time-block markers) and **Recipe card** (A5/4×6-ish, yield/meta
block, numbered steps) are low-cost additions.

---

### F. Academic documents

**Who produces these:** students, teachers, lecturers, researchers,
administrators, exam boards, journals, universities. This is the most
codified domain, but different sub-genres follow different authorities.

**Authorities and reference points**

- **APA 7th** (psychology, education, social sciences, health, business):
  US Letter; 1 in margins; **acceptable fonts: 12 pt Times New Roman, 11 pt
  Calibri, 11 pt Arial, 11 pt Georgia, 10 pt Lucida Sans Unicode** (and
  12 pt Aptos in current guidance); double-spaced; title page (student vs
  professional); author–date citations; reference list with hanging indent;
  five heading levels; abstract + keywords (professional papers); tables and
  figures with number + italic title above/below.
- **MLA 9th** (humanities, literature, composition): 8.5 × 11 in or A4; 1 in
  margins; **Times New Roman 12 pt** (or any readable 11–13 pt face with
  clear italic/roman contrast); double-spaced throughout; no extra paragraph
  spacing; first-line indent 0.5 in; four-line heading (name, instructor,
  course, date); centred title; header with last name + page number top
  right; Works Cited with hanging indent; author–page citations.
- **Chicago Manual of Style 17th / Turabian** (history, humanities, some
  social sciences): 1 in margins; **no mandated font, but 12 pt Times New
  Roman is the standard recommendation**; double-spaced body; single-spaced
  footnotes (or endnotes); title page; notes-bibliography or author–date;
  chapter headings and block quotes.
- **Harvard** (UK/Australia variants): author–date citations; formatting set
  by the institution; commonly Times New Roman 12 / Arial 11, 1.5 or double
  spacing.
- **IEEE** (engineering, computer science conferences/journals): **Times
  New Roman**; standard conference template: **10 pt body**, 24 pt title,
  11 pt authors, 9 pt abstract/index terms bold, 8 pt captions/references;
  two-column, justified; numbered citations `[1]`; “Fig. 1.” captions below
  figures, “TABLE I” above tables; IEEE Access uses a different template
  (Helvetica title, 10 pt body). Two-column layout is core to the format.
- **ACM** (computer science): **acmart** template; **Linux Libertine** for
  text, **Inconsolata** for monospace, `newtxmath` for math; two-column or
  single-column variants; CCS concepts, keywords, acks; “ACM Reference
  Format” block.
- **Springer LNCS** (computer science proceedings): A4, single column,
  **Times New Roman 10 pt body**; 14 pt bold title, 12 pt bold section
  headings, 10 pt italic subsections, 9 pt captions; specific margins
  (left 2.2 cm, right 2.2 cm, top 2.4 cm, bottom 4.0 cm typically).
- **Elsevier / Springer journal templates** (science/engineering): single- or
  double-column; Times-like serif (Elsevier “Nimbus Roman”/Times); structured
  abstract; highlights; numbered sections; figure/table captions; CRediT
  authorship; declarations.
- **OSCOLA** (UK law): **Times New Roman 12 pt body, 10 pt footnotes**,
  double-spaced body, single-spaced footnotes, 1 in margins (many law schools
  add 1.5 spacing and justify/left-align rules); footnotes, not endnotes.
- **AMA 11th** (medicine): **Times New Roman 12 pt** (or other readable
  serif), double-spaced, 1 in margins, 0.5 in paragraph indent, superscript
  numbered citations, structured abstract, reference list in citation order.
- **Vancouver / ICMJE** (biomedical): numbered citations in order of
  appearance; formatting often set by the journal (Times/Arial 12,
  double-spaced).
- **Bluebook / legal citation** — US legal citation style (Bluebook) governs
  citation form; court rules govern filing typography (see §2.G).
- **Exam boards** — UK JCQ/Cambridge-style papers commonly use **Arial
  12 pt** (or a clear sans at 11–12 pt) with generous spacing; research on
  exam readability prefers sans faces (Arial) over Times for on-screen and
  younger readers. Indian CBSE/ICSE practice commonly uses Times New Roman
  11–12 pt or Arial 11–12 pt on A4.
- **University thesis/dissertation guides** — the most common rules:
  **Times New Roman 12 pt**, double-spaced, left-aligned; 1 in margins
  (1.5 in left for binding); preliminary pages numbered in lowercase Roman
  numerals, body starting at Arabic 1; chapter title pages; TOC/LOT/LOF;
  signature/approval page; abstract; references.

**Document catalogue**

| Document | Purpose | Signature conventions |
| --- | --- | --- |
| Student essay / research paper | Assess argument and research | Title page/heading block, intro–body–conclusion, in-text citations, reference list/Works Cited; style-specific spacing and margins |
| Literature review | Synthesise research | Thematic or chronological organisation, gap statement, references |
| Annotated bibliography | Summarise + evaluate sources | Alphabetical entries, hanging indent, annotation paragraph per source |
| Lab report | Record and interpret an experiment | Title, abstract, introduction/background, methods, results (tables/figures), discussion, conclusion, references; IMRaD |
| Thesis / dissertation | Original research at degree level | Front matter (title, approval, abstract, TOC, lists of tables/figures, acknowledgements), chapters, appendices, references; roman/arabic folios; binding margin |
| Assignment / homework / problem set | Coursework submission | Student name/ID/course/date header, numbered questions/answers, show working, references if required |
| Exam / question paper | Assess candidates under time constraints | Institution header, paper title/code, time allowed, total marks, candidate instructions, sections, question numbers + mark allocations, answer space/books, formula/data sheet, “END OF PAPER” |
| Quiz / test / worksheet | Short assessment or practice | Title, name/date line, instructions, numbered items, answer lines/boxes, marks; teacher's answer key variant |
| Marking scheme / rubric | Grade consistently | Criteria rows × performance levels, descriptors, marks, moderation notes |
| Syllabus / course outline | Set expectations | Course info, learning outcomes, schedule/weekly topics, assessment weighting, policies, readings |
| Lesson plan | Structure a class | Objectives, standards, materials, timing, activities, differentiation, assessment |
| Lecture handout / reading | Support a lecture | Outline headings, definitions, diagrams, references, note space |
| Case study / reflection | Apply theory to practice | Context, analysis framework, discussion, lessons learned, references |
| Conference / journal manuscript | Submit research for publication | Template-specific: IEEE/ACM/LNCS/Elsevier; abstract, keywords, IMRaD, numbered citations, figures/tables, author bios/affiliations |
| Grant proposal (academic) | Fund research | Funder template: summary, aims, background, approach, timeline, budget, biosketch, data management |
| Peer review report | Evaluate a manuscript | Summary, major/minor comments, recommendation, confidentiality statement |
| Transcript / diploma / certificate | Official record of achievement | Institution header, seal/signature, course/grade table, date, verification/ID |
| Recommendation letter | Support an application | Relationship, evidence, comparative assessment, contact details |
| Administrative circular / timetable / regulations | Run the institution | Issuing office, number/date, subject, numbered clauses, distribution, signature |

**Typography and page**

- **Papers:** US Letter for APA/MLA/Chicago (US); A4 internationally and in
  most journals. 1 in / 2.54 cm margins (thesis: 1.5 in left for binding).
- **Body:** Times New Roman 12 pt is the default across APA (one of several),
  MLA, Chicago (recommended), OSCOLA, AMA, theses; IEEE/LNCS use 10 pt;
  ACM uses Libertine; NSF allows Arial/Courier/Palatino ≥10 or TNR ≥11;
  NIH allows Arial/Helvetica/Palatino/Georgia ≥11.
- **Spacing:** double for APA/MLA/Chicago/AMA/OSCOLA body; single for
  IEEE/LNCS and most journals; 1.15–1.5 for institutional reports.
- **Headings:** APA five levels (centred bold, flush-left bold, flush-left
  bold italic, indented bold ending in period, indented bold italic);
  MLA usually no subheadings or simple numbered/numbered-free bold;
  IEEE numbered Roman (`I.`, `A.`, `1)`); LNCS numbered (`1`, `1.1`);
  Chicago chapter titles centred.
- **Tables/figures:** APA table number + italic title above, notes below;
  figures number + italic title above; MLA “Fig. 1.” caption below; IEEE
  table captions above, figure captions below; LNCS captions below figures,
  above tables.
- **References:** hanging indent 0.5 in (APA/MLA/Chicago); IEEE `[1]` with
  hanging indent; footnotes 10 pt single-spaced (OSCOLA/Chicago);
  Vancouver numbered.

**Structure and numbering**

- Front matter order is prescribed: title page → abstract → TOC → lists →
  acknowledgements → body → references → appendices.
- Section numbering: APA/MLA unnumbered; IEEE/Chicago/LNCS numbered;
  exam questions numbered with marks in brackets.
- Citation style determines in-text form (author–date, author–page,
  numbered, footnote).
- Academic integrity statements, word counts, and appendices are common
  addenda.

**Angstrom blueprint**

```text
# APA-style student paper
Page { size: Letter; folio: "1"; folio-position: top-right; }
Title { text-align: center; font-weight: 400; }   # bold on title page only
Author / Affiliation / Course / Date              # title-page roles
AbstractHeading / Abstract { font-weight: 600; }  # "Abstract" centred
Heading { text-align: center; marker: ""; }       # Level 1
Heading2 { text-align: left; }                    # Level 2
Body { font-family: "Source Serif 4"; font-size: 12pt; line-height: 2; text-indent: 0.5in; }
BlockQuote { padding-left: 0.5in; }
Reference { padding-left: 0.5in; text-indent: -0.5in; }
TableCaption { marker: "Table 1"; keep: next; }
```

```text
# IEEE-style two-column (approximation — see gaps)
Page { size: Letter; folio: "none"; }
Title { font-size: 24pt; text-align: center; }
Author { font-size: 11pt; text-align: center; }
Abstract { font-size: 9pt; font-weight: 600; }
Heading { marker: "I."; font-size: 10pt; text-transform: uppercase; }
Heading2 { marker: "A."; font-size: 10pt; font-style: italic; }
Body { font-family: "Source Serif 4"; font-size: 10pt; line-height: 1.15; text-align: justify; }
Reference { font-size: 8pt; marker: "[1]"; }
TableCaption { marker: "TABLE I"; keep: next; }
FigureCaption { marker: "Fig. 1."; keep: previous; }
```

**Gaps:** two-column layout (IEEE/ACM/many journals), footnotes (Chicago/
OSCOLA/Bluebook), running headers with author name + page (MLA), Roman
numeral page numbering and restarts (theses), TOC/LOT/LOF, figures/images,
equations/math, superscripts (AMA citations), hyperlinks, exact margins
(24 mm fixed vs 1 in = 25.4 mm; binding 1.5 in), and true italic sans
(Source Sans 3 has no italic file).

---

### G. Other standardized documents written or assembled by many people

These formats are less often discussed as “typography” but are among the most
widely produced standardized documents. Many are hand-filled or assembled
from templates.

#### Resumes / CVs

- **Common practice / ATS:** standard fonts parse best — Arial, Calibri,
  Helvetica, Georgia, Garamond, Times New Roman, Cambria; body 10–12 pt;
  single column; reverse-chronological experience; no tables/text boxes for
  critical content; PDF or DOCX. US resumes: 1 page early-career, no photo;
  UK/EU CVs often 2 pages, may include photo; **Europass** CV: A4, Arial or
  Times New Roman 10–12 pt, 2.5 cm margins, labelled sections (personal info,
  work experience, education, skills, languages with CEFR levels).
- **Academic CV:** longer, publication lists with consistent citation style,
  grants, teaching, service; no page limit.

#### Legal filings, contracts, pleadings

- **Court rules are the authority** and vary by jurisdiction. Common
  federal/state requirements: US Letter; 1 in margins (some courts 1.5 in
  left); **Times New Roman 14 pt** (or 12–13 pt proportional depending on
  court, e.g. S.D. Cal. ≥14 pt, M.D. Fla. ≥13 pt with Times New Roman 14 pt
  permitted, 12 pt Courier New); double-spaced body; footnotes/quotes may be
  single-spaced and 1–2 pt smaller; page numbers bottom-centre (often none on
  page 1); line numbering in the left margin for pleading paper; caption
  block (court, parties, case number, document title), signature block,
  certificate of service.
- **Contracts:** parties, recitals, definitions, numbered clauses/sections
  (`1.`, `1.1`, `(a)`, `(i)`), signatures, exhibits/schedules; 11–12 pt
  serif or sans; numbered lines are optional; legal citations per Bluebook
  (US) or OSCOLA (UK).
- **Legal memos:** `TO/FROM/DATE/RE`, Question Presented, Brief Answer,
  Facts, Discussion, Conclusion.

#### Invoices, receipts, purchase orders

- **EN 16931** (European e-invoicing semantic standard) defines mandatory
  data: invoice number, issue date, type code, currency, seller name/address/
  VAT ID, buyer name, net totals, VAT total, gross total, amount due; line
  items with description, quantity, unit price, VAT rate. Human-readable
  invoices follow the same structure: seller block, invoice number/date,
  buyer block, line-item table (description, qty, unit price, amount), subtotal,
  tax, total due, payment terms/details, notes.
- **Common practice:** A4/Letter; clean sans; right-aligned tabular numbers;
  clear hierarchy for total due; no decorative fonts.

#### Medical & clinical records

- **SOAP note:** Subjective, Objective, Assessment, Plan (introduced 1968 by
  Lawrence Weed; standard in outpatient records). Timestamped, signed,
  often structured headings; problems/meds/allergies lists.
- **Prescriptions:** no single typography standard; legibility and
  jurisdiction-specific required fields dominate (patient, date, drug,
  strength, dose, quantity, refills, prescriber signature/ID).
- **Discharge summary / referral letter:** patient identifiers, admission/
  discharge dates, diagnoses, course, meds, follow-up; formal letter layout.
- **Accessibility/plain language** guidance applies strongly to patient
  materials: sans-serif ≥12 pt, high contrast, short sentences, no justified
  text.

#### Laboratory notebooks

- **Good documentation practice:** permanently bound notebook with
  consecutively numbered pages; entries in permanent ink (black/blue),
  chronological, dated, signed (and often witnessed); blank pages struck
  through; corrections single-line strike-through with initials/date; no
  loose pages; entries in English; identify reagents/lots/instruments.
  Legal/patent evidence context (US patent disputes) makes traceability
  paramount.

#### Safety Data Sheets (SDS)

- **GHS / OSHA HazCom (29 CFR 1910.1200 App. D)** fixes a **16-section
  order**: 1 Identification; 2 Hazard identification; 3 Composition/
  ingredients; 4 First-aid; 5 Fire-fighting; 6 Accidental release; 7 Handling
  and storage; 8 Exposure controls/PPE; 9 Physical/chemical properties;
  10 Stability/reactivity; 11 Toxicological; 12 Ecological; 13 Disposal;
  14 Transport; 15 Regulatory; 16 Other (revision date, abbreviations).
  Sections 1–11 and 16 enforced by OSHA; 12–15 appear in format but content
  is not OSHA-enforced. Product identifier must match label; revision date
  and supplier contact are mandatory. No mandated font; readability and
  consistency matter.

#### Press releases

- **Common practice (AP-style):** `FOR IMMEDIATE RELEASE` (or embargo line),
  headline, optional subheadline, dateline (`CITY, State, Month Day, Year —
  `), lead answering who/what/when/where/why, quotes with attribution,
  body, `###` or `-end-` marker, “About [Company]” boilerplate, media
  contact. 400–800 words, short paragraphs.

#### Grants (non-academic and academic)

- **NIH:** US Letter; margins ≥0.5 in; **Arial, Helvetica, Palatino
  Linotype, or Georgia ≥11 pt** (10 pt allowed for figures/tables/footnotes);
  no applicant-added page numbers/headers (submission system adds them);
  density limits (≤15 characters/in, ≤6 lines/in); black text.
- **NSF:** US Letter; margins ≥1 in; **Arial, Courier New, or Palatino
  Linotype ≥10 pt; Times New Roman ≥11 pt; Computer Modern ≥11 pt**; no more
  than 6 lines per vertical inch; page limits and section order set by
  PAPPG.
- **Structure:** summary/abstract, specific aims, background/significance,
  approach, timeline, budget, biosketch, facilities, data management.

#### Patents (USPTO)

- **37 CFR 1.52 / USPTO guidance:** US Letter; portrait; single column;
  margins ≥3/4 in except left ≥1 in; **non-script font (Arial, Times Roman,
  or Courier), preferably 12 pt**; lines 1.5- or double-spaced; pages numbered
  consecutively (centrally above or below text) starting at 1; specification
  order: title, cross-reference to related applications, statement re
  federally sponsored research, field, background, summary, drawings
  description, detailed description, claims, abstract; paragraph numbering
  `[0001]`.

#### Meeting minutes, board papers, minutes of AGM

- **Conventions (Robert's Rules / association practice):** organisation and
  meeting name, date/time/place, chair, attendees/absentees/apologies,
  approval of previous minutes, agenda items with decisions/resolutions,
  action items with owner and due date, financial report, next meeting date,
  signatures (chair + secretary). Minutes record decisions and actions, not
  verbatim speech. Board papers add agenda cover sheets, paper numbers,
  recommendations, and confidentiality classifications.

#### Forms, ballots, certificates, transcripts

- **Forms (tax, government, medical intake):** field labels above or beside
  inputs, clear grouping/legends, instructions separate from the form,
  required-field markers, tab order; accessibility (labels, contrast,
  no colour-only cues). Government forms are usually prescribed by the
  issuing agency.
- **Ballots:** clear instructions, candidate/option ordering (often
  randomised or alphabetical by rule), unambiguous marking area, party/
  affiliation labels, accessibility requirements; jurisdiction-specific
  design law.
- **Certificates/diplomas/transcripts:** issuing institution header, seal
  and signatures, recipient name, citation/qualification, date, verification
  identifier; formal serif or engraved-style typography; no standard font
  mandated.

#### Mail & addressing

- **USPS Domestic Mail Manual:** address in a sans-serif font, **at least
  8 pt** with characters ≥0.080 in high; uppercase preferred; no punctuation
  except the hyphen in ZIP+4; left-justified block; clear zone for barcodes;
  10–12 pt commonly recommended. Royal Mail and other postal operators have
  similar address-block and font-size rules.

#### Recipes, menus, programmes, newsletters

- **Recipe card:** title, yield, prep/cook time, ingredients grouped by
  component, numbered method, notes/storage; often 4×6 or A5.
- **Menu:** section headings (starters, mains, desserts, drinks), item +
  description + price aligned; allergens/dietary markers; one accent face.
- **Event programme:** cover, order of events with times, performers/
  speakers with bios, acknowledgements, venue map/QR.
- **Community newsletter:** masthead, issue/date, lead story, short items,
  calendar, contact/masthead credits.

#### Construction & engineering project documents

- **CSI MasterFormat** (16→50 divisions) structures specifications; drawings
  use title blocks, revision clouds, north arrow, scale; reports follow
  technical-report conventions. **ISO 19650** governs BIM information
  management documents. Fonts are usually the firm's CAD/office standard
  (Arial, Helvetica, ISO 3098 lettering for drawings).

---

## 3. Cross-cutting conventions

### 3.1 Paper and margins

- **ISO 216 A4** (210 × 297 mm) is the default outside North America; **US
  Letter** (8.5 × 11 in) in the US, Canada, Mexico, and parts of Latin
  America. A3/A5 appear for posters/booklets/planners; Legal appears in US
  legal practice; some US government forms are Letter or Legal.
- **Margins:** 1 in / 2.54 cm is the universal academic/legal default; 2.5 cm
  in DIN 5008/European letters; 0.5 in minimum for NIH grants; 1.5 in left
  for bound theses; 3/4 in (1 in left) for patents.
- Angstrom currently fixes page margins at **24 mm**; see §5.

### 3.2 Body typography defaults (when no standard applies)

- Print body: 10–12 pt, line spacing 1.2–1.45, 45–90 characters per line
  (Butterick), left-aligned, one space after periods, curly quotes.
- Screen body: 15–25 px, line spacing 1.4–1.6, measure 60–80 characters.
- Hierarchy: size and weight first, then colour/spacing; avoid more than 3–4
  levels; never rely on colour alone.

### 3.3 Accessibility and plain language

- **Plain language:** short sentences, active voice, common words, clear
  headings, front-loaded conclusions (US Federal Plain Language Guidelines,
  GOV.UK, Australian Style Manual).
- **Accessible documents:** sans-serif at ≥12 pt (Arial, Calibri, Verdana,
  Lato are commonly recommended); 1.5 line spacing; left-aligned (avoid
  justified text, which creates uneven spacing and is hard for dyslexic
  readers); no all-caps/italics/underline for emphasis — use bold; high
  contrast; real heading styles/structure; alt text for images; descriptive
  link text; tables with header rows; avoid colour-only meaning; WCAG 2.2
  text-spacing tolerances (line height 1.5, paragraph spacing 2×, letter
  spacing 0.12×, word spacing 0.16×); PDF/UA and Section 508 for PDFs.
- **Dyslexia-friendly design:** one familiar sans face, 12–14 pt print /
  ≥16 px screen, 1.5 spacing, short lines/paragraphs, left-aligned,
  sentence-case headings, no italics/all caps, plain background; Atkinson
  Hyperlegible and Lexend are purpose-built options.

### 3.4 Numbers, dates, units

- Use ISO 8601 (`2026-12-17`) in technical/admin contexts; locale formats in
  correspondence (`17 December 2026` UK/EU; `December 17, 2026` US).
- Tabular figures (`lining-nums tabular-nums`) for financial and data tables;
  old-style/proportional figures for prose (essays).
- SI units with non-breaking spaces between value and unit; thousands
  separators by locale; currency codes (`EUR`, `USD`) in invoices.
- Numbered lists: sequential (`1.`), nested (`1.1.`), or legal outline
  (`1.`, `(a)`, `(i)`); derive numbers rather than typing them.

### 3.5 Citations and references (quick map)

| Style | Fields | In-text form | Reference list |
| --- | --- | --- | --- |
| APA 7 | Social sciences | (Author, year) | Author–date, hanging indent |
| MLA 9 | Humanities | (Author page) | Works Cited, hanging indent |
| Chicago 17 | Humanities/history | Footnote or (Author year) | Notes/bibliography or reference list |
| Harvard | UK/AU general | (Author, year) | Author–date, hanging indent |
| IEEE | Engineering/CS | `[1]` numbered | Numbered, hanging indent |
| Vancouver/ICMJE | Biomedical | Superscript/numbered | Numbered in citation order |
| AMA 11 | Medical | Superscript numbered | Numbered |
| OSCOLA | UK law | Footnotes (10 pt) | Bibliography |
| Bluebook | US law | Footnotes/citations | Table of authorities |

### 3.6 Tables and figures

- Booktabs rules (top/header/bottom, light row rules, no vertical lines) are
  the professional default across reports, journals, and templates.
- Captions: table captions **above** the table (Chicago, IEEE, most reports);
  figure captions **below** the figure (APA, IEEE, most reports). APA uses
  “Table 1” (no colon) + italic title above; IEEE uses “TABLE I” above and
  “Fig. 1.” below.
- Numbers right-aligned with tabular figures; units in column headers;
  footnotes/notes below the table; repeat header rows on continuation pages
  and label `(continued)`.
- Figures need numbers, captions, and source notes; accessibility requires
  alt text in digital documents.

### 3.7 Page furniture

- **Folios:** bottom-centre is the most common; top-right is MLA/academic
  manuscript convention; cover pages suppress folios; “Page X of Y” in
  reports; Roman numerals for thesis front matter; no folio on first page of
  letters or many journal templates.
- **Running heads:** author + short title (academic manuscripts), document
  title + section (reports), classification/version (controlled documents).
- **Revision/control blocks:** version, date, author, approver, status.

---

## 4. Font inventory and mapping

### 4.1 Fonts standards name most often

| Font | Class | Typical standards | Availability / licence | Bundled? |
| --- | --- | --- | --- | --- |
| Times New Roman | Serif | APA, MLA, Chicago, IEEE, LNCS, AMA, OSCOLA, theses, legal, patents | Microsoft core font (not open) | No → Source Serif 4 |
| Arial | Sans | DIN 5008, GOV.UK, plain-language/accessibility, exams, NSF/NIH, resumes, patents | Microsoft core font (not open) | No → Source Sans 3 |
| Helvetica | Sans | Swiss/general design, IEEE Access titles, macOS legacy | Commercial (Neue Haas) | No → Source Sans 3 |
| Calibri | Sans | APA 7, modern Word default, business | Microsoft (not open) | No → Source Sans 3 |
| Aptos | Sans | Newer Word default; APA 7 current guidance | Microsoft (not open) | No → Source Sans 3 |
| Georgia | Serif | APA 7, screen reading, resumes | Microsoft core font | No → Source Serif 4 (at slightly larger size) |
| Cambria | Serif | Math/technical Word documents, resumes | Microsoft | No → Source Serif 4 |
| Verdana | Sans | Accessibility/plain-language guidance | Microsoft | No → Source Sans 3 |
| Palatino / Palatino Linotype | Serif | NIH/NSF grants, traditional letters | Commercial/Linotype | No → Source Serif 4 |
| Courier / Courier New | Mono | Legal (12 pt alternative), NSF, patents | Monotype/Microsoft | No → needs monospace |
| Charter | Serif | Medium, web long-form | Bitstream/ITC (commercial) | No → Source Serif 4 |
| Spectral | Serif | Substack, Google Fonts | SIL OFL | Could bundle |
| Inter | Sans | Modern UI/web | SIL OFL | Could bundle |
| Roboto | Sans | Google docs/Android | Apache 2.0 | Could bundle |
| Segoe UI | Sans | Microsoft UI/docs | Microsoft (not open) | No → Source Sans 3 |
| San Francisco | Sans | Apple HIG | Apple (restricted) | No → Source Sans 3 |
| Source Sans 3 | Sans | Python docs, Angstrom bundled | SIL OFL | **Yes** (regular, semibold; no italic) |
| Source Serif 4 | Serif | Angstrom bundled; editorial | SIL OFL | **Yes** (regular, italic, semibold, semibold italic) |
| Linux Libertine / Libertinus | Serif | ACM acmart | SIL OFL | Could bundle |
| Inconsolata | Mono | ACM acmart | SIL OFL | Could bundle |
| Source Code Pro | Mono | Docs/code | SIL OFL | Could bundle |
| JetBrains Mono / Fira Code / IBM Plex Mono | Mono | Docs/code | SIL OFL | Could bundle |
| Computer Modern | Serif | LaTeX, NSF grants | OFL/knuth | No → Source Serif 4 |
| Open Sans | Sans | University/org branding, Google Fonts | SIL OFL | Could bundle |
| Lato | Sans | Accessibility guidance, docs themes | SIL OFL | Could bundle |
| Merriweather | Serif | Web long-form | SIL OFL | Could bundle |
| Atkinson Hyperlegible | Sans | Dyslexia/accessibility | SIL OFL (Braille Institute) | Could bundle |
| Lexend | Sans | Dyslexia/reading | SIL OFL | Could bundle |
| IBM Plex Sans/Serif/Mono | Family | Corporate/technical docs | SIL OFL | Could bundle |

### 4.2 Mapping standards onto Angstrom's bundled faces

| Standard asks for | Use in template | Notes |
| --- | --- | --- |
| Times New Roman 12 | `"Source Serif 4", serif` at 12 pt | Source Serif 4 is slightly larger x-height; 11.5–12 pt reads well |
| Times New Roman 10 (IEEE/LNCS) | Source Serif 4 at 10–10.5 pt | Line height 1.15–1.25 |
| Arial 11–12 (DIN/GOV.UK) | `"Source Sans 3", sans-serif` at 11–12 pt | Closest open match; slightly narrower |
| Georgia 11 (APA) | Source Serif 4 at 11–11.5 pt | Georgia has a larger x-height; check measure |
| Calibri 11 (APA) | Source Sans 3 at 11 pt | Calibri is narrower/softer |
| Verdana (accessibility) | Source Sans 3 at 12–13 pt, 1.5 spacing | Source Sans 3 is narrower than Verdana |
| Monospace (code/RFC) | `ui-monospace, Menlo, Consolas, "Liberation Mono", monospace` | Works on screen; not embedded in DOCX (export warns) |
| Charter/Spectral (online) | Source Serif 4 at 12–13 pt | Good editorial feel; old-style figures available |
| Linux Libertine (ACM) | Source Serif 4 | Metric differences; two-column already unsupported |

**Worth bundling next (all SIL OFL):**

1. **Source Sans 3 Italic** — fixes the "no italic sans" limitation that
   currently affects DIN 5008/GOV.UK/APA sans variants and essay templates.
2. **Source Code Pro** (or IBM Plex Mono) — gives real code/RFC/spec blocks
   and an embeddable monospace for DOCX.
3. **Optional:** Atkinson Hyperlegible or Lexend for an accessible template;
   Libertinus Serif + Inconsolata if ACM-style papers matter.

---

## 5. Angstrom expressibility matrix

What a template can express today (from `crates/engine/src/template.rs`,
`pages.rs`, `table_style.rs`, `document.rs`):

| Convention | Status | Detail / workaround |
| --- | --- | --- |
| Paper size | ✅ | A3, A4, A5, Letter, Legal |
| Orientation | ✅ | portrait/landscape; named `Page Landscape`, numbered `Page N` |
| Margins | ❌ fixed | 24 mm all sides; `margin` is rejected by the parser |
| Folio pattern + position | ✅ | `"Page 1 of 1"`, `"1"`, `none`; 6 positions; no roman numerals or restarts |
| Running headers / footers | ⚠️ | Only folio text; no author/title running heads |
| Custom style roles | ✅ | Unlimited roles inheriting from `Body` |
| 20 style properties | ✅ | Fonts, size, weight 400/600, italic, numeric variants, spacing, colour, align, indent, transform, decoration, padding, `next`, `marker`, `keep` |
| Derived numbering | ✅ | `marker` patterns: `1.`, `1.1.`, `R1.`, `Finding 1:`, `Table 1:`, `[1]`, `☐`, `→`, `* * *` |
| Nested marker restart | ✅ | Parent/child detected by marker shape |
| Keep-with-next/previous/together | ✅ | Widow/orphan minimum 2 lines built in |
| Tables | ✅ | Merged cells, frozen rows/cols, typed values, widths, booktabs rules, header styling, continued label, tabular numbers |
| Bold/italic/underline marks | ✅ | 3 inline marks |
| Named / numbered pages | ✅ | `Page Landscape`, `Page 2` |
| Two-column text | ❌ | No column support |
| Footnotes / endnotes | ⚠️ | No footnote mechanism; a `Footnote`/`Note` role is just a styled paragraph |
| Figures / images | ✅ | PNG, JPEG and SVG blocks with a `FigureCaption` after them; no text wrap |
| TOC / LOT / LOF | ❌ | No generated contents |
| Hyperlinks | ❌ | No link mark |
| Superscript / subscript | ❌ | Needed for AMA citations, footnote markers, exponents |
| Code blocks / monospace | ⚠️ | Role with system monospace works on screen; not embedded in DOCX; paragraphs are single-line (no preserved newlines/indentation) |
| Block quotes | ⚠️ | Role with left padding/indent (no left rule/border) |
| Equations / math | ❌ | No math markup |
| Page-number restarts / roman | ❌ | No numbering formats |
| Header/footer zones | ❌ | No separate header/footer content except folio |
| Revision/approval tables | ✅ | Use a table |
| Checkbox / bullet glyphs | ✅ | Via `marker` (verify glyph coverage in Source Serif/Sans; both cover `☐ ☑ ✓ → • – —`) |
| Old-style / tabular figures | ✅ | `font-variant-numeric` |
| Font embedding in DOCX | ⚠️ | Bundled Source Serif/Sans embed; system monospace and any unbundled family warn |

---

## 6. Day-0 template shortlist

The goal: templates users can pick on day 0 and immediately recognise as the
format they already need. Each spec is designed to work within current engine
limits; items marked ⚠️ need engine work or a workaround.

### Tier 1 — build now (high demand, high fit)

1. **Academic Paper (APA 7)** — US Letter; 1 in margins (fixed 24 mm is
   close; ⚠️ note exactness); Source Serif 4 12 pt, double spacing
   (`line-height: 2`), 0.5 in first-line indent; centred bold title; author/
   affiliation/course/date roles; Level 1–3 headings (centred bold / flush
   bold / flush bold italic); hanging-indent references; Table/Figure caption
   roles; page number top-right. *Works today except exact margins and
   running head.*

2. **Academic Paper (MLA 9)** — US Letter; Source Serif 4 12 pt, double
   spacing, no extra paragraph spacing, 0.5 in first-line indent; four-line
   heading block roles; centred title; Works Cited with hanging indent;
   `* * *`? (not standard) — no; page number top-right (⚠️ MLA wants
   surname + page in header — only page number possible today; note in
   template description).

3. **IEEE Conference Paper (single-column approximation)** — Letter; Source
   Serif 4 10 pt, justified, 1.15 line height; 24 pt title; 11 pt author
   block; 9 pt bold abstract/index terms; `I.`, `A.`, `1)` markers; 8 pt
   captions and `[1]` references; table captions above, figure captions
   below. ⚠️ Two-column not available — label it “IEEE-style (single
   column)” until columns exist.

4. **Exam / Question Paper** — A4; Source Sans 3 11–12 pt (clear sans,
   accessibility-friendly); centred institution header; paper title/code,
   time allowed, total marks, candidate instructions block; `Section A`
   headings; `Question 1` markers with `(5 marks)` meta role; answer space
   via padding/blank paragraphs; footer `Page 1 of 1`; optional `Page 1`
   cover suppressing folio. Works today.

5. **Assignment / Worksheet** — A4/Letter; student name/ID/course/date
   header lines; Source Sans 3 or Serif 11–12 pt, 1.5 spacing; numbered
   questions (`1.`, `(a)`, `(i)`); answer lines/boxes via tables or
   padding; marks in a right-aligned meta role. Works today.

6. **Formal Letter (US block / International A4)** — A4/Letter, no folio;
   sender block, date, recipient block, `Re:`/subject bold, salutation,
   body (Source Serif 4 or Sans 11 pt, 1.3 line height), closing + signature
   block, enclosures/cc. Works today; ⚠️ no exact address-block positioning.

7. **DIN 5008 Business Letter** — A4; Source Sans 3 11 pt; sender/letterhead
   small block, recipient address block, date right-aligned, bold subject,
   salutation, body with paragraph spacing, closing, signature; no folio.
   Works as roles; ⚠️ fold marks/window field not positionable.

8. **Memo / Briefing Note** — A4/Letter; `TO/FROM/DATE/SUBJECT` table or
   role lines; title; numbered points; action/attachment line; Source Sans 3
   headings over Source Serif 4 body. Works today.

9. **Software Doc / API Reference** — A4/Letter; Source Sans 3 10.5–11 pt,
   1.55; unnumbered sentence-case headings; `Code` role (system monospace;
   ⚠️ not embedded in DOCX); `Step` numbered procedures; `Note`/`Warning`
   callouts; parameter tables with tabular numbers; references. Printable
   skeleton works today.

10. **Resume / CV** — A4/Letter; Source Sans 3 10–11 pt, single column;
    name + contact header; section headings small caps/uppercase with
    accent rule; role/subtitle meta lines; bullet points; date right-
    alignment via table or role; ATS-friendly plain structure. Works today.

11. **Meeting Minutes** — A4/Letter; org + meeting title, date/time/venue
    meta block, attendance list, agenda item headings, decision callouts,
    action table (owner/due/status), next meeting, signature lines. Works
    today and showcases derived markers/tables.

12. **Invoice / Receipt** — A4/Letter; seller block, invoice meta (number,
    date, due), buyer block, line-item table (description, qty, unit price,
    amount), totals table right-aligned tabular figures, payment terms,
    notes. Works today; VAT/tax fields as labels.

### Tier 2 — next (high value, small gaps)

13. **Press Release** — A4/Letter; `FOR IMMEDIATE RELEASE` meta, headline,
    subheadline, dateline, body, quote roles, `###` break marker, boilerplate
    and media contact. Works today.
14. **SOP / Work Instruction** — controlled-document header (doc number,
    version, effective date), purpose/scope/responsibilities, numbered steps
    (`Step { marker: "1."; }`), records table, revision history table. Works
    today.
15. **Lab Report / IMRaD** — title, author/course meta, Abstract, Introduction,
    Methods, Results, Discussion, Conclusion, References, Table/Figure
    captions; 12 pt serif, 1.5 spacing. Works today.
16. **Thesis Chapter** — A4; Source Serif 4 12 pt, double spacing, 0.5 in
    indent; `Chapter 1` / `1.1` headings; figure/table captions; hanging
    references; ⚠️ binding margin, roman folios, TOC need engine work.
17. **Policy Brief / White Paper** — A4; title/deck, key messages callout,
    numbered sections, findings/recommendations, references; accent colour.
    Works today.
18. **Grant Application (NIH/NSF-style)** — US Letter; Source Sans 3 11 pt
    (NIH-friendly) or Source Serif 4 11 pt (NSF TNR substitute); 0.5–1 in
    margins (⚠️ fixed 24 mm); Specific Aims, Research Strategy, timeline
    table, references; no applicant folios. Works as structure today.
19. **Recipe / Personal Planner** — A5; title/yield/time meta, ingredients
    list, numbered method, notes; or date heading, time blocks, `☐` tasks,
    `→` notes. Works today.
20. **Newsletter** — A4; masthead, issue/date meta, lead story, short items,
    callouts, contact footer. Works today.

### Tier 3 — needs engine work first

- **IEEE/ACM two-column paper** — needs columns.
- **Chicago/OSCOLA manuscript** — needs real footnotes.
- **Thesis / dissertation** — needs roman/arabic numbering, restarts, TOC,
  binding margins.
- **Legal pleading** — needs line numbering, exact 1 in margins, header/caption
  positioning, possibly 14 pt Times.
- **Technical spec with numbered requirement IDs** — feasible with markers;
  formal traceability tables already work.
- **Academic CV / publication list** — feasible with hanging-indent reference
  roles.
- **Patient information leaflet** — needs accessible layout; feasible in
  single column with Source Sans 3 12 pt, 1.5 spacing.

### What makes a template “day 0 useful”

- **Name the job, not the aesthetic:** “APA Paper”, “DIN 5008 Letter”,
  “Exam Paper”, “Meeting Minutes”, “Invoice” beat “Modern” or “Classic”.
- **Include a complete worked example** (title, meta, headings, body, list,
  table, caption, reference) so the user sees every role in place.
- **State constraints honestly** in the template description when the
  engine approximates a standard (margins, columns, footnotes, header).
- **Use the 15-role core contract where possible** so switching templates
  doesn't strand roles; add domain roles on top (`Abstract`, `Method`,
  `Signature`, `Action`, `Answer`, `InvoiceLine`, etc.) and map missing roles
  to `Body` gracefully.

---

## 7. Sources consulted

Primary and reference pages checked while compiling this wiki (December 2026):

- APA Style — student paper setup guide: <https://apastyle.apa.org/instructional-aids/student-paper-setup-guide.pdf>
- APA formatting summaries (fonts, spacing): <https://libguides.jcu.edu.au/apa/formatting>
- MLA 9 formatting overview: <https://www.compilatio.net/en/blog/mla-format>; <https://casrai.org/guides/mla-9-formatting>
- Chicago/Turabian formatting guide (UND): <https://und.edu/academics/writing-center/_files/docs/chicago_turabian_handout.pdf>
- Purdue OWL Chicago 17: <https://owl.purdue.edu/owl/research_and_citation/chicago_manual_17th_edition/cmos_formatting_and_style_guide/chicago_manual_of_style_17th_edition.html>
- IEEE conference format overview: <https://evolvronjournal.org/ieee-paper-format>; <https://www.editage.com/insights/ieee-citation-style-references-to-different-works-in-ieee-format>
- ACM Primary Article Template: <https://www.acm.org/publications/proceedings-template>; acmart font discussion: <https://tex.stackexchange.com/questions/540011/font-used-in-acm-template>
- Springer LNCS author instructions: <https://link.springer.com/series/558/information-for-authors-and-editors>
- OSCOLA formatting conventions: <https://scamfighter.net/blog/oscola-referencing-style-guide>; <https://www.abdn.ac.uk/media/site/library/documents/guides/qglaw024.pdf>
- AMA 11 formatting: <https://www.editage.com/insights/ama-style-formatting-guidelines>; <https://www.unr.edu/writing-speaking-center/writing-speaking-resources/ama-formatting-guidelines>
- NSF PAPPG Ch. II font/margin requirements: <https://www.nsf.gov/policies/pappg/24-1/ch-2-proposal-preparation>
- NIH formatting at a glance (UC Berkeley): <https://brdo.berkeley.edu/sites/default/files/nih_formatting_at_a_glance-1.pdf>
- University thesis formatting examples: <https://www.tamucc.edu/academics/graduate-education/dissertation-thesis.php>; <https://uapb.edu/wp-content/uploads/2023/07/THESIS-and-DISSERTATION-GUIDE-APPROVED-by-grad-council-6-29-20.pdf>
- DIN 5008 letter layout: <https://din-formate.info/en/din-5008-letter-layout>; <https://fp-francotyp.de/en/blogs/ratgeber/regeln-zur-briefgestaltung-nach-din-5008>
- GOV.UK Design System type scale: <https://design-system.service.gov.uk/styles/type-scale>; GOV.UK Notify letter formatting: <https://www.notifications.service.gov.uk/using-notify/formatting>
- GOV.UK accessible document guidance (via local council guidance): <https://glasgow.gov.uk/media/10931/Corporate-Identity-Guidelines/pdf/UsingTheGlasgowBrand_guidelines_updated_1_Nov_2022_.pdf>
- Australian Government Style Manual: <https://stylemanual.gov.au/style-manual-resources/government-writing-handbook/accessible-pdf>; DFAT accessible documents: <https://www.dfat.gov.au/about-us/about-this-website/accessible-documents/creating-documents-meet-accessibility-guidelines>
- Accessible document guidance (TCD, Accessibility Partners, Enna): <https://www.tcd.ie/media/tcd/disability/docs/Communications,-documents-and-digital-content---Disability-Toolkit.pdf>; <https://accessibilitypartners.ca/accessible-fonts-for-websites>
- Butterick, *Practical Typography* (line spacing/length/size): <https://practicaltypography.com/line-spacing.html>
- Medium/Substack house fonts: <https://www.designyourway.net/blog/what-font-does-medium-use>; <https://wtfont.app/site/substack.com>
- Diátaxis framework: <https://www.lucasaguiar.xyz/posts/diataxis-technical-documentation-guide-2026>; <https://github.com/jdkato/diataxis>
- RFC 7322 RFC Style Guide: <https://www.rfc-editor.org/info/rfc7322>
- Google developer documentation style guide: <https://developers.google.com/style>; Microsoft Segoe UI: <https://learn.microsoft.com/en-us/typography/font-list/segoe-ui>
- MIL-STD-961E: <https://everyspec.com/MIL-STD/MIL-STD-0900-1099/MIL-DTD-961E_CHG-4_57000>
- USPTO patent application format: <https://www.uspto.gov/sites/default/files/documents/P2AP_Part_IV.pdf>; 37 CFR 1.52: <https://www.law.cornell.edu/cfr/text/37/1.52>
- Federal court pleading format examples: <https://www.flmd.uscourts.gov/local-rules/rule-108-form-pleading-motion-or-other-paper>; <https://sandiegolawlibrary.org/wp-content/uploads/2022/12/Federal-Pleading-Paper-Instructions.pdf>; <https://typographyforlawyers.com/how-to-interpret-court-rules.html>
- EN 16931 invoice standard: <https://einvoiceatlas.com/standards/en-16931>; <https://validatefin.com/en/blog/en16931-mandatory-fields>
- GHS SDS 16 sections: <https://sdslookup.org/sds/sections>; <https://ghspictograms.com/compliance/sds/sds-format-16-sections-explained>
- Laboratory notebook practices: <https://medicine.uky.edu/news/good-practices-laboratory-notebooks-2013-07-23t12-57-53>; <https://www.sigmaaldrich.com/deepweb/assets/sigmaaldrich/product/documents/154/608/laboratory-notebook-z766917.pdf>
- SOAP notes: <https://casrai.org/guides/soap-note>; <https://www.commure.com/blog-scribe/soap-notes>
- Press release format: <https://libril.com/blog/press-release-format-guide>; <https://newswirejet.com/press-release-dateline-format-and-example>
- Europass/CV conventions: <https://www.interactive-cv.com/en/blog/europass-cv-word>; ATS resume fonts: <https://www.livecareer.com/resources/best-resume-font>
- USPS addressing: <https://pe.usps.com/archive/pdf/dmmarchive20150125/202.pdf>
- Exam paper readability research: <https://filestore.aqa.org.uk/content/research/CERP-RP-VS-05022010_0.pdf>
