//! Error types shared across the engine.
//!
//! Every fallible engine operation returns [`EngineError`]. Validation errors
//! carry a stable machine-readable [`ValidationCode`], a human-readable
//! message, and the JSON-style path of the offending value; template errors
//! carry a byte [`Span`] into the template source.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A half-open byte range `[start, end)` into a source string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    /// Create a span covering `start..end`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

/// Machine-readable tag for each document validation invariant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationCode {
    UnsupportedVersion,
    EmptyBlocks,
    InvalidId,
    DuplicateId,
    UnknownRole,
    UnknownPage,
    ParagraphContainsNewline,
    NonRectangularTable,
    MissingCell,
    EmptyCellParagraphs,
    InvalidSpan,
    OverlappingCells,
    InvalidWidths,
    InvalidFreeze,
    InvalidCellValue,
    InvalidGenerated,
    InvalidFigure,
    InvalidMarkEndpoint,
    MarkDifferentFlows,
    MarkOutOfOrder,
}

impl ValidationCode {
    /// Stable kebab-case identifier, suitable for diagnostics and tests.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedVersion => "unsupported-version",
            Self::EmptyBlocks => "empty-blocks",
            Self::InvalidId => "invalid-id",
            Self::DuplicateId => "duplicate-id",
            Self::UnknownRole => "unknown-role",
            Self::UnknownPage => "unknown-page",
            Self::ParagraphContainsNewline => "paragraph-contains-newline",
            Self::NonRectangularTable => "non-rectangular-table",
            Self::MissingCell => "missing-cell",
            Self::EmptyCellParagraphs => "empty-cell-paragraphs",
            Self::InvalidSpan => "invalid-span",
            Self::OverlappingCells => "overlapping-cells",
            Self::InvalidWidths => "invalid-widths",
            Self::InvalidFreeze => "invalid-freeze",
            Self::InvalidCellValue => "invalid-cell-value",
            Self::InvalidGenerated => "invalid-generated",
            Self::InvalidFigure => "invalid-figure",
            Self::InvalidMarkEndpoint => "invalid-mark-endpoint",
            Self::MarkDifferentFlows => "mark-different-flows",
            Self::MarkOutOfOrder => "mark-out-of-order",
        }
    }
}

impl fmt::Display for ValidationCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single document validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    /// Which invariant was violated.
    pub code: ValidationCode,
    /// Human-readable explanation.
    pub message: String,
    /// JSON-style path to the offending value, e.g. `blocks[1].rows[0][1]`.
    pub path: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {} [{}]", self.message, self.path, self.code)
    }
}

/// Errors produced by engine operations (parsing, validation, edits).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// The document violated a `.angst` v2 validation invariant.
    Validation(ValidationError),
    /// Template source could not be parsed or compiled.
    Template { message: String, span: Span },
    /// An operation referenced a block, paragraph, role, page, or cell that
    /// does not exist.
    NotFound { message: String },
    /// JSON input could not be decoded (or encoded) as a document.
    Json {
        message: String,
        line: usize,
        column: usize,
    },
    /// Clipboard content could not be parsed into a table grid.
    Clipboard { message: String },
    /// A table grid operation could not be applied.
    Table { message: String },
    /// A file's bytes could not be read as an Angstrom document.
    Format { message: String },
    /// A picture could not be used.
    Image { message: String },
}

impl EngineError {
    /// Build a validation error.
    pub(crate) fn validation(
        code: ValidationCode,
        message: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self::Validation(ValidationError {
            code,
            message: message.into(),
            path: path.into(),
        })
    }

    /// The validation code, if this is a validation error.
    pub fn validation_code(&self) -> Option<ValidationCode> {
        match self {
            Self::Validation(err) => Some(err.code),
            _ => None,
        }
    }
}

impl From<ValidationError> for EngineError {
    fn from(err: ValidationError) -> Self {
        Self::Validation(err)
    }
}

impl From<serde_json::Error> for EngineError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json {
            message: err.to_string(),
            line: err.line(),
            column: err.column(),
        }
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(err) => write!(f, "invalid document: {err}"),
            Self::Template { message, span } => {
                write!(f, "template error at {span}: {message}")
            }
            Self::NotFound { message } => write!(f, "{message}"),
            Self::Json {
                message,
                line,
                column,
            } => write!(f, "JSON error at {line}:{column}: {message}"),
            Self::Clipboard { message } => write!(f, "clipboard error: {message}"),
            Self::Table { message } => write!(f, "table error: {message}"),
            Self::Format { message } | Self::Image { message } => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for EngineError {}
