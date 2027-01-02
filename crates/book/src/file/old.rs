//! The two forms a saved book had before `.mies`: its text alone, and a text that carried the pictures as base64.

use super::{File, FileError, MEDIA, Part};
use crate::json::{self, Error, Fields, Value};
use std::borrow::Cow;

/// How a text with pictures begins; only the page wrote it, always so.
const WITH_PICTURES: &str = "{\"format\":\"ludwig.sketch-file/1\"";

pub fn read(text: &str) -> Result<File<'_>, FileError> {
    if !text.trim_start().starts_with(WITH_PICTURES) {
        return Ok(File { book: Cow::Borrowed(text), parts: Vec::new(), packed: false });
    }
    let v = json::parse(text).map_err(FileError::List)?;
    let fields = |v| -> Result<(String, Value), Error> {
        let f = Fields::of(v)?;
        Ok((f.req("book")?, f.req("pictures")?))
    };
    let (book, pictures) = fields(&v).map_err(FileError::List)?;
    let mut parts = Vec::new();
    for (hash, url) in pictures.by_name().unwrap_or_default() {
        let name = MEDIA.to_owned() + hash;
        let made = url.as_str().and_then(picture).filter(|p| p.name == name);
        parts.push(made.ok_or(FileError::Part(name))?);
    }
    Ok(File { book: Cow::Owned(book), parts, packed: false })
}

/// The picture in `data:image/png;base64,…`.
fn picture(url: &str) -> Option<Part<'static>> {
    let (kind, letters) = url.strip_prefix("data:")?.split_once(';')?;
    let letters = letters.strip_prefix("base64,")?;
    let bytes = kind.starts_with("image/").then(|| bytes(letters.as_bytes()))??;
    Some(Part::picture(kind, Cow::Owned(bytes)))
}

/// The bytes that base64 letters stand for: four letters, three bytes.
fn bytes(letters: &[u8]) -> Option<Vec<u8>> {
    let end = letters.iter().rposition(|&b| b != b'=').map_or(0, |i| i + 1);
    if !letters.len().is_multiple_of(4) || letters.len() - end > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(end * 3 / 4);
    let (mut held, mut bits) = (0_u32, 0);
    for &b in &letters[..end] {
        let six = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        (held, bits) = (held << 6 | u32::from(six), bits + 6);
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}
