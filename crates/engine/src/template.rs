//! Strict template parser and compiler.
//!
//! A template is a sequence of CSS-like rule blocks. Style rules name paragraph
//! roles and inherit unset properties from the required `Body` rule (one level
//! only). `Page` rules configure paper size and orientation. `next` and
//! `marker` control paragraph transitions and derived auto-numbering.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::document::TemplateContext;
use crate::error::{EngineError, Span};
use crate::flow::Keep;
use crate::markers::{counter_parent, digit_path, outer_path, parse_marker};
use crate::pages::{Folio, FolioPosition, Orientation, PageRule, PageSetup, PaperSize};
use crate::table_style::{normalize_table_property, TableStyle};

/// The 17 style properties that may appear on a style rule.
pub const STYLE_PROPERTIES: [&str; 17] = [
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "letter-spacing",
    "word-spacing",
    "color",
    "text-align",
    "text-indent",
    "text-transform",
    "text-decoration",
    "padding-top",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "font-variant-numeric",
];

/// All 20 template properties, including `next`, `marker` and `keep`.
pub const TEMPLATE_PROPERTIES: [&str; 20] = [
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "letter-spacing",
    "word-spacing",
    "color",
    "text-align",
    "text-indent",
    "text-transform",
    "text-decoration",
    "padding-top",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "font-variant-numeric",
    "next",
    "marker",
    "keep",
];

/// Default starter template: A4 portrait, a named Landscape page, and the
/// standard prose roles.
pub const DEFAULT_TEMPLATE: &str = r#"Page {
  size: A4;
  orientation: portrait;
}
Page Landscape {
  orientation: landscape;
}
Title {
  font-family: "Source Serif 4", serif;
  font-size: 32pt;
  font-weight: 600;
  line-height: 1.12;
  letter-spacing: -0.025em;
  padding-bottom: 18pt;
  next: Body;
}
Heading {
  font-family: "Source Sans 3", sans-serif;
  font-size: 19pt;
  font-weight: 600;
  line-height: 1.25;
  letter-spacing: -0.025em;
  padding-top: 14pt;
  next: Body;
}
Subheading {
  font-family: "Source Sans 3", sans-serif;
  font-size: 13pt;
  font-weight: 600;
  padding-top: 8pt;
  next: Body;
}
Body {
  font-family: "Source Serif 4", serif;
  font-size: 13pt;
  line-height: 1.55;
  padding-bottom: 8pt;
  color: #292b29;
}
Note {
  font-style: italic;
  color: #505f5b;
  padding-left: 18pt;
  next: Body;
}
Caption {
  font-family: "Source Sans 3", sans-serif;
  font-size: 10pt;
  color: #646961;
  next: Body;
}
Table {
  font-family: "Source Sans 3", sans-serif;
  font-size: 10pt;
  font-variant-numeric: lining-nums tabular-nums;
  rule-top: 1pt #4b5563;
  rule-header: 0.5pt #4b5563;
  rule-bottom: 1pt #4b5563;
  rule-rows: 0.25pt #d1d5db;
  continued: "(continued)";
}
"#;

/// A compiled template: ordered style rules and page setup.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    /// Style rules in template order.
    pub styles: Vec<StyleRule>,
    /// Page rules (`Page`, `Page <Name>`, `Page <N>`).
    pub page: PageSetup,
    /// The `Table` rule, if the template has one.
    pub table: Option<TableStyle>,
    style_index: HashMap<String, usize>,
}

/// One compiled style rule.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRule {
    /// Rule name (paragraph role).
    pub name: String,
    /// Properties explicitly written on this rule.
    pub props: BTreeMap<String, String>,
    /// Properties after single-level inheritance from `Body`.
    pub resolved: BTreeMap<String, String>,
    /// Role used for the next paragraph after Enter; defaults to `name`.
    pub next: String,
    /// First marker string, e.g. `"1."` or `"Table 1:"`, if any.
    pub marker: Option<String>,
    /// Style this rule's counter counts within, if linked.
    pub within: Option<String>,
    /// How paragraphs of this style hold on to their neighbours across a page
    /// break: written with `keep`, otherwise inferred by [`default_keep`].
    pub keep: Keep,
    /// Byte span of the rule block in the template source.
    pub span: Span,
}

impl StyleRule {
    /// A resolved property value (own or inherited from `Body`).
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.resolved.get(key).map(String::as_str)
    }

    /// A property value explicitly set on this rule.
    pub fn own_prop(&self, key: &str) -> Option<&str> {
        self.props.get(key).map(String::as_str)
    }
}

impl Template {
    /// Parse and compile template source.
    pub fn parse(source: &str) -> Result<Self, EngineError> {
        parse(source)
    }

    /// Look up a style rule by role name.
    pub fn style(&self, name: &str) -> Option<&StyleRule> {
        self.style_index.get(name).map(|&index| &self.styles[index])
    }

    /// Template-order index of a style rule.
    pub fn style_position(&self, name: &str) -> Option<usize> {
        self.style_index.get(name).copied()
    }

    /// Style names in template order.
    pub fn style_names(&self) -> impl Iterator<Item = &str> {
        self.styles.iter().map(|style| style.name.as_str())
    }

    /// Whether `role` names a style rule in this template.
    pub fn has_role(&self, role: &str) -> bool {
        self.style_index.contains_key(role)
    }

    /// Whether `page` names a known named page.
    pub fn has_named_page(&self, page: &str) -> bool {
        self.page.has_named_page(page)
    }

    /// Every table setting with its value (the `Table` rule over defaults).
    pub fn table_settings(&self) -> BTreeMap<String, String> {
        crate::table_style::resolved(self.table.as_ref())
    }
}

impl TemplateContext for Template {
    fn has_role(&self, role: &str) -> bool {
        self.style_index.contains_key(role)
    }

    fn has_named_page(&self, page: &str) -> bool {
        self.page.has_named_page(page)
    }
}

/// Parse and compile template source.
pub fn parse(source: &str) -> Result<Template, EngineError> {
    Parser::new(source).parse()
}

fn template_error(message: impl Into<String>, span: Span) -> EngineError {
    EngineError::Template {
        message: message.into(),
        span,
    }
}

fn preview(text: &str) -> String {
    text.chars().take(20).collect()
}

fn is_rule_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn has_forbidden(value: &str) -> bool {
    value.contains(['{', '}', '!']) || value.to_ascii_lowercase().contains("var(")
}

fn check_error(name: &str, entry: &str, span: Span) -> EngineError {
    template_error(format!("{name} — check “{entry}”."), span)
}

enum Header {
    Style(String),
    Page(Option<String>),
    Table,
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
    styles: Vec<StyleRule>,
    style_index: HashMap<String, usize>,
    page: PageSetup,
    table: Option<TableStyle>,
    defined_pages: HashSet<String>,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            styles: Vec::new(),
            style_index: HashMap::new(),
            page: PageSetup::default(),
            table: None,
            defined_pages: HashSet::new(),
        }
    }

    fn parse(mut self) -> Result<Template, EngineError> {
        loop {
            let rest = &self.source[self.pos..];
            let trimmed = rest.trim_start();
            let start = self.pos + (rest.len() - trimmed.len());
            if start >= self.source.len() {
                break;
            }
            let after = &self.source[start..];
            let Some(open_rel) = after.find('{') else {
                return Err(template_error(
                    format!("expected a named block near “{}”.", preview(after)),
                    Span::new(start, self.source.len()),
                ));
            };
            let open = start + open_rel;
            let header = self.source[start..open].trim();
            if header.is_empty() || header.contains('}') {
                return Err(template_error(
                    format!("expected a named block near “{}”.", preview(after)),
                    Span::new(start, open),
                ));
            }
            let header_span = Span::new(start, open);
            let kind = parse_header(header, header_span)?;

            let body_start = open + 1;
            let Some(close_rel) = self.source[body_start..].find('}') else {
                return Err(template_error(
                    format!("expected '}}' to close {header}."),
                    Span::new(start, self.source.len()),
                ));
            };
            let close = body_start + close_rel;
            if let Some(nested_rel) = self.source[body_start..close].find('{') {
                let nested = body_start + nested_rel;
                return Err(template_error(
                    "unexpected '{' inside rule body.",
                    Span::new(nested, nested + 1),
                ));
            }
            let rule_span = Span::new(start, close + 1);
            let body = &self.source[body_start..close];
            match kind {
                Header::Style(name) => self.parse_style(&name, body, body_start, rule_span)?,
                Header::Page(id) => {
                    self.parse_page(header, id.as_deref(), body, body_start, rule_span)?
                }
                Header::Table => self.parse_table(body, body_start, rule_span)?,
            }
            self.pos = close + 1;
        }

        self.finish()
    }

    fn parse_page(
        &mut self,
        header: &str,
        id: Option<&str>,
        body: &str,
        body_start: usize,
        rule_span: Span,
    ) -> Result<(), EngineError> {
        enum Target {
            Default,
            Numbered(u32),
            Named(String),
        }
        let target = match id {
            None => Target::Default,
            Some(id) if id.chars().all(|c| c.is_ascii_digit()) => {
                let number = id
                    .parse::<u32>()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or_else(|| template_error("Pages are numbered from 1.", rule_span))?;
                Target::Numbered(number)
            }
            Some(name) => Target::Named(name.to_string()),
        };
        let key = match &target {
            Target::Default => "default".to_string(),
            Target::Numbered(number) => format!("num:{number}"),
            Target::Named(name) => format!("name:{name}"),
        };
        if !self.defined_pages.insert(key) {
            return Err(template_error(
                format!("Duplicate rule {header}."),
                rule_span,
            ));
        }

        let mut rule = PageRule::default();
        for (entry, entry_span) in entries(body, body_start) {
            let Some(colon) = entry.find(':') else {
                return Err(check_error(header, entry, entry_span));
            };
            if colon == 0 {
                return Err(check_error(header, entry, entry_span));
            }
            let key = entry[..colon].trim();
            let value = entry[colon + 1..].trim();
            if value.is_empty() || has_forbidden(value) {
                return Err(check_error(header, entry, entry_span));
            }
            match key {
                "size" => match PaperSize::parse(value) {
                    Some(size) => rule.size = Some(size),
                    None => return Err(check_error(header, entry, entry_span)),
                },
                "orientation" => match Orientation::parse(value) {
                    Some(orientation) => rule.orientation = Some(orientation),
                    None => return Err(check_error(header, entry, entry_span)),
                },
                "folio" => match Folio::parse(value) {
                    Ok(folio) => rule.folio = Some(folio),
                    Err(reason) => {
                        return Err(template_error(format!("{header} — {reason}"), entry_span));
                    }
                },
                "folio-position" => match FolioPosition::parse(value) {
                    Some(position) => rule.folio_position = Some(position),
                    None => return Err(check_error(header, entry, entry_span)),
                },
                _ => return Err(check_error(header, entry, entry_span)),
            }
        }

        match target {
            Target::Default => self.page.all = self.page.all.clone().merged(rule),
            Target::Numbered(number) => {
                self.page.numbered.insert(number, rule);
            }
            Target::Named(name) => self.page.merge_named(&name, rule),
        }
        Ok(())
    }

    fn parse_table(
        &mut self,
        body: &str,
        body_start: usize,
        rule_span: Span,
    ) -> Result<(), EngineError> {
        if self.table.is_some() {
            return Err(template_error("Duplicate rule Table.", rule_span));
        }
        let mut props = BTreeMap::new();
        for (entry, entry_span) in entries(body, body_start) {
            let Some(colon) = entry.find(':').filter(|&colon| colon > 0) else {
                return Err(check_error("Table", entry, entry_span));
            };
            let key = entry[..colon].trim();
            let value = entry[colon + 1..].trim();
            if value.is_empty() || has_forbidden(value) {
                return Err(check_error("Table", entry, entry_span));
            }
            if props.contains_key(key) {
                return Err(template_error(
                    format!("Table — “{key}” is set twice."),
                    entry_span,
                ));
            }
            match normalize_table_property(key, value) {
                Ok(normalized) => {
                    props.insert(key.to_string(), normalized);
                }
                Err(reason) => {
                    return Err(template_error(
                        format!("Table — check “{entry}”: {reason}."),
                        entry_span,
                    ));
                }
            }
        }
        self.table = Some(TableStyle {
            props,
            span: rule_span,
        });
        Ok(())
    }

    fn parse_style(
        &mut self,
        name: &str,
        body: &str,
        body_start: usize,
        rule_span: Span,
    ) -> Result<(), EngineError> {
        if self.style_index.contains_key(name) {
            return Err(template_error(
                format!("Duplicate style {name}."),
                rule_span,
            ));
        }

        let mut props = BTreeMap::new();
        let mut next = None;
        let mut marker = None;
        let mut keep = None;

        for (entry, entry_span) in entries(body, body_start) {
            let Some(colon) = entry.find(':') else {
                return Err(check_error(name, entry, entry_span));
            };
            if colon == 0 {
                return Err(check_error(name, entry, entry_span));
            }
            let key = entry[..colon].trim();
            let value = entry[colon + 1..].trim();
            if key.is_empty() || value.is_empty() || has_forbidden(value) {
                return Err(check_error(name, entry, entry_span));
            }
            match key {
                "next" => {
                    if !is_rule_name(value) {
                        return Err(check_error(name, entry, entry_span));
                    }
                    next = Some(value.to_string());
                }
                "keep" => match Keep::parse(value) {
                    Ok(parsed) => keep = Some(parsed),
                    Err(reason) => {
                        return Err(template_error(
                            format!("{name} — check “{entry}”: {reason}."),
                            entry_span,
                        ));
                    }
                },
                "marker" => match parse_marker(value) {
                    Ok(parsed) => marker = Some(parsed),
                    Err(reason) => {
                        return Err(template_error(format!("{name} — {reason}"), entry_span));
                    }
                },
                _ if STYLE_PROPERTIES.contains(&key) => match normalize_property(key, value) {
                    Ok(normalized) => {
                        props.insert(key.to_string(), normalized);
                    }
                    Err(reason) => {
                        return Err(template_error(
                            format!("{name} — check “{entry}”: {reason}."),
                            entry_span,
                        ));
                    }
                },
                _ => return Err(check_error(name, entry, entry_span)),
            }
        }

        let index = self.styles.len();
        self.style_index.insert(name.to_string(), index);
        let keep = keep.unwrap_or_else(|| default_keep(name, marker.as_deref()));
        self.styles.push(StyleRule {
            name: name.to_string(),
            props,
            resolved: BTreeMap::new(),
            next: next.unwrap_or_else(|| name.to_string()),
            marker,
            within: None,
            keep,
            span: rule_span,
        });
        Ok(())
    }

    fn finish(mut self) -> Result<Template, EngineError> {
        let Some(body_index) = self.style_index.get("Body").copied() else {
            return Err(template_error(
                "Include a Body rule.",
                Span::new(self.source.len(), self.source.len()),
            ));
        };
        let body_props = self.styles[body_index].props.clone();

        for style in &mut self.styles {
            let mut resolved = body_props.clone();
            for (key, value) in &style.props {
                resolved.insert(key.clone(), value.clone());
            }
            style.resolved = resolved;
        }

        for style in &self.styles {
            if !self.style_index.contains_key(&style.next) {
                return Err(template_error(
                    format!("{} refers to missing style {}.", style.name, style.next),
                    style.span,
                ));
            }
        }

        let markers: Vec<Option<String>> = self
            .styles
            .iter()
            .map(|style| style.marker.clone())
            .collect();
        let borrowed: Vec<Option<&str>> = markers.iter().map(Option::as_deref).collect();
        for index in 0..self.styles.len() {
            let Some(marker) = borrowed[index] else {
                continue;
            };
            let Some(path) = digit_path(marker) else {
                continue;
            };
            let Some(outer) = outer_path(path) else {
                continue;
            };
            match counter_parent(&borrowed, index) {
                Some(parent) => {
                    let parent_name = self.styles[parent].name.clone();
                    self.styles[index].within = Some(parent_name);
                }
                None => {
                    return Err(template_error(
                        format!(
                            "{} needs another style with the marker “{outer}”.",
                            self.styles[index].name
                        ),
                        self.styles[index].span,
                    ));
                }
            }
        }

        Ok(Template {
            styles: self.styles,
            page: self.page,
            table: self.table,
            style_index: self.style_index,
        })
    }
}

/// The keep a style gets when its rule does not write one.
///
/// Headings (`Heading`, `Heading2`, `Subheading`, `SectionHeading`, `Title`,
/// `Subtitle`) keep with the next paragraph and are never split, like Word's
/// built-in heading styles. Table captions (`TableCaption`, or a marker that
/// starts with `Table`) keep with the table below; figure captions
/// (`FigureCaption`, or a marker that starts with `Figure`/`Fig.`) keep with
/// the figure above. Everything else keeps nothing.
pub fn default_keep(name: &str, marker: Option<&str>) -> Keep {
    let lower = name.to_ascii_lowercase();
    let label = marker
        .map(|marker| marker.trim_start().to_ascii_lowercase())
        .unwrap_or_default();
    let heading = lower.starts_with("heading")
        || lower.starts_with("subheading")
        || lower.ends_with("heading")
        || matches!(lower.as_str(), "title" | "subtitle");
    if heading {
        return Keep {
            next: true,
            together: true,
            ..Keep::NONE
        };
    }
    if lower.contains("tablecaption") || label.starts_with("table") {
        return Keep {
            next: true,
            ..Keep::NONE
        };
    }
    if lower.contains("figurecaption") || label.starts_with("figure") || label.starts_with("fig.") {
        return Keep {
            previous: true,
            ..Keep::NONE
        };
    }
    Keep::NONE
}

fn parse_header(header: &str, span: Span) -> Result<Header, EngineError> {
    if header == "Page" {
        return Ok(Header::Page(None));
    }
    if header == "Table" {
        return Ok(Header::Table);
    }
    if header.starts_with("Table") && header[5..].starts_with(char::is_whitespace) {
        return Err(template_error(
            "One Table rule styles every table; write it as Table.",
            span,
        ));
    }
    if let Some(rest) = header.strip_prefix("Page") {
        if rest.starts_with(char::is_whitespace) {
            let id = rest.trim();
            if !is_rule_name(id) {
                return Err(template_error(
                    format!("expected a named block near “{}”.", preview(header)),
                    span,
                ));
            }
            return Ok(Header::Page(Some(id.to_string())));
        }
    }
    if is_rule_name(header) {
        Ok(Header::Style(header.to_string()))
    } else {
        Err(template_error(
            format!("expected a named block near “{}”.", preview(header)),
            span,
        ))
    }
}

/// Iterate non-empty `;`-separated declarations with their byte spans.
fn entries(body: &str, body_start: usize) -> Vec<(&str, Span)> {
    let mut result = Vec::new();
    let mut offset = 0usize;
    for segment in body.split(';') {
        let segment_start = body_start + offset;
        offset += segment.len() + 1;
        let trimmed = segment.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lead = segment.len() - segment.trim_start().len();
        let start = segment_start + lead;
        result.push((trimmed, Span::new(start, start + trimmed.len())));
    }
    result
}

pub(crate) fn normalize_property(key: &str, value: &str) -> Result<String, String> {
    match key {
        "font-family" => Ok(value.to_string()),
        "font-size" => normalize_length(
            value,
            "pt",
            |number| number > 0.0,
            "font-size must be positive",
        ),
        "font-weight" => match value {
            "400" | "600" => Ok(value.to_string()),
            _ => Err("font-weight must be 400 or 600".to_string()),
        },
        "font-style" => normalize_keyword(value, &["italic", "normal"], "font-style"),
        "line-height" => {
            let (number, numeric, unit) = split_number(value)?;
            if !unit.is_empty() {
                return Err("line-height must be unitless".to_string());
            }
            if number <= 0.0 {
                return Err("line-height must be positive".to_string());
            }
            Ok(numeric.to_string())
        }
        "letter-spacing" => normalize_length(
            value,
            "em",
            |_| true,
            "letter-spacing must be a finite number",
        ),
        "word-spacing" => normalize_length(
            value,
            "pt",
            |_| true,
            "word-spacing must be a finite number",
        ),
        "color" => normalize_color(value),
        "text-align" => {
            normalize_keyword(value, &["left", "center", "right", "justify"], "text-align")
        }
        "text-indent" => {
            normalize_length(value, "pt", |_| true, "text-indent must be a finite number")
        }
        "text-transform" => normalize_keyword(
            value,
            &["uppercase", "capitalize", "lowercase", "none"],
            "text-transform",
        ),
        "text-decoration" => normalize_keyword(
            value,
            &["underline", "line-through", "none"],
            "text-decoration",
        ),
        "font-variant-numeric" => normalize_numeric(value),
        "padding-top" | "padding-bottom" | "padding-left" | "padding-right" => normalize_length(
            value,
            "pt",
            |number| number >= 0.0,
            "padding must not be negative",
        ),
        _ => Err("unsupported property".to_string()),
    }
}

/// `normal`, or figure styles that do not contradict each other:
/// `lining-nums` or `oldstyle-nums`, `tabular-nums` or `proportional-nums`,
/// and `slashed-zero`.
fn normalize_numeric(value: &str) -> Result<String, String> {
    const GROUPS: [&[&str]; 3] = [
        &["lining-nums", "oldstyle-nums"],
        &["tabular-nums", "proportional-nums"],
        &["slashed-zero"],
    ];
    let words: Vec<String> = value
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    if words == ["normal"] {
        return Ok("normal".to_string());
    }
    let mut used = [false; 3];
    for word in &words {
        let Some(group) = GROUPS
            .iter()
            .position(|group| group.contains(&word.as_str()))
        else {
            return Err("font-variant-numeric must be normal or lining-nums, oldstyle-nums, tabular-nums, proportional-nums, slashed-zero".to_string());
        };
        if used[group] {
            return Err(format!(
                "font-variant-numeric takes one of {}",
                GROUPS[group].join(" or ")
            ));
        }
        used[group] = true;
    }
    if words.is_empty() {
        return Err("font-variant-numeric needs a value".to_string());
    }
    Ok(words.join(" "))
}

fn normalize_keyword(value: &str, allowed: &[&str], key: &str) -> Result<String, String> {
    let lower = value.to_ascii_lowercase();
    if allowed.contains(&lower.as_str()) {
        Ok(lower)
    } else {
        Err(format!("{key} must be one of {}", allowed.join(", ")))
    }
}

fn normalize_color(value: &str) -> Result<String, String> {
    if let Some(hex) = value.strip_prefix('#') {
        if matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(value.to_string());
        }
        return Err("color must be a hex value or a named color".to_string());
    }
    if !value.is_empty() && value.chars().all(|c| c.is_ascii_alphabetic()) {
        return Ok(value.to_ascii_lowercase());
    }
    Err("color must be a hex value or a named color".to_string())
}

fn normalize_length(
    value: &str,
    default_unit: &str,
    valid: impl Fn(f64) -> bool,
    reason: &str,
) -> Result<String, String> {
    let (number, numeric, unit) = split_number(value)?;
    if !valid(number) {
        return Err(reason.to_string());
    }
    if unit.is_empty() || unit.eq_ignore_ascii_case(default_unit) {
        Ok(format!("{numeric}{default_unit}"))
    } else {
        Err(format!("expected unit {default_unit}"))
    }
}

fn split_number(value: &str) -> Result<(f64, &str, &str), String> {
    let index = value
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-')))
        .unwrap_or(value.len());
    let numeric = &value[..index];
    if numeric.is_empty() {
        return Err("expected a number".to_string());
    }
    let number = numeric
        .parse::<f64>()
        .map_err(|_| "expected a number".to_string())?;
    if !number.is_finite() {
        return Err("number must be finite".to_string());
    }
    let unit = value[index..].trim();
    if unit.chars().any(char::is_whitespace) {
        return Err("unexpected characters after number".to_string());
    }
    Ok((number, numeric, unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(source: &str) -> EngineError {
        Template::parse(source).unwrap_err()
    }

    fn message(source: &str) -> String {
        error(source).to_string()
    }

    #[test]
    fn default_template_compiles_with_expected_roles_and_pages() {
        let template = Template::parse(DEFAULT_TEMPLATE).unwrap();
        let names: Vec<_> = template.style_names().collect();
        assert_eq!(
            names,
            vec!["Title", "Heading", "Subheading", "Body", "Note", "Caption"]
        );
        assert!(template.has_role("Body"));
        assert!(template.has_role("Title"));
        assert!(!template.has_role("Missing"));
        assert!(template.has_named_page("Landscape"));
        assert!(!template.has_named_page("Portrait"));
        assert_eq!(template.page.sheet(0, None).name, "A4portrait");
        assert_eq!(
            template.page.sheet(0, Some("Landscape")).name,
            "A4landscape"
        );
    }

    #[test]
    fn inheritance_is_single_level_from_body() {
        let template = Template::parse(
            r#"
            Body {
              font-family: "Source Serif 4", serif;
              font-size: 13pt;
              line-height: 1.55;
              color: #292b29;
              padding-bottom: 8pt;
            }
            Note {
              font-style: italic;
              color: #505f5b;
              next: Body;
            }
            "#,
        )
        .unwrap();
        let body = template.style("Body").unwrap();
        assert_eq!(body.next, "Body");
        assert_eq!(body.prop("font-size"), Some("13pt"));
        let note = template.style("Note").unwrap();
        assert_eq!(note.next, "Body");
        assert_eq!(note.own_prop("font-style"), Some("italic"));
        assert_eq!(note.prop("font-style"), Some("italic"));
        assert_eq!(note.own_prop("font-size"), None);
        assert_eq!(note.prop("font-size"), Some("13pt"));
        assert_eq!(note.prop("font-family"), Some("\"Source Serif 4\", serif"));
        assert_eq!(note.prop("line-height"), Some("1.55"));
        assert_eq!(note.prop("color"), Some("#505f5b"));
        assert_eq!(note.prop("padding-bottom"), Some("8pt"));
        assert_eq!(note.own_prop("padding-bottom"), None);
    }

    #[test]
    fn next_defaults_to_own_name() {
        let template = Template::parse("Body {} Heading {}").unwrap();
        assert_eq!(template.style("Body").unwrap().next, "Body");
        assert_eq!(template.style("Heading").unwrap().next, "Heading");
    }

    #[test]
    fn body_is_required() {
        let err = error("Title { next: Body; }");
        assert!(matches!(err, EngineError::Template { .. }));
        assert!(err.to_string().contains("Include a Body rule"));
    }

    #[test]
    fn duplicate_style_and_page_rules_are_rejected() {
        assert!(message("Body {} Body {}").contains("Duplicate style Body"));
        assert!(message("Body {} Page {} Page {}").contains("Duplicate rule Page"));
        assert!(message("Body {} Page Wide {} Page Wide {}").contains("Duplicate rule Page Wide"));
        assert!(message("Body {} Page 3 {} Page 3 {}").contains("Duplicate rule Page 3"));
        assert!(message("Body {} Page 0 {}").contains("Pages are numbered from 1"));
    }

    #[test]
    fn page_landscape_merges_with_builtin_default() {
        let template =
            Template::parse("Body {} Page { size: A5; } Page Landscape { size: Letter; }").unwrap();
        let sheet = template.page.sheet(0, Some("Landscape"));
        assert_eq!(sheet.name, "Letterlandscape");
        assert_eq!(template.page.sheet(0, None).name, "A5portrait");
    }

    #[test]
    fn page_rules_accept_size_and_orientation_case_insensitively() {
        let template = Template::parse(
            "Body {} Page { size: a3; orientation: Portrait; } Page 3 { orientation: Landscape; }",
        )
        .unwrap();
        assert_eq!(template.page.sheet(0, None).name, "A3portrait");
        assert_eq!(template.page.sheet(2, None).name, "A3landscape");
    }

    #[test]
    fn page_rules_reject_unknown_properties_and_values() {
        for bad in [
            "Page { margin: 1mm; }",
            "Page { folio: 1; }",
            "Page { folio: \"2\"; }",
            "Page { folio: \"1 1 1\"; }",
            "Page { folio-position: middle; }",
            "Page { size: A9; }",
            "Page { orientation: sideways; }",
            "Page { size: ; }",
            "Page Wide { size: A4; margin: 1mm; }",
        ] {
            let source = format!("Body {{}} {bad}");
            let err = Template::parse(&source).unwrap_err();
            assert!(matches!(err, EngineError::Template { .. }), "{bad}: {err}");
        }
    }

    #[test]
    fn page_rules_take_a_folio_and_its_position() {
        let template = Template::parse(
            "Body {} Page { folio: \"Page 1 of 1\"; folio-position: Bottom-Right; } Page 1 { folio: none; } Page Landscape { folio-position: bottom-left; }",
        )
        .unwrap();
        let all = template.page.all.clone();
        assert_eq!(all.folio, Some(Folio::Text("Page 1 of 1".to_string())));
        assert_eq!(all.folio_position, Some(FolioPosition::BottomRight));
        let cover = template.page.sheet(0, None);
        assert_eq!(cover.folio_text(1, 2), None, "Page 1 suppresses the folio");
        assert_eq!(cover.folio_position, FolioPosition::BottomRight);
        let second = template.page.sheet(1, None);
        assert_eq!(second.folio_text(2, 2).as_deref(), Some("Page 2 of 2"));
        let landscape = template.page.sheet(1, Some("Landscape"));
        assert_eq!(landscape.folio_position, FolioPosition::BottomLeft);
        assert_eq!(landscape.folio_text(2, 2).as_deref(), Some("Page 2 of 2"));
    }

    #[test]
    fn rule_names_are_validated() {
        for bad in ["Bad Name {}", "Bad.Name {}", "Page 3 extra {}", "{}"] {
            let source = format!("Body {{}} {bad}");
            assert!(Template::parse(&source).is_err(), "{bad}");
        }
        // Names starting with "Page" but without a space are style rules.
        let template = Template::parse("Body {} PageX {}").unwrap();
        assert!(template.has_role("PageX"));
        assert!(template.style("PageX").is_some());
    }

    #[test]
    fn malformed_blocks_are_rejected() {
        assert!(message("Body { font-size: 12pt;").contains("expected '}'"));
        assert!(message("Body {} garbage").contains("expected a named block"));
        assert!(message("Body { font-size: { 12pt; } }").contains("unexpected '{'"));
        assert!(message("Body { font-size 12pt; }").contains("check"));
        assert!(message("Body { : 12pt; }").contains("check"));
        assert!(message("Body { font-size: ; }").contains("check"));
    }

    #[test]
    fn unknown_properties_are_rejected() {
        let err = error("Body { colro: red; }");
        assert!(err.to_string().contains("colro"));
        assert!(err.to_string().contains("check"));
        assert!(error("Body { extends: Body; }")
            .to_string()
            .contains("extends"));
    }

    #[test]
    fn forbidden_value_characters_are_rejected() {
        for bad in [
            "Body { color: {red}; }",
            "Body { color: red; } Body2 { color: red } }",
            "Body { font-family: \"A!B\"; }",
            "Body { color: var(--ink); }",
            "Body { color: VAR(--ink); }",
            "Body { color: VaR( --ink ); }",
        ] {
            assert!(Template::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn property_values_are_validated_and_normalized() {
        let template = Template::parse(
            r#"
            Body {
              font-size: 13;
              font-weight: 600;
              font-style: Italic;
              line-height: 1.5;
              letter-spacing: -0.025;
              word-spacing: 2;
              color: #292B29;
              text-align: Justify;
              text-indent: -12;
              text-transform: uppercase;
              text-decoration: underline;
              padding-top: 14;
              padding-bottom: 8pt;
              padding-left: 0;
              padding-right: 18pt;
            }
            "#,
        )
        .unwrap();
        let body = template.style("Body").unwrap();
        assert_eq!(body.prop("font-size"), Some("13pt"));
        assert_eq!(body.prop("font-weight"), Some("600"));
        assert_eq!(body.prop("font-style"), Some("italic"));
        assert_eq!(body.prop("line-height"), Some("1.5"));
        assert_eq!(body.prop("letter-spacing"), Some("-0.025em"));
        assert_eq!(body.prop("word-spacing"), Some("2pt"));
        assert_eq!(body.prop("color"), Some("#292B29"));
        assert_eq!(body.prop("text-align"), Some("justify"));
        assert_eq!(body.prop("text-indent"), Some("-12pt"));
        assert_eq!(body.prop("text-transform"), Some("uppercase"));
        assert_eq!(body.prop("text-decoration"), Some("underline"));
        assert_eq!(body.prop("padding-top"), Some("14pt"));
        assert_eq!(body.prop("padding-bottom"), Some("8pt"));
        assert_eq!(body.prop("padding-left"), Some("0pt"));
        assert_eq!(body.prop("padding-right"), Some("18pt"));
    }

    #[test]
    fn invalid_property_values_are_rejected() {
        for bad in [
            "font-size: 0;",
            "font-size: -2pt;",
            "font-size: large;",
            "font-size: 12px;",
            "font-weight: 500;",
            "font-weight: bold;",
            "font-style: oblique;",
            "line-height: 1.5pt;",
            "line-height: 0;",
            "letter-spacing: 2pt;",
            "word-spacing: 2em;",
            "color: #12;",
            "color: #gggggg;",
            "color: rgb(0, 0, 0);",
            "text-align: middle;",
            "text-transform: smallcaps;",
            "text-decoration: blink;",
            "padding-top: -1pt;",
        ] {
            let source = format!("Body {{ {bad} }}");
            assert!(Template::parse(&source).is_err(), "{bad}");
        }
    }

    #[test]
    fn named_colors_are_accepted() {
        let template = Template::parse("Body { color: RebeccaPurple; }").unwrap();
        assert_eq!(
            template.style("Body").unwrap().prop("color"),
            Some("rebeccapurple")
        );
    }

    #[test]
    fn next_must_reference_an_existing_style() {
        let err = error("Body { next: Missing; }");
        assert!(err.to_string().contains("missing style Missing"));
        let err = error("Body {} Title { next: \"Body\"; }");
        assert!(matches!(err, EngineError::Template { .. }));
        // Forward references are allowed.
        let template = Template::parse("Body {} Title { next: Note; } Note {}").unwrap();
        assert_eq!(template.style("Title").unwrap().next, "Note");
    }

    #[test]
    fn template_errors_carry_useful_spans() {
        let source = "Body { font-size: 12pt; }\nTitle { font-weight: 500; }";
        let err = Template::parse(source).unwrap_err();
        let EngineError::Template { message, span } = err else {
            panic!("expected template error");
        };
        assert!(message.contains("Title"));
        assert!(message.contains("font-weight"));
        let offending = &source[span.start..span.end];
        assert_eq_trimmed(offending, "font-weight: 500");
    }

    fn assert_eq_trimmed(actual: &str, expected: &str) {
        assert_eq!(actual, expected);
    }

    #[test]
    fn markers_are_parsed_and_linked_to_outer_style() {
        let template = Template::parse(
            r#"
            Body {}
            Chapter { marker: "1."; }
            Section { marker: "1.1."; }
            Clause { marker: '1.1.1.'; }
            TableCap { marker: "Table 1:"; }
            Bullet { marker: "•"; }
            "#,
        )
        .unwrap();
        assert_eq!(
            template.style("Chapter").unwrap().marker.as_deref(),
            Some("1.")
        );
        assert_eq!(template.style("Chapter").unwrap().within, None);
        assert_eq!(
            template.style("Section").unwrap().within.as_deref(),
            Some("Chapter")
        );
        assert_eq!(
            template.style("Clause").unwrap().within.as_deref(),
            Some("Section")
        );
        assert_eq!(
            template.style("TableCap").unwrap().within,
            None,
            "single-level markers count independently"
        );
        assert_eq!(
            template.style("Bullet").unwrap().within,
            None,
            "static markers have no hierarchy"
        );
        // Body markers are not inherited by other styles.
        let template = Template::parse("Body { marker: \"•\"; } Other {}").unwrap();
        assert_eq!(template.style("Other").unwrap().marker, None);
    }

    #[test]
    fn marker_hierarchy_requires_outer_style() {
        let err = error("Body {} Section { marker: \"1.1.\"; }");
        assert!(err
            .to_string()
            .contains("needs another style with the marker “1”"));
        let err = error("Body {} Section { marker: \"1.1.1.\"; }");
        assert!(err
            .to_string()
            .contains("needs another style with the marker “1.1”"));
    }

    #[test]
    fn marker_parent_prefers_same_prefix_over_template_order() {
        let template = Template::parse(
            r#"
            Body {}
            Caption { marker: "Table 1:"; }
            Heading { marker: "1."; }
            Sub { marker: "1.1."; }
            TableSub { marker: "Table 1.1:"; }
            "#,
        )
        .unwrap();
        assert_eq!(
            template.style("Sub").unwrap().within.as_deref(),
            Some("Heading")
        );
        assert_eq!(
            template.style("TableSub").unwrap().within.as_deref(),
            Some("Caption")
        );
    }

    #[test]
    fn invalid_markers_are_rejected() {
        for bad in [
            "\"2.\"",
            "\"Table 12\"",
            "\"1.2.\"",
            "\"11.\"",
            "\"\"",
            "1.",
            "'1.\"",
            "\"\"",
        ] {
            let source = format!("Body {{}} Odd {{ marker: {bad}; }}");
            let result = Template::parse(&source);
            assert!(result.is_err(), "marker {bad} should fail");
        }
        // Non-ASCII digits are not marker numbers.
        let template = Template::parse("Body {} Odd { marker: \"١.\"; }").unwrap();
        assert!(template.style("Odd").unwrap().marker.is_some());
    }

    #[test]
    fn style_rules_are_kept_in_template_order() {
        let template = Template::parse("Body {} First {} Second {}").unwrap();
        let names: Vec<_> = template.style_names().collect();
        assert_eq!(names, vec!["Body", "First", "Second"]);
        assert_eq!(template.style_position("Body"), Some(0));
        assert_eq!(template.style_position("First"), Some(1));
        assert_eq!(template.style_position("Second"), Some(2));
        assert_eq!(template.style_position("Missing"), None);
    }

    #[test]
    fn style_property_registry_has_20_entries() {
        assert_eq!(TEMPLATE_PROPERTIES.len(), 20);
        assert_eq!(STYLE_PROPERTIES.len(), 17);
        assert!(TEMPLATE_PROPERTIES.contains(&"next"));
        assert!(TEMPLATE_PROPERTIES.contains(&"marker"));
        assert!(TEMPLATE_PROPERTIES.contains(&"keep"));
    }

    #[test]
    fn table_rule_styles_every_table_and_fills_defaults() {
        let template = Template::parse(
            r#"
            Body { font-variant-numeric: oldstyle-nums proportional-nums; }
            Table {
              font-family: "Source Sans 3", sans-serif;
              font-size: 9.5;
              font-variant-numeric: lining-nums tabular-nums;
              rule-top: 1 #1a1d21;
              rule-rows: none;
              header-fill: none;
              continued: "(cont.)";
            }
            "#,
        )
        .unwrap();
        let table = template.table_settings();
        assert_eq!(table["font-size"], "9.5pt");
        assert_eq!(table["rule-top"], "1pt #1a1d21");
        assert_eq!(table["rule-rows"], "none");
        assert_eq!(
            table["rule-bottom"], "1pt #4b5563",
            "unset rules take the default"
        );
        assert_eq!(table["continued"], "\"(cont.)\"");
        assert_eq!(
            template.style("Body").unwrap().prop("font-variant-numeric"),
            Some("oldstyle-nums proportional-nums")
        );
        assert!(
            !template.has_role("Table"),
            "Table is not a paragraph style"
        );
        // Without a Table rule every table gets the defaults.
        let plain = Template::parse("Body {}").unwrap();
        assert!(plain.table.is_none());
        assert_eq!(plain.table_settings()["numeric-align"], "right");

        assert!(message("Body {} Table {} Table {}").contains("Duplicate rule Table"));
        assert!(message("Body {} Table Wide {}").contains("write it as Table"));
        assert!(message("Body {} Table { marker: \"1.\"; }").contains("unsupported table setting"));
        assert!(message("Body {} Table { rule-top: thick; }").contains("rule-top must be"));
        assert!(message("Body {} Table { width: auto; width: full; }").contains("set twice"));
        assert!(
            message("Body { font-variant-numeric: lining-nums oldstyle-nums; }")
                .contains("takes one of")
        );
        assert!(message("Body { font-variant-numeric: small-caps; }").contains("must be normal"));
    }

    #[test]
    fn keep_is_separate_from_next_and_defaults_by_role() {
        let template = Template::parse(
            r#"
            Body {}
            Heading { next: Body; }
            Heading2 { keep: none; }
            TableCaption { next: Body; }
            Caption { marker: "Table 1:"; }
            FigureCaption {}
            Plate { marker: "Fig. 1"; }
            Point { next: Point; keep: together; }
            Lead { next: Body; }
            "#,
        )
        .unwrap();
        let keep = |name: &str| template.style(name).unwrap().keep;
        let next_together = Keep {
            next: true,
            together: true,
            ..Keep::NONE
        };
        let next = Keep {
            next: true,
            ..Keep::NONE
        };
        let previous = Keep {
            previous: true,
            ..Keep::NONE
        };
        assert_eq!(keep("Heading"), next_together);
        assert_eq!(keep("Heading2"), Keep::NONE, "written keep wins");
        assert_eq!(keep("TableCaption"), next);
        assert_eq!(keep("Caption"), next, "a Table marker keeps with the table");
        assert_eq!(keep("FigureCaption"), previous);
        assert_eq!(keep("Plate"), previous);
        assert_eq!(
            keep("Point"),
            Keep {
                together: true,
                ..Keep::NONE
            }
        );
        assert_eq!(keep("Lead"), Keep::NONE, "next no longer implies keep");
        assert_eq!(keep("Body"), Keep::NONE);
        // keep is not inherited from Body and is not a CSS property.
        let template = Template::parse("Body { keep: together; } Note {}").unwrap();
        assert_eq!(template.style("Note").unwrap().keep, Keep::NONE);
        assert_eq!(template.style("Body").unwrap().prop("keep"), None);
        assert!(message("Body {} Note { keep: sideways; }").contains("keep must be"));
        assert!(message("Body {} Note { keep: none next; }").contains("cannot be combined"));
    }

    #[test]
    fn compiled_template_validates_documents() {
        use crate::document::{Block, Document, Paragraph};

        let template = Template::parse(DEFAULT_TEMPLATE).unwrap();
        let doc = Document::new(
            DEFAULT_TEMPLATE,
            vec![
                Block::Paragraph(Paragraph {
                    id: "p1".to_string(),
                    role: "Title".to_string(),
                    text: "Water Supply Proposal".to_string(),
                    page: None,
                }),
                Block::Paragraph(Paragraph {
                    id: "p2".to_string(),
                    role: "Body".to_string(),
                    text: "Prepared for...".to_string(),
                    page: Some("Landscape".to_string()),
                }),
            ],
            vec![],
        );
        doc.validate(&template).unwrap();

        let mut bad = doc.clone();
        bad.blocks[0] = Block::Paragraph(Paragraph {
            id: "p1".to_string(),
            role: "Missing".to_string(),
            text: "x".to_string(),
            page: None,
        });
        // Unknown role names are kept as labels and fall back to Body.
        bad.validate(&template).unwrap();
    }
}
