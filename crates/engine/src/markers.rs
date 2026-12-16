//! Derived auto-numbering markers.
//!
//! A template writes the first marker for a style in quotes, such as `"1."`,
//! `"1.1."`, `"Table 1:"`, or `"•"`. Every standalone `1` is a counter level.
//! Markers are derived from block roles and never stored in paragraph text.

use crate::template::Template;

/// Parse and validate a quoted marker declaration value.
///
/// The value must be a single- or double-quoted string. Any ASCII digit other
/// than a standalone `1` is rejected because the template writes the *first*
/// marker only. Returns the trimmed marker text.
pub fn parse_marker(value: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    if bytes.len() < 2 {
        return Err("put the marker in quotes, such as “1.1.”.".to_string());
    }
    let quote = bytes[0];
    if (quote != b'"' && quote != b'\'') || bytes[bytes.len() - 1] != quote {
        return Err("put the marker in quotes, such as “1.1.”.".to_string());
    }
    let inner = &value[1..value.len() - 1];
    let chars: Vec<char> = inner.chars().collect();
    for (index, &ch) in chars.iter().enumerate() {
        if ch.is_ascii_digit() {
            let previous_digit = index > 0 && chars[index - 1].is_ascii_digit();
            let next_digit = index + 1 < chars.len() && chars[index + 1].is_ascii_digit();
            if !(ch == '1' && !previous_digit && !next_digit) {
                return Err("write the first marker, such as “1.1.” or “Table 1:”.".to_string());
            }
        }
    }
    let marker = inner.trim();
    if marker.is_empty() {
        return Err("put the marker in quotes, such as “1.1.”.".to_string());
    }
    Ok(marker.to_string())
}

/// The digit path of a marker: the substring from its first to its last ASCII
/// digit, inclusive. Markers without digits (e.g. `"•"`) have no path.
pub fn digit_path(marker: &str) -> Option<&str> {
    let start = marker.find(|c: char| c.is_ascii_digit())?;
    let end = marker.rfind(|c: char| c.is_ascii_digit())?;
    Some(&marker[start..end + 1])
}

/// Strip the trailing separator and final `1` from a digit path.
///
/// `"1.1"` -> `"1"`, `"1-1"` -> `"1"`, `"1.1.1"` -> `"1.1"`, `"1"` -> `None`.
pub fn outer_path(path: &str) -> Option<&str> {
    let bytes = path.as_bytes();
    let last_digit = bytes.iter().rposition(|b| b.is_ascii_digit())?;
    let mut index = last_digit;
    while index > 0 && !bytes[index - 1].is_ascii_digit() {
        index -= 1;
    }
    let outer = &path[..index];
    if outer.is_empty() {
        None
    } else {
        Some(outer)
    }
}

/// Text before a marker's first ASCII digit: `""` for `"1.1."`, `"Table "`
/// for `"Table 1.1:"`.
pub fn marker_prefix(marker: &str) -> &str {
    let start = marker
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(marker.len());
    &marker[..start]
}

/// Choose the style a nested marker counts within.
///
/// `markers` lists every style's marker in template order; `child` is the
/// index of the nested style. A candidate must carry the child's outer digit
/// path (`1` for `1.1.`). Among candidates, in order of preference:
///
/// 1. the same text before the digits (`Table 1.1:` under `Table 1:`);
/// 2. no text before the digits — a bare section number, which is what a
///    per-chapter label (`Table 1.1:`) counts within;
/// 3. any other labelled counter;
///
/// and within a tier, a parent whose text right after its digits starts with
/// the child's separator (`1.1.` under `1.` rather than `1)`). Template order
/// only settles candidates that are otherwise identical.
pub fn counter_parent(markers: &[Option<&str>], child: usize) -> Option<usize> {
    let marker = markers.get(child).copied().flatten()?;
    let path = digit_path(marker)?;
    let outer = outer_path(path)?;
    let separator = path[outer.len()..].trim_end_matches(|c: char| c.is_ascii_digit());
    let prefix = marker_prefix(marker);
    markers
        .iter()
        .enumerate()
        .filter(|&(index, other)| index != child && other.and_then(digit_path) == Some(outer))
        .map(|(index, other)| {
            let other = other.unwrap_or_default();
            let other_prefix = marker_prefix(other);
            let tier = if other_prefix == prefix {
                0
            } else if other_prefix.is_empty() {
                1
            } else {
                2
            };
            let after = &other[other_prefix.len() + outer.len()..];
            let joins = usize::from(separator.is_empty() || !after.starts_with(separator));
            ((tier, joins, index), index)
        })
        .min_by_key(|&(rank, _)| rank)
        .map(|(_, index)| index)
}

/// Compute the derived marker for each top-level role in document order.
///
/// Unknown roles and roles without a marker return `None`. Static markers
/// (no digits) are returned unchanged. Numbered markers increment their own
/// counter, reset all descendant counters, and substitute each `1` in order
/// with the ancestor-to-self counts.
pub fn number_blocks(roles: &[&str], template: &Template) -> Vec<Option<String>> {
    let style_count = template.styles.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); style_count];
    for (index, style) in template.styles.iter().enumerate() {
        if let Some(parent) = &style.within {
            if let Some(parent_index) = template.style_position(parent) {
                children[parent_index].push(index);
            }
        }
    }

    let mut counts = vec![0usize; style_count];
    let mut output = Vec::with_capacity(roles.len());

    for role in roles {
        let Some(index) = template.style_position(role) else {
            output.push(None);
            continue;
        };
        let Some(marker) = template.styles[index].marker.as_deref() else {
            output.push(None);
            continue;
        };
        if digit_path(marker).is_none() {
            output.push(Some(marker.to_string()));
            continue;
        }

        counts[index] += 1;
        restart(&children, &mut counts, index);

        let mut numbers = Vec::new();
        let mut current = Some(index);
        while let Some(style_index) = current {
            numbers.push(counts[style_index]);
            current = template.styles[style_index]
                .within
                .as_deref()
                .and_then(|name| template.style_position(name));
        }
        numbers.reverse();
        let mut numbers = numbers.into_iter();

        let mut rendered = String::with_capacity(marker.len());
        for ch in marker.chars() {
            if ch == '1' {
                rendered.push_str(&numbers.next().unwrap_or(0).to_string());
            } else {
                rendered.push(ch);
            }
        }
        output.push(Some(rendered));
    }

    output
}

fn restart(children: &[Vec<usize>], counts: &mut [usize], index: usize) {
    for &child in &children[index] {
        counts[child] = 0;
        restart(children, counts, child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template(source: &str) -> Template {
        Template::parse(source).unwrap()
    }

    fn number(roles: &[&str], template: &Template) -> Vec<Option<String>> {
        number_blocks(roles, template)
    }

    #[test]
    fn parse_marker_accepts_quoted_first_markers() {
        assert_eq!(parse_marker("\"1.\"").unwrap(), "1.");
        assert_eq!(parse_marker("'1.1.'").unwrap(), "1.1.");
        assert_eq!(parse_marker("\"Table 1:\"").unwrap(), "Table 1:");
        assert_eq!(parse_marker("\"  Table 1.1:  \"").unwrap(), "Table 1.1:");
        assert_eq!(parse_marker("\"•\"").unwrap(), "•");
        assert_eq!(parse_marker("\"Plate 1-1\"").unwrap(), "Plate 1-1");
    }

    #[test]
    fn parse_marker_rejects_unquoted_digits_and_empty_values() {
        for bad in [
            "1.",
            "",
            "\"\"",
            "'",
            "\"1.'",
            "Table 1:",
            "\"2.\"",
            "\"Table 12\"",
            "\"1.2.\"",
            "\"11.\"",
            "\"1-2\"",
        ] {
            assert!(parse_marker(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn digit_path_and_outer_path() {
        assert_eq!(digit_path("Table 1.1:"), Some("1.1"));
        assert_eq!(digit_path("Plate 1-1"), Some("1-1"));
        assert_eq!(digit_path("1."), Some("1"));
        assert_eq!(digit_path("•"), None);
        assert_eq!(outer_path("1"), None);
        assert_eq!(outer_path("1.1"), Some("1"));
        assert_eq!(outer_path("1-1"), Some("1"));
        assert_eq!(outer_path("1.1.1"), Some("1.1"));
    }

    #[test]
    fn markers_count_at_their_level_and_restart_inside_new_parent() {
        let template = template(
            r#"
            Body {}
            Chapter { marker: "1."; }
            Section { marker: "1.1."; }
            Clause { marker: '1.1.1.'; }
            TableCap { marker: "Table 1:"; }
            Plate { marker: "Plate 1-1"; }
            Bullet { marker: "•"; }
            "#,
        );
        assert_eq!(
            number(
                &[
                    "Chapter", "Section", "Body", "Clause", "Clause", "Section", "Clause",
                    "Chapter", "Section", "Clause"
                ],
                &template
            ),
            vec![
                Some("1.".to_string()),
                Some("1.1.".to_string()),
                None,
                Some("1.1.1.".to_string()),
                Some("1.1.2.".to_string()),
                Some("1.2.".to_string()),
                Some("1.2.1.".to_string()),
                Some("2.".to_string()),
                Some("2.1.".to_string()),
                Some("2.1.1.".to_string()),
            ]
        );
        assert_eq!(
            number(&["Section", "Chapter", "Section"], &template),
            vec![
                Some("0.1.".to_string()),
                Some("1.".to_string()),
                Some("1.1.".to_string()),
            ]
        );
    }

    #[test]
    fn captions_count_alone_or_inside_a_chapter_and_bullets_do_not_count() {
        let template = template(
            r#"
            Body {}
            Chapter { marker: "1."; }
            Section { marker: "1.1."; }
            Clause { marker: '1.1.1.'; }
            TableCap { marker: "Table 1:"; }
            Plate { marker: "Plate 1-1"; }
            Bullet { marker: "•"; }
            "#,
        );
        assert_eq!(
            number(
                &[
                    "Chapter", "TableCap", "Plate", "Plate", "Bullet", "Body", "Chapter",
                    "TableCap", "Plate"
                ],
                &template
            ),
            vec![
                Some("1.".to_string()),
                Some("Table 1:".to_string()),
                Some("Plate 1-1".to_string()),
                Some("Plate 1-2".to_string()),
                Some("•".to_string()),
                None,
                Some("2.".to_string()),
                Some("Table 2:".to_string()),
                Some("Plate 2-1".to_string()),
            ]
        );
    }

    /// G5 regression (docs/report-formatting.md §5): a caption declared before
    /// the heading must not capture the heading's sub-level counter.
    #[test]
    fn caption_declared_before_heading_does_not_capture_sub_numbering() {
        let template = template(
            r#"
            Body {}
            Caption { marker: "Table 1:"; }
            Heading { marker: "1."; }
            Sub { marker: "1.1."; }
            "#,
        );
        assert_eq!(
            number(&["Heading", "Caption", "Sub", "Heading", "Sub"], &template),
            vec![
                Some("1.".to_string()),
                Some("Table 1:".to_string()),
                Some("1.1.".to_string()),
                Some("2.".to_string()),
                Some("2.1.".to_string()),
            ]
        );
    }

    /// A per-chapter label with no same-prefix parent counts within the bare
    /// section number, wherever other labelled counters sit in the template.
    #[test]
    fn per_chapter_labels_count_within_the_bare_section_number() {
        let template = template(
            r#"
            Body {}
            Finding { marker: "Finding 1:"; }
            Ref { marker: "[1]"; }
            Step { marker: "1)"; }
            Heading { marker: "1."; }
            Sub { marker: "1.1."; }
            Plate { marker: "Table 1.1:"; }
            "#,
        );
        assert_eq!(
            template.style("Plate").unwrap().within.as_deref(),
            Some("Heading")
        );
        assert_eq!(
            template.style("Sub").unwrap().within.as_deref(),
            Some("Heading"),
            "“1.1.” extends “1.”, not “1)”"
        );
        assert_eq!(
            number(
                &["Heading", "Finding", "Plate", "Plate", "Heading", "Step", "Plate"],
                &template
            ),
            vec![
                Some("1.".to_string()),
                Some("Finding 1:".to_string()),
                Some("Table 1.1:".to_string()),
                Some("Table 1.2:".to_string()),
                Some("2.".to_string()),
                Some("1)".to_string()),
                Some("Table 2.1:".to_string()),
            ]
        );
    }

    #[test]
    fn counters_past_nine_and_unknown_roles() {
        let template = template(r#"Body {} Chapter { marker: "1."; }"#);
        let roles = vec!["Chapter"; 12];
        let markers = number(&roles, &template);
        assert_eq!(markers[8].as_deref(), Some("9."));
        assert_eq!(markers[9].as_deref(), Some("10."));
        assert_eq!(markers[11].as_deref(), Some("12."));
        assert_eq!(number(&["Unknown"], &template), vec![None]);
    }

    #[test]
    fn body_markers_are_not_inherited() {
        let template = template(r#"Body { marker: "•"; } Other {}"#);
        assert_eq!(
            number(&["Body", "Other"], &template),
            vec![Some("•".to_string()), None]
        );
    }
}
