//! What a key does in the template editor.
//!
//! Every function takes the text and the selection (byte offsets) and returns
//! one [`Edit`], or `None` to leave the key to the text field.

use serde::Serialize;

use super::read::{entry_texts, is_name_char, join_name, print_block, read, Item};

/// Replace `from..to` with `insert`, then select `anchor..head`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edit {
    pub from: usize,
    pub to: usize,
    pub insert: String,
    pub anchor: usize,
    pub head: usize,
}

/// Keep only the part that really changes, so undo and the screen stay steady.
pub(crate) fn edit(
    source: &str,
    mut from: usize,
    mut to: usize,
    insert: &str,
    anchor: usize,
    head: usize,
) -> Edit {
    let mut insert = insert;
    while from < to {
        let (Some(a), Some(b)) = (source[from..].chars().next(), insert.chars().next()) else {
            break;
        };
        if a != b {
            break;
        }
        from += a.len_utf8();
        insert = &insert[b.len_utf8()..];
    }
    while to > from {
        let (Some(a), Some(b)) = (source[..to].chars().next_back(), insert.chars().next_back())
        else {
            break;
        };
        if a != b {
            break;
        }
        to -= a.len_utf8();
        insert = &insert[..insert.len() - b.len_utf8()];
    }
    Edit {
        from,
        to,
        insert: insert.to_string(),
        anchor,
        head,
    }
}

fn caret(at: usize) -> Edit {
    Edit {
        from: at,
        to: at,
        insert: String::new(),
        anchor: at,
        head: at,
    }
}

/// The rule whose body holds `pos`.
pub(crate) fn around(items: &[Item], pos: usize) -> Option<&Item> {
    items.iter().find(|item| {
        item.open
            .is_some_and(|open| pos > open && pos <= item.close.unwrap_or(item.end))
    })
}

pub(crate) fn line_at(source: &str, pos: usize) -> (usize, usize) {
    let from = source[..pos].rfind('\n').map_or(0, |i| i + 1);
    let to = source[pos..].find('\n').map_or(source.len(), |i| pos + i);
    (from, to)
}

fn rewrite(source: &str, item: &Item, entries: &[String], blank: usize) -> Edit {
    let text = print_block(&item.name, entries, Some(blank));
    let kept: Vec<&str> = text.split('\n').take(blank + 2).collect();
    let anchor = item.from + kept.join("\n").len();
    edit(source, item.from, item.to, &text, anchor, anchor)
}

/// Finish the rule and continue on a line of its own below it.
fn leave(source: &str, item: &Item) -> Edit {
    let text = print_block(&item.name, &entry_texts(item), None);
    let anchor = item.from + text.len() + 1;
    let rest = &source[item.to..];
    let waiting = rest.strip_prefix('\n').is_some_and(|after| {
        let line = after.split('\n').next().unwrap_or("");
        line.chars().all(|c| c == ' ' || c == '\t')
            && (after.len() == line.len() || after[line.len()..].starts_with('\n'))
    });
    let insert = if waiting { text } else { format!("{text}\n") };
    edit(source, item.from, item.to, &insert, anchor, anchor)
}

/// Enter finishes the line it is on and opens the next. On an empty line it
/// leaves the rule. A setting is never cut in two.
fn enter(source: &str, pos: usize) -> Edit {
    let items = read(source);
    let (line_from, line_to) = line_at(source, pos);
    if let Some(block) = around(&items, pos) {
        if source[line_from..line_to].trim().is_empty() {
            return leave(source, block);
        }
        let before = block.entries.iter().filter(|e| e.from < pos).count();
        return rewrite(source, block, &entry_texts(block), before);
    }
    if let Some(item) = items.iter().find(|item| pos > item.from && pos <= item.to) {
        if item.open.is_some_and(|open| pos <= open) {
            return rewrite(source, item, &entry_texts(item), 0);
        }
        if !item.is_rule() {
            let name = join_name(&item.text);
            let page = name.strip_prefix("Page ").map(str::trim_start);
            let plain = page.unwrap_or(&name);
            if !plain.is_empty() && plain.chars().all(is_name_char) {
                let named = Item {
                    name,
                    ..item.clone()
                };
                return rewrite(source, &named, &[], 0);
            }
        }
    }
    Edit {
        from: pos,
        to: pos,
        insert: "\n".to_string(),
        anchor: pos + 1,
        head: pos + 1,
    }
}

const PAIRS: [(char, char); 4] = [('{', '}'), ('(', ')'), ('"', '"'), ('\'', '\'')];

fn closer(open: char) -> Option<char> {
    PAIRS.iter().find(|(o, _)| *o == open).map(|(_, c)| *c)
}

fn erase(source: &str, pos: usize) -> Option<Edit> {
    let before = source[..pos].chars().next_back();
    let after = source[pos..].chars().next();
    if let (Some(b), Some(a)) = (before, after) {
        if closer(b) == Some(a) {
            let from = pos - b.len_utf8();
            return Some(Edit {
                from,
                to: pos + a.len_utf8(),
                insert: String::new(),
                anchor: from,
                head: from,
            });
        }
    }
    let (from, to) = line_at(source, pos);
    if from > 0 && source[from..to].trim().is_empty() && around(&read(source), pos).is_some() {
        return Some(Edit {
            from: from - 1,
            to,
            insert: String::new(),
            anchor: from - 1,
            head: from - 1,
        });
    }
    None
}

fn type_key(source: &str, from: usize, to: usize, key: char) -> Option<Edit> {
    let next = source[to..].chars().next();
    if from == to && next == Some(key) && "})\"';".contains(key) {
        return Some(caret(from + key.len_utf8()));
    }
    if key == '}' && from == to {
        // The closing brace already waits below: tidy the rule and step past it.
        let items = read(source);
        let block = around(&items, from)?;
        if block.close.is_none_or(|close| close < from)
            || block.entries.iter().any(|e| e.from >= from)
        {
            return None;
        }
        let text = print_block(&block.name, &entry_texts(block), None);
        let anchor = block.from + text.len();
        return Some(edit(source, block.from, block.to, &text, anchor, anchor));
    }
    let other = closer(key)?;
    let (line_from, _) = line_at(source, from);
    let before = &source[line_from..from];
    if from == to {
        if next.is_some_and(|c| is_name_char(c) || c == '#') {
            return None;
        }
        if key == other && before.matches(key).count() % 2 == 1 {
            return None;
        }
        if key == '{' && source[to..].trim_start().starts_with('{') {
            return None;
        }
    }
    let space = key == '{'
        && before
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace());
    let open = format!("{}{key}", if space { " " } else { "" });
    let anchor = from + open.len();
    let insert = format!("{open}{}{other}", &source[from..to]);
    Some(Edit {
        from,
        to,
        insert,
        anchor,
        head: anchor + (to - from),
    })
}

/// What `key` (`Enter`, `Backspace`, or one typed character) does to the
/// selection `from..to`, or `None` to let the text field handle it.
pub fn press(source: &str, from: usize, to: usize, key: &str) -> Option<Edit> {
    let (from, to) = (from.min(to), from.max(to));
    if !source.is_char_boundary(from) || !source.is_char_boundary(to) || to > source.len() {
        return None;
    }
    match key {
        "Backspace" => (from == to).then(|| erase(source, from)).flatten(),
        "Enter" => {
            if from == to || !source[from..to].contains('\n') {
                return Some(enter(source, to));
            }
            let left = format!("{}{}", &source[..from], &source[to..]);
            let step = enter(&left, from);
            let text = format!("{}{}{}", &left[..step.from], step.insert, &left[step.to..]);
            Some(edit(source, 0, source.len(), &text, step.anchor, step.head))
        }
        _ => {
            let mut chars = key.chars();
            let (Some(ch), None) = (chars.next(), chars.next()) else {
                return None;
            };
            type_key(source, from, to, ch)
        }
    }
}

/// The next value to fill in after `from`, for moving through rules with Tab.
pub fn next_value(source: &str, from: usize) -> Option<(usize, usize)> {
    read(source)
        .iter()
        .flat_map(|item| item.entries.iter())
        .find(|entry| !entry.key.is_empty() && entry.value_from > from)
        .map(|entry| (entry.value_from, entry.to))
}
