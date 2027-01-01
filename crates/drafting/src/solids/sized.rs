//! A scale along three axes as a solid sees it: along the figure of its lines and square to that, and what this makes of its depth,
//! its turn or its way.

use crate::cut::placed_path;
use crate::refs::TOL;
use crate::sizes::{By, Flat, Sizes, Up};
use crate::transform::carried_item;
use ludwig_book::extent;
use ludwig_book::finish::{Finish, Rim};
use ludwig_book::frame::Frame;
use ludwig_book::loft::{MOST_LEAN, Top};
use ludwig_book::model::{Body, Item, ItemId, Sheet};
use ludwig_book::part::{Definition, How, axis};
use ludwig_book::places::Pose;
use ludwig_book::roof::{GABLE, LEAST_SLOPE};
use ludwig_math::angle;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_plane::scale::Scale;
use ludwig_sketchbook::{Dir2, Point2, Point3, Vec2, Vec3};

/// How far off its axis a direction may be that a size is along, by its sine.
const LEVEL: f64 = 1e-10;

/// A scale in the model: from a point that stays, along three ways square to each other.
#[derive(Clone, Copy)]
pub(super) struct Space {
    stays: Point3,
    ways: [Vec3; 3],
    by: [f64; 3],
}

/// The same as the lines of a solid see it at one of its places.
#[derive(Clone, Copy)]
pub(super) struct Seen {
    pub stays: Point2,
    /// How high over them that is.
    high: f64,
    /// Along their figure, about its zero, and square to it.
    flat: Scale,
    tall: f64,
}

impl Space {
    pub fn of(sizes: &Sizes, figure: &Frame) -> Option<Self> {
        let Frame::Plane { origin, u, v } = *figure else { return None };
        let up = u.cross(v);
        let stays = origin + u * sizes.base.x + v * sizes.base.y + up * sizes.high;
        Some(Self { stays, ways: [u, v, up], by: sizes.by })
    }

    pub fn vector(&self, w: Vec3) -> Vec3 {
        self.ways.into_iter().zip(self.by).fold(w, |to, (way, by)| to + way * (w.dot(way) * (by - 1.0)))
    }

    pub fn point(&self, p: Point3) -> Point3 {
        let by = p - self.stays;
        p + (self.vector(by) - by)
    }

    /// The scale that lies to `now` as this one lies to `was`.
    pub fn carried(&self, was: Pose, now: Pose) -> Option<Self> {
        let ((from, a, b, c), (to, x, y, z)) = (was.axes()?, now.axes()?);
        let turn = |w: Vec3| x * w.dot(a) + y * w.dot(b) + z * w.dot(c);
        Some(Self { stays: to + turn(self.stays - from), ways: self.ways.map(turn), by: self.by })
    }

    /// Whether both take everything to the same places.
    pub fn is(&self, other: &Self) -> bool {
        let near = |w: &Vec3| (self.vector(*w) - other.vector(*w)).length() <= LEVEL * self.most();
        self.ways.iter().all(near) && other.point(self.stays).distance(self.stays) <= TOL.mm()
    }

    fn most(&self) -> f64 {
        self.by.into_iter().fold(1.0, f64::max)
    }

    /// `None` where it would lean the solid over.
    pub fn seen(&self, at: Pose) -> Option<Seen> {
        let (origin, u, v, z) = at.axes()?;
        let [x, y, up] = [u, v, z].map(|w| self.vector(w));
        let off = LEVEL * self.most();
        if up.dot(u).abs().max(up.dot(v).abs()) > off {
            return None;
        }
        // A size is the one that was typed, and an axis is no more off than it was drawn.
        let size = |n: f64| self.by.into_iter().find(|by| (n - by).abs() <= off).unwrap_or(n);
        let cross = |n: f64| if n.abs() <= off { 0.0 } else { n };
        let along = [Vec2::new(size(u.dot(x)), cross(v.dot(x))), Vec2::new(cross(u.dot(y)), size(v.dot(y)))];
        let by = self.stays - origin;
        Some(Seen {
            stays: Point2::new(by.dot(u), by.dot(v)),
            high: by.dot(z),
            flat: Scale::turned(Point2::ORIGIN, along).ok()?,
            tall: size(z.dot(up)),
        })
    }
}

/// What the lines of a solid are scaled by: those of its region, and the rest, such as the path it runs along.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Lines {
    region: By,
    rest: By,
}

impl Lines {
    pub fn of(&self, def: &Definition, line: &ItemId) -> By {
        if def.paths().any(|l| l == line) { self.region } else { self.rest }
    }
}

/// Another size all ways goes by a motion, which every kind of line takes. How high they lie is for the place of their solid to say.
fn about(flat: Scale, about: Point2) -> By {
    let by = flat.about(about);
    let even = by.even().and_then(|k| Motion::scaled(about, k).ok());
    By { flat: even.map_or(Flat::Scale(by), Flat::Motion), up: Up::RESTS }
}

/// The lines a solid is made from: those of its figure, or the same once `laid` has carried them.
pub(super) struct Figure<'a> {
    pub sheet: &'a Sheet,
    pub laid: Option<Motion>,
}

impl Figure<'_> {
    pub fn item(&self, line: &ItemId) -> Option<Item> {
        let item = self.sheet.item(line).filter(|i| !i.meta.deleted)?;
        self.laid.map_or_else(|| Some(item.clone()), |by| carried_item(item, by.into(), 0, TOL).ok())
    }

    pub fn path(&self, line: &ItemId) -> Option<Path> {
        let item = self.item(line)?;
        let Body::Path(p) = &item.body else { return None };
        placed_path(&item, &p.path).ok()
    }

    /// The middle of the box around the outline.
    pub fn middle(&self, def: &Definition) -> Option<Point2> {
        let [left, right, low, high] = extent::upright(&self.path(&def.outline)?, Vec2::new(0.0, 1.0))?;
        Some(Point2::new((left + right) / 2.0, (low + high) / 2.0))
    }
}

const GONE: &str = "a line it is made from is gone";
const ROUND: &str = "it is turned about an axis: it takes one size all ways, or another along that axis alone";
const SWEPT: &str = "it runs along a path: it takes one size along its figure, or along a straight path another";
const CLIMBS: &str = "it climbs along its path: it takes one size all ways";
const LEANS: &str = "all its sides lean alike: it takes one size along its figure";
const STEEP: &str = "its sides would lean too far";
const PIPE: &str = "it runs along a way in space: it takes one size all ways";

impl Seen {
    /// The same for lines that are on no solid.
    pub fn lines(&self) -> By {
        By { up: Up { stays: self.high, times: self.tall, by: 0.0 }, ..about(self.flat, self.stays) }
    }

    /// Whether another place sees the same sizes.
    pub fn as_much(&self, other: &Seen) -> bool {
        let ways = [Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)];
        let near = |w: Vec2| {
            let (to, or) = (self.flat.vector(w), other.flat.vector(w));
            (to - or).length() <= LEVEL * to.length().max(1.0)
        };
        ways.into_iter().all(near) && (self.tall - other.tall).abs() <= LEVEL * self.tall.max(1.0)
    }

    /// The one size where it has the same every way.
    pub fn even(&self) -> Option<f64> {
        self.flat.even().filter(|by| (by - self.tall).abs() <= LEVEL * by)
    }

    /// Whether the lines get another size at all.
    pub fn grows(&self) -> bool {
        self.flat.even() != Some(1.0)
    }

    /// How much longer a way along the figure gets; `None` where it turns as well.
    fn along(&self, way: Vec2) -> Option<f64> {
        let to = self.flat.vector(way);
        (to.cross(way).abs() <= LEVEL * to.length()).then(|| to.dot(way))
    }

    /// Where a place goes, whose lines are scaled about `about`.
    pub fn step(&self, at: Pose, about: Point2) -> Option<Pose> {
        let (Frame::Plane { origin, u, v }, (_, x, y, z)) = (at.frame, at.axes()?) else { return None };
        let far = self.stays - about;
        let by = far - self.flat.vector(far);
        let origin = origin + x * by.x + y * by.y + z * (self.high * (1.0 - self.tall));
        Some(Pose { frame: Frame::Plane { origin, u, v }, ..at })
    }

    /// How the solid is made then, and what its lines are scaled by, about `from`.
    pub fn made(&self, figure: &Figure, def: &mut Definition, from: Point2) -> Result<Lines, &'static str> {
        let rest = about(self.flat, from);
        let mut lines = Lines { region: rest, rest };
        let tall = self.tall;
        match &mut def.how {
            How::Depth(depth) => *depth *= tall,
            How::Turn(turn) => {
                let ends = figure.item(&turn.about.item).and_then(|i| axis(&i, turn.about.span)).ok_or(GONE)?;
                let way = Dir2::new(ends[1] - ends[0]).ok_or(GONE)?.vec();
                let (long, wide) = self.along(way).zip(self.along(way.perp())).ok_or(ROUND)?;
                if (wide - tall).abs() > LEVEL * tall {
                    return Err(ROUND);
                }
                turn.rise *= long;
            }
            How::Along(along) => {
                let wide = self.flat.even().or_else(|| self.along(straight(&figure.path(&along.path)?)?.perp()));
                let wide = wide.ok_or(SWEPT)?;
                if along.climb != 0.0 && self.even().is_none() {
                    return Err(CLIMBS);
                }
                along.climb *= tall;
                along.at = Vec2::new(along.at.x * wide, along.at.y * tall);
                // The drawing of its region shows it square to the path: so wide, and as high as the solid.
                let up = along.up;
                let to = |way: Vec2| up * (tall * way.dot(up)) + up.perp() * (wide * way.dot(up.perp()));
                let region = Scale::turned(Point2::ORIGIN, [to(Vec2::new(1.0, 0.0)), to(Vec2::new(0.0, 1.0))]);
                lines.region = about(region.map_err(|_| SWEPT)?, figure.middle(def).ok_or(GONE)?);
            }
            How::Loft(loft) => {
                loft.height *= tall;
                match &mut loft.top {
                    Top::Path { .. } => {}
                    Top::Point(p) => *p = rest.point(*p),
                    Top::Lean(by) => {
                        let wide = self.flat.even().ok_or(LEANS)?;
                        if wide != tall {
                            let lean = angle::direction(*by).ok_or(LEANS)?.vec();
                            let to = angle::degrees(Vec2::new(lean.x * tall, lean.y * wide));
                            *by = if to > 180.0 { to - 360.0 } else { to };
                        }
                        if by.abs() > MOST_LEAN {
                            return Err(STEEP);
                        }
                    }
                }
            }
            How::Roof(roof) => {
                // Sides that have no slope of their own keep one together: only a plan that grows alike all round does that.
                let wide = self.flat.even().ok_or(LEANS)?;
                let steeper = |slope: f64| {
                    let to = angle::direction(slope).ok_or(LEANS)?.vec();
                    let now = if wide == tall || slope == GABLE {
                        slope
                    } else {
                        angle::degrees(Vec2::new(to.x * wide, to.y * tall))
                    };
                    if now < LEAST_SLOPE { Err(STEEP) } else { Ok(now) }
                };
                roof.slope = steeper(roof.slope)?;
                for side in &mut roof.sides {
                    side.slope = steeper(side.slope)?;
                }
            }
            How::Pipe(pipe) => {
                pipe.scale(self.even().ok_or(PIPE)?);
                lines.region = about(self.flat, figure.middle(def).ok_or(GONE)?);
            }
        }
        if let Some(by) = self.even() {
            finish(&mut def.finish, by);
        }
        Ok(lines)
    }
}

/// Which way a path of one straight run goes.
pub(super) fn straight(path: &Path) -> Option<Vec2> {
    let way = Dir2::new(path.end() - path.start())?.vec();
    let runs = |c: &Curve| matches!(c, Curve::Seg(s) if (s.b() - s.a()).cross(way).abs() <= LEVEL * s.length());
    path.curves().iter().all(runs).then_some(way)
}

fn finish(finish: &mut Finish, by: f64) {
    if let Some(shell) = &mut finish.shell {
        shell.thick *= by;
    }
    for rim in [&mut finish.front, &mut finish.back].into_iter().flatten() {
        match rim {
            Rim::Round(size) | Rim::Cut(size) => *size *= by,
        }
    }
}
