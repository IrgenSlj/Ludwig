//! The floor that a stair comes up through is less by its opening, to the bit as where the same is cut by hand (6.12, V402).

use crate::bench::{act, call, pad, part};
use ludwig_book::json;
use ludwig_sketchbook::pad::Pad;
use ludwig_sketchbook::tool::catalogue::Quantity;

/// A floor of 11 by 8 m, 200 mm thick, under the level at 2800; its id.
fn floor(pad: &mut Pad) -> String {
    for (name, at) in [("Ground", 0), ("First", 2800)] {
        call(pad, "level", &format!(r#"{{"name":"{name}","level":{at}}}"#));
    }
    let id = slab(pad, [[-2000, -4000], [9000, 4000]], 200, 2600, "Floor");
    call(pad, "describe", &format!(r#"{{"part":"{id}","role":"slab"}}"#));
    id
}

fn slab(pad: &mut Pad, [[a, b], [c, d]]: [[i32; 2]; 2], deep: i32, at: i32, name: &str) -> String {
    call(pad, "rectangle", &format!(r#"{{"corners":[[{a},{b}],[{c},{d}]]}}"#));
    let outline = pad.book().sheets.last().unwrap().live().last().unwrap().meta.id.clone();
    let args = format!(r#"{{"outline":"{outline}","holes":[],"depth":{deep},"name":"{name}","origins":[[0,0,{at}]]}}"#);
    call(pad, "extrude", &args);
    part(pad).meta.id.clone()
}

fn volume(pad: &mut Pad, id: &str) -> f64 {
    let read = pad.measure("measure", &json::parse(&format!(r#"{{"part":"{id}"}}"#)).unwrap()).unwrap();
    let Some(Quantity::Real(volume, _)) = read.into_iter().find(|m| m.name == "volume").map(|m| m.value) else {
        panic!("no volume")
    };
    volume
}

#[test]
fn the_floor_is_less_by_the_opening_as_by_a_cut_made_by_hand() {
    let mut by_stair = pad(true);
    let id = floor(&mut by_stair);
    let whole = volume(&mut by_stair, &id);
    call(&mut by_stair, "stair", r#"{"from":[0,0],"to":[1000,0]}"#);
    let less = volume(&mut by_stair, &id);
    let hole = 3360.0 * 1000.0 * 200.0;
    assert!((whole - less - hole).abs() < 1e-3, "{whole} {less}");

    let mut by_hand = pad(true);
    let id = floor(&mut by_hand);
    let tool = slab(&mut by_hand, [[840, -500], [4200, 500]], 400, 2500, "Tool");
    call(&mut by_hand, "subtract", &format!(r#"{{"part":"{id}","with":["{tool}"]}}"#));
    assert_eq!(volume(&mut by_hand, &id).to_bits(), less.to_bits());

    act(&mut by_stair, r#"{"do":"undo"}"#);
    let id = by_stair.book().parts.iter().find(|p| p.def.name == "Floor").unwrap().meta.id.clone();
    assert_eq!(volume(&mut by_stair, &id).to_bits(), whole.to_bits());
}
