//! The six bundled font faces (SIL OFL, see `web/fonts/*-OFL.txt`),
//! compiled into the binary once and shared by `serve` and `export-docx`.

use angstrom_engine::FontFace;

pub(crate) const SERIF_REGULAR: &[u8] =
    include_bytes!("../../../web/fonts/SourceSerif4-Regular.ttf");
pub(crate) const SERIF_ITALIC: &[u8] = include_bytes!("../../../web/fonts/SourceSerif4-It.ttf");
pub(crate) const SERIF_SEMIBOLD: &[u8] =
    include_bytes!("../../../web/fonts/SourceSerif4-Semibold.ttf");
pub(crate) const SERIF_SEMIBOLD_ITALIC: &[u8] =
    include_bytes!("../../../web/fonts/SourceSerif4-SemiboldIt.ttf");
pub(crate) const SANS_REGULAR: &[u8] = include_bytes!("../../../web/fonts/SourceSans3-Regular.ttf");
pub(crate) const SANS_SEMIBOLD: &[u8] =
    include_bytes!("../../../web/fonts/SourceSans3-Semibold.ttf");

/// Every bundled face, in the family/slot shape the DOCX export wants.
pub(crate) fn docx_faces() -> Vec<FontFace> {
    vec![
        FontFace::regular("Source Serif 4", SERIF_REGULAR),
        FontFace::italic_face("Source Serif 4", SERIF_ITALIC),
        FontFace::regular("Source Serif 4 Semibold", SERIF_SEMIBOLD),
        FontFace::italic_face("Source Serif 4 Semibold", SERIF_SEMIBOLD_ITALIC),
        FontFace::regular("Source Sans 3", SANS_REGULAR),
        FontFace::regular("Source Sans 3 Semibold", SANS_SEMIBOLD),
    ]
}
