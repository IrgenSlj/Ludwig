//! How a grid of the building looks and what goes along with it, in the properties window (G7, V231). Its lines and the floors
//! have a window of their own ([`crate::grid::table`]). What sets them is the grid's own call.

use super::{Chosen, Row, Shared, To, dashes, row, weights};
use crate::grid::look;
use crate::grid::{Binds, GridId};
use crate::json::Short;
use crate::json::{self, Named};
use crate::model::Book;

impl Chosen {
    /// One of the building's grids as one thing; `None` where it is gone.
    pub fn grid(book: &Book, id: &GridId) -> Option<Self> {
        let def = &book.live_grids().find(|g| g.meta.id == id.0)?.def;
        // A lone one needs no name in a call.
        let which = book.live_grids().nth(1).map(|_| def.name.clone());
        let said = |field: &'static str, label: &str, said: String| {
            let row = row(field, label, Shared::One(said), Vec::new());
            row.map(|r| r.set_by("grid", vec![To::Grid(which.clone())]))
        };
        let look = def.look.onto(look::layer(book));
        let colour = look.colour.map_or_else(|| "medium".to_owned(), |c| c.to_string());
        let mut rows = Vec::new();
        rows.extend(which.as_ref().and_then(|name| said("rename", "Name", name.clone())));
        rows.extend(said("colour", "Colour", colour));
        let dash = said("dash", "Line", look.dash.name().to_owned());
        rows.extend(dash.map(|r| r.offers(dashes()).broken(Some(look.dash))));
        let weight = said("weight", "Thickness", look.weight.to_string());
        rows.extend(weight.map(|r| r.offers(weights(Some(look.weight)))));
        // What is built says how long the lines of any other are; the grid's own window has that.
        let past = def.look.past.and_then(|past| said("run_past", "Past the end", json::to_string(&Short(past))));
        rows.extend(past.map(Row::number));
        let binds = [(Binds::Roles, "What has a role"), (Binds::All, "All on it"), (Binds::None, "Nothing")];
        let binds = binds.map(|(b, read)| (b.name().to_owned(), read.to_owned())).to_vec();
        rows.extend(said("binds", "Goes along", def.binds.name().to_owned()).map(|r| r.offers(binds)));
        Some(Self {
            title: def.name.clone(),
            places: false,
            rows,
            solids: Vec::new(),
            stays: None,
            kinds: Vec::new(),
            only: None,
            on: None,
        })
    }
}

impl Row {
    fn offers(mut self, choices: Vec<(String, String)>) -> Self {
        self.of.choices = choices;
        self
    }
}
