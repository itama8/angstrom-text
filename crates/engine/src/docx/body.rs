//! `word/document.xml`: every block as Word paragraphs and tables, section
//! breaks per page-kind run, and header/footer parts that carry the folio.
//!
//! Layout translation notes (validated against the editor's own pagination
//! in the export experiments):
//! - Every paragraph references its role's named style; inline marks become
//!   direct run formatting; derived markers are prepended as runs.
//! - `keepNext` comes from the template’s `keep` rule and is
//!   cancelled where the next block changes page kind; a block with
//!   `keep: previous` is held by putting `keepNext` on the block above.
//! - A table's CSS margins are folded into the neighbouring paragraphs'
//!   spacing; rows cannot split, header rows repeat on continuation pages,
//!   and `keepNext` links only rows that the editor would not separate.

use std::collections::{BTreeMap, HashMap};

use super::props;
use super::styles::{run_rpr, style_ppr, Ctx, Numerals, RoleStyle};
use super::xml::escape;
use crate::document::{
    Block, Document, Figure, Generated, GeneratedKind, MarkKind, Table as DocTable,
};
use crate::figure::{decode_uri, figure_box, ImageKind, SPACE_AFTER_PT, SPACE_BEFORE_PT};
use crate::flow::WIDOW_LINES;
use crate::markers::number_blocks;
use crate::pages::{FolioPosition, Sheet};

/// One page-kind run: the blocks it covers and its resolved geometry.
pub(crate) struct Section {
    /// Block range `[start, end)`.
    pub start: usize,
    pub end: usize,
    pub sheet: Sheet,
    /// Effective `Page 1` override, if different from the rest of the run.
    pub first_folio: Option<(Option<String>, FolioPosition)>,
}

/// What `build` produced besides `document.xml`.
pub(crate) struct BodyBuild {
    pub document_xml: String,
    /// Header/footer parts: (part name, xml).
    pub parts: Vec<(String, String)>,
    /// Relationships for `word/_rels/document.xml.rels`: (rid, target).
    pub rels: Vec<(String, String)>,
    /// Picture parts: (part name, bytes).
    pub media: Vec<(String, Vec<u8>)>,
}

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The folio's look in the editor shell: 9 pt Source Sans 3, quiet grey.
const FOLIO_SIZE: f64 = 9.0;
const FOLIO_COLOR: &str = "4B5563";
const FOLIO_FAMILY: &str = "Source Sans 3";
/// Distance from the page edge to the folio, matching the shell's
/// `bottom: 45% of the margin`.
fn folio_edge_twips() -> i64 {
    (24.0 * 0.45 * props::TWIPS_PER_MM).round() as i64
}

/// Margins the shell draws around every table (its CSS `margin`), folded
/// into neighbouring paragraphs like the experiment's best recipe.
const TABLE_MARGIN_TOP_TWIPS: i64 = 40; // 2 pt
const TABLE_MARGIN_BOTTOM_TWIPS: i64 = 240; // 12 pt

/// Text that looks like a number to the editor's table alignment rule.
fn is_numeric(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let body = trimmed.strip_prefix(['-', '+', '−']).unwrap_or(trimmed);
    !body.is_empty()
        && body
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '%' | ' ' | '\t'))
        && body
            .chars()
            .any(|c| c.is_ascii_digit() || c == '%' || c == ',')
}

/// Length in UTF-16 code units (how the browser counts text offsets).
fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Byte offset of every UTF-16 position in `text` (marks are stored in
/// UTF-16 code units, like the browser's text offsets).
fn utf16_index(text: &str) -> Vec<usize> {
    let mut index = Vec::with_capacity(text.len() + 1);
    for (byte, character) in text.char_indices() {
        for _ in 0..character.len_utf16() {
            index.push(byte);
        }
    }
    index.push(text.len());
    index
}

/// Marks that touch `paragraph` (id), clipped to it the way the editor does
/// inside a multi-paragraph flow. Returns (kind, from, to) as UTF-16
/// offsets within this paragraph.
fn local_marks(
    doc: &Document,
    order: &HashMap<&str, usize>,
    paragraph: &str,
    text: &str,
) -> Vec<(MarkKind, usize, usize)> {
    let Some(&mine) = order.get(paragraph) else {
        return Vec::new();
    };
    let length = utf16_len(text);
    let mut out = Vec::new();
    for mark in &doc.marks {
        let (Some(&from_index), Some(&to_index)) = (
            order.get(mark.from.id.as_str()),
            order.get(mark.to.id.as_str()),
        ) else {
            continue;
        };
        if mine < from_index || mine > to_index {
            continue;
        }
        let from = if mark.from.id == paragraph {
            mark.from.offset
        } else {
            0
        };
        let to = if mark.to.id == paragraph {
            mark.to.offset
        } else {
            length
        };
        let from = from.min(length);
        let to = to.min(length);
        if to > from {
            out.push((mark.kind, from, to));
        }
    }
    out
}

/// Cut `text` at mark boundaries and report the marks covering each segment.
fn segments(text: &str, marks: &[(MarkKind, usize, usize)]) -> Vec<(String, bool, bool, bool)> {
    let length = utf16_len(text);
    let index = utf16_index(text);
    let mut cuts: Vec<usize> = vec![0, length];
    for (_, from, to) in marks {
        cuts.push((*from).min(length));
        cuts.push((*to).min(length));
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = Vec::new();
    for pair in cuts.iter().zip(cuts.iter().skip(1)) {
        let (a, b) = (*pair.0, *pair.1);
        if a >= length {
            break;
        }
        let covers = |kind: MarkKind| {
            marks
                .iter()
                .any(|(k, from, to)| *k == kind && *from <= a && b <= *to)
        };
        let segment = &text[index[a]..index[b]];
        if segment.is_empty() {
            continue;
        }
        out.push((
            segment.to_string(),
            covers(MarkKind::Bold),
            covers(MarkKind::Italic),
            covers(MarkKind::Underline),
        ));
    }
    out
}

/// A run: text plus the direct formatting that differs from its style.
fn run(text: &str, rpr: &str) -> String {
    let properties = if rpr.is_empty() {
        String::new()
    } else {
        format!("<w:rPr>{rpr}</w:rPr>")
    };
    let text = text.replace("\r\n", "\n");
    let mut out = format!("<w:r>{properties}");
    for chunk in text.split_inclusive(['\t', '\r', '\n']) {
        let (content, control) = match chunk.as_bytes().last() {
            Some(b'\t') => (&chunk[..chunk.len() - 1], "<w:tab/>"),
            Some(b'\r' | b'\n') => (&chunk[..chunk.len() - 1], "<w:br/>"),
            _ => (chunk, ""),
        };
        if !content.is_empty() {
            out.push_str(&format!(
                "<w:t xml:space=\"preserve\">{}</w:t>",
                escape(content)
            ));
        }
        out.push_str(control);
    }
    out.push_str("</w:r>");
    out
}

/// Runs for a paragraph's text: its marks become direct run formatting.
fn marked_runs(
    doc: &Document,
    order: &HashMap<&str, usize>,
    id: &str,
    text: &str,
    style: &RoleStyle,
) -> String {
    let marks = local_marks(doc, order, id, text);
    segments(text, &marks)
        .into_iter()
        .map(|(segment, bold, italic, underline)| {
            let rpr = if bold || italic || underline {
                run_rpr(
                    style,
                    style.weight_600 || bold,
                    style.italic || italic,
                    underline,
                )
            } else {
                String::new()
            };
            run(&segment, &rpr)
        })
        .collect()
}

/// The effective style of a cell's runs: the Table rule's family, size,
/// line and colour win over the role's, and header rows take the header
/// weight and colour (the editor's more specific `.cell-edit` CSS).
fn cell_style(
    ctx: &Ctx,
    table: &BTreeMap<String, String>,
    role: &RoleStyle,
    header: bool,
) -> RoleStyle {
    let mut style = role.clone();
    if let Some(value) = table.get("font-family") {
        let family = props::family(value);
        style.family = family.name;
        style.generic = family.generic;
    }
    if let Some(size) = table.get("font-size").and_then(|value| props::pt(value)) {
        style.line = table
            .get("line-height")
            .and_then(|value| props::em(value))
            .map(|factor| props::pt_to_twips(size * factor));
        style.size_pt = size;
    }
    if let Some(value) = table.get("color") {
        style.color = props::color(value);
    }
    let weight_600 = if header {
        table.get("header-font-weight").map(String::as_str) == Some("600")
    } else {
        style.weight_600
    };
    style.weight_600 = weight_600;
    style.semibold = ctx.semibold_family(&style.family);
    style.faux_bold = weight_600 && style.semibold.is_none();
    style.numerals = Numerals::from_css(table.get("font-variant-numeric").map(String::as_str));
    if header {
        if let Some(value) = table.get("header-color") {
            style.color = props::color(value);
        }
    }
    style
}

/// A `<w:tcPr>` border for one Table rule setting (`0.5pt #333` or `none`).
fn rule_border(setting: &str, kind: &str, table: &BTreeMap<String, String>) -> String {
    let value = table.get(setting).map(String::as_str).unwrap_or("none");
    if value == "none" {
        return format!("<w:{kind} w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>");
    }
    let mut parts = value.split_whitespace();
    let width = parts.next().unwrap_or("0");
    let color = parts.next().unwrap_or("auto");
    let points = width
        .strip_suffix("pt")
        .unwrap_or(width)
        .parse::<f64>()
        .unwrap_or(0.0);
    let eighths = (points * 8.0).round().max(2.0) as i64;
    let color = if color == "currentcolor" {
        "auto".to_string()
    } else {
        props::color(color).unwrap_or_else(|| "auto".to_string())
    };
    format!("<w:{kind} w:val=\"single\" w:sz=\"{eighths}\" w:space=\"0\" w:color=\"{color}\"/>")
}

/// Boundaries where table rows must stay together in the exported file.
fn table_row_links(block: &DocTable, header_rows: usize, bind_next: bool) -> Vec<bool> {
    let rows = block.rows.len();
    let mut links = vec![false; rows];
    for (index, link) in links.iter_mut().enumerate() {
        let boundary = index + 1;
        *link = if boundary == rows {
            bind_next
        } else {
            // No break within the frozen header or before its first data row.
            boundary <= header_rows || boundary < WIDOW_LINES || rows - boundary < WIDOW_LINES
        };
    }
    for (index, row) in block.rows.iter().enumerate() {
        for cell in row.iter().flatten() {
            let last = index + cell.row_span - 1;
            links[index..last].fill(true);
        }
    }
    links
}

/// `w:tbl` for one table block.
fn table_xml(
    ctx: &Ctx,
    doc: &Document,
    block: &DocTable,
    styles: &HashMap<&str, RoleStyle>,
    measure_twips: i64,
    table: &BTreeMap<String, String>,
    bind_next: bool,
) -> String {
    let columns = block.rows.first().map_or(0, Vec::len);
    let rows = block.rows.len();
    if columns == 0 || rows == 0 {
        return String::new();
    }
    let header_rows = block
        .freeze
        .map(|freeze| freeze.rows.min(rows))
        .unwrap_or(1.min(rows));
    let links = table_row_links(block, header_rows, bind_next);
    let width_full = table.get("width").map(String::as_str) != Some("auto");

    // Equal columns under fixed layout, like the editor's CSS.
    let mut colw = vec![measure_twips / columns as i64; columns];
    colw[columns - 1] += measure_twips - colw.iter().sum::<i64>();

    // Columns whose body cells are mostly numbers align their headers too.
    let mut numeric_columns = vec![false; columns];
    for (column, flag) in numeric_columns.iter_mut().enumerate() {
        let mut numbers = 0usize;
        let mut filled = 0usize;
        for row in block.rows.iter().skip(header_rows) {
            let Some(cell) = row.get(column).and_then(|cell| cell.as_ref()) else {
                continue;
            };
            let text = cell
                .paragraphs
                .iter()
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if text.trim().is_empty() {
                continue;
            }
            filled += 1;
            if is_numeric(&text) {
                numbers += 1;
            }
        }
        *flag = filled > 0 && numbers * 2 > filled;
    }

    // Covered slots (merged cells) map to the anchor that owns them.
    let mut anchors: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    for (row_index, row) in block.rows.iter().enumerate() {
        for (column_index, cell) in row.iter().enumerate() {
            let Some(cell) = cell else { continue };
            for row_offset in 0..cell.row_span {
                for column_offset in 0..cell.col_span {
                    anchors.insert(
                        (row_index + row_offset, column_index + column_offset),
                        (row_index, column_index),
                    );
                }
            }
        }
    }

    let pad_x = table
        .get("cell-padding-x")
        .and_then(|value| props::pt(value))
        .map(props::pt_to_twips)
        .unwrap_or(120);
    let pad_y = table
        .get("cell-padding-y")
        .and_then(|value| props::pt(value))
        .map(props::pt_to_twips)
        .unwrap_or(60);
    let fill = table
        .get("header-fill")
        .filter(|value| *value != "none")
        .and_then(|value| props::color(value));

    let mut out = String::from("<w:tbl><w:tblPr>");
    if width_full {
        out.push_str(&format!("<w:tblW w:w=\"{measure_twips}\" w:type=\"dxa\"/>"));
    } else {
        out.push_str("<w:tblW w:w=\"0\" w:type=\"auto\"/>");
    }
    out.push_str(&format!(
        "<w:tblBorders>{}{}{}{}{}</w:tblBorders>",
        rule_border("rule-top", "top", table),
        "<w:left w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>",
        rule_border("rule-bottom", "bottom", table),
        "<w:right w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>",
        rule_border("rule-rows", "insideH", table)
    ));
    out.push_str(if width_full {
        "<w:tblLayout w:type=\"fixed\"/>"
    } else {
        "<w:tblLayout w:type=\"autofit\"/>"
    });
    out.push_str(&format!(
        "<w:tblCellMar><w:top w:w=\"{pad_y}\" w:type=\"dxa\"/><w:left w:w=\"{pad_x}\" w:type=\"dxa\"/><w:bottom w:w=\"{pad_y}\" w:type=\"dxa\"/><w:right w:w=\"{pad_x}\" w:type=\"dxa\"/></w:tblCellMar>"
    ));
    out.push_str(
        "<w:tblLook w:val=\"0000\" w:firstRow=\"0\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"1\" w:noVBand=\"1\"/>",
    );
    out.push_str("</w:tblPr><w:tblGrid>");
    for width in &colw {
        out.push_str(&format!("<w:gridCol w:w=\"{width}\"/>"));
    }
    out.push_str("</w:tblGrid>");

    let fallback = styles.get("Body").cloned().unwrap_or_else(|| {
        styles
            .values()
            .next()
            .cloned()
            .expect("the template parser guarantees styles")
    });
    let numeric_left = table.get("numeric-align").map(String::as_str) == Some("left");

    for (row_index, row) in block.rows.iter().enumerate() {
        let header = row_index < header_rows;
        let keep_next = if links[row_index] {
            "<w:keepNext/>"
        } else {
            "<w:keepNext w:val=\"0\"/>"
        };
        let mut trpr = String::from("<w:cantSplit/>");
        if header {
            trpr.push_str("<w:tblHeader/>");
        }
        out.push_str(&format!("<w:tr><w:trPr>{trpr}</w:trPr>"));

        let mut column = 0usize;
        while column < columns {
            let slot = row.get(column).and_then(|cell| cell.as_ref());
            if slot.is_none() {
                // A slot covered by a merge from a row above.
                if let Some(&(anchor_row, anchor_column)) = anchors.get(&(row_index, column)) {
                    if anchor_row < row_index {
                        let anchor = block.rows[anchor_row][anchor_column]
                            .as_ref()
                            .expect("anchor cell");
                        let spanned: i64 = colw[anchor_column..anchor_column + anchor.col_span]
                            .iter()
                            .sum();
                        let span = if anchor.col_span > 1 {
                            format!("<w:gridSpan w:val=\"{}\"/>", anchor.col_span)
                        } else {
                            String::new()
                        };
                        out.push_str(&format!(
                            "<w:tc><w:tcPr><w:tcW w:w=\"{spanned}\" w:type=\"dxa\"/>{span}<w:vMerge/></w:tcPr><w:p><w:pPr>{keep_next}</w:pPr></w:p></w:tc>"
                        ));
                        column += anchor.col_span;
                        continue;
                    }
                }
                column += 1;
                continue;
            }
            let cell = slot.expect("checked above");
            let role = cell
                .paragraphs
                .first()
                .map(|p| p.role.as_str())
                .unwrap_or("Body");
            let base = styles
                .get(role)
                .cloned()
                .unwrap_or_else(|| fallback.clone());
            let style = cell_style(ctx, table, &base, header);

            let spanned: i64 = colw[column..column + cell.col_span].iter().sum();
            let joined = cell
                .paragraphs
                .iter()
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let numeric = is_numeric(&joined) || (header && numeric_columns[column]);

            let mut tcpr = format!("<w:tcW w:w=\"{spanned}\" w:type=\"dxa\"/>");
            if cell.col_span > 1 {
                tcpr.push_str(&format!("<w:gridSpan w:val=\"{}\"/>", cell.col_span));
            }
            if cell.row_span > 1 {
                tcpr.push_str("<w:vMerge w:val=\"restart\"/>");
            }
            if header {
                if row_index + 1 == header_rows {
                    tcpr.push_str(&format!(
                        "<w:tcBorders>{}</w:tcBorders>",
                        rule_border("rule-header", "bottom", table)
                    ));
                }
                if let Some(fill) = &fill {
                    tcpr.push_str(&format!(
                        "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{fill}\"/>"
                    ));
                }
            }

            // One paragraph per cell; the cell's own paragraphs are lines of
            // it, separated by breaks — how the editor renders them.
            let mut ppr = format!("<w:pStyle w:val=\"{}\"/>", escape(&style.role));
            ppr.push_str(keep_next);
            ppr.push_str(&match style.line {
                Some(line) => {
                    format!("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{line}\" w:lineRule=\"exact\"/>")
                }
                None => "<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>".to_string(),
            });
            ppr.push_str("<w:ind w:left=\"0\" w:right=\"0\" w:firstLine=\"0\"/>");
            ppr.push_str(&format!(
                "<w:jc w:val=\"{}\"/>",
                if numeric && !numeric_left {
                    "right"
                } else {
                    "left"
                }
            ));

            let order = cell
                .paragraphs
                .iter()
                .enumerate()
                .map(|(i, p)| (p.id.as_str(), i))
                .collect();
            let mut paragraph_xml = String::new();
            for (paragraph_index, paragraph) in cell.paragraphs.iter().enumerate() {
                if paragraph_index > 0 {
                    paragraph_xml.push_str("<w:r><w:br/></w:r>");
                }
                let marks = local_marks(doc, &order, &paragraph.id, &paragraph.text);
                for (segment, bold, italic, underline) in segments(&paragraph.text, &marks) {
                    let mut rpr = String::new();
                    if bold || italic || underline {
                        rpr = run_rpr(
                            &style,
                            style.weight_600 || bold,
                            style.italic || italic,
                            underline,
                        );
                    } else {
                        // The Table rule's typography overrides the role's;
                        // emit the direct rPr only when it differs.
                        let direct = run_rpr(&style, style.weight_600, style.italic, false);
                        let base_rpr = run_rpr(&base, base.weight_600, base.italic, false);
                        if direct != base_rpr {
                            rpr = direct;
                        }
                    }
                    paragraph_xml.push_str(&run(&segment, &rpr));
                }
            }
            if cell.paragraphs.is_empty() {
                out.push_str(&format!(
                    "<w:tc><w:tcPr>{tcpr}</w:tcPr><w:p><w:pPr>{ppr}</w:pPr></w:p></w:tc>"
                ));
            } else {
                out.push_str(&format!(
                    "<w:tc><w:tcPr>{tcpr}</w:tcPr><w:p><w:pPr>{ppr}</w:pPr>{paragraph_xml}</w:p></w:tc>"
                ));
            }
            column += cell.col_span;
        }
        out.push_str("</w:tr>");
    }
    out.push_str("</w:tbl>");
    out
}

/// The folio paragraph (fields included) or an empty paragraph.
fn folio_content(pattern: Option<&str>, position: FolioPosition) -> String {
    let line = props::pt_to_twips(FOLIO_SIZE);
    let size = (FOLIO_SIZE * 2.0).round() as i64;
    let folio_rpr = format!(
        "<w:rFonts w:ascii=\"{FOLIO_FAMILY}\" w:hAnsi=\"{FOLIO_FAMILY}\" w:cs=\"{FOLIO_FAMILY}\"/><w:color w:val=\"{FOLIO_COLOR}\"/><w:kern w:val=\"2\"/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"
    );
    let spacing =
        format!("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{line}\" w:lineRule=\"exact\"/>");
    let Some(pattern) = pattern else {
        return format!("<w:p><w:pPr>{spacing}</w:pPr></w:p>");
    };

    let align = match position {
        FolioPosition::TopLeft | FolioPosition::BottomLeft => "left",
        FolioPosition::TopRight | FolioPosition::BottomRight => "right",
        _ => "center",
    };
    // The pattern: literal text with PAGE and NUMPAGES fields where its
    // standalone 1s stand (first 1 the page number, second the total).
    let chars: Vec<char> = pattern.chars().collect();
    let mut runs = String::new();
    let mut literal = String::new();
    let mut seen_ones = 0usize;
    for (index, &c) in chars.iter().enumerate() {
        let standalone = c == '1'
            && !(index > 0 && chars[index - 1].is_ascii_digit())
            && !(index + 1 < chars.len() && chars[index + 1].is_ascii_digit());
        if standalone {
            seen_ones += 1;
            if !literal.is_empty() {
                runs.push_str(&run(&literal, &folio_rpr));
                literal.clear();
            }
            let instruction = if seen_ones == 1 {
                " PAGE "
            } else {
                " NUMPAGES "
            };
            runs.push_str(&format!(
                "<w:fldSimple w:instr=\"{instruction}\"><w:r><w:rPr>{folio_rpr}</w:rPr><w:t>1</w:t></w:r></w:fldSimple>"
            ));
        } else {
            literal.push(c);
        }
    }
    if !literal.is_empty() {
        runs.push_str(&run(&literal, &folio_rpr));
    }
    format!("<w:p><w:pPr>{spacing}<w:jc w:val=\"{align}\"/><w:rPr>{folio_rpr}</w:rPr></w:pPr>{runs}</w:p>")
}

/// Add a header/footer part (content-deduplicated) and return its rid.
/// `parts` holds (part name, paragraph content); the caller wraps the
/// content in a `<w:hdr>`/`<w:ftr>` root when assembling the package.
fn add_part(
    content: &str,
    kind: &str,
    parts: &mut Vec<(String, String)>,
    rels: &mut Vec<(String, String)>,
) -> String {
    let extension = if kind == "header" { "hdr" } else { "ftr" };
    if let Some((name, _)) = parts
        .iter()
        .find(|(name, stored)| stored == content && name.ends_with(extension))
    {
        if let Some((rid, _)) = rels.iter().find(|(_, target)| target == name) {
            return rid.clone();
        }
    }
    let index = parts.len() + 1;
    let name = format!("word/{kind}{index}.{extension}");
    let rid = format!("rIdPart{index}");
    parts.push((name.clone(), content.to_string()));
    rels.push((rid.clone(), name));
    rid
}

/// `<w:sectPr>` for a section, registering its header/footer parts.
fn sect_pr(
    section: &Section,
    parts: &mut Vec<(String, String)>,
    rels: &mut Vec<(String, String)>,
) -> String {
    let mut out = String::new();
    let default = (section.sheet.folio.pattern(), section.sheet.folio_position);
    let first = section
        .first_folio
        .as_ref()
        .map(|(pattern, position)| (pattern.as_deref(), *position));
    for (kind, is_header) in [("header", true), ("footer", false)] {
        for (variant, (pattern, position)) in [("default", Some(default)), ("first", first)]
            .into_iter()
            .filter_map(|(variant, style)| style.map(|style| (variant, style)))
        {
            // All slots are explicit so folios cannot leak across sections.
            let top = matches!(
                position,
                FolioPosition::TopLeft | FolioPosition::TopCenter | FolioPosition::TopRight
            );
            let content = folio_content(pattern.filter(|_| top == is_header), position);
            let rid = add_part(&content, kind, parts, rels);
            out.push_str(&format!(
                "<w:{kind}Reference w:type=\"{variant}\" r:id=\"{rid}\"/>"
            ));
        }
    }

    let landscape = section.sheet.name.ends_with("landscape");
    let page_w = props::mm_to_twips(section.sheet.paper[0]);
    let page_h = props::mm_to_twips(section.sheet.paper[1]);
    let margin = props::mm_to_twips(section.sheet.margin_mm);
    out.push_str("<w:type w:val=\"nextPage\"/>");
    out.push_str(&format!(
        "<w:pgSz w:w=\"{page_w}\" w:h=\"{page_h}\"{}/>",
        if landscape {
            " w:orient=\"landscape\""
        } else {
            ""
        }
    ));
    let folio_edge = folio_edge_twips();
    out.push_str(&format!(
        "<w:pgMar w:top=\"{margin}\" w:right=\"{margin}\" w:bottom=\"{margin}\" w:left=\"{margin}\" w:header=\"{folio_edge}\" w:footer=\"{folio_edge}\" w:gutter=\"0\"/>"
    ));
    out.push_str("<w:cols w:space=\"720\"/>");
    if section.first_folio.is_some() {
        out.push_str("<w:titlePg/>");
    }
    out
}

/// A hidden, zero-height paragraph: the carrier Word needs after a table
/// that ends a section or the document.
fn carrier(sect_pr_xml: Option<String>) -> String {
    let sect = sect_pr_xml.unwrap_or_default();
    format!(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"14\" w:lineRule=\"exact\"/><w:rPr><w:vanish/><w:sz w:val=\"2\"/><w:szCs w:val=\"2\"/></w:rPr>{sect}</w:pPr></w:p>"
    )
}

/// Build `word/document.xml` and the header/footer parts.
/// A live Word TOC/TOF field block: a structured document tag wrapping a
/// dirty TOC field so Word refreshes entries on open.
fn generated_xml(block: &Generated) -> String {
    let gallery = match block.kind {
        GeneratedKind::Toc => "Table of Contents",
        GeneratedKind::Lot | GeneratedKind::Lof => "Table of Figures",
    };
    let instruction = match block.kind {
        GeneratedKind::Toc => {
            let (from, to) = match &block.levels {
                Some(levels) if levels.len() == 2 => (levels[0], levels[1]),
                _ => (1, 3),
            };
            format!("TOC \\o \"{from}-{to}\" \\h \\z \\u")
        }
        GeneratedKind::Lot => format!(
            "TOC \\h \\z \\c \"{}\"",
            block.label.as_deref().unwrap_or("Table")
        ),
        GeneratedKind::Lof => format!(
            "TOC \\h \\z \\c \"{}\"",
            block.label.as_deref().unwrap_or("Figure")
        ),
    };
    let default_title = match block.kind {
        GeneratedKind::Toc => "Table of Contents",
        GeneratedKind::Lot => "List of Tables",
        GeneratedKind::Lof => "List of Figures",
    };
    let title = block.title.as_deref().unwrap_or(default_title);
    let mut content = String::new();
    if !title.is_empty() {
        content.push_str(&format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>{}</w:t></w:r></w:p>",
            escape(title)
        ));
    }
    content.push_str(&format!(
        "<w:p><w:r><w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>Update field in Word to populate.</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>",
        escape(&instruction)
    ));
    format!(
        "<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val=\"{gallery}\"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"
    )
}

/// CSS pixels to English Metric Units, the drawing unit in Word.
const EMU_PER_PX: f64 = 9525.0;

/// A figure as an inline Word picture. Word reads the PNG or JPEG; an SVG
/// travels beside its PNG copy so newer versions draw the sharp one.
fn figure_xml(
    ctx: &mut Ctx,
    figure: &Figure,
    sheet: &Sheet,
    index: usize,
    rels: &mut Vec<(String, String)>,
    media: &mut Vec<(String, Vec<u8>)>,
) -> String {
    let mut add = |uri: &str| -> Option<(ImageKind, String)> {
        let (kind, bytes) = decode_uri(uri).ok()?;
        let number = media.len() + 1;
        let name = format!("word/media/image{number}.{}", kind.extension());
        let rid = format!("rIdImage{number}");
        rels.push((rid.clone(), name.clone()));
        media.push((name, bytes));
        Some((kind, rid))
    };
    let (Some((kind, image)), fallback) = (
        add(&figure.image),
        figure.fallback.as_deref().and_then(&mut add),
    ) else {
        ctx.warn(format!(
            "figure {} has unreadable picture data and is left out",
            figure.id
        ));
        return String::new();
    };
    let mut extension = String::new();
    if kind == ImageKind::Svg {
        extension = format!("<a:extLst><a:ext uri=\"{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}\"><asvg:svgBlip xmlns:asvg=\"http://schemas.microsoft.com/office/drawing/2016/SVG/main\" r:embed=\"{image}\"/></a:ext></a:extLst>");
        if fallback.is_none() {
            ctx.warn(format!(
                "figure {} is an SVG without a PNG copy; Word may not show it",
                figure.id
            ));
        }
    }
    let raster = fallback.map_or(image, |(_, rid)| rid);
    let [width, height] = figure_box(figure.size, figure.width, sheet.measure, sheet.room)
        .map(|side| (side * EMU_PER_PX).round().max(1.0) as i64);
    let number = index + 1;
    let alt = escape(figure.alt.as_deref().unwrap_or_default());
    format!("<w:r><w:drawing><wp:inline xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{width}\" cy=\"{height}\"/><wp:docPr id=\"{number}\" name=\"Figure {number}\" descr=\"{alt}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{number}\" name=\"Figure {number}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{raster}\">{extension}</a:blip><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{width}\" cy=\"{height}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>")
}

pub(crate) fn build(
    ctx: &mut Ctx,
    doc: &Document,
    styles: &[RoleStyle],
    sections: &[Section],
) -> BodyBuild {
    let styles_by_role: HashMap<&str, RoleStyle> = styles
        .iter()
        .map(|style| (style.role.as_str(), style.clone()))
        .collect();
    let body_style = styles_by_role
        .get("Body")
        .cloned()
        .expect("the template parser guarantees a Body style");
    let table_settings = ctx.template.table_settings();
    let has_table = doc
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Table(_)));
    if has_table && table_settings.get("continued").map(String::as_str) != Some("none") {
        ctx.warn(
            "Word repeats a table's frozen header rows on continuation pages but cannot print the Table rule's continued label there",
        );
    }

    // Derived markers, one per top-level paragraph, in block order.
    let roles: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.role.as_str()),
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => None,
        })
        .collect();
    let markers = number_blocks(&roles, ctx.template);
    let mut marker_by_id: HashMap<&str, String> = HashMap::new();
    let mut marker_index = 0usize;
    for block in &doc.blocks {
        if let Block::Paragraph(paragraph) = block {
            if let Some(marker) = markers.get(marker_index).cloned().flatten() {
                marker_by_id.insert(paragraph.id.as_str(), marker);
            }
            marker_index += 1;
        }
    }

    let order: HashMap<_, _> = doc
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(i, block)| match block {
            Block::Paragraph(p) => Some((p.id.as_str(), i)),
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => None,
        })
        .collect();
    let style_of = |index: usize| -> Option<RoleStyle> {
        match doc.blocks.get(index) {
            Some(Block::Paragraph(paragraph)) => Some(
                styles_by_role
                    .get(paragraph.role.as_str())
                    .cloned()
                    .unwrap_or_else(|| body_style.clone()),
            ),
            _ => None,
        }
    };

    let mut parts: Vec<(String, String)> = Vec::new();
    let mut rels: Vec<(String, String)> = Vec::new();
    let mut media: Vec<(String, Vec<u8>)> = Vec::new();
    let mut body = String::new();

    for (section_index, section) in sections.iter().enumerate() {
        let last_section = section_index + 1 == sections.len();
        let page_w = props::mm_to_twips(section.sheet.paper[0]);
        let margin = props::mm_to_twips(section.sheet.margin_mm);
        let measure = page_w - 2 * margin;

        // The final section's properties live on the body itself; every
        // other run ends with a paragraph-level section break.
        let sect = if last_section {
            None
        } else {
            Some(sect_pr(section, &mut parts, &mut rels))
        };

        for index in section.start..section.end {
            let block = &doc.blocks[index];
            match block {
                Block::Table(table) => {
                    // The next block wanting `keep: previous` holds on to
                    // this table: bind its last row to what follows.
                    let bind_next = index + 1 < section.end
                        && style_of(index + 1).is_some_and(|style| style.keep.previous);
                    if table.widths.is_some() {
                        ctx.warn("saved column widths are not applied; table columns follow the editor’s equal-width grid or Word auto-fit");
                    }
                    body.push_str(&table_xml(
                        ctx,
                        doc,
                        table,
                        &styles_by_role,
                        measure,
                        &table_settings,
                        bind_next,
                    ));
                }
                Block::Generated(generated) => {
                    body.push_str(&generated_xml(generated));
                    if let Some(sect) = &sect {
                        if index + 1 == section.end {
                            body.push_str(&carrier(Some(format!("<w:sectPr>{sect}</w:sectPr>"))));
                        }
                    }
                }
                Block::Figure(figure) => {
                    let ends_section = index + 1 == section.end;
                    let mut ppr = String::new();
                    if !ends_section && style_of(index + 1).is_some_and(|next| next.keep.previous) {
                        ppr.push_str("<w:keepNext/>");
                    }
                    ppr.push_str(&format!(
                        "<w:spacing w:before=\"{}\" w:after=\"{}\" w:line=\"240\" w:lineRule=\"auto\"/>",
                        (SPACE_BEFORE_PT * 20.0) as i64,
                        (SPACE_AFTER_PT * 20.0) as i64
                    ));
                    if let Some(sect) = sect.as_ref().filter(|_| ends_section) {
                        ppr.push_str(&format!("<w:sectPr>{sect}</w:sectPr>"));
                    }
                    let drawing =
                        figure_xml(ctx, figure, &section.sheet, index, &mut rels, &mut media);
                    body.push_str(&format!("<w:p><w:pPr>{ppr}</w:pPr>{drawing}</w:p>"));
                }
                Block::Paragraph(paragraph) => {
                    let style = styles_by_role
                        .get(paragraph.role.as_str())
                        .cloned()
                        .unwrap_or_else(|| body_style.clone());
                    let mut ppr = format!("<w:pStyle w:val=\"{}\"/>", escape(&style.role));

                    // Cancel the style's keepNext at a page-kind change (or
                    // the end of the document): the editor leaves the block
                    // on the earlier page there.
                    let page_changes = index + 1 == section.end;
                    if style.keep.next && page_changes {
                        ppr.push_str("<w:keepNext w:val=\"0\"/>");
                    }

                    // The next block's `keep: previous` binds this one to it.
                    let next_keeps_previous =
                        style_of(index + 1).is_some_and(|next| next.keep.previous) && !page_changes;
                    if next_keeps_previous && !style.keep.next {
                        ppr.push_str("<w:keepNext/>");
                    }

                    // Fold the shell's table margins into the neighbours.
                    let before_extra =
                        if index > 0 && matches!(doc.blocks[index - 1], Block::Table(_)) {
                            TABLE_MARGIN_BOTTOM_TWIPS
                        } else {
                            0
                        };
                    let after_extra = if matches!(doc.blocks.get(index + 1), Some(Block::Table(_)))
                    {
                        TABLE_MARGIN_TOP_TWIPS
                    } else {
                        0
                    };
                    if before_extra != 0 || after_extra != 0 {
                        ppr.push_str(&style_ppr(&style, before_extra, after_extra));
                    }

                    // The section break rides on the run's last paragraph.
                    let ends_section = !last_section && index + 1 == section.end;
                    if ends_section {
                        ppr.push_str(&format!(
                            "<w:sectPr>{}</w:sectPr>",
                            sect.clone().unwrap_or_default()
                        ));
                    }

                    let mut runs = String::new();
                    if let Some(marker) = marker_by_id.get(paragraph.id.as_str()) {
                        let separator = if style.indent < 0 { "\t" } else { " " };
                        runs.push_str(&run(&format!("{marker}{separator}"), ""));
                    }
                    runs.push_str(&marked_runs(
                        doc,
                        &order,
                        &paragraph.id,
                        &paragraph.text,
                        &style,
                    ));
                    body.push_str(&format!("<w:p><w:pPr>{ppr}</w:pPr>{runs}</w:p>"));
                }
            }
        }

        // A run ending on a table needs a carrier paragraph for the break.
        if let Some(sect) = &sect {
            if matches!(doc.blocks[section.end - 1], Block::Table(_)) {
                ctx.warn(
                    "a page-kind change right after a table adds a hidden carrier paragraph for the section break",
                );
                body.push_str(&carrier(Some(format!("<w:sectPr>{sect}</w:sectPr>"))));
            }
        }
    }

    // The document's final section lives on the body itself.
    if let Some(last) = sections.last() {
        let sect = sect_pr(last, &mut parts, &mut rels);
        if matches!(doc.blocks.last(), Some(Block::Table(_))) {
            body.push_str(&carrier(None));
        }
        body.push_str(&format!("<w:sectPr>{sect}</w:sectPr>"));
    }

    let document_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\" {}><w:body>{body}</w:body></w:document>", super::NUMERAL_NAMESPACES
    );
    BodyBuild {
        document_xml,
        parts,
        rels,
        media,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Cell;

    #[test]
    fn table_keeps_headers_and_row_spans_without_chaining_the_whole_table() {
        let cell = Cell {
            row_span: 1,
            col_span: 1,
            value: None,
            paragraphs: Vec::new(),
        };
        let mut rows = vec![vec![Some(cell.clone())]; 7];
        rows[3] = vec![Some(Cell {
            row_span: 3,
            ..cell
        })];
        rows[4] = vec![None];
        rows[5] = vec![None];
        let table = DocTable {
            id: "t1".into(),
            page: None,
            widths: None,
            freeze: None,
            rows,
        };
        assert_eq!(
            table_row_links(&table, 1, false),
            [true, false, false, true, true, true, false]
        );
        assert!(table_row_links(&table, 1, true)[6]);
    }
}
