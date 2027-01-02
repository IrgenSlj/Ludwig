//! Ludwig's own file, `.mies` (O11): the book, the pictures it names and any other part, each stored as it is in one
//! [`zip`], with a list that gives every part its type, size and digest. In a packed file each is packed where that is
//! smaller, all but the first two below.
//!
//! In this order: `mimetype` (so that a program knows the file by its first bytes), `manifest.json`, `book.json`, then the
//! other parts by name. A picture is `media/` and the SHA-256 of its bytes. A part this Ludwig does not know is kept as it
//! came; `cache/` holds what can be made again, and is let go.
//!
//! [`File::clean`] is the same file to hand on: without what was deleted, and without the talks.
//!
//! [`read`] also takes the two forms before it: the book's text alone, and the text that carried pictures as letters.

mod flate;
pub mod message;
mod old;
mod sha256;
pub(crate) mod zip;

use crate::format::{self, Clean, FormatError};
use crate::json::{self, Fields, FromJson, Out, ToJson, Value};
use std::borrow::Cow;

pub use sha256::hex as digest;

/// What the file is, for other programs.
pub const TYPE: &str = "application/x-mies";
/// Where the pictures are.
pub const MEDIA: &str = "media/";
/// What the person and an agent said to each other (`apps/pad/talks.js`).
const TALKS: &str = "talks.json";
/// Where a program that keeps the file writes what it needs for itself.
const HOST: &str = "host/";
const CACHE: &str = "cache/";
const LIST: &str = "manifest.json";
const BOOK: &str = "book.json";
const JSON: &str = "application/json";
const KIND: &str = "ludwig.file";
/// The version written, which is also the oldest that may read it: 1, or 2 for a packed file.
const VERSION: u32 = 2;

/// Why a file was refused.
#[derive(Debug, PartialEq)]
pub enum FileError {
    /// Not whole, or not one of ours.
    Damaged(&'static str),
    /// The part whose bytes are not those the file's list, or its own name, tells of.
    Part(String),
    /// The file's list does not read.
    List(json::Error),
    /// Only this version of Ludwig's file or a later one may read it.
    Newer(u32),
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileError::Damaged(why) => write!(f, "not a whole Ludwig file: {why}"),
            FileError::Part(name) => write!(f, "not a whole Ludwig file: its part `{name}` is damaged"),
            FileError::List(e) => write!(f, "the file's list of parts does not read: {e}"),
            FileError::Newer(version) => {
                write!(f, "a newer Ludwig wrote this file (version {version}, this one reads up to {VERSION})")
            }
        }
    }
}

impl std::error::Error for FileError {}

/// A part beside the book.
#[derive(Clone, Debug, PartialEq)]
pub struct Part<'a> {
    pub name: String,
    /// Its media type, as `image/png`.
    pub kind: String,
    pub bytes: Cow<'a, [u8]>,
}

impl<'a> Part<'a> {
    /// A picture, named after its bytes.
    pub fn picture(kind: &str, bytes: Cow<'a, [u8]>) -> Self {
        Self { name: MEDIA.to_owned() + &digest(&bytes), kind: kind.to_owned(), bytes }
    }
}

/// A saved file taken apart. The book is its text: [`crate::model::Book::from_json`] reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct File<'a> {
    pub book: Cow<'a, str>,
    pub parts: Vec<Part<'a>>,
    /// Whether it is kept small, for a huge project or to send: it takes longer to save. One that came so stays so.
    pub packed: bool,
}

/// A line of the file's list.
struct Line {
    name: String,
    kind: String,
    size: u64,
    sha256: String,
}

impl Line {
    fn of(name: &str, kind: &str, bytes: &[u8]) -> Self {
        Self { name: name.to_owned(), kind: kind.to_owned(), size: bytes.len() as u64, sha256: digest(bytes) }
    }
}

impl ToJson for Line {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("name", &self.name)
            .field("type", &self.kind)
            .field("size", &self.size)
            .field("sha256", &self.sha256);
    }
}

impl FromJson for Line {
    fn read(v: &Value) -> Result<Self, json::Error> {
        let f = Fields::of(v)?;
        Ok(Self { name: f.req("name")?, kind: f.req("type")?, size: f.req("size")?, sha256: f.req("sha256")? })
    }
}

struct List {
    version: u32,
    parts: Vec<Line>,
}

impl ToJson for List {
    fn write(&self, out: &mut Out) {
        let Self { version, parts } = self;
        out.obj().field("kind", &KIND).field("version", version).field("reader", version).field("parts", parts);
    }
}

/// A file to hand on, and in words what is not in it.
pub struct Handed<'a> {
    pub file: File<'a>,
    pub told: String,
}

impl<'a> File<'a> {
    /// The file without what was deleted ([`crate::format::clean`]), the pictures that nothing names then, and the talks.
    pub fn clean(self) -> Result<Handed<'a>, FormatError> {
        let Clean { text, left_out } = format::clean(&self.book)?;
        let mut parts = self.parts;
        let all = parts.len();
        parts.retain(|part| part.name != TALKS);
        let talks = parts.len() < all;
        parts.retain(|part| match part.name.strip_prefix(MEDIA) {
            Some(hash) => text.contains(hash),
            None => !part.name.starts_with(HOST),
        });
        let things = match left_out {
            0 => None,
            1 => Some("1 deleted thing".to_owned()),
            n => Some(format!("{n} deleted things")),
        };
        let told = match (things, talks) {
            (None, false) => "Nothing had to be left out".to_owned(),
            (None, true) => "Left out: the talks".to_owned(),
            (Some(things), false) => format!("Left out: {things}"),
            (Some(things), true) => format!("Left out: {things} and the talks"),
        };
        Ok(Handed { file: File { book: Cow::Owned(text), parts, packed: self.packed }, told })
    }
}

impl File<'_> {
    /// The file's bytes. The same book and parts give the same bytes, in whatever order the parts are.
    pub fn write(&self) -> Result<Vec<u8>, FileError> {
        let mut parts: Vec<&Part<'_>> = self.parts.iter().collect();
        ludwig_math::sorted::sort_by(&mut parts, |a, b| a.name.cmp(&b.name));
        let mut list = vec![Line::of(BOOK, JSON, self.book.as_bytes())];
        list.extend(parts.iter().map(|p| Line::of(&p.name, &p.kind, &p.bytes)));
        let list = json::to_string(&List { version: if self.packed { VERSION } else { 1 }, parts: list });
        let mut all: Vec<zip::Part<'_>> =
            vec![("mimetype", TYPE.as_bytes()), (LIST, list.as_bytes()), (BOOK, self.book.as_bytes())];
        all.extend(parts.iter().map(|p| (p.name.as_str(), &*p.bytes)));
        if self.packed { zip::pack(&all, 2) } else { zip::write(&all) }.map_err(FileError::Damaged)
    }
}

/// Takes a saved file apart, whichever of its three forms it has. Each part is checked against the file's list, which must
/// name them all.
pub fn read(bytes: &[u8]) -> Result<File<'_>, FileError> {
    if !zip::starts(bytes) {
        return old::read(std::str::from_utf8(bytes).map_err(|_| FileError::Damaged("it is no text"))?);
    }
    let mut all = zip::read(bytes).map_err(FileError::Damaged)?.into_iter();
    let (Some(kind), Some(list)) = (all.next(), all.next()) else {
        return Err(FileError::Damaged("it has no list of parts"));
    };
    if kind.name != "mimetype" || list.name != LIST || kind.is_packed() || list.is_packed() {
        return Err(FileError::Damaged("it has no list of parts"));
    }
    if *kind.bytes != *TYPE.as_bytes() {
        return Err(FileError::Damaged("it is another program's"));
    }
    let list = std::str::from_utf8(&list.bytes).map_err(|_| FileError::Damaged("its list is no text"))?;
    let (packed, list) = lines(list)?;
    let parts = all.as_slice();
    if !packed && parts.iter().any(zip::Piece::is_packed) {
        return Err(FileError::Damaged("its list does not say that it is packed"));
    }
    if list.len() != parts.len() {
        return Err(FileError::Damaged("its list names other parts than it has"));
    }
    let mut book = None;
    let mut others = Vec::new();
    for (line, zip::Piece { name, bytes, .. }) in list.into_iter().zip(all) {
        let digest = digest(&bytes);
        let named = name.strip_prefix(MEDIA).is_none_or(|hash| hash == digest);
        if line.name != name || line.size != bytes.len() as u64 || line.sha256 != digest || !named {
            return Err(FileError::Part(name.to_owned()));
        }
        if name == BOOK {
            book = Some(text(bytes).ok_or_else(|| FileError::Part(BOOK.to_owned()))?);
        } else if !name.starts_with(CACHE) {
            others.push(Part { name: line.name, kind: line.kind, bytes });
        }
    }
    let book = book.ok_or(FileError::Damaged("it holds no book"))?;
    Ok(File { book, parts: others, packed })
}

fn text(bytes: Cow<'_, [u8]>) -> Option<Cow<'_, str>> {
    match bytes {
        Cow::Borrowed(bytes) => std::str::from_utf8(bytes).ok().map(Cow::Borrowed),
        Cow::Owned(bytes) => String::from_utf8(bytes).ok().map(Cow::Owned),
    }
}

/// The lines of the file's list, and whether the file is a packed one. Which version may read it is asked first: a later one may differ in the rest.
fn lines(text: &str) -> Result<(bool, Vec<Line>), FileError> {
    let v = json::parse(text).map_err(FileError::List)?;
    let read = |v: &Value| {
        let f = Fields::of(v)?;
        Ok((f.req::<String>("kind")?, f.req::<u32>("version")?, f.req::<u32>("reader")?))
    };
    let (kind, _, reader) = read(&v).map_err(FileError::List)?;
    if kind != KIND {
        return Err(FileError::Damaged("it is another program's"));
    }
    if reader > VERSION {
        return Err(FileError::Newer(reader));
    }
    let list = Fields::of(&v).and_then(|f| f.req("parts")).map_err(FileError::List)?;
    v.all_read().map_err(FileError::List)?;
    Ok((reader == VERSION, list))
}
