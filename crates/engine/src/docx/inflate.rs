//! Minimal raw DEFLATE (RFC 1951) decoder.
//!
//! Used only to read back the Word view of a dual-format `.angst` package so
//! the CLI can warn when `word/document.xml` was edited outside Angstrom. The
//! engine's own writer emits fixed-Huffman blocks; files rewritten by other
//! tools may use stored or dynamic-Huffman blocks, so all three are decoded.

const MAX_OUTPUT: usize = 64 * 1024 * 1024;

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

struct BitReader<'a> {
    data: &'a [u8],
    bit: usize,
}

impl BitReader<'_> {
    fn bits(&mut self, count: u32) -> Result<u32, String> {
        let mut value = 0u32;
        for shift in 0..count {
            let byte = self
                .data
                .get(self.bit / 8)
                .ok_or_else(|| "deflate stream ended early".to_string())?;
            let bit = (byte >> (self.bit % 8)) & 1;
            value |= u32::from(bit) << shift;
            self.bit += 1;
        }
        Ok(value)
    }

    fn align(&mut self) {
        self.bit = self.bit.div_ceil(8) * 8;
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u16; 16];
        for &length in lengths {
            if length > 15 {
                return Err("invalid Huffman code length".to_string());
            }
            if length > 0 {
                counts[usize::from(length)] += 1;
            }
        }
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for length in 1..=15 {
            offsets[length] = total;
            total += usize::from(counts[length]);
        }
        let mut symbols = vec![0u16; total];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length > 0 {
                let slot = offsets[usize::from(length)];
                symbols[slot] = symbol as u16;
                offsets[usize::from(length)] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, String> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for length in 1..=15 {
            code |= reader.bits(1)? as i32;
            let count = i32::from(self.counts[length]);
            if code - count < first {
                return self
                    .symbols
                    .get(index + (code - first) as usize)
                    .copied()
                    .ok_or_else(|| "invalid Huffman code".to_string());
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid Huffman code".to_string())
    }
}

fn fixed_tables() -> Result<(Huffman, Huffman), String> {
    let mut lit_lengths = [0u8; 288];
    lit_lengths[..144].fill(8);
    lit_lengths[144..256].fill(9);
    lit_lengths[256..280].fill(7);
    lit_lengths[280..].fill(8);
    let dist_lengths = [5u8; 32];
    Ok((Huffman::new(&lit_lengths)?, Huffman::new(&dist_lengths)?))
}

fn dynamic_tables(reader: &mut BitReader<'_>) -> Result<(Huffman, Huffman), String> {
    let lit_count = reader.bits(5)? as usize + 257;
    let dist_count = reader.bits(5)? as usize + 1;
    let code_count = reader.bits(4)? as usize + 4;
    let mut code_lengths = [0u8; 19];
    for &slot in CODE_LENGTH_ORDER.iter().take(code_count) {
        code_lengths[slot] = reader.bits(3)? as u8;
    }
    let code_table = Huffman::new(&code_lengths)?;

    let total = lit_count + dist_count;
    let mut lengths = vec![0u8; total];
    let mut index = 0usize;
    while index < total {
        let symbol = code_table.decode(reader)?;
        match symbol {
            0..=15 => {
                lengths[index] = symbol as u8;
                index += 1;
            }
            16 => {
                let Some(&previous) = lengths.get(index.wrapping_sub(1)) else {
                    return Err("deflate repeat with no previous length".to_string());
                };
                if index == 0 {
                    return Err("deflate repeat with no previous length".to_string());
                }
                let repeat = 3 + reader.bits(2)? as usize;
                if index + repeat > total {
                    return Err("deflate code lengths overflow".to_string());
                }
                lengths[index..index + repeat].fill(previous);
                index += repeat;
            }
            17 => {
                let repeat = 3 + reader.bits(3)? as usize;
                if index + repeat > total {
                    return Err("deflate code lengths overflow".to_string());
                }
                index += repeat;
            }
            18 => {
                let repeat = 11 + reader.bits(7)? as usize;
                if index + repeat > total {
                    return Err("deflate code lengths overflow".to_string());
                }
                index += repeat;
            }
            _ => return Err("invalid code-length symbol".to_string()),
        }
    }
    Ok((
        Huffman::new(&lengths[..lit_count])?,
        Huffman::new(&lengths[lit_count..])?,
    ))
}

fn decode_block(
    reader: &mut BitReader<'_>,
    lit: &Huffman,
    dist: &Huffman,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    loop {
        let symbol = lit.decode(reader)?;
        match symbol {
            0..=255 => {
                if out.len() >= MAX_OUTPUT {
                    return Err("deflate output too large".to_string());
                }
                out.push(symbol as u8);
            }
            256 => return Ok(()),
            257..=285 => {
                let slot = usize::from(symbol - 257);
                let length = usize::from(LENGTH_BASE[slot])
                    + reader.bits(u32::from(LENGTH_EXTRA[slot]))? as usize;
                let dist_symbol = usize::from(dist.decode(reader)?);
                if dist_symbol >= 30 {
                    return Err("invalid deflate distance symbol".to_string());
                }
                let distance = usize::from(DIST_BASE[dist_symbol])
                    + reader.bits(u32::from(DIST_EXTRA[dist_symbol]))? as usize;
                if distance == 0 || distance > out.len() {
                    return Err("deflate distance reaches before the output".to_string());
                }
                if out.len() + length > MAX_OUTPUT {
                    return Err("deflate output too large".to_string());
                }
                for _ in 0..length {
                    let byte = out[out.len() - distance];
                    out.push(byte);
                }
            }
            _ => return Err("invalid deflate literal/length symbol".to_string()),
        }
    }
}

/// Decompress a raw DEFLATE stream (no zlib wrapper).
pub(crate) fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = BitReader { data, bit: 0 };
    let mut out = Vec::new();
    loop {
        let last = reader.bits(1)? == 1;
        let kind = reader.bits(2)?;
        match kind {
            0 => {
                reader.align();
                let start = reader.bit / 8;
                let header = data
                    .get(start..start + 4)
                    .ok_or_else(|| "stored deflate block is cut short".to_string())?;
                let length = usize::from(u16::from_le_bytes([header[0], header[1]]));
                let complement = u16::from_le_bytes([header[2], header[3]]);
                if u16::from_le_bytes([header[0], header[1]]) != !complement {
                    return Err("stored deflate block has a bad length".to_string());
                }
                let body = data
                    .get(start + 4..start + 4 + length)
                    .ok_or_else(|| "stored deflate block is cut short".to_string())?;
                if out.len() + length > MAX_OUTPUT {
                    return Err("deflate output too large".to_string());
                }
                out.extend_from_slice(body);
                reader.bit = (start + 4 + length) * 8;
            }
            1 => {
                let (lit, dist) = fixed_tables()?;
                decode_block(&mut reader, &lit, &dist, &mut out)?;
            }
            2 => {
                let (lit, dist) = dynamic_tables(&mut reader)?;
                decode_block(&mut reader, &lit, &dist, &mut out)?;
            }
            _ => return Err("invalid deflate block type".to_string()),
        }
        if last {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inflates_the_engines_own_fixed_huffman_stream() {
        let source = b"word/document.xml <w:t>Hello Hello Hello</w:t>".repeat(40);
        let packed = super::super::deflate::deflate(&source);
        assert_eq!(inflate(&packed).unwrap(), source);
    }

    #[test]
    fn inflates_a_zlib_dynamic_huffman_stream() {
        // Raw DEFLATE from zlib (level 9, dynamic Huffman) of the sentence below.
        let packed = [
            0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0xc0, 0x20, 0xcb, 0xf3, 0x8b, 0x72, 0x52,
            0x00,
        ];
        assert_eq!(
            inflate(&packed).unwrap(),
            b"hello hello hello hello world".to_vec()
        );
    }

    #[test]
    fn rejects_truncated_and_garbage_streams() {
        let packed = super::super::deflate::deflate(b"some text that compresses");
        assert!(inflate(&packed[..packed.len() - 2]).is_err());
        assert!(inflate(&[0xff, 0xff, 0xff]).is_err());
    }
}
