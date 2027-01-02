//! JSON as the sketchbook reads and writes it: strict RFC 8259 text, one value tree, and each type's own form.
//!
//! Reading takes two steps: [`parse`] checks the text into a [`Value`], then [`FromJson::read`] turns the value
//! into a type and names the path of any field that does not fit. Writing takes one: [`ToJson::write`] puts a type
//! straight into text. A value always writes the same bytes: fields in the order its type gives them, numbers in
//! the shortest form that reads back exactly, strings escaped only where they must be. The merge tie-break
//! compares written bytes, so this is part of the format.
//!
//! Each type states its form in code beside it, unit enums through [`names!`]: a record is a few lines that read
//! and write its fields by name. That keeps the module that ships to the browser small (a generic derived codec
//! weighed about half of it) and the forms readable in one place per surface.

pub(crate) mod decimal;
mod read;
mod types;
mod values;
mod write;

pub use read::parse;
use std::cell::Cell;
use std::sync::Arc;
pub use values::Short;
pub use write::{Obj, Out};

/// A parsed value. Numbers keep whether they were written as integers, so a count can refuse `1.5` and a large
/// integer reads exactly.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// An integer from 0 to `u64::MAX`.
    Uint(u64),
    /// A negative integer down to `i64::MIN`.
    Int(i64),
    /// Any other number: one with a fraction or an exponent, `-0`, or an integer too large for the above.
    Float(f64),
    Str(String),
    Arr(Vec<Value>),
    /// Fields in the order written. A name may repeat here; [`Fields`] refuses it when a record reads it.
    Obj(Vec<(Key, Value)>),
}

/// The name of a field, which remembers whether a record asked for it. A text has few names and each of them many times, so those
/// that are read share one.
#[derive(Clone, Debug)]
pub struct Key {
    name: Arc<str>,
    asked: Cell<bool>,
}

impl From<Arc<str>> for Key {
    fn from(name: Arc<str>) -> Self {
        Self { name, asked: Cell::new(false) }
    }
}

impl From<String> for Key {
    fn from(name: String) -> Self {
        Arc::<str>::from(name).into()
    }
}

impl From<&str> for Key {
    fn from(name: &str) -> Self {
        Arc::<str>::from(name).into()
    }
}

impl std::ops::Deref for Key {
    type Target = str;

    fn deref(&self) -> &str {
        &self.name
    }
}

impl PartialEq<str> for Key {
    fn eq(&self, other: &str) -> bool {
        *self.name == *other
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Value {
    /// Every field with its name, for an object whose names a person gives; `None` for any other value.
    pub fn by_name(&self) -> Option<&[(Key, Value)]> {
        let Value::Obj(fields) = self else { return None };
        fields.iter().for_each(|(key, _)| key.asked.set(true));
        Some(fields)
    }

    /// The value at `path`, names with dots between.
    pub fn at(&self, path: &str) -> Option<&Value> {
        path.split('.').try_fold(self, |v, key| v.get(key))
    }

    /// Puts `to` at `path`, names with dots between, in place of what is there. What is no object on the way becomes one.
    pub fn put(&mut self, path: &str, to: Value) {
        let mut v = self;
        for key in path.split('.') {
            if !matches!(v, Value::Obj(_)) {
                *v = Value::Obj(Vec::new());
            }
            let Value::Obj(fields) = v else { return };
            let at = fields.iter().position(|(k, _)| k == key).unwrap_or_else(|| {
                fields.push((key.into(), Value::Null));
                fields.len() - 1
            });
            v = &mut fields[at].1;
        }
        *v = to;
    }

    /// Counts every field in it as read: who keeps a value whole loses none.
    fn read_whole(&self) {
        match self {
            Value::Arr(all) => all.iter().for_each(Value::read_whole),
            Value::Obj(fields) => fields.iter().for_each(|(key, v)| {
                key.asked.set(true);
                v.read_whole();
            }),
            _ => {}
        }
    }

    /// Refuses the first field that no record asked for, by its path.
    pub fn all_read(&self) -> Result<(), Error> {
        match self {
            Value::Arr(all) => {
                for (i, v) in all.iter().enumerate() {
                    v.all_read().map_err(|e| e.in_element(i))?;
                }
            }
            Value::Obj(fields) => {
                for (key, v) in fields {
                    let read = if key.asked.get() {
                        v.all_read()
                    } else {
                        Err(Error::new("a newer Ludwig may have written this"))
                    };
                    read.map_err(|e| e.in_field(key))?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// What kind of value this is, for messages.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "a boolean",
            Value::Uint(_) | Value::Int(_) | Value::Float(_) => "a number",
            Value::Str(_) => "a string",
            Value::Arr(_) => "an array",
            Value::Obj(_) => "an object",
        }
    }

    /// The first field named `key`, for a loose look into an object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(fields) => fields.iter().find(|(k, _)| *k.name == *key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        f64::read(self).ok()
    }
}

/// Why text or a value was refused: what was wrong, and where. One pointer wide, so the results every reader
/// returns stay small: the pad's module carries one of them per type it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(Box<Refusal>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Refusal {
    what: String,
    /// The byte offset, for text that is not JSON.
    offset: Option<usize>,
    /// The path to the value that did not fit, as `sheets[0].items[2].body`.
    path: String,
}

impl Error {
    pub fn new(what: impl Into<String>) -> Self {
        Self(Box::new(Refusal { what: what.into(), offset: None, path: String::new() }))
    }

    #[cold]
    pub(crate) fn syntax(what: &str, offset: usize) -> Self {
        Self(Box::new(Refusal { what: what.to_owned(), offset: Some(offset), path: String::new() }))
    }

    #[cold]
    pub fn missing(key: &str) -> Self {
        Self::new(format!("missing field `{key}`"))
    }

    #[cold]
    pub fn expected(what: &str, found: &Value) -> Self {
        Self::new(format!("expected {what}, found {}", found.kind()))
    }

    /// The same error, inside field `key`.
    #[cold]
    pub fn in_field(self, key: &str) -> Self {
        self.inside(key.to_owned())
    }

    /// The same error, inside element `i` of an array.
    #[cold]
    pub fn in_element(self, i: usize) -> Self {
        self.inside(format!("[{i}]"))
    }

    fn inside(mut self, step: String) -> Self {
        let path = &mut self.0.path;
        *path = match path.as_bytes().first() {
            None => step,
            Some(b'[') => step + path,
            Some(_) => step + "." + path,
        };
        self
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let r = &self.0;
        match (r.offset, r.path.is_empty()) {
            (Some(at), _) => write!(f, "{} at byte {at}", r.what),
            (None, false) => write!(f, "{}: {}", r.path, r.what),
            (None, true) => f.write_str(&r.what),
        }
    }
}

impl std::error::Error for Error {}

/// A type with a JSON form it writes.
pub trait ToJson {
    fn write(&self, out: &mut Out);
}

/// A type read back from its JSON form.
pub trait FromJson: Sized {
    fn read(v: &Value) -> Result<Self, Error>;
}

/// A unit enum written as one of a fixed set of names. Implemented by [`names!`].
pub trait Named: Copy + PartialEq + 'static {
    /// Every value, in declaration order.
    const ALL: &'static [Self];
    /// Their names, in the same order.
    const NAMES: &'static [&'static str];

    fn name(self) -> &'static str;

    /// Its position in [`Self::ALL`].
    fn index(self) -> usize {
        Self::ALL.iter().position(|v| *v == self).expect("ALL lists every value")
    }

    fn named(name: &str) -> Option<Self> {
        Self::NAMES.iter().position(|n| *n == name).map(|i| Self::ALL[i])
    }
}

/// Gives a unit enum its names, which are its JSON form: `names!(Size { Fine: "fine", Medium: "medium" })`.
/// The compiler holds the list to every variant once (the name lookup is a match) and each name to once.
#[macro_export]
macro_rules! names {
    ($ty:ident { $($variant:ident: $name:literal),+ $(,)? }) => {
        const _: () = assert!($crate::json::distinct(&[$($name),+]), "a name is given twice");

        impl $crate::json::Named for $ty {
            const ALL: &'static [Self] = &[$($ty::$variant),+];
            const NAMES: &'static [&'static str] = &[$($name),+];

            fn name(self) -> &'static str {
                match self {
                    $($ty::$variant => $name),+
                }
            }
        }

        impl $crate::json::ToJson for $ty {
            fn write(&self, out: &mut $crate::json::Out) {
                out.str($crate::json::Named::name(*self));
            }
        }

        impl $crate::json::FromJson for $ty {
            fn read(v: &$crate::json::Value) -> Result<Self, $crate::json::Error> {
                let i = $crate::json::read_name(v, <Self as $crate::json::Named>::NAMES)?;
                Ok(<Self as $crate::json::Named>::ALL[i])
            }
        }
    };
}
pub use crate::names;

/// Whether no name is given twice; run by [`names!`] as the crate compiles.
#[doc(hidden)]
pub const fn distinct(names: &[&str]) -> bool {
    let mut i = 0;
    while i < names.len() {
        let mut j = i + 1;
        while j < names.len() {
            if same(names[i].as_bytes(), names[j].as_bytes()) {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

const fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Reads one of `names`, giving its index. One function for every named type: the per-type part is the index.
#[doc(hidden)]
pub fn read_name(v: &Value, names: &[&'static str]) -> Result<usize, Error> {
    let s = v.as_str().ok_or_else(|| Error::expected("a name", v))?;
    names.iter().position(|n| *n == s).ok_or_else(|| unknown(s, names))
}

#[cold]
fn unknown(s: &str, names: &[&'static str]) -> Error {
    let mut text = format!("unknown name `{s}`, expected one of ");
    for (i, n) in names.iter().enumerate() {
        text.push_str(if i == 0 { "`" } else { ", `" });
        text.push_str(n);
        text.push('`');
    }
    Error::new(text)
}

/// An object read as a record: each field by name. A field it reads must be there once. One it does not read stays unasked,
/// and [`Value::all_read`] finds it: a book is refused for it, a command passes.
#[derive(Clone, Copy)]
pub struct Fields<'a>(&'a [(Key, Value)]);

impl<'a> Fields<'a> {
    pub fn of(v: &'a Value) -> Result<Self, Error> {
        match v {
            Value::Obj(fields) => Ok(Self(fields)),
            _ => Err(Error::expected("an object", v)),
        }
    }

    /// The field's value, `None` when absent. Not inlined: every typed read shares it.
    #[inline(never)]
    pub fn get(&self, key: &str) -> Result<Option<&'a Value>, Error> {
        let mut found = None;
        for (k, v) in self.0 {
            if *k.name == *key {
                k.asked.set(true);
                if found.is_some() {
                    return Err(Error::new(format!("duplicate field `{key}`")));
                }
                found = Some(v);
            }
        }
        Ok(found)
    }

    /// The value of a field that must be there.
    #[inline(never)]
    pub fn need(&self, key: &str) -> Result<&'a Value, Error> {
        self.get(key)?.ok_or_else(|| Error::missing(key))
    }

    /// A field that must be there.
    pub fn req<T: FromJson>(&self, key: &str) -> Result<T, Error> {
        match self.need(key) {
            Ok(v) => read_in(v, key),
            Err(e) => Err(e),
        }
    }

    /// A field that may be absent or null.
    pub fn opt<T: FromJson>(&self, key: &str) -> Result<Option<T>, Error> {
        self.or(key, None)
    }

    /// A field that may be absent, `default` then.
    pub fn or<T: FromJson>(&self, key: &str, default: T) -> Result<T, Error> {
        match self.get(key) {
            Ok(Some(v)) => read_in(v, key),
            Ok(None) => Ok(default),
            Err(e) => Err(e),
        }
    }
}

/// The value of the field `key`. Matched arm by arm, here and where it is called: `?` and `map_err` copy the value once more in
/// the code of every type read, 1 KB of the page.
#[inline(always)]
fn read_in<T: FromJson>(v: &Value, key: &str) -> Result<T, Error> {
    match T::read(v) {
        Ok(v) => Ok(v),
        Err(e) => Err(e.in_field(key)),
    }
}

/// Reads a `T` from text.
pub fn from_str<T: FromJson>(text: &str) -> Result<T, Error> {
    T::read(&parse(text)?)
}

/// Writes a value as text.
pub fn to_string<T: ToJson + ?Sized>(v: &T) -> String {
    let mut out = Out::default();
    v.write(&mut out);
    out.into_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Tone {
        Light,
        DarkGrey,
    }
    names!(Tone { Light: "light", DarkGrey: "dark_grey" });

    #[test]
    fn names_read_and_write_and_refuse_others() {
        assert!(super::distinct(&["a", "b", "ab"]) && !super::distinct(&["a", "b", "a"]));
        assert_eq!(to_string(&Tone::DarkGrey), "\"dark_grey\"");
        assert_eq!(from_str::<Tone>("\"light\""), Ok(Tone::Light));
        let e = from_str::<Tone>("\"pale\"").unwrap_err().to_string();
        assert!(e.contains("`pale`") && e.contains("`light`, `dark_grey`"), "{e}");
        assert_eq!(Tone::named("dark_grey"), Some(Tone::DarkGrey));
    }

    #[test]
    fn a_record_names_the_path_to_what_does_not_fit() {
        let v = parse(r#"{"a":[{"b":1},{"b":"x"}],"c":1,"c":2}"#).unwrap();
        let f = Fields::of(&v).unwrap();
        let e = f
            .req::<Vec<Value>>("a")
            .and_then(|a| {
                a.iter()
                    .enumerate()
                    .try_for_each(|(i, x)| Fields::of(x)?.req::<f64>("b").map(|_| ()).map_err(|e| e.in_element(i)))
            })
            .map_err(|e| e.in_field("a"))
            .unwrap_err();
        assert_eq!(e.to_string(), "a[1].b: expected a number, found a string");
        assert_eq!(f.req::<f64>("c").unwrap_err().to_string(), "duplicate field `c`");
        assert_eq!(f.req::<f64>("d").unwrap_err().to_string(), "missing field `d`");
        assert_eq!(f.opt::<f64>("d"), Ok(None));
        assert_eq!(f.or("d", 4.0), Ok(4.0));
    }
}
