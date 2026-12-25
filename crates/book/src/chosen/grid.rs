//! The building's grid in the properties window (G7, V231): its look, its corner and turn, and each of its lines with its name
//! and how far it stands after the one before it. What sets them is the grid's own call.

use super::{Chosen, Foot, Row, Shared, To, dashes, row, weights};
use crate::grid::look::{self, HEIGHT, PAST};
use crate::grid::{GridDef, Row as Lines};
use crate::inspect::Short;
use crate::json;
use crate::model::Book;

fn short(n: f64) -> String {
    json::to_string(&Short(n))
}

fn said(field: &'static str, label: &str, said: String, to: To) -> Option<Row> {
    row(field, label, Shared::One(said), Vec::new()).map(|r| r.set_by("grid", vec![to]))
}

/// A row of lines: how many and how long together, each of them, and the next one to add.
fn lines(def: &GridDef, of: Lines, (label, name): (&str, &'static str), out: &mut Vec<Row>) {
    let all = def.row(of);
    let long = all.first().zip(all.last()).map_or(0.0, |(a, b)| b.place - a.place);
    let count = format!("{} line{}, {} mm", all.len(), if all.len() == 1 { "" } else { "s" }, short(long));
    out.extend(row("", label, Shared::One(count), Vec::new()));
    let mut before = None;
    for line in all {
        // The first stands from the corner on, each other after the one before it.
        let (field, far) = before.map_or(("stands", line.place), |b| ("after", line.place - b));
        before = Some(line.place);
        let one = said(field, &line.name, short(far), To::GridLine(line.name.clone()));
        out.extend(one.map(|r| Row { held: Some(line.held), ..r }));
    }
    if let Some(mut more) = said("after", "Add", String::new(), To::GridRow(name)) {
        more.of.usual = "mm to the next line".into();
        out.push(more);
    }
}

impl Chosen {
    /// The building's grid as one thing; `None` where there is none.
    pub fn grid(book: &Book) -> Option<Self> {
        let def = &book.live_grid()?.def;
        let look = def.look.onto(look::layer(book));
        let colour = look.colour.map_or_else(|| "medium".to_owned(), |c| c.to_string());
        let mut rows = Vec::new();
        rows.extend(said("colour", "Colour", colour, To::Grid));
        let dash = said("dash", "Line", look.dash.name().to_owned(), To::Grid);
        rows.extend(dash.map(|r| r.offers(dashes()).broken(Some(look.dash))));
        let weight = said("weight", "Thickness", look.weight.to_string(), To::Grid);
        rows.extend(weight.map(|r| r.offers(weights(Some(look.weight)))));
        rows.extend(said("name_height", "Text size", short(def.look.names.unwrap_or(HEIGHT)), To::Grid));
        rows.extend(said("corner", "Corner", format!("{}, {}", short(def.corner.x), short(def.corner.y)), To::Grid));
        rows.extend(said("turned", "Turned", short(def.turned), To::Grid));
        lines(def, Lines::Across, ("Across", "across"), &mut rows);
        lines(def, Lines::Up, ("Up", "up"), &mut rows);
        let foot = Foot { hidden: look.hidden, in_order: def.in_order(), past: def.look.past.unwrap_or(PAST) };
        Some(Self { title: "Grid".into(), places: false, rows, solids: Vec::new(), stays: None, grid: Some(foot) })
    }
}

impl Row {
    fn offers(mut self, choices: Vec<(String, String)>) -> Self {
        self.of.choices = choices;
        self
    }
}
