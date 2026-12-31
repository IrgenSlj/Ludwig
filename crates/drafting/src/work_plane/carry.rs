//! Move drawing (V169): the drawing in hand goes to another height or stands upright, with the tracing paper over it and the solids
//! drawn on it. What is on the drawing keeps its own coordinates, so nothing of it is drawn again.

use super::{Does, UPRIGHT, WAYS, Work, plane, sound};
use crate::combine::live;
use crate::solids::{Fault, whole, window};
use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Anchor, Item, ItemId, Part, Sheet};
use ludwig_book::part::Definition;
use ludwig_book::places::Pose;
use ludwig_book::{placed, section};
use ludwig_math::curve::Plane;
use ludwig_math::vec::Dir3;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};

pub(crate) const COMMAND: Command = Command::new(
    "Puts the drawing on another plane, with its solids.",
    Entry::tool(
        &ludwig::MOVE_DRAWING,
        || Box::new(Work { way: WAYS.len() - 1, does: Does::Move { alone: false }, ..Work::default() }),
        Call::new(call, r#"{"level":2800}"#),
    ),
    &[fields::LEVEL, fields::NORMAL, fields::POSITIONS, fields::FRAME, fields::ALONE],
);

const NONE: &str = "Open a drawing in model mm first";

/// Where a drawing goes.
pub(super) enum To {
    /// A face, or a plane through a point. A drawing that is parallel to it steps there and keeps its axes.
    Plane(Frame),
    /// Three points, which say its zero and its axes.
    Axes(Frame),
    /// So far along x, y or z from the model's zero, across that axis.
    At(usize, f64),
}

impl To {
    fn of(self, was: &Frame) -> Option<Frame> {
        let there = match self {
            To::Axes(frame) => return Some(frame),
            To::Plane(frame) => frame,
            To::At(axis, far) => {
                let Frame::Plane { origin: mut at, .. } = *was else { return None };
                let (n, across) =
                    [(Dir3::X, &mut at.x), (Dir3::Y, &mut at.y), (Dir3::Z, &mut at.z)].into_iter().nth(axis)?;
                *across = far;
                Frame::upright(Plane::new(at, n))
            }
        };
        Some(was.stepped_to(&there).unwrap_or(there))
    }
}

/// The solids drawn on these sheets with all they are made with, less what shapes one that stays.
fn with_them<'a>(cx: &Cx<'a>, sheets: &[&Sheet]) -> (Vec<&'a Part>, Vec<(&'a Part, &'a Part)>) {
    let drawn: Vec<&Part> = live(cx).filter(|p| sheets.iter().any(|s| s.id() == p.def.of)).collect();
    let mut goes = whole(cx, &drawn);
    let stays = window::torn(cx, &[], &mut goes, |part| part);
    (goes, stays)
}

/// A view that every project has is a drawing like any other once it was put somewhere: heights on it are over its own plane then.
fn lifts(sheet: &Sheet) -> impl Iterator<Item = Edit> {
    let lift = |item: &Item| {
        let high = section::over(sheet, item).filter(|high| Some(*high) != item.high)?;
        Some(Edit::Lift { sheet: sheet.id(), id: ItemId(item.meta.id.clone()), high: Some(high) })
    };
    sheet.live().filter_map(lift)
}

pub(super) fn edits(cx: &mut Cx, to: To, alone: bool) -> Result<Vec<Edit>, String> {
    let (drawing, over) = placed::stack(cx.book, cx.sheet).ok_or(NONE)?;
    let Anchor::View { frame: was, .. } = &drawing.head.anchor else { return Err(NONE.into()) };
    if matches!(to, To::At(2, _)) && !was.is_plan() {
        return Err(format!(
            "{} stands upright, and a height would lay it flat: pick a plane for it",
            drawing.head.name
        ));
    }
    let now = to.of(was).ok_or(NONE)?;
    sound(&now)?;
    if now == *was {
        return Err(format!("{} lies there already", drawing.head.name));
    }
    if section::follows(drawing) && now.is_plan() != was.is_plan() {
        return Err(format!("{} shows what its plane cuts, so it keeps its direction", drawing.head.name));
    }
    let sheets: Vec<&Sheet> = std::iter::once(drawing).chain(over).collect();
    let mut edits: Vec<Edit> = sheets.iter().map(|sheet| Edit::PlaceSheet { sheet: sheet.id(), frame: now }).collect();
    edits.extend(sheets.iter().flat_map(|sheet| lifts(sheet)));
    if alone {
        return Ok(edits);
    }
    let (goes, stays) = with_them(cx, &sheets);
    let (from, to) = (Pose::from(was), Pose::from(&now));
    for part in &goes {
        let places = part.def.places.mapped(|p| p.pose.carried(from, to)).ok_or_else(|| Fault::Outside.words())?;
        edits.push(Edit::SetPart { id: part.id(), def: Definition { places, ..part.def.clone() } });
    }
    window::told(&goes, &stays, &mut cx.notes);
    Ok(edits)
}

/// What the hand is told, as 3D shows the solids and not the lines of a drawing.
pub(super) fn said(cx: &mut Cx) -> String {
    let name = placed::stack(cx.book, cx.sheet).map_or("the drawing", |(drawing, _)| &drawing.head.name);
    let mut all = vec![format!("Moved {name}")];
    all.append(&mut cx.notes);
    all.join("; ")
}

/// `{"level": 2800}` puts the drawing of the call at that height; `normal` with `positions`, three `positions` or a `frame` name
/// a plane as they do for Work plane. `"alone": true` leaves the solids where they stand.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|why| why.to_string())?;
    let level = fields.opt::<f64>("level").map_err(|why| why.to_string())?;
    let alone = fields.or("alone", false).map_err(|why| why.to_string())?;
    let to = match (level, plane(&fields)?) {
        (Some(level), None) => To::At(2, level),
        (None, Some(to)) => to,
        _ => return Err("Give its `level`, or a plane: `normal` and `positions`, or `frame`".into()),
    };
    edits(cx, to, alone)
}

impl Work {
    /// What Move drawing asks for next.
    pub(super) fn asks(&self, alone: bool, at: &Where) -> Talk {
        let Some((drawing, _)) = placed::stack(at.book, at.sheet) else { return Talk::new(NONE) };
        let name = &drawing.head.name;
        let wants = match (self.way, self.picks.len()) {
            (0, _) => format!("Pick a flat face for {name}"),
            (1, 0) => "Pick a straight edge".into(),
            (_, 1) => "Pick a point along its X axis".into(),
            (_, 2) => "Pick a point towards its Y axis".into(),
            (way, _) if way < UPRIGHT => format!("Pick where the zero of {name} goes"),
            (way, _) if way + 1 < WAYS.len() => format!("Pick where {name} stands, or type its {}", WAYS[way]),
            _ => format!("Pick how high {name} lies, or type its height"),
        };
        let wants = if alone { format!("{wants} · its solids stay") } else { wants };
        let talk = Talk::new(wants).way(&[], "Plane", self.way, &WAYS);
        let talk = talk.does(&["alone"], if alone { "Take its solids along" } else { "Leave its solids" });
        match self.way.checked_sub(UPRIGHT) {
            Some(axis) => talk.step(Step::Own(["X", "Y", "Height"][axis])),
            None => talk,
        }
    }
}
