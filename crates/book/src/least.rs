//! The least of a book that its solids are made from and cut by, and how one tells without writing it out that it is still the same.

use crate::eye::Eye;
use crate::layer::Layer;
use crate::model::{Book, Item, Meta, Sheet};
use crate::part::Part;
use crate::section;
use std::collections::{HashMap, HashSet};

pub mod travel;

/// What [`Book::of_parts`] holds of the book, found and not copied yet.
struct Least<'a> {
    parts: Vec<&'a Part>,
    sheets: Vec<Of<'a>>,
    eyes: Vec<&'a Eye>,
}

/// A figure or a view, and the lines of it that are named.
struct Of<'a> {
    sheet: &'a Sheet,
    items: Vec<&'a Item>,
    /// It no longer moves with the solids, by what else is on it: that is left out, so it is said here.
    settled: bool,
}

/// Which book the solids were made from: two are equal where [`Book::of_parts`] gives the same. Each change of a record makes a new version or nonce
/// of it, so those are enough.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MadeFrom(Vec<u8>);

impl MadeFrom {
    /// For another module, to compare.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    fn say(&mut self, word: &str) {
        self.0.extend_from_slice(word.as_bytes());
        self.0.push(0);
    }

    fn tell(&mut self, meta: &Meta) {
        self.say(&meta.id);
        self.0.extend_from_slice(&meta.version.to_le_bytes());
        self.0.extend_from_slice(&meta.nonce.to_le_bytes());
    }

    /// A list, and where it ends.
    fn all<'a>(&mut self, metas: impl Iterator<Item = &'a Meta>) {
        metas.for_each(|meta| self.tell(meta));
        self.0.push(1);
    }
}

impl Book {
    /// The least of the book its parts are made from and cut by: the parts, of their figures only the paths they name, and
    /// the sections without their lines.
    /// The kept views go with them, to be looked from, and the layers and levels, which a part's colour may go by.
    /// Following it gives the same solids as following the whole book, however much ink that holds.
    pub fn of_parts(&self) -> Book {
        self.copied(self.least())
    }

    /// A book of these alone.
    fn copied(&self, Least { parts, sheets, eyes }: Least) -> Book {
        let copied = |of: Of| {
            let mut least = Sheet { head: of.sheet.head.clone(), items: of.items.into_iter().cloned().collect() };
            if of.settled {
                section::settle(&mut least);
            }
            least
        };
        Book {
            format: self.format.clone(),
            project: self.project.clone(),
            strokes: self.strokes,
            sheets: sheets.into_iter().map(copied).collect(),
            parts: parts.into_iter().cloned().collect(),
            part_types: self.part_types.clone(),
            materials: self.materials.clone(),
            layers: self.layers_of_parts().cloned().collect(),
            prints: Vec::new(),
            eyes: eyes.into_iter().cloned().collect(),
            levels: self.levels.clone(),
            line_types: Vec::new(),
            grids: self.grids.clone(),
            recipes: Vec::new(),
            uses: Vec::new(),
        }
    }

    /// Which book its solids are made from.
    pub fn made_from(&self) -> MadeFrom {
        let Least { parts, sheets, eyes } = self.least();
        let mut of = MadeFrom::default();
        of.say(&self.format);
        of.say(&self.project);
        of.all(parts.iter().map(|p| &p.meta));
        for Of { sheet, items, settled } in &sheets {
            of.0.push(u8::from(*settled) + 2);
            of.tell(&sheet.head.meta);
            of.all(items.iter().map(|i| &i.meta));
        }
        of.all(eyes.iter().map(|e| &e.meta));
        of.all(self.part_types.iter().map(|t| &t.meta));
        of.all(self.materials.iter().map(|m| &m.meta));
        of.all(self.layers_of_parts().map(|l| &l.meta));
        of.all(self.levels.iter().map(|l| &l.meta));
        of.all(self.grids.iter().map(|g| &g.meta));
        of
    }

    /// The layers that a part can lie on: not those of a sketch, as the one its background has, which comes each time the sketch is left.
    fn layers_of_parts(&self) -> impl Iterator<Item = &Layer> {
        self.layers.iter().filter(|layer| layer.def.of.is_none())
    }

    fn least<'a>(&'a self) -> Least<'a> {
        let parts: Vec<&Part> = self.parts.iter().filter(|p| !p.meta.deleted).collect();
        let eyes: Vec<&Eye> = self.live_eyes().collect();
        // A path may be named by many parts. Look it up by figure, but keep the book's order on the wire.
        let mut paths: HashMap<&str, HashSet<&str>> = HashMap::new();
        for part in &parts {
            paths.entry(&part.def.of.0).or_default().extend(part.def.drawn().map(|id| id.0.as_str()));
        }
        for (on, line) in eyes.iter().filter_map(|e| e.def.walk.as_ref()?.by.line()) {
            paths.entry(&on.0).or_default().insert(&line.0);
        }
        let of = |sheet: &'a Sheet| {
            let Sheet { head, .. } = sheet;
            let named = paths.get(head.meta.id.as_str());
            if head.meta.deleted || (named.is_none() && !section::follows(sheet)) {
                return None;
            }
            // A view needs its plane even when none of its lines are used.
            let items =
                named.map_or_else(Vec::new, |ids| sheet.live().filter(|i| ids.contains(i.meta.id.as_str())).collect());
            // If it stays where it is, its own plane is its zero.
            let settled = head.stands.is_some() && section::standing(self, sheet).is_none();
            Some(Of { sheet, items, settled })
        };
        let sheets = self.sheets.iter().filter_map(of).collect();
        Least { parts, sheets, eyes }
    }
}
