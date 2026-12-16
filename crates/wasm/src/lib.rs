//! Angstrom Text — WASM bridge.
//!
//! Thin `wasm-bindgen` surface over `angstrom-engine`. Every operation is the
//! exact same engine function the CLI calls; this crate only marshals types
//! across the JS boundary. Budget: < 200 KiB gzipped.

use wasm_bindgen::prelude::*;

/// Engine schema version, surfaced for the web shell's telemetry pill.
#[wasm_bindgen]
pub fn document_version() -> u32 {
    angstrom_engine::DOCUMENT_VERSION
}
