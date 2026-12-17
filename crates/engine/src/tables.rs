//! Rectangular table grid operations.
//!
//! Tables store merged cells at their top-left slot with `None` in covered
//! slots. Grid operations expand spans into an ownership grid, permute slots,
//! then compress back to one owner per rectangle so paragraph identities and
//! mark anchors survive edits.

use std::collections::HashSet;

use serde_json::Value;

use crate::clipboard::ClipboardGrid;
use crate::document::{Block, Cell, Document, Freeze, Paragraph, Table};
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

fn block_id(block: &Block) -> &str {
    match block {
        Block::Paragraph(paragraph) => &paragraph.id,
        Block::Table(table) => &table.id,
    }
}

fn block_page(block: &Block) -> Option<&str> {
    match block {
        Block::Paragraph(paragraph) => paragraph.page.as_deref(),
        Block::Table(table) => table.page.as_deref(),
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

/// Replace a cell's text, retaining its span and surviving paragraph IDs and
/// roles. Clears the old scalar value and marks anchored in that cell.
pub fn set_cell(
    doc: &Document,
    template: &Template,
    table_id: &str,
    row: usize,
    column: usize,
    text: &str,
) -> Result<Document, EngineError> {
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
        return Ok(doc.clone());
    }

    let mut alloc = IdAllocator::for_document(doc);
    let removed: HashSet<String> = cell
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.id.clone())
        .collect();
    let paragraphs = normalized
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

    let mut rows = table.rows.clone();
    rows[row][column] = Some(Cell {
        row_span: cell.row_span,
        col_span: cell.col_span,
        value: None,
        paragraphs,
    });

    let mut next = doc.clone();
    next.blocks[table_index] = Block::Table(Table {
        id: table.id.clone(),
        page: table.page.clone(),
        widths: table.widths.clone(),
        freeze: table.freeze,
        rows,
    });
    next.marks
        .retain(|mark| !removed.contains(&mark.from.id) && !removed.contains(&mark.to.id));
    next.validate(template)?;
    Ok(next)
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
    fn set_cell_replaces_text_preserves_identity_and_clears_value_and_marks() {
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
        let edited = set_cell(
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
        assert!(edited.marks.is_empty());

        // Unchanged text returns the document unchanged.
        let same = set_cell(&edited, &template(), table_id(&doc), 1, 1, "2.50 revised").unwrap();
        assert_eq!(same, edited);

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
}
