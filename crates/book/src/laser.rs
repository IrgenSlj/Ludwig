//! A sheet for a laser (A6): what is on it to engrave, to score and to cut, as a drawing at true size with a layer for each
//! job, in the order a machine does them. A line to cut is moved by half the beam, a part's outline outward and a hole's
//! inward, so what is left has the size drawn. Of the cuts the innermost come first: a part cut free no longer lies still.

use crate::bounds::path_bounds;
use crate::burn::Burn;
use crate::dxf::{Dxf, dxf};
use crate::frame::Frame;
use crate::layer::{DrawnOn, Layer, LayerDef, LayerId, Layered, Own};
use crate::model::{Anchor, Body, Book, Edge, Item, ItemId, Meta, Path, Place, Sheet, SheetHead, SheetKind};
use crate::off::Mark;
use crate::order::OrderKey;
use crate::pen::{Colour, Dash, Medium, Opacity, Outline, Size};
use crate::{Point3, light, paint, placed};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::offset::{self, Join};
use ludwig_plane::path::Path as Laid;
use ludwig_plane::place::Motion;

/// A common beam, mm: what it burns away beside the line.
pub const BEAM: f64 = 0.2;
/// The widest beam that is one: past it a drawing is meant for another machine.
const WIDEST: f64 = 5.0;

const TWICE: &str = "a line that is there twice, burnt once";
const OPEN: &str = "an open cut, which runs on its line: only a closed outline keeps its size";
const NARROW: &str = "a hole no wider than the beam, cut on its line";
const PART: &str = "the edge of a view of a part of its figure: what is burnt there is whole";
const WORDS: &str = "a label the lettering cannot set";

/// What is to be burnt, in the sheet's own mm: a line, or an area as its item has it.
enum Work {
    Line(Laid),
    Area(Box<Item>),
}

/// Everything on `sheet` that has a job, with the item to name for it, in paint order.
fn work(book: &Book, sheet: &Sheet, lost: &mut Vec<(ItemId, &'static str)>) -> Vec<(Burn, ItemId, Work)> {
    let mut out = Vec::new();
    let mut take = |item: &Item, named: &Item, lost: &mut Vec<_>| {
        let Some(burn) = item.burn else { return };
        let id = ItemId(named.meta.id.clone());
        let laid = |p: &Laid| {
            let Place { a, b, t } = item.place;
            Motion::similar(a, b, t).ok().and_then(|m| m.path(p, Tol::RESOLUTION).ok())
        };
        match &item.body {
            Body::Hatch(_) => out.push((burn, id, Work::Area(Box::new(item.clone())))),
            Body::Path(p) => out.extend(laid(&p.path).map(|p| (burn, id, Work::Line(p)))),
            Body::Line(l) => {
                out.extend(light::straight(l).and_then(|p| laid(&p)).map(|p| (burn, id, Work::Line(p))));
            }
            Body::Note(n) => match paint::lettered(n, n.text_at()) {
                Some(all) => out.extend(all.iter().filter_map(laid).map(|p| (burn, id.clone(), Work::Line(p)))),
                None => lost.push((id, WORDS)),
            },
            _ => {}
        }
    };
    let on = DrawnOn { print: None, left: sheet.head.left_out() };
    for item in sheet.live().filter(|i| !book.hides(on.left, i)) {
        let dressed = book.dressed(item, on);
        let Body::View(view) = &dressed.body else {
            take(&dressed, item, lost);
            continue;
        };
        let mut burnt = false;
        placed::each(book, view, item.place, &mut |shown| {
            burnt |= shown.burn.is_some();
            take(shown, item, lost);
        });
        if burnt && view.within.is_some() {
            lost.push((ItemId(item.meta.id.clone()), PART));
        }
    }
    out
}

/// The cuts as the beam's middle runs, the innermost first.
fn cuts(all: Vec<(ItemId, Laid)>, beam: f64, lost: &mut Vec<(ItemId, &'static str)>) -> Vec<(ItemId, Laid)> {
    let boxes: Vec<_> = all.iter().map(|(_, p)| path_bounds(p, Place::IDENTITY)).collect();
    // How many outlines it lies in: a part in none or in two, a hole in one.
    let deep = |i: usize| {
        let mine = all[i].1.curves();
        // By most of its curves, as one that runs along the other's edge is on neither side of it.
        let most = |o: &Laid| 2 * mine.iter().filter(|c| o.holds(c.at(0.5))).count() > mine.len();
        let round = |j: usize| {
            let holds = |b: &crate::hit::Bounds, a: &crate::hit::Bounds| b.within(a) == *a;
            i != j && boxes[j].zip(boxes[i]).is_some_and(|(b, a)| holds(&b, &a)) && most(&all[j].1)
        };
        (0..all.len()).filter(|&j| round(j)).count()
    };
    let depths: Vec<usize> = (0..all.len()).map(deep).collect();
    let mut out = Vec::new();
    for level in (0..=depths.iter().copied().max().unwrap_or(0)).rev() {
        for (_, (id, path)) in all.iter().enumerate().filter(|(i, _)| depths[*i] == level) {
            if !path.closed() {
                lost.push((id.clone(), OPEN));
                out.push((id.clone(), path.clone()));
                continue;
            }
            match beside(path, beam / 2.0, level % 2 == 0) {
                Some(parts) => out.extend(parts.into_iter().map(|p| (id.clone(), p))),
                None => {
                    lost.push((id.clone(), NARROW));
                    out.push((id.clone(), path.clone()));
                }
            }
        }
    }
    out
}

/// A closed path `by` further out, or in; `None` where nothing is left of it.
fn beside(path: &Laid, by: f64, out: bool) -> Option<Vec<Laid>> {
    if by == 0.0 {
        return Some(vec![path.clone()]);
    }
    let wide = |all: &[Laid]| {
        let of = |p: &Laid| path_bounds(p, Place::IDENTITY).map_or(0.0, |b| b.max.x - b.min.x);
        all.iter().map(of).fold(0.0, f64::max)
    };
    // Which side is out depends on the way it runs; the larger one is.
    let was = wide(std::slice::from_ref(path));
    let sides = [by, -by].map(|d| offset::path(path, d, Join::Round, Tol::RESOLUTION).ok());
    sides.into_iter().flatten().find(|all| !all.is_empty() && (wide(all) > was) == out)
}

/// `sheet` for the machine, as DXF in the model's mm: a figure at its real size, a page at the paper's. An error says in words why
/// there is no file.
pub fn laser(book: &Book, sheet: &Sheet, beam: f64) -> Result<Dxf, String> {
    if !(0.0..=WIDEST).contains(&beam) {
        return Err("a beam is from 0 to 5 mm wide".into());
    }
    if !placed::is_figure(sheet) && sheet.head.anchor.paper_per_unit() != Some(1.0) {
        return Err("this sheet is neither a figure nor paper: it has no size in mm".into());
    }
    let mut lost = Vec::new();
    let mut jobs: [Vec<(ItemId, Body, Place)>; 3] = Default::default();
    let mut cut: Vec<(ItemId, Laid)> = Vec::new();
    let mut seen: Vec<(Burn, Laid)> = Vec::new();
    let body = |p: Laid| Body::Path(Path::new(p, 1.0));
    for (burn, id, work) in work(book, sheet, &mut lost) {
        match work {
            Work::Area(item) => jobs[burn as usize].push((id, item.body, item.place)),
            Work::Line(p) if seen.iter().any(|(b, q)| *b == burn && same(q, &p)) => lost.push((id, TWICE)),
            Work::Line(p) => {
                seen.push((burn, p.clone()));
                if burn == Burn::Cut {
                    cut.push((id, p));
                } else {
                    jobs[burn as usize].push((id, body(p), Place::IDENTITY));
                }
            }
        }
    }
    jobs[Burn::Cut as usize] =
        cuts(cut, beam, &mut lost).into_iter().map(|(id, p)| (id, body(p), Place::IDENTITY)).collect();
    if jobs.iter().all(Vec::is_empty) {
        return Err(
            "nothing on this sheet is to be cut, scored or engraved: give lines and areas a job with the laser".into(),
        );
    }
    let made = drawing(jobs);
    let file = dxf(&made, &made.sheets[0]).map_err(|why| why.to_string())?;
    lost.extend(file.lost);
    Ok(Dxf { bytes: file.bytes, lost })
}

/// Whether the beam would go over the same line for both: as long, each on the other. Which way a line runs and at which corner
/// an outline begins say nothing.
fn same(a: &Laid, b: &Laid) -> bool {
    let tol = Tol::RESOLUTION.mm();
    let long = |p: &Laid| p.curves().iter().map(Curve::length).sum::<f64>();
    let on = |a: &Laid, b: &Laid| {
        let near = |p| b.curves().iter().any(|c| c.nearest(p).is_some_and(|(_, q)| q.distance(p) <= tol));
        a.curves().iter().all(|c| [0.0, 0.5, 1.0].iter().all(|&t| near(c.at(t))))
    };
    a.closed() == b.closed() && (long(a) - long(b)).abs() <= tol * a.curves().len() as f64 && on(a, b) && on(b, a)
}

/// The jobs as a book of one figure: a layer for each, in their order.
fn drawing(jobs: [Vec<(ItemId, Body, Place)>; 3]) -> Book {
    let meta =
        |id: &str| Meta { id: id.into(), version: 1, nonce: 1, deleted: false, order: OrderKey::first(), at_ms: 0 };
    let mut book = Book::new("laser");
    let mut items = Vec::new();
    // Black, blue and red: black is what a drawing has that says no colour.
    let looks = [("Engrave", None), ("Score", Some(Colour(0x00_00ff))), ("Cut", Some(Colour(0xff_0000)))];
    for (all, (name, colour)) in jobs.into_iter().zip(looks) {
        if all.is_empty() {
            continue;
        }
        let def = LayerDef { weight: 5, colour, ..LayerDef::new(name.into()) };
        book.layers.push(Layer { meta: meta(name), def });
        items.extend(all.into_iter().map(|(id, body, place)| Item {
            meta: meta(&id.0),
            medium: Medium::TechnicalPen,
            size: Size::default(),
            dash: Dash::Solid,
            colour: None,
            opacity: Opacity::FULL,
            outline: Outline::None,
            light: None,
            burn: None,
            rubs: false,
            on: Some(Layered { layer: LayerId(name.into()), own: Own::default() }),
            tied: None,
            high: None,
            mark: Mark::default(),
            stood: false,
            veil: None,
            place,
            body,
        }));
    }
    let head = SheetHead {
        meta: meta("laser"),
        name: "Laser".into(),
        kind: SheetKind::Paper,
        anchor: Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::ORIGIN) },
        paper: None,
        veil: 0.0,
        edge: Edge::Cut,
        rect: None,
        home: None,
        hidden: false,
        without: Vec::new(),
        was: Vec::new(),
        solids: Vec::new(),
        apart: false,
        folder: None,
        locked: false,
        opacity: 1.0,
        title: None,
        print: None,
        legend: false,
        lists: Vec::new(),
        hung: Vec::new(),
        below: 1.0,
        sun: crate::model::USUAL_SUN,
        family: None,
        shows: None,
        stands: None,
    };
    book.sheets.push(Sheet { head, items });
    book
}
