//! A drawing that goes leaves its solids standing (V271, ON1): what they are made from stays on its plane, on a sheet that is no
//! drawing any more.

use crate::common::p;
use crate::parts::{add, frame, iid, line, pid, scene, st};
use ludwig_book::edit::{Edit, commit, redo, undo};
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Body, Book, Definition, SheetId, SheetKind, View};
use ludwig_book::pen::Dash;
use ludwig_book::{figures, gone, inspect, json, placed};

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn live(book: &Book, sheet: &str) -> Vec<String> {
    book.sheet(&sid(sheet)).unwrap().live().map(|i| i.meta.id.clone()).collect()
}

fn listed(book: &Book) -> Vec<String> {
    book.sheets.iter().filter(|s| placed::listed(s)).map(|s| s.head.meta.id.clone()).collect()
}

#[test]
fn a_drawing_that_carries_outlines_goes_and_they_stay() {
    let (mut book, mut h) = scene();
    let of = View::whole(sid("plan"), 10.0);
    let notes = |locked| LayerDef {
        name: "Notes".into(),
        kind: None,
        weight: 25,
        dash: Dash::Solid,
        colour: None,
        hidden: false,
        faded: false,
        locked,
        system: None,
        of: None,
    };
    let note = Edit::Add {
        sheet: sid("plan"),
        id: iid("note"),
        pen: Default::default(),
        layer: Some(LayerId("notes".into())),
        body: line(&[p(0.0, 0.0), p(9.0, 9.0)]),
    };
    let edits = vec![
        Edit::AddPart { id: pid("a"), def: frame() },
        Edit::AddPart { id: pid("b"), def: Definition { holes: vec![], ..frame() } },
        Edit::AddLayer { id: LayerId("notes".into()), def: notes(false) },
        note,
        Edit::SetLayer { id: LayerId("notes".into()), def: notes(true) },
        Edit::SheetState { sheet: sid("plan"), hidden: false, locked: true, opacity: 0.5 },
        Edit::Add { sheet: sid("page"), id: iid("view"), pen: Default::default(), layer: None, body: Body::View(of) },
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let was = book.clone();
    let parts = book.parts.clone();
    let shown = |book: &Book| {
        let view = book.sheet(&sid("page")).unwrap().item(&iid("view")).unwrap().clone();
        placed::figure(book, &view).is_some()
    };
    assert!(shown(&book) && !figures::loose(&book).is_empty());

    let goes = gone::drawing(&book, &sid("plan")).unwrap();
    commit(&mut book, &mut h, goes, st(3)).unwrap();
    assert_eq!(live(&book, "plan"), ["outline", "opening"], "locked or on a locked layer, the rest goes");
    assert_eq!((listed(&book), &book.parts), (vec!["page".to_owned()], &parts), "no drawing, and no solid is touched");
    for part in &parts {
        let again = vec![Edit::SetPart { id: part.id(), def: part.def.clone() }];
        commit(&mut book.clone(), &mut Default::default(), again, st(9)).expect("all that it is made from is there");
    }
    assert!(!shown(&book), "a page that showed it is left empty, as by any drawing that is gone");
    assert_eq!(figures::loose(&book), [], "nothing of it is drawn among the solids");
    let head = &book.sheet(&sid("plan")).unwrap().head;
    assert!(!head.locked && !head.hidden && head.kind == SheetKind::Paper);
    let rows = json::to_string(&inspect::sheets(&book, 0));
    assert!(rows.contains(r#""outlines":true"#), "an agent is told: {rows}");

    // It is kept so in the file, and one undo has the drawing back.
    let text = book.to_json();
    let back = Book::from_json(&text).unwrap();
    assert_eq!((&back, back.to_json()), (&book, text));
    assert!(gone::drawing(&book, &sid("plan")).unwrap_err().to_string().contains("goes with the last of them"));
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!((listed(&book), live(&book, "plan")), (listed(&was), live(&was, "plan")));
    assert_eq!(book.sheet(&sid("plan")).unwrap().head.anchor, was.sheet(&sid("plan")).unwrap().head.anchor);
    assert!(shown(&book));

    // The sheet goes with the last of its solids, unless it is the one that is open.
    assert!(redo(&mut book, &mut h, st(5)));
    let one = vec![Edit::DeletePart { id: pid("a") }];
    assert_eq!(gone::emptied(&book, &one, &sid("page")), []);
    let both = vec![Edit::DeletePart { id: pid("a") }, Edit::DeletePart { id: pid("b") }];
    assert_eq!(gone::emptied(&book, &both, &sid("plan")), []);
    assert_eq!(gone::emptied(&book, &both, &sid("page")), [Edit::DeleteSheet { sheet: sid("plan") }]);
}

#[test]
fn a_drawing_without_outlines_goes_whole() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![add("more", line(&[p(0.0, 0.0), p(1.0, 1.0)]))], st(2)).unwrap();
    assert_eq!(gone::drawing(&book, &sid("plan")), Ok(vec![Edit::DeleteSheet { sheet: sid("plan") }]));
    assert_eq!(gone::drawing(&book, &sid("page")), Ok(vec![Edit::DeleteSheet { sheet: sid("page") }]));
}
