//! Section and Elevation by pick and by call (S1b, K4): a line on a figure becomes a figure of its own, the parts cut
//! upright along the line, or seen from there. The line only names the plane; the host's engine cuts and looks, in the same
//! step and after every change of the parts (decisions "A section is a figure the engine fills" and "An elevation is seen from
//! a line of the plan").

use crate::Command;
use crate::block::named;
use crate::fields;
use crate::refs::curves;
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Steps, Takes, hand, shown};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Fields, Value};
use ludwig_book::layer::LayerDef;
use ludwig_book::model::{Anchor, Book, Sheet, SheetId};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::pen::Dash;
use ludwig_book::placed::{self, Seen};
use ludwig_book::section::{self, Shows, Side};
use ludwig_book::views::VIEWS;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Cx, GUIDE, Outcome, Status, Tool};

pub(crate) const SECTION_COMMAND: Command = Command::new(
    "Cuts the solids along a line of a plan, and follows them.",
    Entry::tool(&ludwig::SECTION, tool, Call::new(call, r#"{"from":[600,-100],"to":[600,1600],"name":"Section A"}"#)),
    &[fields::FROM, fields::TO, fields::NAME],
);

pub(crate) const ELEVATION_COMMAND: Command = Command::new(
    "Shows the solids from a line of a plan, and follows them.",
    Entry::tool(
        &ludwig::ELEVATION,
        elevation_tool,
        Call::new(elevation_call, r#"{"from":[-100,-500],"to":[1300,-500],"name":"South"}"#),
    ),
    &[fields::FROM, fields::TO, fields::NAME],
);

/// What the commands that cut or look at the parts differ in.
pub(crate) struct Kind {
    pub name: &'static str,
    /// What of the parts the figure shows.
    pub shows: Shows,
    pub not_a_figure: &'static str,
    pub no_part: &'static str,
    /// Why there is no plane to do it by.
    pub no_plane: &'static str,
}

static SECTION: Kind = Kind {
    name: "Section",
    shows: Shows::new(Seen::Section),
    not_a_figure: "a section is cut along a line of a figure, a sheet drawn in model mm",
    no_part: "the book has no part to cut yet: Extrude makes one",
    no_plane: "a section needs two points apart",
};
static ELEVATION: Kind = Kind {
    name: "Elevation",
    shows: Shows::new(Seen::Elevation),
    not_a_figure: "an elevation is seen from a line of a figure, a sheet drawn in model mm",
    no_part: "the book has no part to look at yet: Extrude makes one",
    no_plane: "an elevation needs two points apart",
};
/// How hidden lines are drawn until someone says otherwise, in hundredths of a mm.
const HIDDEN_WEIGHT: u32 = 13;
/// How long the arrows at the line's ends are, screen px.
const ARROW_PX: f64 = 18.0;

/// The plane of the figure in hand, when there is something to cut.
pub(crate) fn ready<'a>(cx: &Cx<'a>, kind: &Kind) -> Result<&'a Frame, &'static str> {
    let sheet = cx.book.sheet(cx.sheet).filter(|s| placed::is_figure(s)).ok_or(kind.not_a_figure)?;
    let Anchor::View { frame, .. } = &sheet.head.anchor else { return Err(kind.not_a_figure) };
    if cx.book.parts.iter().all(|p| p.meta.deleted) { Err(kind.no_part) } else { Ok(frame) }
}

/// The parts along the line from `from` to `to`.
fn stand(cx: &mut Cx, kind: &Kind, [from, to]: [Point2; 2], name: Option<String>) -> Result<Vec<Edit>, String> {
    let frame = section::upright(ready(cx, kind)?, from, to).ok_or(kind.no_plane)?;
    make(cx, kind, frame, name)
}

/// The view made is on a sheet of its own, so the words say where.
pub(crate) fn opened(edits: Vec<Edit>) -> Outcome {
    let name = edits.iter().find_map(|e| if let Edit::AddView { name, .. } = e { Some(name.clone()) } else { None });
    let words = name.map(|name| format!("{name} is made: it is in the list of sheets"));
    let out = Outcome::done(edits);
    match words {
        Some(words) => out.saying(words),
        None => out,
    }
}

/// The same for a view that the hand goes on with.
pub(crate) fn gone_to(edits: Vec<Edit>) -> Outcome {
    let made = edits
        .iter()
        .find_map(|e| if let Edit::AddView { id, name, .. } = e { Some((id.clone(), name.clone())) } else { None });
    let out = Outcome::done(edits);
    match made {
        Some((id, name)) => Outcome { opens: Some(id), ..out.saying(name + " is made and open") },
        None => out,
    }
}

/// The figure on that plane, for the engine to fill.
pub(crate) fn make(cx: &mut Cx, kind: &Kind, frame: Frame, name: Option<String>) -> Result<Vec<Edit>, String> {
    let name = named(cx, kind.name, name)?;
    let id = SheetId(format!("sheet-{}", cx.ids.item(None).0));
    let add = Edit::AddView { id: id.clone(), name, frame, shows: kind.shows };
    Ok(vec![add, over_views(cx.book, id)])
}

/// Lays a view over those made before it and under Top and all else: a book opens on the topmost sheet.
fn over_views(book: &Book, sheet: SheetId) -> Edit {
    let under = |s: &&Sheet| section::follows(s) && s.head.stands != Some(Side::Top);
    let before = book.sheets.iter().take_while(under).last();
    Edit::MoveSheet { sheet, above: before.map(Sheet::id) }
}

/// The sheet of a view that every project has. It is made when it is first asked for: one that nobody looks at costs nothing.
pub(crate) fn standing(cx: &mut Cx, which: &str) -> Result<Vec<Edit>, String> {
    let view = VIEWS.iter().find(|v| v.id == which);
    let Some((view, (side, seen))) = view.and_then(|v| Some((v, v.stands()?))) else {
        return Err("`standing` is top, front, back, left, right, section_front or section_right".into());
    };
    let has = |s: &&Sheet| {
        !s.head.meta.deleted && s.head.stands == Some(side) && s.head.shows.is_some_and(|h| h.seen == seen)
    };
    if let Some(there) = cx.book.sheets.iter().find(has) {
        return Err(format!("it is there already: {}", there.head.name));
    }
    // A drawing of the person's own may have that name.
    let name = named(cx, view.name, Some(view.name.into())).unwrap_or_else(|_| [view.name, " (view)"].concat());
    let id = SheetId(format!("sheet-{}", cx.ids.item(None).0));
    let mut edits = view.made(id.clone(), name);
    edits.push(over_views(cx.book, id));
    Ok(edits)
}

/// The one layer for all the hidden lines of the project, so one tap shows or hides them; none when it is there.
fn hidden_layer(cx: &mut Cx) -> Option<Edit> {
    let new = cx.layered && cx.book.layer_named(section::HIDDEN_LAYER, None).is_none();
    let def = LayerDef::new(section::HIDDEN_LAYER.into());
    let def = LayerDef { weight: HIDDEN_WEIGHT, dash: Dash::Dashed, ..def };
    new.then(|| Edit::AddLayer { id: cx.ids.layer(cx.book), def })
}

/// What the view in hand shows of the solids from now on: what lies beyond its cut, and the lines hidden there. What is not
/// said stays, but hidden lines come and go with what lies beyond.
pub(crate) fn switch(cx: &mut Cx, beyond: Option<bool>, hidden: Option<bool>) -> Result<Vec<Edit>, String> {
    let sheet = cx.book.sheet(cx.sheet);
    let Some(now) = sheet.and_then(|s| s.head.shows) else {
        return Err("the drawing in hand is no view of the solids: open a section, an elevation or a floor plan".into());
    };
    if (beyond, hidden) == (Some(false), Some(true)) {
        return Err("hidden lines lie beyond the cut: show that too".into());
    }
    if beyond == Some(false) && sheet.and_then(|s| section::cuts(&s.head)).is_none() {
        let why = match now.seen {
            Seen::Elevation => "an elevation is what lies beyond its line: a section shows its cut alone",
            _ => "this view is what is seen from above: a floor plan shows its cut alone",
        };
        return Err(why.into());
    }
    let beyond = beyond.unwrap_or(now.beyond || hidden == Some(true));
    let hidden = beyond && hidden.unwrap_or(now.hidden);
    if (beyond, hidden) == (now.beyond, now.hidden) {
        return Ok(vec![]);
    }
    let mut edits = vec![Edit::SetShows { sheet: cx.sheet.clone(), beyond, hidden }];
    edits.extend(hidden.then(|| hidden_layer(cx)).flatten());
    Ok(edits)
}

/// `{"from": ref, "to": ref, "name": text}`: the parts cut upright along the line, and what lies beyond the cut, seen from the
/// line's right as it runs.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    along(args, cx, &SECTION)
}

/// The same arguments: the parts seen from the line, from its right as it runs. What lies before the line is left out, and
/// a part it goes through is cut.
pub(crate) fn elevation_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    along(args, cx, &ELEVATION)
}

fn along(args: &Value, cx: &mut Cx, kind: &Kind) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let end = |key: &str| {
        let at: Ref = f.req(key).map_err(|e| e.to_string())?;
        curves(cx).resolve(&at, TOL).ok_or(format!("{key} does not resolve on the sheet's curves"))
    };
    let (from, to) = (end("from")?, end("to")?);
    let name = f.opt::<String>("name").map_err(|e| e.to_string())?;
    stand(cx, kind, [from, to], name)
}

/// Two picks give the line, a third the side that is looked at.
struct Cutter(Vec<Point2>, &'static Kind);

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Cutter(Vec::new(), &SECTION))
}

pub(crate) fn elevation_tool() -> Box<dyn Tool> {
    hand(Cutter(Vec::new(), &ELEVATION))
}

/// The line as it runs with `side` on its left.
fn seen([a, b]: [Point2; 2], side: Point2) -> [Point2; 2] {
    if (b - a).cross(side - a) < 0.0 { [b, a] } else { [a, b] }
}

/// The line, with an arrow at each end to the side that is looked at.
fn arrowed([a, b]: [Point2; 2], looked: bool, units_per_px: f64) -> Part {
    let along = b - a;
    let long = along.length();
    let mut segs = vec![[a, b]];
    if looked && long > 0.0 {
        let u = along * (ARROW_PX * units_per_px / long);
        let left = u.perp();
        for end in [a, b] {
            let tip = end + left;
            segs.extend([[end, tip], [tip, tip - (left + u) * 0.3], [tip, tip - (left - u) * 0.3]]);
        }
    }
    Part { geom: Geom::Lines { segs, width: 1.5 * units_per_px }, colour: GUIDE }
}

impl Steps for Cutter {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.0.len() == 2 { Takes::Side } else { Takes::Place(self.0.first().copied()) }
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if take && let [a, b] = self.0[..] {
            self.0.clear();
            let made = stand(cx, self.1, seen([a, b], at), None);
            return made.map_or_else(|_| Outcome::refusal(self.1.no_plane), opened);
        }
        if take {
            // What would refuse the third pick refuses the first.
            if let Err(why) = ready(cx, self.1) {
                return Outcome::refusal(why);
            }
            if self.0.first().is_some_and(|a| a.distance(at) <= TOL.mm()) {
                return Outcome::refusal(self.1.no_plane);
            }
            self.0.push(at);
        }
        match self.0[..] {
            [a, b] => shown(None, [arrowed(seen([a, b], at), true, cx.units_per_px)]),
            [a] => shown(mark, [arrowed([a, at], false, cx.units_per_px)]),
            _ => shown(mark, None),
        }
    }

    fn back(&mut self) {
        self.0.pop();
    }

    fn forget(&mut self) {
        self.0.clear();
    }

    fn begun(&self) -> bool {
        !self.0.is_empty()
    }

    /// How many of the three picks are made.
    fn status(&self) -> Status {
        Status { choice: (!self.0.is_empty()).then_some([self.0.len(), 3]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new(match self.0.len() {
            0 if std::ptr::eq(self.1, &ELEVATION) => "Pick where the line starts that you look from",
            0 => "Pick where the section line starts",
            1 => "Pick where it ends",
            _ => "Pick the side to look at",
        })
    }
}
