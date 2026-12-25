//! The building's grid as it is drawn (V228): on every plan, and on what stands square to a line. It is made from the one
//! record, so it lies in no sheet, no tool picks or erases it, and it is never out of date. Its look is that of its layer.
//!
//! Every page carries this, so it is plain loops.

use super::look::{self, HEIGHT, PAST};
use super::{Grid, GridDef, GridId, GridLine, Row};
use crate::beside::Made;
use crate::frame::{AXIS_TOL, Frame};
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
    sized(book, figure, runs(book, figure), n)
}

/// What the figure draws of one grid, for the scale it is drawn for.
pub fn of(book: &Book, figure: &Sheet, grid: &GridId) -> Vec<Item> {
    let mut runs = runs(book, figure);
    runs.retain(|run| run.of.meta.id == grid.0);
    sized(book, figure, runs, None)
}

fn sized(book: &Book, figure: &Sheet, runs: Vec<Run>, n: Option<f64>) -> Vec<Item> {
    if runs.is_empty() {
        return Vec::new();
    }
    let n = n.unwrap_or_else(|| nib::nib(book, figure, PAPER * crate::scale::USUAL) / PAPER);
    drawn(book, &runs, n)
}

/// The lines of the grid within `reach` of a point of the figure, for a click to land on: as curves that end far from there, so
/// that only where they cross something is a place of its own. None that is hidden, or left out of the `view` it is seen through.
pub fn near(book: &Book, figure: &Sheet, view: Option<&View>, at: Point2, reach: f64) -> Vec<Curve> {
    near_by(book, figure, view, at, reach).into_iter().map(|(.., line)| line).collect()
}

/// The grid that has a line within `reach` of a point of the figure.
pub fn at(book: &Book, figure: &Sheet, at: Point2, reach: f64) -> Option<GridId> {
    near_by(book, figure, None, at, reach).first().map(|(grid, ..)| grid.id())
}

/// The lines within `reach` of a point of the figure, each with its grid and its key.
pub fn lines_at(book: &Book, figure: &Sheet, at: Point2, reach: f64) -> Vec<(GridId, u32)> {
    near_by(book, figure, None, at, reach).into_iter().map(|(grid, key, _)| (grid.id(), key)).collect()
}

fn near_by<'a>(
    book: &'a Book,
    figure: &Sheet,
    view: Option<&View>,
    at: Point2,
    reach: f64,
) -> Vec<(&'a Grid, u32, Curve)> {
    let mut out = Vec::new();
    if let Some(layer) = book.layer_named(LAYER, None)
        && (layer.def.hidden || view.is_some_and(|v| v.without.contains(&layer.id())))
    {
        return out;
    }
    for Run { of, line: GridLine { key, .. }, from, to } in runs(book, figure) {
        let Some(way) = Dir2::new(to - from) else { continue };
        let along = (at - from).dot(way.vec());
        if (from + way.vec() * along).distance(at) > reach || along < -reach || along > from.distance(to) + reach {
            continue;
        }
        if let Ok(line) = Seg::new(from - way.vec() * FAR, to + way.vec() * (2.0 * FAR), Tol::RESOLUTION) {
            out.push((of, *key, line.into()));
        }
    }
    out
}

/// The lines of one grid as the figure shows them, from the last line each crosses to that at its other end: those with these
/// `keys`, or all where there are none.
pub fn lines(book: &Book, figure: &Sheet, grid: &GridId, keys: &[u32]) -> Vec<[Point2; 2]> {
    let own = runs(book, figure).into_iter().filter(|run| run.of.meta.id == grid.0);
    let own = own.filter(|run| keys.is_empty() || keys.contains(&run.line.key));
    own.map(|run| [run.from, run.to]).collect()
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
fn runs<'a>(book: &'a Book, figure: &Sheet) -> Vec<Run<'a>> {
    if book.live_grid().is_none() {
        return Vec::new();
    }
    let Anchor::View { frame: frame @ Frame::Plane { u, v, .. }, .. } = &figure.head.anchor else { return Vec::new() };
    if placed::is_block(figure) || figure.head.kind == SheetKind::Trace {
        return Vec::new();
    }
    if frame.is_plan() {
        return plans(book, frame);
    }
    let Some(drawn) = placed::content(book, figure) else { return Vec::new() };
    let (out, mut runs) = (u.cross(*v), Vec::new());
    for (of, row) in book.live_grids().flat_map(|g| [(g, Row::Across), (g, Row::Up)]) {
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

fn drawn(book: &Book, runs: &[Run], n: f64) -> Vec<Item> {
    // The ids go on from one grid to the next.
    let mut made = Made::new("grid", &[]);
    for of in runs.chunk_by(|a, b| a.of.meta.id == b.of.meta.id) {
        let mut lines = Lines::new(book, of[0].of, n, made);
        for run in of {
            lines.add(run.line, run.from, run.to);
        }
        made = lines.made;
    }
    made.out
}

/// All of the grids on the ground, for the usual scale.
pub(crate) fn ground(book: &Book) -> Vec<Item> {
    drawn(book, &plans(book, &Frame::plan(Point3::default())), crate::scale::USUAL)
}

/// What a mark that shows the grids is as new as: each of them, and their layer.
pub(crate) fn metas(book: &Book) -> impl Iterator<Item = &Meta> {
    let layer = book.live_grid().and_then(|_| book.layer_named(LAYER, None));
    book.live_grids().map(|g| &g.meta).chain(layer.map(|l| &l.meta))
}

fn plans<'a>(book: &'a Book, frame: &Frame) -> Vec<Run<'a>> {
    let mut runs = Vec::new();
    for of in book.live_grids() {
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

    /// One line from its plain end to the one with its name, each run past.
    fn add(&mut self, line: &GridLine, from: Point2, to: Point2) {
        let way = to - from;
        let long = way.length();
        if long <= 0.0 {
            return;
        }
        let way = way * (self.n / long);
        let (from, to) = (from - way * (self.past / 2.0), to + way * self.past);
        let radius = RADIUS * self.names / HEIGHT;
        let middle = to + way * radius;
        // An item that lies elsewhere has another state.
        self.made.at(&[from.x, from.y, to.x, to.y]);
        let Ok(round) = Circle::new(middle, radius * self.n, Tol::RESOLUTION) else { return };
        let Ok(round) = path::Path::from_circle(round, Tol::RESOLUTION) else { return };
        let Ok(run) = path::Path::new(from, &[path::Span::Line { to }], Tol::RESOLUTION) else { return };
        self.mark(Body::Path(Path::new(run, PAPER * self.n)), "", true);
        self.mark(Body::Path(Path::new(round, PAPER * self.n)), "", false);
        // As high as fits: a long name is lettered smaller.
        let wide = letter::width(&line.name, self.names).unwrap_or(self.names);
        let small = (1.6 * radius / wide).min(1.0) * self.n;
        let size = Vec2::new(wide, self.names) * small;
        let name = Note::standing(line.name.clone(), middle - size * 0.5, size.y);
        self.mark(Body::Note(name), &line.name, false);
    }
}
