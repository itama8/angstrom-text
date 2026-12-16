//! Embedded fonts: the caller supplies TTF bytes, this module reads each
//! face's OS/2 metadata (panose, Unicode and code-page ranges), obfuscates
//! the bytes into ODTTF parts, and builds `fontTable.xml`.
//!
//! Word embeds fonts by XOR: the 16 GUID bytes of `w:fontKey`, reversed,
//! are XORed over the first 32 bytes of the font file. The GUID is derived
//! deterministically from the family and slot (a 128-bit FNV-style hash), so
//! exports are reproducible without a random source — the key is not a
//! secret, it is the mask Word itself stores beside the data.

use super::xml::escape;

/// One face the caller can provide for embedding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    /// Word family name, e.g. `Source Serif 4` or `Source Serif 4 Semibold`.
    pub family: String,
    /// Whether this face fills the bold slot of the family.
    pub bold: bool,
    /// Whether this face fills the italic slot of the family.
    pub italic: bool,
    /// The raw TTF bytes.
    pub data: Vec<u8>,
}

impl FontFace {
    /// A regular (non-bold, non-italic) face of `family`.
    pub fn regular(family: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        Self {
            family: family.into(),
            bold: false,
            italic: false,
            data: data.into(),
        }
    }

    /// An italic (non-bold) face of `family`.
    pub fn italic_face(family: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        Self {
            family: family.into(),
            bold: false,
            italic: true,
            data: data.into(),
        }
    }

    pub(crate) fn slot(&self) -> &'static str {
        match (self.bold, self.italic) {
            (false, false) => "embedRegular",
            (true, false) => "embedBold",
            (false, true) => "embedItalic",
            (true, true) => "embedBoldItalic",
        }
    }
}

/// Metadata read from a face's OS/2 table, for `fontTable.xml`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Os2 {
    /// PANOSE classification, 10 bytes as 20 hex digits.
    pub panose: String,
    /// ulUnicodeRange 1–4, eight hex digits each.
    pub usb: [String; 4],
    /// ulCodePageRange 1–2, eight hex digits each.
    pub csb: [String; 2],
}

/// Read a big-endian u32 at `offset`.
fn u32_be(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Read a big-endian u16 at `offset`.
fn u16_be(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn hex(value: u32) -> String {
    format!("{value:08X}")
}

/// Parse the OS/2 table of a TrueType font. Returns `None` when the data is
/// not a sfnt container or the table is missing (the caller falls back to
/// conservative defaults and warns).
pub(crate) fn parse_os2(data: &[u8]) -> Option<Os2> {
    // sfnt version: 0x00010000 (TrueType), 'true', or 'OTTO' (CFF).
    let version = u32_be(data, 0)?;
    let is_sfnt = matches!(version, 0x0001_0000 | 0x7472_7565 | 0x4F54_544F);
    if !is_sfnt {
        return None;
    }
    let table_count = u16_be(data, 4)? as usize;
    for index in 0..table_count {
        let entry = 12 + index * 16;
        let tag = data.get(entry..entry + 4)?;
        if tag != b"OS/2" {
            continue;
        }
        let offset = u32_be(data, entry + 8)? as usize;
        let version = u16_be(data, offset)?;
        let panose_start = offset + 32;
        let panose = data.get(panose_start..panose_start + 10)?;
        // ulUnicodeRange1..4 live at 42..58 from OS version 0 on.
        let usb = [
            u32_be(data, offset + 42)?,
            u32_be(data, offset + 46)?,
            u32_be(data, offset + 50)?,
            u32_be(data, offset + 54)?,
        ];
        // ulCodePageRange1..2 exist from OS version 1 on.
        let csb = if version >= 1 {
            [u32_be(data, offset + 78)?, u32_be(data, offset + 82)?]
        } else {
            [0, 0]
        };
        return Some(Os2 {
            panose: panose.iter().map(|byte| format!("{byte:02X}")).collect(),
            usb: usb.map(hex),
            csb: csb.map(hex),
        });
    }
    None
}

/// 128-bit FNV-style hash, used twice with different seeds to derive a
/// reproducible GUID (the ODTTF key is a mask, not a secret).
fn hash128(parts: &[&str]) -> [u8; 16] {
    fn fold(seed: u64, text: &str) -> u64 {
        let mut value = seed;
        for byte in text.as_bytes() {
            value ^= *byte as u64;
            value = value.wrapping_mul(0x0000_0100_0000_01B3);
        }
        value
    }
    let low = fold(0x4C45_4146_4E49_4C45, &parts.join("\u{1F}"));
    let high = fold(
        0x4F44_5454_464B_4559,
        &parts
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
            .join("\u{1F}"),
    );
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&low.to_be_bytes());
    out[8..].copy_from_slice(&high.to_be_bytes());
    out
}

/// The `w:fontKey` GUID for a face, in `{8-4-4-4-12}` uppercase form.
fn font_key(family: &str, slot: &str) -> String {
    let bytes = hash128(&[family, slot]);
    let hex: String = bytes.iter().map(|byte| format!("{byte:02X}")).collect();
    format!(
        "{{{}-{}-{}-{}-{}}}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Obfuscate a font into ODTTF form: XOR the first 32 bytes with the
/// reversed 16 GUID bytes. Applying it again restores the original.
pub(crate) fn obfuscate(data: &[u8], guid: &str) -> Vec<u8> {
    let hex: String = guid.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let mut key = [0u8; 16];
    for (index, chunk) in hex.as_bytes().chunks(2).enumerate() {
        let high = (chunk[0] as char).to_digit(16).unwrap_or(0) as u8;
        let low = (chunk[1] as char).to_digit(16).unwrap_or(0) as u8;
        key[index] = (high << 4) | low;
    }
    key.reverse();

    let mut out = data.to_vec();
    for (index, byte) in out.iter_mut().take(32).enumerate() {
        *byte ^= key[index % 16];
    }
    out
}

/// One embedded part, planned: the `word/fonts/*.odttf` bytes plus the
/// relationship id and font key that `fontTable.xml` cites.
pub(crate) struct EmbeddedFont {
    pub rid: String,
    pub part: String,
    pub font_key: String,
    pub family: String,
    pub slot: &'static str,
    pub os2: Option<Os2>,
}

/// Plan the embedded parts for the given faces, assigning relationship ids.
pub(crate) fn plan_embeds(faces: &[FontFace]) -> Vec<EmbeddedFont> {
    faces
        .iter()
        .enumerate()
        .map(|(index, face)| {
            let key = font_key(&face.family, face.slot());
            EmbeddedFont {
                rid: format!("rIdFont{index}"),
                part: format!("word/fonts/font{index}.odttf"),
                font_key: key,
                family: face.family.clone(),
                slot: face.slot(),
                os2: parse_os2(&face.data),
            }
        })
        .collect()
}

/// The `word/_rels/fontTable.xml.rels` relationships for embedded parts.
pub(crate) fn font_rels(embeds: &[EmbeddedFont]) -> String {
    let entries: String = embeds
        .iter()
        .map(|font| {
            format!(
                "<Relationship Id=\"{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/font\" Target=\"fonts/{}\"/>",
                escape(&font.rid),
                escape(font.part.rsplit('/').next().unwrap_or_default())
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{entries}</Relationships>"
    )
}

/// One embedded slot a `fontTable.xml` entry cites.
#[derive(Debug, Clone)]
pub(crate) struct SlotRef {
    pub rid: String,
    pub font_key: String,
    pub slot: &'static str,
}

/// One family's entry in `fontTable.xml`.
pub(crate) struct FontEntry {
    /// Word family name.
    pub name: String,
    /// Substitution hint (`w:altName`), e.g. Palatino Linotype.
    pub alt_name: Option<&'static str>,
    /// `w:family` classification: roman, swiss or modern.
    pub family_kind: &'static str,
    /// Embeddings that belong to this family, in slot order.
    pub embeds: Vec<SlotRef>,
    /// OS/2 metadata of the regular face (or the first face) of the family.
    pub os2: Option<Os2>,
}

/// Sort embedding slots into OOXML order: regular, bold, italic, bold-italic.
fn slot_rank(slot: &str) -> u8 {
    match slot {
        "embedRegular" => 0,
        "embedBold" => 1,
        "embedItalic" => 2,
        _ => 3,
    }
}

/// `word/fontTable.xml` for the planned families.
pub(crate) fn font_table(entries: &[FontEntry]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:fonts xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
    );
    for entry in entries {
        out.push_str(&format!("<w:font w:name=\"{}\">", escape(&entry.name)));
        if let Some(alt) = entry.alt_name {
            out.push_str(&format!("<w:altName w:val=\"{}\"/>", escape(alt)));
        }
        let os2 = entry.os2.as_ref();
        out.push_str(&format!(
            "<w:panose1 w:val=\"{}\"/>",
            os2.map(|meta| meta.panose.as_str())
                .unwrap_or("00000000000000000000")
        ));
        out.push_str("<w:charset w:val=\"00\"/>");
        out.push_str(&format!("<w:family w:val=\"{}\"/>", entry.family_kind));
        out.push_str("<w:pitch w:val=\"variable\"/>");
        let empty = ["00000000"; 4].map(String::from);
        let usb = os2.map(|meta| &meta.usb).unwrap_or(&empty);
        let csb = os2
            .map(|meta| [meta.csb[0].clone(), meta.csb[1].clone()])
            .unwrap_or(["00000000".to_string(), "00000000".to_string()]);
        out.push_str(&format!(
            "<w:sig w:usb0=\"{}\" w:usb1=\"{}\" w:usb2=\"{}\" w:usb3=\"{}\" w:csb0=\"{}\" w:csb1=\"{}\"/>",
            usb[0], usb[1], usb[2], usb[3], csb[0], csb[1]
        ));
        let mut embeds = entry.embeds.clone();
        embeds.sort_by_key(|slot| slot_rank(slot.slot));
        for slot in &embeds {
            out.push_str(&format!(
                "<w:{} r:id=\"{}\" w:fontKey=\"{}\"/>",
                slot.slot,
                escape(&slot.rid),
                escape(&slot.font_key)
            ));
        }
        out.push_str("</w:font>");
    }
    out.push_str("</w:fonts>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal sfnt with just an OS/2 table carrying the Source Sans 3
    /// Regular panose and range values (from the bundled face).
    fn sample_ttf() -> Vec<u8> {
        let mut os2 = vec![0u8; 86];
        os2[0..2].copy_from_slice(&3u16.to_be_bytes()); // version
        os2[32..42].copy_from_slice(&[0x02, 0x0B, 0x05, 0x03, 0x03, 0x04, 0x03, 0x02, 0x02, 0x04]);
        os2[42..46].copy_from_slice(&0xE000_02FFu32.to_be_bytes());
        os2[46..50].copy_from_slice(&0x0000_2003u32.to_be_bytes());
        os2[78..82].copy_from_slice(&0x2000_019Fu32.to_be_bytes());

        let mut data = Vec::new();
        data.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        data.extend_from_slice(&1u16.to_be_bytes()); // one table
        data.extend_from_slice(&[0u8; 6]); // searchRange etc.
        data.extend_from_slice(b"OS/2");
        data.extend_from_slice(&0u32.to_be_bytes()); // checksum
        data.extend_from_slice(&28u32.to_be_bytes()); // offset
        data.extend_from_slice(&(os2.len() as u32).to_be_bytes());
        data.extend_from_slice(&os2);
        data
    }

    #[test]
    fn os2_metadata_is_parsed() {
        let os2 = parse_os2(&sample_ttf()).expect("sample is a valid sfnt");
        assert_eq!(os2.panose, "020B0503030403020204");
        assert_eq!(os2.usb[0], "E00002FF");
        assert_eq!(os2.usb[1], "00002003");
        assert_eq!(os2.csb[0], "2000019F");
        assert_eq!(parse_os2(b"not a font"), None);
        assert_eq!(parse_os2(&[]), None);
    }

    #[test]
    fn obfuscation_round_trips_and_matches_the_key() {
        let data = sample_ttf();
        let key = font_key("Source Serif 4", "embedRegular");
        assert!(key.starts_with('{') && key.ends_with('}'));
        assert_eq!(key.len(), 38); // 32 hex + 4 dashes + 2 braces
        let obfuscated = obfuscate(&data, &key);
        assert_ne!(&obfuscated[..32], &data[..32]);
        assert_eq!(&obfuscated[32..], &data[32..]);
        assert_eq!(obfuscate(&obfuscated, &key), data);
        // A different face gets a different key.
        assert_ne!(font_key("Source Serif 4", "embedItalic"), key);
    }

    #[test]
    fn font_table_lists_families_with_embedded_slots() {
        let faces = vec![
            FontFace::regular("Source Serif 4", vec![1, 2, 3]),
            FontFace::italic_face("Source Serif 4", vec![4, 5, 6]),
        ];
        let embeds = plan_embeds(&faces);
        let entries = vec![FontEntry {
            name: "Source Serif 4".to_string(),
            alt_name: Some("Palatino Linotype"),
            family_kind: "roman",
            embeds: embeds
                .iter()
                .map(|font| SlotRef {
                    rid: font.rid.clone(),
                    font_key: font.font_key.clone(),
                    slot: font.slot,
                })
                .collect(),
            os2: None,
        }];
        let table = font_table(&entries);
        assert!(table.contains("<w:font w:name=\"Source Serif 4\">"));
        assert!(table.contains("<w:altName w:val=\"Palatino Linotype\"/>"));
        assert!(table.contains("<w:family w:val=\"roman\"/>"));
        assert!(table.contains("w:embedRegular"));
        assert!(table.contains("w:embedItalic"));
        let regular = table.find("w:embedRegular").unwrap();
        let italic = table.find("w:embedItalic").unwrap();
        assert!(regular < italic, "regular slot comes before italic");
        let rels = font_rels(&embeds);
        assert!(rels.contains("Target=\"fonts/font0.odttf\""));
        assert!(rels.contains("Target=\"fonts/font1.odttf\""));
    }
}
