//! A list of parts on a page (K2g): sizes from the drawing alone, rows that say the same counted together, and a place that
//! stays on the paper.

use ludwig_book::about::{About, Props, Role, Said};
use ludwig_book::beside;
use ludwig_book::dxf::dxf;
use ludwig_book::edit::{Edit, History, Stamp, commit, redo, undo};
use ludwig_book::facts::Question;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::level::{LevelDef, LevelId};
use ludwig_book::list::{List, heading, rows, size};
use ludwig_book::model::{
    Anchor, Body, Book, By, Definition, Edge, Half, How, ItemId, PartId, Path, Pen, PlaceId, Rect, SheetId, SheetKind,
    With,
};
use ludwig_book::{Point2, Point3};
use ludwig_material::catalogue::Material;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{self, Span};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn change(book: &mut Book, h: &mut History, edits: Vec<Edit>) {
    commit(book, h, edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();
}

fn add(id: &str, path: path::Path) -> Edit {
    let body = Body::Path(Path::new(path, 1.0));
    Edit::Add { sheet: sid("plan"), id: ItemId(id.into()), pen: Pen::default(), layer: None, body }
}

fn through(points: &[Point2]) -> path::Path {
    let spans: Vec<Span> = points[1..].iter().map(|&to| Span::Line { to }).collect();
    path::Path::new(points[0], &spans, Tol::RESOLUTION).unwrap()
}

/// `long` by `wide`, its first side from the origin to the direction (`c`, `s`).
fn turned(long: f64, wide: f64, (c, s): (f64, f64)) -> path::Path {
    let at = |x: f64, y: f64| p(c * x - s * y, s * x + c * y);
    through(&[at(0.0, 0.0), at(long, 0.0), at(long, wide), at(0.0, wide), at(0.0, 0.0)])
}

fn part(id: &str, outline: &str, depth: f64) -> (String, Definition) {
    let def = Definition {
        name: id.into(),
        of: sid("plan"),
        outline: ItemId(outline.into()),
        holes: vec![],
        how: How::Depth(depth),
        places: vec![Frame::plan(Point3::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: About::default(),
    };
    (id.into(), def)
}

fn made((id, def): (String, Definition)) -> Edit {
    Edit::AddPart { id: PartId(id), def }
}

fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("House"), History::default());
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::default()) };
    let paper = Rect { min: p(0.0, 0.0), max: p(210.0, 297.0) };
    change(
        &mut book,
        &mut h,
        vec![
            sheet("plan", plan),
            sheet("page", Anchor::PAGE),
            Edit::StyleSheet { sheet: sid("page"), paper: None, veil: 0.4, edge: Edge::Cut, rect: Some(paper) },
        ],
    );
    (book, h)
}

fn sized(path: path::Path, change_def: impl FnOnce(&mut Definition), lines: Vec<Edit>) -> Option<[f64; 3]> {
    let (mut book, mut h) = scene();
    let (id, mut def) = part("a", "outline", 100.0);
    change_def(&mut def);
    change(&mut book, &mut h, lines);
    change(&mut book, &mut h, vec![add("outline", path), made((id, def))]);
    size(&book, &book.parts[0])
}

fn near(got: Option<[f64; 3]>, want: [f64; 3]) {
    let got = got.unwrap();
    assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6), "{got:?}, not {want:?}");
}

#[test]
fn a_size_is_that_of_the_outline_along_its_longest_side_whatever_way_it_is_turned() {
    for way in [(1.0, 0.0), (0.0, 1.0), (0.6, 0.8), (-0.8, 0.6)] {
        near(sized(turned(3000.0, 200.0, way), |_| {}, vec![]), [3000.0, 200.0, 100.0]);
        near(sized(turned(200.0, 3000.0, way), |_| {}, vec![]), [3000.0, 200.0, 100.0]);
    }
    let round = path::Path::from_circle(Circle::new(p(50.0, 70.0), 150.0, Tol::RESOLUTION).unwrap(), Tol::RESOLUTION);
    near(sized(round.unwrap(), |_| {}, vec![]), [300.0, 300.0, 100.0]);
    // A side that bends out: a half disc of 500 on a side of 1000.
    let bent = [Span::Line { to: p(1000.0, 0.0) }, Span::Arc { to: p(0.0, 0.0), center: p(500.0, 0.0), ccw: true }];
    near(sized(path::Path::new(p(0.0, 0.0), &bent, Tol::RESOLUTION).unwrap(), |_| {}, vec![]), [1000.0, 500.0, 100.0]);
}

#[test]
fn what_a_line_splits_off_is_not_in_it() {
    let line = |id: &str, a: Point2, b: Point2| add(id, through(&[a, b]));
    let half = |line: &str, left| Half { line: ItemId(line.into()), left };
    // Two lines that lean, met in the outline: what is left has a corner where they meet, at (1500, 1000).
    let lines = || vec![line("up", p(500.0, 0.0), p(1500.0, 1000.0)), line("down", p(1500.0, 1000.0), p(2500.0, 0.0))];
    let box_ = || turned(3000.0, 2000.0, (1.0, 0.0));
    near(sized(box_(), |d| d.halves = vec![half("up", true)], lines()), [2500.0, 2000.0, 100.0]);
    near(sized(box_(), |d| d.halves = vec![half("up", false)], lines()), [2500.0, 2000.0, 100.0]);
    near(sized(box_(), |d| d.halves = vec![half("up", false), half("down", false)], lines()), [2000.0, 1000.0, 100.0]);
    // A disc cut by a line 300 from its centre: the cap is 200 high on a chord of 800.
    let disc = || {
        let circle = Circle::new(p(0.0, 0.0), 500.0, Tol::RESOLUTION).unwrap();
        path::Path::from_circle(circle, Tol::RESOLUTION).unwrap()
    };
    let chord = || vec![line("chord", p(-9.0, 300.0), p(9.0, 300.0))];
    near(sized(disc(), |d| d.halves = vec![half("chord", true)], chord()), [800.0, 200.0, 100.0]);
    near(sized(disc(), |d| d.halves = vec![half("chord", false)], chord()), [1000.0, 800.0, 100.0]);
}

fn door(id: &str, places: usize, fire: Option<&str>) -> Edit {
    let (id, mut def) = part(id, "leaf", 2100.0);
    def.name = "Door 90".into();
    def.places = (0..places).map(|i| Frame::plan(Point3::new(2000.0 * i as f64, 0.0, 0.0))).collect();
    def.about = About {
        role: Some(Role::Door),
        props: Props(fire.map(|f| ("Fire rating".to_owned(), Said::Text(f.into()))).into_iter().collect()),
        ..About::default()
    };
    made((id, def))
}

fn house() -> (Book, History) {
    let (mut book, mut h) = scene();
    let mut wall = part("wall", "wall", 2500.0);
    wall.1.about.role = Some(Role::Wall);
    wall.1.with = vec![With { by: By::Cut, part: PartId("d1".into()) }];
    let edits = vec![
        add("wall", turned(4000.0, 200.0, (1.0, 0.0))),
        add("leaf", turned(900.0, 62.5, (1.0, 0.0))),
        door("d1", 2, Some("EI 30")),
        door("d2", 1, None),
        door("d3", 3, Some("EI 30")),
        made(wall),
    ];
    change(&mut book, &mut h, edits);
    (book, h)
}

#[test]
fn parts_that_say_the_same_are_one_row_and_one_used_in_a_wall_is_still_a_door() {
    let (book, _) = house();
    assert_eq!(
        rows(&book, &Some(Role::Door).into()),
        [
            ["Name", "Count", "Size in mm", "Fire rating"],
            ["Door 90", "5", "900 × 62.5 × 2100", "EI 30"],
            ["Door 90", "1", "900 × 62.5 × 2100", "–"],
        ]
    );
    let all = rows(&book, &None.into());
    assert_eq!(all[0], ["Name", "Count", "Size in mm", "Kind", "Fire rating"]);
    assert_eq!(all[3], ["wall", "1", "4000 × 200 × 2500", "wall", "–"]);
    assert!(rows(&book, &Some(Role::Stair).into()).is_empty());
}

#[test]
fn a_part_joined_with_another_has_no_size_of_its_own() {
    for by in [By::Join, By::Common] {
        let (mut book, mut h) = house();
        let (_, mut def) = part("wall", "wall", 2500.0);
        def.with = vec![With { by, part: PartId("d2".into()) }];
        change(&mut book, &mut h, vec![Edit::SetPart { id: PartId("wall".into()), def }]);
        assert_eq!(rows(&book, &None.into()).last().unwrap()[2], "–");
    }
}

fn list(role: Option<Role>, at: Option<Point2>) -> Edit {
    Edit::ListParts { sheet: sid("page"), of: role.into(), at }
}

/// The words the page lists, and the box of all that is drawn beside it.
fn drawn(book: &Book) -> (Vec<String>, [f64; 4]) {
    let items = beside::items(book, book.sheet(&sid("page")).unwrap());
    let mut words = Vec::new();
    let mut all = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for item in items {
        match item.body {
            Body::Note(n) => words.push(n.text),
            Body::Path(path) => {
                for b in path.path.curves().iter().map(|c| c.bbox()) {
                    all = [all[0].min(b.min.x), all[1].min(b.min.y), all[2].max(b.max.x), all[3].max(b.max.y)];
                }
            }
            _ => {}
        }
    }
    (words, all)
}

#[test]
fn a_page_lists_a_kind_once_follows_the_model_and_keeps_the_list_on_the_paper() {
    let (mut book, mut h) = house();
    change(&mut book, &mut h, vec![list(Some(Role::Door), Some(p(20.0, 280.0)))]);
    let (words, at) = drawn(&book);
    assert_eq!((words[0].as_str(), words.len()), ("Doors", 13));
    assert!((at[0], at[3]) == (20.0, 280.0) && at[1] == 280.0 - 24.0, "{at:?}");
    let before = book.to_json();
    assert_eq!(json::from_str::<Book>(&before).unwrap(), book);

    // The model changes and the list with it; put down again it moves; far out it stays within the margins.
    change(&mut book, &mut h, vec![door("d4", 1, None)]);
    assert!(drawn(&book).0.contains(&"2".to_owned()));
    change(&mut book, &mut h, vec![list(Some(Role::Door), Some(p(500.0, -50.0)))]);
    let (_, at) = drawn(&book);
    assert!((at[2] - 200.0).abs() < 1e-9 && (at[1] - 10.0).abs() < 1e-9, "{at:?}");
    assert_eq!(book.sheet(&sid("page")).unwrap().head.lists.len(), 1);

    // Another kind stands beside it, and says so when there is none.
    change(&mut book, &mut h, vec![list(Some(Role::Stair), Some(p(20.0, 200.0)))]);
    assert_eq!(drawn(&book).0[13..], ["Stairs", "None yet"]);
    change(&mut book, &mut h, vec![list(Some(Role::Door), None)]);
    let left = [List { of: Some(Role::Stair).into(), at: p(20.0, 200.0) }];
    assert_eq!(book.sheet(&sid("page")).unwrap().head.lists, left);
    undo(&mut book, &mut h, Stamp { nonce: 7, at_ms: 1 });
    assert_eq!(drawn(&book).0.len(), 15);
    redo(&mut book, &mut h, Stamp { nonce: 8, at_ms: 1 });
    assert_eq!(drawn(&book).0.len(), 2);

    let refused =
        |book: &mut Book, edit| commit(book, &mut History::default(), vec![edit], Stamp { nonce: 1, at_ms: 1 });
    let on_plan = Edit::ListParts { sheet: sid("plan"), of: None.into(), at: Some(p(0.0, 0.0)) };
    assert!(format!("{:?}", refused(&mut book, on_plan).unwrap_err()).contains("stands on paper"));
    assert!(format!("{:?}", refused(&mut book, list(None, None)).unwrap_err()).contains("no such list"));
}

#[test]
fn a_long_list_is_drawn_smaller_and_goes_out_to_a_file() {
    let (mut book, mut h) = house();
    let many = (0..90).map(|i| {
        let (id, mut def) = part(&format!("p{i}"), "leaf", 100.0 + f64::from(i));
        def.about.role = Some(Role::Beam);
        made((id, def))
    });
    change(&mut book, &mut h, many.collect());
    change(&mut book, &mut h, vec![list(Some(Role::Beam), Some(p(10.0, 287.0)))]);
    let (words, at) = drawn(&book);
    assert_eq!(words.len(), 1 + 3 * 91);
    assert!(at[1] >= 10.0 - 1e-9 && (at[3] - 287.0).abs() < 1e-9, "{at:?}");
    let bytes = dxf(&book, book.sheet(&sid("page")).unwrap()).unwrap().bytes;
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("p89") && text.contains("Beams"));
}

/// A schedule: places with a number, a material or a level of their own are rows of their own, and a list of any question
/// says in its heading what it asked.
#[test]
fn a_list_of_a_question_says_what_it_asked_and_only_what_somebody_said() {
    let (mut book, mut h) = house();
    let mut def = book.part(&PartId("d1".into())).unwrap().def.clone();
    def.about.material = Some(Material::Glass);
    let own = def.places.about(PlaceId(1)).unwrap();
    own.number = Some("D-02".into());
    own.props = Props(vec![("Fire rating".into(), Said::Text("EI 60".into()))]);
    let first = LevelDef { name: "Ground".into(), height: 0.0 };
    change(&mut book, &mut h, vec![Edit::SetPart { id: PartId("d1".into()), def }]);
    let doors = json::from_str::<Question>(r#"{"role":"door"}"#).unwrap();
    assert_eq!(
        rows(&book, &doors),
        [
            ["Number", "Name", "Count", "Size in mm", "Material", "Fire rating"],
            ["–", "Door 90", "1", "900 × 62.5 × 2100", "Glass", "EI 30"],
            ["D-02", "Door 90", "1", "900 × 62.5 × 2100", "Glass", "EI 60"],
            ["–", "Door 90", "1", "900 × 62.5 × 2100", "–", "–"],
            ["–", "Door 90", "3", "900 × 62.5 × 2100", "–", "EI 30"],
        ]
    );
    // What the question fixes is in the heading, and in no column.
    let glass = json::from_str::<Question>(r#"{"material":"LW-GLASS","role":"door"}"#).unwrap();
    assert_eq!(rows(&book, &glass)[0], ["Number", "Name", "Count", "Size in mm", "Fire rating"]);
    assert_eq!(heading(&book, &glass), "Doors: Glass");
    change(&mut book, &mut h, vec![Edit::AddLevel { id: LevelId("g".into()), def: first }]);
    assert_eq!(rows(&book, &doors)[1][5], "Ground");
    let named = json::from_str::<Question>(r#"{"level":"g"}"#).unwrap();
    assert_eq!((heading(&book, &named), named.clone().kept(&book) == named), ("Parts: Ground".into(), true));
    let by_name = json::from_str::<Question>(r#"{"level":"ground"}"#).unwrap();
    assert_eq!(by_name.kept(&book), named, "another name later, and it still finds them");
    let open = json::from_str::<Question>(r#"{"level":"Ground","props":{"Fire rating":null}}"#).unwrap();
    assert_eq!(heading(&book, &open), "Parts: Ground, no Fire rating");

    // On the page beside the list of all doors, kept in the file, and taken off by the same question.
    let put = |at| Edit::ListParts { sheet: sid("page"), of: glass.clone(), at };
    change(&mut book, &mut h, vec![list(Some(Role::Door), Some(p(20.0, 280.0))), put(Some(p(20.0, 200.0)))]);
    assert_eq!(book.sheet(&sid("page")).unwrap().head.lists.len(), 2);
    let text = book.to_json();
    assert!(text.contains(r#"{"of":{"role":"door","material":"LW-GLASS"},"at":[20.0,200.0]}"#), "{text}");
    assert_eq!(json::from_str::<Book>(&text).unwrap(), book);
    change(&mut book, &mut h, vec![put(None)]);
    assert_eq!(book.sheet(&sid("page")).unwrap().head.lists.len(), 1);
}
