//! The building's grid (A3, V228): named lines, one record of the project, whose lines keep their keys.

use crate::parts::st;
use ludwig_book::Point2;
use ludwig_book::edit::{Edit, EditError, History, commit, merge, undo};
use ludwig_book::grid::{Binds, GridDef, GridId, Row, name, steps};
use ludwig_book::inspect::Changes;
use ludwig_book::model::Book;

fn gid(id: &str) -> GridId {
    GridId(id.into())
}

fn laid(across: &str, up: &str) -> GridDef {
    let mut def = GridDef::new(Point2::new(1000.0, 500.0), 0.0);
    def.lay(Row::Across, &steps(across).unwrap());
    def.lay(Row::Up, &steps(up).unwrap());
    def
}

/// Each line as its name, place and key.
fn said(def: &GridDef, row: Row) -> Vec<(String, f64, u32)> {
    def.row(row).iter().map(|l| (l.name.clone(), l.place, l.key)).collect()
}

#[test]
fn steps_are_read_as_they_are_typed() {
    assert_eq!(steps("6000 6000 4500").unwrap(), [0.0, 6000.0, 12000.0, 16500.0]);
    assert_eq!(steps("3x4750.5 1000").unwrap(), [0.0, 4750.5, 9501.0, 14251.5, 15251.5]);
    assert_eq!(steps("").unwrap(), [0.0], "one line alone");
    for wrong in ["6000 -1", "0", "x", "0x500", "2x", "abc", "NaN", "inf", "200x1", "1e400"] {
        assert_eq!(steps(wrong), None, "{wrong}");
    }
    assert_eq!(steps("199x1").unwrap().len(), 200);
}

#[test]
fn names_go_on_by_themselves_without_i_and_o() {
    let up = |n| name(Row::Up, n);
    assert_eq!([up(0), up(7), up(8), up(13), up(23), up(24), up(25)], ["A", "H", "J", "P", "Z", "AA", "AB"]);
    assert_eq!([name(Row::Across, 0), name(Row::Across, 11)], ["1", "12"]);
}

#[test]
fn a_line_keeps_its_key_through_new_steps_and_lines_between() {
    let mut def = laid("6000 6000", "5000");
    let key = def.line(" b ").unwrap().1.key;
    def.lay(Row::Across, &steps("4000 4000 4000").unwrap());
    let across = [("1".into(), 0.0, 1), ("2".into(), 4000.0, 2), ("3".into(), 8000.0, 3), ("4".into(), 12000.0, 6)];
    assert_eq!(said(&def, Row::Across), across);
    def.add(Row::Up, "A1", 2500.0);
    def.change(key, |l| (l.name, l.place) = ("Rear".into(), 5200.0));
    assert_eq!(said(&def, Row::Up), [("A".into(), 0.0, 4), ("A1".into(), 2500.0, 7), ("Rear".into(), 5200.0, key)]);
    def.remove(7);
    def.lay(Row::Up, &steps("5200 1000").unwrap());
    assert_eq!(said(&def, Row::Up).last().unwrap(), &("C".into(), 6200.0, 8), "no key is given again");
}

#[test]
fn a_grid_is_kept_changed_removed_and_taken_back() {
    let (mut book, mut h) = (Book::new("Grid"), History::default());
    assert!(!book.to_json().contains("grid"), "a book without one keeps its bytes");
    let bare = book.clone();
    commit(&mut book, &mut h, vec![Edit::AddGrid { id: gid("g"), def: laid("6000", "5000") }], st(1)).unwrap();
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);
    assert_eq!(Changes::between(&bare, &book, "none").grid, ["1", "2", "A", "B"]);

    let first = book.clone();
    let mut def = book.live_grid().unwrap().def.clone();
    def.change(2, |l| (l.place, l.held) = (6500.0, true));
    def.binds = Binds::All;
    commit(&mut book, &mut h, vec![Edit::SetGrid { id: gid("g"), def: def.clone() }], st(2)).unwrap();
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);
    assert_eq!(Changes::between(&first, &book, "none").grid, ["2"]);
    commit(&mut book, &mut h, vec![Edit::DeleteGrid { id: gid("g") }], st(3)).unwrap();
    assert!(book.live_grid().is_none());
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!(book.live_grid().unwrap().def, def);

    let mut other = bare;
    assert!(merge(&mut other, &book) >= 1);
    assert_eq!(other.live_grid().unwrap().def, def);
}

#[test]
fn a_grid_that_cannot_be_is_refused() {
    let (mut book, mut h) = (Book::new("Grid"), History::default());
    let good = laid("6000", "5000");
    commit(&mut book, &mut h, vec![Edit::AddGrid { id: gid("g"), def: good.clone() }], st(1)).unwrap();
    let was = book.clone();
    let mut refused = |edit: Edit, why: &str| {
        let e = commit(&mut book, &mut h, vec![edit], st(2)).unwrap_err();
        assert!(e.to_string().contains(why), "{e}");
        assert_eq!(book, was);
    };
    refused(Edit::AddGrid { id: gid("two"), def: good.clone() }, "another grid has that name");
    let mut with = |change: &dyn Fn(&mut GridDef), why: &str| {
        let mut def = good.clone();
        change(&mut def);
        refused(Edit::SetGrid { id: gid("g"), def }, why);
    };
    with(&|d| d.change(2, |l| l.place = 0.0), "at one place");
    with(&|d| d.change(2, |l| l.place = f64::NAN), "needs a place");
    with(&|d| d.change(2, |l| l.name = "a".into()), "has that name");
    with(&|d| d.change(2, |l| l.name = " ".into()), "needs a name");
    with(&|d| d.change(2, |l| l.key = 1), "one key");
    with(&|d| d.turned = f64::INFINITY, "an angle");
    with(&|d| (d.across, d.up) = (Vec::new(), Vec::new()), "needs a line");
    let gone = commit(&mut book, &mut h, vec![Edit::DeleteGrid { id: gid("x") }], st(2)).unwrap_err();
    assert_eq!(gone, EditError::NoGrid(gid("x")));
}
