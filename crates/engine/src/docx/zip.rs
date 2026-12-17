//! Minimal ZIP archive writer for the DOCX package, written from scratch.
//!
//! Every part is stored deflated (method 8) with a fixed 1980-01-01
//! timestamp, so exports are byte-for-byte reproducible. No zip64: the
//! package (six embedded fonts aside) is far below 4 GiB.

use super::deflate::{crc32, deflate};

/// One part of the archive: its zip path and its bytes. `stored` parts are
/// written uncompressed (method 0) so a reader without an inflater can take
/// them straight out of the package.
pub(crate) struct ZipPart {
    pub name: String,
    pub data: Vec<u8>,
    pub stored: bool,
}

const LOCAL_SIGNATURE: u32 = 0x0403_4B50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4B50;
const END_SIGNATURE: u32 = 0x0605_4B50;
const VERSION: u16 = 20; // 2.0 — needed to extract deflated entries
const METHOD_STORED: u16 = 0;
const METHOD_DEFLATE: u16 = 8;
/// 1980-01-01 in MS-DOS form (local time, no source clock available).
const DOS_DATE: u16 = (1 << 5) | 1;
const DOS_TIME: u16 = 0;

/// Build the archive: local entries, central directory, end record.
pub(crate) fn zip(parts: &[ZipPart]) -> Vec<u8> {
    struct Entry {
        name: String,
        crc: u32,
        method: u16,
        compressed: Vec<u8>,
        size: usize,
        offset: usize,
    }

    let mut out = Vec::with_capacity(parts.iter().map(|part| part.data.len() / 3 + 64).sum());
    let mut entries = Vec::with_capacity(parts.len());

    for part in parts {
        let offset = out.len();
        let (method, compressed) = if part.stored {
            (METHOD_STORED, part.data.clone())
        } else {
            (METHOD_DEFLATE, deflate(&part.data))
        };
        let crc = crc32(&part.data);
        out.extend_from_slice(&LOCAL_SIGNATURE.to_le_bytes());
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&DOS_TIME.to_le_bytes());
        out.extend_from_slice(&DOS_DATE.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(part.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(part.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra length
        out.extend_from_slice(part.name.as_bytes());
        out.extend_from_slice(&compressed);
        entries.push(Entry {
            name: part.name.clone(),
            crc,
            method,
            size: part.data.len(),
            compressed,
            offset,
        });
    }

    let directory_offset = out.len();
    for entry in &entries {
        out.extend_from_slice(&CENTRAL_SIGNATURE.to_le_bytes());
        out.extend_from_slice(&VERSION.to_le_bytes()); // made by
        out.extend_from_slice(&VERSION.to_le_bytes()); // needed to extract
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&entry.method.to_le_bytes());
        out.extend_from_slice(&DOS_TIME.to_le_bytes());
        out.extend_from_slice(&DOS_DATE.to_le_bytes());
        out.extend_from_slice(&entry.crc.to_le_bytes());
        out.extend_from_slice(&(entry.compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(entry.size as u32).to_le_bytes());
        out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(&0u16.to_le_bytes()); // comment
        out.extend_from_slice(&0u16.to_le_bytes()); // disk start
        out.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        out.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        out.extend_from_slice(&(entry.offset as u32).to_le_bytes());
        out.extend_from_slice(entry.name.as_bytes());
    }
    let directory_size = out.len() - directory_offset;

    out.extend_from_slice(&END_SIGNATURE.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // this disk
    out.extend_from_slice(&0u16.to_le_bytes()); // disk with directory
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(directory_size as u32).to_le_bytes());
    out.extend_from_slice(&(directory_offset as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length
    out
}

#[cfg(test)]
mod tests {
    use super::super::deflate::inflate_fixed;
    use super::*;

    /// Parse the archive back with the test inflater's deflate decoder and
    /// check names, CRCs and sizes; verifies every structural field we write.
    #[test]
    fn zip_round_trips_and_checksums() {
        let parts = vec![
            ZipPart {
                name: "[Content_Types].xml".to_string(),
                data: b"<?xml version=\"1.0\"?><Types/>".to_vec(),
                stored: false,
            },
            ZipPart {
                name: "word/document.xml".to_string(),
                data: "<doc>hello hello hello hello".repeat(200).into_bytes(),
                stored: false,
            },
            ZipPart {
                name: "word/fonts/font1.odttf".to_string(),
                data: vec![0xAB; 5000],
                stored: false,
            },
            ZipPart {
                name: "angst/document.json".to_string(),
                data: b"{\"version\":2}".to_vec(),
                stored: true,
            },
        ];
        let archive = zip(&parts);
        assert_eq!(&archive[..4], &LOCAL_SIGNATURE.to_le_bytes());

        // Walk local headers.
        let mut offset = 0usize;
        let mut seen = Vec::new();
        while offset < archive.len()
            && archive[offset..].starts_with(&LOCAL_SIGNATURE.to_le_bytes())
        {
            let u16_at = |at: usize| u16::from_le_bytes([archive[at], archive[at + 1]]);
            let u32_at = |at: usize| {
                u32::from_le_bytes([
                    archive[at],
                    archive[at + 1],
                    archive[at + 2],
                    archive[at + 3],
                ])
            };
            let method = u16_at(offset + 8);
            let crc = u32_at(offset + 14);
            let compressed_size = u32_at(offset + 18) as usize;
            let size = u32_at(offset + 22) as usize;
            let name_len = u16_at(offset + 26) as usize;
            let name =
                String::from_utf8(archive[offset + 30..offset + 30 + name_len].to_vec()).unwrap();
            let data_start = offset + 30 + name_len;
            let data = &archive[data_start..data_start + compressed_size];
            let restored = match method {
                METHOD_STORED => data.to_vec(),
                _ => {
                    assert_eq!(method, METHOD_DEFLATE);
                    inflate_fixed(data)
                }
            };
            assert_eq!(restored.len(), size);
            assert_eq!(crc32(&restored), crc);
            seen.push(name);
            offset = data_start + compressed_size;
        }
        // Central directory and end record follow the last local entry.
        assert!(archive[offset..].starts_with(&CENTRAL_SIGNATURE.to_le_bytes()));
        let end = archive.len() - 22;
        assert!(archive[end..].starts_with(&END_SIGNATURE.to_le_bytes()));
        assert_eq!(
            seen,
            parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>()
        );
    }
}
