//! The one kind of zip a `.mies` file is: every part stored as it is, one after another from the first byte, with no
//! date, comment or extra field. So the same parts give the same bytes, and any computer can look inside.
//!
//! [`read`] takes a file apart by spelling it again: what [`write`] would not have written, to the byte, is refused. That
//! leaves no room for parts that overlap, hide, or say one thing at the front and another at the end.

/// The mark each kind of record starts with.
const PART: [u8; 4] = *b"PK\x03\x04";
const LIST: [u8; 4] = *b"PK\x01\x02";
const END: [u8; 4] = *b"PK\x05\x06";
/// Bytes of a part's record before its name.
const HEAD: usize = 30;
/// A count of 65,535 means another kind of zip, so this many parts are the most.
const MOST: usize = 65_534;
/// The longest name, in bytes.
const NAME: usize = 255;

/// A part: its name and its bytes.
pub type Part<'a> = (&'a str, &'a [u8]);

/// Whether the bytes begin as a zip does.
pub fn starts(bytes: &[u8]) -> bool {
    bytes.starts_with(&PART)
}

/// The parts as one file, in their order; the reason, for what no such file can hold.
pub fn write(parts: &[Part<'_>]) -> Result<Vec<u8>, &'static str> {
    let mut out =
        Vec::with_capacity(parts.iter().map(|(name, data)| 2 * name.len() + data.len() + 76).sum::<usize>() + 22);
    spell(parts, &mut |bytes| out.extend_from_slice(bytes))?;
    Ok(out)
}

/// Says that file from its first byte to its last, so that one can be compared with it and no second one is made for that.
fn spell(parts: &[Part<'_>], say: &mut dyn FnMut(&[u8])) -> Result<(), &'static str> {
    if parts.len() > MOST {
        return Err("too many parts");
    }
    if !parts.iter().all(|(name, _)| plain(name)) || crate::format::twice(parts.iter().map(|(name, _)| *name)).is_some()
    {
        return Err("a part's name that is not allowed");
    }
    let mut list = Vec::new();
    let mut at = 0;
    for (name, data) in parts {
        let same = same(name, data)?;
        list.extend_from_slice(&LIST);
        list.extend_from_slice(&20_u16.to_le_bytes());
        list.extend_from_slice(&same);
        // No comment, the first disk, no attributes.
        list.extend_from_slice(&[0; 10]);
        list.extend_from_slice(&size(at)?.to_le_bytes());
        list.extend_from_slice(name.as_bytes());
        for bytes in [&PART, &same[..], name.as_bytes(), data] {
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

/// What a part's own record and its line in the list both say: version 2.0, a name in UTF-8, stored, 1 January 1980, the
/// checksum, the size twice, the name's length, nothing extra.
fn same(name: &str, data: &[u8]) -> Result<[u8; HEAD - 4], &'static str> {
    let mut out = [0; HEAD - 4];
    let long = size(data.len())?.to_le_bytes();
    out[..2].copy_from_slice(&20_u16.to_le_bytes());
    out[2..4].copy_from_slice(&0x0800_u16.to_le_bytes());
    out[8..10].copy_from_slice(&0x0021_u16.to_le_bytes());
    out[10..14].copy_from_slice(&checksum(data).to_le_bytes());
    out[14..18].copy_from_slice(&long);
    out[18..22].copy_from_slice(&long);
    out[22..24].copy_from_slice(&(name.len() as u16).to_le_bytes());
    Ok(out)
}

/// The parts of a file, all checked.
pub fn read(bytes: &[u8]) -> Result<Vec<Part<'_>>, &'static str> {
    const DAMAGED: &str = "it is damaged, or another program packed it again";
    let mut parts: Vec<Part<'_>> = Vec::new();
    let mut at = 0;
    while let Some(head) = bytes.get(at..at + HEAD).filter(|head| starts(head)) {
        let long = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as usize;
        let name = at + HEAD;
        let data = name + usize::from(u16::from_le_bytes([head[26], head[27]]));
        let end = data.checked_add(long(22)).ok_or(DAMAGED)?;
        let name = bytes.get(name..data).and_then(|name| std::str::from_utf8(name).ok()).ok_or(DAMAGED)?;
        parts.push((name, bytes.get(data..end).ok_or(DAMAGED)?));
        at = end;
        if parts.len() > MOST {
            return Err(DAMAGED);
        }
    }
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

    const PARTS: [Part<'static>; 3] = [("mimetype", b"application/x-mies"), ("a/ü.json", b"{}"), ("empty", b"")];

    #[test]
    fn what_is_written_is_read_and_nothing_else_is() {
        assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
        let file = write(&PARTS).unwrap();
        assert_eq!(read(&file).unwrap(), PARTS);
        assert_eq!(&file[HEAD + 8..HEAD + 26], b"application/x-mies", "the kind of file stands at one place");
        assert_eq!(read(&write(&[]).unwrap()).unwrap(), []);
        // Every byte matters, and so does the end.
        for i in 0..file.len() {
            for bit in 0..8 {
                let mut odd = file.clone();
                odd[i] ^= 1 << bit;
                assert!(read(&odd).is_err(), "bit {bit} of byte {i}");
            }
            assert!(read(&file[..i]).is_err(), "cut at {i}");
        }
        assert!(read(&[file.as_slice(), b"x"].concat()).is_err());
        assert!(read(&[b"x", file.as_slice()].concat()).is_err());
    }

    #[test]
    fn a_name_leads_nowhere_else() {
        for name in ["", "/a", "a/", "a//b", "../a", "a/../b", "./a", "a\\b", "c:a", "a\nb", &"x".repeat(256)] {
            assert!(write(&[(name, b"")]).is_err(), "{name:?}");
        }
        assert!(write(&[("a", b"1"), ("a", b"2")]).is_err(), "a name twice");
    }
}
