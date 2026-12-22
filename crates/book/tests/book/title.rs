//! The title block (D1b): a strip in the corner of a sheet of paper, whatever its size, that says what was typed for
//! the sheet, what another sheet has said already, and the sheet's own name, scale and size.

use crate::dxf::{all, p, real, records, sid};
use ludwig_book::cache::Cache;
use ludwig_book::dxf::dxf;
use ludwig_book::dxf::read::{read, text};
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::hit::{Bounds, Shape};
use ludwig_book::model::{Anchor, Body, Book, Edge, Item, ItemId, Note, Path, Rect, Sheet, SheetId, SheetKind, View};
use ludwig_book::page::{Page, svg::svg};
use ludwig_book::pen::Pen;
use ludwig_book::title::{FIELDS, Title, items, said};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

struct Drawn {
    book: Book,
    history: History,
    nonce: u32,
}

impl Drawn {
    fn new() -> Self {
        Self { book: Book::new("p"), history: History::default(), nonce: 0 }
    }

    fn try_edit(&mut self, edits: Vec<Edit>) -> Result<(), EditError> {
        self.nonce += 1;
        commit(&mut self.book, &mut self.history, edits, Stamp { nonce: self.nonce, at_ms: 1 })
    }

    fn edit(&mut self, edits: Vec<Edit>) -> &mut Self {
        self.try_edit(edits).unwrap();
        self
    }

    fn page(&mut self, id: &str, width: f64, height: f64) -> &mut Self {
        let anchor = Anchor::PAGE;
        let new = Edit::AddSheet { id: sid(id), name: format!("Plan {id}"), kind: SheetKind::Paper, anchor };
        self.edit(vec![new, cut(id, width, height)])
    }

    /// A figure with a line of 5 m, and a view of it on `page` at each scale.
    fn views(&mut self, page: &str, scales: &[f64]) -> &mut Self {
        if self.book.sheet(&sid("figure")).is_none() {
            let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
            let new = Edit::AddSheet { id: sid("figure"), name: "Figure".into(), kind: SheetKind::Paper, anchor };
            let line = path::Path::new(p(0.0, 0.0), &[Span::Line { to: p(5000.0, 0.0) }], Tol::RESOLUTION).unwrap();
            self.edit(vec![new, add("figure", "wall", Body::Path(Path::new(line, 1.0)))]);
        }
        let view = |(i, &scale)| {
            add(
                page,
                &format!("{page}{i}"),
                Body::View(View {
                    of: sid("figure"),
                    scale,
                    without: vec![],
                    within: None,
                    copy: false,
                    mirrored: false,
                    fit: Default::default(),
                }),
            )
        };
        self.edit(scales.iter().enumerate().map(view).collect())
    }

    fn sheet(&self, id: &str) -> &Sheet {
        self.book.sheet(&sid(id)).unwrap()
    }

    /// The words under a caption, `None` where the sheet draws no strip.
    fn says(&self, id: &str, caption: &str) -> Option<String> {
        said(&self.book, self.sheet(id))?.find(|(c, _)| *c == caption).map(|(_, words)| words)
    }
}

fn add(sheet: &str, id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: ItemId(id.into()), pen: Pen::default(), layer: None, body }
}

/// The corner off the origin, so that nothing rests on it.
fn cut(id: &str, width: f64, height: f64) -> Edit {
    let rect = Some(Rect { min: p(-20.0, 30.0), max: p(width - 20.0, height + 30.0) });
    Edit::StyleSheet { sheet: SheetId(id.into()), paper: None, veil: 0.4, edge: Edge::Cut, rect }
}

fn typed(sheet: &str, words: &[(&str, &str)]) -> Edit {
    let mut title = Title::default();
    for (name, word) in words {
        title.0[FIELDS.iter().position(|f| f == name).unwrap()] = (*word).into();
    }
    Edit::TitleSheet { sheet: sid(sheet), title: Some(title) }
}

fn extent(book: &Book, items: &[Item]) -> Bounds {
    Bounds::of(items.iter().filter_map(|i| Shape::of(book, i).bounds()).flat_map(|b| [b.min, b.max])).unwrap()
}

#[test]
fn the_strip_keeps_to_the_corner_of_every_size() {
    let mut d = Drawn::new();
    d.page("s", 210.0, 297.0).edit(vec![typed("s", &[("studio", "North"), ("number", "A-101")])]);
    for (width, height, k) in [(210.0, 297.0, 1.0), (420.0, 297.0, 1.0), (1189.0, 841.0, 1.0), (110.0, 200.0, 0.5)] {
        d.edit(vec![cut("s", width, height)]);
        let strip = items(&d.book, d.sheet("s"));
        let b = extent(&d.book, &strip);
        let corner = p(width - 20.0 - 10.0, 40.0);
        // The shape's box may be grown by its ink.
        assert!((b.max.x - corner.x).abs() < 0.5 && (b.min.y - corner.y).abs() < 0.5, "{width}: {b:?}");
        assert!((b.max.x - b.min.x - 180.0 * k).abs() < 1.0 && (b.max.y - b.min.y - 34.0 * k).abs() < 1.0, "{b:?}");
    }
    // Paper with no room for a margin has no strip, and neither has endless paper; the words stay.
    d.edit(vec![cut("s", 20.0, 200.0)]);
    assert!(items(&d.book, d.sheet("s")).is_empty());
    d.edit(vec![Edit::StyleSheet { sheet: sid("s"), paper: None, veil: 0.4, edge: Edge::Cut, rect: None }]);
    assert!(items(&d.book, d.sheet("s")).is_empty() && d.says("s", "Studio").is_none());
    d.edit(vec![cut("s", 210.0, 297.0)]);
    assert_eq!(d.says("s", "Studio").unwrap(), "North");
}

/// Every word lies in its cell, however long; a caption with no word under it still stands.
#[test]
fn long_words_are_made_to_fit() {
    let long = "The extension of the house on the hill above the old harbour, second phase, east wing and garden";
    let mut d = Drawn::new();
    d.page("s", 420.0, 297.0);
    d.edit(vec![Edit::RenameSheet { sheet: sid("s"), name: long.into() }, typed("s", &FIELDS.map(|f| (f, long)))]);
    let strip = items(&d.book, d.sheet("s"));
    let notes: Vec<_> = strip.iter().filter_map(|i| if let Body::Note(n) = &i.body { Some(n) } else { None }).collect();
    assert_eq!(notes.len(), 18);
    let (left, top) = (420.0 - 20.0 - 190.0, 40.0 + 34.0);
    // From the strip's left: where each cell of the long words ends.
    let ends = [60.0, 180.0, 130.0, 180.0, 180.0, 90.0, 130.0];
    let words: Vec<_> = notes.iter().filter(|n| n.text == long).collect();
    for (note, end) in words.iter().zip(ends) {
        assert!(note.at.x + note.extent.x <= left + end && note.at.y <= top, "{end}: {note:?}");
        assert!(note.lettered);
    }
    assert_eq!(words.len(), ends.len());
    d.edit(vec![typed("s", &[])]);
    let captions = items(&d.book, d.sheet("s")).iter().filter(|i| matches!(i.body, Body::Note(_))).count();
    assert_eq!(captions, 9 + 3, "nine captions, and the sheet's own name, scale and size");
}

/// The studio, the project and who drew it are typed on one sheet; the rest is each sheet's own.
#[test]
fn what_sheets_share_is_typed_once() {
    let mut d = Drawn::new();
    d.page("a", 210.0, 297.0).page("b", 210.0, 297.0).page("c", 210.0, 297.0);
    let whole = [
        ("studio", "North"),
        ("project", "House"),
        ("drawn_by", "EK"),
        ("number", "1"),
        ("revision", "A"),
        ("date", "May"),
    ];
    d.edit(vec![typed("a", &[]), typed("b", &whole), typed("c", &[("project", "Barn")])]);
    let all =
        |d: &Drawn, id| ["Studio", "Project", "Drawn by", "Number", "Revision", "Date"].map(|c| d.says(id, c).unwrap());
    assert_eq!(all(&d, "a"), ["North", "House", "EK", "", "", ""]);
    assert_eq!(all(&d, "b"), ["North", "House", "EK", "1", "A", "May"]);
    assert_eq!(all(&d, "c"), ["North", "Barn", "EK", "", "", ""]);
    // Changed where it was typed, it changes everywhere; the first sheet that has it is asked.
    d.edit(vec![typed("b", &[("studio", "South")])]);
    assert_eq!(all(&d, "a"), ["South", "Barn", "", "", "", ""]);
    // A sheet that is gone, or whose strip is, says nothing for the others.
    d.edit(vec![Edit::DeleteSheet { sheet: sid("b") }, Edit::TitleSheet { sheet: sid("c"), title: None }]);
    assert_eq!(all(&d, "a"), [""; 6]);
    assert_eq!(d.says("c", "Studio"), None);
}

#[test]
fn the_scale_is_the_page_s_own_or_its_views() {
    let mut d = Drawn::new();
    d.page("s", 210.0, 297.0).edit(vec![typed("s", &[])]);
    assert_eq!(d.says("s", "Scale").unwrap(), "not to scale");
    d.edit(vec![Edit::ScaleSheet { sheet: sid("s"), scale: Some(12.5) }]);
    assert_eq!(d.says("s", "Scale").unwrap(), "1:12.5");
    d.edit(vec![Edit::ScaleSheet { sheet: sid("s"), scale: None }]).views("s", &[50.0, 20.0, 50.0]);
    assert_eq!(d.says("s", "Scale").unwrap(), "1:20, 1:50");
    d.page("t", 210.0, 297.0).edit(vec![typed("t", &[])]).views("t", &[5.0, 100.0, 1.0]);
    assert_eq!(d.says("t", "Scale").unwrap(), "1:1, 1:5, 1:100");
    d.page("u", 210.0, 297.0).edit(vec![typed("u", &[])]).views("u", &[5.0, 100.0, 1.0, 2.0]);
    assert_eq!(d.says("u", "Scale").unwrap(), "as shown");
    // A view taken off the page, or left without its figure, shows nothing.
    d.edit(vec![Edit::Delete { sheet: sid("s"), id: ItemId("s1".into()) }]);
    assert_eq!(d.says("s", "Scale").unwrap(), "1:50");
    d.edit(vec![Edit::DeleteSheet { sheet: sid("figure") }]);
    assert_eq!(d.says("s", "Scale").unwrap(), "not to scale");
}

#[test]
fn the_paper_is_named_or_measured_and_the_drawing_is_the_sheet() {
    let mut d = Drawn::new();
    d.page("s", 420.0, 297.0).edit(vec![typed("s", &[])]);
    assert_eq!((d.says("s", "Paper").unwrap(), d.says("s", "Drawing").unwrap()), ("A3".into(), "Plan s".into()));
    d.edit(vec![cut("s", 500.4, 299.6), Edit::RenameSheet { sheet: sid("s"), name: "Roof".into() }]);
    assert_eq!((d.says("s", "Paper").unwrap(), d.says("s", "Drawing").unwrap()), ("500 × 300".into(), "Roof".into()));
}

/// The strip is lines and labels like any other, so each writer has it, and a DXF file has its words as text.
#[test]
fn every_file_has_the_strip() {
    let mut d = Drawn::new();
    d.page("s", 210.0, 297.0);
    let bare = svg(&Page::of(&d.book, d.sheet("s")).unwrap());
    d.edit(vec![typed("s", &[("number", "A-101")])]);
    let page = Page::of(&d.book, d.sheet("s")).unwrap();
    assert!(page.left_out.is_empty() && page.marks.len() > 8 && svg(&page).len() > bare.len());

    // On the paper, whether the page has views or is a drawing at 1:50 itself.
    for scale in [None, Some(50.0)] {
        d.edit(vec![Edit::ScaleSheet { sheet: sid("s"), scale }]);
        let file = dxf(&d.book, d.sheet("s")).unwrap();
        assert!(file.lost.is_empty(), "{:?}", file.lost);
        let text = std::str::from_utf8(&file.bytes).unwrap();
        let entities = records(text);
        let texts = entities.iter().filter(|r| r.0 == "TEXT");
        let number = texts.into_iter().find(|t| all(t, 1) == ["A-101"]).expect("its number is text");
        assert_eq!(all(number, 67), ["1"], "on the paper");
        // 10 mm in, 130 along the strip and a little; above its lowest row.
        let at = [real(number, 10), real(number, 20)];
        assert!((at[0] - 151.2).abs() < 1e-9 && (at[1] - 22.8).abs() < 1e-9, "{at:?}");
        assert!((real(number, 40) - 5.0).abs() < 1e-9);
    }
}

/// Greek, German, French, Italian and Spanish: a page leaves nothing out, and a DXF file's text reads back as typed.
#[test]
fn words_of_five_languages_are_in_every_file() {
    for words in
        ["Κάτοψη ισογείου, όψη Α", "Außenwände Öl größer", "Façade à l’œil", "Città, perché così", "¿Qué baño?"]
    {
        let mut d = Drawn::new();
        d.page("s", 210.0, 297.0).edit(vec![typed("s", &[("project", words)])]);
        let page = Page::of(&d.book, d.sheet("s")).unwrap();
        assert!(page.left_out.is_empty(), "{words}");
        d.views("s", &[50.0]);
        let label = Body::Note(Note::label(words.into(), p(100.0, 100.0), 250.0));
        d.edit(vec![add("figure", "label", label)]);
        let file = dxf(&d.book, d.sheet("figure")).unwrap();
        let read = read(std::str::from_utf8(&file.bytes).unwrap_or(&text(&file.bytes)), None).unwrap();
        let back = read.items.iter().find_map(|i| if let Body::Note(n) = &i.body { Some(n) } else { None }).unwrap();
        assert!(back.text == words && back.lettered, "{words}: {}", back.text);
        assert!(read.changed.is_empty());
    }
}

/// A painter is told of the strip's parts again only when they say or lie otherwise.
#[test]
fn a_part_of_the_strip_has_a_new_state_only_when_it_differs() {
    let mut d = Drawn::new();
    d.page("s", 210.0, 297.0).edit(vec![typed("s", &[("number", "1"), ("date", "May")])]);
    let states = |d: &Drawn| -> Vec<_> {
        items(&d.book, d.sheet("s")).into_iter().map(|i| (i.meta.id, i.meta.version, i.meta.nonce)).collect()
    };
    let was = states(&d);
    let ids: std::collections::BTreeSet<_> = was.iter().map(|s| &s.0).collect();
    assert_eq!(ids.len(), was.len());
    d.edit(vec![typed("s", &[("number", "2"), ("date", "May")])]);
    assert_eq!(states(&d).iter().zip(&was).filter(|(a, b)| a != b).count(), 1);
    d.edit(vec![cut("s", 297.0, 420.0)]);
    assert!(states(&d).iter().zip(&was).all(|(a, b)| a != b));
    // The cache follows it as it follows an item.
    let mut cache = Cache::default();
    let strip = items(&d.book, d.sheet("s"));
    let before = cache.get(&d.book, &sid("s"), &strip[0]).bounds;
    d.edit(vec![cut("s", 594.0, 420.0)]);
    let strip = items(&d.book, d.sheet("s"));
    assert_ne!(cache.get(&d.book, &sid("s"), &strip[0]).bounds, before);
}

#[test]
fn the_words_are_kept_undone_and_only_for_paper() {
    let mut d = Drawn::new();
    d.page("s", 210.0, 297.0).views("s", &[50.0]);
    let bare = d.book.to_json();
    assert!(!bare.contains("title"), "a book without one is written as before");
    d.edit(vec![typed("s", &[("drawn_by", "EK"), ("revision", "")])]);
    let text = d.book.to_json();
    assert!(text.contains(r#""title":{"drawn_by":"EK"}"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), d.book);
    let empty = text.replace(r#""title":{"drawn_by":"EK"}"#, r#""title":{}"#);
    assert_eq!(Book::from_json(&empty).unwrap().sheets[0].head.title, Some(Title::default()), "a strip to fill in");

    assert!(undo(&mut d.book, &mut d.history, Stamp { nonce: 99, at_ms: 1 }));
    assert_eq!(d.sheet("s").head.title, None);
    let refused = d.try_edit(vec![typed("figure", &[])]);
    assert_eq!(refused, Err(EditError::Invalid("a title block stands on paper")));
    d.edit(vec![Edit::TitleSheet { sheet: sid("figure"), title: None }]);
    // One that a file brought stays in the file and is not drawn.
    let mut figure = d.sheet("figure").clone();
    (figure.head.title, figure.head.rect) = (Some(Title::default()), d.sheet("s").head.rect);
    assert!(items(&d.book, &figure).is_empty());
}
