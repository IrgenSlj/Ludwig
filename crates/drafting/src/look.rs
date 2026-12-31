//! What a pick is made on: the sheet's own curves, or a figure's seen through a placed view (L3). Through a view
//! the pointer is taken back into the figure, so a target, its construction and every length are the figure's own, in
//! model mm, and equal whichever view of it is picked in.

use crate::refs::{self, CurveRef, Curves, Reach, Ref, TOL};
use crate::tool::{picked, snapped};
use ludwig_book::model::{Body, Dimension, ItemId, Number, Sheet, SheetId};
use ludwig_book::placed::{self, Onto};
use ludwig_plane::snap::{Kind, Kinds, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;

/// Why a pick on other curves than the first one's is not taken.
pub(crate) const ANOTHER: &str = "the first pick is not in this view; pick where it was made";
const NO_VIEW: &str = "no placed view of that id on this sheet";
const NO_FIGURE: &str = "the figure this view showed is gone";

/// A placed view as a pick sees through it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seen {
    pub id: ItemId,
    /// The figure's sheet.
    pub of: SheetId,
    /// N of 1:N.
    pub scale: f64,
    /// From the figure, in model mm, to the page.
    pub onto: Onto,
    /// Whether it is a copy with a type or values of its own, whose edges may lie elsewhere than in the block.
    pub fitted: bool,
}

/// The curves of a sheet, and the view they are seen through; `None` for the sheet's own.
pub(crate) struct Look {
    pub curves: Curves,
    pub seen: Option<Seen>,
}

impl Look {
    pub fn own(cx: &Cx) -> Self {
        Self { curves: crate::refs::curves(cx), seen: None }
    }

    /// Through the view `id` on the active sheet, or on the sheet's own curves.
    pub fn at(cx: &Cx, id: Option<&ItemId>) -> Result<Self, &'static str> {
        let Some(id) = id else { return Ok(Self::own(cx)) };
        let item = cx.active().and_then(|s| s.item(id)).filter(|i| !i.meta.deleted).ok_or(NO_VIEW)?;
        let Body::View(view) = &item.body else { return Err(NO_VIEW) };
        let onto = placed::onto(item).ok_or(NO_VIEW)?;
        let figure = placed::figure(cx.book, item).ok_or(NO_FIGURE)?;
        // The place turns and moves, so its scale is 1 / N alone; N itself is kept in the view.
        let scale = placed::scale(item).ok_or(NO_VIEW)?;
        let curves = Curves::through(cx.book, view, figure, TOL);
        let fitted = !view.fit.is_drawn();
        Ok(Self { curves, seen: Some(Seen { id: id.clone(), of: figure.id(), scale, onto, fitted }) })
    }

    /// The sheet's own curves, then each view's that shows something by the pointer.
    fn all(at: Point2, cx: &mut Cx) -> Vec<Self> {
        let reach = cx.aperture();
        let views = cx.book.sheet(cx.sheet).map(placed::views).unwrap_or_default();
        let near = views.into_iter().filter(|item| {
            let bounds = cx.cache.get(cx.book, cx.sheet, item).bounds;
            bounds.is_some_and(|b| {
                let b = b.grow(reach);
                (b.min.x..=b.max.x).contains(&at.x) && (b.min.y..=b.max.y).contains(&at.y)
            })
        });
        let ids: Vec<ItemId> = near.map(|item| ItemId(item.meta.id.clone())).collect();
        let seen: Vec<Self> = ids.iter().filter_map(|id| Self::at(cx, Some(id)).ok()).collect();
        std::iter::once(Self::own(cx)).chain(seen).collect()
    }

    pub fn is(&self, view: Option<&ItemId>) -> bool {
        self.seen.as_ref().map(|s| &s.id) == view
    }

    /// The sheet the curves are on.
    pub fn sheet<'a>(&self, cx: &Cx<'a>) -> Option<&'a Sheet> {
        cx.book.sheet(self.seen.as_ref().map_or(cx.sheet, |s| &s.of))
    }

    /// A point of the page as the curves have it.
    pub fn there(&self, p: Point2) -> Point2 {
        self.seen.as_ref().and_then(|s| s.onto.unapply(p)).unwrap_or(p)
    }

    /// A point by the curves as the page has it.
    pub fn here(&self, p: Point2) -> Point2 {
        self.seen.as_ref().map_or(p, |s| s.onto.apply(p))
    }

    /// The point of the page that a reference by these curves means; `name` is what the call says for it.
    pub fn point(&self, r: &Ref, name: &str) -> Result<Point2, String> {
        let p = self.curves.resolve(r, TOL).map(|p| self.here(p));
        let of = if self.seen.is_some() { "figure's" } else { "sheet's" };
        p.ok_or_else(|| format!("{name} does not resolve on the {of} curves"))
    }

    /// The point where something stands: on the page itself, whatever view it is read through.
    pub fn stands(&self, r: &Ref, name: &str, cx: &Cx) -> Result<Point2, String> {
        if self.seen.is_some() { Self::own(cx).point(r, name) } else { self.point(r, name) }
    }

    /// Makes a dimension the view's, measured in the figure's millimetres, where these curves are seen through one.
    pub fn read(&self, d: &mut Dimension) {
        if let Some(seen) = &self.seen {
            d.through = Some(seen.id.clone());
            d.number = Number::Plain;
            d.text = d.measured_at(Some(seen.scale)).unwrap_or_default();
        }
    }

    /// The units of the curves in a screen px.
    pub fn units_per_px(&self, cx: &Cx) -> f64 {
        cx.units_per_px * self.seen.as_ref().map_or(1.0, |s| s.scale)
    }

    /// The curves a pick may be drawn to: through a view, all that it shows.
    fn reach(&self, cx: &Cx) -> Reach<'_> {
        if self.seen.is_some() { Reach::all(&self.curves) } else { Reach::own(cx, &self.curves) }
    }

    /// How far a target may lie from the pointer, in units of the curves.
    fn aperture(&self, cx: &Cx) -> f64 {
        cx.pointer.aperture_px() * self.units_per_px(cx)
    }

    /// The target by the pointer, `last` a point of the page picked before. A typed place has none.
    pub fn target(&self, at: Point2, cx: &Cx, last: Option<Point2>) -> Option<Snap<usize>> {
        let hit = self.near(at, cx, last, cx.assist.snaps());
        self.saw(at, hit.as_ref(), cx, last);
        hit
    }

    fn near(&self, at: Point2, cx: &Cx, last: Option<Point2>, kinds: Kinds) -> Option<Snap<usize>> {
        if cx.aim.exact {
            return None;
        }
        let last = last.map(|p| self.there(p));
        let (at, reach) = (self.there(at), self.aperture(cx));
        let view = self.seen.as_ref().and_then(|s| cx.active()?.item(&s.id));
        let view = view.and_then(|i| if let Body::View(view) = &i.body { Some(view) } else { None });
        let lines = self.sheet(cx).map_or_else(Vec::new, |s| refs::grid(cx, s, view, at, reach));
        snapped(&self.reach(cx), at, reach, last, &lines, (&cx.assist, kinds))
    }

    fn saw(&self, at: Point2, hit: Option<&Snap<usize>>, cx: &Cx, last: Option<Point2>) {
        cx.aim.saw(last, self.taken(at, hit).0);
        cx.aim.draws(hit.is_some());
    }

    /// The point picked, on the page, and its reference on these curves.
    pub fn taken(&self, p: Point2, hit: Option<&Snap<usize>>) -> (Point2, Ref) {
        let (at, r) = picked(self.there(p), &self.curves, hit);
        (self.here(at), r)
    }

    /// The mark of a target on the page.
    pub fn mark(&self, s: &Snap<usize>, cx: &Cx) -> ludwig_book::paint::Part {
        crate::mark::mark(&Snap { at: self.here(s.at), on: s.on }, cx.units_per_px)
    }

    /// The straight edge or arc nearest the pointer, and how far it is in screen px.
    pub fn nearest(&self, at: Point2, cx: &Cx) -> Result<(&CurveRef, f64), &'static str> {
        let (at, px) = (self.there(at), self.units_per_px(cx));
        let key = crate::cut::nearest(&self.reach(cx), at, self.aperture(cx))?;
        let off = self.curves.curve(key).and_then(|c| c.nearest(at)).map_or(f64::INFINITY, |(_, q)| q.distance(at));
        Ok((key, off / px))
    }
}

/// The kinds by which a click says which curve it means.
fn chosen(cx: &Cx) -> Kinds {
    cx.assist.snaps().with(Kind::Nearest)
}

/// The curves the pointer is on and their target there: the kind that comes first wins, then the nearest on screen.
/// Without any target they are the sheet's own. Here a target says which curve is meant, so there is one with snap off too.
pub(crate) fn find(at: Point2, cx: &mut Cx, last: Option<Point2>) -> (Look, Option<Snap<usize>>) {
    let rank = |s: &Snap<usize>| Kind::ALL.iter().position(|k| *k == s.kind());
    let (mut best, mut own): (Option<(Look, Snap<usize>)>, _) = (None, None);
    for look in Look::all(at, cx) {
        let Some(s) = look.near(at, cx, last, chosen(cx)) else {
            own = own.or(Some(look).filter(|l| l.seen.is_none()));
            continue;
        };
        let off = look.here(s.at).distance(at);
        let ahead = best.as_ref().is_none_or(|(l, b)| {
            (rank(&s), off).partial_cmp(&(rank(b), l.here(b.at).distance(at))) == Some(std::cmp::Ordering::Less)
        });
        if ahead {
            best = Some((look, s));
        }
    }
    let (look, hit) = match best {
        Some((look, s)) => (look, Some(s)),
        None => (own.unwrap_or_else(|| Look::own(cx)), None),
    };
    look.saw(at, hit.as_ref(), cx, last);
    (look, hit)
}

/// The target of a pick after one made in `view`, on the same curves. An error where the pointer is on others.
pub(crate) fn again(
    at: Point2,
    view: Option<&ItemId>,
    cx: &mut Cx,
    last: Option<Point2>,
) -> Result<(Look, Option<Snap<usize>>), &'static str> {
    let look = Look::at(cx, view)?;
    let hit = look.near(at, cx, last, chosen(cx));
    look.saw(at, hit.as_ref(), cx, last);
    // A guide or a free point gives way to a curve that is somewhere else; a typed place finds none.
    let loose = hit.as_ref().is_none_or(|s| s.on.curves().is_empty());
    if loose
        && let (other, Some(s)) = find(at, cx, last)
        && !other.is(view)
        && !s.on.curves().is_empty()
    {
        return Err(ANOTHER);
    }
    Ok((look, hit))
}

/// The curves whose edge is nearest the pointer, and its name; else why there is none.
pub(crate) fn find_edge(at: Point2, cx: &mut Cx) -> Result<(Look, CurveRef), &'static str> {
    let mut best: Result<(Look, CurveRef, f64), &'static str> = Err("");
    for look in Look::all(at, cx) {
        match look.nearest(at, cx).map(|(key, off)| (key.clone(), off)) {
            Ok((key, off)) if best.as_ref().map_or(true, |(.., b)| off < *b) => best = Ok((look, key, off)),
            Err(why) if best.as_ref().is_err_and(|e| e.is_empty()) => best = Err(why),
            _ => {}
        }
    }
    best.map(|(look, key, _)| (look, key))
}
