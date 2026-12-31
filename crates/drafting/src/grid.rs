//! The building's grids (A3, V228), mostly one: laid by its steps, then changed line by line, by call or by hand.

pub(crate) mod crossings;
pub(crate) mod explode;
pub(crate) mod guess;
mod hand;
mod leads;
pub(crate) mod restore;
pub(crate) mod slide;

use crate::Command;
use crate::fields;
use leads::moved;
use ludwig_book::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::grid::look::{self, Look};
use ludwig_book::grid::shown::LAYER;
use ludwig_book::grid::{Binds, Grid, GridDef, GridLine, MOST, Row, Spacing, steps};
use ludwig_book::json::{self, Error, Fields, FromJson, Value};
use ludwig_book::layer::{LayerDef, weight};
use ludwig_book::model::Book;
use ludwig_book::pen::Pen;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::pad::Relayer;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Control, Entry, Field};
use std::ops::Range;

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
    r#"{"type":"string","minLength":1,"description":"One line of the grid, by its name, or several beside each other as `2-8`; with `row` and `stands` a new one."}"#,
);
const ROW: Field = (
    "row",
    r#"{"enum":["across","up"],"description":"Among which lines a new line of the grid stands: 1, 2, 3 across or A, B, C up."}"#,
);
const STANDS: Field = (
    "stands",
    r#"{"type":"number","minimum":-10000000,"maximum":10000000,"description":"How far that line of the grid stands from the corner, in mm."}"#,
);
const AFTER: Field = (
    "after",
    r#"{"type":["number","string"],"exclusiveMinimum":0,"maximum":10000000,"description":"How far that line stands after the one before it, in mm; the lines behind it go along, up to a held one. `7x7200` makes seven lines of it. With `row` alone it is a new line after the last."}"#,
);
const HELD: Field = (
    "held",
    r#"{"type":"boolean","description":"Whether that line of the grid is held, or without `grid_line` all of them: it does not move until it is let go."}"#,
);

const BINDS: Field = (
    "binds",
    r#"{"enum":["roles","all","none"],"description":"What goes along with a line of the grid or a level that moves: what has a role in the building, as at first, or all, or none."}"#,
);

const NAMES: Field = (
    "name_height",
    r#"{"type":"number","minimum":1,"maximum":50,"description":"How high the names of the grid's lines are, in mm on paper; 3.5 when left out of a new grid."}"#,
);

const PAST: Field = (
    "run_past",
    r#"{"type":"number","minimum":0,"maximum":500,"description":"How far the grid's lines run past the last one they cross, at the end with the name, in mm on paper; half of it at the other end. 10 when left out of a new grid."}"#,
);

const IN_ORDER: Field = (
    "in_order",
    r#"{"type":"boolean","description":"Names all lines of the grid anew as they stand: 1, 2, 3 across and A, B, C up."}"#,
);

pub(crate) const COMMAND: Command = Command::new(
    "Lays the building's grid of named lines, or changes it.",
    Entry::tool(&ludwig::GRID, hand::tool, Call::new(call, r#"{"steps_across":"3x6000 4500","steps_up":"2x5000"}"#))
        .controls(&[Control::Size, Control::Dash, Control::Colour]),
    &[
        fields::GRID,
        ACROSS,
        UP,
        CORNER,
        TURNED,
        LINE,
        ROW,
        STANDS,
        AFTER,
        HELD,
        fields::ALONE,
        BINDS,
        fields::WEIGHT,
        fields::DASH,
        fields::COLOUR,
        NAMES,
        PAST,
        IN_ORDER,
        fields::RENAME,
        fields::REMOVE,
    ],
);

/// How far after the line before, and how many lines so where the call says it.
struct After {
    count: Option<usize>,
    far: f64,
}

impl FromJson for After {
    fn read(v: &Value) -> Result<Self, Error> {
        let Some(text) = v.as_str() else { return Ok(Self { count: None, far: f64::read(v)? }) };
        let text: String = text.split_whitespace().collect();
        let (count, far) = match text.split_once(['x', 'X', '\u{d7}']) {
            Some((count, far)) => (count.parse().ok().filter(|n| (1..MOST).contains(n)).map(Some), far),
            None => (Some(None), &*text),
        };
        let far = json::from_str::<f64>(far).ok().filter(|far| *far > 0.0);
        let both = count.zip(far).map(|(count, far)| Self { count, far });
        both.ok_or_else(|| Error::new("`after` is a distance in mm, as 7200, or several of it, as 7x7200"))
    }
}

/// What a call says of one line, or of several beside each other.
struct Said {
    row: Option<String>,
    stands: Option<f64>,
    after: Option<After>,
    held: Option<bool>,
    rename: Option<String>,
    remove: bool,
}

/// `{"steps_across": "3x6000 4500", "steps_up": "2x5000"}` lays the grid, or lays those rows of it anew.
/// `{"grid_line": "B", …}` changes one line, or adds it with `row` and `stands`; `{"row": "across", "after": 6000}` adds the
/// next one by itself. A run of lines is `2-8`; `{"held": true}` alone holds every line. `binds` says what goes along with a line. `weight`, `dash`, `colour`, `name_height` and `run_past` are the look of all of it, and
/// `{"in_order": true}` names its lines anew. `{"remove": true}` alone takes the grid away. `{"grid": "Grid 2", …}` says which one.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no grid".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        let said = Said {
            row: f.opt("row")?,
            stands: f.opt("stands")?,
            after: f.opt("after")?,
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
    let more = |f: Fields| {
        let sizes = (f.opt::<f64>("name_height")?, f.opt::<f64>("run_past")?);
        let ways = (f.or("alone", false)?, f.opt::<Binds>("binds")?);
        Ok((ways, Relayer::read(&f)?, sizes, f.or("in_order", false)?, f.opt::<String>("grid")?))
    };
    let ((alone, binds), lines, (names, past), in_order, which) =
        Fields::of(args).and_then(more).map_err(|e| e.to_string())?;
    let grid = one_of(cx.book, which.as_deref(), across.is_some() || up.is_some())?;
    let looks = lines != Relayer::default() || names.is_some() || past.is_some() || binds.is_some();
    let whole = across.is_some() || up.is_some() || corner.is_some() || turned.is_some() || looks;
    let one = said.row.is_some() || said.stands.is_some() || said.after.is_some();
    if let Some(name) = line {
        if whole {
            return Err(
                "`grid_line` changes one line: give the steps, the corner, `turned` and the look in a call of their own".into()
            );
        }
        let grid = grid.ok_or(NONE)?;
        let mut def = grid.def.clone();
        change(&mut def, &name, said)?;
        if in_order {
            def.name_anew();
        }
        return moved(cx, grid, def, alone).map_err(|why| why.words());
    }
    if let Said { row: Some(row), stands: None, after: Some(after), held: None, rename: None, remove: false } = &said
        && !(whole || in_order)
    {
        let grid = grid.ok_or(NONE)?;
        let mut def = grid.def.clone();
        let row = named(row)?;
        let last = def.row(row).last().map_or(0.0, |l| l.place);
        for n in 1..=after.count.unwrap_or(1) {
            def.add_next(row, last + after.far * n as f64);
        }
        return moved(cx, grid, def, alone).map_err(|why| why.words());
    }
    if one {
        return Err("`row`, `stands` and `after` are of one line: name it with `grid_line`".into());
    }
    if said.remove {
        if whole || in_order || said.held.is_some() || said.rename.is_some() {
            return Err("`remove` is given alone, or with `grid` or `grid_line`".into());
        }
        return Ok(vec![Edit::DeleteGrid { id: grid.ok_or(NONE)?.id() }]);
    }
    if grid.is_none() && across.is_none() && up.is_none() {
        return Err(NONE.into());
    }
    let mut def = grid.map_or_else(|| next(cx.book, Point2::new(0.0, 0.0), 0.0), |g| g.def.clone());
    if let Some(name) = said.rename.or(which.filter(|_| grid.is_none())) {
        def.name = name.trim().into();
    }
    def.corner = corner.unwrap_or(def.corner);
    def.turned = turned.unwrap_or(def.turned);
    for (row, name, text) in [(Row::Across, "steps_across", across), (Row::Up, "steps_up", up)] {
        let Some(text) = text else { continue };
        let places =
            steps(&text).ok_or_else(|| format!("`{name}`: write steps in mm, as 6000 6000 4500 or 3x6000 4500"))?;
        def.lay(row, &places);
    }
    def.look = def.look.with(&lines.onto(&def.look.onto(look::layer(cx.book))), &look::layer(cx.book));
    def.look.names = names.or(def.look.names);
    def.look.past = past.or(def.look.past);
    def.binds = binds.unwrap_or(def.binds);
    if let Some(held) = said.held {
        def.hold(held);
    }
    if in_order {
        def.name_anew();
    }
    set(cx, grid, def, alone)
}

/// The grid as it is to be, with what goes along with its lines; every other grid binds alike.
fn set(cx: &mut Cx, grid: Option<&Grid>, def: GridDef, alone: bool) -> Result<Vec<Edit>, String> {
    match grid {
        Some(grid) => {
            let others = cx.book.live_grids().filter(|g| g.meta.id != grid.meta.id && g.def.binds != def.binds);
            let alike = |g: &Grid| Edit::SetGrid { id: g.id(), def: GridDef { binds: def.binds, ..g.def.clone() } };
            let others: Vec<Edit> = others.map(alike).collect();
            let mut edits = moved(cx, grid, def, alone).map_err(|why| why.words())?;
            edits.extend(others);
            Ok(edits)
        }
        None => Ok(first(cx, def)),
    }
}

/// The grid that is meant, or none where one is to be laid.
fn one_of<'a>(book: &'a Book, name: Option<&str>, lays: bool) -> Result<Option<&'a Grid>, String> {
    let names = || book.live_grids().map(|g| &*g.def.name).collect::<Vec<_>>().join(", ");
    match name {
        None if book.live_grids().nth(1).is_none() => Ok(book.live_grid()),
        None => Err(format!("there are several grids: say which one with `grid`: {}", names())),
        Some(name) => match book.grid_named(name, None) {
            None if !lays && book.live_grid().is_some() => {
                Err(format!("no grid is called {name} (grids: {}); with its steps it is laid", names()))
            }
            grid => Ok(grid),
        },
    }
}

/// A grid to lay, by the next name, that takes along what the others do.
fn next(book: &Book, corner: Point2, turned: f64) -> GridDef {
    let binds = book.live_grid().map_or(Binds::default(), |g| g.def.binds);
    GridDef { name: book.next_grid_name(), binds, ..GridDef::new(corner, turned) }
}

/// One more grid of the building.
fn first(cx: &mut Cx, def: GridDef) -> Vec<Edit> {
    layer(cx).into_iter().chain([Edit::AddGrid { id: cx.ids.grid(cx.book), def }]).collect()
}

/// The one layer the grid is hidden with; none when it is there.
fn layer(cx: &mut Cx) -> Option<Edit> {
    let none = cx.book.layer_named(LAYER, None).is_none();
    none.then(|| Edit::AddLayer { id: cx.ids.layer(cx.book), def: look::layer(cx.book) })
}

/// The look of a grid that is drawn with `pen`.
fn drawn(look: Look, pen: Pen, cx: &Cx) -> Look {
    let layer = look::layer(cx.book);
    look.with(&LayerDef { weight: weight(pen), dash: pen.dash, colour: pen.colour, ..layer.clone() }, &layer)
}

const NONE: &str = "there is no grid yet; `steps_across` and `steps_up` lay one by its steps, as 6000 6000 4500";

fn held(line: &GridLine) -> String {
    format!("line {} is held where it is; let it go first with \"held\": false", line.name)
}

fn spacing(why: Spacing) -> String {
    match why {
        Spacing::First(line) => format!("line {line} is the first of its row: `stands` says where it is"),
        Spacing::Held(line) => format!("line {line} is held where it is; let it go first with \"held\": false"),
        Spacing::Reaches(line, held) => format!("line {line} would reach line {held}, which is held where it is"),
    }
}

/// What is said of several lines beside each other: how far apart they stand and how many they are, held or not, or gone.
fn several(def: &mut GridDef, row: Row, lines: Range<usize>, said: Said) -> Result<(), String> {
    let Said { row: None, stands: None, after, held, rename: None, remove } = said else {
        return Err("of several lines a call says `after`, `held` or `remove`".into());
    };
    let keys: Vec<u32> = def.row(row)[lines.clone()].iter().map(|l| l.key).collect();
    if remove {
        keys.iter().for_each(|key| def.remove(*key));
        return Ok(());
    }
    if let Some(after) = after {
        let count = after.count.unwrap_or(lines.len());
        def.space(row, lines, count, after.far).map_err(spacing)?;
    }
    if let Some(held) = held {
        keys.iter().for_each(|key| def.change(*key, |l| l.held = held));
    }
    Ok(())
}

fn named(row: &str) -> Result<Row, String> {
    match row {
        "across" => Ok(Row::Across),
        "up" => Ok(Row::Up),
        _ => Err("`row` is across or up".into()),
    }
}

/// The lines that `2-8` names, with dashes of either length.
fn run(def: &GridDef, name: &str) -> Option<(Row, Range<usize>)> {
    let dash = |(_, c): &(usize, char)| matches!(c, '-' | '\u{2013}');
    let split = |(at, c): (usize, char)| def.run(name.get(..at)?, name.get(at + c.len_utf8()..)?);
    name.char_indices().filter(dash).find_map(split)
}

fn change(def: &mut GridDef, name: &str, said: Said) -> Result<(), String> {
    if def.line(name).is_none()
        && let Some((row, lines)) = run(def, name)
    {
        return several(def, row, lines, said);
    }
    let Some((_, line)) = def.line(name) else {
        let Said { row: Some(row), stands: Some(stands), after: None, held, rename: None, remove: false } = said else {
            let names: Vec<&str> = def.across.iter().chain(&def.up).map(|l| &*l.name).collect();
            let names = names.join(", ");
            return Err(format!(
                "no line of the grid is called {name} (lines: {names}); `row` and `stands` make a new one"
            ));
        };
        let row = named(&row)?;
        let key = def.next;
        def.add(row, name, stands);
        def.change(key, |l| l.held = held.unwrap_or(false));
        return Ok(());
    };
    if said.row.is_some() {
        return Err(format!("line {} is there: `row` is only for a new one", line.name));
    }
    let (key, called) = (line.key, line.name.clone());
    if said.remove {
        if said.stands.is_some() || said.after.is_some() || said.rename.is_some() {
            return Err("`remove` is given alone with `grid_line`".into());
        }
        def.remove(key);
        return Ok(());
    }
    if let Some(after) = said.after {
        if said.stands.is_some() {
            return Err("a line has one place: `stands` from the corner, or `after` the line before it".into());
        }
        let (row, at) = def.run(&called, &called).ok_or(NONE)?;
        def.space(row, at, after.count.unwrap_or(1), after.far).map_err(spacing)?;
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
