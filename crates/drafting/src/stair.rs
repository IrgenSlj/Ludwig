//! Stair by picks and by call (OC15c): from one level up to another, straight, round a point, or in two flights with a landing.
//! The height tells how many steps there are; the last one is the floor it leads to. Its treads are one part in many places, so
//! a list counts them; a landing takes the place of one of them and is a part of its own. `levels/stairs.rs` lays them anew
//! when a level moves.

use crate::Command;
use crate::extrude::{IN_3D, NO_FIGURE, edit, figure, on_figure, part};
use crate::fields;
use crate::refs::TOL;
use crate::solids::Carry;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::tool::add;
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::level::Level;
use ludwig_book::model::{Anchor, Book, How};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_math::angle;
use ludwig_math::tol::EXTENT;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use ludwig_ops::table::ludwig;
use ludwig_plane::path::{Path, Span};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "A stair: straight, round a point, or in two flights with a landing.",
    Entry::tool(&ludwig::STAIR, tool, Call::new(call, r#"{"from":[0,0],"to":[1000,0],"storey":2800}"#)),
    &[
        fields::FROM,
        fields::TO,
        (
            "levels",
            r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":2,"maxItems":2,"description":"The names of the level it starts on and of the one it leads to. Omit for the figure's own plane and the next level over it."}"#,
        ),
        fields::STOREY,
        (
            "wide",
            r#"{"type":"number","exclusiveMinimum":0,"description":"How wide it is, in mm: 1000 when left out. Round a point it lies inward from `to`; as wide as that is far, it has no eye."}"#,
        ),
        fields::RISE,
        (
            "going",
            r#"{"type":"number","exclusiveMinimum":0,"description":"How deep each step of a straight one is, in mm. Omit it for what walks well with the height of the steps."}"#,
        ),
        fields::DEGREES,
        (
            "landing",
            r#"{"type":"integer","enum":[90,-90,180,-180],"description":"Two flights with a landing between them: the upper one goes on turned so far, above zero to the left."}"#,
        ),
        (
            "landing_step",
            r#"{"type":"integer","minimum":2,"description":"Which step the landing is: the middle one when left out."}"#,
        ),
        fields::GAP,
        fields::THICK,
        fields::NAME,
    ],
);

/// Two steps up and one along: what a walk is even at, in mm.
const WALK: i64 = 630;
/// What a step's height and that walk may be before they are told.
const EASY: [i64; 2] = [140, 200];
const EVEN: [i64; 2] = [590, 660];
/// What is over a head, where a stair goes round over itself.
const HEAD: i64 = 2000;
/// The most steps one stair has.
const MOST: f64 = 1000.0;

const NO_WAY: &str = "a stair needs a way to go: the two points lie in one place";
const NO_HEIGHT: &str = "no level lies over this one: give `storey`, how high it climbs, or name two `levels`";
const NOT_FLAT: &str = "a stair stands on a figure that lies flat, seen from above";
const NUMBERS: &str = "a stair's numbers lie above zero, and it has 1,000 steps at most";
const OUTSIDE: &str = "a stair leaves model space";
const TURN: &str = "each step turns by less than half a turn, and by more than nothing";
const NO_LANDING: &str =
    "a landing takes the place of a step, with one step at least under it and one over it before the floor";

/// How many steps of about `rise` climb so high; two at least, so that there is a tread.
pub(crate) fn steps(high: f64, rise: f64) -> f64 {
    (high / rise).round().max(2.0)
}

/// Which way a stair goes on from its first step.
#[derive(Clone, Copy)]
enum Way {
    Straight,
    /// Round the first point, by so many degrees from its first step to the floor it leads to, where they are said.
    Round(Option<f64>),
    Landed(Landed),
}

/// Two flights with a landing between them.
#[derive(Clone, Copy)]
struct Landed {
    on: On,
    /// Which step the landing is; the middle one where it is not said.
    step: Option<f64>,
    /// How far the two flights lie apart where the stair comes back, in mm.
    gap: f64,
}

/// How the upper flight goes on.
#[derive(Clone, Copy)]
enum On {
    Turned(Turn),
    /// To the side this place lies on: back where it is beside the lower flight, a quarter turn where it lies farther on.
    Towards(Point2),
}

/// A quarter or half a turn.
#[derive(Clone, Copy)]
struct Turn {
    left: bool,
    back: bool,
}

impl Turn {
    fn degrees(self) -> f64 {
        (if self.back { 180.0 } else { 90.0 }) * self.side()
    }

    fn side(self) -> f64 {
        if self.left { 1.0 } else { -1.0 }
    }
}

/// What a stair is asked to be.
#[derive(Clone, Copy)]
struct Wants {
    way: Way,
    wide: f64,
    rise: f64,
    going: Option<f64>,
    thick: f64,
}

/// The treads of a stair, on the plane of the figure: the first one's outline, and how each lies to it.
struct Treads {
    first: Path,
    lie: Vec<Carry>,
    /// Which step is a landing, its outline and how it lies.
    landing: Option<(u32, Path, Carry)>,
    rise: f64,
    going: f64,
    /// How far each turns from the one before, in degrees.
    turn: f64,
}

/// The treads from `foot`, over the figure's plane, up by `high`.
fn treads([base, target]: [Point2; 2], foot: f64, high: f64, wants: &Wants) -> Result<Treads, &'static str> {
    let Wants { way: course, wide, rise: wanted, going, thick } = *wants;
    let numbers = [high, wide, wanted, going.unwrap_or(1.0), thick];
    let count = steps(high, wanted);
    if !numbers.iter().all(|n| n.is_finite() && *n > 0.0) || count > MOST {
        return Err(NUMBERS);
    }
    let (rise, last) = (high / count, count - 1.0);
    let going = going.unwrap_or((WALK as f64 - 2.0 * rise).max(EASY[1] as f64));
    let along = Dir2::new(target - base).ok_or(NO_WAY)?;
    let (radius, way) = (base.distance(target), along.vec());
    if radius <= TOL.mm() {
        return Err(NO_WAY);
    }
    let middle = (radius - wide / 2.0).max(radius / 2.0);
    let turn = match course {
        Way::Straight | Way::Landed(_) => 0.0,
        Way::Round(Some(all)) => all / last,
        Way::Round(None) => (going / middle).to_degrees(),
    };
    let (first, going) = if let Way::Round(_) = course {
        if !(turn.abs() > 0.0 && turn.abs() < 180.0) {
            return Err(TURN);
        }
        let next = angle::rotate(way, angle::direction(turn).ok_or(TURN)?);
        (wedge(base, [way, next], [(radius - wide).max(0.0), radius], turn > 0.0), middle * turn.abs().to_radians())
    } else {
        (block([base, base + way * going], way.perp(), [-wide / 2.0, wide / 2.0]), going)
    };
    let flights = match course {
        Way::Landed(landed) => Some(landed.flights((base, way), wide, going, count)?),
        _ => None,
    };
    let at = |step: u32, motion: Motion| Carry { motion, rise: foot + rise * f64::from(step) - thick };
    let lie = |step: u32| {
        let on = f64::from(step - 1);
        let motion = match (course, &flights) {
            (Way::Round(_), _) => Motion::turned(base, angle::direction(turn * on)?),
            (_, Some(two)) if step > two.step => two.upper(f64::from(step - two.step - 1) * going)?,
            _ => Motion::moved(way * (going * on)),
        };
        Some(at(step, motion))
    };
    let landing = flights.as_ref().map(|two| two.step);
    let steps = (1..count as u32).filter(|step| Some(*step) != landing);
    let lie = steps.map(lie).collect::<Option<_>>().ok_or(TURN)?;
    let path = |(from, spans): Ring| Path::new(from, &spans, TOL).map_err(|_| OUTSIDE);
    let landing = match flights {
        Some(two) => Some((two.step, path(two.outline)?, at(two.step, Motion::moved(Vec2::ZERO)))),
        None => None,
    };
    Ok(Treads { first: path(first)?, lie, landing, rise, going, turn })
}

/// Where the landing lies, and how the first tread of the lower flight comes to be the first of the upper one.
struct Flights {
    step: u32,
    outline: Ring,
    onto: (f64, f64, Vec2),
    way: Vec2,
}

impl Landed {
    /// `count` steps of `going`, from `base` along `way`.
    fn flights(self, (base, way): (Point2, Vec2), wide: f64, going: f64, count: f64) -> Result<Flights, &'static str> {
        let step = self.step.unwrap_or_else(|| (count / 2.0).floor());
        if !(step >= 2.0 && step <= count - 2.0 && step.fract() == 0.0) {
            return Err(NO_LANDING);
        }
        if !(self.gap.is_finite() && self.gap >= 0.0) {
            return Err(NUMBERS);
        }
        // It is as long as the stair is wide.
        let front = base + way * (going * (step - 1.0));
        let turn = match self.on {
            On::Turned(turn) => turn,
            On::Towards(p) => Turn { left: way.cross(p - base) >= 0.0, back: way.dot(p - front) < 0.0 },
        };
        let (left, side, half) = (way.perp(), turn.side(), wide / 2.0);
        let far = if turn.back { half + self.gap + wide } else { half };
        let across = if turn.left { [-half, far] } else { [-far, half] };
        let foot = if turn.back {
            front + left * (side * (self.gap + wide))
        } else {
            front + way * half + left * (side * half)
        };
        let by = angle::direction(turn.degrees()).ok_or(TURN)?;
        let (a, b, stays) = Motion::turned(base, by).as_similar().ok_or(TURN)?;
        Ok(Flights {
            step: step as u32,
            outline: block([front, front + way * wide], left, across),
            onto: (a, b, stays + (foot - base)),
            way: angle::rotate(way, by),
        })
    }
}

impl Flights {
    /// How the first tread lies `on` so far along the upper flight.
    fn upper(&self, on: f64) -> Option<Motion> {
        let (a, b, by) = self.onto;
        Motion::similar(a, b, by + self.way * on).ok()
    }
}

/// A rectangle from the one point to the other, reaching so far to their left at either side.
fn block([near, far]: [Point2; 2], left: Vec2, [low, high]: [f64; 2]) -> Ring {
    corners([near + left * low, far + left * low, far + left * high, near + left * high])
}

type Ring = (Point2, Vec<Span>);

fn corners([a, b, c, d]: [Point2; 4]) -> Ring {
    (a, [b, c, d, a].map(|to| Span::Line { to }).into())
}

/// The piece of a round stair between two directions, from its eye outwards; without an eye it comes to a point.
fn wedge(center: Point2, [way, next]: [Vec2; 2], [eye, out]: [f64; 2], ccw: bool) -> Ring {
    let from = center + way * eye;
    let mut spans = vec![Span::Line { to: center + way * out }, Span::Arc { center, to: center + next * out, ccw }];
    if eye > TOL.mm() {
        spans.push(Span::Line { to: center + next * eye });
        spans.push(Span::Arc { center, to: from, ccw: !ccw });
        (from, spans)
    } else {
        spans.push(Span::Line { to: center });
        (center, spans)
    }
}

impl Treads {
    /// What it is, and what does not walk well: told, as a ladder or a garden's steps may be meant.
    fn told(&self, to: Option<&Level>, thick: f64) -> Vec<String> {
        let whole = |n: f64| n.round() as i64;
        let (rise, going) = (whole(self.rise), whole(self.going));
        let floor = to.map_or("the floor".into(), |l| l.def.name.clone());
        let landing = self.landing.as_ref().map_or(String::new(), |(step, ..)| format!(", step {step} a landing"));
        let count = self.lie.len() + 1 + usize::from(self.landing.is_some());
        let mut all =
            vec![format!("{count} steps of {rise} mm, each {going} mm deep{landing}; the last one is {floor}")];
        if !(EASY[0]..=EASY[1]).contains(&rise) {
            let how = if rise > EASY[1] { "high" } else { "low" };
            all.push(format!("a step of {rise} mm is {how}: {} to {} walk well", EASY[0], EASY[1]));
        }
        let walk = whole(2.0 * self.rise + self.going);
        if !(EVEN[0]..=EVEN[1]).contains(&walk) {
            all.push(format!("two steps up and one along are {walk} mm: about {WALK} walks well"));
        }
        let round = 360.0 / self.turn.abs();
        let over = whole(self.rise * round - thick);
        if (self.lie.len() as f64) > round && over < HEAD {
            all.push(format!("{over} mm are over a head where it goes over itself: {HEAD} are needed"));
        }
        all
    }
}

/// The level a stair on this plane starts on, where one has that height, and the next one over it.
fn next(book: &Book, plane: f64) -> [Option<&Level>; 2] {
    let at = |l: &&Level| (l.def.height - plane).abs() <= TOL.mm();
    let over = book.live_levels().filter(|l| l.def.height > plane + TOL.mm());
    [book.live_levels().find(at), over.min_by(|a, b| a.def.height.total_cmp(&b.def.height))]
}

/// The height of a figure that lies flat and is seen from above.
fn plane(frame: &Frame) -> Result<f64, &'static str> {
    match frame {
        Frame::Plane { origin, .. } if frame.faces() == Some(true) => Ok(origin.z),
        _ => Err(NOT_FLAT),
    }
}

/// The edits that make it, and what is said of it.
fn made(
    cx: &mut Cx,
    ends: [Point2; 2],
    [from, to]: [Option<&Level>; 2],
    storey: Option<f64>,
    (wants, name): (&Wants, Option<String>),
) -> Result<(Vec<Edit>, Vec<String>), &'static str> {
    let (sheet, frame) = figure(cx)?;
    let zero = plane(&frame)?;
    let foot = from.map_or(zero, |l| l.def.height);
    let high = storey.or(to.map(|l| l.def.height - foot)).ok_or(NO_HEIGHT)?;
    let laid = treads(ends, foot - zero, high, wants)?;
    let to = if storey.is_none() { to } else { None };
    let told = laid.told(to, wants.thick);
    let mut stands = |outline: Path, lie: &[Carry], name: String| {
        let places: Option<Vec<Frame>> = lie.iter().map(|by| by.of(&frame, &frame)).collect();
        let within = |f: &Frame| matches!(f, Frame::Plane { origin: o, .. } if [o.x, o.y, o.z].iter().all(|n| n.abs() <= EXTENT));
        let places = places.filter(|all| all.iter().all(within)).ok_or(OUTSIDE)?;
        let drawn = add(cx, cx.style.pen, cx.nib(), outline);
        let Edit::Add { id, .. } = &drawn else { return Err(OUTSIDE) };
        let mut def = part(cx, (sheet, frame), id.clone(), Vec::new(), How::Depth(wants.thick));
        def.name = name;
        // A tread half way up is of the level the stair starts on, not of one that it passes.
        def.about = About { role: Some(Role::Stair), level: from.map(Level::id), ..def.about };
        def.places = places.into();
        let mut edits = vec![drawn];
        edits.extend(edit(cx, def));
        Ok(edits)
    };
    let name = name.unwrap_or_else(|| "Stair".into());
    let landing = laid.landing.map(|(_, outline, lie)| (outline, lie, format!("{name} landing")));
    let mut edits = stands(laid.first, &laid.lie, name)?;
    if let Some((outline, lie, name)) = landing {
        edits.extend(stands(outline, &[lie], name)?);
    }
    Ok((edits, told))
}

/// `{"from": ref, "to": ref}`: straight from the middle of its foot towards the other point, with `"landing"` turned half way up,
/// or with `"degrees"` round the first point, its foot reaching out to the other. `"levels": [name, name]` or `"storey": mm` say how high
/// it climbs.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let curves = crate::call::curves(cx);
        let place = |key: &'static str| {
            curves.resolve(&f.req(key)?, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key))
        };
        let (degrees, going) = (f.opt::<f64>("degrees")?, f.opt::<f64>("going")?);
        if degrees.is_some() && going.is_some() {
            return Err(Error::new("round a point `degrees` tell how deep the steps are: leave out `going`"));
        }
        let (landing, step, gap) = (f.opt::<f64>("landing")?, f.opt::<f64>("landing_step")?, f.opt::<f64>("gap")?);
        let way = match (degrees, landing) {
            (Some(_), Some(_)) => return Err(Error::new("give `degrees` or `landing`, one of the two")),
            (_, None) if step.is_some() || gap.is_some() => {
                return Err(Error::new("give `landing`: which way the stair goes on from it"));
            }
            (None, None) => Way::Straight,
            (Some(all), None) => Way::Round(Some(all)),
            (None, Some(turn)) if turn.abs() == 90.0 || turn.abs() == 180.0 => {
                let turn = Turn { left: turn > 0.0, back: turn.abs() == 180.0 };
                Way::Landed(Landed { on: On::Turned(turn), step, gap: gap.unwrap_or(GAP) })
            }
            _ => return Err(Error::new("a landing turns a stair by 90 or 180 degrees, to the right below zero")),
        };
        let wants =
            Wants { way, wide: f.or("wide", WIDE)?, rise: f.or("rise", RISE)?, going, thick: f.or("thick", THICK)? };
        let high = (f.opt::<Vec<String>>("levels")?, f.opt::<f64>("storey")?);
        Ok(([place("from")?, place("to")?], wants, high, f.opt::<String>("name")?))
    };
    let (ends, wants, (levels, storey), name) = read().map_err(|e| e.to_string())?;
    let book = cx.book;
    let levels = match levels {
        Some(_) if storey.is_some() => return Err("give `levels` or `storey`, one of the two".into()),
        Some(names) => {
            let [from, to] = &names[..] else { return Err("`levels` are two names".into()) };
            let [from, to] = [crate::levels::named(book, from)?, crate::levels::named(book, to)?];
            if from.def.height >= to.def.height {
                return Err(format!("{} does not lie over {}: name the lower one first", to.def.name, from.def.name));
            }
            [Some(from), Some(to)]
        }
        None => next(book, plane(&figure(cx)?.1)?),
    };
    let (edits, told) = made(cx, ends, levels, storey, (&wants, name))?;
    cx.notes.extend(told);
    Ok(edits)
}

const WIDE: f64 = 1000.0;
const RISE: f64 = 175.0;
const THICK: f64 = 40.0;
/// What lies between two flights that go beside each other: room for a hand on the rail.
const GAP: f64 = 100.0;

pub(crate) fn tool() -> Box<dyn Tool> {
    let numbers = [Some(WIDE), Some(RISE), None, Some(THICK)];
    hand(Stair { from: None, to: None, way: 0, numbers, landing: [None, Some(GAP)], storey: Some(2800.0) })
}

/// The ways of the hand tool, by their number.
const WAYS: [&str; 3] = ["Straight", "Round", "Landing"];
const ROUND: usize = 1;
const LANDING: usize = 2;

/// Where it starts, then which way it goes, and with a landing where it goes on; or the middle it goes round, then where its first
/// step reaches.
struct Stair {
    from: Option<Point2>,
    /// Which way it goes, once that is picked and it waits for where it goes on.
    to: Option<Point2>,
    way: usize,
    /// How wide, how high about a step is, how deep one is or how far round it all goes, and how thick.
    numbers: [Option<f64>; 4],
    /// Which step is the landing, and how far apart two flights lie.
    landing: [Option<f64>; 2],
    /// How high it climbs where no level lies over it.
    storey: Option<f64>,
}

impl Stair {
    /// `on` is where it goes on from its landing.
    fn wants(&self, on: Point2) -> Option<Wants> {
        let [wide, rise, third, thick] = self.numbers;
        let (way, going) = match self.way {
            ROUND => (Way::Round(third), None),
            LANDING => {
                let [step, gap] = self.landing;
                (Way::Landed(Landed { on: On::Towards(on), step, gap: gap? }), third)
            }
            _ => (Way::Straight, third),
        };
        Some(Wants { way, wide: wide?, rise: rise?, going, thick: thick? })
    }

    /// The levels it joins, and how high it climbs where there is none over it.
    fn climbs<'a>(&self, book: &'a Book, frame: &Frame) -> Result<([Option<&'a Level>; 2], Option<f64>), &'static str> {
        let levels = next(book, plane(frame)?);
        Ok((levels, if levels[1].is_some() { None } else { self.storey }))
    }

    /// The outline of every tread as the plan shows it.
    fn drawn(&self, ends: [Point2; 2], on: Point2, cx: &Cx) -> Result<Vec<[Point2; 2]>, &'static str> {
        let frame = figure(cx)?.1;
        let ([_, to], storey) = self.climbs(cx.book, &frame)?;
        let high = storey.or(to.map(|l| l.def.height - plane(&frame).unwrap_or_default())).ok_or(NO_HEIGHT)?;
        let laid = treads(ends, 0.0, high, &self.wants(on).ok_or(NUMBERS)?)?;
        let sides = |path: &Path| path.curves().iter().map(|c| [c.at(0.0), c.at(1.0)]).collect::<Vec<_>>();
        let tread = sides(&laid.first);
        let landing = laid.landing.iter().flat_map(|(_, outline, _)| sides(outline));
        Ok(laid
            .lie
            .iter()
            .flat_map(|by| tread.iter().map(|side| side.map(|p| by.motion.point(p))))
            .chain(landing)
            .collect())
    }
}

impl Steps for Stair {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.to.is_some() { Takes::Side } else { Takes::Place(self.from) }
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Some(from) = self.from else {
            self.from = take.then_some(at);
            return shown(mark, None);
        };
        let to = self.to.unwrap_or(at);
        if !take {
            let segs = self.drawn([from, to], at, cx).unwrap_or_else(|_| vec![[from, at]]);
            return shown(mark, [Drawn { geom: Geom::Lines { segs, width: cx.units_per_px }, colour: GUIDE }]);
        }
        if self.way == LANDING && self.to.is_none() {
            if from.distance(to) <= TOL.mm() {
                return Outcome::refusal(NO_WAY);
            }
            self.to = Some(to);
            return shown(mark, None);
        }
        let make = |cx: &mut Cx| {
            let (levels, storey) = self.climbs(cx.book, &figure(cx)?.1)?;
            made(cx, [from, to], levels, storey, (&self.wants(at).ok_or(NUMBERS)?, None))
        };
        match make(cx) {
            Ok((edits, told)) => {
                self.forget();
                Outcome::commit(edits).saying(format!("{}: {IN_3D}", told.join("; ")))
            }
            Err(why) => Outcome::refusal(why),
        }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let typed: Vec<Option<f64>> = json::from_str(text).unwrap_or_default();
                let at = |k: usize| typed.get(k).copied().flatten();
                self.numbers = [0, 1, 2, 3].map(at);
                let more = if self.way == LANDING {
                    self.landing = [at(4), at(5)];
                    6
                } else {
                    4
                };
                self.storey = at(more).or(self.storey);
            }
            Act::Cycle => {
                self.way = (self.way + 1) % WAYS.len();
                self.to = None;
                self.numbers[2] = None;
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn forget(&mut self) {
        (self.from, self.to) = (None, None);
    }

    fn back(&mut self) {
        if self.to.take().is_none() {
            self.from = None;
        }
    }

    fn begun(&self) -> bool {
        self.from.is_some()
    }

    fn locks(&self) -> bool {
        self.from.is_some() && self.to.is_none()
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.way, WAYS.len()]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match (on_figure(at), self.from.is_some(), self.way) {
            (false, ..) => NO_FIGURE,
            _ if self.to.is_some() => "Pick where it goes on from its landing: to a side, or back · Esc cancels",
            (_, false, ROUND) => "Pick the middle it goes round, then where its first step reaches",
            (_, true, ROUND) => "Pick where its first step reaches · Esc cancels",
            (_, false, _) => "Pick the middle of its foot, then which way it goes",
            (_, true, _) => "Pick which way it goes · Esc cancels",
        };
        let [wide, rise, third, thick] = self.numbers;
        let talk = Talk::new(wants).number(&["wide"], "Width", Number::length(wide)).number(
            &["rise"],
            "Rise",
            Number::length(rise),
        );
        let talk = if self.way == ROUND {
            talk.number(&["degrees"], "Degrees", Number::angle(third))
        } else {
            talk.number(&["going"], "Going", Number::length(third))
        };
        let talk = talk.number(&["thick"], "Thickness", Number::length(thick));
        let talk = if self.way == LANDING {
            let [step, gap] = self.landing;
            talk.number(&["landing_step"], "At step", Number::count(step, 2)).number(
                &["gap"],
                "Gap",
                Number::length(gap),
            )
        } else {
            talk
        };
        let frame = at.book.sheet(at.sheet).map(|s| &s.head.anchor);
        let over = matches!(frame, Some(Anchor::View { frame, .. }) if plane(frame).is_ok_and(|z| next(at.book, z)[1].is_some()));
        let talk = if over { talk } else { talk.number(&["storey"], "Height", Number::length(self.storey)) };
        talk.way(&["landing"], "Way", self.way, &WAYS)
    }
}
