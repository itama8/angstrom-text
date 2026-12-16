//! Forgiving draft diagnostics for live template editing.
//!
//! `check` never blocks input: it parses as much as it can and returns
//! span-located diagnostics. Trailing unfinished names and unclosed blocks
//! while typing are tolerated, and unknown property keys get a typo
//! suggestion (e.g. `colro` -> `Try color.`).

use serde::{Deserialize, Serialize};

use crate::error::{EngineError, Span};
use crate::template::{Template, TEMPLATE_PROPERTIES};

/// A single draft diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub message: String,
    /// Byte span in the template source.
    pub span: Span,
    /// Suggested replacement key, when a typo was recognised.
    pub suggestion: Option<String>,
}

const PAGE_PROPERTIES: [&str; 2] = ["size", "orientation"];

fn known_property(key: &str) -> bool {
    TEMPLATE_PROPERTIES.contains(&key) || PAGE_PROPERTIES.contains(&key)
}

fn all_properties() -> impl Iterator<Item = &'static str> {
    TEMPLATE_PROPERTIES
        .iter()
        .copied()
        .chain(PAGE_PROPERTIES.iter().copied())
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current[j + 1] = (previous[j] + cost)
                .min(previous[j + 1] + 1)
                .min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

fn is_anagram(a: &str, b: &str) -> bool {
    let mut left: Vec<char> = a.chars().collect();
    let mut right: Vec<char> = b.chars().collect();
    left.sort_unstable();
    right.sort_unstable();
    left == right
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut haystack = haystack.chars();
    needle
        .chars()
        .all(|needle_char| haystack.any(|hay_char| hay_char == needle_char))
}

/// Suggest the closest known property for an unknown key.
pub fn suggest_property(key: &str) -> Option<&'static str> {
    let input = key.trim().to_ascii_lowercase();
    if input.is_empty() || known_property(&input) {
        return None;
    }
    let mut best: Option<(&'static str, usize)> = None;
    for candidate in all_properties() {
        if input.chars().count() >= 3 && is_anagram(&input, candidate) {
            return Some(candidate);
        }
        let distance = edit_distance(&input, candidate);
        if distance <= 2 && best.is_none_or(|(_, best_distance)| distance < best_distance) {
            best = Some((candidate, distance));
        }
    }
    if best.is_some() {
        return best.map(|(candidate, _)| candidate);
    }
    if input.chars().count() >= 3 {
        for candidate in all_properties() {
            if is_subsequence(&input, candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Check unfinished template text while typing.
///
/// Returns an empty list for valid templates and for harmless unfinished
/// trailing names or unclosed blocks.
pub fn check(source: &str) -> Vec<Diagnostic> {
    if source.trim().is_empty() {
        return Vec::new();
    }
    match Template::parse(source) {
        Ok(_) => Vec::new(),
        Err(EngineError::Template { message, span }) => {
            if message.starts_with("expected '}' to close") {
                // Tolerate the open rule being typed, but still report what is
                // wrong inside it.
                let closed = format!("{source}\n}}");
                return check(&closed)
                    .into_iter()
                    .filter(|diagnostic| diagnostic.span.end <= source.len())
                    .collect();
            }
            if message.starts_with("expected a named block near") {
                let tail = source.get(span.start..).unwrap_or("").trim();
                if tail.is_empty()
                    || tail
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | ' '))
                {
                    return Vec::new();
                }
            }
            let entry = source.get(span.start..span.end).unwrap_or("");
            if message.contains("check “") {
                if let Some(key) = entry.trim().strip_suffix(':').map(str::trim) {
                    if known_property(key) {
                        let start = span.start + entry.find(key).unwrap_or(0);
                        return vec![Diagnostic {
                            message: format!("“{key}” needs a value — press Tab for suggestions."),
                            span: Span::new(start, start + key.len()),
                            suggestion: None,
                        }];
                    }
                }
                if let Some(colon) = entry.find(':') {
                    let key = entry[..colon].trim();
                    if !key.is_empty() && !known_property(key) {
                        if let Some(suggestion) = suggest_property(key) {
                            let offset = entry[..colon].find(key).unwrap_or(0);
                            let key_span =
                                Span::new(span.start + offset, span.start + offset + key.len());
                            return vec![Diagnostic {
                                message: format!("Unknown property “{key}”. Try {suggestion}."),
                                span: key_span,
                                suggestion: Some(suggestion.to_string()),
                            }];
                        }
                    }
                }
            }
            vec![Diagnostic {
                message,
                span,
                suggestion: None,
            }]
        }
        Err(other) => vec![Diagnostic {
            message: other.to_string(),
            span: Span::default(),
            suggestion: None,
        }],
    }
}

/// Check a draft and also report property suggestions for every declaration
/// key in the source, even after the first parse error.
pub fn check_all(source: &str) -> Vec<Diagnostic> {
    let mut diagnostics = check(source);
    let mut segment_start = 0usize;
    for segment in source.split(';') {
        let inner_offset = segment.rfind('{').map_or(0, |index| index + 1);
        let inner = &segment[inner_offset..];
        let inner = inner.split_once('}').map_or(inner, |(before, _)| before);
        let trimmed = inner.trim();
        if !trimmed.is_empty() {
            if let Some(colon) = trimmed.find(':') {
                let key = trimmed[..colon].trim();
                if !key.is_empty() && !known_property(key) {
                    if let Some(suggestion) = suggest_property(key) {
                        let lead = inner.len() - inner.trim_start().len();
                        let key_in_trimmed = trimmed[..colon].find(key).unwrap_or(0);
                        let key_start = segment_start + inner_offset + lead + key_in_trimmed;
                        let span = Span::new(key_start, key_start + key.len());
                        let message = format!("Unknown property “{key}”. Try {suggestion}.");
                        if !diagnostics.iter().any(|diagnostic| {
                            diagnostic.message == message && diagnostic.span == span
                        }) {
                            diagnostics.push(Diagnostic {
                                message,
                                span,
                                suggestion: Some(suggestion.to_string()),
                            });
                        }
                    }
                }
            }
        }
        segment_start += segment.len() + 1;
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_template_has_no_diagnostics() {
        assert!(check("Body { font-size: 12pt; }").is_empty());
        assert!(check("").is_empty());
    }

    #[test]
    fn unknown_property_gets_typo_suggestion_and_key_span() {
        let source = "Body { colro: red; }";
        let diagnostics = check(source);
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.message, "Unknown property “colro”. Try color.");
        assert_eq!(diagnostic.suggestion.as_deref(), Some("color"));
        assert_eq!(&source[diagnostic.span.start..diagnostic.span.end], "colro");
    }

    #[test]
    fn other_typos_are_suggested() {
        for (typo, expected) in [
            ("font-szie", "font-size"),
            ("line-hieght", "line-height"),
            ("paddng-top", "padding-top"),
            ("txet-align", "text-align"),
            ("markr", "marker"),
            ("nxt", "next"),
        ] {
            assert_eq!(suggest_property(typo), Some(expected), "{typo}");
        }
        assert_eq!(suggest_property("color"), None);
        assert_eq!(suggest_property("zzzzzz"), None);
    }

    #[test]
    fn unfinished_trailing_blocks_and_names_are_tolerated() {
        assert!(check("Body { font-size: 12pt; }\nFinding {").is_empty());
        assert!(check("Body { font-size: 12pt; }\nFinding").is_empty());
        assert!(check("Body {} Page Plate").is_empty());
    }

    #[test]
    fn real_errors_are_reported_with_spans() {
        let source = "Body { font-weight: 500; }";
        let diagnostics = check(source);
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert!(diagnostic.message.contains("font-weight"), "{diagnostic:?}");
        assert!(diagnostic.span.end > diagnostic.span.start);
    }

    #[test]
    fn missing_values_point_to_tab_completion() {
        let source = "Body {}\nShout { font-family: }";
        let diagnostics = check(source);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].message,
            "“font-family” needs a value — press Tab for suggestions."
        );
        let span = diagnostics[0].span;
        assert_eq!(&source[span.start..span.end], "font-family");
        assert_eq!(
            check("Body {}\nShout { font-family:")[0].message,
            "“font-family” needs a value — press Tab for suggestions."
        );
    }

    #[test]
    fn check_all_finds_suggestions_after_first_error() {
        let source = "Body { font-weight: 500; colro: red; }";
        let diagnostics = check_all(source);
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("Try color")));
    }
}
