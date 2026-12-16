//! `.omakase` v2 document model and validation.
//!
//! A document stores words only: paragraph text, table structure, cell values,
//! and inline marks. Page breaks, marker numbers, and geometry are always
//! derived from the document plus its template.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::{EngineError, ValidationCode};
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

/// A validated `.omakase` v2 document.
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

/// Validate every `.omakase` v2 invariant for `doc` against `template`.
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
            let path = format!("blocks[{index}]");
            match block {
                Block::Paragraph(paragraph) => {
                    self.validate_paragraph(paragraph, Flow::Prose, &path)?;
                }
                Block::Table(table) => {
                    self.validate_table(table, index, &path)?;
                }
            }
        }

        for (index, mark) in doc.marks.iter().enumerate() {
            self.validate_mark(mark, index)?;
        }

        Ok(())
    }

    fn register_id(&mut self, id: &'a str, path: &str) -> Result<(), EngineError> {
        if id.trim().is_empty() {
            return Err(EngineError::validation(
                ValidationCode::InvalidId,
                "block id must not be empty",
                path,
            ));
        }
        if !self.ids.insert(id) {
            return Err(EngineError::validation(
                ValidationCode::DuplicateId,
                format!("duplicate block id '{id}'"),
                path,
            ));
        }
        Ok(())
    }

    fn validate_paragraph(
        &mut self,
        paragraph: &'a Paragraph,
        flow: Flow,
        path: &str,
    ) -> Result<(), EngineError> {
        self.register_id(&paragraph.id, &format!("{path}.id"))?;
        if !self.template.has_role(&paragraph.role) {
            return Err(EngineError::validation(
                ValidationCode::UnknownRole,
                format!("unknown role '{}'", paragraph.role),
                format!("{path}.role"),
            ));
        }
        if paragraph.text.contains(['\n', '\r']) {
            return Err(EngineError::validation(
                ValidationCode::ParagraphContainsNewline,
                "paragraph text must not contain '\\n' or '\\r'",
                format!("{path}.text"),
            ));
        }
        if let Some(page) = &paragraph.page {
            if !self.template.has_named_page(page) {
                return Err(EngineError::validation(
                    ValidationCode::UnknownPage,
                    format!("unknown named page '{page}'"),
                    format!("{path}.page"),
                ));
            }
        }

        let order = self.next_order;
        self.next_order += 1;
        self.paragraphs.insert(
            &paragraph.id,
            ParagraphInfo {
                flow,
                order,
                utf16_len: paragraph.text.encode_utf16().count(),
            },
        );
        Ok(())
    }

    fn validate_table(
        &mut self,
        table: &'a Table,
        block_index: usize,
        path: &str,
    ) -> Result<(), EngineError> {
        self.register_id(&table.id, &format!("{path}.id"))?;
        if let Some(page) = &table.page {
            if !self.template.has_named_page(page) {
                return Err(EngineError::validation(
                    ValidationCode::UnknownPage,
                    format!("unknown named page '{page}'"),
                    format!("{path}.page"),
                ));
            }
        }

        let rows = &table.rows;
        if rows.is_empty() {
            return Err(EngineError::validation(
                ValidationCode::NonRectangularTable,
                "table must have at least one row",
                format!("{path}.rows"),
            ));
        }
        let width = rows[0].len();
        if width == 0 {
            return Err(EngineError::validation(
                ValidationCode::NonRectangularTable,
                "table must have at least one column",
                format!("{path}.rows[0]"),
            ));
        }
        for (r, row) in rows.iter().enumerate() {
            if row.len() != width {
                return Err(EngineError::validation(
                    ValidationCode::NonRectangularTable,
                    format!("row {r} has {} cells, expected {width}", row.len()),
                    format!("{path}.rows[{r}]"),
                ));
            }
        }

        // `covered_until[c]` is the first row not covered by a merged cell in
        // column `c`.
        let mut covered_until = vec![0usize; width];
        for (r, row) in rows.iter().enumerate() {
            for (c, slot) in row.iter().enumerate() {
                let cell_path = format!("{path}.rows[{r}][{c}]");
                if covered_until[c] > r {
                    if slot.is_some() {
                        return Err(EngineError::validation(
                            ValidationCode::OverlappingCells,
                            "slot covered by a merged cell must be null",
                            &cell_path,
                        ));
                    }
                    continue;
                }
                let Some(cell) = slot else {
                    return Err(EngineError::validation(
                        ValidationCode::MissingCell,
                        "null slot is not covered by a merged cell",
                        &cell_path,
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
                        &cell_path,
                    ));
                }
                for covered in covered_until.iter_mut().skip(c).take(cell.col_span) {
                    if *covered > r {
                        return Err(EngineError::validation(
                            ValidationCode::OverlappingCells,
                            "merged cell overlaps another merged cell",
                            &cell_path,
                        ));
                    }
                    *covered = r + cell.row_span;
                }

                if let Some(CellValue::Number(number)) = &cell.value {
                    if !number.is_finite() {
                        return Err(EngineError::validation(
                            ValidationCode::InvalidCellValue,
                            "cell value must be a finite number",
                            format!("{cell_path}.value"),
                        ));
                    }
                }

                if cell.paragraphs.is_empty() {
                    return Err(EngineError::validation(
                        ValidationCode::EmptyCellParagraphs,
                        "table cell must contain at least one paragraph",
                        format!("{cell_path}.paragraphs"),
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
                        &format!("{cell_path}.paragraphs[{p}]"),
                    )?;
                }
            }
        }

        if let Some(widths) = &table.widths {
            if widths.len() != width {
                return Err(EngineError::validation(
                    ValidationCode::InvalidWidths,
                    format!("widths has {} entries, expected {width}", widths.len()),
                    format!("{path}.widths"),
                ));
            }
            for (column, width_value) in widths.iter().enumerate() {
                if !width_value.is_finite() || !(64.0..=4000.0).contains(width_value) {
                    return Err(EngineError::validation(
                        ValidationCode::InvalidWidths,
                        format!("column width {width_value} is outside [64, 4000]"),
                        format!("{path}.widths[{column}]"),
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
                    format!("{path}.freeze.rows"),
                ));
            }
            if freeze.columns > width {
                return Err(EngineError::validation(
                    ValidationCode::InvalidFreeze,
                    format!(
                        "frozen columns {} exceed column count {width}",
                        freeze.columns
                    ),
                    format!("{path}.freeze.columns"),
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
}
