//! XML text escaping for every part the exporter writes.

/// Escape text for XML content and attribute values: `&`, `<`, `>`, `"`.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {
                out.push('�')
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup_characters() {
        assert_eq!(escape("plain"), "plain");
        assert_eq!(escape("a & b"), "a &amp; b");
        assert_eq!(escape("<i>\"x\"</i>"), "&lt;i&gt;&quot;x&quot;&lt;/i&gt;");
        assert_eq!(
            escape("caf\u{e9} — \u{201c}quotes\u{201d}"),
            "caf\u{e9} — \u{201c}quotes\u{201d}"
        );
    }
}
