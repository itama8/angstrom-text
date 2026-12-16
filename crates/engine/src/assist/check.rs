//! Every problem in a template, each placed on the text it is about.

use serde::Serialize;

use super::read::{find_setting, is_rule_name, read, settings_for, tidy, tokens, Item, Token};
use crate::draft::suggest_property;
use crate::flow::Keep;
use crate::markers::parse_marker;
use crate::pages::Folio;
use crate::table_style::normalize_table_property;
use crate::template::{normalize_property, Template};

/// A problem over `from..to` (byte offsets). `link` problems come from how
/// two rules refer to each other, so renaming one can raise them elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub from: usize,
    pub to: usize,
    pub message: String,
    pub link: bool,
}

/// The editor's view of a draft: its problems, the parts to colour, and where
/// names are typed (rule headers and loose lines).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Look {
    pub problems: Vec<Problem>,
    pub tokens: Vec<Token>,
    pub names: Vec<[usize; 2]>,
}

fn sentence(reason: &str) -> String {
    let mut chars = reason.chars();
    let mut out: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    if !out.ends_with('.') {
        out.push('.');
    }
    out
}

fn check_page(item: &Item, add: &mut impl FnMut(usize, usize, String, bool)) {
    let id = item.name.strip_prefix("Page").unwrap_or("").trim();
    if id.chars().all(|c| c.is_ascii_digit()) && !id.is_empty() && id.parse::<u32>() == Ok(0) {
        add(
            item.from,
            item.head_to,
            "Pages are numbered from 1.".into(),
            false,
        );
    }
    let settings = settings_for(&item.name);
    for entry in &item.entries {
        if entry.key.is_empty() {
            add(
                entry.from,
                entry.to,
                "Write a setting as name: value.".into(),
                false,
            );
            continue;
        }
        let Some(setting) = find_setting(settings, &entry.key) else {
            add(
                entry.from,
                entry.to,
                "A page takes only size and orientation.".into(),
                false,
            );
            continue;
        };
        if entry.value.is_empty() {
            add(
                entry.from,
                entry.to,
                format!("“{}” needs a value.", setting.key),
                false,
            );
        } else if setting.key == "folio" {
            if let Err(reason) = Folio::parse(&entry.value) {
                add(entry.value_from, entry.to, sentence(&reason), false);
            }
        } else if !setting
            .words
            .iter()
            .any(|w| w.eq_ignore_ascii_case(&entry.value))
        {
            add(
                entry.value_from,
                entry.to,
                format!("Use {}.", setting.words.join(", ")),
                false,
            );
        }
    }
}

fn check_table(item: &Item, add: &mut impl FnMut(usize, usize, String, bool)) {
    let settings = settings_for(&item.name);
    let mut seen: Vec<&str> = Vec::new();
    for entry in &item.entries {
        if entry.key.is_empty() {
            add(
                entry.from,
                entry.to,
                "Write a setting as name: value.".into(),
                false,
            );
            continue;
        }
        if find_setting(settings, &entry.key).is_none() {
            add(
                entry.from,
                entry.from + entry.key.len(),
                format!("A table has no setting called “{}”.", entry.key),
                false,
            );
            continue;
        }
        if seen.contains(&entry.key.as_str()) {
            add(
                entry.from,
                entry.to,
                format!("“{}” is already set in this rule.", entry.key),
                false,
            );
            continue;
        }
        seen.push(&entry.key);
        if entry.value.is_empty() {
            add(
                entry.from,
                entry.to,
                format!("“{}” needs a value.", entry.key),
                false,
            );
        } else if let Err(reason) = normalize_table_property(&entry.key, &entry.value) {
            add(entry.value_from, entry.to, sentence(&reason), false);
        }
    }
}

fn check_style(item: &Item, styles: &[&str], add: &mut impl FnMut(usize, usize, String, bool)) {
    let settings = settings_for(&item.name);
    let mut seen: Vec<&str> = Vec::new();
    for entry in &item.entries {
        if entry.key.is_empty() {
            add(
                entry.from,
                entry.to,
                "Write a setting as name: value.".into(),
                false,
            );
            continue;
        }
        if find_setting(settings, &entry.key).is_none() {
            let message = match suggest_property(&entry.key) {
                Some(fix) => format!("No setting is called “{}”. Did you mean {fix}?", entry.key),
                None => format!("No setting is called “{}”.", entry.key),
            };
            add(entry.from, entry.from + entry.key.len(), message, false);
            continue;
        }
        if seen.contains(&entry.key.as_str()) {
            add(
                entry.from,
                entry.to,
                format!("“{}” is already set in this rule.", entry.key),
                false,
            );
            continue;
        }
        seen.push(&entry.key);
        if entry.value.is_empty() {
            add(
                entry.from,
                entry.to,
                format!("“{}” needs a value.", entry.key),
                false,
            );
            continue;
        }
        match entry.key.as_str() {
            "next" => {
                if !styles.contains(&entry.value.as_str()) {
                    add(
                        entry.value_from,
                        entry.to,
                        format!("There is no style called {}.", entry.value),
                        true,
                    );
                }
            }
            "marker" => {
                if let Err(reason) = parse_marker(&entry.value) {
                    add(entry.value_from, entry.to, sentence(&reason), false);
                }
            }
            "keep" => {
                if let Err(reason) = Keep::parse(&entry.value) {
                    add(entry.value_from, entry.to, sentence(&reason), false);
                }
            }
            key => {
                if let Err(reason) = normalize_property(key, &entry.value) {
                    let message = match reason.strip_prefix(key) {
                        Some(rest) => {
                            let rest = rest.trim_end_matches('.');
                            format!("“{key}”{rest}.")
                        }
                        None => sentence(&reason),
                    };
                    add(entry.value_from, entry.to, message, false);
                }
            }
        }
    }
}

/// Check a draft template while it is typed.
pub fn check(source: &str) -> Look {
    let items = read(source);
    let mut problems: Vec<Problem> = Vec::new();
    let mut add = |from: usize, to: usize, message: String, link: bool| {
        problems.push(Problem {
            from,
            to,
            message,
            link,
        });
    };
    let styles: Vec<&str> = items
        .iter()
        .filter(|i| i.is_rule() && i.is_style())
        .map(|i| i.name.as_str())
        .collect();
    let mut defined: Vec<&str> = Vec::new();
    for item in &items {
        if !item.is_rule() {
            let message = if is_rule_name(&item.name) {
                "Press Enter to open this rule."
            } else {
                "This is outside a rule."
            };
            add(item.from, item.to, message.into(), false);
            continue;
        }
        if !is_rule_name(&item.name) {
            add(
                item.from,
                item.head_to,
                "Name the rule with letters, digits or hyphens.".into(),
                false,
            );
            continue;
        }
        if defined.contains(&item.name.as_str()) {
            add(
                item.from,
                item.head_to,
                format!("{} is already defined.", item.name),
                false,
            );
            continue;
        }
        defined.push(&item.name);
        if item.is_page() {
            check_page(item, &mut add);
        } else if item.is_table() {
            check_table(item, &mut add);
        } else {
            check_style(item, &styles, &mut add);
        }
    }
    let end = source.trim_end().len();
    if !source.trim().is_empty() && !styles.contains(&"Body") {
        add(
            end,
            end,
            "Add a Body rule. The other styles start from it.".into(),
            true,
        );
    }
    let clean =
        !source.trim().is_empty() && items.iter().all(|i| i.is_rule()) && styles.contains(&"Body");
    drop(add);
    if problems.is_empty() && clean {
        // Anything else the strict parser refuses, placed on its rule.
        if let Err(err) = Template::parse(&tidy(source)) {
            let message = err.to_string();
            let place = items
                .iter()
                .filter(|i| i.is_rule())
                .find(|i| message.starts_with(&format!("{} ", i.name)))
                .map_or((end, end), |i| (i.from, i.head_to));
            problems.push(Problem {
                from: place.0,
                to: place.1,
                message,
                link: true,
            });
        }
    }
    problems.sort_by_key(|p| p.from);
    let names = items.iter().map(|i| [i.from, i.head_to]).collect();
    Look {
        problems,
        tokens: tokens(source, &items),
        names,
    }
}
