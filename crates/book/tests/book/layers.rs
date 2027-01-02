//! Layers (R2a): one table in the book, with a look its items follow and what each view leaves out.

use ludwig_book::Point2;
use ludwig_book::cache::Derived;
use ludwig_book::edit::{Edit, EditError, History, LONGEST, Stamp, commit, merge, undo};
use ludwig_book::frame::Frame;
use ludwig_book::hit::{Take, lasso};
use ludwig_book::layer::{Kind, LayerDef, LayerId, Own};
use ludwig_book::model::{Anchor, Body, Book, Item, ItemId, Path, Pen, SheetId, SheetKind, View};
use ludwig_book::pen::{Colour, Dash};
use ludwig_book::reach::Reach;
use ludwig_book::refs::Curves;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

const RED: Colour = Colour(0xc0_2020);

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}

fn plan() -> SheetId {
    SheetId("plan".into())
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

fn lid(id: &str) -> LayerId {
    LayerId(id.into())
}

fn walls() -> LayerDef {
    LayerDef {
        name: "Walls".into(),
        kind: Some(Kind::Wall),
        weight: 50,
        dash: Dash::Dashed,
        colour: Some(RED),
        ..LayerDef::new(String::new())
    }
}

fn line(y: f64) -> Body {
    let to = Point2::new(1000.0, y);
    Body::Path(Path::new(path::Path::new(Point2::new(0.0, y), &[Span::Line { to }], Tol::RESOLUTION).unwrap(), 1.0))
}

fn lay(id: &str, layer: Option<&str>) -> Edit {
    Edit::Lay { sheet: plan(), id: iid(id), layer: layer.map(lid), own: Own::default() }
}

fn set(def: LayerDef) -> Edit {
    Edit::SetLayer { id: lid("walls"), def }
}

/// Two lines on the plan, the first on Walls, and a page with a view of both.
fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Layers"), History::default());
    let sheet =
        |id: &str, anchor| Edit::AddSheet { id: SheetId(id.into()), name: id.into(), kind: SheetKind::Paper, anchor };
    let add = |sheet: &str, id: &str, body| Edit::Add {
        sheet: SheetId(sheet.into()),
        id: iid(id),
        pen: Pen::default(),
        layer: None,
        body,
    };
    let edits = vec![
        sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) }),
        add("plan", "a", line(0.0)),
        add("plan", "b", line(500.0)),
        Edit::AddLayer { id: lid("walls"), def: walls() },
        lay("a", Some("walls")),
        sheet("page", Anchor::PAGE),
        add("page", "view", Body::View(View::whole(plan(), 50.0))),
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn item<'a>(book: &'a Book, sheet: &str, id: &str) -> &'a Item {
    book.sheet(&SheetId(sheet.into())).unwrap().item(&iid(id)).unwrap()
}

fn pen(book: &Book, id: &str) -> Pen {
    book.pen(item(book, "plan", id))
}

/// How many lines the view shows.
fn seen(book: &Book) -> usize {
    Derived::of(book, item(book, "page", "view")).parts.len()
}

#[test]
fn an_item_is_drawn_with_its_layers_look_and_a_change_to_the_layer_is_one_step() {
    let (mut book, mut h) = scene();
    assert_eq!((pen(&book, "a").dash, pen(&book, "a").colour), (Dash::Dashed, Some(RED)));
    assert_eq!(pen(&book, "b"), Pen::default());
    let before = item(&book, "plan", "a").clone();
    commit(&mut book, &mut h, vec![set(LayerDef { colour: None, ..walls() })], st(2)).unwrap();
    assert_eq!(pen(&book, "a").colour, None);
    assert_eq!(*item(&book, "plan", "a"), before, "the item itself did not change");
    assert!(undo(&mut book, &mut h, st(3)));
    assert_eq!(pen(&book, "a").colour, Some(RED));
}

#[test]
fn a_weight_is_a_width_on_paper_whatever_medium_draws_it() {
    let (book, _) = scene();
    let view = Derived::of(&book, item(&book, "page", "view"));
    let ludwig_book::paint::Geom::Path { width, .. } = &view.parts[0].geom else { panic!() };
    assert!((width - 0.5).abs() < 1e-3, "{width}");
}

#[test]
fn only_what_differs_from_the_layer_is_the_items_own() {
    let (mut book, mut h) = scene();
    let layers = pen(&book, "a");
    let restyle = |pen| vec![Edit::Restyle { sheet: plan(), id: iid("a"), pen }];
    commit(&mut book, &mut h, restyle(Pen { dash: Dash::Solid, ..layers }), st(2)).unwrap();
    assert_eq!(item(&book, "plan", "a").on.as_ref().unwrap().own, Own { dash: true, ..Own::default() });
    commit(&mut book, &mut h, vec![set(LayerDef { colour: None, dash: Dash::Dotted, ..walls() })], st(3)).unwrap();
    assert_eq!((pen(&book, "a").dash, pen(&book, "a").colour), (Dash::Solid, None));
    let same = Pen { dash: Dash::Dotted, ..pen(&book, "a") };
    commit(&mut book, &mut h, restyle(same), st(4)).unwrap();
    assert_eq!(
        item(&book, "plan", "a").on.as_ref().unwrap().own,
        Own::default(),
        "the same again, it follows the layer"
    );
}

#[test]
fn leaving_a_layer_or_losing_it_changes_nothing_on_the_drawing() {
    let (mut book, mut h) = scene();
    let was = pen(&book, "a");
    commit(&mut book, &mut h, vec![Edit::DeleteLayer { id: lid("walls") }], st(2)).unwrap();
    assert_eq!(pen(&book, "a"), was);
    assert!(book.layer_of(item(&book, "plan", "a")).is_none());
    assert!(undo(&mut book, &mut h, st(3)));
    commit(&mut book, &mut h, vec![lay("a", None)], st(4)).unwrap();
    assert_eq!((item(&book, "plan", "a").on.clone(), pen(&book, "a")), (None, was));
}

#[test]
fn a_faded_layer_is_drawn_thin_wherever_it_is_shown_and_no_hand_takes_it() {
    let (mut book, mut h) = scene();
    let inks = |book: &Book, sheet: &str, id: &str| -> Vec<u32> {
        Derived::of(book, item(book, sheet, id)).parts.iter().map(|p| p.colour.0 & 0xff).collect()
    };
    let (full, viewed) = (inks(&book, "plan", "a"), inks(&book, "page", "view"));
    assert!(full.iter().chain(&viewed).all(|a| *a == 255));
    let bounds = Derived::of(&book, item(&book, "plan", "a")).bounds;
    assert_eq!(taken(&book), 2);
    commit(&mut book, &mut h, vec![set(LayerDef { faded: true, ..walls() })], st(2)).unwrap();
    assert!(inks(&book, "plan", "a").iter().all(|a| *a == 77), "30 % of its ink");
    assert!(inks(&book, "page", "view").contains(&77), "on paper too");
    assert_eq!(Derived::of(&book, item(&book, "plan", "a")).bounds, bounds, "it is still there");
    assert_eq!(taken(&book), 1);
}

/// How many items of the plan a lasso about all of it takes.
fn taken(book: &Book) -> usize {
    let ring = [(-10.0, -10.0), (1010.0, -10.0), (1010.0, 510.0), (-10.0, 510.0)].map(|(x, y)| Point2::new(x, y));
    lasso(book, book.sheet(&plan()).unwrap(), &ring, Take::Inside).len()
}

#[test]
fn a_hidden_layer_is_neither_seen_nor_picked_and_its_views_still_show_it() {
    let (mut book, mut h) = scene();
    assert_eq!((taken(&book), seen(&book)), (2, 2));
    commit(&mut book, &mut h, vec![set(LayerDef { hidden: true, ..walls() })], st(2)).unwrap();
    let hidden = Derived::of(&book, item(&book, "plan", "a"));
    assert!(hidden.parts.is_empty() && hidden.bounds.is_none());
    assert_eq!((taken(&book), seen(&book)), (1, 2));
}

#[test]
fn a_layer_hidden_in_one_drawing_shows_in_the_others() {
    let (mut book, mut h) = scene();
    let (section, copied) = (SheetId("section".into()), iid("copied"));
    let drawing = Anchor::View { view: "section".into(), frame: Frame::plan(Default::default()) };
    let layer = Some(lid("walls"));
    let edits = vec![
        Edit::AddSheet { id: section.clone(), name: "section".into(), kind: SheetKind::Paper, anchor: drawing },
        Edit::Add { sheet: section.clone(), id: iid("c"), pen: Pen::default(), layer, body: line(0.0) },
        Edit::Add {
            sheet: section.clone(),
            id: copied.clone(),
            pen: Pen::default(),
            layer: None,
            body: Body::View(View::copy(plan())),
        },
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let was = book.to_json();
    assert!(!was.contains("without"), "a drawing that leaves nothing out says nothing of it");
    let mut cache = ludwig_book::cache::Cache::default();
    let mut drawn = |book: &Book, sheet: &SheetId, id: &ItemId| {
        cache.get(book, sheet, book.sheet(sheet).unwrap().item(id).unwrap()).parts.len()
    };
    let mut all = |book: &Book| {
        let (plan, page) = (plan(), SheetId("page".into()));
        [(&plan, &iid("a")), (&plan, &iid("b")), (&section, &iid("c")), (&section, &copied), (&page, &iid("view"))]
            .map(|(sheet, id)| drawn(book, sheet, id))
    };
    assert_eq!((all(&book), taken(&book)), ([1, 1, 1, 2, 2], 2));

    let hide = |sheet: &SheetId, without| Edit::HideLayers { sheet: sheet.clone(), without };
    commit(&mut book, &mut h, vec![hide(&plan(), vec![lid("walls")])], st(3)).unwrap();
    assert_eq!(all(&book), [0, 1, 1, 2, 2], "nor does what is made from that drawing lose it");
    assert_eq!(taken(&book), 1, "no hand takes what is not there to see");
    let before = Book::from_json(&was).unwrap();
    assert_eq!(Reach::between(&before, &book, &plan()).sheets, [], "no other sheet looks different");
    assert_eq!(Reach::between(&before, &book, &section).sheets, [plan()]);
    let again = Book::from_json(&book.to_json()).unwrap();
    assert!(again == book && again.sheet(&plan()).unwrap().head.without == [lid("walls")]);

    commit(&mut book, &mut h, vec![hide(&plan(), vec![]), hide(&section, vec![lid("walls")])], st(4)).unwrap();
    assert_eq!(all(&book), [1, 1, 0, 1, 2], "a block goes by the drawing it is put in");
    commit(&mut book, &mut h, vec![set(LayerDef { hidden: true, ..walls() })], st(5)).unwrap();
    assert_eq!(all(&book), [0, 1, 0, 1, 2], "hidden everywhere is hidden here too");
    let none = commit(&mut book, &mut h, vec![hide(&plan(), vec![lid("none")])], st(6));
    assert_eq!(none, Err(EditError::NoLayer(lid("none"))));
}

#[test]
fn a_view_leaves_out_the_layers_it_names() {
    let (mut book, mut h) = scene();
    let leave = |without| Edit::LeaveOut { sheet: SheetId("page".into()), id: iid("view"), without };
    commit(&mut book, &mut h, vec![leave(vec![lid("walls")])], st(2)).unwrap();
    assert_eq!(seen(&book), 1);
    let gone = commit(&mut book, &mut h, vec![leave(vec![lid("none")])], st(3));
    assert_eq!(gone, Err(EditError::NoLayer(lid("none"))));
}

#[test]
fn a_locked_layer_keeps_its_items_and_can_be_unlocked() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![set(LayerDef { locked: true, ..walls() })], st(2)).unwrap();
    let delete = || vec![Edit::Delete { sheet: plan(), id: iid("a") }];
    assert_eq!(commit(&mut book, &mut h, delete(), st(3)), Err(EditError::Locked("Walls".into())));
    let onto = commit(&mut book, &mut h, vec![lay("b", Some("walls"))], st(3));
    assert_eq!(onto, Err(EditError::Locked("Walls".into())));
    commit(&mut book, &mut h, vec![set(walls())], st(4)).unwrap();
    commit(&mut book, &mut h, delete(), st(5)).unwrap();
}

#[test]
fn a_view_and_a_cached_line_follow_a_change_to_the_layer() {
    let (mut book, mut h) = scene();
    let mut cache = ludwig_book::cache::Cache::default();
    let line = item(&book, "plan", "a").clone();
    let view = item(&book, "page", "view").clone();
    let page = SheetId("page".into());
    let colours = |book: &Book, cache: &mut ludwig_book::cache::Cache| {
        [cache.get(book, &plan(), &line).parts[0].colour, cache.get(book, &page, &view).parts[0].colour]
    };
    let before = colours(&book, &mut cache);
    commit(&mut book, &mut h, vec![set(LayerDef { colour: Some(Colour(0x20_20c0)), ..walls() })], st(2)).unwrap();
    let after = colours(&book, &mut cache);
    assert!(before[0] != after[0] && before[1] != after[1]);
}

#[test]
fn layers_are_saved_and_merged_and_a_book_without_them_is_written_as_before() {
    let (book, _) = scene();
    let again = Book::from_json(&book.to_json()).unwrap();
    assert_eq!(again, book);
    let mut other = Book::new("Layers");
    merge(&mut other, &book);
    assert_eq!(other.layers, book.layers);
    assert!(!Book::new("Plain").to_json().contains("layers"));
    let refused = |def| {
        let (mut book, mut h) = scene();
        commit(&mut book, &mut h, vec![set(def)], st(2)).is_err()
    };
    assert!(refused(LayerDef { name: " ".into(), ..walls() }) && refused(LayerDef { weight: 0, ..walls() }));
}

#[test]
fn a_new_item_on_a_layer_keeps_as_its_own_only_what_its_pen_has_other() {
    let (mut book, mut h) = scene();
    let add = |id: &str, pen, body| Edit::Add { sheet: plan(), id: iid(id), pen, layer: Some(lid("walls")), body };
    let layers = pen(&book, "a");
    let edits = vec![add("c", layers, line(20.0)), add("d", Pen { colour: None, ..layers }, line(30.0))];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let own = |id| item(&book, "plan", id).on.as_ref().unwrap().own;
    assert_eq!((own("c"), own("d")), (Own::default(), Own { colour: true, ..Own::default() }));
    assert_eq!((pen(&book, "c"), pen(&book, "d").colour), (layers, None));
    commit(&mut book, &mut h, vec![set(LayerDef { locked: true, ..walls() })], st(3)).unwrap();
    let onto = commit(&mut book, &mut h, vec![add("e", layers, line(40.0))], st(4));
    assert_eq!(onto, Err(EditError::Locked("Walls".into())));
}

#[test]
fn what_a_mark_is_made_from_gives_its_drawn_pen_and_its_live_layer() {
    let (mut book, mut h) = scene();
    let ink = book.ink(item(&book, "plan", "a"));
    assert_eq!((ink.pen, ink.layer), (pen(&book, "a"), Some(lid("walls"))));
    commit(&mut book, &mut h, vec![Edit::DeleteLayer { id: lid("walls") }], st(2)).unwrap();
    let after = book.ink(item(&book, "plan", "a"));
    assert_eq!((after.pen, after.layer), (ink.pen, None));
}

#[test]
fn the_curves_to_pick_are_those_that_show_there() {
    let (mut book, mut h) = scene();
    let count = |book: &Book| {
        let figure = book.sheet(&plan()).unwrap();
        let Body::View(view) = &item(book, "page", "view").body else { panic!() };
        [Curves::shown(book, figure, Tol::RESOLUTION), Curves::through(book, view, figure, Tol::RESOLUTION)]
            .map(|c| c.len())
    };
    assert_eq!(count(&book), [2, 2]);
    commit(&mut book, &mut h, vec![set(LayerDef { hidden: true, ..walls() })], st(2)).unwrap();
    assert_eq!(count(&book), [1, 2], "hidden in the model, still on the page");
    let leave = Edit::LeaveOut { sheet: SheetId("page".into()), id: iid("view"), without: vec![lid("walls")] };
    commit(&mut book, &mut h, vec![set(walls()), leave], st(3)).unwrap();
    assert_eq!(count(&book), [2, 1]);
}

#[test]
fn a_changed_layer_reaches_the_sheets_that_look_different() {
    let (book, _) = scene();
    let page = SheetId("page".into());
    let reached = |book: &Book, edit, on: &SheetId| {
        let mut after = book.clone();
        commit(&mut after, &mut History::default(), vec![edit], st(9)).unwrap();
        Reach::between(book, &after, on).sheets
    };
    assert_eq!(reached(&book, set(LayerDef { colour: None, ..walls() }), &plan()), std::slice::from_ref(&page));
    assert_eq!(reached(&book, set(LayerDef { colour: None, ..walls() }), &page), [plan()]);
    assert_eq!(reached(&book, set(LayerDef { hidden: true, ..walls() }), &plan()), [], "a page keeps its own choice");
    assert_eq!(reached(&book, set(LayerDef { hidden: true, ..walls() }), &page), [plan()]);
    assert_eq!(
        reached(&book, set(LayerDef { faded: true, ..walls() }), &plan()),
        std::slice::from_ref(&page),
        "thin on paper too"
    );
    assert_eq!(reached(&book, set(LayerDef { name: "Outer walls".into(), ..walls() }), &page), []);
    let (mut book, mut h) = scene();
    let leave = Edit::LeaveOut { sheet: page.clone(), id: iid("view"), without: vec![lid("walls")] };
    commit(&mut book, &mut h, vec![leave], st(2)).unwrap();
    assert_eq!(reached(&book, set(LayerDef { colour: None, ..walls() }), &plan()), [], "left out there");
    assert_eq!(
        reached(&book, Edit::DeleteLayer { id: lid("walls") }, &plan()),
        [page],
        "a deleted one is left out no more"
    );
}

/// A name of thousands of letters fills every list it stands in (2.66): a new one is refused, one from an older file stays and can be worked on.
#[test]
fn a_name_has_an_end() {
    let (mut book, mut h) = scene();
    let (long, most) = ("n".repeat(LONGEST + 1), "é".repeat(LONGEST));
    let rename = |name: &str| Edit::RenameSheet { sheet: plan(), name: name.into() };
    let mut set_name = |book: &mut Book, edit: Edit| commit(book, &mut h, vec![edit], Stamp { nonce: 9, at_ms: 9 });
    for edit in [rename(&long), set(LayerDef { name: long.clone(), ..walls() })] {
        let why = set_name(&mut book, edit).unwrap_err().to_string();
        assert_eq!(why, "a name has at most 200 characters");
    }
    set_name(&mut book, rename(&most)).unwrap();
    let mut old = Book::from_json(&book.to_json().replace(&most, &long)).unwrap();
    assert_eq!(old.sheet(&plan()).unwrap().head.name, long);
    set_name(&mut old, Edit::SheetState { sheet: plan(), hidden: true, locked: false, opacity: 1.0 }).unwrap();
    set_name(&mut old, rename("Plan")).unwrap();
}
