//! Extrude by pick and by call: a closed path of a figure becomes a part, a solid that goes a depth from the figure's
//! plane (PLAN L4). The closed paths that lie in the outline are its holes. The part only names the paths, so the solid
//! follows every change of the drawing, and one undo takes both back.

use ludwig_book::Point3;
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::layer::Kind;
use ludwig_book::model::{self, Anchor, Body, Definition, How, Item, ItemId, Path, Place, Sheet};
use ludwig_book::{paint, placed};
use ludwig_plane::hit::hits;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

use crate::cut::placed_path;
use crate::refs::TOL;
use crate::tool::APERTURE_PX;

const NOT_A_FIGURE: &str = "a part is made from a figure, a sheet drawn in model mm";
const NO_DEPTH: &str = "type the depth: a number above zero";
const NOT_CLOSED: &str = "pick a closed path, the outline of the part";

/// The active sheet, when it is a figure, and the plane it lies on.
fn figure<'a>(cx: &Cx<'a>) -> Result<(&'a Sheet, Frame), &'static str> {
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

/// The closed paths that lie wholly in the outline and in no other of them, in the order of the sheet.
fn holes(figure: &Sheet, outline: &str, around: &Laid) -> Vec<ItemId> {
    let others = figure.live().filter(|i| i.meta.id != outline).filter_map(|i| Some((i, closed(i)?)));
    // An arc may bulge out between ends that lie inside.
    let meets = |p: &Laid| p.curves().iter().any(|a| around.curves().iter().any(|b| !hits(a, b, TOL).is_empty()));
    let within = |p: &Laid| p.spans().all(|s| around.holds(s.to())) && !meets(p);
    let inside: Vec<_> = others.filter(|(_, p)| within(p)).collect();
    let deeper = |i: usize| inside.iter().enumerate().any(|(j, (_, p))| i != j && p.holds(inside[i].1.start()));
    (0..inside.len()).filter(|&i| !deeper(i)).map(|i| ItemId(inside[i].0.meta.id.clone())).collect()
}

fn edit(cx: &mut Cx, def: Definition) -> Vec<Edit> {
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

/// The name a part gets when none is given.
fn next_name(cx: &Cx) -> String {
    format!("Part {}", cx.book.parts.len() + 1)
}

/// `{"outline": item id, "depth": mm}` on a figure: the part, its holes the closed paths in the outline, standing where
/// the figure lies. `"holes": [item id, ...]` names them instead, `"name"` is its name, and `"origins": [[x, y, z], ...]`
/// stands one occurrence for each point, the figure's origin there and its plane parallel.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let outline: String = fields.req("outline").map_err(|e| e.to_string())?;
    let depth: f64 = fields.req("depth").map_err(|e| e.to_string())?;
    let named = fields.opt::<Vec<String>>("holes").map_err(|e| e.to_string())?;
    let name = fields.opt::<String>("name").map_err(|e| e.to_string())?;
    let origins = fields.opt::<Vec<Point3>>("origins").map_err(|e| e.to_string())?;
    let (sheet, frame) = figure(cx)?;
    if !(depth.is_finite() && depth > 0.0) {
        return Err("`depth` is a number above zero".into());
    }
    let outline = ItemId(outline);
    let around =
        sheet.item(&outline).and_then(closed).ok_or_else(|| format!("{} is no closed path here", outline.0))?;
    let holes = match named {
        Some(ids) => ids.into_iter().map(ItemId).collect(),
        None => holes(sheet, &outline.0, &around),
    };
    let places = origins.map_or_else(|| vec![frame], |all| all.into_iter().map(|p| moved(frame, p)).collect());
    let name = name.unwrap_or_else(|| next_name(cx));
    let about = sheet.item(&outline).map(|i| about(cx, i)).unwrap_or_default();
    Ok(edit(
        cx,
        Definition {
            name,
            of: sheet.id(),
            outline,
            holes,
            how: How::Depth(depth),
            places,
            with: Vec::new(),
            halves: Vec::new(),
            about,
        },
    ))
}

/// The plane parallel to the figure's, its origin at `origin`.
fn moved(frame: Frame, origin: Point3) -> Frame {
    match frame {
        Frame::Plane { u, v, .. } => Frame::Plane { origin, u, v },
        camera => camera,
    }
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Extrude { depth: None, hover: None })
}

/// One pick on the outline makes the part, as deep as the number typed; a hover shows the outline and its holes.
struct Extrude {
    depth: Option<f64>,
    hover: Option<Point2>,
}

impl Extrude {
    fn choose(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        let found = figure(cx).and_then(|(sheet, frame)| {
            let near = crate::cut::nearest(&crate::call::curves(cx), at, APERTURE_PX * cx.units_per_px).cloned()?;
            let item = sheet.item(&near.item).ok_or(NOT_CLOSED)?;
            Ok((sheet, frame, near.item, closed(item).ok_or(NOT_CLOSED)?))
        });
        let (sheet, frame, outline, around) = match found {
            Ok(found) => found,
            Err(message) if place => return Outcome::refusal(message),
            Err(_) => return Outcome::clear(),
        };
        let holes = holes(sheet, &outline.0, &around);
        if place {
            let Some(depth) = self.depth else { return Outcome::refusal(NO_DEPTH) };
            let (name, of, places) = (next_name(cx), sheet.id(), vec![frame]);
            let about = sheet.item(&outline).map(|i| about(cx, i)).unwrap_or_default();
            let def = Definition {
                name,
                of,
                outline,
                holes,
                how: How::Depth(depth),
                places,
                with: Vec::new(),
                halves: Vec::new(),
                about,
            };
            return Outcome::commit(edit(cx, def));
        }
        let rings = holes.iter().filter_map(|id| closed(sheet.item(id)?)).chain([around]);
        let shown =
            rings.map(|path| paint::path(&model::Path::new(path, cx.units_per_px), cx.style.pen, Place::IDENTITY));
        Outcome::draft(Draft { parts: shown.collect(), hidden: Vec::new() })
    }
}

impl Tool for Extrude {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => self.choose(p.at, true, cx),
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                self.choose(p.at, false, cx)
            }
            Event::Cancel => {
                self.hover = None;
                Outcome::clear()
            }
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        let Act::Text { text, .. } = act else { return Outcome::default() };
        self.depth = json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n > 0.0);
        self.hover.map_or_else(Outcome::default, |at| self.choose(at, false, cx))
    }

    fn status(&self) -> Status {
        Status::default()
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
