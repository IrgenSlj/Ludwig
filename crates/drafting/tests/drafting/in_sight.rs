//! A window has only those drawings cut that are in sight; the others follow when they are opened, or when someone reads the whole book.

use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use crate::section_line::{cut, rig, run, widen};
use ludwig_book::edit::{Edit, follower};
use ludwig_book::json;
use ludwig_book::model::{Body, ItemId, Path, SheetId};
use ludwig_book::section::{Built, views};
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{self, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Command, Pane};
use std::cell::RefCell;
use std::rc::Rc;

const BOOK: u32 = 16;
const MORE: u32 = 64;

/// The views an engine was asked for, each time that it was for any.
type Asked = Rc<RefCell<Vec<Vec<String>>>>;

/// A window with the frame's figure in hand and three sections of it, which the engine has not cut since the frame is 1100 wide.
fn window() -> (Rig, Asked) {
    let mut r = rig();
    for name in ["A", "B", "C"] {
        run(&mut r, "section", &format!(r#"{{"from":[0,700],"to":[1200,700],"name":"{name}"}}"#)).unwrap();
    }
    let asked = Asked::default();
    let host = asked.clone();
    r.pad.cuts_what_shows();
    r.pad.follow_with(follower(move |book, asked| {
        let of = |ids: &[SheetId]| ids.iter().map(|id| book.sheet(id).unwrap().head.name.clone()).collect();
        match asked {
            None => host.borrow_mut().push(vec!["all".into()]),
            Some(asked) => host.borrow_mut().extend(asked.views.as_deref().map(of)),
        }
        let wanted = |id: &SheetId| asked.is_none_or(|a| a.views.as_ref().is_some_and(|views| views.contains(id)));
        let cuts = cut(book).into_iter().filter(|cut| wanted(&cut.sheet)).collect();
        Some(Built { cuts, ..Built::default() })
    }));
    widen(&mut r, 1100.0);
    asked.borrow_mut().clear();
    (r, asked)
}

fn id(r: &Rig, name: &str) -> String {
    views(r.pad.book()).find(|(s, ..)| s.head.name == name).unwrap().0.head.meta.id.clone()
}

/// How long the bar is in each of the sections.
fn bars(r: &Rig) -> [Option<f64>; 3] {
    ["A", "B", "C"].map(|name| {
        let item = r.pad.book().sheet(&SheetId(id(r, name))).unwrap().live().next()?;
        let Body::Path(path) = &item.body else { panic!() };
        Some(path.path.spans().map(|s| s.to().x).fold(0.0, f64::max))
    })
}

fn opens(r: &mut Rig, name: &str) -> u32 {
    let to = if name == "frame" { name.into() } else { id(r, name) };
    let select = json::from_str(&format!(r#"{{"do":"select","sheet":"{to}"}}"#)).unwrap();
    r.pad.command(select).unwrap().bits()
}

#[test]
fn a_drawing_is_cut_when_it_is_opened_and_no_other_is() {
    let (mut r, asked) = window();
    assert_eq!(bars(&r), [None; 3], "a change cuts none that nobody sees");
    let revision = r.pad.revision();
    let effects = opens(&mut r, "A");
    assert_eq!((bars(&r), effects & BOOK), ([Some(1100.0), None, None], 0), "nothing of it is anyone's change");
    assert_eq!((asked.take(), r.pad.revision()), (vec![vec!["A".into()]], revision + 1));
    opens(&mut r, "frame");
    opens(&mut r, "A");
    // A build for tests asks once more whether the engine still says the same.
    assert!(asked.take().iter().all(|views| *views == ["A"]) && r.pad.revision() == revision + 1, "it is still right");

    opens(&mut r, "frame");
    widen(&mut r, 1300.0);
    assert_eq!(bars(&r), [Some(1100.0), None, None]);
    opens(&mut r, "A");
    widen_in(&mut r, 1400.0);
    assert_eq!(bars(&r), [Some(1400.0), None, None], "one that is open goes with each change");
}

/// The same from a section, where the outline is not at hand.
fn widen_in(r: &mut Rig, to: f64) {
    let back = r.pad.active_sheet().0.clone();
    r.pad.beside(0, Some(SheetId(back.clone())));
    opens(r, "frame");
    widen(r, to);
    r.cmd(&format!(r#"{{"do":"select","sheet":"{back}"}}"#));
    r.pad.beside(0, None);
}

#[test]
fn undo_and_redo_leave_each_drawing_right_wherever_it_was_cut() {
    let (mut r, _) = window();
    widen(&mut r, 1200.0);
    opens(&mut r, "A");
    opens(&mut r, "frame");
    widen(&mut r, 1300.0);
    opens(&mut r, "B");
    opens(&mut r, "A");
    assert_eq!(bars(&r), [Some(1300.0), Some(1300.0), None]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(bars(&r), [Some(1200.0), Some(1300.0), None], "the one that is open");
    opens(&mut r, "B");
    assert_eq!(bars(&r)[1], Some(1200.0), "and the other as soon as it is");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"redo"}"#);
    r.cmd(r#"{"do":"redo"}"#);
    for name in ["A", "B", "C"] {
        opens(&mut r, name);
    }
    assert_eq!(bars(&r), [Some(1300.0); 3]);
}

#[test]
fn what_lies_beside_the_drawing_in_hand_is_in_sight_too() {
    let (mut r, asked) = window();
    let b = SheetId(id(&r, "B"));
    r.pad.beside(1, Some(b.clone()));
    r.pad.comes_in_sight(&b);
    assert_eq!(bars(&r), [None, Some(1100.0), None]);
    widen(&mut r, 1300.0);
    assert_eq!(bars(&r), [None, Some(1300.0), None]);
    r.pad.beside(1, None);
    asked.take();
    widen(&mut r, 1400.0);
    assert_eq!(
        (bars(&r)[1], asked.take()),
        (Some(1300.0), vec![vec![]]),
        "where the others stand is all that is asked"
    );
}

/// A window that shows 3D alone has a sheet in hand all the same, which nobody sees until 3D is left.
#[test]
fn the_sheet_in_hand_is_out_of_sight_while_3d_is() {
    let (mut r, _) = window();
    widen(&mut r, 1300.0);
    opens(&mut r, "A");
    let a = r.pad.active_sheet().clone();
    r.cmd(r#"{"do":"in_view","space":true}"#);
    r.cmd(r#"{"do":"undo"}"#);
    r.pad.follow();
    assert_eq!(bars(&r), [Some(1300.0), None, None], "3D is in hand");
    r.cmd(r#"{"do":"in_view","space":false}"#);
    assert_eq!(bars(&r), [Some(1100.0), None, None], "it is as soon as 3D is left");

    r.cmd(r#"{"do":"in_view","space":true}"#);
    r.pad.beside(0, Some(a));
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(bars(&r), [Some(1300.0), None, None], "it lies beside 3D, and is in sight");
}

#[test]
fn the_engine_that_has_just_come_and_who_saves_the_book_bring_up_what_is_behind() {
    let (mut r, _) = window();
    opens(&mut r, "A");
    widen_in(&mut r, 1500.0);
    let first = r.pad.follow().bits();
    assert_eq!((first & MORE, bars(&r)), (0, [Some(1500.0), None, None]), "nothing in sight is behind");
    let mut seen = Vec::new();
    loop {
        let effects = r.pad.follow_all().bits();
        seen.push(bars(&r).iter().flatten().count());
        assert_eq!(effects & BOOK, 0);
        if effects & MORE == 0 {
            break;
        }
    }
    assert_eq!(seen, [2, 3], "one in a go, and then there are no more");
    assert_eq!(r.pad.follow_all().bits() & MORE, 0);
}

/// What a program read stays as it is when the person opens another drawing, so all are kept up while it works here.
#[test]
fn a_program_reads_all_drawings_as_they_are() {
    let (mut r, _) = window();
    let said = r.pad.answer(r#"{"ask":"read"}"#).0;
    assert!(said.contains(r#""book":"#));
    assert_eq!(bars(&r), [Some(1100.0); 3]);
    let revision = r.pad.revision();
    opens(&mut r, "C");
    opens(&mut r, "frame");
    assert_eq!(r.pad.revision(), revision);
    widen(&mut r, 1200.0);
    assert_eq!(bars(&r), [Some(1200.0); 3]);
    r.cmd(r#"{"do":"ai","tab":"mcp"}"#);
    r.pad.answer(r#"{"ask":"read"}"#);
    r.cmd(r#"{"do":"ai","tab":"none"}"#);
    widen(&mut r, 1300.0);
    assert_eq!(bars(&r), [Some(1200.0); 3], "it has left");
}

/// A view is placed by what it shows, which may be out of sight until then.
#[test]
fn a_drawing_that_is_placed_on_a_page_is_cut_before() {
    for by_hand in [false, true] {
        let (mut r, _) = window();
        r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
        assert_eq!(bars(&r), [None; 3]);
        let b = id(&r, "B");
        if by_hand {
            r.cmd(r#"{"do":"pick","tool":"place_view"}"#);
        } else {
            run(&mut r, "place_view", &format!(r#"{{"figure":"{b}","scale":50,"middle":[105,150]}}"#)).unwrap();
        }
        assert_eq!(bars(&r)[1], Some(1100.0), "by hand: {by_hand}");
    }
    let (mut r, _) = window();
    opens(&mut r, "B");
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    let b = id(&r, "B");
    run(&mut r, "place_view", &format!(r#"{{"figure":"{b}","scale":50,"middle":[105,150]}}"#)).unwrap();
    let page = r.pad.active_sheet().clone();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, sid("frame").0));
    widen(&mut r, 1300.0);
    assert_eq!(bars(&r)[1], Some(1100.0));
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, page.0));
    assert_eq!(bars(&r)[1], Some(1300.0), "a page shows what is placed on it");
}

/// A drawing that takes the engine more than one go: it shows what it did until it is done, and is in sight whole when it comes.
#[test]
fn a_heavy_drawing_comes_in_goes_and_is_placed_when_it_is_there() {
    let (mut r, _) = window();
    let goes = Rc::new(RefCell::new(2));
    let left = goes.clone();
    r.pad.follow_with(follower(move |book, asked| {
        let wanted = |id: &SheetId| asked.is_none_or(|a| a.views.as_ref().is_some_and(|views| views.contains(id)));
        let mut cuts: Vec<_> = cut(book).into_iter().filter(|cut| wanted(&cut.sheet)).collect();
        if asked.is_some_and(|a| a.effort.is_some()) && !cuts.is_empty() && *left.borrow() > 0 {
            *left.borrow_mut() -= 1;
            cuts.clear();
        }
        Some(Built { cuts, ..Built::default() })
    }));
    let first = opens(&mut r, "A");
    assert_eq!((bars(&r)[0], first & MORE), (None, MORE), "the press is answered before it is there");
    let empty = r.pad.view();
    assert_eq!((r.pad.follow().bits() & MORE, bars(&r)[0]), (MORE, None));
    assert_eq!(r.pad.view(), empty, "nothing moves until then");
    assert_eq!((r.pad.follow().bits() & (MORE | BOOK), bars(&r)[0]), (0, Some(1100.0)));
    let came = r.pad.view();
    assert_ne!(came, empty);
    opens(&mut r, "frame");
    *goes.borrow_mut() = 1;
    widen(&mut r, 1300.0);
    assert_eq!(bars(&r)[0], Some(1100.0));
    opens(&mut r, "A");
    assert_eq!(bars(&r)[0], Some(1100.0), "what it showed last stands meanwhile");
    r.pad.follow();
    assert_eq!(bars(&r)[0], Some(1300.0));
}

/// A file leaves out what a cut makes again, and the engine comes after the page. What a person drew there is no reason to show that alone.
#[test]
fn a_drawing_with_a_line_of_one_s_own_is_in_sight_whole_when_the_engine_comes_after_it() {
    let (mut r, _) = window();
    let a = SheetId(id(&r, "A"));
    let own = path::Path::new(Point2::new(0.0, 200.0), &[Span::Line { to: Point2::new(150.0, 200.0) }], TOL).unwrap();
    let (pen, body) = (r.pad.style().pen, Body::Path(Path::new(own, 1.0)));
    commit(&mut r, vec![Edit::Add { sheet: a.clone(), id: ItemId("own".into()), pen, layer: None, body }]);
    let book = r.pad.book().to_json();
    let opened = |engine: bool| {
        let (mut r, _) = window();
        if !engine {
            r.pad.follow_with(follower(|_, _| None::<Built>));
        }
        r.pad.command(Command::Load { book: book.clone() }).unwrap();
        r.pad.command(Command::Select { sheet: a.0.clone() }).unwrap();
        let mut beside = Pane::default();
        beside.resize(300.0, 200.0);
        beside.show(&r.pad, &a.0);
        beside.take_scene(&r.pad);
        (r, beside)
    };
    let comes = |r: &mut Rig| {
        r.pad.follow_with(follower(|book, _| Some(Built { cuts: cut(book), ..Built::default() })));
        r.pad.follow();
    };
    let (whole, whole_beside) = opened(true);
    let (mut r, mut beside) = opened(false);
    assert_ne!(r.pad.view(), whole.pad.view(), "its own line alone is there");
    comes(&mut r);
    beside.take_scene(&r.pad);
    assert_eq!((r.pad.view(), beside.view()), (whole.pad.view(), whole_beside.view()));

    // The one beside is worked in before they come.
    let (mut r, mut beside) = opened(false);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.pad.work_in(&mut beside);
    comes(&mut r);
    assert_eq!((r.pad.active_sheet(), r.pad.view()), (&a, whole.pad.view()));

    let (mut r, _) = opened(false);
    r.cmd(r#"{"do":"pan_view","dx":-60,"dy":40}"#);
    let moved = r.pad.view();
    comes(&mut r);
    assert_eq!(r.pad.view(), moved, "a hand was on it");
}
