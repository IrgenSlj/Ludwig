//! Offset by pick and by call: new paths at a distance from one path, on one side of it (`docs/PLANE.md` M9), or a
//! region with its islands made narrower or wider (PLAN F2).

use crate::Command;
use crate::cut::placed_path;
use crate::fields;
use crate::length::{Length, up_to};
use crate::refs::{Ref, TOL};
#[cfg(not(feature = "analysis"))]
use crate::region::{Lack, asked};
use crate::region::{region, region_at};
use crate::shapes::shape;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown, unused};
use crate::tool::{add, add_in};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::layer::Ink;
use ludwig_book::model::{self, Body, ItemId, SheetId};
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Refusal;
use ludwig_plane::offset::{self, Fault, Join};
use ludwig_plane::path::Path;
use ludwig_plane::shapes::How;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Outcome, Status, Tool};
use std::borrow::Cow;

pub(crate) const COMMAND: Command = Command::new(
    "A copy of a path at an even distance beside it.",
    Entry::tool(&ludwig::OFFSET, tool, Call::new(call, r#"{"item":"wall","side":"left","distance":100}"#)),
    &[
        fields::ITEM,
        fields::AT,
        fields::SIDE,
        ("distance", r#"{"type":"number","exclusiveMinimum":0,"description":"In the sheet's units."}"#),
        (
            "join",
            r#"{"enum":["miter","round","bevel"],"description":"How the outer side of a corner is filled; miter, sharp, when left out."}"#,
        ),
        (
            "through_point",
            r##"{"$ref":"#/$defs/ref","description":"A point it comes through, in place of side and distance."}"##,
        ),
    ],
);

/// The length it starts with, in mm on the drawing's paper: 250 mm at 1:50.
const START: f64 = 5.0;

/// The ways to fill a corner's outer side, in the order Tab goes through them. A miter longer than four distances,
/// at a corner sharper than 29 degrees, becomes a bevel.
const JOINS: [(&str, Join); 3] =
    [("miter", Join::Miter { limit: 4.0 }), ("round", Join::Round), ("bevel", Join::Bevel)];

const COLLAPSED: &str = "nothing is left at this distance on that side";
const DISTANCE: &str = "enter a distance above zero";

/// The path to offset, with the pen its offsets take.
struct Source<'a> {
    path: Cow<'a, Path>,
    ink: Ink,
    scale: f64,
}

impl<'a> Source<'a> {
    fn new(cx: &Cx<'a>, id: &ItemId) -> Result<Self, &'static str> {
        let sheet = cx
            .book
            .sheet(cx.sheet)
            .filter(|s| !s.head.locked && !s.head.hidden)
            .ok_or("choose a visible, unlocked sheet")?;
        let item = sheet.item(id).filter(|i| !i.meta.deleted).ok_or("the item is not on the sheet")?;
        let Body::Path(body) = &item.body else { return Err("pick an exact line") };
        let path = if item.place.is_identity() {
            Cow::Borrowed(&body.path)
        } else {
            Cow::Owned(placed_path(item, &body.path)?)
        };
        Ok(Self { path, ink: cx.book.ink(item), scale: body.scale })
    }

    /// The offsets `side` times the distance to the path's left.
    fn offsets(&self, side: f64, distance: f64, join: Join) -> Result<Vec<Path>, &'static str> {
        let d = side * within(distance)?;
        #[cfg(feature = "analysis")]
        let made = offset::path(&self.path, d, join, TOL);
        #[cfg(not(feature = "analysis"))]
        let made = asked(&offset::ask(&self.path, d, join, TOL))
            .and_then(|bytes| offset::answer(&bytes, TOL).ok_or(Lack::Foreign))
            .map_err(|lack| lack.hand())?;
        made.map_err(refusal)
    }
}

fn within(distance: f64) -> Result<f64, &'static str> {
    if distance.is_finite() && distance > 0.0 { Ok(distance) } else { Err(DISTANCE) }
}

pub(crate) fn refusal(fault: Fault) -> &'static str {
    match fault {
        Fault::Collapsed => COLLAPSED,
        Fault::MeetsItself { .. } => "the closed path crosses or touches itself",
        Fault::Arranged(_) => "parts of the offset lie too close to tell apart; change the distance a little",
        Fault::Refused(Refusal::OutOfSpace) => "the offset leaves model space",
        Fault::Refused(Refusal::Degenerate | Refusal::OffCircle) => "the offset does not resolve",
    }
}

/// The loops of a region moved `out` of it; into it below 0.
fn around(loops: &[Path], out: f64, join: Join) -> Result<Vec<Path>, &'static str> {
    shape(loops, How::Offset { out, join })
}

/// Where a call puts it.
enum By {
    Side(f64, f64),
    Through(Ref),
}

/// 1 for a point outside a region's outline or in one of its islands, −1 for one in the region.
fn outside(loops: &[Path], at: Point2) -> f64 {
    if loops.iter().filter(|l| l.holds(at)).count() == 1 { -1.0 } else { 1.0 }
}

/// How far a region is offset to come through a point, by the loop of it that is nearest.
fn region_through(loops: &[Path], at: Point2, join: Join) -> f64 {
    loops.iter().map(|l| offset::through(l, at, join)).fold(f64::INFINITY, f64::min)
}

/// `{"item": id, "side": "left", "distance": number, "join": "miter"}`: the item's offset as new items in its pen,
/// one for each part. The side is seen along the item's path, from its start. Or `{"at": ref, "side": "inside", ...}`: the
/// region at the point with its islands, in the pen in hand. With `"through_point": ref` in place of the side and the distance it comes through that point.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let item = f.opt::<String>("item")?.map(ItemId);
        let join = f.or("join", JOINS[0].0.to_string())?;
        let join = JOINS.iter().find(|(name, _)| *name == join);
        let join = join.ok_or_else(|| Error::new("expected miter, round or bevel").in_field("join"))?.1;
        if let Some(through) = f.opt::<Ref>("through_point")? {
            if f.opt::<Value>("side")?.is_some() || f.opt::<Value>("distance")?.is_some() {
                return Err(Error::new("give it in place of side and distance").in_field("through_point"));
            }
            return Ok((item, By::Through(through), join));
        }
        let side = match (item.is_some(), f.req::<String>("side")?.as_str()) {
            (true, "left") | (false, "outside") => 1.0,
            (true, "right") | (false, "inside") => -1.0,
            (true, _) => return Err(Error::new("expected left or right, the sides of an item").in_field("side")),
            _ => return Err(Error::new("expected inside or outside, of the region at a point").in_field("side")),
        };
        Ok::<_, Error>((item, By::Side(side, f.req("distance")?), join))
    };
    let (id, by, join) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let to = match &by {
        By::Side(..) => None,
        By::Through(r) => Some(
            crate::call::curves(cx)
                .resolve(r, TOL)
                .ok_or("reference through_point does not resolve on the sheet's curves")?,
        ),
    };
    let Some(id) = id else {
        let loops = region_at(args, cx)?.loops;
        let (pen, scale) = (cx.style.pen, cx.nib());
        let (side, distance) = match by {
            By::Side(side, distance) => (side, distance),
            By::Through(_) => to.map_or((0.0, 0.0), |p| (outside(&loops, p), region_through(&loops, p, join))),
        };
        let made = around(&loops, side * within(distance)?, join)
            .map_err(|why| up_to(why, COLLAPSED, distance, |d| around(&loops, side * d, join).is_ok()))?;
        return Ok(made.into_iter().map(|path| add(cx, pen, scale, path)).collect());
    };
    let source = Source::new(cx, &id)?;
    let (side, distance) = match by {
        By::Side(side, distance) => (side, distance),
        By::Through(_) => {
            to.map_or((0.0, 0.0), |p| (offset::side(&source.path, p), offset::through(&source.path, p, join)))
        }
    };
    let made = source
        .offsets(side, distance, join)
        .map_err(|why| up_to(why, COLLAPSED, distance, |d| source.offsets(side, d, join).is_ok()))?;
    let Source { ink, scale, .. } = source;
    Ok(made.into_iter().map(|path| add_in(cx, ink.clone(), scale, path)).collect())
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(OffsetTool { source: None, distance: Length::Paper(START), through: false, join: 0 })
}

/// What was picked: a path, or a point inside a region for its loops.
enum Of {
    Item(ItemId),
    Region(Vec<Path>),
}

const ONE: &str = "one path is offset at a time: pick it";

/// Pick a path, or inside a region away from any, then the side: the offset follows the pointer from one side to the other until the second pick.
struct OffsetTool {
    source: Option<(SheetId, Of)>,
    distance: Length,
    /// The second pick is a point it comes through, however far that is.
    through: bool,
    join: usize,
}

impl OffsetTool {
    /// How far: as far as `through` says, or what is typed.
    fn far(&self, cx: &Cx, through: impl Fn() -> f64) -> Result<f64, &'static str> {
        if self.through { within(through()) } else { self.distance.at(cx.nib()).ok_or(DISTANCE) }
    }

    /// The second pick: the side.
    fn side(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        let Some((_, of)) = &self.source else { return Outcome::default() };
        let join = JOINS[self.join].1;
        let ink = Ink { pen: cx.style.pen, layer: cx.layer.clone() };
        let made = match of {
            Of::Region(loops) => {
                let far = || region_through(loops, at, join);
                let made = self.far(cx, far).and_then(|d| around(loops, outside(loops, at) * d, join));
                made.map(|made| (made, ink, cx.nib()))
            }
            Of::Item(id) => Source::new(cx, id).and_then(|source| {
                let side = offset::side(&source.path, at);
                // On the path itself there is no side yet.
                let made = if side == 0.0 {
                    Vec::new()
                } else {
                    source.offsets(side, self.far(cx, || offset::through(&source.path, at, join))?, join)?
                };
                Ok((made, source.ink, source.scale))
            }),
        };
        match made {
            Ok((made, ..)) if place && made.is_empty() => Outcome::refusal("pick to one side of the path"),
            Ok((made, ink, scale)) if place => {
                self.source = None;
                Outcome::commit(made.into_iter().map(|path| add_in(cx, ink.clone(), scale, path)).collect())
            }
            Ok((made, ink, scale)) => {
                let part = |path| paint::path(&model::Path::new(path, scale), ink.pen, model::Place::IDENTITY);
                Outcome::draft(Draft { parts: made.into_iter().map(part).collect(), ..Draft::default() })
            }
            Err(message) if place => Outcome::refusal(message),
            Err(_) => Outcome::clear(),
        }
    }

    /// The first pick: the path nearest the pointer, marked while it is only pointed at.
    fn pick(&mut self, found: Found, place: bool, cx: &mut Cx) -> Outcome {
        let key = match found.curve {
            Ok(key) => key,
            Err(message) if place => {
                let Ok(within) = region(cx, found.at) else { return Outcome::refusal(message) };
                self.source = Some((cx.sheet.clone(), Of::Region(within.loops)));
                return Outcome::clear();
            }
            Err(_) => return Outcome::clear(),
        };
        if place {
            if let Err(message) = Source::new(cx, &key.item) {
                return Outcome::refusal(message);
            }
            self.source = Some((cx.sheet.clone(), Of::Item(key.item)));
        }
        shown(found.mark, None)
    }
}

impl Steps for OffsetTool {
    fn takes(&mut self, cx: &Cx) -> Takes {
        self.source.take_if(|(sheet, _)| sheet != cx.sheet);
        match self.source {
            Some(_) if self.through => Takes::Place(None),
            Some(_) => Takes::Side,
            None => Takes::Curve,
        }
    }

    fn step(&mut self, found: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.source.is_some() { self.side(found.at, take, cx) } else { self.pick(found, take, cx) }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let [id] = &items[..] else { return unused(&items, ONE) };
        match Source::new(cx, id) {
            Ok(_) => self.source = Some((cx.sheet.clone(), Of::Item(id.clone()))),
            Err(why) => return Outcome::refusal(why),
        }
        Outcome::clear()
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                self.through = false;
                self.distance = Length::Typed(json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n > 0.0));
            }
            Act::Close => self.through = !self.through,
            Act::Cycle => self.join = (self.join + 1) % JOINS.len(),
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn forget(&mut self) {
        self.source = None;
    }

    fn begun(&self) -> bool {
        self.source.is_some()
    }

    fn status(&self) -> Status {
        Status {
            selected: usize::from(self.source.is_some()),
            choice: Some([self.join, JOINS.len()]),
            ..Status::default()
        }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.source {
            Some(_) if self.through => "Pick a point it comes through",
            Some(_) => "Pick the side to offset to",
            None => "Pick the path to offset, or inside a region",
        };
        let distance = match self.through {
            true => Number::length(None).or_pointer(),
            false => Number::length(self.distance.at(at.nib)),
        };
        let corners = &["Sharp corners", "Round corners", "Bevelled corners"];
        Talk::new(wants)
            .number(&["distance"], "Distance", distance)
            .way(&["join"], "Corners", self.join, corners)
            .does(&["through_point"], "Through a point")
    }
}
