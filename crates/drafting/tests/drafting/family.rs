//! Families (R5) by hand and by call: a door and a window drawn with the ordinary tools, given values with two picks, and
//! copies of them at other sizes. What goes along is worked out from the drawing, and each number is one a person reads.

use crate::rig::{Rig, path};
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::family::Family;
use ludwig_book::json;
use ludwig_book::model::{Body, Item, ItemId, SheetId};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::placed;
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn call(rig: &mut Rig, id: &str, data: &str) -> Result<Vec<String>, String> {
    // As a program calls beside the hand: only what the open sheet holds may change.
    let request = Request { id: id.into(), args: json::parse(data).unwrap(), checks: vec![], layer: None };
    let proposal = rig.pad.propose(request).map_err(|e| e.to_string())?;
    let (base, id, summary) = (proposal.base, proposal.id.clone(), proposal.summary(id, "Door"));
    rig.pad.commit_proposal(base, &id).unwrap();
    Ok(vec![summary])
}

/// The id of the last item made.
fn made(rig: &Rig) -> String {
    rig.sheet().live().last().unwrap().meta.id.clone()
}

/// Draws each on the open sheet, makes a block of it all with its origin at 0,0 and opens it. The items' ids, in order.
fn block(r: &mut Rig, name: &str, things: &[(&str, &str)]) -> Vec<String> {
    let ids: Vec<String> = things
        .iter()
        .map(|(row, args)| {
            call(r, row, args).unwrap();
            made(r)
        })
        .collect();
    call(r, "make_block", &format!(r#"{{"items":{},"base":[0,0],"name":"{name}"}}"#, json::to_string(&ids))).unwrap();
    open(r, name);
    ids
}

fn open(r: &mut Rig, name: &str) -> SheetId {
    let id = r.pad.book().sheets.iter().find(|s| s.head.name == name && !s.head.meta.deleted).unwrap().id();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, id.0));
    id
}

fn plan() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    r
}

/// A door 900 wide in plan: posts, leaf, swing and sill.
const DOOR: [(&str, &str); 5] = [
    ("rectangle", r#"{"corners":[[-100,-100],[0,0]]}"#),
    ("rectangle", r#"{"corners":[[900,-100],[1000,0]]}"#),
    ("rectangle", r#"{"corners":[[0,0],[40,900]]}"#),
    ("arc", r#"{"start":[900,0],"center":[0,0],"end":[0,900],"ccw":true}"#),
    ("line", r#"{"refs":[[0,-100],[900,-100]]}"#),
];

fn family(r: &Rig) -> Family {
    r.sheet().head.family.clone().unwrap_or_default()
}

/// The one copy on the open sheet, or the last of them.
fn copy(r: &Rig) -> Item {
    r.sheet().live().rfind(|i| matches!(i.body, Body::View(_))).unwrap().clone()
}

/// The box round points, to a millionth.
fn boxed(all: impl Iterator<Item = Point2>) -> [f64; 4] {
    let far = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let b = all.fold(far, |b, q| [b[0].min(q.x), b[1].min(q.y), b[2].max(q.x), b[3].max(q.y)]);
    // Adding zero makes a negative zero a plain one.
    b.map(|v| (v * 1e6).round() / 1e6 + 0.0)
}

/// The box of each path a copy shows, in the block's order.
fn boxes(r: &Rig, copy: &Item) -> Vec<[f64; 4]> {
    let of =
        |i: Item| boxed(path(&i).curves().iter().flat_map(|c| [c.bbox().min, c.bbox().max]).map(|q| i.place.apply(q)));
    placed::apart(r.pad.book(), copy).into_iter().map(of).collect()
}

fn door(w: f64) -> Vec<[f64; 4]> {
    vec![
        [-100.0, -100.0, 0.0, 0.0],
        [w, -100.0, w + 100.0, 0.0],
        [0.0, 0.0, 40.0, w],
        [0.0, 0.0, w, w],
        [0.0, -100.0, w, -100.0],
    ]
}

/// The two inner faces of the posts, whose spans are named as drawn: right 1 and left 3 of a rectangle.
fn faces(ids: &[String]) -> [String; 2] {
    [format!(r#"{{"item":"{}","span":1}}"#, ids[0]), format!(r#"{{"item":"{}","span":3}}"#, ids[1])]
}

#[test]
fn two_picks_on_a_door_give_its_width_and_all_that_goes_along() {
    let mut typed = plan();
    let ids = block(&mut typed, "Door", &DOOR);
    let [stay, go] = faces(&ids);
    let said = call(&mut typed, "named_value", &format!(r#"{{"across":[{stay},{go}]}}"#)).unwrap();
    assert!(said[0].contains("changes the named values or types of the block"), "{said:?}");

    // From either side: the side of the hinge is the one that stays.
    for picks in [[p(0.0, -50.0), p(900.0, -50.0)], [p(900.0, -50.0), p(0.0, -50.0)]] {
        let mut hand = plan();
        block(&mut hand, "Door", &DOOR);
        hand.cmd(r#"{"do":"pick","tool":"named_value"}"#);
        hand.pick(picks[0]);
        assert_eq!(hand.pad.chrome().status.selected, 1);
        hand.pick(picks[1]);
        assert_eq!(family(&hand).values[0].moves, family(&typed).values[0].moves);
        assert_eq!(family(&hand).values[0].name, "width");
        hand.cmd(r#"{"do":"undo"}"#);
        assert_eq!(family(&hand), Family::default(), "one undo");
    }

    call(&mut typed, "block_type", r#"{"type":"800","values":[{"name":"width","to":800}]}"#).unwrap();
    open(&mut typed, "Plan");
    assert_eq!(boxes(&typed, &copy(&typed)), door(900.0));
    let item = copy(&typed).meta.id;
    let said = call(&mut typed, "copy_type", &format!(r#"{{"items":["{item}"],"type":"800"}}"#)).unwrap();
    assert!(said[0].contains("gives a copy another type"), "{said:?}");
    assert_eq!(boxes(&typed, &copy(&typed)), door(800.0));
    call(&mut typed, "copy_type", &format!(r#"{{"items":["{item}"],"values":[{{"name":"width","to":1050}}]}}"#))
        .unwrap();
    assert_eq!(boxes(&typed, &copy(&typed)), door(1050.0));
    // The type given again takes the place of its own width, and null of the type.
    call(&mut typed, "copy_type", &format!(r#"{{"items":["{item}"],"values":[{{"name":"width","to":null}}]}}"#))
        .unwrap();
    assert_eq!(boxes(&typed, &copy(&typed)), door(800.0));
    call(&mut typed, "copy_type", &format!(r#"{{"items":["{item}"],"type":null}}"#)).unwrap();
    assert_eq!(boxes(&typed, &copy(&typed)), door(900.0));
    call(&mut typed, "place_block", r#"{"block":"Door","at":[0,0],"type":"800","values":[{"name":"width","to":700}]}"#)
        .unwrap();
    assert_eq!(boxes(&typed, &copy(&typed)), door(700.0));
}

/// The leaf as a line, and the leaf and its swing as one path: the ways a door is drawn quickly.
#[test]
fn a_leaf_drawn_as_a_line_grows_with_its_swing() {
    let mut r = plan();
    let mut things = DOOR;
    things[2] = ("line", r#"{"refs":[[0,0],[0,900]]}"#);
    let ids = block(&mut r, "Door", &things);
    let [stay, go] = faces(&ids);
    call(&mut r, "named_value", &format!(r#"{{"across":[{stay},{go}]}}"#)).unwrap();
    open(&mut r, "Plan");
    let item = copy(&r).meta.id;
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"values":[{{"name":"width","to":600}}]}}"#)).unwrap();
    let mut want = door(600.0);
    want[2] = [0.0, 0.0, 0.0, 600.0];
    assert_eq!(boxes(&r, &copy(&r)), want);
}

const WINDOW: [(&str, &str); 4] = [
    ("rectangle", r#"{"corners":[[-600,-300],[600,600]]}"#),
    ("rectangle", r#"{"corners":[[-500,-200],[500,500]]}"#),
    ("line", r#"{"refs":[[0,-200],[0,500]]}"#),
    ("line", r#"{"refs":[[-600,-350],[600,-350]]}"#),
];

#[test]
fn a_window_goes_out_from_its_middle_and_up_from_its_sill() {
    let mut r = plan();
    let ids = block(&mut r, "Window", &WINDOW);
    let edge = |span: usize| format!(r#"{{"item":"{}","span":{span}}}"#, ids[0]);
    // By hand: Tab lets both sides go.
    r.cmd(r#"{"do":"pick","tool":"named_value"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([1, 2]));
    r.pick(p(-600.0, 100.0));
    r.pick(p(600.0, 100.0));
    call(&mut r, "named_value", &format!(r#"{{"across":[{},{}]}}"#, edge(0), edge(2))).unwrap();
    let names: Vec<String> = family(&r).values.iter().map(|v| v.name.clone()).collect();
    assert_eq!(names, ["width", "height"]);
    call(&mut r, "block_type", r#"{"type":"tall","values":[{"name":"width","to":800},{"name":"height","to":1300}]}"#)
        .unwrap();
    open(&mut r, "Plan");
    let item = copy(&r).meta.id;
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"type":"tall"}}"#)).unwrap();
    assert_eq!(
        boxes(&r, &copy(&r)),
        [
            [-400.0, -300.0, 400.0, 1000.0],
            [-300.0, -200.0, 300.0, 900.0],
            [0.0, -200.0, 0.0, 900.0],
            [-400.0, -350.0, 400.0, -350.0]
        ]
    );
    // From one side, the bar in the middle stays in the middle.
    open(&mut r, "Window");
    call(&mut r, "named_value", &format!(r#"{{"name":"width","across":[{},{}]}}"#, edge(3), edge(1))).unwrap();
    open(&mut r, "Plan");
    assert_eq!(
        boxes(&r, &copy(&r)),
        [
            [-600.0, -300.0, 200.0, 1000.0],
            [-500.0, -200.0, 100.0, 900.0],
            [-200.0, -200.0, -200.0, 900.0],
            [-600.0, -350.0, 200.0, -350.0]
        ]
    );
}

/// A plan with a door of the types 800 and 900 wide, and the ids of its things.
fn typed_door() -> (Rig, Vec<String>) {
    let mut r = plan();
    let ids = block(&mut r, "Door", &DOOR);
    let [stay, go] = faces(&ids);
    call(&mut r, "named_value", &format!(r#"{{"across":[{stay},{go}],"least":600,"most":1200}}"#)).unwrap();
    call(&mut r, "block_type", r#"{"type":"800","values":[{"name":"width","to":800}]}"#).unwrap();
    call(&mut r, "block_type", r#"{"type":"900"}"#).unwrap();
    (r, ids)
}

#[test]
fn a_radius_is_one_pick_and_grows_by_hand_and_by_call() {
    let mut r = plan();
    let ids = block(&mut r, "Post", &[("circle", r#"{"center":[0,0],"radius":200}"#)]);
    r.cmd(r#"{"do":"pick","tool":"named_value"}"#);
    r.pick(p(200.0, 0.0));
    let by_hand = family(&r);
    assert_eq!(by_hand.values[0].name, "radius");
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "named_value", &format!(r#"{{"across":[{{"item":"{}"}}]}}"#, ids[0])).unwrap();
    assert_eq!(family(&r), by_hand);
    open(&mut r, "Plan");
    let item = copy(&r).meta.id;
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"values":[{{"name":"radius","to":250}}]}}"#)).unwrap();
    assert_eq!(boxes(&r, &copy(&r)), [[-250.0, -250.0, 250.0, 250.0]]);
}

#[test]
fn values_and_types_are_renamed_ranged_and_removed() {
    let (mut r, ids) = typed_door();
    call(&mut r, "named_value", r#"{"name":"width","rename":"clear width","most":null}"#).unwrap();
    let f = family(&r);
    assert_eq!((f.values[0].name.as_str(), f.values[0].least, f.values[0].most), ("clear width", Some(600.0), None));
    assert_eq!(f.types[0].values.get("clear width"), Some(800.0), "its types go with the name");
    // Measured anew under its name it keeps the range.
    let [stay, go] = faces(&ids);
    call(&mut r, "named_value", &format!(r#"{{"name":"clear width","across":[{stay},{go}],"both":true}}"#)).unwrap();
    assert_eq!(family(&r).values[0].least, Some(600.0));
    assert_ne!(family(&r).values[0].moves, f.values[0].moves);
    // What goes along can be said.
    let said = format!(r#"{{"name":"clear width","moves":[{{"item":"{}","along":[1,0]}}]}}"#, ids[1]);
    call(&mut r, "named_value", &said).unwrap();
    assert_eq!(family(&r).values[0].moves.len(), 1);

    call(&mut r, "block_type", r#"{"type":"800","rename":"small"}"#).unwrap();
    call(&mut r, "block_type", r#"{"type":"900","remove":true}"#).unwrap();
    let names: Vec<String> = family(&r).types.into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["small"]);
    call(&mut r, "named_value", r#"{"name":"clear width","remove":true}"#).unwrap();
    assert!(family(&r).values.is_empty() && family(&r).types[0].values.0.is_empty());
    call(&mut r, "block_type", r#"{"type":"small","remove":true}"#).unwrap();
    assert_eq!(r.sheet().head.family, None, "a block with none has no record of them");
}

#[test]
fn what_cannot_be_is_refused_in_words_and_changes_nothing() {
    let (mut r, ids) = typed_door();
    let [stay, _] = faces(&ids);
    let level = format!(r#"{{"item":"{}","span":0}}"#, ids[0]);
    let refused = |r: &mut Rig, id: &str, args: &str, why: &str| {
        let was = r.pad.revision();
        let said = call(r, id, args).unwrap_err();
        assert!(said.contains(why), "{id} {args}: {said}");
        assert_eq!(r.pad.revision(), was);
    };
    refused(&mut r, "named_value", &format!(r#"{{"across":[{stay},{level}]}}"#), "two parallel edges");
    refused(&mut r, "named_value", &format!(r#"{{"across":[{stay},{stay}]}}"#), "two parallel edges");
    refused(&mut r, "named_value", &format!(r#"{{"across":[{stay}]}}"#), "two parallel edges");
    refused(&mut r, "named_value", r#"{"least":1}"#, "`across`");
    refused(&mut r, "named_value", r#"{"name":"depth","least":1}"#, "Door has no value `depth`");
    refused(&mut r, "block_type", r#"{"type":"700","rename":"seven"}"#, "Door has no type `700`");
    open(&mut r, "Plan");
    refused(&mut r, "block_type", r#"{"type":"700"}"#, "open the block first");
    let item = copy(&r).meta.id;
    refused(&mut r, "copy_type", r#"{"items":["none"],"type":"800"}"#, "none is not a copy");
    let wide = format!(r#"{{"items":["{item}"],"values":[{{"name":"width","to":1300}}]}}"#);
    refused(&mut r, "copy_type", &wide, "");
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"type":"800"}}"#)).unwrap();
    open(&mut r, "Door");
    refused(&mut r, "block_type", r#"{"type":"800","remove":true}"#, "a copy is of the type 800");
    refused(&mut r, "block_type", r#"{"type":"800","rename":"small"}"#, "a copy is of the type 800");
    open(&mut r, "Plan");
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"values":[{{"name":"width","to":700}}]}}"#)).unwrap();
    open(&mut r, "Door");
    refused(&mut r, "named_value", r#"{"name":"width","rename":"w"}"#, "a copy has a width of its own");
    refused(&mut r, "named_value", r#"{"name":"width","remove":true}"#, "a copy has a width of its own");

    // By hand on a drawing that is no block.
    open(&mut r, "Plan");
    r.cmd(r#"{"do":"pick","tool":"named_value"}"#);
    r.pick(p(0.0, -50.0));
    assert!(r.pad.chrome().notice.unwrap().text.contains("open the block first"));
}

#[test]
fn an_edge_of_a_copy_with_values_of_its_own_is_moved_in_the_block() {
    let (mut r, ids) = typed_door();
    open(&mut r, "Plan");
    let item = copy(&r).meta.id;
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"type":"800"}}"#)).unwrap();
    let edge = format!(r#"{{"edges":[{{"item":"{}","span":0}}],"by":10,"view":"{item}"}}"#, ids[0]);
    let why = call(&mut r, "move_edge", &edge).unwrap_err();
    assert!(why.contains("this copy has other values"), "{why}");
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"type":null}}"#)).unwrap();
    let why = call(&mut r, "move_edge", &edge);
    assert!(!why.is_err_and(|w| w.contains("other values")));
}

/// What the page's panel and a program read.
#[test]
fn the_page_and_a_program_read_the_values_as_drawn() {
    let (mut r, _) = typed_door();
    let told = |r: &Rig| json::to_string(&r.pad.chrome());
    let want = r#""family":{"values":[{"name":"width","drawn":900.0,"least":600.0,"most":1200.0}],"types":[{"name":"800","values":{"width":800.0}},{"name":"900","values":{}}]}"#;
    assert!(told(&r).contains(want), "{}", told(&r));
    assert!(!told(&r).contains(r#""copies""#));
    let door = r.sheet().id().0;
    let plan = open(&mut r, "Plan");
    let item = copy(&r).meta.id;
    let args = format!(r#"{{"items":["{item}"],"type":"800","values":[{{"name":"width","to":850}}]}}"#);
    call(&mut r, "copy_type", &args).unwrap();
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.drag(p(-300.0, 1200.0), p(1300.0, -300.0));
    let want = format!(r#""copies":{{"items":["{item}"],"of":"{door}","type":"800","values":{{"width":850.0}}}}"#);
    assert!(told(&r).contains(&want), "{}", told(&r));
    let rows = json::to_string(&ludwig_book::inspect::sheet(r.pad.book(), &plan.0).unwrap().items(r.pad.book(), 0));
    assert!(rows.contains(r#""type":"800","values":{"width":850.0}"#), "{rows}");
    let row = json::to_string(&ludwig_book::inspect::sheet(r.pad.book(), &door).unwrap());
    assert!(row.contains(r#""family":{"values":[{"name":"width","drawn":900.0"#), "{row}");
    // The window's command is the same row.
    r.cmd(&format!(
        r#"{{"do":"row","id":"copy_type","sheet":"{}","args":{{"items":["{item}"],"type":"900"}}}}"#,
        plan.0
    ));
    assert!(told(&r).contains(r#""type":"900","values":{}"#));
}

/// The outline of what is picked is drawn again when a row, or an agent, changes the picked thing.
#[test]
fn the_outline_of_a_picked_copy_follows_its_values() {
    let (mut r, _) = typed_door();
    let plan = open(&mut r, "Plan");
    let item = copy(&r).meta.id;
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.drag(p(-300.0, 1200.0), p(1300.0, -300.0));
    // The outline stands a little off the lines.
    let top = |r: &mut Rig| {
        let parts = r.pad.take_scene().draft.expect("drawn again").parts;
        let [Part { geom: Geom::Frame(ring), .. }] = &parts[..] else { panic!("one outline: {parts:?}") };
        ring.iter().map(|q| q.y).fold(f64::NEG_INFINITY, f64::max)
    };
    assert!((top(&mut r) - 900.0).abs() < 40.0);
    let args = format!(r#"{{"items":["{item}"],"values":[{{"name":"width","to":1100}}]}}"#);
    r.cmd(&format!(r#"{{"do":"row","id":"copy_type","sheet":"{}","args":{args}}}"#, plan.0));
    assert!((top(&mut r) - 1100.0).abs() < 40.0);
    call(&mut r, "copy_type", &args.replace("1100", "700")).unwrap();
    assert!((top(&mut r) - 700.0).abs() < 40.0);
    assert_eq!(r.pad.chrome().status.selected, 1);
}

/// Draws a path on the open sheet as an import would, by its spans.
fn draw(r: &mut Rig, id: &str, from: Point2, spans: &[Span]) {
    let mut book = r.pad.book().clone();
    let on = r.sheet().id();
    let body = Body::Path(ludwig_book::model::Path::new(Path::new(from, spans, TOL).unwrap(), 1.0));
    let add = Edit::Add { sheet: on.clone(), id: ItemId(id.into()), pen: r.pad.style().pen, layer: None, body };
    edit::commit(&mut book, &mut History::default(), vec![add], Stamp { nonce: 9, at_ms: 9 }).unwrap();
    r.cmd(&format!(r#"{{"do":"load","book":{}}}"#, json::to_string(&book.to_json())));
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, on.0));
}

/// What else a door may be drawn with: its swing and leaf as one shape, either way round, a corner of open lines, a handle that is a block, a
/// hatched post and a round eye in the middle.
#[test]
fn each_thing_in_a_door_goes_the_way_it_is_drawn() {
    let mut r = plan();
    call(&mut r, "circle", r#"{"center":[850,300],"radius":20}"#).unwrap();
    let handle = made(&r);
    call(&mut r, "make_block", &format!(r#"{{"items":["{handle}"],"base":[850,300],"name":"Handle"}}"#)).unwrap();
    let handle = made(&r);
    call(&mut r, "hatch", r#"{"at":[950,-50],"material":"LW-CONCRETE"}"#).unwrap_err();
    let things = [
        DOOR[0],
        DOOR[1],
        ("hatch", r#"{"at":[950,-50],"material":"LW-CONCRETE"}"#),
        ("polyline", r#"{"refs":[[0,-100],[900,-100],[900,-60]]}"#),
        ("circle", r#"{"center":[450,100],"radius":30}"#),
        ("circle", r#"{"center":[450,300],"radius":400}"#),
    ];
    let mut ids: Vec<String> = things
        .iter()
        .map(|(row, args)| {
            call(&mut r, row, args).unwrap();
            made(&r)
        })
        .collect();
    ids.push(handle);
    call(&mut r, "make_block", &format!(r#"{{"items":{},"base":[0,0],"name":"Door"}}"#, json::to_string(&ids)))
        .unwrap();
    open(&mut r, "Door");
    let (o, a, b) = (p(0.0, 0.0), p(900.0, 0.0), p(0.0, 900.0));
    draw(&mut r, "ccw", o, &[Span::Line { to: a }, Span::Arc { center: o, to: b, ccw: true }, Span::Line { to: o }]);
    draw(&mut r, "cw", o, &[Span::Line { to: b }, Span::Arc { center: o, to: a, ccw: false }, Span::Line { to: o }]);
    let [stay, go] = faces(&ids);
    call(&mut r, "named_value", &format!(r#"{{"across":[{stay},{go}]}}"#)).unwrap();
    let of_corner = family(&r).values[0].moves.iter().filter(|m| m.item().0 == ids[3]).count();
    assert_eq!(of_corner, 1, "its last line goes as an edge, and so does its end");
    open(&mut r, "Plan");
    let item = copy(&r).meta.id;
    call(&mut r, "copy_type", &format!(r#"{{"items":["{item}"],"values":[{{"name":"width","to":800}}]}}"#)).unwrap();
    let seen: Vec<[f64; 4]> = placed::apart(r.pad.book(), &copy(&r))
        .into_iter()
        .map(|i| match &i.body {
            Body::Hatch(h) => boxed(h.boundary.iter().map(|q| i.place.apply(*q))),
            Body::View(_) => [i.place.t.x, i.place.t.y, i.place.t.x, i.place.t.y],
            _ => boxed(path(&i).curves().iter().flat_map(|c| [c.bbox().min, c.bbox().max]).map(|q| i.place.apply(q))),
        })
        .collect();
    let post = [800.0, -100.0, 900.0, 0.0];
    let swing = [0.0, 0.0, 800.0, 800.0];
    let want = [
        [-100.0, -100.0, 0.0, 0.0],
        post,
        post,
        [0.0, -100.0, 800.0, -60.0],
        [370.0, 70.0, 430.0, 130.0],
        // A thing as wide as the door, round its middle, is of the block's own and stays.
        [50.0, -100.0, 850.0, 700.0],
        [750.0, 300.0, 750.0, 300.0],
        swing,
        swing,
    ];
    let mut left = seen.clone();
    for w in want {
        let at = left.iter().position(|b| *b == w).unwrap_or_else(|| panic!("no {w:?} in {seen:?}"));
        left.remove(at);
    }
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn small_things_of_the_rows_and_the_tool() {
    let (mut r, ids) = typed_door();
    // Two values measured on the same edges cannot both hold.
    let [stay, go] = faces(&ids);
    let twice = call(&mut r, "named_value", &format!(r#"{{"across":[{stay},{go}]}}"#)).unwrap_err();
    assert!(twice.contains("measures"), "{twice}");
    // A second value has a name of its own, and rules that are said are kept as said.
    let edge = |span: usize| format!(r#"{{"item":"{}","span":{span}}}"#, ids[0]);
    let moves = format!(r#"[{{"item":"{}","span":2,"by":1}}]"#, ids[0]);
    let said = format!(r#"{{"across":[{},{}],"moves":{moves}}}"#, edge(0), edge(2));
    call(&mut r, "named_value", &said).unwrap();
    assert_eq!((family(&r).values[1].name.as_str(), family(&r).values[1].moves.len()), ("value", 1));
    r.cmd(r#"{"do":"pick","tool":"named_value"}"#);
    r.pick(p(-100.0, -50.0));
    r.pick(p(0.0, -50.0));
    let why = r.pad.chrome().notice.map(|n| n.text);
    assert_eq!(family(&r).values.get(2).map(|v| v.name.as_str()), Some("width 2"), "{why:?}");

    // What a copy has already is no change; a figure's view on a page is not a copy.
    let plan = open(&mut r, "Plan").0;
    let item = copy(&r).meta.id;
    let args = format!(r#"{{"items":["{item}"],"type":"800"}}"#);
    call(&mut r, "copy_type", &args).unwrap();
    assert!(call(&mut r, "copy_type", &args).is_err());
    call(&mut r, "make_block", &format!(r#"{{"items":["{item}"],"base":[0,0],"name":"Wall"}}"#)).unwrap();
    call(&mut r, "place_block", r#"{"block":"Door","at":[3000,0]}"#).unwrap();
    call(&mut r, "place_block", r#"{"block":"Door","at":[5000,0],"type":"800"}"#).unwrap();
    call(&mut r, "place_block", r#"{"block":"Wall","at":[7000,0]}"#).unwrap();
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.drag(p(2800.0, 1100.0), p(6200.0, -300.0));
    assert_eq!(r.pad.chrome().copies.expect("two doors").items.len(), 2);
    // Two doors and a wall have no fields in common, and a wall alone has none.
    r.drag(p(2800.0, 1100.0), p(8200.0, -300.0));
    assert_eq!((r.pad.chrome().status.selected, r.pad.chrome().copies), (3, None));
    r.drag(p(6800.0, 1100.0), p(8200.0, -300.0));
    assert_eq!((r.pad.chrome().status.selected, r.pad.chrome().copies), (1, None));
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    let args = format!(r#"{{"figure":"{plan}","scale":100,"middle":[100,100]}}"#);
    call(&mut r, "place_view", &args).unwrap();
    let view = copy(&r).meta.id;
    let why = call(&mut r, "copy_type", &format!(r#"{{"items":["{view}"],"type":"800"}}"#)).unwrap_err();
    assert!(why.contains("is not a copy of a block"), "{why}");
}
