//! What a hand drew, turned over: a mirror is no place ([`crate::model::Place`] turns, moves and scales), so the points themselves go
//! to the other side, and a place puts them where the mirror shows them.

use crate::Point2;
use crate::model::{Body, Guide, GuideTurn, Line, Place, Sample, Stroke};

fn over(p: Point2) -> Point2 {
    Point2::new(p.x, -p.y)
}

impl Guide {
    /// Ink lies beside an edge by the way the edge runs, so a mirrored rule runs the other way.
    fn turned_over(self) -> Self {
        match self {
            Guide::Hand => self,
            Guide::Ruler { a, b } => Guide::Ruler { a: over(b), b: over(a) },
            Guide::Compass { centre, radius } => Guide::Compass { centre: over(centre), radius },
            Guide::Template { hole, centre, axis, size } => {
                Guide::Template { hole, centre: over(centre), axis: over(Point2::ORIGIN + axis).to_vec(), size }
            }
        }
    }
}

impl Body {
    /// A stroke or a tapped line mirrored across its sheet's x axis, as it is before it is placed; nothing for what has a reading side
    /// or carries a mirror itself.
    pub fn turned_over(&self) -> Option<Body> {
        Some(match self {
            Body::Stroke(s) => Body::Stroke(Stroke {
                samples: s
                    .samples
                    .iter()
                    .map(|p| Sample { at: over(p.at), toward_deg: 0.0 - p.toward_deg, ..*p })
                    .collect(),
                guide: s.guide.turned_over(),
                turns: s.turns.iter().map(|t| GuideTurn { guide: t.guide.turned_over(), ..*t }).collect(),
                ..s.clone()
            }),
            Body::Line(l) => Body::Line(Line { vertices: l.vertices.iter().copied().map(over).collect(), ..l.clone() }),
            _ => return None,
        })
    }
}

/// Where a body lies that was [turned over](Body::turned_over), for a mirror that takes the points of the body as it was `to` theirs.
pub fn placed_over(to: impl Fn(Point2) -> Point2) -> Place {
    let at = to(Point2::ORIGIN);
    let along = to(Point2::new(1.0, 0.0)) - at;
    Place { a: along.x, b: along.y, t: at.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec2;
    use crate::model::{EdgeAlignment, EdgeInk, Hole, Medium, Pressure, Size};
    use crate::outline::trace;

    fn stroke(guide: Guide, edge_ink: Option<EdgeInk>) -> Stroke {
        let samples = (0..24).map(|i| {
            let t = f64::from(i);
            Sample {
                at: Point2::new(4.0 * t, 9.0 * (t / 4.0).sin()),
                pressure: 0.3 + t / 60.0,
                tilt_deg: 20.0,
                toward_deg: 0.0,
                t_ms: 8.0 * t,
            }
        });
        let samples = samples.collect();
        Stroke {
            pressure: Pressure::Device,
            scale: 1.0,
            samples,
            guide,
            turns: Vec::new(),
            edge_ink,
            stabilization: None,
            began: None,
            kept: Vec::new(),
        }
    }

    #[test]
    fn the_ink_of_a_stroke_turned_over_is_its_mirror_image_along_every_edge() {
        let p = Point2::new;
        let guides = [
            Guide::Hand,
            Guide::Ruler { a: p(0.0, 1.0), b: p(90.0, 5.0) },
            Guide::Compass { centre: p(40.0, -30.0), radius: 35.0 },
            Guide::Template {
                hole: Hole::Ellipse,
                centre: p(45.0, 3.0),
                axis: Vec2::new(0.6, 0.8),
                size: Vec2::new(80.0, 30.0),
            },
        ];
        for guide in guides {
            for alignment in [EdgeAlignment::Outer, EdgeAlignment::Centerline, EdgeAlignment::Inner] {
                for inset in [false, true] {
                    let was = stroke(guide, (!guide.is_hand()).then_some(EdgeInk { alignment, inset }));
                    let Some(Body::Stroke(now)) = Body::Stroke(was.clone()).turned_over() else { panic!("a stroke") };
                    let [a, b] = [&was, &now].map(|s| trace(Medium::default(), Size::default(), s));
                    assert_eq!(a.len(), b.len());
                    for (a, b) in a.iter().zip(&b) {
                        assert!(
                            over(a.at).distance(b.at) < 1e-9 && (a.r - b.r).abs() < 1e-9,
                            "{guide:?} {alignment:?} {inset}"
                        );
                    }
                    assert_eq!(Body::Stroke(now).turned_over(), Some(Body::Stroke(was)), "twice is as before");
                }
            }
        }
    }

    #[test]
    fn a_stroke_round_corners_turned_over_is_its_mirror_image() {
        let p = Point2::new;
        let corners = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 0.0)];
        let along = |i: usize| Guide::Ruler { a: corners[i], b: corners[i + 1] };
        for alignment in [EdgeAlignment::Outer, EdgeAlignment::Inner] {
            let mut was = stroke(along(0), Some(EdgeInk { alignment, inset: false }));
            for (i, s) in was.samples.iter_mut().enumerate() {
                s.at = corners[i / 8].lerp(corners[i / 8 + 1], (i % 8) as f64 / 8.0);
            }
            was.turns = [1, 2].map(|i| GuideTurn { from: 8 * i as u32, guide: along(i) }).to_vec();
            let Some(Body::Stroke(now)) = Body::Stroke(was.clone()).turned_over() else { panic!("a stroke") };
            let [a, b] = [&was, &now].map(|s| trace(Medium::default(), Size::default(), s));
            for (a, b) in a.iter().zip(&b) {
                assert!(over(a.at).distance(b.at) < 1e-9 && (a.r - b.r).abs() < 1e-9, "{alignment:?}");
            }
            assert_eq!(Body::Stroke(now).turned_over(), Some(Body::Stroke(was)), "twice is as before");
        }
    }

    #[test]
    fn a_place_puts_what_was_turned_over_where_the_mirror_shows_it() {
        // Across the line x = 7, then twice as large.
        let mirror = |p: Point2| Point2::new(2.0 * (14.0 - p.x), 2.0 * p.y);
        let place = placed_over(mirror);
        for p in [Point2::new(0.0, 0.0), Point2::new(3.0, 4.0), Point2::new(-8.0, 1.5)] {
            assert!(place.apply(over(p)).distance(mirror(p)) < 1e-12);
        }
    }
}
