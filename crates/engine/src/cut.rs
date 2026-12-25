//! The sections and elevations of the book, cut: each loop an exact path in the section's own x and y, as the book keeps it.

use ludwig_book::edit::{self, Follower};
use ludwig_book::frame::Frame;
use ludwig_book::model::Book;
use ludwig_book::section::{Built, Cut, Left, Loop, views};
use ludwig_book::{Point2, Vec2};
use ludwig_geometry::kernel::{CurveKind, KernelAdapter, SectionPlane};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{Path, Span};

use crate::region::Refusal;
use crate::section::{CutEdge, CutLoop};
use crate::solids::Solids;

const TOL: Tol = Tol::RESOLUTION;

/// What a session's book is brought up with after each change (`ludwig_book::edit::Follower`), on `kernel`.
pub fn follower(kernel: Box<dyn KernelAdapter>) -> Follower {
    let mut solids = Solids::new(kernel);
    edit::follower(move |book| {
        solids.follow(book);
        Some(solids.built(book))
    })
}

impl Solids {
    /// What this engine says of `book` as of the last [`Solids::follow`]: its views, and the parts with no solid.
    pub fn built(&mut self, book: &Book) -> Built {
        let left = |(part, made): &(_, Result<_, Refusal>)| {
            Some(Left { part: Clone::clone(part), why: made.as_ref().err()?.detail.clone() })
        };
        Built { left: self.parts().iter().filter_map(left).collect(), cuts: self.cuts(book) }
    }

    /// Every live view of `book`, drawn from the solids as of the last [`Solids::follow`].
    pub fn cuts(&mut self, book: &Book) -> Vec<Cut> {
        let all = views(book).map(|(sheet, frame, shows)| {
            let sheet = sheet.id();
            let none = |why: Refusal| (Vec::new(), Some(why.detail));
            let (loops, uncut) = self.cut(frame, shows.beyond).map_or_else(none, |loops| (loops, None));
            // What lies beyond may be refused where the cut is not: then the cut is there, and why the rest is not.
            let (mut lines, unseen) = match &uncut {
                None if shows.beyond => {
                    self.elevation(&sheet, frame).map_or_else(|e| (Vec::new(), Some(e.detail)), |l| (l, None))
                }
                _ => (Vec::new(), None),
            };
            lines.retain(|l| shows.hidden || !l.hidden);
            Cut { sheet, loops, lines, why: uncut.or(unseen) }
        });
        let all = all.collect();
        self.elevations.retain(|id, _| book.sheet(id).is_some_and(|s| !s.head.meta.deleted));
        all
    }

    /// A view that shows what lies `through` its plane is cut where a part reaches through; one that begins there is only seen.
    fn cut(&mut self, frame: &Frame, through: bool) -> Result<Vec<Loop>, Refusal> {
        let Frame::Plane { origin, u, v } = *frame else {
            return Err(Refusal::new("not_a_plane", "a section cuts by a plane"));
        };
        // A cut keeps the solid on the side its normal points to: what lies behind the plane as it is looked at.
        let into = v.cross(u);
        let plane = SectionPlane { origin: [origin.x, origin.y, origin.z], normal: [into.x, into.y, into.z] };
        let section = self.section_of(&plane, through)?;
        if !section.exact {
            return Err(Refusal::new("not_exact", "the cut has a curve that is no line, arc, ellipse or cubic"));
        }
        let loops = section.loops.iter().map(|l| {
            let path = path(l, frame)
                .ok_or_else(|| Refusal::new("no_path", "a line of the cut is too short or too long to draw"))?;
            Ok(Loop { part: l.part.clone(), place: l.place, path })
        });
        loops.collect()
    }
}

/// A closed loop of the world, in the plane it lies on.
fn path(of: &CutLoop, frame: &Frame) -> Option<Path> {
    let on = |p: &[f64; 3]| {
        let q = frame.from_world(ludwig_book::Point3::new(p[0], p[1], p[2]))?;
        Some(Point2::new(q.x + 0.0, q.y + 0.0)) // no zero below zero
    };
    if let Some(circle) = whole(of, on) {
        return Path::from_circle(circle, TOL).ok();
    }
    // An ellipse of the world, as the frame sees it.
    let own = |v: &[f64; 3]| {
        let Frame::Plane { u, v: up, .. } = *frame else { return Vec2::ZERO };
        let v = ludwig_book::Vec3::new(v[0], v[1], v[2]);
        Vec2::new(v.dot(u), v.dot(up))
    };
    let start = on(of.edges.first()?.points.first()?)?;
    let mut spans = Vec::new();
    for (i, CutEdge { kind, points, .. }) in of.edges.iter().enumerate() {
        // The last ends where the first starts, to the bit.
        let to = if i + 1 == of.edges.len() { start } else { on(points.last()?)? };
        spans.push(match kind {
            CurveKind::Circle { center: c, .. } => {
                // The middle lies less than half a turn on.
                let (center, from, mid) = (on(c)?, on(points.first()?)?, on(&points[points.len() / 2])?);
                Span::Arc { center, to, ccw: (from - center).cross(mid - center) > 0.0 }
            }
            CurveKind::Ellipse { center: c, long, short } => {
                let (long, short) = (own(long), own(short));
                let ratio = short.length() / long.length();
                Span::Free { way: Way::Ellipse { center: on(c)?, long, ratio, ccw: long.cross(short) > 0.0 }, to }
            }
            CurveKind::Cubic { near, far } => Span::Free { way: Way::Cubic { a: on(near)?, b: on(far)? }, to },
            CurveKind::Line | CurveKind::Other(_) => Span::Line { to },
        });
    }
    Path::new(start, &spans, TOL).ok()
}

/// The circle a loop is, however many arcs it is cut in.
fn whole(of: &CutLoop, on: impl Fn(&[f64; 3]) -> Option<Point2>) -> Option<Circle> {
    let round = |e: &CutEdge| {
        let CurveKind::Circle { center, radius } = &e.kind else { return None };
        Some((on(center)?, *radius))
    };
    let (center, radius) = round(of.edges.first()?)?;
    let near =
        |e: &CutEdge| round(e).is_some_and(|(c, r)| c.distance(center) <= TOL.mm() && (r - radius).abs() <= TOL.mm());
    of.edges.iter().all(near).then(|| Circle::new(center, radius, TOL).ok())?
}
