//! The 3D module as the page meets it: the frame's figure and part go in as a book, and facts, meshes, matrices and
//! picks come out.

use ludwig_book::dress::{Dress, Style};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::eye::{EyeDef, EyeId, Stand};
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{
    Anchor, Body, Book, By, Definition, How, ItemId, PartId, Path, Pen, PlaceId, SheetId, SheetKind, With,
};
use ludwig_book::placed::Seen;
use ludwig_book::section::{Asked, Built, Shows, Side};
use ludwig_book::walk::{Rail, Walk};
use ludwig_book::{Point2, Point3, Vec3};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{self, Span};
use ludwig_solid_web::{Host, Move, Through};
use serde_json::{Value, json};

fn edit(book: &mut Book, edits: Vec<Edit>) {
    commit(book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 0 }).unwrap();
}

fn rectangle([x0, y0]: [f64; 2], [x1, y1]: [f64; 2]) -> path::Path {
    let spans = [(x1, y0), (x1, y1), (x0, y1), (x0, y0)].map(|(x, y)| Span::Line { to: Point2::new(x, y) });
    path::Path::new(Point2::new(x0, y0), &spans, Tol::RESOLUTION).unwrap()
}

fn plan() -> SheetId {
    SheetId("plan".into())
}

fn add(sheet: &str, id: &str, path: path::Path) -> Edit {
    let body = Body::Path(Path::new(path, 1.0));
    Edit::Add { sheet: SheetId(sheet.into()), id: ItemId(id.into()), pen: Pen::default(), layer: None, body }
}

fn frame(holes: &[&str], places: Vec<Frame>) -> Definition {
    let holes = holes.iter().map(|id| ItemId((*id).into())).collect();
    Definition {
        name: "Frame".into(),
        of: plan(),
        outline: ItemId("outline".into()),
        holes,
        how: How::Depth(90.0),
        places: places.into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    }
}

/// The frame in two places, beside a page and marks no part is made from.
fn book() -> Book {
    let mut book = Book::new("Frame");
    let places = [0.0, 1350.0].map(|x| Frame::plan(Point3::new(x, 0.0, 0.0))).to_vec();
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let sheet =
        |id: &str, anchor| Edit::AddSheet { id: SheetId(id.into()), name: id.into(), kind: SheetKind::Paper, anchor };
    let edits = vec![
        sheet("plan", anchor),
        add("plan", "outline", rectangle([0.0, 0.0], [1200.0, 1450.0])),
        add("plan", "opening", rectangle([110.0, 200.0], [1090.0, 1380.0])),
        add("plan", "note", rectangle([0.0, 0.0], [5.0, 5.0])),
        sheet("page", Anchor::PAGE),
        add("page", "border", rectangle([0.0, 0.0], [210.0, 297.0])),
        Edit::AddPart { id: PartId("frame".into()), def: frame(&["opening"], places) },
    ];
    edit(&mut book, edits);
    book
}

fn follow(host: &mut Host, book: &Book) -> Value {
    serde_json::from_str(&host.follow(book.of_parts().to_json().as_bytes()).unwrap()).unwrap()
}

fn opened() -> (Host, Book) {
    let (mut host, book) = (Host::default(), book());
    follow(&mut host, &book);
    host.turn(Move::of(3, 800.0, 600.0, 0.0).unwrap());
    host.turn(Move::of(4, 0.0, 0.0, 0.0).unwrap());
    (host, book)
}

fn numbers(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
}

#[test]
fn the_page_reads_a_part_its_measures_and_how_they_were_made() {
    let (mut host, mut book) = (Host::default(), book());
    let read = follow(&mut host, &book);
    let volume = read["parts"][0]["volume"].as_f64().unwrap();
    assert!((volume - 52_524_000.0).abs() < 1e-6, "{volume}");
    let mut row = read["parts"][0].clone();
    row["volume"] = json!("read above");
    row["area"].take();
    assert_eq!(
        row,
        json!({"id": "frame", "name": "Frame", "anew": true, "places": [0, 1], "size": [1200.0, 1450.0, 90.0],
            "volume": "read above", "area": null, "measured": "brep", "checked": true})
    );
    // Only what changed is built again. A part that cannot be built says why, and the page still has its row.
    assert_eq!(follow(&mut host, &book)["parts"][0]["anew"], false);
    edit(&mut book, vec![Edit::Delete { sheet: plan(), id: ItemId("opening".into()) }]);
    let row = follow(&mut host, &book)["parts"][0].clone();
    assert_eq!((&row["refused"], &row["anew"], row.get("volume")), (&json!("path_gone"), &json!(true), None));
    assert!(row["why"].as_str().unwrap().starts_with("Frame: path opening"), "{row}");
    assert!(host.mesh(0).is_empty() && host.mesh(7).is_empty() && host.looks().len() == 47 * 4);
}

#[test]
fn a_book_that_does_not_read_leaves_the_solids() {
    let (mut host, _) = opened();
    let was = host.mesh(0);
    assert!(host.follow(b"{").is_err() && host.follow(&[0xff]).is_err());
    assert_eq!(host.mesh(0), was);
}

#[test]
fn the_mesh_is_whole_and_its_corners_carry_their_normals() {
    let (host, _) = opened();
    let bytes = host.mesh(0);
    let [corners, indices, ends] =
        std::array::from_fn(|i| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()) as usize);
    assert_eq!(bytes.len(), 12 + corners * 24 + indices * 4 + ends * 12);
    // Ten faces: eight walls of four corners, and two ends of eight. Twenty-four edges.
    assert_eq!((corners, ends), (8 * 4 + 2 * 8, 48));
    let floats = numbers(&bytes[12..12 + corners * 24]);
    for corner in floats.chunks(6) {
        assert!((0.0..=1200.0).contains(&corner[0]) && (0.0..=1450.0).contains(&corner[1]), "{corner:?}");
        assert_eq!(corner[3..].iter().map(|n| n * n).sum::<f32>(), 1.0);
    }
    let from = 12 + corners * 24;
    let index = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap()) as usize;
    assert!(bytes[from..from + indices * 4].chunks(4).all(|b| index(b) < corners));
}

/// A command in hand asks what a click would take: a corner to the last digit when one is near, else only the line of sight.
#[test]
fn a_point_of_the_screen_gives_its_line_of_sight_and_the_corner_near_it() {
    let (mut host, _) = opened();
    // The plan as it is drawn: a px is as much of the model everywhere, and the eye stands nowhere.
    host.turn(Move::of(5, 0.0, 0.0, 0.0).unwrap());
    host.turn(Move::Fit);
    let ask = |x: f64, y: f64, px: f64| serde_json::from_str::<Value>(&host.sight(x, y, px)).unwrap();
    let free = ask(400.0, 5.0, 8.0);
    assert_eq!((&free["away"], &free["caught"], &free["at"]), (&Value::Null, &Value::Null, &Value::Null));
    assert_eq!(free["eye"], json!([0.0, 0.0, 1.0]));
    let (scale, from) = (free["mm_per_px"].as_f64().unwrap(), free["through"].clone());
    let of = |v: &Value, k: usize| v[k].as_f64().unwrap();
    // Where the first frame's far left corner shows, two px beside it: the head of the frame, 90 up, and not its foot.
    let (x, y) = (400.0 - of(&from, 0) / scale, 5.0 + (of(&from, 1) - 1450.0) / scale);
    let near = ask(x + 1.5, y + 1.5, 8.0);
    assert_eq!((&near["caught"], &near["at"]), (&json!("corner"), &json!([0.0, 1450.0, 90.0])));
    assert_eq!(ask(x + 1.5, y + 1.5, 1.0)["caught"], Value::Null, "farther than asked");
    // In perspective the eye stands somewhere.
    host.turn(Move::of(5, 4.0, 0.0, 0.0).unwrap());
    let there: Value = serde_json::from_str(&host.sight(400.0, 300.0, 8.0)).unwrap();
    assert!(there["away"].as_f64().unwrap() > 1000.0, "{there}");
}

/// The page keeps how a view stands before it moves it on, and goes back by the same way (V238).
#[test]
fn a_view_goes_back_to_how_it_stood() {
    let (mut host, _) = opened();
    let (keep, back) = (Move::of(9, 0.0, 0.0, 0.0).unwrap(), Move::of(10, 0.0, 0.0, 0.0).unwrap());
    let mut stood = Vec::new();
    for turn in [30.0, 60.0] {
        stood.push(host.stand());
        host.turn(keep);
        host.turn(keep);
        host.turn(Move::of(7, turn, 0.0, 0.0).unwrap());
    }
    while let Some(was) = stood.pop() {
        host.turn(back);
        assert_eq!(host.stand(), was);
    }
    let first = host.stand();
    host.turn(back);
    assert_eq!(host.stand(), first, "there is none before the first");
}

#[test]
fn the_view_moves_and_the_face_under_the_pointer_is_named() {
    let (mut host, _) = opened();
    let looks = numbers(&host.looks());
    assert_eq!(
        looks.len(),
        2 * 44 + 47,
        "one for each place, the model, the light, whether it is soft and from above, the outline, whether it is cut open, the picture, how the edges are, whether the ground is seen, and how what is far fades"
    );
    assert_eq!(looks[looks.len() - 5..looks.len() - 3], [1.0, 0.0], "the ground is seen, and nothing fades");
    let pick = |host: &Host, x: f64, y: f64| -> Value {
        let text = host.pick(x, y, 6.0);
        if text.is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap() }
    };
    // Straight down: the plan as it is drawn, the two frames side by side in the middle.
    host.turn(Move::of(0, -120.0, 1600.0, 0.0).unwrap());
    host.turn(Move::Fit);
    let (left, right) = (pick(&host, 75.0, 300.0), pick(&host, 725.0, 300.0));
    // With the point of its top that the line of sight meets, and the way out of it there: what lies behind is hidden.
    let [x, y, z] = [0, 1, 2].map(|i| left["at"][i].as_f64().unwrap());
    assert!((x - 70.4).abs() < 0.1 && y == 725.0 && z == 90.0, "{x} {y} {z}");
    assert_eq!(left["out"], json!([0.0, 0.0, 1.0]));
    assert_eq!((&left["part"], &left["name"]), (&json!("frame"), &json!("Frame")));
    assert_eq!((&left["place"], &left["face"]), (&json!(0), &json!("top")));
    assert_eq!(right["place"], 1);
    assert_eq!(pick(&host, 400.0, 5.0), Value::Null);
    // A window to the right takes the one that lies wholly in it, the same one to the left the other as well.
    let within = |a: [f64; 2], b: [f64; 2]| -> Value { serde_json::from_str(&host.within(a, b)).unwrap() };
    let [first, second] = [0, 1].map(|n| json!({"part": "frame", "place": n}));
    assert_eq!(within([1.0, 1.0], [725.0, 599.0]), json!([first]));
    assert_eq!(within([725.0, 599.0], [1.0, 1.0]), json!([first, second]));
    assert_eq!(within([398.0, 1.0], [402.0, 5.0]), json!([]));
    // Low from the front, the outline's own first edge.
    host.turn(Move::of(0, 0.0, -360.0, 0.0).unwrap());
    let front = pick(&host, 200.0, 300.0);
    assert_eq!((&front["face"], &front["item"], &front["span"]), (&json!("side"), &json!("outline"), &json!(0)));
    // The places to look from, by the number of the page's key: the last two are in perspective, and there is no seventh.
    let before = host.looks();
    let stands: Vec<Vec<f32>> = (0..6)
        .map(|n| {
            host.turn(Move::of(5, f64::from(n), 0.0, 0.0).unwrap());
            numbers(&host.looks())
        })
        .collect();
    let perspective = |looks: &Vec<f32>| [3, 7, 11].iter().any(|&w| looks[w] != 0.0);
    assert_eq!(stands.iter().map(perspective).collect::<Vec<_>>(), [false, false, false, false, true, true]);
    assert!((0..5).all(|n| stands[n] != stands[n + 1]));
    assert_eq!((Move::of(5, 6.0, 0.0, 0.0), Move::of(5, 0.5, 0.0, 0.0)), (None, None));
    host.turn(Move::of(5, 1.0, 0.0, 0.0).unwrap());
    assert_eq!(pick(&host, 200.0, 300.0)["face"], json!("side"), "the front shows the outline's first edge");
    assert_eq!(host.looks(), before, "and is the view the drags above led to");
    // Moved off the screen by a pan, and back in the middle by a fit.
    host.turn(Move::of(1, 5000.0, 0.0, 0.0).unwrap());
    assert_eq!(pick(&host, 200.0, 300.0), Value::Null);
    host.turn(Move::Fit);
    assert_eq!(pick(&host, 200.0, 300.0), front);
    let was = host.looks();
    host.turn(Move::of(2, 400.0, 300.0, 2.0).unwrap());
    assert_ne!(host.looks(), was);
    host.turn(Move::Fit);
    let was = host.looks();
    host.turn(Move::of(7, 30.0, 15.0, 0.0).unwrap());
    assert_ne!(host.looks(), was, "turned by degrees, as typed");
    host.turn(Move::of(7, -30.0, -15.0, 0.0).unwrap());
    assert_eq!(host.looks(), was, "and back");
    assert_eq!(Move::of(18, 0.0, 0.0, 0.0), None);
}

/// Everything in sight is the lines too, which the session has and tells (2.32): beside a solid, and alone.
#[test]
fn a_line_far_from_the_solids_is_brought_into_sight_with_them() {
    let told = |ends: [f32; 6]| ends.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
    let (mut host, _) = opened();
    // From above, 800 by 600 px: the solids alone, then with a line 20 m east of them.
    host.turn(Move::of(5, 0.0, 0.0, 0.0).unwrap());
    let shows = |host: &Host, x: f64, y: f64| {
        let sight: Value = serde_json::from_str(&host.sight(0.0, 0.0, 0.0)).unwrap();
        let of = |k: usize| sight["through"][k].as_f64().unwrap();
        let scale = sight["mm_per_px"].as_f64().unwrap();
        let at = [(x - of(0)) / scale, (of(1) - y) / scale];
        (0.0..=800.0).contains(&at[0]) && (0.0..=600.0).contains(&at[1])
    };
    assert!(shows(&host, 0.0, 0.0) && !shows(&host, 22_000.0, 500.0));
    host.lines(&told([20_000.0, 500.0, 0.0, 22_000.0, 500.0, 0.0]));
    host.turn(Move::Fit);
    assert!(shows(&host, 0.0, 0.0) && shows(&host, 2550.0, 1450.0) && shows(&host, 22_000.0, 500.0));
    // A place to look from has them in sight as well, and each view its own.
    host.turn(Move::of(1, 5000.0, 0.0, 0.0).unwrap());
    host.turn(Move::of(5, 0.0, 0.0, 0.0).unwrap());
    assert!(shows(&host, 0.0, 0.0) && shows(&host, 22_000.0, 500.0));
    host.lines(&[]);
    host.turn(Move::Fit);
    assert!(!shows(&host, 22_000.0, 500.0), "and none that went");
    // With no solid at all they fill the view.
    let mut bare = Host::default();
    follow(&mut bare, &Book::new("Lines"));
    bare.turn(Move::of(3, 800.0, 600.0, 0.0).unwrap());
    bare.lines(&told([20_000.0, 0.0, 0.0, 22_000.0, 500.0, 0.0]));
    bare.turn(Move::of(5, 0.0, 0.0, 0.0).unwrap());
    assert!(shows(&bare, 20_000.0, 0.0) && shows(&bare, 22_000.0, 500.0) && !shows(&bare, 0.0, 0.0));
    let sight: Value = serde_json::from_str(&bare.sight(0.0, 0.0, 0.0)).unwrap();
    assert!(sight["mm_per_px"].as_f64().unwrap() < 4.0, "2 m fill 800 px");
}

/// Four views of a split window: each is moved on its own, over one set of solids.
#[test]
fn each_view_keeps_its_own_place_over_the_same_solids() {
    let (mut host, mut book) = opened();
    let looks: Vec<Vec<u8>> = (0..4)
        .map(|n| {
            host.look(n);
            host.turn(Move::Resize { width: 400.0, height: 300.0 });
            host.turn(Move::of(5, n as f64, 0.0, 0.0).unwrap());
            host.looks()
        })
        .collect();
    assert!((0..3).all(|n| looks[n] != looks[n + 1]));
    host.look(2);
    assert_eq!(host.looks(), looks[2]);
    host.turn(Move::of(0, 10.0, 0.0, 0.0).unwrap());
    host.look(1);
    assert_eq!(host.looks(), looks[1], "turning one moves no other");
    edit(
        &mut book,
        vec![Edit::AddEye {
            id: EyeId("e".into()),
            def: EyeDef {
                name: "A".into(),
                stand: json::from_str(&host.stand()).ok().unwrap(),
                dress: Dress::default(),
                without: Vec::new(),
                walk: None,
                folder: None,
            },
        }],
    );
    follow(&mut host, &book);
    assert_eq!(host.looks(), looks[1], "nor does a change of the book");
}

/// A view kept in the book is looked from by its place in the report, on whatever screen, and one that went is not.
#[test]
fn a_view_is_kept_and_looked_from_again() {
    let (mut host, mut book) = opened();
    host.turn(Move::of(5, 4.0, 0.0, 0.0).unwrap());
    host.turn(Move::of(0, 30.0, 12.0, 0.0).unwrap());
    let stand = json::from_str::<Stand>(&host.stand()).ok().unwrap();
    assert!(stand.perspective);
    host.dress(Some(Dress { style: Style::Xray, ..Dress::default() }));
    let looks = host.looks();
    let dress = Dress { style: Style::Xray, ..Dress::default() };
    let def = EyeDef { name: "Street".into(), stand, dress, without: Vec::new(), walk: None, folder: None };
    edit(&mut book, vec![Edit::AddEye { id: EyeId("e".into()), def }]);
    host.turn(Move::of(5, 0.0, 0.0, 0.0).unwrap());
    host.dress(Some(Dress::default()));
    let report = follow(&mut host, &book);
    assert_eq!((&report["views"], &report["parts"][0]["anew"]), (&json!(["Street"]), &json!(false)));
    assert_ne!(host.looks(), looks);
    host.turn(Move::of(6, 0.0, 0.0, 0.0).unwrap());
    assert_eq!(host.looks(), looks);
    edit(&mut book, vec![Edit::DeleteEye { id: EyeId("e".into()) }]);
    assert_eq!(follow(&mut host, &book)["views"], json!([]));
    host.turn(Move::of(6, 0.0, 0.0, 0.0).unwrap());
    assert_eq!(host.looks(), looks, "a view that is gone moves nothing");
}

/// A view is a camera (4.3): its lens, its upright lines, its format, and the layers it leaves out, which are not picked either.
#[test]
fn a_view_looks_through_a_camera_and_leaves_layers_out() {
    let (mut host, mut book) = opened();
    let roof = LayerId("roof".into());
    let second = book.parts[0].def.places.get(1).unwrap().id;
    let mut def = book.parts[0].def.clone();
    def.lay(Some(second), Some(&roof));
    let new = Edit::AddLayer { id: roof, def: LayerDef::new("Roof".into()) };
    let id = book.parts[0].id();
    edit(&mut book, vec![new, Edit::SetPart { id, def }]);
    follow(&mut host, &book);
    let ask = |host: &mut Host, to: &str| -> Result<Value, String> {
        let to = (!to.is_empty()).then(|| json::from_str(to).unwrap());
        host.camera(to).map(|said| serde_json::from_str(&said).unwrap())
    };
    let parallel = json!({"upright": false, "without": [], "layers": ["roof"]});
    assert_eq!(ask(&mut host, "").unwrap(), parallel, "without a lens");
    host.turn(Move::of(5, 4.0, 0.0, 0.0).unwrap());
    let usual = json!({"lens": 28.0, "upright": false, "without": [], "layers": ["roof"]});
    assert_eq!(ask(&mut host, "").unwrap(), usual);
    let whole = numbers(&host.looks());
    assert_eq!(whole[whole.len() - 9..whole.len() - 7], [800.0, 600.0], "the picture fills the window");

    let set = ask(&mut host, r#"{"lens":50,"upright":true,"format":[1,1],"without":["roof"]}"#).unwrap();
    assert_eq!((&set["lens"], &set["upright"], &set["without"]), (&json!(50.0), &json!(true), &json!(["roof"])));
    let looks = numbers(&host.looks());
    let cover = |looks: &[f32]| [looks[38], looks[82]].map(|n| n >= 0.0);
    assert_eq!((cover(&whole), cover(&looks)), ([true, true], [true, false]), "the second place is not painted");
    assert_eq!(looks[looks.len() - 9..looks.len() - 7], [600.0, 600.0]);
    let kept = json::from_str::<Stand>(&host.stand()).ok().unwrap();
    assert_eq!((kept.lens, kept.upright, kept.format), (50.0, true, Some([1.0, 1.0])));

    // The model changes: the view shows what it is now, and leaves the layer out still.
    let mesh = host.mesh(0);
    let mut thicker = book.parts[0].def.clone();
    thicker.how = How::Depth(120.0);
    let id = book.parts[0].id();
    edit(&mut book, vec![Edit::SetPart { id, def: thicker }]);
    follow(&mut host, &book);
    assert_ne!(host.mesh(0), mesh);
    assert_eq!(cover(&numbers(&host.looks())), [true, false]);
    let looks = numbers(&host.looks());
    let why = ask(&mut host, r#"{"lens":2}"#).unwrap_err();
    assert!(why.contains("8 to 1200"), "{why}");
    assert_eq!(numbers(&host.looks()), looks, "refused, nothing changes");
    host.turn(Move::of(4, 4.0, 0.0, 0.0).unwrap());
    assert_eq!(ask(&mut host, "").unwrap()["without"], json!(["roof"]), "a fit is no other camera");
    host.turn(Move::of(5, 4.0, 0.0, 0.0).unwrap());
    assert_eq!(ask(&mut host, "").unwrap(), usual, "a place to look from is always alike");
}

/// A scene that goes along (4.5) stands where it begins until it is sent on its way, and says how long that takes and what it meets.
#[test]
fn a_walk_is_told_and_gone() {
    let (mut host, mut book) = opened();
    let way = [Span::Line { to: Point2::new(3000.0, 700.0) }];
    let way = path::Path::new(Point2::new(-3000.0, 700.0), &way, Tol::RESOLUTION).unwrap();
    let stand = Stand::new(Point3::new(0.0, 0.0, 0.0), [180.0, 0.0], 3000.0, true);
    let by = Rail::Line { on: plan(), line: ItemId("way".into()), eye: 45.0, back: false };
    let walk = EyeDef { walk: Some(Walk { by, pace: 2.0 }), ..EyeDef::new("In", stand) };
    let eye = |id: &str, def| Edit::AddEye { id: EyeId(id.into()), def };
    edit(&mut book, vec![add("plan", "way", way), eye("a", EyeDef::new("Still", stand)), eye("b", walk)]);
    follow(&mut host, &book);
    let told = |host: &Host, i: usize| serde_json::from_str::<Value>(&host.walk(i)).unwrap();
    assert_eq!((told(&host, 0), told(&host, 9)), (Value::Null, Value::Null), "it stands still, or there is none");
    let said = told(&host, 1);
    assert_eq!((&said["seconds"], &said["far"]), (&json!(4.0), &json!(6000.0)));
    assert_eq!((said["meets"][0]["name"].as_str(), said["meets"][0]["far"].as_f64()), (Some("Frame"), Some(3000.0)));

    // The middle of the view is 3 m before the eye, which looks ahead.
    let eye = |host: &Host| {
        let Stand { middle, turn, .. } = json::from_str(&host.stand()).ok().unwrap();
        assert_eq!(turn, 180.0);
        [(middle.x - 3000.0).round(), middle.y.round(), middle.z.round()]
    };
    host.turn(Move::of(6, 1.0, 0.0, 0.0).unwrap());
    assert_eq!(eye(&host), [-3000.0, 700.0, 45.0], "where it begins");
    host.turn(Move::of(16, 1.0, 0.0, 0.0).unwrap());
    host.turn(Move::of(13, 0.5, 0.0, 0.0).unwrap());
    assert_eq!(eye(&host), [0.0, 700.0, 45.0]);
    // The layer of what is in the way is left out: it is in no way any more.
    let roof = LayerId("roof".into());
    let mut def = book.parts[0].def.clone();
    let places: Vec<PlaceId> = def.places.iter().map(|p| p.id).collect();
    places.into_iter().for_each(|place| def.lay(Some(place), Some(&roof)));
    let mut open = book.eye(&EyeId("b".into())).unwrap().def.clone();
    open.without = vec![roof.clone()];
    let new = Edit::AddLayer { id: roof, def: LayerDef::new("Roof".into()) };
    let id = book.parts[0].id();
    edit(&mut book, vec![new, Edit::SetPart { id, def }, Edit::SetEye { id: EyeId("b".into()), def: open }]);
    follow(&mut host, &book);
    assert_eq!(told(&host, 1)["meets"], json!([]));
    edit(&mut book, vec![Edit::Delete { sheet: plan(), id: ItemId("way".into()) }]);
    follow(&mut host, &book);
    assert_eq!(told(&host, 1), json!({}), "its line is gone");
    host.turn(Move::of(6, 1.0, 0.0, 0.0).unwrap());
}

/// A circle is one curve of the drawing, though its side is made in halves: no line shows where they join, and a pick
/// names it as one.
#[test]
fn a_round_opening_shows_as_one() {
    let (mut host, mut book) = opened();
    let circle = Circle::new(Point2::new(600.0, 700.0), 400.0, Tol::RESOLUTION).unwrap();
    let path = path::Path::from_circle(circle, Tol::RESOLUTION).unwrap();
    let arcs = path.spans().count();
    edit(&mut book, vec![Edit::Reshape { sheet: plan(), id: ItemId("opening".into()), path }]);
    follow(&mut host, &book);
    let bytes = host.mesh(0);
    let [corners, indices, ends] =
        std::array::from_fn(|i| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()) as usize);
    let lines = numbers(&bytes[12 + corners * 24 + indices * 4..]);
    assert_eq!(lines.len(), ends * 3);
    // The outline's four upright edges, and none of the circle's.
    let upright = lines.chunks(6).filter(|l| l[2] != l[5]).count();
    assert_eq!(upright, 4);
    // Seen at a slant from above, the far side of the opening.
    host.turn(Move::of(0, -75.0, 100.0, 0.0).unwrap());
    host.turn(Move::Fit);
    let side = |x: i32, y: i32| -> Option<Value> {
        let text = host.pick(f64::from(x), f64::from(y), 6.0);
        let read: Value = serde_json::from_str(&text).ok()?;
        (read["face"] == "side" && read["item"] == "opening").then_some(read)
    };
    let picks: Vec<Value> =
        (0..80).flat_map(|x| (0..60).map(move |y| (10 * x, 10 * y))).filter_map(|(x, y)| side(x, y)).collect();
    assert!(!picks.is_empty() && arcs > 1);
    let of = |p: &Value| p["span"].as_u64().unwrap();
    assert!(picks.iter().all(|p| of(p) == of(&picks[0])), "{:?}", picks[0]);
}

#[test]
fn one_part_fills_the_view_and_one_that_is_not_there_is_all_of_them() {
    let (mut host, mut book) = opened();
    let far = frame(&[], vec![Frame::plan(Point3::new(20_000.0, 0.0, 0.0))]);
    edit(&mut book, vec![Edit::AddPart { id: PartId("far".into()), def: far }]);
    follow(&mut host, &book);
    host.turn(Move::of(5, 0.0, 0.0, 0.0).unwrap()); // from above
    let all = host.looks();
    let amid =
        |host: &Host| serde_json::from_str::<Value>(&host.pick(400.0, 300.0, 6.0)).map(|v| v["part"].clone()).ok();
    assert_eq!(amid(&host), None, "nothing lies between the two");
    let mut near = |id: &str| {
        let picked = format!(r#"{{"solids":[{{"part":"{id}"}}],"lines":[]}}"#);
        let there = host.name(&json::from_str(&picked).unwrap());
        host.turn(if there == 0 { Move::Fit } else { Move::Near });
        (amid(&host), host.looks() == all)
    };
    assert_eq!(near("far"), (Some(json!("far")), false));
    assert!(near("gone").1, "one that is not there");
    assert_eq!(Move::of(18, 1.0, 0.0, 0.0), None, "a number that no move has");
}

#[test]
fn the_page_hands_over_no_more_of_the_book_than_the_parts_need() {
    let book = book();
    let least = book.of_parts();
    let items: Vec<&str> = least.sheets.iter().flat_map(|s| &s.items).map(|i| i.meta.id.as_str()).collect();
    assert_eq!((least.sheets.len(), items), (1, vec!["outline", "opening"]));
    // The whole book gives the same solids.
    let (mut few, mut all) = (Host::default(), Host::default());
    let read = [&least, &book].map(|b| b.to_json());
    assert_eq!(few.follow(read[0].as_bytes()), all.follow(read[1].as_bytes()));
    assert_eq!(few.mesh(0), all.mesh(0));
    // A part taken out keeps its record in the whole book, and gives its name to no other.
    let mut book = book;
    let sill = Definition { name: "Sill".into(), ..frame(&[], vec![Frame::plan(Default::default())]) };
    let edits =
        vec![Edit::DeletePart { id: PartId("frame".into()) }, Edit::AddPart { id: PartId("sill".into()), def: sill }];
    edit(&mut book, edits);
    let read: Value = serde_json::from_str(&all.follow(book.to_json().as_bytes()).unwrap()).unwrap();
    assert_eq!((read["parts"].as_array().unwrap().len(), &read["parts"][0]["name"]), (1, &json!("Sill")));
    assert_eq!(follow(&mut few, &book), read);
}

#[test]
fn it_cuts_the_sections_and_the_view_still_hears_what_is_new() {
    let (mut host, mut book) = (Host::default(), book());
    let id = SheetId("section".into());
    let level = Frame::plan(Point3::new(0.0, 0.0, 40.0));
    let shows = Shows { seen: Seen::Section, beyond: false, hidden: false };
    edit(&mut book, vec![Edit::AddView { id: id.clone(), name: "Section 1".into(), frame: level, shows }]);
    let cut = |host: &mut Host, book: &Book| {
        let text = host.cut(book.of_parts().to_json().as_bytes()).unwrap().to_owned();
        Built::of_bytes(&text).unwrap().cuts
    };
    let first = cut(&mut host, &book);
    assert_eq!((first.len(), &first[0].sheet, first[0].loops.len()), (1, &id, 4), "two rings in two places");
    assert_eq!(first[0].loops[1].path.spans().map(|s| s.to().x).fold(0.0, f64::max), 1090.0);
    assert_eq!(cut(&mut host, &book), first);
    for (asked, all) in [(vec![id.clone()], first.clone()), (vec![], vec![])] {
        let asked = Asked { views: Some(asked), ..Asked::default() };
        let text = format!("{}\n{}", book.of_parts().to_json(), asked.lines());
        let some = Built::of_bytes(host.cut(text.as_bytes()).unwrap()).unwrap();
        assert_eq!((some.cuts, some.solids.len()), (all, 0), "what was asked for alone");
    }
    assert_eq!(cut(&mut host, &book), first);
    assert_eq!(follow(&mut host, &book)["parts"][0]["anew"], true, "built for the cut, and not told of before");
    assert_eq!(follow(&mut host, &book)["parts"][0]["anew"], false);
    let path = rectangle([100.0, 200.0], [1100.0, 1380.0]);
    edit(&mut book, vec![Edit::Reshape { sheet: plan(), id: ItemId("opening".into()), path }]);
    assert_eq!(cut(&mut host, &book)[0].loops[1].path.spans().map(|s| s.to().x).fold(0.0, f64::max), 1100.0);
    assert_eq!(follow(&mut host, &book)["parts"][0]["anew"], true);
    assert!(host.cut(b"{").is_err());
}

/// The same question asked again goes on with a view that took more work than it might; once that is done its answer stands.
#[test]
fn a_view_that_takes_more_than_one_go_is_answered_when_it_is_done() {
    let (mut host, mut book) = (Host::default(), book());
    let id = SheetId("front".into());
    let front =
        Frame::Plane { origin: Point3::new(0.0, -50.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    let shows = Shows { seen: Seen::Elevation, beyond: true, hidden: false };
    edit(&mut book, vec![Edit::AddView { id: id.clone(), name: "Front".into(), frame: front, shows }]);
    let ask = |host: &mut Host, effort| {
        let asked = Asked { views: Some(vec![id.clone()]), effort, ..Asked::default() };
        let text = format!("{}\n{}", book.of_parts().to_json(), asked.lines());
        Built::of_bytes(host.cut(text.as_bytes()).unwrap()).unwrap().cuts
    };
    let whole = ask(&mut Host::default(), None);
    assert!(!whole[0].lines.is_empty());
    assert_eq!(ask(&mut host, Some(1)), [], "not done yet");
    let goes = (2..500).find(|_| !ask(&mut host, Some(1)).is_empty());
    assert!(goes.is_some(), "each go brings it further");
    assert_eq!((ask(&mut host, Some(1)), host.reads()), (whole, 1));
}

/// Whoever follows the book elsewhere knows by it that the solids are still those, and that a call which was only tried left others here.
#[test]
fn it_counts_how_often_it_read_another_book() {
    let (mut host, mut book) = (Host::default(), book());
    let first = book.of_parts().to_json();
    let mut reads = |text: &str| {
        host.cut(text.as_bytes()).unwrap();
        host.reads()
    };
    assert_eq!([reads(&first), reads(&first)], [1, 1]);
    let path = rectangle([100.0, 200.0], [1100.0, 1380.0]);
    edit(&mut book, vec![Edit::Reshape { sheet: plan(), id: ItemId("opening".into()), path }]);
    assert_eq!([reads(&book.of_parts().to_json()), reads(&first)], [2, 3]);
}

/// Points on a line under the book are answered with the cuts; the same book without them is not that answer.
#[test]
fn it_tells_what_lies_at_the_points_asked_for() {
    let (mut host, book) = (Host::default(), book());
    let text = book.of_parts().to_json();
    let ask = |host: &mut Host, text: &str| Built::of_bytes(host.cut(text.as_bytes()).unwrap()).unwrap().held;
    assert_eq!(ask(&mut host, &text), []);
    // In the frame's second place, in its opening, and on its lower face.
    let held = ask(&mut host, &format!("{text}\n[[1400,100,45],[600,700,45],[50,100,0]]"));
    let frame = || vec![PartId("frame".into())];
    let told: Vec<_> = held.into_iter().map(|h| (h.within, h.on)).collect();
    assert_eq!(told, [(frame(), vec![]), (vec![], vec![]), (vec![], frame())]);
    assert_eq!(ask(&mut host, &text), []);
    assert!(host.cut(format!("{text}\n[[1,2]]").as_bytes()).is_err());
}

/// A part cut by another: one row for both, the other named in it and on the faces it left.
#[test]
fn a_part_made_with_another_is_one_row_that_names_both() {
    let (mut host, mut book) = (Host::default(), book());
    let glass = Definition { name: "Glass".into(), outline: ItemId("opening".into()), ..frame(&[], vec![]) };
    let on_plan = |x| vec![Frame::plan(Point3::new(x, 0.0, 0.0))];
    let with = vec![With { by: By::Cut, part: PartId("glass".into()), kept: false }];
    let leaf = |with| Definition { with, ..frame(&[], on_plan(0.0)) };
    edit(
        &mut book,
        vec![Edit::AddPart {
            id: PartId("glass".into()),
            def: Definition { places: on_plan(0.0).into(), ..glass.clone() },
        }],
    );
    edit(&mut book, vec![Edit::SetPart { id: PartId("frame".into()), def: leaf(with.clone()) }]);
    let said = follow(&mut host, &book);
    let rows = said["parts"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{said}");
    assert_eq!(rows[0]["with"], json!([{"by": "cut", "part": "glass", "name": "Glass"}]));
    assert_eq!((&rows[0]["name"], rows[0].get("apart")), (&json!("Frame"), None));
    host.turn(Move::of(3, 800.0, 600.0, 0.0).unwrap());
    host.turn(Move::of(5, 4.0, 0.0, 0.0).unwrap());
    host.turn(Move::Fit);
    let picked: Vec<Value> = (0..800)
        .step_by(20)
        .flat_map(|x| (0..600).step_by(20).map(move |y| (f64::from(x), f64::from(y))))
        .map(|(x, y)| host.pick(x, y, 6.0))
        .filter(|text| text.contains("\"of\""))
        .map(|text| serde_json::from_str(&text).unwrap())
        .collect();
    assert!(!picked.is_empty(), "a side that the glass left is in sight");
    assert!(picked.iter().all(|p| p["of"] == "Glass" && p["name"] == "Frame" && p["item"] == "opening"), "{picked:?}");

    // Moved clear, the glass takes nothing out, and that is said.
    let clear = Definition { places: on_plan(5000.0).into(), ..glass };
    edit(&mut book, vec![Edit::SetPart { id: PartId("glass".into()), def: clear }]);
    assert_eq!(follow(&mut host, &book)["parts"][0]["apart"], json!(["Glass"]));
}

/// Each view has a dress of its own (V153). By element the colours go by any fact, and what is of glass is seen through.
#[test]
fn each_view_dresses_the_solids_its_own_way() {
    let (mut host, mut book) = opened();
    let tones = |host: &Host| -> Vec<[f32; 5]> {
        let all = numbers(&host.looks());
        all[..88].chunks(44).map(|place| place[35..40].try_into().unwrap()).collect()
    };
    let paper = [252.0 / 255.0, 251.0 / 255.0, 247.0 / 255.0, 1.0, 1.0];
    assert_eq!(tones(&host), [paper; 2], "as it was from the start");
    host.look(3);
    let dressed = |host: &mut Host, text: &str| -> Value {
        serde_json::from_str(&host.dress(Some(ludwig_book::json::from_str(text).unwrap()))).unwrap()
    };
    let wires = json!({"dress": {"style": "x-ray", "xray": [0.0, 0.0, 50.0]}, "key": []});
    assert_eq!(dressed(&mut host, r#"{"style": "lines"}"#), wires, "as it was called before V620");
    assert!(tones(&host).iter().all(|t| t[3..] == [0.0, 1.0]));

    // One of the two frames is of glass.
    let def = |book: &Book| book.part(&PartId("frame".into())).unwrap().def.clone();
    let mut glass = def(&book);
    let of = |name: &str| ludwig_book::json::from_str(&format!("\"{name}\"")).ok();
    glass.about.material = of("LW-STONE");
    glass.places.about(PlaceId(1)).unwrap().material = of("LW-GLASS");
    edit(&mut book, vec![Edit::SetPart { id: PartId("frame".into()), def: glass }]);
    let labels = follow(&mut host, &book)["labels"].clone();
    assert_eq!(labels[1], json!({"id": "material", "name": "Material"}));
    let hides = |host: &Host| tones(host).iter().map(|t| t[4]).collect::<Vec<_>>();
    assert_eq!(hides(&host), [1.0, 0.0]);
    let key = dressed(&mut host, r#"{"style": "element", "by": "material"}"#)["key"].clone();
    assert_eq!((&key[0]["name"], key.as_array().unwrap().len()), (&json!("Natural stone"), 1), "glass has no colour");
    let now = tones(&host);
    assert!(now[0][3] == 1.0 && now[0] != paper && now[1][3] < 0.5 && now[1][4] == 0.0, "{now:?}");
    host.look(0);
    let stone = [220.0 / 255.0, 213.0 / 255.0, 197.0 / 255.0, 1.0, 1.0];
    assert_eq!(
        (tones(&host)[0], hides(&host)),
        (stone, vec![1.0, 0.0]),
        "the other view keeps its own: paper, in the colour of stone"
    );
}

/// The page has a view go somewhere as before, and gives only how much of the time has gone.
#[test]
fn a_view_goes_softly_where_the_next_move_leads_and_round_the_solids() {
    let (mut host, _) = opened();
    let go = |host: &mut Host, kind, a, b| host.turn(Move::of(kind, a, b, 0.0).unwrap());
    let turn = |host: &Host| ludwig_book::json::from_str::<ludwig_book::eye::Stand>(&host.stand()).unwrap();
    go(&mut host, 5, 1.0, 0.0);
    let front = turn(&host);
    go(&mut host, 11, 0.0, 0.0);
    go(&mut host, 5, 2.0, 0.0);
    let side = turn(&host);
    go(&mut host, 13, 0.0, 0.0);
    assert_eq!(turn(&host).turn, front.turn);
    go(&mut host, 13, 0.5, 0.0);
    assert_eq!(turn(&host).turn, 315.0, "half way from the front to the side");
    go(&mut host, 13, 1.0, 0.0);
    assert_eq!(turn(&host).turn, side.turn);
    // Round all of them (no part is at place -1), a quarter.
    go(&mut host, 12, -1.0, 90.0);
    go(&mut host, 13, 1.0, 0.0);
    assert_eq!(turn(&host).turn, 270.0);
    // Two quick turns of 45: the second begins where the view is, and ends 90 on.
    go(&mut host, 11, 0.0, 0.0);
    go(&mut host, 7, 45.0, 0.0);
    go(&mut host, 13, 0.5, 0.0);
    let half = turn(&host).turn;
    go(&mut host, 11, 1.0, 0.0);
    go(&mut host, 7, 45.0, 0.0);
    go(&mut host, 13, 0.0, 0.0);
    assert_eq!((half, turn(&host).turn), (247.5, 247.5));
    go(&mut host, 13, 1.0, 0.0);
    assert_eq!(turn(&host).turn, 180.0);
}

/// An agent looks at a detail of what it drew, and shows it to the person: by a solid's id or name, by a layer, or by a box.
#[test]
fn a_view_comes_near_what_a_program_names() {
    let (mut host, _) = opened();
    let named = |host: &mut Host, to: &str| host.name(&ludwig_book::json::from_str(to).unwrap());
    let middle = |host: &Host| {
        let frame: Value = serde_json::from_str(&host.frame()).unwrap();
        (frame["frame"]["origin"][0].as_f64().unwrap(), frame["half"].as_f64().unwrap())
    };
    host.turn(Move::Stand(ludwig_engine::view::From::ALL[0]));
    let (all, wide) = middle(&host);

    // The frame stands in two places; a corner of the second is less, and nearer.
    assert_eq!(named(&mut host, r#""Frame""#), 2);
    host.turn(Move::Near);
    assert_eq!(middle(&host), (all, wide), "both of them are all there is");
    assert_eq!(named(&mut host, "[1350,0,0,1800,900,90]"), 1);
    host.turn(Move::Near);
    let (at, near) = middle(&host);
    assert!(at > all && near < wide, "{at} {near}");
    assert!((at - 1575.0).abs() < 1.0, "{at}");

    // What is not there moves nothing.
    assert_eq!(named(&mut host, r#""Roof""#), 0);
    host.turn(Move::Near);
    assert_eq!(middle(&host), (at, near));
    host.turn(Move::About { right: 90.0 });
    host.turn(Move::Along { gone: 1.0, even: false });
    assert_eq!(middle(&host), (at, near));
}

/// Zoom to what is picked: one place of a solid, all of them, and lines, which lie beside the solids or with none of them.
#[test]
fn a_view_comes_near_what_is_picked() {
    let (mut host, _) = opened();
    host.turn(Move::Stand(ludwig_engine::view::From::ALL[0]));
    let mut near = |picked: &str| {
        let n = host.name(&ludwig_book::json::from_str(picked).unwrap());
        host.turn(Move::Near);
        let frame: Value = serde_json::from_str(&host.frame()).unwrap();
        (n, frame["frame"]["origin"][0].as_f64().unwrap().round(), frame["half"].as_f64().unwrap())
    };
    let (_, both, wide) = near(r#"{"solids":[{"part":"frame","place":null}],"lines":[]}"#);
    let (one, first, half) = near(r#"{"solids":[{"part":"frame","place":0}],"lines":[]}"#);
    assert_eq!((one, first), (1, 600.0), "its middle");
    assert!(first < both && half < wide, "{first} {both}, {half} {wide}");
    let far = "[[9000,0,0],[9800,400,0]]";
    let (n, at, _) = near(&format!(r#"{{"solids":[{{"part":"frame","place":0}}],"lines":[{far}]}}"#));
    assert_eq!((n, at), (2, 4900.0), "from the frame's side to the end of the line");
    assert_eq!(near(&format!(r#"{{"solids":[],"lines":[{far}]}}"#)).1, 9400.0);
    assert_eq!(near(r#"{"solids":[{"part":"gone","place":null}],"lines":[]}"#).0, 0);
}

#[test]
fn the_work_plane_comes_from_the_face_behind_the_pick() {
    let (mut host, _) = opened();
    host.turn(Move::of(0, -120.0, 1600.0, 0.0).unwrap());
    host.turn(Move::Fit);
    let at = host.reference(75.0, 300.0, 8.0, 1);
    let frame: Frame = json::from_str(&at).unwrap();
    assert_eq!(frame.faces(), Some(true));
    assert_eq!(frame.to_world(Point2::ORIGIN).unwrap().z, 90.0);
    assert!(host.reference(-200.0, -200.0, 8.0, 1).starts_with('"'));
}

#[test]
fn a_face_guide_includes_the_opening_and_no_triangle_diagonals() {
    let (mut host, _) = opened();
    host.turn(Move::of(0, -120.0, 1600.0, 0.0).unwrap());
    host.turn(Move::Fit);
    let hit: Value = serde_json::from_str(&host.reference(75.0, 300.0, 8.0, 4)).unwrap();
    let plain: Value = serde_json::from_str(&host.reference(75.0, 300.0, 8.0, 1)).unwrap();
    assert_eq!(hit["frame"], plain);
    let edges: Vec<[[f64; 2]; 2]> = serde_json::from_value(hit["guide"].clone()).unwrap();
    assert_eq!(edges.len(), 8);
    let mut lengths = edges.iter().map(|[a, b]| (a[0] - b[0]).hypot(a[1] - b[1]).round() as i32).collect::<Vec<_>>();
    ludwig_math::sorted::sort_by(&mut lengths, Ord::cmp);
    assert_eq!(lengths, [980, 980, 1180, 1180, 1200, 1200, 1450, 1450]);
}

/// A section cuts a view open and goes with the book: its plane where it stands now, and nothing once it is gone (V400).
#[test]
fn a_section_cuts_a_view_open_until_it_looks_from_a_place() {
    let (mut host, mut book) = (Host::default(), book());
    let frame = |y: f64| Frame::Plane {
        origin: Point3::new(0.0, y, 0.0),
        u: Vec3::new(1.0, 0.0, 0.0),
        v: Vec3::new(0.0, 0.0, 1.0),
    };
    let shows = Shows { seen: Seen::Section, beyond: true, hidden: false };
    let id = SheetId("across".into());
    edit(&mut book, vec![Edit::AddView { id: id.clone(), name: "Across".into(), frame: frame(700.0), shows }]);
    follow(&mut host, &book);
    host.turn(Move::Resize { width: 800.0, height: 600.0 });
    let open = |host: &Host| numbers(&host.looks())[2 * 44 + 34] == 1.0;
    assert!(!open(&host) && !host.section("nowhere", true) && !open(&host));
    assert!(host.section("across", true) && open(&host));
    let stood: Stand = json::from_str(&host.stand()).ok().unwrap();
    assert!(stood.perspective && stood.tilt == 0.0, "straight at the plane: {stood:?}");

    host.turn(Move::of(7, 30.0, 10.0, 0.0).unwrap());
    follow(&mut host, &book);
    assert!(open(&host), "turned, and the book read again");
    host.turn(Move::of(5, 4.0, 0.0, 0.0).unwrap());
    assert!(!open(&host), "a place of 3D shows the solids whole");
    assert!(host.section("across", false) && open(&host), "from where the eye is");
    edit(&mut book, vec![Edit::DeleteSheet { sheet: id }]);
    follow(&mut host, &book);
    assert!(!open(&host), "without the section nothing is cut");
}

/// A drawing of the solids has them under its lines (4.12): seen straight on, at its scale, and cut where the drawing is; an elevation by its
/// line too, and Top, which lies on the ground, not at all.
#[test]
fn a_drawing_looks_through_at_the_solids_that_it_shows() {
    let (mut host, mut book) = (Host::default(), book());
    let front = |y: f64| Frame::Plane {
        origin: Point3::new(0.0, y, 0.0),
        u: Vec3::new(1.0, 0.0, 0.0),
        v: Vec3::new(0.0, 0.0, 1.0),
    };
    let view = |id: &str, frame: Frame, seen: Seen| {
        let shows = Shows { seen, beyond: true, hidden: false };
        Edit::AddView { id: SheetId(id.into()), name: id.into(), frame, shows }
    };
    edit(&mut book, vec![view("across", front(700.0), Seen::Section), view("from", front(-9000.0), Seen::Elevation)]);
    let top = view("top", Frame::plan(Point3::ORIGIN), Seen::Plan);
    edit(&mut book, vec![top, Edit::StandView { sheet: SheetId("top".into()), side: Side::Top }]);
    follow(&mut host, &book);
    host.turn(Move::Resize { width: 800.0, height: 600.0 });
    let open = |host: &Host| numbers(&host.looks())[2 * 44 + 34] == 1.0;
    let over = |sheet: &str| {
        json::from_str::<Through>(&format!(r#"{{"sheet":"{sheet}","middle":[500,250],"half":1500}}"#)).ok().unwrap()
    };
    for (sheet, deep) in [("across", 700.0), ("from", -9000.0)] {
        assert!(host.through(over(sheet)) && open(&host), "{sheet}");
        let seen: Value = serde_json::from_str(&host.frame()).unwrap();
        assert_eq!(seen["half"].as_f64().map(f64::round), Some(1500.0), "{seen}");
        let stood: Stand = json::from_str(&host.stand()).ok().unwrap();
        assert!(!stood.perspective && stood.tilt == 0.0, "straight on: {stood:?}");
        let at = stood.middle;
        assert!((at.x - 500.0).hypot(at.z - 250.0) < 1e-6 && (at.y - deep).abs() < 1e-6, "{stood:?}");
    }
    assert!(!host.through(over("nowhere")));
    assert!(host.through(over("top")) && !open(&host), "the ground cuts nothing");
}

/// In the look Lines no face hides what lies behind it (V448): a click is told every solid there, and no face of the first that would hide
/// a line of the drawing. A kept way to stand changes nothing of it, another look all.
#[test]
fn in_a_look_without_faces_a_pick_tells_what_lies_behind() {
    let (mut host, mut book) = opened();
    let over = frame(&[], vec![Frame::plan(Point3::new(0.0, 0.0, 500.0))]);
    edit(&mut book, vec![Edit::AddPart { id: PartId("over".into()), def: over }]);
    follow(&mut host, &book);
    host.turn(Move::of(5, 0.0, 0.0, 0.0).unwrap()); // from above
    let wears = |style: Style| Some(Dress { style, ..Dress::default() });
    let amid = |host: &Host| {
        let [x, y] = [(0..80), (0..60)].map(|r| r.map(|i| 10.0 * f64::from(i)));
        let at =
            x.flat_map(|x| y.clone().map(move |y| (x, y))).find(|(x, y)| !host.pick(*x, *y, 6.0).is_empty()).unwrap();
        serde_json::from_str::<Value>(&host.pick(at.0, at.1, 6.0)).unwrap()
    };
    let met = amid(&host);
    assert_eq!((&met["part"], met.get("behind")), (&json!("over"), None), "{met}");
    assert_eq!(met["hidden"], json!([{"part": "frame", "place": 0}]), "Tab goes on to it (V511)");
    assert!(met.get("at").is_some() && met.get("out").is_some());
    host.dress(Some(Dress { style: Style::Xray, xray: [0.0; 3], ..Dress::default() }));
    host.turn(Move::Keep);
    let met = amid(&host);
    assert_eq!((&met["part"], &met["behind"]), (&json!("over"), &json!([{"part": "frame", "place": 0}])), "{met}");
    assert_eq!((met.get("at"), met.get("out"), met.get("hidden")), (None, None, None), "it hides nothing");
    host.dress(wears(Style::White));
    host.turn(Move::Back);
    assert_eq!(amid(&host).get("behind"), None);
}

/// Back through the views and forward again (V595); a picture painted from elsewhere with the same camera is none of them.
#[test]
fn a_view_is_gone_back_to_and_forward_again() {
    let (mut host, _) = opened();
    let first = host.stand();
    host.turn(Move::Keep);
    host.turn(Move::Orbit { dx: 80.0, dy: 0.0 });
    let second = host.stand();
    assert_ne!(first, second);
    host.turn(Move::Back);
    assert_eq!(host.stand(), first);
    host.turn(Move::Lend(true));
    host.turn(Move::Near);
    host.turn(Move::Lend(false));
    assert_eq!(host.stand(), first);
    host.turn(Move::Next);
    assert_eq!(host.stand(), second);
    host.turn(Move::Next);
    assert_eq!(host.stand(), second, "there is none after");
}

#[test]
fn the_ways_to_the_sky_are_those_it_is_seen_from() {
    let (host, n) = (Host::default(), 64);
    let each: Vec<u8> = host.sky(0..n, n).chunks(19 * 4).flat_map(|spot| spot[..12].to_vec()).collect();
    assert_eq!(Host::ways(n), each);
}

#[test]
fn solids_made_a_few_at_a_time_are_those_made_at_once() {
    let text = book().of_parts().to_json();
    let mut at_once = Host::default();
    let whole = at_once.follow(text.as_bytes()).unwrap();
    let mut host = Host::default();
    host.begin(text.as_bytes()).unwrap();
    let steps = (0..).take_while(|from| host.grow(*from, 1)).count();
    assert!(steps <= book().parts.len(), "it ends with the last: {steps}");
    assert!(!host.grow(0, 1), "and then nothing is left to come");
    assert_eq!(host.follow(text.as_bytes()).unwrap(), whole);
    assert_eq!(host.mesh(0), at_once.mesh(0));
    assert!(host.begin(b"{").is_err());
}

/// A change that is only tried may have the stamps of another, so what comes after it is told against the book that stood.
#[test]
fn a_tried_change_is_never_what_the_next_is_told_against() {
    let (mut host, mut book) = (Host::default(), book());
    let named = |name: &str| Edit::SetPart {
        id: PartId("frame".into()),
        def: Definition { name: name.into(), ..frame(&["opening"], vec![Frame::plan(Default::default())]) },
    };
    let send = |host: &mut Host, book: &Book, tried| {
        let message = book.travels(host.has(), tried);
        host.follow(&message).unwrap()
    };
    send(&mut host, &book, false);
    let stood = host.has().clone();
    assert!(stood == book.made_from());
    let [mut one, mut other] = [book.clone(), book.clone()];
    edit(&mut one, vec![named("One")]);
    edit(&mut other, vec![named("Other")]);
    assert!(one.made_from() == other.made_from(), "two tries with the same stamps");
    assert!(send(&mut host, &one, true).contains("One"));
    assert!(*host.has() == stood);
    assert!(send(&mut host, &other, true).contains("Other"));
    // Back to the one that stood, also where no view of it is asked for, and on from it.
    assert!(send(&mut host, &book, true).contains("Frame"));
    let reads = host.reads();
    assert!(send(&mut host, &book, true).contains("Frame"));
    assert!(send(&mut host, &book, false).contains("Frame"));
    assert_eq!(host.reads(), reads, "it is still that one");
    edit(&mut book, vec![named("Kept")]);
    assert!(send(&mut host, &book, false).contains("Kept"));
    assert!(*host.has() == book.made_from());
}
