//! What a file's model draws, its blocks laid out (PLAN D2e): a block is a drawing kept under a name, and an INSERT is
//! a copy of it, moved, turned, scaled or mirrored, once or in rows and columns. Blocks hold copies of other blocks.
//!
//! Each thing comes out with the [`Map`] that lays it in the model, so [`super`] reads a curve in a block as it reads
//! one outside, and an arc in a mirrored copy is still an exact arc.

use super::colours::{Said, said};
use super::{DAMAGED, Record, Unread, Why, count, turned};
use crate::keyed::Keyed;
use crate::pen::{Colour, Dash};
use crate::{Point2, Vec2};

/// Things and copies laid out before a file is refused: a few blocks in one another can name more than any drawing has.
const MOST: usize = 1_000_000;
/// Blocks in one another. Real files stay under ten.
const DEEPEST: usize = 64;

/// Lays a drawing's own coordinates in the model: scaled, then turned or mirrored, then moved.
#[derive(Clone, Copy)]
pub(super) struct Map {
    /// Where its x and y directions point: of length 1 and at right angles, unless the copy is stretched.
    x: Vec2,
    y: Vec2,
    /// Mm to a unit.
    pub scale: f64,
    pub to: Vec2,
    /// The same scale every way, so that a circle stays one.
    pub even: bool,
}

impl Map {
    fn of(unit: f64) -> Map {
        Map { x: Vec2::new(1.0, 0.0), y: Vec2::new(0.0, 1.0), scale: unit, to: Vec2::ZERO, even: true }
    }

    /// Where a direction points.
    pub fn dir(&self, v: Vec2) -> Vec2 {
        self.x * v.x + self.y * v.y
    }

    /// Where a step leads, its length too.
    pub fn far(&self, v: Vec2) -> Vec2 {
        self.dir(v * self.scale)
    }

    pub fn point(&self, p: Point2) -> Point2 {
        Point2::ORIGIN + self.far(p.to_vec()) + self.to
    }

    /// The same for things that lie in the plane turned over, whose x runs the other way.
    pub fn over(self, mirrored: bool) -> Map {
        if mirrored { Map { x: self.x * -1.0, ..self } } else { self }
    }

    pub fn mirrors(&self) -> bool {
        self.x.x * self.y.y - self.x.y * self.y.x < 0.0
    }

    /// How high something one unit high becomes.
    pub fn height(&self) -> f64 {
        self.y.length() * self.scale
    }

    /// The map of a copy in this one: its base point laid at `at`, scaled by `(sx, sy)` and turned along `along`.
    fn copy(&self, base: Point2, at: Point2, (sx, sy): (f64, f64), along: Vec2) -> Map {
        let ratio = sy.abs() / sx.abs();
        let even = (ratio - 1.0).abs() <= 1e-9;
        let up = Vec2::new(-along.y, along.x) * if even { sy.signum() } else { ratio * sy.signum() };
        let mut map = Map {
            x: self.dir(along * sx.signum()),
            y: self.dir(up),
            scale: self.scale * sx.abs(),
            to: Vec2::ZERO,
            even: self.even && even,
        };
        map.to = self.point(at) - map.point(base);
        map
    }
}

/// A layer: whether it is frozen, whether it is off, its line type and its colour.
#[derive(Clone, Copy, Default)]
pub(super) struct Layer {
    pub frozen: bool,
    pub off: bool,
    pub dash: Dash,
    pub colour: Option<Colour>,
}

/// A thing to read, with the vertices that follow it.
pub(super) struct Thing<'a> {
    pub r: &'a Record<'a>,
    pub parts: Vec<&'a Record<'a>>,
    pub map: Map,
    pub dash: Dash,
    pub colour: Option<Colour>,
}

/// The copy whose things are laid out: what they take from it.
#[derive(Clone, Copy)]
struct Copy<'a> {
    map: Map,
    /// What layer 0 means in it, and a line type and a colour "by block".
    layer: &'a str,
    dash: Dash,
    colour: Option<Colour>,
}

pub(super) struct Layout<'a> {
    /// Each block's own record and what it holds.
    blocks: Keyed<String, &'a [Record<'a>]>,
    layers: Keyed<&'a str, Layer>,
    types: Keyed<&'a str, Dash>,
    pub things: Vec<Thing<'a>>,
    pub unread: Keyed<String, usize>,
    /// Things and copies so far.
    seen: usize,
    /// The blocks being laid out, each in the one before.
    within: Vec<String>,
}

/// Block names are the same in capitals and small letters.
fn name(text: &str) -> String {
    text.to_ascii_uppercase()
}

impl<'a> Layout<'a> {
    pub fn new(blocks: &'a [Record<'a>], layers: Keyed<&'a str, Layer>, types: Keyed<&'a str, Dash>) -> Self {
        let named = blocks.chunk_by(|_, next| next.kind() != "BLOCK").filter(|b| b[0].kind() == "BLOCK");
        let mut all = Keyed::new();
        all.extend(named.filter_map(|b| {
            let end = b.iter().position(|r| r.kind() == "ENDBLK").unwrap_or(b.len());
            Some((name(b[0].text(2)?), b.get(..end)?))
        }));
        Layout { blocks: all, layers, types, things: vec![], unread: Keyed::new(), seen: 0, within: vec![] }
    }

    /// Lays out the model's own things.
    pub fn model(&mut self, entities: &'a [Record<'a>], unit: f64) -> Result<(), Unread> {
        self.lay(entities, Copy { map: Map::of(unit), layer: "0", dash: Dash::Solid, colour: None })
    }

    fn lay(&mut self, entities: &'a [Record<'a>], on: Copy<'a>) -> Result<(), Unread> {
        let mut rest = entities.iter().peekable();
        while let Some(r) = rest.next() {
            let mut parts = Vec::new();
            while let Some(part) = rest.next_if(|r| matches!(r.kind(), "VERTEX" | "ATTRIB")) {
                parts.push(part);
            }
            // The end of a run of vertices, and the window that stands for a paper itself: every file of the last
            // twenty-five years has one. A block's ATTDEF is a blank to fill in; the words are its copies' ATTRIBs.
            let blank = r.kind() == "ATTDEF" && !self.within.is_empty() && r.int(70) & 2 == 0;
            if r.kind() == "SEQEND" || r.kind() == "VIEWPORT" && r.int(69) == 1 || blank {
                continue;
            }
            self.one_more()?;
            self.thing(r, parts, on)?;
        }
        Ok(())
    }

    fn one_more(&mut self) -> Result<(), Unread> {
        self.seen += 1;
        if self.seen > MOST { Err(Unread::TooMuch) } else { Ok(()) }
    }

    fn thing(&mut self, r: &'a Record<'a>, parts: Vec<&'a Record<'a>>, on: Copy<'a>) -> Result<(), Unread> {
        let layer = r.text(8).filter(|l| *l != "0").unwrap_or(on.layer);
        let Layer { frozen, off, dash, colour } = self.layers.get(layer).copied().unwrap_or_default();
        let dash = match r.text(6) {
            None => dash,
            Some(t) if t.eq_ignore_ascii_case("BYLAYER") => dash,
            Some(t) if t.eq_ignore_ascii_case("BYBLOCK") => on.dash,
            Some(t) => self.types.get(t).copied().unwrap_or_default(),
        };
        let colour = match said(r) {
            Said::Layer => colour,
            Said::Block => on.colour,
            Said::Is(own) => own,
        };
        let copy = r.kind() == "INSERT";
        let why = if r.int(67) == 1 {
            " on the paper"
        } else if frozen || off && !copy || r.int(60) == 1 {
            // A copy on a layer that is only off still shows what lies on others.
            " on a hidden layer"
        } else if matches!(r.kind(), "ATTRIB" | "ATTDEF") && r.int(70) & 1 != 0 {
            " that is hidden"
        } else if copy {
            for words in parts {
                self.one_more()?;
                self.thing(words, Vec::new(), on)?;
            }
            match self.insert(r, Copy { map: on.map, layer, dash, colour })? {
                Ok(()) => return Ok(()),
                Err(why) => why,
            }
        } else {
            self.things.push(Thing { r, parts, map: on.map, dash, colour });
            return Ok(());
        };
        count(&mut self.unread, r, why);
        Ok(())
    }

    /// Lays out a block's things once for each of its copies.
    fn insert(&mut self, r: &'a Record<'a>, on: Copy<'a>) -> Result<Result<(), Why>, Unread> {
        let Some(name) = r.text(2).map(name) else { return Ok(Err(DAMAGED)) };
        let Some(&block) = self.blocks.get(&name) else { return Ok(Err(" whose block is missing")) };
        if block[0].int(70) & (4 | 8) != 0 {
            return Ok(Err(" of another file"));
        }
        if self.within.contains(&name) || self.within.len() == DEEPEST {
            return Ok(Err(" of a block in itself"));
        }
        let mirrored = match r.mirrored() {
            Ok(mirrored) => mirrored,
            Err(why) => return Ok(Err(why)),
        };
        let [sx, sy] = [41, 42].map(|code| r.real(code).unwrap_or(1.0));
        let Some(at) = r.at(10).filter(|_| sx != 0.0 && sy != 0.0) else { return Ok(Err(DAMAGED)) };
        let base = block[0].at(10).unwrap_or(Point2::ORIGIN);
        let map = on.map.over(mirrored);
        let along = turned(r.real(50).unwrap_or(0.0));
        let [across, up] = [44, 45].map(|code| r.real(code).unwrap_or(0.0));
        self.within.push(name);
        // The rows and columns turn with the copy and are not scaled by it.
        for row in 0..r.int(71).max(1) {
            for column in 0..r.int(70).max(1) {
                self.one_more()?;
                let (x, y) = (column as f64 * across, row as f64 * up);
                let step = Vec2::new(along.x * x - along.y * y, along.y * x + along.x * y);
                self.lay(&block[1..], Copy { map: map.copy(base, at + step, (sx, sy), along), ..on })?;
            }
        }
        self.within.pop();
        Ok(Ok(()))
    }
}
