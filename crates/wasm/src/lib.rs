//! Angstrom Text — WASM bridge.
//!
//! Thin `wasm-bindgen` surface over `angstrom-engine`. Every operation is the
//! exact same engine function the CLI calls; this crate only marshals types
//! across the JS boundary as JSON strings. Budget: < 200 KiB gzipped.

use std::collections::BTreeMap;

use angstrom_engine::figure::{SPACE_AFTER_PT, SPACE_BEFORE_PT};
use angstrom_engine::{
    apply_grid, apply_template as engine_apply_template, check_draft_all, check_rules,
    complete_rule, export_angst as engine_export_angst, figure_box, format_folio,
    generated_entries as engine_generated_entries, insert_figure as engine_insert_figure,
    insert_generated as engine_insert_generated, insert_table as engine_insert_table,
    inspect_image as engine_inspect_image, move_rule, next_rule_value, number_blocks,
    parse_grid_op_json, press_rule_key, read_angst as engine_read_angst, read_table_clipboard,
    reflow, replace_range as engine_replace_range, resume, rule_blocks,
    set_cell as engine_set_cell, set_page as engine_set_page,
    set_paragraph_text as engine_set_paragraph_text, split_paragraph as engine_split_paragraph,
    style_block as engine_style_block, tidy_rules, toggle_mark as engine_toggle_mark,
    write_table_clipboard, Block, Document, EngineError, FlowSource, FlowState, Folio,
    FolioPosition, GeneratedKind, Keep, MarkKind, MarkPoint, MeasuredBlock, PageRule, PageSetup,
    Template, DEFAULT_TEMPLATE, DOCUMENT_VERSION,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use wasm_bindgen::prelude::*;

fn to_js(err: EngineError) -> JsValue {
    JsValue::from_str(&err.to_string())
}

fn js_error(message: impl AsRef<str>) -> JsValue {
    JsValue::from_str(message.as_ref())
}

fn load(doc_json: &str) -> Result<(Document, Template), EngineError> {
    let doc = Document::from_json(doc_json)?;
    let template = Template::parse(&doc.template)?;
    Ok((doc, template))
}

/// Engine schema version, surfaced for the web shell's telemetry pill.
#[wasm_bindgen]
pub fn document_version() -> u32 {
    DOCUMENT_VERSION
}

/// Engine crate version.
#[wasm_bindgen]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The default starter template source.
#[wasm_bindgen]
pub fn default_template() -> String {
    DEFAULT_TEMPLATE.to_string()
}

/// Validate a document JSON string against its embedded template.
#[wasm_bindgen]
pub fn validate_document(doc_json: &str) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    doc.validate(&template).map_err(to_js)?;
    Ok(doc_json.to_string())
}

/// Binary export plus separately readable layout warnings. Fonts are supplied
/// by the editor on demand, keeping them out of the startup WASM payload.
#[wasm_bindgen]
pub struct FileDownload(angstrom_engine::DocxExport);

#[wasm_bindgen]
impl FileDownload {
    pub fn warnings_json(&self) -> String {
        json!(self.0.warnings).to_string()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0.bytes
    }
}

fn export_faces(
    serif: &[u8],
    serif_italic: &[u8],
    serif_semibold: &[u8],
    serif_semibold_italic: &[u8],
    sans: &[u8],
    sans_semibold: &[u8],
) -> [angstrom_engine::FontFace; 6] {
    use angstrom_engine::FontFace;
    [
        FontFace::regular("Source Serif 4", serif),
        FontFace::italic_face("Source Serif 4", serif_italic),
        FontFace::regular("Source Serif 4 Semibold", serif_semibold),
        FontFace::italic_face("Source Serif 4 Semibold", serif_semibold_italic),
        FontFace::regular("Source Sans 3", sans),
        FontFace::regular("Source Sans 3 Semibold", sans_semibold),
    ]
}

/// Export as an editable Word document (`.docx`).
#[wasm_bindgen]
pub fn export_docx(
    doc_json: &str,
    serif: &[u8],
    serif_italic: &[u8],
    serif_semibold: &[u8],
    serif_semibold_italic: &[u8],
    sans: &[u8],
    sans_semibold: &[u8],
) -> Result<FileDownload, JsValue> {
    let doc = Document::from_json(doc_json).map_err(to_js)?;
    let faces = export_faces(
        serif,
        serif_italic,
        serif_semibold,
        serif_semibold_italic,
        sans,
        sans_semibold,
    );
    angstrom_engine::export_docx(&doc, &faces)
        .map(FileDownload)
        .map_err(to_js)
}

/// Export as a dual-format `.angst` file: a Word document with the native
/// JSON stored inside, so Word opens it and Angstrom reopens it losslessly.
#[wasm_bindgen]
pub fn export_angst(
    doc_json: &str,
    serif: &[u8],
    serif_italic: &[u8],
    serif_semibold: &[u8],
    serif_semibold_italic: &[u8],
    sans: &[u8],
    sans_semibold: &[u8],
) -> Result<FileDownload, JsValue> {
    let faces = export_faces(
        serif,
        serif_italic,
        serif_semibold,
        serif_semibold_italic,
        sans,
        sans_semibold,
    );
    engine_export_angst(doc_json, &faces)
        .map(FileDownload)
        .map_err(to_js)
}

/// The native JSON of a `.angst` file's bytes: dual-format package or plain
/// JSON. Throws when the bytes are neither.
#[wasm_bindgen]
pub fn read_angst(bytes: &[u8]) -> Result<String, JsValue> {
    engine_read_angst(bytes).map_err(to_js)
}

fn page_rule_json(rule: PageRule) -> Value {
    json!({
        "size": rule.size.map(|size| size.name()),
        "orientation": rule.orientation.map(|orientation| orientation.name()),
        "folio": rule.folio.as_ref().and_then(Folio::pattern),
        "folioNone": matches!(rule.folio, Some(Folio::None)),
        "folioPosition": rule.folio_position.map(FolioPosition::name),
    })
}

/// Parse a template source into JSON: styles (own + resolved props), page
/// setup, and template-order style names.
#[wasm_bindgen]
pub fn parse_template(source: &str) -> Result<String, JsValue> {
    let template = Template::parse(source).map_err(to_js)?;
    let styles: Vec<Value> = template
        .styles
        .iter()
        .map(|style| {
            json!({
                "name": style.name,
                "props": style.props,
                "resolved": style.resolved,
                "next": style.next,
                "marker": style.marker,
                "within": style.within,
                "keep": style.keep.text(),
            })
        })
        .collect();
    let numbered: Map<String, Value> = template
        .page
        .numbered
        .iter()
        .map(|(number, rule)| (number.to_string(), page_rule_json(rule.clone())))
        .collect();
    let named: Vec<Value> = template
        .page
        .named
        .iter()
        .map(|(name, rule)| {
            let mut value = page_rule_json(rule.clone());
            value["name"] = Value::String(name.clone());
            value
        })
        .collect();
    let value = json!({
        "styles": styles,
        "page": {
            "all": page_rule_json(template.page.all.clone()),
            "numbered": numbered,
            "named": named,
        },
        "styleOrder": template.style_names().collect::<Vec<_>>(),
        "table": template.table_settings(),
    });
    Ok(value.to_string())
}

/// Derived markers for top-level paragraphs, as JSON entries
/// `{ block, id, marker, text }` (tables are skipped).
#[wasm_bindgen]
pub fn numbers(doc_json: &str) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    doc.validate(&template).map_err(to_js)?;
    let roles: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.role.as_str()),
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => None,
        })
        .collect();
    let markers = number_blocks(&roles, &template);
    let mut entries = Vec::new();
    let mut marker_index = 0usize;
    for (block_index, block) in doc.blocks.iter().enumerate() {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        let marker = markers.get(marker_index).cloned().flatten();
        marker_index += 1;
        if let Some(marker) = marker {
            entries.push(json!({
                "block": block_index,
                "id": paragraph.id,
                "marker": marker,
                "text": paragraph.text,
            }));
        }
    }
    Ok(Value::Array(entries).to_string())
}

/// Live entries for one generated TOC/LOT/LOF block, as JSON
/// `[{ level, marker, text, targetId }]`.
#[wasm_bindgen]
pub fn generated_entries(doc_json: &str, block_id: &str) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    doc.validate(&template).map_err(to_js)?;
    let entries = engine_generated_entries(&doc, &template, block_id)
        .ok_or_else(|| js_error(format!("unknown generated block id '{block_id}'")))?;
    serde_json::to_string(&entries).map_err(|err| js_error(err.to_string()))
}

/// Insert a live generated block (`toc`, `lot`, or `lof`) after `after_id`,
/// or at the start when `after_id` is `None`.
#[wasm_bindgen]
pub fn insert_generated(
    doc_json: &str,
    after_id: Option<String>,
    kind: &str,
    title: Option<String>,
    from_level: Option<u32>,
    to_level: Option<u32>,
    label: Option<String>,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let kind = match kind {
        "toc" => GeneratedKind::Toc,
        "lot" => GeneratedKind::Lot,
        "lof" => GeneratedKind::Lof,
        other => return Err(js_error(format!("unknown generated kind '{other}'"))),
    };
    let levels = match (kind, from_level, to_level) {
        (GeneratedKind::Toc, Some(from), Some(to)) => Some(vec![from as usize, to as usize]),
        (GeneratedKind::Toc, None, None) => Some(vec![1, 3]),
        _ => None,
    };
    let next = engine_insert_generated(
        &doc,
        &template,
        after_id.as_deref(),
        kind,
        title,
        levels,
        label,
    )
    .map_err(to_js)?;
    next.to_json().map_err(to_js)
}

/// Insert a picture after `after_id`. The editor makes the PNG `fallback` of
/// an SVG. Returns the new document.
#[wasm_bindgen]
pub fn insert_figure(
    doc_json: &str,
    after_id: &str,
    image: &[u8],
    fallback: Option<Vec<u8>>,
    alt: Option<String>,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let (next, _) = engine_insert_figure(
        &doc,
        &template,
        after_id,
        image,
        fallback.as_deref(),
        None,
        alt,
    )
    .map_err(to_js)?;
    next.to_json().map_err(to_js)
}

/// Kind and size of a picture file, as JSON `{ mime, width, height }`.
#[wasm_bindgen]
pub fn inspect_image(bytes: &[u8]) -> Result<String, JsValue> {
    let (kind, [width, height]) = engine_inspect_image(bytes).map_err(to_js)?;
    Ok(json!({ "mime": kind.mime(), "width": width, "height": height }).to_string())
}

/// Printed size of a figure and the space around it in CSS pixels, as JSON
/// `{ width, height, percent, before, after }` (`percent` of the text width).
#[wasm_bindgen]
pub fn figure_layout(
    source: &str,
    page: Option<String>,
    width: f64,
    height: f64,
    percent: Option<f64>,
) -> Result<String, JsValue> {
    let template = Template::parse(source).map_err(to_js)?;
    let sheet = template.page.sheet(0, page.as_deref());
    let [w, h] = figure_box([width, height], percent, sheet.measure, sheet.room);
    let px = |points: f64| points * 96.0 / 72.0;
    Ok(json!({
        "width": w,
        "height": h,
        "percent": w / sheet.measure * 100.0,
        "before": px(SPACE_BEFORE_PT),
        "after": px(SPACE_AFTER_PT),
    })
    .to_string())
}

#[wasm_bindgen]
pub fn style_block(doc_json: &str, id: &str, role: &str) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let next = engine_style_block(&doc, &template, id, role).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

#[wasm_bindgen]
pub fn set_paragraph_text(doc_json: &str, id: &str, text: &str) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let next = engine_set_paragraph_text(&doc, &template, id, text).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

/// Replace the text between two points (possibly spanning paragraphs) with
/// `text`, mapping marks; see `angstrom_engine::editing`.
#[wasm_bindgen]
pub fn replace_range(
    doc_json: &str,
    from_id: &str,
    from_offset: usize,
    to_id: &str,
    to_offset: usize,
    text: &str,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let from = MarkPoint {
        id: from_id.to_string(),
        offset: from_offset,
    };
    let to = MarkPoint {
        id: to_id.to_string(),
        offset: to_offset,
    };
    let next = engine_replace_range(&doc, &template, &from, &to, text).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

/// Split a top-level paragraph at `offset` into a new paragraph `new_id`.
#[wasm_bindgen]
pub fn split_paragraph(
    doc_json: &str,
    id: &str,
    offset: usize,
    new_id: &str,
    role: &str,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let at = MarkPoint {
        id: id.to_string(),
        offset,
    };
    let next = engine_split_paragraph(&doc, &template, &at, new_id, role).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

#[wasm_bindgen]
pub fn set_page(
    doc_json: &str,
    first_id: &str,
    last_id: &str,
    page: Option<String>,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let next =
        engine_set_page(&doc, &template, first_id, last_id, page.as_deref()).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

#[wasm_bindgen]
pub fn apply_template(doc_json: &str, template_source: &str) -> Result<String, JsValue> {
    let doc = Document::from_json(doc_json).map_err(to_js)?;
    let next = engine_apply_template(&doc, template_source).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

fn parse_mark_kind(kind: &str) -> Result<MarkKind, EngineError> {
    match kind {
        "bold" => Ok(MarkKind::Bold),
        "italic" => Ok(MarkKind::Italic),
        "underline" => Ok(MarkKind::Underline),
        _ => Err(EngineError::NotFound {
            message: format!("unknown mark kind '{kind}'"),
        }),
    }
}

#[wasm_bindgen]
pub fn toggle_mark(
    doc_json: &str,
    from_id: &str,
    from_offset: usize,
    to_id: &str,
    to_offset: usize,
    kind: &str,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let kind = parse_mark_kind(kind).map_err(to_js)?;
    let from = MarkPoint {
        id: from_id.to_string(),
        offset: from_offset,
    };
    let to = MarkPoint {
        id: to_id.to_string(),
        offset: to_offset,
    };
    let next = engine_toggle_mark(&doc, &template, from, to, kind).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

#[wasm_bindgen]
pub fn read_clipboard(text: &str, html: &str) -> Result<String, JsValue> {
    let grid = read_table_clipboard(text, html).map_err(to_js)?;
    serde_json::to_string(&grid).map_err(|err| js_error(err.to_string()))
}

#[wasm_bindgen]
pub fn insert_table(
    doc_json: &str,
    after_id: &str,
    text: &str,
    html: &str,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let grid = read_table_clipboard(text, html).map_err(to_js)?;
    let next = engine_insert_table(&doc, &template, after_id, &grid).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

#[wasm_bindgen]
pub fn set_cell(
    doc_json: &str,
    table_id: &str,
    row: usize,
    column: usize,
    text: &str,
) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let next = engine_set_cell(&doc, &template, table_id, row, column, text).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

#[wasm_bindgen]
pub fn write_clipboard(doc_json: &str, table_id: &str) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    doc.validate(&template).map_err(to_js)?;
    let table = doc.blocks.iter().find_map(|block| match block {
        Block::Table(table) if table.id == table_id => Some(table),
        _ => None,
    });
    let Some(table) = table else {
        return Err(to_js(EngineError::NotFound {
            message: format!("unknown table id '{table_id}'"),
        }));
    };
    let data = write_table_clipboard(&table.rows);
    Ok(json!({ "text": data.text, "html": data.html }).to_string())
}

#[wasm_bindgen]
pub fn grid_op(doc_json: &str, table_id: &str, op_json: &str) -> Result<String, JsValue> {
    let (doc, template) = load(doc_json).map_err(to_js)?;
    let op = parse_grid_op_json(op_json).map_err(to_js)?;
    let next = apply_grid(&doc, &template, table_id, &op).map_err(to_js)?;
    next.to_json().map_err(to_js)
}

/// Resolved sheet geometry for page `page_number` (0-indexed) and optional
/// named page.
#[wasm_bindgen]
pub fn sheet_metrics(
    template_source: &str,
    page_number: usize,
    name: Option<String>,
) -> Result<String, JsValue> {
    let template = Template::parse(template_source).map_err(to_js)?;
    let sheet = template.page.sheet(page_number, name.as_deref());
    Ok(json!({
        "name": sheet.name,
        "paper": sheet.paper,
        "marginMM": sheet.margin_mm,
        "margin": sheet.margin,
        "gap": sheet.gap,
        "width": sheet.width,
        "height": sheet.height,
        "measure": sheet.measure,
        "room": sheet.room,
        "folio": sheet.folio.pattern(),
        "folioPosition": sheet.folio_position.name(),
    })
    .to_string())
}

/// Fill a folio pattern: the first standalone `1` is the page number, the
/// second the page count.
#[wasm_bindgen]
pub fn folio(pattern: &str, number: usize, total: usize) -> String {
    format_folio(pattern, number, total)
}

#[derive(Deserialize)]
struct ReflowBlock {
    #[serde(default)]
    page: Option<String>,
    /// Paragraph role; its template rule decides how the block keeps.
    #[serde(default)]
    role: Option<String>,
    /// Explicit keep, overriding the role's (tables, tests).
    #[serde(default)]
    keep: Option<Keep>,
    measure: MeasuredBlock,
}

#[derive(Deserialize)]
struct ReflowRequest {
    template: String,
    blocks: Vec<ReflowBlock>,
    #[serde(default)]
    before: Option<FlowState>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    first: Option<usize>,
    #[serde(default)]
    end: Option<usize>,
    #[serde(default)]
    budget: Option<usize>,
}

struct RequestSource {
    setup: PageSetup,
    blocks: Vec<ReflowBlock>,
    keeps: Vec<Keep>,
}

impl FlowSource for RequestSource {
    fn count(&self) -> usize {
        self.blocks.len()
    }

    fn setup(&self) -> &PageSetup {
        &self.setup
    }

    fn page(&self, block: usize) -> Option<&str> {
        self.blocks
            .get(block)
            .and_then(|entry| entry.page.as_deref())
    }

    fn keep(&self, block: usize) -> Keep {
        self.keeps.get(block).copied().unwrap_or(Keep::NONE)
    }

    fn measure(&self, block: usize, _width: f64, from: usize) -> MeasuredBlock {
        self.blocks[block].measure.from_offset(from)
    }
}

/// Paginate measured blocks. Request JSON:
/// `{ template, blocks: [{ page?, role?, keep?, measure }], before?, mode?, first?, end?, budget? }`.
/// A block keeps as its role's template rule says unless `keep`
/// (`{ next, previous, together }`) is given.
/// Returns a serialized `FlowState`.
#[wasm_bindgen]
pub fn reflow_pages(request_json: &str) -> Result<String, JsValue> {
    let request: ReflowRequest =
        serde_json::from_str(request_json).map_err(|err| js_error(err.to_string()))?;
    let template = Template::parse(&request.template).map_err(to_js)?;
    let keeps = request
        .blocks
        .iter()
        .map(|block| {
            block.keep.unwrap_or_else(|| {
                block
                    .role
                    .as_deref()
                    .and_then(|role| template.style(role).or_else(|| template.style("Body")))
                    .map_or(Keep::NONE, |style| style.keep)
            })
        })
        .collect();
    let source = RequestSource {
        setup: template.page,
        blocks: request.blocks,
        keeps,
    };
    let state = if request.mode.as_deref() == Some("resume") {
        let Some(before) = request.before.as_ref() else {
            return Err(js_error("resume requires a previous FlowState in 'before'"));
        };
        resume(&source, before, request.budget)
    } else {
        let first = request.first.unwrap_or(0);
        let end = request.end.unwrap_or_else(|| source.count());
        reflow(&source, request.before.as_ref(), first, end, request.budget)
    };
    serde_json::to_string(&state).map_err(|err| js_error(err.to_string()))
}

/// Map of resolved style properties for each role, for CSS generation in the
/// web shell.
#[wasm_bindgen]
pub fn resolved_styles(source: &str) -> Result<String, JsValue> {
    let template = Template::parse(source).map_err(to_js)?;
    let mut styles: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for style in &template.styles {
        styles.insert(style.name.clone(), style.resolved.clone());
    }
    serde_json::to_string(&styles).map_err(|err| js_error(err.to_string()))
}

/// Forgiving draft diagnostics for template editing, as a JSON array.
#[wasm_bindgen]
pub fn check_draft(source: &str) -> Result<String, JsValue> {
    serde_json::to_string(&check_draft_all(source)).map_err(|err| js_error(err.to_string()))
}

/// Byte offset of a UTF-16 position in `text` (clamped to a char boundary).
fn byte_at(text: &str, utf16: usize) -> usize {
    let mut units = 0usize;
    for (index, ch) in text.char_indices() {
        if units >= utf16 {
            return index;
        }
        units += ch.len_utf16();
    }
    text.len()
}

/// UTF-16 position of a byte offset in `text`.
fn utf16_at(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].encode_utf16().count()
}

/// What a key does in the template editor, as JSON `{from,to,insert,anchor,head}`
/// in UTF-16 positions, or `null` to let the text field handle it.
#[wasm_bindgen]
pub fn rules_press(source: &str, from: usize, to: usize, key: &str) -> String {
    match press_rule_key(source, byte_at(source, from), byte_at(source, to), key) {
        Some(edit) => json!({
            "from": utf16_at(source, edit.from),
            "to": utf16_at(source, edit.to),
            "insert": edit.insert,
            "anchor": utf16_at(&apply_edit(source, edit.from, edit.to, &edit.insert), edit.anchor),
            "head": utf16_at(&apply_edit(source, edit.from, edit.to, &edit.insert), edit.head),
        })
        .to_string(),
        None => "null".to_string(),
    }
}

fn apply_edit(source: &str, from: usize, to: usize, insert: &str) -> String {
    format!("{}{}{}", &source[..from], insert, &source[to..])
}

/// What Tab would add at the caret, as JSON (UTF-16 positions) or `null`.
#[wasm_bindgen]
pub fn rules_complete(source: &str, pos: usize) -> String {
    match complete_rule(source, byte_at(source, pos)) {
        Some(offer) => {
            let after = apply_edit(source, offer.from, offer.to, &offer.insert);
            json!({
                "from": utf16_at(source, offer.from),
                "to": utf16_at(source, offer.to),
                "insert": offer.insert,
                "anchor": utf16_at(&after, offer.anchor),
                "head": utf16_at(&after, offer.head),
                "typed": offer.typed,
                "options": offer.options,
                "ghost": offer.ghost,
                "swap": offer.swap,
            })
            .to_string()
        }
        None => "null".to_string(),
    }
}

/// Problems, colour tokens, and name ranges of a draft template, as JSON with
/// UTF-16 positions.
#[wasm_bindgen]
pub fn rules_check(source: &str) -> String {
    let look = check_rules(source);
    let at = |byte: usize| utf16_at(source, byte);
    json!({
        "problems": look.problems.iter().map(|p| json!({
            "from": at(p.from), "to": at(p.to), "message": p.message, "link": p.link,
        })).collect::<Vec<_>>(),
        "tokens": look.tokens.iter().map(|t| json!([at(t.from), at(t.to), t.kind])).collect::<Vec<_>>(),
        "names": look.names.iter().map(|[a, b]| json!([at(*a), at(*b)])).collect::<Vec<_>>(),
    })
    .to_string()
}

/// Every rule of a template as JSON `[{name, from, to, text, page}]`
/// (UTF-16 positions; `text` is the rule in its tidy form).
#[wasm_bindgen]
pub fn rules_blocks(source: &str) -> String {
    let at = |byte: usize| utf16_at(source, byte);
    json!(rule_blocks(source)
        .iter()
        .map(|r| json!({
            "name": r.name, "from": at(r.from), "to": at(r.to), "text": r.text, "page": r.page,
        }))
        .collect::<Vec<_>>())
    .to_string()
}

/// Move rule `name` before rule `before` (empty: to the end); `null` if missing.
#[wasm_bindgen]
pub fn rules_move(source: &str, name: &str, before: &str) -> String {
    let before = (!before.is_empty()).then_some(before);
    match move_rule(source, name, before) {
        Some(text) => json!(text).to_string(),
        None => "null".to_string(),
    }
}

/// The template in its canonical form.
#[wasm_bindgen]
pub fn rules_tidy(source: &str) -> String {
    tidy_rules(source)
}

/// The next value after `pos` to select with Tab, as `[anchor, head]` or `null`.
#[wasm_bindgen]
pub fn rules_next_value(source: &str, pos: usize) -> String {
    match next_rule_value(source, byte_at(source, pos)) {
        Some((from, to)) => json!([utf16_at(source, from), utf16_at(source, to)]).to_string(),
        None => "null".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"{
        "version": 2,
        "template": "Body {} Title { marker: \"1.\"; next: Body; }",
        "blocks": [
            { "type": "paragraph", "id": "p1", "role": "Title", "text": "Hello" }
        ],
        "marks": []
    }"#;

    #[test]
    fn json_exports_work_on_success_paths() {
        assert_eq!(document_version(), 2);
        assert!(!engine_version().is_empty());
        assert!(default_template().contains("Body {"));

        let template = parse_template(DEFAULT_TEMPLATE).unwrap();
        let template: Value = serde_json::from_str(&template).unwrap();
        assert!(template["styleOrder"]
            .as_array()
            .unwrap()
            .contains(&json!("Body")));
        assert_eq!(template["page"]["named"][0]["name"], "Landscape");
        assert_eq!(template["table"]["numeric-align"], "right");
        assert_eq!(template["table"]["continued"], "\"(continued)\"");

        let metrics = sheet_metrics(DEFAULT_TEMPLATE, 0, None).unwrap();
        let metrics: Value = serde_json::from_str(&metrics).unwrap();
        assert_eq!(metrics["name"], "A4portrait");
        assert!(metrics["room"].as_f64().unwrap() > 900.0);
        assert!(metrics["folio"].is_null());
        assert_eq!(metrics["folioPosition"], "bottom-center");
        let folio_metrics = sheet_metrics(
            "Body {} Page { folio: \"Page 1 of 1\"; folio-position: bottom-right; }",
            1,
            None,
        )
        .unwrap();
        let folio_metrics: Value = serde_json::from_str(&folio_metrics).unwrap();
        assert_eq!(folio_metrics["folio"], "Page 1 of 1");
        assert_eq!(folio_metrics["folioPosition"], "bottom-right");
        assert_eq!(folio("Page 1 of 1", 3, 12), "Page 3 of 12");

        assert_eq!(validate_document(DOC).unwrap(), DOC);
        let numbers: Value = serde_json::from_str(&numbers(DOC).unwrap()).unwrap();
        assert_eq!(numbers[0]["marker"], "1.");
        assert_eq!(numbers[0]["text"], "Hello");
    }

    #[test]
    fn clipboard_and_reflow_json_exports() {
        let grid = read_clipboard("a\tb\nc\td", "").unwrap();
        let grid: Value = serde_json::from_str(&grid).unwrap();
        assert_eq!(grid[1][1]["text"], "d");

        let request = r#"{
            "template": "Body {}",
            "blocks": [
                { "measure": {
                    "before": 0, "space": 0, "after": 0, "tail": 0,
                    "ends": [0, 100, 200], "starts": [0, 1, 2],
                    "least": 2, "rest": 2, "breaks": null
                } }
            ],
            "first": 0,
            "end": 1
        }"#;
        let state: Value = serde_json::from_str(&reflow_pages(request).unwrap()).unwrap();
        assert_eq!(state["pages"].as_array().unwrap().len(), 1);
        assert!(state["pending"].is_null());
    }

    fn lines(count: usize, chars: usize) -> Value {
        json!({
            "before": 0, "space": 0, "after": 0, "tail": 0,
            "ends": (0..=count).map(|k| k as f64 * 100.0).collect::<Vec<_>>(),
            "starts": (0..=count).map(|k| k * chars).collect::<Vec<_>>(),
            "least": 2, "rest": 2, "breaks": null
        })
    }

    fn page_starts(request: Value) -> Vec<(u64, u64)> {
        let state: Value =
            serde_json::from_str(&reflow_pages(&request.to_string()).unwrap()).unwrap();
        state["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|page| {
                (
                    page["block"].as_u64().unwrap(),
                    page["offset"].as_u64().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn reflow_splits_at_text_offsets_and_keeps_by_role() {
        // Twenty lines of 37 characters: pages start at the text offset of
        // lines 9 and 18, and the continuation is measured from there.
        let long = json!({
            "template": "Body {}",
            "blocks": [ { "role": "Body", "measure": lines(20, 37) } ],
        });
        assert_eq!(page_starts(long), vec![(0, 0), (0, 9 * 37), (0, 18 * 37)]);

        // A Heading keeps with the next paragraph by default; Body does not.
        let request = |role: &str| {
            json!({
                "template": "Body {} Heading {} Lead {}",
                "blocks": [
                    { "role": "Body", "measure": lines(8, 40) },
                    { "role": role, "measure": lines(1, 40) },
                    { "role": "Body", "measure": lines(4, 40) },
                ],
            })
        };
        assert_eq!(page_starts(request("Heading")), vec![(0, 0), (1, 0)]);
        assert_eq!(page_starts(request("Lead")), vec![(0, 0), (2, 0)]);
        // An explicit keep overrides the role.
        let mut explicit = request("Lead");
        explicit["blocks"][1]["keep"] = json!({ "next": true });
        assert_eq!(page_starts(explicit), vec![(0, 0), (1, 0)]);
        assert_eq!(
            serde_json::from_str::<Keep>(r#"{ "previous": true }"#).unwrap(),
            Keep {
                previous: true,
                ..Keep::NONE
            }
        );
    }
}
