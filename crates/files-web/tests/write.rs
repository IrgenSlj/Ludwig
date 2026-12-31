//! The files module against the command line's own output: the same book gives the same bytes, and what is not in the
//! file is told.

use ludwig_book::Point2;
use ludwig_book::burn::Burn;
use ludwig_book::dxf::dxf;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::issue;
use ludwig_book::laser::laser;
use ludwig_book::model::{Anchor, Body, Book, Edge, Image, ItemId, Line, Note, Rect, SheetId, SheetKind, Sticky};
use ludwig_book::pen::{Pen, Size};
use ludwig_files_web::{REFUSED, files_read, files_told, files_write, io_reserve, write};

const BOOK: &str = include_str!("../../book/tests/golden/page-a4-book.json");

fn asked(kind: &str, sheet: &str, book: &str) -> Result<ludwig_files_web::Written, String> {
    write(&format!("{kind}\n{sheet}\n{book}"))
}

/// The id of the golden book's one sheet.
fn sheet() -> String {
    Book::from_json(BOOK).unwrap().sheets[0].head.meta.id.clone()
}

#[test]
fn a_page_is_the_one_the_command_line_writes() {
    let written = |kind| String::from_utf8(asked(kind, &sheet(), BOOK).unwrap().bytes).unwrap();
    assert_eq!(written("svg"), include_str!("../../book/tests/golden/page-a4.svg"));
    assert_eq!(written("pdf"), include_str!("../../book/tests/golden/page-a4.pdf"));
    let book = Book::from_json(BOOK).unwrap();
    assert_eq!(written("dxf").into_bytes(), dxf(&book, &book.sheets[0]).unwrap().bytes);
}

/// Two pictures and a sticky note on an A4.
#[test]
fn what_is_left_out_is_told() {
    let (mut book, sheet) = (Book::new("p"), SheetId("s".into()));
    let rect = Some(Rect { min: Point2::ORIGIN, max: Point2::new(210.0, 297.0) });
    let picture = || Body::Image(Image { hash: "0f".repeat(32), w: 100, h: 100 });
    let sticky = Note::sized("Hello".into(), Point2::new(20.0, 90.0), 5.0, None, Some(Sticky::Butter));
    let add = |id: &str, body| Edit::Add {
        sheet: sheet.clone(),
        id: ItemId(id.into()),
        pen: Pen::default(),
        layer: None,
        body,
    };
    let edits = vec![
        Edit::AddSheet { id: sheet.clone(), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::StyleSheet { sheet: sheet.clone(), paper: None, veil: 0.4, edge: Edge::Cut, rect },
        add("one", picture()),
        add("two", picture()),
        add("note", Body::Note(sticky)),
    ];
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 0 }).unwrap();
    let told = |kind| asked(kind, "s", &book.to_json()).unwrap().told;
    assert_eq!(told("dxf"), "Lost: a picture (2), the paper of a sticky note (1)");
    assert!(told("svg").starts_with("Left out: 3 of the sheet's items"), "{}", told("svg"));
    assert_eq!(told("svg"), told("pdf"));
    assert_eq!(asked("svg", &self::sheet(), BOOK).unwrap().told, "");
}

#[test]
fn a_file_that_cannot_be_written_says_why() {
    let why = |kind: &str, sheet: &str, book: &str| asked(kind, sheet, book).unwrap_err();
    assert_eq!(why("svg", "gone", BOOK), "no sheet is open");
    assert_eq!(why("png", &sheet(), BOOK), "no file of the kind png");
    assert!(why("pdf", "s", "{").contains("at byte 1"), "{}", why("pdf", "s", "{"));
    assert_eq!(write("svg").unwrap_err(), "a request is a kind, a sheet and a book");
    let mut gone = Book::from_json(BOOK).unwrap();
    gone.sheets[0].head.meta.deleted = true;
    assert_eq!(why("svg", &sheet(), &gone.to_json()), "no sheet is open");
    let mut endless = Book::from_json(BOOK).unwrap();
    endless.sheets[0].head.rect = None;
    let endless = endless.to_json();
    assert_eq!(why("pdf", &sheet(), &endless), "this sheet has no paper size");
    assert_eq!(why("dxf", &sheet(), &endless), "this sheet has no paper size");
}

/// A square to cut and a line across it, by the pen the laser gives.
#[test]
fn a_sheet_for_the_laser_has_the_beam_asked_for() {
    let (mut book, sheet) = (Book::new("p"), SheetId("s".into()));
    let line = |id: &str, closed, to: &[(f64, f64)]| Edit::Add {
        sheet: sheet.clone(),
        id: ItemId(id.into()),
        pen: Burn::Cut.pen(Size::default()),
        layer: None,
        body: Body::Line(Line { vertices: to.iter().map(|&(x, y)| Point2::new(x, y)).collect(), closed, scale: 1.0 }),
    };
    let edits = vec![
        Edit::AddSheet { id: sheet.clone(), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        line("square", true, &[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)]),
        line("slit", false, &[(0.0, 0.0), (40.0, 40.0)]),
    ];
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 0 }).unwrap();
    let book_text = book.to_json();
    let made = asked("laser 0.3", "s", &book_text).unwrap();
    assert_eq!(made.bytes, laser(&book, &book.sheets[0], 0.3).unwrap().bytes);
    assert!(made.told.starts_with("Not as drawn: an open cut") && made.told.ends_with("(1)"), "{}", made.told);
    assert_eq!(asked("laser wide", "s", &book_text).unwrap_err(), "a beam is a number of mm");
    assert!(asked("laser 9", "s", &book_text).unwrap_err().contains("0 to 5 mm"));
}

/// All pages go out as the command line writes them. What is not as the model has it comes back in words and with no bytes,
/// until it is chosen as it is; and where there is no page there is nothing to choose.
#[test]
fn a_set_goes_out_whole_or_by_choice() {
    let issued = |partial: &str, built: &str, book: &str| write(&format!("issue\n{partial}\n{built}\n{book}"));
    let mut book = Book::from_json(BOOK).unwrap();
    let whole = issued("", "", BOOK).unwrap();
    assert_eq!(whole.bytes, issue::package(&book, None, &issue::pages(&book), false).unwrap());
    assert_eq!(whole.told, "");

    let picture = Edit::Add {
        sheet: SheetId(sheet()),
        id: ItemId("picture".into()),
        pen: Pen::default(),
        layer: None,
        body: Body::Image(Image { hash: "0f".repeat(32), w: 100, h: 100 }),
    };
    commit(&mut book, &mut History::default(), vec![picture], Stamp { nonce: 9, at_ms: 0 }).unwrap();
    let text = book.to_json();
    let asks = issued("", "", &text).unwrap();
    assert!(asks.bytes.is_empty() && asks.told.contains("not in the file"), "{}", asks.told);
    let chosen = issued("partial", "", &text).unwrap();
    assert_eq!(chosen.told, asks.told);
    assert!(String::from_utf8_lossy(&chosen.bytes).contains(r#""whole":false"#));

    let none = Book::new("p").to_json();
    assert!(issued("partial", "", &none).unwrap_err().starts_with("there is no sheet to issue"));
    assert!(issued("", "no solids", BOOK).is_err());
    assert_eq!(write("issue\n").unwrap_err(), "an issue is a choice, the solids and a book");
}

/// The exports keep to the buffer: a request that is not text, or longer than what was written, is refused.
#[test]
fn the_exports_refuse_what_is_no_request() {
    io_reserve(4);
    let n = files_write(4);
    assert!(n & REFUSED != 0 && n & !REFUSED > 0);
    assert!(files_write(u32::MAX) & REFUSED != 0);
    assert_eq!(files_told(), 0);
    io_reserve(4);
    assert!(files_read(4) & REFUSED != 0);
}
