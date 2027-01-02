//! The sections and elevations of the book, cut: each loop an exact path in the section's own x and y, as the book keeps it.

use ludwig_book::edit::{self, Follower};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Book, PartId, Sheet, SheetId};
use ludwig_book::placed::Seen;
use ludwig_book::section::{self, Asked, Built, Bulk, Cut, Left, Loop, Shows, Side, views};
use ludwig_book::{Point2, Vec2};
use ludwig_geometry::kernel::{CurveKind, KernelAdapter, SectionPlane};
use ludwig_geometry::placement::Placement;
use ludwig_math::effort::Effort;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{Path, Span};

use crate::region::Refusal;
use crate::section::{CutEdge, CutLoop};
use crate::solids::{Out, Placed, Solids};

const TOL: Tol = Tol::RESOLUTION;

/// What a session's book is brought up with after each change (`ludwig_book::edit::Follower`), on `kernel`.
pub fn follower(kernel: Box<dyn KernelAdapter>) -> Follower {
    let mut solids = Solids::new(kernel);
    edit::follower(move |book, asked| {
        solids.follow(book);
        Some(solids.built(book, asked))
    })
}

impl Solids {
    /// What this engine says of `book` as of the last [`Solids::follow`]: its solids, the parts with none, and what is `asked`
    /// beside; or, where nothing is, its views, which take the longest by far.
    pub fn built(&mut self, book: &Book, asked: Option<&Asked>) -> Built {
        // After each edit that changes a line of a view, so with no more than that.
        if let Some(asked) = asked.filter(|asked| !asked.lines.is_empty()) {
            return Built { behind: self.behind(&asked.lines), ..Built::default() };
        }
        if let Some(views) = asked.and_then(|asked| asked.views.as_ref()) {
            let mut effort = asked.and_then(|asked| asked.effort).map_or_else(Effort::all, Effort::of);
            return self.drawn(book, |id| views.contains(id), &mut effort);
        }
        let left = |(part, made): &(_, Result<_, Refusal>)| {
            Some(Left { part: Clone::clone(part), why: made.as_ref().err()?.detail.clone() })
        };
        let left = self.parts().iter().filter_map(left).collect();
        let solid = |(part, made): &(_, Result<Placed, _>)| made.as_ref().ok().map(|placed| bulk(part, placed));
        let solids = self.parts().iter().filter_map(solid).collect();
        let held = asked.map_or_else(Vec::new, |a| a.points.iter().map(|p| self.held(*p)).collect());
        let against = asked.map_or_else(Vec::new, |a| self.against(&a.against));
        let Built { cuts, looks, .. } =
            if asked.is_none() { self.drawn(book, |_| true, &mut Effort::all()) } else { Built::default() };
        Built { left, solids, cuts, looks, held, against, apart: self.apart(book), ..Built::default() }
    }

    /// Every live view of `book`, drawn from the solids as of the last [`Solids::follow`].
    pub fn cuts(&mut self, book: &Book) -> Vec<Cut> {
        self.drawn(book, |_| true, &mut Effort::all()).cuts
    }

    /// The live views of `book` that are `asked` for, drawn from the solids, and where the others stand, with those that take more than this
    /// `effort`: they go on when they are asked for again.
    fn drawn(&mut self, book: &Book, asked: impl Fn(&SheetId) -> bool, effort: &mut Effort) -> Built {
        let mut built = Built::default();
        for view in views(book) {
            let id = view.0.id();
            if let Some(cut) = (asked(&id) && !effort.is_spent()).then(|| self.one(book, view, effort)).flatten() {
                built.looks.extend(self.look(&id).filter(|_| view.2.beyond && cut.why.is_none()));
                built.cuts.push(cut);
            } else if let Some(side) = section::standing(book, view.0).filter(|side| *side != Side::Top) {
                let stands = self.stands(side, view.2.seen, &Out::of(book, view.0.head.left_out()));
                built.stands.extend(stands.map(|frame| (id, frame)));
            }
        }
        self.elevations.retain(|id, _| book.sheet(id).is_some_and(|s| !s.head.meta.deleted));
        built
    }

    fn one(&mut self, book: &Book, (sheet, frame, shows): (&Sheet, &Frame, Shows), effort: &mut Effort) -> Option<Cut> {
        let side = section::standing(book, sheet);
        let out = Out::of(book, sheet.head.left_out());
        let stood = side.and_then(|side| self.stands(side, shows.seen, &out));
        let (sheet, ground, frame) = (sheet.id(), frame, stood.as_ref().unwrap_or(frame));
        let beyond = if shows.beyond { self.elevation(&sheet, frame, &out, effort)? } else { Ok(Vec::new()) };
        let none = |why: Refusal| (Vec::new(), Some(why.detail));
        let (loops, uncut) = self.cut(frame, shows.beyond, &out).map_or_else(none, |loops| (loops, None));
        // What lies beyond may be refused where the cut is not: then the cut is there, and why the rest is not.
        let (mut lines, unseen) = match &uncut {
            None => beyond.map_or_else(|e| (Vec::new(), Some(e.detail)), |l| (l, None)),
            Some(_) => (Vec::new(), None),
        };
        lines.retain(|l| shows.hidden || !l.hidden);
        if side == Some(Side::Top) {
            // Its drawing lies on the ground, however high the eye is.
            let high = |frame: &Frame| frame.to_world(Point2::ORIGIN).map_or(0.0, |p| p.z);
            let eye = high(frame) - high(ground);
            lines.iter_mut().filter_map(|l| l.depth.as_mut()).for_each(|depth| *depth += eye);
        }
        let moves = stood.filter(|_| side != Some(Side::Top));
        Some(Cut { sheet, frame: moves, loops, lines, why: uncut.or(unseen) })
    }

    /// The view and the number of what it shows of the solids, which stand before what is drawn there; `None` where none is seen.
    fn look(&self, sheet: &SheetId) -> Option<(SheetId, u32)> {
        let drawn = self.elevations.get(sheet).filter(|drawn| drawn.lines.as_ref().is_ok_and(|l| !l.is_empty()))?;
        Some((sheet.clone(), drawn.look))
    }

    /// Where a view that every project has stands: by the box round all that is seen, on the project's axes. `None` with nothing to see.
    fn stands(&self, side: Side, seen: Seen, out: &Out) -> Option<Frame> {
        let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for (part, placed) in self.parts().iter().filter_map(|(part, made)| Some((part, made.as_ref().ok()?))) {
            let (low, high) = (placed.shape.measures.min, placed.shape.measures.max);
            for (stood, corner) in
                placed.places.iter().filter(|s| !out.hides(part, s)).flat_map(|s| (0..8).map(move |c| (s, c)))
            {
                let own = std::array::from_fn(|i| if corner >> i & 1 == 0 { low[i] } else { high[i] });
                let p = stood.at.transform_point(<[f64; 3]>::into(own)).to_array();
                for i in 0..3 {
                    (min[i], max[i]) = (min[i].min(p[i]), max[i].max(p[i]));
                }
            }
        }
        let all = [min, max].map(|[x, y, z]| ludwig_book::Point3::new(x, y, z));
        (min[0] <= max[0]).then(|| side.plane(seen, all))
    }

    /// A view that shows what lies `through` its plane is cut where a part reaches through; one that begins there is only seen.
    fn cut(&mut self, frame: &Frame, through: bool, out: &Out) -> Result<Vec<Loop>, Refusal> {
        let Frame::Plane { origin, u, v } = *frame else {
            return Err(Refusal::new("not_a_plane", "a section cuts by a plane"));
        };
        // A cut keeps the solid on the side its normal points to: what lies behind the plane as it is looked at.
        let into = v.cross(u);
        let plane = SectionPlane { origin: [origin.x, origin.y, origin.z], normal: [into.x, into.y, into.z] };
        let section = self.section_of(&plane, through, out)?;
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

/// What is told of a part's solid. Where it stands askew its box is that of its corners, which is right while all its edges are straight.
fn bulk(part: &PartId, placed: &Placed) -> Bulk {
    let (shape, own) = (&placed.shape, &placed.shape.measures);
    // Each of its own axes lies along one of the project's.
    let square = |at: &Placement| at.basis().to_cols_array().iter().all(|n| n.abs().min((1.0 - n.abs()).abs()) < 1e-9);
    let straight = !shape.edges.is_empty() && shape.edges.iter().all(|e| e.kind == CurveKind::Line);
    let known = straight || placed.places.iter().all(|s| square(&s.at));
    let mut room =
        [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for stood in &placed.places {
        let mut take = |p: [f64; 3]| {
            let p = stood.at.transform_point(p.into()).to_array();
            for i in 0..3 {
                room[i] = room[i].min(p[i]);
                room[i + 3] = room[i + 3].max(p[i]);
            }
        };
        if square(&stood.at) {
            take(own.min);
            take(own.max);
        } else {
            shape.edges.iter().flat_map(|e| [e.start, e.end]).for_each(&mut take);
        }
    }
    let room = (known && !placed.places.is_empty()).then_some(room);
    let (volume, surface) = (own.volume_mm3, Some(own.area_mm2));
    Bulk { part: part.clone(), volume, surface, room, pieces: shape.pieces }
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
