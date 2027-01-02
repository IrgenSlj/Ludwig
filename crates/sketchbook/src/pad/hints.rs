//! What a program is told of a step beside what it does: what holds for more steps than this one, which it reads once, and what
//! stood against a solid that goes (V463).

use super::Pad;
use super::record::named;
use ludwig_book::dress::Dress;
use ludwig_book::json::{Error, Fields, FromJson, Named, Out, ToJson, Value};
use ludwig_book::model::{Book, Part, PartId, PlaceId};
use ludwig_book::section::Built;
use ludwig_book::solids;

/// What is told once: a program that heard of its `key` is not told again (`ludwig_agent::tools::Table`).
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    pub key: String,
    pub says: String,
}

impl ToJson for Hint {
    fn write(&self, out: &mut Out) {
        out.obj().field("key", &self.key).field("says", &self.says);
    }
}

/// A view of 3D in the person's sight, and what it is dressed in.
#[derive(Clone, Debug)]
pub(super) struct Worn {
    name: String,
    dress: Dress,
}

impl FromJson for Worn {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { name: f.req("name")?, dress: f.or("dress", Dress::default())? })
    }
}

impl Pad {
    /// What is told once of a step that leaves the book as `to`.
    pub(super) fn hints(&self, to: &Book) -> Vec<Hint> {
        let flat = solids::flat(&self.book, to, &self.sheet).map(|names| Hint {
            key: format!("flat on {}", self.sheet.0),
            says: format!("flat, where most outlines here make solids ({names}): extrude makes it one"),
        });
        let unseen = self.exchange.in_sight.iter().filter(|v| v.dress.hides(&self.book, to)).map(|v| {
            let look = v.dress.style.name();
            let says = format!("{} does not show this colour, as its look is {look}: the look model shows it", v.name);
            Hint { key: format!("{look} in {}", v.name), says }
        });
        flat.into_iter().chain(unseen).collect()
    }

    /// What stood against the solids that `to` has no more.
    pub(super) fn bared(&mut self, to: &Book) -> Option<String> {
        let gone = gone(&self.book, to);
        let engine = self.follower.as_mut().filter(|_| !gone.is_empty())?;
        let found = engine.against(&self.book, gone);
        let names: Vec<String> = found.iter().take(Built::AGAINST - 1).map(|id| named(&self.book, id)).collect();
        let more = if found.len() > names.len() { " and others" } else { "" };
        (!names.is_empty()).then(|| format!("what stood against it stays: {}{more}", names.join(", ")))
    }
}

/// Every solid of `was` that stands no more in `now`.
fn gone(was: &Book, now: &Book) -> Vec<(PartId, PlaceId)> {
    let live = |p: &&Part| !p.meta.deleted;
    let mut gone = Vec::new();
    for part in was.parts.iter().filter(live) {
        let id = part.id();
        let left = now.part(&id).filter(live);
        let stands = |place| left.is_some_and(|p| p.def.places.iter().any(|at| at.id == place));
        gone.extend(part.def.places.iter().filter(|at| !stands(at.id)).map(|at| (id.clone(), at.id)));
    }
    gone
}
