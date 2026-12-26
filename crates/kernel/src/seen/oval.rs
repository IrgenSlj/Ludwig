//! A circle or an ellipse seen at a slant: a part of an ellipse again, whose angle keeps pace with the first one's, so that its place
//! and its depth are both in closed form.

use super::{Bend, Depth, NEAR, Strand, flat};
use ludwig_math::curve::{Arc3, Circle2};
use ludwig_math::free::{Free, Way};
use ludwig_math::num::{acos, atan2, cos, normalize_angle, sin};
use ludwig_math::oval::{Other, Oval, OvalArc, cubic_meets};
use ludwig_math::sorted::sort_by;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Point2, Vec2, Vec3};
use std::f64::consts::PI;

/// The same circle by the radius that is seen at its full length and the one that is seen shortest. `across` is square to its axis and to
/// the way to the eye.
pub(super) fn laid(arc: &Arc3, across: Vec3) -> OvalArc {
    let frame = &arc.circle.frame;
    let long = across * (arc.circle.radius / across.length());
    let short = frame.z().vec().cross(long);
    let start = arc.at(0.0) - frame.origin;
    OvalArc { center: frame.origin, long, short, from: atan2(start.dot(short), start.dot(long)), sweep: arc.sweep }
}

/// The strands of a part of a circle or an ellipse seen at a slant: one, or straight ones when it is seen edge on, along each of which
/// it only comes nearer or only goes away on one side of its centre.
pub(super) fn strands(faces: [usize; 2], arc: &OvalArc, to: &Transform) -> Vec<Strand> {
    let center = to.apply_point(arc.center);
    let [u, v] = [arc.long, arc.short].map(|w| to.apply_vec(w));
    let [seen, aside] = [u, v].map(|w| Vec2::new(w.x, w.y));
    // So far on from its own long axis lies the one it is seen with.
    let turn = 0.5 * atan2(2.0 * seen.dot(aside), seen.length_squared() - aside.length_squared());
    let (c, s) = (cos(turn), sin(turn));
    let long = seen * c + aside * s;
    let (wide, round) = (long.length(), seen.cross(aside));
    let narrow = round.abs() / wide;
    // How much nearer it is at the end of the one axis and of the other.
    let (lean, rise) = (u.z * c + v.z * s, v.z * c - u.z * s);
    let from = arc.from - turn;
    let place = |angle: f64| flat(to.apply_point(arc.at(angle)));
    if narrow <= 0.1 * NEAR {
        let half = [0.0, PI].map(|a| normalize_angle(a - from)).into_iter().filter(|a| *a < arc.sweep);
        let mut stops: Vec<f64> = half.chain([0.0, arc.sweep]).collect();
        sort_by(&mut stops, f64::total_cmp);
        let strand = |w: &[f64]| {
            let along = [w[0], w[1]].map(|a| wide * cos(from + a));
            let rise = if sin(from + 0.5 * (w[0] + w[1])) > 0.0 { rise } else { -rise };
            let depth = Depth::Round { centre: center.z, wide, lean, rise, along };
            let ends = [w[0], w[1]].map(|a| place(arc.from + a));
            Strand { faces, ends, bend: None, depth, cut: false, buried: false }
        };
        return stops.windows(2).map(strand).collect();
    }
    // Seen from below it runs the other way round.
    let way = if round > 0.0 { 1.0 } else { -1.0 };
    let ends = [arc.from, arc.from + arc.sweep].map(place);
    let (from, sweep, rise) = (way * from, way * arc.sweep, way * rise);
    let middle = flat(center);
    let (bend, turned) = if wide - narrow <= 0.1 * NEAR {
        let on = atan2(long.y, long.x);
        let (c, s) = (cos(on), sin(on));
        let circle = Circle2 { center: middle, radius: 0.5 * (wide + narrow) };
        (Bend::Round { circle, from: from + on, sweep }, [lean * c - rise * s, lean * s + rise * c])
    } else {
        let ellipse = Way::Ellipse { center: middle, long, ratio: narrow / wide, ccw: way > 0.0 };
        (Bend::Oval(Free::stored(ends[0], ellipse, ends[1], from, sweep)), [lean, rise])
    };
    let depth = Depth::Swing { centre: center.z, rise: turned };
    vec![Strand { faces, ends, bend: Some(bend), depth, cut: false, buried: false }]
}

/// The angles at which `centre + lean · cos + rise · sin` is zero.
pub(super) fn level(centre: f64, [lean, rise]: [f64; 2]) -> Vec<f64> {
    let most = Vec2::new(lean, rise).length();
    if centre.abs() >= most {
        return vec![];
    }
    let (top, half) = (atan2(rise, lean), acos(-centre / most));
    vec![top - half, top + half]
}

impl Bend {
    /// The angle it starts at and the one it runs through.
    pub(super) fn turn(&self) -> (f64, f64) {
        match self {
            Bend::Round { from, sweep, .. } => (*from, *sweep),
            Bend::Oval(oval) => (oval.from(), oval.sweep()),
        }
    }

    /// All of the circle or the ellipse it is a part of.
    pub(super) fn whole(&self) -> Option<Oval> {
        match self {
            Bend::Round { circle, .. } => {
                Some(Oval { center: circle.center, long: Vec2::new(circle.radius, 0.0), ratio: 1.0 })
            }
            Bend::Oval(oval) => match oval.way() {
                Way::Ellipse { center, long, ratio, .. } => Some(Oval { center, long, ratio }),
                Way::Cubic { .. } => None,
            },
        }
    }
}

impl Strand {
    /// The ends of a cubic and the two control points between them.
    pub(super) fn points(&self) -> Option<[Point2; 4]> {
        let Some(Bend::Oval(free)) = &self.bend else { return None };
        let Way::Cubic { a, b } = free.way() else { return None };
        Some([free.start(), a, b, free.end()])
    }

    /// Where a cubic may meet another.
    pub(super) fn cubic(&self, other: &Other) -> Vec<Point2> {
        self.points().map_or(vec![], |points| cubic_meets(&points, other))
    }
}
