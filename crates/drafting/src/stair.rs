//! Stair by two picks and by call (OC15c): from one level up to another, straight or round a point. The height tells how many
//! steps there are; the last one is the floor it leads to. Its treads are one part in many places, so a list counts them, and
//! `levels/stairs.rs` lays them anew when a level moves.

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
    "A stair, straight or round a point.",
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

/// How many steps of about `rise` climb so high; two at least, so that there is a tread.
pub(crate) fn steps(high: f64, rise: f64) -> f64 {
    (high / rise).round().max(2.0)
}

/// What a stair is asked to be.
#[derive(Clone, Copy)]
struct Wants {
    /// Round the first point, by so many degrees from its first step to the floor it leads to, where they are said.
    round: Option<Option<f64>>,
    wide: f64,
    rise: f64,
    going: Option<f64>,
    thick: f64,
}

/// The treads of a stair, on the plane of the figure: the first one's outline, and how each lies to it.
struct Treads {
    first: Path,
    lie: Vec<Carry>,
    rise: f64,
    going: f64,
    /// How far each turns from the one before, in degrees.
    turn: f64,
}

/// The treads from `foot`, over the figure's plane, up by `high`.
fn treads([base, target]: [Point2; 2], foot: f64, high: f64, wants: &Wants) -> Result<Treads, &'static str> {
    let Wants { round, wide, rise: wanted, going, thick } = *wants;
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
    let turn = match round {
        None => 0.0,
        Some(Some(all)) => all / last,
        Some(None) => (going / middle).to_degrees(),
    };
    let (first, going) = if round.is_none() {
        let across = way.perp() * (wide / 2.0);
        let far = base + way * going;
        (corners([base - across, far - across, far + across, base + across]), going)
    } else {
        if !(turn.abs() > 0.0 && turn.abs() < 180.0) {
            return Err(TURN);
        }
        let next = angle::rotate(way, angle::direction(turn).ok_or(TURN)?);
        (wedge(base, [way, next], [(radius - wide).max(0.0), radius], turn > 0.0), middle * turn.abs().to_radians())
    };
    let lie = |k: u32| {
        let on = f64::from(k);
        let motion = match round {
            None => Motion::moved(way * (going * on)),
            Some(_) => Motion::turned(base, angle::direction(turn * on)?),
        };
        Some(Carry { motion, rise: foot + rise * (on + 1.0) - thick })
    };
    let lie = (0..last as u32).map(lie).collect::<Option<_>>().ok_or(TURN)?;
    let (from, spans) = first;
    let first = Path::new(from, &spans, TOL).map_err(|_| OUTSIDE)?;
    Ok(Treads { first, lie, rise, going, turn })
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
        let mut all = vec![format!(
            "{} steps of {} mm, each {} mm deep; the last one is {floor}",
            self.lie.len() + 1,
            rise,
            going,
        )];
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
    let places: Option<Vec<Frame>> = laid.lie.iter().map(|by| by.of(&frame, &frame)).collect();
    let places = places.ok_or(OUTSIDE)?;
    let within =
        |f: &Frame| matches!(f, Frame::Plane { origin: o, .. } if [o.x, o.y, o.z].iter().all(|n| n.abs() <= EXTENT));
    if !places.iter().all(within) {
        return Err(OUTSIDE);
    }
    let drawn = add(cx, cx.style.pen, cx.nib(), laid.first);
    let Edit::Add { id, .. } = &drawn else { return Err(OUTSIDE) };
    let mut def = part(cx, (sheet, frame), id.clone(), Vec::new(), How::Depth(wants.thick));
    def.name = name.unwrap_or_else(|| "Stair".into());
    // A tread half way up is of the level the stair starts on, not of one that it passes.
    def.about = About { role: Some(Role::Stair), level: from.map(Level::id), ..def.about };
    def.places = places.into();
    let mut edits = vec![drawn];
    edits.extend(edit(cx, def));
    Ok((edits, told))
}

/// `{"from": ref, "to": ref}`: straight from the middle of its foot towards the other point, or with `"degrees"` round the first
/// point, its foot reaching out to the other. `"levels": [name, name]` or `"storey": mm` say how high it climbs.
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
        let wants = Wants {
            round: degrees.map(Some),
            wide: f.or("wide", WIDE)?,
            rise: f.or("rise", RISE)?,
            going,
            thick: f.or("thick", THICK)?,
        };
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

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Stair { from: None, round: false, numbers: [Some(WIDE), Some(RISE), None, Some(THICK)], storey: Some(2800.0) })
}

/// Where it starts, then which way it goes; or the middle it goes round, then where its first step reaches.
struct Stair {
    from: Option<Point2>,
    round: bool,
    /// How wide, how high about a step is, how deep one is or how far round it all goes, and how thick.
    numbers: [Option<f64>; 4],
    /// How high it climbs where no level lies over it.
    storey: Option<f64>,
}

impl Stair {
    fn wants(&self) -> Option<Wants> {
        let [wide, rise, third, thick] = self.numbers;
        let (round, going) = if self.round { (Some(third), None) } else { (None, third) };
        Some(Wants { round, wide: wide?, rise: rise?, going, thick: thick? })
    }

    /// The levels it joins, and how high it climbs where there is none over it.
    fn climbs<'a>(&self, book: &'a Book, frame: &Frame) -> Result<([Option<&'a Level>; 2], Option<f64>), &'static str> {
        let levels = next(book, plane(frame)?);
        Ok((levels, if levels[1].is_some() { None } else { self.storey }))
    }

    /// The outline of every tread as the plan shows it.
    fn drawn(&self, ends: [Point2; 2], cx: &Cx) -> Result<Vec<[Point2; 2]>, &'static str> {
        let frame = figure(cx)?.1;
        let ([_, to], storey) = self.climbs(cx.book, &frame)?;
        let high = storey.or(to.map(|l| l.def.height - plane(&frame).unwrap_or_default())).ok_or(NO_HEIGHT)?;
        let laid = treads(ends, 0.0, high, &self.wants().ok_or(NUMBERS)?)?;
        let sides: Vec<[Point2; 2]> = laid.first.curves().iter().map(|c| [c.at(0.0), c.at(1.0)]).collect();
        Ok(laid.lie.iter().flat_map(|by| sides.iter().map(|side| side.map(|p| by.motion.point(p)))).collect())
    }
}

impl Steps for Stair {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(self.from)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Some(from) = self.from else {
            self.from = take.then_some(at);
            return shown(mark, None);
        };
        if !take {
            let segs = self.drawn([from, at], cx).unwrap_or_else(|_| vec![[from, at]]);
            return shown(mark, [Drawn { geom: Geom::Lines { segs, width: cx.units_per_px }, colour: GUIDE }]);
        }
        let make = |cx: &mut Cx| {
            let (levels, storey) = self.climbs(cx.book, &figure(cx)?.1)?;
            made(cx, [from, at], levels, storey, (&self.wants().ok_or(NUMBERS)?, None))
        };
        match make(cx) {
            Ok((edits, told)) => {
                self.from = None;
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
                self.storey = at(4).or(self.storey);
            }
            Act::Cycle => {
                self.round = !self.round;
                self.numbers[2] = None;
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn forget(&mut self) {
        self.from = None;
    }

    fn begun(&self) -> bool {
        self.from.is_some()
    }

    fn locks(&self) -> bool {
        self.from.is_some()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.round), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match (on_figure(at), self.from.is_some(), self.round) {
            (false, ..) => NO_FIGURE,
            (_, false, false) => "Pick the middle of its foot, then which way it goes",
            (_, true, false) => "Pick which way it goes · Esc cancels",
            (_, false, true) => "Pick the middle it goes round, then where its first step reaches",
            (_, true, true) => "Pick where its first step reaches · Esc cancels",
        };
        let [wide, rise, third, thick] = self.numbers;
        let talk = Talk::new(wants).number(&["wide"], "Width", Number::length(wide)).number(
            &["rise"],
            "Rise",
            Number::length(rise),
        );
        let talk = if self.round {
            talk.number(&["degrees"], "Degrees", Number::angle(third))
        } else {
            talk.number(&["going"], "Going", Number::length(third))
        };
        let talk = talk.number(&["thick"], "Thickness", Number::length(thick));
        let frame = at.book.sheet(at.sheet).map(|s| &s.head.anchor);
        let over = matches!(frame, Some(Anchor::View { frame, .. }) if plane(frame).is_ok_and(|z| next(at.book, z)[1].is_some()));
        let talk = if over { talk } else { talk.number(&["storey"], "Height", Number::length(self.storey)) };
        talk.way(&[], "Way", usize::from(self.round), &["Straight", "Round"])
    }
}
