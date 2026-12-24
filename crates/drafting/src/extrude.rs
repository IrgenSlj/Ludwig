//! Extrude by pick and by call: a closed path of a figure becomes a part, a solid that goes a depth from the figure's
//! plane (PLAN L4). The closed paths that lie in the outline are its holes. The part only names the paths, so the solid
//! follows every change of the drawing, and one undo takes both back.

use crate::Command;
use crate::cut::placed_path;
use crate::fields;
use crate::refs::TOL;
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, shown};
use ludwig_book::Point3;
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::layer::Kind;
use ludwig_book::model::{Anchor, Body, Definition, How, Item, ItemId, Part, Path, Sheet};
use ludwig_book::placed;
use ludwig_ops::table::ludwig;
use ludwig_plane::nest::{Lies, Outline, outermost};
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Makes a solid of a closed path, by a height.",
    Entry::tool(&ludwig::EXTRUDE, tool, Call::new(call, r#"{"outline":"room","depth":90}"#)),
    &[
        fields::OUTLINE,
        (
            "depth",
            r#"{"type":"number","exclusiveMinimum":0,"description":"How far the solid goes from the figure's plane, in model mm."}"#,
        ),
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
    ],
);

const NOT_A_FIGURE: &str = "a part is made from a figure, a sheet drawn in model mm";
const NO_DEPTH: &str = "type the depth: a number above zero";
pub(crate) const NOT_CLOSED: &str = "pick a closed path, the outline of the part";

/// The active sheet, when it is a figure, and the plane it lies on.
pub(crate) fn figure<'a>(cx: &Cx<'a>) -> Result<(&'a Sheet, Frame), &'static str> {
    let sheet = cx.book.sheet(cx.sheet).filter(|s| placed::is_figure(s)).ok_or(NOT_A_FIGURE)?;
    let Anchor::View { frame, .. } = sheet.head.anchor else { return Err(NOT_A_FIGURE) };
    Ok((sheet, frame))
}

/// A closed drafted path, where it lies.
pub(crate) fn closed(item: &Item) -> Option<Laid> {
    let Body::Path(Path { path, .. }) = &item.body else { return None };
    let laid = if item.place.is_identity() { path.clone() } else { placed_path(item, path).ok()? };
    (!item.meta.deleted && laid.closed()).then_some(laid)
}

/// The closed paths that lie wholly in the outline, clear of it, and in no other of them, in the order of the sheet.
pub(crate) fn holes(figure: &Sheet, outline: &str, around: &Laid) -> Vec<ItemId> {
    let of = |path: &Laid| Outline::of(path.curves(), TOL);
    let Some(around) = of(around) else { return Vec::new() };
    let inside: Vec<(&Item, Outline)> = figure
        .live()
        .filter(|i| i.meta.id != outline)
        .filter_map(|i| Some((i, of(&closed(i)?)?)))
        .filter(|(_, o)| o.lies(&around, TOL) == Lies::In { touching: false })
        .collect();
    let outlines: Vec<&Outline> = inside.iter().map(|(_, o)| o).collect();
    let clear = |i: &usize| outermost(&outlines, *i, TOL);
    (0..inside.len()).filter(clear).map(|i| ItemId(inside[i].0.meta.id.clone())).collect()
}

/// The part a region of the figure makes, standing where that lies, under the next name.
pub(crate) fn part(
    cx: &Cx,
    (sheet, frame): (&Sheet, Frame),
    outline: ItemId,
    holes: Vec<ItemId>,
    how: How,
) -> Definition {
    Definition {
        name: format!("Part {}", cx.book.parts.len() + 1),
        of: sheet.id(),
        about: sheet.item(&outline).map(|i| about(cx, i)).unwrap_or_default(),
        outline,
        holes,
        how,
        places: vec![frame].into(),
        with: Vec::new(),
        finish: Default::default(),
        halves: Vec::new(),
    }
}

/// `a hole where Column stands`: a hole is called by the part that stands on the same path. None for holes without a name.
fn pierced(cx: &Cx, def: &Definition) -> Option<String> {
    let stands = |hole: &ItemId| {
        let on = |p: &&Part| !p.meta.deleted && p.def.of == def.of && p.def.outline == *hole;
        cx.book.parts.iter().find(on).map(|p| p.def.name.as_str())
    };
    match def.holes.iter().filter_map(stands).collect::<Vec<_>>()[..] {
        [] => None,
        [one] => Some(format!("a hole where {one} stands")),
        [ref more @ .., last] => Some(format!("holes where {} and {last} stand", more.join(", "))),
    }
}

/// The part made by hand, and the words for it: it shows in 3D and not on the drawing in hand.
pub(crate) fn made(cx: &mut Cx, def: Definition) -> Outcome {
    let with = pierced(cx, &def).map(|holes| format!(", with {holes}")).unwrap_or_default();
    let said = format!("{} is made{with}: {IN_3D}", def.name);
    Outcome::commit(edit(cx, def)).saying(said)
}

pub(crate) const IN_3D: &str = "it shows in 3D";

pub(crate) fn edit(cx: &mut Cx, def: Definition) -> Vec<Edit> {
    vec![Edit::AddPart { id: cx.ids.part(cx.book), def }]
}

/// What the layer of its outline says a part is.
fn about(cx: &Cx, outline: &Item) -> About {
    let role = cx.book.layer_of(outline).and_then(|l| l.def.kind).and_then(|kind| match kind {
        Kind::Wall => Some(Role::Wall),
        Kind::Door => Some(Role::Door),
        Kind::Window => Some(Role::Window),
        Kind::Stair => Some(Role::Stair),
        Kind::Furniture => Some(Role::Furniture),
        _ => None,
    });
    About { role, ..About::default() }
}

/// `{"outline": item id, "depth": mm}` on a figure: the part, its holes the closed paths in the outline, standing where
/// the figure lies. `"holes": [item id, ...]` names them instead, `"name"` is its name, and `"origins": [[x, y, z], ...]`
/// stands one occurrence for each point, the figure's origin there and its plane parallel.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    called(args, cx, |fields, _, _| {
        let depth: f64 = fields.req("depth").map_err(|e| e.to_string())?;
        if depth.is_finite() && depth > 0.0 {
            Ok(How::Depth(depth))
        } else {
            Err("`depth` is a number above zero".into())
        }
    })
}

/// The part a call names, made as `how` reads from its fields, the figure and the outline.
pub(crate) fn called(
    args: &Value,
    cx: &mut Cx,
    how: impl FnOnce(&Fields, &Sheet, &Laid) -> Result<How, String>,
) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let outline: String = fields.req("outline").map_err(|e| e.to_string())?;
    let named = fields.opt::<Vec<String>>("holes").map_err(|e| e.to_string())?;
    let name = fields.opt::<String>("name").map_err(|e| e.to_string())?;
    let origins = fields.opt::<Vec<Point3>>("origins").map_err(|e| e.to_string())?;
    let (sheet, frame) = figure(cx)?;
    let outline = ItemId(outline);
    let around =
        sheet.item(&outline).and_then(closed).ok_or_else(|| format!("{} is no closed path here", outline.0))?;
    let how = how(&fields, sheet, &around)?;
    let holes = match named {
        Some(ids) => ids.into_iter().map(ItemId).collect(),
        None => holes(sheet, &outline.0, &around),
    };
    let mut def = part(cx, (sheet, frame), outline, holes, how);
    if let Some(name) = name {
        def.name = name;
    }
    if let Some(holes) = pierced(cx, &def) {
        cx.notes.push(holes);
    }
    if let Some(all) = origins {
        def.places = all.into_iter().map(|p| moved(frame, p)).collect();
    }
    Ok(edit(cx, def))
}

/// The plane parallel to the figure's, its origin at `origin`.
fn moved(frame: Frame, origin: Point3) -> Frame {
    match frame {
        Frame::Plane { u, v, .. } => Frame::Plane { origin, u, v },
        camera => camera,
    }
}

/// What a tool that makes a part says on a sheet that is no figure.
pub(crate) const NO_FIGURE: &str =
    "A part is made from a figure: open one in the sheets, or make one there with New figure";

pub(crate) fn on_figure(at: &Where) -> bool {
    at.book.sheet(at.sheet).is_some_and(ludwig_book::placed::is_figure)
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Extrude { depth: None })
}

/// One pick on the outline makes the part, as deep as the number typed; a hover shows the outline and its holes.
struct Extrude {
    depth: Option<f64>,
}

impl Steps for Extrude {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Curve
    }

    fn step(&mut self, Found { curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let found = figure(cx).and_then(|(sheet, frame)| {
            let outline = curve?.item;
            let around = sheet.item(&outline).and_then(closed).ok_or(NOT_CLOSED)?;
            Ok((sheet, frame, outline, around))
        });
        let (sheet, frame, outline, around) = match found {
            Ok(found) => found,
            Err(message) if take => return Outcome::refusal(message),
            Err(_) => return Outcome::clear(),
        };
        let holes = holes(sheet, &outline.0, &around);
        if take {
            let Some(depth) = self.depth else { return Outcome::refusal(NO_DEPTH) };
            let def = part(cx, (sheet, frame), outline, holes, How::Depth(depth));
            return made(cx, def);
        }
        let rings = holes.iter().filter_map(|id| closed(sheet.item(id)?)).chain([around]);
        shown(None, rings.map(|path| drawn(cx, path)))
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Text { text, .. } = act else { return Heard::Not };
        self.depth = json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n > 0.0);
        Heard::Again
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = if on_figure(at) { "Type the depth, then pick the outline" } else { NO_FIGURE };
        Talk::new(wants).number(&["depth"], "Depth", Number::length(self.depth))
    }
}
