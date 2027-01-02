//! The legend of a print look (P3): a sample and a name for each layer on the page that prints otherwise, in what it prints
//! in; the layers told apart by colour alone that print the same; and the looks to start from.

use crate::prints::{RED, YELLOW, lid, look, on, pid, printed, sid, st};
use ludwig_book::beside;
use ludwig_book::dxf::dxf;
use ludwig_book::edit::{Edit, History, commit};
use ludwig_book::layer::{Kind, LayerDef, Own};
use ludwig_book::legend::{alike, items};
use ludwig_book::model::{Body, Book, Edge, Fill, Hatch, Item, ItemId, Pen, Rect};
use ludwig_book::page::{Ink, Page};
use ludwig_book::pen::{Colour, Dash};
use ludwig_book::prints::{Base, Of, PrintDef};
use ludwig_book::title::Title;
use ludwig_book::{Point2, hatch, starts};

fn change(book: &mut Book, edits: Vec<Edit>) {
    commit(book, &mut History::default(), edits, st(9)).unwrap();
}

fn legend(on: bool) -> Edit {
    Edit::LegendSheet { sheet: sid("page"), legend: on }
}

fn strip(book: &Book) -> Vec<Item> {
    items(book, book.sheet(&sid("page")).unwrap())
}

fn names(book: &Book) -> Vec<String> {
    let name = |i: Item| if let Body::Note(n) = i.body { Some(n.text) } else { None };
    strip(book).into_iter().filter_map(name).collect()
}

/// The colours of the page's lines `width` mm wide.
fn inks(book: &Book, width: f64) -> Vec<u32> {
    let page = Page::of(book, book.sheet(&sid("page")).unwrap()).unwrap();
    let wide = |i: &Ink| matches!(i, Ink::Stroke { width: w, .. } if (w - width).abs() < 0.02);
    page.marks.iter().filter(|m| wide(&m.ink)).map(|m| m.colour.0 >> 8).collect()
}

/// Fire red and glass as drawn on a black page; walls have a line that says black, which explains nothing.
fn scene() -> Book {
    let but = vec![
        on(Of::Layer(lid("fire")), Some(0xc8_2020)),
        on(Of::Kind(Kind::Window), None),
        on(Of::Layer(lid("walls")), Some(0)),
    ];
    let (mut book, _) = printed(look(Base::Black, but));
    let heavy = LayerDef { colour: Some(Colour(RED)), weight: 70, dash: Dash::Dashed, ..LayerDef::new("fire".into()) };
    change(&mut book, vec![Edit::SetLayer { id: lid("fire"), def: heavy }]);
    book
}

#[test]
fn a_legend_names_what_prints_otherwise_and_shows_it_as_it_prints() {
    let mut book = scene();
    assert!(strip(&book).is_empty(), "only where it is asked for");
    change(&mut book, vec![legend(true)]);
    assert_eq!(names(&book), ["fire", "glass"], "in the project's order, and not what prints as the rest does");
    // The line of the drawing and its sample have one weight and one colour.
    assert_eq!(inks(&book, 0.7), [0xc8_2020; 2]);
    assert_eq!(inks(&book, 0.25).iter().filter(|c| **c == YELLOW).count(), 2);
    // It follows: a layer renamed, one no view shows any more, the look changed, the page as drawn.
    change(&mut book, vec![Edit::SetLayer { id: lid("fire"), def: LayerDef::new("Escape".into()) }]);
    assert_eq!(names(&book), ["Escape", "glass"]);
    let leave = |without| Edit::LeaveOut { sheet: sid("page"), id: ItemId("view".into()), without };
    change(&mut book, vec![leave(vec![lid("glass")])]);
    assert_eq!(names(&book), ["Escape"]);
    // The part shown has the walls alone.
    let within =
        |r: [f64; 4]| Edit::ShowWithin { sheet: sid("page"), id: ItemId("view".into()), within: Some(Rect::from(r)) };
    change(&mut book, vec![leave(vec![]), within([0.0, -100.0, 1000.0, 100.0])]);
    assert!(strip(&book).is_empty(), "{:?}", names(&book));
    change(&mut book, vec![within([0.0, 900.0, 1000.0, 1100.0])]);
    assert_eq!(names(&book), ["glass"]);
    // What lies on the page itself counts, but not on a layer that hides it.
    let line = book.sheet(&sid("plan")).unwrap().item(&ItemId("fire".into())).unwrap().body.clone();
    let mine = ItemId("mine".into());
    let add = Edit::Add { sheet: sid("page"), id: mine, pen: Pen::default(), layer: Some(lid("fire")), body: line };
    change(&mut book, vec![add]);
    assert_eq!(names(&book), ["Escape", "glass"]);
    change(
        &mut book,
        vec![Edit::SetLayer { id: lid("fire"), def: LayerDef { hidden: true, ..LayerDef::new("Escape".into()) } }],
    );
    assert_eq!(names(&book), ["glass"]);
    change(&mut book, vec![Edit::PrintIn { sheet: sid("page"), print: None }]);
    assert!(strip(&book).is_empty());
}

#[test]
fn a_legend_stands_over_the_title_block_and_fits_the_paper() {
    let mut book = scene();
    change(&mut book, vec![legend(true)]);
    let ys = |items: &[Item], of: &str| -> Vec<f64> {
        let points = |i: &Item| match &i.body {
            Body::Path(p) => std::iter::once(p.path.start()).chain(p.path.spans().map(|s| s.to())).collect(),
            Body::Note(n) => n.corners().to_vec(),
            _ => vec![],
        };
        items.iter().filter(|i| i.meta.id.starts_with(of)).flat_map(points).map(|p: Point2| p.y).collect()
    };
    let (low, high) =
        (|v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min), |v: &[f64]| v.iter().copied().fold(0.0, f64::max));
    assert_eq!(low(&ys(&strip(&book), "legend")), 10.0);
    change(&mut book, vec![Edit::TitleSheet { sheet: sid("page"), title: Some(Title::default()) }]);
    let all = beside::items(&book, book.sheet(&sid("page")).unwrap());
    assert!(low(&ys(&all, "legend")) > high(&ys(&all, "title")), "over the strip, not on it");
    // On paper as small as a card it is smaller; with no room at all it is gone.
    change(&mut book, vec![Edit::TitleSheet { sheet: sid("page"), title: None }]);
    for (width, height, there) in [(60.0, 40.0, true), (400.0, 30.0, true), (15.0, 15.0, false)] {
        let rect = Some(Rect::from([0.0, 0.0, width, height]));
        change(&mut book, vec![Edit::StyleSheet { sheet: sid("page"), paper: None, veil: 0.5, edge: Edge::Cut, rect }]);
        let all = ys(&strip(&book), "legend");
        assert_eq!(!all.is_empty(), there, "{width} x {height}");
        assert!(all.iter().all(|y| (9.999..=height - 9.999).contains(y)), "{width} x {height}: {all:?}");
    }
    let why = commit(
        &mut book,
        &mut History::default(),
        vec![Edit::LegendSheet { sheet: sid("plan"), legend: true }],
        st(10),
    );
    assert!(why.is_err(), "a figure has none");
}

/// An area is shown by a box filled as it is, and what has no size of its own keeps the drawing's file and text.
#[test]
fn an_area_is_shown_by_its_own_hatch_in_every_file() {
    let mut book = scene();
    let boundary =
        [(0.0, 2000.0), (900.0, 2000.0), (900.0, 2600.0), (0.0, 2600.0)].map(|(x, y)| Point2::new(x, y)).to_vec();
    let fill = Fill::Pattern(hatch::Pattern::ALL[0]);
    let body = Body::Hatch(Hatch { fill, boundary, holes: vec![], spans: vec![], scale: 10.0 });
    let id = ItemId("green".into());
    let def = LayerDef { colour: Some(Colour(0x30_9030)), ..LayerDef::new("Garden".into()) };
    let mut green = look(Base::Black, vec![on(Of::Layer(lid("garden")), None)]);
    green.name = "Green".into();
    change(
        &mut book,
        vec![
            Edit::AddLayer { id: lid("garden"), def },
            Edit::Add { sheet: sid("plan"), id: id.clone(), pen: Pen::default(), layer: None, body },
            Edit::Lay { sheet: sid("plan"), id, layer: Some(lid("garden")), own: Own::default() },
            Edit::SetPrint { id: pid("p"), def: green },
            legend(true),
        ],
    );
    assert_eq!(names(&book), ["Garden"]);
    let boxes: Vec<Hatch> =
        strip(&book).into_iter().filter_map(|i| if let Body::Hatch(h) = i.body { Some(h) } else { None }).collect();
    let [area] = &boxes[..] else { panic!("one sample: {boxes:?}") };
    let (a, c) = (area.boundary[0], area.boundary[2]);
    assert!((c.x - a.x - 12.0).abs() < 1e-9 && (c.y - a.y - 4.0).abs() < 1e-9, "{area:?}");
    let page = Page::of(&book, book.sheet(&sid("page")).unwrap()).unwrap();
    assert!(page.left_out.is_empty(), "{:?}", page.left_out);
    let file = String::from_utf8(dxf(&book, book.sheet(&sid("page")).unwrap()).unwrap().bytes).unwrap();
    assert!(file.contains("Garden"));
    let again = Book::from_json(&book.to_json()).unwrap();
    assert_eq!((again.to_json(), strip(&again)), (book.to_json(), strip(&book)));
}

#[test]
fn layers_told_apart_by_colour_alone_are_named_where_they_print_the_same() {
    let (mut book, _) = printed(look(Base::Black, vec![]));
    let said = |book: &Book| alike(book, book.sheet(&sid("page")).unwrap(), book.print_on(&sid("page")).unwrap());
    // Walls and fire are both red as drawn, so only the yellow glass was told from them by its colour.
    assert_eq!(said(&book).unwrap(), "told apart by colour alone, these now print the same: walls, fire and glass");
    let def = LayerDef { kind: Some(Kind::Window), colour: Some(Colour(YELLOW)), ..LayerDef::new("glass".into()) };
    for other in [LayerDef { weight: 13, ..def.clone() }, LayerDef { dash: Dash::Dotted, ..def.clone() }] {
        change(&mut book, vec![Edit::SetLayer { id: lid("glass"), def: other }]);
        assert_eq!(said(&book), None, "another weight or dash tells it apart");
    }
    change(&mut book, vec![Edit::SetLayer { id: lid("glass"), def }]);
    change(
        &mut book,
        vec![Edit::SetPrint { id: pid("p"), def: look(Base::Black, vec![on(Of::Kind(Kind::Window), None)]) }],
    );
    assert_eq!(said(&book), None, "and so does a line of the look");
    change(&mut book, vec![Edit::SetPrint { id: pid("p"), def: look(Base::Drawn, vec![]) }]);
    assert_eq!(said(&book), None);
}

#[test]
fn a_look_to_start_from_is_made_of_the_projects_own_layers() {
    let mut book = Book::new("p");
    let names = [
        "A-WALL-FIRE",
        "Fireplace",
        "Brandschutz",
        "Fluchtweg",
        "Stahlbeton C25",
        "Beton",
        "Holzbau",
        "Neubau",
        "Neustadt",
        "Campfire",
        "Hardwood",
        "Εξωτερική Φύτευση",
        "Boden",
        "Bestandswand",
    ];
    let layer =
        |(i, name): (usize, &&str)| Edit::AddLayer { id: lid(&i.to_string()), def: LayerDef::new((*name).into()) };
    change(&mut book, names.iter().enumerate().map(layer).collect());
    let lines = |name: &str| -> Vec<(&str, u32)> {
        let start = starts::of(&book, name).unwrap();
        let of =
            |of: &Of| if let Of::Layer(id) = of { names[id.0.parse::<usize>().unwrap()] } else { panic!("a layer") };
        start.def.but.iter().map(|b| (of(&b.of), b.colour.unwrap().0)).collect()
    };
    let (red, green) = (0xc8_2020, 0x20_9040);
    assert_eq!(lines("fire"), [("A-WALL-FIRE", red), ("Brandschutz", red), ("Fluchtweg", green)]);
    let permit = [
        ("Stahlbeton C25", 0x30_60c0),
        ("Beton", 0x30_9040),
        ("Holzbau", 0x90_5a2c),
        ("Neubau", 0xc0_3028),
        ("Bestandswand", 0x80_8080),
    ];
    assert_eq!(lines("Permit"), permit);
    assert_eq!(lines("Planting"), [("Εξωτερική Φύτευση", 0x3c_8c3c), ("Boden", 0x90_6030)]);
    assert_eq!(starts::of(&book, "Permit").unwrap().missing, ["taken down", "steel", "masonry"]);
    let grey = starts::of(&book, " grey ").unwrap();
    assert_eq!(grey.def, PrintDef { name: "Grey".into(), base: Base::Grey, manner: None, but: vec![] });
    assert!(grey.missing.is_empty() && starts::of(&book, "Look 1").is_none());
}

/// Words end at a space and at any sign, a long dash or a quote too, and not at a letter with an accent.
#[test]
fn a_layers_name_is_read_word_by_word() {
    let red = |name: &str| {
        let mut book = Book::new("p");
        change(&mut book, vec![Edit::AddLayer { id: lid("l"), def: LayerDef::new(name.into()) }]);
        !starts::of(&book, "fire").unwrap().def.but.is_empty()
    };
    for name in ["Wall–fire", "«fire»", "EG · fire", "fire\u{a0}EI 90", "“fire”", "wall_fire"] {
        assert!(red(name), "{name}");
    }
    for name in ["éfire", "Ωfire", "fireä"] {
        assert!(!red(name), "{name}");
    }
}
