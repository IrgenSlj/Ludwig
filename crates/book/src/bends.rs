//! How a pen's line goes from one node to the next. A quick hand leaves its nodes far apart, and straight pieces between them show as
//! corners in every bend; so each piece is a curve that leaves a node the way the one before came in. Where the nodes lie close nothing is
//! added, and where the hand turned sharply the corner stays.
//!
//! Places on a line are counted in its nodes, as [`Stroke::kept`] has them, whatever lies between two of them.

use crate::dash::lerp;
use crate::media::{self, Lays};
use crate::model::{Medium, Stroke};
use crate::outline::{self, Kept, Node};
use crate::{Point2, Vec2};
use ludwig_math::vec::Dir2;

/// A piece stays within this of its curve (screen pixels, as the stroke was drawn).
const FINE_PX: f64 = 0.05;
/// Where the way through a node leaves the piece before or after it by more than about 37 degrees there is a corner: the cosine.
const CORNER: f64 = 0.8;
/// The most parts one piece is made of.
const MOST: f64 = 12.0;

/// How the nodes of a line are joined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joined {
    Straight,
    /// In a curve, which its parts follow as near as this.
    Round(f64),
}

impl Joined {
    /// How a pen's nodes are joined, drawn at this scale. What went round the corners of an instrument goes straight from one to the next;
    /// and what is no ink only ever grows while it is drawn, so no piece of it may change when the next one comes.
    pub fn of(medium: Medium, rubs: bool, corners: bool, scale: f64) -> Self {
        let ink = media::of(medium).lays == Lays::Ink && !rubs;
        if ink && !corners { Joined::Round(FINE_PX * scale) } else { Joined::Straight }
    }

    /// The same for a stroke that is stored.
    pub fn stroke(medium: Medium, rubs: bool, of: &Stroke) -> Self {
        Self::of(medium, rubs, !of.turns.is_empty(), of.scale)
    }

    /// The same where the line is placed this much larger.
    pub fn larger(self, by: f64) -> Self {
        match self {
            Joined::Straight => self,
            Joined::Round(fine) => Joined::Round(fine * by),
        }
    }
}

/// A line with what lies between its nodes.
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub nodes: Vec<Node>,
    /// The place of each.
    places: Vec<f64>,
}

impl Course {
    pub fn new(nodes: &[Node], joined: Joined) -> Self {
        let mut out = Self { nodes: Vec::with_capacity(nodes.len()), places: Vec::with_capacity(nodes.len()) };
        let ways = match joined {
            Joined::Round(_) => ways(nodes),
            Joined::Straight => Vec::new(),
        };
        for (i, node) in nodes.iter().enumerate() {
            out.nodes.push(*node);
            out.places.push(i as f64);
            let (Joined::Round(fine), Some(next)) = (joined, nodes.get(i + 1)) else { continue };
            let Some(curve) = Piece::between(node.at, next.at, ways[i], ways[i + 1]) else { continue };
            let parts = curve.parts(fine);
            for k in 1..parts {
                let t = f64::from(k) / f64::from(parts);
                out.nodes.push(Node { at: curve.at(t), ..lerp(node, next, t) });
                out.places.push(i as f64 + t);
            }
        }
        out
    }

    /// Where a place is among the nodes there are now.
    fn inside(&self, place: f64) -> f64 {
        let i = self.places.partition_point(|p| *p <= place).saturating_sub(1);
        match self.places.get(i + 1) {
            Some(next) => i as f64 + (place - self.places[i]) / (next - self.places[i]),
            None => i as f64,
        }
    }

    /// From one place on it to another, as [`outline::stretch`] does.
    pub fn stretch(&self, [from, to]: [f64; 2]) -> Vec<(f64, Node)> {
        let Some(&last) = self.places.last() else { return Vec::new() };
        let to = to.min(last);
        let from = from.min(to);
        let mut all = outline::stretch(&self.nodes, [self.inside(from), self.inside(to)]);
        let n = all.len();
        for (k, (place, _)) in all.iter_mut().enumerate() {
            // Only its ends lie between two of the nodes.
            *place = match k {
                0 => from,
                _ if k + 1 == n => to,
                _ => self.places[*place as usize],
            };
        }
        all
    }

    /// Its stretches, as [`outline::stretches`] has them.
    pub fn stretches(&self, kept: &[[f64; 2]]) -> Vec<Kept> {
        let kept: Vec<[f64; 2]> = kept.iter().map(|k| k.map(|place| self.inside(place))).collect();
        outline::stretches(&self.nodes, &kept)
    }
}

/// Which way the line goes through each node, where it has one way there.
fn ways(nodes: &[Node]) -> Vec<Option<Dir2>> {
    let chord = |i: usize| {
        let d = nodes.get(i + 1)?.at - nodes[i].at;
        Some((Dir2::new(d)?, d.length()))
    };
    let through = |i: usize| {
        let ((a, before), (b, after)) = (chord(i.checked_sub(1)?)?, chord(i)?);
        // The nearer neighbour says more of the way here.
        let way = Dir2::new(a.vec() * after + b.vec() * before)?;
        (way.dot(a) > CORNER && way.dot(b) > CORNER).then_some(way)
    };
    (0..nodes.len()).map(through).collect()
}

/// A curve from one node to the next, by its four points.
struct Piece([Point2; 4]);

impl Piece {
    /// Where only one end has a way, the line bends as evenly to the other. Without any it is straight.
    fn between(a: Point2, b: Point2, from: Option<Dir2>, to: Option<Dir2>) -> Option<Self> {
        let d = b - a;
        let along = Dir2::new(d)?.vec();
        let mirrored = |way: Dir2| along * (2.0 * along.dot(way.vec())) - way.vec();
        let (from, to): (Vec2, Vec2) = match (from, to) {
            (Some(f), Some(t)) => (f.vec(), t.vec()),
            (Some(f), None) => (f.vec(), mirrored(f)),
            (None, Some(t)) => (mirrored(t), t.vec()),
            (None, None) => return None,
        };
        // So long that an even bend is as good as an arc.
        let arm = 2.0 * d.length() / (3.0 * (1.0 + 0.5 * (along.dot(from) + along.dot(to))));
        Some(Self([a, a + from * arm, b - to * arm, b]))
    }

    /// Into how many parts it goes, so that none is farther off than `fine`.
    fn parts(&self, fine: f64) -> u32 {
        let [a, b, c, d] = self.0;
        let Some(along) = Dir2::new(d - a) else { return 1 };
        let off = 0.75 * along.vec().cross(b - a).abs().max(along.vec().cross(c - a).abs());
        (off / fine).sqrt().ceil().clamp(1.0, MOST) as u32
    }

    fn at(&self, t: f64) -> Point2 {
        let [a, b, c, d] = self.0;
        let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
        ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_math::num::{cos, sin};

    const ROUND: Joined = Joined::Round(FINE_PX);

    /// Nodes on a circle of 50 px, each this many degrees on.
    fn circle(step: f64, n: usize) -> Vec<Node> {
        let at = |k: usize| (k as f64 * step).to_radians();
        (0..n).map(|k| Node::even(Point2::new(50.0 * cos(at(k)), 50.0 * sin(at(k))), 1.0)).collect()
    }

    /// The sharpest turn at a node, in degrees.
    fn sharpest(nodes: &[Node]) -> f64 {
        let way = |w: &[Node]| Dir2::new(w[1].at - w[0].at).expect("apart");
        let turn = |w: &[Node]| way(&w[..2]).dot(way(&w[1..])).clamp(-1.0, 1.0);
        nodes.windows(3).map(turn).fold(1.0, f64::min).acos().to_degrees()
    }

    /// A quick bend, eight nodes to the round: joined straight, it lies 3.8 px off at the middle of each piece.
    #[test]
    fn a_quick_bend_is_round() {
        let course = Course::new(&circle(45.0, 8), ROUND);
        let middles = course.nodes.windows(2).map(|w| w[0].at.lerp(w[1].at, 0.5));
        let off = middles.map(|p| (p.distance(Point2::ORIGIN) - 50.0).abs()).fold(0.0, f64::max);
        assert!(off < 0.1, "{off} px off the circle");
        assert!(sharpest(&course.nodes) < 8.0, "a turn of {} degrees", sharpest(&course.nodes));
    }

    #[test]
    fn a_slow_line_and_a_straight_one_stay_as_they_are() {
        let slow = circle(2.0, 40);
        let straight: Vec<Node> = (0..6).map(|k| Node::even(Point2::new(k as f64 * 90.0, 7.0), 1.0)).collect();
        for nodes in [slow, straight, circle(45.0, 2), circle(0.0, 3), vec![]] {
            assert_eq!(Course::new(&nodes, ROUND).nodes, nodes);
        }
    }

    #[test]
    fn a_corner_stays() {
        let p = |x, y| Node::even(Point2::new(x, y), 1.0);
        let zigzag = vec![p(0.0, 0.0), p(40.0, 60.0), p(80.0, 0.0), p(120.0, 60.0)];
        assert_eq!(Course::new(&zigzag, ROUND).nodes, zigzag);
    }

    /// A long piece beside a short one across it: a line through both would swing out on the long one, and back over where it came from.
    #[test]
    fn beside_a_corner_it_does_not_swing_back() {
        let p = |x, y| Node::even(Point2::new(x, y), 1.0);
        let hand = vec![p(-107.4, -13.1), p(-103.0, -21.0), p(-98.6, 12.2), p(-94.1, 14.9), p(-89.7, 14.0)];
        let course = Course::new(&hand, ROUND);
        assert!(course.nodes.windows(2).all(|w| w[0].at.x < w[1].at.x), "{:?}", course.nodes);
    }

    #[test]
    fn places_count_the_nodes_it_had() {
        let nodes = circle(45.0, 8);
        let course = Course::new(&nodes, ROUND);
        for (i, node) in nodes.iter().enumerate() {
            let at = i as f64;
            assert_eq!(course.stretch([at, at]), vec![(at, *node)]);
        }
        let [a, b] = [[0.0, 2.3], [2.3, 9.0]].map(|k| course.stretch(k));
        assert_eq!(a.last(), b.first(), "two stretches that share a place share the node");
        assert_eq!([a[0].0, a[a.len() - 1].0, b[b.len() - 1].0], [0.0, 2.3, 7.0]);
        assert!(a.windows(2).chain(b.windows(2)).all(|w| w[0].0 < w[1].0), "{a:?} {b:?}");
        let kept: Vec<Vec<Node>> = course.stretches(&[[0.0, 2.3], [2.3, 7.0]]).into_iter().map(|k| k.nodes).collect();
        assert_eq!(kept, [a, b].map(|s| s.into_iter().map(|(_, n)| n).collect::<Vec<_>>()));
    }

    #[test]
    fn joined_straight_it_is_the_nodes() {
        let nodes = circle(45.0, 8);
        let course = Course::new(&nodes, Joined::Straight);
        assert_eq!(course.nodes, nodes);
        assert_eq!(course.stretch([1.25, 4.5]), outline::stretch(&nodes, [1.25, 4.5]));
    }
}
