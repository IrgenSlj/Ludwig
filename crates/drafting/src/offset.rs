//! Offset by pick and by call: new paths at a distance from one path, on one side of it (`docs/PLANE.md` M9), or a
//! region with its islands made narrower or wider (PLAN F2).

use crate::Command;
use crate::cut::{nearest, placed_path};
use crate::fields;
use crate::length::Length;
use crate::refs::TOL;
#[cfg(not(feature = "analysis"))]
use crate::region::{Lack, asked};
use crate::region::{region, region_at};
use crate::shapes::shape;
use crate::tool::{APERTURE_PX, add, add_in};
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
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};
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
    ],
);

/// The length it starts with, in mm on the drawing's paper: 250 mm at 1:50.
const START: f64 = 5.0;

/// The ways to fill a corner's outer side, in the order Tab goes through them. A miter longer than four distances,
/// at a corner sharper than 29 degrees, becomes a bevel.
const JOINS: [(&str, Join); 3] =
    [("miter", Join::Miter { limit: 4.0 }), ("round", Join::Round), ("bevel", Join::Bevel)];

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
        let Body::Path(body) = &item.body else { return Err("pick an exact path") };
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
        Fault::Collapsed => "nothing is left at this distance on that side",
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

/// `{"item": id, "side": "left", "distance": number, "join": "miter"}`: the item's offset as new items in its pen,
/// one for each part. The side is seen along the item's path, from its start. Or `{"at": ref, "side": "inside", ...}`: the
/// region at the point with its islands, in the pen in hand.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let item = f.opt::<String>("item")?.map(ItemId);
        let side = match (item.is_some(), f.req::<String>("side")?.as_str()) {
            (true, "left") | (false, "outside") => 1.0,
            (true, "right") | (false, "inside") => -1.0,
            (true, _) => return Err(Error::new("expected left or right, the sides of an item").in_field("side")),
            _ => return Err(Error::new("expected inside or outside, of the region at a point").in_field("side")),
        };
        let join = f.or("join", JOINS[0].0.to_string())?;
        let join = JOINS.iter().find(|(name, _)| *name == join);
        let join = join.ok_or_else(|| Error::new("expected miter, round or bevel").in_field("join"))?.1;
        Ok::<_, Error>((item, side, f.req("distance")?, join))
    };
    let (id, side, distance, join) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let Some(id) = id else {
        let loops = region_at(args, cx)?.loops;
        let (pen, scale) = (cx.style.pen, cx.nib());
        let made = around(&loops, side * within(distance)?, join)?;
        return Ok(made.into_iter().map(|path| add(cx, pen, scale, path)).collect());
    };
    let source = Source::new(cx, &id)?;
    let made = source.offsets(side, distance, join)?;
    let Source { ink, scale, .. } = source;
    Ok(made.into_iter().map(|path| add_in(cx, ink.clone(), scale, path)).collect())
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(OffsetTool { source: None, hover: None, distance: Length::Paper(START), join: 0 })
}

/// What was picked: a path, or a point inside a region for its loops.
enum Of {
    Item(ItemId),
    Region(Vec<Path>),
}

/// Pick a path, or inside a region away from any, then the side: the offset follows the pointer from one side to the other until the second pick.
struct OffsetTool {
    source: Option<(SheetId, Of)>,
    hover: Option<Point2>,
    distance: Length,
    join: usize,
}

impl OffsetTool {
    fn choose(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        if self.source.as_ref().is_some_and(|(sheet, _)| sheet != cx.sheet) {
            self.source = None;
        }
        let Some((_, of)) = &self.source else { return self.pick(at, place, cx) };
        let join = JOINS[self.join].1;
        let ink = Ink { pen: cx.style.pen, layer: cx.layer.clone() };
        let made = match of {
            Of::Region(loops) => {
                // Inside its outline and outside its islands.
                let side = if loops.iter().filter(|l| l.holds(at)).count() == 1 { -1.0 } else { 1.0 };
                let made = self.distance.at(cx.nib()).ok_or(DISTANCE).and_then(|d| around(loops, side * d, join));
                made.map(|made| (made, ink, cx.nib()))
            }
            Of::Item(id) => Source::new(cx, id).and_then(|source| {
                let side = offset::side(&source.path, at);
                // On the path itself there is no side yet.
                let made = if side == 0.0 {
                    Vec::new()
                } else {
                    source.offsets(side, self.distance.at(cx.nib()).ok_or(DISTANCE)?, join)?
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
    fn pick(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        let curves = crate::call::curves(cx);
        let key = match nearest(&curves, at, APERTURE_PX * cx.units_per_px) {
            Ok(key) => key,
            Err(message) if place => {
                let Ok(found) = region(cx, at) else { return Outcome::refusal(message) };
                self.source = Some((cx.sheet.clone(), Of::Region(found.loops)));
                return Outcome::clear();
            }
            Err(_) => return Outcome::clear(),
        };
        if place {
            if let Err(message) = Source::new(cx, &key.item) {
                return Outcome::refusal(message);
            }
            self.source = Some((cx.sheet.clone(), Of::Item(key.item.clone())));
        }
        let mut draft = Draft::default();
        if let Some((t, at)) = curves.curve(key).and_then(|c| c.nearest(at)) {
            draft.parts.push(crate::mark::mark(&Snap { at, on: On::Nearest { curve: (), t } }, cx.units_per_px));
        }
        Outcome::draft(draft)
    }
}

impl Tool for OffsetTool {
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
        match act {
            Act::Text { text, .. } => {
                self.distance = Length::Typed(json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n > 0.0));
            }
            Act::Cycle => self.join = (self.join + 1) % JOINS.len(),
            _ => return Outcome::default(),
        }
        self.hover.map_or_else(Outcome::default, |at| self.choose(at, false, cx))
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        (self.source, self.hover) = (None, None);
        Outcome::clear()
    }

    fn busy(&self) -> bool {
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
            Some(_) => "Pick the side to offset to",
            None => "Pick the path to offset, or inside a region",
        };
        Talk::new(wants).number(&["distance"], "Distance", Number::length(self.distance.at(at.nib))).way(
            &["join"],
            "Corners",
            self.join,
            &["Sharp corners", "Round corners", "Bevelled corners"],
        )
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
