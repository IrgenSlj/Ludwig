//! Every kind of thing a sheet holds, through every way out of it: the file, a page's SVG and PDF, the drawing file, a view at
//! half its size, and turned over. Each kind was built on its own, so this is where they meet.

use crate::dxf::{p, path, sid};
use ludwig_book::burn::Burn;
use ludwig_book::cache::Derived;
use ludwig_book::collage::{Cutout, Texture};
use ludwig_book::dxf::dxf;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::hit::Bounds;
use ludwig_book::light::{Glow, Light};
use ludwig_book::model::{Anchor, Body, Book, Fill, Hatch, Item, ItemId, Note, Place, Rect, SheetId, SheetKind, View};
use ludwig_book::page::{Page, pdf::pdf, svg::svg};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::pen::{Pen, Size};
use ludwig_book::screen::Pulled;
use ludwig_book::{Point2, Vec2};
use ludwig_plane::curve::Way;
use ludwig_plane::path::Span;

fn area(fill: Fill) -> Body {
    let boundary = vec![p(20.0, 20.0), p(80.0, 20.0), p(80.0, 60.0), p(20.0, 60.0)];
    Body::Hatch(Hatch { boundary, holes: Vec::new(), spans: Vec::new(), scale: 25.4 / 96.0, fill })
}

fn kinds() -> Vec<(&'static str, Pen, Body)> {
    let line = || path(p(20.0, 20.0), &[Span::Line { to: p(80.0, 20.0) }, Span::Line { to: p(80.0, 60.0) }]);
    let oval = Way::Ellipse { center: p(50.0, 40.0), long: Vec2::new(30.0, 0.0), ratio: 0.5, ccw: true };
    let ring = [p(20.0, 40.0), p(80.0, 40.0)].map(|to| Span::Free { way: oval, to });
    let label = || Body::Note(Note::label("Hall 12".into(), p(20.0, 60.0), 12.0));
    let typed = Body::Note(Note::typed("Dear Sir".into(), p(20.0, 60.0), 8.0));
    let torn = Fill::Paper(Cutout { texture: Texture::Kraft, torn: vec![[0, 0, 2]] });
    let tone = Fill::Screen(Pulled { tone: Some([p(20.0, 40.0), p(80.0, 40.0)]) });
    let burnt = |b: Burn| b.pen(Size::MEDIUM);
    vec![
        ("line", Pen::default(), line()),
        ("oval", Pen::default(), path(p(80.0, 40.0), &ring)),
        ("label", Pen::default(), label()),
        ("typed", Pen::default(), typed),
        ("solid", Pen::default(), area(Fill::Pattern(Pattern::Solid))),
        ("paper", Pen::default(), area(torn)),
        ("print", Pen::default(), area(Fill::Screen(Pulled { tone: None }))),
        ("dots", Pen::default(), area(tone)),
        ("tube", Glow::Pink.pen(Light::Neon), line()),
        ("lamps", Glow::Pink.pen(Light::Lamps), path(p(80.0, 40.0), &ring)),
        ("sign", Glow::Pink.pen(Light::Neon), label()),
        ("cut", burnt(Burn::Cut), line()),
        ("score", burnt(Burn::Score), label()),
        ("relief", burnt(Burn::Engrave), area(Fill::Pattern(Pattern::Solid))),
    ]
}

/// The thing on a figure, a page of its own, and a second page with a view of the figure at half its size.
fn book(pen: Pen, body: &Body) -> Book {
    let mut book = Book::new("Kinds");
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let on = |s: &str, id: &str, pen, body| Edit::Add { sheet: sid(s), id: ItemId(id.into()), pen, layer: None, body };
    let half = View {
        of: sid("figure"),
        scale: 2.0,
        without: vec![],
        within: None,
        copy: false,
        mirrored: false,
        fit: Default::default(),
    };
    let a4 = Some(Rect { min: Point2::ORIGIN, max: p(210.0, 297.0) });
    let size = |id: &str| Edit::StyleSheet {
        sheet: sid(id),
        paper: None,
        veil: 0.0,
        edge: ludwig_book::model::Edge::Cut,
        rect: a4,
    };
    let edits = vec![
        sheet("figure", plan),
        sheet("own", Anchor::PAGE),
        sheet("half", Anchor::PAGE),
        size("own"),
        size("half"),
        on("figure", "a", pen, body.clone()),
        on("own", "b", pen, body.clone()),
        on("half", "v", Pen::default(), Body::View(half)),
    ];
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
    book
}

fn item<'a>(book: &'a Book, sheet: &SheetId) -> &'a Item {
    book.sheet(sheet).unwrap().live().next().unwrap()
}

fn seen(book: &Book, sheet: &str) -> Bounds {
    let parts = Derived::of(book, item(book, &sid(sheet))).parts;
    // What is drawn inside a ring shows no further than the ring.
    let ring = |p: &&Part| matches!(&p.geom, Geom::Clip(ring) if !ring.is_empty());
    match parts.iter().find(ring) {
        Some(ring) => Bounds::of(ring.points()).unwrap(),
        None => Bounds::of(parts.iter().flat_map(|p| p.points())).unwrap(),
    }
}

#[test]
fn every_kind_is_the_same_after_the_file_and_on_every_way_out() {
    for (name, pen, body) in kinds() {
        let book = book(pen, &body);
        let again = Book::from_json(&book.to_json()).unwrap();
        assert_eq!(again, book, "{name}: the file");
        for sheet in ["own", "half"] {
            let page = Page::of(&book, book.sheet(&sid(sheet)).unwrap()).unwrap();
            // A figure's words stay on the figure.
            let words = sheet == "half" && matches!(body, Body::Note(_));
            assert!(page.left_out.is_empty() != words && page.marks.is_empty() == words, "{name}: the page {sheet}");
            assert!(!svg(&page).contains("NaN") && pdf(&page).starts_with(b"%PDF"), "{name}");
        }
    }
}

/// A drawing file has lines, areas and words. What else a thing is, by itself or in a view, is named, and is no line there.
#[test]
fn a_drawing_file_names_the_look_it_leaves_out() {
    for (name, pen, body) in kinds() {
        let look = match name {
            "paper" => Some("paper's grain and torn edge"),
            "dots" => Some("a print's dots"),
            "tube" | "lamps" | "sign" => Some("a light"),
            "cut" | "score" | "relief" => Some("a laser's job"),
            _ => None,
        };
        let book = book(pen, &body);
        let words = matches!(body, Body::Note(_));
        for sheet in ["figure", "own", "half"].into_iter().filter(|s| !words || *s != "half") {
            let file = dxf(&book, book.sheet(&sid(sheet)).unwrap()).unwrap();
            let told: Vec<_> = file.lost.iter().map(|l| l.1).filter(|l| !l.starts_with("a colour")).collect();
            assert_eq!(told.len(), usize::from(look.is_some()), "{name} on {sheet}: {told:?}");
            assert!(look.is_none_or(|look| told[0].starts_with(look)), "{name} on {sheet}: {told:?}");
            let text = String::from_utf8(file.bytes).unwrap();
            assert!(!text.contains("\nLINE\r\n") && !text.contains("\nLINE\n"), "{name} on {sheet}: a stray line");
        }
    }
}

/// Through a view of a part, a pattern ends at the part's edge, whatever lies under it.
#[test]
fn a_pattern_over_an_engraving_stays_in_its_view() {
    let mut book = book(Burn::Engrave.pen(Size::MEDIUM), &area(Fill::Pattern(Pattern::Solid)));
    let part = Rect { min: Point2::ORIGIN, max: p(50.0, 40.0) };
    let over = Edit::Add {
        sheet: sid("figure"),
        id: ItemId("over".into()),
        pen: Pen::default(),
        layer: None,
        body: area(Fill::Pattern(Pattern::Lines0)),
    };
    let mut view = View::whole(sid("figure"), 1.0);
    view.within = Some(part);
    let page = Edit::AddSheet { id: sid("part"), name: "part".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE };
    let size = Edit::StyleSheet {
        sheet: sid("part"),
        paper: None,
        veil: 0.0,
        edge: ludwig_book::model::Edge::Cut,
        rect: Some(Rect { min: Point2::ORIGIN, max: p(210.0, 297.0) }),
    };
    let on = Edit::Add {
        sheet: sid("part"),
        id: ItemId("w".into()),
        pen: Pen::default(),
        layer: None,
        body: Body::View(view),
    };
    commit(&mut book, &mut History::default(), vec![over, page, size, on], Stamp { nonce: 3, at_ms: 3 }).unwrap();
    let text = String::from_utf8(dxf(&book, book.sheet(&sid("part")).unwrap()).unwrap().bytes).unwrap();
    let lines: Vec<_> = crate::dxf::records(&text).into_iter().filter(|r| r.0 == "LINE").collect();
    assert!(!lines.is_empty());
    for line in &lines {
        for x in [10, 11] {
            assert!(crate::dxf::real(line, x) <= 50.0 + 1e-6, "{line:?}");
        }
    }
}

#[test]
fn every_kind_is_half_as_large_in_a_view_at_half_its_size() {
    for (name, pen, body) in kinds().into_iter().filter(|k| !matches!(k.2, Body::Note(_))) {
        let book = book(pen, &body);
        let (own, half) = (seen(&book, "own"), seen(&book, "half"));
        let (a, b) = (own.max - own.min, half.max - half.min);
        assert!((a * 0.5 - b).length() < 0.02 * a.length(), "{name}: {a:?} {b:?}");
    }
}

#[test]
fn every_kind_turned_over_and_back_is_itself() {
    for (name, pen, body) in kinds() {
        let mut book = book(pen, &body);
        let was = seen(&book, "own");
        let turn = Place { a: -1.0, b: 0.0, t: Vec2::new(100.0, 80.0) };
        let edit = Edit::Place { sheet: sid("own"), id: ItemId("b".into()), place: turn };
        commit(&mut book, &mut History::default(), vec![edit], Stamp { nonce: 2, at_ms: 2 }).unwrap();
        let now = seen(&book, "own");
        let middle = |b: &Bounds| b.min.midpoint(b.max);
        let there = middle(&now) + (middle(&was) - Point2::ORIGIN);
        assert!((there - p(100.0, 80.0)).length() < 2.0, "{name}: {was:?} {now:?}");
    }
}
