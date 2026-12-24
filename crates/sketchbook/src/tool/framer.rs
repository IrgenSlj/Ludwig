//! Edit paper: the active sheet's paper by hand. A press on a corner drags the corner, on an edge that edge, inside
//! the paper the whole sheet. On a page the drawing moves with its paper; over the model the paper moves and the
//! drawing stays where it is in the model. Each drag is one edit; while it lasts the paper is shown where it goes
//! ([`Framing`]) and nothing is committed. An endless sheet has no edges to take. A page of a set always starts at
//! 0, 0: moved, it stays, and cut anew at its lower or left edge, its drawing and the view move instead.

use super::talk::{Talk, Where};
use super::{Cx, Draft, Event, Outcome, Tool};
use crate::gesture::Point;
use crate::scene::Framing;
use crate::taps::Pointer;
use crate::{Point2, Vec2};
use ludwig_book::edit::Edit;
use ludwig_book::model::{Anchor, ItemId, Place, Rect, SheetId};
use ludwig_book::paint::{Geom, Part, Rgba, SELECT};

/// How far from a corner or an edge a press takes it, screen px: by mouse or pen, by touch.
const REACH_PX: [f64; 2] = [9.0, 20.0];
/// A handle's radius, screen px.
const HANDLE_PX: f64 = 4.5;
/// The smallest the paper is dragged to, screen px a side.
const MIN_PX: f64 = 24.0;
const WHITE: Rgba = Rgba(0xffff_ffff);

/// What a press took: a corner (bottom left, bottom right, top right, top left), an edge (bottom, right, top,
/// left), or the whole sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    Corner(usize),
    Edge(usize),
    Sheet,
}

impl Grip {
    /// The edges it moves.
    fn edges(self) -> &'static [usize] {
        match self {
            Grip::Corner(0) => &[3, 0],
            Grip::Corner(1) => &[1, 0],
            Grip::Corner(2) => &[1, 2],
            Grip::Corner(_) => &[3, 2],
            Grip::Edge(0) => &[0],
            Grip::Edge(1) => &[1],
            Grip::Edge(2) => &[2],
            Grip::Edge(_) => &[3],
            Grip::Sheet => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Drag {
    sheet: SheetId,
    grip: Grip,
    /// The paper as the press found it.
    rect: Rect,
    from: Point2,
    to: Point2,
    /// The drawing moves with the paper (a page).
    carries: bool,
    /// The smallest side, sheet units.
    min: f64,
}

impl Drag {
    /// Where the paper lies now, and how far the drawing moves with it.
    fn result(&self) -> (Rect, Vec2) {
        let d = self.to - self.from;
        let Rect { mut min, mut max } = self.rect;
        if self.grip == Grip::Sheet {
            let moved = Rect { min: min + d, max: max + d };
            return if self.carries { (self.rect, d) } else { (moved, Vec2::ZERO) };
        }
        for &e in self.grip.edges() {
            match e {
                0 => min.y = (min.y + d.y).min(max.y - self.min),
                1 => max.x = (max.x + d.x).max(min.x + self.min),
                2 => max.y = (max.y + d.y).max(min.y + self.min),
                _ => min.x = (min.x + d.x).min(max.x - self.min),
            }
        }
        (Rect { min, max }, Vec2::ZERO)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Framer {
    drag: Option<Drag>,
    /// The sheet, paper and scale the resting handles were last drawn for.
    shown: Option<(SheetId, Option<Rect>, f64)>,
}

impl Framer {
    pub fn new() -> Self {
        Self::default()
    }

    /// The paper's outline and its handles at `rect`, a handle a few screen px across.
    fn handles(rect: Rect, units_per_px: f64) -> Draft {
        let (lo, hi) = (rect.min, rect.max);
        let corners = [lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)];
        let mut at = corners.to_vec();
        at.extend((0..4).map(|i| corners[i].lerp(corners[(i + 1) % 4], 0.5)));
        let segs = (0..4).map(|i| [corners[i], corners[(i + 1) % 4]]).collect();
        let r = HANDLE_PX * units_per_px;
        let parts = vec![
            Part { geom: Geom::Lines { segs, width: units_per_px }, colour: SELECT },
            Part { geom: Geom::Dots { at: at.clone(), r }, colour: SELECT },
            Part { geom: Geom::Dots { at, r: r * 0.55 }, colour: WHITE },
        ];
        Draft { parts, hidden: Vec::new() }
    }

    /// The paper of the active sheet, if it has edges.
    fn paper(cx: &Cx) -> Option<Rect> {
        cx.active()?.head.rect
    }

    /// The handles where the drag puts the paper; a page moved whole is shown moved by its layer's shift.
    fn show(&self, cx: &Cx) -> Outcome {
        let rect = match &self.drag {
            Some(d) if d.grip == Grip::Sheet && d.carries => d.rect,
            Some(d) => d.result().0,
            None => return Outcome::default(),
        };
        Outcome::draft(Self::handles(rect, cx.units_per_px))
    }

    fn press(&mut self, p: &Point, cx: &Cx) -> Option<Drag> {
        let sheet = cx.active()?;
        let rect = sheet.head.rect?;
        let reach = REACH_PX[usize::from(p.pointer == Pointer::Touch)] * cx.units_per_px;
        let grip = grip_at(rect, p.at, reach)?;
        let carries = matches!(sheet.head.anchor, Anchor::Page { .. });
        Some(Drag { sheet: sheet.id(), grip, rect, from: p.at, to: p.at, carries, min: MIN_PX * cx.units_per_px })
    }

    /// The drag as one edit: the paper where it lies now and, on a page moved, its drawing moved with it. And how far the
    /// view goes with the drawing, so that nothing moves on the screen.
    fn keep(drag: &Drag, cx: &Cx) -> (Vec<Edit>, Option<Vec2>) {
        let Some(sheet) = cx.book.sheet(&drag.sheet) else { return Default::default() };
        let (rect, moved) = drag.result();
        let own = sheet.head.in_set();
        let d = if own { Point2::ORIGIN - rect.min } else { moved };
        let rect = if d == Vec2::ZERO { rect } else { Rect { min: rect.min + d, max: rect.max + d } };
        if rect == drag.rect {
            return Default::default();
        }
        let h = &sheet.head;
        let mut edits = vec![Edit::StyleSheet {
            sheet: drag.sheet.clone(),
            paper: h.paper,
            veil: h.veil,
            edge: h.edge,
            rect: Some(rect),
        }];
        if d != Vec2::ZERO {
            edits.extend(sheet.live().map(|item| Edit::Place {
                sheet: drag.sheet.clone(),
                id: ItemId(item.meta.id.clone()),
                place: Place::translate(d).after(&item.place),
            }));
        }
        (edits, own.then_some(d))
    }
}

/// What a press at `p` takes of the paper `rect`: a corner, then an edge, within `reach`; else the sheet when the
/// press is on the paper.
fn grip_at(rect: Rect, p: Point2, reach: f64) -> Option<Grip> {
    let (lo, hi) = (rect.min, rect.max);
    let corners = [lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)];
    if let Some(i) = (0..4).find(|&i| corners[i].distance(p) <= reach) {
        return Some(Grip::Corner(i));
    }
    let along_x = (lo.x - reach..=hi.x + reach).contains(&p.x);
    let along_y = (lo.y - reach..=hi.y + reach).contains(&p.y);
    let edges = [
        along_x && (p.y - lo.y).abs() <= reach,
        along_y && (p.x - hi.x).abs() <= reach,
        along_x && (p.y - hi.y).abs() <= reach,
        along_y && (p.x - lo.x).abs() <= reach,
    ];
    if let Some(i) = (0..4).find(|&i| edges[i]) {
        return Some(Grip::Edge(i));
    }
    ((lo.x..=hi.x).contains(&p.x) && (lo.y..=hi.y).contains(&p.y)).then_some(Grip::Sheet)
}

impl Tool for Framer {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match ev {
            Event::Begin { p, .. } => {
                self.drag = self.press(p, cx);
                self.shown = None;
            }
            Event::Move { p } => match &mut self.drag {
                Some(d) => d.to = p.at,
                None => return Outcome::default(),
            },
            Event::End { p, .. } => {
                // The handles at rest are drawn again from the book, once the edit is in it.
                let Some(mut d) = self.drag.take() else { return Outcome::default() };
                d.to = p.at;
                let (edits, shift) = Self::keep(&d, cx);
                return Outcome { shift, ..Outcome::commit(edits) };
            }
            Event::Cancel => self.drag = None,
            Event::Hover { .. } | Event::Settled { .. } => return Outcome::default(),
        }
        self.show(cx)
    }

    fn refresh(&mut self, cx: &mut Cx) -> Option<Draft> {
        let now = (cx.sheet.clone(), Self::paper(cx), cx.units_per_px);
        if self.shown.as_ref() == Some(&now) {
            return None;
        }
        let draft = now.1.map_or_else(Draft::default, |r| Self::handles(r, cx.units_per_px));
        self.shown = Some(now);
        Some(draft)
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.drag = None;
        self.shown = None;
        Outcome::clear()
    }

    fn abort(&mut self) -> Outcome {
        self.drag = None;
        self.shown = None;
        Outcome::default()
    }

    fn busy(&self) -> bool {
        self.drag.is_some()
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new("Edit paper · drag a corner, an edge or the sheet · Esc ends")
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }

    fn before_desk(&self) -> bool {
        true
    }

    fn framing(&self) -> Option<Framing> {
        let d = self.drag.as_ref()?;
        let (rect, shift) = d.result();
        Some(Framing { sheet: d.sheet.clone(), rect, shift })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect::from([0.0, 0.0, 100.0, 50.0])
    }

    #[test]
    fn corners_come_before_edges_and_edges_before_the_sheet() {
        assert_eq!(grip_at(rect(), Point2::new(1.0, 1.0), 3.0), Some(Grip::Corner(0)));
        assert_eq!(grip_at(rect(), Point2::new(99.0, 51.0), 3.0), Some(Grip::Corner(2)));
        assert_eq!(grip_at(rect(), Point2::new(50.0, 52.0), 3.0), Some(Grip::Edge(2)));
        assert_eq!(grip_at(rect(), Point2::new(-2.0, 25.0), 3.0), Some(Grip::Edge(3)));
        assert_eq!(grip_at(rect(), Point2::new(50.0, 25.0), 3.0), Some(Grip::Sheet));
        assert_eq!(grip_at(rect(), Point2::new(50.0, 60.0), 3.0), None);
    }

    fn drag(grip: Grip, to: Point2, carries: bool) -> Drag {
        let sheet = SheetId("s".into());
        Drag { sheet, grip, rect: rect(), from: Point2::new(0.0, 0.0), to, carries, min: 10.0 }
    }

    #[test]
    fn an_edge_moves_alone_and_never_past_the_smallest_side() {
        let (r, d) = drag(Grip::Edge(1), Point2::new(20.0, 7.0), true).result();
        assert_eq!((r, d), (Rect::from([0.0, 0.0, 120.0, 50.0]), Vec2::ZERO));
        let (r, _) = drag(Grip::Corner(0), Point2::new(200.0, 200.0), true).result();
        assert_eq!(r, Rect::from([90.0, 40.0, 100.0, 50.0]));
    }

    #[test]
    fn a_page_moves_with_its_drawing_and_paper_over_the_model_moves_alone() {
        let to = Point2::new(5.0, -5.0);
        assert_eq!(drag(Grip::Sheet, to, true).result(), (rect(), Vec2::new(5.0, -5.0)));
        assert_eq!(drag(Grip::Sheet, to, false).result(), (Rect::from([5.0, -5.0, 105.0, 45.0]), Vec2::ZERO));
    }
}
