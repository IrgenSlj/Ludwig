//! Strokes that lie on one paper one after the other, and their paint, kept in step while a hand draws.
//!
//! The paint follows from the strokes alone: shown in steps or all at once, it is the same to the bit. What was shown last is where the
//! next begins, so a stroke that grows costs only its new end, and one that is taken back only the tiles it lay on. A change further back, and
//! a second one taken back, work all of it out again.

use crate::grain::{Grain, Heights};
use crate::light::Light;
use crate::spare::Spare;
use crate::stick::{Line, Stick, Touch};
use crate::surface::{Surface, Tile};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// One stroke: what it is drawn with, and where it touches the paper, in one way or, where it left the paper, in more.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub stick: Stick,
    pub ways: Vec<Vec<Touch>>,
    /// Where tape lay as it was drawn.
    pub spares: Vec<Spare>,
}

/// The place of a tile.
pub type At = (i32, i32);

/// The paint of a run of strokes on a paper of one grain.
pub struct Run {
    paper: Heights,
    marks: Vec<Mark>,
    surface: Surface,
    /// The tiles under the last mark as they were before it, none where there was no tile. Nothing is known of the mark that is last
    /// once the one after it was taken back.
    before: Option<BTreeMap<At, Option<Tile>>>,
    /// The last mark's stick where it is now, while it has one way.
    line: Option<Line>,
}

impl Run {
    pub fn new(grain: Grain) -> Self {
        Self { paper: Heights::new(grain), marks: Vec::new(), surface: Surface::default(), before: None, line: None }
    }

    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn surface(&self) -> &Surface {
        &self.surface
    }

    /// Has the light come from elsewhere. The tiles whose picture is another then: all of them, or none if it came from there.
    pub fn lit(&mut self, light: Light) -> Vec<At> {
        if self.surface.light == light {
            return Vec::new();
        }
        self.surface.light = light;
        self.surface.places().collect()
    }

    /// Shows the first `keep` of the marks it has, and then `new` ones. The tiles whose picture may have changed.
    pub fn show(&mut self, keep: usize, new: &[Mark]) -> BTreeSet<At> {
        let same = self.marks.iter().skip(keep).zip(new).take_while(|(a, b)| a == b).count();
        let (keep, new) = (keep.min(self.marks.len()) + same, &new[same..]);
        let mut changed = BTreeSet::new();
        let grown = match new {
            [one] if keep + 1 == self.marks.len() => self.grow(one, &mut changed),
            _ => false,
        };
        if !grown {
            self.back(keep, &mut changed);
            new.iter().for_each(|mark| self.lay(mark, &mut changed));
        }
        // A tile's light looks one cell into those around it.
        let around = |&(i, j): &At| [(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)];
        let beside: Vec<At> = changed.iter().flat_map(around).filter(|at| self.surface.has(*at)).collect();
        changed.extend(beside);
        changed
    }

    /// Goes on with the last mark where `to` is the same mark and more.
    fn grow(&mut self, to: &Mark, changed: &mut BTreeSet<At>) -> bool {
        let (Some(last), Some(mut line)) = (self.marks.last_mut(), self.line.clone()) else { return false };
        let ([was], [way]) = (&last.ways[..], &to.ways[..]) else { return false };
        if last.stick != to.stick || !way.starts_with(was) || !line.keeps_off(&to.spares, was) {
            return false;
        }
        let Self { paper, surface, .. } = self;
        for touch in &way[was.len()..] {
            surface.go(&mut line, touch, &|x, y| paper.at(x, y));
        }
        *last = to.clone();
        self.line = Some(line);
        self.keep_before(changed);
        true
    }

    /// Back to the first `keep` marks.
    fn back(&mut self, keep: usize, changed: &mut BTreeSet<At>) {
        if keep >= self.marks.len() {
            return;
        }
        self.line = None;
        let before = self.before.take();
        if let Some(before) = before.filter(|_| keep + 1 == self.marks.len()) {
            self.marks.pop();
            for (at, tile) in before {
                self.surface.put(at, tile);
                changed.insert(at);
            }
            return;
        }
        changed.extend(self.surface.places());
        self.surface.clear();
        let mut kept = std::mem::take(&mut self.marks);
        kept.truncate(keep);
        kept.iter().for_each(|mark| self.lay(mark, changed));
    }

    fn lay(&mut self, mark: &Mark, changed: &mut BTreeSet<At>) {
        self.before = Some(BTreeMap::new());
        self.line = None;
        let spares: Rc<[Spare]> = mark.spares.as_slice().into();
        for way in &mark.ways {
            let Some((first, rest)) = way.split_first() else { continue };
            let (paper, surface) = (&self.paper, &mut self.surface);
            let tooth = |x: i32, y: i32| paper.at(x, y);
            let mut line = surface.set(&mark.stick, &spares, first, &tooth);
            rest.iter().for_each(|touch| surface.go(&mut line, touch, &tooth));
            self.line = Some(line);
        }
        if mark.ways.len() != 1 {
            self.line = None;
        }
        self.marks.push(mark.clone());
        self.keep_before(changed);
    }

    /// What the surface says it touched since it was asked last.
    fn keep_before(&mut self, changed: &mut BTreeSet<At>) {
        for (at, tile) in self.surface.touched() {
            changed.insert(at);
            self.before.get_or_insert_default().entry(at).or_insert(tile);
        }
    }
}
