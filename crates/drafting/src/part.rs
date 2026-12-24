//! Break and Equal parts, by pick and by call (PLAN F2): a path is cut at a point or loses what lies between two, or gets a
//! corner at every even part of its length. What was kept on the path is found on the piece where it lies.

use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, ItemId};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_plane::parts::{self, Spot};
use ludwig_plane::path::Path;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

use crate::cut::{Change, Piece, nearest, placed_path, refusal};
use crate::mark;
use crate::refs::{Ref, TOL};
use crate::tool::{APERTURE_PX, picked, target};

/// The command as it is offered.
pub(crate) const BREAK_ENTRY: Entry = Entry::tool(
    &ludwig::BREAK,
    break_tool,
    Call::new(break_call, r#"{"item":"wall","at":{"on":"middle","curve":{"item":"wall"}}}"#),
);

/// What a program writes to call `break`.
pub(crate) const BREAK_TAKES: Takes = Takes { id: "break", fields: &[fields::ITEM, fields::AT, fields::TO] };

/// The command as it is offered.
pub(crate) const EQUAL_PARTS_ENTRY: Entry =
    Entry::tool(&ludwig::EQUAL_PARTS, parts_tool, Call::new(parts_call, r#"{"item":"wall","count":4}"#));

/// What a program writes to call `equal_parts`.
pub(crate) const EQUAL_PARTS_TAKES: Takes = Takes { id: "equal_parts", fields: &[fields::ITEM, fields::COUNT] };

const NOT_THERE: &str = "the item is not on the sheet";
const NO_PATH: &str = "pick an exact path";
const OFF: &str = "pick a point on the path";
const AT_END: &str = "pick a point between the ends of the path";
const CLOSED: &str = "a closed outline is broken at two places: Tab takes a piece out";
const ALL: &str = "that takes all of the path";
const COUNT: &str = "enter a whole number of parts from 2 to 1000";
const MOST: u32 = 1000;

/// A path of the sheet where it lies, and what its pieces take from it.
struct Source {
    path: Path,
    change: Change,
}

impl Source {
    fn new(cx: &Cx, id: &ItemId) -> Result<Self, &'static str> {
        let sheet =
            cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
        let item = sheet.item(id).filter(|i| !i.meta.deleted).ok_or(NOT_THERE)?;
        let Body::Path(body) = &item.body else { return Err(NO_PATH) };
        let path = placed_path(item, &body.path)?;
        Ok(Self {
            path,
            change: Change { id: id.clone(), ink: cx.book.ink(item), scale: body.scale, paths: Vec::new() },
        })
    }

    /// The place on the path at `p`, which lies on it.
    fn spot(&self, p: Point2) -> Result<Spot, &'static str> {
        parts::nearest(&self.path, p).filter(|(_, at)| at.distance(p) <= TOL.mm()).map(|(spot, _)| spot).ok_or(OFF)
    }

    /// The path in two at `from`, or without what lies between `from` and `to`: of a closed one the shorter way round.
    fn broken(mut self, from: Point2, to: Option<Point2>) -> Result<Change, &'static str> {
        let closed = self.path.closed();
        let spots = [self.spot(from)?, self.spot(to.unwrap_or(from))?];
        if closed && from.distance(to.unwrap_or(from)) <= TOL.mm() {
            return Err(CLOSED);
        }
        let cut = parts::cut(&self.path, &spots, TOL).map_err(refusal)?;
        let (a, b) = (cut.at[0].min(cut.at[1]), cut.at[0].max(cut.at[1]));
        let long = |pieces: &[parts::Piece]| pieces.iter().map(|p| p.curve.length()).sum::<f64>();
        let ends = [&cut.pieces[..a], &cut.pieces[b..]];
        self.change.paths = if closed {
            let round = [ends[1], ends[0]].concat();
            vec![Piece::of(if long(&cut.pieces[a..b]) > long(&round) { &cut.pieces[a..b] } else { &round })?]
        } else {
            ends.map(Piece::of).into_iter().collect::<Result<Vec<_>, _>>()?
        }
        .into_iter()
        .flatten()
        .collect();
        match self.change.paths.len() {
            0 => Err(ALL),
            1 if a == b => Err(AT_END),
            _ => Ok(self.change),
        }
    }

    /// The path with a corner at each of `count` even parts, and those points.
    fn parted(mut self, count: u32) -> Result<(Change, Vec<Point2>), &'static str> {
        if !(2..=MOST).contains(&count) {
            return Err(COUNT);
        }
        let spots = parts::even(&self.path, count);
        let circle = self.path.circle().map(Curve::Circle);
        let point = |s: &Spot| circle.as_ref().unwrap_or_else(|| &self.path.curves()[s.span]).at(s.t);
        let points = spots.iter().map(point).collect();
        let cut = parts::cut(&self.path, &spots, TOL).map_err(refusal)?;
        self.change.paths = Piece::of(&cut.pieces)?.into_iter().collect();
        Ok((self.change, points))
    }
}

/// `{"item": id, "at": ref}` breaks the path there; with `"to": ref` what lies between the two goes, of a closed path the
/// shorter way round.
pub(crate) fn break_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let id = ItemId(fields.req("item").map_err(|e| e.to_string())?);
    let at: Ref = fields.req("at").map_err(|e| e.to_string())?;
    let to: Option<Ref> = fields.opt("to").map_err(|e| e.to_string())?;
    let curves = crate::call::curves(cx);
    let point = |r: &Ref| curves.resolve(r, TOL).ok_or("a reference does not resolve on the sheet's curves");
    let (at, to) = (point(&at)?, to.as_ref().map(point).transpose()?);
    Ok(Source::new(cx, &id)?.broken(at, to)?.edits(cx))
}

/// `{"item": id, "count": n}` gives the path a corner at every even part of its length.
pub(crate) fn parts_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let id = ItemId(fields.req("item").map_err(|e| e.to_string())?);
    let count: u32 = fields.req("count").map_err(|e| e.to_string())?;
    Ok(Source::new(cx, &id)?.parted(count)?.0.edits(cx))
}

/// The path under the pointer.
fn under(cx: &Cx, at: Point2) -> Result<ItemId, &'static str> {
    nearest(&crate::call::curves(cx), at, APERTURE_PX * cx.units_per_px).map(|key| key.item.clone())
}

pub(crate) fn break_tool() -> Box<dyn Tool> {
    Box::new(Break { item: None, from: None, gap: false })
}

/// Pick the path, then where it breaks. Tab takes a piece out instead, between two picks.
struct Break {
    item: Option<ItemId>,
    from: Option<Point2>,
    gap: bool,
}

impl Break {
    fn again(&mut self, out: Outcome) -> Outcome {
        (self.item, self.from) = (None, None);
        out
    }
}

impl Tool for Break {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (p, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            Event::Cancel => return self.again(Outcome::clear()),
            _ => return Outcome::default(),
        };
        let Some(id) = self.item.clone() else {
            return match under(cx, p) {
                Ok(id) if pick => {
                    self.item = Some(id);
                    Outcome::clear()
                }
                Err(why) if pick => Outcome::refusal(why),
                _ => Outcome::clear(),
            };
        };
        let (curves, hit) = target(p, cx, None, &[]);
        let (at, _) = picked(p, &curves, hit.as_ref());
        // Beside the path the point on it is meant, and a snap on it holds.
        let near =
            |s: &Source| parts::nearest(&s.path, at).filter(|(_, on)| on.distance(at) <= APERTURE_PX * cx.units_per_px);
        let source = match Source::new(cx, &id) {
            Ok(source) => source,
            Err(why) => return self.again(Outcome::refusal(why)),
        };
        let Some((_, on)) = near(&source) else {
            return if pick { Outcome::refusal(OFF) } else { Outcome::clear() };
        };
        let point = mark::mark(&Snap { at: on, on: On::<usize>::End { curve: 0, t: 0.0 } }, cx.units_per_px);
        if self.gap && self.from.is_none() {
            if pick {
                self.from = Some(on);
            }
            return Outcome::draft(Draft { parts: vec![point], ..Draft::default() });
        }
        let (from, to) = self.from.map_or((on, None), |from| (from, Some(on)));
        match source.broken(from, to) {
            Ok(change) if pick => {
                let edits = change.edits(cx);
                self.again(Outcome::commit(edits))
            }
            Ok(change) => {
                let mut out = change.preview();
                out.draft.iter_mut().for_each(|d| d.parts.push(point.clone()));
                out
            }
            Err(why) if pick => Outcome::refusal(why),
            Err(_) => Outcome::draft(Draft { parts: vec![point], ..Draft::default() }),
        }
    }

    fn act(&mut self, act: &Act, _cx: &mut Cx) -> Outcome {
        if *act != Act::Cycle {
            return Outcome::default();
        }
        (self.gap, self.from) = (!self.gap, None);
        Outcome::clear()
    }

    fn abort(&mut self) -> Outcome {
        self.again(Outcome::clear())
    }

    fn busy(&self) -> bool {
        self.item.is_some()
    }

    fn status(&self) -> Status {
        Status {
            selected: usize::from(self.item.is_some()) + usize::from(self.from.is_some()),
            choice: Some([usize::from(self.gap), 2]),
            ..Status::default()
        }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match (self.gap, self.item.is_some(), self.from.is_some()) {
            (false, false, _) => "Pick the path to break · Tab takes a piece out",
            (false, ..) => "Pick where it breaks",
            (true, false, _) => "Pick the path to take a piece out of · Tab for one point",
            (true, _, false) => "Pick where the piece starts",
            (true, ..) => "Pick where it ends",
        };
        Talk::new(wants).is(&["to"], "Take a piece out", self.gap)
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}

pub(crate) fn parts_tool() -> Box<dyn Tool> {
    Box::new(Parts { count: Some(2) })
}

/// Hover a path to see where its even parts meet; a pick puts a corner at each.
struct Parts {
    count: Option<u32>,
}

impl Tool for Parts {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (p, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            Event::Cancel => return Outcome::clear(),
            _ => return Outcome::default(),
        };
        let count = self.count.ok_or(COUNT);
        let made = under(cx, p).and_then(|id| Source::new(cx, &id)).and_then(|s| s.parted(count?));
        match made {
            Ok((change, _)) if pick => Outcome::commit(change.edits(cx)),
            Ok((_, points)) => {
                let end = |at: &Point2| Snap { at: *at, on: On::<usize>::End { curve: 0, t: 0.0 } };
                let parts = points.iter().map(|at| mark::mark(&end(at), cx.units_per_px)).collect();
                Outcome::draft(Draft { parts, ..Draft::default() })
            }
            Err(why) if pick => Outcome::refusal(why),
            Err(_) => Outcome::clear(),
        }
    }

    fn act(&mut self, act: &Act, _cx: &mut Cx) -> Outcome {
        let Act::Text { text, .. } = act else { return Outcome::default() };
        self.count = text.parse().ok();
        Outcome::clear()
    }

    fn talk(&self, _at: &Where) -> Talk {
        let count = Number::count(self.count.map(f64::from), 2);
        Talk::new("Type how many parts, then pick the path").number(&["count"], "Parts", count)
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
