//! Bar by two picks and by call (OC15a): a profile drawn up along the straight line between two points in space, such as a
//! strut, a leaning post or a rail. It is an extrusion that stands in a place of its own, square to its line, so the file and
//! the kernel know nothing new. Bars of one length made together are one part in many places, and a part list counts them.

use crate::Command;
use crate::extrude::{IN_3D, NO_FIGURE, NOT_CLOSED, closed, edit, figure, holes, on_figure, part, rings};
use crate::fields;
use crate::refs::TOL;
use crate::solids::line;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::tool::add;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::model::{How, ItemId, Sheet};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_book::{Point3, Vec3};
use ludwig_math::interval::Box2;
use ludwig_math::tol::EXTENT;
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Unit, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Bars between points in space: round, a tube or an outline.",
    Entry::tool(&ludwig::BAR, tool, Call::new(call, r#"{"radius":40,"lines":[[[0,0,0],[1000,0,3000]]]}"#)),
    &[
        (
            "lines",
            r#"{"type":"array","minItems":1,"items":{"type":"array","minItems":2,"items":{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":3,"maxItems":3}},"description":"Rows of points in the model, [x,y,z] in mm. A straight bar runs from each point to the next of its row; give all bars of one profile in one call, 1000 at most."}"#,
        ),
        fields::RADIUS,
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
const ONE_OF: &str = "give `outline` or `radius`, one of the two";

/// What a bar is drawn up from, with what it takes to draw it first.
struct Profile {
    outline: ItemId,
    holes: Vec<ItemId>,
    /// The middle of its box, which the line goes through.
    middle: Point2,
    draws: Vec<Edit>,
}

impl Profile {
    /// A circle where the first bar starts, so the plan shows its foot; and one in it for a tube.
    fn round(cx: &mut Cx, frame: Frame, at: Point3, radius: f64, wall: Option<f64>) -> Result<Self, &'static str> {
        if !(radius.is_finite() && radius > 0.0) {
            return Err(RADIUS);
        }
        if wall.is_some_and(|w| !(w > 0.0 && w < radius)) {
            return Err(WALL);
        }
        let middle = frame.from_world(at).ok_or(OUTSIDE)?;
        let mut draws = Vec::new();
        let mut circle = |radius: f64, why| {
            let path = Circle::new(middle, radius, TOL).and_then(|c| Laid::from_circle(c, TOL).map_err(|r| r.why));
            let made = add(cx, cx.style.pen, cx.nib(), path.map_err(|_| why)?);
            let Edit::Add { id, .. } = &made else { return Err(why) };
            let id = id.clone();
            draws.push(made);
            Ok(id)
        };
        let outline = circle(radius, RADIUS)?;
        let holes = wall.map(|w| circle(radius - w, WALL)).transpose()?.into_iter().collect();
        Ok(Self { outline, holes, middle, draws })
    }

    /// A closed path of the figure, by the holes named or else those that lie in it.
    fn drawn(sheet: &Sheet, outline: ItemId, named: Option<Vec<ItemId>>) -> Option<Self> {
        let around = sheet.item(&outline).and_then(closed)?;
        let boxes = around.curves().iter().map(|c| c.bbox());
        let whole = Box2::around(boxes.flat_map(|b| [b.min, b.max]))?;
        let middle = whole.min + (whole.max - whole.min) * 0.5;
        let holes = named.unwrap_or_else(|| holes(sheet, &outline.0, &around));
        Some(Self { outline, holes, middle, draws: Vec::new() })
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

/// The bars of a profile along each row of points, those of one length as one part, and what the first and the last are called.
fn bars(
    cx: &mut Cx,
    on: (&Sheet, Frame),
    profile: Profile,
    lines: &[Vec<Point3>],
    up: Option<Vec3>,
    name: Option<String>,
) -> Result<(Vec<Edit>, String), &'static str> {
    if lines.is_empty() || lines.iter().any(|line| line.len() < 2) {
        return Err(TWO);
    }
    if lines.iter().map(|line| line.len() - 1).sum::<usize>() > MOST {
        return Err(MANY);
    }
    let mut lengths: Vec<(f64, Vec<Frame>)> = Vec::new();
    for ends in lines.iter().flat_map(|line| line.windows(2)) {
        let (frame, long) = stand([ends[0], ends[1]], up, profile.middle)?;
        match lengths.iter_mut().find(|(one, _)| (one - long).abs() <= TOL.mm()) {
            Some((_, places)) => places.push(frame),
            None => lengths.push((long, vec![frame])),
        }
    }
    let Profile { outline, holes, draws: mut edits, .. } = profile;
    let (many, before) = (lengths.len() > 1, cx.book.parts.len());
    let called = |i: usize| match &name {
        Some(name) if many => format!("{name} {}", i + 1),
        Some(name) => name.clone(),
        None => format!("Part {}", before + i + 1),
    };
    let said = if many { format!("{} to {}", called(0), called(lengths.len() - 1)) } else { called(0) };
    for (i, (long, places)) in lengths.into_iter().enumerate() {
        let mut def = part(cx, on, outline.clone(), holes.clone(), How::Depth(long));
        def.name = called(i);
        def.places = places.into();
        edits.extend(edit(cx, def));
    }
    Ok((edits, said))
}

/// `{"radius": mm, "wall": mm, "lines": [[[x, y, z], ...], ...]}`, or `"outline": item id` in place of the first two.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let profile = (f.opt("outline")?, f.opt("holes")?, f.opt("radius")?, f.opt("wall")?);
        Ok::<_, Error>((profile, f.req("lines")?, f.opt("up")?, f.opt("name")?))
    };
    let (profile, lines, up, name) = read().map_err(|e| e.to_string())?;
    let (outline, named, radius, wall): (Option<String>, Option<Vec<String>>, Option<f64>, Option<f64>) = profile;
    let lines: Vec<Vec<Point3>> = lines;
    let (sheet, frame) = figure(cx)?;
    let profile = match (outline, radius) {
        (Some(_), None) if wall.is_some() => return Err("`wall` is a tube's: it goes with `radius`".into()),
        (None, Some(_)) if named.is_some() => return Err("`holes` go with `outline`; a tube has `wall`".into()),
        (Some(id), None) => {
            let named = named.map(|ids| ids.into_iter().map(ItemId).collect());
            Profile::drawn(sheet, ItemId(id.clone()), named).ok_or_else(|| format!("{id} is no closed path here"))?
        }
        (None, Some(radius)) => {
            let first = lines.first().and_then(|line| line.first()).ok_or(TWO)?;
            Profile::round(cx, frame, *first, radius, wall)?
        }
        _ => return Err(ONE_OF.into()),
    };
    let up = up.map(|p: Point3| p - Point3::default());
    Ok(bars(cx, (sheet, frame), profile, &lines, up, name)?.0)
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Bar {
        drawn: false,
        of: None,
        from: None,
        round: [Some(50.0), Some(0.0)],
        heights: [Some(0.0), Some(3000.0)],
        low: None,
    })
}

/// Two places as the figure shows them, and how high over the figure each end is. The profile is round, or an outline that
/// is picked first and kept for the bars that follow.
struct Bar {
    drawn: bool,
    of: Option<ItemId>,
    from: Option<Point2>,
    /// The radius, and the wall of a tube: zero for none.
    round: [Option<f64>; 2],
    heights: [Option<f64>; 2],
    /// How high the start is, where it was taken in 3D.
    low: Option<f64>,
}

impl Bar {
    /// How high over the figure the two ends are: as they were taken in 3D, else as typed. Two in one place there make a bar
    /// that stands, as tall as the typed heights are apart.
    fn high(&self, ends: [Point2; 2], cx: &Cx) -> Option<[f64; 2]> {
        let [low, high] = self.heights;
        let from = self.low.or(low)?;
        let to = cx.high.or(high)?;
        let one = self.low.is_some() && cx.high.is_some() && ends[0] == ends[1] && from == to;
        Some([from, if one { from + (high? - low?) } else { to }])
    }

    fn make(&self, ends: [Point2; 2], cx: &mut Cx) -> Result<Outcome, &'static str> {
        let (sheet, frame) = figure(cx)?;
        let Frame::Plane { u, v, .. } = frame else { return Err(OUTSIDE) };
        let [low, high] = self.high(ends, cx).ok_or("type how high each end is")?;
        let at = |p: Point2, high: f64| Some(frame.to_world(p)? + u.cross(v) * high);
        let line = [(ends[0], low), (ends[1], high)].map(|(p, high)| at(p, high));
        let [Some(from), Some(to)] = line else { return Err(OUTSIDE) };
        let profile = match &self.of {
            Some(outline) if self.drawn => Profile::drawn(sheet, outline.clone(), None).ok_or(NOT_CLOSED)?,
            _ => {
                let [radius, wall] = self.round;
                Profile::round(cx, frame, from, radius.ok_or(RADIUS)?, wall.filter(|w| *w != 0.0))?
            }
        };
        let (edits, name) = bars(cx, (sheet, frame), profile, &[vec![from, to]], None, None)?;
        Ok(Outcome::commit(edits).saying(format!("{name} is made: {IN_3D}")))
    }

    /// Whether the next pick is the outline.
    fn wants_outline(&self) -> bool {
        self.drawn && self.of.is_none()
    }
}

impl Steps for Bar {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.wants_outline() { Takes::Curve } else { Takes::Place(self.from) }
    }

    fn step(&mut self, Found { at, curve, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.wants_outline() {
            return match curve.and_then(|key| Ok((rings(&key.item, cx)?, key.item))) {
                Err(why) if take => Outcome::refusal(why),
                Err(_) => Outcome::clear(),
                Ok((rings, outline)) => {
                    self.of = take.then_some(outline);
                    shown(None, rings)
                }
            };
        }
        match self.from {
            None => {
                (self.from, self.low) = (take.then_some(at), cx.high);
                shown(mark, None)
            }
            Some(from) if take => match self.make([from, at], cx) {
                Ok(made) => {
                    self.from = None;
                    made
                }
                Err(why) => Outcome::refusal(why),
            },
            Some(from) => {
                let way = Geom::Lines { segs: vec![[from, at]], width: 1.5 * cx.units_per_px };
                let ends = cx.high.and_then(|_| self.high([from, at], cx)).map(|[low, high]| [(from, low), (at, high)]);
                let space = ends.and_then(|ends| line(cx, ends));
                shown(mark, [Drawn { geom: way, colour: GUIDE }]).in_space(space.into_iter().collect())
            }
        }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } if self.drawn => self.heights = json::from_str(text).unwrap_or_default(),
            Act::Text { text, .. } => {
                let [radius, wall, low, high]: [Option<f64>; 4] = json::from_str(text).unwrap_or_default();
                self.round = [radius.filter(|r| *r > 0.0), wall];
                self.heights = [low, high];
            }
            Act::Cycle => (self.drawn, self.of, self.from) = (!self.drawn, None, None),
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn back(&mut self) {
        if self.from.take().is_none() {
            self.of = None;
        }
    }

    fn forget(&mut self) {
        (self.of, self.from) = (None, None);
    }

    fn begun(&self) -> bool {
        self.of.is_some() || self.from.is_some()
    }

    /// It is drawn from where it is pressed, as a line is.
    fn pressed(&self) -> bool {
        !self.wants_outline()
    }

    fn locks(&self) -> bool {
        self.from.is_some()
    }

    /// An outline is picked on the drawing.
    fn aims(&self) -> bool {
        !self.wants_outline()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.drawn), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.from {
            _ if !on_figure(at) => NO_FIGURE,
            _ if self.wants_outline() => "Pick the outline, then where the bar starts and ends",
            None => "Pick where it starts, then where it ends",
            Some(_) => "Pick where it ends, or the same place for one that stands · Esc cancels",
        };
        let high = |now| Number { now, least: None, unit: Unit::Length, pointer: false };
        let talk = Talk::new(wants).way(&["outline"], "Profile", usize::from(self.drawn), &["Round", "Outline"]);
        let talk = if self.drawn {
            talk
        } else {
            let [radius, wall] = self.round.map(Number::length);
            talk.number(&["radius"], "Radius", radius).number(&["wall"], "Wall", wall)
        };
        let [low, top] = self.heights.map(high);
        talk.number(&[], "Start height", low).number(&[], "End height", top)
    }
}
