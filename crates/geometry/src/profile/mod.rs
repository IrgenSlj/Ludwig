//! Authored planar profiles: analytic lines and circular arcs with persistent
//! segment identities, validated before any kernel sees them.
//!
//! A segment is a curve of the 2D kernel, which also says where two of them cross and how far apart they are. The
//! areas of boundaries and sections are in `area`; this file validates and measures whole profiles.

mod area;

use std::collections::BTreeSet;
use std::fmt;

use glam::DVec2;
use ludwig_math::area::{LoopError, Span, loop_winding};
use ludwig_math::interval::Box2;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, RESOLUTION, Tol};
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Refusal, Seg};
use ludwig_plane::gap::gap;
use ludwig_plane::hit::{Hit, hits};

pub use area::{SectionEdge, loop_signed_area, section_area};
pub use ludwig_plane::curve::Curve;

fn point(p: DVec2) -> Point2 {
    Point2::new(p.x, p.y)
}

fn tolerance(mm: f64) -> Tol {
    Tol::new(mm.clamp(RESOLUTION, MAX_TOL)).unwrap_or(Tol::RESOLUTION)
}

/// Persistent identity of an authored segment. Survives regeneration and save.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SegmentId(String);

impl SegmentId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SegmentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A segment of a profile with its persistent identity.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub id: SegmentId,
    pub curve: Curve,
}

impl Segment {
    pub fn line(id: impl Into<String>, from: DVec2, to: DVec2, tol_mm: f64) -> Result<Self, ProfileError> {
        let id = SegmentId::new(id);
        match Seg::new(point(from), point(to), tolerance(tol_mm)) {
            Ok(seg) => Ok(Self { id, curve: seg.into() }),
            Err(Refusal::Degenerate) => Err(ProfileError::Degenerate { segment: id, length_mm: from.distance(to) }),
            Err(_) => Err(ProfileError::NonFinite { segment: id }),
        }
    }

    /// About `center`, its radius the distance from there to where it starts.
    pub fn arc(
        id: impl Into<String>,
        [from, to]: [DVec2; 2],
        center: DVec2,
        ccw: bool,
        tol_mm: f64,
    ) -> Result<Self, ProfileError> {
        let id = SegmentId::new(id);
        let radius = from.distance(center);
        match Arc::new(point(center), point(from), point(to), ccw, tolerance(tol_mm)) {
            Ok(arc) => Ok(Self { id, curve: arc.into() }),
            Err(Refusal::Degenerate) => {
                Err(ProfileError::Degenerate { segment: id, length_mm: radius.min(from.distance(to)) })
            }
            Err(Refusal::OffCircle) => {
                Err(ProfileError::ArcRadiusMismatch { segment: id, deviation_mm: (to.distance(center) - radius).abs() })
            }
            Err(_) => Err(ProfileError::NonFinite { segment: id }),
        }
    }

    /// Where it starts and ends; a profile takes no curve without ends.
    pub fn ends(&self) -> [DVec2; 2] {
        let (a, b) = self.curve.ends().unwrap_or((self.curve.at(0.0), self.curve.at(1.0)));
        [a, b].map(|p| DVec2::new(p.x, p.y))
    }

    pub fn start(&self) -> DVec2 {
        self.ends()[0]
    }

    pub fn end(&self) -> DVec2 {
        self.ends()[1]
    }
}

/// Validation failures, named in the order the checks run.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileError {
    NonFinite {
        segment: SegmentId,
    },
    TooFewSegments {
        count: usize,
    },
    DuplicateSegmentId {
        segment: SegmentId,
    },
    ArcRadiusMismatch {
        segment: SegmentId,
        deviation_mm: f64,
    },
    OpenBoundary {
        after: SegmentId,
        before: SegmentId,
        gap_mm: f64,
    },
    Degenerate {
        segment: SegmentId,
        length_mm: f64,
    },
    SelfIntersection {
        a: SegmentId,
        b: SegmentId,
        at: DVec2,
    },
    ZeroArea {
        area_mm2: f64,
    },
    /// A whole circle or a free curve.
    Unsupported {
        segment: SegmentId,
    },
}

impl ProfileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NonFinite { .. } => "non_finite",
            Self::TooFewSegments { .. } => "too_few_segments",
            Self::DuplicateSegmentId { .. } => "duplicate_segment_id",
            Self::ArcRadiusMismatch { .. } => "arc_radius_mismatch",
            Self::OpenBoundary { .. } => "open_boundary",
            Self::Degenerate { .. } => "degenerate_segment",
            Self::SelfIntersection { .. } => "self_intersection",
            Self::ZeroArea { .. } => "zero_area",
            Self::Unsupported { .. } => "curve_unsupported",
        }
    }
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { segment } => {
                write!(f, "segment {segment} has a value that is not finite or lies outside the model")
            }
            Self::TooFewSegments { count } => write!(f, "a closed profile needs at least 2 segments, got {count}"),
            Self::DuplicateSegmentId { segment } => write!(f, "segment id {segment} is used twice"),
            Self::ArcRadiusMismatch { segment, deviation_mm } => {
                write!(f, "arc {segment} end points are {deviation_mm} mm off its radius")
            }
            Self::OpenBoundary { after, before, gap_mm } => {
                write!(f, "open boundary: {gap_mm} mm gap between the end of {after} and the start of {before}")
            }
            Self::Degenerate { segment, length_mm } => write!(f, "segment {segment} is degenerate ({length_mm} mm)"),
            Self::SelfIntersection { a, b, at } => {
                write!(f, "segments {a} and {b} intersect at ({}, {})", at.x, at.y)
            }
            Self::ZeroArea { area_mm2 } => write!(f, "profile encloses no area ({area_mm2} mm2)"),
            Self::Unsupported { segment } => write!(f, "segment {segment} is neither a line nor an arc"),
        }
    }
}

impl std::error::Error for ProfileError {}

/// The least that things in two boxes can be apart, along x or y.
fn apart(a: &Box2, b: &Box2) -> f64 {
    let x = (a.min.x - b.max.x).max(b.min.x - a.max.x);
    x.max(a.min.y - b.max.y).max(b.min.y - a.max.y)
}

/// The pairs of boxes no more than `tol` apart, the earlier one first, in order. Along the longer side of them all each box is held
/// only against those that begin before it ends: a curve made much larger comes in more pieces than every pair of them can be asked.
fn near(boxes: &[Box2], tol: f64) -> Vec<(usize, usize)> {
    let side = |along: fn(Point2) -> f64| {
        let least = boxes.iter().map(|b| along(b.min)).fold(f64::INFINITY, f64::min);
        boxes.iter().map(|b| along(b.max)).fold(f64::NEG_INFINITY, f64::max) - least
    };
    let along: fn(Point2) -> f64 = if side(|p| p.x) >= side(|p| p.y) { |p| p.x } else { |p| p.y };
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    sort_by(&mut order, |&a, &b| along(boxes[a].min).total_cmp(&along(boxes[b].min)));
    let mut pairs = Vec::new();
    for (k, &a) in order.iter().enumerate() {
        let end = along(boxes[a].max) + tol;
        // What begins within a rounding of the end is still asked: `apart` decides.
        let ahead = order[k + 1..].iter().take_while(|&&b| along(boxes[b].min) <= end.next_up());
        pairs.extend(ahead.filter(|&&b| apart(&boxes[a], &boxes[b]) <= tol).map(|&b| (a.min(b), a.max(b))));
    }
    sort_by(&mut pairs, Ord::cmp);
    pairs
}

/// The corners, and how the boundary goes on from each.
fn ring(segments: &[Segment]) -> (Vec<Point2>, Vec<Span>) {
    segments.iter().map(|s| (point(s.start()), s.curve.way())).unzip()
}

/// A validated, closed, simple planar profile. Construct with [`Profile::new`].
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    segments: Vec<Segment>,
    /// What each segment lies in: most pairs are far apart, and their curves need not be asked.
    boxes: Vec<Box2>,
    signed_area: f64,
}

impl Profile {
    /// Validates the segments with coincidence tolerance `tol_mm` and returns the profile.
    ///
    /// Checks, in order: segment count, unique ids, lines and arcs only, closure, segments longer than the
    /// tolerance, no self-intersection, non-zero area.
    pub fn new(segments: Vec<Segment>, tol_mm: f64) -> Result<Self, ProfileError> {
        if segments.len() < 2 {
            return Err(ProfileError::TooFewSegments { count: segments.len() });
        }
        let mut seen = BTreeSet::new();
        for s in &segments {
            if !seen.insert(s.id.clone()) {
                return Err(ProfileError::DuplicateSegmentId { segment: s.id.clone() });
            }
        }
        if let Some(s) = segments.iter().find(|s| !matches!(s.curve, Curve::Seg(_) | Curve::Arc(_))) {
            return Err(ProfileError::Unsupported { segment: s.id.clone() });
        }
        let n = segments.len();
        for i in 0..n {
            let (a, b) = (&segments[i], &segments[(i + 1) % n]);
            let gap_mm = a.end().distance(b.start());
            if gap_mm > tol_mm {
                return Err(ProfileError::OpenBoundary { after: a.id.clone(), before: b.id.clone(), gap_mm });
            }
        }
        for s in &segments {
            let radius = if let Curve::Arc(a) = &s.curve { a.radius() } else { f64::INFINITY };
            let length_mm = s.curve.length().min(radius);
            if length_mm <= tol_mm {
                return Err(ProfileError::Degenerate { segment: s.id.clone(), length_mm });
            }
        }
        let tol = tolerance(tol_mm);
        let boxes: Vec<Box2> = segments.iter().map(|s| s.curve.bbox()).collect();
        for (i, j) in near(&boxes, tol.mm()) {
            let (a, b) = (&segments[i], &segments[j]);
            // Neighbours meet where they join, and a pair of two segments at both ends.
            let next = (j == i + 1).then(|| a.end());
            let last = (i == 0 && j == n - 1).then(|| a.start());
            let joint = |p: Point2| [next, last].into_iter().flatten().any(|q| point(q).distance(p) <= tol_mm);
            let off = hits(&a.curve, &b.curve, tol).into_iter().find_map(|h| match h {
                Hit::Cross { at, .. } | Hit::Touch { at, .. } => (!joint(at)).then_some(at),
                Hit::Overlap { at, .. } => Some(at.into_iter().find(|&p| !joint(p)).unwrap_or(at[0])),
            });
            if let Some(at) = off {
                let at = DVec2::new(at.x, at.y);
                return Err(ProfileError::SelfIntersection { a: a.id.clone(), b: b.id.clone(), at });
            }
        }
        let signed_area = area::signed_area(&ring(&segments), tol_mm).map_err(|e| {
            let of = if let LoopError::ArcRadius { index } = e { index } else { 0 };
            let (segment, next) = (segments[of].id.clone(), segments[(of + 1) % n].start());
            match e {
                LoopError::ArcRadius { .. } => {
                    let deviation_mm =
                        segments[of].curve.nearest(point(next)).map_or(0.0, |q| q.1.distance(point(next)));
                    ProfileError::ArcRadiusMismatch { segment, deviation_mm }
                }
                LoopError::Shape | LoopError::NonFinite => ProfileError::NonFinite { segment },
            }
        })?;
        if signed_area.abs() <= tol_mm * tol_mm {
            return Err(ProfileError::ZeroArea { area_mm2: signed_area });
        }
        Ok(Self { segments, boxes, signed_area })
    }

    /// Axis-aligned rectangle, counter-clockwise, with ids `<prefix>.bottom|right|top|left`.
    pub fn rectangle(prefix: &str, min: DVec2, max: DVec2, tol_mm: f64) -> Result<Self, ProfileError> {
        let p = [min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)];
        let names = ["bottom", "right", "top", "left"];
        let side = |i: usize| Segment::line(format!("{prefix}.{}", names[i]), p[i], p[(i + 1) % 4], tol_mm);
        Self::new((0..4).map(side).collect::<Result<_, _>>()?, tol_mm)
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Signed enclosed area (positive when counter-clockwise), exact for lines and arcs.
    pub fn signed_area(&self) -> f64 {
        self.signed_area
    }

    pub fn area(&self) -> f64 {
        self.signed_area.abs()
    }

    pub fn is_ccw(&self) -> bool {
        self.signed_area > 0.0
    }

    pub fn perimeter(&self) -> f64 {
        self.segments.iter().map(|s| s.curve.length()).sum()
    }

    pub fn segment(&self, id: &str) -> Option<&Segment> {
        self.segments.iter().find(|s| s.id.as_str() == id)
    }

    /// Strict interior test by winding number. Points on the boundary are
    /// undefined; callers establish a positive clearance first.
    pub fn contains_point(&self, p: DVec2) -> bool {
        let (vertices, ways) = ring(&self.segments);
        loop_winding(&vertices, &ways, point(p)) != 0
    }

    /// Minimum distance between this boundary and another, with the nearest segment pair.
    pub fn clearance_to(&self, other: &Profile, tol_mm: f64) -> Clearance {
        let mut best = Clearance {
            distance_mm: f64::INFINITY,
            segment: self.segments[0].id.clone(),
            other_segment: other.segments[0].id.clone(),
        };
        for (a, of) in self.segments.iter().zip(&self.boxes) {
            for (b, by) in other.segments.iter().zip(&other.boxes) {
                if apart(of, by) >= best.distance_mm {
                    continue;
                }
                let d = gap(&a.curve, &b.curve, tolerance(tol_mm)).unwrap_or(0.0);
                if d < best.distance_mm {
                    best = Clearance { distance_mm: d, segment: a.id.clone(), other_segment: b.id.clone() };
                }
            }
        }
        best
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clearance {
    pub distance_mm: f64,
    pub segment: SegmentId,
    pub other_segment: SegmentId,
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 0.001;

    fn line(id: &str, a: (f64, f64), b: (f64, f64)) -> Segment {
        Segment::line(id, a.into(), b.into(), TOL).unwrap()
    }

    fn fixture_outer() -> Vec<Segment> {
        vec![
            line("seg-base", (0.0, 0.0), (1200.0, 0.0)),
            line("seg-right", (1200.0, 0.0), (1200.0, 1450.0)),
            Segment::arc(
                "seg-arc",
                [DVec2::new(1200.0, 1450.0), DVec2::new(0.0, 1450.0)],
                DVec2::new(600.0, 325.0),
                true,
                TOL,
            )
            .unwrap(),
            line("seg-left", (0.0, 1450.0), (0.0, 0.0)),
        ]
    }

    #[test]
    fn fixture_outer_area_matches_closed_form() {
        let p = Profile::new(fixture_outer(), TOL).unwrap();
        let closed_form = 1200.0 * 1450.0 + 1275.0_f64.powi(2) * (600.0_f64 / 1275.0).asin() - 600.0 * 1125.0;
        assert!((p.area() - closed_form).abs() < 1e-6, "{} vs {closed_form}", p.area());
        assert!(p.is_ccw());
        let arc_len = 1275.0 * 2.0 * (600.0_f64 / 1275.0).asin();
        assert!((p.perimeter() - (1200.0 + 2.0 * 1450.0 + arc_len)).abs() < 1e-9);
        // The arc passes through the apex.
        let apex = p.segment("seg-arc").unwrap().curve.at(0.5);
        assert!(apex.distance(Point2::new(600.0, 1600.0)) < 1e-9);
    }

    #[test]
    fn open_loop_names_the_gap() {
        let mut segs = fixture_outer();
        segs[3] = line("seg-left", (0.0, 1450.0), (0.0, 10.0));
        let err = Profile::new(segs, TOL).unwrap_err();
        match err {
            ProfileError::OpenBoundary { after, before, gap_mm } => {
                assert_eq!(after.as_str(), "seg-left");
                assert_eq!(before.as_str(), "seg-base");
                assert!((gap_mm - 10.0).abs() < 1e-12);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn bowtie_is_self_intersecting() {
        let segs = vec![
            line("s1", (0.0, 0.0), (1200.0, 0.0)),
            line("s2", (1200.0, 0.0), (0.0, 1450.0)),
            line("s3", (0.0, 1450.0), (1200.0, 1450.0)),
            line("s4", (1200.0, 1450.0), (0.0, 0.0)),
        ];
        match Profile::new(segs, TOL).unwrap_err() {
            ProfileError::SelfIntersection { a, b, at } => {
                assert_eq!((a.as_str(), b.as_str()), ("s2", "s4"));
                assert!(at.distance(DVec2::new(600.0, 725.0)) < 1e-9);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    /// Every pair near each other is found, in the order of asking each with each.
    #[test]
    fn near_finds_the_pairs_that_asking_all_finds() {
        for (wide, high) in [(900.0, 40.0), (40.0, 900.0), (0.0, 300.0)] {
            // Places without order, from a step that never comes round.
            let boxes: Vec<Box2> = (0..300)
                .map(|k| {
                    let part = |by: f64| (f64::from(k) * by).fract();
                    let min = Point2::new(part(0.618_034) * wide, part(0.414_214) * high);
                    Box2 { min, max: Point2::new(min.x + part(0.732_051) * 9.0, min.y + part(0.236_068) * 9.0) }
                })
                .collect();
            let all = (0..300).flat_map(|i| (i + 1..300).map(move |j| (i, j)));
            let all: Vec<_> = all.filter(|&(i, j)| apart(&boxes[i], &boxes[j]) <= TOL).collect();
            assert!(!all.is_empty());
            assert_eq!(near(&boxes, TOL), all, "{wide} by {high}");
        }
    }

    /// A smooth curve scaled by 2100 came in so many pieces that asking each with each took over 15 s (a night's find).
    #[test]
    fn an_outline_of_very_many_pieces_is_read() {
        const N: u32 = 200_000;
        let at = |k: u32| {
            let turn = f64::from(k % N) / f64::from(N) * core::f64::consts::TAU;
            (1e7 * turn.cos(), 1e7 * turn.sin())
        };
        let round = Profile::new((0..N).map(|k| line(&k.to_string(), at(k), at(k + 1))).collect(), TOL).unwrap();
        assert!((round.area() / (core::f64::consts::PI * 1e14) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn collinear_backtrack_is_rejected() {
        let segs = vec![
            line("s1", (0.0, 0.0), (10.0, 0.0)),
            line("s2", (10.0, 0.0), (5.0, 0.0)),
            line("s3", (5.0, 0.0), (0.0, 0.0)),
        ];
        assert!(Profile::new(segs, TOL).is_err());
    }

    #[test]
    fn arc_crossing_a_line_is_found() {
        // A chord across the arc cap.
        let arc = fixture_outer()[2].curve;
        let chord = line("chord", (0.0, 1500.0), (1200.0, 1500.0)).curve;
        let pts: Vec<Point2> = hits(&arc, &chord, tolerance(TOL)).iter().map(|h| arc.at(h.t1())).collect();
        assert_eq!(pts.len(), 2);
        // Chord at y = 1500 is 989.949 mm long between the crossings.
        assert!((pts[0].distance(pts[1]) - 989.949).abs() < 1e-3);
    }

    #[test]
    fn non_finite_and_degenerate_are_typed() {
        let code = |to: DVec2| Segment::line("seg-base", DVec2::ZERO, to, TOL).unwrap_err().code();
        assert_eq!((code(DVec2::new(f64::NAN, 0.0)), code(DVec2::ZERO)), ("non_finite", "degenerate_segment"));
        let bow = |to| Segment::arc("bow", [DVec2::X, to], DVec2::ZERO, true, TOL).unwrap_err().code();
        assert_eq!((bow(DVec2::Y * 1.1), bow(DVec2::X)), ("arc_radius_mismatch", "degenerate_segment"));
        // One that is long enough for its own tolerance but not for the profile's.
        let mut segs = fixture_outer();
        segs[0] = line("seg-base", (0.0, 0.0), (1199.9995, 0.0));
        segs.insert(1, Segment::line("short", DVec2::new(1199.9995, 0.0), DVec2::new(1200.0, 0.0), 1e-6).unwrap());
        assert_eq!(Profile::new(segs, TOL).unwrap_err().code(), "degenerate_segment");
    }

    #[test]
    fn clearance_and_containment_of_the_opening() {
        let outer = Profile::new(fixture_outer(), TOL).unwrap();
        let opening = Profile::rectangle("op", DVec2::new(110.0, 200.0), DVec2::new(1090.0, 1380.0), TOL).unwrap();
        let c = outer.clearance_to(&opening, TOL);
        assert!((c.distance_mm - 110.0).abs() < 1e-9, "{c:?}");
        assert!(outer.contains_point(DVec2::new(110.0, 200.0)));
        let thin = Profile::rectangle("op", DVec2::new(0.004, 200.0), DVec2::new(1090.0, 1380.0), TOL).unwrap();
        let c = outer.clearance_to(&thin, TOL);
        assert!((c.distance_mm - 0.004).abs() < 1e-9, "{c:?}");
        assert_eq!(c.segment.as_str(), "seg-left");
        // Clearance to the arc: top corners of a tall opening.
        let tall = Profile::rectangle("op", DVec2::new(110.0, 200.0), DVec2::new(1090.0, 1500.0), TOL).unwrap();
        let c = outer.clearance_to(&tall, TOL);
        let corner = DVec2::new(110.0, 1500.0);
        let expected = 1275.0 - corner.distance(DVec2::new(600.0, 325.0));
        assert!((c.distance_mm - expected).abs() < 1e-9, "{c:?} vs {expected}");
        assert!(!outer.contains_point(DVec2::new(600.0, 1600.5)));
        assert!(outer.contains_point(DVec2::new(600.0, 1599.5)));
    }

    #[test]
    fn loop_area_from_three_point_arcs() {
        let p = Profile::new(fixture_outer(), TOL).unwrap();
        let edges: Vec<_> = p
            .segments()
            .iter()
            .map(|s| {
                let r = if let Curve::Arc(a) = &s.curve { Some(a.radius()) } else { None };
                let mid = s.curve.at(0.5);
                (r.is_some(), s.start(), DVec2::new(mid.x, mid.y), s.end(), r)
            })
            .collect();
        let a = loop_signed_area(&edges).unwrap();
        assert!((a - p.signed_area()).abs() < 1e-6);
        // Reversed traversal flips the sign.
        let rev: Vec<_> = edges.iter().rev().map(|&(c, s, m, e, r)| (c, e, m, s, r)).collect();
        assert!((loop_signed_area(&rev).unwrap() + p.signed_area()).abs() < 1e-6);
    }
}
