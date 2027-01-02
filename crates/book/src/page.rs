//! The issued page (M14): a sheet's drawing laid out as paper, for the writers that save it (SVG, then PDF).
//!
//! A page is in paper mm, x right and y down from the top left of the sheet's rect, the way a page is read and
//! the way SVG counts. It is built from what the painter draws, so it shows what the sheet shows: a centreline
//! keeps its segments, arcs and circles exactly (the y flip turns each arc the other way about its own centre),
//! the pen's ink and a wash are filled rings, a hatch is its segments, a dimension's number is the lettering's
//! strokes; what a stick drew is a picture of its paint. What a page cannot carry yet, a note in the hand's font or
//! a placed picture, is left out and its item named.
//! Only paper is paged: a loose page or a drawing sheet, whose units are paper mm, with a size.

use crate::beside;
use crate::cache::Derived;
use crate::dash;
use crate::model::{Body, Book, ItemId, Place, Rect, Sheet};
use crate::paint::{Geom, Rgba};
use crate::tape::Tapes;
use crate::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Refusal};
use ludwig_plane::path::{Path, Refused, Span};
use wet::Wet;

pub mod pack;
pub mod pdf;
pub mod svg;
mod wet;

pub use wet::Picture;

/// A sheet as paper.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Width and height in mm.
    pub size: Vec2,
    /// Real mm per paper mm (N in 1:N), where the sheet is to scale.
    pub scale: Option<f64>,
    /// What is drawn, in paint order.
    pub marks: Vec<Mark>,
    /// Items with something left out, in paint order.
    pub left_out: Vec<ItemId>,
    /// How many lines and arcs are too short to be anything on paper ([`Tol::RESOLUTION`]), and are not there.
    pub short: usize,
}

/// One thing drawn on the page, in a colour with its opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub ink: Ink,
    pub colour: Rgba,
}

/// Ink on paper, in paper mm. Strokes have round ends and joins.
#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    /// A centreline `width` wide, broken by `dash`: on and off lengths in mm in turn, an on of 0 a dot; empty for
    /// a solid line. A circle keeps [`Path::circle`].
    Stroke { path: Path, width: f64, dash: Vec<f64> },
    /// Separate segments `width` wide.
    Segments { segs: Vec<[Point2; 2]>, width: f64 },
    /// Closed rings filled together, by the even-odd rule or else the non-zero one.
    Fill { rings: Vec<Vec<Point2>>, even_odd: bool },
    /// Round dots of radius `r`.
    Dots { at: Vec<Point2>, r: f64 },
    /// The marks after it show only inside this closed ring, until an empty one.
    Clip(Vec<Point2>),
    /// What follows multiplies with what lies under it, until this says no more.
    Press(bool),
    /// Paint, as a picture; of the mark's colour only the opacity counts.
    Picture(Picture),
}

/// Why a sheet has no page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unpaged {
    /// Its units are not paper mm: a view plane or a table.
    NotPaper,
    /// It covers the whole view, so it has no size.
    NoSize,
    /// An exact stroke cannot be represented after placement on the paper.
    Path { item: ItemId, fault: Refused },
}

impl std::fmt::Display for Unpaged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unpaged::NotPaper => {
                f.write_str("this drawing is in the model, not on paper: place a view of it on a sheet")
            }
            Unpaged::NoSize => f.write_str("this sheet has no paper size"),
            Unpaged::Path { item, fault } => {
                let why = match fault.why {
                    Refusal::Degenerate => "at or below paper resolution",
                    Refusal::OutOfSpace => "outside the supported paper coordinates",
                    Refusal::OffCircle => "off its circle after placement",
                };
                write!(f, "cannot print item {}: span {} is {why}", item.0, fault.span + 1)
            }
        }
    }
}

impl Page {
    /// The page of `sheet`, a sheet of `book`, whose figures its views show.
    pub fn of(book: &Book, sheet: &Sheet) -> Result<Page, Unpaged> {
        let anchor = &sheet.head.anchor;
        if anchor.paper_per_unit() != Some(1.0) {
            return Err(Unpaged::NotPaper);
        }
        let rect = sheet.head.rect.ok_or(Unpaged::NoSize)?;
        let mut page = Page {
            size: rect.max - rect.min,
            scale: anchor.world_per_unit(),
            marks: Vec::new(),
            left_out: Vec::new(),
            short: 0,
        };
        let (strip, on) = (beside::items(book, sheet), book.drawn_on(&sheet.id()));
        let mut wet = Wet::new(sheet.head.stock().relief(), sheet.head.light());
        let tapes = Tapes::among(sheet.live());
        for (nth, item) in sheet.live().chain(&strip).enumerate() {
            let mut whole = true;
            let mut parts = Derived::on(book, on, item).parts;
            tapes.keep_off(nth, item, &mut parts);
            for part in parts {
                if let Geom::Dry(dry) = &part.geom {
                    wet.lay(dry, part.colour, page.marks.len());
                    continue;
                }
                wet.parts();
                // A construction line is for the drawing alone, so a page that leaves it out loses nothing.
                if matches!(item.body, Body::Construction(_)) {
                    continue;
                }
                let (ink, short) = ink(&part.geom, &rect)
                    .map_err(|fault| Unpaged::Path { item: ItemId(item.meta.id.clone()), fault })?;
                page.short += short;
                match ink {
                    Some(ink) => page.marks.push(Mark { ink, colour: part.colour }),
                    None => whole &= short > 0,
                }
            }
            if !whole {
                page.left_out.push(ItemId(item.meta.id.clone()));
            }
        }
        wet.ends(&rect, &mut page.marks);
        Ok(page)
    }
}

/// From the sheet to the page: from the rect's top left, y down.
fn flip(rect: &Rect) -> impl Fn(Point2) -> Point2 + '_ {
    |p| Point2::new(p.x - rect.min.x, rect.max.y - p.y)
}

/// What prints of it, and how many of its lines are too short to.
fn ink(geom: &Geom, rect: &Rect) -> Result<(Option<Ink>, usize), Refused> {
    let f = flip(rect);
    let all = |ps: &[Point2]| ps.iter().map(|&p| f(p)).collect::<Vec<_>>();
    let ink = match geom {
        Geom::Path { path, place, width, dash } => {
            let length = path.curves().iter().map(|c| c.length()).sum::<f64>() * place.scale();
            let dash = dash::stroked(*dash, *width, length).into_iter().map(|l| l * width).collect();
            let (path, short) = paged(path, place, &f)?;
            return Ok((path.map(|path| Ink::Stroke { path, width: *width, dash }), short));
        }
        Geom::Lines { segs, width } => Ink::Segments { segs: segs.iter().map(|s| s.map(&f)).collect(), width: *width },
        Geom::Stretches { rings, .. } => Ink::Fill { rings: rings.iter().map(|r| all(r)).collect(), even_odd: false },
        Geom::Ink(ring) => Ink::Fill { rings: vec![all(ring)], even_odd: false },
        Geom::Rings(rings) => Ink::Fill { rings: rings.iter().map(|r| all(r)).collect(), even_odd: true },
        Geom::Dots { at, r } => Ink::Dots { at: all(at), r: *r },
        Geom::Clip(ring) => Ink::Clip(all(ring)),
        Geom::Press(on) => Ink::Press(*on),
        Geom::Dry(_)
        | Geom::Endless { .. }
        | Geom::Text { .. }
        | Geom::Image { .. }
        | Geom::Frame(_)
        | Geom::Lens { .. }
        | Geom::Lit(_) => {
            return Ok((None, 0));
        }
    };
    Ok((Some(ink), 0))
}

/// A path placed and flipped: each arc keeps its centre and radius and turns the other way. A scale makes some of its lines and arcs too short to be
/// there (5.11): those go, how many is said, and the next one begins where the last one ended. None where nothing stays.
fn paged(path: &Path, place: &Place, flip: &impl Fn(Point2) -> Point2) -> Result<(Option<Path>, usize), Refused> {
    let f = |p| flip(place.apply(p));
    let tol = Tol::RESOLUTION;
    if let Some(c) = path.circle() {
        let circle = match Circle::new(f(c.center()), c.radius() * place.scale(), tol) {
            Err(Refusal::Degenerate) => return Ok((None, 1)),
            circle => circle.map_err(|why| Refused { span: 0, why })?,
        };
        return Ok((Some(Path::from_circle(circle, tol)?), 0));
    }
    let mut spans: Vec<Span> = path
        .spans()
        .map(|s| match s {
            Span::Line { to } => Span::Line { to: f(to) },
            Span::Arc { center, to, ccw } => Span::Arc { center: f(center), to: f(to), ccw: !ccw },
            Span::Free { way, to } => Span::Free { way: way.moved(f, true), to: f(to) },
        })
        .collect();
    let (start, all) = (f(path.start()), spans.len());
    let mut round = None; // the arc that was last put right
    while !spans.is_empty() {
        match Path::new(start, &spans, tol) {
            Err(Refused { span, why: Refusal::Degenerate }) => drop(spans.remove(span)),
            // It begins elsewhere by less than can be told: its centre is as far from both ends again.
            Err(Refused { span, why: Refusal::OffCircle }) if round != Some((span, spans.len())) => {
                round = Some((span, spans.len()));
                let from = if span == 0 { start } else { spans[span - 1].to() };
                if let Span::Arc { center, to, .. } = &mut spans[span] {
                    let across = (*to - from).perp();
                    let off = *center - from.midpoint(*to);
                    *center = from.midpoint(*to) + across * (off.dot(across) / across.dot(across));
                }
            }
            path => return Ok((Some(path?), all - spans.len())),
        }
    }
    Ok((None, all))
}
