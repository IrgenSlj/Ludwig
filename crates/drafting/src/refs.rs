//! References and the batch: a point as a value or as a snap's construction on the sheet's exact curves, and lines
//! and polylines built from a list of them with no picks.
//!
//! A construction names its curves the sheet's way, an item and a span ([`CurveRef`]), so it stays meaningful
//! after the sheet changes and can be typed by a program. [`Curves`] reads the sheet's paths where they lie (each
//! through its item's place) and resolves a reference again, bit for bit as the snap made it.

use ludwig_math::tol::Tol;
use ludwig_plane::build::arc_tangent;
use ludwig_plane::curve::{Curve, Refusal, Seg};
use ludwig_plane::path::{Path, Refused, Span};
use ludwig_plane::place::Motion;
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::model::{Body, ItemId, Place, Sheet};

/// The tolerance references resolve and segments are checked within: the model's resolution.
pub const TOL: Tol = Tol::RESOLUTION;

/// A span of a path item: the name a construction keeps for a curve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurveRef {
    pub item: ItemId,
    pub span: usize,
}

/// A point: typed as a value, or made from the sheet's curves the way a snap made it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ref {
    At(Point2),
    On(On<CurveRef>),
}

/// The sheet's exact curves where they lie, in sheet units, each with its name.
#[derive(Clone, Debug, Default)]
pub struct Curves {
    keys: Vec<CurveRef>,
    curves: Vec<Curve>,
}

impl Curves {
    /// The curves of the sheet's live path items, each through its item's place.
    pub fn of(sheet: &Sheet, tol: Tol) -> Self {
        let mut out = Self::default();
        for item in sheet.live() {
            if let Body::Path(p) = &item.body {
                out.add(&ItemId(item.meta.id.clone()), &p.path, &item.place, tol);
            }
        }
        out
    }

    /// Adds a path's spans, or its single circle at span 0. Curves that the place invalidates are left out.
    pub fn add(&mut self, item: &ItemId, path: &Path, place: &Place, tol: Tol) {
        let motion = if place.is_identity() {
            None
        } else {
            let Ok(motion) = Motion::similar(place.a, place.b, place.t) else { return };
            Some(motion)
        };
        let full = path.circle().map(Curve::Circle);
        let curves = full.as_ref().map_or_else(|| path.curves(), std::slice::from_ref);
        for (span, c) in curves.iter().enumerate() {
            if let Some(c) = motion.map_or(Some(*c), |m| m.curve(c, tol).ok()) {
                self.keys.push(CurveRef { item: item.clone(), span });
                self.curves.push(c);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.curves.len()
    }

    pub fn is_empty(&self) -> bool {
        self.curves.is_empty()
    }

    /// The curves with their indices, for [`ludwig_plane::snap::snap`].
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Curve)> {
        self.curves.iter().enumerate()
    }

    pub fn key(&self, i: usize) -> Option<&CurveRef> {
        self.keys.get(i)
    }

    pub(crate) fn curve(&self, key: &CurveRef) -> Option<Curve> {
        self.keys.iter().position(|k| k == key).map(|i| self.curves[i])
    }

    /// The point a reference makes on the curves as they are; `None` when a curve it names is gone or no longer
    /// has such a point.
    pub fn resolve(&self, r: &Ref, tol: Tol) -> Option<Point2> {
        match r {
            Ref::At(p) => Some(*p),
            Ref::On(on) => {
                let on = on.map(|r| self.keys.iter().position(|k| k == r));
                on.locate(|k| k.and_then(|i| self.curves.get(i)), None, tol)
            }
        }
    }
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
    /// The item at this index is not live on the sheet.
    Missing(usize),
    /// The motion breaks the item at this index: a span of its path, named, as a curve is refused.
    Carried(usize, Refused),
    /// A mirror carries drafted paths only, and the item at this index is not one.
    Mirrored(usize),
}

/// The points of a batch, each resolved on the curves as they are.
pub fn points(curves: &Curves, refs: &[Ref], tol: Tol) -> Result<Vec<Point2>, Fault> {
    refs.iter().enumerate().map(|(i, r)| curves.resolve(r, tol).ok_or(Fault::Unresolved(i))).collect()
}

/// One path through the points, closed back to the first when asked; closed, it takes three at least.
pub fn polyline(curves: &Curves, refs: &[Ref], closed: bool, tol: Tol) -> Result<Path, Fault> {
    polyline_with_tangents(curves, refs, closed, &[], tol)
}

/// One path with optional tangent arcs, named by zero-based indices of their end vertices.
/// For a closed path, the implicit closing vertex has index `refs.len()`.
pub fn polyline_with_tangents(
    curves: &Curves,
    refs: &[Ref],
    closed: bool,
    tangent_ends: &[u32],
    tol: Tol,
) -> Result<Path, Fault> {
    let count = refs.len() + usize::from(closed);
    if tangent_ends.first().is_some_and(|&i| i < 2)
        || tangent_ends.last().is_some_and(|&i| i as usize >= count)
        || tangent_ends.windows(2).any(|w| w[0] >= w[1])
    {
        return Err(Fault::TangentEnds);
    }
    let points = points(curves, refs, tol)?;
    let [start, rest @ ..] = points.as_slice() else { return Err(Fault::TooFew) };
    if rest.is_empty() || closed && rest.len() < 2 {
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
        let curve = link(at, to, tangent, tol).map_err(|why| {
            let refused = Refused { span: i, why };
            if tangent.is_some() { Fault::Tangent(refused) } else { Fault::Refused(refused) }
        })?;
        spans.push(span(&curve));
        previous = Some(curve);
        at = to;
    }
    Path::new(*start, &spans, tol).map_err(Fault::Refused)
}

pub(crate) fn link(from: Point2, to: Point2, tangent_to: Option<&Curve>, tol: Tol) -> Result<Curve, Refusal> {
    match tangent_to {
        Some(prev) => arc_tangent(from, prev.tangent(1.0), to, tol).map(Curve::Arc),
        None => Seg::new(from, to, tol).map(Curve::Seg),
    }
}

/// A span for a segment or arc built by `link`.
pub(crate) fn span(c: &Curve) -> Span {
    match c {
        Curve::Seg(s) => Span::Line { to: s.b() },
        Curve::Arc(a) => Span::Arc { center: a.center(), to: a.end(), ccw: a.ccw() },
        Curve::Circle(_) => unreachable!("a polyline link has endpoints"),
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
            curves.add(&id, &path, &Place::IDENTITY, tol);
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
