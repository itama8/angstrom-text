//! Paper sizes, page rules, and 64th-pixel sheet geometry.
//!
//! All lengths are CSS pixels unless noted; paper dimensions are millimetres
//! with the short edge first. Snapping to 64ths of a pixel matches how
//! Chromium rounds layout lengths so errors do not accumulate across pages.

use std::collections::BTreeMap;
use std::fmt;

/// Margin on each side of the sheet, in millimetres.
pub const MARGIN_MM: f64 = 24.0;
/// Gap between pages, in millimetres.
pub const GAP_MM: f64 = 7.0;

/// Supported paper sizes, short edge first (millimetres).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperSize {
    A3,
    A4,
    A5,
    Letter,
    Legal,
}

impl PaperSize {
    /// Canonical size name, e.g. `A4`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::A3 => "A3",
            Self::A4 => "A4",
            Self::A5 => "A5",
            Self::Letter => "Letter",
            Self::Legal => "Legal",
        }
    }

    /// Paper dimensions in millimetres, `[short_edge, long_edge]`.
    pub const fn mm(self) -> [f64; 2] {
        match self {
            Self::A3 => [297.0, 420.0],
            Self::A4 => [210.0, 297.0],
            Self::A5 => [148.0, 210.0],
            Self::Letter => [215.9, 279.4],
            Self::Legal => [215.9, 355.6],
        }
    }

    /// Parse a paper size name case-insensitively.
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "a3" => Some(Self::A3),
            "a4" => Some(Self::A4),
            "a5" => Some(Self::A5),
            "letter" => Some(Self::Letter),
            "legal" => Some(Self::Legal),
            _ => None,
        }
    }
}

/// Sheet orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    /// Lowercase orientation name used in sheet names.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
        }
    }

    /// Parse an orientation name case-insensitively.
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "portrait" => Some(Self::Portrait),
            "landscape" => Some(Self::Landscape),
            _ => None,
        }
    }
}

/// One `Page` rule: only the properties it sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageRule {
    pub size: Option<PaperSize>,
    pub orientation: Option<Orientation>,
}

impl PageRule {
    /// Overlay `other` on top of `self`; unset fields inherit.
    pub fn merged(self, other: Self) -> Self {
        Self {
            size: other.size.or(self.size),
            orientation: other.orientation.or(self.orientation),
        }
    }
}

/// Sheet settings parsed from a template.
///
/// `all` is the default `Page` rule, `numbered` holds `Page <N>` rules keyed
/// by 1-based printed page number, and `named` holds `Page <Name>` rules in
/// template order. `Landscape` always exists by default.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSetup {
    pub all: PageRule,
    pub numbered: BTreeMap<u32, PageRule>,
    pub named: Vec<(String, PageRule)>,
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            all: PageRule::default(),
            numbered: BTreeMap::new(),
            named: vec![(
                "Landscape".to_string(),
                PageRule {
                    size: None,
                    orientation: Some(Orientation::Landscape),
                },
            )],
        }
    }
}

impl PageSetup {
    /// Look up a named page rule.
    pub fn named_rule(&self, name: &str) -> Option<PageRule> {
        self.named
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, rule)| *rule)
    }

    /// Whether `name` is a known named page.
    pub fn has_named_page(&self, name: &str) -> bool {
        self.named.iter().any(|(key, _)| key == name)
    }

    /// Named page names in template order.
    pub fn named_page_names(&self) -> impl Iterator<Item = &str> {
        self.named.iter().map(|(name, _)| name.as_str())
    }

    /// Merge or insert a named page rule, preserving template order.
    pub(crate) fn merge_named(&mut self, name: &str, rule: PageRule) {
        if let Some((_, existing)) = self.named.iter_mut().find(|(key, _)| key == name) {
            *existing = existing.merged(rule);
        } else {
            self.named.push((name.to_string(), rule));
        }
    }

    /// The next page name in the cycle default -> named... -> default.
    ///
    /// Returns `None` for the default page (and for an unknown name).
    pub fn next_page_name(&self, name: Option<&str>) -> Option<&str> {
        let names =
            std::iter::once(None).chain(self.named.iter().map(|(key, _)| Some(key.as_str())));
        let mut names: Vec<Option<&str>> = names.collect();
        let index = names
            .iter()
            .position(|candidate| *candidate == name)
            .map_or(0, |position| (position + 1) % names.len());
        names.swap_remove(index)
    }

    /// Resolve the sheet geometry for 0-indexed page `n` and optional named
    /// page. Precedence: default `Page` < `Page <n+1>` < named page.
    pub fn sheet(&self, n: usize, name: Option<&str>) -> Sheet {
        let mut rule = self.all;
        if let Ok(number) = u32::try_from(n + 1) {
            if let Some(numbered) = self.numbered.get(&number) {
                rule = rule.merged(*numbered);
            }
        }
        if let Some(named) = name.and_then(|name| self.named_rule(name)) {
            rule = rule.merged(named);
        }

        let size = rule.size.unwrap_or(PaperSize::A4);
        let orientation = rule.orientation.unwrap_or(Orientation::Portrait);
        let [short, long] = size.mm();
        let [width_mm, height_mm] = match orientation {
            Orientation::Portrait => [short, long],
            Orientation::Landscape => [long, short],
        };
        let margin = px(MARGIN_MM);
        let width = px(width_mm);
        let height = px(height_mm);
        Sheet {
            name: format!("{}{}", size.name(), orientation.name()),
            paper: [width_mm, height_mm],
            margin_mm: MARGIN_MM,
            margin,
            gap: 2.0 * px(GAP_MM / 2.0),
            width,
            height,
            measure: width - 2.0 * margin,
            room: (height - 2.0 * margin).floor() - 1.0,
        }
    }
}

/// Resolved geometry for one printed sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// Size + orientation, e.g. `A4portrait`.
    pub name: String,
    /// `[width, height]` in millimetres.
    pub paper: [f64; 2],
    /// Page margin in millimetres.
    pub margin_mm: f64,
    /// Page margin in CSS pixels.
    pub margin: f64,
    /// Gap between sheets in CSS pixels.
    pub gap: f64,
    /// Sheet width in CSS pixels.
    pub width: f64,
    /// Sheet height in CSS pixels.
    pub height: f64,
    /// Printable text width in CSS pixels.
    pub measure: f64,
    /// Printable text height in CSS pixels, with a 1px safety margin.
    pub room: f64,
}

/// Snap a length down to a 64th of a pixel, matching Chromium's layout unit.
pub fn snap(length: f64) -> f64 {
    (length * 64.0).floor() / 64.0
}

/// Convert millimetres to snapped CSS pixels (96 px per inch).
pub fn px(mm: f64) -> f64 {
    snap((mm * 96.0) / 25.4)
}

impl fmt::Display for PaperSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for Orientation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(size: Option<PaperSize>, orientation: Option<Orientation>) -> PageRule {
        PageRule { size, orientation }
    }

    #[test]
    fn snap_and_px_match_64th_pixel_arithmetic() {
        assert_eq!(snap(10.0), 10.0);
        assert_eq!(snap(10.001), 10.0);
        let raw: f64 = 10.02;
        assert_eq!(snap(raw), (raw * 64.0).floor() / 64.0);
        assert_eq!(px(25.4), snap(25.4 * 96.0 / 25.4));
        assert_eq!(px(24.0), snap(24.0 * 96.0 / 25.4));
    }

    #[test]
    fn default_sheet_is_a4_portrait() {
        let setup = PageSetup::default();
        let sheet = setup.sheet(0, None);
        assert_eq!(sheet.name, "A4portrait");
        assert_eq!(sheet.paper, [210.0, 297.0]);
        assert_eq!(sheet.margin_mm, 24.0);
        assert_eq!(sheet.margin, px(24.0));
        assert_eq!(sheet.gap, 2.0 * px(3.5));
        assert_eq!(sheet.width, px(210.0));
        assert_eq!(sheet.height, px(297.0));
        assert_eq!(sheet.measure, px(210.0) - 2.0 * px(24.0));
        assert_eq!(sheet.room, (px(297.0) - 2.0 * px(24.0)).floor() - 1.0);
    }

    #[test]
    fn landscape_swaps_paper_edges() {
        let setup = PageSetup::default();
        let sheet = setup.sheet(0, Some("Landscape"));
        assert_eq!(sheet.name, "A4landscape");
        assert_eq!(sheet.paper, [297.0, 210.0]);
        assert_eq!(sheet.width, px(297.0));
        assert_eq!(sheet.height, px(210.0));
        assert!(setup.has_named_page("Landscape"));
        assert!(!setup.has_named_page("Wide"));
    }

    #[test]
    fn all_paper_sizes_resolve() {
        for (name, mm) in [
            ("A3", [297.0, 420.0]),
            ("A4", [210.0, 297.0]),
            ("A5", [148.0, 210.0]),
            ("Letter", [215.9, 279.4]),
            ("Legal", [215.9, 355.6]),
        ] {
            let parsed = PaperSize::parse(name).unwrap();
            assert_eq!(parsed.name(), name);
            assert_eq!(parsed.mm(), mm);
            assert_eq!(PaperSize::parse(&name.to_lowercase()), Some(parsed));
        }
        assert_eq!(PaperSize::parse("A9"), None);
    }

    #[test]
    fn page_precedence_is_all_then_numbered_then_named() {
        let mut setup = PageSetup {
            all: rule(Some(PaperSize::A5), Some(Orientation::Portrait)),
            ..PageSetup::default()
        };
        setup.numbered.insert(2, rule(Some(PaperSize::A3), None));
        setup.merge_named(
            "Landscape",
            rule(Some(PaperSize::Letter), Some(Orientation::Landscape)),
        );
        setup.merge_named("Wide", rule(None, Some(Orientation::Landscape)));

        // Default inherits all.
        assert_eq!(setup.sheet(0, None).name, "A5portrait");
        // Numbered page 2 overrides size but inherits portrait orientation.
        assert_eq!(setup.sheet(1, None).name, "A3portrait");
        // Named Landscape merges with default Landscape orientation.
        assert_eq!(setup.sheet(0, Some("Landscape")).name, "Letterlandscape");
        // Numbered beats all; named beats numbered.
        assert_eq!(setup.sheet(1, Some("Wide")).name, "A3landscape");
        assert_eq!(setup.sheet(0, Some("Wide")).name, "A5landscape");
        // Named wins over numbered for the same page.
        assert_eq!(setup.sheet(1, Some("Landscape")).name, "Letterlandscape");
        // Unknown named page falls back to all/numbered.
        assert_eq!(setup.sheet(0, Some("Missing")).name, "A5portrait");
    }

    #[test]
    fn next_page_name_cycles_default_then_named_then_default() {
        let mut setup = PageSetup::default();
        setup.merge_named("Wide", rule(None, Some(Orientation::Landscape)));
        let names: Vec<_> = setup.named_page_names().collect();
        assert_eq!(names, vec!["Landscape", "Wide"]);
        assert_eq!(setup.next_page_name(None), Some("Landscape"));
        assert_eq!(setup.next_page_name(Some("Landscape")), Some("Wide"));
        assert_eq!(setup.next_page_name(Some("Wide")), None);
        // Unknown names behave like the default's predecessor.
        assert_eq!(setup.next_page_name(Some("Missing")), None);
    }

    #[test]
    fn page_rule_merge_keeps_unset_fields() {
        let base = rule(Some(PaperSize::A4), Some(Orientation::Landscape));
        let overlay = rule(None, Some(Orientation::Portrait));
        assert_eq!(
            base.merged(overlay),
            rule(Some(PaperSize::A4), Some(Orientation::Portrait))
        );
        assert_eq!(
            base.merged(rule(Some(PaperSize::A5), None)),
            rule(Some(PaperSize::A5), Some(Orientation::Landscape))
        );
    }
}
