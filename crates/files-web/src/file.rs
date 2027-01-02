//! Ludwig's own file ([`ludwig_book::file`]) for the page, which holds the pictures' bytes.
//!
//! Both ways the page and this module pass one message: a line that says how long the book is and names each part, then the
//! bytes of them all in that order.

use crate::Written;
use ludwig_book::file::{self, File, Handed, Part};
use ludwig_book::json::{self, Error, Fields, FromJson, Out, ToJson, Value};
use std::borrow::Cow;

/// `{"book": 120, "parts": [{"name": "media/…", "type": "image/png", "size": 3400}]}`, sizes in bytes; with `"clean": true` the file is
/// one to hand on ([`File::clean`]).
struct Head {
    book: u32,
    parts: Vec<Row>,
    clean: bool,
}

struct Row {
    name: String,
    kind: String,
    size: u32,
}

impl ToJson for Head {
    fn write(&self, out: &mut Out) {
        out.obj().field("book", &self.book).field("parts", &self.parts);
    }
}

impl FromJson for Head {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { book: f.req("book")?, parts: f.req("parts")?, clean: f.or("clean", false)? })
    }
}

impl ToJson for Row {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("type", &self.kind).field("size", &self.size);
    }
}

impl FromJson for Row {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { name: f.req("name")?, kind: f.req("type")?, size: f.req("size")? })
    }
}

/// Takes a saved file apart, whichever form it has, and gives the message of it.
pub fn open(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let file = file::read(bytes).map_err(|e| e.to_string())?;
    let row = |p: &Part<'_>| Row { name: p.name.clone(), kind: p.kind.clone(), size: p.bytes.len() as u32 };
    let head = Head { book: file.book.len() as u32, parts: file.parts.iter().map(row).collect(), clean: false };
    let mut out = json::to_string(&head).into_bytes();
    out.push(b'\n');
    out.extend_from_slice(file.book.as_bytes());
    file.parts.iter().for_each(|p| out.extend_from_slice(&p.bytes));
    Ok(out)
}

/// The file of a message, and in words what of it is left out.
pub fn save(message: &[u8]) -> Result<Written, String> {
    let short = || "the message to save is not whole".to_owned();
    let line = message.iter().position(|&b| b == b'\n').ok_or_else(short)?;
    let (head, mut rest) = (&message[..line], &message[line + 1..]);
    let head = std::str::from_utf8(head).map_err(|_| short())?;
    let head: Head = json::from_str(head).map_err(|e| e.to_string())?;
    let mut take = |size: u32| {
        let (taken, left) = rest.split_at_checked(size as usize).ok_or_else(short)?;
        rest = left;
        Ok::<_, String>(taken)
    };
    let book = std::str::from_utf8(take(head.book)?).map_err(|_| short())?;
    let mut parts = Vec::with_capacity(head.parts.len());
    for Row { name, kind, size } in head.parts {
        parts.push(Part { name, kind, bytes: Cow::Borrowed(take(size)?) });
    }
    let file = File { book: Cow::Borrowed(book), parts };
    let Handed { file, told } =
        if head.clean { file.clean().map_err(|e| e.to_string())? } else { Handed { file, told: String::new() } };
    Ok(Written { bytes: file.write().map_err(|e| e.to_string())?, told })
}
