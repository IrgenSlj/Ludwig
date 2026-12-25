//! Lines of the grid on their way to another place (DS6): the command Move, where lines are what is chosen. They follow the pointer
//! square to themselves, or go as far as is typed, and what stands on them goes along.

use super::leads::{self, Went, moved};
use crate::refs::TOL;
use crate::steps::{Found, Heard, Steps, Takes};
use ludwig_book::about::Role;
use ludwig_book::frame::Frame;
use ludwig_book::grid::{Grid, GridDef, GridId, GridLine, Row};
use ludwig_book::model::Anchor;
use ludwig_book::paint::{Geom, PICKED_LINE, PICKED_LIT, Part};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Outcome, Shift, Status};

const THERE: &str = "a line of the grid is there";

struct Slide {
    grid: GridId,
    row: Row,
    keys: Vec<u32>,
    /// The first of them, which is where the pointer is, and what it is called.
    lead: GridLine,
    /// What stands on them stays.
    alone: bool,
    /// The grid as it would be, once they have moved.
    now: Option<Grid>,
    shift: Shift,
    /// A drag moves them, or an arrow key, and ends the command.
    dragged: bool,
}

/// These lines in hand, or why they stay.
pub(crate) fn lines(grid: &GridId, keys: &[u32], cx: &Cx) -> Heard {
    let Some(of) = cx.book.grid(grid) else { return Heard::Not };
    let rows = [Row::Across, Row::Up].map(|row| (row, of.def.row(row)));
    let first = rows.iter().find_map(|(row, all)| Some((*row, all.iter().find(|l| keys.contains(&l.key))?)));
    let Some((row, lead)) = first else { return Heard::Not };
    let mine = || of.def.row(row).iter().filter(|l| keys.contains(&l.key));
    let locked = mine().find(|l| l.held).map(|l| Outcome::done(vec![]).saying(format!("Line {} is locked", l.name)));
    let slide = Slide {
        grid: grid.clone(),
        row,
        keys: mine().map(|l| l.key).collect(),
        lead: lead.clone(),
        alone: false,
        now: None,
        shift: Shift::default(),
        dragged: false,
    };
    Heard::Instead(Box::new(slide), locked.unwrap_or_else(Outcome::clear))
}

impl Slide {
    /// How far a point of the figure lies along the row, from the corner on.
    fn along(&self, def: &GridDef, p: Point2, cx: &Cx) -> Option<f64> {
        let Anchor::View { frame, .. } = &cx.active()?.head.anchor else { return None };
        Some(def.places(frame.to_world(p)?)[usize::from(self.row == Row::Up)])
    }

    /// How far they go for the pointer at `at`: to the place it caught, else in round steps from where the lead was, or in a drag
    /// from where that began.
    fn far(&self, def: &GridDef, from: Option<Point2>, at: Point2, cx: &Cx) -> Option<(f64, Option<Part>)> {
        let found = Found::by(at, &Takes::Place(None), cx);
        let [free, caught] = [at, found.at].map(|p| self.along(def, p, cx));
        let (free, caught) = (free?, caught?);
        // What lies square to them catches the pointer along them, which says nothing of where they go.
        if cx.aim.exact || (caught - free).abs() > TOL.mm() {
            return Some((caught - self.lead.place, found.mark));
        }
        let was = from.map_or(Some(self.lead.place), |from| self.along(def, from, cx))?;
        let step = round(cx.units_per_px);
        Some((((free - was) / step).round() * step, None))
    }

    fn with(&self, def: &GridDef, by: f64) -> GridDef {
        let mut now = def.clone();
        for key in &self.keys {
            now.change(*key, |l| l.place += by);
        }
        now
    }

    /// Whether they land clear of the lines that stay.
    fn clear(&self, now: &GridDef) -> bool {
        now.row(self.row).windows(2).all(|two| (two[1].place - two[0].place).abs() > TOL.mm())
    }

    /// Shows them so far on, with what goes along.
    fn show(&mut self, by: f64, mark: Option<Part>, cx: &Cx) -> Outcome {
        let Some(grid) = cx.book.grid(&self.grid) else { return Outcome::done(vec![]) };
        let now = self.with(&grid.def, by);
        let went = if self.alone || by == 0.0 { Vec::new() } else { leads::went(cx, &grid.def, &now) };
        let line = |way: i32| {
            let all = now.row(self.row);
            let ends = || all.iter().enumerate().filter(|(_, l)| self.keys.contains(&l.key)).map(|(i, _)| i);
            let i = if way < 0 { ends().next()?.checked_sub(1)? } else { ends().next_back()? + 1 };
            let (there, mine) = (all.get(i)?, all.get(i.checked_add_signed(if way < 0 { 1 } else { -1 })?)?);
            Some((there.key, (there.place - mine.place).abs()))
        };
        let far = |w: &Went| match (&w.place.frame, &w.to) {
            (Frame::Plane { origin: from, .. }, Frame::Plane { origin: to, .. }) => {
                let by = *to - *from;
                [by.x, by.y, by.z]
            }
            _ => [0.0; 3],
        };
        self.shift = Shift {
            by,
            beside: [line(-1), line(1)],
            along: counted(&went),
            went: went.iter().map(|w| (w.part.id(), w.place.id, far(w))).collect(),
        };
        self.now = Some(Grid { meta: grid.meta.clone(), def: now });
        let mut parts = Vec::new();
        if let Some(Anchor::View { frame, .. }) = cx.active().map(|s| &s.head.anchor).filter(|_| !went.is_empty()) {
            parts = self.lit(&went, frame, cx);
        }
        parts.extend(mark);
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }

    /// What goes along where it would stand, on a plan.
    fn lit(&self, went: &[Went], frame: &Frame, cx: &Cx) -> Vec<Part> {
        if !frame.is_plan() {
            return Vec::new();
        }
        let rings: Vec<_> = went.iter().flat_map(|w| leads::rings(cx, w.part, w.place, &w.to, frame)).collect();
        let segs = rings.iter().flat_map(|ring| ring.windows(2).map(|side| [side[0], side[1]])).collect();
        let edge = Geom::Lines { segs, width: 1.6 * cx.units_per_px };
        vec![Part { geom: Geom::Rings(rings), colour: PICKED_LIT }, Part { geom: edge, colour: PICKED_LINE }]
    }

    fn keep(&mut self, by: f64, cx: &mut Cx) -> Outcome {
        let Some(grid) = cx.book.grid(&self.grid) else { return Outcome::done(vec![]) };
        let now = self.with(&grid.def, by);
        let made =
            if self.clear(&now) { moved(cx, grid, now, self.alone).map_err(|why| why.short()) } else { Err(THERE) };
        let ends = self.dragged;
        self.forget();
        match made {
            Ok(edits) => Outcome::done(edits),
            Err(why) => Outcome { done: ends, ..Outcome::refusal(why) },
        }
    }
}

impl Steps for Slide {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    /// On the ground, where a view in 3D shows them.
    fn aims(&self) -> bool {
        true
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.dragged && !take {
            // A second finger, or a palm: the drag was none.
            self.forget();
            return Outcome::done(vec![]);
        }
        let grid = cx.book.grid(&self.grid);
        let Some((by, mark)) = grid.and_then(|g| self.far(&g.def, None, at, cx)) else { return Outcome::clear() };
        if take { self.keep(by, cx) } else { self.show(by, mark, cx) }
    }

    fn drag(&mut self, from: Point2, to: Point2, take: bool, cx: &mut Cx) -> Option<Outcome> {
        self.dragged = true;
        let grid = cx.book.grid(&self.grid)?;
        let (by, mark) = self.far(&grid.def, Some(from), to, cx)?;
        Some(if take { self.keep(by, cx) } else { self.show(by, mark, cx) })
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Measure(far) => {
                // The way the pointer has them go, else to the right or up; a number less than none is the other way.
                let way = if self.shift.by < 0.0 { -1.0 } else { 1.0 };
                Heard::Done(self.keep(far * way, cx))
            }
            // Of the two ways an arrow may point, the lines go one; the other does nothing.
            Act::Arrow([right, up]) => {
                self.dragged = true;
                let way = if self.row == Row::Across { right } else { up };
                Heard::Done(if *way == 0.0 {
                    Outcome::done(vec![])
                } else {
                    self.keep(way * round(cx.units_per_px), cx)
                })
            }
            Act::Cycle => {
                self.alone = !self.alone;
                Heard::Done(self.show(self.shift.by, None, cx))
            }
            _ => Heard::Not,
        }
    }

    /// Enter takes the place they are shown at.
    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        self.now.is_some().then(|| self.keep(self.shift.by, cx))
    }

    fn forget(&mut self) {
        (self.now, self.shift, self.dragged) = (None, Shift::default(), false);
    }

    fn begun(&self) -> bool {
        self.now.is_some()
    }

    fn grid_now(&self) -> Option<(&Grid, &Shift)> {
        self.now.as_ref().map(|now| (now, &self.shift))
    }

    fn status(&self) -> Status {
        Status { grid: Some(self.grid.clone()), grid_lines: self.keys.clone(), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let (s, them) = if self.keys.len() == 1 { ("", "it") } else { ("s", "them") };
        let words = format!(
            "Point where line {} goes and click, or type how far · what stands on {them} goes along",
            self.lead.name
        );
        let words = if s.is_empty() { words } else { words.replacen("line", "lines from", 1) };
        Talk::new(words).step(Step::Own("Distance")).is(&["alone"], "Alone", self.alone)
    }
}

/// The least of 1, 2, 5, 10, 20 … that is no less than a px, in mm: how far a line goes at a time.
fn round(px: f64) -> f64 {
    let ten = 10_f64.powf(px.max(0.1).log10().floor());
    [1.0, 2.0, 5.0].map(|n| n * ten).into_iter().find(|step| *step >= px).unwrap_or(10.0 * ten)
}

/// How many posts, walls and other things go along.
fn counted(went: &[Went]) -> [u32; 3] {
    let mut along = [0; 3];
    for w in went {
        along[match w.part.role(w.place) {
            Some(Role::Column) => 0,
            Some(Role::Wall) => 1,
            _ => 2,
        }] += 1;
    }
    along
}
