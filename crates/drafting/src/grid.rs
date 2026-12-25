//! The building's grid (A3, V228): laid by its steps, then changed line by line, by call or by hand.

mod hand;

use crate::Command;
use crate::fields;
use ludwig_book::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::grid::shown::LAYER;
use ludwig_book::grid::{Grid, GridDef, GridLine, Row, steps};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer::LayerDef;
use ludwig_book::pen::Dash;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};

const ACROSS: Field = (
    "steps_across",
    r#"{"type":"string","description":"The steps in mm between the grid's lines from left to right, as `6000 6000 4500` or `3x6000 4500`; the first line stands at the corner. They are named 1, 2, 3."}"#,
);
const UP: Field = (
    "steps_up",
    r#"{"type":"string","description":"The same for the lines from the bottom up, named A, B, C, without I and O."}"#,
);
const CORNER: Field = (
    "corner",
    r#"{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":2,"maxItems":2,"description":"Where the grid's first lines cross, [x,y] in mm in the model's plan; 0,0 when left out of a new grid."}"#,
);
const TURNED: Field = (
    "turned",
    r#"{"type":"number","minimum":-360,"maximum":360,"description":"How far the grid is turned about its corner, in degrees against the clock."}"#,
);
const LINE: Field = (
    "grid_line",
    r#"{"type":"string","minLength":1,"description":"One line of the grid, by its name; with `row` and `stands` a new one."}"#,
);
const ROW: Field = (
    "row",
    r#"{"enum":["across","up"],"description":"Among which lines a new line of the grid stands: 1, 2, 3 across or A, B, C up."}"#,
);
const STANDS: Field = (
    "stands",
    r#"{"type":"number","minimum":-10000000,"maximum":10000000,"description":"How far that line of the grid stands from the corner, in mm."}"#,
);
const HELD: Field = (
    "held",
    r#"{"type":"boolean","description":"Whether that line of the grid is held: it does not move until it is let go."}"#,
);

pub(crate) const COMMAND: Command = Command::new(
    "Lays the building's grid of named lines, or changes it.",
    Entry::tool(&ludwig::GRID, hand::tool, Call::new(call, r#"{"steps_across":"3x6000 4500","steps_up":"2x5000"}"#)),
    &[ACROSS, UP, CORNER, TURNED, LINE, ROW, STANDS, HELD, fields::RENAME, fields::REMOVE],
);

/// What a call says of one line.
struct Said {
    row: Option<String>,
    stands: Option<f64>,
    held: Option<bool>,
    rename: Option<String>,
    remove: bool,
}

/// `{"steps_across": "3x6000 4500", "steps_up": "2x5000"}` lays the grid, or lays those rows of it anew. `{"grid_line": "B", …}` changes one
/// line, or adds it with `row` and `stands`. `{"remove": true}` alone takes the grid away.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no grid".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        let said = Said {
            row: f.opt("row")?,
            stands: f.opt("stands")?,
            held: f.opt("held")?,
            rename: f.opt("rename")?,
            remove: f.or("remove", false)?,
        };
        let whole = (
            f.opt::<String>("steps_across")?,
            f.opt::<String>("steps_up")?,
            f.opt::<Point2>("corner")?,
            f.opt::<f64>("turned")?,
        );
        Ok((f.opt::<String>("grid_line")?, said, whole))
    };
    let (line, said, (across, up, corner, turned)) = read().map_err(|e: Error| e.to_string())?;
    let grid = cx.book.live_grid();
    let whole = across.is_some() || up.is_some() || corner.is_some() || turned.is_some();
    let one = said.row.is_some() || said.stands.is_some() || said.held.is_some() || said.rename.is_some();
    if let Some(name) = line {
        if whole {
            return Err(
                "`grid_line` changes one line: give the steps, the corner and `turned` in a call of their own".into()
            );
        }
        let grid = grid.ok_or(NONE)?;
        let mut def = grid.def.clone();
        change(&mut def, &name, said)?;
        return Ok(set(grid, def));
    }
    if one {
        return Err("`row`, `stands`, `held` and `rename` are of one line: name it with `grid_line`".into());
    }
    if said.remove {
        if whole {
            return Err("`remove` is given alone, or with `grid_line`".into());
        }
        return Ok(vec![Edit::DeleteGrid { id: grid.ok_or(NONE)?.id() }]);
    }
    if grid.is_none() && across.is_none() && up.is_none() {
        return Err(NONE.into());
    }
    let mut def = grid.map_or_else(|| GridDef::new(Point2::new(0.0, 0.0), 0.0), |g| g.def.clone());
    def.corner = corner.unwrap_or(def.corner);
    def.turned = turned.unwrap_or(def.turned);
    for (row, name, text) in [(Row::Across, "steps_across", across), (Row::Up, "steps_up", up)] {
        let Some(text) = text else { continue };
        let places =
            steps(&text).ok_or_else(|| format!("`{name}`: write steps in mm, as 6000 6000 4500 or 3x6000 4500"))?;
        if let Some(line) = def.row(row).iter().enumerate().find(|(n, l)| l.held && places.get(*n) != Some(&l.place)) {
            return Err(held(line.1));
        }
        def.lay(row, &places);
    }
    Ok(match grid {
        Some(grid) => set(grid, def),
        None => first(cx, def),
    })
}

/// The building's first grid.
fn first(cx: &mut Cx, def: GridDef) -> Vec<Edit> {
    layer(cx).into_iter().chain([Edit::AddGrid { id: cx.ids.grid(cx.book), def }]).collect()
}

/// The one layer the grid is hidden with; none when it is there.
fn layer(cx: &mut Cx) -> Option<Edit> {
    let def = LayerDef { weight: WEIGHT, dash: Dash::DashDot, ..LayerDef::new(LAYER.into()) };
    cx.book.layer_named(LAYER, None).is_none().then(|| Edit::AddLayer { id: cx.ids.layer(cx.book), def })
}

/// How wide its lines are, in hundredths of a mm.
const WEIGHT: u32 = 13;

const NONE: &str = "there is no grid yet; `steps_across` and `steps_up` lay one by its steps, as 6000 6000 4500";

fn held(line: &GridLine) -> String {
    format!("line {} is held where it is; let it go first with \"held\": false", line.name)
}

fn set(grid: &Grid, def: GridDef) -> Vec<Edit> {
    (def != grid.def).then(|| Edit::SetGrid { id: grid.id(), def }).into_iter().collect()
}

fn change(def: &mut GridDef, name: &str, said: Said) -> Result<(), String> {
    let Some((_, line)) = def.line(name) else {
        let Said { row: Some(row), stands: Some(stands), held, rename: None, remove: false } = said else {
            let names: Vec<&str> = def.across.iter().chain(&def.up).map(|l| &*l.name).collect();
            let names = names.join(", ");
            return Err(format!(
                "no line of the grid is called {name} (lines: {names}); `row` and `stands` make a new one"
            ));
        };
        let row = match &*row {
            "across" => Row::Across,
            "up" => Row::Up,
            _ => return Err("`row` is across or up".into()),
        };
        let key = def.next;
        def.add(row, name, stands);
        def.change(key, |l| l.held = held.unwrap_or(false));
        return Ok(());
    };
    if said.row.is_some() {
        return Err(format!("line {} is there: `row` is only for a new one", line.name));
    }
    let moves = said.remove || said.stands.is_some_and(|at| at != line.place);
    if line.held && moves && said.held != Some(false) {
        return Err(held(line));
    }
    let key = line.key;
    if said.remove {
        if said.stands.is_some() || said.rename.is_some() {
            return Err("`remove` is given alone with `grid_line`".into());
        }
        def.remove(key);
        return Ok(());
    }
    def.change(key, |l| {
        l.place = said.stands.unwrap_or(l.place);
        l.held = said.held.unwrap_or(l.held);
        if let Some(name) = said.rename {
            l.name = name.trim().into();
        }
    });
    Ok(())
}
