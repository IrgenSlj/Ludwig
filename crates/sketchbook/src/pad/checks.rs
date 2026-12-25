//! What a program says its call should come to, and whether it does.

use super::summary::{count, number};
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_math::tol::RESOLUTION;

/// What one of the items a call makes should measure, or where it makes none, of those it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// The item, counted from 0 in the order the call makes or changes them.
    pub item: usize,
    /// Its length in sheet units, met within the model's resolution.
    pub length: f64,
}

/// A check and what the item measures: `None` when there is no such item or it has no length.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub check: Check,
    pub is: Option<f64>,
    /// Where nothing measures: why, and which items there are.
    pub why: Option<String>,
}

impl Verdict {
    /// The check against the lengths of the items a call `does` make or change.
    pub(super) fn of(check: Check, does: &str, lengths: &[Option<f64>]) -> Self {
        let is = lengths.get(check.item).copied().flatten();
        let why = match (is, lengths.len()) {
            (Some(_), _) => None,
            (None, 0) => Some("the call makes and changes no item: leave the check out".to_owned()),
            (None, n) if check.item < n => Some(format!("item {} has no length", check.item)),
            (None, n) => Some(format!("no item {}: the call {does} {}, counted from 0", check.item, count(n, "item"))),
        };
        Self { check, is, why }
    }

    pub fn ok(&self) -> bool {
        self.is.is_some_and(|is| (is - self.check.length).abs() <= RESOLUTION)
    }
}

/// `{"item": 0, "length": 3000}`.
impl FromJson for Check {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let item: u32 = f.req("item")?;
        Ok(Check { item: item as usize, length: f.req("length")? })
    }
}

/// The check with `"is"` (null when nothing measures) and `"ok"`.
impl ToJson for Verdict {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("item", &self.check.item).field("length", &self.check.length).field("is", &self.is);
        o.field("ok", &self.ok()).field_if(self.why.is_some(), "why", &self.why);
    }
}

/// Why a check failed, for a person.
pub(super) fn failure(v: &Verdict) -> String {
    match (&v.why, v.is) {
        (Some(why), _) => why.clone(),
        (None, is) => {
            format!("item {} is {} long, not {}", v.check.item, number(is.unwrap_or(0.0)), number(v.check.length))
        }
    }
}
