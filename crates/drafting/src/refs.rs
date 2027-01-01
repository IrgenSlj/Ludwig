//! The batch: lines and polylines built from a list of references with no picks. The references themselves, a
//! point as a value or as a snap's construction on the sheet's curves, are the sketchbook's ([`Ref`]), since a
//! dimension keeps them in the file.

use ludwig_book::grid::shown;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::{Item, ItemId, Place, Sheet, View};
use ludwig_book::section;
use ludwig_book::spans::SpanNames;
use ludwig_math::tol::Tol;
use ludwig_plane::build::{arc_tangent, arc_through};
use ludwig_plane::curve::{Curve, Refusal, Seg};
use ludwig_plane::path::{Path, Refused, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;

pub use ludwig_book::refs::{CurveRef, Curves, Ref};

/// The tolerance references resolve and segments are checked within: the model's resolution.
pub const TOL: Tol = Tol::RESOLUTION;

/// The active sheet’s visible curves, shared by picks and typed references.
pub(crate) fn curves(cx: &Cx) -> Curves {
    cx.active().map(|s| Curves::shown(cx.book, s, TOL)).unwrap_or_default()
}

/// A place that a call of a drawing command names, said as the hand's is: what is new lies as high as what is there at the first.
pub(crate) fn place(cx: &Cx, curves: &Curves, r: &Ref) -> Option<Point2> {
    let at = curves.resolve(r, TOL)?;
    cx.aim.saw(None, at);
    Some(at)
}

/// A `{"curve", "near"}` of a call. A path that is named without a `span` is picked at its side nearest to that place, the first of two
/// as near.
pub(crate) fn pick(value: &Value, curves: &Curves) -> Result<(CurveRef, Point2), Error> {
    let f = Fields::of(value)?;
    let (curve, near): (CurveRef, Point2) = (f.req("curve")?, f.req("near")?);
    if Fields::of(f.need("curve")?)?.get("span")?.is_some() {
        return Ok((curve, near));
    }
    let sides = curves.iter().filter_map(|(i, side)| Some((curves.key(i).filter(|key| key.item == curve.item)?, side)));
    let far = sides.filter_map(|(key, side)| Some((key, side.nearest(near)?.1.distance(near))));
    let nearest = far.min_by(|(_, a), (_, b)| a.total_cmp(b)).map(|(key, _)| key.clone());
    Ok((nearest.unwrap_or(curve), near))
}

/// The curves that a place or a pick is drawn to.
pub(crate) struct Reach<'a> {
    pub all: &'a Curves,
    /// Which of them, where it is not all.
    of: Option<Vec<usize>>,
}

impl<'a> Reach<'a> {
    /// All of these.
    pub fn all(all: &'a Curves) -> Self {
        Self { all, of: None }
    }

    /// These of the sheet in hand. In 3D it is what lies as high as the pointer is, for there what lies over or under it shows elsewhere;
    /// on a drawing it is all of them.
    pub fn own(cx: &Cx, all: &'a Curves) -> Self {
        let level = |(sheet, high): (&Sheet, f64)| {
            let lies = |item: &Item| section::height(sheet, item).is_some_and(|h| (h - high).abs() <= TOL.mm());
            // The curves stand in the order of the items.
            let (mut of, mut next) = (Vec::new(), 0);
            for item in sheet.live() {
                let first = next;
                while all.key(next).is_some_and(|key| key.item.0 == item.meta.id) {
                    next += 1;
                }
                if next > first && lies(item) {
                    of.extend(first..next);
                }
            }
            of
        };
        Self { all, of: cx.active().zip(cx.high).map(level) }
    }

    /// Each with its index among all.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &'a Curve)> + '_ {
        let mut of = self.of.as_ref().map(|of| of.iter().copied().peekable());
        self.all.iter().filter(move |(i, _)| of.as_mut().is_none_or(|of| of.next_if_eq(i).is_some()))
    }
}

/// The lines of the building's grid near a place of `sheet`, which lie on the ground: in 3D nothing over that is drawn to them.
pub(crate) fn grid(cx: &Cx, sheet: &Sheet, view: Option<&View>, at: Point2, reach: f64) -> Vec<Curve> {
    if cx.high.is_some_and(|high| high != 0.0) { Vec::new() } else { shown::near(cx.book, sheet, view, at, reach) }
}

/// Why a batch builds nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The reference at this index does not resolve.
    Unresolved(usize),
    /// A segment is refused (its index, from 0), as a curve is: a zero-length one is degenerate.
    Refused(Refused),
    /// Fewer than two points, or than three for a closed polyline; or no item to carry.
    TooFew,
    /// A tangent continuation could not construct an arc.
    Tangent(Refused),
    /// Tangent continuations need strictly increasing indices after the first segment.
    TangentEnds,
    /// An arc through a point that does not make one with the ends of its segment.
    Through(Refused),
    /// An arc through a point names no segment, or one that another arc has.
    Arcs,
    /// The item at this index is not live on the sheet.
    Missing(usize),
    /// The motion breaks the item at this index: a span of its path, named, as a curve is refused.
    Carried(usize, Refused),
    /// A mirror carries drafted paths only, and the item at this index is not one.
    Mirrored(usize),
    /// The item at this index has a shape of its own, which no scale along one axis changes.
    Uneven(usize),
}

/// The points of a batch, each resolved on the curves as they are.
pub fn points(curves: &Curves, refs: &[Ref], tol: Tol) -> Result<Vec<Point2>, Fault> {
    refs.iter().enumerate().map(|(i, r)| curves.resolve(r, tol).ok_or(Fault::Unresolved(i))).collect()
}

/// One path through the points, closed back to the first when asked; closed, it takes three at least.
pub fn polyline(curves: &Curves, refs: &[Ref], closed: bool, tol: Tol) -> Result<Path, Fault> {
    polyline_with_arcs(curves, refs, closed, &[], &[], tol)
}

/// An edge of a path that is the arc through a point on the way to its end vertex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcTo {
    pub end: u32,
    pub through: Point2,
}

impl FromJson for ArcTo {
    fn read(value: &Value) -> Result<Self, Error> {
        let f = Fields::of(value)?;
        Ok(Self { end: f.req("end")?, through: f.req("through")? })
    }
}

/// One path with optional arcs, tangent to the edge before or through a point, named by zero-based indices of their end vertices.
/// For a closed path, the implicit closing vertex has index `refs.len()`; with an arc, two points close.
pub fn polyline_with_arcs(
    curves: &Curves,
    refs: &[Ref],
    closed: bool,
    tangent_ends: &[u32],
    arcs: &[ArcTo],
    tol: Tol,
) -> Result<Path, Fault> {
    let count = refs.len() + usize::from(closed);
    if tangent_ends.first().is_some_and(|&i| i < 2)
        || tangent_ends.last().is_some_and(|&i| i as usize >= count)
        || tangent_ends.windows(2).any(|w| w[0] >= w[1])
    {
        return Err(Fault::TangentEnds);
    }
    let mut through = vec![None; count];
    for arc in arcs {
        let edge = through.get_mut(arc.end as usize).filter(|edge| edge.is_none());
        match edge.filter(|_| arc.end > 0 && !tangent_ends.contains(&arc.end)) {
            Some(edge) => *edge = Some(arc.through),
            None => return Err(Fault::Arcs),
        }
    }
    let points = points(curves, refs, tol)?;
    let [start, rest @ ..] = points.as_slice() else { return Err(Fault::TooFew) };
    if rest.is_empty() || closed && rest.len() < 2 && arcs.is_empty() {
        return Err(Fault::TooFew);
    }
    let mut at = *start;
    let mut spans = Vec::with_capacity(count - 1);
    let mut previous = None;
    let mut next = tangent_ends;
    for (i, &to) in rest.iter().chain(closed.then_some(start)).enumerate() {
        let tangent = match next {
            [end, later @ ..] if *end as usize == i + 1 => {
                next = later;
                previous.as_ref()
            }
            _ => None,
        };
        let curve = match through[i + 1] {
            Some(via) => arc_through(at, via, to, tol).map(Curve::Arc),
            None => link(at, to, tangent, tol),
        };
        let curve = curve.map_err(|why| {
            let refused = Refused { span: i, why };
            match (through[i + 1], tangent) {
                (Some(_), _) => Fault::Through(refused),
                (None, Some(_)) => Fault::Tangent(refused),
                (None, None) => Fault::Refused(refused),
            }
        })?;
        spans.push(Span::of(&curve));
        previous = Some(curve);
        at = to;
    }
    Path::new(*start, &spans, tol).map_err(Fault::Refused)
}

/// One smooth curve through the points, closed back to the first when asked; closed, it takes three at least.
pub fn smooth(curves: &Curves, refs: &[Ref], closed: bool, tol: Tol) -> Result<Path, Fault> {
    let points = points(curves, refs, tol)?;
    if points.len() < 2 || closed && points.len() < 3 {
        return Err(Fault::TooFew);
    }
    ludwig_plane::smooth::smooth(&points, closed, tol).map_err(Fault::Refused)
}

pub(crate) fn link(from: Point2, to: Point2, tangent_to: Option<&Curve>, tol: Tol) -> Result<Curve, Refusal> {
    match tangent_to {
        Some(prev) => arc_tangent(from, prev.tangent(1.0), to, tol).map(Curve::Arc),
        None => Seg::new(from, to, tol).map(Curve::Seg),
    }
}

/// A path per segment, each from the point before. A later reference may name a segment made before it, by the id
/// `id` gave it: the curves take each segment as it is made.
pub fn lines(
    curves: &mut Curves,
    refs: &[Ref],
    mut id: impl FnMut() -> ItemId,
    tol: Tol,
) -> Result<Vec<(ItemId, Path)>, Fault> {
    let mut out = Vec::new();
    let mut last = None;
    for (i, r) in refs.iter().enumerate() {
        let to = curves.resolve(r, tol).ok_or(Fault::Unresolved(i))?;
        if let Some(from) = last {
            let path = segment(from, to, tol).map_err(|why| Fault::Refused(Refused { span: out.len(), ..why }))?;
            let id = id();
            curves.add(&id, &path, &SpanNames::default(), &Place::IDENTITY, tol);
            out.push((id, path));
        }
        last = Some(to);
    }
    if out.is_empty() {
        return Err(Fault::TooFew);
    }
    Ok(out)
}

/// One segment as a path; a zero-length one is refused.
pub fn segment(from: Point2, to: Point2, tol: Tol) -> Result<Path, Refused> {
    Path::new(from, &[Span::Line { to }], tol)
}
