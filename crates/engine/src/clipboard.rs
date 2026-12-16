//! Zero-DOM clipboard table parsing and serialization.
//!
//! Spreadsheet HTML is tokenized without a browser or DOM, expanded into the
//! same rectangular grid as `.omakase` tables (merged cells own their top-left
//! slot, covered slots are `None`), and stripped of source styling. Plain
//! tab-separated text is the fallback. Clipboard content is never executed.

use serde::{Deserialize, Serialize};

use crate::document::{Cell, CellValue};
use crate::error::EngineError;
use crate::tables::normalize_newlines;

/// Maximum number of slots in an imported table.
pub const MAX_CELLS: usize = 10_000;
/// Maximum combined input size of text + HTML, in UTF-16 code units.
pub const MAX_INPUT_CHARS: usize = 1_000_000;

/// One imported clipboard cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipCell {
    pub text: String,
    pub value: Option<CellValue>,
    pub row_span: usize,
    pub col_span: usize,
}

impl ClipCell {
    /// A plain 1x1 cell containing `text`.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            value: None,
            row_span: 1,
            col_span: 1,
        }
    }
}

/// A rectangular clipboard grid. `None` marks a slot covered by a merged cell.
pub type ClipboardGrid = Vec<Vec<Option<ClipCell>>>;

/// Tab-separated clipboard output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableClipboard {
    pub text: String,
    pub html: String,
}

fn clipboard_error(message: impl Into<String>) -> EngineError {
    EngineError::Clipboard {
        message: message.into(),
    }
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Parse tab-separated text. Quoted fields may contain literal tabs, newlines,
/// and doubled quotes. CRLF/CR are normalized to `\n`.
pub fn parse_tsv(source: &str) -> Result<Vec<Vec<String>>, EngineError> {
    let text = normalize_newlines(source);
    let chars: Vec<char> = text.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut closed = false;
    let mut index = 0usize;

    while index < chars.len() {
        let ch = chars[index];
        if quoted {
            if ch != '"' {
                field.push(ch);
            } else if chars.get(index + 1) == Some(&'"') {
                field.push('"');
                index += 1;
            } else {
                quoted = false;
                closed = true;
            }
        } else if ch == '\t' || ch == '\n' {
            row.push(std::mem::take(&mut field));
            closed = false;
            if ch == '\n' {
                rows.push(std::mem::take(&mut row));
            }
        } else if closed {
            return Err(clipboard_error("unexpected text after quoted field"));
        } else if ch == '"' && field.is_empty() {
            quoted = true;
        } else {
            field.push(ch);
        }
        index += 1;
    }

    if quoted {
        return Err(clipboard_error("unclosed quoted field"));
    }
    if !text.ends_with('\n') {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

/// Read a table from clipboard payloads, preferring HTML when it contains a
/// table and falling back to tab-separated text.
pub fn read_table_clipboard(text: &str, html: &str) -> Result<ClipboardGrid, EngineError> {
    if utf16_len(text).saturating_add(utf16_len(html)) > MAX_INPUT_CHARS {
        return Err(clipboard_error("clipboard table too large"));
    }

    let rows = if html.is_empty() {
        Vec::new()
    } else {
        parse_html_table(html)?
    };

    if rows.is_empty() {
        return tsv_grid(text);
    }

    expand_rows(rows)
}

fn empty_cell() -> ClipCell {
    ClipCell::text("")
}

fn tsv_grid(text: &str) -> Result<ClipboardGrid, EngineError> {
    let lines = parse_tsv(text)?;
    let width = lines.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 || width.saturating_mul(lines.len()) > MAX_CELLS {
        return Err(clipboard_error("empty or oversized range"));
    }
    Ok(lines
        .into_iter()
        .map(|line| {
            let mut row: Vec<Option<ClipCell>> = line
                .into_iter()
                .map(|text| Some(ClipCell::text(text)))
                .collect();
            row.resize_with(width, || Some(empty_cell()));
            row
        })
        .collect())
}

/// Expand parsed HTML rows (with spans) into a rectangular grid.
fn expand_rows(rows: Vec<Vec<ClipCell>>) -> Result<ClipboardGrid, EngineError> {
    let row_count = rows.len();
    // Outer None = undefined slot; Some(None) = covered slot; Some(Some(cell)) = cell.
    let mut grid: Vec<Vec<Option<Option<ClipCell>>>> = vec![Vec::new(); row_count];
    let mut width = 0usize;

    for (r, line) in rows.into_iter().enumerate() {
        let mut c = 0usize;
        for entry in line {
            while grid[r]
                .get(c)
                .is_some_and(|slot: &Option<Option<ClipCell>>| slot.is_some())
            {
                c += 1;
            }
            let row_span = entry.row_span;
            let col_span = entry.col_span;
            width = width.max(c + col_span);
            if width.saturating_mul(row_count) > MAX_CELLS || r + row_span > row_count {
                return Err(clipboard_error("oversized or incomplete table"));
            }
            for row_slot in grid.iter_mut().skip(r).take(row_span) {
                if row_slot.len() < c + col_span {
                    row_slot.resize(c + col_span, None);
                }
                for slot in row_slot.iter_mut().skip(c).take(col_span) {
                    if slot.is_some() {
                        return Err(clipboard_error("overlapping clipboard cells"));
                    }
                    *slot = Some(None);
                }
            }
            if grid[r].len() <= c {
                grid[r].resize(c + 1, None);
            }
            grid[r][c] = Some(Some(entry));
            c += col_span;
        }
    }

    if width == 0 {
        return Err(clipboard_error("empty clipboard table"));
    }
    Ok((0..row_count)
        .map(|r| {
            (0..width)
                .map(|c| match grid[r].get(c) {
                    Some(Some(cell)) => cell.clone(),
                    Some(None) => None,
                    None => Some(empty_cell()),
                })
                .collect()
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Minimal HTML tokenizer for clipboard tables
// ---------------------------------------------------------------------------

enum Token {
    Text(String),
    Open {
        name: String,
        attrs: Vec<(String, String)>,
        #[allow(dead_code)]
        self_closing: bool,
    },
    Close(String),
}

struct HtmlTokenizer<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> HtmlTokenizer<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn next_token(&mut self) -> Option<Token> {
        loop {
            if self.pos >= self.input.len() {
                return None;
            }
            let rest = &self.input[self.pos..];
            if !rest.starts_with('<') {
                let end = rest.find('<').unwrap_or(rest.len());
                let text = &rest[..end];
                self.pos += end;
                return Some(Token::Text(decode_entities(text)));
            }
            if rest.starts_with("<!--") {
                if let Some(end) = rest.find("-->") {
                    self.pos += end + 3;
                } else {
                    self.pos = self.input.len();
                }
                continue;
            }
            if rest.starts_with("<!") || rest.starts_with("<?") {
                if let Some(end) = rest.find('>') {
                    self.pos += end + 1;
                } else {
                    self.pos = self.input.len();
                }
                continue;
            }
            if let Some(after) = rest.strip_prefix("</") {
                if let Some(end) = after.find('>') {
                    let name = after[..end].trim().to_ascii_lowercase();
                    self.pos += 2 + end + 1;
                    return Some(Token::Close(name));
                }
                self.pos += 1;
                return Some(Token::Text("<".to_string()));
            }

            let bytes = rest.as_bytes();
            let mut i = 1usize;
            let name_start = i;
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && bytes[i] != b'>'
                && bytes[i] != b'/'
            {
                i += 1;
            }
            if i == name_start {
                self.pos += 1;
                return Some(Token::Text("<".to_string()));
            }
            let name = rest[name_start..i].to_ascii_lowercase();
            let mut attrs: Vec<(String, String)> = Vec::new();
            let mut self_closing = false;
            loop {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i >= bytes.len() {
                    break;
                }
                if bytes[i] == b'>' {
                    i += 1;
                    break;
                }
                if bytes[i] == b'/' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'>' {
                        self_closing = true;
                        i += 1;
                        break;
                    }
                    continue;
                }
                let attr_start = i;
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && bytes[i] != b'='
                    && bytes[i] != b'>'
                    && bytes[i] != b'/'
                {
                    i += 1;
                }
                let attr_name = rest[attr_start..i].to_ascii_lowercase();
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                let mut value = String::new();
                if i < bytes.len() && bytes[i] == b'=' {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                        let quote = bytes[i];
                        i += 1;
                        let value_start = i;
                        while i < bytes.len() && bytes[i] != quote {
                            i += 1;
                        }
                        value = decode_entities(&rest[value_start..i]);
                        if i < bytes.len() {
                            i += 1;
                        }
                    } else {
                        let value_start = i;
                        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>'
                        {
                            i += 1;
                        }
                        value = decode_entities(&rest[value_start..i]);
                    }
                }
                if !attr_name.is_empty() {
                    attrs.push((attr_name, value));
                }
            }
            self.pos += i;
            return Some(Token::Open {
                name,
                attrs,
                self_closing,
            });
        }
    }
}

fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut output = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(index) = rest.find('&') {
        output.push_str(&rest[..index]);
        let after = &rest[index..];
        if let Some(semicolon) = after.find(';') {
            let entity = &after[1..semicolon];
            if let Some(decoded) = decode_entity(entity) {
                output.push_str(&decoded);
                rest = &after[semicolon + 1..];
                continue;
            }
        }
        output.push('&');
        rest = &after[1..];
    }
    output.push_str(rest);
    output
}

fn decode_entity(entity: &str) -> Option<String> {
    match entity {
        "amp" => Some("&".to_string()),
        "lt" => Some("<".to_string()),
        "gt" => Some(">".to_string()),
        "quot" => Some("\"".to_string()),
        "apos" => Some("'".to_string()),
        "nbsp" => Some("\u{a0}".to_string()),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(|ch| ch.to_string())
        }
        _ if entity.starts_with('#') => entity[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|ch| ch.to_string()),
        _ => None,
    }
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn parse_span(attrs: &[(String, String)], name: &str) -> Result<usize, EngineError> {
    let Some(raw) = attr(attrs, name) else {
        return Ok(1);
    };
    let number = raw
        .trim()
        .parse::<f64>()
        .map_err(|_| clipboard_error("invalid clipboard span"))?;
    if !number.is_finite() || number.fract() != 0.0 || number < 1.0 || number > MAX_CELLS as f64 {
        return Err(clipboard_error("invalid clipboard span"));
    }
    Ok(number as usize)
}

fn parse_cell_value(attrs: &[(String, String)]) -> Option<CellValue> {
    if let Some(raw) = attr(attrs, "x:num") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            if let Ok(number) = trimmed.parse::<f64>() {
                if number.is_finite() {
                    return Some(CellValue::Number(number));
                }
            }
        }
    }
    if let Some(raw) = attr(attrs, "data-sheets-value") {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
            let kind = value.get("1").and_then(serde_json::Value::as_i64);
            if kind == Some(2) {
                if let Some(number) = value.get("2").and_then(serde_json::Value::as_f64) {
                    if number.is_finite() {
                        return Some(CellValue::Number(number));
                    }
                }
            }
        }
    }
    None
}

fn is_skipped_tag(tag: &str) -> bool {
    matches!(tag, "script" | "style" | "template")
}

fn parse_html_table(html: &str) -> Result<Vec<Vec<ClipCell>>, EngineError> {
    let mut tokenizer = HtmlTokenizer::new(html);
    let mut rows: Vec<Vec<ClipCell>> = Vec::new();
    let mut active = false;
    let mut done = false;
    let mut row_active = false;
    let mut cell: Option<ClipCell> = None;
    let mut skip = 0usize;
    let mut columns = 0usize;

    let finish = |cell: &mut Option<ClipCell>, rows: &mut Vec<Vec<ClipCell>>, row_active: bool| {
        if let Some(mut current) = cell.take() {
            current.text = normalize_newlines(&current.text);
            if row_active {
                if let Some(row) = rows.last_mut() {
                    row.push(current);
                }
            }
        }
    };

    while let Some(token) = tokenizer.next_token() {
        match token {
            Token::Text(data) => {
                if let Some(current) = cell.as_mut() {
                    if skip == 0 {
                        current.text.push_str(&data);
                    }
                }
            }
            Token::Open { name, attrs, .. } => {
                if done {
                    continue;
                }
                if name == "table" {
                    if active {
                        return Err(clipboard_error("nested tables are unsupported"));
                    }
                    active = true;
                }
                if !active {
                    continue;
                }
                if is_skipped_tag(&name) {
                    skip += 1;
                }
                if skip > 0 {
                    continue;
                }
                if name == "tr" {
                    finish(&mut cell, &mut rows, row_active);
                    rows.push(Vec::new());
                    row_active = true;
                    columns = 0;
                    if rows.len() > MAX_CELLS {
                        return Err(clipboard_error("too many rows"));
                    }
                } else if row_active && (name == "th" || name == "td") {
                    finish(&mut cell, &mut rows, row_active);
                    let row_span = parse_span(&attrs, "rowspan")?;
                    let col_span = parse_span(&attrs, "colspan")?;
                    if row_span.saturating_mul(col_span) > MAX_CELLS {
                        return Err(clipboard_error("invalid clipboard span"));
                    }
                    cell = Some(ClipCell {
                        text: String::new(),
                        value: parse_cell_value(&attrs),
                        row_span,
                        col_span,
                    });
                    columns += 1;
                    if columns > MAX_CELLS {
                        return Err(clipboard_error("too many columns"));
                    }
                } else if let Some(current) = cell.as_mut() {
                    let breaks_line = name == "br"
                        || (matches!(name.as_str(), "div" | "p")
                            && !current.text.is_empty()
                            && !current.text.ends_with('\n'));
                    if breaks_line {
                        current.text.push('\n');
                    }
                }
            }
            Token::Close(name) => {
                if !active {
                    continue;
                }
                if is_skipped_tag(&name) {
                    skip = skip.saturating_sub(1);
                }
                if skip > 0 {
                    continue;
                }
                if matches!(name.as_str(), "th" | "td" | "tr" | "table") {
                    finish(&mut cell, &mut rows, row_active);
                }
                if name == "tr" {
                    row_active = false;
                }
                if name == "table" {
                    active = false;
                    done = true;
                }
            }
        }
    }

    Ok(rows)
}

// ---------------------------------------------------------------------------
// Clipboard serialization
// ---------------------------------------------------------------------------

fn cell_text(cell: &Cell) -> String {
    cell.paragraphs
        .iter()
        .map(|paragraph| paragraph.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn quote_tsv(value: &str) -> String {
    if value.contains(['\t', '\n', '"']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\n', "<br>")
}

/// Serialize table rows as TSV and HTML clipboard payloads.
pub fn write_table_clipboard(rows: &[Vec<Option<Cell>>]) -> TableClipboard {
    let text = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|slot| {
                    let value = slot.as_ref().map(cell_text).unwrap_or_default();
                    quote_tsv(&value)
                })
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n");

    let mut html = String::from("<table>");
    for row in rows {
        html.push_str("<tr>");
        for cell in row.iter().flatten() {
            html.push_str(&format!(
                "<td rowspan=\"{}\" colspan=\"{}\"",
                cell.row_span, cell.col_span
            ));
            if let Some(CellValue::Number(number)) = &cell.value {
                if number.is_finite() {
                    html.push_str(&format!(" x:num=\"{number}\""));
                }
            }
            html.push('>');
            html.push_str(&escape_html(&cell_text(cell)));
            html.push_str("</td>");
        }
        html.push_str("</tr>");
    }
    html.push_str("</table>");

    TableClipboard { text, html }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_html() -> &'static str {
        r#"<html xmlns:x="urn:schemas-microsoft-com:office:excel"><body>
<!--StartFragment--><table>
<tr><th rowspan="1">Stage</th><th colspan="2">Demand (MLD)</th></tr>
<tr><td>001</td><td x:num="2.5">2.50</td><td>4.00</td></tr>
<tr><td>002</td><td x:num="5">5.00</td><td>8.00</td></tr>
</table><!--EndFragment-->
</body></html>"#
    }

    #[test]
    fn parse_tsv_handles_quotes_tabs_newlines_and_errors() {
        assert_eq!(
            parse_tsv("a\tb\nc\td").unwrap(),
            vec![vec!["a", "b"], vec!["c", "d"]]
        );
        assert_eq!(parse_tsv("a\tb\n").unwrap(), vec![vec!["a", "b"]]);
        assert_eq!(
            parse_tsv("\"a\tb\"\t\"c\"\"d\"\n\"line1\nline2\"\t").unwrap(),
            vec![
                vec!["a\tb".to_string(), "c\"d".to_string()],
                vec!["line1\nline2".to_string(), String::new()],
            ]
        );
        assert_eq!(
            parse_tsv("a\r\nb\rc").unwrap(),
            vec![vec!["a"], vec!["b"], vec!["c"]]
        );
        assert!(parse_tsv("\"unclosed").is_err());
        assert!(parse_tsv("\"closed\" extra").is_err());
    }

    #[test]
    fn html_table_prefers_spans_and_displayed_strings_and_ignores_executable_elements() {
        let grid = read_table_clipboard("", fixture_html()).unwrap();
        assert_eq!(grid.len(), 3);
        assert_eq!(grid[0].len(), 3);
        let header = grid[0][1].as_ref().unwrap();
        assert_eq!(header.col_span, 2);
        assert!(grid[0][2].is_none());
        let numeric = grid[1][1].as_ref().unwrap();
        assert_eq!(numeric.value, Some(CellValue::Number(2.5)));
        assert_eq!(numeric.text, "2.50");
        assert_eq!(grid[1][0].as_ref().unwrap().text, "001");
        assert_eq!(
            grid[2][1].as_ref().unwrap().value,
            Some(CellValue::Number(5.0))
        );

        let source = r#"<table><tr><td rowspan="2">001<br>Area &amp; flow<script>bad()</script></td><td>20%</td></tr><tr><td>=1+1</td></tr></table>"#;
        let grid = read_table_clipboard("fallback", source).unwrap();
        assert_eq!(grid.len(), 2);
        assert_eq!(grid[0][0].as_ref().unwrap().text, "001\nArea & flow");
        assert!(grid[1][0].is_none());
        assert_eq!(grid[1][1].as_ref().unwrap().text, "=1+1");
        assert_eq!(grid[0][0].as_ref().unwrap().row_span, 2);
    }

    #[test]
    fn html_accepts_google_sheets_values_and_style_template_skips() {
        let source = r#"<table><tr><td data-sheets-value="{&quot;1&quot;:2,&quot;2&quot;:12.5}">12.50</td><style>.x{}</style><td><p>One</p><p>Two</p></td></tr></table>"#;
        let grid = read_table_clipboard("", source).unwrap();
        assert_eq!(
            grid[0][0].as_ref().unwrap().value,
            Some(CellValue::Number(12.5))
        );
        assert_eq!(grid[0][1].as_ref().unwrap().text, "One\nTwo");
    }

    #[test]
    fn html_rejects_oversized_nested_and_incomplete_tables() {
        assert!(read_table_clipboard(
            "",
            r#"<table><tr><td colspan="1000000">x</td></tr></table>"#
        )
        .is_err());
        assert!(
            read_table_clipboard("", "<table><tr><td><table></table></td></tr></table>").is_err()
        );
        assert!(
            read_table_clipboard("", r#"<table><tr><td rowspan="2">x</td></tr></table>"#).is_err()
        );
        assert!(read_table_clipboard(&"a".repeat(MAX_INPUT_CHARS + 1), "").is_err());
    }

    #[test]
    fn tsv_fallback_pads_rows_rectangular() {
        let grid = read_table_clipboard("One\tTwo\n3\t4\t5", "").unwrap();
        assert_eq!(grid.len(), 2);
        assert_eq!(grid[0].len(), 3);
        assert_eq!(grid[0][2].as_ref().unwrap().text, "");
        assert_eq!(grid[1][2].as_ref().unwrap().text, "5");
        assert!(read_table_clipboard("a\tb\nc\td", "<div>not a table</div>").is_ok());
    }

    #[test]
    fn write_clipboard_round_trips_through_reader() {
        use crate::document::Paragraph;
        let cell = |row_span, col_span, text: &str, value| Cell {
            row_span,
            col_span,
            value,
            paragraphs: text
                .split('\n')
                .enumerate()
                .map(|(i, line)| Paragraph {
                    id: format!("p{i}"),
                    role: "Body".to_string(),
                    text: line.to_string(),
                    page: None,
                })
                .collect(),
        };
        let rows = vec![
            vec![
                Some(cell(2, 1, "001\nArea & flow", None)),
                Some(cell(1, 1, "20%", None)),
            ],
            vec![None, Some(cell(1, 1, "=1+1", None))],
        ];
        let data = write_table_clipboard(&rows);
        assert_eq!(data.text, "\"001\nArea & flow\"\t20%\n\t=1+1");
        assert!(data.html.contains("rowspan=\"2\""));
        assert!(data.html.contains("001<br>Area &amp; flow"));
        let parsed = read_table_clipboard(&data.text, &data.html).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0][0].as_ref().unwrap().text, "001\nArea & flow");
        assert!(parsed[1][0].is_none());
        assert_eq!(parsed[1][1].as_ref().unwrap().text, "=1+1");

        let numeric = vec![vec![Some(cell(1, 1, "2.50", Some(CellValue::Number(2.5))))]];
        let data = write_table_clipboard(&numeric);
        assert!(data.html.contains("x:num=\"2.5\""));
        let parsed = read_table_clipboard(&data.text, &data.html).unwrap();
        assert_eq!(
            parsed[0][0].as_ref().unwrap().value,
            Some(CellValue::Number(2.5))
        );
    }
}
