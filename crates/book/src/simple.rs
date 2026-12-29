//! The simple shapes that a solid can be, by their sizes (V320, V336). A box and a cylinder stand on what is drawn on their
//! figure. A cone, a sphere and a ring are half of their own section, carried once round: no drawing shows that half, so it
//! lies on a sheet that is none ([`placed::is_outlines`]), its axis upright through the sheet's zero.
//!
//! A shape is known again by drawing it anew from the sizes read off it, so nothing is kept beside the solid itself.

use crate::frame::Frame;
use crate::model::{Anchor, Body, Book, Construction, How, ItemId, Part, Sheet, SheetId, Turn, WHOLE_TURN};
use crate::placed;
use crate::refs::CurveRef;
use crate::{Point2, Vec2, Vec3};
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_plane::curve::{Circle, Curve};
use ludwig_plane::path::{Path, Span};

const TOL: Tol = Tol::RESOLUTION;

/// A turned shape, in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turned {
    /// `top` is its radius up there: zero for a point.
    Cone { radius: f64, top: f64, height: f64 },
    /// Its middle lies at zero.
    Sphere { radius: f64 },
    /// `radius` is that of the circle through the middle of its round, which `tube` is the radius of. It lies about zero.
    Ring { radius: f64, tube: f64 },
}

impl Turned {
    /// Why there is no such shape.
    pub fn fault(&self) -> Option<&'static str> {
        let sound = |n: f64| n > TOL.mm() && n <= EXTENT;
        match *self {
            Self::Cone { radius, top, height } => {
                let ends = sound(radius) && (top == 0.0 || sound(top));
                (!(ends && sound(height)))
                    .then_some("a cone has a radius and a height above zero, and a top of zero or more")
            }
            Self::Sphere { radius } => (!sound(radius)).then_some("a sphere has a radius above zero"),
            Self::Ring { radius, tube } => (!(sound(radius) && sound(tube) && radius - tube > TOL.mm()))
                .then_some("a ring's own thickness is above zero, and its radius is more than that"),
        }
    }

    /// Half of its section beside the axis, and which side of that lies on the axis; none does for a ring.
    pub fn half(&self) -> Option<(Path, Option<usize>)> {
        self.fault().is_none().then_some(())?;
        let at = Point2::new;
        match *self {
            Self::Cone { radius, top, height } => {
                let tip = (top != 0.0).then(|| at(top, height));
                let around = [Some(at(radius, 0.0)), tip, Some(at(0.0, height)), Some(at(0.0, 0.0))];
                let sides: Vec<Span> = around.into_iter().flatten().map(|to| Span::Line { to }).collect();
                Some((Path::new(at(0.0, 0.0), &sides, TOL).ok()?, Some(sides.len() - 1)))
            }
            Self::Sphere { radius } => {
                let [low, high] = [at(0.0, -radius), at(0.0, radius)];
                let sides = [Span::Arc { center: at(0.0, 0.0), to: high, ccw: true }, Span::Line { to: low }];
                Some((Path::new(low, &sides, TOL).ok()?, Some(1)))
            }
            Self::Ring { radius, tube } => {
                let round = Circle::new(at(radius, 0.0), tube, TOL).ok()?;
                Some((Path::from_circle(round, TOL).ok()?, None))
            }
        }
    }

    /// The shape whose half this is, turned about this side of it.
    fn of(half: &Path, side: Option<usize>) -> Option<Self> {
        let shape = match (half.circle(), half.curves()) {
            (Some(round), _) => Self::Ring { radius: round.center().x, tube: round.radius() },
            (None, [Curve::Arc(bow), Curve::Seg(_)]) => Self::Sphere { radius: bow.radius() },
            (None, [Curve::Seg(foot), Curve::Seg(slant), rest @ ..]) => {
                let tip = slant.b();
                let top = if rest.len() == 2 { tip.x } else { 0.0 };
                Self::Cone { radius: foot.b().x, top, height: tip.y }
            }
            _ => return None,
        };
        (shape.half()? == (half.clone(), side)).then_some(shape)
    }
}

/// A simple shape as a solid has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Simple {
    /// Round on its figure; how high it is, is the solid's depth.
    Cylinder {
        radius: f64,
    },
    Turned(Turned),
}

impl Simple {
    /// The command that makes it and changes its sizes.
    pub fn command(&self) -> &'static str {
        match self {
            Self::Cylinder { .. } => "cylinder",
            Self::Turned(Turned::Cone { .. }) => "cone",
            Self::Turned(Turned::Sphere { .. }) => "sphere",
            Self::Turned(Turned::Ring { .. }) => "ring",
        }
    }

    /// Its sizes by the fields of that command, and what a person calls them; not a cylinder's height, which every solid that
    /// goes up from its outline has.
    pub fn sizes(&self) -> Vec<(&'static str, &'static str, f64)> {
        const RADIUS: &str = "Radius, mm";
        match *self {
            Self::Cylinder { radius } | Self::Turned(Turned::Sphere { radius }) => vec![("radius", RADIUS, radius)],
            Self::Turned(Turned::Cone { radius, top, height }) => {
                vec![("radius", RADIUS, radius), ("top", "Top radius, mm", top), ("height", "Height, mm", height)]
            }
            Self::Turned(Turned::Ring { radius, tube }) => {
                vec![("radius", RADIUS, radius), ("tube", "Tube radius, mm", tube)]
            }
        }
    }
}

/// What simple shape a solid is, if any. One that was cut or hollowed since is still made from it.
pub fn simple(book: &Book, part: &Part) -> Option<Simple> {
    let sheet = book.sheet(&part.def.of)?;
    let item = sheet.item(&part.def.outline)?;
    let Body::Path(outline) = &item.body else { return None };
    match &part.def.how {
        How::Depth(_) => Some(Simple::Cylinder { radius: outline.path.circle()?.radius() * item.place.scale() }),
        How::Turn(turn) if turn.closes() && placed::is_outlines(sheet) && item.place.is_identity() => {
            let own = turn.about.item == part.def.outline;
            let about = own || sheet.item(&turn.about.item).is_some_and(|i| is_axis(&i.body));
            let side = if own { Some(outline.index(turn.about.span)?) } else { None };
            about.then(|| Turned::of(&outline.path, side))?.map(Simple::Turned)
        }
        _ => None,
    }
}

/// The line that a ring goes round.
pub fn axis() -> Construction {
    Construction { at: Point2::new(0.0, 0.0), along: Vec2::new(0.0, 1.0), both: true }
}

fn is_axis(body: &Body) -> bool {
    matches!(body, Body::Construction(line) if *line == axis())
}

/// The sheet that holds the halves, where the book has one, and the axis on it.
pub fn halves(book: &Book) -> Option<(&Sheet, Option<ItemId>)> {
    let stands = |s: &&Sheet| matches!(&s.head.anchor, Anchor::View { frame, .. } if *frame == upright());
    let sheet = book.sheets.iter().filter(|s| !s.head.meta.deleted && placed::is_outlines(s)).find(stands)?;
    let line = sheet.live().find(|i| is_axis(&i.body) && i.place.is_identity());
    Some((sheet, line.map(|i| ItemId(i.meta.id.clone()))))
}

/// Where a new sheet for them lies: upright, as the halves are.
pub fn halves_anchor(id: &SheetId) -> Anchor {
    placed::outlines_on(id, upright())
}

fn upright() -> Frame {
    Frame::Plane { origin: Default::default(), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) }
}

/// Where a half stands so that its shape does on a figure of this frame: its zero over `at`, so high, its axis square to it.
pub fn stands(figure: Frame, at: Point2, level: f64) -> Option<Frame> {
    let Frame::Plane { u, v, .. } = figure else { return None };
    let up = u.cross(v);
    Some(Frame::Plane { origin: figure.to_world(at)? + up * level, u, v: up })
}

/// Which old side each side of a half goes on from once its sizes change: its foot, its slant and its axis stay what they are,
/// and only a cone's top comes or goes.
pub fn kept(had: usize, now: usize) -> Vec<Option<usize>> {
    (0..now).map(|i| if i + 1 == now { Some(had - 1) } else { Some(i).filter(|i| i + 1 < had) }).collect()
}

/// How a half is turned: about its own side, or about the axis.
pub fn round(half: &ItemId, side: Option<usize>, axis: Option<ItemId>) -> Option<How> {
    let about = match side {
        Some(span) => CurveRef { item: half.clone(), span },
        None => CurveRef { item: axis?, span: 0 },
    };
    Some(How::Turn(Turn { about, degrees: WHOLE_TURN, rise: 0.0 }))
}
