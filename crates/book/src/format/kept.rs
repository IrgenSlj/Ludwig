//! The texts of a book's sheets as they were last written for its file, so that a save writes anew only the sheets that changed.
//!
//! A sheet's text is taken again where its head and the items it writes are the very ones it was written from: each change of a record
//! makes a new version or nonce of it ([`crate::model::Meta`]). A debug build holds every file against one written whole.

use super::records::Less;
use crate::json::{Out, ToJson};
use crate::model::{Item, Sheet};
use crate::section;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Default)]
pub struct Texts {
    of: HashMap<(String, u64), Text>,
    in_steps: bool,
    anew: usize,
}

/// A sheet as it was written.
pub(super) struct Text {
    json: String,
    /// The lines of cuts that it names, each as often as it does.
    pub names: Vec<String>,
    used: bool,
}

/// A text that is JSON already.
pub(super) struct Done<'a>(pub &'a str);

impl ToJson for Done<'_> {
    fn write(&self, out: &mut Out) {
        out.done(self.0);
    }
}

pub(super) fn names(text: &str) -> impl Iterator<Item = &str> {
    text.split('"').filter_map(section::names_cut)
}

impl Texts {
    /// How many sheets the last save wrote anew.
    pub fn anew(&self) -> usize {
        self.anew
    }

    /// Begins a file whose strokes are written so.
    pub(super) fn begin(&mut self, in_steps: bool) {
        if self.in_steps != in_steps {
            self.of.clear();
        }
        (self.in_steps, self.anew) = (in_steps, 0);
        self.of.values_mut().for_each(|t| t.used = false);
    }

    /// Ends it: what it did not use is of no more use.
    pub(super) fn end(&mut self) {
        self.of.retain(|_, t| t.used);
    }

    /// Has the text of a sheet with these of its items at hand; gives what [`Texts::text`] finds it by.
    pub(super) fn write(&mut self, sheet: &Sheet, items: Vec<&Item>) -> (String, u64) {
        let key = (sheet.head.meta.id.clone(), sign(sheet, &items));
        let (in_steps, anew) = (self.in_steps, &mut self.anew);
        let text = self.of.entry(key.clone()).or_insert_with(|| {
            *anew += 1;
            let mut out = if in_steps { Out::in_steps() } else { Out::default() };
            Less { sheet, items }.write(&mut out);
            let json = out.into_string();
            Text { names: names(&json).map(str::to_owned).collect(), json, used: true }
        });
        text.used = true;
        key
    }

    pub(super) fn text(&self, key: &(String, u64)) -> (&str, &[String]) {
        let text = &self.of[key];
        (&text.json, &text.names)
    }
}

/// What a sheet's text is made from, as a number: another one where a record of it is another, comes or goes, or stands elsewhere in the order.
fn sign(sheet: &Sheet, items: &[&Item]) -> u64 {
    let mut all = DefaultHasher::new();
    for meta in std::iter::once(&sheet.head.meta).chain(items.iter().map(|i| &i.meta)) {
        (&meta.id, meta.version, meta.nonce, meta.at_ms, meta.deleted, meta.order.as_str()).hash(&mut all);
    }
    all.finish()
}
