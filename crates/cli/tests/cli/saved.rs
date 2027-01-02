//! What a file leaves out of a book with views of the solids, as a cut makes it again (10.5): the same book comes back from it.

use crate::bench::{call, opened, pad, wall};
use ludwig_book::format::Texts;
use ludwig_book::model::{Body, Book, GroupId, Item, Place, SheetId};
use ludwig_book::pen::{Colour, Pen};
use ludwig_book::{order::OrderKey, section};

/// Two walls and a bench between them, with a floor plan that looks down on it and a section that sees it behind, both cut.
fn walls() -> Book {
    let mut pad = pad(true);
    wall(&mut pad);
    for (corners, depth, name) in [("[4500,0],[4700,3000]", 2000, "Side"), ("[1000,1500],[2000,2000]", 500, "Bench")] {
        call(&mut pad, "rectangle", &format!(r#"{{"corners":[{corners}]}}"#));
        let outline = pad.book().sheets.last().unwrap().live().last().unwrap().meta.id.clone();
        call(&mut pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":{depth},"holes":[],"name":"{name}"}}"#));
    }
    call(&mut pad, "describe", r#"{"parts":["Wall","Side"],"material":"Oak"}"#);
    call(&mut pad, "floor_plan", r#"{"level":1000,"name":"Plan"}"#);
    call(&mut pad, "section", r#"{"from":[5500,1000],"to":[-500,1000],"name":"Section"}"#);
    opened(&pad.book().to_json())
}

fn view(book: &Book, name: &str) -> usize {
    book.sheets.iter().position(|s| s.head.name == name).unwrap()
}

/// An item without its stamps and its key.
type Drawn<'a> = (&'a str, Pen, Option<f64>, Place, &'a Body);

/// What is drawn, in its order.
fn drawn(book: &Book) -> Vec<(SheetId, Vec<Drawn<'_>>)> {
    fn of(i: &Item) -> Drawn<'_> {
        (&i.meta.id, i.pen(), i.high, i.place, &i.body)
    }
    book.sheets.iter().map(|s| (s.id(), s.live().map(of).collect())).collect()
}

fn same(a: &Book, b: &Book) {
    let names =
        |b: &Book| -> Vec<String> { b.sheets.iter().flat_map(|s| s.live().map(|i| i.meta.id.clone())).collect() };
    assert!(drawn(a) == drawn(b), "{:?}\n{:?}", names(a), names(b));
}

/// How many lines and hatches of cuts there are on a sheet.
fn of_cut(book: &Book, sheet: usize) -> usize {
    let sheet = &book.sheets[sheet];
    sheet.items.iter().filter(|i| section::is_cut(sheet, i)).count()
}

/// Puts a copy of a line there that is a person's own, over all there is.
fn draw(book: &mut Book, sheet: usize, id: &str) {
    let items = &mut book.sheets[sheet].items;
    let mut own = items.iter().rfind(|i| matches!(i.body, Body::Path(_))).unwrap().clone();
    own.meta.id = id.into();
    own.meta.order = OrderKey::between(items.last().map(|i| &i.meta.order), None).unwrap();
    items.push(own);
}

#[test]
fn a_file_leaves_out_what_a_cut_makes_again() {
    let book = walls();
    let text = book.to_saved();
    let bare = Book::from_json(&text).unwrap();
    for name in ["Plan", "Section"] {
        let all: Vec<&str> = book.sheets[view(&book, name)].live().map(|i| &*i.meta.id).collect();
        assert!(
            ["cut/", "fill/", "seen/"].iter().all(|kind| all.iter().any(|id| id.starts_with(kind))),
            "{name}: {all:?}"
        );
        assert_eq!(of_cut(&bare, view(&book, name)), 0, "{name}");
    }
    assert!(text.len() < book.to_json().len());
    let again = opened(&text);
    same(&again, &book);
    assert_eq!(again.to_saved().len(), text.len(), "saved once more it is no longer");
}

/// A line that someone gave a colour stays, and so does one that is named.
#[test]
fn a_line_of_a_cut_that_someone_touched_or_measured_stays() {
    let mut book = walls();
    let (plan, section) = (view(&book, "Plan"), view(&book, "Section"));
    let sheet = &mut book.sheets[section];
    let at = sheet.items.iter().position(|i| i.meta.id.starts_with("seen/")).unwrap();
    sheet.items[at].colour = Colour::parse("#d9951c");
    let coloured = sheet.items[at].meta.id.clone();
    let named = book.sheets[plan].items.iter().find(|i| i.meta.id.starts_with("cut/")).unwrap().meta.id.clone();
    draw(&mut book, plan, "own");
    let own = book.sheets[plan].items.last_mut().unwrap();
    own.tied = Some(GroupId(named.clone()));
    let bare = Book::from_json(&book.to_saved()).unwrap();
    let has = |sheet: usize, id: &str| bare.sheets[sheet].items.iter().any(|i| i.meta.id == id);
    assert!(has(section, &coloured) && of_cut(&bare, section) == 1);
    assert!(has(plan, &named) && of_cut(&bare, plan) < of_cut(&book, plan));
    let again = opened(&book.to_saved());
    let line = again.sheets[section].items.iter().find(|i| i.meta.id == coloured).unwrap();
    assert!(line.colour == book.sheets[section].items[at].colour && of_cut(&again, section) == of_cut(&book, section));
}

/// What a person drew over the lines of a cut, and under others, lies there when the file is opened again.
#[test]
fn what_is_drawn_among_the_lines_of_a_cut_keeps_its_place() {
    let mut book = walls();
    let sheet = view(&book, "Section");
    draw(&mut book, sheet, "over");
    assert!(of_cut(&Book::from_json(&book.to_saved()).unwrap(), sheet) < of_cut(&book, sheet));
    same(&opened(&book.to_saved()), &book);
    // One line of the cut lies over it: what lies under it stays as it is.
    let items = &mut book.sheets[sheet].items;
    let at = items.iter().rposition(|i| i.meta.id.starts_with("seen/")).unwrap();
    let mut line = items.remove(at);
    line.meta.order = OrderKey::between(items.last().map(|i| &i.meta.order), None).unwrap();
    items.push(line);
    same(&opened(&book.to_saved()), &book);
}

/// A save after a change writes the sheet that changed, and the text is the one of a book written whole.
#[test]
fn a_save_writes_anew_only_the_sheets_that_changed() {
    let (mut book, mut texts) = (walls(), Texts::default());
    let sheets = book.sheets.len();
    book.saved_again(&mut texts);
    assert!(sheets > 2 && texts.anew() == sheets, "the first writes all {sheets}: {}", texts.anew());
    assert!(book.saved_again(&mut texts) == book.to_saved() && texts.anew() == 0);
    let plan = view(&book, "Plan");
    draw(&mut book, plan, "own");
    let with = book.saved_again(&mut texts);
    assert!(with.contains("\"own\"") && with == book.to_saved() && texts.anew() == 1, "{}", texts.anew());
    // Another state of the same line, and the sheet without it.
    let own = book.sheets[plan].items.last_mut().unwrap();
    (own.colour, own.meta.version) = (Colour::parse("#d9951c"), own.meta.version + 1);
    let coloured = book.saved_again(&mut texts);
    assert!(coloured != with && coloured == book.to_saved() && texts.anew() == 1);
    book.sheets[plan].items.pop();
    assert!(book.saved_again(&mut texts) == book.to_saved() && texts.anew() == 1);
}
