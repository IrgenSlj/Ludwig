//! Polyline: straight segments through tapped points.
//!
//! Each tap places a vertex; a drag places one where it ends. Between taps a rubber band follows the pen. A double
//! tap ends the line, a triple tap ends and closes it (decided when the series settles, so the third tap can still
//! arrive). Enter ends it, Escape drops it. The aids measure from the last vertex, so the next segment snaps to it.
//! A line over several papers is kept as one piece a paper, all in one undo step ([`crate::route`]).

use super::{Cx, Draft, Event, Outcome, Tool};
use crate::Point2;
use crate::edit::Edit;
use crate::model::{Body, Line, SheetId};
use crate::outline::line_nodes;
use crate::paint;
use crate::pen::Pen;
use crate::route::Papers;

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

    /// The line through `vertices` as one line a sheet it falls on, in drawing order.
    fn pieces(&self, vertices: Vec<Point2>, closed: bool, cx: &Cx) -> Vec<(SheetId, Line)> {
        let line = |vertices, closed| Line { vertices, closed, scale: self.scale };
        match Papers::of(cx.book, cx.sheet) {
            Some((papers, ids)) if vertices.len() > 1 => papers
                .split(&vertices, closed)
                .into_iter()
                .map(|p| (ids[p.on].clone(), line(p.vertices, p.closed)))
                .collect(),
            _ => vec![(cx.sheet.clone(), line(vertices, closed))],
        }
    }

    fn draft(&self, rubber: Option<Point2>, cx: &Cx) -> Outcome {
        let vertices = self.vertices.iter().copied().chain(rubber).collect();
        let (mut here, mut aside) = (Vec::new(), Vec::new());
        for (sheet, line) in self.pieces(vertices, false, cx) {
            let parts = paint::line(&line_nodes(self.pen.medium, self.pen.size, &line), self.pen);
            if sheet == *cx.sheet {
                here.extend(parts);
            } else {
                aside.push((sheet, parts));
            }
        }
        Outcome { aside, ..Outcome::draft(Draft { parts: here, hidden: Vec::new() }) }
    }

    /// The edits that keep the line, none if it has too few vertices.
    fn into_edits(mut self, closed: bool, cx: &mut Cx) -> Vec<Edit> {
        if closed && self.vertices.len() > 2 && self.vertices.first() == self.vertices.last() {
            self.vertices.pop();
        }
        let closed = closed && self.vertices.len() >= 3;
        if self.vertices.len() < 2 {
            return Vec::new();
        }
        let vertices = std::mem::take(&mut self.vertices);
        let pieces = self.pieces(vertices, closed, cx);
        let add = |(sheet, line): (SheetId, Line)| {
            let id = cx.ids.item(cx.book.sheet(&sheet));
            Edit::Add { sheet, id, pen: self.pen, body: Body::Line(line) }
        };
        pieces.into_iter().map(add).collect()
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
        live.draft(None, cx)
    }

    fn end(&mut self, closed: bool, cx: &mut Cx) -> Outcome {
        match self.live.take().map(|l| l.into_edits(closed, cx)) {
            Some(edits) if !edits.is_empty() => Outcome::commit(edits),
            _ => Outcome::clear(),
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
                Some(live) => live.draft(Some(p.at), cx),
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

    fn crosses_papers(&self) -> bool {
        true
    }

    fn anchor(&self) -> Option<Point2> {
        self.live.as_ref().and_then(|l| l.vertices.last().copied())
    }
}
