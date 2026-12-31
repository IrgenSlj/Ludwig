//! Measure (V336): a length, an angle, the length and area of whole lines, the volume and surface of a solid. It keeps nothing.
//!
//! A call and a hand read through the same three functions, [`between`], [`lines`] and [`solids`], and the hand's words are
//! written from what they give, so both say one number. On a sheet the numbers of a call are in its units; of places in space and
//! of solids they are in mm of the project.

use crate::combine::{self, of_outlines};
use crate::extrude::{NO_FIGURE, laid};
use crate::fields;
use crate::refs::{self, Ref, TOL, curves};
use crate::region::faces;
use crate::section::net;
use crate::solids::{line, places};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, shown};
use crate::{Command, call};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{ItemId, PartId};
use ludwig_book::paint::{self, Geom, Part};
use ludwig_book::places::PlaceId;
use ludwig_book::scale;
use ludwig_math::{angle, num, tol};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Measure, Quantity};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Edge, GUIDE, InSpace, Outcome};
use ludwig_sketchbook::{Point2, Point3, Vec2};

pub(crate) const COMMAND: Command = Command::new(
    "Reads a length, an angle, whole lines or a solid.",
    Entry::tool(&ludwig::MEASURE, || hand(Measuring::default()), Call::read(read, r#"{"refs":[[0,0],[3000,4000]]}"#)),
    &[fields::REFS, fields::POSITIONS, fields::ITEMS, fields::PART, fields::PLACE],
);

const ONE: &str = "give one of `refs`, `positions`, `items` and `part`";
const PLACES: &str = "two places give a length, three the angle at the middle one";
const SAME: &str = "two of these are the same place";
const LOADING: &str = "the engine is still loading, so no solid can be measured: try again";
const NO_LINE: &str = "that is no exact line";

type Read = Result<Vec<Measure>, String>;

/// `{"refs": two or three on the sheet}`, `{"positions": the same in the project}`, `{"items": ids}` or `{"part": id}`, all of its
/// places or the one that `place` names.
fn read(args: &Value, cx: &mut Cx) -> Read {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let given = || Ok::<_, Error>((f.opt::<Vec<Ref>>("refs")?, f.opt::<Vec<Point3>>("positions")?));
    let things = || Ok::<_, Error>((f.opt::<Vec<String>>("items")?, f.opt::<String>("part")?));
    let only = f.opt::<PlaceId>("place").map_err(|e| e.to_string())?;
    match (given().map_err(|e| e.to_string())?, things().map_err(|e| e.to_string())?) {
        ((Some(refs), None), (None, None)) => {
            let at = refs::points(&curves(cx), &refs, TOL).map_err(call::why)?;
            between(&at.into_iter().map(flat).collect::<Vec<_>>(), false)
        }
        ((None, Some(at)), (None, None)) => between(&at, true),
        ((None, None), (Some(ids), None)) => lines(cx, &ids.into_iter().map(ItemId).collect::<Vec<_>>()),
        ((None, None), (None, Some(id))) => {
            let part = combine::part(cx, &id)?;
            let times = places((part, only)).count();
            if times == 0 {
                return Err(format!("{} has no such place", part.def.name));
            }
            solids(cx, &[(part.id(), times)])
        }
        _ => Err(ONE.into()),
    }
}

/// A place of the sheet, to reckon with as with one in space.
fn flat(p: Point2) -> Point3 {
    Point3::new(p.x, p.y, 0.0)
}

/// The length from one place to another and its share along each axis, or the angle at the middle one of three.
fn between(at: &[Point3], space: bool) -> Read {
    let length = |name, n| Measure { name, value: if space { Quantity::Real(n, 1) } else { Quantity::Length(n) } };
    match *at {
        [from, to] => {
            let way = to - from;
            if way.length() <= tol::RESOLUTION {
                return Err(SAME.into());
            }
            let mut all = vec![length("length", way.length()), length("x", way.x), length("y", way.y)];
            all.push(if space {
                length("z", way.z)
            } else {
                Measure { name: "direction", value: Quantity::Degrees(angle::degrees(Vec2::new(way.x, way.y))) }
            });
            Ok(all)
        }
        [one, corner, other] => {
            let (a, b) = (one - corner, other - corner);
            if a.length().min(b.length()) <= tol::RESOLUTION {
                return Err(SAME.into());
            }
            let turn = num::atan2(a.cross(b).length(), a.dot(b));
            Ok(vec![Measure { name: "angle", value: Quantity::Degrees(turn * (180.0 / std::f64::consts::PI)) }])
        }
        _ => Err(PLACES.into()),
    }
}

/// The length of these lines together and, of the closed ones, the area they go round less their holes.
fn lines(cx: &Cx, ids: &[ItemId]) -> Read {
    let sheet = cx.active().ok_or(NO_LINE)?;
    let mut length = 0.0;
    for id in ids {
        let item =
            sheet.item(id).filter(|i| !i.meta.deleted).ok_or_else(|| format!("no item {} on this sheet", id.0))?;
        length += laid(item).ok_or(NO_LINE)?.curves().iter().map(Curve::length).sum::<f64>();
    }
    let mut all = vec![Measure { name: "length", value: Quantity::Length(length) }];
    let faces = faces(cx, ids);
    if !faces.is_empty() {
        all.push(Measure { name: "area", value: Quantity::Area(faces.iter().map(|loops| net(loops)).sum()) });
    }
    Ok(all)
}

/// The solids that these lines are the outlines of, each at all its places. What shapes another is seen in that one alone.
fn seen(cx: &Cx, items: &[ItemId]) -> Vec<(PartId, usize)> {
    let shapes = |id: &PartId| combine::live(cx).any(|p| p.def.with.iter().any(|w| w.part == *id));
    let made = of_outlines(cx, items).into_iter().filter(|id| !shapes(id));
    made.filter_map(|id| Some((id.clone(), places((cx.book.part(&id)?, None)).count()))).collect()
}

/// The volume and the surface of these parts together, each as often as it is said.
fn solids(cx: &mut Cx, parts: &[(PartId, usize)]) -> Read {
    let built = cx.built().ok_or(LOADING)?;
    let (mut volume, mut surface) = (0.0, 0.0);
    for (part, times) in parts {
        let Some(solid) = built.solids.iter().find(|s| s.part == *part) else {
            let why = built.left.iter().find(|l| l.part == *part).map(|l| l.why.clone());
            return Err(why.unwrap_or_else(|| LOADING.into()));
        };
        volume += solid.volume * *times as f64;
        surface += solid.surface.unwrap_or_default() * *times as f64;
    }
    let real = |name, n, power| Measure { name, value: Quantity::Real(n, power) };
    Ok(vec![real("volume", volume, 3), real("surface", surface, 2)])
}

/// One value as a person reads it, on a sheet with `k` mm of the project to a unit.
fn said(value: Quantity, k: f64) -> String {
    match value {
        Quantity::Length(n) => scale::read(n * k),
        Quantity::Real(n, 1) => scale::read(n),
        Quantity::Area(n) => scale::area(n * k * k),
        Quantity::Real(n, 2) => scale::area(n),
        Quantity::Real(n, _) => scale::volume(n),
        Quantity::Degrees(n) => scale::degrees(n.to_radians()),
        Quantity::Point(_) => String::new(),
    }
}

/// A place, and how high over the figure where it is taken in a 3D view.
type Pick = (Point2, Option<f64>);

const WAYS: [&str; 3] = ["Length", "Angle", "Whole"];
const LENGTH: usize = 0;
const ANGLE: usize = 1;
const WHOLE: usize = 2;

/// What was read is of what was selected before the command.
const BEFORE: &str = "What was selected: ";

/// Two places, three, or a whole line or solid; what was read last stays in the hint.
#[derive(Default)]
struct Measuring {
    way: usize,
    picks: Vec<Pick>,
    told: Option<String>,
}

impl Measuring {
    /// What was read, for the hint: of a pick, or of what was selected before the command.
    fn tell(&mut self, all: &[Measure], before: bool, cx: &Cx) {
        let words: Vec<String> = all.iter().map(|m| format!("{} {}", m.name, said(m.value, per_unit(cx)))).collect();
        let mut words = words.join(" · ");
        if before {
            words.insert_str(0, BEFORE);
        } else if let Some(first) = words.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        self.told = Some(words);
    }

    /// Whole lines, and once they are picked the solids that they are the outlines of.
    fn whole(&mut self, items: &[ItemId], take: bool, before: bool, cx: &mut Cx) -> Result<Vec<Part>, String> {
        let mut all = lines(cx, items)?;
        let paths = cx.active().into_iter().flat_map(|s| items.iter().filter_map(|id| laid(s.item(id)?)));
        let shows = paths.map(|path| drawn(cx, path)).collect();
        if take {
            self.tell(&all, before, cx);
            let made = seen(cx, items);
            if !made.is_empty() {
                all.extend(solids(cx, &made)?);
                self.tell(&all, before, cx);
            }
        }
        Ok(shows)
    }

    /// Solids that are picked, each at one of its places or at all of them.
    fn built(&mut self, picks: &[(PartId, Option<PlaceId>)], before: bool, cx: &mut Cx) -> Outcome {
        let book = cx.book;
        let times = |(id, only): &(_, _)| Some((Clone::clone(id), places((book.part(id)?, *only)).count()));
        let parts: Vec<_> = picks.iter().filter_map(times).collect();
        match solids(cx, &parts) {
            Ok(all) => {
                self.tell(&all, before, cx);
                Outcome::clear()
            }
            Err(why) => refused(why),
        }
    }

    /// These places in space where one was taken in a 3D view, else on the sheet; and whether they are in space.
    fn places(picks: &[Pick], cx: &Cx) -> Result<(Vec<Point3>, bool), String> {
        if picks.iter().all(|(_, high)| high.is_none()) {
            return Ok((picks.iter().map(|(p, _)| flat(*p)).collect(), false));
        }
        let place = |(p, high): &Pick| line(cx, [(*p, high.unwrap_or(0.0))]).map(|[at]| at);
        let at: Option<Vec<Point3>> = picks.iter().map(place).collect();
        Ok((at.ok_or(NO_FIGURE)?, true))
    }

    /// The way from place to place, with its first number beside the pointer once it has one.
    fn way(&self, picks: &[Pick], read: Option<&Measure>, mark: Option<Part>, cx: &Cx) -> Outcome {
        let segs = picks.windows(2).map(|ends| [ends[0].0, ends[1].0]).collect();
        let line = Part { geom: Geom::Lines { segs, width: 1.5 * cx.units_per_px }, colour: GUIDE };
        let text = read.zip(picks.last()).map(|(m, (at, _))| {
            let em = 16.0 * cx.units_per_px;
            let at = *at + Vec2::new(em, 2.0 * em);
            paint::label(said(m.value, per_unit(cx)), at, cx.style.pen, cx.units_per_px)
        });
        let out = shown(mark, std::iter::once(line).chain(text.into_iter().flatten()));
        let Ok((at, true)) = Self::places(picks, cx) else { return out };
        let edges: Vec<Edge> = at.windows(2).map(|ends| [ends[0], ends[1]]).collect();
        // A 3D view says the length of the run itself.
        let (run, edges) = if self.way == LENGTH { (edges.last().copied(), Vec::new()) } else { (None, edges) };
        out.in_space(InSpace { picks: at, edges, ..InSpace::along(run) })
    }
}

/// Mm of the project to a unit of the sheet in hand. The command is refused on a sheet without a scale.
fn per_unit(cx: &Cx) -> f64 {
    cx.active().and_then(|s| s.head.anchor.world_per_unit()).unwrap_or(1.0)
}

fn refused(why: String) -> Outcome {
    Outcome::clear().saying(why)
}

impl Steps for Measuring {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.way == WHOLE { Takes::Curve } else { Takes::Place(self.picks.last().map(|(at, _)| *at)) }
    }

    fn step(&mut self, Found { at, curve, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.way == WHOLE {
            let read = curve.map_err(String::from).and_then(|key| self.whole(&[key.item], take, false, cx));
            return match read {
                Ok(paths) => shown(mark, paths),
                Err(why) if take => refused(why),
                Err(_) => Outcome::clear(),
            };
        }
        let mut picks = self.picks.clone();
        picks.push((at, cx.high));
        let full = picks.len() == self.way + 2;
        let read = full.then(|| Self::places(&picks, cx).and_then(|(at, space)| between(&at, space))).transpose();
        let out = self.way(&picks, read.as_ref().ok().and_then(|all| all.as_ref()?.first()), mark, cx);
        match read {
            _ if !take => {}
            Err(why) => return refused(why),
            Ok(Some(all)) => {
                self.tell(&all, false, cx);
                self.picks.clear();
            }
            Ok(None) => (self.picks, self.told) = (picks, None),
        }
        out
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle => {
                *self = Self { way: (self.way + 1) % WAYS.len(), ..Self::default() };
                Heard::Again
            }
            Act::Part(id, place) => Heard::Done(self.built(&[(id.clone(), *place)], false, cx)),
            Act::Parts(picks) => {
                self.way = WHOLE;
                // The lines that were selected with them were read just before.
                let lines = self.told.take();
                let out = self.built(picks, true, cx);
                self.told = match (lines, self.told.take()) {
                    (Some(lines), Some(told)) => {
                        Some(format!("{lines} · {}", told.strip_prefix(BEFORE).unwrap_or(&told)))
                    }
                    (lines, told) => told.or(lines),
                };
                Heard::Done(out)
            }
            _ => Heard::Not,
        }
    }

    /// What was selected is read at once, and the next pick is a whole thing as well.
    fn given(&mut self, mut items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let some = !items.is_empty();
        items.retain(|id| cx.active().and_then(|s| laid(s.item(id)?)).is_some());
        if items.is_empty() {
            return if some {
                Outcome::refusal("nothing that was selected is an exact line")
            } else {
                Outcome::default()
            };
        }
        self.way = WHOLE;
        self.whole(&items, true, true, cx).map_or_else(refused, |paths| shown(None, paths))
    }

    fn back(&mut self) {
        self.picks.pop();
    }

    fn forget(&mut self) {
        (self.picks, self.told) = (Vec::new(), None);
    }

    fn begun(&self) -> bool {
        !self.picks.is_empty()
    }

    fn locks(&self) -> bool {
        self.begun()
    }

    /// In a 3D view a whole solid is picked itself.
    fn aims(&self) -> bool {
        self.way != WHOLE
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match (self.way, self.picks.len()) {
            (LENGTH, 0) => "Pick two places to read the length between them",
            (LENGTH, _) => "Pick the second place",
            (ANGLE, 0) => "Pick a place on one side of the angle, then its corner",
            (ANGLE, 1) => "Pick the corner of the angle",
            (ANGLE, _) => "Pick a place on the other side",
            _ if at.solids => "Pick a solid to read its volume",
            _ => "Pick a line to read its length, and its area where it is closed",
        };
        let wants = self.told.as_ref().map_or(wants.into(), |told| format!("{told} · {wants}"));
        Talk::new(wants).way(&[], "Reads", self.way, &WAYS)
    }
}
