//! Lines that are turned or mirrored out of the plane of their drawing (2.53, V443). Each is drawn anew on a drawing that lies where it then
//! is, and goes from its own: on the view of every project that looks that way, else on a drawing of the person's own in that plane, else on
//! a new one, as Work plane makes it. Lines that are all on one straight line lie in many planes: they go on any drawing that sees them
//! whole, so that no drawing is made that leans for a line alone.

use super::{Gone, NO_PLACE};
use crate::block::{keep_names, lay};
use crate::refs::{Fault, TOL};
use crate::section_line;
use crate::sizes::By;
use crate::solids::Laid;
use crate::transform::carried_item;
use crate::work_plane;
use ludwig_book::cache::Derived;
use ludwig_book::card::joined;
use ludwig_book::edit::Edit;
use ludwig_book::frame::{Frame, tidy};
use ludwig_book::model::{Body, Dimension, Item, ItemId, Sheet, SheetId};
use ludwig_book::placed::Seen;
use ludwig_book::refs::CurveRef;
use ludwig_book::views::{VIEWS, View};
use ludwig_book::{across, figures, group, section};
use ludwig_math::curve::Plane;
use ludwig_math::tol::EXTENT;
use ludwig_math::vec::Dir3;
use ludwig_plane::path::Span;
use ludwig_sketchbook::tool::{Away, Cx, Edge};
use ludwig_sketchbook::{Point2, Point3, Vec3};

/// A drawing that one step makes, and the view that it is, if it is one of those.
struct Made {
    view: Option<&'static str>,
    sheet: SheetId,
    name: String,
    zero: Frame,
}

/// What goes to other drawings in one step: the drawings first, then what lies on them, then the originals go.
#[derive(Default)]
pub(super) struct Out {
    made: Vec<Made>,
    sheets: Vec<Edit>,
    edits: Vec<Edit>,
    now: Vec<(Away, Away)>,
    /// The drawings that they lie on then, by name.
    names: Vec<String>,
}

/// The lines of one drawing, and where the plane is then that their heights count from.
struct Leaving<'a> {
    from: &'a Sheet,
    items: Vec<&'a Item>,
    laid: Laid,
}

/// Where lines go: what they are on the drawing whose heights count from that plane. `None` where they do not lie along it.
type Seeing<'a> = &'a dyn Fn(&Frame) -> Option<By>;

fn high(on: &Sheet, item: &Item) -> f64 {
    section::height(on, item).unwrap_or_default()
}

/// Whether lines can be laid on it, and are of the model there.
fn open(sheet: &Sheet) -> bool {
    across::of_model(sheet) && !sheet.head.locked
}

impl Leaving<'_> {
    /// The straight line in the model that all of them lie on then: a point of it and its way, one long.
    fn straight(&self) -> Option<(Point3, Vec3)> {
        let mut ends = Vec::new();
        for item in &self.items {
            let Body::Path(path) = &item.body else { return None };
            if !path.path.spans().all(|span| matches!(span, Span::Line { .. })) {
                return None;
            }
            let high = high(self.from, item);
            let corners = std::iter::once(path.path.start()).chain(path.path.spans().map(|span| span.to()));
            ends.extend(corners.map(|p| self.laid.at(item.place.apply(p), high)));
        }
        let from = *ends.first()?;
        let far = ends
            .iter()
            .map(|p| *p - from)
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .and_then(Dir3::new)?;
        ends.iter().all(|p| (*p - from).cross(far.vec()).length() <= TOL.mm()).then(|| (from, far.vec()))
    }

    /// Whether all of them lie in the plane of a drawing itself, not over or under it.
    fn flat(&self, by: &By) -> bool {
        self.items.iter().all(|item| tidy(by.up.of(high(self.from, item))) == 0.0)
    }
}

impl Out {
    /// Takes these lines of a drawing where `laid` has its plane. No words in a refusal: they would leave their plane, and cannot.
    pub fn take(
        &mut self,
        cx: &mut Cx,
        from: &Sheet,
        ids: &[ItemId],
        laid: Laid,
        copy: bool,
    ) -> Result<(), Option<String>> {
        let items: Vec<&Item> = from.live().filter(|i| ids.iter().any(|id| id.0 == i.meta.id)).collect();
        if items.is_empty() || !across::of_model(from) {
            return Err(None);
        }
        let mut solids = cx.book.parts.iter().filter(|p| !p.meta.deleted && p.def.of.0 == from.head.meta.id);
        if let Some(part) = solids.find(|p| !copy && p.def.drawn().any(|line| ids.contains(line))) {
            return Err(Some(format!(
                "{} is drawn by a line on {}: turn the solid with it",
                part.def.name, from.head.name
            )));
        }
        let leaving = Leaving { from, items, laid };
        let (sheet, name, by) = self.target(cx, &leaving)?;
        if !self.names.contains(&name) {
            self.names.push(name);
        }
        let on = cx.book.sheet(&sheet);
        let new: Vec<(&Item, ItemId)> = leaving.items.iter().map(|item| (*item, cx.ids.item(on))).collect();
        for (n, (item, id)) in new.iter().enumerate() {
            let mut gone = carried_item(item, by, n, TOL).map_err(|fault| Some(refused(&fault).to_owned()))?;
            keep_names(item, &mut gone);
            if let Body::Dimension(d) = &mut gone.body {
                hold(d, &new);
            }
            let high = tidy(by.up.of(high(from, item)));
            if high.abs() > EXTENT {
                return Err(Some(FAR.into()));
            }
            self.edits.extend(lay(cx, &sheet, id.clone(), gone));
            if high != 0.0 {
                self.edits.push(Edit::Lift { sheet: sheet.clone(), id: id.clone(), high: Some(high) });
            }
        }
        self.edits.extend(group::copied(&sheet, &new));
        for (item, id) in new {
            let was = ItemId(item.meta.id.clone());
            if !copy {
                self.edits.push(Edit::Delete { sheet: from.id(), id: was.clone() });
            }
            self.now.push(((from.id(), was), (sheet.clone(), id)));
        }
        Ok(())
    }

    /// The drawing they go to, its name, and what takes them there from theirs.
    fn target(&mut self, cx: &mut Cx, leaving: &Leaving) -> Result<(SheetId, String, By), String> {
        let faced = |zero: &Frame| leaving.laid.on(zero).filter(|by| by.up.times > 0.0);
        if let Some(there) = self.there(cx, leaving, &faced) {
            return Ok(there);
        }
        if let Some((at, line)) = leaving.straight() {
            let turned = |zero: &Frame| {
                let Frame::Plane { u, v, .. } = zero else { return None };
                leaving.laid.about(at, line, u.cross(*v))?.on(zero)
            };
            if let Some(there) = self.there(cx, leaving, &turned) {
                return Ok(there);
            }
        }
        let high = high(leaving.from, leaving.items[0]);
        let eye = Dir3::new(leaving.laid.off()).ok_or(NO_PLACE)?;
        let zero = Frame::upright(Plane::new(leaving.laid.at(Point2::ORIGIN, high), eye));
        let by = faced(&zero).ok_or(NO_PLACE)?;
        let own = self.made.iter().filter(|made| made.view.is_none()).count();
        let (sheet, name, edit) = work_plane::next(zero, own, cx)?;
        self.sheets.push(edit);
        self.made.push(Made { view: None, sheet: sheet.clone(), name: name.clone(), zero });
        Ok((sheet, name, by))
    }

    /// The first drawing that sees them so: their own, the one in hand, a view of every project, then one of the person's own that they
    /// lie in.
    fn there(&mut self, cx: &mut Cx, leaving: &Leaving, by: Seeing) -> Option<(SheetId, String, By)> {
        let book = cx.book;
        let on = |sheet: &Sheet| {
            let by = Some(sheet).filter(|s| open(s)).and_then(section::zero).and_then(|zero| by(&zero))?;
            Some((sheet.id(), sheet.head.name.clone(), by))
        };
        if let Some(there) = [Some(leaving.from), cx.active()].into_iter().flatten().find_map(on) {
            return Some(there);
        }
        let views = || VIEWS.iter().filter(|view| view.stands().is_some_and(|(_, seen)| seen != Seen::Section));
        if let Some(there) = views().filter_map(|view| view.of(book)).find_map(on) {
            return Some(there);
        }
        for view in views().filter(|view| view.of(book).is_none()) {
            let Some(by) = view.stands().and_then(|(side, _)| by(&side.zero())) else { continue };
            let (sheet, name) = self.view(cx, view)?;
            return Some((sheet, name, by));
        }
        let flat = |(_, _, by): &(SheetId, String, By)| leaving.flat(by);
        let own = book.sheets.iter().filter(|s| s.head.stands.is_none()).filter_map(on).find(flat);
        own.or_else(|| {
            let mut new = self.made.iter().filter(|made| made.view.is_none());
            let (made, by) = new.find_map(|made| Some((made, by(&made.zero).filter(|by| leaving.flat(by))?)))?;
            Some((made.sheet.clone(), made.name.clone(), by))
        })
    }

    /// The drawing of a view that is not in the project yet.
    fn view(&mut self, cx: &mut Cx, view: &'static View) -> Option<(SheetId, String)> {
        if let Some(made) = self.made.iter().find(|made| made.view == Some(view.id)) {
            return Some((made.sheet.clone(), made.name.clone()));
        }
        let edits = section_line::standing(cx, view.id).ok()?;
        let added =
            |e: &Edit| if let Edit::AddView { id, name, .. } = e { Some((id.clone(), name.clone())) } else { None };
        let (sheet, name) = edits.iter().find_map(added)?;
        self.sheets.extend(edits);
        let zero = view.stands()?.0.zero();
        self.made.push(Made { view: Some(view.id), sheet: sheet.clone(), name: name.clone(), zero });
        Some((sheet, name))
    }

    pub fn gone(self) -> Gone {
        let (names, n) = (joined(&self.names, " and "), self.now.len());
        let said = match n {
            0 => None,
            1 => Some(format!("the line went to {names}")),
            _ => Some(format!("{n} lines went to {names}")),
        };
        let mut edits = self.sheets;
        edits.extend(self.edits);
        Gone { edits, now: self.now, said }
    }
}

const FAR: &str = "a line cannot stand there";
const SIDED: &str = "text and symbols have a side to be read from: take them out of what is picked";

fn refused(fault: &Fault) -> &'static str {
    match fault {
        Fault::Mirrored(_) => SIDED,
        _ => FAR,
    }
}

/// Lays a dimension on the curves as they are called now; where one of them stays behind it keeps its points, and follows nothing.
fn hold(d: &mut Dimension, new: &[(&Item, ItemId)]) {
    let now = |id: &ItemId| new.iter().find(|(was, _)| was.meta.id == id.0).map(|(_, id)| id.clone());
    if let Some(view) = &d.through {
        // Its curves are those of the figure that the view shows.
        d.through = now(view);
        if d.through.is_none() {
            *d.on = Default::default();
        }
        return;
    }
    for on in d.on.iter_mut() {
        let all = on.iter().flat_map(|on| on.curves()).all(|c| now(&c.item).is_some());
        *on = on
            .take()
            .filter(|_| all)
            .map(|on| on.map(|c| CurveRef { item: now(&c.item).unwrap_or_else(|| c.item.clone()), ..c.clone() }));
    }
}

/// What these are in the model where `laid` has their drawing.
pub(super) fn edges(cx: &Cx, from: &Sheet, ids: &[ItemId], laid: &Laid) -> Vec<Edge> {
    let items = ids.iter().filter_map(|id| from.item(id)).filter(|i| !i.meta.deleted);
    let shown = |item| figures::shown(&laid.plane(high(from, item)), &Derived::on(cx.book, cx.drawn_on(), item).parts);
    items.flat_map(shown).collect()
}
