//! Named paragraph styles: one per template role, with the resolved
//! typography of the web editor translated to Word paragraph and run
//! properties. Every paragraph in the export references its role's style;
//! inline marks become direct run formatting on top of it.

use std::collections::BTreeSet;

use super::fonts::FontFace;
use super::props::{self, Family};
use super::xml::escape;
use crate::flow::Keep;
use crate::template::{StyleRule, Template};

/// The export context shared by every part builder.
pub(crate) struct Ctx<'a> {
    pub template: &'a Template,
    /// Provided faces keyed by (family, bold, italic).
    pub faces: std::collections::HashMap<(String, bool, bool), &'a FontFace>,
    /// Fidelity warnings, deduplicated, in order.
    pub warnings: BTreeSet<String>,
}

impl<'a> Ctx<'a> {
    /// Whether a semibold-style face exists for `family` (the
    /// `<family> Semibold` convention of the bundled Source faces).
    pub(crate) fn semibold_family(&self, family: &str) -> Option<String> {
        let semibold = format!("{family} Semibold");
        self.faces
            .contains_key(&(semibold.clone(), false, false))
            .then_some(semibold)
    }

    pub(crate) fn warn(&mut self, message: impl Into<String>) {
        self.warnings.insert(message.into());
    }
}

/// OpenType numeral selectors (Office 2010+ run-property extensions).
#[derive(Debug, Clone, Default)]
pub(crate) struct Numerals {
    form: Option<&'static str>,
    spacing: Option<&'static str>,
}

impl Numerals {
    pub fn from_css(value: Option<&str>) -> Self {
        let mut numerals = Self::default();
        for part in value.unwrap_or_default().split_whitespace() {
            match part {
                "lining-nums" => numerals.form = Some("lining"),
                "oldstyle-nums" => numerals.form = Some("oldStyle"),
                "proportional-nums" => numerals.spacing = Some("proportional"),
                "tabular-nums" => numerals.spacing = Some("tabular"),
                _ => {}
            }
        }
        numerals
    }
}

/// A role's resolved properties, in Word's units.
#[derive(Debug, Clone)]
pub(crate) struct RoleStyle {
    pub role: String,
    /// The template's `next` role (Word's `w:next`).
    pub next: String,
    /// Family for regular-weight runs.
    pub family: String,
    /// Generic CSS family the template fell back through.
    pub generic: Option<&'static str>,
    /// Family for weight-600 runs (bold marks included) when a semibold
    /// face exists.
    pub semibold: Option<String>,
    /// The role's own weight is ≥ 600.
    pub weight_600: bool,
    /// Weight ≥ 600 with no semibold face: Word's faux bold.
    pub faux_bold: bool,
    pub size_pt: f64,
    pub italic: bool,
    pub caps: bool,
    pub strike: bool,
    pub underline: bool,
    pub color: Option<String>,
    /// Exact line spacing in twips, or `None` for Word's automatic leading.
    pub line: Option<i64>,
    pub letter_spacing: Option<i64>,
    pub numerals: Numerals,
    pub before: i64,
    pub after: i64,
    pub left: i64,
    pub right: i64,
    /// text-indent: positive `w:firstLine`, negative `w:hanging`.
    pub indent: i64,
    pub jc: Option<&'static str>,
    pub keep: Keep,
}

impl RoleStyle {
    /// The Word family a bold run of this role uses.
    pub(crate) fn bold_family(&self) -> Option<&str> {
        self.semibold.as_deref()
    }
}

/// Resolve one template rule into Word units, noting what cannot translate.
pub(crate) fn role_style(ctx: &mut Ctx, rule: &StyleRule) -> RoleStyle {
    let prop = |key: &str| rule.prop(key);

    let family = prop("font-family").map(props::family).unwrap_or_else(|| {
        ctx.warn(format!(
            "{} has no font-family; the export falls back to Times New Roman",
            rule.name
        ));
        Family {
            name: "Times New Roman".to_string(),
            generic: Some("serif"),
        }
    });
    let size_pt = prop("font-size").and_then(props::pt).unwrap_or(12.0);
    let weight_600 = prop("font-weight")
        .map(|value| value == "600")
        .unwrap_or(false);
    // Resolved for the family regardless of the role's own weight: bold
    // marks on a regular role also render as the semibold face in the app.
    let semibold = ctx.semibold_family(&family.name);
    let faux_bold = weight_600 && semibold.is_none();

    if faux_bold {
        ctx.warn(format!(
            "{} uses weight 600 but no \"{} Semibold\" font was provided; Word will show faux bold",
            rule.name, family.name
        ));
    }

    let line = prop("line-height")
        .and_then(props::em)
        .map(|factor| props::pt_to_twips(size_pt * factor));
    if line.is_none() {
        ctx.warn(format!(
            "{} has no line-height; Word will use its automatic leading",
            rule.name
        ));
    }

    let color = prop("color").map(|value| match props::color(value) {
        Some(hex)
            if value
                .strip_prefix('#')
                .map(|h| h.len() == 8)
                .unwrap_or(false) =>
        {
            ctx.warn(format!(
                "{}'s colour {value} has an alpha channel, which Word ignores",
                rule.name
            ));
            Some(hex)
        }
        other => other,
    });
    if let (Some(value), None) = (prop("color"), &color) {
        ctx.warn(format!(
            "{}'s colour {value} is not one Word can name; text falls back to the default colour",
            rule.name
        ));
    }

    if let Some(value) = prop("word-spacing") {
        ctx.warn(format!(
            "{}'s word-spacing ({value}) has no Word equivalent and is dropped",
            rule.name
        ));
    }
    let caps = prop("text-transform") == Some("uppercase");
    if matches!(
        prop("text-transform"),
        Some("capitalize") | Some("lowercase")
    ) {
        let value = prop("text-transform").unwrap();
        ctx.warn(format!(
            "{}'s text-transform ({value}) has no Word equivalent and is dropped",
            rule.name
        ));
    }

    let indent = prop("text-indent")
        .and_then(props::pt)
        .map(props::pt_to_twips);
    let letter_spacing = prop("letter-spacing")
        .and_then(props::em)
        .map(|ems| props::pt_to_twips(size_pt * ems));

    RoleStyle {
        role: rule.name.clone(),
        next: rule.next.clone(),
        family: family.name,
        generic: family.generic,
        semibold,
        weight_600,
        faux_bold,
        size_pt,
        italic: prop("font-style") == Some("italic"),
        caps,
        strike: prop("text-decoration") == Some("line-through"),
        underline: prop("text-decoration") == Some("underline"),
        color: color.flatten(),
        line,
        letter_spacing: letter_spacing.filter(|twips| *twips != 0),
        numerals: Numerals::from_css(prop("font-variant-numeric")),
        before: prop("padding-top")
            .and_then(props::pt)
            .map(props::pt_to_twips)
            .unwrap_or(0),
        after: prop("padding-bottom")
            .and_then(props::pt)
            .map(props::pt_to_twips)
            .unwrap_or(0),
        left: prop("padding-left")
            .and_then(props::pt)
            .map(props::pt_to_twips)
            .unwrap_or(0),
        right: prop("padding-right")
            .and_then(props::pt)
            .map(props::pt_to_twips)
            .unwrap_or(0),
        indent: indent.unwrap_or(0),
        jc: match prop("text-align") {
            Some("center") => Some("center"),
            Some("right") => Some("right"),
            Some("justify") => Some("both"),
            _ => None,
        },
        keep: rule.keep,
    }
}

/// All role styles in template order, for `styles.xml`.
pub(crate) fn role_styles(ctx: &mut Ctx) -> Vec<RoleStyle> {
    ctx.template
        .styles
        .iter()
        .map(|rule| role_style(ctx, rule))
        .collect()
}

fn rfonts(family: &str) -> String {
    format!(
        "<w:rFonts w:ascii=\"{}\" w:hAnsi=\"{}\" w:cs=\"{}\"/>",
        escape(family),
        escape(family),
        escape(family)
    )
}

/// The run properties a style or a directly formatted run carries.
/// `bold` selects the semibold family (or faux bold); `italic`, `underline`
/// and `strike` add the corresponding toggles.
pub(crate) fn run_rpr(style: &RoleStyle, bold: bool, italic: bool, underline: bool) -> String {
    let use_semibold = bold && style.bold_family().is_some();
    let family = if use_semibold {
        style.bold_family().unwrap_or("")
    } else {
        style.family.as_str()
    };
    let mut out = String::from(&rfonts(family));
    if bold && !use_semibold {
        out.push_str("<w:b/><w:bCs/>");
    }
    if italic {
        out.push_str("<w:i/><w:iCs/>");
    }
    if style.caps {
        out.push_str("<w:caps/>");
    }
    if style.strike {
        out.push_str("<w:strike/>");
    }
    if let Some(color) = &style.color {
        out.push_str(&format!("<w:color w:val=\"{color}\"/>"));
    }
    if let Some(spacing) = style.letter_spacing {
        out.push_str(&format!("<w:spacing w:val=\"{spacing}\"/>"));
    }
    out.push_str("<w:kern w:val=\"2\"/>");
    let size = (style.size_pt * 2.0).round() as i64; // half-points
    out.push_str(&format!(
        "<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"
    ));
    if underline || style.underline {
        out.push_str("<w:u w:val=\"single\"/>");
    }
    if let Some(form) = style.numerals.form {
        out.push_str(&format!("<w14:numForm w14:val=\"{form}\"/>"));
    }
    if let Some(spacing) = style.numerals.spacing {
        out.push_str(&format!("<w14:numSpacing w14:val=\"{spacing}\"/>"));
    }
    out
}

/// `w:pPr` for a style: keep rules, spacing, indents, alignment. `before`
/// and `after` top up the role's own padding (used to fold table margins
/// into neighbouring paragraphs, as the editor's CSS margins do).
pub(crate) fn style_ppr(style: &RoleStyle, before_extra: i64, after_extra: i64) -> String {
    let mut out = String::new();
    if style.keep.together {
        out.push_str("<w:keepLines/>");
    }
    out.push_str("<w:widowControl/>");
    if style.indent < 0 {
        out.push_str(&format!(
            "<w:tabs><w:tab w:val=\"left\" w:pos=\"{}\"/></w:tabs>",
            style.left
        ));
    }
    let before = style.before + before_extra;
    let after = style.after + after_extra;
    out.push_str(&match style.line {
        Some(line) => format!(
            "<w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"{line}\" w:lineRule=\"exact\"/>"
        ),
        None => format!(
            "<w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"240\" w:lineRule=\"auto\"/>"
        ),
    });
    let mut ind = Vec::new();
    if style.left != 0 {
        ind.push(format!("w:left=\"{}\"", style.left));
    }
    if style.right != 0 {
        ind.push(format!("w:right=\"{}\"", style.right));
    }
    if style.indent < 0 {
        ind.push(format!("w:hanging=\"{}\"", -style.indent));
    } else if style.indent > 0 {
        ind.push(format!("w:firstLine=\"{}\"", style.indent));
    }
    if !ind.is_empty() {
        out.push_str(&format!("<w:ind {}/>", ind.join(" ")));
    }
    out.push_str("<w:contextualSpacing w:val=\"0\"/>");
    if let Some(jc) = style.jc {
        out.push_str(&format!("<w:jc w:val=\"{jc}\"/>"));
    }
    out
}

/// `word/styles.xml`: document defaults, Normal, and one custom style per
/// template role.
pub(crate) fn styles_xml(styles: &[RoleStyle]) -> String {
    let body = styles
        .iter()
        .find(|style| style.role == "Body")
        .unwrap_or(&styles[0]);
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"{}\" {}>",
        super::W_NS, super::NUMERAL_NAMESPACES
    );
    let size = (body.size_pt * 2.0).round() as i64;
    out.push_str(&format!(
        "<w:docDefaults><w:rPrDefault><w:rPr>{}<w:kern w:val=\"2\"/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/><w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>",
        rfonts(&body.family)
    ));
    out.push_str(
        "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>",
    );
    for style in styles {
        let outline = match style.role.as_str() {
            "Heading" | "Chapter" => "<w:outlineLvl w:val=\"0\"/>",
            "Heading2" | "Subheading" => "<w:outlineLvl w:val=\"1\"/>",
            "Heading3" => "<w:outlineLvl w:val=\"2\"/>",
            "Heading4" => "<w:outlineLvl w:val=\"3\"/>",
            "Heading5" => "<w:outlineLvl w:val=\"4\"/>",
            _ => "",
        };
        out.push_str(&format!(
            "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{}\"><w:name w:val=\"{}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"{}\"/><w:qFormat/><w:pPr>{}{}{}</w:pPr><w:rPr>{}</w:rPr></w:style>",
            escape(&style.role),
            escape(&style.role),
            escape(&style.next),
            if style.keep.next { "<w:keepNext/>" } else { "" },
            outline,
            style_ppr(style, 0, 0),
            run_rpr(style, style.weight_600, style.italic, false)
        ));
    }
    out.push_str("</w:styles>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::parse as parse_template;

    /// Parse `source`, resolve its roles, and hand back the warnings the
    /// resolution produced (the template is returned so callers can keep it
    /// alive while inspecting styles).
    fn resolve(source: &str) -> (crate::template::Template, Vec<RoleStyle>, BTreeSet<String>) {
        let template = parse_template(source).unwrap();
        let mut ctx = Ctx {
            template: &template,
            faces: std::collections::HashMap::new(),
            warnings: BTreeSet::new(),
        };
        let styles = role_styles(&mut ctx);
        let warnings = std::mem::take(&mut ctx.warnings);
        (template, styles, warnings)
    }

    fn find<'a>(styles: &'a [RoleStyle], role: &str) -> &'a RoleStyle {
        styles.iter().find(|style| style.role == role).unwrap()
    }

    #[test]
    fn roles_resolve_to_word_units() {
        let (_template, styles, warnings) = resolve(
            r#"
            Body {
              font-family: "Source Serif 4", serif;
              font-size: 11pt;
              line-height: 1.4;
              color: #1a1d21;
              padding-bottom: 6pt;
            }
            Point {
              padding-left: 18pt;
              text-indent: -11pt;
              padding-bottom: 2pt;
              marker: "•";
              next: Point;
            }
            Heading {
              font-family: "Source Sans 3", sans-serif;
              font-size: 15pt;
              font-weight: 600;
              line-height: 1.25;
              padding-top: 18pt;
              padding-bottom: 6pt;
              marker: "1.";
              next: Body;
            }
            "#,
        );
        let body = find(&styles, "Body");
        assert_eq!(body.family, "Source Serif 4");
        assert_eq!(body.size_pt, 11.0);
        assert_eq!(body.line, Some(308)); // 11 × 1.4 pt in twips
        assert_eq!(body.after, 120);
        assert_eq!(body.before, 0);
        assert!(!body.keep.next, "Body does not bind to the next paragraph");

        let point = find(&styles, "Point");
        assert_eq!(point.left, 360);
        assert_eq!(point.indent, -220);
        assert!(
            !point.keep.next,
            "Enter transitions do not affect pagination"
        );

        let heading = find(&styles, "Heading");
        assert_eq!(heading.family, "Source Sans 3");
        assert_eq!(heading.before, 360);
        assert_eq!(heading.after, 120);
        assert_eq!(heading.line, Some(375)); // 15 × 1.25 pt
        assert!(heading.keep.next);
        assert!(
            warnings.iter().any(|w| w.contains("weight 600")),
            "semibold faces were not provided: {warnings:?}"
        );
    }

    #[test]
    fn styles_xml_has_defaults_and_named_role_styles() {
        let (_template, styles, _warnings) = resolve("Body { font-size: 11pt; line-height: 1.4; }");
        let xml = styles_xml(&styles);
        assert!(xml.contains("<w:docDefaults>"));
        assert!(xml.contains("w:styleId=\"Normal\""));
        assert!(xml.contains("w:styleId=\"Body\""));
        assert!(xml.contains("<w:basedOn w:val=\"Normal\"/>"));
        assert!(xml.contains("w:line=\"308\" w:lineRule=\"exact\""));
        assert!(xml.contains("<w:sz w:val=\"22\"/>"));
        assert!(!xml.contains("<w:keepLines/>"));
        assert!(xml.contains("<w:widowControl/>"));
        assert!(xml.contains("<w:contextualSpacing w:val=\"0\"/>"));
    }

    #[test]
    fn enter_transition_and_pagination_keeps_are_independent() {
        let (_, styles, _) = resolve(
            "Body { font-variant-numeric: oldstyle-nums; } Note { next: Body; keep: none; } Heading { next: Body; keep: next together; }",
        );
        let xml = styles_xml(&styles);
        let role = |id| {
            xml.split("<w:style ")
                .find(|part| part.contains(&format!("w:styleId=\"{id}\"")))
                .unwrap()
        };
        let note = role("Note");
        assert!(note.contains("<w:next w:val=\"Body\"/>"));
        assert!(!note.contains("<w:keepNext/>") && !note.contains("<w:keepLines/>"));
        let heading = role("Heading");
        assert!(heading.contains("<w:keepNext/>") && heading.contains("<w:keepLines/>"));
        assert!(xml.contains("xmlns:w14="));
        assert!(role("Body").contains("<w14:numForm w14:val=\"oldStyle\"/>"));
    }

    #[test]
    fn hanging_indent_gets_a_tab_stop_at_the_left_indent() {
        let (_template, styles, _warnings) = resolve(
            "Body {} Reference { padding-left: 22pt; text-indent: -22pt; marker: \"[1]\"; }",
        );
        let reference = find(&styles, "Reference");
        let ppr = style_ppr(reference, 0, 0);
        assert!(ppr.contains("<w:tab w:val=\"left\" w:pos=\"440\"/>"));
        assert!(ppr.contains("w:hanging=\"440\""));
        assert!(ppr.contains("w:left=\"440\""));
    }

    #[test]
    fn semibold_roles_use_the_semibold_family_without_faux_bold() {
        let template = parse_template(
            "Body {} Heading { font-family: \"Source Sans 3\", sans-serif; font-weight: 600; font-size: 15pt; }",
        )
        .unwrap();
        let face = FontFace::regular("Source Sans 3 Semibold", vec![1]);
        let mut ctx = Ctx {
            template: &template,
            faces: std::collections::HashMap::from([(
                ("Source Sans 3 Semibold".to_string(), false, false),
                &face,
            )]),
            warnings: BTreeSet::new(),
        };
        let styles = role_styles(&mut ctx);
        let heading = find(&styles, "Heading");
        assert_eq!(heading.semibold.as_deref(), Some("Source Sans 3 Semibold"));
        let rpr = run_rpr(heading, true, false, false);
        assert!(rpr.contains("w:ascii=\"Source Sans 3 Semibold\""));
        assert!(!rpr.contains("<w:b/>"), "semibold is its own family");
        assert!(
            !ctx.warnings.iter().any(|w| w.contains("faux bold")),
            "no warning when the face is provided"
        );
    }
}
