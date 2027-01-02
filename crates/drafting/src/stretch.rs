//! Stretch, by hand and by call (F2): every corner and end in a window goes by one vector, and the lines between a corner that goes
//! and one that stays follow. What lies wholly in the window moves; a dimension follows the edges it was laid on. Solids have no
//! window: one end of them goes (`ends`).

mod ends;
mod pulls;

use crate::Command;
use crate::call::two;
use crate::cut::{placed_path, refusal};
use crate::fields;
use crate::refs::TOL;
use crate::steps::{Found, Heard, Steps, Takes, hand, unused};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::hit::Window;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{self, Body, Item, ItemId, PartId, Place};
use ludwig_book::paint;
use ludwig_book::places::PlaceId;
use ludwig_ops::table::ludwig;
use ludwig_plane::edge::pulled;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

pub(crate) const COMMAND: Command = Command::new(
    "Moves the corners in a window, or one end of solids.",
    Entry::tool(
        &ludwig::STRETCH,
        tool,
        Call::new(call, r#"{"corners":[[55,35],[65,65]],"base":[60,40],"target":[70,40]}"#),
    ),
    &[fields::CORNERS, fields::BASE, fields::TARGET, fields::PARTS, fields::PLACE, fields::POSITIONS, fields::ALONE],
);

use ends::Ends;
use pulls::Pulls;

const NOTHING: &str = "no corner and no end lies in the window";

/// The items as they are after it.
fn stretched(cx: &Cx, corners: [Point2; 2], by: Vec2) -> Result<Vec<Item>, &'static str> {
    let sheet = cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
    let bounds = Window { from: corners[0], to: corners[1] }.bounds();
    // From left to right a window takes what lies wholly in it.
    let inside = Window { from: bounds.min, to: bounds.max }.items(cx.book, sheet);
    let taken = |p: Point2| bounds.min.x <= p.x && p.x <= bounds.max.x && bounds.min.y <= p.y && p.y <= bounds.max.y;
    let mut all = Vec::new();
    for item in sheet.live().filter(|i| !cx.book.passes(sheet.head.left_out(), i)) {
        let moved = || Item { place: Place::translate(by).after(&item.place), ..item.clone() };
        match &item.body {
            Body::Path(_) => all.extend(pulled_item(item, taken, by)?),
            Body::Dimension(d) if d.on[0].is_some() && d.on[1].is_some() => {}
            Body::Construction(c) if taken(c.placed(&item.place).at) => all.push(moved()),
            _ if inside.iter().any(|i| i.meta.id == item.meta.id) => all.push(moved()),
            _ => {}
        }
    }
    if all.is_empty() { Err(NOTHING) } else { Ok(all) }
}

/// A line with those of its ends and corners that are `taken` gone by `by`; none where none is.
fn pulled_item(item: &Item, taken: impl Fn(Point2) -> bool, by: Vec2) -> Result<Option<Item>, &'static str> {
    let Body::Path(body) = &item.body else { return Ok(None) };
    let path = pulled(&placed_path(item, &body.path)?, taken, by, TOL).map_err(|r| refusal(r.why))?;
    let at = |path| Body::Path(model::Path::new(path, body.scale));
    Ok(path.map(|path| Item { body: at(path), place: Place::IDENTITY, ..item.clone() }))
}

/// Shows an item as it would be, in place of itself.
fn drawn_as(cx: &Cx, item: &Item, draft: &mut Draft) {
    draft.parts.extend(Derived::on(cx.book, cx.drawn_on(), item).parts);
    draft.hidden.push(ItemId(item.meta.id.clone()));
}

fn edits(cx: &Cx, items: Vec<Item>) -> Vec<Edit> {
    let on = cx.sheet;
    let edit = |item: Item| {
        let (sheet, id) = (on.clone(), ItemId(item.meta.id));
        match item.body {
            Body::Path(body) => Edit::Reshape { sheet, id, path: body.path },
            _ => Edit::Place { sheet, id, place: item.place },
        }
    };
    items.into_iter().map(edit).collect()
}

/// `{"corners": [ref, ref], "base": ref, "target": ref}`: the window, then from where to where.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let given = |key: &str| args.get(key).is_some();
    if given("parts") {
        if ["corners", "base", "target"].into_iter().any(given) {
            return Err("give `parts` with `positions`, or `corners`, `base` and `target` for lines".into());
        }
        return ends::call(&fields, cx);
    }
    let curves = crate::refs::curves(cx);
    let read = |f: Fields| {
        let at = |key| {
            curves.resolve(&f.req(key)?, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key))
        };
        Ok((two(&f, &curves, "corners")?, at("target")? - at("base")?))
    };
    let (corners, by) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let items = stretched(cx, corners, by)?;
    Ok(edits(cx, items))
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Stretch(Vec::new()))
}

/// The window's corners, or a drag over it, then from where to where.
struct Stretch(Vec<Point2>);

impl Steps for Stretch {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.0.len() < 2 { Takes::Side } else { Takes::Place(self.0.get(2).copied()) }
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let mut draft = Draft::default();
        match self.0[..] {
            [a, b, base] => match stretched(cx, [a, b], at - base) {
                Ok(mut items) if take => {
                    self.forget();
                    let mut ids: Vec<ItemId> = items.iter().map(|i| ItemId(i.meta.id.clone())).collect();
                    let said = cx.free(&mut ids);
                    items.retain(|i| ids.iter().any(|id| id.0 == i.meta.id));
                    return Outcome { said, ..Outcome::commit(edits(cx, items)) };
                }
                Err(why) if take => return Outcome::refusal(why),
                items => {
                    for item in items.iter().flatten() {
                        drawn_as(cx, item, &mut draft);
                    }
                }
            },
            [from] => {
                draft.parts.push(paint::window(&Window { from, to: at }, cx.units_per_px, paint::SELECT));
                if take && let Err(why) = stretched(cx, [from, at], Vec2::ZERO) {
                    self.forget();
                    return Outcome::refusal(why);
                }
            }
            _ => {}
        }
        if take {
            self.0.push(at);
        }
        draft.parts.extend(mark);
        Outcome::draft(draft)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Part(id, place) if self.0.is_empty() => match cx.book.part(id).filter(|p| !p.meta.deleted) {
                Some(part) => Ends::with(part, *place, cx),
                None => Heard::Not,
            },
            Act::Pull(pull) => Pulls::with(pull),
            Act::Parts(parts) if self.0.is_empty() && !parts.is_empty() => Ends::all(parts, cx),
            _ => Heard::Not,
        }
    }

    /// A solid that is clicked in 3D is pulled there, and beside the solids it is the first corner of a window.
    fn aims(&self) -> bool {
        !self.0.is_empty()
    }

    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        Some(Vec::new())
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        unused(&items, "draw a window round the corners that move: what was selected does not count here")
    }

    fn pressed(&self) -> bool {
        true
    }

    fn back(&mut self) {
        self.0.pop();
    }

    fn forget(&mut self) {
        self.0.clear();
    }

    fn begun(&self) -> bool {
        !self.0.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.0.len(), 4]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        if at.solids && self.0.is_empty() {
            return Talk::new("Pick the solid to stretch");
        }
        let wants = [
            "Drag a window over the corners to move",
            "Pick the window\u{2019}s other corner",
            "Pick where from",
            "Pick where to",
        ];
        let step = if self.0.len() == 1 { Step::Corner } else { Step::default() };
        Talk::new(wants[self.0.len().min(3)]).step(step)
    }
}
