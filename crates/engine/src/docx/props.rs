//! Template property values (CSS-like strings) resolved to OOXML numbers:
//! points to twips, ems against a font size, colour names to hex, and font
//! family lists to a single Word family name plus substitution hints.

/// Twips per point.
pub(crate) const TWIPS_PER_PT: f64 = 20.0;
/// Twips per millimetre (1440 / 25.4).
pub(crate) const TWIPS_PER_MM: f64 = 1440.0 / 25.4;

/// Parse `Xpt` (or a bare `X`) as points.
pub(crate) fn pt(value: &str) -> Option<f64> {
    value
        .strip_suffix("pt")
        .or_else(|| value.strip_suffix("PT"))
        .unwrap_or(value)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

/// Points → twips, rounded to the nearest twip.
pub(crate) fn pt_to_twips(points: f64) -> i64 {
    (points * TWIPS_PER_PT).round() as i64
}

/// Millimetres → twips, rounded to the nearest twip.
pub(crate) fn mm_to_twips(millimetres: f64) -> i64 {
    (millimetres * TWIPS_PER_MM).round() as i64
}

/// Parse `Xem` as ems (a bare number is points, per the template grammar for
/// letter-spacing which is em-only).
pub(crate) fn em(value: &str) -> Option<f64> {
    value
        .strip_suffix("em")
        .or_else(|| value.strip_suffix("EM"))
        .unwrap_or(value)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

/// A CSS keyword that never names an installable font.
const GENERIC_FAMILIES: [&str; 12] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "math",
    "emoji",
];

/// A resolved font-family list: the family Word should use, the CSS generic
/// it fell back through (for substitution hints), and whether the list held
/// anything usable at all.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Family {
    /// The first installable family name, or a Word-safe stand-in for a list
    /// of only generics.
    pub name: String,
    /// The generic family keyword the list ended with, if any.
    pub generic: Option<&'static str>,
}

/// Resolve a template `font-family` value such as
/// `"Source Serif 4", serif` to a Word family name. The first quoted or
/// plain name that is not a CSS generic wins; a list of only generics maps
/// to a Word-safe stand-in.
pub(crate) fn family(value: &str) -> Family {
    let parts: Vec<String> = value
        .split(',')
        .map(|part| part.trim().trim_matches(['"', '\'']).trim().to_string())
        .filter(|part| !part.is_empty())
        .collect();
    let generic = parts
        .iter()
        .rev()
        .find_map(|part| {
            GENERIC_FAMILIES
                .iter()
                .find(|generic| generic.eq_ignore_ascii_case(part))
        })
        .map(|generic| {
            GENERIC_FAMILIES
                .iter()
                .find(|candidate| candidate.eq_ignore_ascii_case(generic))
                .copied()
                .unwrap_or("serif")
        });
    let name = parts
        .iter()
        .find(|part| {
            !GENERIC_FAMILIES
                .iter()
                .any(|g| g.eq_ignore_ascii_case(part))
        })
        .cloned()
        .unwrap_or_else(|| match generic {
            Some("sans-serif") => "Arial".to_string(),
            Some("monospace") => "Courier New".to_string(),
            _ => "Times New Roman".to_string(),
        });
    Family { name, generic }
}

/// A Word `w:family` classification for a fontTable entry.
pub(crate) const FAMILY_ROMAN: &str = "roman";
pub(crate) const FAMILY_SWISS: &str = "swiss";
pub(crate) const FAMILY_MODERN: &str = "modern";

/// Word family class and substitution hint for a CSS generic.
pub(crate) fn generic_traits(generic: Option<&str>) -> (&'static str, Option<&'static str>) {
    match generic {
        Some("sans-serif") => (FAMILY_SWISS, Some("Source Sans Pro")),
        Some("monospace") => (FAMILY_MODERN, Some("Consolas")),
        _ => (FAMILY_ROMAN, Some("Palatino Linotype")),
    }
}

/// A colour as six uppercase hex digits, or `None` when unresolvable.
/// Accepts `#RGB`, `#RRGGBB`, `#RGBA`, `#RRGGBBAA` (alpha dropped) and the
/// CSS named colours the template grammar allows.
pub(crate) fn color(value: &str) -> Option<String> {
    if let Some(hex) = value.strip_prefix('#') {
        let hex = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
            6 => hex.to_string(),
            4 => hex.chars().take(3).flat_map(|c| [c, c]).collect::<String>(),
            8 => hex.chars().take(6).collect(),
            _ => return None,
        };
        return if hex.chars().all(|c| c.is_ascii_hexdigit()) {
            Some(hex.to_ascii_uppercase())
        } else {
            None
        };
    }
    named_color(value)
}

/// The CSS named colours (CSS Color Module level 4 basic set), as
/// `name → RRGGBB`.
const NAMED_COLORS: &[(&str, &str)] = &[
    ("aliceblue", "F0F8FF"),
    ("antiquewhite", "FAEBD7"),
    ("aqua", "00FFFF"),
    ("aquamarine", "7FFFD4"),
    ("azure", "F0FFFF"),
    ("beige", "F5F5DC"),
    ("bisque", "FFE4C4"),
    ("black", "000000"),
    ("blanchedalmond", "FFEBCD"),
    ("blue", "0000FF"),
    ("blueviolet", "8A2BE2"),
    ("brown", "A52A2A"),
    ("burlywood", "DEB887"),
    ("cadetblue", "5F9EA0"),
    ("chartreuse", "7FFF00"),
    ("chocolate", "D2691E"),
    ("coral", "FF7F50"),
    ("cornflowerblue", "6495ED"),
    ("cornsilk", "FFF8DC"),
    ("crimson", "DC143C"),
    ("cyan", "00FFFF"),
    ("darkblue", "00008B"),
    ("darkcyan", "008B8B"),
    ("darkgoldenrod", "B8860B"),
    ("darkgray", "A9A9A9"),
    ("darkgreen", "006400"),
    ("darkgrey", "A9A9A9"),
    ("darkkhaki", "BDB76B"),
    ("darkmagenta", "8B008B"),
    ("darkolivegreen", "556B2F"),
    ("darkorange", "FF8C00"),
    ("darkorchid", "9932CC"),
    ("darkred", "8B0000"),
    ("darksalmon", "E9967A"),
    ("darkseagreen", "8FBC8F"),
    ("darkslateblue", "483D8B"),
    ("darkslategray", "2F4F4F"),
    ("darkslategrey", "2F4F4F"),
    ("darkturquoise", "00CED1"),
    ("darkviolet", "9400D3"),
    ("deeppink", "FF1493"),
    ("deepskyblue", "00BFFF"),
    ("dimgray", "696969"),
    ("dimgrey", "696969"),
    ("dodgerblue", "1E90FF"),
    ("firebrick", "B22222"),
    ("floralwhite", "FFFAF0"),
    ("forestgreen", "228B22"),
    ("fuchsia", "FF00FF"),
    ("gainsboro", "DCDCDC"),
    ("ghostwhite", "F8F8FF"),
    ("gold", "FFD700"),
    ("goldenrod", "DAA520"),
    ("gray", "808080"),
    ("green", "008000"),
    ("greenyellow", "ADFF2F"),
    ("grey", "808080"),
    ("honeydew", "F0FFF0"),
    ("hotpink", "FF69B4"),
    ("indianred", "CD5C5C"),
    ("indigo", "4B0082"),
    ("ivory", "FFFFF0"),
    ("khaki", "F0E68C"),
    ("lavender", "E6E6FA"),
    ("lavenderblush", "FFF0F5"),
    ("lawngreen", "7CFC00"),
    ("lemonchiffon", "FFFACD"),
    ("lightblue", "ADD8E6"),
    ("lightcoral", "F08080"),
    ("lightcyan", "E0FFFF"),
    ("lightgoldenrodyellow", "FAFAD2"),
    ("lightgray", "D3D3D3"),
    ("lightgreen", "90EE90"),
    ("lightgrey", "D3D3D3"),
    ("lightpink", "FFB6C1"),
    ("lightsalmon", "FFA07A"),
    ("lightseagreen", "20B2AA"),
    ("lightskyblue", "87CEFA"),
    ("lightslategray", "778899"),
    ("lightslategrey", "778899"),
    ("lightsteelblue", "B0C4DE"),
    ("lightyellow", "FFFFE0"),
    ("lime", "00FF00"),
    ("limegreen", "32CD32"),
    ("linen", "FAF0E6"),
    ("magenta", "FF00FF"),
    ("maroon", "800000"),
    ("mediumaquamarine", "66CDAA"),
    ("mediumblue", "0000CD"),
    ("mediumorchid", "BA55D3"),
    ("mediumpurple", "9370DB"),
    ("mediumseagreen", "3CB371"),
    ("mediumslateblue", "7B68EE"),
    ("mediumspringgreen", "00FA9A"),
    ("mediumturquoise", "48D1CC"),
    ("mediumvioletred", "C71585"),
    ("midnightblue", "191970"),
    ("mintcream", "F5FFFA"),
    ("mistyrose", "FFE4E1"),
    ("moccasin", "FFE4B5"),
    ("navajowhite", "FFDEAD"),
    ("navy", "000080"),
    ("oldlace", "FDF5E6"),
    ("olive", "808000"),
    ("olivedrab", "6B8E23"),
    ("orange", "FFA500"),
    ("orangered", "FF4500"),
    ("orchid", "DA70D6"),
    ("palegoldenrod", "EEE8AA"),
    ("palegreen", "98FB98"),
    ("paleturquoise", "AFEEEE"),
    ("palevioletred", "DB7093"),
    ("papayawhip", "FFEFD5"),
    ("peachpuff", "FFDAB9"),
    ("peru", "CD853F"),
    ("pink", "FFC0CB"),
    ("plum", "DDA0DD"),
    ("powderblue", "B0E0E6"),
    ("purple", "800080"),
    ("rebeccapurple", "663399"),
    ("red", "FF0000"),
    ("rosybrown", "BC8F8F"),
    ("royalblue", "4169E1"),
    ("saddlebrown", "8B4513"),
    ("salmon", "FA8072"),
    ("sandybrown", "F4A460"),
    ("seagreen", "2E8B57"),
    ("seashell", "FFF5EE"),
    ("sienna", "A0522D"),
    ("silver", "C0C0C0"),
    ("skyblue", "87CEEB"),
    ("slateblue", "6A5ACD"),
    ("slategray", "708090"),
    ("slategrey", "708090"),
    ("snow", "FFFAFA"),
    ("springgreen", "00FF7F"),
    ("steelblue", "4682B4"),
    ("tan", "D2B48C"),
    ("teal", "008080"),
    ("thistle", "D8BFD8"),
    ("tomato", "FF6347"),
    ("turquoise", "40E0D0"),
    ("violet", "EE82EE"),
    ("wheat", "F5DEB3"),
    ("white", "FFFFFF"),
    ("whitesmoke", "F5F5F5"),
    ("yellow", "FFFF00"),
    ("yellowgreen", "9ACD32"),
];

/// Look up a CSS named colour (already lowercased by the template parser).
fn named_color(name: &str) -> Option<String> {
    NAMED_COLORS
        .binary_search_by(|(candidate, _)| (*candidate).cmp(name))
        .ok()
        .map(|index| NAMED_COLORS[index].1.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_convert() {
        assert_eq!(pt("13pt"), Some(13.0));
        assert_eq!(pt("9.5pt"), Some(9.5));
        assert_eq!(pt("junk"), None);
        assert_eq!(pt_to_twips(11.0 * 1.4), 308);
        assert_eq!(pt_to_twips(24.0 * 0.75), 360);
        assert_eq!(mm_to_twips(210.0), 11906);
        assert_eq!(mm_to_twips(24.0), 1361);
        assert_eq!(em("-0.025em"), Some(-0.025));
        assert_eq!(em("0.08em"), Some(0.08));
    }

    #[test]
    fn families_resolve_to_word_names() {
        let serif = family("\"Source Serif 4\", serif");
        assert_eq!(serif.name, "Source Serif 4");
        assert_eq!(serif.generic, Some("serif"));
        let sans = family("\"Source Sans 3\", sans-serif");
        assert_eq!(sans.name, "Source Sans 3");
        assert_eq!(sans.generic, Some("sans-serif"));
        let mono = family("ui-monospace, Menlo, Consolas, monospace");
        assert_eq!(mono.name, "Menlo");
        assert_eq!(mono.generic, Some("monospace"));
        let bare = family("Georgia");
        assert_eq!(bare.name, "Georgia");
        assert_eq!(bare.generic, None);
        let generic_only = family("serif");
        assert_eq!(generic_only.name, "Times New Roman");
        assert_eq!(
            generic_traits(Some("sans-serif")),
            (FAMILY_SWISS, Some("Source Sans Pro"))
        );
        assert_eq!(
            generic_traits(None),
            (FAMILY_ROMAN, Some("Palatino Linotype"))
        );
    }

    #[test]
    fn colors_resolve() {
        assert_eq!(color("#292b29").as_deref(), Some("292B29"));
        assert_eq!(color("#ABC").as_deref(), Some("AABBCC"));
        assert_eq!(color("#FF000080").as_deref(), Some("FF0000"));
        assert_eq!(color("rebeccapurple").as_deref(), Some("663399"));
        assert_eq!(color("teal").as_deref(), Some("008080"));
        assert_eq!(color("notacolor"), None);
        assert_eq!(color("#12"), None);
        // The named table stays sorted for binary search.
        let mut names: Vec<_> = NAMED_COLORS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), NAMED_COLORS.len());
    }
}
