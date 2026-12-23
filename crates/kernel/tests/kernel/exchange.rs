//! STEP files as text: every line refers to lines that are there, and the counts are the body's own. What another program
//! makes of them is tested against the independent kernel, in `crates/cli`.

use crate::rig::{circle, prism, rect, round_prism};
use ludwig_kernel::{Body, Exported, step};
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};

const WHEN: &str = "2026-12-23T12:00:00";

fn block() -> Body {
    Body::new(prism(&rect(0.0, 0.0, 10.0, 20.0), &[], 0.0, 30.0)).unwrap()
}

/// How often a line of this kind stands in the file.
fn count(text: &str, kind: &str) -> usize {
    text.matches(&format!("={kind}(")).count()
}

/// Every line is numbered in turn and refers to earlier ones alone.
fn whole(text: &str) {
    let data = text.split_once("\nDATA;\n").unwrap().1.strip_suffix("ENDSEC;\nEND-ISO-10303-21;\n").unwrap();
    for (i, line) in data.lines().enumerate() {
        let (id, rest) = line.split_once('=').unwrap();
        assert_eq!(id, format!("#{}", i + 1));
        assert!(rest.ends_with(");") && rest.is_ascii(), "{line}");
        for to in rest.split('#').skip(1) {
            let end = to.find(|c: char| !c.is_ascii_digit()).unwrap();
            assert!(to[..end].parse::<usize>().unwrap() <= i, "{line}");
        }
    }
}

#[test]
fn a_file_has_every_part_once_and_every_place() {
    let (wall, pin) = (block(), Body::new(round_prism(&circle(0.0, 0.0, 4.0), &[], 0.0, 9.0)).unwrap());
    let at = |x: f64| Transform::translation(Vec3::new(x, 0.0, 0.0));
    let mirror = Transform::mirror(Point3::ORIGIN, Dir3::X);
    let names: Vec<String> = (0..6).map(|i| format!("side {i}")).collect();
    let parts = [
        Exported { name: "Wall", body: &wall, faces: &names, places: &[Transform::IDENTITY] },
        Exported { name: "Pin", body: &pin, faces: &[], places: &[at(20.0), at(40.0), mirror] },
        Exported { name: "Nowhere", body: &pin, faces: &[], places: &[] },
    ];
    let text = step("House", WHEN, &parts).unwrap();
    whole(&text);
    // A mirror is no place to stand in, so the pin is there twice; the house is a product too.
    assert_eq!((count(&text, "PRODUCT"), count(&text, "MANIFOLD_SOLID_BREP")), (4, 3));
    assert_eq!(count(&text, "NEXT_ASSEMBLY_USAGE_OCCURRENCE"), 4);
    assert_eq!((count(&text, "PLANE"), count(&text, "CYLINDRICAL_SURFACE")), (6 + 2 * 2, 2 * 2));
    assert_eq!((count(&text, "LINE"), count(&text, "CIRCLE")), (12 + 2 * 2, 2 * 4));
    assert!(names.iter().all(|n| text.contains(&format!("ADVANCED_FACE('{n}',"))));
    assert!(!text.contains("Nowhere"));
    assert_eq!(text, step("House", WHEN, &parts).unwrap());
}

#[test]
fn names_keep_every_letter() {
    let body = block();
    let part =
        Exported { name: "it's 5\\6 \u{e9}\n\u{1fab5}", body: &body, faces: &[], places: &[Transform::IDENTITY] };
    let text = step("", WHEN, &[part]).unwrap();
    whole(&text);
    assert!(text.contains(r"PRODUCT('it''s 5\\6 \X2\00E9\X0\\X2\000A\X0\\X4\0001FAB5\X0\',"), "{text}");
}

#[test]
fn no_part_makes_a_file_of_an_empty_project() {
    let text = step("House", WHEN, &[]).unwrap();
    whole(&text);
    assert_eq!(count(&text, "PRODUCT"), 1);
}
