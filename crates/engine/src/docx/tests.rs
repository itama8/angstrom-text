//! End-to-end tests for the DOCX export: a document exported, unzipped back
//! with the test inflater, and its parts checked for the structures Word
//! depends on — styles, sections, tables, escaping, embedded fonts.

use std::collections::HashMap;

use super::deflate::inflate_fixed;
use super::zip::zip;
use super::zip::ZipPart;
use super::{export_docx, FontFace};
use crate::document::{Block, Cell, Document, Freeze, Mark, MarkKind, MarkPoint, Paragraph, Table};
use crate::template::DEFAULT_TEMPLATE;

/// A tiny stand-in TTF with the Source Serif 4 OS/2 values.
fn sample_font(family: &str, marker: u8) -> Vec<u8> {
    let mut os2 = vec![0u8; 86];
    os2[0..2].copy_from_slice(&3u16.to_be_bytes());
    os2[32..42].copy_from_slice(&[0x02, 0x04, 0x06, 0x03, 0x05, 0x04, 0x05, 0x02, 0x02, 0x04]);
    os2[42..46].copy_from_slice(&0x2000_0287u32.to_be_bytes());
    os2[46..50].copy_from_slice(&0x0200_0003u32.to_be_bytes());
    os2[78..82].copy_from_slice(&0x2000_019Fu32.to_be_bytes());

    let mut data = Vec::new();
    data.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    data.extend_from_slice(&1u16.to_be_bytes());
    data.extend_from_slice(&[0u8; 6]);
    data.extend_from_slice(b"OS/2");
    data.extend_from_slice(&(marker as u32).to_be_bytes());
    data.extend_from_slice(&28u32.to_be_bytes());
    data.extend_from_slice(&(os2.len() as u32).to_be_bytes());
    data.extend_from_slice(&os2);
    let _ = family;
    data
}

fn faces() -> Vec<FontFace> {
    vec![
        FontFace::regular("Source Serif 4", sample_font("serif", 1)),
        FontFace::italic_face("Source Serif 4", sample_font("serif", 2)),
        FontFace::regular("Source Serif 4 Semibold", sample_font("serif", 3)),
        FontFace::regular("Source Sans 3", sample_font("sans", 4)),
        FontFace::regular("Source Sans 3 Semibold", sample_font("sans", 5)),
    ]
}

fn paragraph(id: &str, role: &str, text: &str, page: Option<&str>) -> Block {
    Block::Paragraph(Paragraph {
        id: id.to_string(),
        role: role.to_string(),
        text: text.to_string(),
        page: page.map(String::from),
    })
}

/// Unzip an export back into name → bytes, verifying every CRC on the way.
fn unzip(archive: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut out = HashMap::new();
    let mut offset = 0usize;
    let le16 = |data: &[u8], at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
    let le32 = |data: &[u8], at: usize| {
        u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
    };
    while offset + 4 <= archive.len() && &archive[offset..offset + 4] == b"PK\x03\x04" {
        let crc = le32(archive, offset + 14);
        let compressed_size = le32(archive, offset + 18) as usize;
        let size = le32(archive, offset + 22) as usize;
        let name_len = le16(archive, offset + 26) as usize;
        let name =
            String::from_utf8(archive[offset + 30..offset + 30 + name_len].to_vec()).unwrap();
        let start = offset + 30 + name_len;
        let packed = &archive[start..start + compressed_size];
        let data = match le16(archive, offset + 8) {
            0 => packed.to_vec(),
            _ => inflate_fixed(packed),
        };
        assert_eq!(data.len(), size, "{name} size mismatch");
        assert_eq!(super::deflate::crc32(&data), crc, "{name} CRC mismatch");
        out.insert(name, data);
        offset = start + compressed_size;
    }
    assert!(
        offset + 4 <= archive.len() && &archive[offset..offset + 4] == b"PK\x01\x02",
        "central directory must follow the local entries"
    );
    out
}

fn text_of(part: &[u8]) -> String {
    String::from_utf8(part.to_vec()).unwrap()
}

fn demo_document() -> Document {
    let table = Table {
        id: "t1".to_string(),
        page: None,
        widths: None,
        freeze: Some(Freeze {
            rows: 1,
            columns: 0,
        }),
        rows: vec![
            vec![
                Some(Cell {
                    row_span: 1,
                    col_span: 1,
                    value: None,
                    paragraphs: vec![Paragraph {
                        id: "h1".to_string(),
                        role: "Body".to_string(),
                        text: "Item".to_string(),
                        page: None,
                    }],
                }),
                Some(Cell {
                    row_span: 1,
                    col_span: 1,
                    value: None,
                    paragraphs: vec![Paragraph {
                        id: "h2".to_string(),
                        role: "Body".to_string(),
                        text: "Cost".to_string(),
                        page: None,
                    }],
                }),
            ],
            vec![
                Some(Cell {
                    row_span: 1,
                    col_span: 1,
                    value: None,
                    paragraphs: vec![Paragraph {
                        id: "c1".to_string(),
                        role: "Body".to_string(),
                        text: "Pump".to_string(),
                        page: None,
                    }],
                }),
                Some(Cell {
                    row_span: 1,
                    col_span: 1,
                    value: None,
                    paragraphs: vec![Paragraph {
                        id: "c2".to_string(),
                        role: "Body".to_string(),
                        text: "2.75".to_string(),
                        page: None,
                    }],
                }),
            ],
        ],
    };
    let template = r#"
Page { folio: "Page 1 of 1"; folio-position: bottom-center; }
Page 1 { folio: none; }
Title { font-family: "Source Sans 3", sans-serif; font-size: 24pt; font-weight: 600; line-height: 1.15; next: Body; }
Heading { font-family: "Source Sans 3", sans-serif; font-size: 15pt; font-weight: 600; line-height: 1.25; padding-top: 18pt; marker: "1."; next: Body; }
Body { font-family: "Source Serif 4", serif; font-size: 11pt; line-height: 1.4; padding-bottom: 6pt; }
Reference { padding-left: 22pt; text-indent: -22pt; marker: "[1]"; next: Reference; }
Table {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  line-height: 1.35;
  rule-top: 1pt #1a1d21;
  rule-header: 0.5pt #1a1d21;
  rule-bottom: 1pt #1a1d21;
  rule-rows: 0.25pt #d1d5db;
}
"#;
    Document::new(
        template,
        vec![
            paragraph("p1", "Title", "Pump Station P-3", None),
            paragraph(
                "p2",
                "Body",
                "An assessment with <markup> & \"quotes\".",
                None,
            ),
            paragraph("p3", "Body", "", None),
            Block::Table(table),
            paragraph("p4", "Body", "After the table.", None),
            paragraph("p5", "Heading", "Findings", None),
            paragraph(
                "p6",
                "Body",
                "The pump impeller shows wear.",
                Some("Landscape"),
            ),
            paragraph(
                "p7",
                "Reference",
                "A. Author, Impellers.",
                Some("Landscape"),
            ),
        ],
        vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: "p2".to_string(),
                offset: 5,
            },
            to: MarkPoint {
                id: "p2".to_string(),
                offset: 12,
            },
        }],
    )
}

#[test]
fn exports_a_valid_package_with_every_expected_part() {
    let doc = demo_document();
    let export = export_docx(&doc, &faces()).unwrap();
    let parts = unzip(&export.bytes);

    let expected = [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/document.xml",
        "word/styles.xml",
        "word/settings.xml",
        "word/fontTable.xml",
        "word/_rels/document.xml.rels",
        "word/_rels/fontTable.xml.rels",
        "word/fonts/font0.odttf",
        "word/fonts/font1.odttf",
        "word/fonts/font2.odttf",
        "word/fonts/font3.odttf",
        "word/fonts/font4.odttf",
    ];
    for name in expected {
        assert!(parts.contains_key(name), "missing part {name}");
    }
    // Header/footer parts exist for the folio and the empty counterpart.
    assert!(parts.keys().any(|name| name.ends_with(".ftr")));
    assert!(parts.keys().any(|name| name.ends_with(".hdr")));

    let content_types = text_of(&parts["[Content_Types].xml"]);
    assert!(content_types.contains("obfuscatedFont"));
    assert!(content_types.contains("fontTable+xml"));
    for name in parts.keys() {
        if name.ends_with(".ftr") || name.ends_with(".hdr") {
            assert!(content_types.contains(&format!("PartName=\"/{name}\"")));
        }
    }
}

#[test]
fn document_has_styles_markers_sections_and_escaped_text() {
    let doc = demo_document();
    let export = export_docx(&doc, &faces()).unwrap();
    let parts = unzip(&export.bytes);
    let document = text_of(&parts["word/document.xml"]);

    // Named styles referenced by paragraphs.
    assert!(document.contains("<w:pStyle w:val=\"Title\"/>"));
    assert!(document.contains("<w:pStyle w:val=\"Heading\"/>"));
    // Derived markers, with a tab for the hanging Reference role.
    assert!(document.contains(">1. </w:t>"));
    assert!(document.contains(">[1]</w:t><w:tab/>"));
    // Escaping of markup characters in text.
    assert!(document.contains("&lt;markup&gt; &amp; &quot;quotes&quot;."));
    // Bold mark as a semibold-family run.
    assert!(document.contains("w:ascii=\"Source Serif 4 Semibold\""));
    // Two sections: a paragraph-level break before the landscape run and
    // the body-level final sectPr.
    assert_eq!(document.matches("<w:sectPr>").count(), 2);
    assert!(document.contains("w:orient=\"landscape\""));
    assert!(document.contains("<w:pgSz w:w=\"11906\" w:h=\"16838\"/>"));
    assert!(document.contains("w:top=\"1361\""));
    // The keepNext cancel at the page-kind change.
    assert!(document.contains("<w:keepNext w:val=\"0\"/>"));
    // The titlePg cover suppression from the Page 1 folio rule.
    assert!(document.contains("<w:titlePg/>"));
}

#[test]
fn table_translates_borders_header_and_numeric_alignment() {
    let doc = demo_document();
    let export = export_docx(&doc, &faces()).unwrap();
    let parts = unzip(&export.bytes);
    let document = text_of(&parts["word/document.xml"]);

    assert!(document.contains("<w:tbl>"));
    assert!(document.contains("<w:tblHeader/>"));
    assert!(document.contains("<w:cantSplit/>"));
    // 1pt top rule = 8 eighths; 0.25pt row rules = 2 eighths.
    assert!(document.contains("<w:top w:val=\"single\" w:sz=\"8\""));
    assert!(document.contains("<w:insideH w:val=\"single\" w:sz=\"2\""));
    assert!(document.contains("<w14:numSpacing w14:val=\"tabular\"/>"));
    // Numeric cell right-aligned, text cell left-aligned.
    assert!(document.contains("<w:jc w:val=\"right\"/>"));
    // Table margins folded into the following paragraph's spacing.
    assert!(document.contains("w:before=\"240\""));
    // Heading keeps with the following paragraph (template next rule).
    let styles = text_of(&parts["word/styles.xml"]);
    let heading = styles
        .split("<w:style")
        .find(|chunk| chunk.contains("w:styleId=\"Heading\""))
        .unwrap();
    assert!(heading.contains("<w:keepNext/>"));
    assert!(heading.contains("<w:keepLines/>"));
    assert!(heading.contains("w:lineRule=\"exact\""));
}

#[test]
fn folio_footer_holds_live_page_number_fields() {
    let doc = demo_document();
    let export = export_docx(&doc, &faces()).unwrap();
    let parts = unzip(&export.bytes);
    let footers: Vec<_> = parts
        .iter()
        .filter(|(name, _)| name.ends_with(".ftr"))
        .map(|(_, data)| text_of(data))
        .collect();
    assert!(footers
        .iter()
        .any(|footer| footer.contains("w:instr=\" PAGE \"")));
    assert!(footers
        .iter()
        .any(|footer| footer.contains("w:instr=\" NUMPAGES \"")));
    // The Page 1 cover suppression: a blank first-page footer reference.
    let document = text_of(&parts["word/document.xml"]);
    assert!(document.contains("w:type=\"first\""));
    // The folio's own typography.
    assert!(footers
        .iter()
        .any(|footer| footer.contains("Source Sans 3") && footer.contains("w:val=\"4B5563\"")));
}

#[test]
fn embedded_fonts_are_obfuscated_and_recoverable() {
    let doc = demo_document();
    let provided = faces();
    let export = export_docx(&doc, &provided).unwrap();
    let parts = unzip(&export.bytes);
    let font_table = text_of(&parts["word/fontTable.xml"]);

    assert!(font_table.contains("<w:font w:name=\"Source Serif 4\">"));
    assert!(font_table.contains("<w:altName w:val=\"Palatino Linotype\"/>"));
    assert!(font_table.contains("w:usb0=\"20000287\""));
    assert!(font_table.contains("w:panose1 w:val=\"02040603050405020204\"/"));
    assert!(font_table.contains("w:fontKey=\"{"));
    let semibold = font_table
        .split("<w:font")
        .find(|chunk| chunk.contains("\"Source Serif 4 Semibold\""))
        .unwrap();
    assert!(semibold.contains("w:embedRegular"));

    // Round-trip: XOR the first 32 bytes with the reversed key bytes.
    let rels = text_of(&parts["word/_rels/fontTable.xml.rels"]);
    assert!(rels.contains("Target=\"fonts/font0.odttf\""));
    let part = &parts["word/fonts/font0.odttf"];
    let original = &provided[0].data;
    assert_eq!(&part[32..], &original[32..]);
    assert_ne!(&part[..32], &original[..32]);
    // Reconstructing the serif family's embedRegular key from fontTable.xml
    // (via its relationship id) restores the exact font bytes.
    let serif = font_table
        .split("<w:font w:name=\"Source Serif 4\">")
        .nth(1)
        .unwrap()
        .split("</w:font>")
        .next()
        .unwrap();
    let embed_regular = serif
        .split("<w:embedRegular")
        .nth(1)
        .and_then(|rest| rest.split("/>").next())
        .expect("the serif family embeds its regular face");
    let rid = embed_regular
        .split("r:id=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap()
        .to_string();
    let key = embed_regular
        .split("w:fontKey=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap()
        .to_string();
    let rels = text_of(&parts["word/_rels/fontTable.xml.rels"]);
    let part_name = rels
        .split(&format!("Id=\"{rid}\" "))
        .nth(1)
        .and_then(|rest| rest.split("Target=\"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .expect("rid resolves to a font part");
    let restored = &parts[&format!("word/{part_name}")];
    assert_eq!(super::fonts::obfuscate(restored, &key), original[..]);
}

#[test]
fn exports_without_fonts_warn_instead_of_failing() {
    let doc = demo_document();
    let export = export_docx(&doc, &[]).unwrap();
    let parts = unzip(&export.bytes);
    assert!(parts.contains_key("word/fontTable.xml"));
    assert!(!parts.contains_key("word/_rels/fontTable.xml.rels"));
    assert!(
        export
            .warnings
            .iter()
            .any(|warning| warning.contains("Source Serif 4") && warning.contains("not provided")),
        "{:?}",
        export.warnings
    );
}

#[test]
fn export_is_deterministic() {
    let doc = demo_document();
    let first = export_docx(&doc, &faces()).unwrap();
    let second = export_docx(&doc, &faces()).unwrap();
    assert_eq!(first.bytes, second.bytes);
    assert_eq!(first.warnings, second.warnings);
}

#[test]
fn single_empty_paragraph_exports_one_section() {
    let doc = Document::new(
        DEFAULT_TEMPLATE,
        vec![paragraph("p1", "Body", "", None)],
        vec![],
    );
    let export = export_docx(&doc, &faces()).unwrap();
    let parts = unzip(&export.bytes);
    let document = text_of(&parts["word/document.xml"]);
    assert_eq!(document.matches("<w:sectPr>").count(), 1);
}

#[test]
fn zip_helper_round_trips_parts() {
    // A direct check that the archive writer stores names verbatim (the
    // `[Content_Types].xml` name sorts first only by insertion, which is
    // what Word's convention expects).
    let archive = zip(&[
        ZipPart {
            name: "[Content_Types].xml".to_string(),
            data: b"abc".to_vec(),
            stored: false,
        },
        ZipPart {
            name: "word/document.xml".to_string(),
            data: b"defdefdefdefdefdef".to_vec(),
            stored: false,
        },
    ]);
    let parts = unzip(&archive);
    assert_eq!(parts["[Content_Types].xml"], b"abc");
    assert_eq!(parts["word/document.xml"], b"defdefdefdefdefdef");
}

#[test]
fn marks_survive_a_paragraph_boundary() {
    let doc = Document::new(
        DEFAULT_TEMPLATE.to_string(),
        vec![
            paragraph("a", "Body", "one two", None),
            paragraph("b", "Body", "three four", None),
        ],
        vec![Mark {
            kind: MarkKind::Underline,
            from: MarkPoint {
                id: "a".to_string(),
                offset: 4,
            },
            to: MarkPoint {
                id: "b".to_string(),
                offset: 5,
            },
        }],
    );
    let export = export_docx(&doc, &faces()).unwrap();
    let text = text_of(&unzip(&export.bytes)["word/document.xml"]);
    for word in ["two", "three"] {
        assert!(text.contains(&format!(
            "<w:u w:val=\"single\"/></w:rPr><w:t xml:space=\"preserve\">{word}</w:t>"
        )));
    }
}

#[test]
fn first_page_can_enable_a_folio_in_an_otherwise_unnumbered_section() {
    let doc = Document::new(
        "Page { folio: none; } Page 1 { folio: \"Plate 1\"; folio-position: top-right; } Body {}"
            .to_string(),
        vec![paragraph("p1", "Body", "Test", None)],
        vec![],
    );
    let parts = unzip(&export_docx(&doc, &faces()).unwrap().bytes);
    let body = text_of(&parts["word/document.xml"]);
    assert!(body.contains("<w:headerReference w:type=\"first\""));
    assert!(body.contains("<w:titlePg/>"));
    assert!(parts
        .iter()
        .any(|(name, bytes)| name.ends_with(".hdr") && text_of(bytes).contains("Plate ")));
}

#[test]
fn figures_travel_as_pictures_bound_to_their_caption() {
    use crate::{figure::insert_figure, Template};
    let source =
        "Page { size: A4; orientation: portrait; }\nBody {}\nFigureCaption { keep: previous; }\n";
    let template = Template::parse(source).unwrap();
    let block = |id: &str, role: &str| {
        Block::Paragraph(crate::document::Paragraph {
            id: id.into(),
            role: role.into(),
            text: "Words".into(),
            page: None,
        })
    };
    let doc = Document::new(
        source,
        vec![block("p1", "Body"), block("p2", "FigureCaption")],
        vec![],
    );
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend([0, 0, 0, 200, 0, 0, 0, 100]);
    let svg = b"<svg width=\"200\" height=\"100\"/>";
    let alt = Some("A \"wet\" well".to_string());
    let (doc, _) = insert_figure(&doc, &template, "p1", svg, Some(&png), None, alt).unwrap();
    let out = export_docx(&doc, &[]).unwrap();
    assert!(!out.warnings.iter().any(|w| w.contains("figure")));
    let parts = unzip(&out.bytes);
    let part = |name: &str| parts[name].clone();
    assert_eq!(part("word/media/image1.svg"), svg);
    assert_eq!(part("word/media/image2.png"), png);
    let xml = String::from_utf8(part("word/document.xml")).unwrap();
    assert!(xml.contains("<w:pPr><w:keepNext/><w:spacing"));
    assert!(xml.contains("cx=\"1905000\" cy=\"952500\""));
    assert!(xml.contains("<a:blip r:embed=\"rIdImage2\">"));
    assert!(xml.contains("r:embed=\"rIdImage1\"/>"));
    assert!(xml.contains("descr=\"A &quot;wet&quot; well\""));
    let rels = String::from_utf8(part("word/_rels/document.xml.rels")).unwrap();
    assert!(rels.contains("relationships/image\" Target=\"media/image2.png\""));
    let types = String::from_utf8(part("[Content_Types].xml")).unwrap();
    assert!(types.contains("Extension=\"svg\"") && types.contains("Extension=\"png\""));

    let (bare, _) = insert_figure(&doc, &template, "p2", svg, None, None, None).unwrap();
    let out = export_docx(&bare, &[]).unwrap();
    assert!(out
        .warnings
        .iter()
        .any(|w| w.contains("without a PNG copy")));
}
