//! Pictures made small for a file: packed bytes (RFC 1951 and 1950) for a PDF, and a PNG for an SVG.
//!
//! The packer finds what was there before and writes it in the standard's fixed codes. On paint, which is mostly grain, codes made
//! for each picture save an eighth more (2026-12-31: 2.7 MB in place of 3.1 for 16 by 18 cm of chalk) and are twice the code.

const LEAST: usize = 3;
const MOST: usize = 258;
/// How far back it may look, and how many places with the same start it tries.
const BACK: usize = 32_768;
const TRIES: usize = 16;
const NONE: u32 = u32::MAX;

/// Bits into bytes, the lowest first.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u32, bits: u32) {
        self.held |= value << self.n;
        self.n += bits;
        while self.n >= 8 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.n -= 8;
        }
    }

    /// A code of the standard, whose highest bit comes first.
    fn code(&mut self, code: u32, bits: u32) {
        self.put(code.reverse_bits() >> (32 - bits), bits);
    }

    /// A byte as it is, the end (256), or a length's code.
    fn letter(&mut self, l: u32) {
        match l {
            0..=143 => self.code(0x30 + l, 8),
            144..=255 => self.code(0x190 + l - 144, 9),
            256..=279 => self.code(l - 256, 7),
            _ => self.code(0xc0 + l - 280, 8),
        }
    }

    /// The `long` bytes that stood `far` back, once more.
    fn again(&mut self, long: usize, far: usize) {
        if long == MOST {
            self.letter(285);
        } else {
            let (code, rest, bits) = stepped(long - LEAST, 4);
            self.letter(257 + code);
            self.put(rest, bits);
        }
        let (code, rest, bits) = stepped(far - 1, 2);
        self.code(code, 5);
        self.put(rest, bits);
    }
}

/// The standard's steps for a length or a distance: `per` codes for each doubling. The code, and the rest with its bits.
fn stepped(v: usize, per: u32) -> (u32, u32, u32) {
    let v = v as u32;
    if v < 2 * per {
        return (v, 0, 0);
    }
    let bits = v.ilog2() - per.ilog2();
    (bits * per + (v >> bits), v & ((1 << bits) - 1), bits)
}

/// The bytes packed, as one block.
fn deflate(from: &[u8]) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.put(1, 1);
    bits.put(1, 2);
    // The last place where three such bytes began, and for each place the one before it with the same.
    let (mut last, mut before) = (vec![NONE; BACK], vec![NONE; BACK]);
    let start = |i: usize| {
        let three = u32::from_le_bytes([from[i], from[i + 1], from[i + 2], 0]);
        (three.wrapping_mul(0x9E37_79B1) >> 17) as usize
    };
    let mut i = 0;
    while i < from.len() {
        let (mut long, mut far) = (0, 0);
        if i + LEAST <= from.len() {
            let most = MOST.min(from.len() - i);
            let mut at = last[start(i)];
            for _ in 0..TRIES {
                if at == NONE || i - at as usize > BACK {
                    break;
                }
                let there = at as usize;
                let same = from[there..].iter().zip(&from[i..i + most]).take_while(|(a, b)| a == b).count();
                if same > long {
                    (long, far) = (same, i - there);
                }
                if long == most {
                    break;
                }
                let next = before[there % BACK];
                // A place older than the window has been written over.
                at = if next != NONE && next < at { next } else { NONE };
            }
        }
        let step = if long < LEAST {
            bits.letter(u32::from(from[i]));
            1
        } else {
            bits.again(long, far);
            long
        };
        for k in i..(i + step).min((from.len() + 1).saturating_sub(LEAST)) {
            let same = start(k);
            before[k % BACK] = last[same];
            last[same] = k as u32;
        }
        i += step;
    }
    bits.letter(256);
    bits.put(0, 7);
    bits.out
}

/// The bytes packed with the head and the sum that a PDF and a PNG ask for.
pub fn packed(from: &[u8]) -> Vec<u8> {
    let (mut a, mut b) = (1u32, 0u32);
    for some in from.chunks(5_000) {
        for &byte in some {
            a += u32::from(byte);
            b += a;
        }
        (a, b) = (a % 65_521, b % 65_521);
    }
    let mut out = vec![0x78, 0x01];
    out.extend(deflate(from));
    out.extend((b << 16 | a).to_be_bytes());
    out
}

fn crc(kind: &[u8], bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in kind.iter().chain(bytes) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { crc >> 1 ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A picture `wide` cells wide as a PNG: red, green, blue and how much it covers, a byte each, the top row first.
pub fn png(wide: usize, rgba: &[u8]) -> Vec<u8> {
    let row = wide * 4;
    let mut rows = Vec::with_capacity(rgba.len() + rgba.len() / row.max(1));
    for one in rgba.chunks(row.max(1)) {
        rows.push(0);
        rows.extend(one);
    }
    let mut head = (wide as u32).to_be_bytes().to_vec();
    head.extend(((rgba.len() / row.max(1)) as u32).to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, bytes) in [(b"IHDR", head), (b"IDAT", packed(&rows)), (b"IEND", Vec::new())] {
        out.extend((bytes.len() as u32).to_be_bytes());
        out.extend(kind);
        out.extend(&bytes);
        out.extend(crc(kind, &bytes).to_be_bytes());
    }
    out
}

/// Bytes as letters for a text file: three bytes, four letters.
pub fn letters(bytes: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let at = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let all = at(0) << 16 | at(1) << 8 | at(2);
        for k in 0..4 {
            let letter = ALL[(all >> (18 - 6 * k) & 63) as usize];
            out.push(if k <= three.len() { char::from(letter) } else { '=' });
        }
    }
    out
}
