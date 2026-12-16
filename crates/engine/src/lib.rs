//! Angstrom Text — pure Rust typesetting document engine.
//!
//! Invariants:
//! - No filesystem, network, or browser calls. Every operation is a pure
//!   function of `(&Document, Op) -> Result<Document, EngineError>` (or a
//!   derived view).
//! - The `.omakase` v2 document stores words only; page breaks, marker
//!   numbers, and geometry are always derived.

pub mod document;
pub mod error;

pub use document::{
    validate, Block, Cell, CellValue, Document, Freeze, Mark, MarkKind, MarkPoint, Paragraph,
    Table, TemplateContext,
};
pub use error::{EngineError, Span, ValidationCode, ValidationError};

/// Semantic version of the `.omakase` document schema handled by this engine.
pub const DOCUMENT_VERSION: u32 = 2;
