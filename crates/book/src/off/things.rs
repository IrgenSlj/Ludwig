//! The same of things: the solids at each of their places, and what is drawn (V555, V556). What is hidden in the model is so in 3D and
//! in every view that each project has; a drawing of one's own keeps what it hides to itself.
//!
//! A solid and the lines it is made from are one thing: either picks both, and the lines follow the solid.

use super::{Act, Mark, Marked, Off, Others, act, depth, is_own};
use crate::across;
use crate::edit::Edit;
use crate::model::{Book, Item, ItemId, Sheet, SheetId};
use crate::part::{Part, PartId};
use crate::places::PlaceId;
use crate::section;
use std::collections::{HashMap, HashSet};

/// What of a drawing or of the model is picked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen {
    pub items: Vec<(SheetId, ItemId)>,
    pub solids: Vec<(PartId, PlaceId)>,
}

/// All that is hidden and locked together.
#[derive(Default)]
struct Meant<'a> {
    solids: Vec<(&'a Part, PlaceId, Mark)>,
    items: Vec<(&'a Sheet, &'a Item)>,
    /// The lines that solids are made from.
    lines: Vec<(&'a Sheet, &'a Item)>,
}

impl Book {
    /// What a mark on `on` is for: that drawing where it is one of one's own, else the model with its drawings.
    fn things<'a>(&'a self, on: Option<&SheetId>) -> Meant<'a> {
        if let Some(own) = on.and_then(|id| self.sheet(id)).filter(|s| !across::in_model(s)) {
            let items = own.live().filter(|i| !section::is_cut(own, i)).map(|i| (own, i)).collect();
            return Meant { solids: self.solids_on(own), items, lines: Vec::new() };
        }
        let free = |sheet: &'a Sheet| {
            let drawn = move |i: &&Item| !section::is_cut(sheet, i) && !across::is_line(sheet, i);
            sheet.live().filter(drawn).map(move |i| (sheet, i))
        };
        let parts = || self.parts.iter().filter(|p| !p.meta.deleted);
        let made: HashSet<(&str, &str)> =
            parts().flat_map(|p| p.def.drawn().map(|line| (&*p.def.of.0, &*line.0))).collect();
        let of_solid = |(sheet, item): &(&Sheet, &Item)| made.contains(&(&*sheet.head.meta.id, &*item.meta.id));
        let sheets = || self.sheets.iter().filter(|s| !s.head.meta.deleted);
        Meant {
            solids: parts().flat_map(|p| p.def.places.iter().map(move |at| (p, at.id, at.mark.clone()))).collect(),
            items: sheets().filter(|s| across::in_model(s)).flat_map(free).filter(|i| !of_solid(i)).collect(),
            lines: sheets().flat_map(free).filter(of_solid).collect(),
        }
    }

    /// The solids of a drawing that is filled from them, each with its mark there.
    fn solids_on(&self, own: &Sheet) -> Vec<(&Part, PlaceId, Mark)> {
        if own.head.shows.is_none() || !is_own(own) {
            return Vec::new();
        }
        let marks = self.solids_out(&own.head);
        let marks: HashMap<(&str, PlaceId), &Mark> = marks.iter().map(|m| ((&*m.part.0, m.place), &m.mark)).collect();
        let parts = self.parts.iter().filter(|p| !p.meta.deleted);
        let places = parts.flat_map(|p| p.def.places.iter().map(move |at| (p, at.id)));
        places
            .map(|(p, at)| (p, at, marks.get(&(&*p.meta.id, at)).map_or_else(Mark::default, |m| (*m).clone())))
            .collect()
    }

    /// All that a mark on `on` is for.
    pub fn all_things(&self, on: Option<&SheetId>) -> Chosen {
        let Meant { solids, items, .. } = self.things(on);
        Chosen {
            items: items.into_iter().map(|(sheet, item)| (sheet.id(), ItemId(item.meta.id.clone()))).collect(),
            solids: solids.into_iter().map(|(part, at, _)| (part.id(), at)).collect(),
        }
    }

    /// How many times things are set alone there, one inside the other.
    pub fn things_deep(&self, on: Option<&SheetId>) -> u32 {
        let all = self.things(on);
        depth(all.solids.iter().map(|(.., mark)| mark).chain(all.items.iter().map(|(_, i)| &i.mark)))
    }

    /// Whether the last to be set alone were so by this: the others are hidden for now, or locked.
    pub fn things_alone(&self, on: Option<&SheetId>, others: Others) -> bool {
        let all = self.things(on);
        let marks: Vec<&Mark> =
            all.solids.iter().map(|(.., mark)| mark).chain(all.items.iter().map(|(_, i)| &i.mark)).collect();
        let deep = depth(marks.iter().copied());
        marks.iter().filter_map(|m| Some((m.off, m.was.last().filter(|b| b.at == deep)?.off))).any(|(now, was)| {
            match others {
                Others::Hidden => now.hidden && !was.hidden,
                Others::Locked => now.locked && !was.locked,
                Others::Faded => now.faded && !was.faded,
            }
        })
    }

    /// The edits that do it to what is `chosen` on the drawing `on`, or in 3D. None where all is so already.
    pub fn mend_things(&self, on: Option<&SheetId>, what: Act, chosen: &Chosen) -> Vec<Edit> {
        let all = self.things(on);
        // A line that a view has of a solid, or of another drawing, is meant as that.
        let mut of_views = Vec::new();
        let mut items: HashSet<(&str, &str)> = HashSet::new();
        for (sheet, id) in &chosen.items {
            let Some(on) = self.sheet(sheet) else { continue };
            match on.item(id).and_then(|i| section::solid_of(on, i)) {
                Some(solid) => of_views.push(solid),
                None => drop(items.insert(across::line_of(on, &id.0).unwrap_or((&sheet.0, &id.0)))),
            }
        }
        let solids = chosen.solids.iter().chain(&of_views);
        let solids: HashSet<(&str, PlaceId)> = solids.map(|(part, at)| (&*part.0, *at)).collect();
        let line = |part: &Part| part.def.drawn().any(|line| items.contains(&(&*part.def.of.0, &*line.0)));
        let picks = |part: &Part, at| solids.contains(&(&*part.meta.id, at)) || line(part);
        let item = |sheet: &Sheet, item: &Item| {
            items.contains(&(&*sheet.head.meta.id, &*item.meta.id))
                || section::solid_of(sheet, item).is_some_and(|(part, at)| solids.contains(&(&*part.0, at)))
        };

        let mut marks: Vec<(Mark, bool)> =
            all.solids.iter().map(|(part, at, mark)| (mark.clone(), picks(part, *at))).collect();
        marks.extend(all.items.iter().map(|(sheet, i)| (i.mark.clone(), item(sheet, i))));
        act(&mut marks, what);

        let of_items = marks.split_off(all.solids.len());
        let own = on.and_then(|id| self.sheet(id)).filter(|s| is_own(s));
        let (mut edits, lines) = match own {
            Some(own) => (of_own(own, &all.solids, &marks), Lines::new()),
            None => of_model(&all.solids, &marks),
        };
        let of_lines = all.lines.iter().filter_map(|&(sheet, i)| {
            let off = *lines.get(&(&*sheet.head.meta.id, &*i.meta.id))?;
            Some((sheet, i, Mark { off, was: Vec::new() }))
        });
        let of_items = all.items.iter().zip(of_items).map(|(&(sheet, i), (to, _))| (sheet, i, to));
        let set = of_items.chain(of_lines).filter(|(_, i, to)| i.mark != *to);
        edits.extend(set.map(|(sheet, i, mark)| Edit::MarkItem {
            sheet: sheet.id(),
            id: ItemId(i.meta.id.clone()),
            mark,
        }));
        edits
    }
}

/// How a line is with the solids made from it, by its drawing and itself.
type Lines<'a> = HashMap<(&'a str, &'a str), Off>;

/// Marks the solids on a drawing of one's own, each with its mark now.
fn of_own(own: &Sheet, solids: &[(&Part, PlaceId, Mark)], marks: &[(Mark, bool)]) -> Vec<Edit> {
    let all = || solids.iter().zip(marks);
    if all().all(|((.., was), (to, _))| was == to) {
        return Vec::new();
    }
    let said = all().filter(|(_, (to, _))| !to.is_none());
    let marked = said.map(|((part, place, _), (to, _))| Marked { part: part.id(), place: *place, mark: to.clone() });
    vec![Edit::MarkSolids { sheet: own.id(), marks: marked.collect() }]
}

/// Marks the solids in the model, and says how the lines they are made from are then: a line is hidden with the last of its solids, and
/// locked with the first.
fn of_model<'a>(solids: &[(&'a Part, PlaceId, Mark)], marks: &[(Mark, bool)]) -> (Vec<Edit>, Lines<'a>) {
    let (mut edits, mut lines) = (Vec::new(), Lines::new());
    let all: Vec<_> = solids.iter().zip(marks).collect();
    for of in all.chunk_by(|(a, _), (b, _)| a.0.meta.id == b.0.meta.id) {
        let part = of[0].0.0;
        let set = of.iter().filter(|((.., was), (to, _))| was != to);
        let set: Vec<(PlaceId, Mark)> = set.map(|((_, at, _), (to, _))| (*at, to.clone())).collect();
        if !set.is_empty() {
            edits.push(Edit::MarkPart { id: part.id(), marks: set });
        }
        for (_, (Mark { off, .. }, _)) in of {
            for line in part.def.drawn() {
                let so = lines.entry((&*part.def.of.0, &*line.0)).or_insert(Off { hidden: true, ..Off::default() });
                so.hidden &= off.hidden;
                so.locked |= off.locked;
            }
        }
    }
    (edits, lines)
}
