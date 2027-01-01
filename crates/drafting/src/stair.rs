//! Stair by picks and by call (OC15c): from one level up to another, straight, round a point, or in two flights with a landing
//! or winders between them (`corner.rs`). The height tells how many steps there are; the last one is the floor it leads to. Its treads are one part in many places, so
//! a list counts them; a landing or a winder takes the place of one of them and is a part of its own. `levels/stairs.rs` lays them anew
//! when a level moves. The floor it leads to gets its opening in the same step (`well.rs`).

mod corner;
pub(crate) mod well;

use crate::Command;
use crate::extrude::{IN_3D, NO_FIGURE, edit, figure, lifted, on_figure, part};
use crate::fields;
use crate::refs::TOL;
use crate::sizes::Carry;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::tool::add;
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::group;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::level::Level;
use ludwig_book::model::{Anchor, Book, How, ItemId, Part, Sheet};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_book::part::{By, Definition, With};
use ludwig_book::pen::{Dash, Pen};
use ludwig_math::angle;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::EXTENT;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use ludwig_ops::table::ludwig;
use ludwig_plane::path::{Path, Span};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, Outcome, Status, Tool};

use corner::{Corner, Laid, On, Steps as Between, Turn};
use well::{Floors, PAST, Step, outline};

pub(crate) const COMMAND: Command = Command::new(
    "A stair: straight, round a point, or turning a corner.",
    Entry::tool(&ludwig::STAIR, tool, Call::new(call, r#"{"from":[0,0],"to":[1000,0],"storey":2800}"#)),
    &[
        fields::FROM,
        fields::TO,
        (
            "levels",
            r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":2,"maxItems":2,"description":"The names of the level it starts on and of the one it leads to. Omit for the figure's own plane and the next level over it."}"#,
        ),
        fields::STOREY,
        fields::WIDE,
        fields::RISE,
        (
            "going",
            r#"{"type":"number","exclusiveMinimum":0,"description":"How deep each step of a straight one is, in mm. Omit it for what walks well with the height of the steps."}"#,
        ),
        fields::DEGREES,
        (
            "turn",
            r#"{"type":"integer","enum":[90,-90,180,-180],"description":"Two flights with a landing between them: the upper one goes on turned so far, above zero to the left."}"#,
        ),
        (
            "winders",
            r#"{"type":"integer","minimum":2,"description":"With turn: so many steps go round the corner in place of a landing. About 3 walk well round a quarter, 6 round a half, where it is 1000 wide."}"#,
        ),
        (
            "turn_step",
            r#"{"type":"integer","minimum":2,"description":"Which step the landing or the first winder is: the middle when left out."}"#,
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
    Turned(Corner),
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
    corner: Option<Turning>,
    rise: f64,
    going: f64,
    /// How far each turns from the one before, in degrees.
    turn: f64,
}

/// The steps between two flights: which one is the first, the outline of each and how it lies, and how deep winders are where
/// one walks.
struct Turning {
    first: u32,
    steps: Vec<(Path, Carry)>,
    going: Option<f64>,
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
        Way::Straight | Way::Turned(_) => 0.0,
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
        let across = way.perp() * (wide / 2.0);
        let far = base + way * going;
        (corners([base - across, far - across, far + across, base + across]), going)
    };
    let corner = match course {
        Way::Turned(corner) => Some(corner.laid((base, way), wide, going, count)?),
        _ => None,
    };
    let at = |step: u32, motion: Motion| Carry { motion, rise: foot + rise * f64::from(step) - thick };
    let lie = |step: u32| {
        let on = f64::from(step - 1);
        let motion = match (course, &corner) {
            (Way::Round(_), _) => Motion::turned(base, angle::direction(turn * on)?),
            (_, Some(corner)) if step >= corner.over() => corner.upper(f64::from(step - corner.over()) * going)?,
            _ => Motion::moved(way * (going * on)),
        };
        Some(at(step, motion))
    };
    let turns = |step: &u32| corner.as_ref().is_some_and(|c| (c.first..c.over()).contains(step));
    let lie = (1..count as u32).filter(|step| !turns(step)).map(lie).collect::<Option<_>>().ok_or(TURN)?;
    let path = |(from, spans): Ring| Path::new(from, &spans, TOL).map_err(|_| OUTSIDE);
    let turning = |Laid { first, steps, going, .. }: Laid| {
        let own = (first..).zip(steps).map(|(step, ring)| Ok((path(ring)?, at(step, Motion::moved(Vec2::ZERO)))));
        Ok(Turning { first, going, steps: own.collect::<Result<_, &'static str>>()? })
    };
    let corner = corner.map(turning).transpose()?;
    Ok(Treads { first: path(first)?, lie, corner, rise, going, turn })
}

type Ring = (Point2, Vec<Span>);

fn corners(all: impl IntoIterator<Item = Point2>) -> Ring {
    let mut all = all.into_iter();
    let from = all.next().unwrap_or(Point2::ORIGIN);
    (from, all.chain([from]).map(|to| Span::Line { to }).collect())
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

/// The line of the opening on the figure, and the solid that is taken out of the floor: past both of its faces.
fn opening(
    cx: &mut Cx,
    (sheet, frame): (&Sheet, Frame),
    path: Path,
    [under, top]: [f64; 2],
) -> Result<(Edit, Definition), &'static str> {
    let Frame::Plane { origin, u, v } = frame else { return Err(NOT_FLAT) };
    let stands = Frame::Plane { origin: origin + u.cross(v) * (under - PAST), u, v };
    let pen = Pen { dash: Dash::Dashed, ..cx.style.pen };
    let drawn = add(cx, pen, cx.nib(), path);
    let Edit::Add { id, .. } = &drawn else { return Err(OUTSIDE) };
    let def = part(cx, (sheet, frame), id.clone(), Vec::new(), How::Depth(top - under + 2.0 * PAST));
    Ok((drawn, Definition { places: vec![stands].into(), ..def }))
}

impl Treads {
    /// Its steps from the lowest up, where they lie on the figure; `up` is what their tops are higher than their planes over it.
    fn steps(&self, up: f64) -> Vec<Step> {
        let of = |outline: &Path, by: &Carry, corner: bool| {
            Some(Step { outline: by.motion.path(outline, TOL).ok()?, top: by.rise + up, corner })
        };
        let flights = self.lie.iter().filter_map(|by| of(&self.first, by, false));
        let corner = self.corner.iter().flat_map(|c| &c.steps).filter_map(|(outline, by)| of(outline, by, true));
        let mut all: Vec<Step> = flights.chain(corner).collect();
        sort_by(&mut all, |a, b| a.top.total_cmp(&b.top));
        all
    }

    /// What it is, and what does not walk well: told, as a ladder or a garden's steps may be meant.
    fn told(&self, to: Option<&Level>, thick: f64) -> Vec<String> {
        let whole = |n: f64| n.round() as i64;
        let (rise, going) = (whole(self.rise), whole(self.going));
        let floor = to.map_or("the floor".into(), |l| l.def.name.clone());
        let own = self.corner.as_ref().map_or(0, |c| c.steps.len());
        let corner = self.corner.as_ref().map_or(String::new(), |c| match c.going {
            None => format!(", step {} a landing", c.first),
            Some(_) => format!(", steps {} to {} round the corner", c.first, c.first as usize + own - 1),
        });
        let count = self.lie.len() + 1 + own;
        let mut all =
            vec![format!("{count} steps of {rise} mm, each {going} mm deep{corner}; the last one is {floor}")];
        if !(EASY[0]..=EASY[1]).contains(&rise) {
            let how = if rise > EASY[1] { "high" } else { "low" };
            all.push(format!("a step of {rise} mm is {how}: {} to {} walk well", EASY[0], EASY[1]));
        }
        let walk = whole(2.0 * self.rise + self.going);
        if !(EVEN[0]..=EVEN[1]).contains(&walk) {
            all.push(format!("two steps up and one along are {walk} mm: about {WALK} walks well"));
        }
        if let Some(deep) = self.corner.as_ref().and_then(|c| c.going) {
            let walk = whole(2.0 * self.rise + deep);
            if !(EVEN[0]..=EVEN[1]).contains(&walk) {
                let how = if walk < EVEN[0] { "narrow" } else { "deep" };
                let well = WALK - whole(2.0 * self.rise);
                all.push(format!(
                    "a step round the corner is {how}, {} mm where one walks: about {well} walks well",
                    whole(deep)
                ));
            }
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

/// The edits that make it, and what is said of it. Where no level is named that it starts on, it starts so `high` over the figure.
fn made(
    cx: &mut Cx,
    ends: [Point2; 2],
    [from, to]: [Option<&Level>; 2],
    (high, storey): (f64, Option<f64>),
    (wants, name): (&Wants, Option<String>),
) -> Result<(Vec<Edit>, Vec<String>), &'static str> {
    let (sheet, frame) = figure(cx)?;
    let zero = plane(&frame)?;
    let foot = from.map_or(zero + high, |l| l.def.height);
    let high = storey.or(to.map(|l| l.def.height - foot)).ok_or(NO_HEIGHT)?;
    let laid = treads(ends, foot - zero, high, wants)?;
    let up = laid.steps(zero + wants.thick);
    let floors = Floors::over(cx, frame, foot + high, &up);
    let well = floors.ends().and_then(|ends| Some((outline(&up, ends[0])?, ends)));
    let goes_to = to.map(Level::id);
    let to = if storey.is_none() { to } else { None };
    let mut told = laid.told(to, wants.thick);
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
        let high = lie.first().and_then(|by| lifted(sheet, id, by.rise));
        let mut edits = vec![drawn];
        edits.extend(edit(cx, def).into_iter().chain(high));
        Ok(edits)
    };
    let name = name.unwrap_or_else(|| "Stair".into());
    let called = name.clone();
    let corner = laid.corner.map_or(Vec::new(), |c| {
        let called =
            |k: usize| if c.going.is_none() { format!("{name} landing") } else { format!("{name} winder {k}") };
        (1..).zip(c.steps).map(|(k, (outline, lie))| (outline, lie, called(k))).collect()
    });
    let mut edits = stands(laid.first, &laid.lie, name)?;
    for (outline, lie, name) in corner {
        edits.extend(stands(outline, &[lie], name)?);
    }
    if let Some((path, [under, top])) = well {
        let (drawn, def) = opening(cx, (sheet, frame), path, [under - zero, top - zero])?;
        // Its line lies on the floor, where one sees it.
        let high = lifted(sheet, &def.outline, top - zero);
        let about = About { role: Some(Role::Opening), level: goes_to, ..def.about.clone() };
        let made = edit(cx, Definition { name: format!("{called} opening"), about, ..def });
        let tool = made.iter().find_map(|e| if let Edit::AddPart { id, .. } = e { Some(id.clone()) } else { None });
        edits.push(drawn);
        edits.extend(made.into_iter().chain(high));
        for (floor, _) in &floors.cut {
            let mut def = floor.def.clone();
            def.with.extend(tool.iter().map(|part| With { by: By::Cut, part: part.clone(), kept: false }));
            edits.push(Edit::SetPart { id: floor.id(), def });
            told.push(format!("{} gets its opening", floor.def.name));
        }
    }
    let whole = |p: &&Part| format!("{} stays whole: it is locked, or stands in several places alike", p.def.name);
    told.extend(floors.kept.iter().map(whole));
    // The flights, what lies between them and the opening over them are one thing.
    let drawn: Vec<ItemId> =
        edits.iter().filter_map(|e| if let Edit::Add { id, .. } = e { Some(id.clone()) } else { None }).collect();
    if let [first, _, ..] = &drawn[..] {
        edits.extend(drawn.iter().map(|id| group::named(&sheet.id(), id.clone(), &first.0)));
    }
    Ok((edits, told))
}

/// `{"from": ref, "to": ref}`: straight from the middle of its foot towards the other point, with `"turn"` in two flights,
/// or with `"degrees"` round the first point, its foot reaching out to the other. `"levels": [name, name]` or `"storey": mm` say how high
/// it climbs.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let curves = crate::refs::curves(cx);
        let place = |key: &'static str| {
            curves.resolve(&f.req(key)?, TOL).ok_or_else(|| Error::new("reference does not resolve").in_field(key))
        };
        let (degrees, going) = (f.opt::<f64>("degrees")?, f.opt::<f64>("going")?);
        if degrees.is_some() && going.is_some() {
            return Err(Error::new("round a point `degrees` tell how deep the steps are: leave out `going`"));
        }
        let (turn, winders) = (f.opt::<f64>("turn")?, f.opt::<f64>("winders")?);
        let (first, gap) = (f.opt::<f64>("turn_step")?, f.opt::<f64>("gap")?);
        let way = match (degrees, turn) {
            (Some(_), Some(_)) => return Err(Error::new("give `degrees` or `turn`, one of the two")),
            (_, None) if [winders, first, gap].iter().any(Option::is_some) => {
                return Err(Error::new("give `turn`: which way the stair goes on from its corner"));
            }
            (None, None) => Way::Straight,
            (Some(all), None) => Way::Round(Some(all)),
            (None, Some(turn)) if turn.abs() == 90.0 || turn.abs() == 180.0 => {
                let on = On::Turned(Turn { left: turn > 0.0, back: turn.abs() == 180.0 });
                let steps = winders.map_or(Between::Landing, |n| Between::Winders(Some(n)));
                Way::Turned(Corner { on, steps, first, gap: gap.unwrap_or(GAP) })
            }
            _ => return Err(Error::new("a stair turns by 90 or 180 degrees, to the right below zero")),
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
    let (edits, told) = made(cx, ends, levels, (0.0, storey), (&wants, name))?;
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
    hand(Stair {
        from: None,
        high: 0.0,
        to: None,
        way: 0,
        numbers,
        corner: [None, Some(GAP), None],
        storey: Some(2800.0),
    })
}

/// The ways of the hand tool, by their number.
const WAYS: [&str; 4] = ["Straight", "Round", "Landing", "Winders"];
const ROUND: usize = 1;
const LANDING: usize = 2;
const WINDERS: usize = 3;

/// Where it starts, then which way it goes, and with a corner where it goes on; or the middle it goes round, then where its first
/// step reaches.
struct Stair {
    from: Option<Point2>,
    /// How high over the figure that is, picked in 3D on what stands there.
    high: f64,
    /// Which way it goes, once that is picked and it waits for where it goes on.
    to: Option<Point2>,
    way: usize,
    /// How wide, how high about a step is, how deep one is or how far round it all goes, and how thick.
    numbers: [Option<f64>; 4],
    /// Which step its corner starts with, how far apart two flights lie, and how many winders there are.
    corner: [Option<f64>; 3],
    /// How high it climbs where no level lies over it.
    storey: Option<f64>,
}

impl Stair {
    /// `on` is where it goes on from its corner.
    fn wants(&self, on: Point2) -> Option<Wants> {
        let [wide, rise, third, thick] = self.numbers;
        let (way, going) = match self.way {
            ROUND => (Way::Round(third), None),
            LANDING | WINDERS => {
                let [first, gap, winders] = self.corner;
                let steps = if self.way == LANDING { Between::Landing } else { Between::Winders(winders) };
                (Way::Turned(Corner { on: On::Towards(on), steps, first, gap: gap? }), third)
            }
            _ => (Way::Straight, third),
        };
        Some(Wants { way, wide: wide?, rise: rise?, going, thick: thick? })
    }

    /// The levels it joins, and how high it climbs where there is none over it.
    fn climbs<'a>(&self, book: &'a Book, frame: &Frame) -> Result<([Option<&'a Level>; 2], Option<f64>), &'static str> {
        let levels = next(book, plane(frame)? + self.high);
        Ok((levels, if levels[1].is_some() { None } else { self.storey }))
    }

    /// The outline of every tread as the plan shows it.
    fn drawn(&self, ends: [Point2; 2], on: Point2, cx: &Cx) -> Result<Vec<[Point2; 2]>, &'static str> {
        let frame = figure(cx)?.1;
        let ([_, to], storey) = self.climbs(cx.book, &frame)?;
        let high =
            storey.or(to.map(|l| l.def.height - plane(&frame).unwrap_or_default() - self.high)).ok_or(NO_HEIGHT)?;
        let laid = treads(ends, 0.0, high, &self.wants(on).ok_or(NUMBERS)?)?;
        let sides = |path: &Path| path.curves().iter().map(|c| [c.at(0.0), c.at(1.0)]).collect::<Vec<_>>();
        let tread = sides(&laid.first);
        let corner = laid.corner.iter().flat_map(|c| &c.steps).flat_map(|(outline, _)| sides(outline));
        Ok(laid
            .lie
            .iter()
            .flat_map(|by| tread.iter().map(|side| side.map(|p| by.motion.point(p))))
            .chain(corner)
            .collect())
    }
}

impl Steps for Stair {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.to.is_some() { Takes::Side } else { Takes::Place(self.from) }
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Some(from) = self.from else {
            (self.from, self.high) = (take.then_some(at), cx.high.unwrap_or_default());
            return shown(mark, None);
        };
        let to = self.to.unwrap_or(at);
        if !take {
            let segs = self.drawn([from, to], at, cx).unwrap_or_else(|_| vec![[from, at]]);
            return shown(mark, [Drawn { geom: Geom::Lines { segs, width: cx.units_per_px }, colour: GUIDE }]);
        }
        if self.way >= LANDING && self.to.is_none() {
            if from.distance(to) <= TOL.mm() {
                return Outcome::refusal(NO_WAY);
            }
            self.to = Some(to);
            return shown(mark, None);
        }
        let high = self.high;
        let make = |cx: &mut Cx| {
            let (levels, storey) = self.climbs(cx.book, &figure(cx)?.1)?;
            made(cx, [from, to], levels, (high, storey), (&self.wants(at).ok_or(NUMBERS)?, None))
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
                let more = match self.way {
                    LANDING => 6,
                    WINDERS => 7,
                    _ => 4,
                };
                if more > 4 {
                    self.corner = [at(4), at(5), if more > 6 { at(6) } else { self.corner[2] }];
                }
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
            _ if self.to.is_some() => "Pick where it goes on from its corner: to a side, or back · Esc cancels",
            (_, false, ROUND) => "Pick the middle it goes round, then where its first step reaches",
            (_, true, ROUND) => "Pick where its first step reaches · Esc cancels",
            (_, false, _) => "Pick the middle of its foot, then which way it goes",
            (_, true, _) => "Pick which way it goes · Esc cancels",
        };
        let [wide, rise, third, thick] = self.numbers;
        let talk = Talk::new(wants).number(&["wide"], "Width", Number::size(wide)).number(
            &["rise"],
            "Rise",
            Number::length(rise),
        );
        let talk = if self.way == ROUND {
            talk.number(&["degrees"], "Degrees", Number::angle(third))
        } else {
            talk.number(&["going"], "Going", Number::length(third))
        };
        let talk = talk.number(&["thick"], "Thickness", Number::size(thick));
        let [first, gap, winders] = self.corner;
        let talk = if self.way >= LANDING {
            talk.number(&["turn_step"], "At step", Number::count(first, 2)).number(&["gap"], "Gap", Number::length(gap))
        } else {
            talk
        };
        let talk = if self.way == WINDERS {
            talk.number(&["winders"], "Steps round", Number::count(winders, 2))
        } else {
            talk
        };
        let frame = at.book.sheet(at.sheet).map(|s| &s.head.anchor);
        let over = matches!(frame, Some(Anchor::View { frame, .. }) if plane(frame).is_ok_and(|z| next(at.book, z)[1].is_some()));
        let talk = if over { talk } else { talk.number(&["storey"], "Height", Number::length(self.storey)) };
        talk.way(&["turn"], "Way", self.way, &WAYS)
    }
}
