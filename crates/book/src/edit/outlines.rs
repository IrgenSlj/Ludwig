//! On a view that every project has, a solid is there by its own lines, and not by the outline it was made from, as in 3D (2.52). The outline
//! stays what it is, with the dimensions on it; [`Item::stood`] says that it is neither drawn nor picked. It follows from the book alone,
//! as the lines of other drawings there do ([`super::across`]).

use crate::model::{Book, Part, Sheet};
use crate::section;
use ludwig_math::sorted::sort_by;

/// Tells every outline whether a solid stands for it.
pub(super) fn tell(book: &mut Book) {
    for at in 0..book.sheets.len() {
        let sheet = &book.sheets[at];
        if sheet.head.stands.is_none() && !sheet.items.iter().any(|i| i.stood) {
            continue;
        }
        let stood: Vec<String> = stood(book, sheet).into_iter().map(str::to_owned).collect();
        for item in &mut book.sheets[at].items {
            item.stood = stood.binary_search(&item.meta.id).is_ok();
        }
    }
}

/// The lines on this view that solids stand for, in order. One that a solid needs which is not there to see stays in sight: it is all
/// there is of it, and what can be mended.
fn stood<'a>(book: &'a Book, sheet: &Sheet) -> Vec<&'a str> {
    let here = |p: &&Part| sheet.head.stands.is_some() && p.def.of.0 == sheet.head.meta.id && !p.meta.deleted;
    let parts: Vec<&Part> = book.parts.iter().filter(here).collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let seen = section::solids(sheet);
    let used = |part: &Part| {
        let with = |p: &Part| !p.meta.deleted && p.def.with.iter().any(|w| w.part.0 == part.meta.id);
        book.parts.iter().any(with)
    };
    let there = |part: &Part| {
        seen.binary_search(&part.meta.id.as_str()).is_ok()
            || part.def.places.iter().all(|place| part.hidden(book, place))
            || used(part)
    };
    let (shown, not): (Vec<&Part>, Vec<&Part>) = parts.into_iter().partition(|p| there(p));
    let lines = |of: Vec<&'a Part>| {
        let mut all: Vec<&str> = of.into_iter().flat_map(|p| p.def.drawn()).map(|line| line.0.as_str()).collect();
        sort_by(&mut all, |a, b| a.cmp(b));
        all.dedup();
        all
    };
    let (mut all, kept) = (lines(shown), lines(not));
    all.retain(|line| kept.binary_search(line).is_err());
    all
}
