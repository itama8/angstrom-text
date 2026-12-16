//! Reading a template while it is being typed.
//!
//! `Template::parse` stays strict. This reader finds the same rules in
//! unfinished text, remembers where every part is (byte offsets), and fills in
//! what can only mean one thing: a unit, a `#` before a hex colour, quotes
//! around a marker, the spelling of a style named by `next`.

/// One setting of a rule, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub from: usize,
    pub to: usize,
    /// Lower-case known key, the typed key when followed by `:`, or empty.
    pub key: String,
    /// Mended value (may be empty).
    pub value: String,
    /// What the entry should say: `key: value`, `key:`, or the raw text.
    pub text: String,
    pub value_from: usize,
    /// The value was mended, so the writer may still be typing it.
    pub guessed: bool,
}

/// A rule (`open` is set) or a loose line outside any rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub from: usize,
    pub to: usize,
    /// Header text of a rule, or the text of a loose line.
    pub text: String,
    pub head_to: usize,
    pub name: String,
    pub open: Option<usize>,
    pub close: Option<usize>,
    pub end: usize,
    pub entries: Vec<Entry>,
    /// A blank line separates this item from the previous one.
    pub apart: bool,
}

impl Item {
    pub fn is_rule(&self) -> bool {
        self.open.is_some()
    }

    pub fn is_page(&self) -> bool {
        is_page_name(&self.name)
    }

    /// The `Table` rule, which styles tables rather than paragraphs.
    pub fn is_table(&self) -> bool {
        self.name == "Table"
    }

    /// A paragraph style: neither a page nor the table rule.
    pub fn is_style(&self) -> bool {
        !self.is_page() && !self.is_table()
    }
}

pub fn is_page_name(name: &str) -> bool {
    name == "Page" || name.starts_with("Page ")
}

/// One setting a rule accepts: a unit for bare numbers, words to offer, and
/// whether the setting only takes one of its words.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    pub key: &'static str,
    pub unit: Option<&'static str>,
    pub words: &'static [&'static str],
    pub fixed: bool,
}

const fn setting(
    key: &'static str,
    unit: Option<&'static str>,
    words: &'static [&'static str],
    fixed: bool,
) -> Setting {
    Setting {
        key,
        unit,
        words,
        fixed,
    }
}

/// Every setting a style rule accepts, in the order of `TEMPLATE_PROPERTIES`.
pub const STYLE_SETTINGS: [Setting; 20] = [
    setting("font-family", None, &[], false),
    setting("font-size", Some("pt"), &[], false),
    setting("font-weight", None, &["400", "600"], true),
    setting("font-style", None, &["italic", "normal"], true),
    setting("line-height", None, &["1.25", "1.5"], false),
    setting("letter-spacing", Some("em"), &["0.02em"], false),
    setting("word-spacing", Some("pt"), &["1pt"], false),
    setting("color", None, &["#282f2e"], false),
    setting(
        "text-align",
        None,
        &["left", "center", "right", "justify"],
        true,
    ),
    setting("text-indent", Some("pt"), &["18pt", "-18pt"], false),
    setting(
        "text-transform",
        None,
        &["uppercase", "capitalize", "lowercase", "none"],
        true,
    ),
    setting(
        "text-decoration",
        None,
        &["underline", "line-through", "none"],
        true,
    ),
    setting("padding-top", Some("pt"), &[], false),
    setting("padding-bottom", Some("pt"), &[], false),
    setting("padding-left", Some("pt"), &[], false),
    setting("padding-right", Some("pt"), &["18pt"], false),
    setting("font-variant-numeric", None, NUMERALS, false),
    setting("next", None, &[], false),
    setting("marker", None, &[], false),
    setting(
        "keep",
        None,
        &["next", "previous", "together", "none", "next together"],
        true,
    ),
];

const NUMERALS: &[&str] = &[
    "lining-nums tabular-nums",
    "oldstyle-nums proportional-nums",
    "tabular-nums",
    "oldstyle-nums",
    "normal",
];

const RULE: &[&str] = &["1pt #1a1d21", "0.5pt #1a1d21", "0.25pt #d1d5db", "none"];

/// Every setting the `Table` rule accepts, in the order of `TABLE_PROPERTIES`.
pub const TABLE_SETTINGS: [Setting; 17] = [
    setting("font-family", None, &[], false),
    setting("font-size", Some("pt"), &["9.5pt"], false),
    setting("line-height", None, &["1.35"], false),
    setting("color", None, &["#1a1d21"], false),
    setting("font-variant-numeric", None, NUMERALS, false),
    setting("header-font-weight", None, &["600", "400"], true),
    setting("header-color", None, &["#1a1d21"], false),
    setting("header-fill", None, &["none", "#f3f4f6"], false),
    setting("rule-top", None, RULE, false),
    setting("rule-header", None, RULE, false),
    setting("rule-bottom", None, RULE, false),
    setting("rule-rows", None, RULE, false),
    setting("cell-padding-x", Some("pt"), &["6pt"], false),
    setting("cell-padding-y", Some("pt"), &["3pt"], false),
    setting("numeric-align", None, &["right", "left"], true),
    setting("width", None, &["full", "auto"], true),
    setting("continued", None, &["\"(continued)\"", "none"], false),
];

/// Every setting a `Page` rule accepts.
pub const PAGE_SETTINGS: [Setting; 4] = [
    setting("size", None, &["A4", "A3", "A5", "Letter", "Legal"], true),
    setting("orientation", None, &["portrait", "landscape"], true),
    setting(
        "folio",
        None,
        &["\"1\"", "\"Page 1\"", "\"Page 1 of 1\"", "none"],
        false,
    ),
    setting(
        "folio-position",
        None,
        &[
            "bottom-center",
            "bottom-right",
            "bottom-left",
            "top-center",
            "top-right",
            "top-left",
        ],
        true,
    ),
];

pub fn settings_for(name: &str) -> &'static [Setting] {
    if name == "Table" {
        &TABLE_SETTINGS
    } else if is_page_name(name) {
        &PAGE_SETTINGS
    } else {
        &STYLE_SETTINGS
    }
}

pub fn find_setting(settings: &[Setting], key: &str) -> Option<Setting> {
    settings
        .iter()
        .copied()
        .find(|s| s.key.eq_ignore_ascii_case(key))
}

pub fn is_word(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

pub fn is_name_char(ch: char) -> bool {
    is_word(ch) || ch == '-'
}

/// Trim whitespace from both ends of `from..to`.
pub fn trim(source: &str, from: usize, to: usize) -> (usize, usize) {
    let slice = &source[from..to];
    let start = from + (slice.len() - slice.trim_start().len());
    let end = from + slice.trim_end().len();
    (start.min(end), end)
}

/// Several words make one name, since names have no spaces: `Table Caption`.
pub fn join_name(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 2 || words[0] == "Page" || !words.iter().all(|w| w.chars().all(is_name_char)) {
        return text.to_string();
    }
    words
        .iter()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        })
        .collect()
}

/// A rule or page name: `Heading`, `Page`, `Page Landscape`.
pub fn is_rule_name(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("Page ") {
        let rest = rest.trim_start();
        return !rest.is_empty() && rest.chars().all(is_name_char);
    }
    !name.is_empty() && name.chars().all(is_name_char)
}

/// Whether `line` starts with `key:` or a known `key `.
fn starts_setting(line: &str, settings: &[Setting]) -> bool {
    let line = line.trim_start();
    let word_len = line.find(|c: char| !is_name_char(c)).unwrap_or(line.len());
    if word_len == 0 {
        return false;
    }
    let word = &line[..word_len];
    let colon = line[word_len..].trim_start().starts_with(':');
    colon || find_setting(settings, word).is_some()
}

pub fn is_number(value: &str) -> bool {
    // ^[-+]?(\d+\.?\d*|\.\d+)$
    let digits = value.strip_prefix(['-', '+']).unwrap_or(value);
    let all = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    match digits.split_once('.') {
        None => !digits.is_empty() && all(digits),
        Some((whole, fraction)) => {
            all(whole) && all(fraction) && (!whole.is_empty() || !fraction.is_empty())
        }
    }
}

/// One space between words and after commas, leaving quoted text alone.
fn tidy_spacing(value: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut pending_space = false;
    for ch in value.chars() {
        if let Some(q) = quote {
            out.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == ',' {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push_str(", ");
            pending_space = false;
            continue;
        }
        if ch.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                pending_space = true;
            }
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        }
        out.push(ch);
    }
    out
}

fn mend_value(key: &str, value: &str, setting: Option<Setting>, names: &[String]) -> String {
    if let Some(unit) = setting.and_then(|s| s.unit) {
        if is_number(value) && value.parse::<f64>().is_ok_and(|n| n != 0.0) {
            return format!("{value}{unit}");
        }
    }
    if key == "color"
        && matches!(value.len(), 3 | 6)
        && value.chars().all(|c| c.is_ascii_hexdigit())
    {
        return format!("#{value}");
    }
    if key == "next" {
        if let Some(name) = names.iter().find(|n| n.eq_ignore_ascii_case(value)) {
            return name.clone();
        }
        return value.to_string();
    }
    if (key == "marker" || key == "folio")
        && !value.is_empty()
        && !(key == "folio" && value.eq_ignore_ascii_case("none"))
    {
        let first = value.chars().next().unwrap_or(' ');
        if first != '"' && first != '\'' {
            return if value.contains(['"', '\'']) {
                value.to_string()
            } else {
                format!("\"{value}\"")
            };
        }
        if value.len() < 2 || !value.ends_with(first) {
            return format!("{value}{first}");
        }
    }
    tidy_spacing(value)
}

fn mend(source: &str, from: usize, to: usize, settings: &[Setting], names: &[String]) -> Entry {
    let raw = &source[from..to];
    let word_len = raw.find(|c: char| !is_name_char(c)).unwrap_or(raw.len());
    let word = &raw[..word_len];
    let after = &raw[word_len..];
    let spaced = after.trim_start();
    let (gap_has_colon, tail_start) = if let Some(rest) = spaced.strip_prefix(':') {
        (true, raw.len() - rest.trim_start().len())
    } else if after.is_empty() || after.len() != spaced.len() {
        (false, raw.len() - spaced.len())
    } else {
        // Something other than a gap follows the word: not a setting.
        (false, usize::MAX)
    };
    let keyless = || Entry {
        from,
        to,
        key: String::new(),
        value: String::new(),
        text: raw.to_string(),
        value_from: from,
        guessed: false,
    };
    if word.is_empty() || tail_start == usize::MAX {
        return keyless();
    }
    let known = find_setting(settings, word);
    let key = match known {
        Some(setting) => setting.key.to_string(),
        None if gap_has_colon => word.to_string(),
        None => return keyless(),
    };
    let tail = &raw[tail_start..];
    let value = if tail.is_empty() {
        String::new()
    } else {
        mend_value(&key, tail, known, names)
    };
    let squash = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    Entry {
        from,
        to,
        text: format!("{key}: {value}").trim_end().to_string(),
        value_from: to - tail.len(),
        guessed: squash(&value) != squash(tail),
        key,
        value,
    }
}

/// Entries end at a semicolon. A line that starts a new setting also ends the
/// one before it, so a missing semicolon stays a small mistake.
fn read_entries(source: &str, from: usize, to: usize, settings: &[Setting]) -> Vec<(usize, usize)> {
    let mut entries = Vec::new();
    let mut add = |a: usize, b: usize| {
        let (start, end) = trim(source, a, b);
        if start < end {
            entries.push((start, end));
        }
    };
    let mut start = from;
    for (offset, ch) in source[from..to].char_indices() {
        let at = from + offset;
        if ch == ';' {
            add(start, at);
            start = at + 1;
        } else if ch == '\n' {
            let (a, b) = trim(source, start, at);
            let before = &source[a..b];
            if !before.is_empty()
                && (!starts_setting(before, settings)
                    || starts_setting(&source[at + 1..to], settings))
            {
                add(start, at);
                start = at + 1;
            }
        }
    }
    add(start, to);
    entries
}

/// Rules and loose lines, in order.
pub fn read(source: &str) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let loose = |items: &mut Vec<Item>, from: usize, to: usize| {
        let mut line_start = from;
        for line in source[from..to].split('\n') {
            let line_end = line_start + line.len();
            let (a, b) = trim(source, line_start, line_end);
            if a < b {
                let text = source[a..b].to_string();
                items.push(Item {
                    from: a,
                    to: b,
                    name: join_name(&text),
                    text,
                    head_to: b,
                    open: None,
                    close: None,
                    end: b,
                    entries: Vec::new(),
                    apart: false,
                });
            }
            line_start = line_end + 1;
        }
    };
    let mut at = 0usize;
    while let Some(found) = source[at..].find('{') {
        let open = at + found;
        let (mut head_from, mut head_to) = trim(source, at, open);
        if let Some(newline) = source[head_from..head_to].rfind('\n') {
            let line = head_from + newline + 1;
            loose(&mut items, at, line);
            (head_from, head_to) = trim(source, line, open);
        }
        let next = source[open + 1..].find('{').map(|i| open + 1 + i);
        let close_at = source[open..].find('}').map(|i| open + i);
        let (close, end) = match close_at {
            Some(close) if next.is_none_or(|n| close < n) => (Some(close), close),
            _ => {
                let end = match next {
                    None => source.len(),
                    Some(next) => {
                        let (_, trimmed) = trim(source, open + 1, next);
                        let line = source[..trimmed.max(1) - 1]
                            .rfind('\n')
                            .map_or(0, |i| i + 1);
                        line.max(open + 1)
                    }
                };
                (None, end)
            }
        };
        let head = source[head_from..head_to].to_string();
        let collapsed = head.split_whitespace().collect::<Vec<_>>().join(" ");
        items.push(Item {
            from: head_from,
            to: close.map_or(end, |c| c + 1),
            name: join_name(&collapsed),
            text: head,
            head_to,
            open: Some(open),
            close,
            end,
            entries: Vec::new(),
            apart: false,
        });
        at = close.map_or(end, |c| c + 1);
    }
    loose(&mut items, at, source.len());
    let names: Vec<String> = items
        .iter()
        .filter(|item| item.is_rule())
        .map(|item| item.name.clone())
        .collect();
    for item in &mut items {
        if let Some(open) = item.open {
            let settings = settings_for(&item.name);
            item.entries = read_entries(source, open + 1, item.end, settings)
                .into_iter()
                .map(|(from, to)| mend(source, from, to, settings, &names))
                .collect();
        }
    }
    for index in 1..items.len() {
        let gap = &source[items[index - 1].to..items[index].from];
        items[index].apart = gap.matches('\n').count() >= 2
            && gap.split('\n').skip(1).any(|line| line.trim().is_empty());
    }
    items
}

/// One rule, one setting per line. With `blank`, an empty line goes before
/// that entry for the writer to type on.
pub fn print_block(name: &str, entries: &[String], blank: Option<usize>) -> String {
    let mut lines: Vec<String> = entries.iter().map(|text| format!("  {text};")).collect();
    if let Some(blank) = blank {
        lines.insert(blank.min(lines.len()), "  ".to_string());
    }
    let mut out = format!("{name} {{");
    for line in lines {
        out.push('\n');
        out.push_str(&line);
    }
    out.push_str("\n}");
    out
}

pub fn entry_texts(item: &Item) -> Vec<String> {
    item.entries.iter().map(|e| e.text.clone()).collect()
}

/// The whole template in its tidy form: one setting per line, `key: value;`,
/// two-space indent, blank lines between rules kept.
pub fn tidy(source: &str) -> String {
    let mut out = String::new();
    for (index, item) in read(source).iter().enumerate() {
        if index > 0 {
            out.push_str(if item.apart { "\n\n" } else { "\n" });
        }
        if item.is_rule() {
            out.push_str(&print_block(&item.name, &entry_texts(item), None));
        } else {
            out.push_str(&item.text);
        }
    }
    out
}

/// What each part of the text is, for showing it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Token {
    pub from: usize,
    pub to: usize,
    /// `name`, `key`, `value`, or `quote`.
    pub kind: &'static str,
}

pub fn tokens(source: &str, items: &[Item]) -> Vec<Token> {
    let mut found = Vec::new();
    let mut add = |from: usize, to: usize, kind: &'static str| {
        if from < to {
            found.push(Token { from, to, kind });
        }
    };
    for item in items {
        if !item.is_rule() {
            let kind = if is_rule_name(&item.name) {
                "name"
            } else {
                "value"
            };
            add(item.from, item.to, kind);
            continue;
        }
        add(item.from, item.head_to, "name");
        for entry in &item.entries {
            let raw = &source[entry.from..entry.to];
            let word = raw.find(|c: char| !is_name_char(c)).unwrap_or(raw.len());
            add(entry.from, entry.from + word, "key");
            let mut at = if entry.key.is_empty() {
                entry.from + word
            } else {
                entry.value_from
            };
            let value_start = at;
            let value = &source[value_start..entry.to];
            let mut index = 0;
            while index < value.len() {
                let ch = value[index..].chars().next().unwrap_or(' ');
                if ch == '"' || ch == '\'' {
                    let start = value_start + index;
                    let close = value[index + 1..]
                        .find(ch)
                        .map_or(value.len(), |i| index + 2 + i);
                    add(at, start, "value");
                    add(start, value_start + close, "quote");
                    at = value_start + close;
                    index = close;
                } else {
                    index += ch.len_utf8();
                }
            }
            add(at, entry.to, "value");
        }
    }
    found
}
