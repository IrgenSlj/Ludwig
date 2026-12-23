//! Parts: solids as the book keeps them. A part names a closed path of a figure as its outline, other paths of it as
//! holes, a depth, and where it stands. It is plain input: the book stores it, checks that it can be read and never
//! works out its shape; an engine does, from the same paths the drawings show.

use crate::edit::EditError;
use crate::frame::Frame;
use crate::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value};
use crate::model::{Body, Book, Item, ItemId, Meta, Sheet, SheetId};
use crate::placed;
use crate::section;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartId(pub String);

/// What a part is made of, and where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub name: String,
    /// The figure its paths lie on.
    pub of: SheetId,
    pub outline: ItemId,
    pub holes: Vec<ItemId>,
    /// How far it goes from the figure's plane, on the side the figure is seen from, in model mm.
    pub depth: f64,
    /// Each occurrence: the plane in the world that the figure's own plane lies on there. Always [`Frame::Plane`].
    pub places: Vec<Frame>,
}

/// A part, versioned as a sheet or an item is.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub meta: Meta,
    pub def: Definition,
}

impl Part {
    pub fn id(&self) -> PartId {
        PartId(self.meta.id.clone())
    }
}

impl Definition {
    /// The outline, then the holes.
    pub fn paths(&self) -> impl Iterator<Item = &ItemId> {
        std::iter::once(&self.outline).chain(&self.holes)
    }

    /// Whether the book can take it as it is now. Later edits may still open or delete a path it names: the part then
    /// stays as written, and the engine says why it has no shape.
    pub(crate) fn check(&self, book: &Book) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        if self.name.trim().is_empty() {
            return bad("a part needs a name");
        }
        if !(self.depth.is_finite() && self.depth > 0.0) {
            return bad("a part's depth must be positive");
        }
        if !self.places.iter().all(|f| matches!(f, Frame::Plane { .. }) && f.check().is_ok()) {
            return bad("a part stands on planes with a finite origin and unit, square axes");
        }
        let figure = book.sheet(&self.of).filter(|s| !s.head.meta.deleted);
        let figure = figure.ok_or_else(|| EditError::NoSheet(self.of.clone()))?;
        if !placed::is_figure(figure) {
            return bad("a part is made from a sheet on a plane, drawn in model mm");
        }
        for (i, id) in self.paths().enumerate() {
            closed(figure, id)?;
            if self.paths().take(i).any(|before| before == id) {
                return bad("a part's outline and holes are different paths");
            }
        }
        Ok(())
    }
}

impl Book {
    /// The least of the book its parts are made from and cut by: the parts, of their figures only the paths they name, and
    /// the sections without their lines.
    /// The kept views go with them, to be looked from.
    /// Following it gives the same solids as following the whole book, however much ink that holds.
    pub fn of_parts(&self) -> Book {
        let parts: Vec<Part> = self.parts.iter().filter(|p| !p.meta.deleted).cloned().collect();
        let named = |of: &SheetId, item: &Item| {
            let mut paths = parts.iter().filter(|p| p.def.of == *of).flat_map(|p| p.def.paths());
            paths.any(|id| id.0 == item.meta.id)
        };
        let least = |sheet: &Sheet| {
            let of = sheet.id();
            let used = parts.iter().any(|p| p.def.of == of);
            let items = || sheet.live().filter(|i| named(&of, i)).cloned().collect();
            // A section is cut by its sheet's plane, whatever is drawn on it.
            ((used || section::is_section(sheet)) && !sheet.head.meta.deleted)
                .then(|| Sheet { head: sheet.head.clone(), items: items() })
        };
        let sheets = self.sheets.iter().filter_map(least).collect();
        Book {
            format: self.format.clone(),
            project: self.project.clone(),
            sheets,
            parts,
            layers: Vec::new(),
            prints: Vec::new(),
            eyes: self.live_eyes().cloned().collect(),
        }
    }
}

fn closed<'a>(figure: &'a Sheet, id: &ItemId) -> Result<&'a Item, EditError> {
    let item = figure.item(id).filter(|i| !i.meta.deleted).ok_or_else(|| EditError::NoItem(id.clone()))?;
    match &item.body {
        Body::Path(p) if p.path.closed() => Ok(item),
        _ => Err(EditError::Invalid("a part's outline and holes are closed drafted paths")),
    }
}

impl ToJson for Part {
    fn write(&self, out: &mut Out) {
        self.def.fields(out.obj().field("meta", &self.meta));
    }
}

impl Definition {
    /// Writes its fields into a record that also says which part it is.
    pub fn fields(&self, o: &mut Obj) {
        let d = self;
        o.field("name", &d.name)
            .field("of", &d.of.0)
            .field("outline", &d.outline.0)
            .field_if(!d.holes.is_empty(), "holes", &d.holes.iter().map(|h| &h.0).collect::<Vec<_>>())
            .field("depth", &d.depth)
            .field("places", &d.places);
    }
}

impl FromJson for Part {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let def = Definition {
            name: f.req("name")?,
            of: SheetId(f.req("of")?),
            outline: ItemId(f.req("outline")?),
            holes: f.or("holes", Vec::new())?.into_iter().map(ItemId).collect(),
            depth: f.req("depth")?,
            places: f.req("places")?,
        };
        Ok(Self { meta: f.req("meta")?, def })
    }
}
