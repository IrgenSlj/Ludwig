//! The one kind of zip a `.mies` file is: every part stored as it is, or in a packed file packed where that is smaller, one
//! after another from the first byte, with no date, comment or extra field. So the same parts give the same bytes, and any
//! computer can look inside.
//!
//! [`read`] takes a file apart by spelling it again: what [`write`] or [`pack`] would not have written, to the byte, is refused.
//! That leaves no room for parts that overlap, hide, or say one thing at the front and another at the end. Only the packed bytes
//! of a part may be others: they are held to the size and the checksum of what they unpack to.

use super::flate;
use std::borrow::Cow;

/// The mark each kind of record starts with.
const PART: [u8; 4] = *b"PK\x03\x04";
const LIST: [u8; 4] = *b"PK\x01\x02";
const END: [u8; 4] = *b"PK\x05\x06";
/// Bytes of a part's record before its name.
const HEAD: usize = 30;
/// A count of 65,535 means another kind of zip, so this many parts are the most.
const MOST: usize = 65_534;
/// How a part is packed, where it is ([`flate`]).
const PACKED: u16 = 8;
/// The longest name, in bytes.
const NAME: usize = 255;
/// The most bytes that the packed parts of one file may unpack to: a small file must not fill a computer.
const ROOM: u64 = 256 << 20;
const DAMAGED: &str = "it is damaged, or another program packed it again";

/// A part: its name and its bytes.
pub type Part<'a> = (&'a str, &'a [u8]);

/// A part as the file has it: its bytes, and how they are packed there, where they are.
pub struct Piece<'a> {
    pub name: &'a str,
    pub bytes: Cow<'a, [u8]>,
    packed: Option<Cow<'a, [u8]>>,
}

impl<'a> Piece<'a> {
    fn plain((name, bytes): &Part<'a>) -> Self {
        Self { name, bytes: Cow::Borrowed(bytes), packed: None }
    }

    /// Packed, where that is smaller.
    fn small(part: &Part<'a>) -> Self {
        let packed = Some(flate::pack(part.1)).filter(|packed| packed.len() < part.1.len());
        Self { packed: packed.map(Cow::Owned), ..Self::plain(part) }
    }

    /// As it stands in a file, with the size it unpacks to where it is packed.
    fn found(stands: &Part<'a>, size: Option<usize>) -> Result<Self, &'static str> {
        let Some(size) = size else { return Ok(Self::plain(stands)) };
        // One that is no smaller for it would not be packed.
        if size <= stands.1.len() {
            return Err(DAMAGED);
        }
        let bytes = Cow::Owned(flate::unpack(stands.1, size)?);
        Ok(Self { name: stands.0, bytes, packed: Some(Cow::Borrowed(stands.1)) })
    }

    pub fn is_packed(&self) -> bool {
        self.packed.is_some()
    }

    /// What stands in the file.
    fn stored(&self) -> &[u8] {
        self.packed.as_ref().unwrap_or(&self.bytes)
    }
}

/// Whether the bytes begin as a zip does.
pub fn starts(bytes: &[u8]) -> bool {
    bytes.starts_with(&PART)
}

/// The parts as one file, in their order; the reason, for what no such file can hold.
pub fn write(parts: &[Part<'_>]) -> Result<Vec<u8>, &'static str> {
    whole(&parts.iter().map(Piece::plain).collect::<Vec<_>>())
}

/// The same with each part packed that is smaller so, but for the first `plain`.
pub fn pack(parts: &[Part<'_>], plain: usize) -> Result<Vec<u8>, &'static str> {
    let piece = |(i, part)| if i < plain { Piece::plain(part) } else { Piece::small(part) };
    whole(&parts.iter().enumerate().map(piece).collect::<Vec<_>>())
}

fn whole(parts: &[Piece<'_>]) -> Result<Vec<u8>, &'static str> {
    let long = parts.iter().map(|p| 2 * p.name.len() + p.stored().len() + 76).sum::<usize>() + 22;
    let mut out = Vec::with_capacity(long);
    spell(parts, &mut |bytes| out.extend_from_slice(bytes))?;
    Ok(out)
}

/// Says that file from its first byte to its last, so that one can be compared with it and no second one is made for that.
fn spell(parts: &[Piece<'_>], say: &mut dyn FnMut(&[u8])) -> Result<(), &'static str> {
    if parts.len() > MOST {
        return Err("too many parts");
    }
    if !parts.iter().all(|p| plain(p.name)) || crate::format::twice(parts.iter().map(|p| p.name)).is_some() {
        return Err("a part's name that is not allowed");
    }
    let mut list = Vec::new();
    let mut at = 0;
    for part in parts {
        let (name, same) = (part.name.as_bytes(), same(part)?);
        list.extend_from_slice(&LIST);
        list.extend_from_slice(&20_u16.to_le_bytes());
        list.extend_from_slice(&same);
        // No comment, the first disk, no attributes.
        list.extend_from_slice(&[0; 10]);
        list.extend_from_slice(&size(at)?.to_le_bytes());
        list.extend_from_slice(name);
        for bytes in [&PART, &same[..], name, part.stored()] {
            at += bytes.len();
            say(bytes);
        }
    }
    let (at, long, count) = (size(at)?, size(list.len())?, parts.len() as u16);
    list.extend_from_slice(&END);
    list.extend_from_slice(&[0; 4]);
    list.extend_from_slice(&count.to_le_bytes());
    list.extend_from_slice(&count.to_le_bytes());
    list.extend_from_slice(&long.to_le_bytes());
    list.extend_from_slice(&at.to_le_bytes());
    list.extend_from_slice(&[0; 2]);
    say(&list);
    Ok(())
}

/// What a part's own record and its line in the list both say: version 2.0, a name in UTF-8, stored or packed, 1 January
/// 1980, the checksum, the size in the file and the size of the part, the name's length, nothing extra.
fn same(part: &Piece<'_>) -> Result<[u8; HEAD - 4], &'static str> {
    let mut out = [0; HEAD - 4];
    out[..2].copy_from_slice(&20_u16.to_le_bytes());
    out[2..4].copy_from_slice(&0x0800_u16.to_le_bytes());
    out[4..6].copy_from_slice(&(if part.is_packed() { PACKED } else { 0 }).to_le_bytes());
    out[8..10].copy_from_slice(&0x0021_u16.to_le_bytes());
    out[10..14].copy_from_slice(&checksum(&part.bytes).to_le_bytes());
    out[14..18].copy_from_slice(&size(part.stored().len())?.to_le_bytes());
    out[18..22].copy_from_slice(&size(part.bytes.len())?.to_le_bytes());
    out[22..24].copy_from_slice(&(part.name.len() as u16).to_le_bytes());
    Ok(out)
}

/// The parts of a file, all checked.
pub fn read(bytes: &[u8]) -> Result<Vec<Piece<'_>>, &'static str> {
    // Each with the size it unpacks to, where it is packed: nothing is unpacked before all of them are known.
    let mut found: Vec<(Part<'_>, Option<usize>)> = Vec::new();
    let mut at = 0;
    while let Some(head) = bytes.get(at..at + HEAD).filter(|head| starts(head)) {
        let long = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as usize;
        let name = at + HEAD;
        let data = name + usize::from(u16::from_le_bytes([head[26], head[27]]));
        let end = data.checked_add(long(18)).ok_or(DAMAGED)?;
        let name = bytes.get(name..data).and_then(|name| std::str::from_utf8(name).ok()).ok_or(DAMAGED)?;
        let packed = head[8..10] == PACKED.to_le_bytes();
        found.push(((name, bytes.get(data..end).ok_or(DAMAGED)?), packed.then(|| long(22))));
        at = end;
        if found.len() > MOST {
            return Err(DAMAGED);
        }
    }
    if found.iter().filter_map(|(_, size)| *size).map(|size| size as u64).sum::<u64>() > ROOM {
        return Err("unpacked it is more than 256 MB");
    }
    let parts = found.iter().map(|(part, size)| Piece::found(part, *size)).collect::<Result<Vec<_>, _>>()?;
    let mut left = Some(bytes);
    let whole = spell(&parts, &mut |piece| left = left.and_then(|left| left.strip_prefix(piece)));
    if whole.is_ok() && left.is_some_and(<[u8]>::is_empty) { Ok(parts) } else { Err(DAMAGED) }
}

/// A relative name with `/` between its steps, that leads nowhere else on any computer.
fn plain(name: &str) -> bool {
    let odd = |c: char| c.is_control() || matches!(c, '\\' | ':');
    name.len() <= NAME && !name.contains(odd) && name.split('/').all(|step| !matches!(step, "" | "." | ".."))
}

fn size(n: usize) -> Result<u32, &'static str> {
    // The highest number means another kind of zip.
    u32::try_from(n).ok().filter(|n| *n < u32::MAX).ok_or("more than 4 GB")
}

/// The zip's own checksum of a part: CRC-32.
fn checksum(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut i = 0;
        while i < 256 {
            let (mut rest, mut bit) = (i as u32, 0);
            while bit < 8 {
                rest = if rest & 1 == 1 { rest >> 1 ^ 0xedb8_8320 } else { rest >> 1 };
                bit += 1;
            }
            table[i] = rest;
            i += 1;
        }
        table
    };
    !data.iter().fold(!0, |sum, &b| TABLE[(sum as u8 ^ b) as usize] ^ sum >> 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of a file, and which of them are packed.
    fn apart(file: &[u8]) -> (Vec<(&str, Vec<u8>)>, Vec<bool>) {
        let parts = read(file).unwrap();
        parts.iter().map(|p| ((p.name, p.bytes.to_vec()), p.is_packed())).unzip()
    }

    fn owned<'a>(parts: &[Part<'a>]) -> Vec<(&'a str, Vec<u8>)> {
        parts.iter().map(|(name, bytes)| (*name, bytes.to_vec())).collect()
    }

    const PARTS: [Part<'static>; 3] = [("mimetype", b"application/x-mies"), ("a/ü.json", b"{}"), ("empty", b"")];

    #[test]
    fn what_is_written_is_read_and_nothing_else_is() {
        assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
        let file = write(&PARTS).unwrap();
        assert_eq!(apart(&file), (owned(&PARTS), vec![false; 3]));
        assert_eq!(&file[HEAD + 8..HEAD + 26], b"application/x-mies", "the kind of file stands at one place");
        assert!(read(&write(&[]).unwrap()).unwrap().is_empty());
        every_bit_matters(&file);
    }

    /// And so does the end.
    fn every_bit_matters(file: &[u8]) {
        for i in 0..file.len() {
            for bit in 0..8 {
                let mut odd = file.to_vec();
                odd[i] ^= 1 << bit;
                assert!(read(&odd).is_err(), "bit {bit} of byte {i}");
            }
            assert!(read(&file[..i]).is_err(), "cut at {i}");
        }
        assert!(read(&[file, b"x"].concat()).is_err());
        assert!(read(&[b"x", file].concat()).is_err());
    }

    #[test]
    fn a_part_is_packed_where_that_is_smaller() {
        let long = "a line of a drawing, ".repeat(40);
        let parts: [Part<'_>; 4] =
            [("first", long.as_bytes()), ("text", long.as_bytes()), ("dot", b"."), ("empty", b"")];
        let file = pack(&parts, 1).unwrap();
        assert_eq!(apart(&file), (owned(&parts), vec![false, true, false, false]));
        assert!(file.len() + 700 < write(&parts).unwrap().len());
        assert_eq!(pack(&parts, 4).unwrap(), write(&parts).unwrap());
        every_bit_matters(&file);
    }

    /// A few bytes that say they are many are refused before memory is taken for them, one part or all together.
    #[test]
    fn what_would_fill_a_computer_is_refused() {
        let zeros = vec![0; 100_000];
        let names: Vec<String> = (0..3).map(|i| i.to_string()).collect();
        let parts: Vec<Part<'_>> = names.iter().map(|name| (name.as_str(), &zeros[..])).collect();
        let says = |size: u32| {
            let mut file = pack(&parts, 0).unwrap();
            let heads: Vec<usize> = (0..file.len()).filter(|at| file[*at..].starts_with(&PART)).collect();
            assert_eq!(heads.len(), 3);
            heads.iter().for_each(|at| file[at + 22..at + 26].copy_from_slice(&size.to_le_bytes()));
            read(&file).err()
        };
        assert_eq!(says(90 << 20), Some("unpacked it is more than 256 MB"));
        assert_eq!(says(u32::MAX), Some("unpacked it is more than 256 MB"));
        assert_eq!(says(80 << 20), Some("it is smaller than it says"));
        assert_eq!(says(99_999), Some("it is larger than it says"));
        assert_eq!(says(7), Some("it is damaged, or another program packed it again"));
    }

    #[test]
    fn a_name_leads_nowhere_else() {
        for name in ["", "/a", "a/", "a//b", "../a", "a/../b", "./a", "a\\b", "c:a", "a\nb", &"x".repeat(256)] {
            assert!(write(&[(name, b"")]).is_err(), "{name:?}");
        }
        assert!(write(&[("a", b"1"), ("a", b"2")]).is_err(), "a name twice");
    }
}
