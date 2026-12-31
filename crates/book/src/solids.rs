//! The solids in short, for who reads the project (OC11a): alike ones in one row, by the name they share, with how
//! many there are, whether they stand or lie, and how high they reach. Rounded for reading; nothing is made or issued from it.

use crate::card::joined;
use crate::extent;
use crate::json::Short;
use crate::json::{Out, ToJson, names};
use crate::model::{Body, Book, Item, ItemId, Part, SheetId};
use crate::places::Pose;
use ludwig_math::num::acos;

/// The most rows told, and the most ids beside them: what is left out is in the list of parts.
const ROWS: usize = 24;
const IDS: usize = 120;
/// How many names a line for the person or a refusal says.
const NAMED: usize = 8;
/// A long part that leans less than this from upright stands, and one that leans less from level lies, in degrees.
const NEAR: f64 = 10.0;

/// How a long part runs, as people say it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stands {
    Upright,
    Leaning,
    Level,
}

names!(Stands { Upright: "upright", Leaning: "leaning", Level: "level" });

/// Solids of one name, but for a number after it, that stand alike.
pub struct Kind<'a> {
    name: &'a str,
    count: usize,
    ids: Vec<&'a str>,
    /// None where none is much longer than it is wide.
    stands: Option<Stands>,
    /// How low and how high they reach, in mm over the model's zero.
    height: Option<[f64; 2]>,
}

/// Those of the project, or of one figure, in the order they were made, and how many solids are not told.
pub struct Kinds<'a> {
    pub rows: Vec<Kind<'a>>,
    pub left: usize,
}

/// The solids drawn on `sheet`, with their ids; with none, those of the whole project without.
pub fn kinds<'a>(book: &'a Book, sheet: Option<&SheetId>) -> Kinds<'a> {
    let mut rows: Vec<Kind<'a>> = Vec::new();
    let mut left = 0;
    let parts = book.parts.iter().filter(|p| !p.meta.deleted && sheet.is_none_or(|on| p.def.of == *on));
    for part in parts {
        let name = stem(&part.def.name);
        for place in part.def.places.iter() {
            let stands = stands(book, part, place.pose);
            let height = extent::heights(book, part, place.pose);
            let at = match rows.iter().position(|k| k.name == name && k.stands == stands) {
                Some(at) => at,
                None if rows.len() == ROWS => {
                    left += 1;
                    continue;
                }
                None => {
                    rows.push(Kind { name, count: 0, ids: Vec::new(), stands, height });
                    rows.len() - 1
                }
            };
            let kind = &mut rows[at];
            kind.count += 1;
            kind.height = both(kind.height, height);
            if kind.ids.last() != Some(&part.meta.id.as_str()) {
                kind.ids.push(&part.meta.id);
            }
        }
    }
    let mut room = if sheet.is_some() { IDS } else { 0 };
    for kind in &mut rows {
        // All of a row's ids or none: some of them would be taken for all.
        if kind.ids.len() > room {
            kind.ids.clear();
        }
        room -= kind.ids.len();
    }
    Kinds { rows, left }
}

/// The names of the solids that most closed outlines of `sheet` make, where an outline drawn since lies flat among them; none
/// where flat is how the figure is drawn.
pub fn flat(was: &Book, now: &Book, sheet: &SheetId) -> Option<String> {
    let made = |book: &Book, id: &str| {
        book.parts.iter().any(|p| !p.meta.deleted && p.def.of == *sheet && p.def.drawn().any(|of| of.0 == id))
    };
    let closed = |i: &&Item| matches!(&i.body, Body::Path(p) if p.path.closed());
    let old = was.sheet(sheet)?;
    let new = |i: &Item| old.item(&ItemId(i.meta.id.clone())).is_none();
    let (solid, lie): (Vec<_>, Vec<_>) = old.live().filter(closed).partition(|i| made(was, &i.meta.id));
    let left = || now.sheet(sheet).is_some_and(|s| s.live().filter(closed).any(|i| new(i) && !made(now, &i.meta.id)));
    let parts = was.parts.iter().filter(|p| !p.meta.deleted && p.def.of == *sheet);
    (solid.len() > lie.len() && left()).then(|| said(parts, false))
}

/// How many solids stand in the project beside those drawn on `sheet`.
pub fn elsewhere(book: &Book, sheet: &SheetId) -> usize {
    let others = book.parts.iter().filter(|p| !p.meta.deleted && p.def.of != *sheet);
    others.map(|p| p.def.places.len()).sum()
}

/// A name without the number that tells one of several from the next.
pub fn stem(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((stem, n)) if !stem.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => stem,
        _ => name,
    }
}

fn both(a: Option<[f64; 2]>, b: Option<[f64; 2]>) -> Option<[f64; 2]> {
    let ([a, b], [c, d]) = (a?, b?);
    Some([a.min(c), b.max(d)])
}

fn stands(book: &Book, part: &Part, pose: Pose) -> Option<Stands> {
    let (_, u, v, z) = pose.axes()?;
    let [x, y, through] = extent::long(book, part)?;
    // How much of its own length it rises.
    let rise = (u * x + v * y + z * through).z.abs();
    let lean = acos(rise.min(1.0)).to_degrees();
    Some(match lean {
        l if l <= NEAR => Stands::Upright,
        l if l >= 90.0 - NEAR => Stands::Level,
        _ => Stands::Leaning,
    })
}

impl ToJson for Kind<'_> {
    fn write(&self, out: &mut Out) {
        let height = self.height.map(|h| h.map(|x| Short(x.round())));
        out.obj()
            .field("name", &self.name)
            .field("count", &self.count)
            .field_if(self.stands.is_some(), "stands", &self.stands)
            .field_if(height.is_some(), "height", &height)
            .field_if(!self.ids.is_empty(), "ids", &self.ids);
    }
}

/// What goes along when the first `n` of these go: `Post goes along`.
pub fn goes_along(all: &[&Part], n: usize) -> Option<String> {
    let used = &all[n..];
    let goes = if used.len() == 1 { "goes" } else { "go" };
    (!used.is_empty()).then(|| format!("{} {goes} along", said(used.iter().copied(), true)))
}

/// Their names, each once, with how many are called so where that is asked and more than one.
pub fn said<'a>(parts: impl Iterator<Item = &'a Part>, counted: bool) -> String {
    let mut names: Vec<(&str, usize)> = Vec::new();
    for part in parts {
        match names.iter_mut().find(|(name, _)| *name == part.def.name) {
            Some((_, n)) => *n += 1,
            None => names.push((&part.def.name, 1)),
        }
    }
    let one = |(name, n): &(&str, usize)| if counted && *n > 1 { format!("{name} ({n})") } else { (*name).to_owned() };
    let mut all: Vec<String> = names.iter().take(NAMED).map(one).collect();
    if names.len() > NAMED {
        all.push(format!("{} more", names.len() - NAMED));
    }
    joined(&all, ", ")
}
