//! What a file's model draws, its blocks laid out (PLAN D2e): a block is a drawing kept under a name, and an INSERT is
//! a copy of it, moved, turned, scaled or mirrored, once or in rows and columns. Blocks hold copies of other blocks. A
//! dimension names a block too, with its lines and its number as they were last drawn.
//!
//! Each thing comes out with the [`Map`] that lays it in the model, so [`super`] reads a curve in a block as it reads
//! one outside, and an arc in a mirrored copy is still an exact arc.
//!
//! A block that draws only lines and areas can stay one (R3): it is laid out once in its own coordinates, and again for each
//! look its copies give what is on layer 0 in it, and a copy is then a [`Thing`] too. One with words, a stretched copy, and a
//! copy whose pattern of lines ours would not turn or scale with it are laid out thing by thing.

use super::{DAMAGED, Record, Unread, Why, count, turned};
use crate::dxf::colours::{Said, said};
use crate::keyed::Keyed;
use crate::layer::LayerDef;
use crate::model::Place;
use crate::pen::{Colour, Dash};
use crate::{Point2, Vec2, placed};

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

    /// How a copy lies: turned over or not, and its place, its block's origin being where `moved` was.
    pub fn laid(&self, moved: Vec2) -> (bool, Place) {
        let to = self.point(Point2::ORIGIN + moved).to_vec();
        (self.mirrors(), Place { a: self.y.y, b: -self.y.x, t: to })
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

/// A layer: whether it is frozen, off, locked or never printed, and its look.
#[derive(Clone, Copy, Default)]
pub(super) struct Layer {
    pub frozen: bool,
    pub off: bool,
    pub locked: bool,
    pub unprinted: bool,
    pub look: Look,
}

/// How a line is drawn; no weight where the file states none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Look {
    pub weight: Option<u32>,
    pub dash: Dash,
    pub colour: Option<Colour>,
}

/// What a thing or a layer says of its line weight, in hundredths of a mm.
#[derive(Clone, Copy)]
pub(super) enum Weight {
    Layer,
    Block,
    /// `None` is the reading program's usual one.
    Is(Option<u32>),
}

pub(super) fn weight(r: &Record) -> Weight {
    match r.text(370).map(|_| r.int(370)) {
        None | Some(-1) => Weight::Layer,
        Some(-2) => Weight::Block,
        // The finest there is, as thin as the plotter goes.
        Some(0) => Weight::Is(Some(5)),
        Some(w) => Weight::Is(u32::try_from(w).ok().filter(|w| *w <= LayerDef::HEAVIEST)),
    }
}

/// A thing to read, with the vertices that follow it.
pub(super) struct Thing<'a> {
    pub r: &'a Record<'a>,
    pub parts: Vec<&'a Record<'a>>,
    pub map: Map,
    pub layer: &'a str,
    pub look: Look,
    /// Part of a dimension's picture, or of a leader.
    pub mark: bool,
    /// On layer 0 in a block that stays one, so on whatever layer a copy is.
    pub loose: bool,
    /// The block it is a copy of, by its place in [`Layout::kept`]; `map` lays that one's mm.
    pub copy: Option<usize>,
}

impl Thing<'_> {
    /// Whether two are one thing of the file and look the same.
    fn same(&self, other: &Thing) -> bool {
        let layers = self.loose || self.layer.eq_ignore_ascii_case(other.layer);
        let of = |t: &Thing| (t.look, t.loose, t.copy, t.mark);
        std::ptr::eq(self.r, other.r) && of(self) == of(other) && layers
    }

    fn is_words(&self) -> bool {
        self.copy.is_none()
            && matches!(self.r.kind(), "TEXT" | "MTEXT" | "ATTRIB" | "ATTDEF" | "MULTILEADER" | "MLEADER")
    }

    fn is_pattern(&self) -> bool {
        self.copy.is_none() && self.r.kind() == "HATCH" && self.r.int(70) & 1 == 0
    }

    /// Whether it may be read as arcs near its own curve, near enough at the size it is read at and no larger.
    fn is_free(&self) -> bool {
        let ours = || self.r.int(71) <= 3 && self.r.text(41).is_none();
        self.copy.is_none() && (self.r.kind() == "HATCH" || self.r.kind() == "SPLINE" && !ours())
    }

    /// Whether it is an outline of edges, whose ends are joined when they are near at the size it is read at.
    fn is_joined(&self) -> bool {
        let edges = || self.r.0.iter().any(|g| g.0 == 92 && g.1.parse::<u32>().is_ok_and(|kind| kind & 2 == 0));
        self.copy.is_none() && self.r.kind() == "HATCH" && edges()
    }
}

/// A block laid out once, in mm from its base, as the copies of one look have it.
pub(super) struct Kept<'a> {
    pub name: &'a str,
    /// How many times as large as the file has it.
    pub size: f64,
    pub things: Vec<Thing<'a>>,
    /// How far they are to be moved to lie in model space, taken off every coordinate.
    pub moved: Vec2,
    /// The blocks whose copies are in it.
    parts: Vec<usize>,
    unread: Keyed<String, usize>,
    changed: Keyed<String, usize>,
    /// What one copy draws, with all that is in it.
    total: usize,
    /// How many copies lie in one another in it.
    deep: usize,
    pattern: bool,
    free: bool,
    joined: bool,
    /// Whether it stays a block at all.
    stays: bool,
}

impl Kept<'_> {
    /// Whether a copy laid by `map` is what the file has there, `unit` mm being one of the file's.
    fn fits(&self, map: &Map, unit: f64) -> bool {
        let size = map.scale / (unit * self.size);
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9;
        let (same, upright) = (near(size, 1.0), near(map.x.x, 1.0) && near(map.y.y, 1.0));
        (1e-6..=1e6).contains(&size)
            && (!self.free || size <= 1.0 + 1e-9)
            && (!self.joined || same)
            && (!self.pattern || same && upright)
    }
}

/// The copies of a block that look the same: of one name, on one layer and with one look.
struct Alike<'a> {
    layer: &'a str,
    look: Look,
    kept: usize,
}

/// The copy whose things are laid out: what they take from it.
#[derive(Clone, Copy)]
struct Copy<'a> {
    map: Map,
    /// What layer 0 means in it, and a weight, a line type and a colour "by block".
    layer: &'a str,
    look: Look,
    /// A dimension's picture: its arrows are drawn as its lines are, and the points it was taken from never print.
    measure: bool,
    /// Whether layer 0 in it is that of the copies of a block that stays one.
    loose: bool,
}

pub(super) struct Layout<'a> {
    /// Each block's own record and what it holds.
    blocks: Keyed<String, &'a [Record<'a>]>,
    /// By their names in lower case, as the format has one name in any case.
    pub layers: Keyed<String, Layer>,
    types: Keyed<&'a str, Dash>,
    pub things: Vec<Thing<'a>>,
    pub unread: Keyed<String, usize>,
    pub changed: Keyed<String, usize>,
    /// Things and copies so far.
    seen: usize,
    /// The blocks being laid out, each in the one before.
    within: Vec<String>,
    /// Whether blocks stay blocks where they can.
    keep: bool,
    unit: f64,
    pub kept: Vec<Kept<'a>>,
    alike: Keyed<String, Vec<Alike<'a>>>,
    /// The blocks whose copies are among `things`.
    parts: Vec<usize>,
}

/// Block names are the same in capitals and small letters.
fn name(text: &str) -> String {
    text.to_ascii_uppercase()
}

impl<'a> Layout<'a> {
    pub fn new(
        blocks: &'a [Record<'a>],
        layers: Keyed<String, Layer>,
        types: Keyed<&'a str, Dash>,
        (unit, keep): (f64, bool),
    ) -> Self {
        let named = blocks.chunk_by(|_, next| next.kind() != "BLOCK").filter(|b| b[0].kind() == "BLOCK");
        let mut all = Keyed::new();
        all.extend(named.filter_map(|b| {
            let end = b.iter().position(|r| r.kind() == "ENDBLK").unwrap_or(b.len());
            Some((name(b[0].text(2)?), b.get(..end)?))
        }));
        Layout {
            blocks: all,
            layers,
            types,
            things: vec![],
            unread: Keyed::new(),
            changed: Keyed::new(),
            seen: 0,
            within: vec![],
            keep,
            unit,
            kept: vec![],
            alike: Keyed::new(),
            parts: vec![],
        }
    }

    /// Lays out the model's own things.
    pub fn model(&mut self, entities: &'a [Record<'a>]) -> Result<(), Unread> {
        let map = Map::of(self.unit);
        self.lay(entities, Copy { map, layer: "0", look: Look::default(), measure: false, loose: false })?;
        // What is not read in a block, or changed, is told once, however many copies it has.
        let (mut next, mut told) = (std::mem::take(&mut self.parts), vec![false; self.kept.len()]);
        while let Some(at) = next.pop() {
            if std::mem::replace(&mut told[at], true) {
                continue;
            }
            let kept = &self.kept[at];
            next.extend(&kept.parts);
            for (all, more) in [(&mut self.unread, &kept.unread), (&mut self.changed, &kept.changed)] {
                for (what, n) in more.iter() {
                    *all.get_or_insert_with(what, || (what.clone(), 0)) += n;
                }
            }
        }
        Ok(())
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
            let taken = r.kind() == "POINT" && on.measure;
            if r.kind() == "SEQEND" || r.kind() == "VIEWPORT" && r.int(69) == 1 || blank || taken {
                continue;
            }
            self.one_more()?;
            self.thing(r, parts, on)?;
        }
        Ok(())
    }

    fn one_more(&mut self) -> Result<(), Unread> {
        self.seen = self.seen.saturating_add(1);
        if self.seen > MOST { Err(Unread::TooMuch) } else { Ok(()) }
    }

    fn thing(&mut self, r: &'a Record<'a>, parts: Vec<&'a Record<'a>>, on: Copy<'a>) -> Result<(), Unread> {
        let own = r.text(8).map(str::trim).filter(|l| !matches!(*l, "" | "0"));
        let (layer, loose) = (own.unwrap_or(on.layer), own.is_none() && on.loose);
        let Layer { frozen, off, look, .. } = self.layers.get(&layer.to_ascii_lowercase()).copied().unwrap_or_default();
        let weight = match weight(r) {
            Weight::Layer => look.weight,
            Weight::Block => on.look.weight,
            Weight::Is(own) => own,
        };
        let dash = match r.text(6) {
            None => look.dash,
            Some(t) if t.eq_ignore_ascii_case("BYLAYER") => look.dash,
            Some(t) if t.eq_ignore_ascii_case("BYBLOCK") => on.look.dash,
            Some(t) => self.types.get(t).copied().unwrap_or_default(),
        };
        let colour = match said(r) {
            Said::Layer => look.colour,
            Said::Block => on.look.colour,
            Said::Is(own) => own,
        };
        let look = Look { weight, dash, colour };
        let copy = r.kind() == "INSERT";
        let why = if r.int(67) == 1 {
            " on the paper"
        } else if frozen || off && !copy || r.int(60) == 1 {
            // A copy on a layer that is only off still shows what lies on others.
            " on a hidden layer"
        } else if matches!(r.kind(), "ATTRIB" | "ATTDEF") && r.int(70) & 1 != 0 {
            " that is hidden"
        } else if copy || r.kind() == "DIMENSION" {
            for words in parts {
                self.one_more()?;
                self.thing(words, Vec::new(), on)?;
            }
            let on = Copy { map: on.map, layer, look, measure: on.measure || !copy, loose };
            match if copy { self.insert(r, on) } else { self.dimension(r, on) }? {
                Ok(()) => return Ok(()),
                Err(why) => why,
            }
        } else {
            let mark = on.measure || matches!(r.kind(), "LEADER" | "MULTILEADER" | "MLEADER");
            self.things.push(Thing { r, parts, map: on.map, layer, look, mark, loose, copy: None });
            return Ok(());
        };
        count(&mut self.unread, r, why);
        Ok(())
    }

    /// The block that `r` names, and how the plane it lies in lies in the model.
    fn named(&self, r: &Record, map: Map) -> Result<(String, &'a [Record<'a>], Map), Why> {
        let name = r.text(2).map(name).ok_or(DAMAGED)?;
        let &block = self.blocks.get(&name).ok_or(" whose block is missing")?;
        if block[0].int(70) & (4 | 8) != 0 {
            return Err(" of another file");
        }
        if self.within.contains(&name) || self.within.len() == DEEPEST {
            return Err(" of a block in itself");
        }
        Ok((name, block, map.over(r.mirrored()?)))
    }

    /// Lays out a dimension's picture, which lies where it was drawn unless the dimension was copied.
    fn dimension(&mut self, r: &'a Record<'a>, on: Copy<'a>) -> Result<Result<(), Why>, Unread> {
        let (name, block, map) = match self.named(r, on.map) {
            Ok(found) => found,
            Err(why) => return Ok(Err(why)),
        };
        let map = map.copy(Point2::ORIGIN, r.at(12).unwrap_or(Point2::ORIGIN), (1.0, 1.0), Vec2::new(1.0, 0.0));
        self.within.push(name);
        self.lay(&block[1..], Copy { map, ..on })?;
        self.within.pop();
        count(&mut self.changed, r, " as its lines and number, which no longer follow what it measures");
        Ok(Ok(()))
    }

    /// Lays out a block's things once for each of its copies.
    fn insert(&mut self, r: &'a Record<'a>, on: Copy<'a>) -> Result<Result<(), Why>, Unread> {
        let (name, block, map) = match self.named(r, on.map) {
            Ok(found) => found,
            Err(why) => return Ok(Err(why)),
        };
        let [sx, sy] = [41, 42].map(|code| r.real(code).unwrap_or(1.0));
        let Some(at) = r.at(10).filter(|_| sx != 0.0 && sy != 0.0) else { return Ok(Err(DAMAGED)) };
        let base = block[0].at(10).unwrap_or(Point2::ORIGIN);
        let along = turned(r.real(50).unwrap_or(0.0));
        let [across, up] = [44, 45].map(|code| r.real(code).unwrap_or(0.0));
        let one = map.copy(base, at, (sx, sy), along);
        let kept = if self.keep && !on.measure && one.even { self.keep(&name, block, &on, &one)? } else { None };
        self.parts.extend(kept);
        self.within.push(name);
        // The rows and columns turn with the copy and are not scaled by it.
        for row in 0..r.int(71).max(1) {
            for column in 0..r.int(70).max(1) {
                self.one_more()?;
                let (x, y) = (column as f64 * across, row as f64 * up);
                let step = Vec2::new(along.x * x - along.y * y, along.y * x + along.x * y);
                let map = map.copy(base, at + step, (sx, sy), along);
                let Some(k) = kept else {
                    self.lay(&block[1..], Copy { map, ..on })?;
                    continue;
                };
                // As many as if each were laid out: a drawing paints them all.
                self.seen = self.seen.saturating_add(self.kept[k].total);
                if !self.kept[k].things.is_empty() {
                    let scale = map.scale / (self.unit * self.kept[k].size);
                    let map = Map { to: map.point(base) - Point2::ORIGIN, scale, ..map };
                    let Copy { layer, look, loose, .. } = on;
                    self.things.push(Thing { r, parts: vec![], map, layer, look, mark: false, loose, copy: kept });
                }
            }
        }
        self.within.pop();
        Ok(Ok(()))
    }

    /// The block of that name for a copy that has the look of `on` and is laid by `map`: at its own size where that will do,
    /// else at the copy's. `None` when such a copy is laid out thing by thing.
    fn keep(&mut self, name: &str, block: &'a [Record<'a>], on: &Copy<'a>, map: &Map) -> Result<Option<usize>, Unread> {
        for size in [1.0, map.scale / self.unit] {
            let alike = |a: &&Alike| a.layer.eq_ignore_ascii_case(on.layer) && a.look == on.look;
            let of = |a: &Alike| a.kept;
            let mut there = self.alike.get(name).into_iter().flatten().filter(alike).map(of);
            let kept = match there.find(|&k| self.kept[k].fits(map, self.unit) || self.kept[k].size == size) {
                Some(kept) => kept,
                None => self.once(name, block, on, size)?,
            };
            if !self.kept[kept].stays {
                break;
            }
            if self.kept[kept].fits(map, self.unit) {
                return Ok(Some(kept));
            }
        }
        Ok(None)
    }

    /// Lays a block out, `size` times as large as the file has it, for the copies that look like `on`.
    fn once(&mut self, name: &str, block: &'a [Record<'a>], on: &Copy<'a>, size: f64) -> Result<usize, Unread> {
        let things = std::mem::take(&mut self.things);
        let parts = std::mem::take(&mut self.parts);
        let told = [&mut self.unread, &mut self.changed].map(std::mem::take);
        let base = block[0].at(10).unwrap_or(Point2::ORIGIN);
        let map = Map::of(self.unit * size).copy(base, Point2::ORIGIN, (1.0, 1.0), Vec2::new(1.0, 0.0));
        self.within.push(name.to_owned());
        self.lay(&block[1..], Copy { map, measure: false, loose: true, ..*on })?;
        self.within.pop();
        let things = std::mem::replace(&mut self.things, things);
        let parts = std::mem::replace(&mut self.parts, parts);
        let [unread, changed] = told;
        let unread = std::mem::replace(&mut self.unread, unread);
        let changed = std::mem::replace(&mut self.changed, changed);

        let all = self.alike.get_or_insert_with(name, || (name.to_owned(), Vec::new()));
        let same = |k: usize| {
            let there = &self.kept[k].things;
            self.kept[k].size == size
                && there.len() == things.len()
                && there.iter().zip(&things).all(|(a, b)| a.same(b))
        };
        let there = all.iter().map(|a| a.kept).find(|&k| same(k));
        let kept = there.unwrap_or(self.kept.len());
        all.push(Alike { layer: on.layer, look: on.look, kept });
        if there.is_none() {
            let of = |t: &Thing| t.copy.map(|k| &self.kept[k]);
            let total = things.iter().map(|t| 1 + of(t).map_or(0, |k| k.total)).fold(0, usize::saturating_add);
            let deep = things.iter().filter_map(of).map(|k| k.deep + 1).max().unwrap_or(0);
            let pattern = things.iter().any(|t| t.is_pattern() || of(t).is_some_and(|k| k.pattern));
            let free = things.iter().any(|t| t.is_free() || of(t).is_some_and(|k| k.free));
            let joined = things.iter().any(|t| t.is_joined() || of(t).is_some_and(|k| k.joined));
            let stays = !things.iter().any(Thing::is_words) && total < placed::MOST && deep + 3 < placed::DEEPEST;
            let name = block[0].text(2).unwrap_or_default();
            let moved = super::away(&things, &self.kept);
            self.kept.push(Kept {
                name,
                size,
                things,
                moved,
                parts,
                unread,
                changed,
                total,
                deep,
                pattern,
                free,
                joined,
                stays,
            });
        }
        Ok(kept)
    }
}
