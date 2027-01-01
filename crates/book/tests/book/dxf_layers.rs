//! Layers in a DXF file (R2c): what lies on a layer goes out on it, the file keeps the layer's look, a page's view leaves
//! out in the file what it leaves out on the page, and what goes out comes back the same.

use crate::common::p;
use crate::dxf::{Record, all, path, records, sid, whole};
use ludwig_book::dxf::{Dxf, dxf, read::read};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Anchor, Body, Book, Edge, ItemId, Note, Rect, SheetKind, View};
use ludwig_book::pen::{Colour, Dash, Pen, Size};
use ludwig_plane::path::Span;

const RED: Colour = Colour(0xff_0000);
const BLUE: Colour = Colour(0x00_00ff);

fn def(name: &str, weight: u32) -> LayerDef {
    LayerDef { weight, ..LayerDef::new(name.into()) }
}

fn line(y: f64) -> Body {
    path(p(0.0, y), &[Span::Line { to: p(3000.0, y) }])
}

/// A figure whose items, a line each, lie on the layers named by their places in `layers`, or on none.
fn book(layers: &[LayerDef], items: &[(Option<usize>, Pen)]) -> Book {
    let id = |n: usize| LayerId(format!("l{n}"));
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let mut edits = vec![Edit::AddSheet { id: sid("figure"), name: "Plan".into(), kind: SheetKind::Paper, anchor }];
    // Locked last: nothing is laid on a locked layer.
    let open = |def: &LayerDef| LayerDef { locked: false, ..def.clone() };
    edits.extend(layers.iter().enumerate().map(|(n, def)| Edit::AddLayer { id: id(n), def: open(def) }));
    edits.extend(items.iter().enumerate().map(|(n, &(on, pen))| Edit::Add {
        sheet: sid("figure"),
        id: ItemId(format!("i{n}")),
        pen,
        layer: on.map(id),
        body: line(100.0 * n as f64),
    }));
    edits.extend(layers.iter().enumerate().map(|(n, def)| Edit::SetLayer { id: id(n), def: def.clone() }));
    let mut book = Book::new("Layers");
    edit(&mut book, edits);
    book
}

fn edit(book: &mut Book, edits: Vec<Edit>) {
    commit(book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
}

/// The pen a layer draws a line with.
fn worn(def: &LayerDef) -> Pen {
    def.onto(Pen::default(), true, Default::default())
}

fn written(book: &Book, sheet: &str) -> (Dxf, String) {
    let file = dxf(book, book.sheet(&sid(sheet)).unwrap()).unwrap();
    let text: String = file.bytes.iter().map(|b| char::from(*b)).collect();
    whole(&text);
    (file, text)
}

fn row<'a>(records: &[Record<'a>], name: &str) -> Record<'a> {
    records.iter().find(|r| r.0 == "LAYER" && all(r, 2) == [name]).unwrap_or_else(|| panic!("no layer {name}")).clone()
}

/// What a line says itself: its layer, weight, line type and colour.
fn lines<'a>(records: &[Record<'a>]) -> Vec<[Vec<&'a str>; 4]> {
    records.iter().filter(|r| r.0 == "LWPOLYLINE").map(|r| [8, 370, 6, 62].map(|code| all(r, code))).collect()
}

#[test]
fn a_line_says_only_what_is_its_own_and_its_layer_the_rest() {
    let walls = LayerDef { colour: Some(RED), ..def("Walls", 50) };
    let axes = LayerDef { colour: Some(BLUE), dash: Dash::Dashed, locked: true, ..def("Axes", 18) };
    let unused = def("Unused", 25);
    let own = Pen { colour: Some(BLUE), ..worn(&walls) };
    let items = [(Some(0), worn(&walls)), (Some(0), own), (Some(1), worn(&axes)), (None, Pen::default())];
    let (_, text) = written(&book(&[walls, axes, unused], &items), "figure");
    let records = records(&text);
    let look = |name| [62, 6, 370, 70].map(|code| all(&row(&records, name), code)[0]);
    assert_eq!(look("Walls"), ["1", "CONTINUOUS", "50", "0"]);
    assert_eq!(look("Axes"), ["5", "DASHED", "18", "4"]);
    assert!(!records.iter().any(|r| r.0 == "LAYER" && all(r, 2) == ["Unused"]), "one that holds nothing stays out");
    let got = lines(&records);
    assert_eq!(got[0], [vec!["Walls"], vec![], vec![], vec![]]);
    assert_eq!(got[1], [vec!["Walls"], vec![], vec![], vec!["5"]]);
    assert_eq!(got[2], [vec!["Axes"], vec![], vec![], vec![]]);
    assert_eq!(got[3][0], ["LINES"], "one on no layer goes where it always went");
    assert_eq!((got[3][1].len(), got[3][3].len()), (1, 0));
}

/// Out and in again: the same layers with the same look, and each line on its own.
#[test]
fn layers_come_back_as_they_went_out() {
    let layers = [
        LayerDef { colour: Some(RED), ..def("Walls", 50) },
        LayerDef { colour: Some(BLUE), dash: Dash::Dashed, locked: true, ..def("Axes", 18) },
        def("0", 35),
    ];
    let thick = Pen { size: Size::LADDER[Size::LADDER.len() - 1], colour: None, ..worn(&layers[0]) };
    let items =
        [(Some(0), worn(&layers[0])), (Some(1), worn(&layers[1])), (Some(2), worn(&layers[2])), (Some(0), thick)];
    let (file, text) = written(&book(&layers, &items), "figure");
    assert_eq!(file.lost, []);
    let back = read(&text, None).unwrap();
    assert_eq!(back.layers, layers);
    assert_eq!(back.asks, [], "every weight is stated");
    assert_eq!(back.items.iter().map(|i| i.layer).collect::<Vec<_>>(), [0, 1, 2, 0]);
    let looks: Vec<_> = back.items.iter().map(|i| (i.weight, i.dash, i.colour)).collect();
    assert_eq!(looks[..3], [(50, Dash::Solid, Some(RED)), (18, Dash::Dashed, Some(BLUE)), (35, Dash::Solid, None)]);
    assert!(looks[3].0 > 50 && looks[3].2.is_none(), "{:?}", looks[3]);
}

/// A sketch's own layers (2.7): in the file they say whose they are, and what lies on them has its own look there as on the sheet.
#[test]
fn a_sketchs_layer_goes_out_under_its_sketchs_name_and_its_marks_keep_their_look() {
    let mut book = book(&[LayerDef { colour: Some(RED), ..def("Shadows", 50) }], &[]);
    let (on, layer) = (sid("sketch"), LayerId("own".into()));
    let (kind, anchor) =
        (SheetKind::Trace, Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) });
    let own = LayerDef { of: Some(on.clone()), ..def("Shadows", 50) };
    let pen = Pen { colour: Some(BLUE), ..Pen::default() };
    let on_it =
        |id: &str, pen, layer| Edit::Add { sheet: sid("sketch"), id: ItemId(id.into()), pen, layer, body: line(0.0) };
    edit(
        &mut book,
        vec![
            Edit::AddSheet { id: on, name: "Court".into(), kind, anchor },
            Edit::AddLayer { id: layer.clone(), def: own },
            on_it("mark", pen, Some(layer)),
            on_it("old", Pen { colour: Some(RED), ..worn(&def("Shadows", 50)) }, Some(LayerId("l0".into()))),
        ],
    );
    let (_, text) = written(&book, "sketch");
    let got = lines(&records(&text));
    assert_eq!((&got[0][0], &got[0][3]), (&vec!["Court Shadows"], &vec!["5"]));
    assert_eq!(
        (&got[1][0], &got[1][3]),
        (&vec!["Shadows"], &vec![]),
        "on a layer of the project it has that one's look"
    );
}

/// A dash with lengths of its own (V240) has a line type of its own, on a layer and on a line alone, and comes back.
#[test]
fn the_lengths_of_a_dash_come_back_as_they_went_out() {
    let long = Dash::DashDot.with([20.0, 4.5]).unwrap();
    let wide = Dash::Dotted.with([0.0, 7.0]).unwrap();
    let layers = [LayerDef { dash: long, ..def("Axes", 18) }];
    let items = [(Some(0), worn(&layers[0])), (Some(0), Pen { dash: wide, ..worn(&layers[0]) })];
    let (_, text) = written(&book(&layers, &items), "figure");
    let types: Vec<_> = records(&text).iter().filter(|r| r.0 == "LTYPE").map(|r| all(r, 2)[0].to_owned()).collect();
    assert!(types.ends_with(&["DOTTED-0-700".into(), "DASHDOT-2000-450".into()]), "{types:?}");
    let back = read(&text, None).unwrap();
    assert_eq!(back.layers[0].dash, long);
    assert_eq!(back.items.iter().map(|i| i.dash).collect::<Vec<_>>(), [long, wide]);
}

/// The format's names are one in any case and lack some signs, the windows' layer is never printed, and what is on no
/// layer has names of its own.
#[test]
fn two_layers_never_share_a_name() {
    let names = ["A/B", "A:B", "Views", "Lines", "\u{1f6aa}"];
    let layers = names.map(|n| LayerDef { colour: Some(RED), dash: Dash::Dashed, ..def(n, 50) });
    let mut items: Vec<_> = (0..names.len()).map(|n| (Some(n), worn(&layers[n]))).collect();
    items.push((None, Pen::default()));
    let (_, text) = written(&book(&layers, &items), "figure");
    let records = records(&text);
    let names: Vec<String> =
        records.iter().filter(|r| r.0 == "LAYER").map(|r| all(r, 2)[0].to_ascii_lowercase()).collect();
    let apart: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!(apart.len(), names.len(), "{names:?}");
    let got = lines(&records);
    assert!(got[..5].iter().all(|l| all(&row(&records, l[0][0]), 370) == ["50"]), "each on its own: {got:?}");
    assert_ne!(got[2][0][0].to_ascii_lowercase(), "views");
    // The red dashed "Lines" would draw what is on no layer, so that says all of its own look.
    assert_eq!(got[5][0][0].to_ascii_lowercase(), "lines");
    assert_eq!((&got[5][2], &got[5][3]), (&vec!["CONTINUOUS"], &vec!["7"]));
}

#[test]
fn a_figure_s_hidden_layer_is_off_in_its_file() {
    let layers = [def("Walls", 50), LayerDef { hidden: true, colour: Some(RED), ..def("Aside", 25) }];
    let items = [(Some(0), worn(&layers[0])), (Some(1), worn(&layers[1]))];
    let (_, text) = written(&book(&layers, &items), "figure");
    let records = records(&text);
    assert_eq!((all(&row(&records, "Walls"), 62), all(&row(&records, "Aside"), 62)), (vec!["7"], vec!["-1"]));
    assert_eq!(lines(&records).len(), 2, "nothing is lost");
}

/// The window is told which layers it does not show. What is hidden in the model alone is on the page, but not what is
/// drawn on the page itself on a hidden layer, as it is issued.
#[test]
fn a_view_leaves_out_in_the_file_what_it_leaves_out_on_the_page() {
    let layers = [def("Walls", 50), def("Furniture", 13), LayerDef { hidden: true, ..def("Aside", 25) }];
    let mut book = book(&layers, &[0, 1, 2].map(|n| (Some(n), worn(&layers[n]))));
    let rect = Some(Rect { min: p(0.0, 0.0), max: p(420.0, 297.0) });
    let view = |without: &[&str]| {
        let without = without.iter().map(|id| LayerId((*id).into())).collect();
        Body::View(View { without, ..View::whole(sid("figure"), 20.0) })
    };
    let add = |id: &str, layer: Option<&str>, body| Edit::Add {
        sheet: sid("page"),
        id: ItemId(id.into()),
        pen: Pen::default(),
        layer: layer.map(|l| LayerId(l.into())),
        body,
    };
    let mut open = LayerDef { hidden: false, ..layers[2].clone() };
    edit(
        &mut book,
        vec![
            Edit::AddSheet { id: sid("page"), name: "A3".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
            Edit::StyleSheet { sheet: sid("page"), paper: None, veil: 0.0, edge: Edge::default(), rect },
            Edit::SetLayer { id: LayerId("l2".into()), def: open.clone() },
            add("all", None, view(&[])),
            add("bare", None, view(&["l1", "gone"])),
            add("seen", Some("l0"), Body::Note(Note::label("seen".into(), p(9.0, 9.0), 5.0))),
            add("kept", Some("l2"), Body::Note(Note::label("kept back".into(), p(9.0, 30.0), 5.0))),
        ],
    );
    open.hidden = true;
    edit(&mut book, vec![Edit::SetLayer { id: LayerId("l2".into()), def: open }]);
    let (_, text) = written(&book, "page");
    let records = records(&text);
    let left: Vec<_> = records.iter().filter(|r| r.0 == "VIEWPORT").map(|r| all(r, 331)).collect();
    assert_eq!(left, [vec![], vec![], all(&row(&records, "Furniture"), 5)], "the paper, then the two views");
    assert_eq!(all(&row(&records, "Aside"), 62), ["7"], "the model's own choice does not change a page");
    assert_eq!(lines(&records).len(), 3);
    let words: Vec<_> = records.iter().filter(|r| r.0 == "TEXT").map(|r| (all(r, 1)[0], all(r, 8)[0])).collect();
    assert_eq!(words, [("seen", "Walls")]);
}

/// The format of 2000 has 255 colours: another is kept as the nearest, and that is told.
#[test]
fn a_colour_the_format_lacks_is_told() {
    let layers = [LayerDef { colour: Some(Colour(0xf9_0a05)), ..def("Walls", 50) }, def("Plain", 25)];
    let items = [
        (Some(0), worn(&layers[0])),
        (Some(1), worn(&layers[1])),
        (None, Pen { colour: Some(BLUE), ..Pen::default() }),
    ];
    let (file, text) = written(&book(&layers, &items), "figure");
    let records = records(&text);
    assert_eq!(all(&row(&records, "Walls"), 62), ["1"]);
    assert_eq!(lines(&records)[2][3], ["5"], "one on no layer keeps its colour too");
    let told: Vec<_> = file.lost.iter().map(|(id, what)| (id.0.as_str(), *what)).collect();
    assert_eq!(told, [("i0", "a colour, kept as the nearest one of the format")]);
}
