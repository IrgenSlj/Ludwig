//! Stretch, by hand and by call (PLAN F2): every corner and end in a window goes by one vector, and the lines between a corner that goes
//! and one that stays follow. What lies wholly in the window moves; a dimension follows the edges it was laid on.

use crate::Command;
use crate::fields;
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::hit::Window;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{self, Body, Item, ItemId, Place};
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_plane::edge::pulled;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Cx, Draft, Event, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

use crate::call::two;
use crate::cut::{placed_path, refusal};
use crate::mark;
use crate::refs::TOL;
use crate::tool::{picked, target};
use crate::touch::{Touch, then};

pub(crate) const COMMAND: Command = Command::new(
    "Moves every corner inside a window; the lines to the others follow.",
    Entry::tool(
        &ludwig::STRETCH,
        tool,
        Call::new(call, r#"{"corners":[[55,35],[65,65]],"base":[60,40],"target":[70,40]}"#),
    ),
    &[fields::CORNERS, fields::BASE, fields::TARGET],
);

const NOTHING: &str = "no corner and no end lies in the window";

/// The items as they are after it.
fn stretched(cx: &Cx, corners: [Point2; 2], by: Vec2) -> Result<Vec<Item>, &'static str> {
    let sheet = cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
    let bounds = Window { from: corners[0], to: corners[1] }.bounds();
    // From left to right a window takes what lies wholly in it.
    let inside = Window { from: bounds.min, to: bounds.max }.items(cx.book, sheet);
    let taken = |p: Point2| bounds.min.x <= p.x && p.x <= bounds.max.x && bounds.min.y <= p.y && p.y <= bounds.max.y;
    let mut all = Vec::new();
    for item in sheet.live().filter(|i| !cx.book.hides(i)) {
        let moved = || Item { place: Place::translate(by).after(&item.place), ..item.clone() };
        match &item.body {
            Body::Path(body) => {
                let path = pulled(&placed_path(item, &body.path)?, taken, by, TOL).map_err(|r| refusal(r.why))?;
                all.extend(path.map(|path| {
                    let body = Body::Path(model::Path::new(path, body.scale));
                    Item { body, place: Place::IDENTITY, ..item.clone() }
                }));
            }
            Body::Dimension(d) if d.on[0].is_some() && d.on[1].is_some() => {}
            Body::Construction(c) if taken(c.placed(&item.place).at) => all.push(moved()),
            _ if inside.iter().any(|i| i.meta.id == item.meta.id) => all.push(moved()),
            _ => {}
        }
    }
    if all.is_empty() { Err(NOTHING) } else { Ok(all) }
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
    let curves = crate::call::curves(cx);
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
    Box::new(Stretch(Vec::new(), Touch::default()))
}

/// The window's corners, or a drag over it, then from where to where.
struct Stretch(Vec<Point2>, Touch);

impl Stretch {
    fn at(&mut self, p: Point2, place: bool, cx: &mut Cx) -> Outcome {
        if let [] | [_] = self.0[..] {
            let mut draft = Draft::default();
            if let Some(&from) = self.0.first() {
                draft.parts.push(paint::window(&Window { from, to: p }, cx.units_per_px, paint::SELECT));
            }
            if place {
                self.0.push(p);
                if let [a, b] = self.0[..]
                    && let Err(why) = stretched(cx, [a, b], Vec2::ZERO)
                {
                    self.0.clear();
                    return Outcome::refusal(why);
                }
            }
            return Outcome::draft(draft);
        }
        let (curves, hit) = target(p, cx, self.0.get(2).copied(), &[]);
        let (at, _) = picked(p, &curves, hit.as_ref());
        let mut draft = Draft::default();
        if let [a, b, base] = self.0[..] {
            match stretched(cx, [a, b], at - base) {
                Ok(items) if place => {
                    self.0.clear();
                    return Outcome { draft: Some(Draft::default()), ..Outcome::commit(edits(cx, items)) };
                }
                Ok(items) => {
                    for item in &items {
                        draft.parts.extend(Derived::on(cx.book, cx.print(), item).parts);
                        draft.hidden.push(ItemId(item.meta.id.clone()));
                    }
                }
                Err(why) if place => return Outcome::refusal(why),
                Err(_) => {}
            }
        } else if place {
            self.0.push(at);
        }
        draft.parts.extend(hit.map(|s| mark::mark(&s, cx.units_per_px)));
        Outcome::draft(draft)
    }
}

impl Tool for Stretch {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        if let Event::Cancel = ev {
            self.1 = Touch::default();
            return Outcome::clear();
        }
        let points = self.1.points(ev, cx.units_per_px).into_iter().flatten();
        points.fold(Outcome::default(), |out, (at, take)| then(out, self.at(at, take, cx)))
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.0.clear();
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !self.0.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.0.len(), 4]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = [
            "Drag a window over the corners to move",
            "Pick the window\u{2019}s other corner",
            "Pick where from",
            "Pick where to",
        ];
        let step = if self.0.len() == 1 { Step::Corner } else { Step::default() };
        Talk::new(wants[self.0.len().min(3)]).step(step)
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
