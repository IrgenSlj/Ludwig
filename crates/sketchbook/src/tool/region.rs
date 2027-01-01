//! Closed regions on a sheet: what a tap with the hatch tool hatches, and what a circle or a window hatch takes.
//!
//! A region is bounded by an item that closes on itself: a closed line, a hatch's outer ring, or a stroke whose ends
//! meet. A tap picks the smallest such ring around it, or with Tab a larger one; closed rings inside the chosen one,
//! and not around the tap, become its holes. A sweep takes from every ring's region, the outermost rings inside it
//! as its holes, so nested regions tile without overlap. Rings come from the derived cache, so they are placed and
//! traced once per item state.

use super::Cx;
use crate::Point2;
use ludwig_book::cut::{self, Rect};
use ludwig_book::hit::{Bounds, Shape, Take, Window, segment_segment, winding};
use ludwig_book::model::{Body, Fill, Hatch, Item, ItemId, Path, Place, SheetKind};
use ludwig_book::tape;
use ludwig_math::area::polygon_area;
use ludwig_math::tol::Tol;
use ludwig_plane::nest::{Lies, Outline, outermost};
use ludwig_plane::place::Motion;

const TOL: Tol = Tol::RESOLUTION;

/// How near a stroke's ends must be, in screen px, for it to close a region.
const CLOSE_PX: f64 = 12.0;

/// A closed region: an outer ring and the rings cut out of it, in sheet units.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub boundary: Vec<Point2>,
    pub holes: Vec<Vec<Point2>>,
}

/// A closed ring of the sheet: its corners, a bow in short chords, and the exact outline they stand for.
struct Ring {
    points: Vec<Point2>,
    outline: Outline,
}

/// The exact outline of a placed path.
fn laid(path: &Path, place: Place) -> Option<Outline> {
    let path = Motion::similar(place.a, place.b, place.t).ok()?.path(&path.path, TOL).ok()?;
    Outline::of(path.curves(), TOL)
}

/// The ring a derived shape closes, if it does.
fn ring(shape: &Shape, tol: f64) -> Option<Ring> {
    let mut exact = None;
    let mut ring: Vec<Point2> = match shape {
        Shape::Line(nodes) => {
            let (first, last) = (nodes.first()?.at, nodes.last()?.at);
            if first.distance(last) > tol {
                return None;
            }
            nodes.iter().map(|n| n.at).collect()
        }
        Shape::Path { path, place, .. } => {
            if path.path.start().distance(path.path.end()) * place.scale() > tol {
                return None;
            }
            exact = laid(path, *place);
            ludwig_book::outline::path_points(path).into_iter().map(|at| place.apply(at)).collect()
        }
        Shape::Area(rings) | Shape::Edge(rings) => rings.first()?.clone(),
        // A line round corners goes on from one to the next. A stroke that went on over another paper closes nothing on this one, and what a view shows is hatched on its
        // figure's sheet.
        Shape::Stretches(all) if all.windows(2).all(|w| w[0].nodes.last() == w[1].nodes.first()) => {
            let at: Vec<Point2> = all.iter().flat_map(|s| &s.nodes).map(|n| n.at).collect();
            if at.first()?.distance(*at.last()?) > tol {
                return None;
            }
            at
        }
        Shape::Quad(_) | Shape::Stretches(_) | Shape::Seen(_) | Shape::Framed(..) => return None,
    };
    if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
        ring.pop();
    }
    if ring.len() < 3 || polygon_area(&ring) == 0.0 {
        return None;
    }
    let outline = exact.or_else(|| Outline::through(&ring, TOL))?;
    Some(Ring { points: ring, outline })
}

/// Whether a line drawn round has hardly anything inside it: less than some 4 px across, as where a hand pulled straight.
pub fn sliver(ring: &[Point2], units_per_px: f64) -> bool {
    const LEAST_PX: f64 = 4.0;
    let round: f64 = (0..ring.len()).map(|i| ring[i].distance(ring[(i + 1) % ring.len()])).sum();
    2.0 * polygon_area(ring).abs() < LEAST_PX * units_per_px * round
}

fn inside(ring: &[Point2], p: Point2) -> bool {
    winding(p, ring) != 0
}

/// Every closed ring on the sheet, and for a sketch those of what shows under it: it is hatched there, and what lies under it stays
/// as it is (V278).
fn rings(cx: &mut Cx) -> Vec<Ring> {
    let tol = CLOSE_PX * cx.units_per_px;
    let Some(sheet) = cx.book.sheet(cx.sheet) else { return Vec::new() };
    let below = cx.book.shown(cx.sheet).take_while(|s| s.head.meta.id != sheet.head.meta.id);
    let below = below.filter(|_| sheet.head.kind == SheetKind::Trace);
    let mut all = Vec::new();
    for s in below.chain([sheet]) {
        let id = s.id();
        // A tape is no shape: a hatch in it would show nowhere.
        all.extend(
            s.live()
                .filter(|item| !tape::is(item))
                .filter_map(|item| ring(&cx.cache.get(cx.book, &id, item).shape, tol)),
        );
    }
    all
}

/// The corners and the area of a ring.
type Extent = (Bounds, f64);

fn extent(ring: &[Point2]) -> Option<Extent> {
    Some((Bounds::of(ring.iter().copied())?, polygon_area(ring).abs()))
}

/// Whether two rings lie on each other, but for what a change of the pen does to a drawn line.
fn alike(a: &Extent, b: &Extent) -> bool {
    const SHARE: f64 = 0.02;
    let near = SHARE * (a.0.max - a.0.min).length();
    let corners = [(a.0.min, b.0.min), (a.0.max, b.0.max)];
    corners.iter().all(|(p, q)| p.distance(*q) <= near) && (a.1 - b.1).abs() <= SHARE * a.1.max(b.1)
}

/// What goes where the `picked` go though it is not picked itself: the light hatches laid in a picked outline, and the
/// outline a picked one lies in with all that is laid in it. Paper and prints are things of their own.
pub(super) fn along(cx: &mut Cx, picked: &[ItemId]) -> Vec<ItemId> {
    let Some(sheet) = cx.book.sheet(cx.sheet) else { return Vec::new() };
    let id = |item: &Item| ItemId(item.meta.id.clone());
    let fill = |item: &&Item| matches!(&item.body, Body::Hatch(Hatch { fill: Fill::Pattern(_), .. }));
    let laid: Vec<(ItemId, Extent)> = sheet
        .live()
        .filter(fill)
        .filter_map(|item| {
            let Body::Hatch(h) = &item.body else { return None };
            let ring: Vec<Point2> = h.boundary.iter().map(|p| item.place.apply(*p)).collect();
            Some((id(item), extent(&ring)?))
        })
        .collect();
    let mut out: Vec<ItemId> = Vec::new();
    if laid.is_empty() {
        return out;
    }
    let tol = CLOSE_PX * cx.units_per_px;
    for item in sheet.live().filter(|item| !matches!(item.body, Body::Hatch(_))) {
        let Some(ring) = ring(&cx.cache.get(cx.book, cx.sheet, item).shape, tol) else { continue };
        let Some(round) = extent(&ring.points) else { continue };
        let set = laid.iter().filter(|(_, e)| alike(&round, e)).map(|(id, _)| id.clone());
        let set: Vec<ItemId> = set.chain([id(item)]).collect();
        if set.len() > 1 && set.iter().any(|id| picked.contains(id)) {
            out.extend(set.into_iter().filter(|id| !picked.contains(id)));
        }
    }
    // Nobody picked these, so one that is locked just stays.
    out.retain(|id| sheet.item(id).and_then(|i| cx.book.layer_of(i)).is_none_or(|l| !l.def.locked));
    out
}

impl Region {
    /// The region a tap at `p` hatches, if any: the smallest around it.
    pub fn at(cx: &mut Cx, p: Point2) -> Option<Region> {
        Self::around(cx, p).into_iter().next()
    }

    /// Every region around `p`, smallest first: the candidates when closed shapes overlap or nest.
    pub fn around(cx: &mut Cx, p: Point2) -> Vec<Region> {
        let all = rings(cx);
        let mut outers: Vec<&Ring> = all.iter().filter(|r| r.outline.holds(p)).collect();
        ludwig_math::sorted::sort_by(&mut outers, |a, b| {
            polygon_area(&a.points).abs().total_cmp(&polygon_area(&b.points).abs())
        });
        outers.dedup_by(|a, b| a.points == b.points);
        outers.into_iter().map(|outer| Self::with_holes(&all, outer, Some(p))).collect()
    }

    /// Every region on the sheet, one per distinct closed ring: what a circle or a window hatch takes from.
    pub fn all(cx: &mut Cx) -> Vec<Region> {
        let mut all: Vec<Ring> = Vec::new();
        for r in rings(cx) {
            if !all.iter().any(|a| a.points == r.points) {
                all.push(r);
            }
        }
        all.iter().map(|outer| Self::with_holes(&all, outer, None)).collect()
    }

    /// The region inside `outer`: of the rings that lie in it, and not around `p`, the outermost are its holes, also
    /// those that share its edge or each other's.
    fn with_holes(all: &[Ring], outer: &Ring, p: Option<Point2>) -> Region {
        let (mut within, mut outlines) = (Vec::new(), Vec::new());
        for r in all {
            if matches!(r.outline.lies(&outer.outline, TOL), Lies::In { .. }) && !p.is_some_and(|p| r.outline.holds(p))
            {
                within.push(&r.points);
                outlines.push(&r.outline);
            }
        }
        let holes = (0..within.len()).filter(|&i| outermost(&outlines, i, TOL)).map(|i| within[i].clone()).collect();
        Region { boundary: outer.points.clone(), holes }
    }

    fn rings(&self) -> impl Iterator<Item = &Vec<Point2>> {
        std::iter::once(&self.boundary).chain(&self.holes)
    }

    fn edges(&self) -> impl Iterator<Item = (Point2, Point2)> {
        self.rings().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])))
    }

    /// Whether `p` lies in the region: inside its boundary and in none of its holes.
    pub fn holds(&self, p: Point2) -> bool {
        self.rings().filter(|r| inside(r, p)).count() % 2 == 1
    }

    /// Whether the circle of radius `r` swept from `a` to `b` reaches into the region: its centre is in it, or its
    /// edge comes within `r` of the path.
    pub fn swept(&self, a: Point2, b: Point2, r: f64) -> bool {
        self.holds(a) || self.edges().any(|(p, q)| segment_segment(p, q, a, b) <= r)
    }

    /// Whether the window takes the region: dragged right, when its boundary lies wholly inside; dragged left, when
    /// a corner of the window lies in the region or an edge of the region crosses the window.
    pub fn taken_by(&self, w: &Window) -> bool {
        let b = w.bounds();
        match w.take() {
            Take::Inside => w.takes(&self.boundary),
            Take::Touch => self.holds(b.min) || self.edges().any(|(p, q)| cut::span(&Rect(b), p, q).is_some()),
        }
    }
}
