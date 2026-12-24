//! Union, Subtract and Intersect, by pick and by call: a part is joined with others, has them taken out, or keeps what it
//! has in common with them (PLAN K2c). The part only names the others, so the solid follows both drawings, and one undo
//! gives each its own solid again.

use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{By, Part, PartId, Path, Place, With};
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

use crate::refs::TOL;
use crate::tool::APERTURE_PX;

const WITH: Field = (
    "with",
    r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"The ids of the parts it is joined with, cut by or compared with, where they stand. They are seen in it alone then, and it follows their drawings too."}"#,
);

/// The command as it is offered.
pub(crate) const UNION_ENTRY: Entry =
    Entry::tool(&ludwig::UNION, union, Call::new(union_call, r#"{"part":"part","with":["other"]}"#));

/// What a program writes to call `union`.
pub(crate) const UNION_TAKES: Takes = Takes { id: "union", fields: &[fields::PART, WITH, fields::REMOVE] };

/// The command as it is offered.
pub(crate) const SUBTRACT_ENTRY: Entry =
    Entry::tool(&ludwig::SUBTRACT, subtract, Call::new(subtract_call, r#"{"part":"part","with":["other"]}"#));

/// What a program writes to call `subtract`.
pub(crate) const SUBTRACT_TAKES: Takes = Takes { id: "subtract", fields: &[fields::PART, WITH, fields::REMOVE] };

/// The command as it is offered.
pub(crate) const INTERSECT_ENTRY: Entry =
    Entry::tool(&ludwig::INTERSECT, intersect, Call::new(intersect_call, r#"{"part":"part","with":["other"]}"#));

/// What a program writes to call `intersect`.
pub(crate) const INTERSECT_TAKES: Takes = Takes { id: "intersect", fields: &[fields::PART, WITH, fields::REMOVE] };

const NO_PART: &str = "pick the outline of a part: Extrude makes one";
const ITSELF: &str = "pick another part: this one is the part to change";

pub(crate) fn live<'a>(cx: &Cx<'a>) -> impl DoubleEndedIterator<Item = &'a Part> + use<'a> {
    cx.book.parts.iter().filter(|p| !p.meta.deleted)
}

pub(crate) fn part<'a>(cx: &Cx<'a>, id: &str) -> Result<&'a Part, String> {
    live(cx).find(|p| p.meta.id == id).ok_or_else(|| {
        let all: Vec<String> = live(cx).map(|p| format!("{} ({})", p.meta.id, p.def.name)).collect();
        format!("no part {id}; {}", if all.is_empty() { "there is none".into() } else { all.join(", ") })
    })
}

/// `of` made with each of `others` as `by` says, in place of the way it was made with it before; or no more, without `by`.
fn with(of: &Part, others: &[PartId], by: Option<By>) -> Vec<Edit> {
    let mut def = of.def.clone();
    for id in others {
        match (by, def.with.iter_mut().find(|w| w.part == *id)) {
            (Some(by), Some(old)) => old.by = by,
            (Some(by), None) => def.with.push(With { by, part: id.clone() }),
            (None, _) => def.with.retain(|w| w.part != *id),
        }
    }
    (def != of.def).then(|| Edit::SetPart { id: of.id(), def }).into_iter().collect()
}

/// What is done, for the person who is asked.
fn said(by: Option<By>, of: &str, other: &str) -> String {
    match by {
        Some(By::Join) => format!("joins {other} to {of}"),
        Some(By::Cut) => format!("takes {other} out of {of}"),
        Some(By::Common) => format!("leaves of {of} what it has in common with {other}"),
        None => format!("parts {other} from {of} again"),
    }
}

/// `{"part": id, "with": [id, ...]}`; with `"remove": true` the part is made with those no more, whichever way it was.
fn call(args: &Value, cx: &mut Cx, by: By) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no 3D".into());
    }
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let of: String = fields.req("part").map_err(|e| e.to_string())?;
    let others: Vec<String> = fields.req("with").map_err(|e| e.to_string())?;
    let remove = fields.or("remove", false).map_err(|e| e.to_string())?;
    let of = part(cx, &of)?;
    if others.is_empty() {
        return Err("`with` names at least one other part".into());
    }
    let by = (!remove).then_some(by);
    let mut ids = Vec::new();
    for other in &others {
        // A part that is gone can still be taken off the list.
        let name = match part(cx, other) {
            Ok(found) => found.def.name.clone(),
            Err(_) if remove => other.clone(),
            Err(why) => return Err(why),
        };
        if remove && !of.def.with.iter().any(|w| w.part.0 == *other) {
            return Err(format!("{} is not made with {name}", of.def.name));
        }
        cx.notes.push(said(by, &of.def.name, &name));
        ids.push(PartId(other.clone()));
    }
    Ok(with(of, &ids, by))
}

pub(crate) fn union_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    call(args, cx, By::Join)
}

pub(crate) fn subtract_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    call(args, cx, By::Cut)
}

pub(crate) fn intersect_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    call(args, cx, By::Common)
}

pub(crate) fn union() -> Box<dyn Tool> {
    Box::new(Combine { by: By::Join, of: None })
}

pub(crate) fn subtract() -> Box<dyn Tool> {
    Box::new(Combine { by: By::Cut, of: None })
}

pub(crate) fn intersect() -> Box<dyn Tool> {
    Box::new(Combine { by: By::Common, of: None })
}

/// The part to change is picked, then each other one, a step each: by its outline, or in 3D by any face. Escape ends it, as it does any operator.
struct Combine {
    by: By,
    of: Option<PartId>,
}

/// The part whose outline is nearest the pointer. Where two run together, as a door's does along its wall, it is not `of`,
/// the one that is picked already; else the last made. Of two halves of one outline it is the one on that side.
pub(crate) fn under<'a>(cx: &mut Cx<'a>, at: Point2, of: Option<&PartId>) -> Result<&'a Part, &'static str> {
    let curves = crate::call::curves(cx);
    let far = |p: &Part| {
        let own = curves.iter().filter(|(i, _)| curves.key(*i).is_some_and(|c| c.item == p.def.outline));
        own.filter_map(|(_, c)| c.nearest(at)).map(|(_, near)| near.distance(at)).fold(f64::INFINITY, f64::min)
    };
    let mut best: Option<(f64, &Part)> = None;
    for part in live(cx).filter(|p| p.def.of == *cx.sheet && crate::split::keeps(cx, &p.def, at)) {
        let d = far(part);
        let first = |p: &Part| of.is_some_and(|id| p.meta.id == id.0);
        if best.is_none_or(|(least, was)| d < least - TOL.mm() || d <= least + TOL.mm() && (first(was) || !first(part)))
        {
            best = Some((d, part));
        }
    }
    best.filter(|(d, _)| *d <= APERTURE_PX * cx.units_per_px).map(|(_, part)| part).ok_or(NO_PART)
}

/// The outline of a part of the active sheet, in the pen in hand.
pub(crate) fn outline(cx: &Cx, p: &Part) -> Option<paint::Part> {
    let item = cx.book.sheet(&p.def.of).filter(|s| s.id() == *cx.sheet)?.item(&p.def.outline)?;
    let path = crate::extrude::closed(item)?;
    Some(paint::path(&Path::new(path, cx.nib()), cx.style.pen, Place::IDENTITY))
}

impl Combine {
    fn drawn(&self, cx: &Cx, hover: Option<&Part>) -> Draft {
        let of = self.of.as_ref().and_then(|id| cx.book.part(id));
        Draft { parts: of.into_iter().chain(hover).filter_map(|p| outline(cx, p)).collect(), hidden: Vec::new() }
    }

    fn choose(&mut self, picked: &Part, cx: &mut Cx) -> Outcome {
        let Some(of) = self.of.as_ref().and_then(|id| live(cx).find(|p| p.meta.id == id.0)) else {
            self.of = Some(picked.id());
            return Outcome::draft(self.drawn(cx, None));
        };
        if of.meta.id == picked.meta.id {
            return Outcome::refusal(ITSELF);
        }
        let edits = with(of, &[picked.id()], Some(self.by));
        if edits.is_empty() {
            return Outcome::refusal("that is done already: it shows in 3D");
        }
        Outcome { draft: Some(self.drawn(cx, None)), ..Outcome::commit(edits) }
    }
}

impl Tool for Combine {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => match under(cx, p.at, self.of.as_ref()) {
                Ok(part) => self.choose(part, cx),
                Err(why) => Outcome::refusal(why),
            },
            Event::Move { p } | Event::Hover { p } => {
                let hover = under(cx, p.at, self.of.as_ref()).ok();
                Outcome::draft(self.drawn(cx, hover))
            }
            Event::Cancel => Outcome::draft(self.drawn(cx, None)),
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        let Act::Part(id) = act else { return Outcome::default() };
        let picked = live(cx).find(|p| p.meta.id == id.0);
        picked.map_or_else(Outcome::default, |part| self.choose(part, cx))
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.of = None;
        Outcome::clear()
    }

    fn abort(&mut self) -> Outcome {
        self.of = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.of.is_some()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.of.is_some()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(match (&self.of, self.by) {
            (None, _) if at.solids => "Pick the part to change",
            (None, _) => "Pick the outline of the part to change",
            (_, By::Join) => "Pick each part to join to it · Esc ends",
            (_, By::Cut) => "Pick each part to take out of it · Esc ends",
            (_, By::Common) => "Pick the part whose common piece stays · Esc ends",
        })
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
