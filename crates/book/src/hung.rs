//! What hangs on a sketch beside its marks (2.7, V284): files, whose bytes a saved file carries under their hash as it does those of
//! the pictures, and links. They go with the sketch, and into a copy of it.

use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::Image;

/// The most things on one sheet.
pub const MOST: usize = 100;
/// The longest name, and the longest address of a link, in characters.
const NAME: usize = 200;
const ADDRESS: usize = 2000;
/// How a link may begin: a page or a letter, and nothing that a browser would run.
const WAYS: [&str; 3] = ["https://", "http://", "mailto:"];

#[derive(Clone, Debug, PartialEq)]
pub struct Hung {
    /// What the list calls it: a file's name with its ending, or the words for a link.
    pub name: String,
    pub what: Thing,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Thing {
    /// The SHA-256 of its bytes, as 64 lower-case hex digits, and how many there are.
    File { hash: String, bytes: u64 },
    /// Where it leads.
    Link(String),
}

impl Hung {
    /// Whether it may hang there, or why not.
    pub fn check(&self) -> Result<(), &'static str> {
        let plain = |s: &str, most: usize| {
            !s.trim().is_empty() && s.chars().count() <= most && !s.chars().any(char::is_control)
        };
        if !plain(&self.name, NAME) {
            return Err("what hangs on a sketch has a name of 1 to 200 characters");
        }
        match &self.what {
            Thing::File { hash, .. } if !Image::named(hash) => Err("a file is named by 64 lower-case hex digits"),
            Thing::Link(to) => {
                let leads = WAYS.iter().any(|way| {
                    to.get(..way.len()).is_some_and(|s| s.eq_ignore_ascii_case(way)) && to.len() > way.len()
                });
                let whole = plain(to, ADDRESS) && !to.contains(char::is_whitespace);
                if leads && whole {
                    Ok(())
                } else {
                    Err("a link begins with https://, http:// or mailto: and has no spaces")
                }
            }
            Thing::File { .. } => Ok(()),
        }
    }

    /// The hash of its bytes, if it is a file.
    pub fn file(&self) -> Option<&str> {
        match &self.what {
            Thing::File { hash, .. } => Some(hash),
            Thing::Link(_) => None,
        }
    }
}

impl ToJson for Hung {
    fn write(&self, out: &mut Out) {
        let mut out = out.obj();
        let o = out.field("name", &self.name);
        match &self.what {
            Thing::File { hash, bytes } => o.field("file", hash).field("bytes", bytes),
            Thing::Link(to) => o.field("link", to),
        };
    }
}

impl FromJson for Hung {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let what = match f.opt("link")? {
            Some(to) => Thing::Link(to),
            None => Thing::File { hash: f.req("file")?, bytes: f.req("bytes")? },
        };
        let hung = Self { name: f.req("name")?, what };
        hung.check().map_err(Error::new)?;
        Ok(hung)
    }
}
