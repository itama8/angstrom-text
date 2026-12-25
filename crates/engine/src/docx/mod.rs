//! DOCX export: a `.angst` document plus its template as a Word file the
//! user can keep editing — named styles, embedded fonts, live page numbers.
//!
//! Formatting only: no tracked changes, comments, or fields beyond the PAGE
//! and NUMPAGES fields a folio needs. The module is pure like the rest of
//! the engine: font bytes are passed in by the caller (the CLI embeds the
//! bundled faces, the web editor fetches them), and the export is a
//! deterministic function of the document and those bytes.
//!
//! Everything Word cannot express is reported as a fidelity warning instead
//! of being faked: word spacing, the table
//! continuation label, and numbered `Page` rules beyond the first page.

mod body;
mod deflate;
mod fonts;
pub(crate) mod inflate;
mod props;
mod styles;
mod xml;
pub(crate) mod zip;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::document::{Document, MarkKind};
use crate::error::EngineError;
use crate::figure::ImageKind;
use crate::pages::{Folio, FolioPosition, Orientation, PageRule, Sheet};
use crate::template::Template;

use body::Section;
pub use fonts::FontFace;
use fonts::{font_rels, font_table, obfuscate, plan_embeds, FontEntry};
use styles::{role_styles, Ctx};
use zip::{zip, ZipPart};

/// A completed export: the `.docx` bytes and the fidelity warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct DocxExport {
    pub bytes: Vec<u8>,
    /// What the Word file cannot express about this document, one sentence
    /// each, deduplicated.
    pub warnings: Vec<String>,
}

const NUMERAL_NAMESPACES: &str = "xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w14\"";
const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC_RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Families Word can be expected to find installed; used only to keep the
/// "not embedded" warning honest.
const SAFE_SYSTEM_FAMILIES: [&str; 7] = [
    "Times New Roman",
    "Arial",
    "Courier New",
    "Consolas",
    "Menlo",
    "Palatino Linotype",
    "Georgia",
];

/// Export `doc` (with the template it carries) as a `.docx`, embedding the
/// given font faces. Returns the file bytes and the fidelity warnings.
pub fn export_docx(doc: &Document, faces: &[FontFace]) -> Result<DocxExport, EngineError> {
    export_package(doc, faces, None)
}

/// Build the Word package for `doc`. With `native`, the package also carries
/// the document's own `.angst` JSON as a stored (uncompressed) part, making
/// the file a dual-format `.angst`: Word reads the Word parts, Angstrom reads
/// its own back losslessly.
pub(crate) fn export_package(
    doc: &Document,
    faces: &[FontFace],
    native: Option<&str>,
) -> Result<DocxExport, EngineError> {
    let template = Template::parse(&doc.template)?;
    doc.validate(&template)?;

    let faces_by_slot: HashMap<(String, bool, bool), &FontFace> = faces
        .iter()
        .map(|face| ((face.family.clone(), face.bold, face.italic), face))
        .collect();
    let mut ctx = Ctx {
        template: &template,
        faces: faces_by_slot,
        warnings: BTreeSet::new(),
    };

    let styles = role_styles(&mut ctx);
    let sections = plan_sections(&template, doc, &mut ctx.warnings);
    let built = body::build(&mut ctx, doc, &styles, &sections);

    // The families the export actually uses, and the faces to embed for
    // them. Bold marks can promote any family to its semibold variant.
    let has_bold_mark = doc.marks.iter().any(|mark| mark.kind == MarkKind::Bold);
    let table_settings = template.table_settings();
    let mut generics: BTreeMap<String, Option<&'static str>> = BTreeMap::new();
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    for style in &styles {
        referenced.insert(style.family.clone());
        generics.insert(style.family.clone(), style.generic);
        if style.weight_600 || has_bold_mark {
            if let Some(semibold) = ctx.semibold_family(&style.family) {
                generics.insert(semibold.clone(), style.generic);
                referenced.insert(semibold);
            }
        }
    }
    if let Some(value) = table_settings.get("font-family") {
        let family = props::family(value);
        referenced.insert(family.name.clone());
        generics.insert(family.name.clone(), family.generic);
        if table_settings.get("header-font-weight").map(String::as_str) == Some("600")
            || has_bold_mark
        {
            if let Some(semibold) = ctx.semibold_family(&family.name) {
                generics.insert(semibold.clone(), family.generic);
                referenced.insert(semibold);
            }
        }
    }
    let has_folio = sections.iter().any(|section| {
        section.sheet.folio.pattern().is_some()
            || section
                .first_folio
                .as_ref()
                .is_some_and(|(folio, _)| folio.is_some())
    });
    if has_folio {
        referenced.insert("Source Sans 3".to_string());
        generics.insert("Source Sans 3".to_string(), Some("sans-serif"));
    }

    let embed_faces: Vec<&FontFace> = faces
        .iter()
        .filter(|face| referenced.contains(&face.family))
        .collect();
    for family in &referenced {
        let embedded = embed_faces.iter().any(|face| face.family == *family);
        if !embedded && !SAFE_SYSTEM_FAMILIES.contains(&family.as_str()) {
            ctx.warn(format!(
                "font {family} is used by the document but was not provided for embedding; it must be installed to keep the layout"
            ));
        }
    }

    let embeds = plan_embeds(
        &embed_faces
            .iter()
            .map(|face| (*face).clone())
            .collect::<Vec<_>>(),
    );
    let mut entries = Vec::new();
    let mut families: BTreeMap<String, Vec<&fonts::EmbeddedFont>> = BTreeMap::new();
    for embed in &embeds {
        families
            .entry(embed.family.clone())
            .or_default()
            .push(embed);
    }
    for family in &referenced {
        let embeds_of_family = families.get(family).cloned().unwrap_or_default();
        let generic = generics.get(family).copied().flatten();
        let (family_kind, alt_name) = props::generic_traits(generic);
        entries.push(FontEntry {
            name: family.clone(),
            alt_name,
            family_kind,
            os2: embeds_of_family
                .iter()
                .find(|embed| embed.slot == "embedRegular")
                .or_else(|| embeds_of_family.first())
                .and_then(|embed| embed.os2.clone()),
            embeds: embeds_of_family
                .iter()
                .map(|embed| fonts::SlotRef {
                    rid: embed.rid.clone(),
                    font_key: embed.font_key.clone(),
                    slot: embed.slot,
                })
                .collect(),
        });
    }

    // Assemble the package.
    let mut parts: Vec<ZipPart> = Vec::new();
    parts.push(ZipPart {
        name: "[Content_Types].xml".to_string(),
        data: content_types(
            &built.parts,
            &built.media,
            !embeds.is_empty(),
            native.is_some(),
        )
        .into_bytes(),
        stored: false,
    });
    parts.push(ZipPart {
        name: "_rels/.rels".to_string(),
        data: format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"{PKG_RELS}\"><Relationship Id=\"rId1\" Type=\"{DOC_RELS}/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
        )
        .into_bytes(),
        stored: false,
    });
    let mut document_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"{PKG_RELS}\">\
<Relationship Id=\"rId1\" Type=\"{DOC_RELS}/styles\" Target=\"styles.xml\"/>\
<Relationship Id=\"rId2\" Type=\"{DOC_RELS}/settings\" Target=\"settings.xml\"/>\
<Relationship Id=\"rId3\" Type=\"{DOC_RELS}/fontTable\" Target=\"fontTable.xml\"/>"
    );
    for (rid, target) in &built.rels {
        let kind = if target.ends_with(".hdr") {
            "header"
        } else if target.ends_with(".ftr") {
            "footer"
        } else {
            "image"
        };
        document_rels.push_str(&format!(
            "<Relationship Id=\"{rid}\" Type=\"{DOC_RELS}/{kind}\" Target=\"{}\"/>",
            target.strip_prefix("word/").unwrap_or(target)
        ));
    }
    document_rels.push_str("</Relationships>");
    parts.push(ZipPart {
        name: "word/_rels/document.xml.rels".to_string(),
        data: document_rels.into_bytes(),
        stored: false,
    });
    parts.push(ZipPart {
        name: "word/document.xml".to_string(),
        data: built.document_xml.into_bytes(),
        stored: false,
    });
    parts.push(ZipPart {
        name: "word/styles.xml".to_string(),
        data: styles::styles_xml(&styles).into_bytes(),
        stored: false,
    });
    parts.push(ZipPart {
        name: "word/settings.xml".to_string(),
        data: settings_xml().into_bytes(),
        stored: false,
    });
    parts.push(ZipPart {
        name: "word/fontTable.xml".to_string(),
        data: font_table(&entries).into_bytes(),
        stored: false,
    });
    if !embeds.is_empty() {
        parts.push(ZipPart {
            name: "word/_rels/fontTable.xml.rels".to_string(),
            data: font_rels(&embeds).into_bytes(),
            stored: false,
        });
    }
    for (name, content) in &built.parts {
        let root = if name.ends_with(".hdr") { "hdr" } else { "ftr" };
        parts.push(ZipPart {
            name: name.clone(),
            data: format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:{root} xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\">{content}</w:{root}>"
            )
            .into_bytes(),
            stored: false,
        });
    }
    for (name, data) in built.media {
        parts.push(ZipPart {
            // PNG and JPEG are compressed already.
            stored: !name.ends_with(".svg"),
            name,
            data,
        });
    }
    for embed in &embeds {
        let face = embed_faces
            .iter()
            .find(|face| face.family == embed.family && face.slot() == embed.slot)
            .expect("embeds are planned from these faces");
        parts.push(ZipPart {
            name: embed.part.clone(),
            data: obfuscate(&face.data, &embed.font_key),
            stored: false,
        });
    }
    if let Some(json) = native {
        parts.push(ZipPart {
            name: crate::angst::NATIVE_PART.to_string(),
            data: json.as_bytes().to_vec(),
            stored: true,
        });
    }

    Ok(DocxExport {
        bytes: zip(&parts),
        warnings: ctx.warnings.into_iter().collect(),
    })
}

/// Split the document into page-kind runs and resolve each run's geometry
/// and folio rule. Only `Page 1` rules are honoured (the first run starts at
/// page 1); later numbered rules shift when Word repaginates, so they are
/// dropped with a warning.
fn plan_sections(
    template: &Template,
    doc: &Document,
    warnings: &mut BTreeSet<String>,
) -> Vec<Section> {
    if template.page.numbered.keys().any(|key| *key > 1) {
        warnings.insert(
            "numbered Page rules beyond Page 1 are not applied in the DOCX export: Word repaginates, so their pages move".to_string(),
        );
    }

    let mut runs: Vec<(Option<String>, usize, usize)> = Vec::new();
    for (index, block) in doc.blocks.iter().enumerate() {
        let page = crate::tables::block_page(block).map(String::from);
        match runs.last_mut() {
            Some((current, _, end)) if *current == page => *end = index + 1,
            _ => runs.push((page, index, index + 1)),
        }
    }
    if runs.is_empty() {
        runs.push((None, 0, 0));
    }

    runs.into_iter()
        .enumerate()
        .map(|(run_index, (name, start, end))| {
            let mut sheet = sheet_without_numbered(template, name.as_deref());
            let first_folio = if run_index == 0 {
                let first = template.page.sheet(0, name.as_deref());
                let override_folio = (first.folio != sheet.folio
                    || first.folio_position != sheet.folio_position)
                    .then(|| (first.folio.pattern().map(String::from), first.folio_position));
                if first.paper != sheet.paper {
                    warnings.insert(
                        "Page 1 geometry applies to the entire first Word section; it cannot end at a dynamically reflowing first-page boundary".to_string(),
                    );
                    // Use the first page's geometry through the end of this
                    // run, but not its folio on continuation pages.
                    sheet = Sheet { folio: sheet.folio, folio_position: sheet.folio_position, ..first };
                }
                override_folio
            } else {
                None
            };
            Section { start, end, sheet, first_folio }

        })
        .collect()
}

/// Sheet geometry from default + named page rules only (no numbered rules).
/// Mirrors [`crate::pages::PageSetup::sheet`] with the numbered layer left
/// out, for section runs whose printed page numbers are not known.
fn sheet_without_numbered(template: &Template, name: Option<&str>) -> Sheet {
    let mut rule = template.page.all.clone();
    if let Some(named) = name.and_then(|n| template.page.named_rule(n)) {
        rule = rule.merged(named);
    }
    rule_to_sheet(rule)
}

/// The tail of `PageSetup::sheet`: a merged rule to a resolved sheet.
fn rule_to_sheet(rule: PageRule) -> Sheet {
    use crate::pages::{px, PaperSize};
    let size = rule.size.unwrap_or(PaperSize::A4);
    let orientation = rule.orientation.unwrap_or(Orientation::Portrait);
    let [short, long] = size.mm();
    let [width_mm, height_mm] = match orientation {
        Orientation::Portrait => [short, long],
        Orientation::Landscape => [long, short],
    };
    let margin = px(crate::pages::MARGIN_MM);
    let width = px(width_mm);
    let height = px(height_mm);
    Sheet {
        name: format!("{}{}", size.name(), orientation.name()),
        paper: [width_mm, height_mm],
        margin_mm: crate::pages::MARGIN_MM,
        margin,
        gap: 2.0 * px(crate::pages::GAP_MM / 2.0),
        width,
        height,
        measure: width - 2.0 * margin,
        room: (height - 2.0 * margin).floor() - 1.0,
        folio: rule.folio.clone().unwrap_or(Folio::None),
        folio_position: rule.folio_position.unwrap_or(FolioPosition::BottomCenter),
    }
}

/// `[Content_Types].xml` for the package. The native `.angst` part is declared
/// as plain JSON: Word ignores parts it has no relationship to, and declaring
/// the content type keeps the package valid OPC.
fn content_types(
    parts: &[(String, String)],
    media: &[(String, Vec<u8>)],
    fonts: bool,
    native: bool,
) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    );
    for kind in [ImageKind::Png, ImageKind::Jpeg, ImageKind::Svg] {
        let extension = kind.extension();
        if media.iter().any(|(name, _)| name.ends_with(extension)) {
            out.push_str(&format!(
                "<Default Extension=\"{extension}\" ContentType=\"{}\"/>",
                kind.mime()
            ));
        }
    }
    if fonts {
        out.push_str(
            "<Default Extension=\"odttf\" ContentType=\"application/vnd.openxmlformats-officedocument.obfuscatedFont\"/>",
        );
    }
    if native {
        out.push_str(&format!(
            "<Override PartName=\"/{}\" ContentType=\"application/json\"/>",
            crate::angst::NATIVE_PART
        ));
    }
    out.push_str("<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
<Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>\
<Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/>");
    for (name, _) in parts {
        let kind = if name.ends_with(".hdr") {
            "header"
        } else {
            "footer"
        };
        out.push_str(&format!(
            "<Override PartName=\"/{name}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml\"/>"
        ));
    }
    out.push_str("</Types>");
    out
}

/// `word/settings.xml`: embed the fonts as-is (no subsetting), and the
/// compatibility switches the pagination experiments found necessary.
fn settings_xml() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"{W_NS}\">\
<w:zoom w:percent=\"100\"/>\
<w:embedTrueTypeFonts/>\
<w:defaultTabStop w:val=\"720\"/>\
<w:compat>\
<w:doNotUseHTMLParagraphAutoSpacing/>\
<w:doNotExpandShiftReturn/>\
<w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/>\
</w:compat>\
<w:themeFontLang w:val=\"en-US\"/>\
</w:settings>"
    )
}
