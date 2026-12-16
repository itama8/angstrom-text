//! Table presentation from the template's `Table` rule.
//!
//! One `Table` rule styles every table: its rules (booktabs by default),
//! header fill and weight, cell padding, alignment of numeric columns, width,
//! the label carried by a continuation page, and the typography of the cells.
//! Unset settings take [`TABLE_DEFAULTS`]; cell typography left unset falls
//! back to each cell paragraph's own role.

use std::collections::BTreeMap;

use crate::error::Span;
use crate::template::normalize_property;

/// Every setting a `Table` rule accepts.
pub const TABLE_PROPERTIES: [&str; 17] = [
    "font-family",
    "font-size",
    "line-height",
    "color",
    "font-variant-numeric",
    "header-font-weight",
    "header-color",
    "header-fill",
    "rule-top",
    "rule-header",
    "rule-bottom",
    "rule-rows",
    "cell-padding-x",
    "cell-padding-y",
    "numeric-align",
    "width",
    "continued",
];

/// Values a table gets when the template does not set them: the editor's
/// booktabs-like baseline.
pub const TABLE_DEFAULTS: [(&str, &str); 11] = [
    ("font-variant-numeric", "lining-nums tabular-nums"),
    ("header-font-weight", "600"),
    ("header-fill", "none"),
    ("rule-top", "1pt #4b5563"),
    ("rule-header", "0.5pt #4b5563"),
    ("rule-bottom", "1pt #4b5563"),
    ("rule-rows", "0.25pt #d1d5db"),
    ("cell-padding-x", "6pt"),
    ("cell-padding-y", "3pt"),
    ("numeric-align", "right"),
    ("width", "full"),
];

/// The continuation label when neither the template nor the defaults say.
pub const CONTINUED: &str = "(continued)";

/// A compiled `Table` rule.
#[derive(Debug, Clone, PartialEq)]
pub struct TableStyle {
    /// Settings written on the rule, normalized.
    pub props: BTreeMap<String, String>,
    /// Byte span of the rule in the template source.
    pub span: Span,
}

impl TableStyle {
    /// Every setting with its value: written ones over [`TABLE_DEFAULTS`].
    pub fn resolved(&self) -> BTreeMap<String, String> {
        resolved(Some(self))
    }
}

/// Resolved table settings for an optional `Table` rule.
pub fn resolved(style: Option<&TableStyle>) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = TABLE_DEFAULTS
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    out.insert("continued".to_string(), format!("\"{CONTINUED}\""));
    if let Some(style) = style {
        for (key, value) in &style.props {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// The continuation label, or `None` when the template turns it off.
pub fn continued_label(resolved: &BTreeMap<String, String>) -> Option<String> {
    let value = resolved.get("continued")?;
    if value == "none" {
        return None;
    }
    Some(value.trim_matches(['"', '\'']).to_string())
}

/// Validate and normalize one `Table` setting.
pub fn normalize_table_property(key: &str, value: &str) -> Result<String, String> {
    match key {
        "font-family" | "font-size" | "line-height" | "color" | "font-variant-numeric" => {
            normalize_property(key, value)
        }
        "header-font-weight" => normalize_property("font-weight", value)
            .map_err(|reason| reason.replace("font-weight", "header-font-weight")),
        "header-color" => normalize_property("color", value)
            .map_err(|reason| reason.replace("color", "header-color")),
        "header-fill" => {
            if value.eq_ignore_ascii_case("none") {
                Ok("none".to_string())
            } else {
                normalize_property("color", value)
                    .map_err(|_| "header-fill must be none or a colour".to_string())
            }
        }
        "rule-top" | "rule-header" | "rule-bottom" | "rule-rows" => normalize_rule(key, value),
        "cell-padding-x" | "cell-padding-y" => normalize_property("padding-top", value)
            .map_err(|reason| reason.replace("padding", key)),
        "numeric-align" => keyword(value, &["right", "left"], key),
        "width" => keyword(value, &["full", "auto"], key),
        "continued" => {
            if value.eq_ignore_ascii_case("none") {
                return Ok("none".to_string());
            }
            let bytes = value.as_bytes();
            let quoted = bytes.len() >= 2
                && matches!(bytes[0], b'"' | b'\'')
                && bytes[bytes.len() - 1] == bytes[0];
            if quoted && !value[1..value.len() - 1].trim().is_empty() {
                Ok(format!("\"{}\"", value[1..value.len() - 1].trim()))
            } else {
                Err("continued must be quoted text, such as “(continued)”, or none".to_string())
            }
        }
        _ => Err("unsupported table setting".to_string()),
    }
}

fn keyword(value: &str, allowed: &[&str], key: &str) -> Result<String, String> {
    let lower = value.to_ascii_lowercase();
    if allowed.contains(&lower.as_str()) {
        Ok(lower)
    } else {
        Err(format!("{key} must be {}", allowed.join(" or ")))
    }
}

/// `none`, or a width in points and an optional colour: `0.75pt #1a1d21`.
fn normalize_rule(key: &str, value: &str) -> Result<String, String> {
    if value.eq_ignore_ascii_case("none") {
        return Ok("none".to_string());
    }
    let reason =
        || format!("{key} must be none or a width in pt and a colour, such as 0.75pt #333");
    let mut parts = value.split_whitespace();
    let width = parts.next().ok_or_else(reason)?;
    let width = normalize_property("padding-top", width).map_err(|_| reason())?;
    let color = match parts.next() {
        Some(color) => normalize_property("color", color).map_err(|_| reason())?,
        None => "currentcolor".to_string(),
    };
    if parts.next().is_some() {
        return Err(reason());
    }
    Ok(format!("{width} {color}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_settings_normalize() {
        let ok = |key: &str, value: &str| normalize_table_property(key, value).unwrap();
        assert_eq!(ok("rule-top", "1 #1A1D21"), "1pt #1A1D21");
        assert_eq!(ok("rule-rows", "NONE"), "none");
        assert_eq!(ok("rule-header", "0.5pt"), "0.5pt currentcolor");
        assert_eq!(ok("cell-padding-x", "6"), "6pt");
        assert_eq!(ok("header-fill", "#f3f4f6"), "#f3f4f6");
        assert_eq!(ok("header-font-weight", "400"), "400");
        assert_eq!(ok("numeric-align", "Left"), "left");
        assert_eq!(ok("width", "auto"), "auto");
        assert_eq!(ok("continued", "'(cont.)'"), "\"(cont.)\"");
        assert_eq!(ok("continued", "none"), "none");
        assert_eq!(
            ok("font-variant-numeric", "tabular-nums lining-nums"),
            "tabular-nums lining-nums"
        );
        for (key, bad) in [
            ("rule-top", "thick"),
            ("rule-top", "1pt #333 extra"),
            ("rule-top", "-1pt"),
            ("header-fill", "rgb(1,2,3)"),
            ("cell-padding-y", "-2pt"),
            ("numeric-align", "decimal"),
            ("width", "half"),
            ("continued", "(continued)"),
            ("continued", "\"\""),
            ("header-font-weight", "700"),
            ("font-variant-numeric", "tabular-nums proportional-nums"),
            ("marker", "\"1.\""),
        ] {
            assert!(normalize_table_property(key, bad).is_err(), "{key}: {bad}");
        }
    }

    #[test]
    fn defaults_fill_what_the_rule_leaves_out() {
        let mut props = BTreeMap::new();
        props.insert("rule-rows".to_string(), "none".to_string());
        props.insert("continued".to_string(), "none".to_string());
        let style = TableStyle {
            props,
            span: Span::new(0, 0),
        };
        let all = style.resolved();
        assert_eq!(all["rule-rows"], "none");
        assert_eq!(all["rule-top"], "1pt #4b5563");
        assert_eq!(continued_label(&all), None);
        assert_eq!(
            continued_label(&resolved(None)).as_deref(),
            Some("(continued)")
        );
        assert!(TABLE_DEFAULTS
            .iter()
            .all(|(key, _)| TABLE_PROPERTIES.contains(key)));
    }
}
