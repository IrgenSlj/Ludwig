//! Measure: drag between two points to read the real distance where the sheet is to scale. The line, its end ticks
//! and the reading keep one size on screen at any zoom; the reading stays until the next measure or another tool,
//! and is never stored. The pad refuses the tool on a sheet that is not to scale.

use super::{Cx, Event, Outcome, Status, Tool};
use crate::paint::{Geom, Part, Rgba, SELECT};
use crate::scale;
use crate::{Point2, Vec2};

/// The paper behind the reading, so it reads over any marks.
const HALO: Rgba = Rgba(0xfbfc_fee8);
/// Screen px: half a tick, the line width, the reading's em and its gap from the line.
const TICK: f64 = 6.0;
const LINE: f64 = 1.25;
const EM: f64 = 12.0;
const GAP: f64 = 8.0;
/// An average figure's width in em, to size the paper behind the reading.
const FIGURE: f64 = 0.58;

#[derive(Clone, Debug, Default)]
pub struct Measure {
    from: Option<Point2>,
    reading: Option<String>,
}

impl Measure {
    pub fn new() -> Self {
        Self::default()
    }

    fn show(&mut self, a: Point2, b: Point2, cx: &Cx) -> Outcome {
        let Some(mm) = cx.active().and_then(|s| s.head.anchor.measure(a, b)) else {
            self.reading = None;
            return Outcome::clear();
        };
        let text = scale::length(mm);
        let parts = parts(a, b, &text, cx.units_per_px);
        self.reading = Some(text);
        Outcome::draft(super::Draft { parts, hidden: Vec::new() })
    }
}

/// The line between `a` and `b` with a tick across each end, and the reading on paper beside its middle.
fn parts(a: Point2, b: Point2, text: &str, k: f64) -> Vec<Part> {
    let d = b - a;
    let len = d.length();
    let across = if len > 0.0 { (d * (1.0 / len)).perp() } else { Vec2::new(0.0, 1.0) };
    let tick = across * (TICK * k);
    let segs = vec![[a, b], [a - tick, a + tick], [b - tick, b + tick]];
    // The reading sits on the line's upper side, upright on screen.
    let up = if across.y < 0.0 { across * (-1.0) } else { across };
    let em = EM * k;
    let half = Vec2::new(0.5 * FIGURE * em * text.chars().count() as f64 + 0.4 * em, 0.75 * em);
    let lift = GAP * k + (half.x * up.x).abs() + half.y * up.y;
    let c = a.lerp(b, 0.5) + up * lift;
    let (min, max) = (c - half, c + half);
    let corners = [min, Point2::new(max.x, min.y), max, Point2::new(min.x, max.y)];
    let at = Point2::new(min.x + 0.4 * em, c.y + 0.68 * em);
    let frame = [at, Point2::new(at.x + em, at.y), Point2::new(at.x, at.y - em)];
    vec![
        Part { geom: Geom::Lines { segs, width: LINE * k }, colour: SELECT },
        Part { geom: Geom::Rings(vec![corners.to_vec()]), colour: HALO },
        Part { geom: Geom::Text { frame, corners, text: text.to_owned() }, colour: SELECT },
    ]
}

impl Tool for Measure {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.from = Some(p.at);
                self.show(p.at, p.at, cx)
            }
            Event::Move { p } => match self.from {
                Some(a) => self.show(a, p.at, cx),
                None => Outcome::default(),
            },
            Event::End { p, .. } => match self.from.take() {
                Some(a) => self.show(a, p.at, cx),
                None => Outcome::default(),
            },
            Event::Cancel => self.abort(),
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.from = None;
        self.reading = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.from.is_some() || self.reading.is_some()
    }

    fn latching(&self) -> bool {
        false
    }

    fn status(&self) -> Status {
        Status { reading: self.reading.clone(), ..Status::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reading_sits_clear_of_the_line_on_its_upper_side() {
        let k = 0.5;
        for b in [Point2::new(100.0, 0.0), Point2::new(0.0, 100.0), Point2::new(-80.0, -60.0)] {
            let parts = parts(Point2::default(), b, "100.0 mm", k);
            let Geom::Text { corners, .. } = &parts[2].geom else { panic!("a reading") };
            // No corner of the reading's paper comes nearer the line than the gap.
            let len = b.distance(Point2::ORIGIN);
            let dir = b.to_vec() * (1.0 / len);
            for c in corners {
                let off = c.to_vec().cross(dir).abs();
                let along = c.to_vec().dot(dir);
                assert!(off >= GAP * k - 1e-9 || along < 0.0 || along > len, "{c:?} on the line to {b:?}");
            }
            assert!(corners.iter().all(|c| c.y >= -1e-9 || b.y < 0.0), "above a level or rising line");
        }
    }
}
