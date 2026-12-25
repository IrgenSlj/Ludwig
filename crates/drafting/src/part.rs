//! Break and Equal parts, by pick and by call (PLAN F2): a path is cut at a point or loses what lies between two, or gets a
//! corner at every even part of its length. What was kept on the path is found on the piece where it lies.

use crate::Command;
use crate::cut::{Change, Piece, placed_path, refusal};
use crate::fields;
use crate::mark;
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, ItemId};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_plane::parts::{self, Spot};
use ludwig_plane::path::Path;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const BREAK_COMMAND: Command = Command::new(
    "Cuts a path in two, or takes a piece out of it.",
    Entry::tool(
        &ludwig::BREAK,
        break_tool,
        Call::new(break_call, r#"{"item":"wall","at":{"on":"middle","curve":{"item":"wall"}}}"#),
    ),
    &[fields::ITEM, fields::AT, fields::TO],
);

pub(crate) const EQUAL_PARTS_COMMAND: Command = Command::new(
    "Puts a corner at every even part of a path, to snap to.",
    Entry::tool(&ludwig::EQUAL_PARTS, parts_tool, Call::new(parts_call, r#"{"item":"wall","count":4}"#)),
    &[fields::ITEM, fields::COUNT],
);

const NOT_THERE: &str = "the item is not on the sheet";
const NO_PATH: &str = "pick an exact line";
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

pub(crate) fn break_tool() -> Box<dyn Tool> {
    hand(Break { item: None, from: None, gap: false })
}

/// Pick the path, then where it breaks. Tab takes a piece out instead, between two picks.
struct Break {
    item: Option<ItemId>,
    from: Option<Point2>,
    gap: bool,
}

impl Steps for Break {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.item.is_none() { Takes::Curve } else { Takes::Place(None) }
    }

    fn step(&mut self, Found { at, curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Some(id) = &self.item else {
            return match curve {
                Ok(key) if take => {
                    self.item = Some(key.item);
                    Outcome::clear()
                }
                Err(why) if take => Outcome::refusal(why),
                _ => Outcome::clear(),
            };
        };
        let source = match Source::new(cx, id) {
            Ok(source) => source,
            Err(why) => {
                self.forget();
                return Outcome::refusal(why);
            }
        };
        // Beside the path the point on it is meant, and a snap on it holds.
        let near = parts::nearest(&source.path, at).filter(|(_, on)| on.distance(at) <= cx.aperture());
        let Some((_, on)) = near else {
            return if take { Outcome::refusal(OFF) } else { Outcome::clear() };
        };
        let point = mark::mark(&Snap { at: on, on: On::<usize>::End { curve: 0, t: 0.0 } }, cx.units_per_px);
        if self.gap && self.from.is_none() {
            if take {
                self.from = Some(on);
            }
            return shown(Some(point), None);
        }
        let (from, to) = self.from.map_or((on, None), |from| (from, Some(on)));
        match source.broken(from, to) {
            Ok(change) if take => {
                let gap = self.from.is_some();
                self.forget();
                let words = if gap { "A piece is taken out" } else { "Two lines now, which meet at that point" };
                Outcome::commit(change.edits(cx)).saying(words)
            }
            Ok(change) => {
                let mut out = change.preview();
                out.draft.iter_mut().for_each(|d| d.parts.push(point.clone()));
                out
            }
            Err(why) if take => Outcome::refusal(why),
            Err(_) => shown(Some(point), None),
        }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let [id] = &items[..] else { return unused(&items, "one path is broken at a time: pick it") };
        if let Err(why) = Source::new(cx, id) {
            return Outcome::refusal(why);
        }
        self.item = Some(id.clone());
        Outcome::clear()
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Cycle = act else { return Heard::Not };
        (self.gap, self.from) = (!self.gap, None);
        Heard::Again
    }

    fn back(&mut self) {
        if self.from.take().is_none() {
            self.item = None;
        }
    }

    fn forget(&mut self) {
        (self.item, self.from) = (None, None);
    }

    fn begun(&self) -> bool {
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
}

pub(crate) fn parts_tool() -> Box<dyn Tool> {
    hand(Parts { count: Some(2), of: Vec::new() })
}

/// Hover a path to see where its even parts meet; a pick puts a corner at each, and Enter on each path selected before.
struct Parts {
    count: Option<u32>,
    of: Vec<ItemId>,
}

impl Parts {
    /// The paths in hand cut in even parts, and where these meet.
    fn all(&self, cx: &Cx) -> Result<Vec<(Change, Vec<Point2>)>, &'static str> {
        let count = self.count.ok_or(COUNT)?;
        self.of.iter().map(|id| Source::new(cx, id)?.parted(count)).collect()
    }

    fn done(&self, edits: Vec<Edit>) -> Outcome {
        let words = format!("{} even parts now, with a corner where they meet", self.count.unwrap_or_default());
        Outcome::commit(edits).saying(words)
    }
}

fn marks(points: &[Point2], units_per_px: f64) -> impl Iterator<Item = ludwig_book::paint::Part> {
    let end = |at: &Point2| Snap { at: *at, on: On::<usize>::End { curve: 0, t: 0.0 } };
    points.iter().map(move |at| mark::mark(&end(at), units_per_px))
}

impl Steps for Parts {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Curve
    }

    fn step(&mut self, Found { curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let count = self.count.ok_or(COUNT);
        let made = curve.and_then(|key| Source::new(cx, &key.item)).and_then(|s| s.parted(count?));
        match made {
            Ok((change, _)) if take => {
                self.of.clear();
                self.done(change.edits(cx))
            }
            Ok((_, points)) => shown(None, marks(&points, cx.units_per_px)),
            Err(why) if take => Outcome::refusal(why),
            Err(_) => {
                let points: Vec<_> = self.all(cx).into_iter().flatten().flat_map(|(_, points)| points).collect();
                shown(None, marks(&points, cx.units_per_px))
            }
        }
    }

    fn given(&mut self, mut items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let some = !items.is_empty();
        items.retain(|id| Source::new(cx, id).is_ok());
        self.of = items;
        match self.all(cx) {
            Ok(all) if !all.is_empty() => {
                shown(None, all.iter().flat_map(|(_, points)| marks(points, cx.units_per_px)))
            }
            Err(why) => Outcome::refusal(why),
            _ if some => Outcome::refusal("nothing that was selected is a path"),
            _ => Outcome::default(),
        }
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        if self.of.is_empty() {
            return None;
        }
        let said = cx.free(&mut self.of);
        Some(match self.all(cx) {
            Ok(all) => {
                let edits = all.into_iter().flat_map(|(change, _)| change.edits(cx)).collect();
                let done = self.done(edits);
                Outcome { said: said.or(done.said), ..done }
            }
            Err(why) => Outcome::refusal(why),
        })
    }

    fn forget(&mut self) {
        self.of.clear();
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Text { text, .. } = act else { return Heard::Not };
        self.count = text.parse().ok();
        Heard::Again
    }

    fn talk(&self, _at: &Where) -> Talk {
        let count = Number::count(self.count.map(f64::from), 2);
        let wants = if self.of.is_empty() {
            "Type how many parts, then pick the path"
        } else {
            "Type how many parts · Enter makes them"
        };
        Talk::new(wants).number(&["count"], "Parts", count)
    }
}
