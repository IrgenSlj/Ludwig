//! How high a solid goes, said by the pointer in the 3D view (2.28).
use super::*;

/// Extrude with the frame's outline selected before it, 1200 by 1450 with an opening, seen in 3D.
fn held() -> Rig {
    let mut r = posts();
    r.in_2d();
    run(&mut r, "select");
    r.pick(Point2::new(0.0, 700.0));
    run(&mut r, "extrude");
    r.in_3d();
    assert!(r.pad.chrome().aims, "{}", wants(&r));
    r
}

fn depth(r: &Rig) -> Option<f64> {
    let part = r.pad.book().parts.iter().rfind(|p| !p.meta.deleted && p.def.outline.0 == "outline")?;
    if let How::Depth(depth) = part.def.how { Some(depth) } else { None }
}

#[test]
fn an_outline_that_was_selected_goes_up_from_its_corner_at_one_click() {
    let mut r = held();
    assert!(wants(&r).contains("click how high"), "{}", wants(&r));
    sight(&mut r, [0.0, 0.0, 700.0], false, false);
    let space = r.pad.space().unwrap();
    // The outline and its opening, each four sides at both ends and four uprights.
    assert_eq!(space.edges.len(), 2 * 12);
    assert_eq!(space.run.unwrap().map(|p| p.z), [0.0, 700.0]);
    tap(&mut r, [0.0, 0.0, 700.0]);
    assert_eq!(depth(&r), Some(700.0), "{}", notice(&mut r));
}

#[test]
fn below_its_foot_nothing_is_made() {
    let mut r = held();
    tap(&mut r, [0.0, 0.0, -300.0]);
    assert_eq!(depth(&r), None);
}

#[test]
fn a_corner_says_its_own_height_and_the_hand_a_round_one() {
    let mut r = held();
    corner(&mut r, [3000.0, 0.0, 512.34]);
    assert_eq!(depth(&r), Some(512.34));
    let mut r = held();
    tap(&mut r, [0.0, 0.0, 512.34]);
    assert_eq!(depth(&r), Some(510.0));
    // A place on an edge that goes up is any height, so it is no reason for one that is not round.
    let mut r = held();
    r.cmd(
        r#"{"do":"sight","through":[0,0,512.34],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":2,"caught":"edge",
        "at":[0,0,512.34],"edge":[[0,0,0],[0,0,900]],"take":true}"#,
    );
    assert_eq!(depth(&r), Some(510.0));
}

#[test]
fn seen_from_above_it_is_how_far_away() {
    let mut r = held();
    r.cmd(r#"{"do":"sight","through":[0,-600,0],"eye":[0,0,1],"mm_per_px":2,"take":true}"#);
    assert_eq!(depth(&r), None, "from where it is measured");
    r.cmd(r#"{"do":"sight","through":[0,-1000,0],"eye":[0,0,1],"mm_per_px":2,"take":true}"#);
    assert_eq!(depth(&r), Some(400.0), "{}", notice(&mut r));
}

/// Its solid stands 2000 over the figure: what is shown and said goes up from there.
#[test]
fn a_solid_that_was_lifted_gets_its_new_height_from_where_it_stands() {
    let mut r = posts();
    call(&mut r, "extrude", r#"{"outline":"outline","depth":700,"holes":["opening"],"origins":[[0,0,2000]]}"#);
    r.in_2d();
    run(&mut r, "select");
    r.pick(Point2::new(0.0, 700.0));
    run(&mut r, "extrude");
    r.in_3d();
    sight(&mut r, [0.0, 0.0, 2900.0], false, false);
    assert_eq!(r.pad.space().unwrap().run.unwrap().map(|p| p.z), [2000.0, 2900.0]);
    tap(&mut r, [0.0, 0.0, 2900.0]);
    assert_eq!(depth(&r), Some(900.0), "{}", notice(&mut r));
}
