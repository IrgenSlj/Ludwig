//! Solids that get another shape, made as they were: a solid is its lines and how they are carried, so these are what changes,
//! by a scale (T11) or by a pull at one end. What a solid is made with, its cuts among them, goes along. A solid that stands in
//! several places has one shape: all of them change, unless those picked become a solid of their own.

use super::places::{level, relaid, rests};
use super::pull::Pull;
use super::sized::{Figure, Space};
use super::{Fault, Taken, copied, own, pull, renamed, scale, take, told, whole};
use crate::block::lay;
use crate::combine::live;
use crate::refs::TOL;
use crate::sizes::By;
use crate::transform::{carried_item, relay};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Item, ItemId, Part, PartId, Sheet, SheetId};
use ludwig_book::part::{Definition, How};
use ludwig_book::places::{PartPlace, PlaceId, Pose};
use ludwig_book::spans;
use ludwig_math::tol::EXTENT;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;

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

/// What a solid goes through, as the model sees it.
#[derive(Clone, Copy)]
pub(super) enum Change {
    Size(Space),
    Pull(Pull),
}

impl Change {
    /// The change that lies to `now` as this one lies to `was`.
    fn carried(&self, was: Pose, now: Pose) -> Option<Self> {
        match self {
            Self::Size(space) => space.carried(was, now).map(Self::Size),
            Self::Pull(pull) => pull.carried(was, now).map(Self::Pull),
        }
    }

    /// Whether both take everything to the same places.
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Size(a), Self::Size(b)) => a.is(b),
            (Self::Pull(a), Self::Pull(b)) => a.is(b),
            _ => false,
        }
    }
}

/// A solid on its way: what it is, which of its places the change is said of (none are all), and the change at these.
pub(super) struct Going<'a> {
    pub part: &'a Part,
    pub def: Definition,
    pub picked: Vec<PlaceId>,
    pub change: Change,
    /// Whether it is one of those the change is said of, and not only what such a one is made with.
    pub root: bool,
    /// What comes of it, as [`which`] has it.
    pub which: Which,
}

const LOCKED: &str = "its lines are on a locked layer";
const SMALL: &str = "a line of it would shrink to nothing or leave the model";

impl Going<'_> {
    pub fn is_picked(&self, place: &PartPlace) -> bool {
        self.picked.is_empty() || self.picked.contains(&place.id)
    }

    pub fn refused(&self, why: &'static str) -> Fault {
        Fault::Of(self.part.def.name.clone(), why)
    }

    /// Whether it leaves the solid it is a place of: its lines are its own from then on, as those of the others may go elsewhere.
    fn leaves(&self) -> bool {
        self.root && self.which == Which::Alone
    }

    /// The first of the places it is said of.
    pub fn first(&self) -> Option<Pose> {
        self.def.places.iter().find(|p| self.is_picked(p)).map(|p| p.pose)
    }
}

/// The edits that change the solids: their lines, and how they are made from these.
pub(super) fn changed(cx: &mut Cx, going: &[Going]) -> Result<Changed, Fault> {
    let mut edits = Vec::new();
    let said = cx.notes.len();
    for of in going.iter().filter(|g| g.leaves()) {
        edits.extend(take(cx, of.part, &of.picked)?);
    }
    cx.notes.truncate(said);
    let new: Vec<&Part> = going.iter().filter(|g| g.which != Which::Linked).map(|g| g.part).collect();
    let called = if new.is_empty() { String::new() } else { copied(cx, &new, 0) };
    let mut planned = Vec::with_capacity(going.len());
    for of in going {
        let plan = Planned::of(cx, of, &planned)?;
        planned.push(plan);
    }
    // The lines come before the solids made from them.
    let (mut lines, planned) = laid(cx, going, planned);
    let mut ids: Vec<(PartId, PartId)> = Vec::new();
    let mut keeps = false;
    for (of, Planned { def, even, .. }) in going.iter().zip(planned) {
        let finish = &def.finish;
        keeps |= !even && (finish.shell.is_some() || finish.front.is_some() || finish.back.is_some());
        if of.which == Which::Linked {
            edits.push(Edit::SetPart { id: of.part.id(), def });
            continue;
        }
        let (about, places) = (def.about.clone(), def.places.clone());
        let mut edit = own(cx, of.part.id(), def, &called, &mut ids);
        if let Edit::AddPart { def, .. } = &mut edit
            && of.leaves()
        {
            // It is the thing it was, by its number too.
            (def.about, def.places) = (about, places);
        }
        edits.push(edit);
    }
    lines.extend(edits);
    Ok(Changed { edits: lines, called, keeps })
}

/// What a change comes to.
pub(super) struct Changed {
    pub edits: Vec<Edit>,
    /// What the names of new solids end with.
    called: String,
    /// Whether a wall or a rim kept its size beside other sizes that changed.
    pub keeps: bool,
}

/// What comes of one of the solids: one that stands in one place, or is picked at all of them, is alone already.
pub(super) fn which(taken: &[Taken], part: &Part, which: Which) -> Which {
    let some = (1..part.def.places.len()).contains(&picks(taken, part).len());
    if which == Which::Alone && !some { Which::Linked } else { which }
}

impl Changed {
    /// What was done, for who asked.
    pub fn told(&self, cx: &mut Cx, taken: &[Taken], how: Which, does: &str) {
        cx.notes.push(format!("{does} {}", told(taken)));
        let some = |(part, place): &&Taken| place.is_some() && part.def.places.len() > 1;
        let Some((part, _)) = taken.iter().find(some) else { return };
        cx.notes.push(match which(taken, part, how) {
            Which::Linked => format!("all {} places of {} change", part.def.places.len(), part.def.name),
            _ => format!("{}{} is a solid of its own", part.def.name, self.called),
        });
    }
}

/// The places picked of a solid; none are all of them.
pub(super) fn picks(taken: &[Taken], part: &Part) -> Vec<PlaceId> {
    let of = || taken.iter().filter(|(p, _)| p.meta.id == part.meta.id);
    if of().any(|(_, place)| place.is_none()) { Vec::new() } else { of().filter_map(|(_, place)| *place).collect() }
}

/// The solids and what they are made with, each after that. What shapes a solid does so at its first place, so there the
/// change has to lie to it as it lies to the place picked; a solid of its own begins at that place.
pub(super) fn going<'a>(cx: &Cx<'a>, taken: &[Taken<'a>], change: Change, how: Which) -> Result<Vec<Going<'a>>, Fault> {
    let mut roots: Vec<&Part> = Vec::new();
    for (part, _) in taken {
        if roots.iter().all(|p| p.meta.id != part.meta.id) {
            roots.push(part);
        }
    }
    let mut all: Vec<Going> = Vec::new();
    for root in roots {
        let (picked, which) = (picks(taken, root), which(taken, root, how));
        let first = root.def.places.first().ok_or(Fault::Outside)?.pose;
        let here = picked.first().and_then(|id| root.def.places.find(*id)).map_or(first, |p| p.pose);
        for part in whole(cx, &[root]) {
            let is_root = part.meta.id == root.meta.id;
            let mut of = Going { part, def: part.def.clone(), picked: Vec::new(), change, root: is_root, which };
            if is_root {
                of.picked = picked.clone();
                if which != Which::Linked && !picked.is_empty() {
                    for place in part.def.places.iter().filter(|p| !picked.contains(&p.id)) {
                        of.def.places.take(place.id);
                    }
                }
            } else if which == Which::Linked {
                of.change = change.carried(here, first).ok_or(Fault::Outside)?;
            } else if here != first {
                of.def.places = part.def.places.mapped(|p| p.pose.carried(first, here)).ok_or(Fault::Outside)?;
            }
            match all.iter_mut().find(|g| g.part.meta.id == part.meta.id) {
                None => all.push(of),
                Some(there)
                    if there.which == which && there.change.is(&of.change) && there.def.places == of.def.places =>
                {
                    there.root |= is_root
                }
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
pub(super) fn drawn(sheet: &Sheet, at: Pose) -> bool {
    let by = figure_of(sheet).filter(|_| !at.mirrored).and_then(|figure| level(&at.frame, &figure));
    by.is_some_and(|by| rests(&by))
}

/// What a line goes through: a solid of its own has its lines laid where it stands, and then they are scaled about a point.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Carried {
    laid: Option<Motion>,
    by: By,
}

/// How a solid is made when it has its new sizes, still from the lines it had, and what these go through: nothing where one
/// stays as it is.
pub(super) struct Planned {
    pub def: Definition,
    /// Whether it got one size all ways.
    pub even: bool,
    /// The point of its figure that stays, where its lines are scaled.
    pub about: Point2,
    pub lines: Vec<Laid>,
}

/// A line of a solid, with what it goes through and what it is then, unless it stays as it is.
pub(super) type Laid = (ItemId, Option<(Carried, Item)>);

impl Planned {
    fn of(cx: &Cx, of: &Going, before: &[Planned]) -> Result<Self, Fault> {
        match &of.change {
            Change::Size(space) => scale::planned(cx, of, space, before),
            Change::Pull(pull) => pull::planned(cx, of, pull),
        }
    }

    /// The line its shape is laid by.
    pub fn first(def: &Definition) -> &ItemId {
        if let How::Along(along) = &def.how { &along.path } else { &def.outline }
    }
}

/// The figure a solid is made on, with its lines laid where the first of its places is that the change is said of, for a new
/// solid that is `anew` made of lines of its own; and how it is made from them there.
pub(super) fn placed<'a>(cx: &Cx<'a>, of: &Going, anew: bool) -> Result<(Figure<'a>, Definition), Fault> {
    let anew = anew || of.leaves();
    let sheet = cx.book.sheet(&of.def.of).ok_or(Fault::Outside)?;
    let at = of.first().ok_or(Fault::Outside)?;
    Ok(match stands(sheet, &of.def, at).filter(|_| anew) {
        Some((by, def)) => (Figure { sheet, laid: Some(by) }, def),
        None => (Figure { sheet, laid: None }, of.def.clone()),
    })
}

/// What each line of a solid made so becomes, with what carries it.
pub(super) fn lines(
    cx: &Cx,
    of: &Going,
    figure: &Figure,
    was: &Definition,
    by: impl Fn(&ItemId) -> By,
) -> Result<Vec<Laid>, Fault> {
    let mut lines: Vec<Laid> = Vec::new();
    for line in was.drawn() {
        if lines.iter().any(|(l, _)| l == line) {
            continue;
        }
        let item = figure.sheet.item(line).filter(|i| !i.meta.deleted).ok_or(Fault::Outside)?;
        let how = Carried { laid: figure.laid, by: by(line) };
        if how.laid.is_none() && how.by.rests() && !of.leaves() {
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
    Ok(lines)
}

/// The edits that lay the lines of the solids anew, and the solids made from these: from the lines they had, or from lines of
/// their own where they are new solids or something that stays as it is is made from those too.
fn laid(cx: &mut Cx, going: &[Going], mut planned: Vec<Planned>) -> (Vec<Edit>, Vec<Planned>) {
    let mut edits = Vec::new();
    let mut now: Vec<(SheetId, ItemId, Carried, ItemId)> = Vec::new();
    for (of, plan) in going.iter().zip(&planned) {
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
            let goes = |p: &Part| going.iter().any(|g| g.part.meta.id == p.meta.id && g.which == Which::Linked);
            let mut stay = live(cx).filter(|p| p.def.of == *on && !goes(p));
            let anew = of.which != Which::Linked
                || planned.iter().any(other)
                || stay.any(|p| p.def.drawn().any(|l| l == line));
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

/// Whether a place is within the model.
pub(super) fn inside(at: &PartPlace) -> bool {
    at.pose.axes().is_some_and(|(o, ..)| [o.x, o.y, o.z].iter().all(|n| n.abs() <= EXTENT))
}
