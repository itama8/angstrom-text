//! Raw DEFLATE compressor (RFC 1951) and CRC-32, written from scratch.
//!
//! The DOCX zip needs real compression — the six embedded font faces are
//! ~2.7 MB stored but ~0.9 MB deflated — and the engine stays pure and
//! dependency-free, so this module emits fixed-Huffman blocks: an LZ77 pass
//! over 3-byte hash chains with one-step lazy matching, then an encoding
//! pass with the static code table of §3.2.6. A fixed-only inflater in the
//! tests decodes the stream back for a round-trip check.

/// CRC-32 (ISO 3309 / zlib) of `data`, as stored in zip entries.
pub(crate) fn crc32(data: &[u8]) -> u32 {
    fn table() -> &'static [u32; 256] {
        static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
        TABLE.get_or_init(|| {
            let mut table = [0u32; 256];
            for (index, entry) in table.iter_mut().enumerate() {
                let mut value = index as u32;
                for _ in 0..8 {
                    value = if value & 1 != 0 {
                        0xEDB8_8320 ^ (value >> 1)
                    } else {
                        value >> 1
                    };
                }
                *entry = value;
            }
            table
        })
    }
    let table = table();
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = table[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Compress `data` as a raw DEFLATE stream (no zlib wrapper).
pub(crate) fn deflate(data: &[u8]) -> Vec<u8> {
    let tokens = lz77(data);
    let mut bits = BitWriter::new(data.len() / 2 + 16);
    // One block per chunk of tokens; only the last has BFINAL set.
    for (index, chunk) in tokens.chunks(BLOCK_TOKENS).enumerate() {
        let last = (index + 1) * BLOCK_TOKENS >= tokens.len();
        bits.put(u32::from(last), 1);
        bits.put(1, 2); // BTYPE 01: fixed Huffman
        for token in chunk {
            match *token {
                Token::Literal(byte) => fixed_symbol(&mut bits, byte as u32),
                Token::Match { length, distance } => {
                    fixed_match(&mut bits, length as usize, distance as usize)
                }
            }
        }
        fixed_symbol(&mut bits, 256); // end of block
    }
    if tokens.is_empty() {
        // A stream with no tokens still needs one empty final block.
        bits.put(1, 1);
        bits.put(1, 2);
        fixed_symbol(&mut bits, 256);
    }
    bits.finish();
    bits.out
}

/// Length symbol 257..=285 → (base length, extra bits).
const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
/// Distance symbol 0..=29 → (base distance, extra bits).
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

const MAX_MATCH: usize = 258;
const MIN_MATCH: usize = 3;
const WINDOW: usize = 32_768;
const HASH_SIZE: usize = 1 << 15;
const MAX_CHAIN: usize = 48;
/// Symbols per fixed-Huffman block, well under decoder limits.
const BLOCK_TOKENS: usize = 16_384;

enum Token {
    Literal(u8),
    Match { length: u16, distance: u16 },
}

/// Longest match at `position`, walking the hash chain backwards.
fn find_match(data: &[u8], head: &[u32], prev: &[u32], position: usize) -> (usize, usize) {
    let remaining = data.len() - position;
    let max = remaining.min(MAX_MATCH);
    if max < MIN_MATCH {
        return (0, 0);
    }
    let mut best_length = 0usize;
    let mut best_distance = 0usize;
    let mut candidate = head[hash(data, position)];
    let limit = position.saturating_sub(WINDOW);
    let mut chain = 0usize;
    while candidate != u32::MAX && candidate as usize >= limit && chain < MAX_CHAIN {
        let at = candidate as usize;
        // Cheap rejection before the byte loop; also guards the bounds below.
        if at + best_length < data.len() && data[at + best_length] == data[position + best_length] {
            let mut length = 0usize;
            while length < max && data[at + length] == data[position + length] {
                length += 1;
            }
            if length > best_length {
                best_length = length;
                best_distance = position - at;
                if length == max {
                    break;
                }
            }
        }
        candidate = prev[at];
        chain += 1;
    }
    (best_length, best_distance)
}

fn lz77(data: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::with_capacity(data.len() / 2 + 16);
    if data.len() < MIN_MATCH {
        return data.iter().map(|&byte| Token::Literal(byte)).collect();
    }
    let mut head = vec![u32::MAX; HASH_SIZE];
    let mut prev = vec![u32::MAX; data.len()];
    let insert = |position: usize, head: &mut [u32], prev: &mut [u32]| {
        let key = hash(data, position);
        prev[position] = head[key];
        head[key] = position as u32;
    };

    let mut position = 0usize;
    // Positions up to this bound can start a hash entry (need 3 bytes).
    let hashable = data.len() - MIN_MATCH + 1;
    while position < data.len() {
        let (mut length, distance) = find_match(data, &head, &prev, position);
        // Lazy match: a strictly longer match one byte on beats this one.
        if (MIN_MATCH..MAX_MATCH).contains(&length) && position + 1 < hashable {
            let (next_length, _) = find_match(data, &head, &prev, position + 1);
            if next_length > length {
                length = 0;
            }
        }
        if length >= MIN_MATCH {
            tokens.push(Token::Match {
                length: length as u16,
                distance: distance as u16,
            });
            // Advance the full match length; hash only the positions that
            // still have three bytes to read.
            let match_end = position + length;
            while position < match_end.min(hashable) {
                insert(position, &mut head, &mut prev);
                position += 1;
            }
            position = match_end;
        } else {
            tokens.push(Token::Literal(data[position]));
            if position < hashable {
                // Only positions with three bytes left can hash.
                insert(position, &mut head, &mut prev);
            }
            position += 1;
        }
    }
    tokens
}

fn hash(data: &[u8], position: usize) -> usize {
    let bytes = [data[position], data[position + 1], data[position + 2]];
    ((bytes[0] as usize) << 10 ^ (bytes[1] as usize) << 5 ^ bytes[2] as usize) & (HASH_SIZE - 1)
}

/// Emit a length/distance pair: the length symbol and extra bits, then the
/// 5-bit distance symbol and its extra bits.
fn fixed_match(bits: &mut BitWriter, length: usize, distance: usize) {
    let length_index = LENGTH_BASE
        .iter()
        .rposition(|&base| length >= base as usize)
        .unwrap_or(0);
    fixed_symbol(bits, 257 + length_index as u32);
    let extra = LENGTH_EXTRA[length_index] as u32;
    if extra > 0 {
        bits.put(length as u32 - LENGTH_BASE[length_index] as u32, extra);
    }

    let dist_index = DIST_BASE
        .iter()
        .rposition(|&base| distance >= base as usize)
        .unwrap_or(0);
    bits.put_code(dist_index as u32, 5);
    let dextra = DIST_EXTRA[dist_index] as u32;
    if dextra > 0 {
        bits.put(distance as u32 - DIST_BASE[dist_index] as u32, dextra);
    }
}

/// Write one symbol with the static literal/length code table (§3.2.6).
fn fixed_symbol(bits: &mut BitWriter, symbol: u32) {
    match symbol {
        0..=143 => bits.put_code(0x30 + symbol, 8),
        144..=255 => bits.put_code(0x190 + symbol - 144, 9),
        256..=279 => bits.put_code(symbol - 256, 7),
        280..=287 => bits.put_code(0xC0 + symbol - 280, 8),
        _ => unreachable!("deflate symbol out of range"),
    }
}

/// LSB-first bit packer; Huffman codes are written most-significant bit first.
struct BitWriter {
    out: Vec<u8>,
    buffer: u64,
    count: u32,
}

impl BitWriter {
    fn new(capacity: usize) -> Self {
        Self {
            out: Vec::with_capacity(capacity),
            buffer: 0,
            count: 0,
        }
    }

    /// Write the low `count` bits of `value`, least significant bit first.
    fn put(&mut self, value: u32, count: u32) {
        self.buffer |= (value as u64) << self.count;
        self.count += count;
        while self.count >= 8 {
            self.out.push(self.buffer as u8);
            self.buffer >>= 8;
            self.count -= 8;
        }
    }

    /// Write a Huffman code: most significant code bit first.
    fn put_code(&mut self, code: u32, count: u32) {
        for bit in (0..count).rev() {
            self.put((code >> bit) & 1, 1);
        }
    }

    /// Flush the final partial byte with zero padding.
    fn finish(&mut self) {
        if self.count > 0 {
            self.out.push(self.buffer as u8);
        }
    }
}

/// Test-only inflater for fixed-Huffman blocks (our compressor emits nothing
/// else). Shared with the ZIP writer's tests to decode entries back.
#[cfg(test)]
pub(super) fn inflate_fixed(data: &[u8]) -> Vec<u8> {
    struct Inflater<'a> {
        data: &'a [u8],
        byte: usize,
        bit: u32,
    }

    impl Inflater<'_> {
        fn take(&mut self, count: u32) -> u32 {
            let mut value = 0u32;
            for position in 0..count {
                let bit = (self.data[self.byte] >> self.bit) & 1;
                value |= (bit as u32) << position;
                self.bit += 1;
                if self.bit == 8 {
                    self.bit = 0;
                    self.byte += 1;
                }
            }
            value
        }

        fn take_code(&mut self, count: u32) -> u32 {
            let mut code = 0u32;
            for _ in 0..count {
                code = (code << 1) | self.take(1);
            }
            code
        }

        /// Decode one symbol against the static table of §3.2.6.
        fn fixed_symbol(&mut self) -> u32 {
            let code7 = self.take_code(7);
            match code7 {
                0 => 256,
                1..=23 => 256 + code7,
                24..=95 => (code7 << 1 | self.take(1)) - 0x30,
                96..=99 => 280 + (code7 << 1 | self.take(1)) - 0xC0,
                100..=127 => 144 + (code7 << 2 | self.take(1) << 1 | self.take(1)) - 0x190,
                _ => unreachable!("invalid fixed code prefix"),
            }
        }

        fn run(&mut self) -> Vec<u8> {
            let mut out = Vec::new();
            loop {
                let last = self.take(1);
                assert_eq!(self.take(2), 1, "test inflater handles fixed blocks only");
                loop {
                    let symbol = self.fixed_symbol();
                    match symbol {
                        0..=255 => out.push(symbol as u8),
                        256 => break,
                        257..=285 => {
                            let index = (symbol - 257) as usize;
                            let extra = self.take(LENGTH_EXTRA[index] as u32) as usize;
                            let length = LENGTH_BASE[index] as usize + extra;
                            // The distance code is 5 bits, most significant
                            // first (a Huffman code); extra bits are plain
                            // integers, least significant first.
                            let dist_symbol = self.take_code(5) as usize;
                            let dextra = self.take(DIST_EXTRA[dist_symbol] as u32) as usize;
                            let distance = DIST_BASE[dist_symbol] as usize + dextra;
                            let start = out.len() - distance;
                            for offset in 0..length {
                                let byte = out[start + offset];
                                out.push(byte);
                            }
                        }
                        _ => panic!("reserved deflate symbol"),
                    }
                }
                if last == 1 {
                    return out;
                }
            }
        }
    }

    let mut inflater = Inflater {
        data,
        byte: 0,
        bit: 0,
    };
    inflater.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(data: &[u8]) {
        assert_eq!(inflate_fixed(&deflate(data)), data);
    }

    #[test]
    fn crc32_matches_known_values() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"a"), 0xE8B7_BE43);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn deflate_round_trips() {
        round_trip(b"");
        round_trip(b"a");
        round_trip(b"ab");
        round_trip(b"abc");
        round_trip(b"aaaaaaaaaaaab");
        round_trip(b"abcabcabcabcabcabcabcabcabcabcabcabc");
        let text = "The requirements of section 1 shall apply. The requirements of \
                    section 2 shall apply to all subsystems. The requirements of \
                    section 3 shall apply to the pump station. "
            .repeat(400);
        round_trip(text.as_bytes());
        // Binary with long repeats, distances beyond 256, lengths near 258.
        let mut binary = Vec::new();
        for i in 0..30_000u32 {
            binary.push((i % 251) as u8);
            if i % 97 == 0 {
                binary.extend_from_slice(&[0x5A; 258]);
            }
        }
        round_trip(&binary);
        // More tokens than one block's budget forces several blocks.
        round_trip(&vec![7u8; 100_000]);
    }

    #[test]
    fn deflate_actually_compresses_repetitive_data() {
        let data = vec![b'x'; 50_000];
        let compressed = deflate(&data);
        assert!(
            compressed.len() < data.len() / 10,
            "50k repeated bytes compressed to {} bytes",
            compressed.len()
        );
    }
}
