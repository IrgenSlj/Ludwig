//! The grid as its window lists it (design system, `Grid`; V249): lines that stand equally far apart are one row, the floors
//! have theirs, and what is said of all of it. What the window sets is the grid's own call, and a level's.

use super::look::{self, HEIGHT};
use super::{Grid, GridDef, Row};
use crate::json::Short;
use crate::json::{Out, ToJson};
use crate::level::Level;
use crate::model::Book;
use crate::pen::Dash;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;

/// How high a floor is where there is none under it to go by, in mm.
const STOREY: f64 = 3000.0;

/// Lines beside each other, each as far after the one before it.
struct Run {
    /// The name of each, and whether it is held.
    lines: Vec<(String, bool)>,
    far: f64,
    /// It is the first of its row alone, so far from the corner.
    first: bool,
}

struct Floor {
    name: String,
    /// The ground is 0, a cellar -1.
    number: i32,
    /// Up to the next one; none for the highest.
    storey: Option<f64>,
    level: f64,
}

struct Lines {
    /// The names of the first and the last.
    ends: Option<[String; 2]>,
    count: usize,
    runs: Vec<Run>,
}

/// One of the building's grids, and which there are.
pub struct Table {
    names: Vec<String>,
    id: Option<String>,
    grid: Option<(GridDef, bool, Dash)>,
    floors: Vec<Floor>,
}

impl Table {
    /// Of `grid`, or of the first.
    pub fn of(book: &Book, grid: Option<&Grid>) -> Self {
        let look = |g: &Grid| (g.def.clone(), g.def.look.onto(look::layer(book)));
        let grid = grid.or_else(|| book.live_grid());
        let id = grid.map(|g| g.meta.id.clone());
        let grid = grid.map(look).map(|(def, layer)| (def, layer.hidden, layer.dash));
        Self { names: book.live_grids().map(|g| g.def.name.clone()).collect(), id, grid, floors: floors(book) }
    }
}

fn lines(def: &GridDef, row: Row) -> Lines {
    let all = def.row(row);
    let mut runs: Vec<Run> = Vec::new();
    let mut before = None;
    for line in all {
        let far = line.place - before.unwrap_or(0.0);
        let one = (line.name.clone(), line.held);
        match runs.last_mut().filter(|r| !r.first && (r.far - far).abs() <= RESOLUTION) {
            Some(run) => run.lines.push(one),
            // One at the corner stands after nothing.
            None if before.is_none() && far.abs() <= RESOLUTION => {}
            None => runs.push(Run { lines: vec![one], far, first: before.is_none() }),
        }
        before = Some(line.place);
    }
    let ends = all.first().zip(all.last()).map(|(a, b)| [a.name.clone(), b.name.clone()]);
    Lines { ends, count: all.len(), runs }
}

/// The highest first, as they stand.
fn floors(book: &Book) -> Vec<Floor> {
    let mut all: Vec<&Level> = book.live_levels().collect();
    sort_by(&mut all, |a, b| b.def.height.total_cmp(&a.def.height));
    let under = all.iter().filter(|l| l.def.height < -RESOLUTION).count();
    let mut over: Option<f64> = None;
    let mut floors = Vec::new();
    for (i, level) in all.iter().enumerate() {
        let at = level.def.height;
        let number = (all.len() - 1 - i) as i32 - under as i32;
        floors.push(Floor { name: level.def.name.clone(), number, storey: over.map(|o| o - at), level: at });
        over = Some(at);
    }
    floors
}

impl ToJson for Run {
    fn write(&self, out: &mut Out) {
        let names: Vec<&String> = self.lines.iter().map(|(name, _)| name).collect();
        let held: Vec<&String> = self.lines.iter().filter(|(_, held)| *held).map(|(name, _)| name).collect();
        out.obj()
            .field("lines", &names)
            .field("far", &Short(self.far))
            .field_if(!held.is_empty(), "held", &held)
            .field_if(self.first, "first", &true);
    }
}

impl ToJson for Lines {
    fn write(&self, out: &mut Out) {
        out.obj().field("ends", &self.ends).field("count", &self.count).field("runs", &self.runs);
    }
}

impl ToJson for Floor {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("name", &self.name)
            .field("number", &self.number)
            .field("storey", &self.storey.map(Short))
            .field("level", &Short(self.level));
    }
}

impl ToJson for Table {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("grids", &self.names).field("floors", &self.floors);
        // The next floor stands on the highest, as high over it as that is over the one under it.
        let next = self
            .floors
            .first()
            .map_or(0.0, |top| top.level + self.floors.get(1).and_then(|f| f.storey).unwrap_or(STOREY));
        o.field("next", &Short(next));
        let Some((def, hidden, dash)) = &self.grid else { return };
        let held = def.across.iter().chain(&def.up).all(|l| l.held);
        o.field("id", &self.id)
            .field("name", &def.name)
            .field("across", &lines(def, Row::Across))
            .field("up", &lines(def, Row::Up))
            .field("hidden", hidden)
            .field("held", &held)
            .field("in_order", &def.in_order())
            .field("dash", &dash.name())
            .field("text", &Short(def.look.names.unwrap_or(HEIGHT)))
            .field("past", &def.look.past.map(Short))
            .field("clear", &def.look.clear.map(|all| all.map(Short)))
            .field("corner", &[Short(def.corner.x), Short(def.corner.y)])
            .field("turned", &Short(def.turned));
    }
}
