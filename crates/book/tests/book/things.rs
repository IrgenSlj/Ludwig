//! A solid or a line hidden and locked by itself (V555, V556): in the model for all of its views, in a drawing of one's own there alone.

use crate::common::p;
use crate::facts::columns;
use crate::parts::{add, iid, line, pid, st};
use ludwig_book::edit::{Edit, EditError, History, commit, undo};
use ludwig_book::group;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Book, Definition, How, ItemId, Place, PlaceId, SheetId};
use ludwig_book::off::{Act, Chosen, LeftOut, Others};
use ludwig_book::reach::Reach;

fn plan() -> SheetId {
    SheetId("plan".into())
}

fn solid(part: &str, at: u32) -> Chosen {
    Chosen { solids: vec![(pid(part), PlaceId(at))], ..Chosen::default() }
}

fn lines(sheet: &SheetId, ids: &[&str]) -> Chosen {
    Chosen { items: ids.iter().map(|id| (sheet.clone(), iid(id))).collect(), ..Chosen::default() }
}

/// Each place of a part and each of these lines: `h` hidden, `l` locked, `.` neither.
fn read(book: &Book, ids: &[&str]) -> String {
    let said = |hidden, locked| match (hidden, locked) {
        (true, true) => "hl",
        (true, _) => "h",
        (_, true) => "l",
        _ => ".",
    };
    let part = book.part(&pid("columns")).unwrap();
    let places = part.def.places.iter().map(|at| said(part.hidden(book, at), part.locked(book, at)));
    let on = book.sheet(&plan()).unwrap();
    let items = ids.iter().map(|id| {
        let item = on.item(&iid(id)).unwrap();
        said(item.mark.off.hidden, book.locked(item))
    });
    places.chain(["|"]).chain(items).collect::<Vec<_>>().join(" ")
}

struct Room {
    book: Book,
    history: History,
}

impl Room {
    /// The columns, the door, and a note line of its own on the plan.
    fn new() -> Self {
        let mut room = Self { book: columns(), history: History::default() };
        room.does(vec![add("free", line(&[p(0.0, 0.0), p(9.0, 9.0)]))]).unwrap();
        room
    }

    fn does(&mut self, edits: Vec<Edit>) -> Result<(), EditError> {
        commit(&mut self.book, &mut self.history, edits, st(5)).map(|_| ())
    }

    fn mends(&mut self, what: Act, chosen: &Chosen) -> String {
        let edits = self.book.mend_things(None, what, chosen);
        self.does(edits).unwrap();
        self.said()
    }

    fn said(&self) -> String {
        read(&self.book, &["outline", "free"])
    }

    fn columns(&self) -> Definition {
        self.book.part(&pid("columns")).unwrap().def.clone()
    }
}

#[test]
fn one_of_six_is_hidden_and_its_outline_goes_with_the_last() {
    let mut room = Room::new();
    assert_eq!(room.mends(Act::Hide, &solid("columns", 2)), ". . h . . . | . .");
    assert_eq!(room.mends(Act::Hide, &lines(&plan(), &["outline"])), "h h h h h h | h .", "its outline is all of them");
    let text = room.book.to_json();
    assert_eq!(Book::from_json(&text).unwrap().to_json(), text);
    assert_eq!(read(&Book::from_json(&text).unwrap(), &["outline", "free"]), "h h h h h h | h .", "saved and read");
    undo(&mut room.book, &mut room.history, st(6));
    assert_eq!(room.said(), ". . h . . . | . .");
    assert_eq!(room.mends(Act::Show, &solid("columns", 2)), ". . . . . . | . .");
    assert!(room.book.mend_things(None, Act::Show, &solid("columns", 2)).is_empty(), "all is so already");
}

#[test]
fn alone_twice_goes_back_one_at_a_time_solids_and_lines_together() {
    let mut room = Room::new();
    room.mends(Act::Hide, &solid("columns", 5));
    let mut some = solid("columns", 0);
    some.items = lines(&plan(), &["free"]).items;
    assert_eq!(room.mends(Act::Alone(Others::Hidden), &some), ". h h h h h | . .");
    assert_eq!(room.mends(Act::Alone(Others::Hidden), &lines(&plan(), &["free"])), "h h h h h h | h .");
    assert_eq!(room.book.things_deep(None), 2);
    assert_eq!(room.mends(Act::Back, &Chosen::default()), ". h h h h h | . .");
    assert_eq!(room.mends(Act::Back, &Chosen::default()), ". . . . . h | . .", "what was hidden before stays so");
    assert_eq!(room.mends(Act::SwapHidden, &Chosen::default()), "h h h h h . | . h");
}

#[test]
fn a_locked_solid_stays_where_and_what_it_is_and_says_so() {
    let mut room = Room::new();
    assert_eq!(room.mends(Act::Lock, &solid("columns", 1)), ". l . . . . | l .", "its outline would change it");
    let was = room.columns();
    let locked = Err(EditError::Locked("Column".into()));
    let set = |def| vec![Edit::SetPart { id: pid("columns"), def }];

    assert_eq!(room.does(vec![Edit::DeletePart { id: pid("columns") }]), locked);
    assert_eq!(room.does(set(Definition { how: How::Depth(7.0), ..was.clone() })), locked, "another solid");
    let mut less = was.clone();
    less.places.take(PlaceId(1));
    assert_eq!(room.does(set(less)), locked, "gone from there");
    let here = was.places.find(PlaceId(0)).unwrap().frame;
    let moves = |at| was.places.carried(|p| Some(if p.id == PlaceId(at) { here } else { p.frame }));
    assert_eq!(room.does(set(Definition { places: moves(1).unwrap(), ..was.clone() })), locked, "moved there");

    room.does(set(Definition { places: moves(3).unwrap(), ..was.clone() })).expect("the others are free");
    room.does(set(Definition { name: "Post".into(), ..room.columns() })).expect("it may be called otherwise");
    room.mends(Act::Unlock, &solid("columns", 1));
    room.does(vec![Edit::DeletePart { id: pid("columns") }]).expect("free again");
}

#[test]
fn a_locked_line_refuses_all_but_its_own_lock() {
    let mut room = Room::new();
    assert_eq!(room.mends(Act::Lock, &lines(&plan(), &["free"])), ". . . . . . | . l");
    let moves = |id| vec![Edit::Place { sheet: plan(), id: iid(id), place: Place::IDENTITY }];
    assert!(matches!(room.does(moves("free")), Err(EditError::Locked(_))));
    assert!(matches!(room.does(vec![Edit::Delete { sheet: plan(), id: iid("free") }]), Err(EditError::Locked(_))));
    let mut ids: Vec<ItemId> = vec![iid("free"), iid("outline")];
    let on = room.book.sheet(&plan()).unwrap();
    assert_eq!(group::free(&room.book, on, &mut ids).unwrap(), "1 stays as it is: it is locked");
    assert_eq!(ids, [iid("outline")]);
    room.mends(Act::Hide, &lines(&plan(), &["free"]));
    assert_eq!(room.mends(Act::Free, &lines(&plan(), &["free"])), ". . . . . . | . .");
    room.does(moves("free")).expect("free again");
}

#[test]
fn a_copy_of_what_is_locked_is_free() {
    let mut room = Room::new();
    room.mends(Act::Lock, &solid("columns", 1));
    let mut def = room.columns();
    let to = def.places.find(PlaceId(1)).unwrap().frame;
    let at = def.places.again(PlaceId(1), to).unwrap();
    assert!(!def.places.find(at).unwrap().mark.off.locked);
    assert!(def.places.of_a_copy().iter().all(|at| at.mark.is_none()));
}

#[test]
fn a_drawing_of_ones_own_keeps_what_it_hides_to_itself() {
    let mut room = Room::new();
    let page = SheetId("page".into());
    let body = line(&[p(0.0, 0.0), p(9.0, 9.0)]);
    let on_page = |id: &str| Edit::Add {
        sheet: page.clone(),
        id: iid(id),
        pen: Default::default(),
        layer: None,
        body: body.clone(),
    };
    room.does(vec![on_page("a"), on_page("b")]).unwrap();
    let edits = room.book.mend_things(Some(&page), Act::Alone(Others::Hidden), &lines(&page, &["a"]));
    room.does(edits).unwrap();
    let hidden = |book: &Book, id| {
        let item = book.sheet(&page).unwrap().item(&iid(id)).unwrap();
        book.hides(LeftOut::default(), item)
    };
    assert!(!hidden(&room.book, "a") && hidden(&room.book, "b"));
    assert_eq!(room.said(), ". . . . . . | . .", "the model is as it was");
    assert_eq!((room.book.things_deep(Some(&page)), room.book.things_deep(None)), (1, 0));
    room.mends(Act::Hide, &solid("columns", 0));
    assert!(!hidden(&room.book, "a"), "and the page does not hear of it");
}

/// Of a page drawing with the marks `a` on Walls and `b` on no layer: which are hidden.
fn page_room() -> (Room, SheetId, LayerId) {
    let mut room = Room::new();
    let (page, walls) = (SheetId("page".into()), LayerId("walls".into()));
    let body = line(&[p(0.0, 0.0), p(9.0, 9.0)]);
    let on = |id: &str, layer| Edit::Add {
        sheet: page.clone(),
        id: iid(id),
        pen: Default::default(),
        layer,
        body: body.clone(),
    };
    let def = LayerDef::new("Walls".into());
    room.does(vec![Edit::AddLayer { id: walls.clone(), def }]).unwrap();
    room.does(vec![on("a", Some(walls.clone())), on("b", None)]).unwrap();
    (room, page, walls)
}

fn hidden_on(book: &Book, page: &SheetId) -> Vec<String> {
    let sheet = book.sheet(page).unwrap();
    let out = sheet.live().filter(|i| book.hides(sheet.head.left_out(), i));
    out.map(|i| i.meta.id.clone()).collect()
}

#[test]
fn what_the_model_hides_later_does_not_reach_a_drawing_of_ones_own() {
    let (mut room, page, walls) = page_room();
    let apart = |book: &Book| book.to_json().contains("apart");
    assert!(!apart(&room.book), "a drawing that follows the model says nothing of it");
    let hide = room.book.mend_layers(None, Some(&plan()), Act::Hide, std::slice::from_ref(&walls));
    room.does(hide).unwrap();
    assert!(room.book.layer(&walls).unwrap().def.hidden, "hidden in the model");
    assert_eq!(hidden_on(&room.book, &page), Vec::<String>::new(), "the page keeps how it looked");
    let text = room.book.to_json();
    let again = Book::from_json(&text).unwrap();
    assert!(again == room.book && hidden_on(&again, &page).is_empty(), "saved and read");
    undo(&mut room.book, &mut room.history, st(6));
    assert!(!apart(&room.book) && !room.book.layer(&walls).unwrap().def.hidden, "one step back takes both");
}

#[test]
fn a_layer_hidden_on_a_drawing_of_ones_own_shows_in_the_model() {
    let (mut room, page, walls) = page_room();
    let pick = std::slice::from_ref(&walls);
    let hide = room.book.mend_layers(None, Some(&page), Act::Hide, pick);
    room.does(hide).unwrap();
    assert!(!room.book.layer(&walls).unwrap().def.hidden, "the model is as it was");
    assert_eq!(hidden_on(&room.book, &page), ["a"]);
    let show = room.book.mend_layers(None, Some(&page), Act::Show, pick);
    room.does(show).unwrap();
    assert_eq!(hidden_on(&room.book, &page), Vec::<String>::new());

    // Alone, and back, with what the page hid before.
    let alone = room.book.mend_layers(None, Some(&page), Act::Alone(Others::Hidden), &[]);
    room.does(alone).unwrap();
    assert_eq!((hidden_on(&room.book, &page), room.book.layers_deep(None, Some(&page))), (vec!["a".to_owned()], 1));
    assert_eq!(room.book.layers_deep(None, Some(&plan())), 0);
    let back = room.book.mend_layers(None, Some(&page), Act::Back, &[]);
    room.does(back).unwrap();
    assert_eq!((hidden_on(&room.book, &page), room.book.layers_deep(None, Some(&page))), (Vec::new(), 0));
}

/// The eye in the window of layers works where one is: in the model with all its views, or in a drawing of one's own alone (V555).
#[test]
fn the_eye_hides_in_the_model_from_a_view_of_it_and_there_alone_on_a_page() {
    let (mut room, page, walls) = page_room();
    let pick = std::slice::from_ref(&walls);
    let hidden = |room: &Room| room.book.layer(&walls).unwrap().def.hidden;
    let eye = |room: &mut Room, on: &SheetId, out| {
        let edits = room.book.by_eye(on, pick, out, true);
        room.does(edits).unwrap();
    };
    eye(&mut room, &page, true);
    assert_eq!((hidden(&room), hidden_on(&room.book, &page)), (false, vec!["a".to_owned()]));
    eye(&mut room, &page, false);
    eye(&mut room, &plan(), true);
    assert_eq!((hidden(&room), hidden_on(&room.book, &page)), (true, Vec::new()));
    assert!(room.book.by_eye(&plan(), pick, true, true).is_empty(), "it is so already");
    eye(&mut room, &plan(), false);
    assert!(!hidden(&room));
}

/// A page that keeps its own list from now on looks as it did, so nobody is told that it changed.
#[test]
fn a_page_that_looks_as_it_did_is_not_reached() {
    let (room, page, walls) = page_room();
    let reached = |on: &SheetId| {
        let mut after = room.book.clone();
        let edits = room.book.mend_layers(None, Some(&plan()), Act::Hide, std::slice::from_ref(&walls));
        commit(&mut after, &mut History::default(), edits, st(7)).unwrap();
        assert!(after.sheet(&page).unwrap().head.apart);
        Reach::between(&room.book, &after, on).sheets
    };
    assert_eq!(reached(&plan()), []);
}
