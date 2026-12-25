//! Text editing over document flows: replace a range and split a paragraph.
//!
//! These are the operations behind a single editing surface. A range in the
//! prose flow may span many top-level paragraphs (and any tables between
//! them); a range inside a table cell stays inside one cell paragraph.
//! Offsets are UTF-16 code units, as everywhere else in the document model.
//!
//! Mark mapping rules (deterministic, documented for the editor):
//! - points before the edited range keep their position;
//! - points inside the range, or exactly at its start, move to the end of the
//!   inserted text — so text typed right after a mark joins it ("sticky end")
//!   while text typed right before a mark does not;
//! - points after the range shift by the length change and, when they were in
//!   the range's last paragraph, move into the first paragraph;
//! - marks that collapse to empty, or whose paragraphs were deleted, are
//!   dropped.

use crate::document::{Block, Document, Mark, MarkPoint, Paragraph, TemplateContext};
use crate::error::{EngineError, ValidationCode};

/// Where a paragraph lives in the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Top-level paragraph at this block index.
    Top(usize),
    /// Paragraph `index` of the cell at `(row, column)` in table block `block`.
    Cell {
        block: usize,
        row: usize,
        column: usize,
        index: usize,
    },
}

fn locate(doc: &Document, id: &str) -> Option<Place> {
    for (block_index, block) in doc.blocks.iter().enumerate() {
        match block {
            Block::Paragraph(paragraph) => {
                if paragraph.id == id {
                    return Some(Place::Top(block_index));
                }
            }
            Block::Table(table) => {
                for (row, cells) in table.rows.iter().enumerate() {
                    for (column, slot) in cells.iter().enumerate() {
                        let Some(cell) = slot else { continue };
                        if let Some(index) = cell.paragraphs.iter().position(|p| p.id == id) {
                            return Some(Place::Cell {
                                block: block_index,
                                row,
                                column,
                                index,
                            });
                        }
                    }
                }
            }
            Block::Generated(_) | Block::Figure(_) => {}
        }
    }
    None
}

fn paragraph_at(doc: &Document, place: Place) -> &Paragraph {
    match place {
        Place::Top(index) => match &doc.blocks[index] {
            Block::Paragraph(paragraph) => paragraph,
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => {
                unreachable!("located top-level paragraph")
            }
        },
        Place::Cell {
            block,
            row,
            column,
            index,
        } => match &doc.blocks[block] {
            Block::Table(table) => {
                &table.rows[row][column]
                    .as_ref()
                    .expect("located cell")
                    .paragraphs[index]
            }
            Block::Paragraph(_) | Block::Generated(_) | Block::Figure(_) => {
                unreachable!("located cell paragraph")
            }
        },
    }
}

fn paragraph_at_mut(doc: &mut Document, place: Place) -> &mut Paragraph {
    match place {
        Place::Top(index) => match &mut doc.blocks[index] {
            Block::Paragraph(paragraph) => paragraph,
            Block::Table(_) | Block::Generated(_) | Block::Figure(_) => {
                unreachable!("located top-level paragraph")
            }
        },
        Place::Cell {
            block,
            row,
            column,
            index,
        } => match &mut doc.blocks[block] {
            Block::Table(table) => {
                &mut table.rows[row][column]
                    .as_mut()
                    .expect("located cell")
                    .paragraphs[index]
            }
            Block::Paragraph(_) | Block::Generated(_) | Block::Figure(_) => {
                unreachable!("located cell paragraph")
            }
        },
    }
}

/// Byte index of a UTF-16 offset, or `None` when out of range or inside a
/// surrogate pair.
fn utf16_to_byte(text: &str, offset: usize) -> Option<usize> {
    let mut units = 0usize;
    for (index, ch) in text.char_indices() {
        if units == offset {
            return Some(index);
        }
        units += ch.len_utf16();
        if units > offset {
            return None;
        }
    }
    (units == offset).then_some(text.len())
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn not_found(id: &str) -> EngineError {
    EngineError::NotFound {
        message: format!("unknown paragraph id '{id}'"),
    }
}

fn bad_offset(point: &MarkPoint, path: &str) -> EngineError {
    EngineError::validation(
        ValidationCode::InvalidMarkEndpoint,
        format!(
            "offset {} is not a character boundary in paragraph '{}'",
            point.offset, point.id
        ),
        path,
    )
}

fn no_newlines(text: &str) -> Result<(), EngineError> {
    if text.contains(['\n', '\r']) {
        return Err(EngineError::validation(
            ValidationCode::ParagraphContainsNewline,
            "inserted text must not contain '\\n' or '\\r'",
            "text",
        ));
    }
    Ok(())
}

/// Order key of a point in the prose flow (top-level block index, offset).
fn prose_key(doc: &Document, point: &MarkPoint) -> Option<(usize, usize)> {
    match locate(doc, &point.id)? {
        Place::Top(index) => Some((index, point.offset)),
        Place::Cell { .. } => None,
    }
}

/// Drop marks that are empty or reversed after an edit, using `doc` order.
fn retain_ordered_marks(doc: &mut Document) {
    let mut marks = std::mem::take(&mut doc.marks);
    marks.retain(
        |mark| match (locate(doc, &mark.from.id), locate(doc, &mark.to.id)) {
            (Some(Place::Top(a)), Some(Place::Top(b))) => {
                (a, mark.from.offset) < (b, mark.to.offset)
            }
            // Same-cell marks are ordered by paragraph index, then offset.
            (
                Some(Place::Cell {
                    block: b1,
                    row: r1,
                    column: c1,
                    index: i1,
                }),
                Some(Place::Cell {
                    block: b2,
                    row: r2,
                    column: c2,
                    index: i2,
                }),
            ) => (b1, r1, c1) == (b2, r2, c2) && (i1, mark.from.offset) < (i2, mark.to.offset),
            _ => false,
        },
    );
    doc.marks = marks;
}

/// Replace the text between `from` and `to` with `text` (no line breaks).
///
/// In the prose flow the range may span several top-level paragraphs: the
/// first paragraph keeps its id, role, and page; it receives the text after
/// `to`; every block after it up to and including `to`'s paragraph (tables
/// too) is removed. Inside a table cell both points must name the same
/// paragraph. Marks are mapped as documented in the module docs.
pub fn replace_range(
    doc: &Document,
    template: &impl TemplateContext,
    from: &MarkPoint,
    to: &MarkPoint,
    text: &str,
) -> Result<Document, EngineError> {
    doc.validate(template)?;
    no_newlines(text)?;
    let from_place = locate(doc, &from.id).ok_or_else(|| not_found(&from.id))?;
    let to_place = locate(doc, &to.id).ok_or_else(|| not_found(&to.id))?;
    let from_text = &paragraph_at(doc, from_place).text;
    let to_text = &paragraph_at(doc, to_place).text;
    let from_byte =
        utf16_to_byte(from_text, from.offset).ok_or_else(|| bad_offset(from, "from"))?;
    let to_byte = utf16_to_byte(to_text, to.offset).ok_or_else(|| bad_offset(to, "to"))?;

    let ordered = match (from_place, to_place) {
        (Place::Top(a), Place::Top(b)) => (a, from.offset) <= (b, to.offset),
        (Place::Cell { .. }, Place::Cell { .. }) if from.id == to.id => from.offset <= to.offset,
        _ => {
            return Err(EngineError::validation(
                ValidationCode::MarkDifferentFlows,
                "range endpoints must be in the same text flow (prose or one cell paragraph)",
                "range",
            ))
        }
    };
    if !ordered {
        return Err(EngineError::validation(
            ValidationCode::MarkOutOfOrder,
            "range must be ordered (from <= to)",
            "range",
        ));
    }

    let inserted = utf16_len(text);
    let merged = format!("{}{}{}", &from_text[..from_byte], text, &to_text[to_byte..]);
    let mut next = doc.clone();

    match (from_place, to_place) {
        (Place::Top(first), Place::Top(last)) => {
            let removed_ids: Vec<String> = doc.blocks[first + 1..=last]
                .iter()
                .flat_map(|block| match block {
                    Block::Paragraph(paragraph) => vec![paragraph.id.clone()],
                    Block::Table(table) => table
                        .rows
                        .iter()
                        .flatten()
                        .flatten()
                        .flat_map(|cell| cell.paragraphs.iter().map(|p| p.id.clone()))
                        .collect(),
                    Block::Generated(_) | Block::Figure(_) => vec![],
                })
                .collect();
            let start = (first, from.offset);
            let end = (last, to.offset);
            let map = |point: &MarkPoint| -> Option<MarkPoint> {
                match prose_key(doc, point) {
                    Some(key) if key < start => Some(point.clone()),
                    Some(key) if key <= end => Some(MarkPoint {
                        id: from.id.clone(),
                        offset: from.offset + inserted,
                    }),
                    Some((block, offset)) if block == last => Some(MarkPoint {
                        id: from.id.clone(),
                        offset: from.offset + inserted + (offset - to.offset),
                    }),
                    Some(_) => Some(point.clone()),
                    None => (!removed_ids.contains(&point.id)).then(|| point.clone()),
                }
            };
            next.marks = doc
                .marks
                .iter()
                .filter_map(|mark| {
                    Some(Mark {
                        kind: mark.kind,
                        from: map(&mark.from)?,
                        to: map(&mark.to)?,
                    })
                })
                .collect();
            paragraph_at_mut(&mut next, from_place).text = merged;
            next.blocks.drain(first + 1..=last);
        }
        _ => {
            let id = &from.id;
            let map = |point: &MarkPoint| -> MarkPoint {
                if &point.id != id || point.offset < from.offset {
                    return point.clone();
                }
                let offset = if point.offset <= to.offset {
                    from.offset + inserted
                } else {
                    point.offset - (to.offset - from.offset) + inserted
                };
                MarkPoint {
                    id: id.clone(),
                    offset,
                }
            };
            next.marks = doc
                .marks
                .iter()
                .map(|mark| Mark {
                    kind: mark.kind,
                    from: map(&mark.from),
                    to: map(&mark.to),
                })
                .collect();
            paragraph_at_mut(&mut next, from_place).text = merged;
        }
    }
    retain_ordered_marks(&mut next);
    next.validate(template)?;
    Ok(next)
}

/// Split a top-level paragraph at `at`, moving the text after it into a new
/// paragraph `new_id` with `role` placed right after it (same named page).
///
/// Mark endpoints after the split point move into the new paragraph; a mark
/// starting exactly at the split point moves with the new paragraph while a
/// mark ending there stays in the first one.
pub fn split_paragraph(
    doc: &Document,
    template: &impl TemplateContext,
    at: &MarkPoint,
    new_id: &str,
    role: &str,
) -> Result<Document, EngineError> {
    doc.validate(template)?;
    let Some(Place::Top(index)) = locate(doc, &at.id) else {
        return Err(EngineError::NotFound {
            message: format!("unknown top-level paragraph id '{}'", at.id),
        });
    };
    let paragraph = paragraph_at(doc, Place::Top(index)).clone();
    let byte = utf16_to_byte(&paragraph.text, at.offset).ok_or_else(|| bad_offset(at, "at"))?;

    let mut next = doc.clone();
    let move_point = |point: &MarkPoint, is_start: bool| -> MarkPoint {
        if point.id != at.id {
            return point.clone();
        }
        if point.offset > at.offset || (is_start && point.offset == at.offset) {
            MarkPoint {
                id: new_id.to_string(),
                offset: point.offset - at.offset,
            }
        } else {
            point.clone()
        }
    };
    next.marks = doc
        .marks
        .iter()
        .map(|mark| Mark {
            kind: mark.kind,
            from: move_point(&mark.from, true),
            to: move_point(&mark.to, false),
        })
        .collect();
    paragraph_at_mut(&mut next, Place::Top(index)).text = paragraph.text[..byte].to_string();
    next.blocks.insert(
        index + 1,
        Block::Paragraph(Paragraph {
            id: new_id.to_string(),
            role: role.to_string(),
            text: paragraph.text[byte..].to_string(),
            page: paragraph.page.clone(),
        }),
    );
    retain_ordered_marks(&mut next);
    next.validate(template)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Cell, MarkKind, Table};
    use crate::template::Template;

    fn template() -> Template {
        Template::parse("Body {} Title {} Note {}").unwrap()
    }

    fn para(id: &str, role: &str, text: &str) -> Block {
        Block::Paragraph(Paragraph {
            id: id.to_string(),
            role: role.to_string(),
            text: text.to_string(),
            page: None,
        })
    }

    fn table(id: &str, cell_id: &str, text: &str) -> Block {
        Block::Table(Table {
            id: id.to_string(),
            page: None,
            widths: None,
            freeze: None,
            rows: vec![vec![Some(Cell {
                row_span: 1,
                col_span: 1,
                value: None,
                paragraphs: vec![Paragraph {
                    id: cell_id.to_string(),
                    role: "Body".to_string(),
                    text: text.to_string(),
                    page: None,
                }],
            })]],
        })
    }

    fn pt(id: &str, offset: usize) -> MarkPoint {
        MarkPoint {
            id: id.to_string(),
            offset,
        }
    }

    fn mark(kind: MarkKind, from: MarkPoint, to: MarkPoint) -> Mark {
        Mark { kind, from, to }
    }

    fn text_of(doc: &Document, id: &str) -> String {
        paragraph_at(doc, locate(doc, id).unwrap()).text.clone()
    }

    fn doc() -> Document {
        Document::new(
            "Body {} Title {} Note {}",
            vec![
                para("p1", "Title", "Hello world"),
                para("p2", "Body", "Second line"),
                table("t1", "c1", "Cell text"),
                para("p3", "Note", "Third para"),
            ],
            vec![],
        )
    }

    #[test]
    fn typing_inside_a_paragraph_shifts_later_marks_and_extends_sticky_ends() {
        let mut base = doc();
        base.marks = vec![
            mark(MarkKind::Bold, pt("p1", 0), pt("p1", 5)),
            mark(MarkKind::Italic, pt("p1", 6), pt("p1", 11)),
        ];
        // Typing at offset 5 (end of "Hello") extends the bold mark.
        let next = replace_range(&base, &template(), &pt("p1", 5), &pt("p1", 5), "!!").unwrap();
        assert_eq!(text_of(&next, "p1"), "Hello!! world");
        assert_eq!(
            next.marks[0],
            mark(MarkKind::Bold, pt("p1", 0), pt("p1", 7))
        );
        assert_eq!(
            next.marks[1],
            mark(MarkKind::Italic, pt("p1", 8), pt("p1", 13))
        );
        // Typing right before a mark does not join it.
        let next = replace_range(&base, &template(), &pt("p1", 6), &pt("p1", 6), "x").unwrap();
        assert_eq!(
            next.marks[1],
            mark(MarkKind::Italic, pt("p1", 7), pt("p1", 12))
        );
    }

    #[test]
    fn deleting_within_a_paragraph_drops_collapsed_marks() {
        let mut base = doc();
        base.marks = vec![mark(MarkKind::Bold, pt("p1", 6), pt("p1", 11))];
        let next = replace_range(&base, &template(), &pt("p1", 5), &pt("p1", 11), "").unwrap();
        assert_eq!(text_of(&next, "p1"), "Hello");
        assert!(next.marks.is_empty());
    }

    #[test]
    fn cross_paragraph_replace_merges_and_removes_tables_between() {
        let mut base = doc();
        base.marks = vec![
            mark(MarkKind::Bold, pt("p3", 6), pt("p3", 10)),
            mark(MarkKind::Underline, pt("c1", 0), pt("c1", 4)),
            mark(MarkKind::Italic, pt("p1", 0), pt("p2", 3)),
        ];
        let next = replace_range(&base, &template(), &pt("p1", 6), &pt("p3", 6), "big ").unwrap();
        assert_eq!(next.blocks.len(), 1);
        assert_eq!(text_of(&next, "p1"), "Hello big para");
        let Block::Paragraph(first) = &next.blocks[0] else {
            unreachable!()
        };
        assert_eq!(first.role, "Title");
        assert_eq!(
            next.marks,
            vec![
                mark(MarkKind::Bold, pt("p1", 10), pt("p1", 14)),
                mark(MarkKind::Italic, pt("p1", 0), pt("p1", 10)),
            ]
        );
    }

    #[test]
    fn backspace_at_paragraph_start_merges_with_previous() {
        let base = doc();
        let next = replace_range(&base, &template(), &pt("p1", 11), &pt("p2", 0), "").unwrap();
        assert_eq!(text_of(&next, "p1"), "Hello worldSecond line");
        assert!(locate(&next, "p2").is_none());
        assert!(locate(&next, "c1").is_some());
    }

    #[test]
    fn cell_replace_stays_in_one_paragraph() {
        let mut base = doc();
        base.marks = vec![mark(MarkKind::Bold, pt("c1", 5), pt("c1", 9))];
        let next = replace_range(&base, &template(), &pt("c1", 0), &pt("c1", 4), "A").unwrap();
        assert_eq!(text_of(&next, "c1"), "A text");
        assert_eq!(
            next.marks[0],
            mark(MarkKind::Bold, pt("c1", 2), pt("c1", 6))
        );
        assert!(replace_range(&base, &template(), &pt("c1", 0), &pt("p3", 1), "").is_err());
    }

    #[test]
    fn replace_rejects_reversed_ranges_newlines_and_split_surrogates() {
        let base = doc();
        assert!(replace_range(&base, &template(), &pt("p2", 1), &pt("p1", 1), "").is_err());
        assert!(replace_range(&base, &template(), &pt("p1", 1), &pt("p1", 1), "a\nb").is_err());
        let mut emoji = doc();
        if let Block::Paragraph(p) = &mut emoji.blocks[0] {
            p.text = "a😀b".to_string();
        }
        assert!(replace_range(&emoji, &template(), &pt("p1", 2), &pt("p1", 2), "x").is_err());
        let next = replace_range(&emoji, &template(), &pt("p1", 3), &pt("p1", 3), "x").unwrap();
        assert_eq!(text_of(&next, "p1"), "a😀xb");
    }

    #[test]
    fn split_moves_suffix_and_marks_into_new_paragraph() {
        let mut base = doc();
        if let Block::Paragraph(p) = &mut base.blocks[0] {
            p.page = Some("Landscape".to_string());
        }
        let template =
            Template::parse("Body {} Title {} Note {} Page Landscape { orientation: landscape; }")
                .unwrap();
        base.template =
            "Body {} Title {} Note {} Page Landscape { orientation: landscape; }".into();
        base.marks = vec![
            mark(MarkKind::Bold, pt("p1", 0), pt("p1", 5)),
            mark(MarkKind::Italic, pt("p1", 3), pt("p1", 8)),
            mark(MarkKind::Underline, pt("p1", 6), pt("p1", 11)),
        ];
        let next = split_paragraph(&base, &template, &pt("p1", 6), "p9", "Body").unwrap();
        assert_eq!(text_of(&next, "p1"), "Hello ");
        assert_eq!(text_of(&next, "p9"), "world");
        let Block::Paragraph(new_paragraph) = &next.blocks[1] else {
            unreachable!()
        };
        assert_eq!(new_paragraph.role, "Body");
        assert_eq!(new_paragraph.page.as_deref(), Some("Landscape"));
        assert_eq!(
            next.marks,
            vec![
                mark(MarkKind::Bold, pt("p1", 0), pt("p1", 5)),
                mark(MarkKind::Italic, pt("p1", 3), pt("p9", 2)),
                mark(MarkKind::Underline, pt("p9", 0), pt("p9", 5)),
            ]
        );
    }

    #[test]
    fn split_rejects_cells_duplicate_ids_and_unknown_roles() {
        let base = doc();
        assert!(split_paragraph(&base, &template(), &pt("c1", 1), "p9", "Body").is_err());
        assert!(split_paragraph(&base, &template(), &pt("p1", 1), "p2", "Body").is_err());
        // A role the template does not style is still a valid label.
        let kept = split_paragraph(&base, &template(), &pt("p1", 1), "p9", "Missing").unwrap();
        let Block::Paragraph(kept_paragraph) = &kept.blocks[1] else {
            unreachable!()
        };
        assert_eq!(kept_paragraph.role, "Missing");
        let next = split_paragraph(&base, &template(), &pt("p1", 0), "p9", "Title").unwrap();
        assert_eq!(text_of(&next, "p1"), "");
        assert_eq!(text_of(&next, "p9"), "Hello world");
    }
}
