//! Chalk, pastel, charcoal and the rubber that takes them away: a stroke of them is where the stick touched and how hard, and its paint follows from the
//! strokes one after the other on one paper ([`ludwig_paint::run`]). The book keeps the strokes, never the paint.

use crate::bounds::Bounds;
use crate::dash::{self, Piece};
use crate::drawn::{self, Geom, Part, Rgba};
use crate::media;
use crate::model::LayerId;
use crate::outline::{self, Kept, Node};
use crate::pen::{Dash, Pen};
use crate::{Point2, Vec2};
use ludwig_paint::run::Mark;
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::Kind;
use ludwig_paint::surface::CELL_MM;

/// What a stick drew. The stretches of one stroke, or its dashes, are one mark.
#[derive(Clone, Debug, PartialEq)]
pub struct Dry {
    pub kind: Kind,
    /// The side of a cell of paint in sheet units: a cell at true size, times a power of two. Marks with the same cell that follow
    /// each other mix.
    pub cell: f64,
    /// The stick's width in sheet units.
    pub width: f64,
    /// How many cells at true size one of its cells stands for ([`ludwig_paint::stick::Stick::worth`]).
    pub worth: f32,
    pub ways: Vec<Vec<Node>>,
    /// Where tape lay as it was drawn: none of it there.
    pub spares: Vec<Vec<Point2>>,
    /// Shown only where the sheet's paper is.
    pub cut: bool,
    /// The layer it lies on, as a number: marks on one layer mix, and a rubber reaches those of its own.
    pub on: u32,
}

/// How large a cell is at most, in px of the screen it was drawn on: fine enough to look like grain, and at true size on a
/// usual screen the cell of the paper's own relief. Cells half as large cost eight times the work, and nobody saw them.
const CELL_PX: f64 = 0.9;
/// How many cells a mark may cover: some three screens full. One that covers more, as a typed line of a kilometre, has larger cells.
const MOST: f64 = 16_777_216.0;
/// A cell at true size in px of the screen, 96 to the inch.
const TRUE_PX: f64 = CELL_MM * 96.0 / 25.4;
/// Beyond so many doublings a zoom is none.
const DOUBLINGS: usize = 40;

/// The cell for a stroke drawn at `scale` sheet units to a px.
pub fn cell(scale: f64) -> f64 {
    let most = CELL_PX * scale;
    let mut cell = CELL_MM;
    for _ in 0..DOUBLINGS {
        if cell > most {
            cell *= 0.5;
        } else if cell * 2.0 <= most {
            cell *= 2.0;
        }
    }
    cell
}

/// That cell, or a larger one where a mark `width` wide along `all` would cover too many.
fn bounded(mut cell: f64, width: f64, all: &[Kept]) -> f64 {
    let long: f64 = all.iter().flat_map(|s| s.nodes.windows(2)).map(|n| n[0].at.distance(n[1].at)).sum();
    let reach = Vec2::new(width, width);
    let around = Bounds::of(all.iter().flat_map(|s| &s.nodes).flat_map(|n| [n.at - reach, n.at + reach]));
    let size = around.map_or(Vec2::ZERO, |b| b.max - b.min);
    let area = ((long + width) * width).min(size.x * size.y);
    for _ in 0..DOUBLINGS {
        if area > MOST * cell * cell {
            cell *= 2.0;
        }
    }
    cell
}

/// The marks of the stretches `all` of one line, for a pen that is a stick; none for one that is not.
pub(crate) fn marks(all: &[Kept], pen: Pen) -> Option<Vec<Part>> {
    let media = media::of(pen.medium);
    let kind = if pen.rubs { Kind::Rubber } else { media.stick? };
    let width = 2.0 * all.iter().flat_map(|s| &s.nodes).map(|n| n.r).fold(0.0, f64::max);
    // The scale it was drawn at, with its item's own: a stick is as wide at any pressure.
    let scale = width / (media.nib_px() * pen.size.factor());
    let cell = bounded(cell(scale), width, all);
    let worth = (cell / (scale * TRUE_PX)) as f32;
    let part = |layer: &dash::Layer| {
        let pieces = all.iter().flat_map(|s| dash::split_from(&s.nodes, *layer, s.before, s.whole));
        let way = |piece| match piece {
            Piece::Run(run) => run,
            Piece::Dot(at) => vec![Node { at, r: width / 2.0, press: outline::EVEN }],
        };
        let ways = pieces.map(way).filter(|w| !w.is_empty()).collect();
        Part {
            geom: Geom::Dry(Dry { kind, cell, width, worth, ways, spares: Vec::new(), cut: false, on: 0 }),
            colour: layer.ink(drawn::colour(pen)),
        }
    };
    let dash = if pen.rubs { Dash::Solid } else { pen.dash };
    Some(dash.layers().iter().map(part).collect())
}

/// The layer of an item as [`Dry::on`] has it: 0 for none.
pub fn on(layer: Option<&LayerId>) -> u32 {
    let mix = |h: u32, b: u8| (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    layer.map_or(0, |id| id.0.bytes().fold(0x811c_9dc5, mix).max(1))
}

/// Says of the marks of sticks among `parts` which layer they lie on.
pub fn lie_on(parts: &mut [Part], layer: Option<&LayerId>) {
    for part in parts {
        if let Geom::Dry(dry) = &mut part.geom {
            dry.on = on(layer);
        }
    }
}

impl Dry {
    /// Whether it takes paint away.
    pub fn rubs(&self) -> bool {
        self.kind == Kind::Rubber
    }

    /// The same mark in cells of another side.
    pub(crate) fn in_cells(&self, cell: f64) -> Dry {
        Dry {
            cell,
            worth: self.worth * (cell / self.cell) as f32,
            ways: self.ways.clone(),
            spares: self.spares.clone(),
            ..*self
        }
    }

    /// Where it touches, in cells from the sheet's zero, and how hard. The same numbers go to the page and to a print, so the two
    /// come to the same paint.
    pub fn touches(&self) -> impl Iterator<Item = impl ExactSizeIterator<Item = [f32; 3]> + '_> + '_ {
        let cells = |v: f64| (v / self.cell) as f32;
        self.ways.iter().map(move |way| way.iter().map(move |n| [cells(n.at.x), cells(n.at.y), n.press as f32]))
    }

    /// Where nothing of it came to the paper, in cells.
    pub fn kept_off(&self) -> impl Iterator<Item = impl ExactSizeIterator<Item = [f32; 2]> + '_> + '_ {
        let cells = |v: f64| (v / self.cell) as f32;
        self.spares.iter().map(move |ring| ring.iter().map(move |p| [cells(p.x), cells(p.y)]))
    }

    /// The stick's width in cells.
    pub fn cells_wide(&self) -> f32 {
        (self.width / self.cell) as f32
    }

    /// The mark as paint takes it.
    pub fn mark(&self, colour: Rgba) -> Mark {
        let [red, green, blue, _] = colour.0.to_be_bytes();
        let stick = ludwig_paint::ask::stick(self.kind, self.cells_wide(), self.worth, [red, green, blue]);
        let ways = self.touches().map(|way| way.map(ludwig_paint::ask::touch).collect()).collect();
        Mark { stick, ways, spares: self.kept_off().map(|ring| Spare::new(ring.collect())).collect() }
    }

    /// The outlines of its ways: for what shows a mark without its paint.
    pub fn rings(&self) -> Vec<Vec<Point2>> {
        self.ways.iter().map(|way| outline::outline(way)).collect()
    }

    /// All that it covers lies within these.
    pub(crate) fn corners(&self) -> impl Iterator<Item = Point2> + '_ {
        let reach = Vec2::new(self.width / 2.0, self.width / 2.0);
        self.ways.iter().flatten().flat_map(move |n| [n.at - reach, n.at + reach])
    }

    pub(crate) fn moved(&self, d: Vec2) -> Dry {
        let way = |way: &Vec<Node>| way.iter().map(|n| Node { at: n.at + d, ..*n }).collect();
        let spares = self.spares.iter().map(|ring| ring.iter().map(|&p| p + d).collect()).collect();
        Dry { ways: self.ways.iter().map(way).collect(), spares, ..*self }
    }
}
