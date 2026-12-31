//! What of its look a grid has of its own (G6): what it does not say is its layer's.

use super::shown::LAYER;
use crate::json::{Error, Fields, Obj};
use crate::layer::LayerDef;
use crate::model::Book;
use crate::pen::{Colour, Dash};
use crate::refused::EditError;

/// How high a name is lettered where the grid does not say, in mm on paper.
pub const HEIGHT: f64 = 3.5;
/// How far a line runs past the last one it crosses, at the end with its name, where the grid does not say, in mm on paper. At its
/// plain end it is half.
pub const PAST: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// How wide its lines are, in hundredths of a mm.
    pub weight: Option<u32>,
    /// Of its lines alone: the circles round the names are solid.
    pub dash: Option<Dash>,
    /// `Some(None)` is the medium's own.
    pub colour: Option<Option<Colour>>,
    /// How high the names are, in mm on paper.
    pub names: Option<f64>,
    /// How far its lines run past the last one they cross, in mm on paper.
    pub past: Option<f64>,
}

impl Look {
    /// This look with the lines of `def`: its own is what `layer` does not have.
    pub fn with(self, def: &LayerDef, layer: &LayerDef) -> Self {
        Self {
            weight: (def.weight != layer.weight).then_some(def.weight),
            dash: (def.dash != layer.dash).then_some(def.dash),
            colour: (def.colour != layer.colour).then_some(def.colour),
            names: self.names,
            past: self.past,
        }
    }

    /// The layer as the grid is drawn on it.
    pub fn onto(self, layer: LayerDef) -> LayerDef {
        LayerDef {
            weight: self.weight.unwrap_or(layer.weight),
            dash: self.dash.unwrap_or(layer.dash),
            colour: self.colour.unwrap_or(layer.colour),
            ..layer
        }
    }

    pub(super) fn check(&self) -> Result<(), EditError> {
        if self.weight.is_some_and(|w| !(1..=LayerDef::HEAVIEST).contains(&w)) {
            return Err(EditError::Invalid("a grid's line weight is from 0.01 to 2.11 mm"));
        }
        if self.names.is_some_and(|h| !(1.0..=50.0).contains(&h)) {
            return Err(EditError::Invalid("the names of a grid are 1 to 50 mm high on paper"));
        }
        if self.past.is_some_and(|p| !(0.0..=500.0).contains(&p)) {
            return Err(EditError::Invalid("a grid's lines run 0 to 500 mm on paper past the last one they cross"));
        }
        Ok(())
    }

    /// Its fields as a book and a program's question write them.
    pub(crate) fn fields(&self, o: &mut Obj<'_>) {
        o.field_if(self.weight.is_some(), "weight", &self.weight).field_if(self.dash.is_some(), "dash", &self.dash);
        if let Some(colour) = self.colour {
            o.field("colour", &colour.map_or_else(|| "medium".to_owned(), |c| c.to_string()));
        }
        o.field_if(self.names.is_some(), "name_height", &self.names).field_if(
            self.past.is_some(),
            "run_past",
            &self.past,
        );
    }

    pub(super) fn read(f: &Fields) -> Result<Self, Error> {
        let colour = match f.opt::<String>("colour")?.as_deref() {
            None => None,
            Some("medium") => Some(None),
            Some(c) => Some(Some(Colour::parse(c).ok_or_else(|| Error::new("a colour is written #rrggbb"))?)),
        };
        let (names, past) = (f.opt("name_height")?, f.opt("run_past")?);
        Ok(Self { weight: f.opt("weight")?, dash: f.opt("dash")?, colour, names, past })
    }
}

/// The layer that the grid lies on, or the one it gets with its first line: fine lines, dash and dot.
pub fn layer(book: &Book) -> LayerDef {
    book.layer_named(LAYER, None).map_or_else(
        || LayerDef { weight: 13, dash: Dash::DashDot, ..LayerDef::new(LAYER.into()) },
        |layer| layer.def.clone(),
    )
}
