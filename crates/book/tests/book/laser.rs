//! A sheet for a laser (PLAN A6): a layer for each job in the machine's order, cuts moved by half the beam, a hole before the
//! part it is in, all at the size drawn.

use crate::dxf::{all, p, path, real, records, sid, whole};
use ludwig_book::burn::Burn;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::laser::{BEAM, laser};
use ludwig_book::model::{Anchor, Body, Book, Fill, Hatch, ItemId, Note, Path, Place, Rect, SheetId, SheetKind, View};
use ludwig_book::pen::{Pen, Size};
use ludwig_book::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{Path as Laid, Span};

fn boxed(x: f64, y: f64, w: f64, h: f64) -> Body {
    let corners = [p(x + w, y), p(x + w, y + h), p(x, y + h), p(x, y)];
    path(p(x, y), &corners.map(|to| Span::Line { to }))
}

fn round(x: f64, y: f64, r: f64) -> Body {
    let c = Circle::new(p(x, y), r, Tol::RESOLUTION).unwrap();
    Body::Path(Path::new(Laid::from_circle(c, Tol::RESOLUTION).unwrap(), 1.0))
}

fn add(sheet: &SheetId, id: &str, burn: Option<Burn>, body: Body) -> Edit {
    let pen = burn.map_or(Pen::default(), |b| b.pen(Size::default()));
    Edit::Add { sheet: sheet.clone(), id: ItemId(id.into()), pen, layer: None, body }
}

/// A page and a figure, with `things` on the figure.
fn book(things: Vec<(&str, Option<Burn>, Body)>, view: Option<View>) -> Book {
    let mut book = Book::new("Box");
    let (page, plate) = (sid("page"), sid("plate"));
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let mut edits = vec![
        Edit::AddSheet { id: page.clone(), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::AddSheet { id: plate.clone(), name: "Plate".into(), kind: SheetKind::Paper, anchor: plan },
    ];
    edits.extend(things.into_iter().map(|(id, burn, body)| add(&plate, id, burn, body)));
    edits.extend(view.map(|v| add(&page, "view", None, Body::View(v))));
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
    book
}

fn view(scale: f64, within: Option<Rect>) -> View {
    View { of: sid("plate"), scale, without: vec![], within, copy: false, mirrored: false, fit: Default::default() }
}

type Drawn = (String, String, [f64; 2]);

/// What is drawn, in the file's order: the layer, the kind and how far it reaches along x.
fn drawn(book: &Book, sheet: &str, beam: f64) -> (Vec<Drawn>, Vec<(String, &'static str)>) {
    let file = laser(book, book.sheet(&sid(sheet)).unwrap(), beam).unwrap();
    let text: String = file.bytes.iter().map(|b| char::from(*b)).collect();
    whole(&text);
    let records = records(&text);
    let from = records.iter().position(|r| r.0 == "SECTION" && all(r, 2) == ["ENTITIES"]).unwrap();
    let mut out = Vec::new();
    for r in records[from + 1..].iter().take_while(|r| r.0 != "ENDSEC") {
        // The window every file has on its empty page.
        if all(r, 67) == ["1"] {
            continue;
        }
        let mut xs: Vec<f64> = [10, 11].iter().flat_map(|&c| all(r, c)).map(|v| v.parse().unwrap()).collect();
        if r.0 == "CIRCLE" {
            xs = vec![real(r, 10) - real(r, 40), real(r, 10) + real(r, 40)];
        }
        let reach = [xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max)];
        out.push((all(r, 8)[0].to_owned(), r.0.to_owned(), reach));
    }
    (out, file.lost.into_iter().map(|(id, why)| (id.0, why)).collect())
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

#[test]
fn a_part_keeps_its_size_and_its_hole_goes_first() {
    let area = Hatch {
        boundary: vec![p(10.0, 10.0), p(20.0, 10.0), p(20.0, 20.0)],
        holes: Vec::new(),
        spans: Vec::new(),
        scale: 1.0,
        fill: Fill::Pattern(Pattern::Solid),
    };
    let book = book(
        vec![
            ("plate", Some(Burn::Cut), boxed(0.0, 0.0, 100.0, 60.0)),
            ("fold", Some(Burn::Score), path(p(50.0, 0.0), &[Span::Line { to: p(50.0, 60.0) }])),
            ("hole", Some(Burn::Cut), round(75.0, 30.0, 10.0)),
            ("mark", Some(Burn::Engrave), Body::Hatch(area)),
            ("axis", None, path(p(0.0, 30.0), &[Span::Line { to: p(100.0, 30.0) }])),
        ],
        None,
    );
    let (all, lost) = drawn(&book, "plate", 0.4);
    assert!(lost.is_empty(), "{lost:?}");
    let layers: Vec<&str> = all.iter().map(|(l, ..)| l.as_str()).collect();
    assert_eq!(layers, ["Engrave", "Score", "Cut", "Cut"], "{all:?}");
    assert!(all[2].1 == "CIRCLE" && near(all[2].2, [65.2, 84.8]), "the hole by half the beam in: {:?}", all[2]);
    // The corner is an arc about the corner drawn, so the outline's own points end where the plate's sides do, half a beam out.
    assert!(near(all[3].2, [-0.2, 100.2]), "the outline by half the beam out: {:?}", all[3]);
}

#[test]
fn a_part_in_a_hole_is_a_part_again_whichever_way_it_runs() {
    let ring = |r: f64| round(0.0, 0.0, r);
    let back = [p(-5.0, 5.0), p(5.0, 5.0), p(5.0, -5.0), p(-5.0, -5.0)];
    let turned = path(p(-5.0, -5.0), &back.map(|to| Span::Line { to }));
    let cut = Some(Burn::Cut);
    let book = book(vec![("a", cut, ring(40.0)), ("c", cut, turned), ("b", cut, ring(20.0))], None);
    let (all, _) = drawn(&book, "plate", 1.0);
    let reach: Vec<_> = all.iter().map(|(.., r)| *r).collect();
    assert!(near(reach[0], [-5.5, 5.5]) && near(reach[1], [-19.5, 19.5]) && near(reach[2], [-40.5, 40.5]), "{reach:?}");
}

#[test]
fn what_cannot_be_as_drawn_is_told() {
    let cut = Some(Burn::Cut);
    let slit = || path(p(0.0, 0.0), &[Span::Line { to: p(30.0, 0.0) }]);
    let back = path(p(30.0, 0.0), &[Span::Line { to: p(0.0, 0.0) }]);
    let book = book(
        vec![
            ("slit", cut, slit()),
            ("twice", cut, back),
            ("scored", Some(Burn::Score), slit()),
            ("plate", cut, boxed(50.0, 0.0, 40.0, 40.0)),
            ("pin", cut, round(70.0, 20.0, 0.05)),
        ],
        None,
    );
    let (all, lost) = drawn(&book, "plate", BEAM);
    assert_eq!(all.len(), 4, "a line is burnt once for each job: {all:?}");
    let of = |id: &str| lost.iter().find(|(i, _)| i == id).map_or("", |(_, why)| why);
    assert!(of("twice").contains("burnt once") && of("slit").contains("runs on its line"), "{lost:?}");
    assert!(of("pin").contains("no wider than the beam") && of("plate").is_empty(), "{lost:?}");
    assert!(near(all[1].2, [69.95, 70.05]), "and is cut as it is: {all:?}");
}

#[test]
fn a_page_is_burnt_at_the_paper_s_size() {
    let things = || vec![("plate", Some(Burn::Cut), boxed(0.0, 0.0, 100.0, 60.0))];
    let width = |book: &Book| {
        let (all, lost) = drawn(book, "page", 0.0);
        (all[0].2[1] - all[0].2[0], lost)
    };
    let (w, lost) = width(&book(things(), Some(view(2.0, None))));
    assert!((w - 50.0).abs() < 1e-6 && lost.is_empty(), "{w}");
    let part = Rect { min: Point2::ORIGIN, max: p(10.0, 10.0) };
    let (w, lost) = width(&book(things(), Some(view(2.0, Some(part)))));
    assert!((w - 50.0).abs() < 1e-6 && lost.len() == 1 && lost[0].1.contains("is whole"), "{w} {lost:?}");
}

#[test]
fn a_moved_label_is_its_letters() {
    let label = Body::Note(Note::label("LT".into(), p(0.0, 0.0), 10.0));
    let mut book = book(vec![("name", Some(Burn::Score), label)], None);
    let there = Place { a: 1.0, b: 0.0, t: Vec2::new(500.0, 0.0) };
    let moved = Edit::Place { sheet: sid("plate"), id: ItemId("name".into()), place: there };
    commit(&mut book, &mut History::default(), vec![moved], Stamp { nonce: 2, at_ms: 2 }).unwrap();
    let (all, _) = drawn(&book, "plate", BEAM);
    assert!(all.len() >= 2 && all.iter().all(|(l, kind, r)| l == "Score" && kind != "TEXT" && r[0] > 499.0), "{all:?}");
}

#[test]
fn nothing_to_burn_or_no_beam_is_refused() {
    let plain = book(vec![("axis", None, boxed(0.0, 0.0, 9.0, 9.0))], None);
    let sheet = plain.sheet(&sid("plate")).unwrap();
    assert!(laser(&plain, sheet, BEAM).unwrap_err().contains("nothing on this sheet"));
    for beam in [-0.1, 6.0, f64::NAN] {
        assert!(laser(&plain, sheet, beam).unwrap_err().contains("0 to 5 mm"), "{beam}");
    }
}

#[test]
fn the_same_outline_begun_at_another_corner_is_cut_once() {
    let cut = Some(Burn::Cut);
    let begun =
        path(p(40.0, 0.0), &[p(40.0, 40.0), p(0.0, 40.0), p(0.0, 0.0), p(40.0, 0.0)].map(|to| Span::Line { to }));
    let book = book(vec![("a", cut, boxed(0.0, 0.0, 40.0, 40.0)), ("b", cut, begun)], None);
    let (all, lost) = drawn(&book, "plate", 0.4);
    assert_eq!(all.len(), 1, "{all:?}");
    assert!(near(all[0].2, [-0.2, 40.2]) && lost.len() == 1 && lost[0].1.contains("burnt once"), "{all:?} {lost:?}");
}

#[test]
fn an_ellipse_keeps_its_size() {
    let way = Way::Ellipse { center: p(0.0, 0.0), long: Vec2::new(30.0, 0.0), ratio: 0.5, ccw: true };
    let halves = [p(-30.0, 0.0), p(30.0, 0.0)].map(|to| Span::Free { way, to });
    let book = book(vec![("oval", Some(Burn::Cut), path(p(30.0, 0.0), &halves))], None);
    let (all, lost) = drawn(&book, "plate", 0.4);
    assert!(lost.is_empty() && all.len() == 1, "{all:?} {lost:?}");
    assert!((all[0].2[1] - 30.2).abs() < 0.01 && (all[0].2[0] + 30.2).abs() < 0.01, "{all:?}");
}
