//! Live typesetting assist for template rules.
//!
//! [`complete`] powers the ghost suggestion and Tab; [`enter`] auto-formats the
//! current declaration when Enter is pressed. Both are pure functions of
//! `(source, cursor)` where `cursor` is a byte offset, and both return byte
//! range replacements, so the editor stays deterministic and testable.
//!
//! Completion, by cursor context:
//!
//! | Context | Typed | Suggestion (`kind`) |
//! | --- | --- | --- |
//! | outside rules | `Finding` | blank rule scaffold (`block`) |
//! | outside rules | `Heading2`, `FigureCaption` | rule copying `Heading`, `Caption` (`block`) |
//! | outside rules | `Page Plate`, `Pag` | page rule scaffold (`page`) |
//! | inside a rule | `fs13`, `pb8`, `ls0.1`, `fw600`, `lh1.5`, `c#333`, `cnavy` | full declaration (`declaration`) |
//! | inside a rule | `center`, `italic`, `bold`, `upper`, `underline` | full declaration (`declaration`) |
//! | inside a rule | `font-f`, `col`, `pad`, `ff`, `ta` | property name + `: ` (`property`) |
//! | after `key:` | `font-family:`, `next: H`, `text-align: c`, `color: #1`, `font-size: 13` | value + `;` (`value`) |
//! | after `key:` | `colro: red` | corrected property name (`fix`) |
//! | `Page` rule | `size: a`, `orientation: l`, `landscape`, `a4` | page values (`value`, `declaration`) |

use serde::{Deserialize, Serialize};

use crate::draft::suggest_property;
use crate::markers::parse_marker;
use crate::template::{STYLE_PROPERTIES, TEMPLATE_PROPERTIES};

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
    /// Other candidate texts for the same `from..to` range.
    pub alternatives: Vec<String>,
    /// `declaration`, `property`, `value`, `fix`, `block`, `page`, or `none`.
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

    /// First candidate becomes the replacement; the rest are alternatives.
    fn from_candidates(from: usize, to: usize, mut texts: Vec<String>, kind: &str) -> Self {
        dedupe(&mut texts);
        if texts.is_empty() {
            return Self::none();
        }
        let text = texts.remove(0);
        texts.truncate(7);
        Self::replacement(Replacement { from, to, text }, kind, texts)
    }
}

fn dedupe(items: &mut Vec<String>) {
    let mut seen: Vec<String> = Vec::new();
    items.retain(|item| {
        if seen.contains(item) {
            false
        } else {
            seen.push(item.clone());
            true
        }
    });
}

const PAGE_KEYS: [&str; 2] = ["size", "orientation"];
const PAGE_SIZES: [&str; 5] = ["A4", "A3", "A5", "Letter", "Legal"];
const ORIENTATIONS: [&str; 2] = ["portrait", "landscape"];

/// Short aliases that complete to a property name.
const ALIASES: [(&str, &str); 18] = [
    ("ff", "font-family"),
    ("fs", "font-size"),
    ("fw", "font-weight"),
    ("fst", "font-style"),
    ("lh", "line-height"),
    ("ls", "letter-spacing"),
    ("ws", "word-spacing"),
    ("c", "color"),
    ("ta", "text-align"),
    ("ti", "text-indent"),
    ("tt", "text-transform"),
    ("td", "text-decoration"),
    ("pt", "padding-top"),
    ("pb", "padding-bottom"),
    ("pl", "padding-left"),
    ("pr", "padding-right"),
    ("mk", "marker"),
    ("nx", "next"),
];

/// Numeric abbreviations: prefix, property, default unit.
const NUMERIC_ABBREVIATIONS: [(&str, &str, &str); 9] = [
    ("fs", "font-size", "pt"),
    ("pb", "padding-bottom", "pt"),
    ("pt", "padding-top", "pt"),
    ("pl", "padding-left", "pt"),
    ("pr", "padding-right", "pt"),
    ("lh", "line-height", ""),
    ("ls", "letter-spacing", "em"),
    ("ws", "word-spacing", "pt"),
    ("ti", "text-indent", "pt"),
];

/// Word triggers (matched from three typed letters).
const WORD_TRIGGERS: [(&str, &str); 12] = [
    ("center", "text-align: center;"),
    ("left", "text-align: left;"),
    ("right", "text-align: right;"),
    ("justify", "text-align: justify;"),
    ("italic", "font-style: italic;"),
    ("bold", "font-weight: 600;"),
    ("normal", "font-style: normal;"),
    ("underline", "text-decoration: underline;"),
    ("uppercase", "text-transform: uppercase;"),
    ("lowercase", "text-transform: lowercase;"),
    ("capitalize", "text-transform: capitalize;"),
    ("strike", "text-decoration: line-through;"),
];

const NAMED_COLORS: [&str; 24] = [
    "black",
    "white",
    "gray",
    "dimgray",
    "slategray",
    "darkslategray",
    "silver",
    "red",
    "darkred",
    "maroon",
    "crimson",
    "orange",
    "goldenrod",
    "olive",
    "green",
    "darkgreen",
    "teal",
    "steelblue",
    "blue",
    "navy",
    "midnightblue",
    "indigo",
    "purple",
    "brown",
];

const FONT_FAMILIES: [&str; 5] = [
    "\"Source Serif 4\", serif",
    "\"Source Sans 3\", sans-serif",
    "Georgia, serif",
    "system-ui, sans-serif",
    "ui-monospace, monospace",
];

const MARKERS: [&str; 8] = [
    "1.",
    "1.1.",
    "1.1.1.",
    "•",
    "–",
    "Table 1:",
    "Figure 1:",
    "Step 1.",
];

fn clamp_boundary(source: &str, cursor: usize) -> usize {
    let mut cursor = cursor.min(source.len());
    while cursor > 0 && !source.is_char_boundary(cursor) {
        cursor -= 1;
    }
    cursor
}

/// Byte offsets of the `{` of every rule still open at `cursor`.
fn open_braces(source: &str, cursor: usize) -> Vec<usize> {
    let mut stack = Vec::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (index, ch) in source[..cursor].char_indices() {
        if let Some(active) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == active || ch == '\n' {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '{' => stack.push(index),
            '}' => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack
}

fn line_start(source: &str, cursor: usize) -> usize {
    source[..cursor].rfind('\n').map_or(0, |index| index + 1)
}

fn line_end(source: &str, cursor: usize) -> usize {
    source[cursor..]
        .find('\n')
        .map_or(source.len(), |index| cursor + index)
}

fn is_rule_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn starts_ci(candidate: &str, prefix: &str) -> bool {
    candidate
        .to_ascii_lowercase()
        .starts_with(&prefix.to_ascii_lowercase())
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut haystack = haystack.chars();
    needle
        .chars()
        .all(|needle_char| haystack.any(|hay_char| hay_char == needle_char))
}

/// The rule the cursor is inside of, if any.
struct RuleContext<'a> {
    /// Byte offset of the rule's `{`.
    open: usize,
    /// Rule header, e.g. `Heading` or `Page Landscape`.
    header: &'a str,
}

impl RuleContext<'_> {
    fn is_page(&self) -> bool {
        self.header == "Page" || self.header.starts_with("Page ")
    }

    fn knows(&self, key: &str) -> bool {
        if self.is_page() {
            PAGE_KEYS.contains(&key)
        } else {
            TEMPLATE_PROPERTIES.contains(&key)
        }
    }
}

fn rule_context(source: &str, cursor: usize) -> Option<RuleContext<'_>> {
    let open = *open_braces(source, cursor).last()?;
    let before = &source[..open];
    let start = before.rfind(['}', '{', ';']).map_or(0, |index| index + 1);
    Some(RuleContext {
        open,
        header: before[start..].trim(),
    })
}

/// Start of the declaration being typed: after the rule's `{`, the last `;`,
/// or the line start, whichever is latest.
fn segment_start(source: &str, cursor: usize, open: usize) -> usize {
    let after_open = open + 1;
    let semicolon = source[after_open..cursor]
        .rfind(';')
        .map_or(after_open, |index| after_open + index + 1);
    semicolon.max(line_start(source, cursor)).max(after_open)
}

/// Existing style names found in the (possibly unfinished) source.
fn existing_style_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = source;
    while let Some(brace) = rest.find('{') {
        let before = &rest[..brace];
        let start = before
            .rfind(['}', '{', ';', '\n'])
            .map_or(0, |index| index + 1);
        let header = before[start..].trim();
        if !(header == "Page" || header.starts_with("Page "))
            && is_rule_name(header)
            && !names.iter().any(|name| name == header)
        {
            names.push(header.to_string());
        }
        rest = &rest[brace + 1..];
    }
    names
}

/// Body declarations of an existing style rule, trimmed for re-indenting.
fn style_body_lines(source: &str, name: &str) -> Option<Vec<String>> {
    let mut search = 0usize;
    while let Some(found) = source[search..].find(name) {
        let start = search + found;
        search = start + name.len();
        let boundary_before = source[..start]
            .chars()
            .next_back()
            .is_none_or(|ch| ch.is_whitespace() || ch == '}' || ch == ';');
        let after = source[search..].trim_start();
        if !boundary_before || !after.starts_with('{') {
            continue;
        }
        let body_start = source.len() - after.len() + 1;
        let body_end = source[body_start..]
            .find('}')
            .map_or(source.len(), |index| body_start + index);
        let body = source[body_start..body_end]
            .split([';', '\n'])
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| format!("{entry};"))
            .collect();
        return Some(body);
    }
    None
}

/// Values already used for `key` anywhere in the source except `skip`.
fn template_values(source: &str, key: &str, skip: std::ops::Range<usize>) -> Vec<String> {
    let mut values = Vec::new();
    let mut start = 0usize;
    for piece in source.split([';', '{', '}', '\n']) {
        let piece_start = start;
        start += piece.len() + 1;
        if piece_start < skip.end && skip.start < piece_start + piece.len().max(1) {
            continue;
        }
        let Some((piece_key, value)) = piece.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if piece_key.trim() == key && !value.is_empty() && !values.iter().any(|v| v == value) {
            values.push(value.to_string());
        }
    }
    values
}

/// Property keys declared in the rule that starts at `open`.
fn declared_keys(source: &str, open: usize) -> Vec<String> {
    let body_end = source[open + 1..]
        .find('}')
        .map_or(source.len(), |index| open + 1 + index);
    source[open + 1..body_end]
        .split([';', '\n'])
        .filter_map(|entry| entry.split_once(':'))
        .map(|(key, _)| key.trim().to_ascii_lowercase())
        .collect()
}

fn numeric_abbreviation(token: &str) -> Option<String> {
    for (prefix, property, unit) in NUMERIC_ABBREVIATIONS {
        let Some(rest) = token.strip_prefix(prefix) else {
            continue;
        };
        let split = rest
            .char_indices()
            .find(|&(index, ch)| !(ch.is_ascii_digit() || ch == '.' || (index == 0 && ch == '-')))
            .map_or(rest.len(), |(index, _)| index);
        let (number, suffix) = rest.split_at(split);
        if !number.chars().any(|ch| ch.is_ascii_digit()) || number.parse::<f64>().is_err() {
            continue;
        }
        if !suffix.is_empty() && !suffix.chars().all(|ch| ch.is_ascii_alphabetic()) {
            continue;
        }
        let value = if unit.is_empty() || !suffix.is_empty() {
            rest.to_string()
        } else {
            format!("{number}{unit}")
        };
        return Some(format!("{property}: {value};"));
    }
    if let Some(rest) = token.strip_prefix("fw") {
        if !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit()) {
            return Some(format!("font-weight: {rest};"));
        }
    }
    None
}

fn color_abbreviation(token: &str) -> Option<String> {
    let rest = token.strip_prefix('c')?;
    if let Some(hex) = rest.strip_prefix('#') {
        if !hex.is_empty() && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Some(format!("color: #{hex};"));
        }
        return None;
    }
    let lower = rest.to_ascii_lowercase();
    NAMED_COLORS
        .contains(&lower.as_str())
        .then(|| format!("color: {lower};"))
}

/// Abbreviations and word triggers inside a style rule. With `exact`, word
/// triggers must be typed in full (used by Enter).
fn declaration_candidates(token: &str, exact: bool) -> Vec<String> {
    if let Some(declaration) = numeric_abbreviation(token) {
        return vec![declaration];
    }
    if let Some(declaration) = color_abbreviation(token) {
        return vec![declaration];
    }
    let lower = token.to_ascii_lowercase();
    if lower.len() < 3 {
        return Vec::new();
    }
    let mut matches: Vec<(&str, &str)> = WORD_TRIGGERS
        .iter()
        .copied()
        .filter(|(word, _)| {
            if exact {
                *word == lower
            } else {
                word.starts_with(&lower)
            }
        })
        .collect();
    matches.sort_by_key(|(word, _)| word.len());
    matches
        .into_iter()
        .map(|(_, declaration)| declaration.to_string())
        .collect()
}

/// Page-rule shortcuts: `a4`, `letter`, `land`, `port`.
fn page_declaration_candidates(token: &str, exact: bool) -> Vec<String> {
    let mut out = Vec::new();
    for size in PAGE_SIZES {
        if size.eq_ignore_ascii_case(token) {
            out.push(format!("size: {size};"));
        }
    }
    if token.len() >= 3 {
        for orientation in ORIENTATIONS {
            let hit = if exact {
                orientation.eq_ignore_ascii_case(token)
            } else {
                starts_ci(orientation, token)
            };
            if hit {
                out.push(format!("orientation: {orientation};"));
            }
        }
    }
    out
}

fn property_candidates(token: &str, context: &RuleContext, declared: &[String]) -> Vec<String> {
    let lower = token.to_ascii_lowercase();
    let keys: &[&str] = if context.is_page() {
        &PAGE_KEYS
    } else {
        &TEMPLATE_PROPERTIES
    };
    let mut matches: Vec<&str> = Vec::new();
    if !context.is_page() {
        for (alias, property) in ALIASES {
            if alias == lower {
                matches.push(property);
            }
        }
    }
    for key in keys {
        if key.starts_with(&lower) && !matches.contains(key) {
            matches.push(key);
        }
    }
    if lower.len() >= 3 {
        for key in keys {
            if is_subsequence(&lower, key) && !matches.contains(key) {
                matches.push(key);
            }
        }
    }
    // Prefer properties this rule does not declare yet.
    let (fresh, used): (Vec<&str>, Vec<&str>) = matches
        .into_iter()
        .partition(|key| !declared.iter().any(|declared| declared == key));
    fresh
        .into_iter()
        .chain(used)
        .map(|key| format!("{key}: "))
        .collect()
}

fn split_number(value: &str) -> (&str, &str) {
    let split = value
        .char_indices()
        .find(|&(index, ch)| {
            !(ch.is_ascii_digit() || ch == '.' || (index == 0 && matches!(ch, '-' | '+')))
        })
        .map_or(value.len(), |(index, _)| index);
    value.split_at(split)
}

fn length_candidates(prefix: &str, unit: &str, presets: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let (number, rest) = split_number(prefix);
    if number.chars().any(|ch| ch.is_ascii_digit()) && number.parse::<f64>().is_ok() {
        if unit.is_empty() {
            if rest.is_empty() {
                out.push(number.to_string());
            }
        } else if starts_ci(unit, rest) {
            out.push(format!("{number}{unit}"));
        }
    }
    for preset in presets {
        if starts_ci(preset, prefix) {
            out.push((*preset).to_string());
        }
    }
    out
}

fn keyword_candidates(prefix: &str, words: &[&str]) -> Vec<String> {
    words
        .iter()
        .filter(|word| starts_ci(word, prefix))
        .map(|word| (*word).to_string())
        .collect()
}

fn strip_quotes(value: &str) -> &str {
    value.trim_start_matches(['"', '\''])
}

fn value_candidates(
    source: &str,
    context: &RuleContext,
    key: &str,
    prefix: &str,
    skip: std::ops::Range<usize>,
) -> Vec<String> {
    if context.is_page() {
        return match key {
            "size" => keyword_candidates(prefix, &PAGE_SIZES),
            "orientation" => keyword_candidates(prefix, &ORIENTATIONS),
            _ => Vec::new(),
        };
    }
    match key {
        "font-family" => {
            let mut all = template_values(source, key, skip);
            all.extend(FONT_FAMILIES.iter().map(|family| (*family).to_string()));
            all.into_iter()
                .filter(|family| starts_ci(strip_quotes(family), strip_quotes(prefix)))
                .collect()
        }
        "font-size" => length_candidates(
            prefix,
            "pt",
            &[
                "11pt", "12pt", "10pt", "9pt", "14pt", "16pt", "20pt", "28pt",
            ],
        ),
        "line-height" => length_candidates(prefix, "", &["1.4", "1.2", "1.3", "1.5", "1.6"]),
        "letter-spacing" => {
            length_candidates(prefix, "em", &["0.02em", "0.05em", "0.1em", "-0.01em"])
        }
        "word-spacing" => length_candidates(prefix, "pt", &["0pt", "1pt", "2pt"]),
        "text-indent" => length_candidates(prefix, "pt", &["0pt", "12pt", "-11pt"]),
        "padding-top" | "padding-bottom" | "padding-left" | "padding-right" => length_candidates(
            prefix,
            "pt",
            &["0pt", "4pt", "6pt", "8pt", "12pt", "18pt", "24pt"],
        ),
        "font-weight" => {
            let mut out = Vec::new();
            for (value, words) in [
                ("600", ["600", "bold", "semibold"]),
                ("400", ["400", "normal", "regular"]),
            ] {
                if words.iter().any(|word| starts_ci(word, prefix)) {
                    out.push(value.to_string());
                }
            }
            out
        }
        "font-style" => keyword_candidates(prefix, &["italic", "normal"]),
        "text-align" => keyword_candidates(prefix, &["left", "center", "right", "justify"]),
        "text-transform" => {
            keyword_candidates(prefix, &["uppercase", "capitalize", "lowercase", "none"])
        }
        "text-decoration" => keyword_candidates(prefix, &["underline", "line-through", "none"]),
        "color" => {
            let mut out = Vec::new();
            let bare = prefix.trim_start_matches('#');
            let hex = !bare.is_empty() && bare.chars().all(|ch| ch.is_ascii_hexdigit());
            if hex && matches!(bare.len(), 3 | 4 | 6 | 8) {
                out.push(format!("#{bare}"));
            }
            for used in template_values(source, key, skip) {
                if starts_ci(&used, prefix) || (hex && starts_ci(&used, &format!("#{bare}"))) {
                    out.push(used);
                }
            }
            if !prefix.starts_with('#') {
                out.extend(keyword_candidates(prefix, &NAMED_COLORS));
            }
            if prefix.is_empty() && out.is_empty() {
                out.push("#333333".to_string());
            }
            out
        }
        "next" => existing_style_names(source)
            .into_iter()
            .filter(|name| starts_ci(name, prefix))
            .collect(),
        "marker" => {
            let quote = if prefix.starts_with('\'') { '\'' } else { '"' };
            let inner = strip_quotes(prefix).trim_end_matches(['"', '\'']);
            let mut out: Vec<String> = MARKERS
                .iter()
                .filter(|marker| starts_ci(marker, inner))
                .map(|marker| format!("{quote}{marker}{quote}"))
                .collect();
            if out.is_empty() && !inner.is_empty() {
                let typed = format!("{quote}{inner}{quote}");
                if parse_marker(&typed).is_ok() {
                    out.push(typed);
                }
            }
            out
        }
        _ => Vec::new(),
    }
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
    if token.len() >= 2 && "Page".starts_with(token) {
        let text = "Page {\n  \n}".to_string();
        return Some(AssistResult::replacement(
            Replacement { from, to, text },
            "page",
            vec![format!("{token} {{\n  \n}}")],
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

    let blank = format!("{token} {{\n  \n}}");
    let body = base
        .as_deref()
        .and_then(|name| style_body_lines(source, name))
        .unwrap_or_default();
    if body.is_empty() {
        return Some(AssistResult::replacement(
            Replacement {
                from,
                to,
                text: blank,
            },
            "block",
            Vec::new(),
        ));
    }
    let mut text = format!("{token} {{\n");
    for line in body {
        text.push_str("  ");
        text.push_str(&line);
        text.push('\n');
    }
    text.push('}');
    Some(AssistResult::replacement(
        Replacement { from, to, text },
        "block",
        vec![blank],
    ))
}

/// Complete a template declaration, value, or rule header at `cursor` (byte
/// offset). See the module docs for the full table.
pub fn complete(source: &str, cursor: usize) -> AssistResult {
    let cursor = clamp_boundary(source, cursor);
    let Some(context) = rule_context(source, cursor) else {
        let line_start = line_start(source, cursor);
        let prefix = &source[line_start..cursor];
        let trimmed = prefix.trim_start();
        let from = line_start + (prefix.len() - trimmed.len());
        let token = trimmed.trim_end();
        if token.is_empty() || token.len() != trimmed.len() {
            return AssistResult::none();
        }
        return block_completion(source, token, from, cursor).unwrap_or_else(AssistResult::none);
    };

    let start = segment_start(source, cursor, context.open);
    let segment = &source[start..cursor];
    let content = segment.trim_start();
    let content_start = cursor - content.len();
    if content.is_empty() {
        return AssistResult::none();
    }

    if let Some(colon) = content.find(':') {
        let key = content[..colon].trim();
        let key_start = content_start + content[..colon].find(key).unwrap_or(0);
        let lower = key.to_ascii_lowercase();
        if !context.knows(&lower) {
            let Some(fix) = suggest_property(&lower).filter(|fix| context.knows(fix)) else {
                return AssistResult::none();
            };
            return AssistResult::replacement(
                Replacement {
                    from: key_start,
                    to: key_start + key.len(),
                    text: fix.to_string(),
                },
                "fix",
                Vec::new(),
            );
        }
        let value_from = content_start + colon + 1;
        let prefix = source[value_from..cursor].trim();
        // Swallow auto-closed quotes after the cursor so the value replaces them.
        let end = line_end(source, cursor);
        let tail = &source[cursor..end];
        let swallow = tail.len() - tail.trim_start_matches(['"', '\'']).len();
        let to = cursor + swallow;
        let after = source[to..end].trim_start();
        let has_semicolon = after.starts_with(';');
        let semicolon = if has_semicolon { "" } else { ";" };
        let candidates: Vec<String> =
            value_candidates(source, &context, &lower, prefix, start..end)
                .into_iter()
                .filter(|value| !(has_semicolon && value.eq_ignore_ascii_case(prefix)))
                .map(|value| format!(" {value}{semicolon}"))
                .collect();
        return AssistResult::from_candidates(value_from, to, candidates, "value");
    }

    if content.chars().any(char::is_whitespace) {
        return AssistResult::none();
    }
    let declared = declared_keys(source, context.open);
    let declarations = if context.is_page() {
        page_declaration_candidates(content, false)
    } else {
        declaration_candidates(content, false)
    };
    let properties = property_candidates(content, &context, &declared);
    if !declarations.is_empty() {
        let mut all = declarations;
        all.extend(properties);
        return AssistResult::from_candidates(content_start, cursor, all, "declaration");
    }
    AssistResult::from_candidates(content_start, cursor, properties, "property")
}

fn length_with_unit(value: &str, default_unit: &str) -> String {
    if value.parse::<f64>().is_ok() {
        format!("{value}{default_unit}")
    } else {
        value.to_string()
    }
}

fn quote_families(value: &str) -> String {
    value
        .split(',')
        .map(str::trim)
        .filter(|family| !family.is_empty())
        .map(|family| {
            if family.starts_with(['"', '\'']) || !family.contains(char::is_whitespace) {
                family.to_string()
            } else {
                format!("\"{family}\"")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn normalize_enter_value(source: &str, key: &str, value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    let normalized = match key {
        "font-family" => quote_families(value),
        "font-size" | "word-spacing" | "text-indent" | "padding-top" | "padding-bottom"
        | "padding-left" | "padding-right" => length_with_unit(value, "pt"),
        "letter-spacing" => length_with_unit(value, "em"),
        "line-height" => value.to_string(),
        "font-weight" => match value.to_ascii_lowercase().as_str() {
            "bold" | "semibold" => "600".to_string(),
            "normal" | "regular" => "400".to_string(),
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
            } else if value.chars().all(|ch| ch.is_ascii_alphabetic()) {
                value.to_ascii_lowercase()
            } else {
                value.to_string()
            }
        }
        "next" => existing_style_names(source)
            .into_iter()
            .find(|name| name.eq_ignore_ascii_case(value))
            .unwrap_or_else(|| value.to_string()),
        "marker" => {
            let quoted = value.len() >= 2
                && ((value.starts_with('"') && value.ends_with('"'))
                    || (value.starts_with('\'') && value.ends_with('\'')));
            if quoted {
                value.to_string()
            } else {
                format!("\"{}\"", value.trim_matches(['"', '\'']))
            }
        }
        "size" => PAGE_SIZES
            .iter()
            .find(|size| size.eq_ignore_ascii_case(value))
            .map_or_else(|| value.to_string(), |size| (*size).to_string()),
        "orientation" => value.to_ascii_lowercase(),
        _ => return None,
    };
    Some(normalized)
}

/// Auto-format the declaration being typed when Enter is pressed inside a
/// rule: add the missing `:` and `;`, default units, quotes around markers
/// and multi-word font families, canonical keywords and style names, expand
/// abbreviations and word triggers, and fix recognisable property typos.
///
/// Returns `None` when the declaration is already complete, empty, or not a
/// declaration (the editor then just inserts an indented newline).
pub fn enter(source: &str, cursor: usize) -> Option<Replacement> {
    let cursor = clamp_boundary(source, cursor);
    let context = rule_context(source, cursor)?;
    let start = segment_start(source, cursor, context.open);
    let segment = &source[start..cursor];
    let content = segment.trim();
    if content.is_empty() || content.ends_with(';') || content.contains(['{', '}']) {
        return None;
    }
    let lead = &segment[..segment.len() - segment.trim_start().len()];
    let replace = |text: String| Replacement {
        from: start,
        to: cursor,
        text: format!("{lead}{text}"),
    };

    if !content.contains(':') && !content.contains(char::is_whitespace) {
        let expanded = if context.is_page() {
            page_declaration_candidates(content, true)
        } else {
            declaration_candidates(content, true)
        };
        if let Some(declaration) = expanded.into_iter().next() {
            return Some(replace(declaration));
        }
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
    let mut key = key.to_ascii_lowercase();
    if !context.knows(&key) {
        key = suggest_property(&key)
            .filter(|fix| context.knows(fix))?
            .to_string();
    }
    if !context.is_page()
        && !STYLE_PROPERTIES.contains(&key.as_str())
        && key != "next"
        && key != "marker"
    {
        return None;
    }
    let normalized = normalize_enter_value(source, &key, value)?;
    Some(replace(format!("{key}: {normalized};")))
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

    fn complete_end(source: &str) -> AssistResult {
        complete(source, source.len())
    }

    fn text(result: &AssistResult) -> &str {
        &result.replacement.as_ref().expect("a replacement").text
    }

    const TEMPLATE: &str = "Body {\n  font-family: \"Source Serif 4\", serif;\n  color: #1f2a2e;\n}\nHeading {\n  font-size: 16pt;\n  next: Body;\n}\nCaption {\n  font-size: 10pt;\n  next: Body;\n}\n";

    #[test]
    fn abbreviations_complete_to_declarations() {
        let cases = [
            ("fs13", "font-size: 13pt;"),
            ("pb8", "padding-bottom: 8pt;"),
            ("pt14", "padding-top: 14pt;"),
            ("pl12", "padding-left: 12pt;"),
            ("ls0.1", "letter-spacing: 0.1em;"),
            ("ti-11", "text-indent: -11pt;"),
            ("c#333", "color: #333;"),
            ("cnavy", "color: navy;"),
            ("fw600", "font-weight: 600;"),
            ("lh1.5", "line-height: 1.5;"),
        ];
        for (input, expected) in cases {
            let source = format!("Body {{\n  {input}");
            let result = complete_end(&source);
            let replacement = result
                .replacement
                .clone()
                .unwrap_or_else(|| panic!("{input}"));
            assert_eq!(replacement.text, expected, "{input}");
            assert_eq!(replacement.from, "Body {\n  ".len());
            assert_eq!(replacement.to, source.len());
            assert_eq!(result.suggestion.as_deref(), Some(expected));
            assert_eq!(result.kind, "declaration");
            assert!(apply(&source, &replacement).ends_with(expected));
        }
    }

    #[test]
    fn word_triggers_complete_to_declarations() {
        for (input, expected) in [
            ("center", "text-align: center;"),
            ("italic", "font-style: italic;"),
            ("bold", "font-weight: 600;"),
            ("cen", "text-align: center;"),
            ("upper", "text-transform: uppercase;"),
            ("underline", "text-decoration: underline;"),
        ] {
            let source = format!("Body {{\n  {input}");
            assert_eq!(text(&complete_end(&source)), expected, "{input}");
        }
    }

    #[test]
    fn partial_property_names_complete_with_colon() {
        for (input, expected, alternative) in [
            ("font-f", "font-family: ", None),
            ("col", "color: ", None),
            ("pad", "padding-top: ", Some("padding-bottom: ")),
            ("fo", "font-family: ", Some("font-size: ")),
            ("c", "color: ", None),
            ("ff", "font-family: ", None),
            ("ta", "text-align: ", None),
            ("mar", "marker: ", None),
            ("nex", "next: ", None),
            ("lhe", "line-height: ", None),
        ] {
            let source = format!("Body {{\n  {input}");
            let result = complete_end(&source);
            assert_eq!(text(&result), expected, "{input}");
            assert_eq!(result.kind, "property", "{input}");
            if let Some(alternative) = alternative {
                assert!(
                    result.alternatives.iter().any(|alt| alt == alternative),
                    "{input}"
                );
            }
        }
    }

    #[test]
    fn declared_properties_are_suggested_last() {
        let source = "Body {\n  padding-top: 4pt;\n  pad";
        let result = complete_end(source);
        assert_eq!(text(&result), "padding-bottom: ");
        assert!(result.alternatives.iter().any(|alt| alt == "padding-top: "));
    }

    #[test]
    fn values_complete_after_a_colon() {
        let cases = [
            ("font-family:", " \"Source Serif 4\", serif;"),
            ("font-family: Geo", " Georgia, serif;"),
            (
                "font-family: \"Source Sa",
                " \"Source Sans 3\", sans-serif;",
            ),
            ("text-align: c", " center;"),
            ("text-align:", " left;"),
            ("font-weight: b", " 600;"),
            ("font-weight: 4", " 400;"),
            ("font-style: i", " italic;"),
            ("font-size: 13", " 13pt;"),
            ("font-size: 13p", " 13pt;"),
            ("line-height: 1.5", " 1.5;"),
            ("letter-spacing: 0.1", " 0.1em;"),
            ("color: #1f", " #1f2a2e;"),
            ("color: #abc", " #abc;"),
            ("color: na", " navy;"),
            ("next: H", " Heading;"),
            ("next: ", " Body;"),
            ("marker: \"1.1", " \"1.1.\";"),
            ("marker: Fig", " \"Figure 1:\";"),
            ("text-transform: u", " uppercase;"),
            ("text-decoration: l", " line-through;"),
        ];
        for (input, expected) in cases {
            let source = format!("{TEMPLATE}Shout {{\n  {input}");
            let result = complete_end(&source);
            assert_eq!(result.kind, "value", "{input}");
            assert_eq!(text(&result), expected, "{input}");
            let replacement = result.replacement.unwrap();
            assert_eq!(replacement.from, source.rfind(':').unwrap() + 1, "{input}");
        }
    }

    #[test]
    fn value_completion_on_the_rule_header_line_and_before_semicolons() {
        let source = "Body {}\nShout { font-family:";
        assert_eq!(text(&complete_end(source)), " \"Source Serif 4\", serif;");
        let source = "Body {\n  text-align: ce;\n}";
        let cursor = source.find(';').unwrap();
        assert_eq!(text(&complete(source, cursor)), " center");
        // An auto-closed quote after the cursor is swallowed.
        let source = "Body {\n  marker: \"1.\"\n}";
        let cursor = source.find("1.").unwrap() + 2;
        let result = complete(source, cursor);
        let applied = apply(source, result.replacement.as_ref().unwrap());
        assert_eq!(applied, "Body {\n  marker: \"1.\";\n}");
    }

    #[test]
    fn typo_keys_get_a_fix() {
        let source = "Body {\n  colro: red";
        let result = complete_end(source);
        assert_eq!(result.kind, "fix");
        assert_eq!(
            apply(source, result.replacement.as_ref().unwrap()),
            "Body {\n  color: red"
        );
    }

    #[test]
    fn page_rules_complete_page_keys_and_values() {
        let source = "Page {\n  ori";
        assert_eq!(text(&complete_end(source)), "orientation: ");
        let source = "Page {\n  size: a";
        let result = complete_end(source);
        assert_eq!(text(&result), " A4;");
        assert!(result.alternatives.contains(&" A3;".to_string()));
        let source = "Page Wide {\n  land";
        assert_eq!(text(&complete_end(source)), "orientation: landscape;");
        let source = "Page {\n  font";
        assert!(complete_end(source).replacement.is_none());
    }

    #[test]
    fn block_scaffolding_creates_blank_or_copied_rules() {
        let source = "Body {}\nCaption {\n  font-size: 10pt;\n  next: Body;\n}\nFinding";
        let result = complete_end(source);
        assert_eq!(result.kind, "block");
        assert_eq!(text(&result), "Finding {\n  \n}");
        assert_eq!(
            result.replacement.unwrap().from,
            source.len() - "Finding".len()
        );

        let source = "Body {}\nCaption {\n  font-size: 10pt;\n  next: Body;\n}\nFigureCaption";
        let result = complete_end(source);
        assert_eq!(
            text(&result),
            "FigureCaption {\n  font-size: 10pt;\n  next: Body;\n}"
        );
        assert_eq!(
            result.alternatives,
            vec!["FigureCaption {\n  \n}".to_string()]
        );

        let source = "Body {}\nHeading {\n  font-size: 16pt;\n  next: Body;\n}\nHeading2";
        assert_eq!(
            text(&complete_end(source)),
            "Heading2 {\n  font-size: 16pt;\n  next: Body;\n}"
        );

        let source =
            "Body { font-size: 12pt; }\nHeading { font-size: 16pt; next: Body; }\nHeading2";
        assert_eq!(
            text(&complete_end(source)),
            "Heading2 {\n  font-size: 16pt;\n  next: Body;\n}"
        );

        let source = "Body {}\nPage Plate";
        let result = complete_end(source);
        assert_eq!(result.kind, "page");
        assert_eq!(text(&result), "Page Plate {\n  \n}");

        let source = "Body {}\nPag";
        assert_eq!(text(&complete_end(source)), "Page {\n  \n}");
    }

    #[test]
    fn existing_rule_does_not_scaffold_a_duplicate() {
        let source = "Body {}\nFinding {}";
        let cursor = source.find("Finding").unwrap() + "Finding".len();
        assert!(complete(source, cursor).replacement.is_none());
        assert!(complete_end("Body {\n  ").replacement.is_none());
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
            ("color Navy", "color: navy;"),
            ("padding-top 14", "padding-top: 14pt;"),
            ("font-weight bold", "font-weight: 600;"),
            ("text-align Center", "text-align: center;"),
            ("next body", "next: Body;"),
            ("marker 1.", "marker: \"1.\";"),
            ("marker \"1.\"", "marker: \"1.\";"),
            (
                "font-family Source Sans 3, sans-serif",
                "font-family: \"Source Sans 3\", sans-serif;",
            ),
            ("fs13", "font-size: 13pt;"),
            ("center", "text-align: center;"),
            ("colro red", "color: red;"),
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
    fn enter_formats_after_the_rule_brace_and_in_page_rules() {
        let source = "Body {}\nShout { font-family: Georgia";
        let replacement = enter(source, source.len()).unwrap();
        assert_eq!(
            apply(source, &replacement),
            "Body {}\nShout { font-family: Georgia;"
        );
        let source = "Page {\n  size a4";
        assert_eq!(enter(source, source.len()).unwrap().text, "  size: A4;");
        let source = "Page {\n  landscape";
        assert_eq!(
            enter(source, source.len()).unwrap().text,
            "  orientation: landscape;"
        );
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
        assert!(enter(
            "Body {\n  unknownthing 12",
            "Body {\n  unknownthing 12".len()
        )
        .is_none());
        assert!(enter("Body {\n  ", "Body {\n  ".len()).is_none());
        assert!(enter("Body {\n  font-family:", "Body {\n  font-family:".len()).is_none());
    }
}
