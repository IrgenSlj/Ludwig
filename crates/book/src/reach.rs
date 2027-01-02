//! What a change reaches beyond the items it edits: the edges it moves, the parts made from them, and the other sheets
//! that will look different. A proposal says it, so whoever approves a wider opening sees the solids and the pages it
//! goes to.

use crate::across;
use crate::json::{Out, ToJson};
use crate::layer::{Layer, LayerId};
use crate::model::{Body, Book, Item, ItemId, Part, PartId, Sheet, SheetHead, SheetId, View};
use crate::placed;
use crate::refs::{CurveRef, Curves};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::parts;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reach {
    /// The spans that left their own line or circle, by their sheet; one that only got longer on it is not among them.
    pub edges: Vec<(SheetId, CurveRef)>,
    /// The parts there before whose shape or places change.
    pub parts: Vec<ReachedPart>,
    /// The sheets that look different, besides the one worked on.
    pub sheets: Vec<SheetId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReachedPart {
    pub id: PartId,
    pub name: String,
    /// How many times it stands in the model.
    pub places: usize,
}

fn live(book: &Book) -> impl Iterator<Item = &Sheet> {
    book.sheets.iter().filter(|s| !s.head.meta.deleted)
}

/// Whether a sheet is in both, with nothing on it or about it changed.
pub fn untouched(before: &Book, after: &Book, sheet: &SheetId) -> bool {
    let (Some(was), Some(now)) = (before.sheet(sheet), after.sheet(sheet)) else { return false };
    let same = |(a, b): (&Item, &Item)| a.meta.same(&b.meta);
    was.head.meta.same(&now.head.meta) && as_many(was, now) && pairs(was, now).all(same)
}

/// Whether a drawing of one's own that was told to keep its own list (V555) hides by it what it did.
fn hides_the_same(before: &Book, was: &SheetHead, after: &Book, now: &SheetHead) -> bool {
    !was.apart && now.apart && before.layers_out(was) == after.layers_out(now) && before.solids_out(was) == now.solids
}

impl Reach {
    /// What goes from `before` to `after`, worked on `on`.
    pub fn between(before: &Book, after: &Book, on: &SheetId) -> Self {
        let mut out = Self::default();
        // Every sheet whose own marks differ, with the paths that do.
        let (mut touched, mut paths) = (Vec::new(), Vec::new());
        for was in &before.sheets {
            let id = was.id();
            let Some(now) = after.sheet(&id) else { continue };
            let differ: Vec<(&Item, &Item)> = pairs(was, now).filter(|(a, b)| !a.meta.same(&b.meta)).collect();
            if differ.is_empty() && as_many(was, now) && was.head.meta.same(&now.head.meta) {
                continue;
            }
            for (a, b) in differ.iter().filter(|(a, _)| matches!(a.body, Body::Path(_) | Body::Construction(_))) {
                out.edges.extend(moved(a, b).into_iter().map(|key| (id.clone(), key)));
                paths.push((id.clone(), ItemId(a.meta.id.clone())));
            }
            // What a drawing hides it hides in itself: a view of it, or a copy, goes by another list.
            let mut as_was = SheetHead { meta: now.head.meta.clone(), ..was.head.clone() };
            let other = as_was != now.head;
            as_was.hides_as(&now.head);
            let alone = differ.is_empty() && as_many(was, now) && other && as_was == now.head;
            if alone && hides_the_same(before, &was.head, after, &now.head) {
                continue;
            }
            touched.push((id, was.head.meta.deleted != now.head.meta.deleted, alone));
        }
        let reached = |was: &&Part| {
            let gone = |s: &SheetId| touched.iter().any(|(t, whole, _)| t == s && *whole);
            let names = |(s, i): &(SheetId, ItemId)| *s == was.def.of && was.def.drawn().any(|p| p == i);
            let now = after.part(&was.id());
            now.is_none_or(|now| now.meta.deleted || !now.def.stands_as(&was.def))
                || gone(&was.def.of)
                || paths.iter().any(names)
        };
        // A part made with a reached one is another solid too, and so on.
        let standing = || before.parts.iter().filter(|p| !p.meta.deleted);
        let mut all: Vec<PartId> = standing().filter(reached).map(Part::id).collect();
        while let Some(p) =
            standing().find(|p| !all.contains(&p.id()) && p.def.with.iter().any(|w| all.contains(&w.part)))
        {
            all.push(p.id());
        }
        let parts = standing().filter(|p| all.contains(&p.id()));
        out.parts =
            parts.map(|p| ReachedPart { id: p.id(), name: p.def.name.clone(), places: p.def.places.len() }).collect();
        let layers = Relaid::between(before, after);
        let reprinted = |sheet: &Sheet| {
            let print = after.print_on(&sheet.id());
            print.is_some_and(|p| before.print(&p.id()).is_some_and(|was| !was.def.prints_as(&p.def)))
        };
        let shows = |sheet: &Sheet| {
            let seen = |i: &Item| match &i.body {
                Body::View(v) => {
                    touched.iter().any(|(t, _, alone)| !alone && placed::shows_sheet(after, &v.of, t))
                        || layers.shows(after, v)
                }
                _ => false,
            };
            touched.iter().any(|(t, ..)| *t == sheet.id())
                || reprinted(sheet)
                || !layers.layers.is_empty() && layers.seen_on(after, sheet)
                || sheet.live().any(seen)
        };
        out.sheets = live(after).filter(|s| s.id() != *on && shows(s)).map(Sheet::id).collect();
        out
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The layers that draw their items another way.
struct Relaid<'a> {
    before: &'a Book,
    /// Each, and whether only by showing or hiding them, which no view follows.
    layers: Vec<(LayerId, bool)>,
}

impl<'a> Relaid<'a> {
    fn between(before: &'a Book, after: &Book) -> Self {
        let changed = |was: &Layer| {
            let now = after.layer(&was.id()).filter(|now| !now.meta.same(&was.meta))?;
            let look = |l: &Layer| (l.def.weight, l.def.dash, l.def.colour, l.def.faded);
            let shown = |l: &Layer| !l.def.hidden || l.meta.deleted;
            let (looks, shows) = (look(was) != look(now), shown(was) != shown(now));
            (looks || shows || was.meta.deleted != now.meta.deleted).then(|| (was.id(), !looks))
        };
        Self { before, layers: before.layers.iter().filter_map(changed).collect() }
    }

    /// Whether `item` lies on one of them, and whether that one has another look.
    fn on(&self, item: &Item) -> Option<bool> {
        let on = item.on.as_ref()?;
        self.layers.iter().find(|(id, _)| *id == on.layer).map(|(_, same)| !same)
    }

    /// Whether a drawing shows an item on one of them another way.
    fn seen_on(&self, after: &Book, now: &Sheet) -> bool {
        let was = self.before.sheet(&now.id()).map_or_else(Default::default, |was| was.head.left_out());
        let differs = |i: &Item| {
            let hides = || self.before.hides(was, i) != after.hides(now.head.left_out(), i);
            self.on(i).is_some_and(|looks| looks || hides())
        };
        now.live().any(differs)
    }

    /// Whether a view shows an item on one of them another way.
    fn shows(&self, after: &Book, view: &View) -> bool {
        let differs = |i: &Item| {
            let (was, now) = (view.leaves_out(self.before, i), view.leaves_out(after, i));
            self.on(i).is_some_and(|looks| was != now || looks && !now)
        };
        !self.layers.is_empty() && after.sheet(&view.of).is_some_and(|s| s.live().any(differs))
    }
}

/// Whether as much was drawn on one as on the other, what was deleted with it.
pub(crate) fn as_many(was: &Sheet, now: &Sheet) -> bool {
    across::saved(was).count() == across::saved(now).count()
}

/// The items on both, each as it was and as it is. An edit keeps most of them in order, so each is looked for from
/// where the last one was found.
pub(crate) fn pairs<'a>(was: &'a Sheet, now: &'a Sheet) -> impl Iterator<Item = (&'a Item, &'a Item)> {
    let mut next = 0;
    was.own().filter_map(move |a| {
        let i = (next..now.items.len()).chain(0..next).find(|&i| now.items[i].meta.id == a.meta.id)?;
        next = i + 1;
        Some((a, &now.items[i]))
    })
}

/// The spans of a path that lie off the line or circle they were on. One that is gone has not moved.
fn moved(was: &Item, now: &Item) -> Vec<CurveRef> {
    let (before, after) = (curves(was), curves(now));
    let off = |i: usize| {
        let key = before.key(i)?;
        let (a, b) = (before.curve(key)?, after.curve(key)?);
        (!along(&a, &b)).then(|| key.clone())
    };
    (0..before.len()).filter_map(off).collect()
}

fn curves(item: &Item) -> Curves {
    let mut out = Curves::default();
    if !item.meta.deleted {
        out.item(item, &Vec::new(), Tol::RESOLUTION);
        out.sort();
    }
    out
}

/// Whether `b` lies on the whole line or circle that `a` is a piece of; a free curve, whether one is a piece of the other.
fn along(a: &Curve, b: &Curve) -> bool {
    let tol = Tol::RESOLUTION.mm();
    let round = |c: &Curve| match c {
        Curve::Arc(a) => Some((a.center(), a.radius())),
        Curve::Circle(c) => Some((c.center(), c.radius())),
        Curve::Seg(_) | Curve::Free(_) => None,
    };
    match (a, b) {
        (Curve::Seg(a), Curve::Seg(b)) => {
            let across = a.tangent(0.0).vec().perp();
            [b.a(), b.b()].iter().all(|p| (*p - a.a()).dot(across).abs() <= tol)
        }
        (Curve::Free(_), Curve::Free(_)) => parts::stretch(a, b, Tol::RESOLUTION).is_some(),
        _ => round(a).zip(round(b)).is_some_and(|((c, r), (d, s))| c.distance(d) <= tol && (r - s).abs() <= tol),
    }
}

impl ToJson for ReachedPart {
    fn write(&self, out: &mut Out) {
        out.obj().field("id", &self.id.0).field("name", &self.name).field("places", &self.places);
    }
}

impl ToJson for Reach {
    fn write(&self, out: &mut Out) {
        struct Edge<'a>(&'a (SheetId, CurveRef));
        impl ToJson for Edge<'_> {
            fn write(&self, out: &mut Out) {
                let (sheet, key) = self.0;
                out.obj().field("sheet", &sheet.0).field("item", &key.item.0).field("span", &key.span);
            }
        }
        let edges: Vec<Edge> = self.edges.iter().map(Edge).collect();
        let sheets: Vec<&String> = self.sheets.iter().map(|s| &s.0).collect();
        out.obj()
            .field_if(!edges.is_empty(), "edges", &edges)
            .field_if(!self.parts.is_empty(), "parts", &self.parts)
            .field_if(!sheets.is_empty(), "sheets", &sheets);
    }
}
