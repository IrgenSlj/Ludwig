//! What a drawing of one's own hides for itself (V555): layers, and solids at their places. It begins as the model looks. Once that hides or
//! shows something else, the drawing keeps what it hid until then in a list of its own and is `apart`, so neither reaches the other.

use super::{Mark, Off};
use crate::across;
use crate::edit::Edit;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::layer::{Layer, LayerId};
use crate::model::{Book, Item, Sheet, SheetHead, SheetKind};
use crate::part::PartId;
use crate::places::PlaceId;
use crate::section;

/// The mark that a drawing has of a solid at one of its places.
#[derive(Clone, Debug, PartialEq)]
pub struct Marked {
    pub part: PartId,
    pub place: PlaceId,
    pub mark: Mark,
}

/// What one drawing hides of what would show. By default nothing of its own, as in 3D: what is hidden in the model, and no more.
#[derive(Clone, Copy, Debug, Default)]
pub struct LeftOut<'a> {
    pub layers: &'a [LayerId],
    pub solids: &'a [Marked],
    /// What the model hides is no matter here.
    pub apart: bool,
}

impl LeftOut<'_> {
    /// Whether what lies on the layer is out of sight. The layers of a sketch are its own, so they say it themselves.
    pub fn layer(self, layer: &Layer) -> bool {
        layer.def.hidden && !(self.apart && layer.def.of.is_none()) || layer.is_in(self.layers)
    }

    /// Whether a solid is at this place, by the drawing's own mark.
    pub fn solid(self, part: &str, place: PlaceId) -> bool {
        self.solids.iter().any(|m| m.mark.off.hidden && m.place == place && m.part.0 == part)
    }

    /// Whether an item is, as the line of such a solid.
    pub(crate) fn line(self, item: &Item) -> bool {
        !self.solids.is_empty() && section::solid(item).is_some_and(|(part, place)| self.solid(&part.0, place))
    }
}

impl SheetHead {
    pub fn left_out(&self) -> LeftOut<'_> {
        LeftOut { layers: &self.without, solids: &self.solids, apart: self.apart }
    }

    /// Hides what `other` does, and by the same lists.
    pub(crate) fn hides_as(&mut self, other: &Self) {
        (self.without, self.was) = (other.without.clone(), other.was.clone());
        (self.solids, self.apart) = (other.solids.clone(), other.apart);
    }
}

/// Whether a drawing keeps what it hides to itself: each but the views of the model, and a sketch, which has layers of its own.
pub fn is_own(sheet: &Sheet) -> bool {
    sheet.head.kind != SheetKind::Trace && !across::in_model(sheet)
}

impl Book {
    /// The layers that are hidden on a drawing of one's own, as its own list would have them.
    pub(crate) fn layers_out(&self, head: &SheetHead) -> Vec<LayerId> {
        let mut out = head.without.clone();
        if !head.apart {
            let hidden = self.live_layers().filter(|l| l.def.hidden && !l.is_in(&head.without));
            out.extend(hidden.map(Layer::id));
        }
        out
    }

    /// The same of its solids, each with its mark there: only what is filled from the solids shows any.
    pub(crate) fn solids_out(&self, head: &SheetHead) -> Vec<Marked> {
        if head.apart || head.shows.is_none() {
            return head.solids.clone();
        }
        let off = Off { hidden: true, ..Off::default() };
        let parts = self.parts.iter().filter(|p| !p.meta.deleted);
        let places = parts.flat_map(|p| p.def.places.iter().map(move |at| (p, at)));
        let hidden = places.filter(|(_, at)| at.mark.off.hidden);
        hidden.map(|(p, at)| Marked { part: p.id(), place: at.id, mark: Mark { off, was: Vec::new() } }).collect()
    }

    /// The drawings that `edit` would reach if they did not keep what they hide to themselves: it has the model hide or show something, and
    /// they are not yet apart.
    pub(crate) fn apart_by<'a>(&'a self, edit: &Edit) -> impl Iterator<Item = &'a Sheet> + use<'a> {
        let differs = match edit {
            Edit::SetLayer { id, def } => {
                self.layer(id).is_some_and(|was| was.def.of.is_none() && was.def.hidden != def.hidden)
            }
            Edit::MarkPart { id, marks } => self.part(id).is_some_and(|part| {
                let was = |at| part.def.places.find(at).map(|place| place.mark.off.hidden);
                marks.iter().any(|(at, mark)| was(*at).is_some_and(|was| was != mark.off.hidden))
            }),
            _ => false,
        };
        self.sheets.iter().filter(move |s| differs && !s.head.apart && !s.head.meta.deleted && is_own(s))
    }
}

/// `{"part": "p1", "place": 3, "hidden": true}`.
impl ToJson for Marked {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("part", &self.part.0).field("place", &self.place);
        self.mark.fields(&mut o);
    }
}

impl FromJson for Marked {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { part: PartId(f.req("part")?), place: f.req("place")?, mark: Mark::of(&f)? })
    }
}
