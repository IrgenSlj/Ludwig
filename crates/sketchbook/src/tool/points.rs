//! The points of what is picked (V442): the ends and corners of a line, the middle of each straight piece, the centre of a circle or
//! an arc, the points a smooth curve was drawn by, and the corners of a solid as a view sees it. They show where one thing alone is
//! picked (V446), on a flat view and not in a sketch, until it is said otherwise: of that thing, of the view, or for all views, the
//! nearest first. They are marks on the screen: of one size at any zoom, and on no print.

use super::Things;
use crate::{Point2, Vec2};
use ludwig_book::json::names;
use ludwig_book::model::{Body, Item, ItemId, PartId, Place, SheetId, SheetKind};
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_math::sorted::sort_by;
use ludwig_plane::curve::{Curve, Way};
use ludwig_plane::path::Path;

/// How wide the square of a point is, px.
const WIDE: f64 = 7.0;
/// Two that are nearer than this, across or down, would touch, px.
const APART: f64 = 9.0;
/// Two ends of a solid's lines that are one corner, mm.
const SAME: f64 = 1e-3;

/// Where points show as long as nothing is said of the view or of the thing. Kept with the person's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointsOn {
    /// On every drawing that is no sketch.
    #[default]
    Flat,
    All,
    Off,
}

names!(PointsOn { Flat: "flat", All: "all", Off: "off" });

/// One thing of which it can be said: a line of a drawing, or a solid with all its places.
#[derive(Clone, Debug, PartialEq, Eq)]
enum One {
    Line(SheetId, ItemId),
    Solid(PartId),
}

impl One {
    /// What is picked, with `hand` the drawing in hand; `None` for nothing or several things.
    fn of(hand: &SheetId, picked: &Things) -> Option<Self> {
        match (&picked.items[..], &picked.away[..], &picked.solids[..]) {
            ([id], [], []) => Some(Self::Line(hand.clone(), id.clone())),
            ([], [(of, id)], []) => Some(Self::Line(of.clone(), id.clone())),
            ([], [], [(part, _)]) => Some(Self::Solid(part.clone())),
            _ => None,
        }
    }
}

/// What was said of single views and things, for as long as the project is open. 3D is the view that is no drawing.
#[derive(Clone, Debug, Default)]
pub struct Points {
    views: Vec<(Option<SheetId>, bool)>,
    things: Vec<(One, bool)>,
    /// How many sheet units a px was as the view in hand drew them last; none where it showed none.
    drawn: Option<f64>,
}

impl Points {
    /// Whether the one thing that is picked always shows its points, or never, or says nothing of it; `None` where it is not one.
    pub fn of_picked(&self, hand: &SheetId, picked: &Things) -> Option<Option<bool>> {
        let one = One::of(hand, picked)?;
        Some(self.things.iter().find(|(of, _)| *of == one).map(|(_, on)| *on))
    }

    pub fn forget_view(&mut self, view: Option<&SheetId>) {
        self.views.retain(|(of, _)| of.as_ref() != view);
    }

    pub fn set_view(&mut self, view: Option<SheetId>, on: bool) {
        self.forget_view(view.as_ref());
        self.views.push((view, on));
    }

    /// Says it of the one thing that is picked; false where it is not one.
    pub fn set_picked(&mut self, hand: &SheetId, picked: &Things, on: Option<bool>) -> bool {
        let Some(one) = One::of(hand, picked) else { return false };
        self.things.retain(|(of, _)| *of != one);
        self.things.extend(on.map(|on| (one, on)));
        true
    }

    /// The view in hand shows them at this many sheet units to a px, or not: whether that is news.
    pub fn turned(&mut self, now: Option<f64>) -> bool {
        std::mem::replace(&mut self.drawn, now) != now
    }

    /// Whether the view shows points, as far as nothing is said of a thing. `rests`: it is a sketch or 3D, which wait to be asked.
    pub fn on_view(&self, view: Option<&SheetId>, all: PointsOn, rests: bool) -> bool {
        let said = self.views.iter().find(|(of, _)| of.as_ref() == view);
        said.map_or(all == PointsOn::All || all == PointsOn::Flat && !rests, |(_, on)| *on)
    }

    /// Whether what is picked shows its points in a view, given as [`Self::on_view`] takes it.
    pub fn show(
        &self,
        hand: &SheetId,
        picked: &Things,
        (view, all, rests): (Option<&SheetId>, PointsOn, bool),
    ) -> bool {
        let of = self.of_picked(hand, picked);
        of.is_some_and(|said| said.unwrap_or_else(|| self.on_view(view, all, rests)))
    }
}

/// A point of the line that is picked, which a hand took hold of.
#[derive(Clone, Debug, PartialEq)]
pub struct Pull {
    pub of: ItemId,
    pub at: Point2,
    /// The ends and corners that go with it: itself, or those of the piece it is the middle or the centre of. None where the whole line
    /// goes, which Move does.
    pub takes: Option<Vec<Point2>>,
}

impl Pull {
    /// The point of this line that shows nearest to `at`, no farther than `reach`; a solid's are no line's to pull.
    pub(crate) fn of(item: &Item, at: Point2, reach: f64, units_per_px: f64) -> Option<Self> {
        let Body::Path(body) = &item.body else { return None };
        let mut marks = Marks::default();
        marks.take(item);
        let near = |p: &Point2| p.distance(at);
        let found = marks.clear(units_per_px).into_iter().filter(|p| near(p) <= reach);
        let at = found.min_by(|a, b| near(a).total_cmp(&near(b)))?;
        Some(Self { of: ItemId(item.meta.id.clone()), at, takes: taken_by(&body.path, item.place, at) })
    }
}

/// What goes with the point of a path at `at`; none where that is all of it.
fn taken_by(path: &Path, place: Place, at: Point2) -> Option<Vec<Point2>> {
    if path.circle().is_some() || path.ellipse().is_some() {
        return None; // it has no point but its centre
    }
    let ends = |c: &Curve| c.ends().map(|(a, b)| [place.apply(a), place.apply(b)]);
    let pieces = || path.curves().iter().filter_map(|c| Some((c, ends(c)?)));
    if pieces().any(|(_, ends)| ends.contains(&at)) {
        return Some(vec![at]);
    }
    let of = |c: &Curve| inner(c).is_some_and(|p| place.apply(p) == at);
    let takes: Vec<Point2> = pieces().filter(|(c, _)| of(c)).flat_map(|(_, ends)| ends).collect();
    pieces().any(|(_, ends)| ends.iter().any(|p| !takes.contains(p))).then_some(takes)
}

/// Whether a sheet is a sketch, whatever is in hand.
pub(crate) fn is_sketch(kind: SheetKind, layered: bool) -> bool {
    !layered || kind == SheetKind::Trace
}

/// The points of what is picked, as its lines are gone through.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    /// Its ends and corners.
    ends: Vec<Point2>,
    /// The middles of its straight pieces and its centres, which stand back where there is no room.
    rest: Vec<Point2>,
    /// Of a solid: each end of a line with the way the line goes there, nothing for one that bends.
    lines: Vec<(Point2, Option<Vec2>)>,
}

impl Marks {
    /// Those of a thing that is picked by itself.
    pub fn take(&mut self, item: &Item) {
        let place = item.place;
        match &item.body {
            Body::Line(line) => {
                let next = line.vertices.iter().skip(1).chain(line.closed.then(|| line.vertices.first()).flatten());
                self.ends.extend(line.vertices.iter().map(|p| place.apply(*p)));
                self.rest.extend(line.vertices.iter().zip(next).map(|(a, b)| place.apply(a.lerp(*b, 0.5))));
            }
            Body::Path(body) => self.path(&body.path, place),
            _ => {}
        }
    }

    fn path(&mut self, path: &Path, place: Place) {
        let round = path.circle().map(|c| c.center()).or_else(|| path.ellipse().and_then(|e| centre(&Curve::Free(e))));
        if let Some(centre) = round {
            return self.rest.push(place.apply(centre));
        }
        self.ends.push(place.apply(path.start()));
        for curve in path.curves() {
            self.ends.extend(curve.ends().map(|(_, to)| place.apply(to)));
            self.rest.extend(inner(curve).map(|p| place.apply(p)));
        }
    }

    /// Those of a line that a solid has on the view.
    pub fn take_solid(&mut self, item: &Item) {
        let Body::Path(body) = &item.body else { return };
        for curve in body.path.curves() {
            let Some((from, to)) = curve.ends() else { continue };
            let ends = [from, to].map(|p| item.place.apply(p));
            let way = matches!(curve, Curve::Seg(_)).then(|| ends[1] - ends[0]);
            self.lines.extend(ends.map(|p| (p, way)));
        }
    }

    /// The corners of a solid: where two of its lines meet and do not go on straight.
    fn corners(&mut self) {
        sort_by(&mut self.lines, |(a, _), (b, _)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        let mut met: Vec<(Point2, Option<Vec2>, bool)> = Vec::new();
        let mut first = 0;
        for (at, way) in std::mem::take(&mut self.lines) {
            while met.get(first).is_some_and(|(p, ..)| at.x - p.x > SAME) {
                first += 1;
            }
            let here = met[first..].iter_mut().find(|(p, ..)| p.distance(at) <= SAME);
            match here {
                Some((_, was, corner)) => {
                    *corner |= match (*was, way) {
                        (Some(a), Some(b)) => a.cross(b).abs() > 1e-6 * a.length() * b.length(),
                        (None, None) => false,
                        _ => true,
                    }
                }
                None => met.push((at, way, false)),
            }
        }
        self.ends.extend(met.into_iter().filter(|(.., corner)| *corner).map(|(at, ..)| at));
    }

    /// Those that stand clear of each other at this many sheet units to a px: of two ends that would touch neither shows, and a
    /// middle or a centre gives way to an end.
    fn clear(mut self, units_per_px: f64) -> Vec<Point2> {
        self.corners();
        let near = APART * units_per_px;
        let mut all: Vec<(Point2, bool)> = self.ends.into_iter().map(|p| (p, true)).collect();
        all.extend(self.rest.into_iter().map(|p| (p, false)));
        sort_by(&mut all, |(a, _), (b, _)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        // The last point of a closed line is its first.
        all.dedup_by(|(a, end), (b, was)| {
            let same = a == b;
            *was |= same && *end;
            same
        });
        let mut free = vec![true; all.len()];
        for (i, (a, end)) in all.iter().enumerate() {
            for (j, (b, other)) in all.iter().enumerate().skip(i + 1) {
                if b.x - a.x >= near {
                    break;
                }
                if (b.y - a.y).abs() < near {
                    free[i] &= *end && !other;
                    free[j] &= *other && !end;
                }
            }
        }
        all.into_iter().zip(free).filter(|(_, free)| *free).map(|((p, _), _)| p).collect()
    }

    /// All of them, wherever they lie.
    fn all(self) -> Vec<Point2> {
        self.ends.into_iter().chain(self.rest).collect()
    }

    /// The squares that show them, moved by `by`.
    pub fn parts(self, units_per_px: f64, by: Vec2) -> Option<Part> {
        let half = WIDE / 2.0 * units_per_px;
        let square = |p: Point2| {
            [(-half, -half), (half, -half), (half, half), (-half, half)].map(|(x, y)| p + by + Vec2::new(x, y)).to_vec()
        };
        let rings: Vec<_> = self.clear(units_per_px).into_iter().map(square).collect();
        (!rings.is_empty()).then_some(Part { geom: Geom::Rings(rings), colour: SELECT })
    }
}

/// The points of a line, for a view that says itself which stand clear.
pub(crate) fn points_of(item: &Item) -> Vec<Point2> {
    let mut marks = Marks::default();
    marks.take(item);
    marks.all()
}

/// The point of a piece that is not at its ends: the middle of a straight one, or what an arc turns about.
fn inner(curve: &Curve) -> Option<Point2> {
    if let Curve::Seg(_) = curve { Some(curve.at(0.5)) } else { centre(curve) }
}

/// What an arc turns about.
fn centre(curve: &Curve) -> Option<Point2> {
    match curve {
        Curve::Seg(_) => None,
        Curve::Arc(a) => Some(a.center()),
        Curve::Circle(c) => Some(c.center()),
        Curve::Free(f) => match f.way() {
            Way::Ellipse { center, .. } => Some(center),
            _ => None,
        },
    }
}
