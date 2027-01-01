//! A proposal as JSON: whole for the page, which proves by it that it and the program agree to the bit, and in short for an
//! agent, which reads every word of it again in each round (OC11f).

use super::Proposal;
use super::call::length;
use ludwig_book::inspect::Shape;
use ludwig_book::json::Short;
use ludwig_book::json::{self, Out, ToJson};
use ludwig_book::model::{Body, Book, Definition, ItemId, PartId, Place, SheetId};
use ludwig_book::section::{Apart, Bulk};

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

impl InShort<'_> {
    /// The agent checks this limit again after adding the sheet to the record.
    pub const MAX_BYTES: usize = 16 * 1024;
}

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

/// A solid as it was built, called as every list of solids calls one: by `id` and `name` (PLAN 3.4).
struct Built<'a>(&'a (String, Bulk));

impl ToJson for Built<'_> {
    fn write(&self, out: &mut Out) {
        let (name, bulk) = self.0;
        bulk.told(out.obj().field("id", &bulk.part.0).field_if(!name.is_empty(), "name", name));
    }
}

struct Figure<'a>(&'a SheetId, &'a str, usize);

impl ToJson for Figure<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("id", &self.0.0).field("name", &self.1).field_if(self.2 > 0, "items", &self.2);
    }
}

/// A solid by its name and its id, for a program.
pub(super) fn named(book: &Book, id: &PartId) -> String {
    match book.part(id).map(|p| &p.def.name) {
        Some(label) if !label.is_empty() && label.len() <= 128 && *label != id.0 => format!("{label} ({})", id.0),
        _ => id.0.clone(),
    }
}

impl Proposal {
    /// Report a new miss once. Names can change or be shared, so always identify both parts by id.
    pub(super) fn warn(&mut self, book: &Book, sheet: &SheetId, missed: Vec<Apart>) {
        if missed.is_empty() {
            return;
        }
        let name = |id: &PartId| named(book, id);
        // Include the sheet, the notes field and the count of any further misses in the allowance.
        let used = json::to_string(&InShort(self)).len() + json::to_string(&sheet.0).len();
        let mut room = InShort::MAX_BYTES.saturating_sub(used + 128);
        let mut pairs = missed.into_iter();
        while let Some(pair) = pairs.next() {
            let line = format!("{} no longer touches {}", name(&pair.tool), name(&pair.part));
            let Some(left) = room.checked_sub(json::to_string(&line).len() + 1) else {
                self.notes.push(format!("{} more contacts lost", pairs.len() + 1));
                break;
            };
            room = left;
            self.notes.push(line);
        }
    }

    fn record<M: ToJson, C: ToJson>(&self, out: &mut Out, made: &[M], changed: &[C], most: usize) {
        let of = |all: usize| all.min(most);
        let figures: Vec<Figure> = self.figures().map(|(id, name)| Figure(id, name, self.items_on(id))).collect();
        let parts: Vec<Solid> = self.parts().map(|(id, def)| Solid(id, def)).take(TOLD).collect();
        let part_count = self.parts().count();
        let reset: Vec<Solid> = self.reset().map(|(id, def)| Solid(id, def)).take(TOLD).collect();
        let reset_count = self.reset().count();
        let built: Vec<Built> = self.solids.iter().map(Built).take(TOLD).collect();
        let removed: Vec<_> = self.removed().map(|id| &id.0).collect();
        let mut o = out.obj();
        o.field("base", &self.base)
            .field("proposal", &self.id)
            .field("made", &&made[..of(made.len())])
            .field_if(made.len() > most, "made_count", &made.len())
            .field_if(!figures.is_empty(), "figures", &figures)
            .field_if(self.opens.is_some(), "opens", &self.opens.as_ref().map(|id| &id.0))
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
            .field_if(!self.reach.is_empty(), "reach", &self.reach)
            .field_if(!built.is_empty(), "solids", &built)
            .field_if(self.solids.len() > TOLD, "solid_count", &self.solids.len())
            .field_if(self.layer.is_some(), "layer", &self.layer)
            .field_if(!self.notes.is_empty(), "notes", &self.notes)
            .field_if(!self.hints.is_empty(), "hints", &self.hints)
            .field("checks", &self.verdicts)
            .field("ok", &self.ok());
    }
}

#[test]
fn the_contact_list_fits_the_room_left_in_the_proposal() {
    let mut p = Proposal::back("test".into(), 1);
    let earlier = "x".repeat(15_000);
    p.notes.push(earlier.clone());
    let pairs =
        (0..100).map(|i| Apart { part: PartId(format!("wall-{i}")), tool: PartId(format!("window-{i}")) }).collect();
    p.warn(&Book::new("contact"), &SheetId("sheet".into()), pairs);
    assert!(json::to_string(&InShort(&p)).len() < 16 * 1024);
    assert_eq!(p.notes[0], earlier);
    assert!(p.notes[1].contains("window-0") && p.notes[1].contains("wall-0"));
    let more = p.notes.last().unwrap().split_whitespace().next().unwrap().parse::<usize>().unwrap();
    assert_eq!(p.notes.len() - 2 + more, 100);
}
