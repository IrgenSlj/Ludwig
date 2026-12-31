//! Array by pick and by call: copies of the selection in rows and columns, or round a centre. A solid
//! is not copied: it stands once more in each place.

use crate::call::why;
use crate::grid::crossings;
use crate::refs::{self, TOL};
use crate::selection::carry_selection;
use crate::solids::Carry;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::transform::carried_item;
use crate::{Command, extrude, fields, solids};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::figures;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::model::{Book, ItemId, PartId, SheetId};
use ludwig_book::paint::{self, Geom};
use ludwig_book::places::PlaceId;
use ludwig_ops::table::ludwig;
use ludwig_plane::array::{self, Fault, MOST};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, GUIDE, InSpace, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

pub(crate) const COMMAND: Command = Command::new(
    "Repeats items or a solid in rows or round a point.",
    Entry::tool(
        &ludwig::ARRAY,
        tool,
        Call::new(call, r#"{"items":["wall"],"columns":4,"rows":3,"spacing":[1200,900]}"#),
    ),
    &[
        fields::ITEMS,
        fields::PART,
        fields::PLACE,
        ("columns", r#"{"type":"integer","minimum":1,"description":"Places along x, the original's included."}"#),
        ("rows", r#"{"type":"integer","minimum":1,"description":"Places along y, the original's included."}"#),
        (
            "spacing",
            r#"{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"From one column to the next along x, then from one row to the next along y, in the sheet's units. One row or one column alone follows both as a slanted line."}"#,
        ),
        fields::BASE,
        fields::COUNT,
        fields::DEGREES,
        fields::RISE,
        CROSSINGS,
    ],
);

const CROSSINGS: Field = (
    "crossings",
    r#"{"type":"boolean","description":"With `part`: the solid stands on every crossing of the building's grid, its middle on each."}"#,
);

/// The preview draws this many items at most; the array still makes them all.
const SHOWN: usize = 1_000;

fn refusal(fault: Fault) -> &'static str {
    match fault {
        Fault::Alone => "an array needs two places or more",
        Fault::Many => "an array makes at most 10,000 items",
        Fault::Together => "the copies would lie on each other: columns need a spacing across, rows one up or down",
        Fault::Turn => "turn by at most 360 degrees",
        Fault::Rising => "a rise goes along one row, one column or round a point",
    }
}

/// The places in rows and columns, or in one of them where each stands `rise` higher.
fn rows(columns: u32, rows: u32, spacing: Vec2, rise: f64) -> Result<Vec<Motion>, Fault> {
    if rise == 0.0 { array::grid(columns, rows, spacing, TOL) } else { array::climb(columns, rows, spacing) }
}

/// The places round a point, each `rise` higher.
fn round(centre: Point2, places: u32, degrees: f64, rise: f64) -> Result<Vec<Motion>, Fault> {
    if rise == 0.0 { array::ring(centre, places, degrees) } else { array::spiral(centre, places, degrees) }
}

/// Why nothing was made: the numbers, or an item that cannot be copied so.
enum Refused {
    Numbers(Fault),
    Item(refs::Fault),
}

/// The copies of every item through every motion, each under a new name.
fn copies(cx: &mut Cx, items: &[ItemId], motions: Result<Vec<Motion>, Fault>) -> Result<Vec<Edit>, Refused> {
    let motions = motions.map_err(Refused::Numbers)?;
    if motions.len() * items.len() > MOST {
        return Err(Refused::Numbers(Fault::Many));
    }
    let mut edits = Vec::new();
    for motion in &motions {
        edits.extend(carry_selection(cx, items, (*motion).into(), true).map_err(Refused::Item)?);
    }
    Ok(edits)
}

/// The part, on the figure in hand, stands once more through every motion, from each place it has, each time `rise` higher. Its
/// first place stays the first: a part made with others is made as they stand there.
fn steps(motions: &[Motion], rise: f64) -> impl Iterator<Item = Carry> {
    motions.iter().zip(1_u32..).map(move |(motion, k)| Carry { motion: *motion, rise: rise * f64::from(k) })
}

fn stood(
    cx: &mut Cx,
    taken: &[solids::Taken],
    motions: Result<Vec<Motion>, Fault>,
    rise: f64,
) -> Result<Vec<Edit>, &'static str> {
    let (_, figure) = extrude::figure(cx)?;
    let motions = motions.map_err(refusal)?;
    let by: Vec<_> = steps(&motions, rise).collect();
    let edits = solids::linked(taken, &by, &figure).map_err(|why| why.short())?;
    for edit in &edits {
        if let Edit::SetPart { def, .. } = edit {
            cx.notes.push(format!("stands {} in {} places", def.name, def.places.len()));
        }
    }
    Ok(edits)
}

/// `{"items": ids, "columns": n, "rows": n, "spacing": [x, y]}`, or round a centre
/// `{"items": ids, "base": ref, "count": n, "degrees": number}`, a full turn when `degrees` is left out. With `"part": id` for
/// the items the solid stands again so, on the plane of its figure, which is the sheet, and with `"rise": mm` each place so much
/// higher than the one before; with `"crossings": true`, on every crossing of the grid.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let (items, part) = (f.opt::<Vec<String>>("items")?, f.opt::<String>("part")?);
        if items.is_some() == part.is_some() {
            return Err(Error::new("give `items`, or `part` for a solid"));
        }
        let crossings = f.or("crossings", false)?;
        let has = |keys: &[&str]| keys.iter().any(|k| matches!(f.get(k), Ok(Some(_))));
        if has(&["place"]) && (part.is_none() || crossings) {
            return Err(Error::new("A place needs a solid in rows or round a point"));
        }
        let rise = f.or("rise", 0.0)?;
        if part.is_none() && has(&["rise"]) {
            return Err(Error::new("`rise` goes with `part`: lines lie in their sheet"));
        }
        let motions = match (has(&["columns", "rows", "spacing"]), has(&["base", "count", "degrees"])) {
            (false, false) if crossings && part.is_some() && rise == 0.0 => None,
            _ if crossings => return Err(Error::new("`crossings` goes with `part` and nothing else")),
            (true, false) => {
                let [x, y]: [f64; 2] = f.req("spacing")?;
                Some(rows(f.req("columns")?, f.req("rows")?, Vec2::new(x, y), rise))
            }
            (false, true) => {
                let centre = crate::refs::curves(cx).resolve(&f.req("base")?, TOL);
                let centre = centre.ok_or_else(|| Error::new("reference does not resolve").in_field("base"))?;
                Some(round(centre, f.req("count")?, f.or("degrees", 360.0)?, rise))
            }
            _ => return Err(Error::new("give columns, rows and spacing, or base and count with degrees if need be")),
        };
        Ok::<_, Error>((items.unwrap_or_default().into_iter().map(ItemId).collect::<Vec<_>>(), part, motions, rise))
    };
    let (items, part, motions, rise) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    if let Some(id) = part {
        let part = crate::combine::part(cx, &id)?;
        if part.def.of != *cx.sheet {
            return Err(format!("{} is repeated on its own figure: open {}", part.def.name, part.def.of.0));
        }
        let place = solids::placed(&Fields::of(args).map_err(|e| e.to_string())?, &[part])?;
        return match motions {
            Some(motions) => stood(cx, &[(part, place)], motions, rise).map_err(Into::into),
            None => crossings::stood(cx, part).map_err(|fault| fault.words()),
        };
    }
    let motions = motions.unwrap_or(Err(Fault::Alone));
    solids::tell(cx, &items, "array takes `part` for a solid");
    copies(cx, &items, motions).map_err(|refused| match refused {
        Refused::Numbers(fault) => refusal(fault).into(),
        Refused::Item(fault) => why(fault),
    })
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(ArrayTool {
        items: vec![],
        parts: Vec::new(),
        way: 0,
        numbers: [[Some(3.0), Some(2.0)], [Some(6.0), Some(360.0)]],
        rise: Some(0.0),
        base: None,
    })
}

/// In rows and columns, pick a base point, then where the nearest copy across and up puts it. Round a centre, pick
/// the centre.
struct ArrayTool {
    /// What is selected: with solids picked, the lines that none of them is drawn by.
    items: Vec<ItemId>,
    parts: Vec<(PartId, Option<PlaceId>)>,
    /// Which of [`WAYS`].
    way: usize,
    /// Columns and rows, then places and degrees, as typed; nothing where what is typed is no number.
    numbers: [[Option<f64>; 2]; 2],
    /// How much higher each place of a solid stands than the one before.
    rise: Option<f64>,
    base: Option<Point2>,
}

/// From the third on the solids made from what is selected stand again, and only the lines of no solid are copied.
const WAYS: &[&str] = &["Grid", "Ring", "Solids in a grid", "Solids in a ring", "Solids on every crossing"];
const SOLIDS: usize = 2;
const ON_CROSSINGS: usize = 4;

impl ArrayTool {
    /// How many of the ways there are for what is selected.
    fn ways(&self, book: &Book, sheet: &SheetId) -> usize {
        match (solids::of(book, sheet, &self.items).is_empty(), book.live_grid().is_some()) {
            (true, _) => 2,
            (false, there) => ON_CROSSINGS + usize::from(there),
        }
    }

    fn round(&self) -> bool {
        self.way % 2 == 1
    }

    /// The copies with the pointer at `at`; `None` before the base point is picked.
    fn motions(&self, at: Point2) -> Option<Result<Vec<Motion>, Fault>> {
        let whole = |n: f64| if n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n) { n as u32 } else { 0 };
        let [a, b] = self.numbers[usize::from(self.round())].map(Option::unwrap_or_default);
        if self.round() {
            return Some(round(at, whole(a), b, self.rising()));
        }
        self.base.map(|base| rows(whole(a), whole(b), at - base, self.rising()))
    }

    /// Which way a single row of them goes; `None` for columns and rows, whose spacing takes two numbers.
    fn row(&self) -> Option<Vec2> {
        match self.numbers[0].map(Option::unwrap_or_default) {
            [_, 1.0] => Some(Vec2::new(1.0, 0.0)),
            [1.0, _] => Some(Vec2::new(0.0, 1.0)),
            _ => None,
        }
    }

    /// The copies stand where the motions put them, and the tool is done.
    fn stand(&self, motions: Result<Vec<Motion>, Fault>, cx: &mut Cx) -> Outcome {
        let mut items = self.items.clone();
        if self.way >= SOLIDS {
            let all: Vec<solids::Taken> = if self.parts.is_empty() {
                solids::of(cx.book, cx.sheet, &items).into_iter().map(|p| (p, None)).collect()
            } else {
                solids::picked(&self.parts, cx.book)
            };
            solids::own_lines(&all.iter().map(|(p, _)| *p).collect::<Vec<_>>(), &mut items, cx.sheet);
            let lines = if items.is_empty() { Ok(Vec::new()) } else { copies(cx, &items, motions.clone()) };
            let mut edits = match stood(cx, &all, motions, self.rising()) {
                Ok(edits) => edits,
                Err(why) => return Outcome::refusal(why),
            };
            return match lines {
                Ok(lines) => {
                    edits.extend(lines);
                    let said =
                        (self.rising() != 0.0 && !items.is_empty()).then(|| solids::lines_stay(items.len()).to_owned());
                    Outcome { said, ..Outcome::done(edits) }
                }
                Err(Refused::Numbers(fault)) => Outcome::refusal(refusal(fault)),
                Err(Refused::Item(_)) => Outcome::refusal("a copy leaves model space"),
            };
        }
        match copies(cx, &items, motions) {
            Ok(edits) => Outcome::done(edits),
            Err(Refused::Numbers(fault)) => Outcome::refusal(refusal(fault)),
            Err(Refused::Item(_)) => Outcome::refusal("a copy leaves model space"),
        }
    }

    /// Lines lie in their sheet: only a solid stands higher.
    fn rising(&self) -> f64 {
        if self.way >= SOLIDS { self.rise.unwrap_or_default() } else { 0.0 }
    }

    fn in_model(&self, cx: &Cx, at: Point2) -> Outcome {
        let mut space = InSpace { copies: true, ..InSpace::default() };
        if let Some(Ok(motions)) = self.motions(at) {
            let parts = solids::picked(&self.parts, cx.book);
            for by in steps(&motions, self.rising()).take(SHOWN) {
                for part in &parts {
                    space.edges.extend(solids::edges(cx, *part, Some(&by)));
                    if space.edges.len() >= SHOWN {
                        return Outcome::clear().in_space(space);
                    }
                }
            }
            if !self.items.is_empty()
                && let Ok((_, figure)) = extrude::figure(cx)
            {
                space.edges.extend(figures::shown(&figure, &self.draft(at, cx).parts));
            }
        }
        Outcome::clear().in_space(space)
    }

    fn draft(&self, at: Point2, cx: &Cx) -> Draft {
        let mut draft = Draft::default();
        if self.way == ON_CROSSINGS {
            let Ok((_, plan)) = extrude::figure(cx) else { return draft };
            let all = solids::of(cx.book, cx.sheet, &self.items);
            let segs = all.into_iter().flat_map(|part| crossings::seen(cx, part, &plan)).collect();
            draft.parts.push(paint::Part { geom: Geom::Lines { segs, width: cx.units_per_px }, colour: GUIDE });
            return draft;
        }
        let (Some(Ok(motions)), Some(sheet)) = (self.motions(at), cx.active()) else {
            return draft;
        };
        let items: Vec<_> = self.items.iter().filter_map(|id| sheet.item(id).filter(|i| !i.meta.deleted)).collect();
        let every = motions.iter().flat_map(|m| items.iter().enumerate().map(move |(i, item)| (m, i, *item)));
        for (motion, index, item) in every.take(SHOWN) {
            let Ok(placed) = carried_item(item, (*motion).into(), index, TOL) else { return Draft::default() };
            draft.parts.extend(Derived::on(cx.book, cx.print(), &placed).parts);
        }
        draft
    }
}

impl Steps for ArrayTool {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(self.base)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if !self.parts.is_empty() && !take {
            return self.in_model(cx, at);
        }
        if take && self.way == ON_CROSSINGS {
            let mut edits = Vec::new();
            for part in solids::of(cx.book, cx.sheet, &self.items) {
                match crossings::stood(cx, part) {
                    Ok(more) => edits.extend(more),
                    Err(fault) => return Outcome::refusal(fault.short()),
                }
            }
            return Outcome::done(edits);
        }
        if take {
            let Some(motions) = self.motions(at) else {
                self.base = Some(at);
                return shown(mark, self.draft(at, cx).parts);
            };
            return self.stand(motions, cx);
        }
        shown(mark, self.draft(at, cx).parts)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let typed: Vec<Option<f64>> = json::from_str(text).unwrap_or_default();
                self.numbers[usize::from(self.round())] = [0, 1].map(|k| typed.get(k).copied().flatten());
                if self.way >= SOLIDS {
                    self.rise = typed.get(2).copied().flatten();
                }
            }
            Act::Part(id, place) => {
                let Some(part) = cx.book.part(id).filter(|p| !p.meta.deleted) else { return Heard::Not };
                solids::pick(&mut self.parts, part, *place, cx.book);
                self.way = SOLIDS + usize::from(self.round());
            }
            Act::Parts(parts) => {
                solids::join(&mut self.parts, parts, &mut self.items, cx);
                self.way = SOLIDS + usize::from(self.round());
            }
            Act::Measure(n) if let (Some(base), Some(way)) = (self.base, self.row()) => {
                let Some(motions) = self.motions(base + way * *n) else { return Heard::Not };
                return Heard::Done(self.stand(motions, cx));
            }
            Act::Cycle if !self.parts.is_empty() => {
                self.way = SOLIDS + usize::from(!self.round());
                self.base = None;
            }
            Act::Cycle => {
                self.way = (self.way + 1) % self.ways(cx.book, cx.sheet);
                self.base = None;
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        self.parts.clear();
        Outcome::clear()
    }

    fn forget(&mut self) {
        self.base = None;
    }

    fn begun(&self) -> bool {
        self.base.is_some()
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        Some(self.parts.clone())
    }

    fn status(&self) -> Status {
        Status { selected: self.items.len(), choice: Some([usize::from(self.round()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let ways = &WAYS[..self.ways(at.book, at.sheet)];
        let [a, b] = self.numbers[usize::from(self.round())];
        if self.way == ON_CROSSINGS {
            return Talk::new("Click to stand it on every crossing of the grid").way(
                &["crossings"],
                "Way",
                self.way,
                ways,
            );
        }
        let talk = if self.round() {
            Talk::new("Pick the centre").number(&["count"], "Places", Number::count(a, 2)).number(
                &["degrees"],
                "Degrees",
                Number::angle(b),
            )
        } else {
            let wants = match self.base {
                None => "Pick a base point, then the place of the next copy across and up",
                Some(_) => "Pick the place of the next copy across and up, or type how far away it is",
            };
            let step = match self.row() {
                _ if self.base.is_none() => Step::default(),
                Some(_) => Step::Own("Spacing"),
                None => Step::Corner,
            };
            Talk::new(wants).step(step).number(&["columns"], "Columns", Number::count(a, 1)).number(
                &["rows"],
                "Rows",
                Number::count(b, 1),
            )
        };
        let talk = if self.way >= SOLIDS { talk.number(&["rise"], "Rise", Number::offset(self.rise)) } else { talk };
        if !self.parts.is_empty() {
            return talk.way(&["part", "place"], "Way", usize::from(self.round()), &WAYS[..SOLIDS]);
        }
        talk.way(if self.round() { &["base", "count"] } else { &["spacing", "base"] }, "Way", self.way, ways)
    }
}
