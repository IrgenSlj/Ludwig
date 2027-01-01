//! Places and lengths typed in the command line (V150, T3). The same drawing by hand, by line and by call is the same
//! to the bit, and the hand and the line may take turns inside one command.

use crate::rig::Rig;
use crate::rig::line::{answer, ludwig, ludwig_with, not_a_place, said, start, talk, tools, typed, ways};
use crate::rig::p;
use ludwig_book::json;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Mods, Phase};

/// A number as it is read back to the bit.
fn n(x: f64) -> String {
    json::to_string(&x)
}

fn place(at: Point2) -> String {
    format!("{},{}", n(at.x), n(at.y))
}

/// Everything in the book but when it was made. What was drawn is numbered as it comes, since a look at the pointer
/// may use up a name.
pub fn kept(r: &Rig) -> String {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let book = r.pad.book().to_json();
    let mut names: Vec<&str> = Vec::new();
    let mut all = String::new();
    for (i, part) in book.split("\"at_ms\":").enumerate() {
        let part = if i == 0 { part } else { &part[digits(part)..] };
        for (i, part) in part.split("\"7-").enumerate() {
            let (name, rest) = part.split_at(if i == 0 { 0 } else { digits(part) });
            if i > 0 {
                let at = names.iter().position(|n| *n == name).unwrap_or(names.len());
                if at == names.len() {
                    names.push(name);
                }
                all += &format!("\"new {at}");
            }
            all += rest;
        }
    }
    all
}

/// What is on the sheet: each body and where it lies.
pub fn drawn(r: &Rig) -> Vec<String> {
    r.drawn().iter().map(|i| json::to_string(&i.body) + &json::to_string(&i.place)).collect()
}

/// The pointer rests at a place of the sheet.
fn point(r: &mut Rig, at: Point2) {
    let at = r.pad.viewport().to_screen(at);
    r.ev(Phase::Move, at);
}

/// Clear of every edge, and of the guides from one to the next.
const FREE: [(f64, f64); 4] = [(300.0, 420.0), (696.7, 724.4), (524.5, 1140.1), (826.0, 908.8)];
/// On two sides of the frame that meet in a corner, then in the open.
const EDGES: [(f64, f64); 4] = [(0.0, 500.0), (400.0, 0.0), FREE[0], FREE[1]];

/// They draw a tap to what is near it, so a typed place on an edge is another one than a tap there.
const SNAPS: [&str; 32] = [
    "move",
    "copy",
    "rotate",
    "mirror",
    "scale",
    "align",
    "array",
    "line",
    "polyline",
    "smooth_curve",
    "construction_line",
    "circle",
    "arc",
    "ellipse",
    "spiral",
    "rectangle",
    "polygon",
    "break",
    "dimension",
    "leader",
    "level_mark",
    "stretch",
    "move_edge",
    "place_view",
    "part_list",
    "place_block",
    "section",
    "elevation",
    "named_value",
    "text",
    "typewriter",
    "make_block",
];

/// A tool in hand, in one of its ways, on the sheet it has something to work on; near enough that a hand's tap in the
/// open is drawn to nothing.
pub fn ready(mode: Mode, tool: &str, way: usize) -> Rig {
    let mut r = ludwig_with(mode, tool);
    if r.pad.chrome().status.selected == 0 {
        r.cmd(r#"{"do":"select","sheet":"frame"}"#);
        r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    }
    (0..way).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
    r.pad.wheel(p(0.0, 0.0), p(0.0, -5e4), Mods { ctrl: true, ..Mods::default() }, r.t);
    r
}

#[test]
fn a_typed_place_is_a_tap_there_for_every_tool() {
    let mut wrong = Vec::new();
    // Restore asks for its things: there a tap beside a line begins a window, and a typed place takes what is round it (V398).
    for (mode, e) in tools().into_iter().filter(|(mode, e)| *mode != Mode::Solid && e.id != "restore") {
        let edges = if SNAPS.contains(&e.id) { &[][..] } else { &EDGES };
        for way in 0..ways(&talk(&ludwig_with(mode, e.id))) {
            for places in [&FREE[..], edges] {
                let (mut hand, mut line) = (ready(mode, e.id, way), ready(mode, e.id, way));
                let mut shown = hand.pad.chrome();
                for (i, at) in places.iter().enumerate() {
                    // It has ended, or waits for words now; or numbers with commas are the grid's next steps (V240).
                    if e.id == "grid" && i > 0 || shown.line.command.is_none() || shown.talk.wants.is_empty() {
                        break;
                    }
                    let at = hand.tap(p(at.0, at.1));
                    line.t = hand.t;
                    line.pad.tick(line.t);
                    typed(&mut line, &place(at));
                    shown = hand.pad.chrome();
                    let is = line.pad.chrome();
                    let notice = [&shown, &is].map(|c| c.notice.as_ref().map(|n| n.text.clone()));
                    let same = [
                        kept(&line) == kept(&hand),
                        is.talk == shown.talk,
                        is.status == shown.status,
                        is.tool == shown.tool,
                        notice[0] == notice[1],
                    ];
                    if same != [true; 5] {
                        wrong.push(format!("{} way {way} place {i} of {places:?}: {same:?} {notice:?}", e.id));
                        break;
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_typed_place_is_drawn_to_nothing_near_it() {
    for (tool, texts, at) in [
        ("line", &["0.4,0.3", "@500,0", ""][..], "[0.4,0.3]"),
        ("circle", &["0.4,0.3", "20"], "[20.4,0.3]"),
        ("dimension", &["0.4,0.3", "600.2,0.3", "300,-100"], "[0.4,0.3]"),
        ("section", &["600,0.3", "600.2,1449.7", "0,0"], "[600.0,0.3,0.0]"),
    ] {
        let mut line = ready(Mode::Design, tool, 0);
        texts.iter().for_each(|text| typed(&mut line, text));
        assert!(kept(&line).contains(at), "{tool}: {}", kept(&line));
    }
    let mut hand = ready(Mode::Design, "line", 0);
    hand.tap(p(0.4, 0.3));
    hand.tap(p(500.0, -300.0));
    typed(&mut hand, "");
    assert!(drawn(&hand).join("").contains("\"start\":[0.0,0.0]"), "a tap there goes to the corner");
}

/// The same drawing by a program: `items` stands for what is on the sheet.
fn called(mut r: Rig, id: &str, args: &str) -> Rig {
    let items: Vec<&str> = r.sheet().live().map(|i| i.meta.id.as_str()).collect();
    let args = args.replace(":items", &format!(":{}", json::to_string(&items)));
    let made = r.pad.call(id, &json::parse(&args).unwrap(), vec![]).unwrap_or_else(|e| panic!("{id} {args}: {e}"));
    let (base, name) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &name).unwrap();
    r
}

/// A place on a guide, as a call writes it.
fn guided(from: &str, deg: i32, d: f64) -> String {
    format!(r#"{{"on":"along","guide":{{"through":[{from}],"deg":{deg}}},"d":{}}}"#, n(d))
}

#[test]
fn a_drawing_typed_is_the_one_a_call_makes() {
    let far = guided("500,200", 45, 3000.0);
    let up = guided("0,0", 90, 1000.0);
    let rows: [(&str, usize, &[&str], String); 29] = [
        ("line", 0, &["500,200", "@3000,0", ""], r#"{"refs":[[500,200],[3500,200]]}"#.into()),
        ("line", 0, &["500,200", "3000<45", ""], format!(r#"{{"refs":[[500,200],{far}]}}"#)),
        ("line", 0, &["500,200", "@3000<45", ""], format!(r#"{{"refs":[[500,200],{far}]}}"#)),
        ("line", 0, &["500,200", "-3000<225", ""], format!(r#"{{"refs":[[500,200],{far}]}}"#)),
        ("line", 0, &["500,", "200", "@3000,", "-10", ""], r#"{"refs":[[500,200],[3500,190]]}"#.into()),
        (
            "polyline",
            0,
            &["0,0", "@500,0", "@0,300", "c"],
            r#"{"refs":[[0,0],[500,0],[500,300]],"closed":true}"#.into(),
        ),
        (
            "polyline",
            0,
            &["0,0", "@500,0", "@0,300", "0,0"],
            r#"{"refs":[[0,0],[500,0],[500,300]],"closed":true}"#.into(),
        ),
        ("smooth_curve", 0, &["0,0", "1000,600", "2500,0", ""], r#"{"refs":[[0,0],[1000,600],[2500,0]]}"#.into()),
        ("circle", 0, &["500,200", "250"], r#"{"center":[500,200],"radius":250}"#.into()),
        ("circle", 0, &["500,200", "@250,0"], r#"{"center":[500,200],"radius":250}"#.into()),
        ("circle", 1, &["500,200", "600<0"], r#"{"diameter":[[500,200],[1100,200]]}"#.into()),
        ("circle", 2, &["0,0", "@300,0", "@0,400"], r#"{"through":[[0,0],[300,0],[300,400]]}"#.into()),
        ("arc", 0, &["0,0", "500,500", "1000,0"], r#"{"through":[[0,0],[500,500],[1000,0]]}"#.into()),
        ("arc", 1, &["500,0", "0,0", "90"], r#"{"start":[500,0],"center":[0,0],"end":[0,500],"ccw":true}"#.into()),
        ("arc", 2, &["500,0", "0,0", "-90"], r#"{"start":[500,0],"center":[0,0],"end":[0,-500],"ccw":false}"#.into()),
        ("arc", 3, &["0,0", "1000,0", "@0,200"], r#"{"start":[0,0],"end":[1000,0],"radius":725,"side":"left"}"#.into()),
        ("ellipse", 0, &["0,0", "800,0", "500"], r#"{"center":[0,0],"axis_ends":[[800,0]],"half_width":500}"#.into()),
        ("ellipse", 1, &["-800,0", "800,0", "500"], r#"{"axis_ends":[[-800,0],[800,0]],"half_width":500}"#.into()),
        ("spiral", 0, &["0,0", "500,0", "2000"], r#"{"center":[0,0],"from":[500,0],"radius":2000,"turns":3}"#.into()),
        ("construction_line", 0, &["0,3000", "30"], r#"{"from":[0,3000],"degrees":30}"#.into()),
        ("rectangle", 0, &["10,20", "@400,300"], r#"{"corners":[[10,20],[410,320]]}"#.into()),
        ("polygon", 0, &["0,0", "@500,0"], r#"{"sides":6,"vertex":[[0,0],[500,0]]}"#.into()),
        ("move", 0, &["0,0", "@1000,0"], r#"{"items":items,"base":[0,0],"target":[1000,0]}"#.into()),
        ("copy", 0, &["0,0", "1000<90"], format!(r#"{{"items":items,"base":[0,0],"target":{up}}}"#)),
        ("rotate", 0, &["0,0", "22.5"], r#"{"items":items,"base":[0,0],"degrees":22.5}"#.into()),
        ("mirror", 0, &["0,0", "1000<90"], format!(r#"{{"items":items,"base":[0,0],"target":{up}}}"#)),
        ("scale", 0, &["0,0", "2"], r#"{"items":items,"base":[0,0],"factor":2}"#.into()),
        ("scale", 0, &["0,0", "r", "@200,0", "500"], r#"{"items":items,"base":[0,0],"factor":2.5}"#.into()),
        (
            "array",
            0,
            &["columns4", "rows3", "0,0", "@1200,900"],
            r#"{"items":items,"columns":4,"rows":3,"spacing":[1200,900]}"#.into(),
        ),
    ];
    for (tool, way, texts, args) in rows {
        let mut line = ready(Mode::Design, tool, way);
        let before = drawn(&line);
        let said: Vec<String> = texts.iter().map(|text| said(&mut line, text)).collect();
        let call = called(ready(Mode::Design, tool, way), tool, &args);
        assert_ne!(drawn(&line), before, "{tool} {texts:?} drew nothing: {said:?}");
        assert_eq!(drawn(&line), drawn(&call), "{tool} {texts:?}: {said:?}");
    }
}

#[test]
fn a_length_goes_to_the_pointer_and_an_angle_its_own_way() {
    // Within reach of a direction the line is drawn along it, and the length too; a negative one goes back.
    for (deg, to) in [(0, (900.0, 0.4)), (45, (700.0, 700.3)), (90, (-0.3, 800.0)), (210, (-866.0, -500.2))] {
        for d in [3000.0, -12.5] {
            let mut r = ready(Mode::Design, "line", 0);
            let from = r.tap(p(300.0, 420.0));
            point(&mut r, p(from.x + to.0, from.y + to.1));
            assert_eq!(said(&mut r, &n(d)), "");
            typed(&mut r, "");
            let refs = format!(r#"{{"refs":[[{}],{}]}}"#, place(from), guided(&place(from), deg, d));
            assert_eq!(drawn(&r), drawn(&called(ready(Mode::Design, "line", 0), "line", &refs)), "{deg} {d}");
        }
    }
    let mut r = ready(Mode::Design, "line", 0);
    typed(&mut r, "0,0");
    point(&mut r, p(300.0, 400.0));
    let to = talk(&r);
    typed(&mut r, "@500");
    assert_eq!(talk(&r).wants, to.wants);
    typed(&mut r, "");
    let made = drawn(&r).join("");
    assert!(made.contains("299.99") || made.contains("300.0"), "3 to 4, and no guide near: {made}");
}

#[test]
fn a_measure_typed_is_to_where_the_hand_began() {
    let mut r = ready(Mode::Design, "circle", 0);
    let at = r.tap(p(300.0, 420.0));
    point(&mut r, p(900.0, 20.0));
    typed(&mut r, "250");
    let args = format!(r#"{{"center":[{}],"radius":250}}"#, place(at));
    assert_eq!(drawn(&r), drawn(&called(ready(Mode::Design, "circle", 0), "circle", &args)));
    // How high an arc bows, and a rectangle stands, is to the side the pointer is on.
    for (y, side) in [(300.0, "left"), (-300.0, "right")] {
        let mut r = ready(Mode::Design, "arc", 3);
        ["0,0", "1000,0"].iter().for_each(|text| typed(&mut r, text));
        point(&mut r, p(400.0, y));
        typed(&mut r, "200");
        let args = format!(r#"{{"start":[0,0],"end":[1000,0],"radius":725,"side":"{side}"}}"#);
        assert_eq!(drawn(&r), drawn(&called(ready(Mode::Design, "arc", 3), "arc", &args)), "{side}");
        let mut r = ready(Mode::Design, "rectangle", 1);
        ["10,20", "@400,0"].iter().for_each(|text| typed(&mut r, text));
        point(&mut r, p(200.0, 20.0 + y));
        typed(&mut r, "30");
        let to = 20.0 + 30.0 * y.signum();
        assert!(drawn(&r).join("").contains(&format!("[410.0,{}]", n(to))), "{side}: {:?}", drawn(&r));
    }
}

#[test]
fn the_hand_and_the_line_take_turns_in_one_command() {
    let mut r = ready(Mode::Design, "polyline", 0);
    let a = r.tap(p(300.0, 420.0));
    typed(&mut r, "@500,0");
    let c = r.tap(p(696.7, 724.4));
    typed(&mut r, "@0,-90.5");
    typed(&mut r, &place(a));
    let refs = [a, p(a.x + 500.0, a.y), c, p(c.x, c.y - 90.5)].map(|at| format!("[{}]", place(at))).join(",");
    let call = called(ready(Mode::Design, "polyline", 0), "polyline", &format!(r#"{{"refs":[{refs}],"closed":true}}"#));
    assert_eq!(drawn(&r), drawn(&call));

    // Right after a click, without a move of the mouse.
    let mut r = ready(Mode::Design, "move", 0);
    let a = r.tap(p(300.0, 420.0));
    typed(&mut r, "@500,0");
    let args = format!(r#"{{"items":items,"base":[{}],"target":[{},{}]}}"#, place(a), n(a.x + 500.0), n(a.y));
    assert_eq!(drawn(&r), drawn(&called(ready(Mode::Design, "move", 0), "move", &args)));
    // `@` is the last place, in the next command too; a click that only selects is none.
    r.tap(p(900.0, 900.0));
    start(&mut r, "circle");
    typed(&mut r, "@");
    typed(&mut r, "20");
    let made = drawn(&r).pop().unwrap();
    assert!(made.contains(&n(a.x + 500.0 + 20.0)), "{made}");
}

#[test]
fn what_cannot_be_placed_is_told_in_words() {
    let mut r = ludwig(Mode::Design);
    for text in ["500,200", "3000", "@", "3000<45", "500,"] {
        assert_eq!(said(&mut r, text), "Start a command first, such as Line.", "{text}");
    }
    // Before the first place all is measured from 0,0 (V398).
    for (text, at) in [("@500,0", "500,0"), ("@", "0,0"), ("3000<0", "3000,0"), ("@3000", "3000,0")] {
        let from = |first: &str| {
            let mut r = ready(Mode::Design, "line", 0);
            assert_eq!([first, "700,900"].map(|text| said(&mut r, text)), [const { String::new() }; 2], "{first}");
            drawn(&r)
        };
        assert_eq!(from(text), from(at), "{text}");
    }
    let mut r = ready(Mode::Design, "line", 0);
    for text in ["5,6,7,8", "3000<", "12x", "@x", "--5,3"] {
        assert_eq!(said(&mut r, text), not_a_place(text), "{text}");
    }
    assert_eq!(said(&mut r, "1e15,0"), "That is further off than a drawing reaches.");
    // No pointer has been over the sheet: a length goes to the right.
    assert_eq!((said(&mut r, "0,0"), said(&mut r, "3000")), (String::new(), String::new()));
    assert_eq!(said(&mut r, "@"), "Line: that is the place it is at");
    assert_eq!(
        (said(&mut r, "500,"), said(&mut r, "")),
        (String::new(), "A coordinate has two numbers, such as 0,0.".into())
    );
    assert_eq!((said(&mut r, "500,"), said(&mut r, "3000<0")), (String::new(), String::new()));

    // Esc lets go of a place half typed, and of nothing else.
    typed(&mut r, "500,");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().tool, said(&mut r, "@0,300")), ("line", String::new()));

    let mut r = ready(Mode::Design, "rectangle", 0);
    let before = drawn(&r).len();
    let sides = ["0,0", "400", "200"].map(|text| said(&mut r, text));
    assert_eq!(
        (sides, drawn(&r).len()),
        ([const { String::new() }; 3], before + 1),
        "a number alone is a side, then the other"
    );
    let mut r = ready(Mode::Design, "circle", 0);
    typed(&mut r, "0,0");
    assert!(said(&mut r, "0").starts_with("Circle: the circle needs"), "{}", answer(&r));

    let mut r = ready(Mode::Design, "line", 0);
    typed(&mut r, "0,0");
    typed(&mut r, "");
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    start(&mut r, "line");
    assert_eq!(
        (said(&mut r, "@"), said(&mut r, "0,0")),
        (String::new(), "Line: that is the place it is at".into()),
        "a place is of its own sheet"
    );
    typed(&mut r, "");
    start(&mut r, "line");
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","locked":true}"#);
    assert_eq!(said(&mut r, "0,0"), "Line: sill is locked");
    let such = String::from("Start a command first, such as Box.");
    let mut r = ludwig(Mode::Solid);
    assert_eq!((said(&mut r, "500,200"), said(&mut r, "3000")), (such.clone(), such));
}

#[test]
fn the_empty_line_says_what_can_be_typed() {
    let takes = |r: &Rig| r.pad.chrome().line.takes;
    let after = |tool: &str, way: usize, texts: &[&str]| {
        let mut r = ready(Mode::Design, tool, way);
        texts.iter().for_each(|text| typed(&mut r, text));
        takes(&r)
    };
    assert_eq!(takes(&ludwig(Mode::Design)), "Enter repeats Line", "the page begins with Line in hand");
    assert_eq!(after("line", 0, &[]), "Length, or a coordinate");
    assert_eq!(after("trim", 0, &[]), "A coordinate, such as 0,0");
    assert_eq!(after("line", 0, &["500,"]), "The second number");
    assert_eq!(after("line", 0, &["500,200"]), "Length, @500,200 or 3000<45");
    // After the first number typed Tab goes on to the second: the angle of a length, the other side of a box.
    let tab = |tool: &str, texts: &[&str]| {
        let mut r = ready(Mode::Design, tool, 0);
        texts.iter().for_each(|text| typed(&mut r, text));
        r.pad.chrome().line.tab
    };
    assert_eq!((tab("line", &["500,200"]), tab("rectangle", &["500,200"])), (Some('<'), Some(',')));
    assert_eq!((tab("line", &[]), tab("circle", &["500,200"]), tab("fillet", &[])), (None, None, None));
    assert_eq!(after("circle", 0, &["500,200"]), "Radius, or a coordinate");
    assert_eq!(after("circle", 1, &["500,200"]), "Diameter, @500,200 or 3000<45");
    assert_eq!(after("rectangle", 0, &["500,200"]), "Its first side, or @4000,3000");
    assert_eq!(after("rectangle", 0, &["500,200", "400"]), "The second number");
    assert_eq!(after("fillet", 0, &[]), "Radius 25, or a coordinate", "it says what it keeps");
    assert_eq!(after("fillet", 0, &["radius"]), "Radius 25: Enter keeps it", "it is asked for by name");
    assert_eq!(after("rotate", 0, &["0,0"]), "Angle, or a coordinate");
}

/// V322: a length is typed as it is said or worked out, `3m`, `27.5cm` or `6000/7`, wherever one is asked for.
#[test]
fn a_length_takes_its_unit_and_a_sum() {
    let line = |texts: &[&str]| {
        let mut r = ready(Mode::Design, "line", 0);
        texts.iter().for_each(|text| assert_eq!(said(&mut r, text), "", "{text}"));
        typed(&mut r, "");
        drawn(&r)
    };
    let plain = |to: &str| line(&["0,0", to]);
    for (text, to) in [
        ("3m<0", "3000<0"),
        ("1.005 m<0", "1005<0"),
        ("27.5cm<90", "275<90"),
        ("@3M,20cm", "3000,200"),
        ("6000/8,(1200-90)/2", "750,555"),
        ("2*450+90<0", "990<0"),
        ("1m-10cm/2,-(3+4)*100", "950,-700"),
        ("1000<360/8", "1000<45"),
    ] {
        assert_eq!(plain(text), plain(to), "{text}");
    }
    // A number of a tool, by its name and alone; and one that is no length has no unit.
    let mut r = ready(Mode::Design, "fillet", 0);
    assert_eq!((said(&mut r, "r25cm"), said(&mut r, "1m/8")), ("Radius 250".into(), "Radius 125".into()));
    typed(&mut r, "radius");
    assert_eq!(said(&mut r, "(20+4)/2"), "Radius 12");
    let mut r = ready(Mode::Design, "polygon", 0);
    assert_eq!(
        (said(&mut r, "sides 3m"), said(&mut r, "sides 2*4")),
        ("Sides: a whole number from 3 up.".into(), "Sides 8".into())
    );
    let mut r = ready(Mode::Design, "rotate", 0);
    typed(&mut r, "0,0");
    let before = drawn(&r);
    assert_eq!(said(&mut r, "3m"), "Angle: a number without a unit.");
    assert_eq!(drawn(&r), before);
    let mut r = ready(Mode::Design, "line", 0);
    typed(&mut r, "0,0");
    for text in ["3km", "1000/0", "(3+4", "3+", "3mm4", "<", "()", "2**3", "3000<1m", &"(".repeat(3000)] {
        assert_eq!(said(&mut r, text), not_a_place(text), "{text}");
    }
}

/// V322: what is pasted, or typed with spaces in it, is one word after the other, as if each had its own Enter.
#[test]
fn words_with_spaces_between_them_are_typed_one_after_the_other() {
    let one_by_one = |texts: &[&str]| {
        let mut r = ready(Mode::Design, "select", 0);
        texts.iter().for_each(|text| typed(&mut r, text));
        r
    };
    let same = |text: &str, texts: &[&str]| {
        let (a, b) = (one_by_one(&[text, ""]), one_by_one(&[texts, &[""]].concat()));
        assert_eq!(drawn(&a), drawn(&b), "{text}");
        assert_eq!(a.pad.chrome().line.wrong, "", "{text}");
    };
    same("polyline 0,0 3m,0 @0,200/2 c", &["polyline", "0,0", "3000,0", "@0,100", "c"]);
    same("circle 100, 200 30", &["circle", "100,200", "30"]);
    same("fillet r 25 0", &["fillet", "radius", "25", "0"]);
    same("Construction line 0,0 45", &["construction_line", "0,0", "45"]);
    // It stops where it is not understood, and the rest stays to be put right.
    let mut r = one_by_one(&["line 0,0 500,0 qqqq 500,500"]);
    let line = r.pad.chrome().line;
    assert_eq!((line.command, line.wrong.as_str()), (Some("Line"), "qqqq 500,500"));
    assert_eq!(answer(&r), "No command “qqqq”.");
    typed(&mut r, "500,500");
    typed(&mut r, "");
    assert_eq!(drawn(&r), drawn(&one_by_one(&["line", "0,0", "500,0", "500,500", ""])));
    // What begins with no word of the line's does nothing at all.
    let r = one_by_one(&["qqqq line 0,0"]);
    assert_eq!((r.pad.chrome().line.command, drawn(&r)), (None, drawn(&one_by_one(&[]))));
    assert!(answer(&r).starts_with("No command “qqqq line 0,0”."), "{}", answer(&r));
    let r = one_by_one(&["line up the walls"]);
    assert_eq!(r.pad.chrome().line.command, None, "a sentence is no series: it has no number in it");
}

/// V385: the sides and the height of a box are typed one after the other, each a number alone.
#[test]
fn a_box_is_typed_side_by_side_and_then_its_height() {
    let made = |texts: &[&str]| {
        let mut r = ready(Mode::Design, "box", 0);
        texts.iter().for_each(|text| typed(&mut r, text));
        let part = r.pad.book().parts.last().unwrap_or_else(|| panic!("{texts:?} makes nothing: {}", answer(&r)));
        (drawn(&r), format!("{:?}", part.def.how))
    };
    let whole = made(&["0,0", "@3000,2000", "900"]);
    assert!(whole.1.contains("900"), "{}", whole.1);
    for texts in [&["0,0", "3000", "2000", "900"][..], &["0,0 3000 2000 900"], &["0,0", "3m", "2m", "90cm"]] {
        assert_eq!(made(texts), whole, "{texts:?}");
    }
    assert_ne!(made(&["0,0", "-3000", "2000", "900"]).0, whole.0, "a side below nothing goes the other way");
}

/// V385: what is measured round a middle needs no way: a polygon stands on its vertex along the sheet's x.
#[test]
fn a_radius_alone_makes_a_polygon_where_nothing_points() {
    let shape = |texts: &[&str]| {
        let mut r = ready(Mode::Design, "polygon", 0);
        texts.iter().for_each(|text| typed(&mut r, text));
        drawn(&r)
    };
    assert_eq!(shape(&["0,0", "500"]), shape(&["0,0", "500<0"]));
    assert_eq!(shape(&["0,0", "500"]).len(), shape(&[]).len() + 1);
}

/// V385: a finger hovers nowhere, so what it has picked is marked in 3D, and a height once typed has a key that makes it.
#[test]
fn a_shape_marks_its_first_place_and_a_typed_height_can_be_confirmed() {
    let mut r = ready(Mode::Design, "box", 0);
    let before = r.pad.book().parts.len();
    typed(&mut r, "0,0");
    assert_eq!(r.pad.space().expect("a mark").picks.len(), 1);
    typed(&mut r, "@3000,2000");
    assert!(!r.pad.chrome().talk.wants.contains("Enter"), "no height yet");
    r.cmd(r#"{"do":"text","text":"900"}"#);
    assert!(r.pad.chrome().talk.wants.contains("Enter makes it"), "{}", r.pad.chrome().talk.wants);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(r.pad.book().parts.len(), before + 1);
}

/// V385: a name that no hand runs says where the thing is set, and names each of its commands once.
#[test]
fn a_name_that_only_a_program_calls_says_where_a_hand_finds_it() {
    let mut r = ready(Mode::Design, "select", 0);
    assert_eq!(said(&mut r, "sheet"), "Drawing settings: New sheet (NS).");
    assert_eq!(said(&mut r, "level"), "Level: Level mark (LM).");
    assert_eq!(said(&mut r, "title block"), "Title block is set in Edit, at its row under Drawings in Layers.");
    assert_eq!(said(&mut r, "describe"), "Describe is set in Properties, with something selected.");
    assert_eq!(said(&mut r, "recipe"), "Recipe: the agent runs it, so ask for it in the AI window.");
    assert_eq!(said(&mut r, "keep recipe"), "Keep recipe: the agent runs it, so ask for it in the AI window.");
}

/// V385: with Text open where it was placed, what is typed is its words, as they were typed.
#[test]
fn words_typed_after_the_place_of_a_text_are_its_words() {
    let mut r = ready(Mode::Design, "text", 0);
    let before = drawn(&r).len();
    typed(&mut r, "0,5000");
    typed(&mut r, "Living room, 24 m²");
    assert_eq!(drawn(&r).len(), before + 1, "{}", answer(&r));
    assert!(drawn(&r).last().unwrap().contains("Living room, 24 m²"));
    assert_eq!(r.pad.chrome().line.command, Some("Text"), "the next one can be placed");
    typed(&mut r, "line");
    assert_eq!(r.pad.chrome().line.command, Some("Line"), "with none open a word is a command");
}

/// V385: Zoom takes its two corners typed, and Delete a place on what goes.
#[test]
fn zoom_and_delete_take_typed_places() {
    let mut r = ready(Mode::Design, "select", 0);
    typed(&mut r, "zoom 1000,1000");
    typed(&mut r, "3000,2000");
    let at = r.pad.viewport().at;
    let middle = r.pad.viewport().to_sheet(at);
    assert!(middle.distance(Point2::new(2000.0, 1500.0)) < 1.0, "{middle:?}");
    let before = drawn(&r).len();
    for text in ["line 9000,0 9000,900", "", "delete", "9000,500", ""] {
        typed(&mut r, text);
    }
    assert_eq!(drawn(&r).len(), before, "{}", answer(&r));
}

/// V385: a count typed after a count is the next one; by its name either is set again.
#[test]
fn the_columns_and_the_rows_of_an_array_are_typed_one_after_the_other() {
    let mut r = ready(Mode::Design, "line", 0);
    for text in ["line 9000,0 9000,900", "", "array 9000,500", "", "3"] {
        typed(&mut r, text);
    }
    assert_eq!(answer(&r), "Columns 3");
    assert_eq!(said(&mut r, "2"), "Rows 2");
    assert_eq!(said(&mut r, "columns 4"), "Columns 4");
}

/// V385: after a radius typed by its name a number is the height.
#[test]
fn after_a_named_radius_a_number_is_the_height() {
    let mut r = ready(Mode::Design, "cylinder", 0);
    let before = r.pad.book().parts.len();
    for text in ["0,6000", "r500", "3000"] {
        typed(&mut r, text);
    }
    assert_eq!(r.pad.book().parts.len(), before + 1, "{}", answer(&r));
}

/// V385: what Enter could not do is said in the line, and Area says what it read.
#[test]
fn enter_and_area_answer_in_the_line() {
    let mut r = ready(Mode::Design, "line", 0);
    for text in ["line 9000,0 9000,900", "", "join 9000,500", ""] {
        typed(&mut r, text);
    }
    assert_eq!(answer(&r), "Join: select two lines or more whose ends meet");
    for text in ["rectangle 0,6000 3000,8000", "area"] {
        typed(&mut r, text);
    }
    assert_eq!(said(&mut r, "1000,7000"), "Area: 6.00 m²");
}

/// V385: the dimension says what the next pick is.
#[test]
fn a_dimension_says_which_pick_is_next() {
    let mut r = ready(Mode::Design, "dimension", 0);
    let wants = |r: &Rig| r.pad.chrome().talk.wants.to_string();
    typed(&mut r, "0,6000");
    assert!(wants(&r).starts_with("Pick the second point"), "{}", wants(&r));
    typed(&mut r, "3000,6000");
    assert!(wants(&r).starts_with("Pick where the number stands"), "{}", wants(&r));
}
