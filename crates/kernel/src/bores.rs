//! A round bar through a cone, at any slant. Seen along the bar the cone is a wedge that opens from its tip, or the whole plane when the
//! bar is steeper than the cone's side, and the bar is a circle there. So all that matters is told by lines and that circle: where the
//! circle leaves the wedge the bar's lines only touch the cone, and the curve turns back round the bar; where a line from the tip
//! touches the circle it turns back round the cone.
//!
//! Between two such places each line of the bar meets the cone once on either branch, by a quadratic, and the angle round both axes
//! only grows or only falls: each such part is an edge.

use crate::draft::{Cylinder, Turned};
use crate::fitted::{TIP, wide};
use ludwig_math::fitted::{Piece, Place};
use ludwig_math::num::{acos, atan2, cos, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::EXTENT;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// One side of the wedge: how far a place of the circle lies within it is `off + radius · cos(angle − toward)`.
#[derive(Clone, Copy, Debug)]
struct Ray {
    toward: f64,
    off: f64,
}

/// Where the circle leaves the wedge: by which ray, and how far round from where that looks.
#[derive(Clone, Copy, Debug)]
struct Leaving {
    ray: usize,
    from: f64,
}

/// A part of the curve, by the angles round the bar where it starts and ends, and the branch it is on.
#[derive(Clone, Copy, Debug)]
struct Arc {
    from: f64,
    to: f64,
    leaves: [Option<Leaving>; 2],
    branch: f64,
}

/// An angle on a part of the curve, how fast it grows, and of an end where the circle leaves the wedge how far on from it that is, with
/// its speed over the root of that.
struct Pace {
    angle: f64,
    speed: f64,
    near: Option<(Leaving, f64, f64)>,
}

#[derive(Clone, Debug)]
pub(crate) struct Bore {
    bar: Frame,
    radius: f64,
    cone: Frame,
    /// How wide the cone is where its axis starts, and how much wider for each mm along it.
    wide: f64,
    grows: f64,
    /// What a step along the bar squared counts for.
    square: f64,
    rays: Option<[Ray; 2]>,
    arcs: Vec<Arc>,
}

/// How a bar and a cone stand to each other, when they do not go round one axis.
pub(crate) enum Bored {
    Apart,
    /// The bar touches the cone, or its tip, or the curve is too long to be told.
    Untold,
    Through(Box<Bore>),
}

impl Arc {
    /// The place at a share of the way. From an end where the circle leaves the wedge it starts as a square does, so that the root in the
    /// quadratic grows evenly there.
    fn pace(&self, t: f64) -> Pace {
        let long = self.to - self.from;
        match self.leaves {
            [None, None] => Pace { angle: self.from + long * t, speed: long, near: None },
            [Some(l), None] => {
                let on = long * t * t;
                Pace { angle: self.from + on, speed: 2.0 * long * t, near: Some((l, on, 2.0 * long.sqrt())) }
            }
            [None, Some(l)] => {
                let left = long * (1.0 - t) * (1.0 - t);
                Pace { angle: self.to - left, speed: 2.0 * long * (1.0 - t), near: Some((l, -left, 2.0 * long.sqrt())) }
            }
            [Some(k), Some(l)] => {
                let (c, s) = (cos(0.5 * PI * t), sin(0.5 * PI * t));
                let speed = PI * long * s * c;
                if t <= 0.5 {
                    let on = long * s * s;
                    Pace { angle: self.from + on, speed, near: Some((k, on, PI * long.sqrt() * c)) }
                } else {
                    let left = long * c * c;
                    Pace { angle: self.to - left, speed, near: Some((l, -left, PI * long.sqrt() * s)) }
                }
            }
        }
    }

    /// The share of the way at which it has come to an angle.
    fn share(&self, angle: f64) -> f64 {
        let on = ((angle - self.from) / (self.to - self.from)).clamp(0.0, 1.0);
        match self.leaves {
            [None, None] => on,
            [Some(_), None] => on.sqrt(),
            [None, Some(_)] => 1.0 - (1.0 - on).sqrt(),
            [Some(_), Some(_)] => atan2(on.sqrt(), (1.0 - on).sqrt()) * 2.0 / PI,
        }
    }
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 { 1.0 } else { sin(x) / x }
}

/// An angle as the one of its turns that comes next after another.
fn after(angle: f64, from: f64) -> f64 {
    angle - ((angle - from) / TAU).floor() * TAU
}

impl Ray {
    fn within(&self, radius: f64, angle: f64) -> f64 {
        self.off + radius * cos(angle - self.toward)
    }
}

impl Bore {
    /// `None` when the other is no cone, or goes round the same axis.
    pub fn of(c: &Cylinder, t: &Turned, limit: f64) -> Option<Bored> {
        let side = t.side()?;
        let grows = side.dir.x() / side.dir.y();
        if !grows.is_finite() || t.beside(&c.axis, limit) {
            return None;
        }
        let (u, z) = (c.axis.z(), t.axis.z());
        let foot = c.axis.origin + u * (t.axis.origin - c.axis.origin).dot(u.vec());
        let bar = Frame::new(foot, u, Some(c.axis.x()));
        let across = |v: Vec3| Vec2::new(v.dot(bar.x().vec()), v.dot(bar.y().vec()));
        let wide = side.origin.x - side.origin.y * grows;
        // From the tip to the middle of the circle, and how the cone's axis looks.
        let to = across(foot - (t.axis.origin - z * (wide / grows)));
        let leans = across(z.vec());
        if (to.length() - c.radius).abs() <= limit.max(TIP) {
            return Some(Bored::Untold);
        }
        let rate = grows * u.dot(z);
        let square = leans.length_squared() - rate * rate;
        let mut bore = Bore { bar, radius: c.radius, cone: t.axis, wide, grows, square, rays: None, arcs: vec![] };
        if square > 0.0 {
            let steep = grows.abs() / (Vec2::new(1.0, grows).length() * leans.length());
            let (own, aside) = (atan2(leans.y, leans.x) + if grows < 0.0 { PI } else { 0.0 }, acos(steep.min(1.0)));
            let ray = |toward: f64| Ray { toward, off: to.x * cos(toward) + to.y * sin(toward) };
            let rays = [ray(own + aside), ray(own - aside)];
            let grazes = |k: usize| {
                [0.0, PI].into_iter().any(|turn| {
                    let at = rays[k].toward + turn;
                    rays[k].within(c.radius, at).abs() <= limit && rays[1 - k].within(c.radius, at) >= -limit
                })
            };
            if grazes(0) || grazes(1) {
                return Some(Bored::Untold);
            }
            bore.rays = Some(rays);
        }
        bore.parted(to);
        if bore.arcs.is_empty() {
            return Some(Bored::Apart);
        }
        let told = |arc: usize| (0..=16).all(|k| bore.at(arc, f64::from(k) / 16.0).at.distance(foot) <= EXTENT);
        Some(if (0..bore.arcs.len()).all(told) { Bored::Through(Box::new(bore)) } else { Bored::Untold })
    }

    /// Finds the parts of the curve, `to` from the tip to the middle of the circle.
    fn parted(&mut self, to: Vec2) {
        let (toward, far) = (atan2(to.y, to.x), to.length());
        // Where lines from the tip touch the circle. With the tip within it there are none, and any two places part the curve.
        let aside = if far > self.radius { acos(-self.radius / far) } else { 0.0 };
        let turns = if far > self.radius { [toward - aside, toward + aside] } else { [toward, toward + PI] };
        let whole = |branch: f64| {
            let arc = |from: f64, to: f64| Arc { from, to, leaves: [None; 2], branch };
            [arc(turns[0], turns[1]), arc(turns[1], turns[0] + TAU)]
        };
        let Some(rays) = self.rays else {
            // Each line of the bar meets each half of the double cone once: this is the branch on our half.
            self.arcs = whole(1.0).into();
            let high = (self.at(0, 0.0).at - self.cone.origin).dot(self.cone.z().vec());
            if self.wide + self.grows * high <= 0.0 {
                self.arcs = whole(-1.0).into();
            }
            return;
        };
        let mut stops: Vec<(f64, Leaving)> = vec![];
        for (ray, r) in rays.iter().enumerate().filter(|(_, r)| r.off.abs() < self.radius) {
            let half = acos(-r.off / self.radius);
            stops.extend([half, -half].map(|from| (after(r.toward + from, 0.0), Leaving { ray, from })));
        }
        sort_by(&mut stops, |a, b| a.0.total_cmp(&b.0));
        let within = |angle: f64| rays.iter().all(|r| r.within(self.radius, angle) > 0.0);
        if stops.is_empty() {
            if within(0.0) {
                self.arcs = [whole(1.0), whole(-1.0)].concat();
            }
            return;
        }
        let mut arcs = vec![];
        for (i, (from, leaves)) in stops.iter().enumerate() {
            let (to, comes) = stops[(i + 1) % stops.len()];
            let to = if i + 1 == stops.len() { to + TAU } else { to };
            if !within(0.5 * (from + to)) {
                continue;
            }
            let mut ends = vec![(*from, Some(*leaves))];
            let mut middle: Vec<f64> =
                turns.iter().filter(|_| far > self.radius).map(|t| after(*t, *from)).filter(|t| *t < to).collect();
            sort_by(&mut middle, f64::total_cmp);
            ends.extend(middle.into_iter().map(|t| (t, None)));
            ends.push((to, Some(comes)));
            for w in ends.windows(2) {
                let arc = |branch: f64| Arc { from: w[0].0, to: w[1].0, leaves: [w[0].1, w[1].1], branch };
                arcs.extend([arc(1.0), arc(-1.0)]);
            }
        }
        self.arcs = arcs;
    }

    pub fn arcs(&self) -> usize {
        self.arcs.len()
    }

    /// Where a part of the curve is at a share of its way.
    pub fn at(&self, arc: usize, t: f64) -> Place {
        let arc = &self.arcs[arc];
        let Pace { angle, speed, near } = arc.pace(t);
        let (c, s) = (cos(angle), sin(angle));
        let [x, y, along] = [self.bar.x(), self.bar.y(), self.bar.z()].map(|a| a.vec());
        let z = self.cone.z().vec();
        let (out, on) = (x * c + y * s, y * c - x * s);
        let from = self.bar.origin + out * self.radius;
        // How far aside of the cone's axis the line of the bar starts, and how wide the cone is there.
        let high = (from - self.cone.origin).dot(z);
        let (aside, wide) = (from - self.cone.origin - z * high, self.wide + self.grows * high);
        let rate = along.dot(z);
        let level = along - z * rate;
        let (half, rest) = (aside.dot(level) - wide * self.grows * rate, aside.length_squared() - wide * wide);
        let (root, by_root) = self.root(angle, speed, near, (half, rest));
        // Of two ways to tell the same root the one that loses less: one takes near numbers from each other where the bar is nearly as steep
        // as the side, the other divides by nothing at a corner right beside the cone's axis.
        let size = self.square.abs() * (aside.length() + wide.abs());
        let far = if half * arc.branch < 0.0 || half.abs() + root < size {
            (arc.branch * root - half) / self.square
        } else {
            -rest / (half + arc.branch * root)
        };
        let (aside, wide) = (aside + level * far, wide + self.grows * rate * far);
        let turns = (on.dot(aside) - wide * self.grows * on.dot(z)) * self.radius;
        Place { at: from + along * far, speed: on * (self.radius * speed) - along * (arc.branch * turns * by_root) }
    }

    /// The root in the quadratic at an angle, and the speed of the angle over it, which is no nothing by nothing where both are. Near an
    /// end where the circle leaves the wedge it is told by how far from that end the angle is.
    fn root(&self, angle: f64, speed: f64, near: Option<(Leaving, f64, f64)>, (half, rest): (f64, f64)) -> (f64, f64) {
        let Some(rays) = self.rays else {
            let root = (half * half - self.square * rest).max(0.0).sqrt();
            return (root, speed / root);
        };
        let rate = self.cone.z().dot(self.bar.z());
        let size = (1.0 + self.grows * self.grows) * (1.0 - rate) * (1.0 + rate);
        let Some((Leaving { ray, from }, on, by)) = near else {
            let root = (size * rays[0].within(self.radius, angle) * rays[1].within(self.radius, angle)).sqrt();
            return (root, speed / root);
        };
        let own = -self.radius * sin(from + 0.5 * on) * sinc(0.5 * on) * on.signum();
        let each = (size * own * rays[1 - ray].within(self.radius, angle)).sqrt();
        (each * on.abs().sqrt(), by / each)
    }

    /// The share of its way at which a part comes nearest to a point.
    pub fn place(&self, arc: usize, p: Point3) -> f64 {
        let q = self.bar.to_uv(p);
        let of = &self.arcs[arc];
        let (own, middle) = (atan2(q.y, q.x), 0.5 * (of.from + of.to));
        let mut t = of.share(own + ((middle - own) / TAU).round() * TAU);
        for _ in 0..8 {
            let here = self.at(arc, t);
            t = (t + (p - here.at).dot(here.speed) / here.speed.length_squared()).clamp(0.0, 1.0);
        }
        t
    }

    /// Whether a cubic goes too far round one of the axes to tell how far.
    pub fn wide(&self, piece: &Piece) -> bool {
        wide(&self.bar, piece) || wide(&self.cone, piece)
    }
}
