//! A proposal as JSON: whole for the page, which proves by it that it and the program agree to the bit, and in short for an
//! agent, which reads every word of it again in each round (PLAN OC11f).

use super::Proposal;
use super::call::length;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::inspect::{Shape, Short};
use ludwig_book::json::{Out, ToJson};
use ludwig_book::model::{Body, Definition, ItemId, PartId, Place, SheetId};

/// How many new solids are told one by one, as many as the places of one that are, and in short how many items.
const TOLD: usize = 8;
/// How many items an answer in short names at all. Past that it gives their count, and a look at the sheet names the rest: an
/// array of a thousand is no reason to refuse it for the length of its answer.
const NAMED: usize = 200;

/// The base, the proposal's id, what it makes, and what it changes and removes where it does.
impl ToJson for Proposal {
    fn write(&self, out: &mut Out) {
        struct Made<'a>(&'a ItemId, &'a Body);
        impl ToJson for Made<'_> {
            fn write(&self, out: &mut Out) {
                let long = length(self.1);
                out.obj().field("id", &self.0.0).field("body", self.1).field_if(long.is_some(), "length", &long);
            }
        }
        struct Changed<'a>(&'a ItemId, &'a Body, &'a Place);
        impl ToJson for Changed<'_> {
            fn write(&self, out: &mut Out) {
                out.obj().field("id", &self.0.0).field("body", self.1).field("place", self.2);
            }
        }
        let made: Vec<Made> = self.made().map(|(id, b)| Made(id, b)).collect();
        let changed: Vec<Changed> = self.changed.iter().map(|c| Changed(&c.id, &c.body, &c.place)).collect();
        self.record(out, &made, &changed, usize::MAX);
    }
}

/// The same in short: each item once, as it stands at the end and as a look at its sheet tells it, its length exact.
pub struct InShort<'a>(pub &'a Proposal);

impl ToJson for InShort<'_> {
    fn write(&self, out: &mut Out) {
        let all = &self.0.changed;
        // A copy is made and then put in its place: one item, told once.
        let end = |id: &ItemId| all.iter().find(|c| c.id == *id).map(|c| (&c.body, c.place));
        let made = self.0.made().enumerate().map(|(n, (id, body))| {
            let now = (n < TOLD).then(|| end(id).unwrap_or((body, Place::default())));
            Said { id, now, was: None }
        });
        let made: Vec<Said> = made.collect();
        let changed = all.iter().filter(|c| !made.iter().any(|m| *m.id == c.id)).enumerate();
        let changed =
            changed.map(|(n, c)| Said { id: &c.id, now: (n < TOLD).then_some((&c.body, c.place)), was: c.was });
        self.0.record(out, &made, &changed.collect::<Vec<_>>(), NAMED);
    }
}

/// A path as a look tells it, anything else whole; past the first [`TOLD`] only its id.
struct Said<'a> {
    id: &'a ItemId,
    now: Option<(&'a Body, Place)>,
    /// The box round it before.
    was: Option<[f64; 4]>,
}

impl ToJson for Said<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("id", &self.id.0).field_if(self.was.is_some(), "was", &self.was.map(|b| b.map(Short)));
        match &self.now {
            Some((body @ Body::Path(_), place)) => Shape { body, place }.told(&mut o, true),
            Some((body, place)) => {
                o.field("body", body).field_if(*place != Place::default(), "place", place);
            }
            None => {}
        }
    }
}

struct Solid<'a>(&'a PartId, &'a Definition);

impl ToJson for Solid<'_> {
    fn write(&self, out: &mut Out) {
        self.1.told(out.obj().field("id", &self.0.0));
    }
}

struct Figure<'a>(&'a SheetId, &'a str, usize);

impl ToJson for Figure<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("id", &self.0.0).field("name", &self.1).field_if(self.2 > 0, "items", &self.2);
    }
}

impl Proposal {
    fn record<M: ToJson, C: ToJson>(&self, out: &mut Out, made: &[M], changed: &[C], most: usize) {
        let of = |all: usize| all.min(most);
        let figures: Vec<Figure> = self.figures().map(|(id, name)| Figure(id, name, self.items_on(id))).collect();
        let parts: Vec<Solid> = self.parts().map(|(id, def)| Solid(id, def)).take(TOLD).collect();
        let part_count = self.parts().count();
        let reset: Vec<Solid> = self.reset().map(|(id, def)| Solid(id, def)).take(TOLD).collect();
        let reset_count = self.reset().count();
        let removed: Vec<_> = self.removed().map(|id| &id.0).collect();
        let mut o = out.obj();
        o.field("base", &self.base)
            .field("proposal", &self.id)
            .field("made", &&made[..of(made.len())])
            .field_if(made.len() > most, "made_count", &made.len())
            .field_if(!figures.is_empty(), "figures", &figures)
            .field_if(!parts.is_empty(), "parts", &parts)
            .field_if(part_count > TOLD, "part_count", &part_count)
            .field_if(!reset.is_empty(), "changed_parts", &reset)
            .field_if(reset_count > TOLD, "changed_part_count", &reset_count)
            .field_if(!changed.is_empty(), "changed", &&changed[..of(changed.len())])
            .field_if(changed.len() > most, "changed_count", &changed.len())
            .field_if(!removed.is_empty(), "removed", &&removed[..of(removed.len())])
            .field_if(removed.len() > most, "removed_count", &removed.len())
            .field_if(self.deletes(), "deletes", &true)
            .field_if(self.paper.is_some(), "paper", &self.paper)
            .field_if(!self.reach.is_empty(), "reach", &self.reach);
        if LUDWIG {
            o.field_if(!self.solids.is_empty(), "solids", &&self.solids[..self.solids.len().min(TOLD)]).field_if(
                self.solids.len() > TOLD,
                "solid_count",
                &self.solids.len(),
            );
        }
        o.field_if(self.layer.is_some(), "layer", &self.layer)
            .field_if(!self.notes.is_empty(), "notes", &self.notes)
            .field("checks", &self.verdicts)
            .field("ok", &self.ok());
    }
}
