//! What Tab would add at the caret.

use serde::Serialize;

use super::keys::{around, line_at};
use super::read::{
    find_setting, is_number, join_name, print_block, read, settings_for, Entry, Item, Setting,
};
use crate::template::DEFAULT_TEMPLATE;

/// A completion: the edit Tab applies, the options it chose from, and the
/// ghost text to show at the caret. With `swap`, the ghost stands for the
/// whole line rather than continuing what was typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    pub from: usize,
    pub to: usize,
    pub insert: String,
    pub anchor: usize,
    pub head: usize,
    pub typed: String,
    pub options: Vec<String>,
    pub ghost: String,
    pub swap: bool,
}

struct Draft {
    from: usize,
    to: usize,
    insert: String,
    anchor: usize,
    head: usize,
    typed: String,
    options: Vec<String>,
    ghost: Option<String>,
}

fn begins(text: &str, start: &str) -> bool {
    text.to_lowercase().starts_with(&start.to_lowercase())
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn dedupe(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in list {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

/// Values worth offering: what the other rules use, most used first (Body
/// counts twice), then the starter template's, then the words the setting knows.
fn values(items: &[Item], standard: &[Item], block: &Item, key: &str) -> Vec<String> {
    let styles: Vec<&Item> = items
        .iter()
        .filter(|b| b.is_rule() && b.is_style())
        .collect();
    let used = |blocks: &[&Item]| -> Vec<String> {
        blocks
            .iter()
            .filter(|b| b.name != block.name)
            .flat_map(|b| b.entries.iter())
            .filter(|e| e.key == key && !e.value.is_empty())
            .map(|e| e.value.clone())
            .collect()
    };
    if key == "next" {
        let mut names = vec!["Body".to_string()];
        names.extend(styles.iter().map(|b| b.name.clone()));
        return dedupe(names)
            .into_iter()
            .filter(|name| *name != block.name && styles.iter().any(|b| &b.name == name))
            .collect();
    }
    if key == "marker" {
        let all: Vec<&Item> = items.iter().collect();
        let taken = used(&all);
        let deepest = taken
            .iter()
            .filter(|m| {
                let inner = m.trim_matches(['"', '\'']);
                inner.starts_with('1') && inner.chars().all(|c| c.is_ascii_digit() || c == '.')
            })
            .max_by_key(|m| m.len());
        let next = match deepest {
            Some(deepest) => {
                let inner = deepest.trim_matches(['"', '\'']);
                let joint = if inner.ends_with('.') { "" } else { "." };
                format!("\"{inner}{joint}1.\"")
            }
            None => "\"1.\"".to_string(),
        };
        return [next.as_str(), "\"•\"", "\"Table 1:\"", "\"Figure 1:\""]
            .iter()
            .filter(|m| **m == "\"•\"" || !taken.iter().any(|t| t == *m))
            .map(|m| m.to_string())
            .collect();
    }
    let mut counts: Vec<(String, usize)> = Vec::new();
    let body: Vec<&Item> = styles
        .iter()
        .copied()
        .filter(|b| b.name == "Body")
        .collect();
    let all: Vec<&Item> = items.iter().collect();
    for value in used(&body).into_iter().chain(used(&all)) {
        match counts.iter_mut().find(|(v, _)| *v == value) {
            Some((_, n)) => *n += 1,
            None => counts.push((value, 1)),
        }
    }
    counts.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    let standard_refs: Vec<&Item> = standard.iter().collect();
    let words = find_setting(settings_for(&block.name), key)
        .map(|s| s.words.iter().map(|w| w.to_string()).collect::<Vec<_>>())
        .unwrap_or_default();
    dedupe(
        counts
            .into_iter()
            .map(|(v, _)| v)
            .chain(used(&standard_refs))
            .chain(words)
            .collect(),
    )
}

/// `fs` finds font-size, `bottom` finds padding-bottom, `pdl` padding-left.
fn rank(typed: &str, name: &str) -> Option<u8> {
    let text = typed.to_lowercase();
    if name.starts_with(&text) {
        return Some(0);
    }
    let parts: Vec<&str> = name.split('-').collect();
    let initials: String = parts.iter().filter_map(|p| p.chars().next()).collect();
    if initials.starts_with(&text) {
        return Some(1);
    }
    if parts.iter().any(|p| p.starts_with(&text)) {
        return Some(2);
    }
    let wanted: Vec<char> = text.chars().collect();
    let mut matched = 0;
    for letter in name.chars() {
        if wanted.get(matched) == Some(&letter) {
            matched += 1;
        }
    }
    (matched == wanted.len() && matched > 1 && name.chars().next() == wanted.first().copied())
        .then_some(3)
}

/// Settings the rule does not have yet, the ones other rules use most first.
fn keys_for(items: &[Item], standard: &[Item], block: &Item, from: usize) -> Vec<Setting> {
    let count = |key: &str| {
        items
            .iter()
            .chain(standard.iter())
            .filter(|b| b.entries.iter().any(|e| e.key == key))
            .count()
    };
    let mut free: Vec<(Setting, usize)> = settings_for(&block.name)
        .iter()
        .copied()
        .filter(|s| {
            !block
                .entries
                .iter()
                .any(|e| e.key == s.key && e.from != from)
        })
        .map(|s| (s, count(s.key)))
        .collect();
    free.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    free.into_iter().map(|(s, _)| s).collect()
}

/// Split `name13`, `c#333`, `ls-.5` into the name and the attached value.
fn split_attached(typed: &str) -> Option<(&str, &str)> {
    let bytes = typed.as_bytes();
    let mut name_end = 0;
    let mut last_letter = 0;
    while name_end < bytes.len()
        && (bytes[name_end].is_ascii_alphabetic() || bytes[name_end] == b'-')
    {
        if bytes[name_end].is_ascii_alphabetic() {
            last_letter = name_end + 1;
        }
        name_end += 1;
    }
    let name = &typed[..last_letter];
    let value = &typed[last_letter..];
    if value.is_empty() {
        return Some((name, ""));
    }
    let numeric = {
        let v = value.strip_prefix('-').unwrap_or(value);
        let v = v.strip_prefix('.').unwrap_or(v);
        v.chars().next().is_some_and(|c| c.is_ascii_digit())
    };
    (numeric || value.starts_with('#')).then_some((name, value))
}

fn offer_setting(
    source: &str,
    pos: usize,
    items: &[Item],
    standard: &[Item],
    block: &Item,
) -> Option<Draft> {
    let before_start = source[..pos]
        .rfind([';', '{', '}', '\n'])
        .map_or(0, |i| i + 1);
    let before = &source[before_start..pos];
    let typed = before.trim_start();
    let from = pos - typed.len();
    let (line_from, line_to) = line_at(source, pos);
    let rest = &source[pos..line_to];
    // Only quotes, then optionally `;` or the closing brace, may follow.
    let quote_len = rest.len() - rest.trim_start_matches(['"', '\'', ')']).len();
    let after_quote = rest[quote_len..].trim_start();
    let fits = after_quote.is_empty()
        || after_quote.starts_with('}')
        || after_quote
            .strip_prefix(';')
            .is_some_and(|tail| tail.trim().is_empty());
    if !fits {
        return None;
    }
    if typed.is_empty() && !source[line_from..pos].trim().is_empty() {
        return None;
    }
    let settings = settings_for(&block.name);
    let offer = |insert: String, options: Vec<String>, ghost: Option<String>| -> Draft {
        let semi = insert.ends_with(';') && rest[quote_len..].starts_with(';');
        let insert = if semi {
            insert[..insert.len() - 1].to_string()
        } else {
            insert
        };
        let anchor = from + insert.len() + usize::from(semi);
        Draft {
            from,
            to: pos + quote_len,
            insert,
            anchor,
            head: anchor,
            typed: typed.to_string(),
            options,
            ghost,
        }
    };

    // After the colon, or after "font-size " without one.
    let word_len = typed
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or(typed.len());
    let after_word = &typed[word_len..];
    let gap = after_word.len() - after_word.trim_start().len();
    let has_colon = after_word.trim_start().starts_with(':');
    if word_len > 0 && (has_colon || gap > 0) {
        let word = &typed[..word_len];
        let text = if has_colon {
            after_word.trim_start()[1..].trim_start()
        } else {
            after_word.trim_start()
        };
        let setting = find_setting(settings, word)?;
        let key = setting.key;
        let all = values(items, standard, block, key);
        let number = is_number(text);
        if number {
            if let Some(unit) = setting.unit {
                if text.parse::<f64>().is_ok_and(|n| n != 0.0) {
                    return Some(offer(
                        format!("{key}: {text}{unit};"),
                        vec![format!("{text}{unit}")],
                        Some(unit.to_string()),
                    ));
                }
            }
            if !setting.fixed {
                return None;
            }
        }
        if all.iter().any(|v| same(v, text)) {
            return None;
        }
        let plain = text.trim_start_matches(['"', '\'']).to_lowercase();
        let mut found: Vec<String> = all.iter().filter(|v| begins(v, text)).cloned().collect();
        if !plain.is_empty() {
            for value in &all {
                if begins(value, text) {
                    continue;
                }
                let lower = value.to_lowercase();
                let hit = lower.match_indices(&plain).any(|(i, _)| {
                    i == 0
                        || !lower[..i]
                            .chars()
                            .next_back()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_')
                });
                if hit {
                    found.push(value.clone());
                }
            }
        }
        let first = found.first()?.clone();
        let ghost = begins(&first, text).then(|| first[text.len()..].to_string());
        return Some(offer(format!("{key}: {first};"), found, ghost));
    }

    // A name, perhaps with its value attached: "fs", "fs13", "c#333".
    let (name, value) = split_attached(typed)?;
    if !typed.is_empty() && name.is_empty() {
        return None;
    }
    let free = keys_for(items, standard, block, from);
    let mut found: Vec<(Setting, u8)> = free
        .iter()
        .filter_map(|s| rank(name, s.key).map(|r| (*s, r)))
        .collect();
    found.sort_by_key(|(_, r)| *r);
    if !value.is_empty() {
        if let Some((best, _)) = found.first() {
            if best.fixed {
                if let Some(full) = values(items, standard, block, best.key)
                    .into_iter()
                    .find(|v| begins(v, value))
                {
                    return Some(offer(
                        format!("{}: {full};", best.key),
                        vec![format!("{}: {full}", best.key)],
                        None,
                    ));
                }
            }
            let unit = if value.starts_with('#') {
                ""
            } else {
                best.unit.unwrap_or("")
            };
            let numeric_only = value
                .trim_start_matches('-')
                .trim_start_matches('.')
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.');
            let unit = if numeric_only { unit } else { "" };
            if best.key != "next" && best.key != "marker" {
                let text = format!("{}: {value}{unit}", best.key);
                return Some(offer(format!("{text};"), vec![text], None));
            }
        }
    }
    // A word that only fits one setting brings the setting with it: "center".
    if typed.len() > 1 && found.first().is_none_or(|(_, r)| *r > 2) {
        let whole: Vec<String> = free
            .iter()
            .flat_map(|s| {
                s.words
                    .iter()
                    .filter(|w| begins(w, typed))
                    .map(move |w| format!("{}: {w}", s.key))
            })
            .collect();
        if let Some(first) = whole.first() {
            return Some(offer(format!("{first};"), whole.clone(), None));
        }
    }
    if value.is_empty() {
        let (best, _) = found.first()?;
        let options = found.iter().map(|(s, _)| s.key.to_string()).collect();
        return Some(offer(format!("{}: ", best.key), options, None));
    }
    None
}

/// A new rule. It starts as a copy of the rule its name points to, because
/// most new styles are a variation: FigureCaption starts from Caption.
fn offer_rule(source: &str, pos: usize, items: &[Item], standard: &[Item]) -> Option<Draft> {
    let item = items
        .iter()
        .find(|i| !i.is_rule() && pos > i.from && pos == i.to)?;
    if item.from != line_at(source, pos).0 {
        return None;
    }
    let typed = item.text.clone();
    let rules: Vec<&Item> = items.iter().filter(|i| i.is_rule()).collect();
    let has = |name: &str| rules.iter().any(|r| r.name == name);
    let offer = |name: &str, entries: Vec<String>, options: Vec<String>| -> Draft {
        let copied = !entries.is_empty();
        let shown = if copied {
            entries.clone()
        } else {
            vec!["next: Body".to_string()]
        };
        let blank = if copied || !has("Body") {
            None
        } else {
            Some(0)
        };
        let insert = if copied || has("Body") {
            print_block(name, &shown, blank)
        } else {
            print_block(name, &[], Some(0))
        };
        let start = item.from + name.len() + 5;
        let (anchor, head) = if copied {
            let first = &shown[0];
            let colon = first.find(": ").map_or(first.len(), |i| i + 2);
            (start + colon, start + first.len())
        } else {
            (start, start)
        };
        Draft {
            from: item.from,
            to: item.to,
            insert,
            anchor,
            head,
            typed: typed.clone(),
            options,
            ghost: None,
        }
    };
    if let Some(missing) = standard
        .iter()
        .find(|r| r.is_rule() && begins(&r.name, &typed) && !has(&r.name))
    {
        let entries = missing.entries.iter().map(|e| e.text.clone()).collect();
        return Some(offer(&missing.name, entries, vec![missing.name.clone()]));
    }
    if typed == "Page" || typed.starts_with("Page ") || typed.starts_with("Page\t") {
        let id = typed.strip_prefix("Page")?.trim();
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return None;
        }
        let name = format!("Page {id}");
        if has(&name) {
            return None;
        }
        let size = rules
            .iter()
            .find(|r| r.name == "Page")
            .and_then(|r| r.entries.iter().find(|e| e.key == "size"))
            .map_or("A4".to_string(), |e| e.value.clone());
        let entries = vec![
            format!("size: {size}"),
            "orientation: landscape".to_string(),
        ];
        return Some(offer(
            &name,
            entries,
            vec![name.clone(), "new kind of page".to_string()],
        ));
    }
    let mut name = join_name(&typed);
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    if has(&name) {
        let base = name
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .to_string();
        let mut n = 2;
        while has(&name) {
            name = format!("{base}{n}");
            n += 1;
        }
    }
    let lower = name.to_lowercase();
    let like = rules
        .iter()
        .filter(|r| r.is_style() && r.name.len() > 2 && lower.contains(&r.name.to_lowercase()))
        .max_by_key(|r| r.name.len());
    // Two styles with one counter would number separately, so leave that out.
    let entries: Vec<String> = like
        .map(|r| {
            r.entries
                .iter()
                .filter(|e: &&Entry| {
                    e.key != "marker" || !e.value.chars().any(|c| c.is_ascii_digit())
                })
                .map(|e| e.text.clone())
                .collect()
        })
        .unwrap_or_default();
    let label = match like {
        Some(r) => format!("new style, like {}", r.name),
        None => "new style".to_string(),
    };
    Some(offer(&name, entries, vec![name.clone(), label]))
}

/// What Tab would add at `pos` (byte offset), or `None`.
pub fn complete(source: &str, pos: usize) -> Option<Offer> {
    if pos > source.len() || !source.is_char_boundary(pos) {
        return None;
    }
    let items = read(source);
    let standard = read(DEFAULT_TEMPLATE);
    let draft = match around(&items, pos) {
        Some(block) => offer_setting(source, pos, &items, &standard, block),
        None => offer_rule(source, pos, &items, &standard),
    }?;
    let (ghost, swap) = match draft.ghost {
        Some(ghost) => (ghost, false),
        None => {
            let mut line = match draft.insert.find(" {\n") {
                Some(i) => format!("{} {{…}}", &draft.insert[..i]),
                None => draft.insert.clone(),
            };
            if line.ends_with(';') {
                line.pop();
            }
            if line.starts_with(&draft.typed) {
                (line[draft.typed.len()..].to_string(), false)
            } else {
                (line, true)
            }
        }
    };
    Some(Offer {
        from: draft.from,
        to: draft.to,
        insert: draft.insert,
        anchor: draft.anchor,
        head: draft.head,
        typed: draft.typed,
        options: draft.options,
        ghost,
        swap,
    })
}
