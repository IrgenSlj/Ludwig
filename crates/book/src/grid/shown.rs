//! The building's grid as it is drawn (V228): on every plan, and on what stands square to a line. It is made from the one
//! record, so it lies in no sheet, no tool picks or erases it, and it is never out of date. Its look is that of its layer.
//!
//! Every page carries this, so it is plain loops.

use super::{GridDef, GridLine, Row};
use crate::beside::Made;
use crate::frame::{AXIS_TOL, Frame};
use crate::layer::{Layered, Own};
use crate::model::{Anchor, Body, Book, Item, Meta, Note, Path, Sheet, SheetKind};
use crate::nib;
use crate::pen::{Dash, Size};
use crate::placed::{self, PAPER};
use crate::{Point2, Point3, Vec2, Vec3};
use ludwig_math::angle;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Dir2;
use ludwig_plane::curve::Circle;
use ludwig_plane::{letter, path};

/// The layer the grid has its look from, and is hidden with.
pub const LAYER: &str = "Grid";

/// How far a line runs past the last one it crosses, at its plain end and at the one with its name, in mm on paper.
const PAST: [f64; 2] = [5.0, 10.0];
/// The circle round a name, and how high the name is lettered, in mm on paper.
const RADIUS: f64 = 4.0;
const HEIGHT: f64 = 3.5;
/// How long the lines are when there is no row across them, in mm in the model.
const ALONE: f64 = 10_000.0;

/// What the figure draws of the grid, its circles sized for 1:`n`, or for the scale the figure is drawn for. A line across has
/// its name over it, one up to its left. A plan draws all lines; what stands draws those it sees end on, as high as what is
/// drawn there.
pub(crate) fn items(book: &Book, figure: &Sheet, n: Option<f64>) -> Vec<Item> {
    let Some(grid) = book.live_grid() else { return Vec::new() };
    let Anchor::View { frame: frame @ Frame::Plane { u, v, .. }, .. } = &figure.head.anchor else { return Vec::new() };
    if placed::is_block(figure) || figure.head.kind == SheetKind::Trace {
        return Vec::new();
    }
    let n = n.unwrap_or_else(|| nib::nib(book, figure, PAPER * crate::scale::USUAL) / PAPER);
    let out = u.cross(*v);
    if out.x.abs() <= AXIS_TOL && out.y.abs() <= AXIS_TOL {
        return plan(book, &grid.def, frame, n);
    }
    let Some(drawn) = placed::content(book, figure) else { return Vec::new() };
    let mut lines = Lines::new(book, n);
    for row in [Row::Across, Row::Up] {
        if grid.def.way(row).cross(out).length() > AXIS_TOL {
            continue;
        }
        for line in grid.def.row(row) {
            if let Some(at) = frame.from_world(grid.def.at(row, line.place, 0.0)) {
                lines.add(line, Point2::new(at.x, drawn.min.y), Point2::new(at.x, drawn.max.y));
            }
        }
    }
    lines.made.out
}

/// All of the grid on the ground, for the usual scale.
pub(crate) fn ground(book: &Book) -> Vec<Item> {
    let Some(grid) = book.live_grid() else { return Vec::new() };
    plan(book, &grid.def, &Frame::plan(Point3::default()), crate::scale::USUAL)
}

/// What a mark that shows the grid is as new as: the grid and its layer.
pub(crate) fn metas(book: &Book) -> [Option<&Meta>; 2] {
    let grid = book.live_grid();
    [grid.map(|g| &g.meta), grid.and_then(|_| book.layer_named(LAYER, None)).map(|l| &l.meta)]
}

fn plan(book: &Book, def: &GridDef, frame: &Frame, n: f64) -> Vec<Item> {
    let mut lines = Lines::new(book, n);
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
                lines.add(line, from, to);
            }
        }
    }
    lines.made.out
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
}

impl Lines {
    fn new(book: &Book, n: f64) -> Self {
        // The dash is the layer's for the lines alone.
        let own = Own { weight: false, dash: true, colour: false };
        let on = book.layer_named(LAYER, None).map(|l| Layered { layer: l.id(), own });
        Self { made: Made::new("grid", &[n]), n, on }
    }

    /// One line from its plain end to the one with its name, each run past.
    fn add(&mut self, line: &GridLine, from: Point2, to: Point2) {
        let way = to - from;
        let long = way.length();
        if long <= 0.0 {
            return;
        }
        let way = way * (self.n / long);
        let (from, to) = (from - way * PAST[0], to + way * PAST[1]);
        let middle = to + way * RADIUS;
        // An item that lies elsewhere has another state.
        self.made.at(&[from.x, from.y, to.x, to.y]);
        let Ok(round) = Circle::new(middle, RADIUS * self.n, Tol::RESOLUTION) else { return };
        let Ok(round) = path::Path::from_circle(round, Tol::RESOLUTION) else { return };
        let Ok(run) = path::Path::new(from, &[path::Span::Line { to }], Tol::RESOLUTION) else { return };
        let on = self.on.clone();
        let item = self.made.add(Size::FINE, Body::Path(Path::new(run, PAPER * self.n)), "");
        item.dash = Dash::DashDot;
        item.on = on.clone().map(|on| Layered { own: Own { dash: false, ..on.own }, ..on });
        self.made.add(Size::FINE, Body::Path(Path::new(round, PAPER * self.n)), "").on = on.clone();
        // As high as fits: a long name is lettered smaller.
        let wide = letter::width(&line.name, HEIGHT).unwrap_or(HEIGHT);
        let small = (1.6 * RADIUS / wide).min(1.0) * self.n;
        let size = Vec2::new(wide, HEIGHT) * small;
        let name = Note::standing(line.name.clone(), middle - size * 0.5, size.y);
        self.made.add(Size::FINE, Body::Note(name), &line.name).on = on;
    }
}
