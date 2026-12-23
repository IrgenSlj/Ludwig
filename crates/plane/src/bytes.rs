//! The exact bytes that carry a question to the page's analysis module and its answer back (`docs/PLANE.md` 11.4a):
//! every number as its bits, every path as its start and spans.

use crate::curve::{Circle, Refusal, Way};
use crate::graph;
use crate::path::{Path, Span};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

pub(crate) fn num(w: &mut Vec<u8>, x: f64) {
    w.extend_from_slice(&x.to_le_bytes());
}

pub(crate) fn point(w: &mut Vec<u8>, p: Point2) {
    num(w, p.x);
    num(w, p.y);
}

pub(crate) fn count(w: &mut Vec<u8>, n: usize) {
    w.extend_from_slice(&u32::try_from(n).expect("fewer than 2^32 items").to_le_bytes());
}

/// A path as its start and spans.
pub(crate) fn spans(w: &mut Vec<u8>, path: &Path) {
    point(w, path.start());
    count(w, path.curves().len());
    for span in path.spans() {
        match span {
            Span::Line { to } => {
                w.push(0);
                point(w, to);
            }
            Span::Arc { center, to, ccw } => {
                w.push(1);
                point(w, center);
                point(w, to);
                w.push(u8::from(ccw));
            }
            Span::Free { way: along, to } => {
                w.push(2);
                way(w, along);
                point(w, to);
            }
        }
    }
}

/// What a free curve follows.
pub(crate) fn way(w: &mut Vec<u8>, way: Way) {
    match way {
        Way::Ellipse { center, long, ratio, ccw } => {
            w.push(u8::from(ccw));
            point(w, center);
            num(w, long.x);
            num(w, long.y);
            num(w, ratio);
        }
        Way::Cubic { a, b } => {
            w.push(2);
            point(w, a);
            point(w, b);
        }
    }
}

/// A path that may be a circle.
pub(crate) fn path(w: &mut Vec<u8>, path: &Path) {
    w.push(u8::from(path.circle().is_some()));
    match path.circle() {
        Some(circle) => {
            point(w, circle.center());
            num(w, circle.radius());
        }
        None => spans(w, path),
    }
}

pub(crate) fn refusal(w: &mut Vec<u8>, why: Refusal) {
    w.push(match why {
        Refusal::OutOfSpace => 0,
        Refusal::Degenerate => 1,
        Refusal::OffCircle => 2,
    });
}

pub(crate) fn arrangement(w: &mut Vec<u8>, why: graph::Refusal) {
    let (tag, at) = match why {
        graph::Refusal::Crowded { at, .. } => (0, at),
        graph::Refusal::MissedTouch { at } => (1, at),
        graph::Refusal::SameCarrier { at } => (2, at),
        graph::Refusal::Faces { at } => (3, at),
    };
    w.push(tag);
    point(w, at);
    if let graph::Refusal::Crowded { near, .. } = why {
        near.iter().for_each(|&q| point(w, q));
    }
}

/// The unread rest of an answer or a question.
pub(crate) struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// What is not read yet.
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.0
    }

    /// `out`, if every byte is read.
    pub(crate) fn done<T>(&self, out: T) -> Option<T> {
        self.0.is_empty().then_some(out)
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    pub(crate) fn byte(&mut self) -> Option<u8> {
        self.take::<1>().map(|[b]| b)
    }

    pub(crate) fn flag(&mut self) -> Option<bool> {
        match self.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    pub(crate) fn num(&mut self) -> Option<f64> {
        self.take::<8>().map(f64::from_le_bytes)
    }

    pub(crate) fn point(&mut self) -> Option<Point2> {
        Some(Point2::new(self.num()?, self.num()?))
    }

    pub(crate) fn way(&mut self) -> Option<Way> {
        match self.byte()? {
            turn @ 0..=1 => Some(Way::Ellipse {
                center: self.point()?,
                long: Vec2::new(self.num()?, self.num()?),
                ratio: self.num()?,
                ccw: turn == 1,
            }),
            2 => Some(Way::Cubic { a: self.point()?, b: self.point()? }),
            _ => None,
        }
    }

    /// A count, then that many items.
    pub(crate) fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = u32::from_le_bytes(self.take::<4>()?);
        let mut items = Vec::new();
        for _ in 0..n {
            items.push(item(self)?);
        }
        Some(items)
    }

    /// A path from [`spans`], rebuilt and so checked at `tol`.
    pub(crate) fn spans(&mut self, tol: Tol) -> Option<Path> {
        let start = self.point()?;
        let spans = self.list(|r| match r.byte()? {
            0 => Some(Span::Line { to: r.point()? }),
            1 => Some(Span::Arc { center: r.point()?, to: r.point()?, ccw: r.flag()? }),
            2 => Some(Span::Free { way: r.way()?, to: r.point()? }),
            _ => None,
        })?;
        Path::new(start, &spans, tol).ok()
    }

    /// A path from [`path`]: a circle is one again.
    pub(crate) fn path(&mut self, tol: Tol) -> Option<Path> {
        if self.flag()? {
            let circle = Circle::new(self.point()?, self.num()?, tol).ok()?;
            Path::from_circle(circle, tol).ok()
        } else {
            self.spans(tol)
        }
    }

    pub(crate) fn refusal(&mut self) -> Option<Refusal> {
        match self.byte()? {
            0 => Some(Refusal::OutOfSpace),
            1 => Some(Refusal::Degenerate),
            2 => Some(Refusal::OffCircle),
            _ => None,
        }
    }

    pub(crate) fn arrangement(&mut self) -> Option<graph::Refusal> {
        match self.byte()? {
            0 => Some(graph::Refusal::Crowded { at: self.point()?, near: [self.point()?, self.point()?] }),
            1 => Some(graph::Refusal::MissedTouch { at: self.point()? }),
            2 => Some(graph::Refusal::SameCarrier { at: self.point()? }),
            3 => Some(graph::Refusal::Faces { at: self.point()? }),
            _ => None,
        }
    }
}
