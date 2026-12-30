//! A view on its way (CAM1): from one place to another, or round a point that stays where it is. The page gives the
//! share of the time that has gone by and paints; where the eye is then is worked out here, from where it began, so a slow
//! page shows fewer pictures and never another way.

use ludwig_book::Point3;
use ludwig_book::eye::Stand;
use ludwig_geometry::DVec3;

use crate::view::View;
use crate::walk::Way;

/// The share of a round's time in which it gets going, and again in which it comes to rest.
const RAMP: f64 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub enum Trip {
    To {
        from: Stand,
        to: Stand,
    },
    /// Round the upright axis through a point: the model to the right by these degrees, whole turns too.
    Round {
        from: Stand,
        about: DVec3,
        right: f64,
    },
    /// Along a line or through kept views.
    Walk(Way),
}

impl Trip {
    /// Puts the view where it is when this share of the time has gone, from 0 to 1. It starts and ends softly, or goes `even`,
    /// for a turn that goes on into the next.
    pub fn at(&self, view: &mut View, gone: f64, even: bool) {
        let t = if gone.is_finite() { gone.clamp(0.0, 1.0) } else { 1.0 };
        match self {
            Self::To { from, .. } if t == 0.0 => view.look_from(from),
            Self::To { to, .. } if t == 1.0 => view.look_from(to),
            Self::To { from, to } => {
                let t = if even { t } else { t * t * (3.0 - 2.0 * t) };
                view.look_from(&between(from, to, t, view.size()));
                let [a, b] = [from, to].map(|s| if s.perspective && s.upright { 0.0 } else { 1.0 });
                view.leant(a + (b - a) * t);
            }
            Self::Round { from, about, right } => {
                view.look_from(from);
                let turn = right * if even { t } else { ramped(t, RAMP) };
                if turn % 360.0 != 0.0 {
                    view.turned_about(*about, turn, 0.0);
                }
            }
            Self::Walk(way) => way.put(view, if even { t } else { ramped(t, way.ramp()) }),
        }
    }
}

/// As fast all along but at the ends, where it gains and loses its speed evenly.
fn ramped(t: f64, ramp: f64) -> f64 {
    let half = 0.5 / (1.0 - ramp);
    match t {
        t if t < ramp => half * t * t / ramp,
        t if t > 1.0 - ramp => 1.0 - half * (1.0 - t) * (1.0 - t) / ramp,
        t => half * (2.0 * t - ramp),
    }
}

/// The nearer way round, and as much closer in each moment as in the one before, the lens and the format too. In perspective where
/// either of them is. A picture without a format is as wide as the screen.
fn between(from: &Stand, to: &Stand, t: f64, [width, height]: [f64; 2]) -> Stand {
    let mix = |a: f64, b: f64| a + (b - a) * t;
    let grown = |a: f64, b: f64| a * (b / a).powf(t);
    let wide = |s: &Stand| s.format.map_or(width / height, |[w, h]| w / h);
    // A parallel view has no lens to come from.
    let lens = |s: &Stand, other: &Stand| if s.perspective { s.lens } else { other.lens };
    let round = (to.turn - from.turn + 180.0).rem_euclid(360.0) - 180.0;
    let (a, b) = (from.middle, to.middle);
    Stand {
        middle: Point3::new(mix(a.x, b.x), mix(a.y, b.y), mix(a.z, b.z)),
        turn: (from.turn + round * t).rem_euclid(360.0),
        tilt: mix(from.tilt, to.tilt),
        height: grown(from.height, to.height),
        perspective: from.perspective || to.perspective,
        lens: grown(lens(from, to), lens(to, from)),
        upright: false,
        format: (from.format.is_some() || to.format.is_some()).then(|| [grown(wide(from), wide(to)), 1.0]),
    }
}
