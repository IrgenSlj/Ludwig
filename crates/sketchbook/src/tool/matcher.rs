//! Match properties (H6): a tap on an item takes its style, and each tap on another item gives it that style, one
//! edit each. The pen goes over whole, except that a size goes over only between notes or between marks (a note's
//! size is its lettering), and only a hatch keeps an outline; a hatch given to a hatch takes its pattern too. The
//! item goes on the layer the style came from (V119). A tap on empty paper or on the item it took from, or Escape, lets
//! the style go, and the next tap takes again. What is drawn from then on has that look too, and goes on that layer (V188). The item it took from is outlined while it holds the style.
//!
//! In 3D it is a solid that gives its look, with its material, and each solid clicked then takes it (V402). A place of a part that
//! stands in several is given it alone.

use super::talk::{Talk, Where};
use super::{Act, Away, Cx, Draft, Event, Outcome, Seeks, Spot, Things, Tool, under};
use crate::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::facts::Worn;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer::{Ink, Own};
use ludwig_book::model::{Body, Book, Fill, Item, ItemId};
use ludwig_book::paint::{Geom, Part, SELECT};

/// The style taken, and the item it came from.
#[derive(Clone, Debug, PartialEq)]
struct Taken {
    from: ItemId,
    ink: Ink,
    fill: Option<Fill>,
    note: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Matcher {
    taken: Option<Taken>,
    /// The solid the look came from, and that look.
    solid: Option<(Spot, Worn)>,
}

impl Matcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// What the pen looks like from now on.
    fn source(&self) -> Option<ItemId> {
        self.taken.as_ref().map(|t| t.from.clone())
    }

    /// The item the style came from, outlined.
    fn draft(&self, cx: &mut Cx) -> Draft {
        let mut draft = Draft::default();
        let Some(t) = &self.taken else { return draft };
        let Some(item) = cx.book.sheet(cx.sheet).and_then(|s| s.item(&t.from)).filter(|i| !i.meta.deleted) else {
            return draft;
        };
        if let Some(b) = cx.cache.get(cx.book, cx.sheet, item).extent() {
            draft.parts.push(Part { geom: Geom::Frame(b.ring()), colour: SELECT });
        }
        draft
    }

    /// A solid clicked: it gives its look, or takes the one that is held. Clicked again, the one that gave it lets it go.
    fn solid(&mut self, spot: &Spot, cx: &Cx) -> Outcome {
        match &self.solid {
            Some((from, _)) if from == spot => self.solid = None,
            Some((_, worn)) => return Outcome::commit(dress(worn, spot, cx)),
            None => {
                let part = cx.book.part(&spot.0).filter(|p| !p.meta.deleted);
                self.solid = part.map(|p| (spot.clone(), Worn::of(cx.book, p, spot.1)));
            }
        }
        Outcome::default()
    }

    /// A tap at `p`: takes the style of the topmost item there, or gives it the style taken.
    fn tap(&mut self, p: Point2, cx: &mut Cx) -> Vec<Edit> {
        let top = under(cx, p).into_iter().next();
        let book = cx.book;
        let sheet = book.sheet(cx.sheet);
        match (top.and_then(|id| sheet?.item(&id)), &self.taken) {
            (Some(item), Some(t)) if t.from.0 != item.meta.id => {
                let of = Things::drawn(book, cx.sheet, vec![ItemId(item.meta.id.clone())]);
                return of.lines(cx.sheet).flat_map(|line| give(t, &line, cx)).collect();
            }
            (Some(item), None) => self.taken = Some(take(item, book)),
            _ => self.taken = None,
        }
        Vec::new()
    }
}

/// The edits that give these lines the look of the topmost thing at `p`; `None` where nothing lies there.
pub(super) fn from(p: Point2, to: &Things, cx: &mut Cx) -> Option<Vec<Edit>> {
    let top = under(cx, p).into_iter().next()?;
    let taken = take(cx.book.sheet(cx.sheet)?.item(&top)?, cx.book);
    let others = to.lines(cx.sheet).filter(|(on, id)| (on, id) != (cx.sheet, &top));
    Some(others.flat_map(|line| give(&taken, &line, cx)).collect())
}

fn live_parts<'a>(cx: &Cx<'a>) -> impl Iterator<Item = &'a ludwig_book::model::Part> + use<'a> {
    cx.book.parts.iter().filter(|p| !p.meta.deleted)
}

/// The edit that gives a solid the look; none where it has it already.
fn dress(worn: &Worn, (id, place): &Spot, cx: &Cx) -> Vec<Edit> {
    let Some(part) = cx.book.part(id).filter(|p| !p.meta.deleted) else { return Vec::new() };
    let def = worn.onto(cx.book, part, *place);
    if def == part.def { Vec::new() } else { vec![Edit::SetPart { id: id.clone(), def }] }
}

/// `{"like": id, "items": [ids]}`: a tap on the one, then on each of the others. With `parts`, `like` is a solid too.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| Ok::<_, Error>((f.req::<String>("like")?, f.opt::<Vec<String>>("parts")?));
    let (like, parts) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    if let Some(parts) = parts {
        let live = |id: &String| live_parts(cx).find(|p| p.meta.id == *id);
        let worn = Worn::of(cx.book, live(&like).ok_or_else(|| format!("no solid {like}"))?, None);
        let mut edits = Vec::new();
        for name in &parts {
            // By its id, or all that are called so.
            let called = || live_parts(cx).filter(|p| p.def.name == *name).collect();
            let these: Vec<_> = live(name).map_or_else(called, |one| vec![one]);
            if these.is_empty() {
                return Err(format!("no solid {name}"));
            }
            for part in these.into_iter().filter(|p| p.meta.id != like) {
                edits.extend(dress(&worn, &(part.id(), None), cx));
            }
        }
        return Ok(edits);
    }
    let from = ItemId(like);
    let (sheet, items) = crate::pad::named(args, cx)?;
    let one =
        sheet.item(&from).filter(|i| !i.meta.deleted).ok_or_else(|| format!("{} is not on this sheet", from.0))?;
    let taken = take(one, cx.book);
    let others = items.into_iter().filter(|id| *id != from).map(|id| (cx.sheet.clone(), id));
    Ok(others.flat_map(|line| give(&taken, &line, cx)).collect())
}

fn take(item: &Item, book: &Book) -> Taken {
    let from = ItemId(item.meta.id.clone());
    let fill = match &item.body {
        Body::Hatch(h) => Some(h.fill.clone()),
        _ => None,
    };
    Taken { from, ink: book.ink(item), fill, note: matches!(item.body, Body::Note(_)) }
}

/// The edits that give the line `(on, id)` the style taken, on whichever drawing it lies; none where it has it already.
fn give(t: &Taken, (on, id): &Away, cx: &Cx) -> Vec<Edit> {
    let Some(item) = cx.book.sheet(on).and_then(|s| s.item(id)) else { return Vec::new() };
    let id = ItemId(item.meta.id.clone());
    let mut pen = t.ink.pen;
    if t.note != matches!(item.body, Body::Note(_)) {
        pen.size = cx.book.pen(item).size;
    }
    let pen = item.body.keeps(pen);
    let mut edits = Vec::new();
    let Ink { pen: was, layer } = cx.book.ink(item);
    let moves = cx.layered && layer != t.ink.layer;
    if moves {
        edits.push(Edit::Lay { sheet: on.clone(), id: id.clone(), layer: t.ink.layer.clone(), own: Own::default() });
    }
    if moves || pen != was {
        edits.push(Edit::Restyle { sheet: on.clone(), id: id.clone(), pen });
    }
    if let (Body::Hatch(h), Some(fill)) = (&item.body, &t.fill) {
        let fill = fill.onto(Some(&h.fill));
        if h.fill != fill {
            edits.push(Edit::Refill { sheet: on.clone(), id, fill });
        }
    }
    edits
}

impl Tool for Matcher {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            // The look of a solid goes to solids, which `act` tells of.
            Event::End { p: _, tap: Some(_) } if self.solid.is_some() => Outcome::default(),
            Event::End { p, tap: Some(_) } => {
                let had = self.taken.is_some();
                let edits = self.tap(p.at, cx);
                Outcome { edits, wears: self.source().filter(|_| !had), ..Outcome::draft(self.draft(cx)) }
            }
            _ => Outcome::default(),
        }
    }

    /// The one thing selected before is what the look comes from (V219).
    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        if items.is_empty() {
            return Outcome::default();
        }
        let [id] = &items[..] else { return Outcome::refusal("the look comes from one thing: click it") };
        let one = cx.book.sheet(cx.sheet).and_then(|s| s.item(id));
        self.taken = one.map(|item| take(item, cx.book));
        Outcome { wears: self.source(), ..Outcome::draft(self.draft(cx)) }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Part(id, place) => self.solid(&(id.clone(), *place), cx),
            Act::Parts(parts) => match &parts[..] {
                [] => Outcome::default(),
                [one] => self.solid(one, cx),
                _ => Outcome::refusal("the look comes from one solid: click it"),
            },
            _ => Outcome::default(),
        }
    }

    fn solids(&self) -> Option<Vec<Spot>> {
        self.solid.as_ref().map(|(from, _)| vec![from.clone()])
    }

    fn picks_solids(&self) -> bool {
        true
    }

    fn seeks(&mut self, _cx: &Cx) -> Seeks {
        Seeks::Line
    }

    fn abort(&mut self) -> Outcome {
        (self.taken, self.solid) = (None, None);
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.taken.is_some() || self.solid.is_some()
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(match (at.solids, self.busy()) {
            (true, false) => "Click the solid whose look to take: material, colour and layer",
            (true, true) => "Click each solid to give it to · Esc lets it go",
            (false, false) => "Click what to take the look from; what you draw next has it too",
            (false, true) => "Click each thing to give it to · Esc lets it go",
        })
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
