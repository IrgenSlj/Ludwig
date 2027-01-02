//! What an engine cut, written into the sections of the book ([`crate::section`]). It is no edit a person or a program can
//! ask for: it follows from the parts, as a dimension's number follows from its curves.

use super::{Change, EditError, History, Stamp, State, bump, follow_up, fresh, index::Index, put, writer};
use crate::across;
use crate::bounds::{Bounds, path_bounds};
use crate::facts;
use crate::frame::Frame;
use crate::hatch::{self, PX_PER_MM};
use crate::layer::{LayerDef, LayerId, Layered, Own};
use crate::least::MadeFrom;
use crate::model::{
    Anchor, Body, Book, Hatch, Item, ItemId, PartId, Path, Pen, Place, PlaceId, Sheet, SheetHead, SheetId,
};
use crate::off::{Mark, Off};
use crate::order::OrderKey;
use crate::pen::{Dash, Medium, Size};
use crate::placed::PAPER;
use crate::scale::STOPS;
use crate::section::{self, Asked, Built, Cut, Loop, Role};
use crate::veil::Veils;
use ludwig_material::catalogue::Material;
use ludwig_math::tol::RESOLUTION;
use ludwig_plane::path;
use std::collections::{HashMap, HashSet};

/// How wide the lines are until someone says otherwise, in hundredths of a mm: what is cut is drawn heavy, what is seen
/// behind it fine, and what is hidden there finest and dashed.
const CUT: u32 = 50;
const SEEN: u32 = 25;
const HIDDEN: u32 = 13;
/// The lines of a hatch are finer than any that is seen.
const FILL: u32 = 18;
/// How wide on paper a drawing is that its lines are made for, in mm: they are as wide as at the finest standard scale at
/// which it is no larger. A page draws them at their own width whatever this is.
const ACROSS: f64 = 150.0;

/// Brings the lines of each section up to what the engine cut, and what is measured on them with them. A line that is there
/// keeps its look, its layer and its spans' names. It is part of the step that led to it, so one undo takes both back; without a
/// `history` it is part of none. Whether anything changed.
pub fn recut<'a, 'h>(
    book: &mut Book,
    history: impl Into<Option<&'h mut History>>,
    cuts: impl IntoIterator<Item = &'a Cut>,
    stamp: Stamp,
) -> bool {
    let (mut done, mut index) = (Vec::new(), Index::default());
    for cut in cuts {
        let sheet = book.sheet(&cut.sheet).filter(|s| !s.head.meta.deleted && section::follows(s));
        for c in sheet.map(|s| changes(book, s, cut, stamp)).unwrap_or_default() {
            // Each new line goes over the one before it, and each new hatch under the last, so what a person drew on them stays there.
            let c = match c {
                Change { before: None, after: State::Item(id, mut item) } => {
                    let end = if section::is_fill(&item) { under } else { over };
                    let Some(Ok(order)) = book.sheet(&id).map(end) else { continue };
                    item.meta.order = order;
                    Change { before: None, after: State::Item(id, item) }
                }
                c => c,
            };
            put(book, &mut index, c.after.clone());
            done.push(c);
        }
    }
    if done.is_empty() {
        return false;
    }
    follow_up(book, &mut done, &[], stamp);
    join(history.into(), done);
    true
}

/// Over the highest line of a cut that is there, or over all.
fn over(sheet: &Sheet) -> Result<OrderKey, EditError> {
    let line = |i: &&Item| section::is_cut(sheet, i) && !section::is_fill(i);
    let Some(highest) = sheet.items.iter().rev().find(line).map(|i| &i.meta.order) else { return writer::top(sheet) };
    let next = sheet.items.iter().rev().map(|i| &i.meta.order).take_while(|order| *order > highest).last();
    Ok(OrderKey::between(Some(highest), next)?)
}

/// Under the lowest hatch of a cut that is there, or under all.
fn under(sheet: &Sheet) -> Result<OrderKey, EditError> {
    let hatch = |i: &&Item| section::is_cut(sheet, i) && section::is_fill(i);
    let Some(lowest) = sheet.items.iter().find(hatch).map(|i| &i.meta.order) else { return writer::bottom(sheet) };
    let next = sheet.items.iter().map(|i| &i.meta.order).take_while(|order| *order < lowest).last();
    Ok(OrderKey::between(next, Some(lowest))?)
}

/// Has it undone with the last step.
fn join(history: Option<&mut History>, done: Vec<Change>) {
    if let Some(step) = history.and_then(|history| history.undo.last_mut()) {
        step.extend(done);
    }
}

/// Has views that go with the solids stand where they do now, without a look at what they show; those that stood elsewhere.
fn restand(
    book: &mut Book,
    history: Option<&mut History>,
    stands: impl Iterator<Item = (SheetId, Frame)>,
    stamp: Stamp,
) -> Vec<SheetId> {
    let (mut done, mut moved, mut index) = (Vec::new(), Vec::new(), Index::default());
    for (id, frame) in stands {
        let sheet = book.sheet(&id).filter(|s| !s.head.meta.deleted && section::standing(book, s).is_some());
        if let Some(change) = sheet.and_then(|s| stood(s, frame, stamp)) {
            put(book, &mut index, change.after.clone());
            done.push(change);
            moved.push(id);
        }
    }
    join(history, done);
    moved
}

/// The view as it stands on `frame`; `None` where it does already.
fn stood(sheet: &Sheet, frame: Frame, stamp: Stamp) -> Option<Change> {
    let mut head = SheetHead { anchor: section::anchor(&sheet.id(), frame), ..sheet.head.clone() };
    (head != sheet.head).then(|| {
        bump(&mut head.meta, stamp);
        Change { before: Some(State::Head(sheet.head.clone())), after: State::Head(head) }
    })
}

/// Whether the lines of a view are other than what the engine cuts now.
pub fn stale(book: &Book, cut: &Cut) -> bool {
    let sheet = book.sheet(&cut.sheet).filter(|s| !s.head.meta.deleted && section::follows(s));
    sheet.is_some_and(|s| !changes(book, s, cut, Stamp { nonce: 0, at_ms: 0 }).is_empty())
}

/// The engine a host gives a session. It brings the book's sections up to its parts after a change, so the change and what
/// follows from it are one step and one revision, and it says of a book which parts it has no solid for.
pub struct Follower {
    ask: Ask,
    kept: Option<Kept>,
    uncut: Vec<(SheetId, String)>,
    veils: Veils,
}

/// The views an engine cut, and the book they were cut of: a change that no solid is made from does not ask again.
struct Kept {
    from: MadeFrom,
    cuts: Vec<Cut>,
    looks: Vec<(SheetId, u32)>,
}

/// Which views are brought up with the solids. One that is not stays as it was cut last, and only stands where it does now.
#[derive(Clone, Copy)]
pub enum Views<'a> {
    All,
    /// With no more work in one go than that, where it is said ([`Asked::effort`]), so that the hand may come between two.
    These(&'a [SheetId], Option<u32>),
}

/// What the engine says of a book and of what else is asked about it, or, where nothing is, of its views; nothing while it cannot answer.
type Ask = Box<dyn FnMut(&Book, Option<&Asked>) -> Option<Built>>;

/// What a [`Follower`] did.
#[derive(Default)]
pub struct Followed {
    pub changed: bool,
    /// It changed what a solid is made from.
    pub solids: bool,
    /// Some that were asked for are still behind: they took more work than they might.
    pub more: bool,
    /// A view that is empty since this change, or shows its cut alone, and why, for the person.
    pub notice: Option<String>,
}

/// The follower whose engine is `ask`.
pub fn follower<B: Into<Built>>(mut ask: impl FnMut(&Book, Option<&Asked>) -> Option<B> + 'static) -> Follower {
    let ask = Box::new(move |book: &Book, asked: Option<&Asked>| ask(book, asked).map(Into::into));
    Follower { ask, kept: None, uncut: Vec::new(), veils: Veils::default() }
}

impl Follower {
    /// What the engine says of `book`, which it is not brought up with, and of `points` in it, but not its views; `None` while it
    /// cannot answer.
    pub fn built(&mut self, book: &Book, points: &[[f64; 3]]) -> Option<Built> {
        (self.ask)(book, Some(&Asked { points: points.to_vec(), ..Asked::default() }))
    }

    /// The parts of `book` that stand against any of these solids, a few of them; none while the engine cannot answer.
    pub fn against(&mut self, book: &Book, these: Vec<(PartId, PlaceId)>) -> Vec<PartId> {
        let built = (self.ask)(book, Some(&Asked { against: these, ..Asked::default() }));
        built.map_or_else(Vec::new, |b| b.against)
    }

    /// Brings the views up to the parts, as one with the last step of `history` where that is what they follow from. The engine is asked only
    /// when the book has a view that is behind.
    pub fn follow(
        &mut self,
        book: &mut Book,
        mut history: Option<&mut History>,
        which: Views,
        stamp: Stamp,
    ) -> Followed {
        let all: Vec<SheetId> = section::views(book).map(|(sheet, ..)| sheet.id()).collect();
        if all.is_empty() {
            return Followed::default();
        }
        let from = book.made_from();
        self.kept = self.kept.take().filter(|kept| kept.from == from);
        let effort = if let Views::These(_, effort) = which { effort } else { None };
        let up: Vec<&SheetId> = match which {
            Views::All => all.iter().collect(),
            Views::These(ids, _) => ids.iter().filter(|id| all.contains(id)).collect(),
        };
        let has = |kept: &Option<Kept>, id: &SheetId| {
            kept.as_ref().is_some_and(|kept| kept.cuts.iter().any(|cut| cut.sheet == *id))
        };
        // With a bound on the work one view is brought up at a time: what the engine keeps of them makes that little, but each is read and laid out.
        let some = if effort.is_some() { 1 } else { up.len() };
        let new: Vec<SheetId> =
            up.iter().filter(|id| !has(&self.kept, id)).take(some).map(|id| Clone::clone(*id)).collect();
        if new.is_empty() && self.kept.is_some() && history.is_none() {
            return Followed::default(); // no step was made since, so each is as it was cut
        }
        let mut stood = false;
        if !new.is_empty() || self.kept.is_none() {
            let some = Asked { views: Some(new.clone()), effort, ..Asked::default() };
            let Some(built) = (self.ask)(book, Some(&some).filter(|_| new.len() < all.len() || effort.is_some()))
            else {
                return Followed::default();
            };
            let kept =
                self.kept.get_or_insert_with(|| Kept { from: from.clone(), cuts: Vec::new(), looks: Vec::new() });
            kept.looks.extend(built.looks.into_iter().filter(|(sheet, _)| new.contains(sheet)));
            let cuts = built.cuts.into_iter().filter(|cut| new.contains(&cut.sheet));
            let at = kept.cuts.len();
            kept.cuts.extend(cuts);
            let stands = kept.cuts[at..].iter().filter_map(|cut| Some((cut.sheet.clone(), cut.frame?)));
            let moved = restand(book, history.as_deref_mut(), built.stands.into_iter().chain(stands), stamp);
            stood = !moved.is_empty();
            if !stood && history.is_none() && kept.cuts.len() == at {
                return Followed { more: !new.is_empty(), ..Followed::default() }; // that go got none of them done
            }
            // No solid is another by it, unless it is drawn there.
            if stood && !book.parts.iter().any(|p| !p.meta.deleted && moved.contains(&p.def.of)) {
                kept.from = book.made_from();
            }
        } else {
            // A change of the solids that forgot to say so is found by any test.
            debug_assert!(self.holds(book), "the solids changed, and nothing said so");
        }
        let Self { ask, kept: Some(Kept { cuts, looks, .. }), uncut, veils } = self else {
            return Followed::default();
        };
        let more = up.iter().any(|id| !cuts.iter().any(|cut| cut.sheet == **id));
        let mut changed = recut(book, history, cuts.iter().filter(|cut| up.contains(&&cut.sheet)), stamp) || stood;
        let mut behind =
            |book: &Book, lines| ask(book, Some(&Asked { lines, ..Asked::default() })).map(|built| built.behind);
        changed |= veils.tell(book, looks, &mut behind);
        let was = std::mem::take(uncut);
        uncut.extend(cuts.iter().filter_map(|c| {
            let left = if c.loops.is_empty() { "is empty" } else { "shows only its cut" };
            Some((c.sheet.clone(), format!("{left}: {}", c.why.as_ref()?)))
        }));
        let new = uncut.iter().find(|now| !was.contains(now));
        let name = |id: &SheetId| book.sheet(id).map_or("", |s| &s.head.name).to_owned();
        let notice = new.map(|(id, why)| format!("{} {why}", name(id)));
        // One that is not cut now is not told of again once it is.
        uncut.extend(was.into_iter().filter(|(id, _)| !cuts.iter().any(|cut| cut.sheet == *id)));
        Followed { changed, solids: changed && book.made_from() != from, more, notice }
    }

    /// Whether the engine still says of the views it has cut what it said then.
    fn holds(&mut self, book: &Book) -> bool {
        let Some(Kept { cuts, .. }) = &self.kept else { return true };
        let asked = Asked { views: Some(cuts.iter().map(|cut| cut.sheet.clone()).collect()), ..Asked::default() };
        let all = cuts.len() == section::views(book).count();
        let now = (self.ask)(book, Some(&asked).filter(|_| !all));
        now.is_some_and(|now| cuts.iter().all(|cut| now.cuts.contains(cut)))
    }
}

/// How a line is drawn at first.
struct Look {
    def: LayerDef,
    on: Option<LayerId>,
}

/// How each kind of line that a cut has is drawn until someone says otherwise.
pub(crate) struct Looks {
    heavy: Look,
    seen: Look,
    hidden: Look,
    fine: Look,
}

impl Looks {
    pub(crate) fn of(book: &Book) -> Self {
        let look = |weight| Look { def: LayerDef { weight, ..LayerDef::new(String::new()) }, on: None };
        let hidden = match book.layer_named(section::HIDDEN_LAYER, None) {
            Some(layer) => Look { def: layer.def.clone(), on: Some(layer.id()) },
            None => Look { def: LayerDef { dash: Dash::Dashed, ..look(HIDDEN).def }, on: None },
        };
        Self { heavy: look(CUT), seen: look(SEEN), hidden, fine: look(FILL) }
    }

    /// Whether a line or a hatch of a cut is as the cut alone makes it, so that it would be the same made anew. What its spans are called is no matter: what names one names the line too, and it stays for that.
    pub(crate) fn made(&self, item: &Item) -> bool {
        let look = match section::role(item) {
            Some(Role::Cut) => &self.heavy,
            Some(Role::Seen) => &self.seen,
            Some(Role::Hidden) => &self.hidden,
            None => &self.fine,
        };
        // On a layer with nothing of its own it is drawn as the layer says.
        let drawn = match (&item.on, &look.on) {
            (Some(on), Some(layer)) => on.layer == *layer && on.own == Own::default(),
            (None, None) => item.pen() == look.pen(),
            _ => false,
        };
        drawn && item.tied.is_none() && item.mark == Mark::default() && item.place == Place::IDENTITY
    }
}

impl Look {
    fn pen(&self) -> Pen {
        let (def, medium) = (&self.def, Medium::TechnicalPen);
        let (size, dash, colour) = (def.size(medium), def.dash, def.colour);
        Pen { medium, size, dash, colour, light: None, burn: None, rubs: false, ..Pen::default() }
    }
}

fn changes(book: &Book, sheet: &Sheet, cut: &Cut, stamp: Stamp) -> Vec<Change> {
    let Looks { heavy, seen, hidden, fine } = Looks::of(book);
    let scale = scale(cut);
    let mut count: HashMap<String, usize> = HashMap::new();
    let mut nth = |of: String| {
        let n = count.entry(of.clone()).or_default();
        *n += 1;
        format!("{of}/{}", *n - 1)
    };
    let hatches = fills(book, cut, scale);
    let fills = hatches.iter().map(|(of, h)| (of.clone(), Drawn::Fill(h), &fine, None));
    let loops = cut.loops.iter().map(|l| (section::loop_id(l), Drawn::Line(&l.path), &heavy, None));
    // Where it stands follows too, unless it has come to stay meanwhile.
    let stands = cut.frame.filter(|_| section::standing(book, sheet).is_some());
    let off = match (&stands, &sheet.head.anchor) {
        (Some(plane), _) | (None, Anchor::View { frame: plane, .. }) => section::off(sheet, plane),
        _ => 0.0,
    };
    let lines = cut.lines.iter().map(|l| {
        // To a billionth of a mm, without the dust of the sum.
        let high = l.depth.map(|depth| ((off + depth) * 1e9).round() / 1e9 + 0.0);
        (section::line_id(l), Drawn::Line(&l.path), if l.hidden { &hidden } else { &seen }, high)
    });
    let mut out = Vec::new();
    out.extend(stands.and_then(|frame| stood(sheet, frame, stamp)));
    let mut now = HashSet::new();
    // A line is locked with its solid, on a drawing of one's own (`off/own.rs`); of one that is hidden there is none.
    let solids: HashSet<(&str, PlaceId)> =
        sheet.head.solids.iter().filter(|m| m.mark.off.locked).map(|m| (&*m.part.0, m.place)).collect();
    let locked = |item: &Item| {
        let is =
            !solids.is_empty() && section::solid(item).is_some_and(|(part, place)| solids.contains(&(&*part.0, place)));
        Mark { off: Off { locked: is, ..Off::default() }, was: Vec::new() }
    };
    let there: HashMap<&str, &Item> = sheet.items.iter().map(|i| (i.meta.id.as_str(), i)).collect();
    for (of, drawn, look, high) in fills.chain(loops).chain(lines) {
        let id = nth(of);
        let was = there.get(id.as_str()).copied();
        let item = match was {
            Some(was) => next(was, (drawn, high), scale, stamp),
            None => Some(made(&id, (drawn, high), scale, look, stamp)),
        };
        if let Some(mut item) = item {
            item.mark = locked(&item);
            out.push(change(sheet, was, item));
        } else if let Some(was) = was
            && let mark = locked(was)
            && was.mark != mark
        {
            let mut item = Item { mark, ..was.clone() };
            bump(&mut item.meta, stamp);
            out.push(change(sheet, Some(was), item));
        }
        now.insert(id);
    }
    for item in sheet.live().filter(|i| section::is_cut(sheet, i) && !now.contains(&i.meta.id)) {
        let mut gone = item.clone();
        gone.meta.deleted = true;
        bump(&mut gone.meta, stamp);
        out.push(change(sheet, Some(item), gone));
    }
    out
}

/// What a cut has drawn: a line, or what fills it.
#[derive(Clone, Copy)]
enum Drawn<'a> {
    Line(&'a path::Path),
    Fill(&'a Hatch),
}

impl Drawn<'_> {
    fn body(self, scale: f64) -> Body {
        match self {
            Drawn::Line(path) => Body::Path(Path::new(path.clone(), scale)),
            Drawn::Fill(hatch) => Body::Hatch(hatch.clone()),
        }
    }
}

/// The hatches of what is cut, by the material each part says there. The loops of a part are its outlines and the holes in
/// them, as they lie in each other.
fn fills(book: &Book, cut: &Cut, scale: f64) -> Vec<(String, Hatch)> {
    let mut faces: Vec<(String, Material, Vec<path::Path>, f64)> = Vec::new();
    for of in cut.loops.chunk_by(|a, b| (&a.part, a.place) == (&b.part, b.place)) {
        let Some(part) = book.part(&of[0].part) else { continue };
        let Some(material) = facts::kind(book, part, part.def.places.find(of[0].place)) else { continue };
        let size = |l: &Loop| hatch::area(&hatch::section(material, std::slice::from_ref(&l.path), 0.0, scale, 1.0));
        let within = |l: &Loop| -> Vec<usize> {
            (0..of.len()).filter(|&i| !std::ptr::eq(&of[i], l) && of[i].path.holds(l.path.start())).collect()
        };
        let depth: Vec<Vec<usize>> = of.iter().map(within).collect();
        for (i, outer) in of.iter().enumerate().filter(|(i, _)| depth[*i].len().is_multiple_of(2)) {
            let holes = (0..of.len()).filter(|&h| depth[h].len() == depth[i].len() + 1 && depth[h].contains(&i));
            let (mut loops, mut area) = (vec![outer.path.clone()], size(outer));
            for hole in holes {
                loops.push(of[hole].path.clone());
                area -= size(&of[hole]);
            }
            faces.push((section::fill_id(&outer.part, outer.place), material, loops, area));
        }
    }
    // One material is hatched one way all over a drawing, as suits its largest face.
    let largest = |of: Material| faces.iter().filter(|f| f.1 == of).map(|f| f.3).fold(0.0, f64::max);
    let paper = 1.0 / (PX_PER_MM * scale);
    let made = |(id, material, loops, _): &(String, Material, Vec<path::Path>, f64)| {
        (id.clone(), hatch::section(*material, loops, largest(*material), scale, paper))
    };
    faces.iter().map(made).filter(|(_, h)| hatch::fault(h, Size::MEDIUM).is_none()).collect()
}

/// Model mm to a px of the lines' width, by the size of the whole.
fn scale(cut: &Cut) -> f64 {
    let paths = cut.loops.iter().map(|l| &l.path).chain(cut.lines.iter().map(|l| &l.path));
    let all = Bounds::of(paths.filter_map(|p| path_bounds(p, Place::IDENTITY)).flat_map(|b| [b.min, b.max]));
    let across = all.map_or(0.0, |b| (b.max.x - b.min.x).max(b.max.y - b.min.y));
    let [.., most] = STOPS;
    PAPER * STOPS.into_iter().find(|n| across <= n * ACROSS).unwrap_or(most)
}

fn change(sheet: &Sheet, before: Option<&Item>, after: Item) -> Change {
    let state = |item| State::Item(sheet.id(), item);
    Change { before: before.cloned().map(state), after: state(after) }
}

/// The line as it now is; `None` when it already is so.
fn next(was: &Item, (drawn, high): (Drawn, Option<f64>), scale: f64, stamp: Stamp) -> Option<Item> {
    // The view goes with the solids, and what that rounds is no change.
    let level = was.high.zip(high).is_some_and(|(was, now)| (was - now).abs() <= RESOLUTION);
    // Most lines of a cut are as they were: those are only looked at.
    let drawn_so = match (&was.body, drawn) {
        (Body::Path(p), Drawn::Line(path)) => p.scale == scale && p.path == *path,
        (Body::Hatch(was), Drawn::Fill(hatch)) => was == hatch,
        _ => false,
    };
    if drawn_so && !was.meta.deleted && was.place == Place::IDENTITY && (level || was.high == high) {
        return None;
    }
    let body = match (&was.body, drawn) {
        (Body::Path(p), Drawn::Line(path)) if p.path == *path => Body::Path(Path { scale, ..p.clone() }),
        (Body::Path(p), Drawn::Line(path)) => {
            // The same spans on other curves keep their names; a cut of another shape has new ones.
            let new = Path::new(path.clone(), scale);
            let kept: Vec<_> = (0..new.count()).map(|i| (new.count() == p.count()).then_some(i)).collect();
            Body::Path(p.rebuilt(path.clone(), &kept).map_or(new, |p| Path { scale, ..p }))
        }
        _ => drawn.body(scale),
    };
    let mut item = Item { body, place: Place::IDENTITY, high: if level { was.high } else { high }, ..was.clone() };
    item.meta.deleted = false;
    (item != *was).then(|| {
        bump(&mut item.meta, stamp);
        item
    })
}

fn made(id: &str, (drawn, high): (Drawn, Option<f64>), scale: f64, look: &Look, stamp: Stamp) -> Item {
    let Look { def, on } = look;
    let Pen { medium, opacity, outline, .. } = Pen { medium: Medium::TechnicalPen, ..Pen::default() };
    Item {
        meta: fresh(id, crate::order::OrderKey::first(), stamp),
        medium,
        size: def.size(medium),
        dash: def.dash,
        colour: def.colour,
        opacity,
        outline,
        light: None,
        burn: None,
        rubs: false,
        on: on.clone().map(|layer| Layered { layer, own: Own::default() }),
        tied: None,
        high,
        mark: Mark::default(),
        stood: false,
        veil: None,
        place: Place::IDENTITY,
        body: drawn.body(scale),
    }
}

/// Refuses a change to where a cut line lies, or that takes it off: it would be back at the next cut. Its look, its layer and
/// its group are the person's. Of a line that stands for one of another drawing nothing is.
pub(super) fn hold(book: &Book, c: Change) -> Result<Change, EditError> {
    if let State::Item(sheet, now) = &c.after
        && let Some(on) = book.sheet(sheet).filter(|s| across::is_line(s, now))
    {
        across::drawn(book, on, &ItemId(now.meta.id.clone()))?;
    }
    if let (Some(State::Item(_, was)), State::Item(sheet, now)) = (&c.before, &c.after)
        && (was.body != now.body
            || (was.place, was.high) != (now.place, now.high)
            || was.meta.deleted != now.meta.deleted)
        && book.sheet(sheet).is_some_and(|s| section::is_cut(s, was))
    {
        return Err(EditError::Invalid(
            "a section follows its parts, as an elevation does: change the drawing they are made from",
        ));
    }
    Ok(c)
}
