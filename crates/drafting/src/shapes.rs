//! Combine, by pick and by call (PLAN F2): closed paths made one, the first without the others, or what all of them cover. The first
//! keeps its id and its look, the others are used up, and what was measured on any of them follows the stretch it lies on.

use crate::fields;
use ludwig_book::edit::{Edit, Went};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer::Ink;
use ludwig_book::model::{self, Body, Item, ItemId, SheetId};
use ludwig_book::{group, paint};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_plane::offset::Fault;
use ludwig_plane::parts::stretch;
use ludwig_plane::path::Path;
use ludwig_plane::shapes::{self, How};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

use crate::cut::{nearest, placed_path};
use crate::offset::refusal;
use crate::refs::{CurveRef, TOL};
#[cfg(not(feature = "analysis"))]
use crate::region::{Lack, asked};
use crate::tool::APERTURE_PX;

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::tool(&ludwig::COMBINE, tool, Call::new(call, r#"{"items":["room","bay"],"how":"union"}"#));

/// What a program writes to call `combine`.
pub(crate) const TAKES: Takes = Takes {
    id: "combine",
    fields: &[
        fields::ITEMS,
        (
            "how",
            r#"{"enum":["union","cut","common"],"description":"Of closed paths: all of them as one, the first without the others, or only what all of them cover."}"#,
        ),
    ],
};

/// The ways, in the order Tab goes through them.
const WAYS: [(&str, How); 3] = [("union", How::Union), ("cut", How::Subtract), ("common", How::Intersect)];

const CLOSED: &str = "pick a closed path";
const ITSELF: &str = "that is the same path: pick another one";

/// [`shapes::shape`], here or by the page's analysis module.
pub(crate) fn shape(paths: &[Path], how: How) -> Result<Vec<Path>, &'static str> {
    #[cfg(feature = "analysis")]
    let made = shapes::shape(paths, how, TOL);
    #[cfg(not(feature = "analysis"))]
    let made = asked(&shapes::ask(paths, how, TOL))
        .and_then(|bytes| ludwig_plane::offset::answer(&bytes, TOL).ok_or(Lack::Foreign))
        .map_err(|lack| lack.hand())?;
    made.map_err(|fault| match (how, fault) {
        (How::Offset { .. }, fault) => refusal(fault),
        (How::Intersect, Fault::Collapsed) => "the shapes share nothing",
        (_, Fault::Collapsed) => "nothing would be left",
        (_, Fault::Arranged(_)) => "edges of the shapes lie too close to tell apart",
        (_, fault) => refusal(fault),
    })
}

/// A closed path of the active sheet, where it lies on it.
struct Shape<'a> {
    item: &'a Item,
    body: &'a model::Path,
    path: Path,
}

fn closed<'a>(cx: &Cx<'a>, id: &ItemId) -> Result<Shape<'a>, &'static str> {
    let sheet = cx.book.sheet(cx.sheet).filter(|s| !s.head.locked && !s.head.hidden);
    let sheet = sheet.ok_or("choose a visible, unlocked sheet")?;
    let item = sheet.item(id).filter(|i| !i.meta.deleted).ok_or("an item is not on the sheet")?;
    let Body::Path(body) = &item.body else { return Err(CLOSED) };
    let path = placed_path(item, &body.path)?;
    if path.closed() { Ok(Shape { item, body, path }) } else { Err(CLOSED) }
}

/// The curves a path's spans are, a full circle one.
fn spans(path: &Path) -> Vec<Curve> {
    path.circle().map_or_else(|| path.curves().to_vec(), |c| vec![c.into()])
}

/// The closed paths combined, and what is made of them.
fn made<'a>(cx: &Cx<'a>, ids: &[ItemId], how: How) -> Result<(Vec<Shape<'a>>, Vec<Path>), &'static str> {
    let mut of = Vec::with_capacity(ids.len());
    for (i, id) in ids.iter().enumerate() {
        if ids[..i].contains(id) {
            return Err(ITSELF);
        }
        of.push(closed(cx, id)?);
    }
    if of.len() < 2 {
        return Err("name two closed paths or more");
    }
    let paths: Vec<Path> = of.iter().map(|s| s.path.clone()).collect();
    Ok((of, shape(&paths, how)?))
}

fn combine(cx: &mut Cx, ids: &[ItemId], how: How) -> Result<Vec<Edit>, &'static str> {
    let (of, loops) = made(cx, ids, how)?;
    let new: Vec<Vec<Curve>> = loops.iter().map(spans).collect();
    let first = &of[0];
    // A span that is just as it was keeps its name.
    let was = spans(&first.path);
    let kept: Vec<Option<usize>> = new[0].iter().map(|c| was.iter().position(|w| w == c)).collect();
    let names = first.body.names.rebuilt(first.body.count(), &kept).ok_or("the path does not resolve")?;
    let own = ids.iter().take(1).cloned();
    let into: Vec<ItemId> = own.chain((1..loops.len()).map(|_| cx.ids.item(cx.book.sheet(cx.sheet)))).collect();
    let went = |n: usize, shape: &Shape| {
        let mut all = Vec::new();
        for (span, old) in spans(&shape.path).iter().enumerate() {
            for (k, curves) in new.iter().enumerate() {
                for (i, curve) in curves.iter().enumerate() {
                    // One that keeps its name keeps what lies on it.
                    let stays = n == 0 && k == 0 && kept[i] == Some(span);
                    if let Some((from, till)) = stretch(old, curve, TOL).filter(|_| !stays) {
                        let to = CurveRef { item: into[k].clone(), span: if k == 0 { names.name(i) } else { i } };
                        all.push(Went { span, to, from, till });
                    }
                }
            }
        }
        all
    };
    let on = cx.sheet;
    let moves: Vec<Vec<Went>> = of.iter().enumerate().map(|(n, shape)| went(n, shape)).collect();
    let mut moves = moves.into_iter();
    let mut edits = Vec::new();
    let mut loops = loops.into_iter();
    if let (Some(path), Some(moved)) = (loops.next(), moves.next()) {
        edits.push(Edit::RebuildPath { sheet: on.clone(), id: ids[0].clone(), path, kept, moved });
    }
    for (path, id) in loops.zip(&into[1..]) {
        let Ink { pen, layer } = cx.book.ink(first.item);
        let body = Body::Path(model::Path::new(path, first.body.scale));
        edits.push(Edit::Add { sheet: on.clone(), id: id.clone(), pen, layer, body });
        edits.extend(group::kept(on, first.item, id));
    }
    for ((shape, id), moved) in of.into_iter().zip(ids).skip(1).zip(moves) {
        let kept = (0..shape.body.count()).map(Some).collect();
        edits.push(Edit::RebuildPath { sheet: on.clone(), id: id.clone(), path: shape.path, kept, moved });
        edits.push(Edit::Delete { sheet: on.clone(), id: id.clone() });
    }
    Ok(edits)
}

/// `{"items": [id, id, ...], "how": "union"}`.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let how = f.req::<String>("how")?;
        let how = WAYS.iter().find(|(name, _)| *name == how);
        let how = how.ok_or_else(|| Error::new("expected union, cut or common").in_field("how"))?.1;
        Ok::<_, Error>((f.req::<Vec<String>>("items")?, how))
    };
    let (ids, how) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    Ok(combine(cx, &ids.into_iter().map(ItemId).collect::<Vec<_>>(), how)?)
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Combine { first: None, way: 0, hover: None })
}

/// Pick a closed path, then each other one, a step each. What would be made shows under the pointer.
struct Combine {
    first: Option<(SheetId, ItemId)>,
    way: usize,
    hover: Option<Point2>,
}

impl Combine {
    fn choose(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        if self.first.as_ref().is_some_and(|(sheet, id)| sheet != cx.sheet || closed(cx, id).is_err()) {
            self.first = None;
        }
        let curves = crate::call::curves(cx);
        let picked = nearest(&curves, at, APERTURE_PX * cx.units_per_px).map(|key| key.item.clone());
        let how = WAYS[self.way].1;
        let result = picked.and_then(|id| match &self.first {
            None => closed(cx, &id).map(|shape| (id, vec![shape.path])),
            Some((_, first)) => made(cx, &[first.clone(), id.clone()], how).map(|(_, loops)| (id, loops)),
        });
        let (id, loops) = match result {
            Ok(found) => found,
            Err(why) if place => return Outcome::refusal(why),
            Err(_) => return Outcome::clear(),
        };
        if place {
            let Some((_, first)) = &self.first else {
                self.first = Some((cx.sheet.clone(), id));
                return Outcome::clear();
            };
            return match combine(cx, &[first.clone(), id], how) {
                Ok(edits) => Outcome { draft: Some(Draft::default()), ..Outcome::commit(edits) },
                Err(why) => Outcome::refusal(why),
            };
        }
        let part = |path| paint::path(&model::Path::new(path, cx.nib()), cx.style.pen, model::Place::IDENTITY);
        let hidden = self.first.iter().map(|(_, first)| first.clone()).chain([id]).collect();
        Outcome::draft(Draft { parts: loops.into_iter().map(part).collect(), hidden })
    }
}

impl Tool for Combine {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => self.choose(p.at, true, cx),
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                self.choose(p.at, false, cx)
            }
            Event::Cancel => self.abort(),
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        let Act::Cycle = act else { return Outcome::default() };
        self.way = (self.way + 1) % WAYS.len();
        self.hover.map_or_else(Outcome::default, |at| self.choose(at, false, cx))
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.first = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.first.is_some()
    }

    fn status(&self) -> Status {
        Status {
            selected: usize::from(self.first.is_some()),
            choice: Some([self.way, WAYS.len()]),
            ..Status::default()
        }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match self.first {
            None => "Pick the closed shape to keep · Tab for the way",
            Some(_) => "Pick each other shape · Enter ends",
        };
        Talk::new(wants).way(&["how"], "Way", self.way, &["Together", "Without the others", "What they share"])
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
