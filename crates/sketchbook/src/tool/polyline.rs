//! Polyline: straight segments through tapped points.
//!
//! Each tap places a vertex; a drag places one where it ends. Between taps a rubber band follows the pen. A double
//! tap ends the line, a triple tap ends and closes it (decided when the series settles, so the third tap can still
//! arrive). Enter ends it, Escape drops it. The aids measure from the last vertex, so the next segment snaps to it.

use super::{Cx, Draft, Event, Outcome, Tool};
use crate::Point2;
use crate::edit::Edit;
use crate::model::{Body, Line};
use crate::outline::line_nodes;
use crate::paint;
use crate::pen::Pen;

/// A line in progress.
#[derive(Clone, Debug)]
struct Live {
    pen: Pen,
    scale: f64,
    vertices: Vec<Point2>,
}

impl Live {
    fn add(&mut self, p: Point2) {
        if self.vertices.last() != Some(&p) {
            self.vertices.push(p);
        }
    }

    fn draft(&self, rubber: Option<Point2>) -> Draft {
        let vertices = self.vertices.iter().copied().chain(rubber).collect();
        let nodes = line_nodes(self.pen.medium, self.pen.size, &Line { vertices, closed: false, scale: self.scale });
        Draft { parts: paint::line(&nodes, self.pen), hidden: Vec::new() }
    }

    /// The edit that keeps the line, if it has enough vertices.
    fn into_edit(mut self, closed: bool, cx: &mut Cx) -> Option<Edit> {
        if closed && self.vertices.len() > 2 && self.vertices.first() == self.vertices.last() {
            self.vertices.pop();
        }
        let closed = closed && self.vertices.len() >= 3;
        if self.vertices.len() < 2 {
            return None;
        }
        let id = cx.ids.item(cx.book.sheet(cx.sheet));
        let body = Body::Line(Line { vertices: self.vertices, closed, scale: self.scale });
        Some(Edit::Add { sheet: cx.sheet.clone(), id, pen: self.pen, body })
    }
}

/// The polyline tool.
#[derive(Clone, Debug, Default)]
pub struct Polyline {
    live: Option<Live>,
}

impl Polyline {
    pub fn new() -> Self {
        Self::default()
    }

    fn place(&mut self, at: Point2, cx: &Cx) -> Outcome {
        let live =
            self.live.get_or_insert_with(|| Live { pen: cx.style.pen, scale: cx.units_per_px, vertices: vec![] });
        live.add(at);
        Outcome::draft(live.draft(None))
    }

    fn end(&mut self, closed: bool, cx: &mut Cx) -> Outcome {
        match self.live.take().and_then(|l| l.into_edit(closed, cx)) {
            Some(edit) => Outcome::commit(vec![edit]),
            None => Outcome::clear(),
        }
    }
}

impl Tool for Polyline {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, count, .. } => {
                // The second and third taps of a series end the line; they place nothing.
                if count == 1 {
                    return self.place(p.at, cx);
                }
                Outcome::default()
            }
            Event::Move { p } | Event::Hover { p } => match &self.live {
                Some(live) => Outcome::draft(live.draft(Some(p.at))),
                None => Outcome::default(),
            },
            Event::End { p, tap } => match tap {
                None => self.place(p.at, cx),
                Some(_) => Outcome::default(),
            },
            Event::Cancel => Outcome::default(),
            Event::Settled { count, .. } => match count {
                1 => Outcome::default(),
                2 => self.end(false, cx),
                _ => self.end(true, cx),
            },
        }
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.end(false, cx)
    }

    fn abort(&mut self) -> Outcome {
        self.live = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.live.is_some()
    }

    fn latching(&self) -> bool {
        false
    }

    fn anchor(&self) -> Option<Point2> {
        self.live.as_ref().and_then(|l| l.vertices.last().copied())
    }
}
