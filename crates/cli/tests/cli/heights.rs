//! The pointer says how high a solid goes, and the solid is shown on the way (2.28, V419): in 3D up and down along its upright, on the
//! drawing by how far away it is. What is shown are the edges of the solid that a click then makes.

use crate::bench::{act, call, click, hover, pad};
use crate::lofted::drawn;
use crate::simple::{built, last, parts};
use ludwig_engine::solids::Solids;
use ludwig_geometry::kernel::{CurveKind, EdgeInfo};
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Pad;
use std::collections::BTreeSet;

/// Two ways to the eye, one long, and how much of an upright shows from each: from the south, and from the south east and lower.
const EYES: [([f64; 3], f64); 2] = [([0.0, -0.6, 0.8], 0.6), ([0.48, -0.64, 0.6], 0.8)];
const MM_PER_PX: f64 = 2.0;

/// The pointer in a parallel view, so many px up the screen from where the foot of the upright shows.
fn point(pad: &mut Pad, foot: [f64; 3], (eye, shows): ([f64; 3], f64), px: f64, take: bool) {
    let up = [0, 1, 2].map(|k| (f64::from(u8::from(k == 2)) - eye[k] * eye[2]) / shows);
    let [x, y, z] = [0, 1, 2].map(|k| foot[k] + up[k] * px * MM_PER_PX);
    let [i, j, k] = eye;
    act(
        pad,
        &format!(
            r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[{i},{j},{k}],"mm_per_px":{MM_PER_PX},"take":{take}}}"#
        ),
    );
}

fn in_3d(pad: &mut Pad) {
    act(pad, r#"{"do":"in_view","space":true}"#);
}

fn grid(p: [f64; 3]) -> [i64; 3] {
    p.map(|n| (n * 1000.0).round() as i64)
}

/// The straight pieces the tool shows, each once whichever way it runs.
fn shown(pad: &Pad) -> BTreeSet<[[i64; 3]; 2]> {
    let edges = &pad.space().expect("something is shown in the model").edges;
    edges.iter().map(|e| ends(e.map(|p| [p.x, p.y, p.z]))).collect()
}

fn ends(edge: [[f64; 3]; 2]) -> [[i64; 3]; 2] {
    let [a, b] = edge.map(grid);
    [a.min(b), a.max(b)]
}

/// The edges of the newest solid, as our engine has them. Its figure lies where the model's zero is.
fn made(pad: &Pad) -> Vec<EdgeInfo> {
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(pad.book());
    let Some(Ok(placed)) = solids.part(&last(pad)) else { panic!("no solid") };
    placed.shape.edges.clone()
}

/// A room of 4000 by 3000 with a corner cut off, and a shaft in it.
fn room(pad: &mut Pad) -> String {
    call(pad, "rectangle", r#"{"corners":[[1000,1000],[1500,1800]]}"#);
    drawn(pad, "polyline", r#"{"refs":[[0,0],[4000,0],[4000,2000],[3000,3000],[0,3000]],"closed":true}"#)
}

/// The command with nothing but its height open, and the foot of its upright.
fn begun(pad: &mut Pad, id: &str) -> [f64; 3] {
    let picks: &[(f64, f64)] = match id {
        "extrude" => &[(2000.0, 0.0)],
        "loft" => &[(2000.0, 0.0), (7000.0, 0.0)],
        "box" => &[(6000.0, 0.0), (6600.0, 400.0)],
        _ => &[(6000.0, 0.0), (6500.0, 0.0)],
    };
    match id {
        "extrude" => drop(room(pad)),
        "loft" => {
            call(pad, "rectangle", r#"{"corners":[[0,0],[4000,2000]]}"#);
            call(pad, "rectangle", r#"{"corners":[[6000,0],[8000,1000]]}"#);
        }
        _ => {}
    }
    act(pad, &format!(r#"{{"do":"pick","tool":"{id}"}}"#));
    picks.iter().for_each(|(x, y)| click(pad, Point2::new(*x, *y)));
    assert!(parts(pad).is_empty(), "{id}: its height is open");
    let (x, y) = *picks.last().unwrap();
    [x, y, 0.0]
}

#[test]
fn in_3d_the_pointer_goes_up_with_the_solid_at_any_angle() {
    for id in ["extrude", "loft", "box", "cylinder", "cone", "helix"] {
        for eye in EYES {
            let mut pad = pad(true);
            let foot = begun(&mut pad, id);
            in_3d(&mut pad);
            // Up the screen by what 900 mm of an upright shows as, by way of 400.
            for (high, take) in [(400.0, false), (900.0, false), (900.0, true)] {
                if take {
                    let run = pad.space().unwrap().run.expect("the line up");
                    let [low, top] = run.map(|p| grid([p.x, p.y, p.z]));
                    assert_eq!((low, top[2]), (grid(foot), 900_000), "{id}");
                }
                point(&mut pad, foot, eye, high * eye.1 / MM_PER_PX, take);
            }
            let solids = built(pad.book());
            assert_eq!(solids.len(), 1, "{id}: {:?}", pad.chrome().notice);
            let room = solids[0].room.unwrap();
            // The bar of a helix goes round its way, so its room is more.
            assert!(id == "helix" || (room[5] - 900.0).abs() < 1e-6, "{id} from {eye:?}: {room:?}");
            assert!(id != "helix" || room[5] > 900.0 && room[5] < 1000.0, "{room:?}");
        }
    }
}

#[test]
fn what_is_shown_on_the_way_is_the_solid_that_is_made() {
    for id in ["extrude", "box", "loft"] {
        for deep in [true, false] {
            let mut pad = pad(true);
            let foot = begun(&mut pad, id);
            let away = Point2::new(foot[0], foot[1] - 900.0);
            if deep {
                in_3d(&mut pad);
                point(&mut pad, foot, EYES[0], 270.0, false);
            } else {
                hover(&mut pad, away);
            }
            let before = shown(&pad);
            if deep {
                point(&mut pad, foot, EYES[0], 270.0, true)
            } else {
                click(&mut pad, away)
            }
            let edges = made(&pad);
            assert!(edges.iter().all(|e| e.kind == CurveKind::Line));
            let after: BTreeSet<_> = edges.iter().map(|e| ends([e.start, e.end])).collect();
            assert_eq!(before, after, "{id}, in 3D: {deep}");
        }
    }
}
