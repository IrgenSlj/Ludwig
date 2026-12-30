//! A solid scaled in the 3D view (1.3a): all ways, or along one axis of the figure in hand, up too.

use super::*;
use ludwig_book::model::Body;

/// Of each solid its name, how wide and how deep its outline is and how high it goes, and where the middles of its places are.
pub fn sizes(r: &Rig) -> Vec<(String, [i64; 3], Vec<[i64; 3]>)> {
    let book = r.pad.book();
    let whole = |n: f64| n.round() as i64;
    let of = |p: &Part| {
        let outline = book.sheet(&p.def.of).unwrap().item(&p.def.outline).unwrap();
        let Body::Path(line) = &outline.body else { panic!("a path") };
        let ends = line.path.curves().iter().flat_map(|c| [0.0, 0.5].map(|t| outline.place.apply(c.at(t))));
        let b = ludwig_math::interval::Box2::around(ends).unwrap();
        let How::Depth(depth) = p.def.how else { panic!("an extrusion") };
        let at = |p: Point3| [p.x, p.y, p.z].map(whole);
        let middle = b.min + (b.max - b.min) * 0.5;
        let places = p.def.places.iter().map(|p| at(p.frame.to_world(middle).unwrap())).collect();
        (p.def.name.clone(), [whole(b.max.x - b.min.x), whole(b.max.y - b.min.y), whole(depth)], places)
    };
    book.parts.iter().filter(|p| !p.meta.deleted).map(of).collect()
}

const ALL: [[i64; 3]; 4] = [[3000, 0, 0], [4000, 0, 0], [5000, 0, 0], [6000, 0, 0]];

/// Scale with the second post in hand, turned to this way.
fn scale(tabs: usize) -> Rig {
    let mut r = posts();
    run(&mut r, "scale");
    take(&mut r, 1);
    (0..tabs).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
    r
}

#[test]
fn a_post_is_scaled_all_ways_or_along_one_axis_by_a_number() {
    for (tabs, size) in [(0, [200, 200, 1000]), (1, [200, 100, 500]), (2, [100, 200, 500]), (3, [100, 100, 1000])] {
        let mut r = scale(tabs);
        corner(&mut r, [4000.0, 0.0, 0.0]);
        typed(&mut r, "2");
        assert_eq!(sizes(&r), [("Post".into(), size, ALL.to_vec())], "way {tabs}: {}", notice(&mut r));
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(sizes(&r), [("Post".into(), [100, 100, 500], ALL.to_vec())]);
    }
}

#[test]
fn it_is_pulled_from_a_corner_to_where_that_goes_and_shown_on_the_way() {
    let mut r = scale(3);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4050.0, 0.0, 500.0]);
    sight(&mut r, [4000.0, 0.0, 1500.0], true, false);
    let view = r.pad.space().unwrap();
    let top = view.edges.iter().flatten().map(|p| p.z).fold(0.0, f64::max);
    assert_eq!((top.round(), view.was.is_empty()), (1500.0, false));
    corner(&mut r, [4000.0, 0.0, 1500.0]);
    assert_eq!(sizes(&r)[0].1, [100, 100, 1500], "{}", notice(&mut r));
    // From half way up both its ends go.
    let mut r = scale(3);
    corner(&mut r, [4000.0, 0.0, 250.0]);
    typed(&mut r, "3");
    assert_eq!(sizes(&r)[0].1, [100, 100, 1500]);
    assert_eq!(sizes(&r)[0].2[2], [5000, 0, -500]);
}

#[test]
fn only_the_one_that_was_picked_changes_when_c_says_so() {
    let mut r = scale(1);
    assert!(wants(&r).contains("C changes only this one"), "{}", wants(&r));
    corner(&mut r, [4000.0, 0.0, 0.0]);
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    typed(&mut r, "2");
    let others = [ALL[0], ALL[2], ALL[3]].to_vec();
    let all = sizes(&r);
    assert_eq!((all[1].1, &all[1].2), ([200, 100, 500], &vec![ALL[1]]));
    assert_eq!(all[0], ("Post".into(), [100, 100, 500], others));
    r.cmd(r#"{"do":"undo"}"#);
    // The whole post has no others: C keeps it as it is, and makes a copy.
    let mut r = posts();
    run(&mut r, "scale");
    let post = part(&r, "Post").id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{post}"}}"#));
    enter(&mut r);
    assert!(wants(&r).contains("C makes a copy"), "{}", wants(&r));
    corner(&mut r, [3000.0, 0.0, 0.0]);
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    typed(&mut r, "2");
    let all = sizes(&r);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0], ("Post".into(), [100, 100, 500], ALL.to_vec()));
    assert_eq!((all[1].1, all[1].2[0]), ([200, 200, 1000], ALL[0]));
}

/// One of several places with a solid that stands in one alone: each of them changes, and nothing is there twice.
#[test]
fn beside_one_of_the_posts_a_solid_that_stands_alone_changes_itself() {
    let mut r = posts();
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    call(&mut r, "box", r#"{"corners":[[8000,0],[8100,200]],"height":300,"name":"Block"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    run(&mut r, "scale");
    pick(&mut r, 1);
    let block = part(&r, "Block").id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{block}"}}"#));
    enter(&mut r);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    typed(&mut r, "2");
    let said = notice(&mut r);
    let of = |name: &str| sizes(&r).into_iter().filter(|s| s.0.starts_with(name)).map(|s| s.1).collect::<Vec<_>>();
    assert_eq!(of("Block"), [[200, 400, 600]], "{said} {:?}", sizes(&r));
    assert_eq!(of("Post"), [[100, 100, 500], [200, 200, 1000]]);
}
