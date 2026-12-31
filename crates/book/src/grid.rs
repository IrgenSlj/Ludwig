//! The grids of the building (A3, V228), mostly one: named lines across and up, square to each other, that every plan shows. A line has a
//! key that is never given again, so what names it keeps it through another name, another place and lines added between.

use crate::Point2;
use crate::edit::EditError;
use crate::json::{self, Error, Fields, FromJson, Out, ToJson, Value, names};
use crate::model::{Book, Meta, Part, PartPlace};
use look::Look;
use ludwig_math::tol::RESOLUTION;
use std::ops::Range;

pub mod look;
pub mod shown;
pub mod table;

/// The most lines a row holds.
pub const MOST: usize = 200;
/// What a grid is called that nobody named; the next one is Grid 2.
pub const NAME: &str = "Grid";
/// The letters that name lines: I and O would be read as 1 and 0.
const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GridId(pub String);

/// The two rows of lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Lines beside each other from left to right: 1, 2, 3.
    Across,
    /// Lines over each other from the bottom up: A, B, C.
    Up,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridLine {
    /// Its own in this grid for good.
    pub key: u32,
    pub name: String,
    /// In mm from the grid's corner.
    pub place: f64,
    /// It stays where it is.
    pub held: bool,
}

/// What goes along with a line of the grid, or a level, that moves (V236).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Binds {
    /// What has a role in the building: a wall, a column, a slab.
    #[default]
    Roles,
    All,
    None,
}

names!(Binds { Roles: "roles", All: "all", None: "none" });

#[derive(Clone, Debug, PartialEq)]
pub struct GridDef {
    /// Its own among the grids.
    pub name: String,
    /// The corner, in mm in the model's plan.
    pub corner: Point2,
    /// How far it is turned about the corner, in degrees against the clock.
    pub turned: f64,
    /// Each row from its first line to its last.
    pub across: Vec<GridLine>,
    pub up: Vec<GridLine>,
    /// The key the next new line gets.
    pub next: u32,
    /// The same in all grids: it is said of the building, floors too.
    pub binds: Binds,
    pub look: Look,
}

/// Why lines cannot stand so far after the one before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spacing {
    /// The first of a row stands after none.
    First(String),
    /// This line is held.
    Held(String),
    /// The first would lie on the second or past it, which is held.
    Reaches(String, String),
}

/// The grid, versioned as a layer is.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub meta: Meta,
    pub def: GridDef,
}

impl Grid {
    pub fn id(&self) -> GridId {
        GridId(self.meta.id.clone())
    }
}

/// The name of the `n`th line of a row, from 0: 1, 2, 3 across, and A to Z, then AA, AB up.
pub fn name(row: Row, n: usize) -> String {
    if row == Row::Across {
        return (n + 1).to_string();
    }
    let (mut left, mut name) = (n + 1, String::new());
    while left > 0 {
        left -= 1;
        name.insert(0, char::from(LETTERS[left % LETTERS.len()]));
        left /= LETTERS.len();
    }
    name
}

/// The places of the lines that steps such as `6000 6000 4500` or `5x6000 3000` lay, the first at 0; none where they
/// cannot be read or go nowhere.
pub fn steps(text: &str) -> Option<Vec<f64>> {
    let mut places = vec![0.0];
    for word in text.split_whitespace() {
        let (times, step) = match word.split_once(['x', 'X', '\u{d7}']) {
            Some((times, step)) => (times.parse::<usize>().ok().filter(|n| (1..MOST).contains(n))?, step),
            None => (1, word),
        };
        let step = json::from_str::<f64>(step).ok().filter(|s| s.is_finite() && *s > RESOLUTION)?;
        // Each from where the run began, so that many equal steps add up to their product.
        let from = places[places.len() - 1];
        places.extend((1..=times).map(|n| from + step * n as f64));
    }
    (1..=MOST).contains(&places.len()).then_some(places)
}

impl GridDef {
    pub fn new(corner: Point2, turned: f64) -> Self {
        Self {
            name: NAME.into(),
            corner,
            turned,
            across: Vec::new(),
            up: Vec::new(),
            next: 1,
            binds: Binds::default(),
            look: Look::default(),
        }
    }

    pub fn row(&self, row: Row) -> &[GridLine] {
        match row {
            Row::Across => &self.across,
            Row::Up => &self.up,
        }
    }

    fn row_mut(&mut self, row: Row) -> &mut Vec<GridLine> {
        match row {
            Row::Across => &mut self.across,
            Row::Up => &mut self.up,
        }
    }

    /// The line of that name, whatever its case, and its row.
    pub fn line(&self, name: &str) -> Option<(Row, &GridLine)> {
        let find = |row| self.row(row).iter().find(|l| l.name.eq_ignore_ascii_case(name.trim())).map(|l| (row, l));
        find(Row::Across).or_else(|| find(Row::Up))
    }

    /// Lays a whole row anew. A line keeps its key and its name where the row had one with the same number.
    pub fn lay(&mut self, row: Row, places: &[f64]) {
        let had = std::mem::take(self.row_mut(row));
        let mut lines: Vec<GridLine> =
            had.into_iter().zip(places).map(|(line, place)| GridLine { place: *place, ..line }).collect();
        for place in places.iter().skip(lines.len()) {
            let name = self.free(row, lines.len(), &lines);
            lines.push(GridLine { key: self.next, name, place: *place, held: false });
            self.next += 1;
        }
        *self.row_mut(row) = lines;
    }

    /// The first name from the `n`th on that no line has.
    fn free(&self, row: Row, n: usize, more: &[GridLine]) -> String {
        let taken = |name: &String| self.line(name).is_some() || more.iter().any(|l| l.name.eq_ignore_ascii_case(name));
        (n..).map(|n| name(row, n)).find(|name| !taken(name)).unwrap_or_default()
    }

    /// Whether its lines are named as they stand: 1, 2, 3 across, and A, B, C up.
    pub fn in_order(&self) -> bool {
        [Row::Across, Row::Up]
            .into_iter()
            .all(|row| self.row(row).iter().enumerate().all(|(n, l)| l.name == name(row, n)))
    }

    /// Names them so.
    pub fn name_anew(&mut self) {
        for row in [Row::Across, Row::Up] {
            for (n, line) in self.row_mut(row).iter_mut().enumerate() {
                line.name = name(row, n);
            }
        }
    }

    /// Changes one line by its key; its row stays in order.
    pub fn change(&mut self, key: u32, with: impl FnOnce(&mut GridLine)) {
        for row in [Row::Across, Row::Up] {
            let lines = self.row_mut(row);
            if let Some(line) = lines.iter_mut().find(|l| l.key == key) {
                with(line);
                ludwig_math::sorted::sort_by(lines, |a, b| a.place.total_cmp(&b.place));
                return;
            }
        }
    }

    /// The lines from the one called `from` to the one called `to`, as they stand in their row.
    pub fn run(&self, from: &str, to: &str) -> Option<(Row, Range<usize>)> {
        let ((row, a), (other, b)) = (self.line(from)?, self.line(to)?);
        let at = |line: &GridLine| self.row(row).iter().position(|l| l.key == line.key);
        let (a, b) = (at(a)?, at(b)?);
        (row == other && a <= b).then_some((row, a..b + 1))
    }

    /// Makes of a run of lines `count`, each so far after the one before it. Lines are added after the last of them, or its
    /// last are taken out. Those behind keep their steps and go along, up to the first that is held: it stays, and so does
    /// all behind it (V255). A held line in the run stays too.
    pub fn space(&mut self, row: Row, run: Range<usize>, count: usize, after: f64) -> Result<(), Spacing> {
        let lines = self.row(row);
        let called = |i: usize| lines[i].name.clone();
        if run.start == 0 {
            return Err(Spacing::First(called(0)));
        }
        let till = run.start + count.min(run.len());
        if let Some(i) = (till..run.end).find(|i| lines[*i].held) {
            return Err(Spacing::Held(called(i)));
        }
        if run.clone().all(|i| lines[i].held) {
            return Err(Spacing::Held(called(run.start)));
        }
        let was = lines[run.end - 1].place;
        self.row_mut(row).drain(till..run.end);
        for i in till..run.start + count {
            let line =
                GridLine { key: self.next, name: self.free(row, self.row(row).len(), &[]), place: was, held: false };
            self.next += 1;
            self.row_mut(row).insert(i, line);
        }
        let lines = self.row_mut(row);
        // Each from where the steps began, so that many equal ones add up to their product.
        let (mut from, mut n) = (lines[run.start - 1].place, 0.0);
        for line in &mut lines[run.start..run.start + count] {
            n += 1.0;
            if line.held {
                (from, n) = (line.place, 0.0);
            } else {
                line.place = from + after * n;
            }
        }
        let to = from + after * n;
        for line in lines[run.start + count..].iter_mut().take_while(|l| !l.held) {
            line.place = to + (line.place - was);
        }
        match lines.windows(2).find(|two| two[1].place - two[0].place <= RESOLUTION) {
            Some(two) => Err(Spacing::Reaches(two[0].name.clone(), two[1].name.clone())),
            None => Ok(()),
        }
    }

    /// Holds every line, or lets every one go.
    pub fn hold(&mut self, held: bool) {
        for line in self.across.iter_mut().chain(&mut self.up) {
            line.held = held;
        }
    }

    /// One more line in a row.
    pub fn add(&mut self, row: Row, name: &str, place: f64) {
        let line = GridLine { key: self.next, name: name.trim().into(), place, held: false };
        self.next += 1;
        let lines = self.row_mut(row);
        lines.push(line);
        ludwig_math::sorted::sort_by(lines, |a, b| a.place.total_cmp(&b.place));
    }

    /// The same, by the first name that is free.
    pub fn add_next(&mut self, row: Row, place: f64) {
        self.add_nth(row, self.row(row).len(), place);
    }

    /// The same, by the name of the `n`th of its row, or the first after it that is free.
    pub fn add_nth(&mut self, row: Row, n: usize, place: f64) {
        let name = self.free(row, n, &[]);
        self.add(row, &name, place);
    }

    pub fn remove(&mut self, key: u32) {
        self.across.retain(|l| l.key != key);
        self.up.retain(|l| l.key != key);
    }

    /// Whether `book` can take it, in the place of `but` where it is changed.
    pub(crate) fn check(&self, book: &Book, but: Option<&GridId>) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        if self.name.trim().is_empty() {
            return bad("a grid needs a name");
        }
        if book.grid_named(&self.name, but).is_some() {
            return bad("another grid has that name");
        }
        if !(self.corner.is_finite() && self.turned.is_finite()) {
            return bad("a grid needs a corner and an angle");
        }
        self.look.check()?;
        if self.across.is_empty() && self.up.is_empty() {
            return bad("a grid needs a line");
        }
        if self.across.len().max(self.up.len()) > MOST {
            return bad("a row of a grid holds 200 lines at most");
        }
        for row in [&self.across, &self.up] {
            if row.iter().any(|l| !l.place.is_finite()) {
                return bad("a line of a grid needs a place");
            }
            if row.windows(2).any(|two| two[1].place - two[0].place <= RESOLUTION) {
                return bad("two lines of a grid lie at one place");
            }
        }
        let all = || self.across.iter().chain(&self.up);
        if all().any(|l| l.name.trim().is_empty()) {
            return bad("a line of a grid needs a name");
        }
        if all().enumerate().any(|(n, a)| all().skip(n + 1).any(|b| a.name.eq_ignore_ascii_case(&b.name))) {
            return bad("another line of the grid has that name");
        }
        let kept = all().enumerate().all(|(n, a)| a.key < self.next && all().skip(n + 1).all(|b| a.key != b.key));
        if kept { Ok(()) } else { bad("two lines of a grid have one key") }
    }
}

impl Book {
    /// Whether a part goes along at `place` with what it stands on.
    pub fn bound(&self, part: &Part, place: &PartPlace) -> bool {
        let binds = self.live_grid().map_or(Binds::default(), |g| g.def.binds);
        !part.loose(place)
            && match binds {
                Binds::Roles => part.role(place).is_some(),
                Binds::All => true,
                Binds::None => false,
            }
    }

    /// The building's first grid, mostly the only one.
    pub fn live_grid(&self) -> Option<&Grid> {
        self.live_grids().next()
    }

    /// The live grids, in the order they were made.
    pub fn live_grids(&self) -> impl DoubleEndedIterator<Item = &Grid> {
        self.grids.iter().filter(|g| !g.meta.deleted)
    }

    /// The live grid of that name, whatever its case, `but` one.
    pub fn grid_named(&self, name: &str, but: Option<&GridId>) -> Option<&Grid> {
        let name = name.trim();
        self.live_grids().find(|g| g.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != g.meta.id))
    }

    /// The name of the next grid that is not given one.
    pub fn next_grid_name(&self) -> String {
        let mut n = 1;
        loop {
            let name = if n == 1 { NAME.into() } else { format!("{NAME} {n}") };
            if self.grid_named(&name, None).is_none() {
                return name;
            }
            n += 1;
        }
    }

    pub fn grid(&self, id: &GridId) -> Option<&Grid> {
        self.grids.iter().find(|g| g.meta.id == id.0)
    }
}

impl ToJson for GridLine {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("key", &self.key).field("name", &self.name).field("place", &self.place);
        o.field_if(self.held, "held", &self.held);
    }
}

impl FromJson for GridLine {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { key: f.req("key")?, name: f.req("name")?, place: f.req("place")?, held: f.or("held", false)? })
    }
}

impl ToJson for Grid {
    fn write(&self, out: &mut Out) {
        let d = &self.def;
        let mut o = out.obj();
        o.field("meta", &self.meta).field_if(d.name != NAME, "name", &d.name);
        o.field("corner", &d.corner).field_if(d.turned != 0.0, "turned", &d.turned);
        o.field("across", &d.across).field("up", &d.up).field("next", &d.next);
        o.field_if(d.binds != Binds::default(), "binds", &d.binds);
        d.look.fields(&mut o);
    }
}

impl FromJson for Grid {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let def = GridDef {
            name: f.or("name", NAME.to_owned())?,
            corner: f.req("corner")?,
            turned: f.or("turned", 0.0)?,
            across: f.req("across")?,
            up: f.req("up")?,
            next: f.req("next")?,
            binds: f.or("binds", Binds::default())?,
            look: Look::read(&f)?,
        };
        Ok(Self { meta: f.req("meta")?, def })
    }
}
