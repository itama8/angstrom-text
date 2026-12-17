//! `.angst` v2 document model and validation.
//!
//! A document stores words only: paragraph text, table structure, cell values,
//! and inline marks. Page breaks, marker numbers, and geometry are always
//! derived from the document plus its template.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::{EngineError, ValidationCode};
use crate::template::Template;
use crate::DOCUMENT_VERSION;

/// What validation needs to know about a parsed template.
///
/// Implemented by `template::Template` once the template parser lands. Keeps
/// `document.rs` decoupled from template parsing.
pub trait TemplateContext {
    /// Whether `role` names a style rule in the parsed template.
    fn has_role(&self, role: &str) -> bool;

    /// Whether `page` names a `Page <Name>` rule (including built-in named
    /// pages such as `Landscape`).
    fn has_named_page(&self, page: &str) -> bool;
}

/// A validated `.angst` v2 document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub template: String,
    pub blocks: Vec<Block>,
    pub marks: Vec<Mark>,
}

impl Document {
    /// Create a v2 document with the current schema version.
    pub fn new(template: impl Into<String>, blocks: Vec<Block>, marks: Vec<Mark>) -> Self {
        Self {
            version: DOCUMENT_VERSION,
            template: template.into(),
            blocks,
            marks,
        }
    }

    /// Decode a document from JSON. Does not validate it; call
    /// [`Document::validate`] with the parsed template afterwards.
    pub fn from_json(source: &str) -> Result<Self, EngineError> {
        Ok(serde_json::from_str(source)?)
    }

    /// Encode the document as compact JSON.
    pub fn to_json(&self) -> Result<String, EngineError> {
        Ok(serde_json::to_string(self)?)
    }

    /// Encode the document as pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, EngineError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Check every validation invariant against `template`.
    pub fn validate(&self, template: &impl TemplateContext) -> Result<(), EngineError> {
        validate(self, template)
    }
}

/// A top-level document block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
}

/// A prose paragraph. `text` never contains line breaks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Paragraph {
    pub id: String,
    pub role: String,
    pub text: String,
    /// Optional named page for this block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// A table block with optional column widths, frozen headers, and cell values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub id: String,
    /// Optional named page for this block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// Optional column widths in pixels; one finite entry per column in
    /// `[64.0, 4000.0]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widths: Option<Vec<f64>>,
    /// Optional frozen row/column counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeze: Option<Freeze>,
    /// Row-major grid. Covered slots of merged cells are `null`.
    pub rows: Vec<Vec<Option<Cell>>>,
}

/// A table cell anchored at its top-left slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cell {
    pub row_span: usize,
    pub col_span: usize,
    /// Optional typed scalar value stored alongside the cell's paragraphs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<CellValue>,
    pub paragraphs: Vec<Paragraph>,
}

/// A typed scalar cell value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    Bool(bool),
    Number(f64),
    String(String),
}

/// Frozen row and column counts for a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Freeze {
    pub rows: usize,
    pub columns: usize,
}

/// An inline mark over a range of a single text flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub kind: MarkKind,
    pub from: MarkPoint,
    pub to: MarkPoint,
}

/// Supported inline emphasis kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkKind {
    Bold,
    Italic,
    Underline,
}

/// A position inside an identified paragraph, measured in UTF-16 code units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkPoint {
    pub id: String,
    pub offset: usize,
}

/// Validate every `.angst` v2 invariant for `doc` against `template`.
pub fn validate(doc: &Document, template: &impl TemplateContext) -> Result<(), EngineError> {
    let mut validator = Validator::new(template);
    validator.validate_document(doc)
}

/// Text flows: top-level prose is one flow; each table cell is its own flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Prose,
    Cell {
        block: usize,
        row: usize,
        column: usize,
    },
}

struct ParagraphInfo {
    flow: Flow,
    /// Registration order; strictly increases across all paragraphs.
    order: usize,
    /// Length of the paragraph text in UTF-16 code units.
    utf16_len: usize,
}

#[derive(Clone, Copy)]
enum Location {
    Block(usize),
    CellParagraph {
        block: usize,
        row: usize,
        column: usize,
        paragraph: usize,
    },
}

impl Location {
    fn path(self, suffix: &str) -> String {
        match self {
            Self::Block(index) => format!("blocks[{index}]{suffix}"),
            Self::CellParagraph {
                block,
                row,
                column,
                paragraph,
            } => format!("blocks[{block}].rows[{row}][{column}].paragraphs[{paragraph}]{suffix}"),
        }
    }
}

fn cell_path(block: usize, row: usize, column: usize, suffix: &str) -> String {
    format!("blocks[{block}].rows[{row}][{column}]{suffix}")
}

struct Validator<'a, T: TemplateContext> {
    template: &'a T,
    ids: HashSet<&'a str>,
    paragraphs: HashMap<&'a str, ParagraphInfo>,
    next_order: usize,
}

impl<'a, T: TemplateContext> Validator<'a, T> {
    fn new(template: &'a T) -> Self {
        Self {
            template,
            ids: HashSet::new(),
            paragraphs: HashMap::new(),
            next_order: 0,
        }
    }

    fn validate_document(&mut self, doc: &'a Document) -> Result<(), EngineError> {
        if doc.version != DOCUMENT_VERSION {
            return Err(EngineError::validation(
                ValidationCode::UnsupportedVersion,
                format!(
                    "unsupported document version {} (expected {DOCUMENT_VERSION})",
                    doc.version
                ),
                "version",
            ));
        }
        if doc.blocks.is_empty() {
            return Err(EngineError::validation(
                ValidationCode::EmptyBlocks,
                "document must contain at least one block",
                "blocks",
            ));
        }

        for (index, block) in doc.blocks.iter().enumerate() {
            match block {
                Block::Paragraph(paragraph) => {
                    self.validate_paragraph(paragraph, Flow::Prose, Location::Block(index))?;
                }
                Block::Table(table) => {
                    self.validate_table(table, index)?;
                }
            }
        }

        for (index, mark) in doc.marks.iter().enumerate() {
            self.validate_mark(mark, index)?;
        }

        Ok(())
    }

    fn register_id(&mut self, id: &'a str, location: Location) -> Result<(), EngineError> {
        if id.trim().is_empty() {
            return Err(EngineError::validation(
                ValidationCode::InvalidId,
                "block id must not be empty",
                location.path(".id"),
            ));
        }
        if !self.ids.insert(id) {
            return Err(EngineError::validation(
                ValidationCode::DuplicateId,
                format!("duplicate block id '{id}'"),
                location.path(".id"),
            ));
        }
        Ok(())
    }

    fn validate_paragraph(
        &mut self,
        paragraph: &'a Paragraph,
        flow: Flow,
        location: Location,
    ) -> Result<(), EngineError> {
        self.register_id(&paragraph.id, location)?;
        if !self.template.has_role(&paragraph.role) {
            return Err(EngineError::validation(
                ValidationCode::UnknownRole,
                format!("unknown role '{}'", paragraph.role),
                location.path(".role"),
            ));
        }
        if paragraph.text.contains(['\n', '\r']) {
            return Err(EngineError::validation(
                ValidationCode::ParagraphContainsNewline,
                "paragraph text must not contain '\\n' or '\\r'",
                location.path(".text"),
            ));
        }
        if let Some(page) = &paragraph.page {
            if !self.template.has_named_page(page) {
                return Err(EngineError::validation(
                    ValidationCode::UnknownPage,
                    format!("unknown named page '{page}'"),
                    location.path(".page"),
                ));
            }
        }

        let order = self.next_order;
        self.next_order += 1;
        let utf16_len = if paragraph.text.is_ascii() {
            paragraph.text.len()
        } else {
            paragraph.text.encode_utf16().count()
        };
        self.paragraphs.insert(
            &paragraph.id,
            ParagraphInfo {
                flow,
                order,
                utf16_len,
            },
        );
        Ok(())
    }

    fn validate_table(&mut self, table: &'a Table, block_index: usize) -> Result<(), EngineError> {
        self.register_id(&table.id, Location::Block(block_index))?;
        if let Some(page) = &table.page {
            if !self.template.has_named_page(page) {
                return Err(EngineError::validation(
                    ValidationCode::UnknownPage,
                    format!("unknown named page '{page}'"),
                    Location::Block(block_index).path(".page"),
                ));
            }
        }

        let rows = &table.rows;
        if rows.is_empty() {
            return Err(EngineError::validation(
                ValidationCode::NonRectangularTable,
                "table must have at least one row",
                format!("blocks[{block_index}].rows"),
            ));
        }
        let width = rows[0].len();
        if width == 0 {
            return Err(EngineError::validation(
                ValidationCode::NonRectangularTable,
                "table must have at least one column",
                format!("blocks[{block_index}].rows[0]"),
            ));
        }
        for (r, row) in rows.iter().enumerate() {
            if row.len() != width {
                return Err(EngineError::validation(
                    ValidationCode::NonRectangularTable,
                    format!("row {r} has {} cells, expected {width}", row.len()),
                    format!("blocks[{block_index}].rows[{r}]"),
                ));
            }
        }

        // `covered_until[c]` is the first row not covered by a merged cell in
        // column `c`.
        let mut covered_until = vec![0usize; width];
        for (r, row) in rows.iter().enumerate() {
            for (c, slot) in row.iter().enumerate() {
                if covered_until[c] > r {
                    if slot.is_some() {
                        return Err(EngineError::validation(
                            ValidationCode::OverlappingCells,
                            "slot covered by a merged cell must be null",
                            cell_path(block_index, r, c, ""),
                        ));
                    }
                    continue;
                }
                let Some(cell) = slot else {
                    return Err(EngineError::validation(
                        ValidationCode::MissingCell,
                        "null slot is not covered by a merged cell",
                        cell_path(block_index, r, c, ""),
                    ));
                };

                let spans_valid = cell.row_span >= 1
                    && cell.col_span >= 1
                    && r.checked_add(cell.row_span)
                        .is_some_and(|end| end <= rows.len())
                    && c.checked_add(cell.col_span).is_some_and(|end| end <= width);
                if !spans_valid {
                    return Err(EngineError::validation(
                        ValidationCode::InvalidSpan,
                        format!(
                            "cell span {}x{} at ({r}, {c}) is invalid or out of bounds",
                            cell.row_span, cell.col_span
                        ),
                        cell_path(block_index, r, c, ""),
                    ));
                }
                for covered in covered_until.iter_mut().skip(c).take(cell.col_span) {
                    if *covered > r {
                        return Err(EngineError::validation(
                            ValidationCode::OverlappingCells,
                            "merged cell overlaps another merged cell",
                            cell_path(block_index, r, c, ""),
                        ));
                    }
                    *covered = r + cell.row_span;
                }

                if let Some(CellValue::Number(number)) = &cell.value {
                    if !number.is_finite() {
                        return Err(EngineError::validation(
                            ValidationCode::InvalidCellValue,
                            "cell value must be a finite number",
                            cell_path(block_index, r, c, ".value"),
                        ));
                    }
                }

                if cell.paragraphs.is_empty() {
                    return Err(EngineError::validation(
                        ValidationCode::EmptyCellParagraphs,
                        "table cell must contain at least one paragraph",
                        cell_path(block_index, r, c, ".paragraphs"),
                    ));
                }
                let flow = Flow::Cell {
                    block: block_index,
                    row: r,
                    column: c,
                };
                for (p, paragraph) in cell.paragraphs.iter().enumerate() {
                    self.validate_paragraph(
                        paragraph,
                        flow,
                        Location::CellParagraph {
                            block: block_index,
                            row: r,
                            column: c,
                            paragraph: p,
                        },
                    )?;
                }
            }
        }

        if let Some(widths) = &table.widths {
            if widths.len() != width {
                return Err(EngineError::validation(
                    ValidationCode::InvalidWidths,
                    format!("widths has {} entries, expected {width}", widths.len()),
                    format!("blocks[{block_index}].widths"),
                ));
            }
            for (column, width_value) in widths.iter().enumerate() {
                if !width_value.is_finite() || !(64.0..=4000.0).contains(width_value) {
                    return Err(EngineError::validation(
                        ValidationCode::InvalidWidths,
                        format!("column width {width_value} is outside [64, 4000]"),
                        format!("blocks[{block_index}].widths[{column}]"),
                    ));
                }
            }
        }

        if let Some(freeze) = &table.freeze {
            if freeze.rows > rows.len() {
                return Err(EngineError::validation(
                    ValidationCode::InvalidFreeze,
                    format!(
                        "frozen rows {} exceed row count {}",
                        freeze.rows,
                        rows.len()
                    ),
                    format!("blocks[{block_index}].freeze.rows"),
                ));
            }
            if freeze.columns > width {
                return Err(EngineError::validation(
                    ValidationCode::InvalidFreeze,
                    format!(
                        "frozen columns {} exceed column count {width}",
                        freeze.columns
                    ),
                    format!("blocks[{block_index}].freeze.columns"),
                ));
            }
        }

        Ok(())
    }

    fn locate_point(&self, point: &MarkPoint, path: &str) -> Result<&ParagraphInfo, EngineError> {
        let Some(info) = self.paragraphs.get(point.id.as_str()) else {
            return Err(EngineError::validation(
                ValidationCode::InvalidMarkEndpoint,
                format!("mark references unknown paragraph '{}'", point.id),
                path,
            ));
        };
        if point.offset > info.utf16_len {
            return Err(EngineError::validation(
                ValidationCode::InvalidMarkEndpoint,
                format!(
                    "mark offset {} exceeds paragraph length {} UTF-16 code units",
                    point.offset, info.utf16_len
                ),
                path,
            ));
        }
        Ok(info)
    }

    fn validate_mark(&self, mark: &Mark, index: usize) -> Result<(), EngineError> {
        let path = format!("marks[{index}]");
        let from = self.locate_point(&mark.from, &format!("{path}.from"))?;
        let to = self.locate_point(&mark.to, &format!("{path}.to"))?;
        if from.flow != to.flow {
            return Err(EngineError::validation(
                ValidationCode::MarkDifferentFlows,
                "mark endpoints must be in the same text flow",
                &path,
            ));
        }
        if from.order > to.order || (from.order == to.order && mark.from.offset >= mark.to.offset) {
            return Err(EngineError::validation(
                ValidationCode::MarkOutOfOrder,
                "mark must be strictly ordered (from < to)",
                &path,
            ));
        }
        Ok(())
    }
}

fn block_id(block: &Block) -> &str {
    match block {
        Block::Paragraph(paragraph) => &paragraph.id,
        Block::Table(table) => &table.id,
    }
}

fn find_paragraph_mut<'a>(doc: &'a mut Document, id: &str) -> Option<&'a mut Paragraph> {
    for block in &mut doc.blocks {
        match block {
            Block::Paragraph(paragraph) => {
                if paragraph.id == id {
                    return Some(paragraph);
                }
            }
            Block::Table(table) => {
                for row in &mut table.rows {
                    for cell in row.iter_mut().flatten() {
                        for paragraph in &mut cell.paragraphs {
                            if paragraph.id == id {
                                return Some(paragraph);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// Restyle one paragraph (top-level or inside a table cell) without changing
/// its identity or any mark anchors.
pub fn style_block(
    doc: &Document,
    template: &Template,
    id: &str,
    role: &str,
) -> Result<Document, EngineError> {
    doc.validate(template)?;
    if !template.has_role(role) {
        return Err(EngineError::NotFound {
            message: format!("unknown role '{role}'"),
        });
    }
    let mut next = doc.clone();
    let paragraph = find_paragraph_mut(&mut next, id).ok_or_else(|| EngineError::NotFound {
        message: format!("unknown paragraph id '{id}'"),
    })?;
    paragraph.role = role.to_string();
    // Changing to another existing role preserves every validation invariant.
    Ok(next)
}

/// Put a contiguous run of top-level blocks on a named page, or back on the
/// default page when `page` is `None`.
pub fn set_page(
    doc: &Document,
    template: &Template,
    first_id: &str,
    last_id: &str,
    page: Option<&str>,
) -> Result<Document, EngineError> {
    doc.validate(template)?;
    if let Some(name) = page {
        if !template.has_named_page(name) {
            return Err(EngineError::NotFound {
                message: format!("unknown named page '{name}'"),
            });
        }
    }
    let first = doc
        .blocks
        .iter()
        .position(|block| block_id(block) == first_id)
        .ok_or_else(|| EngineError::NotFound {
            message: format!("unknown block id '{first_id}'"),
        })?;
    let last = doc
        .blocks
        .iter()
        .position(|block| block_id(block) == last_id)
        .ok_or_else(|| EngineError::NotFound {
            message: format!("unknown block id '{last_id}'"),
        })?;
    if last < first {
        return Err(EngineError::NotFound {
            message: format!("unknown block range '{first_id}'..'{last_id}'"),
        });
    }
    let mut next = doc.clone();
    for block in &mut next.blocks[first..=last] {
        match block {
            Block::Paragraph(paragraph) => paragraph.page = page.map(str::to_string),
            Block::Table(table) => table.page = page.map(str::to_string),
        }
    }
    next.validate(template)?;
    Ok(next)
}

/// How one role or named page from the old template carries over.
enum NameMove {
    /// The same rule at the same template position under a new name.
    Renamed(String),
    /// The rule is gone; paragraphs fall back to `Body` or blocks to the
    /// default page.
    Reset,
}

/// Map names that disappeared from `before` to how they move in `after`.
///
/// A single removal paired with a single addition at the same position is
/// treated as a rename; otherwise the removed name resets to the fallback.
fn moved_names<'a>(
    before: impl Iterator<Item = &'a str>,
    after: impl Iterator<Item = &'a str>,
) -> HashMap<String, NameMove> {
    let old: Vec<&str> = before.collect();
    let new: Vec<&str> = after.collect();
    let gone: Vec<&str> = old
        .iter()
        .copied()
        .filter(|name| !new.contains(name))
        .collect();
    let added: Vec<&str> = new
        .iter()
        .copied()
        .filter(|name| !old.contains(name))
        .collect();
    let renamed = gone.len() == 1
        && added.len() == 1
        && old.iter().position(|&name| name == gone[0])
            == new.iter().position(|&name| name == added[0]);
    gone.into_iter()
        .map(|name| {
            let target = if renamed {
                NameMove::Renamed(added[0].to_string())
            } else {
                NameMove::Reset
            };
            (name.to_string(), target)
        })
        .collect()
}

fn apply_paragraph_moves(
    paragraph: &mut Paragraph,
    styles: &HashMap<String, NameMove>,
    pages: &HashMap<String, NameMove>,
) {
    if let Some(target) = styles.get(&paragraph.role) {
        paragraph.role = match target {
            NameMove::Renamed(to) => to.clone(),
            NameMove::Reset => "Body".to_string(),
        };
    }
    if let Some(page) = &paragraph.page {
        if let Some(target) = pages.get(page) {
            paragraph.page = match target {
                NameMove::Renamed(to) => Some(to.clone()),
                NameMove::Reset => None,
            };
        }
    }
}

/// A role that changed name when a new template was applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleRename {
    pub from: String,
    pub to: String,
    /// Top-level paragraphs carrying the role.
    pub paragraphs: usize,
    /// Table-cell paragraphs carrying the role.
    pub cells: usize,
    /// Up to [`MIGRATION_SAMPLE_LIMIT`] affected paragraph IDs, in order.
    pub sample_ids: Vec<String>,
}

/// A role missing from the new template whose paragraphs fell back to `Body`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleFallback {
    pub from: String,
    pub to: String,
    pub paragraphs: usize,
    pub cells: usize,
    pub sample_ids: Vec<String>,
}

/// A named page that changed name when a new template was applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRename {
    pub from: String,
    pub to: String,
    pub blocks: usize,
    pub sample_ids: Vec<String>,
}

/// A named page missing from the new template whose blocks returned to the
/// default page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageReset {
    pub from: String,
    pub blocks: usize,
    pub sample_ids: Vec<String>,
}

/// What applying a template changed about the document's roles and pages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateMigration {
    pub renamed_roles: Vec<RoleRename>,
    pub fallback_roles: Vec<RoleFallback>,
    pub renamed_pages: Vec<PageRename>,
    pub reset_pages: Vec<PageReset>,
}

/// How many affected IDs each migration entry lists.
pub const MIGRATION_SAMPLE_LIMIT: usize = 5;

impl TemplateMigration {
    /// Whether the template switch lost any assignment (role fallback or page
    /// reset). Renames are not losses.
    pub fn is_lossy(&self) -> bool {
        !self.fallback_roles.is_empty() || !self.reset_pages.is_empty()
    }

    /// Whether the switch changed anything at all.
    pub fn is_empty(&self) -> bool {
        self.renamed_roles.is_empty()
            && self.fallback_roles.is_empty()
            && self.renamed_pages.is_empty()
            && self.reset_pages.is_empty()
    }
}

fn push_sample(samples: &mut Vec<String>, id: &str) {
    if samples.len() < MIGRATION_SAMPLE_LIMIT {
        samples.push(id.to_string());
    }
}

/// Apply a new template source to `doc`, migrating removed roles to `Body`
/// (or to a renamed style) and removed named pages to the default page.
///
/// The returned document carries `new_source` as its template.
pub fn apply_template(doc: &Document, new_source: &str) -> Result<Document, EngineError> {
    apply_template_with_report(doc, new_source).map(|(next, _)| next)
}

/// Like [`apply_template`], also returning a [`TemplateMigration`] describing
/// every role fallback, rename, and page reset the switch caused, including
/// table-cell paragraphs.
pub fn apply_template_with_report(
    doc: &Document,
    new_source: &str,
) -> Result<(Document, TemplateMigration), EngineError> {
    let old_template = Template::parse(&doc.template)?;
    doc.validate(&old_template)?;
    let new_template = Template::parse(new_source)?;

    let style_moves = moved_names(old_template.style_names(), new_template.style_names());
    let page_moves = moved_names(
        old_template.page.named_page_names(),
        new_template.page.named_page_names(),
    );

    let mut report = TemplateMigration::default();
    // Preserve the old template's rule order in the report.
    let role_order: Vec<String> = old_template.style_names().map(str::to_string).collect();
    let page_order: Vec<String> = old_template
        .page
        .named_page_names()
        .map(str::to_string)
        .collect();

    let mut next = doc.clone();
    next.template = new_source.to_string();
    for block in &mut next.blocks {
        match block {
            Block::Paragraph(paragraph) => {
                record_role_move(
                    &mut report,
                    &style_moves,
                    &paragraph.role,
                    &paragraph.id,
                    false,
                );
                if let Some(page) = &paragraph.page {
                    record_page_move(&mut report, &page_moves, page, &paragraph.id);
                }
                apply_paragraph_moves(paragraph, &style_moves, &page_moves);
            }
            Block::Table(table) => {
                if let Some(page) = &table.page {
                    record_page_move(&mut report, &page_moves, page, &table.id);
                }
                if let Some(page) = &table.page {
                    if let Some(target) = page_moves.get(page) {
                        table.page = match target {
                            NameMove::Renamed(to) => Some(to.clone()),
                            NameMove::Reset => None,
                        };
                    }
                }
                for row in &mut table.rows {
                    for cell in row.iter_mut().flatten() {
                        for paragraph in &mut cell.paragraphs {
                            record_role_move(
                                &mut report,
                                &style_moves,
                                &paragraph.role,
                                &paragraph.id,
                                true,
                            );
                            apply_paragraph_moves(paragraph, &style_moves, &page_moves);
                        }
                    }
                }
            }
        }
    }
    // Keep the report in template order regardless of document order.
    let position = |order: &[String], name: &str| {
        order
            .iter()
            .position(|item| item == name)
            .unwrap_or(usize::MAX)
    };
    report
        .renamed_roles
        .sort_by_key(|entry| position(&role_order, &entry.from));
    report
        .fallback_roles
        .sort_by_key(|entry| position(&role_order, &entry.from));
    report
        .renamed_pages
        .sort_by_key(|entry| position(&page_order, &entry.from));
    report
        .reset_pages
        .sort_by_key(|entry| position(&page_order, &entry.from));
    next.validate(&new_template)?;
    Ok((next, report))
}

fn record_role_move(
    report: &mut TemplateMigration,
    moves: &HashMap<String, NameMove>,
    role: &str,
    id: &str,
    in_cell: bool,
) {
    let Some(movement) = moves.get(role) else {
        return;
    };
    match movement {
        NameMove::Renamed(to) => {
            if let Some(entry) = report
                .renamed_roles
                .iter_mut()
                .find(|entry| entry.from == role)
            {
                if in_cell {
                    entry.cells += 1;
                } else {
                    entry.paragraphs += 1;
                }
                push_sample(&mut entry.sample_ids, id);
            } else {
                let mut sample_ids = Vec::new();
                push_sample(&mut sample_ids, id);
                report.renamed_roles.push(RoleRename {
                    from: role.to_string(),
                    to: to.clone(),
                    paragraphs: usize::from(!in_cell),
                    cells: usize::from(in_cell),
                    sample_ids,
                });
            }
        }
        NameMove::Reset => {
            if let Some(entry) = report
                .fallback_roles
                .iter_mut()
                .find(|entry| entry.from == role)
            {
                if in_cell {
                    entry.cells += 1;
                } else {
                    entry.paragraphs += 1;
                }
                push_sample(&mut entry.sample_ids, id);
            } else {
                let mut sample_ids = Vec::new();
                push_sample(&mut sample_ids, id);
                report.fallback_roles.push(RoleFallback {
                    from: role.to_string(),
                    to: "Body".to_string(),
                    paragraphs: usize::from(!in_cell),
                    cells: usize::from(in_cell),
                    sample_ids,
                });
            }
        }
    }
}

fn record_page_move(
    report: &mut TemplateMigration,
    moves: &HashMap<String, NameMove>,
    page: &str,
    id: &str,
) {
    let Some(movement) = moves.get(page) else {
        return;
    };
    match movement {
        NameMove::Renamed(to) => {
            if let Some(entry) = report
                .renamed_pages
                .iter_mut()
                .find(|entry| entry.from == page)
            {
                entry.blocks += 1;
                push_sample(&mut entry.sample_ids, id);
            } else {
                let mut sample_ids = Vec::new();
                push_sample(&mut sample_ids, id);
                report.renamed_pages.push(PageRename {
                    from: page.to_string(),
                    to: to.clone(),
                    blocks: 1,
                    sample_ids,
                });
            }
        }
        NameMove::Reset => {
            if let Some(entry) = report
                .reset_pages
                .iter_mut()
                .find(|entry| entry.from == page)
            {
                entry.blocks += 1;
                push_sample(&mut entry.sample_ids, id);
            } else {
                let mut sample_ids = Vec::new();
                push_sample(&mut sample_ids, id);
                report.reset_pages.push(PageReset {
                    from: page.to_string(),
                    blocks: 1,
                    sample_ids,
                });
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ParagraphLocation {
    flow: Flow,
    order: usize,
    utf16_len: usize,
}

fn paragraph_locations(doc: &Document) -> HashMap<&str, ParagraphLocation> {
    let mut locations = HashMap::new();
    let mut order = 0usize;
    for (block_index, block) in doc.blocks.iter().enumerate() {
        match block {
            Block::Paragraph(paragraph) => {
                locations.insert(
                    paragraph.id.as_str(),
                    ParagraphLocation {
                        flow: Flow::Prose,
                        order,
                        utf16_len: paragraph.text.encode_utf16().count(),
                    },
                );
                order += 1;
            }
            Block::Table(table) => {
                for (row_index, row) in table.rows.iter().enumerate() {
                    for (column_index, slot) in row.iter().enumerate() {
                        if let Some(cell) = slot {
                            let flow = Flow::Cell {
                                block: block_index,
                                row: row_index,
                                column: column_index,
                            };
                            for paragraph in &cell.paragraphs {
                                locations.insert(
                                    paragraph.id.as_str(),
                                    ParagraphLocation {
                                        flow,
                                        order,
                                        utf16_len: paragraph.text.encode_utf16().count(),
                                    },
                                );
                                order += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    locations
}

fn mark_key(
    point: &MarkPoint,
    locations: &HashMap<&str, ParagraphLocation>,
) -> Result<(usize, usize), EngineError> {
    let Some(location) = locations.get(point.id.as_str()) else {
        return Err(EngineError::validation(
            ValidationCode::InvalidMarkEndpoint,
            format!("mark references unknown paragraph '{}'", point.id),
            "marks",
        ));
    };
    Ok((location.order, point.offset))
}

/// Toggle an inline mark over a range in a single text flow.
///
/// Matches the prototype's merge/split semantics: a fully covered existing
/// mark of the same kind is removed (splitting leftovers on either side);
/// partially overlapping marks are merged into the new range.
pub fn toggle_mark(
    doc: &Document,
    template: &Template,
    from: MarkPoint,
    to: MarkPoint,
    kind: MarkKind,
) -> Result<Document, EngineError> {
    doc.validate(template)?;
    let locations = paragraph_locations(doc);

    let Some(from_location) = locations.get(from.id.as_str()) else {
        return Err(EngineError::validation(
            ValidationCode::InvalidMarkEndpoint,
            format!("mark references unknown paragraph '{}'", from.id),
            "marks.from",
        ));
    };
    if from.offset > from_location.utf16_len {
        return Err(EngineError::validation(
            ValidationCode::InvalidMarkEndpoint,
            format!(
                "mark offset {} exceeds paragraph length {} UTF-16 code units",
                from.offset, from_location.utf16_len
            ),
            "marks.from",
        ));
    }
    let Some(to_location) = locations.get(to.id.as_str()) else {
        return Err(EngineError::validation(
            ValidationCode::InvalidMarkEndpoint,
            format!("mark references unknown paragraph '{}'", to.id),
            "marks.to",
        ));
    };
    if to.offset > to_location.utf16_len {
        return Err(EngineError::validation(
            ValidationCode::InvalidMarkEndpoint,
            format!(
                "mark offset {} exceeds paragraph length {} UTF-16 code units",
                to.offset, to_location.utf16_len
            ),
            "marks.to",
        ));
    }
    if from_location.flow != to_location.flow {
        return Err(EngineError::validation(
            ValidationCode::MarkDifferentFlows,
            "mark endpoints must be in the same text flow",
            "marks",
        ));
    }
    let from_key = (from_location.order, from.offset);
    let to_key = (to_location.order, to.offset);
    if from_key >= to_key {
        return Err(EngineError::validation(
            ValidationCode::MarkOutOfOrder,
            "mark must be strictly ordered (from < to)",
            "marks",
        ));
    }

    let target_flow = from_location.flow;
    let mut start = from.clone();
    let mut start_key = from_key;
    let mut end = to.clone();
    let mut end_key = to_key;
    let mut remove = false;
    let mut marks = Vec::with_capacity(doc.marks.len() + 1);

    for mark in &doc.marks {
        let mark_flow = locations
            .get(mark.from.id.as_str())
            .map(|location| location.flow);
        if mark.kind != kind || mark_flow != Some(target_flow) {
            marks.push(mark.clone());
            continue;
        }
        let mark_from = mark_key(&mark.from, &locations)?;
        let mark_to = mark_key(&mark.to, &locations)?;
        if mark_to < from_key || mark_from > to_key {
            marks.push(mark.clone());
            continue;
        }
        if mark_from <= from_key && mark_to >= to_key {
            remove = true;
            if mark_from < from_key {
                marks.push(Mark {
                    kind,
                    from: mark.from.clone(),
                    to: from.clone(),
                });
            }
            if mark_to > to_key {
                marks.push(Mark {
                    kind,
                    from: to.clone(),
                    to: mark.to.clone(),
                });
            }
        } else {
            if mark_from < start_key {
                start = mark.from.clone();
                start_key = mark_from;
            }
            if mark_to > end_key {
                end = mark.to.clone();
                end_key = mark_to;
            }
        }
    }
    if !remove {
        marks.push(Mark {
            kind,
            from: start,
            to: end,
        });
    }

    let mut next = doc.clone();
    next.marks = marks;
    next.validate(template)?;
    Ok(next)
}

/// What replacing a paragraph's text did to the inline marks anchored in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextEditReport {
    /// Marks whose endpoint in the paragraph actually shifted because the old
    /// text survived intact at one position in the new text (a surviving
    /// prefix or suffix with shift 0 counts as kept, not moved).
    pub marks_moved: usize,
    /// Marks dropped because the old text could not be located unambiguously
    /// in the new text.
    pub marks_dropped: usize,
    /// UTF-16 offset the surviving old text moved to, when `marks_moved > 0`.
    pub mark_shift: usize,
}

/// Replace a paragraph's text and keep its inline marks honest.
///
/// If the old text appears exactly once in the new text (a prefix or suffix
/// insertion, or an insertion inside it), marks anchored in the paragraph
/// shift by the old text's new offset. Otherwise — a rewrite — every mark
/// touching the paragraph is dropped rather than left on unrelated words.
/// Paragraph text must not contain line breaks.
pub fn set_paragraph_text(
    doc: &Document,
    template: &Template,
    id: &str,
    text: &str,
) -> Result<Document, EngineError> {
    set_paragraph_text_with_report(doc, template, id, text).map(|(next, _)| next)
}

/// Like [`set_paragraph_text`], also returning a [`TextEditReport`] saying how
/// many marks moved or were dropped.
pub fn set_paragraph_text_with_report(
    doc: &Document,
    template: &Template,
    id: &str,
    text: &str,
) -> Result<(Document, TextEditReport), EngineError> {
    doc.validate(template)?;
    if text.contains(['\n', '\r']) {
        return Err(EngineError::validation(
            ValidationCode::ParagraphContainsNewline,
            "paragraph text must not contain '\\n' or '\\r'",
            format!("paragraph '{id}'.text"),
        ));
    }
    let mut next = doc.clone();
    let Some(paragraph) = find_paragraph_mut(&mut next, id) else {
        return Err(EngineError::NotFound {
            message: format!("unknown paragraph id '{id}'"),
        });
    };
    let old_text = paragraph.text.clone();
    paragraph.text = text.to_string();
    let mut report = TextEditReport::default();
    if old_text == text {
        next.validate(template)?;
        return Ok((next, report));
    }

    // Where the old text landed in the new text, if unambiguously once.
    let shift = if old_text.is_empty() {
        // An empty paragraph cannot anchor a mark, so nothing to move.
        Some(0)
    } else {
        let mut matches = text.match_indices(old_text.as_str());
        match (matches.next(), matches.next()) {
            (Some((byte, _)), None) => Some(text[..byte].encode_utf16().count()),
            _ => None,
        }
    };

    match shift {
        Some(shift) => {
            for mark in &mut next.marks {
                if mark.from.id == id || mark.to.id == id {
                    if shift > 0 {
                        report.marks_moved += 1;
                    }
                    if mark.from.id == id {
                        mark.from.offset += shift;
                    }
                    if mark.to.id == id {
                        mark.to.offset += shift;
                    }
                }
            }
            report.mark_shift = shift;
        }
        None => {
            let before = next.marks.len();
            next.marks
                .retain(|mark| mark.from.id != id && mark.to.id != id);
            report.marks_dropped = before - next.marks.len();
        }
    }
    next.validate(template)?;
    Ok((next, report))
}

/// Insert a new top-level paragraph after the block `after_id`, returning the
/// new document and the new paragraph's ID.
///
/// The new paragraph inherits the page of the block it follows and uses the
/// first free `pN` ID. `role` must name a style rule in `template`.
pub fn insert_paragraph(
    doc: &Document,
    template: &Template,
    after_id: &str,
    role: &str,
    text: &str,
) -> Result<(Document, String), EngineError> {
    doc.validate(template)?;
    if !template.has_role(role) {
        return Err(EngineError::NotFound {
            message: format!("unknown role '{role}'"),
        });
    }
    if text.contains(['\n', '\r']) {
        return Err(EngineError::validation(
            ValidationCode::ParagraphContainsNewline,
            "paragraph text must not contain '\\n' or '\\r'",
            "paragraph.text",
        ));
    }
    let index = doc
        .blocks
        .iter()
        .position(|block| block_id(block) == after_id)
        .ok_or_else(|| EngineError::NotFound {
            message: format!("unknown insertion target '{after_id}'"),
        })?;
    let page = match &doc.blocks[index] {
        Block::Paragraph(paragraph) => paragraph.page.clone(),
        Block::Table(table) => table.page.clone(),
    };
    let id = crate::tables::IdAllocator::for_document(doc).next("p");
    let mut next = doc.clone();
    next.blocks.insert(
        index + 1,
        Block::Paragraph(Paragraph {
            id: id.clone(),
            role: role.to_string(),
            text: text.to_string(),
            page,
        }),
    );
    next.validate(template)?;
    Ok((next, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_ROLES: &[&str] = &["Body", "Title", "Note"];
    const TEST_PAGES: &[&str] = &["Landscape"];

    struct TestTemplate;

    impl TemplateContext for TestTemplate {
        fn has_role(&self, role: &str) -> bool {
            TEST_ROLES.contains(&role)
        }

        fn has_named_page(&self, page: &str) -> bool {
            TEST_PAGES.contains(&page)
        }
    }

    fn paragraph(id: &str, role: &str, text: &str) -> Paragraph {
        Paragraph {
            id: id.to_string(),
            role: role.to_string(),
            text: text.to_string(),
            page: None,
        }
    }

    fn cell(row_span: usize, col_span: usize, paragraphs: Vec<Paragraph>) -> Cell {
        Cell {
            row_span,
            col_span,
            value: None,
            paragraphs,
        }
    }

    fn valid_document() -> Document {
        Document::new(
            "Page { size: A4; orientation: portrait; }\nBody { font-size: 13pt; }",
            vec![
                Block::Paragraph(paragraph("p1", "Title", "Water Supply Proposal")),
                Block::Paragraph(paragraph("p2", "Body", "Prepared for...")),
                Block::Table(Table {
                    id: "t1".to_string(),
                    page: Some("Landscape".to_string()),
                    widths: Some(vec![120.0, 180.0]),
                    freeze: Some(Freeze {
                        rows: 1,
                        columns: 0,
                    }),
                    rows: vec![vec![
                        Some(Cell {
                            row_span: 1,
                            col_span: 2,
                            value: Some(CellValue::Number(0.12)),
                            paragraphs: vec![paragraph("p3", "Body", "12.0%")],
                        }),
                        None,
                    ]],
                }),
            ],
            vec![Mark {
                kind: MarkKind::Bold,
                from: MarkPoint {
                    id: "p2".to_string(),
                    offset: 0,
                },
                to: MarkPoint {
                    id: "p2".to_string(),
                    offset: 8,
                },
            }],
        )
    }

    fn assert_code(result: Result<(), EngineError>, code: ValidationCode) {
        match result {
            Err(err) => assert_eq!(err.validation_code(), Some(code), "unexpected error: {err}"),
            Ok(()) => panic!("expected validation error {code:?}, but validation passed"),
        }
    }

    #[test]
    fn valid_document_passes_validation() {
        valid_document().validate(&TestTemplate).unwrap();
    }

    #[test]
    fn json_round_trip_matches_schema() {
        let doc = valid_document();
        let json = doc.to_json_pretty().unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert_eq!(value["version"], 2);
        assert!(value["template"].is_string());
        assert_eq!(value["blocks"][0]["type"], "paragraph");
        assert_eq!(value["blocks"][0]["id"], "p1");
        assert_eq!(value["blocks"][0]["role"], "Title");
        assert_eq!(value["blocks"][0]["text"], "Water Supply Proposal");
        assert!(value["blocks"][0].get("page").is_none());

        let table = &value["blocks"][2];
        assert_eq!(table["type"], "table");
        assert_eq!(table["id"], "t1");
        assert_eq!(table["page"], "Landscape");
        assert_eq!(table["widths"], serde_json::json!([120.0, 180.0]));
        assert_eq!(
            table["freeze"],
            serde_json::json!({"rows": 1, "columns": 0})
        );
        assert_eq!(table["rows"][0][0]["rowSpan"], 1);
        assert_eq!(table["rows"][0][0]["colSpan"], 2);
        assert_eq!(table["rows"][0][0]["value"], 0.12);
        assert_eq!(table["rows"][0][0]["paragraphs"][0]["id"], "p3");
        assert!(table["rows"][0][1].is_null());

        assert_eq!(value["marks"][0]["kind"], "bold");
        assert_eq!(value["marks"][0]["from"]["id"], "p2");
        assert_eq!(value["marks"][0]["from"]["offset"], 0);
        assert_eq!(value["marks"][0]["to"]["offset"], 8);

        let decoded: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, doc);
        decoded.validate(&TestTemplate).unwrap();
    }

    #[test]
    fn spec_example_json_deserializes_and_validates() {
        // The §5.2 example as written has a 1x1 cell next to a `null` slot, so
        // that null is uncovered and fails the missing-cell invariant (the
        // prototype rejects it too). Widening the cell to `colSpan: 2` makes
        // the null a covered slot and satisfies every invariant.
        let json = r#"{
            "version": 2,
            "template": "Page { size: A4; orientation: portrait; }\nBody { font-size: 13pt; }",
            "blocks": [
                { "type": "paragraph", "id": "p1", "role": "Title", "text": "Water Supply Proposal" },
                { "type": "paragraph", "id": "p2", "role": "Body", "text": "Prepared for..." },
                {
                    "type": "table",
                    "id": "t1",
                    "page": "Landscape",
                    "widths": [120, 180],
                    "freeze": { "rows": 1, "columns": 0 },
                    "rows": [
                        [
                            {
                                "rowSpan": 1,
                                "colSpan": 1,
                                "value": 0.12,
                                "paragraphs": [{ "type": "paragraph", "id": "p3", "role": "Body", "text": "12.0%" }]
                            },
                            null
                        ]
                    ]
                }
            ],
            "marks": [
                {
                    "kind": "bold",
                    "from": { "id": "p2", "offset": 0 },
                    "to": { "id": "p2", "offset": 8 }
                }
            ]
        }"#;

        let as_written = Document::from_json(json).unwrap();
        assert_code(
            as_written.validate(&TestTemplate),
            ValidationCode::MissingCell,
        );

        let doc = Document::from_json(&json.replace("\"colSpan\": 1", "\"colSpan\": 2")).unwrap();
        doc.validate(&TestTemplate).unwrap();

        let Block::Table(table) = &doc.blocks[2] else {
            panic!("expected table block");
        };
        assert_eq!(table.widths, Some(vec![120.0, 180.0]));
        assert_eq!(
            table.rows[0][0].as_ref().unwrap().value,
            Some(CellValue::Number(0.12))
        );
    }

    #[test]
    fn cell_value_scalar_types() {
        let json = r#"{
            "version": 2,
            "template": "Body {}",
            "blocks": [{
                "type": "table",
                "id": "t1",
                "rows": [[
                    { "rowSpan": 1, "colSpan": 1, "value": true,
                      "paragraphs": [{ "type": "paragraph", "id": "a", "role": "Body", "text": "yes" }] },
                    { "rowSpan": 1, "colSpan": 1, "value": 12,
                      "paragraphs": [{ "type": "paragraph", "id": "b", "role": "Body", "text": "twelve" }] },
                    { "rowSpan": 1, "colSpan": 1, "value": "label",
                      "paragraphs": [{ "type": "paragraph", "id": "c", "role": "Body", "text": "text" }] },
                    { "rowSpan": 1, "colSpan": 1, "value": null,
                      "paragraphs": [{ "type": "paragraph", "id": "d", "role": "Body", "text": "none" }] }
                ]]
            }],
            "marks": []
        }"#;

        let doc = Document::from_json(json).unwrap();
        doc.validate(&TestTemplate).unwrap();
        let Block::Table(table) = &doc.blocks[0] else {
            panic!("expected table block");
        };
        let values: Vec<_> = table.rows[0]
            .iter()
            .map(|slot| slot.as_ref().unwrap().value.clone())
            .collect();
        assert_eq!(
            values,
            vec![
                Some(CellValue::Bool(true)),
                Some(CellValue::Number(12.0)),
                Some(CellValue::String("label".to_string())),
                None,
            ]
        );

        let round_trip = Document::from_json(&doc.to_json().unwrap()).unwrap();
        assert_eq!(round_trip, doc);
    }

    #[test]
    fn unsupported_version_fails() {
        let mut doc = valid_document();
        doc.version = 1;
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::UnsupportedVersion,
        );

        doc.version = 3;
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::UnsupportedVersion,
        );
    }

    #[test]
    fn empty_blocks_fails() {
        let doc = Document::new("", vec![], vec![]);
        assert_code(doc.validate(&TestTemplate), ValidationCode::EmptyBlocks);
    }

    #[test]
    fn empty_or_whitespace_id_fails() {
        let mut doc = valid_document();
        doc.blocks[0] = Block::Paragraph(paragraph("", "Title", "x"));
        assert_code(doc.validate(&TestTemplate), ValidationCode::InvalidId);

        let mut doc = valid_document();
        doc.blocks[0] = Block::Paragraph(paragraph("   ", "Title", "x"));
        assert_code(doc.validate(&TestTemplate), ValidationCode::InvalidId);

        let mut doc = valid_document();
        doc.blocks[2] = Block::Table(Table {
            id: "".to_string(),
            page: None,
            widths: None,
            freeze: None,
            rows: vec![vec![Some(cell(1, 1, vec![paragraph("p3", "Body", "x")]))]],
        });
        assert_code(doc.validate(&TestTemplate), ValidationCode::InvalidId);

        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().paragraphs[0].id = String::new();
        assert_code(doc.validate(&TestTemplate), ValidationCode::InvalidId);
    }

    #[test]
    fn duplicate_id_fails_across_blocks_and_cells() {
        let mut doc = valid_document();
        doc.blocks[1] = Block::Paragraph(paragraph("p1", "Body", "dup"));
        assert_code(doc.validate(&TestTemplate), ValidationCode::DuplicateId);

        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().paragraphs[0].id = "t1".to_string();
        assert_code(doc.validate(&TestTemplate), ValidationCode::DuplicateId);

        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().paragraphs[0].id = "p2".to_string();
        assert_code(doc.validate(&TestTemplate), ValidationCode::DuplicateId);
    }

    #[test]
    fn unknown_role_fails() {
        let mut doc = valid_document();
        doc.blocks[0] = Block::Paragraph(paragraph("p1", "Missing", "x"));
        assert_code(doc.validate(&TestTemplate), ValidationCode::UnknownRole);

        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().paragraphs[0].role = "Missing".to_string();
        assert_code(doc.validate(&TestTemplate), ValidationCode::UnknownRole);
    }

    #[test]
    fn unknown_page_fails() {
        let mut doc = valid_document();
        doc.blocks[0] = Block::Paragraph(Paragraph {
            page: Some("Portrait".to_string()),
            ..paragraph("p1", "Title", "x")
        });
        assert_code(doc.validate(&TestTemplate), ValidationCode::UnknownPage);

        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.page = Some("Portrait".to_string());
        assert_code(doc.validate(&TestTemplate), ValidationCode::UnknownPage);

        let mut doc = valid_document();
        doc.blocks[1] = Block::Paragraph(Paragraph {
            page: Some("Landscape".to_string()),
            ..paragraph("p2", "Body", "x")
        });
        doc.marks.clear();
        doc.validate(&TestTemplate).unwrap();
    }

    #[test]
    fn paragraph_newlines_fail() {
        for bad in ["line\nbreak", "carriage\rreturn", "lone\r", "trailing\n"] {
            let mut doc = valid_document();
            doc.blocks[1] = Block::Paragraph(paragraph("p2", "Body", bad));
            doc.marks.clear();
            assert_code(
                doc.validate(&TestTemplate),
                ValidationCode::ParagraphContainsNewline,
            );
        }

        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().paragraphs[0].text = "a\nb".to_string();
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::ParagraphContainsNewline,
        );
    }

    #[test]
    fn non_rectangular_tables_fail() {
        let make = |rows| {
            let mut doc = valid_document();
            let Block::Table(table) = &mut doc.blocks[2] else {
                unreachable!()
            };
            table.rows = rows;
            table.widths = None;
            table.freeze = None;
            doc
        };

        assert_code(
            make(vec![]).validate(&TestTemplate),
            ValidationCode::NonRectangularTable,
        );
        assert_code(
            make(vec![vec![]]).validate(&TestTemplate),
            ValidationCode::NonRectangularTable,
        );
        assert_code(
            make(vec![
                vec![Some(cell(1, 1, vec![paragraph("a", "Body", "x")]))],
                vec![
                    Some(cell(1, 1, vec![paragraph("b", "Body", "y")])),
                    Some(cell(1, 1, vec![paragraph("c", "Body", "z")])),
                ],
            ])
            .validate(&TestTemplate),
            ValidationCode::NonRectangularTable,
        );
    }

    #[test]
    fn missing_cell_slot_fails() {
        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().col_span = 1;
        table.rows[0][1] = None;
        assert_code(doc.validate(&TestTemplate), ValidationCode::MissingCell);
    }

    #[test]
    fn empty_cell_paragraphs_fails() {
        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().paragraphs.clear();
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::EmptyCellParagraphs,
        );
    }

    #[test]
    fn invalid_spans_fail() {
        let set_span = |row_span, col_span| {
            let mut doc = valid_document();
            let Block::Table(table) = &mut doc.blocks[2] else {
                unreachable!()
            };
            let c = table.rows[0][0].as_mut().unwrap();
            c.row_span = row_span;
            c.col_span = col_span;
            doc
        };

        assert_code(
            set_span(0, 1).validate(&TestTemplate),
            ValidationCode::InvalidSpan,
        );
        assert_code(
            set_span(1, 0).validate(&TestTemplate),
            ValidationCode::InvalidSpan,
        );
        assert_code(
            set_span(2, 1).validate(&TestTemplate),
            ValidationCode::InvalidSpan,
        );
        assert_code(
            set_span(1, 3).validate(&TestTemplate),
            ValidationCode::InvalidSpan,
        );
        assert_code(
            set_span(usize::MAX, 1).validate(&TestTemplate),
            ValidationCode::InvalidSpan,
        );
    }

    #[test]
    fn overlapping_cells_fail() {
        // A non-null slot inside a merged cell's span.
        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows = vec![
            vec![
                Some(cell(2, 1, vec![paragraph("a", "Body", "x")])),
                Some(cell(1, 1, vec![paragraph("b", "Body", "y")])),
            ],
            vec![
                Some(cell(1, 1, vec![paragraph("c", "Body", "z")])),
                Some(cell(1, 1, vec![paragraph("d", "Body", "w")])),
            ],
        ];
        table.widths = None;
        table.freeze = None;
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::OverlappingCells,
        );

        // A merged cell spanning into a column already covered by another.
        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows = vec![
            vec![
                Some(cell(1, 1, vec![paragraph("a", "Body", "x")])),
                Some(cell(2, 2, vec![paragraph("b", "Body", "y")])),
                None,
            ],
            vec![
                Some(cell(1, 2, vec![paragraph("c", "Body", "z")])),
                None,
                None,
            ],
        ];
        table.widths = None;
        table.freeze = None;
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::OverlappingCells,
        );
    }

    #[test]
    fn valid_merged_cell_layout_passes() {
        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows = vec![
            vec![
                Some(cell(2, 2, vec![paragraph("a", "Body", "spans")])),
                None,
                Some(cell(1, 1, vec![paragraph("b", "Body", "r0c2")])),
            ],
            vec![
                None,
                None,
                Some(cell(1, 1, vec![paragraph("c", "Body", "r1c2")])),
            ],
        ];
        table.widths = Some(vec![64.0, 100.0, 4000.0]);
        table.freeze = Some(Freeze {
            rows: 2,
            columns: 3,
        });
        doc.validate(&TestTemplate).unwrap();
    }

    #[test]
    fn invalid_widths_fail() {
        let set_widths = |widths: Option<Vec<f64>>| {
            let mut doc = valid_document();
            let Block::Table(table) = &mut doc.blocks[2] else {
                unreachable!()
            };
            table.widths = widths;
            doc
        };

        assert_code(
            set_widths(Some(vec![120.0])).validate(&TestTemplate),
            ValidationCode::InvalidWidths,
        );
        assert_code(
            set_widths(Some(vec![120.0, 180.0, 200.0])).validate(&TestTemplate),
            ValidationCode::InvalidWidths,
        );
        assert_code(
            set_widths(Some(vec![63.99, 180.0])).validate(&TestTemplate),
            ValidationCode::InvalidWidths,
        );
        assert_code(
            set_widths(Some(vec![120.0, 4000.01])).validate(&TestTemplate),
            ValidationCode::InvalidWidths,
        );
        assert_code(
            set_widths(Some(vec![f64::NAN, 180.0])).validate(&TestTemplate),
            ValidationCode::InvalidWidths,
        );
        assert_code(
            set_widths(Some(vec![f64::INFINITY, 180.0])).validate(&TestTemplate),
            ValidationCode::InvalidWidths,
        );

        set_widths(Some(vec![64.0, 4000.0]))
            .validate(&TestTemplate)
            .unwrap();
        set_widths(None).validate(&TestTemplate).unwrap();
    }

    #[test]
    fn invalid_freeze_fails() {
        let set_freeze = |freeze: Option<Freeze>| {
            let mut doc = valid_document();
            let Block::Table(table) = &mut doc.blocks[2] else {
                unreachable!()
            };
            table.freeze = freeze;
            doc
        };

        assert_code(
            set_freeze(Some(Freeze {
                rows: 2,
                columns: 0,
            }))
            .validate(&TestTemplate),
            ValidationCode::InvalidFreeze,
        );
        assert_code(
            set_freeze(Some(Freeze {
                rows: 0,
                columns: 3,
            }))
            .validate(&TestTemplate),
            ValidationCode::InvalidFreeze,
        );

        set_freeze(Some(Freeze {
            rows: 0,
            columns: 0,
        }))
        .validate(&TestTemplate)
        .unwrap();
        set_freeze(Some(Freeze {
            rows: 1,
            columns: 2,
        }))
        .validate(&TestTemplate)
        .unwrap();
        set_freeze(None).validate(&TestTemplate).unwrap();
    }

    #[test]
    fn non_finite_cell_value_fails() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut doc = valid_document();
            let Block::Table(table) = &mut doc.blocks[2] else {
                unreachable!()
            };
            table.rows[0][0].as_mut().unwrap().value = Some(CellValue::Number(bad));
            assert_code(
                doc.validate(&TestTemplate),
                ValidationCode::InvalidCellValue,
            );
        }
    }

    #[test]
    fn invalid_mark_endpoints_fail() {
        let make_mark = |from: (&str, usize), to: (&str, usize)| {
            let mut doc = valid_document();
            doc.marks = vec![Mark {
                kind: MarkKind::Italic,
                from: MarkPoint {
                    id: from.0.to_string(),
                    offset: from.1,
                },
                to: MarkPoint {
                    id: to.0.to_string(),
                    offset: to.1,
                },
            }];
            doc
        };

        // Unknown paragraph id.
        assert_code(
            make_mark(("nope", 0), ("p2", 1)).validate(&TestTemplate),
            ValidationCode::InvalidMarkEndpoint,
        );
        // A table id is not a paragraph.
        assert_code(
            make_mark(("t1", 0), ("p2", 1)).validate(&TestTemplate),
            ValidationCode::InvalidMarkEndpoint,
        );
        // Offset past the end of "Prepared for..." (15 UTF-16 units).
        assert_code(
            make_mark(("p2", 0), ("p2", 16)).validate(&TestTemplate),
            ValidationCode::InvalidMarkEndpoint,
        );
        make_mark(("p2", 0), ("p2", 15))
            .validate(&TestTemplate)
            .unwrap();
    }

    #[test]
    fn mark_offsets_are_utf16_code_units() {
        // "a😀b": 3 scalar values, 4 UTF-16 code units.
        let mut doc = valid_document();
        doc.blocks[1] = Block::Paragraph(paragraph("p2", "Body", "a😀b"));
        doc.marks = vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: "p2".to_string(),
                offset: 1,
            },
            to: MarkPoint {
                id: "p2".to_string(),
                offset: 3,
            },
        }];
        doc.validate(&TestTemplate).unwrap();

        doc.marks[0].to.offset = 4;
        doc.validate(&TestTemplate).unwrap();

        doc.marks[0].to.offset = 5;
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::InvalidMarkEndpoint,
        );
    }

    #[test]
    fn mark_order_must_be_strict() {
        let set_mark = |from: usize, to: usize| {
            let mut doc = valid_document();
            doc.marks[0].from.offset = from;
            doc.marks[0].to.offset = to;
            doc
        };

        assert_code(
            set_mark(5, 5).validate(&TestTemplate),
            ValidationCode::MarkOutOfOrder,
        );
        assert_code(
            set_mark(6, 5).validate(&TestTemplate),
            ValidationCode::MarkOutOfOrder,
        );
        set_mark(0, 1).validate(&TestTemplate).unwrap();
    }

    #[test]
    fn mark_across_paragraphs_in_same_flow_passes() {
        let mut doc = valid_document();
        doc.marks = vec![Mark {
            kind: MarkKind::Underline,
            from: MarkPoint {
                id: "p1".to_string(),
                offset: 5,
            },
            to: MarkPoint {
                id: "p2".to_string(),
                offset: 0,
            },
        }];
        doc.validate(&TestTemplate).unwrap();

        // Reversed paragraph order fails even with in-range offsets.
        doc.marks[0].from = MarkPoint {
            id: "p2".to_string(),
            offset: 0,
        };
        doc.marks[0].to = MarkPoint {
            id: "p1".to_string(),
            offset: 5,
        };
        assert_code(doc.validate(&TestTemplate), ValidationCode::MarkOutOfOrder);
    }

    #[test]
    fn mark_endpoints_must_share_a_flow() {
        // Top-level prose to a table cell paragraph.
        let mut doc = valid_document();
        doc.marks = vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: "p2".to_string(),
                offset: 0,
            },
            to: MarkPoint {
                id: "p3".to_string(),
                offset: 1,
            },
        }];
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::MarkDifferentFlows,
        );

        // Two paragraphs in the same cell share a flow.
        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        let c = table.rows[0][0].as_mut().unwrap();
        c.paragraphs.push(paragraph("p4", "Body", "second"));
        doc.marks = vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: "p3".to_string(),
                offset: 1,
            },
            to: MarkPoint {
                id: "p4".to_string(),
                offset: 2,
            },
        }];
        doc.validate(&TestTemplate).unwrap();

        // Different cells are different flows.
        let mut doc = valid_document();
        let Block::Table(table) = &mut doc.blocks[2] else {
            unreachable!()
        };
        table.rows[0][0].as_mut().unwrap().col_span = 1;
        table.rows[0][1] = Some(cell(1, 1, vec![paragraph("p4", "Body", "other")]));
        doc.marks = vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: "p3".to_string(),
                offset: 0,
            },
            to: MarkPoint {
                id: "p4".to_string(),
                offset: 1,
            },
        }];
        assert_code(
            doc.validate(&TestTemplate),
            ValidationCode::MarkDifferentFlows,
        );
    }

    #[test]
    fn invalid_mark_kind_fails_deserialization() {
        let json = r#"{
            "version": 2,
            "template": "Body {}",
            "blocks": [{ "type": "paragraph", "id": "p1", "role": "Body", "text": "hello" }],
            "marks": [{
                "kind": "strikethrough",
                "from": { "id": "p1", "offset": 0 },
                "to": { "id": "p1", "offset": 1 }
            }]
        }"#;
        let err = Document::from_json(json).unwrap_err();
        assert!(matches!(err, EngineError::Json { .. }), "{err}");
    }

    #[test]
    fn negative_or_fractional_integer_fields_fail_deserialization() {
        let base = |table_extra: &str| {
            format!(
                r#"{{
                    "version": 2,
                    "template": "Body {{}}",
                    "blocks": [{{
                        "type": "table",
                        "id": "t1",
                        {table_extra}
                        "rows": [[{{
                            "rowSpan": 1, "colSpan": 1,
                            "paragraphs": [{{ "type": "paragraph", "id": "p1", "role": "Body", "text": "x" }}]
                        }}]]
                    }}],
                    "marks": []
                }}"#
            )
        };

        assert!(Document::from_json(&base(r#""freeze": { "rows": -1, "columns": 0 },"#)).is_err());
        assert!(Document::from_json(&base(r#""freeze": { "rows": 1.5, "columns": 0 },"#)).is_err());
    }

    #[test]
    fn engine_error_display_includes_context() {
        let mut doc = valid_document();
        doc.version = 9;
        let err = doc.validate(&TestTemplate).unwrap_err();
        let rendered = err.to_string();
        assert!(rendered.contains("version"), "{rendered}");
        assert!(rendered.contains("unsupported-version"), "{rendered}");
        assert!(rendered.contains("9"), "{rendered}");
    }

    fn edit_template() -> Template {
        Template::parse("Body {} Title {} Note {}").unwrap()
    }

    #[test]
    fn style_block_restyles_top_level_and_cell_paragraphs() {
        let template = edit_template();
        let doc = valid_document();

        let styled = style_block(&doc, &template, "p2", "Note").unwrap();
        let Block::Paragraph(p2) = &styled.blocks[1] else {
            unreachable!()
        };
        assert_eq!(p2.role, "Note");
        assert_eq!(styled.marks, doc.marks);
        // Original is untouched.
        let Block::Paragraph(original_p2) = &doc.blocks[1] else {
            unreachable!()
        };
        assert_eq!(original_p2.role, "Body");

        let styled_cell = style_block(&styled, &template, "p3", "Note").unwrap();
        let Block::Table(table) = &styled_cell.blocks[2] else {
            unreachable!()
        };
        assert_eq!(
            table.rows[0][0].as_ref().unwrap().paragraphs[0].role,
            "Note"
        );

        assert!(matches!(
            style_block(&doc, &template, "missing", "Note"),
            Err(EngineError::NotFound { .. })
        ));
        assert!(matches!(
            style_block(&doc, &template, "p2", "Missing"),
            Err(EngineError::NotFound { .. })
        ));
    }

    #[test]
    fn set_page_moves_block_ranges_and_clears_to_default() {
        let template = edit_template();
        let doc = valid_document();
        let cleared = set_page(&doc, &template, "p2", "t1", None).unwrap();
        let Block::Paragraph(p2) = &cleared.blocks[1] else {
            unreachable!()
        };
        assert_eq!(p2.page, None);
        let Block::Table(table) = &cleared.blocks[2] else {
            unreachable!()
        };
        assert_eq!(table.page, None);

        let restored = set_page(&cleared, &template, "p1", "t1", Some("Landscape")).unwrap();
        for block in &restored.blocks {
            let page = match block {
                Block::Paragraph(p) => p.page.as_deref(),
                Block::Table(t) => t.page.as_deref(),
            };
            assert_eq!(page, Some("Landscape"));
        }

        assert!(matches!(
            set_page(&doc, &template, "p2", "t1", Some("Missing")),
            Err(EngineError::NotFound { .. })
        ));
        assert!(matches!(
            set_page(&doc, &template, "missing", "t1", None),
            Err(EngineError::NotFound { .. })
        ));
        assert!(matches!(
            set_page(&doc, &template, "t1", "p1", None),
            Err(EngineError::NotFound { .. })
        ));
    }

    #[test]
    fn apply_template_moves_removed_roles_and_renames_in_place() {
        let old_source = "Body { font-size: 12pt; } Title { next: Body; } callout { color: red; } Page Landscape {} Page Wide { orientation: landscape; }";
        let doc = Document::new(
            old_source,
            vec![
                Block::Paragraph(Paragraph {
                    id: "p1".to_string(),
                    role: "Title".to_string(),
                    text: "One".to_string(),
                    page: Some("Wide".to_string()),
                }),
                Block::Paragraph(Paragraph {
                    id: "p2".to_string(),
                    role: "callout".to_string(),
                    text: "Two".to_string(),
                    page: None,
                }),
                Block::Table(Table {
                    id: "t1".to_string(),
                    page: Some("Landscape".to_string()),
                    widths: None,
                    freeze: None,
                    rows: vec![vec![Some(Cell {
                        row_span: 1,
                        col_span: 1,
                        value: None,
                        paragraphs: vec![Paragraph {
                            id: "p3".to_string(),
                            role: "callout".to_string(),
                            text: "cell".to_string(),
                            page: None,
                        }],
                    })]],
                }),
            ],
            vec![],
        );
        doc.validate(&Template::parse(old_source).unwrap()).unwrap();

        // `callout` -> `Note` and `Wide` -> `Plate`: single removals/additions
        // at the same template positions are treated as renames.
        let renamed_source = "Body { font-size: 12pt; } Title { next: Body; } Note { color: red; } Page Landscape {} Page Plate { orientation: landscape; }";
        let next = apply_template(&doc, renamed_source).unwrap();
        assert_eq!(next.template, renamed_source);
        let Block::Paragraph(p1) = &next.blocks[0] else {
            unreachable!()
        };
        assert_eq!(p1.role, "Title");
        assert_eq!(p1.page.as_deref(), Some("Plate"));
        let Block::Paragraph(p2) = &next.blocks[1] else {
            unreachable!()
        };
        assert_eq!(p2.role, "Note");
        let Block::Table(table) = &next.blocks[2] else {
            unreachable!()
        };
        assert_eq!(table.page.as_deref(), Some("Landscape"));
        assert_eq!(
            table.rows[0][0].as_ref().unwrap().paragraphs[0].role,
            "Note"
        );
        // Original document is untouched.
        assert_eq!(doc.template, old_source);

        // Dropping `callout` and `Wide` falls back to Body and default page;
        // built-in `Landscape` still exists.
        let reduced_source = "Body {} Title {} Page Landscape {}";
        let reduced = apply_template(&doc, reduced_source).unwrap();
        let Block::Paragraph(p1) = &reduced.blocks[0] else {
            unreachable!()
        };
        assert_eq!(p1.page, None);
        let Block::Paragraph(p2) = &reduced.blocks[1] else {
            unreachable!()
        };
        assert_eq!(p2.role, "Body");
        let Block::Table(table) = &reduced.blocks[2] else {
            unreachable!()
        };
        assert_eq!(table.page.as_deref(), Some("Landscape"));
        assert_eq!(
            table.rows[0][0].as_ref().unwrap().paragraphs[0].role,
            "Body"
        );
    }

    fn mark_doc() -> Document {
        Document::new(
            "Body {} Title {}",
            vec![
                Block::Paragraph(paragraph("p1", "Title", "Hello world")),
                Block::Paragraph(paragraph("p2", "Body", "Second")),
                Block::Table(Table {
                    id: "t1".to_string(),
                    page: None,
                    widths: None,
                    freeze: None,
                    rows: vec![vec![Some(Cell {
                        row_span: 1,
                        col_span: 1,
                        value: None,
                        paragraphs: vec![paragraph("p3", "Body", "Cell text")],
                    })]],
                }),
            ],
            vec![],
        )
    }

    fn point(id: &str, offset: usize) -> MarkPoint {
        MarkPoint {
            id: id.to_string(),
            offset,
        }
    }

    #[test]
    fn toggle_mark_adds_and_removes_marks() {
        let template = edit_template();
        let doc = mark_doc();

        let marked = toggle_mark(
            &doc,
            &template,
            point("p1", 0),
            point("p1", 5),
            MarkKind::Bold,
        )
        .unwrap();
        assert_eq!(marked.marks.len(), 1);
        assert_eq!(marked.marks[0].kind, MarkKind::Bold);
        assert_eq!(marked.marks[0].from, point("p1", 0));
        assert_eq!(marked.marks[0].to, point("p1", 5));

        let unmarked = toggle_mark(
            &marked,
            &template,
            point("p1", 0),
            point("p1", 5),
            MarkKind::Bold,
        )
        .unwrap();
        assert!(unmarked.marks.is_empty());

        // Toggling a different kind leaves the bold mark alone.
        let italic = toggle_mark(
            &marked,
            &template,
            point("p1", 2),
            point("p1", 4),
            MarkKind::Italic,
        )
        .unwrap();
        assert_eq!(italic.marks.len(), 2);
    }

    #[test]
    fn toggle_mark_splits_and_merges_overlaps() {
        let template = edit_template();
        let doc = mark_doc();
        let full = toggle_mark(
            &doc,
            &template,
            point("p1", 0),
            point("p1", 10),
            MarkKind::Bold,
        )
        .unwrap();

        // Punching a hole splits the mark into two ranges.
        let split = toggle_mark(
            &full,
            &template,
            point("p1", 2),
            point("p1", 5),
            MarkKind::Bold,
        )
        .unwrap();
        assert_eq!(split.marks.len(), 2);
        assert_eq!(
            (&split.marks[0].from, &split.marks[0].to),
            (&point("p1", 0), &point("p1", 2))
        );
        assert_eq!(
            (&split.marks[1].from, &split.marks[1].to),
            (&point("p1", 5), &point("p1", 10))
        );

        // Re-toggling the hole merges the touching ranges back into one.
        let merged = toggle_mark(
            &split,
            &template,
            point("p1", 2),
            point("p1", 5),
            MarkKind::Bold,
        )
        .unwrap();
        assert_eq!(merged.marks.len(), 1);
        assert_eq!(
            (&merged.marks[0].from, &merged.marks[0].to),
            (&point("p1", 0), &point("p1", 10))
        );

        // Toggling a superset merges over an existing mark.
        let small = toggle_mark(
            &doc,
            &template,
            point("p1", 2),
            point("p1", 5),
            MarkKind::Bold,
        )
        .unwrap();
        let superset = toggle_mark(
            &small,
            &template,
            point("p1", 0),
            point("p1", 10),
            MarkKind::Bold,
        )
        .unwrap();
        assert_eq!(superset.marks.len(), 1);
        assert_eq!(
            (&superset.marks[0].from, &superset.marks[0].to),
            (&point("p1", 0), &point("p1", 10))
        );
    }

    #[test]
    fn toggle_mark_spans_paragraphs_within_a_flow_and_respects_flows() {
        let template = edit_template();
        let doc = mark_doc();

        let across = toggle_mark(
            &doc,
            &template,
            point("p1", 3),
            point("p2", 2),
            MarkKind::Underline,
        )
        .unwrap();
        assert_eq!(across.marks.len(), 1);
        let removed = toggle_mark(
            &across,
            &template,
            point("p1", 3),
            point("p2", 2),
            MarkKind::Underline,
        )
        .unwrap();
        assert!(removed.marks.is_empty());

        // Cell paragraphs are their own flow.
        let cell_mark = toggle_mark(
            &doc,
            &template,
            point("p3", 0),
            point("p3", 4),
            MarkKind::Bold,
        )
        .unwrap();
        assert_eq!(cell_mark.marks.len(), 1);
        assert_eq!(cell_mark.marks[0].from, point("p3", 0));

        assert_eq!(
            toggle_mark(
                &doc,
                &template,
                point("p1", 0),
                point("p3", 1),
                MarkKind::Bold
            )
            .unwrap_err()
            .validation_code(),
            Some(ValidationCode::MarkDifferentFlows)
        );
        assert_eq!(
            toggle_mark(
                &doc,
                &template,
                point("p2", 1),
                point("p1", 1),
                MarkKind::Bold
            )
            .unwrap_err()
            .validation_code(),
            Some(ValidationCode::MarkOutOfOrder)
        );
        assert_eq!(
            toggle_mark(
                &doc,
                &template,
                point("p1", 2),
                point("p1", 2),
                MarkKind::Bold
            )
            .unwrap_err()
            .validation_code(),
            Some(ValidationCode::MarkOutOfOrder)
        );
        assert_eq!(
            toggle_mark(
                &doc,
                &template,
                point("p1", 0),
                point("p1", 12),
                MarkKind::Bold
            )
            .unwrap_err()
            .validation_code(),
            Some(ValidationCode::InvalidMarkEndpoint)
        );
        assert_eq!(
            toggle_mark(
                &doc,
                &template,
                point("missing", 0),
                point("p1", 1),
                MarkKind::Bold
            )
            .unwrap_err()
            .validation_code(),
            Some(ValidationCode::InvalidMarkEndpoint)
        );
    }

    #[test]
    fn set_paragraph_text_moves_marks_with_surviving_text_and_drops_them_on_rewrite() {
        let template = edit_template();
        let doc = mark_doc();
        let marked = toggle_mark(
            &doc,
            &template,
            point("p1", 2),
            point("p1", 8),
            MarkKind::Bold,
        )
        .unwrap();

        // Prefix insertion: the old text survives once at offset 4.
        let (prefixed, report) =
            set_paragraph_text_with_report(&marked, &template, "p1", "Say Hello world now")
                .unwrap();
        assert_eq!(report.marks_moved, 1);
        assert_eq!(report.marks_dropped, 0);
        assert_eq!(report.mark_shift, 4);
        assert_eq!(prefixed.marks.len(), 1);
        assert_eq!(prefixed.marks[0].from, point("p1", 6));
        assert_eq!(prefixed.marks[0].to, point("p1", 12));

        // Suffix insertion: the mark stays put and is not counted as moved.
        let (suffixed, report) =
            set_paragraph_text_with_report(&marked, &template, "p1", "Hello world!").unwrap();
        assert_eq!(report.marks_moved, 0);
        assert_eq!(report.marks_dropped, 0);
        assert_eq!(report.mark_shift, 0);
        assert_eq!(suffixed.marks[0].from, point("p1", 2));
        assert_eq!(suffixed.marks[0].to, point("p1", 8));

        // A rewrite drops the mark rather than leaving it on unrelated words.
        let (rewritten, report) =
            set_paragraph_text_with_report(&marked, &template, "p1", "Revised Design basis")
                .unwrap();
        assert_eq!(report.marks_moved, 0);
        assert_eq!(report.marks_dropped, 1);
        assert!(rewritten.marks.is_empty());

        // Repeated old text is ambiguous: drop instead of guessing.
        let (repeated, report) =
            set_paragraph_text_with_report(&marked, &template, "p1", "Hello world, Hello world")
                .unwrap();
        assert_eq!(report.marks_dropped, 1);
        assert!(repeated.marks.is_empty());

        // Cross-paragraph marks follow a surviving prefix and drop on rewrite.
        let spanning = toggle_mark(
            &doc,
            &template,
            point("p1", 3),
            point("p2", 2),
            MarkKind::Italic,
        )
        .unwrap();
        let (moved, report) =
            set_paragraph_text_with_report(&spanning, &template, "p1", "Say Hello world").unwrap();
        assert_eq!(report.marks_moved, 1);
        assert_eq!(moved.marks.len(), 1);
        assert_eq!(moved.marks[0].from, point("p1", 7));
        assert_eq!(moved.marks[0].to, point("p2", 2));

        let (dropped, report) =
            set_paragraph_text_with_report(&spanning, &template, "p1", "x").unwrap();
        assert_eq!(report.marks_dropped, 1);
        assert!(dropped.marks.is_empty());

        // Same text is a no-op for marks.
        let (same, report) =
            set_paragraph_text_with_report(&marked, &template, "p1", "Hello world").unwrap();
        assert_eq!(report, TextEditReport::default());
        assert_eq!(same.marks, marked.marks);

        assert!(set_paragraph_text(&doc, &template, "p1", "a\nb").is_err());
        assert!(matches!(
            set_paragraph_text(&doc, &template, "missing", "x"),
            Err(EngineError::NotFound { .. })
        ));
    }

    #[test]
    fn insert_paragraph_after_block_allocates_id_and_inherits_page() {
        let mut doc = mark_doc();
        if let Block::Paragraph(p2) = &mut doc.blocks[1] {
            p2.page = Some("Landscape".to_string());
        }
        let landscape =
            Template::parse("Body {} Title {} Note {} Page Landscape { orientation: landscape; }")
                .unwrap();
        let (next, id) = insert_paragraph(&doc, &landscape, "p2", "Note", "Inserted").unwrap();
        assert_eq!(id, "p4");
        assert_eq!(next.blocks.len(), 4);
        let Block::Paragraph(inserted) = &next.blocks[2] else {
            unreachable!()
        };
        assert_eq!(inserted.id, "p4");
        assert_eq!(inserted.role, "Note");
        assert_eq!(inserted.text, "Inserted");
        assert_eq!(inserted.page.as_deref(), Some("Landscape"));

        assert!(matches!(
            insert_paragraph(&doc, &landscape, "p2", "Missing", "x"),
            Err(EngineError::NotFound { .. })
        ));
        assert!(matches!(
            insert_paragraph(&doc, &landscape, "missing", "Body", "x"),
            Err(EngineError::NotFound { .. })
        ));
        assert!(insert_paragraph(&doc, &landscape, "p2", "Body", "a\nb").is_err());
    }

    #[test]
    fn apply_template_report_counts_fallbacks_in_cells_and_renames() {
        let old_source =
            "Body {} Title {} callout {} Page Landscape {} Page Wide { orientation: landscape; }";
        let doc = Document::new(
            old_source.to_string(),
            vec![
                Block::Paragraph(paragraph("p1", "Title", "A")),
                Block::Paragraph(paragraph("p2", "callout", "B")),
                Block::Paragraph(paragraph("p3", "callout", "C")),
                Block::Table(Table {
                    id: "t1".to_string(),
                    page: Some("Wide".to_string()),
                    widths: None,
                    freeze: None,
                    rows: vec![vec![
                        Some(Cell {
                            row_span: 1,
                            col_span: 1,
                            value: None,
                            paragraphs: vec![paragraph("p4", "callout", "cell")],
                        }),
                        Some(Cell {
                            row_span: 1,
                            col_span: 1,
                            value: None,
                            paragraphs: vec![paragraph("p5", "Title", "cell")],
                        }),
                    ]],
                }),
            ],
            vec![],
        );
        let old_template = Template::parse(old_source).unwrap();
        doc.validate(&old_template).unwrap();

        // `callout` -> `Note` and `Wide` -> `Plate`: single removals/additions
        // at the same template positions are treated as renames.
        let renamed_source = "Body { font-size: 12pt; } Title { next: Body; } Note { color: red; } Page Landscape {} Page Plate { orientation: landscape; }";
        let (next, report) = apply_template_with_report(&doc, renamed_source).unwrap();
        assert!(!report.is_lossy());
        assert_eq!(
            report.renamed_roles,
            vec![RoleRename {
                from: "callout".to_string(),
                to: "Note".to_string(),
                paragraphs: 2,
                cells: 1,
                sample_ids: vec!["p2".to_string(), "p3".to_string(), "p4".to_string()],
            }]
        );
        assert_eq!(
            report.renamed_pages,
            vec![PageRename {
                from: "Wide".to_string(),
                to: "Plate".to_string(),
                blocks: 1,
                sample_ids: vec!["t1".to_string()],
            }]
        );
        assert!(report.fallback_roles.is_empty());
        assert!(report.reset_pages.is_empty());
        let Block::Paragraph(p2) = &next.blocks[1] else {
            unreachable!()
        };
        assert_eq!(p2.role, "Note");
        let Block::Table(table) = &next.blocks[3] else {
            unreachable!()
        };
        assert_eq!(table.page.as_deref(), Some("Plate"));
        assert_eq!(
            table.rows[0][0].as_ref().unwrap().paragraphs[0].role,
            "Note"
        );

        // Dropping `Note` and `Plate` falls back to Body and default page.
        let reduced_source = "Body {} Title {} Page Landscape {}";
        let (reduced, report) = apply_template_with_report(&doc, reduced_source).unwrap();
        assert!(report.is_lossy());
        assert_eq!(
            report.fallback_roles,
            vec![RoleFallback {
                from: "callout".to_string(),
                to: "Body".to_string(),
                paragraphs: 2,
                cells: 1,
                sample_ids: vec!["p2".to_string(), "p3".to_string(), "p4".to_string()],
            }]
        );
        assert_eq!(
            report.reset_pages,
            vec![PageReset {
                from: "Wide".to_string(),
                blocks: 1,
                sample_ids: vec!["t1".to_string()],
            }]
        );
        let Block::Paragraph(p1) = &reduced.blocks[0] else {
            unreachable!()
        };
        assert_eq!(p1.page, None);
        let Block::Paragraph(p2) = &reduced.blocks[1] else {
            unreachable!()
        };
        assert_eq!(p2.role, "Body");
        let Block::Table(table) = &reduced.blocks[3] else {
            unreachable!()
        };
        assert_eq!(table.page, None);
        assert_eq!(
            table.rows[0][0].as_ref().unwrap().paragraphs[0].role,
            "Body"
        );

        // An identical template reports nothing.
        let (_, report) = apply_template_with_report(&doc, old_source).unwrap();
        assert!(report.is_empty());
    }
}
