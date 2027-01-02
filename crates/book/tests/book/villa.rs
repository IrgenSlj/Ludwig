//! Villa Vergon, the owner's house that comes with Ludwig (V549): a whole project in one light file, with nothing in it but itself.

use ludwig_book::about::Role;
use ludwig_book::file::read;
use ludwig_book::format::clean;
use ludwig_book::model::Book;
use ludwig_book::placed::listed;

const FILE: &[u8] = include_bytes!("../../../../apps/pad/villa-vergon.mies");
/// Bytes it may have: a step over this says what it brings. Its drawings are worked out on opening, so their lines are not in it.
const MOST: usize = 3_100_000;

fn book() -> Book {
    Book::from_json(&read(FILE).expect("a file of Ludwig").book).expect("a book")
}

#[test]
fn the_villa_is_whole_and_light() {
    let file = read(FILE).expect("a file of Ludwig");
    assert!(file.parts.is_empty(), "no picture or talk goes along");
    assert!(FILE.len() < MOST, "{} bytes", FILE.len());
    assert!(file.write().expect("a file") == FILE, "as Ludwig writes it");
    assert_eq!(clean(&file.book).expect("a book").left_out, 0, "nothing deleted is in it");

    let book = book();
    assert_eq!(book.project, "Villa Vergon");
    assert!(book.parts.len() > 380, "{} parts", book.parts.len());
    assert!(book.to_json() == file.book, "letter for letter as Ludwig saves it");
    assert_eq!(book.live_eyes().next().map(|e| &*e.def.name), Some("Home"));
    assert!(book.live_layers().count() > 12 && book.live_grids().count() == 1 && book.live_levels().count() == 3);
}

#[test]
fn it_has_the_sketches_and_the_basic_drawings() {
    let book = book();
    let sheet =
        |name: &str| book.sheets.iter().find(|s| s.head.name == name).unwrap_or_else(|| panic!("no sheet {name}"));
    for n in 1..=9 {
        assert!(sheet(&format!("Sketch {n}")).items.len() > 10, "what was drawn on Sketch {n}");
    }
    for name in ["Floor plan", "Underground plan", "Section, west to east", "South elevation"] {
        assert!(sheet(name).items.is_empty(), "{name}: its lines are worked out from the solids on opening");
    }
    for name in ["Ground floor and south elevation", "Underground and section"] {
        assert_eq!(sheet(name).items.len(), 2, "{name}: two drawings on the page");
    }
    // What the solids are made from lies on sheets of its own, which are no drawings and stand in no list.
    assert_eq!(book.sheets.iter().filter(|s| listed(s)).count(), 15, "nine sketches, four drawings, two pages");
}

/// What a list, a schedule or an agent asks by (V553).
#[test]
fn every_part_says_what_it_is() {
    let book = book();
    for layer in book.live_layers().filter(|l| !["Outlines", "Grid", "Cutting shapes"].contains(&&*l.def.name)) {
        assert!(layer.def.system.is_some(), "{} is in no system", layer.def.name);
    }
    for part in &book.parts {
        let about = &part.def.about;
        // Plates, bolts and sun shading have no role of their own yet.
        let fixing = about
            .layer
            .as_ref()
            .and_then(|l| book.layer(l))
            .is_some_and(|l| ["Steel, plates and bolts", "Sun shading"].contains(&&*l.def.name));
        assert!(about.role.is_some() || fixing, "{} has no role", part.def.name);
        assert!(about.material.is_some() || about.role == Some(Role::Opening), "{} has no material", part.def.name);
        if let Some(of) = &about.part_type {
            let of = book.part_type(of).expect("its type");
            assert_eq!(
                (Some(of.def.size.role()), &of.def.material),
                (about.role, &about.material),
                "{}",
                part.def.name
            );
        }
    }
    assert!(book.part_types.len() > 10 && book.parts.iter().filter(|p| p.def.about.part_type.is_some()).count() > 80);
}

/// It was designed beside another house, with trials on layers of their own: none of that is in the file.
#[test]
fn nothing_of_the_work_around_it_is_left() {
    let text = read(FILE).expect("a file of Ludwig").book;
    for trace in ["79f-", "Option", "image", "/Users", "@"] {
        assert!(!text.contains(trace), "{trace}");
    }
}

/// 7.8: two sketches over the floor plan lay on empty paper, as their 0,0 was 35 m beside the plan's.
#[test]
fn the_sketches_over_the_plan_show_it() {
    let book = book();
    let named = |name: &str| book.sheets.iter().find(|s| s.head.name == name).expect("a sheet of the villa").id();
    for sketch in ["Sketch 1", "Sketch 2"] {
        let seen: Vec<_> = book.shown(&named(sketch)).map(|s| s.head.name.as_str()).collect();
        assert!(seen.contains(&"Floor plan"), "{sketch} lies on {seen:?}");
    }
}
