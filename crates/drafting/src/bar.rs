//! Bar by two picks and by call (OC15a): a profile drawn up along the straight line between two points in space, such as a
//! strut, a post or a rail: round, a tube, a rectangle or an outline that is drawn. It is an extrusion that stands in a place of its own, square to its line, so the file and
//! the kernel know nothing new. With a bend, a row of points is one bar round its corners, such as a handrail or a pipe. Bars
//! alike that are made together are one part in many places, and a part list counts them.

use crate::Command;
use crate::extrude::{
    IN_3D, NO_FIGURE, NOT_CLOSED, closed, edit, figure, first_outline, hollows, lifted, on_figure, part, stood,
};
use crate::fields;
use crate::refs::TOL;
use crate::solids::line;
use crate::steps::{Found, Heard, Steps, Takes, hand, numbers, shown};
use crate::tool::add;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{Book, How, ItemId, Sheet};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_book::pipe::{Leg, Pipe};
use ludwig_book::{Point3, Vec2, Vec3};
use ludwig_math::interval::Box2;
use ludwig_math::tol::EXTENT;
use ludwig_ops::table::ludwig;
use ludwig_plane::build::rectangle;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, InSpace, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Bars by points: a post, a bent handrail.",
    Entry::tool(&ludwig::BAR, tool, Call::new(call, r#"{"radius":40,"lines":[[[0,0,0],[1000,0,3000]]]}"#)),
    &[
        (
            "lines",
            r#"{"type":"array","minItems":1,"items":{"type":"array","minItems":2,"items":{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":3,"maxItems":3}},"description":"Rows of points in the model, [x,y,z] in mm. A straight bar runs from each point to the next of its row; give all bars of one profile in one call, 1000 at most."}"#,
        ),
        (
            "bend",
            r#"{"type":"number","minimum":0,"description":"Each row of more than two points is then one bar round its corners, bent to this radius in mm, to its middle; 0 leaves them sharp."}"#,
        ),
        fields::RADIUS,
        (
            "rectangle",
            r#"{"type":"array","items":{"type":"number","exclusiveMinimum":0},"minItems":2,"maxItems":2,"description":"Width and depth in mm of a rectangular bar; the depth is upright on one that lies."}"#,
        ),
        (
            "wall",
            r#"{"type":"number","exclusiveMinimum":0,"description":"With `radius`, how thick the wall of a tube is. Omit for a solid bar."}"#,
        ),
        fields::OUTLINE,
        fields::HOLES,
        (
            "up",
            r#"{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3,"description":"The way the profile's top faces, as near as the bar lets it. Omit for upright; on an upright bar, for y."}"#,
        ),
        fields::NAME,
    ],
);

/// The most bars of one call.
const MOST: usize = 1000;

const TWO: &str = "a bar runs between two points at least";
const ONE_PLACE: &str = "two points of a line lie in one place";
const MANY: &str = "one call makes 1000 bars at most";
const OUTSIDE: &str = "a bar leaves model space";
const ALONG: &str = "`up` runs along a bar: name a way across it";
const RADIUS: &str = "a bar's radius is a number above zero";
const WALL: &str = "a tube's wall is above zero and thinner than its radius";
const ONE_OF: &str = "give `outline`, `radius` or `rectangle`, one of the three";
const SIDES: &str = "a bar's width and depth are numbers above zero";
const TIGHT: &str = "the bend is tighter than the bar is thick: give it a larger radius, or 0 for sharp corners";
const NO_ENDS: &str = "a bent bar has two ends: `sweep` carries an outline round a closed path";

/// A profile that Bar draws itself.
#[derive(Clone, Copy)]
enum Section {
    Round(f64),
    /// Its radius and how thick its wall is.
    Tube(f64, f64),
    /// How wide and how deep it is.
    Rectangle([f64; 2]),
}

/// What a bar is drawn up from, with what it takes to draw it first.
struct Profile {
    outline: ItemId,
    holes: Vec<ItemId>,
    /// The middle of its box, which the line goes through.
    middle: Point2,
    /// Half of how wide or how high it is, the lesser of the two.
    half: f64,
    draws: Vec<Edit>,
    /// How high over the figure the lines go that are new.
    high: f64,
}

impl Profile {
    /// Drawn where the first bar starts, as high as that, so the plan shows its foot: a circle, with one in it for a tube, or a rectangle.
    fn made(cx: &mut Cx, frame: Frame, at: Point3, section: Section) -> Result<Self, &'static str> {
        let above = |n: f64| n.is_finite() && n > 0.0;
        let middle = frame.from_world(at).ok_or(OUTSIDE)?;
        let circle = |radius: f64, why| {
            let path = Circle::new(middle, radius, TOL).and_then(|c| Laid::from_circle(c, TOL).map_err(|r| r.why));
            path.map_err(|_| why)
        };
        let (paths, half) = match section {
            Section::Round(radius) | Section::Tube(radius, _) if !above(radius) => return Err(RADIUS),
            Section::Tube(radius, wall) if !(above(wall) && wall < radius) => return Err(WALL),
            Section::Rectangle(sides) if !sides.into_iter().all(above) => return Err(SIDES),
            Section::Round(radius) => (vec![circle(radius, RADIUS)?], radius),
            Section::Tube(radius, wall) => (vec![circle(radius, RADIUS)?, circle(radius - wall, WALL)?], radius),
            Section::Rectangle([wide, deep]) => {
                let to = Vec2::new(wide, deep) * 0.5;
                (vec![rectangle(middle - to, middle + to, TOL).map_err(|_| SIDES)?], 0.5 * wide.min(deep))
            }
        };
        let draws: Vec<Edit> = paths.into_iter().map(|path| add(cx, cx.style.pen, cx.nib(), path)).collect();
        let mut ids = draws.iter().filter_map(|e| if let Edit::Add { id, .. } = e { Some(id.clone()) } else { None });
        let outline = ids.next().ok_or(OUTSIDE)?;
        let holes = ids.collect();
        let high = frame.over(at).ok_or(OUTSIDE)?;
        Ok(Self { outline, holes, middle, half, draws, high })
    }

    /// A closed path of the figure, by the holes named or else those that lie in it.
    fn drawn(book: &Book, sheet: &Sheet, outline: ItemId, named: Option<Vec<ItemId>>) -> Option<Self> {
        let around = sheet.item(&outline).and_then(closed)?;
        let boxes = around.curves().iter().map(|c| c.bbox());
        let whole = Box2::around(boxes.flat_map(|b| [b.min, b.max]))?;
        let half = (whole.max - whole.min) * 0.5;
        let holes = named.unwrap_or_else(|| hollows(book, sheet, &outline, &around));
        Some(Self { outline, holes, middle: whole.min + half, half: half.x.min(half.y), draws: Vec::new(), high: 0.0 })
    }
}

fn unit(v: Vec3) -> Option<Vec3> {
    let long = v.length();
    // A zero below zero would stay in the file.
    let plain = |n: f64| n / long + 0.0;
    (long.is_finite() && long > 0.0).then(|| Vec3::new(plain(v.x), plain(v.y), plain(v.z)))
}

/// The plane at the start of a bar, square to it, its x and y as the profile's; and how long the bar is. The profile's y
/// faces `up` as nearly as it can.
fn stand([from, to]: [Point3; 2], up: Option<Vec3>, middle: Point2) -> Result<(Frame, f64), &'static str> {
    if ![from, to].iter().all(|p| [p.x, p.y, p.z].iter().all(|n| n.abs() <= EXTENT)) {
        return Err(OUTSIDE);
    }
    let way = to - from;
    let long = way.length();
    let along = unit(way).filter(|_| long > TOL.mm()).ok_or(ONE_PLACE)?;
    // An upright bar leaves no way to be upright across it: it stands as the plan shows its profile.
    let stands = Vec3::new(way.x, way.y, 0.0).length() <= TOL.mm();
    let up = up.unwrap_or(if stands { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) });
    let up = unit(up).ok_or(ALONG)?;
    let u = up.cross(along);
    let u = unit(u).filter(|_| u.length() > TOL.mm()).ok_or(ALONG)?;
    let v = unit(along.cross(u)).ok_or(ALONG)?;
    Ok((Frame::Plane { origin: from - u * middle.x - v * middle.y, u, v }, long))
}

/// Which way the profile's top faces at the end of a row. The first leg that does not run along `up` has it as near `up` as lies
/// square to that leg, as a straight bar does; from there each corner turns it no further than it turns the bar.
fn carried(row: &[Point3], up: Option<Vec3>) -> Result<Vec3, &'static str> {
    let legs = row.windows(2).map(|w| unit(w[1] - w[0]).ok_or(ONE_PLACE)).collect::<Result<Vec<_>, _>>()?;
    let way = up.and_then(unit).unwrap_or(Vec3::new(0.0, 0.0, 1.0));
    let square = |along: Vec3, way: Vec3| way - along * along.dot(way);
    let leans = legs.iter().position(|along| square(*along, way).length() > 1e-6);
    let (at, mut top) = match leans {
        Some(at) => (at, square(legs[at], way)),
        None if up.is_some() => return Err(ALONG),
        None => (0, Vec3::new(0.0, 1.0, 0.0)),
    };
    for corner in legs[at..].windows(2) {
        let [a, b] = [corner[0], corner[1]];
        top = top - (a + b) * (top.dot(b) / (1.0 + a.dot(b)));
    }
    // A bar that ends level or on a slope has its place upright, as what is drawn on a plan has.
    let last = legs[legs.len() - 1];
    let top = unit(top).ok_or(ALONG)?;
    let upright = unit(square(last, way)).is_some_and(|straight| (straight - top).length() < 1e-9);
    Ok(if upright { way } else { top })
}

/// One bar round the corners of a row, and where it stands: at the row's start, its z the way the profile's top faces at the end.
/// A bar shows its profile as it is seen from its end, and what goes along a way as it is seen from its start; so the way runs back.
fn bent(row: &[Point3], bend: f64, up: Option<Vec3>) -> Result<(Frame, Pipe), String> {
    let [from, .., to] = *row else { return Err(TWO.into()) };
    for ends in row.windows(2) {
        stand([ends[0], ends[1]], None, Point2::ORIGIN)?;
    }
    if from.distance(to) <= TOL.mm() {
        return Err(NO_ENDS.into());
    }
    let way = |points: &[Point3]| Pipe::through(points, bend).ok_or(TWO);
    // What does not fit is told by the row's own corners.
    way(row)?.way()?;
    let top = carried(row, up)?;
    let (frame, _) = stand([from, from + top], None, Point2::ORIGIN)?;
    let Frame::Plane { u, v, .. } = frame else { return Err(OUTSIDE.into()) };
    let own = |p: &Point3| {
        let [x, y, z] = [u, v, top].map(|axis| (*p - from).dot(axis) + 0.0);
        Point3::new(x, y, z)
    };
    let back: Vec<Point3> = row.iter().rev().map(own).collect();
    Ok((frame, way(&back)?))
}

/// Whether two of one call are one part.
fn alike(a: &How, b: &How) -> bool {
    let one = |a: Point3, b: Point3| a.distance(b) <= TOL.mm();
    match (a, b) {
        (How::Depth(a), How::Depth(b)) => (a - b).abs() <= TOL.mm(),
        (How::Pipe(a), How::Pipe(b)) => {
            let mut legs = a.legs.iter().zip(&b.legs);
            let same = legs.all(|legs| matches!(legs, (Leg::To(a), Leg::To(b)) if one(*a, *b)));
            same && a.legs.len() == b.legs.len() && one(a.from, b.from)
        }
        _ => false,
    }
}

/// The bars of a profile along each row of points, those alike as one part, and what the first and the last are called. With a
/// bend a row is one bar round its corners.
fn bars(
    cx: &mut Cx,
    on: (&Sheet, Frame),
    profile: Profile,
    (lines, bend): (&[Vec<Point3>], Option<f64>),
    up: Option<Vec3>,
    name: Option<String>,
) -> Result<(Vec<Edit>, String), String> {
    if lines.is_empty() || lines.iter().any(|line| line.len() < 2) {
        return Err(TWO.into());
    }
    if lines.iter().map(|line| line.len() - 1).sum::<usize>() > MOST {
        return Err(MANY.into());
    }
    if bend.is_some_and(|bend| bend != 0.0 && bend <= profile.half + TOL.mm()) {
        return Err(TIGHT.into());
    }
    let mut kinds: Vec<(How, Vec<Frame>)> = Vec::new();
    let mut stands = |how: How, frame| match kinds.iter_mut().find(|(one, _)| alike(one, &how)) {
        Some((_, places)) => places.push(frame),
        None => kinds.push((how, vec![frame])),
    };
    for row in lines {
        if let Some(bend) = bend.filter(|_| row.len() > 2) {
            let (frame, way) = bent(row, bend, up)?;
            stands(How::Pipe(way), frame);
            continue;
        }
        for ends in row.windows(2) {
            let (frame, long) = stand([ends[0], ends[1]], up, profile.middle)?;
            stands(How::Depth(long), frame);
        }
    }
    let Profile { outline, holes, draws: mut edits, high, .. } = profile;
    let (many, before) = (kinds.len() > 1, cx.book.parts.len());
    let called = |i: usize| match &name {
        Some(name) if many => format!("{name} {}", i + 1),
        Some(name) => name.clone(),
        None => format!("Part {}", before + i + 1),
    };
    let said = if many { format!("{} to {}", called(0), called(kinds.len() - 1)) } else { called(0) };
    for (i, (how, places)) in kinds.into_iter().enumerate() {
        let mut def = part(cx, on, outline.clone(), holes.clone(), how);
        def.name = called(i);
        def.places = places.into();
        edits.extend(edit(cx, def));
    }
    edits.extend([&outline].into_iter().chain(&holes).filter_map(|line| lifted(on.0, line, high)));
    Ok((edits, said))
}

/// `{"radius": mm, "wall": mm, "lines": [[[x, y, z], ...], ...]}`, or `"rectangle": [mm, mm]` or `"outline": item id` in place of
/// the first two; with `"bend": mm` each row is one bar.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let profile = (f.opt("outline")?, f.opt("holes")?);
        let own = (f.opt("radius")?, f.opt("wall")?, f.opt("rectangle")?);
        Ok::<_, Error>((profile, own, (f.req("lines")?, f.opt("bend")?), f.opt("up")?, f.opt("name")?))
    };
    let (profile, own, (lines, bend), up, name) = read().map_err(|e| e.to_string())?;
    let (outline, named): (Option<String>, Option<Vec<String>>) = profile;
    let (radius, wall, sides): (Option<f64>, Option<f64>, Option<Vec<f64>>) = own;
    let section = match (radius, wall, sides.as_deref()) {
        (Some(_), _, Some(_)) => return Err(ONE_OF.into()),
        (None, Some(_), _) => return Err("`wall` is a tube's: it goes with `radius`".into()),
        (Some(radius), None, None) => Some(Section::Round(radius)),
        (Some(radius), Some(wall), None) => Some(Section::Tube(radius, wall)),
        (None, None, Some(&[wide, deep])) => Some(Section::Rectangle([wide, deep])),
        (None, None, Some(_)) => return Err(SIDES.into()),
        (None, None, None) => None,
    };
    let lines: Vec<Vec<Point3>> = lines;
    let (sheet, frame) = figure(cx)?;
    let profile = match (outline, section) {
        (None, Some(_)) if named.is_some() => return Err("`holes` go with `outline`; a tube has `wall`".into()),
        (Some(id), None) => {
            let named = named.map(|ids| ids.into_iter().map(ItemId).collect());
            Profile::drawn(cx.book, sheet, ItemId(id.clone()), named)
                .ok_or_else(|| format!("{id} is no closed path here"))?
        }
        (None, Some(section)) => {
            let first = lines.first().and_then(|line| line.first()).ok_or(TWO)?;
            Profile::made(cx, frame, *first, section)?
        }
        _ => return Err(ONE_OF.into()),
    };
    let up = up.map(|p: Point3| p - Point3::default());
    Ok(bars(cx, (sheet, frame), profile, (&lines, bend), up, name)?.0)
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Bar {
        way: ROUND,
        of: None,
        corners: Vec::new(),
        round: [Some(50.0), Some(5.0)],
        sides: [Some(50.0), Some(100.0)],
        heights: [Some(0.0), None],
        tall: Some(3000.0),
        bend: None,
    })
}

/// The sections it asks for, by the word for each.
const WAYS: [&str; 4] = ["Round", "Tube", "Rectangle", "Outline"];
const ROUND: usize = 0;
const TUBE: usize = 1;
const RECTANGLE: usize = 2;
const OUTLINE: usize = 3;

/// What it asks first in each: the section as it is now, and the words for the others.
const FIRST: [&str; 4] = [
    "Round: pick where it starts, or type Tube, Rectangle or Outline",
    "Tube: pick where it starts, or type Round, Rectangle or Outline",
    "Rectangle: pick where it starts, or type Round, Tube or Outline",
    "Outline: pick where it starts, or type Round, Tube or Rectangle",
];

/// Two places as the figure shows them: a bar lies level between them, stands where they are one, and leans where the two have
/// heights of their own. With a bend there are as many as are picked, until Enter or the last one again. An outline is picked
/// first and kept for the bars that follow.
struct Bar {
    /// Which of [`WAYS`].
    way: usize,
    of: Option<ItemId>,
    /// What is picked, with how high each is where it was taken in 3D.
    corners: Vec<(Point2, Option<f64>)>,
    /// The radius, and the wall of a tube.
    round: [Option<f64>; 2],
    /// How wide and how deep a rectangle is.
    sides: [Option<f64>; 2],
    /// How high over the figure it starts, and where it ends: that one is typed for one bar alone.
    heights: [Option<f64>; 2],
    /// How tall one is that stands.
    tall: Option<f64>,
    bend: Option<f64>,
}

impl Bar {
    /// Its corners, `next` the last of them, with how high over the figure each is: as it was taken in 3D or typed with it, else
    /// evenly from the height set for the start to the one typed for the end, and level where none is (V426). Two in one place
    /// make a bar that stands, up to the height typed for its end or as tall as is set.
    fn rises(&self, next: Option<Point2>, cx: &Cx) -> Option<Vec<(Point2, f64)>> {
        let mut all = self.corners.clone();
        all.extend(next.map(|at| (at, cx.high)));
        let ([low, high], (first, last)) = (self.heights, (*all.first()?, *all.last()?));
        let low = low.unwrap_or(0.0);
        let from = first.1.unwrap_or(low);
        let to = if all.len() == 2 && first == last {
            from + high.map(|high| high - low).or(self.tall)?
        } else {
            // Beside a place with a height, one typed without lies on the figure.
            let on = if first.1.is_some() { 0.0 } else { from };
            last.1.or(high).unwrap_or(on)
        };
        let far = |upto: usize| all[..=upto].windows(2).map(|w| w[0].0.distance(w[1].0)).sum::<f64>();
        let end = all.len() - 1;
        let whole = far(end).max(TOL.mm());
        let high = |k: usize| match k {
            0 => from,
            _ if k == end => to,
            _ => all[k].1.unwrap_or_else(|| from + (to - from) * (far(k) / whole)),
        };
        Some((0..=end).map(|k| (all[k].0, high(k))).collect())
    }

    /// The same in the model.
    fn row(&self, next: Option<Point2>, cx: &Cx) -> Result<Vec<Point3>, &'static str> {
        let (_, frame) = figure(cx)?;
        let rises = self.rises(next, cx).ok_or("type how tall it stands")?;
        Ok(rises.into_iter().map(|(at, high)| stood(frame, at, high)).collect())
    }

    fn make(&mut self, next: Option<Point2>, cx: &mut Cx) -> Outcome {
        self.made(next, cx).unwrap_or_else(Outcome::refusal)
    }

    fn made(&mut self, next: Option<Point2>, cx: &mut Cx) -> Result<Outcome, String> {
        let (sheet, frame) = figure(cx)?;
        let row = self.row(next, cx)?;
        let profile = match &self.of {
            Some(outline) if self.way == OUTLINE => {
                Profile::drawn(cx.book, sheet, outline.clone(), None).ok_or(NOT_CLOSED)?
            }
            _ => Profile::made(cx, frame, row[0], self.section()?)?,
        };
        let (edits, name) = bars(cx, (sheet, frame), profile, (&[row], self.bend), None, None)?;
        self.corners.clear();
        self.heights[1] = None;
        Ok(Outcome::commit(edits).saying(format!("{name} is made: {IN_3D}")))
    }

    fn section(&self) -> Result<Section, &'static str> {
        let radius = self.round[0].ok_or(RADIUS);
        Ok(match self.way {
            RECTANGLE => Section::Rectangle([self.sides[0].ok_or(SIDES)?, self.sides[1].ok_or(SIDES)?]),
            TUBE => Section::Tube(radius?, self.round[1].ok_or(WALL)?),
            _ => Section::Round(radius?),
        })
    }

    /// One corner more of a bent bar, where its way can go there.
    fn corner(&mut self, at: Point2, cx: &mut Cx) -> Outcome {
        if self.corners.last() == Some(&(at, cx.high)) {
            return if self.corners.len() > 1 { self.make(None, cx) } else { Outcome::refusal(ONE_PLACE) };
        }
        self.corners.push((at, cx.high));
        let bend = self.bend.unwrap_or_default();
        let goes = self.row(None, cx).map_err(String::from);
        if let Err(why) = goes.and_then(|row| if row.len() > 2 { bent(&row, bend, None).map(|_| ()) } else { Ok(()) }) {
            self.corners.pop();
            return Outcome::refusal(why);
        }
        self.show(None, None, cx)
    }

    /// The line it goes along, as far as it is picked.
    fn show(&self, next: Option<Point2>, mark: Option<Drawn>, cx: &Cx) -> Outcome {
        let flat: Vec<Point2> = self.corners.iter().map(|c| c.0).chain(next).collect();
        let segs = flat.windows(2).map(|w| [w[0], w[1]]).collect();
        let way = Geom::Lines { segs, width: 1.5 * cx.units_per_px };
        let taken = self.corners.iter().all(|c| c.1.is_some()) && (next.is_none() || cx.high.is_some());
        let rises = self.rises(next, cx).filter(|all| taken && all.len() > 1).unwrap_or_default();
        let (run, before) = match &rises[..] {
            [before @ .., a, b] => (line(cx, [*a, *b]), [before, &[*a]].concat()),
            _ => (None, Vec::new()),
        };
        let edges = before.windows(2).filter_map(|w| line(cx, [w[0], w[1]])).collect();
        shown(mark, [Drawn { geom: way, colour: GUIDE }]).in_space(InSpace { edges, ..InSpace::along(run) })
    }

    /// Whether the next pick is the outline.
    fn wants_outline(&self) -> bool {
        self.way == OUTLINE && self.of.is_none()
    }
}

impl Steps for Bar {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.wants_outline() { Takes::Outline } else { Takes::Place(self.corners.last().map(|c| c.0)) }
    }

    fn step(&mut self, Found { at, curve, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.wants_outline() {
            self.of = None;
            return first_outline(cx, (curve, at), take, |outline, _| {
                self.of = Some(outline);
                None
            });
        }
        match (self.corners.is_empty(), take) {
            (true, _) => {
                self.corners.extend(take.then_some((at, cx.high)));
                shown(mark, None)
            }
            (_, true) if self.bend.is_some() => self.corner(at, cx),
            (_, true) => self.make(Some(at), cx),
            _ => self.show(Some(at), mark, cx),
        }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let mut typed = numbers(text).into_iter().chain([None; 6]);
                let mut next = || typed.next().flatten();
                let mut size = || next().filter(|n| *n > 0.0);
                match self.way {
                    ROUND => self.round[0] = size(),
                    TUBE => self.round = [size(), size()],
                    RECTANGLE => self.sides = [size(), size()],
                    _ => {}
                }
                self.heights = [next(), next()];
                self.tall = next().filter(|n| *n != 0.0);
                self.bend = next().filter(|b| *b >= 0.0);
            }
            Act::Cycle => (self.way, self.of) = ((self.way + 1) % WAYS.len(), None),
            _ => return Heard::Not,
        }
        if *act == Act::Cycle {
            self.corners.clear();
        }
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        (self.bend.is_some() && self.corners.len() > 1).then(|| self.make(None, cx))
    }

    fn back(&mut self) {
        if self.corners.pop().is_none() {
            self.of = None;
        }
    }

    fn forget(&mut self) {
        self.of = None;
        self.corners.clear();
    }

    fn begun(&self) -> bool {
        self.of.is_some() || !self.corners.is_empty()
    }

    /// It is drawn from where it is pressed, as a line is.
    fn pressed(&self) -> bool {
        !self.wants_outline()
    }

    fn locks(&self) -> bool {
        !self.corners.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.way, WAYS.len()]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match (self.corners.len(), self.bend) {
            _ if !on_figure(at) => NO_FIGURE,
            _ if self.wants_outline() => {
                "Outline: pick it, then where the bar starts, or type Round, Tube or Rectangle"
            }
            (0, None) => FIRST[self.way],
            (_, None) => "Pick where it ends, or the same place for one that stands · Esc cancels",
            (0, _) => "Pick where it starts, then its corners",
            (1, _) => "Pick the next corner · Esc cancels",
            _ => "Pick the next corner · Enter ends it · Backspace takes one back · Esc cancels",
        };
        let talk = Talk::new(wants).way(&["outline"], "Profile", self.way, &WAYS);
        let ([radius, wall], [wide, deep]) = (self.round.map(Number::size), self.sides.map(Number::size));
        let talk = match self.way {
            ROUND => talk.number(&["radius"], "Radius", radius),
            TUBE => talk.number(&["radius"], "Radius", radius).number(&["wall"], "Wall", wall),
            RECTANGLE => talk.number(&["rectangle"], "Width", wide).number(&["rectangle"], "Depth", deep),
            _ => talk,
        };
        let [low, top] = self.heights.map(Number::offset);
        let talk = talk.number(&[], "Start height", low).number(&[], "End height", top.once());
        let talk = talk.number(&[], "Height", Number::offset(self.tall));
        talk.number(&["bend"], "Bend", Number::length(self.bend))
    }
}
