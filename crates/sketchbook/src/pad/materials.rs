//! The window of the materials (4.6): what the project has, how many solids are of each, and what the library has beside it. A tap
//! gives one to the solids that are picked, by the row `describe`; with none picked it lights those that are of it.

use super::Pad;
use super::command::PadError;
use super::gather::Solid;
use ludwig_book::json::{Obj, Out, ToJson};
use ludwig_book::matter::{MadeOf, Stock};
use ludwig_book::pen::Colour;
use ludwig_material::look::{Known, LIBRARY, Look};
use ludwig_ops::modes::Mode;

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialsView {
    own: Vec<OneView>,
    /// What the project has not taken from it yet.
    library: Vec<&'static Known>,
}

/// A material of the project, or a kind that solids are of with no more said.
#[derive(Clone, Debug, PartialEq)]
struct OneView {
    /// What a call names it by.
    id: String,
    name: String,
    kind: &'static str,
    look: Look,
    solids: usize,
    /// It is the project's own, so its look can change.
    own: bool,
    /// Nothing is of it, so it can go.
    free: bool,
    /// All that is picked is of it.
    held: bool,
}

fn solids(stock: &Stock) -> impl Iterator<Item = Solid> {
    stock.solids.iter().map(|(part, place)| Solid { part: part.clone(), place: Some(place.0) })
}

impl Pad {
    /// Opens or shuts the window; a sketch has none.
    pub(super) fn show_materials(&mut self) -> Result<(), PadError> {
        self.materials = !self.materials && self.mode != Mode::Sketch;
        self.lit_material = None;
        self.changed.chrome = true;
        Ok(())
    }

    /// Lights the solids that are of it, or none.
    pub(super) fn light_of(&mut self, id: Option<&str>) {
        self.lit_material = id.map(str::to_owned);
        self.changed.chrome = true;
    }

    /// The solids of the lit material as the book has them now: one that is given it later lights up too.
    pub(super) fn solids_of_lit(&self) -> Option<Vec<Solid>> {
        let id = self.lit_material.as_ref()?;
        Some(self.book.stock().iter().filter(|s| s.of.id() == id).flat_map(solids).collect())
    }

    pub(super) fn materials_view(&self) -> Option<MaterialsView> {
        if !self.materials || self.mode == Mode::Sketch {
            return None;
        }
        let lit = self.lit();
        let one = |stock: Stock| {
            let there = |s: &Solid| {
                stock.solids.iter().any(|(part, place)| s.part == *part && s.place.is_none_or(|p| p == place.0))
            };
            let own = matches!(stock.of, MadeOf::Own(_));
            Some(OneView {
                id: stock.of.id().to_owned(),
                name: stock.of.called(&self.book)?.to_owned(),
                kind: stock.of.kind(&self.book)?.name(),
                look: stock.of.look(&self.book)?,
                solids: stock.solids.len(),
                own,
                free: own && !stock.used,
                held: !lit.is_empty() && lit.iter().all(there),
            })
        };
        let own = self.book.stock().into_iter().filter_map(one).collect();
        let library = LIBRARY.iter().filter(|k| self.book.matter_named(k.name, None).is_none()).collect();
        Some(MaterialsView { own, library })
    }
}

/// What the window paints its picture by.
fn shown(look: &Look, o: &mut Obj) {
    o.field("colour", &Colour(look.colour)).field("clear", &look.clear);
    o.field("gloss", &look.gloss).field("metal", &look.metal);
}

impl ToJson for OneView {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("id", &self.id).field("name", &self.name).field("kind", &self.kind);
        shown(&self.look, &mut o);
        o.field("solids", &self.solids).field("own", &self.own).field("free", &self.free).field("held", &self.held);
    }
}

/// One of the library, as the window lists it.
struct Offer(&'static Known);

impl ToJson for Offer {
    fn write(&self, out: &mut Out) {
        let Known { name, look, .. } = self.0;
        let mut o = out.obj();
        o.field("name", name);
        shown(look, &mut o);
    }
}

impl ToJson for MaterialsView {
    fn write(&self, out: &mut Out) {
        let library: Vec<Offer> = self.library.iter().map(|k| Offer(k)).collect();
        out.obj().field("own", &self.own).field("library", &library);
    }
}
