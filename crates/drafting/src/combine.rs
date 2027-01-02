//! Union, Subtract and Intersect, by pick and by call: a part is joined with others, has them taken out, or keeps what it
//! has in common with them (K2c). The part only names the others, so the solid follows both drawings, and one undo
//! gives each its own solid again.

use crate::Command;
use crate::fields;
use crate::refs::TOL;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{By, Dash, ItemId, Part, PartId, Place, With};
use ludwig_book::paint::{self, Geom, SELECT};
use ludwig_book::places::PlaceId;
use ludwig_book::section;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

/// What a cut alone is told.
const STAYS: Field = (
    "stays",
    r#"{"type":"boolean","description":"They stay solids of their own, in sight, as a column does that a beam is cut to."}"#,
);

const WITH: Field = (
    "with",
    r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"The ids of the parts it is joined with, cut by or compared with, where they stand. They are seen in it alone then, and it follows their drawings too."}"#,
);

pub(crate) const UNION_COMMAND: Command = Command::new(
    "Makes one solid of several.",
    Entry::tool(&ludwig::UNION, union, Call::new(union_call, r#"{"part":"part","with":["other"]}"#)),
    &[fields::PART, WITH, fields::APART],
);

pub(crate) const SUBTRACT_COMMAND: Command = Command::new(
    "Takes solids out of a solid: a door, a window, a hole.",
    Entry::tool(&ludwig::SUBTRACT, subtract, Call::new(subtract_call, r#"{"part":"part","with":["other"]}"#)),
    &[fields::PART, WITH, STAYS, fields::APART],
);

pub(crate) const INTERSECT_COMMAND: Command = Command::new(
    "Keeps what solids share.",
    Entry::tool(&ludwig::INTERSECT, intersect, Call::new(intersect_call, r#"{"part":"part","with":["other"]}"#)),
    &[fields::PART, WITH, fields::APART],
);

const NAMES_ONE: &str = "`with` names at least one other part";
pub(crate) const NO_PART: &str = "pick the outline of a part: Extrude makes one";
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

/// `of` made with each of `others` as `by` says, in place of the way it was made with it before, and whether they are kept; or no
/// more, without `by`.
fn with(of: &Part, others: &[PartId], by: Option<(By, bool)>) -> Vec<Edit> {
    let mut def = of.def.clone();
    for id in others {
        match (by, def.with.iter_mut().find(|w| w.part == *id)) {
            (Some((by, kept)), Some(old)) => (old.by, old.kept) = (by, kept),
            (Some((by, kept)), None) => def.with.push(With { by, part: id.clone(), kept }),
            (None, _) => def.with.retain(|w| w.part != *id),
        }
    }
    (def != of.def).then(|| Edit::SetPart { id: of.id(), def }).into_iter().collect()
}

/// That all places of a solid show what was done to it at the first, where it stands in several: easy to miss, as the others may stand in other solids.
fn everywhere(of: &Part) -> Option<String> {
    let places = of.def.places.len();
    (places > 1)
        .then(|| format!("as {} stands at its first place, and all its {places} places show the same", of.def.name))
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

/// `{"part": id, "with": [id, ...]}`; with `"apart": true` the part is made with those no more, whichever way it was, or without
/// `with` with none that this row made it with.
fn call(args: &Value, cx: &mut Cx, by: By) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no 3D".into());
    }
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let of: String = fields.req("part").map_err(|e| e.to_string())?;
    let others: Option<Vec<String>> = fields.opt("with").map_err(|e| e.to_string())?;
    let apart = fields.or("apart", false).map_err(|e| e.to_string())?;
    let kept = by == By::Cut && fields.or("stays", false).map_err(|e| e.to_string())?;
    let of = part(cx, &of)?;
    let others = match others {
        None if apart => of.def.with.iter().filter(|w| w.by == by).map(|w| w.part.0.clone()).collect(),
        others => others.unwrap_or_default(),
    };
    if others.is_empty() {
        return Err(if apart { format!("{} is not made with any", of.def.name) } else { NAMES_ONE.into() });
    }
    let by = (!apart).then_some((by, kept));
    let mut ids = Vec::new();
    for other in &others {
        // A part that is gone can still be taken off the list.
        let name = match part(cx, other) {
            Ok(found) => found.def.name.clone(),
            Err(_) if apart => other.clone(),
            Err(why) => return Err(why),
        };
        if apart && !of.def.with.iter().any(|w| w.part.0 == *other) {
            return Err(format!("{} is not made with {name}", of.def.name));
        }
        cx.notes.push(said(by.map(|(by, _)| by), &of.def.name, &name));
        ids.push(PartId(other.clone()));
    }
    if by.is_some() {
        cx.notes.extend(everywhere(of));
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
    hand(Combine { by: By::Join, of: None, called: String::new(), kept: false })
}

pub(crate) fn subtract() -> Box<dyn Tool> {
    hand(Combine { by: By::Cut, of: None, called: String::new(), kept: false })
}

pub(crate) fn intersect() -> Box<dyn Tool> {
    hand(Combine { by: By::Common, of: None, called: String::new(), kept: false })
}

/// The part to change is picked, then each other one, a step each: by its outline, or in 3D by any face. Escape ends it, as it does any operator.
struct Combine {
    by: By,
    of: Option<PartId>,
    /// Its name, for the words: of two on one line the person sees which one it is; and where it stands in several places, that the first counts.
    called: String,
    /// What a cut takes out stays a solid of its own.
    kept: bool,
}

/// The part that a line of the sheet in hand shows, where that is a section, an elevation or a floor plan.
fn shown_by<'a>(cx: &Cx<'a>, line: &ItemId) -> Option<&'a Part> {
    let sheet = cx.active()?;
    let (part, _) = section::solid_of(sheet, sheet.item(line)?)?;
    cx.book.part(&part).filter(|p| !p.meta.deleted)
}

/// The part whose outline is nearest the pointer, or in a section the one whose line is. Where two run together, as a door's does along its wall, it is not `of`,
/// the one that is picked already; else the last made. Of two halves of one outline it is the one on that side.
pub(crate) fn under<'a>(cx: &mut Cx<'a>, at: Point2, of: Option<&PartId>) -> Result<&'a Part, &'static str> {
    let curves = crate::refs::curves(cx);
    let far = |p: &Part| {
        let own = curves.iter().filter(|(i, _)| curves.key(*i).is_some_and(|c| c.item == p.def.outline));
        own.filter_map(|(_, c)| c.nearest(at)).map(|(_, near)| near.distance(at)).fold(f64::INFINITY, f64::min)
    };
    let own = live(cx).filter(|p| p.def.of == *cx.sheet && crate::split::keeps(cx, &p.def, at)).map(|p| (far(p), p));
    let seen = curves.iter().filter_map(|(i, c)| {
        let part = shown_by(cx, &curves.key(i)?.item)?;
        Some((c.nearest(at)?.1.distance(at), part))
    });
    let mut best: Option<(f64, &Part)> = None;
    for (d, part) in own.chain(seen) {
        let first = |p: &Part| of.is_some_and(|id| p.meta.id == id.0);
        if best.is_none_or(|(least, was)| d < least - TOL.mm() || d <= least + TOL.mm() && (first(was) || !first(part)))
        {
            best = Some((d, part));
        }
    }
    best.filter(|(d, _)| *d <= cx.aperture()).map(|(_, part)| part).ok_or(NO_PART)
}

/// The parts whose outlines are among these, or in a section whose lines are.
pub(crate) fn of_outlines(cx: &Cx, items: &[ItemId]) -> Vec<PartId> {
    let own = live(cx).filter(|p| p.def.of == *cx.sheet && items.contains(&p.def.outline)).map(|p| (p.id(), None));
    let seen = items.iter().filter_map(|id| Some((shown_by(cx, id)?.id(), None)));
    whole(&own.chain(seen).collect::<Vec<_>>())
}

/// The parts among these picks, each once.
pub(crate) fn whole(picks: &[(PartId, Option<PlaceId>)]) -> Vec<PartId> {
    let mut parts: Vec<PartId> = Vec::new();
    for (part, _) in picks {
        if !parts.contains(part) {
            parts.push(part.clone());
        }
    }
    parts
}

/// How wide the outline of what is in hand is marked, screen px.
const MARK_PX: f64 = 2.0;

/// The outline of a part of the active sheet, or in a section its lines there, marked as what is picked is: in the pen in hand it would
/// not show on its own line.
pub(crate) fn outline(cx: &Cx, p: &Part) -> Vec<paint::Part> {
    let Some(sheet) = cx.active() else { return Vec::new() };
    let own = sheet.item(&p.def.outline).filter(|_| p.def.of == *cx.sheet);
    let seen = sheet.live().filter(|i| section::solid_of(sheet, i).is_some_and(|(id, _)| id.0 == p.meta.id));
    let marked = |path| {
        let geom = Geom::Path { path, place: Place::IDENTITY, width: MARK_PX * cx.units_per_px, dash: Dash::Solid };
        paint::Part { geom, colour: SELECT }
    };
    own.and_then(crate::extrude::closed).into_iter().chain(seen.filter_map(crate::extrude::laid)).map(marked).collect()
}

/// What a part is called while it is changed.
fn called(of: &Part) -> String {
    let name = &of.def.name;
    match of.def.places.len() {
        0 | 1 => name.clone(),
        places => format!("{name} (the first of its {places} places counts for all)"),
    }
}

impl Combine {
    fn show(&self, cx: &Cx, hover: Option<&Part>) -> Outcome {
        let of = self.of.as_ref().and_then(|id| cx.book.part(id));
        shown(None, of.into_iter().chain(hover).flat_map(|p| outline(cx, p)))
    }

    /// Several are joined at once. Of the other two ways the part to change comes first, and a window has no first.
    fn hold(&mut self, parts: &[PartId], cx: &mut Cx) -> Outcome {
        if let Some(first) = parts.first().and_then(|id| cx.book.part(id)) {
            self.called = called(first);
        }
        match (parts, self.by) {
            ([], _) => Outcome::default(),
            ([one], _) => {
                self.of = Some(one.clone());
                self.show(cx, None)
            }
            ([one, others @ ..], By::Join) => {
                self.of = Some(one.clone());
                let edits = cx.book.part(one).map(|of| with(of, others, Some((By::Join, false)))).unwrap_or_default();
                Outcome { edits, ..self.show(cx, None) }
            }
            _ => Outcome::refusal("pick the part to change first, then each other one"),
        }
    }

    fn choose(&mut self, picked: &Part, cx: &mut Cx) -> Outcome {
        let Some(of) = self.of.as_ref().and_then(|id| live(cx).find(|p| p.meta.id == id.0)) else {
            self.of = Some(picked.id());
            self.called = called(picked);
            return self.show(cx, None);
        };
        if of.meta.id == picked.meta.id {
            return Outcome::refusal(ITSELF);
        }
        // The same again puts it back, as a second tap puts out a light.
        let done = of.def.with.contains(&With { by: self.by, part: picked.id(), kept: self.kept });
        let edits = with(of, &[picked.id()], (!done).then_some((self.by, self.kept)));
        Outcome { edits, ..self.show(cx, None) }
    }
}

impl Steps for Combine {
    fn picks_solids(&self) -> bool {
        true
    }

    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let parts = of_outlines(cx, &items);
        if parts.is_empty() { unused(&items, NO_PART) } else { self.hold(&parts, cx) }
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        match under(cx, at, self.of.as_ref()) {
            Ok(part) if take => self.choose(part, cx),
            Err(why) if take => Outcome::refusal(why),
            hover => self.show(cx, hover.ok()),
        }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        let id = match act {
            Act::Part(id, _) => id,
            Act::Parts(parts) => return Heard::Done(self.hold(&whole(parts), cx)),
            Act::Cycle if self.by == By::Cut => {
                self.kept = !self.kept;
                return Heard::Again;
            }
            _ => return Heard::Not,
        };
        let picked = live(cx).find(|p| p.meta.id == id.0);
        picked.map_or(Heard::Not, |part| Heard::Done(self.choose(part, cx)))
    }

    fn forget(&mut self) {
        self.of = None;
    }

    fn begun(&self) -> bool {
        self.of.is_some()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.of.is_some()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let of = &self.called;
        let talk = Talk::new(match (&self.of, self.by) {
            (None, _) if at.solids => "Pick the part to change".into(),
            (None, _) => "Pick the outline of the part to change".into(),
            (_, By::Join) => format!("Pick each part to join to {of}, again to part them · Esc ends"),
            (_, By::Cut) => format!("Pick each part to take out of {of}, again to put it back · Esc ends"),
            (_, By::Common) => format!("Pick the part whose piece in common with {of} stays · Esc ends"),
        });
        if self.by == By::Cut { talk.is(&["stays"], "Stays in sight", self.kept) } else { talk }
    }
}
