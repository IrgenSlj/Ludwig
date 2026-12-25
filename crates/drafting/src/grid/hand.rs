//! The building's grids by hand (A3, V228): a pick sets its corner, then each number typed is one more line so far on from the last,
//! to the right or up as the pointer is, and each pick is a line where it falls. A pick on a line takes that one, and the next says
//! where it goes, with what stands on it.

use super::leads::{moved, seen};
use super::{drawn, first, next};
use crate::refs::TOL;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::grid::look::{self, HEIGHT};
use ludwig_book::grid::{self, Grid, GridDef, GridId, GridLine, Row};
use ludwig_book::json;
use ludwig_book::layer::LayerDef;
use ludwig_book::model::{Anchor, Book};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::{Point2, Point3};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, Outcome, Tool};

struct Layer {
    /// The grid it goes on with; else the last one laid.
    on: Option<GridId>,
    /// It lays one more.
    another: bool,
    /// The first pick, while there is no grid.
    corner: Option<Point2>,
    /// Where the pointer was last.
    over: Point2,
    /// How many lines a step makes.
    times: Option<f64>,
    /// How far a new grid is turned, in degrees.
    turned: f64,
    /// How high its names are, in mm on paper.
    names: f64,
    /// The line taken, by its key.
    line: Option<u32>,
    /// What stands on a line stays.
    alone: bool,
    /// The row that the last step went along, by its place in [`ROWS`], and where the pointer was: it goes on so while that rests.
    way: Option<(usize, Point2)>,
}

pub(super) fn tool() -> Box<dyn Tool> {
    let (corner, over, line) = (None, Point2::default(), None);
    let (on, another, alone, way) = (None, false, false, None);
    hand(Layer { on, another, corner, over, times: Some(1.0), turned: 0.0, names: HEIGHT, line, alone, way })
}

/// A place that is typed, from the last line on or from where the line was, or picked, from the corner.
enum To {
    On(f64),
    /// Several from the last line on, each from that one, and their sum last.
    Each(Vec<f64>),
    At(Point2),
}

fn frame(cx: &Cx) -> Result<Frame, &'static str> {
    if !cx.layered {
        return Err("a sketch has no grid");
    }
    match cx.active().map(|s| &s.head.anchor) {
        Some(Anchor::View { frame, .. }) if frame.is_plan() => Ok(*frame),
        _ => Err(NO_PLAN),
    }
}

impl Layer {
    /// The grid it goes on with.
    fn grid<'a>(&self, book: &'a Book) -> Option<&'a Grid> {
        if self.another {
            return None;
        }
        let on = self.on.as_ref().and_then(|on| book.live_grids().find(|g| g.meta.id == on.0));
        on.or_else(|| book.live_grids().next_back())
    }

    /// That grid, or the one that begins at the corner.
    fn def(&self, cx: &Cx) -> Option<GridDef> {
        self.grid(cx.book).map(|g| g.def.clone()).or_else(|| {
            let mut def = next(cx.book, self.corner?, self.turned);
            def.look = drawn(def.look, cx.style.pen, cx);
            def.look.names = (self.names != HEIGHT).then_some(self.names);
            def.lay(Row::Across, &[0.0]);
            def.lay(Row::Up, &[0.0]);
            Some(def)
        })
    }

    /// The row that a step goes along: the way the pointer lies from the last crossing, until it moves on from where it was then.
    fn along(&self, at: [f64; 2], last: [f64; 2], cx: &Cx) -> usize {
        let rests = |p: Point2| self.over.distance(p) <= RESTS * cx.units_per_px;
        let on = self.way.filter(|(_, p)| rests(*p)).map(|(i, _)| i);
        on.unwrap_or(usize::from((at[1] - last[1]).abs() > (at[0] - last[0]).abs()))
    }

    /// The grid with the lines of this step, or with the line taken where it goes.
    fn with(&self, mut def: GridDef, to: &To, cx: &Cx) -> Result<GridDef, &'static str> {
        let at = def.places(self.under(if let To::At(p) = to { *p } else { self.over }, cx)?);
        if let Some((i, line)) = self.taken(&def) {
            let place = match to {
                To::At(_) => at[i],
                To::On(far) => line.place + far * (at[i] - line.place).signum(),
                To::Each(_) => return Err("type how far that line goes, one number"),
            };
            let key = line.key;
            free(&def, ROWS[i], place)?;
            def.change(key, |l| l.place = place);
            return Ok(def);
        }
        let last = crossing(&def);
        let i = self.along(at, last, cx);
        let one = match to {
            To::On(step) => vec![*step],
            To::At(_) => vec![at[i] - last[i]],
            To::Each(all) => all.clone(),
        };
        let run = one.last().copied().unwrap_or(0.0);
        for n in 1..=self.times.map_or(1, |n| n as usize) {
            for step in &one {
                let place = last[i] + (run * n as f64 - (run - step));
                free(&def, ROWS[i], place)?;
                def.add_next(ROWS[i], place);
            }
        }
        Ok(def)
    }

    /// The place in the model under a point of the plan.
    fn under(&self, p: Point2, cx: &Cx) -> Result<Point3, &'static str> {
        frame(cx)?.to_world(p).ok_or(NO_PLAN)
    }

    /// The line taken, and which row it is of.
    fn taken<'a>(&self, def: &'a GridDef) -> Option<(usize, &'a GridLine)> {
        let of = |i: usize| def.row(ROWS[i]).iter().find(|l| Some(l.key) == self.line).map(|l| (i, l));
        of(0).or_else(|| of(1))
    }

    /// The one line that goes through a point; none where two cross.
    fn through(&self, def: &GridDef, p: Point2, cx: &Cx) -> Option<u32> {
        let at = def.places(self.under(p, cx).ok()?);
        let on = |i: usize| def.row(ROWS[i]).iter().find(|l| (l.place - at[i]).abs() <= TOL.mm());
        match (on(0), on(1)) {
            (Some(line), None) | (None, Some(line)) => Some(line.key),
            _ => None,
        }
    }

    fn make(&mut self, to: &To, cx: &mut Cx) -> Outcome {
        let Some(def) = self.def(cx) else { return Outcome::refusal("pick the corner of the grid first") };
        let across = def.across.len();
        let def = match self.with(def, to, cx) {
            Ok(def) => def,
            Err(why) => return Outcome::refusal(why),
        };
        if self.line.is_none() {
            self.way = Some((usize::from(def.across.len() == across), self.over));
        }
        self.forget();
        let edits = match self.grid(cx.book) {
            Some(grid) => moved(cx, grid, def, self.alone),
            None => {
                (self.on, self.another) = (None, false);
                Ok(first(cx, def))
            }
        };
        edits.map_or_else(|why| Outcome::refusal(why.short()), Outcome::commit)
    }
}

impl Steps for Layer {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        self.over = at;
        let frame = match frame(cx) {
            Ok(frame) => frame,
            Err(why) if take => return Outcome::refusal(why),
            Err(_) => return Outcome::clear(),
        };
        let Some(def) = self.def(cx) else {
            if take {
                self.corner = frame.to_world(at).map(|p| Point2::new(p.x, p.y));
            }
            return shown(mark, None);
        };
        let through = if self.line.is_none() { self.through(&def, at, cx) } else { None };
        if take {
            if let (Some(grid), None) = (self.grid(cx.book), self.line) {
                // A line of another grid, where it is drawn, takes that one in hand.
                let other = || {
                    let id = grid::shown::lines_at(cx.book, cx.active()?, at, TOL.mm()).into_iter().next()?.grid;
                    let grid = cx.book.live_grids().find(|g| g.id() == id)?;
                    Some((id, self.through(&grid.def, at, cx)?))
                };
                if let Some((on, line)) = through.map(|line| (grid.id(), line)).or_else(other) {
                    (self.on, self.line) = (Some(on), Some(line));
                    return shown(mark, None);
                }
            }
            return self.make(&To::At(at), cx);
        }
        if through.is_some() {
            return shown(mark, None);
        }
        let Ok(now) = self.with(def.clone(), &To::At(at), cx) else { return shown(mark, None) };
        let mut lines = now.on(&frame);
        if self.line.is_some() && !self.alone {
            lines.extend(seen(cx, &def, &now, &frame));
        }
        shown(mark, [Part { geom: Geom::Lines { segs: lines, width: cx.units_per_px }, colour: GUIDE }])
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let numbers =
                    json::from_str::<Vec<Option<f64>>>(text).unwrap_or_else(|_| vec![json::from_str(text).ok()]);
                self.times = numbers[0].filter(|n| (1.0..=MOST).contains(n));
                let more = |n: usize, was: f64| numbers.get(n).copied().flatten().unwrap_or(was);
                (self.turned, self.names) = (more(1, self.turned), more(2, self.names));
                Heard::Again
            }
            Act::Cycle => {
                self.alone = !self.alone;
                Heard::Again
            }
            Act::Close if self.grid(cx.book).is_some() => {
                (self.another, self.line, self.corner) = (true, None, None);
                Heard::Again
            }
            Act::Delete if let (Some(key), Some(grid)) = (self.line, self.grid(cx.book)) => {
                let mut def = grid.def.clone();
                def.remove(key);
                self.forget();
                let edits = moved(cx, grid, def, true);
                Heard::Done(edits.map_or_else(|why| Outcome::refusal(why.short()), Outcome::commit))
            }
            Act::Dress(pen) if let Some(grid) = self.grid(cx.book) => {
                let look = drawn(grid.def.look, *pen, cx);
                if look == grid.def.look {
                    return Heard::Again;
                }
                let def = GridDef { look, ..grid.def.clone() };
                Heard::Done(Outcome::commit(vec![Edit::SetGrid { id: grid.id(), def }]))
            }
            Act::Measure(step) => Heard::Done(self.make(&To::On(*step), cx)),
            Act::Steps(text) => Heard::Done(match grid::steps(&text.replace(',', " ")) {
                Some(places) => self.make(&To::Each(places[1..].to_vec()), cx),
                None => Outcome::refusal("write steps in mm, such as 6000,6000,4500 or 3x6000"),
            }),
            _ => Heard::Not,
        }
    }

    fn forget(&mut self) {
        self.corner = None;
        self.line = None;
    }

    fn begun(&self) -> bool {
        self.corner.is_some() || self.line.is_some()
    }

    fn aims(&self) -> bool {
        true
    }

    fn closes(&self) -> bool {
        !self.another && self.line.is_none()
    }

    fn look(&self, book: &Book) -> Option<(LayerDef, Option<GridId>)> {
        let (layer, grid) = (look::layer(book), self.grid(book));
        Some((grid.map_or(layer.clone(), |g| g.def.look.onto(layer)), grid.map(Grid::id)))
    }

    fn talk(&self, at: &Where) -> Talk {
        let there = self.grid(at.book).is_some();
        let talk = Talk::new(if self.line.is_some() {
            "Point where the line goes and type how far, or pick its place · Delete takes it away"
        } else if there {
            "Point right or up and type the step to the next line, or pick its place · a pick on a line moves that one · C lays one more grid"
        } else if self.begun() {
            "Point right or up and type the step to the next line, or pick its place"
        } else {
            "Pick the corner of the grid"
        });
        let several = self.line.is_none() && (there || self.begun());
        let talk = talk.step(if several { Step::Each("Step") } else { Step::Own("Step") });
        let talk = talk.number(&["steps_across", "steps_up"], "Times", Number::count(self.times, 1));
        let talk = if there {
            talk
        } else {
            talk.number(&["turned"], "Turned", Number::angle(Some(self.turned))).number(
                &["name_height"],
                "Names",
                Number::length(Some(self.names)),
            )
        };
        let talk = talk.is(&["alone"], "Alone", self.alone);
        if there && self.line.is_none() { talk.does(&["grid"], "New grid") } else { talk }
    }
}

/// Where the last line of each row is.
fn crossing(def: &GridDef) -> [f64; 2] {
    ROWS.map(|row| def.row(row).last().map_or(0.0, |l| l.place))
}

/// Whether a line of the row can stand there.
fn free(def: &GridDef, row: Row, place: f64) -> Result<(), &'static str> {
    let there = def.row(row).iter().any(|l| (l.place - place).abs() <= TOL.mm());
    if there { Err("a line of the grid is there") } else { Ok(()) }
}

const ROWS: [Row; 2] = [Row::Across, Row::Up];
const NO_PLAN: &str = "the grid is laid on a floor plan";
/// How far the pointer may stray and still rest, in px: what is laid may draw it to itself.
const RESTS: f64 = 20.0;
/// The most lines of one step.
const MOST: f64 = 100.0;
