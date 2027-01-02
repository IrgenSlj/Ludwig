//! Where an edge goes through a surface: every place it reaches it, for the faces' check to ask whether the face is there.

use crate::ball::pierced;
use crate::body::Course;
use crate::draft::{Cylinder, Surface, Turned};
use crate::fitted;
use crate::oval;
use crate::rising::helix_meets;
use ludwig_math::curve::{Arc3, Circle2, Line2};
use ludwig_math::intersect::{Hits2, PlaneCircle, circle_circle_2d, line_circle_2d, plane_circle};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3};

/// How an edge meets a surface.
pub(crate) enum Way {
    /// It keeps to the surface, all along.
    On,
    /// It reaches it in these places alone, if any.
    At(Vec<Point3>),
    /// A round surface, and an edge that lies neither level nor in one plane with its axis.
    Unjudged,
}

fn hits(h: Hits2) -> Option<[Option<Point2>; 2]> {
    match h {
        Hits2::Coincident => None,
        Hits2::None => Some([None, None]),
        Hits2::Tangent(p) => Some([Some(p), None]),
        Hits2::Two(p, q) => Some([Some(p), Some(q)]),
    }
}

/// Where the edge meets the surface within `limit`.
pub(crate) fn meets(edge: &Course, surface: &Surface, limit: f64) -> Way {
    // Twice the finest tolerance at the least, one at the most: always one.
    let tol = Tol::new(limit.min(1.0)).unwrap_or(Tol::RESOLUTION);
    let known = match (edge, surface) {
        (_, Surface::Rising(r)) => Some(r.meets(edge, limit, tol)),
        (Course::Helix(h), _) => Some(helix_meets(h, surface, limit)),
        (Course::Oval(arc), _) => Some(oval::meets(arc, surface, limit)),
        (Course::Fitted(f), _) => Some(fitted::meets(f, surface, limit)),
        _ => None,
    };
    if let Some(found) = known {
        return match found {
            None => Way::Unjudged,
            Some(None) => Way::On,
            Some(Some(all)) => Way::At(all.into_iter().filter(|p| edge.distance(*p) <= limit).collect()),
        };
    }
    let all = match (edge, surface) {
        (Course::Straight([a, b]), Surface::Plane(p)) => {
            let [da, db] = [a, b].map(|q| p.signed_distance(*q));
            if da.abs() <= limit && db.abs() <= limit {
                return Way::On;
            }
            [(da * db < 0.0).then(|| a.lerp(*b, da / (da - db))), None]
        }
        (Course::Round(arc), Surface::Plane(p)) => match plane_circle(p, &arc.circle, tol) {
            PlaneCircle::Contained => return Way::On,
            PlaneCircle::None => [None, None],
            PlaneCircle::Tangent { at, .. } => [Some(at), None],
            PlaneCircle::Two { at: (a, b), .. } => [Some(a), Some(b)],
        },
        (Course::Straight([a, b]), Surface::Cylinder(c)) => match along(c, *a, *b, tol) {
            Some(places) => places,
            None => return Way::On,
        },
        (Course::Round(arc), Surface::Cylinder(c)) => {
            let (low, high) = arc.reach(c.axis.z().vec());
            if high - low > limit {
                return match about(&c.turned(), edge, limit, tol) {
                    Way::Unjudged => upright(c, arc, limit, tol).unwrap_or(Way::Unjudged),
                    known => known,
                };
            }
            let center = c.axis.to_local(arc.circle.frame.origin);
            let of_arc = Circle2 { center: Point2::new(center.x, center.y), radius: arc.circle.radius };
            let own = Circle2 { center: Point2::ORIGIN, radius: c.radius };
            let Some(flat) = hits(circle_circle_2d(&own, &of_arc, tol)) else { return Way::On };
            flat.map(|q| q.map(|q| c.axis.to_world(Point3::new(q.x, q.y, center.z))))
        }
        (_, Surface::Turned(t)) => return about(t, edge, limit, tol),
        (Course::Oval(_) | Course::Helix(_) | Course::Fitted(_), _) | (_, Surface::Rising(_)) => {
            unreachable!("asked above")
        }
    };
    let all = all.into_iter().flatten();
    Way::At(all.filter(|p| edge.distance(*p) <= limit).collect())
}

fn about(t: &Turned, edge: &Course, limit: f64, tol: Tol) -> Way {
    let found = t.meets(edge, limit, tol).or_else(|| match edge {
        Course::Straight(ends) => Some(Some(match t.side() {
            Some(l) => t.pierced(l, *ends, limit),
            None => pierced(t.ball()?, *ends, limit),
        })),
        // A cylinder's are not asked for: what goes on where two meet at a slant is not known either.
        Course::Round(_) if t.ball().is_none() && t.side().is_none() => None,
        Course::Round(arc) => oval::meets(&oval::rounded(arc), &Surface::Turned(*t), limit),
        Course::Oval(_) | Course::Helix(_) | Course::Fitted(_) => None,
    });
    match found {
        None => Way::Unjudged,
        Some(None) => Way::On,
        Some(Some(all)) => Way::At(all.into_iter().filter(|p| edge.distance(*p) <= limit).collect()),
    }
}

/// Where an arc in a plane along a cylinder's axis meets it: that plane cuts it in two straight lines. `None` for another plane, and
/// for one that only grazes it.
fn upright(c: &Cylinder, arc: &Arc3, limit: f64, tol: Tol) -> Option<Way> {
    let circle = &arc.circle;
    let (n, z) = (circle.frame.z(), c.axis.z());
    if n.dot(z).abs() * 2.0 * circle.radius > limit {
        return None;
    }
    let aside = Dir3::new(z.vec().cross(n.vec()))?;
    // In the arc's plane, from its middle: how far on the lines lie, and which way they go.
    let from = c.axis.origin - circle.frame.origin;
    let (off, on) = (from.dot(n.vec()).abs(), from.dot(aside.vec()));
    if off > c.radius + limit {
        return Some(Way::At(vec![]));
    }
    if off >= c.radius - limit {
        return None;
    }
    let half = ((c.radius - off) * (c.radius + off)).sqrt();
    let own = Circle2 { center: Point2::ORIGIN, radius: circle.radius };
    let mut all = vec![];
    for x in [on - half, on + half] {
        let line = Line2 { origin: Point2::new(x, 0.0), dir: Dir2::Y };
        all.extend(hits(line_circle_2d(&line, &own, tol))?.into_iter().flatten());
    }
    let places = all.into_iter().map(|p| circle.frame.origin + aside * p.x + z * p.y);
    Some(Way::At(places.filter(|p| arc.distance(*p) <= limit).collect()))
}

/// Where a straight edge meets a cylinder; `None` when it runs along it.
fn along(c: &Cylinder, a: Point3, b: Point3, tol: Tol) -> Option<[Option<Point3>; 2]> {
    let (p, q) = (c.axis.to_uv(a), c.axis.to_uv(b));
    let wide = p.distance(q);
    if wide <= tol.mm() {
        return if (c.out(a) - c.radius).abs() <= tol.mm() { None } else { Some([None, None]) };
    }
    let line = Line2::through(p, q)?;
    let flat = hits(line_circle_2d(&line, &Circle2 { center: Point2::ORIGIN, radius: c.radius }, tol))?;
    Some(flat.map(|h| h.map(|h| a.lerp(b, line.param(h) / wide))))
}

/// Whether an edge leaves the surface between one of its ends and a place where it meets it again.
pub(crate) fn leaves(edge: &Course, surface: &Surface, end: Point3, place: Point3, limit: f64) -> bool {
    edge.parted(end, place, |p| surface.off(p) > limit)
}
