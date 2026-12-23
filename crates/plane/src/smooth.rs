//! A smooth curve through points: cubics end to end, one from each point to the next, with one direction and one
//! curvature where two meet.
//!
//! The parameter runs by the square root of the distance from point to point, so that a short step beside a long one
//! makes no loop. The speeds at the points then follow from one system of equations. An open curve is straight at its
//! ends, a closed one goes on through its start as through any other point.

use crate::curve::{Refusal, Way};
use crate::path::{Path, Refused, Span};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

/// The curve through `points`, in order, and from the last back to the first when `closed`. Two points make a line.
pub fn smooth(points: &[Point2], closed: bool, tol: Tol) -> Result<Path, Refused> {
    let n = points.len();
    let too_few = Refused { span: 0, why: Refusal::Degenerate };
    if n < 2 || closed && n < 3 {
        return Err(too_few);
    }
    let steps = if closed { n } else { n - 1 };
    let next = |i: usize| points[(i + 1) % n];
    let mut gaps = Vec::with_capacity(steps);
    for (i, p) in points[..steps].iter().enumerate() {
        let far = p.distance(next(i));
        if !far.is_finite() {
            return Err(Refused { span: i, why: Refusal::OutOfSpace });
        }
        if far <= tol.mm() {
            return Err(Refused { span: i, why: Refusal::Degenerate });
        }
        gaps.push(far.sqrt());
    }
    if n == 2 {
        return Path::new(points[0], &[Span::Line { to: points[1] }], tol);
    }
    let speeds = speeds(points, &gaps, closed);
    let spans: Vec<Span> = (0..steps)
        .map(|i| {
            let (from, to, third) = (points[i], next(i), gaps[i] / 3.0);
            let way = Way::Cubic { a: from + speeds[i] * third, b: to - speeds[(i + 1) % n] * third };
            Span::Free { way, to }
        })
        .collect();
    Path::new(points[0], &spans, tol)
}

/// One row: what the speed before, the speed here and the speed after are taken times, and what they add up to.
struct Row {
    before: f64,
    here: f64,
    after: f64,
    sum: Vec2,
}

/// How fast the curve passes each point.
fn speeds(points: &[Point2], gaps: &[f64], closed: bool) -> Vec<Vec2> {
    let n = points.len();
    let pace = |i: usize| (points[(i + 1) % n] - points[i]) * (1.0 / gaps[i]);
    // The curvature just before a point and just after it are the same.
    let inner = |i: usize| {
        let i_before = (i + n - 1) % n;
        let (h, k) = (gaps[i_before], gaps[i]);
        Row { before: k, here: 2.0 * (h + k), after: h, sum: (pace(i_before) * k + pace(i) * h) * 3.0 }
    };
    if !closed {
        let mut rows = vec![Row { before: 0.0, here: 2.0, after: 1.0, sum: pace(0) * 3.0 }];
        rows.extend((1..n - 1).map(inner));
        rows.push(Row { before: 1.0, here: 2.0, after: 0.0, sum: pace(n - 2) * 3.0 });
        return solved(&rows);
    }
    // The first row reaches back to the last point, and the last on to the first. Those two entries are one product
    // taken off; what it changes is put back with a second answer.
    let mut rows: Vec<Row> = (0..n).map(inner).collect();
    let (back, on, lead) = (rows[0].before, rows[n - 1].after, -rows[0].here);
    rows[0].here -= lead;
    rows[n - 1].here -= back * on / lead;
    let first = solved(&rows);
    for (i, row) in rows.iter_mut().enumerate() {
        row.sum = Vec2::new(
            if i == 0 {
                lead
            } else if i == n - 1 {
                on
            } else {
                0.0
            },
            0.0,
        );
    }
    let second = solved(&rows);
    let share = back / lead;
    let off = (first[0] + first[n - 1] * share) * (1.0 / (1.0 + second[0].x + second[n - 1].x * share));
    first.iter().zip(&second).map(|(a, b)| *a - off * b.x).collect()
}

/// The rows' answer, each row taken off the next and then put in from the last. What is here outweighs what is beside
/// it in every row, so nothing is divided by a small number.
fn solved(rows: &[Row]) -> Vec<Vec2> {
    let mut left: Vec<(f64, Vec2)> = Vec::with_capacity(rows.len());
    for row in rows {
        let (after, sum) = left.last().copied().unwrap_or((0.0, Vec2::new(0.0, 0.0)));
        let here = 1.0 / (row.here - row.before * after);
        left.push((row.after * here, (row.sum - sum * row.before) * here));
    }
    let mut out = vec![Vec2::new(0.0, 0.0); rows.len()];
    let mut next = Vec2::new(0.0, 0.0);
    for (at, (after, sum)) in out.iter_mut().zip(&left).rev() {
        next = *sum - next * *after;
        *at = next;
    }
    out
}

/// The points of a line drawn by hand that say its shape: all the others lie within `stray` of the straight lines from one to
/// the next.
pub fn telling(drawn: &[Point2], stray: f64) -> Vec<Point2> {
    let mut keep = vec![false; drawn.len()];
    let mut open = vec![(0, drawn.len().saturating_sub(1))];
    while let Some((from, to)) = open.pop() {
        if to >= drawn.len() {
            continue;
        }
        (keep[from], keep[to]) = (true, true);
        let (a, way) = (drawn[from], drawn[to] - drawn[from]);
        let mut far = (stray, from);
        for (i, &p) in drawn.iter().enumerate().take(to).skip(from + 1) {
            let long = way.length_squared();
            let t = if long > 0.0 { ((p - a).dot(way) / long).clamp(0.0, 1.0) } else { 0.0 };
            let off = p.distance(a + way * t);
            if off > far.0 {
                far = (off, i);
            }
        }
        if far.1 > from {
            open.extend([(from, far.1), (far.1, to)]);
        }
    }
    drawn.iter().zip(keep).filter(|k| k.1).map(|k| *k.0).collect()
}
