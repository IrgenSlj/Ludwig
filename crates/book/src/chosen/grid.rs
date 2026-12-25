//! A grid of the building in the properties window (G7, V231): its look, its corner and turn, and each of its lines with its name
//! and how far it stands after the one before it, what goes along with them, and the building's floors (V236). What sets them is the grid's own call.

use super::{Chosen, Foot, Row, Shared, To, dashes, row, weights};
use crate::grid::look::{self, HEIGHT, PAST};
use crate::grid::{Binds, GridDef, GridId, Row as Lines};
use crate::inspect::Short;
use crate::json::{self, Named};
use crate::level::Level;
use crate::model::Book;

fn short(n: f64) -> String {
    json::to_string(&Short(n))
}

fn said(field: &'static str, label: &str, said: String, to: To) -> Option<Row> {
    row(field, label, Shared::One(said), Vec::new()).map(|r| r.set_by("grid", vec![to]))
}

/// A row of lines: how many and how long together, each of them, and the next one to add.
fn lines(def: &GridDef, which: &Option<String>, of: Lines, (label, name): (&str, &'static str), out: &mut Vec<Row>) {
    let all = def.row(of);
    let long = all.first().zip(all.last()).map_or(0.0, |(a, b)| b.place - a.place);
    let count = format!("{} line{}, {} mm", all.len(), if all.len() == 1 { "" } else { "s" }, short(long));
    out.extend(row("", label, Shared::One(count), Vec::new()));
    let mut before = None;
    for line in all {
        // The first stands from the corner on, each other after the one before it.
        let (field, far) = before.map_or(("stands", line.place), |b| ("after", line.place - b));
        before = Some(line.place);
        let one = said(field, &line.name, short(far), To::GridLine(which.clone(), line.name.clone()));
        out.extend(one.map(|r| Row { held: Some(line.held), ..r }));
    }
    if let Some(mut more) = said("after", "Add", String::new(), To::GridRow(which.clone(), name)) {
        more.of.usual = "mm to the next line".into();
        out.push(more);
    }
}

/// The building's levels, the highest first as they stand: each with how high its floor is, the highest with where it lies, and
/// the next one to add.
fn floors(book: &Book, out: &mut Vec<Row>) {
    let mut all: Vec<&Level> = book.live_levels().collect();
    ludwig_math::sorted::sort_by(&mut all, |a, b| b.def.height.total_cmp(&a.def.height));
    let count = match all.len() {
        0 => "none".into(),
        1 => "1 floor".into(),
        n => format!("{n} floors"),
    };
    out.extend(row("", "Floors", Shared::One(count), Vec::new()));
    let floor = |field, label: &str, said: String, name: &str| {
        row(field, label, Shared::One(said), Vec::new()).map(|r| r.set_by("level", vec![To::Floor(name.to_owned())]))
    };
    let mut over: Option<f64> = None;
    for level in &all {
        let (name, at) = (&*level.def.name, level.def.height);
        let (field, far) = over.map_or(("level", at), |over| ("storey", over - at));
        over = Some(at);
        out.extend(floor(field, name, short(far), name).map(|r| Row { floor: true, ..r }));
    }
    let free = (all.len()..).map(|n| format!("Floor {n}")).find(|name| book.level_named(name, None).is_none());
    if let Some(mut more) = free.and_then(|name| floor("level", "Add floor", String::new(), &name)) {
        more.of.usual = "mm over zero".into();
        out.push(more);
    }
}

impl Chosen {
    /// One of the building's grids as one thing; `None` where it is gone.
    pub fn grid(book: &Book, id: &GridId) -> Option<Self> {
        let def = &book.live_grids().find(|g| g.meta.id == id.0)?.def;
        // A lone one needs no name in a call.
        let which = book.live_grids().nth(1).map(|_| def.name.clone());
        let to = || To::Grid(which.clone());
        let look = def.look.onto(look::layer(book));
        let colour = look.colour.map_or_else(|| "medium".to_owned(), |c| c.to_string());
        let mut rows = Vec::new();
        rows.extend(which.as_ref().and_then(|name| said("rename", "Name", name.clone(), to())));
        rows.extend(said("colour", "Colour", colour, to()));
        let dash = said("dash", "Line", look.dash.name().to_owned(), to());
        rows.extend(dash.map(|r| r.offers(dashes()).broken(Some(look.dash))));
        let weight = said("weight", "Thickness", look.weight.to_string(), to());
        rows.extend(weight.map(|r| r.offers(weights(Some(look.weight)))));
        rows.extend(said("name_height", "Text size", short(def.look.names.unwrap_or(HEIGHT)), to()));
        rows.extend(said("corner", "Corner", format!("{}, {}", short(def.corner.x), short(def.corner.y)), to()));
        rows.extend(said("turned", "Turned", short(def.turned), to()));
        lines(def, &which, Lines::Across, ("Across", "across"), &mut rows);
        lines(def, &which, Lines::Up, ("Up", "up"), &mut rows);
        let binds = [(Binds::Roles, "What has a role"), (Binds::All, "All on it"), (Binds::None, "Nothing")];
        let binds = binds.map(|(b, read)| (b.name().to_owned(), read.to_owned())).to_vec();
        rows.extend(said("binds", "Goes along", def.binds.name().to_owned(), to()).map(|r| r.offers(binds)));
        floors(book, &mut rows);
        let title = def.name.clone();
        let foot =
            Foot { of: which, hidden: look.hidden, in_order: def.in_order(), past: def.look.past.unwrap_or(PAST) };
        Some(Self { title, places: false, rows, solids: Vec::new(), stays: None, grid: Some(foot) })
    }
}

impl Row {
    fn offers(mut self, choices: Vec<(String, String)>) -> Self {
        self.of.choices = choices;
        self
    }
}
