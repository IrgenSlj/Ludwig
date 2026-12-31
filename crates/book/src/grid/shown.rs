//! The building's grid as it is drawn (V228): on every plan, and on what stands square to a line. It is made from the one
//! record, so it lies in no sheet, no tool picks or erases it, and it is never out of date. Its look is that of its layer.
//!
//! Every page carries this, so it is plain loops.

use super::look::{self, HEIGHT, PAST};
use super::{Grid, GridDef, GridId, GridLine, Row};
use crate::beside::Made;
use crate::frame::{AXIS_TOL, Frame};
use crate::json::{Out, ToJson};
use crate::layer::{Layered, Own};
use crate::model::{Anchor, Body, Book, Item, Meta, Note, Path, Sheet, SheetKind, View};
use crate::nib;
use crate::pen::{Colour, Dash, Medium, Size};
use crate::placed::{self, PAPER};
use crate::{Point2, Point3, Vec2, Vec3};
use ludwig_math::angle;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Dir2;
use ludwig_plane::curve::{Circle, Curve, Seg};
use ludwig_plane::{letter, path};

/// The layer the grid has its look from, and is hidden with.
pub const LAYER: &str = "Grid";

/// The circle round a name of the usual height, in mm on paper.
const RADIUS: f64 = 4.0;
/// How long the lines are when there is no row across them, in mm in the model.
const ALONE: f64 = 10_000.0;

/// What the figure draws of the grid, its circles sized for 1:`n`, or for the scale the figure is drawn for. A line across has
/// its name over it, one up to its left.
pub(crate) fn items(book: &Book, figure: &Sheet, n: Option<f64>) -> Vec<Item> {
    sized(book, figure, runs(book, figure, None), n, true)
}

/// The same without the names, for a screen.
pub(crate) fn nameless(book: &Book, figure: &Sheet) -> Vec<Item> {
    sized(book, figure, runs(book, figure, None), None, false)
}

/// A line of the grid as a figure shows it, up to the end where its name stands: a screen draws the name there.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub grid: GridId,
    pub line: GridLine,
    pub from: Point2,
    pub to: Point2,
}

impl ToJson for End {
    fn write(&self, out: &mut Out) {
        let (from, to) = ([self.from.x, self.from.y], [self.to.x, self.to.y]);
        let mut fields = out.obj();
        fields.field("grid", &self.grid.0).field("key", &self.line.key).field("name", &self.line.name);
        fields.field("held", &self.line.held).field("from", &from).field("to", &to);
    }
}

/// The lines that the figure shows, as long as they are drawn; none while they are hidden.
pub fn ends(book: &Book, figure: &Sheet) -> Vec<End> {
    ends_with(book, figure, None)
}

/// The same with one grid as it is `now`, while a hand moves its lines.
pub fn ends_with(book: &Book, figure: &Sheet, now: Option<&Grid>) -> Vec<End> {
    let runs = runs(book, figure, now);
    if runs.is_empty() { Vec::new() } else { ended(book, runs, scale(book, figure)) }
}

/// The lines as they lie on the ground, for the usual scale: what a view in 3D shows, which stands their names up itself.
pub fn on_ground(book: &Book, now: Option<&Grid>) -> Vec<End> {
    ended(book, plans(book, &Frame::plan(Point3::default()), now), crate::scale::USUAL)
}

fn ended(book: &Book, runs: Vec<Run>, n: f64) -> Vec<End> {
    let mut out = Vec::new();
    if book.layer_named(LAYER, None).is_some_and(|l| l.def.hidden) {
        return out;
    }
    for Run { of, line, from, to } in runs {
        if let Some((from, to)) = past(from, to, n * of.def.look.past.unwrap_or(PAST)) {
            out.push(End { grid: of.id(), line: line.clone(), from, to });
        }
    }
    out
}

/// A line that runs so far past at the end with its name, and half as far at the other.
fn past(from: Point2, to: Point2, far: f64) -> Option<(Point2, Point2)> {
    let way = Dir2::new(to - from)?.vec() * far;
    Some((from - way * 0.5, to + way))
}

/// What the figure draws of one grid, for the scale it is drawn for.
pub fn of(book: &Book, figure: &Sheet, grid: &GridId) -> Vec<Item> {
    let mut runs = runs(book, figure, None);
    runs.retain(|run| run.of.meta.id == grid.0);
    sized(book, figure, runs, None, true)
}

/// N of the 1:N that the figure is drawn for.
fn scale(book: &Book, figure: &Sheet) -> f64 {
    nib::nib(book, figure, PAPER * crate::scale::USUAL) / PAPER
}

fn sized(book: &Book, figure: &Sheet, runs: Vec<Run>, n: Option<f64>, named: bool) -> Vec<Item> {
    if runs.is_empty() {
        return Vec::new();
    }
    let n = n.unwrap_or_else(|| scale(book, figure));
    drawn(book, &runs, n, named)
}

/// The lines of the grid within `reach` of a point of the figure, for a click to land on: as curves that end far from there, so
/// that only where they cross something is a place of its own. None that is hidden, or left out of the `view` it is seen through.
pub fn near(book: &Book, figure: &Sheet, view: Option<&View>, at: Point2, reach: f64) -> Vec<Curve> {
    let layer = book.layer_named(LAYER, None).map(|l| l.id());
    if layer.is_some_and(|l| view.is_some_and(|v| v.without.contains(&l))) {
        return Vec::new();
    }
    let long = |end: End| {
        let (from, to) = past(end.from, end.to, FAR)?;
        Some(Seg::new(from, to, Tol::RESOLUTION).ok()?.into())
    };
    lines_at(book, figure, at, reach).into_iter().filter_map(long).collect()
}

/// The lines drawn within `reach` of a point of the figure, the nearest first.
pub fn lines_at(book: &Book, figure: &Sheet, at: Point2, reach: f64) -> Vec<End> {
    let far = |end: End| {
        let way = Dir2::new(end.to - end.from)?.vec();
        let along = (at - end.from).dot(way);
        let off = (end.from + way * along).distance(at);
        (off <= reach && along >= -reach && along <= end.from.distance(end.to) + reach).then_some((off, end))
    };
    let mut met: Vec<_> = ends(book, figure).into_iter().filter_map(far).collect();
    ludwig_math::sorted::sort_by(&mut met, |a, b| a.0.total_cmp(&b.0));
    met.into_iter().map(|(_, end)| end).collect()
}

/// The lines of one grid as long as the figure draws them: those with these `keys`, or all where there are none.
pub fn lines(book: &Book, figure: &Sheet, grid: &GridId, keys: &[u32]) -> Vec<[Point2; 2]> {
    let own = ends(book, figure).into_iter().filter(|end| end.grid == *grid);
    own.filter(|end| keys.is_empty() || keys.contains(&end.line.key)).map(|end| [end.from, end.to]).collect()
}

/// How much longer than drawn a line is for a click, in mm in the model.
const FAR: f64 = 1e6;

/// A line of the grid where a figure shows it, from the last line it crosses at its plain end to that at the one with its name.
struct Run<'a> {
    of: &'a Grid,
    line: &'a GridLine,
    from: Point2,
    to: Point2,
}

/// A plan has all lines; what stands has those it sees end on, as high as what is drawn there.
fn runs<'a>(book: &'a Book, figure: &Sheet, now: Option<&'a Grid>) -> Vec<Run<'a>> {
    if book.live_grid().is_none() {
        return Vec::new();
    }
    let Anchor::View { frame: frame @ Frame::Plane { u, v, .. }, .. } = &figure.head.anchor else { return Vec::new() };
    if placed::is_block(figure) || figure.head.kind == SheetKind::Trace {
        return Vec::new();
    }
    if frame.is_plan() {
        return plans(book, frame, now);
    }
    let Some(drawn) = placed::content(book, figure) else { return Vec::new() };
    let (out, mut runs) = (u.cross(*v), Vec::new());
    for (of, row) in grids(book, now).flat_map(|g| [(g, Row::Across), (g, Row::Up)]) {
        if of.def.way(row).cross(out).length() > AXIS_TOL {
            continue;
        }
        for line in of.def.row(row) {
            if let Some(at) = frame.from_world(of.def.at(row, line.place, 0.0)) {
                runs.push(Run { of, line, from: Point2::new(at.x, drawn.min.y), to: Point2::new(at.x, drawn.max.y) });
            }
        }
    }
    runs
}

fn drawn(book: &Book, runs: &[Run], n: f64, named: bool) -> Vec<Item> {
    // The ids go on from one grid to the next.
    let mut made = Made::new("grid", &[]);
    for of in runs.chunk_by(|a, b| a.of.meta.id == b.of.meta.id) {
        let mut lines = Lines::new(book, of[0].of, n, made);
        for run in of {
            lines.add(run.line, run.from, run.to, named);
        }
        made = lines.made;
    }
    made.out
}

/// The lines of all the grids on the ground, for the usual scale, without their names ([`on_ground`]).
pub(crate) fn ground(book: &Book) -> Vec<Item> {
    drawn(book, &plans(book, &Frame::plan(Point3::default()), None), crate::scale::USUAL, false)
}

/// What a mark that shows the grids is as new as: each of them, and their layer.
pub(crate) fn metas(book: &Book) -> impl Iterator<Item = &Meta> {
    let layer = book.live_grid().and_then(|_| book.layer_named(LAYER, None));
    book.live_grids().map(|g| &g.meta).chain(layer.map(|l| &l.meta))
}

/// The grids of the book, one of them as it is `now`.
fn grids<'a>(book: &'a Book, now: Option<&'a Grid>) -> impl Iterator<Item = &'a Grid> {
    book.live_grids().map(move |grid| now.filter(|now| now.meta.id == grid.meta.id).unwrap_or(grid))
}

fn plans<'a>(book: &'a Book, frame: &Frame, now: Option<&'a Grid>) -> Vec<Run<'a>> {
    let mut runs = Vec::new();
    for of in grids(book, now) {
        runs.extend(plan(&of.def, frame).into_iter().map(|(line, from, to)| Run { of, line, from, to }));
    }
    runs
}

fn plan<'a>(def: &'a GridDef, frame: &Frame) -> Vec<(&'a GridLine, Point2, Point2)> {
    let mut runs = Vec::new();
    for (row, other) in [(Row::Across, Row::Up), (Row::Up, Row::Across)] {
        let (mut from, mut to) = match def.row(other) {
            [] => (0.0, ALONE),
            [first, .., last] => (first.place, last.place),
            [one] => (one.place - ALONE / 2.0, one.place + ALONE / 2.0),
        };
        if row == Row::Up {
            (from, to) = (to, from);
        }
        for line in def.row(row) {
            let ends = [from, to].map(|along| frame.from_world(def.at(row, line.place, along)));
            if let [Some(from), Some(to)] = ends {
                runs.push((line, from, to));
            }
        }
    }
    runs
}

impl GridDef {
    /// The way a line of the row runs.
    fn way(&self, row: Row) -> Vec3 {
        // Whole where a quarter turn makes it so.
        let by = angle::direction(self.turned).unwrap_or(Dir2::X);
        let (cos, sin) = (by.x(), by.y());
        match row {
            Row::Across => Vec3::new(-sin, cos, 0.0),
            Row::Up => Vec3::new(cos, sin, 0.0),
        }
    }

    /// The grid as a plane on the ground: its corner, the way its row across goes and the way its row up goes.
    pub fn frame(&self) -> Frame {
        let origin = Point3::new(self.corner.x, self.corner.y, 0.0);
        Frame::Plane { origin, u: self.way(Row::Up), v: self.way(Row::Across) }
    }

    /// How far across and how far up from the corner a point lies.
    pub fn places(&self, p: Point3) -> [f64; 2] {
        let off = p - Point3::new(self.corner.x, self.corner.y, p.z);
        [off.dot(self.way(Row::Up)), off.dot(self.way(Row::Across))]
    }

    /// The point of the plan that lies so far across and up: the other way round.
    pub fn point(&self, [across, up]: [f64; 2]) -> Point2 {
        let by = self.way(Row::Up) * across + self.way(Row::Across) * up;
        Point2::new(self.corner.x + by.x, self.corner.y + by.y)
    }

    /// Its lines on a plan, for what is not kept yet.
    pub fn on(&self, frame: &Frame) -> Vec<[Point2; 2]> {
        plan(self, frame).into_iter().map(|(_, from, to)| [from, to]).collect()
    }

    /// The point on the ground so far `along` the line that stands at `place` in the row.
    fn at(&self, row: Row, place: f64, along: f64) -> Point3 {
        let (x, y) = if row == Row::Across { (place, along) } else { (along, place) };
        Point3::new(self.corner.x, self.corner.y, 0.0) + self.way(Row::Up) * x + self.way(Row::Across) * y
    }
}

/// The lines being drawn.
struct Lines {
    made: Made,
    /// N of 1:N.
    n: f64,
    on: Option<Layered>,
    size: Size,
    dash: Dash,
    colour: Option<Colour>,
    /// How high a name is lettered, in mm on paper.
    names: f64,
    /// How far a line runs past at the end with its name, in mm on paper.
    past: f64,
}

impl Lines {
    fn new(book: &Book, grid: &Grid, n: f64, mut made: Made) -> Self {
        let look = grid.def.look;
        let own = Own { weight: look.weight.is_some(), dash: look.dash.is_some(), colour: look.colour.is_some() };
        let on = book.layer_named(LAYER, None).map(|l| Layered { layer: l.id(), own });
        let def = look.onto(look::layer(book));
        let (size, dash, colour) = (def.size(Medium::TechnicalPen), def.dash, def.colour);
        let (names, past) = (look.names.unwrap_or(HEIGHT), look.past.unwrap_or(PAST));
        // One that looks different has another state.
        let tint = colour.map_or(-1.0, |c| f64::from(c.0));
        let ([line, gap], dot) = (dash.lengths(), f64::from(u8::from(dash.usual() == Dash::DashDot)));
        made.at(&[n, f64::from(def.weight), line, gap, dot, tint, names, past]);
        if let Dash::Made(_) = dash {
            dash.layers().iter().for_each(|l| {
                made.at(&[f64::from(l.strong), l.lead]);
                made.at(&crate::dash::sample(l.dash));
            });
        }
        Self { made, n, on, size, dash, colour, names, past }
    }

    /// One of its marks, in its look; a `line` alone has the dash.
    fn mark(&mut self, body: Body, said: &str, line: bool) {
        let on = self.on.clone().map(|on| Layered { own: Own { dash: on.own.dash || !line, ..on.own }, ..on });
        let item = self.made.add(self.size, body, said);
        item.dash = if line { self.dash } else { Dash::Solid };
        item.colour = self.colour;
        item.on = on;
    }

    /// One line from its plain end to the one with its name, each run past; the name in its circle where it is `named`.
    fn add(&mut self, line: &GridLine, from: Point2, to: Point2, named: bool) {
        let Some((from, to)) = past(from, to, self.past * self.n) else { return };
        // An item that lies elsewhere has another state.
        self.made.at(&[from.x, from.y, to.x, to.y]);
        let Ok(run) = path::Path::new(from, &[path::Span::Line { to }], Tol::RESOLUTION) else { return };
        self.mark(Body::Path(Path::new(run, PAPER * self.n)), "", true);
        let Some(way) = Dir2::new(to - from).filter(|_| named) else { return };
        let radius = RADIUS * self.names / HEIGHT;
        let middle = to + way.vec() * (radius * self.n);
        let Ok(round) = Circle::new(middle, radius * self.n, Tol::RESOLUTION) else { return };
        let Ok(round) = path::Path::from_circle(round, Tol::RESOLUTION) else { return };
        self.mark(Body::Path(Path::new(round, PAPER * self.n)), "", false);
        // As high as fits: a long name is lettered smaller.
        let wide = letter::width(&line.name, self.names).unwrap_or(self.names);
        let small = (1.6 * radius / wide).min(1.0) * self.n;
        let size = Vec2::new(wide, self.names) * small;
        let name = Note::standing(line.name.clone(), middle - size * 0.5, size.y);
        self.mark(Body::Note(name), &line.name, false);
    }
}
