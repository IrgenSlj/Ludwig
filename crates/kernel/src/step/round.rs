//! A ball's face as a body wants it. Any line through the middle of a ball may be its axis, so one is chosen that is clear of the
//! face's circles; the face then has its outline there, or is parted along it.

use super::read::Unread;
use super::whole::{Rough, Use, Way, Whole};
use crate::ball::{Lies, POLE};
use crate::draft::{Meridian, Surface, Turned, Vertex};
use ludwig_math::num::{cos, normalize_angle, sin};
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use std::f64::consts::PI;

/// So many more axes are tried.
const ANYWHERE: u32 = 32;

impl Rough {
    pub fn on_ball(&mut self, face: &Whole, t: &Turned) -> Result<Vec<Whole>, Unread> {
        if face.loops.is_empty() {
            return Ok(self.ball(face, t));
        }
        let Some((middle, _)) = t.ball() else { return Ok(vec![face.clone()]) };
        let circles = face.loops.iter().flatten().filter_map(|u| Some(self.edges[u.0].curve.as_ref()?.1));
        // Then through the middle of what a loop goes round, and then anywhere, evenly spread over the ball.
        let middles = face.loops.iter().filter_map(|l| {
            let points = l.iter().flat_map(|u| self.along(u.0));
            Dir3::new(points.fold(Vec3::ZERO, |sum, p| sum + (p - middle)))
        });
        let spread = (0..ANYWHERE).filter_map(|n| {
            let (high, turn) = ((f64::from(n) + 0.5) / f64::from(ANYWHERE), 2.399_963_229_728_653 * f64::from(n));
            let wide = (1.0 - high * high).sqrt();
            Dir3::new(t.axis.x() * (wide * cos(turn)) + t.axis.y() * (wide * sin(turn)) + t.axis.z() * high)
        });
        let others: Vec<Dir3> = circles.chain(middles).chain(spread).collect();
        // Its own axis first: a face that is as we write one stays as it is.
        let seen = std::iter::once(*t).chain(others.into_iter().map(|axis| about(t, Frame::new(middle, axis, None))));
        for t in seen {
            let loops: Vec<Vec<Use>> = face.loops.iter().map(|l| self.pieces(l)).collect();
            if !loops.iter().flatten().all(|u| self.clear(u.0, &t)) {
                continue;
            }
            let (surface, way) = (Surface::Turned(t), Way::Round(t.axis));
            let winds: Vec<i32> = loops.iter().map(|l| self.winds(l, &way)).collect();
            let whole = |loops, outlined| Whole { surface, loops, outlined, ..face.clone() };
            let faces = if winds.iter().any(|w| *w != 0) {
                let Some(two) = self.halves(&surface, &way, loops, &winds) else { continue };
                Vec::from(two.map(|loops| whole(loops, true)))
            } else if loops.iter().map(|l| self.spread(l, &t)).sum::<f64>() > 0.0 {
                vec![whole(loops, face.outlined)]
            } else {
                // Both poles lie in it.
                continue;
            };
            faces.iter().flat_map(|f| f.loops.iter().flatten()).for_each(|u| self.part_turns(u.0, &t));
            return Ok(faces);
        }
        Err(Unread::Wanted { id: face.id, what: "an axis that is clear of its edges" })
    }

    /// Whether no pole lies on an edge or on the circle it is a part of; ends may.
    fn clear(&self, e: usize, t: &Turned) -> bool {
        let (Some(arc), Some((center, axis, _)), Some((middle, radius))) =
            (self.oval(e), self.edges[e].curve.clone(), t.ball())
        else {
            return false;
        };
        let inside =
            |p: Point3| arc.distance(p) <= POLE && self.edges[e].ends.iter().all(|v| self.at(*v).distance(p) > POLE);
        match t.lies(center, axis) {
            Lies::Straight => ![1.0, -1.0].iter().any(|s| inside(middle + t.axis.z() * (s * radius))),
            Lies::Pole => false,
            Lies::Wave => true,
        }
    }

    /// Parts an edge where it turns back round the axis.
    fn part_turns(&mut self, e: usize, t: &Turned) {
        for (e, _) in self.pieces(&[(e, true)]) {
            let Some((center, axis, _)) = self.edges[e].curve else { continue };
            for p in t.turns(center, axis).into_iter().flatten() {
                // The first place may have parted it.
                for (e, _) in self.pieces(&[(e, true)]) {
                    let far = self.edges[e].ends.iter().all(|v| self.at(*v).distance(p) > POLE);
                    if far && self.oval(e).is_some_and(|arc| arc.distance(p) <= POLE) {
                        self.part(e, p);
                    }
                }
            }
        }
    }

    /// The area on the ball to the left of a loop that does not go round the axis, up to a factor; less than nothing when both
    /// poles lie there.
    fn spread(&self, ring: &[Use], t: &Turned) -> f64 {
        let way = Way::Round(t.axis);
        let mut points: Vec<Point3> = vec![];
        for u in ring {
            let mut all = self.along_way(u.0, &way);
            if !u.1 {
                all.reverse();
            }
            all.pop();
            points.extend(all);
        }
        if let Some(first) = points.iter().position(|p| way.forward(*p).length() > POLE) {
            points.rotate_left(first);
        }
        // Back where it starts, perhaps along a pole.
        points.extend(points.first().copied());
        // An area on a ball is what its angles and its heights enclose. A pole is a line there, as wide as a whole turn, and the
        // loop goes along it with the ball on its left.
        let out = if t.outward() { 1.0 } else { -1.0 };
        let middle = t.ball().map_or(0.0, |(middle, _)| t.axis.to_local(middle).z);
        let mut flat: Vec<Point2> = vec![];
        let mut pole = None;
        for p in points {
            let high = t.axis.to_local(p).z;
            let last = flat.last().copied();
            if way.forward(p).length() <= POLE {
                pole = Some(high);
                flat.extend(last.map(|l| Point2::new(l.x, high)));
                continue;
            }
            let angle = way.angle(p);
            let at = pole.take();
            let on = match (last, at) {
                (None, _) => angle,
                (Some(l), None) => l.x + normalize_angle(angle - l.x + PI) - PI,
                (Some(l), Some(high)) if (high > middle) == (out > 0.0) => l.x - normalize_angle(l.x - angle),
                (Some(l), Some(_)) => l.x + normalize_angle(angle - l.x),
            };
            flat.extend(at.map(|high| Point2::new(on, high)));
            flat.push(Point2::new(on, high));
        }
        let area = flat.iter().zip(flat.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f64>();
        area * out
    }

    /// A whole ball in two halves, pole to pole.
    fn ball(&mut self, face: &Whole, t: &Turned) -> Vec<Whole> {
        let [low, high] = [false, true].map(|up| {
            self.vertices.push(Vertex { at: t.end(up).unwrap_or(t.axis.origin), tol: Tol::RESOLUTION });
            self.vertices.len() - 1
        });
        let sides = [0.0, PI].map(|a| self.link(&Surface::Turned(*t), &Way::Round(t.axis), [low, high], a));
        let ccw = t.outward();
        // Seen from outside the half ahead of a meridian lies to its right as it climbs.
        let half = |i: usize| {
            let (a, b) = if ccw { (sides[1 - i], sides[i]) } else { (sides[i], sides[1 - i]) };
            Whole { loops: vec![vec![(a, true), (b, false)]], outlined: true, ..face.clone() }
        };
        vec![half(0), half(1)]
    }
}

/// A ball seen about another axis through its middle.
fn about(t: &Turned, axis: Frame) -> Turned {
    let Meridian::Arc { mut circle, ccw } = t.meridian else { return *t };
    circle.center = Point2::ORIGIN;
    Turned { axis, meridian: Meridian::Arc { circle, ccw } }
}
