//! The `.angst` file format on disk.
//!
//! A saved `.angst` file is a Word package (`.docx` content: `word/document.xml`,
//! styles, embedded fonts) that also carries the document's own JSON as a
//! stored part, [`NATIVE_PART`]. Word opens the file as a Word document;
//! Angstrom reads its own part back byte-for-byte, so nothing about the
//! document, its template, or its editing state is lost to the Word view.
//!
//! Plain JSON `.angst` files — what older versions wrote and what the
//! workspace keeps on disk — remain valid input to [`read_angst`].

use crate::document::Document;
use crate::docx::{export_package, DocxExport, FontFace};
use crate::error::EngineError;

/// The zip entry holding the document's native JSON.
pub const NATIVE_PART: &str = "angst/document.json";

const LOCAL_SIGNATURE: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];
const CENTRAL_SIGNATURE: u32 = 0x0201_4B50;
const END_SIGNATURE: u32 = 0x0605_4B50;
const METHOD_STORED: u16 = 0;

fn format_error(message: impl Into<String>) -> EngineError {
    EngineError::Format {
        message: message.into(),
    }
}

/// Export `doc_json` as a dual-format `.angst` file: a Word package with the
/// document's own JSON stored inside. Returns the file bytes and the DOCX
/// fidelity warnings.
pub fn export_angst(doc_json: &str, faces: &[FontFace]) -> Result<DocxExport, EngineError> {
    let doc = Document::from_json(doc_json)?;
    export_package(&doc, faces, Some(doc_json))
}

/// The native JSON of a `.angst` file's bytes: either the stored part of a
/// dual-format package or the UTF-8 text of a plain JSON file.
pub fn read_angst(bytes: &[u8]) -> Result<String, EngineError> {
    let text = if bytes.starts_with(&LOCAL_SIGNATURE) {
        let data = stored_part(bytes, NATIVE_PART)?
            .ok_or_else(|| format_error("this package has no Angstrom document inside"))?;
        String::from_utf8(data)
            .map_err(|_| format_error("the Angstrom document inside this file is not UTF-8"))?
    } else {
        String::from_utf8(bytes.to_vec())
            .map_err(|_| format_error("this file is not an Angstrom document"))?
    };
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, EngineError> {
    bytes
        .get(at..at + 2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .ok_or_else(|| format_error("the file ends in the middle of a zip record"))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, EngineError> {
    bytes
        .get(at..at + 4)
        .map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]))
        .ok_or_else(|| format_error("the file ends in the middle of a zip record"))
}

/// The uncompressed bytes of `name` in a zip archive, or `None` when the
/// archive has no such entry.
fn stored_part(archive: &[u8], name: &str) -> Result<Option<Vec<u8>>, EngineError> {
    // The end record is last, optionally followed by a comment of up to 64 KiB.
    let search_from = archive.len().saturating_sub(22 + 0xFFFF);
    let end = (search_from..archive.len().saturating_sub(21))
        .rev()
        .find(|&at| {
            u32_at(archive, at).ok() == Some(END_SIGNATURE)
                && u16_at(archive, at + 20)
                    .is_ok_and(|comment| at + 22 + comment as usize == archive.len())
        })
        .ok_or_else(|| format_error("this file is not a readable zip package"))?;
    let count = u16_at(archive, end + 10)? as usize;
    let directory = u32_at(archive, end + 16)? as usize;

    let mut at = directory;
    for _ in 0..count {
        if u32_at(archive, at)? != CENTRAL_SIGNATURE {
            return Err(format_error("the zip directory is damaged"));
        }
        let method = u16_at(archive, at + 10)?;
        let compressed_size = u32_at(archive, at + 20)? as usize;
        let name_len = u16_at(archive, at + 28)? as usize;
        let extra_len = u16_at(archive, at + 30)? as usize;
        let comment_len = u16_at(archive, at + 32)? as usize;
        let local_offset = u32_at(archive, at + 42)? as usize;
        let entry_name = archive
            .get(at + 46..at + 46 + name_len)
            .ok_or_else(|| format_error("the zip directory is damaged"))?;
        if entry_name == name.as_bytes() {
            if method != METHOD_STORED {
                return Err(format_error(
                    "the Angstrom document inside this file is compressed; open it in Angstrom and save again",
                ));
            }
            let local_name_len = u16_at(archive, local_offset + 26)? as usize;
            let local_extra_len = u16_at(archive, local_offset + 28)? as usize;
            let start = local_offset + 30 + local_name_len + local_extra_len;
            let data = archive.get(start..start + compressed_size).ok_or_else(|| {
                format_error("the Angstrom document inside this file is cut short")
            })?;
            return Ok(Some(data.to_vec()));
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Block, Document, Paragraph};
    use crate::template::DEFAULT_TEMPLATE;

    fn document_json() -> String {
        let doc = Document::new(
            DEFAULT_TEMPLATE.to_string(),
            vec![
                Block::Paragraph(Paragraph {
                    id: "p1".to_string(),
                    role: "Title".to_string(),
                    text: "Water Supply Proposal".to_string(),
                    page: None,
                }),
                Block::Paragraph(Paragraph {
                    id: "p2".to_string(),
                    role: "Body".to_string(),
                    text: "Alder Street School draws most of its water from the municipal network."
                        .to_string(),
                    page: None,
                }),
            ],
            vec![],
        );
        doc.to_json().unwrap()
    }

    #[test]
    fn dual_format_file_round_trips_the_native_json_exactly() {
        let json = document_json();
        let export = export_angst(&json, &[]).unwrap();
        assert_eq!(&export.bytes[..4], &LOCAL_SIGNATURE);
        // The package is still the Word export, plus the native part.
        assert!(String::from_utf8_lossy(&export.bytes).contains("word/document.xml"));
        assert_eq!(read_angst(&export.bytes).unwrap(), json);
        // And the words survive the Word view too.
        let reread = Document::from_json(&read_angst(&export.bytes).unwrap()).unwrap();
        assert_eq!(reread.to_json().unwrap(), json);
    }

    #[test]
    fn plain_json_files_still_read() {
        let json = document_json();
        assert_eq!(read_angst(json.as_bytes()).unwrap(), json);
    }

    #[test]
    fn a_word_export_without_the_native_part_is_rejected() {
        let doc = Document::from_json(&document_json()).unwrap();
        let bytes = crate::docx::export_docx(&doc, &[]).unwrap().bytes;
        let err = read_angst(&bytes).unwrap_err();
        assert!(err.to_string().contains("no Angstrom document"));
    }

    #[test]
    fn a_damaged_archive_is_rejected_without_panicking() {
        let doc = Document::from_json(&document_json()).unwrap();
        let mut bytes = crate::docx::export_docx(&doc, &[]).unwrap().bytes;
        // A zip with the end record torn off is not a document.
        bytes.truncate(bytes.len() - 5);
        assert!(read_angst(&bytes).is_err());
    }
}
