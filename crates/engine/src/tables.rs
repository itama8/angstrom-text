//! Rectangular table grid operations.
//!
//! Tables store merged cells at their top-left slot with `None` in covered
//! slots. Grid operations expand spans into an ownership grid, permute slots,
//! then compress back to one owner per rectangle so paragraph identities and
//! mark anchors survive edits.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::clipboard::ClipboardGrid;
use crate::document::{Block, Cell, Document, Freeze, Mark, Paragraph, Table};
use crate::error::EngineError;
use crate::template::Template;

/// Which table axis an operation addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Row,
    Column,
}

/// A table grid operation.
#[derive(Debug, Clone, PartialEq)]
pub enum GridOp {
    /// Insert `count` blank rows or columns at `index` (0..=length).
    Insert {
        axis: Axis,
        index: usize,
        count: usize,
    },
    /// Delete `count` rows or columns starting at `index`.
    Delete {
        axis: Axis,
        index: usize,
        count: usize,
    },
    /// Move a row or column at `index` by `delta`.
    Move {
        axis: Axis,
        index: usize,
        delta: isize,
    },
    /// Merge the rectangle `row..=bottom` x `column..=right` of complete cells.
    Merge {
        row: usize,
        column: usize,
        bottom: usize,
        right: usize,
    },
    /// Split the merged cell whose top-left slot is `(row, column)`.
    Split { row: usize, column: usize },
    /// Clear cell contents and values, keeping spans and the first paragraph's
    /// id and role.
    Clear { cells: Vec<(usize, usize)> },
    /// Set or remove explicit column widths.
    SetWidths(Option<Vec<f64>>),
    /// Set or remove frozen row/column counts.
    SetFreeze(Option<Freeze>),
}

pub(crate) fn normalize_newlines(source: &str) -> String {
    source.replace("\r\n", "\n").replace('\r', "\n")
}

fn table_error(message: impl Into<String>) -> EngineError {
    EngineError::Table {
        message: message.into(),
    }
}

pub(crate) fn block_id(block: &Block) -> &str {
    match block {
        Block::Paragraph(paragraph) => &paragraph.id,
        Block::Table(table) => &table.id,
        Block::Generated(generated) => &generated.id,
        Block::Figure(figure) => &figure.id,
    }
}

pub(crate) fn block_page(block: &Block) -> Option<&str> {
    match block {
        Block::Paragraph(paragraph) => paragraph.page.as_deref(),
        Block::Table(table) => table.page.as_deref(),
        Block::Generated(generated) => generated.page.as_deref(),
        Block::Figure(figure) => figure.page.as_deref(),
    }
}

pub(crate) struct IdAllocator {
    used: HashSet<String>,
    next: usize,
}

impl IdAllocator {
    pub(crate) fn for_document(doc: &Document) -> Self {
        let mut used = HashSet::new();
        for block in &doc.blocks {
            match block {
                Block::Paragraph(paragraph) => {
                    used.insert(paragraph.id.clone());
                }
                Block::Table(table) => {
                    used.insert(table.id.clone());
                    for row in &table.rows {
                        for cell in row.iter().flatten() {
                            for paragraph in &cell.paragraphs {
                                used.insert(paragraph.id.clone());
                            }
                        }
                    }
                }
                Block::Generated(generated) => {
                    used.insert(generated.id.clone());
                }
                Block::Figure(figure) => {
                    used.insert(figure.id.clone());
                }
            }
        }
        Self { used, next: 0 }
    }

    pub(crate) fn next(&mut self, prefix: &str) -> String {
        loop {
            self.next += 1;
            let candidate = format!("{prefix}{}", self.next);
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
        }
    }
}

fn blank_cell(alloc: &mut IdAllocator) -> Cell {
    Cell {
        row_span: 1,
        col_span: 1,
        value: None,
        paragraphs: vec![Paragraph {
            id: alloc.next("p"),
            role: "Body".to_string(),
            text: String::new(),
            page: None,
        }],
    }
}

fn find_table_index(doc: &Document, table_id: &str) -> Result<usize, EngineError> {
    doc.blocks
        .iter()
        .position(|block| matches!(block, Block::Table(table) if table.id == table_id))
        .ok_or_else(|| EngineError::NotFound {
            message: format!("unknown table id '{table_id}'"),
        })
}

/// Insert a table after the top-level block `after_id`.
///
/// New cells get unique paragraph IDs, `Body` role, and inherit the page of
/// the block they follow so a table joins its section.
pub fn insert_table(
    doc: &Document,
    template: &Template,
    after_id: &str,
    grid: &ClipboardGrid,
) -> Result<Document, EngineError> {
    doc.validate(template)?;
    let index = doc
        .blocks
        .iter()
        .position(|block| block_id(block) == after_id)
        .ok_or_else(|| EngineError::NotFound {
            message: format!("unknown insertion target '{after_id}'"),
        })?;

    let mut alloc = IdAllocator::for_document(doc);
    let table_id = alloc.next("t");
    let page = block_page(&doc.blocks[index]).map(str::to_string);

    let mut rows = Vec::with_capacity(grid.len());
    for row in grid {
        let mut out_row = Vec::with_capacity(row.len());
        for slot in row {
            match slot {
                None => out_row.push(None),
                Some(clip) => {
                    let text = normalize_newlines(&clip.text);
                    let paragraphs = text
                        .split('\n')
                        .map(|line| Paragraph {
                            id: alloc.next("p"),
                            role: "Body".to_string(),
                            text: line.to_string(),
                            page: None,
                        })
                        .collect();
                    out_row.push(Some(Cell {
                        row_span: clip.row_span,
                        col_span: clip.col_span,
                        value: clip.value.clone(),
                        paragraphs,
                    }));
                }
            }
        }
        rows.push(out_row);
    }

    let mut next = doc.clone();
    next.blocks.insert(
        index + 1,
        Block::Table(Table {
            id: table_id,
            page,
            widths: None,
            freeze: None,
            rows,
        }),
    );
    next.validate(template)?;
    Ok(next)
}

/// What replacing a cell's text did to its paragraphs and inline marks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellEditReport {
    /// Number of paragraphs in the cell before the write.
    pub paragraphs_before: usize,
    /// Number of paragraphs in the cell after the write.
    pub paragraphs_after: usize,
    /// How many old paragraphs a whole-cell write removed (always
    /// `removed_paragraph_ids.len()`).
    pub paragraphs_removed: usize,
    /// IDs of old paragraphs that no longer exist after the write.
    pub removed_paragraph_ids: Vec<String>,
    /// Marks whose endpoint in a surviving paragraph moved with the old text
    /// because that text survived intact at one position in the new text.
    pub marks_moved: usize,
    /// Marks dropped because the old text could not be located unambiguously
    /// in the new text, or because their paragraph was removed.
    pub marks_dropped: usize,
    /// Paragraph IDs that lost at least one mark (surviving rewritten
    /// paragraphs and removed paragraphs that carried marks).
    pub dropped_mark_paragraph_ids: Vec<String>,
}

impl CellEditReport {
    /// Whether any inline mark would be lost by this write.
    pub fn loses_marks(&self) -> bool {
        self.marks_dropped > 0
    }
}

enum ParagraphMove {
    Keep,
    Shift(usize),
    Drop,
}

/// Replace a cell's text, retaining its span and surviving paragraph IDs and
/// clearing the old scalar value.
///
/// Paragraphs are matched by position: the Nth new paragraph keeps the Nth
/// old paragraph's ID and role, extra new paragraphs get fresh IDs, and old
/// paragraphs with no new counterpart are removed. Inline marks anchored in a
/// surviving paragraph move with its old text when that text appears exactly
/// once in the new text (for example a prefix insertion); marks on rewritten
/// or removed paragraphs are dropped. Use [`set_cell_with_report`] to learn
/// which marks moved or were dropped and how many paragraphs were removed.
pub fn set_cell(
    doc: &Document,
    template: &Template,
    table_id: &str,
    row: usize,
    column: usize,
    text: &str,
) -> Result<Document, EngineError> {
    set_cell_with_report(doc, template, table_id, row, column, text).map(|(next, _)| next)
}

/// Like [`set_cell`], also returning a [`CellEditReport`] describing removed
/// paragraphs and moved or dropped inline marks.
pub fn set_cell_with_report(
    doc: &Document,
    template: &Template,
    table_id: &str,
    row: usize,
    column: usize,
    text: &str,
) -> Result<(Document, CellEditReport), EngineError> {
    doc.validate(template)?;
    let table_index = find_table_index(doc, table_id)?;
    let Block::Table(table) = &doc.blocks[table_index] else {
        unreachable!()
    };
    let row_count = table.rows.len();
    let column_count = table.rows.iter().map(Vec::len).max().unwrap_or(0);
    let cell = table
        .rows
        .get(row)
        .and_then(|line| line.get(column))
        .and_then(Option::as_ref)
        .ok_or_else(|| {
            let dims = format!(
                "table '{}' has {} row{} x {} column{}",
                table.id,
                row_count,
                if row_count == 1 { "" } else { "s" },
                column_count,
                if column_count == 1 { "" } else { "s" },
            );
            if row < row_count && column < column_count {
                table_error(format!(
                    "{dims}; cell (row {}, column {}) is covered by a merged cell",
                    row + 1,
                    column + 1
                ))
            } else {
                table_error(format!(
                    "{dims}; cell (row {}, column {}) is out of range",
                    row + 1,
                    column + 1
                ))
            }
        })?;

    let normalized = normalize_newlines(text);
    let existing = cell
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if existing == normalized {
        let count = cell.paragraphs.len();
        return Ok((
            doc.clone(),
            CellEditReport {
                paragraphs_before: count,
                paragraphs_after: count,
                ..CellEditReport::default()
            },
        ));
    }

    let mut alloc = IdAllocator::for_document(doc);
    let old_paragraphs: Vec<(String, String)> = cell
        .paragraphs
        .iter()
        .map(|paragraph| (paragraph.id.clone(), paragraph.text.clone()))
        .collect();
    let paragraphs: Vec<Paragraph> = normalized
        .split('\n')
        .enumerate()
        .map(|(index, line)| {
            let previous = cell.paragraphs.get(index);
            Paragraph {
                id: previous
                    .map(|paragraph| paragraph.id.clone())
                    .unwrap_or_else(|| alloc.next("p")),
                role: previous
                    .map(|paragraph| paragraph.role.clone())
                    .unwrap_or_else(|| "Body".to_string()),
                text: line.to_string(),
                page: None,
            }
        })
        .collect();

    // Decide what happens to marks anchored in each old paragraph.
    let mut actions: Vec<(String, ParagraphMove)> = Vec::with_capacity(old_paragraphs.len());
    let mut removed_paragraph_ids = Vec::new();
    for (index, (id, old_text)) in old_paragraphs.iter().enumerate() {
        let action = match paragraphs.get(index) {
            None => {
                removed_paragraph_ids.push(id.clone());
                ParagraphMove::Drop
            }
            Some(paragraph) if paragraph.text == *old_text || old_text.is_empty() => {
                ParagraphMove::Keep
            }
            Some(paragraph) => {
                let mut matches = paragraph.text.match_indices(old_text.as_str());
                match (matches.next(), matches.next()) {
                    (Some((byte, _)), None) => {
                        ParagraphMove::Shift(paragraph.text[..byte].encode_utf16().count())
                    }
                    _ => ParagraphMove::Drop,
                }
            }
        };
        actions.push((id.clone(), action));
    }
    let action_for = |id: &str| -> Option<&ParagraphMove> {
        actions
            .iter()
            .find(|(paragraph_id, _)| paragraph_id == id)
            .map(|(_, action)| action)
    };

    let mut marks_moved = 0usize;
    let mut marks_dropped = 0usize;
    let mut dropped_mark_paragraph_ids: Vec<String> = Vec::new();
    let mut next_marks: Vec<Mark> = Vec::with_capacity(doc.marks.len());
    for mark in &doc.marks {
        let from_action = action_for(&mark.from.id);
        let to_action = action_for(&mark.to.id);
        if from_action.is_none() && to_action.is_none() {
            next_marks.push(mark.clone());
            continue;
        }
        let drops = matches!(from_action, Some(ParagraphMove::Drop))
            || matches!(to_action, Some(ParagraphMove::Drop));
        if drops {
            marks_dropped += 1;
            for point in [&mark.from, &mark.to] {
                if matches!(action_for(&point.id), Some(ParagraphMove::Drop))
                    && !dropped_mark_paragraph_ids.contains(&point.id)
                {
                    dropped_mark_paragraph_ids.push(point.id.clone());
                }
            }
            continue;
        }
        let mut moved = mark.clone();
        let mut shifted = false;
        if let Some(ParagraphMove::Shift(shift)) = action_for(&moved.from.id) {
            if *shift > 0 {
                moved.from.offset += shift;
                shifted = true;
            }
        }
        if let Some(ParagraphMove::Shift(shift)) = action_for(&moved.to.id) {
            if *shift > 0 {
                moved.to.offset += shift;
                shifted = true;
            }
        }
        if shifted {
            marks_moved += 1;
        }
        next_marks.push(moved);
    }

    let mut rows = table.rows.clone();
    rows[row][column] = Some(Cell {
        row_span: cell.row_span,
        col_span: cell.col_span,
        value: None,
        paragraphs: paragraphs.clone(),
    });

    let mut next = doc.clone();
    next.blocks[table_index] = Block::Table(Table {
        id: table.id.clone(),
        page: table.page.clone(),
        widths: table.widths.clone(),
        freeze: table.freeze,
        rows,
    });
    next.marks = next_marks;
    next.validate(template)?;
    let report = CellEditReport {
        paragraphs_before: old_paragraphs.len(),
        paragraphs_after: paragraphs.len(),
        paragraphs_removed: removed_paragraph_ids.len(),
        removed_paragraph_ids,
        marks_moved,
        marks_dropped,
        dropped_mark_paragraph_ids,
    };
    Ok((next, report))
}

#[derive(Debug, Clone, Copy)]
struct CellRect {
    top: usize,
    left: usize,
    bottom: usize,
    right: usize,
    count: usize,
}

fn cell_rects(grid: &[Vec<usize>], cell_count: usize) -> Vec<Option<CellRect>> {
    let mut rects = vec![None; cell_count];
    for (r, row) in grid.iter().enumerate() {
        for (c, &id) in row.iter().enumerate() {
            if id == usize::MAX {
                continue;
            }
            match &mut rects[id] {
                None => {
                    rects[id] = Some(CellRect {
                        top: r,
                        left: c,
                        bottom: r,
                        right: c,
                        count: 1,
                    });
                }
                Some(rect) => {
                    rect.bottom = r;
                    rect.right = rect.right.max(c);
                    rect.count += 1;
                }
            }
        }
    }
    rects
}

/// Apply a grid operation to table `table_id` and return the validated result.
pub fn apply_grid(
    doc: &Document,
    template: &Template,
    table_id: &str,
    op: &GridOp,
) -> Result<Document, EngineError> {
    doc.validate(template)?;
    let table_index = find_table_index(doc, table_id)?;
    let Block::Table(table) = &doc.blocks[table_index] else {
        unreachable!()
    };
    let mut alloc = IdAllocator::for_document(doc);

    let height = table.rows.len();
    let mut width = table.rows[0].len();
    let dims = format!(
        "table '{table_id}' has {height} row{} x {width} column{}",
        if height == 1 { "" } else { "s" },
        if width == 1 { "" } else { "s" }
    );
    let mut grid: Vec<Vec<usize>> = vec![vec![usize::MAX; width]; height];
    let mut cells: Vec<Cell> = Vec::new();
    let mut old_paragraph_ids: HashSet<String> = HashSet::new();
    for (r, row) in table.rows.iter().enumerate() {
        for (c, slot) in row.iter().enumerate() {
            let Some(cell) = slot else {
                continue;
            };
            for paragraph in &cell.paragraphs {
                old_paragraph_ids.insert(paragraph.id.clone());
            }
            let id = cells.len();
            cells.push(cell.clone());
            for line in grid.iter_mut().skip(r).take(cell.row_span) {
                for slot in line.iter_mut().skip(c).take(cell.col_span) {
                    *slot = id;
                }
            }
        }
    }

    let mut widths = table.widths.clone();
    let mut freeze = table.freeze;
    let mut cleared_paragraph_ids: HashSet<String> = HashSet::new();

    match op {
        GridOp::SetWidths(next_widths) => {
            widths = next_widths.clone();
        }
        GridOp::SetFreeze(next_freeze) => {
            freeze = *next_freeze;
        }
        GridOp::Merge {
            row,
            column,
            bottom,
            right,
        } => {
            if row > bottom || column > right || *bottom >= height || *right >= width {
                return Err(table_error(format!(
                    "{dims}; merge range (row {}, column {})..(row {}, column {}) is out of bounds or reversed",
                    row + 1,
                    column + 1,
                    bottom + 1,
                    right + 1
                )));
            }
            let rects = cell_rects(&grid, cells.len());
            let mut unique: Vec<usize> = Vec::new();
            for line in grid.iter().take(*bottom + 1).skip(*row) {
                for &id in line.iter().take(*right + 1).skip(*column) {
                    let Some(rect) = rects[id] else {
                        return Err(table_error("missing cell"));
                    };
                    if rect.top < *row
                        || rect.left < *column
                        || rect.bottom > *bottom
                        || rect.right > *right
                    {
                        return Err(table_error("select complete cells"));
                    }
                    if !unique.contains(&id) {
                        unique.push(id);
                    }
                }
            }
            if unique.len() < 2 {
                return Ok(doc.clone());
            }
            let top_id = grid[*row][*column];
            let mut merged = cells[top_id].clone();
            merged.paragraphs = unique
                .iter()
                .flat_map(|&id| cells[id].paragraphs.iter().cloned())
                .collect();
            merged.value = None;
            cells[top_id] = merged;
            for line in grid.iter_mut().take(*bottom + 1).skip(*row) {
                for slot in line.iter_mut().take(*right + 1).skip(*column) {
                    *slot = top_id;
                }
            }
        }
        GridOp::Split { row, column } => {
            if *row >= height || *column >= width {
                return Err(table_error(format!(
                    "{dims}; split target (row {}, column {}) is out of range",
                    row + 1,
                    column + 1
                )));
            }
            let id = grid[*row][*column];
            let rects = cell_rects(&grid, cells.len());
            let Some(rect) = rects[id] else {
                return Err(table_error("missing cell"));
            };
            if rect.top != *row || rect.left != *column {
                return Err(table_error("split target is not a cell origin"));
            }
            for (y, line) in grid.iter_mut().enumerate().take(rect.bottom + 1).skip(*row) {
                for (x, slot) in line
                    .iter_mut()
                    .enumerate()
                    .take(rect.right + 1)
                    .skip(*column)
                {
                    if y == *row && x == *column {
                        continue;
                    }
                    let fresh = cells.len();
                    cells.push(blank_cell(&mut alloc));
                    *slot = fresh;
                }
            }
        }
        GridOp::Clear { cells: targets } => {
            let mut unique: Vec<usize> = Vec::new();
            for &(row, column) in targets {
                if row >= height || column >= width {
                    return Err(table_error(format!(
                        "{dims}; clear target (row {}, column {}) is out of range",
                        row + 1,
                        column + 1
                    )));
                }
                let id = grid[row][column];
                if !unique.contains(&id) {
                    unique.push(id);
                }
            }
            for id in unique {
                let old = cells[id].clone();
                for paragraph in &old.paragraphs {
                    cleared_paragraph_ids.insert(paragraph.id.clone());
                }
                let first = &old.paragraphs[0];
                cells[id] = Cell {
                    row_span: old.row_span,
                    col_span: old.col_span,
                    value: None,
                    paragraphs: vec![Paragraph {
                        id: first.id.clone(),
                        role: first.role.clone(),
                        text: String::new(),
                        page: first.page.clone(),
                    }],
                };
            }
        }
        GridOp::Insert { axis, index, count } => match axis {
            Axis::Row => {
                if *index > grid.len() {
                    return Ok(doc.clone());
                }
                for _ in 0..*count {
                    let mut new_row = Vec::with_capacity(width);
                    for x in 0..width {
                        let left = if *index > 0 {
                            Some(grid[index - 1][x])
                        } else {
                            None
                        };
                        let right = grid.get(*index).map(|line| line[x]);
                        let id = match (left, right) {
                            (Some(id), Some(other)) if id == other => id,
                            _ => {
                                let id = cells.len();
                                cells.push(blank_cell(&mut alloc));
                                id
                            }
                        };
                        new_row.push(id);
                    }
                    grid.insert(*index, new_row);
                }
                freeze = freeze.map(|value| Freeze {
                    rows: grid.len().min(value.rows),
                    columns: width.min(value.columns),
                });
            }
            Axis::Column => {
                if *index > width {
                    return Ok(doc.clone());
                }
                for _ in 0..*count {
                    for line in &mut grid {
                        let left = if *index > 0 {
                            Some(line[index - 1])
                        } else {
                            None
                        };
                        let right = line.get(*index).copied();
                        let id = match (left, right) {
                            (Some(id), Some(other)) if id == other => id,
                            _ => {
                                let id = cells.len();
                                cells.push(blank_cell(&mut alloc));
                                id
                            }
                        };
                        line.insert(*index, id);
                    }
                    width += 1;
                    if let Some(widths) = &mut widths {
                        widths.insert(*index, 120.0);
                    }
                }
                freeze = freeze.map(|value| Freeze {
                    rows: grid.len().min(value.rows),
                    columns: width.min(value.columns),
                });
            }
        },
        GridOp::Delete { axis, index, count } => match axis {
            Axis::Row => {
                if *index > grid.len() {
                    return Ok(doc.clone());
                }
                if *count >= grid.len() {
                    return Err(table_error("keep at least one row and column"));
                }
                if *index < grid.len() && *count > 0 {
                    let end = index.saturating_add(*count).min(grid.len());
                    grid.drain(*index..end);
                }
                freeze = freeze.map(|value| Freeze {
                    rows: grid.len().min(value.rows),
                    columns: width.min(value.columns),
                });
            }
            Axis::Column => {
                if *index > width {
                    return Ok(doc.clone());
                }
                if *count >= width {
                    return Err(table_error("keep at least one row and column"));
                }
                if *index < width && *count > 0 {
                    let end = index.saturating_add(*count).min(width);
                    for line in &mut grid {
                        line.drain(*index..end);
                    }
                    if let Some(widths) = &mut widths {
                        widths.drain(*index..end);
                    }
                    width -= end - *index;
                }
                freeze = freeze.map(|value| Freeze {
                    rows: grid.len().min(value.rows),
                    columns: width.min(value.columns),
                });
            }
        },
        GridOp::Move { axis, index, delta } => match axis {
            Axis::Row => {
                if *index > grid.len() {
                    return Ok(doc.clone());
                }
                let target = *index as isize + *delta;
                if target < 0 || target >= grid.len() as isize {
                    return Ok(doc.clone());
                }
                if *index < grid.len() {
                    let row = grid.remove(*index);
                    grid.insert(target as usize, row);
                }
                freeze = freeze.map(|value| Freeze {
                    rows: grid.len().min(value.rows),
                    columns: width.min(value.columns),
                });
            }
            Axis::Column => {
                if *index > width {
                    return Ok(doc.clone());
                }
                let target = *index as isize + *delta;
                if target < 0 || target >= width as isize {
                    return Ok(doc.clone());
                }
                if *index < width {
                    for line in &mut grid {
                        let item = line.remove(*index);
                        line.insert(target as usize, item);
                    }
                    if let Some(widths) = &mut widths {
                        let item = widths.remove(*index);
                        widths.insert(target as usize, item);
                    }
                }
                freeze = freeze.map(|value| Freeze {
                    rows: grid.len().min(value.rows),
                    columns: width.min(value.columns),
                });
            }
        },
    }

    let rects = cell_rects(&grid, cells.len());
    let mut rows: Vec<Vec<Option<Cell>>> = Vec::with_capacity(grid.len());
    let mut surviving_ids: HashSet<String> = HashSet::new();
    for (r, row) in grid.iter().enumerate() {
        let mut out_row = Vec::with_capacity(row.len());
        for (c, &id) in row.iter().enumerate() {
            let Some(rect) = rects[id] else {
                return Err(table_error("missing cell"));
            };
            let row_span = rect.bottom - rect.top + 1;
            let col_span = rect.right - rect.left + 1;
            if row_span * col_span != rect.count {
                return Err(table_error("split merged cells first"));
            }
            if r == rect.top && c == rect.left {
                let mut cell = cells[id].clone();
                cell.row_span = row_span;
                cell.col_span = col_span;
                for paragraph in &cell.paragraphs {
                    surviving_ids.insert(paragraph.id.clone());
                }
                out_row.push(Some(cell));
            } else {
                out_row.push(None);
            }
        }
        rows.push(out_row);
    }

    let removed: HashSet<String> = old_paragraph_ids
        .into_iter()
        .filter(|id| !surviving_ids.contains(id) || cleared_paragraph_ids.contains(id))
        .collect();

    let mut next = doc.clone();
    next.blocks[table_index] = Block::Table(Table {
        id: table.id.clone(),
        page: table.page.clone(),
        widths,
        freeze,
        rows,
    });
    next.marks
        .retain(|mark| !removed.contains(&mark.from.id) && !removed.contains(&mark.to.id));
    next.validate(template)?;
    Ok(next)
}

fn value_usize(value: &Value, key: &str) -> Result<usize, String> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|number| usize::try_from(number).ok())
        .ok_or_else(|| format!("missing or invalid '{key}'"))
}

fn value_usize_or(value: &Value, keys: &[&str]) -> Result<usize, String> {
    for key in keys {
        if let Some(number) = value
            .get(*key)
            .and_then(Value::as_u64)
            .and_then(|number| usize::try_from(number).ok())
        {
            return Ok(number);
        }
    }
    Err(format!("missing or invalid '{}'", keys[0]))
}

fn parse_axis(value: &Value) -> Result<Axis, String> {
    match value.get("axis").and_then(Value::as_str) {
        Some("row") => Ok(Axis::Row),
        Some("column") => Ok(Axis::Column),
        _ => Err("axis must be \"row\" or \"column\"".to_string()),
    }
}

fn parse_grid_op_value(value: &Value) -> Result<GridOp, String> {
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing grid op 'type'".to_string())?;
    match kind {
        "insert" => Ok(GridOp::Insert {
            axis: parse_axis(value)?,
            index: value_usize(value, "index")?,
            count: value.get("count").and_then(Value::as_u64).unwrap_or(1) as usize,
        }),
        "delete" => Ok(GridOp::Delete {
            axis: parse_axis(value)?,
            index: value_usize(value, "index")?,
            count: value.get("count").and_then(Value::as_u64).unwrap_or(1) as usize,
        }),
        "move" => Ok(GridOp::Move {
            axis: parse_axis(value)?,
            index: value_usize(value, "index")?,
            delta: value
                .get("delta")
                .and_then(Value::as_i64)
                .ok_or_else(|| "missing or invalid 'delta'".to_string())?
                as isize,
        }),
        "merge" => Ok(GridOp::Merge {
            row: value_usize_or(value, &["row", "r"])?,
            column: value_usize_or(value, &["column", "c"])?,
            bottom: value_usize(value, "bottom")?,
            right: value_usize(value, "right")?,
        }),
        "split" => Ok(GridOp::Split {
            row: value_usize_or(value, &["row", "r"])?,
            column: value_usize_or(value, &["column", "c"])?,
        }),
        "clear" => {
            let cells = value
                .get("cells")
                .and_then(Value::as_array)
                .ok_or_else(|| "missing 'cells'".to_string())?
                .iter()
                .map(|pair| {
                    let pair = pair
                        .as_array()
                        .ok_or_else(|| "cells must be [row, column] pairs".to_string())?;
                    if pair.len() != 2 {
                        return Err("cells must be [row, column] pairs".to_string());
                    }
                    let row = pair[0]
                        .as_u64()
                        .ok_or_else(|| "invalid cell row".to_string())?
                        as usize;
                    let column = pair[1]
                        .as_u64()
                        .ok_or_else(|| "invalid cell column".to_string())?
                        as usize;
                    Ok((row, column))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(GridOp::Clear { cells })
        }
        "widths" => {
            let widths = match value.get("widths") {
                None | Some(Value::Null) => None,
                Some(Value::Array(items)) => Some(
                    items
                        .iter()
                        .map(|item| {
                            item.as_f64()
                                .ok_or_else(|| "widths must be numbers".to_string())
                        })
                        .collect::<Result<Vec<_>, String>>()?,
                ),
                Some(_) => return Err("widths must be an array or null".to_string()),
            };
            Ok(GridOp::SetWidths(widths))
        }
        "freeze" => {
            // Both `{"type":"freeze","rows":1,"columns":0}` and the nested
            // `{"type":"freeze","freeze":{"rows":1,"columns":0}}` are accepted;
            // a missing axis defaults to 0 and `null` clears the freeze.
            let freeze = match value.get("freeze") {
                Some(Value::Null) => None,
                Some(object) => Some(Freeze {
                    rows: value_usize(object, "rows")?,
                    columns: value_usize(object, "columns")?,
                }),
                None => {
                    let rows = value.get("rows").and_then(Value::as_u64);
                    let columns = value.get("columns").and_then(Value::as_u64);
                    match (rows, columns) {
                        (None, None) => None,
                        (rows, columns) => Some(Freeze {
                            rows: rows.unwrap_or(0) as usize,
                            columns: columns.unwrap_or(0) as usize,
                        }),
                    }
                }
            };
            Ok(GridOp::SetFreeze(freeze))
        }
        other => Err(format!("unknown grid op '{other}'")),
    }
}

/// Parse a grid operation from JSON.
///
/// Accepted `type` values: `insert`, `delete`, `move`, `merge`, `split`,
/// `clear`, `widths`, `freeze`.
pub fn parse_grid_op_json(source: &str) -> Result<GridOp, EngineError> {
    let value: Value = serde_json::from_str(source).map_err(|err| EngineError::Table {
        message: err.to_string(),
    })?;
    parse_grid_op_value(&value).map_err(|message| EngineError::Table { message })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::read_table_clipboard;
    use crate::document::{CellValue, Mark, MarkKind, MarkPoint};

    fn template() -> Template {
        Template::parse("Body {} Note {}").unwrap()
    }

    fn fixture() -> Document {
        let doc = Document::new(
            "Body {} Note {}",
            vec![Block::Paragraph(Paragraph {
                id: "p1".to_string(),
                role: "Body".to_string(),
                text: "Intro".to_string(),
                page: None,
            })],
            vec![],
        );
        let html = r#"<table>
<tr><th rowspan="1">Stage</th><th colspan="2">Demand (MLD)</th></tr>
<tr><td>001</td><td x:num="2.5">2.50</td><td>4.00</td></tr>
<tr><td>002</td><td x:num="5">5.00</td><td>8.00</td></tr>
</table>"#;
        let grid = read_table_clipboard("", html).unwrap();
        insert_table(&doc, &template(), "p1", &grid).unwrap()
    }

    fn table(doc: &Document) -> &Table {
        let Block::Table(table) = &doc.blocks[1] else {
            panic!("expected table");
        };
        table
    }

    fn table_id(doc: &Document) -> &str {
        &table(doc).id
    }

    fn apply(doc: &Document, op: GridOp) -> Result<Document, EngineError> {
        apply_grid(doc, &template(), table_id(doc), &op)
    }

    #[test]
    fn insert_table_assigns_unique_ids_and_inherits_page() {
        let template = template();
        let doc = Document::new(
            "Body {} Note {}",
            vec![
                Block::Paragraph(Paragraph {
                    id: "p1".to_string(),
                    role: "Body".to_string(),
                    text: "Intro".to_string(),
                    page: Some("Landscape".to_string()),
                }),
                Block::Paragraph(Paragraph {
                    id: "p2".to_string(),
                    role: "Body".to_string(),
                    text: "After".to_string(),
                    page: None,
                }),
            ],
            vec![],
        );
        doc.validate(&template).unwrap();
        let grid = vec![vec![
            Some(crate::clipboard::ClipCell::text("One\nTwo")),
            Some(crate::clipboard::ClipCell {
                text: "2.50".to_string(),
                value: Some(CellValue::Number(2.5)),
                row_span: 1,
                col_span: 1,
            }),
        ]];
        let inserted = insert_table(&doc, &template, "p1", &grid).unwrap();
        assert_eq!(inserted.blocks.len(), 3);
        let Block::Table(table) = &inserted.blocks[1] else {
            panic!("expected table");
        };
        assert_eq!(table.page.as_deref(), Some("Landscape"));
        assert_ne!(table.id, "p1");
        let cell = table.rows[0][0].as_ref().unwrap();
        assert_eq!(cell.paragraphs.len(), 2);
        assert_eq!(cell.paragraphs[0].text, "One");
        assert_eq!(cell.paragraphs[1].text, "Two");
        assert_eq!(
            table.rows[0][1].as_ref().unwrap().value,
            Some(CellValue::Number(2.5))
        );
        let ids: HashSet<_> = inserted
            .blocks
            .iter()
            .flat_map(|block| match block {
                Block::Paragraph(p) => vec![p.id.clone()],
                Block::Table(t) => {
                    let mut v = vec![t.id.clone()];
                    for cell in t.rows.iter().flatten().flatten() {
                        v.extend(cell.paragraphs.iter().map(|p| p.id.clone()));
                    }
                    v
                }
                Block::Generated(g) => vec![g.id.clone()],
                Block::Figure(f) => vec![f.id.clone()],
            })
            .collect();
        assert_eq!(ids.len(), 1 + 1 + 3 + 1);
        assert!(insert_table(&doc, &template, "missing", &grid).is_err());
    }

    #[test]
    fn fixture_has_expected_spans_and_values() {
        let doc = fixture();
        let table = table(&doc);
        assert_eq!(table.rows[0][1].as_ref().unwrap().col_span, 2);
        assert!(table.rows[0][2].is_none());
        assert_eq!(
            table.rows[1][1].as_ref().unwrap().value,
            Some(CellValue::Number(2.5))
        );
        assert_eq!(
            table.rows[1][1].as_ref().unwrap().paragraphs[0].text,
            "2.50"
        );
    }

    #[test]
    fn insert_within_spans_move_delete_and_split_retain_paragraph_identities() {
        let mut doc = fixture();
        let table_before = table(&doc).clone();
        let p = table_before.rows[1][1].as_ref().unwrap().paragraphs[0].clone();
        let Block::Table(table_mut) = &mut doc.blocks[1] else {
            unreachable!()
        };
        table_mut.rows[1][1].as_mut().unwrap().paragraphs[0].role = "Note".to_string();
        doc.marks = vec![Mark {
            kind: MarkKind::Italic,
            from: MarkPoint {
                id: p.id.clone(),
                offset: 0,
            },
            to: MarkPoint {
                id: p.id.clone(),
                offset: 2,
            },
        }];
        doc.validate(&template()).unwrap();

        let wider = apply(
            &doc,
            GridOp::Insert {
                axis: Axis::Column,
                index: 2,
                count: 1,
            },
        )
        .unwrap();
        assert_eq!(
            table(&wider).rows[0][1].as_ref().unwrap().col_span,
            3,
            "inserting inside a merged cell extends its span"
        );

        let expected_moved_cell = table(&doc).rows[1][1].clone();
        let moved = apply(
            &wider,
            GridOp::Move {
                axis: Axis::Row,
                index: 1,
                delta: 1,
            },
        )
        .unwrap();
        assert_eq!(table(&moved).rows[2][1], expected_moved_cell);

        let narrower = apply(
            &moved,
            GridOp::Delete {
                axis: Axis::Column,
                index: 2,
                count: 1,
            },
        )
        .unwrap();
        let split = apply(&narrower, GridOp::Split { row: 0, column: 1 }).unwrap();
        assert_eq!(
            table(&split).rows[0][2].as_ref().unwrap().paragraphs[0].text,
            ""
        );

        let merged = apply(
            &split,
            GridOp::Merge {
                row: 1,
                column: 1,
                bottom: 2,
                right: 2,
            },
        )
        .unwrap();
        let merged_cell = table(&merged).rows[1][1].as_ref().unwrap();
        assert_eq!(merged_cell.paragraphs.len(), 4);
        assert_eq!(merged_cell.paragraphs[2].id, p.id);
        assert_eq!(merged_cell.value, None);
        assert_eq!(merged.marks, doc.marks);

        let cleared = apply(
            &merged,
            GridOp::Clear {
                cells: vec![(1, 1)],
            },
        )
        .unwrap();
        assert!(cleared.marks.is_empty());
        let cleared_cell = table(&cleared).rows[1][1].as_ref().unwrap();
        assert_eq!(cleared_cell.paragraphs.len(), 1);
        assert_eq!(cleared_cell.paragraphs[0].text, "");
        assert_eq!(cleared_cell.paragraphs[0].role, "Body");

        // Widths/freeze validation rejects bad values.
        assert!(apply(&cleared, GridOp::SetWidths(Some(vec![-1.0, 100.0, 100.0]))).is_err());
        assert!(apply(&cleared, GridOp::SetWidths(Some(vec![100.0]))).is_err());
        assert!(apply(&cleared, GridOp::SetWidths(Some(vec![100.0, 100.0, 100.0]))).is_ok());
    }

    #[test]
    fn merge_requires_complete_cells_and_clears_value() {
        let doc = fixture();
        // Selecting only part of the merged header cell is rejected.
        assert!(apply(
            &doc,
            GridOp::Merge {
                row: 0,
                column: 0,
                bottom: 1,
                right: 1,
            }
        )
        .is_err());

        let merged = apply(
            &doc,
            GridOp::Merge {
                row: 0,
                column: 1,
                bottom: 1,
                right: 2,
            },
        )
        .unwrap();
        let cell = table(&merged).rows[0][1].as_ref().unwrap();
        assert_eq!(cell.row_span, 2);
        assert_eq!(cell.col_span, 2);
        assert_eq!(cell.paragraphs.len(), 3);
        assert_eq!(cell.paragraphs[0].text, "Demand (MLD)");
        assert_eq!(cell.paragraphs[1].text, "2.50");
        assert_eq!(cell.paragraphs[2].text, "4.00");
        assert_eq!(cell.value, None);
        assert!(table(&merged).rows[0][2].is_none());
        assert!(table(&merged).rows[1][1].is_none());
        assert!(table(&merged).rows[1][2].is_none());

        // Merging a single cell is a no-op returning the same document.
        let noop = apply(
            &doc,
            GridOp::Merge {
                row: 0,
                column: 0,
                bottom: 0,
                right: 0,
            },
        )
        .unwrap();
        assert_eq!(noop, doc);
    }

    #[test]
    fn delete_and_move_keep_grid_rectangular_and_clamp_freeze() {
        let doc = fixture();
        let frozen = apply(
            &doc,
            GridOp::SetFreeze(Some(Freeze {
                rows: 2,
                columns: 2,
            })),
        )
        .unwrap();
        assert_eq!(
            table(&frozen).freeze,
            Some(Freeze {
                rows: 2,
                columns: 2
            })
        );

        let deleted = apply(
            &frozen,
            GridOp::Delete {
                axis: Axis::Row,
                index: 1,
                count: 1,
            },
        )
        .unwrap();
        assert_eq!(table(&deleted).rows.len(), 2);
        assert_eq!(
            table(&deleted).freeze,
            Some(Freeze {
                rows: 2,
                columns: 2
            })
        );

        assert!(apply(
            &doc,
            GridOp::Delete {
                axis: Axis::Row,
                index: 0,
                count: 3
            }
        )
        .is_err());
        assert!(apply(
            &doc,
            GridOp::Delete {
                axis: Axis::Column,
                index: 0,
                count: 3
            }
        )
        .is_err());

        // Out-of-range moves are no-ops.
        let noop = apply(
            &doc,
            GridOp::Move {
                axis: Axis::Row,
                index: 0,
                delta: 3,
            },
        )
        .unwrap();
        assert_eq!(noop, doc);

        let moved = apply(
            &doc,
            GridOp::Move {
                axis: Axis::Row,
                index: 0,
                delta: 1,
            },
        )
        .unwrap();
        assert_eq!(
            table(&moved).rows[0][0].as_ref().unwrap().paragraphs[0].text,
            "001"
        );
        assert_eq!(table(&moved).rows[1][1].as_ref().unwrap().col_span, 2);

        // Moving part of a merged cell out of its span is rejected.
        assert!(apply(
            &doc,
            GridOp::Move {
                axis: Axis::Column,
                index: 2,
                delta: -2,
            },
        )
        .is_err());
    }

    #[test]
    fn set_cell_replaces_text_preserves_identity_value_and_surviving_marks() {
        let doc = fixture();
        let cell_before = table(&doc).rows[1][1].as_ref().unwrap().clone();
        let paragraph_id = cell_before.paragraphs[0].id.clone();
        let mut doc_with_mark = doc.clone();
        doc_with_mark.marks = vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: paragraph_id.clone(),
                offset: 0,
            },
            to: MarkPoint {
                id: paragraph_id.clone(),
                offset: 2,
            },
        }];
        // "2.50" survives at the start of the new text: the mark stays put.
        let (edited, report) = set_cell_with_report(
            &doc_with_mark,
            &template(),
            table_id(&doc),
            1,
            1,
            "2.50 revised",
        )
        .unwrap();
        let cell = table(&edited).rows[1][1].as_ref().unwrap();
        assert_eq!(cell.paragraphs[0].text, "2.50 revised");
        assert_eq!(cell.paragraphs[0].id, paragraph_id);
        assert_eq!(cell.paragraphs[0].role, "Body");
        assert_eq!(cell.value, None);
        assert_eq!(edited.marks.len(), 1);
        assert_eq!(edited.marks[0].from.offset, 0);
        assert_eq!(edited.marks[0].to.offset, 2);
        assert_eq!(report.marks_moved, 0);
        assert_eq!(report.marks_dropped, 0);
        assert_eq!(report.paragraphs_removed, 0);

        // Unchanged text returns the document unchanged.
        let (same, report) =
            set_cell_with_report(&edited, &template(), table_id(&doc), 1, 1, "2.50 revised")
                .unwrap();
        assert_eq!(same, edited);
        assert_eq!(report.marks_dropped, 0);
        assert!(report.removed_paragraph_ids.is_empty());

        // Multi-line replacement keeps surviving ids and allocates new ones.
        let multiline = set_cell(&doc, &template(), table_id(&doc), 1, 1, "a\r\nb\nc").unwrap();
        let cell = table(&multiline).rows[1][1].as_ref().unwrap();
        assert_eq!(cell.paragraphs.len(), 3);
        assert_eq!(cell.paragraphs[0].id, paragraph_id);
        assert_eq!(cell.paragraphs[1].text, "b");
        assert_eq!(cell.paragraphs[2].text, "c");

        assert!(set_cell(&doc, &template(), table_id(&doc), 0, 2, "x").is_err());
        assert!(set_cell(&doc, &template(), "missing", 0, 0, "x").is_err());
    }

    #[test]
    fn deleting_row_drops_marks_anchored_in_removed_cells() {
        let doc = fixture();
        let paragraph_id = table(&doc).rows[2][0].as_ref().unwrap().paragraphs[0]
            .id
            .clone();
        let mut marked = doc.clone();
        marked.marks = vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: paragraph_id.clone(),
                offset: 0,
            },
            to: MarkPoint {
                id: paragraph_id,
                offset: 3,
            },
        }];
        marked.validate(&template()).unwrap();
        let deleted = apply(
            &marked,
            GridOp::Delete {
                axis: Axis::Row,
                index: 2,
                count: 1,
            },
        )
        .unwrap();
        assert!(deleted.marks.is_empty());
    }

    #[test]
    fn freeze_accepts_flat_and_nested_forms_and_clears() {
        let flat = parse_grid_op_json(r#"{"type":"freeze","rows":1}"#).unwrap();
        assert!(matches!(
            flat,
            GridOp::SetFreeze(Some(Freeze {
                rows: 1,
                columns: 0
            }))
        ));
        let nested =
            parse_grid_op_json(r#"{"type":"freeze","freeze":{"rows":2,"columns":1}}"#).unwrap();
        assert!(matches!(
            nested,
            GridOp::SetFreeze(Some(Freeze {
                rows: 2,
                columns: 1
            }))
        ));
        let cleared = parse_grid_op_json(r#"{"type":"freeze","freeze":null}"#).unwrap();
        assert!(matches!(cleared, GridOp::SetFreeze(None)));
        let empty = parse_grid_op_json(r#"{"type":"freeze"}"#).unwrap();
        assert!(matches!(empty, GridOp::SetFreeze(None)));
        let missing_type = parse_grid_op_json(r#"{"op":"freeze","rows":1}"#);
        assert!(missing_type.unwrap_err().to_string().contains("'type'"));
    }

    #[test]
    fn set_cell_error_names_table_dimensions_and_cell() {
        let doc = fixture();
        let template = template();
        let err = set_cell(&doc, &template, "t1", 3, 1, "x")
            .unwrap_err()
            .to_string();
        assert!(err.contains("table 't1' has 3 rows x 3 columns"), "{err}");
        assert!(
            err.contains("cell (row 4, column 2) is out of range"),
            "{err}"
        );
        // (row 1, column 3) is covered by the header's colspan=2 merge.
        let err = set_cell(&doc, &template, "t1", 0, 2, "x")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("cell (row 1, column 3) is covered by a merged cell"),
            "{err}"
        );
    }

    #[test]
    fn set_cell_moves_marks_with_surviving_text_and_reports_drops() {
        let doc = fixture();
        let cell_before = table(&doc).rows[1][0].as_ref().unwrap().clone();
        let paragraph_id = cell_before.paragraphs[0].id.clone();
        // Make the first cell's paragraph "Flow" so prefix insertion is easy.
        let mut_doc = |text: &str| {
            let mut d = doc.clone();
            d.blocks[1] = {
                let Block::Table(t) = &d.blocks[1] else {
                    unreachable!()
                };
                let mut t = t.clone();
                t.rows[1][0].as_mut().unwrap().paragraphs[0].text = text.to_string();
                Block::Table(t)
            };
            d
        };
        let flow = mut_doc("Flow");
        let marked = |mut d: Document| {
            d.marks = vec![Mark {
                kind: MarkKind::Bold,
                from: MarkPoint {
                    id: paragraph_id.clone(),
                    offset: 0,
                },
                to: MarkPoint {
                    id: paragraph_id.clone(),
                    offset: 4,
                },
            }];
            d
        };
        let doc_marked = marked(flow.clone());

        // "Peak Flow": "Flow" survives once at offset 5.
        let (prefixed, report) =
            set_cell_with_report(&doc_marked, &template(), table_id(&doc), 1, 0, "Peak Flow")
                .unwrap();
        assert_eq!(report.marks_moved, 1);
        assert_eq!(report.marks_dropped, 0);
        assert_eq!(report.dropped_mark_paragraph_ids, Vec::<String>::new());
        assert_eq!(prefixed.marks[0].from.offset, 5);
        assert_eq!(prefixed.marks[0].to.offset, 9);

        // "Peak flow" (rewritten word): mark dropped and reported.
        let (rewritten, report) =
            set_cell_with_report(&doc_marked, &template(), table_id(&doc), 1, 0, "Peak flow")
                .unwrap();
        assert_eq!(report.marks_moved, 0);
        assert_eq!(report.marks_dropped, 1);
        assert_eq!(
            report.dropped_mark_paragraph_ids,
            vec![paragraph_id.clone()]
        );
        assert!(rewritten.marks.is_empty());

        // Unchanged "Flow" keeps the mark (existing no-op behaviour).
        let (same, report) =
            set_cell_with_report(&doc_marked, &template(), table_id(&doc), 1, 0, "Flow").unwrap();
        assert_eq!(same, doc_marked);
        assert_eq!(report.marks_dropped, 0);
        assert_eq!(report.marks_moved, 0);
    }

    #[test]
    fn set_cell_reports_removed_paragraphs_and_their_marks() {
        let doc = fixture();
        let cell_before = table(&doc).rows[1][0].as_ref().unwrap().clone();
        let first_id = cell_before.paragraphs[0].id.clone();
        // Build a three-paragraph cell with a mark on the first paragraph.
        let mut multi = doc.clone();
        {
            let Block::Table(t) = &mut multi.blocks[1] else {
                unreachable!()
            };
            let cell = t.rows[1][0].as_mut().unwrap();
            cell.paragraphs = vec![
                Paragraph {
                    id: first_id.clone(),
                    role: "Body".to_string(),
                    text: "one".to_string(),
                    page: None,
                },
                Paragraph {
                    id: "cell-b".to_string(),
                    role: "Body".to_string(),
                    text: "two".to_string(),
                    page: None,
                },
                Paragraph {
                    id: "cell-c".to_string(),
                    role: "Body".to_string(),
                    text: "three".to_string(),
                    page: None,
                },
            ];
        }
        multi.marks = vec![Mark {
            kind: MarkKind::Bold,
            from: MarkPoint {
                id: first_id.clone(),
                offset: 0,
            },
            to: MarkPoint {
                id: first_id.clone(),
                offset: 3,
            },
        }];
        // A whole-cell write to one paragraph removes the other two.
        let (revised, report) =
            set_cell_with_report(&multi, &template(), table_id(&doc), 1, 0, "Revised").unwrap();
        assert_eq!(report.paragraphs_before, 3);
        assert_eq!(report.paragraphs_after, 1);
        assert_eq!(report.paragraphs_removed, 2);
        assert_eq!(report.removed_paragraph_ids, vec!["cell-b", "cell-c"]);
        assert_eq!(report.marks_dropped, 1);
        assert_eq!(report.dropped_mark_paragraph_ids, vec![first_id.clone()]);
        assert!(revised.marks.is_empty());

        // Inserting text at the start of one paragraph keeps the other
        // paragraphs and the mark on the surviving word.
        let (kept, report) = set_cell_with_report(
            &multi,
            &template(),
            table_id(&doc),
            1,
            0,
            "revised one\ntwo\nthree",
        )
        .unwrap();
        assert_eq!(report.paragraphs_removed, 0);
        assert_eq!(report.marks_dropped, 0);
        assert_eq!(report.marks_moved, 1);
        let cell = table(&kept).rows[1][0].as_ref().unwrap();
        assert_eq!(cell.paragraphs.len(), 3);
        assert_eq!(cell.paragraphs[1].id, "cell-b");
        assert_eq!(kept.marks[0].from.offset, 8);
        assert_eq!(kept.marks[0].to.offset, 11);
    }
}
