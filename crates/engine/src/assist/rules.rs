//! Whole-rule operations on template text: list rules, move one, copy one in.

use serde::Serialize;

use super::read::{entry_texts, print_block, read};

/// One rule of a template: its name, its span (byte offsets) in the source,
/// and its tidy text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleBlock {
    pub name: String,
    pub from: usize,
    pub to: usize,
    pub text: String,
    /// Not a paragraph style: a `Page` rule or the `Table` rule.
    pub page: bool,
    /// The `Table` rule.
    pub table: bool,
}

/// Every rule in `source`, in order.
pub fn rule_blocks(source: &str) -> Vec<RuleBlock> {
    read(source)
        .into_iter()
        .filter(|item| item.is_rule())
        .map(|item| RuleBlock {
            text: print_block(&item.name, &entry_texts(&item), None),
            page: !item.is_style(),
            table: item.is_table(),
            name: item.name,
            from: item.from,
            to: item.to,
        })
        .collect()
}

/// Move the rule `name` to just before the rule `before` (or after the last
/// rule when `before` is `None`), keeping every gap between rules where it
/// was. Returns `None` when either rule is missing.
pub fn move_rule(source: &str, name: &str, before: Option<&str>) -> Option<String> {
    let items = read(source);
    if items.is_empty() {
        return None;
    }
    let spans: Vec<(usize, usize)> = items.iter().map(|i| (i.from, i.to)).collect();
    let moving = items.iter().position(|i| i.is_rule() && i.name == name)?;
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.remove(moving);
    let at = match before {
        Some(target) => {
            let target = items.iter().position(|i| i.is_rule() && i.name == target)?;
            order.iter().position(|&i| i == target)?
        }
        None => order
            .iter()
            .rposition(|&i| items[i].is_rule())
            .map_or(order.len(), |p| p + 1),
    };
    order.insert(at, moving);
    let mut out = source[..spans[0].0].to_string();
    for (slot, &index) in order.iter().enumerate() {
        out.push_str(&source[spans[index].0..spans[index].1]);
        let gap_end = spans.get(slot + 1).map_or(source.len(), |s| s.0);
        out.push_str(&source[spans[slot].1..gap_end]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "Page {\n  size: A4;\n}\nBody {\n  color: red;\n}\n\nTitle {\n  font-weight: 600;\n}\nNote {}\n";

    #[test]
    fn lists_rules_with_spans_and_tidy_text() {
        let rules = rule_blocks(SOURCE);
        let names: Vec<&str> = rules.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Page", "Body", "Title", "Note"]);
        assert!(rules[0].page);
        assert_eq!(rules[1].text, "Body {\n  color: red;\n}");
        assert_eq!(
            &SOURCE[rules[2].from..rules[2].to],
            "Title {\n  font-weight: 600;\n}"
        );
    }

    #[test]
    fn moves_a_rule_before_another_keeping_gaps() {
        let moved = move_rule(SOURCE, "Note", Some("Body")).unwrap();
        assert_eq!(
            moved,
            "Page {\n  size: A4;\n}\nNote {}\n\nBody {\n  color: red;\n}\nTitle {\n  font-weight: 600;\n}\n"
        );
        let moved = move_rule(SOURCE, "Body", None).unwrap();
        assert!(
            moved.ends_with("Note {}\nBody {\n  color: red;\n}\n"),
            "{moved}"
        );
        crate::template::Template::parse(&moved).unwrap();
        assert!(move_rule(SOURCE, "Missing", None).is_none());
        assert!(move_rule(SOURCE, "Body", Some("Missing")).is_none());
    }
}
