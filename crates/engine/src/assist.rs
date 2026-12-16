//! Emmet-style abbreviations and Tab completion for template rules.

use serde::{Deserialize, Serialize};

use crate::template::STYLE_PROPERTIES;

/// A text replacement over a byte range of the template source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replacement {
    pub from: usize,
    pub to: usize,
    pub text: String,
}

/// Completion result for the cursor position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistResult {
    /// Inline ghost text to show (the full replacement text).
    pub suggestion: Option<String>,
    /// Replacement to apply when Tab is pressed.
    pub replacement: Option<Replacement>,
    /// Other candidate completions for the same token.
    pub alternatives: Vec<String>,
    /// `declaration`, `block`, `page`, or `none`.
    pub kind: String,
}

impl AssistResult {
    fn none() -> Self {
        Self {
            suggestion: None,
            replacement: None,
            alternatives: Vec::new(),
            kind: "none".to_string(),
        }
    }

    fn replacement(replacement: Replacement, kind: &str, alternatives: Vec<String>) -> Self {
        Self {
            suggestion: Some(replacement.text.clone()),
            replacement: Some(replacement),
            alternatives,
            kind: kind.to_string(),
        }
    }
}

fn clamp_boundary(source: &str, cursor: usize) -> usize {
    let mut cursor = cursor.min(source.len());
    while cursor > 0 && !source.is_char_boundary(cursor) {
        cursor -= 1;
    }
    cursor
}

fn brace_depth_before(source: &str, cursor: usize) -> usize {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in source[..cursor].chars() {
        if let Some(active) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == active {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

fn line_start(source: &str, cursor: usize) -> usize {
    source[..cursor].rfind('\n').map_or(0, |index| index + 1)
}

fn token_start(source: &str, cursor: usize) -> usize {
    let bytes = source.as_bytes();
    let mut index = cursor;
    while index > 0 {
        let ch = bytes[index - 1] as char;
        if ch.is_whitespace() || matches!(ch, '{' | '}' | ';') {
            break;
        }
        index -= 1;
    }
    index
}

fn is_rule_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

/// Existing style names found in the (possibly unfinished) source.
fn existing_style_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        let Some(brace) = trimmed.find('{') else {
            continue;
        };
        let header = trimmed[..brace].trim();
        if header == "Page" || header.starts_with("Page ") {
            continue;
        }
        if is_rule_name(header) && !names.iter().any(|name| name == header) {
            names.push(header.to_string());
        }
    }
    names
}

/// Body declarations of an existing style rule, trimmed for re-indenting.
fn style_body_lines(source: &str, name: &str) -> Option<Vec<String>> {
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        let Some(header) = trimmed.strip_suffix('{') else {
            continue;
        };
        if header.trim() != name {
            continue;
        }
        let mut body = Vec::new();
        for body_line in lines.by_ref() {
            let body_trimmed = body_line.trim();
            if body_trimmed == "}" || body_trimmed.ends_with('}') {
                break;
            }
            if !body_trimmed.is_empty() {
                body.push(body_trimmed.to_string());
            }
        }
        return Some(body);
    }
    None
}

fn declaration_completion(token: &str) -> Option<(String, Vec<String>)> {
    let lower = token.to_ascii_lowercase();
    let numeric_suffix = |prefix: &str| -> Option<&str> {
        let rest = token.strip_prefix(prefix)?;
        if rest.is_empty() {
            return None;
        }
        let split = rest
            .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
            .unwrap_or(rest.len());
        let number = &rest[..split];
        let unit = &rest[split..];
        if number.is_empty()
            || !number.chars().any(|ch| ch.is_ascii_digit())
            || number.parse::<f64>().is_err()
        {
            return None;
        }
        if unit.is_empty() || unit.chars().all(|ch| ch.is_ascii_alphabetic()) {
            Some(rest)
        } else {
            None
        }
    };
    let with_default_unit = |rest: &str, unit: &str| -> String {
        let split = rest
            .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
            .unwrap_or(rest.len());
        if split == rest.len() {
            format!("{rest}{unit}")
        } else {
            rest.to_string()
        }
    };

    let declarations: [(&str, &str, &str); 6] = [
        ("fs", "font-size", "pt"),
        ("pb", "padding-bottom", "pt"),
        ("pt", "padding-top", "pt"),
        ("pl", "padding-left", "pt"),
        ("pr", "padding-right", "pt"),
        ("lh", "line-height", ""),
    ];
    for (prefix, property, unit) in declarations {
        if let Some(rest) = numeric_suffix(prefix) {
            let value = if unit.is_empty() {
                rest.to_string()
            } else {
                with_default_unit(rest, unit)
            };
            return Some((format!("{property}: {value};"), Vec::new()));
        }
    }
    if let Some(rest) = token.strip_prefix("fw") {
        if !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit()) {
            return Some((format!("font-weight: {rest};"), Vec::new()));
        }
    }
    let named_color = if STYLE_PROPERTIES.contains(&lower.as_str()) {
        None
    } else {
        token.strip_prefix('c').and_then(|rest| {
            if let Some(hex) = rest.strip_prefix('#') {
                if !hex.is_empty() && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
                    return Some(format!("color: #{hex};"));
                }
            } else if rest.len() >= 3 && rest.chars().all(|ch| ch.is_ascii_alphabetic()) {
                return Some(format!("color: {rest};"));
            }
            None
        })
    };
    if let Some(color) = named_color
        .as_ref()
        .filter(|_| !lower.starts_with("center"))
    {
        return Some((color.clone(), Vec::new()));
    }

    // Word triggers.
    let triggers: [(&str, &str); 7] = [
        ("center", "text-align: center;"),
        ("left", "text-align: left;"),
        ("right", "text-align: right;"),
        ("justify", "text-align: justify;"),
        ("italic", "font-style: italic;"),
        ("bold", "font-weight: 600;"),
        ("normal", "font-style: normal;"),
    ];
    let mut matches: Vec<(&str, &str)> = triggers
        .iter()
        .copied()
        .filter(|(word, _)| word.starts_with(&lower) && lower.len() >= 3)
        .collect();
    if matches.is_empty() {
        if let Some(color) = named_color {
            return Some((color, Vec::new()));
        }
        return None;
    }
    matches.sort_by_key(|(word, _)| word.len());
    let (_, first) = matches[0];
    let alternatives = matches[1..]
        .iter()
        .map(|(_, declaration)| (*declaration).to_string())
        .collect();
    Some((first.to_string(), alternatives))
}

fn block_completion(source: &str, token: &str, from: usize, to: usize) -> Option<AssistResult> {
    let existing = existing_style_names(source);
    if token == "Page" || token.starts_with("Page ") {
        let text = format!("{token} {{\n  \n}}");
        return Some(AssistResult::replacement(
            Replacement { from, to, text },
            "page",
            Vec::new(),
        ));
    }
    if !is_rule_name(token) || existing.iter().any(|name| name == token) {
        return None;
    }

    let mut base: Option<String> = existing
        .iter()
        .filter(|name| token.ends_with(name.as_str()))
        .max_by_key(|name| name.len())
        .cloned();
    if base.is_none() {
        base = existing
            .iter()
            .find(|name| {
                token.strip_prefix(name.as_str()).is_some_and(|rest| {
                    !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit())
                })
            })
            .cloned();
    }

    let body = base
        .as_deref()
        .and_then(|name| style_body_lines(source, name))
        .unwrap_or_default();
    let text = if body.is_empty() {
        format!("{token} {{\n  \n}}")
    } else {
        let mut out = format!("{token} {{\n");
        for line in body {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
        out.push('}');
        out
    };
    let alternatives = existing
        .iter()
        .filter(|name| name.starts_with(token) && name.as_str() != token)
        .cloned()
        .collect();
    Some(AssistResult::replacement(
        Replacement { from, to, text },
        "block",
        alternatives,
    ))
}

/// Complete a template declaration or rule header at `cursor` (byte offset).
pub fn complete(source: &str, cursor: usize) -> AssistResult {
    let cursor = clamp_boundary(source, cursor);
    let depth = brace_depth_before(source, cursor);

    if depth == 0 {
        let line_start = line_start(source, cursor);
        let prefix = &source[line_start..cursor];
        let trimmed = prefix.trim_start();
        let from = line_start + (prefix.len() - trimmed.len());
        let token = trimmed.trim_end();
        if token.is_empty() {
            return AssistResult::none();
        }
        return block_completion(source, token, from, cursor).unwrap_or_else(AssistResult::none);
    }

    let start = token_start(source, cursor);
    let token = &source[start..cursor];
    if token.is_empty() || token.contains(':') {
        return AssistResult::none();
    }
    match declaration_completion(token) {
        Some((declaration, alternatives)) => AssistResult::replacement(
            Replacement {
                from: start,
                to: cursor,
                text: declaration,
            },
            "declaration",
            alternatives,
        ),
        None => AssistResult::none(),
    }
}

fn length_with_unit(value: &str, default_unit: &str) -> String {
    if value.parse::<f64>().is_ok() {
        format!("{value}{default_unit}")
    } else {
        value.to_string()
    }
}

fn normalize_enter_value(key: &str, value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    let normalized = match key {
        "font-family" => value.to_string(),
        "font-size" | "word-spacing" | "text-indent" | "padding-top" | "padding-bottom"
        | "padding-left" | "padding-right" => length_with_unit(value, "pt"),
        "letter-spacing" => length_with_unit(value, "em"),
        "line-height" => value.to_string(),
        "font-weight" => match value.to_ascii_lowercase().as_str() {
            "bold" => "600".to_string(),
            "normal" => "400".to_string(),
            _ => value.to_string(),
        },
        "font-style" | "text-align" | "text-transform" | "text-decoration" => {
            value.to_ascii_lowercase()
        }
        "color" => {
            if !value.starts_with('#')
                && matches!(value.len(), 3 | 4 | 6 | 8)
                && value.chars().all(|ch| ch.is_ascii_hexdigit())
            {
                format!("#{value}")
            } else {
                value.to_string()
            }
        }
        "next" => value.to_string(),
        "marker" => {
            let quoted = value.len() >= 2
                && ((value.starts_with('"') && value.ends_with('"'))
                    || (value.starts_with('\'') && value.ends_with('\'')));
            if quoted {
                value.to_string()
            } else {
                format!("\"{value}\"")
            }
        }
        _ => return None,
    };
    Some(normalized)
}

/// Auto-format the current declaration line when Enter is pressed inside a
/// rule body. Returns `None` when the line is already complete or not a
/// declaration.
pub fn enter(source: &str, cursor: usize) -> Option<Replacement> {
    let cursor = clamp_boundary(source, cursor);
    if brace_depth_before(source, cursor) == 0 {
        return None;
    }
    let start = line_start(source, cursor);
    let line = &source[start..cursor];
    let trimmed = line.trim_end();
    let content = trimmed.trim_start();
    if content.is_empty() || content.ends_with(';') || content.contains(['{', '}']) {
        return None;
    }
    let (key, value) = if let Some(colon) = content.find(':') {
        (content[..colon].trim(), content[colon + 1..].trim())
    } else {
        let split = content.find(char::is_whitespace).unwrap_or(content.len());
        (content[..split].trim(), content[split..].trim())
    };
    if key.is_empty() || value.is_empty() {
        return None;
    }
    if key != "next" && key != "marker" && !STYLE_PROPERTIES.contains(&key) {
        return None;
    }
    let normalized = normalize_enter_value(key, value)?;
    let indent_len = line.len() - line.trim_start().len();
    let indent = &line[..indent_len];
    let text = format!("{indent}{key}: {normalized};");
    Some(Replacement {
        from: start,
        to: cursor,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(source: &str, replacement: &Replacement) -> String {
        let mut out = String::new();
        out.push_str(&source[..replacement.from]);
        out.push_str(&replacement.text);
        out.push_str(&source[replacement.to..]);
        out
    }

    #[test]
    fn abbreviations_complete_to_declarations() {
        let cases = [
            ("fs13", "font-size: 13pt;"),
            ("pb8", "padding-bottom: 8pt;"),
            ("pt14", "padding-top: 14pt;"),
            ("pl12", "padding-left: 12pt;"),
            ("c#333", "color: #333;"),
            ("fw600", "font-weight: 600;"),
            ("lh1.5", "line-height: 1.5;"),
        ];
        for (input, expected) in cases {
            let source = format!("Body {{\n  {input}");
            let result = complete(&source, source.len());
            let replacement = result.replacement.unwrap_or_else(|| panic!("{input}"));
            assert_eq!(replacement.text, expected, "{input}");
            assert_eq!(replacement.from, "Body {\n  ".len());
            assert_eq!(replacement.to, source.len());
            assert_eq!(result.suggestion.as_deref(), Some(expected));
            assert_eq!(result.kind, "declaration");
            let applied = apply(&source, &replacement);
            assert!(applied.ends_with(expected), "{applied}");
        }
    }

    #[test]
    fn word_triggers_complete_to_declarations() {
        for (input, expected) in [
            ("center", "text-align: center;"),
            ("italic", "font-style: italic;"),
            ("bold", "font-weight: 600;"),
            ("cen", "text-align: center;"),
        ] {
            let source = format!("Body {{\n  {input}");
            let result = complete(&source, source.len());
            let replacement = result.replacement.unwrap_or_else(|| panic!("{input}"));
            assert_eq!(replacement.text, expected, "{input}");
        }
        let source = "Body {\n  c";
        assert!(complete(source, source.len()).replacement.is_none());
    }

    #[test]
    fn block_scaffolding_creates_blank_or_copied_rules() {
        let source = "Body {}\nCaption {\n  font-size: 10pt;\n  next: Body;\n}\nFinding";
        let result = complete(source, source.len());
        let replacement = result.replacement.unwrap();
        assert_eq!(result.kind, "block");
        assert_eq!(replacement.text, "Finding {\n  \n}");
        assert_eq!(replacement.from, source.len() - "Finding".len());

        let source = "Body {}\nCaption {\n  font-size: 10pt;\n  next: Body;\n}\nFigureCaption";
        let result = complete(source, source.len());
        assert_eq!(
            result.replacement.unwrap().text,
            "FigureCaption {\n  font-size: 10pt;\n  next: Body;\n}"
        );

        let source = "Body {}\nHeading {\n  font-size: 16pt;\n  next: Body;\n}\nHeading2";
        let result = complete(source, source.len());
        assert_eq!(
            result.replacement.unwrap().text,
            "Heading2 {\n  font-size: 16pt;\n  next: Body;\n}"
        );

        let source = "Body {}\nPage Plate";
        let result = complete(source, source.len());
        assert_eq!(result.kind, "page");
        assert_eq!(result.replacement.unwrap().text, "Page Plate {\n  \n}");
    }

    #[test]
    fn existing_rule_does_not_scaffold_a_duplicate() {
        let source = "Body {}\nFinding {}";
        let cursor = source.find("Finding").unwrap() + "Finding".len();
        assert!(complete(source, cursor).replacement.is_none());
    }

    #[test]
    fn enter_formats_declarations_inside_rules() {
        let cases = [
            ("font-size 13", "font-size: 13pt;"),
            ("font-size: 13", "font-size: 13pt;"),
            ("font-size: 13pt", "font-size: 13pt;"),
            ("letter-spacing 0.05", "letter-spacing: 0.05em;"),
            ("line-height 1.5", "line-height: 1.5;"),
            ("color 333", "color: #333;"),
            ("color #333", "color: #333;"),
            ("padding-top 14", "padding-top: 14pt;"),
            ("font-weight bold", "font-weight: 600;"),
            ("text-align Center", "text-align: center;"),
            ("next body", "next: body;"),
            ("marker 1.", "marker: \"1.\";"),
            ("marker \"1.\"", "marker: \"1.\";"),
        ];
        for (input, expected) in cases {
            let source = format!("Body {{\n  {input}");
            let replacement = enter(&source, source.len()).unwrap_or_else(|| panic!("{input}"));
            assert_eq!(replacement.text, format!("  {expected}"), "{input}");
            assert_eq!(replacement.from, "Body {\n".len());
            assert_eq!(replacement.to, source.len());
        }
    }

    #[test]
    fn enter_ignores_complete_lines_headers_and_outside_rules() {
        assert!(enter(
            "Body {\n  font-size: 12pt;",
            "Body {\n  font-size: 12pt;".len()
        )
        .is_none());
        assert!(enter("Body {", "Body {".len()).is_none());
        assert!(enter("font-size 12", "font-size 12".len()).is_none());
        assert!(enter("Body {\n  unknown 12", "Body {\n  unknown 12".len()).is_none());
        assert!(enter("Body {\n  ", "Body {\n  ".len()).is_none());
    }
}
