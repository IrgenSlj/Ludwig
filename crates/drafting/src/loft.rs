//! Loft by two picks and a height, and by call (1.5): a closed path of straight lines goes straight up to another one of its
//! figure, to a point, or with every side leaning. The drawing shows both ends in plan, one over the other.

use crate::Command;
use crate::extrude::{
    self, NO_FIGURE, NONE_CLOSED, changed_by, closed, figure, first_outline, on_figure, outline_at, rings,
};
use crate::fields;
use crate::height::{Upright, foot, risen, up};
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, numbers, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::loft::{self, Loft, Top};
use ludwig_book::model::{How, ItemId, Sheet};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_math::between::facets;
use ludwig_math::num::{cos, sin};
use ludwig_ops::table::ludwig;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, InSpace, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

const LEAN: Field = (
    "lean",
    r#"{"type":"number","minimum":-89,"maximum":89,"description":"In place of item: by how many degrees every side leans in on its way up, or out below zero."}"#,
);
const SHIFT: Field = (
    "shift",
    r#"{"type":"integer","minimum":0,"description":"With item: turns the match of the corners on by so many from the nearest one."}"#,
);

pub(crate) const COMMAND: Command = Command::new(
    "Goes up from an outline to another, to a point or leaning.",
    Entry::tool(&ludwig::LOFT, tool, Call::new(call, r#"{"outline":"room","height":1500,"at":[2000,1500]}"#)),
    &[
        fields::OUTLINE,
        fields::HEIGHT,
        fields::ITEM,
        fields::AT,
        LEAN,
        SHIFT,
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
        fields::SHIFTS,
        fields::PART,
        fields::LAYER,
    ],
);

const ROUND: &str = "a loft goes along straight sides: draw the outline and the one it goes up to of lines alone";
const UNLIKE: &str = "the two outlines have not as many corners as each other: that goes only where neither has an inward or a straight one";
const ITSELF: &str = "that is the outline itself: pick the one it goes up to";
const TWISTED: &str = "a side does not run beside the one it goes up to, so its face would be twisted: turn the match, or draw the two alike";
const TALL: &str = "a height is a number above zero";
const USED_UP: &str = "a side is used up before the top: lean it less, or make it lower";

/// Which solid of an outline a loft changes, whatever that goes up to.
const ANY: How = How::Loft(Loft { height: 1.0, top: Top::Lean(1.0) });

/// Whether each side runs beside the one it goes up to: two level sides that run the same way lie in one plane.
fn beside(foot: &[Point2], over: &[Point2]) -> bool {
    let next = |all: &[Point2], i: usize| all[(i + 1) % all.len()] - all[i];
    (0..foot.len()).all(|i| {
        let (low, high) = (next(foot, i), next(over, i));
        low.cross(high).abs() <= TOL.mm() * low.length() && low.dot(high) > 0.0
    })
}

/// How far a side has gone aside at the top.
fn across(height: f64, lean: f64) -> f64 {
    let lean = lean.to_radians();
    height * sin(lean) / cos(lean)
}

/// These corners once each side between them has gone in by so much, or out below zero.
fn leaned(all: &[Point2], by: f64) -> Vec<Point2> {
    let n = all.len();
    let round: f64 = (0..n).map(|i| (all[i] - all[0]).cross(all[(i + 1) % n] - all[0])).sum();
    let by = if round > 0.0 { by } else { -by };
    let inward = |i: usize| {
        let side = all[(i + 1) % n] - all[i % n];
        Vec2::new(-side.y, side.x) * side.length().recip()
    };
    let corner = |i: usize| {
        let (a, b) = (inward(i + n - 1), inward(i));
        all[i] + (a + b) * (by / (1.0 + a.dot(b)))
    };
    (0..n).map(corner).collect()
}

/// Why the region inside the first ring and outside the others can't go up with its sides leaning so.
fn leans<'a>(rings: impl Iterator<Item = &'a Laid>, height: f64, lean: f64) -> Result<(), &'static str> {
    let by = across(height, lean);
    for (k, ring) in rings.enumerate() {
        let all = loft::corners(ring).ok_or(ROUND)?;
        let n = all.len();
        let side = |i: usize| all[(i + 1) % n] - all[i % n];
        // Of a side each corner takes this much for each mm that both of its sides move in; the solid is outside a hole.
        let takes = |a: Vec2, b: Vec2| a.cross(b) / (a.dot(b) + a.length() * b.length());
        let round: f64 = (0..n).map(|i| (all[i] - all[0]).cross(all[(i + 1) % n] - all[0])).sum();
        let by = if (round > 0.0) == (k == 0) { by } else { -by };
        let left = |i: usize| side(i).length() - by * (takes(side(i + n - 1), side(i)) + takes(side(i), side(i + 1)));
        if !(0..n).all(|i| left(i) > TOL.mm()) {
            return Err(USED_UP);
        }
    }
    Ok(())
}

/// Why a loft can't be made of an outline with these holes, whatever it goes up to.
pub(crate) fn fits(sheet: &Sheet, outline: &Laid, holes: &[ItemId], how: &How) -> Result<(), &'static str> {
    let How::Loft(Loft { height, top: Top::Lean(by) }) = how else { return Ok(()) };
    let holes: Vec<Laid> = holes.iter().filter_map(|id| sheet.item(id).and_then(closed)).collect();
    leans(std::iter::once(outline).chain(&holes), *height, *by)
}

/// The corners of the outline and of what it goes up to, and from which to which there is an edge.
struct Match {
    ends: [Vec<Point2>; 2],
    pairs: Vec<[Point2; 2]>,
}

impl Match {
    /// Each corner to its own.
    fn each(foot: Vec<Point2>, over: Vec<Point2>) -> Self {
        Self { pairs: foot.iter().zip(&over).map(|(a, b)| [*a, *b]).collect(), ends: [foot, over] }
    }
}

/// How the outline goes up, when the match is turned `on` by so many from the nearest; and that turn as the record counts it.
/// With another number of corners there is one way alone.
fn matched(outline: &Laid, top: &Laid, on: u32) -> Result<(u32, Match), &'static str> {
    let [foot, over] = [outline, top].map(loft::corners);
    let (foot, over) = (foot.ok_or(ROUND)?, over.ok_or(ROUND)?);
    if foot.len() != over.len() {
        let pairs = facets(&foot, &over, TOL).ok_or(UNLIKE)?;
        let pairs = pairs.iter().map(|f| [foot[f.foot[0]], over[f.top[0]]]).collect();
        return Ok((0, Match { ends: [foot, over], pairs }));
    }
    let n = over.len() as u32;
    let shift = (loft::nearest(&foot, &over) + on % n) % n;
    let over = loft::matched(&foot, &over, shift);
    if !beside(&foot, &over) {
        return Err(TWISTED);
    }
    Ok((shift, Match::each(foot, over)))
}

fn to_path(sheet: &Sheet, outline: &Laid, id: ItemId, on: u32) -> Result<Top, &'static str> {
    let top = sheet.item(&id).and_then(closed).ok_or(NONE_CLOSED)?;
    Ok(Top::Path { shift: matched(outline, &top, on)?.0, path: id })
}

/// Where a part goes that says nothing new of its top: to the same path, matched as it was where that still fits its outline.
fn kept(sheet: &Sheet, outline: &Laid, top: &Top) -> Result<Top, &'static str> {
    let Top::Path { path, shift } = top else { return Ok(top.clone()) };
    let over = sheet.item(path).and_then(closed).and_then(|top| loft::corners(&top));
    let same = loft::corners(outline)
        .zip(over)
        .is_some_and(|(foot, over)| foot.len() == over.len() && beside(&foot, &loft::matched(&foot, &over, *shift)));
    if same { Ok(top.clone()) } else { to_path(sheet, outline, path.clone(), 0) }
}

fn how(height: f64, top: Top) -> Result<How, &'static str> {
    let loft = Loft { height, top };
    loft.fault().map_or(Ok(How::Loft(loft)), Err)
}

/// `{"outline": item id, "height": mm, "item": id}` on a figure: the part, from the outline to that path so high over it, each
/// corner to the nearest, or `"shift"` corners on; `"at"` is a point in its place, and `"lean"` by how many degrees every side
/// leans in. The rest is as for Extrude.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let at = f.opt::<Ref>("at")?;
        let at = at.map(|at| crate::refs::curves(cx).resolve(&at, TOL));
        Ok::<_, json::Error>((f.opt::<String>("item")?.map(ItemId), at, f.opt::<f64>("lean")?, f.opt::<u32>("shift")?))
    };
    let (item, at, lean, shift) = read().map_err(|e| e.to_string())?;
    let at = at.map(|at| at.ok_or("at: reference does not resolve")).transpose()?;
    extrude::called(args, cx, |fields, sheet, outline, was| {
        let was = match was {
            Some(How::Loft(loft)) => Some(loft),
            Some(how) => return Err(changed_by(how).into()),
            None => None,
        };
        let height = fields.opt::<f64>("height").map_err(|e| e.to_string())?;
        let height = height.or(was.map(|l| l.height)).ok_or("say how high its top lies: `height`")?;
        let top = match (item, at, lean, was.map(|l| &l.top)) {
            (Some(id), None, None, _) => to_path(sheet, outline, id, shift.unwrap_or(0))?,
            (None, None, None, Some(Top::Path { path, .. })) if shift.is_some() => {
                to_path(sheet, outline, path.clone(), shift.unwrap_or(0))?
            }
            (None, Some(at), None, _) => Top::Point(at),
            (None, None, Some(by), _) => Top::Lean(by),
            (None, None, None, Some(top)) => kept(sheet, outline, top)?,
            _ => return Err("say what it goes up to: one of `item`, `at` and `lean`".into()),
        };
        if loft::corners(outline).is_none() {
            return Err(ROUND.into());
        }
        Ok(how(height, top)?)
    })
}

const WAYS: [&str; 3] = ["To an outline", "To a point", "Leaning"];
const TO_PATH: usize = 0;
const TO_POINT: usize = 1;
const LEANING: usize = 2;

fn tool() -> Box<dyn Tool> {
    hand(Lofting {
        way: TO_PATH,
        height: None,
        lean: 10.0,
        on: 0,
        of: Vec::new(),
        top: None,
        from: None,
        corner: None,
        high: None,
    })
}

/// The outline is picked, then what it goes up to, then how high that lies, as for Extrude. What was typed before needs no
/// pick.
struct Lofting {
    way: usize,
    /// As typed; they stay for the next one.
    height: Option<f64>,
    lean: f64,
    /// How far the match is turned on.
    on: u32,
    of: Vec<ItemId>,
    top: Option<Goal>,
    /// Where the height is pulled from, and how far.
    from: Option<Upright>,
    /// On the first outline's corner: from where it goes up in 3D while nothing was clicked.
    corner: Option<Upright>,
    high: Option<f64>,
}

#[derive(Clone)]
enum Goal {
    Path(ItemId),
    Point(Point2),
}

impl Lofting {
    /// Whether only the height is open.
    fn whole(&self) -> bool {
        !self.of.is_empty() && (self.way == LEANING || self.top.is_some())
    }

    fn goes(&self, sheet: &Sheet, outline: &Laid, goal: Option<&Goal>) -> Result<Top, &'static str> {
        match goal {
            _ if self.way == LEANING => Ok(Top::Lean(self.lean)),
            Some(Goal::Path(id)) => to_path(sheet, outline, id.clone(), self.on),
            Some(Goal::Point(at)) => Ok(Top::Point(*at)),
            None => Err(ITSELF),
        }
    }

    fn make(&mut self, height: f64, cx: &mut Cx) -> Outcome {
        let made = figure(cx).map_err(Into::into).and_then(|(sheet, _)| {
            extrude::made_of(cx, &self.of, |outline| {
                loft::corners(outline).ok_or(ROUND)?;
                how(height, self.goes(sheet, outline, self.top.as_ref())?)
            })
        });
        if made.is_ok() {
            self.forget();
        }
        made.unwrap_or_else(Outcome::refusal)
    }

    /// The outlines, what they go up to, and a line from each corner to its own; in the model at its height.
    fn show(&self, goal: Option<&Goal>, cx: &Cx) -> Outcome {
        let Ok((sheet, frame)) = figure(cx) else { return Outcome::clear() };
        let mut paths: Vec<Drawn> = self.of.iter().filter_map(|id| rings(id, cx).ok()).flatten().collect();
        let mut pairs: Vec<[Point2; 2]> = Vec::new();
        let mut edges = Vec::new();
        for id in &self.of {
            let Some(outline) = sheet.item(id).and_then(closed) else { continue };
            let height = self.height.or(self.high).unwrap_or(0.0);
            let Match { ends: [foot, over], pairs: rises } = match goal {
                Some(Goal::Path(top)) => {
                    let Some(top) = sheet.item(top).and_then(closed) else { continue };
                    paths.push(drawn(cx, top.clone()));
                    let Ok((_, both)) = matched(&outline, &top, self.on) else { continue };
                    both
                }
                Some(Goal::Point(at)) => {
                    let Some(foot) = loft::corners(&outline) else { continue };
                    let over = vec![*at; foot.len()];
                    Match::each(foot, over)
                }
                None if self.way == LEANING => {
                    let Some(foot) = loft::corners(&outline) else { continue };
                    let over = leaned(&foot, across(height, self.lean));
                    Match::each(foot, over)
                }
                None => continue,
            };
            let level = extrude::level(cx, id, &ANY);
            let place = |p: Point2, high: f64| extrude::stood(frame, p, level + high);
            let round = |all: &[Point2], high| -> Vec<_> {
                all.iter().zip(all.iter().cycle().skip(1)).map(|(a, b)| [place(*a, high), place(*b, high)]).collect()
            };
            edges.extend(round(&foot, 0.0));
            edges.extend(round(&over, height));
            edges.extend(rises.iter().map(|[a, b]| [place(*a, 0.0), place(*b, height)]));
            pairs.extend(rises);
        }
        edges.retain(|[a, b]| a != b);
        let lines = Geom::Lines { segs: pairs, width: 1.5 * cx.units_per_px };
        let run = up(self.upright(), self.height.or(self.high), cx);
        shown(Some(Drawn { geom: lines, colour: GUIDE }), paths).in_space(InSpace { edges, ..run })
    }
}

impl Steps for Lofting {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        match self.way {
            _ if self.of.is_empty() => Takes::Outline,
            _ if self.whole() => Takes::Side,
            TO_POINT => Takes::Place(None),
            _ => Takes::Outline,
        }
    }

    fn step(&mut self, Found { at, curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.of.is_empty() {
            return first_outline(cx, (curve, at), take, |outline, cx| {
                let level = extrude::level(cx, &outline, &ANY);
                (self.of, self.from) = (vec![outline], Some((at, level)));
                let height = self.height.filter(|_| self.whole())?;
                Some(self.make(height, cx))
            });
        }
        if self.whole() {
            let from = foot(self.from, self.corner, at, cx);
            self.high = from.and_then(|from| risen(from, at, cx));
            return match self.height.or(self.high) {
                Some(height) if take => self.make(height, cx),
                None if take => {
                    // Of outlines that were selected before, a click says from where.
                    self.from.get_or_insert((at, self.corner.map_or(0.0, |corner| corner.1)));
                    self.show(self.top.as_ref(), cx)
                }
                _ => self.show(self.top.as_ref(), cx),
            };
        }
        let goal = match (self.way, outline_at(cx, curve, at)) {
            (TO_POINT, _) => Goal::Point(at),
            (_, Ok(id)) => Goal::Path(id),
            (_, Err(why)) if take => return Outcome::refusal(why),
            (_, Err(_)) => return self.show(None, cx),
        };
        if !take {
            return self.show(Some(&goal), cx);
        }
        // What it goes up to may have been selected with the outlines.
        let mut of = self.of.clone();
        of.retain(|id| !matches!(&goal, Goal::Path(top) if top == id));
        let fits = figure(cx).and_then(|(sheet, _)| {
            let outlines = of.iter().map(|id| sheet.item(id).and_then(closed).ok_or(NONE_CLOSED));
            outlines.map(|outline| self.goes(sheet, &outline?, Some(&goal))).collect::<Result<Vec<_>, _>>()
        });
        match fits {
            Err(why) => return Outcome::refusal(why),
            Ok(all) if all.is_empty() => return Outcome::refusal(ITSELF),
            Ok(_) => {
                let level = of.first().map_or(0.0, |id| extrude::level(cx, id, &ANY));
                (self.of, self.top, self.from) = (of, Some(goal), Some((at, level)));
            }
        }
        match self.height {
            Some(height) => self.make(height, cx),
            None => self.show(self.top.as_ref(), cx),
        }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.of = if figure(cx).is_ok() { extrude::outlines(cx, &items) } else { Vec::new() };
        self.corner = extrude::corner(cx, &self.of, &ANY);
        if self.of.is_empty() { unused(&items, NONE_CLOSED) } else { self.show(None, cx) }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let typed = if text.is_empty() { Vec::new() } else { numbers(text) };
                let [height, second] = [0, 1].map(|k| typed.get(k).copied().flatten());
                self.height = height.filter(|n| n.is_finite() && *n > 0.0);
                match self.way {
                    LEANING => self.lean = second.unwrap_or(self.lean),
                    TO_PATH => self.on = second.map_or(0, |n| n as u32),
                    _ => {}
                }
            }
            Act::Measure(n) if self.whole() => return Heard::Done(self.make(*n, cx)),
            Act::Measure(n) if *n > 0.0 => self.height = Some(*n),
            Act::Measure(_) => return Heard::Done(Outcome::refusal(TALL)),
            Act::Cycle => {
                self.way = (self.way + 1) % WAYS.len();
                self.top = None;
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        self.height.filter(|_| self.whole()).map(|height| self.make(height, cx))
    }

    fn back(&mut self) {
        if self.top.take().is_none() {
            self.of.clear();
        }
    }

    fn forget(&mut self) {
        self.of.clear();
        (self.top, self.from, self.corner, self.high) = (None, None, None, None);
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn upright(&self) -> Option<Upright> {
        self.from.or(self.corner).filter(|_| self.whole())
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.way, WAYS.len()]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.way {
            _ if !on_figure(at) => NO_FIGURE,
            _ if self.of.is_empty() => "Pick the outline at its foot",
            _ if self.whole() && at.solids => "Type how high it goes, or click there · Enter makes it · Esc cancels",
            _ if self.whole() => "Type how high it goes, or point how far and click · Enter makes it · Esc cancels",
            TO_POINT => "Pick the point it goes up to, as seen from above · Esc cancels",
            _ => "Pick the outline it goes up to, drawn over the first · Esc cancels",
        };
        let height = Number::length(self.height.or(self.high)).or_pointer();
        let talk = Talk::new(wants).step(if self.whole() { Step::Own("Height") } else { Step::default() });
        let talk = talk.number(&["height"], "Height", height);
        let talk = match self.way {
            LEANING => talk.number(&["lean"], "Lean", Number::angle(Some(self.lean))),
            TO_PATH => talk.number(&["shift"], "Turn the match", Number::count(Some(f64::from(self.on)), 0)),
            _ => talk,
        };
        talk.way(&["item", "at", "lean"], "Way", self.way, &WAYS)
    }
}
