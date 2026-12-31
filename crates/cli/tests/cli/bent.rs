//! A bar bent round its corners (6.3), by hand and by call: a handrail and a pipe hold their outline times their length, stand
//! the way a straight bar does, and one that has no room for its bend or crosses itself is refused by name.

use crate::bench::{act, call, click, pad};
use crate::simple::{built, close, parts};
use ludwig_book::json;
use ludwig_book::model::How;
use ludwig_engine::solids::Solids;
use ludwig_geometry::kernel::SectionPlane;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Pad, Request};
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// Up a stair, level on its landing, and round it.
const RAIL: [[f64; 3]; 4] = [[0.0, 0.0, 900.0], [3000.0, 0.0, 2700.0], [4000.0, 0.0, 2700.0], [4000.0, 1200.0, 2700.0]];

/// How long the middle of a bent row is: each corner loses twice its tangent, and has its arc for that.
fn long(row: &[[f64; 3]], bend: f64) -> f64 {
    let leg = |w: &[[f64; 3]]| [0, 1, 2].map(|k| w[1][k] - w[0][k]);
    let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let legs: Vec<[f64; 3]> = row.windows(2).map(leg).collect();
    let bends = legs.windows(2).map(|w| {
        let turn = (dot(w[0], w[1]) / (dot(w[0], w[0]) * dot(w[1], w[1])).sqrt()).acos();
        bend * (turn - 2.0 * (turn / 2.0).tan())
    });
    legs.iter().map(|l| dot(*l, *l).sqrt()).sum::<f64>() + bends.sum::<f64>()
}

fn refused(pad: &mut Pad, args: &str) -> String {
    let ask = Request { id: "bar".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    pad.propose(ask).map(|_| ()).unwrap_err().to_string()
}

fn notice(pad: &Pad) -> String {
    pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

/// Draws an outline with the figure's `polyline`, closed, and gives its id.
fn outline(pad: &mut Pad, refs: &str) -> String {
    call(pad, "polyline", &format!(r#"{{"refs":[{refs}],"closed":true}}"#));
    pad.book().sheet(pad.active_sheet()).unwrap().live().last().unwrap().meta.id.clone()
}

/// The corners of what a level plane or one square to x cuts, in order.
fn cut(pad: &Pad, origin: [f64; 3], normal: [f64; 3]) -> Vec<[i64; 3]> {
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(pad.book());
    let cut = solids.section(&SectionPlane { origin, normal }).unwrap();
    let points = cut.loops.iter().flat_map(|l| &l.edges).flat_map(|e| &e.points);
    let all: BTreeSet<[i64; 3]> = points.map(|p| p.map(|n| (n * 1000.0).round() as i64)).collect();
    all.into_iter().collect()
}

#[test]
fn a_bent_handrail_holds_its_outline_times_its_length_by_call() {
    let mut pad = pad(true);
    // Two of them, one over each side of the stair, are one part in two places.
    let other = RAIL.map(|[x, y, z]| [x, y - 5000.0, z]);
    call(&mut pad, "bar", &format!(r#"{{"radius":21,"bend":120,"lines":[{RAIL:?},{other:?}],"name":"Handrail"}}"#));
    let [rail] = &parts(&pad)[..] else { panic!("one part") };
    assert_eq!((rail.def.name.as_str(), rail.def.places.iter().count()), ("Handrail", 2));
    let solids = built(pad.book());
    close(solids[0].volume, PI * 21.0 * 21.0 * long(&RAIL, 120.0));
    assert_eq!(solids[0].pieces, 1);
    // Its ends are where the points are, and it lies its own thickness round them.
    let room = solids[0].room.unwrap();
    for (got, want) in [(room[1], -5021.0), (room[3], 4021.0), (room[4], 1200.0), (room[5], 2721.0)] {
        assert!((got - want).abs() < 1e-6, "{room:?}");
    }

    // Sharp corners are mitred: outside each takes what it gives inside. A tube has its hole all along.
    let mut pad = self::pad(true);
    call(&mut pad, "bar", &format!(r#"{{"radius":21,"wall":3,"bend":0,"lines":[{RAIL:?}]}}"#));
    close(built(pad.book())[0].volume, PI * (21.0 * 21.0 - 18.0 * 18.0) * long(&RAIL, 0.0));
    // Without a bend there is a bar for each piece, as before, and so there is for a row of two points with one.
    let mut pad = self::pad(true);
    call(&mut pad, "bar", &format!(r#"{{"radius":21,"lines":[{RAIL:?}]}}"#));
    call(&mut pad, "bar", r#"{"radius":21,"bend":120,"lines":[[[0,0,0],[0,0,900]]]}"#);
    assert_eq!(parts(&pad).len(), 4);
    assert!(parts(&pad).iter().all(|p| matches!(p.def.how, How::Depth(_))));
}

#[test]
fn an_uneven_outline_stands_in_a_bent_bar_as_in_a_straight_one() {
    // An angle: its foot to one side, and its leg up. Which side it is on may not change with the bend.
    let angle = "[0,0],[60,0],[60,10],[10,10],[10,80],[0,80]";
    for (first, up) in [([1000.0, 0.0, 0.0], ""), ([1000.0, 0.0, 700.0], ""), ([1000.0, 0.0, 0.0], r#","up":[0,1,0]"#)]
    {
        let made = |rest: &str| {
            let mut pad = pad(true);
            let id = outline(&mut pad, angle);
            call(
                &mut pad,
                "bar",
                &format!(r#"{{"outline":"{id}","bend":200,"lines":[[[0,0,0],{first:?}{rest}]]{up}}}"#),
            );
            cut(&pad, [300.0, 0.0, 0.0], [1.0, 0.0, 0.0])
        };
        let (straight, bent) = (made(""), made(",[1000,1000,1000]"));
        assert_eq!(straight.len(), 6, "{straight:?}");
        let near = straight.iter().flatten().zip(bent.iter().flatten()).all(|(a, b)| (a - b).abs() <= 1);
        assert!(near && bent.len() == 6, "{first:?} {up}: {bent:?} for {straight:?}");
    }
}

#[test]
fn a_rail_between_two_posts_of_its_own_lies_flat_on_them() {
    // It starts and ends upright, so the first leg that is not says which way is up: flat on top, 60 wide and 25 high.
    let mut pad = pad(true);
    let id = outline(&mut pad, "[0,0],[60,0],[60,25],[0,25]");
    let hoop = [[0.0, 0.0, 0.0], [0.0, 0.0, 900.0], [0.0, 2000.0, 900.0], [0.0, 2000.0, 0.0]];
    call(&mut pad, "bar", &format!(r#"{{"outline":"{id}","bend":100,"lines":[{hoop:?}]}}"#));
    let solid = &built(pad.book())[0];
    close(solid.volume, 60.0 * 25.0 * long(&hoop, 100.0));
    let room = [-30.0, -12.5, 0.0, 30.0, 2012.5, 912.5];
    assert!(solid.room.unwrap().iter().zip(room).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", solid.room);
}

#[test]
fn a_bent_bar_by_hand_goes_on_until_enter() {
    let mut pad = pad(true);
    act(&mut pad, r#"{"do":"pick","tool":"bar"}"#);
    act(&mut pad, r#"{"do":"text","text":"[21,900,null,null,120]"}"#);
    let corners = [(0.0, 0.0), (3000.0, 0.0), (3000.0, 1000.0)];
    for (x, y) in corners {
        click(&mut pad, Point2::new(x, y));
    }
    // There is no room for the bend between two corners so near each other: that pick is not taken, and the rest stays.
    click(&mut pad, Point2::new(3100.0, 1000.0));
    assert!(notice(&pad).contains("does not fit"), "{}", notice(&pad));
    assert!(parts(&pad).is_empty());
    act(&mut pad, r#"{"do":"finish"}"#);
    let row = corners.map(|(x, y)| [x, y, 900.0]);
    assert_eq!(parts(&pad).len(), 1, "{}", notice(&pad));
    let by_hand = built(pad.book())[0].clone();
    close(by_hand.volume, PI * 21.0 * 21.0 * long(&row, 120.0));
    let mut called = self::pad(true);
    call(&mut called, "bar", &format!(r#"{{"radius":21,"bend":120,"lines":[{row:?}]}}"#));
    let by_call = &built(called.book())[0];
    let rooms = by_hand.room.unwrap().into_iter().zip(by_call.room.unwrap());
    assert!(rooms.into_iter().all(|(a, b)| (a - b).abs() < 1e-6), "{:?} for {:?}", by_hand.room, by_call.room);

    // It climbs evenly between the two heights typed, and the last corner again ends it too.
    act(&mut pad, r#"{"do":"pick","tool":"bar"}"#);
    act(&mut pad, r#"{"do":"text","text":"[21,0,2000,null,120]"}"#);
    for (x, y) in [(0.0, 5000.0), (3000.0, 5000.0), (3000.0, 6000.0), (3000.0, 6000.0)] {
        click(&mut pad, Point2::new(x, y));
    }
    assert_eq!(parts(&pad).len(), 2, "{}", notice(&pad));
    let row = [[0.0, 5000.0, 0.0], [3000.0, 5000.0, 1500.0], [3000.0, 6000.0, 2000.0]];
    close(built(pad.book())[1].volume, PI * 21.0 * 21.0 * long(&row, 120.0));
}

#[test]
fn what_has_no_room_to_bend_or_crosses_itself_is_refused_by_name() {
    let mut pad = pad(true);
    for (args, why) in [
        (r#""radius":21,"bend":20,"lines":[[[0,0,0],[900,0,0],[900,900,0]]]"#, "tighter than the bar is thick"),
        (r#""radius":21,"bend":-5,"lines":[[[0,0,0],[900,0,0],[900,900,0]]]"#, "bend"),
        (r#""radius":21,"bend":500,"lines":[[[0,0,0],[900,0,0],[900,400,0]]]"#, "does not fit at corner 2"),
        (r#""radius":21,"bend":50,"lines":[[[0,0,0],[900,0,0],[900,900,0],[0,0,0]]]"#, "`sweep`"),
        (r#""radius":21,"bend":50,"lines":[[[0,0,0],[900,0,0],[900,0,0],[0,900,0]]]"#, "one place"),
        (r#""radius":21,"bend":50,"lines":[[[0,0,0],[900,0,0],[100,0,0]]]"#, "straight back at corner 2"),
    ] {
        let said = refused(&mut pad, &format!("{{{args}}}"));
        assert!(said.contains(why), "{args}: {said}");
    }
    // One that runs through itself is found when its solid is made, before anything is written.
    let knot = "[0,0,0],[2000,0,0],[2000,1000,0],[1000,1000,0],[1000,-1000,10]";
    let said = refused(&mut pad, &format!(r#"{{"radius":21,"bend":100,"lines":[[{knot}]]}}"#));
    assert!(said.contains("of the path meet"), "{said}");
    assert!(parts(&pad).is_empty());
}
