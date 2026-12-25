//! Derived entries for live generated blocks: table of contents, list of
//! tables, and list of figures. Entries are never stored in the document.

use serde::{Deserialize, Serialize};

use crate::document::{Block, Document, Generated, GeneratedKind};
use crate::markers::number_blocks;
use crate::template::Template;

/// One derived contents/list entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedEntry {
    pub level: usize,
    pub marker: String,
    pub text: String,
    #[serde(rename = "targetId")]
    pub target_id: String,
}

/// Heading role to TOC level.
pub fn role_level(role: &str) -> Option<usize> {
    match role {
        "Heading" | "Chapter" => Some(1),
        "Heading2" | "Subheading" => Some(2),
        "Heading3" => Some(3),
        "Heading4" => Some(4),
        "Heading5" => Some(5),
        _ => None,
    }
}

fn starts_with_word(text: &str, word: &str) -> bool {
    let lower = text.trim_start().to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix(word) else {
        return false;
    };
    rest.is_empty() || rest.starts_with(|ch: char| !ch.is_ascii_alphanumeric())
}

/// Resolve the live entries of the generated block `block_id`.
/// Returns `None` when no generated block has that id.
pub fn entries(doc: &Document, template: &Template, block_id: &str) -> Option<Vec<GeneratedEntry>> {
    let block: &Generated = doc.blocks.iter().find_map(|candidate| match candidate {
        Block::Generated(generated) if generated.id == block_id => Some(generated),
        _ => None,
    })?;

    let roles: Vec<&str> = doc
        .blocks
        .iter()
        .map(|candidate| match candidate {
            Block::Paragraph(paragraph) => paragraph.role.as_str(),
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => "",
        })
        .collect();
    let markers = number_blocks(&roles, template);
    let (from, to) = match &block.levels {
        Some(levels) if levels.len() == 2 => (levels[0], levels[1]),
        _ => (1, 3),
    };
    let label = block.label.as_deref().unwrap_or(match block.kind {
        GeneratedKind::Toc => "",
        GeneratedKind::Lot => "Table",
        GeneratedKind::Lof => "Figure",
    });

    let mut out = Vec::new();
    for (index, candidate) in doc.blocks.iter().enumerate() {
        let Block::Paragraph(paragraph) = candidate else {
            continue;
        };
        let text = paragraph.text.trim();
        if text.is_empty() {
            continue;
        }
        let marker = markers.get(index).cloned().flatten().unwrap_or_default();
        match block.kind {
            GeneratedKind::Toc => {
                let Some(level) = role_level(&paragraph.role) else {
                    continue;
                };
                if level < from || level > to {
                    continue;
                }
                out.push(GeneratedEntry {
                    level,
                    marker,
                    text: text.to_string(),
                    target_id: paragraph.id.clone(),
                });
            }
            GeneratedKind::Lot | GeneratedKind::Lof => {
                let role_matches = match block.kind {
                    GeneratedKind::Lot => paragraph.role == "TableCaption",
                    GeneratedKind::Lof => paragraph.role == "FigureCaption",
                    GeneratedKind::Toc => false,
                };
                let caption_matches = paragraph.role == "Caption"
                    && (starts_with_word(&marker, label) || starts_with_word(text, label));
                if !role_matches && !caption_matches {
                    continue;
                }
                out.push(GeneratedEntry {
                    level: 1,
                    marker,
                    text: text.to_string(),
                    target_id: paragraph.id.clone(),
                });
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{insert_generated, Block, GeneratedKind};
    use crate::template::parse as parse_template;

    fn template() -> Template {
        parse_template(
            r#"
            Body {}
            Heading { marker: "1."; next: Body; }
            Heading2 { marker: "1.1."; next: Body; }
            Heading3 { next: Body; }
            TableCaption { marker: "Table 1:"; }
            FigureCaption { marker: "Figure 1:"; }
            "#,
        )
        .unwrap()
    }

    fn doc() -> Document {
        Document::from_json(
            r##"{
              "version": 2,
              "template": "",
              "blocks": [
                {"type":"paragraph","id":"p1","role":"Heading","text":"Introduction"},
                {"type":"paragraph","id":"p2","role":"Heading2","text":"Background"},
                {"type":"paragraph","id":"p3","role":"TableCaption","text":"Water use"},
                {"type":"paragraph","id":"p4","role":"FigureCaption","text":"Rainfall map"},
                {"type":"paragraph","id":"p5","role":"Heading3","text":"Note"}
              ],
              "marks": []
            }"##,
        )
        .unwrap()
    }

    #[test]
    fn resolves_toc_lot_and_lof_entries_with_markers() {
        let template = template();
        let base = doc();
        let toc = insert_generated(
            &base,
            &template,
            None,
            GeneratedKind::Toc,
            None,
            Some(vec![1, 2]),
            None,
        )
        .unwrap();
        assert!(matches!(toc.blocks[0], Block::Generated(_)));
        let toc_entries = entries(&toc, &template, "gen1").unwrap();
        assert_eq!(toc_entries.len(), 2);
        assert_eq!(toc_entries[0].marker, "1.");
        assert_eq!(toc_entries[0].text, "Introduction");
        assert_eq!(toc_entries[0].level, 1);
        assert_eq!(toc_entries[1].marker, "1.1.");
        assert_eq!(toc_entries[1].text, "Background");
        assert_eq!(toc_entries[1].target_id, "p2");

        let lot = insert_generated(
            &base,
            &template,
            Some("p5"),
            GeneratedKind::Lot,
            Some("List of Tables".to_string()),
            None,
            None,
        )
        .unwrap();
        let lot_entries = entries(&lot, &template, "gen1").unwrap();
        assert_eq!(lot_entries.len(), 1);
        assert_eq!(lot_entries[0].text, "Water use");
        assert_eq!(lot_entries[0].marker, "Table 1:");
        assert_eq!(lot_entries[0].target_id, "p3");

        let lof = insert_generated(
            &base,
            &template,
            Some("p5"),
            GeneratedKind::Lof,
            None,
            None,
            None,
        )
        .unwrap();
        let lof_entries = entries(&lof, &template, "gen1").unwrap();
        assert_eq!(lof_entries.len(), 1);
        assert_eq!(lof_entries[0].text, "Rainfall map");
        assert_eq!(lof_entries[0].target_id, "p4");
    }

    #[test]
    fn rejects_invalid_levels_and_unknown_insertion_targets() {
        let template = template();
        let base = doc();
        let mut bad = base.clone();
        bad.blocks.insert(
            0,
            Block::Generated(crate::document::Generated {
                id: "g".to_string(),
                kind: GeneratedKind::Toc,
                title: None,
                levels: Some(vec![3, 1]),
                label: None,
                page: None,
            }),
        );
        assert!(bad.validate(&template).is_err());
        assert!(insert_generated(
            &base,
            &template,
            Some("missing"),
            GeneratedKind::Toc,
            None,
            None,
            None,
        )
        .is_err());
    }
}
