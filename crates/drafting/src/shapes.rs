//! Combine, by pick and by call (F2): closed paths made one, the first without the others, or what all of them cover. The first
//! keeps its id and its look, the others are used up, and what was measured on any of them follows the stretch it lies on.

use crate::Command;
use crate::cut::placed_path;
use crate::extrude::NONE_CLOSED;
use crate::fields;
use crate::offset::refusal;
use crate::refs::{CurveRef, TOL};
#[cfg(not(feature = "analysis"))]
use crate::region::{Lack, asked};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, unused};
use ludwig_book::edit::{Edit, Went};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer::Ink;
use ludwig_book::made;
use ludwig_book::model::{self, Body, Item, ItemId, SheetId};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_plane::offset::Fault;
use ludwig_plane::parts::stretch;
use ludwig_plane::path::Path;
use ludwig_plane::shapes::{self, How};
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "The sum, difference or overlap of closed paths.",
    Entry::tool(&ludwig::COMBINE, tool, Call::new(call, r#"{"items":["room","bay"],"how":"union"}"#)),
    &[
        fields::ITEMS,
        (
            "how",
            r#"{"enum":["union","cut","common"],"description":"Of closed paths: all of them as one, the first without the others, or only what all of them cover."}"#,
        ),
    ],
);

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
        edits.extend(cx.active().into_iter().flat_map(|sheet| made::piece(sheet, first.item, id)));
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
    hand(Combine { of: Vec::new(), way: 0 })
}

/// Pick a closed path, then each other one, a step each. What would be made shows under the pointer. Enter makes one of those
/// that were selected before.
struct Combine {
    /// The sheet they are on, and the first of them, which keeps its look; more only where they were selected before.
    of: Vec<(SheetId, ItemId)>,
    way: usize,
}

impl Combine {
    fn ids(&self) -> Vec<ItemId> {
        self.of.iter().map(|(_, id)| id.clone()).collect()
    }

    /// What these would be as one, in their place.
    fn show(&self, ids: Vec<ItemId>, cx: &Cx) -> Outcome {
        made(cx, &ids, WAYS[self.way].1).map_or_else(
            |_| Outcome::clear(),
            |(_, loops)| {
                let parts = loops.into_iter().map(|path| drawn(cx, path)).collect();
                Outcome::draft(Draft { parts, hidden: ids })
            },
        )
    }
}

impl Steps for Combine {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Curve
    }

    fn step(&mut self, Found { curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.of.iter().any(|(sheet, id)| sheet != cx.sheet || closed(cx, id).is_err()) {
            self.of.clear();
        }
        let mut ids = self.ids();
        let added = curve.map(|key| key.item).and_then(|id| closed(cx, &id).map(|shape| (id, shape.path)));
        match added {
            Err(why) if take => Outcome::refusal(why),
            Err(_) if ids.len() > 1 => self.show(ids, cx),
            Err(_) => Outcome::clear(),
            Ok((id, _)) if !take && ids.len() > 1 && ids.contains(&id) => self.show(ids, cx),
            Ok((id, _)) if take && ids.is_empty() => {
                self.of.push((cx.sheet.clone(), id));
                Outcome::clear()
            }
            Ok((id, path)) if ids.is_empty() => {
                Outcome::draft(Draft { parts: vec![drawn(cx, path)], hidden: vec![id] })
            }
            Ok((id, _)) => {
                ids.push(id);
                if !take {
                    return self.show(ids, cx);
                }
                let made = combine(cx, &ids, WAYS[self.way].1);
                if made.is_ok() {
                    self.of.truncate(1);
                }
                made.map_or_else(Outcome::refusal, Outcome::commit)
            }
        }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.of = items.iter().filter(|id| closed(cx, id).is_ok()).map(|id| (cx.sheet.clone(), id.clone())).collect();
        if self.of.is_empty() { unused(&items, NONE_CLOSED) } else { self.show(self.ids(), cx) }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Cycle = act else { return Heard::Not };
        self.way = (self.way + 1) % WAYS.len();
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        let ids = self.ids();
        (ids.len() > 1).then(|| combine(cx, &ids, WAYS[self.way].1).map_or_else(Outcome::refusal, Outcome::commit))
    }

    fn forget(&mut self) {
        self.of.clear();
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn status(&self) -> Status {
        Status { selected: self.of.len(), choice: Some([self.way, WAYS.len()]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match self.of.len() {
            0 => "Pick the closed shape to keep · Tab for the way",
            1 => "Pick each other shape · Enter ends",
            _ => "Enter makes one of what was selected · Tab for the way",
        };
        Talk::new(wants).way(&["how"], "Way", self.way, &["Together", "Without the others", "What they share"])
    }
}
