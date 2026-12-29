//! Solids made larger or smaller along the axes of the figure in hand (T11). A solid is its lines and how they are carried, so
//! these are what gets other sizes: along its figure the lines, square to it the depth. So it is still made as it was, and what
//! it is made with, its cuts among them, goes along. A solid that stands in several places has one shape: all of them change,
//! unless those picked become a solid of their own.

use super::places::{level, relaid, rests, seen_from};
use super::sized::{Figure, Seen, Space};
use super::{Fault, Taken, copied, own, places, renamed, take, told, whole, with_tools};
use crate::block::lay;
use crate::combine::live;
use crate::extrude;
use crate::refs::TOL;
use crate::sizes::{By, Sizes};
use crate::transform::{carried_item, relay};
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Item, ItemId, Part, PartId, Sheet, SheetId};
use ludwig_book::part::{Definition, How, axis};
use ludwig_book::placed::is_outlines;
use ludwig_book::places::{PartPlace, PlaceId, Pose};
use ludwig_book::spans;
use ludwig_math::tol::EXTENT;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::{Cx, Edge};
use ludwig_sketchbook::{Dir2, Point2, Point3};

/// What changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Which {
    /// The solids, at all their places.
    Linked,
    /// The places picked, which are a solid of their own from then on.
    Alone,
    /// Copies; the originals stay.
    Copy,
}

/// A solid on its way: what it is, which of its places the scale is said of (none are all), and the scale at these.
struct Going<'a> {
    part: &'a Part,
    def: Definition,
    picked: Vec<PlaceId>,
    space: Space,
}

const LEANS: &str = "it would lean over: it takes one size all ways";
const TURNED: &str = "its places lie turned to one another: pick one of them";
const LOCKED: &str = "its lines are on a locked layer";
const SMALL: &str = "a line of it would shrink to nothing or leave the model";

impl Going<'_> {
    fn is_picked(&self, place: &PartPlace) -> bool {
        self.picked.is_empty() || self.picked.contains(&place.id)
    }

    fn refused(&self, why: &'static str) -> Fault {
        Fault::Of(self.part.def.name.clone(), why)
    }

    /// The first of the places it is said of, and the scale as its lines see it there and at each other of them.
    fn seen(&self) -> Result<(Pose, Seen), Fault> {
        let mut all = self.def.places.iter().filter(|p| self.is_picked(p));
        let first = all.next().ok_or(Fault::Outside)?.pose;
        let of = |at: Pose| self.space.seen(at).ok_or_else(|| self.refused(LEANS));
        let seen = of(first)?;
        for place in all {
            if !of(place.pose)?.as_much(&seen) {
                return Err(self.refused(TURNED));
            }
        }
        Ok((first, seen))
    }
}

/// The edits that make the solids so many times their size along the axes of the figure in hand.
pub(crate) fn scaled(cx: &mut Cx, taken: &[Taken], sizes: &Sizes, which: Which) -> Result<Vec<Edit>, Fault> {
    let (_, figure) = extrude::figure(cx).map_err(Fault::Figure)?;
    let space = Space::of(sizes, &figure).ok_or(Fault::Outside)?;
    let which = settle(taken, which);
    let going = going(cx, taken, &space, which)?;
    let mut edits = Vec::new();
    if which == Which::Alone {
        let said = cx.notes.len();
        for of in going.iter().filter(|g| !g.picked.is_empty()) {
            edits.extend(take(cx, of.part, &of.picked)?);
        }
        cx.notes.truncate(said);
    }
    let all: Vec<&Part> = going.iter().map(|g| g.part).collect();
    let called = if which == Which::Linked { String::new() } else { copied(cx, &all, 0) };
    let mut planned = Vec::with_capacity(going.len());
    for of in &going {
        let plan = Planned::of(cx, of, which, &planned)?;
        planned.push(plan);
    }
    // The lines come before the solids made from them.
    let (mut lines, planned) = laid(cx, &all, planned, which);
    let mut ids: Vec<(PartId, PartId)> = Vec::new();
    let mut keeps = false;
    for (of, Planned { def, even, .. }) in going.iter().zip(planned) {
        let finish = &def.finish;
        keeps |= !even && (finish.shell.is_some() || finish.front.is_some() || finish.back.is_some());
        if which == Which::Linked {
            edits.push(Edit::SetPart { id: of.part.id(), def });
            continue;
        }
        let (about, places) = (def.about.clone(), def.places.clone());
        let mut edit = own(cx, of.part.id(), def, &called, &mut ids);
        if let Edit::AddPart { def, .. } = &mut edit
            && !of.picked.is_empty()
            && which == Which::Alone
        {
            // It is the thing it was, by its number too.
            (def.about, def.places) = (about, places);
        }
        edits.push(edit);
    }
    says(cx, taken, which, &called);
    if keeps {
        cx.notes.push("a wall's thickness and a rim keep their size".into());
    }
    lines.extend(edits);
    Ok(lines)
}

/// The point that solids are scaled from where none is said: their middle on the figure in hand, as high as their foot.
pub(crate) fn foot(cx: &Cx, taken: &[Taken]) -> Option<(Point2, f64)> {
    let (_, figure) = extrude::figure(cx).ok()?;
    let Frame::Plane { origin, u, v } = figure else { return None };
    let up = u.cross(v);
    let low = |place: &PartPlace, part| Some(extent::along(cx.book, part, place.pose, up)?[0]);
    let mut foot = f64::INFINITY;
    for &(part, only) in taken {
        for place in places((part, only)) {
            foot = foot.min(low(place, part)?);
        }
    }
    let high = foot - (origin - Point3::ORIGIN).dot(up);
    Some((super::middle(cx, taken, &figure)?, high)).filter(|_| high.is_finite())
}

/// A solid that stands in one place, or is picked at all of them, is alone already.
fn settle(taken: &[Taken], which: Which) -> Which {
    let some = |(part, _): &Taken| (1..part.def.places.len()).contains(&picks(taken, part).len());
    if which == Which::Alone && !taken.iter().any(some) { Which::Linked } else { which }
}

fn says(cx: &mut Cx, taken: &[Taken], which: Which, called: &str) {
    let does = if which == Which::Copy { "scales a copy of" } else { "scales" };
    cx.notes.push(format!("{does} {}", told(taken)));
    let some = |(part, place): &&Taken| place.is_some() && part.def.places.len() > 1;
    let Some((part, _)) = taken.iter().find(some) else { return };
    cx.notes.push(match which {
        Which::Linked => format!("all {} places of {} change", part.def.places.len(), part.def.name),
        _ => format!("{}{called} is a solid of its own", part.def.name),
    });
}

/// The places picked of a solid; none are all of them.
fn picks(taken: &[Taken], part: &Part) -> Vec<PlaceId> {
    let of = || taken.iter().filter(|(p, _)| p.meta.id == part.meta.id);
    if of().any(|(_, place)| place.is_none()) { Vec::new() } else { of().filter_map(|(_, place)| *place).collect() }
}

/// The solids and what they are made with, each after that. What shapes a solid does so at its first place, so there the scale
/// has to lie to it as it lies to the place picked; a solid of its own begins at that place.
fn going<'a>(cx: &Cx<'a>, taken: &[Taken<'a>], space: &Space, which: Which) -> Result<Vec<Going<'a>>, Fault> {
    let mut roots: Vec<&Part> = Vec::new();
    for (part, _) in taken {
        if roots.iter().all(|p| p.meta.id != part.meta.id) {
            roots.push(part);
        }
    }
    if which == Which::Linked {
        with_tools(cx, &roots)?;
    }
    let mut all: Vec<Going> = Vec::new();
    for root in roots {
        let picked = picks(taken, root);
        let first = root.def.places.first().ok_or(Fault::Outside)?.pose;
        let here = picked.first().and_then(|id| root.def.places.find(*id)).map_or(first, |p| p.pose);
        for part in whole(cx, &[root]) {
            let is_root = part.meta.id == root.meta.id;
            let mut of = Going { part, def: part.def.clone(), picked: Vec::new(), space: *space };
            if is_root {
                of.picked = picked.clone();
                if which != Which::Linked && !picked.is_empty() {
                    for place in part.def.places.iter().filter(|p| !picked.contains(&p.id)) {
                        of.def.places.take(place.id);
                    }
                }
            } else if which == Which::Linked {
                of.space = space.carried(here, first).ok_or(Fault::Outside)?;
            } else if here != first {
                of.def.places = part.def.places.mapped(|p| p.pose.carried(first, here)).ok_or(Fault::Outside)?;
            }
            match all.iter().find(|g| g.part.meta.id == part.meta.id) {
                None => all.push(of),
                Some(there) if there.space.is(&of.space) && there.def.places == of.def.places => {}
                Some(_) => return Err(Fault::Shared(part.def.name.clone(), root.def.name.clone())),
            }
        }
    }
    Ok(all)
}

/// Where the figure of these lines lies.
fn figure_of(sheet: &Sheet) -> Option<Frame> {
    if let Anchor::View { frame, .. } = sheet.head.anchor { Some(frame) } else { None }
}

/// Whether a solid stands at a place as its lines are drawn, be it higher or lower.
fn drawn(sheet: &Sheet, at: Pose) -> bool {
    let by = figure_of(sheet).filter(|_| !at.mirrored).and_then(|figure| level(&at.frame, &figure));
    by.is_some_and(|by| rests(&by))
}

/// What a line goes through: a solid of its own has its lines laid where it stands, and then they are scaled about a point.
#[derive(Clone, Copy, PartialEq)]
struct Carried {
    laid: Option<Motion>,
    by: By,
}

/// How a solid is made when it has its new sizes, still from the lines it had, and what these go through: nothing where one
/// stays as it is.
struct Planned {
    def: Definition,
    /// Whether it got one size all ways.
    even: bool,
    /// The point of its figure that stays.
    about: Point2,
    lines: Vec<(ItemId, Option<(Carried, Item)>)>,
}

impl Planned {
    fn of(cx: &Cx, of: &Going, which: Which, before: &[Planned]) -> Result<Self, Fault> {
        let (at, mut seen) = of.seen()?;
        let mut figure = Figure { sheet: cx.book.sheet(&of.def.of).ok_or(Fault::Outside)?, laid: None };
        let mut was = of.def.clone();
        if which != Which::Linked
            && seen.grows()
            && let Some((by, to)) = stands(figure.sheet, &was, at)
        {
            let first = to.places.iter().find(|p| of.is_picked(p)).ok_or(Fault::Outside)?.pose;
            seen = of.space.seen(first).ok_or_else(|| of.refused(LEANS))?;
            (was, figure.laid) = (to, Some(by));
        }
        let mut def = was.clone();
        let about = about(&figure, &was, of, &seen, before).ok_or(Fault::Outside)?;
        let by = seen.made(&figure, &mut def, about).map_err(|why| of.refused(why))?;
        let step = |p: &PartPlace| {
            let seen = if of.is_picked(p) { of.space.seen(p.pose)? } else { seen };
            seen.step(p.pose, about)
        };
        def.places = was.places.mapped(step).filter(|all| all.iter().all(inside)).ok_or(Fault::Outside)?;
        let mut lines: Vec<(ItemId, Option<(Carried, Item)>)> = Vec::new();
        for line in was.drawn() {
            if lines.iter().any(|(l, _)| l == line) {
                continue;
            }
            let item = figure.sheet.item(line).filter(|i| !i.meta.deleted).ok_or(Fault::Outside)?;
            let how = Carried { laid: figure.laid, by: by.of(&was, line) };
            if how.laid.is_none() && how.by.rests() {
                lines.push((line.clone(), None));
                continue;
            }
            let to = figure.item(line).and_then(|laid| carried_item(&laid, how.by, 0, TOL).ok());
            let to = to.ok_or_else(|| of.refused(SMALL))?;
            if cx.book.layer_of(item).is_some_and(|l| l.def.locked) {
                return Err(of.refused(LOCKED));
            }
            lines.push((line.clone(), Some((how, to))));
        }
        Ok(Self { def, even: seen.even().is_some(), about, lines })
    }

    /// The line its shape is laid by.
    fn first(def: &Definition) -> &ItemId {
        if let How::Along(along) = &def.how { &along.path } else { &def.outline }
    }
}

/// The point of its figure that stays: where the scale has it for a solid that stands as it is drawn, so its lines go as it does;
/// else one amid its lines, which then stay about where they are on the drawing.
fn about(figure: &Figure, def: &Definition, of: &Going, seen: &Seen, before: &[Planned]) -> Option<Point2> {
    if matches!(def.how, How::Pipe(_)) {
        return Some(Point2::ORIGIN);
    }
    let first = Planned::first(def);
    if let Some(same) = before.iter().find(|p| p.def.of == def.of && Planned::first(&p.def) == first) {
        return Some(same.about);
    }
    match def.places.iter().find(|p| figure.laid.is_some() || drawn(figure.sheet, p.pose)) {
        Some(place) if of.is_picked(place) => Some(of.space.seen(place.pose)?.stays),
        Some(_) => Some(seen.stays),
        None => {
            let How::Turn(turn) = &def.how else { return figure.middle(def) };
            // On the axis, which stays the line it is then; on a sheet of shapes it goes through zero.
            let [a, b] = axis(figure.sheet.item(&turn.about.item)?, turn.about.span)?;
            let near = if is_outlines(figure.sheet) { Point2::ORIGIN } else { figure.middle(def)? };
            let way = Dir2::new(b - a)?.vec();
            Some(a + way * (near - a).dot(way))
        }
    }
}

/// The edits that lay the lines of the solids anew, and the solids made from these: from the lines they had, or from lines of
/// their own where they are new solids or something that stays as it is is made from those too.
fn laid(cx: &mut Cx, all: &[&Part], mut planned: Vec<Planned>, which: Which) -> (Vec<Edit>, Vec<Planned>) {
    let mut edits = Vec::new();
    let mut now: Vec<(SheetId, ItemId, Carried, ItemId)> = Vec::new();
    for plan in &planned {
        let on = &plan.def.of;
        let Some(sheet) = cx.book.sheet(on) else { continue };
        for (line, to) in plan.lines.iter().filter_map(|(line, to)| Some((line, to.as_ref()?))) {
            let (how, to) = (to.0, &to.1);
            if now.iter().any(|(s, l, h, _)| s == on && l == line && *h == how) {
                continue;
            }
            let Some(item) = sheet.item(line) else { continue };
            let other = |p: &Planned| {
                let here = p.lines.iter().filter(|(l, _)| p.def.of == *on && l == line);
                here.into_iter().any(|(_, to)| to.as_ref().is_none_or(|(h, _)| *h != how))
            };
            let mut stay = live(cx).filter(|p| p.def.of == *on && all.iter().all(|a| a.meta.id != p.meta.id));
            let anew =
                which != Which::Linked || planned.iter().any(other) || stay.any(|p| p.def.drawn().any(|l| l == line));
            drop(stay);
            if anew {
                let id = cx.ids.item(Some(sheet));
                let mut to = to.clone();
                if let (Body::Path(to), Body::Path(was)) = (&mut to.body, &item.body)
                    && spans::count(&to.path) == spans::count(&was.path)
                {
                    to.names = was.names.clone();
                }
                edits.extend(lay(cx, on, id.clone(), to));
                now.push((on.clone(), line.clone(), how, id));
            } else {
                edits.push(relay(on, item, to.clone()));
                now.push((on.clone(), line.clone(), how, line.clone()));
            }
        }
    }
    for plan in &mut planned {
        let (on, lines) = (plan.def.of.clone(), &plan.lines);
        renamed(&mut plan.def, |line| {
            let how = lines.iter().find(|(l, _)| l == line).and_then(|(_, to)| Some(to.as_ref()?.0));
            if let Some((.., to)) = now.iter().find(|(s, l, h, _)| *s == on && l == line && Some(*h) == how) {
                *line = to.clone();
            }
        });
    }
    (edits, planned)
}

/// The lines of a solid laid where it stands, as far as that is level with their figure and they are not there: how they go
/// there, and how it is made from them then.
fn stands(sheet: &Sheet, def: &Definition, at: Pose) -> Option<(Motion, Definition)> {
    let figure = figure_of(sheet).filter(|_| !at.mirrored && !drawn(sheet, at))?;
    let by = level(&at.frame, &figure)?;
    Some((by, relaid(def, &figure, &at.frame, &by)?))
}

fn inside(at: &PartPlace) -> bool {
    at.pose.axes().is_some_and(|(o, ..)| [o.x, o.y, o.z].iter().all(|n| n.abs() <= EXTENT))
}

/// The edges of the solids as they are then, for who scales them by hand.
pub(crate) fn edges(cx: &Cx, taken: &[Taken], sizes: &Sizes, which: Which) -> Vec<Edge> {
    let which = settle(taken, which);
    let shown = || {
        let (_, figure) = extrude::figure(cx).ok()?;
        let space = Space::of(sizes, &figure)?;
        let mut all = Vec::new();
        for (i, (part, _)) in taken.iter().enumerate() {
            if taken[..i].iter().any(|(p, _)| p.meta.id == part.meta.id) {
                continue;
            }
            let picked = picks(taken, part);
            let first = picked.first().and_then(|id| part.def.places.find(*id)).map(|p| p.pose);
            let axes = |at: &PartPlace| {
                let by = match first {
                    Some(first) if !picked.contains(&at.id) => space.carried(first, at.pose)?,
                    _ => space,
                };
                let (origin, u, v, z) = at.pose.axes()?;
                Some((by.point(origin), by.vector(u), by.vector(v), by.vector(z)))
            };
            let goes = |at: &&PartPlace| which == Which::Linked || picked.is_empty() || picked.contains(&at.id);
            all.extend(seen_from(cx, part, part.def.places.iter().filter(goes), axes));
        }
        Some(all)
    };
    shown().unwrap_or_default()
}
