//! What a change reaches (L5): an edge has moved when it left its own line or circle, and only the parts made from a
//! changed path follow.

use ludwig_book::Point2;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::model::{
    Anchor, Body, Book, By, Definition, How, ItemId, PartId, Path, Pen, SheetId, SheetKind, With,
};
use ludwig_book::reach::Reach;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn plan() -> SheetId {
    SheetId("plan".into())
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

/// A door leaf and its swing: out along the wall, round the hinge at `c` to `to`, and back.
fn door(c: Point2, r: f64) -> path::Path {
    let swing = Span::Arc { center: c, to: p(c.x, c.y + r), ccw: true };
    path::Path::new(c, &[Span::Line { to: p(c.x + r, c.y) }, swing, Span::Line { to: c }], Tol::RESOLUTION).unwrap()
}

fn step(book: &Book, edits: Vec<Edit>) -> Book {
    let mut after = book.clone();
    commit(&mut after, &mut History::default(), edits, Stamp { nonce: 2, at_ms: 0 }).unwrap();
    after
}

fn part(outline: &str) -> Edit {
    let def = Definition {
        name: outline.into(),
        of: plan(),
        outline: iid(outline),
        holes: Vec::new(),
        how: How::Depth(40.0),
        places: vec![Frame::plan(Default::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    Edit::AddPart { id: PartId(outline.into()), def }
}

/// Two doors in one figure, a part made from each.
fn scene() -> Book {
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let add = |id: &str, path| Edit::Add {
        sheet: plan(),
        id: iid(id),
        pen: Pen::default(),
        layer: None,
        body: Body::Path(Path::new(path, 1.0)),
    };
    let edits = vec![
        Edit::AddSheet { id: plan(), name: "Plan".into(), kind: SheetKind::Paper, anchor },
        add("left", door(p(0.0, 0.0), 900.0)),
        add("right", door(p(3000.0, 0.0), 800.0)),
        part("left"),
        part("right"),
    ];
    step(&Book::new("Doors"), edits)
}

/// The spans that moved, and the parts.
fn reached(book: &Book, edits: Vec<Edit>) -> (Vec<usize>, Vec<String>) {
    let reach = Reach::between(book, &step(book, edits), &plan());
    (reach.edges.iter().map(|(_, key)| key.span).collect(), reach.parts.into_iter().map(|p| p.name).collect())
}

fn reshape(id: &str, path: path::Path) -> Edit {
    Edit::Reshape { sheet: plan(), id: iid(id), path }
}

#[test]
fn an_arc_has_moved_when_its_centre_or_its_radius_has() {
    let book = scene();
    let left = vec!["left".to_owned()];
    // A wider leaf: the two straight edges only get longer, the swing is another circle.
    assert_eq!(reached(&book, vec![reshape("left", door(p(0.0, 0.0), 950.0))]), (vec![1], left.clone()));
    // The hinge slid along the wall: the swing has the same radius about another centre, and the far side went along.
    assert_eq!(reached(&book, vec![reshape("left", door(p(50.0, 0.0), 900.0))]), (vec![1, 2], left));
}

#[test]
fn an_edge_that_swings_about_its_end_has_moved() {
    let book = scene();
    let corners = [p(900.0, 0.0), p(0.0, 900.0), p(0.0, 0.0)];
    let to = |c: [Point2; 3]| c.map(|to| Span::Line { to });
    let straight = path::Path::new(p(0.0, 0.0), &to(corners), Tol::RESOLUTION).unwrap();
    let book = step(&book, vec![reshape("left", straight)]);
    // One corner goes up: the edges at it swing about their other ends, the third stays.
    let swung = path::Path::new(p(0.0, 0.0), &to([p(900.0, 100.0), corners[1], corners[2]]), Tol::RESOLUTION).unwrap();
    assert_eq!(reached(&book, vec![reshape("left", swung)]), (vec![0, 1], vec!["left".to_owned()]));
}

#[test]
fn a_path_raised_over_the_rest_is_still_compared_with_itself() {
    let book = scene();
    let raise = Edit::Raise { sheet: plan(), id: iid("left") };
    let both = vec!["left".to_owned(), "right".to_owned()];
    let edits = vec![raise, reshape("left", door(p(0.0, 0.0), 950.0)), reshape("right", door(p(3000.0, 0.0), 850.0))];
    assert_eq!(reached(&book, edits), (vec![1, 1], both));
}

/// What is cut by a part is another solid when that part's drawing changes.
#[test]
fn a_part_made_with_a_reached_one_is_reached_too() {
    let book = scene();
    let right = book.part(&PartId("right".into())).unwrap().def.clone();
    let def = Definition { with: vec![With { by: By::Cut, part: PartId("left".into()) }], ..right };
    let book = step(&book, vec![Edit::SetPart { id: PartId("right".into()), def }]);
    let both = vec!["left".to_owned(), "right".to_owned()];
    assert_eq!(reached(&book, vec![reshape("left", door(p(0.0, 0.0), 950.0))]), (vec![1], both));
    let alone = vec!["right".to_owned()];
    assert_eq!(reached(&book, vec![reshape("right", door(p(3000.0, 0.0), 850.0))]), (vec![1], alone));
}

/// What a part is called and known by changes no solid.
#[test]
fn a_part_that_is_only_described_is_not_reached() {
    use ludwig_book::about::{About, Role};
    let book = scene();
    let left = book.part(&PartId("left".into())).unwrap().def.clone();
    let about = About { role: Some(Role::Wall), ..About::default() };
    let def = Definition { name: "North wall".into(), about, ..left.clone() };
    assert_eq!(reached(&book, vec![Edit::SetPart { id: PartId("left".into()), def }]).1, Vec::<String>::new());
    let def = Definition { how: How::Depth(41.0), ..left };
    assert_eq!(reached(&book, vec![Edit::SetPart { id: PartId("left".into()), def }]).1.len(), 1);
}
