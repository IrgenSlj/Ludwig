//! Print looks (P1): a page prints in black, in grey or as drawn, but for the layers and kinds its look names. The
//! drawing keeps its colours.

use ludwig_book::cache::Cache;
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, merge, undo};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::inspect::Changes;
use ludwig_book::layer::{Kind, LayerDef, LayerId, Own};
use ludwig_book::model::{
    Anchor, Body, Book, Edge, Fill, Hatch, ItemId, Path, Pen, Place, Rect, SheetId, SheetKind, View,
};
use ludwig_book::page::Page;
use ludwig_book::pen::{Colour, Outline};
use ludwig_book::prints::{Base, But, Of, PrintDef, PrintId};
use ludwig_book::reach::Reach;
use ludwig_book::title::Title;
use ludwig_book::{Point2, dxf};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

pub const RED: u32 = 0xc0_2020;
pub const YELLOW: u32 = 0xff_ff00;

pub fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}
pub fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}
pub fn lid(id: &str) -> LayerId {
    LayerId(id.into())
}
pub fn pid(id: &str) -> PrintId {
    PrintId(id.into())
}
pub fn on(of: Of, colour: Option<u32>) -> But {
    But { of, colour: colour.map(Colour) }
}
pub fn look(base: Base, but: Vec<But>) -> PrintDef {
    PrintDef { name: "Look".into(), base, but }
}

/// Lines on the plan, a page with a view of them: `walls` on a red layer of its kind, `fire` on a layer with no kind,
/// `glass` on a yellow layer of windows, and `stray`, red by itself, on none.
fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Prints"), History::default());
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let mut edits = vec![
        sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) }),
        sheet("page", Anchor::PAGE),
        Edit::StyleSheet {
            sheet: sid("page"),
            paper: None,
            rect: Some(Rect { min: Point2::ORIGIN, max: Point2::new(297.0, 210.0) }),
            edge: Edge::Cut,
            veil: 0.5,
        },
    ];
    let layers = [("walls", Some(Kind::Wall), RED), ("fire", None, RED), ("glass", Some(Kind::Window), YELLOW)];
    for (name, kind, colour) in layers {
        let def = LayerDef { kind, colour: Some(Colour(colour)), ..LayerDef::new(name.into()) };
        edits.push(Edit::AddLayer { id: lid(name), def });
    }
    for (i, id) in ["walls", "fire", "glass", "stray"].into_iter().enumerate() {
        let (y, tol) = (500.0 * i as f64, Tol::RESOLUTION);
        let path = path::Path::new(Point2::new(0.0, y), &[Span::Line { to: Point2::new(1000.0, y) }], tol).unwrap();
        let pen = Pen { colour: (id == "stray").then_some(Colour(RED)), ..Pen::default() };
        let (layer, body) = (None, Body::Path(Path::new(path, 1.0)));
        edits.push(Edit::Add { sheet: sid("plan"), id: ItemId(id.into()), pen, layer, body });
        if id != "stray" {
            let layer = Some(lid(id));
            edits.push(Edit::Lay { sheet: sid("plan"), id: ItemId(id.into()), layer, own: Own::default() });
        }
    }
    let view = Body::View(View {
        of: sid("plan"),
        scale: 50.0,
        without: vec![],
        within: None,
        copy: false,
        mirrored: false,
        fit: Default::default(),
    });
    edits.push(Edit::Add {
        sheet: sid("page"),
        id: ItemId("view".into()),
        pen: Pen::default(),
        layer: None,
        body: view,
    });
    edits.push(Edit::Place {
        sheet: sid("page"),
        id: ItemId("view".into()),
        place: Place::translate(ludwig_book::Vec2::new(100.0, 100.0)),
    });
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

pub fn printed(def: PrintDef) -> (Book, History) {
    let (mut book, mut h) = scene();
    let print_in = Edit::PrintIn { sheet: sid("page"), print: Some(pid("p")) };
    commit(&mut book, &mut h, vec![Edit::AddPrint { id: pid("p"), def }, print_in], st(2)).unwrap();
    (book, h)
}

/// The colours the four lines have on the page's files.
fn colours(book: &Book) -> Vec<u32> {
    let page = Page::of(book, book.sheet(&sid("page")).unwrap()).unwrap();
    page.marks.iter().map(|m| m.colour.0 >> 8).collect()
}

/// And on the screen.
fn on_screen(book: &Book, cache: &mut Cache, sheet: &str, item: &str) -> Vec<u32> {
    let s = book.sheet(&sid(sheet)).unwrap();
    let parts = &cache.get(book, &sid(sheet), s.item(&ItemId(item.into())).unwrap()).parts;
    parts.iter().map(|p| p.colour.0 >> 8).collect()
}

#[test]
fn a_page_prints_in_black_in_grey_or_as_drawn() {
    assert_eq!(colours(&scene().0), [RED, RED, YELLOW, RED], "a page with no look prints as drawn");
    assert_eq!(colours(&printed(look(Base::Drawn, vec![])).0), [RED, RED, YELLOW, RED]);
    // A stray line of a colour of its own prints black too.
    assert_eq!(colours(&printed(look(Base::Black, vec![])).0), [0; 4]);
    // (299 · 192 + 587 · 32 + 114 · 32) / 1000 = 79.8; yellow, 226, is too light for a line.
    let (red, light) = (0x50_5050, 0xa0_a0a0);
    assert_eq!(colours(&printed(look(Base::Grey, vec![])).0), [red, red, light, red]);
}

/// The owner's examples: a black page with fire lines red and glass cyan.
#[test]
fn a_layer_beats_its_kind_and_a_kind_beats_the_base() {
    let but = vec![
        on(Of::Kind(Kind::Wall), Some(0x11_1111)),
        on(Of::Layer(lid("walls")), Some(0x22_2222)),
        on(Of::Layer(lid("fire")), None),
        on(Of::Kind(Kind::Window), Some(0x00_a0c0)),
    ];
    let (mut book, mut h) = printed(look(Base::Black, but.clone()));
    assert_eq!(colours(&book), [0x22_2222, RED, 0x00_a0c0, 0], "whatever the order of the lines");
    let mut other = but;
    other.reverse();
    commit(&mut book, &mut h, vec![Edit::SetPrint { id: pid("p"), def: look(Base::Drawn, other) }], st(3)).unwrap();
    assert_eq!(colours(&book), [0x22_2222, RED, 0x00_a0c0, RED]);
    let def = look(Base::Black, vec![on(Of::Kind(Kind::Wall), Some(0x11_1111))]);
    commit(&mut book, &mut h, vec![Edit::SetPrint { id: pid("p"), def }], st(4)).unwrap();
    assert_eq!(colours(&book), [0x11_1111, 0, 0, 0]);
}

#[test]
fn the_page_on_screen_is_what_prints_and_the_drawing_keeps_its_colours() {
    let (mut book, mut h) = scene();
    let mut cache = Cache::default();
    let drawn = vec![RED, RED, YELLOW, RED];
    assert_eq!(on_screen(&book, &mut cache, "page", "view"), drawn);
    // Two looks of one step have the same version and nonce, and still tell apart.
    let add = |id: &str, base| Edit::AddPrint { id: pid(id), def: look(base, vec![]) };
    let print_in = |id: &str| Edit::PrintIn { sheet: sid("page"), print: Some(pid(id)) };
    commit(&mut book, &mut h, vec![add("p", Base::Black), add("q", Base::Drawn), print_in("p")], st(2)).unwrap();
    assert_eq!(on_screen(&book, &mut cache, "page", "view"), [0; 4]);
    commit(&mut book, &mut h, vec![print_in("q")], st(3)).unwrap();
    assert_eq!(on_screen(&book, &mut cache, "page", "view"), drawn);
    commit(&mut book, &mut h, vec![Edit::SetPrint { id: pid("q"), def: look(Base::Black, vec![]) }], st(4)).unwrap();
    assert_eq!(on_screen(&book, &mut cache, "page", "view"), [0; 4], "a changed look shows at once");
    assert_eq!(on_screen(&book, &mut cache, "plan", "walls"), [RED]);
    undo(&mut book, &mut h, st(5));
    undo(&mut book, &mut h, st(6));
    undo(&mut book, &mut h, st(7));
    assert_eq!(on_screen(&book, &mut cache, "page", "view"), drawn);
}

/// A hatch lies on the page as an area as light as it was drawn, its edge a line; the title block prints as the rest.
#[test]
fn areas_edges_and_the_title_block_print_in_the_look() {
    let (mut book, mut h) = printed(look(Base::Grey, vec![]));
    let ring = [(10.0, 10.0), (20.0, 10.0), (20.0, 20.0)].map(|(x, y)| Point2::new(x, y)).to_vec();
    let pen = Pen { colour: Some(Colour(YELLOW)), outline: Outline::Ink(Some(Colour(YELLOW))), ..Pen::default() };
    let body = Body::Hatch(Hatch {
        fill: Fill::Pattern(Pattern::Solid),
        boundary: ring,
        holes: vec![],
        spans: vec![],
        scale: 1.0,
    });
    let edits = vec![
        Edit::Add { sheet: sid("page"), id: ItemId("area".into()), pen, layer: None, body },
        Edit::TitleSheet { sheet: sid("page"), title: Some(Title::default()) },
    ];
    commit(&mut book, &mut h, edits, st(3)).unwrap();
    let area = on_screen(&book, &mut Cache::default(), "page", "area");
    assert_eq!((area[0], *area.last().unwrap()), (0xe2_e2e2, 0xa0_a0a0));
    commit(&mut book, &mut h, vec![Edit::SetPrint { id: pid("p"), def: look(Base::Black, vec![]) }], st(4)).unwrap();
    assert!(colours(&book).iter().all(|c| *c == 0));
}

#[test]
fn a_look_is_refused_where_it_cannot_be() {
    let (mut book, mut h) = printed(look(Base::Black, vec![]));
    let mut refused = |edit: Edit| commit(&mut book, &mut h, vec![edit], st(9)).unwrap_err();
    let set = |def| Edit::SetPrint { id: pid("p"), def };
    let twice = vec![on(Of::Kind(Kind::Wall), None), on(Of::Kind(Kind::Wall), Some(RED))];
    assert!(matches!(refused(set(look(Base::Black, twice))), EditError::Invalid(_)));
    assert!(matches!(refused(set(PrintDef { name: " ".into(), ..look(Base::Black, vec![]) })), EditError::Invalid(_)));
    let gone = on(Of::Layer(lid("none")), None);
    assert_eq!(refused(set(look(Base::Black, vec![gone]))), EditError::NoLayer(lid("none")));
    assert_eq!(refused(Edit::PrintIn { sheet: sid("page"), print: Some(pid("x")) }), EditError::NoPrint(pid("x")));
    assert!(matches!(refused(Edit::PrintIn { sheet: sid("plan"), print: Some(pid("p")) }), EditError::Invalid(_)));
    assert!(matches!(refused(Edit::DeletePrint { id: pid("p") }), EditError::Invalid(_)), "a page prints in it");
    let edits = vec![Edit::PrintIn { sheet: sid("page"), print: None }, Edit::DeletePrint { id: pid("p") }];
    commit(&mut book, &mut h, edits, st(10)).unwrap();
    assert_eq!((book.live_prints().count(), colours(&book)[0]), (0, RED));
}

/// A look keeps the line of a layer that is gone, and its page says what it did.
#[test]
fn a_look_outlives_a_layer_it_names() {
    let but = vec![on(Of::Layer(lid("fire")), None), on(Of::Layer(lid("walls")), None)];
    let (mut book, mut h) = printed(look(Base::Black, but.clone()));
    commit(&mut book, &mut h, vec![Edit::DeleteLayer { id: lid("fire") }], st(3)).unwrap();
    assert_eq!(colours(&book), [RED, 0, 0, 0]);
    let def = PrintDef { name: "Fire".into(), ..look(Base::Grey, but) };
    commit(&mut book, &mut h, vec![Edit::SetPrint { id: pid("p"), def }], st(4)).unwrap();
}

#[test]
fn looks_are_kept_merged_and_told() {
    let (plain, _) = scene();
    assert!(
        !plain.to_json().contains("print\"") && !plain.to_json().contains("prints"),
        "a book without one as before"
    );
    let but = vec![on(Of::Layer(lid("fire")), Some(RED)), on(Of::Kind(Kind::Window), None)];
    let (book, mut h) = printed(look(Base::Black, but));
    let text = book.to_json();
    assert!(text.contains(r##""but":[{"layer":"fire","colour":"#c02020"},{"kind":"window"}]"##));
    assert_eq!(Book::from_json(&text).unwrap(), book);

    let mut other = plain.clone();
    assert!(merge(&mut other, &book) > 0);
    assert_eq!(other, book);

    let mut after = book.clone();
    commit(&mut after, &mut h, vec![Edit::SetPrint { id: pid("p"), def: look(Base::Grey, vec![]) }], st(3)).unwrap();
    assert_eq!(Reach::between(&book, &after, &sid("plan")).sheets, [sid("page")]);
    assert_eq!(Changes::between(&book, &after, "plan").prints, ["Look"]);
    let before = after.clone();
    let but = vec![on(Of::Kind(Kind::Wall), None)];
    commit(&mut after, &mut h, vec![Edit::SetPrint { id: pid("p"), def: look(Base::Grey, but.clone()) }], st(4))
        .unwrap();
    assert_eq!(Reach::between(&before, &after, &sid("plan")).sheets, [sid("page")], "a line of it alone");
    let named = PrintDef { name: "Other".into(), ..look(Base::Grey, but) };
    let before = after.clone();
    commit(&mut after, &mut h, vec![Edit::SetPrint { id: pid("p"), def: named }], st(5)).unwrap();
    assert!(Reach::between(&before, &after, &sid("plan")).is_empty(), "a name alone changes no page");
}

/// The file has its layers' own colours; it says so.
#[test]
fn a_page_in_dxf_says_that_it_keeps_the_colours_drawn() {
    let page = |book: &Book| dxf::dxf(book, book.sheet(&sid("page")).unwrap()).unwrap();
    let told = |d: &dxf::Dxf| d.lost.iter().any(|(_, what)| what.contains("print look"));
    let (plain, black) = (page(&scene().0), page(&printed(look(Base::Black, vec![])).0));
    assert_eq!((told(&plain), told(&black)), (false, true));
    assert_eq!(plain.bytes, black.bytes);
    assert!(!told(&page(&printed(look(Base::Drawn, vec![])).0)), "as drawn is what the file has");
}
