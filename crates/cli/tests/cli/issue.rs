//! The issue test (5.2): a door of 900 becomes 1000 wide in a wall of 4000 by 200 by 2700, by hand and by call. The plan, the
//! section, the dimension from jamb to jamb and the list of doors say the same, and what was issued before stays as it was.

use crate::bench::{act, call, click, pad, part};
use ludwig_book::issue::{self, Fault};
use ludwig_book::json;
use ludwig_book::model::{Body, Book, Dimension, SheetId, SheetKind};
use ludwig_book::page::{Page, Unpaged, pdf::pdf};
use ludwig_book::section::{self, Apart, Built, Left};
use ludwig_book::{dimension, list};
use ludwig_engine::solids::Solids;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Command, Pad};

/// What our engine says of the book now: its solids and its views.
fn built(book: &Book) -> Built {
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(book);
    solids.built(book, None)
}

fn open(pad: &mut Pad, name: &str) -> SheetId {
    let id = pad.book().sheets.iter().rfind(|s| s.head.name == name && !s.head.meta.deleted).unwrap().id();
    pad.command(Command::Select { sheet: id.0.clone() }).unwrap();
    id
}

fn last(pad: &Pad, sheet: &str) -> String {
    let sheet = pad.book().sheets.iter().rfind(|s| s.head.name == sheet).unwrap();
    sheet.live().last().unwrap().meta.id.clone()
}

/// The end of a line of the drawing that stands at this point, as a call names it.
fn end(pad: &Pad, sheet: &SheetId, at: Point2) -> String {
    for item in pad.book().sheet(sheet).unwrap().live() {
        let Body::Path(path) = &item.body else { continue };
        for (n, span) in path.path.curves().iter().enumerate() {
            if (span.at(0.0) - at).length() < 1e-6 {
                return format!(r#"{{"on":"end","curve":{{"item":"{}","span":{n}}},"t":0}}"#, item.meta.id);
            }
        }
    }
    panic!("no line starts at {at:?}")
}

/// The wall with its door, a plan with the opening dimensioned and a section along the wall, on a page each, and the doors listed.
fn shop() -> Pad {
    let mut pad = pad(true);
    for (corners, depth, name) in [("[0,0],[4000,200]", 2700, "Wall"), ("[1000,-50],[1900,250]", 2100, "Door")] {
        call(&mut pad, "rectangle", &format!(r#"{{"corners":[{corners}]}}"#));
        let outline = last(&pad, "Shop");
        call(&mut pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":{depth},"holes":[],"name":"{name}"}}"#));
    }
    let door = part(&pad).meta.id.clone();
    let wall = pad.book().parts[0].meta.id.clone();
    call(&mut pad, "describe", &format!(r#"{{"part":"{door}","role":"door"}}"#));
    call(&mut pad, "subtract", &format!(r#"{{"part":"{wall}","with":["{door}"]}}"#));
    call(&mut pad, "floor_plan", r#"{"level":1000,"name":"Ground floor"}"#);
    open(&mut pad, "Shop");
    call(&mut pad, "section", r#"{"from":[-500,100],"to":[4500,100],"name":"Section A"}"#);
    let plan = open(&mut pad, "Ground floor");
    let (a, b) = (end(&pad, &plan, Point2::new(1000.0, 0.0)), end(&pad, &plan, Point2::new(1900.0, 0.0)));
    call(&mut pad, "dimension", &format!(r#"{{"a":{a},"b":{b},"line":[1450,-400]}}"#));
    for (page, format, figure, scale) in [("Plan", "A3", "Ground floor", 50), ("Section", "A2", "Section A", 20)] {
        let of = pad.book().sheets.iter().rfind(|s| s.head.name == figure).unwrap().id().0;
        act(&mut pad, &format!(r#"{{"do":"new_sheet","kind":"paper","name":"{page}"}}"#));
        let id = open(&mut pad, page).0;
        act(&mut pad, &format!(r#"{{"do":"look","sheet":"{id}","format":"{format}"}}"#));
        call(&mut pad, "place_view", &format!(r#"{{"figure":"{of}","scale":{scale},"middle":[200,150]}}"#));
    }
    open(&mut pad, "Plan");
    call(&mut pad, "part_list", r#"{"role":"door","at":[20,280]}"#);
    pad
}

fn dimensions(book: &Book) -> Vec<Dimension> {
    let of = |body: &Body| if let Body::Dimension(d) = body { Some(d.clone()) } else { None };
    book.sheets.iter().flat_map(|s| s.live().filter_map(|i| of(&i.body)).collect::<Vec<_>>()).collect()
}

/// How far apart the jambs are in a drawing: the gap between what is cut on either side of the middle of the door.
fn gap(book: &Book, name: &str) -> f64 {
    let sheet = book.sheets.iter().rfind(|s| s.head.name == name).unwrap();
    let mut xs = Vec::new();
    for item in sheet.live() {
        let Body::Path(path) = &item.body else { continue };
        xs.extend(path.path.curves().iter().map(|s| s.at(0.0).x));
    }
    let origin = if name == "Section A" { 500.0 } else { 0.0 };
    let near = |x: &f64| (*x - origin - 1450.0, *x);
    let left = xs.iter().map(near).filter(|(d, _)| (-1000.0..0.0).contains(d)).map(|(_, x)| x).fold(f64::MIN, f64::max);
    let right = xs.iter().map(near).filter(|(d, _)| (0.0..1000.0).contains(d)).map(|(_, x)| x).fold(f64::MAX, f64::min);
    right - left
}

/// The door is `wide` in every drawing, in its dimension and in the list, and the wall has this much left.
fn agrees(pad: &Pad, wide: f64) {
    let book = pad.book();
    let read = |mm: f64| ludwig_book::scale::tenth(mm);
    for drawing in ["Ground floor", "Section A"] {
        assert!((gap(book, drawing) - wide).abs() < 1e-6, "{drawing}: {}", gap(book, drawing));
    }
    let all = dimensions(book);
    assert_eq!(all.iter().map(dimension::shown).collect::<Vec<_>>(), [read(wide)]);
    let doors = list::grouped(book, &pages(book)[0].1);
    assert_eq!(doors.len(), 2, "the captions and one row: {doors:?}");
    assert_eq!(doors[1].of.len(), 1, "one door, though a wall is cut with it");
    assert!(doors[1].cells.contains(&format!("{} × 300 × {}", read(wide), read(2100.0))), "{:?}", doors[1].cells);
    let built = built(book);
    let wall = built.solids.iter().find(|b| b.part == book.parts[0].id()).unwrap();
    let net = 4000.0 * 200.0 * 2700.0 - wide * 200.0 * 2100.0;
    assert!((wall.volume - net).abs() < 1e-9 * net, "{} is not {net}", wall.volume);
    assert_eq!(issue::faults(book, Some(&built), &issue::pages(book)), []);
}

/// The pages with a list, and what each lists.
fn pages(book: &Book) -> Vec<(SheetId, ludwig_book::facts::Question)> {
    book.sheets.iter().flat_map(|s| s.head.lists.iter().map(|l| (s.id(), l.of.clone()))).collect()
}

fn issued(book: &Book) -> Vec<u8> {
    issue::package(book, Some(&built(book)), &issue::pages(book), false).unwrap()
}

/// Each page as it is printed.
fn papers(book: &Book) -> Vec<Vec<u8>> {
    issue::pages(book).iter().map(|id| pdf(&Page::of(book, book.sheet(id).unwrap()).unwrap())).collect()
}

/// The receipt of a set, as it stands in the file.
fn receipt(file: &[u8]) -> String {
    let text = String::from_utf8_lossy(file);
    let receipt = &text[text.find(r#"{"kind":"ludwig-issue""#).unwrap()..];
    receipt[..receipt.find("PK").unwrap()].to_string()
}

/// The right jamb of the door goes 100 to the right.
fn widen_by_call(pad: &mut Pad) {
    open(pad, "Shop");
    let door = last(pad, "Shop");
    call(pad, "move_edge", &format!(r#"{{"edges":[{{"item":"{door}","span":1}}],"by":100}}"#));
}

fn widen_by_hand(pad: &mut Pad) {
    open(pad, "Shop");
    act(pad, r#"{"do":"program","program":"ludwig"}"#);
    act(pad, r#"{"do":"mode","mode":"design"}"#);
    act(pad, r#"{"do":"home"}"#);
    act(pad, r#"{"do":"run","id":"move_edge"}"#);
    click(pad, Point2::new(1900.0, 225.0));
    act(pad, r#"{"do":"typed","text":"100"}"#);
}

#[test]
fn a_door_made_wider_is_wider_everywhere_by_hand_and_by_call() {
    for widen in [widen_by_call as fn(&mut Pad), widen_by_hand] {
        let mut pad = shop();
        agrees(&pad, 900.0);
        let (first, papers) = (issued(pad.book()), papers(pad.book()));

        widen(&mut pad);
        agrees(&pad, 1000.0);
        let second = issued(pad.book());
        assert_ne!(first, second);

        // Saved and opened again it issues the same bytes; undone, the pages of before.
        let again = Book::from_json(&pad.book().to_json()).unwrap();
        assert_eq!(issued(&again), second);
        act(&mut pad, r#"{"do":"undo"}"#);
        agrees(&pad, 900.0);
        assert!(self::papers(pad.book()) == papers, "each page to the byte");
    }
}

#[test]
fn the_receipt_leads_back_to_the_parts_with_method_and_units() {
    let pad = shop();
    let receipt = receipt(&issued(pad.book()));
    json::parse(&receipt).expect("it is one text of JSON");
    let (wall, door) = (&pad.book().parts[0].meta.id, &pad.book().parts[1].meta.id);
    for says in [
        format!(r#""of":[{{"part":"{door}","place":0}}]"#),
        format!(r#"{{"part":"{wall}","name":"Wall","places":1,"volume":1782000000"#),
        r#""volume_units":"mm3""#.into(),
        r#""method":"exact""#.into(),
        r#""whole":true"#.into(),
        format!(r#""revision":"{}""#, ludwig_book::file::digest(pad.book().to_json().as_bytes())),
        r#""file":"01-Plan.pdf""#.into(),
        r#""file":"02-Section.pdf""#.into(),
    ] {
        assert!(receipt.contains(&says), "{says} is not in {receipt}");
    }
}

#[test]
fn nothing_goes_out_in_silence() {
    let mut pad = shop();
    let set = issue::pages(pad.book());
    let good = built(pad.book());
    let refused = |book: &Book, built: Option<&Built>| {
        let faults = issue::package(book, built, &set, false).unwrap_err();
        let chosen = issue::package(book, built, &set, true).unwrap();
        let text = String::from_utf8_lossy(&chosen).into_owned();
        assert!(text.contains(r#""whole":false"#));
        for fault in &faults {
            assert!(text.contains(&json::to_string(&fault.to_string())), "{fault} is not in the receipt");
        }
        faults
    };

    // The solids have not come yet.
    assert_eq!(refused(pad.book(), None), [Fault::NoSolids]);

    // A view that was refused.
    let mut torn = good.clone();
    torn.cuts.iter_mut().for_each(|c| c.why = Some("too thin".into()));
    let of = |page: &str, drawing: &str| Fault::Refused {
        page: page.into(),
        drawing: drawing.into(),
        why: "too thin".into(),
    };
    assert_eq!(refused(pad.book(), Some(&torn)), [of("Plan", "Ground floor"), of("Section", "Section A")]);

    // A solid that could not be made.
    let mut short = good.clone();
    let wall = pad.book().parts[0].id();
    short.left.push(Left { part: wall, why: "its outline is open".into() });
    let missing = Fault::Missing { part: "Wall".into(), why: "its outline is open".into() };
    assert_eq!(refused(pad.book(), Some(&short)), [missing]);

    // A door that stands clear of its wall: used up there, it is in no drawing.
    let mut clear = good.clone();
    let [wall, door] = [0, 1].map(|n: usize| pad.book().parts[n].id());
    clear.apart.push(Apart { part: wall, tool: door });
    assert_eq!(refused(pad.book(), Some(&clear)), [Fault::Apart { part: "Wall".into(), with: "Door".into() }]);

    // Drawings that are as they were before the door was made wider.
    let old = pad.book().clone();
    widen_by_call(&mut pad);
    let stale = |page: &str, drawing: &str| Fault::Stale { page: page.into(), drawing: drawing.into() };
    let now = built(pad.book());
    assert_eq!(refused(&old, Some(&now)), [stale("Plan", "Ground floor"), stale("Section", "Section A")]);

    // A dimension that has lost its jamb.
    let mut lost = old.clone();
    for item in lost.sheets.iter_mut().flat_map(|s| &mut s.items) {
        if let Body::Dimension(d) = &mut item.body {
            d.unresolved = true;
        }
    }
    let gone = Fault::Unresolved { page: "Plan".into(), drawing: "Ground floor".into(), count: 1 };
    assert_eq!(refused(&lost, Some(&good)), [gone]);

    // And no page at all.
    assert_eq!(issue::package(&old, Some(&good), &[], true), Err(vec![Fault::NoPages]));
}

/// The page has the engine's answer as text, where a measure is rounded: the receipt is the same as the command line's.
#[test]
fn a_round_part_has_the_same_receipt_on_every_surface() {
    let mut pad = shop();
    open(&mut pad, "Shop");
    call(&mut pad, "circle", r#"{"center":[6000,0],"radius":123.4}"#);
    let outline = last(&pad, "Shop");
    call(&mut pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":1000,"holes":[],"name":"Post"}}"#));
    let here = built(pad.book());
    let there: Built = json::from_str(&json::to_string(&here)).unwrap();
    assert_ne!(here.solids, there.solids, "a round part's volume has more places than are written");
    let set = issue::pages(pad.book());
    let [here, there] = [here, there].map(|b| issue::package(pad.book(), Some(&b), &set, false).unwrap());
    assert!(here == there, "{}\n{}", receipt(&here), receipt(&there));
}

/// Tracing paper over a page stays at home, and a page that shows a view and has no size is told.
#[test]
fn a_set_holds_the_pages_and_no_tracing_paper() {
    let mut book = shop().book().clone();
    let set = issue::pages(&book);
    let mut over = book.sheet(&set[0]).unwrap().clone();
    (over.head.meta.id, over.head.kind) = ("over".into(), SheetKind::Trace);
    book.sheets.push(over);
    assert_eq!(issue::pages(&book), set);

    let section = book.sheets.iter_mut().find(|s| s.id() == set[1]).unwrap();
    section.head.rect = None;
    assert_eq!(issue::pages(&book), set);
    let told = Fault::Unpaged { page: "Section".into(), why: Unpaged::NoSize };
    assert_eq!(issue::faults(&book, Some(&built(&book)), &set), [told]);
    // Bare paper without a size is what one draws on, and no page.
    book.sheets.iter_mut().find(|s| s.id() == set[1]).unwrap().items.clear();
    assert_eq!(issue::pages(&book), set[..1]);
}

#[test]
fn the_command_line_issues_the_pages_named_once_and_in_order() {
    let pad = shop();
    let book = pad.book().to_json();
    let [plan, section] = [0, 1].map(|n: usize| issue::pages(pad.book())[n].0.clone());
    let run = |args: &[&str]| crate::draft::run(&[&["issue", "-"], args].concat(), &book);
    let all = run(&[]);
    assert!(all.status.success() && all.stdout == issued(pad.book()), "{}", String::from_utf8_lossy(&all.stderr));
    assert!(run(&[&section, &plan, &plan]).stdout == all.stdout, "the order of the book, each page once");
    assert!(receipt(&run(&[&section]).stdout).contains(r#""file":"01-Section.pdf""#));
    let none = run(&["nowhere"]);
    assert!(!none.status.success() && String::from_utf8_lossy(&none.stderr).contains("no sheet"));
}

/// A file has what a view shows only where that view was open: what is asked for is cut first, or a page would show an empty frame.
#[test]
fn a_view_that_was_never_open_is_cut_before_it_is_written() {
    let whole = shop().book().clone();
    let mut never = whole.clone();
    let of = |book: &Book, name: &str| book.sheets.iter().rposition(|s| s.head.name == name).unwrap();
    let view = of(&whole, "Section A");
    let sheet = &whole.sheets[view];
    never.sheets[view].items.retain(|i| !section::is_cut(sheet, i));
    assert!(never.sheets[view].items.len() < sheet.items.len());
    let (page, view) = (whole.sheets[of(&whole, "Section")].id().0, sheet.id().0);
    for args in
        [["svg", "-", &page], ["pdf", "-", &page], ["dxf", "-", &page], ["dxf", "-", &view], ["items", "-", &view]]
    {
        let [want, got] = [&whole, &never].map(|book| crate::draft::run(&args, &book.to_json()));
        assert!(want.status.success() && got.status.success(), "{}", String::from_utf8_lossy(&got.stderr));
        assert!(
            want.stdout == got.stdout && want.stderr == got.stderr,
            "{args:?} {}",
            String::from_utf8_lossy(&got.stderr)
        );
    }
    let got = crate::draft::run(&["issue", "-", &page], &never.to_json());
    assert!(got.status.success(), "{}", String::from_utf8_lossy(&got.stderr));
}
