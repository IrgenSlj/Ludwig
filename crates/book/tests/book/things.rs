//! A solid or a line hidden and locked by itself (V555, V556): in the model for all of its views, in a drawing of one's own there alone.

use crate::common::p;
use crate::facts::columns;
use crate::parts::{add, iid, line, pid, st};
use ludwig_book::edit::{Edit, EditError, History, commit, undo};
use ludwig_book::group;
use ludwig_book::model::{Book, Definition, How, ItemId, Place, PlaceId, SheetId};
use ludwig_book::off::{Act, Chosen, Others};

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
    let here = was.places.find(PlaceId(0)).unwrap().frame.clone();
    let moves = |at| was.places.carried(|p| Some(if p.id == PlaceId(at) { here.clone() } else { p.frame.clone() }));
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
    let to = def.places.find(PlaceId(1)).unwrap().frame.clone();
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
        book.hides(&[], item)
    };
    assert!(!hidden(&room.book, "a") && hidden(&room.book, "b"));
    assert_eq!(room.said(), ". . . . . . | . .", "the model is as it was");
    assert_eq!((room.book.things_deep(Some(&page)), room.book.things_deep(None)), (1, 0));
    room.mends(Act::Hide, &solid("columns", 0));
    assert!(!hidden(&room.book, "a"), "and the page does not hear of it");
}
