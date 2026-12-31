//! Match properties (H6): a tap on an item takes its style, and each tap on another item gives it that style, one
//! edit each. The pen goes over whole, except that a size goes over only between notes or between marks (a note's
//! size is its lettering), and only a hatch keeps an outline; a hatch given to a hatch takes its pattern too. The
//! item goes on the layer the style came from (V119). A tap on empty paper or on the item it took from, or Escape, lets
//! the style go, and the next tap takes again. What is drawn from then on has that look too, and goes on that layer (V188). The item it took from is outlined while it holds the style.

use super::talk::{Talk, Where};
use super::{Cx, Draft, Event, Outcome, Tool, under};
use crate::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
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

    /// A tap at `p`: takes the style of the topmost item there, or gives it the style taken.
    fn tap(&mut self, p: Point2, cx: &mut Cx) -> Vec<Edit> {
        let top = under(cx, p).into_iter().next();
        let book = cx.book;
        match (top.and_then(|id| book.sheet(cx.sheet)?.item(&id)), &self.taken) {
            (Some(item), Some(t)) if t.from.0 != item.meta.id => return give(t, item, cx),
            (Some(item), None) => self.taken = Some(take(item, book)),
            _ => self.taken = None,
        }
        Vec::new()
    }
}

/// The edits that give `items` the look of the topmost thing at `p`; `None` where nothing lies there.
pub(super) fn from(p: Point2, items: &[ItemId], cx: &mut Cx) -> Option<Vec<Edit>> {
    let top = under(cx, p).into_iter().next()?;
    let sheet = cx.book.sheet(cx.sheet)?;
    let taken = take(sheet.item(&top)?, cx.book);
    let others = items.iter().filter(|id| **id != top).filter_map(|id| sheet.item(id));
    Some(others.flat_map(|item| give(&taken, item, cx)).collect())
}

/// `{"like": id, "items": [ids]}`: a tap on the one, then on each of the others.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let from: ItemId = Fields::of(args).and_then(|f| f.req("like")).map(ItemId).map_err(|e| e.to_string())?;
    let (sheet, items) = crate::pad::named(args, cx)?;
    let one =
        sheet.item(&from).filter(|i| !i.meta.deleted).ok_or_else(|| format!("{} is not on this sheet", from.0))?;
    let taken = take(one, cx.book);
    let others = items.iter().filter(|id| **id != from).filter_map(|id| sheet.item(id));
    Ok(others.flat_map(|item| give(&taken, item, cx)).collect())
}

fn take(item: &Item, book: &Book) -> Taken {
    let from = ItemId(item.meta.id.clone());
    let fill = match &item.body {
        Body::Hatch(h) => Some(h.fill.clone()),
        _ => None,
    };
    Taken { from, ink: book.ink(item), fill, note: matches!(item.body, Body::Note(_)) }
}

/// The edits that give `item` the style taken; none where it has it already.
fn give(t: &Taken, item: &Item, cx: &Cx) -> Vec<Edit> {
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
        edits.push(Edit::Lay {
            sheet: cx.sheet.clone(),
            id: id.clone(),
            layer: t.ink.layer.clone(),
            own: Own::default(),
        });
    }
    if moves || pen != was {
        edits.push(Edit::Restyle { sheet: cx.sheet.clone(), id: id.clone(), pen });
    }
    if let (Body::Hatch(h), Some(fill)) = (&item.body, &t.fill) {
        let fill = fill.onto(Some(&h.fill));
        if h.fill != fill {
            edits.push(Edit::Refill { sheet: cx.sheet.clone(), id, fill });
        }
    }
    edits
}

impl Tool for Matcher {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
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

    fn abort(&mut self) -> Outcome {
        self.taken = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.taken.is_some()
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new(match self.taken {
            None => "Click what to take the look from; what you draw next has it too",
            Some(_) => "Click each thing to give it to · Esc lets it go",
        })
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
