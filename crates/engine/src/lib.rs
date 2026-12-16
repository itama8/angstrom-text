//! Angstrom Text — pure Rust typesetting document engine.
//!
//! Invariants:
//! - No filesystem, network, or browser calls. Every operation is a pure
//!   function of `(&Document, Op) -> Result<Document, EngineError>` (or a
//!   derived view).
//! - The `.omakase` v2 document stores words only; page breaks, marker
//!   numbers, and geometry are always derived.

/// Semantic version of the `.omakase` document schema handled by this engine.
pub const DOCUMENT_VERSION: u32 = 2;

/// A validated `.omakase` v2 document (blocks, marks, template source).
///
/// Placeholder type while the engine is scaffolded; the real model lands in
/// `document.rs`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Document {
    pub version: u32,
    pub template: String,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            version: DOCUMENT_VERSION,
            template: String::new(),
        }
    }
}

/// Errors produced by engine operations (parse, validation, edits).
///
/// Placeholder; the real error enum lands with `document.rs`.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineError {
    /// Placeholder variant; remove when real variants land.
    NotYetImplemented,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_document_uses_schema_v2() {
        let doc = Document::default();
        assert_eq!(doc.version, DOCUMENT_VERSION);
    }
}
