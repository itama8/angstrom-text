//! Figures: pictures stored inside the document, and the one sizing rule the
//! editor and the Word export share.
//!
//! The document carries the picture's own bytes as a `data:` URI, so a file
//! never depends on images beside it. Geometry stays derived: a figure stores
//! its intrinsic size and an optional width in percent of the text width.

use crate::document::{Block, Document, Figure};
use crate::error::EngineError;
use crate::pages::snap;
use crate::tables::{block_id, block_page, IdAllocator};
use crate::template::Template;

/// Largest picture `insert_figure` accepts, in bytes.
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
/// Allowed `width`, in percent of the text width.
pub const WIDTH_RANGE: [f64; 2] = [10.0, 100.0];
/// Space around a figure in points; the space above drops at a page top.
pub const SPACE_BEFORE_PT: f64 = 10.0;
pub const SPACE_AFTER_PT: f64 = 4.0;
/// Tallest figure as a share of the page, which leaves room for its caption.
const MAX_HEIGHT: f64 = 0.88;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
    Svg,
}

impl ImageKind {
    const ALL: [Self; 3] = [Self::Png, Self::Jpeg, Self::Svg];

    pub const fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Svg => "image/svg+xml",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Svg => "svg",
        }
    }
}

fn image_error(message: impl Into<String>) -> EngineError {
    EngineError::Image {
        message: message.into(),
    }
}

/// Split a `data:image/...;base64,` URI into its kind and base64 text.
pub fn split_uri(uri: &str) -> Option<(ImageKind, &str)> {
    let rest = uri.strip_prefix("data:")?;
    ImageKind::ALL.into_iter().find_map(|kind| {
        let data = rest.strip_prefix(kind.mime())?.strip_prefix(";base64,")?;
        Some((kind, data))
    })
}

/// The picture bytes behind a `data:` URI.
pub fn decode_uri(uri: &str) -> Result<(ImageKind, Vec<u8>), EngineError> {
    let (kind, data) = split_uri(uri)
        .ok_or_else(|| image_error("picture must be a base64 PNG, JPEG or SVG data URI"))?;
    let bytes = decode_base64(data).ok_or_else(|| image_error("picture data is not base64"))?;
    Ok((kind, bytes))
}

pub fn encode_uri(kind: ImageKind, bytes: &[u8]) -> String {
    format!("data:{};base64,{}", kind.mime(), encode_base64(bytes))
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk.iter().enumerate().fold(0u32, |all, (i, &byte)| {
            all | u32::from(byte) << (16 - 8 * i)
        });
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                ALPHABET[(group >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if text.is_empty() || text.len() % 4 != 0 {
        return None;
    }
    let padding = text.iter().rev().take_while(|&&byte| byte == b'=').count();
    if padding > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut group, mut bits) = (0u32, 0u32);
    for &byte in &text[..text.len() - padding] {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        group = group << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((group >> bits) as u8);
        }
    }
    Some(out)
}

/// Kind and intrinsic size in CSS pixels, read from the picture itself.
pub fn inspect_image(bytes: &[u8]) -> Result<(ImageKind, [f64; 2]), EngineError> {
    let (kind, size) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        (ImageKind::Png, png_size(bytes))
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        (ImageKind::Jpeg, jpeg_size(bytes)?)
    } else if let Some(root) = std::str::from_utf8(bytes).ok().and_then(svg_root) {
        (ImageKind::Svg, svg_size(root))
    } else {
        return Err(image_error("only PNG, JPEG and SVG pictures are supported"));
    };
    match size {
        Some([w, h]) if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 => Ok((kind, [w, h])),
        _ => Err(image_error("the picture does not state a usable size")),
    }
}

fn be16(bytes: &[u8], at: usize) -> Option<usize> {
    let pair = bytes.get(at..at + 2)?;
    Some(usize::from(pair[0]) << 8 | usize::from(pair[1]))
}

fn png_size(bytes: &[u8]) -> Option<[f64; 2]> {
    let read = |at: usize| {
        let word: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(f64::from(u32::from_be_bytes(word)))
    };
    Some([read(16)?, read(20)?])
}

fn jpeg_size(bytes: &[u8]) -> Result<Option<[f64; 2]>, EngineError> {
    let mut at = 2;
    while let (Some(&0xff), Some(&marker)) = (bytes.get(at), bytes.get(at + 1)) {
        if marker == 0xff {
            at += 1;
            continue;
        }
        let Some(length) = be16(bytes, at + 2) else {
            break;
        };
        if marker == 0xe1 && exif_turned(bytes.get(at + 4..at + 2 + length).unwrap_or(&[])) {
            // Browsers turn such a photo upright and Word does not.
            return Err(image_error(
                "this photo is stored sideways with a rotation note; rotate and save it upright first",
            ));
        }
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            let size = be16(bytes, at + 7).zip(be16(bytes, at + 5));
            return Ok(size.map(|(w, h)| [w as f64, h as f64]));
        }
        at += 2 + length;
    }
    Ok(None)
}

/// Whether an EXIF segment asks viewers to rotate or mirror the photo.
fn exif_turned(segment: &[u8]) -> bool {
    let read = || -> Option<bool> {
        let tiff = segment.strip_prefix(b"Exif\0\0")?;
        let little = tiff.starts_with(b"II");
        let u16_at = |at: usize| {
            let pair: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
            Some(if little {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            })
        };
        let word: [u8; 4] = tiff.get(4..8)?.try_into().ok()?;
        let start = if little {
            u32::from_le_bytes(word)
        } else {
            u32::from_be_bytes(word)
        } as usize;
        for index in 0..usize::from(u16_at(start)?) {
            let entry = start.checked_add(2 + index * 12)?;
            if u16_at(entry)? == 0x0112 {
                return Some(u16_at(entry + 8)? > 1);
            }
        }
        Some(false)
    };
    read().unwrap_or(false)
}

/// The attributes of the root `<svg ...>` tag, if this is an SVG.
fn svg_root(text: &str) -> Option<&str> {
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let skip = if rest.starts_with("<?") {
            rest.find("?>")? + 2
        } else if rest.starts_with("<!--") {
            rest.find("-->")? + 3
        } else if rest.starts_with("<!") {
            rest.find('>')? + 1
        } else {
            break;
        };
        rest = rest[skip..].trim_start();
    }
    let root = rest.strip_prefix("<svg")?;
    root.starts_with(|c: char| c.is_whitespace() || c == '>')
        .then(|| root.split('>').next().unwrap_or(""))
}

fn svg_attribute<'a>(root: &'a str, name: &str) -> Option<&'a str> {
    root.match_indices(name).find_map(|(at, _)| {
        if !root[..at].ends_with(char::is_whitespace) {
            return None;
        }
        let value = root[at + name.len()..].trim_start().strip_prefix('=')?;
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        value[1..].split(quote).next()
    })
}

fn svg_length(value: &str) -> Option<f64> {
    let value = value.trim();
    let digits = value
        .find(|c: char| !matches!(c, '0'..='9' | '.' | '+' | '-'))
        .unwrap_or(value.len());
    let scale = match &value[digits..] {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        _ => return None,
    };
    Some(value[..digits].parse::<f64>().ok()? * scale)
}

fn svg_size(root: &str) -> Option<[f64; 2]> {
    let view = svg_attribute(root, "viewBox").and_then(|value| {
        let numbers: Vec<f64> = value
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|part| !part.is_empty())
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        (numbers.len() == 4).then(|| [numbers[2], numbers[3]])
    });
    let width = svg_attribute(root, "width").and_then(svg_length);
    let height = svg_attribute(root, "height").and_then(svg_length);
    match (width, height, view) {
        (Some(w), Some(h), _) => Some([w, h]),
        (Some(w), None, Some([vw, vh])) => Some([w, w * vh / vw]),
        (None, Some(h), Some([vw, vh])) => Some([h * vw / vh, h]),
        (_, _, view) => view,
    }
}

/// Printed size in CSS pixels on a page with this text width and height:
/// the chosen width, or the picture's own size, shrunk to fit the page.
pub fn figure_box(size: [f64; 2], width: Option<f64>, measure: f64, room: f64) -> [f64; 2] {
    let ratio = size[1] / size[0];
    let wanted = width.map_or(size[0], |percent| measure * percent / 100.0);
    let fitted = wanted.min(measure).min(room * MAX_HEIGHT / ratio);
    [snap(fitted), snap(fitted * ratio)]
}

/// Insert a picture after `after_id`, on the same named page. An SVG may bring
/// a PNG `fallback` for Word versions and viewers that cannot draw SVG.
/// Returns the new document and the figure's id.
pub fn insert_figure(
    doc: &Document,
    template: &Template,
    after_id: &str,
    image: &[u8],
    fallback: Option<&[u8]>,
    width: Option<f64>,
    alt: Option<String>,
) -> Result<(Document, String), EngineError> {
    doc.validate(template)?;
    let index = doc
        .blocks
        .iter()
        .position(|block| block_id(block) == after_id)
        .ok_or_else(|| EngineError::NotFound {
            message: format!("unknown block id '{after_id}'"),
        })?;
    if image.len().max(fallback.map_or(0, <[u8]>::len)) > MAX_IMAGE_BYTES {
        return Err(image_error(format!(
            "the picture is larger than {} MB; save a smaller copy first",
            MAX_IMAGE_BYTES / 1024 / 1024
        )));
    }
    let (kind, size) = inspect_image(image)?;
    let fallback = match fallback {
        Some(_) if kind != ImageKind::Svg => {
            return Err(image_error("only an SVG takes a fallback picture"));
        }
        Some(bytes) if inspect_image(bytes)?.0 != ImageKind::Png => {
            return Err(image_error("the fallback picture must be a PNG"));
        }
        other => other.map(|bytes| encode_uri(ImageKind::Png, bytes)),
    };
    let id = IdAllocator::for_document(doc).next("fig");
    let mut next = doc.clone();
    next.blocks.insert(
        index + 1,
        Block::Figure(Figure {
            id: id.clone(),
            image: encode_uri(kind, image),
            fallback,
            size,
            width,
            alt: alt.filter(|text| !text.is_empty()),
            page: block_page(&doc.blocks[index]).map(String::from),
        }),
    );
    next.validate(template)?;
    Ok((next, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{insert_paragraph, Paragraph};
    use crate::template::DEFAULT_TEMPLATE;

    const SVG: &[u8] = b"<?xml version=\"1.0\"?>\n<!-- by hand -->\n<svg xmlns=\"x\" viewBox=\"0 0 400 200\"><rect width=\"9\"/></svg>";

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        out.extend(w.to_be_bytes());
        out.extend(h.to_be_bytes());
        out
    }

    fn doc(page: Option<&str>) -> (Document, Template) {
        let doc = Document {
            version: 2,
            template: DEFAULT_TEMPLATE.to_string(),
            blocks: vec![Block::Paragraph(Paragraph {
                id: "p1".into(),
                role: "Body".into(),
                text: "Before".into(),
                page: page.map(String::from),
            })],
            marks: vec![],
        };
        (doc, Template::parse(DEFAULT_TEMPLATE).unwrap())
    }

    #[test]
    fn base64_round_trips_every_length() {
        assert_eq!(encode_base64(b"Man"), "TWFu");
        assert_eq!(encode_base64(b"Ma"), "TWE=");
        assert_eq!(encode_base64(b"M"), "TQ==");
        let bytes: Vec<u8> = (0..=255).collect();
        for end in 1..bytes.len() {
            assert_eq!(
                decode_base64(&encode_base64(&bytes[..end])).unwrap(),
                bytes[..end]
            );
        }
        for bad in ["", "abc", "a===", "ab c", "ab=c"] {
            assert_eq!(decode_base64(bad), None, "{bad}");
        }
    }

    #[test]
    fn sizes_come_from_the_picture() {
        assert_eq!(
            inspect_image(&png(640, 480)).unwrap(),
            (ImageKind::Png, [640.0, 480.0])
        );
        let jpeg = [
            0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc2, 0, 11, 8, 1, 0, 2, 0, 3, 0, 0, 0,
        ];
        assert_eq!(
            inspect_image(&jpeg).unwrap(),
            (ImageKind::Jpeg, [512.0, 256.0])
        );
        assert_eq!(
            inspect_image(SVG).unwrap(),
            (ImageKind::Svg, [400.0, 200.0])
        );
        let sized = |attributes: &str| {
            inspect_image(format!("<svg {attributes}/>").as_bytes()).map(|x| x.1)
        };
        assert_eq!(
            sized("width='25.4mm' height=\"1in\"")
                .unwrap()
                .map(f64::round),
            [96.0, 96.0]
        );
        assert_eq!(
            sized("stroke-width=\"3\" width=\"100%\" viewBox=\"0,0,30,60\"").unwrap(),
            [30.0, 60.0]
        );
        assert_eq!(
            sized("width=\"50\" viewBox=\"0 0 10 20\"").unwrap(),
            [50.0, 100.0]
        );
        for bad in [&b"GIF89a"[..], b"<svgx/>", b"<svg/>", b"\xff\xd8", b""] {
            assert!(inspect_image(bad).is_err());
        }
        assert!(inspect_image(&png(0, 5)).is_err());
    }

    #[test]
    fn photos_with_a_rotation_note_are_refused() {
        let photo = |orientation: u8| {
            let mut out = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
            out.extend(b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0");
            out.extend([orientation, 0, 0, 0, 0, 0, 0]);
            out.extend([0xff, 0xc0, 0, 11, 8, 0, 20, 0, 10, 3, 0, 0, 0]);
            out
        };
        assert_eq!(inspect_image(&photo(1)).unwrap().1, [10.0, 20.0]);
        assert!(inspect_image(&photo(6))
            .unwrap_err()
            .to_string()
            .contains("sideways"));
    }

    #[test]
    fn a_figure_fits_the_page_and_keeps_its_shape() {
        assert_eq!(
            figure_box([200.0, 100.0], None, 600.0, 900.0),
            [200.0, 100.0]
        );
        assert_eq!(
            figure_box([1200.0, 600.0], None, 600.0, 900.0),
            [600.0, 300.0]
        );
        assert_eq!(
            figure_box([200.0, 100.0], Some(50.0), 600.0, 900.0),
            [300.0, 150.0]
        );
        let [w, h] = figure_box([100.0, 1000.0], Some(100.0), 600.0, 900.0);
        assert!(h <= 900.0 * MAX_HEIGHT && (h / w - 10.0).abs() < 0.01);
    }

    #[test]
    fn inserting_keeps_the_page_and_takes_a_free_id() {
        let (doc, template) = doc(Some("Landscape"));
        let (one, id) = insert_figure(
            &doc,
            &template,
            "p1",
            SVG,
            Some(&png(8, 4)),
            Some(60.0),
            Some("A tank".into()),
        )
        .unwrap();
        let Block::Figure(figure) = &one.blocks[1] else {
            panic!("figure expected");
        };
        assert_eq!(
            (id.as_str(), figure.page.as_deref()),
            ("fig1", Some("Landscape"))
        );
        assert_eq!(
            decode_uri(&figure.image).unwrap(),
            (ImageKind::Svg, SVG.to_vec())
        );
        assert_eq!(Document::from_json(&one.to_json().unwrap()).unwrap(), one);
        let (two, id) =
            insert_figure(&one, &template, "fig1", &png(8, 4), None, None, None).unwrap();
        assert_eq!(id, "fig2");
        assert!(insert_paragraph(&two, &template, "fig2", "Body", "After").is_ok());
    }

    #[test]
    fn bad_figures_are_refused() {
        let (doc, template) = doc(None);
        let insert = |image: &[u8], fallback: Option<&[u8]>, width| {
            insert_figure(&doc, &template, "p1", image, fallback, width, None)
        };
        assert!(insert(b"nope", None, None).is_err());
        assert!(insert(&png(1, 1), Some(&png(1, 1)), None).is_err());
        assert!(insert(SVG, Some(SVG), None).is_err());
        assert!(insert(SVG, None, Some(5.0)).is_err());
        assert!(insert(SVG, None, Some(f64::NAN)).is_err());
        assert!(insert(&vec![0; MAX_IMAGE_BYTES + 1], None, None).is_err());
        assert!(insert_figure(&doc, &template, "missing", SVG, None, None, None).is_err());
        let (mut good, _) = insert(SVG, None, None).unwrap();
        let Block::Figure(figure) = &mut good.blocks[1] else {
            panic!("figure expected");
        };
        figure.image = "https://example.com/a.png".into();
        assert!(good.validate(&template).is_err());
    }
}
