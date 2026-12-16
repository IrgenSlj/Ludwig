//! Apollonius construction in a local frame. Enumerating signed tangencies
//! makes each branch linear in centre and radius, apart from one cone.

use super::{Support, TangentError};
use crate::curve::{Circle, Refusal};
use ludwig_math::num::{Roots, quadratic};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Dir2, Point2, Vec2, Vec3};

/// One isolated circle and the points of contact in the supplied support order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreeTangent {
    pub circle: Circle,
    pub contacts: [Point2; 3],
}

/// All isolated circles tangent to the three carriers, ordered by centre and radius.
/// A finite-arc caller checks whether the returned contacts lie on its spans.
/// A branch with a positive-radius family refuses the construction.
pub fn tangent_three(supports: [Support; 3], tol: Tol) -> Result<Vec<ThreeTangent>, TangentError> {
    if supports.iter().any(|s| !s.is_valid()) {
        return Err(TangentError::Support);
    }
    let anchor = supports.iter().position(|&s| radial(s).is_some());
    let origin = anchor.map_or_else(|| origin_of(supports[0]), |i| origin_of(supports[i]));
    let mut out: Vec<ThreeTangent> = Vec::new();
    for branch in 0..8 {
        let signs: [f64; 3] = std::array::from_fn(|i| if branch & (1 << i) == 0 { 1.0 } else { -1.0 });
        let signed_radius = anchor.map(|i| signs[i] * radial(supports[i]).expect("the anchor is radial").1);
        let mut rows = Vec::with_capacity(3);
        for (i, &support) in supports.iter().enumerate() {
            if let Support::Line(line) = support {
                let n = line.dir.perp().vec();
                rows.push([n.x, n.y, -signs[i], n.dot(line.origin - origin)]);
            } else if Some(i) != anchor {
                let (centre, radius) = radial(support).expect("a non-line support is radial");
                let d = centre - origin;
                let base = signed_radius.expect("a radial support has an anchor");
                let dr = signs[i] * radius - base;
                rows.push([d.x, d.y, dr, (d.length_squared() - dr * (signs[i] * radius + base)) * 0.5]);
            }
        }
        if rows.iter().flatten().any(|v| !v.is_finite()) {
            return Err(TangentError::Unresolved);
        }
        let Some(system) = reduce(&mut rows, tol) else { continue };
        let candidates = if let Some(base) = signed_radius {
            radial_branch(&system, base, tol)?
        } else if system.rank == 3 {
            [Some(system.point), None]
        } else if system.free_radius() || system.point[2] > tol.mm() {
            return Err(TangentError::Family);
        } else {
            continue;
        };
        for [x, y, radius] in candidates.into_iter().flatten() {
            if !radius.is_finite() || radius <= tol.mm() || radius > EXTENT {
                continue;
            }
            let centre = origin + Vec2::new(x, y);
            let circle = match Circle::new(centre, radius, tol) {
                Ok(circle) => circle,
                Err(Refusal::OutOfSpace | Refusal::Degenerate) => continue,
                Err(_) => return Err(TangentError::Unresolved),
            };
            let [Some(a), Some(b), Some(c)] = std::array::from_fn(|i| contact(supports[i], circle, signs[i], tol))
            else {
                // A zero radial separation has no unique contact.
                if supports.iter().any(|&s| radial(s).is_some_and(|(p, _)| p.distance(centre) <= tol.mm())) {
                    continue;
                }
                return Err(TangentError::Unresolved);
            };
            let same = out.iter().any(|prev| {
                centre.distance(prev.circle.center()) <= tol.mm() && (radius - prev.circle.radius()).abs() <= tol.mm()
            });
            if !same {
                out.push(ThreeTangent { circle, contacts: [a, b, c] });
            }
        }
    }
    sort_by(&mut out, |a, b| {
        let (p, q) = (a.circle.center(), b.circle.center());
        p.x.total_cmp(&q.x)
            .then_with(|| p.y.total_cmp(&q.y))
            .then_with(|| a.circle.radius().total_cmp(&b.circle.radius()))
    });
    Ok(out)
}

fn radial(support: Support) -> Option<(Point2, f64)> {
    match support {
        Support::Line(_) => None,
        Support::Circle(c) => Some((c.center(), c.radius())),
        Support::Arc(a) => Some((a.center(), a.radius())),
    }
}

fn origin_of(support: Support) -> Point2 {
    match support {
        Support::Line(line) => line.origin,
        Support::Circle(c) => c.center(),
        Support::Arc(a) => a.center(),
    }
}

fn contact(support: Support, circle: Circle, sign: f64, tol: Tol) -> Option<Point2> {
    let at = circle.center();
    let r = circle.radius();
    let p = if let Support::Line(line) = support {
        if (line.signed_distance(at) - sign * r).abs() > tol.mm() {
            return None;
        }
        line.at(line.param(at))
    } else {
        let (centre, radius) = radial(support)?;
        let d = at - centre;
        let separation = r + sign * radius;
        if (d.length() - separation.abs()).abs() > tol.mm() || separation.abs() <= tol.mm() {
            return None;
        }
        let side = if sign < 0.0 && separation > 0.0 { -1.0 } else { 1.0 };
        centre + Dir2::new(d)? * (radius * side)
    };
    ((p.distance(at) - r).abs() <= tol.mm()).then_some(p)
}

struct System {
    point: [f64; 3],
    free: [[f64; 3]; 3],
    rank: usize,
}

impl System {
    fn free_radius(&self) -> bool {
        self.free.iter().any(|d| d[2] != 0.0)
    }
}

// Pivot error at the edge of model space is below the modelling resolution.
const PIVOT_EPS: f64 = 32.0 * f64::EPSILON;

fn reduce(rows: &mut [[f64; 4]], tol: Tol) -> Option<System> {
    for row in rows.iter_mut() {
        let scale = row[0].abs().max(row[1].abs()).max(row[2].abs());
        if scale > 0.0 {
            *row = row.map(|v| v / scale);
        }
    }
    let mut rank = 0;
    let mut pivots = [None; 3];
    for (col, pivot_col) in pivots.iter_mut().enumerate() {
        let Some(pivot) = (rank..rows.len()).max_by(|&a, &b| rows[a][col].abs().total_cmp(&rows[b][col].abs())) else {
            break;
        };
        let lead = rows[pivot][col];
        if lead.abs() <= PIVOT_EPS {
            continue;
        }
        rows.swap(rank, pivot);
        rows[rank] = rows[rank].map(|v| v / lead);
        let pivot = rows[rank];
        for (i, row) in rows.iter_mut().enumerate() {
            if i != rank {
                let k = row[col];
                for (value, lead) in row.iter_mut().zip(pivot) {
                    *value -= k * lead;
                }
            }
        }
        *pivot_col = Some(rank);
        rank += 1;
    }
    if rows[rank..].iter().any(|r| r[3].abs() > tol.mm()) {
        return None;
    }
    let point = pivots.map(|row| row.map_or(0.0, |i| rows[i][3]));
    let free = std::array::from_fn(|col| {
        if pivots[col].is_some() {
            return [0.0; 3];
        }
        std::array::from_fn(|i| if i == col { 1.0 } else { pivots[i].map_or(0.0, |r| -rows[r][col]) })
    });
    Some(System { point, free, rank })
}

fn radial_branch(system: &System, signed: f64, tol: Tol) -> Result<[Option<[f64; 3]>; 2], TangentError> {
    let [x, y, r] = system.point;
    if system.rank < 2 {
        return if radial_family(system, signed, tol) { Err(TangentError::Family) } else { Ok([None, None]) };
    }
    let [dx, dy, dr] = *system.free.iter().find(|&&v| v != [0.0; 3]).expect("one free dimension");
    let s = r + signed;
    let a = dx * dx + dy * dy - dr * dr;
    let b = 2.0 * (x * dx + y * dy - s * dr);
    let c = x * x + y * y - s * s;
    if [a, b, c] == [0.0; 3] {
        return if dr != 0.0 || r > tol.mm() { Err(TangentError::Family) } else { Ok([None, None]) };
    }
    let at = |t| Some([x + t * dx, y + t * dy, r + t * dr]);
    Ok(match quadratic(a, b, c) {
        Roots::None => [None, None],
        Roots::One(t) => [at(t), None],
        Roots::Two(t, u) => [at(t), at(u)],
    })
}

// A rank-one system cuts the cone with a plane. At a fixed radius the
// plane's trace must meet a circle of radius |r + signed|.
fn radial_family(system: &System, signed: f64, tol: Tol) -> bool {
    if system.rank == 0 {
        return true;
    }
    if !system.free_radius() {
        return system.point[2] > tol.mm() && (system.point[2] + signed).abs() > tol.mm();
    }
    let mut free = system.free.into_iter().filter(|v| *v != [0.0; 3]).map(|[a, b, c]| Vec3::new(a, b, c));
    let normal = free
        .next()
        .expect("rank one leaves two free directions")
        .cross(free.next().expect("rank one leaves two free directions"));
    let Vec3 { x: nx, y: ny, z: nz } = normal;
    let [x, y, r] = system.point;
    let offset = nx * x + ny * y + nz * r;
    let reach = Vec2::new(nx, ny).length();
    let margin = |r: f64| reach * (r + signed).abs() - (offset - nz * r).abs();
    let low = tol.mm();
    // The margin is piecewise linear, with kinks at these two zeroes.
    let within = |r: f64| r.max(low).min(EXTENT);
    let mut knots = [low, EXTENT, within(-signed), if nz == 0.0 { low } else { within(offset / nz) }];
    sort_by(&mut knots, f64::total_cmp);
    knots.iter().any(|&t| margin(t) > 0.0)
        || knots.windows(2).any(|p| p[0] < p[1] && margin(f64::midpoint(p[0], p[1])) == 0.0)
}
