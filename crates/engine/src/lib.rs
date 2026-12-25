//! Angstrom Text — pure Rust typesetting document engine.
//!
//! Invariants:
//! - No filesystem, network, or browser calls. Every operation is a pure
//!   function of `(&Document, Op) -> Result<Document, EngineError>` (or a
//!   derived view).
//! - The `.angst` v2 document stores words only; page breaks, marker
//!   numbers, and geometry are always derived.

pub mod angst;
pub mod assist;
pub mod clipboard;
pub mod document;
pub mod docx;
pub mod draft;
pub mod editing;
pub mod error;
pub mod figure;
pub mod flow;
pub mod generated;
pub mod markers;
pub mod pages;
pub mod table_style;
pub mod tables;
pub mod template;

pub use angst::{dual_view_mismatch, export_angst, read_angst, NATIVE_PART};
pub use assist::{
    check as check_rules, complete as complete_rule, move_rule, next_value as next_rule_value,
    press as press_rule_key, rule_blocks, tidy as tidy_rules, Edit as RuleEdit, Look as RuleLook,
    Offer as RuleOffer, Problem as RuleProblem, RuleBlock,
};
pub use clipboard::{
    parse_tsv, read_table_clipboard, write_table_clipboard, ClipCell, ClipboardGrid,
    TableClipboard, MAX_CELLS, MAX_INPUT_CHARS,
};
pub use document::{
    apply_template, apply_template_with_report, insert_generated, insert_paragraph, set_page,
    set_paragraph_text, set_paragraph_text_with_report, style_block, toggle_mark, validate, Block,
    Cell, CellValue, Document, Figure, Freeze, Generated, GeneratedKind, Mark, MarkKind, MarkPoint,
    PageRename, PageReset, Paragraph, RoleFallback, RoleRename, Table, TemplateContext,
    TemplateMigration, TextEditReport, MIGRATION_SAMPLE_LIMIT,
};
pub use docx::{export_docx, DocxExport, FontFace};
pub use draft::{check as check_draft, check_all as check_draft_all, Diagnostic};
pub use editing::{replace_range, split_paragraph};
pub use error::{EngineError, Span, ValidationCode, ValidationError};
pub use figure::{figure_box, insert_figure, inspect_image, ImageKind, MAX_IMAGE_BYTES};
pub use flow::{
    at_top, reflow, resume, shift, FlowSource, FlowState, Keep, MeasuredBlock, Page, Position,
    WIDOW_LINES,
};
pub use generated::{entries as generated_entries, role_level as toc_role_level, GeneratedEntry};
pub use markers::{
    counter_parent, digit_path, marker_prefix, number_blocks, outer_path, parse_marker,
};
pub use pages::{
    format_folio, px, snap, Folio, FolioPosition, Orientation, PageRule, PageSetup, PaperSize,
    Sheet, GAP_MM, MARGIN_MM,
};
pub use table_style::{
    continued_label, normalize_table_property, TableStyle, CONTINUED, TABLE_DEFAULTS,
    TABLE_PROPERTIES,
};
pub use tables::{
    apply_grid, insert_table, parse_grid_op_json, set_cell, set_cell_with_report, Axis,
    CellEditReport, GridOp,
};
pub use template::{
    parse as parse_template, StyleRule, Template, DEFAULT_TEMPLATE, STYLE_PROPERTIES,
    TEMPLATE_PROPERTIES,
};

/// Semantic version of the `.angst` document schema handled by this engine.
pub const DOCUMENT_VERSION: u32 = 2;
