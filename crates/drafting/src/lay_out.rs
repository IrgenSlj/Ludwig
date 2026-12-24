//! Views laid out on a page (PLAN G1): every drawing of the building on one sheet, at one scale, clear of each other and of
//! the title block. By hand it is a key in the page's settings.
//!
//! They stand in rows, in reading order. A row starts with the next drawing; beside it stand those that fit there, more than
//! one over the other where the first is high, as the short elevations beside a plan. All of a row stand on one line: an
//! upright drawing with the ground, z = 0 of the model, any other with its lowest line.

use crate::fields;
use ludwig_book::beside::{self, MARGIN};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::hit::Bounds;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{Anchor, Body, ItemId, Place, Rect, Sheet, SheetId, View};
use ludwig_book::placed::{self, Seen};
use ludwig_book::scale::{STOPS, ratio};
use ludwig_book::section;
use ludwig_book::view_title;
use ludwig_book::{Point2, Vec2};
use ludwig_math::sorted::sort_by;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::program(&ludwig::LAY_OUT, Call::new(call, r#"{"figures":["plan"],"scale":100}"#));

/// What a program writes to call `lay_out`.
pub(crate) const TAKES: Takes = Takes {
    id: "lay_out",
    fields: &[
        (
            "figures",
            r#"{"type":"array","items":{"type":"string"},"minItems":1,"description":"The ids of the drawings to lay out, in their order, beside the views on the page. Omit for the page's own views, or on a page without one for all sections, elevations and floor plans."}"#,
        ),
        fields::SCALE,
    ],
};

const NO_PAGE: &str = "views are laid out on paper with a size and no scale of its own; edit_paper gives a page one";
const NO_VIEW: &str = "there is no section, elevation or floor plan to lay out yet; `figures` names other drawings";
const EMPTY: &str = "the drawings to lay out are empty";

/// Between two drawings, in mm on paper: at least, and at most where there is room to spare.
const GAP: f64 = 10.0;
const WIDE: f64 = 40.0;
/// A sum of sizes that is over the edge by less is on it.
const HAIR: f64 = 1e-6;

/// A view to lay out: a new one, or one that is on the page.
struct Laid {
    view: View,
    item: Option<ItemId>,
    /// What it shows, in the figure's mm.
    shows: Bounds,
    name: String,
    /// The line it stands on, in the figure's mm.
    ground: f64,
}

impl Laid {
    fn size(&self, n: f64) -> Size {
        let title = view_title::size(&self.name, n);
        Size {
            wide: ((self.shows.max.x - self.shows.min.x) / n).max(title.x),
            over: (self.shows.max.y - self.ground) / n,
            under: (self.ground - self.shows.min.y) / n + title.y,
        }
    }
}

/// What a view takes up on paper over and under the line it stands on, its title included.
#[derive(Clone, Copy)]
struct Size {
    wide: f64,
    over: f64,
    under: f64,
}

impl Size {
    fn high(&self) -> f64 {
        self.over + self.under
    }
}

/// Columns of views, by their places in the list; the first has the view the row starts with.
struct Row {
    columns: Vec<Vec<usize>>,
    size: Size,
}

/// `{"figures": [sheet ids], "scale": N}`: those drawings and the page's own views at 1:N, or at the largest standard scale
/// at which all fit. Without figures the page's views, or where it has none all sections, elevations and floor plans.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        Ok((f.opt::<Vec<String>>("figures")?.unwrap_or_default(), f.opt::<f64>("scale")?))
    };
    let (figures, scale) = read().map_err(|e: Error| e.to_string())?;
    if scale.is_some_and(|n| !(n.is_finite() && n > 0.0)) {
        return Err("the scale is the N of 1:N, above zero".into());
    }
    let book = cx.book;
    let page = book.sheet(cx.sheet).filter(|s| placed::holds_views(&s.head.anchor)).ok_or(NO_PAGE)?;
    let rect = page.head.rect.ok_or(NO_PAGE)?;
    let all = views(cx, page, &figures)?;
    let taken = beside::boxes(book, page);
    let put = |n: f64| put(&all, n, &rect, &taken);
    let largest = || STOPS.iter().find_map(|&n| Some((n, put(n)?)));
    let (n, places) = match scale {
        None => largest().ok_or("no standard scale shows them all on this page")?,
        Some(n) => (n, put(n).ok_or_else(|| off(n, largest().map(|(n, _)| n)))?),
    };
    let count = if all.len() == 1 { "1 view".into() } else { format!("{} views", all.len()) };
    cx.notes.push(format!("{count} at {}", ratio(n)));
    let (pen, sheet) = (cx.style.pen, cx.sheet.clone());
    let mut edits = Vec::new();
    for (Laid { view, item, .. }, place) in all.into_iter().zip(places) {
        match item {
            Some(id) => {
                let mirrored = view.mirrored;
                edits.push(Edit::Resize { sheet: sheet.clone(), id, scale: n, mirrored, place });
            }
            None => {
                let id = cx.ids.item(Some(page));
                let body = Body::View(View { scale: n, ..view });
                edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer: None, body });
                edits.push(Edit::Place { sheet: sheet.clone(), id, place });
            }
        }
    }
    Ok(edits)
}

fn off(n: f64, fits: Option<f64>) -> String {
    let then = fits.map(|n| format!("; {} does", ratio(n))).unwrap_or_default();
    format!("{} does not fit on the page{then}", ratio(n))
}

/// What is laid out, in order: as asked for, else plans, sections, then elevations.
fn views(cx: &Cx, page: &Sheet, asked: &[String]) -> Result<Vec<Laid>, String> {
    let book = cx.book;
    let named = |name: &String| {
        let found = placed::figures(book).find(|s| s.id() == SheetId(name.clone()));
        found.ok_or_else(|| format!("{name} is not a figure on a plane"))
    };
    let asked = asked.iter().map(named).collect::<Result<Vec<&Sheet>, _>>()?;
    let mut all = Vec::new();
    for item in placed::views(page) {
        let (Body::View(view), Some(figure)) = (&item.body, placed::figure(book, item)) else { continue };
        all.push((figure, view.clone(), Some(ItemId(item.meta.id.clone()))));
    }
    let new = |of: &Sheet| View { titled: true, ..View::whole(of.id(), 1.0) };
    if all.is_empty() && asked.is_empty() {
        all.extend(section::views(book).map(|(s, ..)| (s, new(s), None)));
        if all.is_empty() {
            return Err(NO_VIEW.into());
        }
    }
    for figure in &asked {
        if !all.iter().any(|(of, ..)| of.id() == figure.id()) {
            all.push((figure, new(figure), None));
        }
    }
    let rank = |of: &Sheet| match of.head.shows.map(|s| s.seen) {
        _ if asked.iter().any(|s| s.id() == of.id()) => asked.iter().position(|s| s.id() == of.id()).unwrap_or(0),
        None | Some(Seen::Plan) => asked.len(),
        Some(Seen::Section) => asked.len() + 1,
        Some(Seen::Elevation) => asked.len() + 2,
    };
    sort_by(&mut all, |(a, ..), (b, ..)| rank(a).cmp(&rank(b)));
    let laid = all.into_iter().filter_map(|(figure, view, item)| {
        // At 1:1 on an unmoved place its box is in the figure's own mm.
        let view = View { scale: 1.0, ..view };
        let shows = placed::shown(book, figure, &view, Place::IDENTITY)?;
        let ground = ground(figure).unwrap_or(shows.min.y);
        Some(Laid { view, item, shows, name: figure.head.name.clone(), ground })
    });
    let laid: Vec<Laid> = laid.collect();
    if laid.is_empty() { Err(EMPTY.into()) } else { Ok(laid) }
}

/// Where the ground lies in a figure that stands upright, in its own mm.
fn ground(figure: &Sheet) -> Option<f64> {
    match figure.head.anchor {
        Anchor::View { frame: Frame::Plane { origin, v, .. }, .. } if (v.z - 1.0).abs() < 1e-9 => Some(-origin.z),
        _ => None,
    }
}

/// Where each view goes at 1:`n`, or `None` where they don't all fit: with room to spare between them, else close together,
/// and where the title block or a list is in the way, on what is left over or under it.
fn put(all: &[Laid], n: f64, page: &Rect, taken: &[Bounds]) -> Option<Vec<Place>> {
    let inner = Bounds { min: page.min + Vec2::new(MARGIN, MARGIN), max: page.max - Vec2::new(MARGIN, MARGIN) };
    let middle = inner.min.lerp(inner.max, 0.5).y;
    let mut left = inner;
    for b in taken {
        if b.min.lerp(b.max, 0.5).y < middle {
            left.min.y = left.min.y.max(b.max.y + GAP);
        } else {
            left.max.y = left.max.y.min(b.min.y - GAP);
        }
    }
    let sizes: Vec<Size> = all.iter().map(|v| v.size(n)).collect();
    let clear = |at: &Point2, s: &Size| {
        let apart = Vec2::new(GAP, GAP) * 0.5;
        let own = Bounds { min: *at - Vec2::new(0.0, s.under) - apart, max: *at + Vec2::new(s.wide, s.over) + apart };
        taken.iter().all(|t| !t.overlaps(&own))
    };
    let stands = [(inner, WIDE), (inner, GAP), (left, WIDE)].into_iter().find_map(|(room, most)| {
        arrange(&sizes, &room, most).filter(|at| at.iter().zip(&sizes).all(|(at, size)| clear(at, size)))
    })?;
    let place =
        |(v, at): (&Laid, Point2)| Place::translate(at.to_vec() - Vec2::new(v.shows.min.x, v.ground) * (1.0 / n));
    Some(all.iter().zip(stands).map(place).collect())
}

/// Where each view stands in `room`: the left end of its line. At most `most` is left between two; what is over then is round
/// them all, or right and under them where they stand close.
fn arrange(sizes: &[Size], room: &Bounds, most: f64) -> Option<Vec<Point2>> {
    let (wide, high) = (room.max.x - room.min.x, room.max.y - room.min.y);
    let rows = rows(sizes, wide)?;
    let across = |row: &Row| row.columns.iter().map(|c| widest(sizes, c)).sum::<f64>();
    let gap = |spare: f64, gaps: usize| if gaps == 0 { most } else { (spare / gaps as f64).min(most) };
    let down: f64 = rows.iter().map(|r| r.size.high()).sum();
    let under = gap(high - down, rows.len() - 1);
    let beside = rows.iter().map(|r| gap(wide - across(r), r.columns.len() - 1)).fold(most, f64::min);
    let tall = down + under * (rows.len() - 1) as f64;
    if under < GAP - HAIR || tall > high + HAIR {
        return None;
    }
    let broad = rows.iter().map(|r| across(r) + beside * (r.columns.len() - 1) as f64).fold(0.0, f64::max);
    let round = if most > GAP { Vec2::new(wide - broad, tall - high) * 0.5 } else { Vec2::ZERO };
    let mut top = Point2::new(room.min.x, room.max.y) + round;
    let mut stands = vec![Point2::ORIGIN; sizes.len()];
    for Row { columns, size } in &rows {
        let mut x = top.x;
        for column in columns {
            let spare = size.high() - column.iter().map(|&i| sizes[i].high()).sum::<f64>();
            let mut y = top.y;
            for &i in column {
                stands[i] = Point2::new(x, if column.len() == 1 { top.y - size.over } else { y - sizes[i].over });
                y -= sizes[i].high() + spare / (column.len().max(2) - 1) as f64;
            }
            x += widest(sizes, column) + beside;
        }
        top.y -= size.high() + under;
    }
    Some(stands)
}

fn widest(sizes: &[Size], column: &[usize]) -> f64 {
    column.iter().map(|&i| sizes[i].wide).fold(0.0, f64::max)
}

/// The rows of a page `wide` mm across; `None` when one view alone is wider.
fn rows(sizes: &[Size], wide: f64) -> Option<Vec<Row>> {
    let mut left: Vec<usize> = (0..sizes.len()).collect();
    let mut rows = Vec::new();
    while !left.is_empty() {
        let first = left.remove(0);
        let mut row = Row { columns: vec![vec![first]], size: sizes[first] };
        let mut x = sizes[first].wide;
        if x > wide + HAIR {
            return None;
        }
        while let Some(k) = left.iter().position(|&i| x + GAP + sizes[i].wide <= wide + HAIR) {
            let mut column = vec![left.remove(k)];
            let beside = sizes[column[0]];
            (row.size.over, row.size.under) = (row.size.over.max(beside.over), row.size.under.max(beside.under));
            let mut high = beside.high();
            while let Some(k) = left.iter().position(|&i| {
                x + GAP + sizes[i].wide <= wide + HAIR && high + GAP + sizes[i].high() <= row.size.high() + HAIR
            }) {
                high += GAP + sizes[left[k]].high();
                column.push(left.remove(k));
            }
            x += GAP + widest(sizes, &column);
            row.columns.push(column);
        }
        rows.push(row);
    }
    Some(rows)
}
