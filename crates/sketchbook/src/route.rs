//! Which sheet each stretch of a straight line falls on.
//!
//! A line goes to the sheet that is selected, also under a trace that lets it show. Where an opaque paper hides that
//! sheet, it goes to the paper one sees there; if that paper is locked, the stretch is not drawn. Past the selected
//! sheet's edge it goes to the topmost sheet that lies there, and on the bare desk it stays with the selected one.
//!
//! [`Papers::route`] cuts a line at the outlines the painter shows, torn edges included. A cut is one point shared by
//! both stretches, and the line drawn the other way gives the same points to the bit.

use crate::Point2;
use crate::ground::{self, Ground};
use crate::model::{Book, SheetId};
use ludwig_math::predicates::{Orientation, orient2d, orient2d_det};
use ludwig_math::tol::Tol;

/// One shown sheet of the stack.
#[derive(Clone, Debug)]
pub struct Surface {
    pub ground: Ground,
    /// It hides what lies below its paper.
    pub covers: bool,
    pub locked: bool,
}

/// Where a stretch falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    /// On this sheet, by its place in the stack.
    On(usize),
    /// On a locked paper that hides what lies below: it is not drawn.
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub from: Point2,
    pub to: Point2,
    pub on: Lands,
}

/// A run of a line's vertices that lies on one sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The sheet, by its place in the stack.
    pub on: usize,
    pub vertices: Vec<Point2>,
    pub closed: bool,
}

/// The shown sheets, bottom first, and which of them is selected.
#[derive(Clone, Debug)]
pub struct Papers {
    stack: Vec<Surface>,
    picked: usize,
}

impl Papers {
    /// `None` when `picked` is not in the stack.
    pub fn new(stack: Vec<Surface>, picked: usize) -> Option<Self> {
        (picked < stack.len()).then_some(Self { stack, picked })
    }

    /// The book's shown sheets and their ids, as the painter lays them; `None` when the selected one is not shown.
    pub fn of(book: &Book, selected: &SheetId) -> Option<(Self, Vec<SheetId>)> {
        let shown: Vec<_> = book.sheets.iter().filter(|s| !s.head.meta.deleted && !s.head.hidden).collect();
        let ids: Vec<SheetId> = shown.iter().map(|s| s.id()).collect();
        let surface = |s: &&crate::model::Sheet| Surface {
            ground: ground::of(&s.head),
            covers: s.head.covers(),
            locked: s.head.locked,
        };
        let picked = ids.iter().position(|id| id == selected)?;
        Some((Self::new(shown.iter().map(surface).collect(), picked)?, ids))
    }

    /// The stretches of the line from `a` to `b`. Neighbours differ in where they fall; a cut closer to another, or
    /// to an end, than the kernel's resolution is dropped.
    pub fn route(&self, a: Point2, b: Point2) -> Vec<Stretch> {
        let turned = (b.x, b.y) < (a.x, a.y);
        let (p, q) = if turned { (b, a) } else { (a, b) };
        let mut cuts = Vec::new();
        for s in &self.stack {
            crossings(p, q, &s.ground.shape, &mut cuts);
        }
        let along = |c: &Point2| (*c - p).dot(q - p);
        ludwig_math::sorted::sort_by(&mut cuts, |a, b| along(a).total_cmp(&along(b)));

        let apart = |a: Point2, b: Point2| a.distance(b) > Tol::RESOLUTION.mm();
        let mut out: Vec<Stretch> = Vec::new();
        let mut from = p;
        let inner = cuts.into_iter().filter(|c| apart(*c, q));
        for to in inner.chain([q]) {
            if !apart(from, to) && to != q {
                continue;
            }
            let on = self.lands(from.midpoint(to));
            match out.last_mut() {
                Some(last) if last.on == on => last.to = to,
                _ => out.push(Stretch { from, to, on }),
            }
            from = to;
        }
        if turned {
            out.reverse();
            for s in &mut out {
                std::mem::swap(&mut s.from, &mut s.to);
            }
        }
        out
    }

    /// A line through `vertices` as the pieces that fall on each sheet, in drawing order. A closed line that lies on
    /// one sheet stays closed; split, its first and last piece are joined where they meet on the same sheet.
    pub fn split(&self, vertices: &[Point2], closed: bool) -> Vec<Piece> {
        let mut out: Vec<Piece> = Vec::new();
        let back = vertices.first().filter(|_| closed).copied();
        let ends = vertices.iter().copied().skip(1).chain(back);
        for (a, b) in vertices.iter().copied().zip(ends) {
            for s in self.route(a, b) {
                let Lands::On(on) = s.on else { continue };
                match out.last_mut() {
                    Some(last) if last.on == on && last.vertices.last() == Some(&s.from) => last.vertices.push(s.to),
                    _ => out.push(Piece { on, vertices: vec![s.from, s.to], closed: false }),
                }
            }
        }
        let meets = |a: &Piece, b: &Piece| a.on == b.on && a.vertices.last() == b.vertices.first();
        match &mut out[..] {
            [whole] if closed && meets(whole, whole) => {
                whole.vertices.pop();
                whole.closed = true;
            }
            [first, .., last] if closed && meets(last, first) => {
                last.vertices.extend(first.vertices.drain(1..));
                std::mem::swap(first, last);
                out.pop();
            }
            _ => {}
        }
        out
    }

    /// Where ink at `at` falls.
    fn lands(&self, at: Point2) -> Lands {
        let ink = |i: usize| if self.stack[i].locked { Lands::Blocked } else { Lands::On(i) };
        let here = |i: &usize| self.stack[*i].ground.holds(at);
        let covers = |i: &usize| self.stack[*i].covers;
        if let Some(i) = (self.picked + 1..self.stack.len()).rev().find(|i| covers(i) && here(i)) {
            return ink(i);
        }
        if here(&self.picked) {
            return Lands::On(self.picked);
        }
        // A locked trace lets the ink through to what shows below it.
        let takes = |i: &usize| !self.stack[*i].locked || covers(i);
        (0..self.stack.len()).rev().find(|i| takes(i) && here(i)).map_or(Lands::On(self.picked), ink)
    }
}

/// The points strictly between `p` and `q` where the line meets the sheet's outline: a corner on the line as it is,
/// else the crossing with an edge.
fn crossings(p: Point2, q: Point2, ring: &[Point2], out: &mut Vec<Point2>) {
    let within = |c: Point2| (c - p).dot(q - p) > 0.0 && (q - c).dot(q - p) > 0.0;
    for (i, &e) in ring.iter().enumerate() {
        let f = ring[(i + 1) % ring.len()];
        let (at_e, at_f) = (orient2d(p, q, e), orient2d(p, q, f));
        if at_e == Orientation::Zero {
            out.extend(within(e).then_some(e));
        } else if at_f != Orientation::Zero && at_e != at_f {
            let (dp, dq) = (orient2d_det(e, f, p), orient2d_det(e, f, q));
            if (dp > 0.0) != (dq > 0.0) {
                out.push(p.lerp(q, dp / (dp - dq)));
            }
        }
    }
}
