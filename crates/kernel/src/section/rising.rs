//! What rises as it turns, cut by any plane, and a ring cut in none of its circles. At an angle round the axis the
//! meridian, a line or a circle, meets the plane in closed form; so the cut is followed by that angle: once along it
//! for a line, and for a circle there and back. Its places stand in order that way, and between two of them it is drawn
//! in cubics.

use super::slant::pairs;
use super::turned::{Pieces, strung};
use super::{Cut, CutArc, Hit, Unclear};
use crate::draft::{Meridian, Rising};
use crate::surface::covers;
use crate::turned::spoke;
use ludwig_math::curve::{Arc3, Circle2, Line2, Plane};
use ludwig_math::num::{acos, atan2, bracketed_root, cos, normalize_angle, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// A cubic lies no farther off the cut, mm, at the places that are looked at. Between them it may lie a little farther.
const STRAYS: f64 = 1e-3;
/// A piece is halved so often at the most.
const HALVINGS: u32 = 12;
/// Two places whose angles differ by less, radians, are told apart by how far along the cut they lie.
const ALIKE: f64 = 1e-7;
/// A place whose angle lies farther off every way, radians, lies on none.
const BESIDE: f64 = 1e-6;
/// A line cut at two such angles is cut along itself.
const STRAIGHT: f64 = 1e-10;
/// In so many parts of a turn one looks for the angles where the plane only touches the circle there.
const PARTS: u32 = 48;

/// How high the places of the surface lie over the plane: at an angle and a place of the half plane
/// `lean · cos(angle − toward) · x + rate · (y + climb · angle) + off`. Where the half plane leans, its up goes `tilt`'s x along the
/// axis, and `back`, its y times `lean`, times `sin(angle − toward)` along the plane's normal besides.
struct Heights<'a> {
    of: &'a Rising,
    normal: Dir3,
    lean: f64,
    toward: f64,
    rate: f64,
    back: f64,
    off: f64,
}

/// Where on its way the cut meets an edge, or passes within the face.
type Place = (f64, Hit);

/// One part of the cut that runs on without a gap.
enum Way<'a> {
    /// Along a straight meridian, by the angle itself, up or down.
    Once { line: &'a Line2, up: bool },
    /// Round a circle, on one side of the angle where it is farthest there and back on the other: by an angle whose
    /// cosine says how far it is between the two ends.
    Back { circle: &'a Circle2, ends: [f64; 2], up: bool },
}

impl<'a> Heights<'a> {
    fn new(of: &'a Rising, plane: &Plane) -> Heights<'a> {
        let (axis, normal) = (&of.of.axis, plane.normal());
        let [x, y, rate] = [axis.x(), axis.y(), axis.z()].map(|a| normal.dot(a));
        let off = plane.signed_distance(axis.origin);
        let lean = Vec2::new(x, y).length();
        Heights { of, normal, lean, toward: atan2(y, x), rate, back: of.tilt.y() * lean, off }
    }

    fn side(&self, angle: f64) -> f64 {
        self.lean * cos(angle - self.toward)
    }

    /// How the half plane rises over the plane at an angle, out and up; and how that goes on with the angle.
    fn looks(&self, angle: f64) -> [Vec2; 2] {
        let (side, aside) = (self.side(angle), -self.lean * sin(angle - self.toward));
        let up = self.rate * self.of.tilt.x() - aside * self.of.tilt.y();
        [Vec2::new(side, up), Vec2::new(aside, side * self.of.tilt.y())]
    }

    fn at(&self, angle: f64, q: Point2) -> f64 {
        let leans = self.back * sin(angle - self.toward) * q.y;
        self.side(angle) * q.x + self.rate * (q.y * self.of.tilt.x() + self.of.climb * angle) + leans + self.off
    }

    fn point(&self, angle: f64, q: Point2) -> Point3 {
        self.of.wound(q, angle)
    }

    /// Which way the cut goes at a place of it: with the plane's normal towards the eye the solid lies on the left. As
    /// long as the sine of the angle at which plane and surface meet.
    fn along(&self, p: Point3) -> Vec3 {
        self.normal.vec().cross(self.of.front(p))
    }

    /// Where on a way the cut is.
    fn place(&self, way: &Way, t: f64) -> Point3 {
        match way {
            Way::Once { line, .. } => {
                let s = -self.at(t, line.origin) / self.climbs(line, t);
                self.point(t, line.at(s))
            }
            Way::Back { circle, ends: [from, to], .. } => {
                let angle = 0.5 * (from + to) - 0.5 * (to - from) * cos(t);
                let [looks, _] = self.looks(angle);
                let share = -self.at(angle, circle.center) / (circle.radius * looks.length());
                let round =
                    atan2(looks.y, looks.x) + acos(share.clamp(-1.0, 1.0)) * if sin(t) < 0.0 { -1.0 } else { 1.0 };
                self.point(angle, circle.center + Vec2::new(cos(round), sin(round)) * circle.radius)
            }
        }
    }

    /// Where on a way a place of the cut lies.
    fn told(&self, way: &Way, p: Point3) -> f64 {
        let (q, angle) = self.of.unwound(p);
        let Way::Back { circle, ends: [from, to], .. } = way else { return angle };
        let round = q - circle.center;
        let [looks, _] = self.looks(angle);
        let t = acos(((from + to - 2.0 * angle) / (to - from)).clamp(-1.0, 1.0));
        if looks.x * round.y - looks.y * round.x < 0.0 { -t } else { t }
    }

    /// How much a step along the line rises, at an angle.
    fn climbs(&self, line: &Line2, angle: f64) -> f64 {
        line.dir.vec().dot(self.looks(angle)[0])
    }

    /// The angles between two where the plane touches the circle: there the cut turns back.
    fn touches(&self, circle: &Circle2, from: f64, to: f64) -> Vec<f64> {
        let wide = |a: f64| self.looks(a)[0].length();
        let mut all = vec![];
        let n = ((to - from) / TAU * f64::from(PARTS)).ceil().max(1.0) as usize;
        let at = |k: usize| if k == n { to } else { from + (to - from) * k as f64 / n as f64 };
        for sign in [1.0, -1.0] {
            let high = |a: f64| self.at(a, circle.center) + sign * circle.radius * wide(a);
            let slope = |a: f64| {
                let [looks, turns] = self.looks(a);
                let w = looks.length();
                let round = circle.radius * looks.x * turns.x + circle.radius * looks.y * turns.y;
                let turned = if w > 0.0 { round / w } else { 0.0 };
                circle.center.x * turns.x + circle.center.y * turns.y + self.rate * self.of.climb + sign * turned
            };
            // Between two places where it stands still it is zero once at the most.
            let mut still = vec![from];
            still.extend((0..n).filter_map(|k| bracketed_root(slope, at(k), at(k + 1), 1e-12)));
            still.push(to);
            all.extend(still.windows(2).filter_map(|w| bracketed_root(high, w[0], w[1], 1e-15)));
        }
        all
    }

    /// Adds the cubics from `a` to `b`, places and where on the way they are, each with its end.
    fn bent(
        &self,
        way: &Way,
        a: (Point3, f64),
        b: (Point3, f64),
        halvings: u32,
        out: &mut Vec<(Option<CutArc>, Point3)>,
    ) {
        let chord = b.0 - a.0;
        let long = chord.length();
        let ways = [a.0, b.0].map(|p| Dir3::new(self.along(p)).map_or(chord * (1.0 / long), Dir3::vec));
        let turns = ways[0].dot(ways[1]);
        if turns > 0.2 && ways.iter().all(|w| w.dot(chord) > 0.0) {
            // As long as an arc of a circle asks for that turns as far.
            let share = long * 2.0 / (3.0 * (1.0 + (0.5 * (1.0 + turns)).sqrt()));
            let by = [a.0 + ways[0] * share, b.0 - ways[1] * share];
            let strays = |t: f64| {
                let (m, n) = (by[0].lerp(by[1], t), a.0.lerp(by[0], t));
                let p = n.lerp(m, t).lerp(m.lerp(by[1].lerp(b.0, t), t), t);
                self.of.within(p).abs() > STRAYS * self.along(p).length()
            };
            if halvings == 0 || long <= STRAYS || ![0.25, 0.5, 0.75].into_iter().any(strays) {
                out.push((Some(CutArc::Bent(by)), b.0));
                return;
            }
        }
        if halvings == 0 || long <= STRAYS {
            out.push((Some(CutArc::Bent([1.0, 2.0].map(|k| a.0.lerp(b.0, k / 3.0)))), b.0));
            return;
        }
        let t = 0.5 * (a.1 + b.1);
        let middle = (self.place(way, t), t);
        self.bent(way, a, middle, halvings - 1, out);
        self.bent(way, middle, b, halvings - 1, out);
    }

    /// The parts of the cut between two angles, each with these.
    fn ways(&self, from: f64, to: f64) -> Vec<(Way<'_>, [f64; 2])> {
        match &self.of.of.meridian {
            Meridian::Line(line) => {
                // Where the line does not climb over the plane the cut runs off along it, and comes back on the other
                // side.
                let up = line.dir.y() * self.rate * self.of.tilt.x();
                let most = Vec2::new(line.dir.x() * self.lean, line.dir.y() * self.back);
                let (round, way) = if most.y == 0.0 { (most.x, 0.0) } else { (most.length(), atan2(most.y, most.x)) };
                let mut ends = vec![-PI, PI];
                if round.abs() > 1e-12 && up.abs() < round.abs() {
                    let turn = acos(-up / round);
                    ends.extend([turn, -turn].map(|t| normalize_angle(self.toward + way + t + PI) - PI));
                    sort_by(&mut ends, f64::total_cmp);
                }
                let way =
                    |w: &[f64]| (Way::Once { line, up: self.climbs(line, 0.5 * (w[0] + w[1])) >= 0.0 }, [w[0], w[1]]);
                ends.windows(2).map(way).collect()
            }
            Meridian::Arc { circle, ccw } => {
                let mut ends = self.touches(circle, from, to);
                ends.extend([from, to]);
                sort_by(&mut ends, f64::total_cmp);
                let last = ends.len() - 2;
                let mut all = vec![];
                for (i, w) in ends.windows(2).enumerate() {
                    let middle = 0.5 * (w[0] + w[1]);
                    let wide = circle.radius * self.looks(middle)[0].length();
                    if w[0] < w[1] && self.at(middle, circle.center).abs() <= wide {
                        // At a side of the face it does not turn back: it goes on to where it does, or as far as is
                        // looked. That may lie so near that no edge is cut twice, and then the cut runs round it.
                        let on = 0.5 * (w[1] - w[0]);
                        let [low, high] = [w[0] - on, w[1] + on];
                        let from = |a: f64| self.touches(circle, low, a).into_iter().fold(low, f64::max);
                        let to = |b: f64| self.touches(circle, b, high).into_iter().fold(high, f64::min);
                        let ends = [if i == 0 { from(w[0]) } else { w[0] }, if i == last { to(w[1]) } else { w[1] }];
                        all.push((Way::Back { circle, ends, up: !*ccw }, [w[0], w[1]]));
                    }
                }
                all
            }
        }
    }

    /// The runs of the cut within the face, from an edge to an edge, by the places of one way.
    fn runs(&self, way: &Way, all: Vec<Place>, fresh: &mut usize) -> Option<Vec<[Place; 2]>> {
        let all = self.order(way, all);
        let turned = usize::from(all[0].1.leaves);
        let mut out = vec![];
        for [a, mut b] in pairs(&all, turned, |h| h.1.leaves)? {
            // The last one goes on round over the start.
            if let Way::Back { .. } = way
                && (b.0 - a.0) * way.sign() < 0.0
            {
                b.0 += TAU * way.sign();
            }
            if turned == 1 && a.1.at == b.1.at && (b.0 - a.0).abs() > PI {
                let t = 0.5 * (a.0 + b.0);
                let middle = (t, Hit::within(self.place(way, t), fresh));
                out.extend([[a, middle], [middle, b]]);
            } else {
                out.push([a, b]);
            }
        }
        Some(out)
    }

    /// The places of one way in the order the cut passes them, from after its longest stretch without any where it
    /// comes round. Those at one angle go by how far along the cut they lie, and two at one corner by which edge leaves
    /// it first as the plane rises.
    fn order(&self, way: &Way, mut all: Vec<Place>) -> Vec<Place> {
        let on = way.sign();
        sort_by(&mut all, |a, b| (a.0 * on).total_cmp(&(b.0 * on)));
        if let Way::Back { .. } = way {
            let gap =
                |i: usize| (all[i].0 - all[(i + all.len() - 1) % all.len()].0) * on + if i == 0 { TAU } else { 0.0 };
            let from = (1..all.len()).fold(0, |best, i| if gap(i) > gap(best) { i } else { best });
            all[..from].iter_mut().for_each(|p| p.0 += TAU * on);
            all.rotate_left(from);
        }
        for alike in all.chunk_by_mut(|a, b| (b.0 - a.0).abs() <= ALIKE) {
            let from = alike[0].1.at;
            let along = Dir3::new(self.along(from)).map_or(Vec3::ZERO, Dir3::vec);
            let far = |h: &Hit| [(h.at - from).dot(along), h.gone(self.normal.vec(), along)];
            sort_by(alike, |(_, a), (_, b)| {
                let (a, b) = (far(a), far(b));
                a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]))
            });
        }
        all
    }

    /// Whether the plane is one of the half planes that the meridian comes to lie in.
    fn lies(&self, limit: f64) -> bool {
        if self.back == 0.0 {
            return self.rate.abs() < 1e-9 && self.off.abs() <= limit;
        }
        [0.5, -0.5].into_iter().any(|side| {
            let angle = normalize_angle(self.toward + side * PI + PI) - PI;
            self.looks(angle)[0].length() < 1e-9 && self.at(angle, Point2::ORIGIN).abs() <= limit
        })
    }

    /// A cut through the axis: the meridian itself, on either side of it.
    fn through(&self, hits: &[Hit]) -> Option<Pieces> {
        let mut out = vec![];
        for side in [1.0, -1.0] {
            let angle = normalize_angle(self.toward + side * 0.5 * PI + PI) - PI;
            let here = |h: &&Hit| (h.at - self.of.of.axis.origin).dot(spoke(&self.of.of.axis, angle)) > 0.0;
            let (from, to): (Vec<Hit>, Vec<Hit>) = hits.iter().filter(here).partition(|h| !h.leaves);
            let (a, b) = match (&from[..], &to[..]) {
                ([], []) => continue,
                ([a], [b]) => (*a, *b),
                _ => return None,
            };
            let arc = match &self.of.of.meridian {
                Meridian::Arc { circle, ccw } if a.at != b.at => {
                    let axis = if *ccw { self.normal } else { -self.normal };
                    Arc3::between(self.point(angle, circle.center), axis, a.at, b.at).map(CutArc::Round)
                }
                _ => None,
            };
            out.push(([a, b], arc));
        }
        Some(out)
    }
}

impl Way<'_> {
    /// Which way along it the cut goes.
    fn sign(&self) -> f64 {
        let (Way::Once { up, .. } | Way::Back { up, .. }) = self;
        if *up { 1.0 } else { -1.0 }
    }
}

impl Cut<'_> {
    /// The pieces the plane cuts from a face that rises as it turns, between two angles.
    pub(super) fn rising(
        &self,
        of: &Rising,
        [from, to]: [f64; 2],
        face: usize,
        hits: Vec<(usize, Hit)>,
        fresh: &mut usize,
    ) -> Result<Pieces, Unclear> {
        let unclear = Unclear::Corners { face };
        let h = Heights::new(of, self.plane);
        let hits: Vec<Hit> = hits.into_iter().map(|(_, h)| h).collect();
        let tol = hits.iter().map(|h| h.tol).fold(0.0, f64::max);
        if h.lies(2.0 * tol) {
            // Along a half plane that leans it goes through the axis too, but aslant on the other side.
            return if of.tilt.y() == 0.0 { h.through(&hits).ok_or(unclear) } else { Err(unclear) };
        }
        let ways = h.ways(from, to);
        let mut on: Vec<Vec<Place>> = vec![vec![]; ways.len()];
        let mut beside: Vec<Hit> = vec![];
        for hit in hits {
            let angle = of.unwound(hit.at).1;
            let far = |(_, ends): &(Way, [f64; 2])| (ends[0] - angle).max(angle - ends[1]).max(0.0);
            match (0..ways.len()).min_by(|a, b| far(&ways[*a]).total_cmp(&far(&ways[*b]))) {
                Some(i) if far(&ways[i]) <= BESIDE => on[i].push((h.told(&ways[i].0, hit.at), hit)),
                _ => beside.push(hit),
            }
        }
        let mut out = vec![];
        // There the plane only touches the face, within the tolerance of a corner.
        for pair in beside.chunks(2) {
            match pair {
                [a, b] if a.at == b.at && a.leaves != b.leaves => {
                    out.push((if a.leaves { [*b, *a] } else { [*a, *b] }, None));
                }
                _ => return Err(unclear),
            }
        }
        for ((way, _), all) in ways.iter().zip(on) {
            let runs = if all.is_empty() { self.whole(&h, way, face, fresh) } else { h.runs(way, all, fresh) };
            for [(s, a), (t, b)] in runs.ok_or(unclear)? {
                if a.at == b.at || matches!(way, Way::Once { .. }) && (t - s).abs() <= STRAIGHT {
                    out.push(([a, b], None));
                } else {
                    let mut ends = vec![];
                    h.bent(way, (a.at, s), (b.at, t), HALVINGS, &mut ends);
                    strung([a, b], ends, fresh, &mut out);
                }
            }
        }
        Ok(out)
    }

    /// A way that crosses no edge: all of it where it goes round within the face. It may touch an edge, so two of three
    /// places tell on which side of the edges it lies.
    fn whole(&self, h: &Heights, way: &Way, face: usize, fresh: &mut usize) -> Option<Vec<[Place; 2]>> {
        let Way::Back { .. } = way else { return Some(vec![]) };
        let ends = [-0.5, 0.0, 0.5].map(|t| t * PI * way.sign()).map(|t| (t, Hit::within(h.place(way, t), fresh)));
        let f = &self.body.faces[face];
        let flat = self.body.flat(f);
        let inside = ends.iter().filter(|(_, h)| covers(&f.surface, &flat, h.at)).count() > 1;
        let [a, _, b] = ends;
        Some(if inside { vec![[a, b], [b, (a.0 + TAU * way.sign(), a.1)]] } else { vec![] })
    }
}
